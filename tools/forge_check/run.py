#!/usr/bin/env python3
"""Converted cards against Forge itself: both play the same scene many times with every choice made at random, and what can come of it has to be the same.

  python3 tools/forge_check/run.py --forge DIR --work DIR "Sol Ring" ...     these cards
  python3 tools/forge_check/run.py --forge DIR --work DIR --sample 500       cards drawn at random, more likely the more precons play them, as many of each kind
  python3 tools/forge_check/run.py --forge DIR --work DIR --names FILE       one name a line
  ... --show         every difference in full, with the text and the entry   ... --redo podsim|forge   forgets what is known about these cards
  ... --deep         what only podsim had: Forge again with 400 samples (half a minute a scene), before it counts
  ... --entries FILE the entries of a library as it was (data/library/works.json of some commit), with --podsim PROGRAM of that time: how it was before
  ... --only podsim  asks only this side (after a change of the engine or the converter)
  ... --report       only compares what is there                             ... --seed S, --most N (samples in Forge, 50), --jobs N (Forges at once, 1)

Needs a built Forge (forge-gui-desktop/target/*-jar-with-dependencies.jar) and podsim (cargo build --profile quick, or --release). DIR of --work keeps
the results (forge.jsonl by card and scene, podsim.jsonl by entry and engine): a run that was stopped goes on where it was. The card text decides which
of the two is wrong, not Forge. What has been settled for Forge's side or for a free choice stands in tools/forge_check/known.json: {card: {scene: why}}.

Scenes (Check.java and src/trial.rs play them from position.txt): cast; hand (an ability from the hand); use (one of its activated abilities); die; attack;
upkeep and theirs (the beginning of your turn and of an opponent's); ally (you cast Hill Giant), sorcery (Divination), gain (Angel's Mercy), land, allydies
and foedies (an artifact creature of yours, a creature of an opponent's); foe (an opponent casts a creature); saga (a Saga up to its third chapter). All but the beginnings go on to the end of the turn.
Not compared: which colours of mana were made or paid, the order of a library, choices of an opponent, and what is only seen with more turns or permanents.
"""
import argparse, collections, hashlib, json, os, pathlib, random, re, subprocess, sys, threading

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
from from_forge import Forge, Refuse, ROOT, by_hand   # noqa: E402

PROPS = ["Isamaru, Hound of Konda", "Hill Giant", "Divination", "Angel's Mercy", "Forest"]
KINDS = ("spell", "enter trigger", "other trigger", "activated ability", "static")


def digest(*x): return hashlib.sha1("\0".join(map(str, x)).encode()).hexdigest()[:12]


def scenes(s):
    """Which scenes say something about a card, by its script."""
    kind = re.search(r"^Types:(.*)$", s, re.M)[1].split(); front = s.split("\nALTERNATE")[0]; out = ["cast"]
    trig = re.findall(r"^T:(.*)$", front, re.M) + re.findall(r"^SVar:\w+:(Mode\$.*)$", front, re.M); mode = " ".join(re.findall(r"Mode\$ (\w+)", " ".join(trig))); key = " ".join(re.findall(r"^K:(.*)$", front, re.M))
    if re.search(r"Cycling|Channel|Transmute|Forecast|Reinforce|Suspend|Bloodrush|Foretell", key) or "ActivationZone$ Hand" in front: out.append("hand")
    if {"Instant", "Sorcery"} & set(kind): return out
    if "Saga" in kind: return out + ["saga"]
    if re.search(r"^A:AB\$", front, re.M) or re.search(r"Equip|Crew|Level up|Outlast|Reconfigure|Fortify|Saddle|Monstrosity|Adapt|Station|Class", key) or "Planeswalker" in kind: out.append("use")
    wide = lambda w: any(re.search(w, t) and re.search(r"Valid(Cards?|Activating\w+)\$ (?!Card\.Self\b)", t) for t in trig); gone = [t for t in trig if re.search(r"ChangesZone(All)?\b", t) and "Origin$ Battlefield" in t]
    static = bool(re.search(r"^[SR]:", front, re.M))
    if any("Self" in t or "Attached" in t for t in gone) or re.search(r"Undying|Persist|Afterlife|Fabricate|Soulshift|Modular|Haunt|Champion", key) or "Exploited" in mode: out.append("die")
    if re.search(r"Attack|Damage|Phase", mode) or re.search(r"Annihilator|Exalted|Melee|Myriad|Mobilize|Battle cry|Renown|Mentor|Training|Dethrone|Toxic|Infect|Ingest|Afflict|Decayed", key) or static and re.search(r"attack", front): out.append("attack")
    if "Phase" in mode or re.search(r"UpKeep|Upkeep|Echo|Fading|Vanishing|Chapter|Suspend|Phasing", key) or re.search(r"Untap|Draw", " ".join(re.findall(r"^[SR]:(.*)$", front, re.M))): out += ["upkeep", "theirs"]
    if wide(r"Destination\$ Battlefield|SpellCast|ChangesZoneAll|TokenCreated|CounterAdded") or static: out.append("ally")
    if re.search(r"SpellCast|Drawn|SpellAbilityCast|SpellCastOrCopy", mode) or static: out.append("sorcery")
    if re.search(r"LifeGained|SpellCast|LifeLost", mode) or re.search(r"Event\$ GainLife", front): out.append("gain")
    if any("Battlefield" in t and re.search(r"Land|Permanent", t) for t in trig if "ChangesZone" in t) or "LandPlayed" in mode: out.append("land")
    if any(not re.search(r"ValidCards?\$ Card\.Self", t) for t in gone) or "Sacrificed" in mode: out += ["allydies", "foedies"]
    if wide(r"SpellCast|Destination\$ Battlefield") and re.search(r"Opp|Any|Player|Creature", front): out.append("foe")
    return out


