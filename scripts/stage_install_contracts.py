#!/usr/bin/env python3
"""Stage and verify the reviewed contract inventory for a source installation."""

from __future__ import annotations

import argparse
import shutil
from pathlib import Path, PurePosixPath

from check_contract_catalog import validate
from shared_contracts import (
    LOCK_NAME,
    build_lock,
    contract_artifact,
    load_json,
    verify_lock,
)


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
        input_path = contract_artifact(source, Path(relative), generated)
        root = generated if input_path.is_relative_to(generated) else source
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
