"""Compact, run-owned System-1 robot session: observe, infer, admit, observe."""

from __future__ import annotations

import base64
import copy
import hashlib
import threading
import time
from collections.abc import Callable
from typing import Any

from jsonschema.exceptions import ValidationError as SchemaError
from pydantic import Field

from ei.lib.node import Node, Reject, Setup, node, shared_payload
from ei.node.bridge.command.robot_context import (
  action_feedback,
  action_object,
  build_request,
  validate_control,
)
from ei.node.bridge.command.robot_identity import (
  operation_scope,
  request_id,
  stop_command_id,
)
from ei.node.cognition.model.infer_runtime import InferenceNode
from ei.node.cognition.model.infer_types import DirectMediaSettings


class RobotSettings(DirectMediaSettings):
  enable_thinking: bool = Field(
    default=False,
    description="Direct mode (false, default) disables thinking; Thinking mode (true) enables provider reasoning.",
  )
  max_sessions: int = Field(default=256, ge=1, le=4096)
  max_iterations: int = Field(default=8, ge=1, le=100)
  observation_timeout_seconds: float = Field(default=5.0, ge=0.1, le=60)
  max_snapshot_age_ms: int = Field(default=5000, ge=1, le=60000)


def _contract(name: str) -> dict[str, str]:
  return {"owner": "ei", "id": name + "-local", "version": "1"}


