"""Visible target sessions close the loop through typed commands and measured state."""

from __future__ import annotations

import copy
import json
import threading
import time

import pytest
from ei.node.bridge.command.dispatch import CommandDispatch
from ei.node.cognition.context.robot import RobotContext
from tests.ei.ei.test_explicit_robot_chain import runtime
from tests.ei.ei.test_robot_control import goal, snapshot


class Plant:
  def __init__(self, *, target=None, outcome="completed", moving=True, interrupt=None):
    self.relay_feedback = True
    self.x = 0.0
    self.sequence = 0
    self.commands = []
    self.prompts = []
    self.events = []
    self.nodes = {}
    self.outcome, self.moving, self.interrupt = outcome, moving, interrupt
    self.target = target or {
      "translation_m": [0.1, 0],
      "yaw_rad": 0,
      "effort": 0.5,
      "timeout_seconds": 2,
    }
    self.nodes["bridge"] = runtime(
      CommandDispatch,
      self.emit_bridge,
      {
        "target_control": True,
        "retained_commands": 4096,
      },
    )
    self.nodes["context"] = runtime(
      RobotContext,
      self.emit_context,
      {
        "target_control": True,
        "max_iterations": 1,
        "observation_timeout_seconds": 0.3,
        "feedback_timeout_seconds": 0.3,
      },
    )
    self.nodes["context"].node.bind(
      self.read,
      lambda *_: (_ for _ in ()).throw(AssertionError("hidden command callback")),
      lambda: None,
    )

  def read(self):
    self.sequence += 1
    value = snapshot(self.sequence)
    control = value["capabilities"]["controls"][0]
    control.update(
      frame="base_link",
      units="normalized",
      part="lift",
      motion={"kind": "base_relative", "step_seconds": 0.05, "max_effort": 0.5},
      schema={
        "type": "object",
        "additionalProperties": False,
        "required": ["axes", "lease_ms"],
        "properties": {
          "axes": {
            "type": "object",
            "additionalProperties": False,
            "required": ["x", "y", "yaw"],
            "properties": {
              axis: {"type": "number", "minimum": -1, "maximum": 1}
              for axis in ("x", "y", "yaw")
            },
          },
          "lease_ms": {"type": "integer", "minimum": 1, "maximum": 1000},
        },
      },
      stop_payload={"axes": {"x": 0, "y": 0, "yaw": 0}, "lease_ms": 50},
    )
    value["members"][0].update(
      type_id="pose_state@v0.2",
      payload={
        "sample": {
          "clock": "simulation",
          "sequence": len(self.commands),
          "source_time_ns": len(self.commands) * 50_000_000,
          "frame_id": "world",
        },
        "position_m": [self.x, 0, 0],
        "orientation_xyzw": [0, 0, 0, 1],
      },
    )
    return value

  def emit_context(self, event):
    port, payload = event["port"], event["payload"]
    if port in {"intent", "snapshot", "motion", "text"}:
      self.nodes["bridge"].input(
        {
          "port": "context" if port == "text" else port,
          "payload": payload,
        }
      )
    elif port == "cancel":
      self.nodes["bridge"].input({"port": "stop", "payload": payload})
    if port == "text":
      self.prompts.append(payload)
      self.nodes["bridge"].input(
        {
          "port": "text",
          "payload": {
            **payload,
            "text": json.dumps(
              {
                "request_id": payload["message_id"],
                "snapshot_id": self.nodes["bridge"].node._snapshot["snapshot_id"],
                "control_id": "lift",
                "payload": self.target,
              }
            ),
          },
        }
      )

  def emit_bridge(self, event):
    self.events.append(copy.deepcopy(event))
    if event["port"] == "feedback" and self.relay_feedback:
      self.nodes["context"].input({"port": "feedback", "payload": event["payload"]})
    elif event["port"] == "command":
      command = event["payload"]
      if command["op"] == "command":
        self.commands.append(command)
        if self.moving:
          self.x += command["payload"]["axes"]["x"] * 0.02
      self.nodes["context"].input(
        {
          "port": "receipt",
          "payload": {
            "command_id": command["command_id"],
            "dispatcher": command["dispatcher"],
            "ok": self.outcome == "completed",
            "outcome": self.outcome,
            "error": None if self.outcome == "completed" else "plant rejected",
          },
        }
      )
      if command["op"] == "command" and self.interrupt:
        interrupt, self.interrupt = self.interrupt, None
        if interrupt == "goal":
          self.nodes["context"].input(
            {
              "port": "goal",
              "payload": {
                **goal("new goal"),
                "message_id": "m2",
                "sequence": 2,
                "source_time": "2026-11-22T00:00:01Z",
              },
            }
          )
        else:
          self.nodes["context"].input(
            {"port": "stop", "payload": {"request_id": "stop"}}
          )

  def run(self):
    self.nodes["context"].input({"port": "goal", "payload": goal("advance 0.1m")})
    self.nodes["context"].input(
      {"port": "start", "payload": {"request_id": "target-session"}}
    )
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline:
      state = self.nodes["context"].node.status()
      if state["state"] not in {"idle", "running"}:
        return state
      time.sleep(0.01)
    pytest.fail(str(self.nodes["context"].node.status()))

  def close(self):
    self.nodes["context"].stop()
    self.nodes["bridge"].stop()


