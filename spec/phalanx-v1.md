# Phalanx v1: specification

| | |
|---|---|
| **Status** | Approved for implementation (v4.2). The owner approved v1.0 on 2026-09-25 ("Do it. Implement."). The revisions since: v1.1 the amendments from implementation planning; v1.2 the owner's changes during the build (side steps and the move-history tree); v1.3 the owner's calls at the milestone 2 visual checkpoint; v2.0 the owner's rules v2 (walls, breadth, depth, damage tallied per defender, and eleven hoplites a side, ruleset `phalanx-v2`); v2.1 the centre tile's +1 attack; v2.2 the two-tile first step and tile names on the board; v2.3 the plumbing for the owner's search (6.7); v2.4 the first search player, Diogenes v0.1 (6.8); v2.5 the scaffold of the first neural approach, Achilles v0.0 (6.9); v2.6 the first trained network, Achilles v0.1, and the training support it needs (6.10, 10); v3.0 rules v3, in which depth comes only from supporters that face the same way, and Diogenes v0.2 (3.3, 4, 6.8); v4.0 rules v4, in which each direction's armor meets the strikes from that direction (3.3, 4); v4.1 Diogenes v0.2 as the browser's opponent, with a fourth strength of 100,000 simulations (7, 9.2); v4.2 marks in the notation for the hoplites that fall and the points scored (5.4, 5.6, 9.3). "v1" in the title names the first release, whose scope is unchanged. See section 14. |
| **Date** | 2026-09-25 |
| **Owner** | Rocco Vivier (product vision, every design decision) |
| **Implemented by** | Claude Code, in this repository (`github.com/yesteryearer/phalanx`, private) |
| **Source of truth** | This document. Where an exploration page or the working notes disagree with it, this document wins. |
| **Background** | `spec/working/discovery-notes.md` (every decision with the owner's own words), `spec/working/research-notes.md`, `spec/explorations/` (interactive pages and the simulators behind them) |

The key words **must**, **must not**, **should** and **may** are used as in RFC 2119. Details filled in during drafting were confirmed at approval; section 13 lists them.

---

## 1. Purpose and scope

### 1.1 The game

Phalanx is a chess-inspired, turn-based strategy game for two sides, Athens and Sparta, on a hexagonal board. Every piece is a Greek hoplite with a facing, health, attack and armor. On your turn you move one hoplite, and a hoplite's first step may cover two tiles. Then every hoplite on the board that has an enemy in front of it strikes, all at the same moment. Hoplites shoulder to shoulder form walls that armor their fronts, ranks behind a hoplite add weight to its strike, and a hoplite on the centre tile strikes harder. Where a hoplite has two enemies in front, its owner secretly picks one, and both sides reveal their picks together. Nothing is random: the whole board is visible to both players, and the only hidden information is the target choices in each combat. You win by holding the centre tile long enough to score 5 points, or by destroying every enemy hoplite.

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
  - Stronger AI, such as trained networks. The first search player, Diogenes v0.1 (6.8), is built in milestone 3 on the plumbing of 6.7. The first neural approach, Achilles, begins as the scaffold v0.0 (6.9), with a pretend network until one is trained.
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
| **Flank** | A piece's right flank is its right side tile and its front-right tile; its left flank is its left side tile and its front-left tile. |
| **Wall** | Two adjacent friendly pieces form a wall when each has the other on the flank facing it (3.3). |
| **Breadth** | Front armor from walls: +1 for each flank that holds a wall partner (3.3). |
| **Support**, **depth** | A friend in one of a piece's rear tiles that faces the same way supports it. Depth is the attack a piece gains from its supporters and from theirs (3.3). |
| **Hit** | All the strikes on one piece in one combat, tallied into its damage direction by direction (3.3). |
| **Action** | What a side does on its turn: a **step**, a **two-tile step** or a **turn in place**. |
| **Two-tile step** | Two steps taken without stopping, as one action. Only a hoplite that has not yet **stepped**, that is, made a step or a two-tile step, may take one (3.6). |
| **Turn** | One side's action followed by one combat. Turns are numbered 1 to 120 and alternate sides; Athens plays the odd turns. |
| **Round** | Two consecutive turns, Athens then Sparta. The limit is 60 rounds. |
| **Combat** | After every action, every piece with an enemy in a front tile makes one **strike**. |
| **Assignment** | Choosing the target of each striker that has enemies in both front tiles. Both sides choose simultaneously and in secret, then **lock in**. |
| **Reveal** | Both sides' assignments made public together, just before damage. |
| **Centre** | Tile e5, the axial origin. **Holding the centre** means having a piece on it while no enemy piece is on any of its six neighbours. A piece standing on it strikes with +1 attack (3.3). |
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

- Each piece has a **side**, a **kind**, a **tile**, a **facing**, **health**, and whether it has **stepped** yet (3.6). The **session** gives each piece a stable identifier for the length of a game, for the interface. The rules never use identifiers, so the core state has none.
- Each kind defines **attack**, **armor**, **maximum health** and a **movement rule**.
- **The hoplite**, v1's only kind: attack **1**, armor **0**, maximum health **4**, movement rule "forward step", whose first step may cover **2** tiles (section 3.6).
- A strike from attacker P lands on defender D in the group (front, side or rear) of P's slot relative to D's facing (section 3.2).
- **Walls.** Two adjacent friendly pieces A and B form a **wall** exactly when each has the other on the flank facing it: B on A's right flank and A on B's left flank, or B on A's left flank and A on B's right flank (glossary).
  - So a wall holds when the two face the same way, when one is turned one corner in toward the other, or when both are. Facing away breaks it.
  - Of the 216 ways two neighbours can stand (6 directions, 6 × 6 facings), 48 are walls, 8 in each direction.
  - The relation is symmetric, and its two cases never hold together, so every wall has one **left member**: the one with the other on its right flank.
- **Breadth.** A piece gains **+1 front armor**, the ruleset's breadth, for each of its flanks that holds at least one wall partner: 0, 1 or 2. Breadth counts only against strikes on its front.
- **Depth.** A friend in one of a piece's two rear tiles **supports** it when it faces exactly the same way: only hoplites facing north support a hoplite facing north. Such a friend always has the piece in one of its front tiles.
  - A piece's **depth** is **+½ attack**, the ruleset's depth, for each of its supporters, plus +½ for each distinct friend that supports one of those supporters, one rank further back. So a whole file faces one way.
  - Neither the piece itself nor its other supporter can support one of its supporters: a supporter's own supporters stand in its rear, while those two stand in its front or on its side. Facing as the piece does, the two supporters share the tile directly behind it, two back. So depth is at most 2½: 2 supporters, then 3 behind them.
  - **Rules v2** (`phalanx-v2`) let a friend support whenever the piece stood in one of its front tiles, so it could also be turned one corner in toward the piece: the rear-right supporter one corner anticlockwise, the rear-left one corner clockwise. Depth was then at most 3: 2 supporters, then 4 behind them.
- **The centre.** A piece standing on the centre tile gains **+1 attack**, the ruleset's centre bonus, whether or not its side holds the centre (3.8).
- **A strike's attack** is the striker's attack plus its depth, plus the centre bonus if it stands on the centre.
- **Damage is tallied per defender, direction by direction.** In each combat, the strikes that land on one defender D count together by the direction they land from: its front, a side or its rear.
  - For each direction struck, the **attack** is the sum of the attacks of the strikes landing there, and the **armor** is D's armor in that direction: D's armor + 1 + breadth against the front, D's armor against a side, D's armor − 1 against the rear.
  - What gets through in that direction is its attack less its armor, never below 0.
  - The **damage** is the sum of what gets through in every direction, rounded down.
  - In the owner's words: "if two are striking from the front, you only block a total of 1."
  - **Rules v3 and v2** (`phalanx-v3`, `phalanx-v2`) tallied all the strikes on a defender against its armor in the weakest direction struck. So one strike on a side or the rear let the others through at that armor too.
- **In integers.** The engine counts attack in **half-points**, so it needs no fractions: damage = `Σ max(0, attack_d − 2 × armor_d) / 2`, rounded down, over the directions d struck, with attack in half-points and armor and damage in whole points. The half-points left over in every direction are added before the one rounding.
- **The damage table.** With the default numbers, no supporters and no striker on the centre, the rule gives this table. It is what the interface teaches; the engine uses the rule. Where strikes land in different directions, each direction's armor meets its own strikes: a front strike and a side strike on a lone hoplite do 0 + 1 = 1.

| Where the strikes land | Armor | One strike | Two strikes |
|---|---|---|---|
| front, no wall partner | 1 | 0 | 1 |
| front, a wall partner on each flank | 3 | 0 | 0 |
| side | 0 | 1 | 2 |
| rear | −1 | 2 | 3 |

- **Strikes combine.** Two strikes on one defender can do what neither does alone. Each supporter adds ½ to a strike, and standing on the centre adds 1. v1's "no two-strikes rule" is gone (3.11).

### 3.4 Starting position

- **Athens:** eleven hoplites filling the two rows nearest its edge: row `r = +3`, which is `q = −4..1`, tiles **a2 to f2**, and row `r = +4`, which is `q = −4..0`, tiles **a1 to e1**. All face **N** at full health, and none has stepped.
- **Sparta:** the 180° rotation of Athens: rows `r = −3` (tiles **d8 to i8**) and `r = −4` (tiles **e9 to i9**). All face **S** at full health, and none has stepped.
- Points are 0–0, it is turn 1, and **Athens moves first**.
- **Other rulesets:** the pieces fill the starting row, then each row behind it toward the side's own edge. When they run out part-way through a row, that row's pieces are centred in it. With an odd gap, the extra empty tile goes on the row's higher-file end for Athens, mirrored by the rotation for Sparta.

Position notation (section 5.5):

```
A M 1 0-0 AHa1N4* AHb1N4* AHc1N4* AHd1N4* AHe1N4* AHa2N4* AHb2N4* AHc2N4* AHd2N4* AHe2N4* AHf2N4* SHd8S4* SHe8S4* SHf8S4* SHg8S4* SHh8S4* SHi8S4* SHe9S4* SHf9S4* SHg9S4* SHh9S4* SHi9S4*
```

- **Legal actions.** Athens has exactly **221** in the starting position:
  - each of the six front-row hoplites has 2 front steps × 4 facings plus 5 turns, 78 in all;
  - their two-tile steps, all through their front tiles: 17 each for a2 and f2 at the ends, and 21 each for the inner four, 118 in all;
  - the five behind them can only turn, 25 in all.

  No side step is possible: every side tile is occupied or off the board.
- **Bonuses at the start:**
  - the front row's inner four (b2–e2) have breadth 2 and depth 1, and its ends (a2, f2) breadth 1 and depth ½;
  - the back row's inner three (b1–d1) have breadth 2, its ends (a1, e1) breadth 1, and none has depth.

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
- **Two-tile step.** A piece that has not yet stepped may instead take two steps without stopping, as one action:
  - each step goes into one of its front or side tiles **as it faced when it set off**, directions `f+4`, `f+5`, `f` or `f+3`;
  - the tile between the two steps must be on the board and empty, and so must the tile it ends on, **two tiles** from where it began;
  - it then faces as after its second step: any of the four facings that do not have the tile between in front of them.

  Some tiles two away have two paths, one through each of two tiles between. The piece may end facing any way that a **clear** path allows: a piece on the tile between shuts that path, and with it the facings only that path allows. From any facing, a piece can reach the seven tiles two away that lie ahead of it or level with it.
- **Turn in place.** Change the piece's facing to any of the other five facings, without moving.

These rules also hold:

- A step or a two-tile step always moves **first** and faces **second**; never turn-then-step, and never a turn between the two steps.
- A piece **has stepped** once it has made a step or a two-tile step. Turning in place does not use up the two-tile step.
- Stepping away from an adjacent enemy is allowed: there is no pinning and no zone of control.
- Pieces never share a tile or leave the board.

Two facts useful for testing:
- The facing a piece already had is always legal after any step or two-tile step.
- A piece in the open has 21 actions: 16 steps (4 directions × 4 facings) and 5 turns. One that has not stepped has 31 two-tile steps more, 52 in all.

The two-tile steps of an Athenian piece on e3 facing N that has not stepped, each tile's facings in index order:

| Case | Two-tile steps |
|---|---|
| Alone | 31: to g3 (N NE SE S), g4 (N NE SE S NW), g5 (N NE SE NW), f5 (N NE SE SW NW), e5 (N NE SW NW), d4 (N NE S SW NW) and c3 (N S SW NW) |
| A friend on e4 | 25: e5 is out of reach, since its only path runs through e4; f5 loses SE and d4 loses S, which only their paths through e4 allow |

### 3.7 Combat

1. **Strikers.** Every piece on the board, on either side, with at least one enemy in its front tiles is a striker. The board used is the one immediately after the action.
2. **Targets.** A striker with one enemy in front strikes it. A striker with enemies in both front tiles strikes **exactly one** of them, chosen by its owner.
3. **Assignment.**
   - Each side chooses a target for each of its strikers that has two options, then locks in.
   - The choices are **simultaneous and hidden**: neither side sees the other's until both have locked in.
   - A side with no such strikers has nothing to choose, and counts as locked in straight away.
4. **Reveal.** Both assignments become public together.
5. **Resolve.**
   - Each defender's damage is tallied from every strike that lands on it (section 3.3), on the **pre-damage** board: walls, breadth, depth and the centre bonus are all judged on that same board.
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

The turn number and points are illustrative. Every supporter in this position faces its piece's way, so its numbers hold under rules v3 as they did under v2. Every defender below is struck from one direction only, so they hold under rules v4 too. Every line below was computed with the rules code of `spec/explorations/v2-breadth-depth.html`, independently of the engine; `spec/explorations/v2-check/worked-example.js` adds the centre bonus, which the page predates.

| Case | Expected |
|---|---|
| Actions for the hoplite on g5 | 21: 5 turns, then steps to h5 (facings N, NE, SE, S), f5 (N, S, SW, NW), g6 (N, NE, SW, NW) and h6 (N, NE, SE, NW). Athens has 98 actions in all. |
| Bonuses | c4: breadth 1 (d4), depth ½ (b3 behind it). d4: breadth 2 (c4 and e4). e4: breadth 1 (d4). e5: depth 1 (f6 supports it, and g7 supports f6), and +1 on the centre. c6 and d6: breadth 1 each (a wall). f6: depth ½ (g7). |
| Combat if Athens makes a quiet move | d4→e5 and e4→e5, front strikes of attack 1: e5 takes 1, against its front armor of 1. e5 chooses e4 or d4: a front strike of attack 3 (1, depth 1 and the centre's 1), against front armor 2 on e4, for 1, or 3 on d4, for 0. |
| After `g5-g6:NW` | g6 chooses f6 (side, attack 1: 1) or g7 (front, attack 1 against armor 1: 0); g7→g6 front, attack 1 against armor 1: 0; the e5 strikes as above |
| After `g5-g6:SW` instead | g6→f6 side for 1, and g7→g6 hits its **side** for 1: the facing matters |
| After `g5-g6:NW` with choices A `g6>f6`, S `e5>e4` | e5 goes from 2 to 1, and e4 and f6 from 4 to 3; nobody falls |
| After `c4-c5:N` (the trap) | c5 is struck by c6 and d6, front strikes of attack 1: together they do 1, against its front armor of 1. c5 can only hit their fronts, armor 2 from their wall, for 0. With c4 gone, d4 has one wall partner left, so e5's strike would do 1 to d4 as well as to e4. |

### 3.10 Properties the rules must satisfy

- **Deterministic.** The same state and the same inputs always produce the same result. There is no randomness anywhere in the rules.
- **Symmetric.**
  - The rules are invariant under all **12 symmetries** of the hexagon: the six rotations and their mirror images.
  - Mapping a state and an action through any symmetry, then applying the action, gives exactly the mapped result of applying the original action to the original state.
  - The same holds for legal-action lists and combat outcomes. Section 10.3 gives the maps.
  - The starting position maps onto itself under the mirror, and onto Sparta's under the 180° rotation. For other rulesets the rotation always holds, and the mirror holds unless a row's gap is odd.
- **Terminating.** Every game ends within 120 turns.

### 3.11 Rules deliberately absent

- no no-progress rule;
- no repetition rule;
- no pie rule or komi: balance was measured at 45–54% for the first mover under v1.3's rules, and is not yet re-measured under v2;
- no draw offers;
- no first strike;
- no mods;
- no pushing.

Each was considered and rejected or deferred, as recorded in the working notes.

---

## 4. Ruleset parameters

Every number above lives in one immutable, validated `Ruleset`. The game ships the default; other values exist for experiments and future tuning.

| Parameter | Default | Validation |
|---|---|---|
| Board radius | 4 | 2..=8 |
| Pieces per side | 11 | 1..=16, and no more than the rows from the starting row to the edge hold |
| Starting row distance from the centre | 3 | 1..=radius |
| Hoplite attack / armor / maximum health | 1 / 0 / 4 | attack 1..=9, armor 0..=8, health 1..=20 |
| Hoplite first step: the most tiles it may cover (3.6) | 2 | 1..=2 (1 means no two-tile step) |
| Breadth: front armor for each flank with a wall partner | 1 | 0..=3 |
| Depth: attack for each supporter, in half-points | 1 (that is, ½) | 0..=4 |
| Support: which friends behind a piece support it (3.3) | the same facing | the same facing (rules v3), or rules v2's: having the piece in a front tile |
| Tally: which armor a defender's strikes meet (3.3) | each direction's own | each direction's own (rules v4), or rules v2's and v3's: the weakest direction struck, for all of them |
| Centre bonus: attack for a piece on the centre tile, in half-points | 2 (that is, 1) | 0..=4 |
| Points to win | 5 | 1..=20 |
| Round limit | 60 | 1..=200 |
| Tiebreak order at the round limit | points, then pieces, then draw | fixed |

- An invalid parameter set is rejected with a typed error; it never panics.
- A ruleset has a stable **identifier**: `phalanx-v4` for the default, `phalanx-v3` for rules v3 (the default's numbers with the weakest direction's tally), `phalanx-v2` for rules v2 (v3's with v2's support rule), otherwise a canonical parameter string. That string ends in `,support=same` when it has v3's support rule, and then `,tally=direction` when it has v4's tally. Every game record carries it. `phalanx-v3` and `phalanx-v2` stay recognised, so every game recorded before rules v4 still replays. `phalanx-v1`, the first rules, is no longer recognised.
- Sixteen pieces a side is the most the engine's fixed-size state holds.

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
- **Two-tile step:** written the same way, to the tile two away, for example `e3-f5:N`. The tile between is not written: whichever clear path the piece took, it ends in the same place facing the same way.
- **Turn in place:** `<tile>:<facing>`, for example `g5:NE`.

### 5.4 Combat choices and marks

- One side's assignment is written `<side letter>: <striker>><target> ...`, listing only strikers that had two options, in canonical tile order. For example: `A: g6>f6`.
- An empty assignment is omitted.
- **Marks** say what a turn's combat did:
  - `x<tile>` for each hoplite that fell, named by the tile it fell on, in canonical tile order;
  - then `+A` or `+S` if the next turn's scoring moment gave that side a point (3.5).
  - Marks are separated by single spaces, for example `xf5 xf6` or `xc4 +A`. A turn in which nothing fell and nobody scored has none.
  - The point goes with the turn it follows, which is where the board shows it, so a game won on the centre ends with its fifth point on the last line.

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
- `<piece>`: `<side><kind><tile><facing><health>`, then `*` if the piece has not yet stepped (3.6). The kind is `H` for hoplite. For example, `AHd4N3` is an Athenian hoplite on d4 facing N with 3 health, and `AHc2N4*` one on c2 that has not stepped. A position written without stars is one in which every piece has stepped.
- Pieces are listed Athens first, then Sparta, each side in canonical tile order.

- A phase-`M` position is the state **after** that turn's scoring moment, with the side about to act. This matches what `resolve_combat` returns.
- The canonical form is unique, so two states are equal exactly when their canonical PPN strings are equal.
- Piece identifiers are not part of PPN: parsing assigns them in canonical order.

### 5.6 Game records

A game record is a text file in a PGN-like format. Tags come first, one per line; turns follow, one per line.

```
[Game "Phalanx"]
[Ruleset "phalanx-v2"]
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
- **Each turn line** is the turn's number, its action, each side's assignment if it has one, then its marks (5.4). For example, `28. b4-b3:NE [S: b3>c4] xc4 +A`: Athens' c4 fell, and Athens scored at turn 29's scoring moment.
  - The marks are always printed.
  - A record may leave them out, as every record written before v4.2 does; it still replays.
  - Marks a line has must be exactly what the turn's combat did, or the record is refused.
- A game that ends by time or resignation while assignments are pending ends its record with the bare action of that turn, which has no marks.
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
  phalanx-search/          the game interface the search works through, SplitMix64, toy games with known
                           answers, and the search (6.7–6.9). No dependencies at all.
  phalanx-ai/              the Player interface, the one-move and uniform players, Phalanx as a game for the
                           search, leaf values, Diogenes, Achilles and the pretend network, the walk-through,
                           and the arena where players meet (6.6–6.9, 7).
  phalanx-wasm/            WebAssembly bindings (wasm-bindgen) exposing the authority API.
  phalanx-learn/           training support (10): the network's inputs, batched evaluation for many searches
                           at once, self-play, game records, the sample store and the Diogenes ladder.
  phalanx-py/              the engine as a Python module (PyO3 and maturin), phalanx_train._engine: a thin
                           layer over phalanx-learn, built on its own, outside the Cargo workspace.
python/                    phalanx_train (6.10): the network in PyTorch, training, checkpoints, the model
                           registry, the ladder's crossover and the command line.
web/                       Vue 3 + TypeScript + Vite app; the Web Worker hosts phalanx-wasm.
tests/reference/           shared data in tab-separated notation text, checked in: the simulator's games and positions
                           (generated by tools/) and the browser games (written by a core test).
tools/                     the reference-data generator (it drives spec/explorations/q20-sim) and benchmark scripts.
spec/                      this spec, explorations, working notes.
.github/workflows/         CI.
```

- Each crate has one reason to exist and one set of consumers.
- The core is reused by the session, the AI, the bindings and the future server.
- The session is reused by the WebAssembly authority now and a server later.

### 6.2 Dependency rules

- `phalanx-core` and `phalanx-search` depend on nothing outside `std`, and contain `#![forbid(unsafe_code)]`.
- `phalanx-session` depends only on `phalanx-core`, and `phalanx-ai` only on `phalanx-core` and `phalanx-search`, apart from test-only crates and the runtime crates allowed below.
- `phalanx-learn` depends only on `phalanx-core`, `phalanx-search` and `phalanx-ai`, and `phalanx-py` on those and on `pyo3` and `numpy`. The Python package depends on PyTorch and NumPy, with pytest, Hypothesis, mypy and ruff for development.
- **Floating-point arithmetic is forbidden in `phalanx-core`**: all rules are integer arithmetic. The search and the AI may use floats (sections 6.7 and 7).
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
  - `legal_actions(&State) -> iterator of Action`: turns in place, steps and two-tile steps, in increasing **absolute action index** (section 10.2);
  - `random_action(&State, below) -> Option<Action>`: one legal action drawn uniformly without listing them all, where `below(n)` returns a uniform draw below n. It draws a candidate from the pieces' tables and draws again while the candidate is illegal. Every legal action is exactly one candidate, so each is equally likely;
  - `strikers(&State) -> for each striker, its target options`, a query on the current board in any phase; in phase C it is the pending combat;
  - `walls(&State)`: every wall pair, each once, named left member first;
  - `supports(&State)`: each supporter with the piece it supports;
  - `bonus(&State, tile)`: the piece's breadth (front armor) and its attack bonus, depth plus the centre bonus (in half-points);
  - `holds_centre(&State, side)`: whether the side holds the centre (3.8), the test the scoring moment applies;
  - `pending(&State)`: the combat the board holds, as a preview, in any phase.
- **Transitions** (pure functions returning new values):
  - `apply_action(&State, Action) -> Result<State /* phase C */, ActionError>`;
  - `resolve_combat(&State /* phase C */, &Assignment /* A */, &Assignment /* S */) -> Result<(State, CombatReport), AssignmentError>`.

  Each side's assignment must name a target for exactly that side's two-option strikers, no more and no fewer. Each target must be one of that striker's two options.

  `resolve_combat` covers the whole of steps 3–6 of section 3.5: the reveal, the damage, the annihilation and round-limit checks, and the next turn's scoring moment. Scoring can end the game.
- **CombatReport** lists every strike (attacker, defender, group, attack), every **hit** (the defender, its tallied attack, its armor in the weakest direction struck, and its damage), the pieces removed, any points scored, and the result.
- **Preview.** `preview(&State, Action) -> Result<Preview, ActionError>` is `pending` of the position after the action. A preview gives:
  - the certain strikes (single-option strikers);
  - the possible strikes (two-option strikers, with both options);
  - each defender's damage range, from the tally of its certain strikes to the tally of every strike that could land on it. Both ends are reachable, because each chooser's two options are different pieces.
- **Units.** Attack is in half-points everywhere in the API, and armor and damage are in whole points.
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

- The interface **never computes rules itself**. Legal actions, previews, combat outcomes and the formation marks (wall pairs, supports, and each piece's breadth and attack bonus) all come from the authority, so the engine stays the only source of truth.
- Messages are plain serialisable data: actions in notation or index form, and states as views.

### 6.6 Player interface

```rust
trait Player {
    fn choose_action(&mut self, s: &State) -> Option<Action>;
    fn choose_assignment(&mut self, s: &State, side: Side) -> Assignment;
}
```

- A player sees only what its side may see. The public view is the core `State`: pending picks live in the session, never in the state.
- `choose_action` returns `None` when no action is owed. `choose_assignment` returns no picks when the side has none to make.
- Players are seeded and deterministic.
- The v1 computer player is one implementation. Future search and network players are others, and they plug in without changes elsewhere.

### 6.7 Search plumbing

This section specifies everything around the search, which was built first; the search itself is 6.8. The detailed design and its fixtures are in `spec/working/design-search.md`.

- **The game interface** (`phalanx-search`). The search works on any two-player, zero-sum game through one small interface, so that it can be proven on toy games whose answers are worked out by hand before it plays Phalanx:

  ```rust
  pub enum Node { Move(Player), Joint([u32; 2]), Over(f32) }
  pub trait Game {
      type State: Copy;
      type Action: Copy + Eq;
      fn node(&self, s: &Self::State) -> Node;
      fn actions(&self, s: &Self::State, out: &mut Vec<Self::Action>);
      fn play(&self, s: &Self::State, a: Self::Action) -> Option<Self::State>;
      fn play_joint(&self, s: &Self::State, picks: [u32; 2]) -> Option<Self::State>;
  }
  ```

  - `Move(p)`: player p picks one of the position's actions.
  - `Joint(counts)`: both players pick at the same moment, neither seeing the other's pick, each an option below its count. A player with nothing to choose has one option.
  - `Over(payoff)`: the game is over. The payoff is the first player's, and the second's is its negation.
  - An action or pick the position does not offer gives `None`. No call can crash, and a search that passes the wrong position's action cannot go on unnoticed (the owner's call, 2026-09-27).
- **Phalanx as a game** (`phalanx-ai`), with Athens as the first player:
  - A position awaiting an action is a `Move`. Its actions are the legal actions in index order (6.3).
  - **The assignment step is a decision in the search.** When some striker of either side has two targets after an action, that position is a `Joint`. Each side's option is a number whose bit j picks the target of its j-th two-option striker in tile order: 0 for front-left and 1 for front-right, as the assignment bits of 10.2. A side with k such strikers has 2^k options, and a side with none has one. Every combination of both sides' picks, 2^kA × 2^kS in all, reaches its own position. Since neither side sees the other's picks, the search weighs each side's picks against every possible pick of the other side, rather than assuming one reply.
  - A combat in which no striker has two targets has nothing to decide, so it resolves as part of the action (as 3.7 and 9.5 skip it).
  - The payoff to the winner is `1 − turn / 10,000`, so that quicker wins count a little more, and the loser's is its negation; a draw is 0 (the owner's call, 2026-09-27). The latest win, at turn 120, is still worth 0.988.
- **Toy games:** Nim, a small minimax tree, matching pennies, a biased rock-paper-scissors, and a game that moves and then picks jointly. Each has its value and best play in its documentation.
- **Players and the arena.** The one-move and uniform players of section 7 implement the player interface (6.6), and so will the search's player. The **arena** plays any two players against each other, headless:
  - every pairing is played twice from the same seeds, once from each side;
  - it is deterministic: the same results and records whatever the number of threads, which is 2 by default under the development machine's load limit;
  - it reports each player's score with a 95% interval, the results by side and by ending, and, on request, every game's record (5.6).
- **Leaf values:** a uniformly random playout for any game; for Phalanx, a faster one that draws each action with the core's `random_action` (6.3) instead of listing them all; and section 7's evaluation turned into a value between −1 and 1, with a term for holding the centre (6.8).
- **Speed.** The calls the search makes are benchmarked and recorded (11.5). The core is profiled and optimised where the profile points, with its behaviour unchanged, and each change is benchmarked before and after.

### 6.8 The search: Diogenes v0.1 and v0.2

Diogenes v0.1 is the first search player: Monte Carlo tree search with no network and no priors, in `phalanx-search`, played through `phalanx-ai`. Claude writes it, test-first (the owner's call, 2026-09-27). The design, its fixtures and its slices are in `spec/working/design-diogenes.md`.

- **The loop.** Each simulation walks down the tree from the root, adds one new position, values it, and passes the value back up to the root. The budget is counted in simulations. Each decision builds a fresh tree.
- **Moves: PUCT,** with equal priors.
  - Every option is tried once before any is tried twice.
  - After that, the walk takes the option with the highest value plus `c(N) · (1/n) · √N / (1 + visits)`. Here N is the position's visits, n its options, and c(N) = c_init + ln((N + c_base + 1) / c_base), AlphaZero's schedule.
  - The move played is the most visited, and among equally visited moves the one with the best value.
- **Joint picks where both sides choose: regret matching+, in the table version.**
  - Every combination is tried once first.
  - After that, each visit plays one round of regret matching+ on the table of the children's current values. Then it refines one entry, drawn from each side's current mix with 10% even picks.
  - The joint pick passes up the table's value under the average mixes.
  - A table of more than 64 combinations uses sampled regret matching instead.
  - Diogenes' own pick is drawn from its average mix, after options under 5% are dropped.
- **Joint picks where one side chooses** are ordinary decisions for that side, searched by PUCT.
- **The leaf value** is the heuristic of 6.7, plus 12.5 score points (half a point) for the side that holds the centre (3.8). A position whose combat is pending is valued after resolving that combat with both sides' stand-in picks. Section 7's evaluation and the one-move player are unchanged.
- **Determinism:** the same seed gives the same search on the same machine. Across platforms, the logarithm may differ in its last bit (the owner's call).
- **Bounded** (11.4): no call panics, and a game that breaks its contract stops the search with an error. A tree holds at most one node per simulation, plus the root.
- **In the arena** it plays as `diogenes`, at 3,000 simulations and c_init 1.25 by default (the acceptance sweep's choice, BENCHMARKS.md), or as `diogenes:sims=<n>:c=<c_init>`.

**Diogenes v0.2** (the owner's call, 2026-09-29) is v0.1 with one addition: he never leaves free damage on the table at a pick. The design is in `spec/working/design-v3-diogenes-v0.2.md`.

- **The rule.** At a joint pick, if exactly one of a side's assignments deals damage to an enemy piece, the side plays it, whatever the search chose. With none, or with two or more, nothing changes. An assignment is judged whole, since strikes on one defender add up, and a kill is damage. In the owner's words: "it is a final filter, changing nothing under the other conditions."
- **Where it applies:** at every pick the search settles, as the last step.
  - Where one side chooses, it follows PUCT's choice; where both choose, it follows each side's draw; and it applies to his own pick.
  - Each option is still tried once, and PUCT's scores, the priors and regret matching's arithmetic are unchanged.
  - It never applies to a move. His moves can still differ from v0.1's, because the values the search passes up from the picks below reflect it.
- **Only Diogenes.** Achilles' game has no filter: "I don't want to be prescriptive about the neural net."
- **In the arena** he plays as `diogenes:v=0.2`, with v0.1's settings and options; `diogenes` stays v0.1.
- **In the browser** he is the computer's player at every strength (7, 9.2).

### 6.9 The first neural approach: Achilles v0.0

Achilles is the first neural approach: Monte Carlo tree search guided by a network's priors and value, as AlphaZero's is. The owner's call (2026-09-27): "don't change Diogenes, keep him as is with his strategy, make a new one achilles, the first neural approach."
- v0.0 is the scaffold. A pretend network stands in, only for testing, until a trained one replaces it.
- The first trained network makes v0.1.
- The design, its fixtures and its slices are in `spec/working/design-achilles.md`.

**Models and versions.** A dramatic shift in approach coins a new model and version (the owner's rule). A smaller change makes a new version of the same model.

**One search.** Achilles runs on the search of 6.8, which gains what he needs. Diogenes keeps his settings, and tests pinned before the change hold him to his earlier results, bit for bit.

**The guided search.** The settings gain `first_play`: Diogenes' `Untried` by default. `Fixed(x)` and `Reduced(r)` guide the search with priors.
- **One call per new position.** Each new position where one player chooses is valued and given its priors in one call to the evaluator, as a network gives both at once.
- **What counts as priors.** One weight per option, finite and 0 or more, with a positive total. They are scaled to sum to 1. Anything else stops the search with an error.
- **The choice.** The walk takes the option with the highest `q + c(N) · P · √N / (1 + visits)`, where an untried option's q is:
  - x under `Fixed(x)`, where AlphaZero's is 0;
  - or, under `Reduced(r)`, the position's own value less r times the square root of the tried options' priors, where KataGo's r is 0.2.

  Ties go to the higher prior, then the lowest option.
- **Joint picks where both sides choose** keep the regret matching+ of 6.8, with no priors.

**The pretend network,** only for testing:
- its value is Diogenes' leaf value;
- each option's prior is `exp((v − v_best) / 0.1)`, where v is that leaf value of the position the option reaches, to the chooser.

**Achilles v0.0's settings** are AlphaZero's: 800 simulations, c_init 1.25, c_base 19,652, an untried option worth 0, and the most visited move played. His picks follow Diogenes' rule. In the arena he plays as `achilles`, or `achilles:sims=<n>:c=<c_init>`.

**The window and the walk-through.**
- The search offers a read-only view of its tree: the last simulation's path, each vertex, and how each option is weighed.
- The `walkthrough` program uses it to write every trip of a search as JSON, for the walk-through page.

### 6.10 The first trained network: Achilles v0.1

Achilles v0.1 is Achilles guided by a trained network. The owner decided its design one item at a time on 2026-09-27, and then said: "Okay, you are free to do the ENTIRE implementation in code. Exhaustive TDD style. Check everything." The design, its sources and its tests are in `spec/working/design-achilles-v0.1.md`.

**Learning from self-play alone.** The network learns only from games Achilles plays against himself, from random play, as AlphaZero did (the owner: "I only want it to train on games played against itself"). Rules knowledge is allowed in its inputs; human knowledge is not. Diogenes' games only measure.

**The network** (10.1):
- a transformer over a token per tile and one for the whole board, 6 layers of width 128 to start, growing as KataGo grew;
- Shaw-style learned position vectors, one set per displacement between two tokens, in the queries, keys and values;
- **the value:** win, draw and loss for the side to act. The search uses 0.988 × (win − loss), turned to Athens' view, so a judged position never outranks a real win. Quicker wins keep their slight favour (6.8);
- **the moves:** each move's start tile's query against its end tile's key, one key per facing, masked to the legal moves;
- **the picks:** each striker's query against its two targets' keys. A side's option weighs the product of its strikers' chances. Where both sides pick, the search keeps regret matching+ without priors.

**Self-play** runs every decision's search afresh, all of its settings knobs (the owner: "All of these should be knobs"):
- playout cap randomization (KataGo): a quarter of moves get a full search of 800 simulations, and the rest 100; only full searches are lessons;
- Dirichlet noise at a full search's root, a quarter of each prior, at KataGo's concentration of 10.83 shared among the root's options. It is a search setting, off unless set, so Diogenes and Achilles v0.0 search as before;
- the moves of the first 16 turns drawn in proportion to their visits, and the most visited after that;
- every pick searched in full, without noise;
- where both sides pick, each purifies its average mix at 5% and draws;
- resignation, off by default.

**What each game teaches:** the value from the result, the moves from the visit shares, and the picks from the visit shares or the average mixes. Five side questions weigh 0.15 each: each side's final points and pieces, the turns left, each piece's survival, and the opponent's next move.

**Training** (PyTorch):
- Nadam with β 0.9 and 0.98, gradient clipping at 10, a learning rate of 5 × 10⁻⁴ with a third of it for the first 5% of the planned steps, and weight decay 10⁻⁴;
- batches of 256 drawn from KataGo's growing window, from 50,000 positions, each in one of the twelve symmetries at random, each position reused about 4 times;
- KataGo's weight averaging: a snapshot every 250 steps, their average with decay 0.75 taking over self-play every 30 minutes;
- a checkpoint every 10 minutes and on every stop. A run stops cleanly on request and resumes from its last checkpoint (the owner: "pausable and resumable").

**Runs, presets and models.** A run is a preset with overrides from the command line. `baseline` is the first run: AlphaZero with KataGo's refinements. `strict-alphazero` is its first comparison: raw inputs, only the three main targets, every move searched in full, and AlphaZero's noise. Runs and models live outside the repository, under `$PHALANX_HOME` (by default `~/.phalanx`). Each network registered becomes the next minor version of Achilles: v0.1, v0.2, and so on.

**The Diogenes ladder.** A version of Achilles, at 800 simulations with no noise, plays Diogenes at 1,000, 3,000, 10,000, 30,000, 100,000 and 300,000 simulations, in 100 seeded pairs per rung. The crossover x is where his score is ½: the logit of the score is fitted against the logarithm of Diogenes' simulations, and its 95% range is recorded with the model.

---

## 7. Computer opponent (v1)

- **Owner's decision:** start with the simulator's one-move player, keep it simple, and add stronger AIs later. There are no difficulty levels in v1.
  - *Changed 2026-09-27:* the browser's opponent is Diogenes v0.1 (6.8), at one of three strengths chosen on the New game screen (9.2). The owner asked for it: "let's get to a version where I can play versus Diogenes now." The one-move player stays as the arena's baseline and Diogenes' yardstick.
  - *Changed 2026-09-29:* the opponent is Diogenes v0.2 (6.8), and a fourth strength, 100,000 simulations, joins the three. The owner asked for it: "Let me play versus 100k playout diogenes", and chose v0.2 for it over v0.1.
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
| wall pairs of M minus of O (3.3) | 0.8 |
| exposure of M minus of O (see below) | −1.5 |
| points of M minus points of O | 25 |
| M on the centre, or O on the centre | +8 or −8 |
| M's pieces on centre-adjacent tiles minus O's | 4 |
| O's distance to the centre minus M's (each side's nearest piece) | 1 |
| average distance from each M piece to its nearest enemy | −0.6 |

  **Exposure** counts, for each piece, its empty on-board **side and rear** tiles that are next to an enemy. The simulator counted only the right side; that was a leftover from the handed rules.

  The simulator's "aggressive" profile uses 0.6 as that last weight. The measured alternative is 0, "cautious". Both beat a random mover in 200 of 200 games. These terms and weights were tuned under v1.3's rules; milestone 3's 195-of-200 criterion re-checks them under v2.
- **Assignment (stand-in rule):**
  - choose the targets that kill the most enemy pieces, then deal the most total damage, each defender's damage tallied as in 3.3 and counted only up to its remaining health, so that overkill counts for nothing (the owner's call, 2026-09-27);
  - on a tie, prefer front-left targets, comparing strikers in the acting side's own canonical order: the perspective of 10.1, rotated 180° for Sparta. This keeps the computer's behaviour mirror-symmetric between the sides.
- **Determinism:**
  - the same seed gives the same choices on every platform;
  - the random generator is SplitMix64, implemented in `phalanx-search` and shared with the search (6.7);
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
- **Tile names.** Each empty tile shows its name, such as `e5`, at its centre in small monospace type in the secondary ink, beneath every other mark. The owner's call (2026-09-26): it helps to read the grid.
- **Legend.** Under the board, a legend names the marks (walls, supports, strikes, stopped and possible strikes, the armor and attack chips, the damage badge) and states the damage rule in one line.
- **Pieces.** A round shield with a wedge pointing at the faced corner, carrying α (Athens) or Λ (Sparta). A thick line links every wall pair. A dashed arrow runs from each supporter to the piece it supports.
- **Chips.** A piece with a bonus shows it in small chips, at places fixed by the piece's centre. They are the same whatever it faces and for both sides (the owner's layout, 2026-09-26):
  - breadth, `●` and a number, below right, hanging from its inner top corner at (7, 14.5) and growing right;
  - the attack bonus, `▲` and a number, below left, hanging from its inner top corner at (−7, 14.5) and growing left. It is depth plus the centre bonus, so a lone hoplite on the centre shows `▲1`.
  - Chips are 11 units tall with corner radius 3.5, and 13 + 5.2 units wide per character of text. The text is 8.5px monospace, and a half is written `½`.
- **Health.** Each piece's health number sits at the **back of the piece**, 17 units out opposite its spear, in the open space behind it (the owner's call, 2026-09-26).
  - The number draws **above** strike arrows, with a thin outline in the background colour.
  - A struck piece facing SW has its back under its own damage badge, so the badge covers its health while the combat is shown.
- **Every label draws above every line.** Chips, health numbers and badges sit above walls, supports and strikes.
- **Strikes:**
  - amber arrows;
  - dashed grey for a strike on a piece that takes no damage;
  - faint dashed amber for a possible strike whose target is still to be chosen.
- **Damage and choice marks.** One **damage badge** per struck piece, above right of it, centred at (18.5, −16) and resting on its shield. It shows a range such as `0–1` in the preview, with range text at 8.5px. A `?` marks a striker still needing a target.
- **Selection and targets** take the colours of the side choosing. For Athens that is the reference page's blue: legal tiles, the selected tile, corner targets, the ghost and the path. For Sparta it is a matching red family.
- **Phase bar,** in the style of MTG Arena: `Move · Assign attacks · Reveal · Damage · Fallen · Next turn`. Assign attacks shows as skipped when nobody has a choice.

### 9.2 Screens

1. **Home:** Play against the computer, Local test game, Settings. A local test game can start from any position given as a `?ppn=` address parameter, for testing.
2. **New game:**
   - your side, against the computer: Athens, Sparta or Random;
   - Diogenes' strength, in simulations a move: 3,000, 10,000 (the default), 30,000 or 100,000;
   - the clock: Off; Game clock with minutes; or Turn timer with seconds per move and per assignment. *Until the clocks are built (8), games against Diogenes are untimed.*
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
  - Each turn's marks (5.4) take the colour of the side they belong to: a fallen hoplite's side, or the scorer's. Athens is blue and Sparta red.
  - In any game you can step back and forth through the moves (click a move, or use ← and →) to see each position. While a game is live this is view-only, and one control returns to the live position.
  - In local test games, and in any game once it has ended, playing a different move from an earlier position starts a **variation**: a branch shown indented in the tree, like a chess analysis board. The main line stays the game as played. In a variation you enter both sides' target choices openly, and the board moves to the result at once, without the combat presentation.
  - A move taken back with Undo stays in the tree as a variation.
  - **Copy game record** exports the main line. Variations are kept in the resume snapshot, so they survive a reload.
- **Record:** Copy game record.

### 9.4 Giving orders (the owner's choice: scheme B)

1. **Tap one of your pieces** to select it.
   - Its tile is highlighted and its legal step tiles glow.
   - Every legal step tile, including the tiles two away that a two-tile step reaches, and the piece's own tile show **corner targets**: the sixth of the tile that points at each legal corner, with a small chevron.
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
- **Impact:** at impact (140 ms) a spark of six short rays appears at the contact point and fades over 300 ms. The spark is amber for damage and grey when the struck piece takes none.
- **Damaged defenders** recoil 3.5 units along the strike over 260 ms. Their health number pops: briefly larger and in the strike colour.
- **A struck piece that takes no damage** flashes its shield rim, a "clang".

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

## 10. Training support

The owner plans AlphaGo-style training: self-play, search and networks. The engine must make that direct. Built in v2.6 for Achilles v0.1 (6.10), in `phalanx-learn` and `phalanx-py`.

### 10.1 Observation encoding

- **Perspective.** The observation is always from the **acting side's** point of view. When Sparta acts, the state is first rotated 180°: tile `(q, r)` becomes `(−q, −r)` and facing `f` becomes `f + 3`. The acting side's pieces then always start at the bottom facing N. A whole-board number says which side acts, since the sides do not play alike.
- **Tokens.** One token per tile, in canonical order (5.1): 61 in v1. Then one token for the whole board. The network is a transformer, so the grid's off-board cells of v2.5 are gone.
- **The tiles' features**, `float32 [61, 26]`. The extras, features 18 to 25, can be switched off: they are then 0.

| Features | Content |
|---|---|
| 0–5 | acting side's piece, one-hot by facing |
| 6–11 | opponent's piece, one-hot by facing |
| 12 | acting side's piece's health ÷ maximum health |
| 13 | opponent's piece's health ÷ maximum health |
| 14 | centre tile |
| 15 | on the board: 1 on every tile |
| 16 | acting side's piece that has not stepped (3.6) |
| 17 | opponent's piece that has not stepped |
| 18–19 | each side's piece's front armor from breadth ÷ (2 × breadth) |
| 20–21 | each side's piece's attack from depth and the centre, in half-points ÷ (6 × depth + centre) |
| 22 | the damage the piece takes for certain in the combat the board holds ÷ maximum health, at most 1 |
| 23 | the most damage it can take there, the same way |
| 24–25 | each side's striker with two targets |

- **The whole-board numbers**, `float32 [13]`. The extras are numbers 4 to 11.

| Number | Content |
|---|---|
| 0–1 | each side's points ÷ points to win, the acting side's first |
| 2 | turn ÷ (2 × round limit), which is turn ÷ 120 in v1 |
| 3 | phase: 1 while picks are pending, else 0 |
| 4–7 | the centre: the acting side's piece on it held, or contested; the opponent's, held, or contested |
| 8–9 | each side's pieces ÷ pieces per side |
| 10–11 | each side's total health ÷ (pieces per side × maximum health) |
| 12 | 1 when Athens acts |

- **Positions.** Tokens i and j are told apart by their displacement, `(q_j − q_i, r_j − r_i)`: one id for each of the 217 offsets within twice the radius, and one more for any pair with the whole-board token.

### 10.2 Action indexing

- **Moves.** A move's **absolute index** is `tile_index × 114 + slot × 6 + facing`, giving 114 per tile: **6,954** in v1.
  - `tile_index` (0..60) is the moving piece's tile, in canonical order.
  - `slot` is 0 for a turn in place, `1 + k` for a step in direction `k`, or `7 + b` for a two-tile step to bearing `b`.
  - The 12 **bearings** name the tiles two away, clockwise from east and 30° apart: bearing `2k` is two steps in direction `k`, and bearing `2k + 1` lies between directions `k` and `k + 1`, one step in each.
  - `facing` is 0..5.
- The core's `legal_actions` lists actions in increasing absolute index.
- **Perspective indices** are what training sees: the absolute index of the action after the perspective rotation of 10.1. They are the same as absolute indices when Athens acts.
- **Legal moves.** Each position the network is asked about lists its legal moves' perspective indices, in the core's order; the network scores those alone. A table gives every index's start tile, end tile (none off the board) and facing.
- **Assignments.** An assignment is one bit per striker with two options, in tile order: 0 means front-left and 1 means front-right. Each such striker is given to the network as its tile and its two targets' tiles, in the acting perspective, front-left first as the position has them before any symmetry.

### 10.3 Symmetries

There are 12 transforms: `rotᵏ` and `mirror ∘ rotᵏ`, for `k = 0..5`.

| Transform | Tiles | Direction k | Facing f | Bearing b |
|---|---|---|---|---|
| `rot` (60° clockwise) | `(q, r) → (−r, q + r)` | `k + 1` | `f + 1` | `b + 2` |
| `mirror` (left–right) | `(q, r) → (−q − r, r)` | `3 − k` | `6 − f` (N and S fixed) | `6 − b` |

Directions and facings are mod 6, and bearings mod 12.

- Training augments its data 12-fold: each position, with every target it teaches, is mapped through a transform drawn at random. The core's transforms of states, actions and tiles do the mapping; a mirrored striker keeps its bits' meaning.
- **Equivariance** (section 3.10) is property-tested for all 12 transforms, and the encoding's for all 12 views.

### 10.4 Python API

The engine is the module `phalanx_train._engine`, with type stubs (`.pyi`). Its searches run on Rust threads, and Python feeds the positions they wait on through the network in batches (design-achilles-v0.1 M1).

```python
from phalanx_train import _engine as engine
engine.layout(rules)          # sizes: 61 tiles, 6,954 slots, 218 displacement ids, ...
engine.move_geometry(rules)   # int64 [6954, 3]: start, end (-1 off the board), facing
engine.displacements(rules)   # int64 [62, 62]
engine.encode_position(ppn, rules, sym, extras)
games = engine.SelfPlay(games=256, threads=256, seed=1, **knobs)
batch = games.take(most=256, wait_ms=2.0)    # None when done; the waiting positions' arrays
games.answer(values, moves, picks)           # the network's logits for them
data, failures = games.finish()              # the finished games, as records
store = engine.Store(seed=1, start=50_000)   # the window; store.add(data); store.batch(256)
ladder = engine.Ladder(rungs=[1000, 3000], pairs=100, seed=1, threads=4)
```

### 10.5 Records and throughput

- **Records.** Self-play games are binary records: each game's decisions from the start and its full searches' lessons. Positions are rebuilt by replaying the decisions through the rules, so a record is small and outlives changes to the encoding. Replays are tested to reach each record's own result.
- **Throughput.** A search's evaluator blocks while its batch is judged, so batches fill from many games at once: with a thread per game and 256 at a time, the network judges up to 256 positions a call. The first measurements are recorded in the repository.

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
| Core rules | One exact-output test per rule clause in section 3. This includes every slot and group, both step directions, every legal facing, the two-tile step from every facing (every bearing, a blocked tile between, the facings each clear path allows, and a step using it up where a turn does not), walls in all 216 cases, breadth, depth up to its maximum of 3, the centre bonus, the tally in every group with and without breadth, and simultaneous removal. It also covers the scoring moment, the contest, the 5-point win, annihilation, the double annihilation, round-limit adjudication with no scoring after turn 120, and the worked examples in 3.9. |
| Core properties (`proptest`) | Symmetry equivariance for all 12 transforms: legal actions, `apply_action`, `resolve_combat`, the preview, and the formation queries (walls, supports and bonuses). Invariants: no two pieces share a tile, every piece is on the board, 0 < health ≤ maximum, points never decrease, every game ends by turn 120. Random-play fuzzing: no panic on any sequence of calls. |
| Reference data | See the note below this table. |
| Demo parity | Every board of `spec/explorations/v2-breadth-depth.html`, exactly as the page's rules code computes it: its strikes, damage ranges, bonuses and supports, and each defender's least and most tally. The page predates the centre bonus, so this suite sets it to 0, and it computes rules v2's support rule, so this suite runs under `phalanx-v2`. |
| Notation | Round-trip properties; strict parsing with typed errors; parser fuzzing that must not panic; golden strings for the starting position and 3.9. |
| Session | With a fake clock and exact milliseconds: window opening and closing, both clocks running in an assignment, timeouts in every mode, simultaneous timeout, pausing between windows. Also secrecy (the other side's view never contains a pending assignment), resignation, undo snapshots, and record contents. |
| AI | Always returns a legal action or assignment. Identical choices for the same seed, natively and under WebAssembly. Evaluation terms on hand-built positions with exact values. Wins ≥ **195 of 200** against a uniformly random mover (measured baseline: 200 of 200, under v1.3's rules). |
| Search plumbing | For every toy game: its value and best play, worked out by hand. For Phalanx as a game: every call equal to the core's own, including every combination of both sides' picks at a joint position. Exact playouts from seeded generators. The arena's exact results for scripted players, and the same results for any number of threads. |
| Search | For every toy game, the search's answer within a stated tolerance at a fixed budget and seed: the minimax value, Nim's winning moves, the mixes of pennies, biased rock-paper-scissors and heavy pennies, and the duel and focus-or-split, where damage persists. Exact checks of the budget, the order options are tried in, the tree's size and determinism. For Diogenes: legal choices, a won game finished, the kill each side takes where both choose, and at least 9 of 10 games against random play. Diogenes' searches are pinned bit for bit before Achilles changes the search. For the guided search: each trip of a toy search with given priors, worked out by hand under both first-play rules; bad priors refused; search overruling bad priors; and the window agreeing with the search. For the pretend network: its value and priors on hand-built positions. For Achilles: legal choices, a won game finished, his first trip to the pretend network's favourite, and at least 9 of 10 games against random play. |
| WebAssembly contract | The TypeScript side, against the real WebAssembly package in Vitest. Every protocol message round-trips, and hidden choices never appear in the viewing side's messages. |
| Interface components (Vitest) | The board renders 61 tiles at the specified geometry. For the 3.9 position with `g5-g6:NW` pending, the preview shows exactly the badges `1` on e5, `0–1` on f6 and e4, and `0` on g7, d4 and g6, plus `?` on g6 and e5. The input state machine covers selecting, the corner-target sets, pending, cancelling and instant mode. |
| Animation | With injected time and a stubbed `requestAnimationFrame`, as proven in the prototype. At 140 ms each striker's offset is 9 units along its target direction and its spear angle equals the target direction. Health numbers have changed. Blocked strikes add the clang class. |
| End to end (Playwright) | A game the engine played from a fixed seed (`tests/reference/browser-games.tsv`), replayed through the real interface and worker, reaches the expected game-over screen. The copied record equals the expected record. The full suite runs on Chromium, with smoke tests on Firefox and WebKit. Screenshots of key states in light and dark are compared with approved baselines, which exist only in the pinned Linux CI container. |
| Python (milestone 4) | Observation planes for hand-built positions, masks, symmetry tables, the parity test, and throughput. |

**Reference data.** `tools/` drove the simulator in `spec/explorations/q20-sim` under v1.3's rules and exported **250 complete games** and **1,945 positions with their full legal-action sets**.

- Until v2.0, the engine replayed every game exactly, strikes and positions included, as its end-to-end proof. Rules v2 retired that replay: the owner chose to rely on the engine's own exact tests rather than port the new rules to the simulator.
- The data stays as input to what v2 left unchanged:
  - the engine must reproduce every recorded legal-action set exactly;
  - every recorded ply must obey the ply laws: equivariance under the 12 symmetries, and a preview that foretells its combat;
  - the session's secrecy test takes the 18 recorded combats in which both sides choose.

  Their counts depend only on where pieces stand, so they stay exact.
- **The browser games.** The end-to-end tests play games the engine played itself from fixed seeds, in `tests/reference/browser-games.tsv`. A core test keeps that file equal to what the engine plays.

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
- **Coverage:** at least 95% line coverage for `phalanx-core`, `phalanx-session`, `phalanx-search`, `phalanx-ai` and `phalanx-learn`, measured with `cargo llvm-cov`, and at least 90% for web logic modules. Coverage is a floor, never the goal.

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
| The calls the search makes: an expansion, an action, a joint pick, a playout and an evaluation | measured and recorded |
| Diogenes' search | simulations per second, measured and recorded |

`criterion` benchmarks and a bundle-size check run in CI, and the results are recorded. The browser timing and frame-rate targets are measured and recorded, not asserted in CI.

The authority-call target leaves out any time a browser holds back the reply to a call made from an input until it has painted its next frame. Chromium does this for up to one frame, whatever the authority does.

### 11.6 Tooling and CI

- **GitHub Actions** runs on every push and pull request:
  - Rust format, lint, test and benchmark smoke run;
  - the WebAssembly build;
  - web lint, type-check, unit tests and Playwright end-to-end tests, headless;
  - the Python module's build, its lint and type checks, and its tests.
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
| `maturin`, pytest, Hypothesis, mypy and ruff, in the virtual environment `python/.venv`, which shares the installed PyTorch | milestone 4 | to install |
| macOS `jsc`, for the reference-data generator | milestone 1 | present |

- Only the generator needs `jsc`. Its output is checked in, so CI never runs it.
- **Load limit:** heavy local jobs (benchmarks, simulator batches, test runs) run at most two processes at a time and at low priority. The owner works on the same machine.

---

## 12. Milestones and acceptance criteria

The owner's chosen order: be playing after milestone 2, and playing the computer after milestone 3.

### Milestone 1: the rules engine

- `phalanx-core` implements sections 3, 4 and 5, the symmetry transforms and action indices, with the API of 6.3.
- **Done when:**
  - every suite in 11.2 for the core and notation passes, including the reference data and demo parity;
  - the 12-symmetry equivariance properties hold;
  - the throughput target is met and recorded;
  - the coverage floor is met.

### Milestone 2: playable in the browser

- `phalanx-session` (without clocks), `phalanx-wasm`, the worker authority, and the Vue interface: Home, Local test game, Game, Game over.
- The interface includes scheme B input, the preview, assignment, the phase bar, the full combat presentation with the spear jab, the formation marks (wall links, supports and chips), health numbers at each piece's back, both themes, undo in local test games, the move list, and copy record.
- **Done when:**
  - the owner can play a complete local test game;
  - the interface, animation and WebAssembly-contract suites pass;
  - a Playwright game from start to game-over passes.

### Milestone 3: the computer opponent and clocks

- `phalanx-ai` (section 7), all clock modes (section 8), the New game screen, Settings (preview, instant moves, animation speed), resignation, and resume after reload.
- **Order** (the owner's call, 2026-09-26):
  1. section 7's pieces: SplitMix64, the player interface, the stand-in picks, the evaluation, the uniform and one-move players, and the 195-of-200 check;
  2. the search plumbing (6.7);
  3. the search itself, Diogenes v0.1 (6.8), which Claude writes (the owner's call, 2026-09-27);
  4. clocks, the screens and the computer in the browser.
- **The plumbing is done when:**
  - the search-plumbing and AI suites pass;
  - the search's calls are benchmarked and recorded;
  - every core optimisation it made came with before and after numbers and left the core's behaviour unchanged.
- **The search is done when:**
  - its suite passes (11.2);
  - its speed is recorded;
  - Diogenes beats the one-move player over 100 pairs, with the whole 95% interval of its score above ½, and the owner signs off on the result.
- **Done when:**
  - a full timed game against the computer is playable;
  - the AI and session suites pass, including the 195 of 200 criterion;
  - the Playwright game against the computer from a fixed seed matches its expected record;
  - timeouts are verified with a fake clock.

### Milestone 4: ready for training

- `phalanx-learn`, `phalanx-py` and `phalanx_train`, as in sections 6.10 and 10.
- **Done when:**
  - the Rust and Python suites pass, including a run end to end through the real engine;
  - a test train, in a window agreed with the owner, plays, trains, checkpoints, stops and resumes;
  - self-play's throughput is measured and recorded.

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

**v2.0 (2026-09-26): rules v2.** The owner played milestone 2 and found v1's combat too naive: marching the line forward dominated, a two-on-one was brutal, and turning one corner broke a wall. We redesigned the rules together on the demo page `spec/explorations/v2-breadth-depth.html`, and the owner approved it: "Let's implement everything as is now."

1. **Walls** hold when neighbours face the same way or turn in toward each other (3.3).
2. **Breadth:** +1 front armor for each flank with a wall partner, instead of v1's +1 attack for standing in a wall (3.3).
3. **Depth:** +½ attack for each supporter behind a piece, and for each behind those (3.3).
4. **Damage is tallied per defender:** the attacks of all its strikes, less the armor of the weakest direction struck. Two strikes can now do what one cannot, so "no two-strikes rule" goes (3.3, 3.11).
5. **Numbers:** attack 1 and armor 0, with front +1, side 0 and rear −1; health stays 4 (3.3).
6. **The start:** eleven hoplites a side in two full rows (3.4).
7. **The board** shows each piece's bonuses as chips, supports as dashed arrows, and health at the back of each piece (9.1).
8. **The ruleset** is `phalanx-v2`, with breadth and depth parameters; `phalanx-v1` is retired (4).
9. **Reference data:** the simulator replay is retired, and the recorded games and positions stay as input for what v2 left unchanged (11.2).

The owner decided the rules above, the chip layout (armor below right, attack below left, damage above right, in the same places for both sides), health at the back of each piece, and retiring the replay. These were approved with the implementation plan:
- every wall pair is drawn, where the demo's drawing code linked only partners that count toward armor;
- the recorded data stays as input;
- `phalanx-v1` stops parsing;
- this document keeps its path.

Still open for discussion: whether the weakest direction struck should apply (3.3).

**v2.1 (2026-09-26): the centre tile gives +1 attack.** The owner added it while v2 was being built. A hoplite standing on the centre tile strikes with +1 attack, whether or not its side holds the centre (3.3). It ends the deadlock between two lone hoplites, and gives claiming the tile a reason beyond its points. The owner chose +1 attack, which armor still counts against, over +1 damage through armor. The worked examples change with it: e5 now strikes at 3, so e4 takes 1 (3.9). The ruleset gains the centre bonus parameter (4) and keeps the id `phalanx-v2`, since no game was saved under v2.0's numbers. The attack chip shows depth plus the centre bonus (9.1).

**v2.2 (2026-09-26): the two-tile first step, and tile names.** The owner asked for each hoplite's first move to be able to cover two tiles, like a pawn, with the second step leaving from the first tile. We settled the details on `spec/explorations/first-step.html`.

1. **The two-tile step** (3.6). A piece that has not yet stepped may take two steps without stopping, each into a front or side tile as it faced when it set off, through an empty tile, ending two tiles away: seven tiles, ahead of it or level with it. It then faces as after its second step, and where two paths reach a tile it may face as any clear one allows.
2. **Using it up** (3.6). Any step uses the two-tile step up; turning in place does not.
3. **The state** records whether each piece has stepped, and PPN marks a piece that has not with `*` (3.3, 5.5). The start has 221 legal actions (3.4).
4. **Notation and drawing.** A two-tile step is written like a step, to the tile two away (5.3). The interface draws it like any step, with corner targets on the tiles two away and a straight path and glide (9.4).
5. **The ruleset** gains the first step's reach, 2 by default, and keeps the id `phalanx-v2`, since no game has been saved under it (4).
6. **Training.** The action index grows to 114 per tile, 6,954 on the default board, and the observation gains two planes (10).
7. **Tile names.** Each empty tile shows its name (9.1).

The owner chose the reach (the seven tiles, over only the three ahead or only the one straight ahead) and the facing rule, and accepted my recommendations for a tile in the way, what uses the step up, how it is drawn, and the notation and encodings. After seeing the demo's tile names, they asked for them on the board.

**v2.3 (2026-09-26): the plumbing for the owner's search.** The owner writes the search itself with Claude, and chose how the plumbing around it is built. Detailed design: `spec/working/design-search.md`.

1. **Order** (12, milestone 3): section 7's pieces first, then the search plumbing, then the search, then clocks and screens.
2. **A generic game interface in its own crate** (6.1, 6.2, 6.7). `phalanx-search` has no dependencies. It holds the interface, SplitMix64, and toy games with answers worked out by hand, so the search is proven on them before it plays Phalanx.
3. **The assignment step is a decision in the search** (6.7). A combat in which a striker has two targets is a joint pick, both sides blind, with every combination of both sides' picks reaching its own position. The owner stressed that which of two to kill, equal damage, and the other side's different assignments must all count.
4. **Speed** (6.3, 6.7, 11.5). The core is profiled and optimised where the profile points, with its behaviour unchanged and before and after numbers recorded. For random playouts, it gains `random_action`, which draws a legal action uniformly without listing them all.
5. **The player interface** (6.6) takes the core `State` as its public view and returns `Option<Action>`, as design-m2-m3 approved.
6. **Coverage** (11.3) covers the two new crates, and 11.2 gains the search plumbing's suite.
7. **Sign-off** (2026-09-27): the owner signed off every call in the design document's table. Two changed on a second look. A move or pick the position does not offer gives `None`, rather than the position unchanged (6.7). The stand-in counts each defender's damage only up to its remaining health (7). On the second, the owner added that a clever player should distribute its attacks intelligently, and that the search will determine that: it weighs every combination of both sides' picks.

The owner decided the order, the crate and interface, the optimisation of the core, and that both sides' assignments count in the search. I made the calls listed in the design document's table, such as total calls, the option bits and the arena's pairs.

**v2.4 (2026-09-27): the first search player, Diogenes v0.1.** The owner decided its design in one session, item by item, with every option laid out. Detailed design: `spec/working/design-diogenes.md`.

1. **The search** (6.8): Monte Carlo tree search with PUCT at moves, and regret matching+ in the table version where both sides pick blind. Joint picks where one side chooses are searched as that side's decisions.
2. **PUCT's exploration grows with visits** by AlphaZero's logarithmic schedule. The owner accepted that the logarithm may differ across platforms in its last bit: "I don't care about hard determinism."
3. **A joint pick passes up its table's value** under the average mixes, not the raw value of each visit.
4. **Holding the centre enters the leaf value,** at half a point (6.8). Section 7's evaluation is unchanged: "Just as a start, doesn't have to be tuned. Just keep it sensible."
5. **Quicker wins count a little more** (6.7): a win is worth `1 − turn / 10,000`, and a loss the negation.
6. **The core** exposes `holds_centre` (6.3).
7. **Toy games where damage persists:** the duel, heavy pennies, and focus-or-split. The owner doubted that rock-paper-scissors alone holds up to a damage system where health persists.
8. **Claude writes the search** as well as the plumbing: "You do everything. TDD. Make sure everything is absolutely tight." The owner signs off on the acceptance result (12).

The owner decided the items above. I made the calls in the design document's table, which the owner accepted with "Go for it": sampled regret matching above 64 combinations, dropping options under 5% from Diogenes' own draw, the 10% even share, a fresh tree per decision, ties to the lowest option, and errors for a broken game contract. One changed during the build: among equally visited moves, the move played is the one with the better value, and only then the lowest (6.8), since at small budgets many moves share the most visits.

**v2.5 (2026-09-27): the scaffold of the first neural approach, Achilles v0.0.** The owner began the neural work with a walk-through of network-guided search, one trip at a time, and asked for it to be built as scaffolding: "Let's do what we can in rust as far as we can, this forms part of the search." Detailed design: `spec/working/design-achilles.md`.

1. **Achilles, a new model** (6.9): "don't change Diogenes, keep him as is with his strategy, make a new one achilles, the first neural approach." From now on a dramatic shift in approach coins a new model and version.
2. **One search** (6.8, 6.9): Achilles runs on Diogenes' search, which gains priors and first-play rules. Diogenes is pinned bit for bit.
3. **The pretend network** (6.9): priors from Diogenes' leaf value one step ahead. It is only for testing, and a trained network replaces it.
4. **The version** (6.9): the scaffold is v0.0, and the first trained network makes v0.1.
5. **AlphaZero's settings** for v0.0 (6.9).

The owner decided the items above. I made the calls in the design document's table, which the owner saw and did not change:
- one evaluator call per new position;
- ties to the stronger prior;
- errors for bad priors;
- the window onto the tree;
- Diogenes' player file left untouched;
- the pretend network's temperature;
- joint picks where both sides choose kept as in 6.8;
- the walk-through's positions.

**v2.6 (2026-09-27): the first trained network, Achilles v0.1.** The owner decided its design step by step, one item at a time with every option laid out, and then: "Okay, you are free to do the ENTIRE implementation in code. Exhaustive TDD style. Check everything." Detailed design: `spec/working/design-achilles-v0.1.md`.

1. **The inputs** (10.1): 26 features per tile and 13 whole-board numbers, the extras behind one switch. The owner: "we are also passing in the individual direction and health of hoplites right, as well as their tile positions? if that is so, sounds good to me."
2. **The acting side's view** (10.1): kept, with a side flag. The owner: "but if this is the best way to do it, so be it."
3. **The value** (6.10): win, draw and loss. The owner: "Sure, B." "And keep the slight favour to quicker wins."
4. **The moves and the picks** (6.10): start queries against end keys; striker queries against target keys.
5. **A transformer** (6.10): "We are definitely going transformer on this." Shaw-style vectors per displacement, and 6 layers of 128 to start.
6. **PyTorch trains, and the engine is a Python package** (10.4): "let's do it this way", with runs at high priority in windows agreed with the owner.
7. **Self-play only** (6.10): "I only want it to train on games played against itself."
8. **Every setting a knob** (6.10), with the first run's defaults; "we must explore the other combinations."
9. **What each game teaches** (6.10): the three main targets and five side questions at 0.15.
10. **Training** (6.10): the defaults of design-achilles-v0.1 4.4, pausable and resumable.
11. **The Diogenes ladder and the crossover** (6.10).
12. **The registry** (6.10), at Claude's discretion: "we'll only store locally for now. Keep the git clean and agnostic."

The owner decided the items above. I made the calls in the design document's table:
- a thread per search, whose evaluator blocks, in place of a search that pauses;
- tokens for the tiles only, and one for the whole board;
- the extras switched off by zeroing them;
- games stored as their decisions;
- root noise as a search setting;
- pieces followed by identity for survival;
- the opponent's move over every slot;
- picks searched in full;
- the registry's layout and versions;
- a virtual environment that shares PyTorch.

**v3.0 (2026-09-29): rules v3 and Diogenes v0.2.** After five games of Diogenes against himself at 2,000,000 simulations, all drawn at the round limit after a 92-turn standoff, the owner changed depth and gave Diogenes a new version. The design is in `spec/working/design-v3-diogenes-v0.2.md`.

1. **Depth needs the same facing** (3.3). A friend behind supports only if it faces exactly the same way, and the rank behind follows the same rule, so a whole file faces one way. In the owner's words: "Only those that go NORTH get bonuses from NORTH behind them." Depth is now at most 2½.
2. **The ruleset** is `phalanx-v3`, with the support rule as a parameter (4). `phalanx-v2` stays, so every game recorded under it still replays: night-1's self-play, the matches, and the reference data.
3. **Reference data** (11.2): the rules demo, `v2-breadth-depth.html`, stays as v2's page, and its parity runs under `phalanx-v2`. The browser games are played again under v3; three of the four are unchanged. The engine's digest of 1,000 random games is pinned under both rulesets, v2's with its old value.
4. **Diogenes v0.2** (6.8): where exactly one of a side's assignments at a pick deals damage, he plays it, whatever his search chose.
   - The filter is the last step at every pick his search settles, and it never touches a move.
   - It is his alone: Achilles' game has none.
   - In the arena he is `diogenes:v=0.2`.
   - At turn 119 of the standoff, Athens' e5 struck e6 for nothing, when e5 and f5 together on f6 would have done 1. v0.2 plays e5>f6 there at every seed.
   - v0.1 is unchanged, and pinned bit for bit.

**v4.0 (2026-09-29): rules v4.** Reading game 5 of Diogenes v0.2 against himself under rules v3, the owner saw Athens' e5, with its front walled, struck twice on the front and once on a side, and take 3. Under v3 the side strike let the front strikes through at the side's armor. The owner settled the item rules v2 had left open, whether the weakest direction struck should apply. The design is in `spec/working/design-v4.md`.

1. **Each direction's armor meets its own strikes** (3.3). The strikes on a defender's front are tallied against its front armor, once. Those on its sides meet its side armor, and those on its rear its rear armor. The damages add up. In the owner's words: "It must still block 1 against the front's total. 2 - 1 = 1". At that turn, e5 takes 1 instead of 3.
2. **The ruleset** is `phalanx-v4`, with the tally as a parameter (4). `phalanx-v3` and `phalanx-v2` stay, so every game recorded under them still replays.
3. **Reference data** (11.2): the rules demo stays as v2's page. The engine's digest of 1,000 random games is pinned under all three rulesets, v2's and v3's with their old values. The browser games are played again under v4; three of the four are unchanged.

**v4.1 (2026-09-29): Diogenes v0.2 in the browser.** The owner asked to play him at 100,000 simulations: "Let me play versus 100k playout diogenes". Offered v0.1 or v0.2, the owner chose v0.2.

1. **The browser's opponent is Diogenes v0.2** (6.8, 7), at every strength. The game record names him `diogenes:v=0.2:sims=<n>`.
2. **A fourth strength,** 100,000 simulations (9.2). 10,000 stays the default.
3. **His times in WebAssembly were measured again** (BENCHMARKS.md), and the New game screen's notes follow them. At 30,000 a move now takes about a tenth of a second, where the first measurement found a quarter.

**v4.2 (2026-09-30): marks in the notation.** After beating Diogenes v0.2 at 100,000 simulations, the owner asked: "we should probably add to the notation when a hoplite dies and when a point is scored, what do you think? like it is displayed". Offered three styles, the owner chose "x and +".

1. **Marks** (5.4): each turn line ends with `x<tile>` for each hoplite that fell, in tile order, then `+A` or `+S` for a point. For example, `28. b4-b3:NE [S: b3>c4] xc4 +A`.
2. **Records** (5.6) always print them. A record without them, like every record written before, still replays, and marks that are not what the combat did are refused.
3. **The move list** (9.3) colours each mark by its side.

---

## Appendix A: decision provenance

| Decision | Where it was settled |
|---|---|
| Hex board, corner facing, strike geometry | Q11; `explorations/q11-facing.html` |
| Combat after every turn; one move per turn; no mods or first strike | Q5–Q6, Q15 |
| Hidden simultaneous target choice | Q14 (owner's proposal) |
| Front can block; symmetric armor (front +1, side 0, rear −1) | Q14, Q18; `explorations/q14-damage-floor.html` |
| Wall bonus +1 attack, counted once (replaced by breadth in v2.0) | Q16; `explorations/q16-wall-bonus.html` |
| Central Control, contested, scored at the start of your own turn; first to 5 or kill all | Q17–Q18; `explorations/q17-win-conditions.html` |
| Forward-only steps, step then face, turning in place kept | Q19 |
| No two-strikes rule (dropped in v2.0), health 4, small board, no no-progress rule, round-limit tiebreak | Q20 rules review; `explorations/q20-sim/` |
| Local and computer modes; one-move AI first | Q21–Q22 |
| Rust engine, TypeScript and Vue 3, SVG | Q23–Q24 |
| Private GitHub repository | Q25 |
| Athens first; players choose sides | Q26 |
| Desktop first, click or tap only | Q27 |
| Corner-tap input, End turn, preview (both player settings) | Q28; `explorations/q28-move-input.html` |
| Local mode is a testing tool; online is the real target | Q29 |
| Clock modes; any timeout loses | Q30 |
| Milestone order; training specified now, built last | Q31 |
| Spear-jab animation; fixed health numbers (moved to each piece's back in v2.0) | Q31–Q32 feedback |
| Screens and extras | Q33 |
| Side steps; move-history tree | owner, during the build (2026-09-26) |
| Rules v2: walls, breadth, depth, damage tallied per defender, eleven a side | owner, after playing milestone 2 (2026-09-26); `explorations/v2-breadth-depth.html` |
| Chips in fixed places, the same for both sides; health at each piece's back | owner (2026-09-26) |
| The centre tile gives +1 attack, chosen over +1 damage through armor | owner, while v2 was being built (2026-09-26) |
| The two-tile first step: seven tiles two away, facing as after the second step, clear paths only; tile names on the board | owner (2026-09-26); `explorations/first-step.html` |
| Rules v3: depth only from supporters that face the same way, a new ruleset `phalanx-v3`, with `phalanx-v2` kept | owner, after Diogenes' standoff at 2,000,000 simulations (2026-09-29); `working/design-v3-diogenes-v0.2.md` |
| Rules v4: each direction's armor meets the strikes from that direction, a new ruleset `phalanx-v4`, with `phalanx-v3` and `phalanx-v2` kept | owner, reading Diogenes v0.2's games under v3 (2026-09-29); `working/design-v4.md` |
| Search plumbing: section 7's pieces first; a generic game interface in its own crate; the assignment step as a joint decision over both sides' picks; the core profiled and optimised | owner (2026-09-26); `working/design-search.md` |
| Diogenes v0.1: PUCT with c growing by AlphaZero's schedule; regret matching+ in the table version at joint picks, passing up the table's value; holding the centre in the leaf value; quicker wins count a little more; Claude writes it all | owner (2026-09-27); `working/design-diogenes.md` |
| Diogenes v0.2: at every pick his search settles, the only assignment that deals damage, when exactly one does; no effect on moves; never on Achilles | owner, after the standoff (2026-09-29); `working/design-v3-diogenes-v0.2.md` |
| The browser's opponent: Diogenes v0.2, at 3,000, 10,000, 30,000 or 100,000 simulations a move | owner, asking to play him at 100,000 (2026-09-29) |
| Marks in the notation: `x<tile>` for each hoplite that fell and `+A` or `+S` for a point, at the end of each turn line; old records still replay | owner, choosing "x and +" (2026-09-29) |
| Achilles v0.0, the first neural approach's scaffold: network-guided search on Diogenes' engine, a pretend network only for testing, AlphaZero's settings; a new model and version for every dramatic shift in approach | owner (2026-09-27); `working/design-achilles.md` |
| Achilles v0.1, the first trained network: self-play alone, the acting side's view with a side flag, win-draw-loss values, a transformer with position vectors per displacement, every setting a knob, the Diogenes ladder, a local registry | owner (2026-09-27); `working/design-achilles-v0.1.md` |
