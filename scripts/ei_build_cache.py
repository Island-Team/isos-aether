#!/usr/bin/env python3
"""Check whether a local EI wheel still matches its build inputs."""
from __future__ import annotations

import hashlib
import os
from pathlib import Path
import subprocess
import sys
try:
  import tomllib
except ImportError:
  import tomli as tomllib

from rust_build_cache import generated_foundation_artifact, output_fingerprint, target_dir

ROOT = Path(__file__).resolve().parents[1]
EI = ROOT / "ei"
FOUNDATION = ROOT / "crates/island-foundation"


def wheel(project: Path) -> Path | None:
  metadata = tomllib.loads((project / "pyproject.toml").read_text())["project"]
  name = metadata["name"].replace("-", "_")
  version = metadata["version"]
  matches = list((project / "dist").glob(f"{name}-{version}-py3-none-linux_*.whl"))
  return matches[0] if len(matches) == 1 else None


def fingerprint() -> str:
  digest = hashlib.sha256()
  python_request = os.environ.get("EI_PYTHON", os.environ.get("EI_PYTHON_VERSION", sys.executable))
  digest.update(python_request.encode())
  digest.update(os.environ.get("ISOS_SYSTEM_PROFILE_JSON", "").encode())
  digest.update(subprocess.check_output(["uv", "--version"]))
  digest.update(subprocess.check_output(["uv", "python", "find", python_request], stderr=subprocess.STDOUT))
  paths = [path for directory in (EI, FOUNDATION, ROOT / "crates/island-node-sdk", ROOT / "scripts/ei", ROOT / "contract/node", ROOT / "contract/proto") for path in directory.rglob("*")
           if path.is_file() and not generated_foundation_artifact(path) and not any(part in {".venv", "dist", "__pycache__", ".pytest_cache", ".ruff_cache", ".mypy_cache", ".import_linter_cache", "ei.egg-info", "build"} for part in path.parts)
           and path.suffix not in {".pyc", ".so"}]
  for path in sorted(paths):
    digest.update(str(path.relative_to(ROOT)).encode() + b"\0")
    digest.update(path.read_bytes() + b"\0")
  return digest.hexdigest()


def main() -> int:
  if len(sys.argv) != 2 or sys.argv[1] not in {"check", "write"}:
    print("usage: ei_build_cache.py check|write", file=sys.stderr)
    return 2
  ei_wheel = wheel(EI)
  foundation_wheel = wheel(FOUNDATION)
  stamp = EI / "dist/.isos-ei-inputs.sha256"
  if ei_wheel is None or foundation_wheel is None:
    return 1
  products = output_fingerprint([ei_wheel, foundation_wheel, target_dir() / "release/libisland_foundation.so", target_dir() / "release/libisland_node_sdk.so"])
  if not products:
    return 1
  value = fingerprint() + "\n" + products
  if sys.argv[1] == "check":
    return 0 if stamp.is_file() and stamp.read_text().strip() == value else 1
  stamp.write_text(value + "\n")
  return 0


if __name__ == "__main__":
  raise SystemExit(main())
