"""Sanitized EI logging into one local core JSONL file.

The local ``data/log/ei.jsonl`` file is the diagnostic source
read by IsOS. Standalone EI may additionally show lifecycle output on stderr.
Every JSONL line shares timestamp, level, source, and message fields; optional
context is bounded and redacted before it reaches either sink.
"""

from __future__ import annotations

import json
import logging
import os
import re
import sys
import threading
from collections import OrderedDict
from copy import copy
from pathlib import Path

import structlog
from isos_foundation import FoundationError
from isos_foundation.logging import (
  EventStream,
  append_record,
  normalize_event,
  render_event,
  sanitize_text,
  sanitize_value,
)
from structlog.types import EventDict, WrappedLogger

from ei.lib.clock import SYSTEM_CLOCK, Clock, utc_timestamp
from ei.lib.config import LoggingConfig
from ei.lib.observability.context import (
  bind_correlation_id,
  bind_log_context,
  current_context,
  set_run_context,
)
from ei.lib.observability.paths import DiagnosticSettings, diagnostic_settings

__all__ = [
  "bind_correlation_id",
  "bind_log_context",
  "configure_logging",
  "get_logger",
  "log_once",
  "restore_console_level",
  "show_lifecycle_logs",
]

_clock: Clock = SYSTEM_CLOCK
_configured = False
_console_handler: logging.Handler | None = None
# Configured ``[logging.console] level`` — the runtime target that
# :func:`restore_console_level` returns to once the pipeline is ready.
_console_config_level: str = "INFO"
_logged_once: set[str] = set()

_MAX_COLLECTION_ITEMS = 32
_EVENT_CODE = re.compile(r"[a-z][a-z0-9_]{0,63}\Z")


def _inject_log_context(
  logger: WrappedLogger, method: str, event_dict: EventDict
) -> EventDict:
  event_dict.update(current_context())
  return event_dict


def _safe_value(value: object, *, key: str = "", depth: int = 0) -> object:
  """Return a bounded, JSON-safe diagnostic representation of ``value``."""
  return sanitize_value(value, key=key, depth=depth)


def _safe_exception_summary(error: BaseException | None) -> str:
  """Bound and redact an early error before structured logging exists."""
  if error is None:
    return "unknown error"
  message = sanitize_text(str(error), max_bytes=1024)
  return f"{type(error).__name__}: {message}".replace("\r", "\\r").replace("\n", "\\n")


def _sanitize_event(
  logger: WrappedLogger, method: str, event_dict: EventDict
) -> EventDict:
  """Redact secrets and payloads before any configured sink sees an event."""
  try:
    return {
      str(key): value
      if key in ("_record", "_from_structlog")
      else _safe_value(value, key=str(key))
      for key, value in event_dict.items()
    }
  except (FoundationError, ValueError, TypeError) as error:
    raise structlog.DropEvent from error


def _timestamp(logger: WrappedLogger, method: str, event_dict: EventDict) -> EventDict:
  try:
    event_dict["timestamp"] = utc_timestamp(_clock)
  except FoundationError as error:
    # A lost clock cannot fabricate an epoch timestamp or affect owner actions.
    raise structlog.DropEvent from error
  return event_dict


_SHARED_PROCESSORS = [
  structlog.contextvars.merge_contextvars,
  _inject_log_context,
  structlog.processors.add_log_level,
  structlog.stdlib.add_logger_name,
  # Foreign stdlib records must retain _record until add_logger_name and the
  # formatter's remove_processors_meta read it; only user fields are sanitized.
  _sanitize_event,
  _timestamp,
  structlog.processors.StackInfoRenderer(),
  structlog.processors.format_exc_info,
]


# Console colorization switch, resolved once at import: on when stderr is a
# TTY, ``FORCE_COLOR`` forces it on, ``NO_COLOR`` forces it off (the latter
# wins per https://no-color.org).
_CONSOLE_COLOR = ("FORCE_COLOR" in os.environ or sys.stderr.isatty()) and (
  "NO_COLOR" not in os.environ
)


# Console output colorizes only the severity token. Native writers own readable files.


