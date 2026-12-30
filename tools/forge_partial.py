#!/usr/bin/env python3
"""A card that lacks only one line or two works without them, and says so: for cards that tools/from_forge.py refuses, and for no others.

  python3 tools/forge_partial.py --forge DIR "Sword of Fire and Ice" ...    the entry and what is missing, or why the card stays refused
  python3 tools/forge_partial.py --forge DIR --list [--rank FILE] [--n 500] the partial cards, the most played first ({card: rank} from Scryfall's edhrec_rank)
  python3 tools/forge_partial.py --forge DIR --list --not                   those that lack no more than that and stay refused all the same, with the reason

`partial` leaves out the lines of a script that are refused by themselves (keyword, ability, trigger, static, replacement), and with each the whole
printed line it belongs to. The card stays refused if
  - what is missing is a price, a restriction or a drawback (`BAD`, `harm`): it would be better than the card;
  - it is what the card is played for (`main_line`), or another line depends on it (`tied`);
  - somebody has read it and said so: tools/partial.json. "no": {card: why it stays refused}, "yes": {card: why it is fine though the rules here say no},
    "lead": {card: why it is fine as a commander, too}, "read": the others that were read and that the rules get right.
The entry has the printed lines that are missing, word for word, under "missing". A partial card in the commander's seat counts as one that doesn't work, unless it is among "lead".
"""
import argparse, collections, json, os, pathlib, re, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import from_forge as X   # noqa: E402
from from_forge import KEYWORDS, P, Refuse   # noqa: E402

READ = json.loads((X.ROOT / "tools/partial.json").read_text(encoding="utf-8"))
MOST = 2   # printed lines that may be missing
ERRORS = (Refuse, TypeError, KeyError, ValueError, AttributeError, IndexError)
# keywords that only help their card, or are one more way to cast or use it: without them it is a little less
EXTRA = {"Protection", "Ward", "Bands with other", "Banding", "Landwalk", "Hexproof", "Cycling", "TypeCycling", "Flashback", "Jump-start", "Aftermath", "Embalm", "Eternalize", "Unearth", "Encore", "Escape", "Disturb", "Foretell", "Plot", "Madness", "Miracle", "Spectacle",
         "Surge", "Prowl", "Freerunning", "Blitz", "Dash", "Evoke", "Emerge", "Warp", "Overload", "Awaken", "Splice", "Buyback", "Retrace", "Conspire", "Casualty", "Bargain", "Replicate", "Entwine", "Cleave", "Improvise", "Assist", "Ninjutsu", "Commander ninjutsu", "Sneak", "Bestow",
         "Scavenge", "Reinforce", "Forecast", "Transfigure", "Transmute", "Outlast", "Recover", "Haunt", "Soulshift", "Bushido", "Flanking", "Rampage", "Provoke", "Frenzy", "Absorb", "Renown", "Training", "Mentor", "Riot", "Undying", "Persist", "Evolve", "Exploit", "Extort", "Exalted", "Boast", "Modular",
         "Morph", "Megamorph", "Disguise", "Mutate", "Suspend", "Phasing out", "Fortify", "More Than Meets the Eye", "Web-slinging", "Mayhem", "Harmonize", "Offspring", "Gift", "Impending", "Squad", "Adapt", "Hideaway", "Poisonous", "Toxic", "Ripple", "Gravestorm", "Storm", "Cascade", "Soulbond", "Myriad",
         "Afflict", "Afterlife", "Fabricate", "Ingest", "Skulk", "Horsemanship", "Intimidate", "Fear", "Support", "Offering", "Kicker", "Multikicker", "Delve", "Convoke", "Affinity", "Undaunted", "Prototype", "Partner", "Partner with", "Umbra armor", "Bloodthirst", "Sunburst", "Graft", "Amplify", "Living metal"}
# one more way to cast a spell: all that an instant or a sorcery may lack (copies that nobody pays for are its effect: storm and gravestorm aren't here)
CASTS = {"Cycling", "TypeCycling", "Flashback", "Jump-start", "Aftermath", "Foretell", "Plot", "Madness", "Miracle", "Spectacle", "Surge", "Prowl", "Freerunning", "Escape", "Overload", "Awaken", "Splice", "Buyback", "Retrace", "Kicker", "Multikicker", "Conspire", "Casualty", "Replicate", "Improvise", "Assist", "Convoke",
         "Delve", "Suspend", "Forecast", "Transmute", "Emerge", "Warp", "Mayhem", "Harmonize", "Sneak", "Web-slinging", "Affinity", "Undaunted", "Recover", "Reinforce", "Ripple", "Offering", "Bargain", "Gift", "Entwine"}
