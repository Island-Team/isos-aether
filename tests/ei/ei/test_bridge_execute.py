"""Exercise Mission step admission against a run-fenced EOS observation stub."""

from copy import deepcopy
from types import SimpleNamespace

import pytest
from isos_foundation.identity import child_id, new_id

from ei.lib.node import Runtime, compile_node
from ei.lib.node.types import NodeContext
from ei.node.cognition.model.compact import render
from ei.node.mission.command.execute import Execute
from ei.node.system2_store import System2Store
from tests.ei.ei.system2_fixtures import decision, goal, snapshot, wait_until

SOURCE = "eos/primary/pool/status/status"
TARGET = "eos/primary/dispatcher/parts/lift"
NODE = "ei/mission/command/execute"
DISPATCHER = "eos/dispatcher/parts/lift"
REVISION = "a" * 64


P1, P2 = new_id(), new_id()


class Harness:
  def __init__(self, *, target=TARGET, source=SOURCE, **settings):
    self.store = System2Store(source, "run", REVISION)
    self.commands = []
    self.sample = snapshot()
    self.receipt = None
    instance = {
      "settings": {"poll_interval_seconds": 0.01, **settings},
      "inputs": {
        "snapshot": {"node": SOURCE, "output": "snapshot"},
        "result": {"node": "parent", "output": "decision"},
      },
    }
    self.runtime = Runtime(
      Execute,
      compile_node(Execute),
      NodeContext(instance, "run", REVISION),
      self.emit,
    )
    self.owner = SimpleNamespace(
      run_id="run",
      revision=REVISION,
      data_closed_run=None,
      eos_owner_instance_id="primary",
      eos_owner_path="mock",
      post_eos_owner=self.observe,
      cross_inputs={},
      cross_outputs={NODE: [(target, "step", "step")]},
      custom_nodes={
        "parent": SimpleNamespace(
          node=SimpleNamespace(system2_parent="", _system2_store=self.store)
        )
      },
    )
    self.runtime.node._bind_owner(self.owner, self.runtime, instance, NODE)
    self.runtime.start()

  def emit(self, event):
    assert event["port"] == "step"
    self.commands.append(event["payload"])

  def observe(self, path, route, data, *, timeout):
    assert path == "mock" and route == "/v1/observe"
    assert data["run_id"] == "run" and data["revision"] == REVISION
    if data["node"] == DISPATCHER:
      assert data["port"] == "step_receipt"
      if self.receipt is None:
        return 404, {"error": "observer_not_declared"}
      output = {"port": "step_receipt", "payload": self.receipt}
    else:
      assert data["node"] == "eos/pool/status/status"
      output = {"port": "snapshot", "payload": self.sample}
    return 200, {
      "ok": True,
      "run_id": "run",
      "revision": REVISION,
      "outputs": [{"node": data["node"], "output": output}],
    }

  def send(self, plan, **overrides):
    self.runtime.input(
      {
        "port": "result",
        "payload": {
          "request_id": P1,
          "run_id": "run",
          "revision": REVISION,
          "model": "test",
          "status": "completed",
          "finish_reason": "stop",
          "text": render(plan),
          **overrides,
        },
      }
    )

  def settle(self, index=0, **overrides):
    batch = self.commands[index]
    self.receipt = {
      "protocol": "robot_step_receipt/1",
      "step_id": batch["step_id"],
      "dispatcher": DISPATCHER,
      "ok": True,
      "outcome": "completed",
      "error": None,
      "actions": [
        {
          "event_id": command["event_id"],
          "dispatcher": DISPATCHER,
          "ok": True,
          "outcome": "completed",
          "error": None,
        }
        for command in batch["actions"]
      ],
      **overrides,
    }

  def finished(self):
    event = self.store.execution()
    return event and event["state"] in {
      "accepted",
      "task_completed",
      "cancelled",
      "failed",
      "rejected",
    }


@pytest.fixture
def execute():
  node = Harness(
    feedback_timeout_seconds=0.5,
    task_verification_seconds=0.2,
  )
  node.store.remember(P1, goal(), snapshot())
  try:
    yield node
  finally:
    node.runtime.stop()


