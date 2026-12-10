"""Explicit robot context session; inference and command submission are graph edges."""

from __future__ import annotations

import base64
import copy
import hashlib
import threading
import time
from itertools import count
from typing import Any, cast

from pydantic import Field, model_validator

from ei.lib.clock import utc_timestamp
from ei.lib.node import Setup, node, shared_payload
from ei.node.bridge.command.dispatch_contract import RECEIPT_CONTRACT, receipt_identity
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
  task_control: bool = False
  task_verify_effects: bool = False
  task_queue_capacity: int = Field(default=8, ge=1, le=64)
  task_queue_bytes: int = Field(default=65536, ge=16384, le=1048576)
  task_max_clarifications: int = Field(default=3, ge=1, le=8)
  task_clarification_seconds: float = Field(default=120, ge=1, le=600)
  task_verification_seconds: float = Field(default=5, ge=0.1, le=60)
  target_control: bool = False
  request_interval_seconds: float | None = Field(default=None, ge=0.05, le=60)
  derive_command_lease: bool = False
  max_iterations: int = Field(default=8, ge=1, le=100)
  max_sessions: int = Field(default=256, ge=1, le=4096)
  observation_timeout_seconds: float = Field(default=5.0, ge=0.1, le=60)
  max_snapshot_age_ms: int = Field(default=5000, ge=1, le=60000)
  stop_timeout_seconds: float = Field(default=3.0, ge=0.1, le=30)
  max_image_bytes: int = Field(default=2 * 1024 * 1024, ge=1, le=4 * 1024 * 1024)
  max_text_bytes: int = Field(default=16000, ge=1024, le=16000)
  feedback_timeout_seconds: float = Field(default=90.0, ge=0.1, le=600)
  poll_interval_seconds: float = Field(default=0.05, ge=0.01, le=1)

  @model_validator(mode="after")
  def task_mode(self) -> ContextSettings:
    if self.task_control and self.target_control:
      raise ValueError("task_control cannot use simulator target_control")
    return self


