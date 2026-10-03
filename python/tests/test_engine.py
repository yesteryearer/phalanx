"""The real engine through its Python module (design-achilles-v0.1 7): its tables and encoding agree
with the values the Rust tests work out by hand; its batches hold the positions its searches wait
on, laid out as the encoding and the fake engine lay them out; it refuses answers and settings it
cannot use; and one end-to-end run on the small board plays, trains, checkpoints, resumes, registers
its network and climbs a rung of the ladder."""

from __future__ import annotations

import math
from pathlib import Path
from typing import Any

import fakes
import numpy as np
import numpy.typing as npt
import pytest
import torch

engine: Any = pytest.importorskip("phalanx_train._engine")

from phalanx_train import checkpoint  # noqa: E402
from phalanx_train.cli import main  # noqa: E402
from phalanx_train.config import RunConfig  # noqa: E402
from phalanx_train.ladder import climb, crossover  # noqa: E402
from phalanx_train.model import AchillesNet, Board  # noqa: E402
from phalanx_train.registry import Registry  # noqa: E402
from phalanx_train.run import Limits, Session, load_weights  # noqa: E402

CPU = torch.device("cpu")

#: The small board: radius 2, three pieces a side, and one point wins.
SMALL = (
    "phalanx-custom:radius=2,pieces=3,row=2,attack=1,armor=0,health=4,first=2,breadth=1,depth=1,"
    "centre=2,points=1,rounds=60"
)
#: Its start, Athens to act: her pieces on a1, b1 and c1, tiles 0 to 2, and Sparta's on c5, d5 and
#: e5, tiles 16 to 18.
START = "A M 1 0-0 AHa1N4* AHb1N4* AHc1N4* SHc5S4* SHd5S4* SHe5S4*"

Floats = npt.NDArray[np.float32]


def even(batch: dict[str, Any]) -> tuple[Floats, Floats, Floats]:
    """The logits that make every position of a batch even and every option in it alike."""
    return (
        np.zeros(3 * batch["rows"], dtype=np.float32),
        np.zeros(len(batch["slots"]), dtype=np.float32),
        np.zeros(2 * len(batch["picks"]), dtype=np.float32),
    )


def serve_evenly(server: Any) -> list[dict[str, Any]]:
    """Serves ``server`` with even logits until it is done: every batch it handed over."""
    batches = []
    while (batch := server.take()) is not None:
        if batch["rows"]:
            server.answer(*even(batch))
            batches.append(batch)
    return batches


def first_draw(seed: int) -> int:
    """The first number of Vigna's SplitMix64 seeded with ``seed``: game i of a run seeded with s is
    seeded with ``first_draw(s + i)``."""
    mask = 2**64 - 1
    z = (seed + 0x9E3779B97F4A7C15) & mask
    z = ((z ^ (z >> 30)) * 0xBF58476D1CE4E5B9) & mask
    z = ((z ^ (z >> 27)) * 0x94D049BB133111EB) & mask
    return z ^ (z >> 31)


def same_arrays(batch: dict[str, Any], fake: dict[str, Any]) -> None:
    """Asserts that ``batch`` has the fake engine's arrays (tests/fakes.py), in kind and rank."""
    assert set(batch) == set(fake)
    assert isinstance(batch["rows"], int)
    for name, array in fake.items():
        if isinstance(array, np.ndarray):
            assert (batch[name].dtype, batch[name].ndim) == (array.dtype, array.ndim), name


def test_the_standard_layout() -> None:
    layout = engine.layout()
    assert (layout["tiles"], layout["slots"], layout["displacements"]) == (61, 6954, 218)
    assert (layout["tile_features"], layout["globals"], layout["per_tile"]) == (26, 13, 114)
    assert (layout["points_to_win"], layout["pieces_per_side"], layout["round_limit"]) == (
        5,
        11,
        60,
    )
    assert layout["latest_win"] == pytest.approx(0.988)
    assert (layout["tile_extras"], layout["global_extras"]) == ((18, 26), (4, 12))
    small = engine.layout(SMALL)
    assert (small["tiles"], small["slots"], small["displacements"]) == (19, 2166, 62)


