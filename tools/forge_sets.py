"""Named sets, numbers and conditions about them, filters: what an effect moved, other players' numbers, two numbers compared, what the source is (engine: src/sets.rs).
See tools/from_forge.py. This class comes into play on the second try only (`General` in tools/from_forge.py): a card that the plain converter
takes is never read by it, so its entry stays as it is. A method here goes first and asks `super()` for what it doesn't know.

The memory of an ability: `c.moved` says where the cards went that an earlier part "remembers" (graveyard, hand, exile, battlefield, left); the engine keeps them until
the next `track`. Everything that asks for "Remembered" cards then means that set: as a number, as a condition, as a filter word, as what an effect applies to."""
import re

from from_forge import P, Ctx, Num, Refuse, TYPES, KEYWORDS, COLORS, join

OUTLAWS = ("Assassin", "Mercenary", "Pirate", "Rogue", "Warlock")
# words of filters: Forge's -> ours, where a card that isn't on the battlefield can be asked too
ANYWHERE = {"withDefender": "defender", "hasKeywordFlash": "flash", "withFlash": "flash", "!Historic": "unhistoric", "hasManaAbility": "makes_mana", "hasAbility Activated.hasTapCost": "taps",
            "withToxic": "toxic", "powerLTtoughness": "stout", "toughnessGTpower": "stout", "MonoColor": "mono", "!Outlaw": " ".join("non-" + x for x in OUTLAWS)}
# ... and for permanents only
HERE = {"!HasCounters": "unmarked", "counters_EQ0_P1P1": "ungrown", "Attached": "on_src", "AttachedTo Creature": "worn:{creature}", "AttachedTo Creature.EquippedBy": "worn:{bearer}", "AttachedTo Creature.EnchantedBy": "worn:{bearer}",
        "YouOwn": "yours", "YouDontOwn": "foreign", "OppOwn": "foreign", "powerGTbasePower": "swollen", "wasDealtDamageThisTurn": "hurt", "!ThisTurnEntered": "settled", "!attackedThisTurn": "calm", "nonAttacking": "calm_now"}
del HERE["nonAttacking"]
# a number of a player, asked as if that player were "you"
OF_PLAYER = {"LifeTotal": "life", "CardsInHand": "hand", "CardsInLibrary": "library", "CardsInGraveyard": "gy#any", "LifeLostThisTurn": "life_lost", "Counters.Poison": "poison", "CardsDrawn": "drawn",
             "TotalCommanderCastFromCommandZone": "commander_casts", "SpellsCastThisTurn": "spells_cast"}
THAT = r"(?:TargetedPlayer|PlayerCountRemembered|RememberedPlayer|TriggeredPlayer|TriggeredTarget|TriggeredDefendingPlayer|TriggeredActivator|TriggeredAttackedTarget)"
BOOK = {"Mill": {"RememberMilled"}, "Discard": {"RememberDiscarded"}, "Sacrifice": {"RememberSacrificed"}, "SacrificeAll": {"RememberSacrificed"}, "Destroy": {"RememberDestroyed", "RememberLKI"}, "DestroyAll": {"RememberDestroyed", "RememberLKI"},
        "ChangeZone": {"RememberChanged", "RememberLKI"}, "ChangeZoneAll": {"RememberChanged", "RememberLKI"}, "Dig": {"RememberChanged"}, "Draw": {"RememberDrawn"}, "Token": {"RememberTokens"}, "CopyPermanent": {"RememberTokens"}}
MARKS = {"RememberChanged", "RememberMilled", "RememberDiscarded", "RememberSacrificed", "RememberDestroyed", "RememberDrawn", "RememberTargets", "RememberObjects", "RememberLKI", "RememberTokens", "RememberDamaged", "RememberTapped",
         "RememberFound", "RememberSearched", "RememberControlled", "RememberPumped", "RememberCounteredCMC", "RememberOriginalTokens"}
# who asks about them later
ASKS = re.compile(r"\bRemembered(LKI)?\$|Defined\$ Remembered(LKI|Card)?\b(?!C)|Count\$Remembered(Size|Number)|\bIsRemembered\b")
NAMED = {"Monarch": "monarch", "FatefulHour": "life <= 5", "Revolt": "left#you >= 1", "Raid": "raiders >= 1", "Domain": None}


