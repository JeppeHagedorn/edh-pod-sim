"""Exact comparisons of a card's text with its entry, for tools/forge_text.py: each looks at one kind of thing (what a cost is, how much mana, which verb, how many cards,
whose turn, which way a number is rounded), takes all of it out of both and wants the same. `exact` gives {rule: what is different}."""
import re

WORDS = dict(zip("a an one two three four five six seven eight nine ten eleven twelve thirteen fourteen fifteen sixteen twenty".split(), [1, 1, *range(1, 17), 20])) | {"another": 1}
N = r"(\d+|a|an|another|one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirteen|fourteen|fifteen|sixteen|twenty)"
num = lambda w: int(w) if w.isdigit() else WORDS[w.lower()]
KW = "flying reach haste vigilance trample deathtouch lifelink first_strike double_strike menace hexproof indestructible shroud fear intimidate wither infect shadow horsemanship".split()


def every(x, key="", up=()):
    """(key, value, the dicts around it) of everything in an entry."""
    if isinstance(x, dict):
        for k, v in x.items():
            if k in ("value", "note", "play", "prize"): continue
            yield k, v, (x, *up); yield from every(v, k, (x, *up))
    elif isinstance(x, list):
        for v in x: yield key, v, up; yield from every(v, key, up)


def effects(x):
    """(effect, what is around it from the inside out) of everything that is done."""
    for _, v, up in every({"": x}):
        if isinstance(v, dict) and isinstance(v.get("do"), str): yield v, up


def symbols(s): return "".join(sorted(x for x in re.findall(r"\{[^}]*\}", s) if x not in ("{T}", "{Q}", "{0}")))


def costs(raw, t, e, script):
    """Every cost in mana, with its colours."""
    e = {**e, "tokens": [{k: v for k, v in x.items() if k != "cost"} for x in e["tokens"]]}; e["faces"] = [{k: v for k, v in x.items() if k != "cost"} for x in e.get("faces", [])]
    raw += "".join("\n" + "".join("{%s}" % (x if len(x) < 2 or x.isdigit() else f"{x[0]}/{x[1]}") for x in m.split()) for m in re.findall(r"^ManaCost:(.*)$", script or "", re.M)["AlternateMode:Split" not in (script or ""):])
    if re.search(r"\b(Food|Clue|Blood|Map|[Ii]nvestigates?|Lander|Junk|[Mm]orph|[Mm]anifest|[Cc]loak|face down|Incubator|[Ii]ncubates?|Young Hero|Mutagen|[Ff]oretell|Splice|Partner)\b", raw): raw += "\n{2}{1}\n{2}\n{1}\n{3}"
    have = {symbols(v) for k, v, _ in every(e) if k not in ("c", "colors", "f") and isinstance(v, str) and re.fullmatch(r"(\{[^}]*\})+", v)} | {"{%d}" % v for k, v, _ in every(e) if k in ("ward", "unless", "cycle", "equip", "attack_tax", "ward_pay") and type(v) is int}
    have |= {symbols(x) for k, v, _ in every(e) if isinstance(v, str) for x in re.findall(r"(?:\{(?:\d+|[WUBRGCXSE]|\w/\w)\})+", v)}
    have |= {"{%d}" % v for k, v, _ in every(e) if k in ("toll", "bends_n")}
    runs = lambda s: [(symbols(m[0]), s[max(0, m.start() - 40): m.start()], s[m.end(): m.end() + 30]) for m in re.finditer(r"(?:\{[^}]*\})+", s)]
    said = {c for c, _, _ in runs(raw)}; out = []
    work = [str(v) for k, v, _ in every(e) if k == "unless"]; have |= {"{X}"} if any(not w.isdigit() for w in work) else set(); have |= {"{1}"} if "cumulative_upkeep" in str(e) else set()
    want = {c for c, a, b in runs(t) if c and not re.search(r"\bamount of $|\bmuch $|combination of $|\bAdd \w+ $", a) and not re.search(r"\b(adds?|or|and|,) ?(an additional |[^.:]*[,}] ?(or |and )?)?$", a, re.I) and not re.match(r" (less|more|for each|in (its|their) mana)|, or \{", b) and "E" not in c}
    if (m := {c for c in have - said if c and "E" not in c}): out.append("the entry costs " + ", ".join(sorted(m)))
    if (m := want - have): out.append("the text costs " + ", ".join(sorted(m)))
    return out


def mana(raw, e):
    """How much mana each plain "{T}: Add ..." makes, exactly, and of which colours; damage and life that it costs."""
    from library import makes
    lines = [re.sub(r"\([^)]*\)", "", l) if not l.startswith("(") else l for l in raw.split("\n")]; text = "\n".join(lines); out = []
    have = [a for x in (e, *e.get("faces", [])) for a in x.get("mana", []) if a.get("n") and not set(a) & {"count", "per_charge", "taps_creature", "wears", "feed", "no_tap", "if"}]
    want = makes(text)
    for l in lines:
        # (a filter land, a price: "{T}, Pay 1 life: Add ...", "{1}, {T}: Add ...")
        if (m := re.match(r"^(?:[^:\"]*\{T\}[^:\"]*): (Add [^.]*)\.", l)): want += makes("{T}: " + m[1] + ".")
        for m in re.findall(r": Add ([^.]*)", l):
            if (w := re.match(N + r" mana (of any|in any)", m, re.I)): want.append({"n": num(w[1]), "c": "any"})
            elif (w := re.fullmatch(r"(?:\{[WUBRGC]\})+", m)): want.append({"n": m.count("{"), "c": m})
    size = {m["n"] for m in want if not (m["n"] == 1 and any(re.search(rf": Add (?:\\{{[WUBRGC]\\}}){{2,}}\\.", l) for l in lines) and not any(re.search(r": Add (\{[WUBRGC]\}\.|[^.]*\bor\b|one mana)", l) for l in lines))}
    if want and have and not re.search(r"Add[^.]*\b(for each|equal to|that much|X)\b|additional", text):
        if (m := {a["n"] for a in have if a["n"] not in size}): out.append(f"the entry makes {sorted(m)}, the text {sorted(size)}")
    pain = [l for l in lines if re.search(r"Add .*(deals \d damage to you|lose \d life)|[Pp]ay \d+ life[^:]*: Add", l)]
    lives = sorted(a["life"] for x in (e, *e.get("faces", [])) for a in x.get("mana", []) if a.get("life"))
    lives = sorted(lives + [a["life"] for a in e.get("act", []) if a.get("life") and '"add_' in json_of(a)] + [v for k, v, _ in every(e.get("lend_mana", [])) if k == "life"])
    if pain and not lives: out.append("the price in life is missing")
    if lives and not pain: out.append("a price in life that isn't there")
    if pain and lives and {int(x) for l in pain for x in re.findall(r"deals (\d+) damage|lose (\d+) life|ay (\d+) life", l) for x in x if x} - set(lives): out.append("another price in life")
    return out