def test_the_engine_defaults_to_rules_v4() -> None:
    # e4, facing NW behind e5, supports it under rules v2, but not under v3's same-facing rule,
    # which v4 keeps.
    turned_in = "A M 5 0-0 AHe4NW4 AHe5N4 SHi9S4"
    default, v2 = (engine.encode_position(turned_in, *r) for r in ((), ("phalanx-v2",)))
    assert not np.array_equal(default[0], v2[0])
    # Game 5's turn 32 of Diogenes v0.2 under v3: e5, its front walled, is struck twice on the
    # front and once on a side. Its damage range is 3 under v3's weakest direction, and 1 under
    # v4's per direction.
    flanked = (
        "S M 32 0-0 AHb1N4* AHc1N4* AHd1N4* AHc2NE4 AHd2N4* AHe2NW4 AHd3SE4 AHe4N2 AHe5N1 AHf5NW4 "
        "SHd5SE4 SHe6S3 SHf6S3 SHe7NE4 SHe8SE4* SHg8SW4 SHf9S4* SHg9S4* SHh9S4*"
    )
    default, v4, v3 = (
        engine.encode_position(flanked, *r) for r in ((), ("phalanx-v4",), ("phalanx-v3",))
    )
    assert np.array_equal(default[0], v4[0])
    assert not np.array_equal(default[0], v3[0])
    assert b"phalanx-v4" in engine.games_header()


def test_the_tables_match_the_rust_tests() -> None:
    geometry = engine.move_geometry()
    assert geometry.shape == (6954, 3)
    assert geometry[30 * 114].tolist() == [30, 30, 0], "e5 turned N"
    assert geometry[30 * 114 + 6 + 2].tolist() == [30, 31, 2], "e5-f5:SE"
    assert geometry[12].tolist() == [0, -1, 0], "a1 has no tile down-right"
    assert geometry[6953].tolist() == [60, -1, 5]
    table = engine.displacements()
    assert table.shape == (62, 62)
    assert (table[30, 31], table[30, 22], table[22, 30]) == (109, 125, 91)
    assert set(np.diag(table)[:61].tolist()) == {108}
    assert set(table[61].tolist()) == {217}


def test_the_encoding_matches_the_rust_tests() -> None:
    tiles, globals_ = engine.encode_position("A M 5 1-0 AHe5N4 SHe6S3*")
    assert tiles.shape == (61, 26)
    assert tiles.dtype == np.float32
    assert np.flatnonzero(tiles[30]).tolist() == [0, 12, 14, 15, 20]
    assert tiles[30, 20] == 0.25
    assert np.flatnonzero(tiles[38]).tolist() == [9, 13, 15, 17, 22, 23]
    assert globals_[[0, 2, 5, 12]].tolist() == pytest.approx([0.2, 5 / 120, 1.0, 1.0])
    plain, _ = engine.encode_position("A M 5 1-0 AHe5N4 SHe6S3*", extras=False)
    assert not plain[:, 18:].any()
    turned, _ = engine.encode_position("A M 5 1-0 AHe5N4 SHe6S3*", sym=3)
    assert np.flatnonzero(turned[30]).tolist() == [3, 12, 14, 15, 20], (
        "turned half a turn, e5 faces S"
    )
    with pytest.raises(ValueError, match="symmetry"):
        engine.encode_position("A M 5 1-0 AHe5N4 SHe6S3*", sym=12)
    with pytest.raises(ValueError, match="not a position"):
        engine.encode_position("nonsense")
    with pytest.raises(ValueError, match="not a ruleset id"):
        engine.layout("phalanx-v9")


@pytest.fixture(scope="module")
def one_game() -> tuple[dict[str, Any], bytes]:
    """One self-play game on the small board, every search full, served with even logits: its first
    batch, and its record."""
    games = engine.SelfPlay(
        games=1, threads=1, seed=4, rules=SMALL, full=4, quick=2, full_share=1.0
    )
    batches = serve_evenly(games)
    assert games.finished == 1
    data, failures = games.finish()
    assert failures == []
    return batches[0], data


