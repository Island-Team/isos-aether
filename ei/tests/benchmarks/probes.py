"""Disposable comparison handlers; these do not implement owner protocols."""

from __future__ import annotations

import json
import multiprocessing as mp
import socket
import struct
import subprocess
from collections.abc import Callable

_HEADER = struct.Struct("!I")


def read_exact(peer: socket.socket, size: int) -> bytes:
  parts = bytearray()
  while len(parts) < size:
    part = peer.recv(size - len(parts))
    if not part:
      raise EOFError("peer disconnected")
    parts.extend(part)
  return bytes(parts)


def receive(peer: socket.socket, packet: bool) -> bytes:
  if packet:
    result = peer.recv(1 << 20)
    if not result:
      raise EOFError("peer disconnected")
    return result
  size = _HEADER.unpack(read_exact(peer, 4))[0]
  if size > 1 << 20:
    raise ValueError("oversize frame")
  return read_exact(peer, size)


def send(peer: socket.socket, data: bytes, packet: bool) -> None:
  if packet:
    if peer.send(data) != len(data):
      raise RuntimeError("partial packet")
  else:
    peer.sendall(_HEADER.pack(len(data)) + data)


class Codec:
  """Same synthetic vector/padding semantics for JSON and packed binary."""

  def __init__(self, kind: str, size: int):
    self.kind = kind
    self.padding = "x" * size

  def encode(self, sequence: int) -> bytes:
    if self.kind == "json":
      return json.dumps(
        {"sequence": sequence, "values": [0.25] * 6, "padding": self.padding},
        separators=(",", ":"),
      ).encode()
    return struct.pack("!Q6d", sequence, *([0.25] * 6)) + self.padding.encode()

  def decode(self, data: bytes) -> int:
    if self.kind == "json":
      value = json.loads(data)
      if value["values"] != [0.25] * 6 or value["padding"] != self.padding:
        raise ValueError("corrupt payload")
      return value["sequence"]
    values = struct.unpack("!Q6d", data[:56])
    if values[1:] != (0.25,) * 6 or data[56:] != self.padding.encode():
      raise ValueError("corrupt payload")
    return values[0]


def socket_worker(peer: socket.socket, codec: Codec, packet: bool) -> None:
  peer.settimeout(5)
  try:
    while True:
      data = receive(peer, packet)
      if data == b"stop":
        return
      sequence = codec.decode(data)
      send(peer, struct.pack("!Q", sequence), packet)
  finally:
    peer.close()


class SocketProbe:
  def __init__(self, codec: Codec, packet: bool = False):
    context = mp.get_context("spawn")
    self.codec = codec
    self.packet = packet
    self.peer, child = socket.socketpair(
      socket.AF_UNIX, socket.SOCK_SEQPACKET if packet else socket.SOCK_STREAM
    )
    self.peer.settimeout(5)
    self.worker = context.Process(target=socket_worker, args=(child, codec, packet))
    self.worker.start()
    child.close()
    # Readiness round-trip excluded from measurement.
    self(0)

  def __call__(self, sequence: int) -> None:
    send(self.peer, self.codec.encode(sequence), self.packet)
    if struct.unpack("!Q", receive(self.peer, self.packet))[0] != sequence:
      raise ValueError("wrong acknowledgement")

  def close(self) -> None:
    try:
      send(self.peer, b"stop", self.packet)
    finally:
      self.peer.close()
      self.worker.join(5)
      if self.worker.is_alive():
        self.worker.terminate()
        self.worker.join(5)
        raise TimeoutError("socket peer required termination")
      if self.worker.exitcode != 0:
        raise RuntimeError(f"socket peer failed: {self.worker.exitcode}")


def shared_worker(
  buffer, condition, state, acknowledged, size: int, codec: Codec
) -> None:
  # One slot, protected by the same interprocess lock on both sides. The
  # receiver copies while locked; no unsafe Python atomic/seqlock assumptions.
  while True:
    with condition:
      if not condition.wait_for(lambda: state.value != 0, timeout=5):
        raise TimeoutError("shared peer idle timeout")
      if state.value == -1:
        return
      acknowledged.value = codec.decode(bytes(buffer[:size]))
      state.value = 0
      condition.notify_all()


class SharedProbe:
  def __init__(self, codec: Codec):
    context = mp.get_context("spawn")
    self.codec = codec
    self.size = len(codec.encode(0))
    # Packed format has fixed size. JSON sequence length varies.
    self.buffer = context.RawArray("B", self.size)
    self.condition = context.Condition()
    self.state = context.Value("i", 0, lock=False)
    self.acknowledged = context.Value("Q", 0, lock=False)
    self.worker = context.Process(
      target=shared_worker,
      args=(
        self.buffer,
        self.condition,
        self.state,
        self.acknowledged,
        self.size,
        codec,
      ),
    )
    self.worker.start()
    self(0)

  def __call__(self, sequence: int) -> None:
    data = self.codec.encode(sequence)
    if len(data) != self.size:
      raise ValueError("shared probe requires fixed size")
    with self.condition:
      self.buffer[:] = data
      self.state.value = 1
      self.condition.notify_all()
      if not self.condition.wait_for(lambda: self.state.value == 0, timeout=5):
        raise TimeoutError("shared acknowledgement timeout")
      if self.acknowledged.value != sequence:
        raise ValueError("wrong shared acknowledgement")

  def close(self) -> None:
    with self.condition:
      self.state.value = -1
      self.condition.notify_all()
    self.worker.join(5)
    if self.worker.is_alive():
      self.worker.terminate()
      self.worker.join(5)
      raise TimeoutError("shared peer required termination")
    if self.worker.exitcode != 0:
      raise RuntimeError(f"shared peer failed: {self.worker.exitcode}")


def local_handler(codec: Codec) -> Callable[[int], None]:
  def call(sequence: int) -> None:
    if codec.decode(codec.encode(sequence)) != sequence:
      raise ValueError("wrong local identity")

  return call


class RustProbe:
  """Rust receiver validates packed values and echoes only the sequence."""

  def __init__(self, codec: Codec, executable: str):
    self.codec = codec
    self.peer, child = socket.socketpair()
    self.peer.settimeout(5)
    try:
      self.worker = subprocess.Popen(
        [executable, str(child.fileno())], pass_fds=(child.fileno(),)
      )
    finally:
      child.close()
    self(0)

  def __call__(self, sequence: int) -> None:
    send(self.peer, self.codec.encode(sequence), False)
    if struct.unpack("!Q", receive(self.peer, False))[0] != sequence:
      raise ValueError("wrong Rust acknowledgement")

  def close(self) -> None:
    try:
      send(self.peer, b"stop", False)
    finally:
      self.peer.close()
      try:
        code = self.worker.wait(timeout=5)
      except subprocess.TimeoutExpired:
        self.worker.kill()
        self.worker.wait()
        raise
      if code != 0:
        raise RuntimeError(f"Rust peer failed: {code}")
