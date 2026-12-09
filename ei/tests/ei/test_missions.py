"""Mission queue — admission gate for internal mission proposals."""

from __future__ import annotations

import ast
import asyncio
from datetime import UTC, datetime, timedelta
from hashlib import sha256
from pathlib import Path

import pytest
from ei.core.mission.decision import MissionFailedError, decision_entry
from ei.core.mission.gates import (
  MissionCompletionEvidence,
  MissionDownstreamStatus,
  MissionGateFence,
  MissionGateReasonCode,
  MissionTodoCompletionEvidence,
  apply_verified_completion,
  coordinate_terminal_status,
  evaluate_completion_gate,
  evaluate_frame_gate,
  evaluate_next_turn_gate,
)
from ei.core.mission.plans import (
  PlanRecord,
  PlanStep,
  PlanStepStatus,
  StepOutcome,
)
from ei.core.mission.ports import (
  FakeMissionExecutionResultPort,
  FakeMissionPlanDispatchPort,
  MissionExecutionResultPort,
  MissionPlanDispatchPort,
)
from ei.core.mission.queue import (
  MissionConflictError,
  MissionNotFoundError,
  MissionNotPendingError,
  MissionQueue,
  MissionStartedError,
)
from ei.core.mission.queue.document import MissionDocument, MissionPlan
from ei.core.mission.records import (
  GoalGenerationState,
  MissionContextBudget,
  MissionContextLimitError,
  MissionDomainError,
  MissionFocusReason,
  MissionGoalConflictError,
  MissionIdentityLockedError,
  MissionMemoryEvent,
  MissionMemoryKind,
  MissionPhase,
  MissionPhaseError,
  MissionPlanConflictError,
  MissionPlanEnvelope,
  MissionPlanLimitError,
  MissionPriorityBand,
  MissionResultConflictError,
  MissionSession,
  MissionState,
  MissionTodoConflictError,
  MissionTodoDraft,
  MissionTodoItem,
  MissionTodoState,
  MissionTurn,
  MissionTurnBudgetError,
  MissionTurnConflictError,
  MissionTurnOutcome,
  MissionTurnResult,
  MissionTurnStaleError,
  MissionTurnState,
)
from pydantic import ValidationError
from structlog.testing import capture_logs


@pytest.mark.asyncio
async def test_submit_admits_until_capacity_then_rejects() -> None:
  queue = MissionQueue(capacity=2)
  first = await queue.submit("do one", source="test")
  second = await queue.submit("do two", source="test")
  assert first is not None and second is not None
  assert first.state == MissionState.PENDING
  assert await queue.submit("do three", source="test") is None
  assert len(queue.pending()) == 2
  assert len(queue.records()) == 2  # rejected orders leave no record


@pytest.mark.asyncio
async def test_wait_pending_hands_off_serially_in_order() -> None:
  queue = MissionQueue(capacity=4)
  stop = asyncio.Event()
  await queue.submit("first", source="test")
  await queue.submit("second", source="test")
  one = await queue.wait_pending(stop)
  two = await queue.wait_pending(stop)
  assert one is not None and two is not None
  assert (one.order, two.order) == ("first", "second")
  assert not queue.pending()


@pytest.mark.asyncio
async def test_prompt_table_identifies_running_and_scheduled_pending_work() -> None:
  queue = MissionQueue(capacity=3)
  self_mission = await queue.submit("inspect", source="test", origin="self")
  operator = await queue.submit("stop here", source="test", origin="operator")
  assert self_mission is not None and operator is not None
  selected = await queue.wait_pending(asyncio.Event())
  assert selected is not None and selected.id == operator.id
  queue.mark_running(selected)

  rendered = queue.render_for_prompt()

  assert (
    f"MISSION role=running id={operator.id[:8]} state=running origin=operator"
    in rendered
  )
  assert (
    f"MISSION role=pending id={self_mission.id[:8]} state=pending origin=self "
    'band=normal queue=1 order="inspect"'
  ) in rendered


@pytest.mark.asyncio
async def test_debug_logs_trace_mutation_selection_and_suspension_safely() -> None:
  queue = MissionQueue(capacity=1)
  secret_order = "inspect private loading dock"

  with capture_logs() as logs:
    record = await queue.submit(secret_order, source="test")
    assert record is not None
    queue.update_order(record.id, secret_order, expected_revision=1)
    selected = await queue.wait_pending(asyncio.Event())
    assert selected is not None
    queue.mark_running(selected)
    queue.suspend(selected, detail="private shutdown detail")

  events = {entry["event"]: entry for entry in logs}
  revised = events["mission_document_revised"]
  assert revised["mutation"] == "order"
  assert revised["revision"] == 2
  assert events["mission_selected"]["pending_count"] == 0
  assert events["mission_suspended"]["pending_count"] == 1
  assert all(secret_order not in str(entry) for entry in logs)
  assert all("private shutdown detail" not in str(entry) for entry in logs)


@pytest.mark.asyncio
async def test_wait_pending_returns_none_on_stop() -> None:
  queue = MissionQueue(capacity=2)
  stop = asyncio.Event()
  stop.set()
  assert await queue.wait_pending(stop) is None


@pytest.mark.asyncio
async def test_mark_running_and_finish_record_terminal_outcome() -> None:
  queue = MissionQueue(capacity=2)
  record = await queue.submit("order", source="test")
  assert record is not None
  queue.mark_running(record)
  assert record.state == MissionState.RUNNING
  assert record.started_at is not None
  queue.finish(record, state=MissionState.SUCCEEDED, result="done")
  assert record.state == MissionState.SUCCEEDED
  assert record.finished_at is not None
  assert record.result == "done"
  with pytest.raises(ValueError):
    queue.finish(record, state=MissionState.PENDING)

  assert [(event.state, event.detail) for event in queue.history()] == [
    (MissionState.SUCCEEDED, "done"),
  ]


@pytest.mark.asyncio
async def test_info_logs_report_lifecycle_and_changed_plan_progress() -> None:
  queue = MissionQueue(capacity=1)
  record = await queue.submit("inspect", source="test")
  assert record is not None

  with capture_logs() as logs:
    selected = await queue.wait_pending(asyncio.Event())
    assert selected is not None
    queue.mark_running(selected)
    plan = PlanRecord(
      mission_id=record.id,
      priority=record.priority,
      order=record.order,
      source=record.source,
      outcome=StepOutcome.ABORTED,
      started_at=datetime.now(UTC),
      finished_at=datetime.now(UTC),
      plan=[PlanStep(id="inspect", sentence="Inspect target")],
    )
    queue.sync_plan(plan, active=True)
    queue.sync_plan(plan, active=True)
    plan.plan[0].status = PlanStepStatus.RUNNING
    queue.sync_plan(plan, active=True)
    queue.finish(selected, state=MissionState.SUCCEEDED, result="done")

  by_event: dict[str, list[dict[str, object]]] = {}
  for entry in logs:
    by_event.setdefault(str(entry["event"]), []).append(entry)
  assert by_event["mission_started"][0]["state"] == "running"
  assert len(by_event["mission_progress"]) == 2
  assert by_event["mission_progress"][0]["pending_steps"] == 1
  assert by_event["mission_progress"][1]["executing_steps"] == 1
  assert by_event["mission_finished"][0]["state"] == "succeeded"
  assert by_event["mission_finished"][0]["has_result"] is True


@pytest.mark.asyncio
async def test_finish_archives_the_terminal_mission_through_callback() -> None:
  archived = []
  queue = MissionQueue(capacity=2, on_finished=archived.append)
  record = await queue.submit("order", source="test")
  assert record is not None
  queue.mark_running(record)
  queue.finish(record, state=MissionState.SUCCEEDED, result="done")

  assert len(archived) == 1
  assert archived[0].id == record.id
  assert archived[0].state is MissionState.SUCCEEDED


@pytest.mark.asyncio
async def test_history_overwrites_a_mission_regardless_of_intervening_updates() -> None:
  queue = MissionQueue(capacity=1)
  record = await queue.submit("order", source="test")
  assert record is not None

  queue.mark_running(record)
  queue._record_history(record, detail="still running")
  queue.finish(record, state=MissionState.SUCCEEDED, result="done")
  queue._record_history(record, detail="queued again")

  assert len(queue.history()) == 1
  assert queue.history()[0].state == MissionState.SUCCEEDED
  assert queue.history()[0].detail == "queued again"


@pytest.mark.asyncio
async def test_shutdown_suspends_running_mission_for_next_launch() -> None:
  class StoppingPlanner:
    async def run(self, _mission, stop):
      stop.set()
      raise MissionFailedError("shutdown during mission")

  missions = MissionQueue(capacity=1)
  record = await missions.submit("resume me", source="test")
  assert record is not None
  ready = asyncio.Event()
  stop = asyncio.Event()

  await decision_entry(
    missions,
    StoppingPlanner(),  # type: ignore[arg-type]
    ready,
    stop,
  )

  assert ready.is_set()
  assert [item.id for item in missions.pending()] == [record.id]
  assert record.state is MissionState.PENDING
  assert record.finished_at is None
  assert missions.history()[0].detail == (
    "shutdown interrupted mission; resume on next launch"
  )


