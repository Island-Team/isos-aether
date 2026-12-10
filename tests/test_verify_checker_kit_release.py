"""Exercise the release gate against two complete synthetic hosted artifacts."""

import hashlib
import io
import json
import shutil
import subprocess
import sys
import tarfile
import zipfile
from pathlib import Path

import pytest
from scripts.seal_checker_kit import file_record, seal

ARCHES = {"x86_64": ("amd64", 62), "aarch64": ("arm64", 183)}
VERSION = "0.2.3"
COMMIT = "a" * 40
RUN_OWNERS = ("ei", "eos-primary")
PACKAGE = "test/echo"
PACKAGE_VERSION = "0.2.0"
NODE = "ei/cognition/pkg_test_echo/echo"
GATE = (Path(__file__).resolve().parents[1] / "scripts" / "verify_checker_kit_release.py")


def sha(data):
    return hashlib.sha256(data).hexdigest()


def encode(document, *, pretty=False):
    return json.dumps(
        document,
        ensure_ascii=False,
        sort_keys=True,
        indent=2 if pretty else None,
        separators=None if pretty else (",", ":"),
    ).encode()


def write(path, data):
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    return path


def write_json(path, document):
    return write(path, encode(document))


def read_json(path):
    return json.loads(path.read_bytes())


def tarball(path, files):
    path.parent.mkdir(parents=True, exist_ok=True)
    with tarfile.open(path, "w:gz", format=tarfile.USTAR_FORMAT) as archive:
        directories = {
            parent for name in files for parent in Path(name).parents if parent.parts
        }
        for directory in sorted(directories):
            member = tarfile.TarInfo(directory.as_posix())
            member.mode = 0o755
            member.type = tarfile.DIRTYPE
            archive.addfile(member)
        for name, data in sorted(files.items()):
            member = tarfile.TarInfo(name)
            member.size = len(data)
            member.mode = (
                0o755
                if name.startswith(("bin/", "libexec/"))
                or name in ("runtime/bin/python3.12", "runtime/lib/loader.so")
                else 0o644
            )
            archive.addfile(member, io.BytesIO(data))
    return path


def tar_files(path):
    with tarfile.open(path, "r:gz") as archive:
        return {
            member.name: archive.extractfile(member).read()
            for member in archive
            if member.isfile()
        }


def sidecar(path):
    return write(
        path.with_name(path.name + ".sha256"),
        f"{sha(path.read_bytes())}  {path.name}\n".encode(),
    )


def elf(arch):
    header = bytearray(64)
    header[:7] = b"\x7fELF\x02\x01\x01"
    header[16:18] = (2).to_bytes(2, "little")
    header[18:20] = ARCHES[arch][1].to_bytes(2, "little")
    header[20:24] = (1).to_bytes(4, "little")
    header[52:54] = len(header).to_bytes(2, "little")
    return bytes(header)


def prepare_product(folder, arch, identity):
    files = {
        "VERSION": f"{VERSION}\n".encode(),
        "RELEASE.json": identity,
        "bin/isos": b"#!/bin/sh\nexit 0\n",
        "share/isos/ei/pkg/ei/__init__.py": b"# fixture EI SDK\n",
    }
    for name in (
        "isos",
        "aether-profile",
        "aether-runtime",
        "aether-server",
        "libaether_runtime.so",
    ):
        files[f"libexec/{name}"] = elf(arch) + name.encode()
    files["MANIFEST.sha256"] = "".join(
        f"{sha(data)}  {name}\n" for name, data in sorted(files.items())
    ).encode()
    bundle = tarball(folder / f"isos-{VERSION}-linux-{arch}.tar.gz", files)
    sidecar(bundle)
    return bundle, sha(files["libexec/isos"]), files


