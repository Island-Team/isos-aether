"""Private Unix HTTP request/reply transport used by owner composition."""

from __future__ import annotations

import json
import socket
import time
from typing import Any

from isos_foundation.transport._contract import EI_REPLY_LIMIT, INPUT_LIMIT

MAX_HEADER_BYTES = 8192
MAX_REPLY_BYTES = EI_REPLY_LIMIT
HTTP_TIMEOUT_SECONDS = 10.0
MAX_CONTROL_CONNECTIONS = 8


def eos_route_node(node: str, instance_id: str | None) -> str:
  """Normalize an authored node route for the selected EOS owner."""
  parts = node.split("/")
  if parts[0] == "eos":
    if len(parts) == 4 and instance_id is None:
      return node
    if len(parts) == 5 and parts[1] == instance_id:
      return "/".join(["eos", *parts[2:]])
  raise ValueError("node route does not belong to the selected EOS owner")


class _HeaderTooLarge(ValueError):
  """The complete HTTP header exceeds the owner transport budget."""


def _set_deadline(client: socket.socket, deadline: float) -> None:
  remaining = deadline - time.monotonic()
  if remaining <= 0:
    raise TimeoutError("owner HTTP deadline exceeded")
  client.settimeout(remaining)


def _read_head(client: socket.socket, deadline: float) -> tuple[bytes, bytes]:
  """Read the bounded header in chunks and preserve any received body prefix."""
  data = bytearray()
  while True:
    boundary = data.find(b"\r\n\r\n")
    if boundary >= 0:
      return bytes(data[:boundary]), bytes(data[boundary + 4 :])
    if len(data) >= MAX_HEADER_BYTES:
      raise _HeaderTooLarge("owner HTTP headers oversized")
    _set_deadline(client, deadline)
    chunk = client.recv(min(4096, MAX_HEADER_BYTES - len(data)))
    if not chunk:
      raise ValueError("truncated owner HTTP headers")
    data.extend(chunk)


def _headers(head: bytes) -> tuple[str, dict[str, str]]:
  lines = head.decode("ascii").split("\r\n")
  headers = {}
  for line in lines[1:]:
    if ":" not in line:
      raise ValueError("invalid owner HTTP header")
    name, value = line.split(":", 1)
    key = name.lower()
    if not key or key.strip() != key or key in headers:
      raise ValueError("invalid or duplicate owner HTTP header")
    headers[key] = value.strip()
  if "transfer-encoding" in headers:
    raise ValueError("owner HTTP transfer encoding unsupported")
  return lines[0], headers


def _content_length(headers: dict[str, str], limit: int) -> int:
  value = headers["content-length"]
  if not value.isascii() or not value.isdecimal():
    raise ValueError("invalid owner HTTP content length")
  length = int(value)
  if length > limit:
    raise OverflowError("owner HTTP body oversized")
  return length


def _read_body(
  client: socket.socket, prefix: bytes, length: int, deadline: float
) -> bytes:
  if len(prefix) > length:
    raise ValueError("unexpected bytes after owner HTTP body")
  body = bytearray(prefix)
  while len(body) < length:
    _set_deadline(client, deadline)
    chunk = client.recv(min(65536, length - len(body)))
    if not chunk:
      raise ValueError("truncated owner HTTP body")
    body.extend(chunk)
  return bytes(body)


def _post_owner(
  path: str, route: str, payload: dict[str, Any], *, timeout: float = 5
) -> tuple[int, dict[str, Any]]:
  body = json.dumps(payload, separators=(",", ":")).encode()
  if len(body) > INPUT_LIMIT:
    raise ValueError("owner request oversized")
  deadline = time.monotonic() + timeout
  with socket.socket(socket.AF_UNIX) as client:
    _set_deadline(client, deadline)
    client.connect(path)
    _set_deadline(client, deadline)
    client.sendall(
      f"POST {route} HTTP/1.1\r\nHost: owner\r\nContent-Length: {len(body)}\r\nConnection: close\r\n\r\n".encode()
      + body
    )
    head, prefix = _read_head(client, deadline)
    line, headers = _headers(head)
    parts = line.split(" ", 2)
    if (
      len(parts) < 2
      or parts[0] not in {"HTTP/1.0", "HTTP/1.1"}
      or len(parts[1]) != 3
      or not parts[1].isascii()
      or not parts[1].isdecimal()
      or not 100 <= int(parts[1]) <= 599
    ):
      raise ValueError("invalid owner HTTP status")
    status = int(parts[1])
    try:
      length = _content_length(headers, MAX_REPLY_BYTES)
    except (KeyError, OverflowError) as exc:
      raise ValueError("missing or oversized owner response length") from exc
    raw = _read_body(client, prefix, length, deadline)
  result = json.loads(raw)
  if not isinstance(result, dict):
    raise TypeError("EOS owner response is not an object")
  return status, result
