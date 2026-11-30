"""Exact deterministic action translator configuration; no runtime construction."""

from __future__ import annotations

from typing import Any

from jsonschema import Draft202012Validator
from jsonschema.exceptions import SchemaError
from pydantic import BaseModel, ConfigDict, Field, field_validator

from ei.node.cognition.model.model import compact_json

NODE_TYPE = "ei.bridge.command.translator@v0.2"


class ActionSettings(BaseModel):
  model_config = ConfigDict(extra="forbid", strict=True, allow_inf_nan=False)

  target: str = Field(pattern=r"^[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}$")
  primitive: str = Field(pattern=r"^[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}$")
  version: str = Field(min_length=1, max_length=32)
  backend: str = Field(pattern=r"^[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}$")
  device: str = Field(pattern=r"^[A-Za-z0-9][A-Za-z0-9._:/-]{0,127}$")
  argument_schema: dict[str, Any]
  deadline_ms: int = Field(default=60000, ge=1, le=300000)
  proposal_ttl_ms: int = Field(default=1000, ge=1, le=30000)
  max_requests: int = Field(default=256, ge=1, le=4096)

  @field_validator("argument_schema")
  @classmethod
  def validate_schema(cls, value: dict[str, Any]) -> dict[str, Any]:
    # A small non-referential subset avoids network resolution and regex work.
    if len(compact_json(value)) > 8192:
      raise ValueError("argument schema exceeds byte bound")
    allowed = {
      "type",
      "properties",
      "items",
      "required",
      "additionalProperties",
      "minimum",
      "maximum",
      "enum",
      "minItems",
      "maxItems",
      "minLength",
      "maxLength",
      "minProperties",
      "maxProperties",
      "description",
      "title",
    }

    def visit(schema: dict[str, Any], depth: int) -> None:
      if depth > 8 or not isinstance(schema, dict) or set(schema) - allowed:
        raise ValueError("argument schema uses unsupported features")
      if (
        schema.get("type") == "object"
        and schema.get("additionalProperties") is not False
      ):
        raise ValueError("argument objects must reject unknown properties")
      for child in schema.get("properties", {}).values():
        visit(child, depth + 1)
      if "items" in schema:
        visit(schema["items"], depth + 1)

    try:
      Draft202012Validator.check_schema(value)
    except SchemaError as exc:
      raise ValueError("invalid argument schema") from exc
    if value.get("type") != "object":
      raise ValueError("arguments must have an object schema")
    visit(value, 0)
    return value
