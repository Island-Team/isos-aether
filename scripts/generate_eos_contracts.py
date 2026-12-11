#!/usr/bin/env python3
"""Generate public EOS JSON Schemas from annotated protobuf descriptors."""

from __future__ import annotations

import argparse
import json
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

from contract_manifest import ContractError, build_manifest, render_manifest
from google.protobuf import descriptor_pb2
from proto_schema import Projection
from shared_contracts import GENERATED_EOS_SCHEMAS

ROOT = Path(__file__).resolve().parents[1]
SECTIONS = ("actions", "body", "world")


def load_descriptors(proto_root: Path):
    """Return the descriptor set and decoded custom message options."""
    sources = sorted(
        str(path.relative_to(proto_root))
        for section in SECTIONS
        for path in (proto_root / section).glob("*.proto")
    )
    if not sources:
        raise ContractError(f"{proto_root}: no public EOS schema proto files")
    with tempfile.TemporaryDirectory(prefix="eos-contract-descriptors-") as work:
        work_path = Path(work)
        descriptor_path = work_path / "contracts.pb"
        arguments = [
            "--experimental_allow_proto3_optional",
            f"-I{proto_root}",
            f"--descriptor_set_out={descriptor_path}",
            "--include_imports",
            *sources,
        ]
        compiler = shutil.which("protoc")
        if compiler:
            try:
                subprocess.run(
                    [compiler, *arguments],
                    cwd=proto_root,
                    check=True,
                    capture_output=True,
                    text=True,
                )
            except subprocess.CalledProcessError as error:
                raise ContractError(error.stderr.strip() or "protoc failed") from error
        else:
            try:
                import grpc_tools
                from grpc_tools import protoc
            except ImportError as error:
                raise ContractError(
                    "install protoc or use an EI build environment with grpcio-tools"
                ) from error
            bundled = Path(grpc_tools.__file__).resolve().parent / "_proto"
            if protoc.main(["protoc", f"-I{bundled}", *arguments]):
                raise ContractError("protoc failed")
        return descriptor_pb2.FileDescriptorSet.FromString(descriptor_path.read_bytes())


def schema_entries(proto_root: Path):
    projection = Projection(load_descriptors(proto_root))
    entries = {}
    for name, message in projection.messages.items():
        destination = projection.option(message.options, "json_schema_path")
        if not destination:
            continue
        relative = Path(destination)
        if (
            len(relative.parts) != 2
            or relative.parts[0] not in SECTIONS
            or not relative.name.endswith(".json")
        ):
            raise ContractError(f"{name}: invalid generated path {relative}")
        if relative in entries:
            raise ContractError(f"duplicate generated schema path: {relative}")
        schema = projection.message(name)
        entries[relative] = (
            json.dumps(schema, ensure_ascii=False, indent=2, allow_nan=False) + "\n"
        ).encode()
    if not entries:
        raise ContractError("descriptors contain no annotated EOS schemas")
    return entries


def generate(proto_root: Path, output: Path, check: bool) -> None:
    entries = schema_entries(proto_root)
    with tempfile.TemporaryDirectory(prefix="eos-contract-output-") as work:
        staged = Path(work)
        for relative, payload in entries.items():
            destination = staged / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(payload)
        manifest = render_manifest(build_manifest(staged)).encode("utf-8")
        entries[Path("eos.manifest.json")] = manifest
        existing = {
            path.relative_to(output)
            for section in SECTIONS
            for path in (output / section).glob("*.json")
        }
        if (output / "eos.manifest.json").exists():
            existing.add(Path("eos.manifest.json"))
        stale = sorted(existing - entries.keys())
        if check:
            mismatches = [
                relative
                for relative, payload in entries.items()
                if not (output / relative).is_file()
                or (output / relative).read_bytes() != payload
            ]
            if mismatches or stale:
                names = ", ".join(str(path) for path in sorted([*mismatches, *stale]))
                raise ContractError(f"generated EOS contracts are stale: {names}")
            return
        for relative in stale:
            (output / relative).unlink()
        for relative, payload in entries.items():
            destination = output / relative
            destination.parent.mkdir(parents=True, exist_ok=True)
            destination.write_bytes(payload)


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--proto-root", type=Path, default=ROOT / "contract/proto")
    parser.add_argument("--output", type=Path, default=GENERATED_EOS_SCHEMAS)
    parser.add_argument("--check", action="store_true")
    args = parser.parse_args()
    try:
        generate(args.proto_root.resolve(), args.output.resolve(), args.check)
    except (ContractError, OSError) as error:
        print(f"generate_eos_contracts: {error}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
