"""Pure semantic plan edits, dependency admission and outcome aggregation."""

from __future__ import annotations

from ei.core.mission.decision.command import CommandReply as _Reply
from ei.core.mission.plans import (
  ActionRecord,
  PlanEdit,
  PlanEditKind,
  PlanStep,
  PlanStepStatus,
  StepOutcome,
  StepRecord,
)


def _aggregate_step_outcome(
  actions: list[ActionRecord],
) -> tuple[StepOutcome, str | None]:
  """Aggregate one reply's action outcomes into the step outcome (§3.3).

  All actions succeeded → ``succeeded``; any failed → ``failed`` (the first
  failure's reason explains the step); otherwise a timed-out action aborts
  the step. ``actions`` is never empty for an executed step — the concluding
  reply is handled as a ``final`` step before this runs.
  """
  if not actions:
    return StepOutcome.ABORTED, None
  if all(action.outcome is StepOutcome.SUCCEEDED for action in actions):
    return StepOutcome.SUCCEEDED, None
  for action in actions:
    if action.outcome is StepOutcome.FAILED:
      return StepOutcome.FAILED, action.reason
  for action in actions:
    if action.outcome is StepOutcome.ABORTED:
      return StepOutcome.ABORTED, action.reason
  return StepOutcome.ABORTED, None


def _repeated_successful_action(
  reply: _Reply, sentence: str | None, steps: list[StepRecord]
) -> ActionRecord | None:
  """Return a successful action repeated for the same semantic outcome."""
  if sentence is None:
    return None
  normalized_sentence = " ".join(sentence.lower().split())
  successful = [
    (step, action)
    for step in steps
    for action in step.actions
    if action.outcome is StepOutcome.SUCCEEDED
    and " ".join((step.sentence or "").lower().split()) == normalized_sentence
  ]
  for invocation in reply.actions:
    repeated = next(
      (
        action
        for _, action in successful
        if action.action == invocation.action
        and action.robot_id == invocation.robot_id
        and action.device_id == invocation.device_id
        and action.arguments == invocation.arguments
      ),
      None,
    )
    if repeated is not None:
      return repeated
  return None


def _reply_step_sentence(reply: _Reply, plan: list[PlanStep]) -> str | None:
  """Return the semantic outcome selected by one primitive reply."""
  selected_id = reply.plan_step_id
  if selected_id is None:
    return None
  edited = next(
    (
      edit.sentence
      for edit in reversed(reply.plan_edits)
      if edit.step_id == selected_id and edit.sentence
    ),
    None,
  )
  if edited is not None:
    return edited
  selected = next((step for step in plan if step.id == selected_id), None)
  return selected.sentence if selected is not None else None


