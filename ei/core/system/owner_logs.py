"""Bounded reads and append-only diagnostics for the EI owner."""

from __future__ import annotations

import json
import os
import queue
import threading
import time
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
    "source": "ei.owner_service.py@aether-v0.2.2",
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
              "source": "ei.node.runtime@aether-v0.2.2",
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
      stem = self._settings.stem
      if record["event_code"] == "port_rate_sample":
        stem = f"port-rate-{stem}"
      try:
        append_event(
          self._directory,
          stem,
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


class PortRateRecorder:
  """Count accepted port traffic and sample it outside the data path."""

  def __init__(self) -> None:
    self._initial = int(os.environ.get("ISOS_PORT_RATE_INITIAL_SECONDS", "1"))
    self._maximum = int(os.environ.get("ISOS_PORT_RATE_MAX_SECONDS", "30"))
    self._half_life = int(os.environ.get("ISOS_PORT_RATE_HALF_LIFE_SECONDS", "15"))
    if not (
      1 <= self._initial <= self._maximum <= 3600 and 1 <= self._half_life <= 3600
    ):
      raise ValueError("invalid global port rate configuration")
    self._started = time.monotonic()
    self._sinks: dict[str, NodeLogSink] = {}
    self._counts: dict[tuple[str, str, str], int] = {}
    self._lock = threading.Lock()
    self._closing = threading.Event()
    self._thread: threading.Thread | None = None

  def register(self, path: str, spec: dict[str, Any], sink: NodeLogSink) -> None:
    self._sinks[path] = sink
    with self._lock:
      for direction in ("input", "output"):
        for port in spec.get(f"{direction}s", ()):
          self._counts[path, direction, port["name"]] = 0

  def observe(self, path: str, direction: str, port: str) -> None:
    key = (path, direction, port)
    with self._lock:
      if key in self._counts:
        self._counts[key] += 1

  def start(self) -> None:
    if self._counts:
      self._thread = threading.Thread(
        target=self._sample, name="ei-port-rates", daemon=True
      )
      self._thread.start()

  def close(self) -> None:
    self._closing.set()
    if self._thread is not None:
      self._thread.join(timeout=1)

  def _sample(self) -> None:
    previous = self._started
    previous_rates: dict[tuple[str, str, str], float] = {}
    interval = float(self._initial)
    while not self._closing.wait(interval):
      with self._lock:
        now = time.monotonic()
        counts = self._counts.copy()
        for key in counts:
          self._counts[key] = 0
      window = now - previous
      previous = now
      for (path, direction, port), count in counts.items():
        key = (path, direction, port)
        rate = count / window
        prior = previous_rates.get(key)
        stability = None
        if prior is not None:
          peak = max(rate, prior)
          stability = min(rate, prior) / peak if peak else 1.0
        previous_rates[key] = rate
        self._sinks[path](
          "info",
          "port_rate_sample",
          "Runtime port rate",
          {
            "port": port,
            "direction": direction,
            "rate_hz": rate,
            "count": count,
            "window_seconds": window,
            "log_kind": "measurement",
            "stability": stability,
          },
        )
      base_frequency = 1 / self._maximum
      frequency = base_frequency + (1 / self._initial - base_frequency) * 2 ** (
        -(now - self._started) / self._half_life
      )
      interval = 1 / frequency
