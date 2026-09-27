"""The network (design-achilles-v0.1 N4-N8, 5.2): its outputs' shapes, moves scored as start queries
against end keys the same way for the search and for training, off-board slots never scored, picks
as striker queries against target keys, and the relative attention's law: relabelling the tiles,
with their displacements, relabels the outputs."""

from __future__ import annotations

import itertools
import math

import numpy as np
import pytest
import torch
from conftest import tiny

from phalanx_train.model import AchillesNet, Attention, Board, device, parameters


def inputs(rows: int, board: Board, seed: int = 0) -> tuple[torch.Tensor, torch.Tensor]:
    g = torch.Generator().manual_seed(seed)
    tiles = torch.rand(rows, board.tiles, board.features, generator=g)
    globals_ = torch.rand(rows, board.globals, generator=g)
    return tiles, globals_


def training_batch(rows: int, board: Board) -> dict[str, torch.Tensor]:
    tiles, globals_ = inputs(rows, board)
    return {
        "tiles": tiles,
        "globals": globals_,
        "move_rows": torch.tensor([0, 0, 1]),
        "move_slots": torch.tensor([0, 3, 1]),
        "pick_rows": torch.tensor([1]),
        "picks": torch.tensor([[0, 1, 2]]),
    }


def test_the_outputs_shapes(net: AchillesNet, board: Board) -> None:
    out = net(training_batch(2, board))
    assert out.value.shape == (2, 3)
    assert out.moves.shape == (3,)
    assert out.picks.shape == (1, 2)
    assert out.points.shape == (2, 2, board.points_to_win + 1)
    assert out.pieces.shape == (2, 2, board.pieces_per_side + 1)
    assert out.turns.shape == (2,)
    assert bool(((out.turns > 0) & (out.turns < 1)).all()), "a share of the game"
    assert out.survival.shape == (2, board.tiles)
    assert out.reply.shape == (2, board.slots)


def test_moves_are_scored_the_same_for_the_search_and_for_training(
    net: AchillesNet, board: Board
) -> None:
    # Every listed slot's logit is the dense table's at that slot; the dense table is the start
    # query against the end key for the facing, over the root of the width.
    tiles, globals_ = inputs(2, board)
    x = net.trunk(tiles, globals_)
    rows = torch.tensor([0, 0, 1, 1, 1])
    slots = torch.tensor([0, 3, 0, 1, 3])
    sparse = net.move_logits(x, rows, slots)
    dense = net.dense_logits(x, net.move_q, net.move_k)
    assert torch.allclose(sparse, dense[rows, slots], atol=1e-6)
    q = net.move_q(x[:, :-1])
    k = net.move_k(x[:, :-1]).view(2, board.tiles, 6, -1)
    start, end, facing = board.geometry[1]
    by_hand = (q[1, start] * k[1, end, facing]).sum() / math.sqrt(8)
    assert torch.allclose(dense[1, 1], by_hand, atol=1e-6), "slot 1: tile 1 to 2, facing S"


def test_off_board_slots_are_never_scored(net: AchillesNet, board: Board) -> None:
    tiles, globals_ = inputs(3, board)
    x = net.trunk(tiles, globals_)
    dense = net.dense_logits(x, net.reply_q, net.reply_k)
    assert bool(torch.isneginf(dense[:, 2]).all()), "slot 2 steps off the board"
    assert bool(torch.isfinite(dense[:, [0, 1, 3]]).all())


def test_picks_are_striker_queries_against_target_keys(net: AchillesNet, board: Board) -> None:
    tiles, globals_ = inputs(2, board)
    x = net.trunk(tiles, globals_)
    logits = net.pick_logits(x, torch.tensor([1, 0]), torch.tensor([[0, 1, 2], [2, 2, 0]]))
    q = net.pick_q(x[:, :-1])
    k = net.pick_k(x[:, :-1])
    root = math.sqrt(8)
    assert torch.allclose(logits[0, 0], (q[1, 0] * k[1, 1]).sum() / root, atol=1e-6)
    assert torch.allclose(logits[0, 1], (q[1, 0] * k[1, 2]).sum() / root, atol=1e-6)
    assert torch.allclose(logits[1, 1], (q[0, 2] * k[0, 0]).sum() / root, atol=1e-6)
    # Swapping a striker's targets swaps its logits.
    swapped = net.pick_logits(x, torch.tensor([1]), torch.tensor([[0, 2, 1]]))
    assert torch.allclose(swapped[0], logits[0].flip(0), atol=1e-6)