def prepare_kit(work, output, arch, release):
    runtime = work / "runtime"
    sources = work / "sources"
    machine = ARCHES[arch][0]
    packages = [
        {"name": "glibc", "version": "2.39-1"},
        {"name": "python3.12", "version": "3.12.3-1"},
    ]
    glibc = {
        "architecture": machine,
        "name": "libc6",
        "version": "2.39-1",
        "source_package": packages[0],
    }
    python = {
        "architecture": machine,
        "name": "python3.12-minimal",
        "version": "3.12.3-1",
        "source_package": packages[1],
    }
    write(runtime / "bin/python3.12", elf(arch) + b"cpython")
    write(runtime / "lib/loader.so", elf(arch) + b"loader")
    write(runtime / "lib/libc.so.6", elf(arch) + b"libc")
    stdlib = b"# a synthetic Python standard-library file\n"
    with zipfile.ZipFile(runtime / "lib/python312.zip", "w") as archive:
        archive.writestr("encodings/__init__.py", stdlib)
    runtime_records = [
        {
            **file_record(runtime / name, name),
            **({"binary_package": package, "source_path": origin} if package else {}),
        }
        for name, package, origin in [
            ("bin/python3.12", python, "/usr/bin/python3.12"),
            ("lib/libc.so.6", glibc, "/usr/lib/libc.so.6"),
            ("lib/loader.so", glibc, "/usr/lib/loader.so"),
            ("lib/python312.zip", None, None),
        ]
    ]
    stdlib_record = {
        "path": "encodings/__init__.py",
        "size_bytes": len(stdlib),
        "sha256": sha(stdlib),
        "source_path": "/usr/lib/python3.12/encodings/__init__.py",
        "binary_package": python,
    }
    notices = [
        file_record(write(work / name, b"Synthetic license notice.\n"), name)
        for name in [
            "notices/common-licenses/LGPL-2.1",
            "notices/packages/libc6.copyright",
            "notices/packages/python3.12-minimal.copyright",
        ]
    ]
    inventory = write_json(
        work / "runtime-inventory.json",
        {
            "schema_version": 1,
            "architecture": arch,
            "source_commit": COMMIT,
            "distribution": {
                "id": "ubuntu",
                "version_codename": "noble",
                "version_id": "24.04",
            },
            "source_packages": packages,
            "binary_packages": [glibc, python],
            "runtime_files": runtime_records,
            "stdlib_entries": [stdlib_record],
            "notices": notices,
        },
    )
    index = []
    for package in packages:
        name, version = package["name"], package["version"]
        payload = f"{name}_{version}.debian.tar.xz"
        member = write(
            sources / name / payload, f"fixture sources for {name}\n".encode()
        )
        record = file_record(member, f"{name}/{payload}")
        descriptor = f"{name}/{name}_{version}.dsc"
        descriptor_contents = (
            "-----BEGIN PGP SIGNED MESSAGE-----\nHash: SHA256\n\n"
            f"Format: 3.0 (quilt)\nSource: {name}\nVersion: {version}\nChecksums-Sha256:\n"
            f" {record['sha256']} {record['size_bytes']} {payload}\n"
            "-----BEGIN PGP SIGNATURE-----\n\nZml4dHVyZQ==\n-----END PGP SIGNATURE-----\n"
        ).encode()
        descriptor_record = file_record(
            write(sources / descriptor, descriptor_contents), descriptor
        )
        index.append(
            {**package, "descriptor": descriptor, "files": [record, descriptor_record]}
        )
    write_json(
        sources / "sources.json", {"schema_version": 1, "source_packages": index}
    )
    seal(release, runtime, inventory, sources, output)
    return runtime_records


