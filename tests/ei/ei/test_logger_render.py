"""Human-sink renderers in ei.lib.observability.logging — one event is always one line."""

from __future__ import annotations

import logging

from ei.lib.observability import logging as logger_mod


def _event_dict() -> dict:
  return {
    "event": "first_context_snapshot",
    "level": "info",
    "logger": "ei.core.cognition.context",
    "timestamp": "2026-08-18T10:00:00Z",
    "prompt": "Preamble.\nno data received\nno map data received",
    "observation_ids": [],
  }


def test_readable_renderer_excludes_multiline_prompt() -> None:
  rendered = logger_mod._render_diagnostic_text(None, None, _event_dict())
  lines = rendered.splitlines()
  assert len(lines) == 1
  assert "prompt=" not in rendered
  assert "Preamble" not in rendered
  assert rendered.startswith(
    "ei.core.cognition.context.py@IsOS-aether-v0.2.2[INFO][2026-08-18T10:00:00Z]: first context snapshot"
  )


def test_render_console_excludes_multiline_prompt() -> None:
  rendered = logger_mod._render_console(None, None, _event_dict())
  assert len(rendered.splitlines()) == 1
  assert "prompt=" not in rendered
  assert "no data received" not in rendered


def test_render_console_colors_warning_and_error(monkeypatch) -> None:
  monkeypatch.setattr(logger_mod, "_CONSOLE_COLOR", True)
  warning = logger_mod._render_console(
    None, None, {"event": "warn", "level": "warning", "logger": "x", "timestamp": "-"}
  )
  error = logger_mod._render_console(
    None, None, {"event": "err", "level": "error", "logger": "x", "timestamp": "-"}
  )
  assert "\x1b[33m[WARN]\x1b[0m" in warning
  assert "[WARN]" in warning
  assert "\x1b[31m[ERROR]\x1b[0m" in error
  assert "[ERROR]" in error
  assert "\x1b[" not in warning.split(": ", 1)[1]


def test_readable_renderer_normalizes_crlf_and_cr() -> None:
  event = {"event": "e", "level": "info", "logger": "ei.core", "timestamp": "-"}
  event["text"] = "a\r\nb\rc"
  rendered = logger_mod._render_diagnostic_text(None, None, event)
  assert "\r" not in rendered
  assert "text=" not in rendered


def _record(message: dict) -> logging.LogRecord:
  return logging.LogRecord(
    "ei.core.cognition.model.binding", logging.INFO, __file__, 1, message, (), None
  )


def test_repeat_suppressor_keeps_distinct_event_payloads() -> None:
  suppressor = logger_mod._RepeatSuppressor(60.0)
  first = _record(
    {"event": "model_completion", "prompt_tokens": 100, "timestamp": "t1"}
  )
  same = _record({"event": "model_completion", "prompt_tokens": 100, "timestamp": "t2"})
  changed = _record(
    {"event": "model_completion", "prompt_tokens": 101, "timestamp": "t3"}
  )

  assert suppressor.filter(first) is True
  assert suppressor.filter(same) is False
  assert suppressor.filter(changed) is True


def test_repeat_suppressor_ignores_poll_sequence_and_raw_json() -> None:
  suppressor = logger_mod._RepeatSuppressor(60.0)
  first = _record(
    {
      "event": "stream_frame",
      "backend": "sandbox",
      "uri": "scene/state",
      "kind": "scene",
      "bytes": 1000,
      "payload_sequence": 7,
      "sequence": 1,
      "json": '{"timestamp":"t1"}',
    }
  )
  unchanged_poll = _record(
    {
      **first.msg,
      "sequence": 2,
      "json": '{"timestamp":"t2"}',
    }
  )
  changed_payload = _record({**first.msg, "payload_sequence": 8, "sequence": 3})

  assert suppressor.filter(first) is True
  assert suppressor.filter(unchanged_poll) is False
  assert suppressor.filter(changed_payload) is True


def test_console_only_colors_severity_and_uses_blue_for_debug(monkeypatch) -> None:
  monkeypatch.setattr(logger_mod, "_CONSOLE_COLOR", True)
  rendered = logger_mod._render_console(
    None,
    None,
    {"event": "diagnostic", "level": "debug", "logger": "ei.test", "timestamp": "-"},
  )
  assert "\x1b[34m[DEBUG]\x1b[0m" in rendered
  assert rendered.startswith("ei.test.py@IsOS-aether-v0.2.2")
  assert "\x1b[" not in rendered.split(": ", 1)[1]


def test_console_omits_flow_details_but_keeps_status_warnings() -> None:
  selector = logger_mod._OperationalFilter()
  assert not selector.filter(_record({"event": "resource_read", "log_kind": "flow"}))
  assert selector.filter(_record({"event": "connection_lost"}))
