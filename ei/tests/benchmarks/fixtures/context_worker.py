"""Test-only external EI adapter: real admission/render/compiler, bounded evidence.

This is fixture composition. Public package-to-built-in graph routes are not
implemented; this worker must never be represented as a public perception node.
"""

from __future__ import annotations

import asyncio
import hashlib
import json
import os
import socket
import time
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from ei.core.bridge.observations.admission import Admission
from ei.lib.node.types import NodeContext
from ei.node.cognition.context.compiler import ContextCompilerNode
from ei.node.cognition.context.part import PartContextNode


class ContextConsumer:
  """Keep bounded history and preserve source clocks through production classes."""

  def __init__(self, config: dict[str, Any]) -> None:
    settings = config["instance"]["settings"]
    self.consumer_id = settings["consumer_id"]
    self.endpoint = settings.get("endpoint", "context")
    if self.endpoint not in {"admission", "part", "context"}:
      raise ValueError("unknown fixture endpoint")
    self.source_id = settings["source_id"]
    self.expected_data_sha256 = settings.get("expected_data_sha256", "")
    self.error_count = 0
    self.slow_ms = settings["slow_ms"]
    self.compile_interval_ns = settings["compile_interval_ms"] * 1_000_000
    self.limit = settings["max_receipts"]
    self.receipt_path = Path(settings["receipt_path"])
    self.receipts = self.receipt_path.open("w", buffering=65536)
    self.count = self.compiled = self.last_compile_ns = 0
    self.previous = -1
    self.row: dict[str, Any] = {}
    self.admission = Admission(4, history_per_kind=2)
    context = NodeContext(
      {"settings": {"max_age_ms": 60000, "max_requests": 256}},
      config["run_id"],
      config["revision"],
    )
    self.compiler = ContextCompilerNode(context, self._compiled)
    context = NodeContext(
      {
        "settings": {
          "part_id": self.source_id,
          "source_id": self.source_id,
          "max_age_ms": 60000,
        }
      },
      config["run_id"],
      config["revision"],
    )
    self.part = PartContextNode(context, self._section)

  def _section(self, value: dict[str, Any]) -> None:
    rendered = value["payload"]["text"]
    if json.loads(rendered) != self.expected_status:
      raise ValueError("part renderer changed semantic data")
    self.row["rendered_bytes"] = len(rendered.encode())
    self.row["part_monotonic_ns"] = time.monotonic_ns()
    if self.endpoint == "context":
      self.compiler.input({"port": "section", "payload": value["payload"]})

  def _compiled(self, value: dict[str, Any]) -> None:
    content = json.loads(value["payload"]["messages"][1]["content"])
    status = json.loads(content["sections"][0]["text"])
    if status["sequence"] != self.row["sequence"]:
      raise ValueError("compiled context lost source identity")
    if status != self.expected_status:
      raise ValueError("compiled context changed semantic data")
    self.row["compiled_bytes"] = len(
      json.dumps(value["payload"], separators=(",", ":")).encode()
    )
    self.row["context_monotonic_ns"] = time.monotonic_ns()
    self.compiled += 1

  def input(self, payload: dict[str, Any]) -> None:
    received = time.monotonic_ns()
    if payload.get("sentinel") != "isos-bench-v1":
      raise ValueError("invalid fixture sentinel")
    integrity = hashlib.sha256(
      json.dumps(
        {key: payload.get(key) for key in ("workload", "data", "padding", "sentinel")},
        sort_keys=True,
        separators=(",", ":"),
      ).encode()
    ).hexdigest()
    if self.expected_data_sha256 and integrity != self.expected_data_sha256:
      raise ValueError("fixture payload integrity mismatch")
    sample = payload["sample"]
    if sample.get("frame_id") != self.source_id:
      raise ValueError("source frame identity mismatch")
    seq = sample["sequence"]
    if type(seq) is not int or seq <= self.previous:
      raise ValueError("reordered or duplicate source sequence")
    if sample["clock"] != "monotonic" or type(sample["source_time_ns"]) is not int:
      raise ValueError("unknown source clock")
    unix_ns = payload["source_unix_ns"]
    if type(unix_ns) is not int:
      raise ValueError("source UTC is required, never synthesized at ingress")
    source_utc = datetime.fromtimestamp(unix_ns / 1e9, UTC).isoformat()
    self.row = {
      "source_id": self.source_id,
      "consumer_id": self.consumer_id,
      "endpoint": self.endpoint,
      "sequence": seq,
      "source_clock": "monotonic",
      "source_monotonic_ns": sample["source_time_ns"],
      "received_monotonic_ns": received,
      "gap": max(0, seq - self.previous - 1) if self.previous >= 0 else 0,
      "workload": payload["workload"],
      "input_bytes": len(json.dumps(payload, separators=(",", ":")).encode()),
    }
    if self.slow_ms:
      time.sleep(self.slow_ms / 1000)
    raw = json.dumps(payload["data"], sort_keys=True, separators=(",", ":"))
    # Admission's text contract is 4 KiB. Heavy content is summarized explicitly,
    # while bytes and original source identity remain in measured provenance.
    record = asyncio.run(
      self.admission.enqueue_latest(
        kind="benchmark",
        source=self.source_id,
        text=raw.encode()[:4096].decode("utf-8", errors="ignore"),
        metadata={
          "sequence": str(seq),
          "source_monotonic_ns": str(sample["source_time_ns"]),
        },
      )
    )
    if record is None:
      raise ValueError("observation admission rejected")
    self.row["admitted_monotonic_ns"] = time.monotonic_ns()
    status = {
      "sequence": seq,
      "source_monotonic_ns": sample["source_time_ns"],
      "workload": payload["workload"],
      "bytes": self.row["input_bytes"],
      "data": payload["data"]
      if len(raw.encode()) <= 12000
      else {"summary": raw[:1024], "original_bytes": len(raw.encode())},
    }
    self.expected_status = status
    self.row["integrity_verified"] = bool(self.expected_data_sha256)
    self.row["data_sha256"] = integrity
    self.row["semantic_summary"] = len(raw.encode()) > 12000
    base = {
      "message_id": f"{self.source_id}-{seq}",
      "source_id": self.source_id,
      "source_time": source_utc,
      "sequence": seq,
    }
    if self.endpoint != "admission":
      self.part.input(
        {
          "port": "status",
          "payload": {**base, "part_id": self.source_id, "status": status},
        }
      )
    if self.endpoint == "context":
      now = time.monotonic_ns()
      if self.compiled < 256 and now - self.last_compile_ns >= self.compile_interval_ns:
        self.compiler.input(
          {
            "port": "goal",
            "payload": {**base, "text": "Describe the supplied robot observation."},
          }
        )
        self.compiler.input(
          {"port": "compile", "payload": {"request_id": f"bench-{seq}"}}
        )
        self.last_compile_ns = now
    self.previous = seq
    self.count += 1
    if self.count <= self.limit:
      self.receipts.write(json.dumps(self.row, separators=(",", ":")) + "\n")

  def record_error(self, error: Exception, request: dict[str, Any]) -> None:
    """Persist a bounded first-failure sample rather than hiding package rejection."""
    self.error_count += 1
    if self.error_count <= 8:
      with self.receipt_path.with_name("errors-" + self.receipt_path.name).open(
        "a"
      ) as stream:
        stream.write(
          json.dumps(
            {
              "error": f"{type(error).__name__}: {error}",
              "expected_data_sha256": self.expected_data_sha256,
              "input": request.get("data"),
            },
            separators=(",", ":"),
          )
          + "\n"
        )

  def stop(self) -> None:
    self.part.stop()
    self.compiler.stop()
    self.receipts.flush()
    self.receipts.close()
    self.receipt_path.with_suffix(".summary.json").write_text(
      json.dumps(
        {
          "deliveries": self.count,
          "errors": self.error_count,
          "retained_receipts": min(self.count, self.limit),
          "truncated_receipts": max(0, self.count - self.limit),
          "compiled": self.compiled,
          "last_sequence": self.previous,
        }
      )
    )


def main() -> None:
  server = socket.socket(socket.AF_UNIX)
  server.bind(os.environ["ISOS_NODE_SOCKET"])
  server.listen()
  consumer = None
  while True:
    connection, _ = server.accept()
    with connection:
      op = ""
      request: dict[str, Any] = {}
      try:
        parsed = json.loads(connection.makefile("rb").readline(1_048_577))
        if not isinstance(parsed, dict):
          raise TypeError("external node request must be an object")
        request = parsed
        op = request["op"]
        if op == "start":
          consumer = ContextConsumer(request["config"])
        elif op == "input":
          assert consumer is not None
          consumer.input(request["data"]["payload"])
        elif op == "stop":
          assert consumer is not None
          consumer.stop()
        reply = {
          "version": 1,
          "ok": True,
          "ready": True,
          "quiesced": op == "stop",
          "outputs": [],
        }
      except Exception as exc:  # noqa: BLE001 -- external ABI returns failure evidence
        if consumer is not None:
          consumer.record_error(exc, request)
        reply = {"version": 1, "ok": False, "error": f"{type(exc).__name__}: {exc}"}
      connection.sendall(json.dumps(reply).encode() + b"\n")
    if op == "stop":
      break
  server.close()


if __name__ == "__main__":
  main()
