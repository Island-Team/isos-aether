#!/usr/bin/env python3
"""Detect an IsOS build host and bind its selected CPython interpreter."""
from __future__ import annotations

import argparse
import json
import platform
from pathlib import Path
import subprocess
import stat
import sys


def detect(executable: str) -> dict[str, object]:
    path = Path(executable).resolve(strict=True)
    result = subprocess.check_output(
        [str(path), "-I", "-S", "-c",
         "import json, sys; print(json.dumps([sys.implementation.name, *sys.version_info[:2]]))"],
        text=True,
    )
    implementation, major, minor = json.loads(result)
    if implementation != "cpython" or major != 3 or not 10 <= minor <= 14:
        raise ValueError("CPython 3.10-3.14 is required")
    system = platform.system()
    machine = platform.machine()
    architecture = {"amd64": "x86_64", "arm64": "aarch64"}.get(machine, machine)
    if system == "Linux":
        release = platform.freedesktop_os_release()
        distribution = release.get("ID", "")
        version = release.get("VERSION_ID", "")
        os_name = "linux"
        supported = distribution == "ubuntu" and version in {
            f"{year}.{month}" for year in range(22, 27) for month in ("04", "10")
        }
    elif system == "Darwin":
        os_name, distribution, version = "macos", "macos", platform.mac_ver()[0]
        supported = False
    else:
        os_name = distribution = system.lower()
        version = platform.release()
        supported = False
    return {
        "schema_version": "1",
        "os": os_name,
        "distribution": distribution,
        "distribution_version": version,
        "architecture": architecture,
        "python_version": f"{major}.{minor}",
        "python_executable": str(path),
        "supported": supported and architecture in {"x86_64", "aarch64"},
    }


def require_bubblewrap() -> None:
    executable = Path("/usr/bin/bwrap")
    diagnostic = (
        "install a root-managed, non-setuid bubblewrap with --disable-userns "
        "support at /usr/bin/bwrap (Ubuntu 22.04's original package is too old)"
    )
    try:
        mode = executable.stat().st_mode
        if mode & stat.S_ISUID or executable.stat().st_uid != 0:
            raise ValueError(diagnostic)
        help_text = subprocess.check_output(
            [str(executable), "--help"], stderr=subprocess.STDOUT, text=True
        )
        if "--disable-userns" not in help_text:
            raise ValueError(diagnostic)
    except (OSError, subprocess.SubprocessError) as error:
        raise ValueError(diagnostic) from error


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--python", default=sys.executable)
    parser.add_argument("--require-supported", action="store_true")
    parser.add_argument("--require-bubblewrap", action="store_true")
    parser.add_argument("--warn-bubblewrap", action="store_true")
    args = parser.parse_args()
    try:
        profile = detect(args.python)
    except (OSError, ValueError, subprocess.SubprocessError) as error:
        parser.exit(2, f"system profile: {error}\n")
    if args.require_supported and not profile["supported"]:
        parser.exit(
            2,
            f"system profile: unsupported build platform {profile['distribution']} "
            f"{profile['distribution_version']} ({profile['architecture']}); "
            "Ubuntu 22-26 on x86_64 or aarch64 is required (macOS is a placeholder)\n",
        )
    if profile["supported"]:
        try:
            require_bubblewrap()
            profile["bubblewrap_compatible"] = True
        except ValueError as error:
            profile["bubblewrap_compatible"] = False
            if args.require_bubblewrap:
                parser.exit(2, f"system profile: {error}\n")
            if args.warn_bubblewrap:
                print(f"system profile: Mission and package-check sandboxes unavailable: {error}", file=sys.stderr)
    print(json.dumps(profile, sort_keys=True))


if __name__ == "__main__":
    main()
