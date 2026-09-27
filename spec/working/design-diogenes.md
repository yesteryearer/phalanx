# Diogenes v0.1: the first search player

Diogenes v0.1 is Phalanx's first search player: Monte Carlo tree search with no network and no priors. The spec (`spec/phalanx-v1.md`, v2.4: sections 6.3, 6.7, 6.8, 11 and 12) remains the source of truth. This document holds the detailed design, the fixtures and the test-first slices. The plumbing it builds on is in `design-search.md`.

**Who writes it.** On 2026-09-26 the owner planned to write the search with Claude alongside. On 2026-09-27, after the design session below, the owner changed that: "You do everything. TDD. Make sure everything is absolutely tight." Claude writes all of it, test-first. The owner signs off on this document and on the acceptance result before the pull request.

`Q39` is the spec 3.9 position:

```
Q39   A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3
```

## 0. Decisions

The owner decided these in one session on 2026-09-27, item by item, each with its full list of options. The explainer page for that session is https://claude.ai/artifact/YbbYAatJgCxdipkq87s6PA.

| # | Decision | The owner's words |
|---|---|---|
| D1 | **The leaf value** is section 7's evaluation, made zero-sum and squashed by softsign (C5), with a first guess at a pending combat: it is resolved with the stand-in picks, then valued. Strategy tweaks come later: a playout rival, fitted weights, new terms, a value network. | "Fine, note that we'll tweak strategies later. Let's just get it working first." |
| D2 | **Holding the centre enters the leaf value:** ±12.5 score points, half a point, when a side holds the centre by the scoring rule (spec 3.8). Only the search's leaf value changes. Section 7's evaluation and the one-move player stay as they are. | "I do want you to bake some of the contested and uncontested center into the leaf value. Just as a start, doesn't have to be tuned. Just keep it sensible." Then: "Sounds good." |
| D3 | **Moves use PUCT,** with equal priors. Untried options come first, so every option gets one visit before any gets a second. The move played is the most visited. | "Fine, PUCT, next." |
| D4 | **PUCT's exploration grows with visits,** by AlphaZero's schedule, `c(N) = c_init + ln((N + c_base + 1) / c_base)`. The owner gave up bit-identical results across platforms for it. The same seed still gives the same search on the same machine. | "I don't care about hard determinism, do the logarithm for c." |
| D5 | **Joint picks where both sides choose use regret matching+, in the table version.** Every combination is tried once first. After that, each visit plays one round of regret matching+ on the table of the children's current values, then refines one entry: each side draws from its current mix, with a share of even picks. Joint picks where one side chooses are ordinary decisions for that side, searched by PUCT. | "Sure, the table version." Regret matching+ and the two new toys: "Sounds good." |
| D6 | **A joint pick passes up the table's value under the average mixes,** not the raw value of each visit. So the share of even picks never drags its value toward the average of all combinations. | "Yeah pass up the tables value under the current mixes instead." |
| D7 | **Quicker wins count a little more.** A finished game is worth `1 − turn / 10,000` to its winner and the negation to the loser, and a draw 0. The latest possible win, at turn 120, is still worth 0.988, more than any heuristic guess. | "Quicker wins should be favoured a little." |
| D8 | **Toys where damage persists:** the duel, heavy pennies, and focus-or-split (1.4). The owner doubted that rock-paper-scissors alone "holds up to a damage system that persist health". | "Sounds good." |
| D9 | **I write everything,** test-first. | "You do everything. TDD. Make sure everything is absolutely tight." |

**My calls,** which the owner accepted with "Go for it":

