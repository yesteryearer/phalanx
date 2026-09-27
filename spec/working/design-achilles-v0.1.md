# Achilles v0.1: the first trained network

Achilles v0.0 was the scaffold: AlphaZero's search guided by a pretend network (`design-achilles.md`). v0.1 is the first real network and everything around it: its inputs and outputs, the transformer, the Rust engine as a Python package, self-play, training, checkpoints, the model registry and the Diogenes ladder. The spec (`spec/phalanx-v1.md`, v2.6: sections 6.10 and 10) remains the source of truth. This document holds the detailed design, the tests and the slices.

Every choice here was decided with the owner one at a time on 2026-09-27, with its sources read at the source (memory `phalanx-neural-research`). The owner then said: "Okay, you are free to do the ENTIRE implementation in code. Exhaustive TDD style. Check everything."

## 0. Decisions

### The owner's calls

| # | Call | The owner's words |
|---|---|---|
| N1 | **The inputs:** 26 per-tile features and 13 whole-board numbers, from the side to act's view (1.1, 1.2). The extras behind one switch, so the raw option A stays one knob away. | "we are also passing in the individual direction and health of hoplites right, as well as their tile positions? if that is so, sounds good to me" |
| N2 | **The side to act's view.** When Sparta acts, the board is turned half a turn, as AlphaZero orients to the current player. A side flag says which side it is: Sparta won 86 of 100 of Diogenes' self-play games, so the side matters. | "but if this is the best way to do it, so be it" |
| N3 | **The value is three chances: win, draw and loss,** trained as categories. The search uses 0.988 × (win − loss), so a judged position never outranks a real win. Quicker wins keep their slight favour (design-diogenes D7). | "Sure, B." "And keep the slight favour to quicker wins" |
| N4 | **Moves:** each move scored by its start tile's query against its end tile's key, one key per facing; masked to the legal moves by the engine's list. | "Yes, let's do it." |
| N5 | **Picks:** each striker with two targets scored by its query against each target's key; a side's combination weighs the product of its strikers' chances. Both sides in the same pass. Blind picks keep regret matching+ in the search for now. | "Yeah, give the option to strike in either direction right, which only ever two options, drop illegal moves" |
| N6 | **A transformer.** | "We are definitely going transformer on this" |
| N7 | **Position information:** Shaw-style learned vectors, one set per displacement between two tiles (217 of them), in the queries, keys and values. Smolgen later. | "Yes, sounds like an excellent starting point." |
| N8 | **Size:** start at 6 layers × 128 wide, and grow as KataGo did. | "Yes, that's correct. We'll be doing experiments and storing models as we go along for comparison." |
| N9 | **PyTorch trains; the Rust engine is a Python package.** Rust runs the games and searches and hands the waiting positions to Python in batches. Self-play runs here first, at high priority in windows agreed with the owner, with a time estimate first. | "python native … interfacing with the rust engine" "let's do it this way" "We can run at high priority on this machine … give time estimates" |
| N10 | **Self-play only:** no training on anyone else's games. | "I only want it to train on games played against itself" |
| N11 | **Every setting is a knob,** with defaults for the first run (4.1), and the other combinations must be explored later. | "All of these should be knobs" "These are good, but make a note that we must explore the other combinations." |
| N12 | **What each game teaches** (4.3): the value from the result, moves and picks from the search, and five side questions at 0.15 each. | "Sure, let's go with your recommendation, but make it knobs like before." |
| N13 | **The first run is AlphaZero plus KataGo's refinements;** a strict AlphaZero preset is the first comparison. | the same |
| N14 | **Training defaults** (4.4), with comparison after runs complete, and runs that are easy to kick off with any knob set. | "set it up in such a way that you can easily kick off different types of runs, hyperparameters and knob flags on or off" |
| N15 | **Pausable and resumable.** | "the training process should be pausable and resumable, as I might need to use my laptop for other things at times" |
| N16 | **The Diogenes ladder and the crossover x** (5.4). | "When a particular version of achilles overtakes a specific sim run of diogenes … where is the x number of sims" |
| N17 | **The registry at my discretion: local only, git clean and agnostic.** | "Use your discretion, we'll only store locally for now. Keep the git clean and agnostic." |

