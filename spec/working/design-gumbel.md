# Gumbel search for Achilles: policy improvement by planning with Gumbel

Status: **built and gated, 2026-10-03, with varied openings beside it (section 9); the first run awaits the owner's go.** The owner asked for this after the Sparta policy collapse of night-2 (step 1,058 to 1,690): "let's implement the gumbel", then "You can do the full implementation, writing test and the whole suite. We just won't build or run any thing now.", then "You can run everything up until the retrain.", and for the openings "build this all in a 'knoblike' fashion". Every slice of sections 7 and 9 is written and passes the gate (`tools/check.sh`: 540 Rust tests, 126 Python tests, clippy, the WebAssembly build); seven one-line mutations of the Gumbel code (7.2) and eight of the openings code (9.6) were each killed by the tests. The method is Danihelka, Guez, Schrittwieser and Silver, "Policy improvement by planning with Gumbel", ICLR 2022; its Gumbel MuZero constants are the defaults here.

## 0. Decisions

### The owner's calls

| # | Call | The owner's words |
|---|---|---|
| G1 | **Gumbel replaces PUCT-with-noise in Achilles' self-play search,** as the fix for the Sparta collapse. | "let's implement the gumbel" (2026-10-03) |
| G2 | **The candidates and the scale are tunable hyperparameters,** not constants: knobs with defaults, like every other setting. | "For the candidates and scale, these should be tunable hyperparameters." |
| G3 | **Varied openings are built beside Gumbel, every part a knob** (section 9): prior-sampled first turns in self-play, a book of balanced openings for self-play and the ladder, and the chunk's count of distinct openings. | "Do you think there is sense in also exploring different opening moves in addition to this?" then "Yes, I like this, build this all in a 'knoblike' fashion." (2026-10-03) |
| G4 | *Pending:* the remaining open calls in 0.3. | |

### My calls

| # | Call | Why |
|---|---|---|
| M1 | **Scope: the root rule applies where one player chooses, moves and one-sided picks.** Blind picks keep regret matching+. Diogenes' search is untouched: his settings never select the new rules, so his pins stand. | The collapse is in the move targets; the pick head was flat for other reasons. |
| M2 | **The interior rule is the paper's deterministic one,** `argmax π′(a) − N(a)/(1 + ΣN)`, as a knob (`gumbel_interior`, on). PUCT inside stays available. | The paper uses both together; the interior rule needs no exploration constant and makes each node's visits track its improved policy, which gives the root cleaner values. |
| M3 | **k = 16 candidates; σ(q) = (c_visit + max_b N(b)) · c_scale · (q + 1)/2 with c_visit = 50 and c_scale = 1.** Values are mapped from [−1, 1] to [0, 1] so the constants mean what they mean in the paper. **All three are tunable hyperparameters** (the owner, 2026-10-03): run knobs `selfplay.gumbel_k`, `gumbel_c_visit` and `gumbel_c_scale`, stored with every run and overridable per run, `--set selfplay.gumbel_k=32`. | The paper's defaults, which it found robust across Go, chess and Atari, are only the starting point. c_scale is the first knob to turn if the targets come out too sharp (1.2). |
| M4 | **Completed Q with v_mix,** the paper's: an unvisited option counts as `v_mix = (v̂ + ΣN · Σ_{visited} p(a) q̂(a) / Σ_{visited} p(a)) / (1 + ΣN)`, where v̂ is the network's value of the vertex's own position to the chooser. The vertex keeps v̂ for it. | Unvisited moves must enter the target somewhere; v_mix neither rewards nor punishes them. |
| M5 | **The lesson is the improved policy π′ = softmax(ℓ + σ(completedQ)) over every legal option, stored beside the visits.** Records go to format version 2 with two new lesson tags; version 1 files still read. The store's move and pick targets take π′ where a lesson has it. | The Gumbel draws decide which moves are searched and which is played, never the target: that is the whole point. The visits stay for the viewer and the checks. |
| M6 | **Under Gumbel, Dirichlet noise and the first-play value are not used, and `sample_turns` is ignored.** The played move is the Gumbel argmax every turn; `check()` refuses noise with Gumbel on. | The Gumbel draws are the exploration, and the argmax already varies with them. Two exploration schemes at once would muddle the comparison. |
| M7 | **Evaluation (the ladder, later the browser) uses the same rule without Gumbel noise:** the k most likely options, sequential halving, then `argmax ℓ + σ(q̂)`. A knob (`gumbel_noise`), on in self-play, off in evaluation. | A deterministic evaluation, as the ladder has had. Whether noise-free top-k misses good moves the prior underrates is an open question (1.6); the knob lets us measure it. |
| M8 | **Logits are ln(prior) with priors floored at 1e-12.** | The evaluator hands the search normalised priors, not logits; the softmax is shift-invariant, so ln(prior) serves. |
| M9 | **A new run starts from night-2's network** through a new `run --from <run>` option: the network and its average copied, the optimizer fresh, the window empty. | Athens' knowledge is worth keeping; night-2's games carry the degenerate Sparta targets and should not be in the window. A clean fresh run is the alternative (0.3). |
| M10 | **Each chunk logs the mean entropy of the targets and of the priors, per side.** | The collapse was invisible in the loss curves and visible in exactly these numbers; the night should show them as it goes. |

