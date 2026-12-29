#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
export PATH="${HOME}/.cargo/bin:${PATH}"
cd "$repo_root"

run_id="$(date -u +%Y%m%dT%H%M%SZ)-$$"
log_dir="$repo_root/data/test/$run_id"
mkdir -p "$log_dir"
{
  printf 'run_id=%s\n' "$run_id"
  printf 'revision=%s\n' "$(git rev-parse --short HEAD)"
  printf 'architecture=%s\n' "$(uname -m)"
  printf 'rustc=%s\n' "$(rustc --version)"
  if [[ -r /proc/cpuinfo ]]; then
    awk -F: '/^model name[[:space:]]*:/ { gsub(/^[[:space:]]+/, "", $2); print "cpu=" $2; exit }' /proc/cpuinfo
  fi
} > "$log_dir/metadata.txt"

run_logged() {
  local name="$1"
  shift
  printf 'Running %s; log: %s/%s.log\n' "$name" "$log_dir" "$name"
  "$@" 2>&1 | tee "$log_dir/$name.log"
}

run_logged fmt cargo fmt --all -- --check
run_logged clippy cargo clippy --locked --workspace --all-targets -- -D warnings
run_logged node-isolation python3 tests/rust/node-sdk/check_node_isolation.py
# Catalog probes execute owners from disk; Cargo test harnesses are insufficient.
run_logged build cargo build --locked --workspace --all-targets
target_dir="${CARGO_TARGET_DIR:-$repo_root/target}"
[[ "$target_dir" == /* ]] || target_dir="$repo_root/$target_dir"
export ISOS_AETHER_BIN_DIR="$target_dir/debug"
export ISOS_EI_BIN_DIR="$repo_root/ei/bin"
run_logged test cargo test --locked --workspace --all-targets -- --test-threads=1
run_logged service-manager env ISOS_BIN="$target_dir/debug/isos" python3 tests/rust/isos/service_manager.py

printf 'Rust workspace checks passed; logs: %s\n' "$log_dir"
