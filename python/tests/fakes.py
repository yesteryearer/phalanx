"""A fake of the Rust engine at its seam (design-achilles-v0.1 7): the same calls and array shapes
on a made-up board of three tiles, so that serving, the run loop and checkpoints are tested without
it."""

from __future__ import annotations

from dataclasses import dataclass, field
from types import SimpleNamespace
from typing import Any

import numpy as np

TILES = 3
FEATURES = 26
GLOBALS = 13
#: Four slots: tile 0 to 1 facing N, tile 1 to 2 facing S, tile 2 off the board facing NW, tile 0
#: turned NE.
GEOMETRY = np.array([[0, 1, 0], [1, 2, 3], [2, -1, 5], [0, 0, 1]], dtype=np.int64)
#: The tiles lie in a row: offsets -2 to 2 are ids 0 to 4, and the whole-board token's pairs id 5.
DISPLACEMENTS = np.array([[2, 3, 4, 5], [1, 2, 3, 5], [0, 1, 2, 5], [5, 5, 5, 5]], dtype=np.int64)


def layout(rules: str = "fake") -> dict[str, Any]:
    return {
        "tiles": TILES,
        "slots": len(GEOMETRY),
        "displacements": 6,
        "tile_features": FEATURES,
        "globals": GLOBALS,
        "per_tile": 114,
        "points_to_win": 1,
        "pieces_per_side": 2,
        "round_limit": 60,
        "latest_win": 0.988,
    }


def move_geometry(rules: str = "fake") -> np.ndarray:
    return GEOMETRY.copy()


def displacements(rules: str = "fake") -> np.ndarray:
    return DISPLACEMENTS.copy()


def games_header(rules: str = "fake") -> bytes:
    return b"HEAD"


#: Each fake game's sharpness: two Athenian lessons whose entropies sum to 1.0 and 1.2 and top
#: targets to 1.4, and one Spartan lesson at 0.5, 0.6 and 0.7, so a chunk's means are 0.5, 0.6 and
#: 0.7 for both sides.
SHARPNESS = {
    "athens": {"lessons": 2, "target_entropy": 1.0, "visit_entropy": 1.2, "top_target": 1.4},
    "sparta": {"lessons": 1, "target_entropy": 0.5, "visit_entropy": 0.6, "top_target": 0.7},
}


def summaries(data: bytes, rules: str = "fake") -> list[dict[str, Any]]:
    """One summary per byte ``G``: Athens wins the even games and Sparta the odd, each with the same
    sharpness; the first two games open alike and every later one differently."""
    return [
        {
            "seed": i,
            "winner": "athens" if i % 2 == 0 else "sparta",
            "reason": "centre",
            "turns": 30,
            "sharpness": {side: dict(figures) for side, figures in SHARPNESS.items()},
            "opening": "opening-0" if i < 2 else f"opening-{i}",
        }
        for i in range(data.count(b"G"))
    ]


def random_openings(rules: str, seed: int, plies: int, count: int) -> list[dict[str, Any]]:
    """``count`` openings of one action each; every third ends in a combat."""
    return [
        {
            "decisions": [[0, seed + i]] * plies,
            "notation": f"open-{i}",
            "position": f"P{i}",
            "awaits_move": i % 3 != 2,
        }
        for i in range(count)
    ]


def diogenes_values(
    positions: list[str], rules: str, simulations: int, threads: int, seed: int
) -> list[float]:
    """A value per position from its number: ((7 i mod 10) - 5) / 10, so -0.5 to 0.4."""
    return [((7 * int(p[1:]) % 10) - 5) / 10 for p in positions]


def encode_position(
    ppn: str, rules: str = "fake", sym: int = 0, extras: bool = True
) -> tuple[Any, Any]:
    """A position's tiles and whole-board numbers on the made-up board: all 0.5."""
    return np.full((TILES, FEATURES), 0.5, dtype=np.float32), np.zeros(GLOBALS, dtype=np.float32)


def inference_batch(rows: int) -> dict[str, Any]:
    """A batch as the engine hands it over: each row asks about slots 0 and 3, and row 0 one
    pick."""
    return {
        "rows": rows,
        "tiles": np.full((rows, TILES, FEATURES), 0.5, dtype=np.float32),
        "globals": np.zeros((rows, GLOBALS), dtype=np.float32),
        "slots": np.tile(np.array([0, 3], dtype=np.int64), rows),
        "slot_rows": np.repeat(np.arange(rows, dtype=np.int64), 2),
        "picks": np.array([[0, 1, 2]], dtype=np.int64),
        "pick_rows": np.array([0], dtype=np.int64),
    }


