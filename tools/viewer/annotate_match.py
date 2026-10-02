"""Adds night-1's final network's own value of every position to replayed match games: before each move, its
chances of Athens winning, a draw and Sparta winning, and its value to Athens. CPU, read-only.

Usage: annotate_match.py <match json> <replayed json> <out json>"""

from __future__ import annotations

import json
import os
import sys
from pathlib import Path

import numpy as np
import torch

torch.set_num_threads(2)

from phalanx_train import _engine as engine  # noqa: E402
from phalanx_train import checkpoint  # noqa: E402
from phalanx_train.model import AchillesNet, Board  # noqa: E402
from phalanx_train.registry import Run  # noqa: E402

# The run whose checkpoint plays or judges: PHALANX_RUN names it, night-1 by default.
RUN = Run(Path.home() / ".phalanx/runs" / os.environ.get("PHALANX_RUN", "20260927-232203-baseline-night-1"))
match_path, replayed_path, out_path = (Path(a) for a in sys.argv[1:4])
config = RUN.config()
board = Board.from_engine(engine, config.rules)
state = checkpoint.load(RUN.checkpoints)
net = AchillesNet(config.net, board)
net.load_state_dict(state["playing"])
net.eval()
LATEST_WIN = float(engine.layout(config.rules)["latest_win"])

match = json.loads(match_path.read_text())
replayed = json.loads(replayed_path.read_text())
assert len(match["games"]) == len(replayed["games"])
for n, (m, g) in enumerate(zip(match["games"], replayed["games"])):
    # The replay is of the match's own record, game for game.
    assert g["winner"] == {"athens": "A", "sparta": "S", None: "D"}[m["winner"]], n
    assert g["turns"] == m["turns"] and g["reason"].replace("-", "") == m["reason"].replace("-", ""), (n, g["reason"], m["reason"])
    assert g["athens" if m["achilles"] == "athens" else "sparta"].startswith("achilles"), n
    g["achilles"] = "A" if m["achilles"] == "athens" else "S"
    # A merged match (merge_matches.py) names each game's Diogenes budget; the page's cards show it.
    if "diogenes" in m:
        g["diogenes"] = m["diogenes"]
    before = [g["start"]] + [p["pos"] for p in g["plies"][:-1]]
    tiles, globals_ = zip(*(engine.encode_position(ppn, config.rules, 0, config.net.extras) for ppn in before))
    with torch.no_grad():
        x = net.trunk(torch.as_tensor(np.stack(tiles)), torch.as_tensor(np.stack(globals_)))
        wdl = torch.softmax(net.value(net.pooled(x)).double(), dim=-1).numpy()
    for p, ppn, (w, d, l) in zip(g["plies"], before, wdl):
        to_act = ppn.split()[0]
        assert to_act == p["side"], (n, p["t"])
        a = (w, d, l) if to_act == "A" else (l, d, w)
        p["net"] = {"wdl": [round(float(v), 4) for v in a], "value": round(LATEST_WIN * float(a[0] - a[2]), 5)}
replayed["settings"] = match["settings"]
replayed["minutes"] = match["minutes"]
out_path.write_text(json.dumps(replayed, separators=(",", ":")))
print(f"annotated {sum(len(g['plies']) for g in replayed['games'])} positions in {len(replayed['games'])} games")
