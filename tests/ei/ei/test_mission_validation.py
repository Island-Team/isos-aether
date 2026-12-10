"""Deterministic Task 8 validation matrix for Mission working-session state."""

from __future__ import annotations

import ast
import json
import random
from datetime import UTC, datetime, timedelta
from hashlib import sha256
from pathlib import Path

import pytest
from ei.core.mission.gates import (
  MissionCompletionEvidence,
  MissionGateFence,
  MissionTodoCompletionEvidence,
  evaluate_completion_gate,
  evaluate_frame_gate,
  evaluate_next_turn_gate,
)
from ei.core.mission.records import (
  MissionContextBudget,
  MissionDomainError,
  MissionMemoryEvent,
  MissionMemoryKind,
  MissionPhase,
  MissionResultConflictError,
  MissionSession,
  MissionTodoDraft,
  MissionTodoLimitError,
  MissionTodoState,
  MissionTurnOutcome,
  MissionTurnRecord,
  MissionTurnResult,
)
from pydantic import ValidationError

BASE_TIME = datetime(2026, 12, 5, 6, 0, tzinfo=UTC)
SEEDS = (1, 2, 7, 11, 23, 42, 99, 2026)
MAX_PLAN_HISTORY = 64
MAX_PLAN_HISTORY_BYTES = 262_144
MAX_TURN_HISTORY = 64
MAX_TURN_HISTORY_BYTES = 65_536
MAX_TODO_CURRENT = 128
MAX_TODO_HISTORY = 256
MAX_MEMORY_EVENTS = 64
MAX_MEMORY_BYTES = 32_768


def _snapshot(session: MissionSession) -> str:
  return json.dumps(
    session.model_dump(mode="json"),
    separators=(",", ":"),
    sort_keys=True,
  )


def _snapshot_digest(session: MissionSession) -> str:
  return sha256(_snapshot(session).encode("utf-8")).hexdigest()


def _assert_invariants(session: MissionSession) -> None:
  assert session.turn_count <= session.max_turns
  assert session.remaining_turns == max(0, session.max_turns - session.turn_count)
  assert len(session.plan_history) <= MAX_PLAN_HISTORY
  assert sum(plan.size_bytes for plan in session.plan_history) <= MAX_PLAN_HISTORY_BYTES
  assert len(session.turn_history) <= MAX_TURN_HISTORY
  assert (
    sum(
      len(record.model_dump_json().encode("utf-8")) for record in session.turn_history
    )
    <= MAX_TURN_HISTORY_BYTES
  )
  assert len(session.todos) <= MAX_TODO_CURRENT
  assert len(session.todo_history) <= MAX_TODO_HISTORY
  assert len(session.working_memory) <= MAX_MEMORY_EVENTS
  assert (
    sum(
      len(event.model_dump_json().encode("utf-8")) for event in session.working_memory
    )
    <= MAX_MEMORY_BYTES
  )
  assert [goal.generation for goal in session.goal_history] == list(
    range(1, session.goal.generation)
  )

  plan_revisions = [plan.revision for plan in session.plan_history]
  assert plan_revisions == sorted(set(plan_revisions))
  if plan_revisions:
    assert plan_revisions[-1] == session.plan_revision
  else:
    assert session.plan_revision == 0
  assert all(plan.mission_id == session.mission_id for plan in session.plan_history)

  turn_indexes = [record.turn.turn_index for record in session.turn_history]
  assert turn_indexes == sorted(set(turn_indexes))
  assert all(record.run_id == session.run_id for record in session.turn_history)
  assert all(
    record.turn.mission_id == session.mission_id for record in session.turn_history
  )

  if session.active_turn is not None:
    assert session.phase in {MissionPhase.RUNNING, MissionPhase.WAITING}
    assert session.active_turn.mission_id == session.mission_id
    assert session.active_turn.goal_generation == session.goal.generation
    assert session.active_turn.turn_index == session.turn_count
  if session.last_settled_turn is not None:
    assert session.last_settled_turn.mission_id == session.mission_id
    assert session.last_settled_turn.turn_index <= session.turn_count

  todo_ids = [item.id for item in session.todos]
  assert len(todo_ids) == len(set(todo_ids))
  assert all(item.plan_revision == session.plan_revision for item in session.todos)
  assert (
    sum(
      todo.state.value in {"executing", "waiting_receipt", "verifying"}
      for todo in session.todos
    )
    <= 1
  )
  memory_ids = [event.event_id for event in session.working_memory]
  assert len(memory_ids) == len(set(memory_ids))
  assert all(event.mission_id == session.mission_id for event in session.working_memory)
  assert all(
    1 <= event.goal_generation <= session.goal.generation
    for event in session.working_memory
  )
  assert "attention" not in session.model_dump()
  assert "mission_context" not in session.model_dump()
  if session.terminal:
    assert session.active_turn is None
    assert session.active_todo is None
  if session.phase is MissionPhase.COMPLETED:
    assert all(
      item.state is MissionTodoState.DONE for item in session.todos if item.required
    )
  if session.verified_success:
    assert session.phase is MissionPhase.COMPLETED


