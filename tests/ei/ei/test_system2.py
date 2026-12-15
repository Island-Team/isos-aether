"""Environment and busy inference through the SDK and local HTTP."""

import time

import pytest

from ei.lib.node import Reject
from ei.node.cognition.context.environment import Environment
from ei.node.cognition.context.observations import Observations
from ei.node.cognition.model.compact import parse
from ei.node.cognition.model.llama import LlamaInference
from tests.ei.ei import system2_fixtures
from tests.ei.ei.system2_fixtures import runtime, snapshot, wait_until

model = system2_fixtures.model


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

  try:
    for name, cls, settings in (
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
    nodes["context"].input({"port": "hear_text", "payload": "report status"})
    wait_until(
      lambda: (
        len([v for v in values("model", "result") if v["status"] == "completed"]) == 3
      )
    )
    messages = state["requests"][-1]["messages"]
    assert parse(messages[2]["content"])["goal"]["text"] == "report status"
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


def test_environment_prompt_failure_survives_startup_cleanup(monkeypatch):
  def reject_prompt(_):
    raise ValueError("invalid prompt.md")

  monkeypatch.setattr("ei.lib.config.load_environment_prompt", reject_prompt)
  with pytest.raises(ValueError, match="invalid prompt.md"):
    runtime(Environment, lambda _: None)
