"""Real owner graph composition from part status through HTTP inference to proposal."""

from __future__ import annotations

import json
import threading
import time
from datetime import UTC, datetime
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path

import pytest
from ei.core.system.owner_service import _Handler, _OwnerServer
from ei.core.system.setup import _validate_ei_graph

PART = "ei/cognition/context/part"
COMPILER = "ei/cognition/context/compiler"
INFER = "ei/cognition/model/openai"
TRANSLATOR = "ei/cognition/output/translator"


@pytest.fixture
def chain_backend():
  state = {
    "mode": "valid",
    "requests": [],
    "blocked": False,
    "entered": threading.Event(),
    "release": threading.Event(),
  }

  class Handler(BaseHTTPRequestHandler):
    def do_POST(self):
      request = json.loads(self.rfile.read(int(self.headers["Content-Length"])))
      state["requests"].append(request)
      state["entered"].set()
      if state["blocked"]:
        state["release"].wait(3)
      context = json.loads(request["messages"][-1]["content"])
      action = {
        "action_id": "action-1",
        "request_id": context["context_id"],
        "context_id": "old-context"
        if state["mode"] == "old-context"
        else context["context_id"],
        "target": "arm",
        "primitive": "move",
        "version": "1",
        "arguments": {"position": 0.5},
      }
      body = {
        "model": "test-model",
        "choices": [
          {
            "message": {
              "content": "malformed"
              if state["mode"] == "malformed"
              else json.dumps(action)
            },
            "finish_reason": "stop",
          }
        ],
      }
      raw = json.dumps(body).encode()
      self.send_response(200)
      self.send_header("Content-Length", str(len(raw)))
      self.end_headers()
      self.wfile.write(raw)

    def log_message(self, *_args):
      pass

  backend = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
  thread = threading.Thread(target=backend.serve_forever, daemon=True)
  thread.start()
  yield backend.server_port, state
  state["release"].set()
  backend.shutdown()
  backend.server_close()
  thread.join()


def graph(port, translator_first=False):
  demo = json.loads(
    (
      Path(__file__).parents[3] / "tests/fixtures/graph/mock-control.nodes.json"
    ).read_text()
  )
  layers = {}
  for path, node in demo["nodes"].items():
    core, *parts = path.split("/")
    if core != "ei":
      continue
    layer, group, identifier = parts
    layers.setdefault(layer, {"groups": {}})["groups"].setdefault(group, {"nodes": {}})[
      "nodes"
    ][identifier] = node
  settings = layers["cognition"]["groups"]["model"]["nodes"]["openai"]["settings"]
  assert settings["base_url"] == "http://127.0.0.1:18011/v1"
  settings.update(base_url=f"http://127.0.0.1:{port}/v1", model="test-model")
  if translator_first:
    groups = layers["cognition"]["groups"]
    layers["cognition"]["groups"] = {
      "output": groups["output"],
      **{key: value for key, value in groups.items() if key != "output"},
    }
  return {"version": "0.2.1", "cores": {"ei": {"layers": layers}}}


def input_node(owner, node, port, payload):
  owner.custom_nodes[node].input({"port": port, "payload": payload})


def observe_input(owner, node, port, predicate=lambda _value: True):
  processed = threading.Event()
  runtime = owner.custom_nodes[node]
  original = runtime._handlers[port]

  def observe(value):
    try:
      return original(value)
    finally:
      if predicate(value):
        processed.set()

  runtime._handlers[port] = observe
  return processed


def compile_request(owner):
  stamp = datetime.now(UTC).isoformat()
  envelope = {
    "message_id": "state-1",
    "source_id": "sim",
    "source_time": stamp,
    "sequence": 1,
  }
  section_processed = observe_input(owner, COMPILER, "section")
  input_node(
    owner, PART, "status", {**envelope, "part_id": "arm", "status": {"position": 0.0}}
  )
  assert section_processed.wait(2)
  input_node(
    owner,
    COMPILER,
    "goal",
    {
      **envelope,
      "message_id": "goal-1",
      "source_id": "operator",
      "text": "Use arm move version 1 to reach position 0.5.",
    },
  )
  input_node(owner, COMPILER, "compile", {"request_id": "r1"})


