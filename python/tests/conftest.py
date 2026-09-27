"""Shared fixtures: a registry home in a temporary folder, the fake engine and its made-up board,
and a tiny network on it."""

from __future__ import annotations

import sys
from pathlib import Path
from types import SimpleNamespace

import pytest
import torch

sys.path.insert(0, str(Path(__file__).resolve().parent))

import fakes

from phalanx_train.config import Net
from phalanx_train.model import AchillesNet, Board


@pytest.fixture
def home(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """An empty home folder, as ``$PHALANX_HOME``."""
    root = tmp_path / "phalanx-home"
    monkeypatch.setenv("PHALANX_HOME", str(root))
    return root


@pytest.fixture
def engine() -> SimpleNamespace:
    return fakes.engine()


@pytest.fixture
def board() -> Board:
    """The fake engine's board of three tiles."""
    return Board.from_engine(fakes.engine(), "fake")  # type: ignore[arg-type]


def tiny(position: str = "shaw") -> Net:
    """A network of one layer, 8 wide."""
    return Net(layers=1, width=8, heads=2, feedforward=16, position=position)


@pytest.fixture
def net(board: Board) -> AchillesNet:
    torch.manual_seed(0)
    return AchillesNet(tiny(), board)
