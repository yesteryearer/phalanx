# Benchmarks

The spec's throughput target for the native engine (section 11.5) is at least 250,000 random plies per second on one core. In each ply the engine counts the legal actions, takes one uniformly at random, applies it, picks targets at random, and resolves the combat. A new game starts whenever one ends. The benchmarks are in `crates/phalanx-core/benches/engine.rs`, and those of the calls the search makes (spec 6.7) and of Diogenes' search (6.8) in `crates/phalanx-ai/benches/plumbing.rs`.

## Diogenes v0.2 in WebAssembly: 2026-09-30, branch browser-diogenes-v0.2

- **Machine and build:** as for rules v1, below, on AC power. The module is the release WebAssembly build, `tools/build-wasm.sh`, run in Node 22.22 (V8, as in Chromium) at `nice -n 19`. Dota 2 was open and idle, and the load average was 3.4 to 3.8.
- **Method:** scratch scripts timed each `wake()` in which Diogenes decides.
  - **Through a game:** game 1 of his 2,000,000-simulation games against himself under rules v4 (`spec/explorations/diogenes-v0.2-under-v4.html`). Each of its 47 turns was played twice, from a fresh game set up at the position before it:
    - once with him to move, timing his move and then his picks, if the combat asked any of him;
    - once with the human playing the recorded action, timing his picks if he owed any.
  - **From the start,** as on 2026-09-27: a game at seed 7, with the human taking the first legal action, once on each side. Each game ended on the centre after his sixth move, so each strength has twelve moves and no picks.

| Strength | Moves: median | 90th percentile | longest | Picks: median | 90th percentile | longest | From the start: median | longest |
|---|---|---|---|---|---|---|---|---|
| 3,000 | 7 ms | 11 ms | 13 ms | 7 ms | 11 ms | 12 ms | 7 ms | 10 ms |
| 10,000 | 25 ms | 37 ms | 44 ms | 26 ms | 40 ms | 53 ms | 23 ms | 37 ms |
| 30,000 | 76 ms | 153 ms | 164 ms | 81 ms | 158 ms | 188 ms | 70 ms | 125 ms |
| 100,000 | 367 ms | 677 ms | 801 ms | 375 ms | 710 ms | 844 ms | 412 ms | 657 ms |

Through the game there were 47 moves at each strength and 53 to 57 picks.

- **The fight is the slowest part.** At 100,000 simulations, turns 8 to 21, from the lines' first contact, had a median of 636 ms and a longest of 844 ms. The opening, turns 1 to 7, had a median of 351 ms. From turn 40, with the win in sight, the median was 205 ms.
- **Picks cost what moves do,** since they search the same budget.
- **100,000 costs about 4.7 times 30,000,** not 3.3, since the bigger tree fits the caches less well.
- **Load matters.** Two earlier runs of the moves alone, on the evening of 2026-09-29, gave a median of 339 ms at 100,000 (load 2.4 to 2.9, Dota in its menus) and 457 ms (load 3.8 to 4.3, during a Dota match). Their longest were 744 and 908 ms.
- **Against spec 11.5's target** of 50 ms at the 99th percentile, only 3,000 simulations meets it; 10,000 came within 53 ms. The search runs in the worker, so the page stays responsive while he thinks.
- **Compared with 2026-09-27:** the same method from the start then gave medians of 28, 77 and 244 ms at 3,000, 10,000 and 30,000, three to four times today's. The WebAssembly profile in `Cargo.toml` is unchanged since then, and the cause is not known.
- **The New game screen's notes follow these times:**
  - 30,000 is "about a tenth of a second a move";
  - 100,000 is "under half a second a move and up to a second in a fight".

## Achilles v0.1 self-play, untrained: 2026-09-28, commit d7bade2

- **Machine and build:** as for rules v1, below, with nothing else running. The network runs in PyTorch 2.10 on the GPU (MPS); the engine is `maturin develop --release`'s build.
- **The network:** the baseline's 6 layers, 128 wide, with Shaw position vectors per offset: 2,004,521 parameters, all still at their random start.
- **Commands:**
  - `python -m phalanx_train run --preset baseline --name smoke --games 32 --set selfplay.games_per_chunk=32 --set selfplay.threads=32 --set train.min_positions=0`, stopped with `python -m phalanx_train stop` after 18.4 minutes;
  - a scratch script that served the baseline's self-play at 256 and at 512 games at once, 60 seconds each, counting after a 15-second warm-up;
  - a scratch script that timed the network alone, about 150 moves asked about a position.

