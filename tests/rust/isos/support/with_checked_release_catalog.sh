#!/usr/bin/env bash
set -euo pipefail

if [[ $# -lt 3 ]]; then
  echo "usage: $0 EVIDENCE_DIR RELEASE_PATH COMMAND [ARG ...]" >&2
  exit 2
fi

support_dir=$(cd -- "$(dirname -- "$0")" && pwd)
evidence_dir=$1
release_path=$2
shift 2
ip -j link | python3 -c '
import json, sys
interfaces = [item["ifname"] for item in json.load(sys.stdin)]
if interfaces != ["lo"]:
    sys.exit("checked-release fixture requires a loopback-only network namespace")
'
mkdir -p -- "$evidence_dir"
evidence_dir=$(realpath -- "$evidence_dir")
state=$(mktemp -d)
catalog_pid=

cleanup() {
  if [[ -n "$catalog_pid" ]]; then
    kill "$catalog_pid" 2>/dev/null || true
    wait "$catalog_pid" 2>/dev/null || true
  fi
  rm -r -- "$state"
}
trap cleanup EXIT

coproc CATALOG {
  exec python3 "$support_dir/checked_release_catalog.py" \
    --state "$state/tls" --release-path "$release_path" \
    --expected-manifest "$state/manifest.json" \
    --attempt "$state/attempt.json" \
    --log "$evidence_dir/catalog-requests.log" 2>>"$evidence_dir/catalog-errors.log"
}
catalog_pid=${CATALOG_PID:-}
catalog_output=${CATALOG[0]:-}
if [[ -z "$catalog_output" ]] || ! IFS= read -r -t 30 port <&"$catalog_output" || [[ ! "$port" =~ ^[0-9]+$ ]]; then
  echo "checked-release catalog fixture did not start; see $evidence_dir/catalog-errors.log" >&2
  exit 1
fi

ISOS_TEST_CHECKED_CATALOG_PROXY="http://127.0.0.1:$port" \
  ISOS_TEST_CHECKED_CATALOG_CA="$state/tls/ca.pem" \
ISOS_TEST_CHECKED_CATALOG_ATTEMPT="$state/attempt.json" \
ISOS_TEST_CHECKED_CATALOG_EVENTS="$evidence_dir/catalog-requests.log" \
  ISOS_TEST_CHECKED_CATALOG_MANIFEST="$state/manifest.json" "$@"