def test_target_session_moves_base_with_one_inference_and_multiple_steps():
  plant = Plant()
  try:
    state = plant.run()
    assert state["state"] == "iteration_limit", state
    assert plant.x == pytest.approx(0.1, abs=0.01)
    assert len(plant.prompts) == 1
    assert len(plant.commands) >= 2
    assert len({c["command_id"] for c in plant.commands}) == len(plant.commands)
    assert state["motion"]["outcome"] == "reached", state
  finally:
    plant.close()


@pytest.mark.parametrize(
  "target",
  [
    {"axes": {"x": 0.5, "y": 0, "yaw": 0}, "lease_ms": 50},
    {"translation_m": [10, 0], "yaw_rad": 0, "effort": 0.5, "timeout_seconds": 1},
  ],
)
def test_target_mode_rejects_raw_or_invalid_model_actions(target):
  plant = Plant(target=target)
  try:
    state = plant.run()
    assert state["state"] == "failed", state
    assert plant.commands == []
  finally:
    plant.close()


def test_failed_eos_receipt_ends_target_without_replay():
  plant = Plant(outcome="rejected")
  try:
    state = plant.run()
    assert state["state"] == "failed", state
    assert len(plant.commands) == 1
  finally:
    plant.close()


def test_unreachable_motion_times_out_without_claiming_success():
  plant = Plant(
    moving=False,
    target={
      "translation_m": [0.1, 0],
      "yaw_rad": 0,
      "effort": 0.5,
      "timeout_seconds": 0.2,
    },
  )
  try:
    state = plant.run()
    assert state["state"] == "failed", state
    assert plant.commands and plant.x == 0
    assert state["motion"]["outcome"] == "timed_out", state
  finally:
    plant.close()


@pytest.mark.parametrize("interrupt", ["goal", "stop"])
def test_goal_replacement_and_stop_fence_later_old_target_steps(interrupt):
  plant = Plant(interrupt=interrupt)
  try:
    state = plant.run()
    assert len(plant.commands) == 1, state
    count = len(plant.commands)
    time.sleep(0.1)
    assert len(plant.commands) == count
    assert len(plant.prompts) == 1
  finally:
    plant.close()