def test_the_search_gets_what_training_sees(net: AchillesNet, board: Board) -> None:
    batch = training_batch(2, board)
    net.eval()
    out = net(batch)
    value, moves, picks = net.infer(
        batch["tiles"],
        batch["globals"],
        batch["move_rows"],
        batch["move_slots"],
        batch["pick_rows"],
        batch["picks"],
    )
    assert torch.allclose(value, out.value)
    assert torch.allclose(moves, out.moves)
    assert torch.allclose(picks, out.picks)
    empty = net.infer(
        batch["tiles"],
        batch["globals"],
        torch.zeros(0, dtype=torch.int64),
        torch.zeros(0, dtype=torch.int64),
        torch.zeros(0, dtype=torch.int64),
        torch.zeros((0, 3), dtype=torch.int64),
    )
    assert empty[1].shape == (0,), "a batch of values alone"
    assert empty[2].shape == (0, 2)


def relabelled(board: Board, order: list[int]) -> Board:
    """The board with its tiles renumbered: new tile t is old tile ``order[t]``, the whole-board
    token last; the displacements and geometry follow."""
    tokens = [*order, board.tiles]
    new_of = {old: new for new, old in enumerate(order)}
    geometry = board.geometry.copy()
    geometry[:, 0] = [new_of[s] for s in board.geometry[:, 0]]
    geometry[:, 1] = [new_of[e] if e >= 0 else -1 for e in board.geometry[:, 1]]
    return Board(
        tiles=board.tiles,
        slots=board.slots,
        features=board.features,
        globals=board.globals,
        points_to_win=board.points_to_win,
        pieces_per_side=board.pieces_per_side,
        geometry=geometry,
        displacements=board.displacements[np.ix_(tokens, tokens)],
        ids=board.ids,
    )


@pytest.mark.parametrize("order", [list(p) for p in itertools.permutations(range(3))])
@pytest.mark.parametrize("position", ["shaw", "none"])
def test_relabelling_the_tiles_relabels_the_outputs(
    board: Board, position: str, order: list[int]
) -> None:
    # The same weights on the board with its tiles renumbered, fed the renumbered tiles, give the
    # same whole-board token and the renumbered tile tokens: attention sees only features and
    # displacements.
    torch.manual_seed(1)
    first = AchillesNet(tiny(position), board)
    second = AchillesNet(tiny(position), relabelled(board, order))
    second.load_state_dict(first.state_dict())
    tiles, globals_ = inputs(2, board, seed=4)
    x1 = first.trunk(tiles, globals_)
    x2 = second.trunk(tiles[:, order], globals_)
    assert torch.allclose(x2[:, :-1], x1[:, order], atol=1e-5)
    assert torch.allclose(x2[:, -1], x1[:, -1], atol=1e-5)
    # A move keeps its logit under its tiles' new numbers.
    slots = torch.tensor([0, 1, 3])
    rows = torch.tensor([0, 1, 1])
    moved = second.move_logits(x2, rows, slots)
    assert torch.allclose(first.move_logits(x1, rows, slots), moved, atol=1e-5)


def test_position_vectors_per_pair_are_one_per_ordered_pair(board: Board) -> None:
    table, ids = board.position_table("shaw-pair") or (None, 0)
    assert table is not None
    assert ids == 16, "four tokens, sixteen ordered pairs"
    assert table.tolist() == [[0, 1, 2, 3], [4, 5, 6, 7], [8, 9, 10, 11], [12, 13, 14, 15]]
    pairs = AchillesNet(tiny("shaw-pair"), board)
    assert pairs.blocks[0].attention.aq.weight.shape == (16, 8)
    shaw = AchillesNet(tiny("shaw"), board)
    assert shaw.blocks[0].attention.aq.weight.shape == (6, 8), "six displacement ids"
    assert board.position_table("none") is None
    with pytest.raises(ValueError, match="no position scheme"):
        board.position_table("rotary")


