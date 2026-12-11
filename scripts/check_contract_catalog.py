#!/usr/bin/env python3
"""Validate that the contract catalog classifies every source artifact once."""

from __future__ import annotations

import argparse
import json
import re
import sys
from pathlib import Path

if __package__:
    from .shared_contracts import (
        LOCK_NAME,
        SOURCE_CONTRACTS,
        build_lock,
        check_pins,
        checkout_eos_schemas,
        contract_artifact,
        generated_schema_path,
        load_json,
        verify_lock,
    )
else:
    from shared_contracts import (
        LOCK_NAME,
        SOURCE_CONTRACTS,
        build_lock,
        check_pins,
        checkout_eos_schemas,
        contract_artifact,
        generated_schema_path,
        load_json,
        verify_lock,
    )

KINDS = {
    "graph-schema",
    "native-abi",
    "protobuf-service",
    "protobuf-message",
    "json-schema",
    "protobuf-dependency",
    "generated-json-schema",
    "generated-openapi",
    "contract-manifest",
    "payload-catalog",
    "transport-contract",
    "wire-fixture",
    "typescript-model",
}
OWNERS = {"isos", "ei", "eos"}
ID = re.compile(r"^[a-z][a-z0-9]*(?:-[a-z0-9]+)*$")
SUFFIXES = {".h", ".proto", ".json", ".ts"}
ORIGINS = {"authored", "checked", "generated", "vendored"}


