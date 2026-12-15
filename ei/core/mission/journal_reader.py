"""Read committed Mission records through the installed EI launcher."""

from __future__ import annotations

import argparse
import hashlib
import json
import sqlite3
import sys
import zlib
from contextlib import closing
from pathlib import Path
from typing import Any

from ei.core.mission.journal import (
  MissionMemoryError,
  _read_mission,
  journal_path,
)

_PAGE_SIZE = 25
# Exact event reads are bounded at the file/HTTP boundary independently of
# context projection. This covers one large Markdown revision with JSON escaping.
_MAX_EVENT_BYTES = 6 * 1024 * 1024
_TIMELINE = (
  "run_started",
  "run_stopped",
  "mission",
  "plan",
  "cell",
  "context",
  "observation",
  "step",
  "step_result",
  "task_finished",
  "error",
)


def _decode(raw: bytes, encoding: str) -> dict[str, Any]:
  if encoding == "zlib+json":
    inflater = zlib.decompressobj()
    raw = inflater.decompress(raw, _MAX_EVENT_BYTES + 1)
    if not inflater.eof:
      raise ValueError("Incomplete or oversized Mission journal event")
  if len(raw) > _MAX_EVENT_BYTES:
    raise ValueError("Mission journal event exceeds the reader byte limit")
  value = json.loads(raw)
  if not isinstance(value, dict):
    raise TypeError("Invalid Mission journal event")
  return value


def _preview(value: Any) -> Any:
  if isinstance(value, str):
    return value if len(value) <= 256 else value[:255] + "…"
  if value is None or isinstance(value, (bool, int, float)):
    return value
  return None


def _event(row: sqlite3.Row, *, summary: bool = False) -> dict[str, Any]:
  record = _decode(
    row["summary"] if summary and row["summary"] is not None else row["body"],
    "json" if summary and row["summary"] is not None else row["encoding"],
  )
  if summary:
    record = {
      key: _preview(record[key])
      for key in (
        "id",
        "task_id",
        "instance_id",
        "task_instance_id",
        "dispatch_id",
        "step_id",
        "digest",
        "source",
        "description",
        "status",
        "result",
        "error",
        "message",
        "request_id",
        "steps_count",
      )
      if key in record
    }
  return {
    "sequence": row["sequence"],
    "kind": row["kind"],
    "run_id": row["run_id"],
    "revision": row["revision"],
    "recorded_at": row["recorded_at"],
    "epoch": row["epoch"],
    "record": record,
  }


def _page(
  db: sqlite3.Connection,
  predicate: str,
  args: tuple[Any, ...],
  cursor: int | None,
) -> tuple[list[sqlite3.Row], int | None]:
  if cursor is not None:
    predicate = f"({predicate}) AND sequence < ?"
    args = (*args, cursor)
  rows = db.execute(
    f"SELECT * FROM monitor_events WHERE {predicate} ORDER BY sequence DESC LIMIT ?",
    (*args, _PAGE_SIZE + 1),
  ).fetchall()
  return rows[:_PAGE_SIZE], rows[_PAGE_SIZE - 1]["sequence"] if len(
    rows
  ) > _PAGE_SIZE else None


def _runs(
  db: sqlite3.Connection, revision: str | None, cursor: int | None
) -> tuple[list[dict[str, Any]], int | None]:
  predicate = "kind = 'run_started'"
  args: tuple[Any, ...] = ()
  if revision is not None:
    predicate += " AND revision = ?"
    args = (revision,)
  rows, before = _page(db, predicate, args, cursor)
  result = []
  for row in rows:
    end = db.execute(
      """SELECT recorded_at FROM monitor_events
        WHERE run_id = ? AND kind = 'run_stopped' ORDER BY sequence DESC LIMIT 1""",
      (row["run_id"],),
    ).fetchone()
    result.append(
      {
        "id": row["run_id"],
        "revision": row["revision"],
        "epoch": row["epoch"],
        "started_at": row["recorded_at"],
        "stopped_at": end["recorded_at"] if end else None,
      }
    )
  if (
    before is None
    and revision is None
    and db.execute(
      "SELECT 1 FROM monitor_events WHERE run_id IS NULL LIMIT 1"
    ).fetchone()
  ):
    if len(result) == _PAGE_SIZE:
      return result, rows[-1]["sequence"]
    result.append(
      {
        "id": "legacy",
        "revision": None,
        "epoch": 0,
        "started_at": None,
        "stopped_at": None,
      }
    )
  return result, before


