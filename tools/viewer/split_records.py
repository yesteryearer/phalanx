"""Writes each game's text record (spec 5.6) from a match's JSON (play_match.py) to its own file, for the
records converter: game-01.txt, game-02.txt, and so on, in game order.

Usage: split_records.py <match json> <out dir>"""

from __future__ import annotations

import json
import sys
from pathlib import Path

match, out = Path(sys.argv[1]), Path(sys.argv[2])
out.mkdir(parents=True, exist_ok=True)
games = json.loads(match.read_text())["games"]
for n, game in enumerate(games, start=1):
    (out / f"game-{n:02d}.txt").write_text(game["record"])
print(f"wrote {len(games)} records to {out}")
