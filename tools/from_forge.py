#!/usr/bin/env python3
"""Card scripts of Forge (GPL-3.0, https://github.com/Card-Forge/forge) into entries of data/cards/*.json.

  python3 tools/from_forge.py --forge DIR "Sol Ring" "Llanowar Elves"      entries, or why not
  python3 tools/from_forge.py --forge DIR --deck LIST.txt                  a deck list ("1 Sol Ring" or "1x Sol Ring" a line)
  ... --out FILE.json     writes the entries (and tokens) as a card file; --oracle: and the facts into data/oracle.json
  ... --scryfall          the facts from Scryfall, not from the scripts
  ... --all               also cards that are mapped by hand already

DIR is a checkout of Forge (or the environment variable FORGE). A card is converted only if every line of its script is understood, down to
the last parameter; everything else is refused, with the line that fails: that is what a person has to finish. What the pilot does with a
card (value, play) stays at its default. The file that the entries are written to
says where they are from ("source"). tools/forge_measure.py compares with the entries made by hand, tools/test_from_forge.py tests.
"""
import argparse, json, os, pathlib, re, sys, unicodedata, urllib.request

ROOT = pathlib.Path(__file__).resolve().parent.parent
COLORS = dict(white="W", blue="U", black="B", red="R", green="G")
KEYWORDS = {"flying", "reach", "haste", "vigilance", "trample", "deathtouch", "lifelink", "first_strike", "double_strike", "menace", "hexproof",
            "indestructible", "flash", "myriad", "dethrone", "changeling", "fear", "shroud", "wither", "infect", "shadow"}
# words about how a line is shown, or hints for Forge's own pilot: they change nothing in the rules
SAYS = {"SpellDescription", "StackDescription", "TriggerDescription", "Description", "TgtPrompt", "AILogic", "PrecostDesc", "CostDesc", "ChangeTypeDesc",
        "SelectPrompt", "IsCurse", "Secondary", "ValidTgtsDesc", "ReplacementResult", "AINoRecursiveCheck", "ConditionDescription", "NonBasicSpell",
        "SacMessage", "Planeswalker", "Ultimate", "ShuffleNonMandatory", "Reveal", "ReplacementDescription", "AITgts", "AITgtBeforeCostEval", "NoResolvingCheck", "Mandatory",
        "DamageMap", "ReferenceTokens", "ChoiceTitle", "DividedAsYouChooseDesc", "TriggerZonesDesc", "PumpZone", "IsPresentDesc", "OptionalAbilityPrompt",
        "PromptToSkipOptionalAbility", "ForceRevealToController", "SorcerySpeedDesc", "RestRandomOrder", "TargetsAtRandomDesc", "AILifeThreshold", "TypeDesc", "AddsCountersDesc",
        "StackDescriptionDesc", "Hidden", "UnlessAI", "AIPreference", "CounterTypeDesc", "NumDmgDesc", "ConditionCompareDesc", "InstantSpeed", "PresentDefinedDesc",
        "TriggerController", "ValidDescription", "RevealDesc", "OptionalAbilityDesc", "NoReveal", "NoLooking", "TgtZone", "ActivationZoneDesc", "ChangesZoneTable", "TokenOwnerDesc", "AdditionalDesc", "PlaneswalkerDesc", "NonLethal", "ShowCurrentAmount", "AIManaPref", "ValidCardsDesc", "AITgtOwnCards", "ActivationPhasesDesc", "AILifeDrain"}


class Refuse(Exception):
    """This part can't be said in our format. `what`: the kind of thing (for counting), `part`: the words of the script."""
    def __init__(self, what, part=""):
        super().__init__(f"{what}: {part}" if part else what)
        self.what, self.part = what, part


class P(dict):
    """The parameters of a line. Each one has to be taken; `done` refuses the card if something is left over."""
    def __init__(self, line):
        super().__init__()
        self.line = line
        for x in line.split("|"):
            x = x.strip()
            if not x: continue
            if "$" not in x:
                if x in ("Valid",): continue
                raise Refuse("script", x)
            k, v = x.split("$", 1)
            self[k.strip()] = v.strip()
        self.used = set()
    def take(self, k, default=None):
        self.used.add(k)
        return self.get(k, default)
    def need(self, k, *ok):
        """A parameter that means nothing beyond these values."""
        v = self.take(k)
        if v is not None and v not in ok: raise Refuse(f"{k}$", f"{k}$ {v}")
    def done(self, what):
        left = [k for k in self if k not in self.used and k not in SAYS]
        if left: raise Refuse(f"{what}: {left[0]}$", f"{left[0]}$ {self[left[0]]}")


def types_of(forge):
    """Words of Forge's type list: subtype -> kind."""
    out, kind = {}, ""
    for l in (forge / "forge-gui/res/lists/TypeLists.txt").read_text(encoding="utf-8").splitlines():
        l = l.strip()
        if l.startswith("["): kind = l[1:-1]
        elif l: out[l.split(":")[0]] = kind
    return out


def braces(cost):
    """"2 R R" -> "{2}{R}{R}"; hybrid "WU" -> "{W/U}"."""
    cost = cost.strip()
    if cost in ("no cost", "", "0"): return "" if cost != "0" else "{0}"
    out = ""
    for t in cost.split():
        if re.fullmatch(r"\d+|[WUBRGCXS]", t): out += "{%s}" % t
        elif re.fullmatch(r"\d+E", t): out += "{%s}" % ("E" if t == "1E" else t)
        elif re.fullmatch(r"[WUBRG2C][WUBRGP]", t): out += "{%s/%s}" % (t[0], t[1])
        else: raise Refuse("mana symbol", t)
    return out


def hues(s):
    """"white,blue" or "all" as letters."""
    w = [x for x in s.replace(" ", "").lower().split(",") if x]
    if w == ["all"]: return "WUBRG"
    if any(x not in COLORS and x != "colorless" for x in w): raise Refuse("colour", s)
    return "".join(COLORS[x] for x in w if x in COLORS)


def payable(c):
    """Costs that the engine's `Cost` takes: one kind of hybrid mana, no {2/W}."""
    h = set(re.findall(r"\{(\w/\w)\}", c))
    if len(h | ({"C"} if "{C}" in c else set())) > 1 or any(x[0] == "2" for x in h): raise Refuse("mana symbol", c)
    return c


TYPES = {"Creature": "creature", "Land": "land", "Artifact": "artifact", "Enchantment": "enchantment", "Planeswalker": "planeswalker", "Instant": "instant", "Sorcery": "sorcery"}
PLAIN = {"YouCtrl": "you", "YouDontCtrl": "opp", "OppCtrl": "opp", "Other": "other", "!token": "nontoken", "token": "token", "tapped": "tapped", "untapped": "untapped",
         "attacking": "attacking", "attackedThisTurn": "attacked", "blocking": "blocking", "Legendary": "legendary", "nonLegendary": "nonlegendary", "!Legendary": "nonlegendary", "Basic": "basic", "nonBasic": "nonbasic",
         "Colorless": "colorless", "nonColorless": "colored", "MultiColor": "multicolored", "IsCommander": "commander", "Self": "this", "EquippedBy": "bearer",
         "EnchantedBy": "bearer", "AttachedBy": "bearer", "hasXCost": "has_x", "Snow": "snow", "modified": "modified", "inZoneBattlefield": "", "nonToken": "nontoken",
         "counters_GE1_P1P1": "grown", "nonWhite": "nonwhite", "nonBlue": "nonblue", "nonBlack": "nonblack", "nonRed": "nonred", "nonGreen": "nongreen",
         "enchanted": "enchanted", "!enchanted": "unenchanted", "equipped": "equipped", "!equipped": "unequipped", "wasCastFromExile": "from:exile", "wasCastFromYourGraveyard": "from:graveyard",
         "wasCastFromGraveyard": "from:graveyard", "!wasCastFromYourHand": "elsewhere", "wasCastFromYourHand": "from_hand", "wasCastFromYourHandByYou": "from_hand", "faceDown": "facedown",
         "!wasCast": "uncast", "wasCast": "cast", "wasCastByYou": "cast", "!IsCommander": "noncommander", "cmcEven": "even", "cmcOdd": "odd", "tokenCreated": "token",
         "ThisTurnEntered": "fresh", "StrictlyOther": "other", "counters_GE1_M1M1": "waned", "HasCounters": "counters", "attackingYou": "at_you attacking", "inRealZoneBattlefield": "", "White": "white", "Blue": "blue", "Black": "black", "Red": "red", "Green": "green"}