def group(s):
    """What kind of card it is, for the sample."""
    kind = re.search(r"^Types:(.*)$", s, re.M)[1].split()
    if {"Instant", "Sorcery"} & set(kind): return "spell"
    trig = re.findall(r"^T:(.*)$", s, re.M)
    if any("Destination$ Battlefield" not in t or "Card.Self" not in t for t in trig): return "other trigger"
    if trig: return "enter trigger"
    if re.search(r"^A:AB\$ (?!Mana)", s, re.M) or "Equip" in s: return "activated ability"
    if re.search(r"^[SR]:", s, re.M): return "static"


class Work:
    def __init__(self, a):
        self.dir = pathlib.Path(a.work); self.dir.mkdir(parents=True, exist_ok=True)
        self.forge, self.most, self.many = Forge(a.forge), a.most, a.jobs
        self.lib = json.loads(pathlib.Path(a.entries).read_text(encoding="utf-8")) if a.entries else None
        self.deck, self.entry, self.facts, self.no, self.jobs = {}, {}, {}, {}, []
        self.exe = max((p for p in (ROOT / "target/release/podsim", ROOT / "target/quick/podsim") if p.exists()), key=lambda p: p.stat().st_mtime, default=None) if not a.podsim else pathlib.Path(a.podsim)
        self.position = (HERE / "position.txt").read_text()
        self.side = {"forge": digest(self.position, re.search(r"VERSION = (\d+)", (HERE / "Check.java").read_text())[1]), "podsim": digest(self.position, self.exe and self.exe.stat().st_mtime_ns)}
        self.have = {k: {} for k in self.side}
        for k in self.have:
            p = self.dir / f"{k}.jsonl"
            for l in p.open(encoding="utf-8") if p.exists() else ():
                try: r = json.loads(l)
                except ValueError: continue   # (the run was stopped while it wrote this line)
                self.have[k][r["key"]] = r
    def add(self, n):
        k = n.split(" // ")[0]; s = self.forge.script(n)
        if s is None: self.no[k] = "no script"; return
        try:
            if not self.lib: e, o = self.forge.convert(n)
            else:
                if not (v := self.lib["cards"].get(k)) or v[6] == 0: raise Refuse("not in the library")
                e, o = v[6] or {}, dict(cost=v[0], type=v[1], text=v[3], **(dict(zip(("power", "toughness"), v[2].split("/"))) if v[2] else {}))
        except Refuse as x: self.no[k] = str(x); return
        self.entry[k], self.facts[k] = e, o
        self.deck[k] = self.brings({k: e}, {k: o})
        worn = "Aura" in o["type"] or "Equipment" in o["type"]
        for x in scenes(s): self.jobs.append((k, x, 1 if worn and (x not in ("cast", "hand", "use", "saga") or x == "use" and "Aura" in o["type"]) else 0))
    def brings(self, cards, facts):
        """A deck with these cards and the tokens they need."""
        tokens, every = {}, {**self.forge.new, **(self.lib["tokens"] if self.lib else {})}
        def walk(x):
            if isinstance(x, dict): [walk(v) for v in x.values()]
            elif isinstance(x, list): [walk(v) for v in x]
            elif isinstance(x, str) and x in every and x not in tokens: tokens[x] = every[x]; walk(every[x])
        walk(list(cards.values()))
        return {"name": "x", "commander": "Isamaru, Hound of Konda", "tribe": "Soldier", "identity": "WUBRG", "cards": {n: 1 for n in cards} | {"Forest": 1}, "with": {"oracle": facts | self.props["oracle"], "tokens": tokens, "cards": {n: e for n, e in cards.items() if e} | self.props["cards"]}}
    def props_deck(self):
        names = dict.fromkeys(l.split("|")[2] for l in self.position.splitlines() if l and l[0] != "#" and l.split("|")[1] != "life" and "token:" not in l) | dict.fromkeys(PROPS)
        self.props = {"oracle": {}, "cards": {}}; hand = by_hand()
        for n in names:
            if n in hand: continue
            e, o = self.forge.convert(n); self.props["oracle"][n] = o
            if o["text"] and not o["type"].startswith("Basic "): self.props["cards"][n] = e
        d = self.brings({}, {}); d["cards"] = {n: 1 for n in names}
        return d
    def key(self, side, j): return digest(self.side[side], *j, *([json.dumps(self.deck[j[0]], sort_keys=True)] if side == "podsim" and j[0] else [self.forge.script(j[0]) if j[0] else ""]))
    def need(self, side): return [j for j in self.jobs if self.key(side, j) not in self.have[side]]
    def run(self, only=None):
        for t in [threading.Thread(target=x) for k, x in (("podsim", self.podsim), ("forge", self.forge_side)) if only in (None, k)]: t.start(); self.threads = getattr(self, "threads", []) + [t]
        for t in self.threads: t.join()
    def feed(self, side, cmd, jobs, most, **k):
        """Sends the jobs one by one and keeps each answer. A program that dies or hangs loses that job only."""
        with (self.dir / f"{side}.jsonl").open("a", encoding="utf-8") as out:
            while jobs:
                p = subprocess.Popen(cmd, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.DEVNULL, text=True, encoding="utf-8", **k)
                if side == "forge" and p.stdout.readline().strip() != "ready": sys.exit("Forge doesn't start: CHECK_LOUD=1 shows why")
                while jobs:
                    try: j = jobs.pop(0)
                    except IndexError: break   # (the other one has taken it)
                    clock = threading.Timer(240, p.kill); clock.start()
                    try: p.stdin.write(f"{j[0]}\t{j[1]}\t{j[2]}\t{most}\n"); p.stdin.flush(); l = p.stdout.readline()
                    except BrokenPipeError: l = ""
                    clock.cancel()
                    r = json.loads(l) if l else {"card": j[0], "scene": j[1], "n": 0, "none": 0, "full": False, "bad": {"it stops or runs on for ever": 1}, "out": {}}
                    r["key"] = self.key(side, j); self.have[side][r["key"]] = r; out.write(json.dumps(r, ensure_ascii=False) + "\n"); out.flush()
                    if not l: break
                    if len(jobs) % 100 == 0: print(f"  {side}: {len(jobs)} left", file=sys.stderr, flush=True)
                p.stdin.close(); p.kill(); p.wait()
    def podsim(self):
        jobs = self.need("podsim"); f = self.dir / "decks.json"
        # (types have 128 bits for all the decks that are loaded)
        for k in range(0, len(names := list(dict.fromkeys(j[0] for j in jobs))), 40):
            some = set(names[k:k + 40]); f.write_text(json.dumps({"props": self.base, "cards": {n: self.deck[n] for n in some if n}}, ensure_ascii=False), encoding="utf-8")
            self.feed("podsim", ["nice", str(self.exe), "trial", str(f), "--position", str(HERE / "position.txt")], [j for j in jobs if j[0] in some], 12000, cwd=ROOT)
    def verdict(self, j):
        p, f = (self.have[s].get(self.key(s, j)) for s in ("podsim", "forge"))
        return p and f and compare(tidy(p), tidy(f))
    def forge_side(self, jobs=None):
        jobs = list(jobs) if jobs else self.need("forge")
        if not jobs: return
        jar = next((self.forge.root / "forge-gui-desktop/target").glob("*-jar-with-dependencies.jar"), None)
        if not jar: sys.exit("build Forge first (forge-gui-desktop, with dependencies)")
        # (a home and a working directory of its own: nothing is written into the checkout)
        out = self.dir / "java"; (out / "run").mkdir(parents=True, exist_ok=True); (out / "home").mkdir(exist_ok=True); res = out / "run/res"
        if not res.exists(): res.symlink_to((self.forge.root / "forge-gui/res").resolve())
        subprocess.run(["nice", "javac", "-nowarn", "-cp", str(jar), "-d", str(out / "classes"), str(HERE / "Check.java")], check=True, stderr=subprocess.DEVNULL)
        cmd = ["nice", "java", f"-Duser.home={(out / 'home').resolve()}", "-Djava.awt.headless=true", "-Xmx1500m", "-XX:+UseSerialGC", "-cp", f"{(out / 'classes').resolve()}:{jar.resolve()}", "Check", str(HERE / "position.txt")]
        ts = [threading.Thread(target=self.feed, args=("forge", cmd, jobs, self.most), kwargs={"cwd": out / "run"}) for _ in range(self.many)]
        for t in ts: t.start()
        for t in ts: t.join()


