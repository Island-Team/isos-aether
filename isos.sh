#!/usr/bin/env bash
# Run local builds in dev mode or the installed product in product mode.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export ISOS_CLI_LAUNCHER="$ROOT/isos"
# Source-checkout overrides are fallback values; explicit process exports win.
if [[ -f "$ROOT/Cargo.toml" && -f "$ROOT/.env" ]]; then
  ISOS_DOTENV_EXPORTS="$(python3 "$ROOT/scripts/load_env.py" "$ROOT/.env")"
  eval "$ISOS_DOTENV_EXPORTS"
  unset ISOS_DOTENV_EXPORTS
fi
PROFILE_REQUEST=0
QUIET_LAUNCH=0
for argument in "$@"; do
  case "$argument" in
    --profile|--profile=*) PROFILE_REQUEST=1; QUIET_LAUNCH=1 ;;
    -v|-V|--version|-h|--help|--generate-completion|--generate-completion=*) QUIET_LAUNCH=1 ;;
  esac
done
[[ -z "${ISOS_PROFILE:-}" ]] || { PROFILE_REQUEST=1; QUIET_LAUNCH=1; }
BOOTSTRAP=python3
if [[ -x "$ROOT/ei/.venv/bin/python" ]]; then
  BOOTSTRAP="$ROOT/ei/.venv/bin/python"
fi
MODE="${ISOS_MODE-$("$BOOTSTRAP" - "$ROOT" <<'PYMODE'
import os
import pathlib
import sys
try:
    import tomllib
except ImportError:
    import tomli as tomllib

root = pathlib.Path(sys.argv[1])
explicit = os.environ.get("ISOS_CONFIG")
home = os.environ.get("ISOS_HOME")
config_root = pathlib.Path(home) / "config" if home else root / "data/isos/config"
path = config_root / "isos.toml" if explicit is None else pathlib.Path(explicit)
if explicit is not None and (not path.is_absolute() or not path.is_file()):
    raise SystemExit("ISOS_CONFIG must name an existing absolute file")
default = "dev" if (root / "data/isos/dev-build-ready").is_file() else "product"
if path.is_file():
    default = tomllib.loads(path.read_text()).get("launch", {}).get("mode", default)
print(default)
PYMODE
)}"
LAUNCH_COMMAND=''
LOG_DEPLOYMENT=''
LOG_NEXT_ARGUMENT=''
for argument in "$@"; do
  if [[ "$LOG_NEXT_ARGUMENT" == deployment ]]; then
    LOG_DEPLOYMENT="$argument"; LOG_NEXT_ARGUMENT=''; continue
  fi
  if [[ "$LOG_NEXT_ARGUMENT" == profile ]]; then
    LOG_NEXT_ARGUMENT=''; continue
  fi
  case "$argument" in
    --deployment) LOG_NEXT_ARGUMENT=deployment ;;
    --deployment=*) LOG_DEPLOYMENT="${argument#--deployment=}" ;;
    --profile) LOG_NEXT_ARGUMENT=profile ;;
    --profile=*|-*) ;;
    *) [[ -n "$LAUNCH_COMMAND" ]] || LAUNCH_COMMAND="$argument" ;;
  esac
done
[[ "$LAUNCH_COMMAND" != status ]] || QUIET_LAUNCH=1
STOP_REQUEST=0
if [[ "$LAUNCH_COMMAND" == stop ]]; then
  STOP_REQUEST=1
  QUIET_LAUNCH=1
fi
LOG_DIRECTORY_ARGS=("$ROOT")
[[ -z "$LOG_DEPLOYMENT" ]] || LOG_DIRECTORY_ARGS+=(--deployment="$LOG_DEPLOYMENT")
# Diagnostics must never decide whether the native command may execute.
if (( ! QUIET_LAUNCH )); then
  if LOG_ROOT="$("$BOOTSTRAP" "$ROOT/scripts/log_directory.py" "${LOG_DIRECTORY_ARGS[@]}" --bootstrap="$LAUNCH_COMMAND" 2>/dev/null)"; then
    export ISOS_LAUNCH_LOG_ROOT="$LOG_ROOT"
  fi
  # Diagnostic identity only; it joins pending bootstrap records to this launch.
  if launch_stamp="$(date -u +%s%N 2>/dev/null)"; then
    export ISOS_LAUNCH_ID="l$launch_stamp-$$"
  else
    export ISOS_LAUNCH_ID="l$$-$RANDOM"
  fi
fi
log_launcher() {
  local selected_dir
  local -a message_args=("$2")
  if [[ "${3:-}" == stderr ]]; then
    message_args=(--stdin --stdin-prefix "child_stderr ")
  fi
  if (( ! QUIET_LAUNCH )); then
    if [[ "${3:-}" == bootstrap ]]; then
      selected_dir="$("$BOOTSTRAP" "$ROOT/scripts/log_directory.py" "${LOG_DIRECTORY_ARGS[@]}" --bootstrap="$LAUNCH_COMMAND" 2>/dev/null)" || return 0
    else
      selected_dir="$("$BOOTSTRAP" "$ROOT/scripts/log_directory.py" "${LOG_DIRECTORY_ARGS[@]}" 2>/dev/null)" || return 0
    fi
    mkdir -p "$selected_dir" 2>/dev/null || return 0
    chmod 700 "$selected_dir" 2>/dev/null || return 0
    python3 "$ROOT/scripts/jsonl_log.py" "$selected_dir/launcher.jsonl" "$1" isos.launcher@aether-v0.2.2 "${message_args[@]}" --fields "{\"launch_id\":\"$ISOS_LAUNCH_ID\"}" 2>/dev/null || return 0
  fi
  return 0
}
log_launcher info "launcher_starting command=${LAUNCH_COMMAND:-default}" bootstrap
trap 'status=$?; trap - ERR; log_launcher error "launcher_failed status=$status"; exit "$status"' ERR
relay_stderr() {
  local log_fd log_pid
  exec {log_fd}> >(log_launcher error "" stderr >/dev/null)
  log_pid=$!
  # Copy raw stderr to the terminal without waiting on individual log writes.
  tee --output-error=warn-nopipe "/dev/fd/$log_fd" >&2 || true
  exec {log_fd}>&-
  wait "$log_pid" || true
}

