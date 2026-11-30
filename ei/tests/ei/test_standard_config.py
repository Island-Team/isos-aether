"""Canonical factory configuration and ignored local overlays stay independent."""

from __future__ import annotations

import re
import tomllib
from pathlib import Path

import pytest
from ei.lib.config import (
  ConfigError,
  _builtin_settings,
  _config_doc,
  load_launch_config,
  load_mode_config,
  load_model_config,
  load_prompt_config,
)

ROOT = Path(__file__).parents[3]
FACTORY = ROOT / "config"
NOTES = ROOT / "config"


def test_clean_configuration_root_uses_self_contained_factory_defaults(tmp_path):
  assert not any(path.is_symlink() for path in FACTORY.rglob("*"))
  assert (FACTORY / "prompt.toml").is_file()
  config = load_launch_config(str(tmp_path), defaults=FACTORY)
  assert config.mode == "live"
  assert config.gateway.host == "127.0.0.1"
  assert config.gateway.grpc_port == 16003
  assert config.prompts.version == "4"
  assert config.logging.level == "INFO"
  assert config.logging.detail == "standard"
  assert config.decision.controller.model == "gemma4-fast"


def test_commented_settings_need_no_active_toml_values(tmp_path):
  assert tomllib.loads((FACTORY / "ei.toml").read_text()) == {}
  empty_factory = tmp_path / "factory"
  local = tmp_path / "local"
  empty_factory.mkdir()
  local.mkdir()
  (empty_factory / "ei.toml").write_bytes((FACTORY / "ei.toml").read_bytes())
  (empty_factory / "prompt.toml").write_bytes((FACTORY / "prompt.toml").read_bytes())
  for mode in ("live", "fleet"):
    assert load_launch_config(str(local), mode, defaults=empty_factory) == (
      load_launch_config(str(local), mode, defaults=FACTORY)
    )


def test_commented_reference_values_match_the_builtin_preset():
  # The reference remains reviewable as TOML, but runtime never uncomments it.
  source = (
    (FACTORY / "ei.toml")
    .read_text()
    .split("# Built-in defaults reference:\n", 1)[1]
    .split("# Authored prompt data remains active below", 1)[0]
  )
  entries = [line.removeprefix("# ").strip() for line in source.splitlines()]
  document = tomllib.loads(
    "\n".join(
      line
      for line in entries
      if line.startswith("[") or re.match(r"^[A-Za-z_][A-Za-z0-9_.-]*\s*=", line)
    )
  )
  builtins = _builtin_settings()

  def assert_documented_values(reference, actual):
    for key, value in reference.items():
      if isinstance(value, dict):
        assert_documented_values(value, actual[key])
      elif isinstance(value, list) and value and isinstance(value[0], dict):
        assert len(value) == len(actual[key])
        for expected, item in zip(value, actual[key], strict=True):
          assert_documented_values(expected, item)
      else:
        assert value == actual[key], key

  assert_documented_values(document, builtins)


def test_legacy_selected_factory_profile_overrides_builtin_mode(tmp_path):
  factory = tmp_path / "factory"
  local = tmp_path / "local"
  profiles = factory / "profiles"
  profiles.mkdir(parents=True)
  local.mkdir()
  (profiles / "live.toml").write_text("[modes.live.gateway]\ngrpc_port=17003\n")
  assert load_mode_config(local, "live", defaults=factory).gateway.grpc_port == 17003
  (factory / "ei.toml").write_text("[modes.live.gateway]\ngrpc_port=18003\n")
  assert load_mode_config(local, "live", defaults=factory).gateway.grpc_port == 18003
  (local / "ei.toml").write_text("[modes.live.gateway]\ngrpc_port=19003\n")
  assert load_mode_config(local, "live", defaults=factory).gateway.grpc_port == 19003


@pytest.mark.parametrize(
  "source",
  [
    "[modes.other.gateway]\ngrpc_port=17013\n",
    "[modes]\nlive=42\n",
    "modes=[]\n",
  ],
)
def test_invalid_selected_factory_profile_cannot_hide_behind_builtin_mode(
  tmp_path, source
):
  factory = tmp_path / "factory"
  local = tmp_path / "local"
  profiles = factory / "profiles"
  profiles.mkdir(parents=True)
  local.mkdir()
  (factory / "modes.toml").write_text('default="live"\n')
  (profiles / "live.toml").write_text(source)
  with pytest.raises(ConfigError, match="factory profile.*table"):
    load_mode_config(local, defaults=factory)


