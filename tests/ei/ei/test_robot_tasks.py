"""Task admission and real SDK Context/Bridge feedback without hardware I/O."""

from __future__ import annotations

import copy
import json
import threading
import time

import pytest
from ei.node.bridge.command.dispatch_event import EventCommandDispatch
from ei.node.cognition.context.robot_event import EventRobotContext
from ei.node.cognition.context.robot_task import (
  EvidenceCheck,
  changed_evidence,
  checks_match,
  parse_decision,
  same_measurements,
)
from ei.node.cognition.model.compact import parse as parse_context
from pydantic import ValidationError
from tests.ei.ei.test_explicit_robot_chain import runtime
from tests.ei.ei.test_robot_control import (
  goal,
  model,  # noqa: F401
  snapshot,
)


def decision(key, snap, *, kind="plan"):
  return {
    "protocol": "robot_task/1",
    "request_id": key,
    "snapshot_id": snap,
    "kind": kind,
    "observation": "lift position is measured; holding is unknown",
    "message": "How far?" if kind == "clarify" else "Raise the lift",
    "actions": []
    if kind != "plan"
    else [
      {
        "control_id": "lift",
        "payload": {"lift": 0.1, "lease_ms": 50},
        "checks": [
          {
            "member_id": "lift",
            "pointer": "/position_m",
            "operation": "near",
            "value": 0.1,
            "tolerance": 0.001,
          }
        ],
      }
    ],
  }


def wait_until(predicate, timeout=3):
  deadline = time.monotonic() + timeout
  while time.monotonic() < deadline:
    if predicate():
      return
    time.sleep(0.005)
  raise AssertionError("task did not reach expected state")


class Chain:
  def __init__(
    self,
    *,
    clarify=False,
    outcome="completed",
    update=True,
    hold=None,
    verify_effects=True,
  ):
    self.position = 0.0
    self.sequence = 0
    self.requests = []
    self.commands = []
    self.model_cancellations = []
    self.clarify = clarify
    self.outcome = outcome
    self.update = update
    self.hold = hold
    self.reply_transform = lambda reply: reply
    self.nodes = {}
    self.nodes["bridge"] = runtime(EventCommandDispatch, self.bridge_output)
    self.nodes["context"] = runtime(
      EventRobotContext,
      self.context_output,
      {
        "task_control": True,
        "task_verify_effects": verify_effects,
        "task_verification_seconds": 0.1,
        "feedback_timeout_seconds": 1,
        "observation_timeout_seconds": 0.1,
        "poll_interval_seconds": 0.01,
        "task_queue_capacity": 2,
      },
    )
    self.host = self.nodes["context"].node
    self.host.bind(
      self.read,
      lambda *_: (_ for _ in ()).throw(AssertionError("hidden hardware command")),
    )

  def read(self):
    self.sequence += 1
    value = snapshot(self.sequence)
    value["members"][0]["payload"]["position_m"] = self.position
    return value

  def context_output(self, event):
    port, value = event["port"], event["payload"]
    if port in {"snapshot", "intent", "arm", "decision", "cancel"}:
      target = {"arm": "context", "decision": "text", "cancel": "stop"}.get(port, port)
      self.nodes["bridge"].input({"port": target, "payload": value})
    if port == "request":
      request = value
      value = {
        "message_id": request["request_id"],
        "source_id": "context",
        "source_time": "2026-11-23T00:00:00Z",
        "sequence": len(self.requests) + 1,
        "text": "",
      }
      self.requests.append(request)
      if "model" in self.nodes:
        self.nodes["model"].input({"port": "request", "payload": request})
        return
      data = parse_context(request["messages"][-1]["content"])
      reply = decision(
        value["message_id"],
        data["snapshot_id"],
        kind=(
          "clarify"
          if self.clarify and len(self.requests) == 1
          else "done"
          if not self.host.settings.task_verify_effects and self.commands
          else "plan"
        ),
      )
      if self.hold is not None:
        self.hold.wait(1)
      self.nodes["context"].input(
        {
          "port": "answer",
          "payload": {**value, "text": json.dumps(self.reply_transform(reply))},
        }
      )
    if port == "model_cancel":
      self.model_cancellations.append(value)
      if "model" in self.nodes:
        self.nodes["model"].input({"port": "cancel", "payload": value})

  def bridge_output(self, event):
    value = event["payload"]
    if event["port"] == "feedback":
      self.nodes["context"].input({"port": "feedback", "payload": value})
    elif event["port"] == "command":
      self.commands.append(value)
      if value["op"] == "command":
        if self.update:
          self.position = 0.1
        receipt = {
          "event_id": value["event_id"],
          "ok": self.outcome == "completed",
          "outcome": self.outcome,
          "dispatcher": value["dispatcher"],
          "error": None,
        }
      else:
        receipt = {
          "event_id": value["event_id"],
          "ok": True,
          "outcome": "stopped",
          "dispatcher": value["dispatcher"],
          "error": None,
        }
      self.nodes["context"].input({"port": "receipt", "payload": receipt})

  def submit(self, text="raise by 0.1 metres", sequence=1):
    self.nodes["context"].input(
      {
        "port": "goal",
        "payload": {**goal(text), "message_id": f"g{sequence}", "sequence": sequence},
      }
    )

  def start(self):
    self.nodes["context"].input({"port": "start", "payload": {"request_id": "session"}})

  def close(self):
    for node in reversed(list(self.nodes.values())):
      node.stop()