run_native() {
  if (( QUIET_LAUNCH )); then
    exec "$@"
  fi
  local relay_fd relay_pid status=0
  exec {relay_fd}> >(relay_stderr)
  relay_pid=$!
  "$@" 2>&"$relay_fd" {relay_fd}>&- || status=$?
  exec {relay_fd}>&-
  # Drain stderr before returning control to the caller.
  wait "$relay_pid" || true
  return "$status"
}

# Only the checkout launcher owns --all. Keep package builds and the installed
# CLI on their native argument paths, including options named --all.
build_checkout() {
  local build=0 all=0 help=0
  local -a selectors=()
  while (( $# )); do
    case "$1" in
      build) (( build == 0 )) || return 0; build=1 ;;
      --all) (( build && ! all )) || return 0; all=1 ;;
      -h|--help) help=1 ;;
      --profile|--deployment)
        [[ -n "${2:-}" && "$2" != -* ]] || return 0
        selectors+=("$1" "$2")
        shift ;;
      --profile=?*|--deployment=?*) selectors+=("$1") ;;
      *) return 0 ;;
    esac
    shift
  done
  if (( help )); then
    printf '%s\n' 'Checkout option: --all  Rebuild Rust, EI, Web and TUI with local caches before building the node library.'
    (( all )) || return 0
    exit 0
  fi
  (( all == 1 )) || return 0
  exec "$ROOT/install_dev.sh" --rust --python --ui "${selectors[@]}"
}

case "$MODE" in
  dev)
    if [[ "$LAUNCH_COMMAND" == build ]]; then
      build_checkout "$@"
    fi
    BIN="${CARGO_TARGET_DIR:-$ROOT/target}"
    [[ "$BIN" == /* ]] || BIN="$ROOT/$BIN"
    BIN="$BIN/debug/isos"
    [[ -x "$BIN" ]] || { echo "Local IsOS build missing at $BIN; run cargo build --workspace" >&2; exit 127; }
    export ISOS_MODE=dev
    if [[ -f "$ROOT/data/isos/system-platform.json" ]]; then
      export ISOS_SYSTEM_PLATFORM_PROFILE="$ROOT/data/isos/system-platform.json"
      export EI_PYTHON="$ROOT/ei/.venv/bin/python"
      unset ISLAND_PYTHON
    fi
    if (( ! PROFILE_REQUEST )) && [[ "${ISLAND_MODE:-}" != system && -z "${ISOS_HOME:-}" ]]; then
      export ISOS_SOURCE_ROOT="$ROOT"
    fi
    export ISOSUI_TUI_ENTRY="${ISOSUI_TUI_ENTRY:-$ROOT/ui/dist/tui/index.js}"
    log_launcher info "launcher_exec mode=dev binary=$BIN" bootstrap
    if [[ "$LAUNCH_COMMAND" == doctor ]]; then
      selected="${EI_PYTHON:-${ISLAND_PYTHON:-$ROOT/ei/.venv/bin/python}}"
      if ! "$selected" -I -B "$ROOT/ei/node/mission/decision/runner.py"; then
        echo 'isos doctor: Mission sandbox unavailable; continuing with system diagnostics. Mission execution and package Check still require a compatible sandbox.' >&2
      fi
    fi
    run_native "$BIN" "$@"
    exit $?
    ;;
  product) export ISOS_MODE=product ;;
  *) echo 'IsOS mode must be dev or product' >&2; exit 2 ;;
esac
PREFIX="${ISOS_INSTALL_ROOT:-}"
if [[ -z "$PREFIX" ]]; then
  if (( STOP_REQUEST )); then
    if ! PREFIX="$("$BOOTSTRAP" "$ROOT/scripts/install_config.py" "$ROOT" 2>/dev/null)"; then
      PREFIX="$HOME/.local/isos"
    fi
  else
    PREFIX="$("$BOOTSTRAP" "$ROOT/scripts/install_config.py" "$ROOT")"
  fi
fi
if [[ "$PREFIX" != /* ]]; then
  echo 'IsOS install prefix must be absolute' >&2
  exit 2
fi
LAUNCHER="$PREFIX/bin/isos"
if [[ ! -x "$LAUNCHER" ]]; then
  echo "IsOS is not installed at $LAUNCHER; run ./install.sh first" >&2
  exit 127
fi
if (( ! PROFILE_REQUEST )) && [[ "${ISLAND_MODE:-}" != system && -z "${ISOS_HOME:-}" ]]; then
  export ISOS_SOURCE_ROOT="$ROOT"
fi
log_launcher info "launcher_exec binary=$LAUNCHER" bootstrap
run_native "$LAUNCHER" "$@"
