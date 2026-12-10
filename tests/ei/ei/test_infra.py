"""Resource and framing checks at the real CPU socket/SHM boundary."""

from __future__ import annotations

import array
import fcntl
import os
import socket
import threading

import pytest
from isos_foundation.transport import (
  Channel,
  Kind,
  ProtocolError,
  recv_frame,
  send_frame,
)
from isos_foundation.transport.framing import (
  F_ADD_SEALS,
  HEADER,
  MAX_METADATA,
  MAX_PAYLOAD,
)


@pytest.mark.parametrize("shared", [False, True])
def test_frame_roundtrip_and_readonly_borrow(shared: bool) -> None:
  left, right = socket.socketpair()
  payload = bytes(range(256)) * 1024

  def publish() -> None:
    with left:
      send_frame(left, Kind.DATA, 42, {"run_id": "r1"}, payload, shared_memory=shared)

  worker = threading.Thread(target=publish)
  worker.start()
  with right, recv_frame(right, expected_uid=os.getuid()) as frame:
    assert frame.kind == Kind.DATA
    assert frame.sequence == 42
    assert frame.metadata_object() == {"run_id": "r1"}
    assert frame.payload[:] == payload
    if shared:
      loan = memoryview(frame.payload)
      assert loan.readonly
      with pytest.raises(BufferError):
        frame.close()
      loan.release()
  worker.join(timeout=2)
  assert not worker.is_alive()


@pytest.mark.parametrize(
  "header",
  [
    HEADER.pack(b"BAD!", 1, 2, 0, 0, 0, 0),
    HEADER.pack(b"AIB1", 2, 2, 0, 0, 0, 0),
    HEADER.pack(b"AIB1", 1, 9, 0, 0, 0, 0),
    HEADER.pack(b"AIB1", 1, 2, 2, 0, 0, 0),
    HEADER.pack(b"AIB1", 1, 2, 0, MAX_METADATA + 1, 0, 0),
    HEADER.pack(b"AIB1", 1, 2, 0, 0, MAX_PAYLOAD + 1, 0),
    HEADER.pack(b"AIB1", 1, 2, 1, 0, 1, 0),
  ],
)
def test_reject_invalid_headers_before_body_allocation(header: bytes) -> None:
  left, right = socket.socketpair()
  with left, right:
    left.sendall(header)
    with pytest.raises(ProtocolError):
      recv_frame(right)


def test_partial_header_and_eof() -> None:
  left, right = socket.socketpair()
  with left, right:
    left.sendall(b"AIB")
    left.shutdown(socket.SHUT_WR)
    with pytest.raises(EOFError):
      recv_frame(right)


@pytest.mark.parametrize("seal,declared_size", [(False, 1), (True, 2)])
def test_reject_unsealed_or_wrong_size_shm(seal: bool, declared_size: int) -> None:
  left, right = socket.socketpair()
  fd = os.memfd_create("infra-test", os.MFD_ALLOW_SEALING)
  try:
    os.ftruncate(fd, 1)
    if seal:
      fcntl.fcntl(fd, F_ADD_SEALS, 15)
    with left, right:
      left.sendmsg(
        [HEADER.pack(b"AIB1", 1, 2, 1, 0, declared_size, 0)],
        [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array("i", [fd]))],
      )
      with pytest.raises(ProtocolError):
        recv_frame(right)
  finally:
    os.close(fd)


def test_channel_handshake_request_and_stale_reply() -> None:
  left, right = socket.socketpair()

  def serve() -> None:
    with right:
      for index in range(3):
        with recv_frame(right) as frame:
          assert frame.sequence == index
          metadata = frame.metadata_object()
          payload = bytes(frame.payload)
          sequence = frame.sequence if index < 2 else 99
        send_frame(right, Kind.ACK, sequence, metadata, payload)

  worker = threading.Thread(target=serve)
  worker.start()
  with Channel(left) as channel:
    with channel.handshake({"run_id": "r1"}) as reply:
      assert reply.sequence == 0
    with channel.request({"run_id": "r1"}, b"data", shm_threshold=1) as reply:
      assert reply.payload == b"data"
    with pytest.raises(ProtocolError, match="sequence"):
      channel.request({})
    with pytest.raises(ProtocolError, match="closed"):
      channel.request({})
  worker.join(timeout=2)
  assert not worker.is_alive()


