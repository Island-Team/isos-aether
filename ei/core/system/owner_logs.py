"""Bounded reads and append-only diagnostics for the EI owner."""

from __future__ import annotations

import json
import os
import queue
import threading
from typing import TYPE_CHECKING, Any

from isos_foundation import FoundationError
from isos_foundation.logging import append_event

from ei.lib.clock import utc_timestamp
from ei.lib.observability.paths import (
  DiagnosticSettings,
  diagnostic_directory,
  diagnostic_settings,
  prepare_log_files,
)

if TYPE_CHECKING:
  from ei.lib.node.diagnostics import NodeLogSink

MAX_LOG_PAGE_BYTES = 64 * 1024
_settings: DiagnosticSettings | None = None


def configure_owner_logging() -> None:
  """Validate the owner diagnostic handoff before opening the owner socket."""
  global _settings
  _settings = diagnostic_settings()
  prepare_log_files(diagnostic_directory(), _settings.stem)


def _core_log(level: str, message: str, **fields: object) -> None:
  """Append local owner diagnostics for the bounded owner log-page interface."""
  try:
    _write_core_log(level, message, **fields)
  except (FoundationError, OSError, ValueError):
    # A failed diagnostic write must not turn a completed owner action into
    # an ambiguous transport error.
    pass


def _write_core_log(level: str, message: str, **fields: object) -> None:
  directory = diagnostic_directory()
  settings = _settings or diagnostic_settings()
  prepare_log_files(directory, settings.stem)
  record = {
    "timestamp": utc_timestamp(),
    "level": level,
    "source": "ei.owner_service.py@aether-v0.2.3",
    "message": message,
    "event_code": "ei_owner_diagnostic",
    **fields,
  }
  append_event(
    directory,
    settings.stem,
    record,
    max_bytes=settings.max_bytes,
    backups=settings.backups,
    policy=settings.policy,
  )


def _read_core_logs(after: int) -> dict[str, Any]:
  directory = diagnostic_directory()
  path = directory / f"{(_settings or diagnostic_settings()).stem}.jsonl"
  if not path.is_file():
    return {"schema_version": 1, "core": "ei", "next_cursor": 0, "entries": []}
  with path.open("rb") as stream:
    length = stream.seek(0, os.SEEK_END)
    start = after if after <= length else 0
    stream.seek(start)
    page = stream.read(MAX_LOG_PAGE_BYTES)
  complete = page.rfind(b"\n") + 1
  entries: list[dict[str, Any]] = []
  for line in page[:complete].splitlines():
    try:
      record = json.loads(line)
    except (UnicodeError, json.JSONDecodeError):
      continue
    if not isinstance(record, dict):
      continue
    level = record.get("level")
    fields = record.get("fields")
    kind = fields.get("log_kind") if isinstance(fields, dict) else None
    if kind not in ("flow", "detail") and level in {
      "info",
      "warning",
      "warn",
      "error",
      "critical",
    }:
      entries.append(record)
  return {
    "schema_version": 1,
    "core": "ei",
    "next_cursor": start + complete,
    "entries": entries,
  }


class NodeLogWriter:
  """Best-effort owner file writes isolated from node execution."""

  def __init__(self) -> None:
    self._directory = diagnostic_directory()
    self._settings = _settings or diagnostic_settings()
    self._records: queue.Queue[dict[str, object]] = queue.Queue(maxsize=1024)
    self._closing = threading.Event()
    self._thread = threading.Thread(
      target=self._write, name="ei-node-logs", daemon=True
    )
    self._thread.start()

  def bind(self, path: str, run_id: str) -> NodeLogSink:
    core, layer, group, node = path.split("/")
    node_path = f"/cores/{core}/layers/{layer}/groups/{group}/nodes/{node}"

    def submit(
      level: str, event_code: str, message: str, fields: dict[str, object]
    ) -> None:
      if not self._closing.is_set():
        try:
          self._records.put_nowait(
            {
              "timestamp": utc_timestamp(),
              "level": level,
              "source": "ei.node.runtime@aether-v0.2.3",
              "event_code": event_code,
              "message": message,
              "run_id": run_id,
              "node_path": node_path,
              "fields": fields,
            }
          )
        except queue.Full:
          return

    return submit

  def _write(self) -> None:
    while not self._closing.is_set() or not self._records.empty():
      try:
        record = self._records.get(timeout=0.1)
      except queue.Empty:
        continue
      try:
        append_event(
          self._directory,
          self._settings.stem,
          record,
          max_bytes=self._settings.max_bytes,
          backups=self._settings.backups,
          policy=self._settings.policy,
        )
      except (FoundationError, OSError, ValueError, TypeError, OverflowError):
        continue

  def close(self) -> None:
    self._closing.set()
    self._thread.join(timeout=1)
