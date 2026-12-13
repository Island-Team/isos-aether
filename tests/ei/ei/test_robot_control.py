"""Finite robot sessions at the model HTTP and owner callback boundaries."""

from __future__ import annotations

import json
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pytest

from ei.lib.node import Runtime, compile_node
from ei.lib.node.types import NodeContext
from ei.node.bridge.command.robot import RobotControl
from ei.node.bridge.command.robot_context import (
  action_feedback,
  action_object,
  build_request,
)
from ei.node.cognition.model.compact import render as render_compact


def goal(text="move"):
  return {
    "message_id": "m1",
    "source_id": "operator",
    "source_time": "2026-11-22T00:00:00Z",
    "sequence": 1,
    "text": text,
  }


def snapshot(index=0):
  return {
    "snapshot_id": f"s{index}",
    "run_id": "run",
    "revision": "a" * 64,
    "robot_id": "robot",
    "members": [
      {
        "id": "lift",
        "pool": "state",
        "type_id": "custom@v1",
        "source_node": "eos/hardware/torso/lift",
        "source_port": "state",
        "payload": {"position_m": index / 10},
        "cursor": {"sequence": index},
        "received_age_ms": 0,
      }
    ],
    "diagnostics": [],
    "capabilities": {
      "controls": [
        {
          "id": "lift",
          "node": "eos/hardware/torso/lift",
          "port": "command",
          "dispatcher": "eos/dispatcher/parts/lift",
          "part_port": "command",
          "schema": {
            "type": "object",
            "additionalProperties": False,
            "required": ["lift", "lease_ms"],
            "properties": {
              "lift": {"type": "number", "minimum": -1, "maximum": 1},
              "lease_ms": {"type": "integer", "minimum": 1, "maximum": 1000},
            },
          },
          "units": "normalized velocity",
          "positive_directions": {"lift": "up"},
          "prerequisites": ["lift"],
          "stop_payload": {"lift": 0, "lease_ms": 50},
        }
      ]
    },
  }


@pytest.fixture
def model():
  state = {"mode": "ok", "requests": []}
  entered, release = threading.Event(), threading.Event()

  class Handler(BaseHTTPRequestHandler):
    def do_POST(self):
      request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
      if self.path in {"/apply-template", "/tokenize"}:
        if state.get("count_mode") == "wait":
          entered.set()
          release.wait(2)
        if state.get("count_mode") == "invalid":
          self.send_response(503)
          self.send_header("Content-Length", "0")
          self.end_headers()
          return
        response = (
          {"prompt": json.dumps(request["messages"])}
          if self.path == "/apply-template"
          else {"tokens": [1] * state.get("input_tokens", 100)}
        )
        raw = json.dumps(response).encode()
        self.send_response(200)
        self.send_header("Content-Length", str(len(raw)))
        self.end_headers()
        try:
          self.wfile.write(raw)
        except (BrokenPipeError, ConnectionResetError):
          pass
        return
      state["requests"].append(request)
      content = request["messages"][-1]["content"]
      body = content[0]["text"] if isinstance(content, list) else content
      if body.startswith("{"):
        data = json.loads(body)
      else:
        from ei.node.cognition.model.compact import parse

        data = parse(body)
      entered.set()
      if state["mode"] == "wait":
        release.wait(2)
      action = {
        "request_id": data["request_id"],
        "snapshot_id": data["snapshot_id"],
        "control_id": "lift",
        "payload": {"lift": 0.1, "lease_ms": 50},
      }
      if state["mode"] == "invalid":
        action["payload"]["lift"] = 10
      if (
        state["mode"] == "done"
        or state["mode"] == "one-shot"
        and data["session"]["goal_completed_commands"] >= 1
      ):
        action = {
          "request_id": data["request_id"],
          "snapshot_id": data["snapshot_id"],
          "done": True,
        }
      if "reply" in state:
        action = state["reply"](data)
      raw = json.dumps(
        {
          "model": "test",
          "choices": [
            {
              "message": {
                "content": (
                  render_compact({**action, "protocol": "robot_task/2"})
                  if "robot_task/2" in request["messages"][0]["content"]
                  else json.dumps(action)
                )
              },
              "finish_reason": "stop",
            }
          ],
          "usage": {"prompt_tokens": 1, "completion_tokens": 1, "total_tokens": 2},
        }
      ).encode()
      self.send_response(200)
      self.send_header("Content-Length", str(len(raw)))
      self.end_headers()
      try:
        self.wfile.write(raw)
      except (BrokenPipeError, ConnectionResetError):
        pass

    def log_message(self, *args):
      pass

  server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
  thread = threading.Thread(target=server.serve_forever, daemon=True)
  thread.start()
  yield server.server_port, state, entered, release
  release.set()
  server.shutdown()
  server.server_close()
  thread.join()