def _result(
  session: MissionSession,
  outcome: MissionTurnOutcome,
  *,
  now: datetime,
  suffix: str,
  observations: bool = True,
) -> MissionTurnResult:
  turn = session.active_turn
  plan = session.current_plan
  assert turn is not None and plan is not None
  return MissionTurnResult(
    run_id=session.run_id,
    mission_id=session.mission_id,
    goal_generation=turn.goal_generation,
    turn_index=turn.turn_index,
    request_id=turn.request_id,
    plan_revision=plan.revision,
    plan_sha256=plan.plan_sha256,
    todo_id=session.active_todo.id if session.active_todo is not None else None,
    outcome=outcome,
    bridge_status=outcome.value,
    action_ids=[f"command-{suffix}"],
    receipt_ids=[f"receipt-{suffix}"],
    observation_refs=[f"observation-{suffix}"] if observations else [],
    reason=f"validation {outcome.value}",
    recorded_at=now,
  )


def _todo_drafts(step: int, count: int) -> list[MissionTodoDraft]:
  return [
    MissionTodoDraft(
      id=f"todo-{step}-{index}",
      title=f"Todo {step}.{index}",
      required=index == 0,
      after=[f"todo-{step}-{index - 1}"] if index and step % 3 == 0 else [],
    )
    for index in range(count)
  ]


