#!/usr/bin/env python3
"""Does the entry of a converted card say what its text says? Compares words and numbers of the two, over the whole library: every number, "another", "nontoken",
whose permanents, "up to", "each", "once each turn", zones, durations, colours, types; and exactly (tools/forge_exact.py): costs in mana with their colours, how much
mana is made, prices, verbs, amounts, sizes, whose turn, timing, targets that have to be there. A difference is a question, not yet a mistake: read the card.

  python3 tools/forge_text.py --forge DIR              what isn't known yet (about a minute); an error if there is any
  python3 tools/forge_text.py --forge DIR --new [C]    only cards that are new, or have another entry, since commit C (HEAD): after each new part
  python3 tools/forge_text.py --forge DIR "Card" ...   these cards, known or not
  python3 tools/forge_text.py --forge DIR --rule NAME  every card that this rule names, with its text and entry
  python3 tools/forge_text.py --forge DIR --count      how many each rule names
  python3 tools/forge_text.py --forge DIR --accept     puts what is there now on the list of known ones (after reading it!)

tools/forge_text_known.json: {rule: {card: fingerprint of its entry}}. What is on it has been looked at, or stood in the library before this check was made. When the
entry changes, the question is asked again.
"""
import argparse, collections, json, multiprocessing, os, pathlib, re, sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
import from_forge as X   # noqa: E402
import forge_cards         # noqa: E402
import forge_exact         # noqa: E402

KNOWN = pathlib.Path(__file__).with_name("forge_text_known.json")
WORDS = dict(zip("one two three four five six seven eight nine ten eleven twelve thirteen fifteen twenty".split(), [*range(1, 14), 15, 20]))
TIMES = {"twice": 2, "three times": 3, "double": 2, "triple": 3, "second": 2, "third": 3, "fourth": 4, "fifth": 5}


def plain(text, name):
    """The rules without reminders, and without the card's name."""
    t = re.sub(r"\([^)]*\)", "", text).replace("ouble strike", "oublestrike")
    t = re.sub(r"the player or planeswalker (it|that creature)( is|'s) attacking", "that player", t)
    t = re.sub(r"\b([Tt])his (enchantment|artifact|creature|land|Aura|Equipment|Vehicle)\b", "~", t)
    for n in sorted({name, name.split(",")[0], name.split(" // ")[0]}, key=len, reverse=True): t = t.replace(n, "~")
    return t


def numbers_in_text(t):
    """Every number that the text names, costs in mana apart; the numbers of a power and toughness, too."""
    # ("add {C}{C}{C}" is three)
    runs = {len(re.findall(r"\{", m)) for m in re.findall(r"(?:[Aa]dds?|gets?|[Pp]ay) ((?:\{[WUBRGCE]\})+)", t)}
    t = re.sub(r"\{[^}]*\}", " ", t); out = runs | {int(x) for x in re.findall(r"\d+", t)}
    low = t.lower()
    out |= {v for w, v in WORDS.items() if re.search(rf"\b{w}\b", low)} | {v for w, v in TIMES.items() if re.search(rf"\b{w}\b", low)}
    return out


def flat(x):
    """The strings and numbers of an entry that are rules; the engine's own hints aside."""
    if isinstance(x, dict):
        for k, v in x.items():
            if k in ("value", "note", "play", "prize", "helps", "harm", "own", "plain", "colors", "cost"): continue
            yield k; yield from flat(v)
    elif isinstance(x, list):
        for v in x: yield from flat(v)
    else: yield x


def numbers_in_entry(e, tokens):
    out = set()
    # (a Siege: its defense isn't in the text)
    if e.get("siege"): e = {k: v for k, v in e.items() if k != "charges"}
    for x in flat(e):
        if isinstance(x, bool): continue
        if isinstance(x, (int, float)): out.add(abs(int(x)))
        elif isinstance(x, str) and x not in tokens: out |= {int(n) for n in re.findall(r"(?<![\w{/])\d+(?![}/])", re.sub(r"\{[^{}]*[WUBRGCXE/][^{}]*\}|\{\d+\}", " ", x))}
        elif x in tokens: out |= {int(n) for n in re.findall(r"\d+", x)} | {abs(int(n)) for n in tokens[x].get("pt", [])}
    return out


