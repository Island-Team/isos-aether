"""EI context history survives owner restart without losing exact Mission text."""

import json
import os
import sqlite3
import zlib
from concurrent.futures import ThreadPoolExecutor
from hashlib import sha256
from pathlib import Path
from threading import Event
from types import SimpleNamespace

import pytest

from ei.core.mission.journal import (
  MissionConflictError,
  MissionMemory,
  MissionMemoryError,
)
from ei.lib.node import NodeContext, Runtime, compile_node
from ei.node.mission.memory.history import Memory
from ei.node.mission.mission import event


def test_live_mission_keeps_exact_bytes_and_fences_an_editor(tmp_path: Path) -> None:
  config = tmp_path / "mission.md"
  memory = MissionMemory(config, tmp_path / "data")
  empty = sha256(b"").hexdigest()
  assert memory.read() == {"mission": "", "mission_digest": empty, "history": []}

  original = "# 任务\r\n\r\nInspect the room.  \n"
  digest = memory.replace_mission(empty, original)
  assert config.read_bytes() == original.encode()
  assert memory.read()["mission"] == original

  edited = b"# Operator edit\n"
  config.write_bytes(edited)
  with pytest.raises(MissionConflictError, match="changed before replacement"):
    memory.replace_mission(digest, "A stale model update")
  assert config.read_bytes() == edited
  assert memory.read()["mission_digest"] == sha256(edited).hexdigest()
  memory.close()