def verbs(t, e):
    """Destroy, exile, return to a hand, sacrifice, until it leaves: the same words on both sides."""
    out = []; how = {v for k, v, _ in every(e) if k == "how"}; s = t.lower(); done = {x["do"] for x, _ in effects(e)}
    for h, w in dict(destroy=r"destroy", exile=r"exile", bounce=r"return|owner's hand|owners' hands", sacrifice=r"sacrifice|evoke|fading|vanishing|echo|cumulative|exile it|destroy it|remains", exile_until=r"until [^.]*leaves|for as long as|until an opponent", tuck=r"library").items():
        if h in how and not re.search(w, s): out.append(f"nothing about {h}")
    if any(x["do"] in ("remove", "tap", "untap", "counters", "pump", "phase_out", "copy_token") and x.get("to", x.get("of")) in ("you", "opps", "players", "that_player") for x, _ in effects(e)): out.append("done to a player")
    if re.search(r"\bdestroy (target|all|each|it|that|up to|another|the)", s) and "destroy" not in how and not done & {"wrath", "fight"}: out.append("destroy is missing")
    if re.search(r"\bexile (target|all|each|up to|another) [^.]*until [^.]*leaves", s) and "exile_until" not in how: out.append("until it leaves is missing")
    if re.search(r"\breturn (target|all|each|up to|another)[^.]*(permanent|creature|artifact|enchantment|land)s?\\b(?! card)[^.]*owner(s)?'s? hands?", s) and "bounce" not in how: out.append("the return to a hand is missing")
    return out


def counters(t, e):
    """+1/+1 or -1/-1."""
    def sign(n): return "-" if isinstance(n, int) and n < 0 or isinstance(n, str) and re.match(r"-", n) else "+"
    have = {sign(x.get("n", 1)) for x, _ in effects(e) if x["do"] == "counters"} | ({"+"} if "bolster" in str(e) else set()); out = []
    if "-" in have and not re.search(r"minus one|-1/-1 counter|remove [^.]*\+1/\+1 counter", t, re.I): out.append("-1/-1 counters that aren't there")
    if "+" in have and not re.search(r"\+1/\+1 counters?|remove [^.]*-1/-1|another counter|counters? of|of each kind|[Aa]dapt|[Bb]olster|[Mm]onstro|[Mm]entor|[Ee]volve|[Tt]raining|[Rr]enown|[Mm]odular|[Oo]utlast|[Ee]xploit|[Rr]einforce|[Tt]ribute|[Ss]cavenge|[Bb]loodthirst|[Gg]raft|[Uu]nleash|[Rr]iot|[Ss]upport|[Ff]abricate|[Dd]ethrone|[Pp]roliferate|[Ff]orestry|earthbend|[Rr]avenous|[Bb]lood|incubate|endures", t, re.I): out.append("+1/+1 counters that aren't there")
    if re.search(r"put[^.]*-1/-1 counter", t) and have and "-" not in have and "-1/-1" not in str(e) and "wither" not in str(e): out.append("-1/-1 counters are missing")
    return out


def rounding(t, e):
    s = str([v for k, v, _ in every(e) if isinstance(v, str)]); out = []
    if ("rounded up" in t) != ("half_up" in s): out.append("rounded up on one side only")
    if "half " in s and not re.search("rounded down|half", t): out.append("half of what?")
    return out


def tapped(t, e):
    """What enters tapped."""
    said = re.search(r"battlefield (under your control )?tapped|\btapped\b[^.]*\b(tokens?|Treasure|Clue|Food|Powerstones?|Map|Lander|Blood)|tokens? [^.]*tapped|enters? tapped|enters? [^.]*tapped|tapped and attacking", t)
    have = [1 for k, v, _ in every(e) if k.startswith("tapped") and v] or re.search(r"raise_tapped|_tapped|lands_ready|arrivals|attacking_token|cheat_attacking|encore|pay_untapped|enter_tapped|'myriad'|rise", str(e))
    if said and re.search(r"becomes tapped|was tapped|a tapped|number of [^.]*tapped|is untapped|is tapped", t): said = None
    if said and not have: return [f"nothing enters tapped: {said[0]}"]
    if have and not re.search(r"\btapped\b|untapped|encore|myriad|mobilize|ninjutsu|unearth|flashback|squad|Lander|Reach", t, re.I): return ["something enters tapped"]
    return []


COUNTED = dict(draw=("n", rf"\bdraws? {N} (?:additional )?cards?\b|draw your"), life=("n", r"\bgains? (\d+) life"), lose_life=("n", r"\bloses? (\d+) life"), damage=("n", r"\bdeals (\d+) damage|deals? \w+ damage"),
               mill=("n", rf"\bmills? {N} cards?"), scry=("n", r"\bscry (\d+)"), surveil=("n", r"\bsurveil (\d+)"), token=("n", rf"\bcreates? {N}\b"), discard=("n", rf"\bdiscards? {N}(?: of [^.]*?)?(?: \w+)? cards?\b"), energy=("n", r"(\{E\})"), divide=("n", r"\bdeals (\d+) damage divided"), poison=("n", rf"{N} poison"), counters=("n", rf"\bputs? {N} [+-]1/[+-]1 counters?|with {N} (?:additional )?\+1/\+1 counters?"))


