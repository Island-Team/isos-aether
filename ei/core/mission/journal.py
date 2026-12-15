"""Durable EI context history and exact, operator-editable Mission Markdown."""

from __future__ import annotations

import fcntl
import hashlib
import json
import os
import sqlite3
import stat
import threading
import uuid
import zlib
from pathlib import Path
from typing import Any

_MISSION_FILE_BYTES = 1024 * 1024  # Applied EI configuration file capacity.
_DEFAULT_HISTORY_BYTES = 65536  # Default EI node payload capacity.
_TASK_SUMMARY_FIELDS = (
  "id",
  "task_id",
  "name",
  "title",
  "goal",
  "description",
  "status",
  "outcome",
  "success",
  "result",
  "message",
  "error",
  "summary",
  "finished_at",
)


class MissionMemoryError(RuntimeError):
  """The EI context journal or Mission document is unavailable."""


class MissionConflictError(MissionMemoryError):
  """The Mission document changed before the requested update."""


def _encode(value: Any) -> bytes:
  return json.dumps(
    value, ensure_ascii=False, separators=(",", ":"), allow_nan=False
  ).encode("utf-8")


def _task_summary(record: dict[str, Any]) -> dict[str, Any]:
  summary = {key: record[key] for key in _TASK_SUMMARY_FIELDS if key in record}
  for field in ("steps", "actions"):
    values = record.get(field)
    if isinstance(values, list):
      summary[f"{field}_count"] = len(values)
  return summary


def _stamp(info: os.stat_result) -> tuple[int, ...]:
  return (info.st_dev, info.st_ino, info.st_mtime_ns, info.st_ctime_ns, info.st_size)


def _read_mission(
  path: Path | str, *, directory: int | None = None
) -> tuple[bytes, tuple[int, ...] | None]:
  try:
    fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK, dir_fd=directory)
  except FileNotFoundError:
    return b"", None
  with os.fdopen(fd, "rb") as stream:
    info = os.fstat(fd)
    if not stat.S_ISREG(info.st_mode):
      raise MissionMemoryError("Mission document is not a regular file")
    version = _stamp(info)
    raw = stream.read(_MISSION_FILE_BYTES + 1)
    if _stamp(os.fstat(fd)) != version:
      raise MissionConflictError("Mission document changed during read")
  if len(raw) > _MISSION_FILE_BYTES:
    raise MissionMemoryError("Mission document exceeds the EI configuration byte limit")
  return raw, version


def _open_journal(data_dir: Path) -> sqlite3.Connection:
  data_dir.mkdir(mode=0o700, parents=True, exist_ok=True)
  info = data_dir.lstat()
  if (
    not stat.S_ISDIR(info.st_mode) or info.st_uid != os.getuid() or info.st_mode & 0o077
  ):
    raise MissionMemoryError("EI context history directory is unsafe")
  path = data_dir / "context.sqlite3"
  fd = os.open(path, os.O_RDWR | os.O_CREAT | os.O_NOFOLLOW | os.O_NONBLOCK, 0o600)
  try:
    info = os.fstat(fd)
    if (
      not stat.S_ISREG(info.st_mode)
      or info.st_uid != os.getuid()
      or info.st_mode & 0o077
      or info.st_nlink != 1
    ):
      raise MissionMemoryError("EI context history file is unsafe")
  finally:
    os.close(fd)
  db = sqlite3.connect(path, check_same_thread=False, isolation_level=None)
  try:
    db.execute(
      """CREATE TABLE IF NOT EXISTS events (
        sequence INTEGER PRIMARY KEY,
        kind TEXT NOT NULL,
        body BLOB NOT NULL,
        encoding TEXT NOT NULL,
        summary BLOB
      )"""
    )
  except sqlite3.Error:
    db.close()
    raise
  return db


