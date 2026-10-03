"""Opening books (design-gumbel 9): random short openings from the start, kept where both the
run's network and Diogenes find the position balanced, so that games started from them give Sparta
positions that are not already lost, and the ladder more than one game a pair."""

from __future__ import annotations

from dataclasses import dataclass
from types import ModuleType
from typing import Any

import numpy as np
import torch

from phalanx_train.model import AchillesNet
from phalanx_train.registry import Registry, now


@dataclass
class BookSettings:
    """How a book is made."""

    name: str
    rules: str
    #: Random openings drawn, and the plies in each.
    candidates: int = 300
    plies: int = 6
    #: Diogenes' simulations when he values a position.
    diogenes: int = 30_000
    #: A position is balanced when both values lie within this of 0.
    window: float = 0.2
    seed: int = 1
    threads: int = 4


def network_values(
    engine: ModuleType,
    model: AchillesNet,
    positions: list[str],
    rules: str,
    extras: bool,
    device: torch.device,
) -> list[float]:
    """The network's value to Athens of each position before any search: its chance of a win less
    its chance of a loss for the side to act, negated where Sparta acts."""
    if not positions:
        return []
    tiles, globals_ = zip(
        *(engine.encode_position(ppn, rules, 0, extras) for ppn in positions), strict=True
    )
    none = torch.zeros(0, dtype=torch.int64, device=device)
    model.eval()
    with torch.no_grad():
        logits, _, _ = model.infer(
            torch.as_tensor(np.stack(tiles)).to(device),
            torch.as_tensor(np.stack(globals_)).to(device),
            none,
            none,
            none,
            none.reshape(0, 3),
        )
        wdl = torch.softmax(logits.double(), dim=-1).cpu().numpy()
    out = []
    for ppn, (win, _, loss) in zip(positions, wdl, strict=True):
        to_act = float(win - loss)
        out.append(round(to_act if ppn.split()[0] == "A" else -to_act, 5))
    return out


def make_book(
    engine: ModuleType,
    registry: Registry,
    settings: BookSettings,
    model: AchillesNet | None = None,
    extras: bool = True,
    device: torch.device | None = None,
    run_id: str | None = None,
) -> dict[str, Any]:
    """Draws the candidates, values each position by the network, if one is given, and by Diogenes,
    keeps the balanced ones that await a move, and saves the book under its name. Returns it."""
    device = device or torch.device("cpu")
    candidates: list[dict[str, Any]] = engine.random_openings(
        settings.rules, settings.seed, settings.plies, settings.candidates
    )
    open_ = [c for c in candidates if c["awaits_move"]]
    positions = [c["position"] for c in open_]
    by_net = (
        network_values(engine, model, positions, settings.rules, extras, device) if model else None
    )
    by_diogenes: list[float] = engine.diogenes_values(
        positions, settings.rules, settings.diogenes, settings.threads, settings.seed
    )
    openings = []
    for i, candidate in enumerate(open_):
        net = by_net[i] if by_net is not None else None
        dio = by_diogenes[i]
        if abs(dio) <= settings.window and (net is None or abs(net) <= settings.window):
            openings.append(
                {
                    "decisions": candidate["decisions"],
                    "notation": candidate["notation"],
                    "position": candidate["position"],
                    "net": net,
                    "diogenes": dio,
                }
            )
    book = {
        "name": settings.name,
        "rules": settings.rules,
        "created": now(),
        "run": run_id,
        "candidates": settings.candidates,
        "awaiting_a_move": len(open_),
        "kept": len(openings),
        "plies": settings.plies,
        "diogenes": settings.diogenes,
        "window": settings.window,
        "seed": settings.seed,
        "openings": openings,
    }
    registry.save_book(settings.name, book)
    return book


def engine_openings(book: dict[str, Any] | None) -> list[list[list[int]]]:
    """A book's openings as the engine takes them: each a list of decisions, an action as
    ``[0, index]`` and a joint pick as ``[1, athens, sparta]``."""
    if not book:
        return []
    return [[[int(x) for x in decision] for decision in o["decisions"]] for o in book["openings"]]
