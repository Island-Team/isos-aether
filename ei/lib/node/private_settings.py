"""Owner-local typed settings profiles and compatibility with saved connection bindings."""

from __future__ import annotations

import json
import math
import os
import re
import stat
from copy import copy
from functools import lru_cache
from pathlib import Path
from typing import Any, TypeVar

from pydantic import BaseModel, ConfigDict, Field, create_model
from pydantic_core import PydanticUndefined

PROFILE_PATTERN = r"^[a-z][a-z0-9_-]{0,47}$"
FIELD_PATTERN = r"^[a-z][a-z0-9_]{0,47}$"
PROFILE_MAX_BYTES = 32768
PROFILE_MAX_FIELDS = 32
VALUE_MAX_BYTES = 8192
PRIVATE_DIRECTORY_ENV = "ISOS_PRIVATE_SETTINGS_DIR"

S = TypeVar("S", bound=BaseModel)


class PrivateSettings(BaseModel):
  """Opt into local profile resolution for explicitly marked settings fields."""

  model_config = ConfigDict(
    extra="forbid", strict=True, allow_inf_nan=False, hide_input_in_errors=True
  )

  private_profile: str | None = Field(
    default=None,
    pattern=PROFILE_PATTERN,
    description="Name of the local private settings profile.",
  )

  @classmethod
  def legacy_private_selectors(cls) -> tuple[str, ...]:
    """Optional compatibility selectors superseded by the generic profile setting."""
    return ()

  def resolve_legacy_private_settings(self) -> dict[str, Any] | None:
    """Resolve an older declared local binding before full runtime validation."""
    return None


@lru_cache(maxsize=128)
def private_fields(model: type[BaseModel]) -> dict[str, bool]:
  """Return declared private field names mapped to their secret flag."""
  result: dict[str, bool] = {}
  for name, field in model.model_fields.items():
    metadata = field.json_schema_extra
    if not isinstance(metadata, dict):
      continue
    private, secret = metadata.get("private", False), metadata.get("secret", False)
    if (
      type(private) is not bool or type(secret) is not bool or (secret and not private)
    ):
      raise ValueError("invalid SDK private setting declaration")
    if not private:
      continue
    if (
      not issubclass(model, PrivateSettings)
      or name in {"private_profile", "execution"}
      or not re.fullmatch(FIELD_PATTERN, name)
    ):
      raise ValueError("invalid SDK private setting declaration")
    if secret and (
      field.default not in (None, PydanticUndefined)
      or field.default_factory is not None
    ):
      raise ValueError("SDK secret settings cannot declare a default value")
    result[name] = secret
  if issubclass(model, PrivateSettings) and not result:
    raise ValueError("SDK private settings require declared profile fields")
  if len(result) > PROFILE_MAX_FIELDS:
    raise ValueError("too many SDK private settings")
  if result:
    properties = model.model_json_schema()["properties"]
    selector = model.model_fields["private_profile"]
    declared = properties["private_profile"]
    alternatives = declared.get("anyOf", [])
    if (
      selector.default is not None
      or selector.default_factory is not None
      or selector.alias is not None
      or not any(
        field.get("type") == "string" and field.get("pattern") == PROFILE_PATTERN
        for field in alternatives
      )
      or not any(field.get("type") == "null" for field in alternatives)
    ):
      raise ValueError("invalid SDK private_profile declaration")
    for name in result:
      field = properties[name]
      alternatives = [v for v in field.get("anyOf", []) if v.get("type") != "null"]
      if len(alternatives) > 1 or (alternatives[0] if alternatives else field).get(
        "type"
      ) not in {"string", "integer", "number", "boolean"}:
        raise ValueError("SDK private settings must have scalar types")
  return result


@lru_cache(maxsize=128)
def _public_model(model: type[BaseModel]) -> type[BaseModel]:
  fields = private_fields(model)
  # Private values are deliberately unavailable during graph validation. Cross-
  # field model validators run on the complete typed settings at runtime.
  config = ConfigDict(**model.model_config)
  config["hide_input_in_errors"] = True
  definitions: dict[str, Any] = {
    name: (field.annotation, copy(field))
    for name, field in model.model_fields.items()
    if name not in fields
  }
  return create_model(
    f"{model.__name__}PublicSettings", __config__=config, **definitions
  )


