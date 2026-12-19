#!/usr/bin/env python3
"""Verify both sealed checker kits against the installed qualification runs."""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import re
import shlex
import shutil
import tarfile
import tempfile
import zipfile
from pathlib import Path, PurePosixPath
from typing import BinaryIO

from checker_kit_sources import unique_object, verify_source
from seal_checker_kit import (
    MAX_COMPANION_BYTES,
    MAX_RUNTIME_BYTES,
    SHA256,
    file_record,
    inventory_records,
    runtime_members,
)

MAX_METADATA_BYTES = 4 * 1024 * 1024
ELF_MACHINES = {"x86_64": 62, "aarch64": 183}
OWNERS = {"ei", "eos-primary"}


def stream_sha256(stream: BinaryIO, prefix: bytes = b"") -> str:
    digest = hashlib.sha256(prefix)
    for chunk in iter(lambda: stream.read(1048576), b""):
        digest.update(chunk)
    return digest.hexdigest()


def require(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def regular(path: Path) -> Path:
    require(path.is_file() and not path.is_symlink(), f"expected regular file: {path}")
    return path


def directory(path: Path) -> Path:
    require(path.is_dir() and not path.is_symlink(), f"expected directory: {path}")
    return path


def metadata(path: Path, limit: int = MAX_METADATA_BYTES) -> bytes:
    with regular(path).open("rb") as stream:
        data = stream.read(limit + 1)
    require(len(data) <= limit, f"oversized metadata: {path.name}")
    return data


def decode(data: bytes) -> dict:
    result = json.loads(data, object_pairs_hook=unique_object)
    require(isinstance(result, dict), "expected a JSON object")
    return result


def read(path: Path) -> dict:
    return decode(metadata(path))


def facts(records: list[dict], prefix: str = "") -> dict[str, tuple[int, str]]:
    return {
        prefix + name: (record["size_bytes"], record["sha256"])
        for name, record in inventory_records(records).items()
    }


def safe_path(name: str) -> PurePosixPath:
    relative = PurePosixPath(name)
    require(
        bool(relative.parts)
        and not relative.is_absolute()
        and ".." not in relative.parts
        and relative.as_posix() == name,
        f"invalid archive member path {name!r}",
    )
    return relative


def elf_digest(stream: BinaryIO, arch: str, name: str) -> str:
    header = stream.read(20)
    require(
        len(header) == 20
        and header.startswith(b"\x7fELF\x02\x01\x01")
        and int.from_bytes(header[18:20], "little") == ELF_MACHINES[arch],
        f"ELF architecture differs from {arch}: {name}",
    )
    return stream_sha256(stream, header)


def inspect_archive(
    path: Path,
    limit: int,
    capture: dict[str, int],
    source_stage: Path | None = None,
    runtime_arch: str | None = None,
) -> tuple[dict[str, tuple[int, str]], dict[str, bytes]]:
    entries = {}
    contents = {}
    names = set()
    expanded = 0
    with tarfile.open(regular(path), "r|gz") as archive:
        for member in archive:
            relative = safe_path(member.name)
            require(relative not in names, f"duplicate archive member {member.name}")
            names.add(relative)
            require(len(names) <= 8192, f"too many members in {path.name}")
            if member.isdir():
                continue
            expanded += member.size
            require(
                member.isfile() and member.size >= 0 and expanded <= limit,
                f"invalid or oversized archive member {member.name}",
            )
            stream = archive.extractfile(member)
            require(stream is not None, f"unreadable archive member {member.name}")
            assert stream is not None
            with stream:
                if member.name in capture:
                    require(
                        member.size <= capture[member.name],
                        f"oversized metadata member {member.name}",
                    )
                    data = stream.read()
                    contents[member.name] = data
                    digest = hashlib.sha256(data).hexdigest()
                elif runtime_arch is not None and (member.name == "runtime/lib/loader.so"
                    or re.fullmatch(r"runtime/bin/python3\.1[0-4]", member.name)):
                    digest = elf_digest(stream, runtime_arch, member.name)
                elif source_stage is not None and relative.parts[0] == "sources":
                    require(len(relative.parts) == 3, f"invalid source path {relative}")
                    destination = source_stage.joinpath(*relative.parts)
                    destination.parent.mkdir(parents=True, exist_ok=True)
                    with destination.open("xb") as sink:
                        shutil.copyfileobj(stream, sink)
                    digest = file_record(destination, member.name)["sha256"]
                else:
                    digest = stream_sha256(stream)
            entries[member.name] = (member.size, digest)
    expected_dirs = {
        parent
        for name in entries
        for parent in PurePosixPath(name).parents
        if parent.parts
    }
    require(
        names == {PurePosixPath(name) for name in entries} | expected_dirs,
        f"unexpected directory in {path.name}",
    )
    require(contents.keys() == capture.keys(), f"missing metadata in {path.name}")
    return entries, contents


def verify_runtime(path: Path, inventory: dict, arch: str) -> dict[str, str]:
    interpreter, library = runtime_members(set(inventory_records(inventory["runtime_files"])))
    library = f"runtime/{library}"
    files, metadata_files = inspect_archive(
        path,
        MAX_RUNTIME_BYTES,
        {library: MAX_RUNTIME_BYTES},
        runtime_arch=arch,
    )
    expected_runtime = facts(inventory["runtime_files"], "runtime/")
    require(
        {f"runtime/{interpreter}", "runtime/lib/loader.so", library}
        <= files.keys()
        and files == expected_runtime,
        "checker kit bytes differ from the runtime inventory",
    )
    expected_stdlib = facts(inventory["stdlib_entries"])
    actual = {}
    with zipfile.ZipFile(
        io.BytesIO(metadata_files[library])
    ) as archive:
        for entry in archive.infolist():
            safe_path(entry.filename)
            expected = expected_stdlib.get(entry.filename)
            require(
                expected is not None
                and entry.filename not in actual
                and entry.filename.endswith(".py")
                and entry.compress_type == zipfile.ZIP_STORED
                and entry.file_size == expected[0],
                f"unexpected stdlib ZIP member {entry.filename}",
            )
            with archive.open(entry) as stream:
                actual[entry.filename] = (
                    entry.file_size,
                    stream_sha256(stream),
                )
    require(
        bool(actual) and actual == expected_stdlib,
        "stdlib ZIP differs from its inventory",
    )
    return {
        name.removeprefix("runtime/"): digest for name, (_, digest) in files.items()
    }


def verify_companion(path: Path, provenance: dict) -> dict:
    with tempfile.TemporaryDirectory(prefix="checker-kit-source-proof-") as staging:
        files, captured = inspect_archive(
            path,
            MAX_COMPANION_BYTES,
            {
                "runtime-inventory.json": MAX_METADATA_BYTES,
                "sources/sources.json": MAX_METADATA_BYTES,
            },
            Path(staging),
        )
        inventory = decode(captured["runtime-inventory.json"])
        require(
            inventory["schema_version"] == 1
            and all(
                inventory[key] == provenance[key]
                for key in ("source_commit", "architecture", "source_packages")
            ),
            "runtime inventory identity differs from sealed provenance",
        )
        source_index = decode(captured["sources/sources.json"])
        require(source_index["schema_version"] == 1, "invalid source companion schema")
        notices = facts(inventory["notices"])
        require(
            bool(notices) and all(name.startswith("notices/") for name in notices),
            "missing or misplaced companion notices",
        )
        expected = notices.copy()
        components = []
        seen = set()
        for record in source_index["source_packages"]:
            name, version = record["name"], record["version"]
            require(
                bool(re.fullmatch(r"[a-z0-9][a-z0-9+.-]+", name)) and name not in seen,
                f"invalid or duplicate source package {name!r}",
            )
            seen.add(name)
            actual = verify_source(Path(staging) / "sources" / name, name, version)
            require(record == actual, f"source inventory differs for {name}")
            expected.update(facts(actual["files"], "sources/"))
            components.append({"name": name, "version": version})
        require(
            bool(components) and components == provenance["source_packages"],
            "source companion package versions differ from provenance",
        )
        expected.update(
            {
                name: (len(data), hashlib.sha256(data).hexdigest())
                for name, data in captured.items()
            }
        )
        require(files == expected, "source companion members differ from its inventory")
    return inventory


def bytes_record(name: str, data: bytes) -> dict:
    return {
        "path": name,
        "size_bytes": len(data),
        "sha256": hashlib.sha256(data).hexdigest(),
    }


def checksum(path: Path, asset: dict) -> dict:
    data = metadata(path, 1024)
    expected = f"{asset['sha256']}  {asset['path']}"
    require(
        data.decode("ascii").rstrip("\n") == expected,
        f"checksum does not name the exact verified asset: {path.name}",
    )
    return bytes_record(path.name, data)


def product_identity(path: Path, identity: dict) -> tuple[dict, str]:
    selected = {}
    with tarfile.open(regular(path), "r|gz") as archive:
        for member in archive:
            if member.name not in {"RELEASE.json", "libexec/isos"}:
                continue
            require(
                member.isfile() and member.name not in selected,
                f"invalid product archive member {member.name}",
            )
            stream = archive.extractfile(member)
            assert stream is not None
            with stream:
                if member.name == "RELEASE.json":
                    require(
                        member.size <= MAX_METADATA_BYTES,
                        "oversized product release metadata",
                    )
                    selected[member.name] = decode(stream.read())
                else:
                    selected[member.name] = elf_digest(
                        stream, identity["architecture"], member.name
                    )
    release = selected["RELEASE.json"]
    require(
        release["schema_version"] == "1"
        and release["os"] == "linux"
        and all(release[key] == expected for key, expected in identity.items()),
        "archived product release identity differs from selected build",
    )
    return release, selected["libexec/isos"]


def verify_run(lane: Path, manager_sha: str) -> dict:
    running = read(lane / "running.json")
    receipt = read(lane / "owner-run.json")
    stop = read(lane / "stop.json")
    stopped = read(lane / "stopped.json")
    terminal = stop["terminal"]
    processes = terminal["processes"]
    require(
        running["state"] == "running"
        and running["manager"]["mode"] == "product"
        and running["manager"]["executable_sha256"] == manager_sha,
        "qualification did not use the archived product manager",
    )
    require(
        bool(receipt["run_id"])
        and SHA256.fullmatch(receipt["revision"]) is not None
        and running["run_id"] == receipt["run_id"] == terminal["run_id"]
        and running["active_revision"] == receipt["revision"]
        and running["core_sessions"] == receipt["core_sessions"]
        and all(receipt["core_sessions"].get(owner) for owner in OWNERS),
        "qualification owner receipt does not identify the selected run",
    )
    require(
        terminal["outcome"] == "confirmed"
        and len(processes) == len(OWNERS)
        and {(process["id"], process["outcome"]) for process in processes}
        == {(owner, "confirmed") for owner in OWNERS}
        and set(stop["stopped"]) == OWNERS
        and stopped["state"] == "stopped"
        and stopped["terminal"] == terminal,
        "qualification does not confirm Stop for both owners",
    )
    return receipt


def verify_trace(path: Path, kit: dict, revision: str, pin: str) -> None:
    lines = metadata(path, 16 * 1024 * 1024).decode("utf-8").splitlines()
    commands = [
        shlex.split(line.removeprefix("$ isos "))
        for line in lines
        if line.startswith("$ isos ")
    ]
    imports = [
        args for args in commands if args[:2] == ["pkg", "prepare-checker-runtime"]
    ]
    require(len(imports) == 1, "qualification must record one sealed kit import")
    [args] = imports
    require(
        len(args) == 10
        and args[2] == "--output"
        and args[4] == "--kit"
        and args[6] == "--sha256"
        and Path(args[5]).name == kit["path"]
        and args[7] == kit["sha256"]
        and args[8:] == ["=>", "0"],
        "qualification did not import the exact kit without a host interpreter",
    )
    require(
        any(
            args[:5] == ["pkg", "config", "check", pin, "--graph"]
            and (len(args) == 10 and args[5] in {"demo", "demo-mujoco"})
            and args[6:] == ["--graph-revision", revision, "=>", "0"]
            for args in commands
        ),
        "checker did not pass on the selected external graph revision",
    )


def verify_qualification(
    evidence: Path,
    provenance: dict,
    runtime: dict[str, str],
    product: dict,
    release: dict,
    manager_sha: str,
) -> None:
    checksum(evidence / (product["path"] + ".sha256"), product)
    kit = provenance["assets"]["runtime"]
    checksum(evidence / "checker-kit.sha256", kit)
    require(
        read(evidence / "installed-release.json") == release
        and read(evidence / "product.json") == release
        and read(evidence / "checker-kit-provenance.json") == provenance,
        "qualification archive or sealed provenance differs from selected artifacts",
    )
    network = json.loads(
        metadata(evidence / "network.json"), object_pairs_hook=unique_object
    )
    require(
        len(network) == 1
        and network[0]["ifname"] == "lo"
        and {"UP", "LOOPBACK"} <= set(network[0]["flags"]),
        "qualification did not use active loopback only",
    )

    external = directory(evidence / "external-package")
    require(
        read(external / "product.json") == release, "external product identity differs"
    )
    kit_use = read(external / "external-checker-kit.json")
    require(
        kit_use == {field: kit[field] for field in ("sha256", "size_bytes")},
        "qualification did not record the exact sealed kit",
    )
    descriptor = read(external / "external-checker-descriptor.json")
    checker_files = descriptor["check"]["python"]["files"]
    require(
        descriptor["schema_version"] == "0.4.0"
        and len(checker_files) == len(runtime)
        and {record["path"]: record["sha256"] for record in checker_files} == runtime,
        "installed checker runtime differs from the kit",
    )
    for case, accepted in (
        ("accepted", True),
        ("rejected", False),
        ("selection", True),
    ):
        check = read(external / f"external-checker-{case}.json")
        reply = check["reply"]
        require(
            type(check["exit_code"]) is int
            and (check["exit_code"] == 0) == accepted
            and reply["valid"] is accepted
            and reply["package_check"]["state"]
            == ("passed" if accepted else "rejected"),
            f"installed checker {case} outcome differs",
        )
        if not accepted:
            require(
                reply["package_check"]["path"] == "/host/width"
                and reply["diagnostics"][0]["code"] == "package_check_rejected",
                "draft rejection did not come from the semantic checker",
            )
    mock_run = verify_run(evidence, manager_sha)
    external_run = verify_run(external, manager_sha)
    revision = hashlib.sha256(
        metadata(external / "external-graph.nodes.json")
    ).hexdigest()
    require(
        mock_run["run_id"] != external_run["run_id"]
        and mock_run["package_inventory"] == []
        and external_run["revision"] == revision,
        "qualification does not identify separate Mock and exact external graph runs",
    )
    package = read(external / "external-package.json")
    receipt = package["receipt"]
    archive = file_record(
        regular(external / "external-package.tar.gz"), "external-package.tar.gz"
    )
    require(
        package["authoring_source_removed"] is True
        and receipt.get("source_checkout") is None
        and receipt.get("local_link") is None
        and package["archive_sha256"] == receipt["asset_sha256"] == archive["sha256"]
        and SHA256.fullmatch(package["receipt_sha256"]) is not None
        and external_run["package_inventory"]
        == [
            {
                "id": receipt["id"],
                "version": receipt["version"],
                "receipt_sha256": package["receipt_sha256"],
            }
        ],
        "external run did not use the verified installed package receipt",
    )
    verify_trace(
        evidence / "commands.log",
        kit,
        revision,
        f"{receipt['id']}@{receipt['version']}",
    )
    require(
        read(external / "external-probe-after-stop.json")["status"] == 409,
        "external worker input was not fenced after Stop",
    )


def verify_platform(
    artifacts: Path, commit: str, version: str, arch: str
) -> list[tuple[Path, dict]]:
    product_dir = directory(artifacts / f"isos-{arch}")
    kit_dir = directory(artifacts / f"checker-kit-{arch}")
    evidence = directory(artifacts / f"qualification-{arch}")
    product_name = f"isos-{version}-linux-{arch}.tar.gz"
    stem = f"isos-checker-kit-{version}-linux-{arch}"
    provenance_name = f"{stem}-provenance.json"
    kit_names = {"runtime": f"{stem}.tar.gz", "sources": f"{stem}-sources.tar.gz"}
    expected_kit = {provenance_name} | {
        basename
        for value in kit_names.values()
        for basename in (value, f"{value}.sha256")
    }
    require(
        {path.name for path in product_dir.iterdir()}
        == {product_name, f"{product_name}.sha256"}
        and {path.name for path in kit_dir.iterdir()} == expected_kit,
        "artifact contains missing or unexpected product or checker kit assets",
    )

    identity = {
        "product_version": version,
        "architecture": arch,
        "source_commit": commit,
    }
    provenance_bytes = metadata(kit_dir / provenance_name)
    provenance = decode(provenance_bytes)
    require(
        provenance["schema_version"] == 1
        and all(provenance[key] == value for key, value in identity.items())
        and provenance["assets"].keys() == kit_names.keys(),
        "sealed provenance does not identify the selected source and target",
    )
    approved = {provenance_name: bytes_record(provenance_name, provenance_bytes)}
    for role, name in kit_names.items():
        path = regular(kit_dir / name)
        asset = file_record(path, name)
        require(
            provenance["assets"][role] == asset,
            f"sealed {role} asset digest or size differs",
        )
        sidecar = f"{name}.sha256"
        approved[sidecar] = checksum(kit_dir / sidecar, asset)
        approved[name] = asset
    inventory = verify_companion(kit_dir / kit_names["sources"], provenance)
    runtime = verify_runtime(kit_dir / kit_names["runtime"], inventory, arch)

    product_path = regular(product_dir / product_name)
    product = file_record(product_path, product_name)
    checksum(product_dir / f"{product_name}.sha256", product)
    release, manager_sha = product_identity(product_path, identity)
    verify_qualification(evidence, provenance, runtime, product, release, manager_sha)
    return [(kit_dir / name, approved[name]) for name in sorted(approved)]


def verify_release(artifacts: Path, commit: str, version: str, output: Path) -> None:
    require(
        bool(re.fullmatch(r"[0-9a-f]{40}", commit)), "expected full source commit SHA"
    )
    require(
        bool(re.fullmatch(r"[0-9]+\.[0-9]+\.[0-9]+", version)),
        "expected product version",
    )
    require(not output.exists() and not output.is_symlink(), "output already exists")
    approved = []
    for arch in ELF_MACHINES:
        try:
            approved.extend(verify_platform(artifacts, commit, version, arch))
        except (
            KeyError,
            IndexError,
            TypeError,
            OSError,
            ValueError,
            EOFError,
            tarfile.TarError,
            zipfile.BadZipFile,
        ) as error:
            raise ValueError(f"{arch}: {error}") from error
    with tempfile.TemporaryDirectory(
        prefix="checker-kit-release-", dir=output.parent
    ) as stage:
        publish = Path(stage) / "publish"
        publish.mkdir()
        for original, expected in approved:
            destination = publish / expected["path"]
            shutil.copyfile(regular(original), destination)
            require(
                file_record(destination, destination.name) == expected,
                f"verified artifact changed before staging: {destination.name}",
            )
        require(
            not output.exists() and not output.is_symlink(), "output already exists"
        )
        publish.rename(output)


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--artifacts", type=Path, required=True)
    parser.add_argument("--commit", required=True)
    parser.add_argument("--version", required=True)
    parser.add_argument("--output", type=Path, required=True)
    args = parser.parse_args()
    try:
        verify_release(args.artifacts, args.commit, args.version, args.output)
    except (OSError, ValueError) as error:
        parser.exit(1, f"verify checker kit release: {error}\n")


if __name__ == "__main__":
    main()
