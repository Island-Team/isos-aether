"""SDK owner delivery avoids callback-lock inversion and proves startup rollback."""

from __future__ import annotations

import hashlib
import json
import socket
import threading
import time
from contextlib import contextmanager

import pytest
from ei.core.system import owner_service
from ei.lib.node import Node, Payload, Reject, Runtime, Setup, compile_node, node


class Number(Payload):
  value: int


def _graph(types):
  return {
    "version": "0.2.1",
    "robot": {},
    "cores": {"ei": {"layers": {"bridge": {"groups": {"sdk": {"nodes": types}}}}}},
  }


def test_background_delivery_does_not_hold_admission_lock_across_callbacks(
  tmp_path, monkeypatch
):
  entered, proceed, background, dispatching = (threading.Event() for _ in range(4))

  @node("ei.bridge.sdk.owner_sink@v0.2", stop_timeout=0.5)
  class Sink(Node):
    def setup(self, setup: Setup):
      self.output = setup.output("number", Number)
      setup.input("number", Number, self.receive)

    def receive(self, value):
      if value.value == 1:
        entered.set()
        assert proceed.wait(2)
      self.output.publish(value)

  @node("ei.bridge.sdk.owner_source@v0.2", stop_timeout=0.5)
  class Source(Node):
    def setup(self, setup: Setup):
      self.output = setup.output("number", Number)

    def on_start(self):
      def publish(cancel):
        if background.wait(2) and not cancel.is_set():
          self.output.publish(Number(value=2))

      self.spawn("publisher", publish)

  specs = [compile_node(Source), compile_node(Sink)]
  definitions = {spec.id: spec.definition() for spec in specs}
  monkeypatch.setattr(owner_service, "definitions", lambda: definitions)
  monkeypatch.setattr(
    owner_service,
    "load_registry",
    lambda _: {spec.id: spec.definition().catalog() for spec in specs},
  )
  graph = _graph(
    {
      "source": {"node_type": specs[0].id, "settings": {}, "inputs": {}},
      "sink": {
        "node_type": specs[1].id,
        "settings": {},
        "inputs": {"number": {"node": "ei/bridge/sdk/source", "output": "number"}},
      },
    }
  )
  server = owner_service._OwnerServer(
    str(tmp_path / "owner.sock"), owner_service._Handler
  )
  original_emit = server.emit_node

  def observe_dispatch(path, value):
    if path == "ei/bridge/sdk/source":
      dispatching.set()
    return original_emit(path, value)

  monkeypatch.setattr(server, "emit_node", observe_dispatch)
  caller = None
  errors = []
  try:
    server.start_nodes(graph, [], "run", "a" * 64)
    sink = server.custom_nodes["ei/bridge/sdk/sink"]

    def invoke():
      try:
        sink.input({"port": "number", "payload": {"value": 1}})
      except Exception as error:  # noqa: BLE001 -- deliver thread failures to the asserting test
        errors.append(error)

    caller = threading.Thread(target=invoke, daemon=True)
    caller.start()
    assert entered.wait(2)
    background.set()
    assert dispatching.wait(2)
    proceed.set()
    caller.join(2)
    assert not caller.is_alive(), "publisher and direct handler inverted their locks"
    assert not errors
    source = server.custom_nodes["ei/bridge/sdk/source"]
    assert isinstance(source, Runtime)
    source.stop()
    assert sink.ready()
    assert server.wait_output("ei/bridge/sdk/sink", "number", {"value": 2})
    assert [
      value["payload"]["value"] for value in server.node_outputs["ei/bridge/sdk/sink"]
    ] == [1, 2]
    server.fence_sdk_emissions(("run", "a" * 64))
    with pytest.raises(Reject):
      sink.input({"port": "number", "payload": {"value": 3}})
    assert len(server.node_outputs["ei/bridge/sdk/sink"]) == 2
  finally:
    background.set()
    proceed.set()
    if caller is not None:
      caller.join(2)
    server.server_close()


def _post(path, operation, body):
  encoded = json.dumps(body).encode()
  with socket.socket(socket.AF_UNIX) as connection:
    connection.settimeout(10)
    connection.connect(str(path))
    connection.sendall(
      f"POST /v1/{operation} HTTP/1.1\r\nHost: owner\r\nContent-Length: {len(encoded)}\r\n\r\n".encode()
      + encoded
    )
    response = bytearray()
    while block := connection.recv(4096):
      response.extend(block)
  header, raw = response.split(b"\r\n\r\n", 1)
  return int(header.split()[1]), json.loads(raw)


