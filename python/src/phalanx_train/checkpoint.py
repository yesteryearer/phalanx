"""Checkpoints (design-achilles-v0.1 N15, 4.4): everything a run needs to go on as if it never
stopped.

A checkpoint holds the network, its average and self-play's copy, the optimizer, the counters, the
sample store's generator and torch's generator. The games themselves are the run's games files,
which the store reloads, oldest first, when the run resumes. Writing goes through a temporary file,
so a crash leaves the last whole checkpoint.
"""

from __future__ import annotations

import os
from pathlib import Path
from typing import Any

import torch

#: The checkpoint a run resumes from.
LATEST = "latest.pt"


def save(folder: Path, state: dict[str, Any]) -> Path:
    """Writes ``state`` as the latest checkpoint in ``folder``, with torch's generator."""
    folder.mkdir(parents=True, exist_ok=True)
    path = folder / LATEST
    temporary = folder / (LATEST + ".tmp")
    torch.save({**state, "torch_rng": torch.get_rng_state()}, temporary)
    os.replace(temporary, path)
    return path


def load(folder: Path) -> dict[str, Any] | None:
    """The latest checkpoint in ``folder``, with torch's generator restored; ``None`` if there is
    none."""
    path = folder / LATEST
    if not path.exists():
        return None
    state: dict[str, Any] = torch.load(path, map_location="cpu", weights_only=False)
    torch.set_rng_state(state.pop("torch_rng"))
    return state