# SGR parameter codes by short name; ``None`` renders plain text.
_SGR_CODES: dict[str, str | None] = {
  "bold": "1",
  "dim": "2",
  "red": "31",
  "green": "32",
  "yellow": "33",
  "blue": "34",
  "magenta": "35",
  "cyan": "36",
}


def _sgr(text: str, style: str) -> str:
  """Wrap ``text`` in an ANSI SGR sequence for ``style`` (no-op off-TTY)."""
  code = _SGR_CODES.get(style)
  return f"\x1b[{code}m{text}\x1b[0m" if code else text


_LEVEL_SGR: dict[str, str] = {
  "DEBUG": "blue",
  "INFO": "green",
  "WARNING": "yellow",
  "ERROR": "red",
  "CRITICAL": "red",
}


def _render_console(logger: WrappedLogger, method: str, event_dict: EventDict) -> str:
  """Color the same operational line only when the terminal supports it."""
  level = str(event_dict.get("level", "info")).upper()
  rendered = _render_diagnostic_text(logger, method, event_dict)
  if not _CONSOLE_COLOR:
    return rendered
  normalized = (
    "WARN" if level == "WARNING" else "ERROR" if level == "CRITICAL" else level
  )
  token = f"[{normalized}]"
  return rendered.replace(token, _sgr(token, _LEVEL_SGR.get(level, "dim")), 1)


_CONSOLE_FORMATTER = structlog.stdlib.ProcessorFormatter(
  foreign_pre_chain=_SHARED_PROCESSORS, processor=_render_console
)


def _render_diagnostic_json(
  logger: WrappedLogger, method: str, event_dict: EventDict
) -> str:
  """Render one bounded local core log record."""
  event = event_dict.get("event")
  code = (
    event if isinstance(event, str) and _EVENT_CODE.fullmatch(event) else "ei_event"
  )
  fields = {
    key: value
    for key, value in list(event_dict.items())[:_MAX_COLLECTION_ITEMS]
    if key
    not in {
      "event",
      "level",
      "logger",
      "timestamp",
      "run_id",
      "correlation_id",
      "exc_info",
      "exception",
      "stack",
      "stack_info",
      "_record",
      "_from_structlog",
    }
  }
  fields["logger"] = _safe_value(event_dict.get("logger", ""), key="logger")
  for key in ("exception", "stack"):
    if value := event_dict.get(key):
      fields[key] = sanitize_text(str(value), max_bytes=4096)
  logger_name = str(event_dict.get("logger", "ei.main"))
  source_path = logger_name.removeprefix("ei.")
  if not source_path or source_path == "ei":
    source_path = "main"
  envelope = {
    "timestamp": event_dict.get("timestamp"),
    "level": "warn"
    if event_dict.get("level") == "warning"
    else "error"
    if event_dict.get("level") in {"critical", "fatal", "exception"}
    else event_dict.get("level"),
    "source": f"ei.{source_path}.py@aether-v0.2.3",
    "event_code": code,
    "message": code.replace("_", " ")
    if code != "ei_event"
    else str(event or "EI event"),
    "run_id": event_dict.get("run_id"),
    "correlation_id": event_dict.get("correlation_id"),
    "fields": fields,
  }
  return json.dumps(
    normalize_event(envelope), ensure_ascii=False, separators=(",", ":")
  )


def _render_diagnostic_text(
  logger: WrappedLogger, method: str, event_dict: EventDict
) -> str:
  """Render the same sanitized record as one readable physical line."""
  return render_event(
    json.loads(_render_diagnostic_json(logger, method, event_dict))
  ).removesuffix("\n")


def _level_value(level: str) -> int:
  return logging.getLevelName(level.upper())


class _RepeatState:
  """One bounded dedup-index entry."""

  def __init__(self, emitted_at: float, record: logging.LogRecord) -> None:
    self.emitted_at = emitted_at
    self.record = copy(record)
    self.suppressed = 0