| # | Call | Why |
|---|---|---|
| M1 | Joint picks with more than 64 combinations use the **sampled version** of regret matching (Lanctot et al. 2013). It needs no full table, so a huge table cannot swallow the budget. The largest table seen is 32 combinations, in 40 one-move self-play games, and 16 in 1,000 random games. | The table version tries every combination first. The rules allow 2^k options a side. |
| M2 | Diogenes' own pick at a joint pick where both choose is drawn from its average mix **after dropping options under 5%**. If none reaches 5%, it keeps the most likely one. | Early rounds leave a little weight on every option, so a raw draw would occasionally play a bad pick. Real mixes, such as heavy pennies' 5/13, are untouched. |
| M3 | The share of even picks is **10%**. Regret matching+'s average weighs round t by t, as CFR+ does. The share is left out of the average. | The share only decides which entries get refined, since D6 keeps it out of the value. Linear weights make early rounds fade faster. |
| M4 | A tree, not a graph: a position reached by two move orders is searched twice. A fresh tree for each decision, on one thread. | Transposition tables, tree reuse and threads are later speedups. |
| M5 | Ties go to the lowest option: the first move in the adapter's list, which is in index order. *Changed during the build:* among equally visited moves, the move played is the one with the best value to the chooser, and only then the lowest. | Exact side symmetry would also need the joint picks' draws split by side. The arena's side-swapped pairs show any bias. The change: at 200 simulations most moves share one or two visits, and "the lowest among equals" then played the first move listed. Diogenes scored 0.30 against random play (1 win, 4 draws, 5 losses over 5 pairs), and 10 of 10 at 1,000 and 3,000 simulations. |
| M6 | The search trusts the game's contract. An action or pick it offered but then refused, a move with no actions, or a joint pick with no option for a side stops the search with an error. It never panics. | Spec 11.4. |
| M7 | Priors are equal: `P = 1 / options`. v0.1 has no priors seam in the code. When one-move scores or a network supply priors, the evaluator gains a method for them. | No speculative abstraction (spec 11.3). |

**Known limits of v0.1,** named so that nobody mistakes them for choices:
- The leaf value does not know whose move it is. A position where the side to move can strike at once is valued as if nothing will happen, unless the tree looks further.
- It does not know the clock: points weigh the same at turn 20 and at turn 118.
- Softsign flattens big leads.
- Where two picks differ by a point of damage, the search cannot tell them apart at these budgets. Each child's estimate follows how deeply it has been searched, and the pick the early draws favour is searched deeper. At Q39 after `g5-g6:NW`, whose picks are a point of damage apart, the seed decided which of Athens' picks got the larger share at 10,000 simulations. At 50,000, Sparta's better pick still had only 60%. The picks are then nearly equal in worth, so little is lost.
- Diogenes' moves are deterministic, so two Diogenes games differ only where both sides pick blind. Variety in the arena comes from the opponent. A temperature for self-play training is later.

## 1. phalanx-search: the search

It keeps the crate's rules: no dependencies, no unsafe code, documentation on every public item, and no `unwrap`, `expect`, `panic`, `todo`, `unimplemented` or `unreachable`. The only transcendental functions are `f64::ln` and `f64::sqrt`, from std (D4).

### 1.1 The interface

```rust
/// A search's settings.
pub struct Settings {
    pub simulations: u32,   // the budget: simulations per search
    pub c_init: f64,        // PUCT's exploration at few visits: 1.25, AlphaZero's
    pub c_base: f64,        // how slowly it grows: 19,652, AlphaZero's
    pub even_share: f64,    // the share of even picks where both sides pick: 0.1 (M3)
    pub table_limit: u32,   // joint picks with more combinations use the sampled version: 64 (M1)
}

/// A guess at the value of a position the search cannot see past (D1).
pub trait Evaluator<G: Game> {
    /// The first player's value of `s`, which is not over, between −1 and 1.
    fn value(&mut self, game: &G, s: &G::State) -> f32;
}

/// Why a search stopped: the game broke its contract (M6).
pub enum SearchError { NoActions, NoOptions, Refused }

/// What decides at the root.
pub enum Root { Over(f32), Move(Player), Pick(Player), Pair([u32; 2]) }

pub struct Search<G: Game> { /* the tree and its buffers, kept between runs */ }

impl<G: Game> Search<G> {
    pub fn new(settings: Settings) -> Search<G>;
    pub fn run<E: Evaluator<G>>(&mut self, game: &G, root: &G::State, eval: &mut E, rng: &mut SplitMix64)
        -> Result<(), SearchError>;
    pub fn root(&self) -> Option<Root>;              // None before the first run
    pub fn simulations(&self) -> u32;                // spent by the last run
    pub fn nodes(&self) -> usize;                    // the tree's size
    pub fn value(&self) -> f32;                      // the root's value to the first player
    pub fn visits(&self, option: u32) -> u32;        // the root's child for `option`
    pub fn child_value(&self, option: u32) -> Option<f32>;
    pub fn best(&self) -> Option<u32>;               // Move and Pick roots: the most visited option (M5)
    pub fn action(&self, option: u32) -> Option<G::Action>; // Move roots
    pub fn mix(&self, player: Player, out: &mut Vec<f64>);  // Pair roots: the average mix
}

pub fn purify(mix: &mut [f64], threshold: f64);      // M2
pub fn draw(mix: &[f64], u: f64) -> usize;           // an index drawn from a mix by u in [0, 1)
```

