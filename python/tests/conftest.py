"""Shared fixtures: a registry home in a temporary folder."""

from __future__ import annotations

import sys
from pathlib import Path

import pytest

sys.path.insert(0, str(Path(__file__).resolve().parent))


@pytest.fixture
def home(tmp_path: Path, monkeypatch: pytest.MonkeyPatch) -> Path:
    """An empty home folder, as ``$PHALANX_HOME``."""
    root = tmp_path / "phalanx-home"
    monkeypatch.setenv("PHALANX_HOME", str(root))
    return root
