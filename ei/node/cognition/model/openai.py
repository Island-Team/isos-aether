"""OpenAI-compatible chat completions as an EI graph node."""

from __future__ import annotations

import ipaddress
import unicodedata
from typing import Any, Literal
from urllib.parse import urlsplit

from pydantic import ConfigDict, Field, SecretStr, field_validator, model_validator

from ei.lib.contracts import descriptor
from ei.lib.node import ExecutionSettings, node
from ei.node.cognition.model.graph import GraphInference
from ei.node.cognition.model.infer.client import OpenAICompatibleClient
from ei.node.cognition.model.legacy_connection import LegacyModelConnectionSettings
from ei.node.cognition.model.settings import GraphExecutionSettings

IMAGE_QUEUE_BYTES: int = descriptor("image_frame@v0.2")["max_payload_bytes"]


class OpenAISettings(GraphExecutionSettings, LegacyModelConnectionSettings):
  model_config = ConfigDict(hide_input_in_errors=True)

  base_url: str = Field(
    default="http://127.0.0.1:8080/v1",
    description="Chat Completions API base URL, including its version or gateway prefix.",
    json_schema_extra={"private": True},
  )
  api_key: SecretStr | None = Field(
    default=None,
    description="API key supplied through the private settings profile.",
    json_schema_extra={"private": True, "secret": True},
  )
  reasoning_options: list[str] = Field(
    default_factory=lambda: [
      "none",
      "minimal",
      "low",
      "medium",
      "high",
      "xhigh",
      "max",
    ],
    description="Reasoning effort values supported by the selected provider and model.",
  )
  reasoning_effort: str | None = None
  temperature: float | None = Field(default=1.0, ge=0, le=2)
  stream: bool = False
  request_limit: int = Field(
    default=0, ge=0, description="Accepted requests per Run. 0 is unlimited."
  )
  input_protocol: Literal["model_input/1"] = "model_input/1"
  modalities: Literal["text", "text_image"] = "text_image"
  poll_interval_seconds: float = Field(default=0.05, ge=0.01)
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
    if self.private_profile and (
      len((self.model or "").encode("utf-8")) > 1024
      or len(self.base_url.encode("utf-8")) > 4096
      or any(
        unicodedata.category(char) == "Cc"
        for char in (self.model or "") + self.base_url
      )
    ):
      raise ValueError("profile requires a bounded model and base URL")
    if any(
      not option.strip() or not option.isprintable()
      for option in self.reasoning_options
    ):
      raise ValueError("reasoning options must be nonempty printable values")
    if len(self.reasoning_options) != len(set(self.reasoning_options)):
      raise ValueError("reasoning options must be unique")
    if (
      self.reasoning_effort is not None
      and self.reasoning_effort not in self.reasoning_options
    ):
      raise ValueError("selected reasoning effort is not in reasoning_options")
    key = self.api_key.get_secret_value() if self.api_key is not None else ""
    if key and any(not 33 <= ord(char) <= 126 for char in key):
      raise ValueError("configured model credential is missing or invalid")
    if (self.legacy_requires_secure_transport() or key) and endpoint.scheme == "http":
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
  documentation="ei/cognition/model.mdx",
  stop_timeout="stop_timeout_seconds",
)
class OpenAIInference(GraphInference[OpenAISettings]):
  """Send text and optional images to an OpenAI-compatible model and publish its response."""

  def _provider(self) -> OpenAICompatibleClient:
    return OpenAICompatibleClient(
      self.settings.base_url,
      self.settings.model,
      self.settings.max_tokens,
      self.settings.temperature,
      api_key=self.settings.api_key.get_secret_value() if self.settings.api_key else "",
      reasoning_effort=self.settings.reasoning_effort,
      stream=self.settings.stream,
    )

  def _supports_image(self) -> bool:
    return self.settings.modalities == "text_image"
