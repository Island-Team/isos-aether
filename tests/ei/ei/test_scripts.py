"""Source-checkout contract and prompt inspection scripts."""

from __future__ import annotations

import json
import os
import shutil
import subprocess
import sys
import threading
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from pathlib import Path
from typing import ClassVar

import pytest

from ei.lib.config import ModelConfig, load_model_bindings
from scripts.ei.generate_eos_proto import _remove_retired_cache


def test_generated_eos_proto_is_current() -> None:
  root = Path(__file__).resolve().parents[3] / "ei"
  generated = root.parent / "data/generated/contracts/ei/python/eos"
  before = {
    path.relative_to(generated).as_posix(): path.read_bytes()
    for path in sorted(generated.rglob("*"))
    if path.is_file() and path.suffix in {".py", ".pyi"}
  }
  result = subprocess.run(
    [sys.executable, str(root.parent / "scripts/ei/generate_eos_proto.py"), "--check"],
    cwd=root,
    check=True,
    capture_output=True,
    text=True,
  )

  assert all(
    "Import robot/primitive.proto is unused." in line
    for line in result.stderr.splitlines()
  )
  assert before == {
    path.relative_to(generated).as_posix(): path.read_bytes()
    for path in sorted(generated.rglob("*"))
    if path.is_file() and path.suffix in {".py", ".pyi"}
  }


def test_retired_bindings_cleanup_keeps_unexpected_files(tmp_path: Path) -> None:
  generated = tmp_path / "prepared"
  (generated / "robot").mkdir(parents=True)
  old = tmp_path / "old"
  cache = old / "robot/__pycache__"
  cache.mkdir(parents=True)
  bytecode = cache / "descriptor_pb2.cpython-312.pyc"
  bytecode.touch()
  unexpected = old / "custom.py"
  unexpected.touch()

  with pytest.raises(RuntimeError, match="unexpected files"):
    _remove_retired_cache(old, generated)
  assert unexpected.is_file()
  assert bytecode.is_file()

  unexpected.unlink()
  _remove_retired_cache(old, generated)
  assert not old.exists()


def test_packaged_decision_models_define_fast_and_reasoning_lanes(tmp_path) -> None:
  root = Path(__file__).resolve().parents[3] / "ei"
  expected = {
    "gemma4-fast": {
      "endpoint": "http://127.0.0.1:18011/v1",
      "model": "Gemma4-26B",
      "api_key_env": "",
      "timeout_seconds": 120,
      "connect_timeout_seconds": 2,
      "max_request_bytes": 16777216,
      "max_response_bytes": 16777216,
      "max_line_bytes": 1048576,
      "context_window_tokens": 262144,
      "max_tokens": 512,
      "reasoning_effort": "none",
      "reasoning_options": ["none"],
    },
    "gemma4-reasoning": {
      "endpoint": "http://127.0.0.1:18011/v1",
      "model": "Gemma4-26B",
      "api_key_env": "",
      "timeout_seconds": 120,
      "connect_timeout_seconds": 2,
      "max_request_bytes": 16777216,
      "max_response_bytes": 16777216,
      "max_line_bytes": 1048576,
      "context_window_tokens": 262144,
      "max_tokens": 8192,
      "reasoning_effort": "high",
      "reasoning_options": ["high"],
    },
  }
  bindings = load_model_bindings(str(tmp_path), defaults=root.parent / "config")
  assert bindings == {
    name: ModelConfig.model_validate(value) for name, value in expected.items()
  }


