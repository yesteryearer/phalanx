#!/bin/sh
# Regenerates tests/reference/games.tsv and positions.tsv from the q20 simulator.
# One jsc process at a time, at low priority. A failed self-check leaves the checked-in data untouched.
set -eu
ROOT="$(cd "$(dirname "$0")/../.." && pwd)"
JSC=/System/Library/Frameworks/JavaScriptCore.framework/Versions/A/Helpers/jsc
SIM="$ROOT/spec/explorations/q20-sim"
SHA_SIM=$(shasum -a 256 "$SIM/sim.js" | cut -d' ' -f1)
SHA_CORE=$(shasum -a 256 "$SIM/core.js" | cut -d' ' -f1)
TMP=$(mktemp -d)
trap 'rm -rf "$TMP"' EXIT
cd "$SIM"
nice -n 19 "$JSC" "$ROOT/tools/refgen/refgen.js" -- games "$SHA_SIM" "$SHA_CORE" > "$TMP/games.tsv"
nice -n 19 "$JSC" "$ROOT/tools/refgen/refgen.js" -- positions "$SHA_SIM" "$SHA_CORE" > "$TMP/positions.tsv"
mv "$TMP/games.tsv" "$TMP/positions.tsv" "$ROOT/tests/reference/"
echo "wrote tests/reference/games.tsv and positions.tsv"
