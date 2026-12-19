#!/usr/bin/env python3
"""Resolve the built-in install prefix with optional selected TOML overrides."""

from __future__ import annotations

import os
import sys
from pathlib import Path
from typing import Any


DEFAULT_INSTALL_PREFIX = "~/.local/isos"

SHARED_SECTIONS = {
    "server",
    "paths",
    "deployment",
    "logging",
    "package_host_inputs",
    "install",
    "ui",
    "connection",
    "launch",
}


def read_config(path: Path) -> dict[str, Any]:
    try:
        import tomllib
    except ImportError:
        try:
            import tomli as tomllib
        except ImportError as error:
            raise ValueError("Python 3.10 TOML configuration requires tomli; set an absolute --prefix or provide tomli") from error
    with path.open("rb") as source:
        document = tomllib.load(source)
    unknown = set(document) - SHARED_SECTIONS
    if unknown:
        raise ValueError(
            "unknown IsOS configuration section: " + ", ".join(sorted(unknown))
        )
    return document


def merge(base: dict[str, Any], overlay: dict[str, Any]) -> dict[str, Any]:
    result = dict(base)
    for key, value in overlay.items():
        if isinstance(value, dict) and isinstance(result.get(key), dict):
            result[key] = merge(result[key], value)
        else:
            result[key] = value
    return result


def prefix(root: Path) -> str:
    canonical = root / "data/isos/config/isos.toml"
    explicit = os.environ.get("ISOS_INSTALL_CONFIG", os.environ.get("ISOS_CONFIG"))
    local = Path(explicit) if explicit is not None else canonical
    if explicit is not None and (not local.is_absolute() or not local.is_file()):
        raise ValueError(
            "ISOS_INSTALL_CONFIG/ISOS_CONFIG must name an existing absolute file"
        )
    values = {"install": {"prefix": DEFAULT_INSTALL_PREFIX}}
    if local.exists() or local.is_symlink():
        values = merge(values, read_config(local))
    selected = values["install"]["prefix"]
    if not isinstance(selected, str) or not selected:
        raise ValueError("install.prefix must be a nonempty path")
    selected = os.path.expanduser(selected)
    if not Path(selected).is_absolute():
        raise ValueError("install.prefix must resolve to an absolute path")
    return selected


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: install_config.py /absolute/source-or-product-root")
    try:
        print(prefix(Path(sys.argv[1])))
    except (OSError, ValueError, KeyError, TypeError) as error:
        raise SystemExit(f"invalid installation configuration: {error}") from error