def make(model, *, outcome="completed", **settings):
  context = NodeContext(
    {"settings": {"port": model[0], "model": "test", "max_iterations": 2, **settings}},
    "run",
    "a" * 64,
  )
  runtime = Runtime(RobotControl, compile_node(RobotControl), context, lambda _: None)
  commands = []

  reads = [0]

  def read():
    reads[0] += 1
    return snapshot(reads[0])

  def command(control, key, payload):
    commands.append((control, key, payload))
    return {"ok": outcome == "completed", "outcome": outcome}

  runtime.node.bind(read, command)
  runtime.start()
  runtime.input({"port": "goal", "payload": goal()})
  return runtime, commands


def wait(runtime):
  deadline = time.monotonic() + 3
  while runtime.node.status()["state"] in {"idle", "running"}:
    assert time.monotonic() < deadline, runtime.node.status()
    time.sleep(0.01)
  return runtime.node.status()


def test_context_prefix_stable_and_exact_units():
  first = build_request("a", goal(), snapshot())
  second = build_request("b", goal(), snapshot(1))
  assert first["messages"][:3] == second["messages"][:3]
  assert "positive_directions" in first["messages"][1]["content"]
  assert "position_m" in first["messages"][-1]["content"]
  absent = snapshot()
  absent["members"] = []
  absent_request = build_request("c", goal(), absent)
  assert absent_request["messages"][:3] == first["messages"][:3]
  assert '"available_controls":[]' in absent_request["messages"][-1]["content"]


def test_real_model_http_finite_session_and_no_replay(model):
  runtime, commands = make(model)
  try:
    runtime.input({"port": "start", "payload": {"request_id": "session"}})
    assert wait(runtime)["state"] == "iteration_limit"
    assert len(commands) == 2
    assert commands[0][1] != commands[1][1]
    runtime.input({"port": "start", "payload": {"request_id": "session"}})
    assert len(commands) == 2
    assert len(model[1]["requests"]) == 2
  finally:
    runtime.stop()


@pytest.mark.parametrize("outcome", ["rejected", "failed", "unknown"])
def test_no_replay_after_owner_rejection_failure_or_uncertainty(model, outcome):
  runtime, commands = make(model, outcome=outcome)
  try:
    runtime.input({"port": "start", "payload": {"request_id": "session"}})
    assert wait(runtime)["state"] == "failed"
    assert len(commands) == 1
  finally:
    runtime.stop()


def test_schema_rejection_before_command(model):
  model[1]["mode"] = "invalid"
  runtime, commands = make(model)
  try:
    runtime.input({"port": "start", "payload": {"request_id": "session"}})
    assert wait(runtime)["state"] == "failed"
    assert runtime.node.status().get("last_action") is None
    assert not commands
  finally:
    runtime.stop()


def test_stop_cancels_http_before_any_command(model):
  model[1]["mode"] = "wait"
  runtime, commands = make(model)
  try:
    runtime.input({"port": "start", "payload": {"request_id": "session"}})
    assert model[2].wait(2)
    runtime.input({"port": "stop", "payload": {"request_id": "session"}})
    assert wait(runtime)["state"] == "cancelled"
    assert not commands
  finally:
    model[3].set()
    runtime.stop()


def test_done_is_not_verified_success(model):
  model[1]["mode"] = "done"
  runtime, commands = make(model)
  try:
    runtime.input({"port": "start", "payload": {"request_id": "session"}})
    status = wait(runtime)
    assert status["state"] == "model_done"
    assert status["verified_success"] is False
    assert not commands
  finally:
    runtime.stop()


def test_action_duplicate_keys_reject():
  with pytest.raises(ValueError, match="duplicate"):
    action_object('{"done":true,"done":false}')


