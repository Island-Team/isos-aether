#!/usr/bin/env python3
"""Seal the installed authoring SDK and verify it before release activation."""

import argparse
import hashlib
import json
from pathlib import Path

INVENTORY = "SDK.json"


def digest(path: Path) -> str:
    with path.open("rb") as source:
        result = hashlib.sha256()
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            result.update(chunk)
        return result.hexdigest()


def files(root: Path) -> dict[str, str]:
    if root.is_symlink() or not root.is_dir():
        raise ValueError("authoring SDK directory is missing or is a symlink")
    result = {}
    for path in sorted(root.rglob("*")):
        if path.is_symlink():
            raise ValueError(f"authoring SDK contains a symlink: {path.relative_to(root)}")
        if path.is_dir():
            continue
        if not path.is_file():
            raise ValueError(f"authoring SDK contains a non-regular file: {path.relative_to(root)}")
        if path != root / INVENTORY:
            result[path.relative_to(root).as_posix()] = digest(path)
    return result


def create(root: Path, version: str, commit: str | None) -> None:
    inventory = {
        "schema_version": 1,
        "product_version": version,
        "source_commit": commit,
        "files": files(root),
    }
    with (root / INVENTORY).open("x", encoding="utf-8") as output:
        output.write(json.dumps(inventory, sort_keys=True, indent=2) + "\n")


def verify(release_root: Path) -> None:
    release = json.loads((release_root / "RELEASE.json").read_bytes())
    if not isinstance(release, dict):
        raise TypeError("product release metadata must be an object")
    root = release_root / "share/isos/sdk"
    expected = release.get("authoring_sdk_sha256")
    if expected is None and not root.exists() and not root.is_symlink():
        return  # Older releases did not include an SDK.
    path = root / INVENTORY
    if root.is_symlink() or path.is_symlink() or not path.is_file() or digest(path) != expected:
        raise ValueError("authoring SDK inventory does not match the product release")
    inventory = json.loads(path.read_bytes())
    if (
        not isinstance(inventory, dict)
        or inventory.get("schema_version") != 1
        or inventory.get("product_version") != release.get("product_version")
        or inventory.get("source_commit") != release.get("source_commit")
    ):
        raise ValueError("authoring SDK product identity does not match the release")
    actual = files(root)
    if not actual or actual != inventory.get("files"):
        raise ValueError("authoring SDK files do not match the release inventory")


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    seal = commands.add_parser("create")
    seal.add_argument("root", type=Path)
    seal.add_argument("--version", required=True)
    seal.add_argument("--commit")
    check = commands.add_parser("verify")
    check.add_argument("release_root", type=Path)
    args = parser.parse_args()
    try:
        if args.command == "create":
            create(args.root, args.version, args.commit or None)
        else:
            verify(args.release_root)
    except (OSError, TypeError, ValueError) as error:
        parser.exit(1, f"authoring SDK: {error}\n")


if __name__ == "__main__":
    main()