A search keeps its buffers between runs, so once they have grown, a run allocates nothing.

### 1.2 The tree

- **Nodes live in one flat list, linked by index.** Each holds its position, what decides there, its visits, the total of the values passed up through it (the first player's view, in f64), its first child and next sibling, how many children it has, and its own option at its parent.
- **What decides at a node** comes from `node` when the node is created:
  - `Over(p)`;
  - `Move(player)`: options are the actions, listed when the node is first expanded;
  - `Pick(player, n)`: a joint pick where only `player` chooses, among n options; the other side's pick is 0. A joint pick with one option each is `Pick(First, 1)`;
  - `Pair([n0, n1])`: both choose, with n0 and n1 at least 2.
- **Visits** count the simulations that passed through a node, the one that created it included. The root is never valued, so its visits are the simulations run.
- **Growth:** each simulation adds at most one node, so a tree never holds more than `simulations + 1` nodes. A position is 136 bytes, and a node is under 200 bytes.
- **Options are created in order.** Option k's child is the k-th created, for moves, one-sided picks and the table version alike. In the sampled version, children are created in the order the draws reach them.

### 1.3 One simulation

Descend from the root. At each node:
1. **`Over(p)`:** the value is p. Stop.
2. **Not expanded yet:** list the actions (a move), or set up the tallies (both sides pick).
3. **`Move` or `Pick`:**
   - if an option has no child yet, create the child for the next option, value it, and stop;
   - otherwise take the child with the best PUCT score and continue.
4. **`Pair`:**
   - **the table version** (at most `table_limit` combinations): while a combination has no child, create the child for the next one, row by row, value it, and stop. Otherwise each side draws from its current mix, with the even share mixed in, Athens first. Continue into that combination's child;
   - **the sampled version:** each side draws the same way. If that combination has no child yet, create it, value it and stop; otherwise continue.

**Valuing a new node:** a finished game's payoff, or else the evaluator's value.

**PUCT** at a node with N visits and n options, where child i has visits nᵢ and value qᵢ, taken from the chooser's view (negated for the second player):

```
score(i) = qᵢ + c(N) · (1/n) · √N / (1 + nᵢ),    c(N) = c_init + ln((N + c_base + 1) / c_base)
```

The highest score wins, and the lowest option among equals (M5).

**Passing values up,** from the new node or the finished game to the root:
- the new node, whatever decides there, adds one visit and its own value. A new `Pair` has no tallies until the walk first goes through it, so it plays no round. *Found in review during the build:* a new `Pair` played a round on tallies it did not have yet. It passed up 0 in place of its guess, and wrote the round into the first table laid out. T18 pins the fix;
- a `Move` or `Pick` node adds one visit and the value, and passes the value on;
- a `Pair` node adds one visit, then:
  - **in the untried phase**, adds the new child's value and passes it on;
  - **in the table version** (D5, D6, M3):
    - it plays one round of regret matching+ on the table Q of its children's current values (the first player's view), using the current mixes σ₀ and σ₁, which are the positive tallies normalised, or even when none is positive:
      ```
      u₀[a] = Σ_b σ₁[b] Q[a][b]      u₁[b] = Σ_a σ₀[a] Q[a][b]      v = Σ_a σ₀[a] u₀[a]
      R₀[a] ← max(0, R₀[a] + u₀[a] − v)        R₁[b] ← max(0, R₁[b] + v − u₁[b])
      t ← t + 1;   A₀ += t·σ₀;   A₁ += t·σ₁
      ```
    - then it adds and passes on the table's value under the average mixes, `Σ_a Σ_b Ā₀[a] Ā₁[b] Q[a][b]`;
  - **in the sampled version:** with the draws a and b, their chances p₀ and p₁ (the even share included), and the value v that came up, it scales the reward into 0…1, r = (v + 1)/2. For every option a′ of the first player it adds `(a′ = a ? r/p₀ : 0) − r` to that option's regret, and likewise for the second player with 1 − r. Regrets are not floored here, as in the published version. The average adds the current mix with weight 1. It adds v to its own total, then passes up its own mean, as Lisý et al.'s SM-MCTS-A does. *Changed during the build:* passing up v itself left heavy pennies' values swinging from 0.06 to 0.24 with the seed, even at 1,000,000 simulations. Passing up the mean put every seed within 0.01 of 7/39 at 200,000.

