# Achilles v0.0: the first neural approach's scaffold

Achilles is Phalanx's first neural approach: Monte Carlo tree search guided by a network, as AlphaZero's is. A network gives each new position two things: a value, and a prior for each of its options. v0.0 is the scaffold. It has no trained network yet: a pretend network stands in, only for testing, until a trained one replaces it. The spec (`spec/phalanx-v1.md`, v2.5: sections 6.8, 6.9, 11 and 12) remains the source of truth. This document holds the detailed design, the fixtures and the test-first slices.

The background is recorded in memory and in the session of 2026-09-27: the AlphaGo line's search as published, KataGo's and Gumbel's refinements, and attention in game AI. The design follows AlphaZero's published search (Silver et al., Science 2018, and its pseudocode) wherever Phalanx allows.

`Q39` is the spec 3.9 position, and `START` the standard start:

```
Q39   A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3
START A M 1 0-0 AHa1N4* AHb1N4* AHc1N4* AHd1N4* AHe1N4* AHa2N4* AHb2N4* AHc2N4* AHd2N4* AHe2N4* AHf2N4*
      SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4* SHe9S4* SHf9S4* SHg9S4* SHh9S4* SHi9S4*
```

## 0. Decisions

**The owner's framing (2026-09-27):**
- "Well, don't change Diogenes, keep him as is with his strategy, make a new one achilles, the first neural approach."
- "When ever we make a dramatic shift in approach coin a new model and version."
- The work began as step 1 of the neural work: a walk-through of network-guided search, one trip at a time. The owner: "Implement this, sounds like scaffolding for the later solution. Let's do what we can in rust as far as we can, this forms part of the search as i understand."

**The owner's calls:**

| # | Call | The owner's words |
|---|---|---|
| A1 | **One search engine.** Achilles uses the same search as Diogenes, which gains the options Achilles needs. Diogenes keeps his settings, and tests pinned before any change prove he is unchanged, bit for bit. | "(a)" |
| A2 | **The pretend network.** Its prior for each option is how good Diogenes' leaf value finds the position that option reaches, turned into probabilities. Its value is Diogenes' leaf value. It is only for testing, and a trained network replaces it. | "formula, but this is only for testing and will be replaced" |
| A3 | **The version.** This scaffold is Achilles v0.0. The first trained network makes v0.1. | "v.0.0 for the scaffold" |
| A4 | **AlphaZero's settings,** as published: an untried option counts as an even result (0), c starts at 1.25 and grows by c_base 19,652, 800 simulations a move, and the most visited move is played. | "yep, sounds great" |

**My calls,** which the owner saw and did not change:

| # | Call | Why |
|---|---|---|
| M1 | **One call per new position.** Where a network guides the search, each new position where one player chooses is valued and given its priors in one call, when it is created, as AlphaZero expands every leaf it evaluates. Diogenes keeps his way: a value when a position is created, and its options listed when it is next visited. | A real network gives both answers in one pass. Asking twice would double its cost. |
| M2 | **Ties go to the stronger prior, then the lowest option.** On the first trip from a fresh position, √N is 0, so every option scores the same. The first trip then goes to the strongest prior. | AlphaZero's formula ignores the priors at N = 0: its pseudocode breaks that tie by action. KataGo adds 0.01 inside the root for the same reason. |
| M3 | **Priors that are not probabilities stop the search with an error,** `SearchError::Priors`: they must be one finite weight of 0 or more per option, with a positive total. The search scales them to sum to 1. | Spec 11.4: no call panics, and a broken contract is never hidden. Accepting weights, not exact probabilities, lets a network's softmax arrive unrounded. |
| M4 | **A read-only window onto the tree,** rather than hooks inside the search. The walk-through reads it between runs of 0, 1, 2, … simulations from the same seed. | Nothing changes in the search's inner loop, and so nothing in Diogenes' either. A run of k simulations is exactly the first k of a run of k + 1, since the budget only stops the loop. |
| M5 | **Diogenes' player file is not touched.** Achilles has his own few lines for joint picks, the same rule as Diogenes' (M2 of design-diogenes: purify at 5%, then draw). | "Don't change Diogenes." |
| M6 | **The pretend network's temperature is 0.1,** in value units, confirmed by measuring the priors at START and Q39 (S4). | It is only for testing. At 0.1, a move one tenth of a point better weighs e ≈ 2.7 times more. *Measured:* at Q39, four moves hold 90% of the priors: `g5-f5:NW` 0.315, `g5-f5:SW` 0.249, `c4-d5:NE` 0.229 and `c4-d5:SE` 0.117. At START the network is unsure: its favourites, the two-tile steps `b2-d4`, get 0.016 each, and 175 of the 221 moves hold 90%. At 0.05, Q39 narrows to three moves; at 0.2 it spreads over 62. |
| M7 | **Joint picks where both sides choose keep Diogenes' regret matching+,** with no priors. How a network should predict them is decided with the network's outputs. | The owner asked whether the network should predict the joint decision. My answer: yes, as each side's mix, learned from the search's average mixes, as DORA learns its equilibrium. The shape of that output belongs to the network design. |
| M8 | **The walk-through shows Q39 (98 moves) and START (221).** Each shows Achilles under AlphaZero's untried rule and under KataGo's, beside Diogenes. | Q39 has a clear favourite. At START the pretend network is unsure. |

