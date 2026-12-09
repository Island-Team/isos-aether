"""Private HTTP framing, total deadlines and concurrent lifecycle admission."""

from __future__ import annotations

import socket
import threading
import time
from collections.abc import Callable, Iterator
from contextlib import contextmanager
from pathlib import Path

import pytest
from ei.core.system import owner_service, owner_transport
from ei.core.system.owner_service import _Handler, _OwnerServer
from ei.core.system.owner_transport import _post_owner


@contextmanager
def peer(tmp_path: Path, reply: Callable[[socket.socket], None]) -> Iterator[str]:
  path = str(tmp_path / "peer.sock")
  listener = socket.socket(socket.AF_UNIX)
  listener.bind(path)
  listener.listen(1)
  listener.settimeout(2)
  failures = []

  def respond() -> None:
    try:
      client, _ = listener.accept()
      with client:
        client.settimeout(1)
        client.recv(4096)
        reply(client)
    except (BrokenPipeError, ConnectionResetError):
      pass
    except Exception as exc:  # noqa: BLE001 -- report test thread failures
      failures.append(exc)

  worker = threading.Thread(target=respond)
  worker.start()
  try:
    yield path
  finally:
    listener.close()
    worker.join(3)
    assert not worker.is_alive()
    assert not failures


def test_reply_completes_at_content_length_without_peer_eof(tmp_path: Path) -> None:
  release = threading.Event()

  def respond(client: socket.socket) -> None:
    client.sendall(b'HTTP/1.1 200 OK\r\nContent-Length: 11\r\n\r\n{"ok":true}')
    assert release.wait(1)

  with peer(tmp_path, respond) as path:
    try:
      assert _post_owner(path, "/v1/input", {}, timeout=0.2) == (200, {"ok": True})
    finally:
      release.set()


@pytest.mark.parametrize(
  "response",
  [
    b"HTTP/1.1 200 OK\r\n\r\n{}",
    b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\ncontent-length: 2\r\n\r\n{}",
    b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\nTransfer-Encoding: chunked\r\n\r\n{}",
    b"HTTP/1.1 200 OK\r\nContent-Length: -1\r\n\r\n{}",
    b"HTTP/1.1 200 OK\r\nContent-Length: +2\r\n\r\n{}",
    b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\n{}",
    b"HTTP/1.1 200 OK\r\nContent-Length: 1\r\n\r\n{}",
    b"NOTHTTP 200 OK\r\nContent-Length: 2\r\n\r\n{}",
    b"HTTP/1.1 999 OK\r\nContent-Length: 2\r\n\r\n{}",
  ],
)
def test_reply_rejects_ambiguous_or_truncated_framing(tmp_path, response) -> None:
  with (
    peer(tmp_path, lambda client: client.sendall(response)) as path,
    pytest.raises(ValueError),
  ):
    _post_owner(path, "/v1/input", {}, timeout=0.2)


def test_reply_has_independent_header_and_body_limits(tmp_path, monkeypatch) -> None:
  monkeypatch.setattr(owner_transport, "MAX_REPLY_BYTES", 2)
  with (
    peer(
      tmp_path,
      lambda client: client.sendall(b"HTTP/1.1 200 OK\r\nContent-Length: 3\r\n\r\n"),
    ) as path,
    pytest.raises(ValueError, match="oversized"),
  ):
    _post_owner(path, "/v1/input", {})
  Path(path).unlink()
  with (
    peer(tmp_path, lambda client: client.sendall(b"X" * 8192)) as path,
    pytest.raises(ValueError, match="headers oversized"),
  ):
    _post_owner(path, "/v1/input", {})


@pytest.mark.parametrize("stage", ["headers", "body"])
def test_reply_trickles_share_one_total_deadline(tmp_path, stage) -> None:
  def respond(client: socket.socket) -> None:
    if stage == "body":
      client.sendall(b"HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n")
    for _ in range(30):
      client.sendall(b"x")
      time.sleep(0.02)

  with peer(tmp_path, respond) as path:
    started = time.monotonic()
    with pytest.raises(TimeoutError):
      _post_owner(path, "/v1/input", {}, timeout=0.12)
    assert time.monotonic() - started < 0.5


@pytest.fixture
def owner(tmp_path, monkeypatch):
  monkeypatch.setenv("ISOS_LOG_DIR", str(tmp_path / "logs"))
  path = str(tmp_path / "owner.sock")
  server = _OwnerServer(path, _Handler)
  worker = threading.Thread(target=lambda: server.serve_forever(poll_interval=0.01))
  worker.start()
  try:
    yield server, path
  finally:
    server.shutdown()
    server.server_close()
    worker.join(2)
    assert not worker.is_alive()
    assert not server.control_clients


