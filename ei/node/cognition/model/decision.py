"""Node-owned model decision protocol and measured evidence checks."""

from __future__ import annotations

import math
from typing import Any, Literal

from pydantic import BaseModel, ConfigDict, Field, model_validator

from ei.node.cognition.model.compact import parse as parse_compact


class StrictTaskValue(BaseModel):
  model_config = ConfigDict(extra="forbid", strict=True)


class EvidenceCheck(StrictTaskValue):
  member_id: str = Field(min_length=1, max_length=128)
  pointer: str = Field(min_length=1, max_length=256, pattern=r"^/")
  operation: Literal["equals", "near", "at_least", "at_most"]
  value: str | bool | float | int
  tolerance: float = Field(default=0, ge=0, le=1, allow_inf_nan=False)

  @model_validator(mode="after")
  def numeric(self) -> EvidenceCheck:
    if self.operation != "equals" and (
      isinstance(self.value, (bool, str)) or not math.isfinite(self.value)
    ):
      raise ValueError("numeric evidence requires a finite numeric value")
    if isinstance(self.value, float) and not math.isfinite(self.value):
      raise ValueError("nonfinite evidence value")
    return self


class TaskAction(StrictTaskValue):
  control_id: str = Field(min_length=1, max_length=128)
  payload: dict[str, Any]
  checks: list[EvidenceCheck] = Field(default_factory=list, max_length=8)


def declared_checks(
  control: dict[str, Any], payload: dict[str, Any]
) -> list[EvidenceCheck]:
  """Bind adapter-owned completion predicates to this validated command's arguments."""
  metadata = control.get("schema", {}).get("x-isos-command")
  if metadata is not None and (
    not isinstance(metadata, dict)
    or control.get("completion_checks") != metadata.get("completion_checks")
  ):
    raise ValueError(
      "capability completion evidence differs from its registered schema"
    )
  if "completion_checks" not in control:
    return []
  checks = control["completion_checks"]
  if not isinstance(checks, list) or not 1 <= len(checks) <= 8:
    raise ValueError("capability has no qualified completion evidence")
  return [
    EvidenceCheck.model_validate(
      {
        "member_id": check["member_id"],
        "pointer": check["pointer"],
        "operation": "equals",
        "value": payload[check["argument"]],
      }
    )
    for check in checks
  ]


class TaskStep(StrictTaskValue):
  actions: list[TaskAction] = Field(min_length=1, max_length=16)


class TaskDecision(StrictTaskValue):
  protocol: Literal["robot_task/3"]
  request_id: str = Field(min_length=1, max_length=128)
  snapshot_id: str = Field(min_length=1, max_length=128)
  kind: Literal["clarify", "plan", "unsupported", "done"]
  observation: str = Field(min_length=1, max_length=2048)
  message: str = Field(min_length=1, max_length=1024)
  steps: list[TaskStep] = Field(default_factory=list, max_length=16)

  @model_validator(mode="after")
  def exclusive(self) -> TaskDecision:
    if bool(self.steps) != (self.kind == "plan"):
      raise ValueError("only a plan has steps, and a plan must have steps")
    if sum(len(step.actions) for step in self.steps) > 16:
      raise ValueError("plan exceeds total action limit")
    return self


def parse_decision(text: str, key: str, snapshot_id: str) -> TaskDecision:
  if len(text.encode()) > 16000:
    raise ValueError("task answer exceeds text budget")
  value = TaskDecision.model_validate(parse_compact(text))
  if value.request_id != key or value.snapshot_id != snapshot_id:
    raise ValueError("task answer identity does not match current request")
  return value


def evidence_value(snapshot: dict[str, Any], check: EvidenceCheck) -> Any:
  matches = [m for m in snapshot["members"] if m["id"] == check.member_id]
  if len(matches) != 1:
    raise ValueError("required verification member is unavailable")
  value = matches[0]["payload"]
  for token in check.pointer[1:].split("/"):
    if "~" in token.replace("~0", "").replace("~1", ""):
      raise ValueError("invalid evidence pointer escape")
    token = token.replace("~1", "/").replace("~0", "~")
    if isinstance(value, list):
      if not token.isdigit() or str(int(token)) != token:
        raise ValueError("invalid evidence array index")
      value = value[int(token)]
    elif isinstance(value, dict):
      value = value[token]
    else:
      raise TypeError("evidence pointer does not select a scalar")
  if not isinstance(value, (str, bool, int, float)):
    raise TypeError("evidence pointer must select a scalar")
  if isinstance(value, float) and not math.isfinite(value):
    raise ValueError("nonfinite evidence measurement")
  return value


