"""Compatibility adapter for saved model connections predating private settings profiles."""

from __future__ import annotations

import json
import os
import unicodedata
from typing import TYPE_CHECKING, Any

from pydantic import Field, model_validator

from ei.lib.node.private_settings import (
  PROFILE_MAX_BYTES,
  PROFILE_PATTERN,
  VALUE_MAX_BYTES,
  PrivateSettings,
  parse_settings_file,
  read_settings_file,
)


class LegacyModelConnectionSettings(PrivateSettings):
  """Read deprecated model credential selectors without changing saved graphs."""

  if TYPE_CHECKING:
    base_url: str
    model: str | None

  api_key_env: str | None = Field(
    default=None,
    pattern=r"^[A-Za-z_][A-Za-z0-9_]{0,127}$",
    description="Legacy name of the EI environment variable containing the API key.",
  )
  api_key_ref: str | None = Field(default=None, pattern=r"^[0-9a-f]{32}$")
  connection_profile: str | None = Field(
    default=None,
    pattern=PROFILE_PATTERN,
    description="Legacy local connection profile.",
  )

  @classmethod
  def legacy_private_selectors(cls) -> tuple[str, ...]:
    return ("connection_profile", "api_key_env", "api_key_ref")

  @model_validator(mode="after")
  def validate_legacy_connection(self) -> LegacyModelConnectionSettings:
    if self.api_key_env and self.api_key_ref:
      raise ValueError("select one API key source")
    if self.connection_profile and (
      self.api_key_env
      or self.api_key_ref
      or getattr(self, "model", None) is not None
      or getattr(self, "base_url", None) != type(self).model_fields["base_url"].default
    ):
      raise ValueError("connection_profile supplies the model, base URL and API key")
    return self

  def legacy_requires_secure_transport(self) -> bool:
    return bool(self.api_key_env or self.api_key_ref)

  def resolve_legacy_private_settings(self) -> dict[str, Any] | None:
    profile, reference, environment = (
      self.connection_profile,
      self.api_key_ref,
      self.api_key_env,
    )
    if not (profile or reference or environment):
      return None
    base_url, model = self.base_url, self.model
    if profile or reference:
      try:
        raw, legacy_json = read_settings_file(
          "ISOS_EI_MODEL_CREDENTIAL_DIR",
          f".env.profile.{profile}" if profile else f".env.{reference}",
          None if profile else reference,
        )
        if legacy_json:
          record = json.loads(raw)
          if record["base_url"] != base_url.rstrip("/"):
            raise ValueError
          secret = record["api_key"]
        else:
          names = {"OPENAI_BASE_URL", "OPENAI_API_KEY"}
          if profile:
            names.add("OPENAI_MODEL")
          record = parse_settings_file(
            raw,
            names,
            max_string_bytes=VALUE_MAX_BYTES if profile else PROFILE_MAX_BYTES,
          )
          if not all(isinstance(value, str) for value in record.values()):
            raise ValueError
          base_url, secret = record["OPENAI_BASE_URL"], record["OPENAI_API_KEY"]
          if profile:
            model = record["OPENAI_MODEL"]
            if (
              len(model.encode("utf-8")) > 1024
              or len(base_url.encode("utf-8")) > 4096
              or any(unicodedata.category(char) == "Cc" for char in model + base_url)
            ):
              raise ValueError
          if secret == "":
            return {"base_url": base_url, "model": model, "api_key": secret}
      except (OSError, ValueError, TypeError, KeyError, OverflowError, RecursionError):
        raise ValueError(
          "local model connection profile is missing or invalid"
          if profile
          else "saved model credential is unavailable for this base URL"
        ) from None
    else:
      assert environment is not None
      secret = os.environ.get(environment, "")
    if (
      not isinstance(secret, str)
      or not secret
      or any(not 33 <= ord(char) <= 126 for char in secret)
    ):
      raise ValueError("configured model credential is missing or invalid")
    return {"base_url": base_url, "model": model, "api_key": secret}
