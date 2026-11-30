"""Invocation, mission framing, and Link execution results."""

from __future__ import annotations

from typing import Literal

from pydantic import BaseModel, Field

from ei.core.bridge.eos_types import PrimitiveAck

__all__ = ["ActionInvocation", "ExecutionResult", "StepContext"]


class ActionInvocation(BaseModel):
  """One planned primitive plus raw arguments.

  ``action`` is the primitive name (e.g. ``base.velocity``); ``arguments`` is
  the unvalidated body — wire validation belongs to Link and EOS; plan validation belongs to Decision. ``intent`` and ``preconditions`` are the
  optional §3.3 plan metadata the model may attach to an action object: why
  the action exists and what it assumes. Both default empty, so callers that
  construct invocations without them (and the executor) are unchanged.
  """

  action: str = Field(min_length=1)
  action_kind: Literal["primitive", "skill"] = "primitive"
  version: str | None = Field(default=None, min_length=1)
  request_id: str | None = Field(default=None, min_length=1)
  robot_id: str | None = Field(
    default=None,
    min_length=1,
    description="explicit robot binding; never inferred from the action name",
  )
  device_id: str | None = Field(
    default=None,
    description="explicit EOS device target",
  )
  arguments: dict = Field(default_factory=dict)
  intent: str = ""
  preconditions: list[str] = Field(default_factory=list)


class StepContext(BaseModel):
  """Where one invocation sits inside its mission — the executor's call framing.

  ``origin`` is who typed the call: ``"planner"`` (inside a mission, checked
  against the mission table) or ``"operator"`` (typed by a human — origin
  trust, no mission context required; ``mission_id`` stays empty).
  ``step_index`` is 1-based within the mission. Optional on ``execute``:
  context-less calls are treated as operator invocations.
  """

  mission_id: str = ""
  step_index: int = Field(default=1, ge=1)
  origin: Literal["planner", "operator"] = "planner"


class ExecutionResult(BaseModel):
  """Result of preparing and sending one invocation.

  ``admitted=False`` means no transport call was made (for example an unknown
  target or inactive mission). ``admitted=True`` means egress was attempted;
  only the EOS acknowledgement describes its outcome. This is not a safety verdict.
  """

  admitted: bool
  reason: str | None = None
  ack: PrimitiveAck | None = None
