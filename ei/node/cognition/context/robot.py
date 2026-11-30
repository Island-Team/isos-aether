"""Explicit robot context session; inference and command submission are graph edges."""

from __future__ import annotations

import base64
import copy
import hashlib
import threading
import time
from typing import Any, cast

from pydantic import Field

from ei.lib.clock import utc_timestamp
from ei.lib.node import Setup, node, shared_payload
from ei.node.bridge.command.dispatch_contract import RECEIPT_CONTRACT
from ei.node.bridge.command.robot import RobotControl
from ei.node.bridge.command.robot_context import (
  action_feedback,
  build_request,
  canonical,
)
from ei.node.bridge.command.robot_identity import (
  canonical_id,
  request_id,
  stop_command_id,
  stop_request_id,
)
from ei.node.cognition.context.context import TEXT_CONTRACT
from ei.node.cognition.model.model import StrictValue


class ContextSettings(StrictValue):
  target_control: bool = False
  max_iterations: int = Field(default=8, ge=1, le=100)
  max_sessions: int = Field(default=256, ge=1, le=4096)
  observation_timeout_seconds: float = Field(default=5.0, ge=0.1, le=60)
  max_snapshot_age_ms: int = Field(default=5000, ge=1, le=60000)
  stop_timeout_seconds: float = Field(default=3.0, ge=0.1, le=30)
  max_image_bytes: int = Field(default=2 * 1024 * 1024, ge=1, le=4 * 1024 * 1024)
  max_text_bytes: int = Field(default=16000, ge=1024, le=16000)
  feedback_timeout_seconds: float = Field(default=90.0, ge=0.1, le=600)
  poll_interval_seconds: float = Field(default=0.05, ge=0.01, le=1)