def long(s): return re.compile(re.sub(r"\n\s*", "", s), re.I)


# words of a price, a restriction or a drawback, in what is printed (reminders left out, the card's name as ~)
BAD = long(r"""\benters? (the battlefield )?(tapped|with [^.]*\b(stun|time|fade|age|-\d/-\d)\b)|\bas an additional cost|\bcast (this spell|thiscard) only|\bspend (only|this mana only)|\bcosts? (\{?\w\}?|\w+) more|\bonly (if|during|once|as|by|to|when|any|one|a|two|three)\b|\bunless\b
    |\bcan't (attack|block|be (cast|enchanted|equipped|regenerated|the target|tapped|untapped|activated|sacrificed|put|copied|turned)|cast|play|gain|draw|win|activate|have|untap|pay|crew|transform|search)|\bdo(es)?n't (untap|cause|get|have|deal)|\bskip\b|\binstead\b|\bif you do(n't| not)\b|\bwhen you control no|\b(isn't|aren't|is not|not) (a |an )?creatures?\b|\bloses? (its|all) abilities|\bdon't\b
    |\b(sacrifice|exile|destroy|return|tap|discard|remove|shuffle|counter) (thiscard|it|this|itself|him|her|them)\b|\byou (lose|sacrifice|discard|mill|exile|skip|don't|get [^.]*(poison|rad))|\bto (you|yourself|its controller|thiscard|each (creature|player|permanent)|itself)\b(?! deals)
    |\b(each|an|that|target|any|chosen|defending|another) (player|opponent)s?( may| each)? (may )?(draws?|gains?|creates?|searches|untaps?|puts?|casts?|plays?|chooses?|returns?|adds?|takes?|copy|copies)|\b(gains?|gain) control of thiscard|\bloses? (the game|\w+ life|life|all|control)\b|\bmust\b|\beach (combat|turn) if able|\bif able\b|\bany (player|opponent) may|\bforce
    |\bat the beginning of [^,]*,? ?(sacrifice|thiscard deals|you lose|discard|exile|return|tap|remove|put an? [^.]*counter on thiscard)|\bpay\b|\bplayers can't|\ball (creatures|permanents|lands|artifacts|players)\b|\beach (creature|player|land|permanent|other creature)\b(?! you)|\brandom\b|\bcoin\b|\ba player\b|\bplayers\b|\b(thiscard|it) gets -|\byou can't|\benters? [^.]*under\b|\bstill lands|\byour life total (becomes|is)\b|\b(destroy|exile|sacrifice|tap) (that|enchanted|equipped)\b|\bcan block only\b|\bsuspect it\b|\botherwise\b|\bremove an? [^.]*counter from (thiscard|it)\b|\b(cumulative upkeep|echo|fading|vanishing|strive)\b|\bcosts? [^.]* more to cast\b|\bsacrifice (that|a|an|all|two|three|any|half)\b|\bante\b|\bown(s|er)?\b[^.]*\bopponent""")
# (what is printed there, and isn't bad for its player)
FINE = [re.compile(x, re.I) for x in (r"(each|target|that|an|defending) opponents? (loses|discards|sacrifices|mills|can't|exiles|skips|gets)[^.]*", r"\bactivate (this ability )?(only )?(as a sorcery|only as a sorcery|only once each turn|only during your turn|no more than \w+ each turn)\b", r"this ability triggers only once each turn", r"do this only once each turn",
         r"you may pay [^.]*\. (if|when) you do", r"you may (sacrifice|discard|exile|tap|return|remove|reveal|mill|cast|play)[^.]*\. (if|when) you do", r"can't be (blocked|countered|the target of [^.]*opponents? control|regenerated|prevented)[^.]*", r"without paying (its|their) mana costs?", r"(it|they|that creature|those creatures) can't be regenerated",
         r"(your opponents|creatures your opponents control|each opponent) can't[^.]*", r"rather than pay [^.]*mana cost", r"if you do,")]
