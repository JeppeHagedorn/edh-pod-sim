#!/usr/bin/env python3
"""Converted cards against Forge itself: both play the same scene many times with every choice made at random, and what can come of it has to be the same.

  python3 tools/forge_check/run.py --forge DIR --work DIR "Sol Ring" ...     these cards
  python3 tools/forge_check/run.py --forge DIR --work DIR --sample 500       cards drawn at random, more likely the more precons play them, as many of each kind
  python3 tools/forge_check/run.py --forge DIR --work DIR --names FILE       one name a line
  python3 tools/forge_check/run.py --forge DIR --work DIR --new [COMMIT] --each 10   new cards, or with another entry, since a commit (HEAD): up to 10 for each
                                                                             effect, number, condition, trigger, key that the library didn't have then, and --sample N of the others
  python3 tools/forge_check/run.py --forge DIR --work DIR --by-hand FILE     entries made by hand (data/cards), all that FILE names: the scene is chosen by Forge's script as ever;
                                                                             a card named otherwise is taken from there, too, if the converter leaves it to a person
  python3 tools/forge_check/run.py --forge DIR --work DIR --cover 1          one card at least for every such word that there is, over the whole library
  ... --show         every difference in full, with the text and the entry   ... --redo podsim|forge   forgets what is known about these cards
  ... --deep         what only podsim had: Forge again with 400 samples (half a minute a scene), before it counts
  ... --entries FILE the entries of a library as it was (data/library/works.json of some commit), with --podsim PROGRAM of that time: how it was before
  ... --only podsim  asks only this side (after a change of the engine or the converter)
  ... --report       only compares what is there                             ... --seed S, --most N (samples in Forge, 50), --jobs N (Forges at once, 1)

Needs a built Forge (forge-gui-desktop/target/*-jar-with-dependencies.jar) and podsim (cargo build --profile quick, or --release). DIR of --work keeps
the results (forge.jsonl by card and scene, podsim.jsonl by entry and engine): a run that was stopped goes on where it was. The card text decides which
of the two is wrong, not Forge. What has been settled for Forge's side or for a free choice stands in tools/forge_check/known.json: {card: {"entry": fingerprint, scene: why}};
when the entry changes, it counts no longer.

"same" is said only of what was seen: each trigger, ability, static and effect is taken out of the entry in turn (podsim only), and where the results stay as they
were, that part is listed as never seen ("unseen"): nobody has checked it here. "forced": Forge has results where the player says no, or takes less, that podsim hasn't.

Scenes (Check.java and src/trial.rs play them from position.txt): cast; hand (an ability from the hand); use (one of its activated abilities); die; attack;
upkeep and theirs (the beginning of your turn and of an opponent's); ally (you cast Hill Giant), sorcery (Divination), gain (Angel's Mercy), land, allydies
and foedies (an artifact creature of yours, a creature of an opponent's); foe (an opponent casts a creature); saga (a Saga up to its third chapter); leaves (it is
cast and goes again); twice (its ability, and again in the same turn); late (its ability in an opponent's turn); wait (an opponent's turn goes by). "ally:X": you cast X; grave (used or cast from the graveyard); allysac (you sacrifice an artifact creature); after (cast in a turn in
which a creature died, a land came, you drew, gained life and cast spells).
All but the beginnings go on to the end of the turn. A card that asks for others of a kind gets some (`fitted`): a Goblin, a legendary creature, an Aura.
"bare": a position with nothing to aim at but players, for what has a target.
Not compared: which colours of mana were made or paid, the order of a library, choices of an opponent, and what is only seen with more turns or permanents.
"""
import argparse, collections, hashlib, json, os, pathlib, random, re, shutil, subprocess, sys, threading

HERE = pathlib.Path(__file__).resolve().parent
sys.path.insert(0, str(HERE.parent))
import forge_cards   # noqa: E402
from from_forge import Forge, Refuse, ROOT, by_hand   # noqa: E402


def made_by_hand():
    """({card: entry}, {token: entry}) of data/cards: what a person wrote, which the converter leaves alone."""
    cards, tokens = {}, {}
    for p in sorted((ROOT / "data/cards").glob("*.json")): d = json.loads(p.read_text(encoding="utf-8")); cards |= {n: e[-1] if isinstance(e, list) else e for n, e in d.get("cards", {}).items() if isinstance(e, (dict, list))}; tokens |= d.get("tokens", {})
    return cards, tokens

PROPS = ["Isamaru, Hound of Konda", "Hill Giant", "Divination", "Angel's Mercy", "Forest"]
KINDS = ("spell", "enter trigger", "other trigger", "activated ability", "static")


def digest(*x): return hashlib.sha1("\0".join(map(str, x)).encode()).hexdigest()[:12]


