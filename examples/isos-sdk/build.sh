#!/usr/bin/env bash
# Build a local-link teaching package from the checked-out IsOS SDK example.
set -euo pipefail
if [[ $# != 1 ]]; then
  echo 'usage: examples/isos-sdk/build.sh FRESH_OUTPUT_DIRECTORY' >&2
  exit 2
fi
repo_root=$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)
output_directory=$(realpath -m "$1")
if [[ -e "$output_directory" ]]; then
  echo "output directory already exists: $output_directory" >&2
  exit 1
fi
mkdir -p "$(dirname "$output_directory")"
cd "$repo_root"
cargo build -p isos-node-sdk --example isos_single_file
mkdir "$output_directory"
mkdir -p "$output_directory/payload/bin"
# cargo metadata respects CARGO_TARGET_DIR and configured target directories.
target_directory=$(cargo metadata --format-version 1 --no-deps | python3 -c 'import json,sys; print(json.load(sys.stdin)["target_directory"])')
cp "$target_directory/debug/examples/isos_single_file" "$output_directory/payload/bin/node"
"$output_directory/payload/bin/node" export "$output_directory/inventory"
python3 - "$repo_root" "$output_directory" <<'PY'
import hashlib
import json
import platform
from pathlib import Path
import subprocess
import sys
import tarfile

root, output = map(Path, sys.argv[1:])
inventory = json.loads((output / "inventory/inventory.json").read_text())["nodes"]
assert len(inventory) == 1
node = inventory[0]
archive = output / "isos-sdk.tar.gz"
with tarfile.open(archive, "w:gz") as bundle:
    bundle.add(output / "payload/bin", arcname="bin")
arch = {"AMD64": "x86_64", "aarch64": "aarch64", "arm64": "aarch64"}.get(platform.machine(), platform.machine())
release = {
    "contract": "isos.package@v1",
    "schema_version": "0.2.2",
    "id": "example/isos-sdk",
    "kind": "component",
    "version": "0.2.3",
    "source_commit": subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip(),
    "assets": [{
        "os": "linux",
        "arch": arch,
        "url": "https://github.com/example/isos-sdk/releases/download/v0.2.3/isos-sdk.tar.gz",
        "size_bytes": archive.stat().st_size,
        "sha256": hashlib.sha256(archive.read_bytes()).hexdigest(),
    }],
    "node_contributions": {
        "node_types": [node["node_type"]],
        "data_types": node["data_types"],
        "processes": [{
            "node_type": node["node_type"]["id"],
            "entrypoint": "bin/node",
            "lifecycle_adapter": "unix-socket-v1",
            "resources": [],
        }],
    },
}
(output / "release.json").write_text(json.dumps(release, indent=2) + "\n")
PY
printf 'Local package prepared in %s\n' "$output_directory"