def amounts(raw, t, e):
    """The number of each kind of effect: cards drawn, life, damage, tokens, counters, power and toughness."""
    out = []; have = {}
    for x, up in effects(e):
        k = x["do"]
        if k == "drain": [have.setdefault(w, set()).add(x["n"]) for w in ("life", "lose_life")]
        if k in COUNTED:
            n = x.get(COUNTED[k][0], 1); have.setdefault(k, set()).add(abs(n) if isinstance(n, int) else "?")
        if k == "rummage": have.setdefault("draw", set()).add(x["draw"]); have.setdefault("discard", set()).add(x["discard"])
    for k, (_, w) in COUNTED.items():
        said, all_ = ({num(g) for m in re.finditer(w, x, re.I) for g in m.groups() if g and "{" not in g} for x in (t, raw))
        if k == "life": all_ |= ({3} if re.search(r"\bFood\b", t) else set()) | ({n for n in h} if (h := {x["n"] for x, _ in effects(e) if x["do"] == "drain"}) and re.search("life lost this way|[Ee]xtort", t) else set())
        if k == "lose_life": all_ |= {int(x) for x in re.findall(r"pay (\d+) life", t)}
        if k == "token": all_ |= {int(x) for x in re.findall(r"(?:Afterlife|Fabricate|Mobilize|Investigate) (\d+)", t)}
        if k == "energy": said = {len(re.findall(r"\{E\}", m)) for m in re.findall(r"(?:\{E\})+", t)}
        if k == "damage": all_ |= {int(x) for x in re.findall(r"(\d+) damage", raw)}; said |= {int(x) for x in re.findall(r"(\d+) damage", t)} | {int(x) for x in re.findall(r"damage equal to (\d+)", t)}
        h = have.get(k, set()); nums = h - {"?"}
        # (what the entry says otherwise: one at a time, or as a number that is worked out)
        if (m := {n for n in nums if n not in all_ | said and not (n == 1 and k in ("draw", "token", "discard", "counters", "damage"))}): out.append(f"{k} {sorted(m)} in the entry, {sorted(all_ | said)} in the text")
        if nums and "?" not in h and (m := {n for n in said if n not in nums and n != 1}) and k in ("life", "lose_life", "damage", "mill", "scry", "surveil", "draw"): out.append(f"{k} {sorted(m)} in the text, {sorted(nums)} in the entry")
    return out


def sizes(raw, t, e):
    """Bonuses to power and toughness: every pair of the text and of the entry."""
    said = {(int(a), int(b)) for a, b in re.findall(r"(?<![\w/])([+-]\d+)/([+-]\d+)(?! counter)", t)}
    have = {(x.get("p", 0), x.get("t", 0)) for k, x, up in every(e) if isinstance(x, dict) if (x.get("do") == "pump" or k in ("stat", "equip")) and (x.get("p") or x.get("t")) and isinstance(x.get("p", 0), int) and isinstance(x.get("t", 0), int)}
    all_ = said | {(int(a), int(b)) for a, b in re.findall(r"(?<![\w/])([+-]\d+)/([+-]\d+)(?! counter)", raw)} | ({(1, 1)} if re.search("[Pp]rowess|[Ee]xalted", t) else set()) | ({(1, 0)} if re.search("[Bb]attle cry", t) else set())
    more = {("+%d" if a >= 0 else "%d") % a + ("/+%d" if b >= 0 else "/%d") % b for a, b in have - all_}; less = {("+%d" if a >= 0 else "%d") % a + ("/+%d" if b >= 0 else "/%d") % b for a, b in said - have}
    return ([f"{sorted(more)} in the entry only"] if more else []) + ([f"{sorted(less)} in the text only"] if less and have else [])


def turns(t, e):
    """Whose upkeep, end step, combat."""
    out = []; s = t.lower(); tr = [(v["on"], str(v.get("if", ""))) for _, v, _ in every({"": e}) if isinstance(v, dict) and "on" in v and "do" in v]
    word = {"upkeep": r"at the beginning of your (next )?upkeep|your upkeep|cumulative|echo|suspend|vanishing|fading|chapter|first main|precombat", "any_upkeep": r"(each|each player's|each opponent's|that player's|enchanted (player|creature's controller)'s|its controller's|chosen player's|an opponent's|the) (other player's )?upkeep|each other player", "end": r"(your|the) (next )?end step", "any_end": r"(each|each player's|each opponent's|that player's|the|an opponent's|enchanted player's|each of your) (next )?end step", "combat": r"beginning of (each |your )?combat"}
    for on, cond in tr:
        if on in word and not re.search(word[on], s): out.append(f"{on}: whose?")
        if on in ("any_upkeep", "any_end") and re.search(r"each opponent's|opponents' ", s) and not re.search(r"not your_turn|not that_is_you", cond): out.append(f"{on}: only opponents'")
    ons = {o for o, _ in tr}
    if re.search(r"at the beginning of your end step", s) and "any_end" in ons and "end" not in ons: out.append("each end step in place of your own")
    if re.search(r"at the beginning of your upkeep", s) and "any_upkeep" in ons and "upkeep" not in ons: out.append("each upkeep in place of your own")
    return out


def timing(t, e):
    """ "Activate only as a sorcery", once each turn: as often as the text says. """
    out = []; q = re.sub(r"\"[^\"]*\"", "", t)
    acts = [y for x in (e, *e.get("faces", [])) for y in x.get("act", [])]; acts = [y for i, y in enumerate(acts) if not (y.get("sac") and i and acts[i - 1].get("sac_f"))]; a = len(re.findall(r"only as a sorcery|any time you could cast a sorcery|ability as a sorcery", q)); b = sum(bool(x.get("sorcery") and "loyalty" not in x) for x in acts) - len(re.findall(r"\b(Level up|Outlast|Reconfigure|Saddle|Station|Equip|Fortify|Encore|Scavenge|Unearth|Embalm|Eternalize|Craft)\b|: Level", q))
    want = a + len(re.findall(r"(?m)^(Outlast|Reconfigure|Scavenge|Encore|Unearth|Embalm|Eternalize|Level up|Craft)\b", q)); got = sum(bool(x.get("sorcery") or "your_turn" in str(x)) for x in acts)
    if got < want and "stage" not in str(e): out.append(f"as a sorcery: {want} abilities in the text, {got} in the entry")
    if a > max(b, 0) + sum("your_turn" in str(x) for x in acts) and a > sum(bool(x.get("sorcery")) for x in acts): out.append(f"as a sorcery: {a} in the text, {max(b, 0)} in the entry")
    if b > a and not re.search(r"during your turn|turns you own|Junk|Transmute|Forecast|Class|Suspend|exhaust|Exhaust", q): out.append("as a sorcery in the entry only")
    # (parts of one ability share the limit: `same`)
    a = len(re.findall(r"only once each turn", q)); b = sum(bool(x.get("once") and not x.get("same")) for k in ("act", "trig") for z in (e, *e.get("faces", [])) for x in z.get(k, []) if isinstance(x, dict))
    if b > max(a, len(re.findall(r"once (?:each|per) turn|first time each turn", q))): out.append(f"once each turn: {a} in the text, {b} in the entry, each for itself")
    if a > b and '"once"' not in str(e.get("lend", "")).replace("'", '"'): out.append(f"once each turn: {a} in the text, {b} in the entry")
    return out


