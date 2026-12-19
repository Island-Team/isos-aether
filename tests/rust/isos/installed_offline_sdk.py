"""Qualify the installed authoring SDK with an empty Cargo home and no checkout."""

import argparse
import hashlib
import json
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

try:
    import tomllib
except ImportError:
    import tomli as tomllib

TYPE_ID = "text_message@v0.1"
TACTILE_ID = "tactile_sample@v0.2"
CONTEXT_ID = "context_snapshot@v0.2"
AXES_ID = "normalized_axes_command@v0.2"
SEMANTIC_ID = "semantic_action@v0.1"
PREDICTION_ID = "prediction@v0.2"
PACKAGE = "test/offline-sdk"
VERSION = "0.2.1"
PAYLOAD = {
    "message_id": "proof/1",
    "source_id": "installed-sdk",
    "source_time": "2026-11-17T08:00:00.125Z",
    "sequence": 4,
    "text": '离线 / "quoted" text',
}
TACTILE = {
    "sample": {
        "clock": "monotonic",
        "frame_id": "finger-tip",
        "sequence": 4,
        "source_id": "left-gripper",
        "source_time_ns": 125000000,
    },
    "calibration_id": "bench-v1",
    "sensor_id": "taxel-grid",
    "validity": "valid",
    "pressure_pa": [10.25, 20.5],
    "uncertainty_pa": 0.5,
}
CONTEXT = {
    "nested": {"enabled": True, "empty": {}, "optional": None},
    '备注"': ["离线", [False, 1.25], {"": "a legal key"}],
}
AXES = {"axes": {"control": 0.25, "辅助": -0.5}, "lease_ms": 125}
SEMANTIC = {
    "action_id": "fixture/action",
    "request_id": "fixture/request",
    "context_id": "fixture/context",
    "target": "fixture",
    "primitive": "observe",
    "version": "1",
    "arguments": {"optional": None, "samples": [{"label": "北"}, [False, 1.25]]},
}
PREDICTION = {
    "source_id": "fixture",
    "source_time": "2026-11-17T08:00:00.125Z",
    "sequence": 4,
    "frame_id": "fixture-frame",
    "target_id": "fixture-joint",
    "predicted_value": 0.125,
    "unit": "rad",
    "uncertainty_rad": 0.25,
    "shadow_mode": True,
}
PROBES = {
    TYPE_ID: (PAYLOAD, [{"sequence": 4}, PAYLOAD | {"sequence": "four"}]),
    TACTILE_ID: (
        TACTILE,
        [
            TACTILE | {"validity": "unavailable"},
            TACTILE | {"sample": TACTILE["sample"] | {"clock": "simulation"}},
        ],
    ),
    CONTEXT_ID: (CONTEXT, [[{"not": "a root map"}]]),
    AXES_ID: (AXES, [AXES | {"axes": {"control": True}}, AXES | {"axes": [0.25]}]),
    SEMANTIC_ID: (SEMANTIC, [SEMANTIC | {"arguments": ["not an object"]}]),
    PREDICTION_ID: (PREDICTION, [PREDICTION | {"shadow_mode": "true"}]),
}
# Rust and Python validation uses the complete canonical schema. C++ decode
# checks the projected types and leaves these constraints to owner admission.
SCHEMA_REJECTIONS = {
    AXES_ID: [AXES | {"axes": {"control": 1.25}}, AXES | {"axes": {}}],
    SEMANTIC_ID: [SEMANTIC | {"arguments": {"": "invalid argument name"}}],
    PREDICTION_ID: [PREDICTION | {"shadow_mode": False}],
}
TYPED_CHECKS = {
    CONTEXT_ID: (
        'assert_eq!(payload.fields["nested"]["enabled"].as_bool(), Some(true));',
        "assert(payload->fields.at(\"nested\").json().front() == '{');",
    ),
    AXES_ID: (
        'assert_eq!(payload.axes["control"].as_f64(), Some(0.25));',
        'assert(std::get<double>(payload->field_axes.at("control")) == 0.25);',
    ),
    SEMANTIC_ID: (
        'assert!(payload.arguments["optional"].is_null());',
        'assert(payload->field_arguments.at("optional").json() == "null");',
    ),
    PREDICTION_ID: (
        "assert!(payload.shadow_mode);",
        "assert(payload->field_shadowZ5fmode);",
    ),
}


def digest(path: Path) -> str:
    with path.open("rb") as source:
        result = hashlib.sha256()
        for chunk in iter(lambda: source.read(1024 * 1024), b""):
            result.update(chunk)
        return result.hexdigest()