def test_without_position_vectors_attention_is_plain() -> None:
    attention = Attention(8, 2, None, 0)
    assert not attention.relative
    x = torch.rand(2, 4, 8)
    q, k, v = attention.qkv(x).view(2, 4, 3, 2, 4).permute(2, 0, 3, 1, 4).unbind(0)
    weights = torch.softmax(q @ k.transpose(-1, -2) / 2.0, dim=-1)
    by_hand = attention.out((weights @ v).transpose(1, 2).reshape(2, 4, 8))
    assert torch.allclose(attention(x), by_hand, atol=1e-6)


def test_shaw_vectors_enter_queries_keys_and_values() -> None:
    # One head, two tokens, the table [[0, 1], [2, 0]]: with the input's projections zeroed, each
    # logit is aQ_ij · aK_ij and each output the average of aV_ij under those weights.
    table = torch.tensor([[0, 1], [2, 0]])
    attention = Attention(2, 1, table, 3)
    with torch.no_grad():
        attention.qkv.weight.zero_()
        attention.qkv.bias.zero_()
        attention.out.weight.copy_(torch.eye(2))
        attention.out.bias.zero_()
        attention.aq.weight.copy_(torch.tensor([[1.0, 0.0], [0.0, 1.0], [1.0, 1.0]]))
        attention.ak.weight.copy_(torch.tensor([[2.0, 0.0], [0.0, 3.0], [1.0, 0.0]]))
        attention.av.weight.copy_(torch.tensor([[1.0, 2.0], [3.0, 4.0], [5.0, 6.0]]))
    out = attention(torch.zeros(1, 2, 2))
    # Token 0 sees ids 0 and 1: logits 2 and 3 over √2; token 1 sees ids 2 and 0: logits 1 and 2.
    w0 = torch.softmax(torch.tensor([2.0, 3.0]) / math.sqrt(2), dim=0)
    w1 = torch.softmax(torch.tensor([1.0, 2.0]) / math.sqrt(2), dim=0)
    v = attention.av.weight.detach()
    want = torch.stack([w0[0] * v[0] + w0[1] * v[1], w1[0] * v[2] + w1[1] * v[0]])
    assert torch.allclose(out[0], want, atol=1e-6)


def test_the_standard_size_and_the_device() -> None:
    # 6 layers of 128 on the standard board, 61 tiles and 6,954 slots with 218 displacement ids.
    geometry = np.zeros((6954, 3), dtype=np.int64)
    board = Board(
        tiles=61, slots=6954, features=26, globals=13, points_to_win=5, pieces_per_side=11,
        geometry=geometry, displacements=np.zeros((62, 62), dtype=np.int64), ids=218,
    )  # fmt: skip
    from phalanx_train.config import Net

    count = parameters(AchillesNet(Net(), board))
    # Per layer: attention 4 · 128² + 4 · 128, three tables of 218 · 128, norms 4 · 128, feedforward
    # 2 · 128 · 512 + 512 + 128; and the embeddings and heads around them.
    layer = 4 * 128 * 128 + 4 * 128 + 3 * 218 * 128 + 4 * 128 + 2 * 128 * 512 + 512 + 128
    heads = (
        (26 + 1) * 128 + (13 + 1) * 128 + 2 * 128
        + (256 + 1) * 128 + (128 + 1) * 3
        + (128 + 1) * 128 + (128 + 1) * 768 + 2 * (128 + 1) * 128
        + (256 + 1) * 12 + (256 + 1) * 24 + (256 + 1) + (128 + 1)
        + (128 + 1) * 128 + (128 + 1) * 768
    )  # fmt: skip
    assert count == 6 * layer + heads
    assert device("cpu") == torch.device("cpu")
    assert device("auto").type in ("cpu", "mps", "cuda")
