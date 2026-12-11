#!/usr/bin/env python3
"""Repository completion formatter: EI, Rust, generated docs and link checks."""

from __future__ import annotations

import argparse
import os
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]


def commands(scope: str, check: bool, python: str) -> list[list[str]]:
    result = []
    if scope in {"all", "ei", "docs"}:
        result.append(
            [
                python,
                "-m",
                "ruff",
                "format",
                *(["--check"] if check else []),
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
            ]
        )
    if scope in {"all", "ei"}:
        result.append(
            [
                python,
                "-m",
                "ruff",
                "format",
                *(["--check"] if check else []),
                "ei",
                "crates/island-foundation/python",
                "crates/island-foundation/setup.py",
            ]
        )
        result.append(
            [
                python,
                "-m",
                "ruff",
                "format",
                "--config",
                "ei/pyproject.toml",
                *(["--check"] if check else []),
                "tests/ei",
            ]
        )
    if scope in {"all", "rust"}:
        result.append(["cargo", "fmt", "--all", *(["--", "--check"] if check else [])])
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
                *(["--check"] if check else []),
            ]
        )
    return result


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--check", action="store_true")
    parser.add_argument("--scope", choices=("all", "ei", "rust", "docs"), default="all")
    args = parser.parse_args(argv)
    prepared = ROOT / "ei/.venv/bin/python"
    python = os.environ.get("EI_PYTHON") or (
        str(prepared) if prepared.is_file() else sys.executable
    )
    for command in commands(args.scope, args.check, python):
        outcome = subprocess.run(command, cwd=ROOT, check=False)
        if outcome.returncode:
            return outcome.returncode
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