**Known limits of v0.0,** named so that nobody mistakes them for choices:
- **The pretend network is not a network.** Its priors are a one-step look-ahead with Diogenes' leaf value. So Achilles v0.0 is Diogenes plus that look-ahead as priors. The point is the plug, not the strength.
- **Its priors cost one leaf value per option,** about 100 to 300 µs at a new position of 100 to 200 options. So Achilles v0.0 runs far fewer simulations a second than Diogenes.
- **No training yet:** no Dirichlet noise, no sampling by visits in the first moves, and no self-play loop. Those come with the network.
- **Picks where both sides choose get no priors** (M7).
- **Such picks settle more slowly under guidance.** At design-diogenes' P6, the guided search finds Sparta's two replies closer in value than Diogenes does. At 2,000 simulations they are 0.02 apart, where Diogenes has them 0.16 apart. So regret matching+'s average mix leans less at first:

  | Simulations | Sparta's mix on the kill: Achilles | Diogenes |
  |---|---|---|
  | 2,000 | 0.75 | 1.00 |
  | 10,000 | 0.99 | 1.00 |

  At Achilles' own budget of 800, a pick drawn from such a mix can miss the better pick.

## 1. phalanx-search

It keeps the crate's rules: no dependencies, no unsafe code, documentation on every public item, and no `unwrap`, `expect`, `panic`, `todo`, `unimplemented` or `unreachable`.

### 1.1 Diogenes, pinned first

Before any change, two characterization tests pin what the search does now, read from `main` at commit 2b95966:
- **`phalanx-search/tests/pinned.rs`:** Diogenes' search on the toys at their budgets and seeds. The visits and values of the root's options, the root's value and mixes, and the tree's size, bit for bit, for MINIMAX, Nim, MOVE_THEN_JOINT, PENNIES, BIASED_RPS, SURE_OR_PICK, the duel, heavy pennies and focus-or-split, and the sampled version.
- **`phalanx-ai/tests/pinned.rs`:** Diogenes v0.1 at his defaults, 3,000 simulations, from START, Q39, Q39 after `g5-g6:NW` (both choose), a combat where one side chooses, and every tenth position of two uniform games. For each, the root's report and the choice he makes.

Each test hashes a text line per search with FNV-1a, as the core's digest of 1,000 games does. It also asserts a few readable values, such as the most visited move at Q39.

*As built:*
- The Phalanx pin samples every seventh position of each game, so that both sides are to move: 42 positions, 18 of them Sparta's.
- Both pins failed against planted changes, and the Phalanx pin only against a change it could see:
  - moving `c_init` from 1.25 to 1.26 broke both;
  - moving the even share by a millionth broke the toys' pin, but not the Phalanx pin. Picks where both choose are rare in Phalanx, and a draw changes only when its number lands within a millionth of a boundary.

### 1.2 The settings