def scenes(s):
    """Which scenes say something about a card, by its script."""
    kind = re.search(r"^Types:(.*)$", s, re.M)[1].split(); front = s.split("\nALTERNATE")[0]; out = ["cast"]
    trig = re.findall(r"^T:(.*)$", front, re.M) + re.findall(r"^SVar:\w+:(Mode\$.*)$", front, re.M); mode = " ".join(re.findall(r"Mode\$ (\w+)", " ".join(trig))); key = " ".join(re.findall(r"^K:(.*)$", front, re.M))
    if re.search(r"Cycling|Channel|Transmute|Forecast|Reinforce|Suspend|Bloodrush|Foretell", key) or "ActivationZone$ Hand" in front: out.append("hand")
    if re.search(r"ValidTgts\$ (?!Player|Opponent|Any\b)", front): out.append("cast@bare")
    if re.search(r"ThisTurn|Morbid|Storm|Revolt|Spectacle|Surge|LifeYou|LifeOpp|YouDrew|Landfall|LastTurn", front) and "Land" not in kind: out.append("after")
    if re.search(r"Flashback|Escape|Unearth|Embalm|Eternalize|Encore|Scavenge|Retrace|Jump-start|Disturb|Aftermath|Harmonize|Mayhem", key) or "ActivationZone$ Graveyard" in front or re.search(r"MayPlay.*Graveyard|EffectZone\$ Graveyard", front): out.append("grave")
    if {"Instant", "Sorcery"} & set(kind): return out
    if "Saga" in kind: return out + ["saga"]
    if re.search(r"^A:AB\$", front, re.M) or re.search(r"Equip|Crew|Level up|Outlast|Reconfigure|Fortify|Saddle|Monstrosity|Adapt|Station|Class", key) or "Planeswalker" in kind:
        out.append("use"); acts = " ".join(re.findall(r"^A:AB\$(.*)$", front, re.M))
        if "ActivationLimit" in acts or "Planeswalker" in kind: out.append("twice")
        if re.search(r"^A:AB\$ (?!Mana)", front, re.M) and not "Planeswalker" in kind and re.search(r"SorcerySpeed|PlayerTurn|ActivationPhases|OpponentTurn", acts) or "Equip" in key: out.append("late")
        if re.search(r"^A:AB\$[^\n]*ValidTgts\$ (?!Player|Opponent|Any\b)", front, re.M): out.append("use@bare")
    wide = lambda w: any(re.search(w, t) and re.search(r"Valid(Cards?|Activating\w+)\$ (?!Card\.Self\b)", t) for t in trig); gone = [t for t in trig if re.search(r"ChangesZone(All)?\b", t) and "Origin$ Battlefield" in t]
    static = bool(re.search(r"^[SR]:", front, re.M))
    if re.search(r"UntilHostLeavesPlay|Duration\$ (UntilHost|AsLongAs)", front): out.append("leaves")
    if any("Phase$ End of Turn" in t for t in trig): out.append("wait")
    if any("Self" in t or "Attached" in t for t in gone) or re.search(r"Undying|Persist|Afterlife|Fabricate|Soulshift|Modular|Haunt|Champion", key) or "Exploited" in mode: out.append("die")
    if re.search(r"Attack|Damage|Phase", mode) or re.search(r"Annihilator|Exalted|Melee|Myriad|Mobilize|Battle cry|Renown|Mentor|Training|Dethrone|Toxic|Infect|Ingest|Afflict|Decayed", key) or static and re.search(r"attack", front): out.append("attack")
    if "Phase" in mode or re.search(r"UpKeep|Upkeep|Echo|Fading|Vanishing|Chapter|Suspend|Phasing", key) or re.search(r"Untap|Draw", " ".join(re.findall(r"^[SR]:(.*)$", front, re.M))): out += ["upkeep", "theirs"]
    if wide(r"Destination\$ Battlefield|SpellCast|ChangesZoneAll|TokenCreated|CounterAdded") or static: out.append("ally")
    if re.search(r"SpellCast|Drawn|SpellAbilityCast|SpellCastOrCopy", mode) or static: out.append("sorcery")
    if re.search(r"LifeGained|SpellCast|LifeLost", mode) or re.search(r"Event\$ GainLife", front): out.append("gain")
    if any("Battlefield" in t and re.search(r"Land|Permanent", t) for t in trig if "ChangesZone" in t) or "LandPlayed" in mode: out.append("land")
    if any(not re.search(r"ValidCards?\$ Card\.Self", t) for t in gone) or "Sacrificed" in mode: out += ["allydies", "foedies"] + ["allysac"] * ("Sacrificed" in mode)
    if wide(r"SpellCast|Destination\$ Battlefield") and re.search(r"Opp|Any|Player|Creature", front): out.append("foe")
    return out