# name: (what the text says, what the entry has to have then); "<": also the other way round
RULES = {
    "another": (r"\b(another|other)\b(?! than| types\b| land types\b)", r"\bother\b|others_max|\bnotit\b|\"do\": \"(aim|fight|bite)|beside|rest|opp|look|each_other|not_src", ""),
    "other without the word": (r"\b(devour|another|others?|each other|except|it|~|this|exalted|battle cry|evolve|mentor|training|graft)\b|[Uu]nless you control", r"\bother\b", "only back"),
    "nontoken": (r"\bnontoken\b|\bcard is put into|except for [^.]*tokens", r"\bnontoken\b", "<"),
    "token only": (r"\btokens?\b|populate", r"(?<!non)\btoken\b(?!\")", "only back"),
    "an opponent's": (r"\b(an opponent controls|your opponents control|you don't control|defending player controls|that player controls)\b", r"\b(opp|theirs|at_opp|that_player|opps?|defending|targeted)\b|bite|fight|goad|not that_is_you|<= 0|opp_|harm|target_opp|each_opp|opps_|\"land_opp|evade", ""),
    "opponents without the word": (r"opponent|you don't control|defending player|don't own|player|another|other", r"\bopp\b", "only back"),
    "you control": (r"\byou control\b", r"tap_f|sac_f|sac_cost|\byou\b|\"who\"|mine|tribe|creatures|lands|legend|artifacts|domain|devotion|newcomers|enter_with|raiders|protect|bearer|delirium|affinity|opps_more|twice", ""),
    "yours without the word": (r"\b(you|your|exalted|evolve|prowess|extort|graft|affinity|sacrifice|populate|devour|cascade|training|modular|mentor|soulshift|melee|squad)\b", r"\byou\b", "only back"),
    "once each turn": (r"only once each turn|triggers only once", r"\bonce\b|limit", ""),
    "once without the word": (r"bushido|once (each|a) turn|only once|first time|becomes blocked|{T}|for the first|one or more|the (first|second)", r"\"once\"", "only back"),
    "as a sorcery": (r"only as a sorcery|[Aa]ctivate only during your turn|any time you could cast a sorcery", r"\bsorcery\b|your_turn|loyalty|level|stage", ""),
    "combat damage": (r"deals combat damage", r"hit|combat|dealt|damaged|damage", ""),
    "from a graveyard": (r"\bfrom (your|a|their|an opponent's|target player's|any|all) graveyards?\b", r"regrow|raise|recover|recall|revive|graveyard|return_dead|cast_freely|gy|flashback|unearth|encore|exile_from|disturb|escape|embalm|eternal|retrace|scavenge|from_gy|jump|aftermath|reanimate|come_back|permits", ""),
    "search": (r"\bsearch(es)? (your|their|that|his|target)", r"bury|tutor|fetch|search|find|cycle_to|ramp|land_from", ""),
    "library": (r"\blibrary\b", r"\"take|sight|rearrange|recall|bury|tutor|fetch|search|look|mill|top|library|scry|surveil|dig|reveal|impulse|exile|shuffle|cascade|discover|cycle_to|draw|tuck|hideaway|explore|find|under|learn|bottom|connive|manifest|sift|gather|turn_over|until|foretell|deck|goes|flip|miracle", ""),
    "discard": (r"\bdiscards?\b", r"discard|pitch|loot|rummage|wheel|connive|hand", ""),
    "hand": (r"\bto (its|their) owner's hands?\b|\bto your hand\b", r"bounce|regrow|recall|hand|return|recover|buyback", ""),
    "exile": (r"\bexiles?\b(?! it instead)", r"exil|falls|shuns|flicker|blink|remove|cast_freely|impulse|hide|void|foretell|unearth|suspend|encore|escape|disturb|flashback|embalm|cascade|discover|adventure|delve|banish|play|gy|scavenge|tax", ""),
    "destroy": (r"\bdestroys?\b", r"destroy|remove|wrath|sweep|fight", ""),
    "sacrifice": (r"\bsacrifices?\b", r"sac|remove|edict|token|leave|exploit|devour|cumulative|echo|keep_for", ""),
    "untap": (r"\buntap\b", r"borrow|untap|arbor|wake|seedborn", ""),
    "tap": (r"\btap (target|up to|all|each|it|that)\b", r"\btap", ""),
    "enters tapped": (r"~ enters tapped", r"tapped|pay_untapped", ""),
    "until end of turn": (r"until end of turn|this turn", r"pump|stays|shape|eot|animate|until|turn|temp|grant|steal|take|impulse|prevent|fog|unblockable|kw|double|cast|play|wear|regenerate|landfall|haste|gain_control|evade|lend|later|soon|died|deaths|entered|drawn|life_gained|graved|copy|become|mana|raid|newcomers|gained|attacked|expend|protect|no_untap|flashback|second|hush|calm|veil|magecraft|delay|swap|it_is|ability|triple|burn|exert|fight|trick|storm|spells|life_lost|hurt|settled|calm|left#|no_block|ticks", ""),
    "next turn": (r"until your next turn|next turn", r"next|until|goad|guise|detain|stun|exert|later|soon|impulse|turn|tap|freeze|suspect|lock|frozen|awake|numb|hold|hush|extra", ""),
    "each opponent": (r"\beach opponent\b", r"not your_turn|exile_graveyards|opp|each|foes|drain", ""),
    "each player": (r"\beach player\b", r"each|all|every|any_|player|wheel|everyone", ""),
    "target player": (r"\btarget player\b", r"player|who|to|opp|you", ""),
    "target opponent": (r"\btarget opponent\b", r"opp", ""),
    "opponent only": (r"opponent|player", r"\b(target_opponent|each_opponent|opponents|each_opp|target_opp)\b", "only back"),
    "any target": (r"\bany target\b", r"any_target|divide|split|any", ""),
    "may": (r"\byou may (?!cast|play|pay|look|choose|spend|activate|put a land card|have a |have up|only)|\bup to one\b", r"may|\"pay\"|opt|rummage|pitch|copy_spell|clone|draw|sight|dig|mill_take|_unless|pay_untapped|exert|token|counters|sac_self_then|enter_with|unless|cycle_do|life|choose|search|tutor|put_from_hand|\"other\": \{", ""),
    "if": (r"(?!if it's black)(?<!only )\bif (you|a|an|it|that|there|no|the|~)\b", r"\"if\"|\"c\"|falls|growth|twice|_double|needs|did|unless|may|pay|if |kicker|less|instead|watch|x >=|evoke|other|until|then|clash|flashback|escape|return_dead|die|impulse|it_is|_unless|discover|cascade|damage|times|exile|sorcery|once|replace|trick|flash|\"rest\"|life_bonus|gain_times|twice", ""),
    "unless": (r"\bunless\b", r"unless|pay|tax|counter|if|less|cumulative|keep_for|ward|echo", ""),
    "counter target": (r"\bcounter target\b", r"counter", ""),
    "copy": (r"\bcop(y|ies)\b", r"cop|clone|mirror|storm|replicate|populate|demonstrate|token|magecraft|embalm|eternal|myriad|squad|offspring|encore|conspire|twin|casualty|double", ""),
    "for each": (r"\bfor each\b|\bequal to\b|where X is|\bX is\b", r"attack_tax|drain|ticks|same_type|bite|fight|#|\bx\b|per|count|half|amount|life|hand|each|\.|charge|devotion|domain|deaths|_mv|drawn|opps|energy|experience|less|landed|raiders|counters|converge|party|remove|damage|cast|done|did|commander|draw|sac|spells|mana_spent|grown|newcomers|double|kicked", ""),
    "protection": (r"\bprotection from\b", r"prot", ""),
    "draw": (r"\bdraws? (a|two|three|four|five|six|seven|that many|X|cards)\b", r"draw|instead|wheel|loot|connive|explore|investigate|cycle|learn|rummage|keep|clue", ""),
    "gain life": (r"\bgains? (\d+|X|that much|life|half) ?(life)?\b", r"life|drain|gain|extort|lifelink", ""),
    "lose life": (r"\bloses? (\d+|X|that much|half) ?(life)?\b", r"life|drain|lose|extort", ""),
}
COLOURS = {c: (rf"(?<!\w)(non)?{c}\b(?! mana)", rf"\b(non)?{c}\b") for c in ("white", "blue", "black", "red", "green", "colorless", "multicolored")}
KINDS = {k: (rf"\b{k}s?\b", rf"\b{k}\b") for k in ("noncreature", "nonland", "nonartifact", "nonbasic", "legendary", "planeswalker", "instant", "sorcery", "artifact", "enchantment", "attacking", "blocking", "equipped", "enchanted", "commander", "modified")}
KINDS["legendary"] = (KINDS["legendary"][0], r"\blegendary\b|\"legend|common"); KINDS["commander"] = (r"(?<!color in your )(?<!~ can be your )\bcommanders?\b(?!'s color)", r"commander|\"leader"); KINDS["nonbasic"] = (KINDS["nonbasic"][0], r"nonbasic|not it_is land basic")
KINDS["enchanted"] = (KINDS["enchanted"][0], r"\benchanted\b|equip|bearer|aura"); KINDS["equipped"] = (KINDS["equipped"][0], r"\bequipped\b|equip|bearer")
KINDS["attacking"] = (KINDS["attacking"][0], r"\battacking\b|fighting|raise_tapped|raiders|on\": \"attack|hit|attackers"); KINDS["blocking"] = (KINDS["blocking"][0], r"\bblocking\b|fighting")
KINDS["planeswalker"] = (r"\btarget planeswalkers?\b|\bplaneswalkers? (spell|card|you)", r"\bplaneswalker\b"); KINDS["sorcery"] = (KINDS["sorcery"][0], r"\bsorcery\b|magecraft")
KINDS["instant"] = (KINDS["instant"][0], r"\binstant\b|magecraft")
COLOURS["red"] = (COLOURS["red"][0], r"\b(non)?red\b|from_red")
# (Equipment that protects from colours: "prot": "UR")
for c, l in zip(("white", "blue", "black", "red", "green"), "WUBRG"): COLOURS[c] = (COLOURS[c][0], COLOURS[c][1] + rf"|\"prot\": \"[WUBRG]*{l}")


