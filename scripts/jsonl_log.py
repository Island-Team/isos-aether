#!/usr/bin/env python3
"""CLI adapter for shared native diagnostics; never implements a second writer."""

from __future__ import annotations

import argparse
import json
import os
import sys
from pathlib import Path
from typing import Any

if __package__:
    from .log_directory import settings
else:
    from log_directory import settings

ROOT = Path(__file__).resolve().parents[1]


def configure_foundation_import(root: Path = ROOT) -> None:
    """Select this source checkout's or staged product's declared dependency."""
    package_root = (
        root / "crates/island-foundation/python"
        if (root / "Cargo.toml").is_file()
        else root / "ei/pkg"
    )
    if not (package_root / "isos_foundation").is_dir():
        raise ImportError(
            "declared isos-foundation package is missing; build or install the platform dependency"
        )
    sys.path.insert(0, str(package_root))


def logging_options(root: Path = ROOT, *, installer: bool = False) -> dict[str, Any]:
    """Resolve the script's declared logging inputs; native code validates policy."""
    values = settings(root, installer=installer).get("logging", {})
    if not isinstance(values, dict):
        raise TypeError("logging must be a table")
    resolved = {}
    for key, default in (
        ("level", "info"),
        ("detail", "standard"),
        ("flow_interval_ms", 1000),
        ("max_bytes", 8388608),
        ("backups", 5),
    ):
        value = os.environ.get("ISOS_LOG_" + key.upper(), values.get(key, default))
        if isinstance(default, int):
            if isinstance(value, str):
                value = int(value)
            if type(value) is not int:
                raise TypeError(f"logging.{key} must be an integer")
        elif not isinstance(value, str):
            raise TypeError(f"logging.{key} must be a string")
        resolved[key] = value
    return {
        "policy": {
            key: resolved[key] for key in ("level", "detail", "flow_interval_ms")
        },
        "max_bytes": resolved["max_bytes"],
        "backups": resolved["backups"],
    }


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("path", type=Path)
    parser.add_argument("level", choices=("trace", "debug", "info", "warn", "error"))
    parser.add_argument("source")
    parser.add_argument("message", nargs="?")
    parser.add_argument("--stdin", action="store_true")
    parser.add_argument(
        "--stdin-prefix",
        help="record each stdin line as a diagnostic message with this prefix",
    )
    parser.add_argument("--installer", action="store_true")
    parser.add_argument("--event-code")
    parser.add_argument("--run-id")
    parser.add_argument("--correlation-id")
    parser.add_argument("--node-path")
    parser.add_argument("--fields", type=json.loads, default={})
    args = parser.parse_args()
    if args.stdin == (args.message is not None):
        parser.error("provide a message or --stdin")
    if args.stdin_prefix is not None and not args.stdin:
        parser.error("--stdin-prefix requires --stdin")
    detail_stream = args.stdin and args.stdin_prefix is None
    if not isinstance(args.fields, dict):
        parser.error("--fields must be a JSON object")
    failure = None
    write = None
    try:
        if not args.path.is_absolute() or args.path.suffix != ".jsonl":
            raise ValueError("log path must be an absolute .jsonl path")
        options = logging_options(installer=args.installer)
        configure_foundation_import()
        from isos_foundation.logging import append_event

        write = append_event
    except (ImportError, RuntimeError, OSError, ValueError, TypeError) as error:
        failure = error
    event = {
        "level": args.level,
        "source": args.source,
        "event_code": args.event_code
        or ("process_output" if detail_stream else "diagnostic_message"),
        **{
            key: value
            for key, value in (
                ("run_id", args.run_id),
                ("correlation_id", args.correlation_id),
                ("node_path", args.node_path),
            )
            if value is not None
        },
        "fields": args.fields,
    }
    if detail_stream:
        event["fields"] = {**args.fields, "log_kind": "detail"}
    messages = sys.stdin if args.stdin else [args.message]
    for message in messages:
        log_message = (args.stdin_prefix or "") + message.rstrip("\r\n")
        if write is not None and log_message:
            try:
                write(
                    args.path.parent,
                    args.path.stem,
                    {**event, "message": log_message},
                    **options,
                )
            except (RuntimeError, OSError, ValueError, TypeError) as error:
                failure = error
                write = None
        if args.stdin:
            # A pre-build dependency or sink failure never truncates build output.
            sys.stdout.write(message)
            sys.stdout.flush()
    if failure is not None:
        print(f"diagnostics unavailable: {failure}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