FILTER = re.compile(r"\b(Valid(?:Cards?|Attackers?|Blocker|Tgts|Source|Target)?|Affected|IsPresent|PresentCards|ConditionPresent|ChangeType|ChangeValid|Type|SacValid|Choices|Defined|Search|DefinedCards?)\$ ([^|\n]+)|\b(?:Sac|tapXType|Return|Discard|ExileFromGrave|ExileFromHand|Exile)<[^/>]*/([^/>]+)|Count\$Valid(?:Graveyard|Hand)? ([^$/|\n]+)|K:(?:Enchant|Affinity|Champion|Offering|Equip:[^:\n]*):([^:\n]+)")
COLOUR = dict(White="W", Blue="U", Black="B", Red="R", Green="G")


class Pool:
    """Plain cards to stand beside the one that is looked at: creatures with nothing but keywords, and a few others."""
    def __init__(self, forge):
        lib = forge_cards.library()["cards"]; hand = by_hand(); self.kinds = forge.kinds
        self.cards = [(n, v[1], v[0], v[2], (v[6] or {}).get("kw", "")) for n, v in lib.items() if n not in hand and v[2] and v[6] != 0 and "Creature" in v[1] and not v[1].startswith("Legendary") and set(v[6] or {}) <= {"kw", "value"} and "Changeling" not in v[3] and "cant" not in str(v[6]) and "*" not in v[2] and not v[2].endswith("/0") and (not v[3] or not re.search(r"[.:]", re.sub(r"\([^)]*\)", "", v[3])))]
        self.cards.sort(key=lambda c: (self.mv(c[2]), c[0]))
        self.legend = min((n for n, v in lib.items() if n not in hand and v[6] is None and v[1].startswith("Legendary Creature") and n != "Isamaru, Hound of Konda"), key=lambda n: (lib[n][2] != "2/2", self.mv(lib[n][0]), n))
    @staticmethod
    def mv(cost): return sum(int(x) if x.isdigit() else 1 for x in re.findall(r"\{([^}]*)\}", cost) if x != "X")
    def find(self, alt):
        """A card for one alternative of a filter that the position hasn't any for; None if it has, or if there is nothing plain that fits."""
        head, *rest = re.split(r"[.+]", alt.strip()); words = [head, *rest]; need = []
        for w in words:
            if w in COLOUR: need.append(lambda c, w=w: COLOUR[w] in c[2])
            elif w == "Colorless": need.append(lambda c: not re.search("[WUBRG]", c[2]))
            elif w == "MultiColor": need.append(lambda c: len(set(re.findall("[WUBRG]", c[2]))) > 1)
            elif w == "Legendary": return self.legend
            elif w == "Historic": return "Bronze Sable"
            elif w in ("Plains", "Island", "Swamp", "Mountain", "Forest"): return w
            elif w in ("Aura", "enchanted"): return "Holy Strength"
            elif w in ("Equipment", "equipped"): return "Short Sword"
            elif w == "Enchantment": return "Glorious Anthem"
            elif w in self.kinds and w not in ("Human", "Soldier") and self.kinds[w] in ("CreatureTypes", "Creature"): need.append(lambda c, w=w: w in c[1].split("— ")[-1].split())
            elif w == "Human": need.append(lambda c: "Human" in c[1])
            elif (m := re.fullmatch(r"(cmc|power|toughness)(GE|GT|LE|LT|EQ)(\d+)", w)):
                k = {"cmc": lambda c: self.mv(c[2]), "power": lambda c: int(c[3].split("/")[0]), "toughness": lambda c: int(c[3].split("/")[1])}[m[1]]; n = int(m[3])
                need.append(lambda c, k=k, o=m[2], n=n: {"GE": k(c) >= n, "GT": k(c) > n, "LE": k(c) <= n, "LT": k(c) < n, "EQ": k(c) == n}[o])
            elif (m := re.fullmatch(r"with(out)?([A-Z][A-Za-z ]+)", w)): need.append(lambda c, m=m: (m[2].lower().replace(" ", "_") in c[4].split()) != bool(m[1]))
        if not need or head in ("Land", "Instant", "Sorcery", "Planeswalker", "Artifact"): return None
        return next((c[0] for c in self.cards if all(f(c) for f in need)), None)
    def fitted(self, s):
        """(lines for the position, scenes) that the card's own words ask for."""
        front = s.split("\nALTERNATE")[0]; lines, scenes = {}, []
        for l in front.split("\n"):
            if not re.match(r"[ATSRK]:|SVar:", l) or re.match(r"SVar:(AI|NeedsToPlay|BuffedBy|AntiBuff)", l): continue
            for m in FILTER.finditer(l):
                for alt in next(x for x in m.groups()[1:] if x).split(","):
                    if not (c := self.find(alt)): continue
                    zone = next((z for z in ("Graveyard", "Library", "Hand") if f"Origin$ {z}" in l and m[1] in ("ChangeType", "ValidTgts", "Defined") or f"Valid{z}" in m[0]), "Battlefield").lower()
                    if m[1] == "ChangeValid": zone = "library"
                    if c in ("Plains", "Island", "Swamp", "Mountain", "Forest", "Bronze Sable"):
                        # (those are there already)
                        if "Destination$ Battlefield" in l and "Mode$ ChangesZone" in l and c != "Bronze Sable": scenes.append(f"land:{c}")
                        if c == "Bronze Sable" and "Mode$ SpellCast" in l: scenes.append("ally:Bronze Sable")
                        if zone != "library" or c == "Bronze Sable": continue
                    seat = 1 if re.search(r"OppCtrl|OppOwn|YouDontCtrl|DefenderCtrl", alt) else 0
                    if "Mode$ SpellCast" in l: scenes.append(f"{'foe' if seat or 'ValidActivatingPlayer$ Opp' in l else 'ally'}:{c}"); continue
                    if "Destination$ Battlefield" in l and "Mode$ ChangesZone" in l: scenes.append(f"{'foe' if seat else 'ally'}:{c}")
                    if "Origin$ Battlefield" in l and "Mode$ ChangesZone" in l and not seat and c not in ("Holy Strength", "Short Sword", "Glorious Anthem"): scenes.append(f"allydies:{c}")
                    if zone == "library": lines[f"{seat}|library|{c}|top"] = 1; continue
                    if c == "Holy Strength" and zone == "battlefield": lines[f"{seat}|{zone}|{c}|on"] = 1; continue
                    if c == "Short Sword" and zone == "battlefield": lines[f"{seat}|{zone}|{c}|on"] = 1; continue
                    lines[f"{seat}|{zone}|{c}" + ("|raid" if zone == "battlefield" and not seat and c not in ("Glorious Anthem",) else "")] = 1
        return list(lines)[:3], list(dict.fromkeys(scenes))[:2]