def public_settings(model: type[S], settings: Any) -> BaseModel:
  """Validate authored settings without reading private files or environment."""
  fields = private_fields(model)
  if not fields:
    return model.model_validate(settings)
  if not isinstance(settings, dict):
    raise TypeError("SDK settings must be an object")
  if set(settings) - model.model_fields.keys():
    raise ValueError("unknown SDK setting")
  if "private_profile" in settings and not isinstance(settings["private_profile"], str):
    raise ValueError("private_profile requires a local profile name")
  if any(secret and name in settings for name, secret in fields.items()):
    raise ValueError("secret settings require a local private profile")
  if settings.get("private_profile") is not None:
    if set(settings) & fields.keys():
      raise ValueError("private profile fields cannot also be authored in the graph")
    if issubclass(model, PrivateSettings) and any(
      settings.get(name) is not None for name in model.legacy_private_selectors()
    ):
      raise ValueError("select one private settings source")
    return _public_model(model).model_validate(settings)
  return model.model_validate(settings)


def normalized_public_settings(
  model: type[BaseModel], settings: BaseModel
) -> dict[str, Any]:
  values = settings.model_dump(exclude_none=True)
  for name, secret in private_fields(model).items():
    if secret or values.get("private_profile") is not None:
      values.pop(name, None)
  return values


def read_settings_file(
  environment: str, filename: str, fallback: str | None = None
) -> tuple[bytes, bool]:
  """Read one trusted directory-relative file, optionally accepting an older filename."""
  for name in (filename, fallback):
    if name is not None and (
      not name or Path(name).name != name or name in {".", ".."}
    ):
      raise ValueError("invalid private settings filename")
  directory = os.open(Path(os.environ[environment]), os.O_DIRECTORY | os.O_NOFOLLOW)
  try:
    metadata = os.fstat(directory)
    if stat.S_IMODE(metadata.st_mode) != 0o700 or metadata.st_uid != os.geteuid():
      raise ValueError
    flags = os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK
    legacy = False
    try:
      descriptor = os.open(filename, flags, dir_fd=directory)
    except FileNotFoundError:
      if fallback is None:
        raise
      descriptor = os.open(fallback, flags, dir_fd=directory)
      legacy = True
    with os.fdopen(descriptor, "rb") as source:
      metadata = os.fstat(source.fileno())
      if (
        not stat.S_ISREG(metadata.st_mode)
        or metadata.st_nlink != 1
        or stat.S_IMODE(metadata.st_mode) != 0o600
        or metadata.st_uid != os.geteuid()
      ):
        raise ValueError
      raw = source.read(PROFILE_MAX_BYTES + 1)
      if len(raw) > PROFILE_MAX_BYTES:
        raise ValueError
      return raw, legacy
  finally:
    os.close(directory)


def _scalar(value: Any, max_string_bytes: int) -> bool:
  if isinstance(value, str):
    return len(value.encode("utf-8")) <= max_string_bytes
  if type(value) is float:
    return math.isfinite(value)
  return value is None or type(value) in {int, bool}


def parse_settings_file(
  raw: bytes, names: set[str], *, max_string_bytes: int = VALUE_MAX_BYTES
) -> dict[str, Any]:
  """Parse one bounded document with exactly the selected scalar field names."""
  values: dict[str, Any] = {}
  for line in raw.decode("utf-8").removesuffix("\n").split("\n"):
    name, delimiter, value = line.partition("=")
    if not delimiter or name not in names or name in values:
      raise ValueError
    actual = json.loads(value)
    if not _scalar(actual, max_string_bytes):
      raise ValueError
    values[name] = actual
  if set(values) != names:
    raise ValueError
  return values


def resolve_settings(model: type[S], settings: Any) -> S:
  """Take one run-local snapshot, then validate all effective settings."""
  validated = public_settings(model, settings)
  fields = private_fields(model)
  if not fields:
    return model.model_validate(validated)
  if isinstance(settings, dict) and (profile := settings.get("private_profile")):
    try:
      # Validate the original public inputs together with private fields, so
      # model-specific defaults and validators run on the authored settings.
      values = dict(settings)
      if not re.fullmatch(PROFILE_PATTERN, profile):
        raise ValueError
      raw, _ = read_settings_file(PRIVATE_DIRECTORY_ENV, f".env.{profile}")
      values.update(parse_settings_file(raw, set(fields)))
      return model.model_validate(values)
    except Exception:  # noqa: BLE001 -- arbitrary validators may expose private inputs
      raise ValueError("private settings profile is missing or invalid") from None
  if isinstance(validated, PrivateSettings):
    values = normalized_public_settings(model, validated)
    resolved = validated.resolve_legacy_private_settings()
    if resolved is not None:
      if not set(resolved) <= fields.keys():
        raise ValueError("legacy private settings are invalid")
      for name in validated.legacy_private_selectors():
        values.pop(name, None)
      values.update(resolved)
      try:
        return model.model_validate(values)
      except Exception:  # noqa: BLE001 -- private settings must not enter diagnostics
        raise ValueError("configured private settings are invalid") from None
  return model.model_validate(validated)
