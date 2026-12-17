"""Mission records and live history retained by EI cognition."""

from __future__ import annotations

import re
from datetime import datetime, timedelta
from hashlib import sha256
from typing import Any, Literal
from uuid import uuid4

from pydantic import BaseModel, ConfigDict, Field, PrivateAttr, model_validator

from ei.lib.compat import StrEnum


class MissionState(StrEnum):
  """Lifecycle of one admitted order."""

  PENDING = "pending"
  RUNNING = "running"
  SUCCEEDED = "succeeded"
  FAILED = "failed"
  CANCELLED = "cancelled"


class MissionPriorityBand(StrEnum):
  """Operator-selected priority band, independent of the dynamic score."""

  LOW = "low"
  NORMAL = "normal"
  HIGH = "high"
  URGENT = "urgent"


class MissionPhase(StrEnum):
  """Goal-level lifecycle for the Mission working-memory layer."""

  PENDING = "pending"
  RUNNING = "running"
  WAITING = "waiting"
  COMPLETED = "completed"
  FAILED = "failed"
  UNCERTAIN = "uncertain"
  STOPPED = "stopped"


class GoalGenerationState(StrEnum):
  """Lifecycle of one exact goal generation within a Mission."""

  ACTIVE = "active"
  SUPERSEDED = "superseded"
  COMPLETED = "completed"
  FAILED = "failed"
  UNCERTAIN = "uncertain"
  STOPPED = "stopped"


class MissionTurnState(StrEnum):
  """Lifecycle of one model/bridge turn identity."""

  OPEN = "open"
  SETTLED = "settled"


class MissionTurnOutcome(StrEnum):
  """Terminal or safe-stop outcome recorded for one Mission turn."""

  COMPLETED = "completed"
  REJECTED = "rejected"
  FAILED = "failed"
  UNCERTAIN = "uncertain"
  STOPPED = "stopped"


class MissionDomainError(ValueError):
  """Base class for deterministic Mission working-memory errors."""

  code = "mission_domain_error"

  def __init__(self, message: str) -> None:
    self.code = type(self).code
    super().__init__(message)


class MissionPhaseError(MissionDomainError):
  """The requested transition is invalid for the current Mission phase."""

  code = "mission_phase_invalid"


class MissionTurnConflictError(MissionDomainError):
  """A different turn is already active."""

  code = "mission_turn_conflict"


class MissionTurnStaleError(MissionDomainError):
  """A request or settlement does not match the active turn identity."""

  code = "mission_turn_stale"


class MissionGoalConflictError(MissionDomainError):
  """A goal replacement was requested while execution was still active."""

  code = "mission_goal_conflict"


class MissionPlanConflictError(MissionDomainError):
  """A turn attempted to replace its already-recorded raw Plan."""

  code = "mission_plan_conflict"


class MissionPlanLimitError(MissionDomainError):
  """A raw Plan exceeded the Mission-owned byte bound."""

  code = "mission_plan_limit"


class MissionTodoConflictError(MissionDomainError):
  """A working Todo replacement conflicts with active or installed work."""

  code = "mission_todo_conflict"


class MissionTodoLimitError(MissionDomainError):
  """A working Todo document exceeded its bounded item capacity."""

  code = "mission_todo_limit"


class MissionTurnBudgetError(MissionDomainError):
  """Opening another turn would exceed the Mission turn budget."""

  code = "mission_turn_budget_exhausted"


class MissionResultConflictError(MissionDomainError):
  """A normalized result conflicts with the active or retained turn."""

  code = "mission_result_conflict"


class MissionContextLimitError(MissionDomainError):
  """The minimum Mission context cannot fit its configured byte budget."""

  code = "mission_context_limit"


class MissionIdentityLockedError(MissionDomainError):
  """A run identity or turn budget changed after Mission construction."""

  code = "mission_identity_locked"


_MISSION_ID_PATTERN = r"^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$"
_PLAN_MAX_BYTES = 65_536
_PLAN_HISTORY_LIMIT = 64
_PLAN_HISTORY_BYTES = 262_144
_TURN_HISTORY_LIMIT = 64
_TURN_HISTORY_BYTES = 65_536
_TODO_CURRENT_LIMIT = 128
_TODO_HISTORY_LIMIT = 256
_TODO_ACTIVE_STATES = {
  "executing",
  "waiting_receipt",
  "verifying",
}
_WORKING_MEMORY_EVENTS = 64
_WORKING_MEMORY_BYTES = 32_768
_WORKING_MEMORY_TTL = timedelta(minutes=5)
_DEFAULT_MAX_TURNS = 64
_MAX_TURNS = 4_096
_TERMINAL_PHASES = {
  MissionPhase.COMPLETED,
  MissionPhase.FAILED,
  MissionPhase.STOPPED,
}


def _utf8_prefix(text: str, limit: int) -> str:
  """Return the longest UTF-8 prefix that fits exactly within ``limit`` bytes."""

  if limit <= 0:
    return ""
  encoded = text.encode("utf-8")
  if len(encoded) <= limit:
    return text
  return encoded[:limit].decode("utf-8", errors="ignore")


def _json_size(value: BaseModel) -> int:
  """Return the deterministic compact JSON byte size of one domain value."""

  return len(value.model_dump_json().encode("utf-8"))


class MissionGoal(BaseModel):
  """One immutable generation of the operator's requested goal."""

  model_config = ConfigDict(
    extra="forbid",
    frozen=True,
    str_strip_whitespace=True,
  )

  generation: int = Field(ge=1)
  text: str = Field(min_length=1, max_length=4096)
  state: GoalGenerationState = GoalGenerationState.ACTIVE


class MissionTurn(BaseModel):
  """Immutable identity for one bounded Mission turn."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  mission_id: str = Field(pattern=_MISSION_ID_PATTERN)
  goal_generation: int = Field(ge=1)
  turn_index: int = Field(ge=1)
  request_id: str = Field(pattern=_MISSION_ID_PATTERN)
  state: MissionTurnState = MissionTurnState.OPEN


class MissionPlanEnvelope(BaseModel):
  """One immutable, opaque raw Plan output for a Mission turn."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  mission_id: str = Field(pattern=_MISSION_ID_PATTERN)
  goal_generation: int = Field(ge=1)
  turn_index: int = Field(ge=1)
  request_id: str = Field(pattern=_MISSION_ID_PATTERN)
  revision: int = Field(ge=1)
  plan_text: str = Field(min_length=1, max_length=_PLAN_MAX_BYTES)
  size_bytes: int = Field(ge=1, le=_PLAN_MAX_BYTES)
  plan_sha256: str = Field(pattern=r"^[0-9a-f]{64}$")

  @model_validator(mode="after")
  def _validate_plan_identity(self) -> MissionPlanEnvelope:
    if not self.plan_text.strip():
      raise ValueError("Plan output must not be blank")
    encoded = self.plan_text.encode("utf-8")
    if len(encoded) > _PLAN_MAX_BYTES:
      raise ValueError(f"Plan output exceeds {_PLAN_MAX_BYTES} UTF-8 bytes")
    if self.size_bytes != len(encoded):
      raise ValueError("Plan size does not match UTF-8 byte length")
    if self.plan_sha256 != sha256(encoded).hexdigest():
      raise ValueError("Plan SHA-256 does not match raw Plan text")
    return self


