"""What src/staples.rs opens for cards of Forge: another cost instead of the mana cost, bans on casting, added basic land types, triggers that happen once more,
life lost and gained, cards drawn, searches, clones, other combats. A part of
tools/from_forge.py (class Converter), asked before the others."""
import re

from from_forge import KEYWORDS, P, Refuse, braces, join

LAND_TYPES = ("Plains", "Island", "Swamp", "Mountain", "Forest")
LANDS_BESIDES = ("Cave", "Desert", "Gate", "Lair", "Locus", "Mine", "Planet", "Power-Plant", "Sphere", "Tower", "Town", "Urza's")
WORDS = {"white", "blue", "black", "red", "green"}


class Staples:
    # ---- "you may ... rather than pay this spell's mana cost"
    def s_AlternativeCost(self, p):
        no = Refuse("static AlternativeCost", p.line)
        # (what gives other spells such a cost is something else, and so is one from the graveyard)
        if p.take("ValidSA") not in ("Spell.Self", "Spell") or p.get("ValidSA") == "Spell" and p.get("ValidCard") != "Card.Self" or p.take("EffectZone") != "All": raise no
        if p.take("ValidCard") not in (None, "Card.Self") or p.take("ValidPlayer") not in (None, "You"): raise no
        if "Land" in self.head["Types"] or "X" in self.head["ManaCost"].split() or re.search(r"[/P]", self.head["ManaCost"]): raise no
        o = {}
        if p.get("IsPresent") == "Card.IsCommander+YouCtrl" and "PresentCompare" not in p: p.take("IsPresent"); o["if"] = "a_commander"
        elif (c := self.conds(p)): o["if"] = c
        mana, words = "", []
        for t in re.findall(r"\w+<[^>]*>|\S+", p.take("Cost") or ""):
            m = re.fullmatch(r"(\w+)<([^/>]*)/?([^>]*)>", t)
            if not m:
                if not re.fullmatch(r"\d+|[WUBRG]", t): raise no
                mana += braces(t) if t != "0" else ""; continue
            w, n, of = m[1], m[2], m[3].split("/")[0]
            if not n.isdigit(): raise no
            if w == "PayLife" and "life" not in o: o["life"] = int(n); words.append(f"{n} life")
            elif w == "ExileFromHand" and "exile" not in o:
                f = self.filt(re.sub(r"\+Other\b", "", of).replace(".Other", "").replace(";", ","), "hand")
                o["exile"] = {"f": f, "n": int(n)}; words.append(f"{'a' if n == '1' else n} {f if f in WORDS else 'certain'} card{'s' if n != '1' else ''} from hand")
            elif w == "Sac" and n == "1" and "sac" not in o and of not in ("CARDNAME", "NICKNAME"):
                o["sac"] = join(self.filt(of.replace(";", ","))); words.append("a sacrifice")
            else: raise no
        o["cost"] = mana
        if mana: words.insert(0, mana)
        self.one("other", {"name": "for " + " and ".join(words) if words else "without paying its mana cost", **o})
        self.alternative = True
    def convert(self, token=False):
        """X = 1 says that the other cost was paid, so nothing else may use it."""
        self.alternative = self.looks = False
        r = super().convert(token)
        # (a card's text says it, a token has none: `Rules::walls_walk`)
        if token and "cant_attack" in r.get("kw", "").split() and re.search(r"^K:Defender", self.text, re.M): r["kw"] += " defender"
        if self.looks != any(x.get("top") for x in self.e.get("permits", [])): raise Refuse("static Continuous", "looks at the top card")
        clash = {"kicker", "alt", "spree", "sac_cost", "or_modes", "pick_one", "morph", "multikicker", "modes", "chapters", "sac_x", "life_x", "discard_cost", "counter_or", "gift", "blight_cost", "or_discard", "protect"} & set(self.e)
        if self.alternative and (clash or "x >= " in str(self.e.get("spell"))): raise Refuse("static AlternativeCost", ", ".join(sorted(clash)))
        return r

    # ---- "your opponents can't cast ..."
    def s_CantBeCast(self, p):
        no = Refuse("static CantBeCast", p.line)
        if p.take("Caster") != "Opponent" or p.take("EffectZone") not in (None, "Battlefield") or p.take("OnlySorcerySpeed"): raise no
        b, v = {}, p.take("ValidCard") or "Card"
        c = p.take("Condition")
        if c == "PlayerTurn": b["mine"] = True
        elif c: raise no
        if v == "Card.!wasCastFromTheirHand": b["far"] = True
        elif v not in ("Card", "Card.nonLand"):
            f = self.filt(v, "stack")
            if any(w in f for w in ("named", "chosen", "tribe", "=", "mv", "even", "odd", "you", "opp", "other", "this")): raise no
            b["f"] = f
        self.e.setdefault("bans", []).append(b)

    # ---- added basic land types make their mana
    def s_Continuous(self, p):
        t = p.get("AddType")
        types = LAND_TYPES if t == "AllBasicLandType" else (t or "").split(" & ")
        if t and all(x in LAND_TYPES for x in types) and set(types) - {"Forest", "Island"} and set(p) <= {"Mode", "Affected", "AddType", "Description"} and re.fullmatch(r"Land(\.YouCtrl)?", p.get("Affected") or ""):
            p.take("AddType"); f = "land" if p.take("Affected") == "Land" else "land you"
            # (five statics are one ability, and what the colours are worth is small)
            self.e["value"] = 2.0 if len(types) > 1 else 0.5
            self.stats += [{"f": f, "sub": x} for x in types]
            return
        # (and lands from the graveyard)
        if p.get("Affected") in ("Land.YouOwn", "Land.YouCtrl") and p.get("AffectedZone") == "Graveyard" and p.get("MayPlay") == "True" and set(p) <= {"Mode", "Affected", "AffectedZone", "MayPlay", "Description"}:
            self.permit({"lands": True}); self.e.setdefault("value", 2.5)
            p.used |= set(p)
            return
        # (the parameters are all known there: nothing is left out)
        if self.permitted(p): p.used |= set(p); return
        return super().s_Continuous(p)

    # ---- cards played from the library and the graveyard
    def permit(self, r): self.e.setdefault("permits", []).append(r)
    def permitted(self, p):
        """ "You may play lands and cast ... spells from the top of your library / from your graveyard", as `permits`."""
        zone, aff = p.get("AffectedZone"), p.get("Affected") or ""
        top = zone == "Library" and all("TopLibrary" in a for a in aff.split(","))
        if not top and zone != "Graveyard": return False
        known = {"Mode", "Affected", "AffectedZone", "MayPlay", "MayLookAt", "EffectZone", "Condition", "MayPlayLimit", "MayPlayText", "Description"}
        if set(p) - known or p.get("EffectZone") not in (None, "Battlefield") or p.get("Condition") not in (None, "PlayerTurn") or p.get("MayPlayLimit") not in (None, "1"): return False
        # (your own cards only; who sees the top card is all the same here)
        if any(not re.search(r"\bYou(Ctrl|Own)\b", a) for a in aff.split(",")) or p.get("MayLookAt") not in (None, "You", "Player"): return False
        if p.get("MayPlay") != "True":
            # (only to look at the card, for what another line allows)
            if not (top and "MayLookAt" in p): return False
            self.looks = True
            return True
        # (each of Muldrotha's lines is one card a turn, and one of several types counts for one line only)
        if p.get("MayPlayText"): return False
        r, spells = {"top": True} if top else {}, []
        for a in aff.split(","):
            w = [x for x in re.split(r"[.+]", a) if x not in ("TopLibrary", "YouCtrl", "YouOwn", "nonLand")]
            # (what asks for more than the card shows: when it got there, a number that varies)
            if any(re.search(r"ThisTurn|milled|cmc|X$|power|Exiled|Entered|shares|Chosen|Historic|counters", x) for x in w): return False
            if w == ["Land"]: r["lands"] = True; continue
            if w == ["Card"]:
                if "nonLand" not in a: r["lands"] = True
                spells.append("nonland"); continue
            # (lands of one kind)
            if "nonLand" not in a and w[0] in ("Card", "Permanent", *LAND_TYPES, *LANDS_BESIDES): return False
            f = self.filt(".".join([w[0], "+".join(w[1:])]).rstrip("."), "library" if top else "graveyard")
            # (Gisa and Geralf: "a Zombie creature spell", where the script says Zombie)
            if "creature" not in f.split() and re.search(rf"\b{w[0]} creature spells?\b", self.head.get("Oracle", "")): f = join(f, "creature")
            if "Permanent" in w: f = "noninstant nonsorcery " + f.replace("permanent", "").strip()
            spells += [" ".join(dict.fromkeys(f"{x.strip()} nonland".split())) for x in f.split("|")]
        if spells: r["f"] = " | ".join(spells)
        # (the top card is known all the time here, not only if it can be cast)
        if top and "MayLookAt" in p and spells == ["nonland"] and r.get("lands"): self.looks = True
        if p.get("Condition"): r["mine"] = True
        if p.get("MayPlayLimit"): r["once"] = True
        self.permit(r)
        return True
    def k_Dredge(self, a, l):
        if not a[0].isdigit(): raise Refuse("keyword Dredge", l)
        self.one("dredge", int(a[0]))
    def k_Harmonize(self, a, l):
        if not re.fullmatch(r"(X |\d+ )?[WUBRG]( [WUBRG])*", a[0]): raise Refuse("keyword Harmonize", l)
        self.one("harmonize", braces(a[0]))

    # ---- triggers that happen once more
    def s_Panharmonicon(self, p):
        no = Refuse("static Panharmonicon", p.line)
        mode, v, cause, to, out = p.take("ValidMode"), p.take("ValidCard"), p.take("ValidCause"), p.take("Destination"), p.take("Origin")
        t = {}
        if not mode and not cause and v and not re.search(r"Self|Equip|Attached|Enchanted|Battle\b", v): t["f"] = self.all(self.filt(v))
        elif v != "Permanent.YouCtrl": raise no
        elif mode == "ChangesZone,ChangesZoneAll" and (cause, out, to) == ("Creature", "Battlefield", "Graveyard"): t["on"] = "die"
        elif mode == "ChangesZone,ChangesZoneAll" and (cause, out, to) == ("Land", None, "Battlefield"): t["on"] = "land"
        elif mode == "Attacks,AttackersDeclared,AttackersDeclaredOneTarget" and cause in ("Creature", "Creature.YouCtrl") and not to and not out: t["on"] = "attack" if cause == "Creature" else "attack_own"
        else: raise no
        p.done("static Panharmonicon")
        self.e.setdefault("twice", []).append(t)
        self.e.setdefault("value", 3.0)

    # ---- life lost
    def t_LifeLost(self, p):
        c = {"You": ["that_is_you"], "Opponent": [], "Opponent.Active": ["their_turn"], "Player": []}.get(who := p.take("ValidPlayer"))
        if c is None: raise Refuse("trigger LifeLost", p.line)
        # ("gain or lose life", once each turn: two triggers here, one on the card)
        if p.get("Secondary") and p.get("ActivationLimit"): raise Refuse("trigger LifeLost", p.line)
        if p.take("FirstTime"): c.append("first_loss")
        return [{"on": "lost_life", **({"f": "opp"} if who.startswith("Opponent") else {}), **({"if": " and ".join(c)} if c else {})}]

    # ---- searches
    def t_SearchedLibrary(self, p):
        if p.take("ValidPlayer") not in ("Player.Opponent", "Opponent") or p.take("SearchOwnLibrary") != "True": raise Refuse("trigger SearchedLibrary", p.line)
        return [{"on": "searched", "f": "opp"}]

    # ---- replacements
    def r_GainLife(self, p):
        w = P(self.svars.get(p.get("ReplaceWith") or "", ""))
        m = re.fullmatch(r"ReplaceCount\$LifeGained/(Twice|Plus\.(\d+))", self.svars.get(w.get("VarValue") or "", ""))
        if p.get("ValidPlayer") != "You" or "CheckSVar" in p or not m or w.get("DB") != "ReplaceEffect" or w.get("VarName") != "LifeGained" or set(p) - {"Event", "ActiveZones", "ValidPlayer", "ReplaceWith", "AILogic", "Description"}: return False
        self.one("life_bonus", int(m[2])) if m[2] else self.one("gain_times", 2)
        return True
    def r_Draw(self, p):
        w = P(self.svars.get(p.get("ReplaceWith") or "", ""))
        if p.get("ValidPlayer") != "You": return False
        if p.get("NotFirstCardInDrawStep") == "True" and w.get("DB") == "Draw" and w.get("NumCards") == "2" and w.get("Defined") in ("You", None) and "SubAbility" not in w and not set(p) - {"Event", "ActiveZones", "ValidPlayer", "ReplaceWith", "NotFirstCardInDrawStep", "Description"}:
            self.one("draw_times", 2); return True
        if (p.get("IsPresent"), p.get("PresentZone"), p.get("PresentCompare")) == ("Card.YouOwn", "Library", "EQ0") and w.get("DB") == "WinsGame" and w.get("Defined", "You") == "You" and not set(p) - {"Event", "ActiveZones", "ValidPlayer", "ReplaceWith", "IsPresent", "PresentZone", "PresentCompare", "Description"}:
            self.one("wins_empty", True); return True
        return False
    def r_BeginTurn(self, p):
        if p.get("ValidPlayer") != "Opponent" or p.get("ExtraTurn") != "True" or p.get("Skip") != "True" or set(p) - {"Event", "ActiveZones", "ValidPlayer", "ExtraTurn", "Skip", "Description"}: return False
        self.one("no_extra", True)
        return True

    # ---- copies, other combats, walls (the last part of src/staples.rs)
    def as_enters(self, a, l):
        """A clone: what it copies, and what it is besides."""
        q = P(self.svars[a[1]])
        if a[0] != "Copy" or q.get("DB") != "Clone" or a[2:] not in ([], ["Optional"]): return super().as_enters(a, l)
        no = Refuse("as it enters: Clone", self.svars[a[1]])
        q.take("DB"); q.take("ChoiceTitle"); q.take("AILogic"); q.take("AiChoiceLogic")
        f, b = self.filt(q.take("Choices")), {}
        types, subs, kws = [], [], []
        for t in (q.take("AddTypes") or "").split(" & "):
            if t in ("Artifact", "Enchantment", "Creature"): types.append(t.lower())
            elif t and t in self.lib.kinds: subs.append(t)
            elif t: raise no
        for k in (q.take("AddKeywords") or "").split(" & "):
            w = k.replace(" ", "_").lower()
            # (every creature type is no keyword here, and defender is two)
            if k and (w not in KEYWORDS or w in ("changeling", "defender")): raise no
            if k: kws.append(w)
        if types: b["types"] = " ".join(types)
        if subs: b["sub"] = " ".join(subs)
        if kws: b["kw"] = " ".join(kws)
        if q.take("NonLegendary"): b["common"] = True
        q.done("Clone")
        self.one("clone", " | ".join(join(*[w for w in x.split() if w != "other"]) or "permanent" for x in f.split(" | ")))
        self.one("besides", b)
        self.e.setdefault("value", 0)
    def x_AddPhase(self, p, c):
        """ "After this phase, there is an additional combat phase", perhaps followed by a main phase."""
        no = Refuse("effect AddPhase", p.line)
        if p.take("ExtraPhase") != "Combat" or p.take("AfterPhase") not in (None, "EndCombat"): raise no
        main, first = p.take("FollowedBy"), p.take("ConditionFirstCombat")
        if main not in (None, "Main2") or p.take("ConditionPhases") not in (None, "Main1,Main2"): raise no
        n = p.take("NumPhases")
        e = {"do": "more_combats", **({"n": self.num(n, c)} if n else {}), **({"main": True} if main else {})}
        return [{"do": "if", "c": "first_combat", "then": [e]}] if first else [e]
    def s_CantAttackUnless(self, p):
        """Creatures can't attack you unless their controller pays {X} for each, where X counts something."""
        n = p.get("Cost") or ""
        if n != "X" or p.get("ValidCard") != "Creature" or p.get("Target") not in ("You", "You,Planeswalker.YouCtrl") or set(p) - {"Mode", "ValidCard", "Target", "Cost", "Description"}: return super().s_CantAttackUnless(p)
        k = self.num("X")
        if k == "x": raise Refuse("static CantAttackUnless", p.line)
        p.used |= set(p); self.one("attack_tax_by", k)
    def s_CanAttackDefender(self, p):
        v = p.take("ValidCard") or ""
        if self.conds(p): raise Refuse("static CanAttackDefender", p.line)
        p.take("Secondary")
        # (power and what others give is looked at only later)
        if not re.fullmatch(r"Creature\.(YouCtrl|withDefender\+YouCtrl|Wall|EnchantedBy|Wall\+YouCtrl)|Card\.Self\+counters_GE1_P1P1", v): raise Refuse("static CanAttackDefender", p.line)
        self.one("walls_walk", self.filt(v).replace("counters>=1", "grown"))

    # ---- what the commanders with rules of their own brought
    def k_Firebending(self, a, l):
        if not a[0].isdigit(): raise Refuse("keyword Firebending", l)
        self.trigs.append({"on": "attack_self", "do": [{"do": "fire", "n": int(a[0])}]})
    def k_Decayed(self, a, l): self.kw += ["decayed", "cant_block"]
    def k_Ninjutsu(self, a, l): self.one("sneak", self.mana_cost(a[0], l)); self.one("ninjutsu", True)
    def k_Commander_ninjutsu(self, a, l): self.k_Ninjutsu(a, l); self.one("home_ninja", True)
    def s_TapPowerValue(self, p):
        """A token that crews as though it were stronger."""
        if p.take("ValidSA") not in ("Activated.Crew+Vehicle", "Activated.Crew") or p.take("ValidCard") != "Card.Self" or not (n := p.take("Value") or "").isdigit() or self.conds(p): raise Refuse("static TapPowerValue", p.line)
        self.one("crews", int(n))
    def x_Radiation(self, p, c):
        n, to = self.num(p.take("Num") or "1", c), p.take("ValidTgts")
        r = {"do": "rad", **({"n": n} if n != 1 else {})}
        if to:
            if to not in ("Player", "Opponent") or p.take("Defined"): raise Refuse("effect Radiation", p.line)
            return [{"do": "target_player", **({"opp": True} if to == "Opponent" else {}), "fx": [{**r, "who": "that_player"}]}]
        who = {"Player": "players", "You": "you", "Player.Opponent": "opps", "Opponent": "opps", "TriggeredTarget": "that_player"}.get(p.take("Defined"))
        if not who: raise Refuse("effect Radiation", p.line)
        return [{**r, "who": who}]
    def t_MilledAll(self, p):
        if p.take("ValidPlayer") != "Player" or p.take("ValidCard") != "Card.nonLand": raise Refuse("trigger MilledAll", p.line)
        return [{"on": "milled"}]
    def t_RingTemptsYou(self, p):
        if p.take("ValidPlayer") not in (None, "You") or p.take("ValidCard"): raise Refuse("trigger RingTemptsYou", p.line)
        return [{"on": "tempted", "if": "that_is_you"}]
