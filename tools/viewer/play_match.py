"""Night-1's final network, as Achilles, against Diogenes at one budget: the ladder's match at a single
rung (800 simulations for Achilles, no noise, the most visited move; Diogenes at his defaults), through
the arena with every game's record kept.

Usage: play_match.py <diogenes simulations> <pairs> <threads> <seed> <out json>"""

from __future__ import annotations

import json
import os
import sys
import time
from pathlib import Path

import torch

from phalanx_train import _engine as engine
from phalanx_train import checkpoint
from phalanx_train.model import AchillesNet, Board
from phalanx_train.registry import Run
from phalanx_train.selfplay import judge

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE / "matchmod" / "ext"))
import _match  # noqa: E402

# The run whose checkpoint plays or judges: PHALANX_RUN names it, night-1 by default.
RUN = Run(Path.home() / ".phalanx/runs" / os.environ.get("PHALANX_RUN", "20260927-232203-baseline-night-1"))
diogenes, pairs, threads, seed = (int(a) for a in sys.argv[1:5])
# Only for a quick smoke test of the pipeline: the match proper uses the ladder's 800.
ACHILLES = int(__import__("os").environ.get("ACHILLES_SIMS", "800"))
out = Path(sys.argv[5])

config = RUN.config()
board = Board.from_engine(engine, config.rules)
state = checkpoint.load(RUN.checkpoints)
device = torch.device("mps" if torch.backends.mps.is_available() else "cpu")
net = AchillesNet(config.net, board).to(device)
net.load_state_dict(state["playing"])
settings = {"diogenes": diogenes, "pairs": pairs, "seed": seed, "threads": threads, "simulations": ACHILLES,
            "c_init": 1.25, "extras": config.net.extras, "steps": state["counters"]["steps"], "device": str(device)}
print("settings:", settings, flush=True)

match = _match.Match(diogenes=diogenes, pairs=pairs, seed=seed, threads=threads, simulations=ACHILLES, c_init=1.25,
                     extras=config.net.extras, rules=config.rules)
began = last = time.time()
batches = positions = 0
while True:
    batch = match.take(64, 2.0)
    if batch is None:
        break
    rows = int(batch["rows"])
    if rows:
        match.answer(*judge(net, batch, device))
        batches += 1
        positions += rows
    if time.time() - last >= 60:
        last = time.time()
        print(f"{(last - began) / 60:6.1f} min  {positions:,} positions in {batches:,} batches "
              f"(mean {positions / max(batches, 1):.1f}), about {positions / ACHILLES:.0f} of Achilles' searches", flush=True)
games = match.finish()
took = time.time() - began
out.write_text(json.dumps({"settings": settings, "minutes": round(took / 60, 1), "games": games}, indent=1))
for n, g in enumerate(games):
    result = "draw" if g["winner"] is None else ("Achilles" if g["winner"] == g["achilles"] else "Diogenes") + " wins"
    print(f"game {n + 1}: Achilles as {g['achilles']}: {result} ({g['winner']}) by {g['reason']} at turn {g['turns']}")
print(f"done in {took / 60:.1f} min: {positions:,} positions in {batches:,} batches", flush=True)
