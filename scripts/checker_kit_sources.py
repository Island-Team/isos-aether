#!/usr/bin/env python3
"""Collect exact, authenticated Apt source packages for a checker runtime kit."""

from __future__ import annotations

import argparse
import hashlib
import json
import os
import re
import subprocess
import tempfile
from pathlib import Path

PGP_MESSAGE = "-----BEGIN PGP SIGNED MESSAGE-----"
PGP_SIGNATURE = "-----BEGIN PGP SIGNATURE-----"
PGP_END = "-----END PGP SIGNATURE-----"
FILE_NAME = re.compile(r"[A-Za-z0-9][A-Za-z0-9_.+~\-]*")


def unique_object(pairs: list[tuple[str, object]]) -> dict[str, object]:
    result: dict[str, object] = {}
    for key, value in pairs:
        if key in result:
            raise ValueError(f"duplicate inventory field {key}")
        result[key] = value
    return result


def source_packages(inventory: Path) -> list[tuple[str, str]]:
    value = json.loads(
        inventory.read_text(encoding="utf-8"), object_pairs_hook=unique_object
    )
    packages = value.get("source_packages") if isinstance(value, dict) else None
    if not isinstance(packages, list) or not packages:
        raise ValueError("inventory must declare source_packages")
    sources: dict[str, str] = {}
    for item in packages:
        if not isinstance(item, dict) or set(item) != {"name", "version"}:
            raise ValueError(
                "source package inventory entries need exact name and version"
            )
        name, version = item["name"], item["version"]
        if not isinstance(name, str) or not re.fullmatch(r"[a-z0-9][a-z0-9+.-]+", name):
            raise ValueError(f"invalid Apt source package name {name!r}")
        if not isinstance(version, str) or not re.fullmatch(
            r"(?:[0-9]+:[0-9][A-Za-z0-9:.+~\-]*|[0-9][A-Za-z0-9.+~\-]*)", version
        ):
            raise ValueError(f"invalid Apt source version {version!r} for {name}")
        if name in sources:
            raise ValueError(f"duplicate Apt source package {name}")
        sources[name] = version
    return sorted(sources.items())


def descriptor_fields(descriptor: Path) -> dict[str, list[str]]:
    # Apt authenticates the descriptor against the signed Sources index. Parse
    # its control stanza without changing the stored descriptor bytes.
    lines = descriptor.read_text(encoding="utf-8").splitlines()
    if lines and lines[0] == PGP_MESSAGE:
        try:
            body = lines.index("") + 1
            signature = lines.index(PGP_SIGNATURE, body)
            end = lines.index(PGP_END, signature + 1)
        except ValueError as error:
            raise ValueError(
                f"malformed signature framing in {descriptor.name}"
            ) from error
        if (
            not any(line.startswith("Hash: ") for line in lines[1 : body - 1])
            or not any(line.strip() for line in lines[signature + 1 : end])
            or any(line.strip() for line in lines[end + 1 :])
        ):
            raise ValueError(f"malformed signature framing in {descriptor.name}")
        lines = [line.removeprefix("- ") for line in lines[body:signature]]

    fields: dict[str, list[str]] = {}
    current = ""
    ended = False
    for line in lines:
        if not line.strip():
            ended = bool(fields)
            continue
        if ended:
            raise ValueError(f"unexpected additional stanza in {descriptor.name}")
        if line.startswith((" ", "\t")) and current:
            fields[current].append(line.strip())
            continue
        key, separator, value = line.partition(":")
        current = key.lower()
        if (
            not separator
            or not re.fullmatch(r"[a-z0-9][a-z0-9-]*", current)
            or current in fields
        ):
            raise ValueError(f"invalid or duplicate control field in {descriptor.name}")
        fields[current] = [value.strip()] if value.strip() else []
    return fields


def file_facts(path: Path) -> tuple[int, str]:
    with path.open("rb") as source:
        digest = hashlib.sha256()
        for chunk in iter(lambda: source.read(1048576), b""):
            digest.update(chunk)
        digest = digest.hexdigest()
        return os.fstat(source.fileno()).st_size, digest


def verify_source(directory: Path, name: str, version: str) -> dict:
    files = {file.name: file for file in directory.iterdir()}
    descriptors = [file for file in files.values() if file.suffix == ".dsc"]
    if len(descriptors) != 1 or any(
        file.is_symlink() or not file.is_file() for file in files.values()
    ):
        raise ValueError(
            f"{name}={version} must contain one descriptor and regular files"
        )
    [descriptor] = descriptors
    if not FILE_NAME.fullmatch(descriptor.name):
        raise ValueError(f"invalid source descriptor filename {descriptor.name!r}")
    fields = descriptor_fields(descriptor)
    if fields.get("source") != [name] or fields.get("version") != [version]:
        raise ValueError(
            f"{descriptor.name} does not describe exact source {name}={version}"
        )

    members: dict[str, tuple[int, str]] = {}
    for entry in fields.get("checksums-sha256", []):
        parts = entry.split()
        if len(parts) != 3:
            raise ValueError(f"invalid Checksums-Sha256 row in {descriptor.name}")
        digest, size, filename = parts
        if (
            not re.fullmatch(r"[a-f0-9]{64}", digest)
            or not re.fullmatch(r"[0-9]+", size)
            or not FILE_NAME.fullmatch(filename)
            or filename == descriptor.name
            or filename in members
        ):
            raise ValueError(
                f"invalid or duplicate source member {filename!r} in {descriptor.name}"
            )
        members[filename] = (int(size), digest)
    if not members or set(files) != members.keys() | {descriptor.name}:
        raise ValueError(f"incomplete or extra source members for {name}={version}")

    verified = []
    for filename, path in sorted(files.items()):
        size, digest = file_facts(path)
        if filename in members and members[filename] != (size, digest):
            raise ValueError(f"wrong size or SHA-256 for source member {filename}")
        verified.append(
            {"path": f"{name}/{filename}", "size_bytes": size, "sha256": digest}
        )
    return {
        "name": name,
        "version": version,
        "descriptor": f"{name}/{descriptor.name}",
        "files": verified,
    }


def collect(inventory: Path, output: Path) -> None:
    sources = source_packages(inventory)
    if output.exists() or output.is_symlink():
        raise ValueError("source output directory already exists")
    with tempfile.TemporaryDirectory(
        prefix=".checker-kit-sources-", dir=output.parent
    ) as temporary:
        candidate = Path(temporary) / "sources"
        candidate.mkdir()
        packages = []
        for name, version in sources:
            directory = candidate / name
            directory.mkdir()
            subprocess.run(
                [
                    "apt-get",
                    "-o",
                    "APT::Get::AllowUnauthenticated=false",
                    "-o",
                    "Acquire::AllowInsecureRepositories=false",
                    "-o",
                    "Acquire::AllowDowngradeToInsecureRepositories=false",
                    "source",
                    "--download-only",
                    "--only-source",
                    f"{name}={version}",
                ],
                cwd=directory,
                check=True,
                stdin=subprocess.DEVNULL,
            )
            packages.append(verify_source(directory, name, version))
        manifest = {"schema_version": 1, "source_packages": packages}
        (candidate / "sources.json").write_text(
            json.dumps(manifest, indent=2, sort_keys=True) + "\n", encoding="utf-8"
        )
        if output.exists() or output.is_symlink():
            raise ValueError("source output directory already exists")
        candidate.rename(output)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--inventory", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    try:
        collect(args.inventory, args.output)
    except (ValueError, OSError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"Collect checker kit sources: {error}\n")


if __name__ == "__main__":
    main()