# what a card is played for, more often than not: such a line is never a small one
GREAT = long(r"""without paying|\b(twice|double|triple)\b|\bcosts? (\{?\w\}?|\w+)( and [^.]*)? less|\byou may (cast|play|look at)\b|extra turn|additional (combat|land|time)|\bwin the game|onto the battlefield|search your library|\bdraw (two|three|four|five|six|seven|x|that many|cards)|\bdraws? a card|\bgain control|\bcop(y|ies)\b|\badd (\{|one|two|three|x|that|an additional)|for each
    |\bdestroy (all|each)|\bexile (all|each)|\bcreate (a|x|two|three|four|that many)|^whenever you cast|have (all|the) activated|\btriggers? an additional|spells? you cast|\bas though\b|each player's hand|counters? on each|\bflash\b|activated abilities|damage divided|\btext box|\bchoose (one|two|any)\b|\bin addition to (its|their) other types|\bin your (graveyard|hand) (has|have)\b|\bstill a land\b|\byou control enchanted|\b(is|are) goaded\b""")


# another price for a spell ("If you control a commander, you may cast this spell without paying its mana cost.")
FREE = re.compile(r"^(If [^.]*, )?you may (cast this spell without paying its mana cost|[^.]* rather than pay this spell's mana cost)\.$", re.I)


def word(x):
    """Is this a keyword, with what belongs to it ("protection from red", "swampcycling {2}")?"""
    x = re.sub(r"( from | \{| \d|—).*", "", x.strip()); return x[:1].upper() + x[1:] in EXTRA or x.lower().replace(" ", "_") in KEYWORDS or bool(re.search(r"(cycling|walk)$", x))


def words(s): return set(re.findall(r"[a-z0-9+/{}]+", re.sub(r"\([^)]*\)", "", s.lower())))
def bare(s): return re.sub(r"\s*\([^)]*\)", "", s).strip()


class Script:
    """A script of one face: its lines, and to which printed lines they belong."""
    def __init__(self, name, text):
        self.name, self.text, self.lines = name, text, text.split("\n")
        self.oracle = []
        # (the modes of an ability belong to its line, and what a level or a station brings to that)
        for p in next((l[7:] for l in self.lines if l.startswith("Oracle:")), "").split("\\n"):
            if re.match(r"•|\d+([—–-]\d+)? \|", p) and self.oracle: self.oracle[-1] += "\n" + p
            else: self.oracle.append(p)
        self.svars = {n: v for n, v in (l[5:].split(":", 1) for l in self.lines if l.startswith("SVar:") and ":" in l[5:])}
        self.tops = [l for l in self.lines if re.match("[KATSR]:", l)]
        self.types = next((l[6:] for l in self.lines if l.startswith("Types:")), "").split()
    def tilde(self, s):
        for n in (self.name, self.name.split(",")[0], *([self.name.split(" ")[0]] if "Legendary" in self.types else [])): s = re.sub(rf"\b{re.escape(n)}(?!\w)", "thiscard", s)
        return re.sub(r"\b[Tt]his (creature|artifact|enchantment|land|permanent|Equipment|Aura|Vehicle|card|Saga|spell|token)\b(?! (can be cast|costs))", "thiscard", s.replace("CARDNAME", "thiscard").replace("NICKNAME", "thiscard"))
    def place(self, l):
        """(number of the printed line, the item of it or None) of a line of the script; None if it isn't to be found."""
        k, body = l[0], l[2:]
        if k == "K":
            w, *a = body.split(":")
            said = {"TypeCycling": "cycling", "Landwalk": "walk", "etbCounter": "enters with", "ETBReplacement": "as ", "Enchant": "enchant"}.get(w, w.lower())
            if w == "TypeCycling" and a: said = a[0].lower() + "cycling"
            for i, p in enumerate(self.oracle):
                items = [x.strip() for x in re.split(r"[,;]", bare(p))]
                hits = [x for x in items if x.lower().startswith(said) or w == "Landwalk" and said in x.lower()]
                if w == "Protection" and a: hits = [x for x in hits if words(a[-1]) & words(x) or len(hits) == 1]
                if hits: return i, hits[0] if w not in ("etbCounter", "ETBReplacement") and len(items) > 1 and all(map(word, items)) else None
            if w == "ETBReplacement" and len(a) > 1 and (d := re.search(r"SpellDescription\$ ([^|]*)", self.svars.get(a[1], ""))): return self.nearest(d[1])
            if w == "ETBReplacement": said = "enters"
            if w in ("etbCounter", "ETBReplacement"): return next(((i, None) for i, p in enumerate(self.oracle) if said in p.lower()), None)
            return None
        try: p = P(body)
        except Refuse: return None
        d = p.get({"T": "TriggerDescription", "R": "Description", "S": "Description", "A": "SpellDescription"}[k]) or p.get("Description") or ""
        return self.nearest(d) if d else None
    def nearest(self, d):
        """The printed line that a description means."""
        want = words(self.tilde(d).replace("{", " {")); best = (0, None)
        for i, o in enumerate(self.oracle):
            have = words(self.tilde(o).replace("{", " {")); s = len(want & have) / max(1, len(want)) + len(want & have) / max(1, len(want | have))
            if s > best[0]: best = (s, i)
        return (best[1], None) if best[0] >= 1.0 else None
    def reach(self, lines):
        """The words of these lines and of all that they use."""
        out, todo, seen = [], list(lines), set()
        while todo:
            x = todo.pop(); out.append(x)
            # (a number may hang on a word: "powerLTX")
            for n in set(self.svars) - seen:
                if re.search(rf"(?<![A-Za-z0-9_]){re.escape(n)}\b|(?:[LG][TE]|EQ|NE){re.escape(n)}\b", x): seen.add(n); todo.append(self.svars[n])
        return "\n".join(out), seen


