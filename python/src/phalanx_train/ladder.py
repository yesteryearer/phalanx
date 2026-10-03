"""The Diogenes ladder and the crossover (design-achilles-v0.1 5.4, N16): a version of Achilles
against Diogenes at each of a ladder of simulation budgets, and the budget at which Achilles plays
level with him.

The crossover x is where Achilles' score is ½. Along the ladder, the logit of his score is fitted
against the logarithm of Diogenes' simulations by weighted least squares, each rung weighed by the
inverse of its logit's variance, n·s·(1 - s); x is where the line crosses 0. Its 95% range follows
from the fit's covariance by the delta method.
"""

from __future__ import annotations

import math
from collections.abc import Callable
from dataclasses import dataclass
from types import ModuleType
from typing import Any

import torch

from phalanx_train.config import RunConfig
from phalanx_train.model import AchillesNet
from phalanx_train.selfplay import serve


def climb(
    engine: ModuleType,
    model: AchillesNet,
    config: RunConfig,
    device: torch.device,
    should_stop: Callable[[], bool],
    book: list[list[list[int]]] | None = None,
) -> list[dict[str, Any]]:
    """Plays the ladder of ``config`` with ``model`` guiding Achilles: each rung's match, from the
    openings of ``book`` where one is given (design-gumbel 9)."""
    ladder = config.ladder
    match = engine.Ladder(
        rungs=ladder.rungs,
        pairs=ladder.pairs,
        seed=ladder.seed,
        threads=ladder.threads,
        rules=config.rules,
        simulations=ladder.simulations,
        extras=config.net.extras,
        book=book or [],
        **config.selfplay.ladder_kwargs(),
    )
    serve(match, model, device, ladder.threads, 2.0, should_stop)
    rungs: list[dict[str, Any]] = match.finish()
    return rungs


@dataclass(frozen=True)
class Crossover:
    """Where Achilles plays level with Diogenes."""

    #: Diogenes' simulations at Achilles' score of ½.
    x: float
    #: The 95% range of x.
    low: float
    high: float
    #: The fitted line: logit(score) = intercept + slope · ln(simulations).
    intercept: float
    slope: float


def score(results: list[int]) -> tuple[float, int]:
    """A match's score for X from its wins, draws and losses, and its games."""
    wins, draws, losses = results
    games = wins + draws + losses
    return ((wins + 0.5 * draws) / games if games else 0.5), games


def crossover(rungs: list[dict[str, Any]]) -> Crossover | None:
    """The crossover from each rung's ``simulations`` and ``results``; ``None`` without two rungs of
    games, or when the score does not fall as Diogenes gets stronger. A score of 0 or 1 is taken as
    half a game from it, so its logit is finite."""
    points = []
    for rung in rungs:
        s, n = score(list(rung["results"]))
        if n == 0:
            continue
        s = min(max(s, 0.5 / n), 1.0 - 0.5 / n)
        points.append((math.log(rung["simulations"]), math.log(s / (1.0 - s)), n * s * (1.0 - s)))
    if len({u for u, _, _ in points}) < 2:
        return None
    w = sum(p[2] for p in points)
    su = sum(p[2] * p[0] for p in points)
    sy = sum(p[2] * p[1] for p in points)
    suu = sum(p[2] * p[0] ** 2 for p in points)
    suy = sum(p[2] * p[0] * p[1] for p in points)
    d = w * suu - su**2
    if d <= 0.0:
        return None
    slope = (w * suy - su * sy) / d
    intercept = (suu * sy - su * suy) / d
    if slope >= 0.0:
        return None
    var_a, var_b, cov_ab = suu / d, w / d, -su / d
    u = -intercept / slope
    # The gradient of u = -a / b in (a, b) is (-1 / b, a / b²).
    ga, gb = -1.0 / slope, intercept / slope**2
    sd = math.sqrt(max(ga * ga * var_a + gb * gb * var_b + 2.0 * ga * gb * cov_ab, 0.0))
    return Crossover(
        x=math.exp(u),
        low=math.exp(u - 1.96 * sd),
        high=math.exp(u + 1.96 * sd),
        intercept=intercept,
        slope=slope,
    )
