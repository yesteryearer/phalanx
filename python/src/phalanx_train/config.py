"""Every knob of a training run (design-achilles-v0.1 4), with the first run's defaults, named
presets, and overrides from the command line: ``--set selfplay.full=400 --set net.width=256``."""

from __future__ import annotations

import dataclasses
import json
import tomllib
from dataclasses import dataclass, field
from importlib import resources
from typing import Any


@dataclass
class SelfPlay:
    """Self-play (design-achilles-v0.1 4.1). The search's knobs are the engine's, one for one."""

    #: A full search's simulations.
    full: int = 800
    #: A quick search's simulations, under playout cap randomization (KataGo).
    quick: int = 100
    #: The chance a move gets a full search, which alone is kept as a lesson.
    full_share: float = 0.25
    #: Dirichlet noise at a full search's root.
    noise: bool = True
    noise_weight: float = 0.25
    #: KataGo's total concentration, shared among the root's options; or, without
    #: ``noise_per_option``, the same concentration at every root, as AlphaZero's.
    noise_alpha: float = 10.83
    noise_per_option: bool = True
    noise_on_quick: bool = False
    noise_on_picks: bool = False
    #: Every pick searched in full (design-achilles-v0.1 M8).
    picks_full: bool = True
    #: Moves and one-sided picks drawn by visits up to this turn; the most visited after it.
    sample_turns: int = 16
    #: Where both sides pick, options under this share of the average mix are dropped.
    purify: float = 0.05
    resign: bool = False
    resign_threshold: float = 0.9
    resign_played_out: float = 0.1
    c_init: float = 1.25
    c_base: float = 19652.0
    even_share: float = 0.1
    table_limit: int = 64
    #: ``"fixed"``: an untried option is worth ``first_play_value`` (AlphaZero's 0); ``"reduced"``:
    #: the position's value less ``first_play_value`` times the root of the priors tried (KataGo's
    #: 0.2).
    first_play: str = "fixed"
    first_play_value: float = 0.0
    #: The Gumbel root (design-gumbel 4): ``gumbel_k`` candidates sampled from the prior,
    #: sequential halving, the finalist played, and the improved policy as the lesson. It takes
    #: no Dirichlet noise.
    gumbel: bool = False
    gumbel_k: int = 16
    #: The scale of the value term: ``(c_visit + most visits) * c_scale * (value + 1) / 2``.
    gumbel_c_visit: float = 50.0
    gumbel_c_scale: float = 1.0
    #: Whether, with the Gumbel root, the vertices below it use the Gumbel rule as well.
    gumbel_interior: bool = True
    #: Whether the root draws its noise: yes in self-play; the ladder leaves it out.
    gumbel_noise: bool = True
    #: Varied openings (design-gumbel 9): in ``opening_share`` of the games, the moves up to turn
    #: ``opening_turns`` are drawn from the prior at ``opening_temperature``, searched by nobody. 0
    #: turns is off.
    opening_turns: int = 0
    opening_temperature: float = 1.5
    opening_share: float = 0.5
    #: A book of openings by name (``train book``), which ``book_share`` of the games start from;
    #: empty for none.
    book: str = ""
    book_share: float = 0.5
    #: Games played between rounds of training.
    games_per_chunk: int = 256
    #: Games played at once, each on its own thread.
    threads: int = 256
    #: The most positions the network judges at once.
    batch: int = 256
    #: How long a batch waits for more positions when not every game is waiting, in milliseconds.
    wait_ms: float = 2.0

    def engine_kwargs(self) -> dict[str, Any]:
        """The engine's ``SelfPlay`` keywords for these settings, besides the games, threads and
        seed."""
        return {
            "full": self.full,
            "quick": self.quick,
            "full_share": self.full_share,
            "noise_weight": self.noise_weight if self.noise else None,
            "noise_alpha": self.noise_alpha,
            "noise_per_option": self.noise_per_option,
            "noise_on_quick": self.noise_on_quick,
            "noise_on_picks": self.noise_on_picks,
            "picks_full": self.picks_full,
            "sample_turns": self.sample_turns,
            "purify": self.purify,
            "resign_threshold": self.resign_threshold if self.resign else None,
            "resign_played_out": self.resign_played_out,
            "c_init": self.c_init,
            "c_base": self.c_base,
            "even_share": self.even_share,
            "table_limit": self.table_limit,
            "first_play": self.first_play,
            "first_play_value": self.first_play_value,
            "gumbel": self.gumbel,
            "gumbel_k": self.gumbel_k,
            "gumbel_c_visit": self.gumbel_c_visit,
            "gumbel_c_scale": self.gumbel_c_scale,
            "gumbel_interior": self.gumbel_interior,
            "gumbel_noise": self.gumbel_noise,
            "opening_turns": self.opening_turns,
            "opening_temperature": self.opening_temperature,
            "opening_share": self.opening_share,
            "book_share": self.book_share,
        }

    def ladder_kwargs(self) -> dict[str, Any]:
        """The engine's ``Ladder`` keywords for Achilles' own search: his exploration constant
        and the Gumbel rules as self-play has them, but never their noise (design-gumbel M7)."""
        return {
            "c_init": self.c_init,
            "gumbel": self.gumbel,
            "gumbel_k": self.gumbel_k,
            "gumbel_c_visit": self.gumbel_c_visit,
            "gumbel_c_scale": self.gumbel_c_scale,
            "gumbel_interior": self.gumbel_interior,
            "gumbel_noise": False,
        }


