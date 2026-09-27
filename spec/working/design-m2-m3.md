# Milestones 2 and 3 design: session, AI, WebAssembly, worker and interface

This design review was adopted with the implementation plan the owner approved on 2026-09-25. The spec (`spec/phalanx-v1.md`) remains the source of truth. This document holds the detailed design, the test-first slices, and the exact fixtures.

The numbers here were computed from the prototype (`spec/explorations/q28-move-input.html`) and the spec's evaluation.

**Owner decisions taken during planning:**
- **The board never flips.** Athens is always at the bottom, including when the human plays Sparta.
- **Empty phases are skipped.** Reveal and Damage are skipped when there are no strikes, and Fallen when nobody falls. The phase bar marks them as skipped.

`Q39` below means the spec 3.9 position:

```
A M 23 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg5N4 SHe5S2 SHc6S4 SHd6S4 SHf6S4 SHg7S4 SHe8S3
```

**Update for spec v1.2 (2026-09-26):**
- **Side steps.** A selected hoplite's corner targets now also appear on its empty side tiles. On the 3.9 position, g5 has 21 corner targets: its own tile 5, and h5, f5, g6 and h6 four each. The engine's legal actions drive this, so there's no UI rule to change.
- **Move history as a tree.** The move list becomes a navigable tree:
  - step back and forth (click, ← and →), view-only in a live game, with a way back to the live position;
  - in local test games and after a game ends, playing a different move from an earlier position starts a variation, where both sides' target choices are entered openly;
  - the main line is the game; Copy game record exports it, and the resume snapshot keeps the variations.

  The authority exposes the positions of the game's history, and an analysis tree built on the core's `apply_action` and `resolve_combat`. States are small Copy values, so every node stores its position.

## 0. Decisions at a glance

- **Session.** A pure stage machine over the core `State`.
  - Time is passed in as a `now: Ms` argument (from M3).
  - The session waits at a uniform presentation gate after every event that changes the board.
  - Assignments are committed, then revealed. Each viewer sees only what it may see.
  - Undo is a stack of snapshots.
  - A saved game is versioned text (the record plus clock readings). Restoring it replays every turn through the core.
- **AI.** `Player` works on the core `State`, which holds no hidden information.
  - Evaluation terms are integers, combined into one f64 score in a fixed order.
  - Ties are ordered by perspective action index. It picks from the top 8 by softmax at T = 1.5, using `libm::exp` and SplitMix64.
- **wasm.**
  - The authority is a plain Rust `Authority<T: Time>`, tested natively, under a thin wasm-bindgen wrapper.
  - Rust writes the protocol JSON with a writer of about 60 lines. Inputs arrive as numbers and notation strings: no JSON parsing in Rust, no serde, no js-sys.
  - Time is injected as a JS object with a `now()` method.
  - The AI and timeouts run from `wake()` / `nextWake()` timers. Nothing polls.
- **Protocol types** are hand-written in TypeScript. Contract tests compare the real wasm output with checked-in JSON fixtures, and the UI tests use those same fixtures.
- **UI** never computes a rule.
  - Pure functions turn authority data into a drawing description ("scene"). Simple SVG layer components draw it.
  - Move input and assignment are pure state machines that return their side effects as data.
  - One presentation queue plays events in order and sends `presentationDone` when it has nothing left to play.
  - Animation runs on `requestAnimationFrame` with an injected clock.
- **The prototype's look is enforced by tests that read the prototype file itself** (section 4.3).

## 1. phalanx-session

### 1.1 Stage machine

```rust
pub enum Stage {
    Move(Side),                                                        // the side to move owes an action
    Assign { owes: [bool; 2], commits: [Option<Assignment>; 2] },      // windows open for sides that owe and have not committed
    Presenting(Next),                                                  // no clock runs; waits for presentation_done
    Over(Outcome),
}
pub enum Next { Assign, Move }
pub struct Outcome { pub winner: Option<Side>, pub reason: Reason }    // winner None = draw
```

| From | Input | Condition | To | `Update` fields set |
|---|---|---|---|---|
| `Move(X)` | `submit_action(a)` | legal; some side has a two-option striker | `Presenting(Assign)` | `played` |
| `Move(X)` | `submit_action(a)` | legal; nobody owes a choice | resolve → `Presenting(Move)` or `Over` | `played`, `revealed`, maybe `over` |
| `Presenting(Assign)` | `presentation_done` | | `Assign{owes, commits: none}` | `windows` |
| `Assign` | `submit_assignment(X, a)` | X owes, has not committed, and `a` is valid | stays in `Assign`; when the last owing side commits → resolve → `Presenting(Move)` or `Over` | `locked`, maybe `revealed` and `over` |
| `Presenting(Move)` | `presentation_done` | | `Move(state.to_act)` | `windows` |
| any except `Over` (M3) | `resign(X)` | | `Over(other(X), resignation)` | `over` |
| any (M3) | `tick(now)` | a deadline has passed | `Over(.., time)` | `over` |
| any | `undo` | undo allowed and history not empty | `Move(side of the undone action)` | full reset |

- `owes[s]` = side s has a striker with two options, from the core's `strikers(&State)`. A side that owes nothing counts as locked in straight away.
- **Uniform gate (approved).** The session gates after the action whenever an assignment follows, so the 0.25 s move glide never runs inside a clock window.
- `Update` is a struct of optional fields (`played`, `locked`, `revealed`, `windows`, `over`), not a list. Each call produces each field at most once, so the authority emits them in a fixed order.

### 1.2 Clocks (M3): exact rules

- **Modes and validation.** `ClockMode::{Off, Game{bank_s}, Turn{move_s, assign_s}}`, whole seconds, each 1..=10 800. The record's `Clock` tag prints and parses as `off`, `game 600`, `turn 30/15`. Internally everything is in integer milliseconds.
- **Which clocks run.** A pure function of the stage: `Move(X)` → X; `Assign` → each side that owes and has not committed; `Presenting` and `Over` → none.
- **Charging time.** `settle(now)`: each running side's `left -= now − since` (saturating at 0), then `since = now`.
  - When a window opens in Turn timer mode, the side's `left` is reset to `move_ms` or `assign_ms`.
  - In Game clock mode the bank carries on.
- **Deadlines.** A running side's deadline is `since + left`; `next_deadline()` is the earliest one.
- **Expiry at `now`.**
  - Let E be the running sides whose deadline ≤ now, and d the earliest deadline in E.
  - If exactly one side has deadline d, it loses (`time`). If both do, it is a draw (`time`).
  - The game ends at time d, not at `now`, so the result doesn't depend on when the timer fired.
  - The losing side's reading is set to 0; the other side is settled at d.
- **Late input.** An input with `now ≥ deadline` is late: a window with `left` ms remaining is dead at exactly `since + left`. Every mutating call expires the clocks first and returns `Err(GameOver)` if the game has ended. The authority always calls `tick(now)` before acting, so the `gameOver` event is still sent.
- **Undo** restores the readings captured when the undone action was submitted (thinking time is not refunded) and reopens the window at `now`.
- **Save and resume.** A snapshot stores the readings settled at save time. Restore reopens the windows at the restore time.
- **Resignation** settles the clocks at `now` and stops them.

