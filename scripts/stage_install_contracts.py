#!/usr/bin/env python3
"""Stage and verify the reviewed contract inventory for a source installation."""

from __future__ import annotations

import argparse
import shutil
from pathlib import Path, PurePosixPath

from check_contract_catalog import validate
from shared_contracts import LOCK_NAME, build_lock, load_json, verify_lock

GENERATED_SCHEMA_DIRS = {"actions", "body", "world"}
GENERATED_SCHEMA_FILES = {"eos.manifest.json", "north-http.openapi.json"}


def stage(source: Path, generated: Path, output: Path) -> None:
    pins = load_json(source / LOCK_NAME)
    files = {PurePosixPath(item["path"]) for item in pins["artifacts"]}
    files.update(
        map(PurePosixPath, (LOCK_NAME, "catalog.json", "version-support.toml"))
    )

    output.mkdir()
    for relative in sorted(files):
        if relative.is_absolute() or ".." in relative.parts or not relative.parts:
            raise ValueError(f"invalid contract inventory path: {relative}")
        root = source
        parts = relative.parts
        if (
            parts[0] == "schemas"
            and len(parts) > 1
            and (
                parts[1] in GENERATED_SCHEMA_DIRS
                or relative.name in GENERATED_SCHEMA_FILES
            )
        ):
            root = generated
            input_path = root.joinpath(*parts[1:])
        else:
            input_path = root / relative
        if not input_path.is_file() or not input_path.resolve().is_relative_to(root):
            raise ValueError(
                f"missing or invalid reviewed contract input: {input_path}"
            )
        destination = output / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(input_path, destination)

    assigned = validate(output)
    catalogs = load_json(output / "catalog.json")["catalogs"]
    verify_lock(output, build_lock(output, assigned, catalogs))


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--source", required=True, type=Path)
    parser.add_argument("--generated-schemas", required=True, type=Path)
    parser.add_argument("--output", required=True, type=Path)
    args = parser.parse_args()
    try:
        stage(args.source.resolve(), args.generated_schemas.resolve(), args.output)
    except (OSError, ValueError, KeyError, TypeError) as error:
        parser.exit(1, f"install contracts: {error}\n")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