def guarded():
    """The converter with the most to say, which notes the lines it refuses and goes on."""
    d = {}
    for n in ("keyword", "ability", "trigger", "static", "replacement"):
        def f(self, x, *a, _old=getattr(X.General, n), _k=n[0].upper(), **k):
            if a or k or self.inside: return _old(self, x, *a, **k)
            self.inside = True
            try: return _old(self, x)
            except ERRORS as e: self.lib.failed.append((_k + ":" + (x if isinstance(x, str) else x.line), e))
            finally: self.inside = False
        d[n] = f
    return type("Guarded", (X.General,), d | {"inside": False})


GUARDED = guarded()


def failing(forge, s, text):
    """The top lines of a script that are refused by themselves."""
    before, forge.failed, forge.cls = dict(forge.new), [], GUARDED
    try: forge.make(text).convert()
    except ERRORS: pass
    finally: forge.new, forge.cls = before, None
    return forge.failed


def lighter(forge, s, l):
    """A static that gives several things, one of which is refused ("gets +2/+2 and has protection from red"): (the line without that, the words that go), or None."""
    m = re.search(r"(?<=AddKeyword\$ )[^|]+", l)
    if l[0] != "S" or not m: return None
    ks, ok = [k.strip() for k in m[0].split(" & ")], []
    works = lambda new: new not in [x for x, _ in failing(forge, s, s.text.replace(l, new))]
    at = lambda ks: l[:m.start()] + " & ".join(ks) + (" " if m.end() < len(l) else "") + l[m.end():] if ks else l[:m.start()].rsplit("|", 1)[0].rstrip() + " " + l[m.end():]
    for k in ks:
        if works(at([k])): ok.append(k)
    if ok == ks or not (ok or "AddPower$" in l or "AddToughness$" in l or "SetPower$" in l): return None
    new = at(ok); w = s.place(l)
    if not works(new) or w is None: return None
    out = []
    for k in ks:
        if k in ok: continue
        n = k.split(":")[0]; n = re.sub(r" from .*", "", n).lower()
        if n not in ("protection", "ward", "hexproof", "landwalk"): return None
        n = r"(?:(?:nonbasic|artifact|legendary|snow|desert|artifact) )?\w*walk" if n == "landwalk" else rf"\w*{n}"
        x = re.search(rf"{n}\b(?:(?! and gets| and has| and gains|, and (?!from|white|blue|black|red|green))[^.\"])*", bare(s.oracle[w[0]]), re.I)
        if not x: return None
        # (up to the next of the keywords that stay)
        t = re.split(r"(?:,| and)? (?:and )?(?=" + "|".join(re.escape(y.split(":")[0].lower()) for y in ok if y.split(":")[0].lower() != n) + r"\b)", x[0], flags=re.I)[0] if ok and any(y.split(":")[0].lower() != n for y in ok) else x[0]
        out.append(t.strip()[0].upper() + t.strip()[1:])
    return new, list(dict.fromkeys(out))


