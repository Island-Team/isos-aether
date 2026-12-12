#!/usr/bin/env python3
"""Format repository source and refresh generated documentation."""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCOPES = ("all", "docs", "ei", "rust", "python", "ui", "native")
PYTHON_TOOLS = (
    "scripts/format.py",
    "scripts/check.py",
    "tests/test_check.py",
    "scripts/check_public_snapshot.py",
    "scripts/public_snapshot_policy.py",
    "scripts/verify_product_release.py",
    "tests/test_public_snapshot.py",
    "tests/test_public_snapshot_policy.py",
    "tests/test_product_release.py",
    "scripts/format_docs.py",
    "scripts/doc_topics.py",
    "scripts/check_doc_links.py",
    "tests/test_doc_topics.py",
    "tests/test_doc_links.py",
    "scripts/update_doc_navigation.py",
    "tests/test_format_docs.py",
    "crates/isos-server/tools/check_isos_docs.py",
)
NATIVE_EXTENSIONS = {".c", ".cc", ".cpp", ".cxx", ".h", ".hh", ".hpp", ".hxx"}
UI_EXTENSIONS = {".js", ".mjs", ".cjs", ".jsx", ".ts", ".tsx", ".html", ".css", ".scss"}


def tracked_sources() -> list[Path]:
    """Select files from the index without including private or generated trees."""
    index = subprocess.run(
        ["git", "ls-files", "-z"],
        cwd=ROOT,
        check=True,
        stdout=subprocess.PIPE,
    ).stdout
    return [
        Path(os.fsdecode(name))
        for name in index.split(b"\0")
        if name and (ROOT / os.fsdecode(name)).is_file()
    ]


def commands(scope: str, check: bool, python: str) -> list[list[str]]:
    result = []
    check_flag = ["--check"] if check else []
    ruff = [python, "-m", "ruff", "format", *check_flag]
    sources = tracked_sources() if scope in {"all", "python", "ui", "native"} else []
    if scope in {"ei", "docs"}:
        result.append([*ruff, *PYTHON_TOOLS])
    if scope in {"all", "python"}:
        standalone = [
            str(path)
            for path in sources
            if path.suffix == ".py"
            and path.parts[0] != "ei"
            and path.parts[:2] != ("tests", "ei")
        ]
        result.append([*ruff, "--force-exclude", "--", *standalone])
    if scope in {"all", "ei", "python"}:
        result.append([*ruff, "ei"])
        result.append([*ruff, "--config", "ei/pyproject.toml", "tests/ei"])
        if scope == "ei":
            result.append(
                [
                    *ruff,
                    "crates/island-foundation/python",
                    "crates/island-foundation/setup.py",
                ]
            )
    if scope in {"all", "rust"}:
        result.append(["cargo", "fmt", "--all", *(["--", "--check"] if check else [])])
    if scope in {"all", "ui"}:
        web = [
            str(path)
            for path in sources
            if path.suffix in UI_EXTENSIONS and path.parts[0] != "contract"
        ]
        result.append(
            [
                "node",
                "ui/node_modules/prettier/bin/prettier.cjs",
                "--config",
                "ui/.prettierrc.json",
                "--check" if check else "--write",
                "--",
                *web,
            ]
        )
    if scope in {"all", "native"}:
        # The contract lock pins published headers byte for byte. EI mirrors the
        # v1 ABI header and its build checks that the two copies match exactly.
        native = [
            str(path)
            for path in sources
            if path.suffix in NATIVE_EXTENSIONS
            and path.parts[0] != "contract"
            and path != Path("ei/native/isos_node_v1.h")
        ]
        cmake = [
            str(path)
            for path in sources
            if path.name == "CMakeLists.txt" or path.suffix == ".cmake"
        ]
        result.append(
            [
                "clang-format",
                *(["--dry-run", "--Werror"] if check else ["-i"]),
                "--",
                *native,
            ]
        )
        result.append(
            [
                "cmake-format",
                "--config-files",
                ".cmake-format.json",
                "--check" if check else "--in-place",
                "--",
                *cmake,
            ]
        )
    # Contract locks are reviewed source. Completion verifies freshness but never
    # rewrites the lock or generated wire definitions implicitly.
    if scope in {"all", "ei", "rust"}:
        result.extend(
            [
                [python, str(ROOT / "scripts/check_contract_catalog.py")],
                [
                    python,
                    str(ROOT / "scripts/generate_transport_contracts.py"),
                    "--check",
                ],
            ]
        )
    if scope in {"all", "ei"}:
        result.append([python, str(ROOT / "scripts/ei/check_northbound_schemas.py")])
    # Tables/navigation are derived from nodes, so EI formatting includes docs.
    if scope in {"all", "ei", "docs"}:
        result.append(
            [
                python,
                str(ROOT / "scripts/format_docs.py"),
                *check_flag,
            ]
        )
    return result


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--scope", choices=SCOPES, default="all")
    args = parser.parse_args(argv)
    prepared = ROOT / "ei/.venv/bin/python"
    python = os.environ.get("EI_PYTHON") or (
        str(prepared) if prepared.is_file() else sys.executable
    )
    for command in commands(args.scope, args.check, python):
        try:
            outcome = subprocess.run(command, cwd=ROOT, check=False)
        except FileNotFoundError:
            print(f"Formatter executable not found: {command[0]}", file=sys.stderr)
            return 127
        if outcome.returncode:
            return outcome.returncode
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