def write_json(path: Path, data: object) -> None:
    path.write_text(json.dumps(data, ensure_ascii=False, indent=2) + "\n")


def binding_catalog(sdk: Path, contract: Path, inventory: dict) -> dict[str, dict]:
    types = sdk / "types"
    index_path = types / "index.json"
    assert digest(index_path) == inventory["files"]["types/index.json"]
    index = json.loads(index_path.read_bytes())
    assert index["format"] == "isos.official-bindings-index.v1"
    raw = json.loads((contract / "foundation/schemas/node/payloads.json").read_bytes())
    expected = {
        entry["descriptor"]["id"]: entry["descriptor"] for entry in raw["payloads"]
    }
    assert len(expected) == len(raw["payloads"])
    rows = {row["type_id"]: row for row in index["types"]}
    assert list(rows) == sorted(expected) == [row["type_id"] for row in index["types"]]
    assert {path.name for path in types.iterdir()} == {
        "index.json",
        *(row["directory"] for row in rows.values()),
    }
    projected_files = {"descriptor.json", "bindings.rs", "bindings.py", "bindings.hpp"}
    for type_id, row in rows.items():
        directory = row["directory"]
        assert directory == ("text_message" if type_id == TYPE_ID else type_id)
        bindings = types / directory
        assert bindings.is_dir() and not bindings.is_symlink()
        descriptor_path = bindings / "descriptor.json"
        descriptor = json.loads(descriptor_path.read_bytes())
        original = expected[type_id]
        assert set(descriptor) == set(original)
        assert all(
            descriptor[key] == original[key] for key in original if key != "schema"
        )
        assert digest(descriptor_path) == row["descriptor_sha256"]
        if row["status"] == "generated":
            assert "reason" not in row
            lock = json.loads((bindings / "bindings.lock.json").read_bytes())
            assert lock["format"] == "isos.official-bindings.v1"
            assert lock["type_id"] == type_id
            assert lock["descriptor_sha256"] == row["descriptor_sha256"]
            assert set(lock["files"]) == projected_files
            needed = projected_files | {"bindings.lock.json"}
        else:
            assert row["status"] == "descriptor_only"
            reason = (
                "schema_only"
                if set(original) == {"id", "schema"}
                else "unsupported_projection"
            )
            assert row["reason"]["code"] == reason and row["reason"]["message"]
            lock = {"files": {}}
            needed = {"descriptor.json"}
        assert {path.name for path in bindings.iterdir()} == needed
        for name in needed:
            path = bindings / name
            assert path.is_file() and not path.is_symlink()
            sha = digest(path)
            assert inventory["files"][path.relative_to(sdk).as_posix()] == sha
            if name in lock["files"]:
                assert lock["files"][name] == sha
    assert all(rows[type_id]["status"] == "generated" for type_id in PROBES)
    return rows


