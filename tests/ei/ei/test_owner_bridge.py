"""Real CPU data lanes retain owner route admission and lifecycle fencing."""

from __future__ import annotations

import array
import errno
import json
import os
import select
import socket
import stat
import subprocess
import sys
import threading
import time
from collections.abc import Iterator
from pathlib import Path
from typing import Any

import pytest
from ei.core.system.owner_bridge import _bind_listener
from ei.core.system.owner_service import _Handler, _OwnerServer
from isos_foundation.transport import Channel, Kind, ProtocolError, recv_frame
from isos_foundation.transport._contract import CONTRACT_DIGEST, SESSION_VERSION
from isos_foundation.transport.framing import HEADER, SHM

RUN = {"run_id": "bridge-test", "revision": "a" * 64}
NODE = "ei/bridge/input/custom"


def test_bridge_recovers_socket_after_owner_process_exits(tmp_path: Path) -> None:
  path = tmp_path / "owner.sock"
  bridge_path = Path(str(path) + ".bridge")
  result = subprocess.run(
    [
      sys.executable,
      "-c",
      (
        "import os, sys; "
        "from ei.core.system.owner_service import _Handler, _OwnerServer; "
        "server = _OwnerServer(sys.argv[1], _Handler); server.start_bridge(); os._exit(0)"
      ),
      str(path),
    ],
    capture_output=True,
    text=True,
    timeout=10,
    check=True,
  )
  assert result.stderr == ""
  assert bridge_path.is_socket()
  # IsOS reclaims the abandoned control endpoint before starting its owner.
  path.unlink()
  server = _OwnerServer(str(path), _Handler)
  server.run_id, server.revision = RUN["run_id"], RUN["revision"]
  server.start_bridge()
  try:
    with _connect(path) as channel:
      _hello(channel)
  finally:
    server.server_close()
  assert not bridge_path.exists()


@pytest.mark.parametrize("saturated", [False, True])
def test_bridge_start_preserves_live_listener(tmp_path: Path, saturated: bool) -> None:
  path = tmp_path / "owner.sock.bridge"
  with (
    socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as live,
    socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as queued,
    socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as candidate,
  ):
    live.bind(str(path))
    live.listen(0)
    if saturated:
      queued.connect(str(path))
    previous = path.lstat()
    with pytest.raises(OSError) as error:
      _bind_listener(candidate, path)
    assert error.value.errno == errno.EADDRINUSE
    assert path.lstat() == previous
    live.settimeout(1)
    accepted, _ = live.accept()
    accepted.close()


@pytest.mark.parametrize("kind", ["file", "directory", "symlink", "foreign_socket"])
def test_bridge_start_preserves_unsafe_path(
  tmp_path: Path, monkeypatch, kind: str
) -> None:
  path = tmp_path / "owner.sock.bridge"
  with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as candidate:
    if kind == "file":
      path.write_text("retain me")
    elif kind == "directory":
      path.mkdir()
    elif kind == "symlink":
      target = tmp_path / "abandoned.sock"
      with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as abandoned:
        abandoned.bind(str(target))
      path.symlink_to(target)
    else:
      with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as abandoned:
        abandoned.bind(str(path))
      uid = os.geteuid()
      monkeypatch.setattr(os, "geteuid", lambda: uid + 1)
    previous = path.lstat()
    with pytest.raises(OSError) as error:
      _bind_listener(candidate, path)
    assert error.value.errno == errno.EADDRINUSE
    assert path.lstat() == previous


def test_bridge_start_preserves_replacement_during_probe(
  tmp_path: Path, monkeypatch
) -> None:
  path = tmp_path / "owner.sock.bridge"
  with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as abandoned:
    abandoned.bind(str(path))
  original_lstat = Path.lstat
  inspected = False
  with (
    socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as replacement,
    socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as candidate,
  ):

    def replace_before_stat(self: Path):
      nonlocal inspected
      if self == path:
        if inspected:
          path.unlink()
          replacement.bind(str(path))
          replacement.listen(1)
          monkeypatch.setattr(Path, "lstat", original_lstat)
        inspected = True
      return original_lstat(self)

    monkeypatch.setattr(Path, "lstat", replace_before_stat)
    with pytest.raises(OSError) as error:
      _bind_listener(candidate, path)
    assert error.value.errno == errno.EADDRINUSE
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as probe:
      probe.connect(str(path))


