"""Receipt-only task execution through the existing Context/Bridge admission lane."""

from __future__ import annotations

import copy
import json
import time

import pytest

from ei.node.cognition.context.robot_event import ContextSettings
from ei.node.cognition.model.compact import parse as parse_context
from tests.ei.ei.test_proto_capabilities import generate, source
from tests.ei.ei.test_robot_tasks import Chain, decision, wait_until


def command_chain(tmp_path, **kwargs):
  _, [descriptor] = generate(
    tmp_path,
    source("""
 double lift = 1 [(island.node.v1.rules)={required:true minimum:0 maximum:0.2}];
 uint32 lease_ms = 2 [json_name="lease_ms", (island.node.v1.rules)={required:true minimum:1 maximum:1000}];
"""),
  )
  chain = Chain(verify_effects=False, update=False, **kwargs)
  read = chain.read

  def declared_snapshot():
    value = read()
    control = value["capabilities"]["controls"][0]
    control["schema"] = descriptor["schema"]
    control["max_payload_bytes"] = descriptor["max_payload_bytes"]
    control["completion_checks"] = []
    control.pop("stop_payload", None)
    return value

  chain.host.bind(declared_snapshot, lambda *_: pytest.fail("hidden hardware call"))
  chain.reply_transform = lambda reply: {
    **reply,
    "actions": [
      {key: value for key, value in action.items() if key != "checks"}
      for action in reply["actions"]
    ],
  }
  return chain


def test_execution_is_default_and_accepts_generated_command_without_completion_evidence(
  tmp_path,
):
  assert ContextSettings().task_verify_effects is False
  chain = command_chain(tmp_path)
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "model_done")
    state = chain.host.status()
    assert state["command_outcome"] == "accepted"
    assert state["accepted_actions"] == 1
    assert state["effect_verified"] is False
    assert state["verified_success"] is False
    assert "last_verification" not in state
    assert state["last_command"]["event_id"] == chain.commands[0]["event_id"]
    assert state["action_history"][0]["effect_verified"] is False
    assert chain.position == 0.0
    assert chain.sequence == 4  # Re-observe after the receipt before next inference.
    assert len(chain.commands) == 1
    assert len(chain.requests) == 2
    latest = parse_context(chain.requests[-1]["messages"][-1]["content"])
    assert latest["last_action"]["payload"] == chain.commands[0]["payload"]
    assert latest["last_action"]["receipt"]["event_id"] == chain.commands[0]["event_id"]
    assert latest["session"]["accepted_actions"] == 1
    assert (
      "without automatic physical-effect verification"
      in chain.requests[0]["messages"][0]["content"]
    )
  finally:
    chain.close()


def test_model_effect_checks_are_not_used_in_command_mode(tmp_path):
  chain = command_chain(tmp_path)

  def plan(reply):
    if reply["kind"] != "plan":
      return reply
    reply["actions"][0]["checks"] = [
      {
        "member_id": "absent",
        "pointer": "/sample/sequence",
        "operation": "equals",
        "value": 99,
      }
    ]
    return reply

  chain.reply_transform = plan
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "model_done")
    assert not chain.host.status()["effect_verified"]
    assert len(chain.commands) == 1
  finally:
    chain.close()


@pytest.mark.parametrize("outcome", ["unknown", "rejected"])
def test_unsuccessful_receipt_fences_execution_without_replay(tmp_path, outcome):
  chain = command_chain(tmp_path, outcome=outcome)
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "failed")
    state = chain.host.status()
    assert state["command_outcome"] == outcome
    assert state["task_blocked"] is True
    assert state["accepted_actions"] == 0
    assert state["effect_verified"] is False
    assert len(chain.commands) == 1
    assert len(chain.requests) == 1
  finally:
    chain.close()


def test_invalid_payload_still_rejects_before_command_release(tmp_path):
  chain = command_chain(tmp_path)

  def invalid(reply):
    reply["actions"][0]["payload"]["lift"] = 10.0
    return reply

  chain.reply_transform = invalid
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "failed")
    assert not chain.commands
    assert chain.host.status()["effect_verified"] is False
  finally:
    chain.close()


def test_lost_receipt_is_unknown_and_never_retried(tmp_path):
  chain = command_chain(tmp_path)
  original = chain.nodes["bridge"].node.command.publish
  # Capture release without injecting an EOS receipt. Stop remains on its
  # original graph path and this test never contacts a device.
  chain.nodes["bridge"].node.command.publish = lambda value: (
    chain.commands.append(copy.deepcopy(value))
    if value["op"] == "command"
    else original(value)
  )
  chain.host.settings.feedback_timeout_seconds = 0.1
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "failed")
    state = chain.host.status()
    assert state["command_outcome"] == "unknown"
    assert "timed out" in state["error"]
    assert "last_command" not in state
    assert len(chain.commands) == 1
  finally:
    chain.close()