def checks_match(snapshot: dict[str, Any], checks: list[EvidenceCheck]) -> bool:
  try:
    for check in checks:
      observed = evidence_value(snapshot, check)
      if check.operation == "equals":
        if isinstance(observed, bool) != isinstance(check.value, bool):
          return False
        if observed != check.value:
          return False
      else:
        if (
          isinstance(observed, (bool, str))
          or not isinstance(observed, (int, float))
          or not math.isfinite(observed)
        ):
          return False
        expected = float(check.value)
        if check.operation == "near" and abs(observed - expected) > check.tolerance:
          return False
        if check.operation == "at_least" and observed < expected:
          return False
        if check.operation == "at_most" and observed > expected:
          return False
    return True
  except (ValueError, KeyError, IndexError, TypeError):
    return False


def changed_evidence(
  before: dict[str, Any], after: dict[str, Any], checks: list[EvidenceCheck]
) -> bool:
  """A new aggregate snapshot alone cannot prove a new source measurement."""
  for member_id in {check.member_id for check in checks}:
    old = next((m for m in before["members"] if m["id"] == member_id), None)
    new = next((m for m in after["members"] if m["id"] == member_id), None)
    if old is None or new is None:
      return False
    if any(old.get(k) != new.get(k) for k in ("source_node", "source_port", "type_id")):
      return False
    if {k: v for k, v in old.get("cursor", {}).items() if k != "sequence"} != {
      k: v for k, v in new.get("cursor", {}).items() if k != "sequence"
    }:
      return False
    old_sample = old.get("payload", {}).get("sample")
    new_sample = new.get("payload", {}).get("sample")
    if isinstance(old_sample, dict):
      if not isinstance(new_sample, dict) or any(
        old_sample.get(k) != new_sample.get(k) for k in ("clock", "frame_id")
      ):
        return False
      if new_sample.get("sequence", -1) <= old_sample.get("sequence", -1):
        return False
    if new.get("cursor") == old.get("cursor"):
      return False
    old_seq = old.get("cursor", {}).get("sequence")
    new_seq = new.get("cursor", {}).get("sequence")
    if (
      not isinstance(old_seq, int) or not isinstance(new_seq, int) or new_seq <= old_seq
    ):
      return False
  return True


def same_measurements(
  before: dict[str, Any], after: dict[str, Any], checks: list[EvidenceCheck]
) -> bool:
  """Keep a delayed decision inside its declared measurement tolerances."""
  for check in checks:
    old = next(m for m in before["members"] if m["id"] == check.member_id)
    new = next((m for m in after["members"] if m["id"] == check.member_id), None)
    if new is None or any(
      old.get(k) != new.get(k) for k in ("source_node", "source_port", "type_id")
    ):
      return False
    old_sample = old.get("payload", {}).get("sample", {})
    new_sample = new.get("payload", {}).get("sample", {})
    if any(old_sample.get(k) != new_sample.get(k) for k in ("clock", "frame_id")):
      return False
    left, right = evidence_value(before, check), evidence_value(after, check)
    if check.operation == "near":
      if (
        isinstance(left, (str, bool))
        or isinstance(right, (str, bool))
        or abs(left - right) > check.tolerance
      ):
        return False
    elif (
      check.operation in {"at_least", "at_most"}
      and isinstance(left, float)
      and isinstance(right, float)
      and isinstance(check.value, (int, float))
    ):
      # Solver roundoff may vary at rest. Keep both the threshold side and
      # the baseline magnitude fenced, even when the goal is still far away.
      if not math.isclose(left, right, rel_tol=1e-12):
        return False
      if check.operation == "at_least" and (left >= check.value) != (
        right >= check.value
      ):
        return False
      if check.operation == "at_most" and (left <= check.value) != (
        right <= check.value
      ):
        return False
    elif left != right:
      return False
  return True