class MissionTurnRecord(BaseModel):
  """Bounded execution-history record for one Mission turn."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  run_id: str = Field(pattern=_MISSION_ID_PATTERN)
  turn: MissionTurn
  plan_revision: int | None = Field(default=None, ge=1)
  plan_sha256: str | None = Field(default=None, pattern=r"^[0-9a-f]{64}$")
  todo_id: str | None = Field(default=None, pattern=_MISSION_ID_PATTERN)
  bridge_status: str | None = Field(default=None, max_length=128)
  recorded_at: datetime | None = None
  action_ids: list[str] = Field(default_factory=list)
  receipt_ids: list[str] = Field(default_factory=list)
  observation_refs: list[str] = Field(default_factory=list)
  outcome: MissionTurnOutcome
  reason: str | None = Field(default=None, max_length=512)

  @model_validator(mode="after")
  def _validate_references(self) -> MissionTurnRecord:
    for name, values in (
      ("action_ids", self.action_ids),
      ("receipt_ids", self.receipt_ids),
    ):
      if len(set(values)) != len(values):
        raise ValueError(f"{name} must be unique")
      if any(re.fullmatch(_MISSION_ID_PATTERN, value) is None for value in values):
        raise ValueError(f"{name} must contain valid command identities")
    if len(set(self.observation_refs)) != len(self.observation_refs):
      raise ValueError("observation_refs must be unique")
    if any(not value or len(value) > 512 for value in self.observation_refs):
      raise ValueError("observation_refs must be nonblank and at most 512 characters")
    if self.recorded_at is not None and self.recorded_at.tzinfo is None:
      raise ValueError("Turn result time must be timezone-aware")
    return self


class MissionTurnResult(BaseModel):
  """Normalized execution result consumed by MissionSession.

  This is a Mission-owned domain value. It is deliberately separate from the
  Bridge invocation result and does not carry hardware payloads or routes.
  """

  model_config = ConfigDict(
    extra="forbid",
    frozen=True,
    str_strip_whitespace=True,
  )

  protocol: Literal["mission_turn_result/1"] = "mission_turn_result/1"
  run_id: str = Field(pattern=_MISSION_ID_PATTERN)
  mission_id: str = Field(pattern=_MISSION_ID_PATTERN)
  goal_generation: int = Field(ge=1)
  turn_index: int = Field(ge=1)
  request_id: str = Field(pattern=_MISSION_ID_PATTERN)
  plan_revision: int = Field(ge=1)
  plan_sha256: str = Field(pattern=r"^[0-9a-f]{64}$")
  todo_id: str | None = Field(default=None, pattern=_MISSION_ID_PATTERN)
  outcome: MissionTurnOutcome
  bridge_status: str | None = Field(default=None, max_length=128)
  action_ids: list[str] = Field(default_factory=list)
  receipt_ids: list[str] = Field(default_factory=list)
  observation_refs: list[str] = Field(default_factory=list)
  reason: str | None = Field(default=None, max_length=512)
  recorded_at: datetime

  @model_validator(mode="after")
  def _validate_result(self) -> MissionTurnResult:
    for name, values in (
      ("action_ids", self.action_ids),
      ("receipt_ids", self.receipt_ids),
    ):
      if len(set(values)) != len(values):
        raise ValueError(f"{name} must be unique")
      if any(re.fullmatch(_MISSION_ID_PATTERN, value) is None for value in values):
        raise ValueError(f"{name} must contain valid command identities")
    if len(set(self.observation_refs)) != len(self.observation_refs):
      raise ValueError("observation_refs must be unique")
    if any(not value or len(value) > 512 for value in self.observation_refs):
      raise ValueError("observation_refs must be nonblank and at most 512 characters")
    if self.recorded_at.tzinfo is None:
      raise ValueError("result time must be timezone-aware")
    return self


class MissionTodoState(StrEnum):
  """Execution-independent state of one working Todo item."""

  PENDING = "pending"
  BLOCKED = "blocked"
  READY = "ready"
  EXECUTING = "executing"
  WAITING_RECEIPT = "waiting_receipt"
  VERIFYING = "verifying"
  DONE = "done"
  FAILED = "failed"
  SUPERSEDED = "superseded"


class MissionTodoDraft(BaseModel):
  """Semantic work item supplied from a raw Plan projection."""

  model_config = ConfigDict(
    extra="forbid",
    frozen=True,
    str_strip_whitespace=True,
  )

  id: str = Field(pattern=_MISSION_ID_PATTERN)
  title: str = Field(min_length=1, max_length=512)
  required: bool = False
  after: list[str] = Field(default_factory=list)

  @model_validator(mode="after")
  def _validate_dependencies(self) -> MissionTodoDraft:
    if len(set(self.after)) != len(self.after):
      raise ValueError("Todo dependencies must be unique")
    if self.id in self.after:
      raise ValueError("Todo item cannot depend on itself")
    for dependency in self.after:
      if not re.fullmatch(_MISSION_ID_PATTERN, dependency):
        raise ValueError(f"invalid Todo dependency ID: {dependency!r}")
    return self


class MissionTodoItem(BaseModel):
  """One immutable state snapshot of a working Todo item."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  id: str = Field(pattern=_MISSION_ID_PATTERN)
  plan_revision: int = Field(ge=1)
  source_index: int = Field(ge=1)
  title: str = Field(min_length=1, max_length=512)
  required: bool = False
  after: list[str] = Field(default_factory=list)
  state: MissionTodoState = MissionTodoState.PENDING
  reason: str | None = Field(default=None, max_length=512)


class MissionFocusReason(StrEnum):
  """Deterministic reason for the current Mission attention focus."""

  PENDING = "pending"
  WAITING = "waiting"
  ACTIVE = "active_todo"
  REQUIRED_READY = "required_ready"
  READY = "ready"
  BLOCKED = "blocked"
  NO_READY_WORK = "no_ready_work"
  COMPLETED = "completed"
  FAILED = "failed"
  UNCERTAIN = "uncertain"
  STOPPED = "stopped"


class MissionMemoryKind(StrEnum):
  """Kinds of bounded events retained in Mission working memory."""

  GOAL_RECEIVED = "goal_received"
  PLAN_RECEIVED = "plan_received"
  TODO_READY = "todo_ready"
  TODO_BLOCKED = "todo_blocked"
  ACTION_SUBMITTED = "action_submitted"
  RECEIPT_RECEIVED = "receipt_received"
  OBSERVATION_RECEIVED = "observation_received"
  FOCUS_CHANGED = "focus_changed"
  MISSION_COMPLETED = "mission_completed"
  MISSION_FAILED = "mission_failed"
  MISSION_UNCERTAIN = "mission_uncertain"
  MISSION_STOPPED = "mission_stopped"


class MissionMemoryEvent(BaseModel):
  """One bounded, process-local short-term memory event."""

  model_config = ConfigDict(
    extra="forbid",
    frozen=True,
    str_strip_whitespace=True,
  )

  event_id: str = Field(pattern=_MISSION_ID_PATTERN)
  kind: MissionMemoryKind
  mission_id: str = Field(pattern=_MISSION_ID_PATTERN)
  goal_generation: int = Field(ge=1)
  turn_index: int | None = Field(default=None, ge=1)
  occurred_at: datetime
  salience: int = Field(default=50, ge=0, le=100)
  item_id: str | None = Field(default=None, pattern=_MISSION_ID_PATTERN)
  request_id: str | None = Field(default=None, pattern=_MISSION_ID_PATTERN)
  command_id: str | None = Field(default=None, pattern=_MISSION_ID_PATTERN)
  evidence_ref: str | None = Field(default=None, max_length=512)
  summary: str = Field(default="", max_length=512)

  @model_validator(mode="after")
  def _validate_time(self) -> MissionMemoryEvent:
    if self.occurred_at.tzinfo is None:
      raise ValueError("memory event time must be timezone-aware")
    return self


class MissionAttentionView(BaseModel):
  """Immutable deterministic projection of current Mission attention."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  revision: int = Field(ge=1)
  focus_todo_id: str | None = Field(default=None, pattern=_MISSION_ID_PATTERN)
  focus_reason: MissionFocusReason
  active_todo_id: str | None = Field(default=None, pattern=_MISSION_ID_PATTERN)
  ready_todo_ids: list[str] = Field(default_factory=list)
  blocked_todo_ids: list[str] = Field(default_factory=list)
  recent_memory_ids: list[str] = Field(default_factory=list)
  fresh_evidence_ids: list[str] = Field(default_factory=list)
  omitted_memory_count: int = Field(default=0, ge=0)


class MissionContextBudget(BaseModel):
  """Deterministic limits for one MissionContextView projection."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  total_bytes: int = Field(default=16_384, ge=8_192, le=65_536)
  plan_bytes: int = Field(default=2_048, ge=0, le=8_192)
  reason_bytes: int = Field(default=512, ge=512, le=2_048)
  max_required_todos: int = Field(default=16, ge=0, le=128)
  max_ready_todos: int = Field(default=32, ge=0, le=128)
  max_blocked_todos: int = Field(default=32, ge=0, le=128)
  max_recent_turns: int = Field(default=4, ge=0, le=16)
  max_references_per_turn: int = Field(default=2, ge=0, le=8)
  max_recent_events: int = Field(default=8, ge=0, le=32)


