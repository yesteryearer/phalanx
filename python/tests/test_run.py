"""A training run (design-achilles-v0.1 5.1, 5.3, N15), against the fake engine: chunks of games are
kept as files and trained on; limits and stops checkpoint and end the session; and a run stopped and
resumed ends exactly where an unbroken run does."""

from __future__ import annotations

import itertools
from pathlib import Path
from types import SimpleNamespace

import pytest
import torch
from fakes import SelfPlay

from phalanx_train import checkpoint
from phalanx_train.config import RunConfig
from phalanx_train.registry import Registry, Run
from phalanx_train.run import Limits, Session

CPU = torch.device("cpu")

#: A tiny run: two games a chunk, batches of four, training from the first position.
TINY = [
    "net.layers=1",
    "net.width=8",
    "net.heads=2",
    "net.feedforward=16",
    "selfplay.games_per_chunk=2",
    "selfplay.threads=2",
    "train.batch=4",
    "train.min_positions=0",
    "train.snapshot_every=2",
    "train.planned_steps=100",
]


def new_run(home: Path, *extra: str) -> Run:
    config = RunConfig().with_overrides([*TINY, *extra])
    return Registry(home).new_run(config)


def weights(session: Session) -> list[torch.Tensor]:
    return [p.detach().clone() for p in session.trainer.model.parameters()]


def test_chunks_are_kept_and_trained_on(home: Path, engine: SimpleNamespace) -> None:
    run = new_run(home)
    session = Session(run, engine=engine, on=CPU)  # type: ignore[arg-type]
    assert session.loop(Limits(games=4)) == "limit"
    # Two chunks of two games, three positions each: 6 positions a chunk, trained on 4 × 6 / 4 = 6
    # steps.
    assert [p.name for p in run.game_files()] == ["chunk-000001.bin", "chunk-000002.bin"]
    assert run.game_files()[0].read_bytes() == b"HEADGG"
    assert session.counters == {"chunks": 2, "games": 4, "steps": 12}
    assert session.trainer.snapshots == 6
    assert session.store.total == 12
    state = run.state()
    assert (state["games"], state["steps"], state["positions"], state["checkpoint"]) == (
        4,
        12,
        12,
        "latest.pt",
    )
    events = [line["event"] for line in run.read_log()]
    assert events == ["start", "chunk", "train", "chunk", "train", "limit"]
    chunk = run.read_log()[1]
    assert (chunk["games"], chunk["athens"], chunk["sparta"], chunk["positions"]) == (2, 1, 1, 6)
    assert chunk["batches"] == 2
    assert chunk["mean_batch"] == 2.0


def test_training_waits_for_enough_positions(home: Path, engine: SimpleNamespace) -> None:
    run = new_run(home, "train.min_positions=10")
    session = Session(run, engine=engine, on=CPU)  # type: ignore[arg-type]
    session.loop(Limits(games=4))
    # The first chunk leaves 6 positions, under 10; the second 12.
    assert session.counters["steps"] == 6


def test_a_stop_before_a_chunk_checkpoints_and_ends(home: Path, engine: SimpleNamespace) -> None:
    run = new_run(home)
    run.request_stop()
    session = Session(run, engine=engine, on=CPU)  # type: ignore[arg-type]
    assert session.loop(Limits()) == "stopped"
    assert run.game_files() == []
    assert (run.checkpoints / checkpoint.LATEST).exists()


def test_a_stop_during_a_chunk_keeps_the_finished_games(
    home: Path, engine: SimpleNamespace, monkeypatch: pytest.MonkeyPatch
) -> None:
    run = new_run(home, "selfplay.games_per_chunk=5")
    answer = SelfPlay.answer

    def answer_then_stop(self: SelfPlay, *arrays: object) -> None:
        answer(self, *arrays)  # type: ignore[arg-type]
        run.request_stop()

    monkeypatch.setattr(SelfPlay, "answer", answer_then_stop)
    session = Session(run, engine=engine, on=CPU)  # type: ignore[arg-type]
    assert session.loop(Limits()) == "stopped"
    # The first batch was answered, then the stop: one game finished of five, and no training.
    assert run.game_files()[0].read_bytes() == b"HEADG"
    assert session.counters == {"chunks": 1, "games": 1, "steps": 0}


def test_a_resumed_run_ends_where_an_unbroken_one_does(home: Path) -> None:
    import fakes

    unbroken = new_run(home / "a")
    whole = Session(unbroken, engine=fakes.engine(), on=CPU)  # type: ignore[arg-type]
    whole.loop(Limits(games=8))
    broken = new_run(home / "b")
    first = Session(broken, engine=fakes.engine(), on=CPU)  # type: ignore[arg-type]
    assert first.loop(Limits(games=4)) == "limit"
    second = Session(broken, engine=fakes.engine(), on=CPU)  # type: ignore[arg-type]
    assert second.counters == {"chunks": 2, "games": 4, "steps": 12}, (
        "from the files and the checkpoint"
    )
    assert second.store.total == 12, "the games files reloaded"
    assert second.loop(Limits(games=4)) == "limit"
    assert second.counters == whole.counters
    assert second.store.rng_state == whole.store.rng_state
    for mine, theirs in zip(weights(second), weights(whole), strict=True):
        assert torch.equal(mine, theirs)
    for mine, theirs in zip(
        second.trainer.average.parameters(), whole.trainer.average.parameters(), strict=True
    ):
        assert torch.equal(mine, theirs)


def test_the_hand_over_gives_self_play_the_average(home: Path, engine: SimpleNamespace) -> None:
    # Every look at the clock finds 50 minutes gone: the hand-over is due after the first chunk.
    ticks = itertools.count(0.0, 3000.0)
    run = new_run(home, "train.handover_minutes=50")
    session = Session(run, engine=engine, on=CPU, clock=lambda: next(ticks))  # type: ignore[arg-type]
    session.loop(Limits(games=2))
    events = [line["event"] for line in run.read_log()]
    assert "hand-over" in events
    for playing, average in zip(
        session.playing.parameters(), session.trainer.average.parameters(), strict=True
    ):
        assert torch.equal(playing, average)
