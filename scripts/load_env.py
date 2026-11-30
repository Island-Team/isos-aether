#!/usr/bin/env python3
"""Emit safely quoted fallback exports for a source bootstrap's explicit .env."""

from __future__ import annotations

import os
import re
import shlex
import sys
from pathlib import Path

# The existing pure-stdlib parser is shared with EI; importing it needs no wheel
# or native library, so this also works before the first development build.
sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
from ei.lib.dotenv import load_env_file

_SHELL_NAME = re.compile(r"[A-Za-z_][A-Za-z0-9_]*\Z")


def shell_exports(path: Path) -> str:
    """Only newly loaded shell names are emitted; values remain literal data."""
    if path.exists() and not path.is_file():
        raise OSError("dotenv source is not a regular file")
    names = load_env_file(path)
    return "\n".join(
        f"export {name}={shlex.quote(os.environ[name])}"
        for name in names
        if _SHELL_NAME.fullmatch(name)
    )


def main() -> int:
    if len(sys.argv) != 2:
        print("usage: load_env.py /explicit/path/to/.env", file=sys.stderr)
        return 2
    try:
        exports = shell_exports(Path(sys.argv[1]))
    except (OSError, UnicodeError, ValueError):
        # Never expose file contents, credentials or decoding exception samples.
        print("could not load the selected .env file", file=sys.stderr)
        return 1
    if exports:
        print(exports)
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
