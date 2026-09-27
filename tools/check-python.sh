#!/bin/sh
# The Python module's and package's gate (design-achilles-v0.1 3): rustfmt and clippy on crates/phalanx-py,
# its build into the package, then ruff, mypy and pytest. It runs at low priority, in python/.venv, which
# README.md's "Training Achilles" sets up.
set -eu
cd "$(dirname "$0")/.."
[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"
python=python/.venv/bin/python
if [ ! -x "$python" ]; then
  echo "python/.venv is missing: see README.md, Training Achilles" >&2
  exit 1
fi
run() { echo "== $*"; nice -n 19 "$@"; }
manifest=crates/phalanx-py/Cargo.toml
run cargo fmt --manifest-path "$manifest" --check
PYO3_PYTHON="$PWD/$python" run cargo clippy --manifest-path "$manifest" --all-targets -- -D warnings
# maturin installs into VIRTUAL_ENV; an active conda environment would compete with it.
(cd python && run env -u CONDA_PREFIX VIRTUAL_ENV="$PWD/.venv" .venv/bin/maturin develop --release --quiet)
run "$python" -m ruff check python
run "$python" -m ruff format --check python
(cd python && run .venv/bin/python -m mypy)
(cd python && run .venv/bin/python -m pytest -q)
echo "== all Python checks passed"
