"""Runs and models, kept outside the repository (design-achilles-v0.1 M9, N17).

Everything lives under one home folder, ``$PHALANX_HOME`` or ``~/.phalanx``::

    runs/<run>/        config.json, run.json, metrics.jsonl, games/, checkpoints/, ladder/, STOP
    models/<model>/    weights.pt, card.json
    books/<name>.json  an opening book (design-gumbel 9)
    registry.json      every model's card

Each network registered from a run becomes the next minor version of Achilles: v0.1, v0.2 and so on.
A major version, for a dramatic shift in approach, is the owner's call.
"""

from __future__ import annotations

import json
import os
import re
import shutil
import subprocess
from dataclasses import asdict, dataclass, field
from datetime import UTC, datetime
from pathlib import Path
from typing import Any

from phalanx_train.config import RunConfig

#: The model the registry numbers.
NAME = "Achilles"


def home() -> Path:
    """The home folder: ``$PHALANX_HOME``, or ``~/.phalanx``."""
    value = os.environ.get("PHALANX_HOME")
    return Path(value) if value else Path.home() / ".phalanx"


def now() -> str:
    """The time now, in UTC, to the second."""
    return datetime.now(UTC).strftime("%Y-%m-%dT%H:%M:%SZ")


def write_atomically(path: Path, text: str) -> None:
    """Writes ``text`` to ``path`` through a temporary file, so a crash never leaves half a file."""
    path.parent.mkdir(parents=True, exist_ok=True)
    temporary = path.with_name(path.name + ".tmp")
    temporary.write_text(text, encoding="utf-8")
    os.replace(temporary, path)


def commit() -> str | None:
    """The repository's commit, if this code runs from a git checkout: provenance for a model's
    card."""
    try:
        done = subprocess.run(
            ["git", "rev-parse", "HEAD"],
            cwd=Path(__file__).resolve().parent,
            capture_output=True,
            text=True,
            check=True,
            timeout=10,
        )
    except (OSError, subprocess.SubprocessError):
        return None
    return done.stdout.strip() or None


class Run:
    """One training run's folder."""

    def __init__(self, path: Path) -> None:
        self.path = path

    @property
    def id(self) -> str:
        return self.path.name

    @property
    def games(self) -> Path:
        return self.path / "games"

    @property
    def checkpoints(self) -> Path:
        return self.path / "checkpoints"

    @property
    def ladder(self) -> Path:
        return self.path / "ladder"

    @property
    def metrics(self) -> Path:
        return self.path / "metrics.jsonl"

    @property
    def stop_file(self) -> Path:
        return self.path / "STOP"

    def config(self) -> RunConfig:
        values = json.loads((self.path / "config.json").read_text(encoding="utf-8"))
        return RunConfig.from_dict(values)

    def state(self) -> dict[str, Any]:
        path = self.path / "run.json"
        if not path.exists():
            return {}
        state: dict[str, Any] = json.loads(path.read_text(encoding="utf-8"))
        return state

    def write_state(self, state: dict[str, Any]) -> None:
        write_atomically(self.path / "run.json", json.dumps(state, indent=2, sort_keys=True))

    def log(self, record: dict[str, Any]) -> None:
        """Appends one line of metrics."""
        with self.metrics.open("a", encoding="utf-8") as out:
            out.write(json.dumps({"time": now(), **record}, sort_keys=True) + "\n")

    def read_log(self) -> list[dict[str, Any]]:
        if not self.metrics.exists():
            return []
        lines = self.metrics.read_text(encoding="utf-8").splitlines()
        return [json.loads(line) for line in lines if line.strip()]

    def request_stop(self) -> None:
        """Asks the running process to checkpoint and stop (design-achilles-v0.1 N15)."""
        self.stop_file.write_text(now() + "\n", encoding="utf-8")

    def stop_requested(self) -> bool:
        return self.stop_file.exists()

    def clear_stop(self) -> None:
        self.stop_file.unlink(missing_ok=True)

    def game_files(self) -> list[Path]:
        """The run's games files, oldest first."""
        return sorted(self.games.glob("chunk-*.bin"))

    @property
    def home(self) -> Path:
        """The home folder the run lives under."""
        return self.path.parent.parent


@dataclass
class Card:
    """A registered model (design-achilles-v0.1 M9): what it is, where it came from, and how it
    plays."""

    name: str
    version: str
    run: str
    step: int
    games: int
    positions: int
    created: str
    commit: str | None
    config: dict[str, Any]
    #: The weights' file, relative to the home folder.
    weights: str
    ladder: list[dict[str, Any]] | None = None
    crossover: dict[str, Any] | None = None
    notes: list[str] = field(default_factory=list)

    @property
    def label(self) -> str:
        return f"{self.name} {self.version}"