class _Node:
  def __init__(self) -> None:
    self.values: list[dict[str, Any]] = []
    self.stopped = False

  def ready(self) -> bool:
    return not self.stopped

  def input(self, value: dict[str, Any]) -> None:
    self.values.append(value)

  def stop(self) -> None:
    self.stopped = True


@pytest.fixture
def owner(tmp_path: Path, monkeypatch) -> Iterator[tuple[_OwnerServer, _Node, Path]]:
  monkeypatch.setenv("ISOS_LOG_DIR", str(tmp_path / "logs"))
  path = tmp_path / "owner.sock"
  server = _OwnerServer(str(path), _Handler)
  server.run_id, server.revision = RUN["run_id"], RUN["revision"]
  server.start_bridge()
  node = _Node()
  server.custom_nodes[NODE] = node  # type: ignore[assignment]
  server.node_outputs[NODE] = []
  server.cross_inputs[(NODE, "state")] = {("eos/hardware/mock/arm", "state")}
  thread = threading.Thread(target=server.serve_forever, daemon=True)
  thread.start()
  try:
    yield server, node, path
  finally:
    server.shutdown()
    server.server_close()
    thread.join(timeout=2)


def _connect(path: Path) -> Channel:
  sock = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
  sock.settimeout(2)
  sock.connect(str(path) + ".bridge")
  return Channel(sock, expected_uid=os.getuid(), frame_timeout=2)


def _hello(channel: Channel, **overrides: Any) -> None:
  with channel.handshake(
    {
      "schema_version": SESSION_VERSION,
      "contract_digest": CONTRACT_DIGEST,
      "core": "eos",
      "receiver": "ei",
      **RUN,
      **overrides,
    }
  ) as response:
    assert response.kind == Kind.ACK
    assert response.metadata_object()["memory"] == ["inline", "cpu_shm"]


def _request(**overrides: Any) -> bytes:
  return json.dumps(
    {
      "schema_version": 1,
      "core": "ei",
      "op": "input",
      **RUN,
      "node": NODE,
      "port": "state",
      "source_node": "eos/hardware/mock/arm",
      "source_port": "state",
      "payload": {"joint": [1.0, 2.0]},
      **overrides,
    }
  ).encode()


def _http(
  path: Path, route: str, body: dict[str, Any] | None = None
) -> tuple[int, dict]:
  payload = json.dumps(body).encode() if body is not None else b""
  method = "POST" if body is not None else "GET"
  with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as sock:
    sock.settimeout(1)
    sock.connect(str(path))
    sock.sendall(
      f"{method} {route} HTTP/1.1\r\nHost: local\r\nContent-Length: {len(payload)}\r\n\r\n".encode()
      + payload
    )
    received = bytearray()
    while chunk := sock.recv(4096):
      received.extend(chunk)
  head, raw = received.split(b"\r\n\r\n", 1)
  return int(head.split()[1]), json.loads(raw)


@pytest.mark.parametrize("shared", [False, True])
def test_bridge_delivers_only_admitted_route(owner, shared: bool) -> None:
  _, node, path = owner
  assert stat.S_IMODE(Path(str(path) + ".bridge").stat().st_mode) == 0o600
  with _connect(path) as channel:
    _hello(channel)
    with channel.request(RUN, _request(), shm_threshold=1 if shared else None) as reply:
      assert reply.metadata_object() == {"status": 200}
      assert json.loads(bytes(reply.payload))["ok"] is True
    with channel.request(RUN, _request(source_port="wrong")) as reply:
      assert reply.metadata_object() == {"status": 422}
    with channel.request(RUN, _request(op="activate")) as reply:
      assert reply.metadata_object() == {"status": 400}
  assert node.values == [{"port": "state", "payload": {"joint": [1.0, 2.0]}}]


