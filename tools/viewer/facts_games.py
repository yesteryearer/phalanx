"""The facts of annotated training games (annotate_games.py), to write their notes from. Read-only.

Usage: facts_games.py <annotated json>            one line a game
       facts_games.py <annotated json> <game n>   every turn of game n (its number in the file) in one line,
                                                   then its key moments"""

from __future__ import annotations

import json
import re
import statistics as st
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
    return {"to_act": words[0], "phase": words[1], "turn": int(words[2]), "points": (pa, ps), "pieces": pieces}


def holder(pos: dict) -> str | None:
    """The side holding the centre: a piece on e5 and no enemy on its six neighbours."""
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
src = data.get("source", {})
print(f"source: {src}")
games = data["games"]
want = int(sys.argv[2]) if len(sys.argv) > 2 else None

for game in games:
    plies = game["plies"]
    kept = [p for p in plies if p["search"]]
    agree = sum(1 for p in kept if p["search"]["netTop"] == p["search"]["played"])
    end = parse(plies[-1]["pos"])
    first_fall = next((p["t"] for p in plies if p["fell"]), None)
    falls = {"A": 0, "S": 0}
    for p in plies:
        mid = parse(p["mid"])
        for t in p["fell"]:
            falls[mid["pieces"][t][0]] += 1
    # Who held the centre as each turn began, as a run-length string.
    holds = []
    prev = None
    for p in plies:
        h = holder(parse(p["pos"])) or "-"
        if h != prev:
            holds.append([h, p["t"], 1])
            prev = h
        else:
            holds[-1][2] += 1
    hold_text = " ".join(f"{h}@{t}x{n}" for h, t, n in holds if h != "-")
    net_end = plies[-1]["net"]["value"]
    print(
        f"{game['title']}: {game['winner']} by {game['reason']} at turn {game['turns']}; points {end['points'][0]}-{end['points'][1]}; "
        f"hoplites {count(end, 'A')}-{count(end, 'S')}; falls A {falls['A']} S {falls['S']}; first fall t={first_fall}; "
        f"full {len(kept)} quick {len(plies) - len(kept)}; net's first choice at {agree}/{len(kept)} full searches; "
        f"net value at the last move {net_end:+.2f}; centre holds (side@turn x turns): {hold_text or 'none'}"
    )

if want is None:
    sys.exit(0)
game = next(g for g in games if g["index"] == want)
plies = game["plies"]
print()
print(f"=== {game['title']}: {game['winner']} by {game['reason']} at turn {game['turns']}, {len(plies)} plies, seed {game['seed']}")
prev = parse(game["start"])
first_strike = first_fall = first_point = None
swings = []
kinds = [0, 0, 0]
shares = []
for k, p in enumerate(plies):
    mid, pos = parse(p["mid"]), parse(p["pos"])
    s = p["search"]
    kinds[p["kind"]] += 1
    fell = [(t, mid["pieces"][t][0]) for t in p["fell"]]
    scored = (pos["points"][0] - prev["points"][0], pos["points"][1] - prev["points"][1])
    on_centre = pos["pieces"].get(CENTRE)
    hold = holder(pos)
    dmg = [f"{t}-{d}" for t, d in p["hits"] if d > 0]
    if p["strikes"] and first_strike is None:
        first_strike = k
    if fell and first_fall is None:
        first_fall = k
    if (scored[0] or scored[1]) and first_point is None:
        first_point = k
    pk = p["pickSearch"]
    pick = f" [{pk['kind']}: {' '.join(p['picks'])}]" if pk else (f" [picks, not kept: {' '.join(p['picks'])}]" if p["picks"] else "")
    if s:
        total = sum(m[1] for m in s["moves"])
        share = s["moves"][s["played"]][1] / total
        shares.append(share)
        top = sorted(range(len(s["moves"])), key=lambda i: -s["moves"][i][1])[:3]
        alts = ", ".join(f"{s['moves'][i][0]} {s['moves'][i][1] / total:.0%}" for i in top)
        think = f"FULL legal={len(s['moves']):3} v={s['value']:+.2f} net={s['net']['value']:+.2f} share={share:.0%} netrank={s['netRank']:3} | top: {alts}"
    else:
        think = f"quick                                  net={p['net']['value']:+.2f}"
    print(
        f"k={k:3} t={p['t']:3} {p['side']} {p['act']:11} kind={p['kind']} {think} "
        f"| strikes={len(p['strikes'])} dmg={dmg} fell={fell}{pick} "
        f"| pts {pos['points'][0]}-{pos['points'][1]} n {count(pos, 'A')}-{count(pos, 'S')} centre={on_centre[0] if on_centre else '-'}"
        f"{'(holds)' if hold else ''}{' SCORED ' + str(scored) if scored[0] or scored[1] else ''}"
    )
    if k:
        swings.append((abs(p["net"]["value"] - plies[k - 1]["net"]["value"]), k, p["t"]))
    prev = pos
print()
print("first strike at k", first_strike, "first fall at k", first_fall, "first point at k", first_point)
print("kinds (turn, step, two-tile):", kinds)
print("median share of the move played at full searches:", f"{st.median(shares):.0%}" if shares else "none")
print("largest swings in the network's value (size, k, turn):", sorted(swings, reverse=True)[:8])
