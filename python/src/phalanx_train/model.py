"""Achilles' network (design-achilles-v0.1 N4-N8, 5.2): a transformer over a token per tile and one
for the whole board, with Shaw-style relative position vectors, and its heads.

- **Value:** win, draw and loss logits for the side to act, from the whole-board token and the
  tiles' mean.
- **Moves:** each move's start tile's query against its end tile's key, one key per facing.
- **Picks:** each striker's query against each of its two targets' keys.
- **Side questions**, for training only: each side's final points and pieces, the turns left, each
  piece's survival, and the opponent's next move over every slot.
"""

from __future__ import annotations

import math
from dataclasses import dataclass
from types import ModuleType
from typing import Any

import numpy as np
import numpy.typing as npt
import torch
from torch import Tensor, nn

from phalanx_train.config import Net

#: The facings a move can end with.
FACINGS = 6


@dataclass(frozen=True)
class Board:
    """What the network knows of the rules' board: sizes and the engine's tables."""

    tiles: int
    slots: int
    features: int
    globals: int
    points_to_win: int
    pieces_per_side: int
    #: Each slot's start token, end token (-1 off the board) and facing: ``[slots, 3]``.
    geometry: npt.NDArray[np.int64]
    #: Each pair of tokens' displacement id, the whole-board token last: ``[tiles + 1, tiles + 1]``.
    displacements: npt.NDArray[np.int64]
    #: The number of displacement ids.
    ids: int

    @classmethod
    def from_engine(cls, engine: ModuleType, rules: str) -> Board:
        layout: dict[str, Any] = engine.layout(rules)
        return cls(
            tiles=int(layout["tiles"]),
            slots=int(layout["slots"]),
            features=int(layout["tile_features"]),
            globals=int(layout["globals"]),
            points_to_win=int(layout["points_to_win"]),
            pieces_per_side=int(layout["pieces_per_side"]),
            geometry=np.asarray(engine.move_geometry(rules), dtype=np.int64),
            displacements=np.asarray(engine.displacements(rules), dtype=np.int64),
            ids=int(layout["displacements"]),
        )

    def position_table(self, position: str) -> tuple[npt.NDArray[np.int64], int] | None:
        """The ids that tie position vectors together, and their count: by displacement for
        ``shaw``, by ordered pair for ``shaw-pair``, and none for ``none``."""
        if position == "shaw":
            return self.displacements, self.ids
        if position == "shaw-pair":
            tokens = self.tiles + 1
            pairs = np.arange(tokens * tokens, dtype=np.int64).reshape(tokens, tokens)
            return pairs, tokens * tokens
        if position == "none":
            return None
        raise ValueError(f"no position scheme {position!r}")


class Attention(nn.Module):
    """Multi-head self-attention with Shaw et al.'s relative position vectors, as Chessformer's
    equations 6 and 7 write it: ``e_ij = (x_i W_Q + aQ_ij)(x_j W_K + aK_ij) / sqrt(d)`` and
    ``z_i = sum_j a_ij (x_j W_V + aV_ij)``, the vectors looked up by each pair's id in ``table``."""

    table: Tensor

    def __init__(self, width: int, heads: int, table: Tensor | None, ids: int) -> None:
        super().__init__()
        self.heads = heads
        self.dim = width // heads
        self.qkv = nn.Linear(width, 3 * width)
        self.out = nn.Linear(width, width)
        self.relative = table is not None
        if table is not None:
            self.register_buffer("table", table, persistent=False)
            self.aq = nn.Embedding(ids, width)
            self.ak = nn.Embedding(ids, width)
            self.av = nn.Embedding(ids, width)
            for vectors in (self.aq, self.ak, self.av):
                nn.init.normal_(vectors.weight, std=0.02)

    def forward(self, x: Tensor) -> Tensor:
        b, n, w = x.shape
        h, d = self.heads, self.dim
        q, k, v = self.qkv(x).view(b, n, 3, h, d).permute(2, 0, 3, 1, 4).unbind(0)
        logits = q @ k.transpose(-1, -2)
        if self.relative:
            aq = self.aq(self.table).view(n, n, h, d)
            ak = self.ak(self.table).view(n, n, h, d)
            av = self.av(self.table).view(n, n, h, d)
            logits = (
                logits
                + torch.einsum("bhid,ijhd->bhij", q, ak)
                + torch.einsum("ijhd,bhjd->bhij", aq, k)
                + torch.einsum("ijhd,ijhd->hij", aq, ak)
            )
        weights = torch.softmax(logits / math.sqrt(d), dim=-1)
        z = weights @ v
        if self.relative:
            z = z + torch.einsum("bhij,ijhd->bhid", weights, av)
        out: Tensor = self.out(z.transpose(1, 2).reshape(b, n, w))
        return out


