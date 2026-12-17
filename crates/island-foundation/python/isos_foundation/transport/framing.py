"""AIB1 CPU transport. Domain admission remains the owner's responsibility.

A frame owns its read-only shared mapping. Borrowed memoryviews must be released
before closing it; BufferError is intentionally visible rather than acknowledging
an allocation which is still in use. Only one request may be in flight per Channel.
"""

from __future__ import annotations

import array
import fcntl
import json
import mmap
import os
import socket
import stat
import struct
import threading
import time
from dataclasses import dataclass
from enum import IntEnum
from typing import Any

from typing_extensions import Self

from ._contract import (
  FRAME_VERSION,
  HEADER_FORMAT,
  KIND_ACK,
  KIND_CLOSE,
  KIND_DATA,
  KIND_ERROR,
  KIND_HELLO,
  MAGIC,
  MAX_METADATA,
  MAX_PAYLOAD,
  REQUIRED_SEALS,
  SHM,
)

HEADER = struct.Struct(HEADER_FORMAT)
# Linux UAPI values; some supported Python builds omit these fcntl names.
F_ADD_SEALS = 1033
F_GET_SEALS = 1034
SEALS = REQUIRED_SEALS


class Kind(IntEnum):
  HELLO = KIND_HELLO
  DATA = KIND_DATA
  ACK = KIND_ACK
  CLOSE = KIND_CLOSE
  ERROR = KIND_ERROR


class ProtocolError(ValueError):
  """Invalid framing, unsupported memory, or inconsistent response."""


@dataclass
class Frame:
  kind: Kind
  sequence: int
  metadata: bytes
  payload: bytes | mmap.mmap
  shared_memory: bool = False

  def metadata_object(self) -> dict[str, Any]:
    """Decode session metadata; framing itself treats metadata as opaque bytes."""
    try:
      value = json.loads(self.metadata)
    except (ValueError, UnicodeError) as exc:
      raise ProtocolError("metadata must be a JSON object") from exc
    if not isinstance(value, dict):
      raise ProtocolError("metadata must be a JSON object")
    return value

  def close(self) -> None:
    if isinstance(self.payload, mmap.mmap):
      self.payload.close()

  def __enter__(self) -> Self:
    return self

  def __exit__(self, *_: object) -> None:
    self.close()


def _remaining_timeout(sock: socket.socket, deadline: float | None) -> None:
  if deadline is not None:
    remaining = deadline - time.monotonic()
    if remaining <= 0:
      raise TimeoutError("frame deadline exceeded")
    sock.settimeout(remaining)


def _read_exact(sock: socket.socket, size: int, deadline: float | None = None) -> bytes:
  result = bytearray(size)
  view = memoryview(result)
  position = 0
  while position < size:
    _remaining_timeout(sock, deadline)
    count, ancillary, flags, _ = sock.recvmsg_into(
      [view[position:]],
      socket.CMSG_SPACE(16 * array.array("i").itemsize),
      socket.MSG_CMSG_CLOEXEC,
    )
    for level, control, data in ancillary:
      if level == socket.SOL_SOCKET and control == socket.SCM_RIGHTS:
        received = array.array("i")
        received.frombytes(data[: len(data) - len(data) % received.itemsize])
        for fd in received:
          os.close(fd)
    if ancillary or flags & (socket.MSG_CTRUNC | socket.MSG_TRUNC):
      raise ProtocolError("unexpected ancillary data after first frame byte")
    if not count:
      raise EOFError("peer closed within frame")
    position += count
  return bytes(result)


def _metadata_bytes(metadata: bytes | dict[str, Any]) -> bytes:
  if isinstance(metadata, bytes):
    return metadata
  return json.dumps(metadata, separators=(",", ":"), allow_nan=False).encode()


def _write_all(
  sock: socket.socket, data: bytes | memoryview, deadline: float | None
) -> None:
  if data:
    _remaining_timeout(sock, deadline)
    sock.sendall(data)


