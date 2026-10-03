"""Self-play from Python's side (design-achilles-v0.1 5.3): the engine plays many games at once on
its own threads, and this feeds the positions their searches wait on through the network, a batch at
a time. The ladder is served the same way."""

from __future__ import annotations

from collections.abc import Callable
from dataclasses import dataclass
from types import ModuleType
from typing import Any, Protocol

import numpy as np
import numpy.typing as npt
import torch

from phalanx_train.config import RunConfig
from phalanx_train.model import AchillesNet

Floats = npt.NDArray[np.float32]


class Server(Protocol):
    """What serving needs of the engine's ``SelfPlay`` or ``Ladder``."""

    def take(self, most: int = ..., wait_ms: float = ...) -> dict[str, Any] | None: ...

    def answer(self, values: Floats, moves: Floats, picks: Floats) -> None: ...

    def stop(self) -> None: ...


def flat(tensor: torch.Tensor) -> Floats:
    """A tensor as the C-contiguous float32 array the engine reads."""
    array: Floats = np.ascontiguousarray(tensor.detach().float().cpu().numpy().reshape(-1))
    return array


@torch.no_grad()
def judge(
    model: AchillesNet, batch: dict[str, Any], device: torch.device
) -> tuple[Floats, Floats, Floats]:
    """The network's logits for an engine batch (design-achilles-v0.1 3.1): three value logits a
    row, a logit a slot asked about, and two a pick."""
    model.eval()

    def tensor(name: str, dtype: torch.dtype) -> torch.Tensor:
        return torch.as_tensor(batch[name], dtype=dtype).to(device)

    value, moves, picks = model.infer(
        tensor("tiles", torch.float32),
        tensor("globals", torch.float32),
        tensor("slot_rows", torch.int64),
        tensor("slots", torch.int64),
        tensor("pick_rows", torch.int64),
        tensor("picks", torch.int64).reshape(-1, 3),
    )
    return flat(value), flat(moves), flat(picks)


@dataclass
class Served:
    """What serving came to."""

    batches: int
    positions: int
    #: Whether a stop was asked for, so the games in progress were abandoned.
    stopped: bool

    @property
    def mean_batch(self) -> float:
        return self.positions / self.batches if self.batches else 0.0


def serve(
    server: Server,
    model: AchillesNet,
    device: torch.device,
    most: int,
    wait_ms: float,
    should_stop: Callable[[], bool],
) -> Served:
    """Answers the server's batches until it has no more. When ``should_stop`` says so, between
    batches, it stops the server, whose games in progress are abandoned, and goes on until the
    server is done."""
    batches = positions = 0
    stopped = False
    while True:
        if not stopped and should_stop():
            server.stop()
            stopped = True
        batch = server.take(most, wait_ms)
        if batch is None:
            return Served(batches, positions, stopped)
        rows = int(batch["rows"])
        if rows == 0:
            continue
        server.answer(*judge(model, batch, device))
        batches += 1
        positions += rows


@dataclass
class Chunk:
    """A chunk of self-play games."""

    #: The finished games, one after another as a games file holds them after its header.
    data: bytes
    #: The games that failed, by number, with why.
    failures: list[tuple[int, str]]
    #: What each finished game came to.
    summaries: list[dict[str, Any]]
    served: Served


def chunk_seed(run_seed: int, chunk: int) -> int:
    """Chunk ``chunk``'s seed in a run seeded with ``run_seed``: distinct chunks get distinct
    games."""
    return (run_seed * 1_000_003 + chunk * 7_919 + 1) % 2**64


def play_chunk(
    engine: ModuleType,
    model: AchillesNet,
    config: RunConfig,
    seed: int,
    device: torch.device,
    should_stop: Callable[[], bool],
    book: list[list[list[int]]] | None = None,
) -> Chunk:
    """Plays a chunk of self-play games under ``config`` with ``model`` judging every position, a
    share of them opened from ``book`` where one is given (design-gumbel 9)."""
    sp = config.selfplay
    games = engine.SelfPlay(
        games=sp.games_per_chunk,
        threads=sp.threads,
        seed=seed,
        rules=config.rules,
        extras=config.net.extras,
        book=book or [],
        **sp.engine_kwargs(),
    )
    served = serve(games, model, device, sp.batch, sp.wait_ms, should_stop)
    data, failures = games.finish()
    summaries: list[dict[str, Any]] = engine.summaries(data, config.rules)
    return Chunk(data=data, failures=failures, summaries=summaries, served=served)
