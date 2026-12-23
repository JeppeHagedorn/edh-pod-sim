#!/usr/bin/env python3
"""The synergy tags of a deck: python3 tools/synergy.py DECK   (data/synergy/DECK.json, tagged by hand from the oracle text)
A card feeds a theme or needs it; two cards are connected where one feeds what the other needs. Checks that every card is
tagged, and prints the themes and each card's number of partners."""
import collections, json, sys
def load(deck):
    d = json.load(open(f"data/decks/{deck}.json")); s = json.load(open(f"data/synergy/{deck}.json"))
    names = {d["commander"], *([d["partner"]] if d.get("partner") else []), *d["cards"]}
    bad = [f"{c}: not in the deck" for c in s["cards"] if c not in names] + [f"{c}: no tags" for c in names if c not in s["cards"]]
    used = {t for c in s["cards"].values() for t in c.get("feeds", []) + c.get("needs", [])}
    bad += [f"{t}: no such theme" for t in used - set(s["themes"])] + [f"{t}: never used" for t in set(s["themes"]) - used]
    bad += [f"{c}: in a line, not in the deck" for l in s["lines"] + s["clashes"] for c in l["cards"] if c not in names]
    if bad: raise SystemExit("\n".join(bad))
    return d, s
def partners(s):
    p = collections.defaultdict(set)
    for a, x in s["cards"].items():
        for b, y in s["cards"].items():
            if a != b and set(x.get("feeds", [])) & set(y.get("needs", [])): p[a].add(b); p[b].add(a)
    return p
if __name__ == "__main__":
    d, s = load(sys.argv[1]); p = partners(s)
    for t, v in s["themes"].items():
        f, n = ([c for c in s["cards"] if t in s["cards"][c].get(k, [])] for k in ("feeds", "needs"))
        print(f"{v['name']}: {len(f)} feed it, {len(n)} need it ({', '.join(n)})")
    print("\npartners:", ", ".join(f"{c} {len(p[c])}" for c in sorted(s["cards"], key=lambda c: -len(p[c]))))