def send_frame(
  sock: socket.socket,
  kind: Kind,
  sequence: int,
  metadata: bytes | dict[str, Any] = b"",
  payload: bytes | bytearray | memoryview = b"",
  *,
  shared_memory: bool = False,
  frame_timeout: float | None = None,
) -> None:
  """Send a bounded frame with one total budget, including all write segments.

  Absent an explicit frame_timeout, the socket timeout supplies the total budget.
  Restore that socket timeout even on partial publication; callers must close an
  uncertain stream rather than replay the frame.
  """
  original_timeout = sock.gettimeout()
  budget = original_timeout if frame_timeout is None else frame_timeout
  deadline = None if budget is None else time.monotonic() + budget
  try:
    _send_frame(
      sock,
      kind,
      sequence,
      metadata,
      payload,
      shared_memory=shared_memory,
      deadline=deadline,
    )
  finally:
    if budget is not None:
      sock.settimeout(original_timeout)


def _send_frame(
  sock: socket.socket,
  kind: Kind,
  sequence: int,
  metadata: bytes | dict[str, Any] = b"",
  payload: bytes | bytearray | memoryview = b"",
  *,
  shared_memory: bool = False,
  deadline: float | None = None,
) -> None:
  """Prepare and write one frame under the caller's total deadline."""
  meta = _metadata_bytes(metadata)
  view = memoryview(payload)
  if not view.c_contiguous:
    raise ProtocolError("payload must be contiguous")
  payload = view.cast("B")
  length = payload.nbytes
  if len(meta) > MAX_METADATA or length > MAX_PAYLOAD:
    raise ProtocolError("frame exceeds configured bounds")
  header = HEADER.pack(
    MAGIC,
    FRAME_VERSION,
    Kind(kind),
    SHM if shared_memory else 0,
    len(meta),
    length,
    sequence,
  )
  if not shared_memory:
    _write_all(sock, header, deadline)
    _write_all(sock, meta, deadline)
    _write_all(sock, payload, deadline)
    return
  if not length:
    raise ProtocolError("shared memory payload must be nonempty")
  fd = os.memfd_create("isos-infra", os.MFD_CLOEXEC | os.MFD_ALLOW_SEALING)
  try:
    os.ftruncate(fd, length)
    with mmap.mmap(fd, length, access=mmap.ACCESS_WRITE) as mapping:
      mapping[:] = payload
    fcntl.fcntl(fd, F_ADD_SEALS, SEALS)
    _remaining_timeout(sock, deadline)
    sent = sock.sendmsg(
      [header], [(socket.SOL_SOCKET, socket.SCM_RIGHTS, array.array("i", [fd]))]
    )
    if not sent:
      raise EOFError("peer closed during descriptor transfer")
    _write_all(sock, header[sent:], deadline)
    _write_all(sock, meta, deadline)
  finally:
    os.close(fd)


def recv_frame(
  sock: socket.socket,
  *,
  expected_uid: int | None = None,
  max_payload: int = MAX_PAYLOAD,
  frame_timeout: float | None = None,
) -> Frame:
  """Receive one frame and close every received descriptor on success or failure."""
  if not 0 <= max_payload <= MAX_PAYLOAD:
    raise ValueError("max_payload outside protocol bounds")
  original_timeout = sock.gettimeout()
  deadline = None if frame_timeout is None else time.monotonic() + frame_timeout
  if expected_uid is not None:
    credentials = sock.getsockopt(
      socket.SOL_SOCKET, socket.SO_PEERCRED, struct.calcsize("3i")
    )
    if struct.unpack("3i", credentials)[1] != expected_uid:
      raise ProtocolError("peer uid mismatch")
  descriptors: list[int] = []
  try:
    _remaining_timeout(sock, deadline)
    head, ancillary, flags, _ = sock.recvmsg(
      1,
      socket.CMSG_SPACE(16 * array.array("i").itemsize),
      socket.MSG_CMSG_CLOEXEC,
    )
    unexpected_ancillary = False
    for level, control, data in ancillary:
      if level == socket.SOL_SOCKET and control == socket.SCM_RIGHTS:
        received = array.array("i")
        received.frombytes(data[: len(data) - len(data) % received.itemsize])
        descriptors.extend(received)
      else:
        unexpected_ancillary = True
    if unexpected_ancillary:
      raise ProtocolError("unexpected ancillary data")
    if flags & (socket.MSG_CTRUNC | socket.MSG_TRUNC):
      raise ProtocolError("truncated frame or ancillary data")
    if not head:
      raise EOFError("peer closed")
    head += _read_exact(sock, HEADER.size - len(head), deadline)
    magic, version, raw_kind, mode, metalen, length, sequence = HEADER.unpack(head)
    if magic != MAGIC or version != FRAME_VERSION or mode not in (0, SHM):
      raise ProtocolError("unsupported frame header")
    try:
      kind = Kind(raw_kind)
    except ValueError as exc:
      raise ProtocolError("unsupported frame kind") from exc
    if metalen > MAX_METADATA or length > max_payload:
      raise ProtocolError("frame exceeds configured bounds")
    if len(descriptors) != (1 if mode == SHM else 0):
      raise ProtocolError("invalid descriptor count")
    if mode == SHM:
      fd = descriptors[0]
      if fcntl.fcntl(fd, F_GET_SEALS) & SEALS != SEALS:
        raise ProtocolError("shared memory must be sealed")
      info = os.fstat(fd)
      if not stat.S_ISREG(info.st_mode) or not length or info.st_size != length:
        raise ProtocolError("shared memory size mismatch")
    metadata = _read_exact(sock, metalen, deadline)
    try:
      metadata.decode("utf-8")
    except UnicodeError as exc:
      raise ProtocolError("metadata must be UTF-8") from exc
    payload = (
      mmap.mmap(descriptors[0], length, access=mmap.ACCESS_READ)
      if mode == SHM
      else _read_exact(sock, length, deadline)
    )
    return Frame(kind, sequence, metadata, payload, mode == SHM)
  except OSError as exc:
    raise ProtocolError(f"invalid shared memory or socket: {exc}") from exc
  finally:
    for fd in descriptors:
      os.close(fd)
    if frame_timeout is not None:
      sock.settimeout(original_timeout)


