#!/usr/bin/env python3
"""The library: every card of a checkout of Forge (GPL-3.0, https://github.com/Card-Forge/forge) for decks that nobody has mapped by hand.

  python3 tools/library.py --forge DIR           makes data/library/ (about a minute) and says what is new, changed or lost
  python3 tools/library.py --forge DIR --diff    only says it (--all: every name)
  python3 tools/library.py --names               asks Scryfall again for the names that cards are printed under in other worlds
  python3 tools/library.py --images              asks Scryfall for pictures of new tokens
  python3 tools/library.py --combos              asks Commander Spellbook for its combos of two cards (40 requests)
  python3 tools/library.py --digital             asks Scryfall for the cards that were never printed (tools/digital.txt: they don't count in tools/forge_gaps.py)
  python3 tools/library.py --card "Sol Ring"     what is in there about a card

tools/refuse.json: cards that the converter would take but that are known to come out wrong, {name: why}: they stay blanks. For what can't be mended at its cause,
above all mistakes in Forge's own scripts.

After a new version of Forge or of tools/from_forge.py: run the first one, then `cargo test`, `node tools/test_deck.mjs`, commit.
Entries made by hand (data/cards) always go first: those cards are in here only with their colours and what a deck builder has to know.

data/library/works.json   cards that tools/from_forge.py converts and the engine reads: [cost, type, "power/toughness", text, colour identity, about, entry];
                          entry 0: made by hand, facts in data/oracle.json if they are there; null: needs none. And the tokens they make.
data/library/parts.json   cards that work but for a line or two (tools/forge_partial.py): the same as in works.json, the missing lines in the entry ("missing": as they are printed), and as in blanks.json the reason;
                          never one that works whole, and never counted as one. "lead": those that are fine as commanders all the same. And the tokens that only they make.
data/library/blanks.json  the others: [cost, type, "power/toughness", 0, colour identity, about, entry, reason]; the entry says what is left of it (`blank`)
data/library/names.json   other names -> name (other faces, names in other worlds), the banned cards, pictures of tokens
data/library/combos.json  pairs of cards that can win or run on without end (https://commanderspellbook.com): only a hint, the page asks whether they are meant
about (0: nothing): c can be a commander, n any number of copies, p kind of partner, x takes an extra turn, l may be mass land denial (as tools/brackets.py asks)
web/deck.js reads these files and makes a deck out of a list.
"""
import argparse, collections, json, os, pathlib, re, subprocess, sys, time, unicodedata, urllib.parse, urllib.request

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from from_forge import COLORS, KEYWORDS, Converter, Forge, Refuse, ROOT, braces, by_hand   # noqa: E402
from forge_cards import NO_CARDS, refused   # noqa: E402
from forge_partial import READ, partial   # noqa: E402
from brackets import LANDS   # noqa: E402

