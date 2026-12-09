"""Bounded node diagnostics, routed to the hosting core when it has a sink."""

from __future__ import annotations

import re
import threading
import time
from collections.abc import Callable
from typing import Any

import structlog

from ei.lib.observability.logging import get_logger

NodeLogSink = Callable[[str, str, str, dict[str, object]], None]
_EVENT_CODE = re.compile(r"[a-z][a-z0-9_]{0,63}\Z")
_LEVELS = frozenset({"trace", "debug", "info", "warn", "error"})


class NodeLogger:
  """The developer-facing per-instance logger and host diagnostic adapter."""

  def __init__(
    self,
    node_type: str,
    run_id: str,
    sink: NodeLogSink | None,
    fields: dict[str, object] | None = None,
  ) -> None:
    self._node_type, self._run_id, self._sink = node_type, run_id, sink
    self._fields = fields or {}

  def bind(self, **fields: object) -> NodeLogger:
    return NodeLogger(
      self._node_type, self._run_id, self._sink, {**self._fields, **fields}
    )

  def write(
    self, level: str, event: str, message: str, fields: dict[str, object]
  ) -> None:
    if level not in _LEVELS or not isinstance(event, str):
      return
    if not _EVENT_CODE.fullmatch(event):
      event = "node_diagnostic"
    try:
      from itertools import islice

      details = {
        key[:64]: value[:512] if isinstance(value, str) else value
        for key, value in islice({**self._fields, **fields}.items(), 16)
        if type(value) in (str, bool, int, float) or value is None
      }
      details["node_type"] = self._node_type
      details.pop("run_id", None)
      if self._sink is not None:
        self._sink(level, event, message[:2048], details)
      elif structlog.is_configured():
        get_logger(f"ei.sdk.{self._node_type}").bind(
          run_id=self._run_id, **details
        ).log(10 if level == "trace" else _PYTHON_LEVEL[level], event)
    except Exception:  # noqa: BLE001 -- diagnostics cannot change a node outcome
      return

  def debug(self, event: str, **fields: Any) -> None:
    self._event("debug", event, fields)

  def info(self, event: str, **fields: Any) -> None:
    self._event("info", event, fields)

  def warning(self, event: str, **fields: Any) -> None:
    self._event("warn", event, fields)

  warn = warning

  def error(self, event: str, **fields: Any) -> None:
    self._event("error", event, fields)

  def _event(self, level: str, event: str, fields: dict[str, object]) -> None:
    message = fields.pop("message", None)
    self.write(level, event, message if isinstance(message, str) else event, fields)


_PYTHON_LEVEL = {"debug": 10, "info": 20, "warn": 30, "error": 40}


class NodeMonitor:
  """Track only readiness changes and throttle recurrent callback failures."""

  def __init__(self, logger: NodeLogger) -> None:
    self.logger = logger
    self._guard = threading.Lock()
    self._ready: bool | None = None
    self._last_issue: dict[str, float] = {}
    self._failed: set[str] = set()

  def issue(self, event: str, *, operation: str = "", **fields: object) -> None:
    now = time.monotonic()
    with self._guard:
      last = self._last_issue.get(event, float("-inf"))
      if now - last < 5:
        return
      self._last_issue[event] = now
      if operation:
        self._failed.add(operation)
    self.logger.warning(event, operation=operation or None, **fields)

  def success(self, operation: str) -> None:
    with self._guard:
      if operation not in self._failed:
        return
      self._failed.remove(operation)
    self.logger.info("node_operation_recovered", operation=operation)

  def ready_snapshot(self) -> bool:
    with self._guard:
      return self._ready is True

  def observe_health(self, ready: bool) -> bool:
    with self._guard:
      previous, self._ready = self._ready, ready
    if previous != ready:
      if ready:
        self.logger.info("node_ready" if previous is None else "node_health_recovered")
      else:
        self.logger.warning("node_health_unavailable")
    return ready
