"""Shared direct policy admission and verified-provider invocation."""

from __future__ import annotations

import json
from datetime import datetime, timedelta
from typing import TYPE_CHECKING, Any

from pydantic import Field

from ei.node.node import MAX_BYTES, DirectSettings, _time, validate_value

if TYPE_CHECKING:
  from ei.node.node import IsolatedNode


class PolicySettings(DirectSettings):
  model_resource_id: str = Field(min_length=1, max_length=128)
  shadow_mode: bool = True


def validate_vla(value: dict[str, Any], current: datetime, max_age_ms: int) -> None:
  """Require fresh, aligned image and robot state at the policy boundary."""
  for modality in ("image", "robot_state"):
    stamp = _time(value[modality]["source_time"])
    age = current - stamp
    if age < timedelta(seconds=-1) or age > timedelta(milliseconds=max_age_ms):
      raise ValueError(f"EI {modality} source time is stale or in the future")
    if value[modality]["frame_id"] != value["frame_id"]:
      raise ValueError(f"EI {modality} coordinate frame mismatch")
  robot = value["robot_state"]
  if len(robot["joint_names"]) != len(robot["position_rad"]):
    raise ValueError("EI robot joint names and positions differ in length")


class PolicyHandler:
  """Execute one admitted provider exchange without granting actuator authority."""

  def validate_settings(self, settings: dict[str, Any]) -> None:
    pass

  def process(
    self,
    host: IsolatedNode,
    port: str,
    data_type: str,
    value: dict[str, Any],
    started: float,
    now: datetime,
  ) -> tuple[str, dict[str, Any]]:
    if (
      host._last_input_at is not None
      and started - host._last_input_at < 1 / host.settings.get("max_rate_hz", 20)
    ):
      raise ValueError("EI node rate limit exceeded")
    declaration = host.declaration
    output_type = declaration.output_type
    if port != declaration.input_port or data_type != declaration.input_type:
      raise ValueError("EI node input port or type mismatch")
    assert host._provider is not None
    output = host._provider(host.settings["model_resource_id"], value)
    if (host._clock.monotonic() - started) * 1000 > host.settings.get(
      "deadline_ms", 1000
    ):
      raise ValueError("EI model deadline exceeded")
    if len(
      json.dumps(output, allow_nan=False, separators=(",", ":")).encode()
    ) > host.settings.get("max_output_bytes", MAX_BYTES):
      raise ValueError("EI model output exceeds byte bound")
    validate_value(output_type, output, now=now)
    return output_type, output
