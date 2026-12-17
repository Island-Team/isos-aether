"""Side-effect-free Mission execution gates and controlled terminal coordination."""

from __future__ import annotations

import re
from datetime import datetime
from typing import Literal

from pydantic import BaseModel, ConfigDict, Field, model_validator

from ei.core.mission.records import (
  MissionPhase,
  MissionSession,
  MissionTodoState,
  MissionTurn,
  MissionTurnOutcome,
  MissionTurnRecord,
  MissionTurnState,
)
from ei.lib.compat import StrEnum

__all__ = [
  "MissionCompletionEvidence",
  "MissionDownstreamStatus",
  "MissionGateDecision",
  "MissionGateFence",
  "MissionGateReasonCode",
  "MissionTerminalDecision",
  "MissionTodoCompletionEvidence",
  "apply_verified_completion",
  "coordinate_terminal_status",
  "evaluate_completion_gate",
  "evaluate_frame_gate",
  "evaluate_next_turn_gate",
]

_IDENTITY_PATTERN = r"^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$"
_MAX_FENCE_ACTIONS = 256
_MAX_EVIDENCE_PER_TODO = 16
_MAX_EVIDENCE_TOTAL = 256


class MissionGateReasonCode(StrEnum):
  """Stable reason codes returned by Mission execution gates."""

  ALLOWED = "gate_allowed"
  MISSION_NOT_RUNNING = "mission_not_running"
  ACTIVE_TURN_MISSING = "active_turn_missing"
  ACTIVE_TURN_MISMATCH = "active_turn_mismatch"
  TURN_COUNT_MISMATCH = "turn_count_mismatch"
  TURN_SEQUENCE_INVALID = "turn_sequence_invalid"
  PLAN_MISSING = "plan_missing"
  PLAN_TURN_MISMATCH = "plan_turn_mismatch"
  TODO_PLAN_MISMATCH = "todo_plan_mismatch"
  TODO_FOCUS_MISMATCH = "todo_focus_mismatch"
  UNSETTLED_ACTION = "unsettled_action"
  TURN_BUDGET_INVALID = "turn_budget_invalid"
  TURN_UNSETTLED = "turn_unsettled"
  PREVIOUS_RESULT_MISSING = "previous_result_missing"
  PREVIOUS_RESULT_MISMATCH = "previous_result_mismatch"
  PREVIOUS_OUTCOME_REJECTED = "previous_outcome_rejected"
  PREVIOUS_OUTCOME_FAILED = "previous_outcome_failed"
  PREVIOUS_OUTCOME_UNCERTAIN = "previous_outcome_uncertain"
  PREVIOUS_OUTCOME_STOPPED = "previous_outcome_stopped"
  FRESH_OBSERVATION_MISSING = "fresh_observation_missing"
  GOAL_GENERATION_MISMATCH = "goal_generation_mismatch"
  TURN_BUDGET_EXHAUSTED = "turn_budget_exhausted"
  COMPLETION_EVIDENCE_MISSING = "completion_evidence_missing"
  COMPLETION_IDENTITY_MISMATCH = "completion_identity_mismatch"
  COMPLETION_TODO_EVIDENCE_MISMATCH = "completion_todo_evidence_mismatch"
  COMPLETION_EVIDENCE_UNKNOWN = "completion_evidence_unknown"
  DOWNSTREAM_SUCCEEDED = "downstream_succeeded"
  DOWNSTREAM_REJECTED = "downstream_rejected"
  DOWNSTREAM_FAILED = "downstream_failed"
  DOWNSTREAM_CANCELLED = "downstream_cancelled"
  DOWNSTREAM_TIMED_OUT = "downstream_timed_out"
  DOWNSTREAM_UNKNOWN = "downstream_unknown"
  DOWNSTREAM_CONFIRMED_STOP = "downstream_confirmed_stop"
  DOWNSTREAM_STOP_UNCERTAIN = "downstream_stop_uncertain"


