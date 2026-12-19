#!/usr/bin/env bash
# Capture source packages and seal a prepared Ubuntu checker runtime for review.
set -euo pipefail

if [[ $# != 4 ]]; then
  echo "usage: $0 PYTHON RUNTIME INSTALLED_RELEASE_JSON OUTPUT" >&2
  exit 2
fi

python=$(realpath -e -- "$1")
runtime=$(realpath -e -- "$2")
release=$(realpath -e -- "$3")
output=$4
scripts=$(realpath -e -- "$(dirname -- "$0")")
work=$(mktemp -d)
trap 'rm -rf -- "$work"' EXIT
source_commit=$("$python" -c 'import json, sys; print(json.load(open(sys.argv[1]))["source_commit"])' "$release")
"$python" "$scripts/checker_kit_inventory.py" --python "$python" --runtime "$runtime" \
  --source-commit "$source_commit" --output "$work/inventory"

case "$(dpkg --print-architecture)" in
  amd64) primary=https://archive.ubuntu.com/ubuntu; security=https://security.ubuntu.com/ubuntu ;;
  arm64) primary=https://ports.ubuntu.com/ubuntu-ports; security=$primary ;;
  *) echo 'checker kit source capture requires Ubuntu amd64 or arm64' >&2; exit 2 ;;
esac
codename=$("$python" -c 'import json, sys; print(json.load(open(sys.argv[1]))["distribution"]["version_codename"])' "$work/inventory/runtime-inventory.json")
keyring=/usr/share/keyrings/ubuntu-archive-keyring.gpg
mkdir -p "$work/apt/lists/partial" "$work/apt/cache/archives/partial" "$work/apt/empty"
touch "$work/apt/empty.conf"
cat > "$work/apt/ubuntu.sources" <<EOF
Types: deb-src
URIs: $primary
Suites: $codename $codename-updates
Components: main
Signed-By: $keyring

Types: deb-src
URIs: $security
Suites: $codename-security
Components: main
Signed-By: $keyring
EOF
cat > "$work/apt/apt.conf" <<EOF
Dir::Etc::main "$work/apt/empty.conf";
Dir::Etc::parts "$work/apt/empty";
Dir::Etc::sourcelist "$work/apt/ubuntu.sources";
Dir::Etc::sourceparts "$work/apt/empty";
Dir::State::lists "$work/apt/lists";
Dir::Cache "$work/apt/cache";
Acquire::AllowInsecureRepositories "false";
Acquire::Retries "3";
APT::Get::AllowUnauthenticated "false";
EOF
export APT_CONFIG="$work/apt/apt.conf"
apt-get -o APT::Update::Error-Mode=any update
"$python" "$scripts/checker_kit_sources.py" --inventory "$work/inventory/runtime-inventory.json" \
  --output "$work/sources"
"$python" "$scripts/seal_checker_kit.py" --release "$release" --runtime "$runtime" \
  --inventory "$work/inventory/runtime-inventory.json" --sources "$work/sources" --output "$output"