def test_partial_http_clients_do_not_block_health_or_stop(owner) -> None:
  server, path = owner
  server.run_id, server.revision = "test", "a" * 64
  with socket.socket(socket.AF_UNIX) as partial:
    partial.connect(path)
    partial.sendall(b"POST /v1/input HTTP/1.1\r\nContent-Length: 100\r\n\r\n{")
    with socket.socket(socket.AF_UNIX) as health:
      health.settimeout(0.5)
      health.connect(path)
      health.sendall(b"GET /v1/health HTTP/1.1\r\n\r\n")
      assert b"200 OK" in health.recv(4096)
    status, response = _post_owner(
      path,
      "/v1/stop",
      {
        "schema_version": 1,
        "core": "ei",
        "op": "stop",
        "run_id": "test",
        "revision": "a" * 64,
      },
      timeout=0.5,
    )
    assert status == 200 and response["terminal"]["worker_exited"]


def test_owner_lifecycle_fences_selected_core_session(owner) -> None:
  server, path = owner
  session = "id1_0123456789abcdef0123456789abcdef"
  server.run_id, server.revision, server.session_id = "test", "a" * 64, session
  request = {
    "schema_version": 1,
    "core": "ei",
    "op": "stop",
    "run_id": "test",
    "revision": "a" * 64,
  }
  status, reply = _post_owner(path, "/v1/stop", request)
  assert status == 409 and reply["error"] == "core_session_mismatch"
  status, reply = _post_owner(
    path, "/v1/stop", {**request, "session_id": "id1_aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"}
  )
  assert status == 409 and reply["error"] == "core_session_mismatch"
  status, reply = _post_owner(path, "/v1/stop", {**request, "session_id": session})
  assert status == 200 and reply["session_id"] == session
  assert reply["terminal"]["worker_exited"]
  assert server.session_id is None


@pytest.mark.parametrize("stage", ["headers", "body"])
def test_request_trickles_share_one_total_deadline(owner, monkeypatch, stage) -> None:
  _, path = owner
  monkeypatch.setattr(owner_service, "HTTP_TIMEOUT_SECONDS", 0.12)
  with socket.socket(socket.AF_UNIX) as client:
    client.connect(path)
    client.settimeout(0.5)

    def trickle() -> None:
      try:
        if stage == "body":
          client.sendall(b"POST /v1/input HTTP/1.1\r\nContent-Length: 100\r\n\r\n")
        for _ in range(30):
          client.sendall(b"x")
          time.sleep(0.02)
      except OSError:
        pass

    worker = threading.Thread(target=trickle)
    started = time.monotonic()
    worker.start()
    try:
      try:
        assert client.recv(4096) == b""
      except ConnectionResetError:
        pass  # Closing while a trickled byte arrives may reset instead of EOF.
      assert time.monotonic() - started < 0.5
    finally:
      worker.join(1)
    assert not worker.is_alive()


def test_control_connection_count_is_bounded_and_reclaimed(owner, monkeypatch) -> None:
  server, path = owner
  monkeypatch.setattr(owner_service, "MAX_CONTROL_CONNECTIONS", 2)
  clients = [socket.socket(socket.AF_UNIX) for _ in range(3)]
  try:
    for client in clients:
      client.settimeout(0.5)
      client.connect(path)
    assert clients[-1].recv(1) == b""
    with server.control_guard:
      assert len(server.control_clients) == 2
  finally:
    for client in clients:
      client.close()
  deadline = time.monotonic() + 1
  while server.control_clients and time.monotonic() < deadline:
    time.sleep(0.01)
  assert not server.control_clients
  assert (
    _post_owner(
      path, "/v1/status", {"schema_version": 1, "core": "ei", "op": "status"}
    )[0]
    == 400
  )


def test_shutdown_wakes_partial_http_readers(owner) -> None:
  server, path = owner
  with socket.socket(socket.AF_UNIX) as client:
    client.settimeout(0.5)
    client.connect(path)
    client.sendall(b"GET")
    deadline = time.monotonic() + 1
    while not server.control_clients and time.monotonic() < deadline:
      time.sleep(0.01)
    assert server.control_clients
    started = time.monotonic()
    server.shutdown()
    server.server_close()
    assert time.monotonic() - started < 1
    assert client.recv(1) == b""


def test_concurrent_http_requests_keep_runtime_dispatch_serialized(
  owner, monkeypatch
) -> None:
  _, path = owner
  entered = threading.Event()
  release = threading.Event()
  calls = []

  def dispatch(self, op, request):
    calls.append(request["number"])
    entered.set()
    assert release.wait(1)
    return 200, {"ok": True}

  monkeypatch.setattr(_Handler, "_dispatch_runtime", dispatch)
  results = []

  def invoke(number):
    results.append(
      _post_owner(
        path,
        "/v1/status",
        {"schema_version": 1, "core": "ei", "op": "status", "number": number},
      )
    )

  first = threading.Thread(target=invoke, args=(1,))
  second = threading.Thread(target=invoke, args=(2,))
  first.start()
  assert entered.wait(1)
  second.start()
  try:
    time.sleep(0.05)
    assert calls == [1]
  finally:
    release.set()
    first.join(2)
    second.join(2)
  assert results == [(200, {"ok": True}), (200, {"ok": True})]
  assert calls == [1, 2]
