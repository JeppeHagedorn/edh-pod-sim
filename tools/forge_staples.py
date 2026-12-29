"""What src/staples.rs opens for cards of Forge: another cost instead of the mana cost, bans on casting, added basic land types, triggers that happen once more,
life lost and gained, cards drawn, searches. A part of
tools/from_forge.py (class Converter), asked before the others."""
import re

from from_forge import P, Refuse, braces, join

LAND_TYPES = ("Plains", "Island", "Swamp", "Mountain", "Forest")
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
        self.alternative = False
        r = super().convert(token)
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
            self.one("land_grave", True); self.e.setdefault("value", 2.5)
            return
        return super().s_Continuous(p)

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
        if (p.get("IsPresent"), p.get("PresentZone"), p.get("PresentCompare")) == ("Card.YouOwn", "Library", "EQ0") and w.get("DB") == "WinsGame" and not set(p) - {"Event", "ActiveZones", "ValidPlayer", "ReplaceWith", "IsPresent", "PresentZone", "PresentCompare", "Description"}:
            self.one("wins_empty", True); return True
        return False
    def r_BeginTurn(self, p):
        if p.get("ValidPlayer") != "Opponent" or p.get("ExtraTurn") != "True" or p.get("Skip") != "True" or set(p) - {"Event", "ActiveZones", "ValidPlayer", "ExtraTurn", "Skip", "Description"}: return False
        self.one("no_extra", True)
        return True