def validate(root: Path) -> dict[str, str]:
    generated = checkout_eos_schemas(root)
    catalog = load_json(root / "catalog.json")
    if (
        not isinstance(catalog, dict)
        or set(catalog) - {"format_version", "catalogs", "retired_schema_ids"}
        or not {"format_version", "catalogs"} <= set(catalog)
        or type(catalog["format_version"]) is not int
        or catalog["format_version"] != 1
    ):
        raise ValueError("catalog requires format_version 1 and catalogs")
    entries = catalog["catalogs"]
    if not isinstance(entries, list) or not entries:
        raise ValueError("catalogs must be a non-empty array")
    assigned: dict[str, str] = {}
    ids: set[str] = set()
    for entry in entries:
        if not isinstance(entry, dict) or set(entry) != {
            "id",
            "kind",
            "owner",
            "consumers",
            "domains",
            "paths",
            "purpose",
            "origin",
        }:
            raise ValueError(
                "each catalog needs id, kind, owner, consumers, domains, paths, purpose, origin"
            )
        identifier = entry["id"]
        if (
            not isinstance(identifier, str)
            or not ID.fullmatch(identifier)
            or identifier in ids
        ):
            raise ValueError(f"invalid or duplicate catalog id: {identifier!r}")
        ids.add(identifier)
        if (
            not isinstance(entry["kind"], str)
            or entry["kind"] not in KINDS
            or not isinstance(entry["owner"], str)
            or entry["owner"] not in OWNERS
        ):
            raise ValueError(f"{identifier}: invalid kind or owner")
        if (
            not isinstance(entry["origin"], str)
            or entry["origin"] not in ORIGINS
            or not isinstance(entry["purpose"], str)
            or not entry["purpose"].strip()
        ):
            raise ValueError(f"{identifier}: invalid origin or purpose")
        for field, allowed in (("consumers", OWNERS), ("domains", None)):
            labels = entry[field]
            if (
                not isinstance(labels, list)
                or not labels
                or any(not isinstance(label, str) for label in labels)
            ):
                raise ValueError(f"{identifier}: {field} must contain string labels")
            if len(labels) != len(set(labels)):
                raise ValueError(f"{identifier}: {field} must contain unique labels")
            if any(
                not isinstance(label, str)
                or not ID.fullmatch(label)
                or (allowed is not None and label not in allowed)
                for label in labels
            ):
                raise ValueError(f"{identifier}: invalid {field} label")
        patterns = entry["paths"]
        if (
            not isinstance(patterns, list)
            or not patterns
            or any(not isinstance(pattern, str) for pattern in patterns)
        ):
            raise ValueError(f"{identifier}: paths must contain string patterns")
        if len(patterns) != len(set(patterns)):
            raise ValueError(f"{identifier}: paths must contain unique patterns")
        for pattern in patterns:
            if (
                not isinstance(pattern, str)
                or pattern.startswith("/")
                or ".." in Path(pattern).parts
            ):
                raise ValueError(f"{identifier}: unsafe pattern {pattern!r}")
            generated_pattern = generated_schema_path(Path(pattern))
            if generated is not None and generated_pattern is not None:
                artifact_root = generated
                artifact_pattern = generated_pattern.as_posix()
                prefix = Path("schemas")
            else:
                artifact_root = root
                artifact_pattern = pattern
                prefix = Path()
            matches = sorted(
                path for path in artifact_root.glob(artifact_pattern) if path.is_file()
            )
            if (
                not matches
                and pattern == LOCK_NAME
                and entry["kind"] == "contract-manifest"
            ):
                if LOCK_NAME in assigned:
                    raise ValueError(
                        f"{LOCK_NAME}: assigned to both {assigned[LOCK_NAME]} and {identifier}"
                    )
                assigned[LOCK_NAME] = identifier
                continue
            if not matches:
                hint = (
                    "; prepare generated artifacts during Build before checking"
                    if entry["origin"] == "generated"
                    else ""
                )
                raise ValueError(
                    f"{identifier}: pattern matches no files: {pattern}{hint}"
                )
            for path in matches:
                try:
                    path.resolve().relative_to(artifact_root.resolve())
                except ValueError as error:
                    raise ValueError(
                        f"{identifier}: artifact escapes contract root: {path}"
                    ) from error
                relative = (prefix / path.relative_to(artifact_root)).as_posix()
                if path.suffix not in SUFFIXES or path.is_symlink():
                    raise ValueError(f"{identifier}: unsupported artifact: {relative}")
                if relative in assigned:
                    raise ValueError(
                        f"{relative}: assigned to both {assigned[relative]} and {identifier}"
                    )
                assigned[relative] = identifier
    actual = {
        path.relative_to(root).as_posix()
        for path in root.rglob("*")
        if path.is_file()
        and path.suffix in SUFFIXES
        and path.relative_to(root).as_posix() != "catalog.json"
    }
    if generated is not None:
        actual = {path for path in actual if generated_schema_path(Path(path)) is None}
        for item in generated.rglob("*"):
            path = Path("schemas") / item.relative_to(generated)
            if (
                item.is_file()
                and item.suffix in SUFFIXES
                and generated_schema_path(path)
            ):
                actual.add(path.as_posix())
    missing = sorted(actual - assigned.keys())
    if missing:
        raise ValueError(f"unclassified contracts: {', '.join(missing)}")
    return assigned


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--root", type=Path, default=SOURCE_CONTRACTS)
    parser.add_argument(
        "--write-lock",
        action="store_true",
        help="refresh deterministic artifact fingerprints, preserving existing schema identity pins",
    )
    parser.add_argument(
        "--baseline-lock",
        type=Path,
        help="compare schema identity pins with a trusted integration-base lock",
    )
    parser.add_argument("--list", action="store_true", help="list classified paths")
    parser.add_argument("--catalog", help="list only this catalog ID")
    parser.add_argument("--domain", help="list only catalogs with this domain label")
    parser.add_argument(
        "--consumer",
        choices=sorted(OWNERS),
        help="list only catalogs read by this component",
    )
    parser.add_argument(
        "--explain", help="explain one path relative to the contract root"
    )
    args = parser.parse_args()
    try:
        assigned = validate(args.root)
        catalog = load_json(args.root / "catalog.json")
        catalogs = catalog["catalogs"]
        retirement = catalog.get("retired_schema_ids", [])
        if (
            not isinstance(retirement, list)
            or any(not isinstance(value, str) or not value for value in retirement)
            or sorted(set(retirement)) != retirement
        ):
            raise ValueError("retired_schema_ids must be sorted unique schema IDs")
        retired = frozenset(retirement)
        current = build_lock(args.root, assigned, catalogs)
        reused = retired & {entry["id"] for entry in current["schemas"]}
        if reused:
            raise ValueError(
                f"retired schema identities cannot be reused: {', '.join(sorted(reused))}"
            )
        if args.baseline_lock is not None:
            check_pins(load_json(args.baseline_lock), current, retired=retired)
        verify_lock(args.root, current, write=args.write_lock, retired=retired)
    except (OSError, ValueError, json.JSONDecodeError) as error:
        print(f"contract catalog: {error}", file=sys.stderr)
        return 1
    if args.explain:
        path = Path(args.explain).as_posix()
        if path not in assigned:
            print(f"contract catalog: unclassified path: {path}", file=sys.stderr)
            return 1
        entry = next(entry for entry in catalogs if entry["id"] == assigned[path])
        print(f"Path: {path}")
        print(f"Catalog: {entry['id']}")
        print(f"Purpose: {entry['purpose']}")
        print(f"Origin: {entry['origin']}")
        print(f"Kind: {entry['kind']}")
        print(f"Owner: {entry['owner']}")
        print(f"Consumers: {', '.join(entry['consumers'])}")
        print(f"Domains: {', '.join(entry['domains'])}")
        source = Path(path)
        if entry["origin"] == "generated" and source.parts[:2] in {
            ("schemas", section) for section in ("actions", "body", "world")
        }:
            proto = Path("proto", *source.parts[1:]).with_suffix(".proto")
            print(f"Generated from: {proto.as_posix()}")
        elif path == "schemas/north-http.openapi.json":
            print("Generated from: proto/external/http/http.proto annotations")
        elif entry["origin"] == "checked":
            print("Checked against: ei/core/bridge/operator/models/")
        if source.suffix == ".json" and source.name != "catalog.json":
            generated = checkout_eos_schemas(args.root)
            document = load_json(contract_artifact(args.root, source, generated))
            description = document.get("description")
            if isinstance(description, str) and description.strip():
                print(f"Description: {' '.join(description.split())}")
    elif args.list or args.catalog or args.domain or args.consumer:
        selected = {
            entry["id"]
            for entry in catalogs
            if (args.catalog is None or entry["id"] == args.catalog)
            and (args.domain is None or args.domain in entry["domains"])
            and (args.consumer is None or args.consumer in entry["consumers"])
        }
        for path, catalog in sorted(assigned.items()):
            if catalog in selected:
                print(f"{catalog}\t{path}")
    else:
        print(f"Contract catalog: {len(assigned)} artifacts in {len(catalogs)} groups")
        for entry in catalogs:
            count = sum(catalog == entry["id"] for catalog in assigned.values())
            print(f"{entry['id']} ({count}, {entry['origin']}): {entry['purpose']}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
