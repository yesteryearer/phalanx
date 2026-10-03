# Replay pages

Scratch tooling that turns games into the replay pages we keep reusing: the board move by move in the game's style, with what the players and the network thought. It is not part of the product, has no tests, and sits outside the gates (`tools/check.sh` covers only `crates/` and `python/`).

The owner likes the style and wants it kept for the real thing: "Save this for the real thing later on. We can refine it together, but the style is good" (2026-09-29).

## Pages

| Kind | Template | Shows | Example |
|---|---|---|---|
| `selfplay` | `template.html` | One Achilles self-play game, every move searched in full. Before each move: the search's top options with its visit shares beside the network's priors, a gauge of the search's value and the network's, and each pick's options. A chart shows both values across the game. | "Achilles After Night-1", `examples/after-night-1`, https://claude.ai/artifact/4GBkCerEQz7GfN6mCPS7bM; "Achilles After Night-2" (rules v4), `examples/after-night-2`, https://claude.ai/artifact/ARMYiiEDS1yrukpgzGJS6m |
| `match` | `template_match.html` | Achilles against Diogenes through the arena, several games with a card each. The arena keeps no search, so the page shows the network's own value of every position. A card names its game's Diogenes budget when the games span several. | "Achilles Against Diogenes", `examples/against-diogenes`, https://claude.ai/artifact/1tiNr5mVLju2jV2dJDRros; "Night-2 Against Diogenes" (seven budgets), `examples/night2-vs-diogenes`, https://claude.ai/artifact/Ndp6XgCRqMk5thStvuqX7T |
| `games` | `template_games.html` | Several of Achilles' self-play *training* games from one of a run's games files, with a card each. Only the quarter of moves that got a full search of 800 simulations were kept, and show what the search weighed beside the network's prior; the other moves got a quick search of 100 and show the network's own view of the position alone. The chart draws the network's value at every move and the search's as a diamond where it was kept. | "Achilles' Last Ten Games", `examples/last-ten` |
| `diogenes` | `template_dio.html` | Diogenes against himself, with each move's thinking time, and Achilles' network looking on. | "Diogenes Against Himself", `examples/diogenes-2m`, https://claude.ai/artifact/ErbNMA4bZnHWF2geAxEDo9; "Diogenes v0.2 Under v3", `examples/v02-v3-2m`, https://claude.ai/artifact/RC8HbcARax9GUAzLh6MfQf |

All three share the board drawing, the transport (start, back, play, forward, end, three speeds, a scrubber, arrow keys), the move list, the value chart and the "What to notice" notes, whose buttons jump to a move. A page's texts live in its example folder:
- `title.txt`: the page's name;
- `head.html`: its eyebrow, heading and lede;
- `notes.html`: the notes;
- `fine.html`: how the games were played.

## Pipelines

Run these from the repository root with `python/`'s environment. `PHALANX_RUN` names the run whose checkpoint plays or judges, night-1 by default. The crates here are their own workspaces and build with the repository's toolchain.

**A self-play game:**

1. `python/.venv/bin/python -u tools/viewer/play_one.py 1 out/game.bin`
   - It plays one game at full strength: 800 simulations for every move, no noise, the most visited move, no resignation.
   - It took 12.6 minutes on the M2's GPU.
2. `(cd tools/viewer/replay && cargo build --release)`, then `tools/viewer/replay/target/release/replay out/game.bin "label" > out/game.json`. The engine replays each move: the position after the action, the strikes, the hits, the falls, the position after, and the search's value and visits. Each game records the ruleset of its games file, which `verify_combat.py` judges it under. Before 2026-09-30 it did not, and the checker assumed rules v2.
3. `python/.venv/bin/python tools/viewer/annotate.py out/game.bin out/game.json out/annotated.json`. This adds the network's prior and value, through a sample store loaded from the same file, and checks that its targets equal the visits.

**Training games from a run's games file:**

