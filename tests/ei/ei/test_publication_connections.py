"""Shared admission fixtures and real owner fan-out/merged-queue boundaries."""

from __future__ import annotations

import copy
import json
import threading
from pathlib import Path

import pytest
from ei.core.system import owner_service
from ei.core.system.setup import SetupDiagnostic, _validate_local_routes
from ei.lib.node import Node, Payload, Runtime, compile_node, node, shared_payload


def test_shared_publication_admission_fixture():
  fixture = json.loads(
    (
      Path(__file__).parents[3]
      / "contract/foundation/fixtures/publication-router-v1.fixture.json"
    ).read_text()
  )
  catalog = fixture["catalog"]
  registry = {item["id"]: item for item in catalog["types"]}
  _validate_local_routes(fixture["graph"], registry, [])
  for case in fixture["rejections"]:
    changed = copy.deepcopy(registry)
    graph = copy.deepcopy(fixture["graph"])
    nodes = graph["cores"]["ei"]["layers"]["mission"]["groups"]["example"]["nodes"]
    if "remove_capability_from" in case:
      changed[case["remove_capability_from"]]["capabilities"] = []
    elif "change_input_contract_version" in case:
      changed["ei.mission.example.c@v0.2"]["inputs"][0]["contract"]["version"] = case[
        "change_input_contract_version"
      ]
    elif "source_priority" in case:
      nodes["c"]["inputs"]["data"][0]["priority"] = case["source_priority"]
    elif "desired_rate_hz" in case:
      nodes["c"]["inputs"]["data"] = {
        "sources": nodes["c"]["inputs"]["data"],
        "desired_rate_hz": case["desired_rate_hz"],
      }
    else:
      raise AssertionError(f"unknown conformance case: {case}")
    with pytest.raises(SetupDiagnostic) as error:
      _validate_local_routes(graph, changed, [])
    if case["code"] == "edge_qos_unavailable":
      assert error.value.code == case["code"]


class Value(Payload):
  value: int


def _owner(tmp_path, monkeypatch, classes, instances, cross_edges=None):
  specs = [compile_node(cls) for cls in classes]
  definitions = {spec.id: spec.definition() for spec in specs}
  registry = {key: value.catalog() for key, value in definitions.items()}
  monkeypatch.setattr(owner_service, "definitions", lambda: definitions)
  monkeypatch.setattr(owner_service, "load_registry", lambda _: registry)
  graph = {
    "version": "0.2.1",
    "cores": {
      "ei": {"layers": {"bridge": {"groups": {"publication": {"nodes": instances}}}}}
    },
  }
  _validate_local_routes(graph, registry, [])
  server = owner_service._OwnerServer(
    str(tmp_path / "owner.sock"), owner_service._Handler
  )
  try:
    server.start_nodes(graph, [], "publication", "a" * 64, cross_edges=cross_edges)
  except BaseException:
    server.server_close()
    raise
  return server


def test_owner_broadcasts_isolated_values_into_merged_payload_only_queues(
  tmp_path, monkeypatch
):
  completed = [threading.Event(), threading.Event()]
  received = [[], []]

  @node("ei.bridge.publication.source@v0.2")
  class Source(Node):
    def setup(self, setup):
      self.output = setup.output("value", Value)

  @node("ei.bridge.publication.first@v0.2")
  class First(Node):
    def setup(self, setup):
      setup.input("value", Value, self.receive)

    def receive(self, payload):
      received[0].append(payload.value)
      payload.value = -1
      if len(received[0]) == 4:
        completed[0].set()

  @node("ei.bridge.publication.second@v0.2")
  class Second(Node):
    def setup(self, setup):
      setup.input("value", Value, self.receive)

    def receive(self, payload):
      received[1].append(payload.value)
      if len(received[1]) == 4:
        completed[1].set()

  sources = [
    {"node": f"ei/bridge/publication/{name}", "output": "value"} for name in ("a", "b")
  ]
  server = _owner(
    tmp_path,
    monkeypatch,
    [Source, First, Second],
    {
      "a": {"node_type": compile_node(Source).id},
      "b": {"node_type": compile_node(Source).id},
      "c": {"node_type": compile_node(First).id, "inputs": {"value": sources}},
      "d": {"node_type": compile_node(Second).id, "inputs": {"value": sources}},
    },
  )
  try:
    router = server.publication_connections
    assert router is not None
    assert router.incoming["ei/bridge/publication/c", "value"] == 2
    assert len(router.outgoing["ei/bridge/publication/a", "value"]) == 2
    for name, number in (("a", 1), ("b", 2), ("a", 3), ("b", 4)):
      runtime = server.custom_nodes[f"ei/bridge/publication/{name}"]
      assert isinstance(runtime, Runtime)
      runtime.node.output.publish(Value(value=number))
    assert all(done.wait(2) for done in completed)
    assert received == [[1, 2, 3, 4], [1, 2, 3, 4]]
    assert all(runtime.ready() for runtime in server.custom_nodes.values())
    server.fence_sdk_emissions()
    assert server.stop_nodes() == []
  finally:
    server.server_close()