def parts(x):
    """A result in pieces: {(when, seat, what): value}."""
    out = {}
    for w, half in zip(("", "then "), x.split("\n")):
        for q, seat in enumerate(half.split(" || ")):
            for f in seat.split(" | "): k, _, v = f.partition(" "); out[w, q, k] = v
    return out


def pieces(x):
    """The same, down to each card and permanent (with how many there are of it)."""
    out = set()
    for k, v in parts(x).items():
        if k[2] in ("table", "hand", "grave", "exile"): out |= {(k, i) for i in collections.Counter(v.split("; " if k[2] == "table" else ",")).items()}
        else: out.add((k, v))
    return out


def differ(x, of):
    """How a result differs from the nearest one of the other side."""
    a = parts(x); best = None
    for y in of:
        b = parts(y); d = [k for k in dict.fromkeys([*a, *b]) if a.get(k) != b.get(k)]
        if best is None or len(d) < len(best[0]): best = (d, b)
    if best is None: return "nothing to compare with"
    def one(k):
        v, w = a.get(k), best[1].get(k)
        if v is not None and w is not None and k[2] in ("table", "hand", "grave", "exile"):
            s = "; " if k[2] == "table" else ","; A, B = collections.Counter(v.split(s)), collections.Counter(w.split(s))
            v, w = " + ".join((A - B).elements()) or "-", " + ".join((B - A).elements()) or "-"
        return f"{k[0]}{k[1]} {k[2]}: {v} (nearest there: {w})"
    return " / ".join(map(one, best[0][:6]))


