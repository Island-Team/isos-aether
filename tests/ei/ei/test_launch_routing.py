"""The graph owner is the sole Agent runtime; old launch routes cannot execute."""

from __future__ import annotations

import os
import signal
import subprocess
import sys

import pytest


def _launch(*args: str) -> subprocess.CompletedProcess[str]:
  return subprocess.run(
    [sys.executable, "-m", "ei.main", *args],
    capture_output=True,
    text=True,
    timeout=5,
    check=False,
  )


@pytest.mark.parametrize("args", [[], ["--mode", "live"], ["--health-only"]])
def test_standalone_cannot_start_a_parallel_agent(args: list[str]) -> None:
  result = _launch(*args)
  assert result.returncode == 2
  assert "EI Agent runs through IsOS" in result.stderr


def test_managed_launch_cannot_bypass_the_owner() -> None:
  result = subprocess.run(
    [sys.executable, "-m", "ei.main", "--managed"],
    env={**os.environ, "ISOS_RUN_ID": "r7-cde"},
    capture_output=True,
    text=True,
    timeout=5,
    check=False,
  )
  assert result.returncode == 2
  assert "requires the owner service" in result.stderr


def test_owner_liveness_child_stops_without_loading_legacy_agent() -> None:
  # The marker is emitted immediately before waiting, without a timing sleep.
  script = """
import sys
from ei.core.system import launch
original = launch.threading.Event
class Event:
  def set(self):
    self.event.set()
  def __init__(self):
    self.event = original()
  def wait(self):
    print('ready', flush=True)
    return self.event.wait()
launch.threading.Event = Event
result = launch.main(['--managed', '--health-only'])
assert 'ei.core.system.composition' not in sys.modules
assert 'ei.core.system.stages' not in sys.modules
assert 'ei.core.mission.decision' not in sys.modules
raise SystemExit(result)
"""
  process = subprocess.Popen(
    [sys.executable, "-c", script],
    stdout=subprocess.PIPE,
    stderr=subprocess.PIPE,
    text=True,
  )
  try:
    assert process.stdout is not None
    assert process.stdout.readline().strip() == "ready"
    process.send_signal(signal.SIGTERM)
    _, errors = process.communicate(timeout=5)
    assert process.returncode == 0, errors
  finally:
    if process.poll() is None:
      process.kill()
      process.wait(timeout=5)