CMP = {"GE": (0, None), "GT": (1, None), "LE": (None, 0), "LT": (None, -1), "EQ": (0, 0)}


def join(*words):
    out = []
    for w in " ".join(x for x in words if x).split():
        if w not in out: out.append(w)
    return " ".join(out)


class Once(dict):
    """The fields of a cost: two parts of the same kind ("Sacrifice a Swamp and a Forest") don't fit."""
    def __init__(self, line): super().__init__(); self.line = line
    def __setitem__(self, k, v):
        if k in self: raise Refuse("cost", self.line)
        super().__setitem__(k, v)


class Num:
    """a + k * x + ..., as our numbers are written."""
    def __init__(self, k=0, terms=()): self.k, self.terms = k, list(terms)
    def times(self, n): return Num(self.k * n, [(a * n, t) for a, t in self.terms])
    def plus(self, n): return Num(self.k + n, self.terms)
    def add(self, o): return Num(self.k + o.k, self.terms + o.terms)
    def out(self):
        if not self.terms: return self.k
        s = [str(self.k)] if self.k else []
        for a, t in self.terms:
            if t.startswith("?"):
                s.append(f"{a} if {t[1:]}")
            else: s.append(t if a == 1 else f"{a} * {t}")
        if len(s) > 1 and any(" if " in x for x in s[:-1]): raise Refuse("number", " + ".join(s))
        return " + ".join(s)


