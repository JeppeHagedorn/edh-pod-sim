#!/usr/bin/env python3
"""Does the pilot find the lines in data/synergy/DECK.json? python3 tools/line_use.py DECK [-n GAMES per pod] [--mc]
together: games in which all the line's cards were on the battlefield (or in the graveyard / cast, for spells) at once;
rounds: how many of its own turns they stayed so; win: win rate of those games. Then what each sacrifice and return outlet took."""
import argparse, collections, itertools, json, os, re, subprocess, sys
from concurrent.futures import ThreadPoolExecutor
sys.path.insert(0, os.path.dirname(__file__)); from synergy import load; from shown import shown
a = argparse.ArgumentParser(); a.add_argument("deck"); a.add_argument("-n", type=int, default=400); a.add_argument("--seed", type=int, default=1); a.add_argument("--mc", action="store_true"); a.add_argument("--jobs", type=int, default=os.cpu_count())
a = a.parse_args(); d, syn = load(a.deck)
read = lambda p: open(p).read(); ls = lambda k: sorted(f"data/{k}/{f}" for f in os.listdir(f"data/{k}") if f.endswith(".json")); stem = lambda f: os.path.basename(f)[:-5]
slugs = shown(also=[a.deck])
init = {"init": {"oracle": read("data/oracle.json"), "maps": [[os.path.basename(f), read(f)] for f in ls("cards")], "decks": [[s, read(f"data/decks/{s}.json")] for s in slugs]}}
pods = [[a.deck, *o] for o in itertools.combinations([s for s in slugs if s != a.deck], 3)]
def job(j):
    pod, lo, n = j; p = subprocess.Popen(["target/release/podsim", "json"], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)
    ask = lambda r: (p.stdin.write(json.dumps(r) + "\n"), p.stdin.flush(), json.loads(p.stdout.readline()))[2]
    cards = [c[0] for c in ask(init)["cards"]]; t = collections.Counter(); T1 = collections.Counter(); took = collections.defaultdict(collections.Counter)
    for seed in range(lo, lo + n):
        g = ask({"game": {"decks": pod, "seed": seed, "seat": None, "think": 10**9, **({"mc": {"decks": [True, False, False, False], "rollouts": 12}} if a.mc else {})}})
        me = g["seats"].index(0); won = g["winner"] == me; t["n"] += 1; t["win"] += won; turns = collections.defaultdict(set)
        for s in g["snaps"]:
            q = s["pl"][me]; here = {cards[x[1]] for x in s["bf"] if x[2] == me}; seen = here | {cards[c] for c in q["gy"] + q["exile"]}
            for i, l in enumerate(syn["lines"]):
                if all(c in here or c in seen and not re.search("Creature|Artifact|Enchantment", types[c]) for c in l["cards"]): turns[i].add(s["turn"])
        for i, v in turns.items(): t[i, "g"] += 1; t[i, "w"] += won; t[i, "r"] += len({(x - 1) // 4 for x in v})
        act, mine = None, False
        for l in g["log"]:
            m = re.match(r"\s+activate (.+)", l)
            if m: act = m[1] if mine else None; T1[act] += 1; continue
            if l.startswith("=="): mine = f") P{me+1} " in l; continue
            m = re.match(rf"    (?:P{me+1} \S+ )?(?:sacrifices|returns) (.+)", l)
            if m and act: took[act][re.sub(" (to|with|from) .*", "", m[1])] += 1
            if not l.startswith("    "): act = None
    for c, k in T1.items():
        if c: t[c, "a"] += k
    p.stdin.close(); return t, took
types = {k: v["type"] for k, v in json.loads(read("data/oracle.json")).items()}
T = collections.Counter(); K = collections.defaultdict(collections.Counter)
with ThreadPoolExecutor(a.jobs) as ex:
    for t, k in ex.map(job, [(p, a.seed + k, min(50, a.n - k)) for p in pods for k in range(0, a.n, 50)]):
        T += t
        for c in k: K[c] += k[c]
print(f"{a.deck}: {T['n']} games, {100*T['win']/T['n']:.1f}% won\n{'together':>9}{'rounds':>8}{'win':>7}")
for i, l in enumerate(syn["lines"]):
    g = T[i, "g"]; print(f"{100*g/T['n']:8.1f}%{T[i,'r']/max(g,1):8.1f}{100*T[i,'w']/max(g,1):6.0f}%  {' + '.join(l['cards'])}")
for c, k in sorted(K.items(), key=lambda x: -sum(x[1].values())): print(f"{c}: {sum(k.values())/T['n']:.2f} a game: " + ", ".join(f"{n} {v}" for n, v in k.most_common(9)))
print("activations a game: " + ", ".join(f"{k[0]} {v/T['n']:.2f}" for k, v in sorted(T.items(), key=lambda x: -x[1]) if isinstance(k, tuple) and k[1] == "a"))