def write_lifecycle(folder, arch, label, identity, manager_sha, revision, inventory):
    write(folder / "product.json", identity)
    run_id = f"r-{arch}-{label}"
    sessions = {
        owner: f"session-{arch}-{label}-{owner}" for owner in (*RUN_OWNERS, "isos")
    }
    manager = {
        "api_origin": "http://127.0.0.1:17000",
        "ui_url": "http://127.0.0.1:17000/en/isos",
        "executable": f"/tmp/product/releases/{VERSION}/libexec/isos",
        "executable_sha256": manager_sha,
        "isos_version": VERSION,
        "mode": "product",
    }
    processes = []
    for owner in RUN_OWNERS:
        core, state = ("ei", "running") if owner == "ei" else ("eos", "ready")
        health = {
            "core": core,
            "state": state,
            "ok": True,
            "run_id": run_id,
            "revision": revision,
            "session_id": sessions[owner],
            "data_admission_open": True,
            "mock_hardware": "ready",
        }
        processes.append({"id": owner, "core": owner, "state": state, "health": health})
    terminal = {
        "run_id": run_id,
        "outcome": "confirmed",
        "reason_code": None,
        "processes": [
            {"id": owner, "outcome": "confirmed", "reason_code": None}
            for owner in RUN_OWNERS
        ],
    }
    write_json(
        folder / "owner-run.json",
        {
            "run_id": run_id,
            "revision": revision,
            "core_sessions": sessions,
            "attempted": list(RUN_OWNERS),
            "stopped": [],
            "pending": False,
            "eos_instances": ["primary"],
            "package_inventory": inventory,
        },
    )
    write_json(
        folder / "running.json",
        {
            "run_id": run_id,
            "active_revision": revision,
            "saved_revision": revision,
            "state": "running",
            "data_admission_open": True,
            "last_error": None,
            "manager": manager,
            "core_sessions": sessions,
            "processes": processes,
        },
    )
    write_json(
        folder / "stop.json", {"stopped": list(RUN_OWNERS), "terminal": terminal}
    )
    write_json(
        folder / "stopped.json",
        {
            "state": "stopped",
            "run_id": None,
            "active_revision": None,
            "saved_revision": revision,
            "last_error": None,
            "manager": manager,
            "processes": [],
            "terminal": terminal,
        },
    )
    write_json(
        folder / "doctor.json",
        {
            "assets": {"ei": True, "eos": True, "ui": True},
            "mode": "product",
            "manager": "running",
            "isos_version": VERSION,
        },
    )