class Card:
    """One card script (or one side of it, or a token) on its way into an entry."""
    def __init__(self, lib, text, name=None):
        self.lib, self.text = lib, text
        self.head, self.svars, self.k, self.a, self.t, self.s, self.r = {}, {}, [], [], [], [], []
        for l in text.split("\n"):
            l = l.rstrip()
            if not l or l.startswith("#"): continue
            m = re.match(r"([A-Za-z]+):(.*)$", l)
            if not m: raise Refuse("script", l)
            k, v = m[1], m[2]
            # (what deals damage as a spell is an instant or a sorcery)
            if "Spell" in v and re.search(r"\bDamage(Done|DealtOnce|DoneOnce)\b", v):
                v = re.sub(r"(ValidSource\$ )([^|]*)", lambda x: x[1] + ",".join(y for z in x[2].strip().split(",") for y in ([re.sub(r"^Spell\b", w, z) for w in ("Instant", "Sorcery")] if re.match(r"Spell\b", z) else [z])) + (" " if x[2].endswith(" ") else ""), v)
            if k == "SVar":
                n, _, x = v.partition(":")
                self.svars[n] = x
            elif k in "KATSR": getattr(self, k.lower()).append(v)
            else: self.head.setdefault(k, v)
        self.name = name or self.head["Name"]
        words = self.head["Types"].split()
        kinds = lib.kinds
        self.types = [w for w in words if w in TYPES or w in ("Legendary", "Basic", "Snow", "Kindred", "World", "Battle", "Tribal", "Emblem")]
        self.subs = words[len(self.types):]
        # two-word types ("Time Lord") are no problem in a filter that nobody writes
        self.is_ = lambda t: t in self.types
        self.permanent = not (self.is_("Instant") or self.is_("Sorcery"))
        self.e, self.play, self.note = {}, [], []
        self.tokens = {}
        self.charge = None

    # ---- facts
    def facts(self):
        """The card as data/oracle.json has it."""
        o = dict(cost=braces(self.head.get("ManaCost", "")), type=" ".join(self.types) + (" — " + " ".join(self.subs) if self.subs else ""))
        if "PT" in self.head: o["power"], o["toughness"] = self.head["PT"].split("/")
        o["text"] = self.head.get("Oracle", "").replace("\\n", "\n")
        return o

    # ---- filters
    def filt(self, s, zone="battlefield", stack=False):
        """"Creature.Black+Other+YouCtrl,Land.YouCtrl" -> "black creature other you | land you"."""
        # --- named (soulbond: it and the one it is paired with)
        if s in ("Creature.PairedWith,Creature.Self+Paired", "Creature.PairedWith,Card.Self+Paired"): return "creature paired"
        out = []
        for a in s.split(","):
            # (battles: said as planeswalkers are)
            a = re.sub(r"^Card\.Battle(?=$|\+)", "Battle", a)
            if re.search(r"^Battle(?=$|\.)|[.+]nonBattle(?=$|\+)", a): out.append(re.sub(r"\bplaneswalker\b", "battle", self.alt(re.sub(r"^Battle|(?<=non)Battle", "Planeswalker", a), zone, stack)).replace("nonplaneswalker", "nonbattle")); continue
            # words for several kinds of cards
            m = re.search(r"\b(Historic|Outlaw)\b", a)
            if m:
                h, _, rest = a.partition(".")
                kinds = ["Legendary", "Artifact", "Saga"] if m[1] == "Historic" else ["Assassin", "Mercenary", "Pirate", "Rogue", "Warlock"]
                out += [self.alt("+".join([h if h != m[1] else k] + [x if x != m[1] else k for x in rest.split("+") if x]).replace("+", ".", 1), zone, stack) for k in kinds]
            else: out.append(self.alt(a, zone, stack))
        out = list(dict.fromkeys(out)) or self.no("card type", s)
        if len(out) == 2 and {re.sub(r"\b(attacking|blocking)\b", "*", x) for x in out} == {out[0].replace("attacking", "*")}: out = [out[0].replace("attacking", "fighting")]
        # (the engine looks at these for all alternatives at once, unless it is told otherwise)
        if len(out) > 1 and any(0 < sum(w in x.split() for x in out) < len(out) for w in ("bearer", "snow", "fighting", "blocking", "at_you", "fresh")): out[0] = join(out[0], "apart")
        return " | ".join(out)
    def alt(self, s, zone, stack=False):
        head, rest = (re.split(r"[.+]", s, maxsplit=1) + [""])[:2]
        out, subs, colors = [], 0, 0
        cards = zone != "battlefield" or stack
        if head in TYPES: out.append(TYPES[head])
        # ("any target" that isn't a commander can be a player, too: no filter for permanents says that)
        elif head == "Any" and rest: raise Refuse("target", s)
        elif head in ("Card", "Spell", "Any"): pass
        elif head == "Permanent": out += ["noninstant", "nonsorcery"] if cards else []
        elif head in ("Legendary",): out.append("legendary")
        elif head in self.lib.kinds: out.append(head); subs += 1
        else: raise Refuse("filter", s)
        for p in filter(None, rest.split("+")):
            if p in PLAIN:
                w = PLAIN[p]
                if w in ("white", "blue", "black", "red", "green"): colors += 1
                # cards that aren't on the battlefield are their owner's
                if zone != "battlefield" and w == "you": continue
                if zone != "battlefield" and w in ("opp", "attacking", "tapped", "untapped", "this", "bearer", "fresh", "modified"): raise Refuse("filter", s)
                out.append(w)
            elif p == "YouOwn" and zone != "battlefield": pass
            elif p == "YouOwn" and ("YouCtrl" in rest or "IsCommander" in rest): out.append("you")
            elif p in TYPES: out.append(TYPES[p])
            elif p in ("Permanent", "nonInstant+nonSorcery"): out += ["noninstant", "nonsorcery"] if cards else []
            elif p.startswith("non") and p[3:] in ("Land", "Creature", "Artifact", "Enchantment", "Planeswalker", "Instant", "Sorcery", "land"): out.append("non" + p[3:].lower())
            elif p.startswith("non") and p[3:] in self.lib.kinds: out.append("non-" + p[3:])
            elif p.startswith("with") and p[4:].replace("out", "", 1).replace(" ", "_").lower() in KEYWORDS and p.startswith("without"): out.append("non" + p[7:].replace(" ", "_").lower())
            elif p.startswith("with") and p[4:].replace(" ", "_").lower() in KEYWORDS: out.append(p[4:].replace(" ", "_").lower())
            # (what defender does is `cant_attack`, but so is a creature under a Pacifism)
            elif p == "withDefender": out.append("defender")
            elif p == "ChosenType": out.append("tribe"); self.says("the creature type is always the deck's own")
            elif (m := re.fullmatch(r"(power|toughness|cmc)(GE|GT|LE|LT|EQ)(\w+)", p)):
                n = m[3]
                k = {"cmc": "mv"}.get(m[1], m[1])
                if not n.isdigit():
                    if k == "mv" and m[2] in ("LE", "EQ") and self.svars.get(n) == "Count$xPaid" and zone == "library" and m[2] == "LE": out.append("mv<=x"); continue
                    v = self.expr(n, self.about)
                    if v.terms: out += self.varies(k, m[2], v, s); continue
                    n = v.k
                lo, hi = CMP[m[2]]
                if lo is not None: out.append(f"{k}>={int(n) + lo}")
                if hi is not None: out.append(f"{k}<={int(n) + hi}")
            elif p in self.lib.kinds: out.append(p); subs += 1
            elif (m := re.fullmatch(r"base(Power|Toughness)(GE|LE|EQ)(\d+)", p)): out += [f"base{m[1].lower()}{o}={m[3]}" for o in {"GE": ">", "LE": "<", "EQ": "><"}[m[2]]]
            elif (m := re.fullmatch(r"named(.+)", p)): out.append("named:" + m[1].replace(";", ",").replace("_", "~").replace(" ", "~"))
            elif p in ("attacking Opponent", "attacking Player.Opponent", "attacking Opponent.Player") and not cards: out += ["attacking", "at_opp"]
            elif p == "!TriggeredAttacker" and self.about and self.about.it == "event" and self.about.event.startswith("attack"): out.append("notit")
            elif p == "TargetedPlayerCtrl" and self.about and self.about.that == "target" or p == "RememberedPlayerCtrl" and self.about and self.about.that == "each" and zone == "battlefield": out.append("theirs")
            elif re.fullmatch(r"ControlledBy (Player\.)?Triggered(Target|DefendingPlayer|AttackedTarget|Player)|DefenderCtrl", p) and self.about and self.about.that == "event" and self.about.event in ("attack", "attack_self", "hit", "hit_self", "hit_any", "hurt", "any_upkeep", "draw_step", "any_end", "attack_player"): out.append("theirs")
            else: raise Refuse("filter word", f"{p} ({s})")
        if subs > 1 or colors > 1: raise Refuse("filter", s)
        return join(*out) or "any"
    def varies(self, k, cmp, v, s):
        """power>={...}: a number that is worked out while the filter is used. X and what an event brings are known only to effects."""
        lo, hi = CMP[cmp]
        words = [v.plus(d).out() for d in (lo, hi) if d is not None]
        if any(isinstance(w, str) and (re.search(r"[{}~]", w) or not self.about and re.search(r"\b(x|amount|it\.\w+|that_\w+)\b", w)) for w in words): raise Refuse("filter with a number that varies", s)
        of = [(o, d) for o, d in ((">", lo), ("<", hi)) if d is not None]
        return [f"{k}{o}={{{str(v.plus(d).out()).replace(' ', '~')}}}" for o, d in of]
    about = None
    def says(self, s):
        if s not in self.play: self.play.append(s)

    # ---- numbers and conditions
    def expr(self, s, c=None):
        s = s.strip()
        if s.startswith("+"): s = s[1:]
        if s.startswith("-") and not s[1:].isdigit(): return self.expr(s[1:], c).times(-1)
        if re.fullmatch(r"-?\d+", s): return Num(int(s))
        if s not in self.svars: raise Refuse("number", s)
        return self.count(self.svars[s], c)
    def num(self, s, c=None): return self.expr(s, c).out()
    def count(self, v, c=None):
        """What an SVar counts."""
        v0 = v
        if v == "Number$0": raise Refuse("number", "set as the card is played")
        if v.startswith("Number$"): return self.expr(v[7:], c)
        mods = []
        m = re.fullmatch(r"(.*?)((?:/(?:Times|Plus|Minus|Twice|Thrice|HalfDown|HalfUp|NMinus|LimitMax)[.\w]*)*)", v)
        v, mods = m[1], [x for x in m[2].split("/") if x]
        def base():
            # (X of the spell that somebody has cast is what the event brings)
            if v == "Count$xPaid": return "amount" if c and c.event == "cast" else "x"
            # (what a spell's additional cost sacrificed)
            if v in ("Sacrificed$CardPower", "Sacrificed$CardManaCost") and c and c.spell and "sac_cost" in self.e and "X" not in self.head.get("ManaCost", "") and self.e.get("sac_mv", v[-1] == "t") == (v[-1] == "t"):
                if v[-1] == "t": self.e["sac_mv"] = True
                return "x"
            if v.startswith("SVar$"): return self.expr(v[5:], c)
            if (m := re.fullmatch(r"Count\$Valid ([^$]+)\$CardPower", v)): return "power#" + self.filt(m[1])
            if (m := re.fullmatch(r"Count\$Valid ([^$]+)\$CardToughness", v)): return "toughness#" + self.filt(m[1])
            if (m := re.fullmatch(r"Count\$Valid ([^$]+)\$(GreatestCardManaCost|CardManaCost|DifferentCardNames|Colors)", v)): return {"G": "maxmv#", "C": "mv#", "D": "names#"}[m[2][0]] + self.filt(m[1]) if m[2] != "Colors" else "colors#" + self.filt(m[1])
            if (m := re.fullmatch(r"Count\$ThisTurn(Cast|Entered_Battlefield|Entered_Graveyard_from_Battlefield)_([^$]+)", v)) and v not in ("Count$ThisTurnEntered_Battlefield_Creature.YouCtrl", "Count$ThisTurnEntered_Graveyard_from_Battlefield_Creature", "Count$ThisTurnCast_Card.YouCtrl"):
                f = self.filt(m[2].replace("YouOwn", "YouCtrl"), stack=m[1] == "Cast")
                # (what has left can't be asked whether it still is what it was)
                if set(f.replace("|", " ").split()) & {"fresh", "bearer", "attacking", "tapped", "untapped", "equipped", "enchanted", "blocking"}: raise Refuse("number", v0)
                return ("cast#" if m[1] == "Cast" else "entered#" if m[1][8:] == "Battlefield" else "died#" if all("creature" in x.split() or x[:1].isupper() for x in f.split(" | ")) else "graved#") + f
            if v == "Count$LifeYouGainedThisTurn": return "life_gained"
            if v == "Count$YourCountersExperience": return "experience"
            if v == "Count$CastTotalManaSpent" and self.permanent: return "mana_spent"
            if v == "Count$Domain": return "domain"
            if v == "PlayerCountPropertywithAtLeast1MoreLandsThanYou$Amount": return "opps_more_lands"
            if (m := re.fullmatch(r"Count\$Threshold\.(\d+)\.(\d+)", v)): return self.either(int(m[1]), int(m[2]), "gy#any >= 7")
            if (m := re.fullmatch(r"Count\$wasCastFrom(?:Your)?Graveyard\.(\d+)\.(\d+)", v)) and not self.permanent: return self.either(int(m[1]), int(m[2]), "from_graveyard")
            if v in ("TriggeredCard$CardCounters.P1P1", "TriggeredCardLKICopy$CardCounters.P1P1") and c and (c.itself or c.it == "event"): return "src.counters" if c.itself else "it.plus"
            if v in ("TriggeredTarget$LifeTotal", "TriggeredPlayer$LifeTotal", "TriggeredDefendingPlayer$LifeTotal") and c and c.that == "event": return "that_life"
            if (m := re.fullmatch(r"Count\$ValidGraveyard ([^$]+)", v)) and all("OppOwn" in a or "OppCtrl" in a or "YouDontOwn" in a for a in m[1].split(",")): return "oppgy#" + self.filt(re.sub(r"\+?(OppOwn|OppCtrl|YouDontOwn)", "", m[1]).replace(".+", ".").replace(".,", ",").rstrip("."), "graveyard")
            if (m := re.fullmatch(r"Count\$Valid ([^$]+)\$GreatestCardPower", v)): return "maxpower#" + self.filt(m[1])
            if (m := re.fullmatch(r"Count\$Valid ([^$]+)", v)): return "#" + self.filt(m[1])
            if (m := re.fullmatch(r"Count\$ValidGraveyard ([^$]+)", v)):
                if all("YouOwn" in a or "YouCtrl" in a for a in m[1].split(",")): return "gy#" + self.filt(m[1], "graveyard")
                if "Opp" not in m[1] and "You" not in m[1]: return "allgy#" + self.filt(m[1], "graveyard")
            if (m := re.fullmatch(r"Count\$ValidHand ([^$]+)", v)) and all("YouOwn" in a or "YouCtrl" in a for a in m[1].split(",")):
                f = self.filt(m[1], "hand")
                return "hand" if f == "any" else "hand#" + f
            if v == "Count$InYourHand": return "hand"
            if v == "Count$YourLifeTotal": return "life"
            if v == "Count$CardPower": return "src.power"
            if v == "Count$CardCounters.P1P1": return "src.counters"
            if (m := re.fullmatch(r"Count\$CardCounters\.(\w+)", v)) and m[1] not in ("M1M1", "P1P1", "ALL"): self.charges(m[1]); return "charge"
            if v in ("PlayerCountOpponents$Amount", "PlayerCountPropertyYou$Amount"): return "opps" if "Opp" in v else None
            if v == "Count$ThisTurnEntered_Battlefield_Creature.YouCtrl": return "newcomers"
            if v == "Count$ThisTurnEntered_Graveyard_from_Battlefield_Creature": return "deaths"
            if v == "Count$YouDrewThisTurn": return "drawn"
            if v == "Count$TimesKicked": return "x"
            if v == "PlayerCountPropertyYou$OpponentsAttackedThisTurn": return "opps_attacked"
            if v == "Remembered$Amount" and c and c.tally: return "amount"
            if (m := re.fullmatch(r"Count\$ValidGraveyard ([^$]+)\$CardManaCost", v)) and all("YouOwn" in a or "YouCtrl" in a for a in m[1].split(",")): return "gymv#" + self.filt(m[1], "graveyard")
            if (m := re.fullmatch(r"Count\$Morbid\.(\d+)\.(\d+)", v)): return self.either(int(m[1]), int(m[2]), "creature_died")
            if v in ("TriggeredSpellAbility$CardManaCostLKI", "TriggeredSpellAbility$CardManaCost", "TriggeredCard$CardManaCost") and c and c.event in ("cast", "magecraft"): return "it.mv"
            if v == "Count$YourEnergyCounters" or v == "Count$YouCtrlEnergy": return "energy"
            if v == "Count$ThisTurnCast_Card.YouCtrl": return "spells_cast"
            if v == "Count$AttackersDeclared": return "raiders"
            if v == "Count$TotalCommanderCastFromCommandZone": return "commander_casts"
            if v == "Count$ValidBattlefield,Command Card.IsCommander+YouOwn$GreatestCardManaCost": return "commander_mv_here"
            if (m := re.fullmatch(r"Count\$Devotion\.(Black|Blue|Red)", v)): return "devotion_" + m[1].lower()
            if (m := re.fullmatch(r"Count\$Kicked\.(\d+)\.(\d+)", v)): return self.either(int(m[1]), int(m[2]), "x >= 1")
            if (m := re.fullmatch(r"Count\$Compare (\w+) (\w\w\d+)\.(\d+)\.(\d+)", v)): return self.either(int(m[3]), int(m[4]), self.compare(self.expr(m[1], c), m[2]))
            if (m := re.fullmatch(r"Count\$Blessing\.(\d+)\.(\d+)", v)): return self.either(int(m[1]), int(m[2]), "blessed")
            if (m := re.fullmatch(r"Count\$Delirium\.(\d+)\.(\d+)", v)): return self.either(int(m[1]), int(m[2]), "delirium")
            if (m := re.fullmatch(r"Count\$Metalcraft\.(\d+)\.(\d+)", v)): return self.either(int(m[1]), int(m[2]), "#artifact you >= 3")
            if (m := re.fullmatch(r"(Targeted|ParentTargeted|Remembered|RememberedLKI|TriggeredCard|TriggeredCardLKICopy|TriggeredAttacker|TriggeredAttackerLKICopy|Sacrificed|TriggeredSource)\$(CardPower|CardToughness|CardManaCost|CardManaCostLKI)", v)):
                who = ("target" if "Targeted" in m[1] or c and c.mem == "target" else "?") if "Targeted" in m[1] or "Remembered" in m[1] else "sacrificed" if m[1] == "Sacrificed" else "event"
                if c and c.it == who: return {"CardPower": "it.power", "CardToughness": "it.toughness"}.get(m[2], "it.mv")
                if who == "event" and c and c.itself: return {"CardPower": "src.power"}.get(m[2])
            if v in ("TriggerCount$DamageAmount", "TriggerCount$LifeAmount") and c and c.event in ("hit", "hit_self", "damaged", "gain_life", "lost_life", "hurt", "counters_put"): return "amount"
            return None
        b = base()
        if b is None: raise Refuse("number", v0)
        r = b if isinstance(b, Num) else Num(0, [(1, b)])
        for m in mods:
            w, _, n = m.partition(".")
            if w in ("Twice", "Thrice"): r = r.times(2 if w == "Twice" else 3)
            elif w == "HalfDown" and len(r.terms) == 1 and not r.k and r.terms[0][0] == 1: r = Num(0, [(1, "half " + r.terms[0][1])])
            elif w == "HalfUp" and len(r.terms) == 1 and not r.k and r.terms[0][0] == 1: r = Num(0, [(1, "half_up " + r.terms[0][1])])
            elif w == "LimitMax" and n.isdigit() and len(r.terms) == 1 and not r.k and r.terms[0][0] == 1 and " " not in r.terms[0][1].split("#")[0]: r = Num(0, [(1, f"most {n} {r.terms[0][1]}")])
            elif w in ("Plus", "Minus") and n in self.svars: r = r.add(self.expr(n, c).times(1 if w == "Plus" else -1))
            elif w in ("Times", "Plus", "Minus") and n.isdigit():
                r = r.times(int(n)) if w == "Times" else r.plus(int(n) * (1 if w == "Plus" else -1))
            else: raise Refuse("number", v0)
        return r
    def either(self, a, b, cond): return Num(b, [(a - b, "?" + cond)])
    def compare(self, n, cmp):
        m = re.fullmatch(r"(GE|GT|LE|LT|EQ|NE)(-?\w+)", cmp)
        if not m: raise Refuse("condition", cmp)
        k = int(m[2]) if m[2].isdigit() else None
        if k is None:
            v = self.expr(m[2])
            if v.terms: raise Refuse("condition", cmp)
            k = v.k
        # the constant goes to the other side
        k -= n.k; n = Num(0, n.terms)
        if not n.terms or any(t.startswith("?") for _, t in n.terms): raise Refuse("condition", cmp)
        x = n.out()
        if m[1] == "NE":
            if k == 0: return f"{x} >= 1"
            raise Refuse("condition", cmp)
        if m[1] == "EQ": return f"{x} <= 0" if k == 0 else f"{x} >= {k} and {x} <= {k}"
        return f"{x} >= {k + (m[1] == 'GT')}" if m[1] in ("GE", "GT") else f"{x} <= {k - (m[1] == 'LT')}"
    def conds(self, p, pre="", c=None):
        """IsPresent$ / CheckSVar$ / Condition...: what has to hold, or None."""
        out = []
        q = (lambda k: p.take("Condition" + k)) if pre else (lambda k: p.take(k))
        pres, comp, zone = (q("Present"), q("Compare"), q("Zone")) if pre else (p.take("IsPresent"), p.take("PresentCompare"), p.take("PresentZone"))
        if (d := q("Defined") if pre else p.take("PresentDefined")):
            if d in ("Targeted", "ParentTarget", "TriggeredCard", "TriggeredCardLKICopy", "TriggeredAttacker", "TriggeredAttackerLKICopy") and pres and c and c.it in ("target", "event") and not zone and comp in (None, "GE1", "EQ1", "EQ0"):
                try: self.thing(d, c)
                except Refuse: raise Refuse("condition", f"Defined$ {d}")
                out.append(("not " if comp == "EQ0" else "") + "it_is " + self.filt(pres)); pres = None
            elif d == "Self" and pres: pres = pres + ("+" if "." in pres else ".") + "Self"
            else: raise Refuse("condition", f"Defined$ {d}")
        if pres:
            if (m := re.fullmatch(r"(?:Card|Creature|Permanent)\.Self\+counters_(GE|LE|EQ|GT|LT)(\d+)_(\w+)", pres)) or (m := re.fullmatch(r"(?:Card|Creature|Permanent)\.counters_(GE|LE|EQ|GT|LT)(\d+)_(\w+)\+Self", pres)):
                if comp: raise Refuse("condition", pres)
                if m[3] not in ("P1P1", "M1M1"): self.charges(m[3])
                elif m[3] == "M1M1": raise Refuse("condition", pres)
                out.append(self.compare(Num(0, [(1, "src.counters" if m[3] == "P1P1" else "charge")]), m[1] + m[2]))
            elif re.fullmatch(r"\w+\.(Self\+untapped|untapped\+Self)", pres) and not comp: out.append("src_untapped")
            elif re.fullmatch(r"\w+\.Self\+ThisTurnEntered", pres) and not comp: out.append("just_entered")
            elif re.fullmatch(r"\w+\.(Self\+tapped|tapped\+Self)", pres) and not comp: out.append("not src_untapped")
            elif "Self" in pres: raise Refuse("condition", pres)
            elif zone in (None, "Battlefield"): out.append(self.compare(Num(0, [(1, "#" + self.filt(pres))]), comp or "GE1"))
            elif zone == "Graveyard" and all("YouOwn" in a or "YouCtrl" in a for a in pres.split(",")): out.append(self.compare(Num(0, [(1, "gy#" + self.filt(pres, "graveyard"))]), comp or "GE1"))
            else: raise Refuse("condition", f"{pres} in {zone}")
        x, y = q("CheckSVar"), q("SVarCompare")
        v = self.svars.get(x, "")
        if (m := re.fullmatch(r"Count\$(?:Morbid|Kicked)\.1\.0", v)) and y in (None, "GE1", "EQ1", "GT0"): out.append("creature_died" if "Morbid" in v else "x >= 1")
        elif v == "Count$LifeYouGainedThisTurn" and y in (None, "GE1", "GT0", "EQ0"): out.append("gained_life" if y != "EQ0" else "not gained_life")
        elif (m := re.fullmatch(r"(GT|LT)(\w+)", y or "")) and {(0, "GT"): 1, (1, "LT"): 1}.get((int(v == "Count$Valid Land.YouCtrl"), m[1])) and {v, self.svars.get(m[2])} == {"Count$Valid Land.YouCtrl", "PlayerCountOpponents$HighestValid Land.YouCtrl"}: out.append("opp_more_lands")
        elif x: out.append(self.compare(self.expr(x, c), y or "GE1"))
        named = p.take("Condition")
        named2 = None if pre else p.take("Activation")   # (asked once, as it is activated)
        for n in (named, named2):
            if not n: continue
            w = {"Kicked": "x >= 1", "Delirium": "delirium", "Metalcraft": "#artifact you >= 3", "Threshold": "gy#any >= 7", "PlayerTurn": "your_turn", "NotPlayerTurn": "not your_turn", "Hellbent": "hand <= 0",
                 "Ferocious": "#creature you power>=4 >= 1", "Landfall": "landfall", "Blessing": "blessed"}.get(n)
            if not w: raise Refuse("condition", n)
            out.append(w)
        if (t := p.take("PlayerTurn")): out.append({"True": "your_turn", "You": "your_turn", "NotPlayerTurn": "not your_turn", "False": "not your_turn", "Opponent": "not your_turn", "Player.Opponent": "not your_turn"}.get(t) or self.no("condition", f"PlayerTurn$ {t}"))
        if p.take("NotPlayerTurn"): out.append("not your_turn")
        return " and ".join(out) or None
    def charges(self, kind):
        """Counters of every other kind lie on a permanent as one number, so one card can have only one kind."""
        # (+1/+0 counters change its size, and each kind apart from +1/+1 is only a number here)
        if re.fullmatch(r"[PM]\d+[PM]\d+", kind): raise Refuse("counters", kind)
        # (these are counted apart: tools/forge_costs.py)
        if kind in ("STUN", "SHIELD", "AGE", "FINALITY"): raise Refuse("counters", kind)
        if self.charge not in (None, kind): raise Refuse("two kinds of counters", f"{self.charge}, {kind}")
        self.charge = kind

    # ---- costs
    def cost(self, s, p=None):
        """Forge's Cost$ -> the fields of an ability."""
        a, mana = Once(s), ""
        for t in re.findall(r"\w+<[^>]*>|\S+", s):
            m = re.fullmatch(r"(\w+)<([^/>]*)/?([^>]*)>", t)
            if not m:
                if t == "T": a["tap"] = True
                elif t == "Q" or t == "Untap": raise Refuse("cost", t)
                else: mana += braces(t)
                continue
            w, n, of = m[1], m[2], m[3].split("/")[0]
            # ("remove a counter from a creature you control")
            if w == "SubCounter" and n == "1" and of == "P1P1" and re.fullmatch(r"P1P1/(Creature|Permanent)\.YouCtrl(/.*)?", m[3]): a["plus_f"] = "creature you" if "Creature" in m[3] else "you"; continue
            if w in ("SubCounter", "AddCounter", "RemoveAnyCounter") and (m[3].split("/") + [""])[1] not in ("", "CARDNAME", "NICKNAME"): raise Refuse("cost", t)
            if w == "PayLife" and n.isdigit(): a["life"] = int(n)
            elif w == "PayEnergy" and n.isdigit(): mana += "{%sE}" % (n if n != "1" else "")
            elif w == "Sac" and of in ("CARDNAME", "NICKNAME"): a["sac"] = True
            elif w == "Sac" and n.isdigit():
                f = self.filt(of.replace(";", ","))
                a["sac_f"] = {"f": f, **({"n": int(n)} if n != "1" else {})}
                a["_self"] = self.fits_self(of)
            elif w == "Discard" and n.isdigit():
                if of == "Card": a["discard"] = int(n)
                elif of in ("CARDNAME", "NICKNAME"): a["_discard_self"] = True
                elif n == "1": a["pitch"] = self.filt(of.replace(";", ","), "hand")
                else: raise Refuse("cost", t)
            elif w == "tapXType" and n.isdigit(): a["tap_f"] = {"f": self.filt(of.replace(";", ",")), "n": int(n)}
            elif w == "SubCounter" and n.isdigit() and of == "LOYALTY": a["loyalty"] = -int(n)
            elif w == "AddCounter" and n.isdigit() and of == "LOYALTY": a["loyalty"] = int(n)
            elif w == "SubCounter" and n.isdigit() and of == "P1P1": a["plus"] = int(n)
            elif w == "Tap": raise Refuse("cost", t)
            elif w == "SubCounter" and n.isdigit() and of == "M1M1": a["minus"] = int(n)
            elif w == "SubCounter" and n.isdigit(): self.charges(of); a["charge"] = int(n)
            elif w in ("Exile", "ExileFromGrave", "ExileFromHand") and of in ("CARDNAME", "NICKNAME"): a["exile_self"] = True
            elif w == "ExileFromGrave" and n.isdigit(): a["gy_exile"] = {"f": self.filt(of.replace(";", ","), "graveyard"), "n": int(n)}
            elif w == "Exile" and n.isdigit(): a["sac_f"] = {"f": self.filt(of.replace(";", ",")), **({"n": int(n)} if n != "1" else {})}; a["sac_exile"] = True
            elif w == "Return" and of in ("CARDNAME", "NICKNAME"): a["bounce"] = True
            elif w == "Return" and n.isdigit(): a["sac_f"] = {"f": self.filt(of.replace(";", ",")), **({"n": int(n)} if n != "1" else {})}; a["sac_bounce"] = True
            else: raise Refuse("cost " + w, t)
        if mana: a["cost"] = payable(mana)
        return dict(a)
    def fits_self(self, valid):
        """Could the card itself be what a cost asks for? Refuses where that depends on the game."""
        colors = set(re.findall("[WUBRG]", self.head.get("ManaCost", ""))) | {COLORS.get(x) for x in self.head.get("Colors", "").replace(" ", "").split(",")}
        token = "ManaCost" not in self.head or self.head.get("Types", "").startswith("Token")
        every = "Changeling" in self.k
        def fits(p):
            if p in ("YouCtrl", "YouOwn", "inZoneBattlefield", "inRealZoneBattlefield"): return True
            if p in ("Other", "StrictlyOther", "EquippedBy", "EnchantedBy", "AttachedBy", "Self", "NotDefinedTargeted"): return False
            if p in ("token", "nonToken", "!token"): return token == (p == "token")
            if p.lower() in COLORS: return COLORS[p.lower()] in colors
            if p.startswith("non") and p[3:].lower() in COLORS: return COLORS[p[3:].lower()] not in colors
            if p in ("Colorless", "nonColorless"): return (not colors) == (p == "Colorless")
            if p in ("nonLegendary", "!Legendary"): return "Legendary" not in self.types
            if p in ("nonBasic", "Basic", "Legendary", "Snow"): return (p[3:] not in self.types) if p.startswith("non") else p in self.types
            if p in TYPES or p in self.lib.kinds: return p in self.types or p in self.subs or every and self.lib.kinds.get(p) == "CreatureTypes"
            if p.startswith("non") and (p[3:].capitalize() in TYPES or p[3:] in self.lib.kinds): return not fits(p[3:].capitalize() if p[3:].capitalize() in TYPES else p[3:])
            if (m := re.fullmatch(r"counters_GE\d+_(\w+)|power.*|toughness.*|cmc.*", p)): return None
            return None
        for a in re.split("[,;]", valid):
            h, *rest = [x for x in re.split("[.+]", a) if x]
            v = [h in ("Permanent", "Card") or fits(h)] + [fits(x) for x in rest]
            if False in v: continue
            if None in v: raise Refuse("cost", f"{a}: itself?")
            return True
        return False
    def feeds(self, cost, fx):
        """Does the cost put a card into the graveyard that the ability could then return? Its target is chosen before the cost is paid, but the
        engine chooses later."""
        kinds = lambda f: [{w for w in a.split() if w in TYPES.values() or w[:1].isupper()} for a in f.split(" | ")]
        lands = {"land", "Plains", "Island", "Swamp", "Mountain", "Forest", "Desert", "Gate"}
        me = {TYPES[t] for t in self.types if t in TYPES} | set(self.subs)
        paid = []
        if cost.get("sac"): paid.append((me, True))
        if "sac_f" in cost and not cost.get("sac_exile") and not cost.get("sac_bounce"): paid += [(k, False) for a, k in zip(cost["sac_f"]["f"].split(" | "), kinds(cost["sac_f"]["f"])) if "token" not in a.split()]
        if "pitch" in cost: paid += [(k, False) for k in kinds(cost["pitch"])]
        if cost.get("discard"): paid.append((set(), False))
        def back(l):
            for x in l:
                if x.get("do") in ("recover", "raise", "raise_tapped", "recall", "exile_from_graveyard", "cast_freely") or x.get("do") == "revive" and not x.get("not_src") or x.get("do") == "regrow" and ("counters" in x or "other" in x["f"].split()): yield x
                for v in x.values():
                    if isinstance(v, list) and v and isinstance(v[0], dict): yield from back(v)
                    elif isinstance(v, list) and v and isinstance(v[0], list):
                        for y in v: yield from back(y)
        for x in back(fx):
            for a, want in zip(x["f"].split(" | "), kinds(x["f"])):
                for have, itself in paid:
                    if itself: clash = want <= have and not ("other" in a.split() and x["do"] == "regrow")
                    else:
                        spell = lambda k: k & {"instant", "sorcery"}
                        clash = not (have and want and (bool(spell(have)) != bool(spell(want)) or bool(have & lands) != bool(want & lands)))
                    if clash: raise Refuse("a target that the cost supplies", f"{x['f']} from the graveyard")


