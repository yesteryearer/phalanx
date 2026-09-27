"""Training steps (design-achilles-v0.1 4.4): the learning rate's schedule, the snapshots' average
worked by hand, and a step that is exactly one Nadam step on the batch's losses, clipped."""

from __future__ import annotations

import copy
import io

import numpy as np
import pytest
import torch
from conftest import tiny
from fakes import training_batch

from phalanx_train.config import Loss, Train
from phalanx_train.losses import compute
from phalanx_train.model import AchillesNet, Board
from phalanx_train.train import INTEGERS, Trainer, learning_rate, to_tensors


def test_the_learning_rate() -> None:
    config = Train(lr=5e-4, planned_steps=1000, warmup_share=0.05, drops=[[100, 0.3], [200, 0.5]])
    assert learning_rate(config, 0) == pytest.approx(5e-4 / 3)
    assert learning_rate(config, 49) == pytest.approx(5e-4 / 3), "the first 5% of 1,000 steps"
    assert learning_rate(config, 50) == pytest.approx(5e-4)
    assert learning_rate(config, 100) == pytest.approx(1.5e-4)
    assert learning_rate(config, 250) == pytest.approx(7.5e-5)


def test_the_batch_becomes_tensors() -> None:
    batch = training_batch(3, np.random.default_rng(0))
    tensors = to_tensors(batch, torch.device("cpu"))
    assert "rows" not in tensors
    for name, tensor in tensors.items():
        assert tensor.dtype == (torch.int64 if name in INTEGERS else torch.float32), name
    assert tensors["tiles"].shape == (3, 3, 26)


def test_a_snapshot_averages_by_hand(board: Board) -> None:
    trainer = Trainer(AchillesNet(tiny(), board), Train(), Loss())
    with torch.no_grad():
        for p in trainer.average.parameters():
            p.zero_()
        for p in trainer.model.parameters():
            p.fill_(1.0)
    trainer.snapshot()
    assert all(bool((p == 0.25).all()) for p in trainer.average.parameters()), "¾ of 0 and ¼ of 1"
    trainer.snapshot()
    assert all(bool((p == 0.4375).all()) for p in trainer.average.parameters()), "¾ of ¼ and ¼ of 1"
    assert trainer.snapshots == 2
    assert not any(p.requires_grad for p in trainer.average.parameters())


def test_a_step_is_one_nadam_step_on_the_losses(board: Board) -> None:
    torch.manual_seed(3)
    model = AchillesNet(tiny(), board)
    twin = copy.deepcopy(model)
    config = Train(lr=1e-2, clip=0.5, planned_steps=10, warmup_share=0.0)
    trainer = Trainer(model, config, Loss())
    batch = training_batch(4, np.random.default_rng(1))
    numbers = trainer.step(batch)
    # By hand: the same losses, backward, clipped to a norm of 0.5, and one Nadam step.
    optimizer = torch.optim.NAdam(
        twin.parameters(), lr=1e-2, betas=(0.9, 0.98), eps=1e-7, weight_decay=1e-4
    )
    tensors = to_tensors(batch, torch.device("cpu"))
    twin.train()
    losses = compute(twin(tensors), tensors, Loss())
    losses.total.backward()
    norm = torch.nn.utils.clip_grad_norm_(twin.parameters(), 0.5)
    optimizer.step()
    for mine, theirs in zip(model.parameters(), twin.parameters(), strict=True):
        assert torch.allclose(mine, theirs, atol=1e-7)
    assert numbers["total"] == pytest.approx(losses.total.item())
    assert numbers["grad_norm"] == pytest.approx(float(norm))
    assert numbers["lr"] == 1e-2
    assert trainer.steps == 1


def test_snapshots_come_every_so_many_steps(board: Board) -> None:
    trainer = Trainer(AchillesNet(tiny(), board), Train(snapshot_every=2), Loss())
    rng = np.random.default_rng(5)
    for _ in range(5):
        trainer.step(training_batch(2, rng))
    assert (trainer.steps, trainer.snapshots) == (5, 2)


def test_a_trainers_state_round_trips(board: Board) -> None:
    torch.manual_seed(0)
    first = Trainer(AchillesNet(tiny(), board), Train(snapshot_every=1), Loss())
    rng = np.random.default_rng(2)
    for _ in range(3):
        first.step(training_batch(2, rng))
    torch.manual_seed(9)
    second = Trainer(AchillesNet(tiny(), board), Train(snapshot_every=1), Loss())
    # Through bytes, as a checkpoint goes: an optimizer loading another live one's state would share
    # its tensors.
    saved = io.BytesIO()
    torch.save(first.state_dict(), saved)
    saved.seek(0)
    second.load_state_dict(torch.load(saved, weights_only=False))
    assert (second.steps, second.snapshots) == (3, 3)
    batch = training_batch(2, rng)
    a, b = first.step(batch), second.step(batch)
    assert a == b
    for x, y in zip(first.model.parameters(), second.model.parameters(), strict=True):
        assert torch.equal(x, y)