def test_task_verifies_effect_through_existing_event_bridge():
  chain = Chain()
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "task_completed")
    state = chain.host.status()
    assert state["effect_verified"] is True
    assert state["verified_success"] is False
    assert state["last_verification"]["receipt_id"] == chain.commands[0]["event_id"]
    assert len(chain.requests) == 1
    assert len(chain.commands) == 1
    from ei.node.bridge.command.robot_identity import canonical_id

    assert canonical_id(chain.commands[0]["event_id"])
  finally:
    chain.close()


def test_standing_delivery_receipt_waits_for_new_physical_posture():
  chain = Chain(update=False)
  read = chain.read

  def posture_snapshot():
    value = read()
    control = value["capabilities"]["controls"][0]
    control["schema"] = {
      "type": "object",
      "properties": {"posture": {"enum": ["stand"]}},
      "required": ["posture"],
      "additionalProperties": False,
    }
    control.pop("stop_payload", None)
    value["members"][0]["payload"] = {
      "posture": "standing" if chain.position else "prone"
    }
    return value

  def standing_plan(reply):
    action = reply["actions"][0]
    action["payload"] = {"posture": "stand"}
    action["checks"] = [
      {
        "member_id": "lift",
        "pointer": "/posture",
        "operation": "equals",
        "value": "standing",
      }
    ]
    return reply

  chain.host.bind(
    posture_snapshot,
    lambda *_: (_ for _ in ()).throw(AssertionError("hidden hardware command")),
  )
  chain.host.settings.task_verification_seconds = 1
  chain.reply_transform = standing_plan
  try:
    chain.submit("stand up")
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "verifying")
    assert chain.host.status().get("effect_verified") is not True
    assert len(chain.commands) == 1
    chain.position = 1
    wait_until(lambda: chain.host.status()["state"] == "task_completed")
    assert chain.commands[0]["payload"] == {"posture": "stand"}
    assert chain.host.status()["effect_verified"] is True
  finally:
    chain.close()


def test_clarification_does_not_move_and_reply_does_not_create_another_task():
  chain = Chain(clarify=True)
  try:
    chain.submit("raise")
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "awaiting_clarification")
    assert not chain.commands
    chain.submit("ordinary later task", sequence=2)
    assert len(chain.host.status()["queued_tasks"]) == 1
    key = chain.host.status()["clarification_request_id"]
    chain.submit(
      json.dumps(
        {"protocol": "robot_clarification/1", "request_id": key, "text": "0.1 metres"}
      ),
      sequence=3,
    )
    wait_until(lambda: len(chain.host.status()["task_history"]) == 2)
    assert len(chain.requests) == 3
    assert "0.1 metres" in chain.requests[1]["messages"][-2]["content"]
    assert [h["message_id"] for h in chain.host.status()["task_history"]] == [
      "g1",
      "g2",
    ]
    assert len({c["event_id"] for c in chain.commands}) == len(chain.commands)
  finally:
    chain.close()