def prepare_qualification(
    folder, arch, identity, manager_sha, bundle, product_files, kits, runtime
):
    (detached,) = kits.glob("*-provenance.json")
    provenance = read_json(detached)
    asset = provenance["assets"]["runtime"]
    kit_facts = {key: asset[key] for key in ("sha256", "size_bytes")}
    write(folder / "checker-kit-provenance.json", detached.read_bytes())
    write(
        folder / "checker-kit.sha256", (kits / (asset["path"] + ".sha256")).read_bytes()
    )
    for name in ("product.sha256", bundle.name + ".sha256"):
        write(folder / name, (bundle.parent / (bundle.name + ".sha256")).read_bytes())
    write(folder / "installed-release.json", identity)
    write(
        folder / "installed-manifest.log",
        "".join(
            f"{name}: OK\n"
            for name in sorted(product_files)
            if name != "MANIFEST.sha256"
        ).encode(),
    )
    write_json(folder / "network.json", [{"ifname": "lo", "flags": ["LOOPBACK", "UP"]}])
    write(folder / "python-version.txt", b"Python 3.12.3\n")
    graph = {
        "nodes": {
            "eos/primary/hardware/mock/arm": {
                "node_type": "eos.hardware.mock.arm@v0.2"
            },
            "eos/primary/hardware/mock/arm_observer": {
                "node_type": "eos.hardware.mock.arm_observer@v0.2"
            },
        },
        "requirements": {"packages": {}},
    }
    mock_revision = sha(encode(graph, pretty=True))
    pin = {"id": PACKAGE, "version": PACKAGE_VERSION}
    graph["requirements"]["packages"][PACKAGE] = PACKAGE_VERSION
    graph["nodes"][NODE] = {
        "package": pin,
        "node_type": "ei.cognition.pkg_test_echo.echo@v0.2",
    }
    external = folder / "external-package"
    graph_bytes = encode(graph, pretty=True) + b"\n"
    revision = sha(graph_bytes)
    write(external / "external-graph.nodes.json", graph_bytes)
    write_json(external / "external-checker-kit.json", kit_facts)
    descriptor = {
        "schema_version": "0.4.0",
        "check": {
            "entrypoint": "configuration/checker",
            "python": {
                "root": "configuration/runtime",
                "files": [
                    {key: entry[key] for key in ("path", "sha256")} for entry in runtime
                ],
            },
        },
    }
    write_json(external / "external-checker-descriptor.json", descriptor)
    runtime_payload = tar_files(kits / asset["path"])
    package = tarball(
        external / "external-package.tar.gz",
        {
            "configuration/descriptor.json": encode(descriptor),
            **{f"configuration/{name}": data for name, data in runtime_payload.items()},
        },
    )
    release = {
        **pin,
        "assets": [
            {
                "os": "linux",
                "arch": arch,
                "sha256": sha(package.read_bytes()),
                "size_bytes": package.stat().st_size,
            }
        ],
        "package_config": {
            "descriptor": "configuration/descriptor.json",
            "descriptor_sha256": sha(encode(descriptor)),
        },
    }
    write_json(external / "external-release.json", release)
    archive_sha = release["assets"][0]["sha256"]
    receipt = {
        **pin,
        "schema_version": 2,
        "source_kind": "local_candidate",
        "local_link": None,
        "release_sha256": sha(encode(release)),
        "asset_sha256": archive_sha,
    }
    receipt_sha = sha(encode(receipt))
    write_json(
        external / "external-package.json",
        {
            "authoring_source_removed": True,
            "receipt": receipt,
            "receipt_sha256": receipt_sha,
            "archive_sha256": archive_sha,
            "manifest": release,
            "manifest_sha256": sha(encode(release)),
        },
    )
    write_lifecycle(folder, arch, "mock", identity, manager_sha, mock_revision, [])
    write_lifecycle(
        external,
        arch,
        "external",
        identity,
        manager_sha,
        revision,
        [
            {**pin, "receipt_sha256": receipt_sha},
        ],
    )
    write_json(
        external / "external-probe-after-stop.json",
        {
            "status": 409,
            "reply": {"error": "run_identity_mismatch"},
        },
    )
    text = "Width must be divisible by 32"
    rejected = {
        "valid": False,
        "diagnostics": [
            {"code": "package_check_rejected", "message": text, "path": "/host/width"}
        ],
        "package_check": {"state": "rejected", "message": text, "path": "/host/width"},
    }
    accepted = {
        "valid": True,
        "diagnostics": [],
        "package_check": {
            "state": "passed",
            "message": "Configuration accepted",
            "path": None,
        },
    }
    for name, code, reply in [
        ("accepted", 0, accepted),
        ("selection", 0, accepted),
        ("rejected", 1, rejected),
    ]:
        write_json(
            external / f"external-checker-{name}.json",
            {"exit_code": code, "reply": reply},
        )
    prepare = (
        f"$ isos pkg prepare-checker-runtime --output /tmp/author/checker-runtime "
        f"--kit /tmp/verified/{asset['path']} --sha256 {asset['sha256']} => 0"
    )
    lines = []
    for label, selected in [("mock", mock_revision), ("external", revision)]:
        lines.extend(
            [
                "$ isos config init --template mock => 0",
                "$ isos init --mode product => 0",
            ]
        )
        if label == "external":
            lines.extend(
                [
                    prepare,
                    f"$ isos pkg config check {PACKAGE}@{PACKAGE_VERSION} => 0",
                    encode(accepted).decode(),
                    f"$ isos pkg config validate {PACKAGE}@{PACKAGE_VERSION} /tmp/external-rejected-draft.toml => 0",
                    f"$ isos pkg config check {PACKAGE}@{PACKAGE_VERSION} /tmp/external-rejected-draft.toml => 1",
                    encode(rejected).decode(),
                ]
            )
        lines.extend(["$ isos graph check demo => 0", f"Revision    {selected}"])
        if label == "external":
            lines.extend(
                [
                    f"$ isos pkg config check {PACKAGE}@{PACKAGE_VERSION} --graph demo --graph-revision {selected} => 0",
                    encode(accepted).decode(),
                ]
            )
        lines.extend(
            [
                "$ isos graph apply demo => 0",
                f"Revision    {selected}",
                "$ isos deployment start => 0",
                "$ isos deployment stop => 0",
            ]
        )
    write(folder / "commands.log", ("\n".join(lines) + "\n").encode())
    write(external / "logs" / "manager.log", b"qualification evidence stays private\n")


