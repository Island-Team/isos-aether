#!/usr/bin/env python3
"""Bind an installed IsOS build to a runtime kit and its source companion."""

from __future__ import annotations

import argparse
import gzip
import hashlib
import json
import os
import re
import stat
import tarfile
import tempfile
from pathlib import Path, PurePosixPath

MAX_RUNTIME_BYTES = 64 * 1024 * 1024
MAX_COMPANION_BYTES = 512 * 1024 * 1024
SHA256 = re.compile(r"[0-9a-f]{64}")


def index_record(path: Path, relative: str) -> tuple[dict, dict]:
    data = path.read_bytes()
    record = {
        "path": relative,
        "size_bytes": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
    }
    return json.loads(data), record


def file_record(path: Path, relative: str) -> dict:
    with path.open("rb") as source:
        digest = hashlib.sha256()
        for chunk in iter(lambda: source.read(1048576), b""):
            digest.update(chunk)
        digest = digest.hexdigest()
    return {"path": relative, "size_bytes": path.stat().st_size, "sha256": digest}


def inventory_records(records: list[dict]) -> dict[str, dict]:
    selected = {}
    for record in records:
        path = record["path"]
        relative = PurePosixPath(path)
        if (
            not relative.parts
            or relative.is_absolute()
            or ".." in relative.parts
            or path != relative.as_posix()
            or path in selected
            or type(record["size_bytes"]) is not int
            or record["size_bytes"] < 0
            or not SHA256.fullmatch(record["sha256"])
        ):
            raise ValueError(f"invalid or repeated asset record {path!r}")
        selected[path] = record
    return selected


def archive(
    destination: Path, assets: dict[str, tuple[Path, dict]], limit: int
) -> None:
    if not assets or sum(record["size_bytes"] for _, record in assets.values()) > limit:
        raise ValueError(
            f"asset inventory is empty or exceeds archive limit for {destination.name}"
        )
    directories = {
        folder.as_posix()
        for name in assets
        for folder in PurePosixPath(name).parents
        if folder.parts
    }
    if directories & assets.keys():
        raise ValueError("an archive path is both a file and a directory")
    with (
        destination.open("xb") as output,
        gzip.GzipFile(filename="", mode="wb", fileobj=output, mtime=0) as compressed,
        tarfile.open(fileobj=compressed, mode="w", format=tarfile.USTAR_FORMAT) as tar,
    ):
        for name in sorted(directories):
            header = tarfile.TarInfo(name)
            header.mode = 0o755
            header.type = tarfile.DIRTYPE
            tar.addfile(header)
        for name, (path, record) in sorted(assets.items()):
            header = tarfile.TarInfo(name)
            header.mode = 0o644
            header.size = record["size_bytes"]
            fd = os.open(path, os.O_RDONLY | os.O_NOFOLLOW | os.O_NONBLOCK)
            with os.fdopen(fd, "rb") as source, tempfile.TemporaryFile() as snapshot:
                if not stat.S_ISREG(os.fstat(source.fileno()).st_mode):
                    raise ValueError(f"not a regular file: {path}")
                digest = hashlib.sha256()
                remaining = header.size
                while remaining and (block := source.read(min(remaining, 128 * 1024))):
                    snapshot.write(block)
                    digest.update(block)
                    remaining -= len(block)
                if (
                    remaining
                    or source.read(1)
                    or digest.hexdigest() != record["sha256"]
                ):
                    raise ValueError(f"asset bytes changed: {path}")
                snapshot.seek(0)
                tar.addfile(header, snapshot)


def runtime_members(paths: set[str]) -> tuple[str, str]:
    interpreters = {path for path in paths if re.fullmatch(r"bin/python3\.1[0-4]", path)}
    if len(interpreters) != 1:
        raise ValueError("checker kit requires exactly one CPython 3.10–3.14 interpreter")
    interpreter = interpreters.pop()
    library = f"lib/python3{interpreter.rsplit('.', 1)[1]}.zip"
    if not {interpreter, library, "lib/loader.so"} <= paths:
        raise ValueError("incomplete checker kit runtime inventory")
    return interpreter, library