class Ctx:
    """What "it" and "that player" mean at a point of an ability."""
    def __init__(self, event="", it=None, that=None, itself=False, spell=False):
        self.tally, self.hole, self.was, self.granted, self.mem, self.each, self.rolled = False, None, None, False, None, False, False
        self.event, self.it, self.that, self.itself, self.spell = event, it, that, itself, spell
        # (tools/forge_sets.py) where the cards went that "Remembered" means; the cost of the ability sacrifices its source
        # `paid`: what a cost has sacrificed is asked for as a set; `phase`: "that player" of a phase that is always one's own
        self.moved, self.selfsac, self.paid = None, False, None
        # (tools/forge_costs.py) how many counters came off is known
        self.counted = False
    def but(self, **k):
        c = Ctx(self.event, self.it, self.that, self.itself, self.spell)
        c.tally, c.granted, c.mem, c.moved, c.selfsac, c.paid, c.counted = self.tally, self.granted, self.mem, self.moved, self.selfsac, self.paid, self.counted
        for a, b in k.items(): setattr(c, a, b)
        return c


sys.modules.setdefault("from_forge", sys.modules[__name__])
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from forge_effects import Effects   # noqa: E402  (what abilities do)
from forge_lines import Lines       # noqa: E402  (keywords, abilities, triggers, statics)
from forge_lines import text_keywords   # noqa: E402
from forge_blocks import Blocks     # noqa: E402  (building blocks for many cards; it looks first)
# --- staples
from forge_staples import Staples   # noqa: E402  (other costs, bans on casting, added land types; before all of them)


