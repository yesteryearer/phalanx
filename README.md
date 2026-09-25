# Phalanx

Phalanx is a chess-inspired, turn-based strategy game for two sides, Athens and Sparta, on a hexagonal board. The specification is [`spec/phalanx-v1.md`](spec/phalanx-v1.md), and it is the source of truth for everything here.

## Layout

| Path | What it holds |
|---|---|
| `crates/phalanx-core` | The rules engine: rules, notation, symmetries. |
| `tools/` | The gate script and developer tools. |
| `spec/` | The specification, the design references, the exploration pages and the simulators behind them. |

## Working on it

Rust is pinned by `rust-toolchain.toml`, and rustup installs it on first use.

- **The gate** to run before every commit: `tools/check.sh`. It checks formatting, runs clippy with warnings as errors, runs the tests, and builds for WebAssembly.

This machine is also used for other work, so builds run with at most two jobs and two test threads (`.cargo/config.toml`), and heavy commands run under `nice -n 19`. CI raises both limits through environment variables.
