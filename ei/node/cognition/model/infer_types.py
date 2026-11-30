"""Settings and graph identity for the bounded inference node."""

import ipaddress

from pydantic import Field, field_validator

from ei.node.cognition.model.model import (
  MAX_REQUEST_BYTES,
  MAX_RESULT_BYTES,
  StrictValue,
)

NODE_TYPE = "ei.cognition.model.infer@v0.2"


class InferenceSettings(StrictValue):
  address: str = "127.0.0.1"
  port: int = Field(default=8080, ge=1, le=65535)
  model: str | None = Field(default=None, min_length=1, max_length=128)
  timeout_seconds: float = Field(default=60.0, ge=0.1, le=300)
  max_tokens: int = Field(default=1024, ge=1, le=8192)
  temperature: float = Field(default=0.3, ge=0, le=2)
  enable_thinking: bool = False
  connect_timeout_seconds: float = Field(default=2.0, ge=0.1, le=30)
  stop_timeout_seconds: float = Field(default=3.0, ge=0.1, le=30)
  retained_results: int = Field(default=16, ge=1, le=256)
  max_request_bytes: int = Field(
    default=MAX_REQUEST_BYTES, ge=1024, le=MAX_REQUEST_BYTES
  )
  max_image_bytes: int = Field(default=256 * 1024, ge=1, le=256 * 1024)
  max_response_bytes: int = Field(default=1024 * 1024, ge=1024, le=8 * 1024 * 1024)
  max_result_bytes: int = Field(default=MAX_RESULT_BYTES, ge=1024, le=MAX_RESULT_BYTES)

  @field_validator("address")
  @classmethod
  def validate_address(cls, value: str) -> str:
    # Resolve localhost without DNS; arbitrary resolver work has no Stop bound.
    if value != "localhost":
      ipaddress.ip_address(value)
    return value

  @field_validator("model")
  @classmethod
  def validate_model(cls, value: str | None) -> str | None:
    if value is None:
      return None
    if not value.strip() or any(ord(char) < 32 for char in value):
      raise ValueError("model must be a nonempty printable alias")
    return value


class DirectMediaSettings(InferenceSettings):
  """Private direct-call media budget; the model_request@v0.2 graph wire is unchanged."""

  max_request_bytes: int = Field(default=4 * 1024 * 1024, ge=1024, le=8 * 1024 * 1024)
  max_image_bytes: int = Field(default=2 * 1024 * 1024, ge=1, le=4 * 1024 * 1024)
