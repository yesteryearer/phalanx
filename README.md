# Phalanx

Phalanx is a chess-inspired, turn-based strategy game for two sides, Athens and Sparta, on a hexagonal board. The specification is [`spec/phalanx-v1.md`](spec/phalanx-v1.md), and it is the source of truth for everything here.

## Layout

| Path | What it holds |
|---|---|
| `crates/phalanx-core` | The rules engine: rules, notation, symmetries and game records. |
| `crates/phalanx-core/tests` | Integration tests: the laws every ply obeys, on the recorded reference plies and on random play, the reference legal-action sets, invariants and fuzzing, and records. |
| `crates/phalanx-core/benches` | Throughput benchmarks, with results in [`BENCHMARKS.md`](BENCHMARKS.md). |
| `crates/phalanx-session` | A game in progress: whose decision it is, target choices committed then revealed, what each side may see, undo, the record, and the move tree. |
| `crates/phalanx-wasm` | The authority: one game behind a message API, answered as JSON, and built for the browser with wasm-bindgen. |
| `web` | The browser app: Vue 3, TypeScript and Vite, with the authority in a Web Worker. Its look is the prototype `spec/explorations/q28-move-input.html`, plus the rules demo's marks from `spec/explorations/v2-breadth-depth.html`: bonus chips, supports and damage badges. Tests hold the layers rules v2 left unchanged equal to the prototype. |
| `tests/reference` | Games and positions recorded from the simulator under v1's rules. The engine must reproduce every legal-action set, and every recorded ply feeds the ply laws; since rules v2, their combat outcomes are no longer replayed. Also the rules demo's own answers for every board it shows (`demo.tsv`), which the engine must reproduce exactly, and four seeded random games the engine played (`browser-games.tsv`), which the browser's end-to-end tests play again. |
| `tools/` | The gate script, the WebAssembly build, and the generator of the reference data. |
| `spec/` | The specification, the design references, the exploration pages and the simulators behind them. |

## Playing it

A local test game runs in the browser on this machine:

```sh
cd web
nvm use && npm ci          # once
npm run wasm               # builds the engine into web/pkg
npm run dev                # then open the address it prints
```

`npm run wasm` needs the `wasm-bindgen` command at the version `Cargo.lock` pins (0.2.129, from its prebuilt release or `cargo install wasm-bindgen-cli --version 0.2.129 --locked`) and binaryen's `wasm-opt` (`brew install binaryen`).

`npm run build && npm run preview` serves the production build at http://localhost:4173 instead. An address such as `/?ppn=A%20M%207%200-0%20AHe6N4%20SHe5S2` starts a local test game from that position.

## Working on it

Rust is pinned by `rust-toolchain.toml`, and rustup installs it on first use.

- **The gate** to run before every commit: `tools/check.sh`. It checks formatting, runs clippy with warnings as errors, runs the tests, and builds for WebAssembly.
- **Coverage:** `cargo llvm-cov -p phalanx-core --fail-under-lines 95`, and the same for `phalanx-session`, after `brew install cargo-llvm-cov`. CI enforces the same floor.
- **Benchmarks:** `nice -n 19 cargo bench -p phalanx-core --bench engine`. Record the results in `BENCHMARKS.md`. CI runs each benchmark once as a smoke test.
- **The web app:** `cd web && nvm use && npm ci && npm run wasm && npm run check`, which lints, type-checks, and runs the logic, component and contract tests (the contract tests drive the real engine). It needs Node 22.22.2 or later in the 22 line. `npm run coverage` holds the logic modules to 90% of lines, `npm run e2e` plays whole games in Chromium and the smoke tests in Firefox, WebKit and, by touch, an iPad-sized WebKit too (after `npx playwright install`), `npm run size` holds the built code, fonts aside, to 400,000 bytes gzipped, and `npm run perf` measures the browser timings recorded in [`BENCHMARKS.md`](BENCHMARKS.md). The visual baselines are compared only in CI's Linux container; running CI by hand with `gh workflow run ci.yml --ref <branch> -f update-baselines=true` regenerates them there as an artifact.
- **Reference data:** `tools/refgen/run.sh` regenerates the simulator's games and positions in `tests/reference` with macOS `jsc`. Its output is checked in, so CI never runs it. The simulator plays v1's rules, so only what rules v2 left unchanged is checked against it. `demo.tsv` comes from the rules demo page: `cd spec/explorations/v2-check && node fixtures.js > ../../../tests/reference/demo.tsv`. `browser-games.tsv` must hold what the engine plays now, and a core test fails if it does not; `PHALANX_BLESS=1 cargo test -p phalanx-core --test core games` rewrites it.

This machine is also used for other work, so builds run with at most two jobs and two test threads (`.cargo/config.toml`), and heavy commands run under `nice -n 19`. CI raises both limits through environment variables.