@dataclass
class Net:
    """The network (design-achilles-v0.1 4.2)."""

    layers: int = 6
    width: int = 128
    heads: int = 8
    feedforward: int = 512
    #: The input extras: off zeroes them (design-achilles-v0.1 M3).
    extras: bool = True
    #: ``"shaw"``: learned vectors per displacement between two tokens; ``"shaw-pair"``: per ordered
    #: pair; ``"none"``: no position information but the tokens' features.
    position: str = "shaw"


@dataclass
class Loss:
    """What each game teaches, as weights (design-achilles-v0.1 4.3): 0 turns a side question
    off."""

    value: float = 1.0
    moves: float = 1.0
    picks: float = 1.0
    points: float = 0.15
    pieces: float = 0.15
    turns: float = 0.15
    survival: float = 0.15
    reply: float = 0.15


@dataclass
class Train:
    """Training (design-achilles-v0.1 4.4)."""

    batch: int = 256
    #: Nadam's learning rate, times ``warmup_factor`` for the first ``warmup_share`` of
    #: ``planned_steps``, and times each drop's factor from its step on: ``[[step, factor], ...]``.
    lr: float = 5e-4
    warmup_factor: float = 1 / 3
    warmup_share: float = 0.05
    planned_steps: int = 200_000
    drops: list[list[float]] = field(default_factory=list)
    weight_decay: float = 1e-4
    beta1: float = 0.9
    beta2: float = 0.98
    eps: float = 1e-7
    clip: float = 10.0
    #: Each position is trained on about this many times.
    reuse: float = 4.0
    #: One of the twelve symmetries at random for each position.
    augment: bool = True
    #: Training starts once the window holds this many positions.
    min_positions: int = 2048
    #: KataGo's window: every position up to ``window_start``, then growing as n^alpha.
    window_start: int = 50_000
    window_alpha: float = 0.75
    window_beta: float = 0.4
    window_most: int = 2_000_000
    #: A snapshot every so many steps; self-play's network is their exponential average.
    snapshot_every: int = 250
    ema_decay: float = 0.75
    #: The averaged network replaces self-play's this often.
    handover_minutes: float = 30.0
    checkpoint_minutes: float = 10.0
    #: Gating a new network against the current one before it plays: not built yet.
    gate: bool = False
    #: ``"auto"``: the GPU when there is one (Apple's or NVIDIA's), else the CPU.
    device: str = "auto"


@dataclass
class Ladder:
    """The Diogenes ladder (design-achilles-v0.1 5.4)."""

    rungs: list[int] = field(default_factory=lambda: [1000, 3000, 10000, 30000, 100000, 300000])
    pairs: int = 100
    simulations: int = 800
    threads: int = 4
    seed: int = 1
    #: A book of openings by name: each rung plays ``pairs`` pairs from each; empty for the start.
    book: str = ""


