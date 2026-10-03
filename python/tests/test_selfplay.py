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
    assert made.kwargs["rules"] == "phalanx-v4"
    assert made.kwargs["full"] == 800
    assert made.kwargs["noise_weight"] == 0.25
    assert made.kwargs["gumbel"] is False
    assert made.kwargs["gumbel_noise"] is True
    assert [s["sharpness"]["athens"]["lessons"] for s in chunk.summaries] == [2, 2]
    # Without a book the engine gets none; the opening knobs are off (design-gumbel 9).
    assert made.kwargs["book"] == []
    assert (made.kwargs["opening_turns"], made.kwargs["opening_share"]) == (0, 0.5)
    assert [s["opening"] for s in chunk.summaries] == ["opening-0", "opening-0"]


def test_a_chunk_passes_its_book_and_opening_knobs(engine: object, net: AchillesNet) -> None:
    config = RunConfig().with_overrides(
        [
            "selfplay.games_per_chunk=1",
            "selfplay.threads=1",
            "selfplay.opening_turns=4",
            "selfplay.opening_temperature=2.0",
            "selfplay.opening_share=0.25",
            "selfplay.book=tiny",
            "selfplay.book_share=0.75",
        ]
    )
    book = [[[0, 3]], [[0, 5], [1, 0, 1]]]
    play_chunk(engine, net, config, 5, CPU, lambda: False, book)  # type: ignore[arg-type]
    made = engine.made[-1]  # type: ignore[attr-defined]
    assert made.kwargs["book"] == book
    assert (made.kwargs["opening_turns"], made.kwargs["opening_temperature"]) == (4, 2.0)
    assert (made.kwargs["opening_share"], made.kwargs["book_share"]) == (0.25, 0.75)
    assert "book" not in config.selfplay.engine_kwargs(), "the name is the trainer's"


def test_a_gumbel_chunk_passes_its_knobs_and_no_noise(engine: object, net: AchillesNet) -> None:
    config = RunConfig().with_overrides(
        [
            "selfplay.games_per_chunk=1",
            "selfplay.threads=1",
            "selfplay.gumbel=true",
            "selfplay.noise=false",
            "selfplay.gumbel_k=8",
            "selfplay.gumbel_c_scale=0.5",
        ]
    )
    config.check()
    play_chunk(engine, net, config, 5, CPU, lambda: False)  # type: ignore[arg-type]
    made = engine.made[-1]  # type: ignore[attr-defined]
    assert made.kwargs["gumbel"] is True
    assert made.kwargs["noise_weight"] is None
    assert (made.kwargs["gumbel_k"], made.kwargs["gumbel_c_scale"]) == (8, 0.5)
    assert (made.kwargs["gumbel_c_visit"], made.kwargs["gumbel_interior"]) == (50.0, True)
    assert made.kwargs["gumbel_noise"] is True


def test_chunks_get_their_own_seeds() -> None:
    seeds = {chunk_seed(run, chunk) for run in (1, 2) for chunk in range(100)}
    assert len(seeds) == 200
    assert chunk_seed(1, 0) == chunk_seed(1, 0)
