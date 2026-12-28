#!/usr/bin/env python3
"""Commander brackets of the decks (data/brackets.json: the brackets, the Game Changers, the two-card combos and whether they are meant).

python3 tools/brackets.py [DECK...]          what the rules alone demand, how fast the deck is (data/speed.json), a proposal, and the bracket it has
python3 tools/brackets.py --measure [DECK...] plays the games for data/speed.json (-n per deck in the field, --jobs threads; about half an hour for every deck)
python3 tools/brackets.py --try [DECK...]    the deck among the others of bracket 3 and of bracket 4 (--in 2,3), -n games each (3000): which one gives it an even share?
python3 tools/brackets.py --within           win rates inside each bracket (-n games per bracket, --jobs threads)
python3 tools/brackets.py --spellbook DECK   asks Commander Spellbook for two-card combos that data/brackets.json doesn't list yet (sends the card names)
python3 tools/brackets.py --refresh          takes the list of Game Changers from Scryfall and says what changed

A deck's bracket is a judgement: "bracket" and "bracket_why" in data/decks/DECK.json, written by hand, never below what the rules demand.
What the owner of the decks has said stands above all measurements ("decided" in data/brackets.json); what is only assumed is marked there too.
"""
import argparse, collections, csv, datetime, itertools, json, math, pathlib, random, re, subprocess, sys, tempfile, urllib.request
from shown import shown
ROOT = pathlib.Path(__file__).resolve().parent.parent
PATH, SPEED = ROOT / "data/brackets.json", ROOT / "data/speed.json"
B = json.loads(PATH.read_text())
OWNER, ASSUMED = B["decided"]["owner"], B["decided"]["assumed"]
NAMES = {b["n"]: b["name"] for b in B["brackets"]}
load = lambda s: json.loads((ROOT / f"data/decks/{s}.json").read_text())
front = lambda c: c.split(" // ")[0]
CHANGERS = {front(c): k for c, k in B["game_changers"]["cards"].items()}
# only a hint to read the card: what counts is whether four or more lands a player are regularly gone, tapped or changed
LANDS = re.compile(r"(destroy|exile|return|sacrifices?) (all|each|every|four|five|six|X) [^.]*\blands?\b|\blands? [^.]*don't untap|nonbasic lands are|each player sacrifices [^.]*\blands", re.I)


def rules(slug, deck=None, oracle=None):
    """What the rules alone say: {"floor", "why": [...], "ask": [...]}. `ask`: only a person can tell."""
    d, o = deck or load(slug), oracle or json.loads((ROOT / "data/oracle.json").read_text())
    cards = [c for c in [d["commander"], d.get("partner"), *d["cards"]] if c]
    text = {c: o.get(c, {}).get("text", "") for c in cards}
    gc = [c for c in cards if front(c) in CHANGERS]
    fast = [c for c in gc if CHANGERS[front(c)] == "fast mana"]
    extra = [c for c in cards if re.search(r"(?<!they )\btakes? (an|two|three|x) extra turn", text[c], re.I)]
    combos = B["combos"]["decks"].get(slug, [])
    meant = [c for c in combos if c["intended"] and not c.get("needs")]
    why, ask, floor = [], [], 1
    for b in B["brackets"]:
        broken = []
        over = lambda have, most: most is not None and len(have) > most
        if over(gc, b["game_changers"]): broken.append(f"{len(gc)} Game Changer{'s' * (len(gc) > 1)}: {', '.join(gc)}")
        if over(fast, b["fast_mana"]): broken.append(f"fast mana: {', '.join(fast)}")
        if over(extra, b["extra_turns"]): broken.append(f"{len(extra)} cards for extra turns: {', '.join(extra)}")
        if meant and not b["two_card_combos"]: broken.append("two-card combos: " + "; ".join(" + ".join(c["cards"]) for c in meant))
        if not broken: break
        floor, why = b["n"] + 1, broken
    for c in combos:
        if c["intended"] is None and not c.get("needs"): ask.append(f"bracket 4 if meant as a combo: {' + '.join(c['cards'])} ({c['why']})")
    if len(extra) == 1: ask.append(f"one card for an extra turn is fine unless it comes back again and again: {extra[0]}")
    ask += [f"mass land denial? {c}" for c in cards if LANDS.search(text[c])]
    return dict(floor=floor, why=why, ask=ask, changers=gc)


