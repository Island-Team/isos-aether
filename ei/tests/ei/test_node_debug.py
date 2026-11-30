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
