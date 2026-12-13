"""Target conversion uses measured physical feedback and explicit capability profiles."""

import copy
import math
import threading
from types import SimpleNamespace
from unittest.mock import Mock

import pytest

from ei.node.bridge.command.motion import MotionPlan, model_control, target_schema
from ei.node.cognition.context.robot_event.motion import execute_target


def fixture(kind="base_relative"):
  profile = {"kind": kind, "step_seconds": 0.05, "max_effort": 0.5}
  control = {
    "id": "part",
    "part": "part",
    "frame": "world",
    "prerequisites": ["part"],
    "motion": profile,
  }
  control["schema"] = {"type": "object"}
  payload = {
    "sample": {
      "clock": "simulation",
      "sequence": 1,
      "source_time_ns": 50,
      "frame_id": "world",
    }
  }
  member = {
    "id": "part",
    "type_id": "pose_state@v0.2",
    "received_age_ms": 0,
    "payload": payload,
  }
  snapshot = {"members": [member]}
  target = {"effort": 0.5, "timeout_seconds": 5}
  if kind in {"base_relative", "arm_relative"}:
    payload.update(position_m=[0, 0, 0], orientation_xyzw=[0, 0, 0, 1])
    target["translation_m"] = [0.1, 0] if kind == "base_relative" else [0, 0, 0.05]
    if kind == "base_relative":
      target["yaw_rad"] = 0
    else:
      target["rotation_vector_rad"] = [0, 0, 0.1]
      profile["scales"] = [0.03] * 3 + [0.2] * 3
  else:
    member["type_id"] = "joint_channels@v0.1"
    payload["channels"] = [{"name": "joint", "unit": "m", "value": 0}]
    profile["joint_names"] = ["joint"]
    if kind == "torso_relative":
      target["delta_m"] = 0.03
      profile["scales"] = [0.02]
    else:
      target.pop("effort")
      target["action"] = "close"
      profile.update(open_positions=[0], closed_positions=[0.04])
  return control, target, snapshot


@pytest.mark.parametrize("clock_changed", [False, True])
def test_target_waits_for_newer_feedback_after_a_completed_step(clock_changed):
  control, target, initial = fixture()
  initial.update(capabilities={"controls": [control]}, snapshot_id="initial")
  goal = {"message_id": "goal", "source_id": "operator"}
  missing = {**initial, "members": []}
  delayed = copy.deepcopy(initial)
  delayed["members"][0]["payload"]["sample"]["source_time_ns"] = 49
  final = copy.deepcopy(initial)
  final["members"][0]["payload"]["sample"].update(
    source_time_ns=51, clock="new-clock" if clock_changed else "simulation"
  )
  final["members"][0]["payload"]["position_m"] = [0.1, 0, 0]
  host = SimpleNamespace(
    _goal=goal,
    _guard=threading.Lock(),
    _cancel=threading.Event(),
    _state={},
    _goal_submitted_commands=0,
    _goal_completed_commands=0,
    settings=SimpleNamespace(poll_interval_seconds=0, observation_timeout_seconds=1),
    _fresh_snapshot=Mock(side_effect=[missing, delayed, final]),
    model_snapshot=Mock(),
    motion=Mock(),
    logger=Mock(),
  )

  def complete_step(value):
    host._result = {
      "event_id": value["message_id"],
      "ok": True,
      "outcome": "completed",
    }

  host.motion.publish.side_effect = complete_step
  action = {"request_id": "target", "control_id": "part", "payload": target}
  session = {"id": "session", "iteration": 1}
  if clock_changed:
    with pytest.raises(ValueError, match="clock changed"):
      execute_target(host, goal, initial, action, session, threading.Event())
    assert host._state["motion"]["outcome"] == "failed"
    assert host.logger.warning.call_args.kwargs["phase"] == "observation"
  else:
    execute_target(host, goal, initial, action, session, threading.Event())
    assert host._state["motion"]["outcome"] == "reached"
    host.logger.warning.assert_not_called()
  assert host._fresh_snapshot.call_count == 3
  assert host._goal_completed_commands == 1
  host.motion.publish.assert_called_once()


@pytest.mark.parametrize(
  "kind", ["base_relative", "arm_relative", "torso_relative", "gripper"]
)
def test_motion_completes_only_at_measured_target(kind):
  control, target, snapshot = fixture(kind)
  plan = MotionPlan(control, target, snapshot)
  raw, progress = plan.update(snapshot)
  assert raw is not None and not progress["reached"]
  measured = snapshot["members"][0]["payload"]
  if kind == "base_relative":
    measured["position_m"] = [0.1, 0, 0]
  elif kind == "arm_relative":
    measured.update(
      position_m=[0, 0, 0.05], orientation_xyzw=[0, 0, math.sin(0.05), math.cos(0.05)]
    )
  else:
    measured["channels"][0]["value"] = 0.03 if kind == "torso_relative" else 0.04
  assert plan.update(snapshot)[0] is None


def test_base_relative_target_uses_initial_and_current_heading():
  control, target, snapshot = fixture()
  measured = snapshot["members"][0]["payload"]
  measured["orientation_xyzw"] = [0, 0, math.sin(math.pi / 4), math.cos(math.pi / 4)]
  plan = MotionPlan(control, target, snapshot)
  assert plan.target[:2] == pytest.approx([0, 0.1])
  raw, _ = plan.update(snapshot)
  assert raw["axes"]["x"] == pytest.approx(0.5)
  assert raw["axes"]["y"] == pytest.approx(0)
  measured["orientation_xyzw"] = [0, 0, 0, 1]
  raw, _ = plan.update(snapshot)
  assert raw["axes"]["y"] == pytest.approx(0.5)


