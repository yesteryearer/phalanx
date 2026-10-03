"""The registry (design-achilles-v0.1 M9, N17): runs and models in the home folder, outside the
repository, each registered network the next version of Achilles."""

from __future__ import annotations

import json
from pathlib import Path

import pytest

from phalanx_train.config import RunConfig
from phalanx_train.registry import Registry, Run


def test_the_home_folder(home: Path, monkeypatch: pytest.MonkeyPatch) -> None:
    assert Registry().root == home
    monkeypatch.delenv("PHALANX_HOME")
    assert Registry().root == Path.home() / ".phalanx"


def test_a_new_run_has_its_folders_and_configuration(home: Path) -> None:
    registry = Registry()
    config = RunConfig().with_overrides(["net.width=64"])
    run = registry.new_run(config, "trial")
    assert run.path.parent == home / "runs"
    assert run.id.endswith("-baseline-trial")
    for folder in (run.games, run.checkpoints, run.ladder):
        assert folder.is_dir()
    assert run.config() == config
    state = run.state()
    assert (state["chunks"], state["games"], state["steps"]) == (0, 0, 0)
    assert registry.run(run.id).path == run.path
    assert [r.id for r in registry.all_runs()] == [run.id]
    again = registry.new_run(config, "trial")
    assert again.id != run.id, "two runs in the same second get distinct names"
    with pytest.raises(ValueError, match="no run"):
        registry.run("nothing")


@pytest.mark.usefixtures("home")
def test_a_runs_log_and_stop_file() -> None:
    run = Registry().new_run(RunConfig())
    run.log({"event": "chunk", "games": 2})
    run.log({"event": "train", "steps": 5})
    log = run.read_log()
    assert [line["event"] for line in log] == ["chunk", "train"]
    assert all("time" in line for line in log)
    assert not run.stop_requested()
    run.request_stop()
    assert run.stop_requested()
    run.clear_stop()
    assert not run.stop_requested()


def test_books_are_kept_under_their_names(home: Path) -> None:
    registry = Registry()
    book = {"name": "tiny", "rules": "phalanx-v4", "openings": [{"decisions": [[0, 3]]}]}
    path = registry.save_book("tiny", book)
    assert path == home / "books" / "tiny.json"
    assert json.loads(path.read_text()) == book
    assert registry.book("tiny") == book
    with pytest.raises(ValueError, match="no book 'other'"):
        registry.book("other")
    run = registry.new_run(RunConfig())
    assert run.home == home


def test_registered_networks_get_the_next_versions(home: Path, tmp_path: Path) -> None:
    registry = Registry()
    run = registry.new_run(RunConfig())
    weights = tmp_path / "weights.pt"
    weights.write_bytes(b"network")
    assert registry.next_version() == "v0.1", "v0.0 was the scaffold"
    first = registry.register(run, weights, step=10, games=20, positions=300, notes=["first"])
    assert first.label == "Achilles v0.1"
    assert (first.step, first.games, first.positions, first.notes) == (10, 20, 300, ["first"])
    assert first.config == run.config().to_dict()
    assert (home / first.weights).read_bytes() == b"network"
    assert (
        json.loads((home / "models" / "achilles-v0.1" / "card.json").read_text())["version"]
        == "v0.1"
    )
    second = registry.register(run, weights, step=11, games=21, positions=301)
    assert second.version == "v0.2"
    assert [c.label for c in registry.cards()] == ["Achilles v0.1", "Achilles v0.2"]
    for label in ("Achilles v0.2", "achilles-v0.2", "v0.2"):
        assert registry.card(label).step == 11
    with pytest.raises(ValueError, match="no model"):
        registry.card("v0.9")


def test_a_cards_ladder_is_recorded(home: Path, tmp_path: Path) -> None:
    registry = Registry()
    run = registry.new_run(RunConfig())
    weights = tmp_path / "weights.pt"
    weights.write_bytes(b"network")
    card = registry.register(run, weights, step=1, games=2, positions=3)
    card.ladder = [{"simulations": 1000, "results": [60, 0, 40]}]
    card.crossover = {"x": 1500.0, "low": 900.0, "high": 2600.0}
    registry.update(card)
    assert registry.card("v0.1").crossover == {"x": 1500.0, "low": 900.0, "high": 2600.0}
    saved = json.loads((home / "models" / "achilles-v0.1" / "card.json").read_text())
    assert saved["ladder"] == [{"simulations": 1000, "results": [60, 0, 40]}]


@pytest.mark.usefixtures("home")
def test_nothing_is_written_outside_the_home(tmp_path: Path) -> None:
    registry = Registry()
    run = registry.new_run(RunConfig())
    run.log({"event": "start"})
    weights = tmp_path / "w.pt"
    weights.write_bytes(b"x")
    registry.register(run, weights, step=0, games=0, positions=0)
    written = {p.relative_to(tmp_path).parts[0] for p in tmp_path.rglob("*") if p.is_file()}
    assert written == {"phalanx-home", "w.pt"}
    assert isinstance(Run(run.path).config(), RunConfig)
