"""SDK workers communicate through the actual existing external-node host."""

from __future__ import annotations

import json
import os
import shlex
import socket
import subprocess
import sys
from pathlib import Path

import pytest
from ei.core.system.node_runtime import ExternalNode
from ei.lib.node import Node, Payload, compile_node, node
from ei.lib.node.diagnostics import NodeLogSink
from ei.lib.node.package import declared_python_versions, syntax_python_versions
from ei.lib.node.worker import Worker


@pytest.mark.parametrize("hidden", [False, True])
def test_worker_rejects_owner_input_metadata_before_construction(hidden):
  class Message(Payload):
    text: str

  @node(f"ei.cognition.worker_guard.owner{int(hidden)}@v0.2")
  class OwnerInput(Node):
    def setup(self, setup):
      if hidden:
        setup.owner_input("private", Message, self.receive)
      else:
        setup.input("private", Message, self.receive, owner_only=True)

    def receive(self, value):
      pass

    def on_start(self):
      raise AssertionError("unsupported worker started")

  with pytest.raises(ValueError, match="owner-only"):
    Worker(compile_node(OwnerInput), "run", "a" * 64)


def test_worker_rejects_unavailable_declaration_before_construction():
  @node(
    "ei.cognition.worker_guard.unavailable@v0.2",
    graph_error="missing_model_package",
  )
  class Unavailable(Node):
    def on_start(self):
      raise AssertionError("unavailable worker started")

  with pytest.raises(ValueError, match="missing_model_package"):
    Worker(compile_node(Unavailable), "run", "a" * 64)


SOURCE = """
from pathlib import Path
import os
from ei.lib.node import Node, Payload, Settings, node, payload

@payload("sdk.worker_text@v0.2")
class Text(Payload):
  text: str

@node("ei.cognition.sdk_worker.echo@v0.2")
class Echo(Node[Settings]):
  def setup(self, setup):
    self.result = setup.output("result", Text)
    setup.input("text", Text, self.receive)
  def on_start(self):
    Path(os.environ["SDK_START_MARKER"]).write_text("started")
    self.logger.info("worker_developer_started")
  def receive(self, value):
    self.result.publish(Text(text=value.text.upper()))

@node("ei.cognition.sdk_worker.timer@v0.2")
class Timer(Node[Settings]):
  def setup(self, setup):
    setup.timer("tick", hz=1, callback=self.tick)
  def tick(self):
    pass

@node("ei.cognition.sdk_worker.spawn@v0.2")
class Spawn(Node[Settings]):
  def on_start(self):
    self.spawn("forbidden", lambda stop: None)

@node("ei.cognition.sdk_worker.queue@v0.2")
class Queued(Node[Settings]):
  def setup(self, setup):
    setup.input("text", Text, self.receive, delivery="queue", capacity=2)
  def receive(self, value):
    pass

@node("ei.cognition.sdk_worker.latest@v0.2")
class Latest(Node[Settings]):
  def setup(self, setup):
    setup.input("text", Text, self.receive, delivery="latest")
  def receive(self, value):
    pass

@node("ei.cognition.sdk_worker.startup_publish@v0.2")
class StartupPublish(Echo):
  def on_start(self):
    self.result.publish(Text(text="cannot push from startup"))

@node("ei.cognition.sdk_worker.stop_failure@v0.2")
class StopFailure(Echo):
  def on_stop(self):
    raise RuntimeError("simulated cleanup failure")

@node("ei.cognition.sdk_worker.stop_retry@v0.2")
class StopRetry(Echo):
  def on_stop(self):
    if not getattr(self, "stop_attempted", False):
      self.stop_attempted = True
      raise RuntimeError("simulated recoverable cleanup failure")
"""


@pytest.fixture
def sdk_module(tmp_path: Path, monkeypatch):
  (tmp_path / "sdk_worker_fixture.py").write_text(SOURCE)
  root = Path(__file__).resolve().parents[3]
  monkeypatch.setenv("PYTHONPATH", os.pathsep.join([str(tmp_path), str(root)]))
  marker = tmp_path / "started"
  monkeypatch.setenv("SDK_START_MARKER", str(marker))
  return tmp_path, marker


def _external(
  root: Path,
  suffix: str,
  outputs: list,
  *,
  wrong_run: bool = False,
  diagnostics: NodeLogSink | None = None,
) -> ExternalNode:
  entry = root / "worker"
  override = "export ISOS_RUN_ID=wrong-run\n" if wrong_run else ""
  entry.write_text(
    f"#!/bin/sh\n{override}exec {shlex.quote(sys.executable)} -m ei.lib.node worker sdk_worker_fixture --node ei.cognition.sdk_worker.{suffix}@v0.2\n"
  )
  entry.chmod(0o700)
  return ExternalNode(
    str(root),
    "worker",
    {
      "instance": {
        "node_type": f"ei.cognition.sdk_worker.{suffix}@v0.2",
        "settings": {},
      },
      "run_id": "sdk-worker-test",
      "revision": "a" * 64,
    },
    outputs.append,
    diagnostics=diagnostics,
  )


def _cleanup(node: ExternalNode | None) -> None:
  if node is not None:
    if node._process.poll() is None:
      try:
        node.stop()
      except (ValueError, OSError):
        node._process.kill()
        node._process.wait(timeout=5)
    node._directory.cleanup()