def conflict(slug, floor):
    """The owner's word against the rules, or None."""
    return f"the owner says {max(OWNER[slug])} at most, the rules demand {floor}" if slug in OWNER and floor > max(OWNER[slug]) else None


def refused(slug, deck, floor):
    """Why a deck can't have the bracket in its file, or None. The owner's word goes first: a conflict with the rules is only printed."""
    has = deck.get("bracket")
    if slug in OWNER and has not in OWNER[slug]: return f"the owner has said bracket {' or '.join(map(str, OWNER[slug]))}, the file says {has}"
    if not has or has > 5 or has < floor and not conflict(slug, floor): return f"needs a bracket from {floor} up"
    return None if deck.get("bracket_why") else "no bracket_why"


def proposal(slug, floor, speed):
    """The bracket by rules and speed, or None without a measurement. Turns alone on the table (`clock`), and what is won against the common field."""
    s = speed.get(slug)
    if not s: return None
    t, w = s["alone"]["win_turn"], s["field"]["win"]
    fast = 4 if t <= FAST[0] or w >= STRONG[0] else 3 if t <= FAST[1] or w >= STRONG[1] else 2
    return max(floor, fast)
FAST, STRONG = (6, 7), (42, 34)


def games(pod, n, seed, jobs, *extra):
    with tempfile.NamedTemporaryFile(suffix=".csv") as f:
        subprocess.run(["nice", ROOT / "target/release/podsim", "run", ",".join(pod), "-n", str(n), "--seed", str(seed), "--threads", str(jobs), "--root", ROOT, "--csv", f.name, *extra], check=True, stdout=subprocess.DEVNULL)
        return list(csv.DictReader(open(f.name)))