VERSION = re.compile(r"v(\d+)\.(\d+)")


class Registry:
    """The home folder's runs and models."""

    def __init__(self, root: Path | None = None) -> None:
        self.root = root if root is not None else home()

    @property
    def runs(self) -> Path:
        return self.root / "runs"

    @property
    def models(self) -> Path:
        return self.root / "models"

    @property
    def file(self) -> Path:
        return self.root / "registry.json"

    @property
    def books(self) -> Path:
        return self.root / "books"

    def book_path(self, name: str) -> Path:
        return self.books / f"{name}.json"

    def save_book(self, name: str, book: dict[str, Any]) -> Path:
        """Writes an opening book (design-gumbel 9) under its name."""
        path = self.book_path(name)
        write_atomically(path, json.dumps(book, indent=1, sort_keys=True))
        return path

    def book(self, name: str) -> dict[str, Any]:
        """The opening book called ``name``."""
        path = self.book_path(name)
        if not path.exists():
            raise ValueError(f"no book {name!r} in {self.books}")
        book: dict[str, Any] = json.loads(path.read_text(encoding="utf-8"))
        return book

    def new_run(self, config: RunConfig, name: str | None = None) -> Run:
        """A new run's folder, named for the time and preset, holding its whole configuration."""
        stamp = datetime.now(UTC).strftime("%Y%m%d-%H%M%S")
        base = f"{stamp}-{config.preset}" + (f"-{name}" if name else "")
        path = self.runs / base
        suffix = 2
        while path.exists():
            path = self.runs / f"{base}-{suffix}"
            suffix += 1
        run = Run(path)
        run.games.mkdir(parents=True)
        run.checkpoints.mkdir()
        run.ladder.mkdir()
        write_atomically(path / "config.json", config.to_json())
        run.write_state({"created": now(), "commit": commit(), "chunks": 0, "games": 0, "steps": 0})
        return run

    def run(self, run_id: str) -> Run:
        path = self.runs / run_id
        if not (path / "config.json").exists():
            raise ValueError(f"no run {run_id!r} in {self.runs}")
        return Run(path)

    def all_runs(self) -> list[Run]:
        if not self.runs.exists():
            return []
        return [Run(p) for p in sorted(self.runs.iterdir()) if (p / "config.json").exists()]

    def cards(self) -> list[Card]:
        if not self.file.exists():
            return []
        values = json.loads(self.file.read_text(encoding="utf-8"))
        return [Card(**value) for value in values]

    def save(self, cards: list[Card]) -> None:
        write_atomically(
            self.file, json.dumps([asdict(c) for c in cards], indent=2, sort_keys=True)
        )

    def next_version(self, name: str = NAME) -> str:
        """The next minor version of ``name``'s major version 0: v0.1 first, as v0.0 was the
        scaffold."""
        minors = [
            int(m.group(2))
            for card in self.cards()
            if card.name == name and (m := VERSION.fullmatch(card.version)) and m.group(1) == "0"
        ]
        return f"v0.{max(minors, default=0) + 1}"

    def register(
        self,
        run: Run,
        weights: Path,
        *,
        step: int,
        games: int,
        positions: int,
        notes: list[str] | None = None,
    ) -> Card:
        """Registers ``weights``, a network of ``run``, as the next version of Achilles."""
        version = self.next_version()
        folder = self.models / f"{NAME.lower()}-{version}"
        folder.mkdir(parents=True)
        shutil.copyfile(weights, folder / "weights.pt")
        card = Card(
            name=NAME,
            version=version,
            run=run.id,
            step=step,
            games=games,
            positions=positions,
            created=now(),
            commit=run.state().get("commit") or commit(),
            config=run.config().to_dict(),
            weights=str((folder / "weights.pt").relative_to(self.root)),
            notes=notes or [],
        )
        write_atomically(folder / "card.json", json.dumps(asdict(card), indent=2, sort_keys=True))
        self.save([*self.cards(), card])
        return card

    def card(self, label: str) -> Card:
        """The model called ``label``: ``Achilles v0.1``, ``achilles-v0.1`` or ``v0.1``."""
        wanted = label.lower().replace("-", " ").split()
        for card in self.cards():
            if wanted in ([card.name.lower(), card.version], [card.version]):
                return card
        raise ValueError(f"no model {label!r} in {self.file}")

    def update(self, card: Card) -> None:
        """Rewrites ``card`` in the registry and in its folder."""
        cards = [card if c.label == card.label else c for c in self.cards()]
        self.save(cards)
        folder = (self.root / card.weights).parent
        write_atomically(folder / "card.json", json.dumps(asdict(card), indent=2, sort_keys=True))
