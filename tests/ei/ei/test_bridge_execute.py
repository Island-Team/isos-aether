"""Exercise applied Mission controls against a run-fenced EOS observation stub."""

from copy import deepcopy
from types import SimpleNamespace

import pytest
from ei.core.system.api import NodeBindings
from ei.lib.node import Runtime, compile_node
from ei.lib.node.types import NodeContext
from ei.node.mission.command.execute import Execute
from ei.node.mission.command.robot_identity import motion_id
from ei.node.mission.mission import event
from isos_foundation.identity import new_id
from tests.ei.ei.system2_fixtures import snapshot, wait_until

SOURCE = "eos/primary/pool/status/status"
TARGET = "eos/primary/dispatcher/parts/lift"
NODE = "ei/mission/command/execute"
DISPATCHER = "eos/dispatcher/parts/lift"
REVISION = "a" * 64
CALLABLE = "control_primary__lift"
ARGUMENTS = {"lift": 0.1, "lease_ms": 50}


class Harness:
  def __init__(self, *, sample=None, target=TARGET, **settings):
    self.commands = []
    self.prepared = []
    self.results = []
    self.sample = deepcopy(sample) if sample is not None else snapshot()
    (control,) = self.sample["capabilities"]["controls"]
    control.setdefault("binding_digest", "b" * 64)
    descriptor = {
      "id": "fixture.control@v0.1",
      "schema": deepcopy(control["schema"]),
      "max_payload_bytes": control.get("max_payload_bytes", 4096),
    }
    self.receipt = None
    instance = {
      "settings": {
        "feedback_timeout_seconds": 0.4,
        "task_verification_seconds": 0.4,
        "poll_interval_seconds": 0.01,
        **settings,
      },
      "inputs": {"snapshot": {"node": SOURCE, "output": "snapshot"}},
    }
    self.runtime = Runtime(
      Execute, compile_node(Execute), NodeContext(instance, "run", REVISION), self.emit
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
      mission_profile={
        "profile_raw": {
          "robot": {"id": "robot"},
          "data_types": [descriptor],
          "controls": [
            {
              **deepcopy(control),
              "callable": CALLABLE,
              "data_type": descriptor["id"],
              "max_payload_bytes": descriptor["max_payload_bytes"],
              "node": "eos/primary/" + control["node"].removeprefix("eos/"),
              "dispatcher": TARGET,
              "snapshot_node": SOURCE,
            }
          ],
        }
      },
    )
    self.runtime.bind_owner(NodeBindings(self.owner, self.runtime, NODE))
    self.runtime.start()

  def emit(self, emitted):
    if emitted["port"] == "step":
      self.commands.append(emitted["payload"])
    else:
      assert emitted["port"] == "current"
      kind, data = emitted["payload"]["kind"], emitted["payload"]["data"]
      if kind == "step":
        self.prepared.append(data)
      else:
        assert kind == "step_result"
        self.results.append(data)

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

  def send(self, actions=None):
    dispatch_id = new_id()
    self.runtime.endpoints.admit(
      "action_send",
      "execute_step",
      dispatch_id,
      event(
        "step",
        {
          "task_id": "task",
          "step_id": "step",
          "dispatch_id": dispatch_id,
          "actions": actions
          if actions is not None
          else [{"callable": CALLABLE, "arguments": ARGUMENTS}],
        },
      ),
    )()
    return dispatch_id

  def settle(self, **overrides):
    batch = self.commands[-1]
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


@pytest.fixture
def execute():
  harness = Harness()
  try:
    yield harness
  finally:
    harness.runtime.stop()


def test_step_receipt_correlates_applied_action_without_claiming_physical_effect(
  execute,
):
  dispatch_id = execute.send()
  wait_until(lambda: execute.commands)
  [command] = execute.commands[0]["actions"]
  assert command["event_id"] == motion_id(dispatch_id, 0)
  assert command["payload"] == ARGUMENTS
  [prepared] = execute.prepared
  assert prepared["status"] == "prepared"
  assert prepared["dispatch_id"] == dispatch_id
  assert prepared["actions"][0]["action_id"] == command["event_id"]
  assert prepared["actions"][0]["part_port"] == command["part_port"]
  execute.settle()
  wait_until(lambda: execute.results)
  [result] = execute.results
  assert result["dispatch_id"] == dispatch_id
  assert result["status"] == "completed" and result["effect_verified"] is False
  assert result["receipt"] == execute.receipt
  assert result["actions"][0]["receipt_id"] == command["event_id"]


@pytest.mark.parametrize(
  "fault", ["unknown", "schema", "duplicate", "binding", "stale"]
)
def test_rejected_current_step_does_not_release_any_action(execute, fault):
  action = {"callable": CALLABLE, "arguments": ARGUMENTS}
  actions = [action]
  if fault == "unknown":
    actions.append({"callable": "unselected", "arguments": ARGUMENTS})
  elif fault == "schema":
    actions = [{**action, "arguments": {"lift": 4.0, "lease_ms": 50}}]
  elif fault == "duplicate":
    actions.append(action)
  elif fault == "binding":
    execute.sample["capabilities"]["controls"][0]["binding_digest"] = "c" * 64
  else:
    execute.sample["members"][0]["received_age_ms"] = 99999
  execute.send(actions)
  wait_until(lambda: execute.results)
  assert execute.results[0]["status"] == "rejected"
  assert not execute.prepared
  assert not execute.commands


@pytest.mark.parametrize(
  "fault", ["no-receipt", "wrong-step", "wrong-action", "rejected"]
)
def test_error_receipts_are_distinct_and_never_reissue_step(execute, fault):
  execute.send()
  wait_until(lambda: execute.commands)
  if fault == "wrong-step":
    execute.settle(step_id=new_id())
  elif fault == "wrong-action":
    execute.settle()
    execute.receipt["actions"][0]["event_id"] = new_id()
  elif fault == "rejected":
    execute.settle(ok=False, outcome="rejected", error="rejected", actions=[])
  wait_until(lambda: execute.results)
  assert execute.results[0]["status"] == (
    "rejected" if fault == "rejected" else "unknown"
  )
  assert not execute.results[0]["effect_verified"]
  assert len(execute.commands) == 1


def test_step_and_snapshot_must_use_the_same_eos_owner():
  with pytest.raises(ValueError, match="selected EOS owner"):
    Harness(target=TARGET.replace("/primary/", "/other/"))


def test_stop_fences_late_receipts(execute):
  execute.send()
  wait_until(lambda: execute.commands)
  execute.runtime.stop()
  execute.settle()
  assert not execute.results
  assert len(execute.commands) == 1
