"""Exercise the Mission cell through its real OS sandbox."""

from __future__ import annotations

import os
import subprocess
import threading
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path
from types import SimpleNamespace
from typing import Any

import pytest
from ei.core.system.api import NodeBindings
from ei.lib.node import NodeContext, Runtime, compile_node
from ei.node.mission.decision import runner
from ei.node.mission.decision.mission import Mission
from ei.node.mission.mission import event


@pytest.fixture(scope="module")
def sandbox() -> None:
  try:
    architecture, _ = runner._architecture()
  except ValueError:
    pytest.skip("Mission Python does not support this host architecture")
  libseccomp = Path("/lib") / architecture / "libseccomp.so.2"
  if not all(path.is_file() for path in (runner._BWRAP, runner._PYTHON, libseccomp)):
    pytest.skip("Mission Python sandbox host dependencies are unavailable")
  probe = subprocess.run(
    [
      str(runner._BWRAP),
      "--unshare-all",
      "--unshare-user",
      "--disable-userns",
      "--ro-bind",
      "/usr",
      "/usr",
      "--symlink",
      "usr/lib",
      "/lib",
      "--symlink",
      "usr/lib64",
      "/lib64",
      "--",
      "/usr/bin/true",
    ],
    check=False,
    capture_output=True,
    timeout=5,
  )
  if probe.returncode:
    pytest.skip("This host does not permit Bubblewrap namespaces")
  runner.check_sandbox()


def test_python_cell_runs_functions_and_shows_multiple_outputs(sandbox: None) -> None:
  source = """\
from math import sqrt

task_id = set_task("measure", "Check distances")
replace_mission("# Keep exploring\\n")

def make_actions():
    for count in [1, 4]:
        display(sqrt(count))
    return control_primary__inspect({"count": count})

def main():
    print("Preparing a step")
    action = make_actions()
    append_step(task_id, "before", action)
    replace_step(task_id, "before", action)
    remove_step(task_id, "before")
    finish_task(task_id, "checked")
    action["arguments"]["count"] = 50
    return {"purpose": context["purpose"]}
"""
  cell = runner.run_cell(
    source,
    {"purpose": "Observe"},
    ["control_primary__inspect"],
    threading.Event(),
  )
  action = {"callable": "control_primary__inspect", "arguments": {"count": 4}}
  assert cell == {
    "edits": [
      {"op": "set_task", "id": "measure", "text": "Check distances"},
      {"op": "replace_mission", "markdown": "# Keep exploring\n"},
      {
        "op": "append_step",
        "task_id": "measure",
        "step_id": "before",
        "actions": [action],
      },
      {
        "op": "replace_step",
        "task_id": "measure",
        "step_id": "before",
        "actions": [action],
      },
      {"op": "remove_step", "task_id": "measure", "step_id": "before"},
      {"op": "finish_task", "task_id": "measure", "result": "checked"},
    ],
    "outputs": ["Preparing a step", 1, 2, {"purpose": "Observe"}],
    "error": None,
  }


def test_error_discards_edits_and_next_cell_has_fresh_globals(sandbox: None) -> None:
  source = """\
set_task("measure", "Check distances")
display("ready")
marker = 2
def main():
    return 1 / 0
"""
  value = runner.run_cell(source, {}, [], threading.Event())
  assert value["edits"] == []
  assert value["outputs"] == ["ready"]
  assert value["error"] == "ZeroDivisionError at line 5: division by zero"
  subsequent = runner.run_cell(
    'display("marker" in globals())', {}, [], threading.Event()
  )
  assert subsequent["outputs"] == [False]
  assert subsequent["error"] is None
  syntax = runner.run_cell("def main(:", {}, [], threading.Event())
  assert syntax["error"] is not None and syntax["error"].startswith(
    "SyntaxError at line 1"
  )


