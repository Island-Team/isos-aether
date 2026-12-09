"""OpenAI-compatible chat completions as an EI graph node."""

from __future__ import annotations

import ipaddress
import os
from typing import Literal

from pydantic import Field, model_validator

from ei.lib.node import node
from ei.node.cognition.model.infer_client import OpenAIClient
from ei.node.cognition.model.llama import GraphInference, GraphInferenceSettings


class OpenAISettings(GraphInferenceSettings):
  input_protocol: Literal["legacy", "model_input/1"] = "model_input/1"
  scheme: Literal["http", "https"] = "http"
  api_key_env: str | None = Field(
    default=None, pattern=r"^[A-Za-z_][A-Za-z0-9_]{0,127}$"
  )
  modalities: Literal["text", "text_image"] = "text_image"

  @model_validator(mode="after")
  def validate_provider(self) -> OpenAISettings:
    if self.input_protocol != "model_input/1":
      raise ValueError("OpenAI-compatible inference requires model_input/1")
    if self.enable_thinking:
      raise ValueError(
        "OpenAI-compatible inference does not send llama thinking options"
      )
    if (
      self.api_key_env
      and self.scheme == "http"
      and self.address != "localhost"
      and not ipaddress.ip_address(self.address).is_loopback
    ):
      raise ValueError("authenticated HTTP model services must use loopback or HTTPS")
    return self


@node(
  "ei.cognition.model.openai@v0.2",
  settings=OpenAISettings,
  documentation="ei/cognition/model.md",
  stop_timeout="stop_timeout_seconds",
)
class OpenAIInference(GraphInference[OpenAISettings]):
  def _provider(self) -> OpenAIClient:
    address = (
      "127.0.0.1" if self.settings.address == "localhost" else self.settings.address
    )
    host = f"[{address}]" if ":" in address else address
    secret = (
      os.environ.get(self.settings.api_key_env, "") if self.settings.api_key_env else ""
    )
    if self.settings.api_key_env and (
      not secret or any(not 33 <= ord(char) <= 126 for char in secret)
    ):
      raise ValueError("configured model credential is missing or invalid")
    return OpenAIClient(
      f"{self.settings.scheme}://{host}:{self.settings.port}",
      self.settings.model,
      self.settings.max_tokens,
      self.settings.temperature,
      api_key=secret,
    )

  def _supports_image(self) -> bool:
    return self.settings.modalities == "text_image"
