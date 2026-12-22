#!/usr/bin/env python3
"""Round robin: every pod of four from the given decks, win rate per deck.
python3 tools/league.py DECK DECK DECK DECK [DECK...] [-n GAMES_PER_POD] [--mc] [--rollouts R] [--seed S]
"""
import argparse, collections, csv, itertools, math, pathlib, subprocess, tempfile
ROOT = pathlib.Path(__file__).resolve().parent.parent
ap = argparse.ArgumentParser()
ap.add_argument("decks", nargs="+"); ap.add_argument("-n", type=int, default=1000); ap.add_argument("--mc", action="store_true")
ap.add_argument("--rollouts", type=int, default=24); ap.add_argument("--seed", type=int, default=1)
a = ap.parse_args()
won, played = collections.Counter(), collections.Counter()
for k, pod in enumerate(itertools.combinations(a.decks, 4)):
    with tempfile.NamedTemporaryFile(suffix=".csv") as f:
        cmd = [ROOT / "target/release/podsim", "run", ",".join(pod), "-n", str(a.n), "--seed", str(a.seed + k * 100000), "--csv", f.name, "--root", ROOT]
        if a.mc: cmd += ["--mc", "1,2,3,4", "--rollouts", str(a.rollouts)]
        subprocess.run(cmd, check=True, stdout=subprocess.DEVNULL)
        w = collections.Counter(r["winner"] for r in csv.DictReader(open(f.name)))
    print("  ".join(f"{d} {100 * w[str(i + 1)] / a.n:.1f}" for i, d in enumerate(pod)), flush=True)
    for i, d in enumerate(pod): won[d] += w[str(i + 1)]; played[d] += a.n
print("\noverall (25 is even)")
for d in sorted(a.decks, key=lambda d: -won[d] / played[d]):
    p = won[d] / played[d]
    print(f"{d:<12}{100 * p:5.1f} +- {196 * math.sqrt(p * (1 - p) / played[d]):.1f}")
