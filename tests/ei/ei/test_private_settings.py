"""Profiles are declared by the node SDK and resolved once for each Runtime."""

from __future__ import annotations

import json
import os
from pathlib import Path

import pytest
from pydantic import Field, SecretStr, model_validator

from ei.lib.node import Node, NodeContext, PrivateSettings, Runtime, compile_node, node


class ProbeSettings(PrivateSettings):
  endpoint: str = Field(min_length=1, json_schema_extra={"private": True})
  token: SecretStr | None = Field(
    default=None, json_schema_extra={"private": True, "secret": True}
  )
  count: int = Field(default=2, ge=1, json_schema_extra={"private": True})
  enabled: bool = True

  @model_validator(mode="after")
  def check_effective(self) -> ProbeSettings:
    if self.endpoint == "bad-private-value":
      raise ValueError(f"invalid endpoint {self.endpoint}")
    if self.endpoint == "bad-private-runtime-value":
      raise RuntimeError(f"invalid endpoint {self.endpoint}")
    return self


@node("ei.test.settings.private_profile_probe@v0.2")
class Probe(Node[ProbeSettings]):
  def on_start(self) -> None:
    self.started_endpoint = self.settings.endpoint


def _write(root: Path, values: dict, name: str = "probe") -> Path:
  root.chmod(0o700)
  path = root / f".env.{name}"
  path.write_text(
    "".join(
      f"{key}={json.dumps(value, ensure_ascii=False)}\n"
      for key, value in values.items()
    ),
    encoding="utf-8",
  )
  path.chmod(0o600)
  return path


def _prepare(settings: dict) -> Runtime:
  spec = compile_node(Probe)
  return Runtime(
    Probe,
    spec,
    NodeContext({"settings": settings}, "run", "a" * 64),
    lambda _: None,
  )


def test_reusable_private_settings_declaration_and_single_run_snapshot(
  tmp_path, monkeypatch
):
  definition = compile_node(Probe).definition()
  fields = {item["name"]: item for item in definition.catalog()["settings_fields"]}
  assert fields["endpoint"]["private"] is True
  assert fields["count"]["private"] is True
  assert fields["token"]["private"] is True
  assert fields["token"]["secret"] is True
  assert fields["token"]["nullable"] is True
  assert "default" not in fields["token"]
  assert "private" not in fields["enabled"]
  settings = {"private_profile": "probe"}
  checked = definition.validate_settings(settings)
  assert not {"endpoint", "token", "count"} & checked.keys()
  assert checked["private_profile"] == "probe"
  monkeypatch.setenv("ISOS_PRIVATE_SETTINGS_DIR", str(tmp_path))
  _write(tmp_path, {"endpoint": "host\u2028one", "token": "fixture", "count": 7})
  runtime = _prepare(checked)
  _write(tmp_path, {"endpoint": "host-two", "token": None, "count": 9})
  runtime.start()
  try:
    assert runtime.node.started_endpoint == "host\u2028one"
    assert runtime.node.settings.token.get_secret_value() == "fixture"
    assert runtime.node.settings.count == 7
    assert runtime.context.instance["settings"] == checked
    assert not {"endpoint", "token", "count"} & checked.keys()
  finally:
    runtime.stop()
  next_runtime = _prepare(checked).start()
  try:
    assert next_runtime.node.started_endpoint == "host-two"
    assert next_runtime.node.settings.token is None
    assert next_runtime.node.settings.count == 9
  finally:
    next_runtime.stop()


@pytest.mark.parametrize(
  "settings",
  [
    {"private_profile": "../unsafe"},
    {"private_profile": None},
    {"private_profile": "probe", "endpoint": "explicit"},
    {"private_profile": "probe", "count": 2},
    {"private_profile": "probe", "token": None},
    {"endpoint": "public", "token": "fixture"},
    {"private_profile": "probe", "enabled": "incorrect-type"},
    {"private_profile": "probe", "unknown": True},
  ],
)
def test_authored_profile_settings_are_checked_without_reading_local_files(settings):
  definition = compile_node(Probe).definition()
  with pytest.raises(ValueError):
    definition.validate_settings(settings)


@pytest.mark.parametrize(
  "values",
  [
    {"endpoint": "host", "token": None},
    {"endpoint": "host", "token": None, "count": 1, "extra": 0},
    {"endpoint": "host", "token": None, "count": 0},
    {"endpoint": None, "token": None, "count": 1},
    {"endpoint": ["host"], "token": None, "count": 1},
    {"endpoint": "a" * 8193, "token": None, "count": 1},
    {"endpoint": "bad-private-value", "token": None, "count": 1},
    {"endpoint": "bad-private-runtime-value", "token": None, "count": 1},
  ],
)
def test_private_profile_values_are_validated_and_diagnostics_redacted(
  tmp_path, monkeypatch, values
):
  monkeypatch.setenv("ISOS_PRIVATE_SETTINGS_DIR", str(tmp_path))
  _write(tmp_path, values)
  with pytest.raises(
    ValueError, match="private settings profile is missing or invalid"
  ) as error:
    _prepare({"private_profile": "probe"})
  assert "bad-private-value" not in str(error.value)


def test_private_profile_rejects_untrusted_file_and_directory(tmp_path, monkeypatch):
  values = {"endpoint": "host", "token": None, "count": 2}
  root = tmp_path / "real"
  root.mkdir()
  path = _write(root, values)
  monkeypatch.setenv("ISOS_PRIVATE_SETTINGS_DIR", str(root))
  assert _prepare({"private_profile": "probe"}).node.settings.endpoint == "host"

  def reject():
    with pytest.raises(
      ValueError, match="private settings profile is missing or invalid"
    ):
      _prepare({"private_profile": "probe"})

  path.chmod(0o644)
  reject()
  path.chmod(0o600)
  root.chmod(0o755)
  reject()
  root.chmod(0o700)
  link = tmp_path / "link"
  link.symlink_to(root, target_is_directory=True)
  monkeypatch.setenv("ISOS_PRIVATE_SETTINGS_DIR", str(link))
  reject()
  monkeypatch.setenv("ISOS_PRIVATE_SETTINGS_DIR", str(root))
  alias = root / "alias"
  os.link(path, alias)
  reject()
  alias.unlink()
  path.rename(alias)
  path.symlink_to(alias)
  reject()


def test_new_private_profile_does_not_use_legacy_connection_directory(
  tmp_path, monkeypatch
):
  _write(tmp_path, {"endpoint": "host", "token": None, "count": 2})
  monkeypatch.delenv("ISOS_PRIVATE_SETTINGS_DIR", raising=False)
  monkeypatch.setenv("ISOS_EI_MODEL_CREDENTIAL_DIR", str(tmp_path))
  definition = compile_node(Probe).definition()
  assert (
    definition.validate_settings({"private_profile": "probe"})["private_profile"]
    == "probe"
  )
  with pytest.raises(
    ValueError, match="private settings profile is missing or invalid"
  ):
    _prepare({"private_profile": "probe"})