def test_sdk_inspect_and_export_never_start_runtime(sdk_module):
  root, marker = sdk_module
  first = subprocess.run(
    [sys.executable, "-m", "ei.lib.node", "inspect", "sdk_worker_fixture"],
    capture_output=True,
    check=True,
  )
  second = subprocess.run(
    [sys.executable, "-m", "ei.lib.node", "inspect", "sdk_worker_fixture"],
    capture_output=True,
    check=True,
  )
  assert first.stdout == second.stdout
  assert len(json.loads(first.stdout)["nodes"]) == 8
  assert not marker.exists()
  output = root / "exported"
  command = [
    sys.executable,
    "-m",
    "ei.lib.node",
    "export",
    "sdk_worker_fixture",
    "--output",
    str(output),
  ]
  assert (
    json.loads(subprocess.run(command, capture_output=True, check=True).stdout)[
      "changed"
    ]
    is True
  )
  assert (
    json.loads(subprocess.run(command, capture_output=True, check=True).stdout)[
      "changed"
    ]
    is False
  )
  assert not marker.exists()


def test_sdk_actual_external_host_input_rejection_health_and_stop(sdk_module):
  root, marker = sdk_module
  outputs = []
  worker = None
  logs = []
  try:
    worker = _external(
      root, "echo", outputs, diagnostics=lambda *record: logs.append(record)
    )
    assert marker.read_text() == "started"
    assert any(record[1] == "worker_developer_started" for record in logs)
    assert worker.ready()
    malformed_stop = worker._exchange({"version": True, "op": "stop"})
    assert malformed_stop["ok"] is False
    assert worker.ready()
    prefix, suffix = b'{"version":1,"op":"health","padding":"', b'"}\n'
    oversized = prefix + b"x" * (1_048_577 - len(prefix) - len(suffix)) + suffix
    with socket.socket(socket.AF_UNIX) as peer:
      peer.settimeout(5)
      peer.connect(worker._path)
      peer.sendall(oversized)
      with peer.makefile("rb") as stream:
        assert json.loads(stream.readline(1_048_576))["ok"] is False
    assert worker.ready()
    worker.input({"port": "text", "payload": {"text": "hello"}})
    assert outputs == [{"port": "result", "payload": {"text": "HELLO"}}]
    with pytest.raises(ValueError, match="input failed"):
      worker.input({"port": "text", "payload": {"text": 7}})
    assert worker.ready()
    worker.input({"port": "text", "payload": {"text": "after rejection"}})
    assert outputs[-1]["payload"]["text"] == "AFTER REJECTION"
    worker.stop()
    assert worker._process.poll() == 0
    assert not Path(worker._path).exists()
  finally:
    _cleanup(worker)


@pytest.mark.parametrize(
  "suffix", ["timer", "queue", "latest", "spawn", "startup_publish"]
)
def test_sdk_external_worker_rejects_background_modes(sdk_module, suffix):
  root, _ = sdk_module
  with pytest.raises(ValueError, match="failed to open socket|start failed"):
    _external(root, suffix, [])


def test_sdk_external_worker_never_confirms_failed_stop(sdk_module):
  root, _ = sdk_module
  worker = None
  try:
    worker = _external(root, "stop_failure", [])
    with pytest.raises(ValueError, match="did not prove quiescence"):
      worker.stop()
  finally:
    _cleanup(worker)


def test_sdk_worker_rejects_launch_identity_mismatch_before_start(sdk_module):
  root, marker = sdk_module
  with pytest.raises(ValueError, match="start failed"):
    _external(root, "echo", [], wrong_run=True)
  assert not marker.exists()


def test_sdk_external_worker_retries_only_explicit_stop(sdk_module):
  root, _ = sdk_module
  worker = None
  try:
    worker = _external(root, "stop_retry", [])
    with pytest.raises(ValueError, match="did not prove quiescence"):
      worker.stop()
    assert worker._process.poll() is None
    assert not worker.ready()
    with pytest.raises(ValueError, match="input failed"):
      worker.input({"port": "text", "payload": {"text": "fenced"}})
    worker.stop()
    assert worker._process.poll() == 0
  finally:
    _cleanup(worker)


def test_package_python_declaration_reports_whole_minor_series(tmp_path):
  manifest = tmp_path / "pyproject.toml"
  assert declared_python_versions(tmp_path) is None
  manifest.write_text('[project]\nrequires-python = ">=3.10,<3.15"\n')
  assert declared_python_versions(tmp_path) == ["3.10", "3.11", "3.12", "3.13", "3.14"]
  manifest.write_text('[project]\nrequires-python = ">=3.10,<3.15,!=3.10.1"\n')
  assert declared_python_versions(tmp_path) == ["3.11", "3.12", "3.13", "3.14"]


@pytest.mark.skipif(sys.version_info < (3, 12), reason="type statement requires CPython 3.12 grammar")
def test_package_worker_syntax_filters_older_python_versions(tmp_path):
  module = tmp_path / "worker.py"
  module.write_text("type WorkerId = str\n")
  assert syntax_python_versions(module) == ["3.12", "3.13", "3.14"]
