"""Shared settings contracts for EI model adapters."""

from __future__ import annotations

import ipaddress
from typing import TYPE_CHECKING, Literal

from pydantic import Field, field_validator, model_validator

from ei.lib.http import DEFAULT_HTTP_LIMITS, HttpLimits
from ei.lib.node import PrivateSettings
from ei.node.cognition.model.model import (
  MAX_REQUEST_BYTES,
  MAX_RESULT_BYTES,
  StrictValue,
)


class InferenceExecutionSettings(PrivateSettings, StrictValue):
  model: str | None = Field(
    default=None, min_length=1, json_schema_extra={"private": True}
  )
  timeout_seconds: float = Field(default=0.0, ge=0)
  max_tokens: int = Field(default=0, ge=0)
  stop_timeout_seconds: float = Field(default=3.0, ge=0.1, le=30)
  retained_results: int = Field(default=16, ge=1, le=256)

  def http_limits(self) -> HttpLimits:
    return HttpLimits(
      timeout_seconds=self.timeout_seconds or None,
      connect_timeout_seconds=None,
      max_request_bytes=None,
      max_response_bytes=DEFAULT_HTTP_LIMITS.max_response_bytes,
      max_line_bytes=None,
    )

  def media_limits(self) -> dict[str, int | None]:
    return {"max_request_bytes": None, "max_image_bytes": None}

  def result_limit(self) -> int:
    return MAX_RESULT_BYTES

  def token_budget(self) -> tuple[int, int] | None:
    return None

  def text_limit(self) -> int | None:
    return None

  def submission_limit(self) -> int:
    return 0

  @field_validator("model")
  @classmethod
  def validate_model(cls, value: str | None) -> str | None:
    if value is None:
      return None
    if not value.strip() or any(ord(char) < 32 for char in value):
      raise ValueError("model must be a nonempty printable alias")
    return value


class InferenceSettings(InferenceExecutionSettings):
  address: str = Field(default="127.0.0.1", json_schema_extra={"private": True})
  port: int = Field(default=8080, ge=1, le=65535, json_schema_extra={"private": True})
  model: str | None = Field(
    default=None, min_length=1, max_length=128, json_schema_extra={"private": True}
  )
  timeout_seconds: float = Field(default=60.0, ge=0.1, le=300)
  max_tokens: int = Field(default=1024, ge=1, le=8192)
  temperature: float = Field(default=0.3, ge=0, le=2)
  enable_thinking: bool = False
  connect_timeout_seconds: float = Field(default=2.0, ge=0.1, le=30)
  max_request_bytes: int = Field(
    default=MAX_REQUEST_BYTES, ge=1024, le=MAX_REQUEST_BYTES
  )
  max_image_bytes: int = Field(default=256 * 1024, ge=1, le=256 * 1024)
  max_response_bytes: int = Field(default=1024 * 1024, ge=1024, le=8 * 1024 * 1024)
  max_result_bytes: int = Field(default=MAX_RESULT_BYTES, ge=1024, le=MAX_RESULT_BYTES)

  def http_limits(self) -> HttpLimits:
    return HttpLimits(
      self.timeout_seconds,
      self.connect_timeout_seconds,
      self.max_request_bytes,
      self.max_response_bytes,
    )

  def media_limits(self) -> dict[str, int | None]:
    return {
      "max_request_bytes": self.max_request_bytes,
      "max_image_bytes": self.max_image_bytes,
    }

  def result_limit(self) -> int:
    return self.max_result_bytes

  @field_validator("address")
  @classmethod
  def validate_address(cls, value: str) -> str:
    # Resolve localhost without DNS; arbitrary resolver work has no Stop bound.
    if value != "localhost":
      ipaddress.ip_address(value)
    return value


class DirectMediaSettings(InferenceSettings):
  """Private direct-call media budget; the model_request@v0.2 graph wire is unchanged."""

  max_request_bytes: int = Field(default=4 * 1024 * 1024, ge=1024, le=8 * 1024 * 1024)
  max_image_bytes: int = Field(default=2 * 1024 * 1024, ge=1, le=4 * 1024 * 1024)


class GraphExecutionSettings(InferenceExecutionSettings):
  """Graph providers declare their validated polling interval in their own schema."""

  if TYPE_CHECKING:
    poll_interval_seconds: float


class GraphInferenceSettings(DirectMediaSettings, GraphExecutionSettings):
  input_protocol: Literal["model_input/1"] = "model_input/1"
  enable_thinking: bool = False
  max_text_bytes: int | None = Field(default=None, ge=1)
  poll_interval_seconds: float = Field(default=0.05, ge=0.01, le=1)
  context_window_tokens: int = Field(default=131072, ge=2, le=131072)
  image_token_reserve: int = Field(default=8192, ge=1, le=262144)

  def token_budget(self) -> tuple[int, int]:
    return self.context_window_tokens, self.image_token_reserve

  def text_limit(self) -> int | None:
    return self.max_text_bytes

  @model_validator(mode="after")
  def validate_context_window(self) -> GraphInferenceSettings:
    if self.max_tokens >= self.context_window_tokens:
      raise ValueError(
        "context window must leave space for input after output reservation"
      )
    return self