def questions(name, text, e, tokens, faces=()):
    """The rules that text and entry don't agree on: {rule: what}."""
    t = plain(text, name); out = {}; e = {**e, "faces": [tokens[f] for f in faces if f in tokens]}
    s = json.dumps({k: v for k, v in e.items() if k not in ("note", "play", "value")}, ensure_ascii=False)
    for k in tokens: s = s.replace(f'"{k}"', '"TOKEN"')
    # (a cost never asks for the card itself: that is an ability of its own; a second cost is called "other")
    s = re.sub(r'"permits": \[[^]]*\]', lambda m: re.sub(r" ?\bnonland\b", "", m[0]).replace('"once": true', '"each turn"'), s)
    bare = re.sub(r'"(sac_f|tap_f)": \{[^}]*\}|"other": \{|"on": "(block|buried)"[^]]*', "", s); given = " ".join(json.dumps(tokens[k]) for k in tokens if f'"{k}"' in json.dumps(e, ensure_ascii=False))
    for r, (said, has, how) in RULES.items():
        a, b = re.search(said, t, re.I), re.search(has, bare if how == "only back" else s)
        # (what a token has stands in the card's text in quotes)
        if a and not b: b = re.search(has, given)
        if how != "only back" and a and not b: out[r] = a[0]
        if how and b and not a: out[r] = f"entry has {b[0]}"
    low = t.lower()
    for c, (said, has) in {**COLOURS, **KINDS}.items():
        a, b = re.search(said, low), re.search(has, s) or re.search(said.replace("(?<!\\w)", ""), low) and re.search(has, given)
        # (tokens and shapes have colours of their own)
        if a and not b and not (c in COLOURS and re.search(rf"\b{c}\b[^.]*\b(tokens?|becomes|in addition)\b|(becomes|is|are) (a )?[^.]*\b{c}\b|all colors", low)) and not (c in ("legendary", "artifact", "enchantment") and (given or re.search(rf"\b{c}\b[^.]*\btokens?\b", low))): out[c] = a[0]
        if c == "attacking" and re.search(r"mentor|training|attacks?\b", low) or c == "artifact" and "modular" in low: continue
        if c == "nonartifact" and "any_abil" in s: continue
        if c in ("enchanted", "equipped", "attacking"): b = re.search(rf"\b{c}\b", s)
        if b and not a and not (c == "sorcery" and re.search(r"sorcery|during your turn|noncreature|outlast|unearth|suspend|encore|transmute|class|level|scavenge|eternalize|embalm", t.lower())) and not (c in ("legendary", "artifact") and re.search("historic", t.lower())) and not (c in ("artifact", "enchantment", "noncreature", "nonartifact", "planeswalker") and re.search("permanent|affinity|intimidate|fear|prowess|noncreature|spell|card|except by|historic", low)): out[c + " without the word"] = b[0]
    if (m := mana(text.replace(name, "~"), e)): out["mana"] = m
    said, has = numbers_in_text(t), numbers_in_entry(e, tokens)
    # (two targets can be two effects, one after the other; "your second card", "power 2 or less", dice that begin at 10)
    many = max((s.count(w) for w in ('"aim', '"remove"', '"damage"', '"counters"', '"tap"', '"regrow"', '"revive"', '"pump"', '"mana"')), default=0)
    has |= {int(a) + int(b) for a, b in re.findall(r"(\d+) \+ (\d+) if ", s)} | ({4} if "delirium" in s else set()) | {int(n) + 1 for n in re.findall(r"<= (\d+)", s) if "keep_for" not in s} | {int(n) for n in re.findall(r"\{(\d+)E\}", s)}
    if "keep_for" in s or '"add_mana"' in s: many = max(many, 5)
    if '"roll' in s: has |= {n - 1 for n in has} | {20}
    if (m := {n for n in said - has if n > 1 and n > many and not (n == 2 and re.search(r"second_|evade_small", s)) and not re.search(rf"\b{n}/{n}\b", s)}): out["number in the text only"] = sorted(m)
    # (more than 4 is 5 or more, a land that isn't counted itself)
    has -= {99} | ({2} if re.search("Morph|For Mirrodin|Reclusive", t) else {5} if "Ravenous" in t else set()) | {e.get("loyalty", 0)} | {int(n) for n in re.findall(r"\{(\d+)\}", t)} | {n for f in faces if f in tokens for n in [*tokens[f].get("pt", []), tokens[f].get("loyalty", 0)]}
    if "Transmute" in t or "Saga" in s: has = set()
    # (either 5 or 3: "3 + 2 if"; dice)
    if (m := {n for n in has - said if n > 1 and n - 1 not in said and n + 1 not in said and not re.search(rf"\b{n} if |-{n} if |\\+ {n}\b", s) and '"roll' not in s}): out["number in the entry only"] = sorted(m)
    return out


