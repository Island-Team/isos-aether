"""Environment and busy inference through the SDK and local HTTP."""

import threading
import time
from types import SimpleNamespace
from unittest.mock import Mock

import pytest
from ei.core.system.api import NodeBindings
from ei.lib.node import NodeContext, Reject, Runtime, compile_node
from ei.node.cognition.context.context import observation_sections
from ei.node.cognition.context.environment import Environment
from ei.node.cognition.context.model_context import live_context, observation_roles
from ei.node.cognition.context.observations import Observations
from ei.node.cognition.model.openai import OpenAIInference
from ei.node.mission.mission import event
from tests.ei.ei import system2_fixtures
from tests.ei.ei.system2_fixtures import runtime, snapshot, wait_until

model = system2_fixtures.model


@pytest.mark.parametrize("refresh", [False, True])
def test_snapshot_polling_respects_refresh_and_concurrent_push(monkeypatch, refresh):
  # Advance exactly one poll at a time through the SDK node.
  monkeypatch.setattr(Observations, "_run", lambda self, stopped: None)
  settings = {"refresh_snapshot_each_poll": True} if refresh else {}
  ctx = runtime(Observations, lambda _: None, settings)
  try:
    node = ctx.node
    stopped = threading.Event()
    published = []
    monkeypatch.setattr(node.snapshot, "publish", published.append)
    read = Mock(side_effect=[snapshot(), snapshot(1)])
    monkeypatch.setattr(node, "_read", read, raising=False)
    node._poll(stopped)
    node._poll(stopped)
    assert read.call_count == (2 if refresh else 1)
    assert published == [snapshot(), snapshot(int(refresh))]

    def push_during_read():
      node.on_snapshot(snapshot(3))
      return snapshot(2)

    stale = snapshot(1)
    stale["members"][0]["received_age_ms"] = 6000
    node.on_snapshot(stale)
    read.side_effect = push_during_read
    node._poll(stopped)
    assert published[-1] == snapshot(3)
  finally:
    ctx.stop()


def test_snapshot_refresh_skips_failed_stale_and_stopped_polls(monkeypatch):
  monkeypatch.setattr(Observations, "_run", lambda self, stopped: None)
  ctx = runtime(Observations, lambda _: None, {"refresh_snapshot_each_poll": True})
  try:
    node = ctx.node
    stopped = threading.Event()
    publish = Mock()
    monkeypatch.setattr(node.snapshot, "publish", publish)
    node.on_snapshot(snapshot())
    stale = snapshot(1)
    stale["members"][0]["received_age_ms"] = 6000
    read = Mock(side_effect=[BlockingIOError(), stale, snapshot(2)])
    monkeypatch.setattr(node, "_read", read, raising=False)
    with pytest.raises(BlockingIOError):
      node._poll(stopped)
    node._poll(stopped)
    publish.assert_not_called()
    node._poll(stopped)
    publish.assert_called_once_with(snapshot(2))
    stopped.set()
    node._poll(stopped)
    assert read.call_count == 3
  finally:
    ctx.stop()


def test_newest_observation_wins_and_operator_turn_preserves_python(model):
  port, state, entered, release = model
  state["mode"] = "wait"
  state["reply"] = lambda _: "display('Status checked')"
  nodes = {}
  outputs = []

  def deliver(source, event):
    outputs.append((source, event["port"], event["payload"]))
    dest = {
      ("observations", "snapshot"): ("context", "snapshot"),
      ("context", "request"): ("model", "request"),
      ("context", "observation"): ("model", "observation"),
    }.get((source, event["port"]))
    if dest:
      nodes[dest[0]].input({"port": dest[1], "payload": event["payload"]})

  def values(source, port):
    return [value for path, name, value in outputs if path == source and name == port]

  def pose_snapshot(index=0):
    value = snapshot(index)
    value["members"][0].update(
      type_id="pose_state@v0.2",
      payload={
        "position_m": [index / 10, 0, 0],
        "orientation_xyzw": [0, 0, 0, 1],
        "sample": {"frame_id": "world"},
      },
    )
    return value

  try:
    for name, cls, settings in (
      (
        "model",
        OpenAIInference,
        {
          "model": "test",
          "base_url": f"http://127.0.0.1:{port}/v1",
          "input_protocol": "model_input/1",
        },
      ),
      ("context", Environment, {}),
      ("observations", Observations, {"poll_interval_seconds": 0.05}),
    ):
      nodes[name] = runtime(
        cls, lambda event, name=name: deliver(name, event), settings
      )
    ctx = nodes["observations"]
    with pytest.raises(Reject):
      ctx.input({"port": "snapshot", "payload": {**snapshot(), "run_id": "wrong"}})
    ctx.input({"port": "snapshot", "payload": pose_snapshot()})
    assert entered.wait(3)
    for index in [1, 2]:
      ctx.input({"port": "snapshot", "payload": pose_snapshot(index)})
      wait_until(lambda index=index: len(values("context", "observation")) == index + 1)
    assert len(state["requests"]) == 1
    release.set()
    wait_until(lambda: len(values("model", "text")) == 2)
    first, newest = (
      request["messages"][-1]["content"] for request in state["requests"]
    )
    assert "x ≈ 0 m" in first and "x ≈ 0.2 m" in newest
    assert "snapshot_id" not in newest and "orientation_xyzw" not in newest
    nodes["context"].input({"port": "hear_text", "payload": "report status"})
    wait_until(
      lambda: (
        len([v for v in values("model", "result") if v["status"] == "completed"]) == 3
      )
    )
    messages = state["requests"][-1]["messages"]
    assert messages[2]["content"] == '## Operator order\n"report status"'
    assert values("model", "result")[-1]["text"] == "display('Status checked')"

  finally:
    release.set()
    for item in reversed(list(nodes.values())):
      item.stop()


