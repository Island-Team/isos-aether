"""Visible SDK nodes preserve the model-text/typed-command boundary."""

from __future__ import annotations

import base64
import json
import threading
import time
from pathlib import Path

import pytest
from ei.lib.node import Runtime, compile_node
from ei.lib.node.types import NodeContext
from ei.node.bridge.command.dispatch import CommandDispatch
from ei.node.bridge.command.dispatch_event import EventCommandDispatch
from ei.node.bridge.command.robot_context import build_request
from ei.node.cognition.context.robot import TEXT_CONTRACT, RobotContext
from ei.node.cognition.context.robot_event import EventRobotContext
from ei.node.cognition.model.llama import LlamaInference
from ei.tests.ei.test_robot_control import goal, model, snapshot  # noqa: F401


def runtime(cls, emit, settings=None):
  return Runtime(
    cls,
    compile_node(cls),
    NodeContext({"settings": settings or {}}, "run", "a" * 64),
    emit,
  ).start()


def test_text_ports_use_one_contract_and_image_is_separate():
  for cls in (RobotContext, LlamaInference, CommandDispatch):
    spec = compile_node(cls)
    for port in [*spec.inputs.values(), *spec.outputs.values()]:
      if port.codec.descriptor["id"] == "text_message@v0.1":
        assert port.contract == TEXT_CONTRACT
  assert "image" in compile_node(LlamaInference).inputs


def test_context_receipt_route_comes_from_dispatcher_admission():
  routes = [
    route for route in compile_node(RobotContext).routes if route["input"] == "receipt"
  ]
  assert len(routes) == 1
  assert routes[0]["source_type"] == "eos.dispatcher.parts.control@v0.2"
  assert routes[0]["output"] == "receipt"
  assert routes[0]["data_type"] == "command_receipt@v0.1"
  assert routes[0]["transport"] == "unix_socket"


def test_bridge_typed_command_replay_goal_fence_and_stop():
  outputs = []
  node = runtime(CommandDispatch, outputs.append)
  try:
    node.input({"port": "snapshot", "payload": snapshot()})
    request = {**goal(), "message_id": "r1"}
    node.input({"port": "context", "payload": request})
    answer = {
      **request,
      "text": json.dumps(
        {
          "request_id": "r1",
          "snapshot_id": "s0",
          "control_id": "lift",
          "payload": {"lift": 0.1, "lease_ms": 50},
        }
      ),
    }
    node.input({"port": "text", "payload": answer})
    assert outputs[-1]["port"] == "command"
    assert outputs[-1]["payload"]["node"] == "eos/hardware/torso/lift"
    node.input({"port": "text", "payload": answer})
    assert outputs[-1]["port"] == "feedback"
    assert "replay" in outputs[-1]["payload"]["text"]
    node.input({"port": "context", "payload": {**request, "message_id": "r2"}})
    node.input({"port": "intent", "payload": {**goal("other"), "message_id": "g2"}})
    node.input({"port": "text", "payload": {**answer, "message_id": "r2"}})
    assert "armed context" in outputs[-1]["payload"]["text"]
    node.input({"port": "stop", "payload": {"request_id": "stop1"}})
    assert outputs[-1]["payload"]["op"] == "stop"
  finally:
    node.stop()


def test_direct_model_command_derives_one_simulator_step_lease():
  current = snapshot()
  control = current["capabilities"]["controls"][0]
  control["motion"] = {"kind": "torso_relative", "step_seconds": 0.0505}
  request = build_request("r1", goal(), current, derive_command_lease=True)
  advertised = json.loads(request["messages"][1]["content"])["capabilities"][
    "controls"
  ][0]["schema"]
  assert advertised["required"] == ["lift"]
  assert "lease_ms" not in advertised["properties"]
  assert "lease_ms" in control["schema"]["required"]

  outputs = []
  node = runtime(CommandDispatch, outputs.append, {"derive_command_lease": True})
  try:
    node.input({"port": "snapshot", "payload": current})
    context = {**goal(), "message_id": "r1"}
    node.input({"port": "context", "payload": context})
    decision = {
      "request_id": "r1",
      "snapshot_id": "s0",
      "control_id": "lift",
      "payload": {"lift": 0.1, "lease_ms": 10},
    }
    node.input({"port": "text", "payload": {**context, "text": json.dumps(decision)}})
    assert outputs[-1]["port"] == "feedback"
    assert "omit the runtime-derived lease" in outputs[-1]["payload"]["text"]
    assert not any(output["port"] == "command" for output in outputs)

    decision["payload"].pop("lease_ms")
    node.input({"port": "text", "payload": {**context, "text": json.dumps(decision)}})
    assert outputs[-1]["port"] == "command"
    assert outputs[-1]["payload"]["payload"] == {"lift": 0.1, "lease_ms": 51}
  finally:
    node.stop()