def clock(rows, alone=False):
    """For the first deck of the pods: when it wins and takes its first opponent out, in turns of its own (median), and the share of all games by then."""
    n, wins = len(rows), sorted(int(r["own"]) for r in rows if r["winner"] == "1")
    outs = [[x.split(":") for x in r["outs"].split(";") if x] for r in rows]
    # (with nobody else there, whoever loses in their own turn has been drawn out by this deck)
    first = sorted(min(l) for l in ([int(t) for who, by, t in g if by in ("01" if alone else "1") and who != "1"] for g in outs) if l)
    by = lambda l: {str(k): round(100 * sum(t <= k for t in l) / n, 1) for k in (5, 6, 7, 8, 10)}
    # over all games: a deck that seldom wins has no median
    mid = lambda l: l[(n - 1) // 2] if len(l) > (n - 1) // 2 else None
    return dict(games=n, win=round(100 * len(wins) / n, 1), win_turn=wins[len(wins) // 2] if wins else None, won_by=by(wins),
                first_out=first[len(first) // 2] if first else None, takes_one=round(100 * len(first) / n, 1), out_by=by(first), half_out_by=mid(first))


def measure(slugs, n, jobs):
    """Two measurements: against opponents with nothing but lands, and against the common field: the same threes of random decks for every deck."""
    res = json.loads(SPEED.read_text()) if SPEED.exists() else dict(decks={})
    r = random.Random(20261214); field = [r.sample(shown(ROOT), 3) for _ in range(60)]
    # (only some decks: against what the others in the file were measured with, also when there are more decks by now)
    if res.get("field") and set(res["decks"]) - set(slugs): field = [f.split(",") for f in res["field"]]
    res.update(note="tools/brackets.py --measure. Turns are the deck's own turns. alone: three opponents with nothing but lands. field: 60 threes of random decks, the same for every deck. "
               "win_turn, first_out: the median of the games in which it happens; won_by, out_by: % of all games", field=[",".join(f) for f in field])
    for s in slugs:
        alone = clock(games([s] * 4, max(200, n // 3), 5_000_001, jobs, "--idle", "2,3,4"), True)
        rows = [g for k, f in enumerate(field) for g in games([s, *f], max(4, n // len(field) // 4 * 4), 6_000_001 + 1000 * k, jobs)]
        res["decks"][s] = dict(alone=alone, field=clock(rows))
        print(f"{s:<10} alone: wins in turn {alone['win_turn']}, first out {alone['first_out']} | field: {res['decks'][s]['field']['win']}%, turn {res['decks'][s]['field']['win_turn']}, first out {res['decks'][s]['field']['first_out']}", flush=True)
        res["decks"] = dict(sorted(res["decks"].items()))
        save(res)


def trial(slugs, brackets, n, jobs):
    """The deck against every three of the other decks of a bracket, each equally often, seats rotated. Into data/speed.json ("among")."""
    decks, res = {s: load(s).get("bracket") for s in shown(ROOT)}, json.loads(SPEED.read_text())
    for s in slugs:
        for b in brackets:
            field = [x for x in decks if decks[x] == b and x != s]; pods = list(itertools.combinations(field, 3))
            each = 4 * math.ceil(n / len(pods) / 4)
            rows = [g for k, f in enumerate(pods) for g in games([s, *f], each, 9_000_001 + 1_000_000 * b + each * k, jobs)]
            w = sum(g["winner"] == "1" for g in rows) / len(rows)
            res.setdefault("among", {}).setdefault(s, {})[str(b)] = dict(games=len(rows), win=round(100 * w, 1), field=",".join(field))
            print(f"{s:<10} among bracket {b} ({', '.join(field)}): {100 * w:.1f} +- {196 * math.sqrt(w * (1 - w) / len(rows)):.1f}% of {len(rows)} games", flush=True)
    save(res)


def save(res):
    SPEED.write_text(re.sub(r"\{\n\s+\"(5|games)\"[^{}]*\}", lambda m: " ".join(m.group(0).split()), json.dumps(res, indent=1)) + "\n")


def within(n, jobs):
    """Random pods inside each bracket. One with fewer than four decks is filled up from its neighbours; those are counted but marked."""
    decks = {s: load(s).get("bracket") for s in shown(ROOT)}
    for b in sorted({v for v in decks.values() if v}):
        own, r = [s for s in decks if decks[s] == b], random.Random(b)
        near = [s for s in decks if decks[s] and abs(decks[s] - b) == 1] if len(own) < 4 else []
        won, had, left, pods = collections.Counter(), collections.Counter(), [], []
        while len(pods) * 8 < n:
            if near: pods.append(r.sample(own, len(own)) + r.sample(near, 4 - len(own))); continue
            if len(left) < 4: left += r.sample([s for s in own if s not in left], len(own) - len(left))
            pods.append(left[:4]); left = left[4:]
        for k, p in enumerate(pods):
            for g in games(p, 8, 8_000_001 + 100_000 * b + 8 * k, jobs):
                for i, s in enumerate(p): had[s] += 1; won[s] += g["winner"] == str(i + 1)
        print(f"\nBracket {b} {NAMES[b]}: {8 * len(pods)} games" + (f", filled up from the neighbours ({len(own)} of its own)" if near else ""))
        for s in sorted(had, key=lambda s: -won[s] / had[s]):
            w = won[s] / had[s]
            print(f"  {s:<11}{100 * w:5.1f} +- {196 * math.sqrt(w * (1 - w) / had[s]):.1f}" + (f"  (bracket {decks[s]})" if decks[s] != b else ""), flush=True)


def ask(url, body=None):
    q = urllib.request.Request(url, headers={"User-Agent": "podsim/0.1", "Accept": "application/json", "Content-Type": "application/json"}, data=body and json.dumps(body).encode())
    return json.loads(urllib.request.urlopen(q, timeout=60).read())


def refresh():
    url, new = B["game_changers"]["url"], []
    while url: d = ask(url); new += [c["name"] for c in d["data"]]; url = d.get("next_page")
    old = B["game_changers"]["cards"]
    if len(new) < 20: sys.exit(f"only {len(new)} cards: not taken over")
    added, gone = sorted(set(new) - set(old)), sorted(set(old) - set(new))
    B["game_changers"].update(date=datetime.date.today().isoformat(), cards={c: old.get(c, "?") for c in sorted(new)})
    s = PATH.read_text(); start = s.index('"game_changers": {\n  "date"'); end = s.index('\n },', start)
    PATH.write_text(s[:start] + '"game_changers": ' + json.dumps(B["game_changers"], indent=1, ensure_ascii=False).replace("\n", "\n ") [:-3] + s[end:])
    print(f"{len(new)} Game Changers. New: {', '.join(added) or 'none'}. Gone: {', '.join(gone) or 'none'}.")
    if added: print("Give the new ones a category (\"?\" now) from the article of the last update: \"fast mana\" counts by itself.")
    for s in shown(ROOT, also=["xyris"]):
        l = [c for c in [load(s)["commander"], *load(s)["cards"]] if c in added or c in gone]
        if l: print(f"  {s}: {', '.join(l)}")


def spellbook(slug):
    d, url, seen = load(slug), "https://backend.commanderspellbook.com/find-my-combos?limit=100", []
    lead = [front(c) for c in (d["commander"], d.get("partner")) if c]
    known = [set(c["cards"]) for c in B["combos"]["decks"].get(slug, [])]
    while url: r = ask(url, dict(commanders=[dict(card=c) for c in lead], main=[dict(card=front(c)) for c in d["cards"]])); seen += r["results"]["included"]; url = r["next"]
    print(f"{slug}: {len(seen)} combos in the deck")
    for v in seen:
        cards = [u["card"]["name"] for u in v["uses"]]
        if len(cards) + len(v.get("requires", [])) > 2 or set(cards) in known: continue
        print(f"  not in data/brackets.json: {' + '.join(cards)} ({v['id']}): {', '.join(p['feature']['name'] for p in v['produces'])}")


def show(slugs):
    data, bad = json.loads(SPEED.read_text()) if SPEED.exists() else {}, 0
    speed = data.get("decks", {})
    for s in slugs:
        d, r = load(s), rules(s)
        has, p, v = d.get("bracket"), proposal(s, r["floor"], speed), speed.get(s)
        print(f"{s}: bracket {has} {NAMES.get(has, '(none yet)')} | the rules alone: {r['floor']} or more | {f"the owner's word: {' or '.join(map(str, OWNER[s]))} (rules and measurements: {p or '?'})" if s in OWNER else f"proposal {p or '? (--measure)'}"}")
        if conflict(s, r["floor"]): print(f"    CONFLICT: {conflict(s, r['floor'])}")
        if s in ASSUMED: print(f"    assumed: {ASSUMED[s]}")
        for c in B["combos"]["decks"].get(s, []):
            if c.get("needs"): print(f"    no combo of two cards: {' + '.join(c['cards'])} also needs {c['needs']}")
        for x in r["why"]: print(f"    rule: {x}")
        for x in r["ask"]: print(f"    ask:  {x}")
        if v:
            a, f = v["alone"], v["field"]
            print(f"    alone on the table: wins in turn {a['win_turn']}, by turn 5/6/7/8 {'/'.join(str(a['won_by'][k]) for k in '5678')}% | first opponent out in turn {a['first_out']}")
            print(f"    common field: wins {f['win']}%, in turn {f['win_turn']}, by turn 5/6/7/8 {'/'.join(str(f['won_by'][k]) for k in '5678')}% | takes somebody out in {f['takes_one']}%, first in turn {f['first_out']}")
        for b, x in data.get("among", {}).get(s, {}).items(): print(f"    among bracket {b}: wins {x['win']}% of {x['games']} games ({x['field']})")
        if refused(s, d, r["floor"]): bad += 1; print(f"    !! {refused(s, d, r['floor'])}")
    return bad


if __name__ == "__main__":
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("decks", nargs="*"); ap.add_argument("-n", type=int, default=0); ap.add_argument("--jobs", type=int, default=2)
    ap.add_argument("--try", dest="trial", action="store_true"); ap.add_argument("--in", dest="among", default="3,4")
    for k in ("measure", "within", "refresh", "spellbook"): ap.add_argument("--" + k, action="store_true")
    a = ap.parse_args(); decks = a.decks or shown(ROOT)
    if a.refresh: refresh()
    elif a.spellbook: [spellbook(s) for s in decks]
    elif a.measure: measure(decks, a.n or 480, a.jobs)
    elif a.trial: trial(decks, [int(b) for b in a.among.split(",")], a.n or 3000, a.jobs)
    elif a.within: within(a.n or 3000, a.jobs)
    else: sys.exit(1 if show(decks) else 0)
