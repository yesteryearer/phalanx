# Win-condition self-play simulator

This is an analysis tool behind `../q17-win-conditions.html`. It is not game code.

- `core.js`: combat rules, taken unchanged from `../q16-wall-bonus.html`. They were checked against hand calculations. `symcheck.js` confirms that the mirrored wall-against-wall fight trades evenly across 6,720 stat and rule combinations.
- `sim.js`: the full-game engine and computer player. The engine handles moves, facing, combat and every tested win condition. The computer player is a one-move lookahead with a heuristic score, plus seeded randomness among near-equal moves.
- `experiment3.js` to `experiment7.js`: the runs reported on the page. `results.json` holds their summaries: 52 configurations of 100 to 200 games each.
- `export_replays.js`: re-records the six replays. Run `experiment3.js` first, because it reads `experiment3-out.txt`.

Run with macOS's built-in JavaScriptCore shell, from this folder:

```
JSC=/System/Library/Frameworks/JavaScriptCore.framework/Versions/A/Helpers/jsc
$JSC symcheck.js
$JSC experiment3.js > experiment3-out.txt
```

Games are deterministic given the configuration, seed and first mover, so every result reproduces exactly.

Limits: the computer player can't plan multi-move manoeuvres. Treat the numbers as a stress test of each goal's structure, not as a prediction of expert play. Balance should be re-measured with a stronger AI.
