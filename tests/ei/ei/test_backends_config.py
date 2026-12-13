"""EOS endpoint configuration and stable robot aliases."""

from __future__ import annotations

import shutil
import subprocess
import tomllib
from pathlib import Path

import pytest
from ei.lib.config import (
  ConfigError,
  DecisionConfig,
  GatewayConfig,
  PerceptionConfig,
  ServerConfig,
  load_launch_config,
  load_mode_config,
)


def test_default_listener_ports_use_product_registry() -> None:
  assert ServerConfig().port == 17001
  assert GatewayConfig(host="127.0.0.1").grpc_port == 17002


_TWO_ENDPOINTS = """
[modes.sim.gateway]
host = "127.0.0.1"
grpc_port = 18010

[[modes.sim.backends]]
id = "robot-a"
gateway = { host = "127.0.0.1", grpc_port = 18011 }

[[modes.sim.backends]]
id = "robot-b"
gateway = { host = "127.0.0.1", grpc_port = 18012 }
type = "live"
"""


def _mode_root(tmp_path, text: str):
  root = tmp_path / "etc"
  root.mkdir(exist_ok=True)
  (root / "modes.toml").write_text(
    'default = "sim"\n[modes.sim]\n' + text, encoding="utf-8"
  )
  return root


def test_endpoint_list_preserves_alias_and_grpc_address(tmp_path) -> None:
  preset = load_mode_config(str(_mode_root(tmp_path, _TWO_ENDPOINTS)))
  assert [ep.id for ep in preset.backends] == ["robot-a", "robot-b"]
  assert [ep.gateway.grpc_port for ep in preset.backends] == [18011, 18012]
  assert preset.backends[1].type == "live"


def test_duplicate_aliases_rejected(tmp_path) -> None:
  text = _TWO_ENDPOINTS.replace('id = "robot-b"', 'id = "robot-a"')
  with pytest.raises(ConfigError, match="duplicate backend id"):
    load_mode_config(str(_mode_root(tmp_path, text)))


def test_empty_alias_rejected(tmp_path) -> None:
  text = _TWO_ENDPOINTS.replace('id = "robot-a"', 'id = ""')
  with pytest.raises(ConfigError, match="invalid backends entry"):
    load_mode_config(str(_mode_root(tmp_path, text)))


def test_whitespace_gateway_values_and_unknown_keys_are_rejected(tmp_path) -> None:
  whitespace = _TWO_ENDPOINTS.replace(
    'gateway = { host = "127.0.0.1", grpc_port = 18011 }',
    'gateway = { host = "   ", grpc_port = 18011 }',
  )
  with pytest.raises(ConfigError, match="invalid backends entry"):
    load_mode_config(str(_mode_root(tmp_path, whitespace)))

  misspelled = _TWO_ENDPOINTS.replace(
    "grpc_port = 18011", "grpc_port = 18011, grpc_prt = 18011"
  )
  with pytest.raises(ConfigError, match="invalid backends entry"):
    load_mode_config(str(_mode_root(tmp_path, misspelled)))


def test_duplicate_gateway_endpoints_are_rejected(tmp_path) -> None:
  text = _TWO_ENDPOINTS.replace("grpc_port = 18012", "grpc_port = 18011")
  with pytest.raises(ConfigError, match="duplicate backend gateway"):
    load_mode_config(str(_mode_root(tmp_path, text)))


@pytest.mark.parametrize("removed", ["tools", "capabilities"])
def test_removed_mode_configuration_is_rejected(tmp_path, removed: str) -> None:
  text = (
    '[modes.sim.gateway]\nhost = "127.0.0.1"\ngrpc_port = 18010\n\n'
    f"[modes.sim.{removed}]\nexpose_operator = true\n"
  )
  with pytest.raises(ConfigError, match="removed configuration"):
    load_mode_config(str(_mode_root(tmp_path, text)))


def test_gateway_accepts_port_as_transition_alias() -> None:
  gateway = GatewayConfig(host="127.0.0.1", grpc_port=18010)
  assert gateway.grpc_port == 18010
  assert gateway.endpoint == "127.0.0.1:18010"


def test_endpoints_empty_list_synthesizes_default(launch_config) -> None:
  endpoints = launch_config.endpoints()
  assert [(ep.id, ep.gateway) for ep in endpoints] == [
    ("default", launch_config.gateway)
  ]


def test_launch_config_carries_endpoint_list(tmp_path, etc_root) -> None:
  for name in ("ei.toml",):
    source = etc_root / name
    target = tmp_path / name
    if source.is_dir():
      shutil.copytree(source, target)
    else:
      shutil.copy(source, target)
  (tmp_path / "modes.toml").write_text(
    'default = "sim"\n[modes.sim]\n' + _TWO_ENDPOINTS, encoding="utf-8"
  )
  config = load_launch_config(
    etc=str(tmp_path),
  )
  assert [ep.id for ep in config.backends] == ["robot-a", "robot-b"]