class Channel:
  """Persistent serialized request/reply channel with explicit failure closure.

  Owners validate run/revision, route, expiry and session generation in metadata.
  No reconnect or actuator replay is performed by this transport.
  """

  def __init__(
    self,
    sock: socket.socket,
    *,
    expected_uid: int | None = None,
    max_payload: int = MAX_PAYLOAD,
    frame_timeout: float | None = None,
  ) -> None:
    self.socket = sock
    self.expected_uid = expected_uid
    self.max_payload = max_payload
    self.frame_timeout = frame_timeout
    self._lock = threading.Lock()
    self._sequence = 0
    self._closed = False

  def _exchange(
    self, kind: Kind, metadata: dict[str, Any], payload: bytes, shared: bool
  ) -> Frame:
    if self._closed:
      raise ProtocolError("channel is closed")
    if metadata.get("memory_backend", "cpu") != "cpu":
      raise ProtocolError("unsupported memory backend; only cpu is implemented")
    try:
      send_frame(
        self.socket,
        kind,
        self._sequence,
        metadata,
        payload,
        shared_memory=shared,
        frame_timeout=self.frame_timeout,
      )
      response = recv_frame(
        self.socket,
        expected_uid=self.expected_uid,
        max_payload=self.max_payload,
        frame_timeout=self.frame_timeout,
      )
      if response.sequence != self._sequence or response.kind not in (
        Kind.ACK,
        Kind.ERROR,
      ):
        response.close()
        raise ProtocolError("unexpected response kind or sequence")
      try:
        response.metadata_object()
      except BaseException:
        response.close()
        raise
      self._sequence += 1
      return response
    except BaseException:
      self.close()
      raise

  def handshake(self, metadata: dict[str, Any]) -> Frame:
    with self._lock:
      return self._exchange(Kind.HELLO, metadata, b"", False)

  def request(
    self,
    metadata: dict[str, Any],
    payload: bytes = b"",
    *,
    shm_threshold: int | None = None,
  ) -> Frame:
    with self._lock:
      shared = (
        shm_threshold is not None and len(payload) >= shm_threshold and bool(payload)
      )
      return self._exchange(Kind.DATA, metadata, payload, shared)

  def finish(self) -> None:
    """Gracefully exchange CLOSE/ACK; failures still close without replay."""
    with self._lock:
      try:
        with self._exchange(Kind.CLOSE, {}, b"", False) as response:
          if response.kind != Kind.ACK:
            raise ProtocolError("peer rejected close")
      finally:
        self.close()

  def close(self) -> None:
    self._closed = True
    self.socket.close()

  def __enter__(self) -> Self:
    return self

  def __exit__(self, *_: object) -> None:
    self.close()