class MissionContextTodo(BaseModel):
  """Bounded focus Todo projection without executable payloads."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  id: str = Field(pattern=_MISSION_ID_PATTERN)
  title: str = Field(min_length=1, max_length=512)
  state: MissionTodoState
  required: bool
  reason: str | None = Field(default=None, max_length=512)


class MissionContextTurn(BaseModel):
  """Bounded recent Turn projection for Mission context."""

  model_config = ConfigDict(extra="forbid", frozen=True)

  request_id: str = Field(pattern=_MISSION_ID_PATTERN)
  goal_generation: int = Field(ge=1)
  turn_index: int = Field(ge=1)
  outcome: MissionTurnOutcome
  plan_revision: int | None = Field(default=None, ge=1)
  plan_sha256: str | None = Field(default=None, pattern=r"^[0-9a-f]{64}$")
  todo_id: str | None = Field(default=None, pattern=_MISSION_ID_PATTERN)
  bridge_status: str | None = Field(default=None, max_length=128)
  recorded_at: datetime | None = None
  action_ids: list[str] = Field(default_factory=list)
  receipt_ids: list[str] = Field(default_factory=list)
  observation_refs: list[str] = Field(default_factory=list)
  reason: str | None = Field(default=None, max_length=512)


class MissionContextView(BaseModel):
  """Deterministic task-facing context produced by MissionSession.

  This value contains no prompt text, image body, hardware payload or
  executable command. A future Node/System adapter may render it for a model
  or convert an opaque Plan through a separate admitted execution route.
  """

  model_config = ConfigDict(extra="forbid", frozen=True)

  protocol: Literal["mission_context/1"] = "mission_context/1"
  revision: int = Field(ge=1)
  run_id: str = Field(pattern=_MISSION_ID_PATTERN)
  mission_id: str = Field(pattern=_MISSION_ID_PATTERN)
  goal_generation: int = Field(ge=1)
  goal: str = Field(min_length=1, max_length=4096)
  turn_count: int = Field(ge=0)
  max_turns: int = Field(ge=1, le=_MAX_TURNS)
  remaining_turns: int = Field(ge=0)
  phase: MissionPhase
  status_reason: str | None = Field(default=None, max_length=2_048)
  attention: MissionAttentionView
  focus_todo: MissionContextTodo | None = None
  required_todo_ids: list[str] = Field(default_factory=list)
  ready_todo_ids: list[str] = Field(default_factory=list)
  blocked_todo_ids: list[str] = Field(default_factory=list)
  plan_revision: int | None = Field(default=None, ge=1)
  plan_sha256: str | None = Field(default=None, pattern=r"^[0-9a-f]{64}$")
  plan_size_bytes: int | None = Field(default=None, ge=1)
  plan_preview: str | None = None
  omitted_plan_bytes: int = Field(default=0, ge=0)
  recent_turns: list[MissionContextTurn] = Field(default_factory=list)
  recent_event_ids: list[str] = Field(default_factory=list)
  omitted_todo_count: int = Field(default=0, ge=0)
  omitted_turn_count: int = Field(default=0, ge=0)
  omitted_event_count: int = Field(default=0, ge=0)
  budget: MissionContextBudget

  @model_validator(mode="after")
  def _validate_context_limits(self) -> MissionContextView:
    if self.remaining_turns != max(0, self.max_turns - self.turn_count):
      raise ValueError("remaining_turns does not match the turn budget")
    if (
      self.plan_preview is not None
      and len(self.plan_preview.encode("utf-8")) > self.budget.plan_bytes
    ):
      raise ValueError("plan_preview exceeds the plan byte budget")
    if (
      self.status_reason is not None
      and len(self.status_reason.encode("utf-8")) > self.budget.reason_bytes
    ):
      raise ValueError("status_reason exceeds the reason byte budget")
    if len(self.required_todo_ids) > self.budget.max_required_todos:
      raise ValueError("required Todo IDs exceed the context budget")
    if len(self.ready_todo_ids) > self.budget.max_ready_todos:
      raise ValueError("ready Todo IDs exceed the context budget")
    if len(self.blocked_todo_ids) > self.budget.max_blocked_todos:
      raise ValueError("blocked Todo IDs exceed the context budget")
    if len(self.recent_turns) > self.budget.max_recent_turns:
      raise ValueError("recent Turns exceed the context budget")
    if len(self.recent_event_ids) > self.budget.max_recent_events:
      raise ValueError("recent events exceed the context budget")
    for turn in self.recent_turns:
      if any(
        len(values) > self.budget.max_references_per_turn
        for values in (
          turn.action_ids,
          turn.receipt_ids,
          turn.observation_refs,
        )
      ):
        raise ValueError("recent Turn references exceed the context budget")
      if (
        turn.reason is not None
        and len(turn.reason.encode("utf-8")) > self.budget.reason_bytes
      ):
        raise ValueError("recent Turn reason exceeds the reason byte budget")
    if (
      self.focus_todo is not None
      and self.focus_todo.reason is not None
      and len(self.focus_todo.reason.encode("utf-8")) > self.budget.reason_bytes
    ):
      raise ValueError("focus Todo reason exceeds the reason byte budget")
    if _json_size(self) > self.budget.total_bytes:
      raise ValueError("MissionContextView exceeds the total byte budget")
    return self


class MissionSession(BaseModel):
  """Process-local Mission lifecycle, goal generation and turn identity.

  This model is separate from the legacy planner ``MissionRecord``. It owns
  task-scoped state and bounded working events without changing the persistent
  Mission memory services, deciding how model Plans are parsed, or defining
  how commands reach EOS.
  """

  model_config = ConfigDict(extra="forbid", validate_assignment=True)

  mission_id: str = Field(pattern=_MISSION_ID_PATTERN)
  run_id: str = Field(pattern=_MISSION_ID_PATTERN)
  max_turns: int = Field(default=_DEFAULT_MAX_TURNS, ge=1, le=_MAX_TURNS)
  phase: MissionPhase = MissionPhase.PENDING
  goal: MissionGoal
  goal_history: list[MissionGoal] = Field(default_factory=list)
  turn_count: int = Field(default=0, ge=0)
  active_turn: MissionTurn | None = None
  last_settled_turn: MissionTurn | None = None
  plan_revision: int = Field(default=0, ge=0)
  plan_history: list[MissionPlanEnvelope] = Field(
    default_factory=list,
    max_length=_PLAN_HISTORY_LIMIT,
  )
  plan_history_omitted: int = Field(default=0, ge=0)
  turn_history: list[MissionTurnRecord] = Field(
    default_factory=list,
    max_length=_TURN_HISTORY_LIMIT,
  )
  turn_history_omitted: int = Field(default=0, ge=0)
  todo_plan_revision: int = Field(default=0, ge=0)
  todos: list[MissionTodoItem] = Field(
    default_factory=list,
    max_length=_TODO_CURRENT_LIMIT,
  )
  todo_history: list[MissionTodoItem] = Field(
    default_factory=list,
    max_length=_TODO_HISTORY_LIMIT,
  )
  working_memory: list[MissionMemoryEvent] = Field(default_factory=list)
  working_memory_omitted: int = Field(default=0, ge=0)
  memory_sequence: int = Field(default=0, ge=0)
  status_reason: str | None = Field(default=None, max_length=512)
  verified_success: bool = False
  _attention_revision: int = PrivateAttr(default=0)
  _attention: MissionAttentionView | None = PrivateAttr(default=None)
  _context_revision: int = PrivateAttr(default=0)
  _context: MissionContextView | None = PrivateAttr(default=None)
  _run_identity: str | None = PrivateAttr(default=None)
  _turn_budget: int | None = PrivateAttr(default=None)

  @classmethod
  def create(
    cls,
    goal: str,
    *,
    mission_id: str | None = None,
    run_id: str,
    max_turns: int = _DEFAULT_MAX_TURNS,
  ) -> MissionSession:
    """Create a pending Mission with generation one and no active turn."""

    selected_id = mission_id or f"mission-{uuid4().hex}"
    return cls(
      mission_id=selected_id,
      run_id=run_id,
      max_turns=max_turns,
      goal=MissionGoal(generation=1, text=goal),
    )

  def model_post_init(self, __context: Any, /) -> None:
    """Freeze the Run identity and Turn budget after construction."""

    self._run_identity = self.run_id
    self._turn_budget = self.max_turns

  def __setattr__(self, name: str, value: Any) -> None:
    if name == "run_id":
      locked = getattr(self, "_run_identity", None)
      if locked is not None and value != locked:
        raise MissionIdentityLockedError(
          "run_id cannot change after Mission construction"
        )
    elif name == "max_turns":
      locked = getattr(self, "_turn_budget", None)
      if locked is not None and value != locked:
        raise MissionIdentityLockedError(
          "max_turns cannot change after Mission construction"
        )
    super().__setattr__(name, value)

  @property
  def attention(self) -> MissionAttentionView | None:
    """Return the current process-local derived Attention snapshot."""

    return self._attention

  @property
  def attention_revision(self) -> int:
    """Return the monotonic revision of the derived Attention snapshot."""

    return self._attention_revision

  @property
  def mission_context(self) -> MissionContextView | None:
    """Return the last process-local MissionContextView projection."""

    return self._context

  @property
  def context_revision(self) -> int:
    """Return the monotonic revision of the derived Mission context."""

    return self._context_revision

  @property
  def remaining_turns(self) -> int:
    """Return the remaining deterministic turn budget."""

    return max(0, self.max_turns - self.turn_count)

  @model_validator(mode="after")
  def _validate_session_consistency(self) -> MissionSession:
    for history in (self.goal_history, self.plan_history, self.turn_history):
      if any(
        getattr(item, "mission_id", self.mission_id) != self.mission_id
        for item in history
      ):
        raise ValueError("Mission history contains another Mission identity")
    if any(record.run_id != self.run_id for record in self.turn_history):
      raise ValueError("Turn history contains another Run identity")
    if self._run_identity is not None and self.run_id != self._run_identity:
      raise ValueError("run_id cannot change after Mission construction")
    if self._turn_budget is not None and self.max_turns != self._turn_budget:
      raise ValueError("max_turns cannot change after Mission construction")
    if self.turn_count > self.max_turns:
      raise ValueError("turn_count exceeds the Mission turn budget")

    plan_revisions = [plan.revision for plan in self.plan_history]
    if plan_revisions != sorted(set(plan_revisions)):
      raise ValueError("Plan history revisions must be unique and ascending")
    if plan_revisions and plan_revisions[-1] != self.plan_revision:
      raise ValueError("latest Plan history revision must equal plan_revision")
    if not plan_revisions and self.plan_revision != 0:
      raise ValueError("plan_revision requires retained Plan history")

    turn_indexes = [record.turn.turn_index for record in self.turn_history]
    if turn_indexes != sorted(set(turn_indexes)):
      raise ValueError("Turn history indexes must be unique and ascending")

    memory_ids = [event.event_id for event in self.working_memory]
    if len(memory_ids) != len(set(memory_ids)):
      raise ValueError("Working Memory event IDs must be unique")
    for event in self.working_memory:
      if event.mission_id != self.mission_id:
        raise ValueError("Working Memory contains another Mission identity")
      if not 1 <= event.goal_generation <= self.goal.generation:
        raise ValueError("Working Memory event has an invalid goal generation")
      if event.turn_index is not None and event.turn_index > self.turn_count:
        raise ValueError("Working Memory event turn index exceeds turn_count")

    if self.active_turn is not None:
      if self.active_turn.mission_id != self.mission_id:
        raise ValueError("active turn belongs to another Mission")
      if self.active_turn.goal_generation != self.goal.generation:
        raise ValueError("active turn does not match the current goal generation")
      if self.phase not in {MissionPhase.RUNNING, MissionPhase.WAITING}:
        raise ValueError("active turn requires running or waiting phase")
      if self.active_turn.turn_index > self.turn_count:
        raise ValueError("active turn index exceeds turn_count")

    if self.last_settled_turn is not None:
      if self.last_settled_turn.mission_id != self.mission_id:
        raise ValueError("last settled turn belongs to another Mission")
      if self.last_settled_turn.turn_index > self.turn_count:
        raise ValueError("settled turn index exceeds turn_count")

    expected_generations = list(range(1, self.goal.generation))
    if [goal.generation for goal in self.goal_history] != expected_generations:
      raise ValueError("goal history generations must be contiguous")
    if self.todos and (
      self.todo_plan_revision == 0
      or any(item.plan_revision != self.todo_plan_revision for item in self.todos)
      or self.todo_plan_revision != self.plan_revision
      or self.todo_plan_revision not in set(plan_revisions)
    ):
      raise ValueError("current Todos must bind the current retained Plan revision")
    todo_ids = [item.id for item in self.todos]
    if len(todo_ids) != len(set(todo_ids)):
      raise ValueError("current Todo IDs must be unique")
    source_indexes = [item.source_index for item in self.todos]
    if source_indexes != list(range(1, len(self.todos) + 1)):
      raise ValueError("current Todos must have contiguous source indexes")
    if self.todos:
      self._validate_todo_drafts(
        [
          MissionTodoDraft(
            id=item.id,
            title=item.title,
            required=item.required,
            after=list(item.after),
          )
          for item in self.todos
        ]
      )
    if (
      sum(
        item.state in {"executing", "waiting_receipt", "verifying"}
        for item in self.todos
      )
      > 1
    ):
      raise ValueError("at most one Todo item may be active")
    if self.verified_success:
      raise ValueError(
        "verified_success requires the future evidence-verified completion entry"
      )
    return self

  def _require_phase(self, *allowed: MissionPhase) -> None:
    if self.phase not in allowed:
      names = ", ".join(item.value for item in allowed)
      raise MissionPhaseError(
        f"Mission phase {self.phase.value!r} does not allow this operation; "
        f"expected one of: {names}"
      )

  def begin(self) -> None:
    """Move a pending Mission into active work."""

    self._require_phase(MissionPhase.PENDING)
    self._attention = None
    self.phase = MissionPhase.RUNNING
    self.status_reason = None

  def wait(self, reason: str) -> None:
    """Pause active work while preserving the Mission and its active turn."""

    self._require_phase(MissionPhase.RUNNING)
    text = reason.strip()
    if not text:
      raise MissionDomainError("wait reason must not be blank")
    self._attention = None
    self.phase = MissionPhase.WAITING
    self.status_reason = text[:512]

  def resume(self) -> None:
    """Resume a waiting Mission."""

    self._require_phase(MissionPhase.WAITING)
    self._attention = None
    self.phase = MissionPhase.RUNNING
    self.status_reason = None

  def open_turn(self) -> MissionTurn:
    """Open one deterministic turn, rejecting a second active turn."""

    self._require_phase(MissionPhase.RUNNING)
    if self.active_turn is not None:
      raise MissionTurnConflictError(
        f"turn {self.active_turn.turn_index} is already active"
      )
    if self.turn_count >= self.max_turns:
      self.fail("turn budget exhausted")
      raise MissionTurnBudgetError(
        f"turn budget exhausted after {self.turn_count} turns"
      )
    next_turn = self.turn_count + 1
    candidate = f"{self.mission_id}.g{self.goal.generation}.t{next_turn}"
    request_id = (
      candidate
      if len(candidate) <= 128
      else f"mission-{sha256(candidate.encode()).hexdigest()}"
    )
    turn = MissionTurn(
      mission_id=self.mission_id,
      goal_generation=self.goal.generation,
      turn_index=next_turn,
      request_id=request_id,
    )
    self.turn_count = next_turn
    self.active_turn = turn
    return turn

  def require_current_turn(self, turn: MissionTurn) -> None:
    """Reject stale, foreign, settled or conflicting turn identities."""

    if self.active_turn is None:
      raise MissionTurnStaleError("Mission has no active turn")
    if turn != self.active_turn:
      raise MissionTurnStaleError(
        "turn identity does not match the active Mission generation or request"
      )

  def _trim_plan_history(self) -> None:
    omitted = 0
    while self.plan_history and (
      len(self.plan_history) > _PLAN_HISTORY_LIMIT
      or sum(plan.size_bytes for plan in self.plan_history) > _PLAN_HISTORY_BYTES
    ):
      self.plan_history.pop(0)
      omitted += 1
    if omitted:
      self.plan_history_omitted += omitted

  def record_plan(
    self,
    turn: MissionTurn,
    plan_text: str,
    *,
    now: datetime | None = None,
  ) -> MissionPlanEnvelope:
    """Record one opaque raw Plan, rejecting replacement within a turn."""

    self._require_phase(MissionPhase.RUNNING)
    self.require_current_turn(turn)
    if not plan_text.strip():
      raise MissionDomainError("Plan output must not be blank")
    encoded = plan_text.encode("utf-8")
    if len(encoded) > _PLAN_MAX_BYTES:
      raise MissionPlanLimitError(
        f"Plan output is {len(encoded)} bytes; maximum is {_PLAN_MAX_BYTES}"
      )

    existing = next(
      (
        plan
        for plan in self.plan_history
        if plan.mission_id == turn.mission_id
        and plan.goal_generation == turn.goal_generation
        and plan.turn_index == turn.turn_index
        and plan.request_id == turn.request_id
      ),
      None,
    )
    if existing is not None:
      if existing.plan_text != plan_text:
        raise MissionPlanConflictError(
          "this turn already recorded a different raw Plan"
        )
      return existing
    if self.active_todo is not None:
      raise MissionPlanConflictError(
        "cannot record a new Plan while a Todo item is still active"
      )
    self._archive_todos("superseded by Plan recording")

    next_revision = self.plan_revision + 1
    envelope = MissionPlanEnvelope(
      mission_id=turn.mission_id,
      goal_generation=turn.goal_generation,
      turn_index=turn.turn_index,
      request_id=turn.request_id,
      revision=next_revision,
      plan_text=plan_text,
      size_bytes=len(encoded),
      plan_sha256=sha256(encoded).hexdigest(),
    )
    self.plan_history.append(envelope)
    self.plan_revision = next_revision
    self._trim_plan_history()
    self._attention = None
    if now is not None:
      self.record_memory(
        MissionMemoryKind.PLAN_RECEIVED,
        now,
        summary=f"Plan revision {envelope.revision}",
        turn=turn,
        request_id=envelope.request_id,
      )
    return envelope

  @property
  def current_plan(self) -> MissionPlanEnvelope | None:
    """Return the raw Plan recorded for the active turn, if any."""

    turn = self.active_turn
    if turn is None:
      return None
    return next(
      (
        plan
        for plan in reversed(self.plan_history)
        if plan.mission_id == turn.mission_id
        and plan.goal_generation == turn.goal_generation
        and plan.turn_index == turn.turn_index
        and plan.request_id == turn.request_id
      ),
      None,
    )

  @property
  def latest_plan(self) -> MissionPlanEnvelope | None:
    """Return the latest retained Plan for the current goal generation."""

    return next(
      (
        plan
        for plan in reversed(self.plan_history)
        if plan.goal_generation == self.goal.generation
      ),
      None,
    )

  @staticmethod
  def _validate_todo_drafts(
    drafts: list[MissionTodoDraft],
  ) -> dict[str, MissionTodoDraft]:
    if len(drafts) > _TODO_CURRENT_LIMIT:
      raise MissionTodoLimitError(f"Todo document exceeds {_TODO_CURRENT_LIMIT} items")
    by_id = {draft.id: draft for draft in drafts}
    if len(by_id) != len(drafts):
      raise MissionTodoConflictError("Todo item IDs must be unique")
    for draft in drafts:
      unknown = [item for item in draft.after if item not in by_id]
      if unknown:
        raise MissionTodoConflictError(
          f"Todo item {draft.id!r} references unknown dependencies: {unknown}"
        )

    visiting: set[str] = set()
    visited: set[str] = set()

    def visit(item_id: str) -> None:
      if item_id in visiting:
        raise MissionTodoConflictError("Todo dependencies contain a cycle")
      if item_id in visited:
        return
      visiting.add(item_id)
      for dependency in by_id[item_id].after:
        visit(dependency)
      visiting.remove(item_id)
      visited.add(item_id)

    for item_id in by_id:
      visit(item_id)
    return by_id

  @staticmethod
  def _todo_signature(drafts: list[MissionTodoDraft]) -> tuple[tuple[object, ...], ...]:
    return tuple(
      (draft.id, draft.title, draft.required, tuple(draft.after)) for draft in drafts
    )

  def _todo_item(self, item_id: str) -> MissionTodoItem:
    item = next(
      (candidate for candidate in self.todos if candidate.id == item_id), None
    )
    if item is None:
      raise MissionTodoConflictError(f"unknown Todo item: {item_id!r}")
    return item

  def _archive_todos(self, reason: str) -> None:
    """Archive the prior Todo projection before Plan or goal replacement."""

    superseded = [
      item.model_copy(
        update={
          "state": (
            item.state
            if item.state in {MissionTodoState.DONE, MissionTodoState.FAILED}
            else MissionTodoState.SUPERSEDED
          ),
          "reason": (
            item.reason
            if item.state in {MissionTodoState.DONE, MissionTodoState.FAILED}
            else reason
          ),
        }
      )
      for item in self.todos
    ]
    self.todo_history.extend(superseded)
    if len(self.todo_history) > _TODO_HISTORY_LIMIT:
      del self.todo_history[: len(self.todo_history) - _TODO_HISTORY_LIMIT]
    self._attention = None
    self.todos = []
    self.todo_plan_revision = 0

  def _set_todo(
    self,
    item_id: str,
    state: MissionTodoState,
    *,
    reason: str | None = None,
  ) -> MissionTodoItem:
    item = self._todo_item(item_id)
    updated = item.model_copy(update={"state": state, "reason": reason})
    self.todos = [
      updated if candidate.id == item_id else candidate for candidate in self.todos
    ]
    return updated

  def replace_todos(
    self,
    turn: MissionTurn,
    plan_revision: int,
    drafts: list[MissionTodoDraft],
    *,
    now: datetime | None = None,
  ) -> tuple[MissionTodoItem, ...]:
    """Install a semantic Todo projection for the current raw Plan."""

    self._require_phase(MissionPhase.RUNNING)
    self.require_current_turn(turn)
    plan = self.current_plan
    if plan is None:
      raise MissionDomainError("record the current raw Plan before installing Todos")
    if plan.revision != plan_revision:
      raise MissionTodoConflictError(
        "Todo projection does not match the current Plan revision"
      )
    by_id = self._validate_todo_drafts(drafts)
    incoming = self._todo_signature(drafts)
    if self.todo_plan_revision == plan_revision:
      current = tuple(
        (item.id, item.title, item.required, tuple(item.after)) for item in self.todos
      )
      if current == incoming:
        return tuple(self.todos)
      raise MissionTodoConflictError(
        "this Plan revision already installed a different Todo projection"
      )
    if self.active_todo is not None:
      raise MissionTodoConflictError("cannot replace Todos while one is still active")

    self._archive_todos(f"superseded by Plan revision {plan_revision}")

    items = [
      MissionTodoItem(
        id=draft.id,
        plan_revision=plan_revision,
        source_index=index,
        title=draft.title,
        required=draft.required,
        after=list(draft.after),
        state=(MissionTodoState.READY if not draft.after else MissionTodoState.BLOCKED),
        reason=(None if not draft.after else "waiting_on: " + ", ".join(draft.after)),
      )
      for index, draft in enumerate(drafts, start=1)
    ]
    self.todos = []
    self.todo_plan_revision = plan_revision
    self.todos = items
    self._refresh_todo_readiness()
    assert {item.id for item in self.todos} == set(by_id)
    self._attention = None
    if now is not None:
      ready = [item.id for item in self.todos if item.state is MissionTodoState.READY]
      blocked = [
        item.id for item in self.todos if item.state is MissionTodoState.BLOCKED
      ]
      if ready:
        self.record_memory(
          MissionMemoryKind.TODO_READY,
          now,
          summary=f"{len(ready)} ready Todo items",
          turn=turn,
        )
      if blocked:
        self.record_memory(
          MissionMemoryKind.TODO_BLOCKED,
          now,
          summary=f"{len(blocked)} blocked Todo items",
          turn=turn,
        )
    return tuple(self.todos)

  @property
  def active_todo(self) -> MissionTodoItem | None:
    """Return the one executing, receipt-waiting or verifying Todo item."""

    return next(
      (item for item in self.todos if item.state.value in _TODO_ACTIVE_STATES),
      None,
    )

  def _note_todo_change(
    self,
    item_id: str,
    *,
    now: datetime | None,
    summary: str,
  ) -> None:
    self._attention = None
    if now is not None:
      self.record_memory(
        MissionMemoryKind.FOCUS_CHANGED,
        now,
        item_id=item_id,
        summary=summary,
      )

  def _refresh_todo_readiness(self) -> None:
    terminal = {MissionTodoState.DONE, MissionTodoState.FAILED}
    by_id = {item.id: item for item in self.todos}
    refreshed: list[MissionTodoItem] = []
    for item in self.todos:
      if item.state in {
        *terminal,
        MissionTodoState.EXECUTING,
        MissionTodoState.WAITING_RECEIPT,
        MissionTodoState.VERIFYING,
        MissionTodoState.SUPERSEDED,
      }:
        refreshed.append(item)
        continue
      failed = [
        dependency
        for dependency in item.after
        if by_id[dependency].state is MissionTodoState.FAILED
      ]
      pending = [
        dependency
        for dependency in item.after
        if by_id[dependency].state is not MissionTodoState.DONE
      ]
      if failed:
        refreshed.append(
          item.model_copy(
            update={
              "state": MissionTodoState.BLOCKED,
              "reason": "dependency_failed: " + ", ".join(failed),
            }
          )
        )
      elif pending:
        refreshed.append(
          item.model_copy(
            update={
              "state": MissionTodoState.BLOCKED,
              "reason": "waiting_on: " + ", ".join(pending),
            }
          )
        )
      else:
        refreshed.append(
          item.model_copy(update={"state": MissionTodoState.READY, "reason": None})
        )
    self.todos = refreshed

  def begin_todo(
    self,
    item_id: str,
    *,
    now: datetime | None = None,
  ) -> MissionTodoItem:
    """Start one ready Todo item while preserving single-active work."""

    self._require_phase(MissionPhase.RUNNING)
    if self.active_todo is not None:
      raise MissionTodoConflictError("another Todo item is already active")
    item = self._todo_item(item_id)
    if item.state is not MissionTodoState.READY:
      raise MissionTodoConflictError(f"Todo item {item_id!r} is not ready")
    item = self._set_todo(item_id, MissionTodoState.EXECUTING)
    self._note_todo_change(item_id, now=now, summary="Todo execution started")
    return item

  def mark_todo_waiting_receipt(
    self,
    item_id: str,
    *,
    now: datetime | None = None,
  ) -> MissionTodoItem:
    """Wait for the matching downstream result of one executing item."""

    item = self._todo_item(item_id)
    if item.state is not MissionTodoState.EXECUTING:
      raise MissionTodoConflictError("Todo item is not executing")
    item = self._set_todo(item_id, MissionTodoState.WAITING_RECEIPT)
    self._note_todo_change(item_id, now=now, summary="Todo waiting for receipt")
    return item

  def mark_todo_verifying(
    self,
    item_id: str,
    *,
    now: datetime | None = None,
  ) -> MissionTodoItem:
    """Require explicit evidence before considering one item done."""

    item = self._todo_item(item_id)
    if item.state not in {
      MissionTodoState.EXECUTING,
      MissionTodoState.WAITING_RECEIPT,
    }:
      raise MissionTodoConflictError("Todo item is not awaiting verification")
    item = self._set_todo(item_id, MissionTodoState.VERIFYING)
    self._note_todo_change(item_id, now=now, summary="Todo verification required")
    return item

  def complete_todo(
    self,
    item_id: str,
    *,
    now: datetime | None = None,
  ) -> MissionTodoItem:
    """Complete one active item and unlock dependent work."""

    item = self._todo_item(item_id)
    if item.state is not MissionTodoState.VERIFYING:
      raise MissionTodoConflictError("Todo item has not reached verification")
    completed = self._set_todo(item_id, MissionTodoState.DONE)
    self._refresh_todo_readiness()
    self._note_todo_change(item_id, now=now, summary="Todo completed")
    return completed

  def fail_todo(
    self,
    item_id: str,
    reason: str,
    *,
    now: datetime | None = None,
  ) -> MissionTodoItem:
    """Fail one active item and keep dependent work blocked."""

    item = self._todo_item(item_id)
    if item.state not in {
      MissionTodoState.EXECUTING,
      MissionTodoState.WAITING_RECEIPT,
      MissionTodoState.VERIFYING,
    }:
      raise MissionTodoConflictError("Todo item is not active")
    failed = self._set_todo(
      item_id,
      MissionTodoState.FAILED,
      reason=reason.strip()[:512] or "Todo item failed",
    )
    self._refresh_todo_readiness()
    self._note_todo_change(item_id, now=now, summary=failed.reason or "Todo failed")
    return failed

  @staticmethod
  def _require_aware(now: datetime) -> None:
    if now.tzinfo is None:
      raise MissionDomainError("working-memory time must be timezone-aware")

  @staticmethod
  def _default_salience(kind: MissionMemoryKind) -> int:
    return {
      MissionMemoryKind.GOAL_RECEIVED: 100,
      MissionMemoryKind.MISSION_UNCERTAIN: 100,
      MissionMemoryKind.MISSION_STOPPED: 100,
      MissionMemoryKind.MISSION_COMPLETED: 90,
      MissionMemoryKind.MISSION_FAILED: 90,
      MissionMemoryKind.RECEIPT_RECEIVED: 80,
      MissionMemoryKind.ACTION_SUBMITTED: 70,
      MissionMemoryKind.OBSERVATION_RECEIVED: 60,
      MissionMemoryKind.TODO_READY: 50,
      MissionMemoryKind.TODO_BLOCKED: 40,
      MissionMemoryKind.PLAN_RECEIVED: 30,
      MissionMemoryKind.FOCUS_CHANGED: 20,
    }[kind]

  @staticmethod
  def _memory_bytes(event: MissionMemoryEvent) -> int:
    return len(event.model_dump_json().encode("utf-8"))

  def _trim_working_memory(self, now: datetime) -> None:
    cutoff = now - _WORKING_MEMORY_TTL
    kept = [event for event in self.working_memory if event.occurred_at >= cutoff]
    omitted = len(self.working_memory) - len(kept)
    while kept and (
      len(kept) > _WORKING_MEMORY_EVENTS
      or sum(self._memory_bytes(event) for event in kept) > _WORKING_MEMORY_BYTES
    ):
      kept.pop(0)
      omitted += 1
    if omitted:
      self.working_memory_omitted += omitted
    self.working_memory = kept

  def record_memory(
    self,
    kind: MissionMemoryKind,
    now: datetime,
    *,
    summary: str = "",
    salience: int | None = None,
    turn: MissionTurn | None = None,
    item_id: str | None = None,
    request_id: str | None = None,
    command_id: str | None = None,
    evidence_ref: str | None = None,
  ) -> MissionMemoryEvent:
    """Append one bounded mission-relevant short-term memory event."""

    self._require_aware(now)
    if item_id is not None and not any(item.id == item_id for item in self.todos):
      raise MissionTodoConflictError(f"unknown Todo item: {item_id!r}")
    next_sequence = self.memory_sequence + 1
    candidate = f"{self.mission_id}.m{next_sequence}"
    event_id = (
      candidate
      if len(candidate) <= 128
      else f"mission-{sha256(candidate.encode()).hexdigest()}"
    )
    event = MissionMemoryEvent(
      event_id=event_id,
      kind=kind,
      mission_id=self.mission_id,
      goal_generation=self.goal.generation,
      turn_index=turn.turn_index if turn is not None else None,
      occurred_at=now,
      salience=(self._default_salience(kind) if salience is None else salience),
      item_id=item_id,
      request_id=request_id or (turn.request_id if turn is not None else None),
      command_id=command_id,
      evidence_ref=evidence_ref,
      summary=summary,
    )
    self.memory_sequence = next_sequence
    self.working_memory.append(event)
    self._trim_working_memory(now)
    self.recompute_attention(now)
    return event

  def recompute_attention(self, now: datetime) -> MissionAttentionView:
    """Recompute the deterministic focus, ready set and recent memory view."""

    self._require_aware(now)
    self._trim_working_memory(now)
    generation_events = [
      event
      for event in self.working_memory
      if event.goal_generation == self.goal.generation
    ]
    recent_memory_ids = [event.event_id for event in generation_events[-8:]]
    evidence_ids = list(
      dict.fromkeys(
        event.evidence_ref
        for event in reversed(generation_events)
        if event.kind is MissionMemoryKind.OBSERVATION_RECEIVED
        and event.evidence_ref is not None
      )
    )[:8]
    ready = [item.id for item in self.todos if item.state is MissionTodoState.READY]
    blocked = [item.id for item in self.todos if item.state is MissionTodoState.BLOCKED]
    active = self.active_todo
    focus_id: str | None = None
    if self.phase is MissionPhase.RUNNING:
      if active is not None:
        focus_id = active.id
        reason = MissionFocusReason.ACTIVE
      elif any(
        item.state is MissionTodoState.READY and item.required for item in self.todos
      ):
        focus_id = next(
          item.id
          for item in self.todos
          if item.state is MissionTodoState.READY and item.required
        )
        reason = MissionFocusReason.REQUIRED_READY
      elif ready:
        focus_id = ready[0]
        reason = MissionFocusReason.READY
      elif blocked:
        reason = MissionFocusReason.BLOCKED
      else:
        reason = MissionFocusReason.NO_READY_WORK
    else:
      reason = {
        MissionPhase.PENDING: MissionFocusReason.PENDING,
        MissionPhase.WAITING: MissionFocusReason.WAITING,
        MissionPhase.COMPLETED: MissionFocusReason.COMPLETED,
        MissionPhase.FAILED: MissionFocusReason.FAILED,
        MissionPhase.UNCERTAIN: MissionFocusReason.UNCERTAIN,
        MissionPhase.STOPPED: MissionFocusReason.STOPPED,
      }.get(self.phase, MissionFocusReason.PENDING)

    candidate = MissionAttentionView(
      revision=max(1, self._attention_revision),
      focus_todo_id=focus_id,
      focus_reason=reason,
      active_todo_id=(
        active.id if active is not None and self.phase is MissionPhase.RUNNING else None
      ),
      ready_todo_ids=ready,
      blocked_todo_ids=blocked,
      recent_memory_ids=recent_memory_ids,
      fresh_evidence_ids=evidence_ids,
      omitted_memory_count=self.working_memory_omitted,
    )
    if self._attention is None or candidate.model_copy(
      update={"revision": 1}
    ) != self._attention.model_copy(update={"revision": 1}):
      self._attention_revision += 1
      candidate = candidate.model_copy(update={"revision": self._attention_revision})
      self._attention = candidate
    else:
      candidate = self._attention
    return candidate

  def build_mission_context(
    self,
    now: datetime,
    *,
    budget: MissionContextBudget | None = None,
  ) -> MissionContextView:
    """Build one deterministic, bounded task-facing Mission context."""

    self._require_aware(now)
    selected_budget = budget or MissionContextBudget()
    attention = self.recompute_attention(now)
    plan = self.current_plan or self.latest_plan
    focus = (
      next(
        (item for item in self.todos if item.id == attention.focus_todo_id),
        None,
      )
      if attention.focus_todo_id is not None
      else None
    )
    focus_todo = (
      MissionContextTodo(
        id=focus.id,
        title=focus.title,
        state=focus.state,
        required=focus.required,
        reason=(
          _utf8_prefix(focus.reason, selected_budget.reason_bytes)
          if focus.reason is not None
          else None
        ),
      )
      if focus is not None
      else None
    )
    required_ids = [
      item.id
      for item in self.todos
      if item.required and item.state is not MissionTodoState.DONE
    ][: selected_budget.max_required_todos]
    ready_ids = list(attention.ready_todo_ids[: selected_budget.max_ready_todos])
    blocked_ids = list(attention.blocked_todo_ids[: selected_budget.max_blocked_todos])

    if plan is None:
      plan_preview = None
      plan_revision = None
      plan_sha256 = None
      plan_size_bytes = None
      omitted_plan_bytes = 0
    else:
      plan_preview = _utf8_prefix(plan.plan_text, selected_budget.plan_bytes)
      plan_revision = plan.revision
      plan_sha256 = plan.plan_sha256
      plan_size_bytes = plan.size_bytes
      omitted_plan_bytes = plan.size_bytes - len(plan_preview.encode("utf-8"))

    recent_records = (
      self.turn_history[-selected_budget.max_recent_turns :]
      if selected_budget.max_recent_turns
      else []
    )
    recent_turns = [
      MissionContextTurn(
        request_id=record.turn.request_id,
        goal_generation=record.turn.goal_generation,
        turn_index=record.turn.turn_index,
        outcome=record.outcome,
        plan_revision=record.plan_revision,
        plan_sha256=record.plan_sha256,
        todo_id=record.todo_id,
        bridge_status=record.bridge_status,
        recorded_at=record.recorded_at,
        action_ids=record.action_ids[: selected_budget.max_references_per_turn],
        receipt_ids=record.receipt_ids[: selected_budget.max_references_per_turn],
        observation_refs=record.observation_refs[
          : selected_budget.max_references_per_turn
        ],
        reason=(
          _utf8_prefix(record.reason, selected_budget.reason_bytes)
          if record.reason is not None
          else None
        ),
      )
      for record in recent_records
    ]
    recent_event_ids = (
      list(attention.recent_memory_ids[-selected_budget.max_recent_events :])
      if selected_budget.max_recent_events
      else []
    )
    bounded_attention = attention.model_copy(
      update={
        "ready_todo_ids": ready_ids,
        "blocked_todo_ids": blocked_ids,
        "recent_memory_ids": recent_event_ids,
        "fresh_evidence_ids": attention.fresh_evidence_ids[
          : selected_budget.max_recent_events
        ],
      }
    )
    status_reason = (
      _utf8_prefix(self.status_reason, selected_budget.reason_bytes)
      if self.status_reason is not None
      else None
    )
    next_revision = max(1, self._context_revision + 1)

    def omitted_todos(
      current_focus: MissionContextTodo | None,
      required: list[str],
      ready: list[str],
      blocked: list[str],
    ) -> int:
      represented = {
        *required,
        *ready,
        *blocked,
        *(([current_focus.id]) if current_focus is not None else []),
      }
      return max(0, len(self.todos) - len(represented))

    omitted_todo_count = omitted_todos(focus_todo, required_ids, ready_ids, blocked_ids)
    omitted_turn_count = (
      self.turn_history_omitted + len(self.turn_history) - len(recent_turns)
    )
    omitted_event_count = (
      attention.omitted_memory_count
      + len(attention.recent_memory_ids)
      - len(recent_event_ids)
    )
    draft = MissionContextView.model_construct(
      revision=next_revision,
      run_id=self.run_id,
      mission_id=self.mission_id,
      goal_generation=self.goal.generation,
      goal=self.goal.text,
      turn_count=self.turn_count,
      max_turns=self.max_turns,
      remaining_turns=max(0, self.max_turns - self.turn_count),
      phase=self.phase,
      status_reason=status_reason,
      attention=bounded_attention,
      focus_todo=focus_todo,
      required_todo_ids=required_ids,
      ready_todo_ids=ready_ids,
      blocked_todo_ids=blocked_ids,
      plan_revision=plan_revision,
      plan_sha256=plan_sha256,
      plan_size_bytes=plan_size_bytes,
      plan_preview=plan_preview,
      omitted_plan_bytes=omitted_plan_bytes,
      recent_turns=recent_turns,
      recent_event_ids=recent_event_ids,
      omitted_todo_count=omitted_todo_count,
      omitted_turn_count=omitted_turn_count,
      omitted_event_count=omitted_event_count,
      budget=selected_budget,
    )

    while _json_size(draft) > selected_budget.total_bytes:
      if draft.plan_preview:
        draft = draft.model_copy(
          update={
            "plan_preview": None,
            "omitted_plan_bytes": draft.plan_size_bytes or 0,
          }
        )
      elif draft.recent_turns:
        draft = draft.model_copy(
          update={
            "recent_turns": draft.recent_turns[1:],
            "omitted_turn_count": (draft.omitted_turn_count + 1),
          }
        )
      elif draft.recent_event_ids:
        draft = draft.model_copy(
          update={
            "recent_event_ids": draft.recent_event_ids[1:],
            "omitted_event_count": draft.omitted_event_count + 1,
          }
        )
      elif draft.blocked_todo_ids:
        draft = draft.model_copy(
          update={
            "blocked_todo_ids": draft.blocked_todo_ids[1:],
            "omitted_todo_count": omitted_todos(
              draft.focus_todo,
              draft.required_todo_ids,
              draft.ready_todo_ids,
              draft.blocked_todo_ids[1:],
            ),
          }
        )
      elif draft.ready_todo_ids:
        draft = draft.model_copy(
          update={
            "ready_todo_ids": draft.ready_todo_ids[1:],
            "omitted_todo_count": omitted_todos(
              draft.focus_todo,
              draft.required_todo_ids,
              draft.ready_todo_ids[1:],
              draft.blocked_todo_ids,
            ),
          }
        )
      elif draft.required_todo_ids:
        draft = draft.model_copy(
          update={
            "required_todo_ids": draft.required_todo_ids[1:],
            "omitted_todo_count": omitted_todos(
              draft.focus_todo,
              draft.required_todo_ids[1:],
              draft.ready_todo_ids,
              draft.blocked_todo_ids,
            ),
          }
        )
      elif draft.focus_todo is not None:
        draft = draft.model_copy(
          update={
            "focus_todo": None,
            "omitted_todo_count": omitted_todos(
              None,
              draft.required_todo_ids,
              draft.ready_todo_ids,
              draft.blocked_todo_ids,
            ),
          }
        )
      else:
        raise MissionContextLimitError(
          "minimum Mission context exceeds the configured byte budget"
        )

    candidate = MissionContextView.model_validate(draft.model_dump())
    normalized = candidate.model_copy(update={"revision": 1})
    if self._context is not None and normalized == self._context.model_copy(
      update={"revision": 1}
    ):
      candidate = self._context
    else:
      self._context_revision = next_revision
      self._context = candidate
    self._context = candidate
    return candidate

  def _find_turn_record(self, turn: MissionTurn) -> MissionTurnRecord | None:
    return next(
      (record for record in self.turn_history if record.turn == turn),
      None,
    )

  def _trim_turn_history(self) -> None:
    omitted = 0
    while self.turn_history and (
      len(self.turn_history) > _TURN_HISTORY_LIMIT
      or sum(
        len(record.model_dump_json().encode("utf-8")) for record in self.turn_history
      )
      > _TURN_HISTORY_BYTES
    ):
      self.turn_history.pop(0)
      omitted += 1
    if omitted:
      self.turn_history_omitted += omitted

  def _record_turn(
    self,
    turn: MissionTurn,
    *,
    outcome: MissionTurnOutcome,
    reason: str | None,
    plan_revision: int | None,
    bridge_status: str | None,
    action_ids: tuple[str, ...],
    receipt_ids: tuple[str, ...],
    observation_refs: tuple[str, ...],
    todo_id: str | None = None,
    recorded_at: datetime | None = None,
  ) -> MissionTurnRecord:
    identity = turn.model_copy(update={"state": MissionTurnState.OPEN})
    if plan_revision is None:
      current = self.current_plan
      if current is not None and current.turn_index == turn.turn_index:
        plan_revision = current.revision
    if plan_revision is not None and not any(
      plan.goal_generation == turn.goal_generation
      and plan.turn_index == turn.turn_index
      and plan.request_id == turn.request_id
      and plan.revision == plan_revision
      for plan in self.plan_history
    ):
      raise MissionPlanConflictError(
        "turn history references a Plan not retained for this turn"
      )
    plan_sha256 = None
    if plan_revision is not None:
      plan = next(plan for plan in self.plan_history if plan.revision == plan_revision)
      plan_sha256 = plan.plan_sha256
    record = MissionTurnRecord(
      run_id=self.run_id,
      turn=identity,
      plan_revision=plan_revision,
      plan_sha256=plan_sha256,
      todo_id=todo_id,
      bridge_status=bridge_status,
      recorded_at=recorded_at,
      action_ids=list(action_ids),
      receipt_ids=list(receipt_ids),
      observation_refs=list(observation_refs),
      outcome=outcome,
      reason=reason.strip()[:512] if reason else None,
    )
    self.turn_history.append(record)
    self._trim_turn_history()
    settled = identity.model_copy(update={"state": MissionTurnState.SETTLED})
    self.last_settled_turn = settled
    self.active_turn = None
    return record

  def settle_turn(
    self,
    turn: MissionTurn,
    *,
    outcome: MissionTurnOutcome = MissionTurnOutcome.COMPLETED,
    reason: str | None = None,
    plan_revision: int | None = None,
    todo_id: str | None = None,
    bridge_status: str | None = None,
    recorded_at: datetime | None = None,
    action_ids: tuple[str, ...] = (),
    receipt_ids: tuple[str, ...] = (),
    observation_refs: tuple[str, ...] = (),
  ) -> MissionTurnRecord:
    """Settle the current turn with bounded execution history."""

    identity = turn.model_copy(update={"state": MissionTurnState.OPEN})
    existing = self._find_turn_record(identity)
    if existing is not None:
      if (
        outcome is MissionTurnOutcome.COMPLETED
        and reason is None
        and plan_revision is None
        and todo_id is None
        and bridge_status is None
        and recorded_at is None
        and not action_ids
        and not receipt_ids
        and not observation_refs
      ):
        return existing
      if (
        existing.outcome is outcome
        and existing.reason == (reason.strip()[:512] if reason else None)
        and (plan_revision is None or existing.plan_revision == plan_revision)
        and (todo_id is None or existing.todo_id == todo_id)
        and existing.bridge_status == bridge_status
        and (recorded_at is None or existing.recorded_at == recorded_at)
        and tuple(existing.action_ids) == action_ids
        and tuple(existing.receipt_ids) == receipt_ids
        and tuple(existing.observation_refs) == observation_refs
      ):
        return existing
      raise MissionTurnConflictError("turn settlement conflicts with retained history")
    self.require_current_turn(identity)
    return self._record_turn(
      identity,
      outcome=outcome,
      reason=reason,
      plan_revision=plan_revision,
      todo_id=todo_id,
      bridge_status=bridge_status,
      recorded_at=recorded_at,
      action_ids=action_ids,
      receipt_ids=receipt_ids,
      observation_refs=observation_refs,
    )

  def _result_matches_record(
    self, result: MissionTurnResult, record: MissionTurnRecord
  ) -> bool:
    return (
      record.run_id == result.run_id
      and record.turn.mission_id == result.mission_id
      and record.turn.goal_generation == result.goal_generation
      and record.turn.turn_index == result.turn_index
      and record.turn.request_id == result.request_id
      and record.plan_revision == result.plan_revision
      and record.plan_sha256 == result.plan_sha256
      and record.todo_id == result.todo_id
      and record.outcome is result.outcome
      and record.bridge_status == result.bridge_status
      and record.recorded_at == result.recorded_at
      and tuple(record.action_ids) == tuple(result.action_ids)
      and tuple(record.receipt_ids) == tuple(result.receipt_ids)
      and tuple(record.observation_refs) == tuple(result.observation_refs)
      and record.reason == (result.reason.strip()[:512] if result.reason else None)
    )

  def apply_turn_result(
    self,
    result: MissionTurnResult,
    *,
    now: datetime | None = None,
  ) -> MissionTurnRecord:
    """Atomically validate and apply one normalized Turn result."""

    turn = MissionTurn(
      mission_id=result.mission_id,
      goal_generation=result.goal_generation,
      turn_index=result.turn_index,
      request_id=result.request_id,
    )
    existing = self._find_turn_record(turn)
    if existing is not None:
      if self._result_matches_record(result, existing):
        return existing
      raise MissionResultConflictError(
        "result conflicts with the retained settlement for this Turn"
      )

    self._require_phase(MissionPhase.RUNNING, MissionPhase.WAITING)
    if result.run_id != self.run_id:
      raise MissionResultConflictError("result belongs to another Run")
    self.require_current_turn(turn)
    plan = self.current_plan
    if (
      plan is None
      or plan.revision != result.plan_revision
      or plan.plan_sha256 != result.plan_sha256
    ):
      raise MissionResultConflictError(
        "result does not match the current opaque Plan snapshot"
      )

    active_todo = self.active_todo
    if active_todo is None:
      if result.todo_id is not None:
        raise MissionTodoConflictError("result references a non-active Todo")
    else:
      if result.todo_id != active_todo.id:
        raise MissionTodoConflictError(
          "result must bind the current active Todo identity"
        )
      if active_todo.plan_revision != result.plan_revision:
        raise MissionTodoConflictError(
          "active Todo does not belong to the result Plan revision"
        )

    if result.outcome is MissionTurnOutcome.COMPLETED and result.todo_id is not None:
      self.mark_todo_verifying(result.todo_id)
    elif (
      result.outcome
      in {
        MissionTurnOutcome.REJECTED,
        MissionTurnOutcome.FAILED,
      }
      and result.todo_id is not None
    ):
      self.fail_todo(result.todo_id, result.reason or result.outcome.value)
    elif result.outcome in {
      MissionTurnOutcome.UNCERTAIN,
      MissionTurnOutcome.STOPPED,
    }:
      self._abort_active_todo(result.reason or result.outcome.value)

    if result.outcome in {
      MissionTurnOutcome.COMPLETED,
      MissionTurnOutcome.REJECTED,
      MissionTurnOutcome.FAILED,
    }:
      record = self.settle_turn(
        turn,
        outcome=result.outcome,
        reason=result.reason,
        plan_revision=result.plan_revision,
        todo_id=result.todo_id,
        bridge_status=result.bridge_status,
        recorded_at=result.recorded_at,
        action_ids=tuple(result.action_ids),
        receipt_ids=tuple(result.receipt_ids),
        observation_refs=tuple(result.observation_refs),
      )
    else:
      record = self._record_turn(
        turn,
        outcome=result.outcome,
        reason=result.reason,
        plan_revision=result.plan_revision,
        bridge_status=result.bridge_status,
        action_ids=tuple(result.action_ids),
        receipt_ids=tuple(result.receipt_ids),
        observation_refs=tuple(result.observation_refs),
        todo_id=result.todo_id,
        recorded_at=result.recorded_at,
      )
    if result.outcome is MissionTurnOutcome.UNCERTAIN:
      self._attention = None
      self.phase = MissionPhase.UNCERTAIN
      self.goal = self.goal.model_copy(update={"state": GoalGenerationState.UNCERTAIN})
      self.status_reason = result.reason or "turn outcome uncertain"
    elif result.outcome is MissionTurnOutcome.STOPPED:
      self._attention = None
      self.phase = MissionPhase.STOPPED
      self.goal = self.goal.model_copy(update={"state": GoalGenerationState.STOPPED})
      self.status_reason = result.reason or "turn stopped"

    if now is not None:
      kind = {
        MissionTurnOutcome.COMPLETED: MissionMemoryKind.RECEIPT_RECEIVED,
        MissionTurnOutcome.REJECTED: MissionMemoryKind.RECEIPT_RECEIVED,
        MissionTurnOutcome.FAILED: MissionMemoryKind.RECEIPT_RECEIVED,
        MissionTurnOutcome.UNCERTAIN: MissionMemoryKind.MISSION_UNCERTAIN,
        MissionTurnOutcome.STOPPED: MissionMemoryKind.MISSION_STOPPED,
      }[result.outcome]
      self.record_memory(
        kind,
        now,
        summary=f"Turn {result.turn_index} {result.outcome.value}",
        turn=turn,
        command_id=result.action_ids[0] if result.action_ids else None,
        evidence_ref=result.observation_refs[0] if result.observation_refs else None,
      )
    return record

  def replace_goal(
    self,
    goal: str,
    *,
    now: datetime | None = None,
  ) -> MissionGoal:
    """Start the next goal generation after the prior turn has settled."""

    self._require_phase(
      MissionPhase.PENDING,
      MissionPhase.RUNNING,
      MissionPhase.WAITING,
    )
    if self.active_turn is not None:
      raise MissionGoalConflictError(
        "cannot replace a goal while its turn is still active"
      )
    if self.active_todo is not None:
      raise MissionGoalConflictError(
        "cannot replace a goal while a Todo item is still active"
      )
    superseded = self.goal.model_copy(update={"state": GoalGenerationState.SUPERSEDED})
    self.goal_history.append(superseded)
    next_generation = self.goal.generation + 1
    self.goal = MissionGoal(generation=next_generation, text=goal)
    self._archive_todos("superseded by goal generation replacement")
    self.status_reason = None
    if now is not None:
      self.record_memory(
        MissionMemoryKind.GOAL_RECEIVED,
        now,
        summary=f"Goal generation {next_generation} accepted",
      )
    return self.goal

  @property
  def terminal(self) -> bool:
    """Whether this Mission cannot accept another lifecycle transition."""

    return self.phase in _TERMINAL_PHASES

  def _close_active_turn(
    self,
    *,
    outcome: MissionTurnOutcome,
    reason: str | None,
  ) -> None:
    if self.active_turn is not None:
      self._record_turn(
        self.active_turn,
        outcome=outcome,
        reason=reason,
        plan_revision=None,
        bridge_status=None,
        action_ids=(),
        receipt_ids=(),
        observation_refs=(),
      )

  def _abort_active_todo(self, reason: str) -> None:
    active = self.active_todo
    if active is None:
      return
    self._set_todo(
      active.id,
      MissionTodoState.FAILED,
      reason=reason.strip()[:512] or "active Todo aborted",
    )
    self._refresh_todo_readiness()
    self._attention = None

  def complete(
    self,
    *,
    now: datetime | None = None,
  ) -> None:
    """Finish the Mission protocol without claiming verified physical success."""

    self._require_phase(MissionPhase.RUNNING, MissionPhase.WAITING)
    if self.active_turn is not None:
      raise MissionTurnConflictError("cannot complete a Mission with an unsettled turn")
    if self.active_todo is not None:
      raise MissionTodoConflictError("cannot complete a Mission with an active Todo")
    if any(item.plan_revision != self.plan_revision for item in self.todos):
      raise MissionTodoConflictError(
        "cannot complete a Mission from a superseded Todo plan"
      )
    unfinished = [
      item.id
      for item in self.todos
      if item.required and item.state is not MissionTodoState.DONE
    ]
    if unfinished:
      raise MissionTodoConflictError(
        "required Todo items are not done: " + ", ".join(unfinished)
      )
    self.phase = MissionPhase.COMPLETED
    self.goal = self.goal.model_copy(update={"state": GoalGenerationState.COMPLETED})
    self.verified_success = False
    self.status_reason = None
    self._attention = None
    if now is not None:
      self.record_memory(
        MissionMemoryKind.MISSION_COMPLETED,
        now,
        summary="Mission protocol completed",
      )

  def fail(self, reason: str, *, now: datetime | None = None) -> None:
    """Enter the terminal failed phase for a deterministic failure."""

    self._require_phase(
      MissionPhase.PENDING,
      MissionPhase.RUNNING,
      MissionPhase.WAITING,
    )
    detail = reason.strip()[:512] or "mission failed"
    self._close_active_turn(
      outcome=MissionTurnOutcome.FAILED,
      reason=detail,
    )
    self._abort_active_todo(detail)
    self._attention = None
    self.phase = MissionPhase.FAILED
    self.goal = self.goal.model_copy(update={"state": GoalGenerationState.FAILED})
    self.status_reason = detail
    self.verified_success = False
    if now is not None:
      self.record_memory(
        MissionMemoryKind.MISSION_FAILED,
        now,
        summary=detail,
      )

  def mark_uncertain(self, reason: str, *, now: datetime | None = None) -> None:
    """Block automatic progress after an unknown execution outcome."""

    self._require_phase(MissionPhase.RUNNING, MissionPhase.WAITING)
    detail = reason.strip()[:512] or "mission outcome uncertain"
    self._close_active_turn(
      outcome=MissionTurnOutcome.UNCERTAIN,
      reason=detail,
    )
    self._abort_active_todo(detail)
    self._attention = None
    self.phase = MissionPhase.UNCERTAIN
    self.goal = self.goal.model_copy(update={"state": GoalGenerationState.UNCERTAIN})
    self.status_reason = detail
    self.verified_success = False
    if now is not None:
      self.record_memory(
        MissionMemoryKind.MISSION_UNCERTAIN,
        now,
        summary=detail,
      )

  def stop(
    self,
    reason: str = "operator stop",
    *,
    now: datetime | None = None,
  ) -> None:
    """Enter the terminal stopped phase."""

    self._require_phase(
      MissionPhase.PENDING,
      MissionPhase.RUNNING,
      MissionPhase.WAITING,
      MissionPhase.UNCERTAIN,
    )
    detail = reason.strip()[:512] or "operator stop"
    self._close_active_turn(
      outcome=MissionTurnOutcome.STOPPED,
      reason=detail,
    )
    self._abort_active_todo(detail)
    self._attention = None
    self.phase = MissionPhase.STOPPED
    self.goal = self.goal.model_copy(update={"state": GoalGenerationState.STOPPED})
    self.status_reason = detail
    self.verified_success = False
    if now is not None:
      self.record_memory(
        MissionMemoryKind.MISSION_STOPPED,
        now,
        summary=detail,
      )


class MissionRecord(BaseModel):
  """One admitted mission and its terminal outcome.

  The record is the audit trail of the main chain: what was ordered, when it
  ran, and how it ended. ``result`` carries the planner's final answer on
  success; ``error`` the failure reason otherwise.
  """

  id: str
  order: str
  source: str
  state: MissionState = MissionState.PENDING
  submitted_at: datetime
  started_at: datetime | None = None
  finished_at: datetime | None = None
  result: str | None = None
  error: str | None = None
  correlation_id: str | None = None
  origin: Literal["operator", "self"] = "operator"
  priority_band: MissionPriorityBand = MissionPriorityBand.NORMAL
  priority: float = Field(default=0.0, description="mission-table score (§3.9)")
  urgency: float = Field(default=0.5, ge=0, le=1, description="proposer urgency hint")
  value: float = Field(default=0.5, ge=0, le=1, description="proposer value hint")
  preempted_count: int = Field(
    default=0, ge=0, description="step-boundary preemptions so far"
  )
  est_cost_s: float | None = Field(
    default=None,
    description="estimated duration from recalled plans; None = default (§3.9)",
  )
  mission_template_id: str | None = None
  mission_template_version: int | None = Field(default=None, ge=1)


class MissionHistoryEntry(BaseModel):
  """One live-session mission summary for operators.

  A mission owns exactly one entry.  The queue refreshes its state and
  timestamp as the mission progresses instead of appending lifecycle events.
  ``steps`` is the mission document's current executable work, so completed
  missions retain their action outcomes in the northbound history view.
  """

  mission_id: str
  order: str
  state: MissionState
  priority_band: MissionPriorityBand = MissionPriorityBand.NORMAL
  timestamp: datetime
  detail: str | None = None
  revision: int = Field(default=1, ge=1)
  completeness: float = Field(default=0.0, ge=0.0, le=1.0)
  steps: list[MissionHistoryStep] = Field(default_factory=list)
  document: MissionDocumentProjection | None = None


class MissionHistoryAction(BaseModel):
  """One action in a northbound mission-history record."""

  index: int = Field(ge=1)
  robot_id: str
  device_id: str | None = None
  intent: str = ""
  action: str
  command: str = ""
  arguments: dict[str, Any] = Field(default_factory=dict)
  state: str
  result: Any | None = None
  reason: str | None = None


class MissionHistoryStep(BaseModel):
  """One ordered step in a northbound mission-history record."""

  index: int = Field(ge=1)
  id: str | None = None
  sentence: str = ""
  state: str
  result: Any | None = None
  reason: str | None = None
  required: bool = False
  after: list[str] = Field(default_factory=list)
  terminal: bool = False
  evidence: str | None = None
  actions: list[MissionHistoryAction] = Field(default_factory=list)


class MissionPlanProjection(BaseModel):
  """One plan node; nested subplans retain their own steps and status."""

  plan_id: str
  title: str
  revision: int
  state: str
  result: Any | None = None
  reason: str | None = None
  completeness: float = Field(ge=0.0, le=1.0)
  steps: list[MissionHistoryStep] = Field(default_factory=list)
  subplans: list[MissionPlanProjection] = Field(default_factory=list)


class MissionDocumentProjection(BaseModel):
  """Authoritative model-owned mission and its complete plan tree."""

  revision: int
  completeness: float = Field(ge=0.0, le=1.0)
  plan: MissionPlanProjection | None = None
