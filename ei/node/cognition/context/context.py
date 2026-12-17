"""Shared context node identities, freshness and rejection helpers."""

from datetime import datetime, timedelta, timezone
from functools import wraps
from typing import Any

from ei.lib.clock import Clock
from ei.lib.node import Reject

TEXT_CONTRACT = {"owner": "shared", "id": "text_message", "version": "0.1"}

SNAPSHOT_CONTRACT = {"owner": "eos", "id": "robot_snapshot@v0.1", "version": "0.1"}
IMAGE_CONTRACT = {"owner": "eos", "id": "image_frame@v0.2", "version": "0.2"}

PART = "ei.cognition.context.part@v0.2"
COMPILER = "ei.cognition.context.compiler@v0.2"


def _port_contract(name: str) -> dict[str, str]:
  if name == "goal":
    return TEXT_CONTRACT
  return {"owner": "ei", "id": name + "-local", "version": "1"}


def rejection(handler):
  @wraps(handler)
  def wrapped(self, value):
    try:
      return handler(self, value)
    except ValueError as error:
      raise Reject(str(error)) from error

  return wrapped


def _fresh(payload: dict[str, Any], clock: Clock, max_age_ms: int) -> None:
  stamp = datetime.fromisoformat(payload["source_time"])
  if stamp.tzinfo is None:
    raise ValueError("context source time requires an offset")
  age = clock.utc_now() - stamp.astimezone(timezone.utc)
  if age < timedelta(0) or age > timedelta(milliseconds=max_age_ms):
    raise ValueError("context source time is stale or in the future")


def _newer(value: dict[str, Any], previous: dict[str, Any] | None) -> None:
  if previous is not None and (
    value["sequence"] <= previous["sequence"]
    or datetime.fromisoformat(value["source_time"])
    < datetime.fromisoformat(previous["source_time"])
    or value["message_id"] == previous["message_id"]
  ):
    raise ValueError("context source sequence or identity is replayed")


def observation_sections(
  snapshot: dict[str, Any], controls: list[dict[str, Any]]
) -> tuple[dict[str, Any], dict[str, Any]]:
  """Separate stable capabilities from transient evidence without choosing a command."""
  members = sorted(snapshot["members"], key=lambda item: item["id"])
  present = {member["id"] for member in members}
  capabilities = {
    "robot_id": snapshot["robot_id"],
    "capabilities": {
      **snapshot.get("capabilities", {}),
      "controls": sorted(controls, key=lambda item: item["id"]),
    },
  }
  evidence = {
    "available_controls": sorted(
      control["id"]
      for control in controls
      if present.issuperset(control.get("prerequisites", []))
    ),
    "observations": members,
    "diagnostics": snapshot.get("diagnostics", []),
    "semantic_status": [semantic_status(member) for member in members],
  }
  return capabilities, evidence


def semantic_status(member: dict[str, Any]) -> dict[str, Any]:
  """Render physical meaning from exact registered types without invented values."""
  payload = member["payload"]
  result: dict[str, Any] = {
    "part_id": member["id"],
    "type": member["type_id"],
    "evidence": "typed_source_value",
  }
  if not isinstance(payload, dict):
    return result
  sample = payload.get("sample", {})
  if isinstance(sample, dict):
    result["source"] = sample
  if member["type_id"] == "pose_state@v0.2":
    result.update(
      evidence="observed",
      meaning="measured Cartesian pose",
      position={"value": payload["position_m"], "unit": "m"},
      orientation={
        "value": payload["orientation_xyzw"],
        "representation": "quaternion_xyzw",
      },
    )
  elif member["type_id"] in {"joint_channels@v0.1", "gripper_state@v0.2"}:
    result.update(
      evidence="observed",
      meaning="measured joint channels; gripper position does not prove a grasp",
      channels=payload["channels"],
    )
  elif member["type_id"] == "joint_state@v0.2":
    result.update(
      evidence="observed",
      meaning="measured revolute joint positions",
      joints=payload["joint_names"],
      positions={"value": payload["position_rad"], "unit": "rad"},
    )
  else:
    result["meaning"] = (
      "typed observation; interpret only explicit payload fields and capability metadata"
    )
  return result
