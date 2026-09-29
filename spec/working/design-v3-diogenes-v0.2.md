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
| M5 | **Whether a pick vertex remembers the filter's answers is decided by measurement:** v0.2's search time against v0.1's at the same budget, on positions with a combat pending. | The filter resolves up to every option's combat, and inside the tree the search asks it on every visit after the first tries. A cache changes no result, only the speed. |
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
- Moves ignore free damage, by D3. Result-indifference in moves stays: once every line gives the same result, as near the round limit, any move looks as good as another.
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
  - `Move` never calls it. Whether a vertex remembers the answers waits for slice 4's measurement (M5).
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
5. Python: `phalanx-v3` as the default for new runs, and the binding's defaults.

## 4. Acceptance

- The gates pass. The v2 fixtures (`demo.tsv` and the reference games' geometry checks) and v0.1's pins pass unchanged.
- T119: v0.2 takes the damage.
- **v0.2 against v0.1, under v3:** 20 pairs at 3,000 simulations, from seed 1. v0.2 should score at least even, since the filter can't make a pick worse.
- **Then, the owner's call:** the standoff test again, Diogenes v0.2 against himself at 2,000,000 simulations under v3, at 120 or 300 turns.
