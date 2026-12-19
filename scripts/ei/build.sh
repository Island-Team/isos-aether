#!/usr/bin/env bash
# Build the EI wheel from the source checkout on supported Linux architectures.
set -euo pipefail

if ! command -v uv >/dev/null 2>&1; then
  echo "ei-build: uv is required; install it from https://docs.astral.sh/uv/" >&2
  exit 127
fi

command -v protoc >/dev/null || { echo 'ei-build: system protoc is required to build North HTTP OpenAPI' >&2; exit 127; }
EI_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../../ei" && pwd)"

# Foundation is built explicitly with the EI distribution; runtime imports never build it.
PYTHON_REQUEST="${EI_PYTHON:-${EI_PYTHON_VERSION:-$(command -v python3)}}"
export UV_PYTHON_DOWNLOADS=never
uv build "$EI_ROOT/../crates/island-foundation" --python "$PYTHON_REQUEST" --out-dir "$EI_ROOT/../crates/island-foundation/dist" --wheel
cd "$EI_ROOT"
if [[ -f "$EI_ROOT/../contract/node/isos_node_v1.h" ]]; then
  cmp "$EI_ROOT/native/isos_node_v1.h" "$EI_ROOT/../contract/node/isos_node_v1.h"
fi
cc -std=c11 -O2 -fPIC -shared -I "$EI_ROOT/native" \
  "$EI_ROOT/native/demo_stage.c" -o "$EI_ROOT/native/libei_demo_stage.so"
uv sync --locked --python "$PYTHON_REQUEST" --all-extras --no-install-project
"$EI_ROOT/.venv/bin/python" "$EI_ROOT/../scripts/ei/generate_eos_proto.py"
uv sync --locked --python "$PYTHON_REQUEST" --all-extras --no-build-isolation
# Operator JSON exports come from the owning Python models.
"$EI_ROOT/.venv/bin/python" "$EI_ROOT/../scripts/ei/check_northbound_schemas.py" \
  --output "$EI_ROOT/../data/generated/contracts/ei/northbound"
# Shared JSON payload resources are generated Build outputs, not wheel imports.
"$EI_ROOT/.venv/bin/python" "$EI_ROOT/../scripts/generate_eos_contracts.py"
"$EI_ROOT/.venv/bin/python" "$EI_ROOT/../scripts/generate_north_http_openapi.py"
node "$EI_ROOT/../scripts/generate_client_contracts.mjs"
"$EI_ROOT/.venv/bin/python" "$EI_ROOT/../scripts/check_contract_catalog.py" >/dev/null
exec uv build --python "$PYTHON_REQUEST" --wheel --no-build-isolation "$@"