@pytest.mark.parametrize(
  "overrides",
  [
    {"schema_version": 1},
    {"schema_version": True},
    {"schema_version": 2.0},
    {"contract_digest": "0" * 64},
    {"unexpected": True},
  ],
)
def test_incompatible_contract_rejects_before_data(owner, overrides) -> None:
  _, node, path = owner
  with _connect(path) as channel, pytest.raises((EOFError, OSError, ProtocolError)):
    _hello(channel, **overrides)
  assert node.values == []


def test_bridge_stale_hello_is_closed(owner) -> None:
  _, node, path = owner
  with _connect(path) as channel, pytest.raises((EOFError, OSError, ProtocolError)):
    _hello(channel, revision="b" * 64)
  assert node.values == []


def test_stop_fences_existing_data_session(owner) -> None:
  _, node, path = owner
  with _connect(path) as channel:
    _hello(channel)
    status, _ = _http(
      path,
      "/v1/stop",
      {
        "schema_version": 1,
        "core": "ei",
        "op": "stop",
        **RUN,
      },
    )
    assert status == 200
    assert node.stopped
    with pytest.raises((EOFError, OSError, ProtocolError)):
      channel.request(RUN, _request(), shm_threshold=1)
  assert node.values == []


def test_incomplete_data_frame_does_not_block_control(owner) -> None:
  _, _, path = owner
  with _connect(path) as channel:
    channel.socket.sendall(b"AIB")
    status, health = _http(path, "/v1/health")
    assert status == 200
    assert health["run_id"] == RUN["run_id"]
    status, _ = _http(
      path,
      "/v1/stop",
      {
        "schema_version": 1,
        "core": "ei",
        "op": "stop",
        **RUN,
      },
    )
    assert status == 200


def test_launch_health_does_not_wait_for_lifecycle_lock(owner) -> None:
  server, _, path = owner
  with server.lifecycle_lock:
    server.processes.begin([("ei-runtime", "process"), (NODE, "node")])
    server.processes.mark("ei-runtime", "starting")
    status, identity = _http(path, "/v1/setup-identity")
    assert status == 200
    assert identity["core"] == "ei"
    assert identity["version"]
    status, health = _http(path, "/v1/health")
    assert status == 200
    assert health["state"] == "starting"
    assert health["current_process"] == "ei-runtime"
    assert [item["state"] for item in health["processes"]] == [
      "ready",
      "starting",
      "queued",
    ]
    server.processes.finish(False)


def test_unsealed_shared_payload_never_reaches_node(owner) -> None:
  _, node, path = owner
  with _connect(path) as channel:
    _hello(channel)
    payload = _request()
    descriptor = os.memfd_create("unsealed", os.MFD_CLOEXEC | os.MFD_ALLOW_SEALING)
    try:
      os.write(descriptor, payload)
      metadata = json.dumps(RUN).encode()
      header = HEADER.pack(b"AIB1", 1, Kind.DATA, SHM, len(metadata), len(payload), 1)
      channel.socket.sendmsg(
        [header],
        [
          (socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array("i", [descriptor])),
        ],
      )
      channel.socket.sendall(metadata)
      with pytest.raises((EOFError, OSError, ProtocolError)):
        recv_frame(channel.socket)
    finally:
      os.close(descriptor)
  assert node.values == []


def test_close_removes_data_socket_and_idle_clients(owner) -> None:
  server, _, path = owner
  channel = _connect(path)
  try:
    _hello(channel)
    bridge = server.start_bridge()
    server.server_close()
    assert not Path(str(path) + ".bridge").exists()
    assert not bridge.thread.is_alive()
    with pytest.raises((EOFError, OSError, ProtocolError)):
      recv_frame(channel.socket)
  finally:
    channel.close()