def test_single_link_and_generation_fence_cancel_waiting_publication(
  tmp_path, monkeypatch
):
  entered, release = threading.Event(), threading.Event()
  outcomes = []

  @node("ei.bridge.publication.block_source@v0.2")
  class Source(Node):
    def setup(self, setup):
      self.output = setup.output("value", Value)

  @node("ei.bridge.publication.block_sink@v0.2")
  class Sink(Node):
    def setup(self, setup):
      setup.input("value", Value, self.receive)

    def receive(self, payload):
      entered.set()
      release.wait(2)

  server = _owner(
    tmp_path,
    monkeypatch,
    [Source, Sink],
    {
      "source": {"node_type": compile_node(Source).id},
      "sink": {
        "node_type": compile_node(Sink).id,
        "settings": {"execution": {"queue_capacity": 1}},
        "inputs": {
          "value": {"node": "ei/bridge/publication/source", "output": "value"}
        },
      },
    },
  )
  source = server.custom_nodes["ei/bridge/publication/source"]
  assert isinstance(source, Runtime)
  publisher = None
  try:
    source.node.output.publish(Value(value=1))
    assert entered.wait(2)
    source.node.output.publish(Value(value=2))

    def publish():
      try:
        source.node.output.publish(Value(value=3))
      except ValueError as exc:
        outcomes.append(exc)

    publisher = threading.Thread(target=publish)
    publisher.start()
    server.fence_sdk_emissions()
    publisher.join(1)
    assert not publisher.is_alive() and len(outcomes) == 1
  finally:
    release.set()
    if publisher is not None:
      publisher.join(2)
    server.server_close()


@pytest.mark.parametrize("slow_first", [False, True])
def test_partial_broadcast_reports_timeout_without_replaying_admitted_consumers(
  tmp_path, monkeypatch, slow_first
):
  from ei.lib.node import Reject

  blocked, release, drained = (threading.Event() for _ in range(3))
  received = []
  fast_received = threading.Event()

  @node(f"ei.bridge.publication.partial_source{int(slow_first)}@v0.2")
  class Source(Node):
    def setup(self, setup):
      self.output = setup.output("value", Value)

  @node(f"ei.bridge.publication.partial_fast{int(slow_first)}@v0.2")
  class Fast(Node):
    def setup(self, setup):
      setup.input("value", Value, self.receive)

    def receive(self, payload):
      received.append(payload.value)
      if payload.value == 3:
        fast_received.set()

  @node(f"ei.bridge.publication.partial_slow{int(slow_first)}@v0.2")
  class Slow(Node):
    def setup(self, setup):
      setup.input("value", Value, self.receive)

    def receive(self, payload):
      if payload.value == 1:
        blocked.set()
        assert release.wait(3)
      if payload.value == 2:
        drained.set()

  link = {"value": {"node": "ei/bridge/publication/source", "output": "value"}}
  peers = {
    "fast": {"node_type": compile_node(Fast).id, "inputs": link},
    "slow": {
      "node_type": compile_node(Slow).id,
      "settings": {"execution": {"queue_capacity": 1}},
      "inputs": link,
    },
  }
  if slow_first:
    peers = dict(reversed(peers.items()))
  server = _owner(
    tmp_path,
    monkeypatch,
    [Source, Fast, Slow],
    {
      "source": {
        "node_type": compile_node(Source).id,
        "settings": {"execution": {"publish_timeout_s": 0.1}},
      },
      **peers,
    },
  )
  source = server.custom_nodes["ei/bridge/publication/source"]
  assert isinstance(source, Runtime)
  try:
    source.node.output.publish(Value(value=1))
    assert blocked.wait(2)
    source.node.output.publish(Value(value=2))
    with pytest.raises(Reject, match="deadline"):
      source.node.output.publish(Value(value=3))
    assert fast_received.wait(2)
    release.set()
    assert drained.wait(2)
    assert source.ready()
    assert received == [1, 2, 3]
    router = server.publication_connections
    assert router is not None
    fast = router.nodes["ei/bridge/publication/fast"]
    slow = router.nodes["ei/bridge/publication/slow"]
    assert fast.statistics["accepted"] == 3
    assert slow.statistics["accepted"] == 2
  finally:
    release.set()
    server.server_close()