@node(
  "ei.cognition.context.robot@v0.2",
  settings=ContextSettings,
  documentation="ei/cognition/context/robot.md",
  stop_timeout="stop_timeout_seconds",
)
class RobotContext(RobotControl):
  """UI-compatible session controller that never constructs an inference service."""

  wire_contract = RECEIPT_CONTRACT
  dispatcher_type = "eos.dispatcher.parts.control@v0.2"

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
        self.wire_contract["id"],
        self.on_receipt,
        self.wire_contract,
        "unix_socket",
      ),
      ("feedback", "text_message@v0.1", self.on_feedback, TEXT_CONTRACT, "in_process"),
      ("answer", "text_message@v0.1", self.on_answer, TEXT_CONTRACT, "in_process"),
    ):
      setup.input(
        name,
        shared_payload(identifier),
        handler,
        required=False,
        feedback=name in {"feedback", "answer"},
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
    setup.ingress("receipt", self.dispatcher_type, "receipt")
    setup.input(
      "model_result",
      shared_payload("model_result@v0.2"),
      self.on_model_result,
      required=False,
      feedback=True,
      contract={"owner": "ei", "id": "result-local", "version": "1"},
    )
    self.cancel = setup.output(
      "cancel",
      shared_payload("model_control@v0.2"),
      contract={"owner": "ei", "id": "cancel-local", "version": "1"},
    )
    self.model_cancel = setup.output(
      "model_cancel",
      shared_payload("model_control@v0.2"),
      contract={"owner": "ei", "id": "cancel-local", "version": "1"},
    )
    self.intent = setup.output(
      "intent", shared_payload("text_message@v0.1"), contract=TEXT_CONTRACT
    )
    self.text = setup.output(
      "text", shared_payload("text_message@v0.1"), contract=TEXT_CONTRACT
    )
    self.request = setup.output(
      "request",
      shared_payload("model_input@v0.1"),
      contract={"owner": "ei", "id": "model-input", "version": "1"},
    )
    self.arm = setup.output(
      "arm", shared_payload("text_message@v0.1"), contract=TEXT_CONTRACT
    )
    self.decision = setup.output(
      "decision", shared_payload("text_message@v0.1"), contract=TEXT_CONTRACT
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
    self._known_dispatchers: set[str] = set()
    self._task_queue: list[dict[str, Any]] = []
    self._task_history: list[dict[str, Any]] = []
    self._task_inputs: dict[str, str] = {}
    self._task_last_input: dict[str, Any] | None = None
    self._task_answer: dict[str, Any] | None = None
    self._task_error: str | None = None
    self._task_reply: str | None = None
    self._task_blocked = False
    self._task_index = 0
    self.spawn("robot-context", self._run)

  def status(self) -> dict[str, Any]:
    if self.settings.task_control:
      from ei.node.cognition.context.robot_task_runtime import status

      return status(self)
    return super().status()

  def on_goal(self, value: dict[str, Any]) -> None:
    if self.settings.task_control:
      from ei.node.cognition.context.robot_task_runtime import on_goal

      on_goal(self, value)
      return
    with self._guard:
      replaced = value != self._goal
      super().on_goal(value)
      if replaced:
        self._goal_ready.clear()
        self._state.pop("last_command", None)
        self._state.pop("last_feedback", None)
        if (
          self.settings.request_interval_seconds is None or self.settings.target_control
        ):
          self._pending_action = None
          self._active_request_id = None
        self._state.pop("motion", None)
    self.intent.publish(value)
    with self._guard:
      if self._goal == value:
        self._goal_ready.set()

  def on_snapshot(self, value: dict[str, Any]) -> None:
    with self._guard:
      super().on_snapshot(value)
      self._known_dispatchers.update(
        control["dispatcher"]
        for control in value.get("capabilities", {}).get("controls", [])
      )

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

  def on_answer(self, value: dict[str, Any]) -> None:
    with self._guard:
      if (
        self.settings.task_control
        and not self._cancel.is_set()
        and value["message_id"] == self._active_request_id
        and self._state.get("state") == "planning"
      ):
        if self._task_answer is not None and value != self._task_answer:
          raise ValueError("conflicting task answer")
        self._task_answer = copy.deepcopy(value)

  def on_model_result(self, value: dict[str, Any]) -> None:
    with self._guard:
      if (
        self.settings.task_control
        and self._state.get("state") == "planning"
        and value["request_id"] == self._active_request_id
        and value["run_id"] == self.context.run_id
        and value["revision"] == self.context.revision
        and value["status"] in {"failed", "incomplete", "cancelled", "timeout"}
      ):
        self._task_error = str(value.get("error_code", value["status"]))[:128]

  def on_session_start(self, value: dict[str, Any]) -> None:
    with self._guard:
      if self.settings.task_control and self._task_blocked:
        raise ValueError("task execution is blocked; Stop and start a new Run")
      super().on_session_start(value)

  def on_session_stop(self, value: dict[str, Any]) -> None:
    with self._guard:
      model_key = (
        self._active_request_id
        if self.settings.task_control and self._state.get("state") == "planning"
        else None
      )
      self._operator_stopped = True
      self._pending_action = None
      self._active_request_id = None
      self._cancel.set()
      self._state.update(
        operator_stopped=True, state="cancelled", stop_status="pending"
      )
      dispatchers = sorted(self._known_dispatchers)
      if canonical_id(value["request_id"]) and self._operation_scope is not None:
        value = {"request_id": stop_request_id(self._operation_scope)}
      self._stop_ids = {
        stop_command_id(value["request_id"], index) for index in range(len(dispatchers))
      }
    try:
      self.cancel.publish(value)
    finally:
      self._wake.set()
      if model_key is not None:
        try:
          self.model_cancel.publish({"request_id": model_key})
        except (OSError, ValueError):
          self.logger.warning("task_model_cancel_unavailable")

  def _run(self, stopped: threading.Event) -> None:
    while not stopped.is_set():
      if not self._wake.wait(0.05):
        continue
      self._wake.clear()
      try:
        self._iterate(stopped)
      except (OSError, ValueError, TypeError, KeyError) as error:
        if not self._cancel.is_set() and not stopped.is_set():
          self.logger.error("robot_context_failed", error_type=type(error).__name__)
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
      key = receipt_identity(receipt) if receipt else None
      if receipt and key is not None and key in expected:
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
    if self.settings.task_control:
      from ei.node.cognition.context.robot_task_runtime import run_tasks

      run_tasks(self, stopped)
      return
    settings = ContextSettings.model_validate(
      self.settings.model_dump(exclude={"execution"})
    )
    interval = settings.request_interval_seconds
    periodic = interval is not None and not settings.target_control
    iterations = count() if periodic else range(settings.max_iterations)
    next_request = time.monotonic()
    previous = None
    for iteration in iterations:
      if periodic:
        while not stopped.is_set() and not self._cancel.is_set():
          remaining = next_request - time.monotonic()
          if remaining <= 0:
            break
          self._cancel.wait(min(remaining, settings.poll_interval_seconds))
      goal_deadline = time.monotonic() + settings.feedback_timeout_seconds
      while True:
        if stopped.is_set() or self._cancel.is_set():
          raise InterruptedError("robot session stopped")
        with self._guard:
          if not (settings.target_control or periodic) or self._goal_ready.is_set():
            goal = copy.deepcopy(self._goal)
            break
        if time.monotonic() >= goal_deadline:
          raise TimeoutError("robot goal invalidation did not complete")
        self._cancel.wait(settings.poll_interval_seconds)
      key = request_id(self._operation_scope, self._session_index, iteration)
      if periodic:
        snapshot, image = self._periodic_observations(key, stopped)
      else:
        snapshot = self._fresh_snapshot(previous, stopped)
        image = self._image_for_request(stopped)
      with self._guard:
        if not (settings.target_control or periodic):
          goal = copy.deepcopy(self._goal)
        self._result = {}
        self._pending_action = None
        self._active_request_id = key
        session = {
          "id": self._session,
          "iteration": iteration + 1,
          **(
            {"last_decision_feedback": copy.deepcopy(self._state.get("last_feedback"))}
            if periodic
            else {"max_iterations": settings.max_iterations}
          ),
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
        allow_wait=periodic,
        derive_command_lease=settings.derive_command_lease,
        execution=copy.deepcopy(self._state.get("motion")),
      )
      text = canonical(
        {
          "messages": request["messages"],
          "request_id": key,
          **({"snapshot_id": snapshot["snapshot_id"]} if periodic else {}),
          **({"use_image": False} if periodic and image is None else {}),
        }
      )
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
        if stopped.is_set() or self._cancel.is_set():
          raise InterruptedError("robot session stopped")
        if (settings.target_control or periodic) and goal != self._goal:
          previous = None
          continue
      if periodic and interval is not None:
        next_request = time.monotonic() + interval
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
      deadline = (
        None if periodic else time.monotonic() + settings.feedback_timeout_seconds
      )
      while not stopped.is_set() and not self._cancel.is_set():
        with self._guard:
          result = copy.deepcopy(self._result)
          if deadline is None and self._pending_action is not None:
            deadline = time.monotonic() + settings.feedback_timeout_seconds
        if receipt_identity(result) == key or result.get("request_id") == key:
          break
        read_receipt = getattr(self, "_read_receipt", None)
        if callable(read_receipt) and (not periodic or deadline is not None):
          try:
            receipt = cast(dict[str, Any] | None, read_receipt())
          except TimeoutError:
            if not periodic:
              raise
            receipt = None
          if receipt and receipt_identity(receipt) == key:
            result = receipt
            break
        if deadline is not None and time.monotonic() >= deadline:
          raise TimeoutError(
            "robot command feedback timed out; outcome unknown; no replay"
          )
        self._cancel.wait(settings.poll_interval_seconds)
      if stopped.is_set() or self._cancel.is_set():
        raise InterruptedError("robot session stopped")
      with self._guard:
        if periodic and result.get("outcome") == "unknown":
          self._state["last_command"] = copy.deepcopy(result)
          raise ValueError(
            str(result.get("error") or "robot command outcome unknown; no replay")
          )
        if goal != self._goal:
          previous = None
          continue  # Settlement for an older goal cannot enter its replacement.
        if periodic and result.get("wait") is True:
          self._state["last_feedback"] = result
          continue
        if result.get("done") is True:
          self._state.update(state="model_done", verified_success=False)
          return
      if settings.target_control and result.get("kind") == "target":
        from ei.node.cognition.context.robot_motion import execute_target

        execute_target(self, goal, snapshot, result, session, stopped)
        previous = None
        continue
      completed = result.get("ok") is True and result.get("outcome") == "completed"
      actual_receipt = receipt_identity(result) == key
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
      if periodic and result.get("outcome") == "rejected" and not released:
        continue
      if not completed and not released:
        raise ValueError(
          str(result.get("error") or "robot command rejected before release; no replay")
        )
      if deadline is None:
        deadline = time.monotonic() + settings.feedback_timeout_seconds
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
      if periodic and result.get("outcome") == "rejected":
        continue
      if not completed:
        raise ValueError(
          str(
            result.get("error")
            or "robot command rejected, failed or uncertain; no replay"
          )
        )
      if not periodic:
        previous = self._fresh_snapshot(None, stopped)["snapshot_id"]
    self._state.update(state="iteration_limit", verified_success=False)

  def _periodic_observations(
    self, key: str, stopped: threading.Event
  ) -> tuple[dict[str, Any], dict[str, Any] | None]:
    try:
      snapshot = self._fresh_snapshot(None, stopped, deadline=time.monotonic())
    except TimeoutError:
      with self._guard:
        robot_id = (self._snapshot or {}).get("robot_id", "unavailable")
      snapshot = {
        "snapshot_id": key,
        "run_id": self.context.run_id,
        "revision": self.context.revision,
        "robot_id": robot_id,
        "members": [],
        "diagnostics": [{"id": "snapshot", "reason": "observation unavailable"}],
        "capabilities": {"controls": []},
      }
      return snapshot, None
    try:
      return snapshot, self._read_image()
    except (BlockingIOError, TimeoutError):
      return snapshot, None

  def on_stop(self) -> None:
    self._cancel.set()
    self._wake.set()