OUT = ROOT / "data/library"
SOURCE = "converted from the card scripts of Forge (https://github.com/Card-Forge/forge, GPL-3.0) by tools/from_forge.py"
NAMES = "names and banned cards from Forge (https://github.com/Card-Forge/forge, GPL-3.0); names in other worlds and pictures of tokens from Scryfall (https://scryfall.com)"
EXTRA = re.compile(r"(?<!they )\btakes? (an|two|three|x) extra turn", re.I)
# what the converter says -> a person's words
WHY = [("double-faced", "it has two faces"), ("two halves", "it is two cards in one"), ("keyword Partner", "a kind of partner that the engine doesn't have"), ("keyword", "the engine doesn't have its keyword"),
       ("number of targets", "its targets are of a kind the engine can't choose"),
       ("number", "it counts something that the engine doesn't"), ("filter", "it asks for cards that the engine can't tell apart"), ("Valid", "it asks for cards that the engine can't tell apart"), ("condition", "it has a condition that the engine doesn't know"),
       ("trigger", "it waits for something that the engine doesn't watch"), ("static", "it changes the rules in a way the engine can't"), ("replacement", "it replaces an event in a way the engine can't"),
       ("effect", "it does something that the engine can't"), ("mana", "its mana has a rule that the engine doesn't know"), ("cost", "its cost is of a kind the engine can't take"), ("unless", "it can be paid off in a way the engine doesn't know"),
       ("target", "its targets are of a kind the engine can't choose"), ("Aura", "it enchants something that the engine can't enchant"), ("token", "it makes a token that the engine doesn't have"),
       ("from ", "it moves cards in a way the engine can't"), ("dig", "it looks through the library in a way the engine can't"), ("pump that lasts", "its bonus lasts longer than the engine can remember"), ("counters", "it uses counters that the engine doesn't have"), ("two kinds", "it uses counters that the engine doesn't have"),
       ("a later part", "its parts depend on each other in a way the engine can't follow"), ("modes", "it has modes of a kind the engine can't choose"), ("counter from", "it counters spells in a way the engine can't"), ("counter", "it uses counters in a way the engine can't"),
       ("PutCounter", "it uses counters in a way the engine can't"), ("as it enters", "something is chosen as it enters that the engine doesn't know"), ("all from", "it moves cards in a way the engine can't"), ("ChangeZone", "it moves cards in a way the engine can't"),
       ("flicker", "it moves cards in a way the engine can't"), ("exile from", "it moves cards in a way the engine can't"), ("Animate", "it changes what something is in a way the engine can't"), ("copy", "it makes a copy of a kind that the engine can't"),
       ("Copy", "it makes a copy of a kind that the engine can't"), ("Clone", "it makes a copy of a kind that the engine can't"), ("card type", "it is a kind of card that the engine doesn't have"), ("discard", "it makes somebody discard in a way the engine can't"),
       ("Discard", "it makes somebody discard in a way the engine can't"), ("damage", "it deals damage in a way the engine can't"), ("DealDamage", "it deals damage in a way the engine can't"), ("Pump", "its bonus is of a kind that the engine can't give"),
       ("wrong", "a check found that it would do something else than it says"), ("engine", "the engine can't read it yet"), ("", "a part of its text isn't understood")]
# what a mana rock or a mana creature costs besides its mana: it stays tapped, has to be paid for as it enters or later on, or needs something else on the table
PRICE = re.compile(r"doesn't untap during|would enter|\bmana of any (one )?color among|^(At the beginning|When (?!you )|Whenever (?!you ))[^\n]*(\bsacrifice (it|this|[A-Z])|damage to you\b|you lose \d)", re.M)
# what was watched in ten copies and lay in hand: a note for whoever builds with it
SELDOM = {"Recoup": "the pilot hardly ever casts it", "Nightmares and Daydreams": "the pilot hardly ever casts it: cards out of an opponent's library are worth nothing to it", "Mystic Speculation": "the pilot hardly ever casts it",
          "Divine Light": "the pilot hardly ever casts it", "Leyline of Sanctity": "the pilot hardly ever casts it from hand; in the opening hand it does begin on the battlefield"}
ZONES = ("Library", "Hand", "Graveyard", "Battlefield", "Exile")


def key(name):
    """What a name is looked up by (the same as in web/deck.js): letters and digits only."""
    s = unicodedata.normalize("NFD", name.lower().replace("æ", "ae").replace("œ", "oe"))
    return re.sub(r"[^a-z0-9]", "", "".join(c for c in s if not unicodedata.combining(c)))


def why(x):
    return next(i for i, (w, _) in enumerate(WHY) if x.what.startswith(w))


def sides(text):
    """The heads of a script's faces."""
    out = []
    for s in text.split("\nALTERNATE\n"):
        d = dict(re.findall(r"^(Name|ManaCost|Types|PT|Colors|Oracle|AlternateMode):(.*)$", s, re.M)); d["K"] = re.findall(r"^K:(.*)$", s, re.M); d["S"] = re.findall(r"^S:(.*)$", s, re.M)
        out.append(d)
    return out