def test_bridge_delivery_failure_preserves_unknown_without_fabricating_a_receipt(
  tmp_path,
):
  chain = command_chain(tmp_path)

  def unavailable(_):
    raise OSError("delivery connection lost")

  chain.nodes["bridge"].node.command.publish = unavailable
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "failed")
    state = chain.host.status()
    assert state["command_outcome"] == "unknown"
    assert state["last_feedback"]["outcome"] == "unknown"
    assert "last_command" not in state
    assert not chain.commands
  finally:
    chain.close()


def test_stop_while_waiting_for_receipt_remains_terminal(tmp_path):
  chain = command_chain(tmp_path)
  original = chain.nodes["bridge"].node.command.publish

  def capture(value):
    if value["op"] == "command":
      chain.commands.append(copy.deepcopy(value))
    else:
      original(value)

  chain.nodes["bridge"].node.command.publish = capture
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: len(chain.commands) == 1)
    assert chain.host.status()["command_outcome"] == "awaiting_receipt"
    chain.nodes["context"].input({"port": "stop", "payload": {"request_id": "stop"}})
    wait_until(lambda: chain.host.status().get("operator_stopped") is True)
    assert chain.host.status()["state"] == "cancelled"
    assert chain.host.status()["effect_verified"] is False
    assert len([item for item in chain.commands if item["op"] == "command"]) == 1
    with pytest.raises(ValueError):
      chain.start()
  finally:
    chain.close()


def test_multi_action_answer_rejects_before_release_without_splitting_user_goal(
  tmp_path,
):
  chain = command_chain(tmp_path)
  ordinary = chain.reply_transform

  def compound(reply):
    reply = ordinary(reply)
    reply["actions"].append(copy.deepcopy(reply["actions"][0]))
    return reply

  chain.reply_transform = compound
  try:
    chain.submit("first action then another")
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "failed")
    state = chain.host.status()
    assert "one action per model turn" in state["error"]
    assert not chain.commands
  finally:
    chain.close()


def test_decision_publication_failure_is_unknown_without_automatic_replay(tmp_path):
  chain = command_chain(tmp_path)

  def unavailable(_):
    raise OSError("graph delivery outcome unavailable")

  chain.host.decision.publish = unavailable
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "failed")
    assert chain.host.status()["command_outcome"] == "unknown"
    assert chain.host.status()["task_blocked"] is True
    assert not chain.commands
    assert len(chain.requests) == 1
  finally:
    chain.close()


def test_compound_goal_reobserves_and_waits_between_independent_actions(tmp_path):
  chain = command_chain(tmp_path)
  read = chain.host._read
  observed = []
  command_times = []
  output = chain.bridge_output

  def native_results():
    value = read()
    # Independent adapter operation state, not an effect predicate or receipt.
    value["members"][0]["payload"]["operation_state"] = (
      "succeeded" if chain.sequence > 4 else "running"
    )
    return value

  chain.host.bind(native_results, lambda *_: pytest.fail("hidden hardware call"))

  def script(reply):
    data = parse_context(chain.requests[-1]["messages"][-1]["content"])
    observed.append(data)
    round_index = len(chain.requests)
    if round_index in {1, 3}:
      reply = decision(reply["request_id"], reply["snapshot_id"])
      reply["actions"][0]["payload"]["lift"] = 0.1 if round_index == 1 else 0.15
      reply["actions"][0].pop("checks")
    elif round_index == 2:
      reply.update(kind="wait", actions=[], wait_seconds=0.05)
      assert data["observations"][0]["payload"]["operation_state"] == "running"
      assert len(chain.commands) == 1
    else:
      reply.update(kind="done", actions=[])
    return reply

  def timed_command(event):
    if event["port"] == "command" and event["payload"]["op"] == "command":
      command_times.append(time.monotonic())
    output(event)

  # The runtime callback resolves this method dynamically.
  chain.nodes["bridge"].node.command.publish = lambda value: timed_command(
    {"port": "command", "payload": value}
  )
  chain.reply_transform = script
  try:
    chain.submit("raise, wait for the operation, then raise further")
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "model_done")
    assert [c["payload"]["lift"] for c in chain.commands] == [0.1, 0.15]
    assert command_times[1] - command_times[0] >= 0.05
    assert len({c["event_id"] for c in chain.commands}) == 2
    assert observed[2]["observations"][0]["payload"]["operation_state"] == "succeeded"
    assert observed[2]["last_action"] == observed[1]["last_action"]
    assert observed[3]["last_action"]["payload"]["lift"] == 0.15
    assert observed[3]["session"]["accepted_actions"] == 2
    assert observed[2]["session"]["elapsed_seconds"] >= 0.05
    assert chain.host.status()["accepted_actions"] == 2
    assert not chain.host.status()["verified_success"]
  finally:
    chain.close()