def mana(text, e):
    """The plain "{T}: Add ..." of the text that the entry doesn't have, and how much of each colour that is."""
    from library import makes
    text = "\n".join(re.sub(r"\([^)]*\)", "", l) if not l.startswith("(") else l for l in text.split("\n")); out = []
    have = [a for x in (e, *e.get("faces", [])) for a in x.get("mana", [])]
    for m in makes(text):
        # (any colour takes in the others; "H" is the chosen one, "opp" what others' lands make)
        fits = lambda a: (a.get("c") in ("any", "opp") and m["c"] != "C" if m["c"] == "any" or a.get("c") in ("any", "opp") else set(m["c"]) <= set(a.get("c", ""))) and (a.get("n", 1) >= m["n"] or set(a) & {"count", "per_charge"})
        if not any(map(fits, have)) and '"add_mana"' not in json.dumps(e): out.append(f'{m["n"]} of {m["c"]}')
    return out


def facts(forge, c, tokens=None):
    """(entry with its faces, facts, the whole text, {rule: what}) of a card as the converter has it now."""
    script = forge.script(c); e, o = forge.convert(c); tokens = tokens or forge.new | {k: v for k, v in forge.have.items() if "Card" not in v}
    text = o["text"] + "".join("\n" + v.split(":", 1)[1].replace("\\n", "\n") for v in re.findall(r"^Oracle:.*$", script, re.M)[1:])
    if (m := re.search(r"^CopyFaceFrom:(.*)$", script, re.M)): text += "\n" + forge.convert(m[1].strip())[1]["text"].replace(m[1].strip(), c)
    return e, o, text, ask(c, text, e, tokens, script)


