#!/usr/bin/env python3
"""Run repository checks by scope and retain their complete output."""

from __future__ import annotations

import argparse
import json
import os
import shlex
import subprocess
import sys
from datetime import datetime, timezone
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
SCOPES = ("docs", "contracts", "ei", "rust", "ui", "installer")
SUITES = ("model-monitor", "camera-control", "robot-motion")


def plan(
    scopes: list[str], suites: list[str], python: str
) -> list[tuple[Path, list[str]]]:
    """Build an ordered plan without executing tools or changing files."""
    steps: list[tuple[Path, list[str]]] = []

    def add(*command: str, cwd: Path = ROOT) -> None:
        item = (cwd, list(command))
        if item not in steps:
            steps.append(item)

    for scope in scopes:
        if scope == "docs":
            add(python, "scripts/format.py", "--scope", "docs", "--check")
            add(python, "crates/isos-server/tools/check_isos_docs.py")
            for fixture in (
                "test_format_docs.py",
                "test_check.py",
                "test_doc_topics.py",
                "test_doc_links.py",
            ):
                add(python, "-m", "unittest", "discover", "-s", "tests", "-p", fixture)
            for fixture in (
                "tests/fixtures/r03_admission_revision/check_cases.py",
                "tests/fixtures/browser_results/check.py",
                "tests/rust/isos/fixtures/reader_features/check_docs.py",
                "tests/rust/isos/fixtures/control_grants/check_cases.py",
                "tests/fixtures/jsonl_events/check_events.py",
                "tests/eos/test_doc_links.py",
            ):
                add(python, fixture)
            add("git", "diff", "--check")
        elif scope == "contracts":
            add(python, "scripts/check_contract_catalog.py")
            for script in (
                "generate_transport_contracts.py",
                "generate_eos_contracts.py",
                "ei/generate_eos_proto.py",
                "generate_north_http_openapi.py",
            ):
                add(python, "scripts/" + script, "--check")
            add(python, "scripts/ei/check_northbound_schemas.py")
            add("node", "scripts/generate_client_contracts.mjs", "--check")
        elif scope == "ei":
            add(python, "scripts/format.py", "--scope", "ei", "--check")
            add(
                python,
                "-m",
                "ruff",
                "check",
                "--config",
                "pyproject.toml",
                ".",
                "../tests/ei",
                cwd=ROOT / "ei",
            )
            add(
                python,
                "-m",
                "ruff",
                "check",
                "crates/island-foundation/python",
                "crates/island-foundation/setup.py",
            )
            add(python, "-m", "pyright", "crates/island-foundation/python")
            add(python, "-m", "pyright", cwd=ROOT / "ei")
            add(
                str(Path(python).parent / "lint-imports"),
                "--cache-dir",
                "../data/cache/tools/import-linter-ei",
                cwd=ROOT / "ei",
            )
            add(python, "-m", "pytest", "-q", "tests/ei")
        elif scope == "rust":
            add("bash", "tests/test_rust_workspace.sh")
        elif scope == "ui":
            # build includes typecheck, both browser bundles and the TUI.
            add("npm", "test", cwd=ROOT / "ui")
            add("npm", "run", "build", cwd=ROOT / "ui")
        elif scope == "installer":
            for fixture in (
                "test_public_snapshot.py",
                "test_public_snapshot_policy.py",
                "test_product_release.py",
            ):
                add(python, "-m", "unittest", "discover", "-s", "tests", "-p", fixture)
            add(
                python,
                "-m",
                "unittest",
                "tests/rust/isos/test_product_installer.py",
                "-q",
            )
    for suite in suites:
        if suite == "model-monitor":
            add(
                python,
                "-m",
                "pytest",
                "tests/ei/ei/test_model_inference.py",
                "tests/ei/ei/test_model_monitor.py",
                "tests/ei/ei/test_builtin_discovery.py",
                "-q",
            )
            add("cargo", "test", "-p", "isos-builtin-nodes")
        elif suite == "camera-control":
            add(
                python,
                "-m",
                "unittest",
                "discover",
                "-s",
                "tests",
                "-p",
                "test_robot_graph.py",
            )
            add("npm", "test", cwd=ROOT / "ui")
            add(
                "cargo",
                "test",
                "-p",
                "eos-owner",
                "--lib",
                "explicit_route_executes_carrier_service_and_stop_fences_it",
            )
        elif suite == "robot-motion":
            add(
                python,
                "-m",
                "pytest",
                "tests/ei/ei/test_bridge_execute.py",
                "tests/ei/ei/test_mission_cutover.py",
                "tests/ei/ei/test_python_cell.py",
                "tests/ei/ei/test_system2.py",
                "tests/test_robot_graph.py",
                "-q",
            )
    return steps