@pytest.mark.parametrize("size, shared", [(1, False), (70_000, True)])
def test_outgoing_channel_reuses_session_and_selects_shared_memory(
  owner, tmp_path: Path, size: int, shared: bool
) -> None:
  from isos_foundation.transport import send_frame

  server, _, _ = owner
  target = tmp_path / "eos.sock"
  listener = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
  listener.bind(str(target) + ".bridge")
  listener.listen(1)
  listener.settimeout(2)
  failures: list[Exception] = []

  def receive() -> None:
    try:
      client, _ = listener.accept()
      with client:
        client.settimeout(2)
        with recv_frame(client) as hello:
          assert hello.metadata_object() == {
            "schema_version": SESSION_VERSION,
            "contract_digest": CONTRACT_DIGEST,
            "core": "ei",
            "receiver": "eos",
            **RUN,
          }
        send_frame(
          client,
          Kind.ACK,
          0,
          {
            "schema_version": SESSION_VERSION,
            "contract_digest": CONTRACT_DIGEST,
            "core": "eos",
            **RUN,
            "memory": ["inline", "cpu_shm"],
          },
        )
        for sequence in (1, 2):
          with recv_frame(client) as frame:
            assert frame.sequence == sequence
            assert frame.shared_memory is shared
            assert json.loads(bytes(frame.payload))["payload"]["data"] == "x" * size
          send_frame(client, Kind.ACK, sequence, {"status": 200}, b'{"ok":true}')
    except (AssertionError, OSError, EOFError, ValueError) as exc:
      failures.append(exc)
    finally:
      listener.close()

  thread = threading.Thread(target=receive, daemon=True)
  thread.start()
  try:
    request = json.loads(_request(payload={"data": "x" * size}))
    for _ in range(2):
      assert server.post_input(str(target), request) == (200, {"ok": True})
    thread.join(timeout=3)
    assert not thread.is_alive()
    assert not failures
    assert len(server.bridge_channels) == 1
  finally:
    listener.close()
    thread.join(timeout=3)


def test_outgoing_uncertain_submission_never_falls_back(
  owner, tmp_path, monkeypatch
) -> None:
  from ei.core.system import owner_service
  from isos_foundation.transport import send_frame

  server, _, _ = owner
  target = tmp_path / "eos.sock"
  listener = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
  listener.bind(str(target) + ".bridge")
  listener.listen(1)
  listener.settimeout(2)
  received = threading.Event()

  def receive() -> None:
    client, _ = listener.accept()
    with client:
      client.settimeout(2)
      with recv_frame(client):
        pass
      send_frame(
        client,
        Kind.ACK,
        0,
        {
          "schema_version": SESSION_VERSION,
          "contract_digest": CONTRACT_DIGEST,
          "core": "eos",
          **RUN,
          "memory": ["inline", "cpu_shm"],
        },
      )
      with recv_frame(client):
        received.set()
      # Close after consuming DATA without acknowledging it.
    listener.close()

  calls = []
  monkeypatch.setattr(owner_service, "_post_owner", lambda *args: calls.append(args))
  thread = threading.Thread(target=receive, daemon=True)
  thread.start()
  try:
    with pytest.raises((EOFError, OSError, ProtocolError)):
      server.post_input(str(target), json.loads(_request()))
    assert received.is_set()
    assert not calls
    assert not server.bridge_channels
  finally:
    listener.close()
    thread.join(timeout=3)