def identity(faces):
    """Colour identity: costs, symbols in the rules (not in reminder text), colour indicators, basic land types."""
    has = set()
    for f in faces:
        has |= set(re.findall("[WUBRG]", f.get("ManaCost", "") if f.get("ManaCost") != "no cost" else ""))
        text = re.sub(r"\([^)]*\)", "", f.get("Oracle", "").replace("\\n", "\n"))
        for m in re.findall(r"\{([^}]+)\}", text): has |= set(re.findall("[WUBRG]", m)) if re.fullmatch(r"[WUBRG2CP/]+", m) else set()
        has |= {COLORS[c.strip()] for c in f.get("Colors", "").split(",") if c.strip() in COLORS}
        has |= {c for t, c in zip(("Plains", "Island", "Swamp", "Mountain", "Forest"), "WUBRG") if "Land" in f.get("Types", "") and t in f["Types"].split()}
    return "".join(c for c in "WUBRG" if c in has)


def about(faces):
    f = faces[0]; types = f["Types"].split(); text = f.get("Oracle", "").replace("\\n", "\n"); out = {}
    # (a Spacecraft has its size at its last station; Grist is a creature everywhere but on the battlefield)
    sized = "PT" in f or any("Station$" in s and "SetPower$" in s for s in f.get("S", [])); elsewhere = any("ExcludeZone$ Battlefield" in s and re.search(r"AddType\$ [^|]*Creature", s) for s in f.get("S", []))
    if "Legendary" in types and ("Creature" in types or "Background" in types or elsewhere or sized and {"Vehicle", "Spacecraft"} & set(types)) or "can be your commander" in text: out["c"] = 1
    if (m := re.search(r"A deck can have (any number of|up to (\w+)) cards named", text)): out["n"] = 1 if not m[2] else {"seven": 7, "nine": 9}.get(m[2], 1)
    for k in f["K"]:
        w = k.split(":")
        if w[0] == "Partner with": out["p"] = "with " + w[1]
        elif w[0] == "Partner": out["p"] = w[1] if w[1:] else "partner"
        elif w[0] in ("Choose a Background", "Doctor's companion"): out["p"] = w[0]
    if "Background" in types: out["p"] = "Background"
    if {"Time", "Lord", "Doctor"} <= set(types): out["p"] = "Doctor"
    every = "\n".join(x.get("Oracle", "") for x in faces).replace("\\n", "\n")
    if EXTRA.search(every): out["x"] = 1
    if LANDS.search(every): out["l"] = 1
    return out or 0


def makes(text, end=""):
    """The mana of the plain abilities "{T}: Add ...": [{"n", "c"}]. `end`: "$" for those without a rule about what it is for."""
    out = []
    for m in re.finditer(r"^\(?\{T\}: Add ([^.\n]*)\.\)?" + end, text, re.M):
        w = m[1]; s = re.findall(r"\{([WUBRGC])\}", w)
        if "any color" in w or "any one color" in w or "commander's color identity" in w: a = {"n": 1, "c": "any"}
        elif not s: continue
        elif " or " in w: a = {"n": 1, "c": "".join(dict.fromkeys(s))}
        elif len(set(s)) == 1: a = {"n": len(s), "c": s[0]}
        else: a = {"n": 1, "c": "".join(dict.fromkeys(s))}
        if a not in out: out.append(a)
    return out


