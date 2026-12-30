#!/usr/bin/env python3
"""Forge's Commander precons as decks to play here, in a directory of their own (for tests; nothing in data/ changes).

  python3 tools/forge_decks.py --forge DIR --out ROOT             ROOT/data with every precon as a deck; what is refused does nothing (`blank`)
  python3 tools/forge_decks.py --forge DIR --out ROOT --mix 40     instead 40 decks of 60 converted cards each, drawn at random from all of Forge, and lands
  target/release/podsim run SLUG,SLUG,SLUG,SLUG --root ROOT -n 10  plays them

  python3 tools/forge_decks.py --forge DIR --out ROOT --redo SLUG  our own decks, but the cards of this one as the converter writes them where it can: does it play as well?
  python3 tools/forge_decks.py --forge DIR --test                  writes src/tests/blocks.json: the cards that src/tests/blocks.rs needs, converted

ROOT/decks.txt lists the slugs, with how many cards were refused and whether the commander works.
"""
import argparse, json, os, pathlib, random, re, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from forge_gaps import BASIC, precons   # noqa: E402
from from_forge import Converter, Forge, Refuse, ROOT, by_hand, payable, tribe_of   # noqa: E402


def redo(slug, out, forge, oracle):
    """The hand-made entries of a deck replaced by converted ones."""
    for f in (ROOT / "data/decks").glob("*.json"): (out / "data/decks" / f.name).write_text(f.read_text(encoding="utf-8"), encoding="utf-8")
    deck = json.loads((ROOT / f"data/decks/{slug}.json").read_text(encoding="utf-8"))
    names = [*deck["cards"], deck["commander"], *([deck["partner"]] if deck.get("partner") else [])]
    done = {}
    for n in names:
        if BASIC.match(n): continue
        try: done[n] = forge.convert(n)[0]
        except Refuse: pass
    for f in (ROOT / "data/cards").glob("*.json"):
        d = json.loads(f.read_text(encoding="utf-8"))
        for n in d.get("cards", {}):
            if n in done: d["cards"][n] = done[n]
        (out / "data/cards" / f.name).write_text(json.dumps(d, ensure_ascii=False), encoding="utf-8")
    (out / "data/cards/zz_forge.json").write_text(json.dumps({"tokens": forge.new, "cards": {}}, ensure_ascii=False), encoding="utf-8")
    (out / "data/oracle.json").write_text(json.dumps(oracle, ensure_ascii=False), encoding="utf-8")
    print(f"{slug}: {len(done)} of {sum(not BASIC.match(n) for n in names)} cards converted")


