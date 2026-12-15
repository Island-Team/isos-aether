"""Environment, busy inference and System 2 through the SDK and local HTTP."""

import json
import time
from pathlib import Path

import pytest

from ei.lib.node import Reject
from ei.node.cognition.context.environment import Environment
from ei.node.cognition.context.observations import Observations
from ei.node.cognition.model.compact import parse, render
from ei.node.cognition.model.llama import LlamaInference
from ei.node.mission.command.robot_identity import motion_id
from ei.node.mission.decision.system2 import System2
from tests.ei.ei import system2_fixtures
from tests.ei.ei.system2_fixtures import decision, goal, runtime, snapshot, wait_until

model = system2_fixtures.model


def test_newest_observation_wins_and_chat_is_independent_of_commands(model):
  port, state, entered, release = model
  state["mode"] = "wait"
  state["reply"] = lambda data: decision(
    data["request_id"], data["snapshot_id"], kind="done"
  )
  nodes = {}
  outputs = []

  def deliver(source, event):
    outputs.append((source, event["port"], event["payload"]))
    dest = {
      ("observations", "snapshot"): ("context", "snapshot"),
      ("context", "request"): ("model", "request"),
      ("context", "observation"): ("model", "observation"),
      ("model", "result"): ("mission", "result"),
    }.get((source, event["port"]))
    if dest:
      nodes[dest[0]].input({"port": dest[1], "payload": event["payload"]})

  def values(source, port):
    return [value for path, name, value in outputs if path == source and name == port]

  try:
    for name, cls, settings in (
      ("mission", System2, {}),
      (
        "model",
        LlamaInference,
        {"model": "test", "port": port, "input_protocol": "model_input/1"},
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
    ctx.input({"port": "snapshot", "payload": snapshot()})
    assert entered.wait(3)
    for index in [1, 2]:
      ctx.input({"port": "snapshot", "payload": snapshot(index)})
      wait_until(lambda index=index: len(values("context", "observation")) == index + 1)
    assert len(state["requests"]) == 1
    release.set()
    wait_until(lambda: len(values("model", "text")) == 2)
    assert [
      parse(v["messages"][-1]["content"])["snapshot_id"] for v in state["requests"]
    ] == ["s0", "s2"]
    assert not values("mission", "state")
    nodes["context"].input({"port": "hear_text", "payload": "report status"})
    wait_until(lambda: bool(values("mission", "state")))
    messages = state["requests"][-1]["messages"]
    assert parse(messages[2]["content"])["goal"]["text"] == "report status"
    assert (
      json.loads(values("mission", "state")[-1]["text"])["history"][-1]["message"]
      == "Raise the lift"
    )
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


def test_environment_freezes_human_goals_and_renders_current_mission_context():
  from ei.node.system2_store import System2Store

  events = []
  evidence = []
  store = System2Store("status", "run", "a" * 64)
  prior = "prior-goal"
  assert store.remember(prior, goal("previous") | {"message_id": prior}, snapshot())
  store.release(prior)
  store.put_history(
    {"text": json.dumps({"history": [{"request_id": prior, "message": "How far?"}]})}
  )
  current_plan = {"id": prior, "step_count": 2}
  current_step = {
    "id": "first",
    "index": 1,
    "actions": [{"action_id": "action-1", "control_id": "lift", "part_port": "body"}],
  }
  store.put_execution(
    {
      "request_id": prior,
      "state": "executing",
      "plan": current_plan,
      "step": current_step,
      "action_history": [{"internal": "omit from model context"}],
    }
  )

  def publish(event):
    if event["port"] == "request":
      key = event["payload"]["request_id"]
      record = store.take(key)
      assert record is not None
      evidence.append((key, *record))
    events.append(event)

  ctx = runtime(Environment, publish)
  ctx.node._store = store
  try:
    ctx.input({"port": "snapshot", "payload": snapshot()})
    assert events[0]["port"] == "observation" and not evidence
    messages = events[0]["payload"]["messages"]
    assert messages[0]["content"] == ctx.context.environment.observe
    assert parse(messages[3]["content"]) == {
      "mission": {},
      "current_plan": current_plan,
      "current_step": current_step,
      "execution": {"request_id": prior, "state": "executing"},
      "goal_history": [
        {
          "goal_id": prior,
          "goal": "previous",
          "status": "executing",
          "reply": "How far?",
        }
      ],
    }

    # A step update alone can refresh read-only context for the same snapshot.
    store.put_execution(
      {
        "request_id": prior,
        "state": "verifying",
        "plan": current_plan,
        "step": current_step,
      }
    )
    ctx.input({"port": "snapshot", "payload": snapshot()})
    assert len(events) == 2 and not evidence
    assert parse(events[-1]["payload"]["messages"][3]["content"])["execution"][
      "state"
    ] == ("verifying")

    for text in ("first", "second"):
      ctx.input({"port": "hear_text", "payload": text})
    for index in (1, 2):
      ctx.input({"port": "snapshot", "payload": snapshot(index)})
      key, intent, sample = evidence[-1]
      assert key == intent["message_id"] and sample == snapshot(index)
      assert intent["sequence"] == index
      messages = events[-1]["payload"]["messages"]
      assert messages[0]["content"] == ctx.context.environment.verified
      assert parse(messages[2]["content"])["goal"] == intent
      prior_goals = parse(messages[3]["content"])["goal_history"]
      assert len(prior_goals) == index
      assert all(entry["goal_id"] != key for entry in prior_goals)
      store.release(key)
    assert [entry[1]["text"] for entry in evidence] == ["first", "second"]
  finally:
    ctx.stop()


def test_mission_context_preserves_current_step_and_bounds_goal_history():
  from ei.node.system2_store import System2Store

  store = System2Store("status", "run", "a" * 64)
  assert store.remember("running", goal(), snapshot())
  store.put_execution(
    {
      "request_id": "running",
      "state": "executing",
      "plan": {"id": "running", "step_count": 1},
      "step": {"id": "only", "index": 1, "actions": []},
    }
  )
  store.release("running")
  for index in range(20):
    key = f"rejected-{index}"
    assert store.remember(key, goal("x" * 513), snapshot())
    store.put_execution({"request_id": key, "state": "rejected"})
    store.release(key)

  current = store.mission_context()
  assert current["current_plan"]["id"] == "running"
  assert current["current_step"]["id"] == "only"
  assert [entry["goal_id"] for entry in current["goal_history"]] == [
    f"rejected-{index}" for index in range(4, 20)
  ]
  assert all(
    len(entry["goal"]) == 512 and entry["status"] == "rejected"
    for entry in current["goal_history"]
  )
  current["current_step"]["id"] = "modified"
  assert store.mission_context()["current_step"]["id"] == "only"
  store.close()
  assert store.mission_context() == {
    "mission": {},
    "current_plan": None,
    "current_step": None,
    "execution": None,
    "goal_history": [],
  }


def test_busy_goal_retries_fresh_evidence_and_withdraws_on_rejected_publication():
  from unittest.mock import Mock

  from tests.ei.ei.test_model_input import frame

  events = []
  reject = True

  def publish(event):
    if reject:
      raise Reject("not admitted")
    events.append(event)

  ctx = runtime(Environment, publish)
  store = Mock()
  store.mission_context.return_value = {"mission": {}, "goal_history": []}
  store.remember.side_effect = [False, True, True]
  ctx.node._store = store
  try:
    ctx.input({"port": "hear_text", "payload": "move"})
    ctx.input({"port": "snapshot", "payload": snapshot()})
    key = store.remember.call_args.args[0]
    assert not events
    store.withdraw.assert_not_called()
    with pytest.raises(Reject):
      ctx.input({"port": "snapshot", "payload": snapshot(1)})
    store.withdraw.assert_called_once_with(key)
    reject = False
    image, ref = frame(2)
    ctx.input({"port": "image", "payload": image})
    ctx.input({"port": "snapshot", "payload": snapshot(2)})
    assert store.remember.call_args.args[2] == snapshot(2)
    assert [e["port"] for e in events] == ["image", "request"]
    assert events[1]["payload"]["request_id"] == key
    assert events[1]["payload"]["image_ref"] == {
      **ref,
      "source_node": "ei/cognition/context/environment",
    }
  finally:
    ctx.stop()


def test_demo_owner_chat_with_pool_and_clarification(tmp_path, model):

  from ei.core.system.owner_service import _Handler, _OwnerServer
  from ei.node.cognition.context.environment import text_input

  port, state, _, _ = model
  revision = "a" * 64
  root = Path(__file__).resolve().parents[3]
  nodes = json.loads((root / "config/graph-pool/demo-mujoco.nodes.json").read_text())[
    "nodes"
  ]
  model_result = {"node": "ei/cognition/model/llama", "output": "result"}
  assert {
    path for path, n in nodes.items() if model_result in n.get("inputs", {}).values()
  } == {
    "ei/mission/decision/system2",
    "ei/system/transfer/model_monitor",
  }
  assert nodes["ei/mission/decision/system2"]["inputs"] == {"result": model_result}
  # Workbench shows every declared input, including unconnected ones.
  from ei.lib.node import compile_node

  context = nodes["ei/cognition/context/environment"]
  assert context["node_type"] == "ei.cognition.context.environment@v0.2"
  assert (
    set(compile_node(Environment).inputs)
    == set(context["inputs"])
    == {"snapshot", "image", "hear_text"}
  )
  nodes["ei/cognition/model/llama"]["settings"].update(port=port, model="test")
  layers = {}
  for path, node in nodes.items():
    if path.startswith("ei/"):
      _, layer, group, name = path.split("/")
      layers.setdefault(layer, {"groups": {}})["groups"].setdefault(
        group, {"nodes": {}}
      )["nodes"][name] = node
  graph = {"version": "0.2.1", "cores": {"ei": {"layers": layers}}}
  turns = []
  commands = []
  speech = []

  def submit(path, message):
    assert path == "mock"
    if message["node"] == "eos/hardware/speech/speak":
      assert message["port"] == "text"
      assert message["source_node"] == "ei/cognition/model/llama"
      assert message["source_port"] == "speech"
      speech.append(message["payload"])
    else:
      assert message["node"] == "eos/dispatcher/parts/lift"
      assert message["port"] == "step"
      assert message["source_node"] == "ei/mission/command/execute"
      commands.append(message["payload"])
    return 200, {"ok": True, "run_id": "run", "revision": revision}

  def reply(data):
    if not data["request_id"].startswith("observe-"):
      turns.append(data)
    return decision(
      data["request_id"],
      data["snapshot_id"],
      kind={1: "clarify", 3: "plan"}.get(len(turns), "done"),
    )

  state["reply"] = reply

  def pool(path, route, payload, *, timeout):
    if route == "/v1/vision_subscribe":
      return 503, {}
    assert route == "/v1/observe"
    if payload["node"] == "eos/dispatcher/parts/lift":
      assert commands
      output = {
        "port": "step_receipt",
        "payload": {
          "protocol": "robot_step_receipt/1",
          "step_id": commands[0]["step_id"],
          "ok": True,
          "outcome": "completed",
          "dispatcher": payload["node"],
          "error": None,
          "actions": [
            {
              "event_id": commands[0]["actions"][0]["event_id"],
              "dispatcher": payload["node"],
              "ok": True,
              "outcome": "completed",
              "error": None,
            }
          ],
        },
      }
    else:
      output = {"port": "snapshot", "payload": snapshot(len(commands))}
    return 200, {
      "ok": True,
      "run_id": "run",
      "revision": revision,
      "outputs": [
        {
          "node": payload["node"],
          "output": output,
        }
      ],
    }

  mission = "ei/mission/decision/history"
  request = {
    "schema_version": 1,
    "core": "ei",
    "op": "text-input",
    "run_id": "run",
    "revision": revision,
    "node": "ei/cognition/context/environment",
  }
  with _OwnerServer(str(tmp_path / "ei.sock"), _Handler) as owner:
    owner.run_id, owner.revision = "run", revision
    owner.eos_owner_instance_id = "primary"
    owner.eos_owner_path = "mock"
    owner.post_eos_owner = pool
    owner.post_input = submit
    try:
      owner.start_nodes(
        graph,
        [],
        "run",
        revision,
        config_root=root / "config",
        cross_edges=[
          {
            "source": "ei/mission/command/execute",
            "output": "step",
            "target": "eos/primary/dispatcher/parts/lift",
            "input": "step",
          },
          {
            "source": "ei/cognition/model/llama",
            "output": "speech",
            "target": "eos/primary/hardware/speech/speak",
            "input": "text",
          },
        ],
      )

      def send(index, text):
        return text_input(
          {
            **request,
            "port": "hear_text",
            "payload": text,
            "source_id": "isos/ui/text/speak_text",
            "event_id": f"goal-{index}",
          },
          owner,
        )

      assert send(1, "lift")[0] == 200
      assert send(1, "lift")[0] == 200
      assert send(1, "other")[0] == 422
      wait_until(lambda: len(owner.node_outputs[mission]) == 1)
      assert send(2, "10 cm")[0] == 200
      wait_until(lambda: len(owner.node_outputs[mission]) == 2, 5)
      assert len(turns) == 2
      assert not owner.node_outputs["ei/mission/command/execute"]
      assert "lift" in str(state["requests"][-1]["messages"])
      assert "How far?" in str(state["requests"][-1]["messages"])
      wait_until(lambda: len(owner.node_outputs[mission]) == 2)
      summary = json.loads(owner.node_outputs[mission][-1]["payload"]["text"])
      assert [h["message"] for h in summary["history"]] == [
        "How far?",
        "Raise the lift",
      ]
      assert send(3, "raise the lift 10 cm")[0] == 200
      wait_until(lambda: len(commands) == 1, 5)
      assert commands[0]["actions"][0]["event_id"] == motion_id(
        turns[2]["request_id"], 0
      )
      store = owner.custom_nodes["ei/cognition/context/environment"].node._store
      wait_until(
        lambda: store.execution() and store.execution()["state"] == "task_completed",
        5,
      )
      assert store.execution()["effect_verified"] is True
      assert send(4, "what happened?")[0] == 200
      wait_until(lambda: len(turns) == 4, 5)
      assert "effect_verified=true" in str(state["requests"][-1]["messages"])
      assert len(commands) == 1
      wait_until(lambda: len(speech) == 4, 5)
      assert [message["message_id"] for message in speech] == [
        turn["request_id"] for turn in turns
      ]
      assert [message["text"] for message in speech[:2]] == [
        "How far?",
        "Raise the lift",
      ]
    finally:
      owner.fence_sdk_emissions(("run", revision))
      assert not owner.stop_nodes()


def test_same_result_records_plan_and_forwards_decision():
  from ei.node.cognition.model.parse import Parse
  from ei.node.mission.decision.history import History

  states = []
  history = runtime(History, states.append)
  mission = runtime(System2, history.input)
  proposals = []

  def deliver(value):
    if value["port"] == "decision":
      proposals.append(value["payload"])

  parser = runtime(Parse, deliver)
  value = {
    "request_id": "turn-1",
    "run_id": "run",
    "revision": "a" * 64,
    "status": "completed",
    "finish_reason": "stop",
    "model": "test",
    "text": render(decision("turn-1", "s0")),
  }
  try:
    for receiver in (mission, parser):
      for result in ({**value, "run_id": "stale"}, value, value):
        receiver.input({"port": "result", "payload": result})
    (state,) = states
    record = json.loads(state["payload"]["text"])
    assert state["port"] == "state"
    assert record["current_commands"] == decision("turn-1", "s0")["steps"][0]["actions"]
    assert record["history"] == [{"request_id": "turn-1", "message": "Raise the lift"}]
    assert proposals and all(item == value for item in proposals)
  finally:
    parser.stop()
    mission.stop()
    history.stop()


def test_chain_evidence_and_history_are_isolated_and_cleared_on_stop():
  from ei.node.system2_store import System2Store

  first, second = (System2Store("status", "run", "a" * 64) for _ in range(2))
  request = goal()
  assert first.remember("a", request, snapshot())
  assert not first.remember("b", request, snapshot())
  first.release("a")
  first.put_history(
    {"text": json.dumps({"history": [{"request_id": "a", "message": "How far?"}]})}
  )
  first.put_execution({"request_id": "a", "state": "checked"})
  assert second.take("a") is None and second.mission_context()["goal_history"] == []
  assert first.mission_context()["goal_history"] == [
    {"goal_id": "a", "goal": "move", "reply": "How far?", "status": "checked"}
  ]
  assert first.take("a") == (request, snapshot())
  assert first.take("a") is None
  assert first.remember("b", request, snapshot())
  first.close()
  first.put_execution({"state": "late"})
  assert first.take("b") is first.execution() is None
  assert first.mission_context()["goal_history"] == []
  assert not first.remember("c", request, snapshot())
  with pytest.raises(Reject):
    second.remember("observe-test", request, snapshot())
  with pytest.raises(Reject):
    second.remember("text", request, {**snapshot(), "run_id": "other"})


def test_environment_prompt_failure_survives_startup_cleanup(monkeypatch):
  def reject_prompt(_):
    raise ValueError("invalid prompt.md")

  monkeypatch.setattr("ei.lib.config.load_environment_prompt", reject_prompt)
  with pytest.raises(ValueError, match="invalid prompt.md"):
    runtime(Environment, lambda _: None)