```rust
pub struct Settings {
    pub simulations: u32,
    pub c_init: f64,
    pub c_base: f64,
    pub even_share: f64,
    pub table_limit: u32,
    /// What an option not yet tried is worth where one player chooses; Diogenes' rule by default.
    pub first_play: FirstPlay,
}

/// What an option the search has not yet tried is worth, where one player chooses (spec 6.9).
pub enum FirstPlay {
    /// Every option is tried once, in order, before any is tried twice, and the priors are equal:
    /// Diogenes v0.1's rule (design-diogenes D3). The search asks for no priors.
    Untried,
    /// A network guides the search, and an untried option is worth this much to the chooser:
    /// 0, an even result, in AlphaZero.
    Fixed(f64),
    /// A network guides the search, and an untried option is worth the position's own value to the
    /// chooser, less this much times the square root of the priors of the options tried there:
    /// 0.2 in KataGo (Wu 2019), after Leela Zero.
    Reduced(f64),
}
```

`Settings::default()` is unchanged, with `first_play: Untried`: Diogenes v0.1's settings. The search is **guided** whenever `first_play` is not `Untried`.

### 1.3 The evaluator's second call

```rust
pub trait Evaluator<G: Game> {
    fn value(&mut self, game: &G, s: &G::State) -> f32;

    /// The first player's value of `s` and a prior for each of its options, as a network gives both in
    /// one call. A guided search asks this, in place of `value`, of every new position where one player
    /// chooses (design-achilles M1).
    ///
    /// Write one weight per option into `priors`, in the order of `choices`: finite and 0 or more, with a
    /// positive total. The search scales them to sum to 1. By default: `value`, and equal weights.
    fn evaluate(&mut self, game: &G, s: &G::State, choices: Choices<'_, G::Action>, priors: &mut Vec<f64>) -> f32 {
        priors.clear();
        priors.resize(choices.count(), 1.0);
        self.value(game, s)
    }
}

/// What one player chooses among at a position.
pub enum Choices<'a, A> {
    /// The player moves: one of these actions, in the game's order.
    Actions(Player, &'a [A]),
    /// A joint pick where only this player chooses: a pick below this count.
    Picks(Player, u32),
}
// Choices::player() and Choices::count()
```

A joint pick where both players choose is valued with `value`, as before. It has no priors (M7).

### 1.4 The guided search

**The tree.** A vertex gains `edges`, the start of its options' entries in two new lists that run beside `actions`:
- `priors`: each option's prior, scaled to sum to 1;
- `links`: each option's child, or none while it is untried.

A guided vertex where one player chooses is expanded as soon as it is created:
- a move lists its actions, and one call to `evaluate` gives its value and priors;
- the search checks the priors (M3) and stores them, with every link empty.

The root of a guided search is expanded in the same way before the first simulation, and its value is not used. A joint pick where both choose lays out its tallies when first visited, as in Diogenes.

**Choosing at a guided vertex.** It has N visits and n options, and option i has prior Pᵢ and visits nᵢ. Its value qᵢ is its child's mean from the chooser's view, or the first-play value f while it is untried:

```
score(i) = qᵢ + c(N) · Pᵢ · √N / (1 + nᵢ),     c(N) = c_init + ln((N + c_base + 1) / c_base)
f = x                                            for Fixed(x)
f = v − r · √(Σ Pⱼ over the tried options j)     for Reduced(r), where v is the vertex's mean to the chooser
```

The highest score wins. Among equal scores the higher prior wins, then the lowest option (M2).
- If the winner is untried, the search creates its child, values it, and stops.
- Otherwise it continues into that child.

This is AlphaZero's formula, with only the first-play value added.

**Unchanged:** every path of `Untried`, which is Diogenes'. So are the backup, the regret matching+ of joint picks, the sampled version, `purify` and `draw`, and the accessors. `best` states its tie-break exactly: the most visited, then the best value to the chooser, then the lowest option. Diogenes creates children in option order, so this is exactly what `best` did before.

**Errors:** a new `SearchError::Priors`. `run` also clears the last simulation's path at the start of every run.

### 1.5 The window onto the tree

