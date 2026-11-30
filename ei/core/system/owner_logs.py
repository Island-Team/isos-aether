"""Bounded reads and append-only diagnostics for the EI owner."""

from __future__ import annotations

import json
import os
from typing import Any

from isos_foundation import FoundationError
from isos_foundation.logging import append_event

from ei.lib.clock import utc_timestamp
from ei.lib.observability.paths import (
  DiagnosticSettings,
  diagnostic_directory,
  diagnostic_settings,
  prepare_log_files,
)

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
