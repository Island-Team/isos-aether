"""One-shot plan admission, owner observation and execution evidence."""

from __future__ import annotations

import threading
from typing import TYPE_CHECKING, Any

from jsonschema.exceptions import ValidationError

from ei.core.system.owner_transport import eos_route_node
from ei.lib.node import Node, Publisher, Reject, Runtime, shared_payload
from ei.node.cognition.model.decision import parse_decision
from ei.node.mission.command.dispatch_contract import (
  STEP_CONTRACT,
  STEP_RECEIPT_CONTRACT,
)
from ei.node.mission.command.execute.plan import (
  command_event,
  execute_step,
  fresh_snapshot,
  preflight_plan,
  verify_current,
)
from ei.node.mission.command.robot_identity import motion_id
from ei.node.observation_routes import observation_routes, receipt_reader
from ei.node.system2_store import Record, System2Store, store_for

if TYPE_CHECKING:
  from ei.node.mission.command.execute import ExecuteSettings  # noqa: F401


def _dispatcher(snapshot: Record) -> str:
  controls = snapshot["capabilities"]["controls"]
  if len({c["id"] for c in controls}) != len(controls):
    raise ValueError("ambiguous control identity")
  dispatchers = {c["dispatcher"] for c in controls}
  if len(dispatchers) != 1:
    raise ValueError("execution requires one Dispatcher")
  dispatcher = dispatchers.pop()
  if (
    not isinstance(dispatcher, str)
    or dispatcher.split("/")[:-1] != ["eos", "dispatcher", "parts"]
    or not dispatcher.split("/")[-1]
  ):
    raise ValueError("Dispatcher must be owner-local")
  return dispatcher


