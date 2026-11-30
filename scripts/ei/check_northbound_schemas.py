#!/usr/bin/env python3
"""Check EI wire models against IsOS-owned northbound JSON Schemas.

Root contract snapshots are checked against public models; --write-missing authors new identities only.
"""

from __future__ import annotations

import argparse
import importlib
import json
import sys
from pathlib import Path

from pydantic import BaseModel

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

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

ROOT = Path(__file__).resolve().parents[2]
DRAFT = "https://json-schema.org/draft/2020-12/schema"
CASES = {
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


def cases() -> dict[str, tuple[str, type[BaseModel]]]:
  """Cover every exported operator model, including imported domain projections."""
  result = dict(CASES)
  covered = {model for _, model in result.values()}
  folder = ROOT / "ei/core/bridge/operator/models"
  for path in sorted(folder.glob("*.py")):
    if path.name.startswith("_"):
      continue
    module = importlib.import_module(f"ei.core.bridge.operator.models.{path.stem}")
    for name, model in sorted(vars(module).items()):
      if (
        name.startswith("_")
        or not isinstance(model, type)
        or not issubclass(model, BaseModel)
        or not model.__module__.startswith("ei.")
        or model in covered
      ):
        continue
      result[f"{path.stem}_{name}.v1.json"] = (
        f"ei.contracts.northbound.{path.stem}.{name}.v1", model
      )
      covered.add(model)
  return result


def main() -> None:
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("--write-missing", action="store_true", help="Author missing contracts only; never overwrite an existing identity")
  args = parser.parse_args()
  target = ROOT / "contract/schemas/northbound"
  models = cases()
  for name, (schema_id, model) in models.items():
    expected = {"$schema": DRAFT, "$id": schema_id, **model.model_json_schema()}
    path = target / name
    if not path.exists() and args.write_missing:
      path.write_text(json.dumps(expected, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
    if not path.exists():
      raise SystemExit(f"Missing shared EI operator contract: {path}")
    actual = json.loads(path.read_text(encoding="utf-8"))
    if actual != expected:
      raise SystemExit(f"EI wire model differs from IsOS contract: {path}")
  print(f"Checked {len(models)} EI operator model contracts")


if __name__ == "__main__":
  main()