def test_editor_change_during_update_survives(
  tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
  config = tmp_path / "mission.md"
  config.write_bytes(b"Initial text")
  memory = MissionMemory(config, tmp_path / "data")
  fsync = os.fsync

  def edit_after_sync(fd: int) -> None:
    fsync(fd)
    config.write_bytes(b"New edit")

  monkeypatch.setattr(os, "fsync", edit_after_sync)
  with pytest.raises(MissionConflictError, match="changed before replacement"):
    memory.replace_mission(memory.read()["mission_digest"], "Stale proposal")
  assert config.read_bytes() == b"New edit"
  assert not list(tmp_path.glob(".mission.md.*.tmp"))
  memory.close()


def test_restart_preserves_commit_order_and_compacts_finished_work(
  tmp_path: Path,
) -> None:
  config, data = tmp_path / "mission.md", tmp_path / "data"
  memory = MissionMemory(config, data)
  memory.replace_mission(memory.read()["mission_digest"], "Inspect")
  assert memory.append("task_pending", {"task_id": "t1"}) == 1
  result = {
    "task_id": "t1",
    "title": "Inspect the room",
    "status": "succeeded",
    "result": "All stations labeled",
    "steps": [{"detail": "full step evidence " * 256}],
  }
  assert memory.append("task_finished", result) == 2
  memory.close()
  memory.close()
  with pytest.raises(MissionMemoryError, match="closed"):
    memory.read()

  reopened = MissionMemory(config, data)
  snapshot = reopened.read()
  assert snapshot["mission"] == "Inspect"
  assert snapshot["history"] == [
    {"sequence": 1, "kind": "task_pending", "record": {"task_id": "t1"}},
    {
      "sequence": 2,
      "kind": "task_finished",
      "record": {
        "task_id": "t1",
        "title": "Inspect the room",
        "status": "succeeded",
        "result": "All stations labeled",
        "steps_count": 1,
      },
    },
  ]
  assert reopened.append("task_pending", {"task_id": "t1"}) == 3
  reopened.close()

  with sqlite3.connect(data / "context.sqlite3") as db:
    body, encoding = db.execute(
      "SELECT body, encoding FROM events WHERE sequence = 2"
    ).fetchone()
  assert encoding == "zlib+json"
  assert json.loads(zlib.decompress(body)) == result


def test_projection_limits_bytes_without_dropping_archived_events(
  tmp_path: Path,
) -> None:
  memory = MissionMemory(tmp_path / "mission.md", tmp_path / "data")
  memory.append("step", {"status": "done"})
  oversized = "😀" * 300
  memory.append("observation", {"text": oversized})
  memory.append("step", {"status": "working"})
  budget = 140
  projection = memory.read(history_bytes=budget)["history"]
  assert (
    len(json.dumps(projection, ensure_ascii=False, separators=(",", ":")).encode())
    <= budget
  )
  assert projection == [
    {"sequence": 2, "kind": "observation", "omitted": True},
    {"sequence": 3, "kind": "step", "record": {"status": "working"}},
  ]
  assert memory.read()["history"][1]["record"] == {"text": oversized}
  memory.close()


def test_two_writers_share_order_and_fence_mission_changes(tmp_path: Path) -> None:
  config, data = tmp_path / "mission.md", tmp_path / "data"
  first, second = MissionMemory(config, data), MissionMemory(config, data)
  expected = first.read()["mission_digest"]

  def edit(memory: MissionMemory, value: str) -> str:
    try:
      memory.replace_mission(expected, value)
    except MissionConflictError:
      return "conflict"
    return value

  with ThreadPoolExecutor(max_workers=4) as pool:
    first_edit = pool.submit(edit, first, "First")
    second_edit = pool.submit(edit, second, "Second")
    outcome = [first_edit.result(), second_edit.result()]
    assert outcome.count("conflict") == 1
    assert config.read_text() in outcome
    events = [
      pool.submit((first if index % 2 else second).append, "result", {"index": index})
      for index in range(16)
    ]
    assert sorted(event.result() for event in events) == list(range(1, 17))
  projection = second.read()["history"]
  assert [row["sequence"] for row in projection] == list(range(1, 17))
  assert sorted(row["record"]["index"] for row in projection) == list(range(16))
  first.close()
  second.close()


def test_unsafe_or_invalid_input_uses_path_free_diagnostics(tmp_path: Path) -> None:
  config = tmp_path / "mission.md"
  memory = MissionMemory(config, tmp_path / "data")
  target = tmp_path / "private"
  target.write_text("private content")
  config.symlink_to(target)
  with pytest.raises(MissionMemoryError, match="^Could not read EI Mission context$"):
    memory.read()
  with pytest.raises(
    MissionMemoryError, match="^Could not replace the Mission document$"
  ):
    memory.replace_mission(sha256(b"").hexdigest(), "replacement")
  assert target.read_text() == "private content"
  with pytest.raises(MissionMemoryError, match="must be a named JSON object"):
    memory.append("result", {"invalid": float("nan")})
  memory.close()


def test_run_epochs_preserve_archives_and_capture_mission_changes(
  tmp_path: Path,
) -> None:
  config, data = tmp_path / "mission.md", tmp_path / "data"
  config.write_bytes(b"# Initial\r\n")
  with_existing = MissionMemory(config, data)
  with_existing.append("plan", {"current_task": "old"})
  with_existing.close()

  retained = MissionMemory(config, data)
  retained.start_run("run-1", "revision-1", start_fresh=False)
  assert retained.observe_mission()
  assert not retained.observe_mission()
  assert retained.read()["history"][0]["record"] == {"current_task": "old"}
  config.write_text("# Operator edit\n")
  assert retained.observe_mission()
  digest = retained.read()["mission_digest"]
  retained.replace_mission(digest, "# Python edit\n")
  assert not retained.observe_mission()
  retained.close(record_stop=True)

  fresh = MissionMemory(config, data)
  fresh.start_run("run-2", "revision-2", start_fresh=True)
  snapshot = fresh.read()
  assert snapshot["mission"] == "# Python edit\n"
  assert [entry["kind"] for entry in snapshot["history"]] == ["mission"]
  assert fresh.read(history_bytes=0)["history"] == []
  fresh.close()

  with sqlite3.connect(data / "context.sqlite3") as db:
    rows = db.execute(
      "SELECT run_id, revision, epoch, kind, body, recorded_at FROM events ORDER BY sequence"
    ).fetchall()
  assert [(row[0], row[1], row[2], row[3]) for row in rows] == [
    (None, None, 0, "plan"),
    ("run-1", "revision-1", 0, "run_started"),
    ("run-1", "revision-1", 0, "mission"),
    ("run-1", "revision-1", 0, "mission"),
    ("run-1", "revision-1", 0, "mission"),
    ("run-1", "revision-1", 0, "run_stopped"),
    ("run-2", "revision-2", 1, "run_started"),
    ("run-2", "revision-2", 1, "mission"),
  ]
  assert [json.loads(row[4])["source"] for row in rows if row[3] == "mission"] == [
    "file",
    "file",
    "python",
    "file",
  ]
  assert all(row[5].endswith("Z") for row in rows)


def test_memory_node_records_operator_edits_and_filters_observations(
  tmp_path: Path,
) -> None:
  config, data = tmp_path / "mission.md", tmp_path / "data"
  config.write_text("# Start")
  edited = Event()
  pending: list[dict] = []

  def emit(output: dict) -> None:
    context = output["payload"]["data"]
    pending.append(context)
    if context["mission"] == "# Edited":
      edited.set()

  instance = {"settings": {"record_observations": False, "model_history_bytes": 0}}
  runtime = Runtime(
    Memory, compile_node(Memory), NodeContext(instance, "run-1", "revision-1"), emit
  )
  bind_owner = getattr(runtime.node, "_bind_owner", None)
  assert callable(bind_owner)
  bind_owner(
    SimpleNamespace(mission_config=config, mission_data=data),
    runtime,
    instance,
    "ei/mission/memory/memory",
  )
  runtime.start()
  try:
    runtime.input(
      {
        "port": "current",
        "payload": event(
          "context",
          {
            "request_id": "request",
            "goal": {"text": "inspect"},
            "observations": {"value": 2},
            "image": {"ref": "frame"},
          },
        ),
      }
    )
    config.write_text("# Edited")
    assert edited.wait(3)
  finally:
    runtime.stop()
  assert pending[-1]["history"] == []
  assert "model_history" not in pending[-1]
  assert "model_goal" not in pending[-1]
  with sqlite3.connect(data / "context.sqlite3") as db:
    records = {
      kind: json.loads(body)
      for kind, body in db.execute("SELECT kind, body FROM events ORDER BY sequence")
    }
  assert records["context"] == {"request_id": "request", "goal": {"text": "inspect"}}
  assert records["mission"]["text"] == "# Edited"
  assert "run_stopped" in records


def test_memory_model_history_retains_findings_across_observations(
  tmp_path: Path,
) -> None:
  config, data = tmp_path / "mission.md", tmp_path / "data"
  config.write_text("# Inspect the workbench")
  archived = MissionMemory(config, data)
  archived.start_run("previous", "revision-1", start_fresh=False)
  archived.append("context", {"goal": {"text": "Find the mug."}})
  for request_id in ("one", "two"):
    archived.append(
      "cell", {"request_id": request_id, "error": "Model inference did not complete."}
    )
  receipt = {
    "task_id": "inspect",
    "step_id": "look",
    "dispatch_id": "raw-dispatch-identity",
    "status": "completed",
    "effect_verified": False,
    "actions": [{"control_id": "arm-0", "command_outcome": "completed"}],
  }
  archived.append("step", {**receipt, "status": "requested"})
  archived.append("step_result", receipt)
  archived.append("step_result", receipt)
  archived.append(
    "cell", {"outputs": [{"payload": "raw-context-data"}, "Mug is on the shelf."]}
  )
  for _ in range(8):
    archived.append("context", {"goal": {}, "observations": {"raw": "x" * 300}})
  archived.close(record_stop=True)

  contexts: list[dict] = []
  instance = {"settings": {"model_history_bytes": 1300}}
  runtime = Runtime(
    Memory,
    compile_node(Memory),
    NodeContext(instance, "run-2", "revision-1"),
    lambda output: contexts.append(output["payload"]["data"]),
  )
  bind_owner = getattr(runtime.node, "_bind_owner", None)
  assert callable(bind_owner)
  bind_owner(
    SimpleNamespace(mission_config=config, mission_data=data),
    runtime,
    instance,
    "ei/mission/memory/memory",
  )
  runtime.start()
  try:
    context = contexts[-1]
    assert context["mission"] == "# Inspect the workbench"
    assert context["model_goal"] == "Find the mug."
    assert context["model_history"].splitlines() == [
      "- Turn error — Model inference did not complete. (×2)",
      "- inspect / look — Dispatcher completed (arm-0). Effect unverified",
      "- Python finding — Mug is on the shelf.",
    ]
    assert {entry["kind"] for entry in context["history"]} == {"context", "mission"}
  finally:
    runtime.stop()