def test_comment_only_selected_factory_profile_keeps_builtin_mode(tmp_path):
  factory = tmp_path / "factory"
  local = tmp_path / "local"
  profiles = factory / "profiles"
  profiles.mkdir(parents=True)
  local.mkdir()
  (profiles / "live.toml").write_text("# Defaults remain built in.\n")
  assert load_mode_config(local, "live", defaults=factory).gateway.grpc_port == 16003


@pytest.mark.parametrize(
  "source", ["factory_inline", "local_inline", "factory_profile", "local_profile"]
)
def test_explicit_uds_transport_does_not_inherit_builtin_tcp_fields(tmp_path, source):
  factory = tmp_path / "factory"
  local = tmp_path / "local"
  factory.mkdir()
  local.mkdir()
  directory = factory if source.startswith("factory") else local
  if source.endswith("profile"):
    directory = directory / "profiles"
    directory.mkdir()
    path = directory / "live.toml"
  else:
    path = directory / "ei.toml"
  path.write_text('[modes.live.gateway]\ntransport="uds"\npath="/tmp/eos-test.sock"\n')
  config = load_mode_config(local, "live", defaults=factory)
  assert config.gateway.transport == "uds"
  assert config.gateway.host is None
  assert config.gateway.grpc_port == 16200
  assert config.gateway.path == "/tmp/eos-test.sock"


def test_explicit_uds_tcp_host_conflict_is_not_removed_with_defaults(tmp_path):
  factory = tmp_path / "factory"
  local = tmp_path / "local"
  factory.mkdir()
  local.mkdir()
  (factory / "ei.toml").write_text(
    '[modes.live.gateway]\ntransport="uds"\n'
    'host="127.0.0.1"\npath="/tmp/eos-test.sock"\n'
  )
  with pytest.raises(ValueError, match="UDS gateway cannot set a TCP host"):
    load_mode_config(local, "live", defaults=factory)


@pytest.mark.parametrize("profile", [False, True])
def test_explicit_transport_conflict_between_sources_keeps_legacy_rejection(
  tmp_path, profile
):
  factory = tmp_path / "factory"
  local = tmp_path / "local"
  factory.mkdir()
  local.mkdir()
  (factory / "ei.toml").write_text(
    '[modes.live.gateway]\nhost="127.0.0.1"\ngrpc_port=17003\n'
  )
  target = local / "ei.toml"
  if profile:
    (local / "profiles").mkdir()
    target = local / "profiles/live.toml"
  target.write_text(
    '[modes.live.gateway]\ntransport="uds"\npath="/tmp/eos-test.sock"\n'
  )
  with pytest.raises(ValueError, match="UDS gateway cannot set a TCP host"):
    load_mode_config(local, "live", defaults=factory)


def test_note_files_parse_as_empty_and_cannot_supply_runtime_configuration(tmp_path):
  for path in NOTES.rglob("*.example.toml"):
    assert tomllib.loads(path.read_text()) == {}, path
  profiles = tmp_path / "profiles"
  profiles.mkdir()
  (profiles / "live.example.toml").write_text(
    '[modes.live.gateway]\nhost="not-the-selected-host"\ngrpc_port=1\n'
  )
  selected = load_mode_config(tmp_path, "live", defaults=FACTORY)
  assert selected.gateway.host == "127.0.0.1"
  assert selected.gateway.grpc_port == 16003
  (profiles / "unconfigured.example.toml").write_text(
    '[modes.unconfigured.gateway]\nhost="127.0.0.1"\n'
  )
  with pytest.raises(ConfigError, match="unknown launch mode"):
    load_mode_config(tmp_path, "unconfigured", defaults=FACTORY)


