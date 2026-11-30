"""Resolve diagnostic paths and policy at standalone and owner composition roots."""

from __future__ import annotations

import os
import re
import stat
from dataclasses import dataclass
from pathlib import Path

from ei.lib.config import LoggingConfig
from ei.lib.layout import Layout


@dataclass(frozen=True)
class DiagnosticSettings:
  """Explicit sink settings shared by EI owner and runtime diagnostics."""

  stem: str
  level: str
  detail: str
  flow_interval_ms: int
  max_bytes: int
  backups: int

  @property
  def policy(self) -> dict[str, object]:
    return {
      "level": self.level,
      "detail": self.detail,
      "flow_interval_ms": self.flow_interval_ms,
    }


def diagnostic_settings(config: LoggingConfig | None = None) -> DiagnosticSettings:
  """Resolve the manager handoff or standalone EI configuration once at launch."""
  cfg = config or LoggingConfig()
  stem = os.environ.get("EI_LOG_STEM", "ei")
  if not re.fullmatch(r"[a-zA-Z0-9_-]{1,64}", stem):
    raise ValueError("EI_LOG_STEM must be a simple log stem of at most 64 characters")
  level = os.environ.get("ISOS_LOG_LEVEL", cfg.level).lower()
  if level == "warning":
    level = "warn"
  if level not in {"trace", "debug", "info", "warn", "error"}:
    raise ValueError("log level must be trace, debug, info, warn, or error")
  detail = os.environ.get("ISOS_LOG_DETAIL", cfg.detail)
  if detail not in {"minimal", "standard", "verbose"}:
    raise ValueError("log detail must be minimal, standard, or verbose")
  interval = int(os.environ.get("ISOS_LOG_FLOW_INTERVAL_MS", cfg.flow_interval_ms))
  maximum = int(os.environ.get("ISOS_LOG_MAX_BYTES", cfg.max_bytes))
  backups = int(os.environ.get("ISOS_LOG_BACKUPS", cfg.backups))
  if not 100 <= interval <= 60000:
    raise ValueError("log flow_interval_ms must be 100..60000")
  if not 65536 <= maximum <= 100000000:
    raise ValueError("log max_bytes must be 65536..100000000")
  if not 1 <= backups <= 10:
    raise ValueError("log backups must be 1..10")
  return DiagnosticSettings(stem, level, detail, interval, maximum, backups)


def diagnostic_directory(
  layout: Layout | None = None, *, explicit_log_root: bool = False
) -> Path:
  """Resolve one absolute shared log directory without owner subdirectories."""
  override = os.environ.get("ISOS_LOG_DIR")
  if override:
    path = Path(override).expanduser()
    if not path.is_absolute():
      raise ValueError("ISOS_LOG_DIR must be absolute")
    return path.absolute()
  selected = layout or Layout.resolve()
  if explicit_log_root or os.environ.get("ISLAND_LOG"):
    return selected.log
  home = os.environ.get("ISOS_HOME")
  if home:
    root = Path(home).expanduser()
    if not root.is_absolute():
      raise ValueError("ISOS_HOME must be absolute")
    return root.absolute() / "data/log"
  return selected.log / "log"


def prepare_log_files(directory: Path, stem: str = "ei") -> None:
  """Prepare private owner diagnostics, including existing permissive files."""
  if not directory.is_absolute():
    raise ValueError("log directory must be absolute")
  if not re.fullmatch(r"[a-zA-Z0-9_-]{1,64}", stem):
    raise ValueError("invalid log stem")
  if any(path.is_symlink() for path in (directory, *directory.parents)):
    raise ValueError("log directory must not contain symlinks")
  directory.mkdir(parents=True, exist_ok=True, mode=0o700)
  directory.chmod(0o700)
  for name in (f"{stem}.jsonl", f"{stem}.log"):
    fd = os.open(
      directory / name,
      os.O_WRONLY | os.O_CREAT | os.O_APPEND | os.O_NOFOLLOW | os.O_NONBLOCK,
      0o600,
    )
    try:
      info = os.fstat(fd)
      if (
        not stat.S_ISREG(info.st_mode)
        or info.st_nlink != 1
        or info.st_uid != os.geteuid()
      ):
        raise ValueError("log file must be an owner-private regular file")
      os.fchmod(fd, 0o600)
    finally:
      os.close(fd)
