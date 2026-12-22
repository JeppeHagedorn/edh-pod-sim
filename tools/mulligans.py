#!/usr/bin/env python3
"""Calibrates when each deck keeps an opening hand: python3 tools/mulligans.py [DECK ...] [-n GAMES per pod] [--dry]
Random hands are kept whatever they are (`podsim hands`), and a model of the win rate by lands, cheap spells (mana value 3 or
less) and cheap mana sources is fitted: one for all decks together, plus each deck's own differences as far as the games bear
them out. A hand is kept if it is worth at least as much as the next mulligan, worked back from five cards. The first mulligan
is free. Writes "mulligan" into data/decks/DECK.json for the decks named (default: all). Needs numpy."""
import argparse, itertools, json, os, random, subprocess
import numpy as np
a = argparse.ArgumentParser(); a.add_argument("decks", nargs="*"); a.add_argument("-n", type=int, default=20000); a.add_argument("--seed", type=int, default=5000001); a.add_argument("--dry", action="store_true"); a.add_argument("--save"); a.add_argument("--load"); a.add_argument("--lam", type=float, help="how much hands a deck must show before its own table differs (default: what predicts held-out hands best)")
a = a.parse_args(); BIN = "target/pgo/release/podsim" if os.path.exists("target/pgo/release/podsim") else "target/release/podsim"
al = sorted(f[:-5] for f in os.listdir("data/decks") if f.endswith(".json")); want = a.decks or al
if a.load: rows = open(a.load).read().split()
else:
    rows = []
    for p in itertools.combinations(al, 4):
        if set(p) & set(want): rows += subprocess.run([BIN, "hands", ",".join(p), "-n", str(a.n), "--seed", str(a.seed)], check=True, capture_output=True, text=True).stdout.split()
if a.save: open(a.save, "w").write("\n".join(rows))
D = np.array([[al.index(x[0]), *map(int, x[1:])] for x in (r.split(",") for r in rows)])
deck, seat, size, L, C, R, won = D.T
def phi(size, L, C, R):
    L, C, R = np.minimum(L, 7), np.minimum(C, 5), np.minimum(R, 2); g = np.select([L <= 1, L == 2, L == 3, L == 4], [0, 1, 2, 3], 4)
    x = [L == k for k in range(8)] + [(L == k) & (size < 7) for k in range(8)] + [size == 6, size == 5]
    for k in range(5): x += [(g == k) * C / 2, (g == k) * (C - 2) ** 2 / 4, (g == k) * R]
    return np.stack([np.asarray(v, float) for v in x], -1)
def fit(X, y, off, pen):
    b = np.zeros(X.shape[1])
    for _ in range(12):
        m = 1 / (1 + np.exp(-(off + X @ b))); b += np.linalg.solve((X.T * (m * (1 - m))) @ X + np.diag(pen), X.T @ (y - m) - pen * b)
    return b
def loss(eta, y): return np.mean(np.logaddexp(0, eta) - y * eta)
X = phi(size, L, C, R); nd = len(al); S = np.stack([seat == k for k in range(4)], -1).astype(float); I = np.stack([deck == k for k in range(nd)], -1).astype(float)
Z = np.hstack([X, S, I]); pen = np.r_[np.full(X.shape[1], 1.0), np.full(4, 1.0), np.full(nd, .01)]
test = np.arange(len(won)) % 5 == 0
b0 = fit(Z[~test], won[~test], 0, pen); best = {}
for lam in (3, 10, 30, 100, 300, 1000, 1e6):
    e = [loss(Z[q] @ b0 + X[q] @ fit(X[(deck == k) & ~test], won[(deck == k) & ~test], Z[(deck == k) & ~test] @ b0, np.full(X.shape[1], lam)), won[q]) for k in range(nd) for q in [(deck == k) & test]]
    best[lam] = np.mean(e)
lam = a.lam or min(best, key=best.get)
print(f"{len(won)} hands; log loss on held-out hands: intercepts only {loss(np.log(np.array([won[deck==k].mean() for k in range(nd)])/(1-np.array([won[deck==k].mean() for k in range(nd)])))[deck[test]], won[test]):.5f}, " + ", ".join(f"{k:g}: {v:.5f}" for k, v in best.items()) + f" -> {lam:g}")
b = fit(Z, won, 0, pen);
grid = np.array([[7 - s, l, c, r] for s in range(3) for l in range(8) for c in range(6) for r in range(3)]).T
for s in want:
    k = al.index(s); q = deck == k; own = fit(X[q], won[q], Z[q] @ b, np.full(X.shape[1], lam)); G = phi(*grid)
    eta = G @ (b[:X.shape[1]] + own) + b[X.shape[1]:X.shape[1] + 4].mean() + b[X.shape[1] + 4 + k]; W = (100 / (1 + np.exp(-eta))).reshape(3, 8, 6, 3)
    j = json.load(open(f"data/decks/{s}.json"))
    kinds = json.loads(subprocess.run([BIN, "kinds", s], check=True, capture_output=True, text=True).stdout)  # l/c/r/- per card
    rng = random.Random(1); win = lambda z, h: W[7 - z, min(h.count("l"), 7), min(h.count("c"), 5), min(h.count("r"), 2)]
    def under(h, z):
        while len(h) > z: i = max(range(len(h)), key=lambda i: win(z, h[:i] + h[i+1:])); h = h[:i] + h[i+1:]
        return h
    hands = ["".join(rng.sample(kinds, 7)) for _ in range(20000)]; w7, w6, w5 = (np.array([win(z, under(h, z)) for h in hands]) for z in (7, 6, 5))
    n3 = w5.mean(); n2 = np.maximum(w6, n3).mean(); n1 = np.maximum(w7, n2).mean()
    print(f"\n{s}: next mulligan is worth {n1:.1f} / {n2:.1f} / {n3:.1f}; keeps {100*np.mean(w7 >= n1):.0f}% of first sevens (then {100*np.mean(w7 >= n2):.0f}%, sixes {100*np.mean(w6 >= n3):.0f}%)")
    for r in range(3): print(f"  {r} mana sources, 0-5 cheap spells: " + "  ".join(f"{l} lands " + " ".join(("*" if W[0, l, c, r] >= n1 else "") + f"{W[0, l, c, r]:.0f}" for c in range(6) if l + c + r <= 7) for l in range(1, 7)))
    if not a.dry:
        j.pop("mulligan", None); body = json.dumps(j, indent=1, ensure_ascii=False).rstrip()[:-1].rstrip()
        open(f"data/decks/{s}.json", "w").write(body + ',\n "mulligan": ' + json.dumps({"win": np.round(W, 1).tolist(), "next": [round(x, 2) for x in (n1, n2, n3)]}, separators=(",", ":")) + "\n}\n")
