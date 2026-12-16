"""Render the Environment's current state for a model request."""

from __future__ import annotations

import json
import math
from typing import Any


def _quoted(text: str) -> str:
  return json.dumps(text, ensure_ascii=False)


def operator_order(new: str, previous: str, *, active: bool = False) -> str:
  if new:
    return f"## Operator order\n{_quoted(new)}"
  if previous:
    heading = "Active" if active else "Most recent"
    return f"## {heading} operator order\n{_quoted(previous)}"
  return ""


def observation_roles(
  profile: dict[str, Any],
) -> dict[str, dict[str, Any]]:
  """Use applied motion metadata to give each measured value its physical role."""
  roles = {}
  ambiguous = set()
  policies = profile.get("legacy_control_policies", {})
  for control in profile.get("profile_raw", {}).get("controls", []):
    motion = policies.get(control["callable"], {}).get("motion", {})
    member = motion.get("source_member")
    prerequisites = control.get("prerequisites", [])
    if not member and motion.get("kind") == "base_twist" and len(prerequisites) == 1:
      member = prerequisites[0]
    if not member:
      continue
    if member in roles and roles[member] != motion:
      ambiguous.add(member)
    roles[member] = motion
  return {member: role for member, role in roles.items() if member not in ambiguous}


def _action_intent(action: dict[str, Any]) -> str:
  values = []
  for name, value in action.get("arguments", {}).items():
    if name == "axes" and isinstance(value, dict):
      values.extend(
        f"{axis}={_quoted(component) if isinstance(component, str) else component}"
        for axis, component in value.items()
        if isinstance(component, (str, int, float))
      )
    elif isinstance(value, (str, int, float)):
      values.append(f"{name}={_quoted(value) if isinstance(value, str) else value}")
  suffix = f" ({', '.join(values)})" if values else ""
  return _quoted(action["callable"]) + suffix


def _plan(plan: dict[str, Any]) -> str:
  lines = []
  current = plan.get("current_task")
  if plan.get("omitted"):
    if current:
      lines.append(f"- Current task {_quoted(current)}. Plan details unavailable.")
    else:
      lines.append("- Plan details unavailable.")
  for task_id in plan.get("task_order", []):
    task = plan["tasks"][task_id]
    state = "current" if task_id == current else "queued"
    lines.append(f"- {_quoted(task_id)} ({state}) — {_quoted(task['text'])}")
    for step_id in task["step_order"]:
      step = task["steps"][step_id]
      line = f"  - {_quoted(step_id)} — {step['status']}"
      if step["status"] in {"pending", "running"} and step.get("actions"):
        line += ". " + "; ".join(_action_intent(action) for action in step["actions"])
      lines.append(line)
  return "\n".join(["## Current plan", *lines]) if lines else ""


def _orientation(values: list[float]) -> tuple[float, float, float] | None:
  if not all(math.isfinite(value) for value in values):
    return None
  norm = math.hypot(*values)
  if not norm or not math.isfinite(norm):
    return None
  x, y, z, w = (value / norm for value in values)
  roll = math.atan2(2 * (w * x + y * z), 1 - 2 * (x * x + y * y))
  pitch = math.asin(max(-1, min(1, 2 * (w * y - z * x))))
  yaw = math.atan2(2 * (w * z + x * y), 1 - 2 * (y * y + z * z))
  return math.degrees(roll), math.degrees(pitch), math.degrees(yaw)


def _number(value: float, digits: int = 3) -> str:
  return str(round(value, digits) or 0).removesuffix(".0")


def _pose(status: dict[str, Any], kind: str | None) -> str:
  position = status["position"]["value"]
  orientation = _orientation(status["orientation"]["value"])
  frame_id = status.get("source", {}).get("frame_id")
  frame = f" in {_quoted(frame_id)}" if frame_id else ""
  if kind == "base_twist":
    x, y = map(_number, position[:2])
    heading = f", heading ≈ {round(orientation[2])}°" if orientation else ""
    return f"mobile base at x ≈ {x} m, y ≈ {y} m{frame}{heading}."
  x, y, z = map(_number, position)
  location = f"x ≈ {x} m, y ≈ {y} m, z ≈ {z} m{frame}"
  if orientation is None:
    return f"measured position {location}. Orientation unavailable."
  roll, pitch, yaw = map(round, orientation)
  label = "arm pose" if kind == "arm_relative" else "measured pose"
  return f"{label} {location}. Roll {roll}°, pitch {pitch}°, yaw {yaw}°."