@pytest.fixture
def release_tree(tmp_path):
    artifacts = tmp_path / "artifacts"
    for arch in ARCHES:
        friends = tmp_path / arch
        identity = encode(
            {
                "schema_version": "1",
                "product_version": VERSION,
                "os": "linux",
                "architecture": arch,
                "source_commit": COMMIT,
            }
        )
        release = write(friends / "RELEASE.json", identity)
        bundle, manager, product = prepare_product(
            artifacts / f"isos-{arch}", arch, identity
        )
        kits = artifacts / f"checker-kit-{arch}"
        runtime = prepare_kit(friends, kits, arch, release)
        prepare_qualification(
            artifacts / f"qualification-{arch}",
            arch,
            identity,
            manager,
            bundle,
            product,
            kits,
            runtime,
        )
    return artifacts, tmp_path / "publish"


def verify(artifacts, target, commit=COMMIT, version=VERSION):
    return subprocess.run(
        [
            sys.executable,
            str(GATE),
            "--artifacts",
            str(artifacts),
            "--commit",
            commit,
            "--version",
            version,
            "--output",
            str(target),
        ],
        check=False,
        capture_output=True,
        text=True,
        timeout=20,
    )


def rejected(artifacts, target, message=None, **kwargs):
    result = verify(artifacts, target, **kwargs)
    assert result.returncode != 0, result.stdout
    assert not target.exists(), "a rejected release staged files for publication"
    if message is not None:
        assert message.lower() in result.stderr.lower(), result.stderr


def reseal_sources(artifacts, arch, mutate):
    kits = artifacts / f"checker-kit-{arch}"
    (detached,) = kits.glob("*-provenance.json")
    provenance = read_json(detached)
    source_path = kits / provenance["assets"]["sources"]["path"]
    files = tar_files(source_path)
    mutate(files)
    tarball(source_path, files)
    provenance["assets"]["sources"] = file_record(source_path, source_path.name)
    sidecar(source_path)
    write_json(detached, provenance)
    write_json(
        artifacts / f"qualification-{arch}" / "checker-kit-provenance.json", provenance
    )


def test_stages_only_exact_checker_kit_release_assets(release_tree):
    artifacts, target = release_tree
    result = verify(artifacts, target)
    assert result.returncode == 0, result.stderr
    expected = {
        file.name: file.read_bytes()
        for arch in ARCHES
        for file in (artifacts / f"checker-kit-{arch}").iterdir()
    }
    assert len(expected) == 10
    assert {file.name: file.read_bytes() for file in target.iterdir()} == expected
    assert not (target / "qualification-aarch64").exists()


def test_refuses_to_replace_an_existing_publish_directory(release_tree):
    artifacts, target = release_tree
    original = write(target / "existing", b"operator data")
    result = verify(artifacts, target)
    assert result.returncode != 0, result.stdout
    assert "output already exists" in result.stderr, result.stderr
    assert list(target.iterdir()) == [original]
    assert original.read_bytes() == b"operator data"


@pytest.mark.parametrize("artifact", ["isos", "checker-kit", "qualification"])
def test_refuses_incomplete_arm_matrix(release_tree, artifact):
    artifacts, target = release_tree
    shutil.rmtree(artifacts / f"{artifact}-aarch64")
    rejected(artifacts, target, "aarch64")


def test_refuses_x86_archive_relabelled_and_rehashed_as_arm(release_tree):
    artifacts, target = release_tree
    (source,) = (artifacts / "isos-x86_64").glob("*.tar.gz")
    (arm,) = (artifacts / "isos-aarch64").glob("*.tar.gz")
    arm.write_bytes(source.read_bytes())
    checksum = sidecar(arm).read_bytes()
    for name in ("product.sha256", arm.name + ".sha256"):
        write(artifacts / "qualification-aarch64" / name, checksum)
    rejected(artifacts, target, "ELF architecture differs from aarch64")


