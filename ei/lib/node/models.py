"""Typed JSON values and setup-lifetime compiled validators."""

from __future__ import annotations

import copy
import json
import re
from dataclasses import dataclass
from functools import cache
from typing import Any

from jsonschema import Draft202012Validator, FormatChecker
from jsonschema.validators import validator_for
from pydantic import BaseModel, ConfigDict, Field, TypeAdapter

from ei.lib.node.datatype import validate_descriptor


class Payload(BaseModel):
  model_config = ConfigDict(
    extra="forbid", strict=True, allow_inf_nan=False, validate_default=True
  )


class InputExecutionSettings(BaseModel):
  """Per-input graph queue overrides; limits apply across all producers."""

  model_config = ConfigDict(extra="forbid", strict=True, allow_inf_nan=False)
  capacity: int | None = Field(default=None, ge=1, le=4096)
  max_bytes: int | None = Field(default=None, ge=1, le=1073741824)


class ExecutionSettings(BaseModel):
  """Instance-configured publication deadline and bounded graph input queues."""

  model_config = ConfigDict(extra="forbid", strict=True, allow_inf_nan=False)
  queue_capacity: int = Field(default=64, ge=1, le=4096)
  queue_bytes: int = Field(default=4194304, ge=1, le=1073741824)
  publish_timeout_s: float = Field(default=5.0, gt=0, le=60)
  task_limit: int | None = Field(default=None, ge=1, le=64)
  stop_timeout_s: float | None = Field(default=None, gt=0, le=60)
  inputs: dict[str, InputExecutionSettings] = Field(default_factory=dict)


class Settings(BaseModel):
  model_config = ConfigDict(
    extra="forbid", strict=True, allow_inf_nan=False, validate_default=True
  )

  execution: ExecutionSettings = Field(default_factory=ExecutionSettings)


def payload(identifier: str, *, max_bytes: int = 65536):
  """Assign an explicit reusable identity to a locally authored payload model."""
  if not re.fullmatch(r"[a-zA-Z0-9_.-]+@v[0-9]+\.[0-9]+", identifier):
    raise ValueError("invalid SDK payload identity")
  if type(max_bytes) is not int or not 1 <= max_bytes <= 1048576:
    raise ValueError("payload byte budget outside 1..1048576")

  def decorate(model: type[Payload]) -> type[Payload]:
    if not isinstance(model, type) or not issubclass(model, Payload):
      raise TypeError("payload decorator requires a Payload model")
    model.__ei_payload__ = (identifier, max_bytes)  # type: ignore[attr-defined]
    return model

  return decorate


def json_bytes(value: Any) -> bytes:
  if isinstance(value, BaseModel):
    value = value.model_dump(mode="json")
  return json.dumps(
    value, ensure_ascii=False, allow_nan=False, separators=(",", ":")
  ).encode("utf-8")


class Codec:
  """Own one schema/validator; never rebuild the catalog on message dispatch."""

  def __init__(
    self,
    descriptor: dict[str, Any],
    model: type[BaseModel] | None = None,
    *,
    canonical: bool = False,
  ) -> None:
    self._descriptor = validate_descriptor(descriptor, canonical=canonical)
    if self._descriptor["codec"] != "json_v1":
      raise ValueError("SDK runtime requires a JSON payload codec")
    self.model, self.canonical = model, canonical
    self._adapter = TypeAdapter(model) if model is not None else None
    schema = self._descriptor["schema"]
    self._validator = validator_for(schema, default=Draft202012Validator)(
      schema, format_checker=FormatChecker()
    )

  @property
  def descriptor(self) -> dict[str, Any]:
    return copy.deepcopy(self._descriptor)

  def validate(self, value: Any) -> Any:
    raw = json_bytes(value)
    if len(raw) > self._descriptor["max_payload_bytes"]:
      raise ValueError("SDK payload exceeds encoded byte budget")
    decoded = json.loads(raw)
    scalar = self.canonical and self._descriptor["schema"].get("type") == "string"
    if not scalar and not isinstance(decoded, dict):
      raise TypeError("SDK owner payload must be a JSON object")
    error = next(self._validator.iter_errors(decoded), None)
    if error is not None:
      raise ValueError(f"invalid SDK payload: {error.message}")
    if self._adapter is not None:
      typed = self._adapter.validate_json(raw, strict=True)
      normalized = json_bytes(typed)
      if len(normalized) > self._descriptor["max_payload_bytes"]:
        raise ValueError("SDK normalized payload exceeds encoded byte budget")
      normalized_value = json.loads(normalized)
      if not isinstance(normalized_value, dict):
        raise TypeError("SDK owner payload must serialize to a JSON object")
      normalized_error = next(self._validator.iter_errors(normalized_value), None)
      if normalized_error is not None:
        raise ValueError("SDK normalized payload violates schema")
      return typed
    return decoded

  def encode(self, value: Any) -> dict[str, Any] | str:
    return json.loads(json_bytes(self.validate(value)))


@dataclass(frozen=True)
class LocalInput:
  """A typed owner-only argument whose model stays inside the EI process."""

  model: type[BaseModel]

  def validate(self, value: Any) -> BaseModel:
    return self.model.model_validate(value, strict=True)


@cache
def shared_payload(identifier: str) -> Codec:
  """Reuse the exact pinned canonical descriptor without writing contracts."""
  from ei.lib.contracts import descriptor

  return Codec(descriptor(identifier), canonical=True)


@cache
def model_codec(model: type[BaseModel]) -> Codec:
  if not isinstance(model, type) or not issubclass(model, Payload):
    raise TypeError("SDK port requires a Payload model or shared_payload reference")
  assigned = getattr(model, "__ei_payload__", None)
  if assigned is None:
    name = re.sub(
      r"[^a-z0-9_.]", "_", f"{model.__module__}.{model.__qualname__}".lower()
    )
    identifier, max_bytes = f"sdk.{name}@v0.1", 65536
  else:
    identifier, max_bytes = assigned
  # Existing identities can only be reused through shared_payload, never replaced.
  from ei.lib.contracts import descriptor

  try:
    descriptor(identifier)
  except ValueError as error:
    if "unknown canonical payload identity" not in str(error):
      raise
  else:
    raise ValueError("canonical payload identity requires shared_payload()")
  return Codec(
    {
      "id": identifier,
      "version": identifier.rsplit("@v", 1)[1],
      "codec": "json_v1",
      "media_type": "application/json",
      "max_payload_bytes": max_bytes,
      "purpose": model.__doc__ or model.__name__,
      "schema": model.model_json_schema(),
    },
    model,
  )


__all__ = [
  "Codec",
  "ExecutionSettings",
  "Field",
  "InputExecutionSettings",
  "Payload",
  "Settings",
  "payload",
  "shared_payload",
]
