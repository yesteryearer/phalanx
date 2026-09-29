"""The facts of an annotated replayed game, to write its notes from: every turn in one line, then its key
moments. Read-only.

Usage: facts.py <annotated json>"""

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


game = json.loads(open(sys.argv[1]).read())["games"][0]
plies = game["plies"]
print(f"{game['winner']} by {game['reason']} at turn {game['turns']}, {len(plies)} plies, seed {game['seed']}")
start = parse(game["start"])
prev = start
first_strike = first_fall = first_point = None
swings = []
kinds = [0, 0, 0]
agree = 0
shares = []
for k, p in enumerate(plies):
    mid, pos = parse(p["mid"]), parse(p["pos"])
    s = p["search"]
    total = sum(m[1] for m in s["moves"])
    share = s["moves"][s["played"]][1] / total
    shares.append(share)
    kinds[p["kind"]] += 1
    agree += s["netTop"] == s["played"]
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
    pick = ""
    if pk:
        pick = f" [{pk['kind']}: {' '.join(p['picks'])}]"
    top = sorted(range(len(s["moves"])), key=lambda i: -s["moves"][i][1])[:3]
    alts = ", ".join(f"{s['moves'][i][0]} {s['moves'][i][1] / total:.0%}" for i in top)
    print(
        f"k={k:3} t={p['t']:3} {p['side']} {p['act']:11} kind={p['kind']} legal={len(s['moves']):3} "
        f"v={s['value']:+.2f} net={s['net']['value']:+.2f} share={share:.0%} netrank={s['netRank']:3} "
        f"| top: {alts} | strikes={len(p['strikes'])} dmg={dmg} fell={fell}{pick} "
        f"| pts {pos['points'][0]}-{pos['points'][1]} n {sum(1 for v in pos['pieces'].values() if v[0] == 'A')}-"
        f"{sum(1 for v in pos['pieces'].values() if v[0] == 'S')} centre={on_centre[0] if on_centre else '-'}"
        f"{'(holds)' if hold else ''}{' SCORED ' + str(scored) if scored[0] or scored[1] else ''}"
    )
    if k:
        swings.append((abs(s["value"] - plies[k - 1]["search"]["value"]), k))
    prev = pos
print()
print("first strike at k", first_strike, "first fall at k", first_fall, "first point at k", first_point)
print("kinds (turn, step, two-tile):", kinds, "network's first choice played:", agree, "of", len(plies))
print("median share of the move played:", f"{st.median(shares):.0%}")
print("largest swings in the search's value (size, k):", sorted(swings, reverse=True)[:8])
