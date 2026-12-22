#!/usr/bin/env python3
"""What a deck wants more or less of: python3 tools/deck_lab.py [DECK ...] [-n GAMES per pod] [--only lands,mana,...] [--out FILE]
Turns N random cards of one kind into random ones of another in the same place of the same shuffle, and compares the win rate
in every pod with the other decks. `data/roles.json` says which cards are removal, draw and so on; "other" is the average of
the rest of the deck's nonland cards. Results are added to the file (default data/lab.json) as they come; done ones are skipped."""
import argparse, csv, itertools, json, os, subprocess, tempfile
a = argparse.ArgumentParser(); a.add_argument("decks", nargs="*"); a.add_argument("-n", type=int, default=6000); a.add_argument("--seed", type=int, default=20000001); a.add_argument("--only", default=""); a.add_argument("--out", default="data/lab.json"); a.add_argument("--show", action="store_true"); a.add_argument("--bin", default="target/release/podsim"); a.add_argument("--root", default=".")
a = a.parse_args()
al = sorted(f[:-5] for f in os.listdir(f"{a.root}/data/decks") if f.endswith(".json")); want = a.decks or al
roles = json.load(open(f"{a.root}/data/roles.json")); oracle = json.load(open(f"{a.root}/data/oracle.json"))
res = json.load(open(a.out)) if os.path.exists(a.out) else {}
def tests(deck):
    d = json.load(open(f"{a.root}/data/decks/{deck}.json"))["cards"]; land = [c for c in d if "Land" in oracle[c]["type"].split(" — ")[0]]; spell = [c for c in d if c not in land]; basic = max(land, key=d.get)
    for k in (-6, -4, -2, 2, 4, 6): yield "lands", k, *(([basic], spell) if k < 0 else (spell, [basic]))
    for r, l in roles.items():
        x = [c for c in spell if c in l]; o = [c for c in spell if c not in l]
        yield r, 4, o, x
        yield r, -min(4, len(x)), x, o
    yield "mana for lands", 3, [basic], [c for c in spell if c in roles["mana"]]
    for k in (5, 10): yield "tapped lands", k, [basic], [basic + " (tapped)"]
base = {}
def run(pod, *extra):
    with tempfile.NamedTemporaryFile(suffix=".csv") as f:
        subprocess.run([a.bin, "run", ",".join(pod), "-n", str(a.n), "--seed", str(a.seed), "--root", a.root, "--csv", f.name, *extra], check=True, capture_output=True)
        return [r["winner"] for r in csv.DictReader(open(f.name))]
if not a.show:
    todo = {d: list(tests(d)) for d in want}
    for i in range(max(map(len, todo.values()))):  # one question at a time across the decks
        for d in want:
            if i >= len(todo[d]): continue
            what, k, cut, add = todo[d][i]; key = f"{d}|{what}|{k:+d}"
            if key in res or k == 0 or (a.only and what not in a.only.split(",")): continue
            u = m = n = b = 0
            for p in itertools.combinations(al, 4):
                if d not in p: continue
                base[p] = base.get(p) or run(p); s = str(p.index(d) + 1)
                for x, y in zip(run(p, "--swap", s, "--cut", "|".join(cut), "--add", "|".join(add), "--k", str(abs(k))), base[p]): u += x == s != y; m += y == s != x; b += y == s; n += 1
            res[key] = dict(diff=round(100 * (u - m) / n, 2), ci=round(196 * (u + m) ** .5 / n, 2), base=round(100 * b / n, 1), games=n)
            print(key, res[key], flush=True); json.dump(res, open(a.out, "w"), indent=0)
rows = {}
for k, v in res.items(): d, w, n = k.split("|"); rows.setdefault((w, int(n)), {})[d] = v
print(f"{'change, points of win rate':28}" + "".join(f"{d:>14}" for d in al) + f"{'mean':>14}")
for (w, n), v in rows.items():
    m = sum(x["diff"] for x in v.values()) / len(v); c = sum(x["ci"] ** 2 for x in v.values()) ** .5 / len(v)
    print(f"{f'{w} {n:+d}':28}" + "".join(f"{v[d]['diff']:+8.1f} ±{v[d]['ci']:3.1f} " if d in v else f"{'':14}" for d in al) + f"{m:+8.2f} ±{c:.2f}")