### Open calls for the owner

1. ~~k, c_visit, c_scale as constants~~ Decided: knobs (G2). Their defaults for the first run: 16, 50 and 1, unless the owner names others.
2. The interior rule on (M2).
3. Evaluation without Gumbel noise (M7).
4. Start from night-2's network (M9) or from scratch; and the run's name.
5. Whether the acceptance in 6 is the right bar.
6. The first night's openings (9.5): Gumbel alone, so that its effect is measured on its own, or Gumbel with varied openings from the start.

## 1. The mechanism

Notation at a vertex where one player chooses among n options: p(a) the prior (the network's, normalised), ℓ(a) = ln p(a), N(a) the visits of a's child, ΣN their sum, q̂(a) the child's mean value to the chooser (as `Weighed.value`), v̂ the network's value of the vertex's position to the chooser.

### 1.1 Gumbel-top-k at the root

Draw g(a) = −ln(−ln u), u uniform in (0, 1) from the game's generator, for every option. The k candidates are the top k of g(a) + ℓ(a); this is a sample of k options without replacement from softmax(ℓ) = p. The draws are made once and kept for the whole search.

### 1.2 Sequential halving

With n simulations and m = min(k, options) candidates: ⌈log₂ m⌉ phases. In each phase every remaining candidate receives ⌊budget left / (phases left · |remaining|)⌋ simulations, at least one while the budget lasts, each simulation going through that candidate's child and then down by the interior rule; then the top ⌈|remaining| / 2⌉ by g(a) + ℓ(a) + σ(q̂(a)) remain. The last phase divides what is left, and the finalist gets the simulations its rounding leaves over, so the budget is spent exactly. With m = 1 every simulation goes through the one candidate. At n = 800 and m = 16: four phases of 12, 25, 51 and 102 simulations a candidate, 192 + 200 + 204 + 204 = 800. At n = 100 and m = 16: 1, 3, 7 and 16, 100 in all.

### 1.3 The move played

The remaining candidate after the last phase, which is `argmax g(a) + ℓ(a) + σ(q̂(a))` over the finalists. Because σ is monotone, the expected value of this choice is at least the expected value of a draw from p: a policy improvement in expectation, for any n.

### 1.4 The target

completedQ(a) = q̂(a) where N(a) > 0, else v_mix (M4). The lesson is π′(a) = softmax(ℓ(a) + σ(completedQ(a))) over all n options. Two consequences:
- if completedQ is the same for every option, π′ = p: the policy cannot drift toward the noise or toward uniform;
- σ grows with max_b N(b), so a small but real gap between well-visited finalists becomes a large logit gap, and the policy learns from it.

Worked example for the tests (3 options, p = (0.5, 0.3, 0.2), max_b N(b) = 10, c_visit = 50, c_scale = 1, so σ(q) = 30 (q + 1)):
- q̂ = (0.2, 0.2, 0.2): σ adds 36 to each, π′ = (0.5, 0.3, 0.2) exactly;
- q̂ = (0.4, 0.2, 0.2): σ = (42, 36, 36), ℓ + σ = (41.307, 34.796, 34.391), π′ = (0.99753, 0.00148, 0.00099) to five places.

### 1.5 The interior rule

At an interior vertex where one player chooses: π′ as in 1.4 with that vertex's own numbers, then a* = argmax π′(a) − N(a) / (1 + ΣN). It never needs a random draw or an exploration constant. Where both players pick blind, regret matching+ is unchanged.

### 1.6 Open question: evaluation without noise

Without the Gumbel draws, the k candidates are the k most likely options. A good move the prior rates below the top k is never searched. With 800 simulations and k = 16 that risk is real at about 150 legal moves. The knob in M7 lets a ladder run compare both.

## 2. phalanx-search

- **`Settings` gains `root: RootRule` and `interior: InteriorRule`.** `RootRule::Puct` and `InteriorRule::Puct` are the current behaviour and the defaults, so Diogenes', Achilles v0.0's and night-1/2's searches and pins are unchanged. `RootRule::Gumbel { k, c_visit, c_scale, noise }` and `InteriorRule::Gumbel` are the new rules.
- **The vertex keeps the network's value of its position** (`net_value`) for v_mix.
- **The root under Gumbel:** after consulting the evaluator, `run` draws g(a) (or zeros without noise), picks the candidates and runs the schedule of 1.2, each simulation forced through its candidate's child at the first step and free below. The budget is spent exactly: `simulations()` reports it as now.
- **New readers:** `target(out)` writes π′ over the root's options; `best()` returns the finalist under Gumbel; `weigh()` fills `score` with g + ℓ + σ(q̂) for candidates and ℓ + σ(completedQ) for the rest, and `bonus` with σ, so the walk-through page can show them.
- **The interior rule** replaces `choose` at Move and Pick vertices when `interior` is Gumbel; `first_play` is unused there.
- **Root noise with a Gumbel root is an error** (`SearchError::Noise`): the two exploration schemes do not mix.

## 3. phalanx-learn

- **Lessons:** `Lesson::Improved(Vec<(Action, u32, f32)>)`, each legal action with its visits and its π′, and `Lesson::PickImproved { side, visits, target }`. The records' format version becomes 2, with tags 3 and 4; `read_header` accepts 1 and 2. `Lesson::Move`, `Pick` and `Blind` are unchanged, so every file written so far still reads.
- **The store:** `move_targets` and the pick marginals come from π′ for the new lessons and from visits for the old; one window can hold both.
- **Self-play:** `SelfPlayConfig.gumbel: Option<Gumbel { k, c_visit, c_scale, interior, noise }>`. With it set, moves and one-sided picks are searched with the Gumbel root, the played option is `best()`, the lesson is the improved one; `sample_turns` is ignored and `check()` refuses noise. Quick searches use the same rule and k.
- **Chunk summaries** add, per side, the mean entropy of the kept targets and of the kept searches' priors, which the Python loop writes into `metrics.jsonl` (M10).
- **The ladder** takes the same `gumbel` settings with `noise: false` for Achilles' searches.

## 4. phalanx-py and phalanx_train

- Knobs: `selfplay.gumbel` (off), `gumbel_k` 16, `gumbel_c_visit` 50, `gumbel_c_scale` 1.0, `gumbel_interior` on, `gumbel_noise` on; the ladder passes `gumbel_noise = false`. `config.check()` refuses `gumbel` with `noise`.
- The fake engine in the Python tests grows the same arguments and the new summary fields.
- `run --from RUN` (M9): the new run's trainer loads RUN's checkpoint's `model` and `average` weights, keeps a fresh optimizer and an empty store, and `run.json` records `from`.
- A preset `gumbel`: the baseline with `gumbel` on, `noise` off.

## 5. Tests, test-first

- **phalanx-search units** (`gumbel.rs`): Gumbel draws from known uniforms (g = −ln(−ln u): 0 at e⁻¹, −1 at e⁻ᵉ, 1 at e^(−1/e)) and a seeded mean near Euler's constant; top-k with ties to the lower index; the plans (800 and 16: 12, 25, 51, 102; 100 and 16: 1, 3, 7, 16; 101 leaves one; 3 and 3; m = 1); σ and π′ on the worked example of 1.4; flat completed values give the prior to 1e-12; the improvement inequality on 2,000 seeded cases (E_{π′} q ≥ E_p q); v_mix on a hand example (0.28); the lagging option on a hand example. **Integration** (`tests/gumbel.rs`): a hand trace on MINIMAX without noise, k = 2 and 4 simulations (visits 0, 2, 2; the finalist C; the target 0.00366, 0.00249, 0.99385); the budget spent exactly from 1 to 800 simulations; determinism, one seed one tree; a flat toy's target equal to its prior with noise on; MINIMAX, MOVE_THEN_JOINT and Nim still solved under both interior rules; noise under a Gumbel root, a Gumbel root without priors, and bad constants refused; `weigh`'s scores; Diogenes' pins unchanged.
- **phalanx-learn:** records v2 round trip and v1 still reading (the pinned file); store targets from an improved lesson, hand-computed; a self-play game with a stub evaluator keeps improved lessons whose targets sum to 1 and refuses noise with Gumbel; the chunk summary's entropies on a hand case.
- **Python:** config knobs and `check()`; the fake engine; `run --from`; the end-to-end test with Gumbel on.
- **Not unit-testable, covered otherwise:** that the collapse does not recur. That is the acceptance in 6.

## 6. Acceptance

A run from night-2's network with Gumbel on, for a night, measured as the collapse was measured ([`tools/viewer`'s `search_stats.py`, and the per-chunk entropies of M10): over the run, Sparta's mean prior entropy does not rise while Athens' falls; by the end, each side's effective number of prior moves is within a factor of two of the other's; and the ladder at 100k and 1M is no worse than step 1,646's 1-1 at each. If Sparta's prior stays flat while the run's values stay saturated, the next step is varied openings, not more training.

