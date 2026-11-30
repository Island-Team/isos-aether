"""Read one admitted immutable JPEG on the existing run-fenced binary media lane."""

from __future__ import annotations

import base64
import json
import socket
import time
from typing import Any


def read_frame(
  ticket: dict[str, Any],
  run_id: str,
  revision: str,
  source: str,
  max_image_bytes: int,
  timeout: float,
) -> dict[str, Any]:
  if (
    ticket.get("run_id") != run_id
    or ticket.get("revision") != revision
    or ticket.get("source_path") != source
    or not isinstance(ticket.get("worker_socket"), str)
    or not ticket["worker_socket"].startswith("/")
    or not isinstance(ticket.get("vision_token"), str)
    or len(ticket["vision_token"]) != 64
    or type(ticket.get("max_payload_bytes")) is not int
    or ticket["max_payload_bytes"] <= 0
  ):
    raise ValueError("invalid robot media ticket")
  limit = min(max_image_bytes, ticket["max_payload_bytes"] // 4 * 3)
  with socket.socket(socket.AF_UNIX) as client:
    client.settimeout(timeout)
    client.connect(ticket["worker_socket"])
    request = {
      "op": "vision_subscribe",
      "run_id": run_id,
      "revision": revision,
      "vision_token": ticket["vision_token"],
      "node": source,
      "source_port": ticket.get("source_port", "frame"),
    }
    client.sendall(json.dumps(request, separators=(",", ":")).encode())
    client.shutdown(socket.SHUT_WR)

    deadline = time.monotonic() + timeout

    def take(size: int) -> bytes:
      data = bytearray()
      while len(data) < size:
        remaining = deadline - time.monotonic()
        if remaining <= 0:
          raise TimeoutError("robot media read deadline exceeded")
        client.settimeout(remaining)
        chunk = client.recv(min(size - len(data), 65536))
        if not chunk:
          raise BlockingIOError("robot image unavailable or stream stopped")
        data.extend(chunk)
      return bytes(data)

    size = int.from_bytes(take(4), "big")
    if not 1 <= size <= 4096:
      raise ValueError("robot image header oversized")
    header = json.loads(take(size))
    if (
      not isinstance(header, dict)
      or header.get("run_id") != run_id
      or header.get("revision") != revision
      or header.get("source_path") != source
      or header.get("encoding") != "jpeg"
      or type(header.get("output_sequence")) is not int
      or header["output_sequence"] < 1
      or not isinstance(header.get("sample"), dict)
    ):
      raise ValueError("robot image identity rejected")
    size = int.from_bytes(take(4), "big")
    if not 4 <= size <= limit:
      raise ValueError("robot image exceeds configured bound")
    pixels = take(size)
    if not pixels.startswith(b"\xff\xd8") or not pixels.endswith(b"\xff\xd9"):
      raise ValueError("robot image signature rejected")
  return {
    "sample": header["sample"],
    "width_px": header["width_px"],
    "height_px": header["height_px"],
    "encoding": "jpeg",
    "data": base64.b64encode(pixels).decode(),
  }
