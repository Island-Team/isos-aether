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
MODE="${ISOS_MODE-$(python3 - "$ROOT" <<'PYMODE'
import os
import pathlib
import sys
import tomllib

root = pathlib.Path(sys.argv[1])
explicit = os.environ.get("ISOS_CONFIG")
path = root / "config/isos.toml" if explicit is None else pathlib.Path(explicit)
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
  if LOG_ROOT="$(python3 "$ROOT/scripts/log_directory.py" "${LOG_DIRECTORY_ARGS[@]}" --bootstrap="$LAUNCH_COMMAND" 2>/dev/null)"; then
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
  if (( ! QUIET_LAUNCH )); then
    if [[ "${3:-}" == bootstrap ]]; then
      selected_dir="$(python3 "$ROOT/scripts/log_directory.py" "${LOG_DIRECTORY_ARGS[@]}" --bootstrap="$LAUNCH_COMMAND" 2>/dev/null)" || return 0
    else
      selected_dir="$(python3 "$ROOT/scripts/log_directory.py" "${LOG_DIRECTORY_ARGS[@]}" 2>/dev/null)" || return 0
    fi
    mkdir -p "$selected_dir" 2>/dev/null || return 0
    chmod 700 "$selected_dir" 2>/dev/null || return 0
    python3 "$ROOT/scripts/jsonl_log.py" "$selected_dir/launcher.jsonl" "$1" isos.launcher@aether-v0.2.3 "$2" --fields "{\"launch_id\":\"$ISOS_LAUNCH_ID\"}" 2>/dev/null || return 0
  fi
  return 0
}
log_launcher info "launcher_starting command=${LAUNCH_COMMAND:-default}" bootstrap
trap 'status=$?; trap - ERR; log_launcher error "launcher_failed status=$status"; exit "$status"' ERR
relay_stderr() {
  while IFS= read -r line; do
    log_launcher error "child_stderr $line"
    printf '%s\n' "$line" >&2
  done
}

case "$MODE" in
  dev)
    BIN="${CARGO_TARGET_DIR:-$ROOT/target}"
    [[ "$BIN" == /* ]] || BIN="$ROOT/$BIN"
    BIN="$BIN/debug/isos"
    [[ -x "$BIN" ]] || { echo "Local IsOS build missing at $BIN; run cargo build --workspace" >&2; exit 127; }
    export ISOS_MODE=dev
    if (( ! PROFILE_REQUEST )); then
      export ISOS_HOME="${ISOS_HOME:-$ROOT}"
      if [[ -f "$ROOT/config/ui.toml" ]]; then
        export ISOSUI_CONFIG="${ISOSUI_CONFIG:-${ISOS_CONFIG:-$ROOT/config/ui.toml}}"
      fi
      if [[ -f "$ROOT/config/isos.toml" ]]; then
        export ISOS_CONFIG="${ISOS_CONFIG:-$ROOT/config/isos.toml}"
      fi
    fi
    export ISOSUI_TUI_ENTRY="${ISOSUI_TUI_ENTRY:-$ROOT/ui/dist/tui/index.js}"
    log_launcher info "launcher_exec mode=dev binary=$BIN" bootstrap
    if (( STOP_REQUEST )); then
      exec "$BIN" "$@"
    fi
    exec 2> >(relay_stderr)
    exec "$BIN" "$@"
    ;;
  product) export ISOS_MODE=product ;;
  *) echo 'IsOS mode must be dev or product' >&2; exit 2 ;;
esac
PREFIX="${ISOS_INSTALL_ROOT:-}"
if [[ -z "$PREFIX" ]]; then
  if (( STOP_REQUEST )); then
    if ! PREFIX="$(python3 "$ROOT/scripts/install_config.py" "$ROOT" 2>/dev/null)"; then
      PREFIX="$HOME/.local/isos"
    fi
  else
    PREFIX="$(python3 "$ROOT/scripts/install_config.py" "$ROOT")"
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
  export ISOS_HOME="$ROOT"
  if [[ -f "$ROOT/config/ui.toml" ]]; then
    export ISOSUI_CONFIG="${ISOSUI_CONFIG:-${ISOS_CONFIG:-$ROOT/config/ui.toml}}"
  fi
  if [[ -f "$ROOT/config/isos.toml" ]]; then
    export ISOS_CONFIG="${ISOS_CONFIG:-$ROOT/config/isos.toml}"
  fi
fi
log_launcher info "launcher_exec binary=$LAUNCHER" bootstrap
if (( STOP_REQUEST )); then
  exec "$LAUNCHER" "$@"
fi
exec 2> >(relay_stderr)
exec "$LAUNCHER" "$@"
