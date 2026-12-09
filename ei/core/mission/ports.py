"""Mission-side ports for opaque Plan dispatch and normalized result intake.

The concrete Node/System adapter owns semantic Plan parsing, command
validation and EOS submission. This module carries only Mission identities and
domain values so Core never imports Bridge, selects a Dispatcher or interprets
hardware payloads.
"""

from __future__ import annotations

from typing import Protocol, runtime_checkable

from ei.core.mission.records import (
  MissionPlanConflictError,
  MissionPlanEnvelope,
  MissionSession,
  MissionTurnResult,
)

__all__ = [
  "FakeMissionExecutionResultPort",
  "FakeMissionPlanDispatchPort",
  "MissionExecutionResultPort",
  "MissionPlanDispatchPort",
]


@runtime_checkable
class MissionPlanDispatchPort(Protocol):
  """Substitution seam for handing one opaque Plan to a downstream adapter.

  ``plan`` already binds the Mission, goal generation, Turn, request, Plan
  revision, exact UTF-8 size and SHA-256. ``run_id`` binds the external IsOS
  Run. Implementations may reject the dispatch, but they never parse or
  reinterpret the Plan or grant execution authority.
  """

  async def dispatch_plan(self, run_id: str, plan: MissionPlanEnvelope) -> None:
    """Submit one Plan snapshot; a repeated identical submission is a no-op."""
    ...


@runtime_checkable
class MissionExecutionResultPort(Protocol):
  """Substitution seam for receiving one normalized Mission Turn result.

  The adapter owns association and idempotency checks before delivery. Mission
  accepts at most one result for the active Turn; late or conflicting results
  never replace an existing settlement.
  """

  async def receive(self, result: MissionTurnResult) -> None:
    """Receive one normalized result for association with the active Turn."""
    ...


class FakeMissionPlanDispatchPort:
  """Deterministic in-process Plan sink for Mission tests."""

  def __init__(self) -> None:
    self._dispatches: list[tuple[str, MissionPlanEnvelope]] = []
    self._by_turn: dict[tuple[str, int, int, str], tuple[str, MissionPlanEnvelope]] = {}

  @property
  def dispatches(self) -> list[tuple[str, MissionPlanEnvelope]]:
    """Return isolated references to admitted dispatch values."""

    return list(self._dispatches)

  async def dispatch_plan(self, run_id: str, plan: MissionPlanEnvelope) -> None:
    key = (plan.mission_id, plan.goal_generation, plan.turn_index, plan.request_id)
    candidate = (run_id, plan)
    existing = self._by_turn.get(key)
    if existing is not None:
      if existing == candidate:
        return
      raise MissionPlanConflictError(
        "this Turn already dispatched a different Run or opaque Plan"
      )
    self._by_turn[key] = candidate
    self._dispatches.append(candidate)


class FakeMissionExecutionResultPort:
  """Apply normalized results to one live MissionSession for tests.

  The fake deliberately delegates Turn, Plan, Todo, Run and late-result
  association to ``MissionSession.apply_turn_result``. It records only results
  accepted by that domain boundary.
  """

  def __init__(self, session: MissionSession) -> None:
    self._session = session
    self._results: list[MissionTurnResult] = []

  @property
  def results(self) -> list[MissionTurnResult]:
    """Return the accepted normalized results without duplicates."""

    return list(self._results)

  async def receive(self, result: MissionTurnResult) -> None:
    self._session.apply_turn_result(result)
    if result not in self._results:
      self._results.append(result)