def parts_of(e):
    """An entry with one of its parts taken out at a time: [(which, the entry)]. Mana, costs and hints aren't among them: their results aren't compared."""
    out = []
    for k, v in e.items():
        if k in ("trig", "act", "stat", "chapters", "spell", "lend", "damage", "evade") and isinstance(v, list) and (len(v) > 1 or k != "spell"):
            for i in range(len(v)): out.append((f"{k}[{i}]", {**e, k: v[:i] + v[i + 1:]} if len(v) > 1 else {x: y for x, y in e.items() if x != k}))
        elif k in ("counters", "tapped", "flashback", "kicker", "cycle", "cycle_do", "protect", "growth", "token_times", "turned_up", "buries", "charges", "crew"): out.append((k, {x: y for x, y in e.items() if x != k}))
    return [(k, x) for k, x in out if not (k == "act[0]" and "loyalty" in e and False)]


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
        self.forge, self.most, self.many = forge_cards.half(a), a.most, a.jobs
        self.lib = json.loads(pathlib.Path(a.entries).read_text(encoding="utf-8")) if a.entries else None
        self.deck, self.entry, self.facts, self.no, self.jobs, self.with_ = {}, {}, {}, {}, [], {}
        self.own, self.own_tokens = made_by_hand(); self.oracle = json.loads((ROOT / "data/oracle.json").read_text(encoding="utf-8"))
        self.fit = not a.plain; self.pool = Pool(self.forge) if self.fit else None; self.wrong = forge_cards.refused()
        self.exe = max((p for p in (ROOT / "target/release/podsim", ROOT / "target/quick/podsim") if p.exists()), key=lambda p: p.stat().st_mtime, default=None) if not a.podsim else pathlib.Path(a.podsim)
        self.position = (HERE / "position.txt").read_text()
        # (each position for itself: a change of one asks nothing again about the other)
        cut = re.split(r"^= (\w+)$", "\n".join(l for l in self.position.splitlines() if not l.startswith("#")), flags=re.M); self.place = {"": cut[0].strip()} | {n: x.strip() for n, x in zip(cut[1::2], cut[2::2])}
        self.side = {"forge": re.search(r"VERSION = (\d+)", (HERE / "Check.java").read_text())[1], "uses": re.search(r"USES = (\d+)", (HERE / "Check.java").read_text())[1], "life": re.search(r"LIFE = (\d+)", (HERE / "Check.java").read_text())[1], "podsim": digest(self.exe and self.exe.stat().st_mtime_ns)}
        self.have = {k: {} for k in ("podsim", "forge")}
        for k in self.have:
            p = self.dir / f"{k}.jsonl"
            for l in p.open(encoding="utf-8") if p.exists() else ():
                try: r = json.loads(l)
                except ValueError: continue   # (the run was stopped while it wrote this line)
                self.have[k][r["key"]] = r
    def add(self, n):
        k = n.split(" // ")[0]; s = self.forge.script(n)
        if s is None: self.no[k] = "no script"; return
        if k in self.wrong and k not in self.own and not self.lib: self.no[k] = self.wrong[k]; return
        try:
            # (made by hand: the entry and the card's facts as the engine reads them)
            if not self.lib and k in self.own and k in self.oracle: e, o = {x: y for x, y in self.own[k].items() if x not in ("note", "play")}, dict(self.oracle[k])
            elif not self.lib: e, o = self.forge.convert(n)
            else:
                if not (v := self.lib["cards"].get(k)) or v[6] == 0: raise Refuse("not in the library")
                e, o = v[6] or {}, dict(cost=v[0], type=v[1], text=v[3], **(dict(zip(("power", "toughness"), v[2].split("/"))) if v[2] else {}))
        except Refuse as x: self.no[k] = str(x); return
        self.entry[k], self.facts[k] = e, o
        self.deck[k] = self.brings({k: e}, {k: o})
        worn = "Aura" in o["type"] or "Equipment" in o["type"]
        lines, more = self.pool.fitted(s) if self.fit else ([], [])
        have = {l.split("|")[2] for l in self.position.splitlines() if "|" in l}; extra = {x: self.props_of(x) for x in [*(l.split("|")[2] for l in lines), *(x.split(":")[1] for x in more)] if x not in have and x != k}
        if extra: self.deck[k] = self.brings({k: e} | {n: y for n, (y, _) in extra.items()}, {k: o} | {n: z for n, (_, z) in extra.items()})
        self.with_[k] = extra; lines = [l for l in lines if l.split("|")[2] != k]
        for x in [*scenes(s), *(x for x in more if not {"Instant", "Sorcery"} & set(o["type"].split()))]:
            x, _, at = x.partition("@"); base = x.split(":")[0]
            self.jobs.append((k, x, 1 if worn and (base not in ("cast", "hand", "use", "saga", "leaves", "after", "grave") or base == "use" and "Aura" in o["type"]) else 0, ";".join([at, *([] if at else lines)])))
    def props_of(self, n): return self.forge.convert(n)
    def brings(self, cards, facts):
        """A deck with these cards and the tokens they need."""
        tokens, every = {}, {**self.own_tokens, **self.forge.new, **(self.lib["tokens"] if self.lib else {})}
        def walk(x):
            if isinstance(x, dict): [walk(v) for v in x.values()]
            elif isinstance(x, list): [walk(v) for v in x]
            elif isinstance(x, str) and x in every and x not in tokens: tokens[x] = every[x]; walk(every[x])
        walk(list(cards.values()))
        return {"name": "x", "commander": "Isamaru, Hound of Konda", "tribe": "Soldier", "identity": "WUBRG", "cards": {n: 1 for n in cards} | {"Forest": 1}, "with": {"oracle": facts | self.props["oracle"], "tokens": tokens, "cards": {n: e for n, e in cards.items() if e} | self.props["cards"]}}
    def props_deck(self):
        names = dict.fromkeys(l.split("|")[2] for l in self.position.splitlines() if l and l[0] not in "#=" and l.split("|")[1] != "life" and "token:" not in l) | dict.fromkeys(PROPS)
        self.props = {"oracle": {}, "cards": {}}; hand = by_hand()
        for n in names:
            if n in hand: continue
            e, o = self.forge.convert(n); self.props["oracle"][n] = o
            if o["text"] and not o["type"].startswith("Basic "): self.props["cards"][n] = e
        d = self.brings({}, {}); d["cards"] = {n: 1 for n in names}
        return d
    def key(self, side, j): return digest(self.side[side] + (".life" + self.side["life"] if side == "forge" and re.search(r"Life\w*(Gained|Lost)|Lost\w*Life", self.forge.script(j[0]) or "" if j[0] else "") else "") + ("." + self.side["uses"] if side == "forge" and (j[1] in ("use", "twice", "late") or j[3].startswith("bare")) else ""), self.place[j[3].split(";")[0]], *j, *([json.dumps(self.deck[j[0]], sort_keys=True)] if side == "podsim" and j[0] else [self.forge.script(j[0]) if j[0] else ""]))
    def script(self, n): return self.forge.script(n)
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
                    try: p.stdin.write(f"{j[0]}\t{j[1]}\t{j[2]}\t{most}\t{j[3]}\n"); p.stdin.flush(); l = p.stdout.readline()
                    except BrokenPipeError: l = ""
                    clock.cancel()
                    r = json.loads(l) if l else {"card": j[0], "scene": j[1], "at": j[3], "n": 0, "none": 0, "full": False, "bad": {"it stops or runs on for ever": 1}, "out": {}}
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
    def unseen(self):
        """{card: [parts that no scene shows]}: podsim alone, each part of the entry taken out in turn, the same random choices."""
        path = self.dir / "parts.json"; have = json.loads(path.read_text()) if path.exists() else {}; per = collections.defaultdict(list)
        for j in self.jobs:
            if j[0]: per[j[0]].append(j)
        sign = lambda n: digest(self.side["podsim"], *map(str, per[n]), json.dumps(self.deck[n], sort_keys=True), *(self.place.values())); todo = {n: [(None, self.entry[n]), *parts_of(self.entry[n])] for n in per if sign(n) not in have}; got = collections.defaultdict(dict)
        f = self.dir / "parts_decks.json"; rounds = max(map(len, todo.values()), default=0)
        for r in range(rounds):
            some = [n for n in todo if r < len(todo[n])]
            for k in range(0, len(some), 40):
                l = some[k:k + 40]; decks = {n: self.brings({n: todo[n][r][1]} | {x: y for x, (y, _) in self.with_[n].items()}, {n: self.facts[n]} | {x: z for x, (_, z) in self.with_[n].items()}) for n in l}
                f.write_text(json.dumps({"props": self.base, "cards": decks}, ensure_ascii=False), encoding="utf-8"); jobs = [j for n in l for j in per[n]]
                p = subprocess.run(["nice", str(self.exe), "trial", str(f), "--position", str(HERE / "position.txt")], input="".join(f"{j[0]}\t{j[1]}\t{j[2]}\t1500\t{j[3]}\n" for j in jobs), capture_output=True, text=True, cwd=ROOT)
                for j, x in zip(jobs, p.stdout.splitlines()): x = json.loads(x); got[j[0]].setdefault(r, {})[j[1:]] = (sorted(x["out"]), bool(x["none"]) and not x["out"])
        for n, l in todo.items():
            base = got[n].get(0, {})
            # (without the part it can't even be read: then it was needed)
            have[sign(n)] = [l[r][0] for r in range(1, len(l)) if (g := got[n].get(r)) and g == base]
        if todo: path.write_text(json.dumps(have))
        return {n: have[sign(n)] for n in per}
    def verdict(self, j):
        p, f = (self.have[s].get(self.key(s, j)) for s in ("podsim", "forge"))
        # (an Aura for something else than a bear: Forge doesn't let it stay)
        if p and f and j[2] and p["out"] and not f["out"] and not f["bad"]: return "none", []
        return p and f and compare(tidy(p), tidy(f), bool(j[0] and re.search(r"Origin\$ Library", self.forge.script(j[0]) or "")))
    def halves(self, res):
        """Forge's folder with the scripts of the partial cards as they are without the missing lines, so that both play the same card."""
        real = (self.forge.root / "forge-gui/res").resolve(); (res / "cardsfolder").mkdir(parents=True, exist_ok=True)
        for p in real.iterdir():
            if p.name != "cardsfolder" and not (res / p.name).exists(): (res / p.name).symlink_to(p)
        for p in (real / "cardsfolder").iterdir():
            if not (res / "cardsfolder" / p.name).exists(): shutil.copytree(p, res / "cardsfolder" / p.name) if p.is_dir() else shutil.copy(p, res / "cardsfolder" / p.name)
        for n in self.entry: s = self.forge.slug(n); (res / "cardsfolder" / s[:1] / f"{s}.txt").write_text(self.forge.script(n), encoding="utf-8")
    def forge_side(self, jobs=None):
        jobs = list(jobs) if jobs else self.need("forge")
        if not jobs: return
        jar = next((self.forge.root / "forge-gui-desktop/target").glob("*-jar-with-dependencies.jar"), None)
        if not jar: sys.exit("build Forge first (forge-gui-desktop, with dependencies)")
        # (a home and a working directory of its own: nothing is written into the checkout)
        out = self.dir / "java"; (out / "run").mkdir(parents=True, exist_ok=True); (out / "home").mkdir(exist_ok=True); res = out / "run/res"
        if not res.exists() and not getattr(self.forge, "short", None): res.symlink_to((self.forge.root / "forge-gui/res").resolve())
        elif getattr(self.forge, "short", None) is not None: self.halves(res)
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
    # (what is paid at the beginning of a turn: which land did it, and what is left in the pool until the main phase, isn't compared; podsim empties it later)
    if r["scene"] in ("upkeep", "theirs"): paid = lambda k: re.sub(r"\bmana \d+", "mana 0", " || ".join(re.sub(r"\b(Plains|Island|Swamp|Mountain|Forest|Sol Ring) T(?=;| \||$)", r"\1", q) if j == 0 else q for j, q in enumerate(k.split(" || "))))
    r["out"] = {re.sub(r" // [^,;|\n]*?(?= \||[,;\n]|$)", "", paid(k)): v for k, v in r["out"].items()}; return r


