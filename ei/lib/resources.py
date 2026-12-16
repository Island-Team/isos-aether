"""Resolve collision-free shared-resource roots as one logical directory."""

from __future__ import annotations

import os
from dataclasses import dataclass
from pathlib import Path, PurePosixPath

from ei.lib.layout import Layout, Mode
from ei.lib.product_config import ConfigError, ProductConfig


@dataclass(frozen=True, slots=True)
class SharedResources:
  """Indexed resources contributed by distinct physical roots."""

  roots: tuple[Path, ...]
  files: dict[PurePosixPath, Path]

  @classmethod
  def resolve(cls, config: ProductConfig, layout: Layout) -> SharedResources:
    """Resolve configured roots and reject missing roots or file collisions."""
    roots = tuple((layout.prefix / entry).resolve() for entry in config.share)
    source = (layout.prefix.parent / "contract").resolve()
    generated = layout.prefix.parent / "data/generated/contracts/installer"
    source_build = layout.is_source_ei_checkout and source in roots
    if source_build and generated.is_dir() and generated not in roots:
      roots += (generated,)
    files: dict[PurePosixPath, Path] = {}
    for root in roots:
      if not root.is_dir():
        raise ConfigError(f"shared resource root not found: {root}")
      for path in sorted(item for item in root.rglob("*") if item.is_file()):
        relative = PurePosixPath(path.relative_to(root).as_posix())
        if source_build:
          generated_path = _generated_schema(relative)
          if (root == source and generated_path) or (
            root == generated and not generated_path
          ):
            continue
        previous = files.get(relative)
        if previous is not None:
          raise ConfigError(
            f"duplicate shared resource {relative}: {previous} and {path}"
          )
        files[relative] = path
    return cls(roots=roots, files=files)

  def require(self, relative: str | PurePosixPath) -> Path:
    """Return one logical resource path or raise an actionable error."""
    key = PurePosixPath(relative)
    try:
      return self.files[key]
    except KeyError as exc:
      raise ConfigError(f"shared resource not found: {key}") from exc

  def directory(self, relative: str | PurePosixPath) -> Path:
    """Return a logical directory when exactly one root contributes it."""
    key = Path(relative)
    matches = tuple(root / key for root in self.roots if (root / key).is_dir())
    if len(matches) > 1 and _generated_schema(PurePosixPath(key)):
      indexed = self.under(PurePosixPath(key))
      contributors = tuple(
        path
        for path in matches
        if any(source.is_relative_to(path) for _, source in indexed)
      )
      if len(contributors) == 1:
        return contributors[0]
    if not matches:
      raise ConfigError(f"shared resource directory not found: {key}")
    if len(matches) > 1:
      raise ConfigError(f"shared resource directory has multiple owners: {key}")
    return next(iter(matches))

  def under(
    self, relative: str | PurePosixPath
  ) -> tuple[tuple[PurePosixPath, Path], ...]:
    """Return logical files below a directory in deterministic order."""
    prefix = PurePosixPath(relative)
    return tuple(
      (path, source)
      for path, source in sorted(
        self.files.items(), key=lambda item: item[0].as_posix()
      )
      if path == prefix or prefix in path.parents
    )


def _generated_schema(path: PurePosixPath) -> bool:
  parts = path.parts
  if len(parts) == 3 and parts[:2] == ("schemas", "isos"):
    return parts[2] in {
      "client-models.v0.1.6.json",
      "client-models.v0.1.7.json",
      "client-models.v0.1.8.json",
      "client-models.v0.1.9.json",
      "client-models.v0.1.10.json",
      "packages-models.v0.1.5.json",
      "text-monitor.v0.2.0.json",
      "monitor-models.v0.2.0.json",
      "model-request-trace.v0.1.0.json",
    }
  return (
    len(parts) >= 2
    and parts[0] == "schemas"
    and parts[1]
    in {
      "actions",
      "body",
      "world",
      "eos.manifest.json",
      "north-http.openapi.json",
    }
  )


def require_eos_contracts(resources: SharedResources) -> tuple[Path, Path, Path, Path]:
  """Require EOS 2 discovery, capability, skill, and acknowledgement contracts."""
  return (
    resources.require("proto/gateway.proto"),
    resources.require("proto/capabilities.proto"),
    resources.require("proto/skills.proto"),
    resources.require("schemas/actions/ack.v1.json"),
  )


def configured_resources(
  layout: Layout, config: Path | str | None = None
) -> SharedResources:
  """Load and index the product's configured shared-resource roots."""
  from ei.lib.product_config import load

  selected_config = config or os.environ.get("ISLAND_CONFIG")
  common = layout.prefix.parent / "config/eos.toml"
  if selected_config is None:
    custom = (
      next(
        (
          path
          for path in (layout.etc / "eos.toml", layout.etc / "island.toml")
          if path.is_file()
        ),
        None,
      )
      if (not layout.uses_default_etc or layout.mode is Mode.SYSTEM)
      else None
    )
    if custom is not None:
      config_path = custom
    elif layout.uses_common_config:
      config_path = common
    else:
      bundled = layout.prefix / "etc/island.toml"
      system_config = layout.etc / "island.toml"
      config_path = (
        bundled
        if layout.mode is Mode.SYSTEM
        and not system_config.is_file()
        and bundled.is_file()
        else system_config
      )
  else:
    selected = Path(selected_config).expanduser()
    config_path = (
      selected.resolve()
      if selected.is_absolute()
      else (layout.prefix / selected).resolve()
    )
  defaults = layout.share / "defaults/island.toml"
  if layout.mode is Mode.SYSTEM and (layout.prefix / "etc/island.toml").is_file():
    defaults = layout.prefix / "share/defaults/island.toml"
  if layout.uses_common_config:
    defaults = common
  product = load(config_path, defaults=defaults)
  return SharedResources.resolve(product, layout)


def repository_resources(root: Path) -> SharedResources:
  """Load the shared-resource index declared by a source checkout."""
  layout = Layout.resolve(mode="source", prefix=root, environ={})
  return configured_resources(layout, root.parent / "config/eos.toml")
