"""Adds the network's view to replayed self-play *training* games, from one of a run's games files, and keeps
the last N of them. CPU, read-only.

Training games differ from play_one.py's: only a quarter of their moves got a full search of 800
simulations, and only those are kept, so the replay has a search at some moves and null at the rest. So:

- at every move, the network's own value of the position before it, from the position itself
  (encode_position), as annotate_match.py does for arena games;
- at the moves whose search was kept, the network's prior for each option beside the search's visits and its
  value beside the search's, through a sample store loaded from the same file, as annotate.py does, with the
  same checks: the store's targets must be the replay's visits, share for share; and the value from the
  store's sample must agree with the value from the position;
- at kept one-sided picks, the network's prior for each option.

Usage: annotate_games.py <games file> <replay json> <out json> [--last N]"""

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

# The run whose checkpoint judges: PHALANX_RUN names it, night-1 by default.
RUN = Run(Path.home() / ".phalanx/runs" / os.environ.get("PHALANX_RUN", "20260927-232203-baseline-night-1"))

args = sys.argv[1:]
last = None
if "--last" in args:
    i = args.index("--last")
    last = int(args[i + 1])
    del args[i : i + 2]
games_path, replay_path, out_path = (Path(a) for a in args[:3])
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
in_file = len(replay["games"])
shown = replay["games"][-last:] if last else replay["games"]
for n, g in enumerate(replay["games"], start=1):
    g["index"] = n
    assert g["title"] == f"Game {n}", g["title"]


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


def athens(wdl, to_act: str) -> tuple[float, float, float]:
    """Win, draw and loss for the side to act, turned to Athens' view."""
    w, d, l = (float(x) for x in wdl)
    return (w, d, l) if to_act == "A" else (l, d, w)


def view(wdl, to_act: str) -> dict:
    a = athens(wdl, to_act)
    return {"wdl": [round(x, 4) for x in a], "value": round(LATEST_WIN * (a[0] - a[2]), 5)}


moves = picks = positions = quick = 0
worst = 0.0
for game in shown:
    # The network's own value of every position before its move, from the position itself.
    before = [game["start"]] + [p["pos"] for p in game["plies"][:-1]]
    tiles, globals_ = zip(*(engine.encode_position(ppn, config.rules, 0, config.net.extras) for ppn in before))
    with torch.no_grad():
        x = net.trunk(torch.as_tensor(np.stack(tiles)), torch.as_tensor(np.stack(globals_)))
        wdl = torch.softmax(net.value(net.pooled(x)).double(), dim=-1).numpy()
    for p, ppn, row in zip(game["plies"], before, wdl):
        to_act = ppn.split()[0]
        assert to_act == p["side"], (game["title"], p["t"])
        p["net"] = view(row, to_act)
        positions += 1
    for p in game["plies"]:
        s = p["search"]
        if s is None:
            quick += 1
        else:
            b, out = judged(s["sample"])
            assert int(b["kind"][0]) == 0 and len(b["move_slots"]) == len(s["moves"]), (game["title"], p["t"])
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
            s["net"] = view(softmax(out.value[0].numpy()), p["side"])
            # The same position, encoded from the sample and from its PPN, must get the same value.
            gap = abs(s["net"]["value"] - p["net"]["value"])
            worst = max(worst, gap)
            assert gap < 1e-3, (game["title"], p["t"], s["net"], p["net"])
            moves += 1
        q = p["pickSearch"]
        if q:
            b, out = judged(q["sample"])
            # At a combat the side to act is still the mover (its PPN starts with the mover and C).
            q["net"] = view(softmax(out.value[0].numpy()), p["side"])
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
                picks += 1
replay["games"] = shown
replay["source"] = {
    "file": games_path.name,
    "games": in_file,
    "shown": [shown[0]["index"], shown[-1]["index"]],
    "rules": config.rules,
    "run": RUN.path.name,
    "network_step": int(state["counters"]["steps"]),
    "network_games": int(state["counters"]["games"]),
}
out_path.write_text(json.dumps(replay, separators=(",", ":")))
print(
    f"{len(shown)} of {in_file} games (games {shown[0]['index']} to {shown[-1]['index']}): judged {positions} positions; "
    f"annotated {moves} full searches, {quick} quick, {picks} one-sided picks; the two encodings' values differ by at most {worst:.2e}; "
    f"network at step {state['counters']['steps']}; wrote {out_path}"
)