def test_concurrent_publications_keep_the_same_order_at_every_consumer(
  tmp_path, monkeypatch
):
  @node("ei.bridge.publication.concurrent_source@v0.2")
  class Source(Node):
    def setup(self, setup):
      self.output = setup.output("value", Value)

  @node("ei.bridge.publication.concurrent_sink@v0.2")
  class Sink(Node):
    def setup(self, setup):
      setup.input("value", Value, self.receive)

    def on_start(self):
      self.values, self.done = [], threading.Event()

    def receive(self, payload):
      self.values.append(payload.value)
      if len(self.values) == 100:
        self.done.set()

  link = {"value": {"node": "ei/bridge/publication/source", "output": "value"}}
  server = _owner(
    tmp_path,
    monkeypatch,
    [Source, Sink],
    {
      "source": {"node_type": compile_node(Source).id},
      "left": {"node_type": compile_node(Sink).id, "inputs": link},
      "right": {"node_type": compile_node(Sink).id, "inputs": link},
    },
  )
  source = server.custom_nodes["ei/bridge/publication/source"]
  assert isinstance(source, Runtime)
  errors = []

  def publish(offset):
    try:
      for number in range(offset, offset + 50):
        source.node.output.publish(Value(value=number))
    except Exception as exc:  # noqa: BLE001 -- surface publisher thread failures
      errors.append(exc)

  callers = [threading.Thread(target=publish, args=(offset,)) for offset in (0, 50)]
  try:
    for caller in callers:
      caller.start()
    for caller in callers:
      caller.join(3)
      assert not caller.is_alive()
    assert not errors
    sinks = [
      server.custom_nodes[f"ei/bridge/publication/{name}"] for name in ("left", "right")
    ]
    assert all(isinstance(sink, Runtime) and sink.node.done.wait(2) for sink in sinks)
    values = [sink.node.values for sink in sinks]
    assert values[0] == values[1]
    assert sorted(values[0]) == list(range(100))
  finally:
    server.fence_sdk_emissions()
    for caller in callers:
      caller.join(2)
    server.server_close()


def test_connections_reject_incompatible_or_private_endpoints():
  from ei.lib.node import NodeContext
  from ei.lib.node.connections import Connection, Connections

  @node("ei.bridge.publication.checked_source@v0.2")
  class Source(Node):
    def setup(self, setup):
      setup.output("value", Value)

  @node("ei.bridge.publication.checked_sink@v0.2")
  class Sink(Node):
    def setup(self, setup):
      setup.input("value", Value, self.receive, cardinality="one")
      setup.input("state", Value, self.receive, data_class="state")
      setup.owner_input("private", Value, self.receive)
      setup.input("remote", Value, self.receive, transport="unix_socket")
      setup.input(
        "protocol",
        Value,
        self.receive,
        contract={"owner": "ei", "id": "different", "version": "1"},
      )

    def receive(self, value):
      pass

  def runtime(cls):
    return Runtime(
      cls, compile_node(cls), NodeContext({}, "checked", "a" * 64), lambda _: None
    )

  nodes = {"a": runtime(Source), "b": runtime(Source), "sink": runtime(Sink)}
  valid = Connection("a", "value", "sink", "value")
  Connections(nodes, [valid])
  for invalid, match in (
    (Connection("a", "missing", "sink", "value"), "declared"),
    (Connection("a", "value", "sink", "private"), "owner-only"),
    (Connection("a", "value", "sink", "state"), "incompatible"),
    (Connection("a", "value", "sink", "remote"), "incompatible"),
    (Connection("a", "value", "sink", "protocol"), "incompatible"),
  ):
    with pytest.raises(ValueError, match=match):
      Connections(nodes, [invalid])
  with pytest.raises(ValueError, match="duplicate"):
    Connections(nodes, [valid, valid])
  with pytest.raises(ValueError, match="only one"):
    Connections(nodes, [valid, Connection("b", "value", "sink", "value")])