def as_read(x):
    """What src/moves.rs does, in the words that the rules know."""
    do = x.get("do")
    if do == "move":
        x = dict(x); z, to = x["from"], x["to"]
        said = ["regrow" if "graveyard" in z else "", "graveyard" if "graveyard" in z else "", {"hand": "return recover hand", "exile": "exile", "kept": "exile", "battlefield": "revive", "discard": "discard", "graveyard": "bury"}.get(to, "library"), "exile" if x.get("rest") == "exile" else ""]
        if "library" in z:
            said += ["look mill library reveal"] if "top" in x else ["search library"]
            # (who searches needn't find anything)
            if "top" not in x: x.pop("may", None)
            elif "f" in x or x.get("may"): x["if"] = "the card"
        x["as"] = " ".join(filter(None, said))
        if x.get("n") == 99: x["n"] = "any number"; x["may"] = True
    elif do == "until": x = {**x, "as": "library reveal"}
    elif do == "parcel": x = {**x, "as": "search library", **({} if x.get("mine") else {"who": "opp"})}
    elif do == "elect": x = {**x, "f": " | ".join(f + (" you" if x.get("own") and x.get("who", "you") == "you" else "") for f in x["f"].split(" | ")), "as": "aim each_player", **({"may": True} if x.get("least", 1) != x.get("n", 1) else {})}
    elif do == "modes": x = {**x, "do": "choose_any", "as": "may"}
    elif do == "dress": x = {k: v for k, v in x.items() if k != "name"} | {"name": "a Role"}
    elif do == "go_home": x = {**x, "as": "every player"}
    elif do == "control": x = {**x, "as": "borrow"} if x.get("until") == "eot" else x
    elif do == "flip_over": x = {**x, "as": "exile"}
    elif do == "loot": x = {**x, "may": True}
    return x