def test_done_without_action_is_model_assessment_and_creates_no_receipt(tmp_path):
  chain = command_chain(tmp_path)
  chain.reply_transform = lambda reply: {**reply, "kind": "done", "actions": []}
  try:
    chain.submit("report if no action is needed")
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "model_done")
    assert not chain.commands
    assert "last_command" not in chain.host.status()
    assert not chain.host.status()["verified_success"]
  finally:
    chain.close()


def test_waits_consume_turn_budget_without_actuation(tmp_path):
  chain = command_chain(tmp_path)
  chain.host.settings.max_iterations = 2
  chain.reply_transform = lambda reply: {
    **reply,
    "kind": "wait",
    "actions": [],
    "wait_seconds": 0.05,
  }
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "failed")
    assert "turn budget exhausted" in chain.host.status()["error"]
    assert len(chain.requests) == 2
    assert not chain.commands
  finally:
    chain.close()


def test_stop_interrupts_wait_without_another_inference_or_action(tmp_path):
  chain = command_chain(tmp_path)
  chain.reply_transform = lambda reply: {
    **reply,
    "kind": "wait",
    "actions": [],
    "wait_seconds": 60.0,
  }
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "waiting")
    chain.nodes["context"].input({"port": "stop", "payload": {"request_id": "stop"}})
    wait_until(lambda: chain.host.status().get("operator_stopped") is True)
    assert len(chain.requests) == 1
    assert not [c for c in chain.commands if c["op"] == "command"]
    assert chain.host.status()["state"] == "cancelled"
  finally:
    chain.close()


def test_no_new_observation_after_receipt_fences_next_inference(tmp_path):
  chain = command_chain(tmp_path)
  read = chain.host._read
  retained = None

  def stalled():
    nonlocal retained
    if not chain.commands:
      retained = read()
    return copy.deepcopy(retained)

  chain.host.bind(stalled, lambda *_: pytest.fail("hidden hardware call"))
  try:
    chain.submit()
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "failed")
    assert len(chain.commands) == 1
    assert len(chain.requests) == 1
    assert chain.host.status()["command_outcome"] == "accepted"
  finally:
    chain.close()


def test_clarification_after_action_retains_receipt_and_isolates_next_goal(tmp_path):
  chain = command_chain(tmp_path)

  def script(reply):
    data = parse_context(chain.requests[-1]["messages"][-1]["content"])
    if data["last_action"] is None:
      reply = decision(reply["request_id"], reply["snapshot_id"])
    elif len(chain.requests) == 2:
      reply.update(kind="clarify", actions=[], message="Continue or finish?")
    else:
      reply.update(kind="done", actions=[])
    return reply

  chain.reply_transform = script
  try:
    chain.submit("first goal")
    chain.start()
    wait_until(lambda: chain.host.status()["state"] == "awaiting_clarification")
    chain.submit("second goal", sequence=2)
    key = chain.host.status()["clarification_request_id"]
    chain.submit(
      json.dumps(
        {"protocol": "robot_clarification/1", "request_id": key, "text": "finish"}
      ),
      sequence=3,
    )
    wait_until(lambda: len(chain.host.status()["task_history"]) == 2)
    assert len(chain.commands) == 2
    requests = [parse_context(r["messages"][-1]["content"]) for r in chain.requests]
    assert (
      requests[2]["last_action"]["receipt"]["event_id"] == chain.commands[0]["event_id"]
    )
    assert "finish" in chain.requests[2]["messages"][-2]["content"]
    assert requests[3]["last_action"] is None
    assert requests[3]["session"]["accepted_actions"] == 0
    assert requests[2]["session"]["id"] != requests[3]["session"]["id"]
    assert [h["message_id"] for h in chain.host.status()["task_history"]] == [
      "g1",
      "g2",
    ]
  finally:
    chain.close()


@pytest.mark.parametrize(
  "patch",
  [
    {"wait_seconds": None},
    {"wait_seconds": 0.0},
    {"wait_seconds": 60.1},
    {"wait_seconds": True},
    {"wait_seconds": float("inf")},
    {"kind": "done", "wait_seconds": 1.0},
    {"kind": "done", "wait_seconds": None},
  ],
)
def test_wait_protocol_rejects_missing_invalid_or_mixed_delay(patch):
  from ei.node.cognition.context.robot_event.task import parse_decision

  value = {**decision("r", "s", kind="wait"), "wait_seconds": 0.05, **patch}
  with pytest.raises(ValueError):
    parse_decision(json.dumps(value), "r", "s")
