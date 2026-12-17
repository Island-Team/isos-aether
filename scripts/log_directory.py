#!/usr/bin/env python3
"""Read the manager-selected log directory without starting a new log session."""

from __future__ import annotations

import argparse
import errno
import json
import os
import re
import socket
import stat
from collections.abc import Mapping
from pathlib import Path
from typing import Any

try:
    import tomllib
except ImportError:
    import tomli as tomllib


def settings(
    root: Path, environ: Mapping[str, str] | None = None, *, installer: bool = False
) -> dict[str, Any]:
    env = os.environ if environ is None else environ
    selected = (
        env.get("ISOS_INSTALL_CONFIG", env.get("ISOS_CONFIG"))
        if installer
        else env.get("ISOS_CONFIG")
    )
    default = root / "data/isos/config"
    if home := env.get("ISOS_HOME"):
        default = Path(home) / "config"
    path = Path(selected) if selected is not None else default / "isos.toml"
    if selected is not None and (not path.is_absolute() or not path.is_file()):
        raise ValueError(
            "ISOS_CONFIG/ISOS_INSTALL_CONFIG must name an existing absolute file"
        )
    if not path.exists():
        return {}
    with path.open("rb") as stream:
        return tomllib.load(stream)


def _absolute(path: Path) -> Path:
    if not path.is_absolute() or ".." in path.parts:
        raise ValueError("log directory must be absolute without parent traversal")
    if any(parent.is_symlink() for parent in [path, *path.parents]):
        raise ValueError("log directory must not contain symlinks")
    return path


LAUNCH_COMMANDS = frozenset(
    {"", "web", "tui", "open", "run", "serve", "start", "launch", "daemon"}
)


def _manager_absent(home: Path) -> bool:
    """Only definite absence may stage bootstrap output outside old history."""
    try:
        with socket.socket(socket.AF_UNIX, socket.SOCK_STREAM) as probe:
            probe.settimeout(0.1)
            probe.connect(str(home / "data/isos/run/manager.sock"))
    except OSError as error:
        return error.errno in {errno.ENOENT, errno.ECONNREFUSED}
    return False


def selected_log_directory(
    root: Path,
    environ: Mapping[str, str] | None = None,
    *,
    bootstrap_command: str | None = None,
    installer: bool = False,
) -> Path:
    """Honor explicit selection, then a regular manager receipt, then flat bootstrap."""
    env = os.environ if environ is None else environ
    if "ISOS_LOG_DIR" in env:
        return _absolute(Path(env["ISOS_LOG_DIR"]))
    home = _absolute(Path(env.get("ISOS_HOME", str(root))))
    base = home / "data/log"
    if bootstrap_command in LAUNCH_COMMANDS and _manager_absent(home):
        return _absolute(base)
    values = settings(root, env, installer=installer)
    deployment = env.get(
        "ISOS_DEPLOYMENT", values.get("deployment", {}).get("name", "default")
    )
    if (
        not isinstance(deployment, str)
        or re.fullmatch(r"[A-Za-z0-9_-]{1,48}", deployment) is None
    ):
        raise ValueError("invalid deployment for log selection")
    selection = home / "data/isos/state/logging" / deployment / "selection.json"
    try:
        metadata = selection.lstat()
    except FileNotFoundError:
        return _absolute(base)
    if (
        not stat.S_ISREG(metadata.st_mode)
        or metadata.st_nlink != 1
        or metadata.st_size > 16384
    ):
        raise ValueError("log selection must be a bounded regular file")
    if any(parent.is_symlink() for parent in selection.parents):
        raise ValueError("log selection must not contain symlinks")
    with selection.open("r", encoding="utf-8") as stream:
        receipt = json.load(stream)
    if not isinstance(receipt, dict) or not isinstance(receipt.get("directory"), str):
        raise TypeError("log selection has no directory")
    directory = _absolute(Path(receipt["directory"]))
    if directory != base and directory.parent != base:
        raise ValueError(
            "selected log directory must be the flat root or one launch folder"
        )
    return directory


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("root", type=Path)
    parser.add_argument("--deployment")
    parser.add_argument("--installer", action="store_true")
    parser.add_argument(
        "--bootstrap", metavar="COMMAND", nargs="?", const="", default=None
    )
    args = parser.parse_args()
    try:
        environ = dict(os.environ)
        if args.deployment is not None:
            environ["ISOS_DEPLOYMENT"] = args.deployment
        print(
            selected_log_directory(
                args.root,
                environ,
                bootstrap_command=args.bootstrap,
                installer=args.installer,
            )
        )
    except (OSError, ValueError, KeyError, TypeError) as error:
        raise SystemExit(f"invalid logging configuration: {error}") from error