def test_a_batch_holds_the_positions_the_searches_wait_on(
    one_game: tuple[dict[str, Any], bytes],
) -> None:
    first, data = one_game
    # The one game's first search asks about the start alone, as Athens sees it.
    assert first["rows"] == 1
    tiles, globals_ = engine.encode_position(START, SMALL)
    assert np.array_equal(first["tiles"], tiles[np.newaxis])
    assert np.array_equal(first["globals"], globals_[np.newaxis])
    assert first["tiles"][0, :, 18:].any(), "with the extras"
    # Its options are Athens' moves, each asked about once: every one starts from one of her
    # pieces, each piece may turn to the five facings it does not face, and every other move ends
    # on an empty tile of the board.
    geometry = engine.move_geometry(SMALL)
    slots = first["slots"].tolist()
    assert len(set(slots)) == len(slots)
    assert {int(geometry[s, 0]) for s in slots} == {0, 1, 2}
    turns = {s for s in slots if geometry[s, 0] == geometry[s, 1]}
    assert turns == {114 * tile + facing for tile in (0, 1, 2) for facing in range(1, 6)}
    assert not {int(geometry[s, 1]) for s in set(slots) - turns} & {-1, 0, 1, 2, 16, 17, 18}
    assert first["slot_rows"].tolist() == [0] * len(slots)
    assert first["picks"].shape == (0, 3)
    assert first["pick_rows"].tolist() == []
    same_arrays(first, fakes.inference_batch(1))
    (summary,) = engine.summaries(data, SMALL)
    assert first_draw(0) == 16_294_208_416_658_607_535, "Vigna's first number from 0"
    assert summary["seed"] == first_draw(4), "game 0 of a run seeded with 4"
    assert summary["would_resign"] is None, "resignation is off"


def test_the_store_keeps_each_lesson_as_the_encoding_says(
    one_game: tuple[dict[str, Any], bytes],
) -> None:
    first, data = one_game
    (summary,) = engine.summaries(data, SMALL)
    store = engine.Store(seed=2, rules=SMALL, start=1_000)
    assert store.add(data) == summary["samples"]
    assert (len(store), store.total, store.games) == (summary["samples"], summary["samples"], 1)
    # Every search was full, so the first lesson is the start's, with every one of Athens' moves,
    # and its value is how the game ended for her.
    row = store.batch_of([(0, 0)])
    assert (row["rows"], row["kind"].tolist()) == (1, [0])
    assert row["value"].tolist() == [{"athens": 0, None: 1, "sparta": 2}[summary["winner"]]]
    tiles, globals_ = engine.encode_position(START, SMALL)
    assert np.array_equal(row["tiles"], tiles[np.newaxis])
    assert np.array_equal(row["globals"], globals_[np.newaxis])
    assert row["move_slots"].tolist() == first["slots"].tolist()
    assert row["move_rows"].tolist() == [0] * len(first["slots"])
    same_arrays(row, fakes.training_batch(2, np.random.default_rng(0)))
    # Symmetry 3, half a turn, turns the start as the encoding does; a position the window does not
    # hold is left out.
    turned = store.batch_of([(0, 3)])
    assert np.array_equal(turned["tiles"], engine.encode_position(START, SMALL, sym=3)[0][None])
    assert store.batch_of([(10**6, 0)])["rows"] == 0
    with pytest.raises(ValueError, match="a symmetry is 0 to 11"):
        store.batch_of([(0, 12)])
    # The batch generator's state, saved and restored, draws the same batch again.
    state = store.rng_state
    drawn = store.batch(4)
    store.rng_state = state
    again = store.batch(4)
    assert drawn["rows"] == again["rows"] == 4
    for name, array in drawn.items():
        if isinstance(array, np.ndarray):
            assert np.array_equal(array, again[name]), name


def test_batches_are_taken_and_answered_in_turn() -> None:
    games = engine.SelfPlay(games=1, threads=1, seed=5, rules=SMALL, full=4, quick=2)
    with pytest.raises(ValueError, match="wait_ms is a time of 0 or more"):
        games.take(8, -1.0)
    with pytest.raises(RuntimeError, match="no batch is waiting for an answer"):
        games.answer(*even({"rows": 0, "slots": [], "picks": []}))
    batch = games.take(8, 10_000.0)
    assert batch["rows"] == 1
    with pytest.raises(RuntimeError, match="answer the batch taken before taking another"):
        games.take(8, 10_000.0)
    values, moves, picks = even(batch)
    with pytest.raises(ValueError, match="does not fit the batch"):
        games.answer(values, moves[1:], picks)
    # The batch was dropped, so its game ended unanswered, and with it the run.
    assert games.take(8, 10_000.0) is None
    assert games.finished == 0
    assert games.finish() == (b"", [])
    with pytest.raises(RuntimeError, match="this has finished"):
        games.take()
    with pytest.raises(RuntimeError, match="this has finished"):
        games.finish()
    games.stop()