def test_bridge_motion_requires_active_target_and_fresh_prerequisite_snapshot():
  plant = Plant(
    target={
      "translation_m": [0.1, 0.0],
      "yaw_rad": 0.1,
      "effort": 0.2,
      "timeout_seconds": 5.0,
    }
  )
  try:
    plant.relay_feedback = False
    bridge = plant.nodes["bridge"]
    observed = plant.read()
    bridge.input({"port": "snapshot", "payload": observed})
    request = {**goal(), "message_id": "target"}
    bridge.input({"port": "context", "payload": request})

    def step(payload=None):
      bridge.input(
        {
          "port": "motion",
          "payload": {
            **request,
            "message_id": "target-step-0",
            "text": json.dumps(
              {
                "request_id": "target-step-0",
                "snapshot_id": observed["snapshot_id"],
                "control_id": "lift",
                "payload": {} if payload is None else payload,
              }
            ),
          },
        }
      )

    step()
    assert not plant.commands
    assert "active target" in json.loads(plant.events[-1]["payload"]["text"])["error"]
    bridge.input(
      {
        "port": "text",
        "payload": {
          **request,
          "text": json.dumps(
            {
              "request_id": "target",
              "snapshot_id": observed["snapshot_id"],
              "control_id": "lift",
              "payload": plant.target,
            }
          ),
        },
      }
    )
    assert json.loads(plant.events[-1]["payload"]["text"])["kind"] == "target"
    assert not plant.commands
    observed["members"][0]["received_age_ms"] = 60001
    bridge.input({"port": "snapshot", "payload": observed})
    step()
    assert not plant.commands
    assert (
      "prerequisites unavailable"
      in json.loads(plant.events[-1]["payload"]["text"])["error"]
    )
    observed["members"][0]["received_age_ms"] = 0
    bridge.input({"port": "snapshot", "payload": observed})
    step({"axes": {"x": 1, "y": 0, "yaw": 0}, "lease_ms": 50})
    assert not plant.commands
    assert "empty payload" in json.loads(plant.events[-1]["payload"]["text"])["error"]
    step()
    assert len(plant.commands) == 1
    assert plant.commands[0]["payload"] == {
      "axes": {"x": 0.2, "y": 0, "yaw": 0.2},
      "lease_ms": 50,
    }
    bridge.input(
      {"port": "intent", "payload": {**goal("replacement"), "message_id": "g2"}}
    )
    step()
    assert len(plant.commands) == 1
  finally:
    plant.close()


@pytest.mark.parametrize("sequence_only", [False, True])
def test_target_requires_new_physical_sample_not_just_new_snapshot_id(sequence_only):
  plant = Plant()
  original = plant.read

  def frozen_sample():
    observed = original()
    sample = observed["members"][0]["payload"]["sample"]
    sample.update(sequence=plant.sequence if sequence_only else 0, source_time_ns=0)
    return observed

  plant.nodes["context"].node.bind(
    frozen_sample,
    lambda *_: (_ for _ in ()).throw(AssertionError("hidden command callback")),
    lambda: None,
  )
  try:
    state = plant.run()
    assert state["state"] == "failed", state
    assert len(plant.commands) == 1
    assert "new physical measurement" in state["error"]
    assert state["motion"]["outcome"] == "timed_out"
  finally:
    plant.close()


@pytest.mark.parametrize("mutation", ["clock", "backwards"])
def test_target_rejects_physical_clock_change_or_time_regression(mutation):
  plant = Plant()
  original = plant.read

  def regressed_sample():
    observed = original()
    sample = observed["members"][0]["payload"]["sample"]
    sample["source_time_ns"] += 1_000_000_000
    if plant.commands:
      if mutation == "clock":
        sample["clock"] = "system"
      else:
        sample["source_time_ns"] = 1
    return observed

  plant.nodes["context"].node.bind(
    regressed_sample,
    lambda *_: (_ for _ in ()).throw(AssertionError("hidden command callback")),
    lambda: None,
  )
  try:
    state = plant.run()
    assert state["state"] == "failed", state
    assert len(plant.commands) == 1
    assert "clock changed or moved backwards" in state["error"]
    assert state["motion"]["outcome"] == "failed"
  finally:
    plant.close()


