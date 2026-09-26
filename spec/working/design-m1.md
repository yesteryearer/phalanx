# Milestone 1 design: `phalanx-core`

This is the rules-engine design review, adopted with the implementation plan the owner approved on 2026-09-25. The spec (`spec/phalanx-v1.md`) remains the source of truth. This document holds the detailed layout, the test-first slices, and the exact fixtures.

**Update for spec v2.2 (2026-09-26):** a piece that has not yet stepped may take a two-tile step (spec 3.6), and PPN marks it with a star. Action indices are now `tile × 114 + slot × 6 + facing`, with slots 7 to 18 for the two-tile steps' bearings, so the index fixtures below, at 42 per tile, are v1's; the engine's own tests hold the current values.

Every fixture was checked against the simulator's rules code (`spec/explorations/q20-sim`) under v1 rules. The reference-data numbers come from a real dry run of the generator.

## 0. Facts checked before planning

- **Machine:** Apple M2 (4 performance and 4 efficiency cores), macOS 26.5.2.
- **`jsc`:** passes script arguments after `--` as `arguments`, and exits with code 3 on an uncaught exception.
- **Versions:** Rust 1.98.1 (2026-09-03), proptest 1.11.0, criterion 0.8.2; Homebrew has a prebuilt cargo-llvm-cov 0.9.1.
- **Reference dry run** (Athens first; seeds count up from 1 until each profile has 125 games that end before the round limit):
  - Cautious seed 51 is the only game that hit the limit, so the set is c1–c126 without c51, plus a1–a125.
  - 13,661 turns.
  - Endings: 193 centre, 57 annihilation, 0 double annihilation, 0 round limit.
  - 1,033 turns with a two-option choice, 30 of them with both sides choosing. 1,571 turns remove pieces.
  - Strikes: 11,565 front, 3,087 side, 1,114 rear. 1,932 have the wall bonus.
  - Legal-action counts range from 5 to 78. The longest game is 108 turns.
- **Simulator differences at the round limit:** it adds an extra scoring moment, and its tiebreak goes points then draw, with no pieces step. Excluding games that reach the limit removes both.
- **Generator gotcha:** `sim.js` declares top-level `const C`, `M`, `key` and others, so the generator must wrap its code in its own function.

## 1. Workspace, skeleton and toolchain

```
Cargo.toml                 workspace: resolver 3, edition 2024, shared lints, profiles
Cargo.lock                 committed
rust-toolchain.toml        pins 1.98.1 + components + wasm32 target
.cargo/config.toml         build.jobs = 2; RUST_TEST_THREADS = 2
rustfmt.toml, clippy.toml
.github/workflows/ci.yml   fmt, clippy, test, wasm32 compile check, bench smoke, coverage floor
README.md                  the same commands, plus the load-limit note
crates/phalanx-core/
  Cargo.toml               no [dependencies]; dev-dependencies: proptest, criterion
  src/lib.rs               crate docs, core-only lint attributes, re-exports (the public surface)
  src/hex.rs               Dir, Facing, Slot, Group: mod-6 algebra and facing codes
  src/board.rs             Tile, Board: tile <-> axial, canonical order, neighbours, centre, names
  src/ruleset.rs           Params, KindStats, Ruleset (validated params + Board), RulesetError, id print/parse
  src/list.rs              List<T, N>: private fixed-capacity Copy vector; Eq/Hash over live items only
  src/state.rs             Side, Kind, Piece, State, Phase, Outcome, Reason; initial position; lookups
  src/action.rs            Action, absolute/perspective index, movement table, legal_actions, apply_action, ActionError
  src/combat.rs            strikers, strike geometry (group, wall), damage, Assignment, resolve_combat, CombatReport
  src/turn.rs              end of turn: annihilation, round limit, next turn, scoring moment
  src/preview.rs           Preview: certain and possible strikes, damage ranges
  src/symmetry.rs          Sym (the 12 transforms) and the Symmetric trait
  src/notation.rs          Notation trait, Shown adapter, ParseError, cursor; tiles, facings, actions, assignments
  src/ppn.rs               PPN print, strict parse, semantic validation
  src/record.rs            game records (5.6): tags, turn lines, validation by replay
  tests/core/main.rs       one integration-test binary (faster to link at -j 2); modules below
  tests/core/support/      rng.rs (SplitMix64, random plies; no proptest), strategies.rs (proptest)
  tests/core/{rules,notation,symmetry,invariants,reference}.rs
  tests/no_alloc.rs        separate binary: a counting allocator proves zero allocations per ply
  benches/engine.rs        criterion: random plies/s plus 3 micro benchmarks
  BENCHMARKS.md            recorded measurements
tests/reference/games.tsv, positions.tsv   generated, checked in; self-describing '#' headers
tools/check.sh             the gate between slices, run under nice -n 19
tools/refgen/run.sh        runs jsc under nice -n 19 and writes tests/reference atomically
tools/refgen/refgen.js     the generator
```

Only `phalanx-core` is a workspace member in milestone 1. The session, AI, wasm and Python crates are not created yet, so there is no empty scaffolding.

**Config:**

