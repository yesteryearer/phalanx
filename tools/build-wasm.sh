#!/bin/sh
# Builds the authority for the browser into web/pkg (design-m2-m3 section 5): cargo, then
# wasm-bindgen, then wasm-opt. It runs at low priority, like the gate.
set -eu
cd "$(dirname "$0")/.."
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
run() { echo "== $*"; nice -n 19 "$@"; }

# The generated JavaScript must come from the same wasm-bindgen as the module, so the CLI has to
# match the version Cargo.lock pins exactly.
want=$(awk '$0 == "name = \"wasm-bindgen\"" { getline; gsub(/version = |"/, ""); print }' Cargo.lock)
have=$(wasm-bindgen --version | cut -d ' ' -f 2)
if [ "$have" != "$want" ]; then
  echo "wasm-bindgen $have is installed, but Cargo.lock pins $want" >&2
  exit 1
fi

run cargo build -p phalanx-wasm --target wasm32-unknown-unknown --profile wasm
run wasm-bindgen --target web --out-dir web/pkg --out-name phalanx \
  target/wasm32-unknown-unknown/wasm/phalanx_wasm.wasm
# The features are the ones rustc enables for wasm32 by default; wasm-opt refuses a module that uses
# a feature it was not told about.
run wasm-opt -O3 --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
  --enable-reference-types --enable-multivalue web/pkg/phalanx_bg.wasm -o web/pkg/phalanx_bg.wasm
echo "== built web/pkg"
