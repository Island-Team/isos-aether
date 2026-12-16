"""OpenAI-compatible chat completions as an EI graph node."""

from __future__ import annotations

import ipaddress
import os
from typing import Any, Literal
from urllib.parse import urlsplit

from pydantic import ConfigDict, Field, field_validator, model_validator

from ei.lib.contracts import descriptor
from ei.lib.node import ExecutionSettings, node
from ei.node.cognition.model.infer import InferenceExecutionSettings
from ei.node.cognition.model.infer.client import OpenAICompatibleClient
from ei.node.cognition.model.llama import GraphInference

IMAGE_QUEUE_BYTES: int = descriptor("image_frame@v0.2")["max_payload_bytes"]


class OpenAISettings(InferenceExecutionSettings):
  model_config = ConfigDict(hide_input_in_errors=True)

  base_url: str = Field(
    default="http://127.0.0.1:8080/v1",
    description="Chat Completions API base URL, including its version or gateway prefix.",
  )
  api_key_env: str | None = Field(
    default=None,
    pattern=r"^[A-Za-z_][A-Za-z0-9_]{0,127}$",
    description="Name of the EI environment variable containing the API key.",
  )
  reasoning_effort: (
    Literal["none", "minimal", "low", "medium", "high", "xhigh", "max"] | None
  ) = None
  temperature: float | None = Field(default=None, ge=0, le=2)
  stream: bool = False
  request_limit: int = Field(
    default=0, ge=0, description="Accepted requests per Run. 0 is unlimited."
  )
  input_protocol: Literal["model_input/1"] = "model_input/1"
  modalities: Literal["text", "text_image"] = "text_image"
  poll_interval_seconds: float = Field(default=0.05, ge=0.01, le=1)
  execution: ExecutionSettings = Field(
    default_factory=lambda: ExecutionSettings(queue_bytes=IMAGE_QUEUE_BYTES)
  )

  @field_validator("execution", mode="before")
  @classmethod
  def default_queue_bytes(cls, value: Any) -> Any:
    if isinstance(value, dict):
      return {"queue_bytes": IMAGE_QUEUE_BYTES, **value}
    return value

  @model_validator(mode="after")
  def validate_provider(self) -> OpenAISettings:
    try:
      endpoint = urlsplit(self.base_url)
      host = endpoint.hostname
      if (
        endpoint.scheme not in {"http", "https"}
        or not host
        or endpoint.username is not None
        or endpoint.password is not None
        or "?" in self.base_url
        or "#" in self.base_url
        or any(char.isspace() or ord(char) < 32 for char in self.base_url)
        or endpoint.port == 0
      ):
        raise ValueError
    except ValueError:
      raise ValueError(
        "base_url must be an HTTP(S) API base without credentials, query or fragment"
      ) from None
    if self.api_key_env and endpoint.scheme == "http":
      loopback = host == "localhost"
      if not loopback:
        try:
          loopback = ipaddress.ip_address(host).is_loopback
        except ValueError:
          pass
      if not loopback:
        raise ValueError("authenticated HTTP model services must use loopback or HTTPS")
    return self

  def submission_limit(self) -> int:
    return self.request_limit


@node(
  "ei.cognition.model.openai@v0.2",
  settings=OpenAISettings,
  documentation="ei/cognition/model.md",
  stop_timeout="stop_timeout_seconds",
)
class OpenAIInference(GraphInference[OpenAISettings]):
  def _provider(self) -> OpenAICompatibleClient:
    secret = (
      os.environ.get(self.settings.api_key_env, "") if self.settings.api_key_env else ""
    )
    if self.settings.api_key_env and (
      not secret or any(not 33 <= ord(char) <= 126 for char in secret)
    ):
      raise ValueError("configured model credential is missing or invalid")
    return OpenAICompatibleClient(
      self.settings.base_url,
      self.settings.model,
      self.settings.max_tokens,
      self.settings.temperature,
      api_key=secret,
      reasoning_effort=self.settings.reasoning_effort,
      stream=self.settings.stream,
    )

  def _supports_image(self) -> bool:
    return self.settings.modalities == "text_image"