def run(steps: list[tuple[Path, list[str]]], output: Path) -> int:
    """Stop at the first failure; retain commands, exit status and child output."""
    output.mkdir(parents=True, exist_ok=False)
    environment = os.environ.copy()
    roots = [
        str(ROOT / "crates/island-foundation/python"),
        str(ROOT),
        str(ROOT / "ei"),
        str(ROOT / "ei/package"),
    ]
    if environment.get("PYTHONPATH"):
        roots.append(environment["PYTHONPATH"])
    environment["PYTHONPATH"] = os.pathsep.join(roots)
    records = []
    print(f"Logs: {output}", flush=True)
    for index, (cwd, command) in enumerate(steps, 1):
        label = shlex.join(command)
        print(f"[{index}/{len(steps)}] {label}", flush=True)
        record = {"cwd": str(cwd), "command": command, "log": f"{index:02d}.log"}
        with (output / record["log"]).open("w") as log:
            try:
                result = subprocess.run(
                    command,
                    cwd=cwd,
                    env=environment,
                    stdout=log,
                    stderr=subprocess.STDOUT,
                    check=False,
                )
                code = result.returncode
            except OSError as error:
                log.write(str(error) + "\n")
                code = 127
        record["returncode"] = code
        records.append(record)
        (output / "commands.json").write_text(json.dumps(records, indent=2) + "\n")
        if code:
            print(f"Failed ({code}): {output / record['log']}", file=sys.stderr)
            return code if code > 0 else 128 - code
    print("Checks passed.")
    return 0


def main(argv: list[str] | None = None) -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--scope", action="append", choices=("all", *SCOPES), default=[]
    )
    parser.add_argument("--suite", action="append", choices=SUITES, default=[])
    parser.add_argument(
        "--list", action="store_true", help="show commands without running them"
    )
    parser.add_argument(
        "--format",
        action="store_true",
        help="format selected docs/EI/Rust scopes before checking",
    )
    parser.add_argument(
        "--output", type=Path, help="new evidence directory; relative to the repository"
    )
    args = parser.parse_args(argv)
    scopes = list(dict.fromkeys(args.scope))
    if "all" in scopes or not (scopes or args.suite):
        scopes = list(SCOPES)
    prepared = ROOT / "ei/.venv/bin/python"
    python = os.environ.get("EI_PYTHON") or (
        str(prepared) if prepared.is_file() else sys.executable
    )
    # Keep a caller-provided interpreter usable after changing working directory.
    if os.sep in python:
        python = str(Path(python).absolute())
    steps = plan(scopes, list(dict.fromkeys(args.suite)), python)
    if args.format:
        formatting = []
        for scope in scopes:
            if scope in {"docs", "ei", "rust"}:
                formatting.append(
                    (ROOT, [python, "scripts/format.py", "--scope", scope])
                )
        if not formatting:
            parser.error("--format needs a docs, ei or rust scope")
        steps = formatting + steps
    if args.list:
        for cwd, command in steps:
            print(f"{cwd.relative_to(ROOT) or '.'}: {shlex.join(command)}")
        return 0
    output = args.output or Path("data/test") / (
        datetime.now(timezone.utc).strftime("%Y%m%dT%H%M%SZ") + f"-checks-{os.getpid()}"
    )
    if not output.is_absolute():
        output = ROOT / output
    try:
        return run(steps, output)
    except FileExistsError:
        parser.error(f"evidence directory already exists: {output}")


if __name__ == "__main__":
    raise SystemExit(main())
