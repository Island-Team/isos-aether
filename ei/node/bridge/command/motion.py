"""Measured, bounded motion targets translated to admitted normalized commands."""

from __future__ import annotations

import copy
import json
import math
from typing import Any

from jsonschema.exceptions import ValidationError

_BASE_TRANSLATION_METRES = 0.25
_ARM_TRANSLATION_METRES = 0.1
_ARM_ROTATION_RADIANS = 0.5
_VECTOR_LIMITS = {
  "base_relative": (("translation_m", _BASE_TRANSLATION_METRES),),
  "arm_relative": (
    ("translation_m", _ARM_TRANSLATION_METRES),
    ("rotation_vector_rad", _ARM_ROTATION_RADIANS),
  ),
}


class MotionFeedbackUnavailable(ValueError):
  """A matching physical sample may arrive before the observation deadline."""


def _number(value: Any) -> float:
  if (
    isinstance(value, bool)
    or not isinstance(value, (int, float))
    or not math.isfinite(value)
  ):
    raise ValueError("motion values must be finite numbers")
  return float(value)


def _vector(value: Any, size: int) -> list[float]:
  if not isinstance(value, list) or len(value) != size:
    raise ValueError("invalid motion vector dimensions")
  return [_number(item) for item in value]


def _profile(control: dict[str, Any]) -> dict[str, Any]:
  profile = control.get("motion")
  if not isinstance(profile, dict) or profile.get("kind") not in {
    "base_relative",
    "arm_relative",
    "torso_relative",
    "gripper",
  }:
    raise ValueError("control has no supported motion profile")
  if not 0.01 <= _number(profile.get("step_seconds")) <= 0.1:
    raise ValueError("invalid motion step duration")
  if not 0.05 <= _number(profile.get("max_effort")) <= 0.5:
    raise ValueError("invalid motion effort bound")
  kind = profile["kind"]
  if kind in {"arm_relative", "torso_relative"}:
    scales = _vector(profile.get("scales"), 6 if kind == "arm_relative" else 1)
    if any(value <= 0 for value in scales):
      raise ValueError("motion scales must be positive")
  if kind in {"torso_relative", "gripper"}:
    names = profile.get("joint_names")
    if (
      not isinstance(names, list)
      or not names
      or any(not isinstance(n, str) or not n for n in names)
      or len(set(names)) != len(names)
    ):
      raise ValueError("invalid motion joint names")
    if kind == "torso_relative" and len(names) != 1:
      raise ValueError("torso motion requires exactly one joint")
    if kind == "gripper":
      _vector(profile.get("open_positions"), len(names))
      _vector(profile.get("closed_positions"), len(names))
  return profile


def target_schema(control: dict[str, Any]) -> dict[str, Any]:
  """Return the finite target schema for an explicitly qualified control."""
  return _target_schema(_profile(control))


def _target_schema(profile: dict[str, Any]) -> dict[str, Any]:
  props: dict[str, Any] = {
    "timeout_seconds": {"type": "number", "minimum": 0.2, "maximum": 20}
  }
  kind = profile["kind"]

  def vector(size: int, bound: float) -> dict[str, Any]:
    return {
      "type": "array",
      "description": f"Euclidean vector norm must not exceed {bound}.",
      "minItems": size,
      "maxItems": size,
      "items": {"type": "number", "minimum": -bound, "maximum": bound},
    }

  if kind != "gripper":
    props["effort"] = {
      "type": "number",
      "minimum": 0.05,
      "maximum": profile["max_effort"],
    }
  if kind == "base_relative":
    props.update(
      translation_m=vector(2, _BASE_TRANSLATION_METRES),
      yaw_rad={"type": "number", "minimum": -0.5, "maximum": 0.5},
    )
  elif kind == "arm_relative":
    props.update(
      translation_m=vector(3, _ARM_TRANSLATION_METRES),
      rotation_vector_rad=vector(3, _ARM_ROTATION_RADIANS),
    )
  elif kind == "torso_relative":
    props["delta_m"] = {"type": "number", "minimum": -0.05, "maximum": 0.05}
  else:
    props["action"] = {"enum": ["open", "close"]}
  return {
    "type": "object",
    "additionalProperties": False,
    "required": list(props),
    "properties": props,
  }


def model_control(control: dict[str, Any]) -> dict[str, Any]:
  """Expose targets to the model while retaining owner routing metadata."""
  result = copy.deepcopy(control)
  result["schema"] = target_schema(control)
  result.pop("motion", None)
  result.pop("stop_payload", None)
  result["units"] = (
    "binary open/close target"
    if control["motion"]["kind"] == "gripper"
    else "metres and radians; effort is dimensionless"
  )
  result["description"] = (
    "Bounded measured motion target. Translation is metres; rotation is radians. Base translation uses its initial local heading; arm translation and rotation use the advertised pose frame. Completion requires measured tolerance, not command acknowledgement."
  )
  return result