def test_one_shot_evidence_and_correlated_physical_effect(execute):
  plan = decision(P1, "s0")
  for override in (
    {"run_id": "old"},
    {"revision": "b" * 64},
    {"request_id": "other"},
    {"finish_reason": "length"},
  ):
    execute.send(plan, **override)
  assert not execute.commands
  execute.send(plan)
  wait_until(lambda: execute.commands)
  execute.send(plan)
  (batch,) = execute.commands
  (command,) = batch["actions"]
  assert command == {
    "event_id": child_id(P1, 1),
    "op": "command",
    "node": "eos/hardware/torso/lift",
    "dispatcher": DISPATCHER,
    "port": "command",
    "part_port": "command",
    "payload": {"lift": 0.1, "lease_ms": 50},
  }
  execute.sample = snapshot(1)
  execute.settle()
  wait_until(execute.finished)
  event = execute.store.execution()
  assert event["request_id"] == P1 and event["goal_message_id"] == "m1"
  assert (
    event["effect_verified"]
    and event["action_history"][0]["receipt_id"] == command["event_id"]
  )
  execute.send(plan)
  assert len(execute.commands) == 1


@pytest.mark.parametrize(
  "fault",
  ["snapshot", "second_action", "stale", "changed", "ambiguous", "owner_fenced"],
)
def test_preflight_rejects_entire_plan(execute, fault):
  plan = decision(P1, "s0")
  if fault == "snapshot":
    plan["snapshot_id"] = "s9"
  elif fault == "second_action":
    plan["steps"][0]["actions"].append(
      {**plan["steps"][0]["actions"][0], "payload": {"lift": 2, "lease_ms": 50}}
    )
  elif fault == "stale":
    execute.sample["members"][0]["received_age_ms"] = 6000
  elif fault == "changed":
    execute.sample = snapshot(1)
  elif fault == "ambiguous":
    execute.sample["capabilities"]["controls"] *= 2
  else:
    execute.owner.data_closed_run = ("run", REVISION)
  execute.send(plan)
  wait_until(execute.finished)
  assert execute.store.execution()["state"] == "failed"
  assert not execute.commands


@pytest.mark.parametrize(
  "fault",
  [
    "unrelated_receipt",
    "unrelated_action",
    "failed",
    "unchanged",
    "wrong_dispatcher",
    "stop",
  ],
)
def test_uncertain_commands_never_replay(execute, fault):
  plan = decision(P1, "s0")
  execute.send(plan)
  wait_until(lambda: execute.commands)
  if fault == "unrelated_receipt":
    execute.settle(step_id="wrong")
  elif fault == "unrelated_action":
    execute.settle()
    execute.receipt["actions"][0]["event_id"] = "wrong"
  elif fault == "failed":
    execute.settle(ok=False, outcome="rejected")
  elif fault == "wrong_dispatcher":
    execute.settle(dispatcher="eos/dispatcher/parts/other")
  elif fault == "unchanged":
    execute.settle()
  else:
    execute.runtime.stop()
  wait_until(execute.finished)
  assert execute.store.execution()["state"] == (
    "cancelled" if fault == "stop" else "failed"
  )
  assert not execute.store.execution()["effect_verified"]
  if fault != "stop":
    execute.send(plan)
    execute.store.release(P1)  # Model worker releases the next turn.
    execute.store.remember(P2, goal(), snapshot())
    execute.send(decision(P2, "s0"), request_id=P2)
    wait_until(
      lambda: any(
        row["goal_id"] == P2 and row["status"] == "rejected"
        for row in execute.store.mission_context()["goal_history"]
      )
    )
    assert execute.store.execution()["request_id"] == P1
  assert len(execute.commands) == 1


def test_direct_command_requires_the_snapshot_dispatcher():
  execute = Harness(target=TARGET.replace("/lift", "/other"))
  try:
    execute.store.remember(P1, goal(), snapshot())
    execute.send(decision(P1, "s0"))
    wait_until(execute.finished)
    assert execute.store.execution()["state"] == "failed"
    assert "does not match direct command route" in execute.store.execution()["error"]
    assert execute.commands == []
  finally:
    execute.runtime.stop()


