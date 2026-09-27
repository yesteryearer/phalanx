#!/bin/sh
# The gate between slices: format, lints, tests and the WebAssembly build.
# It runs at low priority; .cargo/config.toml limits cargo to two jobs and two test threads.
set -eu
cd "$(dirname "$0")/.."
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
run() { echo "== $*"; nice -n 19 "$@"; }
run cargo fmt --all --check
run cargo clippy --workspace --all-targets -- -D warnings
run cargo test --workspace
run cargo build -p phalanx-core -p phalanx-session -p phalanx-wasm -p phalanx-search -p phalanx-ai --lib \
  --target wasm32-unknown-unknown
tools/check-python.sh
echo "== all checks passed"
