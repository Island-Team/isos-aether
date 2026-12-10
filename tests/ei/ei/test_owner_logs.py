"""Owner diagnostics preserve operational INFO events and absolute paths."""

import json

import pytest
from ei.core.system.owner_logs import _read_core_logs, diagnostic_directory
from ei.lib.config import LoggingConfig
from ei.lib.layout import Layout
from ei.lib.observability.paths import diagnostic_settings, prepare_log_files


def test_log_directory_honors_selected_home_and_explicit_override(
  tmp_path, monkeypatch
):
  monkeypatch.delenv("ISOS_LOG_DIR", raising=False)
  monkeypatch.setenv("ISOS_HOME", str(tmp_path / "selected"))
  assert diagnostic_directory() == tmp_path / "selected/data/log"
  monkeypatch.setenv("ISOS_LOG_DIR", str(tmp_path / "override"))
  assert diagnostic_directory() == tmp_path / "override"


@pytest.mark.parametrize("key", ["ISOS_LOG_DIR", "ISOS_HOME"])
def test_log_directory_rejects_relative_roots(key, monkeypatch):
  monkeypatch.delenv("ISOS_LOG_DIR", raising=False)
  monkeypatch.setenv(key, "nested/data")
  with pytest.raises(ValueError, match="must be absolute"):
    diagnostic_directory()


def test_source_layout_fallback_does_not_use_working_directory(tmp_path, monkeypatch):
  monkeypatch.delenv("ISOS_LOG_DIR", raising=False)
  monkeypatch.delenv("ISOS_HOME", raising=False)
  layout = Layout.resolve(mode="portable", prefix=tmp_path / "installation", environ={})
  monkeypatch.chdir(tmp_path)
  assert diagnostic_directory(layout) == tmp_path / "installation/data/log"


def test_owner_log_projection_keeps_operational_info_and_skips_debug(
  tmp_path, monkeypatch
):
  monkeypatch.setenv("ISOS_LOG_DIR", str(tmp_path))
  records = [
    {"level": "info", "event_code": "ei_ready", "message": "EI ready"},
    {"level": "info", "message": "inference recovered"},
    {"level": "debug", "message": "internal detail"},
    {"level": "warning", "message": "retry required"},
    {"level": "info", "message": "flow summary", "fields": {"log_kind": "flow"}},
  ]
  path = tmp_path / "ei.jsonl"
  path.write_text("".join(json.dumps(record) + "\n" for record in records))
  page = _read_core_logs(0)
  assert page["entries"] == [records[0], records[1], records[3]]
  assert _read_core_logs(page["next_cursor"])["entries"] == []


def test_explicit_layout_log_root_precedes_selected_home(tmp_path, monkeypatch):
  monkeypatch.delenv("ISOS_LOG_DIR", raising=False)
  monkeypatch.setenv("ISOS_HOME", str(tmp_path / "selected"))
  layout = Layout.resolve(
    mode="portable", prefix=tmp_path / "installation", log=tmp_path / "logs", environ={}
  )
  assert diagnostic_directory(layout, explicit_log_root=True) == tmp_path / "logs"


def test_managed_diagnostic_policy_overrides_standalone_config(monkeypatch):
  monkeypatch.setenv("ISOS_LOG_LEVEL", "debug")
  monkeypatch.setenv("ISOS_LOG_DETAIL", "verbose")
  monkeypatch.setenv("ISOS_LOG_FLOW_INTERVAL_MS", "2000")
  monkeypatch.setenv("ISOS_LOG_MAX_BYTES", "131072")
  monkeypatch.setenv("ISOS_LOG_BACKUPS", "2")
  monkeypatch.setenv("EI_LOG_STEM", "ei-custom")
  settings = diagnostic_settings(LoggingConfig(level="WARNING"))
  assert settings.policy == {
    "level": "debug",
    "detail": "verbose",
    "flow_interval_ms": 2000,
  }
  assert (settings.stem, settings.max_bytes, settings.backups) == (
    "ei-custom",
    131072,
    2,
  )


@pytest.mark.parametrize(
  "key,value",
  [
    ("ISOS_LOG_DETAIL", "everything"),
    ("ISOS_LOG_FLOW_INTERVAL_MS", "0"),
    ("ISOS_LOG_MAX_BYTES", "1"),
    ("ISOS_LOG_BACKUPS", "11"),
    ("EI_LOG_STEM", "../ei"),
  ],
)
def test_diagnostic_policy_rejects_invalid_handoff(key, value, monkeypatch):
  monkeypatch.setenv(key, value)
  with pytest.raises(ValueError):
    diagnostic_settings()


def test_owner_log_projection_uses_selected_stem(tmp_path, monkeypatch):
  monkeypatch.setenv("ISOS_LOG_DIR", str(tmp_path))
  monkeypatch.setenv("EI_LOG_STEM", "ei-custom")
  (tmp_path / "ei-custom.jsonl").write_text('{"level":"error","message":"failed"}\n')
  assert _read_core_logs(0)["entries"] == [{"level": "error", "message": "failed"}]


@pytest.mark.parametrize("kind", ["symlink", "hardlink", "fifo"])
def test_log_preparation_rejects_unsafe_destinations(tmp_path, kind):
  import os

  target = tmp_path / "ei.jsonl"
  original = tmp_path / "outside"
  original.write_text("preserve")
  if kind == "symlink":
    target.symlink_to(original)
  elif kind == "hardlink":
    os.link(original, target)
  else:
    os.mkfifo(target)
  with pytest.raises((OSError, ValueError)):
    prepare_log_files(tmp_path)
  assert original.read_text() == "preserve"
