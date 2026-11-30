"""Direct, run-owned EI model and memory nodes for the isolated node library.

These nodes have no graph routes. A caller supplies one exact typed value and
receives bounded typed outputs; model providers are explicitly injected only
after their package has been verified by the owner.
"""

from __future__ import annotations

import hashlib
import json
from collections.abc import Callable
from datetime import UTC, datetime, timedelta
from importlib import import_module
from math import isfinite
from pathlib import Path
from typing import Any

from jsonschema import Draft202012Validator
from pydantic import Field

from ei.lib.clock import SYSTEM_CLOCK, Clock
from ei.lib.contracts import descriptors
from ei.lib.node import Node, Reject, Settings, Setup, shared_payload

MAX_BYTES = 65_536
MAX_AGE_MS = 5_000


DATA_TYPES = descriptors("isolated")

BY_ID = {item["id"]: item for item in DATA_TYPES}

PORTS = {
  "ei.cognition.policy.system1_python@v0.2": (
    "policy",
    "input",
    "grounded_goal@v0.2",
    "motion_proposal@v0.2",
  ),
  "ei.cognition.policy.system1_native@v0.2": (
    "policy",
    "input",
    "grounded_goal@v0.2",
    "motion_proposal@v0.2",
  ),
  "ei.cognition.policy.vla@v0.2": (
    "policy",
    "input",
    "vla_input@v0.2",
    "grounded_goal@v0.2",
  ),
  "ei.cognition.world.predictor@v0.2": (
    "world",
    "candidate",
    "motion_proposal@v0.2",
    "prediction@v0.2",
  ),
  "ei.mission.memory.recall@v0.2": (
    "memory",
    "query",
    "memory_reference@v0.2",
    "memory_reference@v0.2",
  ),
  "ei.mission.memory.remember@v0.2": (
    "memory",
    "record",
    "memory_reference@v0.2",
    "memory_reference@v0.2",
  ),
}


def _time(value: str) -> datetime:
  parsed = datetime.fromisoformat(value)
  if parsed.tzinfo is None:
    raise ValueError("source time must include UTC offset")
  return parsed.astimezone(UTC)


def validate_value(
  identifier: str,
  value: Any,
  *,
  now: datetime | None = None,
  max_age_ms: int = MAX_AGE_MS,
) -> dict[str, Any]:
  """Validate exact JSON type, finite numbers, byte bound, frame and age."""
  descriptor = BY_ID.get(identifier)
  if descriptor is None:
    raise ValueError("unknown EI data type")
  if not isinstance(value, dict):
    raise TypeError("EI input must be an object")
  raw = json.dumps(value, allow_nan=False, separators=(",", ":")).encode()
  if len(raw) > descriptor["max_payload_bytes"]:
    raise ValueError("EI input exceeds data type byte bound")
  errors = list(Draft202012Validator(descriptor["schema"]).iter_errors(value))
  if errors:
    raise ValueError(f"invalid {identifier}: {errors[0].message}")
  current = now or SYSTEM_CLOCK.utc_now()
  source_time = _time(value["source_time"])
  age = current - source_time
  if age < timedelta(seconds=-1) or age > timedelta(milliseconds=max_age_ms):
    raise ValueError("EI input source time is stale or in the future")
  for item in value.values():
    if type(item) is float and not isfinite(item):
      raise ValueError("EI input contains a nonfinite number")
  if "expires_at" in value and _time(value["expires_at"]) <= current:
    raise ValueError("EI proposal or goal has expired")
  if identifier == "vla_input@v0.2":
    from ei.node.cognition.policy.policy import validate_vla

    validate_vla(value, current, max_age_ms)
  return value


ModelProvider = Callable[[str, dict[str, Any]], dict[str, Any]]


def _contract(name: str) -> dict[str, str]:
  return {"owner": "ei", "id": name + "-local", "version": "1"}