def test_rejected_downstream_delivery_keeps_history_bounded(tmp_path, monkeypatch):
  completed = threading.Event()

  @node("ei.bridge.sdk.owner_reject_source@v0.2")
  class Source(Node):
    def setup(self, setup):
      setup.input("number", Number, self.receive)
      self.output = setup.output("number", Number)

    def receive(self, value):
      self.output.publish(value)

  @node("ei.bridge.sdk.owner_reject_sink@v0.2")
  class Sink(Node):
    def setup(self, setup):
      setup.input("number", Number, self.receive)

    def receive(self, value):
      if value.value == 299:
        completed.set()
      raise Reject("not admitted")

  specs = [compile_node(Source), compile_node(Sink)]
  definitions = {spec.id: spec.definition() for spec in specs}
  monkeypatch.setattr(owner_service, "definitions", lambda: definitions)
  monkeypatch.setattr(
    owner_service,
    "load_registry",
    lambda _: {spec.id: spec.definition().catalog() for spec in specs},
  )
  graph = _graph(
    {
      "source": {"node_type": specs[0].id, "settings": {}, "inputs": {}},
      "sink": {
        "node_type": specs[1].id,
        "settings": {},
        "inputs": {"number": {"node": "ei/bridge/sdk/source", "output": "number"}},
      },
    }
  )
  server = owner_service._OwnerServer(
    str(tmp_path / "owner.sock"), owner_service._Handler
  )
  try:
    server.start_nodes(graph, [], "run", "a" * 64)
    source = server.custom_nodes["ei/bridge/sdk/source"]
    for sequence in range(300):
      source.input({"port": "number", "payload": {"value": sequence}})
    assert completed.wait(2)
    assert source.ready()
    history = server.node_outputs["ei/bridge/sdk/source"]
    assert len(history) == 256
    assert history[0]["payload"]["value"] == 44
    assert history[-1]["payload"]["value"] == 299
  finally:
    server.server_close()


@contextmanager
def _owner(tmp_path, monkeypatch):
  binary = tmp_path / "bin"
  binary.mkdir()
  program = binary / "ei"
  program.write_text("#!/bin/sh\nexec sleep 30\n")
  program.chmod(0o700)
  monkeypatch.setenv("ISOS_EI_BIN_DIR", str(binary))
  monkeypatch.setenv("ISOS_LOG_DIR", str(tmp_path / "logs"))
  path = tmp_path / "owner.sock"
  server = owner_service._OwnerServer(str(path), owner_service._Handler)
  thread = threading.Thread(target=server.serve_forever, daemon=True)
  thread.start()
  request = {
    "schema_version": 1,
    "core": "ei",
    "op": "run",
    "run_id": "sdk-rollback",
    "revision": "a" * 64,
    "graph": _graph({}),
    "endpoints": {},
    "packages": [],
    "launch": {
      "sha256": hashlib.sha256(program.read_bytes()).hexdigest(),
      "args": [],
      "env": {},
    },
  }
  try:
    yield server, path, request
  finally:
    server.shutdown()
    server.server_close()
    thread.join(2)


@pytest.mark.parametrize("failure", [RuntimeError, LookupError])
def test_arbitrary_startup_exception_rolls_back_and_reaps_health_worker(
  tmp_path, monkeypatch, failure
):
  stopped, children = [], []

  class Partial:
    def stop(self):
      stopped.append("partial")

  with _owner(tmp_path, monkeypatch) as (server, path, request):

    def fail_start(*args, config_root=None):
      children.append(server.worker)
      server.custom_nodes["partial"] = Partial()
      raise failure("startup failed")

    monkeypatch.setattr(server, "start_nodes", fail_start)
    status, reply = _post(path, "run", request)
    assert status == 422 and reply["error"] == "owner_node_start_failed"
    assert stopped == ["partial"]
    assert not server.custom_nodes and server.run_id is None
    assert children[0].poll() is not None


def test_failed_startup_stop_keeps_unproven_nodes_and_allows_stop_retry(
  tmp_path, monkeypatch
):
  stopped, children = [], []

  class Partial:
    def __init__(self, name, unproven=False):
      self.name, self.unproven = name, unproven

    def stop(self):
      stopped.append(self.name)
      if self.unproven:
        raise RuntimeError("Stop unconfirmed")

  bad = Partial("bad", True)
  with _owner(tmp_path, monkeypatch) as (server, path, request):

    def fail_start(*args, config_root=None):
      children.append(server.worker)
      server.custom_nodes.update(
        {"first": Partial("first"), "bad": bad, "last": Partial("last")}
      )
      raise RuntimeError("startup failed")

    monkeypatch.setattr(server, "start_nodes", fail_start)
    status, reply = _post(path, "run", request)
    assert status == 503 and reply["error"] == "owner_node_start_cleanup_unproven"
    assert stopped == ["last", "bad", "first"]
    assert server.custom_nodes == {"bad": bad}
    assert server.run_id == request["run_id"] and server.sdk_generation is None
    assert children[0].poll() is not None
    assert _post(path, "run", request)[0] == 409
    bad.unproven = False
    identity = {
      key: request[key] for key in ("schema_version", "core", "run_id", "revision")
    }
    status, reply = _post(path, "stop", {**identity, "op": "stop"})
    assert status == 200 and reply["terminal"]["worker_exited"]
    assert not server.custom_nodes and server.run_id is None