class Block(nn.Module):
    """A pre-norm transformer layer: attention, then a feedforward of GELUs, each added back."""

    def __init__(self, net: Net, table: Tensor | None, ids: int) -> None:
        super().__init__()
        self.norm1 = nn.LayerNorm(net.width)
        self.attention = Attention(net.width, net.heads, table, ids)
        self.norm2 = nn.LayerNorm(net.width)
        self.feedforward = nn.Sequential(
            nn.Linear(net.width, net.feedforward), nn.GELU(), nn.Linear(net.feedforward, net.width)
        )

    def forward(self, x: Tensor) -> Tensor:
        x = x + self.attention(self.norm1(x))
        out: Tensor = x + self.feedforward(self.norm2(x))
        return out


@dataclass
class Outputs:
    """The network's outputs for a training batch."""

    #: Win, draw and loss logits: ``[rows, 3]``.
    value: Tensor
    #: A logit for each listed slot: ``[slots listed]``.
    moves: Tensor
    #: Two logits for each listed pick: ``[picks listed, 2]``.
    picks: Tensor
    #: Each side's final points, own first: ``[rows, 2, points_to_win + 1]``.
    points: Tensor
    #: Each side's final pieces, own first: ``[rows, 2, pieces_per_side + 1]``.
    pieces: Tensor
    #: The turns left over twice the round limit, from 0 to 1: ``[rows]``.
    turns: Tensor
    #: Each tile's piece's survival, as a logit: ``[rows, tiles]``.
    survival: Tensor
    #: The opponent's next move over every slot, off-board slots at -inf: ``[rows, slots]``.
    reply: Tensor