def told(x, start):
    """The entry in the words that the rules know: what src/sets.rs asks about other players ("opps_max{#land you}") as a person reads it. `start`: the text speaks of the starting life total."""
    if isinstance(x, dict):
        if "do" in x: x = as_read(x)
        # (boast: the reminder says how often)
        if x.get("once") and "src_is attacked" in str(x.get("if")): x = {k: v for k, v in x.items() if k != "once"} | {"boast": "one time"}
        return {k: told(v, start) for k, v in x.items() if not (k == "to" and x.get("do") == "track")}
    if isinstance(x, list): return [told(v, start) for v in x]
    if not isinstance(x, str) or not re.search(r"[{#<>]|party|foreign|mono", x): return x
    x = re.sub(r"\b(opps_\w+|others_max|players_\w+|that)\{([^{}]*)\}", lambda m: m[1] + "{" + re.sub(r"\byou\b", "theirs" if m[1] == "that" else "opp", m[2]).replace("gy#", "oppgy#" if m[1] == "opps_max" else "allgy#") + "}", x)
    # (exactly so many)
    x = re.sub(r"(\S[^<>]*) >= (-?\d+) and \1 <= \2\b", r"\1 >= \2", x).replace("party >= 4", "party is full")
    if start: x = re.sub(r"\blife (>=|<=) (\d+)", lambda m: f"life {m[1]} start + {int(m[2]) - 40}", x)
    return x.replace("foreign", "foreign opp")


