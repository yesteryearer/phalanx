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
    # Each side's sharpness over the chunk: the fake's two games, each of two Athenian lessons and
    # one Spartan.
    assert (chunk["lessons_athens"], chunk["lessons_sparta"]) == (4, 2)
    assert (chunk["target_entropy_athens"], chunk["target_entropy_sparta"]) == (0.5, 0.5)
    assert (chunk["visit_entropy_athens"], chunk["top_target_sparta"]) == (0.6, 0.7)
    # The fake's two games open alike: one distinct opening in the chunk (design-gumbel 9), not two.
    assert chunk["openings"] == 1
    assert session.book == []


def test_a_run_with_a_book_plays_from_it(home: Path, engine: SimpleNamespace) -> None:
    registry = Registry(home)
    registry.save_book("tiny", {"name": "tiny", "openings": [{"decisions": [[0, 3]]}]})
    run = new_run(home, "selfplay.book=tiny", "selfplay.book_share=1.0")
    session = Session(run, engine=engine, on=CPU)  # type: ignore[arg-type]
    assert session.book == [[[0, 3]]]
    assert session.loop(Limits(games=2)) == "limit"
    made = engine.made[-1]
    assert made.kwargs["book"] == [[[0, 3]]]
    assert made.kwargs["book_share"] == 1.0
    with pytest.raises(ValueError, match="no book 'missing'"):
        Session(new_run(home, "selfplay.book=missing"), engine=engine, on=CPU)  # type: ignore[arg-type]


def test_the_sharpness_of_a_chunk_without_lessons_is_none() -> None:
    from phalanx_train.run import sharpness_numbers

    assert sharpness_numbers([]) == {
        "lessons_athens": 0,
        "target_entropy_athens": None,
        "visit_entropy_athens": None,
        "top_target_athens": None,
        "lessons_sparta": 0,
        "target_entropy_sparta": None,
        "visit_entropy_sparta": None,
        "top_target_sparta": None,
    }
    without = [{"winner": "athens"}]
    assert sharpness_numbers(without)["lessons_athens"] == 0, "a summary without the figures"
    one = [{"sharpness": {"athens": {"lessons": 2, "target_entropy": 3.0, "visit_entropy": 1.0,
                                     "top_target": 1.0},
                          "sparta": {"lessons": 0, "target_entropy": 0.0, "visit_entropy": 0.0,
                                     "top_target": 0.0}}}]  # fmt: skip
    numbers = sharpness_numbers(one)
    assert (numbers["target_entropy_athens"], numbers["target_entropy_sparta"]) == (1.5, None)


def test_a_run_can_start_from_another_runs_network(home: Path) -> None:
    import fakes

    source = new_run(home / "a")
    trained = Session(source, engine=fakes.engine(), on=CPU)  # type: ignore[arg-type]
    assert trained.loop(Limits(games=2)) == "limit"
    assert trained.counters["steps"] > 0
    fresh = new_run(home / "b")
    session = Session(fresh, engine=fakes.engine(), on=CPU)  # type: ignore[arg-type]
    counters = session.adopt(source)
    assert counters == trained.counters
    for mine, theirs in zip(weights(session), weights(trained), strict=True):
        assert torch.equal(mine, theirs)
    for mine, theirs in zip(
        session.trainer.average.parameters(), trained.trainer.average.parameters(), strict=True
    ):
        assert torch.equal(mine, theirs)
    for playing, average in zip(
        session.playing.parameters(), session.trainer.average.parameters(), strict=True
    ):
        assert torch.equal(playing, average), "self-play gets the average"
    assert session.counters == {"chunks": 0, "games": 0, "steps": 0}, "the counters are its own"
    assert len(session.store) == 0
    assert session.trainer.steps == 0
    assert not session.trainer.optimizer.state, "a fresh optimizer"
    state = fresh.state()
    assert state["from"] == {"run": source.id, **trained.counters}
    assert (fresh.checkpoints / checkpoint.LATEST).exists()
    events = [line["event"] for line in fresh.read_log()]
    assert events == ["from"]
    # Resumed, it still starts from the adopted network.
    again = Session(fresh, engine=fakes.engine(), on=CPU)  # type: ignore[arg-type]
    for mine, theirs in zip(weights(again), weights(trained), strict=True):
        assert torch.equal(mine, theirs)
    assert again.counters == {"chunks": 0, "games": 0, "steps": 0}


def test_starting_from_a_run_without_a_checkpoint_is_refused(home: Path) -> None:
    import fakes

    empty = new_run(home / "a")
    fresh = new_run(home / "b")
    session = Session(fresh, engine=fakes.engine(), on=CPU)  # type: ignore[arg-type]
    with pytest.raises(ValueError, match="no checkpoint"):
        session.adopt(empty)
    # A network of another size does not fit.
    other = new_run(home / "c", "net.width=16")
    trained = Session(other, engine=fakes.engine(), on=CPU)  # type: ignore[arg-type]
    trained.loop(Limits(games=2))
    with pytest.raises(ValueError, match="does not fit"):
        session.adopt(other)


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
