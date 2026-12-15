"""Reusable bounded inference request, control and result values."""

from __future__ import annotations

import base64
import json
from typing import Annotated, Literal

from pydantic import (
  BaseModel,
  ConfigDict,
  Field,
  ValidationInfo,
  field_validator,
  model_validator,
)

from ei.lib.contracts import descriptor

MAX_REQUEST_BYTES: int = descriptor("model_request@v0.2")["max_payload_bytes"]
MAX_RESULT_BYTES: int = descriptor("model_result@v0.2")["max_payload_bytes"]


class StrictValue(BaseModel):
  model_config = ConfigDict(extra="forbid", strict=True, allow_inf_nan=False)


class TextPart(StrictValue):
  type: Literal["text"]
  text: str = Field(min_length=1, max_length=65536)


class ImageURL(StrictValue):
  url: str

  @field_validator("url")
  @classmethod
  def validate_image(cls, value: str, info: ValidationInfo) -> str:
    prefix, separator, encoded = value.partition(",")
    if not separator or prefix not in {
      "data:image/png;base64",
      "data:image/jpeg;base64",
    }:
      raise ValueError("image must be an inline PNG or JPEG data URL")
    try:
      raw = base64.b64decode(encoded, validate=True)
    except ValueError as exc:
      raise ValueError("invalid image base64") from exc
    if not 1 <= len(raw) <= (info.context or {}).get("max_image_bytes", 256 * 1024):
      raise ValueError("image exceeds admitted bound")
    if (
      prefix == "data:image/png;base64" and not raw.startswith(b"\x89PNG\r\n\x1a\n")
    ) or (
      prefix == "data:image/jpeg;base64"
      and not (raw.startswith(b"\xff\xd8") and raw.endswith(b"\xff\xd9"))
    ):
      raise ValueError("image signature does not match media type")
    return value


class ImagePart(StrictValue):
  type: Literal["image_url"]
  image_url: ImageURL


Part = Annotated[TextPart | ImagePart, Field(discriminator="type")]


class InferenceMessage(StrictValue):
  role: Literal["system", "user", "assistant"]
  content: str | list[Part]

  @field_validator("content")
  @classmethod
  def validate_content(cls, value: str | list[Part]) -> str | list[Part]:
    if not 1 <= len(value) <= (65536 if isinstance(value, str) else 8):
      raise ValueError("message content is empty or exceeds its bound")
    return value


class LargeTextPart(TextPart):
  text: str = Field(min_length=1, max_length=1048576)


LargePart = Annotated[LargeTextPart | ImagePart, Field(discriminator="type")]


class LargeInferenceMessage(StrictValue):
  role: Literal["system", "user", "assistant"]
  content: str | list[LargePart]

  @field_validator("content")
  @classmethod
  def validate_content(cls, value: str | list[LargePart]) -> str | list[LargePart]:
    if not 1 <= len(value) <= (1048576 if isinstance(value, str) else 8):
      raise ValueError("message content is empty or exceeds its bound")
    return value


class InferenceControl(StrictValue):
  request_id: str = Field(pattern=r"^[A-Za-z0-9][A-Za-z0-9._-]{0,127}$")


class InferenceRequest(InferenceControl):
  messages: list[InferenceMessage] = Field(min_length=1, max_length=32)

  @model_validator(mode="after")
  def validate_bound(self, info: ValidationInfo) -> InferenceRequest:
    if len(compact_json(self.model_dump())) > (info.context or {}).get(
      "max_request_bytes", MAX_REQUEST_BYTES
    ):
      raise ValueError("inference request exceeds admitted bound")
    return self


class LargeInferenceRequest(InferenceControl):
  """Private large/direct admission; does not change model_request@v0.2."""

  messages: list[LargeInferenceMessage] = Field(min_length=1, max_length=32)

  @model_validator(mode="after")
  def validate_bound(self, info: ValidationInfo) -> LargeInferenceRequest:
    if len(compact_json(self.model_dump())) > (info.context or {}).get(
      "max_request_bytes", MAX_REQUEST_BYTES
    ):
      raise ValueError("inference request exceeds admitted bound")
    return self


def compact_json(value: object) -> bytes:
  return json.dumps(
    value, ensure_ascii=False, allow_nan=False, separators=(",", ":")
  ).encode()


class InferenceUsage(StrictValue):
  prompt_tokens: int = Field(ge=0)
  completion_tokens: int = Field(ge=0)
  total_tokens: int = Field(ge=0)


class InferenceResult(StrictValue):
  request_id: str
  run_id: str
  revision: str
  status: Literal[
    "running", "completed", "incomplete", "failed", "cancelled", "timeout"
  ]
  model: str | None
  text: str | None = None
  finish_reason: Literal["stop", "length"] | None = None
  usage: InferenceUsage | None = None
  elapsed_ms: float | None = None
  error_code: (
    Literal[
      "backend_unavailable",
      "backend_http_error",
      "invalid_response",
      "response_too_large",
      "request_too_large",
      "model_unavailable",
      "model_ambiguous",
    ]
    | None
  ) = None
  http_status: int | None = None


def completed_reply(
  value: dict, run_id: str, revision: str
) -> tuple[str, list[dict]] | None:
  """Project a finished chat result for display and memory, never for dispatch."""
  if (
    value["run_id"] != run_id
    or value["revision"] != revision
    or value["status"] != "completed"
    or value.get("finish_reason") != "stop"
    or value["request_id"].startswith("observe-")
  ):
    return None
  text = value.get("text") or ""
  if not text.strip():
    return None
  if (
    not text.lstrip().startswith(("{", "protocol=", "request_id="))
    and "\nprotocol=" not in text
  ):
    return text, []
  from ei.node.cognition.model.compact import parse
  from ei.node.cognition.model.decision import parse_decision

  try:
    parsed = parse(text)
    decision = parse_decision(text, value["request_id"], parsed["snapshot_id"])
  except (ValueError, KeyError, TypeError):
    return None
  return decision.message, [
    a.model_dump() for step in decision.steps for a in step.actions
  ]
