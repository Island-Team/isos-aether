"""A clean source tree builds sealed JSON resources; runtime never compiles them."""

from __future__ import annotations

import json
import shutil
import subprocess
import sys
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def clean_contract(checkout):
    source = ROOT / "contract"
    pins = json.loads((source / "manifest.lock.json").read_text())
    generated = {
        item["path"]
        for item in pins["artifacts"]
        if item["catalog"]
        in {
            "actions-runtime-schemas",
            "body-runtime-schemas",
            "world-runtime-schemas",
            "eos-schema-manifest",
            "north-http-description",
            "isos-client-schema",
        }
    }
    assert {path for path in generated if path.startswith("schemas/isos/")} == {
        "schemas/isos/client-models.v0.1.10.json",
        "schemas/isos/packages-models.v0.1.5.json",
        "schemas/isos/text-monitor.v0.3.0.json",
        "schemas/isos/monitor-models.v0.2.0.json",
        "schemas/isos/model-request-trace.v0.1.0.json",
    }

    def exclude(directory, names):
        base = Path(directory).relative_to(source)
        return [name for name in names if (base / name).as_posix() in generated]

    shutil.copytree(source, checkout, ignore=exclude)
    return generated


def include_client_generator(checkout):
    typescript = ROOT / "ui/node_modules/typescript"
    deps = checkout / "ui/node_modules"
    deps.mkdir(parents=True)
    (deps / "typescript").symlink_to(typescript, target_is_directory=True)
    shutil.copy2(ROOT / "ui/package.json", checkout / "ui/package.json")