## 7. Slices

S1 phalanx-search: the rules, the schedule, the target, the toys. S2 records v2 and the store. S3 self-play, the summaries, phalanx-py and the Python knobs. S4 the ladder. S5 `run --from` and the metrics. S6 the design doc's results, README, BENCHMARKS. Each slice red, then green, then the gate; the gate and the build wait for the owner's word while the machine is in use.

## 7.1 What is built (2026-10-03)

- **phalanx-search:** `src/gumbel.rs` (the rules' constants `Gumbel` with `PAPER`, `RootRule`, `InteriorRule`, and the arithmetic: `gumbel`, `top_k`, `halving_plan`, `softmax_in_place`, `improved`, `v_mix`, `lagging`, each with unit tests); `src/search.rs` (`Settings.root`, `.interior`, `.gumbel`; `SearchError::Rule`; the vertex's `net_value`; the Gumbel root with forced first steps and the candidates' ranking; the interior rule; `target`, `candidates`, `best` and `value` under the finalist; `weigh` with the rules' scores); `tests/gumbel.rs`. Diogenes' settings and pins are untouched: `Settings::default()` is PUCT at the root and below.
- **phalanx-learn:** records version 2 with `Lesson::Improved` and `Lesson::PickImproved` (tags 3 and 4; `READABLE` is 1 and 2); the store's targets from them; `GameRecord::sharpness` and `entropy`; self-play's `gumbel()`, the finalist played, the improved lessons, `check()`'s refusals; the ladder test with the Gumbel settings. Tests in `tests/record.rs`, `tests/store.rs`, `tests/selfplay.rs`, `tests/ladder.rs`.
- **phalanx-py:** `SelfPlay` and `Ladder` take `gumbel`, `gumbel_k`, `gumbel_c_visit`, `gumbel_c_scale`, `gumbel_interior` and `gumbel_noise`; `summaries` adds each side's `sharpness`.
- **phalanx_train:** the six knobs with `check()`, `engine_kwargs` and `ladder_kwargs`; the `gumbel` preset; the chunk line's `lessons_*`, `target_entropy_*`, `visit_entropy_*` and `top_target_*`; `Session.adopt` and `run --from RUN`; the fake engine's figures; tests in `test_config.py`, `test_selfplay.py`, `test_run.py` and `test_engine.py`.
- **tools/viewer:** the replay converter reads the new lessons and writes a search's `target`; the annotators check the store's targets against it.
- **Varied openings (section 9, later the same day):** `crates/phalanx-learn/src/book.rs` (`random_opening`, `position_after`, `awaits_move`, `diogenes_value`, `notation`); self-play's `Opening` and `Book` with `opened()`, the book's start and the varied moves in `play()`, and `check()`'s refusals; `LadderConfig.book` with one arena per opening and `LadderError::Book`; the bindings' `random_openings` and `diogenes_values`, the `book` and opening kwargs, and the summaries' `opening`; `phalanx_train/book.py` with `train book`, the registry's `books/`, the knobs, the session's book, the chunk line's `openings`. Found on the way: a share of 0 still drew a random number and so changed the game (the draw now comes only above 0); two clippy findings in the new code (`single_match_else`, `map_unwrap_or`) and a refusals test whose array of configs was too large for the stack, now iterating the bad books and openings instead; the viewer's replay crate had been reformatted wholesale by `cargo fmt`, undone so that its diff is the new lessons alone.
- **The first compile:** the search crate compiled and passed first time. Fixed on the way to the gate: a test's local named like the `store()` helper it then called; a tolerance of 1e-9 on a probability the records keep as `f32`; identifiers in doc comments without backticks (clippy's `doc_markdown`); a compound assertion that reduced to a weaker check (`overly_complex_bool_expr`), now three exact ones; an `iter_mut()` loop; the bindings crate's formatting; five compound Python assertions (PT018).