```toml
# rust-toolchain.toml
[toolchain]
channel = "1.98.1"
components = ["clippy", "rustfmt", "llvm-tools"]
targets = ["wasm32-unknown-unknown"]
profile = "minimal"

# .cargo/config.toml  (the owner works on this machine: at most two jobs; run heavy commands under nice -n 19)
[build]
jobs = 2
[env]
RUST_TEST_THREADS = "2"

# Cargo.toml (workspace)
[workspace]
resolver = "3"
members = ["crates/phalanx-core"]
[workspace.package]
edition = "2024"
rust-version = "1.98"
publish = false
[workspace.lints.rust]
unsafe_code = "deny"                 # lib.rs forbids it; tests/no_alloc.rs allows it locally
[workspace.lints.clippy]
pedantic = { level = "warn", priority = -1 }
[profile.dev]
opt-level = 1                        # property tests run fast; debug assertions and overflow checks stay on
[profile.dev.package."*"]
opt-level = 3

# crates/phalanx-core/Cargo.toml (dev-dependencies)
proptest  = { version = "1.11", default-features = false, features = ["std", "bit-set"] }        # no fork/timeout: no subprocesses
criterion = { version = "0.8",  default-features = false, features = ["cargo_bench_support"] }   # no rayon/plotters: single-threaded
[[bench]]
name = "engine"
harness = false

# rustfmt.toml:  style_edition = "2024", max_width = 100, use_small_heuristics = "Max"
# clippy.toml:   allow-unwrap-in-tests = true, allow-expect-in-tests = true
```

`lib.rs` carries the core-only rules. `unsafe_code` is not `forbid` at workspace level, because workspace lints also apply to integration tests and the allocator test needs a scoped allow.

```rust
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::float_arithmetic, clippy::unwrap_used, clippy::expect_used, clippy::panic,
        clippy::todo, clippy::unimplemented, clippy::unreachable)]
```

**Commands:**

```sh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain none
. "$HOME/.cargo/env"
rustup toolchain install                  # in the repo: reads rust-toolchain.toml
brew install cargo-llvm-cov
tools/check.sh                            # fmt --check, clippy -D warnings, test, wasm32 build
nice -n 19 cargo llvm-cov -p phalanx-core --fail-under-lines 95 --summary-only
nice -n 19 cargo bench -p phalanx-core --bench engine
tools/refgen/run.sh && git diff --stat tests/reference    # rare; the output is checked in
```

In CI, `CARGO_BUILD_JOBS` and `RUST_TEST_THREADS` are raised through the environment, and the benchmark smoke run is `cargo test -p phalanx-core --benches`.

**Process:**
- One commit per green slice on branch `m1-core`.
- Red step for each slice: add the public signatures with stub bodies that compile but return wrong values (an empty iterator, `Err(WrongPhase)`), never `todo!()`. Watch the assertions fail, then implement.
- Never run the generator and cargo at the same time.

## 2. Data layout

**Bounds.** These make "cannot overflow" and "bounded memory" true by construction.

| Quantity | Maximum within the validated ranges | Representation |
|---|---|---|
| Tiles | 217 (radius 8: 3R²+3R+1) | `Tile(u8)`, private field; tile-indexed tables have **256 entries**, so any u8 index is in bounds |
| Pieces per side | 16 (radius 8, start row 1: row length 2R−d+1) | `List<Piece, 16>` |
| Legal actions | 16 × 13 = 208 | lazy iterator, nothing stored |
| Strikers, strikes, removed pieces | 32 | `List<_, 32>` |
| Two-option strikers per side | 16 | `Assignment` holds up to 16 picks |
| Damage per strike | 9 + 3 − 0 = 12; raw damage −8..=12 | u8 result; raw damage computed in i16 |
| Damage per defender per combat | 6 neighbours × 12 = 72 | u8 |
| Health, points | 20 | u8 |
| Turn | 2 × 200 = 400 | u16 |
| Absolute action index | 217 × 42 − 1 = 9,113 | u16 |

**Value types:**
- `Dir(u8)` and `Facing(u8)` have private fields; constructors reduce modulo 6. `Facing` has named constants N through NW.
- `Slot` has six variants: Right, RearRight, RearLeft, Left, FrontLeft, FrontRight. `Group` is Front, Side or Rear.
- `Side` is Athens or Sparta.
- `Kind` has the single variant `Hoplite`, so it takes zero bytes. Adding a kind adds a `match` arm in the movement table and a stats row; combat, turn and scoring code don't change.
- `Piece { tile, facing, health, kind }` is 3 bytes.

**State** (about 106 bytes; Copy, Eq and Hash are derived):

```rust
pub struct State { armies: [List<Piece, 16>; 2], points: [u8; 2], turn: u16, phase: Phase }
pub enum Phase { Move, Combat, Over(Outcome) }
pub struct Outcome { pub winner: Option<Side>, pub reason: Reason }    // None = draw
pub enum Reason { Centre, Annihilation, RoundLimit, Time, Resignation }  // the core never produces Time or Resignation
```

- Each army is always sorted by tile index, and `List` equality ignores unused slots. So the derived `==` is exactly equality of canonical PPN strings, with no custom code.
- Occupancy lookups binary-search the sorted armies: at most 2 × 4 comparisons, and no auxiliary grid.
- The side to act is derived from turn parity (Athens plays odd turns), which also holds in phases C and E.
- **Piece identifiers live in the session** (approved). The spec says they are "never used by the rules". Keeping them in `State` would break derived equality, because parsing assigns ids in canonical order while play preserves them. The session keeps a tile-to-id map updated from each `Action` and the report's removed tiles.

**Ruleset:**
- `Params { radius, pieces_per_side, start_row, hoplite: KindStats { attack, armor, max_health }, wall_bonus, points_to_win, round_limit }`, whose `Default` is v1.
- `Ruleset { params, board }` is about 2 KB, built once and passed by reference.
- `Board` holds 256-entry coordinate and neighbour tables plus a 17×17 axial-to-tile table.
- Engine operations are methods on `Ruleset`, because it owns the tables every operation needs. That keeps `State` a plain value with no lifetime and no reference counting.