def test_wait_does_not_publish_a_command_or_consume_command_capacity():
  outputs = []
  settings = {"allow_wait": True, "retained_commands": 1}
  node = runtime(CommandDispatch, outputs.append, settings)
  try:
    node.input({"port": "snapshot", "payload": snapshot()})
    for index in range(2):
      request_id = f"r{index}"
      context = {**goal(), "message_id": request_id}
      node.input({"port": "context", "payload": context})
      decision = {"request_id": request_id, "snapshot_id": "s0", "wait": True}
      answer = {**context, "text": json.dumps(decision)}
      node.input({"port": "text", "payload": answer})
      assert json.loads(outputs[-1]["payload"]["text"]) == decision
      node.input({"port": "text", "payload": answer})
      assert "replay" in outputs[-1]["payload"]["text"]
    assert {output["port"] for output in outputs} == {"feedback"}

    context = {**goal(), "message_id": "command"}
    node.input({"port": "context", "payload": context})
    decision = {
      "request_id": "command",
      "snapshot_id": "s0",
      "control_id": "lift",
      "payload": {"lift": 0.1, "lease_ms": 50},
    }
    node.input({"port": "text", "payload": {**context, "text": json.dumps(decision)}})
    assert outputs[-1]["port"] == "command"
    for field in ("wait", "done"):
      context = {**goal(), "message_id": field}
      node.input({"port": "context", "payload": context})
      decision = {"request_id": field, "snapshot_id": "s0", field: True}
      node.input({"port": "text", "payload": {**context, "text": json.dumps(decision)}})
      assert outputs[-1]["port"] == "feedback"
      assert json.loads(outputs[-1]["payload"]["text"]) == decision
    assert sum(output["port"] == "command" for output in outputs) == 1
  finally:
    node.stop()


def test_stop_retains_dispatcher_when_observations_become_unavailable():
  outputs = []
  node = runtime(CommandDispatch, outputs.append)
  try:
    node.input({"port": "snapshot", "payload": snapshot()})
    degraded = snapshot(1)
    degraded["capabilities"]["controls"] = []
    node.input({"port": "snapshot", "payload": degraded})
    node.input({"port": "stop", "payload": {"request_id": "stop"}})
    assert outputs[-1]["port"] == "command"
    assert outputs[-1]["payload"]["op"] == "stop"
    assert outputs[-1]["payload"]["dispatcher"] == "eos/dispatcher/parts/lift"
  finally:
    node.stop()


