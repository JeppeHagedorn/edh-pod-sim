#!/usr/bin/env python3
"""Scryfall image ids (and artists) for every mapped card and token -> data/images.json. Run after adding a deck.
Only missing names are looked up. The Foundations Commander printing is preferred, then Scryfall's default.
"""
import json, pathlib, time, urllib.parse, urllib.request
ROOT = pathlib.Path(__file__).resolve().parent.parent
path = ROOT / "data/images.json"
out = json.loads(path.read_text()) if path.exists() else {}
H = {"User-Agent": "podsim/0.1", "Accept": "application/json", "Content-Type": "application/json"}

def call(url, body=None, again=4):
    time.sleep(0.5 if body else 0.12)
    try:
        return json.load(urllib.request.urlopen(urllib.request.Request(url, data=body and json.dumps(body).encode(), headers=H), timeout=60))
    except urllib.error.HTTPError as e:
        if e.code == 404: return {"data": []}
        if e.code == 429 and again:  # too many questions: as long as it asks for, a minute at least
            time.sleep(max(60, int(e.headers.get("Retry-After") or 0)))
            return call(url, body, again - 1)
        raise

names, tokens, mapped = set(), {}, {}
for f in (ROOT / "data/decks").glob("*.json"):  # (hidden decks as well: they are ready to be shown)
    d = json.loads(f.read_text()); names |= set(d["cards"]) | {d[k] for k in ("commander", "partner") if d.get(k)}
for f in (ROOT / "data/cards").glob("*.json"):
    d = json.loads(f.read_text()); tokens.update(d.get("tokens", {})); mapped.update(d["cards"])
for extra in ({"set": "fdc"}, {}):
    todo = sorted(n for n in names if n not in out)
    for i in range(0, len(todo), 75):
        r = call("https://api.scryfall.com/cards/collection", {"identifiers": [{"name": n, **extra} for n in todo[i:i + 75]]})
        for c in r["data"]:
            n = c["name"] if c["name"] in names else c["name"].split(" // ")[0]
            out[n] = [c["id"], c.get("artist", "")]
def second():
    """The other faces of double-faced cards."""
    # (also of cards that no deck here has, only pasted ones)
    words = {n: json.dumps(e, ensure_ascii=False) for n, e in mapped.items()}
    fronts = sorted(names | {n for n, w in words.items() if any(json.dumps(t, ensure_ascii=False) in w for t in set(tokens) - set(out))})
    for i in range(0, len(fronts), 75):
        r = call("https://api.scryfall.com/cards/collection", {"identifiers": [{"name": n} for n in fronts[i:i + 75]]})
        for c in r["data"]:
            for k in c.get("card_faces", [])[1:]:
                if "image_uris" in k: yield k["name"], [c["id"], k.get("artist", ""), "back"]
if set(tokens) - set(out):
    for n, v in second():
        if n in tokens: out[n] = v
# face-down cards: by the name of the card that covers them (and the Ring, an emblem)
DOWN = {"Manifest 2/2": "/^manifest$/", "Morphed 2/2": "/^morph$/", "Noted Spell": "/^morph$/", "Disguised 2/2": '"a mysterious creature"', "The Ring": '"the ring"'}
for n, t in tokens.items():
    if n in out: continue
    if n in DOWN: t = {"type": "Card"}
    kind = [w for w in t["type"].split("— ")[-1].split()] if "—" in t["type"] else [n.split()[0]]
    q = "is:token -is:digital " + " ".join(f"t:{k}" for k in kind)
    pt = f' pow={t["pt"][0]} tou={t["pt"][1]}' if "pt" in t else ""
    col = " c=" + (t.get("colors") or "c").lower() if "Creature" in t["type"] else ""
    if n in DOWN: q = f"is:token name:{DOWN[n]}"
    # (emblems and dungeons have names of their own, no kind that tells them apart)
    first, last = [], (q + pt + col, q + pt, q + col, q)
    if n.startswith("Emblem of "): first, last = [f'is:token t:emblem name:"{n[10:]}"', f't:emblem name:"{n[10:].split(",")[0]}"'], ()
    if t["type"].startswith("Dungeon"): first, last = [f'!"{n}"'], ()
    for query in (*first, *last):
        r = call("https://api.scryfall.com/cards/search?" + urllib.parse.urlencode({"q": query, "order": "released"}))
        if r["data"]:
            out[n] = [r["data"][0]["id"], r["data"][0].get("artist", "")]
            print(f"token {n}: {r['data'][0]['name']} ({query})"); break
path.write_text(json.dumps(dict(sorted(out.items())), indent=0, ensure_ascii=False) + "\n")
print(len(out), "images; missing:", sorted((names | set(tokens)) - set(out)))