def blank(f, forge):
    """What is left of a card that isn't understood: lands and mana rocks make their mana, a creature is a body, everything else does nothing.
    Never more than the card itself: mana that has a price which nobody would pay here is none, and of a land it is one."""
    types, text = f["Types"].split(), f.get("Oracle", "").replace("\\n", "\n"); e = {"blank": True}
    # (without a cost nobody can cast it: it isn't free)
    if f.get("ManaCost", "no cost") == "no cost" and "Land" not in types: e["needs"] = "no_cost"
    if "Land" in types:
        m = makes(text)
        if not m and (c := "".join(c for t, c in zip(("Plains", "Island", "Swamp", "Mountain", "Forest"), "WUBRG") if t in types)): m = [{"n": 1, "c": c}]
        # (other ways to make mana, and lands that fetch lands: a colour that the deck can use)
        if not m and re.search(r"\bAdd |[Ss]earch your library for [^.]*(land|Plains|Island|Swamp|Mountain|Forest)", text): m = [{"n": 1, "c": "any"}]
        if m: e["mana"] = [dict(a, n=1) for a in m if a["n"] == 1 or a is m[0]]
        if re.search(r"enters (the battlefield )?tapped|[Ss]earch your library", text): e["tapped"] = True
    elif {"Creature", "Artifact", "Enchantment"} & set(types):
        if (m := makes(text, "$")) and not PRICE.search(re.sub(r"\([^)]*\)", "", text)):
            e["mana"] = m
            if re.search(r"^[^.\n]* enters tapped", text, re.M): e["tapped"] = True
    if "Creature" in types:
        k = [w for w in dict.fromkeys(x.lower().replace(" ", "_") for x in f["K"]) if w in KEYWORDS | {"defender"}]
        k = ["cant_attack" if w == "defender" else w for w in k]
        if k: e["kw"] = " ".join(k)
    return e


def facts(f, small=False):
    """[cost, type, size] of a face; a cost that the engine can't take becomes a plain number. `small`: of a blank. A God that is no creature yet is none,
    and nobody is much bigger than his cost: what he would have to pay for that isn't known here."""
    try: cost = braces(f.get("ManaCost", ""))
    except Refuse: cost = "{%d}" % mv(f["ManaCost"])
    try: engine_cost(cost)
    except Refuse: cost = "{%d}" % mv(f["ManaCost"])
    kinds = [w for w in f["Types"].split() if w in ("Legendary", "Basic", "Snow", "Creature", "Land", "Artifact", "Enchantment", "Planeswalker", "Instant", "Sorcery", "Battle", "Kindred", "World")]
    subs = [w for w in f["Types"].split() if w not in kinds]
    if small and "Creature" in kinds and {"Artifact", "Enchantment"} & set(kinds) and re.search(r"(?<!it )\bisn't a creature\b", re.sub(r"\([^)]*\)", "", f.get("Oracle", ""))): kinds.remove("Creature"); return [cost, " ".join(kinds) + (" — " + " ".join(subs) if subs else ""), ""]
    return [cost, " ".join(kinds) + (" — " + " ".join(subs) if subs else ""), small_body(f) if small else body(f)]


def small_body(f):
    if not body(f) or f.get("ManaCost", "no cost") == "no cost": return body(f)
    p, t = map(int, body(f).split("/")); most = mv(f["ManaCost"]) + 1
    return f"{min(p, most)}/{min(t, most)}" if p > most else f"{p}/{t}"


def mv(cost):
    return sum(int(t) if t.isdigit() else 0 if t in ("X", "no", "cost") else 1 for t in cost.split())


def body(f):
    """"power/toughness"; a creature whose size varies is as big as its mana value."""
    if "PT" not in f: return ""
    p, t = (x.strip() for x in f["PT"].split("/")); n = lambda x: int(x) if re.fullmatch(r"-?\d+", x) else None
    if n(p) is None or n(t) is None or n(t) <= 0: v = str(max(1, mv(f.get("ManaCost", "")))); return f"{v}/{v}"
    return f"{p}/{t}"


def engine(req):
    exe = max((p for p in (ROOT / "target/release/podsim", ROOT / "target/quick/podsim") if p.exists()), key=lambda p: p.stat().st_mtime, default=None)   # (the newest)
    if not exe: sys.exit("build the engine first: cargo build --release")
    return json.loads(subprocess.run([exe, "json"], input=json.dumps(req) + "\n", capture_output=True, text=True, check=True).stdout)


