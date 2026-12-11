"""Periodic robot sessions serialize decisions and keep requesting without motion."""

from __future__ import annotations

import json
from queue import Empty, Queue

import pytest

from ei.node.bridge.command.dispatch_event import CommandDispatch
from ei.node.cognition.context.robot_event import RobotContext
from tests.ei.ei.test_explicit_robot_chain import runtime
from tests.ei.ei.test_robot_control import goal, snapshot


def test_periodic_session_waits_for_each_answer_and_survives_missing_observation():
  prompts = Queue()
  commands = Queue()
  latest = {}

  def route_context(event):
    port, payload = event["port"], event["payload"]
    if port == "snapshot":
      latest.update(payload)
    if port in ("snapshot", "intent", "text"):
      bridge.input({"port": "context" if port == "text" else port, "payload": payload})
    if port == "text":
      prompts.put((payload, latest.copy()))

  def route_bridge(event):
    if event["port"] == "feedback":
      context.input({"port": "feedback", "payload": event["payload"]})
    elif event["port"] == "command":
      commands.put(event["payload"])

  bridge = runtime(CommandDispatch, route_bridge, {"allow_wait": True})
  context = runtime(
    RobotContext,
    route_context,
    {"request_interval_seconds": 0.05, "max_iterations": 1},
  )
  available = False

  def read():
    if not available:
      raise BlockingIOError
    return snapshot()

  def answer(prompt, **decision):
    bridge.input(
      {
        "port": "text",
        "payload": {
          **prompt,
          "text": json.dumps(decision),
        },
      }
    )

  context.node.bind(
    read, lambda *_: pytest.fail("unexpected direct command"), lambda: None
  )
  try:
    context.input({"port": "goal", "payload": goal()})
    context.input({"port": "start", "payload": {"request_id": "periodic"}})
    first, missing = prompts.get(timeout=2)
    assert missing["members"] == []
    assert missing["capabilities"]["controls"] == []
    assert json.loads(first["text"])["use_image"] is False
    with pytest.raises(Empty):
      prompts.get(timeout=0.15)
    available = True
    answer(first, wait=True)
    second, observed = prompts.get(timeout=2)
    assert second["message_id"] != first["message_id"]
    assert observed["members"]
    answer(second, control_id="invalid", payload={})
    third, observed = prompts.get(timeout=2)
    user_context = json.loads(json.loads(third["text"])["messages"][-1]["content"])
    assert user_context["session"]["last_decision_feedback"]["outcome"] == "rejected"
    assert commands.empty()
    answer(third, control_id="lift", payload={"lift": 0.1, "lease_ms": 50})
    command = commands.get(timeout=2)
    with pytest.raises(Empty):
      prompts.get(timeout=0.15)
    context.input(
      {
        "port": "receipt",
        "payload": {
          "event_id": command["event_id"],
          "dispatcher": command["dispatcher"],
          "ok": False,
          "outcome": "rejected",
          "error": "plant rejected",
        },
      }
    )
    fourth, observed = prompts.get(timeout=2)
    answer(fourth, done=True)
    with pytest.raises(Empty):
      prompts.get(timeout=0.15)
    assert context.node.status()["state"] == "model_done"
    assert commands.empty()
  finally:
    context.stop()
    bridge.stop()