def test_private_prompt_overlay_uses_selected_factory_and_replaces_arrays(tmp_path):
  local = tmp_path / "local"
  factory = tmp_path / "factory"
  local.mkdir()
  factory.mkdir()
  (factory / "ei.toml").write_text((FACTORY / "ei.toml").read_text())
  (factory / "prompt.toml").write_text((FACTORY / "prompt.toml").read_text())
  baseline = load_prompt_config(local, defaults=factory)
  (local / "prompts.toml").write_text("token_budget=16384\n")
  selected = load_prompt_config(local, defaults=factory)
  assert selected.token_budget == 16384
  assert selected.planner == baseline.planner
  assert selected.context == baseline.context
  (factory / "arrays.toml").write_text("items=[1,2,3]\n[nested]\na=1\nb=2\n")
  (local / "arrays.toml").write_text("items=[4]\n[nested]\na=5\n")
  assert _config_doc(local, "arrays.toml", factory) == {
    "items": [4],
    "nested": {"a": 5, "b": 2},
  }


def test_private_profile_overlays_values_and_replaces_complete_backend_array(tmp_path):
  profiles = tmp_path / "profiles"
  profiles.mkdir()
  (profiles / "fleet.toml").write_text(
    '[[modes.fleet.backends]]\nid="local-robot"\n'
    'gateway={host="127.0.0.1",grpc_port=17013}\n'
  )
  config = load_mode_config(tmp_path, "fleet", defaults=FACTORY)
  assert [backend.id for backend in config.backends] == ["local-robot"]
  assert config.backends[0].gateway.grpc_port == 17013
  assert config.gateway.grpc_port == 16003


def test_invalid_local_values_do_not_silently_revert_to_defaults(tmp_path):
  (tmp_path / "ei.toml").write_text("[server]\nport=0\n")
  with pytest.raises(ValueError):
    load_launch_config(str(tmp_path), defaults=FACTORY)
  (tmp_path / "ei.toml").write_text("not valid TOML !")
  with pytest.raises(tomllib.TOMLDecodeError):
    load_launch_config(str(tmp_path), defaults=FACTORY)


def test_missing_selected_factory_or_prompt_source_rejects(tmp_path):
  empty = tmp_path / "empty"
  empty.mkdir()
  with pytest.raises(ConfigError, match="prompt config not found"):
    load_prompt_config(tmp_path, defaults=empty)
  with pytest.raises(ConfigError, match="factory config root not found"):
    load_prompt_config(tmp_path, defaults=tmp_path / "absent")
  with pytest.raises(ConfigError, match="config root not found"):
    load_prompt_config(tmp_path / "absent", defaults=FACTORY)


def test_one_private_ei_file_selects_models_modes_and_scalar_settings(tmp_path):
  (tmp_path / "ei.toml").write_text(
    'default="fleet"\n[server]\nport=17060\n'
    '[models.gemma4-fast]\nendpoint="http://127.0.0.1:17011/v1"\n'
    "[modes.fleet.gateway]\ngrpc_port=17003\n"
    '[[modes.fleet.backends]]\nid="local-robot"\n'
    'gateway={host="127.0.0.1",grpc_port=17013}\n'
  )
  config = load_launch_config(str(tmp_path), defaults=FACTORY)
  assert config.mode == "fleet"
  assert config.server.port == 17060
  assert config.gateway.grpc_port == 17003
  assert [backend.id for backend in config.backends] == ["local-robot"]
  assert load_model_config(str(tmp_path), "gemma4-fast", defaults=FACTORY).endpoint == (
    "http://127.0.0.1:17011/v1"
  )
  assert load_mode_config(tmp_path, "live", defaults=FACTORY).mode == "live"


def test_explicit_legacy_module_overrides_combined_local_settings(tmp_path):
  (tmp_path / "ei.toml").write_text(
    'default="fleet"\n[models.gemma4-fast]\n'
    'endpoint="http://127.0.0.1:17011/v1"\n'
    "[modes.live.gateway]\ngrpc_port=17003\n"
  )
  (tmp_path / "models.toml").write_text(
    '[models.gemma4-fast]\nendpoint="http://127.0.0.1:18011/v1"\n'
  )
  (tmp_path / "modes.toml").write_text(
    'default="live"\n[modes.live.gateway]\ngrpc_port=18003\n'
  )
  profiles = tmp_path / "profiles"
  profiles.mkdir()
  (profiles / "live.toml").write_text("[modes.live.gateway]\ngrpc_port=19003\n")
  assert load_model_config(str(tmp_path), "gemma4-fast", defaults=FACTORY).endpoint == (
    "http://127.0.0.1:18011/v1"
  )
  config = load_mode_config(tmp_path, defaults=FACTORY)
  assert config.mode == "live"
  assert config.gateway.grpc_port == 19003