def keywords(t, e, own):
    """Keywords that are given: the same ones."""
    s = t.lower().replace("oublestrike", "ouble strike"); have = {w for k, v, up in every(e) if k == "kw" and isinstance(v, str) for w in v.split()} & set(KW)
    said = {w for w in KW if re.search(rf"\b{w.replace('_', ' ')}\b", s)}
    out = [f"{sorted(m)} in the entry only"] if (m := {w for w in have - said if w not in own}) else []
    if re.search("afterlife", s) and have - said == {"flying"}: out = []
    if '"borrow"' in str(e).replace("'", '"') or "aim_borrow" in str(e): have.add("haste")
    if "strange" in str(e): have |= {"intimidate", "fear"}
    given = {w for w in KW if re.search(rf"\b(gains?|have|has|and gains?)\b(?! no)[^.\"]*\b{w.replace('_', ' ')}\b", s)}
    if (m := {w for w in given - have if not (w in ("shroud", "protection")) and w not in str(e) and w.replace("_", " ") not in str(e)}): out.append(f"{sorted(m)} in the text only")
    return out


def costs_other(t, e):
    """What a cost takes besides mana: a sacrifice, a card, life, tapping."""
    out = []; q = re.sub(r"\"[^\"]*\"", "", t)
    heads = [m[1] for l in q.split("\n") for m in [re.match(r"^(?:[^:.]*— )?([^:.]*): ", l)] if m and re.search(r"\{|[Ss]acrifice|[Dd]iscard|[Pp]ay|[Tt]ap|[Rr]emove|[Ee]xile|[Rr]eturn|[Pp]ut", m[1])]
    acts = [x for x in [*e.get("act", []), *e.get("mana", []), *[y for f in e.get("faces", []) for y in [*f.get("act", []), *f.get("mana", [])]]] if isinstance(x, dict)]
    acts = [{**a, **a.get("also", {})} for a in acts]
    n = lambda w: sum(bool(re.search(w, h)) for h in heads); k = lambda *w: sum(any(a.get(x) for x in w) for a in acts)
    for what, w, ks in (("a sacrifice", r"[Ss]acrifice", ("sac", "sac_f", "sac_many", "sac_bounce", "sac_exile", "feed", "sac_n", "sac_all")), ("a discard", r"[Dd]iscard", ("discard", "pitch", "zone", "hand")), ("life", r"[Pp]ay (\d+|X|half)[^:]* life", ("life",)), ("tapping", r"\{T\}|[Tt]ap ", ("tap", "tap_f", "n", "zone", "crew", "taps_creature"))):
        if n(w) > k(*ks): out.append(f"{what} as a cost: {n(w)} in the text, {k(*ks)} in the entry")
    if sum(bool({"sac", "sac_f"} & set(a)) and not {"sac_bounce", "sac_exile"} & set(a) for a in acts) and not n(r"[Ss]acrifice"): out.append("a sacrifice in the entry only")
    return out


def aims(script, e):
    """A spell or an activated ability with a target can't be used without one: the script says how many, the entry has to ask (`needs`, `if`) or to leave the choice (`may`)."""
    out = []; front = script.split("\nALTERNATE")[0]
    for l in re.findall(r"^A:(.*)$", front, re.M):
        p = dict(x.strip().split("$", 1) for x in l.split("|") if "$" in x); p = {k.strip(): v.strip() for k, v in p.items()}
        v = p.get("ValidTgts")
        if p.get("SP", p.get("AB")) == "Charm" and "MinCharmNum" not in p and p.get("CharmNum", "1") == "1":
            # (one mode, and each of them has a target)
            of = [dict(y.strip().split("$", 1) for y in m[1].split("|") if "$" in y) for x in p.get("Choices", "").split(",") if (m := re.search(rf"^SVar:{re.escape(x)}:(.*)$", front, re.M))]
            of = [{a.strip(): b.strip() for a, b in m.items()} for m in of]
            if of and all(re.match(r"(?!Any\b|Permanent\b)", m.get("ValidTgts", "Any")) and not re.search("Player|Opponent|^You$", m["ValidTgts"]) and m.get("TargetMin", "1").isdigit() and m.get("TargetMin") != "0" for m in of): p["SP" if "SP" in p else "AB"] = "modes"; v = "modes"
        # (there is always a permanent: the one that asks, or a land that paid)
        if not v or v.split(",")[0] == "Permanent" or p.get("TargetMin") in ("0",) or p.get("TargetMin", "1")[:1].isalpha() or re.search(r"Any\b|Player|Opponent|^You$", v) or p.get("SP", p.get("AB")) in ("Counter", "CopySpellAbility", "ChangeTargets", "Charm") or p.get("TargetType"): continue
        if "SP" in p:
            # (a counterspell with other modes: its window looks for a target, and the other modes are looked at one by one)
            if "or_modes" in e: continue
            if "needs" not in e and ("protect" not in e or "spell" in e) and "split" not in e: out.append("a spell that needs no target")
        else: out.append(v)
    acts = [x for x in out if x != "a spell that needs no target"]; n = sum(bool(x.get("if")) or "'may'" in str(x.get("do")) for x in e.get("act", []))
    return [x for x in out if x not in acts] + ([f"{len(acts)} abilities with a target, {n} that ask for one"] if len(acts) > n else [])


WHO = {"opps": r"opponents?|other players?|other than you|don't control|defending", "players": r"each player|all players|players|each of (them|you)|everyone|any number of", "target_opponent": r"target opponent"}
def whom(t, e):
    """Whom it is done to: each player, each opponent, a target."""
    out = []; s = t.lower(); have = {v for k, v, up in every(e) if k in ("who", "to") and v in WHO and "by" not in up[0] and "times" not in up[0]} | {"target_opponent" for x, _ in effects(e) if x["do"] == "target_player" and x.get("opp")}
    for w in sorted(have):
        if not re.search(WHO[w], s) and not (w == "opps" and re.search("extort|afflict", s)): out.append(f"{w} in the entry only")
    if re.search(r"\btarget opponent\b", s) and re.search(r"\btarget player\b", s) is None and [1 for x, _ in effects(e) if x["do"] == "target_player" and not x.get("opp")]: out.append("any player in place of an opponent")
    return out


