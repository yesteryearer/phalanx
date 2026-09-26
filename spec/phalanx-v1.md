# Phalanx v1: specification

| | |
|---|---|
| **Status** | Approved for implementation (v1.3). The owner approved v1.0 on 2026-09-25 ("Do it. Implement."). v1.1 adds the amendments from implementation planning, v1.2 the owner's changes during the build (side steps and the move-history tree), and v1.3 the owner's calls at the milestone 2 visual checkpoint. See section 14. |
| **Date** | 2026-09-25 |
| **Owner** | Rocco Vivier (product vision, every design decision) |
| **Implemented by** | Claude Code, in this repository (`github.com/yesteryearer/phalanx`, private) |
| **Source of truth** | This document. Where an exploration page or the working notes disagree with it, this document wins. |
| **Background** | `spec/working/discovery-notes.md` (every decision with the owner's own words), `spec/working/research-notes.md`, `spec/explorations/` (interactive pages and the simulators behind them) |

The key words **must**, **must not**, **should** and **may** are used as in RFC 2119. Details filled in during drafting were confirmed at approval; section 13 lists them.

---

## 1. Purpose and scope

### 1.1 The game

Phalanx is a chess-inspired, turn-based strategy game for two sides, Athens and Sparta, on a hexagonal board. Every piece is a Greek hoplite with a facing, health, attack and armor. On your turn you move one hoplite. Then every hoplite on the board that has an enemy in front of it strikes, all at the same moment. Where a hoplite has two enemies in front, its owner secretly picks one, and both sides reveal their picks together. Nothing is random: the whole board is visible to both players, and the only hidden information is the target choices in each combat. You win by holding the centre tile long enough to score 5 points, or by destroying every enemy hoplite.

### 1.2 Guiding principles

Every rule and feature is judged, in this order, by the owner's three principles:

1. **Engagement.** Every turn matters to both players. Games are tense, comebacks are possible, and games end decisively.
2. **Emergent gameplay.** A few simple rules combine into deep play: formations, flanks, feints and tempo.
3. **Elegance in simplicity.** Few rules, and no exceptions that don't earn their place.

### 1.3 Quality bar

In the owner's words: *"everything must be exhaustive tested, modular, clean, reusable (where it makes sense). This must be an engineering marvel, with super lean code."* Also: *"Everything clean, modularised, optimised, best as possible."* Section 11 turns this into concrete standards.

### 1.4 In scope for v1

- A **rules engine** in Rust implementing section 3 exactly, with a text notation (section 5) and symmetry transforms.
- A **browser game**. The engine is compiled to WebAssembly and runs in a Web Worker. The interface is TypeScript and Vue 3, and the board is drawn as SVG in the approved style (section 9).
- **Play modes:**
  - **Against the computer:** the one-move computer player (section 7).
  - **Local test game:** two sides on one computer, openly. This is the owner's testing tool, not a product mode.
- **Clocks:** Off, Game clock and Turn timer (section 8).
- **Screens:** Home, New game, Game, Game over and Settings, plus undo in local test games, resume after reload, and copy game record (section 9).
- **Training support**, specified here and built last as milestone 4: Python bindings with observation tensors, legal-move masks, symmetries and batch self-play (section 10).

### 1.5 Out of scope for v1

These are explicitly not v1, and the architecture must not preclude them:

- **Not now, but planned:**
  - Online play. It's the intended way the real game will be played; this spec makes the architecture network-ready (section 6.5).
  - Stronger AI, such as search (MCTS) and trained networks.
  - The campaign, a desktop or Steam build, and a phone layout.
- **Removed from the design for now:** mods (in-game bonuses) and first strike.
- **One action per turn.** The owner capped this at one, "we'll see". v1 has no parameter for more: supporting more would first need a decision on whether one piece may act twice.
- **Only one piece type in v1:** the engine is piece-agnostic, and v1 has only the hoplite.
- **Not in the first version's screens:** sound.
- **Not in v1 at all:** accounts, telemetry, draw offers, and localisation. The game is in English only.

### 1.6 Future-proofing requirements

- **Piece-agnostic engine.** "Piece" is the engine concept and "hoplite" is its only v1 kind. Adding a kind with different stats or movement must not require changing the combat, turn or scoring code.
- **One ruleset.** Every rule number lives in a single validated `Ruleset` value (section 4). The owner plans to re-tune numbers once strong self-play models exist.
- **Network-ready.** Every change to a game is a serialisable action applied by an authority. Simultaneous target choices are committed first and revealed together, and no client ever receives the other side's choices before the reveal.
- **ML-ready.** The engine is fast and deterministic. It is exactly equivariant under the board's 12 symmetries, and it exposes stable action indices and encodings (section 10).

---

## 2. Glossary

| Term | Meaning |
|---|---|
| **Side** | Athens (A) or Sparta (S). Athens is drawn at the bottom in blue with a lowercase α on its shields. Sparta is drawn at the top in red with Λ. |
| **Piece** | A unit on the board. In v1 every piece is a **hoplite**. |
| **Tile** | One hexagon of the board. |
| **Facing** | The corner of its tile that a piece points at. There are six facings. |
| **Front tiles** | The two neighbouring tiles on either side of the faced corner: front-left and front-right. |
| **Side tiles** | The neighbours directly left and right of a piece. |
| **Rear tiles** | The two neighbours behind a piece: rear-left and rear-right. |
| **Wall** | A piece stands in a wall when a friendly piece with the same facing is on one of its side tiles. |
| **Action** | What a side does on its turn: a **step** or a **turn in place**. |
| **Turn** | One side's action followed by one combat. Turns are numbered 1 to 120 and alternate sides; Athens plays the odd turns. |
| **Round** | Two consecutive turns, Athens then Sparta. The limit is 60 rounds. |
| **Combat** | After every action, every piece with an enemy in a front tile makes one **strike**. |
| **Assignment** | Choosing the target of each striker that has enemies in both front tiles. Both sides choose simultaneously and in secret, then **lock in**. |
| **Reveal** | Both sides' assignments made public together, just before damage. |
| **Centre** | Tile e5, the axial origin. **Holding the centre** means having a piece on it while no enemy piece is on any of its six neighbours. |
| **Point** | Scored by the side about to move if it holds the centre at the start of its turn. |
| **Authority** | The component that owns the game state and applies actions: the Web Worker in v1, a server later. |
| **Decision window** | A period when a side owes a decision (an action, or an assignment not yet locked in). Clocks run only inside decision windows. |

---

## 3. Rules

These rules are normative. The engine implements them exactly; the interface and the computer player only ever use them through the engine.

### 3.1 Board and coordinates

- The board is a hexagon of **radius 4: 61 tiles** of pointy-top hexagons.
- Tiles use **axial coordinates** `(q, r)`, with `s = −q − r`. A tile exists exactly when `max(|q|, |r|, |q + r|) ≤ 4`.
- The **centre** is `(0, 0)`.
- **Screen orientation:** `r` grows downward and Athens sits at the bottom. The pixel centre of `(q, r)` for tile size `S` (the centre-to-corner distance) is `x = S·√3·(q + r/2)`, `y = S·1.5·r`.
- **Neighbour directions** are indexed `k = 0..5`, clockwise from east, with screen angle `60·k` degrees. The angle grows clockwise because `y` points down.

| k | Δ(q, r) | Screen angle | Heading |
|---|---|---|---|
| 0 | (+1, 0) | 0° | east |
| 1 | (0, +1) | 60° | down-right |
| 2 | (−1, +1) | 120° | down-left |
| 3 | (−1, 0) | 180° | west |
| 4 | (0, −1) | 240° | up-left |
| 5 | (+1, −1) | 300° | up-right |

### 3.2 Facings and a piece's six neighbours

A piece faces one of its tile's six **corners**. Facings are indexed `f = 0..5`, clockwise from straight up, with screen angle `(270 + 60·f) mod 360`.

| f | Code | Screen angle | Points |
|---|---|---|---|
| 0 | N | 270° | up |
| 1 | NE | 330° | up-right |
| 2 | SE | 30° | down-right |
| 3 | S | 90° | down |
| 4 | SW | 150° | down-left |
| 5 | NW | 210° | up-left |

For a piece facing `f`, the neighbour in direction `k` occupies **slot `j = (k − f) mod 6`**. This one relation defines every piece-relative rule:

| j | Slot | Group |
|---|---|---|
| 4 | front-left | front |
| 5 | front-right | front |
| 0 | right side | side |
| 3 | left side | side |
| 1 | rear-right | rear |
| 2 | rear-left | rear |

So a piece's front tiles are in directions `f+4` and `f+5`, its side tiles in `f` and `f+3`, and its rear tiles in `f+1` and `f+2`, all mod 6. For example, a piece facing N (f = 0) has its front tiles up-left and up-right, its side tiles east and west, and its rear tiles down-right and down-left.

### 3.3 Pieces

- Each piece has a **side**, a **kind**, a **tile**, a **facing** and **health**. The **session** gives each piece a stable identifier for the length of a game, for the interface. The rules never use identifiers, so the core state has none.
- Each kind defines **attack**, **armor**, **maximum health** and a **movement rule**.
- **The v1 hoplite:** attack **3**, armor **2**, maximum health **4**, movement rule "forward step" (section 3.6).
- **Damage formula**, for any kinds. A strike from attacker P lands on defender D in the group (front, side or rear) of P's slot relative to D's facing (section 3.2).
  - **Effective armor** is D's armor + 1 against the front, D's armor against a side, and `max(0, D's armor − 1)` against the rear.
  - **Attack** is P's attack, plus the **wall bonus** of 1 if P stands in a wall. The bonus counts once, however many wall partners P has.
  - **Raw damage** is attack minus effective armor.
  - **Damage** is `max(0, raw)` for a front strike and `max(1, raw)` for a side or rear strike. Only the front can stop a strike completely.
- **The v1 damage table.** With v1 numbers the formula is exactly this table. It is what the interface teaches; the engine uses the formula.

| Where the strike lands | Striker alone | Striker in a wall |
|---|---|---|
| front | 0 | 1 |
| side | 1 | 2 |
| rear | 2 | 3 |

- There is **no rule for two or more strikes on one piece**. The earlier "each of two or more strikes does at least 1" rule was removed on 2026-09-25: two strikers attacking a front side by side already form a wall, so they already do 1 each.

### 3.4 Starting position

- **Athens:** six hoplites on every tile of row `r = +3`, which is `q = −4..1`, tiles **a2 to f2**. All face **N** at full health.
- **Sparta:** the 180° rotation of Athens: six hoplites on row `r = −3`, which is `q = −1..4`, tiles **d8 to i8**. All face **S** at full health.
- Points are 0–0, it is turn 1, and **Athens moves first**.
- For other rulesets with fewer pieces than the starting row holds, the pieces are centred in the row. With an odd gap, the extra empty tile goes on the row's higher-file end for Athens, mirrored by the rotation for Sparta.

Position notation (section 5.5):

```
A M 1 0-0 AHa2N4 AHb2N4 AHc2N4 AHd2N4 AHe2N4 AHf2N4 SHd8S4 SHe8S4 SHf8S4 SHg8S4 SHh8S4 SHi8S4
```

Athens has exactly **78 legal actions** in the starting position: 6 hoplites, each with 2 front steps × 4 facings plus 5 turns. No side step is possible at the start: every side tile is occupied or off the board.

### 3.5 Turn structure

Each turn runs these steps in order:

1. **Scoring moment.** If the side about to move holds the centre, it scores 1 point. A side that reaches **5 points wins immediately**, before moving.
2. **Action.** The side to move performs **exactly one** legal action (section 3.6). Passing is not allowed. A side with at least one piece always has a legal action, because turning in place is always legal.
3. **Combat** (section 3.7): determine the strikers, then assignment, then reveal, then resolve.
4. **Annihilation check.** If exactly one side has no pieces left, the other side wins. If both have none, the game is a **draw**.
5. **Round-limit check.** If this was turn 120 and nobody has won, the game ends:
   - more points wins;
   - if points are level, more pieces wins;
   - otherwise it is a draw.

   No scoring moment follows turn 120, so each side has exactly 60 scoring moments.
6. The other side becomes the side to move, and the next turn begins at step 1.

Outside these steps, a game also ends when a side **resigns** (it loses) or when a **clock** runs out (section 8).

### 3.6 Actions

A side chooses one of its own pieces and does one of the following:

- **Step.** Move the piece to one of its **two front tiles or two side tiles**, directions `f+4`, `f+5`, `f` or `f+3`. Stepping into a rear tile is never allowed. The destination must be on the board and empty. Then choose the piece's new facing from the **four facings that do not have the tile it came from in front of them**. For a step in direction `k`, those are exactly facings `k, k+1, k+2, k+3` (mod 6).
- **Turn in place.** Change the piece's facing to any of the other five facings, without moving.

These rules also hold:

- A step always moves **first** and faces **second**; never turn-then-step.
- Stepping away from an adjacent enemy is allowed: there is no pinning and no zone of control.
- Pieces never share a tile or leave the board.

Two facts useful for testing:
- The facing a piece already had is always legal after any step.
- A piece in the open has 21 actions: 16 steps (4 directions × 4 facings) and 5 turns.

### 3.7 Combat

1. **Strikers.** Every piece on the board, on either side, with at least one enemy in its front tiles is a striker. The board used is the one immediately after the action.
2. **Targets.** A striker with one enemy in front strikes it. A striker with enemies in both front tiles strikes **exactly one** of them, chosen by its owner.
3. **Assignment.**
   - Each side chooses a target for each of its strikers that has two options, then locks in.
   - The choices are **simultaneous and hidden**: neither side sees the other's until both have locked in.
   - A side with no such strikers has nothing to choose, and counts as locked in straight away.
4. **Reveal.** Both assignments become public together.
5. **Resolve.**
   - Every strike's damage is computed from the **pre-damage** board, using section 3.3, with walls judged on that same board.
   - All damage is applied **simultaneously**, and every piece with health ≤ 0 is then removed.
   - A piece removed in this combat still makes its own strike in this combat.
6. There is no friendly fire. Only adjacent enemies in front tiles are struck, and each striker makes exactly one strike per combat.

### 3.8 Scoring and the end of the game

- **Holding the centre:** a side's piece stands on **e5**, and no enemy piece stands on any of **d4, e4, d5, f5, e6 or f6**, the centre's six neighbours.
- Points are **kept**: leaving the centre never costs points.
- **Results:** a win for one side, or a draw. **Reasons:**
  - `centre`: 5 points;
  - `annihilation`: all enemy pieces destroyed;
  - `round-limit`: adjudicated after turn 120;
  - `time`: section 8;
  - `resignation`.
- **Draw situations:**
  - both sides are annihilated in the same combat;
  - the round limit is reached with points and pieces level;
  - a simultaneous timeout (section 8).

### 3.9 Worked examples

These use the prototype position from `spec/explorations/q28-move-input.html`, with Athens to move:

```
A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3
```

The turn number and points are illustrative. `q28-check/check.js` verifies every line below against the prototype's rules code.

| Case | Expected |
|---|---|
| Actions for the hoplite on g5 | 21: 5 turns, then steps to h5 (facings N, NE, SE, S), f5 (N, S, SW, NW), g6 (N, NE, SW, NW) and h6 (N, NE, SE, NW). Athens has 98 actions in all. |
| Combat if Athens makes a quiet move | d4→e5 front 1 (wall); e4→e5 front 1 (wall); e5 chooses e4 or d4, each a front strike for 0 |
| After `g5-g6:NW` | g6 chooses f6 (side, 1) or g7 (front, 0); g7→g6 front 0; the e5 strikes as above |
| After `g5-g6:SW` instead | g6→f6 side 1, and g7→g6 hits its **side** for 1: the facing matters |
| After `g5-g6:NW` with choices A `g6>f6`, S `e5>e4` | e5 falls (health 2, takes 2); f6 goes from 4 to 3 |
| After `c4-c5:N` (the trap) | c5 is struck by c6 and d6, each a front strike from a wall for 1; c5 can only hit fronts for 0 |

### 3.10 Properties the rules must satisfy

- **Deterministic.** The same state and the same inputs always produce the same result. There is no randomness anywhere in the rules.
- **Symmetric.**
  - The rules are invariant under all **12 symmetries** of the hexagon: the six rotations and their mirror images.
  - Mapping a state and an action through any symmetry, then applying the action, gives exactly the mapped result of applying the original action to the original state.
  - The same holds for legal-action lists and combat outcomes. Section 10.3 gives the maps.
  - The starting position maps onto itself under the mirror, and onto Sparta's under the 180° rotation.
- **Terminating.** Every game ends within 120 turns.

### 3.11 Rules deliberately absent

- no two-strikes rule;
- no no-progress rule;
- no repetition rule;
- no pie rule or komi: balance measured at 45–54% for the first mover;
- no draw offers;
- no first strike;
- no mods;
- no pushing.

Each was considered and rejected or deferred, as recorded in the working notes.

---

## 4. Ruleset parameters

Every number above lives in one immutable, validated `Ruleset`. v1 ships the default; other values exist for experiments and future tuning.

| Parameter | v1 default | Validation |
|---|---|---|
| Board radius | 4 | 2..=8 |
| Pieces per side | 6 | 1..=length of the starting row |
| Starting row distance from the centre | 3 | 1..=radius |
| Hoplite attack / armor / maximum health | 3 / 2 / 4 | attack 1..=9, armor 0..=8, health 1..=20 |
| Wall bonus to attack | 1 (counted once) | 0..=3 |
| Points to win | 5 | 1..=20 |
| Round limit | 60 | 1..=200 |
| Tiebreak order at the round limit | points, then pieces, then draw | fixed |

- An invalid parameter set is rejected with a typed error; it never panics.
- A ruleset has a stable **identifier**: `phalanx-v1` for the default, otherwise a canonical parameter string. Every game record carries it.

---

## 5. Notation

These are compact text formats for tiles, actions, positions and whole games. They are used in tests, game records, reference data and the copy-game-record feature. The owner delegated the notation design.

### 5.1 Tiles

- **File** letter `a..i` stands for `q = −4..4`.
- **Rank** number `1..9` stands for `r = 4..−4`, that is, rank = `5 − r`. Rank 1 is Athens' back edge and rank 9 is Sparta's.
- A name is valid exactly when its tile exists. The centre is **e5**.
- For another board radius R, files run from `a` over 2R+1 letters and ranks from 1 to 2R+1, with rank = R+1−r.
- **Canonical tile order**, also the tile index `0..60` used in section 10, runs by rank ascending, then file ascending:
  - rank 1 is a1–e1 (indices 0–4);
  - rank 2 is a2–f2 (5–10);
  - rank 5 is a5–i5 (26–34), with e5 = 30;
  - rank 9 is e9–i9 (56–60).

### 5.2 Facings

The codes are `N NE SE S SW NW`, for f = 0..5.

### 5.3 Actions

- **Step:** `<from>-<to>:<facing>`, for example `g5-g6:NW`.
- **Turn in place:** `<tile>:<facing>`, for example `g5:NE`.

### 5.4 Combat choices

- One side's assignment is written `<side letter>: <striker>><target> ...`, listing only strikers that had two options, in canonical tile order. For example: `A: g6>f6`.
- An empty assignment is omitted.

### 5.5 Positions (PPN, Phalanx Position Notation)

```
<side> <phase> <turn> <pointsA>-<pointsS> <piece> <piece> ...
```

- `<side>`: the side to act, `A` or `S`.
- `<phase>`:
  - `M`: awaiting an action.
  - `C`: the action has been played and combat choices are pending; the side named is the one that just moved.
  - `E`: the game is over. The position ends with ` = <result> <reason>`, where the result is `A`, `S` or `D`, for example ` = S centre`. `<side>` and `<turn>` are the turn in which the game ended and the side whose turn it was.
- `<turn>`: 1..120.
- `<piece>`: `<side><kind><tile><facing><health>`. The kind is `H` for hoplite. For example, `AHd4N3` is an Athenian hoplite on d4 facing N with 3 health.
- Pieces are listed Athens first, then Sparta, each side in canonical tile order.

- A phase-`M` position is the state **after** that turn's scoring moment, with the side about to act. This matches what `resolve_combat` returns.
- The canonical form is unique, so two states are equal exactly when their canonical PPN strings are equal.
- Piece identifiers are not part of PPN: parsing assigns them in canonical order.

### 5.6 Game records

A game record is a text file in a PGN-like format. Tags come first, one per line; turns follow, one per line.

```
[Game "Phalanx"]
[Ruleset "phalanx-v1"]
[Date "2026-09-25"]
[Athens "Human"]
[Sparta "Computer: one-move, seed 12345"]
[Clock "game 600"]            (or "turn 30/15", or "off")
[Result "S"]                  (A, S, D for draw, or * if unfinished)
[Reason "centre"]             (centre | annihilation | round-limit | time | resignation)
1. c2-c3:N
2. g8-g7:S
...
23. g5-g6:NW [A: g6>f6] [S: e5>e4]
```

- v1 records carry no clock readings.
- A game that ends by time or resignation while assignments are pending ends its record with the bare action of that turn.
- A position tag `[Position "<PPN>"]` may replace the standard start for test games.
- **Round-trip laws:**
  - printing the parse of any record or position returns it in canonical form;
  - parsing the print of any record or position returns it unchanged.

---

## 6. Architecture

### 6.1 Components and repository layout

```
Cargo.toml                 Rust workspace
crates/
  phalanx-core/            rules, ruleset, notation, symmetries, action indices. No I/O, no dependencies.
  phalanx-session/         a game in progress: turn phases, commit-then-reveal, clocks, resignation,
                           undo snapshots, the game record. Time is injected.
  phalanx-ai/              the Player interface and the v1 one-move player.
  phalanx-wasm/            WebAssembly bindings (wasm-bindgen) exposing the authority API.
  phalanx-py/              Python bindings (PyO3 and maturin). Milestone 4.
web/                       Vue 3 + TypeScript + Vite app; the Web Worker hosts phalanx-wasm.
tests/reference/           shared reference data in tab-separated notation text, generated by tools/ and checked in.
tools/                     the reference-data generator (it drives spec/explorations/q20-sim) and benchmark scripts.
spec/                      this spec, explorations, working notes.
.github/workflows/         CI.
```

- Each crate has one reason to exist and one set of consumers.
- The core is reused by the session, the AI, the bindings and the future server.
- The session is reused by the WebAssembly authority now and a server later.

### 6.2 Dependency rules

- `phalanx-core` depends on nothing outside `std` and contains `#![forbid(unsafe_code)]`.
- `phalanx-session` and `phalanx-ai` depend only on `phalanx-core`, apart from test-only crates.
- **Floating-point arithmetic is forbidden in `phalanx-core`**: all rules are integer arithmetic. The AI may use floats (section 7).
- **Allowed third-party crates:**
  - Runtime: `wasm-bindgen`, `pyo3`, `numpy` (the Python array bridge) and, if needed for deterministic transcendental functions in the AI, `libm`.
  - Development only: `proptest` and `criterion`.
- Anything else needs a written justification in the pull request that adds it.
- **Web:**
  - `vue`, `vite`, `typescript`, `vitest`, `@vue/test-utils`, `@playwright/test`, `eslint`, `prettier`, `vue-tsc`;
  - development-only tools the build needs: `@vitejs/plugin-vue`, `jsdom`, `@vitest/coverage-v8`, `typescript-eslint`, `eslint-plugin-vue`, `@types/node`.

  There is no UI component library and no state-management library.

### 6.3 Core engine API (contract)

The names are indicative; the behaviour is binding. Operations are methods on `Ruleset`, which owns the board tables. Parsing accepts canonical text only.

- `Ruleset::default()` and `Ruleset::new(params) -> Result<Ruleset, RulesetError>`.
- `State::initial(&Ruleset) -> State`. A `State` is a small value that is cheap to copy. It holds the pieces, points, turn number, side to act, phase, and the result if the game has finished.
- **Queries:**
  - `legal_actions(&State) -> iterator of Action`, in increasing **absolute action index** (section 10.2);
  - `strikers(&State) -> for each striker, its target options`, a query on the current board in any phase; in phase C it is the pending combat;
  - `walls(&State)`, the wall links the interface draws.
- **Transitions** (pure functions returning new values):
  - `apply_action(&State, Action) -> Result<State /* phase C */, ActionError>`;
  - `resolve_combat(&State /* phase C */, &Assignment /* A */, &Assignment /* S */) -> Result<(State, CombatReport), AssignmentError>`.

  Each side's assignment must name a target for exactly that side's two-option strikers, no more and no fewer. Each target must be one of that striker's two options.

  `resolve_combat` covers the whole of steps 3–6 of section 3.5: the reveal, the damage, the annihilation and round-limit checks, and the next turn's scoring moment. Scoring can end the game.
- **CombatReport** lists every strike (attacker, defender, group, damage), the pieces removed, any points scored, and the result.
- **Preview.** `preview(&State, Action) -> Result<Preview, ActionError>` gives:
  - the certain strikes (single-option strikers);
  - the possible strikes (two-option strikers, with both options);
  - each defender's damage range, from the certain damage to the certain damage plus the most that pending choices, by either side, could add.
- **Errors.** Illegal actions, wrong phases and malformed assignments return typed errors. No public function panics on any input.
- **Notation and symmetry:**
  - notation parse and print for tiles, actions, assignments, PPN and records;
  - the 12 symmetry transforms for tiles, directions, facings, actions and states.
- The engine has **no notion of secrecy**. Secrecy is the session's job.

### 6.4 Session layer

The session owns one game in progress:

- the core state;
- the phase and its decision windows;
- the **commit-then-reveal** of assignments;
- the clocks (section 8), resignation, and the result;
- the game record;
- in local test games, undo.

Undo restores the full snapshot from before the last action: state, clocks and record. It can be repeated all the way back to the start of the game.

Rules for the session:

- **Time** comes from an injected monotonic source in milliseconds: a fake clock in tests, `performance.now()` in the worker, and later the server's clock.
- The session exposes a **per-side view**. A side's view never contains the other side's assignment until the reveal. In local test games the view shows both sides, by design.
- The session is **deterministic** given its inputs: the same actions at the same times from the same seed produce the same record.

### 6.5 Authority protocol (network-ready)

The interface talks to an **authority** only through messages. In v1 the authority is a Web Worker running `phalanx-wasm`, which holds the session and the computer player. Later a server will speak the same protocol.

- **Client to authority:** `newGame(config)`, `legalActions()`, `preview(action)`, `submitAction(action)`, `submitAssignment(side, assignment)`, `presentationDone()`, `resign(side)`, `undo()` (local test games only), `exportRecord()`, `snapshot()`, `restore(snapshot)`.
- **Authority to client:**
  - `view(state)`: after every change, for the viewing side;
  - `played(side, action)`: whenever an action is applied, so the interface can show the move;
  - `reveal(combatReport)`;
  - `clocks(readings)`: sent when windows open or close. The client counts down locally from when it receives the last reading;
  - `gameOver(result, reason)`.

Protocol rules:

- The interface **never computes rules itself**. Legal actions, previews and combat outcomes all come from the authority, so the engine stays the only source of truth.
- Messages are plain serialisable data: actions in notation or index form, and states as views.

### 6.6 Player interface

```rust
trait Player {
    fn choose_action(&mut self, view: &PublicView) -> Action;
    fn choose_assignment(&mut self, view: &PublicView, side: Side) -> Assignment;
}
```

- A player sees only what its side may see.
- Players are seeded and deterministic.
- The v1 computer player is one implementation. Future search and network players are others, and they plug in without changes elsewhere.

---

## 7. Computer opponent (v1)

- **Owner's decision:** start with the simulator's one-move player, keep it simple, and add stronger AIs later. There are no difficulty levels in v1.
- **Choosing an action.** For each legal action:
  1. apply it;
  2. resolve the combat with **both** sides' assignments picked by the stand-in rule below, which is sound because each side's best targets do not depend on the other side's picks;
  3. run the checks of section 3.5;
  4. score the resulting state from the mover's side with the evaluation below.

  Then order the actions by score, highest first. Equal scores are ordered by increasing **perspective action index** (10.2), so the order is side-relative and symmetric. Take the first 8 and pick one by softmax with temperature 1.5: weight `exp((v − v_best) / 1.5)`, sampled with the player's seeded generator. Temperature 0 means always the first.
- **Evaluation** (the simulator's `evaluate` for this win condition, corrected for symmetric armor), from side M's point of view against side O:
  - **Terminal states:** win `+1 000 000 − turn`, draw `−50`, loss `−1 000 000 + turn`.
  - **Otherwise**, add up these terms:

| Term | Weight |
|---|---|
| pieces of M minus pieces of O | 20 |
| total health of M minus total health of O | 1 |
| wall links of M minus of O (pairs of same-facing friends side by side) | 0.8 |
| exposure of M minus of O (see below) | −1.5 |
| points of M minus points of O | 25 |
| M on the centre, or O on the centre | +8 or −8 |
| M's pieces on centre-adjacent tiles minus O's | 4 |
| O's distance to the centre minus M's (each side's nearest piece) | 1 |
| average distance from each M piece to its nearest enemy | −0.6 |

  **Exposure** counts, for each piece, its empty on-board **side and rear** tiles that are next to an enemy. The simulator counted only the right side; that was a leftover from the handed rules.

  The simulator's "aggressive" profile uses 0.6 as that last weight. The measured alternative is 0, "cautious". Both beat a random mover in 200 of 200 games.
- **Assignment (stand-in rule):**
  - choose the targets that kill the most enemy pieces, then deal the most total damage;
  - on a tie, prefer front-left targets, comparing strikers in the acting side's own canonical order: the perspective of 10.1, rotated 180° for Sparta. This keeps the computer's behaviour mirror-symmetric between the sides.
- **Determinism:**
  - the same seed gives the same choices on every platform;
  - the random generator is SplitMix64, implemented in the crate;
  - each game's seed comes from the browser's cryptographic random source, and the game record shows it;
  - floats are limited to exactly reproducible operations: use a deterministic `exp`, for example the `libm` crate, not the platform's maths library.
- The computer player is given only its public view, so it cannot see the opponent's assignment. Its thinking time counts against its clock.

---

## 8. Clocks

A clock mode is chosen for each game in the New game screen. It applies to games against the computer and to local test games. Clock settings belong to the game setup held by the session, not to the `Ruleset`. Each configurable time is validated to lie between 1 second and 3 hours.

| Mode | Behaviour | Defaults |
|---|---|---|
| **Off** | No clock. | |
| **Game clock** | Each side has one bank of time for the whole game, with no increment. | 10:00 each |
| **Turn timer** | Each move window and each assignment window has its own fixed time. Unused time does not carry over. | 30 s per move, 15 s per assignment |

- **When clocks run.** A side's clock runs only during its decision windows:
  - while it chooses its action;
  - while it owes an assignment and has not locked in.
- During an assignment both sides' clocks can run at once, because both choose at the same time.
- A side with nothing to decide has no running clock.
- **Between windows no clock runs.** Every presentation happens outside the windows: the move animation before an assignment, and the combat animation after one. In v1 the next window opens when the interface reports `presentationDone()`. Online play will replace this with a fixed delay held by the server (a future spec).
- **Running out of time loses.** Any timer reaching zero ends the game as a loss for that side, reason `time`. That covers the game clock, the move timer and the assignment timer.
- **Simultaneous timeout.** Two timeouts at the same authority millisecond, for example both sides missing the same assignment deadline, make a draw.
- **Precision and display.** The authority keeps milliseconds. The display shows `m:ss`, switching to `s.t` under 10 seconds.
- **While the page is closed, time does not run.** A resumed game continues with the clock readings it had.

---

## 9. User interface

### 9.1 Visual style

- **Owner's words:** *"absolutely perfect"*; *"Remember I love the style."*
- **Canonical reference:** `spec/explorations/q28-move-input.html`, together with the earlier exploration pages. The implementation lifts its tokens and drawing geometry from these.
- **Themes.** Light and dark themes both follow the system setting, with the token values from the reference page:
  - **Light:** ground `#EDF0F2`, tiles white, Athens `#1B5796`, Sparta `#A4262E`, strikes and damage `#94570A`.
  - **Dark:** ground `#0E1318`, tiles `#19212A`, Athens `#6CA8EA`, Sparta `#EC7880`, strikes and damage `#F2B655`.
  - The centre tile is tinted, with an inner ring in the strike colour.
- **Type:** GFS Neohellenic for display, Commissioner for the body, IBM Plex Mono for numbers. The fonts are self-hosted, which their Open Font Licence allows, so the game needs no network.
- **The board.** Flat vector hexes, drawn in SVG from computed geometry. **Athens is always at the bottom**, also when the human plays Sparta.
- **Damage legend.** The v1 damage table (3.3) is shown under the board.
- **Pieces.** A round shield with a wedge pointing at the faced corner, carrying α (Athens) or Λ (Sparta). A thick line links wall partners.
- **Health.** Each piece's health number sits at a **fixed spot, never turning with the piece**: below-left of the shield, 22 units out at 120°.
  - The spear can never cover that spot, because it points at a tile edge's middle and pieces face corners.
  - The number draws **above** strike arrows, with a thin outline in the background colour.
- **Strikes:**
  - amber arrows;
  - dashed grey for a strike stopped at 0;
  - faint dashed amber for a possible strike whose target is still to be chosen.
- **Damage and choice marks.** One **damage badge** per struck piece; it shows a range such as `0–1` in the preview. A `?` marks a striker still needing a target.
- **Selection and targets** take the colours of the side choosing. For Athens that is the reference page's blue: legal tiles, the selected tile, corner targets, the ghost and the path. For Sparta it is a matching red family.
- **Phase bar,** in the style of MTG Arena: `Move · Assign attacks · Reveal · Damage · Fallen · Next turn`. Assign attacks shows as skipped when nobody has a choice.

### 9.2 Screens

1. **Home:** Play against the computer, Local test game, Settings. A local test game can start from any position given as a `?ppn=` address parameter, for testing.
2. **New game:**
   - your side, against the computer: Athens, Sparta or Random;
   - the clock: Off; Game clock with minutes; or Turn timer with seconds per move and per assignment.
3. **Game:** see 9.3.
4. **Game over:** the winner and the reason in words, for example "Sparta held the centre for 5 points". Buttons: Rematch, Home, Look over the game, Copy game record. **Look over the game** closes the result and leaves the finished game on screen to look back over (9.3). **Rematch** starts a new game with the same mode, side choice and clock. Random picks the side again, and the computer player gets a new seed.
5. **Settings:**
   - **Combat preview:** on by default.
   - **Instant moves:** off by default. When on, the corner tap commits at once and there is no End turn button.
   - **Animation speed:** Normal, Fast (half durations) or Off (instant).
   - **Theme:** follows the system.

### 9.3 Game screen

- **Board:** the board SVG and the phase bar.
- **Score:** each side's centre points toward 5, shown as pips, and its pieces left.
- **Turn:** the round number out of 60, and whose turn it is.
- **Clocks:** shown when they are on.
- **Controls:**
  - End turn (Enter);
  - Lock in (Enter);
  - Cancel (Esc);
  - Resign, which asks for confirmation inside the page;
  - Undo, in local test games only.
- **Move history:** the moves in notation, as a tree.
  - In any game you can step back and forth through the moves (click a move, or use ← and →) to see each position. While a game is live this is view-only, and one control returns to the live position.
  - In local test games, and in any game once it has ended, playing a different move from an earlier position starts a **variation**: a branch shown indented in the tree, like a chess analysis board. The main line stays the game as played. In a variation you enter both sides' target choices openly, and the board moves to the result at once, without the combat presentation.
  - A move taken back with Undo stays in the tree as a variation.
  - **Copy game record** exports the main line. Variations are kept in the resume snapshot, so they survive a reload.
- **Record:** Copy game record.

### 9.4 Giving orders (the owner's choice: scheme B)

1. **Tap one of your pieces** to select it.
   - Its tile is highlighted and its legal step tiles glow.
   - Every legal step tile, and the piece's own tile, shows **corner targets**: the sixth of the tile that points at each legal corner, with a small chevron.
2. **Tap a corner target.** The piece moves to that tile and faces that corner; on its own tile it turns in place. The move is now **pending**:
   - a ghost on the destination;
   - the origin faded;
   - a dotted path between them.
3. **With the preview on,** the board shows the coming combat: every strike, `?` on strikers with choices, and damage badges with ranges.
4. **Confirm or change.** **End turn** commits. Tapping another corner or piece changes the pending move. Esc, or tapping empty space, cancels.
5. **With instant moves on,** the corner tap commits immediately. With a mouse, hovering over a corner still previews it.

Every action is a single click or tap, and nothing depends on hover or dragging: hover only adds previews. Tablets therefore work, but there is no phone layout.

### 9.5 Assigning attacks

- **Against the computer.** If the human has strikers with two options:
  1. the first such striker is selected automatically;
  2. its two targets are ringed;
  3. tapping one assigns it and moves on to the next unassigned striker;
  4. tapping another `?` striker switches to it;
  5. **Lock in** is enabled once every striker is assigned.

  Lock-in chips show each side's status. The computer's assignment stays hidden until the reveal.
- **Local test games:** no hiding. The side that moved assigns first, then the other side, openly on the same screen.
- If neither side has choices, the phase is skipped.

### 9.6 Combat presentation

Timings are for Normal speed. Fast halves every duration, Off makes every change instant, and a system reduced-motion setting removes all motion.

**Empty phases are skipped.** Reveal and Damage are skipped when there are no strikes, and Fallen when nobody falls. The phase bar marks skipped phases.

| Phase | What happens | Duration |
|---|---|---|
| Move | The action is shown for either side. The moved piece glides from its origin to its destination, or turns in place. The origin and destination tiles stay outlined as the **last move** until the next action. | 0.25 s |
| Reveal | Strike arrows fade in (0.25 s) and damage badges appear | 1.3 s |
| Damage | **The spear jab** (below). Health ticks down at impact. | 1.5 s |
| Fallen | Dead pieces fade to 30% and a cross draws over them | 1.2 s |
| Next turn | Survivors remain; the next decision window opens (`presentationDone`) | |

**The spear jab.** Every striker jabs at the same instant, because every strike lands together.
- **Out:** it swings its spear onto its target, which is at most 30° from its facing, and lunges 9 units toward it. This takes 140 ms with an ease-out curve.
- **Hold:** it holds for 60 ms.
- **Back:** it returns over 340 ms with an ease-in-out curve.
- **Impact:** at impact (140 ms) a spark of six short rays appears at the contact point and fades over 300 ms. The spark is amber for damage and grey for a strike stopped at 0.
- **Damaged defenders** recoil 3.5 units along the strike over 260 ms. Their health number pops: briefly larger and in the strike colour.
- **A strike stopped at 0** makes the defender's shield rim flash, a "clang".

Animation is driven frame by frame through the pieces' position and rotation attributes, as in the reference page. CSS transforms are not used, because their pivot handling on SVG differs between browsers.

### 9.7 Persistence

- **Settings** and the **in-progress game snapshot** are stored in the browser's local storage. The snapshot is saved after every action and every lock-in. Every access is wrapped so that the game works without storage.
- **Resume.** On load, an unfinished game is offered for resume.
- **Snapshot versions.** Snapshots carry a format version. A snapshot from an incompatible version is discarded with a short notice.
- **Authority failure.** If the worker fails, the interface says so and offers to restore the last snapshot.
- **Copy game record** puts the section 5.6 text on the clipboard. If the clipboard is unavailable, it falls back to a selectable text box.

### 9.8 Platforms and accessibility

- **Browsers:** the latest two versions of Chrome, Edge, Firefox and Safari on desktop, and Safari and Chrome on tablets.
- **Keyboard:** Enter ends the turn or locks in, and Esc cancels.
- **Identity:** a piece's side is always shown by both colour and letter (α or Λ).
- **Focus:** every control has a visible focus state.
- **Motion:** the reduced-motion setting is honoured (9.6).

---

## 10. Training support (milestone 4; designed now, built last)

The owner plans AlphaGo-style training: self-play, search and networks. The engine must make that direct.

### 10.1 Observation encoding

- **Perspective.** The observation is always from the **acting side's** point of view. When Sparta acts, the state is first rotated 180°: tile `(q, r)` becomes `(−q, −r)` and facing `f` becomes `f + 3`. The acting side's pieces then always start at the bottom facing N.
- **Grid.** A `(2R + 1) × (2R + 1)` grid for board radius `R`, indexed `[r + R][q + R]`: 9 × 9 in v1. The cells that are not on the board are zero; there are 20 of them in v1.
- **Planes**, as `float32 [20, 9, 9]`:

| Planes | Content |
|---|---|
| 0–5 | acting side's pieces, one-hot by facing |
| 6–11 | opponent's pieces, one-hot by facing |
| 12 | acting side's health ÷ maximum health |
| 13 | opponent's health ÷ maximum health |
| 14 | centre tile |
| 15 | on-board mask |
| 16 | acting side's points ÷ points to win (a constant plane) |
| 17 | opponent's points ÷ points to win |
| 18 | turn ÷ (2 × round limit), which is turn ÷ 120 in v1 |
| 19 | phase: 1 while assignment is pending, else 0 |

### 10.2 Action indexing

- **Moves.** A move's **absolute index** is `tile_index × 42 + slot × 6 + facing`, giving 42 per tile: **2,562** in v1.
  - `tile_index` (0..60) is the moving piece's tile, in canonical order.
  - `slot` is 0 for a turn in place, or `1 + k` for a step in direction `k`.
  - `facing` is 0..5.
- The core's `legal_actions` lists actions in increasing absolute index.
- **Perspective indices** are what training sees: the absolute index of the action after the perspective rotation of 10.1. They are the same as absolute indices when Athens acts.
- A boolean **legal mask** over the 2,562 perspective indices is provided for every move decision.
- **Assignments.** An assignment is one bit per acting-side striker that has two options: 0 means front-left and 1 means front-right. It is exposed as a mask and a choice vector over tiles, both length 61 and in the acting perspective.

### 10.3 Symmetries

There are 12 transforms: `rotᵏ` and `mirror ∘ rotᵏ`, for `k = 0..5`.

| Transform | Tiles | Direction k | Facing f |
|---|---|---|---|
| `rot` (60° clockwise) | `(q, r) → (−r, q + r)` | `k + 1` | `f + 1` |
| `mirror` (left–right) | `(q, r) → (−q − r, r)` | `3 − k` | `6 − f` (N and S fixed) |

All indices are mod 6.

- The core provides permutation tables for tiles, the 2,562 move indices, and assignment bits under each transform. Training uses these to augment data 12-fold.
- **Equivariance** (section 3.10) is property-tested for all 12 transforms.

### 10.4 Python API (indicative)

```python
import phalanx
g = phalanx.Game(ruleset=None, seed=0)       # the default ruleset is phalanx-v1
g.observation()        # np.float32 [20, 9, 9]
g.legal_move_mask()    # np.bool_ [2562]
g.play_move(index)
g.phase                # "move" | "assign" | "over"
g.assignment_mask(side); g.assign(side, bits)
g.result               # None or (winner, reason)
g.to_ppn(); phalanx.Game.from_ppn(s); g.record()
phalanx.SYMMETRIES     # the 12 permutation tables
phalanx.VecGame(n)     # batched stepping into preallocated arrays, without holding the GIL
```

The package ships type stubs (`.pyi`).

### 10.5 Parity and throughput

- **Parity:**
  - 1,000 seeded random games played through Python produce byte-identical records to the same games played natively in Rust;
  - the same records replay identically through the WebAssembly build.
- **Throughput targets:**
  - the native core sustains **≥ 250,000 random plies per second on one core** of the development machine;
  - `VecGame` sustains **≥ 100,000 plies per second per core** from Python.

  A ply here is an action plus its combat. The first measurements are recorded in the repository.

---

## 11. Engineering standards

### 11.1 Test-driven development (mandatory)

This follows the owner's global instructions. The owner's standing rule is that all implementation work follows strict TDD, in this shape:

1. **Red before green.** Write the tests for a slice of behaviour first and watch them fail. Implement the minimum to pass. Then gate on lint, format, type-check and the full suite before the next slice.
2. **Exact expected outputs.** Use small, fully synthetic fixtures with hand-computed results, asserted exactly. Never test only shapes, or only that code ran.
3. **Mock at the seam.** Fake time sources, storage, the worker channel, and the Python/numpy boundary at their call boundary.
4. **Property tests** for algebraic laws: symmetries, notation round-trips, and invariants. Directed tests pin the boundary cases that the laws exclude.
5. **One end-to-end proof** through the cheapest real path, plus named honest fallbacks for anything that cannot get exact-output unit tests.

### 11.2 Test suites

| Suite | Content |
|---|---|
| Core rules | One exact-output test per rule clause in section 3. This includes every slot and group, both step directions, every legal facing, damage in every group with and without a wall, and simultaneous removal. It also covers the scoring moment, the contest, the 5-point win, annihilation, the double annihilation, round-limit adjudication with no scoring after turn 120, and the worked examples in 3.9. |
| Core properties (`proptest`) | Symmetry equivariance for all 12 transforms: legal actions, `apply_action`, `resolve_combat` and the preview. Invariants: no two pieces share a tile, every piece is on the board, 0 < health ≤ maximum, points never decrease, every game ends by turn 120. Random-play fuzzing: no panic on any sequence of calls. |
| Reference replay | See the note below this table. |
| Notation | Round-trip properties; strict parsing with typed errors; parser fuzzing that must not panic; golden strings for the starting position and 3.9. |
| Session | With a fake clock and exact milliseconds: window opening and closing, both clocks running in an assignment, timeouts in every mode, simultaneous timeout, pausing between windows. Also secrecy (the other side's view never contains a pending assignment), resignation, undo snapshots, and record contents. |
| AI | Always returns a legal action or assignment. Identical choices for the same seed, natively and under WebAssembly. Evaluation terms on hand-built positions with exact values. Wins ≥ **195 of 200** against a uniformly random mover (measured baseline: 200 of 200). |
| WebAssembly contract | The TypeScript side, against the real WebAssembly package in Vitest. Every protocol message round-trips, and hidden choices never appear in the viewing side's messages. |
| Interface components (Vitest) | The board renders 61 tiles at the specified geometry. For the 3.9 position with `g5-g6:NW` pending, the preview shows exactly the badges `2` on e5, `0–1` on f6, and `0` on g7, e4, d4 and g6, plus `?` on g6 and e5. The input state machine covers selecting, the corner-target sets, pending, cancelling and instant mode. |
| Animation | With injected time and a stubbed `requestAnimationFrame`, as proven in the prototype. At 140 ms each striker's offset is 9 units along its target direction and its spear angle equals the target direction. Health numbers have changed. Blocked strikes add the clang class. |
| End to end (Playwright) | A scripted game played through the real interface and worker from a fixed seed reaches the expected game-over screen. The copied record equals the expected record. The full suite runs on Chromium, with smoke tests on Firefox and WebKit. Screenshots of key states in light and dark are compared with approved baselines, which exist only in the pinned Linux CI container. |
| Python (milestone 4) | Observation planes for hand-built positions, masks, symmetry tables, the parity test, and throughput. |

**Reference replay (the end-to-end proof for the engine).** `tools/` drives the simulator in `spec/explorations/q20-sim` under v1 rules. It uses symmetric armor, forward-only movement with free turning, no two-strikes rule, health 4, Athens moving first, and both computer profiles.

- It exports at least **200 complete games** that end before the round limit. Games reaching the limit are excluded, because the simulator adds one extra scoring moment there, and the round-limit rule is covered by directed tests instead.
- It also exports **positions with their full legal-action sets and combat outcomes**.
- The engine must reproduce every legal-action set exactly. It must reproduce every post-combat position of every game, given the recorded action and the choices derived from the recorded strikes. The final result and reason must also match.

### 11.3 Code quality and leanness

- **Rust:**
  - stable toolchain pinned in `rust-toolchain.toml`;
  - `cargo fmt` clean, and `cargo clippy --all-targets -- -D warnings` clean;
  - documentation on every public item, with doctests for the notation examples.
- **TypeScript and Vue:**
  - `strict` TypeScript;
  - single-file components with `<script setup lang="ts">`;
  - ESLint and Prettier clean, and `vue-tsc` clean.
- **Python:** ruff clean and type-checked stubs.
- **Leanness:**
  - no speculative abstraction;
  - no dead code;
  - no dependency without a stated reason;
  - hot paths in the core allocate nothing per ply;
  - each module has one responsibility.
- **Reuse:**
  - the core serves every consumer;
  - the board renderer is a standalone component, so a future replay viewer can reuse it;
  - the clock logic lives only in the session.
- **Coverage:** at least 95% line coverage for `phalanx-core` and `phalanx-session`, measured with `cargo llvm-cov`, and at least 90% for web logic modules. Coverage is a floor, never the goal.

### 11.4 What "bounded" means

The owner asked for an engine that is *"properly tested and bounded"*. It means:

1. **Every input is validated at the boundary.** That covers rulesets, notation, actions, assignments and protocol messages. Invalid input returns a typed error.
2. **No panic is reachable from any public API.** Fuzzing and property tests enforce this.
3. **Every game terminates** within the round limit.
4. **Memory and time per call are bounded by the ruleset.** Nothing grows with game length except the record.
5. **Numeric types cannot overflow** within the ruleset's validated ranges.

### 11.5 Performance targets

| Target | Value |
|---|---|
| Native core, random plies | ≥ 250,000 per second on one core |
| Any authority call from the interface: the authority and its worker messaging | 99th percentile under 2 ms |
| Computer player's move | under 50 ms at the 99th percentile in the browser |
| Animation | 60 frames per second during combat on a 2020-or-newer laptop |
| Web bundle, excluding fonts | under 400 kB gzipped |

`criterion` benchmarks and a bundle-size check run in CI, and the results are recorded. The browser timing and frame-rate targets are measured and recorded, not asserted in CI.

The authority-call target leaves out any time a browser holds back the reply to a call made from an input until it has painted its next frame. Chromium does this for up to one frame, whatever the authority does.

### 11.6 Tooling and CI

- **GitHub Actions** runs on every push and pull request:
  - Rust format, lint, test and benchmark smoke run;
  - the WebAssembly build;
  - web lint, type-check, unit tests and Playwright end-to-end tests, headless;
  - from milestone 4, the Python build and tests.
- `main` must stay green.
- The same commands are documented in the repository README and run locally.

### 11.7 Development environment

The development machine is an Apple Silicon Mac. As of 2026-09-25 it has Python 3.12, Homebrew, git, gh, and Node.js 22 LTS through nvm, which is installed but not loaded by default.

| Tool | Need | Status |
|---|---|---|
| Rust stable (`rustup`), with the `wasm32-unknown-unknown` target, `clippy`, `rustfmt` and `llvm-tools` | milestone 1 onwards | to install |
| `wasm-bindgen-cli`, matching the `wasm-bindgen` crate version, and `wasm-opt` from binaryen | milestone 2 onwards | to install |
| Node.js 22 LTS and npm | milestone 2 onwards | present through nvm: `source ~/.nvm/nvm.sh && nvm use 22` |
| Playwright's browsers | milestone 2 onwards | to install through `npx playwright install` |
| `maturin`, in a project-local Python virtual environment | milestone 4 | to install |
| macOS `jsc`, for the reference-data generator | milestone 1 | present |

- Only the generator needs `jsc`. Its output is checked in, so CI never runs it.
- **Load limit:** heavy local jobs (benchmarks, simulator batches, test runs) run at most two processes at a time and at low priority. The owner works on the same machine.

---

## 12. Milestones and acceptance criteria

The owner's chosen order: be playing after milestone 2, and playing the computer after milestone 3.

### Milestone 1: the rules engine

- `phalanx-core` implements sections 3, 4 and 5, the symmetry transforms and action indices, with the API of 6.3.
- **Done when:**
  - every suite in 11.2 for the core and notation passes, including the reference replay of at least 200 simulator games and the reference legal-action sets;
  - the 12-symmetry equivariance properties hold;
  - the throughput target is met and recorded;
  - the coverage floor is met.

### Milestone 2: playable in the browser

- `phalanx-session` (without clocks), `phalanx-wasm`, the worker authority, and the Vue interface: Home, Local test game, Game, Game over.
- The interface includes scheme B input, the preview, assignment, the phase bar, the full combat presentation with the spear jab, fixed health numbers, both themes, undo in local test games, the move list, and copy record.
- **Done when:**
  - the owner can play a complete local test game;
  - the interface, animation and WebAssembly-contract suites pass;
  - a Playwright game from start to game-over passes.

### Milestone 3: the computer opponent and clocks

- `phalanx-ai` (section 7), all clock modes (section 8), the New game screen, Settings (preview, instant moves, animation speed), resignation, and resume after reload.
- **Done when:**
  - a full timed game against the computer is playable;
  - the AI and session suites pass, including the 195 of 200 criterion;
  - the Playwright game against the computer from a fixed seed matches its expected record;
  - timeouts are verified with a fake clock.

### Milestone 4: ready for training

- `phalanx-py`, as in section 10.
- **Done when:** the Python suites pass, including parity with native and WebAssembly records, and the throughput target is met and recorded.

**Later, in separate specs:** stronger AI (search, trained networks), online play (server authority, matchmaking, server-held presentation delays), the campaign, and a desktop or Steam build.

---

## 13. Details confirmed at approval

These details were filled in while drafting and confirmed when the owner approved the spec on 2026-09-25. They are listed for traceability.

1. **Round limit timing.** No scoring moment follows turn 120, so each side has 60 (3.5).
2. **Simultaneous timeout** is a draw (8).
3. **Notation design:** tiles a1–i9, facing codes, action, assignment, PPN and record formats (5).
4. **Training encoding:** 20 observation planes, 2,562 move indices, assignment bits (10).
5. **The definition of "bounded"** (11.4).
6. **Performance targets** (11.5) and **coverage floors** (11.3).
7. **CI on GitHub Actions** (11.6).
8. **Browser support list** (9.8).
9. **Local test games:** the side that moved assigns first (9.5).
10. **Clocks:** time stops while the page is closed; `s.t` display under 10 s (8).
11. **Computer player style:** the aggressive profile, 0.6 (7).
12. **Self-hosted fonts** (9.1).
13. **English only** in v1, and **no draw offers** (1.5).
14. **One action per turn**, fixed in v1 with no ruleset parameter for more (1.5).
15. **Ruleset validation bounds** (4).
16. **Details added in the final review:**
    - how the opponent's move is shown (9.6);
    - the `played` message (6.5);
    - the finished-game position form (5.5);
    - side-relative tie-breaks for the computer player (7);
    - undo depth, Rematch, the computer player's seed, snapshot versions and authority failure (6.4, 9.2, 9.7);
    - clocks in local test games (8);
    - the development environment (11.7).

---

## 14. Changelog

**v1.1 (2026-09-25): amendments from implementation planning.** The owner decided the first two; the rest were approved with the implementation plan. Detailed designs are in `spec/working/design-m1.md` and `spec/working/design-m2-m3.md`.

1. **The board never flips:** Athens is always at the bottom (owner).
2. **Empty phases are skipped** in the combat presentation (owner).
3. **Reference data format:** tab-separated notation text instead of JSON.
4. **Piece identifiers** live in the session, not in the core state.
5. **API:** operations are methods on `Ruleset`; parsing is canonical-only; `preview` returns `Result`; `strikers` works in any phase; the core exposes `walls`.
6. **Clocks** also stop during the move animation that comes before an assignment.
7. **`clocks` message:** no authority timestamp.
8. **Web tools:** the development-only tools the build needs are added to the allowed list.
9. **Interface:** a damage legend under the board; `?ppn=` starts a local test game from a position.
10. **Test scope:** end-to-end tests run fully on Chromium, with smoke tests elsewhere. Visual baselines exist only in Linux CI. Browser timing is measured, not asserted.
11. **Records:** no clock readings in v1; the rule for games that end mid-turn is defined.
12. **Other rulesets:** placement of fewer pieces than the row, and tile names for other radii.

**v1.2 (2026-09-26): the owner's changes during the build.**

1. **Side steps.** A step may also go into either side tile, never a rear tile. The facing rule after any step is unchanged: not facing back toward the tile it came from. Turning in place is unchanged. Simulated first (`q20-sim/exp14-*`): more flanking and earlier contact, no stalls, balance holds, and the kill-all path wins more games (46–77% instead of 14–42%). The owner chose it knowing that.
2. **Move history as a tree** (section 9.3): browse the moves of any game, and try variations in local test games and after a game ends. This replaces the earlier deferral of a finished-game viewer.

**v1.3 (2026-09-26): the owner's calls at the milestone 2 visual checkpoint.** The checkpoint page showed every screen and put each choice made while building milestone 2 to the owner, who decided each of them.

1. **Sparta's selection and targets** take a red family matching Athens' blue (9.1).
2. **Game over** gains Look over the game (9.2).
3. **Undo** keeps the move it takes back as a variation (9.3).
4. **Variations** move to their result without the combat presentation (9.3).
5. **The authority-call target** covers the authority and its worker messaging, not the time a browser holds a reply to an input until its next frame (11.5).

The owner also kept, unchanged: the last move's outline, Home offering only Local test game until milestone 3, and the interface's wording.

---

## Appendix A: decision provenance

| Decision | Where it was settled |
|---|---|
| Hex board, corner facing, strike geometry | Q11; `explorations/q11-facing.html` |
| Combat after every turn; one move per turn; no mods or first strike | Q5–Q6, Q15 |
| Hidden simultaneous target choice | Q14 (owner's proposal) |
| Front can block; symmetric armor (front +1, side 0, rear −1) | Q14, Q18; `explorations/q14-damage-floor.html` |
| Wall bonus +1 attack, counted once | Q16; `explorations/q16-wall-bonus.html` |
| Central Control, contested, scored at the start of your own turn; first to 5 or kill all | Q17–Q18; `explorations/q17-win-conditions.html` |
| Forward-only steps, step then face, turning in place kept | Q19 |
| No two-strikes rule, health 4, small board, no no-progress rule, round-limit tiebreak | Q20 rules review; `explorations/q20-sim/` |
| Local and computer modes; one-move AI first | Q21–Q22 |
| Rust engine, TypeScript and Vue 3, SVG | Q23–Q24 |
| Private GitHub repository | Q25 |
| Athens first; players choose sides | Q26 |
| Desktop first, click or tap only | Q27 |
| Corner-tap input, End turn, preview (both player settings) | Q28; `explorations/q28-move-input.html` |
| Local mode is a testing tool; online is the real target | Q29 |
| Clock modes; any timeout loses | Q30 |
| Milestone order; training specified now, built last | Q31 |
| Spear-jab animation; fixed health numbers | Q31–Q32 feedback |
| Screens and extras | Q33 |
| Side steps; move-history tree | owner, during the build (2026-09-26) |