@node(
  "ei.cognition.context.robot@v0.2",
  settings=ContextSettings,
  documentation="cognition/context.md",
  stop_timeout="stop_timeout_seconds",
)
class RobotContext(RobotControl):
  """UI-compatible session controller that never constructs an inference service."""

  def setup(self, setup: Setup) -> None:
    for name, identifier, handler, contract, transport in (
      ("goal", "text_message@v0.1", self.on_goal, TEXT_CONTRACT, "unix_socket"),
      (
        "snapshot",
        "robot_snapshot@v0.1",
        self.on_snapshot,
        {"owner": "eos", "id": "robot_snapshot@v0.1", "version": "0.1"},
        "unix_socket",
      ),
      (
        "image",
        "image_frame@v0.2",
        self.on_image,
        {"owner": "eos", "id": "image_frame@v0.2", "version": "0.2"},
        "unix_socket",
      ),
      (
        "start",
        "model_control@v0.2",
        self.on_session_start,
        {"owner": "ei", "id": "start-local", "version": "1"},
        "in_process",
      ),
      (
        "stop",
        "model_control@v0.2",
        self.on_session_stop,
        {"owner": "ei", "id": "stop-local", "version": "1"},
        "in_process",
      ),
      (
        "receipt",
        "command_receipt@v0.1",
        self.on_receipt,
        RECEIPT_CONTRACT,
        "unix_socket",
      ),
      ("feedback", "text_message@v0.1", self.on_feedback, TEXT_CONTRACT, "in_process"),
    ):
      setup.input(
        name,
        shared_payload(identifier),
        handler,
        required=False,
        feedback=name == "feedback",
        # A release can emit submitted evidence followed immediately by an
        # uncertain outcome; retain both in FIFO order even in a library host.
        capacity=2 if name == "feedback" else 1,
        data_class="image"
        if name == "image"
        else "observation"
        if name == "snapshot"
        else "event",
        contract=contract,
        transport=transport,
      )
    setup.ingress("goal", "isos.ui.text.input@v0.2", "text")
    setup.ingress("snapshot", "eos.interface.egress.status_snapshot@v0.2", "snapshot")
    setup.ingress("image", "eos.interface.egress.image_snapshot@v0.2", "frame")
    setup.ingress("receipt", "eos.dispatcher.parts.control@v0.2", "receipt")
    self.cancel = setup.output(
      "cancel",
      shared_payload("model_control@v0.2"),
      contract={"owner": "ei", "id": "cancel-local", "version": "1"},
    )
    self.intent = setup.output(
      "intent", shared_payload("text_message@v0.1"), contract=TEXT_CONTRACT
    )
    self.text = setup.output(
      "text", shared_payload("text_message@v0.1"), contract=TEXT_CONTRACT
    )
    self.motion = setup.output(
      "motion", shared_payload("text_message@v0.1"), contract=TEXT_CONTRACT
    )
    self.model_image = setup.output(
      "image",
      shared_payload("image_frame@v0.2"),
      contract={"owner": "eos", "id": "image_frame@v0.2", "version": "0.2"},
    )
    self.model_snapshot = setup.output(
      "snapshot",
      shared_payload("robot_snapshot@v0.1"),
      contract={"owner": "eos", "id": "robot_snapshot@v0.1", "version": "0.1"},
    )

  def on_start(self) -> None:
    self._guard = threading.RLock()
    self._wake, self._cancel = threading.Event(), threading.Event()
    self._goal_ready = threading.Event()
    self._goal = self._snapshot = self._image = self._last_control = None
    self._snapshot_time = 0.0
    self._touched = {}
    self._dispatchers_closed = self._operator_stopped = False
    self._last_action = None
    self._goal_submitted_commands = self._goal_completed_commands = 0
    self._session = None
    self._used = set()
    self._operation_scope = None
    self._session_index = 0
    self._state = {"state": "idle", "iteration": 0}
    self._result = {}
    self._pending_action: dict[str, Any] | None = None
    self._active_request_id: str | None = None
    self._stop_ids: set[str] = set()
    self.spawn("robot-context", self._run)

  def on_goal(self, value: dict[str, Any]) -> None:
    with self._guard:
      replaced = value != self._goal
      super().on_goal(value)
      if replaced:
        self._goal_ready.clear()
        self._state.pop("last_command", None)
        self._state.pop("last_feedback", None)
        self._pending_action = None
        self._active_request_id = None
        self._state.pop("motion", None)
    self.intent.publish(value)
    with self._guard:
      if self._goal == value:
        self._goal_ready.set()

  def on_receipt(self, value: dict[str, Any]) -> None:
    with self._guard:
      self._result = copy.deepcopy(value)

  def on_feedback(self, value: dict[str, Any]) -> None:
    from ei.node.bridge.command.robot_context import action_object

    parsed = action_object(value["text"])
    with self._guard:
      if parsed.get("kind") == "submitted":
        if parsed.get("request_id") == self._active_request_id:
          self._pending_action = parsed
      else:
        self._result = parsed

  def on_session_stop(self, value: dict[str, Any]) -> None:
    with self._guard:
      self._operator_stopped = True
      self._pending_action = None
      self._active_request_id = None
      self._cancel.set()
      self._state.update(
        operator_stopped=True, state="cancelled", stop_status="pending"
      )
      dispatchers = sorted(
        {
          control["dispatcher"]
          for control in (self._snapshot or {})
          .get("capabilities", {})
          .get("controls", [])
        }
      )
      if canonical_id(value["request_id"]) and self._operation_scope is not None:
        value = {"request_id": stop_request_id(self._operation_scope)}
      self._stop_ids = {
        stop_command_id(value["request_id"], index) for index in range(len(dispatchers))
      }
    try:
      self.cancel.publish(value)
    finally:
      self._wake.set()

  def _run(self, stopped: threading.Event) -> None:
    while not stopped.is_set():
      if not self._wake.wait(0.05):
        continue
      self._wake.clear()
      try:
        self._iterate(stopped)
      except (OSError, ValueError, TypeError, KeyError) as error:
        with self._guard:
          self._state.update(
            state="cancelled"
            if self._cancel.is_set() or stopped.is_set()
            else "failed",
            error=str(error)[:512],
          )
      finally:
        if self._operator_stopped:
          self._settle_stop(stopped)
        with self._guard:
          self._session = None

  def _settle_stop(self, stopped: threading.Event) -> None:
    settings = ContextSettings.model_validate(
      self.settings.model_dump(exclude={"execution"})
    )
    expected = set(self._stop_ids)
    observed: dict[str, dict[str, Any]] = {}
    deadline = time.monotonic() + settings.stop_timeout_seconds
    read_receipt = getattr(self, "_read_receipt", None)
    while (
      expected
      and callable(read_receipt)
      and not stopped.is_set()
      and time.monotonic() < deadline
    ):
      try:
        receipt = cast(dict[str, Any] | None, read_receipt())
      except (OSError, ValueError, TypeError) as error:
        self._state["stop_error"] = str(error)[:512]
        break
      if receipt and receipt.get("command_id") in expected:
        key = receipt["command_id"]
        observed[key] = {
          **receipt,
          "state": "stopped"
          if receipt.get("outcome") == "stopped" and receipt.get("ok") is True
          else "stop_uncertain",
        }
        expected.remove(key)
      stopped.wait(settings.poll_interval_seconds)
    confirmed = (
      bool(observed)
      and not expected
      and all(value["state"] == "stopped" for value in observed.values())
    )
    with self._guard:
      self._state["physical_stop"] = list(observed.values())
      self._state["stop_status"] = "stopped" if confirmed else "uncertain"
      if not confirmed:
        self._state.setdefault(
          "stop_error", "scoped Dispatcher Stop was not confirmed; use owner Run Stop"
        )

  def _iterate(self, stopped: threading.Event) -> None:
    settings = ContextSettings.model_validate(
      self.settings.model_dump(exclude={"execution"})
    )
    previous = None
    for iteration in range(settings.max_iterations):
      goal_deadline = time.monotonic() + settings.feedback_timeout_seconds
      while True:
        if stopped.is_set() or self._cancel.is_set():
          raise InterruptedError("robot session stopped")
        with self._guard:
          if not settings.target_control or self._goal_ready.is_set():
            goal = copy.deepcopy(self._goal)
            break
        if time.monotonic() >= goal_deadline:
          raise TimeoutError("robot goal invalidation did not complete")
        self._cancel.wait(settings.poll_interval_seconds)
      snapshot = self._fresh_snapshot(previous, stopped)
      image = self._image_for_request(stopped)
      with self._guard:
        if not settings.target_control:
          goal = copy.deepcopy(self._goal)
        key = request_id(self._operation_scope, self._session_index, iteration)
        self._result = {}
        self._pending_action = None
        self._active_request_id = key
        session = {
          "id": self._session,
          "iteration": iteration + 1,
          "max_iterations": settings.max_iterations,
          "goal_submitted_commands": self._goal_submitted_commands,
          "goal_completed_commands": self._goal_completed_commands,
        }
        self._state.update(iteration=iteration + 1, snapshot_id=snapshot["snapshot_id"])
      assert goal is not None
      request = build_request(
        key,
        goal,
        snapshot,
        last_action=self._last_action,
        session=session,
        target_control=settings.target_control,
        execution=copy.deepcopy(self._state.get("motion")),
      )
      text = canonical({"messages": request["messages"], "request_id": key})
      if len(text.encode()) > settings.max_text_bytes:
        raise ValueError("robot context exceeds configured text budget")
      self.model_snapshot.publish(snapshot)
      if image is not None:
        pixels = base64.b64decode(image["data"], validate=True)
        self._state["last_model_image"] = {
          "request_id": key,
          "width_px": image["width_px"],
          "height_px": image["height_px"],
          "encoding": image["encoding"],
          "decoded_bytes": len(pixels),
          "sha256": hashlib.sha256(pixels).hexdigest(),
          "sample": copy.deepcopy(image["sample"]),
        }
        self.model_image.publish(image)
      with self._guard:
        if settings.target_control and goal != self._goal:
          previous = None
          continue
      self.text.publish(
        {
          "message_id": key,
          "source_id": getattr(self, "_owner_node_path", "ei/cognition/context/robot"),
          "source_time": utc_timestamp(),
          "sequence": iteration,
          "text": text,
        }
      )
      result: dict[str, Any] = {}
      deadline = time.monotonic() + settings.feedback_timeout_seconds
      while not stopped.is_set() and not self._cancel.is_set():
        with self._guard:
          result = copy.deepcopy(self._result)
        if result.get("command_id") == key or result.get("request_id") == key:
          break
        read_receipt = getattr(self, "_read_receipt", None)
        if callable(read_receipt):
          receipt = cast(dict[str, Any] | None, read_receipt())
          if receipt and receipt.get("command_id") == key:
            result = receipt
            break
        if time.monotonic() >= deadline:
          raise TimeoutError("robot command feedback timed out; no replay")
        self._cancel.wait(settings.poll_interval_seconds)
      if stopped.is_set() or self._cancel.is_set():
        raise InterruptedError("robot session stopped")
      with self._guard:
        if goal != self._goal:
          previous = None
          continue  # Settlement for an older goal cannot enter its replacement.
        if result.get("done") is True:
          self._state.update(state="model_done", verified_success=False)
          return
      if settings.target_control and result.get("kind") == "target":
        from ei.node.cognition.context.robot_motion import execute_target

        execute_target(self, goal, snapshot, result, session, stopped)
        previous = None
        continue
      completed = result.get("ok") is True and result.get("outcome") == "completed"
      actual_receipt = result.get("command_id") == key
      with self._guard:
        if goal != self._goal:
          previous = None
          continue
        pending = copy.deepcopy(self._pending_action)
        released = (
          actual_receipt
          or pending is not None
          and pending.get("request_id") == key
          and result.get("outcome") == "unknown"
        )
        self._state["last_command" if actual_receipt else "last_feedback"] = (
          copy.deepcopy(result)
        )
      if not completed and not released:
        raise ValueError(
          str(result.get("error") or "robot command rejected before release; no replay")
        )
      pending: dict[str, Any] | None = None
      while not stopped.is_set() and not self._cancel.is_set():
        with self._guard:
          pending = copy.deepcopy(self._pending_action)
          replaced = goal != self._goal
        if replaced or pending is not None and pending.get("request_id") == key:
          break
        if time.monotonic() >= deadline:
          raise TimeoutError("submitted action context feedback unavailable")
        self._cancel.wait(settings.poll_interval_seconds)
      if stopped.is_set() or self._cancel.is_set():
        raise InterruptedError("robot session stopped")
      with self._guard:
        if goal != self._goal:
          previous = None
          continue
        assert pending is not None
        evidence = action_feedback(
          goal,
          session["id"],
          session["iteration"],
          key,
          pending.get("control_id", "omitted"),
          pending.get("payload", {}),
          result,
        )
        if "payload_omitted" in pending:
          evidence.pop("payload", None)
          evidence.update(
            {name: pending[name] for name in ("payload_omitted", "payload_sha256")}
          )
        if "control_id_omitted" in pending:
          evidence.pop("control_id", None)
          evidence.update(
            {
              name: pending[name]
              for name in ("control_id_omitted", "control_id_sha256")
            }
          )
        self._goal_submitted_commands += 1
        if completed:
          self._goal_completed_commands += 1
        self._last_action = evidence
        self._state["last_action"] = copy.deepcopy(evidence)
        self._state["last_command"] = result
        self._pending_action = None
        self._active_request_id = None
      if not completed:
        raise ValueError(
          str(
            result.get("error")
            or "robot command rejected, failed or uncertain; no replay"
          )
        )
      previous = self._fresh_snapshot(None, stopped)["snapshot_id"]
    self._state.update(state="iteration_limit", verified_success=False)

  def on_stop(self) -> None:
    self._cancel.set()
    self._wake.set()