def test_a_stop_abandons_the_games() -> None:
    games = engine.SelfPlay(games=2, threads=2, seed=1, rules=SMALL, full=4, quick=2)
    games.stop()
    assert games.take() is None
    assert games.finished == 0
    assert games.finish() == (b"", [])


@pytest.mark.parametrize(
    ("knobs", "message"),
    [
        ({"first_play": "late"}, 'first_play is "fixed" or "reduced", not "late"'),
        ({"full": 0}, "a search needs at least one simulation"),
        ({"quick": 0}, "a search needs at least one simulation"),
        ({"purify": 1.5}, "a share lies from 0 to 1"),
        ({"noise_weight": 2.0}, "the noise's weight lies from 0 to 1"),
        ({"noise_alpha": 0.0}, "its concentration above 0"),
        ({"resign_threshold": 2.0}, "resignation's threshold and share lie from 0 to 1"),
    ],
)
def test_settings_self_play_cannot_use_are_refused(knobs: dict[str, Any], message: str) -> None:
    with pytest.raises(ValueError, match=message):
        engine.SelfPlay(games=1, threads=1, seed=1, rules=SMALL, **knobs)


def test_bytes_and_windows_the_store_cannot_use_are_refused() -> None:
    with pytest.raises(ValueError, match="the window's alpha is above 0 and its beta 0 or more"):
        engine.Store(seed=1, alpha=0.0)
    with pytest.raises(ValueError, match="the window's alpha is above 0 and its beta 0 or more"):
        engine.Store(seed=1, beta=-1.0)
    with pytest.raises(ValueError, match="the bytes end inside a game"):
        engine.summaries(b"junk", SMALL)
    with pytest.raises(ValueError, match="the bytes end inside a game"):
        engine.Store(seed=1, rules=SMALL).add(b"junk")
    with pytest.raises(ValueError, match="not a game file"):
        engine.Store(seed=1, rules=SMALL).load(b"junk")


def test_every_knob_reaches_the_games() -> None:
    games = engine.SelfPlay(
        games=1,
        threads=1,
        seed=6,
        rules=SMALL,
        extras=False,
        full=4,
        quick=2,
        full_share=0.5,
        noise_alpha=0.3,
        noise_per_option=False,
        noise_on_quick=True,
        noise_on_picks=True,
        picks_full=False,
        sample_turns=2,
        purify=0.2,
        resign_threshold=0.05,
        resign_played_out=1.0,
        c_init=2.0,
        c_base=100.0,
        even_share=0.5,
        table_limit=8,
        first_play="reduced",
        first_play_value=0.2,
    )
    batches = serve_evenly(games)
    # Without the extras, their features and numbers are 0 in every position asked about.
    assert batches
    for batch in batches:
        assert not batch["tiles"][:, :, 18:].any()
        assert not batch["globals"][:, 4:12].any()
    data, failures = games.finish()
    assert failures == []
    assert len(engine.summaries(data, SMALL)) == 1