@pytest.mark.parametrize(
  ("outcome", "update"), [("unknown", True), ("rejected", False), ("completed", False)]
)
def test_failure_or_unverified_effect_never_replays_or_drains_queue(outcome, update):
  chain = Chain(clarify=True, outcome=outcome, update=update)
  try:
    chain.submit("raise")
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "awaiting_clarification")
    key = chain.host.status()["clarification_request_id"]
    chain.submit("next task", sequence=2)
    chain.submit(
      json.dumps(
        {"protocol": "robot_clarification/1", "request_id": key, "text": "0.1 metres"}
      ),
      sequence=3,
    )
    wait_until(lambda: chain.host.status()["state"] == "failed")
    assert len(chain.commands) == 1
    assert len(chain.host.status()["queued_tasks"]) == 1
    assert chain.host.status().get("effect_verified") is not True
  finally:
    chain.close()


def test_strict_task_answer_rejects_stale_identity_extra_keys_and_mixed_clarification():
  value = decision("r", "s")
  assert parse_decision(json.dumps(value), "r", "s").kind == "plan"
  for changed in (
    {**value, "request_id": "old"},
    {**value, "extra": True},
    {**value, "kind": "clarify"},
  ):
    with pytest.raises(ValueError):
      parse_decision(json.dumps(changed), "r", "s")
  with pytest.raises(ValueError):
    parse_decision('{"request_id":"r","request_id":"r"}', "r", "s")
  with pytest.raises(ValidationError):
    EvidenceCheck(member_id="lift", pointer="/position_m", operation="near", value=True)


def test_new_aggregate_snapshot_is_not_fresh_source_evidence():
  old = snapshot()
  new = copy.deepcopy(old)
  new["snapshot_id"] = "new-aggregate"
  checks = [
    EvidenceCheck(member_id="lift", pointer="/position_m", operation="near", value=0.0)
  ]
  assert checks_match(new, checks)
  assert not changed_evidence(old, new, checks)
  new["members"][0]["cursor"]["sequence"] = 1
  assert changed_evidence(old, new, checks)
  new["members"][0]["source_node"] = "other"
  assert not changed_evidence(old, new, checks)


def test_stop_during_model_request_fences_late_answer_and_future_start():
  hold = threading.Event()
  chain = Chain(hold=hold)
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: len(chain.requests) == 1)
    chain.nodes["context"].input({"port": "stop", "payload": {"request_id": "stop"}})
    hold.set()
    wait_until(lambda: chain.host.status().get("operator_stopped") is True)
    assert not [c for c in chain.commands if c["op"] == "command"]
    assert chain.model_cancellations == [
      {"request_id": chain.requests[0]["request_id"]}
    ]
    with pytest.raises(ValueError):
      chain.start()
  finally:
    hold.set()
    chain.close()


def test_queue_capacity_duplicate_admission_and_stale_clarification():
  chain = Chain(clarify=True)
  try:
    chain.submit("raise")
    chain.submit("raise")
    assert len(chain.host.status()["queued_tasks"]) == 1
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "awaiting_clarification")
    chain.submit("next", sequence=2)
    chain.submit("third", sequence=3)
    with pytest.raises(ValueError, match="queue"):
      chain.submit("fourth", sequence=4)
    with pytest.raises(ValueError, match="clarification"):
      chain.submit(
        json.dumps(
          {
            "protocol": "robot_clarification/1",
            "request_id": "old",
            "text": "0.1 metres",
          }
        ),
        sequence=4,
      )
    assert not chain.commands
  finally:
    chain.close()


def test_changed_measurement_during_inference_cannot_release_old_plan():
  hold = threading.Event()
  chain = Chain(hold=hold)
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: len(chain.requests) == 1)
    chain.position = 0.05
    hold.set()
    wait_until(lambda: chain.host.status()["state"] == "failed")
    assert not chain.commands
    assert "changed" in chain.host.status()["error"]
  finally:
    hold.set()
    chain.close()


def test_invalid_later_action_rejects_whole_plan_before_any_motion():
  chain = Chain()

  def invalid_plan(reply):
    reply["actions"].append(
      {**copy.deepcopy(reply["actions"][0]), "payload": {"lift": 999, "lease_ms": 50}}
    )
    return reply

  chain.reply_transform = invalid_plan
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "failed")
    assert not chain.commands
  finally:
    chain.close()


