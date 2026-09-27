# Search plumbing design: phalanx-search and phalanx-ai

This design follows the owner's calls of 2026-09-26, which were all four recommendations of the plan. The spec (`spec/phalanx-v1.md`, v2.3: sections 6.1, 6.2, 6.6, 6.7, 7, 11 and 12) remains the source of truth. This document holds the detailed design, the test-first slices and their exact fixtures.

**The way of working** (the owner's option (c), 2026-09-26): Claude builds the plumbing, and the owner writes the search itself (selection, expansion, backup and the joint-node update) with Claude alongside. Nothing here is the search. *Superseded on 2026-09-27: Claude writes the search too, as designed in `design-diogenes.md`.*

`Q39` is the spec 3.9 position, and `START` the standard start:

```
Q39   A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3
START A M 1 0-0 AHa1N4* AHb1N4* AHc1N4* AHd1N4* AHe1N4* AHa2N4* AHb2N4* AHc2N4* AHd2N4* AHe2N4* AHf2N4*
      SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4* SHe9S4* SHf9S4* SHg9S4* SHh9S4* SHi9S4*
```

## 0. Decisions

**The owner's calls:**
1. **Milestone 3's AI pieces come first:** SplitMix64, the Player interface, the stand-in picks, section 7's evaluation, the uniform and one-move players, and the 195-of-200 check, all re-pinned for rules v2 and the two-tile step. Then the search plumbing. Clocks and screens come after the search.
2. **A generic trait in its own crate.** `phalanx-search` has no dependencies, holds the `Game` trait, SplitMix64 and toy games with hand-worked answers, and will hold the search. `phalanx-ai` holds Phalanx as a game, the players, the leaf values and the arena.
3. **Profile, then optimise inside `phalanx-core`,** keeping its behaviour identical. Each change is gated by the full suite and benchmarked before and after.
4. **Draft as text while the owner games:** compile, test and measure only when the owner says.

**Calls I made within those.** The owner signed off all ten on 2026-09-27. Two changed on a second look, C1 and C6, as written below.

| # | Call | Why |
|---|---|---|
| C1 | An action or pick a position does not offer gives `None`: `play` and `play_joint` return `Option`. | A search bug, such as applying one node's action to another node's position, cannot then pass unnoticed and quietly corrupt the values, and still no call panics (spec 11.4). It costs nothing at run time. The draft first left the state unchanged; the owner chose `Option` at sign-off. |
| C2 | The assignment step stays in the tree. Every combat where some striker has two targets is a decision node of its own, a `Joint`: both sides pick blind, each from all its assignments, and every combination of the two sides' picks (2^kA × 2^kS) leads to its own child. A side with no choice there has one option. Only a combat where no striker has two targets resolves inside `play`, because it has nothing to decide. | The owner asked for this (2026-09-26): which of two to kill, or which to wound when the damage is equal, must count, and so must the other side's different possible assignments. Here each counts by its consequences further down the tree, and each side's picks are weighed against every possible pick of the other side. No fixed rule decides it, and no single reply is assumed. The stand-in rule serves only the one-move and uniform players, never the search. The spec skips a combat without choices too (3.7, 9.5). A one-sided pick stays a `Joint` whose other count is 1, so the search can treat it as a plain decision. |
| C3 | Option bit j picks the target of the side's j-th chooser in tile order: 0 for front-left, 1 for front-right. | These are spec 10.2's assignment bits, packed into a number. Tile order is the core's own. |
| C4 | Phalanx payoffs are +1, 0 and −1 from Athens' view. | Standard, and what the research recommended. The result scale is still open for the search session, so the adapter keeps it in one place. *Amended 2026-09-27 (design-diogenes D7): a win is worth `1 − turn / 10,000`.* |
| C5 | The heuristic leaf value is the antisymmetric part of section 7's score, squashed by softsign: `y / (1 + |y|)` with `y = (score(s, A) − score(s, S)) / 2 / 24`. A finished game gives exactly its payoff. *Amended 2026-09-27 (design-diogenes D2): ±12.5 for holding the centre is added before dividing by 24.* | Section 7's nearest-enemy term is not zero-sum, and a leaf value must be. Softsign needs no transcendental function, so it is exact on every platform. The scale 24 puts a whole piece (20 + 4 health) at ±0.5. Both are ours to tune in the session. |
| C6 | The stand-in counts each enemy defender's tallied damage only up to its remaining health, so overkill counts for nothing. | The stand-in then prefers finishing one piece and wounding another over wasting a hit. The draft first counted overkill, as the simulator did; the owner chose the cap at sign-off: "hopefully a clever one will distribute the attacks intelligently, I guess the search will determine that". The search does: it weighs every combination of both sides' picks. |
| C7 | If rounding leaves the softmax draw past the last weight, the pick falls back to the last of the top 8, not the first. | That is where the draw lies. The simulator fell back to the first. |
| C8 | The uniform player draws its moves uniformly and picks its targets by the stand-in rule. A random playout draws both uniformly. | design-m2-m3 A8 gives the uniform player the stand-in picks. A playout's job is to be uniform. |
| C9 | The arena plays pairs: both games of a pair use the same seeds, with the sides swapped. Its report is the same whatever the number of threads. | That cancels the first-move advantage and makes runs reproducible. |
| C10 | The toy games live in `phalanx_search::toys`, a public module. | The search's unit tests, its integration tests, its benchmarks and our experiments all use them. |

## 1. phalanx-search

No dependencies. It has `#![forbid(unsafe_code)]` and `#![deny(missing_docs)]`, and denies `unwrap`, `expect`, `panic`, `todo`, `unimplemented` and `unreachable`, like the core. Floats are allowed.

### 1.1 The game interface (`game.rs`)

```rust
/// One of the two players. The first moves first; in Phalanx it is Athens.
pub enum Player { First, Second }            // index(), other(), BOTH

/// Who decides at a position, or how the game ended.
pub enum Node {
    Move(Player),        // the player picks one of the position's actions
    Joint([u32; 2]),     // both pick at once, blind: each an option below its count, at least 1
    Over(f32),           // the first player's payoff; the second's is its negation
}

pub trait Game {
    type State: Copy;
    type Action: Copy + Eq;
    fn node(&self, s: &Self::State) -> Node;
    fn actions(&self, s: &Self::State, out: &mut Vec<Self::Action>);
    fn play(&self, s: &Self::State, a: Self::Action) -> Option<Self::State>;
    fn play_joint(&self, s: &Self::State, picks: [u32; 2]) -> Option<Self::State>;
}
```

**The contract** is documented on the trait and checked for every game:
- `actions` clears `out` and fills it with the position's actions, distinct and in a fixed order. It lists at least one at a `Move` and none anywhere else.
- `play` gives the position after one of those actions. `play_joint` gives it after a pick below each count at a `Joint`. Anything else gives `None` (C1).
- Every sequence of plays reaches `Over`. The toys end by construction, and Phalanx within its round limit (spec 3.10).
- A game is a value the search borrows, so the search can run on several threads. `Game` needs nothing more than `&self`.

### 1.2 SplitMix64 (`rng.rs`)

- **`next_u64`:** the standard mix, with wrapping arithmetic and Vigna's constants.
- **`next_f64`:** `(x >> 11) as f64 · 2⁻⁵³`, in [0, 1).
- **`below(n)`:** `((x as u128 · n) >> 64)`, in 0..n for n ≥ 1. It returns 0 for n = 0.
- **`state()` and `from_state(u64)`:** snapshots (design-m2-m3 1.3).
- It is `Clone`, but not `Copy`, so a copied stream is never an accident.

### 1.3 The uniform playout (`playout.rs`)

```rust
pub fn playout<G: Game>(game: &G, s: &G::State, rng: &mut SplitMix64, actions: &mut Vec<G::Action>) -> Option<f32>
```

It plays until `Over` and returns the first player's payoff:
- at a `Move`, `actions`, then `below(len)`;
- at a `Joint([n0, n1])`, `below(n0)` for the first player, then `below(n1)` for the second.

Every choice draws one number, even with a single option, so the stream never depends on how many choices were forced. The caller keeps `actions`, so once it has grown, a playout allocates nothing. It gives `None` only for a game that breaks the contract: no actions at a move, or a refused play.

### 1.4 Toy games (`toys/`)

**`Nim { take }`** is one pile. The players alternate taking 1 to `take` stones, and whoever takes the last stone wins.
- The state is `(stones, to_move)`.
- The actions are the numbers taken, in increasing order.
- The payoff is ±1: the player to move at an empty pile has lost.
- **Value:** with `take = 3`, the player to move loses exactly when `stones % 4 == 0`. Otherwise its one winning move takes `stones % 4`.

**`Explicit`** is a game given as a table of spots, the root first. It covers the four named toys below and any small tree a test needs:

```rust
pub enum Spot {
    Move(Player, &'static [u16]),     // children by action
    Joint([u32; 2], &'static [u16]),  // children row-major: (a, b) → children[a · n1 + b]
    Over(f32),
}
```

- The state is a spot index and the action a child index.
- An index outside the table is `Over(0.0)`, so `node` answers for every state. `play` and `play_joint` give `None` for anything the spot does not offer.

Each named toy follows, with its value and best play. Every payoff is an exact binary fraction, so every check is exact.

| Toy | Spots | Value and best play |
|---|---|---|
| `MINIMAX` | 0: First picks A, B or C → 1, 2, 3. 1: Second picks → +1 or −1. 2: Second → 0.25 or 0.5. 3: Second → 0.75, −0.25 or 1. | **0.25, by B.** Second answers A with −1, B with 0.25 and C with −0.25. Averaging would pick C, whose mean is 0.5. |
| `PENNIES` | 0: Joint 2×2, +1 when the picks match and −1 otherwise. | **0.** Both mix ½ and ½. |
| `BIASED_RPS` | 0: Joint 3×3, rock, paper, scissors. First's payoffs by row: R (0, −½, 1), P (½, 0, −½), S (−1, ½, 0). Rock beats scissors for 1; the other wins are worth ½. | **0.** Both mix (¼, ½, ¼), and each pure reply to that mix pays exactly 0. |
| `MOVE_THEN_JOINT` | 0: First picks L, M or R. L: Joint 2×2 [[−½, 1], [−¾, ¾]]. M: Joint 1×2, where Second alone picks ¼ or −¼. R: Joint 2×2, ±½ matching pennies. | **0, by R.** L is worth −½: its first row dominates, and Second then takes −½. M is worth −¼. R is worth 0. Averaging would pick L, whose mean is ⅛. |

## 2. phalanx-ai: section 7's pieces

It depends on `phalanx-core`, `phalanx-search` and `libm` (spec 6.2). It has the same lints as the core, except that floats are allowed.

### 2.1 The Player interface (`player.rs`)

```rust
pub trait Player {
    fn choose_action(&mut self, s: &State) -> Option<Action>;          // None: no action is owed
    fn choose_assignment(&mut self, s: &State, side: Side) -> Assignment; // empty: no pick is owed
}
```

The public view is the core `State` (design-m2-m3 U5). Pending picks live in the session, never in the state.

### 2.2 The stand-in picks (`stand_in.rs`)

`stand_in(rules, s, side) -> Assignment` works on a position with its combat pending. It returns no picks in any other phase, or when the side has no choosers.
1. Put the side's choosers in its own order: tile order for Athens, and for Sparta the tile order after the half turn, which is descending tile index.
2. Try every mask of k bits. Bit `k − 1 − i` sends the i-th chooser in own order front-left (0) or front-right (1). So mask 0 sends every chooser front-left, and the first chooser is the most significant bit.
3. Score each mask by resolving the combat with the other side's choosers all sent front-left. The other side's picks cannot change the damage this side deals: only this side strikes its enemies. The score is (enemy pieces removed, the sum of the hits on enemy pieces, each capped at that piece's health), compared lexicographically (C6).
4. Keep the first mask with the highest score, which is the smallest mask among equals.

Its cost is 2^k resolves, where k is usually 0 to 2.

### 2.3 The evaluation (`eval.rs`)

`terms(rules, s, side) -> Terms` gives integers from the side's view, as (mine, theirs):
- **pieces;**
- **health;**
- **wall pairs**, each once, by the side of its left member;
- **exposure:** each piece's empty on-board tiles in slots 0 to 3 that are next to an enemy piece;
- **points;**
- **centre:** +1 when mine stands on it, −1 when theirs does, 0 when it is empty;
- **pieces on the centre's six neighbours;**
- **each side's nearest distance to the centre;**
- **mine's nearest-enemy distances:** their sum, and my piece count.

It builds a tile-to-owner table once, so every lookup is a single index.

`score(&Terms) -> f64` adds the terms in the simulator's order:

```
v = 20·Δpieces + Δhealth;  v += 0.8·Δwalls;  v −= 1.5·Δexposure;  v += 25·Δpoints;
v += 8·centre;  v += 4·Δadjacent;  v += 1·(theirs' centre distance − mine's);  v −= 0.6·(sum / n)
```

`evaluate(rules, s, side) -> f64` gives a finished game `1 000 000 − turn` for a win, −50 for a draw and `−1 000 000 + turn` for a loss. Otherwise it is `score(terms)`.

### 2.4 The one-move and uniform players (`one_move.rs`, `uniform.rs`)

**`OneMove::new(rules, seed, temperature)`,** where section 7's temperature is 1.5.
- It evaluates every legal action: apply it, take the stand-in for both sides, resolve, then `evaluate` for the mover.
- It orders them by score, highest first, then by perspective index, lowest first. The comparison uses `total_cmp`, so the order is total.
- At T = 0 it takes the first and draws nothing.
- Otherwise it takes the top 8 with weights `libm::exp((v − v0) / T)`, and draws `u = next_f64()` once. From `x = u·Σw` it subtracts the weights in order, and takes the first index where x ≤ 0, falling back to the last (C7).
- Its picks are the stand-in's.
- It keeps its scratch buffer, so a decision allocates only on its first call.

**`Uniform::new(rules, seed)`** draws `below(count)` over the legal actions in index order. Its picks are the stand-in's (C8).

## 3. phalanx-ai: the search plumbing

### 3.1 Phalanx as a game (`game.rs`)

`Phalanx::new(rules)` and `Phalanx::default()` implement `phalanx_search::Game`, where `State` is the core `State`, `Action` the core `Action`, and Athens the first player.

| Phase | `node` | Calls |
|---|---|---|
| M | `Move(side to act)` | `actions` lists `legal_actions` in index order. `play` applies the action, or gives `None` for an illegal one. Unless some striker then has two options, it also resolves the combat with no picks, so the position reached awaits the next action or is over. |
| C | `Joint([2^kA, 2^kS])` | The assignment step, as a decision in the tree (C2). Here kX is side X's chooser count. `play_joint` turns each side's option into picks (C3) and resolves, so each of the 2^kA × 2^kS combinations of both sides' picks reaches its own position. An option of 2^k or more, or any phase but C, gives `None`. |
| E | `Over(+1 / −1 / 0)` | The payoff is from Athens' view (C4). |

A phase-C position whose strikers all have one option is `Joint([1, 1])`, and `play_joint([0, 0])` resolves it. `play` never produces one, but a caller may pass one in.

### 3.2 Leaf values (`value.rs`)

- **`Heuristic::new(scale)`,** by default 24. `value(rules, s) -> f32` is C5, computed from `evaluate` for both sides in f64 and returned as f32. A finished game gives exactly ±1 or 0.
- **The uniform playout** is `phalanx_search::playout` over `Phalanx`. A faster Phalanx-specific playout was to come only if the profile asked for one (section 4). It did: listing the actions took 78% of a playout. So `Phalanx::playout` draws each action with the core's `random_action`, a rejection sampler over the pieces' candidates, and each joint pick as the generic playout does. It takes six times fewer instructions (B8c).
- **The search's own interface** for values and priors is part of the search, so we design it in the session. The components exist now.

### 3.3 The arena (`arena.rs`, `bin/arena.rs`)

```rust
pub struct Arena { rules: Ruleset, start: Option<State>, pairs: u32, seed: u64, threads: usize, records: bool }
pub fn run(&self, x: &(dyn Fn(u64) -> Box<dyn Player> + Sync), y: &(same)) -> Result<Report, ArenaError>
```

**Games:**
- Game `2p` has X as Athens, and game `2p + 1` has X as Sparta.
- For each pair p, a SplitMix64 is seeded with `seed + p` (wrapping). Its first output is X's seed and its second is Y's, so both games of a pair use the same two seeds (C9).
- A worker thread builds each game's players.
- The game loop:
  - At M, the side to act chooses.
  - At C, each side that owes picks chooses, and the other submits none. Neither sees the other's picks, since both read the same state.
  - It resolves, and stops at E.

**Determinism.** Workers take the game numbers from an atomic counter, and results land in a slot per game. The report and the records are therefore identical for any `threads ≥ 1`.

**Errors.** A player that owes an action and returns `None`, an illegal action, or picks that do not fit ends the run with `ArenaError { game, turn, kind }`. It names the lowest failing game, so the error is deterministic too.

**Records.** With `records`, each game keeps its record (spec 5.6), built through the core's `Record`, which replays and so validates every turn. The labels are the player specs and seeds, and the date is left empty.

**The report** gives, for X:
- wins, draws and losses, overall and with each side;
- the endings by reason;
- the mean length in turns;
- the score s = (W + D/2)/N, with a 95% interval of ±1.96·sd/√N, where sd is the sample deviation of the per-game scores 1, ½ and 0;
- an Elo difference of `400·log10(s / (1 − s))` with `libm::log10`, at the score and at both ends of its interval, printed as ±inf at 0 and 1.

**The CLI:**

```
cargo run --release -p phalanx-ai --bin arena -- --x one-move --y uniform --pairs 100 --seed 1 [--threads 2] [--records DIR] [--position PPN]
```

- The player specs are `uniform`, `one-move` and `one-move:t=<temperature>`. The search's player joins them in the session.
- The parser is written by hand, since spec 6.2 adds no crate.
- The output, with made-up results whose numbers are consistent: s = 196.5/200 = 0.9825, whose double is 0.98250000000000003997… and so prints as 0.983; sd = 0.1266; the interval's ends give Elo +576 and +inf. The formatting is pinned on a synthetic report.

```
one-move vs uniform: 100 pairs, seed 1, 2 threads
one-move  196 wins, 1 draw, 3 losses; score 0.983 ± 0.018 (95%); Elo +700 (+576 to +inf)
  as Athens 99-0-1, as Sparta 97-1-2
endings: centre 181, annihilation 3, round limit 16 (1 drawn); mean length 64.5 turns
```

### 3.4 Benchmarks (`benches/plumbing.rs`, criterion, recorded in BENCHMARKS.md)

- **The adapter:** `actions` at `START` (221) and at `Q39` (98), into a kept buffer; `play` of `c2-c3:N` from `START`, which resolves at once; `play` of `g5-g6:NW` from `Q39`, which stops at the joint pick; `play_joint([0, 0])` after it.
- **A uniform playout** of a whole game from `START`: games and plies per second.
- **`Heuristic::value`** at `START` and `Q39`.
- **`stand_in`** for both sides after `Q39` + `g5-g6:NW`.
- **`OneMove::choose_action`** at `START` and `Q39`, at T = 1.5.

## 4. Speed: profile, then optimise

1. **Measure.** Run the benchmarks of 3.4 and the core's own, and record them as the baseline.
2. **Profile.** A release build with debug symbols plays uniform playouts through the adapter and one-move decisions, and `/usr/bin/sample` records where the time goes. Candidates to confirm or drop:
   - **Occupancy lookups:** `piece_at` binary-searches both armies. The combat and formation queries (`strikers`, `strike`, `walls`, `supports`, `bonus`, `holds_centre`) call it several times per piece. M1 chose that for leanness (design-m1: "no auxiliary grid").
   - **`strikers` computed twice per ply:** once by the adapter to find the choosers, and again inside `resolve_combat`.
   - **Playouts that list every legal action to take one:** a core sampler could draw a uniformly random legal action by rejection from the table of candidates, and never list them all.
   - **Build settings:** fat LTO and one codegen unit for the arena and benchmarks, which carry the core across crates. Measure before adopting them.
3. **Optimise** one candidate per slice. Behaviour stays identical, proven by:
   - the whole suite (equivariance, the reference legal-action sets, demo parity, the browser games, the allocation guard);
   - and a digest of every ply of 1,000 seeded uniform games (action, strikes, hits, removals, points, picks and the position after, in notation), pinned before the first optimisation.
4. **Record** each slice's before and after numbers in BENCHMARKS.md. A change that does not pay for itself is dropped.

The search's own layout (the node arena, the edge arrays, keeping the tree between moves, parallel search) is ours to decide in the session.

**As built** (numbers in BENCHMARKS.md, counted in instructions retired, which the machine's load does not skew):
- **B8a:** lookups in a tile table built once per combat or formation query. Playouts need 29% fewer instructions, `play` 68% fewer and one-move decisions 58% fewer.
- **B8b:** `play` resolves first and keeps the pending combat when a pick is missing, so it finds the strikers once. `play` needs 30% fewer instructions.
- **B8d:** the evaluation computes both views in one pass. The heuristic value needs 63% fewer instructions.
- **B8c:** the core's rejection sampler, and `Phalanx::playout` built on it. A playout needs six times fewer instructions than the generic one.
- **Build settings** were not tried. Everything above changed the code, and the digest of 1,000 games never moved.
- **Next, if wanted:**
  - resolving a combat, whose strikers pass is now the largest part of a fast playout;
  - `apply_action` checking again an action the sampler has already found legal.

## 5. Test-first slices

Each slice is strict TDD:
- red: the tests, with bodies that compile, fail;
- green;
- the gate: `tools/check.sh`, run on its own with its exit code checked;
- one commit per green slice, pushed to `search-plumbing`.

Heavy jobs run under `nice -n 19`, at most two at a time, and only when the owner allows.

### Part A: section 7's pieces

| # | Behaviour | Red test (exact) |
|---|---|---|
| A0 | The two crates exist | Workspace members, lints, crate docs, `libm` in `phalanx-ai`, CI and the gate (section 6). A doc-test per crate. |
| A1 | SplitMix64 | Seed 0 → 16294208416658607535, 7960286522194355700, 487617019471545679. Seed 1234567 → 6457827717110365317, 3203168211198807973, 9817491932198370423. Seed 12345 `next_f64` → 0.1330796686614273. Seed 0 `below(6)` ×3 → 5, 2, 0, and `below(221)` ×3 → 195, 95, 5. `below(1)` is always 0, and `below(0)` is 0. `from_state(r.state())` continues r's stream exactly. |
| A2 | Stand-in picks | See the five fixtures below the table. Properties on random phase-C states: the picks always pass `validate_assignment`, and the half turn with the sides swapped maps each side's picks onto the other's. |
| A3 | Evaluation | See the fixtures below the table. |
| A4 | Ordering | The comparator sorts by score, highest first, then by perspective index. Property: at T = 0, `choose(flip(s)) == flip(choose(s))`, where flip is the half turn with the sides swapped. Flip moves the turn on by one to swap the side to act, so it is tested on turns up to 118, where both turns end their games alike. At 119 the flipped game would meet the round limit a turn early. |
| A5 | Softmax over the top 8 | Scores [3, 1.5, 0] at T = 1.5, with weights 1, 0.36787944117144233 and 0.1353352832366127: u = 0.5 → 0, 0.7 → 1, 0.95 → 2. Ten equal scores with u = 0.999 → 7. T = 0 → 0, with no draw. |
| A6 | `OneMove` | At T = 0, `A M 7 0-0 AHe6N4 SHe5S2` → `e6:SE`. Three actions kill e5 through its rear for the win at turn 7: `e6:SE`, `e6:S` and `e6-f6:S`. e6 has stepped, so it has no two-tile step, and it may not face SW after the side step. `e6:SE` has the lowest index of the three. At T = 1.5 with seed 12345, `S M 20 4-0 AHa2N4 AHe5N4 SHh8S4 SHi8S4` → `i8:NW`: every action loses at turn 21 with −999 979, so the top 8 in perspective order are i8's five turns and then its steps, and u = 0.1330796686614273 over eight equal weights takes the second, which is perspective `a2:SE`. On random states it always returns a legal action and valid picks. The same seed gives the same choices, and different seeds diverge. |
| A7 | `Uniform`, and beating random | `Uniform` with seed 0 at `START` → `f2:NW`, legal action 195 of 221: the five back-row pieces' 25 turns, then a2's 30 actions, b2 to e2's 34 each, and f2's five turns up to NW. Its picks are the stand-in's. `OneMove` scores at least 195 of 200 against `Uniform`: 100 pairs through the arena with seed 1, the one-move player at T = 1.5. That test runs only in `cargo test --release` (`#[cfg_attr(debug_assertions, ignore)]`), and CI runs it. |

**A2 fixtures:**
1. **`Q39` after `g5-g6:NW` gives `A: g6>f6` and `S: e5>e4`.**
   - g6 strikes f6's side for 1, against g7's front for 0. d4 and e4 do 1 to e5 either way.
   - e5 strikes at 6 half-points. That does 1 against e4's front armor of 2 and 0 against d4's 3. Under v1 this was a tie; under v2 damage decides it.
2. **Kill beats damage.** `A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1` gives `A: e4>f5`. f5's side takes 1, which kills it (1 kill, 1 damage). e5's rear would take 2 (0 kills, 2 damage).
3. **A tie goes front-left.** `A C 5 0-0 AHe4N4 SHe5NE4 SHf5SE4` gives `A: e4>e5`. Either target's side takes 1.
4. **Own order.** In `S C 8 0-0 AHc6NW4 AHd6N4 AHe6NE4 SHd7S4 SHe7S4 SHe8S4`, Sparta gives `S: d7>c6 e7>e6` and Athens gives `A: d6>d7`.
   - e8 supports both e7 and d7, so each strikes at 3 half-points.
   - e7 can take e6's side for 1 (front-left), or d6's front for 0 (front-right). d7 can take d6 (front-left) or c6's side for 1 (front-right).
   - d6's front armor is 1, since neither neighbour walls it. One strike on d6 does 0, and both together do 2, which leaves it alive at 4 health.
   - So "both spread" (e7>e6, d7>c6) and "both on d6" tie at 2 damage, and each mixed choice does 1.
   - In Sparta's own order, e7 (the higher tile) is most significant. The smaller mask sends e7 front-left and d7 front-right. Tile order would have chosen "both on d6".
   - Athens' d6 does 0 to either wall member, d7 or e7 (front armor 2), so it takes front-left.
5. **Overkill counts for nothing (C6).** `A C 9 0-0 AHc2N4 AHc3N4 AHd3N4 SHc4S4 SHd4N1 SHe4SE4` gives `A: c3>d4 d3>e4`.
   - c2 supports both c3 and d3, so each strikes at 3 half-points.
   - c3 can take c4's front for 0 (armor 1) or d4's rear for 2. d3 can take d4's rear for 2 or e4's side for 1.
   - d4 has 1 health left: either rear strike kills it, and both together tally 4.
   - Capped, "c3 at d4, d3 at e4" scores 1 kill and 2 damage (1 + 1), against 1 kill and 1 damage for "both at d4". Uncapped, "both at d4" would have won, 4 against 3.

**A3 fixtures** (integers as (mine, theirs), then the f64 score):
1. **`START`, Athens:**
   - pieces 11/11, health 44/44;
   - walls 9/9 (five in the front row, four behind);
   - exposure 0/0, points 0/0, centre 0, adjacent 0/0;
   - centre distance 3/3;
   - nearest 71 over 11 (six at 6, five at 7).
   - Score **−3.872727272727272**. Sparta's view is the same.
2. **`Q39`, Athens:**
   - pieces 6/6, health 23/21, walls 2/1, exposure 1/3, points 1/2;
   - centre −1, adjacent 2/1, centre distance 1/0;
   - nearest 12 over 6.
   - Score **−25.4**.
3. **`Q39`, Sparta:** the mirror terms, and nearest 13 over 6. Score **22.9**.
4. **The concave pair, `A M 1 0-0 AHe5NE4 AHf5NW4 SHe9S4`:**
   - Athens: pieces 2/1, health 8/4, walls 1/0 (v1's links would give 0), exposure 0/0, points 0/0, centre +1, adjacent 1/0, centre distance 0/4, nearest 9 over 2 (e5 at 4, f5 at 5). Score **38.099999999999994**.
   - Sparta: the mirror terms, and nearest 4 over 1. Score **−43.199999999999996**.
5. **Finished games:**
   - `A E 7 0-0 AHe6S4 = A annihilation`: Athens 999 993, Sparta −999 993;
   - `A E 21 5-0 AHa2N4 AHe5N4 SHh8S4 SHi8SW4 = A centre`: 999 979 and −999 979;
   - `S E 120 1-1 AHa2N4 SHi9SW4 = D round-limit`: −50 for both.

### Part B: the search plumbing

| # | Behaviour | Red test (exact) |
|---|---|---|
| B1 | The trait and the toys | For every toy, each spot's node, actions and children follow the tables in 1.4. Every action or pick a spot does not offer gives `None`, and a state outside the table is `Over(0.0)`. An exact negamax over `Move` spots gives `MINIMAX` 0.25 by B, and Nim with `take = 3` −1 exactly when `stones % 4 == 0` (stones 0 to 12, either player to move), winning by taking `stones % 4`. The documented mixes are equilibria: each pure reply pays exactly the value. `MOVE_THEN_JOINT`'s value is 0 by R, from the joint values −½, −¼ and 0. |
| B2 | The uniform playout | See the list below the table. |
| B3 | Phalanx as a game | See the fixtures below the table. Properties on random positions: the adapter's calls equal the core's own; `actions` are strictly increasing in index; each `Joint` count is 2^k; and at every joint position, each of the 2^kA × 2^kS combinations of both sides' picks, tried exhaustively, equals `resolve_combat` with the matching assignments. Random positions have both sides choosing only 3 times in 1,000, so the same exhaustive check also runs on the 18 recorded combats in which both sides choose (`tests/reference/games.tsv`, as the session's secrecy test walks them). A mutation that always sent Athens front-left failed it at game c60, turn 45. |
| B4 | The heuristic value | `START` → **0.0** exactly. `Q39` → **−0.50155765** as f32: (−25.4 − 22.9)/2 = −24.15, over 24 is −1.00625, then softsign. The concave pair → **0.6287703**. The three finished games of A3 → 1.0, 1.0 and 0.0. Property: flipping a position negates its value exactly. |
| B5 | The arena | See the fixtures below the table. |
| B6 | The arena's CLI | Exact parses of each spec (`uniform`, `one-move`, `one-move:t=0.5`). Refusals for an unknown player, a bad temperature, a missing value, `--pairs 0` and `--threads 0`. The report prints exactly as in 3.3 for a synthetic report, including ±inf at scores 0 and 1. |
| B7 | Benchmarks | 3.4, run once as a smoke test in CI and recorded in BENCHMARKS.md. |
| B8… | Profiling and core optimisation | Section 4. Each slice brings its before and after numbers. The digest of 1,000 games stays pinned. |

**B2 playouts,** each `Some` of the payoff, with its trace of draws:
- `MINIMAX`: seed 0 → −0.25 (C, then −¼); seed 1 → 0.5; seed 3 → −1.0.
- `PENNIES`: seed 0 → −1.0 (picks 1, 0); seed 1 → 1.0 (1, 1); seed 3 → −1.0 (0, 1).
- `BIASED_RPS`: seed 0 → 0.5 (S against P); seed 1 → −0.5 (P against S); seed 3 → 1.0 (R against S).
- `MOVE_THEN_JOINT`: seed 0 → 0.5 (R, then 0, 0); seed 1 → −0.25 (M, then 0, 1); seed 3 → 0.75 (L, then 1, 1).
- Nim 7 with First to move:
  - seed 0 → −1.0, taking 3, 2, 1, 1;
  - seed 1 → 1.0, taking 2, 3, 2;
  - seed 3 → −1.0, taking 1, 3, 2, 1.
- A playout from an `Over` state draws nothing and returns its payoff.
- Once the buffer has grown, a playout allocates nothing.

**B3 fixtures:**
- **`START`** → `Move(First)`, with 221 actions from `a1:NE` to `f2-h4:NW`. **`Q39`** → 98 actions.
- **`START` + `c2-c3:N`** resolves at once:
  `S M 2 0-0 AHa1N4* AHb1N4* AHc1N4* AHd1N4* AHe1N4* AHa2N4* AHb2N4* AHd2N4* AHe2N4* AHf2N4* AHc3N4 SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4* SHe9S4* SHf9S4* SHg9S4* SHh9S4* SHi9S4*`,
  which is `Move(Second)`.
- **`Q39` + `g5-g6:NW`** → `Joint([2, 2])`. Athens' g6 picks f6 (0) or g7 (1), and Sparta's e5 picks e4 (0) or d4 (1). The four combinations reach four positions:
  - `[0, 0]` is A: g6>f6 with S: e5>e4, giving `S M 24 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N3 AHg6NW4 SHe5S1 SHc6S4 SHd6S4 SHf6S3 SHg7S4 SHe8S3`: f6 and e4 each take 1.
  - `[0, 1]` is A: g6>f6 with S: e5>d4, giving `S M 24 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg6NW4 SHe5S1 SHc6S4 SHd6S4 SHf6S3 SHg7S4 SHe8S3`: only f6 takes 1, since d4's front armor of 3 stops e5.
  - `[1, 0]` is A: g6>g7 with S: e5>e4, giving `S M 24 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N3 AHg6NW4 SHe5S1 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3`: only e4 takes 1, since g7's front stops g6.
  - `[1, 1]` is A: g6>g7 with S: e5>d4, giving `S M 24 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg6NW4 SHe5S1 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3`: neither takes damage.
  - In every combination, e5 takes 1 from d4 and e4.
  - `[2, 0]` gives `None`.
- **`Q39` + `g5-g6:SW`** → `Joint([1, 2])`, a pick for Sparta alone.
- **`S C 8 0-0 AHc6NW4 AHd6N4 AHe6NE4 SHd7S4 SHe7S4 SHe8S4`** → `Joint([2, 4])`. Sparta's bit 0 is d7 and bit 1 is e7.
  - `[0, 1]` is S: d7>c6 e7>e6, giving `A M 9 0-0 AHc6NW3 AHd6N4 AHe6NE3 SHd7S4 SHe7S4 SHe8S4`.
  - `[0, 2]` is S: d7>d6 e7>d6, giving `A M 9 0-0 AHc6NW4 AHd6N2 AHe6NE4 SHd7S4 SHe7S4 SHe8S4`. Two front strikes of 3 against armor 1 do 2.
- **Finished games through `play`:**
  - `S M 20 4-0 AHa2N4 AHe5N4 SHh8S4 SHi8S4` + `i8:SW` → `Over(1.0)`, the centre win at turn 21;
  - `S M 8 0-0 AHe5S2 SHe6N4` + `e6:S` → `Over(-1.0)`: a rear strike of 2 kills e5, and Sparta wins by annihilation;
  - `S M 120 1-1 AHa2N4 SHi9S4` + `i9:SW` → `Over(0.0)`, the round-limit draw.

**B5 fixtures,** with players the tests define:
1. **`First` against `First`.** `First` always plays the first legal action and sends every chooser front-left.
   - One pair on the default ruleset gives two draws at turn 120 (round limit), score 0.5 ± 0.
   - Athens only turns a1 N and NE, and Sparta d8, so no strike ever happens.
2. **The skirmish:** radius 2, one hoplite a side of health 1, start row 1, so the start is `A M 1 0-0 AHb2N1* SHd4S1*`. `Rusher` plays the first legal action that ends on c3, and otherwise the first.
   - **Rusher as Athens against `First`:** Rusher plays `b2-c3:N`, and strikes d4's front at 4 half-points, 2 of them from the centre. That does 1 against armor 1, so d4 falls, and Athens wins by annihilation at turn 1.
   - **Rusher as Sparta:** `First` plays `b2:NE`, then Rusher plays `d4-c3:SE`. b2 strikes c3's side for 1, so Sparta falls at turn 2.
   - The report: X 1-0-1, with 1-0-0 as Athens and 0-0-1 as Sparta; score 0.5; endings annihilation 2.
3. **A player that returns `None`** while owing an action gives `ArenaError { game: 0, turn: 1, NoAction }`.
4. **Property:** `OneMove` against `Uniform` over 3 pairs gives identical reports and records with 1, 2 and 3 threads.

## 6. CI, the gate and the docs

- **Workspace:** members gain `crates/phalanx-search` and `crates/phalanx-ai`.
- **`tools/check.sh` and CI's `rust` job:**
  - the wasm32 build becomes `cargo build -p phalanx-core -p phalanx-session -p phalanx-wasm -p phalanx-search -p phalanx-ai --lib --target wasm32-unknown-unknown`;
  - CI adds `cargo test --release -p phalanx-ai`, the 195-of-200 check;
  - CI adds a smoke run of the plumbing benchmarks.
- **Coverage:** CI's `coverage` job adds `phalanx-search` and `phalanx-ai` at 95% of lines.
- **README:** the layout table gains both crates, and "Working on it" gains the arena and the benchmarks.
- **Records:** BENCHMARKS.md gains the plumbing's section, and `.pending/README.md` is kept current.

## 7. Left for the search session

*All settled on 2026-09-27, in `design-diogenes.md`.* The plumbing supports every option here, so none of these blocks it:
- regret matching, Exp3 or decoupled UCT at joint positions;
- PUCT or UCT;
- the interface for values and priors, and which leaf value;
- how to value a leaf whose combat is still pending (phase C), if the search values one before expanding its joint pick. The heuristic value reads only the board, so it would not yet see that combat's damage. The options are to always expand the pick first, to resolve it with the stand-in picks, or to value the position after the uniform mix;
- the result scale;
- budgets counted in simulations or in time;
- the final move rule;
- the tree's memory layout, keeping the tree between moves, and parallel search;
- the search's player for the arena and, later, the browser.