WRITES = re.compile(r"\b(Remember\w*|Imprint\w*|StoreSVar|ChooseCard|ChooseType|ChooseColor|ChoosePlayer|ChooseNumber|NameCard|ChooseDirection|GenericChoice|ExileWithCounters|Duration|Note\w*|ForgetOther\w*)\$")
READS = re.compile(r"\b(Remembered\w*|Imprinted\w*|IsRemembered|IsImprinted|Chosen\w*|NamedCard|ExiledWith\w*|Noted\w*)\b|\.(ChosenType|ChosenColor|NamedCard)\b")
MARKS = re.compile(r"CounterType\$ (\w+)|(?:SubCounter|AddCounter|RemoveAnyCounter)<[^/>]*/(\w+)|CardCounters\.(\w+)|counters_\w+?_(\w+)|etbCounter:(\w+)")


def tied(s, out, kept):
    """Why what is kept can't do without what is left out, or ""."""
    a, va = s.reach(out); b, vb = s.reach(kept)
    kinds = lambda x: {next(g for g in m if g) for m in MARKS.findall(x)} - {"P1P1"}
    if (k := kinds(a) & kinds(b)): return f"counters: {sorted(k)[0]}"
    was, now = " ".join(s.oracle[i] for i in {s.place(l)[0] for l in out}), "\n".join(p for i, p in enumerate(s.oracle) if i not in {s.place(l)[0] for l in out})
    if re.search(r"\+1/\+1 counter|\b(increment|riot|training|evolve|outlast|mentor|renown|adapt)\b", was, re.I) and re.search(r"counters? (are|is|would be) put|remove (a|one|two|three|x|any number of|all) [^.]*\+1/\+1 counter|counters? (on (it|them)|from)\b(?!.*enters)|(with|has|have|had) (a|one|two|three|four|five|\w+ or more) (\+1/\+1 )?counters?|move ", now, re.I) and not re.search(r"\bputs? [^.]*\+1/\+1 counter|enters? with [^.]*\+1/\+1 counter|\bcounters equal", now, re.I): return "+1/+1 counters that nothing else brings"
    puts = {k for k in re.findall(r"\bputs? [^.]*?\b(\w+) counters? on", was, re.I)} - {"1", "that", "many", "those", "additional", "more", "the"}
    if any(re.search(rf"\b{k} counter", now, re.I) and not re.search(rf"\bputs? [^.]*\b{k} counter|enters? with [^.]*\b{k} counter", now, re.I) for k in puts): return "counters that nothing else brings"
    if re.search(r"with [^.]*\bcounters?\b|puts? [^.]*\bcounters?\b", was, re.I) and re.search(r"remove \w+ counters from among", now, re.I): return "counters that hardly anything else brings"
    if re.search(r"\bputs? [^.]*\bcounters? on (it|thiscard)\b", s.tilde(was), re.I) and re.search(r"\bcounters on thiscard", s.tilde(now), re.I) and not re.search(r"\bputs? [^.]*\bcounters? on (it|thiscard)\b|enters? with", s.tilde(now), re.I): return "counters that nothing else brings"
    if re.search(r"equipped creature", now, re.I) and "Equipment" not in s.types: return "what it is attached to"
    if re.search(r"^PT:0/", s.text, re.M) and re.search(r"\+\w+/[+-]", was) and re.search(r"thiscard deals [^.]*damage", s.tilde(now), re.I) and not re.search(r"\+\w+/[+-]|\+1/\+1", now): return "without power it deals no damage"
    if "{E}" in was and "{E}" in now: return "energy"
    if re.search(r"the Ring tempts you", was) and re.search(r"[Ww]henever the Ring tempts you", now) and not re.search(r"(?<!henever )the Ring tempts you", now): return "the Ring that nothing else brings"
    if re.search(r"\b(morph|megamorph|disguise|manifest|cloak|face.down)\b", was, re.I) and re.search(r"face.(up|down)\b", now, re.I): return "face down"
    if WRITES.search(a) and READS.search(b) or READS.search(a) and WRITES.search(b): return "what one of them remembers"
    if (v := [n for n in va & vb if not re.match(r"(Count\$|Number\$|\d)", s.svars[n])]): return f"a shared part: {sorted(v)[0]}"
    lost = " ".join(s.oracle[i] for i in {s.place(l)[0] for l in out}); rest = "\n".join(p for i, p in enumerate(s.oracle) if i not in {s.place(l)[0] for l in out})
    # (a number that is chosen or paid for in the other line)
    if re.search(r"\b(exiled with|the exiled cards?|the chosen|the noted|the named|last chosen|exiled this way|was kicked|were kicked|was cast for|(evoke|dash|blitz|prowl|surge|spectacle|escape|madness|bargain|gift|entwine|overload|mutate)\w*( cost)? was paid|was bargained|gift was promised|if it was|escaped|was unearthed|was foretold|times it was kicked)\b", rest, re.I) and re.search(r"\b(exile|choose|note|name|kicker|multikicker|evoke|dash|blitz|prowl|surge|spectacle|escape|madness|bargain|gift|mutate|unearth|foretell)\b", lost, re.I): return "what is said of it elsewhere"
    if re.search(r"\b(exiled with|the chosen|the noted|the named|last chosen)\b", lost, re.I) and re.search(r"\b(exile|choose|note|name)\b", rest, re.I): return "what is said of it elsewhere"
    return ""


