"""Permission to cast (who, what, from where, when, for what, how often), changed and alternative costs, keywords made of the other blocks (engine: src/permits.rs). See tools/from_forge.py.
Only the words that the engine knew already have their place here so far: warp, the Leylines, the Ring; the rest is step 7. This class comes into play on the second try only (`General` in tools/from_forge.py): a card that the plain converter
takes is never read by it, so its entry stays as it is. A method here goes first and asks `super()` for what it doesn't know."""
import re

from from_forge import P, Refuse, braces, payable


class Words:
    preparing = None
    # ---- what lasts beyond the turn (`Fx::Lasts`), copies of the next spell (`Fx::NextCopies`)
    UNTIL = {"UntilYourNextTurn": "next", "AsLongAsControl": "ever"}
    def beyond(self, p, c, plain):
        if p.get("Duration") not in self.UNTIL or p.get("Defined") == "You" or "PumpZone" in p: return plain(p, c)
        until = self.UNTIL[p.pop("Duration")]; got = plain(p, c); n = 0
        def turn(fx):
            nonlocal n
            out = []
            for e in fx:
                if e["do"] == "pump" and not set(e) - {"do", "p", "t", "kw", "to"}: n += 1; out.append({**e, "do": "lasts", "to": e.get("to", "self"), "until": until})
                elif e["do"] == "aim": out.append({**e, "fx": turn(e["fx"])})
                else: out.append(e)
            return out
        # (exactly one: what comes after it in the script may be for this turn only)
        many = str(got).count("'pump'"); got = turn(got)
        if n != 1 or many != 1: raise Refuse("pump that lasts", p.line)
        return got
    def x_DelayedTrigger(self, p, c):
        if p.get("Mode") == "SpellCast" and p.get("ValidCard") == "Instant,Sorcery" and p.get("ValidActivatingPlayer") == "You" and p.get("ThisTurn") == "True" and (x := self.svars.get(p.get("Execute"))):
            m = re.fullmatch(r"DB\$ CopySpellAbility \| Defined\$ TriggeredSpellAbility(?: \| Amount\$ (\d+))?(?: \| MayChooseTarget\$ True)?(?: \| Amount\$ (\d+))?", x.split(" | SpellDescription")[0].strip())
            if m:
                for k in ("Mode", "ValidCard", "ValidActivatingPlayer", "ThisTurn", "Execute", "AILogic"): p.take(k)
                return [{"do": "next_copies", "n": int(m[1] or m[2] or 1)}]
        return super().x_DelayedTrigger(p, c)
    def proofread(self):
        # (after its own abilities, before the entry is put together)
        if self.preparing: self.prepares(self.preparing)
        # (the engine has one number for whether it was bought back and for what else is chosen as it is cast)
        if self.e.get("buyback") and set(self.e) & {"sac_cost", "price", "sac_x", "life_x", "or_modes", "pick_one", "spree", "alt", "other", "modes"}: raise Refuse("keyword Buyback", "with another price")
        super().proofread()
    def k_Warp(self, a, l):
        c = self.mana_cost(a[0], l)
        if "X" in c or "<" in a[0]: raise Refuse("keyword Warp", l)
        self.one("other", {"name": "warp", "cost": c, "warp": True})
    def k_MayEffectFromOpeningHand(self, a, l):
        """ "If this card is in your opening hand, you may begin the game with it on the battlefield"."""
        q = P(self.svars.get(a[0], ""))
        if len(a) != 1 or q.get("DB") != "ChangeZone" or q.get("Defined") != "Self" or (q.get("Origin"), q.get("Destination")) != ("Hand", "Battlefield") or set(q) - {"DB", "Defined", "Origin", "Destination", "SpellDescription"}: raise Refuse("keyword MayEffectFromOpeningHand", l)
        self.one("opening", True)
    # ---- "while it's prepared, you may cast a copy of its spell"
    def copied(self, face):
        """The spell on a card that can be prepared: another card's, or its own. Its name and its entry."""
        m = re.search(r"^CopyFaceFrom:(.*)$", face, re.M); s = self.lib.script(m[1].strip()) if m else face
        h = self.lib.make(s.split("\nALTERNATE")[0])
        cost = h.head.get("ManaCost", "")
        if h.permanent or "X" in cost or "Colors" in h.head: raise Refuse("two halves", "Prepare")
        e = h.convert(); cost = payable(braces(cost))
        if set(e) - {"spell", "needs", "play", "note", "trick", "value"} or "'x" in str(e): raise Refuse("two halves", f"Prepare: {sorted(e)}")
        name = f"{h.name} (copy)"
        d = {"type": h.facts()["type"].split(" — ")[0], "colors": "".join(x for x in "WUBRG" if x in cost), "cost": cost} | {k: v for k, v in e.items() if k not in ("value", "play")}
        if self.lib.new.get(name, d) != d or name in self.lib.have: raise Refuse("two halves", f"another {name}")
        self.lib.new[name] = d
        return name, cost, d, h
    def prepares(self, other):
        name, cost, d, h = self.copied(other)
        need = ["prepared"] + ([d["needs"]] if "needs" in d else [])
        if "foe" in d.get("needs", "").split(): need[1] = " ".join(w for w in d["needs"].split() if w != "foe")
        self.acts.append({"cost": cost, **({} if h.is_("Instant") else {"sorcery": True}), "if": " and ".join(need), "do": [{"do": "cast_copy", "name": name}]})
    def x_AlterAttribute(self, p, c):
        p.need("Attributes", "Prepared"); t = p.get("ValidTgts")
        if p.take("Activate"): raise Refuse("effect AlterAttribute", p.line)
        if t: return self.on_thing(p, c, lambda w: [{"do": "prepare", "to": w}], False)
        w = self.thing(p.take("Defined"), c)
        return [{"do": "prepare", **({"to": w} if w != "self" else {})}]
    def as_enters(self, a, l):
        if a[0] == "Other" and len(a) == 2 and re.match(r"DB\$ AlterAttribute \| Attributes\$ Prepared( \||$)", self.svars.get(a[1], "")) and set(P(self.svars[a[1]])) <= {"DB", "Attributes", "SpellDescription"}: self.one("prepared", True); return
        return super().as_enters(a, l)
    def r_Moved(self, p):
        if p.get("ValidCard") == "Card.Self" and p.get("Destination") == "Battlefield" and re.fullmatch(r"DB\$ AlterAttribute \| Attributes\$ Prepared", self.svars.get(p.get("ReplaceWith") or "", "")) and set(p) <= {"Event", "ValidCard", "Destination", "ReplacementResult", "ReplaceWith", "Description"}:
            for k in list(p): p.take(k)
            self.one("prepared", True); return True
        return super().r_Moved(p)
    # ---- more ways and prices
    def k_Buyback(self, a, l):
        if self.kicked or "X" in self.head.get("ManaCost", "") or not re.fullmatch(r"[\dWUBRG ]+", a[0]): raise Refuse("keyword Buyback", l)
        self.one("kicker", self.mana_cost(a[0], l)); self.one("buyback", True); self.kicked = True
    def keyword_of(self, w, a, l):
        """"Ward—{2}, Pay 2 life": both."""
        m = re.fullmatch(r"([\dWUBRG ]+) PayLife<(\d+)>", a[0]) if w == "Ward" and len(a) == 1 else None
        if not m: return super().keyword_of(w, a, l)
        self.one("ward", self.mana_cost(m[1], l)); self.one("ward_life", int(m[2]))
    def x_Protection(self, p, c):
        """Protection from the colour of your choice until end of turn."""
        p.need("Gains", "Choice"); p.need("Choices", "AnyColor"); t = p.get("ValidTgts")
        if set(p) & {"Radiance", "Choser", "Activator", "Duration"} or (p.get("TargetMax") or "1") != "1": raise Refuse("effect Protection", p.line)
        p.take("AILogic")
        # (what is chosen for: a fight. The pilot answers removal only with what makes hexproof or indestructible)
        self.one("play", "not used in response to removal")
        if t: return self.on_thing(p, c, lambda w: [{"do": "protection", "to": w}], False)
        return [{"do": "protection", "to": self.thing(p.take("Defined") or "Self", c)}]
    def expr(self, n, c=None):
        """"Your devotion to red and green"."""
        v = self.svars.get(n) or ""
        if (m := re.fullmatch(r"Count\$DevotionDual\.(\w+)\.(\w+)", v)): self.svars[n] = f"Count$Devotion.{m[1]}.{m[2]}"
        return super().expr(n, c) if c is not None else super().expr(n)
    def s_Continuous(self, p):
        """"As long as your devotion to red is less than five, it isn't a creature"."""
        if p.get("AffectedDefined") == "Self" and p.get("RemoveType") == "Creature" and set(p) - {"Description"} == {"Mode", "AffectedDefined", "RemoveType", "CheckSVar", "SVarCompare"} and (m := re.fullmatch(r"LT(\d+)", p["SVarCompare"])):
            self.one("creature_if", self.compare(self.expr(p["CheckSVar"]), "GE" + m[1]))
            for k in list(p): p.take(k)
            return
        return super().s_Continuous(p)
    def gains_flashback(self, p, c, every):
        want = {"AB", "SP", "DB", "Cost", "KW", "PumpZone", "ValidCards" if every else "ValidTgts", "TgtZone", "AILogic", "SpellDescription", "StackDescription", "TgtPrompt", "ValidTgtsDesc", "SubAbility"}
        if p.get("PumpZone") != "Graveyard" or p.get("KW") != "Flashback" or set(p) - want: raise Refuse("keyword Flashback", p.line)
        v = p.take("ValidCards" if every else "ValidTgts")
        if not all(re.search("You(Ctrl|Own)", x) for x in v.split(",")): raise Refuse("keyword Flashback", p.line)
        for k in ("PumpZone", "KW", "TgtZone", "AILogic", "TgtPrompt", "ValidTgtsDesc"): p.take(k)
        f = " | ".join(" ".join(y for y in x.split() if y != "you") for x in self.filt(re.sub("YouOwn", "YouCtrl", v)).split(" | "))
        if every:
            if f != "instant | sorcery": raise Refuse("keyword Flashback", p.line)
            return [{"do": "flash_all"}]
        # (a spell: only if there is one; an ability says so in its own way)
        if p.get("SP"): self.e["needs"] = f"gy#{f} >= 1"
        return [{"do": "flash_one", "f": f}]
    def x_Pump(self, p, c): return self.gains_flashback(p, c, False) if p.get("KW") == "Flashback" else self.beyond(p, c, super().x_Pump)
    def x_PumpAll(self, p, c): return self.gains_flashback(p, c, True) if p.get("KW") == "Flashback" else self.beyond(p, c, super().x_PumpAll)
    def s_RaiseCost(self, p):
        """"Noncreature spells cost {1} more to cast"."""
        who = {None: "players", "Player": "players", "Opponent": "opps", "Player.Opponent": "opps", "Player.!Active": "waiting"}.get(p.get("Activator"))
        if who and set(p) <= {"Mode", "ValidCard", "Type", "ValidSpell", "Activator", "Amount", "Condition", "Description"} and (p.get("Type") or p.get("ValidSpell")) == "Spell" and p.get("Amount", "").isdigit() and p.get("Condition") in (None, "PlayerTurn") and "Self" not in p.get("ValidCard", "") and "Named" not in p.get("ValidCard", "") and "Chosen" not in p.get("ValidCard", ""):
            f = self.filt(p["ValidCard"]) if p.get("ValidCard") not in (None, "Card") else "any"
            self.e.setdefault("dues", []).append({"n": int(p["Amount"]), **({"f": f} if f != "any" else {}), "who": who, **({"if": "your_turn"} if p.get("Condition") else {})})
            for k in list(p): p.take(k)
            return True
        return super().s_RaiseCost(p) if hasattr(super(), "s_RaiseCost") else self.no_static(p)
    def x_SetLife(self, p, c):
        n = self.num(p.take("LifeAmount"), c)
        if "'it" in str(n) and "ValidTgts" in p: raise Refuse("effect SetLife", p.line)
        return self.on_player(p, c, lambda w: [{"do": "life_is", "n": n, **({"who": w} if w != "you" else {})}])
    def x_RingTemptsYou(self, p, c):
        p.need("Defined", "You")
        return [{"do": "tempt"}]