def test_the_gumbel_rules_play_and_leave_improved_lessons() -> None:
    # Under the Gumbel root every full search's lesson is the improved policy: the summaries'
    # sharpness counts them, and a target's entropy is at most the uniform one over the legal moves.
    games = engine.SelfPlay(
        games=2,
        threads=2,
        seed=8,
        rules=SMALL,
        full=4,
        quick=2,
        full_share=1.0,
        noise_weight=None,
        gumbel=True,
        gumbel_k=2,
    )
    serve_evenly(games)
    data, failures = games.finish()
    assert failures == []
    summaries = engine.summaries(data, SMALL)
    assert len(summaries) == 2
    for summary in summaries:
        athens, sparta = summary["sharpness"]["athens"], summary["sharpness"]["sparta"]
        assert athens["lessons"] + sparta["lessons"] > 0
        for side in (athens, sparta):
            if side["lessons"]:
                assert 0.0 <= side["target_entropy"] / side["lessons"] <= math.log(2166)
                assert 0.0 < side["top_target"] / side["lessons"] <= 1.0
    store = engine.Store(seed=1, rules=SMALL, start=100)
    added = store.add(data)
    assert added == sum(s["samples"] for s in summaries)
    rows = store.batch_of([(0, 0)])
    assert rows["kind"].tolist() == [0]
    assert rows["move_targets"].sum() == pytest.approx(1.0, abs=1e-5), "a policy sums to 1"
    # Noise under the Gumbel root, and constants that are not constants, are refused.
    with pytest.raises(ValueError, match="takes no root noise"):
        engine.SelfPlay(games=1, threads=1, seed=1, rules=SMALL, gumbel=True)
    with pytest.raises(ValueError, match="Gumbel constants"):
        engine.SelfPlay(
            games=1, threads=1, seed=1, rules=SMALL, noise_weight=None, gumbel=True, gumbel_k=0
        )
    with pytest.raises(ValueError, match="Gumbel constants"):
        engine.Ladder(
            rungs=[2], pairs=1, seed=1, threads=1, rules=SMALL, gumbel=True, gumbel_c_scale=0.0
        )


def test_the_ladder_climbs_with_the_gumbel_rules() -> None:
    ladder = engine.Ladder(
        rungs=[2], pairs=1, seed=3, threads=2, rules=SMALL, simulations=4, gumbel=True, gumbel_k=2
    )
    serve_evenly(ladder)
    (rung,) = ladder.finish()
    assert rung["simulations"] == 2
    assert [side for side, _, _, _ in rung["games"]] == ["athens", "sparta"]
    assert sum(rung["results"]) == 2


def test_random_openings_are_legal_and_say_what_they_reach() -> None:
    openings = engine.random_openings(SMALL, seed=1, plies=2, count=6)
    assert len(openings) == 6
    assert openings == engine.random_openings(SMALL, 1, 2, 6), "the seed decides"
    for opening in openings:
        assert set(opening) == {"decisions", "notation", "position", "awaits_move"}
        assert 1 <= len(opening["decisions"]) <= 2
        assert all(len(d) == 2 and d[0] == 0 for d in opening["decisions"]), "moves, no combat"
        assert len(opening["notation"].split(" ")) == len(opening["decisions"])
        # After two plies it is Athens' third turn, unless the game ended there.
        assert opening["awaits_move"] == opening["position"].startswith("A M 3")
        engine.encode_position(opening["position"], SMALL)
    # One ply is Athens' first move, after which Sparta acts; no plies leave the start.
    for opening in engine.random_openings(SMALL, seed=1, plies=1, count=6):
        assert opening["position"].startswith("S M 2")
        assert opening["awaits_move"]
    (none,) = engine.random_openings(SMALL, seed=1, plies=0, count=1)
    assert none == {"decisions": [], "notation": "", "position": START, "awaits_move": True}


def test_diogenes_values_positions_on_rust_threads() -> None:
    values = engine.diogenes_values([START, START], SMALL, simulations=50, threads=2, seed=1)
    assert len(values) == 2
    assert all(-1.0 < v < 1.0 for v in values)
    assert values == engine.diogenes_values([START, START], SMALL, 50, 2, 1), "the seeds decide"
    # Position i draws from seed + i, so a list's values are each its own.
    assert values[0] == engine.diogenes_values([START], SMALL, 50, 1, 1)[0]
    assert values[1] == engine.diogenes_values([START], SMALL, 50, 1, 2)[0]
    assert engine.diogenes_values([], SMALL) == []
    with pytest.raises(ValueError, match="is not a position"):
        engine.diogenes_values(["junk"], SMALL)