class DirectSettings(Settings):
  max_input_age_ms: int = Field(
    default=5000, ge=1, le=60000, json_schema_extra={"unit": "ms"}
  )
  frame_id: str | None = Field(default=None, min_length=1, max_length=128)
  deadline_ms: int = Field(
    default=1000, ge=1, le=30000, json_schema_extra={"unit": "ms"}
  )
  max_output_bytes: int = Field(
    default=65536, ge=1, le=65536, json_schema_extra={"unit": "byte"}
  )
  max_rate_hz: float = Field(
    default=20, ge=0.000001, le=100, json_schema_extra={"unit": "Hz"}
  )


class DirectDeclaration(Node[DirectSettings]):
  """Resource-free declarations; execution remains a separate direct API."""

  input_port = "input"
  input_type: str
  output_type: str
  output_data_class = "evidence"

  def setup(self, setup: Setup) -> None:
    setup.input(
      self.input_port,
      shared_payload(self.input_type),
      self.unavailable,
      description="One bounded typed input.",
      data_class="evidence",
      required=False,
      contract=_contract(self.input_port),
    )
    setup.output(
      "output",
      shared_payload(self.output_type),
      description="Bounded typed output.",
      data_class=self.output_data_class,
      contract=_contract("output"),
    )

  def unavailable(self, value: dict[str, Any]) -> None:
    raise Reject("isolated_node_only")


HANDLERS = {
  "ei.cognition.policy.system1_python@v0.2": "ei.node.cognition.policy.policy:PolicyHandler",
  "ei.cognition.policy.system1_native@v0.2": "ei.node.cognition.policy.policy:PolicyHandler",
  "ei.cognition.policy.vla@v0.2": "ei.node.cognition.policy.policy:PolicyHandler",
  "ei.cognition.world.predictor@v0.2": "ei.node.cognition.world.predictor:PredictorHandler",
  "ei.mission.memory.recall@v0.2": "ei.node.mission.memory.recall:RecallHandler",
  "ei.mission.memory.remember@v0.2": "ei.node.mission.memory.remember:RememberHandler",
}


