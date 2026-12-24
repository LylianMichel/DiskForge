#!/usr/bin/env bash
# Builds only the local dormant crate and its synthetic tests. No installer,
# network/listener, Docker, credentials, arguments or real user directories.
set -euo pipefail
if [ "$#" -ne 0 ]; then
  echo "No arguments allowed: isolated synthetic fixture suite only." >&2
  exit 2
fi
cd "$(dirname "$0")/.."
manifest=crates/diskforge-homecloud/Cargo.toml
if ! command -v cargo >/dev/null || ! command -v rustc >/dev/null; then
  echo "Rust/Cargo unavailable; use the approved development toolchain." >&2
  exit 3
fi
rustc --version
cargo --version
cargo fmt --manifest-path "$manifest" -- --check
cargo build --release --offline --locked --manifest-path "$manifest" --lib
cargo test --release --offline --locked --manifest-path "$manifest"