def test_concurrent_first_publications_share_one_handshake(owner, tmp_path) -> None:
  from isos_foundation.transport import send_frame
  from isos_foundation.transport import session as bridge_session

  server, _, _ = owner
  target = str(tmp_path / "concurrent.sock")
  listener = socket.socket(socket.AF_UNIX)
  listener.bind(target + ".bridge")
  listener.listen(4)
  listener.settimeout(2)
  hello_received, release = threading.Event(), threading.Event()
  failures, results = [], []

  def peer() -> None:
    try:
      client, _ = listener.accept()
      with client:
        client.settimeout(2)
        with recv_frame(client):
          hello_received.set()
          assert release.wait(1)
        send_frame(client, Kind.ACK, 0, bridge_session.hello_ack("eos", **RUN))
        for sequence in range(1, 4):
          with recv_frame(client) as request:
            assert request.sequence == sequence
          send_frame(client, Kind.ACK, sequence, {"status": 200}, b'{"ok":true}')
      assert not select.select([listener], [], [], 0)[0]
    except Exception as exc:  # noqa: BLE001 -- surface test thread failures
      failures.append(exc)

  def publish() -> None:
    try:
      results.append(server.post_input(target, json.loads(_request())))
    except Exception as exc:  # noqa: BLE001 -- surface test thread failures
      failures.append(exc)

  peer_thread = threading.Thread(target=peer)
  publishers = [threading.Thread(target=publish) for _ in range(3)]
  peer_thread.start()
  publishers[0].start()
  try:
    assert hello_received.wait(1)
    for thread in publishers[1:]:
      thread.start()
    time.sleep(0.05)
    release.set()
    for thread in publishers:
      thread.join(3)
      assert not thread.is_alive()
    peer_thread.join(3)
    assert not peer_thread.is_alive()
    assert not failures
    assert results == [(200, {"ok": True})] * 3
    assert len(server.bridge_channels) == 1
  finally:
    release.set()
    listener.close()
    peer_thread.join(3)


def test_failed_old_channel_cannot_evict_replacement(owner, monkeypatch) -> None:
  server, _, _ = owner
  old_socket, old_peer = socket.socketpair()
  new_socket, new_peer = socket.socketpair()
  old, replacement = Channel(old_socket), Channel(new_socket)
  key = "unused.sock", RUN["run_id"], RUN["revision"]
  server.bridge_channels[key] = old
  entered, release = threading.Event(), threading.Event()
  failures = []

  def fail_request(*args, **kwargs):
    entered.set()
    assert release.wait(1)
    raise ProtocolError("lost old reply")

  monkeypatch.setattr(old, "request", fail_request)

  def publish() -> None:
    try:
      server.post_input(key[0], json.loads(_request()))
    except ProtocolError as exc:
      failures.append(exc)

  worker = threading.Thread(target=publish)
  worker.start()
  try:
    assert entered.wait(1)
    with server.bridge_channels_lock:
      server.bridge_channels[key] = replacement
    release.set()
    worker.join(2)
    assert not worker.is_alive() and len(failures) == 1
    assert server.bridge_channels[key] is replacement
    assert replacement.socket.fileno() >= 0
    assert old.socket.fileno() == -1
  finally:
    release.set()
    worker.join(2)
    old_peer.close()
    new_peer.close()


def test_concurrent_unsent_requests_fail_when_eos_bridge_is_missing(
  owner, monkeypatch
) -> None:
  from ei.core.system import owner_service

  server, _, _ = owner
  entered, release = threading.Event(), threading.Event()
  failures = []
  connect = socket.socket.connect

  def absent_bridge(client, path):
    if path == "missing.sock.bridge":
      entered.set()
      assert release.wait(1)
      raise FileNotFoundError(path)
    return connect(client, path)

  def http(path, route, request):
    pytest.fail("missing bridge must never submit HTTP input")

  monkeypatch.setattr(socket.socket, "connect", absent_bridge)
  monkeypatch.setattr(owner_service, "_post_owner", http)

  def publish():
    try:
      server.post_input("missing.sock", json.loads(_request()))
    except Exception as exc:  # noqa: BLE001 -- surface test thread failures
      failures.append(exc)

  workers = [threading.Thread(target=publish) for _ in range(3)]
  workers[0].start()
  try:
    assert entered.wait(1)
    for worker in workers[1:]:
      worker.start()
    time.sleep(0.05)
  finally:
    release.set()
    for worker in workers:
      worker.join(2)
  assert all(not worker.is_alive() for worker in workers)
  assert len(failures) == 3
  assert all(isinstance(error, ProtocolError) for error in failures)
  assert not server.bridge_channels and not server.bridge_opening