def test_a_book_opens_self_play_and_the_ladder() -> None:
    # Two one-move openings: every game starts with one of them, which its record keeps as its first
    # decision, so its summary's opening names it.
    openings = engine.random_openings(SMALL, seed=4, plies=1, count=2)
    book = [o["decisions"] for o in openings]
    first = {o["notation"] for o in openings}
    games = engine.SelfPlay(
        games=4, threads=2, seed=2, rules=SMALL, full=4, quick=2, book=book, book_share=1.0
    )
    serve_evenly(games)
    data, failures = games.finish()
    assert failures == []
    summaries = engine.summaries(data, SMALL)
    assert len(summaries) == 4
    assert all(s["opening"].split(" ")[0] in first for s in summaries)
    # Varied openings draw the first turns from the prior: the games finish all the same.
    varied = engine.SelfPlay(
        games=2,
        threads=2,
        seed=2,
        rules=SMALL,
        full=4,
        quick=2,
        opening_turns=2,
        opening_share=1.0,
        opening_temperature=1.0,
    )
    serve_evenly(varied)
    data, failures = varied.finish()
    assert failures == []
    assert len(engine.summaries(data, SMALL)) == 2
    # The ladder plays a pair from each opening at every rung.
    ladder = engine.Ladder(
        rungs=[2], pairs=1, seed=3, threads=2, rules=SMALL, simulations=2, book=book
    )
    serve_evenly(ladder)
    (rung,) = ladder.finish()
    assert [side for side, _, _, _ in rung["games"]] == ["athens", "sparta", "athens", "sparta"]
    assert sum(rung["results"]) == 4
    assert all(turns >= 2 for _, _, _, turns in rung["games"])


def test_a_book_opening_may_hold_a_pick() -> None:
    # Seed 23's six random plies on the small board end with a joint pick, written as the Rust
    # test pins it (crates/phalanx-learn/tests/book.rs): Athens with nothing to pick, Sparta's e3
    # striking d3. The pick goes to Python as [1, athens, sparta] and comes back the same way: a
    # game from the book plays it, so it is not refused, and the ladder starts from the position
    # after it.
    (opening,) = engine.random_openings(SMALL, seed=23, plies=6, count=1)
    assert opening["notation"] == "c1-d3:N d5-c3:SW a1:SE e5-e3:SW b1-d2:NW [A:|S: e3>d3]"
    assert opening["decisions"][5] == [1, 0, 1]
    assert opening["awaits_move"]
    assert opening["position"].startswith("S M 6 0-0 ")
    games = engine.SelfPlay(
        games=1,
        threads=1,
        seed=2,
        rules=SMALL,
        full=4,
        quick=2,
        book=[opening["decisions"]],
        book_share=1.0,
    )
    serve_evenly(games)
    data, failures = games.finish()
    assert failures == []
    (summary,) = engine.summaries(data, SMALL)
    assert summary["decisions"] >= 6
    assert summary["turns"] >= 6
    assert summary["opening"] == "c1-d3:N d5-c3:SW a1:SE e5-e3:SW"
    ladder = engine.Ladder(
        rungs=[2],
        pairs=1,
        seed=1,
        threads=2,
        rules=SMALL,
        simulations=2,
        book=[opening["decisions"]],
    )
    serve_evenly(ladder)
    (rung,) = ladder.finish()
    assert [side for side, _, _, _ in rung["games"]] == ["athens", "sparta"]
    assert all(turns >= 6 for _, _, _, turns in rung["games"])


def test_books_and_openings_the_engine_cannot_use_are_refused() -> None:
    plain = {"games": 1, "threads": 1, "seed": 1, "rules": SMALL}
    with pytest.raises(ValueError, match=r"a decision is \[0, action\] or \[1, athens, sparta\]"):
        engine.SelfPlay(**plain, book=[[[2, 0]]])
    with pytest.raises(ValueError, match="no action has the index 65535"):
        engine.SelfPlay(**plain, book=[[[0, 65535]]])
    with pytest.raises(ValueError, match="a book holds at least one opening of at least one"):
        engine.SelfPlay(**plain, book=[[]])
    with pytest.raises(ValueError, match="an opening's share lies from 0 to 1 and its temperature"):
        engine.SelfPlay(**plain, opening_turns=2, opening_temperature=0.0)
    with pytest.raises(ValueError, match="no action has the index"):
        engine.Ladder(rungs=[2], pairs=1, seed=1, threads=1, rules=SMALL, book=[[[0, 65535]]])
    # An opening the rules refuse, Athens' first move played again on Sparta's turn, stops the
    # ladder before it starts.
    (opening,) = engine.random_openings(SMALL, seed=1, plies=1, count=1)
    twice = opening["decisions"] * 2
    ladder = engine.Ladder(
        rungs=[2], pairs=1, seed=1, threads=1, rules=SMALL, simulations=2, book=[twice]
    )
    serve_evenly(ladder)
    with pytest.raises(RuntimeError, match=r"the ladder stopped: Book\(0\)"):
        ladder.finish()