EVENTS = {"enter_self": r"enters?\b|comes into play|when you play|evoke|partner with|devour|exploit|tribute|champion|living weapon|job select|for mirrodin|offspring|squad|conspire|backup|gift|ravenous|encore|fabricate|echo|riot|unleash|hideaway|read ahead", "die_self": r"\bdies\b|die\b|put into a graveyard|afterlife|persist|undying|haunt|modular|soulshift|leaves", "grave_self": r"put into a graveyard|dies|leaves",
          "attack_self": r"attacks|attack\b|attacking|annihilator|battle cry|mentor|training|myriad|mobilize|dethrone|renown|saddled|exert|melee|afflict|firebending", "hit_self": r"deals? (combat )?damage|renown|ingest|toxic|poison|cipher", "attack": r"attacks?\b|exalted|goad|attacking", "attack_with": r"attack\b|attacks", "attack_group": r"attacks?\b|exalted",
          "block": r"blocks?\b|bushido|flanking|decayed|rampage", "blocked": r"becomes blocked|bushido|flanking|rampage|afflict", "hit": r"deals? (combat )?damage|dealt (combat )?damage", "hit_any": r"deals? (combat )?damage", "die": r"\bdies?\b|put into (a|your|their) graveyard|exploits", "leave": r"leaves?\b|dies|returned|put into a graveyard", "grave": r"put into (a|an opponent's|your|their) graveyard|dies",
          "enter": r"enters?\b|put onto the battlefield|constellation|landfall|evolve|graft|soulbond|comes into play|create", "cast": r"\bcasts?\b|prowess|play a|plays a|extort", "magecraft": r"casts? or cop", "gain_life": r"gains? (or lose )?life|life total", "draw": r"\bdraws?\b", "draw_step": r"draw step", "sacrificed": r"sacrifices?\b|sacrificed", "discards": r"discards?\b|cycles?\b", "cycled": r"cycle",
          "targeted": r"becomes? the target", "tapped": r"becomes tapped|\btaps?\b|is tapped", "untapped": r"becomes? untapped|untap", "tap_land": r"taps? a|tapped for mana|taps", "counters_put": r"counters? (is|are) put|put [^.]*counters? on", "attack_player": r"attack", "cast_self": r"when you cast|cascade|storm|\bcast\b", "token": r"tokens?", "scried": r"scry", "surveiled": r"surveil", "hurt": r"dealt damage|damage", "damaged": r"dealt damage|damage", "lose_life": r"loses? life", "play_land": r"play"}
def events(t, e):
    """What it waits for."""
    s = re.sub("enter(s|ed)? (the battlefield )?with", "", t.lower()); ons = {v for k, v, up in every(e) if k == "on" and isinstance(v, str) and "do" in up[0]}
    return [f"{o} in the entry only" for o in sorted(ons) if o in EVENTS and not re.search(EVENTS[o], s)]


def choices(t, e):
    """ "You may": the entry leaves the choice, or the effect is one that always does (looking for a card, choosing one of several)."""
    s = json_of(e); q = re.sub(r"\"[^\"]*\"", "", t)
    a = len(re.findall(r"\byou may (?!cast|play|look|choose new|spend|activate|have ~ enter|reveal|exile it from)", q)); b = len(re.findall(r'"do": "(may|pays|may_pitch|sac_self_then|unless_pays|rummage|choose_any|dig|mill_take|take|sight|reveal_take|search|tutor|fetch|copy_spell|put_from_hand|cast_from_hand|cast_freely|fight_it|suspend|miracle|explore|connive|flicker|bounce_own|exert|dig_up_to|return_dead|revive|raise|cheat_attacking|impulse|look_keep)"|"may": true|"pay": |"exert"|"other": \{|"discard_cost"|"lend_any"|"sac_cost"|"flash_price"|"pay_untapped"|"no_untap"', s)) + ("clone" in e)
    return [f'"you may" {a} times, nothing in the entry can be declined'] if a > bool("bends" in e and "kicker" in e) and not b else []


def conditions(t, e):
    """Numbers in conditions, and conditions as such."""
    out = []; s = t.lower(); n = {int(x) for x in re.findall(r"\d+", s)} | {v for w, v in WORDS.items() if re.search(rf"\b{w}\b", s) and v > 1}
    if re.search("threshold", s): n.add(7)
    if re.search("ravenous", s): n.add(5)
    if re.search("metalcraft", s): n.add(3)
    if re.search("twice|double|second", s): n.add(2)
    if re.search("third", s): n.add(3)
    needs = [v for k, v, _ in every(e) if k in ("if", "c", "needs", "tapped_unless") and isinstance(v, str)]
    for v in needs:
        for f, op, x in re.findall(r"(\S+) (>=|<=) (\d+)", v):
            x = int(x)
            if x < 2 and op == ">=" or op == "<=" and x < 1: continue
            fits = {x} | ({x - 1} if op == ">=" and re.search("more than|greater than|another|other", s) else set()) | ({x + 1} if op == "<=" and re.search("less than|fewer than|or more", s) else set()) | ({x + 1} if op == ">=" and re.search("another|other", s) else set())
            if not fits & (n | {1}) and not re.search(r"attackers|charge", v): out.append(f"{op} {x}: no such number in the text")
    for f, op, x in {m for k, v, _ in every(e) if isinstance(v, str) for m in re.findall(r"\b(mv|power|toughness)(>=|<=)(\d+)", v)}:
        fits = {int(x)} | ({int(x) - 1} if op == ">=" and re.search(r"(greater|more) than|\d+ or \d+", s) else set()) | ({int(x) + 1} if op == "<=" and re.search("less than|lesser", s) else set())
        if "transmute" not in s and not fits & (n | {0, 1} & {int(w) for w in re.findall(r"\d+", s)} | ({0, 1} if re.search(r"\b(one|a|zero|no)\b", s) else set())): out.append(f"{f}{op}{x}: no such number in the text")
    if e.get("other", {}).get("name") == "miracle" and e["other"].get("if") != "miracle": out.append("the miracle cost at any time")
    cond = re.search(r"\b(if|as long as|only if|unless) (you control|you have|you've|an opponent|a player|there are|no |each|your life|that player|defending player|it's your|it's not|~ (is|has|was)|enchanted|equipped)", re.sub(r"\"[^\"]*\"", "", s))
    if cond and not re.search(r'"(if|c|needs|tapped_unless|flash_if|pay|keep_for|less_self|count|unless|clone|else|only|land|evade|no_attack|discover)": | if |_unless|bearer|"hold"|"(unless_pays|flip|return_dead|dig_up_to|reveal_until|watch|cascade|clash)"|replace', json_of(e)): out.append(f"no condition: {cond[0]}")
    return out


