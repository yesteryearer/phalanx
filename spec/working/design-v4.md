# Rules v4: armor per direction

One change the owner decided on 2026-09-29, while reading game 5 of Diogenes v0.2 against himself under rules v3 (`spec/explorations/diogenes-v0.2-under-v3.html`). At turn 32, Athens' e5, facing N with 1 health, was struck by e6 and f6 on its front and by d5 on its left side, and took 3. Under rules v3, the side strike made the side's armor, 0, apply to all three strikes, so e5's front blocked nothing.

The spec (`spec/phalanx-v1.md`) remains the source of truth. This document holds the design, the fixtures and the test-first slices. Claude writes all of it, test-first. The owner signs off on this document and on the measurements.

## 0. Decisions

| # | Decision | The owner's words |
|---|---|---|
| A1 | **Each direction's armor meets that direction's strikes.** The strikes landing on a defender's front are tallied together against its front armor, once. Those on its sides meet its side armor, and those on its rear its rear armor. The damages add up. | "remember if two are striking from the front, you only block a total of 1." Then: "It must still block 1 against the front's total. 2 - 1 = 1". |
| A2 | **Adopted now as rules v4:** the default ruleset, `phalanx-v4`. `phalanx-v3` and `phalanx-v2` stay, so every game recorded so far still replays. Measured afterwards. | Chose "Adopt it now as rules v4" over building it beside v3 and measuring first. |

It settles the item rules v2 left open: "whether the weakest direction struck should apply (3.3)".

**My calls, for sign-off.** The owner saw M1–M3 before choosing A2.

| # | Call | Why |
|---|---|---|
| M1 | **Breadth still counts on the front:** front armor stays armor + 1 + breadth. | The front's armor, breadth included, is what blocks the front's total. At turn 32, e5's wall with f5 made its front armor 2. So under v4 the front does 2 − 2 = 0 and the side 1 − 0 = 1, which is 1 in all. The owner's 2 assumed no wall: the replay page draws no walls. |
| M2 | **The directions are the three groups of spec 3.2:** front, side and rear, each with its own armor. Strikes on both side tiles are one side total, and strikes on both rear tiles one rear total. | The armor differs by group, not by tile. |
| M3 | **Rounded once:** each direction's attack beyond its armor, in half-points, is added up, and the total halved and rounded down. | Depth adds half-points. Rounding each direction apart could lose half a point more than once. |
| M4 | **A ruleset parameter, `tally`:** `weakest` (rules v2 and v3) or `direction` (v4). A custom id spells `tally=direction` last, after `support=same`. An id without it keeps the weakest direction. | Every id written so far keeps its meaning, as with v3's support (design-v3-diogenes-v0.2 M2). |
| M5 | **A hit's `armor` stays the armor of the weakest direction struck.** Under v4 the damage is the sum over directions, not the attack less that armor. | Only the damage reaches the browser, so the report keeps its shape. |
| M6 | **Fixtures:** | |
| | - The rules demo stays v2's. | |
| | - v2's and v3's digests of 1,000 random games stay pinned under their ids, and v4's is pinned new. | |
| | - The browser games are played again under v4. | |
| | - Every test that pins combat numbers under the default rules is checked. Where the numbers change, the test is pinned to v3 or worked out again by hand. | Done in slice 2: none changed, since no hand-worked combat there strikes one defender from two directions. |
| | - The browser's legend states the damage rule in one line (spec 9.1), so its line changes to v4's. | "From each direction, a hoplite takes the attacks that land on it from there, added up, less its armor that way…" |
| M7 | **Python and the tools default to `phalanx-v4`.** Night-1 keeps `phalanx-v2`, from its own config. `dioself` takes the ruleset, `v2`, `v3` or `v4`, in place of the support option. `verify_combat.py` computes either tally from the game's id. | |
| M8 | **Spec revision 4.0:** section 3.3 (the tally and its table), section 4 (the parameter and the ids), the glossary's "Hit", 3.9 if its numbers change, the changelog, and Appendix A. | |

**What changes in play:**
- **Flanking still pays:** side armor 0 and rear armor −1 apply to the flanking strikes. But one flanker no longer opens a defender's whole tally: at turn 32, 1 instead of 3.
- **v4 never deals more than v3** (a law, 1.2), and deals the same wherever every strike lands one way. Attacks from several directions weaken. Combat may be less decisive, and the standoff could return. Measuring that comes after the build (A2).

## 1. The tally: phalanx-core

### 1.1 The rule

For each direction a defender is struck from, the attack of those strikes, in half-points, less twice that direction's armor, if positive. The damage is the sum of those leftovers, halved and rounded down: `floor(Σ max(0, attack_d − 2 × armor_d) / 2)`, over the directions d that were struck.

| Strikes, attack 1 each | Armor | v3 | v4 |
|---|---|---|---|
| two front, no wall | front 1 | 1 | 1 |
| front + side | 1, 0 | 2 | 1 |
| front + rear | 1, −1 | 3 | 2 |
| two front + side, e5 at turn 32 (a wall on one flank) | 2, 0 | 3 | 1 |
| two front + side, no wall (the owner's reading) | 1, 0 | 3 | 2 |

### 1.2 Tests first

- **The tally under both rules:** the table above, by hand; the rounding, where rounding once differs from rounding each direction; and the hit's armor (M5).
- **The law:** for any strikes and armor, v4's damage is at most v3's, and the same when every strike lands in one direction.
- **The ids:** `tally=direction` with and without `support=same`, and the round trip across the parameter space. `tally=weakest` spelled out is not canonical, and the wrong order is malformed.
- **Turn 32 under v4:** e5 takes 1 and falls, and f6 still takes 1.
- **The laws of spec 11** hold under both tallies: the extreme ruleset and the parameter strategy take both.

## 2. Slices

Each slice is test-first and ends with the gate (`tools/check.sh`).

1. The `tally` parameter and the ids, with v3 still the default. Every existing test passes unchanged.
2. v4 the default: the ids, the fixtures (M6), spec revision 4.0 (M8), the browser games and the end-to-end tests.
3. Python and the tools (M7).

**Slice 2, as found:**
- The whole workspace passed under v4 at once, but for three expected failures: v4's digest, which was then pinned; the browser games; and the arena's skirmish header, which gains `,tally=direction`.
- The browser games under v4: s176, s195 and s259 are unchanged. s102 no longer ends on the centre or by annihilation with both sides picking, so s210 replaces it.

## 3. Acceptance

- The gates pass. v2's and v3's fixtures and Diogenes v0.1's pins pass unchanged.
- Turn 32 under v4: e5 takes 1.
- **Then, the owner's call:** the measurements. Diogenes v0.2 against himself at 2,000,000 simulations under v4, and matches from random openings.