def _random_step(
  session: MissionSession,
  rng: random.Random,
  now: datetime,
  *,
  seed: int,
  cycle: int,
  step: int,
) -> None:
  active_turn = session.active_turn
  current_plan = session.current_plan
  active_todo = session.active_todo
  operations = [
    "memory",
    "gate",
    "wait",
    "resume",
    "replace_goal",
    "terminate",
  ]
  if active_turn is None and session.remaining_turns > 0:
    operations.extend(("open_turn", "open_turn"))
  if active_turn is not None:
    operations.append("record_plan")
    operations.append("invalid_plan")
  if current_plan is not None:
    operations.append("replace_todos")
  if active_todo is None and any(
    item.state is MissionTodoState.READY for item in session.todos
  ):
    operations.append("begin_todo")
  if active_todo is not None:
    operations.append("advance_todo")
  if active_turn is not None and current_plan is not None:
    operations.append("apply_result")

  operation = rng.choice(operations)
  suffix = f"{seed}-{cycle}-{step}"
  before = _snapshot(session)
  try:
    if operation == "open_turn":
      session.open_turn()
    elif operation == "record_plan":
      assert active_turn is not None
      if current_plan is None:
        session.record_plan(active_turn, f'{{"cycle":{cycle},"step":{step}}}')
      else:
        session.record_plan(active_turn, current_plan.plan_text)
    elif operation == "invalid_plan":
      assert active_turn is not None
      session.record_plan(active_turn, f'{{"conflict":{suffix}}}')
    elif operation == "replace_todos":
      assert active_turn is not None and current_plan is not None
      session.replace_todos(
        active_turn,
        current_plan.revision,
        _todo_drafts(step, 1 + step % 4),
      )
    elif operation == "begin_todo":
      ready = next(
        item.id for item in session.todos if item.state is MissionTodoState.READY
      )
      session.begin_todo(ready, now=now)
    elif operation == "advance_todo":
      assert active_todo is not None
      if active_todo.state is MissionTodoState.EXECUTING:
        if rng.random() < 0.5:
          session.mark_todo_waiting_receipt(active_todo.id, now=now)
        else:
          session.mark_todo_verifying(active_todo.id, now=now)
      elif active_todo.state is MissionTodoState.WAITING_RECEIPT:
        session.mark_todo_verifying(active_todo.id, now=now)
      elif active_todo.state is MissionTodoState.VERIFYING:
        session.complete_todo(active_todo.id, now=now)
      else:
        session.fail_todo(active_todo.id, "validation failure", now=now)
    elif operation == "apply_result":
      outcome = rng.choice(
        (
          MissionTurnOutcome.COMPLETED,
          MissionTurnOutcome.COMPLETED,
          MissionTurnOutcome.REJECTED,
          MissionTurnOutcome.FAILED,
          MissionTurnOutcome.UNCERTAIN,
          MissionTurnOutcome.STOPPED,
        )
      )
      session.apply_turn_result(
        _result(
          session,
          outcome,
          now=now,
          suffix=suffix,
          observations=rng.random() < 0.75,
        ),
        now=now,
      )
    elif operation == "wait":
      session.wait("validation wait")
    elif operation == "resume":
      session.resume()
    elif operation == "replace_goal":
      session.replace_goal(f"goal {suffix}", now=now)
    elif operation == "memory":
      session.record_memory(
        MissionMemoryKind.OBSERVATION_RECEIVED,
        now,
        summary=f"observation {suffix}",
        evidence_ref=f"observation-{suffix}",
      )
    elif operation == "gate":
      if session.active_turn is not None:
        evaluate_frame_gate(session, session.active_turn, MissionGateFence())
      evaluate_next_turn_gate(session)
    elif operation == "terminate":
      action = rng.choice(("complete", "fail", "uncertain", "stop"))
      if action == "complete":
        session.complete(now=now)
      elif action == "fail":
        session.fail("validation failure", now=now)
      elif action == "uncertain":
        session.mark_uncertain("validation uncertainty", now=now)
      else:
        session.stop("validation stop", now=now)
    else:
      raise AssertionError(f"unknown operation {operation}")
  except (MissionDomainError, ValidationError):
    assert _snapshot(session) == before
  else:
    _assert_invariants(session)


def _run_seeded(seed: int, *, cycles: int = 4, steps: int = 24) -> str:
  rng = random.Random(seed)
  digests: list[str] = []
  for cycle in range(cycles):
    session = MissionSession.create(
      f"validation goal {seed}.{cycle}",
      mission_id=f"validation-{seed}-{cycle}",
      run_id=f"run-{seed}",
      max_turns=12,
    )
    session.begin()
    now = BASE_TIME + timedelta(seconds=cycle * 1_000)
    for step in range(steps):
      now += timedelta(seconds=1)
      if session.terminal:
        break
      _random_step(
        session,
        rng,
        now,
        seed=seed,
        cycle=cycle,
        step=step,
      )
      _assert_invariants(session)
    if not session.terminal:
      session.stop("bounded sequence complete")
    _assert_invariants(session)
    digests.append(_snapshot_digest(session))
  return sha256("".join(digests).encode("utf-8")).hexdigest()


@pytest.mark.parametrize("seed", SEEDS)
def test_seeded_state_sequences_are_deterministic_and_bounded(seed: int) -> None:
  assert _run_seeded(seed) == _run_seeded(seed)


