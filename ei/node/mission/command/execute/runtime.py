"""Execute one current Plan step through the applied EOS bindings."""

from __future__ import annotations

import threading
import time
from typing import TYPE_CHECKING, Any

from jsonschema.exceptions import ValidationError

from ei.core.system.owner_transport import eos_route_node
from ei.lib.clock import utc_timestamp
from ei.lib.node import Node, Publisher, Reject, shared_payload
from ei.lib.node.endpoints import EndpointContext
from ei.node.cognition.model.decision import TaskAction, declared_checks
from ei.node.mission.command.dispatch_contract import (
  STEP_CONTRACT,
  STEP_RECEIPT_CONTRACT,
)
from ei.node.mission.command.execute.plan import (
  command_event,
  execute_step,
  fresh_snapshot,
  validate_control,
)
from ei.node.mission.command.robot_identity import motion_id
from ei.node.mission.mission import event, event_data
from ei.node.observation_routes import observation_routes, receipt_reader

if TYPE_CHECKING:
  from ei.node.mission.command.execute import ExecuteSettings  # noqa: F401


def _step_identity(step: dict) -> dict:
  return {
    key: step[key]
    for key in ("task_id", "task_instance_id", "step_id", "dispatch_id")
    if key in step
  }


class ExecuteRuntime(Node["ExecuteSettings"]):
  step: Publisher
  current: Publisher
  speech: Publisher

  def _bind_owner(self, owner: Any, runtime: Any, instance: dict, path: str) -> None:
    self._path = path
    self._read, _, post, owner_path, timeout, envelope, _ = observation_routes(
      owner, instance, self.settings
    )
    instance_id = owner.eos_owner_instance_id
    source = instance["inputs"]["snapshot"]["node"]
    routes = owner.cross_outputs.get(path, [])
    dispatchers = [
      target for target, port, output in routes if (port, output) == ("step", "step")
    ]
    speakers = [
      target for target, port, output in routes if (port, output) == ("text", "speech")
    ]
    if (
      len(dispatchers) != 1
      or len(speakers) > 1
      or len(routes) != len(dispatchers) + len(speakers)
    ):
      raise ValueError(
        "Execution requires one EOS Dispatcher and at most one speaker route."
      )
    target = dispatchers[0]
    self._speech_bound = bool(speakers and eos_route_node(speakers[0], instance_id))
    self._dispatcher = eos_route_node(target, instance_id)
    owner.cross_inputs.setdefault((path, "snapshot"), set()).add((source, "snapshot"))
    artifact = owner.mission_profile
    raw = artifact["profile_raw"]
    self._robot_id = raw["robot"]["id"]
    legacy = artifact.get("legacy_control_policies", {})
    descriptors = {value["id"]: value for value in raw["data_types"]}
    self._controls: dict[str, tuple[dict, dict, dict | None]] = {}
    for control in raw["controls"]:
      if control["dispatcher"] != target or control["snapshot_node"] != source:
        continue
      callable_name = control["callable"]
      local = {
        **control,
        "dispatcher": self._dispatcher,
        "node": eos_route_node(control["node"], instance_id),
      }
      self._controls[callable_name] = (
        local,
        descriptors[control["data_type"]],
        legacy.get(callable_name),
      )
    self._observe = receipt_reader(
      self._dispatcher,
      post,
      owner_path,
      timeout,
      envelope,
      owner.run_id,
      owner.revision,
    )

  def on_start(self) -> None:
    self._cancel = threading.Event()
    self._guard = threading.Lock()
    self._accepted = None
    self._outcome_uncertain = False
    self._step_contract = shared_payload(STEP_CONTRACT["id"])
    self._receipt_contract = shared_payload(STEP_RECEIPT_CONTRACT["id"])

  def on_snapshot(self, value: dict) -> None:
    if (
      value["run_id"] != self.context.run_id
      or value["revision"] != self.context.revision
      or value["robot_id"] != self._robot_id
    ):
      raise Reject("Execution snapshot identity mismatch.")

  def reject_event(self, record: dict) -> None:
    raise Reject("Submit steps through the execute_step action.")

  def execute_action(self, record: dict, operation: EndpointContext) -> dict:
    step = event_data(record, "step")
    with self._guard:
      busy = self._accepted is not None or self._cancel.is_set()
      if not busy:
        self._accepted = step["dispatch_id"]
    if busy:
      return self._publish_result(
        {
          **_step_identity(step),
          "status": "rejected",
          "error": "Execution is busy or stopping.",
        },
        operation.cancel,
      )
    if any(action["callable"] == "speak" for action in step["actions"]):
      return self._speak(step, operation)
    return self._run(step, operation.cancel, operation.deadline)

  def _speak(self, step: dict, operation: EndpointContext) -> dict:
    result = {**_step_identity(step), "effect_verified": False}
    status = "rejected"
    try:
      if not self._speech_bound or len(step["actions"]) != 1:
        raise ValueError("Speech requires a bound speaker and a step of its own.")
      arguments = step["actions"][0]["arguments"]
      if (
        set(arguments) != {"text"}
        or not isinstance(text := arguments["text"], str)
        or not text.strip()
      ):
        raise ValueError("Speech requires one nonblank text value.")
      message = {
        "message_id": step["dispatch_id"],
        "source_id": self._path,
        "source_time": utc_timestamp(),
        "sequence": 0,
        "text": text,
      }
      shared_payload("text_message@v0.1").validate(message)
      if (
        operation.cancel.is_set()
        or self._cancel.is_set()
        or time.monotonic() >= operation.deadline
      ):
        raise ValueError("Speech was cancelled before publication.")
      status = "unknown"
      self.speech.publish(message)
      status = "completed"
    except (Reject, ValueError, ValidationError) as error:
      result["error"] = str(error)
    finally:
      with self._guard:
        self._accepted = None
    result["status"] = status
    result["actions"] = [{"control_id": "speak", "command_outcome": status}]
    return self._publish_result(result, operation.cancel)

  def _fresh_snapshot(
    self,
    previous: str | None,
    stopped: threading.Event,
    *,
    deadline: float | None = None,
  ) -> dict:
    return fresh_snapshot(self, previous, stopped, deadline=deadline)

  def _read_receipt(self) -> dict | None:
    receipt = self._observe()
    if receipt:
      self._receipt_contract.validate(receipt)
    return receipt

  def _run(self, step: dict, stopped: threading.Event, deadline: float) -> dict:
    result = _step_identity(step)
    self._state: dict[str, Any] = {
      "command_outcome": "rejected",
      "action_history": [],
    }
    try:
      if self._outcome_uncertain:
        raise ValueError(
          "Dispatcher outcome is uncertain. Stop the deployment to recover."
        )
      snapshot = self._fresh_snapshot(None, stopped, deadline=deadline)
      actions, commands = self._prepare(step, snapshot)
      batch = {
        "protocol": "robot_step/1",
        "step_id": step["dispatch_id"],
        "dispatcher": self._dispatcher,
        "actions": commands,
      }
      self._step_contract.validate(batch)
      self._state["action_history"] = [
        {
          "action_id": command["event_id"],
          "control_id": action.control_id,
          "part_port": command["part_port"],
          "command_outcome": "not_dispatched",
          "effect_verified": False,
        }
        for action, command in zip(actions, commands, strict=True)
      ]
      self.current.publish(
        event(
          "step",
          {
            **_step_identity(step),
            "status": "prepared",
            "actions": [
              {**request, **metadata}
              for request, metadata in zip(
                step["actions"], self._state["action_history"], strict=True
              )
            ],
          },
        )
      )
      receipt = execute_step(self, actions, snapshot, batch, stopped, deadline=deadline)
      result.update(
        status="completed",
        receipt=receipt,
        effect_verified=all(
          action["effect_verified"] for action in self._state["action_history"]
        ),
      )
    except (
      OSError,
      TypeError,
      ValueError,
      KeyError,
      IndexError,
      ValidationError,
    ) as error:
      message = (
        "Control arguments or step do not match the applied schema."
        if isinstance(error, ValidationError)
        else str(error)
      )
      result.update(
        status=self._state["command_outcome"], error=message, effect_verified=False
      )
      if "receipt" in self._state:
        result["receipt"] = self._state["receipt"]
    finally:
      result["actions"] = self._state["action_history"]
      with self._guard:
        self._outcome_uncertain |= self._state["command_outcome"] == "unknown"
        self._accepted = None
    return self._publish_result(result, stopped)

  def _publish_result(self, result: dict, stopped: threading.Event) -> dict:
    record = event("step_result", result)
    if not stopped.is_set() and not self._cancel.is_set():
      try:
        self.current.publish(record)
      except Reject:
        self.logger.warning("execution_record_publication_failed")
    return record

  def _prepare(self, step: dict, snapshot: dict) -> tuple[list[TaskAction], list[dict]]:
    available = {entry["id"] for entry in snapshot["members"]}
    live = {entry["id"]: entry for entry in snapshot["capabilities"]["controls"]}
    actions, commands, targets, parts = [], [], set(), set()
    for index, action in enumerate(step["actions"]):
      if action["callable"] not in self._controls:
        raise ValueError(
          "Control is outside this Execution node's applied Dispatcher route."
        )
      control, descriptor, legacy = self._controls[action["callable"]]
      selected = live.get(control["id"], {})
      route_keys = ("node", "port", "dispatcher", "part_port", "prerequisites")
      if any(selected.get(key) != control[key] for key in route_keys):
        raise ValueError("Live control is unavailable or differs from Apply.")
      if legacy is None:
        if selected.get("binding_digest") != control["binding_digest"]:
          raise ValueError("Live control binding differs from Apply.")
      elif selected.get("schema") != legacy["argument_schema"]:
        raise ValueError("Live command policy differs from Apply.")
      if not available.issuperset(control["prerequisites"]):
        raise ValueError("Required current observations are unavailable.")
      if control["node"] in targets or control["part_port"] in parts:
        raise ValueError("A step must target distinct hardware for each action.")
      targets.add(control["node"])
      parts.add(control["part_port"])
      arguments = action["arguments"]
      validate_control(
        descriptor["schema"], arguments, max_payload_bytes=control["max_payload_bytes"]
      )
      if legacy is not None:
        validate_control(legacy["argument_schema"], arguments)
      checks = (
        declared_checks(selected, arguments)
        if selected.get("completion_checks")
        else []
      )
      actions.append(
        TaskAction(control_id=control["id"], payload=arguments, checks=checks)
      )
      commands.append(
        command_event(control, motion_id(step["dispatch_id"], index), arguments)
      )
    return actions, commands

  def on_stop(self) -> None:
    self._cancel.set()