def test_refuses_wrong_product_elf_even_with_consistent_release_and_qualification(
    release_tree,
):
    artifacts, target = release_tree
    (arm,) = (artifacts / "isos-aarch64").glob("*.tar.gz")
    files = tar_files(arm)
    manager = elf("x86_64") + b"isos"
    files["libexec/isos"] = manager
    files["MANIFEST.sha256"] = "".join(
        f"{sha(data)}  {name}\n"
        for name, data in sorted(files.items())
        if name != "MANIFEST.sha256"
    ).encode()
    tarball(arm, files)
    checksum = sidecar(arm).read_bytes()
    evidence = artifacts / "qualification-aarch64"
    for name in ("product.sha256", arm.name + ".sha256"):
        write(evidence / name, checksum)
    for lane in (evidence, evidence / "external-package"):
        for name in ("running.json", "stopped.json"):
            status = read_json(lane / name)
            status["manager"]["executable_sha256"] = sha(manager)
            write_json(lane / name, status)
    rejected(artifacts, target, "ELF architecture differs from aarch64: libexec/isos")


@pytest.mark.parametrize("executable", ["bin/python3.12", "lib/loader.so"])
def test_refuses_wrong_kit_elf_even_with_rehashed_inventory_and_provenance(
    release_tree, executable
):
    artifacts, target = release_tree
    kits = artifacts / "checker-kit-aarch64"
    (detached,) = kits.glob("*-provenance.json")
    provenance = read_json(detached)
    kit = kits / provenance["assets"]["runtime"]["path"]
    files = tar_files(kit)
    name = f"runtime/{executable}"
    files[name] = elf("x86_64") + files[name][64:]
    tarball(kit, files)
    provenance["assets"]["runtime"] = file_record(kit, kit.name)
    evidence = artifacts / "qualification-aarch64"
    write_json(detached, provenance)
    write(evidence / "checker-kit.sha256", sidecar(kit).read_bytes())
    write_json(
        evidence / "external-package/external-checker-kit.json",
        {key: provenance["assets"]["runtime"][key] for key in ("sha256", "size_bytes")},
    )

    def mutate(files_in_companion):
        inventory = json.loads(files_in_companion["runtime-inventory.json"])
        entry = next(
            record
            for record in inventory["runtime_files"]
            if record["path"] == executable
        )
        entry["sha256"] = sha(files[name])
        files_in_companion["runtime-inventory.json"] = encode(inventory)

    reseal_sources(artifacts, "aarch64", mutate)
    rejected(artifacts, target, f"ELF architecture differs from aarch64: {name}")


def test_rejects_an_extra_asset_in_the_checker_kit_artifact(release_tree):
    artifacts, target = release_tree
    write(
        artifacts / "checker-kit-aarch64" / "unexpected.tar.gz", b"not a verified asset"
    )
    rejected(artifacts, target, "unexpected product or checker kit assets")


@pytest.mark.parametrize(
    ("change", "diagnostic"),
    [
        (
            {"commit": "b" * 40},
            "sealed provenance does not identify the selected source",
        ),
        ({"version": "0.2.4"}, "missing or unexpected product or checker kit assets"),
    ],
)
def test_refuses_a_different_selected_commit_or_version(
    release_tree, change, diagnostic
):
    artifacts, target = release_tree
    rejected(artifacts, target, diagnostic, **change)


def test_rejects_modified_source_payload_even_when_outer_assets_are_rehashed(
    release_tree,
):
    artifacts, target = release_tree

    def mutate(files):
        (name,) = [
            name for name in files if name.endswith("python3.12_3.12.3-1.debian.tar.xz")
        ]
        files[name] += b"modified source bytes"

    reseal_sources(artifacts, "aarch64", mutate)
    rejected(artifacts, target, "wrong size or SHA-256 for source member")


