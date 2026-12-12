#!/usr/bin/env bash
# Build this checkout for local development without installing a product release.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# Source-checkout overrides are fallback values; explicit process exports win.
if [[ -f "$ROOT/Cargo.toml" && -f "$ROOT/.env" ]]; then
  ISOS_DOTENV_EXPORTS="$(python3 "$ROOT/scripts/load_env.py" "$ROOT/.env")"
  eval "$ISOS_DOTENV_EXPORTS"
  unset ISOS_DOTENV_EXPORTS
fi
if [[ "${1:-}" == --help && $# -eq 1 ]]; then
  echo 'usage: ./install_dev.sh'
  exit 0
fi
if (( $# )); then
  echo 'usage: ./install_dev.sh' >&2
  exit 2
fi
CARGO_BIN="$(command -v cargo || true)"
if [[ -z "$CARGO_BIN" ]]; then
  CARGO_BIN="${CARGO_HOME:-$HOME/.cargo}/bin/cargo"
fi
[[ -x "$CARGO_BIN" ]] || { echo 'install_dev: cargo is required' >&2; exit 127; }
command -v uv >/dev/null || { echo 'install_dev: uv is required' >&2; exit 127; }
command -v node >/dev/null || { echo 'install_dev: node is required' >&2; exit 127; }
command -v npm >/dev/null || { echo 'install_dev: npm is required' >&2; exit 127; }
command -v protoc >/dev/null || { echo 'install_dev: system protoc is required to build North HTTP OpenAPI' >&2; exit 127; }
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
[[ "$TARGET_DIR" == /* ]] || TARGET_DIR="$ROOT/$TARGET_DIR"
UI_TOOL_VERSIONS="$(cd "$ROOT/ui" && node --version && npm --version)"
UI_LOCK_HASH="$(
  { sha256sum < "$ROOT/ui/package-lock.json"; printf '%s\n' "$UI_TOOL_VERSIONS"; } |
    sha256sum | cut -d' ' -f1
)"
if [[ ! -d "$ROOT/ui/node_modules" || ! -f "$ROOT/ui/node_modules/.isos-lock-hash" || "$(cat "$ROOT/ui/node_modules/.isos-lock-hash")" != "$UI_LOCK_HASH" ]]; then
  ( cd "$ROOT/ui" && npm ci --engine-strict )
  printf '%s\n' "$UI_LOCK_HASH" > "$ROOT/ui/node_modules/.isos-lock-hash"
fi
node "$ROOT/scripts/generate_client_contracts.mjs"
if python3 "$ROOT/scripts/rust_build_cache.py" dev check; then
  printf 'Rust source unchanged; reusing local workspace build.\n'
else
  ( cd "$ROOT" && "$CARGO_BIN" build --locked --workspace --manifest-path "$ROOT/Cargo.toml" )
  python3 "$ROOT/scripts/rust_build_cache.py" dev write
fi
# Stage the explicitly selected native build for editable Python imports, including
# custom CARGO_TARGET_DIR layouts. Atomic replacement preserves running mappings.
python3 - "$TARGET_DIR/debug" "$ROOT/crates/island-foundation/python/isos_foundation/_native" <<'PYTHON'
import os
import pathlib
import shutil
import sys
import tempfile

target, packaged = map(pathlib.Path, sys.argv[1:])
packaged.mkdir(parents=True, exist_ok=True)
for artifact, installed_name in (
    ("libisland_foundation.so", "libisos_foundation.so"),
    ("libisland_node_sdk.so", "libisland_node_sdk.so"),
):
    source = target / artifact
    if not source.is_file():
        raise SystemExit(f"native library is missing from the selected build: {source.name}")
    with tempfile.NamedTemporaryFile(dir=packaged, delete=False) as staged:
        temporary = pathlib.Path(staged.name)
    try:
        shutil.copy2(source, temporary)
        os.replace(temporary, packaged / installed_name)
    finally:
        temporary.unlink(missing_ok=True)
PYTHON
( cd "$ROOT/ei" && uv sync --python "${EI_PYTHON_VERSION:-3.12}" --all-extras --no-install-project )
"$ROOT/ei/.venv/bin/python" "$ROOT/scripts/ei/generate_eos_proto.py"
( cd "$ROOT/ei" && uv sync --python "${EI_PYTHON_VERSION:-3.12}" --all-extras )
# Prepare ignored EOS schema resources explicitly during Build, never at Run.
"$ROOT/ei/.venv/bin/python" "$ROOT/scripts/generate_eos_contracts.py"
"$ROOT/ei/.venv/bin/python" "$ROOT/scripts/generate_north_http_openapi.py"
"$ROOT/ei/.venv/bin/python" "$ROOT/scripts/check_contract_catalog.py" >/dev/null
if python3 "$ROOT/scripts/ui_build_cache.py" dev check; then
  printf 'UI source unchanged; reusing local Web and TUI builds.\n'
else
  ( cd "$ROOT/ui" && npm run build:local && npm run build:tui )
  python3 "$ROOT/scripts/ui_build_cache.py" dev write
fi
# Mark a prepared checkout without changing any operator settings.
mkdir -p "$ROOT/data/isos"
touch "$ROOT/data/isos/dev-build-ready"
printf 'Development build ready. Run ./isos; restart an existing manager to use rebuilt binaries.\n'
