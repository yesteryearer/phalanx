"""Adds the network's own view to a replayed games file: at every kept search, the network's prior for
each option beside the search's visits, and its value beside the search's. CPU, read-only.

The store loaded from the same file holds the samples in the file's order, and each one's options in the
lesson's order, so the replay's sample index and option order address the network's outputs directly.
Both are checked: the store's targets must be the replay's visits, share for share.

Usage: annotate.py <games file> <replay json> <out json>"""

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

games_path, replay_path, out_path = (Path(a) for a in sys.argv[1:4])
config = RUN.config()
board = Board.from_engine(engine, config.rules)
state = checkpoint.load(RUN.checkpoints)
net = AchillesNet(config.net, board)
net.load_state_dict(state["playing"])
net.eval()
# encode.rs latest_win: the value a judged position is scaled by, so that it never outranks a real win.
LATEST_WIN = float(engine.layout(config.rules)["latest_win"])

store = engine.Store(seed=1, rules=config.rules)
added, cut = store.load(games_path.read_bytes())
assert not cut and added == len(store), (added, cut, len(store))
replay = json.loads(replay_path.read_text())


def tensors(b: dict) -> dict:
    return {k: torch.as_tensor(v, dtype=torch.float32 if v.dtype.kind == "f" else torch.int64)
            for k, v in b.items() if isinstance(v, np.ndarray)}


def softmax(z) -> np.ndarray:
    z = np.asarray(z, dtype=np.float64)
    e = np.exp(z - z.max())
    return e / e.sum()


def judged(i: int):
    b = store.batch_of([(i, 0)])
    with torch.no_grad():
        return b, net(tensors(b))


def athens(wdl: np.ndarray, to_act: str) -> tuple[float, float, float]:
    """Win, draw and loss for the side to act, turned to Athens' view."""
    w, d, l = (float(x) for x in wdl)
    return (w, d, l) if to_act == "A" else (l, d, w)


def net_view(out, to_act: str) -> dict:
    a = athens(softmax(out.value[0].numpy()), to_act)
    return {"wdl": [round(x, 4) for x in a], "value": round(LATEST_WIN * (a[0] - a[2]), 5)}


checked_moves = checked_picks = 0
for game in replay["games"]:
    for p in game["plies"]:
        s = p["search"]
        if s:
            b, out = judged(s["sample"])
            assert int(b["kind"][0]) == 0 and len(b["move_slots"]) == len(s["moves"])
            visits = np.array([m[1] for m in s["moves"]], dtype=np.float64)
            # The store's target is the visit shares, or the improved policy under the Gumbel rules.
            expected = np.array(s["target"], dtype=np.float64) if s.get("target") else visits / visits.sum()
            assert np.allclose(b["move_targets"], expected, atol=1e-5), "moves misaligned"
            prior = softmax(out.moves.numpy())
            names = [m[0] for m in s["moves"]]
            played = names.index(p["act"])
            order = np.argsort(-prior, kind="stable")
            s["prior"] = [round(float(x), 5) for x in prior]
            s["played"] = played
            s["netTop"] = int(order[0])
            s["netRank"] = int(np.where(order == played)[0][0]) + 1
            s["searchTop"] = int(np.argmax(visits))
            # At a move the side to act is the mover.
            s["net"] = net_view(out, p["side"])
            checked_moves += 1
        q = p["pickSearch"]
        if q:
            b, out = judged(q["sample"])
            # At a combat the side to act is still the mover (its PPN starts with the mover and C).
            q["net"] = net_view(out, p["side"])
            if q["kind"] == "pick":
                assert int(b["kind"][0]) == 1
                n = len(q["options"])
                chances = [softmax(pair) for pair in out.picks.numpy()]
                k = len(chances)
                assert 2**k == n, (k, n)
                visits = np.array([o[1] for o in q["options"]], dtype=np.float64)
                firsts = [visits[[o for o in range(n) if not (o >> j) & 1]].sum() / visits.sum() for j in range(k)]
                assert np.allclose(b["pick_targets"], firsts, atol=1e-6), "picks misaligned"
                q["prior"] = [round(float(np.prod([chances[j][(o >> j) & 1] for j in range(k)])), 5) for o in range(n)]
                checked_picks += 1
out_path.write_text(json.dumps(replay, separators=(",", ":")))
print(f"annotated {checked_moves} moves and {checked_picks} one-sided picks; wrote {out_path}")
