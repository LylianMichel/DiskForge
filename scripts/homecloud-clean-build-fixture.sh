#!/usr/bin/env bash
# Clean build target only, not installation or release.
set -euo pipefail
if [ "$#" -ne 0 ]; then
  echo "No arguments allowed: isolated build fixture only." >&2
  exit 2
fi
cd "$(dirname "$0")/.."
target="$(mktemp -d)"
# Only remove the temporary build root created by this invocation.
trap 'rm -rf -- "$target"' EXIT
export CARGO_TARGET_DIR="$target"
bash scripts/homecloud-reproduce-fixtures.sh
