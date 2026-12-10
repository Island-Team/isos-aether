"""Bounded single-line exchanges over a connected stream socket."""

from __future__ import annotations

import socket
import time


def set_deadline(connection: socket.socket, deadline: float) -> None:
  """Apply the remaining time from an absolute host monotonic deadline."""
  remaining = deadline - time.monotonic()
  if remaining <= 0:
    raise TimeoutError("stream deadline exceeded")
  connection.settimeout(remaining)


def read_line(connection: socket.socket, limit: int, deadline: float) -> bytes:
  """Read one newline-terminated message, counting its delimiter in the limit."""
  data = bytearray()
  while len(data) < limit:
    set_deadline(connection, deadline)
    chunk = connection.recv(min(4096, limit - len(data)))
    if not chunk:
      break
    data.extend(chunk)
    if b"\n" in chunk:
      if chunk.index(b"\n") != len(chunk) - 1:
        raise ValueError("unexpected bytes after stream message")
      return bytes(data)
  raise ValueError("stream message missing delimiter or exceeds its byte limit")


def exchange_line(path: str, request: bytes, limit: int, timeout: float) -> bytes:
  """Use one host-monotonic budget for connect, write, and read."""
  if len(request) > limit or not request.endswith(b"\n"):
    raise ValueError("invalid stream request length or delimiter")
  deadline = time.monotonic() + timeout
  with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as connection:
    set_deadline(connection, deadline)
    connection.connect(path)
    set_deadline(connection, deadline)
    connection.sendall(request)
    return read_line(connection, limit, deadline)