@pytest.mark.parametrize("seed", (1, 2))
def test_bounded_soak_cycles_keep_all_mission_limits(seed: int) -> None:
  digest = _run_seeded(seed, cycles=8, steps=40)
  assert len(digest) == 64


def test_multi_generation_fences_old_turn_plan_and_todo_identity() -> None:
  session = MissionSession.create(
    "generation 1",
    mission_id="validation-generations",
    run_id="run-generations",
    max_turns=32,
  )
  session.begin()
  first_result: MissionTurnResult | None = None
  now = BASE_TIME
  for generation in range(1, 13):
    turn = session.open_turn()
    plan = session.record_plan(
      turn,
      f'{{"generation":{generation},"steps":["inspect"]}}',
      now=now,
    )
    session.replace_todos(
      turn,
      plan.revision,
      [MissionTodoDraft(id=f"inspect-{generation}", title="Inspect", required=True)],
      now=now,
    )
    session.begin_todo(f"inspect-{generation}", now=now)
    result = MissionTurnResult(
      run_id=session.run_id,
      mission_id=session.mission_id,
      goal_generation=turn.goal_generation,
      turn_index=turn.turn_index,
      request_id=turn.request_id,
      plan_revision=plan.revision,
      plan_sha256=plan.plan_sha256,
      todo_id=f"inspect-{generation}",
      outcome=MissionTurnOutcome.COMPLETED,
      bridge_status="completed",
      action_ids=[f"command-{generation}"],
      receipt_ids=[f"receipt-{generation}"],
      observation_refs=[f"observation-{generation}"],
      recorded_at=now,
    )
    if first_result is None:
      first_result = result
    session.apply_turn_result(result, now=now)
    session.complete_todo(f"inspect-{generation}", now=now)
    _assert_invariants(session)
    if generation < 12:
      now += timedelta(seconds=1)
      session.replace_goal(f"generation {generation + 1}", now=now)
      attention = session.recompute_attention(now)
      current_events = {
        event.event_id
        for event in session.working_memory
        if event.goal_generation == session.goal.generation
      }
      assert set(attention.recent_memory_ids) <= current_events
      now += timedelta(seconds=1)

  assert first_result is not None
  session.open_turn()
  with pytest.raises((MissionDomainError, ValidationError)):
    session.apply_turn_result(
      first_result.model_copy(update={"reason": "stale conflicting result"})
    )
  _assert_invariants(session)


def test_duplicate_conflicting_cross_run_and_late_results_are_fenced() -> None:
  session = MissionSession.create(
    "results",
    mission_id="validation-results",
    run_id="run-results",
    max_turns=3,
  )
  session.begin()
  turn = session.open_turn()
  session.record_plan(turn, '{"steps":["inspect"]}')
  result = _result(
    session,
    MissionTurnOutcome.COMPLETED,
    now=BASE_TIME,
    suffix="results",
  )
  record = session.apply_turn_result(result)
  settled = _snapshot(session)
  assert session.apply_turn_result(result) == record
  assert _snapshot(session) == settled

  conflicting = result.model_copy(update={"reason": "different result"})
  with pytest.raises(MissionResultConflictError):
    session.apply_turn_result(conflicting)
  assert _snapshot(session) == settled

  next_turn = session.open_turn()
  next_plan = session.record_plan(next_turn, '{"steps":["report"]}')
  late = result.model_copy(update={"reason": "late conflicting result"})
  with pytest.raises(MissionResultConflictError):
    session.apply_turn_result(late)
  cross_run = MissionTurnResult(
    run_id="different-run",
    mission_id=session.mission_id,
    goal_generation=next_turn.goal_generation,
    turn_index=next_turn.turn_index,
    request_id=next_turn.request_id,
    plan_revision=next_plan.revision,
    plan_sha256=next_plan.plan_sha256,
    outcome=MissionTurnOutcome.COMPLETED,
    recorded_at=BASE_TIME,
  )
  before = _snapshot(session)
  with pytest.raises(MissionResultConflictError):
    session.apply_turn_result(cross_run)
  assert _snapshot(session) == before


