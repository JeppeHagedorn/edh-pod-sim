"""Compares src/shigeki.rs's check for the loop with another solver of the same question (gex-solver, a checkout that may be built in).

  OUT=/tmp/pos.jsonl cargo test --profile quick shigeki_positions -- --ignored
  python3 tools/check_shigeki.py /path/to/a/copy/of/gex-solver /tmp/pos.jsonl
"""
import collections
import json
import sys

sys.path[:0] = [sys.argv[1], sys.argv[1] + "/tests"]
from test_solver import Pos  # noqa: E402

GREAVES = "Lightning Greaves"
n = collections.Counter()
for line in open(sys.argv[2]):
    q = json.loads(line)
    g = Pos()
    g.lands = [{"name": "Forest", "tapped": False} for _ in range(q["forests"])]
    name = lambda c: "Bala Ged Recovery // Bala Ged Sanctuary" if c == "Bala Ged Recovery" else c
    g.hand, g.gy = list(map(name, q["hand"])), list(map(name, q["gy"]))
    g.sz = {"hand": "hand", "graveyard": "gy", "battlefield": "bf", "command": "cz"}[q["zone"]]
    for c in q["field"]:
        if c in ("Llanowar Druid", "Keeper of Progenitus", "Shang-Chi, Master of Kung Fu"):
            g.creatures.append({"name": c, "sick": False})
        else:
            g.artifacts.append(c)
    r = g.run({"op": "float_all"}, {"op": "find_combo"})[-1]["value"]
    theirs, ours = r and r["net_per_loop"], q["net"]
    kind = "same" if theirs == ours else "both, another loop" if r and ours is not None else "only ours" if ours is not None else "only theirs"
    if kind == "only theirs":
        kind += ": break-even, Peerless Recycling with one target" if theirs == 0 else ": Rofellos's Gift with nothing to show" if "Rofellos's Gift" in q["hand"] + q["gy"] else ""
    if kind == "same":
        kind += ", a loop" if r else ", none"
    n[kind] += 1
    if kind.startswith("only") and n[kind] <= 3 or kind.startswith("both") and n[kind] <= 2:
        print(kind, "|", q, "|", r and (r["line"], r["net_per_loop"], r["shigeki_regrowth"], r["extra_regrowths"], r["keeper"], r["equipment"], r["czc"]))
print(sum(n.values()), dict(n))