class _RepeatSuppressor(logging.Filter):
  """Collapse identical repeated events in file sinks into counted lines.

  The full event payload participates in the key, excluding only volatile
  timestamp/correlation fields. Two model completions or primitive calls with the
  same event name but different tokens, arguments, or outcomes therefore stay
  visible. Truly identical polling chatter inside ``window_s`` is suppressed;
  the first occurrence after the window carries ``repeats=N``. The console
  sink is untouched.
  """

  def __init__(self, window_s: float, capacity: int = 4096) -> None:
    super().__init__()
    self._window_s = window_s
    self._capacity = capacity
    self._states: OrderedDict[tuple[str, str, str], _RepeatState] = OrderedDict()
    self._lock = threading.Lock()

  @staticmethod
  def _must_emit(record: logging.LogRecord) -> bool:
    msg = record.msg
    if not isinstance(msg, dict):
      return False
    event = str(msg.get("event", ""))
    status = str(msg.get("status", ""))
    return bool(
      msg.get("audit")
      or msg.get("terminal")
      or status
      in {
        "succeeded",
        "rejected",
        "failed",
        "cancelled",
        "timed_out",
        "outcome_unknown",
      }
      or event.endswith(
        ("_terminal", "_succeeded", "_rejected", "_failed", "_cancelled", "_timed_out")
      )
      or event in {"outcome_unknown", "command_terminal", "primitive_answered"}
    )

  def _event_signature(self, record: logging.LogRecord) -> str:
    """Stable signature for content, not merely the broad event label."""
    msg = record.msg
    if not isinstance(msg, dict):
      return str(msg)
    ignored = {"timestamp", "repeats", "dedup_summary"}
    if msg.get("event") in {"resource_read", "stream_frame"}:
      # Ingress payloads carry their own timestamp and stream sequence. Those
      # values make every poll unique even when nothing meaningful changed,
      # defeating rate limiting. Size and payload sequence still break the
      # suppression window when the resource changes.
      allowed = {
        "event",
        "backend",
        "uri",
        "kind",
        "bytes",
        "payload_sequence",
        "truncated",
        "run_id",
        "correlation_id",
        "mission_id",
        "step_id",
        "command_id",
        "execution_id",
      }
      content = {key: value for key, value in msg.items() if key in allowed}
    else:
      content = {key: value for key, value in msg.items() if key not in ignored}
    return json.dumps(content, sort_keys=True, ensure_ascii=False, default=str)

  def filter(self, record: logging.LogRecord) -> bool:
    if self._must_emit(record):
      return True
    key = (record.name, record.levelname, self._event_signature(record))
    now = _clock.monotonic()
    with self._lock:
      state = self._states.get(key)
      if state is not None and now - state.emitted_at < self._window_s:
        state.suppressed += 1
        self._states.move_to_end(key)
        return False
      suppressed = state.suppressed if state is not None else 0
      self._states[key] = _RepeatState(now, record)
      self._states.move_to_end(key)
      while len(self._states) > self._capacity:
        self._states.popitem(last=False)
    if suppressed and isinstance(record.msg, dict):
      record.msg["repeats"] = suppressed + 1
    return True

  def drain(self) -> list[logging.LogRecord]:
    """Return final counted records for repeats still suppressed at shutdown."""
    summaries: list[logging.LogRecord] = []
    with self._lock:
      for state in self._states.values():
        if not state.suppressed or not isinstance(state.record.msg, dict):
          continue
        record = copy(state.record)
        record.msg = dict(state.record.msg)
        record.msg["repeats"] = state.suppressed + 1
        record.msg["dedup_summary"] = True
        summaries.append(record)
      self._states.clear()
    return summaries


def _flush_dedup_summaries(handler: logging.Handler) -> None:
  """Write final repeat summaries without passing them through dedup again."""
  suppressors = [
    item for item in handler.filters if isinstance(item, _RepeatSuppressor)
  ]
  for suppressor in suppressors:
    handler.removeFilter(suppressor)
    for record in suppressor.drain():
      handler.emit(record)


class _OperationalFilter(logging.Filter):
  """Keep high-frequency flow and data details out of the readable console."""

  def filter(self, record: logging.LogRecord) -> bool:
    return not isinstance(record.msg, dict) or record.msg.get("log_kind") not in {
      "flow",
      "detail",
    }


