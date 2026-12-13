"""Restricted SDK declarations preserve catalog visibility without execution."""

from __future__ import annotations

import pytest
from ei.lib.node import compile_node, start
from ei.node.cognition.policy.system1_native import System1Native
from ei.node.cognition.policy.system1_python import System1Python
from ei.node.cognition.policy.vla import Vla
from ei.node.cognition.world.predictor import Predictor
from ei.node.mission.decision.planner import Planner
from ei.node.mission.memory.recall import Recall
from ei.node.mission.memory.remember import Remember


@pytest.mark.parametrize(
  "cls,port,input_type,output_type,model",
  [
    (
      System1Python,
      "input",
      "grounded_goal@v0.2",
      "motion_proposal@v0.2",
      True,
    ),
    (
      System1Native,
      "input",
      "grounded_goal@v0.2",
      "motion_proposal@v0.2",
      True,
    ),
    (Vla, "input", "vla_input@v0.2", "grounded_goal@v0.2", True),
    (
      Predictor,
      "candidate",
      "motion_proposal@v0.2",
      "prediction@v0.2",
      False,
    ),
    (
      Recall,
      "query",
      "memory_reference@v0.2",
      "memory_reference@v0.2",
      False,
    ),
    (
      Remember,
      "record",
      "memory_reference@v0.2",
      "memory_reference@v0.2",
      False,
    ),
  ],
)
def test_direct_declarations_preserve_catalog_and_reject_runtime(
  cls, port, input_type, output_type, model
):
  spec = compile_node(cls)
  definition = spec.definition()
  catalog = definition.catalog()
  assert definition.graph_error == "isolated_node_only"
  assert definition.runtime_factory is None
  assert catalog["capabilities"] == []
  assert definition.routes == ()
  assert definition.bridge is False
  assert catalog["implementation"] == {"kind": "built_in"}
  assert "service_inputs" not in catalog
  assert catalog["availability"] == (
    "requires_verified_model" if model else "ready_for_direct_invocation"
  )
  assert catalog["package_required"] is model
  assert catalog["inputs"] == [
    {
      "name": port,
      "port_type": "sub",
      "description": "One bounded typed input.",
      "data_type": input_type,
      "data_class": "evidence",
      "transport": "in_process",
      "delivery_mode": "event",
      "cardinality": "many",
      "required": False,
      "contract": {"owner": "ei", "id": port + "-local", "version": "1"},
    }
  ]
  assert catalog["outputs"][0]["data_type"] == output_type
  fields = {field["name"]: field for field in catalog["settings_fields"]}
  assert fields["max_input_age_ms"] == {
    "name": "max_input_age_ms",
    "data_type": "integer",
    "default": 5000,
    "min": 1,
    "max": 60000,
    "unit": "ms",
    "required": False,
  }
  assert fields["max_output_bytes"]["unit"] == "byte"
  assert fields["max_rate_hz"]["unit"] == "Hz"
  assert fields["frame_id"] == {
    "name": "frame_id",
    "data_type": "string",
    "required": False,
  }
  with pytest.raises(ValueError, match="isolated_node_only"):
    start(cls)


def test_planner_is_catalogued_but_unavailable_before_model_package():
  definition = compile_node(Planner).definition()
  catalog = definition.catalog()
  assert definition.runtime_factory is None
  assert definition.graph_error == "missing_model_package"
  assert catalog["availability"] == "requires_verified_model"
  assert catalog["package_required"] is True
  assert catalog["capabilities"] == []
  assert {field["name"] for field in catalog["settings_fields"]} == {"execution"}
  assert catalog["settings_fields"][0]["default"]["queue_capacity"] == 64
  assert [port["name"] for port in catalog["inputs"]] == ["selected", "snapshot"]
  assert [port["name"] for port in catalog["outputs"]] == ["proposal", "plan_state"]
  with pytest.raises(ValueError, match="missing_model_package"):
    start(Planner)


def test_restricted_discovery_contains_only_seven_authored_types():
  from ei.core.system.builtins import definitions

  expected = {
    compile_node(cls).id
    for cls in (System1Python, System1Native, Vla, Predictor, Recall, Remember, Planner)
  }
  actual = {key for key, value in definitions().items() if value.graph_error}
  assert actual == expected and len(actual) == 7