def test_the_ladder_is_served_as_self_play_is() -> None:
    ladder = engine.Ladder(rungs=[2], pairs=1, seed=3, threads=2, rules=SMALL, simulations=2)
    serve_evenly(ladder)
    (rung,) = ladder.finish()
    assert rung["simulations"] == 2
    # One pair: Achilles once from each side, and the tally is his games'.
    games = rung["games"]
    assert [side for side, _, _, _ in games] == ["athens", "sparta"]
    results = [0, 0, 0]
    by_side = [[0, 0, 0], [0, 0, 0]]
    scores = []
    for side, winner, _, _ in games:
        result = 1 if winner is None else (0 if winner == side else 2)
        results[result] += 1
        by_side[int(side == "sparta")][result] += 1
        scores.append(1.0 - result / 2)
    assert (rung["results"], rung["by_side"]) == (results, by_side)
    reasons = [reason for _, _, reason, _ in games]
    assert rung["endings"] == [reasons.count(r) for r in ("centre", "annihilation", "round-limit")]
    assert rung["drawn"] == sum(w is None and r == "round-limit" for _, w, r, _ in games)
    assert rung["mean_length"] == sum(turns for _, _, _, turns in games) / 2
    # A win scores 1 and a draw ½; the range is 1.96 standard errors, from the sample variance of
    # the two games' scores.
    score = sum(scores) / 2
    assert rung["score"] == score
    variance = sum((s - score) ** 2 for s in scores) / (2 - 1)
    assert rung["interval"] == pytest.approx(1.96 * math.sqrt(variance / 2))
    with pytest.raises(RuntimeError, match="this has finished"):
        ladder.finish()


def test_a_stopped_ladder_says_so() -> None:
    ladder = engine.Ladder(rungs=[2], pairs=1, seed=3, threads=2, rules=SMALL, simulations=2)
    ladder.stop()
    assert ladder.take() is None
    with pytest.raises(RuntimeError, match="the ladder stopped"):
        ladder.finish()


def test_self_play_is_served_and_its_games_stored() -> None:
    board = Board.from_engine(engine, SMALL)
    torch.manual_seed(0)
    net = AchillesNet(
        RunConfig().with_overrides(["net.layers=1", "net.width=8", "net.heads=2"]).net, board
    )
    games = engine.SelfPlay(games=3, threads=2, seed=4, rules=SMALL, full=4, quick=2)
    from phalanx_train.selfplay import serve

    served = serve(games, net, CPU, 16, 2.0, lambda: False)
    assert served.batches > 0
    assert not served.stopped
    data, failures = games.finish()
    assert failures == []
    summaries = engine.summaries(data, SMALL)
    assert len(summaries) == 3
    assert {s["reason"] for s in summaries} <= {"centre", "annihilation", "round-limit"}
    store = engine.Store(seed=1, rules=SMALL, start=10)
    added = store.add(data)
    assert added == sum(s["samples"] for s in summaries)
    assert store.games == 3
    batch = store.batch(5)
    assert batch["rows"] == 5
    assert batch["tiles"].shape == (5, 19, 26)
    assert batch["survival"].shape == (5, 19)
    assert batch["move_slots"].shape == batch["move_targets"].shape
    # A games file loads whole, and its games come back the same.
    whole = engine.games_header(SMALL) + data
    again = engine.Store(seed=1, rules=SMALL, start=10)
    assert again.load(whole) == (added, False)
    assert again.load(whole[:-3]) == (added - summaries[-1]["samples"], True)
    with pytest.raises(ValueError, match="under"):
        engine.Store(seed=1).load(whole)
    with pytest.raises(RuntimeError, match="finished"):
        games.take()