SECTIONS = ("selfplay", "net", "loss", "train", "ladder")


@dataclass
class RunConfig:
    """A run's whole configuration: its preset's values with the overrides applied."""

    preset: str = "baseline"
    rules: str = "phalanx-v4"
    seed: int = 1
    selfplay: SelfPlay = field(default_factory=SelfPlay)
    net: Net = field(default_factory=Net)
    loss: Loss = field(default_factory=Loss)
    train: Train = field(default_factory=Train)
    ladder: Ladder = field(default_factory=Ladder)

    def to_dict(self) -> dict[str, Any]:
        return dataclasses.asdict(self)

    def to_json(self) -> str:
        return json.dumps(self.to_dict(), indent=2, sort_keys=True)

    @classmethod
    def from_dict(cls, values: dict[str, Any]) -> RunConfig:
        """The configuration these values describe: every value checked against its knob's type."""
        config = cls()
        for key, value in values.items():
            if key in SECTIONS:
                if not isinstance(value, dict):
                    raise ValueError(f"{key} is a table of knobs")
                section = getattr(config, key)
                for name, item in value.items():
                    set_knob(section, f"{key}.{name}", name, item)
            else:
                set_knob(config, key, key, value)
        return config

    def with_overrides(self, overrides: list[str]) -> RunConfig:
        """A copy with each ``section.knob=value`` applied in turn."""
        config = RunConfig.from_dict(self.to_dict())
        for text in overrides:
            key, sep, raw = text.partition("=")
            if not sep:
                raise ValueError(f"an override is knob=value, not {text!r}")
            path = key.strip().split(".")
            target: Any = config
            for part in path[:-1]:
                if part not in SECTIONS or target is not config:
                    raise ValueError(f"no section {part!r} in {key!r}")
                target = getattr(config, part)
            set_knob(
                target, key, path[-1], parse_value(raw.strip(), getattr(target, path[-1], None))
            )
        return config

    def check(self) -> None:
        """Raises ValueError for settings no run can use."""
        sp, net, train = self.selfplay, self.net, self.train
        positive = {
            "selfplay.full": sp.full,
            "selfplay.quick": sp.quick,
            "selfplay.games_per_chunk": sp.games_per_chunk,
            "selfplay.threads": sp.threads,
            "selfplay.batch": sp.batch,
            "net.layers": net.layers,
            "net.width": net.width,
            "net.heads": net.heads,
            "net.feedforward": net.feedforward,
            "train.batch": train.batch,
            "train.snapshot_every": train.snapshot_every,
            "ladder.pairs": self.ladder.pairs,
            "ladder.simulations": self.ladder.simulations,
            "ladder.threads": self.ladder.threads,
        }
        for name, value in positive.items():
            if value < 1:
                raise ValueError(f"{name} must be at least 1, not {value}")
        shares = {
            "selfplay.full_share": sp.full_share,
            "selfplay.noise_weight": sp.noise_weight,
            "selfplay.purify": sp.purify,
            "selfplay.resign_threshold": sp.resign_threshold,
            "selfplay.resign_played_out": sp.resign_played_out,
            "selfplay.even_share": sp.even_share,
            "selfplay.opening_share": sp.opening_share,
            "selfplay.book_share": sp.book_share,
            "train.warmup_share": train.warmup_share,
            "train.ema_decay": train.ema_decay,
        }
        for name, share in shares.items():
            if not 0.0 <= share <= 1.0:
                raise ValueError(f"{name} lies from 0 to 1, not {share}")
        if net.width % net.heads:
            raise ValueError(f"net.width {net.width} must divide among net.heads {net.heads}")
        if net.position not in ("shaw", "shaw-pair", "none"):
            raise ValueError(f"net.position is shaw, shaw-pair or none, not {net.position!r}")
        if sp.first_play not in ("fixed", "reduced"):
            raise ValueError(f"selfplay.first_play is fixed or reduced, not {sp.first_play!r}")
        if sp.noise_alpha <= 0.0:
            raise ValueError("selfplay.noise_alpha is above 0")
        if sp.gumbel and sp.noise:
            raise ValueError("selfplay.gumbel takes no Dirichlet noise: set selfplay.noise=false")
        if sp.gumbel_k < 1:
            raise ValueError(f"selfplay.gumbel_k must be at least 1, not {sp.gumbel_k}")
        if sp.gumbel_c_visit < 0.0 or sp.gumbel_c_scale <= 0.0:
            raise ValueError(
                "selfplay.gumbel_c_visit is 0 or more and selfplay.gumbel_c_scale is above 0"
            )
        if sp.opening_turns < 0:
            raise ValueError(f"selfplay.opening_turns is 0 or more, not {sp.opening_turns}")
        if not sp.opening_temperature > 0.0:
            raise ValueError("selfplay.opening_temperature is above 0")
        if train.lr <= 0.0 or train.reuse <= 0.0:
            raise ValueError("train.lr and train.reuse are above 0")
        for drop in train.drops:
            if len(drop) != 2 or drop[0] < 0 or drop[1] <= 0:
                raise ValueError(f"a drop is [step, factor], not {drop}")
        if train.window_alpha <= 0.0 or train.window_beta < 0.0:
            raise ValueError("train.window_alpha is above 0 and train.window_beta 0 or more")
        if train.gate:
            raise ValueError(
                "train.gate is not built yet: the averaged network takes over unchecked"
            )
        if not self.ladder.rungs or min(self.ladder.rungs) < 1:
            raise ValueError("ladder.rungs are one or more budgets of at least 1")