class MissionGateDecision(BaseModel):
  """One bounded, non-authoritative result from a pure Mission gate."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  protocol: Literal["mission_gate_decision/1"] = "mission_gate_decision/1"
  allowed: bool
  reason_code: MissionGateReasonCode
  suggested_phase: MissionPhase | None = None
  detail: str | None = Field(default=None, max_length=512)

  @model_validator(mode="after")
  def _validate_allowed(self) -> MissionGateDecision:
    if self.allowed != (self.reason_code is MissionGateReasonCode.ALLOWED):
      raise ValueError("allowed decisions must use gate_allowed")
    return self


class MissionGateFence(BaseModel):
  """Caller-supplied execution identities that Mission cannot infer itself."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  unsettled_action_ids: list[str] = Field(
    default_factory=list,
    max_length=_MAX_FENCE_ACTIONS,
  )

  @model_validator(mode="after")
  def _validate_actions(self) -> MissionGateFence:
    if len(set(self.unsettled_action_ids)) != len(self.unsettled_action_ids):
      raise ValueError("unsettled action IDs must be unique")
    if any(
      re.fullmatch(_IDENTITY_PATTERN, value) is None
      for value in self.unsettled_action_ids
    ):
      raise ValueError("unsettled action IDs must use bounded Mission identities")
    return self


class MissionTodoCompletionEvidence(BaseModel):
  """Completion evidence for one required Todo."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  todo_id: str = Field(pattern=_IDENTITY_PATTERN)
  evidence_refs: list[str] = Field(min_length=1, max_length=_MAX_EVIDENCE_PER_TODO)

  @model_validator(mode="after")
  def _validate_refs(self) -> MissionTodoCompletionEvidence:
    if len(set(self.evidence_refs)) != len(self.evidence_refs):
      raise ValueError("Todo evidence refs must be unique")
    if any(not value or len(value) > 512 for value in self.evidence_refs):
      raise ValueError("Todo evidence refs must be nonblank and at most 512 characters")
    return self


class MissionCompletionEvidence(BaseModel):
  """Evidence package required for a verified-success completion."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  protocol: Literal["mission_completion_evidence/1"] = "mission_completion_evidence/1"
  run_id: str = Field(pattern=_IDENTITY_PATTERN)
  mission_id: str = Field(pattern=_IDENTITY_PATTERN)
  goal_generation: int = Field(ge=1)
  turn_index: int = Field(ge=1)
  request_id: str = Field(pattern=_IDENTITY_PATTERN)
  plan_revision: int = Field(ge=1)
  plan_sha256: str = Field(pattern=r"^[0-9a-f]{64}$")
  required_todos: list[MissionTodoCompletionEvidence] = Field(
    min_length=1,
    max_length=128,
  )

  @model_validator(mode="after")
  def _validate_bounds(self) -> MissionCompletionEvidence:
    todo_ids = [item.todo_id for item in self.required_todos]
    if len(set(todo_ids)) != len(todo_ids):
      raise ValueError("completion evidence Todo IDs must be unique")
    refs = [ref for item in self.required_todos for ref in item.evidence_refs]
    if len(set(refs)) != len(refs):
      raise ValueError("completion evidence refs must be unique")
    if len(refs) > _MAX_EVIDENCE_TOTAL:
      raise ValueError("completion evidence has too many references")
    return self


class MissionDownstreamStatus(StrEnum):
  """Terminal statuses that may be coordinated into a Mission Turn outcome."""

  SUCCEEDED = "succeeded"
  COMPLETED = "completed"
  REJECTED = "rejected"
  FAILED = "failed"
  CANCELLED = "cancelled"
  TIMED_OUT = "timed_out"
  OUTCOME_UNKNOWN = "outcome_unknown"
  UNKNOWN = "unknown"
  STOPPED = "stopped"
  STOP_UNCERTAIN = "stop_uncertain"


