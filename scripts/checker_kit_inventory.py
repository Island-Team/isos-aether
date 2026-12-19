"""Verify a prepared checker runtime and record its exact Ubuntu inputs."""

import argparse
import hashlib
import io
import json
import platform
import re
import shlex
import stat
import subprocess
import sys
import tempfile
import zipfile
from dataclasses import dataclass
from functools import cache
from pathlib import Path

SYSTEM_ENV = {"PATH": "/usr/bin:/bin", "LC_ALL": "C"}
ARCHITECTURES = {"amd64": "x86_64", "arm64": "aarch64"}
MAX_RUNTIME_BYTES = 64 * 1024 * 1024
STDLIB_EXCLUDED = {"site-packages", "dist-packages", "test", "tests", "__pycache__"}
COMMON_LICENSE = re.compile(rb"/usr/share/common-licenses/([A-Za-z0-9_.+-]+)")
PACKAGE_FIELDS = (
    "${Package}\t${Architecture}\t${Version}\t${source:Package}\t"
    "${source:Version}\t${db:Status-Status}"
)


def run(*command: str) -> str:
    result = subprocess.run(
        command, env=SYSTEM_ENV, check=False, capture_output=True, encoding="utf-8"
    )
    if result.returncode != 0:
        errors = result.stderr.strip().splitlines()
        detail = errors[0] if errors else f"exit status {result.returncode}"
        raise ValueError(f"{Path(command[0]).name}: {detail}")
    return result.stdout


def check(condition: bool, message: str) -> None:
    if not condition:
        raise ValueError(message)


def digest(data: bytes) -> str:
    return hashlib.sha256(data).hexdigest()


def file_record(path: str, data: bytes) -> dict:
    return {"path": path, "size_bytes": len(data), "sha256": digest(data)}


@dataclass(frozen=True)
class Package:
    name: str
    architecture: str
    version: str
    source_name: str
    source_version: str

    def source(self) -> dict:
        return {"name": self.source_name, "version": self.source_version}

    def binary(self) -> dict:
        return {
            "name": self.name,
            "architecture": self.architecture,
            "version": self.version,
            "source_package": self.source(),
        }


@cache
def package(owner: str) -> Package:
    line = run("/usr/bin/dpkg-query", "-W", "--showformat", PACKAGE_FIELDS, owner)
    name, arch, version, source, source_version, status = line.split("\t")
    check(
        status == "installed" and all((name, arch, version, source, source_version)),
        f"incomplete installed package metadata for {owner}",
    )
    return Package(name, arch, version, source, source_version)


def owners(paths: set[Path], architecture: str | None = None) -> dict[Path, str]:
    if not paths:
        return {}
    # The paths are bounded by the staged stdlib and are exact dpkg database keys.
    output = run("/usr/bin/dpkg-query", "-S", "--", *map(str, sorted(paths)))
    result = {}
    for line in output.splitlines():
        owner, separator, name = line.partition(": ")
        path = Path(name)
        providers = owner.split(", ")
        if architecture is not None and len(providers) > 1:
            providers = [
                provider
                for provider in providers
                if package(provider).architecture in {architecture, "all"}
            ]
        check(
            bool(separator)
            and len(providers) == 1
            and path in paths
            and path not in result,
            f"ambiguous installed package owner for {path}",
        )
        result[path] = providers[0]
    check(set(result) == paths, "missing installed package ownership")
    return result


@cache
def package_checksums(owner: str) -> dict[Path, str]:
    md5sums = run("/usr/bin/dpkg-query", "--control-show", owner, "md5sums")
    checksums = {}
    for line in md5sums.splitlines():
        checksum, path = line.split(maxsplit=1)
        checksums[Path("/") / path] = checksum
    # Ubuntu's sitecustomize target is a dpkg conffile, outside the md5sums list.
    conffiles = run("/usr/bin/dpkg-query", "-W", "--showformat", "${Conffiles}", owner)
    for line in conffiles.splitlines():
        if line.strip():
            path, checksum, *_ = line.split()
            checksums[Path(path)] = checksum
    return checksums


def verified_bytes(path: Path, owner: str) -> bytes:
    expected = package_checksums(owner).get(path)
    check(expected is not None, f"no installed package checksum for {path}")
    check(path.is_file(), f"expected a regular package file at {path}")
    data = path.read_bytes()
    check(
        hashlib.md5(data, usedforsecurity=False).hexdigest() == expected,
        f"installed package checksum mismatch for {path}",
    )
    return data


def ubuntu() -> dict[str, str]:
    release = {}
    for line in Path("/etc/os-release").read_text(encoding="utf-8").splitlines():
        key, sep, value = line.partition("=")
        if sep and key in {"ID", "VERSION_ID", "VERSION_CODENAME"}:
            release[key.lower()] = shlex.split(value)[0]
    check(release.get("id") == "ubuntu", "checker kit inventory requires Ubuntu")
    check(
        bool(re.fullmatch(r"2[2-6]\.(04|10)", release.get("version_id", "")))
        and bool(re.fullmatch(r"[a-z]+", release.get("version_codename", ""))),
        "checker kit inventory requires Ubuntu 22–26",
    )
    return release


