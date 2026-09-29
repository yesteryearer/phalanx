"""Builds a replay page: one of the templates filled with its data and a page's texts.

Usage: build.py <selfplay|match|diogenes> <data json> <texts dir> <out html>

- selfplay: one Achilles self-play game, every move searched in full and kept (play_one.py, the replay
  converter, annotate.py). The page shows what the search weighed before each move.
- match: Achilles against Diogenes through the arena (play_match.py, the records converter,
  annotate_match.py). Arena games keep no search, so the page shows the network's own view.
- diogenes: Diogenes against himself (probe's dioself, annotate_dio.py), with Achilles' network looking on.

The texts dir holds title.txt (the page's name), head.html (its eyebrow, heading and lede), notes.html (the
"What to notice" items) and fine.html (how the games were played)."""

from __future__ import annotations

import json
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
TEMPLATES = {"selfplay": "template.html", "match": "template_match.html", "diogenes": "template_dio.html"}


def check(kind: str, data: dict) -> None:
    games = data["games"]
    if kind == "selfplay":
        assert len(games) == 1, "a self-play page shows one game"
        for k, p in enumerate(games[0]["plies"]):
            # Every move was searched in full and kept, and every pick too.
            assert p["search"] is not None, f"move {k} has no search"
            assert all(key in p["search"] for key in ("prior", "played", "netTop", "netRank", "net")), k
            assert (p["pickSearch"] is not None) == bool(p["picks"]), k
            if p["pickSearch"] and p["pickSearch"]["kind"] == "pick":
                assert "prior" in p["pickSearch"], k
    elif kind == "match":
        for g in games:
            assert g["achilles"] in ("A", "S") and all("net" in p for p in g["plies"])
    else:
        for g in games:
            assert all("net" in p and "seconds" in p for p in g["plies"])


kind, data_path, texts, out = sys.argv[1], Path(sys.argv[2]), Path(sys.argv[3]), Path(sys.argv[4])
data = json.loads(data_path.read_text())
check(kind, data)
text = json.dumps(data, separators=(",", ":"), ensure_ascii=False)
assert "</" not in text, "the data would close its script tag"
page = (HERE / TEMPLATES[kind]).read_text()
parts = {
    "/*__DATA__*/": text,
    "/*__TITLE__*/": (texts / "title.txt").read_text().strip(),
    "/*__HEAD__*/": (texts / "head.html").read_text().strip(),
    "/*__NOTES__*/": (texts / "notes.html").read_text().rstrip(),
    "/*__FINE__*/": (texts / "fine.html").read_text().strip(),
}
for mark, value in parts.items():
    assert page.count(mark) == 1, mark
    assert "/*__" not in value, f"{mark} is filled with text that still holds a placeholder"
    page = page.replace(mark, value)
out.write_text(page, encoding="utf-8")
print(f"wrote {out}: {len(page.encode()):,} bytes, {len(data['games'])} games")
