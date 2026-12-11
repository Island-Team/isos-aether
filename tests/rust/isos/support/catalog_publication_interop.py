"""Build one exact IsOS archive and consume Island-port's signed v2 review output."""

import argparse
import base64
import hashlib
import json
import os
import subprocess
import uuid
from pathlib import Path

PACKAGE = "vendor/isos-catalog-camera"
VERSION = "0.2.8"
REPOSITORY = "https://github.com/vendor/isos-catalog-camera"


def command(arguments, *, home, cwd, successful=True):
    env = {
        key: value
        for key, value in os.environ.items()
        if not key.startswith(("ISOS_", "GIT_"))
    }
    env.update(
        ISOS_HOME=str(home), GIT_CONFIG_NOSYSTEM="1", GIT_CONFIG_GLOBAL="/dev/null"
    )
    output = subprocess.run(
        arguments, cwd=cwd, env=env, capture_output=True, check=False
    )
    assert (output.returncode == 0) == successful, (
        arguments,
        output.stdout.decode(errors="replace"),
        output.stderr.decode(errors="replace"),
    )
    return output


def package(arguments, *args, successful=True, author=False):
    return command(
        (arguments.isos, "pkg", *args),
        cwd=arguments.fixture,
        home=arguments.fixture / ("author-home" if author else "consumer-home"),
        successful=successful,
    )


def read(path):
    return json.loads(path.read_bytes())


def write(path, value):
    path.write_text(json.dumps(value, indent=2) + "\n", encoding="utf-8")


def sha256(path):
    with path.open("rb") as stream:
        return hashlib.file_digest(stream, "sha256").hexdigest()


def prepare(arguments):
    fixture = arguments.fixture
    fixture.mkdir(mode=0o700, parents=True)
    source = fixture / "source"
    bundle = fixture / "bundle"
    home = fixture / "author-home"
    package(
        arguments, "new", PACKAGE, "--interface", "isos_node_v1", "--output", source, author=True
    )
    authored = source / "isos-package.toml"
    metadata = (
        'description = "Offline catalog publication test camera"\n'
        'license = "Apache-2.0"\n'
        f"source_url = {json.dumps(REPOSITORY)}\n"
    )
    text = authored.read_text(encoding="utf-8")
    authored.write_text(text.replace("[package]\n", "[package]\n" + metadata, 1), encoding="utf-8")
    command(("git", "init", "--quiet"), home=home, cwd=source)
    command(("git", "add", "."), home=home, cwd=source)
    command(
        (
            "git",
            "-c",
            "user.name=Publication Fixture",
            "-c",
            "user.email=offline@example.invalid",
            "-c",
            "commit.gpgSign=false",
            "commit",
            "--quiet",
            "-m",
            "Author catalog fixture",
        ),
        home=home,
        cwd=source,
    )
    package(
        arguments,
        "build",
        "--source",
        source,
        "--output",
        bundle,
        "--version",
        VERSION,
        author=True,
    )
    manifest_path = bundle / "release.json"
    manifest = read(manifest_path)
    assert (manifest["id"], manifest["version"], manifest["source_url"]) == (
        PACKAGE,
        VERSION,
        REPOSITORY,
    )
    assert not manifest["dependencies"]
    assert (
        manifest["source_commit"]
        == command(("git", "rev-parse", "HEAD"), home=home, cwd=source)
        .stdout.decode()
        .strip()
    )
    (asset,) = manifest["assets"]
    archive = bundle / "payload.tar.gz"
    assert asset["sha256"] == sha256(archive)
    assert asset["size_bytes"] == archive.stat().st_size
    print(manifest_path)