def await_completion(owner, rejected=False, key="r1"):
  result_processed = observe_input(
    owner, TRANSLATOR, "result", lambda value: value["status"] != "running"
  )
  deadline = time.monotonic() + 3
  with owner.output_condition:
    assert owner.output_condition.wait_for(
      lambda: any(
        item["port"] == "result" and item["payload"]["request_id"] == key
        for item in owner.node_outputs[INFER]
      ),
      timeout=3,
    )
  while time.monotonic() < deadline:
    snapshots = [
      item["payload"]
      for item in owner.node_outputs[INFER]
      if item["port"] == "result" and item["payload"]["request_id"] == key
    ]
    if snapshots[-1]["status"] != "running":
      assert result_processed.wait(2)
      return snapshots[-1]
    with owner.output_condition:
      owner.output_condition.wait(timeout=0.005)
  pytest.fail("HTTP inference did not complete")


@pytest.mark.parametrize("translator_first", [False, True])
def test_owner_routes_context_http_inference_and_single_fenced_proposal(
  chain_backend, tmp_path, translator_first
):
  port, state = chain_backend
  configuration = graph(port, translator_first)
  _validate_ei_graph(configuration)
  owner = _OwnerServer(str(tmp_path / "ei.sock"), _Handler)
  try:
    owner.start_nodes(configuration, [], "run-1", "a" * 64)
    assert state["requests"] == []
    compile_request(owner)
    assert await_completion(owner)["status"] == "completed"
    proposals = owner.node_outputs[TRANSLATOR]
    assert len(proposals) == 1
    assert proposals[0]["payload"]["arguments"] == {"position": 0.5}
    sent = json.loads(state["requests"][0]["messages"][-1]["content"])
    assert sent["context_id"] == "r1"
    assert json.loads(sent["sections"][0]["text"]) == {"position": 0.0}
    input_node(owner, COMPILER, "compile", {"request_id": "r1"})
    assert len(proposals) == 1
    assert len(state["requests"]) == 1
    nodes = list(owner.custom_nodes.values())
    owner._close_nodes()
    assert all(not node.ready() for node in nodes)
    for node in nodes:
      with pytest.raises(ValueError):
        node.input({"port": "compile", "payload": {"request_id": "r2"}})
  finally:
    owner.server_close()


@pytest.mark.parametrize("mode", ["malformed", "old-context"])
def test_owner_never_proposes_unusable_model_output(chain_backend, tmp_path, mode):
  port, state = chain_backend
  state["mode"] = mode
  owner = _OwnerServer(str(tmp_path / "ei.sock"), _Handler)
  try:
    owner.start_nodes(graph(port), [], "run-1", "a" * 64)
    compile_request(owner)
    assert await_completion(owner, rejected=True)["status"] == "completed"
    assert owner.node_outputs[TRANSLATOR] == []
  finally:
    owner.server_close()


@pytest.mark.parametrize("translator_first", [False, True])
def test_busy_inference_leaves_partial_fanout_without_executing_new_request(
  chain_backend, tmp_path, translator_first
):
  port, state = chain_backend
  state["blocked"] = True
  owner = _OwnerServer(str(tmp_path / "ei.sock"), _Handler)
  try:
    owner.start_nodes(graph(port, translator_first), [], "run-1", "a" * 64)
    compile_request(owner)
    assert state["entered"].wait(1)
    request_processed = observe_input(owner, INFER, "request")
    translator_processed = observe_input(owner, TRANSLATOR, "request")
    rejected_before = owner.custom_nodes[INFER].statistics["rejected"]
    input_node(owner, COMPILER, "compile", {"request_id": "r2"})
    assert request_processed.wait(2)
    assert translator_processed.wait(2)
    assert owner.custom_nodes[INFER].statistics["rejected"] > rejected_before
    assert len(state["requests"]) == 1
    state["release"].set()
    assert await_completion(owner, rejected=translator_first)["status"] == "completed"
    # r2 was admitted independently to both queues. Inference rejects it locally;
    # the translator is already armed for r2 and cannot propose stale r1.
    assert owner.node_outputs[TRANSLATOR] == []
    owner.node_outputs[TRANSLATOR].clear()
    input_node(owner, COMPILER, "compile", {"request_id": "r3"})
    assert await_completion(owner, key="r3")["status"] == "completed"
    assert len(owner.node_outputs[TRANSLATOR]) == 1
    assert len(state["requests"]) == 2
    assert (
      json.loads(state["requests"][-1]["messages"][-1]["content"])["context_id"] == "r3"
    )
  finally:
    state["release"].set()
    owner.server_close()
