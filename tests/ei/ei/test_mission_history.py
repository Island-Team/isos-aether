"""Mission records model replies without performing commands."""

import json

import pytest
from ei.lib.node import Reject
from ei.node.cognition.model.compact import render
from ei.node.mission.decision.history import History
from ei.node.mission.decision.system2 import System2
from tests.ei.ei.system2_fixtures import decision, runtime


def result(request_id: str, text: str) -> dict:
  return {
    "port": "result",
    "payload": {
      "request_id": request_id,
      "run_id": "run",
      "revision": "a" * 64,
      "status": "completed",
      "finish_reason": "stop",
      "model": "test",
      "text": text,
    },
  }


def test_only_history_retains_results_and_suppresses_duplicates():
  projections, states = [], []
  history = runtime(History, states.append, {"retained_results": 2})

  def forward(item):
    projections.append(json.loads(item["payload"]["text"]))
    history.input(item)

  mission = runtime(System2, forward)
  try:
    plan = decision("r1", "s0")
    mission.input(result("observe-1", "idle"))
    mission.input(result("r1", render(plan)))
    mission.input(result("r1", render(plan)))
    mission.input(result("r2", "plain reply"))
    mission.input(result("r3", "x" * 600))
    assert len(projections) == 4
    assert all(len(item["history"]) == 1 for item in projections)
    assert [state["payload"]["sequence"] for state in states] == [1, 2, 3]
    assert (
      json.loads(states[0]["payload"]["text"])["current_commands"]
      == plan["steps"][0]["actions"]
    )
    assert json.loads(states[-1]["payload"]["text"]) == {
      "history": [
        {"request_id": "r2", "message": "plain reply"},
        {"request_id": "r3", "message": "x" * 512},
      ],
      "current_commands": [],
    }
  finally:
    mission.stop()
    history.stop()
  with pytest.raises(Reject):
    history.input(states[0])


def test_history_rejects_malformed_or_mismatched_record_without_retaining_it():
  projections, states = [], []
  mission = runtime(System2, projections.append)
  history = runtime(History, states.append)
  try:
    mission.input(result("r1", "hello"))
    (state,) = projections
    for change in ({"text": "ordinary text"}, {"message_id": "r2"}):
      with pytest.raises(Reject):
        history.input({"port": "state", "payload": {**state["payload"], **change}})
    history.input(state)
    assert len(states) == 1
    assert states[0]["payload"]["sequence"] == 1
  finally:
    mission.stop()
    history.stop()


def test_history_limits_published_text_and_preserves_latest_commands():
  states = []
  history = runtime(History, states.append)
  mission = runtime(System2, history.input)
  try:
    for key in ("r1", "r2", "r3"):
      mission.input(result(key, "x" * 512))
    for key in ("large", "oversize"):
      plan = decision(key, "s0")
      if key == "large":
        plan["steps"][0]["actions"][0]["payload"]["description"] = "a" * 15000
      else:
        # Compact exponents expand when the projection normalizes JSON numbers.
        plan["steps"][0]["actions"][0]["payload"]["values"] = [1e9] * 1600
      text = render(plan).replace("1000000000.0", "1e9")
      mission.input(result(key, text))
      text = states[-1]["payload"]["text"]
      assert len(text) <= 16384
      record = json.loads(text)
      assert record["history"][-1]["request_id"] == key
      if key == "large":
        assert len(record["history"]) < 4
        assert record["current_commands"] == plan["steps"][0]["actions"]
      else:
        assert record["current_commands"] == [{"control_id": "lift"}]
  finally:
    mission.stop()
    history.stop()
