"""Adds night-1's final network's own value of every position to Diogenes' self-play games, as an outside
view: before each move, its chances of Athens winning, a draw and Sparta winning, and its value to Athens.
CPU, read-only.

Usage: annotate_dio.py <games json> <out json>"""

from __future__ import annotations

import json
import os
import sys
from pathlib import Path

import numpy as np
import torch

torch.set_num_threads(1)

from phalanx_train import _engine as engine  # noqa: E402
from phalanx_train import checkpoint  # noqa: E402
from phalanx_train.model import AchillesNet, Board  # noqa: E402
from phalanx_train.registry import Run  # noqa: E402

# The run whose checkpoint plays or judges: PHALANX_RUN names it, night-1 by default.
RUN = Run(Path.home() / ".phalanx/runs" / os.environ.get("PHALANX_RUN", "20260927-232203-baseline-night-1"))
games_path, out_path = (Path(a) for a in sys.argv[1:3])
config = RUN.config()
board = Board.from_engine(engine, config.rules)
state = checkpoint.load(RUN.checkpoints)
net = AchillesNet(config.net, board)
net.load_state_dict(state["playing"])
net.eval()
LATEST_WIN = float(engine.layout(config.rules)["latest_win"])

data = json.loads(games_path.read_text())
for g in data["games"]:
    before = [g["start"]] + [p["pos"] for p in g["plies"][:-1]]
    # The game's own ruleset: a longer round limit changes which turns exist, and the network reads the
    # turns left as a share of the limit.
    rules = g.get("rules", config.rules)
    tiles, globals_ = zip(*(engine.encode_position(ppn, rules, 0, config.net.extras) for ppn in before))
    with torch.no_grad():
        x = net.trunk(torch.as_tensor(np.stack(tiles)), torch.as_tensor(np.stack(globals_)))
        wdl = torch.softmax(net.value(net.pooled(x)).double(), dim=-1).numpy()
    for p, ppn, (w, d, l) in zip(g["plies"], before, wdl):
        to_act = ppn.split()[0]
        assert to_act == p["side"], (g["title"], p["t"])
        a = (w, d, l) if to_act == "A" else (l, d, w)
        p["net"] = {"wdl": [round(float(v), 4) for v in a], "value": round(LATEST_WIN * float(a[0] - a[2]), 5)}
out_path.write_text(json.dumps(data, separators=(",", ":")))
print(f"annotated {sum(len(g['plies']) for g in data['games'])} positions in {len(data['games'])} games")