TESTS = ("blocks", "checks", "sets", "moves", "tally", "events", "lasting", "permits", "late")
def test_cards(root):
    """The cards named in src/tests/blocks.rs and the files after it (after the line "---- the tests") that no file has, as the converter writes them."""
    forge, hand = Forge(root or "."), by_hand()
    oracle = json.loads((ROOT / "data/oracle.json").read_text(encoding="utf-8"))
    named = dict.fromkeys(re.findall(r'"([A-Z][^"\\]*)"', "\n".join("".join((ROOT / f"src/tests/{f}.rs").read_text(encoding="utf-8").split("// ---- the tests")[1:]) for f in TESTS)))
    cards, facts, tokens = {}, {}, set()
    for n in named:
        if n in hand or BASIC.match(n) or n in forge.have or n in forge.kinds or "=" in n: continue
        s = forge.script(n)
        # (a token, or the other face of a card)
        if s is None or not s.startswith(f"Name:{n.split(' // ')[0]}\n"): tokens.add(n); continue
        cards[n.split(" // ")[0]], facts[n.split(" // ")[0]] = forge.convert(n)
    left = [t for t in tokens if t not in forge.new]
    if left: raise SystemExit(f"no card and no token: {left}")
    lead = "Edgar Markov"
    # (and those that are mapped by hand, with lands for whole games)
    old = {n: 8 if BASIC.match(n) else 1 for n in named if n in hand or BASIC.match(n)}
    deck = {"name": "blocks", "commander": lead, "tribe": "", "cards": old | {n: 1 for n in cards if n != lead}}
    text = json.dumps({"source": "converted from the card scripts of Forge (https://github.com/Card-Forge/forge, GPL-3.0) by tools/from_forge.py", "oracle": facts, "tokens": forge.new, "cards": cards, "deck": deck}, indent=1, ensure_ascii=False)
    (ROOT / "src/tests/blocks.json").write_text(text + "\n", encoding="utf-8")
    print(f"{len(cards)} cards, {len(forge.new)} tokens")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--forge", default=os.environ.get("FORGE", "")); ap.add_argument("--out"); ap.add_argument("--test", action="store_true"); ap.add_argument("--mix", type=int); ap.add_argument("--redo"); ap.add_argument("--seed", type=int, default=1)
    a = ap.parse_args()
    if a.test: return test_cards(a.forge)
    if not a.out: ap.error("--out ROOT, or --test")
    out = pathlib.Path(a.out)
    (out / "data/cards").mkdir(parents=True, exist_ok=True); (out / "data/decks").mkdir(exist_ok=True)
    for f in (ROOT / "data/cards").glob("*.json"): (out / "data/cards" / f.name).write_text(f.read_text(encoding="utf-8"), encoding="utf-8")
    forge, hand = Forge(a.forge or "."), by_hand()
    oracle = json.loads((ROOT / "data/oracle.json").read_text(encoding="utf-8"))
    if a.redo: return redo(a.redo, out, forge, oracle)
    cards, refused = {}, set()
    short = lambda n: n.split(" // ")[0]
    def add(n):
        """Makes the card known; False if it is refused."""
        k = short(n)
        if k in hand or k in cards:
            if k not in oracle: oracle[k] = Converter(forge, forge.script(n).split("\nALTERNATE\n")[0]).facts()
            return k not in refused
        try: e, o = forge.convert(n)
        except Refuse:
            s = forge.script(n)
            e, o = {"blank": True}, {"cost": "{4}", "type": "Artifact", "text": "?"}
            try: o = Converter(forge, s.split("\nALTERNATE\n")[0]).facts()
            except (Refuse, AttributeError): pass
            try: payable(o["cost"])
            except Refuse: o["cost"] = "{%d}" % sum(int(x) if x.isdigit() else 1 for x in re.findall(r"\{(\w+)(?:/\w)?\}", o["cost"]))
            # (a commander that does nothing is still a creature)
            refused.add(k)
        if not o["type"].startswith("Basic ") and (o.get("text") or k in refused): cards[k] = e
        oracle[k] = o
        return k not in refused
    decks = []
    if a.mix:
        r = random.Random(a.seed)
        names = sorted(set(x[0].strip() for p in forge.cards.rglob("*.txt") if (x := re.findall(r"^Name:(.*)$", p.read_text(encoding="utf-8"), re.M))))
        r.shuffle(names)
        good, k = [], 0
        while len(good) < 60 * a.mix and k < len(names):
            n = names[k]; k += 1
            if short(n) in hand or BASIC.match(n): continue
            try: forge.convert(n)
            except Refuse: continue
            if add(n): good.append(short(n))
        leads = [n for n in good if "Legendary" in oracle[n]["type"] and "Creature" in oracle[n]["type"]]
        for i in range(a.mix):
            l = good[60 * i:60 * i + 60]
            com = next((n for n in l if n in leads), r.choice(leads))
            d = {n: 1 for n in l if n != com}
            for n in ("Plains", "Island", "Swamp", "Mountain", "Forest"): d[n] = d.get(n, 0) + 7
            decks.append((f"mix{i:03}", com, None, d, 0, True))
    else:
        for name, (com, l) in precons(forge).items():
            slug = re.sub(r"[^a-z0-9]+", "-", name.lower()).strip("-")
            no = sum(not add(n) for n in l if not BASIC.match(n))
            lead = all(short(n) not in refused for n in com)
            c = [short(n) for n in com]
            decks.append((slug, c[0], c[1] if len(c) > 1 else None, {short(n): k for n, k in l.items() if short(n) not in c}, no, lead))
    for slug, com, two, l, _, _ in decks:
        for n in l:
            if BASIC.match(n) and n not in oracle: add(n)
        (out / f"data/decks/{slug}.json").write_text(json.dumps({"name": slug, "commander": com, **({"partner": two} if two else {}), "tribe": tribe_of(l, lambda n: oracle[n]["type"], [com]), "cards": l}, ensure_ascii=False), encoding="utf-8")
    (out / "data/cards/zz_forge.json").write_text(json.dumps({"tokens": forge.new, "cards": cards}, ensure_ascii=False), encoding="utf-8")
    (out / "data/oracle.json").write_text(json.dumps(oracle, ensure_ascii=False), encoding="utf-8")
    (out / "decks.txt").write_text("".join(f"{s}\t{no}\t{'works' if lead else 'refused'}\n" for s, _, _, _, no, lead in decks), encoding="utf-8")
    print(f"{len(decks)} decks, {len(cards)} new entries, {len(refused)} of them blank")


if __name__ == "__main__": main()
