"""Debug operations use live SDK delivery and never execute on passive reads."""

from types import SimpleNamespace

from ei.core.system.node_debug import NodeDebug
from ei.lib.node import Node, Payload, Runtime, Setup, compile_node, node
from ei.lib.node.types import NodeContext


class Number(Payload):
  value: int


@node("ei.bridge.test.debug@v0.2")
class Echo(Node):
  def setup(self, setup: Setup):
    self.output = setup.output("number", Number)
    setup.input("number", Number, self.receive)

  def receive(self, value):
    self.output.publish(value)


def test_typed_pub_passive_echo_overflow_and_stop():
  compiled = compile_node(Echo)
  debug = NodeDebug()
  path = "ei/bridge/test/debug"
  instance = {"debug_inputs": ["number"]}
  debug.register(path, instance, compiled.definition().catalog())
  runtime = Runtime(
    Echo,
    compiled,
    NodeContext(instance, "run", "a" * 64),
    lambda output: debug.publish(path, output),
  )
  server = SimpleNamespace(
    run_id="run",
    revision="a" * 64,
    data_closed_run=None,
    worker=SimpleNamespace(poll=lambda: None),
    custom_nodes={path: runtime},
  )
  request = {
    "schema_version": 1,
    "core": "ei",
    "op": "debug-pub",
    "run_id": "run",
    "revision": "a" * 64,
    "node": path,
    "port": "number",
    "payload": {"value": 1},
    "after_sequence": 0,
  }
  runtime.start()
  try:
    assert debug.request(server, request)[0] == 200
    read = {**request, "op": "debug-read", "payload": None}
    code, reply = debug.request(server, read)
    assert code == 200
    assert reply["sample"]["output"]["payload"] == {"value": 1}
    sequence = reply["sample"]["sequence"]
    assert (
      debug.request(server, {**read, "after_sequence": sequence})[1]["sample"] is None
    )
    for i in range(2, 7):
      assert debug.request(server, {**request, "payload": {"value": i}})[0] == 200
    reply = debug.request(server, {**read, "after_sequence": sequence})[1]
    assert reply["dropped"] == 4
    assert reply["sample"]["output"]["payload"] == {"value": 6}
    assert debug.request(server, {**request, "payload": {"value": "bad"}})[0] == 422
    assert debug.request(server, {**request, "port": "absent"})[0] == 422
    assert debug.request(server, {**read, "revision": "b" * 64})[0] == 409
    server.worker = SimpleNamespace(poll=lambda: 1)
    assert debug.request(server, read)[0] == 409
    assert debug.request(server, request)[0] == 409
    server.worker = SimpleNamespace(poll=lambda: None)
    server.data_closed_run = (server.run_id, server.revision)
    assert debug.request(server, read)[0] == 409
    assert debug.request(server, request)[0] == 409
  finally:
    runtime.stop()


def test_media_and_large_values_are_summarized_without_retaining_bytes():
  debug = NodeDebug()
  spec = {"outputs": [{"name": "frame", "data_type": "image_frame@v0.2"}]}
  debug.register("ei/bridge/test/camera", {}, spec)
  debug.publish(
    "ei/bridge/test/camera", {"port": "frame", "payload": {"data": "x" * 100000}}
  )
  sample = debug._latest["ei/bridge/test/camera", "frame"]
  assert sample["output"]["payload"]["summary"] is True
  assert "data" not in sample["output"]["payload"]


def test_correlated_operations_owner_admission_and_stop():
  import json
  import threading
  import time
  from pathlib import Path

  from ei.lib.node import Cancelled, EndpointContext

  waiting = threading.Event()
  release = threading.Event()
  feedback_ready = threading.Event()

  @node("ei.bridge.test.endpoint@v0.2")
  class Fixture(Node):
    def setup(self, setup: Setup):
      setup.input("arg", Number, self.receive)
      setup.output("answer", Number)
      setup.endpoint("ask", "service", "arg", "answer", self.answer)
      setup.endpoint("wait", "action", "arg", "answer", self.wait, feedback="answer")

    def receive(self, value):
      pass

    def answer(self, value, ctx):
      if value.value == 1:
        waiting.set()
        assert release.wait(2)
      return value

    def wait(self, value, ctx: EndpointContext):
      ctx.feedback(value)
      feedback_ready.set()
      assert ctx.cancel.wait(2)
      raise Cancelled

  compiled = compile_node(Fixture)
  path = "ei/bridge/test/endpoint"
  instance = {"debug_endpoints": ["ask", "wait"]}
  debug = NodeDebug()
  debug.register(path, instance, compiled.catalog())
  runtime = Runtime(
    Fixture, compiled, NodeContext(instance, "run", "a" * 64), lambda _: None
  ).start()
  server = SimpleNamespace(
    run_id="run",
    revision="a" * 64,
    data_closed_run=None,
    worker=SimpleNamespace(poll=lambda: None),
    custom_nodes={path: runtime},
  )
  base = {
    "schema_version": 1,
    "core": "ei",
    "run_id": "run",
    "revision": "a" * 64,
    "node": path,
  }

  def request(op, name, identity, value):
    return {
      **base,
      "op": "debug-endpoint",
      "operation": op,
      "port": name,
      "id": identity,
      "payload": value,
      "deadline_ms": None,
      "deadline_monotonic_ns": None,
    }

  try:
    fixture = Path(__file__).resolve().parents[3] / "tests/fixtures/node-endpoints.json"
    for case in json.loads(fixture.read_text())["service_cases"]:
      status, response = debug.request(
        server, request("call", "ask", case["id"], case["value"])
      )
      if case.get("reject"):
        assert status == 422
      else:
        assert (
          status == 200
          and {k: response[k] for k in ("id", "status", "result")} == case["expected"]
        )
    capabilities = debug.request(server, {**base, "op": "debug-capabilities"})[1][
      "operations"
    ]
    assert {"op": "action_cancel", "port": "wait"} in capabilities
    assert {"op": "pub", "port": "arg"} not in capabilities
    first = request("call", "ask", "first", {"value": 1})
    pending = debug.admit(server, first)
    assert callable(pending) and waiting.wait(1)
    second = debug.request(server, request("call", "ask", "second", {"value": 2}))[1]
    assert second["result"] == {"value": 2}
    assert debug.request(server, {**first, "payload": {"value": 2}})[0] == 422
    release.set()
    assert pending()[1]["result"] == {"value": 1}
    assert debug.request(server, first)[1]["result"] == {"value": 1}
    assert debug.request(server, request("call", "wait", "badrole", {}))[0] == 422
    assert (
      debug.request(server, request("call", "ask", "invalid", {"value": "1"}))[0] == 422
    )
    assert (
      debug.request(server, request("action_send", "wait", "goal", {"value": 2}))[1][
        "status"
      ]
      == "running"
    )
    assert feedback_ready.wait(1)
    assert debug.request(server, request("action_status", "wait", "goal", None))[1][
      "feedback"
    ] == {"value": 2}
    assert (
      debug.request(server, request("action_cancel", "wait", "goal", None))[1]["status"]
      == "cancel_requested"
    )
    deadline = time.monotonic() + 1
    while (
      debug.request(server, request("action_status", "wait", "goal", None))[1]["status"]
      != "cancelled"
    ):
      assert time.monotonic() < deadline
      time.sleep(0.001)
    runtime.stop()
    assert (
      debug.request(server, request("action_status", "wait", "goal", None))[0] == 422
    )
    assert debug.request(server, {**first, "run_id": "stale"})[0] == 409
  finally:
    release.set()
    runtime.stop()