class _SafeStreamHandler(logging.StreamHandler):
  """Drop failed diagnostic formatting without printing the raw source record."""

  def emit(self, record: logging.LogRecord) -> None:
    try:
      super().emit(record)
    except structlog.DropEvent:
      return

  def handleError(self, record: logging.LogRecord) -> None:
    # StreamHandler's default handler prints the original record on failure.
    return


class _CoreFileHandler(logging.Handler):
  """Forward formatted records to native bounded JSONL/readable file sinks."""

  def __init__(self, directory: Path, settings: DiagnosticSettings) -> None:
    super().__init__()
    self.directory = directory
    self.settings = settings
    self.write_failures = 0

  def emit(self, record: logging.LogRecord) -> None:
    try:
      append_record(
        self.directory,
        self.settings.stem,
        json.loads(self.format(record)),
        max_bytes=self.settings.max_bytes,
        backups=self.settings.backups,
        policy=self.settings.policy,
      )
    except (structlog.DropEvent, FoundationError, OSError, ValueError, TypeError):
      # Never print the original record or turn a diagnostic failure into an
      # owner lifecycle failure. Its contents may include raw provider inputs.
      self.write_failures = min(self.write_failures + 1, 4_294_967_295)

  def close(self) -> None:
    _flush_dedup_summaries(self)
    super().close()


def configure_logging(
  log_dir: Path | str,
  config: LoggingConfig,
  *,
  level: str | None = None,
  run_id: str | None = None,
  managed: bool = False,
  clock: Clock = SYSTEM_CLOCK,
) -> None:
  """Configure structlog and stdlib logging once for the whole process.

  Idempotent: later calls are no-ops so library code can never clobber the
  launch-time configuration.

  Args:
    log_dir: Component diagnostic-log root; created on demand.
    config: Resolved ``[logging]`` section from ``etc/ei/ei.toml``.
    level: Optional override for ``config.level`` (``--log-level``).
  """
  global _configured, _console_handler, _console_config_level, _clock
  if _configured:
    return
  from ei.lib.observability import events as shared_events

  selected_run = run_id or shared_events.select_run_id(False, None)
  if managed and run_id is None:
    raise ValueError("managed logging requires a validated run ID")

  _clock = clock
  cfg = config
  if level is not None:
    cfg = cfg.model_copy(update={"level": level})  # type: ignore[arg-type]
  settings = diagnostic_settings(cfg)

  process_level = (
    "WARNING"
    if settings.level == "warn"
    else "DEBUG"
    if settings.level == "trace"
    else settings.level.upper()
  )

  # Remember the configured console level: it is the runtime target that
  # restore_console_level() returns to after launch/shutdown.
  _console_config_level = cfg.console.level or process_level

  # All EI diagnostics use one local JSONL file for IsOS to read.
  from ei.lib.observability.paths import prepare_log_files

  log_path = Path(log_dir)
  prepare_log_files(log_path, settings.stem)

  root = logging.getLogger()
  root.setLevel(process_level)

  # Third-party transports log their frames at DEBUG; the core file's DEBUG
  # level would otherwise fill ei.jsonl with transport chatter.
  # Raise just those loggers to INFO — the floor the frames are worth.
  for noisy in (
    "httpx",
    "httpcore",
    "websockets",
    "grpc",
    "asyncio",
    "httpx2",
    "httpcore2",
  ):
    logging.getLogger(noisy).setLevel(logging.INFO)

  def _dedup_filter() -> logging.Filter | None:
    # One fresh suppressor per sink: a shared instance would run once per
    # handler per record and double-count the suppressed repeats.
    return (
      _RepeatSuppressor(cfg.dedup_window_s, capacity=cfg.dedup_capacity)
      if cfg.dedup
      else None
    )

  if cfg.console.enabled and not managed:
    console_handler = _SafeStreamHandler(sys.stderr)
    console_handler.setFormatter(_CONSOLE_FORMATTER)
    console_handler.addFilter(_OperationalFilter())
    root.addHandler(console_handler)
    _console_handler = console_handler
    # Start at the launch/shutdown floor (at least INFO) so setup messages are
    # visible regardless of the configured console level; restore_console_level
    # drops to the configured level once the pipeline reports ready.
    show_lifecycle_logs()

  core_handler = _CoreFileHandler(log_path, settings)
  core_handler.setLevel(process_level)
  core_handler.setFormatter(
    structlog.stdlib.ProcessorFormatter(
      foreign_pre_chain=_SHARED_PROCESSORS,
      processor=_render_diagnostic_json,
    )
  )
  dedup = _dedup_filter()
  if dedup is not None:
    core_handler.addFilter(dedup)
  root.addHandler(core_handler)

  structlog.configure(
    processors=[
      *_SHARED_PROCESSORS,
      structlog.stdlib.ProcessorFormatter.wrap_for_formatter,
    ],
    # The stdlib root and handlers own level filtering. Keeping the wrapper
    # unfiltered also lets temporary processor scopes (tests and diagnostics)
    # observe DEBUG events without inheriting an earlier configured floor.
    wrapper_class=structlog.stdlib.BoundLogger,
    logger_factory=structlog.stdlib.LoggerFactory(),
    # Tests and extension processes may replace processors while preserving
    # module-level logger proxies. Keeping those proxies dynamic prevents a
    # previous sink configuration from bypassing capture/redaction processors.
    cache_logger_on_first_use=False,
  )
  set_run_context(selected_run)
  # Closed lifecycle events share the local file. Managed stderr is discarded
  # because native writes, warnings, and tracebacks may contain secrets.
  event_stream = EventStream(
    log_path,
    settings.stem,
    max_bytes=settings.max_bytes,
    backups=settings.backups,
    policy=settings.policy,
  )
  shared_events.configure(
    selected_run,
    stream=event_stream,
    clock=clock,
  )
  if managed:
    null_fd = os.open(os.devnull, os.O_WRONLY)
    try:
      os.dup2(null_fd, 2)
    finally:
      os.close(null_fd)
  _configured = True