@node(
  "ei.bridge.command.robot@v0.2",
  documentation="ei/bridge/command.md",
  stop_timeout="stop_timeout_seconds",
)
class RobotControl(Node[RobotSettings]):
  """One finite session; EOS remains the authority for every actuator command."""

  _read_receipt: Callable[[], dict[str, Any] | None]
  _owner_node_path: str

  def setup(self, setup: Setup) -> None:
    for name, identifier, handler in (
      ("goal", "text_message@v0.1", self.on_goal),
      ("snapshot", "robot_snapshot@v0.1", self.on_snapshot),
      ("image", "image_frame@v0.2", self.on_image),
      ("start", "model_control@v0.2", self.on_session_start),
      ("stop", "model_control@v0.2", self.on_session_stop),
    ):
      contract = _contract(name)
      data_class = "event"
      if name == "snapshot":
        contract = {"owner": "eos", "id": identifier, "version": "0.1"}
        data_class = "observation"
      elif name == "image":
        contract = {"owner": "eos", "id": identifier, "version": "0.2"}
        data_class = "image"
      elif name == "goal":
        contract = {"owner": "shared", "id": "text_message", "version": "0.1"}
      setup.input(
        name,
        shared_payload(identifier),
        handler,
        required=False,
        cardinality="one",
        data_class=data_class,
        transport="unix_socket"
        if name in {"goal", "snapshot", "image"}
        else "in_process",
        contract=contract,
      )
    setup.ingress("goal", "isos.ui.text.input@v0.2", "text")
    setup.ingress("snapshot", "eos.interface.egress.status_snapshot@v0.2", "snapshot")
    setup.ingress("image", "eos.interface.egress.image_snapshot@v0.2", "frame")
    self.result = setup.output(
      "result", shared_payload("model_result@v0.2"), contract=_contract("result")
    )

  def _bind_owner(
    self, owner: Any, runtime: Any, instance: dict[str, Any], node_path: str
  ) -> None:
    from ei.node.bridge.command.robot_owner import bind_robot

    bind_robot(owner, runtime, instance, node_path)

  def bind(
    self,
    read: Callable[[], dict[str, Any]],
    command: Callable[[dict[str, Any], str, dict[str, Any]], dict[str, Any]],
    image: Callable[[], dict[str, Any] | None] = lambda: None,
    stop: Callable[[dict[str, Any]], dict[str, Any]] | None = None,
    goal_source: str | None = None,
  ) -> None:
    """Owner composition installs admitted routes; graph settings cannot grant I/O."""
    self._read, self._command, self._read_image = read, command, image
    self._stop_dispatcher, self._goal_source = stop, goal_source

  def on_start(self) -> None:
    self._guard = threading.RLock()
    self._wake = threading.Event()
    self._cancel = threading.Event()
    self._goal: dict[str, Any] | None = None
    self._snapshot: dict[str, Any] | None = None
    self._snapshot_time = 0.0
    self._image: dict[str, Any] | None = None
    self._last_control: dict[str, Any] | None = None
    self._touched: dict[str, dict[str, Any]] = {}
    self._dispatchers_closed = False
    self._operator_stopped = False
    self._last_action: dict[str, Any] | None = None
    self._goal_submitted_commands = 0
    self._goal_completed_commands = 0
    self._session: str | None = None
    self._used: set[str] = set()
    self._operation_scope: str | None = None
    self._session_index = 0
    self._state: dict[str, Any] = {"state": "idle", "iteration": 0}
    self._result: dict[str, Any] = {}
    self._infer = InferenceNode(
      self.settings.model_dump(
        exclude={
          "execution",
          "max_iterations",
          "max_sessions",
          "observation_timeout_seconds",
          "max_snapshot_age_ms",
        }
      ),
      self._inference_result,
      self.context.run_id,
      self.context.revision,
      direct_media=True,
    )
    self.spawn("robot-session", self._run)

  def status(self) -> dict[str, Any]:
    with self._guard:
      return copy.deepcopy(self._state)

  def _inference_result(self, value: dict[str, Any]) -> None:
    with self._guard:
      self._result = value["payload"]

  def on_goal(self, value: dict[str, Any]) -> None:
    if (
      getattr(self, "_goal_source", None) is not None
      and value["source_id"] != self._goal_source
    ):
      raise Reject("robot goal must come from the authored source")
    if not value["text"].strip():
      raise Reject("empty robot goal")
    with self._guard:
      if self._goal is not None:
        if value["source_id"] != self._goal["source_id"]:
          raise Reject("robot goal source cannot change within a run")
        if value == self._goal:
          return
        if (
          value["sequence"] <= self._goal["sequence"]
          or value["source_time"] < self._goal["source_time"]
        ):
          raise Reject("robot goal sequence must increase")
      self._goal = copy.deepcopy(value)
      self._last_action = None
      self._goal_submitted_commands = 0
      self._goal_completed_commands = 0
      self._state.pop("last_action", None)

  def on_image(self, value: dict[str, Any]) -> None:
    with self._guard:
      self._image = copy.deepcopy(value)

  def on_snapshot(self, value: dict[str, Any]) -> None:
    if (
      value["run_id"] != self.context.run_id
      or value["revision"] != self.context.revision
    ):
      raise Reject("robot snapshot run identity mismatch")
    with self._guard:
      self._snapshot = copy.deepcopy(value)
      self._snapshot_time = time.monotonic()

  def on_session_start(self, value: dict[str, Any]) -> None:
    with self._guard:
      key = value["request_id"]
      if self._operator_stopped:
        raise Reject("robot operator Stop is final; start a new Run")
      if key in self._used:
        return
      if self._session is not None:
        raise Reject("robot session already active")
      if self._dispatchers_closed:
        raise Reject("robot dispatcher stopped; start a new Run")
      if self._goal is None:
        raise Reject("robot session requires goal")
      if not hasattr(self, "_read"):
        raise Reject("robot owner routes unavailable")
      if len(self._used) >= self.settings.max_sessions:
        raise Reject("robot session identity capacity exceeded")
      # Entropy failure occurs before session identity is consumed or work wakes.
      if self._operation_scope is None:
        self._operation_scope = operation_scope()
      self._session_index = len(self._used) + 1
      self._used.add(key)
      self._session = key
      self._last_control = None
      self._result = {}
      self._cancel.clear()
      self._state = {"state": "running", "session_id": key, "iteration": 0}
      self._wake.set()

  def on_session_stop(self, value: dict[str, Any]) -> None:
    self._cancel.set()
    with self._guard:
      # Stop is monotonic within a Run, including before the first action. A
      # delayed Start HTTP delivery cannot clear this operator fence.
      self._operator_stopped = True
      self._state["operator_stopped"] = True
      self._cancel.set()
      if self._dispatchers_closed:
        return
      request_id = self._result.get("request_id")
    self._wake.set()
    if request_id:
      self._infer.input({"port": "cancel", "payload": {"request_id": request_id}})

  def _fresh_snapshot(
    self,
    previous: str | None,
    stopped: threading.Event,
    *,
    deadline: float | None = None,
  ) -> dict[str, Any]:
    deadline = min(
      time.monotonic() + self.settings.observation_timeout_seconds,
      deadline if deadline is not None else float("inf"),
    )
    while not stopped.is_set() and not self._cancel.is_set():
      try:
        value = self._read()
      except BlockingIOError:
        if time.monotonic() >= deadline:
          raise TimeoutError("robot snapshot warm-up timed out") from None
        self._cancel.wait(0.05)
        continue
      self.on_snapshot(value)
      if value["snapshot_id"] != previous:
        value = copy.deepcopy(value)
        fresh = []
        for member in value["members"]:
          if member["received_age_ms"] <= self.settings.max_snapshot_age_ms:
            fresh.append(member)
          else:
            value["diagnostics"].append({"id": member["id"], "reason": "stale"})
        value["members"] = fresh
        return value
      if time.monotonic() >= deadline:
        raise TimeoutError("robot requires a new observation after command")
      self._cancel.wait(0.05)
    raise InterruptedError("robot session stopped")

  def _image_for_request(self, stopped: threading.Event) -> dict[str, Any] | None:
    deadline = time.monotonic() + self.settings.observation_timeout_seconds
    while not stopped.is_set() and not self._cancel.is_set():
      try:
        return self._read_image()
      except BlockingIOError:
        if time.monotonic() >= deadline:
          raise TimeoutError("robot image warm-up timed out") from None
        self._cancel.wait(0.05)
    raise InterruptedError("robot session stopped")

  def _run(self, stopped: threading.Event) -> None:
    while not stopped.is_set():
      if not self._wake.wait(0.05):
        continue
      self._wake.clear()
      try:
        self._iterate(stopped)
      except (OSError, ValueError, TypeError, KeyError, SchemaError) as error:
        if not self._cancel.is_set() and not stopped.is_set():
          self.logger.error("robot_session_failed", error_type=type(error).__name__)
        with self._guard:
          self._state.update(
            state="cancelled"
            if self._cancel.is_set() or stopped.is_set()
            else "failed",
            error=str(error)[:512],
          )
      finally:
        if (
          self._cancel.is_set() and self._touched and self._stop_dispatcher is not None
        ):
          results = []
          for control in self._touched.values():
            try:
              reply = self._stop_dispatcher(control)
              results.append(reply)
              if reply.get("ok") is not True or reply.get("state") != "stopped":
                raise ValueError("EOS dispatcher Stop is uncertain")
            except (OSError, ValueError, TypeError, KeyError) as error:
              with self._guard:
                self._state.update(stop_error=str(error)[:512])
          with self._guard:
            self._state.update(physical_stop=results)
            self._dispatchers_closed = True
        elif (
          self._cancel.is_set()
          and self._last_control is not None
          and "stop_payload" in self._last_control
        ):
          try:
            control = self._last_control
            validate_control(
              control["schema"],
              control["stop_payload"],
              max_payload_bytes=control.get("max_payload_bytes"),
            )
            if self._operation_scope is None:
              raise ValueError("released robot command has no retained identity scope")
            reply = self._command(
              control,
              stop_command_id(self._operation_scope, 0),
              control["stop_payload"],
            )
            if reply.get("outcome") != "completed" or reply.get("ok") is not True:
              raise ValueError("EOS neutral command was not confirmed")
          except (OSError, ValueError, TypeError, KeyError, SchemaError) as error:
            with self._guard:
              self._state.update(stop_error=str(error)[:512])
        with self._guard:
          self._session = None

  def _iterate(self, stopped: threading.Event) -> None:
    previous = None
    for iteration in range(self.settings.max_iterations):
      snapshot = self._fresh_snapshot(previous, stopped)
      with self._guard:
        goal = copy.deepcopy(self._goal)
        last_action = copy.deepcopy(self._last_action)
        session = {
          "id": self._session,
          "iteration": iteration + 1,
          "max_iterations": self.settings.max_iterations,
          "goal_submitted_commands": self._goal_submitted_commands,
          "goal_completed_commands": self._goal_completed_commands,
        }
        key = request_id(self._operation_scope, self._session_index, iteration)
        self._state.update(iteration=iteration + 1, snapshot_id=snapshot["snapshot_id"])
      assert goal is not None
      image = self._image_for_request(stopped)
      request = build_request(
        key,
        goal,
        snapshot,
        image,
        last_action=last_action,
        session=session,
        media_limits={
          "max_image_bytes": self.settings.max_image_bytes,
          "max_request_bytes": self.settings.max_request_bytes,
        },
      )
      self._infer.input({"port": "request", "payload": request})
      if image is not None:
        pixels = base64.b64decode(image["data"], validate=True)
        with self._guard:
          self._state["last_model_image"] = {
            "request_id": key,
            "width_px": image["width_px"],
            "height_px": image["height_px"],
            "encoding": image["encoding"],
            "decoded_bytes": len(pixels),
            "sha256": hashlib.sha256(pixels).hexdigest(),
            "sample": copy.deepcopy(image["sample"]),
          }
        del pixels
      result: dict[str, Any] = {}
      while not stopped.is_set() and not self._cancel.is_set():
        self._infer.input({"port": "poll", "payload": {"request_id": key}})
        with self._guard:
          result = copy.deepcopy(self._result)
        if result.get("status") != "running":
          break
        self._cancel.wait(0.05)
      if stopped.is_set() or self._cancel.is_set():
        self._infer.input({"port": "cancel", "payload": {"request_id": key}})
        raise InterruptedError("robot session stopped")
      self.result.publish(result)
      if result.get("status") != "completed" or result.get("finish_reason") != "stop":
        raise ValueError("robot inference did not complete")
      action = action_object(result["text"])
      if (
        action.get("request_id") != key
        or action.get("snapshot_id") != snapshot["snapshot_id"]
      ):
        raise ValueError("model action context fence mismatch")
      current = self._fresh_snapshot(None, stopped)
      if current["capabilities"] != snapshot["capabilities"]:
        raise ValueError("robot control capability generation changed during inference")
      with self._guard:
        if goal != self._goal:
          previous = None
          continue  # A replacement goal fences every unsent action.
        if action.get("done") is True and set(action) == {
          "request_id",
          "snapshot_id",
          "done",
        }:
          self._state.update(state="model_done", verified_success=False)
          return
        if set(action) != {"request_id", "snapshot_id", "control_id", "payload"}:
          raise ValueError("invalid robot action fields")
        controls = snapshot["capabilities"].get("controls", [])
        matches = [
          control for control in controls if control["id"] == action["control_id"]
        ]
        if len(matches) != 1:
          raise ValueError("unknown or ambiguous control")
        control = matches[0]
        present = {member["id"] for member in current["members"]}
        if not all(member in present for member in control.get("prerequisites", [])):
          raise ValueError("control prerequisites unavailable")
        validate_control(
          control["schema"],
          action["payload"],
          max_payload_bytes=control.get("max_payload_bytes"),
        )
        if self._cancel.is_set() or stopped.is_set():
          raise InterruptedError("robot session stopped")
        if (
          "lease_ms" in action["payload"]
          and not 1 <= action["payload"]["lease_ms"] <= 1000
        ):
          raise ValueError("robot movement lease exceeds one second")
        self._last_control = control
        self._touched[control["dispatcher"]] = control
      # Reservation is atomic with the goal/Stop fence; socket I/O never holds
      # the status/goal lock. Stop then waits for this released call to settle.
      try:
        reply = self._command(control, key, action["payload"])
      except (OSError, ValueError, TypeError, KeyError) as error:
        self._record_action(
          goal,
          session,
          key,
          control["id"],
          action["payload"],
          {"ok": False, "outcome": "unknown", "error": str(error)[:512]},
        )
        raise
      self._record_action(goal, session, key, control["id"], action["payload"], reply)
      with self._guard:
        self._state.update(last_command=reply)
      if reply.get("outcome") != "completed" or reply.get("ok") is not True:
        raise ValueError("EOS command was rejected, failed or uncertain; no replay")
      # Fence on a read after settlement, then require a later publication.
      # This may wait one producer period; pre-command evidence is never reused.
      previous = self._fresh_snapshot(None, stopped)["snapshot_id"]
    with self._guard:
      self._state.update(state="iteration_limit", verified_success=False)

  def _record_action(
    self,
    goal: dict[str, Any],
    session: dict[str, Any],
    request_id: str,
    control_id: str,
    payload: dict[str, Any],
    receipt: dict[str, Any],
  ) -> None:
    evidence = action_feedback(
      goal,
      session["id"],
      session["iteration"],
      request_id,
      control_id,
      payload,
      receipt,
    )
    with self._guard:
      if goal != self._goal:
        return  # Settlement for a replaced goal cannot enter its successor.
      self._goal_submitted_commands += 1
      if receipt.get("ok") is True and receipt.get("outcome") == "completed":
        self._goal_completed_commands += 1
      self._last_action = evidence
      self._state["last_action"] = copy.deepcopy(evidence)

  def on_stop(self) -> None:
    self._cancel.set()
    self._wake.set()
    self._infer.stop()