@pytest.mark.parametrize("removed", ["tools", "capabilities"])
def test_launch_rejects_removed_top_level_configuration(
  tmp_path, etc_root, removed: str
) -> None:
  root = tmp_path / "etc"
  shutil.copytree(etc_root, root)
  config_file = root / "ei.toml"
  config_file.write_text(
    config_file.read_text(encoding="utf-8")
    + f"\n[{removed}]\nexpose_operator = true\n",
    encoding="utf-8",
  )
  with pytest.raises(ConfigError, match="removed configuration"):
    load_launch_config(etc=str(root))


@pytest.mark.parametrize("filename", ["ei.toml", "models.toml"])
def test_launch_rejects_removed_speech_configuration(
  tmp_path, etc_root, filename: str
) -> None:
  root = tmp_path / "etc"
  shutil.copytree(etc_root, root)
  config_file = root / filename
  config_file.write_text(
    (config_file.read_text(encoding="utf-8") if config_file.is_file() else "")
    + "\n[speech]\n",
    encoding="utf-8",
  )
  with pytest.raises(ConfigError, match="configure ASR and TTS in EOS"):
    load_launch_config(etc=str(root))


def test_removed_decision_and_perception_fields_are_rejected() -> None:
  with pytest.raises(ValueError, match="plan_execute_mode"):
    DecisionConfig.model_validate({"plan_execute_mode": False})
  with pytest.raises(ValueError, match="theta_frame"):
    PerceptionConfig.model_validate({"theta_frame": 3.0})
  with pytest.raises(ValueError, match="tau"):
    PerceptionConfig.model_validate({"tau": {"fault": 300.0}})


def test_mission_preload_defaults_off_and_can_be_enabled() -> None:
  defaults = DecisionConfig()
  assert defaults.mission_preload is False
  assert defaults.load_mission_templates is False
  assert defaults.max_invalid_replies == 3
  configured = DecisionConfig.model_validate(
    {"mission_preload": True, "load_mission_templates": True}
  )
  assert configured.mission_preload is True
  assert configured.load_mission_templates is True


def test_removed_sandbox_mode_is_rejected(etc_root) -> None:
  with pytest.raises(ConfigError, match="sandbox mode was removed"):
    load_mode_config(etc_root, mode="sandbox")


@pytest.mark.parametrize(
  "retired_section", ["[sandbox]\n", "[launch]\nsandbox = false\n"]
)
def test_removed_sandbox_configuration_is_rejected(
  tmp_path, etc_root, retired_section
) -> None:
  (tmp_path / "ei.toml").write_text(retired_section)
  with pytest.raises(ConfigError, match="sandbox configuration was removed"):
    load_launch_config(etc=str(tmp_path), mode="live", defaults=etc_root)


@pytest.mark.parametrize("mode", ["live", "fleet"])
def test_shipped_ei_note_is_inert_and_defaults_load_without_local_files(
  tmp_path, etc_root, mode
) -> None:
  repository = Path(__file__).parents[3]
  (tmp_path / "profiles").mkdir()
  note = repository / "config/ei.toml"
  assert tomllib.loads(note.read_text()) == {}
  baseline = load_launch_config(str(tmp_path), mode, defaults=etc_root)
  shutil.copy2(note, tmp_path / "ei.toml")
  config = load_launch_config(str(tmp_path), mode, defaults=etc_root)
  assert config == baseline
  assert config.mode == mode
  assert all(endpoint.gateway.grpc_port != 18011 for endpoint in config.endpoints())


def test_installer_staged_profiles_load_with_bundled_defaults(
  tmp_path, etc_root
) -> None:
  root = Path(__file__).parents[3]
  script = (root / "install.sh").read_text()
  staging = script.split("# Stage shipped configuration only;", 1)[1].split(
    "# End shipped configuration staging.", 1
  )[0]
  staging = "# Stage shipped configuration only;" + staging
  source = tmp_path / "source"
  stage = tmp_path / "stage"
  (source / "config").mkdir(parents=True)
  for name in ("ei.toml", "prompt.md", "eos.toml", "isos.toml", "ui.toml"):
    shutil.copy2(root / f"config/{name}", source / f"config/{name}")
  (stage / "share/isos/config").mkdir(parents=True)
  subprocess.run(
    ["bash", "-eu", "-c", staging],
    env={"ROOT": str(source), "STAGE": str(stage)},
    check=True,
  )
  factory = stage / "share/isos/config"
  for mode in ("live", "fleet"):
    config = load_launch_config(str(factory), mode, defaults=factory)
    assert config.mode == mode
