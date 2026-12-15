"""System 2 test fixtures for the model HTTP and owner callback boundaries."""

from __future__ import annotations

import json
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer

import pytest
from ei.lib.node import Runtime, compile_node
from ei.lib.node.types import NodeContext
from ei.node.cognition.model.compact import parse, render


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
              "lease_ms": {
                "type": "integer",
                "minimum": 1,
                "maximum": 1000,
              },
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
      data = parse(body)
      entered.set()
      if state["mode"] == "wait":
        release.wait(2)
      action = state["reply"](data)
      raw = json.dumps(
        {
          "model": "test",
          "choices": [
            {
              "message": {
                "content": render(action),
              },
              "finish_reason": "stop",
            }
          ],
          "usage": {
            "prompt_tokens": 1,
            "completion_tokens": 1,
            "total_tokens": 2,
          },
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


def runtime(cls, emit, settings=None):
  return Runtime(
    cls,
    compile_node(cls),
    NodeContext({"settings": settings or {}}, "run", "a" * 64),
    emit,
  ).start()


def decision(key, snap, *, kind="plan"):
  return {
    "protocol": "robot_task/3",
    "request_id": key,
    "snapshot_id": snap,
    "kind": kind,
    "observation": "lift position is measured; holding is unknown",
    "message": "How far?" if kind == "clarify" else "Raise the lift",
    "steps": []
    if kind != "plan"
    else [
      {
        "actions": [
          {
            "control_id": "lift",
            "payload": {"lift": 0.1, "lease_ms": 50},
            "checks": [
              {
                "member_id": "lift",
                "pointer": "/position_m",
                "operation": "near",
                "value": 0.1,
                "tolerance": 0.001,
              }
            ],
          }
        ]
      }
    ],
  }


def wait_until(predicate, timeout=3):
  deadline = time.monotonic() + timeout
  while time.monotonic() < deadline:
    if predicate():
      return
    time.sleep(0.005)
  raise AssertionError("task did not reach expected state")
