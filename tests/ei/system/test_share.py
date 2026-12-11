"""Resource-root ownership checks for the source and installed layouts."""

from __future__ import annotations

from dataclasses import replace
from pathlib import Path

import pytest

from ei.lib.layout import Layout, Mode
from ei.lib.product_config import ConfigError, load
from ei.lib.resources import (
  SharedResources,
  configured_resources,
  repository_resources,
  require_eos_contracts,
)


def test_source_checkout_combines_authored_resources_with_prepared_schemas() -> None:
  root = Path(__file__).resolve().parents[3] / "ei"
  resources = repository_resources(root)

  generated = root.parent / "data/generated/contracts/installer"
  assert resources.roots == (root.parent / "contract", generated)
  assert (
    require_eos_contracts(resources)[3] == generated / "schemas/actions/ack.v1.json"
  )
  assert (
    require_eos_contracts(resources)[0] == root.parent / "contract/proto/gateway.proto"
  )
  assert (root.parent / "config/ei.toml").is_file()
  assert (root.parent / "config/eos.toml").is_file()


def test_source_ignores_pre_cutover_generated_files(tmp_path: Path) -> None:
  ei_root = tmp_path / "ei"
  ei_root.mkdir()
  for marker in (
    ei_root / "pyproject.toml",
    ei_root / "__init__.py",
    tmp_path / "Cargo.toml",
  ):
    marker.touch()
  relative = "schemas/actions/ack.v1.json"
  obsolete = tmp_path / "contract" / relative
  prepared = tmp_path / "data/generated/contracts/installer" / relative
  for schema in (obsolete, prepared):
    schema.parent.mkdir(parents=True)
    schema.touch()

  config_file = tmp_path / "eos.toml"
  config_file.write_text('share = ["../contract"]\n')
  config = load(config_file, defaults=config_file)
  layout = Layout.resolve(mode=Mode.SOURCE, prefix=ei_root, environ={})
  resources = SharedResources.resolve(config, layout)
  assert resources.require(relative) == prepared
  assert resources.directory("schemas/actions") == prepared.parent
  assert obsolete.exists()


def test_installed_ei_resolves_bundled_product_config_and_resources(
  tmp_path: Path,
) -> None:
  """Match the product install tree when no system product override exists."""
  source = Path(__file__).resolve().parents[3] / "ei"
  ei_prefix = tmp_path / "share/isos/ei"
  bundled = ei_prefix / "etc/island.toml"
  bundled.parent.mkdir(parents=True)
  bundled.write_text((source.parent / "config/eos.toml").read_text())
  defaults = ei_prefix / "share/defaults/island.toml"
  defaults.parent.mkdir(parents=True)
  defaults.write_bytes((source.parent / "config/eos.toml").read_bytes())
  ei_default = ei_prefix / "share/defaults/ei/ei.toml"
  ei_default.parent.mkdir(parents=True)
  ei_default.write_bytes((source.parent / "config/ei.toml").read_bytes())
  eos_contract = tmp_path / "share/isos/contract/proto/gateway.proto"
  eos_contract.parent.mkdir(parents=True)
  eos_contract.write_text('syntax = "proto3";\n')
  layout = Layout.resolve(
    mode=Mode.SYSTEM,
    prefix=ei_prefix,
    etc=tmp_path / "no-system-overlay",
    environ={},
  )

  resources = configured_resources(layout)

  assert layout.contracts == tmp_path / "share/isos/contract"
  assert resources.roots == (tmp_path / "share/isos/contract",)
  assert ei_default.is_file()
  assert resources.require("proto/gateway.proto") == eos_contract

  system_config = tmp_path / "no-system-overlay/island.toml"
  system_config.parent.mkdir(parents=True)
  system_config.write_text(
    bundled.read_text().replace('share = ["../contract"]', 'share = ["missing"]')
  )
  with pytest.raises(ConfigError, match="shared resource root not found"):
    configured_resources(layout)
  assert configured_resources(layout, bundled).roots == (
    tmp_path / "share/isos/contract",
  )


def test_missing_resource_root_rejects(tmp_path: Path) -> None:
  root = Path(__file__).resolve().parents[3] / "ei"
  config = load(
    root.parent / "config/eos.toml",
    defaults=root.parent / "config/eos.toml",
  )
  layout = Layout.resolve(mode=Mode.PORTABLE, prefix=tmp_path, environ={})

  with pytest.raises(ConfigError, match="shared resource root not found"):
    SharedResources.resolve(config, layout)


def test_duplicate_logical_resource_rejects(tmp_path: Path) -> None:
  root = Path(__file__).resolve().parents[3] / "ei"
  config = load(
    root.parent / "config/eos.toml",
    defaults=root.parent / "config/eos.toml",
  )
  for directory in ("first", "second"):
    file = tmp_path / directory / "proto/gateway.proto"
    file.parent.mkdir(parents=True)
    file.write_text("duplicate")
  layout = Layout.resolve(mode=Mode.PORTABLE, prefix=tmp_path, environ={})

  with pytest.raises(ConfigError, match="duplicate shared resource"):
    SharedResources.resolve(replace(config, share=("first", "second")), layout)