def test_legacy_factory_module_does_not_override_combined_private_values(tmp_path):
  factory = tmp_path / "factory"
  local = tmp_path / "local"
  factory.mkdir()
  local.mkdir()
  (factory / "ei.toml").write_text((FACTORY / "ei.toml").read_text())
  (factory / "prompt.toml").write_text((FACTORY / "prompt.toml").read_text())
  (factory / "models.toml").write_text(
    '[models.gemma4-fast]\nendpoint="http://127.0.0.1:16011/v1"\n'
  )
  (local / "ei.toml").write_text(
    '[models.gemma4-fast]\nendpoint="http://127.0.0.1:17011/v1"\n'
  )
  assert load_model_config(str(local), "gemma4-fast", defaults=factory).endpoint == (
    "http://127.0.0.1:17011/v1"
  )


@pytest.mark.parametrize(
  "name", ["ei.toml", "models.toml", "modes.toml", "prompts.toml", "prompt.toml"]
)
def test_existing_non_file_configuration_source_rejects(tmp_path, name):
  (tmp_path / name).mkdir()
  loader = {
    "ei.toml": lambda: load_launch_config(str(tmp_path), defaults=FACTORY),
    "models.toml": lambda: load_model_config(
      str(tmp_path), "gemma4-fast", defaults=FACTORY
    ),
    "modes.toml": lambda: load_mode_config(tmp_path, defaults=FACTORY),
    "prompts.toml": lambda: load_prompt_config(tmp_path, defaults=FACTORY),
    "prompt.toml": lambda: load_prompt_config(tmp_path, defaults=FACTORY),
  }[name]
  with pytest.raises(ConfigError, match="regular file"):
    loader()


def test_broken_local_config_link_rejects_instead_of_using_defaults(tmp_path):
  (tmp_path / "ei.toml").symlink_to(tmp_path / "absent-private-file")
  with pytest.raises(ConfigError, match="broken link"):
    load_launch_config(str(tmp_path), defaults=FACTORY)


def test_special_config_file_rejects_without_reading_or_blocking(tmp_path):
  import os

  os.mkfifo(tmp_path / "ei.toml")
  with pytest.raises(ConfigError, match="regular file"):
    load_launch_config(str(tmp_path), defaults=FACTORY)


def test_combined_prompt_overrides_and_legacy_precedence(tmp_path):
  baseline = load_prompt_config(tmp_path, defaults=FACTORY)
  (tmp_path / "ei.toml").write_text("[prompts]\ntoken_budget=16384\n")
  combined = load_prompt_config(tmp_path, defaults=FACTORY)
  assert combined.token_budget == 16384
  assert combined.planner == baseline.planner
  (tmp_path / "prompts.toml").write_text("token_budget=8192\n")
  assert load_prompt_config(tmp_path, defaults=FACTORY).token_budget == 8192
  (tmp_path / "prompts.toml").unlink()
  (tmp_path / "ei.toml").write_text("[prompts]\ncontext=[]\n")
  replaced = load_prompt_config(tmp_path, defaults=FACTORY)
  assert replaced.context == []
  assert replaced.planner == baseline.planner
  (tmp_path / "ei.toml").write_text("prompts=[]\n")
  with pytest.raises(ConfigError, match=r"\[prompts\] must be a table"):
    load_prompt_config(tmp_path, defaults=FACTORY)


def test_canonical_prompt_file_overrides_legacy_same_source(tmp_path):
  (tmp_path / "prompts.toml").write_text("token_budget=8192\n")
  (tmp_path / "prompt.toml").write_text("token_budget=16384\n")
  assert load_prompt_config(tmp_path, defaults=FACTORY).token_budget == 16384
