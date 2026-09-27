"""The crossover (design-achilles-v0.1 5.4): the budget where Achilles scores ½ against Diogenes,
from a weighted fit of the logit of his score against the logarithm of Diogenes' simulations."""

from __future__ import annotations

import math

import numpy as np
import pytest

from phalanx_train.ladder import crossover, score


def rung(simulations: int, wins: int, draws: int, losses: int) -> dict[str, object]:
    return {"simulations": simulations, "results": [wins, draws, losses]}


def test_a_score_counts_draws_as_halves() -> None:
    assert score([3, 2, 5]) == (0.4, 10)
    assert score([0, 0, 0]) == (0.5, 0)


def test_scores_on_a_line_cross_where_the_line_does() -> None:
    # Scores ¾, ½ and ¼ at 100, 1,000 and 10,000: logits ln 3, 0 and -ln 3, evenly spaced in
    # ln(simulations), so the line through them crosses 0 at 1,000 exactly, whatever the weights.
    rungs = [rung(100, 3, 0, 1), rung(1000, 1, 0, 1), rung(10000, 1, 0, 3)]
    fit = crossover(rungs)
    assert fit is not None
    assert fit.x == pytest.approx(1000.0, rel=1e-9)
    assert fit.slope == pytest.approx(-math.log(3.0) / math.log(10.0))
    assert fit.intercept == pytest.approx(3 * math.log(3.0))
    # The range is symmetric in the logarithm, around x.
    assert fit.low < fit.x < fit.high
    assert fit.low * fit.high == pytest.approx(fit.x**2, rel=1e-9)


def test_the_range_is_the_delta_methods() -> None:
    # Worked independently: the fit's covariance is the inverse of X'WX with weights n s (1 - s),
    # and the crossover's variance is g' C g for g = (-1 / b, a / b²).
    rungs = [rung(1000, 60, 10, 30), rung(3000, 45, 10, 45), rung(10000, 20, 10, 70)]
    fit = crossover(rungs)
    assert fit is not None
    u = np.log([1000.0, 3000.0, 10000.0])
    s = np.array([0.65, 0.5, 0.25])
    y = np.log(s / (1 - s))
    w = 100 * s * (1 - s)
    x = np.stack([np.ones(3), u], axis=1)
    cov = np.linalg.inv(x.T @ (w[:, None] * x))
    a, b = cov @ (x.T @ (w * y))
    assert (fit.intercept, fit.slope) == (pytest.approx(a), pytest.approx(b))
    g = np.array([-1.0 / b, a / b**2])
    sd = math.sqrt(g @ cov @ g)
    centre = -a / b
    assert fit.x == pytest.approx(math.exp(centre))
    assert fit.low == pytest.approx(math.exp(centre - 1.96 * sd))
    assert fit.high == pytest.approx(math.exp(centre + 1.96 * sd))


def test_no_crossover_without_a_falling_score() -> None:
    assert crossover([rung(1000, 30, 0, 70), rung(3000, 60, 0, 40)]) is None, "rising"
    assert crossover([rung(1000, 50, 0, 50)]) is None, "one rung"
    assert crossover([rung(1000, 50, 0, 50), rung(1000, 40, 0, 60)]) is None, "one budget"
    assert crossover([rung(1000, 0, 0, 0), rung(3000, 5, 0, 5)]) is None, "one rung with games"
    assert crossover([]) is None


def test_clean_sweeps_are_taken_as_half_a_game_from_them() -> None:
    # 4-0 counts as 3.5 of 4 and 0-4 as 0.5 of 4: logits ln 7 and -ln 7, crossing midway.
    fit = crossover([rung(100, 4, 0, 0), rung(10000, 0, 0, 4)])
    assert fit is not None
    assert fit.x == pytest.approx(1000.0, rel=1e-9)
    assert fit.slope == pytest.approx(-math.log(7.0) / math.log(10.0))
