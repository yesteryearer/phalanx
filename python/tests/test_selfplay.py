"""Serving the engine's searches (design-achilles-v0.1 5.3), against the fake engine: every batch is
answered with the network's logits in the engine's layout, idle waits are waited out, and a stop
stops the games but still takes the finished ones."""

from __future__ import annotations

import numpy as np
import torch
from fakes import SelfPlay, inference_batch

from phalanx_train.config import RunConfig
from phalanx_train.model import AchillesNet
from phalanx_train.selfplay import chunk_seed, judge, play_chunk, serve

CPU = torch.device("cpu")


def test_the_logits_are_laid_out_as_the_engine_reads_them(net: AchillesNet) -> None:
    batch = inference_batch(2)
    values, moves, picks = judge(net, batch, CPU)
    for array in (values, moves, picks):
        assert array.dtype == np.float32
        assert array.flags["C_CONTIGUOUS"]
        assert array.ndim == 1
    assert (values.shape, moves.shape, picks.shape) == ((6,), (4,), (2,))
    value, move, pick = net.infer(
        torch.as_tensor(batch["tiles"]),
        torch.as_tensor(batch["globals"]),
        torch.as_tensor(batch["slot_rows"]),
        torch.as_tensor(batch["slots"]),
        torch.as_tensor(batch["pick_rows"]),
        torch.as_tensor(batch["picks"]),
    )
    assert np.allclose(values, value.detach().numpy().reshape(-1))
    assert np.allclose(moves, move.detach().numpy())
    assert np.allclose(picks, pick.detach().numpy().reshape(-1))


def test_every_batch_is_answered(net: AchillesNet) -> None:
    games = SelfPlay(games=3, threads=2, seed=1)
    served = serve(games, net, CPU, 8, 1.0, lambda: False)
    assert (served.batches, served.positions, served.stopped) == (3, 6, False)
    assert served.mean_batch == 2.0
    assert [len(a[0]) for a in games.answers] == [6, 6, 6]


def test_a_stop_stops_the_games(net: AchillesNet) -> None:
    games = SelfPlay(games=3, threads=2, seed=1)
    asked = iter([False, False, True])
    served = serve(games, net, CPU, 8, 1.0, lambda: next(asked, True))
    assert games.stopped
    assert served.stopped
    assert served.batches == 1, "one batch before the stop"


def test_a_chunk_passes_every_knob(engine: object, net: AchillesNet) -> None:
    config = RunConfig().with_overrides(
        ["selfplay.games_per_chunk=2", "selfplay.threads=2", "net.extras=false"]
    )
    chunk = play_chunk(engine, net, config, 99, CPU, lambda: False)  # type: ignore[arg-type]
    assert chunk.data == b"GG"
    assert chunk.failures == []
    assert [s["winner"] for s in chunk.summaries] == ["athens", "sparta"]
    made = engine.made[-1]  # type: ignore[attr-defined]
    assert (made.games, made.threads, made.seed) == (2, 2, 99)
    assert made.kwargs["extras"] is False
    assert made.kwargs["rules"] == "phalanx-v3"
    assert made.kwargs["full"] == 800
    assert made.kwargs["noise_weight"] == 0.25


def test_chunks_get_their_own_seeds() -> None:
    seeds = {chunk_seed(run, chunk) for run in (1, 2) for chunk in range(100)}
    assert len(seeds) == 200
    assert chunk_seed(1, 0) == chunk_seed(1, 0)