def late_words(e, text):
    """The same for the keywords of tools/forge_late.py: what each of them stands for is written here once more, exactly, and only that is left out."""
    has = lambda w: re.search(rf"^(.*, |—)?{w}\b", text, re.M); e = dict(e); trig, act = list(e.get("trig", [])), list(e.get("act", []))
    def away(l, ok): l[:] = [x for x in l if not ok(x)]
    if has("Plot"): act = [{"cost": x["cost"], "do": [{"do": "plot"}]} if set(x) == {"cost", "zone", "sorcery", "do"} and x["zone"] == "hand" and x["do"] == [{"do": "plot"}] else x for x in act]
    if has("Increment"): away(trig, lambda x: x == {"on": "cast", "f": "you", "if": "then{spent > pick{src.power <= src.toughness ? src.power : src.toughness}}", "do": [{"do": "counters"}]})
    if (m := has(r"Casualty (\d+)")):
        away(trig, lambda x: x == {"on": "cast_self", "if": "x >= 1", "do": [{"do": "copy_times", "n": 1}]})
        if e.get("other", {}).get("sac") == f"creature power>={m[2]}": e.pop("other")
    if has("Replicate"): away(trig, lambda x: x == {"on": "cast_self", "if": "x >= 1", "do": [{"do": "copy_times", "n": "x"}]})
    if has("Storm"): away(trig, lambda x: x == {"on": "cast_self", "do": [{"do": "copy_times", "n": "stormed"}]})
    if has("Freerunning") and e.get("other", {}).get("if") == "hit_with Assassin you | commander you": e["other"] = {k: v for k, v in e["other"].items() if k != "if"}
    if has("[Jj]ump-start") and e.get("flash_price") == {"discard": 1}: e.pop("flash_price"); e.pop("flashback")
    if has("Megamorph") and e.get("turned_up", [{}])[0] == {"do": "counters"}: e["turned_up"] = e["turned_up"][1:]
    if has("(Disguise|Morph|Megamorph)") and e.get("other") in ({"name": "disguised", "cost": "{3}"}, {"name": "face down", "cost": "{3}"}): e.pop("other"); e["morph"] = e["morph"][1]
    if has("Afflict"): away(trig, lambda x: x["on"] == "stopped" and x["do"][0]["do"] == "lose_life" and x["do"][0]["who"] == "that_player" and re.search(rf"Afflict {x['do'][0]['n']}\\b", text))
    if (m := has(r"Mobilize (\d+|X)")): away(trig, lambda x: x["on"] == "attack_self" and x["do"][0].get("name") == "Warrior 1/1" and x["do"][0].get("until") == "sacrifice" and m[2] in ("X", str(x["do"][0].get("n", 1))))
    if (m := has(r"Backup (\d+)")):
        def back(x): f = x["do"][0].get("fx", [{}]); return x["on"] == "enter_self" and len(x["do"]) == 1 and x["do"][0]["do"] == "aim" and x["do"][0]["f"] == "creature" and f[0] == {"do": "counters", **({"n": int(m[2])} if m[2] != "1" else {}), "to": "it"} and f[1]["c"] == "not it_is_self" and len(f) == 2
        away(trig, back)
    # (their numbers)
    e["said"] = [int(n) for n in re.findall(r"^(?:.*, |—)?(?:Casualty|Mobilize|Backup) (\d+)", text, re.M)]
    if (m := re.search(r"can have up to (\w+) cards named", text)): e["said"].append(WORDS.get(m[1], 0))
    if not e["said"]: e.pop("said")
    if has("Job select"): away(trig, lambda x: x == {"on": "enter_self", "do": [{"do": "living_weapon", "token": "Hero 1/1"}]})
    for k, v in (("trig", trig), ("act", act)):
        if v: e[k] = v
        else: e.pop(k, None)
    return e
def by_keyword(e, text):
    """Without what a keyword says only in its reminder text: soulbond pairs, impending counts down; and "max speed" is a condition with a number of its own."""
    if e.get("soulbond"):
        e = {**e, "trig": [x for x in e["trig"] if x["do"][0]["do"] != "bond"], "stat": [{**x, "f": "creature other", "if": "paired"} if x.get("f") == "creature paired" else x for x in e.get("stat", [])]}
        e = {k: v for k, v in e.items() if v}
    if e.get("other", {}).get("name") == "impending": e = {k: v for k, v in e.items() if k != "creature_if"} | {"trig": [x for x in e["trig"] if x["do"] != [{"do": "uncount", "kind": "time"}]]}
    if "Max speed" in text:
        def slow(x):
            if isinstance(x, list): return [slow(y) for y in x]
            if not isinstance(x, dict): return x
            x = {k: slow(v) for k, v in x.items()}
            if isinstance(x.get("if"), str) and x["if"].startswith("speed >= 4"):
                x["if"] = x["if"][15:]
                if not x["if"]: del x["if"]
            return x
        e = slow(e)
    # --- late
    return late_words(e, text)
def ask(c, text, e, tokens, script):
    e = by_keyword(e, text)
    """Both kinds of rules: words that have to be on both sides, and the exact ones of tools/forge_exact.py."""
    if not text: return {}
    # (a spell that is cast as a copy: its text without its cost and its type)
    if any(x["do"][0]["do"] == "cast_copy" for x in e.get("act", [])):
        copied = [tokens[x["do"][0]["name"]] for x in e["act"] if x["do"][0]["do"] == "cast_copy"]
        e = {**e, "act": [x for x in e["act"] if x["do"][0]["do"] != "cast_copy"], "copied": [{k: v for k, v in x.items() if k not in ("cost", "type", "colors", "needs")} for x in copied]}
    e = told(e, "starting life total" in text)
    faces = re.findall(r"^Name:(.*)$", script, re.M)[1:]; used, seen = [], set()
    def walk(x):
        if isinstance(x, dict): [walk(v) for v in x.values()]
        elif isinstance(x, list): [walk(v) for v in x]
        elif isinstance(x, str) and x in tokens and x not in seen: seen.add(x); used.append(tokens[x]); walk(tokens[x])
    walk(e)
    return questions(c, text, e, tokens, faces) | forge_exact.exact(c, text, plain(text, c), {**e, "faces": [tokens[f] for f in faces if f in tokens]}, used, script)


