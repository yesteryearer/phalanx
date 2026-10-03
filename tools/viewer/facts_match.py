"""The facts of an annotated match (annotate_match.py), to write its notes from. Read-only.

Usage: facts_match.py <annotated json>            one line a game
       facts_match.py <annotated json> <game n>   every turn of game n (from 1) in one line, then its key moments"""

from __future__ import annotations

import json
import re
import sys

PIECE = re.compile(r"^([AS])H([a-i][1-9])(NE|NW|SE|SW|N|S)(\d+)\*?$")
CENTRE = "e5"
NEIGHBOURS = {"d4", "e4", "d5", "f5", "e6", "f6"}


def parse(ppn: str) -> dict:
    words = ppn.split(" = ")[0].split()
    pa, ps = (int(x) for x in words[3].split("-"))
    pieces = {}
    for w in words[4:]:
        m = PIECE.match(w)
        if m:
            pieces[m.group(2)] = (m.group(1), m.group(3), int(m.group(4)))
    return {"to_act": words[0], "turn": int(words[2]), "points": (pa, ps), "pieces": pieces}


def holder(pos: dict) -> str | None:
    on = pos["pieces"].get(CENTRE)
    if not on:
        return None
    side = on[0]
    if any(pos["pieces"].get(t, ("-",))[0] not in (side, "-") for t in NEIGHBOURS):
        return None
    return side


def count(pos: dict, side: str) -> int:
    return sum(1 for v in pos["pieces"].values() if v[0] == side)


data = json.loads(open(sys.argv[1]).read())
games = data["games"]
print("settings:", data.get("settings"), "minutes:", data.get("minutes"))
want = int(sys.argv[2]) if len(sys.argv) > 2 else None
for n, game in enumerate(games, start=1):
    plies = game["plies"]
    end = parse(plies[-1]["pos"])
    falls = {"A": 0, "S": 0}
    first_fall = None
    for p in plies:
        mid = parse(p["mid"])
        for t in p["fell"]:
            falls[mid["pieces"][t][0]] += 1
            first_fall = first_fall or p["t"]
    holds, prev = [], None
    for p in plies:
        h = holder(parse(p["pos"])) or "-"
        if h != prev:
            holds.append([h, p["t"], 1]); prev = h
        else:
            holds[-1][2] += 1
    hold_text = " ".join(f"{h}@{t}x{c}" for h, t, c in holds if h != "-")
    ach = game["achilles"]
    outcome = "draw" if game["winner"] == "D" else ("Achilles" if game["winner"] == ach else "Diogenes") + " wins"
    vals = [p["net"]["value"] * (1 if ach == "A" else -1) for p in plies]
    print(
        f"Game {n} (Diogenes {game.get('diogenes', '?'):,}, Achilles as {ach}): {outcome} by {game['reason']} at turn {game['turns']}; "
        f"points A-S {end['points'][0]}-{end['points'][1]}; hoplites A-S {count(end, 'A')}-{count(end, 'S')}; falls A {falls['A']} S {falls['S']}; first fall t={first_fall}; "
        f"net value to Achilles: start {vals[0]:+.2f}, min {min(vals):+.2f} at t={plies[vals.index(min(vals))]['t']}, max {max(vals):+.2f}, last {vals[-1]:+.2f}; "
        f"centre holds: {hold_text or 'none'}"
    )
if want is None:
    sys.exit(0)
game = games[want - 1]
plies = game["plies"]
ach = game["achilles"]
print()
print(f"=== Game {want}: Achilles as {ach}, Diogenes {game.get('diogenes')}: {game['winner']} by {game['reason']} at turn {game['turns']}")
prev = parse(game["start"])
swings = []
for k, p in enumerate(plies):
    mid, pos = parse(p["mid"]), parse(p["pos"])
    fell = [(t, mid["pieces"][t][0]) for t in p["fell"]]
    scored = (pos["points"][0] - prev["points"][0], pos["points"][1] - prev["points"][1])
    dmg = [f"{t}-{d}" for t, d in p["hits"] if d > 0]
    on = pos["pieces"].get(CENTRE)
    who = "Ach" if p["side"] == ach else "Dio"
    print(
        f"k={k:3} t={p['t']:3} {p['side']} {who} {p['act']:11} net={p['net']['value']:+.2f} (A {p['net']['wdl'][0]:.0%} D {p['net']['wdl'][1]:.0%} S {p['net']['wdl'][2]:.0%}) "
        f"| strikes={len(p['strikes'])} dmg={dmg} fell={fell}{' picks ' + ' '.join(p['picks']) if p['picks'] else ''} "
        f"| pts {pos['points'][0]}-{pos['points'][1]} n {count(pos, 'A')}-{count(pos, 'S')} centre={on[0] if on else '-'}{'(holds)' if holder(pos) else ''}{' SCORED ' + str(scored) if scored[0] or scored[1] else ''}"
    )
    if k:
        swings.append((abs(p["net"]["value"] - plies[k - 1]["net"]["value"]), k, p["t"]))
    prev = pos
print("largest swings in the network's value (size, k, turn):", sorted(swings, reverse=True)[:6])