class IsolatedNode:
  """One directly invoked EI node; a missing model is unavailable."""

  MODEL_TYPES = frozenset(
    {
      "ei.cognition.policy.system1_python@v0.2",
      "ei.cognition.policy.system1_native@v0.2",
      "ei.cognition.policy.vla@v0.2",
    }
  )
  TYPES = MODEL_TYPES | {
    "ei.cognition.world.predictor@v0.2",
    "ei.mission.memory.recall@v0.2",
    "ei.mission.memory.remember@v0.2",
  }

  def __init__(
    self,
    node_type: str,
    settings: dict[str, Any],
    run_id: str,
    *,
    provider: ModelProvider | None = None,
    verified_model: tuple[str, str, str] | None = None,
    memory_store: dict[str, dict[str, Any]] | None = None,
    now: Callable[[], datetime] | None = None,
    clock: Clock = SYSTEM_CLOCK,
  ) -> None:
    if node_type not in self.TYPES or not run_id:
      raise ValueError("unknown EI node or missing run identity")
    allowed = {
      "max_input_age_ms",
      "shadow_mode",
      "model_resource_id",
      "max_records",
      "frame_id",
      "deadline_ms",
      "max_output_bytes",
      "max_rate_hz",
    }
    if not isinstance(settings, dict) or set(settings) - allowed:
      raise ValueError("unknown EI node setting")
    module, name = HANDLERS[node_type].split(":")
    self._handler = getattr(import_module(module), name)()
    age = settings.get("max_input_age_ms", MAX_AGE_MS)
    if type(age) is not int or not 1 <= age <= 60_000:
      raise ValueError("invalid max_input_age_ms")
    records = settings.get("max_records", 32)
    if type(records) is not int or not 1 <= records <= 256:
      raise ValueError("invalid max_records")
    shadow = settings.get("shadow_mode", True)
    if type(shadow) is not bool:
      raise ValueError("predictor requires shadow_mode:true")
    self._handler.validate_settings(settings)
    resource = settings.get("model_resource_id")
    frame = settings.get("frame_id")
    if frame is not None and (not isinstance(frame, str) or not 1 <= len(frame) <= 128):
      raise ValueError("invalid frame_id")
    if node_type in self.MODEL_TYPES and (
      not isinstance(resource, str) or not resource or len(resource) > 128
    ):
      raise ValueError("model_resource_id is required")
    if node_type not in self.MODEL_TYPES and resource is not None:
      raise ValueError("model_resource_id is unsupported")
    deadline = settings.get("deadline_ms", 1000)
    output_bytes = settings.get("max_output_bytes", MAX_BYTES)
    rate = settings.get("max_rate_hz", 20)
    if type(deadline) is not int or not 1 <= deadline <= 30_000:
      raise ValueError("invalid deadline_ms")
    if type(output_bytes) is not int or not 1 <= output_bytes <= MAX_BYTES:
      raise ValueError("invalid max_output_bytes")
    if type(rate) not in {int, float} or not isfinite(rate) or not 0 < rate <= 100:
      raise ValueError("invalid max_rate_hz")
    if provider is not None and node_type in self.MODEL_TYPES:
      if verified_model is None or len(verified_model) != 3:
        raise ValueError("model provider requires exact verified resource")
      verified_id, model_path, digest = verified_model
      if verified_id != resource:
        raise ValueError("verified model resource ID mismatch")
      if (
        not isinstance(model_path, str)
        or not isinstance(digest, str)
        or len(digest) != 64
      ):
        raise ValueError("invalid verified model reference")
      path = Path(model_path)
      if not path.is_file() or hashlib.sha256(path.read_bytes()).hexdigest() != digest:
        raise ValueError("verified model bytes changed or missing")
    self.node_type = node_type
    self.settings = settings.copy()
    self.run_id = run_id
    self._provider = provider
    self._verified_model = verified_model
    self._clock = clock
    self._now = now or clock.utc_now
    self._stopped = False
    self._latest: dict[str, Any] | None = None
    self._generation = 0
    self._last_input_at: float | None = None
    self._records: dict[str, dict[str, Any]] = (
      memory_store if memory_store is not None else {}
    )

  def health(self) -> dict[str, Any]:
    state = (
      "stopped"
      if self._stopped
      else (
        "unavailable"
        if self.node_type in self.MODEL_TYPES and self._provider is None
        else "ready"
      )
    )
    return {
      "state": state,
      "reason": "missing_model" if state == "unavailable" else None,
      "run_id": self.run_id,
      "source_time": self._now().isoformat(),
      "generation": self._generation,
    }

  def read(self) -> dict[str, Any] | None:
    return self._latest

  def input(
    self, port: str, data_type: str, value: dict[str, Any]
  ) -> list[dict[str, Any]]:
    if self._stopped:
      raise ValueError("EI node is stopped")
    if self.health()["state"] != "ready":
      raise ValueError("EI model provider is unavailable")
    if self._verified_model is not None:
      path = Path(self._verified_model[1])
      if (
        not path.is_file()
        or hashlib.sha256(path.read_bytes()).hexdigest() != self._verified_model[2]
      ):
        raise ValueError("verified model bytes changed or missing")
    started = self._clock.monotonic()
    now = self._now()
    value = validate_value(
      data_type,
      value,
      now=now,
      max_age_ms=self.settings.get("max_input_age_ms", MAX_AGE_MS),
    )
    if "frame_id" in self.settings and value["frame_id"] != self.settings["frame_id"]:
      raise ValueError("EI input coordinate frame mismatch")
    output_type, output = self._handler.process(
      self, port, data_type, value, started, now
    )
    result = {"port": "output", "data_type": output_type, "payload": output}
    self._latest = result
    self._generation += 1
    self._last_input_at = started
    return [result]

  def stop(self) -> bool:
    self._stopped = True
    return True
