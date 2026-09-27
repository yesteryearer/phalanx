"""A training run (design-achilles-v0.1 5.1, 5.3, N15): self-play a chunk of games, keep them, train
on the window, hand the averaged network to self-play every so often, and checkpoint; stoppable at
any point and resumable from the last checkpoint.

A stop, asked for by the run's STOP file or by Ctrl-C, takes effect between batches or steps: the
games in progress are abandoned, the finished ones kept, and the run checkpoints and exits.
"""

from __future__ import annotations

import copy
import time
from collections.abc import Callable
from dataclasses import dataclass
from pathlib import Path
from types import ModuleType
from typing import Any

import torch

from phalanx_train import checkpoint
from phalanx_train.model import AchillesNet, Board, device, parameters
from phalanx_train.registry import Run
from phalanx_train.selfplay import Chunk, chunk_seed, play_chunk
from phalanx_train.train import Trainer


@dataclass
class Limits:
    """When a run pauses by itself: after this many more games, or hours."""

    games: int | None = None
    hours: float | None = None


def engine_module() -> ModuleType:
    """The Rust engine."""
    from phalanx_train import _engine

    return _engine


class Session:
    """A run in progress: its network, trainer, self-play network, sample store and counters."""

    def __init__(
        self,
        run: Run,
        engine: ModuleType | None = None,
        on: torch.device | None = None,
        clock: Callable[[], float] = time.monotonic,
    ) -> None:
        self.run = run
        self.config = run.config()
        self.config.check()
        self.engine = engine if engine is not None else engine_module()
        self.clock = clock
        self.device = on if on is not None else device(self.config.train.device)
        torch.manual_seed(self.config.seed)
        self.board = Board.from_engine(self.engine, self.config.rules)
        self.model = AchillesNet(self.config.net, self.board).to(self.device)
        self.trainer = Trainer(self.model, self.config.train, self.config.loss)
        #: The network self-play asks: the average, as of the last hand-over.
        self.playing = copy.deepcopy(self.trainer.average)
        train = self.config.train
        self.store = self.engine.Store(
            seed=self.config.seed,
            rules=self.config.rules,
            start=train.window_start,
            alpha=train.window_alpha,
            beta=train.window_beta,
            most=train.window_most,
        )
        self.counters: dict[str, int] = {"chunks": 0, "games": 0, "steps": 0}
        #: Set by Ctrl-C: stop at the next chance.
        self.interrupted = False
        self.resume()

    def resume(self) -> None:
        """Reloads the games files into the store, oldest first, and the last checkpoint, if any."""
        chunks = 0
        for path in self.run.game_files():
            added, cut = self.store.load(path.read_bytes())
            chunks += 1
            if cut:
                self.run.log({"event": "cut games file", "file": path.name, "positions": added})
        state = checkpoint.load(self.run.checkpoints)
        if state is not None:
            self.trainer.load_state_dict(state["trainer"])
            self.playing.load_state_dict(state["playing"])
            self.store.rng_state = int(state["store_rng"])
            self.counters.update(state["counters"])
        # The games files are what the run has played, whatever the checkpoint says.
        self.counters["chunks"] = chunks
        self.counters["games"] = self.store.games

    def stop_asked(self) -> bool:
        return self.interrupted or self.run.stop_requested()

    def checkpoint(self) -> Path:
        path = checkpoint.save(
            self.run.checkpoints,
            {
                "trainer": self.trainer.state_dict(),
                "playing": self.playing.state_dict(),
                "store_rng": self.store.rng_state,
                "counters": dict(self.counters),
            },
        )
        state = self.run.state()
        state.update(self.counters, positions=self.store.total, checkpoint=path.name)
        self.run.write_state(state)
        return path

    def keep(self, chunk: Chunk) -> int:
        """Writes the chunk's games as the run's next games file and adds them to the store: the
        positions added."""
        index = self.counters["chunks"] + 1
        path = self.run.games / f"chunk-{index:06d}.bin"
        temporary = path.with_name(path.name + ".tmp")
        temporary.write_bytes(self.engine.games_header(self.config.rules) + chunk.data)
        temporary.replace(path)
        added = int(self.store.add(chunk.data))
        self.counters["chunks"] = index
        self.counters["games"] += len(chunk.summaries)
        return added

    def train_round(self, positions: int) -> dict[str, float]:
        """Trains about ``reuse`` times on each new position: the mean of each step's numbers."""
        train = self.config.train
        if len(self.store) < train.min_positions:
            return {}
        steps = round(train.reuse * positions / train.batch)
        totals: dict[str, float] = {}
        done = 0
        for _ in range(steps):
            if self.stop_asked():
                break
            batch = self.store.batch(train.batch, train.augment, self.config.net.extras)
            for name, value in self.trainer.step(batch).items():
                totals[name] = totals.get(name, 0.0) + value
            done += 1
        self.counters["steps"] = self.trainer.steps
        return {name: value / done for name, value in totals.items()} if done else {}

    def hand_over(self) -> None:
        """Self-play gets the averaged network (design-achilles-v0.1 4.4)."""
        self.playing.load_state_dict(self.trainer.average.state_dict())

    def loop(self, limits: Limits) -> str:
        """Runs until a limit or a stop: ``"limit"`` or ``"stopped"``."""
        train = self.config.train
        started = self.clock()
        last_checkpoint = last_hand_over = started
        games_at_start = self.counters["games"]
        self.run.log(
            {
                "event": "start",
                "counters": dict(self.counters),
                "parameters": parameters(self.model),
                "device": str(self.device),
            }
        )
        while True:
            if self.stop_asked():
                self.checkpoint()
                self.run.log({"event": "stop", "counters": dict(self.counters)})
                return "stopped"
            hours = (self.clock() - started) / 3600.0
            played = self.counters["games"] - games_at_start
            if (limits.games is not None and played >= limits.games) or (
                limits.hours is not None and hours >= limits.hours
            ):
                self.checkpoint()
                self.run.log({"event": "limit", "counters": dict(self.counters)})
                return "limit"
            seed = chunk_seed(self.config.seed, self.counters["chunks"])
            began = self.clock()
            chunk = play_chunk(
                self.engine, self.playing, self.config, seed, self.device, self.stop_asked
            )
            added = self.keep(chunk)
            self.run.log({"event": "chunk", **chunk_numbers(chunk, added, self.clock() - began)})
            if chunk.failures:
                self.run.log({"event": "failures", "games": chunk.failures})
            began = self.clock()
            losses = self.train_round(added)
            if losses:
                self.run.log(
                    {
                        "event": "train",
                        "steps": self.trainer.steps,
                        "window": len(self.store),
                        "seconds": self.clock() - began,
                        **losses,
                    }
                )
            now = self.clock()
            if now - last_hand_over >= 60.0 * train.handover_minutes:
                self.hand_over()
                last_hand_over = now
                self.run.log({"event": "hand-over", "steps": self.trainer.steps})
            if now - last_checkpoint >= 60.0 * train.checkpoint_minutes:
                self.checkpoint()
                last_checkpoint = now


def chunk_numbers(chunk: Chunk, added: int, seconds: float) -> dict[str, Any]:
    """A chunk's numbers for the log: games, results, length, positions and batching."""
    games = chunk.summaries
    winners = [g["winner"] for g in games]
    return {
        "games": len(games),
        "athens": winners.count("athens"),
        "sparta": winners.count("sparta"),
        "draws": winners.count(None),
        "mean_turns": sum(g["turns"] for g in games) / len(games) if games else 0.0,
        "positions": added,
        "batches": chunk.served.batches,
        "mean_batch": chunk.served.mean_batch,
        "seconds": seconds,
        "stopped": chunk.served.stopped,
    }


def load_weights(path: Path, engine: ModuleType, on: torch.device) -> AchillesNet:
    """The network in a model's weights file."""
    from phalanx_train.config import RunConfig

    saved: dict[str, Any] = torch.load(path, map_location="cpu", weights_only=False)
    config = RunConfig.from_dict({"rules": saved["rules"], "net": saved["net"]})
    model = AchillesNet(config.net, Board.from_engine(engine, config.rules))
    model.load_state_dict(saved["state"])
    return model.to(on).eval()