def compare(p, f, searches=False):
    """(verdict, [lines]): same, forced (you can't say no), none (neither could do anything), bad (one of them failed), differs, thin (too many results to have seen them all, but no part of one that the other side hasn't)."""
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
    # (where only you said no, or took less: podsim has to know such a result, too)
    no = {k for k, v in f["out"].items() if len(v) > 2 and v[2] and not v[1]} - P
    # (a search that finds nothing though there is something: allowed, and nobody misses it)
    if searches: left = lambda x: int(re.search(r"library (\d+)", x.split(" || ")[0])[1]) if "library " in x.split(" || ")[0] else 0; no = {x for x in no if left(x) <= min(map(left, P), default=0)}
    refused = sure(no, P, p) if not more and not less else set()
    if had and not more and not less and not refused: return "thin", []
    if refused: return "forced", [f"only Forge, where you say no or take less ({len(refused)}): {differ(x, P)}" for x in sorted(refused, key=lambda x: -f["out"][x][2])[:3]]
    for x in sorted(more, key=lambda x: -p["out"][x])[:4]: lines.append(f"only podsim ({len(more)} of {len(P)}): {differ(x, F)}")
    for x in sorted(less, key=lambda x: -f["out"][x][1])[:4]: lines.append(f"only Forge ({len(less)} of {len(free)}): {differ(x, P)}")
    return ("differs" if lines else "same"), lines


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cards", nargs="*"); ap.add_argument("--forge", default=os.environ.get("FORGE", "")); ap.add_argument("--work", required=True); ap.add_argument("--names"); ap.add_argument("--by-hand"); ap.add_argument("--sample", type=int); ap.add_argument("--podsim"); ap.add_argument("--entries"); ap.add_argument("--jobs", type=int, default=1); ap.add_argument("--deep", action="store_true"); ap.add_argument("--only", choices=("podsim", "forge"))
    ap.add_argument("--seed", type=int, default=1); ap.add_argument("--most", type=int, default=50); ap.add_argument("--redo", choices=("podsim", "forge")); ap.add_argument("--show", action="store_true"); ap.add_argument("--report", action="store_true"); ap.add_argument("--json"); ap.add_argument("--plain", action="store_true", help="nothing added to the position"); ap.add_argument("--each", type=int, default=10); ap.add_argument("--cover", type=int, metavar="N", help="of all converted cards N for every effect, selector, event, key and word"); ap.add_argument("--fast", action="store_true", help="doesn't look for parts that were never seen"); ap.add_argument("--accept", metavar="WHY", help="settles what differs now, with this reason, for these cards and scenes"); ap.add_argument("--scene"); forge_cards.options(ap)
    a = ap.parse_args()
    w = Work(a); w.base = w.props_deck()
    names = list(a.cards) + [n for f in (a.names, a.by_hand) if f for n in pathlib.Path(f).read_text(encoding="utf-8").split("\n")]
    if a.partial: r = random.Random(a.seed); names += r.sample(forge_cards.parts(), a.sample) if a.sample else []
    elif a.cover: names += fresh(w.forge, "", a.cover, a.sample or 0, a.seed)
    elif a.new is not None: names += fresh(w.forge, a.new, a.each, a.sample or 0, a.seed)
    elif a.sample: names += sample(w.forge, a.sample, a.seed)
    # (the position without any card: both have to agree on that first)
    if not a.cards: w.jobs += [("", x, 0, "") for x in ("attack", "upkeep", "theirs", "ally", "sorcery", "gain", "land", "allydies", "foedies", "foe", "wait")]
    w.deck[""] = w.base
    for n in dict.fromkeys(x for x in names if x): w.add(n)
    if a.redo: w.have[a.redo] = {}
    if not a.report:
        w.run(a.only)
        # what only podsim had: Forge once more, thoroughly, before it counts
        w.again = [j for j in w.jobs if (v := w.verdict(j)) and (v[0] == "thin" or v[0] in ("differs", "forced")) and w.have["forge"][w.key("forge", j)]["n"] < 200]
        if w.again and a.deep and a.only != "podsim": print(f"  {len(w.again)} scenes once more", file=sys.stderr); w.most = 400; w.forge_side(w.again)
    known = json.loads((HERE / "known.json").read_text(encoding="utf-8")) if (HERE / "known.json").exists() else {}
    count, cards, told = collections.Counter(), collections.defaultdict(set), {}
    for j in w.jobs:
        p, f = (w.have[s].get(w.key(s, j)) for s in ("podsim", "forge"))
        if not p or not f: count["not yet"] += 1; continue
        v, l = w.verdict(j)
        if v in ("differs", "forced") and a.accept and (not a.scene or a.scene == j[1]): known.setdefault(j[0], {}); known[j[0]] = {k: x for k, x in known[j[0]].items() if known[j[0]].get("entry") == forge_cards.print_of(w.entry.get(j[0]))} | {"entry": forge_cards.print_of(w.entry.get(j[0])), title(j): a.accept}
        if v in ("differs", "forced") and (k := known.get(j[0], {})) and k.get("entry") == forge_cards.print_of(w.entry[j[0]]) and (why := k.get(title(j))): v = "known: " + why.split(":")[0]
        count[v] += 1; cards[j[0]].add(v)
        if v in ("differs", "bad", "forced"): told.setdefault(j[0], []).append((title(j), v, l))
    if a.accept: (HERE / "known.json").write_text("{\n" + ",\n".join(f" {json.dumps(n, ensure_ascii=False)}: {json.dumps(v, ensure_ascii=False)}" for n, v in known.items()) + "\n}\n", encoding="utf-8")
    dark = {} if a.fast or a.entries else w.unseen()
    for n, l in told.items():
        print(f"# {n}")
        if a.show and n: print("   ", w.facts[n].get("power", ""), w.facts[n]["type"], "|", w.facts[n]["text"].replace("\n", " // ")); print("   ", json.dumps(w.entry[n], ensure_ascii=False))
        for s, v, x in l:
            print(f"  {s}{dict(bad=' (failed)', forced=' (forced)').get(v, '')}"); [print("     ", y[:700]) for y in x]
    if a.json: pathlib.Path(a.json).write_text(json.dumps(told, ensure_ascii=False, indent=1), encoding="utf-8")
    cards.pop("", None); of = {n: next((k for k in ("differs", "bad", "forced") if k in v), None) or next((k for k in sorted(v) if k.startswith("known")), None) or ("same" if "same" in v else "thin" if "thin" in v else "none") for n, v in cards.items()}
    # (nothing of it was ever seen: that isn't "the same")
    for n in of:
        if of[n] == "same" and dark.get(n): of[n] = "same, but some parts never seen" if len(dark[n]) < len(parts_of(w.entry[n])) else "nothing seen but the card itself"
    worst = collections.Counter(of.values())
    if a.show or a.new is not None:
        for n, l in sorted(dark.items()):
            if l and of.get(n) != "none": print(f"unseen: {n}: {', '.join(l)}")
    print(f"scenes: {dict(count)}\ncards: {len(cards)}: {dict(worst)}" + (f"; refused by the converter: {len(w.no)}" if w.no else ""))
    return bool(told)