### 1.4 Toy games with persistent damage (D8)

Each toy's answers are worked out by hand and checked by its own tests, by exact backward induction over the positions it can reach.

**`Duel`.** Each side has two soldiers, of health 2 and 1.
- **A round:** both sides pick blind which living enemy soldier to strike. It takes 1 damage for each living soldier of the side striking it. Damage stays.
- **The end:** a side with no soldiers left loses (±1), and if both fall together it is a draw (0).
- **Options:** a side's options are the enemy's living soldiers, in order. So the start is `Joint([2, 2])`, and one living enemy makes the count 1.
- **The answer:** every first round costs each side one soldier, since both strike with 2. So a count of living soldiers ties all four combinations. Only what follows separates them:

  | Athens' target | Sparta's target: its health-2 soldier | its health-1 soldier |
  |---|---|---|
  | Sparta's health-2 soldier | health 1 against health 1: both fall, 0 | health 2 against 1: Athens wins, +1 |
  | Sparta's health-1 soldier | health 1 against 2: Sparta wins, −1 | health 2 against 2: both fall in round 3, 0 |

  Both sides hit the stronger soldier, and the value is 0: a saddle point, as in Phalanx.

**`HeavyPennies`.** Pennies with health 2 each.
- **A round:** both pick heads or tails blind. Both heads costs the second player 2 health, both tails costs it 1, and a mismatch costs the first player 1.
- **The end:** a player at 0 loses.
- **The answer:** every position needs a mix, and the mix changes with the damage:

  | Health (first, second) | Value | Both play heads |
  |---|---|---|
  | 2, 2 | 7/39 | 5/13 |
  | 1, 2 | −1/3 | 1/3 |
  | 2, 1 | 1/2 | 1/2 |
  | 1, 1 | 0 | 1/2 |

  For example, at 2, 2 the table is [[1, V(1,2)], [V(1,2), V(2,1)]] = [[1, −1/3], [−1/3, 1/2]]. Its value is (ad − bc)/(a + d − b − c) = (1/2 − 1/9)/(13/6) = 7/39, and heads' share is (d − c)/(13/6) = 5/13.

**`FocusOrSplit`.** The first player's two soldiers each have health 3 and attack 1. The second player's X has health 2 and attack 2, and Y has health 1 and attack 1.
- **A round:** each of the first player's living soldiers picks a living enemy to strike. Bit j of the option is the j-th living soldier's target, with 0 for the first living enemy. With one living enemy there is 1 option. The second player's soldiers always strike the first player's first living soldier, so it never chooses.
- **The end:** as in the duel.
- **The answer:** round 1 costs the first player its first soldier (3 damage) in every case. Its options:
  - 0, both at X: X falls, and a health-3 soldier then beats Y (health 1): +1;
  - 1 and 2, split: Y falls and X drops to 1, then beats X: +1;
  - 3, both at Y: Y falls and X is untouched at 2. Then both fall in round 3: 0.

  Options 0 to 2 win and 3 only draws. A count of living soldiers ties all four after round 1.

### 1.5 The toys' tests of the search

These are the red tests of the search slices. The known answers are exact. The search's estimates are checked within a stated tolerance at a fixed budget and seed, which is the honest fallback for a converging estimate. Structural facts are checked exactly.