class AchillesNet(nn.Module):
    """Achilles' network (design-achilles-v0.1 5.2)."""

    start: Tensor
    end: Tensor
    facing: Tensor
    on_board: Tensor
    flat: Tensor

    def __init__(self, net: Net, board: Board) -> None:
        super().__init__()
        self.config = net
        self.board = board
        w = net.width
        self.tile_in = nn.Linear(board.features, w)
        self.global_in = nn.Linear(board.globals, w)
        position = board.position_table(net.position)
        table = torch.as_tensor(position[0]) if position is not None else None
        ids = position[1] if position is not None else 0
        self.blocks = nn.ModuleList(Block(net, table, ids) for _ in range(net.layers))
        self.norm = nn.LayerNorm(w)
        self.value = nn.Sequential(nn.Linear(2 * w, w), nn.GELU(), nn.Linear(w, 3))
        self.move_q = nn.Linear(w, w)
        self.move_k = nn.Linear(w, FACINGS * w)
        self.pick_q = nn.Linear(w, w)
        self.pick_k = nn.Linear(w, w)
        self.points = nn.Linear(2 * w, 2 * (board.points_to_win + 1))
        self.pieces = nn.Linear(2 * w, 2 * (board.pieces_per_side + 1))
        self.turns = nn.Linear(2 * w, 1)
        self.survival = nn.Linear(w, 1)
        self.reply_q = nn.Linear(w, w)
        self.reply_k = nn.Linear(w, FACINGS * w)
        geometry = torch.as_tensor(board.geometry)
        self.register_buffer("start", geometry[:, 0].clone(), persistent=False)
        self.register_buffer("end", geometry[:, 1].clamp(min=0), persistent=False)
        self.register_buffer("facing", geometry[:, 2].clone(), persistent=False)
        self.register_buffer("on_board", geometry[:, 1] >= 0, persistent=False)
        flat = (geometry[:, 0] * board.tiles + geometry[:, 1].clamp(min=0)) * FACINGS + geometry[
            :, 2
        ]
        self.register_buffer("flat", flat, persistent=False)

    def trunk(self, tiles: Tensor, globals_: Tensor) -> Tensor:
        """Every token after the last layer: ``[rows, tiles + 1, width]``."""
        x = torch.cat([self.tile_in(tiles), self.global_in(globals_).unsqueeze(1)], dim=1)
        for block in self.blocks:
            x = block(x)
        out: Tensor = self.norm(x)
        return out

    @staticmethod
    def pooled(x: Tensor) -> Tensor:
        """The whole-board token beside the tiles' mean: ``[rows, 2 * width]``."""
        return torch.cat([x[:, -1], x[:, :-1].mean(dim=1)], dim=-1)

    def move_logits(self, x: Tensor, rows: Tensor, slots: Tensor) -> Tensor:
        """The listed slots' logits (design-achilles-v0.1 N4): row ``rows[m]``'s start query against
        its end key for the slot's facing, over the square root of the width."""
        tiles = x[:, :-1]
        q: Tensor = self.move_q(tiles)
        k: Tensor = self.move_k(tiles)
        k = k.view(k.shape[0], k.shape[1], FACINGS, -1)
        start, end, facing = self.start[slots], self.end[slots], self.facing[slots]
        logits = (q[rows, start] * k[rows, end, facing]).sum(-1)
        return logits / math.sqrt(q.shape[-1])

    def dense_logits(self, x: Tensor, query: nn.Linear, key: nn.Linear) -> Tensor:
        """Every slot's logit, ``[rows, slots]``, from ``query`` and ``key``; -inf off the board."""
        tiles = x[:, :-1]
        q: Tensor = query(tiles)
        k: Tensor = key(tiles)
        k = k.view(k.shape[0], k.shape[1], FACINGS, -1)
        scores = torch.einsum("bip,bjfp->bijf", q, k) / math.sqrt(q.shape[-1])
        logits = scores.flatten(1)[:, self.flat]
        return logits.masked_fill(~self.on_board, float("-inf"))

    def pick_logits(self, x: Tensor, rows: Tensor, picks: Tensor) -> Tensor:
        """Each listed striker's two logits (design-achilles-v0.1 N5): its query against each
        target's key, over the square root of the width: ``[picks, 2]``."""
        tiles = x[:, :-1]
        q: Tensor = self.pick_q(tiles)
        k: Tensor = self.pick_k(tiles)
        striker = q[rows, picks[:, 0]]
        first = (striker * k[rows, picks[:, 1]]).sum(-1)
        second = (striker * k[rows, picks[:, 2]]).sum(-1)
        return torch.stack([first, second], dim=-1) / math.sqrt(q.shape[-1])

    def infer(
        self,
        tiles: Tensor,
        globals_: Tensor,
        slot_rows: Tensor,
        slots: Tensor,
        pick_rows: Tensor,
        picks: Tensor,
    ) -> tuple[Tensor, Tensor, Tensor]:
        """What the search asks (design-achilles-v0.1 3.1): value logits, the listed moves' logits
        and the listed picks' logits."""
        x = self.trunk(tiles, globals_)
        value: Tensor = self.value(self.pooled(x))
        return value, self.move_logits(x, slot_rows, slots), self.pick_logits(x, pick_rows, picks)

    def forward(self, batch: dict[str, Tensor]) -> Outputs:
        """Every output for a training batch (design-achilles-v0.1 4.3)."""
        x = self.trunk(batch["tiles"], batch["globals"])
        pooled = self.pooled(x)
        rows = x.shape[0]
        return Outputs(
            value=self.value(pooled),
            moves=self.move_logits(x, batch["move_rows"], batch["move_slots"]),
            picks=self.pick_logits(x, batch["pick_rows"], batch["picks"]),
            points=self.points(pooled).view(rows, 2, -1),
            pieces=self.pieces(pooled).view(rows, 2, -1),
            turns=torch.sigmoid(self.turns(pooled)).squeeze(-1),
            survival=self.survival(x[:, :-1]).squeeze(-1),
            reply=self.dense_logits(x, self.reply_q, self.reply_k),
        )


def parameters(model: nn.Module) -> int:
    """The model's trainable parameters."""
    return sum(p.numel() for p in model.parameters() if p.requires_grad)


def device(name: str) -> torch.device:
    """The device for ``name``: ``auto`` takes Apple's GPU or NVIDIA's when there is one."""
    if name != "auto":
        return torch.device(name)
    if torch.backends.mps.is_available():
        return torch.device("mps")
    if torch.cuda.is_available():
        return torch.device("cuda")
    return torch.device("cpu")
