"""Plays one self-play game with night-1's final network at full strength and writes it as a games file.

Night-1's own knobs, except: every move gets a full search of 800 simulations (so every move is kept with
its visits), no root noise, the most visited move from the first turn, and no resignation. Blind picks
still draw from their purified mixes, as they must.

Usage: play_one.py <seed> <out.bin>"""

from __future__ import annotations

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

# The run whose checkpoint plays or judges: PHALANX_RUN names it, night-1 by default.
RUN = Run(Path.home() / ".phalanx/runs" / os.environ.get("PHALANX_RUN", "20260927-232203-baseline-night-1"))
seed, out = int(sys.argv[1]), Path(sys.argv[2])

config = RUN.config()
board = Board.from_engine(engine, config.rules)
state = checkpoint.load(RUN.checkpoints)
average, playing = state["trainer"]["average"], state["playing"]
assert average.keys() == playing.keys()
print("trainer keys:", sorted(state["trainer"].keys()))
print("counters:", state["counters"])
print("playing == average:", all(torch.equal(average[k], playing[k]) for k in average))

device = torch.device("mps" if torch.backends.mps.is_available() else "cpu")
net = AchillesNet(config.net, board).to(device)
net.load_state_dict(playing)

knobs = config.selfplay.engine_kwargs()
knobs.update(full_share=1.0, noise_weight=None, sample_turns=0, resign_threshold=None)
print("device:", device, "seed:", seed)
print("knobs:", knobs)

games = engine.SelfPlay(
    games=1, threads=1, seed=seed, rules=config.rules, extras=config.net.extras, **knobs
)
began = time.time()
batches = positions = 0
while True:
    batch = games.take(256, 2.0)
    if batch is None:
        break
    rows = int(batch["rows"])
    if rows == 0:
        continue
    games.answer(*judge(net, batch, device))
    batches += 1
    positions += rows
    if batches % 2000 == 0:
        print(f"{time.time() - began:7.1f} s  {positions:,} positions", flush=True)
data, failures = games.finish()
assert not failures, failures
out.write_bytes(engine.games_header(config.rules) + data)
for summary in engine.summaries(data, config.rules):
    print(summary)
print(f"done in {time.time() - began:.1f} s: {positions:,} positions in {batches:,} batches")