from forge_sets import Sets         # noqa: E402  (these six are for what the others refuse)
from forge_moves import Moves       # noqa: E402
from forge_costs import Costs       # noqa: E402
from forge_events import Events     # noqa: E402
from forge_lasting import Lasting   # noqa: E402
from forge_words import Words       # noqa: E402
from forge_dungeons import Dungeons # noqa: E402
# --- late
from forge_late import Late         # noqa: E402  (the third try)
from forge_bends import Bends       # noqa: E402


class Converter(Staples, Blocks, Lines, Effects, Card):
    pass


class General(Dungeons, Words, Lasting, Events, Costs, Moves, Sets, Converter):
    """The second try, for cards that `Converter` refuses. Empty as long as none of the six has anything in it."""
    teaches = any(not n.startswith("__") for c in (Words, Lasting, Events, Costs, Moves, Sets) for n in vars(c))


# --- late
class Latest(Bends, Late, General):
    """The third try, for cards that `General` refuses as well: whatever it takes, the entries of all others stay as they are."""


# what was watched in ten copies and lay in hand: a note for whoever builds with it
SELDOM = {"Recoup": "the pilot hardly ever casts it", "Nightmares and Daydreams": "the pilot hardly ever casts it: cards out of an opponent's library are worth nothing to it", "Mystic Speculation": "the pilot hardly ever casts it",
          "Divine Light": "the pilot hardly ever casts it", "Leyline of Sanctity": "the pilot hardly ever casts it from hand; in the opening hand it does begin on the battlefield"}