COUNT = {"another": (r"\b(another|other)\b(?! than)", r"\bother\b|\bnotit\b"), "nontoken": (r"\bnontoken\b", r"\bnontoken\b"), "attacking": (r"\battacking\b(?! (doesn|causes|you|a player|alone))", r"\b(attacking|fighting)\b|attacking_token|raise_tapped|raiders|cheat_attacking|enter_attacking"), "a tapped one": (r"\b(?<!un)tapped (creature|artifact|permanent|land)", r"\btapped\b"), "untapped": (r"\buntapped (?!creature you control: |\w+ you control:)", r"\buntapped\b|tap_f|taps_creature|crew"),
         "nonland": (r"\bnonland\b", r"\bnonland\b"), "noncreature": (r"\bnoncreature\b", r"\bnoncreature\b"), "basic": (r"\b(?<!non)basic (land|Forest|Plains)", r"\bbasic\b|Plains|domain"), "legendary": (r"\b(?<!non)legendary (creature|permanent|card|spell|artifact)", r"legend|common"), "nonlegendary": (r"\bnonlegendary\b|isn't legendary|aren't legendary", r"nonlegendary|common")} | \
        {c: (rf"\b{c} (creature|permanent|spell|card|enchantment|artifact|source|planeswalker|instant|or \w+ (creature|permanent|spell|card))", rf"\b{c}\b") for c in ("white", "blue", "black", "red", "green", "colorless", "multicolored")} | {"non" + c: (rf"\bnon{c}\b", rf"\bnon{c}\b") for c in ("white", "blue", "black", "red", "green")}
def times(t, e):
    """Words about which cards: at least as often in the entry as in the text."""
    s = json_of(e); out = []; q = re.sub(r"(?m)except by [^.\n]*|\bother than\b|\beach other\b|the other|any other|no other|in addition to its other|(all|its|their) other|any other|[Ee]ach other player|three other cards|four other cards|(three|four|five|six) other|if you've cast another|each of the other|with another|\bother (types|colors)[^.]*", "", re.sub(r"\"[^\"]*\"|\b[Cc]reates? [^.]*", "", t))
    for w, (a, b) in COUNT.items():
        x, y = len({(m.start()) for m in re.finditer(a, q)}), len(re.findall(b, s))
        if y < x: out.append(f"{w}: {x} times in the text, {y} in the entry")
    return out


TYPE = "creature artifact enchantment land planeswalker instant sorcery nonland noncreature nonartifact nonbasic basic white blue black red green colorless multicolored nonwhite nonblue nonblack nonred nongreen attacking blocking tapped untapped legendary nonlegendary nontoken token equipped enchanted Equipment Aura Vehicle snow".split()
NOUN = r"(?:creature|artifact|enchantment|land|planeswalker|permanent|spell|token|Equipment|Aura|Vehicle|card|[A-Z][a-z]{2,})s?"
WHOSE = r"(?: (?:with|without) [^,.:]*?)?( you control| an opponent controls| your opponents control| you don't control| defending player controls)?"
PLURAL = {"Elves": "Elf", "Wolves": "Wolf", "Werewolves": "Werewolf", "Dwarves": "Dwarf", "Thieves": "Thief", "Mice": "Mouse", "Allies": "Ally", "Faeries": "Faerie", "Zombies": "Zombie", "Pegasi": "Pegasus", "Mercenaries": "Mercenary", "Harpies": "Harpy", "Phoenixes": "Phoenix", "Foxes": "Fox", "Lhurgoyfs": "Lhurgoyf", "Octopuses": "Octopus", "Fungi": "Fungus", "Walruses": "Walrus", "Sphinxes": "Sphinx", "Hydras": "Hydra", "Heroes": "Hero", "Plains": "Plains"}
def phrases(t, e):
    """What is aimed at, waited for or made stronger: every type, colour, state and owner that such a phrase of the text names stands in ONE filter of the entry."""
    out = []; js = json_of(e); q = re.sub(r"\"[^\"]*\"|\([^)]*\)", "", t)
    have = [(x, set(re.findall(r"[\w-]+", x))) for k, v, _ in every(e) if isinstance(v, str) and k in ("f", "to", "of", "what", "land", "c", "if", "needs", "protect_f", "aura", "counter", "by", "n", "p", "no_attack", "evade", "damage", "mana_grant", "grant_ward", "lend_any", "lend_convoke", "lend_mana", "from") for x in [v]]
    of = {"creature", "artifact", "enchantment", "land"}
    kinds = [(r"\b((?:[Aa]nother |other )?)target ((?:[\w'/-]+,? ){0,5}?" + NOUN + r")((?:,? (?:and/or|or|and) (?!target)(?:[\w-]+ ){0,2}" + NOUN + r")*)" + WHOSE, "target"),
             (r"\b[Ww]henever (a |an |another |one or more (?:other )?)((?:[\w'/-]+,? ){0,4}?" + NOUN + r")((?: (?:and/or|or|and) (?:another |an? )?(?:[\w-]+ ){0,2}" + NOUN + r")*)" + WHOSE + r" (?:enter|die|attack|block|leave|is put|are put|become|deal)", "whenever"),
             (r"(?m)(?:^|[.—] |, )([Oo]ther |[Ee]ach (?:other )?|)((?:[\w'/-]+,? ){0,3}?" + NOUN + r")((?: (?:and/or|and|or) (?:[\w-]+ ){0,2}" + NOUN + r")*)" + WHOSE + r" (?:gets?|gains?|have|has) (?!total|base)", "static")]
    for rx, what in kinds:
        for m in re.finditer(rx, q):
            said = f"{m[1]}{m[2]}{m[3]}{m[4] or ''}"
            if re.search(r"\b(player|opponent|equal|number|becomes|deals|that|this|those|it|they|control|loses?|with|enchanted|equipped|chosen|commander|spell|card|type|named|~|if|you|as|until|then|At|When|Whenever|During|Each|For|You|They|It|The|That|This|Those|These|Target|[Ee]nchanted|[Ee]quipped|Up|Its|Commanders?|of|[Mm]odified|Fortified)\b", m[2] + m[3]): continue
            words = set()
            for w in re.findall(r"[\w-]+", re.sub(r"^(All|Then|One or two|X target|Another target) ", "", m[2] + m[3])):
                if w.lower() in TYPE and w not in TYPE: w = w.lower()
                w = PLURAL.get(w, w[:-1] if w.endswith("s") and w not in ("Plains", "Colossus", "colorless", "Aetherborns") and not w.endswith("us") else w)
                if w.lower() in TYPE and w not in TYPE: w = w.lower()
                if w.startswith("Non-"): w = "n" + w[1:]
                if w == "Historic": w = "legendary"
                if w in TYPE or w[:1].isupper() and w.lower() not in ("creature", "other", "each", "token"): words.add(w)
                elif w.lower() == "creature": words.add("creature")
            words -= {"planeswalker"}
            if {"attacking", "blocking"} <= words: words = words - {"attacking", "blocking"} | {"fighting"}
            if re.search("nother|ther ", m[1]): words.add("other")
            if m[4]: words.add("you" if "you control" == m[4].strip() else "opp")
            if not words or any(words <= h | ({"creature"} if h & {"attacking", "blocking", "fighting", "equipped", "raiders"} or any(w[:1].isupper() for w in h) else set()) | ({"land"} if h & {"basic", "nonbasic", "Forest", "Island", "Swamp", "Plains", "Mountain"} else set())
                                | ({"opp"} if h & {"defending", "theirs", "opps"} else set()) | ({"other"} if "notit" in h else set()) for _, h in have): continue
            if re.search(r'"(borrow|bite|fight|fight_it|goad_theirs|take_over|wrath|copy_spell|counter|regenerate|return_dead|living_weapon|protect|other|flicker|hold|fasten|exile_from_graveyard|double_counters|goad_all)"', js) and len(words & set(TYPE)) <= 1: continue
            out.append(f"{what} {said}: {sorted(words)}")
    return out


