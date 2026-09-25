# Rules-review simulator (three principles)

This is an analysis tool, not game code. It is the current version of `../q17-sim/`, with options added for rules decided or tested after that report:
- symmetric armor (`PHALANX_RULES.ladder = 'symmetric'`)
- forward-only movement (`moveRule: 'forward'`, `rotateRule`)
- removing the two-strikes rule (`PHALANX_RULES.noGang`)
- tug-of-war scoring (`center.margin`)
- extra measures: quiet stretches, first contact, and the biggest lead each side held

Checks, run from this folder with `JSC=/System/Library/Frameworks/JavaScriptCore.framework/Versions/A/Helpers/jsc`:
- `$JSC regress.js`: the default rules still reproduce a recorded game.
- `$JSC symcheck-sym.js`: mirrored fights trade evenly (6,720 combinations).
- `$JSC tablecheck.js`: the combat rules equal the damage table (front 0, side 1, back 2, +1 wall, two-strikes rule).
- `$JSC margincheck.js` and `$JSC instcheck.js`: hand-checked cases for tug-of-war scoring and the new counters.

`exp13-*.js` are the audit variants, each 200 games across 4 setups. Run them one or two at a time: `nice -n 19 $JSC exp13-B0_baseline.js`.