1. `tools/viewer/replay/target/release/replay ~/.phalanx/runs/<run>/games/chunk-000078.bin achilles > out/replayed.json` replays every game of the file, as above; a move whose search was not kept gets `"search": null`.
2. `PHALANX_RUN=<run> python/.venv/bin/python tools/viewer/annotate_games.py <the games file> out/replayed.json out/annotated.json --last 10` keeps the file's last 10 games. At every move it adds the network's own value of the position (`net`), from the position itself; at each kept search, the priors and value from the sample store as `annotate.py` does, checked against the visits and against the position's own value; at kept one-sided picks, the priors. The network is the run's latest checkpoint's self-play network, so it may be a hand-over or two later than the one that played the games: say so in the page's fine print.
3. `python3 tools/viewer/facts_games.py out/annotated.json [game n]` lists the games, or every turn of one, to write the notes from; notes jump with `data-g` (the card's index, from 0) and `data-k`.
4. `python3 tools/viewer/build.py games out/annotated.json <texts dir> out/page.html`.

**A match against Diogenes:**

1. Build the match module, the ladder's match with each game's record kept: `(cd tools/viewer/matchmod && ../../../python/.venv/bin/maturin build --release -i ../../../python/.venv/bin/python --out wheels && rm -rf ext && mkdir ext && cd ext && unzip -q ../wheels/*.whl)`.
2. `python/.venv/bin/python -u tools/viewer/play_match.py <Diogenes' simulations> <pairs> <threads> <seed> out/match.json`. The arena plays in pairs, each once from each side.
3. `python3 tools/viewer/split_records.py out/match.json out/records`, then `tools/viewer/replay/target/release/records out/records/game-*.txt > out/replayed.json`.
4. `python/.venv/bin/python tools/viewer/annotate_match.py out/match.json out/replayed.json out/annotated.json`

**Several budgets on one page:**
- Play each budget into its own `match-<budget>.json`. `play_match.py` serves its network calls in batches of about 2, so a budget takes 10 to 40 minutes. Running three or four at once, each its own process, uses the GPU far better.
- Merge them with `python3 tools/viewer/merge_matches.py <dir of match-*.json> out/match.json`, then follow steps 3 and 4. Each game keeps its budget, and the page's cards show it.
- `records` replays each record under its own `Ruleset` tag and writes it as `rules`. Before 2026-10-01 it replayed under the default ruleset, which had become v4.

**Diogenes against himself:**

1. `(cd tools/viewer/probe && cargo build --release)`.
2. `tools/viewer/probe/target/release/probe <simulations> 2` times two moves at a budget.
3. `tools/viewer/probe/target/release/dioself <simulations> <games> out/dio [rounds] [version] [rules]` plays the games at once from the real start. It writes each game as it ends and logs every move with its time.
   - `rounds` sets the round limit: 60 by default, up to 200. A non-default limit is its own ruleset, such as `phalanx-custom:…,rounds=150,support=same,tally=direction` for 300 turns under rules v4.
   - `version` is Diogenes' version, `0.1` by default or `0.2`, and each game's data records it.
   - `rules` is the ruleset the round limit applies to: `v4`, the default, `v3` or `v2`.
   - Each game records its ruleset, and `annotate_dio.py` reads positions under it.
4. `python/.venv/bin/python tools/viewer/annotate_dio.py out/dio/games.json out/annotated.json`
   - **Games still being played:** `dioself` writes a game only when it ends. `tools/viewer/probe/target/release/logtogames out/dio/run.log <games> <ruleset id> <simulations> <version> > out/dio/snapshot.json` rebuilds every game so far from the log, through the engine; annotate that instead. The page shows each such game as in progress.

**Then, for any of them:**

- **Check the combats:** `python3 tools/viewer/verify_combat.py <the replayed json>` recomputes every strike, damage and fall from spec 3.3 and 3.7, independently of the engine, with each game's own support rule and tally, v2's, v3's or v4's. `FORCE_RULES=<ruleset id>` judges every game under that ruleset instead, which should fail wherever the rules differ.
- **Read the game:** `python3 tools/viewer/facts.py out/annotated.json` lists each turn and the key moments of a self-play game; `facts_games.py` does it for training games and `facts_match.py` for a match (one line a game, or every turn of game n). Write the texts in a folder like the examples.
- **Build the page:** `python3 tools/viewer/build.py <kind> out/annotated.json <texts dir> out/page.html`

The inputs of the published pages are in the examples: `game-seed1.bin`, `match-1m.json` with its records, and the Diogenes games' `games.json`. Rebuilt, they give the published pages byte for byte, except that the match tally now reads its budgets from the data.

## Things to know

- **The machine is the owner's.** Before any heavy run, check `pgrep -fl dota2` and ask. Budgets on Diogenes' side:
  - at 1,000,000 simulations, a move takes 12–13 s and 430 MB;
  - at 2,000,000, it takes 42–48 s and 535 MB, and each game holds two such trees.
- **Pausing:** `kill -STOP <pid>` pauses a run without losing anything, and `kill -CONT` resumes it.
- **Keep each page's `annotated.json`.** A run keeps only its latest checkpoint, `latest.pt`, so annotating again after more training shows a later network's priors and values.
  - "Achilles After Night-2" was annotated with step 407's network, which no longer exists. Its stored `annotated.json` rebuilds the page byte for byte: `python3 tools/viewer/build.py selfplay examples/after-night-2/annotated.json examples/after-night-2 out.html`.
  - The same holds for `examples/night2-vs-diogenes`, annotated at step 1,058.
  - That folder also keeps step 407's benchmark games, merged, in `match-ladder-step407.json`.
- **The games repeat.** Both players are deterministic but for blind picks. Games from the same start with other seeds often repeat move for move: the three Achilles-as-Sparta games against Diogenes at 1M did.

## To refine

- **Bonuses and walls (the owner, 2026-09-29).** The game shows bonus chips and wall links; these pages don't. The owner's idea is to show a hoplite's stats on hover, or when it is selected: its health, its attack with depth and the centre bonus, its armor by direction with breadth, its supporters and its wall partners.