def test_command_and_evidence_must_share_one_owner():
  for options in (
    {"target": TARGET.replace("primary", "other")},
    {"source": SOURCE.replace("status", "other")},
  ):
    with pytest.raises(ValueError, match="observation owner"):
      Harness(**options)


def test_each_step_waits_for_its_own_receipt_and_new_measurement(execute):
  plan = decision(P1, "s0")
  second = decision(P1, "s0")["steps"][0]["actions"][0]
  second["checks"][0]["value"] = 0.2
  plan["steps"].append({"actions": [second]})
  execute.send(plan)
  wait_until(lambda: len(execute.commands) == 1)
  execute.sample = snapshot(1)
  execute.settle()
  wait_until(lambda: len(execute.commands) == 2)
  execute.sample = snapshot(2)
  execute.settle(1)
  wait_until(execute.finished)
  event = execute.store.execution()
  assert event["effect_verified"]
  assert [step["snapshot_id"] for step in event["action_history"]] == ["s1", "s2"]
  assert [step["action_id"] for step in event["action_history"]] == [
    child_id(P1, 1),
    child_id(P1, 2),
  ]


def test_receipt_only_mode_never_reports_measured_success():
  node = Harness(task_verify_effects=False)
  try:
    node.store.remember(P1, goal(), snapshot())
    node.send(decision(P1, "s0"))
    wait_until(lambda: node.commands)
    node.settle()
    wait_until(node.finished)
    event = node.store.execution()
    assert event["state"] == "accepted" and not event["effect_verified"]
    assert event["action_history"][0]["effect_verified"] is False
  finally:
    node.runtime.stop()


def test_receipt_only_mode_rejects_multistep_plan():
  node = Harness(task_verify_effects=False)
  try:
    node.store.remember(P1, goal(), snapshot())
    plan = decision(P1, "s0")
    plan["steps"].append(deepcopy(plan["steps"][0]))
    node.send(plan)
    wait_until(node.finished)
    assert "requires one step per goal" in node.store.execution()["error"]
    assert not node.commands
  finally:
    node.runtime.stop()


def test_new_snapshot_id_without_new_source_measurements_cannot_verify(execute):
  plan = decision(P1, "s0")
  execute.send(plan)
  wait_until(lambda: execute.commands)
  execute.sample = snapshot(1)
  execute.sample["members"][0]["cursor"]["sequence"] = 0
  execute.settle()
  wait_until(execute.finished)
  event = execute.store.execution()
  assert event["state"] == "failed" and not event["effect_verified"]
  assert len(execute.commands) == 1


@pytest.mark.parametrize("overlap", [False, True])
def test_step_batch_targets_disjoint_parts(execute, overlap):
  def sample(index):
    value = snapshot(index)
    member = deepcopy(value["members"][0])
    member.update(id="arm", source_node="eos/hardware/manipulator/arm")
    value["members"].append(member)
    control = deepcopy(value["capabilities"]["controls"][0])
    control.update(id="arm", part_port="arm", prerequisites=["arm"])
    if not overlap:
      control["node"] = member["source_node"]
    value["capabilities"]["controls"].append(control)
    return value

  execute.sample = sample(0)
  execute.store.take(P1)
  execute.store.release(P1)
  request_id = new_id()
  assert execute.store.remember(request_id, goal(), execute.sample)
  plan = decision(request_id, "s0")
  actions = plan["steps"][0]["actions"]
  arm = deepcopy(actions[0])
  arm.update(control_id="arm")
  arm["checks"][0]["member_id"] = "arm"
  actions.append(arm)
  execute.send(plan, request_id=request_id)
  if overlap:
    wait_until(execute.finished)
    assert "overlapping robot parts" in execute.store.execution()["error"]
    assert not execute.commands
    return

  wait_until(lambda: execute.commands)
  (batch,) = execute.commands
  assert [action["part_port"] for action in batch["actions"]] == ["command", "arm"]
  assert execute.store.mission_context()["current_step"]["index"] == 1
  execute.sample = sample(1)
  execute.settle()
  wait_until(execute.finished)
  settled = execute.store.execution()
  assert settled["effect_verified"]
  assert settled["plan"]["completed_steps"] == 1
  assert len(settled["action_history"]) == 2
