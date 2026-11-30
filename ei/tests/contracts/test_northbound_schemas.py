"""EI wire models must match the IsOS-owned northbound JSON Schemas."""

from __future__ import annotations

import json
from pathlib import Path

from ei.core.bridge.operator.models.invoke import (
  PrimitiveInvokeAck,
  PrimitiveInvokeError,
  PrimitiveInvokeRequest,
)
from ei.core.bridge.operator.models.mission import (
  MissionCommandAck,
  MissionCommandError,
  MissionCommandRequest,
)
from ei.core.bridge.operator.models.primitives import PrimitivesSnapshot
from ei.core.bridge.operator.models.skills import (
  SkillCommandAck,
  SkillCommandError,
  SkillCommandRequest,
  SkillExecutionSnapshot,
  SkillsSnapshot,
  SkillWatchRequest,
)

SCHEMA_DRAFT = "https://json-schema.org/draft/2020-12/schema"
SCHEMA_ROOT = Path(__file__).resolve().parents[3] / "contract/schemas/northbound"


def test_northbound_schemas_match_their_wire_models() -> None:
  cases = {
    "mission_command_request.v1.json": (
      "ei.contracts.northbound.mission_command_request.v1",
      MissionCommandRequest,
    ),
    "mission_command_ack.v1.json": (
      "ei.contracts.northbound.mission_command_ack.v1",
      MissionCommandAck,
    ),
    "mission_command_error.v1.json": (
      "ei.contracts.northbound.mission_command_error.v1",
      MissionCommandError,
    ),
    "primitive_invoke_request.v1.json": (
      "ei.contracts.northbound.primitive_invoke_request.v1",
      PrimitiveInvokeRequest,
    ),
    "primitive_invoke_ack.v1.json": (
      "ei.contracts.northbound.primitive_invoke_ack.v1",
      PrimitiveInvokeAck,
    ),
    "primitive_invoke_error.v1.json": (
      "ei.contracts.northbound.primitive_invoke_error.v1",
      PrimitiveInvokeError,
    ),
    "primitives_snapshot.v1.json": (
      "ei.contracts.northbound.primitives_snapshot.v1",
      PrimitivesSnapshot,
    ),
    "skills_snapshot.json": (
      "ei.contracts.northbound.skills_snapshot.v2",
      SkillsSnapshot,
    ),
    "skill_command_request.v1.json": (
      "ei.contracts.northbound.skill_command_request.v1",
      SkillCommandRequest,
    ),
    "skill_command_ack.v1.json": (
      "ei.contracts.northbound.skill_command_ack.v1",
      SkillCommandAck,
    ),
    "skill_command_error.v1.json": (
      "ei.contracts.northbound.skill_command_error.v1",
      SkillCommandError,
    ),
    "skill_execution_snapshot.v1.json": (
      "ei.contracts.northbound.skill_execution_snapshot.v1",
      SkillExecutionSnapshot,
    ),
    "skill_watch_request.v1.json": (
      "ei.contracts.northbound.skill_watch_request.v1",
      SkillWatchRequest,
    ),
  }
  for name, (schema_id, model) in cases.items():
    actual = json.loads((SCHEMA_ROOT / name).read_text(encoding="utf-8"))
    expected = {"$schema": SCHEMA_DRAFT, "$id": schema_id, **model.model_json_schema()}
    assert actual == expected


def test_all_public_operator_models_have_checked_contracts() -> None:
  from scripts.ei.check_northbound_schemas import cases

  discovered = cases()
  assert len(discovered) >= 50
  for name, (schema_id, model) in discovered.items():
    assert json.loads((SCHEMA_ROOT / name).read_text()) == {
      "$schema": SCHEMA_DRAFT,
      "$id": schema_id,
      **model.model_json_schema(),
    }
