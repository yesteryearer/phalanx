"""The Rust engine for Achilles' trainer (crates/phalanx-py): the network's inputs, self-play and
the Diogenes ladder with their positions handed over in batches, and the sample store."""

from typing import Any

import numpy as np
import numpy.typing as npt

Floats = npt.NDArray[np.float32]
Ints = npt.NDArray[np.int64]

def layout(rules: str = "phalanx-v3") -> dict[str, Any]: ...
def move_geometry(rules: str = "phalanx-v3") -> Ints: ...
def displacements(rules: str = "phalanx-v3") -> Ints: ...
def encode_position(
    ppn: str, rules: str = "phalanx-v3", sym: int = 0, extras: bool = True
) -> tuple[Floats, Floats]: ...
def games_header(rules: str = "phalanx-v3") -> bytes: ...
def summaries(data: bytes, rules: str = "phalanx-v3") -> list[dict[str, Any]]: ...

class SelfPlay:
    def __init__(
        self,
        *,
        games: int,
        threads: int,
        seed: int,
        rules: str = "phalanx-v3",
        extras: bool = True,
        full: int = 800,
        quick: int = 100,
        full_share: float = 0.25,
        noise_weight: float | None = 0.25,
        noise_alpha: float = 10.83,
        noise_per_option: bool = True,
        noise_on_quick: bool = False,
        noise_on_picks: bool = False,
        picks_full: bool = True,
        sample_turns: int = 16,
        purify: float = 0.05,
        resign_threshold: float | None = None,
        resign_played_out: float = 0.1,
        c_init: float = 1.25,
        c_base: float = 19652.0,
        even_share: float = 0.1,
        table_limit: int = 64,
        first_play: str = "fixed",
        first_play_value: float = 0.0,
    ) -> None: ...
    def take(self, most: int = 256, wait_ms: float = 2.0) -> dict[str, Any] | None: ...
    def answer(self, values: Floats, moves: Floats, picks: Floats) -> None: ...
    def stop(self) -> None: ...
    @property
    def finished(self) -> int: ...
    def finish(self) -> tuple[bytes, list[tuple[int, str]]]: ...

class Store:
    def __init__(
        self,
        *,
        seed: int,
        rules: str = "phalanx-v3",
        start: int = 50000,
        alpha: float = 0.75,
        beta: float = 0.4,
        most: int = 2000000,
    ) -> None: ...
    def add(self, data: bytes) -> int: ...
    def load(self, data: bytes) -> tuple[int, bool]: ...
    def batch(self, n: int, augment: bool = True, extras: bool = True) -> dict[str, Any]: ...
    def batch_of(self, picked: list[tuple[int, int]], extras: bool = True) -> dict[str, Any]: ...
    def __len__(self) -> int: ...
    @property
    def total(self) -> int: ...
    @property
    def games(self) -> int: ...
    @property
    def rng_state(self) -> int: ...
    @rng_state.setter
    def rng_state(self, state: int) -> None: ...

class Ladder:
    def __init__(
        self,
        *,
        rungs: list[int],
        pairs: int,
        seed: int,
        threads: int,
        rules: str = "phalanx-v3",
        simulations: int = 800,
        c_init: float = 1.25,
        extras: bool = True,
    ) -> None: ...
    def take(self, most: int = 64, wait_ms: float = 2.0) -> dict[str, Any] | None: ...
    def answer(self, values: Floats, moves: Floats, picks: Floats) -> None: ...
    def stop(self) -> None: ...
    def finish(self) -> list[dict[str, Any]]: ...