def _multiply(a: list[float], b: list[float]) -> list[float]:
  x, y, z, w = a
  u, v, s, t = b
  return [
    w * u + x * t + y * s - z * v,
    w * v - x * s + y * t + z * u,
    w * s + x * v - y * u + z * t,
    w * t - x * u - y * v - z * s,
  ]


def _quaternion(value: Any) -> list[float]:
  q = _vector(value, 4)
  length = math.sqrt(sum(v * v for v in q))
  if abs(length - 1) > 0.001:
    raise ValueError("measured quaternion must be normalized")
  return [v / length for v in q]


def _rotation(q: list[float]) -> list[float]:
  if q[3] < 0:
    q = [-v for v in q]
  length = math.sqrt(sum(v * v for v in q[:3]))
  factor = 2 * math.atan2(length, q[3]) / length if length > 1e-12 else 2
  return [v * factor for v in q[:3]]


def _yaw(q: list[float]) -> float:
  x, y, z, w = q
  return math.atan2(2 * (w * z + x * y), 1 - 2 * (y * y + z * z))


class MotionPlan:
  """Capture one target and calculate feedback commands from matching measurements."""

  def __init__(
    self, control: dict[str, Any], payload: dict[str, Any], snapshot: dict[str, Any]
  ):
    from ei.node.bridge.command.robot_context import validate_control

    self.control = copy.deepcopy(control)
    self.profile = _profile(control)
    try:
      validate_control(_target_schema(self.profile), payload)
    except ValidationError as exc:
      raise ValueError("invalid motion target") from exc
    # JSON Schema considers NaN numeric on some validators; reject it independently.
    json.dumps(payload, allow_nan=False)
    self.payload = copy.deepcopy(payload)
    self.kind = self.profile["kind"]
    for field, limit in _VECTOR_LIMITS.get(self.kind, ()):
      if (
        math.sqrt(sum(_number(value) ** 2 for value in payload[field])) > limit + 1e-12
      ):
        raise ValueError(f"motion {field} vector norm exceeds {limit}")
    self.timeout_seconds = _number(payload["timeout_seconds"])
    self.step_seconds = _number(self.profile["step_seconds"])
    initial = self._measure(snapshot)
    self.frame = initial["sample"]["frame_id"]
    if self.kind in {"base_relative", "arm_relative"}:
      position = _vector(initial.get("position_m"), 3)
      q = _quaternion(initial.get("orientation_xyzw"))
      delta = payload["translation_m"]
      if self.kind == "base_relative":
        yaw = _yaw(q)
        self.target = [
          position[0] + math.cos(yaw) * delta[0] - math.sin(yaw) * delta[1],
          position[1] + math.sin(yaw) * delta[0] + math.cos(yaw) * delta[1],
          yaw + payload["yaw_rad"],
        ]
      else:
        self.target = [p + d for p, d in zip(position, delta, strict=True)]
        rotation = _vector(payload["rotation_vector_rad"], 3)
        angle = math.sqrt(sum(v * v for v in rotation))
        factor = math.sin(angle / 2) / angle if angle else 0.5
        self.orientation = _multiply(
          [*(v * factor for v in rotation), math.cos(angle / 2)], q
        )
    else:
      joints = self._joints(initial)
      self.target = (
        [joints[0] + payload["delta_m"]]
        if self.kind == "torso_relative"
        else _vector(
          self.profile[
            "open_positions" if payload["action"] == "open" else "closed_positions"
          ],
          len(joints),
        )
      )

  def _measure(self, snapshot: dict[str, Any]) -> dict[str, Any]:
    source = self.profile.get(
      "source_member", self.control.get("part", self.control["id"])
    )
    if source not in self.control.get("prerequisites", []):
      raise ValueError("motion measurement must be a control prerequisite")
    matches = [m for m in snapshot.get("members", []) if m.get("id") == source]
    if not matches:
      raise MotionFeedbackUnavailable("motion measurement unavailable")
    if len(matches) != 1:
      raise ValueError("motion measurement ambiguous")
    member = matches[0]
    if _number(member.get("received_age_ms")) > 5000:
      raise MotionFeedbackUnavailable("motion measurement expired")
    expected = (
      "pose_state@v0.2"
      if self.kind in {"base_relative", "arm_relative"}
      else "joint_channels@v0.1"
    )
    allowed = {expected, "gripper_state@v0.2"} if self.kind == "gripper" else {expected}
    if member.get("type_id") not in allowed:
      raise ValueError("motion measurement type mismatch")
    value = member["payload"]
    sample = value.get("sample", {})
    frame = sample.get("frame_id")
    expected_frame = (
      "world" if self.kind == "base_relative" else self.control.get("frame")
    )
    if (
      not isinstance(frame, str)
      or not frame
      or expected_frame
      and frame != expected_frame
      or hasattr(self, "frame")
      and frame != self.frame
    ):
      raise ValueError("motion measurement frame mismatch")
    if (
      not sample.get("clock")
      or not isinstance(sample.get("sequence"), int)
      or _number(sample.get("source_time_ns")) < 0
    ):
      raise ValueError("invalid motion measurement identity")
    return value

  def measurement_id(self, snapshot: dict[str, Any]) -> str:
    """Identify physical source samples independently of snapshot assembly cursors."""
    sample = self._measure(snapshot)["sample"]
    return json.dumps(
      {key: sample[key] for key in ("clock", "source_time_ns", "frame_id")},
      sort_keys=True,
      allow_nan=False,
    )

  def _joints(self, value: dict[str, Any]) -> list[float]:
    channels = value.get("channels", [])
    result = []
    for name in self.profile["joint_names"]:
      matches = [c for c in channels if c.get("name") == name]
      if len(matches) != 1 or matches[0].get("unit") != "m":
        raise ValueError("motion joint channel unavailable or wrong unit")
      result.append(_number(matches[0]["value"]))
    return result

  def _evaluate(
    self, snapshot: dict[str, Any]
  ) -> tuple[dict[str, Any], list[float], list[str]]:
    value = self._measure(snapshot)
    if self.kind in {"base_relative", "arm_relative"}:
      position = _vector(value.get("position_m"), 3)
      q = _quaternion(value.get("orientation_xyzw"))
      if self.kind == "base_relative":
        yaw = _yaw(q)
        dx, dy = self.target[0] - position[0], self.target[1] - position[1]
        angle = math.atan2(
          math.sin(self.target[2] - yaw), math.cos(self.target[2] - yaw)
        )
        errors = [
          math.cos(yaw) * dx + math.sin(yaw) * dy,
          -math.sin(yaw) * dx + math.cos(yaw) * dy,
          angle,
        ]
        tolerances, scales, names = (
          [0.005, 0.005, 0.02],
          [0.1, 0.1, 1.0],
          ["x", "y", "yaw"],
        )
      else:
        errors = [
          t - p for t, p in zip(self.target, position, strict=True)
        ] + _rotation(_multiply(self.orientation, [-q[0], -q[1], -q[2], q[3]]))
        tolerances, scales, names = (
          [0.003] * 3 + [0.02] * 3,
          self.profile["scales"],
          ["dx", "dy", "dz", "droll", "dpitch", "dyaw"],
        )
    else:
      errors = [t - p for t, p in zip(self.target, self._joints(value), strict=True)]
      tolerances = [0.002] * len(errors)
      scales, names = self.profile.get("scales", [1] * len(errors)), ["lift"]
    reached = all(
      abs(e) <= tolerance for e, tolerance in zip(errors, tolerances, strict=True)
    )
    progress = {
      "kind": self.kind,
      "target": self.target,
      "target_frame": self.frame,
      "error_frame": "current_base_link"
      if self.kind == "base_relative"
      else self.frame,
      "remaining_error": errors,
      "tolerance": tolerances,
      "reached": reached,
    }
    return progress, scales, names

  def progress(self, snapshot: dict[str, Any]) -> dict[str, Any]:
    return self._evaluate(snapshot)[0]

  def update(
    self, snapshot: dict[str, Any]
  ) -> tuple[dict[str, Any] | None, dict[str, Any]]:
    """Return a bounded raw command, or None only after measured convergence."""
    progress, scales, names = self._evaluate(snapshot)
    effort = self.payload.get("effort", self.profile["max_effort"])
    errors, tolerances = progress["remaining_error"], progress["tolerance"]
    if progress["reached"]:
      return None, progress
    if self.kind == "gripper":
      raw = {"action": self.payload["action"]}
      self._validate_raw(raw)
      return raw, progress
    # The adapter resets its achieved-pose increment after each tap. A modest
    # residual gain compensates for incomplete tracking without changing the
    # physical tolerance or exceeding the model's normalized effort bound.
    gain = 2.0 if self.kind == "arm_relative" else 1.0
    axes = {
      name: 0.0
      if abs(error) <= tolerance
      else max(-effort, min(effort, gain * error / scale))
      for name, error, tolerance, scale in zip(
        names, errors, tolerances, scales, strict=True
      )
    }
    if self.kind == "base_relative":
      # A normalized tap below static friction can report successful admission
      # forever without displacement. Keep active axes above a conservative
      # effort floor, bounded by the requested effort and finite target deadline.
      # This is controller input, not a physical speed guarantee.
      floor = min(0.2, effort)
      axes = {
        name: math.copysign(max(abs(value), floor), value) if value else 0.0
        for name, value in axes.items()
      }
    raw = {"axes": axes, "lease_ms": round(self.step_seconds * 1000)}
    self._validate_raw(raw)
    return raw, progress

  def _validate_raw(self, payload: dict[str, Any]) -> None:
    from ei.node.bridge.command.robot_context import validate_control

    try:
      validate_control(
        self.control["schema"],
        payload,
        max_payload_bytes=self.control.get("max_payload_bytes"),
      )
    except ValidationError as exc:
      raise ValueError("motion profile does not match admitted control schema") from exc