def get_logger(name: str) -> structlog.stdlib.BoundLogger:
  """Return a bound logger for ``name``; call after ``configure_logging``."""
  return structlog.get_logger(name)


def log_once(
  logger: structlog.stdlib.BoundLogger,
  level: str,
  event: str,
  *,
  key: str | None = None,
  **kwargs: object,
) -> None:
  """Emit ``event`` at most once per process for a dedupe key.

  The key defaults to ``event`` scoped to the logger name. Pass ``key`` to
  dedupe on a finer grain (e.g. once per HTTP path).
  """
  name = (
    logger._logger_factory_args[0]  # type: ignore[attr-defined]
    if getattr(logger, "_logger_factory_args", None)
    else "?"
  )
  token = f"{name}:{key or event}"
  if token in _logged_once:
    return
  _logged_once.add(token)
  getattr(logger, level)(event, **kwargs)


def _lifecycle_floor_level() -> str:
  """Console level for launch/shutdown: at least INFO, never less verbose.

  An explicit ``[logging.console] level`` of WARNING would hide setup and
  teardown messages; this floors the console to INFO in that case. A DEBUG
  config is left untouched so nothing is raised above what was configured.
  """
  floor = min(_level_value(_console_config_level), _level_value("INFO"))
  return logging.getLevelName(floor)


def restore_console_level() -> None:
  """Drop the stderr threshold back to the configured ``[logging.console] level``.

  Called once the pipeline reports ready, so only the configured verbosity
  reaches the terminal during runtime. Native file sinks are unaffected;
  file detail remains controlled by the shared diagnostic policy.
  """
  if _console_handler is not None:
    _console_handler.setLevel(_console_config_level.upper())


def show_lifecycle_logs() -> None:
  """Lower stderr to the launch/shutdown floor (at least INFO).

  Ensures setup and teardown messages reach the terminal even when the
  configured ``[logging.console] level`` would hide them; never raises the
  threshold (a DEBUG config stays DEBUG).
  """
  if _console_handler is not None:
    _console_handler.setLevel(_lifecycle_floor_level())
