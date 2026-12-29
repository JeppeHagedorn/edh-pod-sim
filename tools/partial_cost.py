#!/usr/bin/env python3
"""What does a missing line cost? Cards that work whole lose one line that tools/forge_partial.py would let go, and play against themselves.

  python3 tools/partial_cost.py --forge DIR --rank FILE --out FILE.json [--seed 1] [--games 300] [--decks 16]

Each deck of the page that is drawn (--decks) gives twelve of its nonland cards for three such cards in its colours, four copies each, in the same places of the same shuffles, in four ways: whole, without the line,
as what stands in for a card that doesn't work (a cycler, or a basic land for a mana source: web/deck.js), and as a blank. The same three opponents, the same seeds. --rank: {card: edhrec_rank}; the cards come from the most played.
Prints the points of win rate against the whole cards, with 95% intervals over the decks; files of several runs: --sum FILE FILE ...
"""
import argparse, concurrent.futures as cf, csv, json, os, pathlib, random, re, statistics, subprocess, sys, tempfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import from_forge as X   # noqa: E402
from forge_partial import Script, partial, keyword   # noqa: E402

WAYS = ("whole", "partial", "stand-in", "blank")


def candidates(forge, rank, rnd, most=2500):
    """[(card, colours, facts, whole, partial, tokens)] in a random order: permanents with at least two abilities that the converter takes whole."""
    lib = json.loads((X.ROOT / "data/library/works.json").read_text(encoding="utf-8")); out = []
    names = sorted((n for n, c in lib["cards"].items() if c[6] and rank.get(n, 10 ** 6) < 12000 and not re.search(r"Land|Instant|Sorcery|Planeswalker", c[1]) and c[3].count("\n")), key=rank.get)[:most]
    rnd.shuffle(names)
    for n in names:
        text = forge.script(n)
        if not text or "\nALTERNATE" in text: continue
        s = Script(n, text); lines = [l for l in s.tops if s.place(l) and l[2:].split(":")[0].lower().replace(" ", "_") not in X.KEYWORDS and keyword(l) not in ("Equip", "Enchant")]
        rnd.shuffle(lines)
        for l in lines:
            try: e, _ = partial(forge, n, text, {"no": {}, "yes": {}}, [l])
            except X.Refuse: continue
            c = lib["cards"][n]; out.append((n, c[4], c, c[6], e)); break
    return out, lib["tokens"]


def deck(host, trio, way, tokens, slots):
    d = json.loads((X.ROOT / f"data/decks/{host}.json").read_text(encoding="utf-8")); d.pop("mulligan", None)
    for n in slots: d["cards"][n] -= 1
    d["cards"] = {n: k for n, k in d["cards"].items() if k}; w = {"oracle": {}, "tokens": tokens, "cards": {}}
    for n, _, c, whole, part in trio:
        p, t = (c[2].split("/") + [None])[:2] if c[2] else (None, None)
        o = {"cost": c[0], "type": c[1], "text": c[3], **({"power": p, "toughness": t} if c[2] else {})}
        if way == "whole": e = whole
        elif way == "partial": e = {k: v for k, v in part.items() if k != "missing"}
        elif way == "blank": e = {"blank": True}
        elif whole.get("mana"): b = {"W": "Plains", "U": "Island", "B": "Swamp", "R": "Mountain", "G": "Forest"}[(c[4] or "G")[0]]; o = {"cost": "", "type": f"Basic Land — {b}", "text": f"{{T}}: Add {{{(c[4] or 'G')[0]}}}."}; e = {"blank": True}
        else: o = {"cost": "", "type": "Card", "text": "{1}, Discard this card: Draw a card."}; e = {"blank": True, "filler": True, "needs": "no_cost", "cycle": "{1}", "cycle_do": [{"do": "draw"}]}
        w["oracle"][n], w["cards"][n] = o, e; d["cards"][n] = 4
    return d | {"with": w}


def play(job):
    bin, tmp, host, way, pod, d, games, seed = job
    f = pathlib.Path(tmp) / f"{host}-{way}.json"; f.write_text(json.dumps(d), encoding="utf-8"); out = f.with_suffix(".csv")
    r = subprocess.run([bin, "run", ",".join([str(f), *pod]), "-n", str(games), "--seed", str(seed), "--threads", "1", "--root", str(X.ROOT), "--csv", str(out)], capture_output=True, text=True)
    if r.returncode: sys.exit(r.stderr[-2000:])
    return host, way, [x["winner"] == "1" for x in csv.DictReader(out.open())]