class MissionMemory:
  """Append context events in commit order and project recent history for EI."""

  def __init__(self, config_file: Path, data_dir: Path) -> None:
    self._config_file = config_file
    self._lock = threading.Lock()
    try:
      self._db: sqlite3.Connection | None = _open_journal(data_dir)
    except (OSError, sqlite3.Error):
      raise MissionMemoryError("Could not open EI context history") from None

  def _connection(self) -> sqlite3.Connection:
    if self._db is None:
      raise MissionMemoryError("EI context history is closed")
    return self._db

  def append(self, kind: str, record: dict[str, Any]) -> int:
    """Persist a complete JSON event and return its sequence, even for repeats."""
    try:
      if not isinstance(kind, str) or not kind or not isinstance(record, dict):
        raise TypeError
      kind.encode("utf-8")
      raw = _encode(record)
      summary = _encode(_task_summary(record)) if kind == "task_finished" else None
    except (TypeError, ValueError, RecursionError):
      raise MissionMemoryError("EI context event must be a named JSON object") from None
    if summary is not None:
      body, encoding = zlib.compress(raw), "zlib+json"
    else:
      body, encoding = raw, "json"
    with self._lock:
      try:
        inserted = self._connection().execute(
          "INSERT INTO events (kind, body, encoding, summary) VALUES (?, ?, ?, ?)",
          (kind, body, encoding, summary),
        )
      except sqlite3.Error:
        raise MissionMemoryError("Could not save EI context history") from None
      assert inserted.lastrowid is not None
      return inserted.lastrowid

  def _history(self, budget: int) -> list[dict[str, Any]]:
    history = []
    if budget < 2:
      return history
    remaining = budget - 2  # Array delimiters.
    cursor = self._connection().execute(
      """SELECT sequence, kind,
          CASE WHEN length(coalesce(summary, body)) <= ?
               THEN coalesce(summary, body) END
        FROM events ORDER BY sequence DESC""",
      (remaining,),
    )
    for sequence, kind, raw in cursor:
      item = {"sequence": sequence, "kind": kind, "omitted": True}
      if raw is not None:
        candidate = {"sequence": sequence, "kind": kind, "record": json.loads(raw)}
        if len(_encode(candidate)) <= budget - 2:
          item = candidate
      size = len(_encode(item)) + bool(history)
      if size > remaining:
        break
      history.append(item)
      remaining -= size
    history.reverse()
    return history

  def read(self, *, history_bytes: int = _DEFAULT_HISTORY_BYTES) -> dict[str, Any]:
    """Return exact Mission text and a byte-bounded oldest-to-newest projection."""
    with self._lock:
      self._connection()
      try:
        raw, _ = _read_mission(self._config_file)
        text = raw.decode("utf-8")
        history = self._history(history_bytes)
      except (OSError, sqlite3.Error, ValueError, RecursionError):
        raise MissionMemoryError("Could not read EI Mission context") from None
    return {
      "mission": text,
      "mission_digest": hashlib.sha256(raw).hexdigest(),
      "history": history,
    }

  def replace_mission(self, expected_digest: str, text: str) -> str:
    """Replace the exact document with an atomically published UTF-8 version."""
    try:
      if not isinstance(text, str):
        raise TypeError
      raw = text.encode("utf-8")
    except (TypeError, UnicodeError):
      raise MissionMemoryError("Mission document must be valid UTF-8") from None
    if len(raw) > _MISSION_FILE_BYTES:
      raise MissionMemoryError(
        "Mission document exceeds the EI configuration byte limit"
      )
    with self._lock:
      self._connection()
      try:
        return self._replace_document(expected_digest, raw)
      except OSError:
        raise MissionMemoryError("Could not replace the Mission document") from None

  def _replace_document(self, expected_digest: str, raw: bytes) -> str:
    parent = self._config_file.parent
    name = self._config_file.name
    digest = hashlib.sha256(raw).hexdigest()
    directory = os.open(parent, os.O_RDONLY | os.O_DIRECTORY | os.O_NOFOLLOW)
    try:
      # Serialize EI writers sharing a configuration directory, even across
      # deployments. External editors are fenced by the final version check.
      fcntl.flock(directory, fcntl.LOCK_EX)
      current, version = _read_mission(name, directory=directory)
      if hashlib.sha256(current).hexdigest() != expected_digest:
        raise MissionConflictError("Mission document changed before replacement")
      if current == raw and version is not None:
        return digest
      temporary = f".{name}.{uuid.uuid4().hex}.tmp"
      fd = os.open(
        temporary,
        os.O_WRONLY | os.O_CREAT | os.O_EXCL | os.O_NOFOLLOW,
        0o600,
        dir_fd=directory,
      )
      try:
        with os.fdopen(fd, "wb") as stream:
          stream.write(raw)
          stream.flush()
          os.fsync(fd)
        if _read_mission(name, directory=directory) != (current, version):
          raise MissionConflictError("Mission document changed before replacement")
        if version is None:
          try:
            os.link(temporary, name, src_dir_fd=directory, dst_dir_fd=directory)
          except FileExistsError:
            raise MissionConflictError(
              "Mission document changed before replacement"
            ) from None
        else:
          os.replace(temporary, name, src_dir_fd=directory, dst_dir_fd=directory)
      finally:
        try:
          os.unlink(temporary, dir_fd=directory)
        except FileNotFoundError:
          pass
      os.fsync(directory)
    finally:
      os.close(directory)
    return digest

  def close(self) -> None:
    with self._lock:
      if self._db is not None:
        self._db.close()
        self._db = None