def test_rejects_modified_dsc_checksum_even_when_source_inventory_is_rehashed(
    release_tree,
):
    artifacts, target = release_tree

    def mutate(files):
        path = "sources/python3.12/python3.12_3.12.3-1.dsc"
        source_index = json.loads(files["sources/sources.json"])
        package = next(
            entry
            for entry in source_index["source_packages"]
            if entry["name"] == "python3.12"
        )
        member = next(
            entry for entry in package["files"] if entry["path"].endswith(".tar.xz")
        )
        assert member["sha256"].encode() in files[path]
        files[path] = files[path].replace(member["sha256"].encode(), b"f" * 64, 1)
        entry = next(
            entry for entry in package["files"] if entry["path"].endswith(".dsc")
        )
        entry.update(size_bytes=len(files[path]), sha256=sha(files[path]))
        files["sources/sources.json"] = encode(source_index)

    reseal_sources(artifacts, "x86_64", mutate)
    rejected(artifacts, target, "wrong size or SHA-256 for source member")


def test_rejects_rehashed_runtime_inventory_that_no_longer_describes_kit(release_tree):
    artifacts, target = release_tree

    def mutate(files):
        inventory = json.loads(files["runtime-inventory.json"])
        inventory["runtime_files"][0]["sha256"] = "b" * 64
        files["runtime-inventory.json"] = encode(inventory)

    reseal_sources(artifacts, "aarch64", mutate)
    rejected(artifacts, target, "checker kit bytes differ from the runtime inventory")


def test_rejects_qualification_using_a_different_kit(release_tree):
    artifacts, target = release_tree
    qualified = (
        artifacts / "qualification-aarch64/external-package/external-checker-kit.json"
    )
    facts = read_json(qualified)
    facts["sha256"] = "b" * 64
    write_json(qualified, facts)
    rejected(artifacts, target, "qualification did not record the exact sealed kit")


@pytest.mark.parametrize(
    "evidence",
    [
        "external-checker-accepted",
        "external-checker-rejected",
        "external-checker-selection",
        "stop",
    ],
)
def test_rejects_missing_check_or_stop_evidence(release_tree, evidence):
    artifacts, target = release_tree
    (artifacts / f"qualification-aarch64/external-package/{evidence}.json").unlink()
    rejected(artifacts, target, f"{evidence}.json")


def test_rejects_unconfirmed_eos_stop_even_when_other_outcomes_pass(release_tree):
    artifacts, target = release_tree
    stop = artifacts / "qualification-x86_64/external-package/stop.json"
    evidence = read_json(stop)
    evidence["terminal"]["processes"][1]["outcome"] = "failed"
    write_json(stop, evidence)
    rejected(artifacts, target, "qualification does not confirm Stop for both owners")


def test_rejects_run_from_wrong_manager_even_with_correct_product_archive(release_tree):
    artifacts, target = release_tree
    running = artifacts / "qualification-aarch64/external-package/running.json"
    status = read_json(running)
    status["manager"]["executable_sha256"] = "d" * 64
    write_json(running, status)
    rejected(
        artifacts, target, "qualification did not use the archived product manager"
    )


def test_rejects_check_of_a_different_external_graph_revision(release_tree):
    artifacts, target = release_tree
    folder = artifacts / "qualification-aarch64"
    revision = read_json(folder / "external-package/owner-run.json")["revision"]
    commands = folder / "commands.log"
    trace = commands.read_text()
    exact = f"--graph-revision {revision}"
    assert trace.count(exact) == 1
    commands.write_text(trace.replace(exact, "--graph-revision " + "0" * 64))
    rejected(
        artifacts,
        target,
        "checker did not pass on the selected external graph revision",
    )


def test_rejects_nonsemantic_checker_failure(release_tree):
    artifacts, target = release_tree
    rejected_draft = (
        artifacts
        / "qualification-aarch64/external-package/external-checker-rejected.json"
    )
    result = read_json(rejected_draft)
    result["reply"]["diagnostics"][0]["code"] = "package_check_timeout"
    write_json(rejected_draft, result)
    rejected(
        artifacts, target, "draft rejection did not come from the semantic checker"
    )