def harm(line):
    """The words in a printed line (its name as "thiscard") that make it a price, a restriction or a drawback, or ""."""
    s = bare(line)
    for f in FINE: s = f.sub("", s)
    # an ability with a cost is never used against one's will: only what it does for others counts
    if (m := re.match(r"([^:\"]{1,120}): (.*)$", s, re.S)) and re.search(r"\{|[Ss]acrifice|[Dd]iscard|[Tt]ap |[Pp]ay|[Rr]emove|[Ee]xile|[Rr]eturn|^[+−-]?\w+$", m[1]):
        m = re.search(r"\bany (player|opponent) may|only any\b", m[2], re.I); return m[0] if m else ""
    m = BAD.search(s); return m[0].strip() if m else ""


def keyword(l): return re.sub(r" from .*", "", l[2:].split(":")[0]) if l[0] == "K" and not l.startswith(("K:etbCounter", "K:ETBReplacement", "K:Chapter")) else ""
def simple(p): return all(re.match(r"((this spell|thiscard) can't be countered|during your turn, thiscard has \w+$|partner with|choose a background|protection|ward|bands|cycling|[a-z]+cycling|equip|enchant|crew|toxic|[a-z]+walk|hexproof|flying|reach|haste|vigilance|trample|deathtouch|lifelink|first strike|double strike|menace|indestructible|flash|defender|shroud|fear|intimidate|shadow|prowess|devoid|changeling|partner|banding|horsemanship|infect|wither|skulk|flanking|convoke|delve|improvise)\b", x.strip(), re.I) for x in re.split(r"[,;]", bare(p)))


def main_line(s, out, gone):
    """Why the card is played for what is left out, or "". `gone`: numbers of the printed lines."""
    left = [s.tilde(p) for i, p in enumerate(s.oracle) if i not in gone and p]
    # (what is only a burden isn't what it is played for)
    real = [p for p in left if not simple(p) and not harm(p) and not re.match(r"\(|[^.]*\benters tapped|(as|when) thiscard enters, (you may pay|sacrifice)|LEVEL|STATION|\d+/\d+$", p, re.I)]
    lost = [s.tilde(s.oracle[i]) for i in gone if not all(keyword(l) for l in out if s.place(l)[0] == i) and not (s.oracle[i].startswith("Enchanted creature") and "Aura" not in s.types)]
    if {"Instant", "Sorcery"} & set(s.types): return "" if all(keyword(l) in CASTS or FREE.search(s.oracle[s.place(l)[0]]) for l in out) else "a spell without a part of its effect"
    if "Land" in s.types:
        hues = {c for p in left for m in re.findall(r"\bAdd ([^.]*)", p) for c in ("WU" if "any" in m else re.findall(r"\{([WUBRG])", m))}
        more = [p for p in real if not re.match(r"[^:]*\{T\}[^:]*: Add ", p)]
        return "" if len(hues) > 1 or more and len(lost) <= len(more) and not any("Add " in p for p in lost) else "a land for what it does besides mana"
    if not lost: return "" if left else "nothing else is there"
    if not real: return "nothing but keywords is left"
    if re.search(r"^PT:[^/]*/0$", s.text, re.M) and any("counter" in p for p in lost): return "it has no toughness without the counters"
    if "Planeswalker" in s.types: return "" if len(lost) == 1 and re.match(r"\[?[−-]", lost[0]) and lost[0] == s.tilde([p for p in s.oracle if p][-1]) and len(real) > 1 else "a part of a planeswalker"
    if (m := next((m for p in lost if (m := GREAT.search(bare(p)))), None)): return f"it says “{m[0]}”"
    if len(lost) > len(real) or sum(len(bare(p)) for p in lost) > 3 * sum(len(bare(p)) for p in real): return "the larger part of its text"
    return ""