@pytest.mark.asyncio
async def test_exact_get_and_collection_readers_return_isolated_snapshots() -> None:
  queue = MissionQueue(capacity=1)
  record = await queue.submit("original", source="test")
  assert record is not None

  exact = queue.get(record.id)
  pending = queue.pending()[0]
  records = queue.records()[0]
  assert exact is not None
  exact.order = "changed"
  pending.order = "changed"
  records.order = "changed"
  record.order = "changed"

  assert queue.get(record.id) is not exact
  assert queue.get(record.id).order == "original"  # type: ignore[union-attr]
  assert queue.get("missing") is None


@pytest.mark.asyncio
async def test_update_order_synchronizes_document_plan_and_revision() -> None:
  queue = MissionQueue(capacity=1)
  record = await queue.submit("old order", source="test")
  assert record is not None
  queue.revise(
    MissionDocument(
      mission_id=record.id,
      order=record.order,
      revision=2,
      plan=MissionPlan(plan_id="draft", title=record.order),
    )
  )

  updated = queue.update_order(record.id, "  new order  ", expected_revision=2)
  document = queue.document(record.id)
  assert document is not None and document.plan is not None
  assert updated.order == document.order == document.plan.title == "new order"
  assert document.revision == 3
  assert [revision.document.order for revision in queue.revisions(record.id)] == [
    "old order",
    "old order",
    "new order",
  ]
  with pytest.raises(MissionConflictError) as conflict:
    queue.update_order(record.id, "stale", expected_revision=2)
  assert conflict.value.code == "mission_revision_conflict"


@pytest.mark.asyncio
async def test_mutations_require_physical_pending_and_started_order_is_rejected() -> (
  None
):
  queue = MissionQueue(capacity=1)
  record = await queue.submit("started", source="test")
  assert record is not None
  handed_off = await queue.wait_pending(asyncio.Event())
  assert handed_off is not None
  with pytest.raises(MissionNotPendingError):
    queue.reprioritize(record.id, MissionPriorityBand.HIGH, expected_revision=1)
  queue.mark_running(handed_off)
  assert queue.resubmit(handed_off).value == "admitted"
  with pytest.raises(MissionStartedError):
    queue.update_order(record.id, "replacement", expected_revision=1)
  with pytest.raises(MissionNotFoundError) as missing:
    queue.cancel("missing", expected_revision=1)
  assert missing.value.code == "mission_not_found"


@pytest.mark.asyncio
async def test_reprioritize_and_cancel_preserve_observers_and_archive_callback() -> (
  None
):
  archived = []
  notifications = 0
  queue = MissionQueue(capacity=2, on_finished=archived.append)

  def notified() -> None:
    nonlocal notifications
    notifications += 1

  queue.add_listener(notified)
  low = await queue.submit("low", source="test", priority_band=MissionPriorityBand.LOW)
  normal = await queue.submit("normal", source="test")
  assert low is not None and normal is not None
  baseline = notifications

  raised = queue.reprioritize(low.id, MissionPriorityBand.URGENT, expected_revision=1)
  assert raised.priority_band is MissionPriorityBand.URGENT
  assert queue.document(low.id).priority_band is MissionPriorityBand.URGENT  # type: ignore[union-attr]
  assert queue.best_pending().id == low.id  # type: ignore[union-attr]
  cancelled = queue.cancel(low.id, expected_revision=2, reason="no longer needed")

  assert cancelled.state is MissionState.CANCELLED
  assert cancelled.finished_at is not None
  assert [item.id for item in queue.pending()] == [normal.id]
  assert queue.history()[-1].state is MissionState.CANCELLED
  assert queue.history()[-1].priority_band is MissionPriorityBand.URGENT
  assert archived == [cancelled]
  assert notifications == baseline + 2


def test_mission_session_opens_deterministic_turns_and_completes_unverified() -> None:
  session = MissionSession.create(
    "inspect the north dock", mission_id="m-1", run_id="run-test"
  )

  assert session.phase is MissionPhase.PENDING
  assert session.goal.generation == 1
  assert session.goal.state is GoalGenerationState.ACTIVE

  session.begin()
  turn = session.open_turn()

  assert session.phase is MissionPhase.RUNNING
  assert turn.mission_id == "m-1"
  assert turn.goal_generation == 1
  assert turn.turn_index == 1
  assert turn.request_id == "m-1.g1.t1"
  assert turn.state is MissionTurnState.OPEN
  session.require_current_turn(turn)
  with pytest.raises(MissionTurnConflictError):
    session.open_turn()

  session.settle_turn(turn)
  assert session.active_turn is None
  assert session.last_settled_turn is not None
  assert session.last_settled_turn.state is MissionTurnState.SETTLED

  session.complete()

  assert session.phase is MissionPhase.COMPLETED
  assert session.goal.state is GoalGenerationState.COMPLETED
  assert session.verified_success is False
  assert session.terminal is True
  with pytest.raises(MissionPhaseError):
    session.stop()


def test_mission_session_rejects_invalid_lifecycle_transitions() -> None:
  session = MissionSession.create("inspect", mission_id="m-2", run_id="run-test")

  with pytest.raises(MissionPhaseError):
    session.wait("not running")
  session.begin()
  with pytest.raises(MissionPhaseError):
    session.begin()

  session.wait("waiting for fresh evidence")
  assert session.phase is MissionPhase.WAITING
  assert session.status_reason == "waiting for fresh evidence"
  with pytest.raises(MissionPhaseError):
    session.open_turn()
  session.resume()
  assert session.phase is MissionPhase.RUNNING
  assert session.status_reason is None

  turn = session.open_turn()
  with pytest.raises(MissionTurnConflictError, match="unsettled turn"):
    session.complete()
  session.mark_uncertain("receipt outcome unknown")

  assert session.phase is MissionPhase.UNCERTAIN
  assert session.active_turn is None
  assert session.last_settled_turn is not None
  assert session.status_reason == "receipt outcome unknown"
  assert turn.request_id == "m-2.g1.t1"
  with pytest.raises(MissionPhaseError):
    session.open_turn()
  with pytest.raises(MissionPhaseError):
    session.resume()

  session.stop("operator requested stop")
  assert session.phase is MissionPhase.STOPPED
  assert session.goal.state is GoalGenerationState.STOPPED


def test_goal_replacement_requires_a_settled_turn_and_fences_old_identity() -> None:
  session = MissionSession.create("first goal", mission_id="m-3", run_id="run-test")
  session.begin()
  first = session.open_turn()

  with pytest.raises(MissionGoalConflictError):
    session.replace_goal("second goal")

  session.settle_turn(first)
  replacement = session.replace_goal("second goal")

  assert replacement.generation == 2
  assert replacement.text == "second goal"
  assert len(session.goal_history) == 1
  assert session.goal_history[0].generation == 1
  assert session.goal_history[0].state is GoalGenerationState.SUPERSEDED
  assert session.goal_history[0].text == "first goal"
  with pytest.raises(MissionTurnStaleError):
    session.require_current_turn(first)

  second = session.open_turn()
  assert second.goal_generation == 2
  assert second.turn_index == 2
  assert second.request_id == "m-3.g2.t2"


def test_mission_turn_replay_is_idempotent_but_conflicts_and_stale_ids_reject() -> None:
  session = MissionSession.create("inspect", mission_id="m-4", run_id="run-test")
  session.begin()
  turn = session.open_turn()

  session.settle_turn(turn)
  session.settle_turn(turn)

  assert session.active_turn is None
  assert session.last_settled_turn is not None
  assert session.last_settled_turn.request_id == turn.request_id
  with pytest.raises(MissionTurnStaleError):
    session.require_current_turn(turn)

  current = session.open_turn()
  foreign = current.model_copy(update={"request_id": "m-4.g1.t999"})
  with pytest.raises(MissionTurnStaleError):
    session.settle_turn(foreign)
  session.require_current_turn(current)


def test_mission_session_failure_and_terminal_rules() -> None:
  failed = MissionSession.create("cannot inspect", mission_id="m-5", run_id="run-test")
  failed.fail("invalid plan")

  assert failed.phase is MissionPhase.FAILED
  assert failed.goal.state is GoalGenerationState.FAILED
  assert failed.status_reason == "invalid plan"
  assert failed.terminal is True
  with pytest.raises(MissionPhaseError):
    failed.begin()

  pending_stop = MissionSession.create(
    "stop before start", mission_id="m-6", run_id="run-test"
  )
  pending_stop.stop()
  assert pending_stop.phase is MissionPhase.STOPPED
  assert pending_stop.goal.state is GoalGenerationState.STOPPED


def test_mission_session_validates_input_and_bounds_request_id() -> None:
  with pytest.raises(ValidationError):
    MissionSession.create("   ", mission_id="m-7", run_id="run-test")
  with pytest.raises(ValidationError):
    MissionSession.create("inspect", mission_id="not valid", run_id="run-test")
  with pytest.raises(ValidationError):
    MissionSession(
      mission_id="m-8",
      run_id="run-test",
      goal={"generation": 1, "text": "inspect"},
      unexpected=True,
    )
  with pytest.raises(MissionDomainError):
    session = MissionSession.create("inspect", mission_id="m-9", run_id="run-test")
    session.begin()
    session.wait("   ")

  long_id = "m" * 128
  session = MissionSession.create("inspect", mission_id=long_id, run_id="run-test")
  session.begin()
  turn = session.open_turn()

  assert len(turn.request_id) <= 128
  assert turn.request_id.startswith("mission-")