def owners(t, e):
    """Whose permanents: phrases with "you control" or "an opponent controls", and filters with `you` or `opp`."""
    words = [w for k, v, _ in every(e) if isinstance(v, str) and k not in ("name", "who", "note", "do", "on", "type", "kw", "text") for w in re.findall(r"[A-Za-z_]+", v)]
    mine, theirs = sum(w in ("you", "raiders", "domain", "creatures", "land_you", "newcomers", "that_is_you", "bearer", "legend", "devotion_blue", "devotion_black", "devotion_red") for w in words), sum(w in ("opp", "theirs", "defending", "opps", "at_opp", "opp_more_lands", "opps_more_lands") for w in words)
    s = re.sub(r"\"[^\"]*\"|\([^)]*\)", "", t.lower()); out = []; js = json_of(e)
    a = len(re.findall(r"\byou control\b", re.sub(r"(?m)^[^:.\n]*(tap|sacrifice|return|exile|remove|put)[^:.\n]*: |tap (an|two|three|\w+) untapped [^:.]* you control|(sacrifice|return) (a|an|another|two|three|\w+) [^.:]*you control|(or|and/or) [^.]*you control|for as long as you control|creatures you control with [^.]* you control", " ", s))); b = len(re.findall(r"\b((?<!ability )(?<!abilities )an opponent controls|your opponents control|(?<!if )you don't control|defending player controls|(?<!an )opponent controls)\b", s))
    soft = len(re.findall(r'"(tap_f|sac_f|lend|land|untap_others|"every|prot|fight|bite|fight_it|attack_tax|token_times|proliferate|fasten|bounce_own|return_land|hold|convoke|tribe|untap_lands|more_lands|sacrifice|affinity|less|helps|mine|own|extra_lands|goads|vow|protect|protect_f)"', js))
    if a > mine + soft: out.append(f"yours: {a} times in the text, {mine} in the entry")
    if b > theirs + len(re.findall(r'opp|"(fight|bite|fight_it|goad_theirs|goad_all|borrow|harm|take_over|evade)"|not that_is_you|theirs', js)): out.append(f"an opponent's: {b} times in the text, {theirs} in the entry")
    if "opp" in words and not re.search(r"opponent|don't control|defending|other player|don't own|each of them|that player", s): out.append("an opponent's in the entry only")
    if "you" in [w for k, v, _ in every({**e, "tokens": []}) if isinstance(v, str) and k not in ("who", "note", "to") for w in re.findall(r"\w+", v.replace("not that_is_you", "").replace("that_is_you", ""))] and not re.search(r"\b(you|your|exalted|evolve|prowess|extort|graft|affinity|populate|devour|cascade|training|mentor|soulshift|melee|squad|convoke|bolster|ninjutsu|bushido|landfall|constellation|raid|metalcraft|domain|sacrifice|champion|soulbond|tribute|amass|hideaway|equip|enchant|storm|battle cry|persist|undying|ward|myriad|haunt|modular|living|dethrone|enlist|backup|offspring|boast|crew)", s): out.append("yours in the entry only")
    return out


def bare(t, e):
    """A trigger on others says on which; the same effect isn't done twice; what can be declined says so."""
    out = []; s = t.lower()
    for l in [v for _, v, _ in every({"": e}) if isinstance(v, list)]:
        for x in l:
            if isinstance(x, dict) and x.get("on") in ("enter", "die", "leave", "attack", "hit", "grave", "block", "hit_any", "tapped", "untapped") and "do" in x and "f" not in x and x["on"] not in ("tapped", "untapped"): out.append(f"{x['on']}: of what?")
        for x, y in zip(l, l[1:]):
            if isinstance(x, dict) and x == y and ("do" in x) and not re.search(r"\b(twice|two|three|four|another target|each of|second|once and|cascade, cascade|up to|[Tt]imes)\b|\bthen\b", s): out.append(f"twice the same: {x.get('do') if isinstance(x.get('do'), str) else 'ability'}")
    if '"may' in json_of(e) and not re.search(r"\bmay\b|up to|any number|unless|if you do|choose|one or both|or both|one or two|two or three|amount of|support|bolster|exert|enlist|\bcan\b|investigate|connive|retrace|evoke|escape|kicker|extort|offspring|squad|champion|devour|unearth|encore|aim|soulshift|riot|tribute|miracle|adapt|cycling|discover|cascade|haunt|modular", s): out.append("nothing that may be declined")
    if re.search(r"(\b(destroy|exile|tap|untap|return) (all|each)|damage to (all|each) (other )?(\w+ )?(creature|permanent)|\bcreatures (you|your opponents|that player|target player|defending player|target opponent) controls? (get|gain|have)(?! total)|\beach (other )?(\w+ )?creature (you control |your opponents control )?(gets|gains)|on each (other )?(\w+ )?(creature|artifact|land|permanent))", re.sub(r"\"[^\"]*\"", "", s)) and not re.search(r'each |"stat"|wrath|"lend"|goad_all|no_block|"every"|exile_all|exile_grave|_all|untap_lands|untap_others|theirs|double_counters|"fog"|fasten|return_dead|"evade"|"who": "players"|revive|raise|recover|"mana"|"cant|grant_ward|lend_any|"n": "#|sac|no_attack|"tally"|"overload"|"mana_grant"', json_of(e)): out.append("one in place of all")
    return out