def test_reject_gpu_without_sending() -> None:
  left, right = socket.socketpair()
  with Channel(left) as channel, right, pytest.raises(ProtocolError, match="only cpu"):
    channel.request({"memory_backend": "cuda"})


def test_peer_uid_rejection() -> None:
  left, right = socket.socketpair()
  with left, right, pytest.raises(ProtocolError, match="uid"):
    recv_frame(right, expected_uid=os.getuid() + 1)


def test_owner_payload_bound_precedes_body_read() -> None:
  left, right = socket.socketpair()
  with left, right:
    left.sendall(HEADER.pack(b"AIB1", 1, 2, 0, 0, 1025, 0))
    with pytest.raises(ProtocolError, match="bounds"):
      recv_frame(right, max_payload=1024)


def test_total_frame_deadline_and_timeout_restoration() -> None:
  left, right = socket.socketpair()
  with left, right:
    right.settimeout(5)
    left.sendall(b"A")
    with pytest.raises(ProtocolError, match="timed out|deadline"):
      recv_frame(right, frame_timeout=0.01)
    assert right.gettimeout() == 5


def test_invalid_utf8_metadata() -> None:
  left, right = socket.socketpair()
  with left, right:
    left.sendall(HEADER.pack(b"AIB1", 1, 2, 0, 1, 0, 0) + b"\xff")
    with pytest.raises(ProtocolError, match="UTF-8"):
      recv_frame(right)


def test_rejected_descriptors_do_not_leak() -> None:
  before = len(os.listdir("/proc/self/fd"))
  for _ in range(20):
    left, right = socket.socketpair()
    fd = os.memfd_create("infra-rejected", os.MFD_ALLOW_SEALING)
    try:
      with left, right:
        left.sendmsg(
          [HEADER.pack(b"AIB1", 1, 2, 0, 0, 0, 0)],
          [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array("i", [fd]))],
        )
        with pytest.raises(ProtocolError, match="descriptor"):
          recv_frame(right)
    finally:
      os.close(fd)
  assert len(os.listdir("/proc/self/fd")) == before


@pytest.mark.parametrize("location", ["header", "metadata", "payload"])
def test_late_descriptors_rejected_without_leak(location: str) -> None:
  before = len(os.listdir("/proc/self/fd"))
  left, right = socket.socketpair()
  fd = os.memfd_create("infra-late", os.MFD_ALLOW_SEALING)
  header = HEADER.pack(b"AIB1", 1, 2, 0, 2, 1, 0)
  prefix = {"header": header[:1], "metadata": header, "payload": header + b"{}"}[
    location
  ]
  suffix = {"header": header[1:] + b"{}x", "metadata": b"{}x", "payload": b"x"}[
    location
  ]
  try:
    with left, right:
      left.sendall(prefix)
      left.sendmsg(
        [suffix], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array("i", [fd]))]
      )
      with pytest.raises(ProtocolError, match="ancillary"):
        recv_frame(right)
  finally:
    os.close(fd)
  assert len(os.listdir("/proc/self/fd")) == before


def test_channel_graceful_close() -> None:
  left, right = socket.socketpair()

  def serve() -> None:
    with right, recv_frame(right) as frame:
      assert frame.kind == Kind.CLOSE
      send_frame(right, Kind.ACK, frame.sequence, {})

  worker = threading.Thread(target=serve)
  worker.start()
  channel = Channel(left)
  channel.finish()
  worker.join(timeout=2)
  assert not worker.is_alive()
  assert left.fileno() == -1


def test_total_write_deadline_spans_metadata_and_payload() -> None:
  left, right = socket.socketpair()
  left.setsockopt(socket.SOL_SOCKET, socket.SO_SNDBUF, 4096)
  left.settimeout(0.1)

  def drain_slowly() -> None:
    import time

    with right:
      time.sleep(0.07)
      remaining = HEADER.size + 60000
      while remaining:
        data = right.recv(remaining)
        if not data:
          return
        remaining -= len(data)
      time.sleep(0.07)
      while right.recv(65536):
        pass

  worker = threading.Thread(target=drain_slowly)
  worker.start()
  with left:
    with pytest.raises(TimeoutError):
      send_frame(left, Kind.DATA, 1, b"m" * 60000, b"x" * 60000)
    assert left.gettimeout() == 0.1
  worker.join(timeout=2)
  assert not worker.is_alive()