| # | Behaviour | Test |
|---|---|---|
| T1 | A finished root | MINIMAX's spot 4 (`Over(1.0)`): no simulation, value 1.0, no best option, `Root::Over(1.0)`. |
| T2 | The budget | Nim from 7, 100 simulations: `simulations() == 100`, and the root's children's visits sum to 100. Budget 0: no children. |
| T3 | Untried first | MINIMAX, 3 simulations: visits 1, 1, 1. With 4, one option has 2. Pennies, 4 simulations: every combination 1. |
| T4 | Growth | After every search in this table, `nodes() ≤ simulations() + 1`. |
| T5 | Determinism | Two searches from the same seed report the same visits, values and mixes, bit for bit. |
| T6 | Minimax, not averages | MINIMAX, 3,000 simulations: best B (1), value 0.25 ± 0.02. |
| T7 | Nim | `take = 3`, the evaluator 0 everywhere, 5,000 simulations: from 5, 6 and 7 stones the best move takes 1, 2 and 3, and the value exceeds 0.8. From 8 stones the value is below −0.8. |
| T8 | Mixing | Pennies, 5,000 simulations: both mixes ½ ± 0.03, value 0 ± 0.03. Biased rock-paper-scissors, 20,000 simulations: both mixes (¼, ½, ¼) ± 0.03, value 0 ± 0.03. |
| T9 | A move over joint picks | MOVE_THEN_JOINT, 10,000 simulations: best R (2), value 0 ± 0.05. |
| T10 | The table's value passes up (D6) | A toy where the first player takes a sure 7/16, or a joint pick [[½, ½], [−1, −1]] worth ½. The raw average under a 10% even share would be about 0.425, below 7/16, but the pick's value is ½. With 5,000 simulations: best is the pick (1), and its value is ½ ± 0.02. |
| T11 | The duel | The evaluator counts living soldiers ((mine − theirs)/2), so the first round ties. 5,000 simulations: both mixes put more than 0.9 on option 0, and the value is 0 ± 0.05. |
| T12 | Heavy pennies | From (2, 2), 20,000 simulations: both heads shares 5/13 ± 0.03, value 7/39 ± 0.03. From (1, 2): heads 1/3 ± 0.03, value −1/3 ± 0.03. |
| T13 | Focus or split | Living soldiers counted, 5,000 simulations: best is 0, 1 or 2; option 3 gets under 10% of the visits; the value exceeds 0.9. |
| T14 | The sampled version | `table_limit = 0`: pennies, biased rock-paper-scissors, the duel and heavy pennies again, at 200,000 simulations with tolerance 0.05. Its estimates are noisy, and it settles on the equilibrium of the game with the even picks mixed in, which for biased rock-paper-scissors is (0.241, 0.519, 0.241), 0.02 from the answer. At 50,000 simulations, scissors still read 0.1998. |
| T15 | A broken game | A game whose move lists no actions: `Err(NoActions)`. One that refuses what it offers: `Err(Refused)`. A joint pick with a count of 0: `Err(NoOptions)`. |
| T16 | `purify` and `draw` | [0.97, 0.02, 0.01] becomes [1, 0, 0]. [0.5, 0.3, 0.2] is unchanged. 32 options of 1/32 keep only the first. `draw` takes the first index whose running sum passes u, and falls back to the last with any weight. |
| T17 | Equal visits | Three finished games worth 1/8, 1/2 and 1/4, three simulations: the first player plays the 1/2 and the second the −1/4 of its own toy, not the first in the list. |
| T18 | A new joint pick keeps its guess | Heavy pennies with a guess of ½ everywhere. After 4 simulations the children are worth exactly [1, ½, ½, ½] and the root ⅝. After 6 the mixes are exactly (5/6, 1/6) and (1/6, 5/6), whichever children the draws refine: the first round, from even mixes, leaves heads ahead for the first player and tails for the second whatever it refined, and the second round plays those at weight 2. |

## 2. phalanx-core

`Ruleset::holds_centre(&State, Side) -> bool` becomes public (spec 6.3), so that scoring and the leaf value share one definition of holding. The test that every neighbour of the centre contests it moves to the public method.

## 3. phalanx-ai

### 3.1 Payoffs (D7)

