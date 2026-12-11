"""The EI core writes one safe local JSONL diagnostic stream."""

from __future__ import annotations

import json
import logging
from pathlib import Path

import pytest
from ei.lib.config import LoggingConfig
from ei.lib.observability import logging as logger_mod
from ei.lib.observability.context import set_run_context
from ei.lib.observability.logging import bind_log_context, configure_logging, get_logger
from pydantic import ValidationError


@pytest.fixture()
def log_dir(tmp_path: Path):
  root = logging.getLogger()
  saved_handlers, saved_level = root.handlers[:], root.level
  logger_mod._configured = False
  logger_mod._console_handler = None
  cfg = LoggingConfig()
  cfg = cfg.model_copy(
    update={"console": cfg.console.model_copy(update={"enabled": False})}
  )
  configure_logging(tmp_path / "log", cfg)
  yield tmp_path / "log"
  for handler in root.handlers[:]:
    handler.close()
    root.removeHandler(handler)
  root.handlers, root.level = saved_handlers, saved_level
  logger_mod._configured = False
  set_run_context(None)


def _events(path: Path) -> list[dict[str, object]]:
  return [json.loads(line) for line in (path / "ei.jsonl").read_text().splitlines()]


def test_unknown_logging_fields_are_rejected() -> None:
  with pytest.raises(ValidationError):
    LoggingConfig.model_validate({"unexpected": True})


@pytest.mark.parametrize(
  "legacy",
  [
    {"files": {"enabled": True}},
    {"replay": {"enabled": True}},
    {"replay_max_bytes": 33554432},
    {"replay_backup_count": 5},
    {"console": {"overwrite": False}},
  ],
)
def test_removed_logging_settings_are_rejected(legacy: dict[str, object]) -> None:
  with pytest.raises(ValidationError):
    LoggingConfig.model_validate(legacy)


def test_removed_logging_arguments_are_rejected(tmp_path: Path) -> None:
  for name in ("replay_dir", "files_dir"):
    with pytest.raises(TypeError):
      configure_logging(tmp_path, LoggingConfig(), **{name: tmp_path})  # type: ignore[arg-type]


def test_one_core_jsonl_has_common_envelope_and_context(log_dir: Path) -> None:
  with bind_log_context(mission_id="mission-1"):
    get_logger("ei.core.test").warning("health_probe", detail="ready")
  event = _events(log_dir)[0]
  assert {"timestamp", "level", "source", "message"} <= event.keys()
  assert event["level"] == "warn"
  assert event["source"] == "ei.core.test.py@aether-v0.2.2"
  assert event["message"] == "health probe"
  assert event["fields"]["detail"] == "ready"
  assert event["fields"]["mission_id"] == "mission-1"
  readable = (log_dir / "ei.log").read_text(encoding="utf-8").splitlines()
  assert len(readable) == 1
  assert readable[0].startswith("ei.core.test.py@IsOS-aether-v0.2.2[WARN][")
  assert "health probe" in readable[0]
  assert "detail=" not in readable[0]
  assert not (log_dir / "events.jsonl").exists()
  assert not (log_dir / "main.log").exists()
  assert not (log_dir.parent / "state" / "ei.jsonl").exists()


def test_sensitive_values_are_redacted_before_local_write(log_dir: Path) -> None:
  get_logger("ei.main").info(
    "provider_request", prompt="private prompt", api_key="private key", detail="safe"
  )
  event = _events(log_dir)[0]
  assert event["fields"]["prompt"] == "<excluded>"
  assert event["fields"]["api_key"] == "<redacted>"
  assert event["fields"]["detail"] == "safe"
  readable = (log_dir / "ei.log").read_text(encoding="utf-8")
  assert "private prompt" not in readable
  assert "private key" not in readable


def test_third_party_record_uses_same_jsonl(log_dir: Path) -> None:
  logging.getLogger("websockets.server").info("listening on %s", "unix:///tmp/eos.sock")
  event = _events(log_dir)[0]
  assert event["source"].startswith("ei.websockets.server.py@")