@pytest.mark.parametrize(
  ("bridge", "controller", "identity_field"),
  [
    (CommandDispatch, RobotContext, "command_id"),
    (EventCommandDispatch, EventRobotContext, "event_id"),
  ],
)
def test_visible_context_llama_bridge_loop(model, bridge, controller, identity_field):  # noqa: F811
  server, state, _entered, _release = model
  state["mode"] = "one-shot"
  commands = []
  nodes = {}
  counter = [0]

  def read():
    counter[0] += 1
    return snapshot(counter[0])

  def emit_context(value):
    if value["port"] in {"text", "snapshot", "intent"}:
      nodes["bridge"].input(
        {
          "port": "context" if value["port"] == "text" else value["port"],
          "payload": value["payload"],
        }
      )
    if value["port"] == "image":
      nodes["llama"].input({"port": "image", "payload": value["payload"]})
    if value["port"] == "text":
      nodes["llama"].input({"port": "text", "payload": value["payload"]})

  def emit_bridge(value):
    if value["port"] == "command":
      command = value["payload"]
      commands.append(command)
      nodes["context"].input(
        {
          "port": "receipt",
          "payload": {
            identity_field: command[identity_field],
            "ok": True,
            "outcome": "completed",
            "dispatcher": command["dispatcher"],
            "error": None,
          },
        }
      )
    elif value["port"] == "feedback":
      nodes["context"].input({"port": "feedback", "payload": value["payload"]})

  nodes["bridge"] = runtime(bridge, emit_bridge)
  nodes["llama"] = runtime(
    LlamaInference,
    lambda value: (
      nodes["bridge"].input({"port": "text", "payload": value["payload"]})
      if value["port"] == "text"
      else None
    ),
    {"port": server, "model": "test"},
  )
  nodes["context"] = runtime(controller, emit_context)
  context = nodes["context"].node
  pixels = (
    Path(__file__).parents[1] / "fixtures/media/camera-1280x720.jpg"
  ).read_bytes()
  context.bind(
    read,
    lambda *_: (_ for _ in ()).throw(AssertionError("hidden command callback used")),
    lambda: {
      "sample": {
        "clock": "simulation",
        "source_time_ns": 1,
        "sequence": 1,
        "frame_id": "agent",
      },
      "width_px": 1280,
      "height_px": 720,
      "encoding": "jpeg",
      "data": base64.b64encode(pixels).decode(),
    },
  )
  try:
    nodes["context"].input({"port": "goal", "payload": goal("raise once")})
    nodes["context"].input({"port": "start", "payload": {"request_id": "session"}})
    deadline = time.monotonic() + 4
    while time.monotonic() < deadline and context.status()["state"] == "running":
      time.sleep(0.01)
    assert context.status()["state"] == "model_done", context.status()
    assert len(commands) == 1
    assert len(state["requests"]) == 2
    assert all(
      request["chat_template_kwargs"] == {"enable_thinking": False}
      for request in state["requests"]
    )
    content = state["requests"][0]["messages"][-1]["content"]
    assert base64.b64decode(content[1]["image_url"]["url"].partition(",")[2]) == pixels
    assert context.status()["last_model_image"]["width_px"] == 1280
    assert context.status()["last_model_image"]["height_px"] == 720
    followup = json.loads(state["requests"][1]["messages"][-1]["content"][0]["text"])
    assert followup["last_action"]["control_id"] == "lift"
    assert followup["last_action"]["payload"] == {"lift": 0.1, "lease_ms": 50}
    assert followup["last_action"]["goal_message_id"] == "m1"
    assert (
      followup["last_action"]["receipt"][identity_field] == commands[0][identity_field]
    )
    assert followup["session"]["goal_submitted_commands"] == 1
    assert followup["session"]["goal_completed_commands"] == 1
    assert not hasattr(context, "_infer")
  finally:
    for node in reversed(list(nodes.values())):
      node.stop()


def test_context_stop_reports_only_matching_eos_receipt():
  outputs = []
  node = runtime(RobotContext, outputs.append)
  context = node.node
  context.bind(lambda: snapshot(), lambda *_: None)
  context._read_receipt = lambda: {
    "command_id": "stop-stop1-0",
    "ok": True,
    "outcome": "stopped",
    "dispatcher": "eos/dispatcher/parts/lift",
    "error": None,
  }
  try:
    node.input({"port": "snapshot", "payload": snapshot()})
    node.input({"port": "stop", "payload": {"request_id": "stop1"}})
    deadline = time.monotonic() + 1
    while (
      context.status().get("stop_status") == "pending" and time.monotonic() < deadline
    ):
      time.sleep(0.01)
    assert context.status()["stop_status"] == "stopped"
    assert context.status()["physical_stop"][0]["command_id"] == "stop-stop1-0"
    assert outputs[-1]["port"] == "cancel"
  finally:
    node.stop()