def make(root):
    forge, hand = Forge(root), by_hand()
    ours = json.loads((ROOT / "data/oracle.json").read_text(encoding="utf-8"))
    ours = {n: o for n, o in ours.items() if n in hand or not o.get("text") or o["type"].startswith("Basic ")}
    works, parts, blanks, other, no, wrong, texts = {}, {}, {}, {}, {}, refused(), {}
    for p in sorted(forge.cards.rglob("*.txt")):
        if "rebalanced" in p.parts: continue   # (cards of a digital format)
        text = p.read_text(encoding="utf-8")
        faces = sides(text)
        if "Name" not in faces[0] or "Types" not in faces[0] or NO_CARDS & set(faces[0]["Types"].split()): continue
        n, f = faces[0]["Name"].strip(), faces[0]
        if n in works or n in blanks: continue
        for x in faces[1:]:
            if x.get("Name"): other.setdefault(x["Name"].strip(), n)
        for w in re.findall(r"^Variant:[^:\n]*:FlavorName:(.+)$", text, re.M): other.setdefault(w.strip(), n)
        col, ab = identity(faces), about(faces)
        if n in ours: works[n] = ["", "", "", "", col, ab, 0]; continue
        # (made by hand, but no deck here has had it: the facts are Forge's)
        if n in hand: works[n] = [*facts(f), f.get("Oracle", "").replace("\\n", "\n"), col, ab, 0]; continue
        try:
            if n in wrong: raise Refuse("wrong", wrong[n])
            e, o = forge.convert(n) if forge.script(n) == text else forge.convert_text(n, text)
        except Refuse as x: no[n] = x; texts[n] = text
        except Exception as x: no[n] = Refuse("unexpected form", repr(x))
        else:
            pt = f'{o["power"]}/{o["toughness"]}' if "power" in o else ""
            if n in SELDOM: e = e | {"play": "; ".join(x for x in (e.get("play"), SELDOM[n]) if x)}
            works[n] = [o["cost"], o["type"], pt, o["text"], col, ab, None if o["type"].startswith("Basic ") or not o["text"] and not set(e) & {"adventure_half", "back"} else e]
            continue
        blanks[n] = (f, col, ab)
    # those that lack only a line or two. After all others: their tokens keep their names
    for n, text in texts.items():
        if n in wrong: continue
        try: e, o = partial(forge, n, text)
        except Refuse: continue
        f, col, ab = blanks.pop(n); parts[n] = [o["cost"], o["type"], f'{o["power"]}/{o["toughness"]}' if "power" in o else "", o["text"], col, ab, e, why(no[n])]
    if (odd := [n for l in ("no", "yes", "lead") for n in READ[l] if n in works or n not in parts and (l != "no" or n not in texts)]): sys.exit(f"tools/partial.json names cards that work whole now, or aren't partial: {odd}")
    # what the engine can't read after all
    maps = [[p.stem, p.read_text(encoding="utf-8")] for p in sorted((ROOT / "data/cards").glob("*.json"))]
    r = engine({"check": {"maps": maps, "with": json.dumps({"tokens": forge.new, "cards": {n: c[6] for n, c in [*works.items(), *parts.items()] if c[6]}})}})
    if "error" in r: sys.exit(r["error"])
    bad = dict(r["refused"])
    by_file = {n: sides(forge.script(n)) for n in bad if n in works}
    for n, faces in by_file.items(): blanks[n] = (faces[0], works[n][4], works[n][5]); no[n] = Refuse("engine", bad[n]); del works[n]
    for n in [n for n in bad if n in parts]: blanks[n] = (sides(forge.script(n))[0], *parts.pop(n)[4:6])
    tokens = {n: t for n, t in forge.new.items() if n not in bad}
    out = {}
    for n, (f, col, ab) in sorted(blanks.items()):
        out[n] = [*facts(f, True), 0, col, ab, blank(f, forge), why(no[n])]
    # cards of ours that Forge doesn't have
    for n in sorted(set(ours) - set(works) - set(out)):
        o = ours[n]; f = dict(Name=n, ManaCost=re.sub(r"[{}]", " ", o.get("cost", "")), Types=o["type"].replace("— ", ""), Oracle=o.get("text", ""), K=[])
        if "power" in o: f["PT"] = f'{o["power"]}/{o["toughness"]}'
        works[n] = ["", "", "", "", identity([f]), about([f]), 0]
    used = set()
    def walk(x):
        if isinstance(x, dict): [walk(v) for v in x.values()]
        elif isinstance(x, list): [walk(v) for v in x]
        elif isinstance(x, str) and x in tokens and x not in used: used.add(x); walk(tokens[x])
    walk([c[6] for c in works.values()]); mine = set(used); walk([c[6] for c in parts.values()])
    if (gone := [n for n in wrong if n in works or n not in blanks]): sys.exit(f"tools/refuse.json names cards that aren't refused: {gone}")
    commit = subprocess.run(["git", "-C", root, "log", "-1", "--format=%H %cs"], capture_output=True, text=True).stdout.split()
    banned = re.search(r"^Banned:(.*)$", (forge.root / "forge-gui/res/formats/Casual/Commander.txt").read_text(encoding="utf-8"), re.M)[1].split("; ")
    keys = {key(n) for n in [*works, *parts, *out]}
    names = {k: v for k, v in other.items() if key(k) not in keys}
    return dict(sorted(works.items())), dict(sorted(parts.items())), out, {n: tokens[n] for n in sorted(mine)}, {n: tokens[n] for n in sorted(used - mine)}, dict(sorted(names.items())), sorted(b.strip() for b in banned if b.strip() in works or b.strip() in parts or b.strip() in out), commit   # (conspiracies are no cards of a deck)