def test_plan_turn_todo_memory_and_context_limits_hold_together() -> None:
  session = MissionSession.create(
    "joint pressure",
    mission_id="validation-pressure",
    run_id="run-pressure",
    max_turns=80,
  )
  session.begin()
  now = BASE_TIME
  for turn_index in range(66):
    turn = session.open_turn()
    plan_size = 65_536 if turn_index < 5 else 64
    plan = session.record_plan(turn, "x" * plan_size, now=now)
    session.apply_turn_result(
      MissionTurnResult(
        run_id=session.run_id,
        mission_id=session.mission_id,
        goal_generation=turn.goal_generation,
        turn_index=turn.turn_index,
        request_id=turn.request_id,
        plan_revision=plan.revision,
        plan_sha256=plan.plan_sha256,
        outcome=MissionTurnOutcome.COMPLETED,
        bridge_status="completed",
        action_ids=[f"command-{turn_index}"],
        receipt_ids=[f"receipt-{turn_index}"],
        observation_refs=[f"observation-{turn_index}"],
        recorded_at=now,
      ),
      now=now,
    )
    now += timedelta(milliseconds=1)

  latest_turn = session.open_turn()
  session.record_plan(latest_turn, '{"steps":["pressure"]}', now=now)
  session.replace_todos(
    latest_turn,
    session.plan_revision,
    _todo_drafts(1, MAX_TODO_CURRENT),
    now=now,
  )
  for index in range(80):
    session.record_memory(
      MissionMemoryKind.OBSERVATION_RECEIVED,
      now + timedelta(milliseconds=index),
      summary=f"memory {index} " + "x" * 240,
      evidence_ref=f"observation-memory-{index}",
    )
  context = session.build_mission_context(
    now + timedelta(seconds=1),
    budget=MissionContextBudget(
      total_bytes=8_192,
      plan_bytes=128,
      max_ready_todos=8,
      max_recent_turns=2,
      max_recent_events=2,
    ),
  )

  _assert_invariants(session)
  assert len(session.plan_history) <= MAX_PLAN_HISTORY
  assert len(session.turn_history) <= MAX_TURN_HISTORY
  assert session.plan_history_omitted >= 1
  assert session.turn_history_omitted >= 1
  assert session.working_memory_omitted >= 1
  assert context.turn_count == 67
  assert len(context.ready_todo_ids) <= 8
  assert len(context.recent_turns) <= 2
  assert len(context.recent_event_ids) <= 2
  assert len(context.model_dump_json().encode("utf-8")) <= 8_192


def test_plan_todo_and_working_memory_exact_boundaries() -> None:
  session = MissionSession.create(
    "boundaries",
    mission_id="validation-boundaries",
    run_id="run-boundaries",
    max_turns=300,
  )
  session.begin()
  turn = session.open_turn()
  emoji_plan = "😀" * 16_384
  plan = session.record_plan(turn, emoji_plan)
  assert plan.size_bytes == 65_536

  with pytest.raises(MissionTodoLimitError):
    session.replace_todos(
      turn,
      plan.revision,
      _todo_drafts(2, MAX_TODO_CURRENT + 1),
    )
  _assert_invariants(session)

  session.replace_todos(
    turn,
    plan.revision,
    [MissionTodoDraft(id="history-0", title="History 0")],
  )
  for index in range(1, MAX_TODO_HISTORY + 20):
    session.settle_turn(turn, plan_revision=session.plan_revision)
    turn = session.open_turn()
    session.record_plan(turn, f'{{"todo_history":{index}}}')
    session.replace_todos(
      turn,
      session.plan_revision,
      [MissionTodoDraft(id=f"history-{index}", title=f"History {index}")],
    )
  assert len(session.todo_history) == MAX_TODO_HISTORY

  now = BASE_TIME
  for index in range(MAX_MEMORY_EVENTS + 10):
    session.record_memory(
      MissionMemoryKind.OBSERVATION_RECEIVED,
      now + timedelta(seconds=index),
      summary=f"event {index} " + "x" * 200,
      evidence_ref=f"observation-{index}",
    )
  assert len(session.working_memory) <= MAX_MEMORY_EVENTS
  assert (
    sum(
      len(event.model_dump_json().encode("utf-8")) for event in session.working_memory
    )
    <= MAX_MEMORY_BYTES
  )
  assert session.working_memory_omitted >= 1

  before_ttl = len(session.working_memory)
  session.record_memory(
    MissionMemoryKind.OBSERVATION_RECEIVED,
    now + timedelta(minutes=7),
    summary="post ttl",
    evidence_ref="observation-post-ttl",
  )
  assert len(session.working_memory) == 1
  assert session.working_memory_omitted >= before_ttl
  _assert_invariants(session)