@pytest.mark.parametrize("stage", ["hello", "data"])
def test_stop_interrupts_outgoing_bridge_io(owner, tmp_path, stage) -> None:
  from isos_foundation.transport import send_frame
  from isos_foundation.transport import session as bridge_session

  server, _, path = owner
  target = str(tmp_path / "blocked.sock")
  listener = socket.socket(socket.AF_UNIX)
  listener.bind(target + ".bridge")
  listener.listen(1)
  listener.settimeout(2)
  blocked, release = threading.Event(), threading.Event()
  failures = []

  def peer() -> None:
    client, _ = listener.accept()
    with client:
      client.settimeout(2)
      with recv_frame(client):
        pass
      if stage == "data":
        send_frame(client, Kind.ACK, 0, bridge_session.hello_ack("eos", **RUN))
        with recv_frame(client):
          pass
      blocked.set()
      assert release.wait(2)

  def publish() -> None:
    try:
      server.post_input(target, json.loads(_request()))
    except (EOFError, OSError, ProtocolError) as exc:
      failures.append(exc)

  peer_thread, publisher = (
    threading.Thread(target=peer),
    threading.Thread(target=publish),
  )
  peer_thread.start()
  publisher.start()
  try:
    assert blocked.wait(1)
    started = time.monotonic()
    assert (
      _http(path, "/v1/stop", {"schema_version": 1, "core": "ei", "op": "stop", **RUN})[
        0
      ]
      == 200
    )
    publisher.join(0.5)
    assert time.monotonic() - started < 0.75
    assert not publisher.is_alive() and len(failures) == 1
    assert not server.bridge_channels and not server.bridge_opening
  finally:
    release.set()
    publisher.join(3)
    peer_thread.join(3)
    listener.close()


def test_bridge_graceful_finish_receives_matching_ack(owner) -> None:
  _, node, path = owner
  with _connect(path) as channel:
    _hello(channel)
    with channel.request(RUN, _request()) as reply:
      assert reply.metadata_object() == {"status": 200}
    channel.finish()
    assert channel.socket.fileno() == -1
  assert len(node.values) == 1


@pytest.mark.parametrize(
  "sequence,metadata,payload,shared",
  [
    (2, {}, b"", False),
    (1, {"extra": True}, b"", False),
    (1, {}, b"x", False),
    (1, {}, b"x", True),
  ],
)
def test_bridge_rejects_invalid_close(
  owner, sequence, metadata, payload, shared
) -> None:
  from isos_foundation.transport import send_frame

  _, node, path = owner
  with _connect(path) as channel:
    _hello(channel)
    send_frame(
      channel.socket, Kind.CLOSE, sequence, metadata, payload, shared_memory=shared
    )
    with pytest.raises((EOFError, OSError, ProtocolError)):
      recv_frame(channel.socket)
  assert not node.values


def test_stop_reclaims_all_idle_sessions_for_next_run(owner) -> None:
  server, _, path = owner
  channels = [_connect(path) for _ in range(4)]
  try:
    for channel in channels:
      _hello(channel)
    assert server.bridge is not None
    with server.bridge.guard:
      assert len(server.bridge.clients) == 4
    status, _ = _http(
      path,
      "/v1/stop",
      {
        "schema_version": 1,
        "core": "ei",
        "op": "stop",
        **RUN,
      },
    )
    assert status == 200
    deadline = time.monotonic() + 2
    while True:
      with server.bridge.guard:
        if not server.bridge.clients:
          break
      assert time.monotonic() < deadline, "retired idle sessions retained capacity"
      time.sleep(0.01)
    next_run = {**RUN, "run_id": "bridge-next"}
    node = _Node()
    with server.lifecycle_lock:
      server.run_id = next_run["run_id"]
      server.revision = next_run["revision"]
      server.custom_nodes[NODE] = node  # type: ignore[assignment]
      server.node_outputs[NODE] = []
      server.cross_inputs[(NODE, "state")] = {("eos/hardware/mock/arm", "state")}
    with _connect(path) as channel:
      _hello(channel, **next_run)
      with channel.request(next_run, _request(**next_run)) as reply:
        assert reply.metadata_object() == {"status": 200}
    assert len(node.values) == 1
  finally:
    for channel in channels:
      channel.close()


