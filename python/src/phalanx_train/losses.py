"""What each game teaches (design-achilles-v0.1 N12, 4.3): the three main targets and the five side
questions, each a cross-entropy or a squared error, weighted by the run's knobs.

- **Value:** the result for the side to act as a category, win, draw or loss; every row.
- **Moves:** each move row's visit shares over its legal slots, against the softmax over those
  slots.
- **Picks:** each striker's chance of its first target, against the softmax of its two logits; the
  strikers' losses add up within a row, as the product of their chances makes the row's.
- **Side questions**, only where the game ended by the rules: each side's final points and pieces as
  categories, the turns left by squared error, each piece's survival by binary cross-entropy, and,
  at move rows, the opponent's next move over every slot.
"""

from __future__ import annotations

from dataclasses import dataclass

import torch
from torch import Tensor
from torch.nn import functional as F  # noqa: N812 (PyTorch's own name for it)

from phalanx_train.config import Loss
from phalanx_train.model import Outputs

#: The losses' names, in order.
NAMES = ("value", "moves", "picks", "points", "pieces", "turns", "survival", "reply")


@dataclass
class Losses:
    """Each loss, and their weighted sum."""

    total: Tensor
    parts: dict[str, Tensor]

    def numbers(self) -> dict[str, float]:
        """Every loss as a float, for the log."""
        out = {name: float(value.detach()) for name, value in self.parts.items()}
        out["total"] = float(self.total.detach())
        return out


def segment_log_softmax(logits: Tensor, rows: Tensor, count: int) -> Tensor:
    """The log-softmax of ``logits`` within each row's group: ``logits[m]`` belongs to row
    ``rows[m]`` of ``count``."""
    lowest = torch.full((count,), float("-inf"), dtype=logits.dtype, device=logits.device)
    top = lowest.scatter_reduce(0, rows, logits, reduce="amax", include_self=True)
    shifted = logits - top[rows]
    sums = torch.zeros(count, dtype=logits.dtype, device=logits.device).index_add(
        0, rows, shifted.exp()
    )
    return shifted - sums.log()[rows]


def mean_over(values: Tensor, mask: Tensor) -> Tensor:
    """The mean of ``values`` where ``mask`` is 1, or 0 where it is nowhere 1."""
    total = (values * mask).sum()
    return total / mask.sum().clamp(min=1.0)


def compute(out: Outputs, batch: dict[str, Tensor], weights: Loss) -> Losses:
    """Every loss for a batch, and their sum under ``weights``."""
    rows = batch["value"].shape[0]
    parts: dict[str, Tensor] = {}
    parts["value"] = F.cross_entropy(out.value, batch["value"])
    move_rows = batch["move_rows"]
    moving = (batch["kind"] == 0).to(out.value.dtype)
    if move_rows.numel():
        logp = segment_log_softmax(out.moves, move_rows, rows)
        parts["moves"] = -(batch["move_targets"] * logp).sum() / moving.sum().clamp(min=1.0)
    else:
        parts["moves"] = out.value.new_zeros(())
    picking = (batch["kind"] > 0).to(out.value.dtype)
    if batch["pick_rows"].numel():
        logp2 = F.log_softmax(out.picks, dim=-1)
        first = batch["pick_targets"]
        per = -(first * logp2[:, 0] + (1.0 - first) * logp2[:, 1])
        parts["picks"] = per.sum() / picking.sum().clamp(min=1.0)
    else:
        parts["picks"] = out.value.new_zeros(())
    finished = batch["by_rules"]
    for name, logits in (("points", out.points), ("pieces", out.pieces)):
        classes = logits.shape[-1]
        per = F.cross_entropy(
            logits.reshape(-1, classes), batch[name].reshape(-1), reduction="none"
        )
        parts[name] = mean_over(per.view(rows, 2), finished.unsqueeze(1).expand(rows, 2))
    parts["turns"] = mean_over((out.turns - batch["turns_left"]) ** 2, finished)
    survival = F.binary_cross_entropy_with_logits(out.survival, batch["survival"], reduction="none")
    parts["survival"] = mean_over(survival, batch["survival_mask"] * finished.unsqueeze(1))
    replied = (batch["reply"] >= 0) & (finished > 0)
    if bool(replied.any()):
        parts["reply"] = F.cross_entropy(out.reply[replied], batch["reply"][replied])
    else:
        parts["reply"] = out.value.new_zeros(())
    total = sum((getattr(weights, name) * parts[name] for name in NAMES), out.value.new_zeros(()))
    return Losses(total=total, parts=parts)