def test_stop_closes_touched_dispatcher_and_prevents_restart(model):
  runtime, commands = make(model, max_iterations=1)
  stopped = []

  def stop(control):
    stopped.append(control["dispatcher"])
    return {"ok": True, "state": "stopped"}

  runtime.node._stop_dispatcher = stop
  try:
    runtime.input({"port": "start", "payload": {"request_id": "session"}})
    assert wait(runtime)["state"] == "iteration_limit"
    runtime.input({"port": "stop", "payload": {"request_id": "stop"}})
    deadline = time.monotonic() + 2
    while not runtime.node.status().get("physical_stop"):
      assert time.monotonic() < deadline
      time.sleep(0.01)
    assert stopped == ["eos/dispatcher/parts/lift"]
    with pytest.raises(ValueError, match="new Run"):
      runtime.input({"port": "start", "payload": {"request_id": "another"}})
    assert len(commands) == 1
  finally:
    runtime.stop()


def test_authored_goal_source_rejects_first_wrong_publisher(model):
  runtime, _ = make(model)
  runtime.node._goal_source = "isos/ui/text/command"
  runtime.node._goal = None
  try:
    with pytest.raises(ValueError, match="authored source"):
      runtime.input({"port": "goal", "payload": goal()})
    valid = goal()
    valid["source_id"] = "isos/ui/text/command"
    runtime.input({"port": "goal", "payload": valid})
    runtime.input({"port": "goal", "payload": valid})
    conflict = {**valid, "text": "different"}
    with pytest.raises(ValueError, match="sequence"):
      runtime.input({"port": "goal", "payload": conflict})
  finally:
    runtime.stop()


@pytest.mark.parametrize("outcome", ["completed", "rejected", "unknown"])
def test_owner_binding_uses_unix_admission_and_fences_identity(
  model, tmp_path, outcome
):
  import socketserver
  from types import SimpleNamespace

  from ei.node.bridge.command.robot.owner import bind_robot, robot_input

  calls = []
  reads = [0]

  class EOS(BaseHTTPRequestHandler):
    def do_POST(self):
      request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
      calls.append((self.path, request))
      reply = {
        "schema_version": 1,
        "core": "eos",
        "ok": True,
        "run_id": "run",
        "revision": "a" * 64,
      }
      if self.path == "/v1/observe":
        reads[0] += 1
        reply["outputs"] = [
          {
            "node": request["node"],
            "output": {"port": "snapshot", "payload": snapshot(reads[0])},
          }
        ]
      elif self.path == "/v1/command":
        assert request["dispatcher"] == "eos/dispatcher/parts/lift"
        assert request["node"] == "eos/hardware/torso/lift"
        assert request["part_port"] == "command"
        reply.update(outcome=outcome, ok=outcome == "completed")
      elif self.path == "/v1/stop_dispatcher":
        reply["state"] = "stopped"
      raw = json.dumps(reply).encode()
      self.send_response(200)
      self.send_header("Content-Length", str(len(raw)))
      self.end_headers()
      self.wfile.write(raw)

    def log_message(self, *args):
      pass

  socket_path = str(tmp_path / "eos.sock")
  server = socketserver.ThreadingUnixStreamServer(socket_path, EOS)
  thread = threading.Thread(target=server.serve_forever, daemon=True)
  thread.start()
  owner = SimpleNamespace(
    run_id="run",
    revision="a" * 64,
    eos_owner_paths={"primary": socket_path},
    eos_owner_path=None,
    data_closed_run=None,
    cross_inputs={},
    custom_nodes={},
  )
  context = NodeContext(
    {"settings": {"port": model[0], "model": "test", "max_iterations": 1}},
    "run",
    "a" * 64,
  )
  runtime = Runtime(RobotControl, compile_node(RobotControl), context, lambda _: None)
  node_path = "ei/bridge/command/robot"
  owner.custom_nodes[node_path] = runtime
  bind_robot(
    owner,
    runtime,
    {
      "inputs": {
        "snapshot": {
          "node": "eos/primary/interface/egress/status",
          "output": "snapshot",
        },
        "goal": {
          "sources": [{"node": "isos/ui/text/command", "output": "text"}],
          "desired_rate_hz": {"max": 1},
        },
      }
    },
    node_path,
  )
  runtime.start()
  envelope = {
    "schema_version": 1,
    "core": "ei",
    "op": "robot-input",
    "run_id": "run",
    "revision": "a" * 64,
    "node": node_path,
  }
  try:
    value = {**goal(), "source_id": "isos/ui/text/command"}
    code, accepted = robot_input({**envelope, "port": "goal", "payload": value}, owner)
    assert code == 200
    assert accepted["status"]["session_active"] is False
    assert (
      robot_input(
        {**envelope, "port": "start", "payload": {"request_id": value["message_id"]}},
        owner,
      )[0]
      == 200
    )
    assert wait(runtime)["state"] == (
      "iteration_limit" if outcome == "completed" else "failed"
    )
    assert len([call for call in calls if call[0] == "/v1/command"]) == 1
    assert (
      robot_input(
        {**envelope, "port": "stop", "payload": {"request_id": "stop"}}, owner
      )[0]
      == 200
    )
    deadline = time.monotonic() + 2
    while not runtime.node.status().get("physical_stop"):
      assert time.monotonic() < deadline
      time.sleep(0.01)
    assert runtime.node.status()["physical_stop"][0]["state"] == "stopped"
    assert (
      robot_input(
        {
          **envelope,
          "revision": "b" * 64,
          "port": "start",
          "payload": {"request_id": "stale"},
        },
        owner,
      )[0]
      == 409
    )
  finally:
    runtime.stop()
    server.shutdown()
    server.server_close()
    thread.join()


