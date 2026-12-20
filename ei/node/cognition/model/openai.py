"""OpenAI-compatible chat completions as an EI graph node."""

from __future__ import annotations

import ipaddress
import json
import os
import stat
import unicodedata
from pathlib import Path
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
  api_key_ref: str | None = Field(default=None, pattern=r"^[0-9a-f]{32}$")
  connection_profile: str | None = Field(
    default=None,
    pattern=r"^[a-z][a-z0-9_-]{0,47}$",
    description="Local private connection profile supplying the API base URL, model and key.",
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
    if self.api_key_env and self.api_key_ref:
      raise ValueError("select one API key source")
    if self.connection_profile and (
      self.api_key_env
      or self.api_key_ref
      or self.model is not None
      or self.base_url != type(self).model_fields["base_url"].default
    ):
      raise ValueError("connection_profile supplies the model, base URL and API key")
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
    if (self.api_key_env or self.api_key_ref) and endpoint.scheme == "http":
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
  def _connection(self) -> tuple[str, str]:
    base_url, api_key, _ = self._run_connection
    return base_url, api_key

  def _resolve_connection(self) -> tuple[str, str, str | None]:
    settings = self.settings
    base_url = settings.base_url
    model = settings.model
    private_env = False
    if settings.connection_profile or settings.api_key_ref:
      try:
        root = Path(os.environ["ISOS_EI_MODEL_CREDENTIAL_DIR"])
        directory = os.open(root, os.O_DIRECTORY | os.O_NOFOLLOW)
        try:
          metadata = os.fstat(directory)
          if stat.S_IMODE(metadata.st_mode) != 0o700 or metadata.st_uid != os.geteuid():
            raise ValueError
          flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
          if settings.connection_profile:
            descriptor = os.open(
              f".env.profile.{settings.connection_profile}", flags, dir_fd=directory
            )
            private_env = True
          else:
            assert settings.api_key_ref is not None
            try:
              descriptor = os.open(
                f".env.{settings.api_key_ref}", flags, dir_fd=directory
              )
              private_env = True
            except FileNotFoundError:
              descriptor = os.open(settings.api_key_ref, flags, dir_fd=directory)
          with os.fdopen(descriptor, "rb") as source:
            metadata = os.fstat(source.fileno())
            if (
              not stat.S_ISREG(metadata.st_mode)
              or metadata.st_nlink != 1
              or stat.S_IMODE(metadata.st_mode) != 0o600
              or metadata.st_uid != os.geteuid()
            ):
              raise ValueError
            raw = source.read(32769)
            if len(raw) > 32768:
              raise ValueError
          if private_env:
            values = {}
            names = {"OPENAI_BASE_URL", "OPENAI_API_KEY"}
            if settings.connection_profile:
              names.add("OPENAI_MODEL")
            for line in raw.decode("utf-8").removesuffix("\n").split("\n"):
              name, delimiter, value = line.partition("=")
              if not delimiter or name not in names or name in values:
                raise ValueError
              values[name] = json.loads(value)
            if set(values) != names or not all(
              isinstance(v, str) for v in values.values()
            ):
              raise ValueError
            base_url = values["OPENAI_BASE_URL"]
            secret = values["OPENAI_API_KEY"]
            if settings.connection_profile:
              model = values["OPENAI_MODEL"]
              if (
                len(model.encode("utf-8")) > 1024
                or len(base_url.encode("utf-8")) > 4096
                or len(secret.encode("utf-8")) > 8192
                or any(unicodedata.category(char) == "Cc" for char in model + base_url)
              ):
                raise ValueError
            OpenAISettings(
              base_url=base_url,
              model=model,
              api_key_env="OPENAI_API_KEY" if secret else None,
            )
          else:
            record = json.loads(raw)
            if record["base_url"] != base_url.rstrip("/"):
              raise ValueError
            secret = record["api_key"]
        finally:
          os.close(directory)
      except (OSError, ValueError, TypeError, KeyError):
        raise ValueError(
          "local model connection profile is missing or invalid"
          if settings.connection_profile
          else "saved model credential is unavailable for this base URL"
        ) from None
    elif settings.api_key_env:
      secret = os.environ.get(settings.api_key_env, "")
    else:
      return base_url, "", model
    if private_env and secret == "":
      return base_url, "", model
    if (
      not isinstance(secret, str)
      or not secret
      or any(not 33 <= ord(char) <= 126 for char in secret)
    ):
      raise ValueError("configured model credential is missing or invalid")
    return base_url, secret, model

  def _inference_settings(self) -> OpenAISettings:
    self._run_connection = self._resolve_connection()
    _, _, model = self._run_connection
    return self.settings.model_copy(update={"model": model})

  def _api_key(self) -> str:
    return self._connection()[1]

  def _provider(self) -> OpenAICompatibleClient:
    base_url, api_key, model = self._run_connection
    return OpenAICompatibleClient(
      base_url,
      model,
      self.settings.max_tokens,
      self.settings.temperature,
      api_key=api_key,
      reasoning_effort=self.settings.reasoning_effort,
      stream=self.settings.stream,
    )

  def _supports_image(self) -> bool:
    return self.settings.modalities == "text_image"
