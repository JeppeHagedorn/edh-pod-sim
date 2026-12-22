#!/usr/bin/env python3
"""Finds better `value`s for a deck's permanents: python3 tools/tune_values.py DECK [-n GAMES per pod]
Each card's value is moved down and up on the same games (seeds from 100001); what looks better is tried again on other
games (from 200001) and printed as kept if it still helps. Nothing is written to data/."""
import argparse, csv, glob, itertools, json, os, shutil, subprocess, tempfile
a = argparse.ArgumentParser(); a.add_argument("deck"); a.add_argument("-n", type=int, default=700); a.add_argument("--bin", default="target/release/podsim"); a = a.parse_args()
al = sorted(os.path.basename(f)[:-5] for f in glob.glob("data/decks/*.json")); read = lambda p: open(p).read()
root = tempfile.mkdtemp(); shutil.copytree("data", root + "/data")
own, common = f"{root}/data/cards/{a.deck}.json", f"{root}/data/cards/common.json"
src = json.loads(read(own)); extra = json.loads(read(common))["cards"]
def run(vals, seed, n):
    j = json.loads(json.dumps(src))
    for c, v in vals.items(): j["cards"][c]["value"] = v
    json.dump(j, open(own, "w")); w = []
    for o in itertools.combinations([x for x in al if x != a.deck], 3):
        f = root + "/out.csv"
        subprocess.run([a.bin, "run", ",".join((a.deck, *o)), "-n", str(n), "--seed", str(seed), "--root", root, "--csv", f], check=True, capture_output=True)
        w += [r["winner"] == "1" for r in csv.DictReader(open(f))]
    return w
def cmp(x, b):
    u, m = sum(p > q for p, q in zip(x, b)), sum(p < q for p, q in zip(x, b))
    return 100 * (u - m) / len(b), 100 * (u + m) ** .5 / len(b)
init = {"init": {"oracle": read("data/oracle.json"), "maps": [[os.path.basename(f), read(f)] for f in sorted(glob.glob("data/cards/*.json"))], "decks": [[s, read(f"data/decks/{s}.json")] for s in al]}}
cards = json.loads(subprocess.run([a.bin, "json"], input=json.dumps(init) + "\n", capture_output=True, text=True).stdout)["cards"]
now = {c[0]: c[6] for c in cards if c[1] in ("creature", "artifact", "enchantment")}
base = {s: run({}, s, k * a.n) for s, k in ((100001, 1), (200001, 3))}
print(f"{a.deck}: {100*sum(base[200001])/len(base[200001]):.1f}% of {len(base[200001])}", flush=True)
kept = {}
for c in src["cards"]:
    if c not in now: continue
    best = max((cmp(run({c: now[c] + d}, 100001, a.n), base[100001]) + (now[c] + d,) for d in (-2, 2, 4)), key=lambda x: x[0])
    if best[0] < 1.3 * best[1] or best[0] <= 0: print(f"  {c}: {now[c]:.1f} stays ({best[2]:.1f}: {best[0]:+.2f} +-{best[1]:.2f})", flush=True); continue
    x = cmp(run({c: best[2]}, 200001, 3 * a.n), base[200001]); ok = x[0] > 1.3 * x[1]
    print(f"{'KEEP' if ok else '  no'} {c}: {now[c]:.1f} -> {best[2]:.1f}  screen {best[0]:+.2f} +-{best[1]:.2f}, again {x[0]:+.2f} +-{x[1]:.2f}", flush=True)
    if ok: kept[c] = best[2]
x = cmp(run(kept, 300001, 3 * a.n), run({}, 300001, 3 * a.n))
print(f"all kept together, new games: {x[0]:+.2f} +-{x[1]:.2f}\n{json.dumps(kept)}")