def show(runs):
    rows = {w: [] for w in WAYS[1:] if w in runs[0]}
    for r in runs:
        for w in rows: rows[w].append(100 * (statistics.mean(r[w]) - statistics.mean(r["whole"])))
    n = sum(len(r["whole"]) for r in runs); k = len({c for r in runs for c in r["cards"]})
    print(f"{len(runs)} decks, {k} cards, {n} games a way; whole {100 * sum(sum(r['whole']) for r in runs) / n:.1f}%")
    for w, v in rows.items(): m, s = statistics.mean(v), 1.96 * statistics.stdev(v) / len(v) ** .5; print(f"  {w:9} {m:+.2f} +- {s:.2f} for twelve cards, {m / 12:+.3f} +- {s / 12:.3f} a card")
    # how far one is off against the other, with an interval from drawing the decks again (a stand-in may be better than a card that somebody else would never play: what counts is the distance)
    rnd = random.Random(1); share = lambda i: sum(rows["partial"][k] for k in i) / (sum(rows["stand-in"][k] for k in i) or 1)
    b = sorted(share([rnd.randrange(len(runs)) for _ in runs]) for _ in range(4000)); print(f"  without a line the deck is {share(range(len(runs))):.2f} times as far off as with a stand-in ({b[100]:.2f} to {b[-100]:.2f})")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--forge", default=os.environ.get("FORGE", "")); ap.add_argument("--rank"); ap.add_argument("--out"); ap.add_argument("--seed", type=int, default=1); ap.add_argument("--games", type=int, default=300); ap.add_argument("--decks", type=int, default=16); ap.add_argument("--threads", type=int, default=4); ap.add_argument("--bin", default=str(X.ROOT / "target/release/podsim")); ap.add_argument("--ways", default=",".join(WAYS)); ap.add_argument("--sum", nargs="+")
    a = ap.parse_args()
    if a.sum: return show([r for f in a.sum for r in json.loads(pathlib.Path(f).read_text())])
    rnd = random.Random(a.seed); cards, tokens = candidates(X.Forge(a.forge), json.loads(pathlib.Path(a.rank).read_text()), rnd)
    lib = json.loads((X.ROOT / "data/library/works.json").read_text(encoding="utf-8"))["cards"]; hosts = sorted(p.stem for p in (X.ROOT / "data/decks").glob("*.json")); easy = ["sai", "giada", "gisa", "ghalta", "lathliss", "wort", "borg", "gornog"]
    hosts = [h for h in hosts if h not in ("shigeki", "magar", "loki")]; rnd.shuffle(hosts); jobs, runs = [], {}
    print(len(cards), "cards to draw from", file=sys.stderr)
    with tempfile.TemporaryDirectory() as tmp:
        for h in hosts[:a.decks]:
            d = json.loads((X.ROOT / f"data/decks/{h}.json").read_text(encoding="utf-8")); own = "".join(lib[n][4] for n in (d["commander"], d.get("partner")) if n)
            trio = [c for c in cards if set(c[1]) <= set(own) and c[0] not in d["cards"] and c[0] != d["commander"]][:3]; cards = [c for c in cards if c not in trio]
            spells = sorted(n for n in d["cards"] if n in lib and "Land" not in (lib[n][1] or ORACLE[n]["type"])); slots = rnd.sample(spells, 12); pod = rnd.sample([x for x in easy if x != h], 3)
            runs[h] = {"host": h, "pod": pod, "cards": {c[0]: c[4]["missing"] for c in trio}}
            jobs += [(a.bin, tmp, h, w, pod, deck(h, trio, w, tokens, slots), a.games, 10 ** 6 * a.seed + 1) for w in a.ways.split(",")]
        with cf.ThreadPoolExecutor(a.threads) as ex:
            for h, w, won in ex.map(play, jobs): runs[h][w] = won
    out = list(runs.values())
    if a.out: pathlib.Path(a.out).write_text(json.dumps(out, ensure_ascii=False))
    show(out)
    for r in out: print("   ", r["host"], *(f"{100 * statistics.mean(r[w]):.1f}" for w in WAYS if w in r), "; ".join(f"{n}: {m[0][:70]}" for n, m in r["cards"].items()))


ORACLE = json.loads((X.ROOT / "data/oracle.json").read_text(encoding="utf-8"))
if __name__ == "__main__": main()