class Forge:
    """A checkout of Forge: scripts by card name."""
    def __init__(self, root):
        self.root = pathlib.Path(root)
        self.cards = self.root / "forge-gui/res/cardsfolder"
        if not self.cards.is_dir(): sys.exit(f"no card scripts in {self.cards}: name a checkout of Forge with --forge")
        self.kinds = types_of(self.root)
        self._index = None
        # tokens with the same definition get the same name
        self.have = {}
        for f in sorted((ROOT / "data/cards").glob("*.json")):
            for n, t in json.loads(f.read_text(encoding="utf-8")).get("tokens", {}).items(): self.have[n] = t
        self.new = {}
        self.cls = None
        # what the library calls its tokens: they keep their names, whatever is converted first and whatever comes in later
        lib = ROOT / "data/library/works.json"
        self.named = json.loads(lib.read_text(encoding="utf-8"))["tokens"] if lib.exists() else {}
        self.called = {self.bare(t): n for n, t in self.named.items()}
        # what stands on a token (tools/forge_text.py)
        self.said = {}
    @staticmethod
    def bare(t):
        """What makes a token what it is, to find one like it. (Words that came into the entries later than the names don't count: defender beside `cant_attack`, `star`.)"""
        t = {k: v for k, v in t.items() if k not in ("value", "play", "note") and v not in ("", [])}
        if "cant_attack" in t.get("kw", "").split(): t["kw"] = " ".join(w for w in t["kw"].split() if w != "defender")
        return json.dumps(t, sort_keys=True).replace(', "star": true', "")
    def make(self, *a):
        """A converter for a script, or for one side of it, or a token."""
        return (self.cls or Converter)(self, *a)
    @staticmethod
    def slug(name):
        s = unicodedata.normalize("NFD", name.lower().replace(" // ", " "))
        s = re.sub(r"[^a-z0-9 _-]", "", "".join(c for c in s if not unicodedata.combining(c)))
        return re.sub(r"[ -]+", "_", s)
    def script(self, name):
        """The script of a card, or None."""
        s = self.slug(name)
        for p in (self.cards / s[:1] / f"{s}.txt",):
            if p.exists(): return p.read_text(encoding="utf-8")
        if self._index is None:
            self._index = {}
            for p in self.cards.rglob("*.txt"):
                n = re.findall(r"^Name:(.*)$", p.read_text(encoding="utf-8"), re.M)
                for x in [*n[:1], " // ".join(n)]: self._index[x.strip()] = p
        p = self._index.get(name)
        return p.read_text(encoding="utf-8") if p else None
    def token(self, script, sized=False):
        """A token script as one of our tokens: its name (the definition goes to `new` unless there is one like it)."""
        p = self.root / f"forge-gui/res/tokenscripts/{script}.txt"
        if not p.exists(): raise Refuse("token", script)
        c = self.make(p.read_text(encoding="utf-8"))
        if sized: c.head["PT"] = "0/0"
        e = c.convert(token=True)
        t = {"type": c.facts()["type"]}
        if "PT" in c.head:
            pt = c.head["PT"].split("/")
            t["pt"] = [int(x) if x.isdigit() else 0 for x in pt]
        cols = hues(c.head.get("Colors", ""))
        if cols: t["colors"] = "".join(x for x in "WUBRG" if x in cols)
        t |= {k: v for k, v in e.items() if k not in ("value", "play")}
        # (one that says itself how large it is)
        if isinstance(t.get("pt"), str): t["stat"] = [{"p": t["pt"], "t": t["pt"]}, *t.get("stat", [])]; t["pt"] = [0, 0]
        # (Food and Clues cost {T} only where the token says so)
        bare = self.bare(t)
        for n, d in [*self.have.items(), *self.new.items()]:
            if self.bare(d) == bare: return n
        said = c.head.get("Oracle", "").replace("\\n", "\n").replace(c.name, "this token")
        if (n := self.called.get(bare)) and n not in self.have and n not in self.new: self.new[n] = t; self.said[n] = said; return n
        base = c.name.removesuffix(" Token")
        name = base if "pt" not in t else f"{base} {c.head['PT'].replace('*', 'X')}"
        words = [t.get("kw", "").replace("_", " "), " and ".join(k for k, v in COLORS.items() if v in t.get("colors", "")) or "colorless", script]
        while name in self.have or name in self.new or name in self.named:
            if not words: raise Refuse("token", script)
            name = f"{name} {words.pop(0)}".strip()
        self.new[name] = t; self.said[name] = said
        return name
    def sized(self, script):
        """Is its size given by the effect that makes it?"""
        m = re.search(r"^PT:(.*)$", (self.root / f"forge-gui/res/tokenscripts/{script}.txt").read_text(encoding="utf-8"), re.M)
        # (one that says itself what its size is counts for itself)
        return bool(m and not re.fullmatch(r"\d+/\d+", m[1].strip())) and "CharacteristicDefining$ True" not in (self.root / f"forge-gui/res/tokenscripts/{script}.txt").read_text(encoding="utf-8")
    def sizes(self, script):
        """[power, toughness] of a token script, None where it doesn't say."""
        m = re.search(r"^PT:(.*)/(.*)$", (self.root / f"forge-gui/res/tokenscripts/{script}.txt").read_text(encoding="utf-8"), re.M)
        return [int(x) if x.strip().isdigit() else None for x in m.groups()] if m else [None, None]
    def convert(self, name):
        """(entry, facts) of a card; raises Refuse."""
        s = self.script(name)
        if s is None: raise Refuse("no script", name)
        return self.convert_text(name, s)
    def convert_text(self, name, s):
        """The same for a script that is at hand. What the plain converter refuses, `General` may know."""
        try: return self.attempt(name, s)
        except Refuse as x:
            if not General.teaches or self.cls: raise
            # --- late
            for cls in (General, Latest):
                self.cls = cls
                try: return self.attempt(name, s)
                except Refuse as why: self.why = why   # (what the last try stumbled over)
                finally: self.cls = None
            # (the first reason is the one that is told: the part that is missing)
            raise x from None
    def attempt(self, name, s):
        before = dict(self.new)
        try:
            e, facts = self._convert(name, s)
            if name in SELDOM: e = e | {"play": "; ".join(x for x in (e.get("play"), SELDOM[name]) if x)}
            return e, facts
        except Refuse:
            self.new = before
            raise
        except (TypeError, KeyError, ValueError, AttributeError, IndexError) as x:
            # a parameter is missing or has a form that nothing here expects
            self.new = before
            raise Refuse("unexpected form", repr(x))
    def _convert(self, name, s):
        sides = [x.strip("\n") for x in re.split(r"\nALTERNATE\s*\n", s)]
        c = self.make(sides[0])
        mode = c.head.get("AlternateMode")
        if len(sides) == 1: return c.convert(), c.facts()
        if len(sides) == 2 and mode in ("DoubleFaced", "Split") or mode == "Modal" and "Land" not in sides[1].split("Types:")[1].split("\n")[0]: return self.two_faces(c, self.make(sides[1]), mode)
        if mode == "Adventure" and len(sides) == 2:
            e = c.convert()
            h = self.make(sides[1])
            d = {"type": h.facts()["type"].split(" — ")[0]} | h.convert()
            cost = payable(braces(h.head["ManaCost"]))
            d["colors"] = "".join(x for x in "WUBRG" if x in cost)
            self.add_half(h.name, d)
            e["adventure_half"] = [h.name, cost]
            return e, c.facts()
        if mode == "Modal" and len(sides) == 2:
            h = self.make(sides[1])
            if not h.is_("Land"): raise Refuse("double-faced card", mode)
            e = c.convert()
            self.add_half(h.name, {"type": h.facts()["type"]} | h.convert())
            e["back"] = h.name
            return e, c.facts()
        if mode == "Prepare" and len(sides) == 2 and hasattr(c, "prepares"):
            c.preparing = sides[1]
            return c.convert(), c.facts()
        # --- late
        if mode == "Omen" and len(sides) == 2 and hasattr(c, "omens"): return c.omens(self.make(sides[1])), c.facts()
        raise Refuse("double-faced card" if mode in ("DoubleFaced", "Modal") else "two halves", str(mode))
    def two_faces(self, c, h, mode):
        """Cards that transform, cards with another card on the back, split cards."""
        mv = lambda x: sum(int(y) if y.isdigit() else y != "X" for y in re.findall(r"\{(\w+)(?:/\w)?\}", x))
        if mode == "Split" and "Room" in c.head["Types"].split(): return self.a_room(c, h)
        if mode == "Split":
            after = "Aftermath" in h.k
            if after: h.k.remove("Aftermath")
            fuse = "Fuse" in c.k or "Fuse" in h.k
            for x in (c, h): x.k = [k for k in x.k if k != "Fuse"]
            a, b = c.convert(), h.convert()
            facts = c.facts()
            if after:
                if set(a) & {"disturb", "adventure_half"}: raise Refuse("two halves", mode)
                cost = braces(h.head["ManaCost"])
                if "{X}" in cost: raise Refuse("two halves", "aftermath with X")
                self.add_half(h.name, {"type": h.facts()["type"], "colors": "".join(x for x in "WUBRG" if x in cost)} | {k: v for k, v in b.items() if k != "colors"})
                a["disturb"] = [h.name, payable(cost)]
                a["note"] = "; ".join(x for x in (a.get("note"), "its mana value outside the stack is that of the first half") if x)
                return a, facts
            if c.types != h.types: raise Refuse("two halves", "of different types")
            costs = [braces(x.head["ManaCost"]) for x in (c, h)]
            if any(re.search(r"X|/|C", x) for x in costs): raise Refuse("two halves", "their costs")
            if any(set(x) - {"spell", "needs", "play", "trick", "note"} or "spell" not in x for x in (a, b)): raise Refuse("two halves", str(sorted(set(a) | set(b))))
            if "'x" in str(a) + str(b) or "x >=" in str(a) + str(b): raise Refuse("two halves", "X")
            n = [sum(int(x) for x in re.findall(r"\{(\d+)\}", y)) for y in costs]
            facts["cost"] = (f"{{{sum(n)}}}" if sum(n) else "") + "".join("{%s}" % x for y in costs for x in re.findall(r"\{([WUBRG])\}", y))
            facts["text"] = c.facts()["text"] + "\n" + h.facts()["text"]
            e = {"split": True, **({} if fuse else {"one_half": True}), "spree": [{"cost": x, "do": y["spell"]} for x, y in zip(costs, (a, b))], "note": "each half has the colours of both"}
            if a.get("play") or b.get("play"): e["play"] = "; ".join(dict.fromkeys(x for x in (a.get("play"), b.get("play")) if x))
            return e, facts
        c.other_face, h.other_face = h.name, c.name
        dis = next((x for x in c.k if x.startswith("Disturb:")), None)
        if dis: c.k.remove(dis)
        e = c.convert()
        b = h.convert()
        f = h.facts()
        # (the engine reads keywords from the text of cards, and this one is no card)
        if (k := text_keywords(f["text"])): b["kw"] = join(b.get("kw", ""), " ".join(k))
        d = {"type": f["type"]}
        if "power" in f: d["pt"] = [int(x) if x.isdigit() else 0 for x in (f["power"], f["toughness"])]
        if mode == "Modal":
            cost = payable(braces(h.head["ManaCost"]))
            if "{X}" in cost or b.get("kicker") or b.get("other"): raise Refuse("double-faced card", "the back's cost")
            d["colors"] = "".join(x for x in "WUBRG" if x in cost)
            e["adventure_half"] = [h.name, cost]
            if not h.permanent: e["half_mode"] = True
        else:
            # (its mana value is that of the front)
            if mv(c.facts()["cost"]): d["cost"] = "{%d}" % mv(c.facts()["cost"])
        self.add_half(h.name, d | b)
        # (a Siege: an opponent protects it, and its other face is cast when it is defeated: src/battles.rs)
        if c.is_("Battle"):
            e |= {"siege": h.name, "charges": int(c.head["Defense"]), "marks": True, "value": 0}
            return e, c.facts()
        if dis: e["disturb"] = [h.name, c.mana_cost(dis.split(":")[1], dis)]
        elif mode != "Modal" and h.name not in str(e): raise Refuse("double-faced card", "nothing turns it")
        return e, c.facts()
    def a_room(self, c, h):
        """A Room: the card is its left half, and three entries among the tokens stand for the right half, for both and for neither (`Rules::room`)."""
        c.door, h.door = 1, 2
        costs = [payable(braces(x.head["ManaCost"])) for x in (c, h)]
        if any("X" in x for x in costs): raise Refuse("two halves", "a Room with X")
        a, b = c.convert(), h.convert()
        # (what happens as its door opens has happened: afterwards the half does nothing)
        for x in (a, b):
            if set(x) <= {"trig", "value", "note", "play"} and all(t["on"] == "opened" for t in x.get("trig", [])): x["value"] = 0
        facts = c.facts(); left, right = facts["name"] if "name" in facts else c.name, h.name
        both, shut = f"{left} // {right}", f"{left} (locked)"
        lists = {"trig", "act", "stat", "mana", "permits", "lend", "damage", "twice", "mints", "growth", "bans", "dues"}
        two = {}
        for k in dict.fromkeys([*a, *b]):
            if k in a and k in b and k not in lists | {"value", "note", "play"}: raise Refuse("two halves", f"a Room with {k} twice")
            two[k] = a[k] + b[k] if k in a and k in b and k in lists else a.get(k, 0) + b.get(k, 0) if k == "value" else "; ".join(x[k] for x in (a, b) if k in x) if k in ("note", "play") else a.get(k, b.get(k))
        if set(a) & {"other", "kicker", "needs", "spell"} or set(b) & {"other", "kicker", "needs", "spell"}: raise Refuse("two halves", "a Room of another kind")
        door = lambda n: {"cost": costs[n - 1], "sorcery": True, "do": [{"do": "unlock", "name": both, "door": n}]}
        ty = {"type": facts["type"]}
        n = [sum(int(x) for x in re.findall(r"\{(\d+)\}", y)) for y in costs]
        full = (f"{{{sum(n)}}}" if sum(n) else "") + "".join("{%s}" % x for y in costs for x in re.findall(r"\{([WUBRG])\}", y))
        said = lambda x: {k: v for k, v in x.items() if k not in ("play", "note")}
        for name, d in ((right, ty | {"cost": costs[1]} | said(b) | {"act": b.get("act", []) + [door(1)]}), (both, ty | {"cost": full} | said(two)),
                        (shut, ty | {"act": [{"cost": costs[0], "sorcery": True, "do": [{"do": "unlock", "name": left, "door": 1}]}, {"cost": costs[1], "sorcery": True, "do": [{"do": "unlock", "name": right, "door": 2}]}]})):
            if name in self.have or name in self.new and self.new[name] != d: raise Refuse("double-faced card", f"another {name}")
            self.new[name] = d
        note = "; ".join(x for x in (two.get("note"), "outside the battlefield its mana value and colours are those of the first half") if x)
        facts["text"] = facts["text"] + f"\n{right} {costs[1]}\n" + h.facts()["text"]
        return a | {"act": a.get("act", []) + [door(2)], "other": {"name": right, "cost": costs[1]}, "room": [right, both, shut], "note": note} | ({"play": two["play"]} if "play" in two else {}), facts
    def add_half(self, name, d):
        d = {k: v for k, v in d.items() if k not in ("play", "value")}
        # (what isn't a card of its own has a size in two numbers)
        if isinstance(d.get("pt"), str): raise Refuse("double-faced card", "a face whose size varies")
        if name in self.have or name in self.new and self.new[name] != d: raise Refuse("double-faced card", f"another {name}")
        self.new[name] = d


