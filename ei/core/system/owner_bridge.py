"""Bounded owner data sessions, independent of lifecycle HTTP dispatch."""

from __future__ import annotations

import errno
import json
import os
import select
import socket
import stat
import threading
import time
from pathlib import Path
from typing import TYPE_CHECKING

from isos_foundation.transport import Kind, ProtocolError, recv_frame, send_frame
from isos_foundation.transport import session as bridge_session
from isos_foundation.transport._contract import EI_REPLY_LIMIT as MAX_REPLY_BYTES
from isos_foundation.transport._contract import (
  FRAME_TIMEOUT_SECONDS,
  INPUT_LIMIT,
  MAX_CONNECTIONS,
)

if TYPE_CHECKING:
  from ei.core.system.owner_service import _OwnerServer


def _bind_listener(listener: socket.socket, path: Path) -> None:
  """Recover only an unchanged, owned socket with no listening peer."""
  try:
    listener.bind(str(path))
  except OSError as error:
    if error.errno != errno.EADDRINUSE:
      raise
    previous = path.lstat()
    if not stat.S_ISSOCK(previous.st_mode) or previous.st_uid != os.geteuid():
      raise
    with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as probe:
      # A full live backlog returns EAGAIN. Treat it and every uncertain result
      # as occupied; startup must not wait for or displace another listener.
      probe.setblocking(False)
      if probe.connect_ex(str(path)) != errno.ECONNREFUSED:
        raise
    current = path.lstat()
    # stat_result tuple equality omits nanoseconds; a replaced socket can reuse
    # the same inode within one second and must still remain untouched.
    if current != previous or current.st_ctime_ns != previous.st_ctime_ns:
      raise
    path.unlink()
    listener.bind(str(path))