FORGE = None


def work(x):
    global FORGE
    root, names = x; FORGE = FORGE or forge_cards.open_(root); out = []
    for c in names:
        try: out.append((c, facts(FORGE, c)))
        except X.Refuse as w: out.append((c, str(w))); continue
        # the tokens that it makes, by what stands on them
        while FORGE.said:
            n, t = FORGE.said.popitem(); d = FORGE.new.get(n)
            e = {k: v for k, v in (d or {}).items() if k not in ("type", "pt", "colors")}
            if t and d: out.append((f"token: {n}", (e, {"type": d["type"], "text": t}, t, ask("this token", t, e, FORGE.new, ""))))
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cards", nargs="*"); ap.add_argument("--forge", default=os.environ.get("FORGE", "")); ap.add_argument("--rule"); ap.add_argument("--count", action="store_true"); ap.add_argument("--accept", action="store_true"); ap.add_argument("--n", type=int, default=30); ap.add_argument("--jobs", type=int, default=2); forge_cards.options(ap)
    a = ap.parse_args(); forge = forge_cards.half(a); known = json.loads(KNOWN.read_text(encoding="utf-8")) if KNOWN.exists() else {}
    found, kept, n0 = collections.defaultdict(dict), {}, 0
    names = a.cards or (forge_cards.parts() if a.partial else forge_cards.cards(forge, a.new)); some = [(a.forge or ".", names[k:k + 200]) for k in range(0, len(names), 200)]
    with multiprocessing.Pool(min(a.jobs, len(some)) or 1) as pool: res = [x for l in pool.imap(work, some) for x in l]
    for c, r in dict(res).items():
        if isinstance(r, str):
            if a.cards: print(f"{c}: {r}")
            continue
        e, o, text, q = r; n0 += not c.startswith("token: ")
        if q: kept[c] = (o, e, text)
        for r, w in q.items(): found[r][c] = w
    if a.accept:
        # (what isn't looked at now stays as it was)
        half = set(forge_cards.parts())
        for r in {*known, *found}:
            keep = {c: v for c, v in known.get(r, {}).items() if (a.new or a.partial or c in half) and c not in kept}; known[r] = keep | {c: forge_cards.print_of(kept[c][1]) for c in found.get(r, ())}
        KNOWN.write_text("{\n" + ",\n".join(f"{json.dumps(r)}: {json.dumps(dict(sorted(l.items())), ensure_ascii=False)}" for r, l in sorted(known.items()) if l) + "\n}\n", encoding="utf-8"); print(sum(map(len, found.values())), "accepted"); return 0
    # (what was settled holds for the entry that was looked at, not for a later one)
    new = {r: {c: w for c, w in l.items() if a.cards or a.rule or known.get(r, {}).get(c) != forge_cards.print_of(kept[c][1])} for r, l in found.items() if not a.rule or r == a.rule}
    n = sum(map(len, new.values()))
    if a.count: [print(f"{len(l):5} {len(new.get(r, ())):5} new  {r}   ({'; '.join(list(l)[:3])})") for r, l in sorted(found.items(), key=lambda x: -len(x[1]))]
    else:
        for r, l in new.items():
            for c, w in list(l.items())[: None if a.cards else a.n]: o, e, text = kept[c]; print(f"[{r}: {w}] {c} | {o['type']} | {plain(text, c)}".replace("\n", " // ") + f"\n      {json.dumps(e, ensure_ascii=False)}")
    print(f"{n0} cards, {n} questions{'' if a.cards or a.rule else ' that are not known'} in {sum(bool(l) for l in new.values())} rules")
    return bool(n) and not a.cards


if __name__ == "__main__": sys.exit(main())