@dataclass
class SelfPlay:
    """Hands over one batch of two rows per game, then one idle wait, then no more."""

    games: int
    threads: int
    seed: int
    kwargs: dict[str, Any] = field(default_factory=dict)
    answers: list[tuple[np.ndarray, np.ndarray, np.ndarray]] = field(default_factory=list)
    stopped: bool = False
    handed: int = 0
    waiting: bool = False
    idled: bool = False

    def take(self, most: int = 256, wait_ms: float = 2.0) -> dict[str, Any] | None:
        assert not self.waiting, "answer the batch before taking another"
        if not self.idled:
            self.idled = True
            return {"rows": 0}
        if self.stopped or self.handed >= self.games:
            return None
        self.handed += 1
        self.waiting = True
        return inference_batch(2)

    def answer(self, values: np.ndarray, moves: np.ndarray, picks: np.ndarray) -> None:
        assert self.waiting
        self.waiting = False
        self.answers.append((values, moves, picks))

    def stop(self) -> None:
        self.stopped = True

    @property
    def finished(self) -> int:
        return self.handed

    def finish(self) -> tuple[bytes, list[tuple[int, str]]]:
        return b"G" * self.handed, []


class Store:
    """Three positions a game, and batches drawn from a generator whose state it keeps as a
    number."""

    def __init__(self, *, seed: int, rules: str = "fake", **window: Any) -> None:
        self.state = seed
        self.window = window
        self.positions = 0
        self.all = 0
        self.played = 0

    def add(self, data: bytes) -> int:
        games = data.count(b"G")
        self.played += games
        self.positions += 3 * games
        self.all += 3 * games
        return 3 * games

    def load(self, data: bytes) -> tuple[int, bool]:
        assert data.startswith(b"HEAD")
        return self.add(data[4:]), False

    def batch(self, n: int, augment: bool = True, extras: bool = True) -> dict[str, Any]:
        rng = np.random.default_rng(self.state)
        self.state += 1
        return training_batch(n, rng)

    def __len__(self) -> int:
        return self.positions

    @property
    def total(self) -> int:
        return self.all

    @property
    def games(self) -> int:
        return self.played

    @property
    def rng_state(self) -> int:
        return self.state

    @rng_state.setter
    def rng_state(self, state: int) -> None:
        self.state = state


def training_batch(n: int, rng: np.random.Generator) -> dict[str, Any]:
    """A training batch of ``n`` move rows on the made-up board, its numbers drawn from ``rng``."""
    targets = rng.random((n, 2)).astype(np.float32)
    targets /= targets.sum(axis=1, keepdims=True)
    return {
        "rows": n,
        "tiles": rng.random((n, TILES, FEATURES)).astype(np.float32),
        "globals": rng.random((n, GLOBALS)).astype(np.float32),
        "kind": np.zeros(n, dtype=np.int64),
        "value": rng.integers(0, 3, n).astype(np.int64),
        "move_slots": np.tile(np.array([0, 3], dtype=np.int64), n),
        "move_rows": np.repeat(np.arange(n, dtype=np.int64), 2),
        "move_targets": targets.reshape(-1),
        "picks": np.zeros((0, 3), dtype=np.int64),
        "pick_rows": np.zeros(0, dtype=np.int64),
        "pick_targets": np.zeros(0, dtype=np.float32),
        "by_rules": np.ones(n, dtype=np.float32),
        "points": rng.integers(0, 2, (n, 2)).astype(np.int64),
        "pieces": rng.integers(0, 3, (n, 2)).astype(np.int64),
        "turns_left": rng.random(n).astype(np.float32),
        "survival": rng.integers(0, 2, (n, TILES)).astype(np.float32),
        "survival_mask": np.ones((n, TILES), dtype=np.float32),
        "reply": rng.choice(np.array([0, 1, 3, -1], dtype=np.int64), n),
    }


def engine() -> SimpleNamespace:
    """The fake engine, as a module would be."""
    made: list[SelfPlay] = []

    def selfplay(*, games: int, threads: int, seed: int, **kwargs: Any) -> SelfPlay:
        game = SelfPlay(games=games, threads=threads, seed=seed, kwargs=kwargs)
        made.append(game)
        return game

    return SimpleNamespace(
        layout=layout,
        move_geometry=move_geometry,
        displacements=displacements,
        games_header=games_header,
        summaries=summaries,
        random_openings=random_openings,
        diogenes_values=diogenes_values,
        encode_position=encode_position,
        SelfPlay=selfplay,
        Store=Store,
        made=made,
    )
