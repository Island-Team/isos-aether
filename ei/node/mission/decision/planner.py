"""Gated planner declaration; no graph runtime is available."""

from typing import Any

from ei.lib.node import Node, Reject, Settings, Setup, node, shared_payload
from ei.node.node import _contract


@node(
  "ei.mission.decision.planner@v0.2",
  documentation="ei/mission/decision.md",
  graph_error="missing_model_package",
  availability="requires_verified_model",
  package_required=True,
)
class Planner(Node[Settings]):
  """Produces typed primitive proposals and plan state from a mission and context."""

  def setup(self, setup: Setup) -> None:
    for name, identifier, description, data_class in (
      (
        "selected",
        "selected_mission@v0.2",
        "Selected mission from queue.",
        "mission",
      ),
      (
        "snapshot",
        "context_snapshot@v0.2",
        "Context snapshot from builder.",
        "evidence",
      ),
    ):
      setup.input(
        name,
        shared_payload(identifier),
        self.unavailable,
        description=description,
        data_class=data_class,
        required=False,
        contract=_contract(name),
      )
    for name, identifier, description, data_class in (
      (
        "proposal",
        "primitive_proposal@v0.2",
        "Typed primitive proposal.",
        "proposal",
      ),
      ("plan_state", "plan_state@v0.2", "Plan state update.", "mission"),
    ):
      setup.output(
        name,
        shared_payload(identifier),
        description=description,
        data_class=data_class,
        contract=_contract(name),
      )

  def unavailable(self, value: dict[str, Any]) -> None:
    raise Reject("missing_model_package")