## 7.2 Mutation check (2026-10-03)

Each mutation applied alone, the tests run, the file restored byte for byte:

| Mutation | Killed by |
|---|---|
| σ ignores the (q + 1)/2 mapping | the σ unit test, the worked example, the hand trace |
| the improved policy forgets σ | the worked example, the hand trace, the toys, the one-sided pick, the interior rule's weigh |
| the last halving phase keeps one simulation back | the plans' unit test, the hand trace |
| candidates ranked worst first | the hand trace, the toys, the one-sided pick |
| v_mix is the network's value alone | the v_mix unit test, the hand trace |
| the store ignores the improved target | the store's improved-lesson test |
| self-play ignores the finalist | the sampling-turns invariance test |

## 8. Later

- A knob to drop the side flag from the inputs (`global::ATHENS`), to test whether sharing the two sides' policies helps the weaker one.
- Gumbel at blind picks, with the network's pick hunches.
- KataGo's policy-target pruning as a cheaper alternative, if Gumbel's targets prove too sharp.

## 9. Varied openings (G3, built 2026-10-03)

Why: under Gumbel the move played is the finalist, deterministic given the draws, and every game starts from the same position, so a run can replay a few openings for a night; night-2's games opened almost alike. Diversity has to come from somewhere, and the ladder's pairs from the one start measure one line twice. Three knobs, each off or on by itself, nothing hand-coded about which openings are good (the owner, 2026-09-29: no prescriptive play rules on Achilles).