def test_command_identity_is_unique_per_authored_robot_node(model):
  first, first_commands = make(model, max_iterations=1)
  second, second_commands = make(model, max_iterations=1)
  first.node._owner_node_path = "ei/bridge/command/first"
  second.node._owner_node_path = "ei/bridge/command/second"
  try:
    for runtime in (first, second):
      runtime.input({"port": "start", "payload": {"request_id": "same-session"}})
    assert wait(first)["state"] == "iteration_limit"
    assert wait(second)["state"] == "iteration_limit"
    assert first_commands[0][1] != second_commands[0][1]
  finally:
    first.stop()
    second.stop()


@pytest.mark.parametrize(
  "settings, expected",
  [({}, False), ({"enable_thinking": False}, False), ({"enable_thinking": True}, True)],
)
def test_direct_and_thinking_modes_use_existing_model_wire_flag(
  model, settings, expected
):
  runtime, commands = make(model, max_iterations=1, **settings)
  try:
    runtime.input({"port": "start", "payload": {"request_id": "session"}})
    assert wait(runtime)["state"] == "iteration_limit"
    assert (
      model[1]["requests"][0]["chat_template_kwargs"]["enable_thinking"] is expected
    )
    assert len(commands) == 1
  finally:
    runtime.stop()


def test_pool_warmup_wait_is_bounded_and_image_can_recover(model):
  runtime, commands = make(model, max_iterations=1)
  read, image = runtime.node._read, runtime.node._read_image
  remaining = [1, 1]

  def pending_read():
    if remaining[0]:
      remaining[0] -= 1
      raise BlockingIOError("pool_snapshot_warming_up")
    return read()

  def pending_image():
    if remaining[1]:
      remaining[1] -= 1
      raise BlockingIOError("pool_Empty")
    return image()

  runtime.node._read, runtime.node._read_image = pending_read, pending_image
  try:
    runtime.input({"port": "start", "payload": {"request_id": "warmup"}})
    assert wait(runtime)["state"] == "iteration_limit"
    assert len(commands) == 1
    assert remaining == [0, 0]
  finally:
    runtime.stop()


def test_operator_stop_before_delayed_start_is_final_until_new_run(model):
  runtime, commands = make(model)
  try:
    runtime.input({"port": "stop", "payload": {"request_id": "operator-stop"}})
    with pytest.raises(ValueError, match="new Run"):
      runtime.input({"port": "start", "payload": {"request_id": "delayed-start"}})
    assert runtime.node.status()["operator_stopped"] is True
    assert not commands
    assert not model[1]["requests"]
  finally:
    runtime.stop()

  # Only a fresh run-owned runtime resets the monotonic Stop fence.
  fresh, fresh_commands = make(model, max_iterations=1)
  try:
    fresh.input({"port": "start", "payload": {"request_id": "delayed-start"}})
    assert wait(fresh)["state"] == "iteration_limit"
    assert len(fresh_commands) == 1
  finally:
    fresh.stop()


