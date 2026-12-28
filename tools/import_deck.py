#!/usr/bin/env python3
"""Import a precon from MTGJSON: python3 tools/import_deck.py SLUG MTGJSON_FILENAME [--tribe Dragon] [--kind playgroup]

Writes data/decks/SLUG.json and merges the card facts (cost, type, P/T, oracle text) into data/oracle.json.
It ends with what the bracket rules alone demand; the bracket itself ("bracket", "bracket_why") is written by hand (tools/brackets.py).
A local .json path works in place of the file name. Card behaviour is hand-mapped in data/cards.json.
"""
import argparse, json, pathlib, urllib.request
from brackets import rules
from from_forge import tribe_of

ROOT = pathlib.Path(__file__).resolve().parent.parent
ap = argparse.ArgumentParser()
ap.add_argument("slug"); ap.add_argument("source"); ap.add_argument("--tribe", help="the creature type that \"the chosen type\" means (default: what most of its creatures are)"); ap.add_argument("--kind", default="precon", choices=["precon", "playgroup"])
a = ap.parse_args()
if a.source.endswith(".json"):
    raw = pathlib.Path(a.source).read_text()
else:
    raw = urllib.request.urlopen(urllib.request.Request(f"https://mtgjson.com/api/v5/decks/{a.source}.json", headers={"User-Agent": "podsim/0.1"}), timeout=60).read()
d = json.loads(raw)["data"]
path = ROOT / "data/oracle.json"
oracle = json.loads(path.read_text()) if path.exists() else {}
cards = {}
for c in d["commander"] + d["mainBoard"]:
    if c.get("side", "a") != "a":
        continue
    # (a card with two halves goes by its first name, like its entry)
    c["name"] = c["name"].split(" // ")[0]
    oracle[c["name"]] = {k: v for k, v in dict(cost=c.get("manaCost", ""), type=c["type"], power=c.get("power"),
                         toughness=c.get("toughness"), text=c.get("text", "")).items() if v is not None}
for c in d["mainBoard"]:
    if c.get("side", "a") == "a":
        cards[c["name"]] = cards.get(c["name"], 0) + c["count"]
lead = [c["name"] for c in d["commander"] if c.get("side", "a") == "a"]
deck = dict(kind=a.kind, name=d["name"], commander=lead[0], **({"partner": lead[1]} if lead[1:] else {}), tribe=tribe_of(cards, lambda n: oracle[n]["type"], lead) if a.tribe is None else a.tribe, cards=dict(sorted(cards.items())))
total = sum(cards.values()) + len(lead)
assert total == 100, f"{total} cards"
old = ROOT / f"data/decks/{a.slug}.json"
if old.exists(): deck = {k: v for k, v in json.loads(old.read_text()).items() if k in ("kind", "bracket", "bracket_why")} | {k: v for k, v in deck.items() if k != "kind"}
old.write_text(json.dumps(deck, indent=1, ensure_ascii=False) + "\n")
path.write_text(json.dumps(dict(sorted(oracle.items())), indent=1, ensure_ascii=False) + "\n")
print(a.slug, total, "cards")
r = rules(a.slug, deck, oracle)
print(f"Bracket: {r['floor']} or more by the rules alone" + "".join(f"\n  {x}" for x in [*r["why"], *r["ask"]]))
print(f"  two-card combos: tools/brackets.py --spellbook {a.slug}; then --measure {a.slug}, and write \"bracket\" and \"bracket_why\" into the deck file")