def title(j): return j[1] + ("@bare" if j[3].startswith("bare") else "")


def words_of(e):
    """What an entry is made of: its keys, effects, events, the words of its filters, numbers and conditions."""
    out = set()
    def walk(x, k=""):
        if isinstance(x, dict):
            if isinstance(x.get("do"), str): out.update(f"{x['do']}.{y}" for y in x if y != "do"); out.add(f"do {x['do']}")
            else: out.update(f"{k}.{y}" for y in x)
            # (each kind of target or selector for each effect: one that the engine doesn't know there does nothing)
            if isinstance(x.get("do"), str) and isinstance(t := x.get("to", x.get("who")), str): out.add(f"{x['do']} to " + (t if re.fullmatch(r"[a-z_]+", t) else t.split()[0] if t.split()[0] in ("each", "defending") else "a target"))
            if isinstance(x.get("do"), str): out.update(f"{x['do']} {{{w}}}" for y in ("f", "to", "of") if isinstance(x.get(y), str) for b in re.findall(r"\{([^}]*)\}", x[y]) for w in re.findall(r"[a-z_.]{3,}#?|\bx\b", b.split("#")[0] + "#" * ("#" in b)))
            for y, v in x.items(): walk(v, y)
        elif isinstance(x, list): [walk(v, k) for v in x]
        elif isinstance(x, str) and k == "on": out.add(f"on {x}")
        elif isinstance(x, str) and k not in ("name", "note", "play", "do", "types", "sub"): out.update(f"{k} {w}" for w in re.findall(r"(?<![A-Za-z])[a-z_]{3,}#?|\bx\b", x))
    walk(e)
    return out


