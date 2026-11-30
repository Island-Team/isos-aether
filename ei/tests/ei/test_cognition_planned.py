"""Reserved model and mission boundaries must not pretend to execute work."""

from __future__ import annotations

from importlib import import_module

import pytest
from ei.core.system.node_registry import BUILTIN_PLACEMENTS


@pytest.mark.parametrize(
  "layer,component,factory",
  [
    ("cognition", "model", "create_manager"),
    ("mission", "tools", "create_tool_runtime"),
    ("mission", "skills", "create_skill_runtime"),
    ("mission", "state", "create_state_builder"),
    ("mission", "evaluation", "create_evaluator"),
  ],
)
def test_planned_component_creation_is_explicitly_unavailable(
  layer: str, component: str, factory: str
) -> None:
  module = import_module(f"ei.core.{layer}.{component}")
  with pytest.raises(NotImplementedError, match="planned and unavailable"):
    getattr(module, factory)()


def test_unimplemented_neural_components_are_not_builtin_nodes() -> None:
  assert "ei.cognition.model.infer@v0.2" in BUILTIN_PLACEMENTS
  assert "ei.cognition.model.manager@v0.2" not in BUILTIN_PLACEMENTS
  for component in ("tools", "skills", "evaluation"):
    assert not any(
      type_id.startswith(f"ei.mission.{component}.") for type_id in BUILTIN_PLACEMENTS
    )
