#!/usr/bin/env bash
# No arguments, no user directories, no service. Rust test allocates private temporary fixtures.
set -euo pipefail
if [ "$#" -ne 0 ]; then
  echo "This script accepts no files or paths; synthetic fixtures only." >&2
  exit 2
fi
cd "$(dirname "$0")/.."
cargo test --release --offline --locked --manifest-path crates/diskforge-homecloud/Cargo.toml storage_service::tests::backup_restore_new_instance_preserves_acl_and_immutable_data -- --exact