def exercise_bindings(
    run, cargo: Path, source: Path, work: Path, share: Path, rows: dict
) -> int:
    sdk = share / "sdk"
    types = sdk / "types"
    generated = [row for row in rows.values() if row["status"] == "generated"]
    modules, rust_checks, headers, cpp_checks = [], [], [], []
    for i, row in enumerate(generated):
        type_id = row["type_id"]
        directory = row["directory"]
        module = f"binding_{i}"
        cpp_type = f"isos::bindings::type_{type_id.encode().hex()}"
        modules.append(
            f"#[path = {json.dumps(str(types / directory / 'bindings.rs'))}] mod {module};"
        )
        headers.append(f'#include "{directory}/bindings.hpp"')
        rust_checks.append(
            rf"""
    assert!({module}::Payload::datatype().canonical);
    println!("TYPE\t{{}}\t{{}}\t{{}}", {module}::TYPE_ID,
             {module}::DESCRIPTOR_SHA256, {module}::DESCRIPTOR_JSON);
"""
        )
        cpp_checks.append(
            rf"""
    assert({cpp_type}::Payload::datatype.id == {cpp_type}::TYPE_ID);
    assert({cpp_type}::Payload::datatype.schema_json.empty());
    std::cout << "TYPE\t" << {cpp_type}::TYPE_ID << '\t' << {cpp_type}::DESCRIPTOR_SHA256
              << '\t' << {cpp_type}::DESCRIPTOR_JSON << '\n';
"""
        )
        if type_id in PROBES:
            payload, invalid = PROBES[type_id]
            payload_json = json.dumps(payload, ensure_ascii=False)
            rust_check, cpp_check = TYPED_CHECKS.get(type_id, ("", ""))
            rust_checks.append(
                rf"""
    let input = serde_json::from_str(r#"{payload_json}"#).unwrap();
    let payload = {module}::Payload::from_value(input).unwrap();
    {rust_check}
    println!("PROBE\t{{}}\t{{}}", {module}::TYPE_ID, payload.to_value().unwrap());
"""
            )
            cpp_checks.append(
                rf"""
    {{
        const auto payload = {cpp_type}::Payload::decode_json(R"json({payload_json})json");
        assert(payload);
        {cpp_check}
        std::cout << "PROBE\t" << {cpp_type}::TYPE_ID << '\t' << payload->encode_json() << '\n';
    }}
"""
            )
            for index, value in enumerate(invalid + SCHEMA_REJECTIONS.get(type_id, [])):
                invalid_json = json.dumps(value, ensure_ascii=False)
                rust_checks.append(
                    f'    assert!({module}::Payload::from_value(serde_json::from_str(r#"{invalid_json}"#).unwrap()).is_err());'
                )
                if index < len(invalid):
                    cpp_checks.append(
                        f'    assert(!{cpp_type}::Payload::decode_json(R"json({invalid_json})json"));'
                    )

    smoke = source / "src/bin"
    smoke.mkdir()
    (smoke / "canonical-sdk-proof.rs").write_text(
        "\n".join(
            [
                "#![allow(dead_code)]",
                "extern crate isos_node_interface as island_node_sdk;",
                "use island_node_sdk::Payload as _;",
                *modules,
                "fn main() {",
                r'    println!("CATALOG\t{}", serde_json::json!(island_node_sdk::contracts::all_data_types()));',
                *rust_checks,
                "}",
            ]
        )
    )
    rust = run(
        "rust-binding",
        cargo,
        "run",
        "--frozen",
        "--quiet",
        "--bin",
        "canonical-sdk-proof",
        cwd=source,
    )
    probe_path = work / "probe-payloads.json"
    write_json(
        probe_path,
        {
            type_id: (payload, invalid + SCHEMA_REJECTIONS.get(type_id, []))
            for type_id, (payload, invalid) in PROBES.items()
        },
    )
    python_probe = work / "probe.py"
    python_probe.write_text(
        """
import importlib.util
import json
from pathlib import Path
import sys

types = Path(sys.argv[1])
sys.path.insert(0, sys.argv[2])
from ei.lib.contracts import MANIFEST, load_json, resolve_catalog, source_paths
from ei.lib.node import shared_payload

manifest = load_json(MANIFEST)
resolved = resolve_catalog(manifest, {path: load_json(path) for path in source_paths(manifest)})
contracts = {entry["descriptor"]["id"]: entry["descriptor"] for entry in resolved}
probes = json.loads(Path(sys.argv[3]).read_bytes())
for i, row in enumerate(json.loads((types / "index.json").read_bytes())["types"]):
    directory = types / row["directory"]
    type_id = row["type_id"]
    assert json.loads((directory / "descriptor.json").read_bytes()) == contracts[type_id], type_id
    if row["status"] != "generated":
        continue
    spec = importlib.util.spec_from_file_location(f"binding_{i}", directory / "bindings.py")
    bindings = importlib.util.module_from_spec(spec)
    sys.modules[spec.name] = bindings
    spec.loader.exec_module(bindings)
    assert bindings.CODEC is shared_payload(type_id) and bindings.CODEC.canonical
    print("TYPE", bindings.TYPE_ID, bindings.DESCRIPTOR_SHA256, bindings.DESCRIPTOR_JSON.decode(), sep="\t")
    if type_id in probes:
        payload, rejected = probes[type_id]
        print("PROBE", type_id, json.dumps(bindings.validate(payload)), sep="\t")
        for value in rejected:
            try:
                bindings.validate(value)
            except (ValueError, TypeError):
                continue
            raise AssertionError((type_id, value))
"""
    )
    python = run(
        "python-binding",
        sys.executable,
        "-I",
        "-B",
        python_probe,
        types,
        share / "ei/pkg",
        probe_path,
        extra_env={"ISLAND_MODE": "system", "ISLAND_PREFIX": str(share / "ei")},
    )

    cpp_probe = work / "probe.cpp"
    cpp_probe.write_text(
        "\n".join(
            [
                "#include <cassert>",
                "#include <iostream>",
                *headers,
                "int main() {",
                *cpp_checks,
                "}",
            ]
        )
    )
    cpp_binary = work / "probe"
    run(
        "compile-cpp",
        "c++",
        "-std=c++17",
        "-Wall",
        "-Wextra",
        "-Werror",
        "-I",
        types,
        "-I",
        sdk / "include",
        cpp_probe,
        "-o",
        cpp_binary,
    )
    cpp = run("cpp-binding", cpp_binary)
    expected = {
        row["type_id"]: (
            row["descriptor_sha256"],
            (types / row["directory"] / "descriptor.json").read_text(),
        )
        for row in generated
    }
    for output in (rust, python, cpp):
        descriptors, values = {}, {}
        catalog = None
        for line in output.stdout.splitlines():
            if line.startswith("CATALOG\t"):
                assert output is rust and catalog is None
                catalog = json.loads(line.split("\t", 1)[1])
                continue
            tag, type_id, body = line.split("\t", 2)
            if tag == "TYPE":
                assert type_id not in descriptors
                descriptors[type_id] = tuple(body.split("\t", 1))
            else:
                assert tag == "PROBE" and type_id not in values
                values[type_id] = json.loads(body)
        assert descriptors == expected
        expected_values = {type_id: value for type_id, (value, _) in PROBES.items()}
        assert json.dumps(values, sort_keys=True) == json.dumps(
            expected_values, sort_keys=True
        )
        if output is rust:
            assert len(catalog) == len(rows)
            assert {descriptor["id"]: descriptor for descriptor in catalog} == {
                type_id: json.loads(
                    (types / row["directory"] / "descriptor.json").read_bytes()
                )
                for type_id, row in rows.items()
            }
    return len(generated)


