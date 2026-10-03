# Phalanx

Phalanx is a chess-inspired, turn-based strategy game for two sides, Athens and Sparta, on a hexagonal board. The specification is [`spec/phalanx-v1.md`](spec/phalanx-v1.md), and it is the source of truth for everything here.

## Layout

| Path | What it holds |
|---|---|
| `crates/phalanx-core` | The rules engine: rules, notation, symmetries and game records. |
| `crates/phalanx-core/tests` | Integration tests: the laws every ply obeys, on the recorded reference plies and on random play, the reference legal-action sets, invariants and fuzzing, and records. |
| `crates/phalanx-core/benches` | Throughput benchmarks, with results in [`BENCHMARKS.md`](BENCHMARKS.md). |
| `crates/phalanx-session` | A game in progress: whose decision it is, target choices committed then revealed, what each side may see, undo, the record, and the move tree. |
| `crates/phalanx-search` | The interface the search works through, in which players move in turn or pick blind at the same time; the search itself, Monte Carlo tree search with PUCT where one player chooses and regret matching+ where both pick blind (spec 6.8), which a network's priors and a first-play value can guide (spec 6.9), with Dirichlet noise at the root for self-play (spec 6.10), and a read-only window onto its tree; toy games whose answers are worked out by hand (Nim, a minimax tree, matching pennies, a biased rock-paper-scissors, a move then a joint pick, and three where damage persists: a duel, heavy pennies and focus-or-split); SplitMix64; and a uniform playout. No dependencies. |
| `crates/phalanx-ai` | The computer players (the one-move player of spec 7, a uniform baseline, Diogenes v0.1, the first search player, and Achilles, the first neural approach, guided by any network: the pretend network in v0.0, and a trained one from v0.1), Phalanx as a game for the search (the assignment step is a joint pick of both sides), a heuristic leaf value that counts holding the centre, a fast uniform playout that draws each action with the core's sampler, the arena where any two players meet in seeded pairs of games, and the walk-through, which writes every trip of a search as JSON. Benchmarks in `benches/plumbing.rs`. |
| `crates/phalanx-wasm` | The authority: one game behind a message API, answered as JSON, and built for the browser with wasm-bindgen. |
| `crates/phalanx-learn` | Training support for Achilles' network (spec 10): the network's view of a position (26 features per tile and 13 whole-board numbers from the acting side's view), a batcher through which many searches, each on its own thread, share one network, self-play with every knob of spec 6.10, games as binary records and their replay, the sample store with KataGo's growing window and random symmetries, opening books (design-gumbel 9), and the Diogenes ladder. |
| `crates/phalanx-py` | The engine as the Python module `phalanx_train._engine` (PyO3), a thin layer over `phalanx-learn`. It is its own Cargo workspace, built by maturin. |
| `python` | `phalanx_train`: Achilles' transformer in PyTorch, its losses, training with checkpoints, pause and resume, the local model registry, the ladder's crossover, the command line, and its tests. |
| `web` | The browser app: Vue 3, TypeScript and Vite, with the authority in a Web Worker. It plays games against Diogenes, at a chosen strength, and local test games. Its look is the prototype `spec/explorations/q28-move-input.html`, plus the rules demo's marks from `spec/explorations/v2-breadth-depth.html`: bonus chips, supports and damage badges. Tests hold the layers rules v2 left unchanged equal to the prototype. |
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

## Training Achilles

Runs and models live outside the repository, under `$PHALANX_HOME` (by default `~/.phalanx`). Once, from the repository's root:

```sh
python3 -m venv --system-site-packages python/.venv   # shares the installed PyTorch
python/.venv/bin/pip install maturin pytest hypothesis mypy
python/.venv/bin/pip install --ignore-installed ruff   # a shared ruff would not find its program
(cd python && env -u CONDA_PREFIX VIRTUAL_ENV="$PWD/.venv" .venv/bin/maturin develop --release)
```

The last line builds the engine into the package; run it again after any change to the Rust code. Then, with `python/.venv/bin/python -m phalanx_train` as `train`:

- `train run --preset baseline [--set selfplay.full=400] [--name trial] [--from RUN] [--games 1000] [--hours 2]` starts a run. The presets are `baseline`, `strict-alphazero` and `gumbel` (`train presets`), every knob of spec 6.10 can be set, and `train config ...` prints the configuration a run would get. `--from RUN` starts from another run's latest network with a fresh optimizer and an empty window (design-gumbel M9). The `gumbel` preset, or `--set selfplay.gumbel=true --set selfplay.noise=false`, searches with the Gumbel rules (`spec/working/design-gumbel.md`): `selfplay.gumbel_k` candidates, σ's `gumbel_c_visit` and `gumbel_c_scale`, the interior rule with `gumbel_interior`, and the lesson is the improved policy; each chunk's line in `metrics.jsonl` then also carries each side's mean target entropy, visit entropy and top target probability (`target_entropy_athens` and so on). Openings can be varied (design-gumbel 9), each part a knob: `selfplay.opening_turns` (0, off), `opening_temperature` and `opening_share` draw the first turns from the network's prior in a share of the games, with no lesson; `selfplay.book=NAME` and `book_share` start a share of the games from an opening book, and `ladder.book=NAME` plays the ladder's pairs from each of its openings. Every chunk's line carries `openings`, the distinct first four plies among its games.
- `train book --name NAME [--run RUN] [--count 300] [--plies 6] [--diogenes 30000] [--window 0.2]` makes an opening book under `$PHALANX_HOME/books/`: random legal openings kept where Diogenes v0.1 at `--diogenes` simulations and, with `--run`, the run's network both value the position within `--window` of even.
- `train stop RUN` or Ctrl-C checkpoints and stops a run at its next batch or step; `train resume RUN` goes on from there. `train status [RUN]` shows the runs and a run's latest numbers.
- `train register RUN` registers a run's averaged network as the next version, Achilles v0.1 first; `train ladder v0.1 [--book NAME]` plays it against Diogenes' ladder, from each opening of a book if one is named, and records the crossover with it; `train models` lists them.

Training runs at full speed, so agree a window before starting one.

## Working on it

Rust is pinned by `rust-toolchain.toml`, and rustup installs it on first use.

- **The gate** to run before every commit: `tools/check.sh`. It checks formatting, runs clippy with warnings as errors, runs the tests, and builds for WebAssembly; then `tools/check-python.sh` does the same for the Python module and package: rustfmt and clippy on `crates/phalanx-py`, maturin's build, ruff, mypy and pytest, in `python/.venv`.
- **Coverage:** `cargo llvm-cov -p phalanx-core --fail-under-lines 95`, and the same for `phalanx-session`, `phalanx-search`, `phalanx-ai` and `phalanx-learn`, after `brew install cargo-llvm-cov`. CI enforces the same floor.
- **Benchmarks:** `nice -n 19 cargo bench -p phalanx-core --bench engine` for the engine, and `nice -n 19 cargo bench -p phalanx-ai --bench plumbing` for the calls the search makes. Record the results in `BENCHMARKS.md`. CI runs each benchmark once as a smoke test.
- **The arena:** `nice -n 19 cargo run --release -p phalanx-ai --bin arena -- --x one-move --y uniform --pairs 100 --seed 1` plays pairs of seeded games between two players, each pair once from each side, and prints the first player's score with a 95% interval. `--records DIR` writes every game's record, `--threads N` sets the threads (2 by default; the results do not depend on it), and `--position PPN` starts every game from a position. The players are `uniform`, `one-move`, `one-move:t=<temperature>`, `diogenes` and `achilles`, the last two with optional `:sims=<simulations>` and `:c=<c_init>`, such as `diogenes:sims=3000:c=1.25`.
- **The release-only checks:** `nice -n 19 cargo test --release -p phalanx-ai` runs the one-move player's 195 of 200, and Diogenes' and Achilles' 9 of 10, against random play (all three are ignored in debug builds).
- **The walk-through:** `nice -n 19 cargo run --release -p phalanx-ai --bin walkthrough -- --trips 12 [--position PPN] > trace.json` writes the first trips of Achilles' and Diogenes' searches from a position, the worked example by default. `node spec/explorations/achilles-data/build.js q39.json start.json spec/explorations/achilles-walkthrough.html` writes the traces from the worked example and the start into the walk-through page.
- **The web app:** `cd web && nvm use && npm ci && npm run wasm && npm run check`, which lints, type-checks, and runs the logic, component and contract tests (the contract tests drive the real engine). It needs Node 22.22.2 or later in the 22 line. `npm run coverage` holds the logic modules to 90% of lines, `npm run e2e` plays whole games in Chromium and the smoke tests in Firefox, WebKit and, by touch, an iPad-sized WebKit too (after `npx playwright install`), `npm run size` holds the built code, fonts aside, to 400,000 bytes gzipped, and `npm run perf` measures the browser timings recorded in [`BENCHMARKS.md`](BENCHMARKS.md). The visual baselines are compared only in CI's Linux container; running CI by hand with `gh workflow run ci.yml --ref <branch> -f update-baselines=true` regenerates them there as an artifact.
- **Reference data:** `tools/refgen/run.sh` regenerates the simulator's games and positions in `tests/reference` with macOS `jsc`. Its output is checked in, so CI never runs it. The simulator plays v1's rules, so only what rules v2 left unchanged is checked against it. `demo.tsv` comes from the rules demo page: `cd spec/explorations/v2-check && node fixtures.js > ../../../tests/reference/demo.tsv`. `browser-games.tsv` must hold what the engine plays now, and a core test fails if it does not; `PHALANX_BLESS=1 cargo test -p phalanx-core --test core games` rewrites it.

This machine is also used for other work, so builds run with at most two jobs and two test threads (`.cargo/config.toml`), and heavy commands run under `nice -n 19`. CI raises both limits through environment variables.