def deck_list(text):
    """{name: count} of a deck list; sideboard and maybeboard are left out."""
    out, skip = {}, False
    for l in text.splitlines():
        l = l.strip()
        if re.match(r"\[?(sideboard|maybeboard|considering|tokens|metadata)", l, re.I): skip = True; continue
        if re.match(r"\[?(deck|main|mainboard|commander)", l, re.I) and not re.match(r"\d", l): skip = False; continue
        m = re.match(r"(\d+)x? +([^|(\[#*]+)", l)
        if m and not skip:
            n = m[2].strip().rstrip("+")
            out[n] = out.get(n, 0) + int(m[1])
    return out


def tribe_of(cards, facts, lead=()):
    """The creature type that most of a deck's creatures have ("the chosen type" is the deck's own, one for all its cards). `facts`: the type line by name."""
    n = {}
    for c, k in [*cards.items(), *((c, 3) for c in lead)]:
        l, _, subs = facts(c).partition(" — ")
        if "Creature" in l.split():
            for s in subs.split(): n[s] = n.get(s, 0) + k
    return max(sorted(n), key=n.get) if n else ""


def scryfall(names):
    """Facts from Scryfall, 75 cards a request."""
    out = {}
    for k in range(0, len(names), 75):
        body = json.dumps({"identifiers": [{"name": n.split(" // ")[0]} for n in names[k:k + 75]]}).encode()
        q = urllib.request.Request("https://api.scryfall.com/cards/collection", body, {"User-Agent": "podsim/0.1", "Accept": "application/json", "Content-Type": "application/json"})
        for c in json.load(urllib.request.urlopen(q, timeout=60))["data"]:
            f = (c.get("card_faces") or [c])[0] if "oracle_text" not in c else c
            o = dict(cost=f.get("mana_cost", ""), type=f.get("type_line", c["type_line"]), power=f.get("power"), toughness=f.get("toughness"), text=f.get("oracle_text", ""))
            out[c["name"].split(" // ")[0]] = {a: b for a, b in o.items() if b is not None}
    return out


