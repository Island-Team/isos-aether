"""Deterministic semantic-action translation; proposals never grant movement authority."""

from __future__ import annotations

import hashlib
import json
import threading
from datetime import timedelta
from typing import Any

from jsonschema import Draft202012Validator
from jsonschema.exceptions import SchemaError
from jsonschema.exceptions import ValidationError as SchemaValidationError

from ei.lib.clock import SYSTEM_CLOCK, Clock
from ei.lib.contracts import descriptor
from ei.lib.node import Emit, NodeContext
from ei.node.cognition.model.model import (
  InferenceRequest,
  InferenceResult,
  compact_json,
)


def validate_argument_schema(value: dict[str, Any]) -> dict[str, Any]:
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
      schema.get("type") == "object" and schema.get("additionalProperties") is not False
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


class ActionAdmissionError(ValueError):
  """Recoverable validation or admission failure at the explicit input boundary."""


def _object(pairs: list[tuple[str, Any]]) -> dict[str, Any]:
  value: dict[str, Any] = {}
  for key, item in pairs:
    if key in value:
      raise ActionAdmissionError("duplicate action JSON key")
    value[key] = item
  return value


class ActionNode:
  """One exact configured primitive binding, armed by an explicit model request."""

  def __init__(
    self, context: NodeContext, emit: Emit, clock: Clock = SYSTEM_CLOCK
  ) -> None:
    from ei.node.cognition.output.translator import ActionSettings

    self.settings = ActionSettings.model_validate(context.instance.get("settings", {}))
    self._context, self._emit, self._clock = context, emit, clock
    self._lock = threading.RLock()
    self._stopped = False
    self._requests: dict[str, str] = {}
    self._accepted: dict[str, str] = {}
    self._active: tuple[str, float] | None = None
    action = descriptor("semantic_action@v0.1")
    self._max_action_bytes = action["max_payload_bytes"]
    self._action = Draft202012Validator(action["schema"])
    self._arguments = Draft202012Validator(self.settings.argument_schema)

  def ready(self) -> bool:
    return not self._stopped

  def input(self, value: dict[str, Any]) -> None:
    with self._lock:
      if self._stopped:
        raise ActionAdmissionError("action translator stopped")
      if set(value) != {"port", "payload"}:
        raise ActionAdmissionError("invalid action translator input")
      if value["port"] == "request":
        request = InferenceRequest.model_validate(value["payload"])
        signature = hashlib.sha256(compact_json(request.model_dump())).hexdigest()
        if request.request_id in self._requests:
          if self._requests[request.request_id] != signature:
            raise ActionAdmissionError("action request ID conflict")
          # Identical fanout replay never refreshes the deadline or rearms it.
          return
        if len(self._requests) >= self.settings.max_requests:
          raise ActionAdmissionError(
            "action request capacity exhausted; restart required"
          )
        self._requests[request.request_id] = signature
        self._active = request.request_id, self._clock.monotonic()
        return
      if value["port"] != "result":
        raise ActionAdmissionError("unsupported action translator port")
      result = InferenceResult.model_validate(value["payload"])
      # Inference emits a running snapshot while the compiler fanout is still
      # arming downstream consumers. It carries no executable output.
      if result.status == "running":
        return
      result_signature = hashlib.sha256(compact_json(result.model_dump())).hexdigest()
      if result.request_id in self._accepted:
        if self._accepted[result.request_id] != result_signature:
          raise ActionAdmissionError("action result ID conflict")
        return
      if (
        result.run_id != self._context.run_id
        or result.revision != self._context.revision
        or self._active is None
        or result.request_id != self._active[0]
      ):
        raise ActionAdmissionError(
          "action result does not match active request/run/revision"
        )
      if (
        self._clock.monotonic() - self._active[1]
      ) * 1000 >= self.settings.deadline_ms:
        self._active = None
        raise ActionAdmissionError("action request deadline exceeded")
      if (
        result.status != "completed"
        or result.finish_reason != "stop"
        or result.error_code is not None
      ):
        raise ActionAdmissionError("action requires a complete successful inference")
      if not result.text or len(result.text.encode()) > self._max_action_bytes:
        raise ActionAdmissionError("action text missing or exceeds byte bound")
      try:
        action = json.loads(result.text, object_pairs_hook=_object)
        # JSON rejects non-finite numbers through canonical serialization too.
        compact_json(action)
        self._action.validate(action)
        self._arguments.validate(action["arguments"])
      except (ValueError, RecursionError, SchemaValidationError) as exc:
        raise ActionAdmissionError("invalid semantic action") from exc
      if (
        action["request_id"] != result.request_id
        or action["context_id"] != result.request_id
        or (action["target"], action["primitive"], action["version"])
        != (self.settings.target, self.settings.primitive, self.settings.version)
      ):
        raise ActionAdmissionError(
          "semantic action does not match request or configured binding"
        )
      proposal = {
        "backend": self.settings.backend,
        "device": self.settings.device,
        "primitive": self.settings.primitive,
        "version": self.settings.version,
        "target_id": self.settings.target,
        "arguments": action["arguments"],
        "expires_at": (
          self._clock.utc_now() + timedelta(milliseconds=self.settings.proposal_ttl_ms)
        ).isoformat(),
      }
      self._active = None
      self._accepted[result.request_id] = result_signature
      self._emit({"port": "proposal", "payload": proposal})

  def stop(self) -> None:
    with self._lock:
      self._stopped = True
      self._active = None