def test_clean_source_build_and_installed_resource_loading(tmp_path):
    source = tmp_path / "source"
    checkout = source / "contract"
    generated = clean_contract(checkout)
    scripts = source / "scripts"
    shutil.copytree(ROOT / "scripts", scripts)
    include_client_generator(source)
    checker = [sys.executable, str(scripts / "check_contract_catalog.py")]
    missing = subprocess.run(checker, check=False, capture_output=True, text=True)
    assert missing.returncode != 0
    assert "Build" in missing.stderr
    assert not any((checkout / name).exists() for name in generated)

    output = source / "data/generated/contracts/installer/schemas"
    for name in ("generate_eos_contracts.py", "generate_north_http_openapi.py"):
        command = [sys.executable, str(scripts / name)]
        subprocess.run(command, check=True, capture_output=True, text=True)
        subprocess.run(
            [*command, "--check"], check=True, capture_output=True, text=True
        )
    for options in ([], ["--check"]):
        subprocess.run(
            ["node", str(scripts / "generate_client_contracts.mjs"), *options],
            check=True,
            capture_output=True,
            text=True,
        )
    subprocess.run(checker, check=True, capture_output=True, text=True)
    assert not any((checkout / name).exists() for name in generated)
    assert all(
        (output / Path(name).relative_to("schemas")).is_file() for name in generated
    )

    installed = tmp_path / "installed/share/isos/contract"
    installed.parent.mkdir(parents=True)
    subprocess.run(
        [
            sys.executable,
            str(scripts / "stage_install_contracts.py"),
            "--source",
            str(checkout),
            "--generated-schemas",
            str(output),
            "--output",
            str(installed),
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    assert all((installed / name).is_file() for name in generated)
    # This exercises the installed resource/manifest loader without a source
    # fallback. Any attempt to invoke a compiler or child process must fail.
    runtime = """
import sys
from pathlib import Path, PurePosixPath
from unittest.mock import patch
from ei.lib.resources import SharedResources, require_eos_contracts
from ei.lib.contract_integrity import load_json
root = Path(sys.argv[1])
resources = SharedResources((root,), {
    PurePosixPath(path.relative_to(root).as_posix()): path
    for path in root.rglob('*') if path.is_file()
})
with patch('subprocess.run', side_effect=AssertionError('runtime must not compile')):
    require_eos_contracts(resources)
    schema = load_json(resources, 'schemas/actions/arm_movej.v1.json')
    assert schema['$id'] == 'egia.contracts.actions.arm_movej.v1'
"""
    subprocess.run(
        [sys.executable, "-c", runtime, str(installed)],
        cwd=ROOT,
        check=True,
        capture_output=True,
        text=True,
    )
    altered = installed / "schemas/actions/arm_movej.v1.json"
    schema = json.loads(altered.read_text())
    schema["properties"]["reference"]["enum"].append("unreviewed")
    altered.write_text(json.dumps(schema))
    rejected = subprocess.run(
        [sys.executable, "-c", runtime, str(installed)],
        cwd=ROOT,
        check=False,
        capture_output=True,
        text=True,
    )
    assert rejected.returncode != 0
    assert (
        "digest" in rejected.stderr.lower() or "fingerprint" in rejected.stderr.lower()
    )


def test_source_packaging_builds_resources_and_no_build_rejects_missing_or_modified(
    tmp_path,
):
    import os

    root = tmp_path / "source"
    root.mkdir()
    contract = root / "contract"
    generated = clean_contract(contract)
    scripts = root / "scripts"
    scripts.mkdir()
    include_client_generator(root)
    for name in (
        "generate_client_contracts.mjs",
        "generate_eos_contracts.py",
        "generate_north_http_openapi.py",
        "stage_install_contracts.py",
        "proto_schema.py",
        "contract_manifest.py",
        "check_contract_catalog.py",
        "shared_contracts.py",
    ):
        shutil.copy2(ROOT / "scripts" / name, scripts / name)
    tools = tmp_path / "tools"
    tools.mkdir()
    python = tools / "python3.12"
    python.write_text('#!/bin/sh\nexec "' + sys.executable + '" -S "$@"\n')
    python.chmod(0o755)
    # Only replace environment preparation: the real generator and checker run.
    uv = tools / "uv"
    uv.write_text(
        '#!/bin/sh\n[ "$1" = sync ] && exit 0\nwhile [ "$1" != python ]; do shift; done\nshift\nexec "'
        + sys.executable
        + '" "$@"\n'
    )
    uv.chmod(0o755)
    fragment = (
        (ROOT / "install.sh")
        .read_text()
        .split("# Prepare EOS contract resources for source packaging.", 1)[1]
        .split("# End EOS contract resource preparation.", 1)[0]
    )
    env = {
        **os.environ,
        "ROOT": str(root),
        "BUNDLE": "",
        "EI_PYTHON": str(python),
        "BUILD": "0",
        "PATH": str(tools) + os.pathsep + os.environ["PATH"],
    }

    def package(build):
        return subprocess.run(
            ["bash", "-eu", "-c", fragment],
            env={**env, "BUILD": str(build)},
            check=False,
            capture_output=True,
            text=True,
        )

    assert package(0).returncode != 0
    assert not any((contract / name).exists() for name in generated)
    result = package(1)
    assert result.returncode == 0, result.stderr
    assert package(0).returncode == 0
    generated_schemas = root / "data/generated/contracts/installer/schemas"
    assert not any((contract / name).exists() for name in generated)
    (contract / "obsolete.json").write_text("{}")

    def stage(name):
        return subprocess.run(
            [
                sys.executable,
                str(scripts / "stage_install_contracts.py"),
                "--source",
                str(contract),
                "--generated-schemas",
                str(generated_schemas),
                "--output",
                str(root / name),
            ],
            capture_output=True,
            text=True,
            check=False,
        )

    result = stage("release")
    assert result.returncode == 0, result.stderr
    assert not (root / "release/obsolete.json").exists()
    assert (root / "release/schemas/actions/arm_movej.v1.json").is_file()
    assert (root / "release/schemas/north-http.openapi.json").is_file()
    for filename in ("client-models.v0.1.10.json", "text-monitor.v0.3.0.json"):
        client = generated_schemas / "isos" / filename
        assert (root / "release/schemas/isos" / client.name).is_file()
        original_client = client.read_bytes()
        client.unlink()
        assert stage(f"missing-client-{filename}").returncode != 0
        client.write_bytes(original_client)
    openapi = generated_schemas / "north-http.openapi.json"
    openapi.write_text("{}")
    assert stage("damaged-release").returncode != 0

    item = generated_schemas / "actions/arm_movej.v1.json"
    original = item.read_bytes()
    item.unlink()
    assert package(0).returncode != 0
    assert not item.exists()
    item.write_bytes(original.replace(b"arm.movej", b"bad.movej"))
    assert package(0).returncode != 0
    assert b"bad.movej" in item.read_bytes()
    # Rewriting an internally consistent manifest cannot replace reviewed pins.
    subprocess.run(
        [
            sys.executable,
            str(scripts / "contract_manifest.py"),
            "--root",
            str(generated_schemas),
            "--output",
            str(generated_schemas / "eos.manifest.json"),
        ],
        check=True,
        capture_output=True,
        text=True,
    )
    sealed = package(0)
    assert sealed.returncode != 0
    assert "reviewed contract lock" in sealed.stderr
    result = package(1)
    assert result.returncode == 0, result.stderr
    assert item.read_bytes() == original
