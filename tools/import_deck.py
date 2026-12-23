#!/usr/bin/env python3
"""Import a precon from MTGJSON: python3 tools/import_deck.py SLUG MTGJSON_FILENAME [--tribe Dragon]

Writes data/decks/SLUG.json and merges the card facts (cost, type, P/T, oracle text) into data/oracle.json.
A local .json path works in place of the file name. Card behaviour is hand-mapped in data/cards.json.
"""
import argparse, json, pathlib, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
ap = argparse.ArgumentParser()
ap.add_argument("slug"); ap.add_argument("source"); ap.add_argument("--tribe", default="")
a = ap.parse_args()
if a.source.endswith(".json"):
    raw = pathlib.Path(a.source).read_text()
else:
    raw = urllib.request.urlopen(f"https://mtgjson.com/api/v5/decks/{a.source}.json", timeout=60).read()
d = json.loads(raw)["data"]
path = ROOT / "data/oracle.json"
oracle = json.loads(path.read_text()) if path.exists() else {}
cards = {}
for c in d["commander"] + d["mainBoard"]:
    if c.get("side", "a") != "a":
        continue
    oracle[c["name"]] = {k: v for k, v in dict(cost=c.get("manaCost", ""), type=c["type"], power=c.get("power"),
                         toughness=c.get("toughness"), text=c.get("text", "")).items() if v is not None}
for c in d["mainBoard"]:
    if c.get("side", "a") == "a":
        cards[c["name"]] = cards.get(c["name"], 0) + c["count"]
lead = [c["name"] for c in d["commander"] if c.get("side", "a") == "a"]
deck = dict(name=d["name"], commander=lead[0], **({"partner": lead[1]} if lead[1:] else {}), tribe=a.tribe, cards=dict(sorted(cards.items())))
total = sum(cards.values()) + len(lead)
assert total == 100, f"{total} cards"
(ROOT / f"data/decks/{a.slug}.json").write_text(json.dumps(deck, indent=1, ensure_ascii=False) + "\n")
path.write_text(json.dumps(dict(sorted(oracle.items())), indent=1, ensure_ascii=False) + "\n")
print(a.slug, total, "cards")