### 9.1 Prior-sampled openings in self-play

`SelfPlayConfig.opening: Option<Opening { turns, temperature, share }>`. In `share` of the games, every move up to turn `turns` is drawn from the network's prior raised to 1/`temperature`, with no search and no lesson: a varied start that the network itself finds plausible, and nothing is learned from it. Picks are searched as ever. Knobs `selfplay.opening_turns` (0, off), `opening_temperature` (1.5), `opening_share` (0.5). A high temperature approaches a uniform draw; 1 draws the prior as it is.

### 9.2 An opening book

`SelfPlayConfig.book: Option<Book { openings, share }>`: `share` of the games start after one of `openings`, drawn uniformly, each a sequence of decisions from the ruleset's start. The decisions are played first and kept in the record, so a game from the book still replays from the start and the format does not change; the lessons begin after the opening. The ladder takes the same book (`LadderConfig.book`): each rung plays `pairs` pairs from each opening, opening i seeded with `seed + i`, and an opening that ends the game or that the rules refuse stops the ladder before it starts (`LadderError::Book`). Knobs `selfplay.book` (a name, empty for none), `selfplay.book_share` (0.5), `ladder.book`.

A book is made by `train book --name NAME [--run RUN] [--count 300] [--plies 6] [--diogenes 30000] [--window 0.2]` and kept at `$PHALANX_HOME/books/NAME.json`: `count` random openings of `plies` legal decisions each (`random_opening`, uniform over the legal actions, uniform picks, stopping where the game ends), of which the book keeps those that await a move and that both judges call balanced, Diogenes v0.1 at `diogenes` simulations and, with `--run`, the run's network before any search, each within `window` of 0 to Athens. Both values are stored with each opening, and the book its settings, so a book is reproducible from its file. Two judges because neither is trusted alone: Diogenes is blind to what Achilles knows, and the network is the thing under test.

