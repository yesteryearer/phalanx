"""Merges several single-budget matches (play_match.py's JSON, one file per Diogenes budget) into one match
file for the match page: each game keeps its Diogenes budget as `diogenes`, ordered by budget and then
Achilles as Athens first, and the settings name the range, such as "1,000 to 1,000,000".

Usage: merge_matches.py <dir of match-<budget>.json> <out json>"""

from __future__ import annotations

import json
import sys
from pathlib import Path

folder, out = Path(sys.argv[1]), Path(sys.argv[2])
rungs = sorted((int(f.stem.split("-")[1]), f) for f in folder.glob("match-*.json"))
games, minutes, settings = [], 0.0, None
for sims, f in rungs:
    match = json.loads(f.read_text())
    settings = settings or dict(match["settings"])
    minutes += match["minutes"]
    for g in sorted(match["games"], key=lambda g: g["achilles"] != "athens"):
        games.append({**g, "diogenes": sims})
settings["diogenes"] = f"{rungs[0][0]:,} to {rungs[-1][0]:,}"
settings["pairs"] = len(games) // 2
out.write_text(json.dumps({"settings": settings, "minutes": round(minutes, 1), "games": games}, indent=1))
print(f"merged {len(rungs)} budgets, {len(games)} games: {settings['diogenes']}")
