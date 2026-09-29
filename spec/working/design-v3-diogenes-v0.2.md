# Rules v3 and Diogenes v0.2

Two changes the owner decided on 2026-09-29, after five games of Diogenes against himself at 2,000,000 simulations. Every game was drawn at the round limit after a 92-turn standoff. The only damage came in the last four turns, and at turn 119 Athens' e5 struck e6 for 0 when f6 would have taken 1.

- **Rules v3:** depth comes only from supporters that face exactly the same way.
- **Diogenes v0.2:** a last-line filter that never leaves free damage on the table at a pick.

The spec (`spec/phalanx-v1.md`) remains the source of truth. This document holds the design, the fixtures and the test-first slices. Claude writes all of it, test-first. The owner signs off on this document and on the acceptance result before the pull request.

`T119` is game 3's position at turn 119 of the 2M self-play, after Athens' `d4-e5:N`, with the combat pending. Athens' e5 has e6 and f6 in front. f5 strikes f6 either way.

## 0. Decisions

| # | Decision | The owner's words |
|---|---|---|
| V1 | **Depth only from supporters with exactly the same facing.** A friend in one of a hoplite's rear tiles supports it only if it faces the same way. | "the damage bonus is ONLY from hoplites behind the one that have the exact same DIRECTION as the others, not in the same general direction. Only those that go NORTH get bonuses from NORTH behind them." |
| V2 | **A new ruleset, `phalanx-v3`, the default.** `phalanx-v2` stays exactly as it is, so every game recorded so far still replays: night-1's 1,408, the matches and the Diogenes games. | Chose "New id, phalanx-v3" over changing phalanx-v2 in place. |
| D1 | **Diogenes v0.2 takes free damage at picks.** If exactly one of a side's assignments deals damage or kills, every other deals none, and he would play one of those others, he plays the damaging one instead. In every other case nothing changes. | "As a hard rule, free damage on the table … and the other options does no damage or kill should always be selected." Then: "it is a final filter, changing nothing under the other conditions." "This is a scenario where it is always the same result and better to do damage." And: "this only triggers when no damage or kills take place in other configurations on the final filter." |
| D2 | **Inside the search, at every pick it settles,** as the last step, after regret matching or PUCT has chosen. The filter never touches mixes, values or priors. Toothless options are still tried once and stay in the table, but aren't refined. | "add it into the search, but only as the same last line filter, not before any evaluations or biasing." Chose "Every pick it settles". |
| D3 | **No effect on moves.** | "This has NO effect on moves." |
| D4 | **It is Diogenes v0.2.** v0.1 stays exactly as he is. | "This is diogenes v0.2." |
| D5 | **Not on Achilles.** | "Definitely not on achilles as his network outputs picks for which target, he'll learn better options on his own I'm sure, I don't want to be prescriptive about the neural net." |

**My calls, for sign-off:**