class Sets:
    # ---- filters
    def alt(self, s, zone, stack=False):
        """The words that only this converter knows are taken out first, the rest is for the others."""
        head, _, rest = s.partition(".")
        if head not in TYPES and "." not in s and "+" in s: head, _, rest = s.partition("+")
        words, mine = [w for w in rest.split("+") if w], []
        left = []
        # (a player can be dealt damage, too: no filter for permanents says that)
        if head == "Any" and words: raise Refuse("target", s)
        for w in words:
            x = self.one_word(w, words, zone, stack, s)
            if x is None: left.append(w)
            elif x: mine.append(x)
        out = super().alt(head + ("." + "+".join(left) if left else ""), "graveyard" if zone == "moved" else zone, stack)
        return join(out if out != "any" or not mine else "", *mine) or "any"
    def one_word(self, w, words, zone, stack, s):
        c = self.about
        if w in ANYWHERE: return ANYWHERE[w]
        if w in ("IsRemembered", "!IsRemembered"):
            if not c or not c.moved: return None
            return "moved" if w[0] != "!" else "unmoved"
        if zone == "moved":
            # (what has moved is asked as it is, or as it was: whose it is counts)
            if w in ("YouCtrl",): return "you"
            if w == "YouOwn": return "yours"
            if w in ("OppCtrl", "YouDontCtrl"): return "opp"
            if w in ("OppOwn", "YouDontOwn"): return "foreign"
            if re.fullmatch(r"in(Real)?Zone(Graveyard|Exile|Hand|Battlefield)", w) and c and c.moved and w.lower().endswith(c.moved): return ""
        if zone != "battlefield": return None
        if w == "YouOwn" and ("YouCtrl" in words or "IsCommander" in words): return None
        if w in HERE and not stack: return HERE[w]
        if (m := re.fullmatch(r"counters_(GE|GT|LE|LT|EQ)(\d+)_P1P1", w)) and w != "counters_GE1_P1P1" and not stack:
            n = int(m[2]); lo, hi = {"GE": (n, None), "GT": (n + 1, None), "LE": (None, n), "LT": (None, n - 1), "EQ": (n, n)}[m[1]]
            return " ".join([f"plus>={{{lo}}}"] * (lo is not None) + [f"plus<={{{hi}}}"] * (hi is not None))
        # ("that player controls": whoever the event or the target is about)
        if re.fullmatch(r"ControlledBy (Player\.)?(Triggered(Target|DefendingPlayer|AttackedTarget|Player|Activator|CardController)|TargetedPlayer|Remembered)|TargetedPlayerCtrl|RememberedPlayerCtrl", w) and c and not stack:
            who = re.sub(r"ControlledBy (Player\.)?|Ctrl$", "", w)
            try: return "theirs" if self.players(who if who != "RememberedPlayer" else "Remembered", c) == "that_player" else None
            except Refuse: return None
        return None

    # ---- numbers
    def player_num(self, v):
        """What a number of a player is called, or None."""
        if v in OF_PLAYER: return OF_PLAYER[v]
        if (m := re.fullmatch(r"(Highest|Lowest)(.+)", v)): return None
        if (m := re.fullmatch(r"Valid ([^$/]+)", v)) and all("YouCtrl" in a or "YouOwn" in a for a in m[1].split(",")): return "#" + self.filt(m[1].replace("YouOwn", "YouCtrl"))
        if (m := re.fullmatch(r"ValidGraveyard ([^$/]+)", v)) and all("YouOwn" in a or "YouCtrl" in a for a in m[1].split(",")): return "gy#" + self.filt(m[1], "graveyard")
        if (m := re.fullmatch(r"ThisTurnEntered_Battlefield_([^$/]+)", v)) and all("YouCtrl" in a for a in m[1].split(",")): return "entered#" + self.filt(m[1])
        return None
    aiming = own_size = at_player = False
    reminds = None
    its = ("sacrificed", "hurt")
    def own_mv(self): return sum(int(x) if x.isdigit() else x != "X" for x in self.head.get("ManaCost", "0").replace("no cost", "0").split())
    def of_that(self, v, c):
        """A filter for what "that player" controls, as that player would say it; None if it isn't one."""
        out = []
        for a in v.split(","):
            h, _, rest = a.partition("."); words = rest.split("+")
            mine = [w for w in words if self.is_that(w, c)]
            if len(mine) != 1: return None
            out.append(h + "." + "+".join(["YouCtrl"] + [w for w in words if w not in mine]))
        return self.filt(",".join(out))
    def is_that(self, w, c):
        m = re.fullmatch(r"ControlledBy (?:Player\.)?(Triggered(?:Target|DefendingPlayer|AttackedTarget|Player|Activator|CardController)|TargetedPlayer|Remembered)|(TargetedPlayer|RememberedPlayer|Defender)Ctrl", w)
        if not m: return False
        who = m[1] or {"RememberedPlayer": "Remembered", "Defender": "TriggeredDefendingPlayer"}.get(m[2], m[2])
        if who == "TargetedPlayer" and self.at_player: return True
        try: return self.players(who, c) == "that_player"
        except Refuse: return False
    def moved_f(self, v): return self.all_(self.filt(v, "moved"))
    def all_(self, f): return "any" if f == "permanent" else f
    def count(self, v, c=None):
        v0, mods = v, ""
        if (m := re.fullmatch(r"(.*?)((?:/(?:Times|Plus|Minus|Twice|Thrice|HalfDown|HalfUp|NMinus|LimitMax)[.\w]*)+)", v)): v, mods = m[1], m[2]
        n = self.known(v, c)
        if n is None: return super().count(v0, c)
        return self.modified(n if isinstance(n, Num) else Num(0, [(1, n)]), mods, v0, c)
    def modified(self, n, mods, v0, c):
        """The modifiers as the general form reads them, for a number that it doesn't know."""
        for m in [x for x in mods.split("/") if x]:
            w, _, k = m.partition(".")
            one = len(n.terms) == 1 and not n.k and n.terms[0][0] == 1
            if w in ("Twice", "Thrice"): n = n.times(2 if w == "Twice" else 3)
            elif w in ("HalfDown", "HalfUp") and one: n = Num(0, [(1, ("half " if w == "HalfDown" else "half_up ") + n.terms[0][1])])
            elif w in ("Times", "Plus", "Minus") and k.isdigit(): n = n.times(int(k)) if w == "Times" else n.plus(int(k) * (1 if w == "Plus" else -1))
            elif w in ("Plus", "Minus") and k in self.svars: n = n.add(self.expr(k, c).times(1 if w == "Plus" else -1))
            elif w == "LimitMax" and k.isdigit() and one and " " not in n.terms[0][1].split("#")[0]: n = Num(0, [(1, f"most {k} {n.terms[0][1]}")])
            else: raise Refuse("number", v0)
        return n
    def known(self, v, c):
        """One number without its modifiers: a term, a `Num`, or None."""
        moved = c and c.moved
        if v == "Sets$Excess": return "excess"
        if v == "TriggerCount$Amount" and c and c.event == "counters_put": return "amount"
        if (m := re.fullmatch(r"(?:Remembered(?:LKI)?\$|Count\$Remembered)(Amount|Size|Number|CardPower|CardToughness|CardManaCost|Valid (.+))", v)) and moved:
            if m[2]: return "moved#" + self.moved_f(m[2])
            return {"CardPower": "movedpower#any", "CardToughness": "movedtoughness#any", "CardManaCost": "movedmv#any"}.get(m[1], "moved#any")
        # (what has moved to a graveyard is asked by itself: another card there may have the same name)
        if (m := re.fullmatch(r"Count\$Valid(?:Graveyard|Exile|Hand|Library) (.+)", v)) and "IsRemembered" in m[1]:
            if not moved or any("+IsRemembered" not in a and ".IsRemembered" not in a for a in m[1].split(",")): return None
            return "moved#" + self.moved_f(re.sub(r"\+?\bIsRemembered\b", "", m[1]).replace(".+", ".").replace(".,", ",").rstrip("."))
        # (the target of this very effect)
        if self.aiming and (m := re.fullmatch(r"(?:Targeted|ThisTargetedCard)\$Card(Power|Toughness|ManaCost)", v)): self.own_size = True; return {"Power": "it.power", "Toughness": "it.toughness", "ManaCost": "it.mv"}[m[1]]
        if c and c.it == "countered" and v in ("Count$RememberedNumber", "SpellTargeted$CardManaCostLKI", "SpellTargeted$CardManaCost", "Targeted$CardManaCost", "TargetedLKI$CardManaCost"): return "target_mv"
        # what a cost has sacrificed
        w = re.sub(r"^TriggerRemembered\$", "Sacrificed$", v) if self.reminds == "Sacrificed" else v
        if (m := re.fullmatch(r"Sacrificed\$(CardPower|CardToughness|CardManaCost|Valid (.+))", w)) and c:
            if c.it == "sacrificed" and not m[2]: return {"CardPower": "it.power", "CardToughness": "it.toughness"}.get(m[1], "it.mv")
            if c.paid and not c.moved or c.spell and "sac_cost" in self.e and not c.moved:
                self.asks_paid = True
                return "moved#" + self.moved_f(m[2]) if m[2] else {"CardPower": "movedpower#any", "CardToughness": "movedtoughness#any"}.get(m[1], "movedmv#any")
        if (m := re.fullmatch(r"TriggeredCard(LKICopy)?\$Card(Power|Toughness|ManaCost)(LKI)?", v)) and c and c.event in ("sacrificed", "play_land", "discards", "buried"): return {"Power": "it.power", "Toughness": "it.toughness", "ManaCost": "it.mv"}[m[2]]
        if re.fullmatch(r"TriggeredCard(LKICopy)?\$CardManaCost(LKI)?", v) and c and c.itself: return Num(self.own_mv())
        if v == "Count$CardsInYourHand": return "hand"
        if v == "Count$MostProminentCreatureType Creature.YouCtrl": return "you{same_type}"
        if (m := re.fullmatch(r"Count\$Valid ([^$]+)\$DifferentCard(Power|ManaCost)", v)): return ("powers#" if m[2] == "Power" else "mvs#") + self.filt(m[1])
        if re.fullmatch(r"TriggeredCard(LKICopy)?\$CardNumColors", v) and c and (c.it == "event" or c.event in ("cast", "magecraft")): return "it.colors"
        if v == "PlayerCountPropertyYou$CardsDiscardedThisTurn": return "discarded#you"
        # ("that player controls": asked as if that player were you)
        if (m := re.fullmatch(r"Count\$Valid ([^$]+)", v)) and c and (x := self.of_that(m[1], c)): return "that{#%s}" % x
        if (m := re.fullmatch(r"Count\$ValidHand Card\.RememberedPlayerCtrl|Count\$ValidLibrary Card\.RememberedPlayerOwn", v)) and c and c.that == "each": return "that{hand}" if "Hand" in v else "that{library}"
        # "that player": the target, each of several, or whom the event is about
        if (m := re.fullmatch(THAT + r"\$(.+)", v)) and c and (c.that in ("target", "each", "event") or self.at_player):
            who = v.split("$")[0]
            if who == "TargetedPlayer" and self.at_player: return (x := self.player_num(m[1])) and "that{%s}" % x
            who = {"PlayerCountRemembered": "Remembered", "RememberedPlayer": "Remembered"}.get(who, who)
            if who == "Remembered" and c.that != "each" or who == "TargetedPlayer" and c.that != "target" or who.startswith("Triggered") and c.that != "event": return None
            if self.players(who, c) != "that_player" or (x := self.player_num(m[1])) is None: return None
            return "that{%s}" % x
        if (m := re.fullmatch(r"PlayerCount(Opponents|RegisteredOpponents|Players|DefinedNonTriggeredTarget)\$(Highest|Lowest)?(.+)", v)):
            if m[1] == "Players" and not m[2] and m[3] == "Amount": return Num(1, [(1, "opps")])
            if (h := re.fullmatch(r"Condition(GE|LE|EQ|GT|LT)(\d+) (.+)", m[3])) and "Opponents" in m[1] and not m[2]:
                x = self.player_num(h[3])
                return x and "opps_if{%s}" % self.compare(Num(0, [(1, x)]), h[1] + h[2])
            if m[3] == "HasPropertyLostLifeThisTurn" and "Opponents" in m[1]: return "opps_if{life_lost >= 1}"
            if m[3] == "HasPropertyhasMoreLifeThanYou" and "Opponents" in m[1]: return None
            x = self.player_num(m[3])
            if x is None: return None
            k = {("Opponents", "Highest"): "opps_max", ("Opponents", "Lowest"): "opps_min", ("Opponents", None): "opps_sum", ("RegisteredOpponents", None): "opps_sum", ("Players", "Highest"): "players_max", ("Players", "Lowest"): "players_min", ("DefinedNonTriggeredTarget", "Highest"): "others_max"}.get((m[1], m[2]))
            if m[1].startswith("Defined") and not (c and c.that == "event"): return None
            return k and "%s{%s}" % (k, x)
        if v in ("Count$LifeYouLostThisTurn", "PlayerCountPropertyYou$LifeLostThisTurn"): return "life_lost"
        if v == "Count$LifeOppsLostThisTurn": return "opps_sum{life_lost}"
        if v == "Count$TotalOppPoisonCounters": return "opps_sum{poison}"
        if v == "Count$YourStartingLife": return Num(40)
        if (m := re.fullmatch(r"Count\$Devotion\.(\w+)(?:\.(\w+))?", v)) and all(x is None or x.lower() in COLORS for x in m.groups()) and (m[2] or m[1] in ("White", "Green")):
            return "devotion:" + "".join(COLORS[x.lower()] for x in m.groups() if x)
        if v == "Count$CardToughness": return "src.toughness"
        if v == "Count$CardCounters.ALL": return "src.marks"
        if re.fullmatch(r"TriggeredCard(LKICopy)?\$CardCounters\.ALL", v) and c and (c.itself or c.it == "event"): return "src.marks" if c.itself else "it.marks"
        if re.fullmatch(r"TriggeredCard(LKICopy)?\$CardToughness", v) and c and (c.itself or c.it == "event"): return "src.toughness" if c.itself else "it.toughness"
        # (what a cost has sacrificed is the source itself)
        if (m := re.fullmatch(r"Sacrificed\$Card(Power|Toughness)", v)) and c and c.event == "act" and c.selfsac: return "src." + m[1].lower()
        for a, w in (("Monarch", "monarch"), ("wasCastFromExile", "from_exile"), ("PromisedGift", "x >= 1"), ("Threshold", None)):
            if w and (m := re.fullmatch(r"Count\$%s\.(\d+)\.(\d+)" % a, v)): return self.either(int(m[1]), int(m[2]), w)
        if (m := re.fullmatch(r"Count\$Valid ([^$]+)\$GreatestCardToughness", v)): return "maxtoughness#" + self.filt(m[1])
        if (m := re.fullmatch(r"Count\$ValidGraveyard ([^$]+)\$CardTypes(Permanent)?", v)) and all("YouOwn" in a or "YouCtrl" in a for a in m[1].split(",")):
            f = self.filt(m[1], "graveyard")
            return "gytypes#" + (f if not m[2] else join("" if f == "any" else f, "noninstant nonsorcery"))
        if (m := re.fullmatch(r"Count\$ValidGraveyard ([^$]+)\$CardTypes", v)) and not re.search("You|Opp", m[1]): return "allgytypes#" + self.filt(m[1], "graveyard")
        if v in ("Count$ValidLibrary Card.YouOwn", "Count$ValidLibrary Card.YouCtrl"): return "library"
        if v == "Count$MostCardName Land.YouCtrl": return "same_lands"
        if v == "Count$Party": return "party"
        if (m := re.fullmatch(r"Count\$LeftBattlefieldThisTurn (.+)", v)): return "left#" + self.filt(m[1])
        if (m := re.fullmatch(r"Number\$(\d+)", v)): return Num(int(m[1])) if m[1] != "0" else None
        return None
    def expr(self, s, c=None):
        s = s.strip()
        # (a number that stands in the place of its name)
        if "$" in s and s not in self.svars and (n := self.known(s, c)) is not None: return n if isinstance(n, Num) else Num(0, [(1, n)])
        # ("7/Minus.Y")
        if (m := re.fullmatch(r"(\d+)(/.+)", s)): return self.modified(Num(int(m[1])), m[2], s, c)
        return super().expr(s, c)

    # ---- conditions
    def compare(self, n, cmp, c=None):
        """Two numbers, "different from", and numbers that are one of two things ("1 if you have the city's blessing, else 0")."""
        m = re.fullmatch(r"(GE|GT|LE|LT|EQ|NE)(-?\w+)", cmp)
        if not m: raise Refuse("condition", cmp)
        op = m[1]; b = Num(int(m[2])) if re.fullmatch(r"-?\d+", m[2]) else self.expr(m[2], c or self.about)
        if len(n.terms) == 1 and n.terms[0][1].startswith("?") and not b.terms:
            holds = lambda x: {"GE": x >= b.k, "GT": x > b.k, "LE": x <= b.k, "LT": x < b.k, "EQ": x == b.k, "NE": x != b.k}[op]
            yes, no, k = holds(n.k + n.terms[0][0]), holds(n.k), n.terms[0][1][1:]
            if yes == no: raise Refuse("condition", cmp)
            if not yes and (" and " in k): raise Refuse("condition", cmp)
            return k if yes else k[4:] if k.startswith("not ") else "not " + k
        if not b.terms and op != "NE" or not n.terms and not b.terms: return super().compare(n, f"{op}{b.k}")
        if any(t.startswith("?") for _, t in n.terms + b.terms): raise Refuse("condition", cmp)
        if not n.terms: n, b, op = b, n, {"GE": "LE", "GT": "LT", "LE": "GE", "LT": "GT"}.get(op, op)
        if not b.terms: b = Num(b.k - n.k); n = Num(0, n.terms)
        x, y = n.out(), b.out()
        if op == "EQ": return f"{x} >= {y} and {x} <= {y}"
        return f"{x} {dict(GE='>=', GT='>', LE='<=', LT='<', NE='!=')[op]} {y}"
    def conds(self, p, pre="", c=None):
        out = []
        k = "Condition" if pre else ""
        pn, zn, cn, dn = (k + "Present", k + "Zone", k + "Compare", k + "Defined") if pre else ("IsPresent", "PresentZone", "PresentCompare", "PresentDefined")
        pres, zone, comp, d = p.get(pn), p.get(zn), p.get(cn), p.get(dn)
        def used(*names):
            for x in names: p.pop(x, None)
        named = p.get("Condition")
        if named in NAMED and NAMED[named]: p.pop("Condition"); out.append(NAMED[named])
        if not pre and p.get("Activation") in NAMED and NAMED[p["Activation"]]: out.append(NAMED[p.pop("Activation")])
        if pre and d in ("Remembered", "RememberedLKI") and c and c.moved and pres and not zone:
            out.append(self.compare(Num(0, [(1, "moved#" + self.moved_f(pres))]), comp or "GE1")); used(pn, cn, dn)
        elif pre and d in ("Remembered", "RememberedLKI", "Targeted", "ParentTarget", "ThisTargetedCard") and c and pres and not zone and comp in (None, "GE1", "EQ1", "EQ0", "GT0", "LT1") and self.thing_or(d, c) == "it":
            f = self.filt(pres)
            # (what has left the battlefield isn't known as "dealt damage this turn", nor what it wore)
            if re.search(r"\b(hurt|settled|on_src|worn|swollen|equipped|enchanted)\b", f): raise Refuse("condition", f"{d}: {pres}")
            out.append(("not " if comp in ("EQ0", "LT1") else "") + "it_is " + f); used(pn, cn, dn)
        elif pres and d in ("Equipped", "Enchanted") and not zone and comp in (None, "GE1", "EQ1", "EQ0"):
            out.append(f"#{' | '.join(join(x, 'bearer') for x in self.filt(pres).split(' | '))} {'<= 0' if comp == 'EQ0' else '>= 1'}"); used(pn, cn, dn)
        elif pres and (d in (None, "Self")) and (d == "Self" or all(re.search(r"\b(Strictly)?Self\b", a) for a in pres.split(","))) and zone in (None, "Battlefield", "Stack") and comp in (None, "GE1", "EQ1", "EQ0", "GT0", "LT1"):
            if (x := self.about_self(pres)) is not None:
                if comp in ("EQ0", "LT1"):
                    if not x or " and " in x: raise Refuse("condition", pres)
                    x = x[4:] if x.startswith("not ") else "not " + x
                if x: out.append(x)
                used(pn, cn, dn, zn)
        elif pre and d == "Sacrificed" and pres and not zone and c and comp in (None, "GE1", "EQ1", "EQ0"):
            if c.it == "sacrificed": out.append(("not " if comp == "EQ0" else "") + "it_is " + self.filt(pres)); used(pn, cn, dn)
            elif c.paid and not c.moved or c.spell and "sac_cost" in self.e and not c.moved: self.asks_paid = True; out.append(self.compare(Num(0, [(1, "moved#" + self.moved_f(pres))]), comp or "GE1")); used(pn, cn, dn)
        elif pres and not d and zone in (None, "Battlefield") and (x := self.of_that(pres, c or self.when)): out.append(self.compare(Num(0, [(1, "that{#%s}" % x)]), comp or "GE1")); used(pn, cn, zn)
        elif pres and not d and zone == "Library" and pres in ("Card.YouOwn", "Card.YouCtrl"): out.append(self.compare(Num(0, [(1, "library")]), comp or "GE1")); used(pn, cn, zn)
        elif pres and not d and zone == "Graveyard" and not re.search("You|Opp|Self", pres): out.append(self.compare(Num(0, [(1, "allgy#" + self.filt(pres, "graveyard"))]), comp or "GE1")); used(pn, cn, zn)
        # (a trigger's condition: what the event is about)
        if c is None and self.when and p.get("CheckSVar") in self.svars and p.get("CheckSVar" ) and re.search("Triggered", self.rest_text(p["CheckSVar"]) + self.svars.get(re.sub(r"^\w\w", "", p.get("SVarCompare") or ""), "")):
            out.append(self.compare(self.expr(p.pop("CheckSVar"), self.when), p.pop("SVarCompare", None) or "GE1", self.when))
        r = super().conds(p, pre, c)
        return " and ".join(out + [r] if r else out) or None
    def thing_or(self, d, c):
        try: return self.thing(d, c)
        except Refuse: return None
    def about_self(self, v):
        """"This creature is attacking / has power 4 or greater / was cast from your hand": a condition ("" if it always holds), or None where the older parts know it."""
        alts, out = v.split(","), []
        for a in alts:
            words = [w for w in re.split(r"[.+]", re.sub(r"^(Card|Permanent)\b", "", a), maxsplit=0) if w and w not in ("Self", "StrictlySelf")]
            if len(alts) == 1:
                if words in (["untapped"], ["tapped"], ["ThisTurnEntered"]): return None
                if words == ["PromisedGift"] and self.gift: return "x >= 1"
                if words in (["kicked"], ["!kicked"]): return "x >= 1" if words == ["kicked"] else "x <= 0"
                if len(words) == 1 and (m := re.fullmatch(r"counters_(GE|LE|EQ|GT|LT)(\d+)_(\w+)", words[0])):
                    if m[3] == "M1M1": raise Refuse("condition", v)
                    if m[3] != "P1P1": self.charges(m[3])
                    return self.compare(Num(0, [(1, "src.counters" if m[3] == "P1P1" else "charge")]), m[1] + m[2])
                if not words: return ""
            # (a spell on the stack was cast, unless it is a copy, which came from nowhere)
            if not self.permanent: words = [w for w in words if not (w in ("wasCast", "wasCastByYou") and len(words) > 1)]
            if any(w in ("kicked", "PromisedGift") or w.startswith("counters_") and not w.endswith("P1P1") for w in words): raise Refuse("condition", v)
            head = words.pop(0) if words and words[0] in TYPES or words and words[0] in self.lib.kinds else "Card"
            out.append(self.filt(head + ("." + "+".join(words) if words else "")))
        if any(re.search(r"\b(other|this)\b", x) for x in out): raise Refuse("condition", v)
        return "src_is " + " | ".join(out)
    def alternatives(self, v):
        """A trigger about itself with more to it: "enters untapped", "dies, if it isn't a token"."""
        a = (v or "Card").split(",")
        me = [x for x in a if re.search(r"\bSelf\b", x)]
        try: return super().alternatives(v)
        except Refuse:
            out = []
            for x in me:
                try: got, _ = super().alternatives(x)
                except Refuse:
                    k = self.about_self(x)
                    got = [("just_entered" if k is None and "ThisTurnEntered" in x else "src_untapped" if k is None and "untapped" in x else "not src_untapped" if k is None else k) or None]
                out += got
            return out, ",".join(x for x in a if x not in me) or None

    # ---- what an effect moved
    def moves(self, api, books, p, sub, c):
        """Where the cards go that a later part asks about as a set ("each creature card milled this way"), or None."""
        t = self.rest_text(sub)
        if not ASKS.search(t): return None
        k = BOOK.get(api, set())
        if not books & k:
            return None
        if books & MARKS - k: raise Refuse("what a part remembers", p.line)
        q = P(p.line)
        to = {"Mill": "graveyard", "Discard": "graveyard", "Draw": "hand", "Token": "battlefield", "CopyPermanent": "battlefield"}.get(api) or ("left" if api in ("Sacrifice", "SacrificeAll", "Destroy", "DestroyAll") else (q.get("DestinationZone") or "Hand") if api == "Dig" else q.get("Destination"))
        if q.get("Origin") == "Battlefield": to = "left"   # (a token goes nowhere)
        to = (to or "").lower()
        # ("any number of them": the engine's effect takes all or none)
        if api == "Sacrifice" and not (q.get("Amount") or "1").isdigit() and re.search(r"SacX|Optional|Any", q.line): raise Refuse("any number of them", p.line)
        # ("otherwise": without a target nothing of this happens at all)
        if "ValidTgts" in q and q.get("TargetMin", "1") != "0" and re.search(r"ConditionCompare\$ (EQ0|LT1|LE)", t): raise Refuse("otherwise, of a target that may be missing", p.line)
        if to not in ("graveyard", "hand", "left", "exile", "battlefield") or api == "Dig" and to == "graveyard": raise Refuse("what a part remembers", p.line)
        # (cards of the same effect that go there as well, but aren't meant)
        if api == "Dig" and (q.get("DestinationZone2") or "Library").lower() == to or api == "Mill" and q.get("Destination", "Graveyard") != "Graveyard": raise Refuse("what a part remembers", p.line)
        # ("you may put any number of them into your hand. You lose 3 life for each": here they are all taken)
        if api == "Dig" and q.get("ChangeNum") == "Any": raise Refuse("any number of them", p.line)
        if api == "ChangeZone" and to == "library": raise Refuse("what a part remembers", p.line)
        return to
    def track(self, to, fx, hole, sub, c, p):
        """The effect, watched. (What follows about its target happens inside: so does the watching then.)"""
        if c.moved and "ForgetOtherRemembered" not in p.line: raise Refuse("two parts that remember", p.line)
        if hole is not None and re.search(r"Targeted|ParentTarget", self.rest_text(sub)): hole[:] = [{"do": "track", "to": to, "fx": list(hole)}]
        else: fx = [{"do": "track", "to": to, "fx": fx}]
        c.moved = to
        return fx
    def thing(self, d, c):
        if d in ("Remembered", "RememberedCard", "RememberedLKI") and c.moved:
            if c.moved == "battlefield": return "each moved"
            raise Refuse("what", d)
        return super().thing(d, c)
    def apart_from(self, sub, c):
        """The first later part from which on nothing is about the targets, if the parts before are."""
        name, cut = sub, None
        while name in self.svars and name != self.stop:
            q = P(self.svars[name]); own = re.split(r"\|\s*SubAbility\$", q.line)[0]
            says = own + "".join(self.svars.get(w, "") for w in re.findall(r"\$ (\w+)", own))
            if re.search(r"\b(Targeted|ParentTarget)", says) or "ValidTgts" in q: cut = None
            elif cut is None and q.get("DB") != "Cleanup": cut = name
            name = q.get("SubAbility")
        if cut and "ValidTgts" in self.rest_text(cut): return None
        return cut if cut != sub else None
    def x_RepeatEach(self, p, c):
        """For each player, or for each permanent."""
        who, cards, sub = p.get("RepeatPlayers"), p.get("RepeatCards"), p.get("RepeatSubAbility")
        for k in ("DamageMap", "LoseLifeMap", "ChangeZoneTable"): p.take(k)
        if who in ("Player", "Targeted", "TargetedPlayer") and sub:
            if who != "Player" and c.that != "target": raise Refuse("effect RepeatEach", p.line)
            p.take("RepeatPlayers"); p.take("RepeatSubAbility")
            k = c.but(that="each"); k.it = None if c.it == "target" else c.it
            fx = self.run(sub, k)
            return [{"do": "for_each", "who": "players", "fx": fx}] if who == "Player" else fx
        if cards and sub and "UseImprinted" not in p and p.get("Zone", "Battlefield") == "Battlefield":
            for x in ("RepeatCards", "RepeatSubAbility", "Zone"): p.take(x)
            k = c.but(it="target"); k.mem, k.moved = "target", None
            return [{"do": "for_all", "f": self.filt(cards), "fx": self.run(sub, k)}]
        return super().x_RepeatEach(p, c)

    # ---- target players
    def on_player(self, p, c, make, key="Defined"):
        d, v = p.get(key), p.get("ValidTgts")
        if v and self.is_player(v):
            if d in ("ThisTargetedPlayer", "TargetedPlayer"): p[key] = d = "Targeted"
            if d == "TargetedAndYou":
                p[key] = "Targeted"
                inner = make
                make = lambda w: inner("you") + inner(w)
            t = P(p.line); hi = t.get("TargetMax") or "1"
            if hi != "1":
                # any number of target players
                most = self.svars.get(hi, hi)
                if t.get("TargetMin") != "0" or not (hi.isdigit() or most in ("PlayerCountPlayers$Amount", "PlayerCountOpponents$Amount") or most == "Count$xPaid") or v not in ("Player", "Opponent", "Player.Opponent"): raise Refuse("number of targets", f"{t.get('TargetMin')} to {hi}")
                for x in ("ValidTgts", "TargetMin", "TargetMax", key): p.take(x)
                fx = make("that_player")
                c.was, c.that, c.hole, c.each = c.that, "target", fx, True
                return [{"do": "target_players", **({"opp": True} if v != "Player" else {}), **({"max": int(hi)} if hi.isdigit() else {"max": "x"} if most == "Count$xPaid" else {}), "fx": fx}]
        return super().on_player(p, c, make, key)
    def aimed(self, p, c, fn):
        """An effect that is about a target player, where the effect itself has no word for it."""
        v = p.get("ValidTgts")
        if not v or not self.is_player(v): return None
        def make(w):
            c.was, c.that = c.that, "target"
            q = P(p.line)
            for x in ("ValidTgts", "TargetMin", "TargetMax", "TgtPrompt"): q.pop(x, None)
            for x in list(q):
                if x in p.used: q.take(x)
            fx = fn(q, c)
            p.used |= q.used
            return fx
        d = p.pop("Defined", None)
        if d and d not in ("Targeted", "ThisTargetedPlayer", "TargetedPlayer"): p["Defined"] = d
        fx = super().on_player(p, c, make) if (p.get("TargetMax") or "1") == "1" else self.on_player(p, c, make)
        if d: p["Defined"] = d; p.take("Defined")
        return fx
    def of_theirs(self, p, c, key, fn):
        """"Each creature target player controls"."""
        def make(q, c):
            v = q.get(key)
            if re.search(r"\b(You|Opp|YouDont)Ctrl\b", v or ""): raise Refuse("target", v)
            q[key] = ",".join(a if "TargetedPlayerCtrl" in a else a + ("+" if "." in a else ".") + "TargetedPlayerCtrl" for a in v.split(","))
            return fn(q, c)
        return self.aimed(p, c, make)
    def x_PutCounterAll(self, p, c): return self.of_theirs(p, c, "ValidCards", super().x_PutCounterAll) or super().x_PutCounterAll(p, c)
    def x_DestroyAll(self, p, c): return self.of_theirs(p, c, "ValidCards", super().x_DestroyAll) or super().x_DestroyAll(p, c)
    def x_ChangeZoneAll(self, p, c): return p.get("Origin") == "Battlefield" and self.of_theirs(p, c, "ChangeType", super().x_ChangeZoneAll) or super().x_ChangeZoneAll(p, c)
    def x_DamageAll(self, p, c):
        """... "and each creature they control"."""
        def make(q, c):
            if q.get("ValidPlayers") in ("Targeted", "TargetedPlayer"): q["ValidPlayers"] = "Targeted"
            if not q.get("ValidCards") or "TargetedPlayerCtrl" in q["ValidCards"]: return super(Sets, self).x_DamageAll(q, c)
            return self.no("target", q["ValidCards"])
        return self.aimed(p, c, make) or super().x_DamageAll(p, c)
    def x_Token(self, p, c): return self.of_a_size(p, c) or self.aimed(p, c, super().x_Token) or super().x_Token(p, c)
    def of_a_size(self, p, c):
        """Tokens whose power and toughness the effect says: several of them, attacking ones, those with only one of the two open."""
        s, a, b = p.get("TokenScript") or "", p.get("TokenPower"), p.get("TokenToughness")
        if not (a or b) or "," in s: return None
        if a == b and not (set(p) & {"TokenAmount", "TokenTapped", "TokenAttacking", "AtEOT", "RememberTokens", "RememberOriginalTokens"}) and p.get("TokenOwner") in (None, "You"): return None
        for x in ("TokenScript", "TokenPower", "TokenToughness"): p.take(x)
        who, end, attack = p.take("TokenOwner"), p.take("AtEOT"), p.take("TokenAttacking")
        if not (who in (None, "You") or who == "TriggeredCardController" and c.itself) or end not in (None, "Sacrifice", "Exile"): raise Refuse("token of varying size", p.line)
        fixed = self.lib.sizes(s)
        size = [self.num(x, c) if x else y for x, y in ((a, fixed[0]), (b, fixed[1]))]
        if None in size: raise Refuse("token of varying size", s)
        e = {"do": "sized_token", "name": self.lib.token(s, sized=True), "n": size[0]}
        if size[1] != size[0]: e["t"] = size[1]
        n = self.num(p.take("TokenAmount") or "1", c)
        if n != 1: e["count"] = n
        if p.take("TokenTapped") == "True": e["tapped"] = True
        if attack:
            if attack != "True" or "tapped" not in e or c.event not in ("attack_self", "attack", "attack_with"): raise Refuse("token", p.line)
            e["attacking"] = True
        if end and n != 1: raise Refuse("token of varying size", p.line)
        return [e] + ([{"do": "at_end", "how": end.lower(), "to": "it"}] if end else [])
    # ---- more damage than it took
    def x_DealDamage(self, p, c):
        x, of = p.take("ExcessSVar"), p.take("ExcessSVarCondition")
        if x is None: return super().x_DealDamage(p, c)
        if of not in (None, "Card.targetedBy") or "ValidTgts" not in p: raise Refuse("DealDamage: ExcessSVar$", p.line)
        self.svars[x] = "Sets$Excess"
        fx = super().x_DealDamage(p, c)
        if c.hole is not None: c.hole[:] = [{"do": "track", "to": "excess", "fx": list(c.hole)}]; return fx
        return [{"do": "track", "to": "excess", "fx": fx}]
    def x_AddTurn(self, p, c):
        def make(w):
            if w == "you": return [{"do": "extra_turn"}]
            return [{"do": "as", "who": w, "fx": [{"do": "extra_turn"}]}]
        n = p.take("NumTurns") or "1"
        if n != "1": raise Refuse("extra turn", p.line)
        return self.on_player(p, c, make)
    def x_BecomeMonarch(self, p, c):
        return self.on_player(p, c, lambda w: [{"do": "monarch"}] if w == "you" else [{"do": "as", "who": w, "fx": [{"do": "monarch"}]}])

    # ---- the parts of a chain
    when = None
    def trigger_(self, p, granted=False):
        """What the event is about is known before its condition is read."""
        ph = p.get("Phase"); own = p.get("ValidPlayer") == "You"; was = self.when
        ev = {"Upkeep": "any_upkeep", "End of Turn": "any_end", "Draw": "draw_step"}.get(ph) if p.get("Mode") == "Phase" and not own else {"Attacks": "attack"}.get(p.get("Mode"))
        self.when = Ctx(ev, it="event", that="event") if ev else None
        self.own_phase = p.get("Mode") == "Phase" and own
        try: super().trigger_(p, granted)
        finally: self.when, self.own_phase = was, False
    own_phase = False
    def players(self, d, c):
        if d == "TriggeredPlayer" and self.own_phase and c.event == "": return "you"
        if d in ("ThisTargetedPlayer", "TargetedPlayer", "Targeted") and self.at_player and c.that != "target": return super().players(d, c.but(that="target"))
        if d == "RememberedPlayer" and c.that == "each": return "that_player"
        if d in ("TriggeredSourceController",) and c.event == "hurt" and c.it == "event": return "its_controller"
        return super().players(d, c)
    def rewrite(self, p, **k):
        """The same line with other parameters (None: without)."""
        q = P(p.line)
        for a, b in k.items():
            if b is None: q.pop(a, None)
            else: q[a] = b
        return P(" | ".join(f"{a}$ {b}" for a, b in q.items()))
    def chain(self, p, c):
        api = p.get("DB") or p.get("AB") or p.get("SP") or ""
        v, d = p.get("ValidTgts"), p.get("Defined") or ""
        was = self.aiming, self.at_player
        try:
            self.aiming = bool(v) and api in ("Pump", "PutCounter", "Animate") and not self.is_player(v) and (p.get("TargetMax") or "1") == "1" and "Defined" not in p
            self.at_player = bool(v) and self.is_player(v)
            q = self.other_words(api, p, v, d, c)
            if isinstance(q, list): return q
            return super().chain(q or p, c)
        finally: self.aiming, self.at_player = was
    def other_words(self, api, p, v, d, c):
        """A line that says in other words what the older parts know: the line in theirs, or the effects, or None."""
        # "destroy target creature if it has mana value 2 or less": the target is chosen, and then it is looked at
        if v and p.get("ConditionDefined") in ("Targeted", "ThisTargetedCard") and p.get("ConditionPresent") and not self.is_player(v) and not p.get("TgtZone") and p.get("Origin", "Battlefield") == "Battlefield" and api in ("Destroy", "ChangeZone", "Tap", "Pump", "PutCounter", "DealDamage", "GainControl") and "UnlessCost" not in p and p.get("TargetType") is None and "Optional" not in p:
            if api == "GainControl" or v == "Any" or (p.get("TargetMax") or "1") != "1": return None
            name = f"Own{len(self.svars)}"
            inner = self.rewrite(p, ValidTgts=None, TargetMin=None, TargetMax=None, TgtPrompt=None, Cost=None, SP=None, AB=None, Defined="Targeted")
            kind = next(k for k in ("SP", "AB", "DB") if k in p)
            self.svars[name] = f"DB$ {api} | " + inner.line.replace(f"DB$ {api} | ", "")
            own = {k: p[k] for k in ("TargetMin", "TargetMax", "TgtPrompt", "ConditionZone") if k in p}
            r = P(f"{kind}$ Pump | ValidTgts$ {v} | " + " | ".join(f"{a}$ {b}" for a, b in own.items()) + f" | SubAbility$ {name}")
            r.used |= {"Cost"}
            return r
        # "exile target card from a graveyard. If it was a creature card, ...": the card that was moved
        if v and api == "ChangeZone" and p.get("Origin") == "Graveyard" and p.get("Destination") in ("Exile", "Hand", "Battlefield") and not (set(p) & {"RememberChanged", "TargetMin", "TargetMax", "Defined"}) and p.get("SubAbility") in self.svars:
            sub = p["SubAbility"]; q = P(self.svars[sub]); t = self.rest_text(sub)
            if q.get("ConditionDefined") == "Targeted" and len(re.findall(r"Targeted|ParentTarget", t)) == 1 and "Remembered" not in t:
                self.svars[sub] = self.rewrite(q, ConditionDefined="Remembered").line
                r = self.rewrite(p, RememberChanged="True"); r.used |= p.used
                return r
        # "if it's a Spider, ...": a filter on what is named
        if (m := re.fullmatch(r"(Targeted|ParentTarget|TriggeredCard(?:LKICopy)?|TriggeredNewCardLKICopy|TriggeredAttacker(?:LKICopy)?|Remembered(?:LKI)?)\.([\w+.]+)", d)) and "ConditionDefined" not in p and self.thing_or(m[1], c) == "it":
            f = m[2] if m[2].split("+")[0].split(".")[0] in TYPES or m[2].split("+")[0].split(".")[0] in self.lib.kinds else "Card." + m[2]
            cond = "it_is " + self.filt(f); sub = p.get("SubAbility")
            fx = super().chain(self.rewrite(p, Defined=m[1], SubAbility=None, **{k: None for k in ("Cost",)}), c)
            return [{"do": "if", "c": cond, "then": fx}] + (self.run(sub, c) if sub else [])
        # its controller, who is the one that has the trigger
        if d in ("TriggeredCardController", "TriggeredController") and c.itself: return self.rewrite(p, Defined="You")
        if d == "TriggeredAttackers" and self.attackers_: return None
        # "each opponent may sacrifice": each of them decides
        if p.get("Optional") == "True" and d in ("Opponent", "Player.Opponent", "Player") and api in ("Sacrifice", "Discard", "Draw", "Mill") and not v and "SubAbility" not in p:
            fx = super().chain(self.rewrite(p, Defined="You", Cost=None), c.but())
            return [{"do": "as", "who": "opps" if d != "Player" else "players", "fx": fx}]
        # players who have something: "each player who controls a creature with power 4 or greater"
        if (m := re.fullmatch(r"(Player|Opponent|Player\.Opponent)[.+](.+)", d)):
            x = self.who_have(m[2])
            if x:
                sub = p.get("SubAbility")
                fx = super().chain(self.rewrite(p, Defined="Remembered", SubAbility=None, Cost=None), c.but(that="each"))
                return [{"do": "for_each", "who": "players" if m[1] == "Player" else "opps", "fx": [{"do": "if", "c": x, "then": fx}]}] + (self.run(sub, c) if sub else [])
        return None
    def who_have(self, v):
        """A property of a player as a condition about "that player", or None."""
        if v == "IsCorrupted": return "that{poison} >= 3"
        if v == "LostLifeThisTurn": return "that{life_lost} >= 1"
        m = re.fullmatch(r"controls(\w+?)(?:\.([\w+.' ]+?))?(?:_GE(\d+))?", v)
        if not m or m[1] not in TYPES and m[1] != "Permanent": return None
        return "that{#%s} >= %s" % (self.filt(f"{m[1]}.YouCtrl" + (f"+{m[2]}" if m[2] else "")), m[3] or 1)
    def own_target(self, sub, c):
        """Is what later parts call the target chosen by them, or is it the countered spell's player?"""
        name = sub
        while name in self.svars:
            q = P(self.svars[name]); own = re.split(r"\|\s*SubAbility\$", q.line)[0]
            if "ValidTgts" in q or q.get("DB") == "ImmediateTrigger" and "ValidTgts" in P(self.svars.get(q.get("Execute"), "")): return True
            says = own + "".join("\n" + self.rest_text(w) for w in re.findall(r"\$ (\w+)", own) if w in self.svars)
            if re.search(r"\b(Targeted|ParentTarget)", says):
                if c.it != "countered" or re.search(r"\b(ParentTarget|Targeted(?!Controller\b|\$CardManaCost|LKI\$CardManaCost)|SpellTargeted(?!\$CardManaCost))", says.replace("SpellTargeted$CardManaCost", "")): return False
            name = q.get("SubAbility")
        return True
    def about_target(self, make):
        # (a number of the target's own: "gets +X/+X, where X is its power")
        if self.own_size: self.own_size = False; return make("it")
        return super().about_target(make)
    def x_ImmediateTrigger(self, p, c):
        """"When you do": what the cost has sacrificed is what it remembers."""
        r = p.take("RememberObjects")
        if r not in (None, "Sacrificed", "Remembered", "RememberedLKI"): raise Refuse("effect ImmediateTrigger", p.line)
        if p.take("TriggerAmount") not in (None, "Remembered$Amount"): raise Refuse("effect ImmediateTrigger", p.line)
        if r and r != "Sacrificed" and re.search("TriggerRemembered", self.rest_text(p.get("Execute") or "")): raise Refuse("effect ImmediateTrigger", p.line)
        was, self.reminds = self.reminds, r
        try: return super().x_ImmediateTrigger(p, c)
        finally: self.reminds = was
    def known_chain(self, api, p, sub, c):
        s = P(self.svars.get(sub or "", "")) if sub else None
        # "counter it unless its controller pays {1}; if you control ..., counter it instead": nobody can pay so much
        if api == "Counter" and s and s.get("DB") == "Counter" and s.get("Defined") == "Targeted" and "UnlessCost" in p and "UnlessCost" not in s and p.get("ConditionPresent") == s.get("ConditionPresent") and p.get("ConditionCompare") == "EQ0" and s.get("ConditionCompare", "GE1") == "GE1" and "SubAbility" not in s:
            cond = self.conds(P("ConditionPresent$ " + s["ConditionPresent"]), "Condition", c); q = self.rewrite(p, ConditionPresent=None, ConditionCompare=None, SubAbility=None)
            e = super().chain(q, c)
            for k in list(p): p.take(k)
            return [e[0] | {"unless": "pick{%s ? 99 : %s}" % (cond, e[0]["unless"])}]
        return super().known_chain(api, p, sub, c)
    def x_Attach(self, p, c):
        fx = super().x_Attach(p, c)
        if fx[0]["do"] == "fasten" and self.next_ and re.search(r"\bTargeted", self.rest_text(self.next_)): c.it, c.hole = "target", fx
        return fx
    def x_Pump(self, p, c):
        """"Double the power of each Dragon you control"."""
        if (m := re.fullmatch(r"Valid (.+)", p.get("Defined") or "")) and p.get("NumAtt") == "Double" and "NumDef" not in p:
            p.take("Defined"); p.take("NumAtt"); kw = p.take("KW")
            return [{"do": "for_all", "f": self.filt(m[1]), "fx": [{"do": "pump", "p": "it.power", **({"kw": self.keywords(kw)} if kw else {}), "to": "it"}]}]
        return super().x_Pump(p, c)
    # ---- statics
    def s_Continuous(self, p):
        aff, d = p.get("Affected") or "", p.get("AffectedDefined")
        # "you have hexproof", alone or with permanents of yours
        if "You" in aff.split(",") and p.get("AddKeyword") == "Hexproof" and not set(p) - {"Mode", "Affected", "AddKeyword", "Description", "EffectZone"} and p.get("EffectZone", "Battlefield") == "Battlefield":
            self.one("player_hexproof", True)
            rest = ",".join(a for a in aff.split(",") if a != "You")
            if not rest: [p.take(k) for k in p]; return
            p["Affected"] = rest
        # "as long as it is attacking, equipped, ...": a condition about itself
        elif d == "Self" and re.fullmatch(r"(Card|Creature|Permanent)\.[^,]+", aff) and "IsPresent" not in p and not re.search(r"ChosenMode|power|toughness|\bwith", aff) and not re.fullmatch(r"(Card|Creature)\.counters_G[ET]\d+_P1P1", aff):
            p.pop("AffectedDefined"); p["Affected"] = "Card.Self"; p["IsPresent"] = aff.replace(".", ".Self+", 1); p.take("AddSVar")
        super().s_Continuous(p)
