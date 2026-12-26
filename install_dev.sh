#!/usr/bin/env bash
# Prepare this checkout for local development without installing a product release.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"

usage() {
  cat <<'HELP'
Usage: ./install_dev.sh [--ui] [--rust] [--python] [--python-path PATH] [--packages] [--build-only] [--profile NAME] [--deployment NAME]

  --ui          Build the local Web and TUI bundles.
  --rust        Build the Rust workspace.
  --python      Prepare EI and build its native library dependencies and bindings.
  --python-path PATH  Bind a local CPython 3.10–3.14 executable (default saved profile or system python3).
  --packages    Rebuild installed @source packages from registered checkouts.
  --build-only  Reuse the prepared npm and EI environments without npm ci or uv sync.
  --profile NAME, --deployment NAME  Select the target for package and node library builds.
  -h, --help    Show this help.

Without a component flag, build all components. Combine flags to select several.
Rust uses the npm TypeScript dependency to generate its client contracts.
HELP
}

BUILD_UI=0
BUILD_RUST=0
BUILD_PYTHON=0
BUILD_PACKAGES=0
BUILD_ONLY=0
SELECTORS=()
PYTHON_PATH=""
while (( $# )); do
  argument="$1"
  shift
  case "$argument" in
    --ui) BUILD_UI=1 ;;
    --rust) BUILD_RUST=1 ;;
    --python) BUILD_PYTHON=1 ;;
    --python-path)
      [[ "${1:-}" == /* ]] || { echo 'install_dev: --python-path requires an absolute path' >&2; exit 2; }
      PYTHON_PATH="$1"
      shift ;;
    --packages) BUILD_PACKAGES=1 ;;
    --profile|--deployment)
      [[ -n "${1:-}" && "$1" != -* ]] || { echo "install_dev: $argument requires a name" >&2; exit 2; }
      SELECTORS+=("$argument" "$1")
      shift ;;
    --profile=?*|--deployment=?*) SELECTORS+=("$argument") ;;
    --build-only) BUILD_ONLY=1 ;;
    -h|--help) usage; exit 0 ;;
    *) printf 'install_dev: unknown option: %s\n' "$argument" >&2; usage >&2; exit 2 ;;
  esac
done
if (( ! (BUILD_UI || BUILD_RUST || BUILD_PYTHON || BUILD_PACKAGES) )); then
  BUILD_UI=1
  BUILD_RUST=1
  BUILD_PYTHON=1
  BUILD_PACKAGES=1
fi

# Source-checkout overrides are fallback values; explicit process exports win.
if [[ -f "$ROOT/Cargo.toml" && -f "$ROOT/.env" ]]; then
  ISOS_DOTENV_EXPORTS="$(python3 "$ROOT/scripts/load_env.py" "$ROOT/.env")"
  eval "$ISOS_DOTENV_EXPORTS"
  unset ISOS_DOTENV_EXPORTS
fi

if (( BUILD_PYTHON )); then
  if (( BUILD_ONLY )) && [[ -n "$PYTHON_PATH" ]]; then
    echo 'install_dev: cannot rebind in --build-only mode' >&2
    exit 2
  fi
  if (( ! BUILD_ONLY )); then
    request="${PYTHON_PATH:-${EI_PYTHON:-${EI_PYTHON_VERSION:-}}}"
    if [[ -z "$request" ]]; then
      profile="$ROOT/data/isos/system-platform.json"
      if [[ -f "$profile" ]]; then
        request="$(python3 -c 'import json, sys; print(json.load(sys.stdin)["python_executable"])' < "$profile")"
      else
        request="$(command -v python3)"
      fi
    fi
    if [[ "$request" != /* ]]; then
      request="$(uv python find --no-python-downloads "$request")"
    fi
    SYSTEM_PROFILE_JSON="$(python3 "$ROOT/scripts/system_platform.py" --python "$request" --require-supported --warn-bubblewrap)"
    PYTHON_PATH="$(python3 -c 'import json, sys; print(json.load(sys.stdin)["python_executable"])' <<<"$SYSTEM_PROFILE_JSON")"
    export UV_PYTHON_DOWNLOADS=never
  else
    [[ -x "$ROOT/ei/.venv/bin/python" ]] || {
      echo 'install_dev: --build-only requires the EI environment. Run ./install_dev.sh --python first.' >&2
      exit 1
    }
    profile="$ROOT/data/isos/system-platform.json"
    if [[ -f "$profile" ]]; then
      request="$(python3 -c 'import json, sys; print(json.load(sys.stdin)["python_executable"])' < "$profile")"
      SYSTEM_PROFILE_JSON="$(python3 "$ROOT/scripts/system_platform.py" --python "$request" --require-supported --warn-bubblewrap)"
    else
      request="$("$ROOT/ei/.venv/bin/python" -c 'import sys; print(sys._base_executable)')"
      SYSTEM_PROFILE_JSON="$(python3 "$ROOT/scripts/system_platform.py" --python "$request" --require-supported --warn-bubblewrap)"
    fi
    selected_minor="$(python3 -c 'import json, sys; print(json.load(sys.stdin)["python_version"])' <<<"$SYSTEM_PROFILE_JSON")"
    environment_minor="$("$ROOT/ei/.venv/bin/python" -c 'import sys; print(f"{sys.version_info.major}.{sys.version_info.minor}")')"
    [[ "$selected_minor" == "$environment_minor" ]] || {
      echo 'install_dev: stored platform profile disagrees with the EI environment; re-run ./install_dev.sh --python' >&2
      exit 2
    }
  fi
fi

require_tool() {
  command -v "$1" >/dev/null || { printf 'install_dev: %s is required\n' "$1" >&2; exit 127; }
}

if (( BUILD_RUST || BUILD_PYTHON )); then
  CARGO_BIN="$(command -v cargo || true)"
  if [[ -z "$CARGO_BIN" ]]; then
    CARGO_BIN="${CARGO_HOME:-$HOME/.cargo}/bin/cargo"
  fi
  [[ -x "$CARGO_BIN" ]] || { echo 'install_dev: cargo is required' >&2; exit 127; }
fi
if (( BUILD_RUST || BUILD_UI )); then
  require_tool node
fi
if (( BUILD_UI || (BUILD_RUST && ! BUILD_ONLY) )); then
  require_tool npm
fi
if (( BUILD_PYTHON )); then
  require_tool protoc
  if (( BUILD_ONLY )); then
    [[ -x "$ROOT/ei/.venv/bin/python" ]] || {
      echo 'install_dev: --build-only requires the EI environment. Run ./install_dev.sh --python first.' >&2
      exit 1
    }
  else
    require_tool uv
  fi
fi

prepare_npm() {
  if (( BUILD_ONLY )); then
    [[ -f "$ROOT/ui/node_modules/typescript/package.json" ]] || {
      echo 'install_dev: --build-only requires npm dependencies. Run npm ci --prefix ui --engine-strict first.' >&2
      exit 1
    }
    return
  fi
  local tool_versions lock_hash
  tool_versions="$(cd "$ROOT/ui" && node --version && npm --version)"
  lock_hash="$(
    { sha256sum < "$ROOT/ui/package-lock.json"; printf '%s\n' "$tool_versions"; } |
      sha256sum | cut -d' ' -f1
  )"
  if [[ ! -d "$ROOT/ui/node_modules" || ! -f "$ROOT/ui/node_modules/.isos-lock-hash" || "$(cat "$ROOT/ui/node_modules/.isos-lock-hash")" != "$lock_hash" ]]; then
    ( cd "$ROOT/ui" && npm ci --engine-strict )
    printf '%s\n' "$lock_hash" > "$ROOT/ui/node_modules/.isos-lock-hash"
  fi
}

stage_python_libraries() {
  local target_dir="${CARGO_TARGET_DIR:-$ROOT/target}"
  [[ "$target_dir" == /* ]] || target_dir="$ROOT/$target_dir"
  # Atomically update the editable package without disrupting loaded libraries.
  python3 - "$target_dir/debug" "$ROOT/crates/island-foundation/python/isos_foundation/_native" <<'PYTHON'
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
}

if (( BUILD_RUST || BUILD_UI )); then
  prepare_npm
  node "$ROOT/scripts/generate_client_contracts.mjs"
fi
if (( BUILD_RUST )); then
  if python3 "$ROOT/scripts/rust_build_cache.py" dev check; then
    printf 'Rust source unchanged; reusing local workspace build.\n'
  else
    ( cd "$ROOT" && "$CARGO_BIN" build --locked --workspace )
    python3 "$ROOT/scripts/rust_build_cache.py" dev write
  fi
fi
if (( BUILD_PYTHON )); then
  if (( ! BUILD_RUST )); then
    ( cd "$ROOT" && "$CARGO_BIN" build --locked -p island-foundation -p island-node-sdk )
  fi
  stage_python_libraries
  # Keep a current editable EI installed during dependency preparation. The
  # second sync below still reconciles the complete environment exactly.
  if (( ! BUILD_ONLY )); then
    ( cd "$ROOT/ei" && UV_PROJECT_ENVIRONMENT="$ROOT/ei/.venv" uv sync --locked --python "$PYTHON_PATH" --all-extras --no-install-project --inexact )
  fi
  "$ROOT/ei/.venv/bin/python" "$ROOT/scripts/ei/generate_eos_proto.py"
  if (( ! BUILD_ONLY )); then
    ( cd "$ROOT/ei" && UV_PROJECT_ENVIRONMENT="$ROOT/ei/.venv" uv sync --locked --python "$PYTHON_PATH" --all-extras )
  fi
  sandbox_ready=false
  if [[ "$(python3 -c 'import json, sys; print(json.load(sys.stdin)["bubblewrap_compatible"])' <<<"$SYSTEM_PROFILE_JSON")" == True ]]; then
    sandbox_args=()
    if (( ! BUILD_ONLY )); then
      sandbox_args+=(--register)
    fi
    if "$ROOT/ei/.venv/bin/python" -I -B "$ROOT/ei/node/mission/decision/runner.py" "${sandbox_args[@]}"; then
      sandbox_ready=true
    else
      echo 'install_dev: Mission sandbox probe failed; continuing build. Mission execution remains unavailable until the sandbox is repaired.' >&2
    fi
  fi
  SYSTEM_PROFILE_JSON="$(python3 -c 'import json, sys; profile=json.load(sys.stdin); profile["mission_sandbox_compatible"]=sys.argv[1]=="true"; print(json.dumps(profile, sort_keys=True))' "$sandbox_ready" <<<"$SYSTEM_PROFILE_JSON")"
  # Prepare ignored EOS schema resources explicitly during Build.
  "$ROOT/ei/.venv/bin/python" "$ROOT/scripts/generate_eos_contracts.py"
  "$ROOT/ei/.venv/bin/python" "$ROOT/scripts/generate_north_http_openapi.py"
  mkdir -p "$ROOT/data/isos"
  printf '%s\n' "$SYSTEM_PROFILE_JSON" > "$ROOT/data/isos/.system-platform.$$.json"
  mv -f "$ROOT/data/isos/.system-platform.$$.json" "$ROOT/data/isos/system-platform.json"
fi
if (( BUILD_PYTHON && (BUILD_RUST || BUILD_UI) )); then
  "$ROOT/ei/.venv/bin/python" "$ROOT/scripts/check_contract_catalog.py" >/dev/null
fi
if (( BUILD_UI )); then
  if python3 "$ROOT/scripts/ui_build_cache.py" dev check; then
    printf 'UI source unchanged; reusing local Web and TUI builds.\n'
  else
    ( cd "$ROOT/ui" && npm run build:local && npm run build:tui )
    python3 "$ROOT/scripts/ui_build_cache.py" dev write
  fi
fi

if (( BUILD_PACKAGES )); then
  ISOS_MODE=dev "$ROOT/isos" "${SELECTORS[@]}" pkg rebuild-sources
fi

if (( BUILD_RUST && BUILD_PYTHON && BUILD_UI )); then
  # Mark a prepared checkout without changing any operator settings.
  mkdir -p "$ROOT/data/isos"
  target_dir="${CARGO_TARGET_DIR:-$ROOT/target}"
  [[ "$target_dir" == /* ]] || target_dir="$ROOT/$target_dir"
  (
    cd "$ROOT"
    export ISOS_MODE=dev ISOS_AETHER_BIN_DIR="$target_dir/debug" ISOS_EI_BIN_DIR="$ROOT/ei/bin"
    export EI_PYTHON="$ROOT/ei/.venv/bin/python" ISOS_SYSTEM_PLATFORM_PROFILE="$ROOT/data/isos/system-platform.json"
    "$target_dir/debug/isos" "${SELECTORS[@]}" build
  )
  touch "$ROOT/data/isos/dev-build-ready"
  printf 'Development build ready. Run ./isos; restart an existing manager to use rebuilt binaries.\n'
else
  printf 'Selected development components built.\n'
fi
