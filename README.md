# Phalanx

Phalanx is a chess-inspired, turn-based strategy game for two sides, Athens and Sparta, on a hexagonal board. The specification is [`spec/phalanx-v1.md`](spec/phalanx-v1.md), and it is the source of truth for everything here.

## Layout

| Path | What it holds |
|---|---|
| `crates/phalanx-core` | The rules engine: rules, notation, symmetries and game records. |
| `crates/phalanx-core/tests` | Integration tests: the replay of the reference games, the laws every ply obeys, invariants and fuzzing on random play, and records. |
| `crates/phalanx-core/benches` | Throughput benchmarks, with results in [`BENCHMARKS.md`](BENCHMARKS.md). |
| `tests/reference` | Games and positions recorded from the simulator, which the engine must reproduce exactly. |
| `tools/` | The gate script, and the generator of the reference data. |
| `spec/` | The specification, the design references, the exploration pages and the simulators behind them. |

## Working on it

Rust is pinned by `rust-toolchain.toml`, and rustup installs it on first use.

- **The gate** to run before every commit: `tools/check.sh`. It checks formatting, runs clippy with warnings as errors, runs the tests, and builds for WebAssembly.
- **Coverage:** `cargo llvm-cov -p phalanx-core --fail-under-lines 95`, after `brew install cargo-llvm-cov`. CI enforces the same floor.
- **Benchmarks:** `nice -n 19 cargo bench -p phalanx-core --bench engine`. Record the results in `BENCHMARKS.md`. CI runs each benchmark once as a smoke test.
- **Reference data:** `tools/refgen/run.sh` regenerates `tests/reference` from the simulator with macOS `jsc`. Its output is checked in, so CI never runs it.

This machine is also used for other work, so builds run with at most two jobs and two test threads (`.cargo/config.toml`), and heavy commands run under `nice -n 19`. CI raises both limits through environment variables.
