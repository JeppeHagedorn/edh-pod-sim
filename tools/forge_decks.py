#!/usr/bin/env python3
"""Forge's Commander precons as decks to play here, in a directory of their own (for tests; nothing in data/ changes).

  python3 tools/forge_decks.py --forge DIR --out ROOT             ROOT/data with every precon as a deck; what is refused does nothing (`blank`)
  python3 tools/forge_decks.py --forge DIR --out ROOT --mix 40     instead 40 decks of 60 converted cards each, drawn at random from all of Forge, and lands
  target/release/podsim run SLUG,SLUG,SLUG,SLUG --root ROOT -n 10  plays them

ROOT/decks.txt lists the slugs, with how many cards were refused and whether the commander works.
"""
import argparse, json, os, pathlib, random, re, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from forge_gaps import BASIC, precons   # noqa: E402
from from_forge import Converter, Forge, Refuse, ROOT, by_hand, payable   # noqa: E402


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--forge", default=os.environ.get("FORGE", "")); ap.add_argument("--out", required=True); ap.add_argument("--mix", type=int); ap.add_argument("--seed", type=int, default=1)
    a = ap.parse_args()
    out = pathlib.Path(a.out)
    (out / "data/cards").mkdir(parents=True, exist_ok=True); (out / "data/decks").mkdir(exist_ok=True)
    for f in (ROOT / "data/cards").glob("*.json"): (out / "data/cards" / f.name).write_text(f.read_text(encoding="utf-8"), encoding="utf-8")
    forge, hand = Forge(a.forge or "."), by_hand()
    oracle = json.loads((ROOT / "data/oracle.json").read_text(encoding="utf-8"))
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
        (out / f"data/decks/{slug}.json").write_text(json.dumps({"name": slug, "commander": com, **({"partner": two} if two else {}), "tribe": "", "cards": l}, ensure_ascii=False), encoding="utf-8")
    (out / "data/cards/zz_forge.json").write_text(json.dumps({"tokens": forge.new, "cards": cards}, ensure_ascii=False), encoding="utf-8")
    (out / "data/oracle.json").write_text(json.dumps(oracle, ensure_ascii=False), encoding="utf-8")
    (out / "decks.txt").write_text("".join(f"{s}\t{no}\t{'works' if lead else 'refused'}\n" for s, _, _, _, no, lead in decks), encoding="utf-8")
    print(f"{len(decks)} decks, {len(cards)} new entries, {len(refused)} of them blank")


if __name__ == "__main__": main()