### 9.3 The chunk's openings

Each game's summary carries `opening`, its first four decisions as the notation writes them, and the chunk's line in `metrics.jsonl` carries `openings`, the count of distinct ones: the night shows whether the games vary before anyone looks at them.

### 9.4 Tests

`crates/phalanx-learn/tests/book.rs`: random openings legal, seeded and as long as asked, stopping where the game ends; a position following its decisions or naming the one refused; Diogenes valuing a position, a finished one at its payoff; the notation of an opening, with a pinned string holding a pick (`[A:|S: e3>d3]`). `tests/selfplay.rs`: varied openings draw the first turns without lessons, the same game without the knob, a hot temperature varying more; a book opening starts the game and the record keeps it; a share of 0 draws no random numbers; the refusals. `tests/ladder.rs`: a book gives every rung a pair from each opening, and an opening that ends the game or breaks the rules stops it. `test_engine.py`: `random_openings`, `diogenes_values` on Rust threads, a book in `SelfPlay` and `Ladder`, the refusals, and the end-to-end run making a book from a run, climbing the ladder from it and training with it. `test_book.py`: the kept openings on the fake engine, hand-computed, with and without a network. `test_config.py`, `test_selfplay.py`, `test_registry.py`, `test_run.py`: the knobs, the kwargs, the books' files, the chunk's count.

### 9.5 The first night

My recommendation: Gumbel alone the first night, with `openings` in the chunk lines watched, so that the collapse's cure is measured without a second change; the openings the second night, or sooner if the chunk lines show the games repeating. The owner may prefer both at once (open call 6).

### 9.6 Mutation check (2026-10-03)

Each mutation applied alone, the tests run, the file restored byte for byte (`cmp`):

| Mutation | Killed by |
|---|---|
| `random_opening` always takes the first legal action | the seeds-differ check and the pinned notation (`tests/book.rs`); the ladder's book test |
| `position_after` swallows a refused decision | the refused decision's number (`tests/book.rs`); the ladder's `Book(1)` |
| the notation writes Sparta's picks before Athens' | the pinned string `[A:\|S: e3>d3]` |
| the record forgets the book's decisions | `a_book_opening_starts_the_game_and_the_record_keeps_it` |
| `opened()` ignores the temperature | the hot temperature's extra variety in `varied_openings_draw_the_first_turns_from_the_prior_without_lessons` |
| the ladder ignores its book | the four games a rung in `a_book_gives_every_rung_a_pair_from_each_opening` |
| varied openings never happen | the same self-play test, against the plain game |
| the bindings swap the sides of a pick | `test_a_book_opening_may_hold_a_pick`: the game from the book breaks (`Broken`) instead of playing |

The fake engine's openings repeat on purpose (the first two games alike), so that the chunk line's `openings` is pinned as a count of distinct openings, not of games.