def on_your_turn(t, e):
    s = re.sub(r"\"[^\"]*\"", "", t); return ["only on your turn: not in the entry"] if re.search(r"\b(on|during|it's|of combat on) your turn\b", s) and not re.search(r'your_turn|"sorcery"|"foretell"|"flash_if"', json_of(e)) else []


def zones(t, e):
    """Where a card is put."""
    out = []; s = t.lower(); word = {"battlefield": "battlefield|transformed|into play|persist|undying|lander", "hand": r"\bhands?\b", "top": r"\btop\b|on your library|into your library|second from|third from", "graveyard": "graveyard|mill|surveil"}
    for x, _ in effects(e):
        for k in ("to", "rest"):
            if isinstance(x.get(k), str) and x[k] in word and x["do"] not in ("pump", "damage") and not re.search(word[x[k]], s): out.append(f"{x['do']} to {x[k]}")
    j = json_of(e)
    if "allgy#" in j and not re.search(r"(all|a|each|any|every|target player's|that|single) (single )?graveyards?|graveyards|its owner's graveyard|bestow", s): out.append("all graveyards in place of yours")
    if re.search(r'"[^"]*(?<![a-z])gy(mv)?#', j) and not re.search(r"your graveyard|threshold|delirium|descend|undergrowth|spell mastery|escape|delve|collect evidence|converge|lesson", s): out.append("your graveyard only")
    if "oppgy#" in j and not re.search(r"opponent|don't own", s): out.append("opponents' graveyards")
    return out


def lasts(t, e):
    """A bonus from an effect ends with the turn; one that doesn't is a counter."""
    if any(x["do"] == "pump" for x, _ in effects(e)) and not re.search(r"until|this turn|exalted|prowess|bushido|battle cry|flanking|rampage|melee|undergrowth|saddle|this combat|unearth|dash|afflict|suspend|riot|haste|reinforce|evoke|training|encore|for the turn", t, re.I): return ["a bonus until the end of the turn, which the text doesn't say"]
    return []


def json_of(x):
    import json
    return json.dumps(x, ensure_ascii=False)


AIMS = {"move", "control", "until", "elect", "aim", "aim_trick", "remove", "damage", "tap", "untap", "counters", "borrow", "take_over", "hold", "raise", "revive", "recover", "regrow", "recall", "fight", "bite", "copy_token", "token", "sacrifice", "counter", "put_from_hand", "search", "tutor", "fetch", "exile_from_graveyard", "flicker", "bounce_own", "attacking_token", "copy_of", "sized_token", "amass", "living_weapon", "fight_it", "raise_tapped", "impulse", "dig", "sight", "reveal_take", "turn_over", "mill", "explore", "return_land", "cast_freely", "discard", "each_opp", "target_player", "draw", "reveal_until", "manifest"}
def known(e):
    """ "It" in a spell or an ability of its own: something before it has to have said what (a target of one branch isn't there in the next)."""
    out = []; it = lambda x: "it" in (x.get("to"), x.get("of")) or x.get("who") in ("its_controller", "its_owner")
    def walk(l, had):
        for x in l:
            if not isinstance(x, dict): continue
            if it(x) and not had: out.append(f"{x.get('do')} of what?")
            for k in ("fx", "then", "else"):
                if isinstance(x.get(k), list): walk(x[k], had or x.get("do") in ("aim", "aim_trick", "watch", "times", "target_player", "later", "move", "control", "until"))
            for m in x.get("of") if isinstance(x.get("of"), list) else (): walk(m if isinstance(m, list) else [], had)
            # (in both branches, or here)
            t, o = json_of(x.get("then", "")), json_of(x.get("else", ""))
            if x.get("do") in AIMS or x.get("do") in ("may", "times", "watch", "tally", "as", "choose", "choose_any", "choose_two") or x.get("do") == "if" and any(f'"{a}"' in t for a in AIMS) and any(f'"{a}"' in o for a in AIMS): had = True
    walk(e.get("spell", []), "sac_cost" in e)
    for a in e.get("act", []): walk(a.get("do") if isinstance(a.get("do"), list) else [], bool(set(a) & {"sac_f", "pitch", "gy_exile"}))
    return out


def fighter(t, e):
    """ "Whenever another creature enters, this creature fights": what entered isn't what fights."""
    if re.search(r"\b(it|that creature) fights", t): return []
    return ["it fights"] if any('"fight_it"' in json_of(x.get("do")) and '"self": true' not in json_of(x.get("do")) and '"aim' not in json_of(x.get("do")) and not x["on"].endswith("_self") for x in e.get("trig", [])) else []


def attacked(t, e):
    """ "Attacks a player" (or you) isn't said of an attack on a planeswalker or a battle, "attacks you or a planeswalker you control" not of a battle. (`attack_player` counts only the first kind by itself.)"""
    js = [json_of(x) for x in e.get("trig", []) + [y for l in e.get("lend", []) for y in l.get("trig", [])] if x["on"] in ("attack", "attack_self", "unblocked")]
    s = re.sub(r"\([^)]*\)", "", t); out = []
    for m in re.finditer(r"[Ww]henever [^.,]*?\battacks? (?:a player|you|one of your opponents|an opponent)\b([^.,]*)", s):
        if not js: continue
        want = "not at_battle" if "planeswalker" in m[1] and "battle" not in m[1] else "at_player" if "planeswalker" not in m[1] else ""
        if not any(want in x for x in js): out.append(want)
    return out


def exact(name, raw, t, e, given, script=None):
    """`raw`: the text as it is; `t`: without reminders and with ~ for the name; `given`: the definitions of its tokens."""
    whole = {**e, "tokens": given}; own = str(e)
    out = {"mana cost": costs(raw, t, whole, script), "mana exactly": mana(raw.replace(name, "~"), e), "verb": verbs(t, whole), "sign of counters": counters(t, e), "rounding": rounding(t, e), "tapped": tapped(t, whole), "amount": amounts(raw, t, whole), "size": sizes(raw, t, whole),
           "whose turn": turns(t, e), "timing": timing(t, e), "keyword": keywords(t, whole, ()), "price": costs_other(t, e),
           "whom": whom(t, whole), "event": events(t, whole), "choice": choices(t, e), "condition": conditions(t, whole), "zone": zones(t, whole), "word count": times(t, whole), "whose": owners(t, whole), "it": known(e), "fighter": fighter(t, e), "attacked": attacked(t, e), "phrase": phrases(t, whole), "shape": bare(t, whole), "your turn": on_your_turn(t, whole), "duration": lasts(t, whole)}
    if script: out["target"] = aims(script, e)
    return {k: "; ".join(v) for k, v in out.items() if v}