def test_task_uses_one_openai_compatible_http_request_for_goal_and_observation(model):  # noqa: F811
  from ei.node.cognition.model.openai import OpenAIInference

  port, state, _entered, _release = model
  state["reply"] = lambda data: decision(data["request_id"], data["snapshot_id"])
  chain = Chain()
  chain.nodes["model"] = runtime(
    OpenAIInference,
    lambda event: (
      chain.nodes["context"].input(
        {
          "port": "answer" if event["port"] == "text" else "model_result",
          "payload": event["payload"],
        }
      )
      if event["port"] in {"text", "result"}
      else None
    ),
    {"port": port, "model": "test"},
  )
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: chain.host.status()["state"] in {"task_completed", "failed"})
    assert chain.host.status()["state"] == "task_completed", chain.host.status()
    assert len(state["requests"]) == 1
    request = state["requests"][0]
    assert "robot_task/2" in request["messages"][0]["content"]
    assert "raise by 0.1 metres" in json.dumps(request["messages"])
    assert "position_m" in request["messages"][-1]["content"]
    assert len(chain.commands) == 1
  finally:
    chain.close()


def test_owner_input_preserves_queue_rejection_reason_for_the_webpage():
  from types import SimpleNamespace

  from ei.node.bridge.command.robot_owner import robot_input

  chain = Chain()
  try:
    chain.submit("first")
    chain.submit("second", sequence=2)
    owner = SimpleNamespace(
      run_id="run",
      revision="a" * 64,
      data_closed_run=None,
      custom_nodes={"ei/cognition/context/robot": chain.nodes["context"]},
    )
    status, reply = robot_input(
      {
        "schema_version": 1,
        "core": "ei",
        "op": "robot-input",
        "run_id": "run",
        "revision": "a" * 64,
        "node": "ei/cognition/context/robot",
        "port": "goal",
        "payload": {**goal("third"), "message_id": "g3", "sequence": 3},
      },
      owner,
    )
    assert status == 422
    assert reply == {"error": "robot_input_rejected", "reason": "task queue is full"}
    assert not chain.commands
  finally:
    chain.close()


def test_task_graph_uses_admitted_ei_local_routes_and_feedback_ports():
  from pathlib import Path

  from ei.core.system.setup import _validate_ei_graph

  root = Path(__file__).resolve().parents[3]
  saved = json.loads((root / "config/graph-pool/demo-mujoco.nodes.json").read_text())
  nodes = saved["nodes"]
  context = "ei/cognition/context/robot"
  bridge = "ei/bridge/command/dispatch"
  model_path = "ei/cognition/model/llama"
  nodes[context]["settings"].update(task_control=True, target_control=False)
  nodes[bridge]["settings"]["target_control"] = False
  nodes[model_path]["settings"]["input_protocol"] = "model_input/1"
  nodes[context]["inputs"]["answer"] = {"node": model_path, "output": "text"}
  nodes[context]["inputs"]["model_result"] = {"node": model_path, "output": "result"}
  nodes[bridge]["inputs"]["context"] = {"node": context, "output": "arm"}
  nodes[bridge]["inputs"]["text"] = {"node": context, "output": "decision"}
  nodes[model_path]["inputs"].pop("text", None)
  nodes[model_path]["inputs"]["request"] = {"node": context, "output": "request"}
  nodes[model_path]["inputs"]["cancel"] = {"node": context, "output": "model_cancel"}
  layers = {}
  for path, node in nodes.items():
    if not path.startswith("ei/"):
      continue
    _, layer, group, name = path.split("/")
    layers.setdefault(layer, {"groups": {}})["groups"].setdefault(group, {"nodes": {}})[
      "nodes"
    ][name] = node
  _validate_ei_graph({"version": "0.2.1", "cores": {"ei": {"layers": layers}}})


@pytest.mark.parametrize("operation", ["at_least", "at_most"])
def test_threshold_baseline_allows_roundoff_but_fences_motion_and_crossings(operation):
  def measured(value):
    return {"members": [{"id": "hand", "payload": {"value": value}}]}

  check = EvidenceCheck(
    member_id="hand", pointer="/value", operation=operation, value=88
  )
  initial = measured(0.3666876773804)
  assert same_measurements(initial, measured(0.36668767738042), [check])
  assert not same_measurements(initial, measured(0.367), [check])
  assert not same_measurements(
    measured(87.99999999999999), measured(88.00000000000001), [check]
  )
  assert not checks_match(
    measured(87.99999999999999), [check.model_copy(update={"operation": "at_least"})]
  )