**Self-play,** the baseline's search settings:

| Games at once | Positions a batch | A batch | Positions a second | A position |
|---|---|---|---|---|
| 32 (the run) | 31.6 | 35.7 ms | 884 | 1.13 ms |
| 256 | 256 | 154 ms | 1,660 | 0.60 ms |
| 512 | 512 | 402 ms | 1,272 | 0.79 ms |

- **The network is the whole cost.** At 256 games, serving spent 99% of its time judging batches and 0.5% waiting for the searches.
- **Untrained games run to the round limit.** The 6 games the run finished all lasted 120 turns and took about 31,000 network calls each (30,912 batches, one position a game each). They gave 146 recorded positions, 24 a game.
- **So an untrained game takes about 18.6 s** of self-play at 256 at once: **about 4,600 games a day.** The estimate made while designing, 20,000 to 25,000, assumed PyTorch's standard attention at 0.25 ms a position and games of about 48 moves.
- **Batches beyond 256 do not help.** The 512 run came straight after the 256 one, so heat may have slowed the GPU.
- **Training steps** were not measured: the stop also ends the training round.

**The network alone,** a position's inference:

| | Batch 32 | Batch 256 | Batch 512 |
|---|---|---|---|
| GPU, Shaw vectors (the design's) | 0.764 ms | 0.589 ms | 0.581 ms |
| GPU, no position vectors | 0.309 ms | 0.284 ms | 0.281 ms |
| CPU, 4 threads, Shaw vectors | 2.931 ms | 2.369 ms | 2.338 ms |
| CPU, 4 threads, no position vectors | 1.747 ms | 1.508 ms | 1.514 ms |

- **The position vectors double the cost as written.** Each call builds every pair's vectors from the offsets' tables and contracts them with `einsum`. The same arithmetic through the 218 offsets' tables directly should come close to the plain attention's cost; it is left for later.
- **The CPU is four times slower** than the GPU.

## Achilles v0.0: 2026-09-27, branch achilles

- **Machine and build:** as for rules v1, below. A game ran throughout, at load averages near 7, so the timings are a floor.
- **Commands:** `nice -n 19 cargo bench -p phalanx-ai --bench plumbing -- "Achilles|pretend"`, and the arena on two threads.

**Achilles' search,** guided and valued by the pretend network (design-achilles 4):

| Benchmark | Median | 95% interval |
|---|---|---|
| 100 simulations from the start | 31.3 ms: **3,200 simulations a second** | 30.7–31.8 ms |
| 100 simulations from the worked example | 9.90 ms: **10,100 simulations a second** | 9.73–10.06 ms |
| One call of the pretend network at the start (221 actions) | 288 µs | 279–297 µs |
| One call at the worked example (98 actions) | 338 µs | 329–347 µs |

- **A simulation costs about one call of the pretend network,** which weighs every option one step ahead. At the worked example most options reach a pending combat, which is resolved first, so a call there costs more despite fewer options.
- **A decision at Achilles' 800 simulations** takes about 250 ms from the start and 80 ms at the worked example, natively and under this load.
- **Diogenes is 100 to 160 times faster a simulation:** his leaf value is one heuristic value, 0.7 µs.

**Diogenes, before and after,** in instructions retired, by the method below.
- A harness ran 30 searches of 1,000 simulations from the start and 30 from the worked example.
- It was built against `main` (2b95966) and against this branch, and the two ran alternately, five times each.

| | Instructions a simulation, median of five |
|---|---|
| Before (2b95966) | 15,380 |
| After | 15,526 (+0.9%) |

- **His results are bit for bit the same.** Both builds gave the same checksum over the 60 searches, and the pins (design-achilles 1.1) are unchanged.
- **The 0.9% comes from the shared search itself:** its new branches, and a vertex 8 bytes larger. Moving the guided code into a step of its own, or reading the flag once a simulation, moved the count by no more than the runs' spread of about 40 instructions.

**Against random play:** at 200 simulations, Achilles won 10 of 10 games (5 pairs from seed 1). All ended on the centre, in 14.7 turns on average.

## Diogenes in WebAssembly: 2026-09-27, branch computer-mode

- **Machine and build:** as for rules v1, below. The module is the release WebAssembly build, `tools/build-wasm.sh`, run in Node 22 (V8, as in Chromium).
- **Method:** a scratch script played a game against Diogenes from the start, the human taking the first legal action, and timed each `wake()` that made a decision: six decisions at each strength. The load average was about 2.

| Strength | Median decision | Mean | Longest |
|---|---|---|---|
| 3,000 simulations | 28 ms | 33 ms | 53 ms |
| 10,000 | 77 ms | 78 ms | 121 ms |
| 30,000 | 244 ms | 245 ms | 433 ms |

- **Compared with native:** these times are 2.5 to 3 times the native search's.
- **Against spec 11.5's target** of 50 ms at the 99th percentile for the computer's move, only 3,000 simulations comes close. The search runs in the worker, so the page stays responsive while Diogenes thinks.
- **Size:** the module grew from 62,902 to 76,288 bytes gzipped with Diogenes in it, and the whole bundle is 124,483 bytes of the 400,000 allowed.

## Diogenes v0.1: 2026-09-27, commit e73d28f

- **Machine and build:** as for rules v1, below.
- **Commands:**
  - `nice -n 19 cargo bench -p phalanx-ai --bench plumbing -- Diogenes` for the benchmarks;
  - the arena on two threads at `nice -n 19` for the matches.
- **Load:** a game was running throughout, with load averages of 6.4 to 7.1, so the timings are a floor. The match results do not depend on the load. The search's budget is counted in simulations, and the arena gives the same results on any number of threads.

**Diogenes' search:**

| Benchmark | Median | 95% interval |
|---|---|---|
| 1,000 simulations from the start | 1.97 ms: **508,300 simulations a second** | 1.79–2.04 ms |
| 1,000 simulations from the worked example | 2.69 ms: **371,900 simulations a second** | 2.60–2.76 ms |

So a simulation costs 2 to 2.7 µs under this load. A decision at the default budget of 3,000 simulations takes about 6 to 8 ms natively. The browser's target for the computer's move, 50 ms at the 99th percentile (spec 11.5), is still to be measured under WebAssembly.

**The sweep** (design-diogenes 5): 20 pairs against the one-move player at each point, from seed 1001. The run's pairs use seeds 1 to 100, so none of the sweep's games is one of the run's. Diogenes' score, with its wins, draws and losses:

| Budget | c_init 0.5 | c_init 1.25 | c_init 3 |
|---|---|---|---|
| 1,000 simulations | 0.925 (37-0-3) | 0.950 (38-0-2) | 0.875 (35-0-5) |
| 3,000 | 0.975 (39-0-1) | **1.000 (40-0-0)** | 0.875 (35-0-5) |
| 10,000 | 1.000 (40-0-0) | 1.000 (40-0-0) | 1.000 (40-0-0) |

- **The rule:** the best score, then the smaller budget, then the c_init nearest AlphaZero's 1.25.
- **Its choice:** 3,000 simulations at c_init 1.25, which is now `Settings::default()`. At each budget, 1.25 did at least as well as 0.5 and 3.
- **The default reproduces the sweep:** Diogenes at its defaults played the same 40 games, with the same result.

**The acceptance run** (spec 12, milestone 3): Diogenes at 3,000 simulations and c_init 1.25 against the one-move player, 100 pairs from seed 1. It took 18 s.

| | |
|---|---|
| Result | 188 wins, 0 draws, 12 losses |
| Score | **0.940 ± 0.033** (95%): the whole interval, 0.907 to 0.973, is above ½ |
| Elo | +478 (+396 to +623) |
| By side | as Athens 89-0-11, as Sparta 99-0-1 |
| Endings | centre 191, annihilation 9; 39.5 turns on average |

- **Losses by side:** eleven of the twelve losses came as Athens, and every loss in the sweep did too. Seven were on the centre and four by annihilation, between turns 33 and 76.
- **The one-move player leans the same way against itself.** Over 100 pairs from seed 1, Sparta won 116 of the 200 games.
- **The uniform player does not.** Over its 200 pairs against itself, Athens won 183 games and Sparta 197, and 20 were drawn.
- **So moving second seems to help** against the one-move player's style. The spec's balance figure comes from v1.3's rules, and is not yet re-measured.
- **Against random play:** Diogenes won 10 of 10 at 200, 1,000 and 3,000 simulations (5 pairs from seed 1).

## Optimising the engine for the search (design-search 4)

**How each change is measured.** The machine's load drifts while a benchmark runs, so criterion's comparisons between runs can mislead. Its first comparison here showed calls that had not changed as 4 to 24% slower.
- So each change is measured A/B: one harness is built against the engine before the change and another against the engine after. The two run alternately, five times each, and the table gives each one's median.
- The harness is a scratch program outside the repository. Its workloads are:
  - a random ply of the engine benchmark (count the legal actions, take one, apply it, pick targets at random, resolve);
  - a uniform playout of a whole game through `Phalanx`;
  - `play` of every action of 2,000 positions met in random games, as in an expansion;
  - the heuristic value of those positions;
  - a one-move decision in 200 of them.
- Wall time is only a rough guide on this machine. A game ran throughout, and one build's times varied by up to 25% between runs, since a low-priority run may land on a performance core or an efficiency core (the M2 has four of each).
  - So each workload's instructions are counted too. The harness runs the setup and one workload in a process, `/usr/bin/time -l` reports the instructions it retired, and a setup-only run's count is subtracted.
  - Instructions depend on neither the load nor the core, and the counts vary by under 1% between runs. The tables give them per unit of work: a ply, a playout, a `play`, a value or a decision.
- A change is kept only if the digest of 1,000 random games (`crates/phalanx-core/tests/core/digest.rs`) and the whole suite stay unchanged.

**Where it stands** after the four changes below, in instructions per unit of work. Counts from different runs of the harness vary by under 1%.

| Workload | Baseline (ac28404) | Now | Change |
|---|---|---|---|
| Random ply of the engine benchmark | 37,501 | 29,087 | −22% |
| Uniform playout of a whole game | 2,931,461 | 330,754, drawn with the core's sampler | −89%, nearly nine times fewer |
| `play` in an expansion | 12,824 | 2,806 | −78% |
| Heuristic value | 26,639 | 5,963 | −78% |
| One-move decision | 5,499,331 | 1,948,187 | −65% |

**1. Lookups in a table built once per query.** The combat and formation queries used to find each piece by binary search of both armies, dozens of times per ply: design-m1 kept the state free of any auxiliary grid.
- They now build a 256-entry tile table once per query, in about 20 ns, and look everything up in it.
- `State` itself is unchanged, so it grows no bigger in a search tree.
- The profile before: `piece_at` took 29% of a playout, 64% of an expansion and 48% of a one-move decision.
- The times were measured under load averages of 6.6 to 7.2. The instructions were counted afterwards, from the same two commits (ac28404 and 844f8ca).

| Workload | Instructions before | After | Change | Time before | After | Change |
|---|---|---|---|---|---|---|
| Random ply | 37,501 | 29,084 | −22% | 4,096 ns | 3,319 ns | −19% |
| Uniform playout of a whole game | 2,931,461 | 2,093,473 | −29% | 318 µs | 223 µs | −30% |
| `play` in an expansion | 12,824 | 4,040 | −68% | 1,391 ns | 457 ns | −67% |
| Heuristic value | 26,639 | 16,416 | −38% | 3,686 ns | 2,387 ns | −35% |
| One-move decision | 5,499,331 | 2,334,705 | −58% | 597 µs | 267 µs | −55% |

**2. The strikers found once when a move resolves at once.** The adapter's `play` used to find the strikers to see whether anyone had a pick to make, and then `resolve_combat` found them again.
- Resolving without picks fails with `Missing` exactly when some striker has two options. So `play` now resolves first, and keeps the pending combat on that error. The core is unchanged.
- The random ply, the heuristic and the one-move decision don't call `play`. Their instructions moved by 0.3% at most, and their times by −8% to +2%: that range is the noise under this load.
- The playout's saving of 6% is too small to show in its time.

| Workload | Instructions before | After | Change | Time before | After | Change |
|---|---|---|---|---|---|---|
| Uniform playout of a whole game | 2,096,479 | 1,978,058 | −5.6% | 238 µs | 237 µs | −0.6% |
| `play` in an expansion | 4,056 | 2,826 | −30% | 486 ns | 322 ns | −34% |

**3. Both views of the evaluation in one pass.** The heuristic value scores a position from both sides' views, and each view computed every term afresh: the owner table, the walls, and both sides' exposure and distances. Only the nearest-enemy term differs between the views.
- `views` now computes both views in one pass:
  - It builds the owner table once and finds the walls once.
  - It marks the tiles next to each side's pieces, so an exposed tile takes one lookup instead of six neighbour checks.
  - It looks up each piece's coordinates once, for all its distances.
- `terms` returns one of the two views, so a one-move decision, which evaluates one view per action, gains too.
- A copy of the plain computation now lives in the law tests (`crates/phalanx-ai/tests/laws.rs`). The evaluation must match it exactly, both views' terms and the heuristic value, along 100 random games and on random positions. Each of four planted bugs made both tests fail.
- The random ply, the playout and `play` don't evaluate. Their instructions moved by 0.2% at most.
- The one-move player's 200 games against random play come out exactly as before: 200 wins, every one on the centre, in 16.4 turns on average.

| Workload | Instructions before | After | Change | Time before | After | Change |
|---|---|---|---|---|---|---|
| Heuristic value | 16,294 | 5,963 | −63% | 1,911 ns | 698 ns | −63% |
| One-move decision | 2,336,685 | 1,948,187 | −17% | 210 µs | 160 µs | −24% |

The heuristic's profile afterwards has no single hot spot. Exposure is about 30%, the core's `walls` 27%, the pass itself 14%, marking the tiles next to each side 11%, and the nearest-enemy distances 9%.

**4. Playouts that draw one action instead of listing them all.** A playout listed every legal action, about 160 on average, to take one, and the listing was 78% of its cost.
- The core's `random_action` draws a candidate from the pieces' tables of turns, steps and two-tile steps, and draws again while the candidate is illegal.
  - Every legal action is exactly one candidate, so each is equally likely. A law over random positions proves the exactly-once part, and four planted bugs each failed the tests.
  - Along 500 random games it took 1.86 draws per action on average, and 19 at most.
- `Phalanx::playout` draws each action that way, and each joint pick as the generic playout does.
  - From the same seed it takes a different path from the generic playout's, but it draws every action and pick just as uniformly.
  - It needs no buffer, and the allocation guard runs it too.
- Both playouts were measured in one build, over 1,000 whole games from the start each.
  - Its instructions run at a lower rate per cycle, so its time falls fourfold where its instructions fall sixfold.

| Workload | Instructions before | After | Change | Time before | After | Change |
|---|---|---|---|---|---|---|
| Uniform playout of a whole game | 1,978,063 | 330,754 | −83% | 188 µs | 47 µs | −75% |

The fast playout's profile afterwards:
- about 48% is spent finding the strikers and resolving each combat;
- about 28% is the sampler;
- about 10% is `apply_action` checking again an action the sampler has already found legal.

## The search plumbing, before any optimisation: 2026-09-27, commit 8c137ac

- **Machine, build and command:** as for rules v1, below, plus `nice -n 19 cargo bench -p phalanx-ai --bench plumbing`.
- **Load:** the machine was busy, with load averages of 6.7 to 6.9 and a game idling in the background, so these numbers are a floor.
  - The engine's own benchmarks ran straight after, and came out about 40% slower than the entry below, uniformly. Nothing in the engine changed between the two, so the load accounts for it. Every optimisation is therefore measured before and after, back to back.
- **The baseline:** these numbers are the baseline for design-search section 4.

**The calls the search makes:**

| Benchmark | Median | 95% interval |
|---|---|---|
| Actions at the start (221), into a kept buffer | 2.04 µs | 2.01–2.07 µs |
| Actions at the worked example (98) | 645 ns | 636–654 ns |
| Play `c2-c3:N` from the start, which resolves at once | 1.09 µs | 1.07–1.10 µs |
| Play `g5-g6:NW` at the worked example, which stops at the joint pick | 277 ns | 273–280 ns |
| `play_joint [0, 0]` after it | 984 ns | 971–998 ns |
| 16 uniform playouts of a whole game from the start | 4.82 ms: **301 µs a playout, 3,322 a second** | 4.76–4.88 ms |
| Heuristic value at the start | 2.33 µs | 2.30–2.36 µs |
| Heuristic value at the worked example | 1.30 µs | 1.28–1.33 µs |
| Stand-in picks for both sides after `g5-g6:NW` | 3.97 µs | 3.89–4.05 µs |
| One-move decision at the start (221 actions) | 607 µs | 596–619 µs |
| One-move decision at the worked example (98 actions) | 297 µs | 291–303 µs |

**The engine under the same load:**

| Benchmark | Median | 95% interval |
|---|---|---|
| Random play, 10,000 plies | 37.22 ms, **268,700 plies per second** | 36.78–37.69 ms |
| Legal actions at the start (221 actions) | 1.78 µs | 1.77–1.80 µs |
| Apply `g5-g6:NW` | 29.5 ns | 28.8–30.2 ns |
| Preview `g5-g6:NW` | 1.19 µs | 1.18–1.21 µs |
| Resolve the worked example | 891 ns | 876–907 ns |
| Print and parse a position | 1.41 µs | 1.38–1.44 µs |

**What the numbers say:**
- A random playout costs about 300 µs, while a heuristic value costs about 2 µs. So a search with the heuristic leaf value could run on the order of a hundred times more simulations than one with playouts, before any optimisation.
- The arena is fast too. The one-move player's 200 games against random play (100 pairs, seed 1) take 0.49 s on two threads, and it wins all 200, every one on the centre, in 16.4 turns on average.
- A quiet move costs a microsecond, mostly finding the strikers twice: once in the adapter to see whether anyone chooses, and once in `resolve_combat`. This, the lookups by binary search and the playouts' action lists are what the profile is to confirm (design-search 4).

## The two-tile first step: 2026-09-26, commit f9e9949

- **Machine, build and command:** as for rules v1, below. The machine was busy, with load averages of 5.6 to 7.0 when the run began, so these numbers are a floor. The random games start from the standard start, where every hoplite may take a two-tile step until it first steps.

| Benchmark | Median | 95% interval |
|---|---|---|
| Random play, 10,000 plies | 26.68 ms, **374,800 plies per second** | 26.59–26.79 ms |
| Legal actions at the start (221 actions) | 1.38 µs | 1.37–1.38 µs |
| Apply `g5-g6:NW` | 19.8 ns | 19.8–19.9 ns |
| Preview `g5-g6:NW` | 817 ns | 809–825 ns |
| Resolve the worked example | 525 ns | 520–532 ns |
| Print and parse a position | 895 ns | 891–900 ns |

Throughput is 1.5 times the target; a random ply takes about 2.7 µs. The start's legal actions take three times as long as under rules v2, for a little over twice the actions: each hoplite that has not stepped also looks through its 31 two-tile steps, checking the tile two away and the tile between. Random play is 24% slower than under rules v2, with twice the load on the machine. Both the longer action lists early in a game, while most hoplites have not stepped, and the load contribute, and this run cannot separate them. The other calls are within the noise of a loaded machine.

## Rules v2: 2026-09-26, commit 7e0c93c

- **Machine, build and command:** as for rules v1, below. Other applications were open (a load average of 3 when the run began). The random games start from v2's start, eleven a side.

| Benchmark | Median | 95% interval |
|---|---|---|
| Random play, 10,000 plies | 20.36 ms, **491,200 plies per second** | 20.05–20.83 ms |
| Legal actions at the start (103 actions) | 456 ns | 454–459 ns |
| Apply `g5-g6:NW` | 19.4 ns | 19.4–19.5 ns |
| Preview `g5-g6:NW` | 832 ns | 822–851 ns |
| Resolve the worked example | 562 ns | 558–566 ns |
| Print and parse a position | 874 ns | 873–876 ns |

Throughput is twice the target; a random ply takes about 2.0 µs. The commit before, e89da54, measured straight before under the same load, gave 283,900 plies per second (35.22 ms) and 1.20 µs for the start's legal actions: legal actions then checked a step's destination once for each of its four facings, by searching both armies. Commit 7e0c93c checks each direction once, against a bitset of occupied tiles. Preview and resolve do more work than under v1: each strike counts its striker's supporters, and each struck hoplite is tallied.

## Rules v1: 2026-09-26, commit 2068957

- **Machine:** Apple M2, macOS 26.5.2.
- **Build:** Rust 1.98.1, release profile. Criterion 0.8 ran without rayon, on one thread.
- **Command:** `nice -n 19 cargo bench -p phalanx-core --bench engine`. At the lowest priority macOS may run the benchmark on the efficiency cores, so these numbers are a floor.

| Benchmark | Median | 95% interval |
|---|---|---|
| Random play, 10,000 plies | 16.90 ms, **591,700 plies per second** | 16.88–16.93 ms |
| Legal actions at the start (78 actions) | 648 ns | 647–649 ns |
| Apply `g5-g6:NW` | 19.3 ns | 19.1–19.4 ns |
| Preview `g5-g6:NW` | 491 ns | 464–526 ns |
| Resolve the worked example | 358 ns | 353–364 ns |
| Print and parse a position | 910 ns | 901–924 ns |

Throughput is 2.4 times the target. A random ply takes about 1.7 µs. Legal-action generation runs twice per ply, once to count and once to pick, and accounts for about 1 µs of that; resolve accounts for most of the rest.

## Browser timings, rules v2: 2026-09-26, commit 5a97686

- **Targets, machine, browsers and command:** as for rules v1, below.
- **Games:** the four browser games, s152, s657, s3258 and s5432 (384 turns), played by tapping from the v2 start, eleven a side.

### Authority calls

Median and 99th percentile, in milliseconds:

| Call | Chromium | Firefox | WebKit |
|---|---|---|---|
| Every call | 13.9 and 16.8 (1,976 calls) | 1 and 5 (1,592 calls) | 1 and 4 (1,593 calls) |
| `legalActions` | 1.2 and 2.3 | 1 and 7 | 3 and 5 |
| `presentationDone` | 1.0 and 1.8 | 1 and 4 | 1 and 4 |
| `preview` | 15.5 and 16.9 | 2 and 6 | 1 and 2 |
| `submitAction` | 14.0 and 16.1 | 0 and 4 | 1 and 1 |
| `submitAssignment` | 15.5 and 20.2 | 0 and 1 | 0 and 4 |
| `newGame` (4 calls) | 15.6 and 35.5 | 2 and 20 | 2 and 31 |

Calls sent from an input still wait for Chromium's next frame, as under v1. The calls sent from the presentation queue take longer than under v1: `legalActions` 1.2 and 2.3 ms in Chromium, against 0.7 and 1.3. Almost none of that is the authority or its messaging:

- **The engine:** in Node, `legalActions` and the host's `JSON.parse` take 0.05 ms at the start (103 actions; 0.17 ms at the 99th percentile), and 0.11 ms with eleven hoplites all in the open (207 actions; 0.25 ms).
- **The worker:** the same worker and module, called from an idle Chromium page, answer in 0.40 ms at the start (0.80 ms at the 99th percentile), and in 0.60 ms for the 207 actions (1.40 ms).
- **In play:** a Chromium trace of browser game s152's first 40 turns shows the main thread busy for the whole of every `legalActions` call, 1.20 of the median's 1.20 ms and 2.39 of the 99th percentile's 2.40 ms, and the same for `presentationDone`. The worker's reply is in by then. It waits for the page to finish the task that sent the request, which renders the new board: 22 hoplites with their chips and supports, where v1 had 12.

So the authority and its messaging stay within spec 11.5's 2 ms. What grew is the interface's own rendering, which the request already overlaps. Firefox's and WebKit's figures are whole milliseconds, and were not traced.

### Frames during combat

The worked example's combat at Normal speed: the reveal and the damage, since under v2 nobody falls, about 3.4 s.

| Browser | Frames per second | Longest gap | Gaps over 25 ms |
|---|---|---|---|
| Chromium 153 | 60.0 | 16.8 ms | 0 |
| Firefox 155 | 143.2 | 14.0 ms | 0 |
| WebKit 26.6 | 72.5 | 16.0 ms | 0 |

## Browser timings, rules v1: 2026-09-26, commit 32306fb

Spec 11.5 has two browser targets, measured and recorded rather than asserted in CI: any authority call from the interface, worker messaging included, under 2 ms at the 99th percentile; and 60 frames per second during combat on a 2020-or-newer laptop.

- **Machine:** MacBook Air (Apple M2, Mac14,2), macOS 26.5.2.
- **Browsers:** the headless Chromium 153, Firefox 155 and WebKit 26.6 of Playwright 1.63, on the production build.
- **Command:** `cd web && npm run perf`, at `nice -n 19` and without Playwright's tracing, which holds up WebKit's frames.
- Firefox and WebKit give `performance.now()` in whole milliseconds here, so their figures are coarse.

### Authority calls

Four reference games, a1 to a4 (206 turns), played by tapping, with each call timed from its sending to its reply (`?perf=1`). Median and 99th percentile, in milliseconds:

| Call | Chromium | Firefox | WebKit |
|---|---|---|---|
| Every call | 13.9 and 17.6 (1,060 calls) | 1 and 4 (854 calls) | 1 and 4 (854 calls) |
| `legalActions` | 0.7 and 1.3 | 0 and 2 | 2 and 5 |
| `presentationDone` | 0.8 and 1.1 | 1 and 4 | 1 and 3 |
| `preview` | 15.4 and 17.9 | 1 and 3 | 1 and 2 |
| `submitAction` | 14.4 and 17.1 | 0 and 2 | 0 and 1 |
| `submitAssignment` | 15.2 and 18.1 | 0 and 1 | 0 and 4 |
| `newGame` (4 calls) | 16.3 and 24.2 | 1 and 11 | 2 and 20 |

The worker answers within a millisecond; what stretches Chromium's figures is when the page is handed the reply. After a tap or a click, Chromium puts off other work until it has painted the next frame, so a call sent from an input (`preview`, `submitAction`, `submitAssignment`, `newGame`) waits for that frame, 10 to 17 ms. A Chromium trace of one tap on a corner target shows it: the worker handled the request in 0.63 ms, and the page's main thread then sat idle until the frame at 16.2 ms, straight after which it took the reply. Calls sent from the presentation queue rather than from an input, `legalActions` and `presentationDone`, come back within 1.1 to 1.3 ms at the 99th percentile. Spec 11.5 (v1.3, the owner's call) counts the authority and its messaging and leaves that wait out, so the 2 ms target holds; end to end, Chromium adds up to a frame to calls made from an input, whatever the authority does.

Chromium asks for each tapped move's preview twice here, once as the pointer passes over the corner and once for the tap, because Playwright taps within the first reply's round trip. A player's pointer rests on a corner for longer than a frame, so the tap finds the preview already kept.

### Frames during combat

The worked example's combat at Normal speed (the reveal, the damage and the fall, about 4.4 s), counting every animation frame:

| Browser | Frames per second | Longest gap | Gaps over 25 ms |
|---|---|---|---|
| Chromium 153 | 60.0 | 16.8 ms | 0 |
| Firefox 155 | 143.6 | 13.9 ms | 0 |
| WebKit 26.6 | 72.4 | 16.0 ms | 0 |

Without a display, each browser paces its frames its own way: Chromium at 60 a second, Firefox as fast as it can, WebKit at about 72. No gap between frames reached 17 ms in any of them, so the combat keeps up with 60 frames per second in all three. With Playwright's tracing on, WebKit had 27 to 29 gaps over 25 ms in each of three runs, and none in any of four runs without it. One earlier run without tracing had a single 35 ms gap in Firefox.