def _mission_output(result: dict[str, Any], *, wait_for: str = "cell") -> dict:
  received = threading.Event()
  outputs = {}

  def emit(output: dict) -> None:
    outputs[output["port"]] = output["payload"]
    if output["port"] == wait_for:
      received.set()

  instance = {"settings": {}}
  runtime = Runtime(
    Mission,
    compile_node(Mission),
    NodeContext(instance, "run", "revision"),
    emit,
  )
  assert isinstance(runtime.node, Mission)
  runtime.bind_owner(
    NodeBindings(
      SimpleNamespace(mission_profile={"profile_raw": {"controls": []}}),
      runtime,
      "ei/mission/decision/mission",
    )
  )
  runtime.start()
  try:
    runtime.input(
      {
        "port": "turn",
        "payload": event(
          "turn",
          {
            "request_id": "request",
            "operator": True,
            "context": {"mission_digest": "digest"},
          },
        ),
      }
    )
    runtime.input(
      {
        "port": "result",
        "payload": {
          "request_id": "request",
          "run_id": "run",
          "revision": "revision",
          "model": "fixture",
          **result,
        },
      }
    )
    assert received.wait(timeout=5)
  finally:
    runtime.stop()
  return outputs


@pytest.mark.parametrize(
  ("prefix", "suffix", "accepted"),
  [
    ("", "", True),
    ("```python\n", "\n```", True),
    ("\n~~~Py\r\n", "\r\n~~~\n", True),
    ("Here is the answer:\n```python\n", "\n```", False),
    ("Here is the answer:\n", "", False),
    ("```python\n", "\n```\nAn explanation.", False),
    ("```python\n", "\n```\n```python\npass\n```", False),
    ("```isos-python\n", "\n```", True),
    (
      'Analysis: I could call set_task("decoy", "Do not run").\n```isos-python\n',
      "\n```",
      True,
    ),
    ("<think>Assess the evidence.</think>\r\n~~~isos-python\r\n", "\r\n~~~", True),
    ("```isos-python\n", "\n```\nFurther text.", False),
    ("```python\npass\n```\n```isos-python\n", "\n```", False),
    ("```isos-python\n", "\n```\n```isos-python\npass\n```", False),
    ("```isos-python\n", "", False),
  ],
)
def test_mission_selects_explicit_final_cell_or_standalone_python(
  sandbox: None, prefix: str, suffix: str, accepted: bool
) -> None:
  source = 'set_task("check", "Check state")\ndisplay("Ready")'
  output = _mission_output(
    {
      "status": "completed",
      "finish_reason": "stop",
      "text": prefix + source + suffix,
    },
  )
  cell = output["cell"]["data"]
  if accepted:
    assert cell["error"] is None
    assert cell["edits"] == [{"op": "set_task", "id": "check", "text": "Check state"}]
    assert cell["outputs"] == ["Ready"]
    assert "speech" not in output
  else:
    assert cell["error"].startswith("SyntaxError")
    assert cell["edits"] == []
    assert cell["outputs"] == []
    assert "speech" not in output


def test_mission_reports_provider_status_without_running_output() -> None:
  output = _mission_output(
    {
      "status": "failed",
      "error_code": "backend_http_error",
      "http_status": 400,
      "text": "provider details",
    }
  )
  assert output["cell"]["data"] == {
    "edits": [],
    "outputs": [],
    "error": "Model inference did not return Python (failed, backend_http_error, HTTP 400).",
    "request_id": "request",
    "mission_digest": "digest",
  }
  assert "speech" not in output


