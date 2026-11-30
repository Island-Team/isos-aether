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
command -v npm >/dev/null || { echo 'install_dev: npm is required' >&2; exit 127; }
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
[[ "$TARGET_DIR" == /* ]] || TARGET_DIR="$ROOT/$TARGET_DIR"
if python3 "$ROOT/scripts/rust_build_cache.py" dev check; then
  printf 'Rust source unchanged; reusing local workspace build.\n'
else
  ( cd "$ROOT" && "$CARGO_BIN" build --locked --workspace --manifest-path "$ROOT/Cargo.toml" )
  python3 "$ROOT/scripts/rust_build_cache.py" dev write
fi
# Stage the explicitly selected native build for editable Python imports, including
# custom CARGO_TARGET_DIR layouts. Atomic replacement preserves running mappings.
python3 - "$TARGET_DIR/debug/libisos_foundation.so" "$ROOT/crates/isos-foundation/python/isos_foundation/_native/libisos_foundation.so" <<'PYTHON'
import os
import pathlib
import shutil
import sys
import tempfile

source, destination = map(pathlib.Path, sys.argv[1:])
if not source.is_file():
  raise SystemExit("native IsOS foundation is missing from the selected build")
destination.parent.mkdir(parents=True, exist_ok=True)
with tempfile.NamedTemporaryFile(dir=destination.parent, delete=False) as staged:
  temporary = pathlib.Path(staged.name)
try:
  shutil.copy2(source, temporary)
  os.replace(temporary, destination)
finally:
  temporary.unlink(missing_ok=True)
PYTHON
( cd "$ROOT/ei" && uv sync --python "${EI_PYTHON_VERSION:-3.12}" --all-extras )
UI_LOCK_HASH="$(sha256sum "$ROOT/ui/package-lock.json" | cut -d' ' -f1)"
if [[ ! -d "$ROOT/ui/node_modules" || ! -f "$ROOT/ui/node_modules/.isos-lock-hash" || "$(cat "$ROOT/ui/node_modules/.isos-lock-hash")" != "$UI_LOCK_HASH" ]]; then
  ( cd "$ROOT/ui" && npm ci )
  printf '%s\n' "$UI_LOCK_HASH" > "$ROOT/ui/node_modules/.isos-lock-hash"
fi
if python3 "$ROOT/scripts/ui_build_cache.py" dev check; then
  printf 'UI source unchanged; reusing local Web and TUI builds.\n'
else
  ( cd "$ROOT/ui" && npm run build:local && npm run build:tui )
  python3 "$ROOT/scripts/ui_build_cache.py" dev write
fi
# Development is the one local override; all owner settings retain TOML defaults.
python3 - "$ROOT/.env" <<'PYENV'
import os
from pathlib import Path
import re
import sys
import tempfile

path = Path(sys.argv[1])
lines = path.read_text().splitlines(keepends=True) if path.exists() else []
result = []
written = False
for line in lines:
  if re.match(r"^\s*(?:export\s+)?ISOS_MODE\s*=", line):
    if not written:
      result.append("ISOS_MODE=dev\n")
      written = True
  else:
    result.append(line)
if not written:
  if result and not result[-1].endswith("\n"):
    result.append("\n")
  result.extend(["# Local development; other settings use committed TOML defaults.\n", "ISOS_MODE=dev\n"])
with tempfile.NamedTemporaryFile(mode="w", dir=path.parent, prefix=".env.", delete=False) as output:
  temporary = Path(output.name)
  output.write("".join(result))
try:
  temporary.chmod(0o600)
  os.replace(temporary, path)
finally:
  temporary.unlink(missing_ok=True)
PYENV
printf 'Development build ready. Run ./isos web; restart an existing manager to use rebuilt binaries.\n'
