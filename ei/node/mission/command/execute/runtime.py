"""Execute one current Plan step through the applied EOS bindings."""

from __future__ import annotations

import threading
from typing import TYPE_CHECKING, Any

from jsonschema.exceptions import ValidationError

from ei.core.system.owner_transport import eos_route_node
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


class ExecuteRuntime(Node["ExecuteSettings"]):
  step: Publisher
  current: Publisher

  def _bind_owner(self, owner: Any, runtime: Any, instance: dict, path: str) -> None:
    self._read, _, post, owner_path, timeout, envelope, _ = observation_routes(
      owner, instance, self.settings
    )
    instance_id = owner.eos_owner_instance_id
    source = instance["inputs"]["snapshot"]["node"]
    routes = owner.cross_outputs.get(path, [])
    if len(routes) != 1 or routes[0][1:] != ("step", "step"):
      raise ValueError("Execution requires exactly one EOS Dispatcher route.")
    target = routes[0][0]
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
      if self._accepted is not None or self._cancel.is_set():
        return event(
          "step_result",
          {
            **{key: step[key] for key in ("task_id", "step_id", "dispatch_id")},
            "status": "rejected",
            "error": "Execution already has a current step.",
          },
        )
      self._accepted = step["dispatch_id"]
    return self._run(step, operation.cancel, operation.deadline)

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
    result = {key: step[key] for key in ("task_id", "step_id", "dispatch_id")}
    self._state: dict[str, Any] = {
      "command_outcome": "rejected",
      "step": {"actions": []},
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
      self._state["step"]["actions"] = [
        {"action_id": command["event_id"]} for command in commands
      ]
      receipt = execute_step(self, actions, snapshot, batch, stopped, deadline=deadline)
      proof = self._state["action_history"]
      result.update(
        status="completed",
        receipt=receipt,
        effect_verified=all(action["effect_verified"] for action in proof),
        actions=proof,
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
    finally:
      with self._guard:
        self._outcome_uncertain |= self._state["command_outcome"] == "unknown"
        self._accepted = None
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
    actions, commands, targets = [], [], set()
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
      if control["node"] in targets:
        raise ValueError("A step must target distinct hardware for each action.")
      targets.add(control["node"])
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