def set_knob(target: Any, key: str, name: str, value: Any) -> None:
    """Sets ``target.name`` to ``value``, which must fit the knob's type."""
    if not dataclasses.is_dataclass(target) or name not in {
        f.name for f in dataclasses.fields(target)
    }:
        raise ValueError(f"no knob {key!r}")
    current = getattr(target, name)
    if isinstance(current, bool):
        if not isinstance(value, bool):
            raise ValueError(f"{key} is true or false, not {value!r}")
    elif isinstance(current, int):
        if isinstance(value, bool) or not isinstance(value, int):
            raise ValueError(f"{key} is a whole number, not {value!r}")
    elif isinstance(current, float):
        if isinstance(value, bool) or not isinstance(value, int | float):
            raise ValueError(f"{key} is a number, not {value!r}")
        value = float(value)
    elif isinstance(current, str):
        if not isinstance(value, str):
            raise ValueError(f"{key} is text, not {value!r}")
    elif isinstance(current, list):
        if not isinstance(value, list):
            raise ValueError(f"{key} is a list, not {value!r}")
    else:
        raise ValueError(f"{key} is a table of knobs, not one")
    setattr(target, name, value)


def parse_value(raw: str, current: Any) -> Any:
    """An override's text as the type of the knob's ``current`` value."""
    if isinstance(current, bool):
        lowered = raw.lower()
        if lowered in ("true", "yes", "on", "1"):
            return True
        if lowered in ("false", "no", "off", "0"):
            return False
        raise ValueError(f"true or false, not {raw!r}")
    if isinstance(current, int):
        return int(raw.replace("_", ""))
    if isinstance(current, float):
        return float(raw.replace("_", ""))
    if isinstance(current, list):
        value = json.loads(raw)
        if not isinstance(value, list):
            raise ValueError(f"a JSON list, not {raw!r}")
        return value
    return raw


def presets() -> list[str]:
    """The named presets."""
    folder = resources.files("phalanx_train").joinpath("presets")
    return sorted(
        p.name.removesuffix(".toml") for p in folder.iterdir() if p.name.endswith(".toml")
    )


def preset(name: str) -> RunConfig:
    """The preset ``name``: its file's values over the defaults."""
    path = resources.files("phalanx_train").joinpath("presets", f"{name}.toml")
    if not path.is_file():
        raise ValueError(f"no preset {name!r}; the presets are {', '.join(presets())}")
    values = tomllib.loads(path.read_text(encoding="utf-8"))
    values.pop("description", None)
    config = RunConfig.from_dict(values)
    config.preset = name
    return config


def describe(name: str) -> str:
    """The preset's description."""
    path = resources.files("phalanx_train").joinpath("presets", f"{name}.toml")
    description = tomllib.loads(path.read_text(encoding="utf-8")).get("description", "")
    return str(description)