def test_snapshot_splicing_attention_context_and_verified_injection_reject() -> None:
  session = MissionSession.create(
    "snapshot",
    mission_id="validation-snapshot",
    run_id="run-snapshot",
    max_turns=4,
  )
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect"]}')
  state = session.model_dump()
  now = BASE_TIME

  foreign_event = MissionMemoryEvent(
    event_id="foreign.m1",
    kind=MissionMemoryKind.OBSERVATION_RECEIVED,
    mission_id="foreign",
    goal_generation=1,
    occurred_at=now,
  )
  foreign_plan = plan.model_copy(update={"mission_id": "foreign"})
  foreign_record = MissionTurnRecord(
    run_id="different-run",
    turn=turn,
    plan_revision=plan.revision,
    plan_sha256=plan.plan_sha256,
    outcome=MissionTurnOutcome.COMPLETED,
    recorded_at=now,
  )
  cases = [
    {**state, "attention": {"revision": 1, "focus_reason": "pending"}},
    {**state, "mission_context": {"protocol": "mission_context/1"}},
    {**state, "verified_success": True},
    {**state, "working_memory": [foreign_event.model_dump()]},
    {
      **state,
      "plan_history": [foreign_plan.model_dump()],
      "plan_revision": foreign_plan.revision,
    },
    {
      **state,
      "active_turn": turn.model_copy(update={"goal_generation": 2}).model_dump(),
    },
    {**state, "turn_history": [foreign_record.model_dump()]},
  ]
  for candidate in cases:
    with pytest.raises((ValidationError, ValueError)):
      MissionSession.model_validate(candidate)


@pytest.mark.parametrize("terminal", ("completed", "failed", "stopped"))
def test_terminal_sessions_reject_lifecycle_and_plan_writes(terminal: str) -> None:
  session = MissionSession.create(
    f"terminal {terminal}",
    mission_id=f"validation-terminal-{terminal}",
    run_id=f"run-terminal-{terminal}",
    max_turns=2,
  )
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect"]}')
  if terminal == "completed":
    session.settle_turn(turn, plan_revision=plan.revision)
    session.complete()
  elif terminal == "failed":
    session.fail("terminal failure")
  else:
    session.stop("terminal stop")
  before = _snapshot(session)

  operations = [
    lambda: session.open_turn(),
    lambda: session.record_plan(turn, '{"replacement":true}'),
    lambda: session.replace_goal("replacement goal"),
    lambda: session.replace_todos(
      turn,
      plan.revision,
      [MissionTodoDraft(id="replacement", title="Replacement")],
    ),
  ]
  for operation in operations:
    with pytest.raises(MissionDomainError):
      operation()
    assert _snapshot(session) == before