def fresh(forge, commit, each, more, seed):
    """New cards: up to `each` for every word that the library of the commit didn't know, the most played first, and some of the rest."""
    from forge_gaps import precons
    had = set().union(*(words_of(v[6]) for v in forge_cards.library(commit)["cards"].values() if v[6]), set()) if commit else set(); r = random.Random(seed); play = collections.Counter(x.split(" // ")[0] for _, l in precons(forge).values() for x in l)
    new = sorted(forge_cards.cards(forge, commit or None), key=lambda n: r.random() ** (1 / (1 + 3 * play[n])), reverse=True); count = collections.Counter(); out, rest = [], []
    for n in new:
        w = words_of(forge.convert(n)[0]) - had
        if any(count[x] < each for x in w): out.append(n); count.update(w)
        else: rest.append(n)
    print(f"{len(new)} new or changed since {commit}; {len(count)} new words, {len(out)} cards for them, {min(more, len(rest))} of the other {len(rest)}: {', '.join(f'{k} ({v})' for k, v in count.most_common(40))}", file=sys.stderr)
    return out + rest[:more]


def sample(forge, n, seed):
    """Converted cards, drawn by how many precons play them (and 1 for being a card), as many of each kind as there are."""
    from forge_gaps import precons
    hand, r = by_hand(), random.Random(seed); play = collections.Counter(x.split(" // ")[0] for _, l in precons(forge).values() for x in l)
    pool = {k: [] for k in KINDS}
    for c in forge_cards.cards(forge):
        if not (s := forge.script(c)): continue
        if (g := group(s)): pool[g].append((r.random() ** (1 / (1 + 3 * play[c])), c))
    out = []
    for k in KINDS: out += [c for _, c in sorted(pool[k], reverse=True)[:-(-n // len(KINDS))]]
    return out


if __name__ == "__main__": sys.exit(main())
