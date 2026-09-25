# Design explorations

Interactive pages built while drafting the Phalanx spec. Each one compares the options for a single design question, and the spec records what was decided. Open any file directly in a browser. They are self-contained, apart from Google Fonts, which fall back to system fonts when offline.

| File | Question | Published copy | Outcome |
|---|---|---|---|
| `q11-facing.html` | Does a hoplite face a corner or a side of its hex? | https://claude.ai/artifact/3wbh3DLvKkQm3pEMxPzxSh | Corner-facing (two front tiles). |
| `q14-damage-floor.html` | Should every strike do at least 1 damage? | https://claude.ai/artifact/R8UPt2qunwRft3dYdz4Ek3 | Rule D, "one shield, one spear". |
| `q16-wall-bonus.html` | What should a wall be worth? Includes a first sketch of the turn-phase display. | https://claude.ai/artifact/KXy729UJT7onDvLa3W7PPh | +1 attack for a hoplite with a same-facing friend beside it, counted once. The strike and phase visuals were adopted for the game. |
| `q17-win-conditions.html` | How should a battle end? Research from four angles, 10,640 simulated games, and six replays. The simulator is in `q17-sim/`. | https://claude.ai/artifact/NFppHzZpwf7umHAUhzRXii | Open. |

The published copies are private to the owner's claude.ai account.

`q16-wall-bonus.html` was corrected on 2026-09-25. The first version broke ties between equally good targets in screen order, so mirrored fights came out uneven. Each side now orders its hoplites from its own left to its own right. A check across 6,720 stat and rule combinations confirms that the mirrored wall-against-wall fight always trades evenly. The same check found 2,091 uneven fights with the old tie-break.

Some rules shown in these pages were later changed or dropped. For example, the strike rule on the facing page was replaced by per-combat target assignment. The spec is the source of truth.