`payoff` takes the finished position and gives `(1 − turn / 10,000)` for Athens' win, its negation for Sparta's, and 0 for a draw, in f64 rounded to f32. The adapter's `Over`, both playouts and the heuristic's finished games use it. The fixtures:

| Finished game | Payoff (f32) |
|---|---|
| `A E 7 0-0 AHe6S4 = A annihilation` | 0.9993 |
| `S E 8 0-0 SHe6S4 = S annihilation` | −0.9992 |
| `A E 21 5-0 AHa2N4 AHe5N4 SHh8S4 SHi8SW4 = A centre` | 0.9979 |
| a win at the round limit, turn 120 | 0.988 |
| `S E 120 1-1 AHa2N4 SHi9SW4 = D round-limit` | 0.0 |

The arena's tallies count wins, draws and losses from the outcome, so they are unchanged.

### 3.2 The leaf value (D1, D2)

- **`Heuristic::value(rules, s)`:** `softsign(((score(s, A) − score(s, S)) / 2 + hold) / 24)`, where hold is +12.5 while Athens holds the centre, −12.5 while Sparta holds it, and 0 otherwise. The fixtures (f32):
  - the start, 0.0, unchanged;
  - Q39, −0.50155765, unchanged: e5 is contested;
  - `A M 11 0-0 AHe5N4 SHi9S4`, **0.5051546**. By hand: Athens' score is 8 (centre) + 4 (distance) − 2.4 (nearest) = 9.6, and Sparta's is −8 − 4 − 2.4 = −14.4. Half the difference is 12, plus 12.5 is 24.5, over 24 is 1.0208333, and softsign gives 0.5051546. Without the hold it would be 0.33333334;
  - the concave pair `A M 1 0-0 AHe5NE4 AHf5NW4 SHe9S4`, **0.6889177**: (40.65 + 12.5)/24, where it was 0.6287703;
  - finished games give their payoff (3.1).
- **`Heuristic` as the search's evaluator:** at a position whose combat is pending, it resolves the combat with both sides' stand-in picks, then values the result. Anywhere else it is `Heuristic::value`. The fixture: `A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1`. Athens' e4 kills f5, which leaves `S M 6 0-0 AHe4N4 SHe5N4`, with e5 contested by e4:
  - Athens' score is 1.5 (exposure 1 to 2) − 8 (centre) + 4 (adjacent) − 1 (distance) − 0.6 = −4.1;
  - Sparta's is −1.5 + 8 − 4 + 1 − 0.6 = 2.9;
  - so the value is softsign(−7/2/24) = **−0.12727273**.

### 3.3 Diogenes (`diogenes.rs`)

```rust
pub struct Diogenes { /* the game, the heuristic, a search, its generator, a scratch mix */ }
impl Diogenes { pub fn new(rules: Ruleset, seed: u64, settings: Settings) -> Diogenes; }
impl Player for Diogenes { ... }
```

- **`choose_action`:** None outside phase M. Otherwise it searches, and plays the most visited move.
- **`choose_assignment(s, side)`:** no picks outside phase C, or when the side has no chooser. Otherwise it searches from s:
  - where only this side chooses, it plays the most visited option;
  - where both choose, it purifies its average mix at 5% and draws with its generator (M2).
  
  The option becomes picks through `Phalanx::assignment(s, side, option)`, which `play_joint` also uses.
- **The generator** is seeded once, and every decision continues its stream, so a seed gives one game.
- **The default budget** is the acceptance sweep's choice (section 5): 3,000 simulations, at c_init 1.25.

### 3.4 Tests