### My calls

| # | Call | Why |
|---|---|---|
| M1 | **Each game's search runs in its own thread, and its evaluator blocks until its batch comes back.** The search itself does not change. | I first said the search would learn to pause. A blocking evaluator in a thread gives the same batching with no change to the search's control flow, so Diogenes stays pinned bit for bit with nothing to re-prove. |
| M2 | **61 tile tokens and one token for the whole-board numbers,** in canonical tile order. Spec 10.1's 9 × 9 grid served a convolutional network; a transformer needs no empty cells. | The 20 off-board cells would be tokens with nothing in them. |
| M3 | **The extras switch zeroes those features** rather than changing the shapes. | One network code path for every preset, and a checkpoint trained with extras can be probed without them. |
| M4 | **Games are stored as binary records of positions and targets;** Rust encodes them into batches at training time, with a random symmetry each. | The encoding and the symmetries are Rust's, tested once. Storing positions rather than tensors keeps files small and lets an input change reuse old games. |
| M5 | **Root noise is a new search setting, off by default,** drawn from the run's generator. | Diogenes and Achilles v0.0 never set it, so their searches and pins are unchanged. |
| M6 | **Survival is tracked with piece identities in the self-play driver.** Positions carry no identities (spec 5.5), so the driver follows each piece from move to move. | The side question "does this piece survive to the end?" needs to know which piece is which. |
| M7 | **The opponent-reply question predicts over all 6,954 slots,** in the current position's view: its answer lies in the opponent's next position, so this position's legal moves don't cover it. | As KataGo's opponent-policy target. |
| M8 | **Picks always get the full search and no noise** (both knobs). | There are about seven a game, and they decide kills. |
| M9 | **The registry's layout and versions** (6): runs and models under one home folder outside the repository, set by `PHALANX_HOME`. Each completed run registers its final network as the next minor version, Achilles v0.1, v0.2 and so on. A major version is the owner's call. | Local, clean and agnostic (N17). |
| M10 | **Python tools live in a git-ignored virtualenv that shares the installed PyTorch.** | pytest, hypothesis, mypy and maturin are not installed; the owner's other environments stay untouched. |
| M11 | **Training starts once the window holds 2,048 positions** (`train.min_positions`). | AlphaZero trains from the first games; a floor of eight batches keeps the first steps from fitting a handful of positions. A knob. |
| M12 | **`phalanx-py` is built on its own, outside the Cargo workspace.** | A PyO3 module links against Python, which `cargo test --workspace` and the WebAssembly build must not. All its logic is in `phalanx-learn`, which is in the workspace with every gate and a coverage floor; `phalanx-py` only converts. |
| M13 | **Achilles is generic over his network,** the pretend network by default. | v0.1 is the same player as v0.0 with a trained network guiding him, and v0.0's code and pins are unchanged. |
| M14 | **Tests use a small board** (radius 2, three pieces a side, one point to win) where exact targets need a finished game. | Athens wins it on the centre at turn 3, so every target of a whole game can be worked out by hand. |

### Known limits of v0.1

- **Blind picks keep regret matching+ without priors.** The network learns both sides' picks, but the search uses them only where one side chooses (the queued search item).
- **GPU arithmetic is not bit-reproducible across batch shapes,** so a self-play game is repeatable only on the CPU. The engine's own randomness is seeded and saved, so a resumed run continues the same streams.
- **Batching needs many games at once.** One position at a time costs about 1 ms of overhead (measured); the driver keeps enough games running to fill batches of 256.
- **A crash loses the chunk in progress.** A chunk's games are written when the chunk ends, in the order of their numbers, and a clean stop writes the finished ones; a crash loses the chunk's games.
- **Gating and growing are knobs not yet built** (4.4).
- **The position vectors double the network's cost as written.** Each call builds every pair's vectors and contracts them with `einsum`: 0.59 ms a position at batches of 256 on this machine's GPU, against 0.28 ms without them. With untrained games running to the round limit, self-play makes about 4,600 games a day (BENCHMARKS.md). The same arithmetic can be done through the 218 offsets' tables directly; the owner chose to leave that for later.