def qualify(product: Path, evidence: Path, cargo: Path, workspace: Path) -> None:
    assert workspace.is_mount() and not any(workspace.iterdir()), "checkout is visible"
    assert all(
        not path.is_relative_to(workspace)
        for path in (product, evidence, cargo, Path(__file__).resolve())
    ), "qualification requires inputs outside the masked checkout"
    links = json.loads(subprocess.check_output(["ip", "-j", "link"]))
    assert len(links) == 1 and links[0]["ifname"] == "lo" and "UP" in links[0]["flags"]
    assert cargo.name == "cargo" and (cargo.parent / "rustc").is_file(), (
        "pass the real toolchain cargo executable, not a rustup proxy"
    )
    evidence.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="offline-sdk-") as temp:
        work = Path(temp)
        run_checks(product, evidence, cargo, work)


def run_checks(product: Path, evidence: Path, cargo: Path, work: Path) -> None:
    home = work / "home"
    cargo_home = work / "cargo"
    target = work / "target"
    for directory in (home, cargo_home):
        directory.mkdir()
    assert not any(cargo_home.iterdir()) and not target.exists()
    launcher = product / "bin/isos"
    share = product / "share/isos"
    sdk = share / "sdk"
    rust_sdk = sdk / "rust"
    official = sdk / "types/text_message"
    env = {
        "HOME": str(home),
        "ISOS_HOME": str(work / "isos"),
        "PATH": os.pathsep.join(
            str(path) for path in (launcher.parent, cargo.parent, "/usr/bin", "/bin")
        ),
        "LANG": "C.UTF-8",
        "CARGO_HOME": str(cargo_home),
        "CARGO_TARGET_DIR": str(target),
        "CARGO_BUILD_JOBS": "2",
        "RUSTC": str(cargo.parent / "rustc"),
    }
    trace = []

    def run(label, *args, ok=True, cwd=work, extra_env=None):
        result = subprocess.run(
            args,
            cwd=cwd,
            env=env | (extra_env or {}),
            check=False,
            capture_output=True,
            text=True,
            timeout=300,
        )
        trace.append(
            {
                "step": label,
                "argv": [str(arg) for arg in args],
                "exit_code": result.returncode,
            }
        )
        write_json(evidence / "commands.json", trace)
        (evidence / f"{label}.log").write_text(result.stdout + result.stderr)
        assert (result.returncode == 0) == ok, (label, result.stdout, result.stderr)
        return result

    release = json.loads((product / "RELEASE.json").read_bytes())
    inventory_path = sdk / "SDK.json"
    inventory = json.loads(inventory_path.read_bytes())
    inventory_sha = digest(inventory_path)
    assert release["authoring_sdk_sha256"] == inventory_sha
    assert inventory["source_commit"] == release["source_commit"]
    assert inventory["product_version"] == release["product_version"]
    rows = binding_catalog(sdk, share / "contract", inventory)
    index = sdk / "types/index.json"
    descriptor = (official / "descriptor.json").read_bytes()
    descriptor_sha = rows[TYPE_ID]["descriptor_sha256"]
    shutil.copyfile(inventory_path, evidence / "SDK.json")
    shutil.copyfile(index, evidence / "types-index.json")
    shutil.copyfile(official / "bindings.lock.json", evidence / "bindings.lock.json")
    shutil.copyfile(official / "descriptor.json", evidence / "descriptor.json")

    listing = json.loads(run("sdk-list", launcher, "pkg", "sdk", "--json").stdout)
    assert Path(listing["sdk_root"]) == sdk and Path(listing["index_path"]) == index
    assert listing["types"] == list(rows.values())
    descriptor_only = next(
        row for row in rows.values() if row["status"] == "descriptor_only"
    )
    for label, selected in [
        ("generated", rows[TYPE_ID]),
        ("descriptor-only", descriptor_only),
    ]:
        query = run(
            f"sdk-{label}", launcher, "pkg", "sdk", selected["type_id"], "--json"
        )
        assert json.loads(query.stdout) == listing | {"types": [selected]}
    run(
        "sdk-unknown",
        launcher,
        "pkg",
        "sdk",
        "unknown_payload@v0.1",
        "--json",
        ok=False,
    )

    clone = work / "tampered-release"
    clone_manager = clone / "libexec/isos"
    clone_manager.parent.mkdir(parents=True)
    shutil.copy2(product / "libexec/isos", clone_manager)
    shutil.copyfile(product / "RELEASE.json", clone / "RELEASE.json")
    clone_sdk = clone / "share/isos/sdk"
    shutil.copytree(sdk / "types", clone_sdk / "types")
    shutil.copyfile(inventory_path, clone_sdk / "SDK.json")
    for label, arguments, changed in [
        ("index", [], clone_sdk / "types/index.json"),
        ("type", [TYPE_ID], clone_sdk / "types/text_message/bindings.rs"),
    ]:
        original = changed.read_bytes()
        changed.write_bytes(original + b"\n")
        rejected = run(
            f"sdk-tampered-{label}",
            clone_manager,
            "pkg",
            "sdk",
            *arguments,
            "--json",
            ok=False,
        )
        assert (
            "official authoring SDK file differs from its inventory" in rejected.stderr
        )
        assert not rejected.stdout
        changed.write_bytes(original)

    source = work / "rust-binding-probe"
    (source / "src").mkdir(parents=True)
    (source / ".cargo").mkdir()
    (source / "Cargo.toml").write_text(
        f"""[workspace]
[package]
name = "isos-sdk-proof"
version = "0.1.0"
edition = "2024"
publish = false
[dependencies]
isos-node-interface = {{ path = {json.dumps(str(rust_sdk / "crates/isos-node-interface"))} }}
serde = {{ version = "1", features = ["derive"] }}
serde_json = "1"
"""
    )
    (source / ".cargo/config.toml").write_text(
        '[net]\noffline = true\n[source.crates-io]\nreplace-with = "isos-official-vendor"\n'
        '[source.isos-official-vendor]\n'
        f'directory = {json.dumps(str(rust_sdk / "vendor"))}\n'
    )
    shutil.copyfile(rust_sdk / "scaffold-Cargo.lock", source / "Cargo.lock")
    run("cargo-version", cargo, "--version")
    manifest = tomllib.loads((source / "Cargo.toml").read_text())
    assert (
        Path(manifest["dependencies"]["isos-node-interface"]["path"]).resolve()
        == (rust_sdk / "crates/isos-node-interface").resolve()
    )
    config = tomllib.loads((source / ".cargo/config.toml").read_text())
    vendor = [
        Path(item["directory"])
        for item in config["source"].values()
        if "directory" in item
    ]
    assert [path.resolve() for path in vendor] == [rust_sdk / "vendor"], config
    scaffold_lock = (source / "Cargo.lock").read_bytes()
    assert scaffold_lock == (rust_sdk / "scaffold-Cargo.lock").read_bytes()
    for name in ("Cargo.toml", "Cargo.lock", ".cargo/config.toml"):
        shutil.copyfile(source / name, evidence / Path(name).name)
    package_source = work / "package"
    archive_dir = work / "built"
    run(
        "new-native",
        launcher,
        "pkg",
        "new",
        PACKAGE,
        "--interface",
        "isos_node_v1",
        "--output",
        package_source,
    )
    run(
        "build-native",
        launcher,
        "pkg",
        "build",
        "--source",
        package_source,
        "--output",
        archive_dir,
        "--version",
        VERSION,
    )

    generated_count = exercise_bindings(run, cargo, source, work, share, rows)
    assert (source / "Cargo.lock").read_bytes() == scaffold_lock
    for cache in (
        "registry/index",
        "registry/cache",
        "registry/src",
        "git/db",
        "git/checkouts",
    ):
        assert not (cargo_home / cache).exists()

    shadow = work / "shadow.json"
    write_json(
        shadow, json.loads(descriptor) | {"purpose": "A conflicting package definition"}
    )
    shadow_output = work / "shadow-bindings"
    rejection = run(
        "canonical-shadow",
        launcher,
        "pkg",
        "bindings",
        shadow,
        "--output",
        shadow_output,
        ok=False,
    )
    assert (
        "canonical datatype requires the existing SDK contract" in rejection.stderr
        or f"invalid data type descriptor: {TYPE_ID}" in rejection.stderr
    ), rejection.stderr
    assert not shadow_output.exists()

    package_release = archive_dir / "release.json"
    archive = archive_dir / "payload.tar.gz"
    candidate = json.loads(package_release.read_bytes())
    assert (candidate["id"], candidate["version"]) == (PACKAGE, VERSION)
    assert TYPE_ID not in {
        item["id"] for item in candidate["node_contributions"]["data_types"]
    }
    [asset] = candidate["assets"]
    assert (asset["sha256"], asset["size_bytes"]) == (
        digest(archive),
        archive.stat().st_size,
    )
    shutil.rmtree(source)
    shutil.rmtree(package_source)
    run("verify-native", launcher, "pkg", "verify", package_release, archive)
    install = (
        launcher,
        "pkg",
        "install",
        "--manifest",
        package_release,
        "--asset",
        archive,
        "--allow-unapproved",
    )
    preview = run("preview-native", *install, ok=False)
    plan = json.loads(preview.stdout)
    assert plan["download_bytes"] == 0 and "--approve-plan" in preview.stderr
    run("install-native", *install, "--approve-plan", plan["approval"])
    receipt_path = (
        Path(env["ISOS_HOME"])
        / "data/isos/state/packages"
        / PACKAGE
        / VERSION
        / "receipt.json"
    )
    receipt = json.loads(receipt_path.read_bytes())
    assert (receipt["id"], receipt["version"], receipt["asset_sha256"]) == (
        PACKAGE,
        VERSION,
        asset["sha256"],
    )
    assert receipt.get("source_checkout") is None and receipt.get("local_link") is None
    assert not source.exists()
    shutil.copyfile(package_release, evidence / "release.json")
    shutil.copyfile(receipt_path, evidence / "receipt.json")
    write_json(
        evidence / "result.json",
        {
            "checkout_masked": True,
            "loopback_only": True,
            "cargo_home_initially_empty": True,
            "authoring_sdk_sha256": inventory_sha,
            "manager_sha256": digest(product / "libexec/isos"),
            "source_commit": release["source_commit"],
            "type_id": TYPE_ID,
            "descriptor_sha256": descriptor_sha,
            "types_index_sha256": digest(index),
            "canonical_type_count": len(rows),
            "compiled_binding_count": generated_count,
            "representative_payloads": sorted(PROBES),
            "payload_roundtrips": ["rust", "python", "cpp"],
            "canonical_shadow_rejected": True,
            "sdk_tampering_rejected": True,
            "package_asset_sha256": asset["sha256"],
            "installed_receipt_sha256": digest(receipt_path),
        },
    )


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--product-prefix", type=Path, required=True)
    parser.add_argument("--evidence", type=Path, required=True)
    parser.add_argument("--workspace", type=Path, required=True)
    parser.add_argument("--cargo", type=Path, required=True)
    args = parser.parse_args()
    prefix = args.product_prefix.resolve(strict=True)
    product = prefix
    if not (product / "RELEASE.json").is_file():
        product = (prefix / "current").resolve(strict=True)
        assert product.is_relative_to(prefix / "releases"), (
            "current escapes the release store"
        )
    qualify(
        product,
        args.evidence.resolve(),
        args.cargo.resolve(strict=True),
        args.workspace.resolve(strict=True),
    )


if __name__ == "__main__":
    main()
