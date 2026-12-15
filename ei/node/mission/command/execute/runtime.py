"""One-shot plan admission, owner observation and execution evidence."""

from __future__ import annotations

import threading
from typing import TYPE_CHECKING, Any

from jsonschema.exceptions import ValidationError

from ei.core.system.owner_transport import eos_route_node
from ei.lib.node import Node, Publisher, Reject, Runtime, shared_payload
from ei.node.mission.command.dispatch_contract import COMMAND_CONTRACT, RECEIPT_CONTRACT
from ei.node.mission.command.execute.plan import (
  command_event,
  execute_action,
  fresh_snapshot,
  preflight_plan,
  verify_current,
)
from ei.node.mission.command.robot_identity import motion_id
from ei.node.cognition.model.decision import parse_decision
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
  command: Publisher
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
      or outputs[0][2] != "command"
      or (outputs[0][1], outputs[0][0].split("/")[:-1])
      not in (
        ("command", [*pieces[:-3], "interface", "ingress"]),
        ("request", [*pieces[:-3], "dispatcher", "parts"]),
      )
    ):
      raise ValueError("execution requires one command route on the observation owner")
    target, input_name, _ = outputs[0]
    self._direct_dispatcher = (
      eos_route_node(target, owner.eos_owner_instance_id)
      if input_name == "request"
      else None
    )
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
    self._receipt = shared_payload(RECEIPT_CONTRACT["id"])
    self._command = shared_payload(COMMAND_CONTRACT["id"])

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
      }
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
      actions = decision.actions
      controls = preflight_plan(snapshot, actions, self.settings.task_verify_effects)
      keys = [motion_id(key, index) for index in range(len(actions))]
      if (
        self._used.intersection(keys)
        or len(self._used) + len(keys) > self.settings.retained_commands
      ):
        raise ValueError("command identity already used or capacity exhausted")
      available = {
        m["id"]
        for m in snapshot["members"]
        if m["received_age_ms"] <= self.settings.max_snapshot_age_ms
      }
      for action, command_id in zip(actions, keys, strict=True):
        control = controls[action.control_id]
        self._command.validate(command_event(control, command_id, action.payload))
        if not available.issuperset(control.get("prerequisites", [])):
          raise ValueError("plan prerequisites unavailable")
        if (
          "lease_ms" in action.payload
          and not 1 <= action.payload["lease_ms"] <= self.settings.max_lease_ms
        ):
          raise ValueError("movement lease exceeds configured bound")
      self._used.update(keys)
      self._robot_id = snapshot["robot_id"]
      self._dispatcher = dispatcher
      self._observe = self._reader(dispatcher)
      for index, action in enumerate(actions):
        current = self._fresh_snapshot(None, stopped)
        if index == 0:
          available = {m["id"] for m in current["members"]}
          for pending in actions[1:]:
            if not available.issuperset(
              controls[pending.control_id].get("prerequisites", [])
            ):
              raise ValueError("plan prerequisites expired")
            verify_current(
              snapshot, current, controls[pending.control_id], pending, initial=True
            )
        verify_current(
          snapshot, current, controls[action.control_id], action, initial=index == 0
        )
        execute_action(self, action, current, keys[index], stopped, self._submit)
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
      self._blocked = "command_outcome" in self._state
      self._state.update(
        state="cancelled" if cancelled else "failed", error=str(error)[:256]
      )
    finally:
      with self._guard:
        self._store.put_execution(
          {
            name: self._state[name]
            for name in (
              "request_id",
              "goal_message_id",
              "state",
              "action_history",
              "effect_verified",
              "command_outcome",
              "error",
            )
            if name in self._state
          }
        )
        self._busy = False

  def _submit(self, control: Record, key: str, payload: Record) -> None:
    self.command.publish(command_event(control, key, payload))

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
