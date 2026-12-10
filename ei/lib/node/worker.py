"""Synchronous SDK adapter for the existing external-node v1 request/reply ABI.

That ABI only delivers outputs with an input reply. Queued inputs, timers,
background tasks and publication from start/stop cannot use this adapter.
"""

from __future__ import annotations

import json
import os
import socket
import time
from pathlib import Path
from typing import Any

from isos_foundation.transport.lines import read_line, set_deadline

from ei.lib.node.definition import CompiledNode
from ei.lib.node.runtime import Runtime
from ei.lib.node.types import NodeContext

MAX_FRAME_BYTES = 1_048_576
EXCHANGE_TIMEOUT_SECONDS = 5
LOG_BUDGET = 8192


def validate_worker_node(compiled: CompiledNode) -> None:
  if compiled.graph_error is not None:
    raise ValueError(compiled.graph_error)
  if any(port.owner_only for port in compiled.inputs.values()):
    raise ValueError(
      "external worker cannot preserve owner-only input admission; use the local owner runtime"
    )
  if compiled.signature["endpoints"]:
    raise ValueError(
      "external worker v1 cannot execute correlated endpoints; use the EI owner runtime"
    )
  if compiled.timers or any(
    port.delivery != "direct" for port in compiled.inputs.values()
  ):
    raise ValueError(
      "external worker supports direct synchronous inputs only; timers/queue/latest require the local owner runtime"
    )


class Worker:
  """One run-fenced runtime with bounded transactional reply outputs."""

  def __init__(self, compiled: CompiledNode, run_id: str, revision: str) -> None:
    validate_worker_node(compiled)
    self.compiled, self.run_id, self.revision = compiled, run_id, revision
    self.runtime: Runtime | None = None
    self.started = False
    self.quiesced = False
    self._in_input = False
    self._outputs: list[dict[str, Any]] = []
    self._output_bytes = 0
    self._logs: list[dict[str, object]] = []
    self._log_bytes = 0

  def _emit(self, value: dict[str, Any]) -> None:
    if not self._in_input:
      raise RuntimeError(
        "external worker can publish only during a direct input callback"
      )
    size = len(json.dumps(value, separators=(",", ":"), allow_nan=False).encode())
    if self._output_bytes + size + 1 > MAX_FRAME_BYTES - LOG_BUDGET - 1024:
      raise ValueError("external worker response exceeds its byte budget")
    self._output_bytes += size + 1
    self._outputs.append(value)

  def _log(
    self, level: str, event_code: str, message: str, fields: dict[str, object]
  ) -> None:
    # The external owner already records these lifecycle transitions.
    if event_code in {"node_starting", "node_ready", "node_stopped"}:
      return
    record = {
      "level": level,
      "event_code": event_code,
      "message": message,
      "fields": fields,
    }
    size = len(json.dumps(record, separators=(",", ":"), allow_nan=False).encode()) + 1
    if len(self._logs) < 16 and self._log_bytes + size <= LOG_BUDGET:
      self._logs.append(record)
      self._log_bytes += size

  def take_logs(self) -> list[dict[str, object]]:
    logs, self._logs = self._logs, []
    self._log_bytes = 0
    return logs

  def exchange(self, request: Any) -> dict[str, Any]:
    if (
      not isinstance(request, dict)
      or type(request.get("version")) is not int
      or request["version"] != 1
    ):
      raise ValueError("invalid_request")
    operation = request.get("op")
    reply: dict[str, Any] = {
      "version": 1,
      "ok": True,
      "ready": False,
      "quiesced": False,
      "outputs": [],
    }
    if operation == "start":
      if self.started or self.quiesced:
        raise ValueError("already_started_or_stopped")
      config = request.get("config")
      if (
        not isinstance(config, dict)
        or config.get("run_id") != self.run_id
        or config.get("revision") != self.revision
      ):
        raise ValueError("run_identity_mismatch")
      instance = config.get("instance")
      if (
        not isinstance(instance, dict) or instance.get("node_type") != self.compiled.id
      ):
        raise ValueError("node_identity_mismatch")
      self.started = True
      self.runtime = Runtime(
        self.compiled.cls,
        self.compiled,
        NodeContext(instance, self.run_id, self.revision, self._log),
        self._emit,
        allow_background=False,
      )
      self.runtime.start()
    elif operation == "input":
      if self.runtime is None or not self.runtime.ready():
        raise ValueError("node_not_ready")
      self._in_input = True
      self._outputs = []
      self._output_bytes = 0
      try:
        data = request.get("data")
        if not isinstance(data, dict):
          raise TypeError("invalid_input")
        self.runtime.input(data)
        reply["outputs"] = self._outputs
      finally:
        self._in_input = False
        self._outputs = []
        self._output_bytes = 0
    elif operation == "health":
      pass
    elif operation == "stop":
      self.stop()
      reply["quiesced"] = True
    else:
      raise ValueError("invalid_operation")
    reply["ready"] = self.runtime is not None and self.runtime.ready()
    return reply

  def stop(self) -> None:
    if self.runtime is not None and not self.quiesced:
      self.runtime.stop()
    self.quiesced = True


def serve(compiled: CompiledNode) -> None:
  """Bind only the explicit private socket; preserve any existing socket path."""
  validate_worker_node(compiled)
  path = Path(os.environ.get("ISOS_NODE_SOCKET", ""))
  run_id, revision = (
    os.environ.get("ISOS_RUN_ID", ""),
    os.environ.get("ISOS_REVISION", ""),
  )
  if (
    not path.is_absolute() or len(os.fsencode(path)) > 102 or not run_id or not revision
  ):
    raise ValueError(
      "worker requires absolute ISOS_NODE_SOCKET and explicit ISOS_RUN_ID/ISOS_REVISION"
    )
  worker = Worker(compiled, run_id, revision)
  inode = None
  try:
    with socket.socket(socket.AF_UNIX) as listener:
      listener.bind(str(path))
      inode = path.stat().st_ino
      path.chmod(0o600)
      listener.listen(8)
      while True:
        connection, _ = listener.accept()
        operation = None
        with connection:
          try:
            request = json.loads(
              read_line(
                connection, MAX_FRAME_BYTES, time.monotonic() + EXCHANGE_TIMEOUT_SECONDS
              )
            )
            if (
              isinstance(request, dict)
              and type(request.get("version")) is int
              and request["version"] == 1
            ):
              operation = request.get("op")
            reply = worker.exchange(request)
          except Exception:  # noqa: BLE001 -- bounded ABI rejection never echoes payload/error secrets
            reply = {
              "version": 1,
              "ok": False,
              "ready": worker.runtime is not None and worker.runtime.ready(),
              "quiesced": False,
              "outputs": [],
              "error": "node_request_rejected",
            }
          if logs := worker.take_logs():
            reply["logs"] = logs
          encoded = (
            json.dumps(reply, separators=(",", ":"), allow_nan=False).encode() + b"\n"
          )
          if len(encoded) > MAX_FRAME_BYTES:
            raise RuntimeError("external worker response budget invariant failed")
          try:
            set_deadline(connection, time.monotonic() + EXCHANGE_TIMEOUT_SECONDS)
            connection.sendall(encoded)
          except (OSError, TimeoutError):
            # A disconnected supervisor cannot receive late/replayed output.
            pass
        if operation == "stop" and reply["quiesced"]:
          break
  finally:
    try:
      worker.stop()
    finally:
      if inode is not None:
        try:
          if path.stat().st_ino == inode:
            path.unlink()
        except FileNotFoundError:
          pass