def consume(arguments):
    fixture = arguments.fixture
    port = arguments.port_export
    manifest = read(fixture / "bundle/release.json")
    archive = fixture / "bundle/payload.tar.gz"
    identifier, version = manifest["id"], manifest["version"]
    (lineage,) = (
        str(uuid.UUID(value.removeprefix("isos.package-uuid.")))
        for value in manifest["contracts"]
        if value.startswith("isos.package-uuid.")
    )
    asset = manifest["assets"][0]
    signer = read(port / "publication-signer.json")
    source = signer["source_id"]
    assert (
        signer["key_id"]
        == hashlib.sha256(bytes.fromhex(signer["public_key"])).hexdigest()
    )
    envelope = port / "signed-v2.json"
    payload = base64.b64decode(read(envelope)["data"]["payload"], validate=True)
    snapshot = json.loads(payload)
    assert snapshot["schema_version"] == 2 and snapshot["source_id"] == source
    assert manifest in snapshot["releases"]
    history = next(
        (row for row in snapshot["package_names"] if row["uuid"] == lineage), None
    )
    if history is not None:
        assert {"id": identifier, "version": version} in history["releases"]
    assert not (fixture / "consumer-home").exists()
    # The producer publishes the independently reviewed member fixture under
    # the test Center ID and the IsOS-built developer fixture under its own ID.
    namespaces = sorted({source, identifier.split("/")[0]})
    package(
        arguments,
        "sources",
        "add",
        source,
        "https://fixture.invalid",
        "--public-key",
        signer["public_key"],
        *(value for namespace in namespaces for value in ("--namespace", namespace)),
        "--index-schema",
        "2",
        "--refresh-interval-seconds",
        "0",
    )
    imported = json.loads(
        package(arguments, "index", "import", source, envelope).stdout
    )
    assert imported["revision"] == snapshot["revision"]
    write(fixture / "import.json", imported)
    search = json.loads(
        package(
            arguments,
            "index",
            "search",
            source,
            identifier,
            "--owner",
            "eos",
            "--contribution",
            "node",
            "--compatible-only",
        ).stdout
    )
    (hit,) = search["items"]
    assert (hit["id"], hit["version"], hit["availability"]["state"]) == (
        identifier,
        version,
        "compatible",
    )
    write(fixture / "search.json", search)
    details = json.loads(
        package(arguments, "index", "info", source, identifier, version).stdout
    )
    assert details["release"] == manifest
    write(fixture / "detail.json", details)

    install = ("install", f"{lineage}@{version}", "--center", source, "--uuid-store")
    verify = ("identity", "verify", lineage, version)
    preview = json.loads(
        package(arguments, *install, "--asset", archive, successful=False).stdout
    )
    assert preview["uuid_store"] and preview["download_bytes"] == 0
    (planned,) = preview["packages"]
    assert not planned["installed"] and (planned["id"], planned["version"]) == (
        identifier,
        version,
    )
    assert planned["release"]["source_commit"] == manifest["source_commit"]
    assert planned["release"]["assets"][0]["sha256"] == asset["sha256"]
    origin = preview["center"]
    assert origin["source"] == source and origin["key_id"] == signer["key_id"]
    assert origin["revision"] == snapshot["revision"]
    assert origin["snapshot_sha256"] == hashlib.sha256(payload).hexdigest()
    write(fixture / "preview.json", preview)
    package(arguments, *verify, successful=False)
    approved = ("--approve-plan", preview["approval"])
    altered = fixture / "altered.tar.gz"
    original = bytearray(archive.read_bytes())
    original[-1] ^= 1
    altered.write_bytes(original)
    rejected = package(
        arguments, *install, "--asset", altered, *approved, successful=False
    )
    assert f"Reinstall or relink {identifier}@{version}" in rejected.stderr.decode(), (
        rejected
    )
    (fixture / "altered-rejection.log").write_bytes(rejected.stderr)
    package(arguments, *verify, successful=False)

    package(arguments, *install, "--asset", archive, *approved)
    receipt = json.loads(package(arguments, *verify).stdout)
    assert (receipt["id"], receipt["version"], receipt["package_uuid"]) == (
        identifier,
        version,
        lineage,
    )
    assert receipt["center"] == origin
    assert receipt["source_kind"] == "approved_catalog"
    assert receipt["asset_sha256"] == asset["sha256"] == sha256(archive)
    assert receipt["release_sha256"] == details["receipt_manifest_sha256"]
    authority = json.loads(package(arguments, "identity", "authority", lineage).stdout)
    assert (
        authority["root"]
        == authority["current"]
        == {"source": source, "key_id": signer["key_id"]}
    )
    write(fixture / "receipt.json", receipt)
    write(fixture / "authority.json", authority)
    print(json.dumps(receipt, indent=2))


def main():
    runner = argparse.ArgumentParser(description=__doc__)
    runner.add_argument("operation", choices=("prepare", "consume"))
    runner.add_argument("fixture", type=Path)
    runner.add_argument("isos", type=Path)
    runner.add_argument("--port-export", type=Path)
    args = runner.parse_args()
    args.fixture = args.fixture.resolve()
    args.isos = args.isos.resolve(strict=True)
    if args.operation == "consume":
        if args.port_export is None:
            runner.error("consume requires --port-export")
        args.port_export = args.port_export.resolve(strict=True)
        consume(args)
    else:
        prepare(args)


if __name__ == "__main__":
    main()