def test_replaced_goal_does_not_receive_inflight_action_or_counts():
  first = threading.Event()
  emitted = []
  sequence = [0]
  holder = {}

  def read():
    sequence[0] += 1
    return snapshot(sequence[0])

  def emit(value):
    if value["port"] != "text":
      return
    request = json.loads(value["payload"]["text"])
    emitted.append(request)
    if len(emitted) == 1:
      first.set()
    else:
      dynamic = json.loads(request["messages"][-1]["content"])
      holder["runtime"].input(
        {
          "port": "feedback",
          "payload": {
            **goal(),
            "message_id": request["request_id"],
            "text": json.dumps(
              {
                "request_id": request["request_id"],
                "snapshot_id": dynamic["snapshot_id"],
                "done": True,
              }
            ),
          },
        }
      )

  node = runtime(RobotContext, emit)
  holder["runtime"] = node
  node.node.bind(read, lambda *_: None)
  try:
    node.input({"port": "goal", "payload": goal("old")})
    node.input({"port": "start", "payload": {"request_id": "session"}})
    assert first.wait(1)
    key = emitted[0]["request_id"]
    node.input(
      {
        "port": "feedback",
        "payload": {
          **goal(),
          "text": json.dumps(
            {
              "kind": "submitted",
              "request_id": key,
              "control_id": "lift",
              "payload": {"lift": 0.1, "lease_ms": 50},
            }
          ),
        },
      }
    )
    node.input(
      {
        "port": "goal",
        "payload": {
          **goal("new"),
          "message_id": "m2",
          "sequence": 2,
          "source_time": "2026-11-22T00:00:01Z",
        },
      }
    )
    node.input(
      {
        "port": "receipt",
        "payload": {
          "command_id": key,
          "ok": True,
          "outcome": "completed",
          "dispatcher": "eos/dispatcher/parts/lift",
          "error": None,
        },
      }
    )
    deadline = time.monotonic() + 2
    while node.node.status()["state"] == "running" and time.monotonic() < deadline:
      time.sleep(0.01)
    assert node.node.status()["state"] == "model_done", node.node.status()
    assert len(emitted) == 2
    dynamic = json.loads(emitted[1]["messages"][-1]["content"])
    assert dynamic["last_action"] is None
    assert dynamic["session"]["goal_submitted_commands"] == 0
    assert dynamic["session"]["goal_completed_commands"] == 0
    assert (
      json.loads(emitted[1]["messages"][2]["content"])["goal"]["message_id"] == "m2"
    )
  finally:
    node.stop()


def test_submitted_feedback_is_bounded_without_fabricated_payload():
  outputs = []
  node = runtime(CommandDispatch, outputs.append, {"max_feedback_bytes": 512})
  current = snapshot()
  current["capabilities"]["controls"][0]["schema"] = {"type": "object"}
  try:
    node.input({"port": "snapshot", "payload": current})
    request = {**goal(), "message_id": "r1"}
    node.input({"port": "context", "payload": request})
    node.input(
      {
        "port": "text",
        "payload": {
          **request,
          "text": json.dumps(
            {
              "request_id": "r1",
              "snapshot_id": "s0",
              "control_id": "lift",
              "payload": {"blob": "x" * 2000},
            }
          ),
        },
      }
    )
    evidence = json.loads(outputs[0]["payload"]["text"])
    assert evidence["kind"] == "submitted"
    assert "payload" not in evidence
    assert "payload_sha256" in evidence
    assert len(outputs[0]["payload"]["text"].encode()) <= 512
    assert outputs[1]["port"] == "command"
    assert outputs[1]["payload"]["payload"] == {"blob": "x" * 2000}
  finally:
    node.stop()


def test_rejected_actual_receipt_retains_action_reason_without_completion_count():
  holder = {}
  calls = []

  def emit(value):
    if value["port"] != "text":
      return
    key = value["payload"]["message_id"]
    calls.append(key)
    holder["node"].input(
      {
        "port": "feedback",
        "payload": {
          **goal(),
          "text": json.dumps(
            {
              "kind": "submitted",
              "request_id": key,
              "control_id": "lift",
              "payload": {"lift": 0.1, "lease_ms": 50},
            }
          ),
        },
      }
    )
    holder["node"].input(
      {
        "port": "receipt",
        "payload": {
          "command_id": key,
          "ok": False,
          "outcome": "rejected",
          "dispatcher": "eos/dispatcher/parts/lift",
          "error": "hardware rejected step",
        },
      }
    )

  node = runtime(RobotContext, emit)
  holder["node"] = node
  node.node.bind(lambda: snapshot(), lambda *_: None)
  try:
    node.input({"port": "goal", "payload": goal()})
    node.input({"port": "start", "payload": {"request_id": "session"}})
    deadline = time.monotonic() + 1
    while node.node.status()["state"] == "running" and time.monotonic() < deadline:
      time.sleep(0.01)
    state = node.node.status()
    assert state["state"] == "failed", state
    assert state["error"] == "hardware rejected step"
    assert state["last_command"]["outcome"] == "rejected"
    assert state["last_action"]["control_id"] == "lift"
    assert state["last_action"]["payload"] == {"lift": 0.1, "lease_ms": 50}
    assert state["last_action"]["receipt"]["error"] == "hardware rejected step"
    assert node.node._goal_submitted_commands == 1
    assert node.node._goal_completed_commands == 0
    assert node.node._pending_action is None
    assert len(calls) == 1
  finally:
    node.stop()
