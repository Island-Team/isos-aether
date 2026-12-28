#!/usr/bin/env python3
"""Stage the Rust package authoring SDK from the reviewed product Cargo graph."""

import argparse
import json
import shutil
import subprocess
import tempfile
from pathlib import Path

try:
    import tomllib
except ImportError:
    import tomli as tomllib

CRATES = ("island-foundation", "island-node-sdk", "isos-node-interface")
PAYLOAD_CATALOG = Path("contract/foundation/schemas/node/payloads.json")
SDK_FILES = (
    "LICENSE",
    "contract/catalog.json",
    "crates/island-foundation/examples/bridge_peer.rs",
    "tests/rust/isos-foundation/fixtures/identity.json",
    "crates/isos-node-interface/examples/isos_single_file.rs",
    "crates/island-node-sdk/build.rs",
    "crates/island-node-sdk/contract_data.rs",
    "tests/rust/node-sdk/owners.rs",
    "contract/foundation/fixtures/conformance.json",
    "contract/foundation/fixtures/datatype-registry-v1.fixture.json",
    "contract/foundation/schemas/graph/node-type.v3.schema.json",
    "contract/foundation/transport/fixtures/frame_invalid.json",
    "contract/foundation/transport/fixtures/frame_valid.json",
    "contract/foundation/transport/fixtures/invalid.json",
    "contract/foundation/transport/fixtures/valid.json",
    "tests/fixtures/node-endpoints.json",
)
SCAFFOLD = """[workspace]

[package]
name = "isos-sdk-proof"
version = "0.1.0"
edition = "2024"
publish = false

[dependencies]
isos-node-interface = { path = "../sdk/crates/isos-node-interface" }
serde = { version = "1", features = ["derive"] }
serde_json = "1"
"""


def cargo(command, directory, offline, *args, suppress_stdout=False):
    subprocess.run(
        [command, *args, *(["--offline"] if offline else [])],
        cwd=directory,
        check=True,
        stdout=subprocess.DEVNULL if suppress_stdout else None,
    )


def registry_packages(lock):
    packages = set()
    for package in tomllib.loads(lock.read_text(encoding="utf-8"))["package"]:
        if "source" not in package:
            continue
        if (
            package["source"] != "registry+https://github.com/rust-lang/crates.io-index"
            or "checksum" not in package
        ):
            raise ValueError(
                f"unsupported locked source in {lock.name}: {package['name']}"
            )
        packages.add((package["name"], package["version"], package["checksum"]))
    return packages


def narrow_lock(command, directory, source_lock, reviewed, offline):
    lock = directory / "Cargo.lock"
    shutil.copyfile(source_lock, lock)
    cargo(
        command,
        directory,
        offline,
        "metadata",
        "--format-version",
        "1",
        suppress_stdout=True,
    )
    added = registry_packages(lock) - reviewed
    if added:
        raise ValueError(
            f"authoring SDK resolution selected unreviewed crate identities: {sorted(added)}"
        )


def copy_sources(source, sdk):
    files = {Path(name) for name in SDK_FILES} | {PAYLOAD_CATALOG}
    for crate in CRATES:
        root = Path("crates") / crate
        files.add(root / "Cargo.toml")
        files.update(
            path.relative_to(source) for path in (source / root / "src").rglob("*.rs")
        )
    catalog = json.loads((source / PAYLOAD_CATALOG).read_text(encoding="utf-8"))
    for relative in catalog["sources"]:
        schema = (source / PAYLOAD_CATALOG.parent / relative).resolve(strict=True)
        schema.relative_to(source / "contract")
        files.add(schema.relative_to(source))
    for relative in sorted(files):
        original = source / relative
        if original.resolve(strict=True) != original or not original.is_file():
            raise ValueError(f"invalid SDK source file: {relative}")
        destination = sdk / relative
        destination.parent.mkdir(parents=True, exist_ok=True)
        shutil.copyfile(original, destination)


def stage(source, output, command, offline):
    if output.exists() or output.is_symlink():
        raise FileExistsError(output)
    output.parent.mkdir(parents=True, exist_ok=True)
    source_lock = source / "Cargo.lock"
    reviewed = registry_packages(source_lock)
    workspace = tomllib.loads((source / "Cargo.toml").read_text(encoding="utf-8"))[
        "workspace"
    ]
    with tempfile.TemporaryDirectory(prefix=".rust-sdk-", dir=output.parent) as temp:
        staging = Path(temp)
        sdk = staging / "sdk"
        scaffold = staging / "scaffold"
        (sdk / "crates").mkdir(parents=True)
        (scaffold / "src").mkdir(parents=True)
        copy_sources(source, sdk)
        members = ", ".join(f'"crates/{crate}"' for crate in CRATES)
        package = workspace["package"]
        (sdk / "Cargo.toml").write_text(
            f'[workspace]\nmembers = [{members}]\nresolver = "{workspace["resolver"]}"\n\n'
            "[workspace.package]\n"
            f'version = "{package["version"]}"\nedition = "{package["edition"]}"\n'
            f'license = "{package["license"]}"\n',
            encoding="utf-8",
        )
        (scaffold / "Cargo.toml").write_text(SCAFFOLD, encoding="utf-8")
        (scaffold / "src/main.rs").write_text("fn main() {}\n", encoding="utf-8")
        narrow_lock(command, sdk, source_lock, reviewed, offline)
        narrow_lock(command, scaffold, source_lock, reviewed, offline)
        cargo(
            command,
            sdk,
            offline,
            "vendor",
            "--locked",
            "--versioned-dirs",
            "--sync",
            str(scaffold / "Cargo.toml"),
            str(sdk / "vendor"),
            suppress_stdout=True,
        )
        shutil.copyfile(scaffold / "Cargo.lock", sdk / "scaffold-Cargo.lock")
        sdk.rename(output)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument(
        "--source", type=Path, default=Path(__file__).resolve().parents[1]
    )
    parser.add_argument("--cargo", default="cargo")
    parser.add_argument("--output", type=Path, required=True)
    parser.add_argument("--offline", action="store_true")
    args = parser.parse_args()
    stage(
        args.source.resolve(strict=True),
        args.output.absolute(),
        args.cargo,
        args.offline,
    )


if __name__ == "__main__":
    main()