```rust
impl<G: Game> Search<G> {
    /// The vertices the last simulation passed through, the root first; the last is the one it created,
    /// if it created one. Empty before any simulation.
    pub fn path(&self) -> &[usize];
    /// The vertex `at`: its position, what decides there, its option at its parent, its visits and its
    /// value to the first player. None past the end.
    pub fn vertex(&self, at: usize) -> Option<View<'_, G::State>>;
    /// The vertex's children, in the order they were created.
    pub fn children(&self, at: usize) -> impl Iterator<Item = usize> + '_;
    /// Where one player chooses at `at`: each option as the search weighs it now, in option order, written
    /// into `out` after clearing it; and the option the next simulation through `at` takes. None, with `out`
    /// empty, for a vertex that is not yet expanded or where one player does not choose.
    pub fn weigh(&self, at: usize, out: &mut Vec<Weighed>) -> Option<u32>;
    /// Where both players choose at `at`: `player`'s current mix, with the even share blended in, as the
    /// next draw uses it (`current`), or its average mix, which is what is passed up. Empty elsewhere.
    pub fn mixes(&self, at: usize, player: Player, current: bool, out: &mut Vec<f64>);
}

pub struct View<'a, S> { pub state: &'a S, pub decides: Root, pub option: [u32; 2], pub visits: u32, pub value: f32 }

pub struct Weighed {
    pub prior: f64,           // 1/n under Untried
    pub visits: u32,
    pub value: Option<f64>,   // to the chooser: the child's mean, or None while untried
    pub bonus: f64,           // c(N) · P · √N / (1 + visits)
    pub score: f64,           // value, or the first-play value, plus bonus; +∞ for an untried option under Untried
    pub child: Option<usize>,
}
```

- Under `Untried`, `weigh` reports Diogenes' own arithmetic: bonus = (c(N) / n) · √N / (1 + visits). While an option is untried, the next is the first untried in order.
- `Root` also names what decides at any vertex.

## 2. phalanx-ai

### 2.1 The pretend network (`pretend.rs`)

```rust
/// The pretend network (spec 6.9): it stands in for Achilles' network until one is trained, only for
/// testing, and a trained network replaces it (the owner's call, 2026-09-27).
pub struct PretendNet { heuristic: Heuristic, temperature: f64, values: Vec<f64> }
impl PretendNet { pub const TEMPERATURE: f64 = 0.1; pub fn new(temperature: f64) -> PretendNet; }
impl Evaluator<Phalanx> for PretendNet { ... }
```

- **Its value** is `Heuristic`'s value as the search's evaluator: Diogenes' leaf value, a pending combat resolved first with the stand-in picks.
- **Its priors:**
  - for each option, take the position it reaches (`play` for an action, `play_joint` for a pick), and that position's value, to the chooser;
  - the weight is then `libm::exp((v − v_best) / τ)`, which is the same on every platform;
  - a refused option weighs NaN, which the search rejects (M3).
- It keeps its buffer, so once grown it allocates nothing.

### 2.2 Achilles (`achilles.rs`)

```rust
pub struct Achilles { game: Phalanx, net: PretendNet, search: Search<Phalanx>, rng: SplitMix64, mix: Vec<f64> }
impl Achilles {
    /// Achilles v0.0's settings (spec 6.9): AlphaZero's.
    pub fn settings() -> Settings;  // 800 simulations, c_init 1.25, c_base 19,652, Fixed(0.0), even share 0.1, tables to 64
    pub fn new(rules: Ruleset, seed: u64, settings: Settings) -> Achilles;
    pub const fn search(&self) -> &Search<Phalanx>;
}
impl Player for Achilles { ... }
```

- **`choose_action`:** a fresh search, and the most visited move.
- **`choose_assignment`:** where only this side chooses, the most visited pick. Where both choose, the average mix is purified at 5% and drawn from, as Diogenes does (M5).
- **The generator** is seeded once, and every decision continues its stream.
- **In the arena:** `achilles`, `achilles:sims=<n>` and `achilles:c=<c_init>`.

### 2.3 The walk-through (`bin/walkthrough.rs`)