def test_budget_exhaustion_and_uncertain_stop_are_fail_closed() -> None:
  budget = MissionSession.create(
    "budget",
    mission_id="validation-budget",
    run_id="run-budget",
    max_turns=1,
  )
  budget.begin()
  turn = budget.open_turn()
  plan = budget.record_plan(turn, '{"steps":["inspect"]}')
  budget.settle_turn(turn, plan_revision=plan.revision)
  with pytest.raises(MissionDomainError, match="turn budget exhausted"):
    budget.open_turn()
  assert budget.phase is MissionPhase.FAILED

  uncertain = MissionSession.create(
    "uncertain",
    mission_id="validation-uncertain",
    run_id="run-uncertain",
  )
  uncertain.begin()
  uncertain.mark_uncertain("unknown")
  with pytest.raises(MissionDomainError):
    uncertain.open_turn()
  uncertain.stop("operator stop")
  assert uncertain.phase is MissionPhase.STOPPED
  with pytest.raises(MissionDomainError):
    uncertain.replace_goal("must stay stopped")


def test_gate_checks_are_side_effect_free_on_representative_states() -> None:
  sessions: list[MissionSession] = []
  pending = MissionSession.create("pending", mission_id="validation-p1", run_id="r-p")
  sessions.append(pending)
  running = MissionSession.create("running", mission_id="validation-r1", run_id="r-r")
  running.begin()
  turn = running.open_turn()
  running.record_plan(turn, '{"steps":["inspect"]}')
  sessions.append(running)
  uncertain = MissionSession.create(
    "uncertain", mission_id="validation-u1", run_id="r-u"
  )
  uncertain.begin()
  uncertain.mark_uncertain("unknown")
  sessions.append(uncertain)
  stopped = MissionSession.create("stopped", mission_id="validation-s1", run_id="r-s")
  stopped.stop("stop")
  sessions.append(stopped)

  for session in sessions:
    before = _snapshot(session)
    evaluate_next_turn_gate(session)
    if session.active_turn is not None:
      evaluate_frame_gate(session, session.active_turn, MissionGateFence())
    assert _snapshot(session) == before


def test_verified_completion_requires_retained_current_generation_evidence() -> None:
  session = MissionSession.create(
    "evidence",
    mission_id="validation-evidence",
    run_id="run-evidence",
    max_turns=3,
  )
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect"]}')
  session.replace_todos(
    turn,
    plan.revision,
    [MissionTodoDraft(id="inspect", title="Inspect", required=True)],
  )
  session.begin_todo("inspect")
  session.apply_turn_result(
    _result(
      session,
      MissionTurnOutcome.COMPLETED,
      now=BASE_TIME,
      suffix="evidence",
    )
  )
  session.complete_todo("inspect")
  evidence = MissionCompletionEvidence(
    run_id=session.run_id,
    mission_id=session.mission_id,
    goal_generation=turn.goal_generation,
    turn_index=turn.turn_index,
    request_id=turn.request_id,
    plan_revision=plan.revision,
    plan_sha256=plan.plan_sha256,
    required_todos=[
      MissionTodoCompletionEvidence(
        todo_id="inspect",
        evidence_refs=["observation-evidence"],
      )
    ],
  )
  assert evaluate_completion_gate(session, evidence).allowed
  wrong = evidence.model_copy(
    update={
      "required_todos": [
        MissionTodoCompletionEvidence(
          todo_id="inspect",
          evidence_refs=["observation-unretained"],
        )
      ]
    }
  )
  before = _snapshot(session)
  assert not evaluate_completion_gate(session, wrong).allowed
  assert _snapshot(session) == before


def test_mission_core_runtime_seams_have_no_concrete_imports() -> None:
  mission = Path(__file__).resolve().parents[3] / "ei/core/mission"
  forbidden = ("ei.core.bridge", "ei.core.system", "ei.node")
  for filename in ("gates.py", "ports.py", "records.py"):
    tree = ast.parse((mission / filename).read_text(encoding="utf-8"))
    imported: list[str] = []
    for node in ast.walk(tree):
      if isinstance(node, ast.Import):
        imported.extend(alias.name for alias in node.names)
      elif isinstance(node, ast.ImportFrom) and node.module is not None:
        imported.append(node.module)
    assert not [name for name in imported if name.startswith(forbidden)]