class _BridgeListener:
  """Bounded data lane; incomplete frames never hold the lifecycle lock."""

  def __init__(self, owner: _OwnerServer, path: str) -> None:
    self.owner = owner
    self.path = Path(path)
    self.stopping = threading.Event()
    self.guard = threading.Lock()
    self.clients: dict[socket.socket, threading.Thread] = {}
    self.listener = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
    try:
      _bind_listener(self.listener, self.path)
      os.chmod(path, 0o600)
      self.listener.listen(MAX_CONNECTIONS)
      self.listener.settimeout(0.2)
    except BaseException:
      self.listener.close()
      raise
    self.thread = threading.Thread(target=self._accept, daemon=True)
    self.thread.start()

  def _accept(self) -> None:
    while not self.stopping.is_set():
      try:
        client, _ = self.listener.accept()
      except TimeoutError:
        continue
      except OSError:
        return
      client.settimeout(FRAME_TIMEOUT_SECONDS)
      with self.guard:
        if self.stopping.is_set() or len(self.clients) >= MAX_CONNECTIONS:
          client.close()
          continue
        thread = threading.Thread(target=self._client, args=(client,), daemon=True)
        self.clients[client] = thread
        thread.start()

  def _client(self, client: socket.socket) -> None:
    try:
      self._exchange(client)
    except (EOFError, OSError, ValueError, TypeError):
      # Invalid sessions and incomplete frames only close their data connection.
      pass
    finally:
      client.close()
      with self.guard:
        self.clients.pop(client, None)

  def _exchange(self, client: socket.socket) -> None:
    with recv_frame(
      client,
      expected_uid=os.geteuid(),
      max_payload=INPUT_LIMIT,
      frame_timeout=FRAME_TIMEOUT_SECONDS,
    ) as hello:
      metadata = hello.metadata_object()
      session_pair = bridge_session.read_peer_pair("hello", metadata)
      if (
        hello.kind != Kind.HELLO
        or hello.sequence != 0
        or hello.shared_memory
        or len(hello.payload) != 0
        or metadata.get("core") != "eos"
        or metadata.get("receiver") != "ei"
      ):
        raise ProtocolError("invalid bridge hello")
      run_id, revision = metadata.get("run_id"), metadata.get("revision")
      if not self.owner.lifecycle_lock.acquire(timeout=FRAME_TIMEOUT_SECONDS):
        raise TimeoutError("owner lifecycle busy")
      try:
        if (
          not isinstance(run_id, str)
          or not isinstance(revision, str)
          or run_id != self.owner.run_id
          or revision != self.owner.revision
          or (run_id, revision) == self.owner.data_closed_run
          or self.stopping.is_set()
          or not bridge_session.matches_peer(
            session_pair, self.owner.session_id, self.owner.eos_sessions.values()
          )
        ):
          raise ProtocolError("bridge run identity mismatch")
      finally:
        self.owner.lifecycle_lock.release()
    send_frame(
      client,
      Kind.ACK,
      0,
      bridge_session.with_peer_pair(
        bridge_session.hello_ack("ei", run_id, revision),
        bridge_session.reverse_pair(session_pair),
      ),
    )
    sequence = 1
    while not self.stopping.is_set():
      # Idle sessions retain no lifecycle resources. Start the frame deadline
      # only when data arrives, so sporadic streams can reuse the connection.
      readable, _, _ = select.select([client], [], [], 0.2)
      if not readable:
        continue
      with recv_frame(
        client,
        expected_uid=os.geteuid(),
        max_payload=INPUT_LIMIT,
        frame_timeout=FRAME_TIMEOUT_SECONDS,
      ) as frame:
        if frame.kind == Kind.CLOSE:
          if (
            frame.sequence != sequence
            or frame.metadata_object() != {}
            or frame.shared_memory
            or len(frame.payload) != 0
          ):
            raise ProtocolError("invalid bridge close")
          # Close the received mapping before acknowledging session completion.
          frame.close()
          send_frame(client, Kind.ACK, sequence, {})
          return
        if frame.kind != Kind.DATA or frame.sequence != sequence:
          raise ProtocolError("invalid bridge sequence")
        bridge_session.validate("data", frame.metadata_object())
        if frame.metadata_object() != {"run_id": run_id, "revision": revision}:
          raise ProtocolError("bridge session mismatch")
        try:
          request = json.loads(bytes(frame.payload))
        except (ValueError, UnicodeError):
          status, reply = 400, {"error": "invalid_json"}
        else:
          if (
            not isinstance(request, dict)
            or request.get("schema_version") != 1
            or request.get("core") != "ei"
            or request.get("op") != "input"
            or request.get("run_id") != run_id
            or request.get("revision") != revision
          ):
            status, reply = 400, {"error": "invalid_envelope"}
          else:
            bridge_session.validate("owner_input", request)
            if not self.owner.lifecycle_lock.acquire(timeout=FRAME_TIMEOUT_SECONDS):
              raise TimeoutError("owner lifecycle busy")
            try:
              if self.stopping.is_set() or not bridge_session.matches_peer(
                session_pair, self.owner.session_id, self.owner.eos_sessions.values()
              ):
                return
              status, reply = self.owner.input_data(request)
            finally:
              self.owner.lifecycle_lock.release()
        payload = json.dumps(reply, ensure_ascii=False, separators=(",", ":")).encode()
        if len(payload) > MAX_REPLY_BYTES:
          status, payload = 500, b'{"error":"response_too_large"}'
      # ACK proves this read-only mapping is closed, independently of node outcome.
      send_frame(client, Kind.ACK, sequence, {"status": status}, payload)
      sequence += 1

  def fence_connections(self) -> list[threading.Thread]:
    """Wake old sessions without joining while the lifecycle lock is held."""
    with self.guard:
      clients = list(self.clients.items())
      for client, _ in clients:
        try:
          client.shutdown(socket.SHUT_RDWR)
        except OSError:
          pass
    return [thread for _, thread in clients]

  def close(self) -> None:
    self.stopping.set()
    self.listener.close()
    threads = self.fence_connections()
    deadline = time.monotonic() + 2.5
    self.thread.join(timeout=max(0, deadline - time.monotonic()))
    for thread in threads:
      thread.join(timeout=max(0, deadline - time.monotonic()))
    self.path.unlink(missing_ok=True)
    if self.thread.is_alive() or any(thread.is_alive() for thread in threads):
      raise TimeoutError("EI bridge data threads did not stop")