def test_context_does_not_republish_identical_or_expired_samples():
  outputs = []
  environment = runtime(Environment, outputs.append)
  ctx = runtime(Observations, environment.input, {"poll_interval_seconds": 0.05})
  try:
    ctx.input({"port": "snapshot", "payload": snapshot()})
    wait_until(lambda: bool(outputs))
    ctx.input({"port": "snapshot", "payload": snapshot()})
    time.sleep(0.12)
    stale = snapshot(1)
    stale["members"][0]["received_age_ms"] = 6000
    ctx.input({"port": "snapshot", "payload": stale})
    time.sleep(0.12)
    assert len(outputs) == 1
  finally:
    ctx.stop()
    environment.stop()


def test_calibrated_gripper_travel_is_reported_as_state_with_grasp_unverified():
  current = snapshot()
  raw_channels = [
    {"name": "left_finger", "value": 0.0301, "unit": "m"},
    {"name": "right_finger", "value": -0.0299, "unit": "m"},
  ]
  current["members"][0].update(
    id="grip", type_id="gripper_state@v0.2", payload={"channels": raw_channels}
  )
  profile = {
    "profile_raw": {"controls": [{"callable": "gripper"}]},
    "legacy_control_policies": {
      "gripper": {
        "motion": {
          "kind": "gripper",
          "source_member": "grip",
          "joint_names": ["left_finger", "right_finger"],
          "open_positions": [0.04, -0.04],
          "closed_positions": [0, 0],
        }
      }
    },
  }
  _, evidence = observation_sections(current, [])
  rendered = live_context({}, evidence, observation_roles(profile))
  assert "gripper ≈ 75% open by finger travel. Grasp unverified." in rendered
  assert "left_finger" not in rendered and "0.0301" not in rendered
  assert evidence["observations"][0]["payload"]["channels"] == raw_channels


def test_operator_mode_stays_idle_and_keeps_followup_turns_in_chat():
  outputs = []
  path = "ei/cognition/context/environment"
  context = NodeContext(
    {"settings": {"autonomous_turns": False}, "inputs": {"memory": {}}}, "run", "a" * 64
  )
  environment = Runtime(Environment, compile_node(Environment), context, outputs.append)
  environment.bind_owner(
    NodeBindings(SimpleNamespace(mission_profile={}), environment, path)
  )
  environment.start()

  def memory(resume=None, task=None, goal="Older conversation", order_id=None):
    environment.input(
      {
        "port": "memory",
        "payload": event(
          "context",
          {
            "resume": resume,
            "plan": {"current_task": task, "operator_order_id": order_id},
            "model_goal": goal,
          },
        ),
      }
    )

  def observe(index):
    environment.input({"port": "snapshot", "payload": snapshot(index)})

  def turns():
    return [item["payload"]["data"] for item in outputs if item["port"] == "turn"]

  def reaches_turn(count):
    observe(count)
    return len(turns()) == count

  try:
    memory()
    observe(0)
    environment.input({"port": "hear_text", "payload": "Move once"})
    assert not outputs
    wait_until(lambda: reaches_turn(1))
    assert turns()[0]["operator"]
    order_id = turns()[0]["operator_order_id"]
    memory(turns()[0]["request_id"], "move", "", order_id)
    wait_until(lambda: reaches_turn(2))
    assert turns()[-1]["operator"]
    assert turns()[-1]["operator_order_id"] == order_id
    wait_until(
      lambda: any(
        item["port"] == "request"
        and any(
          '## Active operator order\n"Move once"' == message["content"]
          for message in item["payload"]["messages"]
        )
        for item in outputs
      )
    )
    memory(turns()[-1]["request_id"], "older task", "", "older-order")
    observe(3)
    environment.input({"port": "hear_text", "payload": "Is the move finished?"})
    assert len(turns()) == 2
    wait_until(lambda: reaches_turn(3))
  finally:
    environment.stop()


def test_environment_prompt_failure_survives_startup_cleanup(monkeypatch):
  def reject_prompt(_):
    raise ValueError("invalid prompt.md")

  monkeypatch.setattr("ei.lib.config.load_environment_prompt", reject_prompt)
  with pytest.raises(ValueError, match="invalid prompt.md"):
    runtime(Environment, lambda _: None)
