"""The installed-style EI reader exposes durable Mission history without a live owner."""

import json
import sqlite3
import subprocess
from pathlib import Path

from ei.core.mission.journal import MissionMemory

_LAUNCHER = Path(__file__).resolve().parents[3] / "ei" / "bin" / "ei"


def _fetch(root: Path, *flags: str) -> dict:
  reply = subprocess.run(
    [
      str(_LAUNCHER),
      "mission-monitor",
      "--deployment",
      "demo",
      "--config",
      str(root / "mission.md"),
      "--data",
      str(root / "history"),
      *flags,
    ],
    capture_output=True,
    check=True,
    timeout=10,
  )
  return json.loads(reply.stdout)


def test_live_markdown_is_read_only_before_first_launch(tmp_path: Path) -> None:
  (tmp_path / "mission.md").write_bytes(b"# Lift the box\r\n")
  snapshot = _fetch(tmp_path)
  assert snapshot["mission"]["text"] == "# Lift the box\r\n"
  assert snapshot["runs"] == []
  assert snapshot["plan"] is None
  assert not (tmp_path / "history").exists()


def test_stopped_and_archived_history_has_attempts_and_exact_results(
  tmp_path: Path,
) -> None:
  path = tmp_path / "mission.md"
  data = tmp_path / "history"
  memory = MissionMemory(path, data)
  memory.start_run("run-one", "a" * 64, start_fresh=False)
  plan = {"plan": {"tasks": {"inspect": {"instance_id": "task-one"}}}}
  memory.append("plan", plan)
  request = {
    "dispatch_id": "dispatch-one",
    "actions": [{"part_port": "arm"}, {"part_port": "gripper"}],
  }
  memory.append("step", request)
  failure = {"dispatch_id": "dispatch-one", "error": "Timed out"}
  memory.append("step_result", failure)
  finished = {"task_id": "inspect", "result": {"objects": [1, 2]}, "steps": [request]}
  terminal = memory.append("task_finished", finished)
  for number in range(30):
    memory.append("cell", {"request_id": str(number)})
  memory.close(record_stop=True)
  memory = MissionMemory(path, data)
  memory.start_run("run-two", "b" * 64, start_fresh=True)
  memory.close()
  snapshot = _fetch(
    tmp_path,
    "--run-id=run-one",
    "--dispatch-id=dispatch-one",
    f"--sequence={terminal}",
  )
  assert snapshot["plan"]["record"] == plan
  assert [event["record"] for event in snapshot["attempt"]] == [request, failure]
  assert snapshot["detail"]["record"] == finished
  assert snapshot["tasks"][0]["record"]["steps_count"] == 1
  assert snapshot["runs"][0]["epoch"] == snapshot["runs"][1]["epoch"] + 1
  assert snapshot["runs"][1]["stopped_at"]
  assert len(snapshot["history"]) == 25
  older = _fetch(
    tmp_path, "--run-id=run-one", f"--history-before={snapshot['history_before']}"
  )
  assert any(event["kind"] == "step" for event in older["history"])
  assert older["history_before"] is None
  assert _fetch(tmp_path, f"--sequence={terminal}")["detail"] is None


def test_legacy_history_opens_without_migration(tmp_path: Path) -> None:
  directory = tmp_path / "history"
  directory.mkdir(mode=0o700)
  path = directory / "context.sqlite3"
  path.touch(mode=0o600)
  with sqlite3.connect(path) as db:
    db.execute(
      """CREATE TABLE events (
        sequence INTEGER PRIMARY KEY, kind TEXT, body BLOB, encoding TEXT, summary BLOB
      )"""
    )
    db.execute("INSERT INTO events VALUES (1, 'plan', ?, 'json', NULL)", (b"{}",))
  before = path.read_bytes()
  snapshot = _fetch(tmp_path)
  assert snapshot["run_id"] == "legacy"
  assert snapshot["plan"]["sequence"] == 1
  assert path.read_bytes() == before