| # | Call | Why |
|---|---|---|
| M1 | **v3's test is simply "a friend in a rear tile with the same facing".** The second rank applies the same test, so a whole file faces one way. | A same-facing friend in either rear tile always has the hoplite in a front tile: from the rear-right tile, direction f+1, the hoplite lies at f+4, its front-left; from the rear-left, at f+5, its front-right. So "has it in front" adds nothing once the facings match. v2 also let the rear-right supporter face one corner anticlockwise and the rear-left one corner clockwise. Those are the cases v3 drops, as `formation.rs`'s tests "turned in" and "turned away" show. |
| M2 | **The rule is a ruleset parameter, `support`: `front` (v2) or `same` (v3).** The ids are `phalanx-v3` for the default and `phalanx-v2` for v2's default. A custom id with v3's rule ends in `,support=same`; one without the key has v2's rule. | Every custom id written so far, such as the 300-turn test's `…,rounds=150`, keeps its meaning. v2 stays one parameter away for experiments. |
| M3 | **"Toothless" means the assignment deals no damage to any enemy.** A kill implies damage. The filter acts only when exactly one assignment is not toothless, and the one chosen is toothless; the replacement is then that single damaging assignment. With two or more damaging assignments it stays out, even when the one chosen is toothless. | The owner's correction to my first version, which ranked several damaging assignments. Assignments are judged whole, since strikes on one defender add up (T119: e5 and f5 together on f6 do 1; split, both do 0). With one damaging assignment, no ordering or tie-break is needed, and the filter is symmetric between the sides by construction. A side's damage to the enemy depends only on its own picks, so each side is filtered on its own, even at a blind pick. |
| M4 | **The seam is a `Game` method whose default changes nothing,** `filter_pick(state, player, option) -> option`. (Named so because the search already has a `settle`, for a network's priors.) phalanx-ai's `Phalanx` implements it only when built with the filter. | The search calls it at the two points where it settles a pick inside the tree: a one-sided pick after PUCT's choice, and a blind pick after the regret-matching draw, for each side. Each option's first try is its own, unfiltered. Diogenes v0.2 also calls it at his own pick, after `best()` or after the purified draw. A move never calls it, and neither does a network's choice where one side picks. Achilles' game is built without the filter, so D5 holds by construction, not by a flag he could inherit. |
| M5 | **A pick vertex remembers the filter's answers,** one per option of each side that chooses there, asked the first time the search's rule chooses that option. Decided by measurement, below. | The filter resolves up to every option's combat, and inside the tree the search asks it on every visit after the first tries. A vertex's position never changes, so neither does the answer. A cache changes no result, only the speed. |
| M6 | **Arena names:** `diogenes` stays v0.1; v0.2 is `diogenes:v=0.2`, combining with `sims=` and `c=`. Records carry the name. | v0.1's name, games and results stay his (D4). |
| M7 | **Python:** new runs default to `phalanx-v3`. Night-1 keeps `phalanx-v2`, from its own config. | Achilles v0.1 was trained under v2. Where he plays next, and night-2's rules, are separate calls. |
| M8 | **Fixtures:** | |
| | - The rules demo page, `v2-breadth-depth.html`, stays as v2's page, and its parity test (`demo.tsv`) is pinned to `phalanx-v2`. | It is v2's rules code. |
| | - The four browser games (`browser-games.tsv`) are regenerated under v3. | The browser plays v3. |
| | - Spec 3.9's numbers are unchanged under v3, since every supporter there already faces its hoplite's way. A test pins that. | |
| M9 | **Spec revision 3.0:** rules v3 and Diogenes v0.2. It changes section 3.3 (depth), section 4 (the parameter and the ids), the glossary's "Support", and section 6.8 (a paragraph on v0.2). | Rules v2 was revision 2.0. |

**Known limits of v0.2,** named so that nobody mistakes them for choices:
- The filter replaces a toothless pick only when exactly one assignment deals damage. Where two or more deal damage, v0.2 plays as v0.1 did, and the search decides, even if it chose a toothless one.
- Inside the tree, a pick where both sides choose still passes up its table's value under regret matching's average mixes, and those may weigh a toothless option's single try. Only the walk is filtered (D2). A pick where one side chooses passes up the mean of its visits, almost all of which go through the filtered option.
- An assignment is judged whole (M3). So where a strike deals damage whatever the side picks, every assignment deals damage, and the filter stays out.
- Moves ignore free damage, by D3. The filter never replaces a move, but v0.2's moves can still differ from v0.1's, because the values his search passes up from the picks below reflect it (D2). Result-indifference in moves stays: once every line gives the same result, as near the round limit, any move looks as good as another.
- Diogenes' moves are still deterministic, so v0.2 games from one start differ only where both sides pick blind.

## 1. Rules v3: phalanx-core

- **`ruleset.rs`:**
  - `Params` gains `support: SupportRule { Front, Same }`. The default is `Same`, and `Params::v2()` gives v2's defaults.
  - `Display` and `FromStr` follow M2. `NotCanonical` still refuses any other spelling of an id.
- **`formation.rs`, `supporters()`:** under `Same`, a friend in a rear tile supports only if `o.facing == p.facing`; under `Front`, today's test stays. `supports()`, `bonus()` and `supporter_count()` all go through it, so the chips, the network's inputs and combat follow at once.
- **Tests first:**
  - **Ids:** `phalanx-v3` displays and parses as the default, and `phalanx-v2` parses to `Front`. Custom ids with and without `support=same` round-trip, and old custom ids keep `Front`.
  - **Supports under v3:** `AHe4NW4` behind `AHe5N4` no longer supports ("turned in" under v2). The start's supports are unchanged. The second rank needs the same facing too.
  - **Bonuses and combat under v3:** the start's bonuses are unchanged. `depth_adds_to_a_strike` keeps its v2 numbers under v2 and gets v3 numbers, since f7, turned in, drops out.
  - **Spec 3.9 under v3:** unchanged.
  - **The symmetry laws** hold under v3 for all 12 symmetries.
  - **phalanx-learn:** the depth features under v3 at a position with a turned-in supporter.

## 2. Diogenes v0.2: phalanx-search, then phalanx-ai

- **phalanx-search:**
  - `Game::filter_pick` with its default (M4).
  - In `step`, a one-sided pick maps PUCT's chosen option through `filter_pick` and goes into that option's child, which exists once every option has been tried. A blind pick maps each side's drawn pick, then finds or creates the child.
  - `Move` never calls it. A vertex remembers the answers (M5, slice 5).
- **Toy tests:**
  - A new toy where option 1 dominates option 0, with a `filter_pick` mapping 0 to 1: the child for 0 gets exactly its one first visit, and every later visit goes to 1.
  - The same toy without the filter searches exactly as before.
  - A blind-pick toy filters each side on its own.
  - Moves never reach `filter_pick`.
- **phalanx-ai:**
  - `Phalanx::with_free_damage(rules)` implements `filter_pick` by M3.
  - `Diogenes::v0_2(rules, seed, settings)` searches that game and filters his own pick.
  - The arena parses `diogenes:v=0.2` (M6).
- **Tests:**
  - **The filter on hand-built combats:**
    - a toothless choice is replaced by the only damaging assignment;
    - a damaging choice is kept, even when another would deal more;
    - with two damaging assignments and a toothless choice, the filter stays out;
    - an assignment that kills counts as damaging;
    - mirrored positions give mirrored picks.
  - **T119:** v0.2 plays `A: e5>f6` at any seed.
  - **v0.1 unchanged:** every existing Diogenes test and pin passes as it is, and v0.1's picks at a fixed set of positions match their outputs from before the change, bit for bit.

## 3. Slices

Each slice is test-first and ends with the gate (`tools/check.sh`). The finished tree is split into gated commits in a separate worktree, then fast-forwarded.

1. The `support` parameter and the ids, with v3 still off. Every test passes unchanged.
2. v3's support rule and the default switched to `phalanx-v3`, with the fixtures pinned or regenerated (M8), spec revision 3.0, and the browser's end-to-end tests.
3. The search's `filter_pick` seam, with the toys.
4. Diogenes v0.2, the filter and the arena name.
5. The search remembers the filter's answers (M5), after slice 4's measurement.
6. Python: `phalanx-v3` as the default for new runs, and the binding's defaults.

## 4. The filter's cost (M5)

v0.1's search against v0.2's at 200,000 simulations, the same seed, under rules v3, each timed in both orders. The positions are 16 from game 3 of the 2M self-play: the start, the standoff, and the contact of its last turns. A wrapper counted the filter's calls.

| Positions | v0.1 | v0.2 | Filter calls a search | Time inside the filter |
|---|---|---|---|---|
| The start and turn 10: no contact within the search's reach | 0.98 s, 0.61 s | 0.97 s, 0.58 s | 1,217 and 3,707 | 0.001–0.002 s |
| The standoff, turns 30–115: contact at the edge of the tree | 0.54–0.76 s | 0.48–0.68 s (turn 60: 1.53 s) | 8,053–70,109 (turn 60: 854,629) | 0.005–0.04 s (turn 60: 0.39 s) |
| Contact, turns 116–120, the moves | 0.06–0.43 s | 0.26–0.70 s, 1.4× to 4.3× | 372,060–727,554 | 0.21–0.44 s |
| Contact, the picks at turns 119 and 120 | 0.092 s, 0.017 s | 0.55 s, 0.24 s, 6× and 14× | 774,446 and 399,992 | 0.48 s and 0.23 s |
| All 16 | 7.84 s | 10.41 s, +33% | | |

Where contact is in reach, the search asks the filter about four times a simulation, and the time inside it dominates. Its answer at a vertex never changes, so the search remembers it (M5).

**With the cache** (slice 5), the same run:
- **v0.2's search:**
  - The filter is asked at most 8,264 times a search, and the time inside it is at most 0.005 s.
  - Over the 16 positions, v0.2 takes 8.34 s and v0.1 8.39 s.
  - The differences left at single positions come from the different trees the two search, not from the filter.
- **v0.1 pays for the cache too,** since his game's filter is the identity. Against slice 4, v0.1 alone at the best of four alternating runs per position:
  - 7.76 s against 7.71 s, +0.7%. Most positions are within 2%.
  - The last turn's pick costs +2 ms, where every simulation is a lookup and a finished game.
  - This holds because the vertex keeps the table's start as a `u32`, which fits its padding. As a `usize` it made every vertex 8 bytes bigger, 232 against 224, and cost him 5%, up to 13% at a position.

## 5. Acceptance

- The gates pass. The v2 fixtures (`demo.tsv` and the reference games' geometry checks) and v0.1's pins pass unchanged.
- T119: v0.2 takes the damage.
- **v0.2 against v0.1, under v3:** 20 pairs at 3,000 simulations, from seed 1. v0.2 should score at least even, since the filter can't make a pick worse.
- **Then, the owner's call:** the standoff test again, Diogenes v0.2 against himself at 2,000,000 simulations under v3, at 120 or 300 turns.

**Results (2026-09-29):**
- **The gates:**
  - Every slice's gate passed: `tools/check.sh` exited 0, with 494 tests at the end.
  - The Python gate passed with 102 tests, and the browser's end-to-end tests passed too.
  - v2's fixtures and v0.1's pins are unchanged.
- **T119:** v0.2 plays e5>f6 at seeds 1–6, under rules v2 and v3.
- **v0.2 against v0.1, as designed:** 20 wins and 20 losses, a score of 0.500.
  - Sparta won all 40 games, 39 of them on the centre.
  - There are only 4 distinct games, because Diogenes' moves are deterministic. 38 of the 40 are two 47-turn games, move for move, whichever version played which side.
  - So the test is met, but it says little.
- **Added, to break the replay:** from 100 openings of 6 random plies, one pair each, 200 games.
  - v0.2 won 108 and lost 92: a score of 0.540, ± 0.069 at 95%. As Athens he went 48–52, as Sparta 60–40.
  - In 90 openings the side decided both games. In the 10 where one version won both, it was v0.2 nine times: a sign test gives p ≈ 0.02, two-sided.
  - v0.2 is at least as strong as v0.1, and more likely a little stronger.
- **Side balance under v3,** flagged for the owner's call: from the real start at 3,000 simulations Sparta won all 40 games. Under v2 in September, Diogenes' self-play from the start gave Sparta 86 of 100. From the random openings, Athens won 88 of 200.