def partial(forge, name, text, read=READ, without=()):
    """(entry, facts) of a card without the lines that are refused; raises Refuse. `without`: these lines are left out though they work (tools/partial_cost.py)."""
    if "\nALTERNATE" in text: raise Refuse("partial", "two faces")
    s = Script(name, text); out = []; less = []
    for l, _ in () if without else failing(forge, s, text):
        if (x := lighter(forge, s, l)): less += [w for w in x[1] if w not in less]; text = text.replace(l, x[0])
    out = list(without); whole_facts = forge.make(s.text).facts(); s = Script(name, text)
    for _ in range(3):
        cut = "\n".join(l for l in s.lines if l not in out)
        new = [l for l, _ in failing(forge, s, cut) if l in s.lines and l not in out]
        if not new: break
        out += new
    if not out and not less: raise Refuse("partial", "not a line of its own")
    if len(out) > 2 * MOST: raise Refuse("partial", "too many lines")
    where = {l: s.place(l) for l in s.tops}
    if any(where[l] is None for l in out): raise Refuse("partial", "the printed line isn't found")
    # a printed line goes as a whole, but for keywords that stand side by side
    whole = {where[l][0] for l in out if where[l][1] is None}
    for l in s.tops:
        if l in out: continue
        if where[l] is None and l[0] != "K" and whole: raise Refuse("partial", "a line whose printed line isn't found")
        if where[l] is not None and where[l][0] in whole and where[l][1] is None: out.append(l)
    # (what an Aura does for its creature means nothing without the bestow that makes it one)
    if any(keyword(l) == "Bestow" for l in out): out += [l for l in s.tops if l not in out and where[l] and s.oracle[where[l][0]].startswith("Enchanted creature")]; whole |= {where[l][0] for l in out if where[l][1] is None}
    missing = less + list(dict.fromkeys(where[l][1] and where[l][1][0].upper() + where[l][1][1:] or s.oracle[where[l][0]] for l in sorted(out, key=lambda l: where[l][0])))
    if len(missing) > MOST: raise Refuse("partial", "too many lines")
    # every printed line that stays has something behind it (haunt lies in a keyword that has just gone, with what it does)
    for i, p in enumerate(s.oracle):
        if i in whole or not bare(p) or p.startswith("(") or simple(p): continue
        want = words(s.tilde(p)); have = [words(s.tilde(" ".join(re.findall(r"Description\$ ([^|\n]*)", s.reach([l])[0])))) for l in s.tops if l not in out]
        if not any(where[l] and where[l][0] == i for l in s.tops if l not in out) and not any(len(want & h) >= .7 * len(want) for h in have): raise Refuse("partial", f"tied: nothing is left behind “{bare(p)[:60]}”")
    lines = [l for l in s.lines if l not in out]
    lines = ["Oracle:" + "\\n".join(p.replace("\n", "\\n") for i, p in enumerate(s.oracle) if i not in whole) if l.startswith("Oracle:") else l for l in lines]
    # (what only the missing lines used goes with them: a line that can't do without it is refused by the converter)
    used = s.reach([l for l in s.tops if l not in out])[1]; lines = [l for l in lines if not l.startswith("SVar:") or l[5:].split(":", 1)[0] in used]
    e, _ = forge.convert_text(name, "\n".join(lines))
    facts = whole_facts
    if name in read["no"]: raise Refuse("partial", "read: " + read["no"][name])
    # (what depends on something isn't a question of taste)
    if (why := tied(s, out, [l for l in s.tops if l not in out])): raise Refuse("partial", "tied: " + why)
    if name not in read["yes"]:
        for l in out:
            if keyword(l) and keyword(l) not in EXTRA: raise Refuse("partial", "keyword: " + keyword(l))
        for m, l in ((m, l) for m in missing[len(less):] for l in [next(l for l in out if (where[l][1] or "").lower() == m.lower() or s.oracle[where[l][0]] == m)]):
            if keyword(l) in EXTRA or FREE.search(m) and {"Instant", "Sorcery"} & set(s.types): continue
            if (h := harm(s.tilde(m))): raise Refuse("partial", f"harm: “{h}”")
        if out and (why := main_line(s, out, whole | {where[l][0] for l in out if where[l][1] is None})): raise Refuse("partial", "main: " + why)
    # (an Aura that protects is played for that; a Sword has its trigger as well)
    if less and "Aura" in s.types and name not in read["yes"] and not [p for i, p in enumerate(s.oracle) if i not in whole and bare(p) and not simple(p) and not harm(s.tilde(p)) and not re.match("Enchanted ", p)]: raise Refuse("partial", "main: the protection that the Aura is for")
    if not set(e) - {"value", "note", "play", "missing"} and not [k for k in facts.get("text", "").split("\n")[0].split(",") if k.strip().lower().replace(" ", "_") in KEYWORDS]: raise Refuse("partial", "main: nothing else is there")
    # (the converter writes down what an Equipment or an Aura does for its creature; nothing else may have that)
    if "equip" in e and not {"Equipment", "Aura"} & set(s.types): raise Refuse("partial", "tied: what it is attached to")
    # (what is left of it as a script of its own, the printed words gone as well: for the checks)
    rest = "\n".join(lines)
    for m in missing:
        # (the same words may stand in a line that is gone and in one that stays)
        if m in s.oracle and not (m in less): continue
        rest = re.sub(rf"(?im)^(Oracle:.*?)(?:(?:,? and (?:has |have |gains? )?|, | has | have ))?{re.escape(m)}(?: \([^)]*\))?(?:, (?=\w+(?:\\n|$)))?", r"\1", rest, count=1)
    forge.rest = re.sub(r"(?m)^(Oracle:|Oracle:.*\\n)(?:, | and )", r"\1", rest)
    return {"missing": missing} | e, facts