### 1.3 Undo, record, views, determinism, snapshot

- **Undo.** `history: Vec<(State, Readings, usize)>` holds the state, the readings and the record length, pushed on every `submit_action`. Undo pops one entry and truncates the record. It is allowed in any stage, including during an assignment, and is only enabled for local test games. The stack is bounded by 120 entries (the round limit).
- **Record.** Tags come from the config (Date is injected, player names are opaque labels, Clock, and Position when the game starts from a PPN) plus the outcome. Turns hold the action and any non-empty assignments. Printing uses the core's printer. `{clk}` is omitted in v1.
- **Games that end mid-turn.** If a game ends by time or resignation during an assignment, the last turn line is the bare action. When replaying, after applying the action: if a choice is owed and none is recorded, stop in phase C. This is legal only when the reason is `time` or `resignation`.
- **Views.** `Viewer::{Side(S), Both}`. A `View` holds the state, the stage, the lock flags, the viewer-visible commitments (the viewer's own side, or both for `Both`), the last action, `moves` (record lines) and, in `Assign`, the preview of the played action (options with group and damage — public information).
- **Determinism.** Same inputs at the same times give the same record. The AI seed lives in the authority.
- **Piece identifiers.** The session keeps the tile-to-id map, updated from each action and each report's removed tiles. The core `State` has no ids.
- **Snapshot (M3).** Line-based text owned by the session, parsed in Rust, opaque to TypeScript:
  - `phalanx-snapshot 1`
  - `clocks <ms> <ms>`
  - `pending <A-notation or -> <S-notation or ->`
  - `undo <ms pairs…>`
  - `record`, followed by the section 5.6 record text.

  The config is read back from the record tags. Restore replays every turn through the core. The authority wraps this with `mode` and `ai <seed> <rng-state>` lines.

### 1.4 Public API and errors

```rust
pub type Ms = u64;
impl Session {
    pub fn new(cfg: Config) -> Result<Self, ConfigError>;              // M3: + now
    pub fn stage(&self) -> &Stage;
    pub fn state(&self) -> &State;
    pub fn view(&self, v: Viewer) -> View<'_>;
    pub fn legal_actions(&self) -> Result<impl Iterator<Item = Action> + '_, SessionError>; // Move stage only
    pub fn preview(&self, a: Action) -> Result<Preview, SessionError>;
    pub fn submit_action(&mut self, a: Action) -> Result<Update, SessionError>;
    pub fn submit_assignment(&mut self, s: Side, a: Assignment) -> Result<Update, SessionError>;
    pub fn presentation_done(&mut self) -> Result<Update, SessionError>;
    pub fn undo(&mut self) -> Result<Update, SessionError>;
    pub fn record(&self) -> String;
    // M3: every mutating fn gains `now: Ms`, plus:
    pub fn resign(&mut self, s: Side, now: Ms) -> Result<Update, SessionError>;
    pub fn tick(&mut self, now: Ms) -> Update;
    pub fn next_deadline(&self) -> Option<Ms>;
    pub fn clocks(&self, now: Ms) -> Option<[Reading; 2]>;
    pub fn snapshot(&self, now: Ms) -> String;
    pub fn restore(text: &str, now: Ms) -> Result<Self, RestoreError>;
}
pub enum SessionError { WrongStage, Action(ActionError), NothingToAssign(Side), AlreadyLocked(Side),
                        Assignment(AssignmentError), GameOver, UndoDisabled, NothingToUndo }
pub enum ConfigError { Clock(ClockError), Position(PpnError) }
pub enum RestoreError { Incompatible { found: u32, expected: u32 }, Malformed(&'static str),
                        Record(RecordError), Replay { turn: u16, error: SessionError } }
```

- Modules: `session.rs`, `view.rs`, `record.rs`, `clock.rs` (M3; pure and tested on its own), `snapshot.rs` (M3), `error.rs`.
- `now` is not threaded through in M2, to avoid unused parameters. M3's first slice adds it mechanically; test helpers keep the churn small.
- **Core additions, if milestone 1 lacks them** (each done under the core's own TDD, never re-implemented here):
  - `validate_assignment(&State, Side, &Assignment)`
  - `walls(&State)`
  - printing of a single turn line
  - replay semantics for games that end mid-turn

### 1.5 Test-first slices

**M2** (`L` = local config)

| # | Behaviour | Red test (exact) |
|---|---|---|
| S1 | Start and config | `new(L)` → `Move(A)`, turn 1, points 0–0, PPN equals the start. `legal_actions` gives 78 actions, first `a2:NE`, last `f2-g3:NW`. The record is 7 tag lines with `Result "*"` and no turns. `L.position(Q39)` → turn 23 plus a `[Position "…"]` tag. |
| S2 | Quiet action, then gate | `c2-c3:N` → `Update{played:(A,c2-c3:N), revealed:0 strikes}`; stage `Presenting(Move)`. `g8-g7:S` → `Err(WrongStage)`. `presentation_done` → `Move(S)`. Turn lines `["1. c2-c3:N"]`. |
| S3 | Core errors pass through | `c2-c4:N` → `Err(Action(_))`, state unchanged. `d8:SW` in Athens' window → `Err(Action(_))`. |
| S4 | Gate before assignment | Q39 + `g5-g6:NW` → `played`, no reveal, `Presenting(Assign)`. Assigning now → `Err(WrongStage)`. `presentation_done` → `Assign{owes:[true,true]}`. |
| S5 | Commit, then reveal | `A: g6>f6` → `locked:A`, no reveal. `S: e5>e4` → reveal with strikes {d4→e5 front 1, e4→e5 front 1, g6→f6 side 1, e5→e4 front 0, g7→g6 front 0}; e5 removed, f6 health 3. Last line `23. g5-g6:NW [A: g6>f6] [S: e5>e4]`. |
| S6 | Assignment errors | `A: g6>e8` → `Err(Assignment)`. Committing A twice → `Err(AlreadyLocked(A))`. Q39 + `g5-g6:SW` → owes `[false,true]`; an A assignment → `Err(NothingToAssign(A))`; S's commit alone triggers the reveal. |
| S7 | Secrecy (as built: the property runs exhaustively over the 18 reference combats where both sides choose at once, since random play almost never reaches that state) | In S4's assignment stage, for both `A: g6>f6` and `A: g6>g7`: `view(Side(S))` is **identical** (`Eq`), with `locked[A] = true` and A's commitment hidden. `view(Both)` shows it. Proptest over random games: a side's view does not depend on the other side's pending choice. |
| S8 | Game over by the rules | `S M 20 4-0 AHa2N4 AHe5N4 SHh8S4 SHi8S4` + `i8:SW` → `over: (A, centre)`, tags `Result "A"` and `Reason "centre"`, then `Err(GameOver)`. `A M 7 0-0 AHe6N4 SHe5S2` + `e6:S` → `(A, annihilation)` (rear strike of 2 kills health 2). |
| S9 | Undo | Start, `c2-c3:N`, done, `g8-g7:S`, done, undo → `Move(S)`, one turn line. Undo → PPN equals the start. Undo → `Err(NothingToUndo)`. Undo from the assignment stage (Q39, A committed) → `Move(A)`, PPN equals Q39, commitments cleared. Computer config → `Err(UndoDisabled)`. |
| S10 | View content | `view.moves` equals the record lines; `view.last` equals `(A, g5-g6:NW)`. |
| S11 | Determinism (property) | The same random inputs give byte-identical records. |
| S12 | Bounded (fuzz) | Random call sequences with random, often invalid, inputs never panic, and the stage always agrees with the core phase. |

**M3** (fake clock, ms)

| # | Behaviour | Red test (exact) |
|---|---|---|
| S13 | Thread `now` through the API | Existing tests pass with `T0 = 0`. |
| S14 | Clock validation | `game(0)`, `game(10801)`, `turn(0,15)` → `Err(ClockError::OutOfRange)`. `game(1)` and `game(10800)` are accepted. The Clock tag round-trips. |
| S15 | Game clock, one window | Bank 600 s. A submits at 12 345; done at 16 000; `clocks(20 000)` = A 587 655 stopped, S 596 000 running. |
| S16 | Both clocks run in an assignment | Q39, bank 60 s. Action at 12 000, done at 13 000 → both windows open. A locks at 16 000 → A 45 000. S locks at 20 000 → S 53 000. Done at 25 000; at 26 500 S reads 51 500. |
| S17 | Turn timer resets | 30/15. Move at 29 999 is accepted. The next window opens with a fresh 30 000; unused time is not carried over. |
| S18 | Timeouts | Bank 1 s: `tick(999)` → nothing; `tick(1000)` → `(S, time)`, A reads 0, `next_deadline == Some(1000)`. `submit_action` at 1000 with no prior tick → `Err(GameOver)`, outcome time. |
| S19 | Simultaneous timeout | Q39, turn 30/15. Action at 5 000, done at 5 250 → deadlines 20 250. `tick(20 249)` → nothing. `tick(20 250)` → draw, `time`. If A committed at 10 000 → A wins on time. |
| S20 | Paused between windows | Presenting from 5 000 to 65 000 → no reading changes. |
| S21 | Resignation | `resign(S)` in `Move(A)` → `(A, resignation)`. Resigning during an assignment discards commitments (not recorded). Resigning when over → `Err(GameOver)`. |
| S22 | Undo restores clocks | Local, bank 600 s. A acts at 5 000, done at 6 000, undo at 9 000 → `Move(A)` with A 595 000 running from 9 000, S 600 000. |
| S23 | Snapshot and restore | Snapshot at 20 000 (S15 game) → `clocks 587655 596000`. `restore(.., 1 000 000)`: at 1 000 500 S reads 595 500; `next_deadline` = 1 596 000. Round-trip property holds. `phalanx-snapshot 2` → `Incompatible{found:2, expected:1}`. A damaged turn → `Replay{turn,..}`. Arbitrary strings never panic (proptest). |
| S24 | Mid-turn endings | A timeout during an assignment → last line is the bare action; replaying that record gives the same final view. |

### 1.6 Move tree (as built in M2, 2026-09-26)

- **Owned by the session.** `Tree` (`tree.rs`) is an append-only list of `Node { parent, turn: Option<(Turn, CombatReport)>, state, ids, children }`, rooted at the start. Node numbers never change, so the interface can hold them.
  - `follow(at, turn, report, state, ids)` adds a turn the session has already resolved. `play(rules, at, action, picks)` resolves one through the core's `apply_action` and `resolve_combat`.
  - Both return the child already there when the same turn, action and picks, was played from `at` before, so a line played again is never duplicated.
- **The game's line.** The session keeps `main`, the game's node numbers from `[0]`. A turn joins the tree when its combat resolves, so a turn whose targets are still being chosen is in the record but not yet in the tree.
- **Undo keeps the move.** Undo truncates `main` to the record's turns plus the start, and the node taken back stays in the tree as a variation (the owner kept this, 7.1).
- **Variations.** `explore(at, action, picks)` plays both sides' picks at once, openly, and leaves the game untouched. It is refused with `LiveGame` while a game without undo (against the computer, M3) is not over, as spec 9.3 requires; local test games and finished games allow it.
- **Queries from any position.** `node_actions(at)` and `node_preview(at, action)`, so move input works the same while looking back. `NoNode` answers a number no node has.
- **Tests.** Exact unit tests in `tree.rs` and five in `tests/session/tree.rs`.

## 2. phalanx-ai

### 2.1 Design

- **Player trait.** `trait Player { fn choose_action(&mut self, s: &State) -> Option<Action>; fn choose_assignment(&mut self, s: &State, side: Side) -> Assignment; }`
  - `PublicView` is the core `State`: pending assignments live in the session, never in the `State`.
  - `Option` keeps the rule that no public function panics: `None` means no decision is owed. `choose_assignment` returns an empty assignment when nothing is owed.
  - Modules: `rng.rs`, `stand_in.rs`, `eval.rs`, `one_move.rs`, `uniform.rs` (the baseline player used by tests and golden records).
- **SplitMix64.**
  - `next_u64` is the standard mix with wrapping arithmetic.
  - `next_f64` = `(x >> 11) as f64 · 2⁻⁵³`.
  - `below(n)` = `(x as u128 · n) >> 64`.
- **Stand-in assignment** (for the AI's own choices, and for both sides when it evaluates an action).
  - Put the side's two-option strikers in its own canonical order: tile index after the 180° perspective rotation for Sparta (rank ascending, then file).
  - Try all 2^k choices, counting this side's single-option strikes too. Maximise (enemy kills, total damage).
  - On a tie, take the choice with the lexicographically smallest bit vector, where bit 0 means front-left and the first striker in own order is most significant.
- **Evaluation.**
  - `terms(state, M) -> Terms` is all integers: pieces, health, links (neighbour in direction f, same side and facing), exposure (empty on-board side and rear tiles, slots 0 to 3 = directions f..f+3, next to any enemy), points, centre (±1/0), centre-adjacent counts, each side's nearest distance to the centre, and the nearest-enemy distance sum and count.
  - `score(terms)` combines them in a fixed order: 20, 1, 0.8, −1.5, 25, ±8, 4, 1, −0.6·(sum/n).
  - Finished games score win `1e6 − turn`, draw −50, loss `−1e6 + turn`, where `turn` is the finished state's turn field.
- **Choosing an action.**
  - For each legal action: `apply_action` → stand-in for both sides → `resolve_combat` → score for the mover.
  - Sort by score descending, then perspective index ascending (a total order, with `total_cmp`).
  - Take the top 8 and weight them `libm::exp((v − v0)/1.5)`. Draw `u = next_f64()` and pick the first index where `x = u·Σw` minus the running weights reaches ≤ 0. T = 0 picks the first and does not draw.
- **Determinism.** Floats use only +, −, ×, ÷ and `libm::exp`. Rust never fuses multiply-adds. There is no `f64::exp` or `powf`.
- **Seeding.** The client generates a safe-integer seed (53 bits) with `crypto.getRandomValues`. The authority records `Computer: one-move, seed N` and saves the RNG state in the snapshot.

### 2.2 Test-first slices

| # | Behaviour | Red test (exact) |
|---|---|---|
| A1 | SplitMix64 | Seed 0 → 16294208416658607535, 7960286522194355700, 487617019471545679. Seed 1234567 → 6457827717110365317, 3203168211198807973, 9817491932198370423. Seed 12345 `next_f64` → 0.1330796686614273. |
| A2 | Stand-in | Q39 after `g5-g6:NW` → `A: g6>f6` (more damage) and `S: e5>e4` (a tie, so front-left). Kill beats damage: `A C 5 0-0 AHe4N4 SHe5N4 SHf5SE1` → `A: e4>f5`, although e5 takes a rear strike of 2 and is front-left. Properties: always accepted by the core; unchanged by the 180° rotation plus side swap. |
| A3 | Evaluation terms | Start, M = A: pieces 6/6, health 24/24, links 5/5, exposure 0/0, centre distance 3/3, nearest-enemy 36/6 → score **−3.5999999999999996**. Q39, M = A: health 23/21, links 2/1, exposure 1/3, points 1/2, centre −1, adjacent 2/1, centre distance 1/0, nearest-enemy 12/6 → **−25.4**; M = S → **22.9**. S8's finished states: A 999 979 and −999 979 (centre, turn 21), 999 993 (annihilation, turn 7). |
| A4 | Ordering | Comparator (score descending, then perspective index). At T = 0, `choose(flip(s)) == flip(choose(s))` (property; flip = 180° rotation plus side swap, built in test helpers from the core's transforms). |
| A5 | Softmax over the top 8 | Scores [3, 1.5, 0]: u = 0.5 → 0, 0.7 → 1, 0.95 → 2. Ten equal scores with u = 0.999 → 7. T = 0 → 0 and no draw. |
| A6 | `OneMove` | Always returns a legal action and a valid assignment (random states). The same seed gives the same choices; different seeds diverge. |
| A7 | Beats random | Wins ≥ 195/200 against `Uniform` (the AI plays each side in half the games; seeds `g` and `1000+g`). Marked `#[cfg_attr(debug_assertions, ignore)]`, so it runs only in `cargo test --release`. |
| A8 | Golden game | Through the native `Authority<FakeTime>`: `Uniform(7)` with stand-in assignments as Athens against `OneMove(12345)` as Sparta, clock off, date fixed. The record must equal `tests/reference/golden/vs-computer-12345.record` (`PHALANX_BLESS=1` writes it). The same file is checked by the wasm contract test and by Playwright: native, wasm in Node, and the browser must all agree. |

## 3. phalanx-wasm, worker and protocol

### 3.1 How messages are encoded

| Option | Verdict |
|---|---|
| wasm-bindgen structs | Rejected. Class instances cannot cross `postMessage`; the worker would convert them to plain objects anyway, and they need `.free()`. |
| serde + serde-wasm-bindgen | Rejected. It needs a proc-macro stack that is not on the allowed list. TS types would still be hand-written or need another crate. |
| js-sys `Object`/`Reflect` | Rejected. js-sys is not allowed, and the code is verbose. |
| **Rust emits JSON strings; inputs are numbers and notation** | **Chosen.** No new crate. The only structured input is the save file, which is session-owned text. |

TypeScript types are hand-written in `web/src/protocol/types.ts`. They are pinned three ways: fixtures are typed with them (compile time), the contract tests compare the real wasm output with those fixtures using Vitest's `toMatchFileSnapshot`, and the UI tests import the same fixtures.

### 3.2 Message schema

```ts
export type Side = 'A' | 'S'; export type Facing = 0 | 1 | 2 | 3 | 4 | 5;
export type Reason = 'centre' | 'annihilation' | 'round-limit' | 'time' | 'resignation';
export interface Piece { id: number; side: Side; tile: string; facing: Facing; health: number }
export interface Board { pieces: Piece[]; walls: [number, number][] }            // walls come from the core
export interface Strike { attacker: number; defender: number; group: 'front' | 'side' | 'rear'; damage: number }
export interface Preview extends Board { strikes: Strike[]; options: { striker: number; targets: [Strike, Strike] }[];
  ranges: { defender: number; min: number; max: number }[] }                      // board = after the action
export interface LegalAction { n: string; piece: number; to: string; facing: Facing }
export type Pair = [striker: number, target: number];
export type Stage = { kind: 'move'; side: Side }
  | { kind: 'assign'; owes: [boolean, boolean]; locked: [boolean, boolean]; commits: [Pair[] | null, Pair[] | null]; combat: Preview }
  | { kind: 'presenting' } | { kind: 'over'; result: Side | 'D'; reason: Reason };
export interface View extends Board { you: Side | 'both'; radius: number; roundLimit: number; pointsToWin: number;
  turn: number; toAct: Side; points: [number, number]; stage: Stage; last: { from: string; to: string } | null;
  moves: string[]; undoable: boolean }
export type Request = { id: number } & ({ type: 'newGame'; config: GameConfig } | { type: 'legalActions' }
  | { type: 'preview'; action: string } | { type: 'submitAction'; action: string }
  | { type: 'submitAssignment'; side: Side; pairs: Pair[] } | { type: 'presentationDone' } | { type: 'resign'; side: Side }
  | { type: 'undo' } | { type: 'exportRecord' } | { type: 'snapshot' } | { type: 'restore'; snapshot: string });
export type Reply = { re: number; ok: unknown } | { re: number; err: { code: ErrorCode; message: string } };
export type AuthorityEvent = { type: 'view'; view: View }
  | { type: 'played'; side: Side; action: string; piece: number; board: Board }
  | { type: 'reveal'; strikes: Strike[]; removed: number[]; scored: Side | null; board: Board }   // board = after damage
  | { type: 'clocks'; readings: [{ ms: number; running: boolean }, { ms: number; running: boolean }] }
  | { type: 'gameOver'; result: Side | 'D'; reason: Reason };
export interface GameConfig { mode: 'local' | 'computer'; human?: Side; seed?: number; clock: ClockConfig; date: string; position?: string }
```

- Pieces are referenced by id everywhere; tiles appear only in `tile`, `to` and `last`. The client echoes `n` back, so it never writes notation.
- A typed `Replies` map gives each request its reply type: `legalActions` → `LegalAction[]`, `preview` → `Preview`, `exportRecord` and `snapshot` → `string`, all others → `null`.
- **Error codes** (one exhaustive `match`, one test per variant): `bad-request` (from the TS host), `no-game`, `bad-config`, `bad-notation`, `illegal-action`, `wrong-stage`, `not-your-side`, `nothing-to-assign`, `already-locked`, `bad-assignment`, `game-over`, `undo-unavailable`, `nothing-to-undo`, `bad-snapshot`, `incompatible-snapshot`.
- `clocks` carries no authority timestamp (approved). The client counts down from when it receives the message.
- **As built in M2 (2026-09-26):**
  - `last` names only the tiles. Spec 9.6 outlines the last move's origin and destination tiles, and the moved piece may have fallen in its combat, leaving no identifier to name it.
  - The exports take the wire's own values: `newGame(date, position?)` (local test games, clock off), `legalActions()`, `preview(n)`, `submitAction(n)`, `submitAssignment(side, pairs)` with the pairs flattened to `[striker, target, …]`, `presentationDone()`, `undo()` and `exportRecord()`.
  - Each export returns one JSON text, `{"ok":…,"events":[…]}` or `{"err":{"code":…,"message":…},"events":[…]}`. The host adds `re`, posts the reply, then posts each event in order.
  - Rust itself answers `bad-request` for a side letter other than `A` or `S`, or for an odd number of identifiers, so the authority is safe even without the host's guard.
  - **The move tree** (1.6). Every view carries `tree: { nodes: [{ parent, line }], main: [...] }`: each node's parent and the record line of the turn that reached it, and the game's line of node numbers.
  - **Calls on the tree.**
    - `legalActions(node?)` and `preview(action, node?)` answer at a node when one is given.
    - `position(node)` gives `{ turn, toAct, points, pieces, walls, last, over }`.
    - `explore(node, action, athens, sparta)` plays a variation, each side's picks flattened like `submitAssignment`'s. It replies with the number of the node reached, and sends a view, since the tree grew.
  - **New error codes:** `no-node` and `live-game`.

### 3.3 Hosting the session and the AI

- **Modules.** `authority.rs` (pure: `Authority<T: Time>` holds the session, an optional `(Side, OneMove)`, the viewer and the time source; every method returns `Out { reply, events }`), `protocol.rs` (events to JSON and the error codes), `json.rs` (a writer: integers, strings with RFC 8259 escaping, arrays, objects), `lib.rs` (the wasm-bindgen wrapper).
- **Time injection.** Plain wasm-bindgen, no js-sys:
  ```rust
  #[wasm_bindgen] extern "C" { pub type TimeSource; #[wasm_bindgen(method)] fn now(this: &TimeSource) -> f64; }
  ```
  The worker passes `performance`; the Node contract tests pass `{ now: () => t }`. Native tests use `FakeTime`, which returns a scripted queue of times.
- **Tick first.** Every mutating export runs `tick(now)` before the input.
- **AI turns and deadlines.** `nextWake()` returns `now` when the AI owes a decision (its move window, or its assignment window before it has committed); otherwise the earliest clock deadline; otherwise NaN.
  - `wake()` reads t0 and ticks. If the AI is due, it decides, reads **t1 after thinking**, ticks at t1 (the AI can time out while thinking), then submits at t1. The AI's thinking time really counts against its clock.
- **Worker host** (`web/src/authority/host.ts`, pure and testable):
  - checks the request shape (type guard) → calls the matching export → posts the reply with `re`, then each event in order;
  - then keeps exactly one timer: `setTimeout(wake, max(0, nextWake − now))`, cleared and re-armed after every call. There is no polling.
- **`presentationDone` handshake.** The client sends it exactly when its presentation queue is empty and the latest applied view is `presenting`, at most once per such view. After a resume, a view that arrives as `presenting` is acknowledged immediately.
- **Build.** `crate-type = ["cdylib", "rlib"]`, `wasm-bindgen = "=0.2.X"` pinned exactly, and a `[profile.wasm]` inheriting release with `lto`, `codegen-units = 1`, `panic = "abort"`.

### 3.4 Test-first slices

- **X1 JSON writer.** Exact strings: `"a\"b\\c\n\u{1}"` → `"a\\\"b\\\\c\\n\\u0001"`, plus nested objects and arrays.
- **X2 Encoding.** Start `view`, legal actions (78, `a2:NE` first), and the Q39 `g5-g6:NW` preview with ranges e5 [2,2], f6 [0,1], and g7, g6, e4, d4 at [0,0].
- **X3 Local authority** (`Authority<FakeTime>`): the event order for each request; secrecy of `Side` views; every error variant mapped to its code.
- **X4 Bindings.** Build script plus a Node contract smoke test: `init({ module_or_path: bytes })` → `newGame` → the view equals `start.view.json`.
- **X5 (M3).** Computer mode with `wake`/`nextWake`. The think-time charge is exact (FakeTime queue: window opens at 1 000, t1 = 1 037 → AI charged 37 ms). Clock events, resignation (`not-your-side` for the AI's side), and snapshot/restore including the RNG state.

### 3.5 As built in M3: the computer mode (2026-09-27)

- **Diogenes, not the one-move player,** plays the computer's side, at the strength chosen on the New game screen: 3,000, 10,000 or 30,000 simulations a move (spec 7, 9.2).
- **The export** is `newComputerGame(date, human, seed, simulations, position?)`, beside the local `newGame`.
  - `human` is `A` or `S`. The seed is a browser number, a whole number from 0 to 2^53 − 1, and the budget runs from 1 to 1,000,000; anything else is `bad-config`.
  - The record names the computer `Computer: diogenes:sims=<n>, seed <s>`.
  - Undo is off, and views are for the human's side only, so Diogenes' picks stay hidden until the reveal.
- **`nextWake` and `wake`** follow 3.3 without a time source yet: `nextWake` is 0 while Diogenes owes a decision and NaN otherwise, so the host's one timer fires at once. The clocks will add their deadlines, and the think-time charge with them.
- **`not-your-side`** refuses an action while Diogenes is to move, and picks for Diogenes' side.
- **The worker host** has `waker(authority, post, timers)`: it clears the timer after every request, sets it for `nextWake`, and posts `wake`'s events when it fires.
- **The interface.**
  - Home offers Play against Diogenes and Local test game.
  - New game has the side and the strength; Random picks a side for each game, and Rematch picks again with a new seed. `?seed=` fixes the seed for tests.
  - The game screen opens move windows only for the human's side. While Diogenes decides it says "Diogenes is thinking." or "Diogenes is choosing its targets."
  - Looking back is view-only until the game ends. The result says "You won." or "Diogenes won." before the words.
- **Not built yet:** clocks, resignation, Settings, and snapshots with the RNG state (X5's remaining items, and M3's section 4.4).
- **Speed** (BENCHMARKS.md): one decision in WebAssembly takes a median of 28 ms at 3,000 simulations, 77 ms at 10,000 and 244 ms at 30,000. Spec 11.5's 50 ms at the 99th percentile holds only at 3,000. The module grew from 62.9 kB to 77.3 kB gzipped, and the whole bundle is 124,483 bytes of 400,000.

## 4. Web app

### 4.1 Layout

```
web/  index.html  vite.config.ts  playwright.config.ts  tsconfig.json  eslint.config.js  .prettierrc
  public/fonts/                 self-hosted woff2 files, latin and greek unicode-range, with OFL texts: Commissioner 400–700,
                                GFS Neohellenic 400/700, IBM Plex Mono 400/500/600 (the prototype's exact set)
  scripts/size.mjs
  src/  main.ts  App.vue        App.vue switches screens with a `screen` ref and <component :is>; no router
    styles/     tokens.css (prototype variables, verbatim)  base.css (seg, btn, chip, kbd, phase bar)  board.css (drawing rules verbatim; durations × var(--anim))  fonts.css
    protocol/   types.ts  guards.ts
    authority/  worker.ts (entry, ~15 lines)  host.ts  client.ts (request ids, event stream, failure detection)
    board/      geometry.ts  scene.ts  jab.ts  Board.vue
                TileLayer LinkLayer PieceLayer(Glyph) StrikeLayer MarkLayer RingLayer KiteLayer HealthLayer BadgeLayer SparkLayer (.vue)
    game/       orders.ts (scheme-B reducer)  assign.ts (reducer)  presentation.ts (queue)  phases.ts  format.ts  useGame.ts
    settings/   storage.ts  settings.ts  snapshots.ts (M3)
    env/        motion.ts (matchMedia passed in)
    screens/    Home  Game  GameOver  NewGame (M3)  Settings (M3)
    ui/         PhaseBar  ScorePanel  TurnInfo  StatusLine  LockChips  Controls  MoveList  RecordCopy  DamageLegend  Clocks (M3)  ConfirmResign (M3)
  tests/contract/  (Node, real wasm)   tests/fixtures/*.json   tests/e2e/*.spec.ts
```

- **Board is reusable.** `<Board :scene @tap @hover>` depends only on its props. The layers are drawn in the prototype's exact z-order: tiles and centre ring → links, glyphs, path, ghost, crosses → strikes → `?` marks → target rings → kites and chevrons → health numbers → badges → sparks.
- **Keeping the engine out of Vue reactivity.** Messages become `markRaw` objects held in `shallowRef`s and are replaced wholesale. The engine itself lives in the worker.
- **Board element attributes.** Glyphs carry `data-piece` and `data-tile`; kites carry `data-tile`, `data-facing` and `data-action`. The same attributes drive click handling and Playwright selectors, so there are no test-only hooks.
- **Theme.** It follows the system only (approved), so there is no `[data-theme]` override CSS.
- **Board orientation.** Athens is always at the bottom (owner's decision).

### 4.2 Behaviour kept from the prototype

- **Scheme-B input** (`orders.ts`, state `{selected, pending, hover}`):
  - tapping an own piece selects it; tapping it again deselects;
  - tapping a kite makes the move pending (with instant moves on, it returns `{submit}`);
  - tapping a legal tile outside its kites does nothing; tapping the ghost does nothing;
  - tapping empty space, an enemy or Esc clears;
  - Enter or End turn returns `{submit: pending}`;
  - hovering a kite with a mouse sets `hover`.

  Previews are cached per move window by `n`, and stale replies are dropped.
- **Assignment** (`assign.ts`): the first unassigned striker is selected automatically; the two targets are ringed; tapping a target assigns it and moves on to the next unassigned striker; tapping another `?` striker switches to it; Esc clears the selection; Lock in is enabled only when every striker is assigned. In local test games the side that moved assigns first, then the other side.
- **Presentation queue.** Events are processed strictly in order:
  - `view` and `clocks` apply instantly;
  - `played` plays the glide (250 ms);
  - `reveal` plays Reveal (1300 ms), Damage (1500 ms; jab from 0 to 540 ms, hit at 140 ms) and Fallen (1200 ms);
  - **empty phases are skipped** (owner's decision): Reveal and Damage when there are no strikes, Fallen when nobody falls, each marked as skipped in the phase bar;
  - `gameOver` shows the Game over screen once the queue is empty.

  Other rules:
  - Fast halves every duration, including the CSS `--anim` durations. Off sets them to 0.
  - Reduced motion keeps the durations but applies no transforms, applies health at the start of the phase, and the media query switches off the CSS animations.
  - The queue uses rAF, so it pauses in hidden tabs while no clock runs.

### 4.3 Enforcing the style

1. **Style-parity test.** Reads `spec/explorations/q28-move-input.html` directly, as `q28-check` does. Every light and dark variable must equal `tokens.css`. The board and aftermath rule blocks must match `board.css` after whitespace normalisation, with an explicit allow-list for the parametrised durations.
2. **Prototype-parity test.** jsdom runs the prototype's own scripts (`runScripts: 'dangerously'`), selects scheme B, clicks g5, then the g6/NW kite, then drives the assignment state. Our fixtures → `scene.ts` → `Board` must render the same normalised SVG as the prototype for the same states: tag, class set, geometry attributes and text, compared per layer as sets and ignoring `data-*`.
3. **Visual checkpoint.** The owner approves screenshots of the elements the prototype does not have before the Playwright baselines are frozen:
   - the last-move outline, score pips, clocks and move list;
   - Home, New game, Settings and Game over;
   - the resign confirmation, notices, failure overlay and damage legend.

### 4.4 Test-first slices (exact)

| # | Module | Red test (exact) |
|---|---|---|
| W1 | `geometry.ts` | 61 tiles; `viewBox "-275 -248 550.01 496"`; `center(1,0) = [58.89, 0]`; hex `29.44,-17 29.44,17 0,34 -29.44,17 -29.44,-17 0,-34`; centre ring `24.25,-14 … 0,-28`; wedge `M 23 0 L 8.04 6.75 L 8.04 -6.75 Z`; e5 health at `x=-11 y=22.65`; e5/N kite `0,0 -14.72,-25.5 0,-34 14.72,-25.5` and chevron `0,-29.24 -3.35,-21.16 3.35,-21.16`; e5 badge "2" rect `6.7,-23.5,16.6×15`, text at `15,-12.2`; f6 badge "0–1" width 29.8; e4→e5 arrow at offset 4.5: line `25.59,35.33 → 14.65,16.37`, head `11.65,11.17 18.44,15.34 11.86,19.14`. All 61 tile names round-trip. |
| W2 | `scene.ts` (the spec 11.2 fixture) | Q39 with `g5-g6:NW` pending and preview on: badges **exactly** e5 `2`, f6 `0–1`, and g7, e4, d4, g6 `0` (zero class); `?` on e5 and g6; arrows d4→e5 and e4→e5 plain, g7→g6 blocked, g6→f6 / g6→g7 / e5→e4 / e5→d4 dashed "possible"; offset 4.5 on each two-way pair, 0 on g6→f6. Selecting g5: 13 kites (g6 {N,NE,SW,NW}, h6 {N,NE,SE,NW}, g5 {NE,SE,S,SW,NW}); legal tiles {g6, h6}. With preview off: ghost, faded origin and path, but no strikes or badges. |
| W3 | `orders.ts` | The full transition table above, with exact effects; instant mode submits on kite tap. |
| W4 | `assign.ts` | Q39 after `g5-g6:NW`, Athens: g6 selected, rings on f6 and g7. Tap g7 → `{g6:g7}` and lock enabled. Tap g6, then f6 → `{g6:f6}`. Tap e8 → no change. Lock → `{submit: A, [[g6,f6]]}`. In a local game, after A locks: e5 selected, rings on e4 and d4. |
| W5 | `phases.ts` | Current phase `damage` with Assign skipped → Move `done`, Assign `done skip`, Reveal `done`, Damage `now`, Fallen and Next empty. A quiet turn → Reveal, Damage and Fallen all marked skipped. |
| W6 | `presentation.ts` (fake rAF and clock) | Normal: phases at 0/250/1550/3050, `presentationDone` sent at 4250. Fast: done at 2125. Off: done in the same tick. `played` with an assignment to follow → done at 250. A quiet move (no strikes) → done at 250. Strikes with nobody falling → done at 3050. `gameOver` shown after Fallen, with no done sent. |
| W7 | `jab.ts` | d4→e5: t = 70 `translate(3.94 -6.82) rotate(296.25)`; t = 140 **`translate(4.5 -7.79) rotate(300)`**; t = 370 `translate(2.25 -3.9) rotate(285)`; t = 540 back to rest. e5→e4 at t = 140: `translate(4.5 7.79) rotate(60)`. Recoil on f6 from g6: t = 140 `translate(0 0)`, t = 270 `translate(-3.5 0)`. Sparks: at t = 140 radii 3 → 7, opacity 1; at t = 290 radii 5.5 → 11.5, opacity 0.5; gone after 540. |
| W8 | `client.ts` (fake port) | Replies match their requests by `re`; typed errors reject the right promise; a worker `error` sets `failed` and rejects pending requests. |
| W9 | `host.ts` (fake authority, fake timers) | Exact export arguments; a bad shape → `bad-request`; (M3) the timer is re-armed at `nextWake`, `wake` output is posted, and there is a single timer. |
| W10 | `storage.ts` / `settings.ts` | Round-trip; a throwing Storage leaves the game working; invalid JSON gives defaults; partial settings are merged with defaults. |
| W11 | Board components (jsdom) | 61 `.tile` polygons; e5 has the centre class plus the ring. Glyph structure is `g.glyph > g.lunge > g.aim > path.wedge, circle.shield(r=12.5), circle.rim(r=8.3)` plus `text.mark` α or Λ. **Health position is the same for facing N and SE.** Layer DOM order is exact (health above strikes). At t = 140 of the jab: `.lunge`/`.aim` attributes as in W7, health text updated with `pop`, shields of e4 and g6 get `clang`. Prototype-parity test from 4.3. |
| W12 | Game screen (jsdom, fake client, fixtures) | Tap g5 → 13 `.kite`. Tap the g6/NW kite → `preview('g5-g6:NW')` → badges as in W2. Enter → `submitAction('g5-g6:NW')`. Esc clears. Buttons are shown and enabled as in the prototype's `render()`. |
| W13 | Screens and format (M2) | `describeResult` wording (for the owner's review); Rematch, Home and Copy (clipboard succeeds, or no clipboard → selected `<textarea>`); Undo is shown only in local games. |
| M3 | Clocks and screens | `formatClock`: 600000 → `10:00`, 599999 → `9:59`, 10000 → `0:10`, 9999 → `9.9`, 99 → `0.0`, 10800000 → `180:00` (floor). Countdown from the receipt time with fake rAF (10 500 running → `9.9` at +600). New game validation (1..180 minutes; 1..10 800 s); Settings persisted and applied (preview off, instant, Fast); resign confirmation inside the page; resume offer and incompatible-save notice; failure → restore from the last snapshot (fake port). |

### 4.5 As built in M2 (2026-09-26)

- **Layout.** Leaner than 4.1:
  - `board/HexBoard.vue` draws every layer itself in the prototype's order, with `HopliteGlyph.vue`; Vue wants multi-word component names.
  - The turn, status, chips and controls sit in `GameScreen.vue`.
  - Game over is `ui/GameOverPanel.vue`, a dialog over the game screen rather than a screen of its own.
  - `game/tree.ts` lays the move tree out for the list and steps through it.
- **Fixtures** are TypeScript modules (`export default … as const satisfies Type`), written from the real module by the contract tests with `toMatchFileSnapshot`. The compiler checks them against the protocol, and the interface's tests import them.
- **Looking back and branching** (spec 9.3):
  - Choosing a move in the list, or ← and →, puts that position on the board with its turn, score and last move. A banner names the position, and Back to the game (or → onto the game's position) returns.
  - While a turn's targets are being chosen, that pending turn is the game's position in the list, and the one before it is history.
  - A move made from a position looked back at is previewed as usual. Each side with a choice then picks openly, the mover first, and the board moves to the node reached **without animation** (the owner kept this, 7.1).
  - A view that differs from the open decision window's only in its tree, as after a variation, keeps that window and whatever has been chosen in it.
- **The result covers the game.** The Game over panel is a modal dialog: it takes the focus, the play area behind it is `inert`, and the game's keys do nothing until it closes; a stopped engine does the same. Besides Rematch, Home and Copy game record, it has **Look over the game** (the owner kept this, 7.1), which closes it so that a finished game can be looked back over and branched from, as spec 9.3 allows.
- **Home** offers only Local test game until M3 brings the computer and Settings.
- **Sparta's interaction colours** (the owner's call, 7.1). When Sparta moves or picks, the scene names Sparta as the acting side, and the board takes the class `acting-sparta`. `game.css` then rebinds `--legal`, `--sel` and `--kite-on` to a red family (`--foe-legal`, `--foe-sel`, `--foe-kite-on`, in both themes), and draws the legal and chosen strokes, the ghost's outline, the path and the chevrons in `--foe`. The prototype's CSS stays verbatim, and Athens keeps its blue.
- **The last move** is outlined in `--ink-2`, 2.2 wide, until the next action (spec 9.6; the owner kept this, 7.1).

## 5. Build and test pipeline

- **Load limits (hard requirement).**
  - `.cargo/config.toml`: `[build] jobs = 2`, `[env] RUST_TEST_THREADS = "2"`.
  - Vitest `maxWorkers: 2`; Playwright `workers: 2`; no watch mode in any script.
  - Heavy scripts are prefixed with `nice -n 19`; `check` runs its steps one after another.
  - `wasm-bindgen-cli` comes from the prebuilt GitHub release, not `cargo install`.
- **npm scripts:**
  - `wasm`: `tools/build-wasm.sh`. It runs `cargo build -p phalanx-wasm --target wasm32-unknown-unknown --profile wasm`, fails fast if `wasm-bindgen --version` differs from `Cargo.lock`, runs `wasm-bindgen --target web --out-dir web/pkg --out-name phalanx`, then `wasm-opt -O3 --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-reference-types --enable-multivalue`. No wasm-pack.
  - `dev`, `build` (`vue-tsc --noEmit && vite build`), `preview` (port 4173).
  - `lint` (eslint and prettier --check), `typecheck`.
  - `test` (logic and components), `test:contract`, `coverage` (≥ 90% lines on `src/**/*.ts`), `e2e`, `size`.
  - `check` (lint, then typecheck, then test, then test:contract).
- **Vite.** `worker.format: 'es'`; the worker does `import wasmUrl from '@wasm/phalanx_bg.wasm?url'`, then `init({ module_or_path: wasmUrl })`.
- **Vitest projects.** `logic` (node, `*.test.ts`), `components` (jsdom plus the Vue plugin, `*.dom.test.ts`), `contract` (node; real `web/pkg` loaded as bytes through the same `host.ts` with a fake time source).
- **Playwright.**
  - It serves the production build with `vite preview`.
  - It sets the animation speed through the real settings seam, using `addInitScript` to write it into localStorage.
  - It uses `page.clock` for screenshots taken during animations.
  - It uses URL parameters that the app always honours: `?ppn=` for a local test start position, `?seed=` for the AI seed (M3), and `?perf=1` to record `performance.measure('authority:<type>')` entries.
  - Records are compared after normalising the Date tag.
  - Full suite on Chromium; a smoke test on Firefox and WebKit, including an iPad-sized touch-tap run.
  - **As built in M2:**
    - The touch run is a fourth project: WebKit as an iPad Mini in portrait (768 × 1024), where every press is a tap.
    - `?perf=1` has the client measure each call from its sending to its reply. `npm run perf` plays four reference games and a combat at Normal speed in all three engines, without Playwright's tracing, which stalls WebKit's frames. The results are in `BENCHMARKS.md`.
    - Chromium holds replies to calls made from an input until it has painted the next frame: 10 to 17 ms, against a worker that answers within 1 ms. Spec 11.5 (v1.3) now leaves that wait out of the target, at the owner's call (7.1).
    - The visual baselines (`tests/e2e/visual.spec.ts`) are eight still states in each theme, frozen after the owner's checkpoint:
      - Home and a new game;
      - Sparta's move after the last move;
      - a move previewed, and targets being chosen;
      - a variation looked at in the move tree;
      - Game over, and the engine stopped.

      They run in the Chromium project only when `CI` is set, and are compared with `*-chromium-linux.png` baselines. Running CI by hand with `update-baselines` (`gh workflow run ci.yml --ref <branch> -f update-baselines=true`) regenerates them in the pinned container and uploads them as the `visual-baselines` artifact.
  - Visual baselines (≤ 8 per theme, `@visual` tag): generated and compared only in the pinned Playwright Linux container in CI. Local runs skip them, and a `workflow_dispatch` job regenerates them as an artifact.
- **Size check.** `scripts/size.mjs` sums gzip sizes of the JS, CSS, HTML and wasm in `dist` (fonts excluded) and fails above 400 000 bytes.
- **GitHub Actions.**
  - `rust`: fmt, clippy `-D warnings`, test, `test --release -p phalanx-ai`, `llvm-cov --fail-under-lines 95` for core and session, bench smoke.
  - `wasm`: pinned wasm-bindgen and binaryen, builds `pkg` as an artifact.
  - `web` (needs `wasm`): npm ci, lint, typecheck, coverage, contract, build, size.
  - `e2e` (needs `web`; Playwright container): workers 2, report uploaded on failure.

## 6. Risks and mitigations

| Risk | Mitigation |
|---|---|
| wasm-bindgen crate and CLI versions drift apart | Exact `=` pin, committed lock file, version check in the build script, CI installs the exact version. |
| wasm-opt rejects the newer wasm features rustc emits by default | Explicit `--enable-*` flags matched to the pinned toolchain; contract tests run on the *optimised* module. |
| Workers and wasm are awkward in Vitest | The Worker itself is never run in Vitest; `host.ts` is tested with the real wasm in Node; the Worker entry is covered by Playwright on the production build. |
| Flaky animation tests | Injected clock and rAF in Vitest; in Playwright, speed Off or `page.clock`, static screenshot states, fonts self-hosted, `document.fonts.ready` awaited. |
| Screenshots differ between macOS and Linux | Baselines exist only in the pinned Linux container. |
| Clock drift and timer throttling | Deadline arithmetic plus tick-first plus rejecting late input; the client countdown is cosmetic and resynced on every `clocks` event. |
| AI float results differ between native and wasm | Only basic operations plus `libm`; a total sort order; one golden record checked three ways. |
| Save format changes | `phalanx-snapshot N` header, validation by replay, incompatible saves discarded with a notice. The version is bumped whenever the snapshot or notation format changes. |
| Unknowns in the milestone-1 API | The required additions are listed in 1.4; any gap is added to core under core TDD first. |
| `forbid(unsafe_code)` conflicts with wasm-bindgen macros | `forbid` in session and ai; `deny` plus a narrow allow in phalanx-wasm; no hand-written unsafe code. |
| A secrecy regression | View-independence property tests (Rust) plus a contract test that the human's views before and after the AI commits differ only in `locked`. |

## 7. Resolved flags (approved with the plan)

- **U1 Uniform gate.** Adopted.
- **U2 Empty phases.** Skipped (owner's decision).
- **U3 Mid-turn endings.** As in 1.3.
- **U4 `{clk}`.** Omitted in v1.
- **U5 `PublicView`.** It is the core `State`; `choose_action` returns `Option`.
- **U6 Stand-in tie-break.** As in 2.1.
- **U7 Local test games with clocks.** Both assignment clocks run while the sides assign one after the other. Accepted for a testing tool.
- **U8 Walls.** Come from the core.
- **U9 Visual checkpoint.** Planned in M2 and M3.
- **U10 Theme.** System only.
- **U11 Orientation.** Athens always at the bottom (owner's decision).
- **U12 Glide.** Ease-in-out cubic, turning by the shortest angle.
- **U13 Speed Off.** Instant state changes.
- **U14 Resign in local test games.** The side to act.
- **U15 Damage table.** A legend under the board.
- **U16 Saves.** After every view, and on `visibilitychange`.
- **U17 Wording.** Result and status wording is reviewed by the owner at the visual checkpoint.
- **U19 Dev-only web tools.** `@vitejs/plugin-vue`, `jsdom`, `@vitest/coverage-v8`, `typescript-eslint`, `eslint-plugin-vue`, `@types/node`.
- **U26 `?ppn=`.** Supported.
- **Scope trims.**
  - `clocks` carries no authority time.
  - The 2 ms 99th percentile in the browser and 60 fps are measured and recorded, not asserted.
  - Full end-to-end tests on Chromium, smoke tests elsewhere.

### 7.1 Decisions taken while building M2, and the owner's calls

Each choice was taken to keep M2 moving. At the visual checkpoint (2026-09-26) the owner decided every one, and spec v1.3 records those that change the spec.

| # | Decision | The owner's call |
|---|---|---|
| 1 | Undo keeps the move taken back in the move tree, as a variation. | Kept. |
| 2 | Variations move to their result without animation. | Kept. |
| 3 | Game over has a fourth button, Look over the game, the way to look back over a finished game and branch from it (spec 9.3). | Kept. |
| 4 | Sparta's selection and targets used the prototype's blue, like Athens'. | **Changed:** a red family for Sparta (4.5). |
| 5 | The last move is outlined in `--ink-2`, 2.2 wide. | Kept. |
| 6 | Home offers only Local test game until M3. | Kept. |
| 7 | The wording (U17): every line in `format.ts`, and the Home blurb following spec 1 on scoring. | Kept. |
| 8 | In Chromium, calls made from a tap measure 10 to 17 ms end to end, because Chromium holds the reply until it has painted the next frame; the worker answers within 1 ms. | **Changed:** spec 11.5 counts the authority and its messaging, and leaves that wait out. |
