"""Opening books (design-gumbel 9), against the fake engine: the balanced openings that await a
move are kept, with both judges' values, and a book's openings reach the engine in its form."""

from __future__ import annotations

from pathlib import Path
from types import SimpleNamespace

import torch

from phalanx_train.book import BookSettings, engine_openings, make_book, network_values
from phalanx_train.model import AchillesNet
from phalanx_train.registry import Registry

CPU = torch.device("cpu")


def test_a_book_keeps_the_balanced_openings_that_await_a_move(
    home: Path, engine: SimpleNamespace
) -> None:
    # Six candidates: every third ends in a combat, and Diogenes values the rest at -0.5, 0.2, -0.4
    # and 0.3 (tests/fakes.py), so a window of 0.2 keeps the second alone, and one of 0.3 the fifth
    # too.
    registry = Registry(home)
    settings = BookSettings(
        name="tiny", rules="fake", candidates=6, plies=2, diogenes=7, window=0.2
    )
    book = make_book(engine, registry, settings)  # type: ignore[arg-type]
    assert (book["candidates"], book["awaiting_a_move"], book["kept"]) == (6, 4, 1)
    (kept,) = book["openings"]
    assert kept == {
        "decisions": [[0, 2], [0, 2]],
        "notation": "open-1",
        "position": "P1",
        "net": None,
        "diogenes": 0.2,
    }
    assert (book["plies"], book["diogenes"], book["window"], book["seed"]) == (2, 7, 0.2, 1)
    assert (book["name"], book["rules"], book["run"]) == ("tiny", "fake", None)
    assert registry.book("tiny") == book
    wider = make_book(engine, registry, BookSettings("wide", "fake", 6, 2, 7, 0.3))  # type: ignore[arg-type]
    assert [o["notation"] for o in wider["openings"]] == ["open-1", "open-4"]
    assert [o["diogenes"] for o in wider["openings"]] == [0.2, 0.3]
    assert engine_openings(wider) == [[[0, 2], [0, 2]], [[0, 5], [0, 5]]]
    assert engine_openings(None) == []
    assert engine_openings({"openings": []}) == []


def test_the_network_judges_too(home: Path, engine: SimpleNamespace, net: AchillesNet) -> None:
    # The network's value to Athens is its win chance less its loss chance for the side to act,
    # negated where Sparta acts; the fake encoding makes every position alike, so the two values
    # are each other's negative, and a position outside the window is dropped whatever Diogenes
    # says.
    values = network_values(engine, net, ["A M 1", "S M 2"], "fake", True, CPU)  # type: ignore[arg-type]
    assert len(values) == 2
    assert values[0] == -values[1]
    assert -1.0 <= values[0] <= 1.0
    assert network_values(engine, net, [], "fake", True, CPU) == []  # type: ignore[arg-type]
    registry = Registry(home)
    settings = BookSettings("judged", "fake", candidates=6, plies=1, diogenes=7, window=0.3)
    book = make_book(engine, registry, settings, net, True, CPU, run_id="run-1")  # type: ignore[arg-type]
    assert book["run"] == "run-1"
    kept = {o["notation"]: o for o in book["openings"]}
    assert set(kept) <= {"open-1", "open-4"}
    for opening in kept.values():
        assert opening["net"] is not None
        assert abs(opening["net"]) <= 0.3
    wide = make_book(engine, registry, BookSettings("w", "fake", 6, 1, 7, 2.0), net, True, CPU)  # type: ignore[arg-type]
    assert [o["notation"] for o in wide["openings"]] == ["open-0", "open-1", "open-3", "open-4"]
    assert all(o["net"] == wide["openings"][0]["net"] for o in wide["openings"]), "alike positions"