def test_record_plan_is_opaque_hashed_and_idempotent() -> None:
  session = MissionSession.create("inspect", mission_id="m-10", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  raw_plan = '{ "steps": ["inspect", "report"], "note": "keep spacing" }\n'

  plan = session.record_plan(turn, raw_plan)

  assert plan.plan_text == raw_plan
  assert plan.size_bytes == len(raw_plan.encode("utf-8"))
  assert plan.plan_sha256 == sha256(raw_plan.encode("utf-8")).hexdigest()
  assert plan.revision == 1
  assert plan.goal_generation == 1
  assert plan.turn_index == 1
  assert plan.request_id == turn.request_id
  assert session.plan_revision == 1
  assert session.current_plan == plan
  assert session.record_plan(turn, raw_plan) == plan

  with pytest.raises(MissionPlanConflictError):
    session.record_plan(turn, '{"steps":[]}')
  with pytest.raises(ValidationError, match="size does not match"):
    MissionPlanEnvelope(
      mission_id="m-10",
      goal_generation=1,
      turn_index=1,
      request_id=turn.request_id,
      revision=2,
      plan_text=raw_plan,
      size_bytes=1,
      plan_sha256=sha256(raw_plan.encode("utf-8")).hexdigest(),
    )
  with pytest.raises(ValidationError, match="SHA-256 does not match"):
    MissionPlanEnvelope(
      mission_id="m-10",
      goal_generation=1,
      turn_index=1,
      request_id=turn.request_id,
      revision=2,
      plan_text=raw_plan,
      size_bytes=len(raw_plan.encode("utf-8")),
      plan_sha256="0" * 64,
    )

  session.settle_turn(turn)
  assert session.current_plan is None
  assert session.plan_history == [plan]


def test_plan_history_is_fenced_by_turn_and_goal_generation() -> None:
  session = MissionSession.create("first goal", mission_id="m-11", run_id="run-test")
  session.begin()
  first = session.open_turn()
  first_plan = session.record_plan(first, '{"goal":1}')
  session.settle_turn(first)
  session.replace_goal("second goal")

  with pytest.raises(MissionTurnStaleError):
    session.record_plan(first, '{"goal":1}')

  second = session.open_turn()
  second_plan = session.record_plan(second, '{"goal":2}')

  assert [plan.goal_generation for plan in session.plan_history] == [1, 2]
  assert [plan.revision for plan in session.plan_history] == [1, 2]
  assert session.plan_history == [first_plan, second_plan]
  assert session.current_plan == second_plan


def test_plan_history_is_bounded_while_revision_remains_monotonic() -> None:
  session = MissionSession.create(
    "repeat",
    mission_id="m-12",
    run_id="run-test",
    max_turns=65,
  )
  session.begin()

  revisions = []
  for turn_index in range(1, 66):
    turn = session.open_turn()
    plan = session.record_plan(turn, f'{{"turn":{turn_index}}}')
    revisions.append(plan.revision)
    assert plan.turn_index == turn_index
    session.settle_turn(turn)

  assert revisions == list(range(1, 66))
  assert session.plan_revision == 65
  assert len(session.plan_history) == 64
  assert session.plan_history[0].revision == 2
  assert session.plan_history[-1].revision == 65


def test_plan_output_rejects_blank_and_oversized_content() -> None:
  session = MissionSession.create("inspect", mission_id="m-13", run_id="run-test")
  session.begin()
  turn = session.open_turn()

  with pytest.raises(MissionDomainError, match="must not be blank"):
    session.record_plan(turn, "   ")
  with pytest.raises(MissionPlanLimitError):
    session.record_plan(turn, "x" * 65_537)

  assert session.plan_revision == 0
  assert session.plan_history == []
  assert session.current_plan is None


def test_plan_output_requires_running_phase_and_is_retained_after_uncertain() -> None:
  session = MissionSession.create("inspect", mission_id="m-14", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect"]}')
  session.wait("fresh evidence required")

  with pytest.raises(MissionPhaseError):
    session.record_plan(turn, '{"steps":["different"]}')

  session.resume()
  session.mark_uncertain("outcome unknown")

  assert session.current_plan is None
  assert session.plan_history == [plan]
  with pytest.raises(MissionPhaseError):
    session.record_plan(turn, '{"steps":["late"]}')


def test_working_todos_project_dependencies_and_required_work() -> None:
  session = MissionSession.create(
    "inspect and report", mission_id="m-15", run_id="run-test"
  )
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect","report"]}')

  todos = session.replace_todos(
    turn,
    plan.revision,
    [
      MissionTodoDraft(id="inspect", title="Inspect the scene", required=True),
      MissionTodoDraft(id="report", title="Report the result", after=["inspect"]),
    ],
  )

  assert [item.id for item in todos] == ["inspect", "report"]
  assert todos[0].state is MissionTodoState.READY
  assert todos[0].required is True
  assert todos[0].source_index == 1
  assert todos[1].state is MissionTodoState.BLOCKED
  assert todos[1].reason == "waiting_on: inspect"
  assert todos[1].plan_revision == plan.revision
  assert session.todo_plan_revision == plan.revision


def test_working_todos_require_a_matching_current_plan_revision() -> None:
  session = MissionSession.create("inspect", mission_id="m-16", run_id="run-test")
  session.begin()
  turn = session.open_turn()

  with pytest.raises(MissionDomainError, match="record the current raw Plan"):
    session.replace_todos(
      turn,
      1,
      [MissionTodoDraft(id="inspect", title="Inspect")],
    )

  plan = session.record_plan(turn, '{"steps":["inspect"]}')
  with pytest.raises(MissionTodoConflictError, match="current Plan revision"):
    session.replace_todos(
      turn,
      plan.revision + 1,
      [MissionTodoDraft(id="inspect", title="Inspect")],
    )


def test_working_todo_replacement_is_idempotent_and_conflicts_are_rejected() -> None:
  session = MissionSession.create("inspect", mission_id="m-17", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect"]}')
  drafts = [MissionTodoDraft(id="inspect", title="Inspect")]

  first = session.replace_todos(turn, plan.revision, drafts)
  assert session.replace_todos(turn, plan.revision, drafts) == first

  with pytest.raises(MissionTodoConflictError, match="different Todo projection"):
    session.replace_todos(
      turn,
      plan.revision,
      [MissionTodoDraft(id="inspect", title="Inspect differently")],
    )


def test_working_todo_transitions_are_single_active_and_unlock_dependents() -> None:
  session = MissionSession.create("inspect", mission_id="m-18", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect","report","cleanup"]}')
  session.replace_todos(
    turn,
    plan.revision,
    [
      MissionTodoDraft(id="inspect", title="Inspect"),
      MissionTodoDraft(id="report", title="Report", after=["inspect"]),
      MissionTodoDraft(id="cleanup", title="Clean up", after=["report"]),
    ],
  )

  assert session.begin_todo("inspect").state is MissionTodoState.EXECUTING
  assert session.active_todo is not None
  with pytest.raises(MissionTodoConflictError, match="already active"):
    session.begin_todo("report")
  assert (
    session.mark_todo_waiting_receipt("inspect").state
    is MissionTodoState.WAITING_RECEIPT
  )
  assert session.mark_todo_verifying("inspect").state is MissionTodoState.VERIFYING
  assert session.complete_todo("inspect").state is MissionTodoState.DONE

  report = next(item for item in session.todos if item.id == "report")
  cleanup = next(item for item in session.todos if item.id == "cleanup")
  assert report.state is MissionTodoState.READY
  assert cleanup.state is MissionTodoState.BLOCKED

  session.begin_todo("report")
  session.fail_todo("report", "speaker unavailable")
  report = next(item for item in session.todos if item.id == "report")
  cleanup = next(item for item in session.todos if item.id == "cleanup")
  assert report.state is MissionTodoState.FAILED
  assert cleanup.state is MissionTodoState.BLOCKED
  assert cleanup.reason == "dependency_failed: report"


def test_working_todos_reject_invalid_dependencies_and_cycles() -> None:
  session = MissionSession.create("inspect", mission_id="m-19", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["a","b"]}')

  with pytest.raises(MissionTodoConflictError, match="IDs must be unique"):
    session.replace_todos(
      turn,
      plan.revision,
      [
        MissionTodoDraft(id="same", title="First"),
        MissionTodoDraft(id="same", title="Second"),
      ],
    )
  with pytest.raises(MissionTodoConflictError, match="unknown dependencies"):
    session.replace_todos(
      turn,
      plan.revision,
      [MissionTodoDraft(id="a", title="A", after=["missing"])],
    )
  with pytest.raises(MissionTodoConflictError, match="cycle"):
    session.replace_todos(
      turn,
      plan.revision,
      [
        MissionTodoDraft(id="a", title="A", after=["b"]),
        MissionTodoDraft(id="b", title="B", after=["a"]),
      ],
    )
  with pytest.raises(ValidationError, match="cannot depend on itself"):
    MissionTodoDraft(id="a", title="A", after=["a"])


def test_new_plan_supersedes_unsettled_todos_and_active_work_blocks_replacement() -> (
  None
):
  session = MissionSession.create("inspect", mission_id="m-20", run_id="run-test")
  session.begin()
  first = session.open_turn()
  first_plan = session.record_plan(first, '{"steps":["inspect"]}')
  session.replace_todos(
    first,
    first_plan.revision,
    [MissionTodoDraft(id="inspect", title="Inspect")],
  )
  session.settle_turn(first)

  second = session.open_turn()
  second_plan = session.record_plan(second, '{"steps":["report"]}')
  assert session.todos == []
  assert session.todo_history[0].id == "inspect"
  assert session.todo_history[0].state is MissionTodoState.SUPERSEDED
  session.replace_todos(
    second,
    second_plan.revision,
    [MissionTodoDraft(id="report", title="Report")],
  )

  assert [item.id for item in session.todos] == ["report"]

  session.begin_todo("report")
  session.settle_turn(second)
  third = session.open_turn()
  with pytest.raises(MissionPlanConflictError, match="Todo item is still active"):
    session.record_plan(third, '{"steps":["cleanup"]}')

  session.mark_todo_verifying("report")
  session.complete_todo("report")
  third_plan = session.record_plan(third, '{"steps":["cleanup"]}')
  session.replace_todos(
    third,
    third_plan.revision,
    [MissionTodoDraft(id="cleanup", title="Clean up")],
  )
  assert session.todo_history[-1].id == "report"
  assert session.todo_history[-1].state is MissionTodoState.DONE


def test_attention_prioritizes_active_then_required_then_ready_work() -> None:
  now = datetime(2026, 12, 3, 5, 0, tzinfo=UTC)
  session = MissionSession.create("inspect", mission_id="m-21", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["optional","required","blocked"]}')
  session.replace_todos(
    turn,
    plan.revision,
    [
      MissionTodoDraft(id="optional", title="Optional work"),
      MissionTodoDraft(id="required", title="Required work", required=True),
      MissionTodoDraft(id="blocked", title="Blocked work", after=["optional"]),
    ],
  )

  attention = session.recompute_attention(now)

  assert attention.focus_todo_id == "required"
  assert attention.focus_reason is MissionFocusReason.REQUIRED_READY
  assert attention.ready_todo_ids == ["optional", "required"]
  assert attention.blocked_todo_ids == ["blocked"]
  assert attention.revision == 1
  assert session.recompute_attention(now) == attention

  session.begin_todo("required")
  attention = session.recompute_attention(now)
  assert attention.focus_todo_id == "required"
  assert attention.focus_reason is MissionFocusReason.ACTIVE
  assert attention.active_todo_id == "required"
  assert attention.revision == 2

  session.mark_todo_verifying("required")
  session.complete_todo("required")
  attention = session.recompute_attention(now)
  assert attention.focus_todo_id == "optional"
  assert attention.focus_reason is MissionFocusReason.READY
  assert attention.active_todo_id is None

  session.wait("waiting for evidence")
  attention = session.recompute_attention(now)
  assert attention.focus_todo_id is None
  assert attention.focus_reason is MissionFocusReason.WAITING


def test_working_memory_is_deterministic_and_filters_old_goal_generations() -> None:
  now = datetime(2026, 12, 3, 5, 10, tzinfo=UTC)
  session = MissionSession.create("inspect", mission_id="m-22", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect"]}')
  session.replace_todos(
    turn,
    plan.revision,
    [MissionTodoDraft(id="inspect", title="Inspect")],
  )

  first = session.record_memory(
    MissionMemoryKind.OBSERVATION_RECEIVED,
    now,
    evidence_ref="snapshot-1",
    summary="fresh camera observation",
    item_id="inspect",
    turn=turn,
  )
  second = session.record_memory(
    MissionMemoryKind.RECEIPT_RECEIVED,
    now + timedelta(seconds=1),
    command_id="m-22.g1.t1",
    summary="completed",
    turn=turn,
  )
  attention = session.recompute_attention(now + timedelta(seconds=1))

  assert first.event_id == "m-22.m1"
  assert second.event_id == "m-22.m2"
  assert attention.recent_memory_ids == ["m-22.m1", "m-22.m2"]
  assert attention.fresh_evidence_ids == ["snapshot-1"]

  session.settle_turn(turn)
  session.replace_goal("report")
  session.record_memory(
    MissionMemoryKind.GOAL_RECEIVED,
    now + timedelta(seconds=2),
    summary="new goal",
  )
  attention = session.recompute_attention(now + timedelta(seconds=2))

  assert attention.recent_memory_ids == ["m-22.m3"]
  assert attention.fresh_evidence_ids == []
  assert len(session.working_memory) == 3


def test_working_memory_bounds_event_count_and_tracks_omissions() -> None:
  start = datetime(2026, 12, 3, 5, 20, tzinfo=UTC)
  session = MissionSession.create("inspect", mission_id="m-23", run_id="run-test")
  session.begin()

  for index in range(70):
    session.record_memory(
      MissionMemoryKind.OBSERVATION_RECEIVED,
      start + timedelta(seconds=index),
      evidence_ref=f"snapshot-{index}",
      summary=f"observation {index}",
    )

  assert len(session.working_memory) == 64
  assert session.working_memory_omitted == 6
  assert session.memory_sequence == 70
  assert session.working_memory[0].event_id == "m-23.m7"
  assert session.working_memory[-1].event_id == "m-23.m70"
  assert session.attention is not None
  assert session.attention.omitted_memory_count == 6


def test_working_memory_applies_ttl_and_byte_bounds() -> None:
  start = datetime(2026, 12, 3, 5, 30, tzinfo=UTC)
  session = MissionSession.create("inspect", mission_id="m-24", run_id="run-test")
  session.begin()
  session.record_memory(
    MissionMemoryKind.PLAN_RECEIVED,
    start,
    summary="old plan",
  )
  latest = session.record_memory(
    MissionMemoryKind.PLAN_RECEIVED,
    start + timedelta(minutes=5, seconds=1),
    summary="new plan",
  )

  assert session.working_memory == [latest]
  assert session.working_memory_omitted == 1

  for index in range(60):
    session.record_memory(
      MissionMemoryKind.OBSERVATION_RECEIVED,
      start + timedelta(minutes=5, seconds=2 + index),
      evidence_ref=f"large-{index}",
      summary="x" * 512,
    )

  total_bytes = sum(
    len(event.model_dump_json().encode("utf-8")) for event in session.working_memory
  )
  assert total_bytes <= 32_768
  assert len(session.working_memory) < 60
  assert session.working_memory_omitted > 1


def test_attention_clears_focus_for_uncertain_but_memory_remains() -> None:
  now = datetime(2026, 12, 3, 5, 40, tzinfo=UTC)
  session = MissionSession.create("inspect", mission_id="m-25", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect"]}')
  session.replace_todos(
    turn,
    plan.revision,
    [MissionTodoDraft(id="inspect", title="Inspect")],
  )
  event = session.record_memory(
    MissionMemoryKind.ACTION_SUBMITTED,
    now,
    item_id="inspect",
    turn=turn,
    summary="submitted",
  )
  session.mark_uncertain("receipt unknown")
  attention = session.recompute_attention(now + timedelta(seconds=1))

  assert attention.focus_todo_id is None
  assert attention.focus_reason is MissionFocusReason.UNCERTAIN
  assert attention.active_todo_id is None
  assert attention.recent_memory_ids == [event.event_id]


def test_turn_settlement_records_bounded_execution_history() -> None:
  session = MissionSession.create("inspect", mission_id="m-26", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect"]}')

  record = session.settle_turn(
    turn,
    outcome=MissionTurnOutcome.COMPLETED,
    bridge_status="terminal",
    action_ids=("arm-inspect-1",),
    receipt_ids=("receipt-1",),
    observation_refs=("snapshot-after-1",),
    reason="terminal receipt and fresh observation",
  )

  assert record.turn.request_id == turn.request_id
  assert record.plan_revision == plan.revision
  assert record.outcome is MissionTurnOutcome.COMPLETED
  assert record.action_ids == ["arm-inspect-1"]
  assert record.receipt_ids == ["receipt-1"]
  assert record.bridge_status == "terminal"
  assert session.turn_history == [record]
  assert session.last_settled_turn is not None
  assert session.last_settled_turn.state is MissionTurnState.SETTLED

  replay = session.settle_turn(
    turn,
    outcome=MissionTurnOutcome.COMPLETED,
    bridge_status="terminal",
    action_ids=("arm-inspect-1",),
    receipt_ids=("receipt-1",),
    observation_refs=("snapshot-after-1",),
    reason="terminal receipt and fresh observation",
  )
  assert replay == record
  with pytest.raises(MissionTurnConflictError, match="conflicts"):
    session.settle_turn(turn, outcome=MissionTurnOutcome.FAILED)


def test_turn_history_and_plan_history_are_bounded() -> None:
  session = MissionSession.create(
    "repeat",
    mission_id="m-27",
    run_id="run-test",
    max_turns=65,
  )
  session.begin()

  for turn_index in range(1, 66):
    turn = session.open_turn()
    plan = session.record_plan(turn, f'{{"turn":{turn_index}}}')
    session.settle_turn(turn)
    assert plan.revision == turn_index

  assert len(session.plan_history) == 64
  assert len(session.turn_history) == 64
  assert session.plan_history_omitted == 1
  assert session.turn_history_omitted == 1
  assert session.plan_history[0].revision == 2
  assert session.turn_history[0].turn.turn_index == 2

  byte_session = MissionSession.create("bytes", mission_id="m-28", run_id="run-test")
  byte_session.begin()
  for turn_index in range(1, 6):
    turn = byte_session.open_turn()
    byte_session.record_plan(turn, str(turn_index) + "x" * 60_000)
    byte_session.settle_turn(turn)

  assert len(byte_session.plan_history) == 4
  assert byte_session.plan_history_omitted == 1
  assert byte_session.plan_history[0].revision == 2
  assert byte_session.plan_history[-1].revision == 5


def test_session_validator_rejects_cross_field_inconsistency() -> None:
  with pytest.raises(ValidationError, match="active turn belongs"):
    MissionSession(
      mission_id="m-29",
      run_id="run-test",
      phase=MissionPhase.RUNNING,
      goal={"generation": 1, "text": "inspect"},
      active_turn={
        "mission_id": "other",
        "goal_generation": 1,
        "turn_index": 1,
        "request_id": "other.g1.t1",
      },
      turn_count=1,
    )
  with pytest.raises(ValidationError, match="plan_revision requires"):
    MissionSession(
      mission_id="m-30",
      run_id="run-test",
      goal={"generation": 1, "text": "inspect"},
      plan_revision=1,
    )


def test_working_memory_identity_and_attention_inputs_are_fenced() -> None:
  now = datetime(2026, 12, 3, 6, 30, tzinfo=UTC)
  session = MissionSession.create("inspect", mission_id="m-36", run_id="run-test")
  state = session.model_dump()
  assert "attention" not in state

  foreign = MissionMemoryEvent(
    event_id="other.m1",
    kind=MissionMemoryKind.GOAL_RECEIVED,
    mission_id="other",
    goal_generation=1,
    occurred_at=now,
  )
  with pytest.raises(ValidationError, match="another Mission identity"):
    MissionSession.model_validate({**state, "working_memory": [foreign.model_dump()]})

  future = foreign.model_copy(
    update={"event_id": "m-36.m1", "mission_id": "m-36", "goal_generation": 2}
  )
  with pytest.raises(ValidationError, match="invalid goal generation"):
    MissionSession.model_validate({**state, "working_memory": [future.model_dump()]})

  with pytest.raises(ValidationError, match="Extra inputs are not permitted"):
    MissionSession.model_validate(
      {
        **state,
        "attention": {
          "revision": 1,
          "focus_reason": "pending",
        },
      }
    )


def test_todos_require_a_retained_plan_and_verified_success_is_unavailable() -> None:
  with pytest.raises(ValidationError, match="retained Plan revision"):
    MissionSession(
      mission_id="m-37",
      run_id="run-test",
      goal={"generation": 1, "text": "inspect"},
      todo_plan_revision=1,
      todos=[
        MissionTodoItem(
          id="inspect",
          plan_revision=1,
          source_index=1,
          title="Inspect",
        )
      ],
    )

  session = MissionSession.create("inspect", mission_id="m-38", run_id="run-test")
  with pytest.raises(ValidationError, match="verified_success"):
    MissionSession.model_validate({**session.model_dump(), "verified_success": True})
  with pytest.raises(TypeError):
    session.complete(verified_success=True)


def test_active_todo_blocks_goal_replacement_and_completion() -> None:
  session = MissionSession.create("inspect", mission_id="m-31", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect"]}')
  session.replace_todos(
    turn,
    plan.revision,
    [MissionTodoDraft(id="inspect", title="Inspect", required=True)],
  )
  session.begin_todo("inspect")
  session.settle_turn(turn)

  with pytest.raises(MissionGoalConflictError, match="Todo item"):
    session.replace_goal("new goal")
  with pytest.raises(MissionTodoConflictError, match="active Todo"):
    session.complete()


def test_active_todo_blocks_a_new_plan_until_it_is_settled() -> None:
  session = MissionSession.create("inspect", mission_id="m-39", run_id="run-test")
  session.begin()
  first = session.open_turn()
  plan = session.record_plan(first, '{"steps":["inspect"]}')
  session.replace_todos(
    first,
    plan.revision,
    [MissionTodoDraft(id="inspect", title="Inspect")],
  )
  session.begin_todo("inspect")

  assert session.record_plan(first, '{"steps":["inspect"]}') == plan
  session.settle_turn(first)
  second = session.open_turn()
  with pytest.raises(MissionPlanConflictError, match="Todo item is still active"):
    session.record_plan(second, '{"steps":["different"]}')

  session.mark_todo_verifying("inspect")
  session.complete_todo("inspect")
  replacement = session.record_plan(second, '{"steps":["different"]}')
  assert replacement.revision == 2


def test_required_todo_must_reach_verification_before_completion() -> None:
  session = MissionSession.create("inspect", mission_id="m-32", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect"]}')
  session.replace_todos(
    turn,
    plan.revision,
    [MissionTodoDraft(id="inspect", title="Inspect", required=True)],
  )
  session.begin_todo("inspect")
  session.settle_turn(turn)

  with pytest.raises(MissionTodoConflictError, match="verification"):
    session.complete_todo("inspect")
  session.mark_todo_verifying("inspect")
  session.complete_todo("inspect")
  session.complete()
  assert session.phase is MissionPhase.COMPLETED


def test_todo_and_lifecycle_changes_refresh_attention_and_memory() -> None:
  now = datetime(2026, 12, 3, 6, 0, tzinfo=UTC)
  session = MissionSession.create("inspect", mission_id="m-33", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect"]}', now=now)
  session.replace_todos(
    turn,
    plan.revision,
    [MissionTodoDraft(id="inspect", title="Inspect")],
    now=now,
  )
  session.begin_todo("inspect", now=now)

  assert session.attention is not None
  assert session.attention.focus_todo_id == "inspect"
  assert session.attention.active_todo_id == "inspect"
  assert [event.kind for event in session.working_memory] == [
    MissionMemoryKind.PLAN_RECEIVED,
    MissionMemoryKind.TODO_READY,
    MissionMemoryKind.FOCUS_CHANGED,
  ]

  session.mark_uncertain("receipt unknown", now=now)
  assert session.attention is not None
  assert session.attention.focus_reason is MissionFocusReason.UNCERTAIN
  assert session.active_todo is None
  assert session.turn_history[-1].outcome is MissionTurnOutcome.UNCERTAIN
  assert session.working_memory[-1].kind is MissionMemoryKind.MISSION_UNCERTAIN


def test_stop_and_failure_abort_active_todo() -> None:
  stopped = MissionSession.create("inspect", mission_id="m-34", run_id="run-test")
  stopped.begin()
  stopped_turn = stopped.open_turn()
  stopped_plan = stopped.record_plan(stopped_turn, '{"steps":["inspect"]}')
  stopped.replace_todos(
    stopped_turn,
    stopped_plan.revision,
    [MissionTodoDraft(id="inspect", title="Inspect")],
  )
  stopped.begin_todo("inspect")
  stopped.stop()
  assert stopped.active_todo is None
  assert stopped.todos[0].state is MissionTodoState.FAILED

  failed = MissionSession.create("inspect", mission_id="m-35", run_id="run-test")
  failed.begin()
  failed_turn = failed.open_turn()
  failed_plan = failed.record_plan(failed_turn, '{"steps":["inspect"]}')
  failed.replace_todos(
    failed_turn,
    failed_plan.revision,
    [MissionTodoDraft(id="inspect", title="Inspect")],
  )
  failed.begin_todo("inspect")
  failed.fail("protocol failure")
  assert failed.active_todo is None
  assert failed.todos[0].state is MissionTodoState.FAILED


def test_turn_budget_fails_closed_without_opening_a_new_turn() -> None:
  session = MissionSession.create(
    "inspect",
    mission_id="m-40",
    run_id="run-test",
    max_turns=1,
  )
  session.begin()
  turn = session.open_turn()
  session.settle_turn(turn)

  assert session.remaining_turns == 0
  with pytest.raises(MissionTurnBudgetError, match="turn budget exhausted"):
    session.open_turn()
  assert session.phase is MissionPhase.FAILED
  assert session.status_reason == "turn budget exhausted"
  assert session.turn_count == 1


def test_run_identity_and_turn_budget_are_fixed_after_construction() -> None:
  session = MissionSession.create(
    "inspect",
    mission_id="m-46",
    run_id="run-test",
    max_turns=2,
  )

  with pytest.raises(MissionIdentityLockedError, match="run_id cannot change"):
    session.run_id = "run-other"
  with pytest.raises(MissionIdentityLockedError, match="max_turns cannot change"):
    session.max_turns = 3
  assert session.run_id == "run-test"
  assert session.max_turns == 2


def test_normalized_turn_result_binds_identity_todo_and_is_idempotent() -> None:
  now = datetime(2026, 12, 4, 2, 0, tzinfo=UTC)
  session = MissionSession.create(
    "inspect",
    mission_id="m-41",
    run_id="run-test",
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
  result = MissionTurnResult(
    run_id="run-test",
    mission_id="m-41",
    goal_generation=turn.goal_generation,
    turn_index=turn.turn_index,
    request_id=turn.request_id,
    plan_revision=plan.revision,
    plan_sha256=plan.plan_sha256,
    todo_id="inspect",
    outcome=MissionTurnOutcome.COMPLETED,
    bridge_status="completed",
    action_ids=["action-1"],
    receipt_ids=["receipt-1"],
    observation_refs=["snapshot-1"],
    reason="terminal receipt and fresh observation",
    recorded_at=now,
  )

  with pytest.raises(MissionResultConflictError, match="another Run"):
    session.apply_turn_result(result.model_copy(update={"run_id": "run-other"}))
  with pytest.raises(MissionResultConflictError, match="opaque Plan"):
    session.apply_turn_result(result.model_copy(update={"plan_sha256": "0" * 64}))
  with pytest.raises(MissionTodoConflictError, match="active Todo identity"):
    session.apply_turn_result(result.model_copy(update={"todo_id": "other"}))
  with pytest.raises(MissionTurnStaleError):
    session.apply_turn_result(
      result.model_copy(
        update={
          "goal_generation": 2,
          "turn_index": 2,
          "request_id": "m-41.g2.t2",
        }
      )
    )

  record = session.apply_turn_result(result, now=now)
  assert record.run_id == "run-test"
  assert record.todo_id == "inspect"
  assert record.plan_sha256 == plan.plan_sha256
  assert record.outcome is MissionTurnOutcome.COMPLETED
  assert session.active_turn is None
  assert session.active_todo is not None
  assert session.active_todo.state is MissionTodoState.VERIFYING
  assert session.apply_turn_result(result, now=now) == record

  conflicting = result.model_copy(update={"reason": "different result"})
  with pytest.raises(MissionResultConflictError, match="retained settlement"):
    session.apply_turn_result(conflicting)


@pytest.mark.parametrize(
  "outcome",
  [MissionTurnOutcome.REJECTED, MissionTurnOutcome.FAILED],
)
def test_rejected_and_failed_results_fail_the_active_todo(
  outcome: MissionTurnOutcome,
) -> None:
  now = datetime(2026, 12, 4, 2, 10, tzinfo=UTC)
  session = MissionSession.create("inspect", mission_id="m-42", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect"]}')
  session.replace_todos(
    turn,
    plan.revision,
    [MissionTodoDraft(id="inspect", title="Inspect")],
  )
  session.begin_todo("inspect")
  result = MissionTurnResult(
    run_id="run-test",
    mission_id="m-42",
    goal_generation=1,
    turn_index=1,
    request_id=turn.request_id,
    plan_revision=plan.revision,
    plan_sha256=plan.plan_sha256,
    todo_id="inspect",
    outcome=outcome,
    bridge_status=outcome.value,
    action_ids=["action-1"],
    receipt_ids=["receipt-1"],
    reason="downstream refused",
    recorded_at=now,
  )

  record = session.apply_turn_result(result, now=now)

  assert record.outcome is outcome
  assert session.phase is MissionPhase.RUNNING
  assert session.active_todo is None
  assert session.todos[0].state is MissionTodoState.FAILED


@pytest.mark.parametrize(
  ("outcome", "phase"),
  [
    (MissionTurnOutcome.UNCERTAIN, MissionPhase.UNCERTAIN),
    (MissionTurnOutcome.STOPPED, MissionPhase.STOPPED),
  ],
)
def test_uncertain_and_stopped_results_terminalize_automatic_progress(
  outcome: MissionTurnOutcome,
  phase: MissionPhase,
) -> None:
  now = datetime(2026, 12, 4, 2, 20, tzinfo=UTC)
  session = MissionSession.create("inspect", mission_id="m-43", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect"]}')
  session.replace_todos(
    turn,
    plan.revision,
    [MissionTodoDraft(id="inspect", title="Inspect")],
  )
  session.begin_todo("inspect")
  result = MissionTurnResult(
    run_id="run-test",
    mission_id="m-43",
    goal_generation=1,
    turn_index=1,
    request_id=turn.request_id,
    plan_revision=plan.revision,
    plan_sha256=plan.plan_sha256,
    todo_id="inspect",
    outcome=outcome,
    bridge_status=outcome.value,
    action_ids=["action-1"],
    reason="downstream result requires inhibition",
    recorded_at=now,
  )

  record = session.apply_turn_result(result, now=now)

  assert record.outcome is outcome
  assert session.phase is phase
  assert session.active_turn is None
  assert session.active_todo is None


def test_mission_context_is_deterministic_bounded_and_non_authoritative() -> None:
  now = datetime(2026, 12, 4, 2, 30, tzinfo=UTC)
  session = MissionSession.create(
    "inspect the bay and report unsafe conditions",
    mission_id="m-44",
    run_id="run-test",
    max_turns=4,
  )
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(
    turn,
    '{"steps":["inspect","report"],"note":"raw plan remains opaque"}',
    now=now,
  )
  session.replace_todos(
    turn,
    plan.revision,
    [
      MissionTodoDraft(id="inspect", title="Inspect the bay", required=True),
      MissionTodoDraft(id="report", title="Report the result", after=["inspect"]),
    ],
    now=now,
  )
  session.begin_todo("inspect", now=now)
  result = MissionTurnResult(
    run_id="run-test",
    mission_id="m-44",
    goal_generation=1,
    turn_index=1,
    request_id=turn.request_id,
    plan_revision=plan.revision,
    plan_sha256=plan.plan_sha256,
    todo_id="inspect",
    outcome=MissionTurnOutcome.COMPLETED,
    bridge_status="completed",
    action_ids=["action-1"],
    receipt_ids=["receipt-1"],
    observation_refs=["snapshot-1"],
    reason="fresh evidence",
    recorded_at=now,
  )
  session.apply_turn_result(result, now=now)
  budget = MissionContextBudget()

  context = session.build_mission_context(now, budget=budget)

  assert context.run_id == "run-test"
  assert context.goal_generation == 1
  assert context.turn_count == 1
  assert context.remaining_turns == 3
  assert context.focus_todo is not None
  assert context.focus_todo.id == "inspect"
  assert context.plan_revision == plan.revision
  assert context.plan_sha256 == plan.plan_sha256
  assert context.recent_turns[0].receipt_ids == ["receipt-1"]
  assert context.recent_turns[0].recorded_at == now
  assert len(context.model_dump_json().encode("utf-8")) <= budget.total_bytes
  assert "prompt" not in context.model_dump()
  assert "image" not in context.model_dump()
  assert "mission_context" not in session.model_dump()
  assert session.build_mission_context(now, budget=budget) == context

  session.record_memory(
    MissionMemoryKind.OBSERVATION_RECEIVED,
    now + timedelta(seconds=1),
    summary="new observation",
    evidence_ref="snapshot-2",
  )
  revised = session.build_mission_context(now + timedelta(seconds=1), budget=budget)
  assert revised.revision == context.revision + 1
  assert revised.recent_event_ids != context.recent_event_ids


def test_mission_context_applies_plan_todo_turn_and_event_budgets() -> None:
  now = datetime(2026, 12, 4, 2, 40, tzinfo=UTC)
  session = MissionSession.create(
    "inspect the bay",
    mission_id="m-45",
    run_id="run-test",
    max_turns=8,
  )
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, "x" * 5_000, now=now)
  session.replace_todos(
    turn,
    plan.revision,
    [
      MissionTodoDraft(id=f"todo-{index}", title=f"Todo {index}") for index in range(12)
    ],
    now=now,
  )
  session.apply_turn_result(
    MissionTurnResult(
      run_id="run-test",
      mission_id="m-45",
      goal_generation=1,
      turn_index=1,
      request_id=turn.request_id,
      plan_revision=plan.revision,
      plan_sha256=plan.plan_sha256,
      outcome=MissionTurnOutcome.COMPLETED,
      recorded_at=now,
    ),
    now=now,
  )
  budget = MissionContextBudget(
    total_bytes=8_192,
    plan_bytes=128,
    max_ready_todos=2,
    max_blocked_todos=1,
    max_recent_turns=0,
    max_recent_events=2,
  )

  context = session.build_mission_context(now, budget=budget)

  assert context.plan_preview is not None
  assert len(context.plan_preview.encode("utf-8")) <= 128
  assert context.omitted_plan_bytes == plan.size_bytes - 128
  assert len(context.ready_todo_ids) == 2
  assert len(context.attention.ready_todo_ids) == 2
  assert context.omitted_todo_count == 10
  assert context.recent_turns == []
  assert context.omitted_turn_count == 1
  assert len(context.recent_event_ids) <= 2
  assert len(context.model_dump_json().encode("utf-8")) <= budget.total_bytes


def test_mission_context_fails_closed_when_safety_fields_exceed_budget() -> None:
  now = datetime(2026, 12, 4, 2, 50, tzinfo=UTC)
  session = MissionSession.create(
    "😀" * 4_096,
    mission_id="m-47",
    run_id="run-test",
  )
  session.begin()
  budget = MissionContextBudget(total_bytes=8_192, plan_bytes=0)

  with pytest.raises(MissionContextLimitError, match="minimum Mission context"):
    session.build_mission_context(now, budget=budget)


@pytest.mark.asyncio
async def test_plan_dispatch_port_is_structural_opaque_and_idempotent() -> None:
  session = MissionSession.create("inspect", mission_id="m-48", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  opaque_plan = '{"command":"do not parse","note":"kept byte-for-byte"}'
  plan = session.record_plan(turn, opaque_plan)
  dispatch = FakeMissionPlanDispatchPort()
  result_port = FakeMissionExecutionResultPort(session)

  assert isinstance(dispatch, MissionPlanDispatchPort)
  assert isinstance(result_port, MissionExecutionResultPort)
  await dispatch.dispatch_plan(session.run_id, plan)
  await dispatch.dispatch_plan(session.run_id, plan)

  assert dispatch.dispatches == [(session.run_id, plan)]
  assert dispatch.dispatches[0][1].plan_text == opaque_plan
  assert dispatch.dispatches[0][1].size_bytes == len(opaque_plan.encode("utf-8"))

  conflicting = MissionPlanEnvelope(
    mission_id=plan.mission_id,
    goal_generation=plan.goal_generation,
    turn_index=plan.turn_index,
    request_id=plan.request_id,
    revision=plan.revision,
    plan_text="different opaque Plan",
    size_bytes=len(b"different opaque Plan"),
    plan_sha256=sha256(b"different opaque Plan").hexdigest(),
  )
  with pytest.raises(MissionPlanConflictError, match="different Run or opaque Plan"):
    await dispatch.dispatch_plan(session.run_id, conflicting)
  with pytest.raises(MissionPlanConflictError, match="different Run or opaque Plan"):
    await dispatch.dispatch_plan("run-other", plan)


def test_mission_core_seams_import_no_concrete_runtime_boundary() -> None:
  mission = Path(__file__).parents[2] / "core" / "mission"
  forbidden = ("ei.core.bridge", "ei.core.system", "ei.node")
  for filename in ("gates.py", "ports.py"):
    tree = ast.parse((mission / filename).read_text(encoding="utf-8"))
    imported: list[str] = []
    for node in ast.walk(tree):
      if isinstance(node, ast.Import):
        imported.extend(alias.name for alias in node.names)
      elif isinstance(node, ast.ImportFrom) and node.module is not None:
        imported.append(node.module)
    assert not [name for name in imported if name.startswith(forbidden)]


@pytest.mark.parametrize(
  ("bridge_status", "outcome", "phase"),
  [
    ("completed", MissionTurnOutcome.COMPLETED, MissionPhase.RUNNING),
    ("rejected", MissionTurnOutcome.REJECTED, MissionPhase.RUNNING),
    ("failed", MissionTurnOutcome.FAILED, MissionPhase.RUNNING),
    ("unknown", MissionTurnOutcome.UNCERTAIN, MissionPhase.UNCERTAIN),
    ("stopped", MissionTurnOutcome.STOPPED, MissionPhase.STOPPED),
  ],
)
@pytest.mark.asyncio
async def test_execution_result_fake_applies_all_terminal_outcomes_idempotently(
  bridge_status: str,
  outcome: MissionTurnOutcome,
  phase: MissionPhase,
) -> None:
  now = datetime(2026, 12, 5, 3, 0, tzinfo=UTC)
  session = MissionSession.create("inspect", mission_id="m-49", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect"]}')
  port = FakeMissionExecutionResultPort(session)
  result = MissionTurnResult(
    run_id=session.run_id,
    mission_id=session.mission_id,
    goal_generation=turn.goal_generation,
    turn_index=turn.turn_index,
    request_id=turn.request_id,
    plan_revision=plan.revision,
    plan_sha256=plan.plan_sha256,
    outcome=outcome,
    bridge_status=bridge_status,
    action_ids=["command-1"],
    receipt_ids=["receipt-1"],
    observation_refs=["observation-1"],
    reason=f"{bridge_status} result",
    recorded_at=now,
  )

  await port.receive(result)
  await port.receive(result)

  assert port.results == [result]
  assert session.phase is phase
  assert session.active_turn is None
  assert len(session.turn_history) == 1
  assert session.turn_history[0].outcome is outcome
  assert session.turn_history[0].action_ids == ["command-1"]
  assert session.turn_history[0].receipt_ids == ["receipt-1"]
  assert session.turn_history[0].observation_refs == ["observation-1"]


@pytest.mark.asyncio
async def test_execution_result_fake_rejects_cross_run_late_and_stale_results() -> None:
  now = datetime(2026, 12, 5, 3, 10, tzinfo=UTC)
  session = MissionSession.create("inspect", mission_id="m-50", run_id="run-test")
  session.begin()
  first_turn = session.open_turn()
  first_plan = session.record_plan(first_turn, '{"steps":["inspect"]}')
  port = FakeMissionExecutionResultPort(session)
  result = MissionTurnResult(
    run_id=session.run_id,
    mission_id=session.mission_id,
    goal_generation=first_turn.goal_generation,
    turn_index=first_turn.turn_index,
    request_id=first_turn.request_id,
    plan_revision=first_plan.revision,
    plan_sha256=first_plan.plan_sha256,
    outcome=MissionTurnOutcome.COMPLETED,
    bridge_status="completed",
    action_ids=["command-1"],
    receipt_ids=["receipt-1"],
    observation_refs=["observation-1"],
    recorded_at=now,
  )
  await port.receive(result)
  second_turn = session.open_turn()
  second_plan = session.record_plan(second_turn, '{"steps":["report"]}')

  with pytest.raises(MissionResultConflictError, match="retained settlement"):
    await port.receive(result.model_copy(update={"reason": "late conflicting result"}))
  with pytest.raises(MissionResultConflictError, match="another Run"):
    await port.receive(
      MissionTurnResult(
        run_id="run-other",
        mission_id=session.mission_id,
        goal_generation=second_turn.goal_generation,
        turn_index=second_turn.turn_index,
        request_id=second_turn.request_id,
        plan_revision=second_plan.revision,
        plan_sha256=second_plan.plan_sha256,
        outcome=MissionTurnOutcome.COMPLETED,
        recorded_at=now,
      )
    )
  with pytest.raises(MissionTurnStaleError):
    await port.receive(
      MissionTurnResult(
        run_id=session.run_id,
        mission_id=session.mission_id,
        goal_generation=second_turn.goal_generation,
        turn_index=second_turn.turn_index,
        request_id="stale-request",
        plan_revision=second_plan.revision,
        plan_sha256=second_plan.plan_sha256,
        outcome=MissionTurnOutcome.COMPLETED,
        recorded_at=now,
      )
    )

  assert port.results == [result]
  assert session.active_turn == second_turn
  assert len(session.turn_history) == 1


def test_frame_gate_allows_the_current_plan_without_side_effects() -> None:
  session = MissionSession.create(
    "inspect",
    mission_id="m-51",
    run_id="run-test",
    max_turns=1,
  )
  session.begin()
  turn = session.open_turn()
  session.record_plan(turn, '{"steps":["inspect"]}')
  session.replace_todos(
    turn,
    session.plan_revision,
    [MissionTodoDraft(id="inspect", title="Inspect", required=True)],
  )
  session.begin_todo("inspect")
  before = session.model_dump()

  decision = evaluate_frame_gate(session, turn, MissionGateFence())

  assert decision.allowed is True
  assert decision.reason_code is MissionGateReasonCode.ALLOWED
  assert session.model_dump() == before
  assert session.attention is None


def test_frame_gate_rejects_phase_turn_plan_and_unsettled_actions() -> None:
  pending = MissionSession.create("inspect", mission_id="m-52", run_id="run-test")
  pending_turn = MissionTurn(
    mission_id=pending.mission_id,
    goal_generation=1,
    turn_index=1,
    request_id="pending-request",
  )
  assert (
    evaluate_frame_gate(pending, pending_turn).reason_code
    is MissionGateReasonCode.MISSION_NOT_RUNNING
  )

  session = MissionSession.create("inspect", mission_id="m-53", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  foreign = turn.model_copy(update={"request_id": "foreign-request"})
  assert (
    evaluate_frame_gate(session, foreign).reason_code
    is MissionGateReasonCode.ACTIVE_TURN_MISMATCH
  )
  assert (
    evaluate_frame_gate(session, turn).reason_code is MissionGateReasonCode.PLAN_MISSING
  )

  session.record_plan(turn, '{"steps":["inspect"]}')
  blocked = evaluate_frame_gate(
    session,
    turn,
    MissionGateFence(unsettled_action_ids=["command-1"]),
  )
  assert blocked.reason_code is MissionGateReasonCode.UNSETTLED_ACTION
  assert blocked.detail == "command-1"
  assert not blocked.allowed


def _completed_result(
  session: MissionSession,
  *,
  action_ids: list[str] | None = None,
  observation_refs: list[str] | None = None,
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
    outcome=MissionTurnOutcome.COMPLETED,
    bridge_status="completed",
    action_ids=action_ids or [],
    observation_refs=observation_refs or [],
    recorded_at=datetime(2026, 12, 5, 4, 0, tzinfo=UTC),
  )


def test_next_turn_gate_requires_fresh_evidence_only_after_actions() -> None:
  no_action = MissionSession.create("inspect", mission_id="m-54", run_id="run-test")
  no_action.begin()
  turn = no_action.open_turn()
  no_action.record_plan(turn, '{"steps":["think"]}')
  no_action.apply_turn_result(_completed_result(no_action))
  no_action_before = no_action.model_dump()

  decision = evaluate_next_turn_gate(no_action)

  assert decision.allowed is True
  assert decision.reason_code is MissionGateReasonCode.ALLOWED
  assert no_action.model_dump() == no_action_before

  with_action = MissionSession.create("inspect", mission_id="m-55", run_id="run-test")
  with_action.begin()
  turn = with_action.open_turn()
  with_action.record_plan(turn, '{"steps":["inspect"]}')
  with_action.apply_turn_result(
    _completed_result(with_action, action_ids=["command-1"])
  )
  with_action_before = with_action.model_dump()
  missing = evaluate_next_turn_gate(with_action)
  assert missing.reason_code is MissionGateReasonCode.FRESH_OBSERVATION_MISSING
  assert not missing.allowed
  assert with_action.model_dump() == with_action_before


@pytest.mark.parametrize(
  ("outcome", "reason", "phase"),
  [
    (
      MissionTurnOutcome.REJECTED,
      MissionGateReasonCode.PREVIOUS_OUTCOME_REJECTED,
      MissionPhase.FAILED,
    ),
    (
      MissionTurnOutcome.FAILED,
      MissionGateReasonCode.PREVIOUS_OUTCOME_FAILED,
      MissionPhase.FAILED,
    ),
    (
      MissionTurnOutcome.UNCERTAIN,
      MissionGateReasonCode.PREVIOUS_OUTCOME_UNCERTAIN,
      MissionPhase.UNCERTAIN,
    ),
    (
      MissionTurnOutcome.STOPPED,
      MissionGateReasonCode.PREVIOUS_OUTCOME_STOPPED,
      MissionPhase.STOPPED,
    ),
  ],
)
def test_next_turn_gate_blocks_unsettled_terminal_results(
  outcome: MissionTurnOutcome,
  reason: MissionGateReasonCode,
  phase: MissionPhase,
) -> None:
  session = MissionSession.create("inspect", mission_id="m-56", run_id="run-test")
  session.begin()
  turn = session.open_turn()
  plan = session.record_plan(turn, '{"steps":["inspect"]}')
  session.apply_turn_result(
    MissionTurnResult(
      run_id=session.run_id,
      mission_id=session.mission_id,
      goal_generation=turn.goal_generation,
      turn_index=turn.turn_index,
      request_id=turn.request_id,
      plan_revision=plan.revision,
      plan_sha256=plan.plan_sha256,
      outcome=outcome,
      recorded_at=datetime(2026, 12, 5, 4, 5, tzinfo=UTC),
    )
  )
  before = session.model_dump()

  decision = evaluate_next_turn_gate(session)

  assert not decision.allowed
  assert decision.reason_code is reason
  assert decision.suggested_phase is phase
  assert session.model_dump() == before


def test_next_turn_gate_enforces_turn_budget() -> None:
  session = MissionSession.create(
    "inspect",
    mission_id="m-57",
    run_id="run-test",
    max_turns=1,
  )
  session.begin()
  turn = session.open_turn()
  session.record_plan(turn, '{"steps":["think"]}')
  session.apply_turn_result(_completed_result(session))

  decision = evaluate_next_turn_gate(session)

  assert not decision.allowed
  assert decision.reason_code is MissionGateReasonCode.TURN_BUDGET_EXHAUSTED


@pytest.mark.parametrize(
  ("status", "stop_confirmed", "outcome", "phase", "reason"),
  [
    (
      MissionDownstreamStatus.SUCCEEDED,
      False,
      MissionTurnOutcome.COMPLETED,
      None,
      MissionGateReasonCode.DOWNSTREAM_SUCCEEDED,
    ),
    (
      MissionDownstreamStatus.COMPLETED,
      False,
      MissionTurnOutcome.COMPLETED,
      None,
      MissionGateReasonCode.DOWNSTREAM_SUCCEEDED,
    ),
    (
      MissionDownstreamStatus.REJECTED,
      False,
      MissionTurnOutcome.REJECTED,
      MissionPhase.FAILED,
      MissionGateReasonCode.DOWNSTREAM_REJECTED,
    ),
    (
      MissionDownstreamStatus.FAILED,
      False,
      MissionTurnOutcome.FAILED,
      MissionPhase.FAILED,
      MissionGateReasonCode.DOWNSTREAM_FAILED,
    ),
    (
      MissionDownstreamStatus.CANCELLED,
      False,
      MissionTurnOutcome.FAILED,
      MissionPhase.FAILED,
      MissionGateReasonCode.DOWNSTREAM_CANCELLED,
    ),
    (
      MissionDownstreamStatus.CANCELLED,
      True,
      MissionTurnOutcome.STOPPED,
      MissionPhase.STOPPED,
      MissionGateReasonCode.DOWNSTREAM_CONFIRMED_STOP,
    ),
    (
      MissionDownstreamStatus.TIMED_OUT,
      False,
      MissionTurnOutcome.UNCERTAIN,
      MissionPhase.UNCERTAIN,
      MissionGateReasonCode.DOWNSTREAM_TIMED_OUT,
    ),
    (
      MissionDownstreamStatus.OUTCOME_UNKNOWN,
      False,
      MissionTurnOutcome.UNCERTAIN,
      MissionPhase.UNCERTAIN,
      MissionGateReasonCode.DOWNSTREAM_UNKNOWN,
    ),
    (
      MissionDownstreamStatus.UNKNOWN,
      False,
      MissionTurnOutcome.UNCERTAIN,
      MissionPhase.UNCERTAIN,
      MissionGateReasonCode.DOWNSTREAM_UNKNOWN,
    ),
    (
      MissionDownstreamStatus.STOPPED,
      False,
      MissionTurnOutcome.UNCERTAIN,
      MissionPhase.UNCERTAIN,
      MissionGateReasonCode.DOWNSTREAM_STOP_UNCERTAIN,
    ),
    (
      MissionDownstreamStatus.STOPPED,
      True,
      MissionTurnOutcome.STOPPED,
      MissionPhase.STOPPED,
      MissionGateReasonCode.DOWNSTREAM_CONFIRMED_STOP,
    ),
    (
      MissionDownstreamStatus.STOP_UNCERTAIN,
      False,
      MissionTurnOutcome.UNCERTAIN,
      MissionPhase.UNCERTAIN,
      MissionGateReasonCode.DOWNSTREAM_STOP_UNCERTAIN,
    ),
  ],
)
def test_terminal_status_coordination_preserves_uncertainty_and_stop_fence(
  status: MissionDownstreamStatus,
  stop_confirmed: bool,
  outcome: MissionTurnOutcome,
  phase: MissionPhase | None,
  reason: MissionGateReasonCode,
) -> None:
  decision = coordinate_terminal_status(status, stop_confirmed=stop_confirmed)

  assert decision.outcome is outcome
  assert decision.suggested_phase is phase
  assert decision.reason_code is reason
  assert decision.stop_confirmed is stop_confirmed


def test_verified_completion_requires_bound_todo_evidence_and_sets_flag_after_pass() -> (
  None
):
  session = MissionSession.create(
    "inspect",
    mission_id="m-58",
    run_id="run-test",
    max_turns=2,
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
  result = _completed_result(
    session,
    action_ids=["command-1"],
    observation_refs=["snapshot-1"],
  )
  session.apply_turn_result(result)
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
        evidence_refs=["snapshot-1"],
      )
    ],
  )
  before = session.model_dump()

  gate = evaluate_completion_gate(session, evidence)
  applied = apply_verified_completion(session, evidence)

  assert gate.allowed is True
  assert applied.allowed is True
  assert session.phase is MissionPhase.COMPLETED
  assert session.verified_success is True
  assert session.model_dump()["verified_success"] is True
  assert before["phase"] == MissionPhase.RUNNING.value


def test_verified_completion_rejects_foreign_unknown_and_incomplete_evidence() -> None:
  session = MissionSession.create(
    "inspect",
    mission_id="m-59",
    run_id="run-test",
    max_turns=2,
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
    _completed_result(
      session,
      action_ids=["command-1"],
      observation_refs=["snapshot-1"],
    )
  )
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
        evidence_refs=["snapshot-1"],
      )
    ],
  )
  verifying = session.model_dump()

  incomplete = evaluate_completion_gate(session, evidence)
  assert (
    incomplete.reason_code is MissionGateReasonCode.COMPLETION_TODO_EVIDENCE_MISMATCH
  )
  assert session.model_dump() == verifying
  foreign = evaluate_completion_gate(
    session,
    evidence.model_copy(update={"run_id": "run-other"}),
  )
  assert foreign.reason_code is MissionGateReasonCode.COMPLETION_IDENTITY_MISMATCH
  assert session.model_dump() == verifying

  session.complete_todo("inspect")
  done = session.model_dump()
  unknown = evaluate_completion_gate(
    session,
    evidence.model_copy(
      update={
        "required_todos": [
          MissionTodoCompletionEvidence(
            todo_id="inspect",
            evidence_refs=["snapshot-unknown"],
          )
        ]
      }
    ),
  )
  assert unknown.reason_code is MissionGateReasonCode.COMPLETION_EVIDENCE_UNKNOWN
  assert session.model_dump() == done
  assert session.verified_success is False