**Other value types:**
- `Action`: `enum Action { Turn { tile, facing }, Step { from, dir, facing } }`, 4 bytes, public fields.
- `Assignment`: a list of up to 16 `Pick { striker, target }`, sorted by striker, with unique strikers.
- `Strikers`: a list of up to 32 `Striker { side, tile, options }`. `Options` is `One(Tile)` or `Two { left, right }`, where left is front-left (bit 0 in spec 10.2).
- `CombatReport { strikes, removed, scored: Option<Side>, outcome: Option<Outcome> }`, where each `Strike` is attacker, defender, group and damage, in canonical attacker-tile order.
- `Preview { certain: [Strike], possible: [{ attacker, left: Strike, right: Strike }], ranges: [{ defender, min, max }] }`.

All of these are Copy fixed-capacity values, so none of them can own heap memory.

**Errors** (each implements Display and `std::error::Error`):
- `RulesetError`: one variant per parameter, carrying the rejected value.
- `ActionError`: WrongPhase, NoPiece, IllegalStep, IllegalFacing.
- `AssignmentError`: WrongPhase, Duplicate(tile), TooMany, Missing{side, striker}, Unexpected{side, striker}, BadTarget{side, striker, target}.
- `ParseError { at: byte offset, kind }`, and `RecordError { line, kind }`.

## 3. Public API and the phase machine

| Spec 6.3 | Design |
|---|---|
| `Ruleset::default()`, `Ruleset::new(params)` | same; `Display` and `FromStr` give the id: `phalanx-v1`, otherwise `phalanx-custom:radius=5,pieces=7,row=4,attack=3,armor=2,health=4,wall=1,points=5,rounds=60` |
| `State::initial(&Ruleset)` | `rules.initial()` |
| `legal_actions(&State)` | `rules.legal_actions(&s) -> impl Iterator<Item = Action>`, in increasing absolute index; empty unless phase M |
| `strikers(&State)` | `rules.strikers(&s) -> Strikers`, a pure query on the current board; it is the pending combat in phase C |
| `apply_action` | `rules.apply_action(&s, a) -> Result<State, ActionError>` |
| `resolve_combat` | `rules.resolve_combat(&s, &athens, &sparta) -> Result<(State, CombatReport), AssignmentError>` |
| `preview(&State, Action)` | `rules.preview(&s, a) -> Result<Preview, ActionError>` (approved): an illegal action returns an error, never a panic |
| Notation | `trait Notation { fn write(&self, rules, out) -> fmt::Result; fn parse(rules, text) -> Result<Self, ParseError> }`, implemented for Tile, Facing, Action, `(Side, Assignment)` and State (PPN). Called as `rules.show(&x)` (a Display adapter) and `rules.parse::<T>(text)`. `Record` has its own `parse` and `Display`, because it carries its own ruleset tag. |
| Symmetry | `Sym { rot: 0..6, mirror: bool }` with `Sym::ALL` (12) and `Sym::ROT180`. `trait Symmetric { fn map(&self, g: Sym, board: &Board) -> Self }` for Tile, Dir, Facing, Action, Assignment, State, Strikers, CombatReport, Preview |
| Action indices | `Action::index()`, `Action::from_index(&Board, u16) -> Option<Action>` (dense over `tile_count × 42`), `Action::perspective_index(&Board, Side)` |

The two traits are not speculative: they have 5 and 9 implementors in milestone 1, and they make the round-trip and equivariance properties one generic helper each. Every `Symmetric` implementation returns canonical form (re-sorted), so equivariance checks are plain `==`.

**Phase machine:**

```
initial ──► M(turn 1, Athens)
M ──apply_action──► C (same turn and side; the board after the action)
C ──resolve_combat──►
    1. validate: phase C; each side's picks equal its two-option strikers exactly
       (merge-walk over two sorted lists), and each target is one of the options
    2. strikes from the pre-damage board (walls judged on that board), in canonical attacker order
    3. apply all damage at once; remove pieces with health ≤ damage
    4. turn::finish:
       annihilation?  ─► E (this turn; draw if both sides are empty)
       turn == 2×limit ─► E round-limit (points, then pieces, then draw)
       otherwise turn+1 (the side flips with parity) ─► scoring moment for the new side:
           holds the centre? points+1 (report.scored) ─► reaches the target? E centre (turn n+1) : M
E: terminal. legal_actions is empty; apply_action and resolve_combat return WrongPhase.
```

"No scoring after turn 120" falls out of the ordering: the round-limit check returns before the next turn starts. The initial state can never score, because the start row is at least distance 1 from the centre.

## 4. Test-first slices (22)

Each slice follows the same shape: write the fixture tests and laws first and watch them fail, implement until green, then run `tools/check.sh`.

From S4 onward, every slice that introduces a value type also adds its `Symmetric` implementation and its 12-way equivariance property in the same red step. Test positions are written as PPN.

**S0: Toolchain and skeleton.** No behaviour. Create the files from section 1, install the toolchain, and get `tools/check.sh` and CI green on an empty documented lib.

**S1: Reference-data generator and data** (details in section 5).
- Red: the generator's self-checks and pinned facts, including the literal first row of game a1 and the start position's 78 actions.
- Green: `refgen.js`, `run.sh`, and the two checked-in files. This slice doesn't depend on Rust, so it runs early and surfaces simulator surprises early.

