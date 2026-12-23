#!/usr/bin/env python3
"""How the pilot uses each card of a deck: python3 tools/card_use.py DECK [-n GAMES per pod]
drawn: games in which it was seen; cast: share of those in which it was played; stuck: still in hand at the end;
used: abilities activated and triggers per game in which it was played; win: win rate when drawn minus the deck's."""
import argparse, collections, json, itertools, re, subprocess
from concurrent.futures import ThreadPoolExecutor
a = argparse.ArgumentParser(); a.add_argument("deck"); a.add_argument("-n", type=int, default=600); a.add_argument("--seed", type=int, default=1); a.add_argument("--bin", default="target/release/podsim")
a = a.parse_args()
import glob, os
slugs = sorted(os.path.basename(f)[:-5] for f in glob.glob("data/decks/*.json"))
read = lambda p: open(p).read()
init = {"init": {"oracle": read("data/oracle.json"), "maps": [[os.path.basename(f), read(f)] for f in sorted(glob.glob("data/cards/*.json"))], "decks": [[s, read(f"data/decks/{s}.json")] for s in slugs]}}
deck = json.loads(read(f"data/decks/{a.deck}.json")); lead = [deck[k] for k in ("commander", "partner") if deck.get(k)]; names = lead + [c for c in deck["cards"] if c not in lead]
pods = [[a.deck, *o] for o in itertools.combinations([s for s in slugs if s != a.deck], 3)]
S = collections.defaultdict(collections.Counter); T = collections.Counter()
def job(j):
    pod, lo, n = j; p = subprocess.Popen([a.bin, "json"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    p.stdin.write(json.dumps(init) + "\n"); p.stdin.flush(); cards = [c[0] for c in json.loads(p.stdout.readline())["cards"]]
    s, t = collections.defaultdict(collections.Counter), collections.Counter()
    for seed in range(lo, lo + n):
        p.stdin.write(json.dumps({"game": {"decks": pod, "seed": seed, "seat": None}}) + "\n"); p.stdin.flush()
        g = json.loads(p.stdout.readline()); me = g["seats"].index(0); won = g["winner"] == me
        t["n"] += 1; t["win"] += won
        seen, played = set(), set()
        for snap in [g["first"], *g["snaps"]]:
            q = snap["pl"][me]; seen |= {cards[c] for c in q["hand"]}
        mine = False
        for l in g["log"]:
            if l.startswith("=="): mine = f") P{me+1} " in l; continue
            if re.match(r" ?P[1-4] .*(end of the turn|during combat)", l): mine = f"P{me+1} " in l; continue
            m = re.match(r"\s+(cast|activate|cycle) (.+?)(?: for \d+.*| from (?:the|exile).*)?$", l)
            if m and mine: s[m[2]]["act" if m[1] == "activate" else "cast"] += 1
        for b in {cards[x[1]] for snap in g["snaps"] for x in snap["bf"] if x[2] == me}: played.add(b)
        for c in seen | played:
            s[c]["drawn"] += 1; s[c]["dwin"] += won
            if c in played: s[c]["played"] += 1
        for c in g["snaps"][-1]["pl"][me]["hand"]: s[cards[c]]["stuck"] += 1
    p.stdin.close(); return s, t
jobs = [(p, a.seed + k, min(50, a.n - k)) for p in pods for k in range(0, a.n, 50)]
with ThreadPoolExecutor(os.cpu_count()) as ex:
    for s, t in ex.map(job, jobs):
        T += t
        for c in s: S[c] += s[c]
base = T["win"] / T["n"]
print(f"{a.deck}: {T['n']} games, {100*base:.1f}% won")
print(f"{'card':34}{'drawn%':>8}{'board%':>8}{'casts/dr':>9}{'stuck%':>8}{'acts/pl':>8}{'win+-':>8}{'se':>5}")
for c in sorted(names, key=lambda c: -(S[c]["dwin"] / max(S[c]["drawn"], 1))):
    x = S[c]; d = max(x["drawn"], 1); w = x["dwin"] / d
    print(f"{c[:33]:34}{100*x['drawn']/T['n']:8.0f}{100*x['played']/d:8.0f}{x['cast']/d:9.2f}{100*x['stuck']/d:8.0f}{x['act']/max(x['played'],1):8.2f}{100*(w-base):8.1f}{100*(w*(1-w)/d)**.5:5.1f}")
