#!/usr/bin/env bash
# Run the release tests inside a fresh mount, network and PID namespace.
set -euo pipefail

if [[ $# != 9 && $# != 11 && $# != 12 ]]; then
  echo "usage: $0 WORKSPACE PRODUCT_PREFIX EVIDENCE PYTHON UID GID PARENT_MNT PARENT_NET PARENT_PID [CHECKER_KIT CHECKER_KIT_SHA256 [CARGO]]" >&2
  exit 2
fi

workspace=$(realpath -e -- "$1")
product=$(realpath -e -- "$2")
evidence=$(realpath -e -- "$3")
python=$(realpath -e -- "$4")
runner_uid=$5
runner_gid=$6
stage=$(realpath -e -- "$(dirname -- "${BASH_SOURCE[0]}")")
kit_paths=()
kit_args=()
if (( $# >= 11 )); then
  kit=$(realpath -e -- "${10}")
  if [[ ! -f "$kit" || ! ${11} =~ ^[[:xdigit:]]{64}$ ]]; then
    echo "installed qualification requires a regular checker kit archive and its SHA-256" >&2
    exit 2
  fi
  kit_paths=("$kit")
  kit_args=(--checker-kit "$kit" --checker-kit-sha256 "${11}")
fi

cargo_path=()
if [[ $# == 12 ]]; then
  cargo=$(realpath -e -- "${12}")
  [[ -x "$cargo" && -x "$(dirname -- "$cargo")/rustc" && -f "$stage/installed_offline_sdk.py" ]] || {
    echo "offline SDK qualification requires Cargo, its sibling rustc, and the staged runner" >&2; exit 2;
  }
  cargo_path=("$cargo")
fi

if [[ $(readlink /proc/self/ns/mnt) == "$7" || $(readlink /proc/self/ns/net) == "$8" || $(readlink /proc/self/ns/pid) == "$9" ]]; then
  echo "installed qualification requires private mount, network and PID namespaces" >&2
  exit 1
fi
[[ -e "$workspace/.git" && -x "$product/bin/isos" && -x "$python" ]]
for path in "$product" "$evidence" "$python" "$stage" "${kit_paths[@]}" "${cargo_path[@]}"; do
  case "$path/" in
    "$workspace/"*) echo "qualification inputs must be outside the checkout" >&2; exit 1 ;;
  esac
done

mount --make-rprivate /
mount -t tmpfs -o ro,size=64k,mode=0555,nosuid,nodev,noexec tmpfs "$workspace"
[[ ! -e "$workspace/.git" ]]
ip link set lo up

as_runner=(setpriv --no-new-privs)
if [[ $(id -u) != "$runner_uid" || $(id -g) != "$runner_gid" ]]; then
  as_runner+=(--reuid "$runner_uid" --regid "$runner_gid" --clear-groups)
fi
cd "$stage"
clean_env=(env -i "PATH=$(dirname -- "$python"):/usr/bin:/bin" "HOME=$stage/home" "PYTHONPATH=$product/current/share/isos/ei/pkg" LANG=C.UTF-8)

ip -j link | "${as_runner[@]}" "${clean_env[@]}" "$python" -c '
import json
import sys
links = json.load(sys.stdin)
if len(links) != 1 or links[0]["ifname"] != "lo" or "UP" not in links[0]["flags"]:
    sys.exit("installed qualification requires active loopback as its only interface")
print(json.dumps(links, indent=2))
' > "$evidence/network.json"

"${as_runner[@]}" "${clean_env[@]}" "$python" --version > "$evidence/python-version.txt"
"${as_runner[@]}" "${clean_env[@]}" "$python" "$stage/mock_product_lifecycle.py" \
  --product-prefix "$product" --evidence "$evidence" --observe-mock --ui-events
"${as_runner[@]}" "${clean_env[@]}" "$python" "$stage/mock_product_lifecycle.py" \
  --product-prefix "$product" --evidence "$evidence/external-package" --external-ei-package "${kit_args[@]}"
if (( ${#cargo_path[@]} )); then
  "${as_runner[@]}" "${clean_env[@]}" "$python" "$stage/installed_offline_sdk.py" \
    --product-prefix "$product" --evidence "$evidence/offline-sdk" --workspace "$workspace" --cargo "$cargo"
fi