class Half(X.Forge):
    """The converter for the checks (tools/forge_mutate.py, forge_text.py, forge_check): of a partial card it knows only what is left, script and text, as if the card had been printed like that."""
    def __init__(self, root): super().__init__(root); self.short = {}; self.busy = False
    def script(self, name):
        s = super().script(name)
        if self.busy or s is None: return s
        if name not in self.short:
            self.busy, self.short[name], before = True, s, dict(self.new)
            try: self.convert_text(name, s)
            except Refuse:
                self.new = dict(before)
                try: partial(self, name, s); self.short[name] = self.rest
                except Refuse: pass
            finally: self.new, self.busy = before, False
        return self.short[name]


def every(forge, no=()):
    """({card: (entry, facts)}, {card: why not}) of all cards that the converter refuses. It takes all others first, so that tokens have the names they have without this."""
    from forge_cards import names, refused
    hand, wrong, todo, out, left = X.by_hand(), refused(), [], {}, {}
    for n, s in names(forge).items():
        if n in hand or n in wrong: continue
        try: forge.convert(n) if forge.script(n) == s else forge.convert_text(n, s)
        except Refuse: todo.append((n, s))
    for n, s in todo:
        try: out[n] = partial(forge, n, s)
        except Refuse as x: left[n] = x.part or str(x)
    return out, left


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--forge", default=os.environ.get("FORGE", "")); ap.add_argument("names", nargs="*"); ap.add_argument("--list", action="store_true"); ap.add_argument("--not", dest="no", action="store_true"); ap.add_argument("--rank"); ap.add_argument("--why", default="harm|main|tied|keyword|read"); ap.add_argument("--n", type=int, default=500); ap.add_argument("--cut", type=int, default=110)
    a = ap.parse_args(); forge = X.Forge(a.forge or ".")
    for n in a.names:
        s = forge.script(n)
        try: forge.convert(n); print(f"{n}: works whole"); continue
        except Refuse as x: print(f"{n}: refused, {x}")
        try: e, _ = partial(forge, n, s); print("  partial:", json.dumps(e, ensure_ascii=False))
        except Refuse as x: print("  stays refused:", x.part or x)
    if not a.list: return
    out, left = every(forge); rank = json.loads(pathlib.Path(a.rank).read_text()) if a.rank else {}
    print(f"{len(out)} partial; {len(left)} stay refused: {collections.Counter(re.split('[:“]', w)[0].strip() for w in left.values()).most_common()}")
    if a.no: out = {n: w for n, w in left.items() if re.match(a.why, w)}
    for n in sorted(out, key=lambda n: rank.get(n, 10 ** 6))[:a.n]:
        s = Script(n, forge.script(n)); lost = [] if a.no else out[n][0]["missing"]
        print(f"## {n} ({rank.get(n)}) {' '.join(s.types)}" + (f"  NOT {out[n]}" if a.no else "")); print("   " + " / ".join(("[-- " + bare(p) + " --]" if p in lost else bare(p)[:a.cut]) for p in s.oracle if bare(p)) + "".join(f" [-- {m} --]" for m in lost if m not in s.oracle))


if __name__ == "__main__": main()