def test_source_default_uses_canonical_resource_map(monkeypatch) -> None:
  root = Path(__file__).resolve().parents[3] / "ei"
  monkeypatch.delenv("ISLAND_CONFIG", raising=False)
  layout = Layout.resolve(mode=Mode.SOURCE, prefix=root, environ={})
  assert configured_resources(layout).roots == (
    root.parent / "contract",
    root.parent / "data/generated/contracts/installer",
  )


def test_explicit_resource_map_remains_required_and_overrides_shared_roots(
  tmp_path: Path, monkeypatch
) -> None:
  root = Path(__file__).resolve().parents[3] / "ei"
  layout = Layout.resolve(mode=Mode.SOURCE, prefix=root, environ={})
  selected = tmp_path / "private.toml"
  selected.write_text("# Use canonical shared roots without changing the source map.\n")
  monkeypatch.setenv("ISLAND_CONFIG", str(selected))
  assert configured_resources(layout).roots == (
    root.parent / "contract",
    root.parent / "data/generated/contracts/installer",
  )
  assert (
    configured_resources(layout, selected).roots == configured_resources(layout).roots
  )
  selected.unlink()
  with pytest.raises(ConfigError, match="product config not found"):
    configured_resources(layout)
  with pytest.raises(ConfigError, match="product config not found"):
    configured_resources(layout, selected)


def test_flat_installed_resources_and_private_overlay(tmp_path):
  prefix = tmp_path / "share/isos/ei"
  common = prefix.parent / "config"
  common.mkdir(parents=True)
  (common / "eos.toml").write_text('share=["../contract"]\n')
  (common / "ei.toml").write_text("# settings use built-ins\n")
  contract = prefix.parent / "contract/proto/gateway.proto"
  contract.parent.mkdir(parents=True)
  contract.write_text('syntax="proto3";\n')
  layout = Layout.resolve(mode=Mode.SYSTEM, prefix=prefix, environ={})
  assert layout.ei_defaults == common
  assert layout.component_etc("ei") == common
  assert configured_resources(layout).require("proto/gateway.proto") == contract
  private = tmp_path / "private.toml"
  private.write_text("# inherit the declared EOS resource roots\n")
  assert (
    configured_resources(layout, private).require("proto/gateway.proto") == contract
  )


@pytest.mark.parametrize("env_override", [False, True])
@pytest.mark.parametrize("mode", [Mode.SOURCE, Mode.PORTABLE, Mode.SYSTEM])
def test_flat_common_config_does_not_mask_explicit_etc(tmp_path, env_override, mode):
  prefix = tmp_path / "share/isos/ei"
  common = prefix.parent / "config"
  common.mkdir(parents=True)
  (common / "ei.toml").write_text("# defaults\n")
  (common / "eos.toml").write_text('share=["missing"]\n')
  custom = tmp_path / "private-config"
  custom.mkdir()
  (custom / "ei.toml").write_text("# private settings root\n")
  (custom / "eos.toml").write_text('share=["../private-contract"]\n')
  contract = prefix.parent / "private-contract/proto/gateway.proto"
  contract.parent.mkdir(parents=True)
  contract.write_text('syntax="proto3";\n')
  (prefix / "pyproject.toml").parent.mkdir(parents=True, exist_ok=True)
  (prefix / "pyproject.toml").write_text("[project]\n")
  (prefix.parent / "Cargo.toml").write_text("[workspace]\n")
  layout = Layout.resolve(
    mode=mode,
    prefix=prefix,
    etc=None if env_override else custom,
    environ={"ISLAND_ETC": str(custom)} if env_override else {},
  )
  assert layout.ei_defaults == common
  assert layout.component_etc("ei") == custom
  assert configured_resources(layout).require("proto/gateway.proto") == contract
  (custom / "ei.toml").unlink()
  (custom / "eos.toml").rename(custom / "island.toml")
  (custom / "ei").mkdir()
  assert layout.component_etc("ei") == custom / "ei"
  assert configured_resources(layout).require("proto/gateway.proto") == contract


def test_old_installed_tree_with_isos_only_common_config_uses_legacy_ei(tmp_path):
  prefix = tmp_path / "share/isos/ei"
  common = prefix.parent / "config"
  common.mkdir(parents=True)
  (common / "isos.toml").write_text("# older manager configuration\n")
  defaults = prefix / "share/defaults/ei"
  defaults.mkdir(parents=True)
  (defaults / "ei.toml").write_text("# old EI defaults location\n")
  bundled = prefix / "etc/island.toml"
  bundled.parent.mkdir(parents=True)
  bundled.write_text('share=["../contract"]\n')
  resource_defaults = prefix / "share/defaults/island.toml"
  resource_defaults.write_bytes(bundled.read_bytes())
  contract = prefix.parent / "contract/proto/gateway.proto"
  contract.parent.mkdir(parents=True)
  contract.write_text('syntax="proto3";\n')
  layout = Layout.resolve(mode=Mode.SYSTEM, prefix=prefix, environ={})
  assert layout.flat_ei_config is None
  assert layout.ei_defaults == defaults
  assert layout.component_etc("ei") == Path("/etc/island/ei")
  assert configured_resources(layout).require("proto/gateway.proto") == contract