def test_model_script_calls_selection_from_ei_toml(tmp_path: Path) -> None:
  class Handler(BaseHTTPRequestHandler):
    request: ClassVar[dict[str, object]] = {}

    def do_POST(self) -> None:
      assert self.path == "/v1/chat/completions"
      length = int(self.headers["Content-Length"])
      Handler.request = json.loads(self.rfile.read(length))
      body = json.dumps(
        {
          "model": "Gemma4-26B",
          "choices": [
            {
              "message": {"content": "EI model OK"},
              "finish_reason": "stop",
            }
          ],
          "usage": {
            "prompt_tokens": 5,
            "completion_tokens": 4,
            "total_tokens": 9,
          },
        }
      ).encode()
      self.send_response(200)
      self.send_header("Content-Type", "application/json")
      self.send_header("Content-Length", str(len(body)))
      self.end_headers()
      self.wfile.write(body)

    def log_message(self, _format: str, *_args: object) -> None:
      return

  server = ThreadingHTTPServer(("127.0.0.1", 0), Handler)
  thread = threading.Thread(target=server.serve_forever, daemon=True)
  thread.start()
  root = Path(__file__).resolve().parents[3] / "ei"
  etc = tmp_path / "etc"
  etc.mkdir()
  (etc / "ei.toml").write_text('[model]\nname = "gemma4"\n')
  port = server.server_address[1]
  (etc / "models.toml").write_text(
    "[models.gemma4]\n"
    f'endpoint = "http://127.0.0.1:{port}/v1"\n'
    'model = "Gemma4-26B"\n'
    'api_key_env = ""\n'
  )
  shutil.copy(root.parent / "config/prompt.toml", etc / "prompt.toml")
  with (etc / "ei.toml").open("a") as target:
    target.write((root.parent / "config/ei.toml").read_text())
  shutil.copy(
    root.parent / "tests/ei/fixtures/mission_templates/missions.toml",
    etc / "missions.toml",
  )
  uv = shutil.which("uv")
  assert uv is not None
  clean_path = f"/usr/bin:/bin:{Path(uv).parent}"
  try:
    result = subprocess.run(
      [
        str(root.parent / "scripts/ei/test_model.py"),
        "--etc",
        str(etc),
        "--max-tokens",
        "7",
        "--mission-template",
        "home_living_2026",
        "--json",
      ],
      cwd=tmp_path,
      check=True,
      capture_output=True,
      env={**os.environ, "PATH": clean_path},
      text=True,
      timeout=10,
    )
  finally:
    server.shutdown()
    server.server_close()
    thread.join(timeout=2)

  output = json.loads(result.stdout)
  assert output["binding"] == "gemma4"
  assert output["reply"] == "EI model OK"
  assert Handler.request["model"] == "Gemma4-26B"
  assert Handler.request["max_tokens"] == 7
  messages = Handler.request["messages"]
  assert isinstance(messages, list)
  assert [message["role"] for message in messages] == ["system", "user"]
  assert "Home Living Competition Reference:" not in messages[0]["content"]
  assert (
    'MISSION role=active state=running order="Complete the 2026 home-living'
    in (messages[1]["content"])
  )
  assert (
    "STEP role=future id=owner-1-announce-name state=pending" in messages[1]["content"]
  )
  assert (
    "STEP role=future id=owner-1-announce-behavior state=pending"
    in messages[1]["content"]
  )


def test_print_prompt_renders_all_lanes_offline_from_arbitrary_cwd(
  tmp_path: Path,
) -> None:
  root = Path(__file__).resolve().parents[3] / "ei"
  result = subprocess.run(
    [
      sys.executable,
      str(root.parent / "scripts/ei/print_prompt.py"),
      "--etc",
      str(root.parent / "config"),
      "--mode",
      "live",
    ],
    cwd=tmp_path,
    check=True,
    capture_output=True,
    text=True,
  )

  for lane in (
    "planner",
    "reasoner",
    "summarizer",
    "proposer",
    "profile_writer",
  ):
    assert f"=== {lane}: static ===" in result.stdout
    assert f"=== {lane}: final dynamic preview ===" in result.stdout
  assert "Hardware: robot=mock-robot" in result.stdout
  assert "camera/vision=[camera-0,camera-1]" in result.stdout
  assert "base.velocity@mock-robot/base-0" in result.stdout
  assert "Skills:\nunavailable" in result.stdout
  assert "Mode: LIVE" in result.stdout
  assert "Available Mission templates:\n- none" in result.stdout
  assert "MISSION_TABLE empty" in result.stdout
  assert "context.read" not in result.stdout
  assert "{tools}" not in result.stdout
  assert "Capabilities:" not in result.stdout
  assert "Raster map" not in result.stdout


def test_print_prompt_json_matches_text_preview_from_arbitrary_cwd(
  tmp_path: Path,
) -> None:
  root = Path(__file__).resolve().parents[3] / "ei"
  result = subprocess.run(
    [
      sys.executable,
      str(root.parent / "scripts/ei/print_prompt.py"),
      "--etc",
      str(root.parent / "config"),
      "--json",
    ],
    cwd=tmp_path,
    check=True,
    capture_output=True,
    text=True,
  )

  snapshot = json.loads(result.stdout)
  assert snapshot["version"] == "4"
  assert set(snapshot["lanes"]) == {
    "planner",
    "reasoner",
    "summarizer",
    "proposer",
    "profile_writer",
  }
  planner = snapshot["lanes"]["planner"]
  assert planner["static"]["sections"]
  assert planner["static"]["message"].startswith("Role:")
  assert "Execution history: none" in planner["dynamic"]
  assert planner["dynamic"].endswith("Execution history: none")
  assert "camera/vision=[camera-0,camera-1]" in planner["dynamic"]
  assert "Skills:\nunavailable" in planner["dynamic"]
  assert "base.velocity@mock-robot/base-0" in planner["dynamic"]
  assert all(section["dynamic"] is True for section in snapshot["context_sections"])
  expected_endings = {
    "planner": "Execution history: none",
    "summarizer": "Detailed execution events: none",
    "proposer": "MISSION_TABLE empty",
    "profile_writer": "Previous profile validation: none",
  }
  for lane, ending in expected_endings.items():
    rendered = snapshot["lanes"][lane]
    assert rendered["static"]["message"].strip()
    assert rendered["dynamic"].endswith(ending)
    combined = rendered["static"]["message"] + "\n" + rendered["dynamic"]
    assert "context.read" not in combined
    assert "{tools}" not in combined
    assert "capability" not in combined.lower()