```
cargo run --release -p phalanx-ai --bin walkthrough -- [--position PPN] [--trips 12] [--seed 1] > trace.json
```

It writes one JSON document with three runs from the position:
- Achilles v0.0 (AlphaZero's untried rule);
- Achilles with KataGo's rule, `Reduced(0.2)`;
- Diogenes v0.1.

Each run has its trips. For trip k, the search runs k − 1 simulations, then k, from the same seed (M4). The trip records:
- **each step of its path:**
  - the position in PPN;
  - who decides;
  - every option as the search weighed it before the trip, with its notation;
  - or, where both choose, the current and average mixes;
  - the option taken, and whether it was new;
- **the new position:** its value, and its strongest priors;
- **the backup:** each vertex's visits and value, before and after.

The trip builder is generic over the game, so the toys check it exactly. The JSON writer is written by hand: phalanx-ai adds no crate.

### 2.4 The page

`spec/explorations/achilles-walkthrough.html`, published as a private artifact. It is drawn from the walk-through's JSON, in the approved style:
- the board;
- the options at each step, with P, visits, Q, the bonus and the score;
- Achilles' trips and Diogenes' side by side, one trip at a time.

*As built:*
- **Published** at https://claude.ai/artifact/B1yU85t4rb7zfXTorn1JoX, from the traces of Q39 and START at 12 trips, seed 1. Rebuilt at d51ef45, the traces came out byte for byte the same.
- **`spec/explorations/achilles-data/build.js`** compacts the traces and writes them into the page. It keeps each step's eight strongest options in the search's own order: the higher score, then the stronger prior, then the first in the list. It stops unless that order puts the option taken first, the one the window predicted. It also checks each trip's root visits, and writes each trip's story in words.
- **Each step of a trip has its own board**, drawn as the game draws it:
  - a move as the game previews one;
  - picks as strike arrows;
  - the combat just before, with the game's crosses for the fallen and damage badges for the hurt;
  - at the root, the tiles where the moves tried so far end, shaded by their visits.
- **Diogenes' first trip has no options to show:** his root is expanded by the trip itself. The page says so, and names the move it takes.
- **The notes quote only the traces**, apart from one fact from a 60-trip run at Q39. The blind pick after `g5-f5:NW` has tried all four pairs by trip 15, and its regret matching first weighs them on trip 21. By trip 30, Athens' average mix puts 0.986 on f5 striking e5.

## 3. Tests and fixtures

### 3.1 The guided search on the toys (`phalanx-search/tests/guided.rs`)

`Hunches` is a test evaluator for `Explicit` toys. Its value is 0 everywhere. Its priors are a weight list per spot, or equal weights for a spot without a list. Every number below was worked out independently of the code, in a scratch script. The visits are exact, and the scores are checked to within 1e-12.

| # | Behaviour | Test |
|---|---|---|
| G1 | AlphaZero's rule | See the fixture after the table. |
| G2 | KataGo's rule | See the fixture after the table. |
| G3 | A one-sided pick | See the fixture after the table. |
| G4 | Picks where both choose are unchanged | PENNIES at 5,000 simulations, seed 1: guided with `Fixed(0)` and with `Reduced(0.2)`, the mixes, values and visits equal Diogenes' search bit for bit. |
| G5 | `Untried` asks for no priors | MINIMAX with hunches whose weights are all 0, which would be refused, under `Untried` at 100 simulations: the same visits and values as with `Zero`, bit for bit. |
| G6 | Bad priors are refused | Under `Fixed(0)`, each of these gives `Err(SearchError::Priors)`: a list too short, a negative weight, NaN, +∞, and all zeros at the root. All zeros at spot 2 fails on the first simulation, which creates spot 2. |
| G7 | Search overrules bad priors | MINIMAX with root weights [1, 1, 18], 90% on C, at 3,000 simulations: best B, value 0.25 ± 0.02, under both rules. MOVE_THEN_JOINT with root weights [8, 1, 1], on L, at 10,000: best R, value 0 ± 0.05. Nim from 7 with weights [8, 1, 1], on taking 1, at 5,000: takes 3, value above 0.8. |
| G8 | Budget, growth, determinism | Guided searches spend their budget exactly, hold at most one vertex a simulation plus the root, and give the same visits, values and mixes, bit for bit, from the same seed. |
| G9 | The default | `Settings::default().first_play == FirstPlay::Untried`. |

**G1, AlphaZero's rule.** MINIMAX under `Fixed(0)`. The root weights are [2, 5, 3], which scale to [0.2, 0.5, 0.3]. Spots 1 and 2 have [1, 1], and spot 3 [1, 1, 1]. The value is 0 everywhere. c(N)·√N for N = 0 to 5 is 0, 1.250101765633833, 1.767982824983839, 2.165416018021908, 2.500508789338519 and 2.795767567039794.
1. N = 0: every score is 0. The tie goes to the strongest prior, B, and spot 2 is created.
2. N = 1: A 0.250020353126767, B 0.312525441408458, C 0.375030529690150. C, and spot 3 is created.
3. N = 2: A 0.353596564996768, B 0.441995706245960, C 0.265197423747576. B.
   - At spot 2 (N = 1), both options are untried at 0.625050882816917. The tie goes to the lowest, and spot 6 (0.25) is created.
4. N = 3: A 0.433083203604382, B 0.485902669670318, C 0.324812402703286. B.
   - At spot 2 (N = 2): option 0 at 0.191995706245960, option 1 at 0.883991412491920. Option 1, and spot 7 (0.5) is created.
5. N = 4: A 0.500101757867704, B 0.562563598667315, C 0.375076318400778. B.
   - At spot 2: option 0 at 0.291354004505477, option 1 at 0.041354004505477. Option 0: spot 6 is over, and 0.25 is passed up with no new vertex.
6. N = 5: A 0.559153513407959, B 0.529576756703979, C 0.419365135055969. A, and spot 1 is created.

After the six trips:
- the root's children have visits A 1, B 4 and C 1;
- spot 2's children have 2 and 1;
- the root's value is 1/6, and B's 0.25.

**G2, KataGo's rule.** The same with `Reduced(0.2)`.
1. As G1: B.
2. N = 1: f = 0 − 0.2·√0.5 = −0.141421356237310. A 0.108598996889457, B 0.312525441408458, C 0.233609173452840. B.
   - At spot 2, f = 0 and there are two untried options. Option 0, and spot 6 is created.
3. N = 2: f = 0.125 − 0.141421356237310 = −0.016421356237310. A 0.337175208759458, B 0.419663804163973, C 0.513973491257842. C, and spot 3 is created.

So KataGo's rule looks deeper before it looks wider. After three trips:
- the root's children have visits A 0, B 2 and C 1;
- the root's value is 0.25/3.

**G3, a one-sided pick.** MOVE_THEN_JOINT's spot 2 as the root: `Joint([1, 2])`, where only Second chooses. Pick 0 leads to 0.25 and pick 1 to −0.25. The weights are [3, 1], under `Fixed(0)`.
1. Pick 0.
2. 0.218788162112687 against 0.312525441408458: pick 1.
3. 0.412993559368940 against 0.470997853122980: pick 1.
4. 0.562031006758215 against 0.430451334835159: pick 0.
5. 0.375127197334630 against 0.458375732444877: pick 1.

The visits are then [2, 3], and `root()` is `Pick(Second)`.

### 3.2 The window (`phalanx-search/tests/window.rs`)

| # | Behaviour | Test |
|---|---|---|
| W1 | `path` | Under `Untried`, MINIMAX with `Zero` at 4 simulations: [0, 1, 4]. Trip 4 goes into A, vertex 1, which creates spot 4, vertex 4. After 0 simulations: empty. G1 after 5: [0, 1, 3], through B (vertex 1) to spot 6 (vertex 3), with no new vertex. After 6: [0, 5]. |
| W2 | `vertex` | G1 after 6. Vertex 0: state 0, `Move(First)`, option [0, 0], 6 visits, value 1/6. Vertex 1: state 2, `Move(Second)`, option [1, 0], 4 visits, value 0.25. Vertex 3: state 6, `Over(0.25)`, option [0, 0], 2 visits, value 0.25. Vertex 6: None. |
| W3 | `children` | G1 after 6: the root's are [1, 2, 5], for B, C and A, in the order they were created. |
| W4 | `weigh`, guided | G1 after 2, at the root: priors [0.2, 0.5, 0.3], visits [0, 1, 1], values [None, 0, 0], bonuses 0.353596564996768, 0.441995706245960 and 0.265197423747576, the scores the same, and next Some(1): trip 3's B. At a Pair, or past the end, it gives None and writes nothing. |
| W5 | `weigh`, Diogenes' rule | MINIMAX with `Zero` after 4. Priors 1/3 each, visits [2, 1, 1], values [0.5, 0, 0]. Bonus = (c(4)/3)·√4/(1 + visits), where c(4)/3·√4 = 0.8335029297795065: 0.27783430992650215 and 0.41675146488975323 twice. Scores 0.7778343099265022, then 0.41675146488975323 twice. Next Some(0). After 1: visits [1, 0, 0], scores [finite, +∞, +∞], next Some(1), the next untried in order. |
| W6 | The window agrees with the search | For MINIMAX, MOVE_THEN_JOINT (with and without hunches) and focus-or-split, under all three rules, for k = 1 to 30: at every step of trip k where one player chooses, `weigh`'s next after k − 1 simulations is the option trip k took. Every trip checks at least one step, except Diogenes' first, whose root lists its options on that trip. *Changed during the build:* heavy pennies has only picks where both choose, so it checked nothing. |
| W7 | `mixes` | Heavy pennies with `Half` after 6, at the root: the average mixes are (5/6, 1/6) and (1/6, 5/6), as T18. The current mixes are what `draw_picks` would draw from. At a vertex where one player moves: empty. |

### 3.3 The pretend network (`phalanx-ai`, in `pretend.rs`)

| # | Behaviour | Test |
|---|---|---|
| N1 | Its value is Diogenes' leaf value | Q39 −0.50155765, START 0.0, and `A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1` −0.12727273 (design-diogenes 3.2). |
| N2 | A pick's priors | `A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1`, where only Athens chooses: e4 strikes e5 (option 0) or f5 (option 1). |
| N3 | A move's priors | At Q39, each weight is `exp((v − v_best) / 0.1)`, over the heuristic values of the 98 positions reached, to Athens. This is checked against those values computed directly, to 1e-12. The strongest prior is the move that reaches the best value. |
| N4 | The chooser's view | `S M 8 0-0 AHe5S2 SHe6N4`, Sparta to move. The moves that kill e5 through its rear win at once (−0.9992 to Athens), so to Sparta they weigh exactly 1. Every other move weighs less. |
| N5 | No allocation | Once grown, `evaluate` allocates nothing. The allocation guard runs it. |

**N2 in detail:**
- **Option 1** kills f5 through its side. It leaves `S M 6 0-0 AHe4N4 SHe5N4`, worth −0.1272727 to Athens.
- **Option 0** hits e5's rear for 2, and f5 lives. It leaves `S M 6 0-0 AHe4N4 SHe5N2 SHf5SE1`. By hand, Athens' score is −30.1 and Sparta's 28.9, with no hold, since e4 contests e5. So the value is softsign(−29.5/24) = −0.5514018691588785.
- **The weights** are then [exp(−4.241291418861512), 1] = [0.014388997616309037, 1.0], and the priors 0.014185 and 0.985815.

### 3.4 Achilles (`phalanx-ai/tests/achilles.rs`)

| # | Behaviour | Test |
|---|---|---|
| A1 | His settings | `Achilles::settings()` is 800 simulations, c_init 1.25, c_base 19,652, `Fixed(0.0)`, even share 0.1, tables to 64. |
| A2 | A won game is finished | `A M 7 0-0 AHe6N4 SHe5S2`: one of `e6:SE`, `e6:S` and `e6-f6:S`, the three moves that kill e5 for the win. |
| A3 | The first trip goes to the favourite | At Q39, one simulation. The root's only child is the move with the pretend network's strongest prior. |
| A4 | Where both sides choose, each kills | Design-diogenes P6, `A C 5 0-0 AHe3N4 AHd6S1 AHe6N4 SHe4S4 SHf4N1 SHe7S4`, at 10,000 simulations: each kill holds at least 98% of its side's average mix, and the picks are `A: e3>f4` and `S: e7>d6`. *Changed during the build:* at 2,000 simulations, as planned, Sparta's kill held only 0.75 of its mix (see the known limits). *Changed while pinning Diogenes:* the one-sided pick first planned here, `A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1`, has no answer worked out by hand. At 3,000 simulations Diogenes wounds e5, the centre's holder, rather than kill f5. |
| A5 | Legality | On positions from random games, at 32 simulations: his actions are legal, and his picks pass `validate_assignment`. |
| A6 | Determinism | The same seed gives the same choices. |
| A7 | No allocation | A second search from the same position allocates nothing. It runs at Q39, and after `g5-g6:NW`. |
| A8 | The arena | `achilles`, `achilles:sims=<n>` and `achilles:c=<c>` parse. Bad settings are refused, as for Diogenes. |
| A9 | Against random play (release only) | 5 pairs at 200 simulations against the uniform player: at least 9 of 10. |

### 3.5 The walk-through (`bin/walkthrough.rs`)

| # | Behaviour | Test |
|---|---|---|
| T1 | The trips on a toy | MINIMAX under G1's hunches, six trips: each trip's path, the options weighed, the option taken, the new vertex and its value, and the backup, exactly as in G1. |
| T2 | Q39 | 3 trips of each run. Achilles' first trip goes to his strongest prior, `g5-f5:NW`, and Diogenes' first to the root's first option, `b3:NE`. The document starts `{"position":` and holds exactly 9 trips, and its braces and brackets pair up outside strings. *Changed during the build:* the first real traces failed to parse, since each trip's `end` object was never closed. The shape check, which needs no parser, now catches that, and Python's JSON parser reads the traces. |
| T3 | The command line | Its options, their defaults and its refusals, as the arena's are tested. |

## 4. Speed

- **Achilles' search:**
  - benchmarked from START and from Q39, at 100 simulations, in simulations per second;
  - recorded in BENCHMARKS.md with the cost of one pretend-network call.
- **Diogenes' search:** measured before and after, in instructions retired (the method of BENCHMARKS.md). It must not slow down: his path gains only the choice of `first_play`.

*As built* (BENCHMARKS.md has the numbers):
- **Achilles' search** runs 3,200 simulations a second from START and 10,100 at Q39, under load. Nearly every simulation costs one call of the pretend network: 288 µs at START and 338 µs at Q39.
- **Diogenes' results are bit for bit the same,** but his simulations take 0.9% more instructions: medians of 15,380 before and 15,526 after.
  - The cost comes from the shared search's new branches and its larger vertex.
  - Giving guided search a step of its own, which leaves Diogenes' `step` exactly as it was, and reading the flag once a simulation each moved the count by no more than its noise.
  - The step of its own was kept.
- **Line coverage** after S7: phalanx-search 98.95% and phalanx-ai 96.55%. After Diogenes' build they were 98.98% and 96.40%.

## 5. Slices

Each slice is strict TDD:
1. I write the tests first and watch them fail against a stub that compiles.
2. I implement until they pass.
3. I run the gate, `tools/check.sh`, on its own with its exit code checked.
4. I make one commit per green slice on `achilles`.

Builds run at low priority, with two jobs.

| # | Slice |
|---|---|
| S0 | This document and spec v2.5 |
| S1 | Diogenes pinned (1.1): green on the code as it is |
| S2 | The guided search (1.2–1.4; G1–G9), with the pins unchanged |
| S3 | The window (1.5; W1–W7) |
| S4 | The pretend network (2.1; N1–N5), with its temperature measured |
| S5 | Achilles v0.0 and `achilles` in the arena (2.2; A1–A9) |
| S6 | The walk-through (2.3; T1–T3), and the traces of Q39 and START |
| S7 | Benchmarks, BENCHMARKS.md, the README and coverage |
| S8 | The page (2.4), for the owner |

The owner signs off before any pull request.