@pytest.mark.parametrize("version", [True, 1.0])
def test_bridge_rejects_non_integer_input_schema_version(owner, version) -> None:
  _, node, path = owner
  with _connect(path) as channel:
    _hello(channel)
    with (
      pytest.raises((EOFError, OSError, ProtocolError)),
      channel.request(RUN, _request(schema_version=version)),
    ):
      pytest.fail("non-integer input schema version was accepted")
  assert node.values == []


def test_unconfirmed_stop_keeps_node_input_admission_closed(owner, monkeypatch):
  server, node, path = owner

  def fail_stop():
    raise ValueError("worker did not quiesce")

  monkeypatch.setattr(node, "stop", fail_stop)
  status, reply = _http(
    path,
    "/v1/stop",
    {
      "schema_version": 1,
      "core": "ei",
      "op": "stop",
      **RUN,
    },
  )
  assert status == 503 and reply["error"] == "ei_node_stop_unproven"
  assert node.ready() and server.run_id == RUN["run_id"]
  status, reply = _http(
    path,
    "/v1/node-input",
    {
      "schema_version": 1,
      "core": "ei",
      "op": "node-input",
      **RUN,
      "node": NODE,
      "data": {"port": "state", "payload": {"value": 1}},
    },
  )
  assert status == 409 and reply["error"] == "run_identity_mismatch"
  assert node.values == []


def test_unconfirmed_stop_keeps_activation_admission_closed(owner, monkeypatch):
  _, node, path = owner

  def fail_stop():
    raise ValueError("worker did not quiesce")

  monkeypatch.setattr(node, "stop", fail_stop)
  assert (
    _http(
      path,
      "/v1/stop",
      {
        "schema_version": 1,
        "core": "ei",
        "op": "stop",
        **RUN,
      },
    )[0]
    == 503
  )
  status, reply = _http(
    path,
    "/v1/activate",
    {
      "schema_version": 1,
      "core": "ei",
      "op": "activate",
      **RUN,
      "event_id": "after-stop",
      "source_node": "isos/ui/button/trigger",
      "kind": "activate",
    },
  )
  assert status == 409 and reply["error"] == "run_identity_mismatch"
  assert node.values == []


def test_core_session_handshake_rejects_retired_http_input_and_wrong_peer(
  owner,
) -> None:
  from isos_foundation.transport import session

  server, node, path = owner
  local = "id1_11111111111111111111111111111111"
  peer = "id1_22222222222222222222222222222222"
  stale = "id1_33333333333333333333333333333333"
  server.session_id = local
  server.eos_sessions = {"/tmp/selected-eos.sock": peer}
  hello = session.hello("eos", "ei", RUN["run_id"], RUN["revision"])
  for invalid in (hello, session.with_peer_pair(dict(hello), (stale, local))):
    with (
      _connect(path) as channel,
      pytest.raises((EOFError, OSError, ProtocolError)),
      channel.handshake(invalid),
    ):
      pytest.fail("stale peer reached an active bridge")
  request = json.loads(_request())
  assert _http(path, "/v1/input", request) == (404, {"error": "not_found"})
  request["core_session_id"] = local
  assert _http(path, "/v1/input", request) == (404, {"error": "not_found"})
  with (
    _connect(path) as channel,
    channel.handshake(session.with_peer_pair(hello, (peer, local))) as ack,
  ):
    assert session.read_peer_pair("hello_ack", ack.metadata_object()) == (local, peer)
    with channel.request(RUN, _request()) as reply:
      assert reply.metadata_object() == {"status": 200}
  assert len(node.values) == 1