def test_a_small_run_end_to_end(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    home = tmp_path / "home"
    monkeypatch.setenv("PHALANX_HOME", str(home))
    tiny = [
        f"rules={SMALL}",
        "net.layers=1",
        "net.width=8",
        "net.heads=2",
        "net.feedforward=16",
        "selfplay.full=4",
        "selfplay.quick=2",
        "selfplay.full_share=1.0",
        "selfplay.games_per_chunk=2",
        "selfplay.threads=2",
        "selfplay.batch=8",
        "train.batch=4",
        "train.min_positions=0",
        "train.device=cpu",
        "ladder.rungs=[3]",
        "ladder.pairs=1",
        "ladder.threads=2",
        "ladder.simulations=4",
    ]
    registry = Registry(home)
    run = registry.new_run(RunConfig().with_overrides(tiny), "e2e")
    session = Session(run, on=CPU)
    assert session.loop(Limits(games=2)) == "limit"
    assert session.counters["games"] == 2
    assert session.trainer.steps > 0
    steps = session.trainer.steps
    resumed = Session(run, on=CPU)
    assert resumed.counters["games"] == 2
    assert resumed.trainer.steps == steps
    assert resumed.loop(Limits(games=2)) == "limit"
    assert resumed.counters["games"] == 4
    assert len(run.game_files()) == 2
    # Registered as Achilles v0.1, its network climbs the ladder's one rung: a pair of games.
    assert main(["register", run.id]) == 0
    card = registry.card("v0.1")
    assert (card.games, card.run) == (4, run.id)
    model = load_weights(home / card.weights, engine, CPU)
    rungs = climb(engine, model, run.config(), CPU, lambda: False)
    assert [r["simulations"] for r in rungs] == [3]
    assert sum(rungs[0]["results"]) == 2
    assert [g[0] for g in rungs[0]["games"]] == ["athens", "sparta"]
    assert crossover(rungs) is None, "one rung places nobody"
    assert main(["ladder", "v0.1"]) == 0
    assert registry.card("v0.1").ladder is not None
    # A book from the run's network and Diogenes (design-gumbel 9): with a window of 1 every
    # one-move opening is kept, and the ladder then plays a pair from each.
    made = [
        "book", "--name", "e2e", "--run", run.id, "--count", "3", "--plies", "1",
        "--diogenes", "20", "--window", "1.0", "--threads", "2",
    ]  # fmt: skip
    assert main(made) == 0
    book = registry.book("e2e")
    assert (book["run"], book["candidates"], book["kept"]) == (run.id, 3, 3)
    assert all(o["net"] is not None and abs(o["diogenes"]) <= 1.0 for o in book["openings"])
    assert main(["ladder", "v0.1", "--book", "e2e", "--pairs", "1"]) == 0
    (rung,) = registry.card("v0.1").ladder or []
    assert (rung["book"], len(rung["games"])) == ("e2e", 6)
    # A new run from its network, through the command line (design-gumbel M9), under the Gumbel
    # preset: its first checkpoint holds the registered network, its counters start at 0, and it
    # plays on.
    sets = [arg for knob in tiny for arg in ("--set", knob)]
    started = ["run", "--preset", "gumbel", "--name", "from-e2e", "--from", run.id, "--games", "2"]
    opened = ["--set", "selfplay.book=e2e", "--set", "selfplay.book_share=1.0"]
    assert main([*started, *sets, *opened]) == 0
    (child,) = [r for r in registry.all_runs() if r.id.endswith("-gumbel-from-e2e")]
    state = child.state()
    assert state["from"]["run"] == run.id
    assert state["from"]["games"] == 4
    assert state["games"] == 2
    assert state["steps"] > 0
    assert child.config().selfplay.gumbel
    assert not child.config().selfplay.noise
    events = [line["event"] for line in child.read_log()]
    assert events[:2] == ["from", "start"]
    chunk = next(line for line in child.read_log() if line["event"] == "chunk")
    assert chunk["lessons_athens"] + chunk["lessons_sparta"] > 0
    assert 1 <= chunk["openings"] <= 2
    assert chunk["target_entropy_athens"] is None or chunk["target_entropy_athens"] >= 0.0
    latest = torch.load(
        child.checkpoints / checkpoint.LATEST, map_location="cpu", weights_only=False
    )
    assert latest["counters"]["games"] == 2