class ExecuteRuntime(Node["ExecuteSettings"]):
  _direct_dispatcher: str | None = None
  step: Publisher
  _store: System2Store

  def _fresh_snapshot(
    self,
    previous: str | None,
    stopped: threading.Event,
    *,
    deadline: float | None = None,
  ) -> Record:
    current = fresh_snapshot(self, previous, stopped, deadline=deadline)
    if (
      current["robot_id"] != self._robot_id or _dispatcher(current) != self._dispatcher
    ):
      raise ValueError("robot or Dispatcher changed")
    return current

  def _bind_owner(
    self, owner: Any, runtime: Runtime, instance: Record, node_path: str
  ) -> None:
    self._store = store_for(owner, runtime)
    self._read, _, post, path, timeout, envelope, pieces = observation_routes(
      owner, instance, self.settings
    )
    source = instance["inputs"]["snapshot"]["node"]
    outputs = owner.cross_outputs.get(node_path, [])
    if (
      source != self._store.observation_source
      or len(outputs) != 1
      or outputs[0][1:] != ("step", "step")
      or outputs[0][0].split("/")[:-1] != [*pieces[:-3], "dispatcher", "parts"]
    ):
      raise ValueError("execution requires one step route on the observation owner")
    self._direct_dispatcher = eos_route_node(outputs[0][0], owner.eos_owner_instance_id)
    owner.cross_inputs.setdefault((node_path, "snapshot"), set()).add(
      (source, "snapshot")
    )

    def reader(dispatcher: str) -> Any:
      return receipt_reader(
        dispatcher, post, path, timeout, envelope, owner.run_id, owner.revision
      )

    self._reader = reader

  def on_start(self) -> None:
    self._guard = threading.RLock()
    self._cancel = threading.Event()
    self._busy = self._blocked = False
    self._used: set[str] = set()
    self._state: Record = {"state": "idle"}
    self._receipt = shared_payload(STEP_RECEIPT_CONTRACT["id"])
    self._step = shared_payload(STEP_CONTRACT["id"])

  def on_snapshot(self, value: Record) -> None:
    if (
      value["run_id"] != self.context.run_id
      or value["revision"] != self.context.revision
    ):
      raise Reject("execution snapshot run identity mismatch")

  def on_result(self, value: Record) -> None:
    key = value["request_id"]
    if (
      value["run_id"] != self.context.run_id
      or value["revision"] != self.context.revision
      or key.startswith("observe-")
      or value["status"] != "completed"
      or value.get("finish_reason") != "stop"
      or not value.get("text")
    ):
      return
    evidence = self._store.take(key)
    if evidence is None:
      return
    goal, snapshot = evidence
    with self._guard:
      if self._busy or self._blocked or self._cancel.is_set():
        self._store.put_execution(
          {
            "request_id": key,
            "goal_message_id": goal["message_id"],
            "state": "rejected",
            "error": "execution unavailable",
            "effect_verified": False,
          }
        )
        return
      self._busy = True
      self._state = {
        "request_id": key,
        "goal_message_id": goal["message_id"],
        "state": "checking",
        "effect_verified": False,
        "mission": {},
      }
      self._publish_state()
    self.spawn(key, lambda stopped: self._run(value, snapshot, stopped))

  def _run(self, value: Record, snapshot: Record, stopped: threading.Event) -> None:
    try:
      self.on_snapshot(snapshot)
      key = value["request_id"]
      decision = parse_decision(value["text"], key, snapshot["snapshot_id"])
      if decision.kind != "plan":
        raise ValueError("execution requires a plan")
      dispatcher = _dispatcher(snapshot)
      if self._direct_dispatcher is not None and self._direct_dispatcher != dispatcher:
        raise ValueError("snapshot Dispatcher does not match direct command route")
      if not self.settings.task_verify_effects and len(decision.steps) != 1:
        raise ValueError("receipt-only execution requires one step per goal")
      actions = [action for step in decision.steps for action in step.actions]
      controls = preflight_plan(snapshot, actions, self.settings.task_verify_effects)
      keys = [motion_id(key, index) for index in range(len(actions))]
      if (
        self._used.intersection(keys)
        or len(self._used) + len(keys) > self.settings.retained_commands
      ):
        raise ValueError("command identity already used or capacity exhausted")
      available = {
        member["id"]
        for member in snapshot["members"]
        if member["received_age_ms"] <= self.settings.max_snapshot_age_ms
      }
      batches: list[Record] = []
      offset = 0
      for index, step in enumerate(decision.steps):
        commands = []
        nodes = set()
        parts = set()
        for action in step.actions:
          control = controls[action.control_id]
          if control["node"] in nodes or control["part_port"] in parts:
            raise ValueError("step targets overlapping robot parts")
          nodes.add(control["node"])
          parts.add(control["part_port"])
          if not available.issuperset(control.get("prerequisites", [])):
            raise ValueError("plan prerequisites unavailable")
          if (
            "lease_ms" in action.payload
            and not 1 <= action.payload["lease_ms"] <= self.settings.max_lease_ms
          ):
            raise ValueError("movement lease exceeds configured bound")
          commands.append(command_event(control, keys[offset], action.payload))
          offset += 1
        batch: Record = {
          "protocol": "robot_step/1",
          "step_id": motion_id(key, len(actions) + index),
          "dispatcher": dispatcher,
          "actions": commands,
        }
        self._step.validate(batch)
        batches.append(batch)
      self._used.update(keys)
      self._robot_id = snapshot["robot_id"]
      self._dispatcher = dispatcher
      self._observe = self._reader(dispatcher)
      self._state["plan"] = {
        "id": key,
        "step_count": len(batches),
        "completed_steps": 0,
      }
      for index, (step, batch) in enumerate(zip(decision.steps, batches, strict=True)):
        self._state["state"] = "checking"
        self._state.pop("command_outcome", None)
        self._state["step"] = {
          "index": index + 1,
          "id": batch["step_id"],
          "actions": [
            {
              "action_id": command["event_id"],
              "control_id": action.control_id,
              "part_port": command["part_port"],
            }
            for action, command in zip(step.actions, batch["actions"], strict=True)
          ],
        }
        self._publish_state()
        current = self._fresh_snapshot(None, stopped)
        pending = actions if index == 0 else step.actions
        available = {member["id"] for member in current["members"]}
        for action in pending:
          control = controls[action.control_id]
          if not available.issuperset(control.get("prerequisites", [])):
            raise ValueError("plan prerequisites expired")
          verify_current(snapshot, current, control, action, initial=index == 0)
        execute_step(self, step.actions, current, batch, stopped)
        self._state["plan"]["completed_steps"] += 1
      verified = self.settings.task_verify_effects
      self._state.update(
        state="task_completed" if verified else "accepted", effect_verified=verified
      )
    except (
      OSError,
      ValueError,
      TypeError,
      KeyError,
      IndexError,
      ValidationError,
    ) as error:
      cancelled = stopped.is_set() or self._cancel.is_set()
      self._blocked = (
        "command_outcome" in self._state
        or self._state.get("plan", {}).get("completed_steps", 0) > 0
      )
      self._state.update(
        state="cancelled" if cancelled else "failed", error=str(error)[:256]
      )
    finally:
      with self._guard:
        self._publish_state()
        self._busy = False

  def _publish_state(self) -> None:
    self._store.put_execution(self._state)

  def _read_receipt(self) -> Record | None:
    receipt = self._observe()
    if receipt is None:
      return None
    self._receipt.validate(receipt)
    if receipt["dispatcher"] != self._dispatcher:
      raise ValueError("receipt Dispatcher mismatch")
    return receipt

  def on_stop(self) -> None:
    self._cancel.set()
