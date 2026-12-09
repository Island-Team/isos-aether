"""Compose a disposable fixture using the exact verified simulator asset and SDK-authored node."""

import gzip
import hashlib
import json
import pathlib
import sys
import tarfile

native, addon, output = map(pathlib.Path, sys.argv[1:4])
addon_kind = sys.argv[4] if len(sys.argv) > 4 else "ei-worker"
addon_files = {
    "ei-worker": ("workers/worker.py", "qualification/ei-worker.json"),
    "eos-pool-route": ("lib/eos-node.so", "qualification/eos-pool-route.json"),
}[addon_kind]
manifest = json.loads((native / "data/release-template.json").read_text())
addon_manifest = json.loads((addon / "release.json").read_text())
assert (manifest["id"], manifest["version"]) == (
    addon_manifest["id"],
    addon_manifest["version"],
)
assert set(addon_manifest["contracts"]) <= set(manifest["contracts"])
if addon_kind == "ei-worker":
    manifest["compatibility"]["required_owner_capabilities"].append(
        {"owner": "ei", "capability": "ei-python-worker-v1"}
    )
# Expose only the hardware types backed by this fixture's verified presets.
contributions = manifest["node_contributions"]
service_types = {
    node_type
    for service in contributions["runtime_services"]
    for node_type in service["node_types"]
}
contributions["node_types"] = [
    node for node in contributions["node_types"] if node["id"] in service_types
]
assert {node["id"] for node in contributions["node_types"]} == service_types
safety_types = {node.get("safety_adapter_type") for node in contributions["node_types"]}
contributions["safety_adapters"] = [
    adapter
    for adapter in contributions["safety_adapters"]
    if adapter["id"] in safety_types
]
for field in ("node_types", "processes", "data_types", "libraries"):
    if field in addon_manifest["node_contributions"]:
        contributions.setdefault(field, []).extend(
            addon_manifest["node_contributions"][field]
        )

(asset,) = manifest["assets"]
native_archive = native / "data" / asset["name"]
addon_archive = addon / "payload.tar.gz"
target = output / "data" / asset["name"]
for archive, metadata in (
    (native_archive, asset),
    (addon_archive, addon_manifest["assets"][0]),
):
    with archive.open("rb") as stream:
        assert hashlib.file_digest(stream, "sha256").hexdigest() == metadata["sha256"]
    assert archive.stat().st_size == metadata["size_bytes"]
with (
    tarfile.open(native_archive) as simulator_tar,
    tarfile.open(addon_archive) as addon_tar,
    target.open("wb") as raw,
    gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0) as compressed,
    tarfile.open(mode="w", fileobj=compressed) as combined,
):
    for member in simulator_tar:
        combined.addfile(
            member, simulator_tar.extractfile(member) if member.isfile() else None
        )
    for name in addon_files:
        assert name not in simulator_tar.getnames()
        member = addon_tar.getmember(name)
        assert member.isfile()
        combined.addfile(member, addon_tar.extractfile(member))

with target.open("rb") as stream:
    asset["sha256"] = hashlib.file_digest(stream, "sha256").hexdigest()
asset["size_bytes"] = target.stat().st_size
(output / "data/release-template.json").write_text(
    json.dumps(manifest, indent=2) + "\n"
)