## 1. The inputs

### 1.1 Per-tile features: 26

Every feature is from the side to act's view: the state is first mapped by the view symmetry V (1.3). "Own" is the side to act; "theirs" is the other side.

| # | Feature | Knob |
|---|---|---|
| 0–5 | own piece here, one-hot by facing (N, NE, SE, S, SW, NW) | always |
| 6–11 | their piece here, one-hot by facing | always |
| 12 | own piece's health ÷ maximum health | always |
| 13 | their piece's health ÷ maximum health | always |
| 14 | the centre tile | always |
| 15 | on the board: 1 on every tile (spec 10.1's mask) | always |
| 16 | own piece that has not stepped (3.6) | always |
| 17 | their piece that has not stepped | always |
| 18 | own piece's breadth armor ÷ (2 × breadth) | extras |
| 19 | their piece's breadth armor ÷ (2 × breadth) | extras |
| 20 | own piece's attack bonus ÷ (6 × depth + centre), in half-points | extras |
| 21 | their piece's attack bonus, the same | extras |
| 22 | the damage this piece takes for certain in the combat the board holds ÷ maximum health | extras |
| 23 | the most damage it can take there ÷ maximum health | extras |
| 24 | own striker with two targets | extras |
| 25 | their striker with two targets | extras |

### 1.2 Whole-board numbers: 13

| # | Number | Knob |
|---|---|---|
| 0 | own points ÷ points to win | always |
| 1 | their points ÷ points to win | always |
| 2 | turn ÷ (2 × round limit) | always |
| 3 | phase: 1 while picks are pending | always |
| 4 | own piece on the centre, held (no enemy next to it) | extras |
| 5 | own piece on the centre, contested | extras |
| 6 | their piece on the centre, held | extras |
| 7 | their piece on the centre, contested | extras |
| 8 | own pieces ÷ pieces per side | extras |
| 9 | their pieces ÷ pieces per side | extras |
| 10 | own total health ÷ (pieces per side × maximum health) | extras |
| 11 | their total health, the same | extras |
| 12 | the side to act is Athens: 1, else 0 (AlphaZero's colour plane) | always |

With extras off (option A), the extras are 0. The strict AlphaZero preset turns them off.

### 1.3 The view

- **Perspective P:** the half turn `Sym::ROT180` when Sparta acts, else the identity.
- **Augmentation G:** one of the 12 symmetries (spec 10.3), the identity in play, drawn uniformly per sample in training.
- **The view is V = P then G.** The state is mapped by V (`State: Symmetric`), and every feature is computed on the mapped state. The rules are equivariant under all 12 symmetries (spec 3.10, property-tested), so this equals mapping the features.
- **Tokens** are the 61 tiles of the mapped state in canonical order (spec 5.1), then the whole-board token.

### 1.4 Moves, picks and positions

- **A move's slot** is the absolute index (spec 10.2) of the action mapped by V: `tile × 114 + slot × 6 + facing`, in 0..6,954.
- **The move geometry** gives each slot its start token, end token (−1 off the board) and facing: slot 0 is a turn (end = start), 1 + k a step in direction k, 7 + b a two-tile step to bearing b.
- **A pick** is a striker with two targets: its token and its two targets' tokens, all mapped by V, front-left first as the position has them before it is mapped. The option bits of the game adapter (bit j for the side's j-th such striker in tile order) keep the unmapped position's order too, so under a mirror, where front-left and front-right swap, bit value 0 still names the first target.
- **Displacements:** tokens i and j have axial offset (dq, dr) = (q_j − q_i, r_j − r_i), with max(|dq|, |dr|, |dq + dr|) ≤ 8: 217 offsets, numbered in canonical order of (dr, dq). The whole-board token uses offset 217 with every token.

## 2. phalanx-search

- **`Settings.root_noise: Option<RootNoise>`, `None` by default.** When set, a guided search mixes Dirichlet noise into the root's priors after consulting it: `P = (1 − weight) · p + weight · η`, with η drawn from the run's generator (AlphaGo Zero; KataGo). `RootNoise { weight, alpha: Alpha }`, where `Alpha::Fixed(a)` or `Alpha::PerOption(k)` gives a = k ÷ the root's options (KataGo: 0.03 × 19² ≈ 10.83).
- **`noise.rs`:** Gamma(a) by Marsaglia–Tsang, with Gamma(a + 1) · U^(1/a) below 1; Dirichlet as normalised Gammas; normal draws by Box–Muller from `SplitMix64`.
- **`Search::set_settings`:** each run builds a fresh tree, so settings may change between runs (full and quick searches).
- Diogenes' and Achilles v0.0's searches, pins and walk-through output are unchanged.

## 3. phalanx-learn (Rust)

A new crate for training support, with floats (the core forbids them). It depends on phalanx-core, phalanx-search and phalanx-ai.

| Module | What it holds |
|---|---|
| `encode` | `Encoded` (tokens × 26, 13 globals, move slots, pick triples); `encode(rules, s, g, extras, moves, picks)`; the view; the geometry and displacement tables |
| `net` | the batch protocol (`Request`, `Answer`); `Batcher`, which blocking callers share, with the driver's `take` and `answer`; `NetEvaluator`, the search's evaluator over a batcher |
| `selfplay` | `SelfPlayConfig` (every knob of 4.1); the game loop: full or quick searches, root noise, move sampling, picks, resignation; `PieceIds` for survival; the targets |
| `record` | `GameRecord` and its binary format, version 1; `Sample` (move, pick or pair) |
| `store` | `SampleStore`: a growing window of samples, and `batch(n, seed, augment, extras)` to training arrays |
| `ladder` | `NetAchilles`, a player over a batcher; ladder matches through the arena |

### 3.1 The evaluator

- `value(s)` and `evaluate(s, choices)` both send one request and block.
- **Value:** softmax over the three logits; `v = win − loss` to the side to act, turned to Athens' view, times 0.988.
- **Moves:** the listed actions' slots, in list order; softmax of their logits.
- **Picks:** every striker with two targets of either side; for option o of the choosing side, the product over its strikers of the chance of the target bit j of o names.

### 3.2 The batcher

- Callers join the batcher, push a request and wait on it; a caller that leaves counts no more.
- `take(most, wait)` gives a batch once `most` requests wait, or once every live caller is waiting, or after the wait with some waiting; `Idle` after the wait with none; and `Done` once the batcher is closed with none waiting, or stopped.
- `Batch::answer(values, moves, picks)` hands each caller its answer, and refuses arrays that do not fit. A batch dropped unanswered wakes its callers with none.
- `close()` says no caller will ask again; `stop()` wakes every waiting caller with no answer, so a pause never hangs.

### 3.3 The self-play game

At each decision:
- **A move:** full search with probability `full_share`, otherwise quick. Root noise on full searches only (`noise_on_quick` is a knob).
  - Choose by visits, in proportion, while the turn is at most `sample_turns`; after that, the most visited.
  - Full searches are recorded.
  - With resignation on, a side resigns when both the root's and its best child's values to it are below −threshold, except in the `played_out` share of games, which record whether resigning would have been wrong.
- **One side picks:** a full search without noise. Choose by visits in the sampling turns, else the most visited; recorded.
- **Both pick blind:** a full search. Each side purifies its average mix at `purify` and draws; recorded with both mixes.
- **After each action and each combat,** `PieceIds` moves the actor's identity and drops the fallen.

At the end, each sample gets:
- the result to its side to act (win, draw or loss);
- each side's final points and pieces;
- the turns left;
- which of its pieces survive;
- for moves, the opponent's next action.

## 4. The knobs and the first run

### 4.1 Self-play

| Knob | Default | Strict AlphaZero |
|---|---|---|
| `full` | 800 | 800 |
| `quick` | 100 | — |
| `full_share` | 0.25 | 1.0 |
| `noise.weight` | 0.25 | 0.25 |
| `noise.alpha` | per option, 10.83 | fixed 0.3 (chess's; scaled to typical moves, as AlphaZero did per game) |
| `noise_on_quick` | off | — |
| `sample_turns` | 16 | 16 |
| `picks_full` | on | on |
| `purify` | 0.05 | 0.05 |
| `resign` | off | off |
| `c_init`, `c_base`, `first_play` | 1.25, 19,652, Fixed(0) | the same |

### 4.2 The network

`layers` 6, `width` 128, `heads` 8, `feedforward` 512; the extras on (strict: off); Shaw vectors per displacement.

### 4.3 What each game teaches (the losses)

| Target | Default weight | Strict |
|---|---|---|
| value: win, draw or loss, cross-entropy | 1 | 1 |
| moves: visit shares over the legal slots, cross-entropy | 1 | 1 |
| picks: visit shares, or the average mix, as each striker's marginal chance | 1 | 1 |
| each side's final points, classes 0..points to win | 0.15 | off |
| each side's final pieces, classes 0..pieces per side | 0.15 | off |
| turns left ÷ (2 × round limit), squared error | 0.15 | off |
| survival of each piece now on the board, per tile | 0.15 | off |
| the opponent's next action, over all slots | 0.15 | off |

### 4.4 Training

| Knob | Default |
|---|---|
| window | KataGo's rule (appendix C): every position while fewer than c = 50,000 are recorded (KataGo's c was 250,000), then the last c · (1 + β((n/c)^α − 1)/α) of the n recorded, with α = 0.75 and β = 0.4, at most 2,000,000 |
| start | training starts once the window holds 2,048 positions (`min_positions`, my call M11) |
| symmetries | on: one of 12 at random per sample |
| reuse | each position trained on about 4 times |
| optimizer | Nadam, β 0.9 and 0.98, ε 10⁻⁷, gradient clipping 10 |
| learning rate | 5 × 10⁻⁴; a third of it for the first 5% of the planned steps; hand drops as a list |
| weight decay | 10⁻⁴ |
| batch | 256 |
| weight averaging | a snapshot every 250 steps; the self-play network is the exponential average of snapshots with decay 0.75 |
| hand-over | every 30 minutes, the averaged network replaces self-play's; gating is a knob, off, and not built yet (it refuses to be switched on) |
| growing | a second, larger network trained on the same games, switched in on the owner's call: not built yet |
| checkpoints | every 10 minutes and on a stop request: the networks, the optimizer, the averages, counters, the window's game files and every generator's state |

## 5. The Python package: `phalanx_train`

### 5.1 Runs

- **Starting:** `python -m phalanx_train run --preset baseline --set selfplay.full=400 --set net.width=256 [--name N] [--games G] [--hours H]`. `config` prints the configuration a run would get.
- **Presets** live in `python/src/phalanx_train/presets/*.toml`: `baseline` and `strict-alphazero`. A run's resolved configuration is saved with it as `config.json`.
- **Stopping and resuming:** `stop RUN` writes a STOP file into the run's folder, and Ctrl-C does the same for the process it stops. The run finishes its current batch or step, abandons the games in progress, keeps the finished ones, checkpoints and exits. `resume RUN` reloads the games files into the store and continues from the last checkpoint.
- **Models:** `register RUN` registers the run's averaged network as the next version; `ladder MODEL` plays the ladder and records the crossover with the model; `models` lists them; `status` shows the runs.

### 5.2 The model

`AchillesNet`: tile and global embeddings; pre-norm transformer layers with Shaw relative attention (per-displacement a^Q, a^K and a^V per head); and these heads:
- value: from the whole-board token;
- moves: start query against the end key per facing, gathered by the geometry table;
- picks: striker query against target key;
- points and pieces: classes from the whole-board token;
- turns left: a number;
- survival: per tile;
- opponent reply: start query against end key per facing, over all slots.

### 5.3 Self-play and training loop

- **One process alternates.** Self-play plays a chunk of games in Rust's threads while Python feeds batches through the averaged network. Then it trains `reuse × new positions ÷ batch` steps, logs, and checkpoints on time.
- **The GPU when available** (MPS or CUDA), else the CPU.

### 5.4 The ladder

- Achilles (800 simulations, no noise, most visited move) plays Diogenes at each rung, in seeded pairs through the arena, with his batches fed by Python.
- **The crossover x:** fit the logit of the score against log(simulations) by weighted least squares, and read x where the score is 0.5. The 95% range comes from the fit's standard errors.
- Results are stored with the model.

## 6. The registry

```
$PHALANX_HOME (default ~/.phalanx)/
  runs/<run-id>/        config.json, run.json, metrics.jsonl, games/chunk-000001.bin ..., checkpoints/latest.pt,
                        ladder/<version>.json, STOP while a stop is asked for
  models/achilles-v0.1/ weights.pt, card.json
  registry.json         every model's card: name, version, run, step, games, positions, config, commit, ladder, x
```

Nothing is written inside the repository. `.gitignore` covers `.venv/` and a `runs/` folder should anyone point the home there.

## 7. Tests

Exhaustive and test-first, as the owner's rules require:
- small synthetic fixtures with results worked out by hand and asserted exactly;
- fakes at the seams: the batch protocol in Rust, the engine module in Python's orchestration tests, the fake held to the real module's arrays;
- property tests for the laws: symmetries, softmax, round trips;
- one end-to-end proof through the cheapest real path.

| Area | Tests |
|---|---|
| Encoding | hand-worked features and numbers for small positions; Sparta's view; each extra; equivariance under all 12 symmetries; the geometry and displacement tables |
| Noise | Gamma and Dirichlet: determinism, positivity, sum to 1, means over many draws, both branches |
| Search | noise off leaves every pin; noise on mixes the root's priors exactly as the generator's draws say |
| Evaluator | a fake network with set logits gives exact values and priors, both sides, moves and picks |
| Batcher | threads get their own answers; batches form on count, on everyone waiting, and on timeout; stop wakes all |
| Self-play | with a fake network: games finish; full and quick shares from a seeded generator; only full searches recorded; sampling turns; picks; targets on hand-built endings; survival; resignation |
| Records and store | round trips; exact batches from one known sample; augmentation keeps slots and targets aligned |
| The Python module | the tables and the encoding as the Rust tests work them out; a batch's positions and the store's lessons as the encoding and the fake engine lay them out; answers, settings and bytes it cannot use refused; stops; the ladder's tally from its games |
| Python | presets and overrides; the registry; model shapes, masking and a relabelling property of the relative attention; exact losses; checkpoint and resume equal to an unbroken run; the crossover fit on synthetic scores |
| End to end | a tiny network plays two games, trains a step, checkpoints, resumes, and plays a ladder pair |

## 8. Slices

Each slice was shown red against a stub, then green, and gated before its commit.

| # | Slice |
|---|---|
| S0 | This document and spec v2.6 |
| S1 | Root noise and `set_settings` in phalanx-search |
| S2 | phalanx-learn: the encoding, the move geometry and the displacements |
| S3 | The batch protocol, the batcher and the network evaluator |
| S4 | Game records and their replay, pieces followed by identity |
| S5 | Self-play: the game loop, its knobs, and many games at once |
| S6 | The sample store: the window, the targets and augmentation |
| S7 | The ladder, and Achilles generic over his network |
| S8 | phalanx-py, the Python module; phalanx_train's configuration, presets and registry; the Python gate |
| S9 | The model and its losses |
| S10 | Training, checkpoints, serving self-play and the ladder, the crossover, the run loop and the command line; the end-to-end test |
| S11 | CI's Python job and coverage floor, and the README |
| S12 | The test train, in a window agreed with the owner |