def test_builtin_sdk_owner_output_delivers_actual_unix_input_and_run_fence(
  tmp_path, monkeypatch
):
  import socketserver

  from ei.lib.node import Reject
  from isos_foundation.transport import Kind, recv_frame, send_frame, session

  calls = []
  run_id, revision = "publication", "a" * 64

  class EOS(socketserver.BaseRequestHandler):
    def handle(self):
      self.request.settimeout(2)
      with recv_frame(self.request) as hello:
        assert hello.kind == Kind.HELLO
        assert hello.metadata_object() == session.hello("ei", "eos", run_id, revision)
      send_frame(self.request, Kind.ACK, 0, session.hello_ack("eos", run_id, revision))
      with recv_frame(self.request) as delivery:
        assert delivery.kind == Kind.DATA
        calls.append(json.loads(bytes(delivery.payload)))
        sequence = delivery.sequence
      reply = {"ok": True, "run_id": run_id, "revision": revision}
      send_frame(
        self.request, Kind.ACK, sequence, {"status": 200}, json.dumps(reply).encode()
      )

  @node("ei.bridge.publication.ownerout@v0.2")
  class Source(Node):
    def setup(self, setup):
      self.output = setup.output("value", Value, transport="unix_socket")
      setup.route(
        "value", "eos.interface.ingress.echo@v0.2", "value", owner_delivery=True
      )

  eos_path = str(tmp_path / "eos.sock")
  eos = socketserver.UnixStreamServer(eos_path + ".bridge", EOS)
  thread = threading.Thread(target=eos.serve_forever, daemon=True)
  thread.start()
  source = "ei/bridge/publication/a"
  server = _owner(
    tmp_path,
    monkeypatch,
    [Source],
    {"a": {"node_type": compile_node(Source).id}},
    [
      {
        "source": source,
        "output": "value",
        "target": "eos/primary/interface/ingress/echo",
        "input": "value",
      }
    ],
  )
  server.run_id, server.revision = run_id, revision
  server.eos_owner_instance_id = "primary"
  server.eos_owner_path = eos_path
  try:
    runtime = server.custom_nodes[source]
    assert isinstance(runtime, Runtime)
    assert server.cross_outputs[source] == [
      ("eos/primary/interface/ingress/echo", "value", "value")
    ]
    runtime.node.output.publish(Value(value=7))
    assert calls == [
      {
        "schema_version": 1,
        "core": "eos",
        "op": "input",
        "run_id": "publication",
        "revision": "a" * 64,
        "node": "eos/interface/ingress/echo",
        "port": "value",
        "source_node": source,
        "source_port": "value",
        "payload": {"value": 7},
      }
    ]
    server.fence_sdk_emissions()
    with pytest.raises(Reject, match="closed"):
      runtime.node.output.publish(Value(value=8))
    assert len(calls) == 1
    assert server.stop_nodes() == []
  finally:
    server.server_close()
    eos.shutdown()
    eos.server_close()
    thread.join()


def test_owner_routes_plain_text_without_wrapping_the_payload(tmp_path, monkeypatch):
  received = []
  ready = threading.Event()
  string = shared_payload("string@v0.1")

  @node("ei.bridge.publication.speaker@v0.2")
  class Speaker(Node):
    def setup(self, setup):
      self.output = setup.output("text", string)

  @node("ei.bridge.publication.listener@v0.2")
  class Listener(Node):
    def setup(self, setup):
      setup.input("text", string, self.receive)

    def receive(self, payload):
      received.append(payload)
      ready.set()

  path = "ei/bridge/publication/source"
  server = _owner(
    tmp_path,
    monkeypatch,
    [Speaker, Listener],
    {
      "source": {"node_type": compile_node(Speaker).id},
      "sink": {
        "node_type": compile_node(Listener).id,
        "inputs": {"text": {"node": path, "output": "text"}},
      },
    },
  )
  try:
    server.custom_nodes[path].node.output.publish("  你好！\n")
    assert ready.wait(2)
    assert received == ["  你好！\n"]
  finally:
    server.fence_sdk_emissions()
    assert server.stop_nodes() == []
    server.server_close()