def _read_events(db: sqlite3.Connection, query: argparse.Namespace) -> dict[str, Any]:
  # An UPDATE migration is EI writer-only. A stopped deployment can still
  # inspect the initial journal schema without creating sidecar files.
  columns = {row["name"] for row in db.execute("PRAGMA table_info(events)")}
  projection = (
    "*"
    if "run_id" in columns
    else "*, NULL AS run_id, NULL AS revision, NULL AS recorded_at, 0 AS epoch"
  )
  db.execute(f"CREATE TEMP VIEW monitor_events AS SELECT {projection} FROM main.events")
  db.execute("BEGIN")
  runs, runs_before = _runs(db, query.revision, query.runs_before)
  run_id = query.run_id
  if run_id is None:
    latest = db.execute(
      """SELECT run_id FROM monitor_events WHERE kind = 'run_started'
        AND (? IS NULL OR revision = ?) ORDER BY sequence DESC LIMIT 1""",
      (query.revision, query.revision),
    ).fetchone()
    if latest is not None:
      run_id = latest["run_id"]
    elif any(run["id"] == "legacy" for run in runs):
      run_id = "legacy"
  scope = "0"
  args: tuple[Any, ...] = ()
  if run_id is not None:
    if run_id == "legacy":
      scope = "run_id IS NULL" if query.revision is None else "0"
    else:
      scope, args = "run_id = ?", (run_id,)
      if query.revision is not None:
        scope += " AND revision = ?"
        args = (*args, query.revision)
  plan = db.execute(
    f"SELECT * FROM monitor_events WHERE {scope} AND kind = 'plan' ORDER BY sequence DESC LIMIT 1",
    args,
  ).fetchone()
  tasks, tasks_before = _page(
    db, f"{scope} AND kind = 'task_finished'", args, query.tasks_before
  )
  kinds = ",".join("?" * len(_TIMELINE))
  history, history_before = _page(
    db,
    f"{scope} AND kind IN ({kinds})",
    (*args, *_TIMELINE),
    query.history_before,
  )
  detail = None
  if query.sequence is not None:
    row = db.execute(
      f"SELECT * FROM monitor_events WHERE {scope} AND sequence = ?",
      (*args, query.sequence),
    ).fetchone()
    if row is not None:
      detail = _event(row)
  attempt = []
  if query.dispatch_id is not None:
    rows = db.execute(
      f"""SELECT * FROM monitor_events WHERE {scope} AND kind IN ('step','step_result')
      AND CASE WHEN encoding = 'json' THEN
        json_extract(CAST(body AS TEXT), '$.dispatch_id') = ? ELSE 0 END
      ORDER BY sequence DESC LIMIT 16""",
      (*args, query.dispatch_id),
    ).fetchall()
    attempt = [_event(row) for row in reversed(rows)]
  return {
    "runs": runs,
    "runs_before": runs_before,
    "run_id": run_id,
    "plan": _event(plan) if plan is not None else None,
    "tasks": [_event(row, summary=True) for row in tasks],
    "tasks_before": tasks_before,
    "history": [_event(row, summary=True) for row in history],
    "history_before": history_before,
    "detail": detail,
    "attempt": attempt,
  }


def read_monitor(query: argparse.Namespace) -> dict[str, Any]:
  raw, _ = _read_mission(query.config)
  snapshot: dict[str, Any] = {
    "schema_version": "0.1.0",
    "deployment": query.deployment,
    "mission": {"text": raw.decode("utf-8"), "digest": hashlib.sha256(raw).hexdigest()},
    "runs": [],
    "runs_before": None,
    "run_id": None,
    "plan": None,
    "tasks": [],
    "tasks_before": None,
    "history": [],
    "history_before": None,
    "detail": None,
    "attempt": [],
  }
  try:
    path = journal_path(query.data)
  except FileNotFoundError:
    return snapshot
  with closing(sqlite3.connect(f"{path.as_uri()}?mode=ro", uri=True, timeout=1)) as db:
    db.row_factory = sqlite3.Row
    db.execute("PRAGMA trusted_schema = OFF")
    snapshot.update(_read_events(db, query))
  return snapshot


def main() -> int:
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("--deployment", required=True)
  parser.add_argument("--config", required=True, type=Path)
  parser.add_argument("--data", required=True, type=Path)
  for name in ("run-id", "revision", "dispatch-id"):
    parser.add_argument(f"--{name}")
  for name in ("runs-before", "tasks-before", "history-before", "sequence"):
    parser.add_argument(f"--{name}", type=int)
  try:
    result = read_monitor(parser.parse_args())
    sys.stdout.buffer.write(
      json.dumps(
        result, ensure_ascii=False, separators=(",", ":"), allow_nan=False
      ).encode("utf-8")
    )
  except (
    OSError,
    sqlite3.Error,
    MissionMemoryError,
    ValueError,
    TypeError,
    zlib.error,
    RecursionError,
  ):
    return 1
  return 0


if __name__ == "__main__":
  raise SystemExit(main())