def test_next_inference_contains_actual_command_receipt_and_goal_count(model):
  model[1]["mode"] = "one-shot"
  runtime, commands = make(model, max_iterations=3)
  try:
    runtime.input({"port": "start", "payload": {"request_id": "single-command"}})
    assert wait(runtime)["state"] == "model_done"
    assert len(commands) == 1
    first, second = model[1]["requests"]
    assert first["messages"][:3] == second["messages"][:3]
    before = json.loads(first["messages"][-1]["content"])
    after = json.loads(second["messages"][-1]["content"])
    assert before["last_action"] is None
    assert after["last_action"]["control_id"] == "lift"
    assert after["last_action"]["payload"] == commands[0][2]
    assert after["last_action"]["receipt"] == {"ok": True, "outcome": "completed"}
    assert after["last_action"]["goal_message_id"] == "m1"
    assert after["last_action"]["verified_goal_success"] is False
    assert after["session"]["iteration"] == 2
    assert after["session"]["goal_completed_commands"] == 1
    assert after["session"]["goal_submitted_commands"] == 1
  finally:
    runtime.stop()


def test_replaced_goal_does_not_inherit_inflight_command_feedback(model):
  runtime, commands = make(model)
  original = runtime.node._command

  def command(control, key, payload):
    if not commands:
      runtime.node.on_goal(
        {**goal("replacement goal"), "message_id": "m2", "sequence": 2}
      )
    return original(control, key, payload)

  runtime.node._command = command
  try:
    runtime.input({"port": "start", "payload": {"request_id": "session"}})
    assert wait(runtime)["state"] == "iteration_limit"
    after = json.loads(model[1]["requests"][1]["messages"][-1]["content"])
    assert after["last_action"] is None
    assert after["session"]["goal_submitted_commands"] == 0
    assert after["session"]["goal_completed_commands"] == 0
  finally:
    runtime.stop()


def test_action_feedback_is_bounded_and_stays_in_volatile_suffix():
  feedback = action_feedback(
    goal(),
    "session",
    1,
    "request",
    "lift",
    {"lift": 0.1},
    {"ok": True, "outcome": "completed", "reasoning_content": "private"},
  )
  first = build_request("first", goal(), snapshot())
  second = build_request(
    "second", goal(), snapshot(1), last_action=feedback, session={"iteration": 2}
  )
  assert first["messages"][:3] == second["messages"][:3]
  suffix = json.loads(second["messages"][-1]["content"])
  assert suffix["last_action"] == feedback
  assert "reasoning_content" not in feedback["receipt"]
  large = action_feedback(
    goal(),
    "session",
    1,
    "request",
    "lift",
    {"data": "x" * 20000},
    {"ok": True, "outcome": "completed"},
  )
  assert len(json.dumps(large).encode()) <= 8192
  assert "payload" not in large
  assert large["payload_omitted"]
  assert large["verified_goal_success"] is False
  large_id = action_feedback(
    goal(),
    "session",
    1,
    "request",
    "x" * 20000,
    {},
    {"ok": True, "outcome": "completed"},
  )
  assert len(json.dumps(large_id).encode()) <= 8192
  assert "control_id_sha256" in large_id


def test_full_resolution_robot_context_records_admitted_image_evidence(model):
  import base64
  import hashlib
  from pathlib import Path

  pixels = (
    Path(__file__).parents[1] / "fixtures/media/camera-1280x720.jpg"
  ).read_bytes()
  model[1]["mode"] = "done"
  runtime, commands = make(model)
  runtime.node._read_image = lambda: {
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
  }
  try:
    runtime.input({"port": "start", "payload": {"request_id": "camera-session"}})
    state = wait(runtime)
    assert state["state"] == "model_done"
    assert state["last_model_image"]["width_px"] == 1280
    assert state["last_model_image"]["height_px"] == 720
    assert state["last_model_image"]["decoded_bytes"] == len(pixels)
    assert state["last_model_image"]["sha256"] == hashlib.sha256(pixels).hexdigest()
    content = model[1]["requests"][0]["messages"][-1]["content"]
    assert base64.b64decode(content[1]["image_url"]["url"].split(",", 1)[1]) == pixels
    assert not commands
  finally:
    runtime.stop()
