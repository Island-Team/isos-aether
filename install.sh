#!/usr/bin/env bash
# Build and install one IsOS product release from this checkout.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# Source-checkout overrides are fallback values; explicit process exports win.
if [[ -f "$ROOT/Cargo.toml" && -f "$ROOT/.env" ]]; then
  ISOS_DOTENV_EXPORTS="$(python3 "$ROOT/scripts/load_env.py" "$ROOT/.env")"
  eval "$ISOS_DOTENV_EXPORTS"
  unset ISOS_DOTENV_EXPORTS
fi
INSTALL_LOG=''
if INSTALL_LOG_DIR="$(python3 "$ROOT/scripts/log_directory.py" "$ROOT" --installer 2>/dev/null)"; then
  INSTALL_LOG="$INSTALL_LOG_DIR/install.jsonl"
fi
log_install() {
  [[ -n "$INSTALL_LOG" ]] || return 0
  python3 "$ROOT/scripts/jsonl_log.py" "$INSTALL_LOG" "$1" isos.install@aether-v0.2.2 "$2" --installer 2>/dev/null || return 0
}
log_build_output() {
  if [[ -n "$INSTALL_LOG" ]]; then
    python3 "$ROOT/scripts/jsonl_log.py" "$INSTALL_LOG" info isos.install.build@aether-v0.2.2 --stdin --installer 2>/dev/null || return 0
  else
    cat
  fi
}
log_install info install_starting
trap 'status=$?; trap - ERR; log_install error "install_failed status=$status line=$LINENO"; exit "$status"' ERR
PREFIX="${ISOS_INSTALL_ROOT:-}"
BUILD=1
BUNDLE=''
BUNDLE_OUTPUT=''
PYTHON_PATH=''
usage() { echo 'usage: ./install.sh [--prefix /absolute/path] [--no-build] [--bundle /absolute/archive.tar.gz] [--bundle-output /absolute/archive.tar.gz] [--python-path /absolute/path/to/python]'; }
while (( $# )); do
  case "$1" in
    --prefix) (( $# >= 2 )) || { usage >&2; exit 2; }; PREFIX="$2"; shift 2 ;;
    --no-build) BUILD=0; shift ;;
    --python-path)
      [[ "${2:-}" == /* ]] || { echo 'install: --python-path requires an absolute path' >&2; exit 2; }
      PYTHON_PATH="$2"; shift 2 ;;
    --bundle) (( $# >= 2 )) || { usage >&2; exit 2; }; BUNDLE="$2"; shift 2 ;;
    --bundle-output) (( $# >= 2 )) || { usage >&2; exit 2; }; BUNDLE_OUTPUT="$2"; shift 2 ;;
    -h|--help) usage; exit 0 ;;
    *) usage >&2; exit 2 ;;
  esac
done
request="${PYTHON_PATH:-${EI_PYTHON:-${EI_PYTHON_VERSION:-$(command -v python3)}}}"
if [[ "$request" != /* ]]; then
  request="$(uv python find --no-python-downloads "$request")"
fi
ISOS_SYSTEM_PROFILE_JSON="$(python3 "$ROOT/scripts/system_platform.py" --python "$request" --require-supported --warn-bubblewrap)"
EI_PYTHON="$(python3 -c 'import json, sys; print(json.load(sys.stdin)["python_executable"])' <<<"$ISOS_SYSTEM_PROFILE_JSON")"
export ISOS_SYSTEM_PROFILE_JSON EI_PYTHON
export UV_PYTHON_DOWNLOADS=never
# CPython 3.10 uses tomli for tooling that reads TOML. The runtime lock
# includes tomli too, but source tools also run before the EI environment exists.
PYTHON_TOOLS=("$EI_PYTHON")
if [[ -z "$BUNDLE" ]] && ! "$EI_PYTHON" -c 'import importlib.util, sys; sys.exit(not (importlib.util.find_spec("tomllib") or importlib.util.find_spec("tomli")))' 2>/dev/null; then
  PYTHON_TOOLS=(uv run --no-project --python "$EI_PYTHON" --with tomli==2.5.0 python)
fi
if [[ "${ISOS_INSTALL_CONFIG+x}" == x ]]; then
  [[ "$ISOS_INSTALL_CONFIG" == /* && -f "$ISOS_INSTALL_CONFIG" ]] || {
    echo 'ISOS_INSTALL_CONFIG must name an existing absolute file' >&2; exit 2;
  }
fi
if [[ -z "$PREFIX" ]]; then
  PREFIX="$("${PYTHON_TOOLS[@]}" "$ROOT/scripts/install_config.py" "$ROOT")"
fi
[[ "$PREFIX" == /* ]] || { echo 'install prefix must be absolute' >&2; exit 2; }
[[ -z "$BUNDLE" || "$BUNDLE" == /* ]] || { echo 'bundle path must be absolute' >&2; exit 2; }
[[ -z "$BUNDLE_OUTPUT" || "$BUNDLE_OUTPUT" == /* ]] || { echo 'bundle output must be absolute' >&2; exit 2; }
if [[ -z "$BUNDLE" ]]; then
  [[ -f "$ROOT/Cargo.toml" && -f "$ROOT/ui/package.json" && -f "$ROOT/ei/pyproject.toml" ]] || {
    echo 'install.sh requires a complete IsOS checkout' >&2; exit 2;
  }
fi
for command_name in sha256sum; do
  command -v "$command_name" >/dev/null || { echo "missing build tool: $command_name" >&2; exit 127; }
done
if [[ -z "$BUNDLE" ]]; then
  CARGO_BIN="$(command -v cargo || true)"
  if [[ -z "$CARGO_BIN" ]]; then
    CARGO_BIN="${CARGO_HOME:-$HOME/.cargo}/bin/cargo"
  fi
  [[ -x "$CARGO_BIN" ]] || { echo "missing build tool: cargo (checked PATH and $CARGO_BIN)" >&2; exit 127; }
  if (( BUILD )); then
    for command_name in node npm protoc; do
      command -v "$command_name" >/dev/null || { echo "missing build tool: $command_name" >&2; exit 127; }
    done
  fi
fi
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
[[ "$TARGET_DIR" == /* ]] || TARGET_DIR="$ROOT/$TARGET_DIR"
if [[ -z "$BUNDLE" ]] && (( BUILD )); then
  log_install info build_starting
  UI_TOOL_VERSIONS="$(cd "$ROOT/ui" && node --version && npm --version)"
  UI_LOCK_HASH="$(
    { sha256sum < "$ROOT/ui/package-lock.json"; printf '%s\n' "$UI_TOOL_VERSIONS"; } |
      sha256sum | cut -d' ' -f1
  )"
  if [[ ! -d "$ROOT/ui/node_modules" || ! -f "$ROOT/ui/node_modules/.isos-lock-hash" || "$(cat "$ROOT/ui/node_modules/.isos-lock-hash")" != "$UI_LOCK_HASH" ]]; then
    ( cd "$ROOT/ui" && npm ci --engine-strict ) 2>&1 | log_build_output
    printf '%s\n' "$UI_LOCK_HASH" > "$ROOT/ui/node_modules/.isos-lock-hash"
  else
    log_install info build_ui_dependencies_unchanged
  fi
  log_install info build_cargo
  if python3 "$ROOT/scripts/rust_build_cache.py" release check; then
    log_install info build_cargo_unchanged
  else
    ( cd "$ROOT" && "$CARGO_BIN" build --locked --release --workspace --manifest-path "$ROOT/Cargo.toml" ) 2>&1 | log_build_output
    python3 "$ROOT/scripts/rust_build_cache.py" release write
  fi
  log_install info build_ei
  if "${PYTHON_TOOLS[@]}" "$ROOT/scripts/ei_build_cache.py" check; then
    log_install info build_ei_unchanged
  else
    "$ROOT/scripts/ei/platform/dispatch.sh" build 2>&1 | log_build_output
    "${PYTHON_TOOLS[@]}" "$ROOT/scripts/ei_build_cache.py" write
  fi
  log_install info build_ui
  if python3 "$ROOT/scripts/ui_build_cache.py" release check && ( cd "$ROOT/ui" && node scripts/verify-bundles.mjs >/dev/null ); then
    log_install info build_ui_unchanged
  else
    ( cd "$ROOT/ui" && npm run build ) 2>&1 | log_build_output
    python3 "$ROOT/scripts/ui_build_cache.py" release write
  fi
  log_install info build_completed
fi
# Prepare EOS contract resources for source packaging.
CONTRACT_SCHEMAS="$ROOT/data/generated/contracts/installer/schemas"
if [[ -z "$BUNDLE" ]]; then
  if (( BUILD )); then
    node "$ROOT/scripts/generate_client_contracts.mjs" --output "$CONTRACT_SCHEMAS/isos"
    if [[ ! -x "$ROOT/ei/.venv/bin/python" ]]; then
      uv sync --project "$ROOT/ei" --python "$EI_PYTHON" --locked --all-extras --no-install-project
    fi
    uv run --project "$ROOT/ei" --python "$EI_PYTHON" --no-sync \
      python "$ROOT/scripts/generate_eos_contracts.py" --output "$CONTRACT_SCHEMAS"
    uv run --project "$ROOT/ei" --python "$EI_PYTHON" --no-sync \
      python "$ROOT/scripts/generate_north_http_openapi.py" --runtime-root "$CONTRACT_SCHEMAS" \
      --output "$CONTRACT_SCHEMAS/north-http.openapi.json"
  fi
  "$EI_PYTHON" "$ROOT/scripts/contract_manifest.py" --root "$CONTRACT_SCHEMAS" \
    --output "$CONTRACT_SCHEMAS/eos.manifest.json" \
    --lock "$ROOT/contract/manifest.lock.json" --check
fi
# End EOS contract resource preparation.
mkdir -p "$PREFIX/releases" "$PREFIX/bin"
STAGE="$(mktemp -d "$PREFIX/releases/.stage.XXXXXX")"
cleanup() { [[ -z "${STAGE:-}" ]] || rm -rf -- "$STAGE"; }
trap cleanup EXIT
if [[ -n "$BUNDLE" ]]; then
  python3 - "$BUNDLE" "$STAGE" <<'PY'
import pathlib
import sys
import tarfile

archive, root = pathlib.Path(sys.argv[1]), pathlib.Path(sys.argv[2])
with tarfile.open(archive, "r:gz") as source:
  for item in source:
    path = pathlib.PurePosixPath(item.name)
    if path.is_absolute() or ".." in path.parts or not (item.isfile() or item.isdir()):
      raise SystemExit(f"unsafe bundle entry: {item.name}")
    target = root.joinpath(*path.parts)
    if item.isdir():
      target.mkdir(parents=True, exist_ok=True)
    else:
      target.parent.mkdir(parents=True, exist_ok=True)
      with source.extractfile(item) as content, target.open("wb") as output:
        output.write(content.read())
      target.chmod(item.mode & 0o755)
PY
  [[ -x "$STAGE/bin/isos" && -x "$STAGE/libexec/isos" && -f "$STAGE/MANIFEST.sha256" ]] || {
    echo 'bundle is missing required IsOS files' >&2; exit 1;
  }
  for program in aether-profile aether-runtime aether-server; do
    [[ -x "$STAGE/libexec/$program" ]] || { echo "bundle is missing EOS program: $program" >&2; exit 1; }
  done
  [[ -f "$STAGE/libexec/libaether_runtime.so" ]] || { echo 'bundle is missing EOS demo node library' >&2; exit 1; }
  [[ -f "$STAGE/share/isos/ui/web/index.html" && -f "$STAGE/share/isos/ui/tui/index.js" && -f "$STAGE/share/isos/config/isos.toml" && -x "$STAGE/share/isos/ei/bin/ei" ]] || {
    echo 'bundle is missing required UI, config, or EI files' >&2; exit 1;
  }
  ( cd "$STAGE" && sha256sum -c MANIFEST.sha256 >/dev/null )
  VERSION="$(cat "$STAGE/VERSION")"
  python3 - "$STAGE/RELEASE.json" "$VERSION" <<'PY'
import json
import os
import pathlib
import platform
import sys

manifest = json.loads(pathlib.Path(sys.argv[1]).read_text())
if manifest.get("schema_version") != "1" or manifest.get("product_version") != sys.argv[2]:
  raise SystemExit("bundle release identity mismatch")
if manifest.get("os") != "linux" or manifest.get("architecture") != platform.machine():
  raise SystemExit("bundle platform does not match this host")
profile = json.loads(os.environ["ISOS_SYSTEM_PROFILE_JSON"])
python_version = manifest.get("python_version", "3.12")
if python_version != profile["python_version"]:
    raise SystemExit(
        f"bundle requires CPython {python_version}, selected {profile['python_version']}; "
        "select a matching Python with --python-path or use a matching bundle"
    )
if "distribution_version" in manifest and (
    manifest.get("distribution") != profile["distribution"]
    or manifest["distribution_version"] != profile["distribution_version"]
):
    raise SystemExit("bundle Ubuntu profile does not match the selected host")
PY
  "$EI_PYTHON" "$ROOT/scripts/authoring_sdk_inventory.py" verify "$STAGE"
else
  [[ -x "$TARGET_DIR/release/isos" && -f "$ROOT/ui/dist/local/index.html" ]] || {
    echo 'IsOS binary or Web UI build is missing' >&2; exit 1;
  }
  [[ -f "$ROOT/ui/dist/tui/index.js" ]] || { echo 'TUI build is missing' >&2; exit 1; }
  VERSION="$("$TARGET_DIR/release/isos" --version | awk '{print $2}')"
mkdir -p "$STAGE/bin" "$STAGE/libexec" "$STAGE/share/isos/ui" "$STAGE/share/isos/config" "$STAGE/share/isos/ei"
cp "$TARGET_DIR/release/isos" "$STAGE/libexec/isos"
for program in aether-profile aether-runtime aether-server; do
  [[ -x "$TARGET_DIR/release/$program" ]] || { echo "required EOS binary missing: $program" >&2; exit 1; }
  cp "$TARGET_DIR/release/$program" "$STAGE/libexec/$program"
done
[[ -f "$TARGET_DIR/release/libaether_runtime.so" ]] || { echo 'required EOS demo node library missing' >&2; exit 1; }
cp "$TARGET_DIR/release/libaether_runtime.so" "$STAGE/libexec/libaether_runtime.so"
cp -a "$ROOT/ui/dist/local" "$STAGE/share/isos/ui/web"
cp -a "$ROOT/ui/dist/tui" "$STAGE/share/isos/ui/tui"
contract_python="$ROOT/ei/.venv/bin/python"
[[ -x "$contract_python" ]] || contract_python="$EI_PYTHON"
"$contract_python" "$ROOT/scripts/stage_install_contracts.py" --source "$ROOT/contract" \
  --generated-schemas "$CONTRACT_SCHEMAS" --output "$STAGE/share/isos/contract"
SDK="$STAGE/share/isos/sdk"
"$STAGE/libexec/isos" build-official-bindings --output "$SDK"
mkdir -p "$SDK/include"
cp "$ROOT/crates/eos-node-interface/include/"{isos_node_v1.hpp,isos_node_json.hpp} \
  "$ROOT/contract/node/isos_node_v1.h" "$SDK/include/"
"${PYTHON_TOOLS[@]}" "$ROOT/scripts/stage_rust_authoring_sdk.py" --source "$ROOT" --cargo "$CARGO_BIN" --output "$SDK/rust"
SOURCE_COMMIT="$(git -C "$ROOT" rev-parse HEAD 2>/dev/null || true)"
"$EI_PYTHON" "$ROOT/scripts/authoring_sdk_inventory.py" create "$SDK" --version "$VERSION" --commit "$SOURCE_COMMIT"
SDK_SHA256="$(sha256sum "$SDK/SDK.json" | cut -d' ' -f1)"
# Stage shipped configuration only; active checkout overrides never enter bundles.
CANONICAL="$ROOT/config"
python3 - "$CANONICAL" <<'PYCONFIG'
from pathlib import Path
import sys
root = Path(sys.argv[1]).resolve()
for name in ("ei.toml", "prompt.md", "eos.toml", "isos.toml", "ui.toml"):
  path = root / name
  if path.is_symlink() or not path.is_file() or path.resolve().parent != root:
    raise SystemExit(f"canonical configuration must be a contained regular file: {name}")
PYCONFIG
mkdir -p "$STAGE/share/isos/config"
for config_name in ei.toml prompt.md eos.toml isos.toml ui.toml; do
  cp "$CANONICAL/$config_name" "$STAGE/share/isos/config/"
done
# The operator's local goal must never seed a product bundle.
: > "$STAGE/share/isos/config/mission.md"
# End shipped configuration staging.
cp "$ROOT/LICENSE" "$STAGE/share/isos/LICENSE"
cp "$ROOT/install.sh" "$STAGE/share/isos/install.sh"
mkdir -p "$STAGE/share/isos/scripts"
cp "$ROOT/scripts/install_config.py" "$ROOT/scripts/jsonl_log.py" "$ROOT/scripts/log_directory.py" "$STAGE/share/isos/scripts/"
cp "$ROOT/scripts/authoring_sdk_inventory.py" "$ROOT/scripts/system_platform.py" "$STAGE/share/isos/scripts/"
cp -a "$ROOT/ei/bin" "$STAGE/share/isos/ei/bin"
cp -a "$ROOT/ei/package" "$STAGE/share/isos/ei/pkg"
shopt -s nullglob
EI_WHEELS=("$ROOT/ei/dist/ei-${VERSION}-py3-none-linux_"*.whl)
shopt -u nullglob
if (( ${#EI_WHEELS[@]} != 1 )); then
  echo "expected exactly one Linux EI wheel for ${VERSION}; found ${#EI_WHEELS[@]}" >&2
  exit 1
fi
command -v uv >/dev/null || { echo 'uv is required to install EI dependencies' >&2; exit 127; }
shopt -s nullglob
FOUNDATION_WHEELS=("$ROOT/crates/island-foundation/dist/isos_foundation-${VERSION}-py3-none-linux_"*.whl)
shopt -u nullglob
if (( ${#FOUNDATION_WHEELS[@]} != 1 )); then
  echo "expected exactly one Linux foundation wheel for ${VERSION}; found ${#FOUNDATION_WHEELS[@]}" >&2
  exit 1
fi
# Resolve the runtime from the reviewed lock, then add the two matching local wheels.
EI_INTERPRETER="$EI_PYTHON"
EI_REQUIREMENTS="$STAGE/.ei-runtime-requirements.txt"
uv export --project "$ROOT/ei" --locked --format requirements-txt --no-dev \
  --no-emit-project --no-emit-package isos-foundation --output-file "$EI_REQUIREMENTS" --quiet
uv pip install --target "$STAGE/share/isos/ei/pkg" --python "$EI_INTERPRETER" \
  --require-hashes --requirements "$EI_REQUIREMENTS"
uv pip install --target "$STAGE/share/isos/ei/pkg" --python "$EI_INTERPRETER" \
  --no-deps "${FOUNDATION_WHEELS[0]}" "${EI_WHEELS[0]}"
rm -- "$EI_REQUIREMENTS"
cat > "$STAGE/bin/isos" <<'LAUNCHER'
#!/usr/bin/env bash
set -euo pipefail
RELEASE_ROOT="$(cd "$(dirname "$(readlink -f "${BASH_SOURCE[0]}")")/.." && pwd)"
export ISOS_CLI_LAUNCHER="${ISOS_CLI_LAUNCHER:-$RELEASE_ROOT/bin/isos}"
WORKSPACE_CHECKOUT=0
PROFILE_REQUEST=0
for argument in "$@"; do
  case "$argument" in --profile|--profile=*) PROFILE_REQUEST=1 ;; esac
done
[[ -z "${ISOS_PROFILE:-}" ]] || PROFILE_REQUEST=1
if (( ! PROFILE_REQUEST )) && [[ -z "${ISOS_HOME:-}" && "${ISLAND_MODE:-}" != system ]]; then
  WORKSPACE_ROOT="${ISOS_SOURCE_ROOT:-$(pwd -P)}"
  if [[ -f "$WORKSPACE_ROOT/Cargo.toml" && -d "$WORKSPACE_ROOT/crates/isos-server" ]]; then
    WORKSPACE_CHECKOUT=1
    export ISOS_SOURCE_ROOT="$WORKSPACE_ROOT"
    if [[ -f "$WORKSPACE_ROOT/data/isos/system-platform.json" ]]; then
      export ISOS_SYSTEM_PLATFORM_PROFILE="$WORKSPACE_ROOT/data/isos/system-platform.json"
    fi
  fi
fi
export ISOS_MODE="${ISOS_MODE:-product}"
if [[ "$WORKSPACE_CHECKOUT" == 1 ]]; then
  export ISOSUI_TUI_ENTRY="${ISOSUI_TUI_ENTRY:-$WORKSPACE_ROOT/ui/dist/tui/index.js}"
else
  if [[ -f "$RELEASE_ROOT/SYSTEM-PLATFORM.json" ]]; then
    export ISOS_SYSTEM_PLATFORM_PROFILE="$RELEASE_ROOT/SYSTEM-PLATFORM.json"
    python_path="$(python3 -c 'import json, sys; print(json.load(open(sys.argv[1]))["python_executable"])' "$ISOS_SYSTEM_PLATFORM_PROFILE")"
    export EI_PYTHON="$python_path"
    unset ISLAND_PYTHON
  fi
  export ISOSUI_DIST_DIR="${ISOSUI_DIST_DIR:-$RELEASE_ROOT/share/isos/ui/web}"
  export ISOSUI_TUI_ENTRY="${ISOSUI_TUI_ENTRY:-$RELEASE_ROOT/share/isos/ui/tui/index.js}"
  export ISOS_AETHER_BIN_DIR="${ISOS_AETHER_BIN_DIR:-$RELEASE_ROOT/libexec}"
  export ISOS_EI_BIN_DIR="${ISOS_EI_BIN_DIR:-$RELEASE_ROOT/share/isos/ei/bin}"
  export ISOS_EI_DEFAULTS_DIR="${ISOS_EI_DEFAULTS_DIR:-$RELEASE_ROOT/share/isos/config}"
  export ISOS_EI_FACTORY_DEFAULTS_DIR="${ISOS_EI_FACTORY_DEFAULTS_DIR:-$RELEASE_ROOT/share/isos/config}"
fi
exec "$RELEASE_ROOT/libexec/isos" "$@"
LAUNCHER
chmod 755 "$STAGE/bin/isos"
printf '%s\n' "$VERSION" > "$STAGE/VERSION"
python3 - "$STAGE/RELEASE.json" "$VERSION" "$SOURCE_COMMIT" "$SDK_SHA256" <<'PY'
import json
import os
import pathlib
import platform
import sys

path, version, commit, sdk_sha256 = sys.argv[1:]
pathlib.Path(path).write_text(json.dumps({
  "schema_version": "1",
  "product_version": version,
  "os": "linux",
  "architecture": platform.machine(),
  "distribution": json.loads(os.environ["ISOS_SYSTEM_PROFILE_JSON"])["distribution"],
  "distribution_version": json.loads(os.environ["ISOS_SYSTEM_PROFILE_JSON"])["distribution_version"],
  "python_version": json.loads(os.environ["ISOS_SYSTEM_PROFILE_JSON"])["python_version"],
  "source_commit": commit or None,
  "authoring_sdk_sha256": sdk_sha256,
}, sort_keys=True) + "\n")
PY
( cd "$STAGE" && find bin libexec share VERSION RELEASE.json -type f -print0 | sort -z | xargs -0 sha256sum ) > "$STAGE/MANIFEST.sha256"
( cd "$STAGE" && sha256sum -c MANIFEST.sha256 >/dev/null )
"$EI_PYTHON" "$ROOT/scripts/authoring_sdk_inventory.py" verify "$STAGE"
fi
[[ "$VERSION" =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo 'invalid IsOS version' >&2; exit 1; }
if [[ -n "$BUNDLE_OUTPUT" ]]; then
  ( cd "$STAGE" && tar --hard-dereference -czf "$BUNDLE_OUTPUT" bin libexec share VERSION RELEASE.json MANIFEST.sha256 )
  ( cd "$(dirname "$BUNDLE_OUTPUT")" && sha256sum "$(basename "$BUNDLE_OUTPUT")" > "$(basename "$BUNDLE_OUTPUT").sha256" )
fi
# Host-specific absolute paths are installation state, outside the portable bundle.
printf '%s\n' "$ISOS_SYSTEM_PROFILE_JSON" > "$STAGE/SYSTEM-PLATFORM.json"
RELEASE="${VERSION}-$(date -u +%Y%m%dT%H%M%SZ)-$$"
FINAL="$PREFIX/releases/$RELEASE"
mv -- "$STAGE" "$FINAL"
STAGE=''
ln -s "$FINAL" "$PREFIX/.current.new.$$"
mv -Tf "$PREFIX/.current.new.$$" "$PREFIX/current"
ln -sfn "$PREFIX/current/bin/isos" "$PREFIX/bin/isos"
"$PREFIX/bin/isos" --version
printf 'Installed IsOS %s at %s\n' "$VERSION" "$PREFIX/bin/isos"
log_install info "install_completed version=$VERSION prefix=$PREFIX"