def linked_files(interpreter: Path, minor: str) -> dict[str, Path]:
    sources = {f"bin/python3.{minor}": interpreter}
    for line in run("/usr/bin/ldd", str(interpreter)).splitlines():
        line = line.strip()
        if re.fullmatch(r"linux-(vdso|gate)\.so(?:\.\d+)? \(0x[\da-fA-F]+\)", line):
            continue
        dependency = re.fullmatch(r"([\w.+-]+) => (/.+) \(0x[\da-fA-F]+\)", line)
        if dependency:
            name, path = dependency.groups()
        else:
            loader = re.fullmatch(r"(/.+/ld-linux[^/]*) \(0x[\da-fA-F]+\)", line)
            if loader is None:
                raise ValueError(f"unsupported CPython dependency: {line}")
            name, path = "loader.so", loader[1]
        relative = f"lib/{name}"
        check(
            relative not in sources and name != f"python3{minor}.zip",
            f"duplicate interpreter dependency {name}",
        )
        resolved = Path(path).resolve(strict=True)
        # On usrmerged Ubuntu, dpkg may retain the pre-merge /lib file key.
        if resolved.is_relative_to("/usr/lib"):
            legacy = Path("/") / resolved.relative_to("/usr")
            if legacy.exists() and legacy.resolve(strict=True) == resolved:
                try:
                    owners({legacy})
                except ValueError:
                    pass
                else:
                    resolved = legacy
        sources[relative] = resolved
    check(
        {"lib/loader.so", "lib/libc.so.6"} <= sources.keys(),
        "CPython must use a dynamically linked glibc runtime",
    )
    return sources


def runtime_paths(runtime: Path) -> set[str]:
    check(
        runtime.is_dir() and not runtime.is_symlink(),
        "runtime must be a regular directory",
    )
    files = set()
    size = 0
    for path in runtime.rglob("*"):
        relative = path.relative_to(runtime).as_posix()
        metadata = path.lstat()
        if stat.S_ISDIR(metadata.st_mode):
            check(
                relative in {"bin", "lib"}, f"unexpected runtime directory {relative}"
            )
        else:
            check(
                stat.S_ISREG(metadata.st_mode),
                f"runtime file must be regular: {relative}",
            )
            files.add(relative)
            size += metadata.st_size
    check(size <= MAX_RUNTIME_BYTES, "checker runtime exceeds 64 MiB")
    return files


def owns_stdlib_module(binary: Package, python: Package, name: str) -> bool:
    if binary.source() == python.source():
        return True
    # Jammy ships these pure-stdlib modules from a separate Ubuntu source.
    minor = python.name.removeprefix("python").removesuffix("-minimal")
    module = name.split("/", 1)[0]
    return (
        module in {"distutils", "lib2to3", "tkinter"}
        and binary.name == ("python3-tk" if module == "tkinter" else f"python3-{module}")
        and binary.source_name == "python3-stdlib-extensions"
        and binary.source_version.startswith(f"{minor}.")
    )


def verify_stdlib(
    archive: bytes, stdlib: Path, python: Package
) -> tuple[list[dict], set[str]]:
    entries = {
        path.relative_to(stdlib).as_posix(): path
        for path in stdlib.rglob("*.py")
        if STDLIB_EXCLUDED.isdisjoint(path.relative_to(stdlib).parts)
    }
    resolved = {name: path.resolve(strict=True) for name, path in entries.items()}
    owner_by_path = owners(set(entries.values()) | set(resolved.values()))
    records = []
    used_owners = set()
    with zipfile.ZipFile(io.BytesIO(archive)) as source:
        info = source.infolist()
        check(
            bool(entries) and [entry.filename for entry in info] == sorted(entries),
            "standard-library ZIP does not contain the exact prepared Python source list",
        )
        for entry in info:
            name = entry.filename
            owner = owner_by_path[resolved[name]]
            link_owner = owner_by_path[entries[name]]
            binary = package(owner)
            check(
                owns_stdlib_module(binary, python, name)
                and owns_stdlib_module(package(link_owner), python, name),
                f"standard-library input does not belong to the selected Python source: {name}",
            )
            verified = verified_bytes(resolved[name], owner)
            check(
                entry.compress_type == zipfile.ZIP_STORED
                and entry.file_size == len(verified)
                and source.read(entry) == verified,
                f"standard-library ZIP bytes differ from the installed package: {name}",
            )
            record = file_record(name, verified)
            record["binary_package"] = binary.binary()
            record["source_path"] = str(resolved[name])
            if link_owner != owner:
                record["symlink_package"] = package(link_owner).binary()
            records.append(record)
            used_owners.update((owner, link_owner))
    return records, used_owners