def by_hand():
    """Every card with an entry of ours, and those that need none."""
    out = {}
    for f in sorted((ROOT / "data/cards").glob("*.json")): out |= json.loads(f.read_text(encoding="utf-8")).get("cards", {})
    return out


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("cards", nargs="*"); ap.add_argument("--forge", default=os.environ.get("FORGE", "")); ap.add_argument("--deck")
    ap.add_argument("--out"); ap.add_argument("--oracle", action="store_true"); ap.add_argument("--scryfall", action="store_true"); ap.add_argument("--all", action="store_true")
    a = ap.parse_args()
    forge = Forge(a.forge or ".")
    names = list(a.cards) + (list(deck_list(pathlib.Path(a.deck).read_text(encoding="utf-8"))) if a.deck else [])
    have = by_hand()
    known = json.loads((ROOT / "data/oracle.json").read_text(encoding="utf-8"))
    entries, facts, no, old, done = {}, {}, {}, [], 0
    for n in names:
        if n.split(" // ")[0] in have and not a.all:
            # an entry without facts: the engine needs both
            if n.split(" // ")[0] not in known and (t := forge.script(n)): facts[n.split(" // ")[0]] = Converter(forge, t.split("\nALTERNATE\n")[0]).facts()
            old.append(n); continue
        try: e, o = forge.convert(n)
        except Refuse as x: no[n] = x; continue
        n = n.split(" // ")[0]
        facts[n] = o; done += 1
        # basic lands and cards without rules need no entry
        if not o["type"].startswith("Basic ") and o["text"]: entries[n] = e
    if a.scryfall and facts: facts |= {k: v for k, v in scryfall(list(facts)).items() if k in facts}
    if a.out:
        file = {"source": "converted from the card scripts of Forge (https://github.com/Card-Forge/forge, GPL-3.0) by tools/from_forge.py", "tokens": forge.new, "cards": entries}
        pathlib.Path(a.out).write_text(json.dumps(file, indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    else:
        for n, e in entries.items(): print(json.dumps(n, ensure_ascii=False) + ": " + json.dumps(e, ensure_ascii=False) + ",")
        if forge.new: print("tokens: " + json.dumps(forge.new, ensure_ascii=False))
    if a.oracle:
        path = ROOT / "data/oracle.json"
        o = json.loads(path.read_text(encoding="utf-8"))
        path.write_text(json.dumps(dict(sorted((facts | o).items())), indent=1, ensure_ascii=False) + "\n", encoding="utf-8")
    for n, x in no.items(): print(f"refused  {n}: {x}", file=sys.stderr)
    print(f"{len(names)} cards: {len(old)} mapped already, {done} converted, {len(no)} refused", file=sys.stderr)


if __name__ == "__main__":
    main()