def test_isolation_hides_host_state_and_denies_child_processes(
  sandbox: None, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
  marker = tmp_path / "operator.txt"
  marker.write_text("operator state")
  monkeypatch.setenv("MISSION_TEST_PRIVATE", "operator state")
  with marker.open() as owner_file:
    fd = owner_file.fileno()
    os.set_inheritable(fd, True)
    source = """\
import os
import posix
try:
    open(context["operator_path"])
except FileNotFoundError:
    display("host file hidden")
try:
    os.fstat(context["descriptor"])
except OSError:
    display("owner descriptor closed")
try:
    open("/cell-created", "w")
except OSError:
    display("filesystem read-only")
try:
    posix.fork()
except PermissionError:
    display("process creation denied")
display(os.environ.get("MISSION_TEST_PRIVATE"))
display(os.path.exists("/proc/self"))
"""
    reply = runner.run_cell(
      source,
      {"operator_path": str(marker), "descriptor": fd},
      [],
      threading.Event(),
    )
  assert reply == {
    "edits": [],
    "outputs": [
      "host file hidden",
      "owner descriptor closed",
      "filesystem read-only",
      "process creation denied",
      None,
      False,
    ],
    "error": None,
  }


def test_time_and_byte_budgets_discard_pending_edits(sandbox: None) -> None:
  stopped = threading.Event()
  timeout = runner.run_cell("while True: pass", {}, [], stopped, timeout_seconds=0.15)
  assert timeout == {"edits": [], "outputs": [], "error": "Mission Python timed out"}
  overflow = runner.run_cell(
    f'set_task("a", "b")\ndisplay("A" * {runner.MAX_RESULT_BYTES})', {}, [], stopped
  )
  assert overflow["error"] is not None and "byte budget" in overflow["error"]
  assert overflow["edits"] == []
  oversized = runner.run_cell(" " * runner.MAX_INPUT_BYTES, {}, [], stopped)
  assert oversized == {
    "edits": [],
    "outputs": [],
    "error": "Mission Python input exceeds its byte budget",
  }


def test_stop_reaps_the_sandbox(sandbox: None, monkeypatch: pytest.MonkeyPatch) -> None:
  stopped = threading.Event()
  started = threading.Event()
  children: list[subprocess.Popen[bytes]] = []
  popen = subprocess.Popen

  def track(*args: Any, **kwargs: Any) -> subprocess.Popen[bytes]:
    child = popen(*args, **kwargs)
    children.append(child)
    started.set()
    return child

  monkeypatch.setattr(runner.subprocess, "Popen", track)
  with ThreadPoolExecutor(max_workers=1) as pool:
    future = pool.submit(runner.run_cell, "while True: pass", {}, [], stopped)
    assert started.wait(timeout=2)
    stopped.set()
    assert future.result(timeout=2) == {
      "edits": [],
      "outputs": [],
      "error": "Mission Python stopped",
    }
  assert len(children) == 1 and children[0].poll() is not None


def test_missing_sandbox_fails_closed(monkeypatch: pytest.MonkeyPatch) -> None:
  monkeypatch.setattr(runner, "_BWRAP", Path("/nonexistent/bwrap"))
  assert runner.run_cell("display('should not run')", {}, [], threading.Event()) == {
    "edits": [],
    "outputs": [],
    "error": "Mission Python sandbox unavailable",
  }
  with pytest.raises(ValueError, match="Mission Python sandbox unavailable"):
    runner.check_sandbox()


def test_cell_runtime_binding(
  sandbox: None, tmp_path: Path, monkeypatch: pytest.MonkeyPatch
) -> None:
  import json
  import sys

  binding = tmp_path / "binding.json"
  monkeypatch.setattr(runner, "_BINDING", binding)
  identity = runner._identity()
  assert identity["interpreter"] == str(Path(sys.executable).resolve())
  binding.write_text(json.dumps(identity))
  runner.check_sandbox()
  identity["version"] = "stale"
  binding.write_text(json.dumps(identity))
  with pytest.raises(ValueError, match="binding changed"):
    runner.check_sandbox()


def test_cell_mounts_exclude_environment() -> None:
  architecture, loader = runner._architecture()
  paths = runner._mounts(Path("/lib") / architecture, Path(loader))
  assert (runner._PYTHON, runner._CELL_PYTHON) in paths
  assert all(
    "site-packages" not in source.parts and source != runner._STDLIB
    for source, _ in paths
  )


def test_skill_calls_only_propose_catalog_operations(sandbox: None) -> None:
  source = (
    'search_skills("check")\nlist_skills()\n'
    'load_skill("inspect")\nunload_skill("inspect")'
  )
  result = runner.run_cell(source, {"skill_tools": True}, [], threading.Event())
  assert result == {
    "error": None,
    "outputs": [],
    "edits": [
      {"op": "search_skills", "query": "check"},
      {"op": "list_skills"},
      {"op": "load_skill", "name": "inspect"},
      {"op": "unload_skill", "name": "inspect"},
    ],
  }
  assert runner.run_cell(source, {}, [], threading.Event())["error"]