def license_notices(binary_owners: set[str], architecture: str) -> dict[str, bytes]:
    copyright_paths = {
        f"notices/packages/{package(owner).name}.copyright": Path(
            f"/usr/share/doc/{package(owner).name}/copyright"
        ).resolve(strict=True)
        for owner in sorted(binary_owners)
    }
    copyright_owners = owners(set(copyright_paths.values()), architecture)
    notices = {
        name: verified_bytes(path, copyright_owners[path])
        for name, path in copyright_paths.items()
    }
    references = set()
    for contents in notices.values():
        references.update(
            match.decode("ascii") for match in COMMON_LICENSE.findall(contents)
        )
    common = {
        f"notices/common-licenses/{name}": Path(
            "/usr/share/common-licenses", name
        ).resolve(strict=True)
        for name in sorted(references)
    }
    common_owners = owners(set(common.values()), architecture)
    notices.update(
        {
            name: verified_bytes(path, common_owners[path])
            for name, path in common.items()
        }
    )
    return notices


def inventory(
    runtime: Path, python: Path, source_commit: str
) -> tuple[dict, dict[str, bytes]]:
    check(
        bool(re.fullmatch(r"[0-9a-f]{40}", source_commit)),
        "expected full lowercase source SHA",
    )
    distro = ubuntu()
    distro_arch = run("/usr/bin/dpkg", "--print-architecture").strip()
    architecture = ARCHITECTURES.get(distro_arch)
    check(
        architecture is not None and platform.machine() == architecture,
        "checker kit inventory requires a native Ubuntu amd64 or arm64 host",
    )

    interpreter = python.resolve(strict=True)
    minor = run(str(interpreter), "-I", "-c", 'import sys; assert sys.implementation.name == "cpython"; print(sys.version_info.minor)').strip()
    check(minor in {"10", "11", "12", "13", "14"}, "checker kit requires CPython 3.10–3.14")
    interpreter_owner = owners({interpreter})[interpreter]
    interpreter_package = package(interpreter_owner)
    check(
        interpreter_package.name == f"python3.{minor}-minimal",
        f"checker interpreter must come from Ubuntu python3.{minor}-minimal",
    )
    verified_bytes(interpreter, interpreter_owner)
    sources = linked_files(interpreter, minor)
    archive_name = f"lib/python3{minor}.zip"
    check(
        runtime_paths(runtime) == {*sources, archive_name},
        "runtime layout differs from the prepared interpreter, linked libraries, and stdlib",
    )
    owner_by_path = owners(set(sources.values()))
    files = []
    for name, path in sorted(sources.items()):
        owner = owner_by_path[path]
        binary = package(owner)
        check(
            binary.architecture == distro_arch, f"wrong package architecture for {path}"
        )
        data = verified_bytes(path, owner)
        check(
            (runtime / name).read_bytes() == data,
            f"runtime bytes differ from the installed package: {name}",
        )
        record = file_record(name, data)
        record["binary_package"] = binary.binary()
        record["source_path"] = str(path)
        files.append(record)

    with (runtime / archive_name).open("rb") as source:
        archive = source.read(MAX_RUNTIME_BYTES + 1)
    check(len(archive) <= MAX_RUNTIME_BYTES, "standard-library ZIP exceeds 64 MiB")
    entries, stdlib_owners = verify_stdlib(archive, Path(f"/usr/lib/python3.{minor}"), interpreter_package)
    files.append(file_record(archive_name, archive))
    binary_owners = set(owner_by_path.values()) | stdlib_owners
    packages = [package(owner) for owner in sorted(binary_owners)]
    sources_by_name = {}
    for binary in packages:
        prior = sources_by_name.setdefault(binary.source_name, binary.source_version)
        check(
            prior == binary.source_version,
            f"conflicting source versions for {binary.source_name}",
        )

    notices = license_notices(binary_owners, distro_arch)
    return {
        "schema_version": 1,
        "source_commit": source_commit,
        "architecture": architecture,
        "distribution": distro,
        "binary_packages": [binary.binary() for binary in packages],
        "source_packages": [
            {"name": name, "version": version}
            for name, version in sorted(sources_by_name.items())
        ],
        "runtime_files": sorted(files, key=lambda record: record["path"]),
        "stdlib_entries": entries,
        "notices": [file_record(name, data) for name, data in sorted(notices.items())],
    }, notices


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--runtime", type=Path, required=True)
    parser.add_argument("--python", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--source-commit", required=True)
    args = parser.parse_args()

    check(
        not args.output.resolve().is_relative_to(args.runtime.resolve()),
        "inventory output must be outside the prepared runtime",
    )
    report, notices = inventory(args.runtime, args.python, args.source_commit)
    check(
        not args.output.exists() and not args.output.is_symlink(),
        "inventory output already exists",
    )
    with tempfile.TemporaryDirectory(dir=args.output.parent) as staging:
        output = Path(staging) / "inventory"
        for name, data in sorted(notices.items()):
            path = output / name
            path.parent.mkdir(parents=True, exist_ok=True)
            with path.open("xb") as sink:
                sink.write(data)
        with (output / "runtime-inventory.json").open("x", encoding="utf-8") as sink:
            json.dump(report, sink, indent=2, sort_keys=True)
            sink.write("\n")
        output.rename(args.output)


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, zipfile.BadZipFile) as error:
        sys.exit(f"checker kit inventory: {error}")