def test_default_diagnostic_level_omits_debug_in_both_sinks(log_dir: Path) -> None:
  get_logger("ei.core.test").debug("internal_detail", count=2)
  get_logger("ei.core.test").info("worker_ready", count=2)
  human = (log_dir / "ei.log").read_text()
  assert "worker ready" in human
  assert "internal detail" not in human
  assert "internal_detail" not in (log_dir / "ei.jsonl").read_text()
  assert (log_dir.stat().st_mode & 0o777) == 0o700
  assert ((log_dir / "ei.log").stat().st_mode & 0o777) == 0o600
  assert ((log_dir / "ei.jsonl").stat().st_mode & 0o777) == 0o600


def test_bootstrap_error_uses_private_unified_logs(tmp_path: Path) -> None:
  from ei.core.system.launch import _write_bootstrap_error

  path = tmp_path / "log" / "ei.jsonl"
  try:
    raise RuntimeError("bootstrap failed")
  except RuntimeError:
    _write_bootstrap_error(path)
  event = json.loads(path.read_text().splitlines()[0])
  assert event["event_code"] == "ei_start_failed"
  assert "cause" in event["fields"]
  assert "]: EI startup failed" in path.with_suffix(".log").read_text()
  assert (path.stat().st_mode & 0o777) == 0o600
  assert (path.with_suffix(".log").stat().st_mode & 0o777) == 0o600


def test_native_policy_samples_flow_and_keeps_it_out_of_readable_logs(
  tmp_path: Path,
) -> None:
  from ei.lib.observability.paths import DiagnosticSettings

  settings = DiagnosticSettings("ei", "debug", "standard", 1000, 8388608, 5)
  handler = logger_mod._CoreFileHandler(tmp_path, settings)
  record = {
    "timestamp": "2026-11-29T10:00:00.000Z",
    "level": "info",
    "source": "ei.test.py@aether-v0.2.2",
    "event_code": "resource_read",
    "message": "Resource read",
    "fields": {"log_kind": "flow", "stream_id": "camera"},
  }
  handler.setFormatter(logging.Formatter(json.dumps(record), validate=False))
  for index in range(20):
    handler.emit(
      logging.LogRecord(
        "ei.test",
        logging.INFO,
        __file__,
        1,
        {
          "event": "resource_read",
          "log_kind": "flow",
          "stream_id": "camera",
          "sequence": index,
        },
        (),
        None,
      )
    )
  records = _events(tmp_path)
  assert len(records) == 1
  assert records[0]["fields"]["log_kind"] == "flow"
  assert not (tmp_path / "ei.log").exists()
  handler.close()


@pytest.mark.parametrize("console_level,shows_debug", [(None, True), ("INFO", False)])
def test_console_inherits_debug_floor_unless_explicitly_overridden(
  tmp_path: Path, monkeypatch, console_level: str | None, shows_debug: bool
) -> None:
  import io
  import sys

  root = logging.getLogger()
  saved_handlers, saved_level = root.handlers[:], root.level
  saved_configured = logger_mod._configured
  saved_console = logger_mod._console_handler
  saved_console_level = logger_mod._console_config_level
  stream = io.StringIO()
  monkeypatch.setattr(sys, "stderr", stream)
  monkeypatch.setattr(logger_mod, "_CONSOLE_COLOR", False)
  for key in ("ISOS_LOG_LEVEL", "ISOS_LOG_DETAIL"):
    monkeypatch.delenv(key, raising=False)
  logger_mod._configured = False
  try:
    cfg = LoggingConfig.model_validate(
      {
        "level": "DEBUG",
        "console": {} if console_level is None else {"level": console_level},
      }
    )
    configure_logging(tmp_path / "logs", cfg)
    logger_mod.restore_console_level()
    get_logger("ei.test").debug("runtime_debug")
    assert ("[DEBUG]" in stream.getvalue()) is shows_debug
    assert "[DEBUG]" in (tmp_path / "logs/ei.log").read_text()
  finally:
    for handler in root.handlers[:]:
      if handler not in saved_handlers:
        handler.close()
    root.handlers, root.level = saved_handlers, saved_level
    logger_mod._configured = saved_configured
    logger_mod._console_handler = saved_console
    logger_mod._console_config_level = saved_console_level