def test_arm_translation_and_rotation_use_advertised_frame():
  control, target, snapshot = fixture("arm_relative")
  target.update(translation_m=[0.03, 0, 0], rotation_vector_rad=[0.1, 0, 0])
  snapshot["members"][0]["payload"]["orientation_xyzw"] = [
    0,
    0,
    math.sin(0.4),
    math.cos(0.4),
  ]
  plan = MotionPlan(control, target, snapshot)
  raw, _ = plan.update(snapshot)
  assert raw["axes"]["dx"] == 0.5
  assert raw["axes"]["droll"] == pytest.approx(0.5)
  assert raw["axes"]["dpitch"] == pytest.approx(0)


@pytest.mark.parametrize(
  "mutation", ["stale", "frame", "quaternion", "source", "type", "nan", "units"]
)
def test_motion_rejects_unqualified_measurements(mutation):
  kind = "torso_relative" if mutation == "units" else "base_relative"
  control, target, snapshot = fixture(kind)
  member = snapshot["members"][0]
  if mutation == "stale":
    member["received_age_ms"] = 5001
  elif mutation == "frame":
    member["payload"]["sample"]["frame_id"] = "unknown"
  elif mutation == "quaternion":
    member["payload"]["orientation_xyzw"] = [0, 0, 0, 2]
  elif mutation == "source":
    member["id"] = "other"
  elif mutation == "type":
    member["type_id"] = "custom@v1"
  elif mutation == "nan":
    member["payload"]["position_m"][0] = float("nan")
  else:
    member["payload"]["channels"][0]["unit"] = "rad"
  with pytest.raises(ValueError):
    MotionPlan(control, target, snapshot)


def test_target_schema_rejects_raw_and_out_of_bounds_commands():
  control, target, snapshot = fixture()
  for bad in [
    {"axes": {"x": 0.1}, "lease_ms": 50},
    {**target, "translation_m": [0.26, 0]},
    {**target, "effort": 0.6},
    {**target, "timeout_seconds": 21},
  ]:
    with pytest.raises(ValueError):
      MotionPlan(control, bad, snapshot)
  transformed = model_control(control)
  assert "translation_m" in transformed["schema"]["properties"]
  assert control["schema"] == {"type": "object"}
  with pytest.raises(ValueError):
    target_schema({"id": "unqualified"})


def test_measurement_identity_ignores_snapshot_cursor_but_tracks_source_sequence():
  control, target, snapshot = fixture()
  plan = MotionPlan(control, target, snapshot)
  same = copy.deepcopy(snapshot)
  same["snapshot_id"] = "new assembly"
  same["members"][0]["cursor"] = {"sequence": 99}
  assert plan.measurement_id(same) == plan.measurement_id(snapshot)
  same["members"][0]["payload"]["sample"]["sequence"] += 1
  assert plan.measurement_id(same) == plan.measurement_id(snapshot)
  same["members"][0]["payload"]["sample"]["source_time_ns"] += 1
  assert plan.measurement_id(same) != plan.measurement_id(snapshot)


def test_motion_rejects_profile_with_incompatible_raw_schema():
  control, target, snapshot = fixture()
  control["schema"] = {"type": "object", "additionalProperties": False}
  plan = MotionPlan(control, target, snapshot)
  with pytest.raises(ValueError, match="admitted control schema"):
    plan.update(snapshot)


@pytest.mark.parametrize(
  "kind,field,vector",
  [
    ("base_relative", "translation_m", [0.2, 0.2]),
    ("arm_relative", "translation_m", [0.08, 0.08, 0]),
    ("arm_relative", "rotation_vector_rad", [0.4, 0.4, 0]),
  ],
)
def test_motion_rejects_vectors_exceeding_total_motion_budget(kind, field, vector):
  control, target, snapshot = fixture(kind)
  target[field] = vector
  with pytest.raises(ValueError, match="vector norm"):
    MotionPlan(control, target, snapshot)


@pytest.mark.parametrize("effort,expected", [(0.5, 0.2), (0.1, 0.1)])
def test_base_keeps_outside_tolerance_taps_above_friction_floor(effort, expected):
  control, target, snapshot = fixture()
  target["effort"] = effort
  plan = MotionPlan(control, target, snapshot)
  snapshot["members"][0]["payload"]["position_m"] = [0.094, 0, 0]
  raw, _ = plan.update(snapshot)
  assert raw["axes"]["x"] == pytest.approx(expected)
  assert raw["axes"]["y"] == 0
  snapshot["members"][0]["payload"]["position_m"] = [0.106, 0, 0]
  raw, _ = plan.update(snapshot)
  assert raw["axes"]["x"] == pytest.approx(-expected)
  snapshot["members"][0]["payload"]["position_m"] = [0.097, 0, 0]
  assert plan.update(snapshot)[0] is None


def test_arm_residual_gain_compensates_tracking_without_raising_effort_bound():
  control, target, snapshot = fixture("arm_relative")
  target.update(translation_m=[0.004, 0, 0], rotation_vector_rad=[0, 0, 0.03])
  plan = MotionPlan(control, target, snapshot)
  raw, _ = plan.update(snapshot)
  assert raw["axes"]["dx"] == pytest.approx(2 * 0.004 / 0.03)
  assert raw["axes"]["dyaw"] == pytest.approx(2 * 0.03 / 0.2)
  target["effort"] = 0.1
  plan = MotionPlan(control, target, snapshot)
  raw, _ = plan.update(snapshot)
  assert raw["axes"]["dx"] == pytest.approx(0.1)
  assert raw["axes"]["dyaw"] == pytest.approx(0.1)
