"""What each game teaches (design-achilles-v0.1 4.3): every loss worked out by hand on a batch of
two rows, a move row and a pick row, where only the first game ended by the rules."""

from __future__ import annotations

import math

import pytest
import torch
from hypothesis import given, settings
from hypothesis import strategies as st

from phalanx_train.config import Loss
from phalanx_train.losses import NAMES, compute, mean_over, segment_log_softmax
from phalanx_train.model import Outputs

INF = float("inf")


def outputs() -> Outputs:
    """Even logits everywhere, but the move row's second slot at ln 3 and the turns guessed at ½ and
    ¼."""
    return Outputs(
        value=torch.zeros(2, 3),
        moves=torch.tensor([0.0, math.log(3.0)]),
        picks=torch.zeros(1, 2),
        points=torch.zeros(2, 2, 2),
        pieces=torch.zeros(2, 2, 3),
        turns=torch.tensor([0.5, 0.25]),
        survival=torch.zeros(2, 3),
        reply=torch.tensor([[0.0, 0.0, -INF, 0.0], [0.0, 0.0, -INF, 0.0]]),
    )


def batch() -> dict[str, torch.Tensor]:
    """Row 0 moves, its search's visits split evenly between slots 0 and 3, and its game ended by
    the rules; row 1 picks, its striker sent at its first target a quarter of the time, after a
    resignation."""
    return {
        "value": torch.tensor([0, 2]),
        "kind": torch.tensor([0, 1]),
        "move_rows": torch.tensor([0, 0]),
        "move_slots": torch.tensor([0, 3]),
        "move_targets": torch.tensor([0.5, 0.5]),
        "pick_rows": torch.tensor([1]),
        "picks": torch.tensor([[0, 1, 2]]),
        "pick_targets": torch.tensor([0.25]),
        "by_rules": torch.tensor([1.0, 0.0]),
        "points": torch.tensor([[1, 0], [0, 1]]),
        "pieces": torch.tensor([[2, 1], [0, 0]]),
        "turns_left": torch.tensor([0.25, 0.9]),
        "survival": torch.tensor([[1.0, 0.0, 0.0], [1.0, 1.0, 1.0]]),
        "survival_mask": torch.tensor([[1.0, 1.0, 0.0], [1.0, 1.0, 1.0]]),
        "reply": torch.tensor([3, 1]),
    }


def test_each_loss_by_hand() -> None:
    losses = compute(outputs(), batch(), Loss())
    parts = {name: float(value) for name, value in losses.parts.items()}
    ln2, ln3 = math.log(2.0), math.log(3.0)
    # Even value logits: ln 3 for each row's result.
    assert parts["value"] == pytest.approx(ln3)
    # The move row's logits 0 and ln 3 are chances ¼ and ¾; its target is ½ and ½.
    assert parts["moves"] == pytest.approx(-0.5 * (math.log(0.25) + math.log(0.75)))
    # Even pick logits: ln 2 whatever the target.
    assert parts["picks"] == pytest.approx(ln2)
    # The side questions count only the game that ended by the rules: row 0.
    assert parts["points"] == pytest.approx(ln2), "two classes, even"
    assert parts["pieces"] == pytest.approx(ln3), "three classes, even"
    assert parts["turns"] == pytest.approx((0.5 - 0.25) ** 2)
    assert parts["survival"] == pytest.approx(ln2), "its two pieces, at even odds"
    assert parts["reply"] == pytest.approx(ln3), "three slots on the board, even"
    side = ln2 + ln3 + 0.0625 + ln2 + ln3
    assert float(losses.total) == pytest.approx(ln3 + parts["moves"] + ln2 + 0.15 * side)
    assert set(losses.numbers()) == {*NAMES, "total"}


def test_the_weights_turn_questions_off() -> None:
    strict = Loss(points=0.0, pieces=0.0, turns=0.0, survival=0.0, reply=0.0)
    losses = compute(outputs(), batch(), strict)
    parts = losses.parts
    assert float(losses.total) == pytest.approx(
        float(parts["value"] + parts["moves"] + parts["picks"])
    )
    doubled = compute(
        outputs(),
        batch(),
        Loss(
            value=2.0,
            moves=0.0,
            picks=0.0,
            points=0.0,
            pieces=0.0,
            turns=0.0,
            survival=0.0,
            reply=0.0,
        ),
    )
    assert float(doubled.total) == pytest.approx(2.0 * math.log(3.0))


def test_a_batch_without_moves_picks_or_finished_games() -> None:
    b = batch()
    b["kind"] = torch.tensor([2, 2])
    b["move_rows"] = torch.zeros(0, dtype=torch.int64)
    b["move_slots"] = torch.zeros(0, dtype=torch.int64)
    b["move_targets"] = torch.zeros(0)
    b["pick_rows"] = torch.zeros(0, dtype=torch.int64)
    b["picks"] = torch.zeros((0, 3), dtype=torch.int64)
    b["pick_targets"] = torch.zeros(0)
    b["by_rules"] = torch.zeros(2)
    out = outputs()
    out.moves = torch.zeros(0)
    out.picks = torch.zeros(0, 2)
    parts = compute(out, b, Loss()).parts
    for name in ("moves", "picks", "points", "pieces", "turns", "survival", "reply"):
        assert float(parts[name]) == 0.0, name


def test_log_softmax_within_each_row() -> None:
    logits = torch.tensor([1.0, 2.0, 3.0, 0.0, -5.0])
    rows = torch.tensor([0, 0, 1, 1, 2])
    got = segment_log_softmax(logits, rows, 4)
    want = torch.cat(
        [torch.log_softmax(logits[:2], 0), torch.log_softmax(logits[2:4], 0), torch.zeros(1)]
    )
    assert torch.allclose(got, want)
    assert float(got[4]) == 0.0, "a row of one slot is certain"


@settings(max_examples=200, deadline=None)
@given(
    st.lists(
        st.tuples(st.integers(0, 3), st.floats(-30.0, 30.0, allow_nan=False)),
        min_size=1,
        max_size=24,
    )
)
def test_each_rows_log_softmax_is_its_own(entries: list[tuple[int, float]]) -> None:
    # The law: within each row, the grouped log-softmax is that row's own, whatever the other rows.
    rows = torch.tensor([row for row, _ in entries])
    logits = torch.tensor([logit for _, logit in entries], dtype=torch.float64)
    got = segment_log_softmax(logits, rows, 4)
    for row in range(4):
        mine = rows == row
        if bool(mine.any()):
            assert torch.allclose(got[mine], torch.log_softmax(logits[mine], 0))


def test_a_mean_over_a_mask() -> None:
    assert float(mean_over(torch.tensor([1.0, 2.0, 4.0]), torch.tensor([1.0, 0.0, 1.0]))) == 2.5
    assert float(mean_over(torch.tensor([1.0]), torch.tensor([0.0]))) == 0.0


def test_the_gradient_of_the_move_loss_is_chance_less_target() -> None:
    # Cross-entropy against a softmax: d(loss)/d(logit) = chance - target, for the one move row.
    out = outputs()
    out.moves = torch.tensor([0.0, math.log(3.0)], requires_grad=True)
    compute(out, batch(), Loss()).parts["moves"].backward()
    assert out.moves.grad is not None
    assert torch.allclose(out.moves.grad, torch.tensor([0.25 - 0.5, 0.75 - 0.5]))
