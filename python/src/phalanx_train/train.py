"""Training steps (design-achilles-v0.1 4.4): Nadam with clipping, a warm-up and hand drops of the
learning rate, and KataGo's weight averaging, whose network plays self-play."""

from __future__ import annotations

import copy
from typing import Any

import numpy as np
import torch
from torch import Tensor, nn

from phalanx_train.config import Loss, Train
from phalanx_train.losses import compute
from phalanx_train.model import AchillesNet

#: The training batch's arrays that are whole numbers; the rest are floats.
INTEGERS = frozenset(
    ["kind", "value", "move_slots", "move_rows", "picks", "pick_rows", "points", "pieces", "reply"]
)


def to_tensors(batch: dict[str, Any], device: torch.device) -> dict[str, Tensor]:
    """The engine's training arrays as tensors on ``device``: int64 and float32."""
    tensors: dict[str, Tensor] = {}
    for name, value in batch.items():
        if not isinstance(value, np.ndarray):
            continue
        dtype = torch.int64 if name in INTEGERS else torch.float32
        tensors[name] = torch.as_tensor(value, dtype=dtype).to(device)
    return tensors


def learning_rate(config: Train, step: int) -> float:
    """The learning rate for step ``step``, from 0: the base, times the warm-up factor for the first
    share of the planned steps, and times each hand drop from its step on."""
    rate = config.lr
    if step < config.warmup_share * config.planned_steps:
        rate *= config.warmup_factor
    for at, factor in config.drops:
        if step >= at:
            rate *= factor
    return rate


class Trainer:
    """A network, its optimizer, and the exponential average of its snapshots."""

    def __init__(self, model: AchillesNet, train: Train, loss: Loss) -> None:
        self.model = model
        self.config = train
        self.weights = loss
        self.optimizer = torch.optim.NAdam(
            model.parameters(),
            lr=learning_rate(train, 0),
            betas=(train.beta1, train.beta2),
            eps=train.eps,
            weight_decay=train.weight_decay,
        )
        #: The average of the snapshots (KataGo): the network self-play gets at each hand-over.
        self.average = copy.deepcopy(model)
        self.average.requires_grad_(False)
        self.steps = 0
        self.snapshots = 0

    @property
    def device(self) -> torch.device:
        return next(self.model.parameters()).device

    def step(self, batch: dict[str, Any]) -> dict[str, float]:
        """One step on the engine's training batch; the losses, the learning rate and the gradient's
        norm before clipping."""
        tensors = to_tensors(batch, self.device)
        rate = learning_rate(self.config, self.steps)
        for group in self.optimizer.param_groups:
            group["lr"] = rate
        self.model.train()
        losses = compute(self.model(tensors), tensors, self.weights)
        self.optimizer.zero_grad(set_to_none=True)
        torch.autograd.backward(losses.total)
        norm = nn.utils.clip_grad_norm_(self.model.parameters(), self.config.clip)
        self.optimizer.step()
        self.steps += 1
        if self.steps % self.config.snapshot_every == 0:
            self.snapshot()
        return {**losses.numbers(), "lr": rate, "grad_norm": float(norm)}

    @torch.no_grad()
    def snapshot(self) -> None:
        """Takes a snapshot into the average: each weight becomes ``decay`` of the average's and the
        rest the network's now (KataGo, with decay 0.75)."""
        decay = self.config.ema_decay
        for kept, now in zip(self.average.parameters(), self.model.parameters(), strict=True):
            kept.mul_(decay).add_(now.detach(), alpha=1.0 - decay)
        for kept_buffer, buffer in zip(self.average.buffers(), self.model.buffers(), strict=True):
            kept_buffer.copy_(buffer)
        self.snapshots += 1

    def state_dict(self) -> dict[str, Any]:
        return {
            "model": self.model.state_dict(),
            "average": self.average.state_dict(),
            "optimizer": self.optimizer.state_dict(),
            "steps": self.steps,
            "snapshots": self.snapshots,
        }

    def load_state_dict(self, state: dict[str, Any]) -> None:
        self.model.load_state_dict(state["model"])
        self.average.load_state_dict(state["average"])
        self.optimizer.load_state_dict(state["optimizer"])
        self.steps = int(state["steps"])
        self.snapshots = int(state["snapshots"])
