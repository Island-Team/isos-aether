"""Checks for checker kit archive identity and reproducibility."""

import json
import os
import tarfile
from pathlib import Path

import pytest
from scripts.seal_checker_kit import file_record, seal

COMMIT = "a" * 40
STEM = "isos-checker-kit-0.2.3-linux-x86_64"


def write(path: Path, data: bytes = b"fixture data") -> Path:
    path.parent.mkdir(parents=True, exist_ok=True)
    path.write_bytes(data)
    return path


def write_json(path: Path, value: dict) -> Path:
    return write(path, json.dumps(value).encode())


@pytest.fixture
def inputs(tmp_path):
    runtime = tmp_path / "runtime"
    sources = tmp_path / "sources"
    runtime_files = [
        file_record(write(runtime / name), name)
        for name in ("bin/python3.12", "lib/loader.so", "lib/python312.zip")
    ]
    notice = "notices/python.copyright"
    inventory = write_json(
        tmp_path / "inventory.json",
        {
            "schema_version": 1,
            "architecture": "x86_64",
            "source_commit": COMMIT,
            "source_packages": [{"name": "python3.12", "version": "3.12.3-1"}],
            "runtime_files": runtime_files,
            "notices": [file_record(write(tmp_path / notice), notice)],
        },
    )
    descriptor = "python3.12/python3.12.dsc"
    write_json(
        sources / "sources.json",
        {
            "schema_version": 1,
            "source_packages": [
                {
                    "name": "python3.12",
                    "version": "3.12.3-1",
                    "descriptor": descriptor,
                    "files": [file_record(write(sources / descriptor), descriptor)],
                },
            ],
        },
    )
    release = write_json(
        tmp_path / "release.json",
        {
            "schema_version": "1",
            "product_version": "0.2.3",
            "os": "linux",
            "architecture": "x86_64",
            "source_commit": COMMIT,
        },
    )
    return release, runtime, inventory, sources


def test_archive_identity_is_reproducible_across_host_modes(tmp_path, inputs):
    first = tmp_path / "first"
    second = tmp_path / "second"
    mask = os.umask(0o022)
    try:
        seal(*inputs, first)
        (inputs[1] / "bin/python3.12").chmod(0o700)
        os.umask(0o077)
        seal(*inputs, second)
    finally:
        os.umask(mask)
    expected = {path.name: path.read_bytes() for path in first.iterdir()}
    assert expected == {path.name: path.read_bytes() for path in second.iterdir()}
    manifest = json.loads(expected[f"{STEM}-provenance.json"])
    assert manifest["source_commit"] == COMMIT
    for record in manifest["assets"].values():
        assert record == file_record(first / record["path"], record["path"])
    with tarfile.open(first / f"{STEM}.tar.gz") as runtime:
        assert {m.name for m in runtime if m.isfile()} == {
            "runtime/bin/python3.12",
            "runtime/lib/loader.so",
            "runtime/lib/python312.zip",
        }
    with tarfile.open(first / f"{STEM}-sources.tar.gz") as companion:
        assert {m.name for m in companion if m.isfile()} == {
            "notices/python.copyright",
            "runtime-inventory.json",
            "sources/sources.json",
            "sources/python3.12/python3.12.dsc",
        }


@pytest.mark.parametrize("change", ["runtime", "descriptor", "version", "architecture"])
def test_sealing_rejects_mismatched_inputs_without_publishing(tmp_path, inputs, change):
    release, runtime, _, sources = inputs
    if change in ("runtime", "descriptor"):
        member = (
            runtime / "lib/loader.so"
            if change == "runtime"
            else sources / "python3.12/python3.12.dsc"
        )
        write(member, b"altered bytes")
    else:
        path, old, new = (
            (sources / "sources.json", "3.12.3-1", "3.12.3-2")
            if change == "version"
            else (release, "x86_64", "aarch64")
        )
        path.write_text(path.read_text().replace(old, new))
    output = tmp_path / "sealed"
    with pytest.raises(
        ValueError, match="changed|differ|exact runtime source packages"
    ):
        seal(*inputs, output)
    assert not output.exists()
