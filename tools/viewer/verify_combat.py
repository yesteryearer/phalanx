"""Checks every combat of replayed games against the combat rules of spec 3.2, 3.3 and 3.7, computed here
independently of the engine, and checks that health changes only in combat.

For each turn: the strikers and their targets (the side's pick where a striker has two enemies in front),
each strike's attack (1, plus depth, plus 1 on the centre; depth by the game's own ruleset, whose support rule
is rules v2's or v3's and v4's), each defender's armor in the most exposed
direction struck (front 1 + breadth, side 0, rear -1), the damage (attack less armor, rounded down, never
below 0; under rules v4, each direction's attack less that direction's armor, added up and then rounded
down), and who falls; and that the position after the move carries every piece's health unchanged
from the position before it, and the position after the combat is the one before it less the damage.

Usage: verify_combat.py <replay json>...; FORCE_RULES=<ruleset id> judges every game under that ruleset
instead of its own, to show that the check tells the rules apart."""

from __future__ import annotations

import json
import os
import re
import sys

DIRS = [(1, 0), (0, 1), (-1, 1), (-1, 0), (0, -1), (1, -1)]
FACINGS = {"N": 0, "NE": 1, "SE": 2, "S": 3, "SW": 4, "NW": 5}
PIECE = re.compile(r"^([AS])H([a-i])([1-9])(NE|NW|SE|SW|N|S)(\d+)(\*?)$")
CENTRE = (0, 0)


def tile(name: str) -> tuple[int, int]:
    return ord(name[0]) - 97 - 4, 5 - int(name[1:])


def name(t: tuple[int, int]) -> str:
    return chr(97 + t[0] + 4) + str(5 - t[1])


def parse(ppn: str) -> dict[tuple[int, int], dict]:
    out = {}
    for w in ppn.split(" = ")[0].split()[4:]:
        m = PIECE.match(w)
        assert m, w
        out[tile(m.group(2) + m.group(3))] = {"side": m.group(1), "f": FACINGS[m.group(4)], "hp": int(m.group(5)),
                                              "fresh": m.group(6) == "*"}
    return out


def at(t: tuple[int, int], k: int) -> tuple[int, int]:
    return t[0] + DIRS[k][0], t[1] + DIRS[k][1]


def group(defender: dict, dt: tuple[int, int], striker_t: tuple[int, int]) -> str:
    """The group of the striker's slot relative to the defender's facing (spec 3.2)."""
    k = next(k for k in range(6) if at(dt, k) == striker_t)
    j = (k - defender["f"]) % 6
    return "front" if j in (4, 5) else "side" if j in (0, 3) else "rear"


def flank_tiles(t: tuple[int, int], f: int) -> dict[str, list[tuple[int, int]]]:
    """A piece's right flank is its right side tile and its front-right tile; its left flank, its left side
    tile and its front-left tile (glossary)."""
    return {"right": [at(t, f % 6), at(t, (f + 5) % 6)], "left": [at(t, (f + 3) % 6), at(t, (f + 4) % 6)]}


def wall(board: dict, a: tuple[int, int], b: tuple[int, int]) -> bool:
    pa, pb = board[a], board[b]
    if pa["side"] != pb["side"]:
        return False
    fa, fb = flank_tiles(a, pa["f"]), flank_tiles(b, pb["f"])
    return (b in fa["right"] and a in fb["left"]) or (b in fa["left"] and a in fb["right"])


def breadth(board: dict, t: tuple[int, int]) -> int:
    fl = flank_tiles(t, board[t]["f"])
    return sum(any(n in board and n != t and wall(board, t, n) for n in fl[side]) for side in ("right", "left"))


def front(t: tuple[int, int], f: int) -> list[tuple[int, int]]:
    return [at(t, (f + 4) % 6), at(t, (f + 5) % 6)]


def same_facing(rules: str) -> bool:
    """Whether the ruleset supports by the same facing, rules v3's and v4's: `phalanx-v3`, `phalanx-v4`, or
    a custom id with `support=same`. Every other id has rules v2's."""
    return rules in ("phalanx-v3", "phalanx-v4") or ",support=same" in rules


def by_direction(rules: str) -> bool:
    """Whether the ruleset tallies each direction against its own armor, rules v4's: `phalanx-v4`, or a
    custom id that ends in `tally=direction`. Every other id tallies against the weakest direction."""
    return rules == "phalanx-v4" or rules.endswith(",tally=direction")


def supporters(board: dict, t: tuple[int, int], same: bool) -> list[tuple[int, int]]:
    """Friends in the piece's rear tiles that support it (spec 3.3): under rules v3, those that face the
    same way; under rules v2, those that have it in one of their front tiles."""
    p = board[t]
    out = []
    for k in ((p["f"] + 1) % 6, (p["f"] + 2) % 6):
        n = at(t, k)
        if n in board and board[n]["side"] == p["side"]:
            if (board[n]["f"] == p["f"]) if same else (t in front(n, board[n]["f"])):
                out.append(n)
    return out