def seal(
    release_path: Path, runtime: Path, inventory_path: Path, sources: Path, output: Path
) -> None:
    release = json.loads(release_path.read_bytes())
    inventory, inventory_record = index_record(inventory_path, "runtime-inventory.json")
    sources_path = sources / "sources.json"
    source_index, source_record = index_record(sources_path, "sources/sources.json")
    commit = release["source_commit"]
    arch = release["architecture"]
    version = release["product_version"]
    if (
        release["schema_version"] != "1"
        or release["os"] != "linux"
        or arch not in ("x86_64", "aarch64")
        or not re.fullmatch(r"[0-9a-f]{40}", commit)
        or not re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version)
        or inventory["schema_version"] != 1
        or inventory["source_commit"] != commit
        or inventory["architecture"] != arch
        or source_index["schema_version"] != 1
    ):
        raise ValueError("installed release and checker kit build identity differ")

    expected = [
        (entry["name"], entry["version"]) for entry in inventory["source_packages"]
    ]
    received = [
        (entry["name"], entry["version"]) for entry in source_index["source_packages"]
    ]
    if (
        not expected
        or len({name for name, _ in expected}) != len(expected)
        or sorted(expected) != sorted(received)
    ):
        raise ValueError(
            "source companion does not cover the exact runtime source packages"
        )

    runtime_files = inventory_records(inventory["runtime_files"])
    runtime_members(set(runtime_files))
    runtime_assets = {
        f"runtime/{name}": (runtime / name, record)
        for name, record in runtime_files.items()
    }
    notices = inventory_records(inventory["notices"])
    if not notices or any(not name.startswith("notices/") for name in notices):
        raise ValueError("missing or misplaced checker kit notices")
    source_assets = {
        name: (inventory_path.parent / name, record) for name, record in notices.items()
    }
    for entry in source_index["source_packages"]:
        records = inventory_records(entry["files"])
        if entry["descriptor"] not in records or any(
            not name.startswith(entry["name"] + "/") for name in records
        ):
            raise ValueError(f"source inventory paths differ from {entry['name']}")
        source_assets.update(
            {
                f"sources/{name}": (sources / name, record)
                for name, record in records.items()
            }
        )
    source_assets["runtime-inventory.json"] = (inventory_path, inventory_record)
    source_assets["sources/sources.json"] = (sources_path, source_record)

    stem = f"isos-checker-kit-{version}-linux-{arch}"
    if output.exists() or output.is_symlink():
        raise ValueError(f"output already exists: {output}")
    with tempfile.TemporaryDirectory(dir=output.parent) as stage:
        sealed = Path(stage) / "sealed"
        sealed.mkdir()
        assets = {}
        for role, name, files, limit in [
            ("runtime", f"{stem}.tar.gz", runtime_assets, MAX_RUNTIME_BYTES),
            ("sources", f"{stem}-sources.tar.gz", source_assets, MAX_COMPANION_BYTES),
        ]:
            path = sealed / name
            archive(path, files, limit)
            record = file_record(path, name)
            assets[role] = record
            path.with_name(name + ".sha256").write_text(
                f"{record['sha256']}  {name}\n", encoding="ascii"
            )
        provenance = {
            "schema_version": 1,
            "product_version": version,
            "architecture": arch,
            "source_commit": commit,
            "assets": assets,
            "source_packages": inventory["source_packages"],
        }
        (sealed / f"{stem}-provenance.json").write_text(
            json.dumps(provenance, indent=2, sort_keys=True) + "\n", encoding="utf-8"
        )
        sealed.rename(output)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    for name in ("release", "runtime", "inventory", "sources", "output"):
        parser.add_argument(f"--{name}", type=Path, required=True)
    args = parser.parse_args()
    try:
        seal(args.release, args.runtime, args.inventory, args.sources, args.output)
    except (KeyError, OSError, TypeError, ValueError, tarfile.TarError) as error:
        parser.exit(1, f"seal checker kit: {error}\n")


if __name__ == "__main__":
    main()
