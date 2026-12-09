#!/usr/bin/env bash
# Load local credentials and maintain the development SSH tunnels.
set -euo pipefail

SCRIPT="$(readlink -f "${BASH_SOURCE[0]}")"
SCRIPT_DIR="$(cd "$(dirname "$SCRIPT")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"

# Use the same literal fallback values as the source launchers.
exports="$(python3 "$ROOT/scripts/load_env.py" "$ROOT/.env")"
eval "$exports"

exec python3 "$SCRIPT_DIR/ssh-tunnel.py" "$@"