| # | Behaviour | Test |
|---|---|---|
| P1 | Payoffs | The fixtures of 3.1, through the adapter's `node`, `Phalanx::playout` and the heuristic. |
| P2 | The hold | The fixtures of 3.2. The law tests' plain computation adds the hold, and flipping a position still negates its value exactly. |
| P3 | The first guess | The fixture of 3.2, and at Q39 after `g5-f5:NW` the value equals `Heuristic::value` after the stand-in picks. |
| P4 | Assignments from options | `Phalanx::assignment` gives the picks of every B3 fixture, and `None` for an option past the count. |
| P5 | A won game is finished | In `A M 7 0-0 AHe6N4 SHe5S2`, three moves win at once (A6): Diogenes plays one of them. |
| P6 | The joint pick | `A C 5 0-0 AHe3N4 AHd6S1 AHe6N4 SHe4S4 SHf4N1 SHe7S4`, 2,000 simulations. Athens' e3 kills f4 through its rear (`A: e3>f4`, option 1) rather than hit e4's front for 0. Sparta's e7, the same choice turned half round, kills d6 (`S: e7>d6`). At the leaves each kill is worth 0.48 more against either reply. Over 10 seeds, from 1,000 simulations on, each kill keeps at least 99.4% of its side's mix. *Changed during the build:* the first fixture, Q39 after `g5-g6:NW`, has picks a point of damage apart. It passed only while the bug of 1.3 played stray rounds on its table. Without them, its estimates followed how deeply each pick had been searched (see the known limits). |
| P7 | Legality | On random positions, 64 simulations: its action is legal and its picks pass `validate_assignment`. |
| P8 | Determinism | The same seed gives the same choices. |
| P9 | The arena | `diogenes` and `diogenes:sims=<n>:c=<c_init>` parse, and bad ones are refused. |
| P10 | No allocation | A second search from the same position allocates nothing. |
| P11 | Against random play (release only) | 5 pairs at 1,000 simulations against the uniform player, through the arena: at least 9 of 10. The budget is above any position's number of moves, 281 at most in 1,000 random games, so every move at the root gets a visit. *Changed during the build:* the budget was 200 simulations, below the start's 221 moves. There, before M5's change, Diogenes scored 0.30. With the fixes it wins 10 of 10 at 200 as well. |

## 4. Speed

- The benchmarks gain Diogenes' search from the start and from Q39, at 1,000 simulations: simulations per second.
- They are recorded in BENCHMARKS.md with the acceptance run.

## 5. Acceptance

- **The bar:** Diogenes against the one-move player, 100 pairs from seed 1, with the whole 95% interval of its score above 0.5.
- **The budget and c_init** are chosen by a small sweep before the run. Each sweep point is 20 pairs; the budgets are 1,000, 3,000 and 10,000 simulations, and c_init is 0.5, 1.25 or 3.
- **The run** happens on this machine on demand: two threads, low priority, and only while no game is running. CI runs only P11 and the benchmark smoke run.
- **The record:** the result and the chosen settings go into BENCHMARKS.md, and fix `Settings::default()`.
- **Sign-off:** the owner signs off the result before the pull request.
- **The result** (2026-09-27; BENCHMARKS.md has it in full):
  - The sweep ran from seed 1001, so that none of its games is one of the run's. The choice went to the best score, then the smaller budget, then the c_init nearest 1.25. It chose 3,000 simulations at c_init 1.25, the smallest budget to win all 40 of its games.
  - The run: 188 wins, 0 draws and 12 losses, a score of 0.940 ± 0.033. The whole interval, 0.907 to 0.973, is above ½.
  - A game was running on the machine throughout, with the owner's go ("Build now, low priority"). The results do not depend on the load, since the budget is counted in simulations. Only the timings do.

## 6. Slices

Each slice is strict TDD. I write the tests first and watch them fail against a stub that compiles. I implement until they pass. Then I run the gate, `tools/check.sh`, on its own with its exit code checked, and make one commit per green slice on `diogenes-v0.1`.

| # | Slice |
|---|---|
| S0 | This document and spec v2.4 |
| S1 | `Ruleset::holds_centre` public |
| S2 | Payoffs with quicker wins, and the hold in the leaf value (P1, P2) |
| S3 | The three toys and their answers (1.4) |
| S4 | The search: its interface, the tree, PUCT, both versions of regret matching, `purify` and `draw` (T1–T18) |
| S5 | The evaluator's first guess, assignments from options (P3, P4) |
| S6 | Diogenes (P5–P8, P10, P11) |
| S7 | The arena's `diogenes`, the benchmarks, README and CI (P9) |
| S8 | The sweep, the acceptance run, BENCHMARKS.md; then the owner's sign-off |

*Changed during the build:* the search was planned as three slices: the tree and PUCT, the table version, and the sampled version. All three live in one file, and one back-up serves them all, so they are one slice.