def test_runtime_failure_degrades_owner_health_without_blocking_peer(
  tmp_path, monkeypatch
):
  @node("ei.bridge.sdk.health_probe@v0.2")
  class HealthProbe(Node):
    def setup(self, setup):
      setup.input("number", Number, self.receive)

    def receive(self, message):
      if message.value < 0:
        raise RuntimeError("private input detail")

  spec = compile_node(HealthProbe)

  with _owner(tmp_path, monkeypatch) as (server, socket_path, request):
    from ei.lib.node.types import NodeContext

    paths = ("ei/bridge/sdk/failing", "ei/bridge/sdk/peer")

    def select(*args, config_root=None):
      assert server.node_logs is not None
      for path in paths:
        context = NodeContext(
          {},
          request["run_id"],
          request["revision"],
          server.node_logs.bind(path, request["run_id"]),
        )
        server.node_outputs[path] = []
        server.custom_nodes[path] = Runtime(
          HealthProbe, spec, context, lambda _: None
        ).start()

    monkeypatch.setattr(server, "start_nodes", select)
    assert _post(socket_path, "run", request)[0] == 200
    identity = {
      key: request[key] for key in ("schema_version", "core", "run_id", "revision")
    }

    def node_input(path, value):
      return _post(
        socket_path,
        "node-input",
        {
          **identity,
          "op": "node-input",
          "node": path,
          "data": {"port": "number", "payload": {"value": value}},
        },
      )

    assert node_input(paths[0], -1) == (503, {"error": "node_input_failed"})
    assert node_input(paths[1], 2)[0] == 200
    status, reply = _post(socket_path, "status", {**identity, "op": "status"})
    assert status == 200
    assert reply["state"] == "degraded"
    assert reply["node_health"] == {
      "total": 2,
      "unavailable": 1,
      "unavailable_paths": [paths[0]],
    }
    assert _post(socket_path, "stop", {**identity, "op": "stop"})[0] == 200

  log = (tmp_path / "logs" / "ei.jsonl").read_text()
  assert '"event_code":"node_callback_failed"' in log
  assert "/cores/ei/layers/bridge/groups/sdk/nodes/failing" in log
  assert "private input detail" not in log


def test_owner_reports_processed_and_idle_port_rates(tmp_path, monkeypatch):
  @node("ei.bridge.sdk.port_rates@v0.2")
  class RateProbe(Node):
    def setup(self, setup):
      setup.input("number", Number, self.receive)
      self.active = setup.output("active", Number)
      setup.output("idle", Number)

    def receive(self, number):
      self.active.publish(number)

  spec = compile_node(RateProbe)
  definition = spec.definition()
  monkeypatch.setattr(owner_service, "definitions", lambda: {spec.id: definition})
  monkeypatch.setattr(
    owner_service, "load_registry", lambda _: {spec.id: definition.catalog()}
  )
  monkeypatch.setenv("ISOS_LOG_DIR", str(tmp_path / "logs"))
  monkeypatch.setenv("ISOS_PORT_RATE_INITIAL_SECONDS", "1")
  monkeypatch.setenv("ISOS_PORT_RATE_MAX_SECONDS", "30")
  monkeypatch.setenv("ISOS_PORT_RATE_HALF_LIFE_SECONDS", "15")
  server = owner_service._OwnerServer(
    str(tmp_path / "owner.sock"), owner_service._Handler
  )
  server.node_logs = owner_service.NodeLogWriter()
  try:
    server.start_nodes(
      _graph({"probe": {"node_type": spec.id, "settings": {}, "inputs": {}}}),
      [],
      "run",
      "a" * 64,
    )
    server.deliver_node_input(
      "ei/bridge/sdk/probe", {"port": "number", "payload": {"value": 1}}
    )
    deadline = time.monotonic() + 3
    entries = []
    rate_log = tmp_path / "logs" / "port-rate-ei.jsonl"
    while len(entries) < 3 and time.monotonic() < deadline:
      if rate_log.exists():
        contents = rate_log.read_text()
        entries = [
          json.loads(line)
          for line in contents.splitlines(keepends=True)
          if line.endswith("\n")
        ]
      if len(entries) < 3:
        time.sleep(0.02)
    assert len(entries) >= 3
    expected = {
      ("input", "number"): 1,
      ("output", "active"): 1,
      ("output", "idle"): 0,
    }
    for entry in entries[:3]:
      assert entry["run_id"] == "run"
      assert entry["node_path"] == "/cores/ei/layers/bridge/groups/sdk/nodes/probe"
      sample = entry["fields"]
      count = expected.pop((sample["direction"], sample["port"]))
      assert sample["count"] == count
      assert sample["rate_hz"] == pytest.approx(count / sample["window_seconds"])
      assert sample["stability"] is None
    assert not expected
  finally:
    server.server_close()