def _apply_plan_edits(plan: list[PlanStep], edits: list[PlanEdit]) -> list[PlanStep]:
  """Apply edits without allowing completed or executing work to change."""
  result = [item.model_copy(deep=True) for item in plan]
  for edit in edits:
    existing = next((item for item in result if item.id == edit.step_id), None)
    if edit.op is PlanEditKind.ADD:
      if existing is not None:
        raise ValueError(f"plan step {edit.step_id!r} already exists")
      result.append(PlanStep(id=edit.step_id, sentence=edit.sentence or ""))
    elif edit.op is PlanEditKind.EDIT:
      if existing is None:
        raise ValueError(f"unknown plan step {edit.step_id!r}")
      if existing.required:
        raise ValueError(f"required plan step {edit.step_id!r} cannot be edited")
      if existing.status not in {PlanStepStatus.PENDING, PlanStepStatus.FAILED}:
        raise ValueError(f"plan step {edit.step_id!r} has already started")
      existing.sentence = edit.sentence or ""
      existing.status = PlanStepStatus.PENDING
      existing.commands = []
      existing.reason = None
      existing.evidence = None
    elif edit.op is PlanEditKind.REMOVE:
      if existing is None:
        raise ValueError(f"unknown plan step {edit.step_id!r}")
      if existing.required:
        raise ValueError(f"required plan step {edit.step_id!r} cannot be removed")
      if existing.status not in {PlanStepStatus.PENDING, PlanStepStatus.FAILED}:
        raise ValueError(f"plan step {edit.step_id!r} has already started")
      result = [item for item in result if item.id != edit.step_id]
    elif edit.op is PlanEditKind.COMPLETE:
      if existing is None:
        raise ValueError(f"unknown plan step {edit.step_id!r}")
      if existing.status is not PlanStepStatus.VERIFYING:
        raise ValueError(
          f"plan step {edit.step_id!r} is not awaiting explicit verification"
        )
      if not edit.sentence:
        raise ValueError(f"plan step {edit.step_id!r} completion needs evidence")
      existing.status = PlanStepStatus.DONE
      existing.evidence = edit.sentence
      existing.reason = None
    elif edit.op is PlanEditKind.RETRY:
      if existing is None:
        raise ValueError(f"unknown plan step {edit.step_id!r}")
      if existing.status not in {PlanStepStatus.VERIFYING, PlanStepStatus.FAILED}:
        raise ValueError(f"plan step {edit.step_id!r} cannot be retried yet")
      existing.status = PlanStepStatus.PENDING
      existing.commands = []
      existing.reason = None
      existing.evidence = None
    elif edit.op is PlanEditKind.FAIL:
      if existing is None:
        raise ValueError(f"unknown plan step {edit.step_id!r}")
      if existing.status in {PlanStepStatus.RUNNING, PlanStepStatus.DONE}:
        raise ValueError(f"plan step {edit.step_id!r} cannot be failed now")
      if not edit.sentence:
        raise ValueError(f"plan step {edit.step_id!r} failure needs a reason")
      existing.status = PlanStepStatus.FAILED
      existing.reason = edit.sentence
      existing.evidence = None
  return result


def _describe_plan_edits(edits: list[PlanEdit]) -> str:
  """One compact history phrase for a reply's plan mutations."""
  parts: list[str] = []
  for edit in edits:
    if edit.op is PlanEditKind.ADD:
      parts.append(f"add {edit.step_id} ({edit.sentence})")
    elif edit.op is PlanEditKind.EDIT:
      parts.append(f"edit {edit.step_id}")
    elif edit.op is PlanEditKind.REMOVE:
      parts.append(f"remove {edit.step_id}")
    elif edit.op is PlanEditKind.COMPLETE:
      parts.append(f"complete {edit.step_id}")
    elif edit.op is PlanEditKind.RETRY:
      parts.append(f"retry {edit.step_id}")
    elif edit.op is PlanEditKind.FAIL:
      parts.append(f"fail {edit.step_id}")
  return "; ".join(parts)


def _has_ready_step(plan: list[PlanStep]) -> bool:
  """Return whether the controller can execute validated pending work now."""
  return bool(_ready_step_ids(plan))


def _ready_step_ids(plan: list[PlanStep]) -> set[str]:
  """Return pending step IDs whose declared dependencies have settled."""
  by_id = {step.id: step for step in plan}
  ready: set[str] = set()
  for step in plan:
    if step.status is not PlanStepStatus.PENDING:
      continue
    dependencies = [by_id.get(dependency) for dependency in step.after]
    if any(dependency is None for dependency in dependencies):
      continue
    if all(
      dependency.status in {PlanStepStatus.DONE, PlanStepStatus.FAILED}
      for dependency in dependencies
      if dependency is not None
    ) and (
      step.terminal
      or all(
        dependency.status is PlanStepStatus.DONE
        for dependency in dependencies
        if dependency is not None
      )
    ):
      ready.add(step.id)
  return ready


def _unsummarized_plan_steps(
  plan: list[PlanStep], *, summarized: bool
) -> list[PlanStep]:
  """Hide settled step detail after it has entered the Mission summary."""
  if not summarized:
    return plan
  return [
    step
    for step in plan
    if step.status not in {PlanStepStatus.DONE, PlanStepStatus.FAILED}
  ]