def test_target_deadline_caps_blocked_post_command_observation_wait():
  plant = Plant(
    target={
      "translation_m": [0.1, 0],
      "yaw_rad": 0,
      "effort": 0.5,
      "timeout_seconds": 0.2,
    }
  )
  original = plant.read

  def blocked_observation():
    if plant.commands:
      raise BlockingIOError("physical observation unavailable")
    return original()

  context = plant.nodes["context"].node
  context.settings.observation_timeout_seconds = 5
  context.bind(
    blocked_observation,
    lambda *_: (_ for _ in ()).throw(AssertionError("hidden command callback")),
    lambda: None,
  )
  try:
    started = time.monotonic()
    state = plant.run()
    assert time.monotonic() - started < 0.8, state
    assert state["state"] == "failed", state
    assert len(plant.commands) == 1
    assert state["motion"]["outcome"] == "timed_out"
  finally:
    plant.close()


def test_target_waits_for_goal_invalidation_delivery_before_model_prompt():
  plant = Plant()
  entered, release = threading.Event(), threading.Event()
  original_emit = plant.nodes["context"]._emit
  errors = []

  def blocked_intent(event):
    if event["port"] == "intent":
      entered.set()
      if not release.wait(2):
        raise TimeoutError("test intent delivery did not release")
    original_emit(event)

  plant.nodes["context"]._emit = blocked_intent
  context = plant.nodes["context"].node

  def publish_goal():
    try:
      plant.nodes["context"].input({"port": "goal", "payload": goal("advance 0.1m")})
    except (OSError, ValueError, TypeError, KeyError) as error:
      errors.append(error)

  publisher = threading.Thread(target=publish_goal)
  publisher.start()
  try:
    assert entered.wait(1)
    # Invoke Start at the handler boundary while goal fanout is blocked. The
    # supervised context loop runs independently from the input callback lock.
    context.on_session_start({"request_id": "target-session"})
    time.sleep(0.1)
    assert context.status()["state"] == "running"
    assert plant.prompts == []
    assert plant.commands == []
    release.set()
    publisher.join(1)
    assert not publisher.is_alive() and not errors
    deadline = time.monotonic() + 3
    while time.monotonic() < deadline and context.status()["state"] == "running":
      time.sleep(0.01)
    assert context.status()["state"] == "iteration_limit", context.status()
    assert len(plant.prompts) == 1
    assert plant.x == pytest.approx(0.1, abs=0.01)
  finally:
    release.set()
    publisher.join(1)
    plant.close()


def test_unknown_eos_receipt_ends_target_without_replay_or_completion():
  plant = Plant(outcome="unknown")
  try:
    state = plant.run()
    context = plant.nodes["context"].node
    assert state["state"] == "failed", state
    assert state["motion"]["outcome"] == "unknown", json.dumps(state)
    assert state["motion"]["steps_completed"] == 0
    assert len(plant.commands) == 1
    assert context._goal_submitted_commands == 1
    assert context._goal_completed_commands == 0
    assert state["last_command"]["command_id"] == plant.commands[0]["command_id"]
    assert state["last_action"]["receipt"]["outcome"] == "unknown"
    time.sleep(0.1)
    assert len(plant.commands) == 1
  finally:
    plant.close()


def test_publication_failure_after_submitted_feedback_preserves_unknown_evidence(
  monkeypatch,
):
  plant = Plant()

  def fail_publication(command):
    plant.commands.append(copy.deepcopy(command))
    raise OSError("command transport failed after submission was attempted")

  monkeypatch.setattr(plant.nodes["bridge"].node.command, "publish", fail_publication)
  try:
    state = plant.run()
    context = plant.nodes["context"].node
    assert state["state"] == "failed", state
    assert state["motion"]["outcome"] == "unknown", json.dumps(state)
    assert state["motion"]["steps_completed"] == 0
    assert context._goal_submitted_commands == 1
    assert context._goal_completed_commands == 0
    assert len(plant.commands) == 1
    assert "last_command" not in state
    assert state["last_feedback"]["outcome"] == "unknown"
    assert "command_id" not in state["last_feedback"]
    assert "command_id" not in state["last_action"]["receipt"]
    assert "command_id" not in state["motion"]["receipt"]
    assert "transport failed" in state["last_action"]["receipt"]["error"]
    time.sleep(0.1)
    assert len(plant.commands) == 1
  finally:
    plant.close()