def engine_cost(c):
    """The engine takes one kind of hybrid mana and no {2/W}."""
    h = set(re.findall(r"\{(\w/\w)\}", c))
    if len(h | ({"C"} if "{C}" in c else set())) > 1 or any(x[0] == "2" for x in h): raise Refuse("mana symbol", c)


def lines(d):
    """An object with one entry a line, so that a change is a changed line."""
    j = lambda x: json.dumps(x, ensure_ascii=False, separators=(",", ":"))
    return "{\n" + ",\n".join(f"{j(k)}:{j(v)}" for k, v in d.items()) + "\n}"


def read(name):
    p = OUT / f"{name}.json"
    return json.loads(p.read_text(encoding="utf-8")) if p.exists() else {}


def write(works, parts, blanks, tokens, others, faces, banned, commit):
    OUT.mkdir(exist_ok=True)
    j = json.dumps
    (OUT / "works.json").write_text(f'{{"source":{j(SOURCE)},"forge":{j(commit)},\n"tokens":{lines(tokens)},\n"cards":{lines(works)}}}\n', encoding="utf-8")
    (OUT / "parts.json").write_text(f'{{"source":{j(SOURCE)},"forge":{j(commit)},\n"lead":{j(sorted(READ["lead"]), ensure_ascii=False)},\n"tokens":{lines(others)},\n"cards":{lines(parts)}}}\n', encoding="utf-8")
    (OUT / "blanks.json").write_text(f'{{"source":{j(SOURCE)},"forge":{j(commit)},\n"why":{j([w for _, w in WHY], ensure_ascii=False)},\n"cards":{lines(blanks)}}}\n', encoding="utf-8")
    write_names(read("names") | dict(faces=faces, banned=banned))


def write_names(d):
    (OUT / "names.json").write_text("{" + f'"source":{json.dumps(NAMES)},\n' + ",\n".join(f'"{k}":{lines(d.get(k, {})) if k != "banned" else json.dumps(d.get(k, []), ensure_ascii=False)}' for k in ("faces", "worlds", "banned", "tokens")) + "}\n", encoding="utf-8")


