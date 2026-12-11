#!/usr/bin/env python3
"""Verify EI operator models against reviewed identities and optionally export schemas."""

from __future__ import annotations

import argparse
import importlib
import json
import sys
from pathlib import Path
from typing import Any

from pydantic import BaseModel

sys.path.insert(0, str(Path(__file__).resolve().parents[2]))

from scripts.shared_contracts import fingerprint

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
LOCK = ROOT / "ei/core/bridge/operator/northbound.lock.json"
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


def schemas() -> dict[str, dict[str, Any]]:
  return {
    name: {"$schema": DRAFT, "$id": identity, **model.model_json_schema()}
    for name, (identity, model) in sorted(cases().items())
  }


def verify(
  documents: dict[str, dict[str, Any]], reviewed: dict[str, Any], *, allow_additions: bool = False
) -> dict[str, Any]:
  current = {
    name: {"id": schema["$id"], "sha256": fingerprint(schema)}
    for name, schema in documents.items()
  }
  identities = {entry["id"] for entry in current.values()}
  if len(identities) != len(current):
    raise ValueError("EI operator schema IDs must be unique")
  names = reviewed.keys() if allow_additions else current.keys() | reviewed.keys()
  for name in sorted(names):
    if current.get(name) != reviewed.get(name):
      raise ValueError(f"EI operator schema differs from the reviewed lock: {name}")
  return current


def main() -> None:
  parser = argparse.ArgumentParser(description=__doc__)
  parser.add_argument("--output", type=Path, help="Write verified JSON Schemas to this directory")
  parser.add_argument(
    "--write-lock", action="store_true", help="Add new schema identities to the reviewed lock"
  )
  args = parser.parse_args()
  documents = schemas()
  try:
    current = verify(
      documents, json.loads(LOCK.read_text(encoding="utf-8")), allow_additions=args.write_lock
    )
  except ValueError as error:
    raise SystemExit(str(error)) from error
  if args.write_lock:
    LOCK.write_text(json.dumps(current, ensure_ascii=False, indent=2) + "\n", encoding="utf-8")
  if args.output is not None:
    args.output.mkdir(parents=True, exist_ok=True)
    for name, schema in documents.items():
      (args.output / name).write_text(
        json.dumps(schema, ensure_ascii=False, indent=2) + "\n", encoding="utf-8"
      )
  print(f"Checked {len(documents)} EI operator model contracts")


if __name__ == "__main__":
  main()