class MissionTerminalDecision(BaseModel):
  """Pure mapping from one downstream terminal status to Mission semantics."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  protocol: Literal["mission_terminal_decision/1"] = "mission_terminal_decision/1"
  status: MissionDownstreamStatus
  outcome: MissionTurnOutcome
  suggested_phase: MissionPhase | None = None
  reason_code: MissionGateReasonCode
  stop_confirmed: bool = False


def _decision(
  reason: MissionGateReasonCode,
  *,
  suggested_phase: MissionPhase | None = None,
  detail: str | None = None,
) -> MissionGateDecision:
  return MissionGateDecision(
    allowed=reason is MissionGateReasonCode.ALLOWED,
    reason_code=reason,
    suggested_phase=suggested_phase,
    detail=detail,
  )


def _same_turn(left: MissionTurn, right: MissionTurn) -> bool:
  return (
    left.mission_id == right.mission_id
    and left.goal_generation == right.goal_generation
    and left.turn_index == right.turn_index
    and left.request_id == right.request_id
  )


def _turn_record(
  session: MissionSession, turn: MissionTurn
) -> MissionTurnRecord | None:
  return next(
    (
      record
      for record in reversed(session.turn_history)
      if _same_turn(record.turn, turn)
    ),
    None,
  )


def evaluate_frame_gate(
  session: MissionSession,
  turn: MissionTurn,
  fence: MissionGateFence | None = None,
) -> MissionGateDecision:
  """Decide whether the active Plan frame may enter downstream execution."""

  if session.phase is not MissionPhase.RUNNING:
    return _decision(
      MissionGateReasonCode.MISSION_NOT_RUNNING,
      suggested_phase=session.phase,
      detail=f"Mission phase is {session.phase.value}",
    )
  if session.active_turn is None:
    return _decision(MissionGateReasonCode.ACTIVE_TURN_MISSING)
  if turn != session.active_turn:
    return _decision(MissionGateReasonCode.ACTIVE_TURN_MISMATCH)
  if session.turn_count != turn.turn_index:
    return _decision(MissionGateReasonCode.TURN_COUNT_MISMATCH)
  if turn.turn_index > session.max_turns:
    return _decision(
      MissionGateReasonCode.TURN_BUDGET_INVALID,
      suggested_phase=MissionPhase.FAILED,
    )
  if turn.turn_index > 1:
    previous = session.last_settled_turn
    if (
      previous is None
      or previous.state is not MissionTurnState.SETTLED
      or previous.turn_index != turn.turn_index - 1
    ):
      return _decision(MissionGateReasonCode.TURN_SEQUENCE_INVALID)

  plan = session.current_plan
  if plan is None:
    return _decision(MissionGateReasonCode.PLAN_MISSING)
  if (
    plan.goal_generation != turn.goal_generation
    or plan.turn_index != turn.turn_index
    or plan.request_id != turn.request_id
    or plan.revision != session.plan_revision
  ):
    return _decision(MissionGateReasonCode.PLAN_TURN_MISMATCH)

  active_todo = session.active_todo
  if active_todo is not None:
    if (
      active_todo.plan_revision != session.plan_revision
      or active_todo.plan_revision != session.todo_plan_revision
    ):
      return _decision(MissionGateReasonCode.TODO_PLAN_MISMATCH)
    attention = session.attention
    if attention is not None and attention.focus_todo_id != active_todo.id:
      return _decision(MissionGateReasonCode.TODO_FOCUS_MISMATCH)

  selected_fence = fence or MissionGateFence()
  if selected_fence.unsettled_action_ids:
    return _decision(
      MissionGateReasonCode.UNSETTLED_ACTION,
      detail=selected_fence.unsettled_action_ids[0],
    )
  return _decision(MissionGateReasonCode.ALLOWED)


def evaluate_next_turn_gate(session: MissionSession) -> MissionGateDecision:
  """Decide whether Mission may open the next Turn."""

  if session.active_turn is not None:
    return _decision(MissionGateReasonCode.TURN_UNSETTLED)
  if session.phase in {MissionPhase.PENDING, MissionPhase.COMPLETED}:
    return _decision(
      MissionGateReasonCode.MISSION_NOT_RUNNING,
      suggested_phase=session.phase,
    )
  settled = session.last_settled_turn
  if settled is None or settled.state is not MissionTurnState.SETTLED:
    return _decision(MissionGateReasonCode.PREVIOUS_RESULT_MISSING)
  if settled.turn_index != session.turn_count:
    return _decision(MissionGateReasonCode.PREVIOUS_RESULT_MISMATCH)

  record = _turn_record(session, settled)
  if record is None:
    return _decision(MissionGateReasonCode.PREVIOUS_RESULT_MISSING)
  if record.run_id != session.run_id:
    return _decision(MissionGateReasonCode.PREVIOUS_RESULT_MISMATCH)
  if record.turn.goal_generation != session.goal.generation:
    return _decision(MissionGateReasonCode.GOAL_GENERATION_MISMATCH)

  plan = session.latest_plan
  if (
    plan is None
    or record.plan_revision != plan.revision
    or record.plan_sha256 != plan.plan_sha256
  ):
    return _decision(MissionGateReasonCode.PREVIOUS_RESULT_MISMATCH)

  if record.outcome is MissionTurnOutcome.REJECTED:
    return _decision(
      MissionGateReasonCode.PREVIOUS_OUTCOME_REJECTED,
      suggested_phase=MissionPhase.FAILED,
    )
  if record.outcome is MissionTurnOutcome.FAILED:
    return _decision(
      MissionGateReasonCode.PREVIOUS_OUTCOME_FAILED,
      suggested_phase=MissionPhase.FAILED,
    )
  if record.outcome is MissionTurnOutcome.UNCERTAIN:
    return _decision(
      MissionGateReasonCode.PREVIOUS_OUTCOME_UNCERTAIN,
      suggested_phase=MissionPhase.UNCERTAIN,
    )
  if record.outcome is MissionTurnOutcome.STOPPED:
    return _decision(
      MissionGateReasonCode.PREVIOUS_OUTCOME_STOPPED,
      suggested_phase=MissionPhase.STOPPED,
    )
  if session.phase is not MissionPhase.RUNNING:
    return _decision(
      MissionGateReasonCode.MISSION_NOT_RUNNING,
      suggested_phase=session.phase,
    )
  if record.action_ids and not record.observation_refs:
    return _decision(MissionGateReasonCode.FRESH_OBSERVATION_MISSING)
  if session.remaining_turns <= 0:
    return _decision(MissionGateReasonCode.TURN_BUDGET_EXHAUSTED)
  return _decision(MissionGateReasonCode.ALLOWED)


def coordinate_terminal_status(
  status: MissionDownstreamStatus,
  *,
  stop_confirmed: bool = False,
) -> MissionTerminalDecision:
  """Map one downstream terminal status without contacting Bridge or EOS."""

  if stop_confirmed and status not in {
    MissionDownstreamStatus.CANCELLED,
    MissionDownstreamStatus.STOPPED,
  }:
    raise ValueError("stop confirmation requires a stopped or cancelled status")

  if status in {
    MissionDownstreamStatus.SUCCEEDED,
    MissionDownstreamStatus.COMPLETED,
  }:
    return MissionTerminalDecision(
      status=status,
      outcome=MissionTurnOutcome.COMPLETED,
      reason_code=MissionGateReasonCode.DOWNSTREAM_SUCCEEDED,
    )
  if status is MissionDownstreamStatus.REJECTED:
    return MissionTerminalDecision(
      status=status,
      outcome=MissionTurnOutcome.REJECTED,
      suggested_phase=MissionPhase.FAILED,
      reason_code=MissionGateReasonCode.DOWNSTREAM_REJECTED,
    )
  if status is MissionDownstreamStatus.FAILED:
    return MissionTerminalDecision(
      status=status,
      outcome=MissionTurnOutcome.FAILED,
      suggested_phase=MissionPhase.FAILED,
      reason_code=MissionGateReasonCode.DOWNSTREAM_FAILED,
    )
  if status is MissionDownstreamStatus.CANCELLED:
    if stop_confirmed:
      return MissionTerminalDecision(
        status=status,
        outcome=MissionTurnOutcome.STOPPED,
        suggested_phase=MissionPhase.STOPPED,
        reason_code=MissionGateReasonCode.DOWNSTREAM_CONFIRMED_STOP,
        stop_confirmed=True,
      )
    return MissionTerminalDecision(
      status=status,
      outcome=MissionTurnOutcome.FAILED,
      suggested_phase=MissionPhase.FAILED,
      reason_code=MissionGateReasonCode.DOWNSTREAM_CANCELLED,
    )
  if status is MissionDownstreamStatus.TIMED_OUT:
    return MissionTerminalDecision(
      status=status,
      outcome=MissionTurnOutcome.UNCERTAIN,
      suggested_phase=MissionPhase.UNCERTAIN,
      reason_code=MissionGateReasonCode.DOWNSTREAM_TIMED_OUT,
    )
  if status in {
    MissionDownstreamStatus.OUTCOME_UNKNOWN,
    MissionDownstreamStatus.UNKNOWN,
    MissionDownstreamStatus.STOP_UNCERTAIN,
  }:
    reason = (
      MissionGateReasonCode.DOWNSTREAM_STOP_UNCERTAIN
      if status is MissionDownstreamStatus.STOP_UNCERTAIN
      else MissionGateReasonCode.DOWNSTREAM_UNKNOWN
    )
    return MissionTerminalDecision(
      status=status,
      outcome=MissionTurnOutcome.UNCERTAIN,
      suggested_phase=MissionPhase.UNCERTAIN,
      reason_code=reason,
    )
  if status is MissionDownstreamStatus.STOPPED:
    if stop_confirmed:
      return MissionTerminalDecision(
        status=status,
        outcome=MissionTurnOutcome.STOPPED,
        suggested_phase=MissionPhase.STOPPED,
        reason_code=MissionGateReasonCode.DOWNSTREAM_CONFIRMED_STOP,
        stop_confirmed=True,
      )
    return MissionTerminalDecision(
      status=status,
      outcome=MissionTurnOutcome.UNCERTAIN,
      suggested_phase=MissionPhase.UNCERTAIN,
      reason_code=MissionGateReasonCode.DOWNSTREAM_STOP_UNCERTAIN,
    )
  raise ValueError(f"unsupported terminal status: {status.value}")


def evaluate_completion_gate(
  session: MissionSession,
  evidence: MissionCompletionEvidence,
) -> MissionGateDecision:
  """Validate a verified-success completion without mutating the Session."""

  if session.phase not in {MissionPhase.RUNNING, MissionPhase.WAITING}:
    return _decision(
      MissionGateReasonCode.MISSION_NOT_RUNNING,
      suggested_phase=session.phase,
    )
  if (
    evidence.run_id != session.run_id
    or evidence.mission_id != session.mission_id
    or evidence.goal_generation != session.goal.generation
  ):
    return _decision(MissionGateReasonCode.COMPLETION_IDENTITY_MISMATCH)
  settled = session.last_settled_turn
  if (
    settled is None
    or evidence.turn_index != settled.turn_index
    or evidence.request_id != settled.request_id
  ):
    return _decision(MissionGateReasonCode.COMPLETION_IDENTITY_MISMATCH)
  plan = session.latest_plan
  if (
    plan is None
    or evidence.plan_revision != plan.revision
    or evidence.plan_sha256 != plan.plan_sha256
  ):
    return _decision(MissionGateReasonCode.COMPLETION_IDENTITY_MISMATCH)
  if session.active_turn is not None:
    return _decision(MissionGateReasonCode.TURN_UNSETTLED)
  if session.active_todo is not None:
    return _decision(MissionGateReasonCode.COMPLETION_TODO_EVIDENCE_MISMATCH)

  required = [
    item
    for item in session.todos
    if item.required and item.plan_revision == session.plan_revision
  ]
  if not required:
    return _decision(MissionGateReasonCode.COMPLETION_EVIDENCE_MISSING)
  if any(item.state is not MissionTodoState.DONE for item in required):
    return _decision(MissionGateReasonCode.COMPLETION_TODO_EVIDENCE_MISMATCH)
  required_ids = {item.id for item in required}
  evidence_ids = {item.todo_id for item in evidence.required_todos}
  if required_ids != evidence_ids:
    return _decision(MissionGateReasonCode.COMPLETION_TODO_EVIDENCE_MISMATCH)

  observed = {
    ref
    for record in session.turn_history
    if record.turn.goal_generation == session.goal.generation
    for ref in record.observation_refs
  }
  evidence_refs = {
    ref for item in evidence.required_todos for ref in item.evidence_refs
  }
  if not evidence_refs <= observed:
    return _decision(MissionGateReasonCode.COMPLETION_EVIDENCE_UNKNOWN)
  return _decision(MissionGateReasonCode.ALLOWED)


def apply_verified_completion(
  session: MissionSession,
  evidence: MissionCompletionEvidence,
  *,
  now: datetime | None = None,
) -> MissionGateDecision:
  """Run the completion gate and set verified success only when it allows."""

  decision = evaluate_completion_gate(session, evidence)
  if not decision.allowed:
    return decision
  session.complete(now=now)
  object.__setattr__(session, "verified_success", True)
  return decision