def diff(works, parts, blanks, tokens, every):
    """Against the library that is there."""
    a, p, b = (read(k).get("cards", {}) for k in ("works", "parts", "blanks")); b = p | b; blanks = parts | blanks
    if not a: return
    old_tokens = read("works").get("tokens", {})
    told = {"new cards that work": [n for n in works if n not in a and n not in b], "new cards that don't": [n for n in blanks if n not in a and n not in b],
            "now they work": [n for n in works if n in b], "now they work but for a line": [n for n in parts if n not in p and n in b], "no longer even partly": [n for n in p if n in blanks and n not in parts], "LOST, they no longer work": [n for n in blanks if n in a], "gone": [n for n in [*a, *b] if n not in works and n not in blanks],
            "changed": [n for n in works if n in a and json.loads(json.dumps(works[n])) != a[n]], "changed among those that don't": [n for n in blanks if n in b and (n in p) == (n in parts) and json.loads(json.dumps(blanks[n])) != b[n]], "tokens new or changed": [n for n in tokens if json.loads(json.dumps(tokens[n])) != old_tokens.get(n)]}
    for k, l in told.items():
        if l: print(f"{k}: {len(l)}\n  {'; '.join(l if every else l[:12])}{'' if every or len(l) < 13 else ' ...'}")
    if not any(told.values()): print("nothing has changed")


def ask(url, body=None):
    time.sleep(0.5 if body else 0.12)
    H = {"User-Agent": "podsim/0.1", "Accept": "application/json", "Content-Type": "application/json"}
    try: return json.load(urllib.request.urlopen(urllib.request.Request(url, data=body and json.dumps(body).encode(), headers=H), timeout=60))
    except urllib.error.HTTPError as e:
        if e.code == 404: return {"data": []}
        if e.code != 429: raise
        time.sleep(max(60, int(e.headers.get("Retry-After") or 0)))
        return ask(url, body)


def worlds():
    """Names that cards are printed under in other worlds (Scryfall's flavor_name)."""
    url, out = "https://api.scryfall.com/cards/search?" + urllib.parse.urlencode({"q": "has:flavorname", "unique": "prints"}), {}
    while url:
        d = ask(url)
        for c in d["data"]:
            n = c["name"].split(" // ")[0]
            for f in (c, *c.get("card_faces", [])[:1]):
                if f.get("flavor_name"): out[f["flavor_name"].split(" // ")[0]] = n
        url = d.get("next_page")
    cards = read("works").get("cards", {}) | read("parts").get("cards", {}) | read("blanks").get("cards", {})
    if cards: out = {k: n for k, n in out.items() if n in cards}   # (tokens have such names, too)
    if len(out) < 100: sys.exit(f"only {len(out)} names: not taken over")
    write_names(read("names") | dict(worlds=dict(sorted(out.items())))); print(len(out), "names")


def digital():
    """Cards that exist on screens only."""
    url, out = "https://api.scryfall.com/cards/search?" + urllib.parse.urlencode({"q": "-in:paper -t:token -legal:commander", "unique": "cards"}), set()
    while url: d = ask(url); out |= {c["name"].split(" // ")[0] for c in d["data"]}; url = d.get("next_page")
    if len(out) < 300: sys.exit(f"only {len(out)} cards: not taken over")
    (ROOT / "tools/digital.txt").write_text("\n".join(sorted(out)) + "\n", encoding="utf-8"); print(len(out), "cards")


def combos():
    url, out = "https://backend.commanderspellbook.com/variants/?" + urllib.parse.urlencode({"limit": 100, "q": "cards=2 legal:commander"}), set()
    cards = read("works")["cards"] | read("parts")["cards"] | read("blanks")["cards"]
    while url:
        d = ask(url); time.sleep(0.7)
        for v in d["results"]:
            c = sorted({x["card"]["name"].split(" // ")[0] for x in v["uses"]})
            if len(c) == 2 and not v.get("requires") and all(n in cards for n in c): out.add(tuple(c))
        url = d.get("next")
    if len(out) < 1000: sys.exit(f"only {len(out)} combos: not taken over")
    write_combos(out); print(len(out), "pairs")