def attack_half(board: dict, t: tuple[int, int], same: bool) -> int:
    """A strike's attack in half-points: 1, plus half a point for each supporter and for each distinct
    friend supporting one of them, plus 1 on the centre."""
    first = supporters(board, t, same)
    second = {s2 for s in first for s2 in supporters(board, s, same)}
    return 2 + len(first) + len(second) + (2 if t == CENTRE else 0)


def picks_of(texts: list[str]) -> dict[tuple[int, int], tuple[int, int]]:
    out = {}
    for text in texts:
        for part in text.split(":", 1)[1].split():
            s, d = part.split(">")
            out[tile(s)] = tile(d)
    return out


def combat(board: dict, picks: dict, same: bool, direction: bool) -> tuple[list, dict]:
    strikes = []
    for t, p in board.items():
        enemies = [n for n in front(t, p["f"]) if n in board and board[n]["side"] != p["side"]]
        if len(enemies) == 1:
            strikes.append((t, enemies[0]))
        elif len(enemies) == 2:
            assert t in picks, f"{name(t)} has two enemies in front and no pick"
            assert picks[t] in enemies, f"{name(t)} picks {name(picks[t])}, not in front"
            strikes.append((t, picks[t]))
    damage = {}
    for d in {d for _, d in strikes}:
        on = [s for s, dd in strikes if dd == d]
        armor_of = {"front": 1 + breadth(board, d), "side": 0, "rear": -1}
        if direction:
            # Each direction's strikes against that direction's armor, what gets through added up.
            through = 0
            for g in ("front", "side", "rear"):
                these = [s for s in on if group(board[d], d, s) == g]
                if these:
                    total = sum(attack_half(board, s, same) for s in these)
                    through += max(0, total - 2 * armor_of[g])
            damage[d] = through // 2
        else:
            total = sum(attack_half(board, s, same) for s in on)
            groups = {group(board[d], d, s) for s in on}
            weakest = "rear" if "rear" in groups else "side" if "side" in groups else "front"
            damage[d] = max(0, total - 2 * armor_of[weakest]) // 2
    return strikes, damage


def check(game: dict) -> tuple[int, int]:
    # Games recorded before rules v3 carry no ruleset, and were all played under rules v2.
    rules = os.environ.get("FORCE_RULES") or game.get("rules", "phalanx-v2")
    same, direction = same_facing(rules), by_direction(rules)
    before = parse(game["start"])
    combats = strikes_checked = 0
    for p in game["plies"]:
        mid, pos = parse(p["mid"]), parse(p["pos"])
        # The move changes only the mover's tile, facing and stepped mark; every health carries over.
        moved = {t for t in before if t not in mid or mid[t]["f"] != before[t]["f"]} | {t for t in mid if t not in before}
        assert len(moved) <= 2, (p["t"], [name(t) for t in moved])
        assert sorted(v["hp"] for v in before.values()) == sorted(v["hp"] for v in mid.values()), f"turn {p['t']}: health changed outside combat"
        for t in mid:
            if t in before and t not in moved:
                assert mid[t] == before[t], f"turn {p['t']}: {name(t)} changed without moving"
        strikes, damage = combat(mid, picks_of(p["picks"]), same, direction)
        engine_strikes = sorted((tile(a), tile(d)) for a, d in p["strikes"])
        assert sorted(strikes) == engine_strikes, f"turn {p['t']}: strikes {sorted(strikes)} vs engine {engine_strikes}"
        engine_damage = {tile(d): n for d, n in p["hits"]}
        assert damage == engine_damage, f"turn {p['t']}: damage { {name(k): v for k, v in damage.items()} } vs engine { {name(k): v for k, v in engine_damage.items()} }"
        fell = {t for t, n in damage.items() if mid[t]["hp"] - n <= 0}
        assert fell == {tile(t) for t in p["fell"]}, f"turn {p['t']}: fell"
        after = {t: dict(v, hp=v["hp"] - damage.get(t, 0)) for t, v in mid.items() if t not in fell}
        assert after == pos, f"turn {p['t']}: the position after the combat differs"
        combats += bool(strikes)
        strikes_checked += len(strikes)
        before = pos
    return combats, strikes_checked


total_games = total_combats = total_strikes = 0
for path in sys.argv[1:]:
    for game in json.load(open(path))["games"]:
        c, s = check(game)
        total_games += 1
        total_combats += c
        total_strikes += s
print(f"all agree: {total_games} games, {total_combats} combats, {total_strikes} strikes")
