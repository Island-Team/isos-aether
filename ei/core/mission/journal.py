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

from ei.lib.clock import SYSTEM_CLOCK, Clock, utc_timestamp

_MISSION_FILE_BYTES = 1024 * 1024  # EI configuration file capacity.
_DEFAULT_HISTORY_BYTES = 65536  # Default EI node payload capacity.
JOURNAL_FILENAME = "context.sqlite3"
_TASK_SUMMARY_FIELDS = (
  "id",
  "task_id",
  "instance_id",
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


def journal_path(data_dir: Path, *, create: bool = False) -> Path:
  """Resolve the fixed journal location and check owner-controlled storage."""
  if create:
    data_dir.mkdir(mode=0o700, parents=True, exist_ok=True)
  info = data_dir.lstat()
  if (
    not stat.S_ISDIR(info.st_mode) or info.st_uid != os.getuid() or info.st_mode & 0o077
  ):
    raise MissionMemoryError("EI context history directory is unsafe")
  path = data_dir / JOURNAL_FILENAME
  flags = os.O_RDWR | os.O_CREAT if create else os.O_RDONLY
  fd = os.open(path, flags | os.O_NOFOLLOW | os.O_NONBLOCK, 0o600)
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
  return path


def _open_journal(data_dir: Path) -> sqlite3.Connection:
  path = journal_path(data_dir, create=True)
  db = sqlite3.connect(path, check_same_thread=False, isolation_level=None)
  try:
    db.execute("BEGIN IMMEDIATE")
    db.execute(
      """CREATE TABLE IF NOT EXISTS events (
        sequence INTEGER PRIMARY KEY,
        kind TEXT NOT NULL,
        body BLOB NOT NULL,
        encoding TEXT NOT NULL,
        summary BLOB,
        run_id TEXT,
        revision TEXT,
        recorded_at TEXT,
        epoch INTEGER NOT NULL DEFAULT 0
      )"""
    )
    db.execute("CREATE INDEX IF NOT EXISTS events_epoch ON events (epoch, sequence)")
    db.execute(
      "CREATE INDEX IF NOT EXISTS events_run_kind ON events (run_id, kind, sequence)"
    )
    db.execute("CREATE INDEX IF NOT EXISTS events_kind ON events (kind, sequence)")
    db.execute("COMMIT")
  except sqlite3.Error:
    db.close()
    raise
  return db


class MissionMemory:
  """Append context events in commit order and project recent history for EI."""

  def __init__(
    self, config_file: Path, data_dir: Path, *, clock: Clock = SYSTEM_CLOCK
  ) -> None:
    self._config_file = config_file
    self._clock = clock
    self._lock = threading.Lock()
    self._run_id: str | None = None
    self._revision: str | None = None
    self._epoch = 0
    self._observed_digest: str | None = None
    try:
      self._db: sqlite3.Connection | None = _open_journal(data_dir)
    except (OSError, sqlite3.Error):
      raise MissionMemoryError("Could not open EI context history") from None

  def _connection(self) -> sqlite3.Connection:
    if self._db is None:
      raise MissionMemoryError("EI context history is closed")
    return self._db

  def start_run(self, run_id: str, revision: str, *, start_fresh: bool) -> None:
    """Begin a run, preserving prior journal epochs for operator inspection."""
    with self._lock:
      db = self._connection()
      try:
        db.execute("BEGIN IMMEDIATE")
        latest = db.execute("SELECT max(epoch) FROM events").fetchone()[0]
        existing = db.execute(
          "SELECT epoch FROM events WHERE run_id = ? AND kind = 'run_started'",
          (run_id,),
        ).fetchone()
        self._epoch = (
          existing[0]
          if existing
          else (0 if latest is None else latest + int(start_fresh))
        )
        self._run_id = run_id
        self._revision = revision
        if existing is None:
          self._insert("run_started", b"{}", "json", None)
        db.execute("COMMIT")
      except (sqlite3.Error, MissionMemoryError):
        if db.in_transaction:
          db.execute("ROLLBACK")
        raise MissionMemoryError("Could not begin EI context history") from None

  def _insert(
    self, kind: str, body: bytes, encoding: str, summary: bytes | None
  ) -> int:
    try:
      inserted = self._connection().execute(
        """INSERT INTO events
           (kind, body, encoding, summary, run_id, revision, recorded_at, epoch)
           VALUES (?, ?, ?, ?, ?, ?, ?, ?)""",
        (
          kind,
          body,
          encoding,
          summary,
          self._run_id,
          self._revision,
          utc_timestamp(self._clock),
          self._epoch,
        ),
      )
    except sqlite3.Error:
      raise MissionMemoryError("Could not save EI context history") from None
    assert inserted.lastrowid is not None
    return inserted.lastrowid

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
      return self._insert(kind, body, encoding, summary)

  def _record_mission(self, text: str, digest: str, source: str) -> bool:
    if self._run_id is None or digest == self._observed_digest:
      return False
    body = _encode({"text": text, "digest": digest, "source": source})
    self._insert("mission", body, "json", None)
    self._observed_digest = digest
    return True

  def observe_mission(self) -> bool:
    """Record the live Markdown once per observed revision in this run."""
    with self._lock:
      self._connection()
      try:
        raw, _ = _read_mission(self._config_file)
        return self._record_mission(
          raw.decode("utf-8"), hashlib.sha256(raw).hexdigest(), "file"
        )
      except (OSError, UnicodeError):
        raise MissionMemoryError("Could not read EI Mission context") from None

  def _history(
    self, budget: int, *, kinds: tuple[str, ...] | None = None
  ) -> list[dict[str, Any]]:
    history = []
    if budget < 2:
      return history
    remaining = budget - 2  # Array delimiters.
    selected_kinds = None if kinds is None else json.dumps(kinds)
    cursor = self._connection().execute(
      """SELECT sequence, kind,
          CASE WHEN length(coalesce(summary, body)) <= ?
               THEN coalesce(summary, body) END
        FROM events WHERE epoch = ? AND kind NOT IN ('run_started', 'run_stopped')
          AND (? IS NULL OR kind IN (SELECT value FROM json_each(?)))
        ORDER BY sequence DESC""",
      (remaining, self._epoch, selected_kinds, selected_kinds),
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

  def recent_history(
    self, *, kinds: tuple[str, ...], history_bytes: int
  ) -> list[dict[str, Any]]:
    """Read selected event kinds within the active epoch and existing byte bound."""
    with self._lock:
      try:
        return self._history(history_bytes, kinds=kinds)
      except (sqlite3.Error, ValueError, RecursionError):
        raise MissionMemoryError("Could not read EI Mission context") from None

  def latest_operator_goal(self) -> str:
    """Read the newest operator goal in the active Memory epoch."""
    with self._lock:
      try:
        result = (
          self._connection()
          .execute(
            """SELECT json_extract(CAST(body AS TEXT), '$.goal.text') AS goal
             FROM events
             WHERE epoch = ? AND kind = 'context' AND encoding = 'json'
               AND typeof(goal) = 'text' AND goal != ''
             ORDER BY sequence DESC LIMIT 1""",
            (self._epoch,),
          )
          .fetchone()
        )
      except sqlite3.Error:
        raise MissionMemoryError("Could not read EI Mission context") from None
    return result[0] if result else ""

  def read(self, *, history_bytes: int = _DEFAULT_HISTORY_BYTES) -> dict[str, Any]:
    """Return exact Mission text and a byte-bounded oldest-to-newest projection."""
    with self._lock:
      self._connection()
      try:
        raw, _ = _read_mission(self._config_file)
        text = raw.decode("utf-8")
        digest = hashlib.sha256(raw).hexdigest()
        self._record_mission(text, digest, "file")
        history = self._history(history_bytes)
      except (OSError, sqlite3.Error, ValueError, RecursionError):
        raise MissionMemoryError("Could not read EI Mission context") from None
    return {
      "mission": text,
      "mission_digest": digest,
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
        digest = self._replace_document(expected_digest, raw)
        self._record_mission(text, digest, "python")
        return digest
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

  def close(self, *, record_stop: bool = False) -> None:
    with self._lock:
      if self._db is not None:
        try:
          if record_stop and self._run_id is not None:
            self._insert("run_stopped", b"{}", "json", None)
        finally:
          self._db.close()
          self._db = None