def write_combos(pairs):
    (OUT / "combos.json").write_text('{"source":"https://commanderspellbook.com",\n"pairs":[\n' + ",\n".join(json.dumps(p, ensure_ascii=False) for p in sorted(pairs)) + "\n]}\n", encoding="utf-8")


def images():
    """A picture for each token of the library: [Scryfall's id, artist]. Only new ones are looked up."""
    d = read("names"); have = d.get("tokens", {}); tokens = read("works")["tokens"] | read("parts")["tokens"]; ours = json.loads((ROOT / "data/images.json").read_text())
    # (other faces and halves of cards are pictures of those cards)
    front = {n: d["faces"][n] for n in tokens if n in d.get("faces", {}) and n not in ours}; have = {n: v for n, v in have.items() if n in tokens and n not in front}; want = sorted(set(front.values()))
    cards = {c["name"].split(" // ")[0]: c for k in range(0, len(want), 75) for c in ask("https://api.scryfall.com/cards/collection", {"identifiers": [{"name": n} for n in want[k:k + 75]]})["data"]}
    for n, f in front.items():
        if (c := cards.get(f)): have[n] = [c["id"], c.get("artist", ""), *(["back"] if "image_uris" not in c and [x["name"] for x in c["card_faces"]].index(n) else [])]
    for n, t in tokens.items():
        if n in have or n in ours or not any(k in t["type"] for k in ("Token", "Creature", "Artifact", "Enchantment", "Land")): continue
        kind = t["type"].split("— ")[-1].split() if "—" in t["type"] else [n.split()[0]]
        q = "is:token -is:digital " + " ".join(f"t:{k}" for k in kind); pt = f' pow={t["pt"][0]} tou={t["pt"][1]}' if "pt" in t else ""
        col = " c=" + (t.get("colors") or "c").lower() if "Creature" in t["type"] else ""
        for query in dict.fromkeys((q + pt + col, q + pt, q + col, q)):
            r = ask("https://api.scryfall.com/cards/search?" + urllib.parse.urlencode({"q": query, "order": "released"}))
            if r["data"]: have[n] = [r["data"][0]["id"], r["data"][0].get("artist", "")]; break
    write_names(d | dict(tokens=dict(sorted(have.items())))); print(f"{len(have)} pictures for {len(tokens)} tokens")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--forge", default=os.environ.get("FORGE", "")); ap.add_argument("--card")
    for k in ("diff", "all", "names", "images", "combos", "digital"): ap.add_argument("--" + k, action="store_true")
    a = ap.parse_args()
    if a.names: return worlds()
    if a.images: return images()
    if a.combos: return combos()
    if a.digital: return digital()
    if a.card:
        for k in ("works", "parts", "blanks"):
            if (c := read(k)["cards"].get(a.card)): return print(k, json.dumps(c, ensure_ascii=False, indent=1))
        return print("not in the library")
    if not a.forge: ap.error("--forge DIR: a checkout of Forge")
    works, parts, blanks, tokens, others, faces, banned, commit = make(a.forge)
    mine = sum(c[6] == 0 for c in works.values())
    print(f"Forge {commit[0][:10]} of {commit[1]}: {len(works) + len(parts) + len(blanks)} cards; {len(works) - mine} converted whole, {mine} made by hand, {len(parts)} but for a line or two, {len(blanks)} don't work yet; {len(tokens)} tokens, {len(others)} only of partial cards")
    diff(works, parts, blanks, tokens, a.all)
    if not a.diff: write(works, parts, blanks, tokens, others, faces, banned, commit); print({p.name: f"{p.stat().st_size // 1024} KB" for p in sorted(OUT.iterdir())})


if __name__ == "__main__":
    main()
