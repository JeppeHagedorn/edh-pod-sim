#!/usr/bin/env python3
"""Adds up what `podsim differ` and `podsim split` write (one JSON object per line; several files of the same command are put together).

  tools/second.py FILE [FILE..] [--kind hold,more] [--card TEXT] [--rows 25] [--examples 10] [--min 0]

differ: where Monte Carlo would do something else, by kind of decision, by card and by pair of plays. `gain` comes from new playouts, not from those
that found the difference, so its mean over a row is honest (one single difference still is mostly noise). It is in points: hundredths of the
player's share of the position after the playouts (a won game: 100). `in`: in how many games. `per game` = the sum of the gains / games: which kinds
matter; not games won. `sure`: how many are more than two standard errors above zero.
split: games won with Monte Carlo in the seat, against the default pilot on the same seeds.
"""
import argparse, collections, json, math


def row(l):
    n = len(l)
    m = sum(l) / n
    return m, 196 * math.sqrt(sum((x - m) ** 2 for x in l) / max(n - 1, 1) / n), n


def differ(rows, a):
    games = [r for r in rows if "asked" in r]
    diffs = [r for r in rows if "gain" in r]
    asked = collections.Counter()
    for g in games:
        asked.update(g["asked"])
    print(f"{len(games)} games, {100 * sum(g['won'] for g in games) / len(games):.1f}% won, {sum(g['ms'] for g in games) / 1000 / len(games):.1f} s a game; too crowded to ask: {sum(g['crowded'] for g in games)}")
    print("questions a game: " + ", ".join(f"{k} {n / len(games):.1f}" for k, n in asked.most_common()) + " (`spell`: any play in a main phase)")
    if a.kind:
        diffs = [d for d in diffs if d["kind"] in a.kind.split(",")]
    if a.card:
        diffs = [d for d in diffs if a.card.lower() in (d["ours"] + " | " + d["other"]).lower()]

    def table(title, key, only=lambda d: True):
        t = collections.defaultdict(list)
        for d in diffs:
            if only(d):
                t[key(d)].append(d)
        print(f"\n{title}\n{'a game':>7}{'in':>5}{'gain':>7}{'per game':>9}{'+-95%':>7}{'sure':>6}  what (default pilot -> Monte Carlo)")
        for k, l in sorted(t.items(), key=lambda x: -sum(d["gain"] for d in x[1]))[: a.rows]:
            # (the same question comes back turn after turn: the error is that of the sums of the games)
            by = collections.Counter()
            for d in l:
                by[d["seed"], d["pod"]] += d["gain"]
            m, e, _ = row([by[g["seed"], g["pod"]] for g in games])
            print(f"{len(l) / len(games):7.2f}{len(by):5}{100 * sum(d['gain'] for d in l) / len(l):7.2f}{100 * m:9.2f}{e:7.2f}{sum(d['gain'] > 2 * d['se'] for d in l):6}  {k}")

    table("By kind", lambda d: d["kind"])
    table("By kind and whose turn, phase of the game", lambda d: f"{d['kind']}, {'own turn' if d['own'] else 'another turn'}, round {'1-4' if d['round'] < 5 else '5-8' if d['round'] < 9 else '9+'}")
    table("By card that the default pilot would play", lambda d: f"{d['cards'][0]} ({d['kind']})", lambda d: d["cards"][0] not in ("", "-"))
    table("By card that Monte Carlo would play", lambda d: f"{d['cards'][1]} ({d['kind']})", lambda d: d["cards"][1] not in ("", "-"))
    table("By pair of plays", lambda d: f"{d['cards'][0]} -> {d['cards'][1]} ({d['kind']})", lambda d: d["cards"] != ["", ""])
    print("\nExamples (gain less two standard errors, one a game; `podsim watch POD --seed SEED` shows the game)")
    seen = set()
    for d in sorted(diffs, key=lambda d: 2 * d["se"] - d["gain"]):
        if len(seen) >= a.examples:
            break
        if (d["seed"], d["pod"]) in seen or d["gain"] < a.min:
            continue
        seen.add((d["seed"], d["pod"]))
        s = "" if not d["score"] else f", default's scores {d['score'][0]:.1f} / {d['score'][1]:.1f}"
        print(f"  {d['pod']} --seed {d['seed']}, turn {d['turn']} (round {d['round']}, {'own' if d['own'] else 'another'} turn), {d['kind']}: {d['ours']}  ->  {d['other']}: {100 * d['gain']:+.0f} +- {196 * d['se']:.0f}{s}")


def split(rows, a):
    base = 100 * sum(r["won"] for r in rows) / len(rows)
    ms = sum(r["ms"] for r in rows) / len(rows)
    print(f"{len(rows)} games; default pilot: {base:.1f}% won, {ms / 1000:.2f} s a game\n{'won %':>7}{'gain':>7}{'+-95%':>7}{'won':>5}{'lost':>5}{'followed':>9}{'s a game':>9}  way")
    for w in sorted({w for r in rows for w in r["ways"]}):
        l = [(r, r["ways"][w]) for r in rows if w in r["ways"]]
        m, e, n = row([x["won"] - r["won"] for r, x in l])
        print(f"{100 * sum(x['won'] for _, x in l) / n:7.1f}{100 * m:7.1f}{e:7.1f}{sum(x['won'] > r['won'] for r, x in l):5}{sum(x['won'] < r['won'] for r, x in l):5}"
              f"{sum(x['followed'] for _, x in l) / n:9.1f}{sum(x['ms'] for _, x in l) / n / 1000:9.1f}  {w}" + (f"  ({n} games)" if n < len(rows) else ""))


p = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
p.add_argument("files", nargs="+")
p.add_argument("--kind")
p.add_argument("--card")
p.add_argument("--rows", type=int, default=25)
p.add_argument("--examples", type=int, default=10)
p.add_argument("--min", type=float, default=0)
a = p.parse_args()
rows = []
for f in a.files:
    for l in open(f):
        try:
            rows.append(json.loads(l))
        except ValueError:
            pass  # the last line of a run that was stopped
if any("ways" in r for r in rows):
    # (one game once, even if it was played in several files with other ways)
    games = {}
    for r in rows:
        k = (r["seed"], r["pod"])
        if k in games:
            games[k]["ways"].update(r["ways"])
        else:
            games[k] = r
    split(list(games.values()), a)
else:
    differ(rows, a)