def tidy(r):
    """Names as podsim has them: a split card by its first half."""
    # (which of your lands pays at the end of the turn is nobody's question here)
    paid = lambda k: "\n".join([h if i == 0 else " || ".join([re.sub(r"\b(Plains|Island|Swamp|Mountain|Forest|Sol Ring) T(?=;| \||$)", r"\1", q) if j == 0 else q for j, q in enumerate(h.split(" || "))]) for i, h in enumerate(k.split("\n"))])
    r["out"] = {re.sub(r" // [^,;|\n]*(?=[,;|\n]| \|)", "", paid(k)): v for k, v in r["out"].items()}; return r


def compare(p, f):
    """(verdict, [lines]): same, none (neither could do anything), bad (one of them failed), differs, thin (too many results to have seen them all, but no part of one that the other side hasn't)."""
    if p["bad"] or f["bad"] and not f["out"]: return "bad", [f"podsim: {k}" for k in p["bad"]] + [f"Forge: {k}" for k in f["bad"]]
    if not p["out"] and not f["out"]: return "none", []
    P, F = set(p["out"]), set(f["out"]); free = {k for k, v in f["out"].items() if v[1]}
    if P and not F or F and not P: return "differs", ["only podsim can do this" if P else "only Forge can do this"]
    more, less = P - F, free - P; lines = []
    def sure(some, all_, r):
        """Of the results that the other side didn't show: those with a part that it never showed, if it was asked too seldom to have shown everything."""
        # (results that came once only tell how much there is that didn't come at all)
        if sum((v if isinstance(v, int) else v[0]) == 1 for v in r["out"].values()) <= r["n"] / 250 and r["n"] >= 8 * len(all_ | some): return some
        seen = {i for y in all_ for i in pieces(y)}; return {x for x in some if any(i not in seen for i in pieces(x))}
    had = more or less; more, less = sure(more, F, f), sure(less, P, p)
    if had and not more and not less: return "thin", []
    for x in sorted(more, key=lambda x: -p["out"][x])[:4]: lines.append(f"only podsim ({len(more)} of {len(P)}): {differ(x, F)}")
    for x in sorted(less, key=lambda x: -f["out"][x][1])[:4]: lines.append(f"only Forge ({len(less)} of {len(free)}): {differ(x, P)}")
    return ("differs" if lines else "same"), lines


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cards", nargs="*"); ap.add_argument("--forge", default=os.environ.get("FORGE", "")); ap.add_argument("--work", required=True); ap.add_argument("--names"); ap.add_argument("--sample", type=int); ap.add_argument("--podsim"); ap.add_argument("--entries"); ap.add_argument("--jobs", type=int, default=1); ap.add_argument("--deep", action="store_true"); ap.add_argument("--only", choices=("podsim", "forge"))
    ap.add_argument("--seed", type=int, default=1); ap.add_argument("--most", type=int, default=50); ap.add_argument("--redo", choices=("podsim", "forge")); ap.add_argument("--show", action="store_true"); ap.add_argument("--report", action="store_true"); ap.add_argument("--json")
    a = ap.parse_args()
    w = Work(a); w.base = w.props_deck()
    names = list(a.cards) + (pathlib.Path(a.names).read_text(encoding="utf-8").split("\n") if a.names else [])
    if a.sample: names += sample(w.forge, a.sample, a.seed)
    # (the position without any card: both have to agree on that first)
    if not a.cards: w.jobs += [("", x, 0) for x in ("attack", "upkeep", "theirs", "ally", "sorcery", "gain", "land", "allydies", "foedies", "foe")]
    w.deck[""] = w.base
    for n in dict.fromkeys(x for x in names if x): w.add(n)
    if a.redo: w.have[a.redo] = {}
    if not a.report:
        w.run(a.only)
        # what only podsim had: Forge once more, thoroughly, before it counts
        w.again = [j for j in w.jobs if (v := w.verdict(j)) and (v[0] == "thin" or v[0] == "differs" and any(l.startswith("only podsim (") for l in v[1])) and w.have["forge"][w.key("forge", j)]["n"] < 200]
        if w.again and a.deep and a.only != "podsim": print(f"  {len(w.again)} scenes once more", file=sys.stderr); w.most = 400; w.forge_side(w.again)
    known = json.loads((HERE / "known.json").read_text(encoding="utf-8")) if (HERE / "known.json").exists() else {}
    count, cards, told = collections.Counter(), collections.defaultdict(set), {}
    for j in w.jobs:
        p, f = (w.have[s].get(w.key(s, j)) for s in ("podsim", "forge"))
        if not p or not f: count["not yet"] += 1; continue
        v, l = w.verdict(j)
        if v == "differs" and (why := known.get(j[0], {}).get(j[1])): v = "known: " + why.split(":")[0]
        count[v] += 1; cards[j[0]].add(v)
        if v in ("differs", "bad"): told.setdefault(j[0], []).append((j[1], v, l))
    for n, l in told.items():
        print(f"# {n}")
        if a.show and n: print("   ", w.facts[n].get("power", ""), w.facts[n]["type"], "|", w.facts[n]["text"].replace("\n", " // ")); print("   ", json.dumps(w.entry[n], ensure_ascii=False))
        for s, v, x in l:
            print(f"  {s}{' (failed)' if v == 'bad' else ''}"); [print("     ", y[:700]) for y in x]
    if a.json: pathlib.Path(a.json).write_text(json.dumps(told, ensure_ascii=False, indent=1), encoding="utf-8")
    cards.pop("", None); worst = collections.Counter(next((k for k in ("differs", "bad") if k in v), None) or next((k for k in sorted(v) if k.startswith("known")), None) or ("same" if "same" in v else "thin" if "thin" in v else "none") for v in cards.values())
    print(f"scenes: {dict(count)}\ncards: {len(cards)}: {dict(worst)}" + (f"; refused by the converter: {len(w.no)}" if w.no else ""))
    return bool(told)


def sample(forge, n, seed):
    """Converted cards, drawn by how many precons play them (and 1 for being a card), as many of each kind as there are."""
    from forge_gaps import precons
    hand, r = by_hand(), random.Random(seed); play = collections.Counter(x.split(" // ")[0] for _, l in precons(forge).values() for x in l)
    lib = json.loads((ROOT / "data/library/works.json").read_text(encoding="utf-8"))["cards"]
    pool = {k: [] for k in KINDS}
    for c, v in lib.items():
        if v[6] in (0, None) or c in hand or not (s := forge.script(c)): continue
        if (g := group(s)): pool[g].append((r.random() ** (1 / (1 + 3 * play[c])), c))
    out = []
    for k in KINDS: out += [c for _, c in sorted(pool[k], reverse=True)[:-(-n // len(KINDS))]]
    return out


if __name__ == "__main__": sys.exit(main())
