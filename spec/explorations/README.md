# Design explorations

Interactive pages built while drafting the Phalanx spec. Each one compares the options for a single design question, and the spec records what was decided. Open any file directly in a browser. They are self-contained, apart from Google Fonts, which fall back to system fonts when offline.

| File | Question | Published copy | Outcome |
|---|---|---|---|
| `q11-facing.html` | Does a hoplite face a corner or a side of its hex? | https://claude.ai/artifact/3wbh3DLvKkQm3pEMxPzxSh | Corner-facing (two front tiles). |
| `q14-damage-floor.html` | Should every strike do at least 1 damage? | https://claude.ai/artifact/R8UPt2qunwRft3dYdz4Ek3 | Rule D, "one shield, one spear". |
| `q16-wall-bonus.html` | What should a wall be worth? Includes a first sketch of the turn-phase display. | https://claude.ai/artifact/KXy729UJT7onDvLa3W7PPh | +1 attack for a hoplite with a same-facing friend beside it, counted once, until rules v2 replaced it with breadth. The strike and phase visuals were adopted for the game. |
| `q17-win-conditions.html` | How should a battle end? Research from four angles, 10,640 simulated games, and six replays. The simulator is in `q17-sim/`. | https://claude.ai/artifact/NFppHzZpwf7umHAUhzRXii | Central Control: score 1 at the start of your turn while you hold the centre and no enemy is next to it. First to 5 wins, or kill every enemy. |
| `q28-move-input.html` | How should a move be entered? A playable position with three input schemes, an End turn step and a combat preview, followed by the full turn phases. The rules check is in `q28-check/`. | https://claude.ai/artifact/4DSwFwhLktdYXyBHpFe9PA | Open. |
| `v2-breadth-depth.html` | How should formations fight? Rules v2 after the milestone 2 playtest: walls that hold when neighbours turn in, breadth (front armor), depth (attack from ranks behind), and damage tallied per defender. 17 boards and a sandbox, labelled as the game draws them. The rules check is in `v2-check/`: `fixtures.js` writes the page's answers for every board, which the engine must reproduce, and `worked-example.js` works spec 3.9 through the page's rules with the centre bonus the page predates. | https://claude.ai/artifact/216qhWggHQ5gY5UZCDLcxa | Adopted as rules v2 (spec v2.0), with the owner's chip layout; the centre bonus came after (v2.1). |
| `first-step.html` | How far can a hoplite's first step go? Three shapes for the two-tile first step (the front fan, forward three, straight ahead) and two facing rules, on an open board, the start, and a tile in the way, with the actions each gives, counted by the page's own rules code. | https://claude.ai/artifact/HZLYkFsmML1YNcVZTTz5hS | The front fan, facing as after the second step, through clear paths only; turning keeps the step, and it is drawn like any move (spec v2.2). The owner also asked for the demo's tile names on the board. |

`q20-sim/` has no page. It holds the rules review behind question 20: 15 rule variants, each played in 800 simulated games. The review dropped the two-strikes rule, lowered health to 4 and chose the small board. The data is in its `exp13-*-out.txt` files, and the conclusions are in `../working/discovery-notes.md`.

The published copies are private to the owner's claude.ai account.

`q16-wall-bonus.html` was corrected on 2026-09-25. The first version broke ties between equally good targets in screen order, so mirrored fights came out uneven. Each side now orders its hoplites from its own left to its own right. A check across 6,720 stat and rule combinations confirms that the mirrored wall-against-wall fight always trades evenly. The same check found 2,091 uneven fights with the old tie-break.

Some rules shown in these pages were later changed or dropped. For example, the strike rule on the facing page was replaced by per-combat target assignment. The spec is the source of truth.
