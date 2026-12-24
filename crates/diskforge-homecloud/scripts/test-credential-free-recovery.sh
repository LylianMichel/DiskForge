#!/usr/bin/env bash
# Synthetic Linux recovery test only. No path/account/secret arguments.
set -euo pipefail
if [[ "$(uname -s)" != Linux || "$#" -ne 0 ]]; then
    echo "Expected Linux and no arguments (isolated fixtures only)." >&2
    exit 2
fi
root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd -P)"
cargo test --release --locked --manifest-path "$root/Cargo.toml" --lib \
    storage_service::tests::v5_projected_archive_restores_isolated_acl_with_reset_and_interruption_refusal -- --exact
