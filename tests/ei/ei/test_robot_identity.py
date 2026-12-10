"""Robot producers/bridge share hierarchical identities without changing admission."""

import time

import pytest
from ei.node.bridge.command import robot_identity
from ei.node.bridge.command.dispatch import CommandDispatch
from ei.node.cognition.context.robot import RobotContext
from isos_foundation import FoundationError
from isos_foundation.identity import parse_id, root_id
from tests.ei.ei.test_explicit_robot_chain import runtime
from tests.ei.ei.test_motion_session import Plant
from tests.ei.ei.test_robot_control import goal, snapshot

ROOT = "id1_0123456789abcdef0123456789abcdef"


def test_request_step_and_stop_namespaces_are_disjoint_at_configured_limits():
  identities = set()
  for session in (1, 2, 4096):
    for iteration in (0, 99):
      request = robot_identity.request_id(ROOT, session, iteration)
      assert parse_id(request)["indices"] == [1, session, iteration + 1]
      assert request not in identities
      identities.add(request)
      for step in (0, 399):
        child = robot_identity.motion_id(request, step)
        assert parse_id(child)["indices"] == [1, session, iteration + 1, step + 1]
        assert len(child) <= 64 and child not in identities
        identities.add(child)
  for index in (0, 1, 31):
    stop = robot_identity.stop_command_id(ROOT, index)
    assert parse_id(stop)["indices"] == [2, index + 1]
    assert stop not in identities
    identities.add(stop)
  assert robot_identity.motion_id("legacy-request", 0) == "legacy-request-step-0"
  assert robot_identity.stop_command_id("stop1", 0) == "stop-stop1-0"


def test_entropy_failure_precedes_session_consumption_or_publication(monkeypatch):
  def unavailable():
    raise FoundationError("fixture entropy unavailable")

  monkeypatch.setattr(robot_identity, "new_id", unavailable)
  outputs = []
  node = runtime(RobotContext, outputs.append)
  node.node.bind(lambda: snapshot(), lambda *_: None)
  try:
    node.input({"port": "goal", "payload": goal()})
    outputs.clear()
    with pytest.raises(ValueError, match="no session admitted"):
      node.input({"port": "start", "payload": {"request_id": "session"}})
    assert node.node._used == set()
    assert node.node._session is None
    assert node.node._operation_scope is None
    assert outputs == []
  finally:
    node.stop()


@pytest.mark.parametrize("outcome", ["stopped", "stop_uncertain"])
@pytest.mark.parametrize("incoming", [ROOT, "stop1"])
def test_pre_start_stop_preserves_actual_receipt_and_never_allocates_entropy(
  monkeypatch, outcome, incoming
):
  def unavailable():
    raise AssertionError("Stop must not allocate fresh identity entropy")

  monkeypatch.setattr(robot_identity, "new_id", unavailable)
  nodes = {}
  commands = []
  latest = {}

  def emit_bridge(event):
    if event["port"] == "command":
      command = event["payload"]
      commands.append(command)
      latest.update(
        command_id=command["command_id"],
        dispatcher=command["dispatcher"],
        ok=outcome == "stopped",
        outcome=outcome,
        error=None if outcome == "stopped" else "fixture Stop uncertain",
      )
      nodes["context"].input({"port": "receipt", "payload": dict(latest)})

  def emit_context(event):
    if event["port"] == "cancel":
      nodes["bridge"].input({"port": "stop", "payload": event["payload"]})

  nodes["bridge"] = runtime(CommandDispatch, emit_bridge)
  nodes["context"] = runtime(RobotContext, emit_context)
  context = nodes["context"].node
  context.bind(lambda: snapshot(), lambda *_: None)
  context._read_receipt = lambda: dict(latest) if latest else None
  try:
    for node in nodes.values():
      node.input({"port": "snapshot", "payload": snapshot()})
    nodes["context"].input({"port": "stop", "payload": {"request_id": incoming}})
    deadline = time.monotonic() + 1
    while (
      context.status().get("stop_status") == "pending" and time.monotonic() < deadline
    ):
      time.sleep(0.01)
    expected = robot_identity.stop_command_id(incoming, 0)
    assert commands[0]["command_id"] == expected
    assert context.status()["stop_status"] == (
      "stopped" if outcome == "stopped" else "uncertain"
    )
    assert context.status()["physical_stop"][0]["command_id"] == expected
    assert context._operation_scope is None
    nodes["context"].input({"port": "stop", "payload": {"request_id": incoming}})
    assert {command["command_id"] for command in commands} == {expected}
    with pytest.raises(ValueError, match="Stop is final"):
      nodes["context"].input({"port": "start", "payload": {"request_id": "late"}})
  finally:
    for node in reversed(list(nodes.values())):
      node.stop()


def test_real_target_loop_uses_canonical_request_and_step_without_replay(monkeypatch):
  plant = Plant()
  try:
    state = plant.run()
    assert state["state"] == "iteration_limit", state
    assert state["motion"]["outcome"] == "reached", state
    assert plant.commands
    request = plant.prompts[0]["message_id"]
    assert parse_id(request)["indices"] == [1, 1, 1]
    seen = set()
    for command in plant.commands:
      command_id = command["command_id"]
      assert root_id(command_id) == root_id(request)
      assert parse_id(command_id)["indices"][:3] == [1, 1, 1]
      assert command_id not in seen
      seen.add(command_id)

    def unavailable():
      raise AssertionError("Stop cannot allocate a new root after execution")

    monkeypatch.setattr(robot_identity, "new_id", unavailable)
    foreign_stop = "id1_00000000000000000000000000000000"
    plant.nodes["context"].input(
      {"port": "stop", "payload": {"request_id": foreign_stop}}
    )
    stop_commands = [
      event["payload"]
      for event in plant.events
      if event["port"] == "command" and event["payload"]["op"] == "stop"
    ]
    assert len(stop_commands) == 1
    assert stop_commands[0]["command_id"] == robot_identity.stop_command_id(request, 0)
    assert root_id(stop_commands[0]["command_id"]) == root_id(request)
  finally:
    plant.close()