**S2: Hex algebra** (`hex.rs`).
- Red: `Facing::N` maps direction 4 to FrontLeft, 5 to FrontRight, 0 to Right, 3 to Left, 1 to RearRight and 2 to RearLeft. `Facing::S.dir_of(FrontLeft) == Dir(1)`. `Dir(4).step_facings() == [N, NE, SW, NW]` and `Dir(5)` gives `[N, NE, SE, NW]` (these are 3.9's g6 and h6 lists). Codes `N NE SE S SW NW` map to 0..5; reject `""`, `n`, `E`, `NNE`.
- Laws, over all 36 facing/direction pairs:
  - rotation invariance: `slot_of(f+1, k+1) == slot_of(f, k)`;
  - `dir_of ∘ slot_of == id`;
  - `step_facings(k) == { f : opposite(k) ∉ front_dirs(f) }` (the spec's own definition);
  - the facing a piece already had is always legal after a step.
- Green: const tables; wrap arithmetic as `(a + 6 - b) % 6`, never `%` on negative numbers.

**S3: Board** (`board.rs`).
- Red, radius 4: indices a1=0, e1=4, a2=5, f2=10, a5=26, e5=30 at (0,0), i5=34, e9=56, i9=60. `neighbours(e5) = [f5, e4, d4, d5, e6, f6]`; `neighbours(a1) = [b1, –, –, –, a2, b2]`.
- Red, other radii: tile counts 19, 61, 217 for radius 2, 4, 8. At radius 8 the centre is i9 and (8,−8) is q17. Parse rejects `j1`, `e0`, `e10`, `E5`, `e05`.
- Laws, exhaustive over radii 2..=8: `neighbour(neighbour(t, k), k+3) == t`; the name round trip holds for every tile; indices follow rank ascending, then file ascending.

**S4: Symmetry on geometry** (`symmetry.rs`).
- Red: rot(e4)=d4, rot(f5)=e4, mirror(a2)=f2, mirror(e5)=e5, ROT180(d8)=f2. Directions: rot gives k+1, mirror gives 3−k. Facings: mirror gives −f, fixing N and S and swapping NE with NW. Slots: rotations fix them; mirrors map j to 3−j (front-left with front-right, left with right).
- Laws, exhaustive: the 12 are distinct, closed under composition and invertible; rot⁶ = id, mirror² = id, mirror∘rot = rot⁻¹∘mirror; each map is a permutation of the tiles; `neighbour(g·t, g·k) == g·neighbour(t, k)`; `g·(f.dir_of(j)) == (g·f).dir_of(g·j)`.

**S5: Ruleset.**
- Red: the default is (4, 6, 3, 3/2/4, 1, 5, 60) and prints `phalanx-v1`. Rejected values: radius 1 and 9, pieces 7 at radius 4 / row 3 (the row holds 6), row 5 at radius 4, attack 0 and 10, armor 9, health 0 and 21, wall 4, points 0 and 21, rounds 0 and 201. Boundary values are accepted. The custom id string round-trips; the long form written with default values is rejected as NotCanonical.
- Law: the id round-trips for every valid parameter set.

**S6: State, initial position, PPN printing,** plus `List` and `Symmetric` for State.
- Red: `show(initial)` equals the spec 3.4 string exactly.
  - Radius 5, 7 pieces, row 4: `A M 1 0-0 AHa2N4 AHb2N4 AHc2N4 AHd2N4 AHe2N4 AHf2N4 AHg2N4 SHe10S4 SHf10S4 SHg10S4 SHh10S4 SHi10S4 SHj10S4 SHk10S4`.
  - Placement when N is smaller than the row (the simulator's centred rule): N=4 gives Athens b2–e2 and Sparta e8–h8; N=5 gives a2–e2 and e8–i8.
  - The mirror maps the start onto itself. ROT180 maps Athens' (tile, facing) set onto Sparta's.

**S7: PPN parsing.** Strict: only canonical text is accepted (approved).
- Red round-trip goldens: the 3.4 and 3.9 positions; `A E 11 5-0 AHe5N4 SHi9S4 = A centre`; `A E 7 0-0 = D annihilation` (no pieces); `S E 120 4-4 AHe5N4 SHh8S4 SHi9S4 = S round-limit`.
- Red error table (exact kind and byte offset):

  | Input | Error |
  |---|---|
  | `X M 1 …` | Expected("side") at 0 |
  | `A Q 1 …` | Expected("phase") at 2 |
  | turn 0 or 121 | OutOfRange |
  | `S M 1 …` | Inconsistent (side does not match turn parity) |
  | the same tile twice | Duplicate |
  | `AHb2N4 AHa2N4`, or Sparta listed first | NotCanonical |
  | health 0 or 5 | OutOfRange |
  | `AX…` | Expected("kind") |
  | `AHj2N4` | UnknownTile |
  | 7 Athenian pieces | TooMany |
  | `A M 5 5-0 …` | Inconsistent (target reached outside phase E) |
  | `A E 11 4-0 … = A centre` | Inconsistent |
  | an empty army outside phase E | Inconsistent |
  | double space, trailing space, `N04` | rejected |

- Laws: `parse(show(s)) == s` for arbitrary valid states under arbitrary rulesets; any string that parses prints back byte-identically; a fuzz test (arbitrary strings, grammar-alphabet strings, and mutations of valid PPN) never panics.
- Test support that lands here: `pos()`, `arb_ruleset()`, and `arb_position()`, which builds PPN from structured randomness so `State` fields stay private.

**S8: Actions: notation and indices,** plus `Symmetric` for Action.
- Red: `g5-g6:NW` ↔ `Step{g5, 4, NW}`; `g5:NE` ↔ `Turn`. Errors: `g5-g7:N` NotAdjacent, `g5-g6` Expected(":"), `j5:N` UnknownTile.
- Red indices: a2:NE = 211, a2-a3:N = 240, a2-b3:NW = 251, f2-g3:NW = 461, e5:S = 1263; 2561 decodes; `from_index(2562)` is None. Sparta's `d8-d7:S` has perspective index 450, the absolute index of `f2-f3:N`.
- Laws, exhaustive at every radius: `from_index(i).index() == i`; show and parse round-trip for all representable actions.

**S9: Legal actions,** plus the first acceptance test and the zero-allocation guard.
- Red, start position: exactly 78 actions. The first 13 are `a2:NE a2:SE a2:S a2:SW a2:NW a2-a3:N a2-a3:NE a2-a3:SW a2-a3:NW a2-b3:N a2-b3:NE a2-b3:SE a2-b3:NW` (indices 211–215, 240, 241, 244–248, 251), and the last is `f2-g3:NW`.
- Red, 3.9 position: 66 actions (b3 9, f3 13, c4 13, d4 9, e4 9, g5 13). g5's list is exactly spec 3.9's, in index order.
- Red, board edge: `A M 1 0-0 AHa5N4 SHi5S4` gives exactly `a5:NE a5:SE a5:S a5:SW a5:NW a5-b6:N a5-b6:NE a5-b6:SE a5-b6:NW`. In phases C and E the list is empty.
- Acceptance: `reference_legal_action_sets_match` over `positions.tsv`.
- Laws: indices strictly increase; phase M with at least one piece always has an action; equivariance holds as sets.
- `tests/no_alloc.rs` starts here. A naive `collect::<Vec<_>>()` fails it, which is what drives the lazy-iterator design.
- Green: a const 6×13 table of (slot, facing) candidates per facing, in ascending index order. Emptiness checks binary-search the armies.

**S10: `apply_action`.**
- Red: start + `c2-c3:N` gives `A C 1 0-0 AHa2N4 AHb2N4 AHd2N4 AHe2N4 AHf2N4 AHc3N4 SHd8S4 … SHi8S4` (the moved piece is re-sorted). Start + `a2:NE` gives `…AHa2NE4…`.
- Red errors:

  | Case | Error |
  |---|---|
  | applied in phase C | WrongPhase |
  | `a3-a4:N` (empty tile) | NoPiece |
  | `d8-d7:S` on Athens' turn | NoPiece |
  | `b3-c4:N` in 3.9 (occupied) | IllegalStep |
  | `a2-a1:S` (backward) | IllegalStep |
  | off-board step built from an index | IllegalStep |
  | `c2-c3:S` | IllegalFacing |
  | `a2:N` (same facing) | IllegalFacing |

- Laws: for random states and every index, `apply_action` succeeds exactly when the action is legal. Equivariance holds, comparing error kinds only.
- Green: reuse the S9 table, so there is one source of truth for legality. Use `sort_unstable`, because stable sort may allocate.

**S11: Damage formula** (a pure function).
- Red, the v1 table: front 0/1, side 1/2, rear 2/3.
- Red, edge cases: attack 1 against armor 8 gives front 0, side 1, rear 1. Against armor 0 the rear armor is `max(0, −1) = 0`, so attack 3 does 3. Attack 9 with wall 3 against armor 0 from the rear does 12.
- Laws: front ≥ 0; side and rear ≥ 1; front ≤ side ≤ rear.

**S12: Strikers and strike geometry.** One Sparta attacker against `AHe5N4`, as `S C 8 0-0 AHe5N4 …`:

| Attacker | Result |
|---|---|
| `SHf5NW4` | side 1 |
| `SHe4N4` | rear 2 |
| `SHd4NE4` | rear 2 |
| `SHd5SE4` | side 1 |
| `SHe6S4` | front 0 |
| `SHf6SW4` | front 0 |
| `SHe4N4 SHf4N4` (wall) | rear 3 |
| `SHf5NW4 SHg6NW4` (wall) | side 2 |
| `SHe6S4 SHf6S4` | front 1 each; e5 has two options at 0 each |
| `SHd4N4 SHe4N4 SHf4N4` | e4 still does 3: the wall counts once |

- Also red:
  - 3.9 after `g5-g6:NW`: Athens has d4 One(e5), e4 One(e5), g6 Two{f6 side 1, g7 front 0}; Sparta has e5 Two{e4, d4}, g7 One(g6).
  - After `g5-g6:SW`, g7 hits g6's side for 1.
  - The trap `c4-c5:N`: c6 and d6 each hit c5's front for 1; c5 has two options at 0 each.
  - No bonus from a partner with a different facing, a partner on a front tile, or a same-facing enemy.
- Law: equivariance, where a mirror swaps `left` and `right`.

**S13: Assignments** (5.4 notation), plus `Symmetric`.
- Red: `A: g6>f6` parses. `S: e5>e4 c6>c5` is canonical, because canonical tile order runs by rank first and e5 (rank 5) comes before c6 (rank 6). Its reverse is NotCanonical. (Corrected on 2026-09-26: the first version had this backwards.) `A: g6>f6 g6>g7` is Duplicate. `A:` alone is Expected("striker"), and `A: g6f6` is Expected(">").
- An empty assignment is expressed by leaving it out of the container: an empty TSV column or no bracket in a record.

**S14: `resolve_combat`,** plus `Symmetric` for the report.
- Red, 3.9 `g5-g6:NW` with A `g6>f6` and S `e5>e4`: the state is `S M 24 1-2 AHb3N4 AHf3N4 AHc4N4 AHd4N3 AHe4N4 AHg6NW4 SHc6S4 SHd6S4 SHf6S3 SHg7S4 SHe8S3`. The report strikes are `d4>e5 F1, e4>e5 F1, e5>e4 F0, g6>f6 S1, g7>g6 F0`, and removed is `[e5]`.
- Red, simultaneity: `A C 7 0-0 AHd4N1 AHe4N1 SHd5S1 SHe5S1` with A `d4>d5` and S `e5>e4`. The report strikes are `d4>d5 F1, e4>e5 F1, d5>d4 F1, e5>e4 F1`, and all four pieces are removed. This shows both that removed pieces still strike and that walls are judged before damage. This slice asserts the report only; S15 asserts the resulting state.
- Red errors in 3.9: missing A gives Missing{A, g6}; naming d4 gives Unexpected{A, d4}; naming e5 gives Unexpected{A, e5}; `g6>e5` gives BadTarget; resolving in phase M gives WrongPhase.
- Law: equivariance of the state and the report under random valid assignments.

**S15: Turn sequencing.** C-phase inputs with empty assignments unless stated:

| Input | Assignments | Result |
|---|---|---|
| `S C 10 3-0 AHe5N4 SHi9S4` | – | `A M 11 4-0 …`, scored Athens |
| `S C 10 4-0 AHe5N4 SHi9S4` | – | `A E 11 5-0 AHe5N4 SHi9S4 = A centre` |
| `S C 10 4-0 AHe5S4 SHe6N4` | – | `A M 11 4-0 …` (contested, no point) |
| `A C 9 0-0 AHe5N4 SHi9S4` | – | `S M 10 0-0 …` (the side that just moved never scores) |
| the double-annihilation board | S `e5>d4` | `A E 7 0-0 AHe4N1 = A annihilation` |
| the double-annihilation board | S `e5>e4` | `A E 7 0-0 = D annihilation` |
| `S C 120 0-0 AHe5N1 SHe6S4 SHf6S4` | A `e5>e6` | `S E 120 0-0 SHe6S4 SHf6S4 = S annihilation` (annihilation beats the round limit) |
| `S C 120 4-4 AHe5N4 SHh8S4 SHi9S4` | – | `… = S round-limit` (no scoring after 120; pieces break the tie) |
| `S C 120 2-1 AHa2N4 SHh8S4 SHi9S4` | – | `= A round-limit` |
| `S C 120 1-1 AHa2N4 SHi9S4` | – | `= D round-limit` |

- Also red: with round limit 1, start → `a2:NE` → resolve → `i8:SW` → resolve gives `S E 2 … SHi8SW4 = D round-limit`. Phase E is terminal.
- The random-play driver in `support/rng.rs` lands here.

**S16: Reference replay, the end-to-end proof** (section 5). Replay all games, check both profiles and at least 200 games, and check equivariance on every reference transition under all 12 transforms.

**S17: Preview,** plus `Symmetric`.
- Red, 3.9 `g5-g6:NW`:
  - certain: `d4>e5 F1, e4>e5 F1, g7>g6 F0`;
  - possible: e5 {e4 F0 | d4 F0} and g6 {f6 S1 | g7 F0};
  - ranges: d4 0–0, e4 0–0, e5 2–2, f6 0–1, g6 0–0, g7 0–0. These are exactly the spec 11.2 badges.
- Red, quiet move `f3:NE`: certain d4>e5 1 and e4>e5 1; e5 has two options at 0; ranges d4 0–0, e4 0–0, e5 2–2. An illegal action returns the same error as `apply_action`.
- Law: across every combination of assignments, realized damage lies within [min, max], and both bounds are reached.

**S18: Invariants, termination and fuzzing.**
- Random games under arbitrary rulesets, including the extremes: radius 8, 16 pieces, attack 9, wall 3, armor 0, health 20, 200 rounds. These run in the dev profile, so overflow checks are on.
- Checked on every transition: tiles unique and on the board; 0 < health ≤ max; points never decrease and never exceed the target; each resolve adds exactly 1 to the turn and alternates the side; every game ends within `2 × round_limit` resolves.
- Random call sequences with garbage input (any index, random tile pairs, wrong phases, tiles from a radius-8 board used with radius-4 rules) never panic.

**S19: Records** (5.6).
- Red goldens:
  - (a) the standard start with `1. c2-c3:N`, `2. g8-g7:S`, `3. c3-c4:N`, `4. g7-g6:S`, and `[Result "*"]`;
  - (b) a `[Position]` record from the 3.9 position: `23. g5-g6:NW [A: g6>f6] [S: e5>e4]`;
  - (c) Position `S M 10 4-0 AHe5N4 SHi9S4`, then `10. i9:SW`, with Result `A` and Reason `centre`.
- `{clk}` comments are not written in v1 (approved), and the parser rejects them.
- Red errors, each with a line number: illegal move, missing assignment, Result that doesn't match the replay, turns after the game ended, tags out of order or unknown, non-consecutive turn numbers.
- Laws: a random game written as a record, printed and parsed back is unchanged; a fuzz test never panics.
- API: `Record::parse`, `Display`, and `Record::new` plus `push`. `push` validates by applying the turn, which is what the session needs in milestone 2.
- **As built (2026-09-26).** Settled while implementing, within the notation design the owner delegated:
  - Tag order: Game, Ruleset, Date, Athens, Sparta, Clock, Result, Reason (only when Result is not `*`), then Position (section 8). The text ends with a newline and has no blank lines.
  - Date, Athens, Sparta and Clock are labels the core does not interpret; the session gives them meaning. A label may hold any text except a double quote, a backslash or a control character.
  - A bare last turn (a choice owed, none recorded) is valid in two cases. With Result `*`, it is a record copied while the picks are still secret. With reason `time` or `resignation`, the game ended mid-turn.
  - API: `Record::new(rules, labels, position)`; `push(action, picks)`, where a combat whose owed picks are all absent stays pending; `assign(picks)` to complete it; `finish(outcome)` for time and resignation; `Record::parse`; and `Display`. Parse errors carry their line: `RecordError { line, kind }`.

**S20: Benchmarks** (section 6).

**S21: Coverage, docs, acceptance.**
- Coverage floor: `cargo llvm-cov` at 95% or more; the coverage gate goes into CI here.
- Doctests for 3.4, `g5-g6:NW`, `A: g6>f6` and a record.
- Finalize the README, and tick off the spec section 12 checklist.

**Update for spec v1.2 (2026-09-26): side steps.** Hoplites may also step into either side tile, never a rear tile, with the same facing rule. The movement-dependent fixtures changed:
- S9 on the 3.9 position: 98 actions (b3 17, f3 21, c4 17, d4 9, e4 13, g5 21). g5's list is the 5 turns, then h5 (N NE SE S), f5 (N S SW NW), g6 (N NE SW NW) and h6 (N NE SE NW).
- S9 at the board edge: `a5-b5` (N NE SE S) joins the list.
- S10: `g5-h5:SE` is a legal side step; `g5-h5:NW` is IllegalFacing.
- Unchanged: the start's 78 actions, because no side step is possible there.

The reference data were regenerated under side steps: 250 games, 15,341 turns, 1,945 positions, and no game reached the round limit.

## 5. The reference-data generator and the replay

**Format: tab-separated notation text, not JSON** (approved; this amends spec 6.1).
- It needs no JSON parser.
- The files double as notation tests: about 13.7k PPN strings, 13.7k actions and 1.1k assignments get parsed and round-tripped.
- The Rust test compares printed engine output against expected strings, so there is no parsing on the checking side.
- It's diffable and about 40% the size of JSON.

**`games.tsv`**: 13,661 rows, about 1.7 MB. Columns: `game ⇥ turn ⇥ legal ⇥ action ⇥ athens ⇥ sparta ⇥ strikes ⇥ after`. Each row starts from the previous row's `after`; a game's first row starts from `rules.initial()`. Real rows from the dry run, with `⇥` marking a tab:

```
a1⇥1⇥78⇥c2-d3:NE⇥⇥⇥⇥S M 2 0-0 AHa2N4 AHb2N4 AHd2N4 AHe2N4 AHf2N4 AHd3NE4 SHd8S4 SHe8S4 SHf8S4 SHg8S4 SHh8S4 SHi8S4
a7⇥37⇥36⇥d3-d4:N⇥A: e4>f5⇥S: e5>d4⇥d4>e5:F1 e4>f5:F1 e5>d4:F0 f5>e4:F0⇥S M 38 1-2 AHb2N4 AHc2N4 AHd4N4 AHe4N1 SHe5S3 SHd7NE4 SHe8S4 SHf8S4
a1⇥32⇥18⇥d7:S⇥⇥⇥⇥A E 33 5-0 AHa2N4 AHb2N4 AHd4NW4 AHe5N3 AHf5N4 AHh5NE4 SHd7S4 SHd8S4 = A centre
a2⇥66⇥13⇥e5:S⇥⇥⇥e5>e4:R2⇥S E 66 1-0 SHe5S3 = S annihilation
```

- The strike format `att>def:<F|S|R><damage>` exists only in test data, in canonical attacker order. The test prints it, so it needs no parser. It pins `CombatReport`, including 0-damage strikes that the positions alone wouldn't reveal.
- Phase-E fields: annihilation uses the mover's turn; a centre win uses turn n+1 and the scoring side.

**`positions.tsv`**: about 1,700 rows, about 1.0 MB. Columns: `game ⇥ turn ⇥ PPN ⇥ all legal actions in increasing absolute index`.
- It samples turns 1, 8, 15, and so on, deduplicated by PPN.
- The stride must be odd: a stride of 10 would only pick Athens-to-act positions, and every game's turn 1 is the same start position.
- The `legal` count column in `games.tsv` covers all 13,661 positions.

**Generator** (`tools/refgen/refgen.js`, run by `run.sh`):

```sh
cd spec/explorations/q20-sim
nice -n 19 "$JSC" "$ROOT/tools/refgen/refgen.js" -- games     "$SHA_SIM" "$SHA_CORE" > "$TMP/games.tsv"
nice -n 19 "$JSC" "$ROOT/tools/refgen/refgen.js" -- positions "$SHA_SIM" "$SHA_CORE" > "$TMP/positions.tsv"
mv "$TMP/games.tsv" "$TMP/positions.tsv" "$ROOT/tests/reference/"
```

- `set -eu` plus jsc's exit code 3 means a failed self-check never overwrites the checked-in data. The two runs are sequential: one process, about 10 s each.
- The script sets `PHALANX_RULES = { ladder: 'symmetric', sidesCanBlock: false, noGang: true }`, then `load('sim.js')`, then runs everything inside `(function (args) { … })(arguments)` to avoid the collision with sim.js's top-level names.
- Config: `{ Rb: 4, N: 6, row: 3, st: {A: 3, R: 2, H: 4}, variant: 'atk', temp: 1.5, win: 'center', maxRounds: 60, moveRule: 'forward', rotateRule: 'any', center: {target: 5, timing: 'hold', contested: true, zone: 'tile'}, record: true }`, with aggr 0 for game ids `c<seed>` and 0.6 for `a<seed>`.
- Seeds count up from 1; `playGame(cfg, seed, 'you')`, so Athens always moves first. Games with `plies >= 120` are skipped and listed in the header, until 125 games are kept per profile.
- The `#` header records the simulator files' sha256 hashes, the rules, the config, the seed ranges, the skipped seeds, and the column names.
- It prints tile names from its own table, built in rank-then-file order.

**Deriving each side's choices from the recorded strikes.** For each frame:
- For each recorded strike `[att, def, dmg]`, look up the attacker in `frame.moved` (the board after the action, before damage).
- Call the simulator's own `PhalanxCore.frontEnemies(att, at)`. If both front tiles hold enemies, the attacker had a real choice, so `tile(att)>tile(def)` goes into that side's assignment.
- Sort each side's picks by striker tile index, and write `A: …` or `S: …`, or leave the column empty.
- The strike group comes from the simulator's own `hitSide`, reduced to F, S or R.

**Generator self-checks** (throw on failure):
1. `moved` equals `pre` with the move applied, and the move is in `Sim.legalMoves(pre)`.
2. Every piece with an enemy in front strikes exactly once, nothing else strikes, and each defender is one of its striker's options.
3. `post` equals `moved` minus the summed damage, with pieces at health ≤ 0 removed.
4. Points never decrease and rise by at most 1 per turn.
5. Every game has fewer than 120 turns and ends with centre, annihilation or mutual annihilation.
6. Pinned facts: e5 = 30; the start position's 78 actions equal the S9 golden; a1's first row equals the literal above.

**Rust side** (`tests/core/reference.rs`):
- The data is loaded with `include_str!("../../../../tests/reference/games.tsv")` (relative to `tests/core/`), so there is no runtime I/O and cargo rebuilds when the file changes.
- For each row, the test:
  - asserts exactly 8 columns and a matching turn;
  - checks `legal_actions(&s).count() == legal`;
  - parses the action and both assignments and checks they round-trip;
  - applies the action and resolves combat;
  - checks the printed strikes against the `strikes` column and `show(next)` against `after`;
  - checks that `after` round-trips.
- The next row starts from `parse(after)`, so one discrepancy is reported once instead of cascading.
- Failures are collected, and the first 20 are printed with game, turn, column, expected and actual.
- It also asserts at least 200 games, both profiles present, consecutive turns, and phase E at every game's end, so truncated data fails.

**Triage rule.** If replay disagrees with the simulator, reduce it to one turn and work it out by hand against the spec. The spec wins. If the simulator is wrong, exclude the game in the generator with a written reason. Never bend the engine to match the simulator.

## 6. Benchmarks, no-panic fuzzing, zero allocation

**`benches/engine.rs`:**
- `random_plies`: 10,000 plies per iteration using a local SplitMix64. Each ply is: count the legal actions, take the nth, apply it, then resolve with random left/right picks; restart when a game ends. Reported with `Throughput::Elements(10_000)`, so criterion prints plies per second.
- Micro benchmarks: legal actions at the start, `resolve_combat` on 3.9, preview on 3.9, and a PPN print/parse round trip.
- Run as `nice -n 19 cargo bench -p phalanx-core --bench engine`. Record the date, commit, M2, macOS 26.5.2, 1.98.1, the command, and the median with its confidence interval in `BENCHMARKS.md`.
- Expect several million plies per second. Under `nice`, macOS may schedule the run on efficiency cores, so the record states the conditions.

**No-panic fuzzing** uses proptest, not cargo-fuzz, which needs nightly:
- the PPN, action, assignment, ruleset-id and record parsers, fed arbitrary strings, grammar-alphabet strings, and mutations of valid strings;
- random API call sequences with invalid input, as in S18.

Supporting design:
- Tile tables have 256 entries.
- Private-field newtypes.
- Every `Display` implementation is total: `to_string()` panics if Display returns an error, so a tile that belongs to another ruleset prints as `?`, which never parses.
- The lints deny unwrap, expect, panic and unreachable.

**Zero allocation** (`tests/no_alloc.rs`, a separate binary):
- A thread-local counting wrapper around `System`, marked `#[allow(unsafe_code)]` with a SAFETY note. This is test-only unsafe code; the library still forbids it.
- It asserts 0 allocations across 10,000 random plies covering legal actions, apply, strikers, preview and resolve.

## 7. Risks and mitigations

1. **Simulator/spec mismatch.** Both known differences at the round limit are removed by excluding limit games. The generator's self-checks catch recording inconsistencies, and the triage rule decides new cases.
2. **Symmetry subtleties.**
   - A mirror swaps front-left with front-right: `Options` order, preview order, and the assignment bits in milestone 4.
   - Every canonical list must be re-sorted after a transform.
   - Error payloads name the "first offending tile", which depends on order, so equivariance compares error kinds only.
   - The core's only side-relative element is the perspective index (ROT180).
   - The milestone 3 AI's "prefer front-left" tie-break is symmetric between the sides under the 180° rotation, but not under a board mirror. Its tests must not claim otherwise.
3. **Notation errors invisible to replay.** A consistent notation bug that happens to be a board symmetry, such as flipped ranks together with flipped facings, would pass the replay because the rules are equivariant. Hand-computed goldens pin the absolute orientation: 3.4, 3.9, e5 = 30, a2 = 5.
4. **Overflow.** The bounds table in section 2, raw damage computed in i16, and extreme-ruleset fuzzing in the dev profile with overflow checks on.
5. **Load limit.** `jobs = 2`, `RUST_TEST_THREADS = 2`, `nice -n 19` on every heavy command, proptest's fork feature off, criterion's rayon off, coverage only at milestone gates, and generator and cargo never run together.
6. **Hidden allocations and panics in std.** Stable `sort` may allocate (use `sort_unstable`), `%` on negative numbers, and `Display` returning an error. The counting allocator and the fuzz tests enforce these.
7. **Data churn and determinism.** The output is checked in with provenance hashes, and CI never runs jsc. JavaScriptCore's `Math.exp` may vary between macOS versions and could change the AI's games; that doesn't affect the replay's validity.
8. **Coverage versus defensive branches.** Keep defensive code minimal; the `?` printing path gets its own test.

## 8. Resolved spec gaps (approved with the plan)

- **Leaner than the spec:**
  - piece identifiers live in the session;
  - JSON becomes tab-separated notation;
  - `Kind` is a single-variant enum, not a trait;
  - no bitboards.
- **Deferred to milestone 4:** the 2,562-index and assignment-bit permutation tables are derived on demand then. Milestone 1 provides the transforms and the absolute and perspective indices.
- **Pieces fewer than the row:** the simulator's centred placement.
- **Tile names for radius R:** files a onward (2R+1 letters), ranks 1..2R+1, with rank = R+1−r.
- **API:** canonical-only parsing; `preview` returns `Result`; `strikers` is a query on the current board, valid in any phase.
- **Orderings:** the report and preview are in canonical attacker and defender order.
- **Records:**
  - omit the Reason tag when Result is `*`;
  - put the Position tag last, and require its position to be phase M;
  - no clock comments in v1.
- **PPN validation in phase E:** a centre win means the winner has the target points, it is the winner's turn, and the winner holds the centre.
- **Ruleset id format:** as in section 3.