def _gripper_opening(
  channels: dict[str, dict[str, Any]], motion: dict[str, Any]
) -> str:
  names = motion.get("joint_names", [])
  opened = motion.get("open_positions", [])
  closed = motion.get("closed_positions", [])
  if not names or len(names) != len(opened) or len(names) != len(closed):
    return ""
  progress = []
  for name, opened_at, closed_at in zip(names, opened, closed, strict=True):
    channel = channels.get(name)
    if not channel or channel["unit"] != "m" or opened_at == closed_at:
      return ""
    travel = 100 * ((channel["value"] - closed_at) / (opened_at - closed_at))
    if not math.isfinite(travel):
      return ""
    progress.append(round(travel))
  least, most = min(progress), max(progress)
  extent = f"{least}%" if least == most else f"{least}–{most}%"
  return f"gripper ≈ {extent} open by finger travel. Grasp unverified."


def _channels(status: dict[str, Any], motion: dict[str, Any]) -> str:
  channels = {channel["name"]: channel for channel in status["channels"]}
  if status["type"] == "gripper_state@v0.2":
    opening = _gripper_opening(channels, motion)
    if opening:
      return opening
    label = "gripper joint positions"
    suffix = ". Grasp unverified."
  else:
    names = motion.get("joint_names", [])
    if (
      motion.get("kind") == "torso_relative"
      and len(names) == 1
      and names[0] in channels
    ):
      channel = channels[names[0]]
      return f"torso lift ≈ {_number(channel['value'])} {channel['unit']}."
    label = "measured joint channels"
    suffix = "."
  values = ", ".join(
    f"{_quoted(name)} ≈ {_number(value['value'])} {value['unit']}"
    for name, value in channels.items()
  )
  return f"{label} {values}{suffix}"


def _reading(status: dict[str, Any], motion: dict[str, Any]) -> str:
  if status["evidence"] != "observed":
    return "no interpreted reading."
  if "position" in status:
    return _pose(status, motion.get("kind"))
  if "channels" in status:
    return _channels(status, motion)
  joints, positions = status["joints"], status["positions"]["value"]
  if len(joints) != len(positions):
    return "joint positions unavailable because readings do not match joint names."
  values = ", ".join(
    f"{_quoted(name)} ≈ {_number(value)} rad"
    for name, value in zip(joints, positions, strict=True)
  )
  return f"measured joint positions {values}."


def live_context(
  memory: dict[str, Any],
  evidence: dict[str, Any],
  roles: dict[str, dict[str, Any]],
  *,
  control_names: dict[str, str] | None = None,
) -> str:
  """Render current Mission, ordered work, and one fact per admitted measurement."""
  sections = []
  mission = memory.get("mission")
  if mission:
    sections.append(
      "## Current mission\n" + "\n".join("> " + line for line in mission.splitlines())
    )
  elif memory.get("mission_omitted"):
    sections.append("## Current mission\nMission text unavailable in this turn.")
  if plan := _plan(memory.get("plan", {})):
    sections.append(plan)

  lines = ["## Current environment"]
  for status in evidence["semantic_status"]:
    member = status["part_id"]
    lines.append(f"- {_quoted(member)} — {_reading(status, roles.get(member, {}))}")
  if evidence["observations"]:
    oldest = max(member["received_age_ms"] for member in evidence["observations"])
    lines.append(f"- Sample age at snapshot up to {oldest} ms.")
  else:
    lines.append("- No admitted readings.")
  names = control_names or {}
  available: list[str] = evidence["available_controls"]
  controls = (
    ", ".join(_quoted(names.get(control, control)) for control in available) or "none"
  )
  lines.append(f"- Available controls: {controls}.")
  for diagnostic in evidence["diagnostics"]:
    lines.append(f"- {_quoted(diagnostic['id'])} — {_quoted(diagnostic['reason'])}")
  sections.append("\n".join(lines))
  return "\n\n".join(sections)
