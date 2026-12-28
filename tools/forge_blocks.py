"""Building blocks that many cards share (engine: src/blocks.rs): delayed triggers, dice and coins, shapes, what others are given, evasion by a filter, more tokens,
counters and damage, cards with two faces. The rest is in tools/forge_effects.py and tools/forge_lines.py; what is here comes first."""
import re

from from_forge import P, Num, Refuse, Ctx, KEYWORDS, TYPES, payable, braces, join, COLORS

LANDS = {"Plains", "Island", "Swamp", "Mountain", "Forest"}


class Blocks:
    # ---- effects
    def x_DelayedTrigger(self, p, c):
        """Something at the beginning of a later step. What it remembers has to be what the engine still calls "it" then."""
        p.need("Mode", "Phase"); ph, who = p.take("Phase"), p.take("ValidPlayer")
        nxt, this = p.take("NextTurn"), p.take("ThisTurn")
        rem, run = p.take("RememberObjects"), p.take("Execute")
        p.take("StaticAbilities") and self.no("effect DelayedTrigger", p.line)
        at = {("End of Turn", None): "end", ("End of Turn", "Player"): "end", ("End of Turn", "You"): "my_end", ("Upkeep", None): "upkeep", ("Upkeep", "Player"): "upkeep", ("Upkeep", "You"): "my_upkeep"}.get((ph, who))
        if at is None or this or nxt and "upkeep" not in at: raise Refuse("effect DelayedTrigger", p.line)
        k = c.but()
        k.mem = c.mem
        if rem in ("Self",): k.itself = True; k.mem = "self"
        elif rem in ("Targeted", "Remembered", "RememberedLKI", "TargetedLKI") and c.it == "target": k.mem = "target"
        elif rem in ("RememberedController", "TargetedController") and c.it in ("target", "countered"): k.mem = "controller" if c.it == "target" else "countered"
        elif rem and re.fullmatch(r"Triggered(New)?Card(LKICopy)?", rem) and c.itself: k.mem = "self"
        elif rem: raise Refuse("effect DelayedTrigger", p.line)
        fx = self.run(run, k)
        if not fx: raise Refuse("effect DelayedTrigger", p.line)
        return [{"do": "later", "at": at, "fx": fx}]
    def thing(self, d, c):
        if d in ("DelayTriggerRememberedLKI", "DelayTriggerRemembered", "Remembered", "RememberedLKI") and c.mem == "self": return "self"
        return super().thing(d, c)
    def players(self, d, c):
        if d in ("DelayTriggerRemembered", "DelayTriggerRememberedController") and c.mem == "controller": return "its_controller"
        if d in ("DelayTriggerRemembered", "RememberedController") and c.mem == "countered" or d == "RememberedController" and c.it == "countered": return "that_player"
        return super().players(d, c)
    def x_Branch(self, p, c):
        y = p.take("BranchConditionSVar"), p.take("BranchConditionSVarCompare")
        cond = self.compare(self.expr(y[0], c), y[1] or "GE1")
        a, b = p.take("TrueSubAbility"), p.take("FalseSubAbility")
        e = {"do": "if", "c": cond, "then": self.run(a, c.but()) if a else []}
        if b: e["else"] = self.run(b, c.but())
        return [e]
    def x_Explore(self, p, c):
        n = self.num(p.take("Num") or "1", c)
        return self.on_thing(p, c, lambda w: [{"do": "explore", **({"n": n} if n != 1 else {}), **({"to": w} if w != "self" else {})}], False)
    def x_Amass(self, p, c):
        n, kind = self.num(p.take("Num") or "1", c), p.take("Type") or "Zombie"
        return [{"do": "amass", **({"n": n} if n != 1 else {}), "name": self.lib.token({"Zombie": "b_0_0_zombie_army", "Orc": "b_0_0_orc_army"}.get(kind) or self.no("effect Amass", kind)), "sub": kind}]
    def x_FlipCoin(self, p, c):
        if p.take("Amount") or p.take("NoCall") or self.players(p.take("Flipper"), c) != "you": raise Refuse("effect FlipCoin", p.line)
        w, l = p.take("WinSubAbility"), p.take("LoseSubAbility")
        return [{"do": "flip", "win": self.run(w, c.but()) if w else [], **({"lose": self.run(l, c.but())} if l else {})}]
    def x_RollDice(self, p, c):
        sides, table, res = p.take("Sides"), p.take("ResultSubAbilities"), p.take("ResultSVar")
        if p.take("Amount") or not (sides or "").isdigit() or bool(table) == bool(res): raise Refuse("effect RollDice", p.line)
        if res:
            # (the engine calls the result "amount")
            if res in self.svars: raise Refuse("effect RollDice", p.line)
            self.svars[res] = "Rolled$"
            k = c.but(); k.rolled = True
            sub, self.skip = self.next_, True
            if not sub: raise Refuse("effect RollDice", p.line)
            return [{"do": "roll", "sides": int(sides), "of": [[1, self.run(sub, k)]]}]
        of = []
        for t in table.split(","):
            r, _, n = t.partition(":")
            lo = r.split("-")[0]
            if not lo.isdigit(): raise Refuse("effect RollDice", p.line)
            of.append([int(lo), self.run(n, c.but())])
        of.sort(key=lambda x: x[0])
        if of[0][0] > 1: of.insert(0, [1, []])
        return [{"do": "roll", "sides": int(sides), "of": of}]
    def count(self, v, c=None):
        if v == "Rolled$": return Num(0, [(1, "amount")])
        # "the chosen type": the best one
        if v in ("Count$Valid Permanent.ChosenType+YouCtrl", "Count$Valid Creature.ChosenType+YouCtrl") and getattr(self, "type_chosen", False): return Num(0, [(1, "same_type")])
        return super().count(v, c)
    def x_ChooseType(self, p, c):
        """Only to count the permanents of that type."""
        p.need("Defined", "You"); p.need("Type", "Creature")
        rest = self.rest_text(self.next_ or "")
        if re.search(r"ChosenType", rest) and not re.search(r"Count\$Valid (Permanent|Creature)\.ChosenType\+YouCtrl", rest) or len(re.findall("ChosenType", rest)) != 1: raise Refuse("effect ChooseType", p.line)
        self.type_chosen = True
        self.says("the creature type is the one that most of its creatures have")
        return []
    def x_TapOrUntap(self, p, c):
        q = P(p.line)
        for k in list(p): p.take(k)
        for k in ("AB", "DB", "SP", "Cost", "SubAbility"): q.take(k)
        a = self.on_thing(P(q.line), c.but(), lambda w: [{"do": "tap", "to": w}], True)
        b = self.on_thing(P(q.line), c.but(), lambda w: [{"do": "untap", "to": w}], False)
        c.it = "many"
        return [{"do": "choose", "of": [a, b]}]
    def x_MultiplyCounter(self, p, c):
        kind = p.take("CounterType"); p.need("Multiplier", "2")
        if kind not in (None, "P1P1"): raise Refuse("effect MultiplyCounter", p.line)
        return self.on_thing(p, c, lambda w: [{"do": "double_counters", **({"to": w} if w != "self" else {}), **({"all": True} if kind is None else {})}], False)
    def x_MoveCounter(self, p, c):
        if p.take("Source") != "Self" or p.take("CounterType") != "P1P1" or p.take("CounterNum") != "Any" or "ValidTgts" in p: raise Refuse("effect MoveCounter", p.line)
        f = self.filt(p.take("ValidDefined") or self.no("effect MoveCounter", p.line))
        self.says("moves its counters onto one creature at a time")
        return [{"do": "shift_counters", "f": self.all(f)}]
    def x_RepeatEach(self, p, c):
        """"For each of the targets": what follows happens for each of them."""
        if p.get("DefinedCards") in ("Targeted", "Remembered") and c.hole is None and c.it == "target":
            p.take("DefinedCards"); p.take("ChangeZoneTable")
            k = c.but(); k.mem = "target"
            return self.run(p.take("RepeatSubAbility"), k)
        return super().x_RepeatEach(p, c)
    def conds(self, p, pre="", c=None):
        # ("the card that was put into a graveyard this way": it is what the effect destroyed)
        if pre and p.get("ConditionDefined") == "Remembered" and c and c.mem == "target":
            v = p.get("ConditionPresent")
            if v == "Card.inRealZoneGraveyard" and "ConditionCompare" not in p: p.take("ConditionDefined"); p.take("ConditionPresent"); return super().conds(p, pre, c)
        # eminence: the trigger is there once for each zone
        if not pre and p.get("IsPresent") in ("Card.StrictlySelf", "Card.Self") and p.get("PresentZone") in ("Command", "Battlefield"): p.take("IsPresent"); p.take("PresentZone")
        if not pre and p.get("Delirium") == "True": p.take("Delirium"); r = super().conds(p, pre, c); return "delirium" + (" and " + r if r else "")
        if not pre and p.get("Metalcraft") == "True": p.take("Metalcraft"); r = super().conds(p, pre, c); return "#artifact you >= 3" + (" and " + r if r else "")
        return super().conds(p, pre, c)
    def x_Discard(self, p, c):
        """"Each player discards their hand, then draws seven cards"."""
        s = P(self.svars.get(self.next_ or "", ""))
        if p.get("Mode") == "Hand" and p.get("Defined") in ("Player", None) and "ValidTgts" not in p and s.get("DB") == "Draw" and s.get("Defined") == p.get("Defined") == "Player" and set(s) <= {"DB", "Defined", "NumCards", "SubAbility", "SpellDescription"} and (s.get("NumCards") or "").isdigit():
            p.take("Mode"); p.take("Defined")
            self.skip = s.get("SubAbility") or True
            return [{"do": "wheel_all", "n": int(s["NumCards"])}]
        return super().x_Discard(p, c)
    # shapes
    def note_colors(self, col):
        if col: self.e["note"] = join2(self.e.get("note", ""), "the colour that it takes on isn't counted")
    def simple_animate(self, p): return not (set(p) & {"AtEOT", "Triggers", "Abilities", "staticAbilities", "RemoveCardTypes"}) and "Power" in p and p["Power"].isdigit() and p.get("Toughness", "").isdigit() and len([t for t in (p.get("Types") or "").split(",") if t not in TYPES]) == 1
    def shape(self, p, c, to=None):
        dur, end = p.take("Duration"), p.take("AtEOT")
        if dur not in (None, "Permanent"): raise Refuse("effect Animate Duration=" + dur, p.line)
        a, b, types, kw, col = p.take("Power"), p.take("Toughness"), [t for t in (p.take("Types") or "").split(",") if t], p.take("Keywords"), p.take("Colors")
        every = p.take("AddAllCreatureTypes")
        over, rem = p.take("OverwriteColors"), p.take("RemoveCreatureTypes")
        if (a is None) != (b is None): raise Refuse("effect Animate", p.line)
        def make(w):
            e = {"do": "shape"}
            if w != "self": e["to"] = w
            if a is not None: e["pt"] = [self.num(a, c), self.num(b, c)]
            t = [TYPES[t] for t in types if t in TYPES]
            subs = [t for t in types if t not in TYPES]
            if any(t not in self.lib.kinds for t in subs): raise Refuse("effect Animate", ",".join(subs))
            if t: e["types"] = " ".join(t)
            if subs: e["sub"] = " ".join(subs)
            if every: e["every"] = True
            if col:
                if col == "All": raise Refuse("effect Animate", f"Colors$ {col}")
                e["colors"] = "".join(COLORS[x.strip().lower()] for x in col.split(",") if x.strip() != "Colorless")
            if dur: e["lasting"] = True
            if kw: e["kw"] = self.keywords(kw)
            only_kw = set(e) - {"do", "to", "lasting", "kw"} == set()
            # (a creature that is there for the turn only: how long its haste lasts makes no difference)
            out = [{"do": "pump", "kw": e["kw"], **({"to": w} if w != "self" else {})}] if only_kw and kw and (not dur or end) else [e] if len(set(e) - {"do", "to", "lasting"}) else []
            if end:
                how = {"Exile": "exile", "Sacrifice": "sacrifice", "Hand": "bounce", "YourExile": "exile", "YourSacrifice": "sacrifice", "SacrificeCtrl": "sacrifice"}.get(end) or self.no("effect Animate AtEOT", end)
                out.append({"do": "later", "at": "my_end", "fx": [{"do": "remove", "how": how, "to": w}]} if end.startswith("Your") else {"do": "at_end", "how": how, **({"to": w} if w != "self" else {})})
            return out
        if to: return make(to)
        return self.on_thing(p, c, make, False)
    def x_AnimateAll(self, p, c): return self.shape(p, c, to="each " + self.all(self.filt(p.take("ValidCards"))))
    # the top of the library
    def sight(self, n, k, p, c):
        """What the hand-made effects for the top cards don't cover."""
        v, to, rest = p.get("ChangeValid"), p.get("DestinationZone") or "Hand", p.get("DestinationZone2") or "Library"
        if p.get("LibraryPosition2") not in (None, "-1") or p.get("LibraryPosition") not in (None, "-1") or to not in ("Hand", "Battlefield") or rest not in ("Hand", "Library", "Graveyard"): return None
        if n.isdigit() and to == "Hand" and rest != "Hand" and not (rest == "Graveyard" and k != "1"): return None
        if n.isdigit() and to == "Battlefield" and rest == "Library" and k == "1" and p.get("Tapped") is None and v: return None
        try: who = self.players(p.get("Defined"), c)
        except Refuse: return None
        if who != "you" or p.get("ValidTgts") or not k.isdigit() and k not in ("Any", "All"): return None
        # (one that stays on top is known: that is `peek_top`)
        if n == "1" and rest == "Library": return None
        for x in ("ChangeValid", "DestinationZone", "DestinationZone2", "LibraryPosition", "LibraryPosition2", "Defined", "Optional", "Tapped", "RandomOrder", "ForceRevealToController"): p.take(x)
        f = self.filt(v, "library") if v else "any"
        n = self.num(n, c)
        return [{"do": "sight", "n": n, **({"f": f} if f != "any" else {}), **({"take": int(k) if k.isdigit() else 99} if k != "1" else {}), **({"to": "battlefield"} if to == "Battlefield" else {}),
                 **({"tapped": True} if p.get("Tapped") else {}), "rest": {"Hand": "hand", "Library": "bottom", "Graveyard": "graveyard"}[rest]}]
    # from graveyards
    def revive(self, f, whose, t, hi, lo, tapped, ctr):
        if "other" in f.split(): raise Refuse("from Graveyard to Battlefield", f)
        n = t["n"] if t and "n" in t else hi
        if t and "f" in t and lo > 1: raise Refuse("number of targets", f"exactly {lo}")
        return [{"do": "revive", "f": f, **({"n": n} if n != 1 else {}), **({"whose": whose} if whose != "you" else {}), **({"tapped": True} if tapped else {}), **ctr, **({"may": True} if not lo else {})}]
    def z_Graveyard(self, to, p, c):
        if to == "Battlefield" and p.get("Tapped") == "True" and p.get("Defined", "Self") == "Self" and "ValidTgts" not in p and "ChangeType" not in p and "WithCountersType" not in p: p.take("Tapped"); p.take("Defined"); return [{"do": "rise"}]
        p.need("ChangeNum", "1") if "ValidTgts" in p else None
        return super().z_Graveyard(to, p, c)
    def z_Library(self, to, p, c):
        m = re.fullmatch(r"EACH (.+)", p.get("ChangeType") or "")
        if m:
            p.take("ChangeType"); out = []
            for x in m[1].split(" & "):
                q = P(p.line.replace(p["ChangeType"], x))
                for k in list(q):
                    if k in p.used or k in ("AB", "SP", "DB", "Cost", "SubAbility"): q.take(k)
                p["ChangeType"] = x
                out += super().z_Library(to, p, c) or self.no("from Library", p.line)
            return out
        return super().z_Library(to, p, c)

    # ---- keywords
    def keyword(self, l):
        w, *a = l.split(":")
        fn = getattr(self, "k_" + re.sub(r"\W", "_", w), None)
        if fn: return fn(a, l)
        return super().keyword(l)
    def way(self, name, cost, l):
        """Another cost that it can be cast for (X is then 1)."""
        if "X" in self.head.get("ManaCost", "") or self.kicked: raise Refuse("keyword " + name, l)
        self.one("other", {"name": name, "cost": cost}); self.kicked = True
    def k_Evoke(self, a, l):
        self.way("evoke", self.mana_cost(a[0], l), l)
        self.trigs.append({"on": "enter_self", "if": "x >= 1", "do": [{"do": "remove", "how": "sacrifice", "to": "self"}]})
        self.evoked = True
    def k_Echo(self, a, l): self.trigs.append({"on": "upkeep", "if": "first_upkeep", "do": [{"do": "keep_for", "cost": self.mana_cost(a[0], l)}]})
    def k_Offspring(self, a, l):
        self.one("kicker", self.mana_cost(a[0], l)); self.kicked = True
        self.trigs.append({"on": "enter_self", "if": "x >= 1", "do": [{"do": "offspring"}]})
    def k_Partner_with(self, a, l):
        self.trigs.append({"on": "enter_self", "do": [{"do": "tutor", "f": "named:" + a[0].split(":")[0].replace(" ", "~")}]})
        self.says("finds its partner for itself")
    def k_Graft(self, a, l):
        self.one("counters", int(a[0]))
        self.trigs.append({"on": "enter", "f": "creature other", "if": "src.counters >= 1", "do": [{"do": "graft"}]})
        self.says("moves counters onto its own creatures" if False else "whose creature it is makes no difference to it")
        self.play.pop()
        self.trigs[-1]["f"] = "creature other you"; self.says("never moves a counter onto an opponent's creature")
    def k_Ravenous(self, a, l):
        self.one("counters", "x"); self.trigs.append({"on": "enter_self", "if": "x >= 5", "do": [{"do": "draw"}]})
    def k_Vanishing(self, a, l):
        self.charges("TIME"); self.one("charges", int(a[0]))
        self.trigs.append({"on": "upkeep", "if": "charge >= 1", "do": [{"do": "charge", "n": -1}, {"do": "if", "c": "charge <= 0", "then": [{"do": "remove", "how": "sacrifice", "to": "self"}]}]})
    def k_Fading(self, a, l):
        self.charges("FADE"); self.one("charges", int(a[0]))
        self.trigs.append({"on": "upkeep", "do": [{"do": "if", "c": "charge <= 0", "then": [{"do": "remove", "how": "sacrifice", "to": "self"}], "else": [{"do": "charge", "n": -1}]}]})
    def k_Bushido(self, a, l):
        n = int(a[0])
        for on in ("block", "blocked"): self.trigs.append({"on": on, "f": "this", **({"once": True} if on == "blocked" else {}), "do": [{"do": "pump", "p": n, "t": n}]})
    def k_Intimidate(self, a, l): self.evade("this", "nonartifact strange")
    def k_Landwalk(self, a, l):
        if a[0] in ("Swamp", "Island", "Land.nonBasic"): return super().keyword(l)
        self.evade("this", "beside:{" + self.filt(a[0] if a[0].split(".")[0] in TYPES or a[0] in LANDS else self.no("keyword Landwalk", l)).replace(" ", "~") + "}")
    def k_Skulk(self, a, l): self.evade("this", "power>={1~+~src.power}")
    def k_Horsemanship(self, a, l): self.evade("this", "any"); self.play.append("no other card with horsemanship is taken into account") if "no other card with horsemanship is taken into account" not in self.play else None
    def k_Prevent_all_combat_damage_that_would_be_dealt_to_and_dealt_by_CARDNAME_(self, a, l): self.kw.append("deals_no_combat_damage"); self.harm({"to": "this", "times": 0, "combat": True})
    def k_Prevent_all_combat_damage_that_would_be_dealt_by_CARDNAME_(self, a, l): self.kw.append("deals_no_combat_damage")
    def k_Flashback(self, a, l):
        if not a or re.fullmatch(r"[\dWUBRGXC ]+", a[0]): return super().keyword(l)
        k = self.cost(a[0])
        self.one("flashback", k.pop("cost", "{0}"))
        price = {}
        if "life" in k: price["life"] = k.pop("life")
        if "sac_f" in k and not k.pop("_self", False): price["sac"] = k.pop("sac_f")
        if "discard" in k: price["discard"] = k.pop("discard")
        k.pop("_self", None)
        if k: raise Refuse("cost of a keyword", l)
        self.one("flash_price", price)
    def evade(self, who, blockers): self.e.setdefault("evade", []).append([who, blockers])
    def harm(self, d): self.e.setdefault("damage", []).append(d)

    # ---- statics
    def s_CantBlockBy(self, p):
        a, b = p.take("ValidAttacker"), p.take("ValidBlocker")
        known = {None, "Creature.powerLE2", "Coward", "Creature.Coward", "Creature.nonWall"}
        sized = a and re.search(r"(power|toughness)(GE|LE|GT|LT|EQ)", a)
        bearer = a and re.fullmatch(r"(?:Creature|Card)\.(?:EquippedBy|EnchantedBy)\+powerLE(\d+)", a)
        if b in known and (not sized or bearer): return super().s_CantBlockBy(p)
        if self.conds(p) or not a: raise Refuse("static CantBlockBy", str(b))
        if a in ("Creature.Self", "Card.Self") and b is None: raise Refuse("static CantBlockBy", str(b))
        self.evade(self.all(self.filt(a)) if a not in ("Creature.Self", "Card.Self") else "this", self.all(self.filt(b or "Creature")))
    def s_CantAttack(self, p):
        if (p.get("Target") or "").split(",")[0] == "You" and re.fullmatch(r"(Creature|Card)\.(EnchantedBy|AttachedBy)", p.get("ValidCard") or "") and set((p.get("Target") or "").split(",")) <= {"You", "Planeswalker.YouCtrl"}:
            p.take("Target"); p.take("ValidCard")
            if "aura" not in self.eq: raise Refuse("static CantAttack", p.line)
            self.one("vow", True); return
        if p.get("Target") == "You,Planeswalker.YouCtrl" and "Self" not in (p.get("ValidCard") or "Self"): p["Target"] = "You"; self.says("those creatures don't attack its planeswalkers either")
        super().s_CantAttack(p)
    def s_UntapOtherPlayer(self, p):
        p.need("ValidPlayer", "You.NonActive", "You", "Opponent"); v = p.take("ValidCard") or self.no("static UntapOtherPlayer", p.line)
        if not all("YouCtrl" in x for x in v.split(",")) or self.conds(p): raise Refuse("static UntapOtherPlayer", p.line)
        self.one("untap_others", self.all(self.filt(v)))
    def s_CombatDamageToughness(self, p):
        v = p.take("ValidCard")
        if self.conds(p) or not v: raise Refuse("static CombatDamageToughness", p.line)
        if v in ("Card.Self", "Creature.Self"): self.kw.append("damage_by_toughness")
        else: self.put_static(v, {"kw": "damage_by_toughness"}, None)
    def s_Continuous(self, p):
        aff, az = p.get("Affected"), p.get("AffectedZone")
        # what enchants or equips something may ask what that is
        if p.get("AffectedDefined") in ("Self",) and aff and re.fullmatch(r"(Card|Creature)\.counters_G[ET]\d+_P1P1", aff):
            m = re.search(r"counters_(\w\w)(\d+)", aff); n = int(m[2]) + (m[1] == "GT")
            p.take("AffectedDefined"); p.take("AddSVar"); p["Affected"] = "Card.Self"; self.svars["CountersOnIt"] = "Count$CardCounters.P1P1"
            if "CheckSVar" in p: raise Refuse("static Continuous", p.line)
            p["CheckSVar"], p["SVarCompare"] = "CountersOnIt", f"GE{n}"
        elif p.get("AffectedDefined") in ("Equipped", "Enchanted") and aff and "." in aff and "Self" not in aff:
            k = "EquippedBy" if p["AffectedDefined"] == "Equipped" else "EnchantedBy"
            p.take("AffectedDefined"); p["Affected"] = aff + "+" + k
        if p.get("Goad") == "True" and aff in ("Creature", "Creature.EnchantedBy", "Card.EnchantedBy") and "aura" in self.eq:
            p.take("Goad"); self.one("goads", True); self.eq["harm"] = True
            if not set(p) - p.used - {"Affected", "AffectedDefined", "Description", "Mode"}: p.take("Affected"); p.take("AffectedDefined"); return
        if az == "Stack": return self.spell_gift(p, aff)
        if set(p) & {"AddType", "AddAllCreatureTypes"} and not ("AddType" in p and p["AddType"] in self.lib.kinds and "AddTrigger" not in p and "SetPower" not in p): return self.becomes(p, aff, az)
        if "AddTrigger" in p and not re.fullmatch(r"(Creature|Card)\.(EquippedBy|EnchantedBy)", aff or "") and az in (None, "Battlefield") and p.get("AffectedDefined") is None: return self.lends(p, aff)
        return super().s_Continuous(p)
    def spell_gift(self, p, aff):
        """Spells that have cascade, convoke or improvise from it."""
        kw = [k.strip() for k in (p.take("AddKeyword") or "").split("&")]
        for k in ("Affected", "AffectedZone"): p.take(k)
        zone, cond = p.take("EffectZone"), self.conds(p)
        if not aff or zone not in (None, "Battlefield") or not all("YouCtrl" in x for x in aff.split(",")): raise Refuse("static Continuous AddKeyword AffectedZone", p.line)
        f = self.filt(re.sub(r"\+?\b(YouOwn|wasCast)\b(?=\+|,|$)", "", aff.replace("wasCastFromHand", "wasCastFromYourHand").replace("YouCtrl+YouOwn", "YouCtrl")).replace(".+", "."), stack=True)
        if set(kw) == {"Cascade"}: self.e.setdefault("lend", []).append({"f": f, **({"if": cond} if cond else {}), "trig": [{"on": "cast_self", "do": [{"do": "cascade"}]}] * len(kw)})
        elif kw == ["Convoke"] and not cond: self.one("lend_convoke", f)
        elif kw == ["Improvise"] and not cond: self.one("lend_improvise", f)
        else: raise Refuse("static Continuous AddKeyword AffectedZone", p.line)
    def becomes(self, p, aff, az):
        """Permanents that are something else as well."""
        t, every, trig = [x.strip() for x in (p.take("AddType") or "").split("&") if x.strip()], p.take("AddAllCreatureTypes"), p.take("AddTrigger")
        a, b, kw = p.take("SetPower"), p.take("SetToughness"), p.take("AddKeyword")
        for k in ("Affected", "AffectedZone", "AddSVar"): p.take(k)
        zone, cond = p.take("EffectZone"), self.conds(p)
        if not aff or zone not in (None, "Battlefield") or az not in (None, "Battlefield") or "Self" in aff or "tachedBy" in aff or "EquippedBy" in aff or "EnchantedBy" in aff or (a is None) != (b is None) or a and not (a.isdigit() and b.isdigit()): raise Refuse("static AddType", p.line)
        types, subs = [TYPES[x] for x in t if x in TYPES], [x for x in t if x not in TYPES]
        if len(subs) > 1 or any(x not in self.lib.kinds or x in LANDS for x in subs) or set(types) - {"creature", "artifact", "enchantment"}: raise Refuse("static AddType", p.line)
        if set(p) - p.used & {"RemoveCardTypes", "RemoveLandTypes"}: raise Refuse("static AddType", p.line)
        f = self.all(self.filt(aff))
        e = {"f": f, **({"if": cond} if cond else {})}
        if types: e["types"] = " ".join(types)
        if subs: e["sub"] = subs[0]
        if every: e["every"] = True
        if a: e["base"] = [int(a), int(b)]
        if kw: e["kw"] = self.keywords(kw)
        self.stats.append(e)
        if trig: self.loan(trig, f, cond)
    def lends(self, p, aff):
        names = p.take("AddTrigger")
        for k in ("Affected", "AffectedZone", "AddSVar"): p.take(k)
        zone, cond = p.take("EffectZone"), self.conds(p)
        if not aff or zone not in (None, "Battlefield") or "Self" in aff or set(p) - p.used - {"Description", "Mode"}: raise Refuse("static AddTrigger", p.line)
        for n in names.split(" & "): self.loan(n, self.all(self.filt(aff)), cond)
    def loan(self, name, f, cond):
        """A trigger that others have: converted as if it were on a card of its own."""
        was, self.trigs = self.trigs, []
        try:
            q = P(self.svars[name])
            if q.get("Mode") == "ChangesZone" and "Card.Self" in (q.get("ValidCard") or "") and q.get("Destination") == "Graveyard" and not self.is_("Creature"): self.lent_dies = True
            self.trigger(q)
            got = self.trigs
        finally: self.trigs, self.lent_dies = was, False
        if any("once" in t or t.get("zone") for t in got) or re.search(r"'(charge|src\.charge|graft|sac_self_then|regrow_self|keep_for)'", str(got)): raise Refuse("static AddTrigger", self.svars[name])
        self.e.setdefault("lend", []).append({"f": f, **({"if": cond} if cond else {}), "trig": got})
    lent_dies = False
    def s_ReduceCost(self, p):
        if p.get("EffectZone") == "Battlefield,Command": p["EffectZone"] = "Battlefield"; self.one("less_home", True)
        super().s_ReduceCost(p)

    # ---- replacements
    def replacement(self, p):
        fn = getattr(self, "r_" + (p.get("Event") or ""), None)
        if fn and fn(p): return
        super().replacement(p)
    def r_AddCounter(self, p):
        v, kind, w = p.get("ValidCard"), p.get("ValidCounterType"), P(self.svars.get(p.get("ReplaceWith") or "", ""))
        n = self.svars.get(w.get("Amount") or "", "")
        m = re.fullmatch(r"ReplaceCount\$CounterNum/(Plus\.(\d+)|Twice|Times\.(\d+))", n)
        if w.get("DB") != "ReplaceCounter" or not m or kind not in ("P1P1", None) or p.get("ValidSource") or p.get("ValidCause") or w.get("ValidSource"): return False
        if not v or not all("YouCtrl" in x for x in v.split(",")): return False
        for k in ("Event", "ValidCard", "ValidCounterType", "ReplaceWith", "ActiveZones"): p.take(k)
        if kind is None:
            # (every other kind lies on artifacts, as charge counters: that is `extra_charge`)
            self.e["note"] = join2(self.e.get("note", ""), "only for +1/+1 counters")
        p.done("replacement AddCounter")
        self.e.setdefault("growth", []).append({"f": self.all(self.filt(v)), **({"plus": int(m[2])} if m[2] else {"times": int(m[3] or 2)})})
        return True
    def r_CreateToken(self, p):
        w = P(self.svars.get(p.get("ReplaceWith") or "", ""))
        if p.get("ValidToken") != "Card.YouCtrl" and not (p.get("ValidPlayer") == "You" and "ValidToken" not in p) or w.get("DB") != "ReplaceToken" or w.get("Type") != "Amount" or set(w) - {"DB", "Type", "Amount", "SpellDescription"} or w.get("Amount", "2") not in ("2", "Twice"): return False
        for k in ("Event", "ValidToken", "ValidPlayer", "ReplaceWith", "ActiveZones", "EffectOnly"): p.take(k)
        p.done("replacement CreateToken")
        self.one("token_times", 2)
        return True
    def r_DamageDone(self, p):
        e = {}
        src, to, combat, run, prev = p.take("ValidSource"), p.take("ValidTarget"), p.take("IsCombat"), p.take("ReplaceWith"), p.take("Prevent")
        for k in ("Event", "ActiveZones", "PreventionEffect", "AlwaysReplace", "ExecuteMode"): p.take(k)
        cond = self.conds(p)
        p.done("replacement DamageDone")
        if prev == "True": e["times"] = 0
        elif run:
            q = P(self.svars[run])
            if q.get("DB") != "ReplaceDamage" and q.get("DB") != "ReplaceEffect": raise Refuse("replacement DamageDone", q.line)
            q.take("DB"); amount = q.take("Amount") or q.take("VarValue"); q.need("VarName", "DamageAmount"); q.need("VarType", "Amount"); q.done("replacement DamageDone")
            m = re.fullmatch(r"ReplaceCount\$DamageAmount/(Plus|Minus|Times|Twice|Thrice)\.?(\d*)", self.svars.get(amount or "", ""))
            if amount and amount.isdigit() and q.line.startswith("DB$ ReplaceDamage"): e["plus"] = -int(amount)
            elif not m: raise Refuse("replacement DamageDone", q.line)
            elif m[1] in ("Twice", "Thrice", "Times"): e["times"] = {"Twice": 2, "Thrice": 3}.get(m[1]) or int(m[2])
            else: e["plus"] = int(m[2]) * (1 if m[1] == "Plus" else -1)
        else: raise Refuse("replacement DamageDone", p.line)
        if combat: e["combat"] = combat == "True"
        if cond: e["if"] = cond
        who, perms = "", []
        for t in (to or "Player,Permanent").split(","):
            k = {"You": "you", "Player.You": "you", "Opponent": "opps", "Player.Opponent": "opps", "Player": "players"}.get(t)
            if k: who = k if not who else self.no("replacement DamageDone", p.line)
            else: perms.append("Card.Self" if t in ("Creature.Self", "Permanent.Self") else t)
        if who: e["who"] = who
        if perms: e["to"] = self.all(self.filt(",".join(perms)))
        if src:
            s = ",".join(x for x in src.split(",") if x.split(".")[0] != "Emblem")
            if s != "Card": e["by"] = self.filt(s)
        self.harm(e)
        return True
    def r_Untap(self, p):
        v, st = p.get("ValidCard"), p.get("ValidStepTurnToController")
        if st != "You" or set(p) - {"Event", "ValidCard", "ValidStepTurnToController", "Layer", "Description", "ActiveZones", "UntapStep"}: return False
        if v in ("Card.Self", "Creature.Self"): self.kw.append("cant_untap")
        elif re.fullmatch(r"(Creature|Card|Permanent|Artifact)\.(EnchantedBy|AttachedBy)", v or "") and "aura" in self.eq: self.eq["kw"] = join(self.eq.get("kw", ""), "cant_untap")
        else: return False
        return True
    # a colour chosen as it enters
    def as_enters(self, a, l):
        q = P(self.svars[a[1]]) if len(a) > 1 else P("")
        if len(a) == 2 and q.get("DB") == "ChooseColor" and self.is_("Land") and "SubAbility" not in q and re.search(r"Combo [WUBRG ]*Chosen", self.text):
            q.take("DB"); q.need("Defined", "You"); ex = q.take("Exclude"); q.done("ChooseColor")
            self.one("hue", COLORS[ex] if ex else ""); return
        super().as_enters(a, l)
    def mana(self, p, cost, a, may_self):
        s = p.get("Produced") or ""
        m = re.fullmatch(r"Combo ((?:[WUBRG] )*)Chosen", s)
        if m and "hue" in self.e and cost == {"tap": True} and not a and not set(p) - {"AB", "Cost", "Produced", "SpellDescription", "AILogic", "Amount"} and (p.get("Amount") or "1") == "1":
            for k in list(p): p.take(k)
            self.manas.append({"n": 1, "c": m[1].replace(" ", "") + "H"}); return
        if cost.get("charge") == 1 and set(cost) == {"tap", "charge"} and not a and s == "Any" and self.is_("Land"):
            for k in ("AB", "Produced"): p.take(k)
            p.need("Amount", "1"); p.done("mana ability")
            self.manas.append({"n": 1, "c": "any", "wears": True}); return
        if "AddsCounters" in p and p["AddsCounters"].startswith("Card.YouOwn+IsCommander_P1P1_"):
            p.take("AddsCounters"); self.e["note"] = join2(self.e.get("note", ""), "the commander gets no +1/+1 counters from its mana")
        super().mana(p, cost, a, may_self)

    # ---- triggers
    def trigger(self, p, granted=False):
        # "its controller may", where that is the player who has the trigger
        if p.get("OptionalDecider") in ("TriggeredCardController", "TriggeredSourceController", "TriggeredAttackerController") and re.fullmatch(r"(Card|Creature|Permanent)\.Self", p.get("ValidCard") or p.get("ValidSource") or ""): p["OptionalDecider"] = "You"
        # a trigger from the command zone, or from the graveyard
        z = p.get("TriggerZones")
        if z in ("Command", "Battlefield,Command", "Graveyard"):
            n = len(self.trigs)
            p["TriggerZones"] = "Battlefield"
            if z == "Graveyard" and (p.get("Mode") not in ("ChangesZone", "SpellCast", "Attacks", "Phase") or re.search(r"\bSelf\b", p.get("ValidCard") or "")): raise Refuse("trigger from a zone", z)
            super().trigger(p, granted)
            new = self.trigs[n:]
            if any(t["on"].endswith("_self") or t.get("once") for t in new) or re.search(r"'to': 'self'|src\.|'charge'", str(new)) and z != "Battlefield,Command": raise Refuse("trigger from a zone", z)
            if z == "Battlefield,Command": self.trigs += [dict(t) for t in new]; new = self.trigs[n + len(new):]
            for t in new:
                t["zone"] = "graveyard" if z == "Graveyard" else "command"
                if z == "Graveyard" and t["on"] in ("upkeep", "end", "main"): t["if"] = "your_turn" + (" and " + t["if"] if "if" in t else "")
            return
        super().trigger(p, granted)
    def t_Sacrificed(self, p):
        v, who = p.take("ValidCard"), p.take("ValidPlayer")
        mine = who == "You" or all("YouCtrl" in x for x in (v or "").split(",")) if v or who else False
        if v in ("Card.Self", "Creature.Self", "Permanent.Self", "Artifact.Self", "Enchantment.Self"): return [{"on": "sacrificed", "f": "this"}]
        if "Self" in (v or ""): raise Refuse("trigger Sacrificed", p.line)
        f = self.filt(v or "Permanent")
        c = "that_is_you" if mine else None if who in (None, "Player") else "not that_is_you" if who in ("Opponent", "Player.Opponent") else self.no("trigger Sacrificed", p.line)
        return [{"on": "sacrificed", "f": self.all(f), **({"if": c} if c else {})}]
    def t_Taps(self, p):
        v = p.take("ValidCard"); p.need("Attacker", "False")
        if v not in ("Card.Self", "Creature.Self", "Permanent.Self"): raise Refuse("trigger Taps", p.line)
        return [{"on": "tapped"}]
    def t_LandPlayed(self, p):
        v = p.take("ValidCard") or "Land"
        if "Self" in v: raise Refuse("trigger LandPlayed", p.line)
        return [{"on": "play_land", "f": self.all(self.filt(v))}]
    def t_Discarded(self, p):
        v, by = p.take("ValidCard"), p.take("ValidPlayer")
        if p.take("ValidCause"): raise Refuse("trigger Discarded", p.line)
        w = "You" if re.search(r"\bYou(Ctrl|Own)\b", v or "") else "Opp" if re.search(r"\bOpp(Ctrl|Own)\b", v or "") else {"You": "You", "Player": "", None: "", "Opponent": "Opp", "Player.Opponent": "Opp"}.get(by, "?")
        if w == "?" or "Self" in (v or ""): raise Refuse("trigger Discarded", p.line)
        f = self.filt(re.sub(r"\+?\b(You|Opp)(Ctrl|Own)\b", "", v or "Card").replace(".+", ".").replace(".,", ",").rstrip("."), "graveyard")
        return [{"on": "discards", **({"f": f} if f != "any" else {}), **({"if": "that_is_you" if w == "You" else "not that_is_you"} if w else {})}]
    def t_DamageDone(self, p):
        s, t, combat = p.get("ValidSource"), p.get("ValidTarget"), p.get("CombatDamage")
        if t in ("Player,Planeswalker", "Player.Opponent,Planeswalker", "Opponent,Planeswalker"):
            p["ValidTarget"] = t = t.split(",")[0]; self.e["note"] = join2(self.e.get("note", ""), "nothing for damage to a planeswalker")
        if t == "Card.Self" and not s and not combat: return super().t_DamageDone(p)
        own = s and re.fullmatch(r"(Card|Creature|Permanent)\.Self", s)
        ends = s in ("Creature.EquippedBy", "Creature.EnchantedBy", "Card.EquippedBy", "Card.EnchantedBy", "Creature.AttachedBy", "Card.AttachedBy")
        if combat == "True" and t in ("Player", "Opponent", "Player.Opponent"):
            if own or t == "Player" or ends or all("YouCtrl" in x for x in (s or "").split(",")): return super().t_DamageDone(p)
            for k in ("ValidSource", "ValidTarget", "CombatDamage"): p.take(k)
            return [{"on": "hit", "f": self.all(self.filt(s or "Creature")), "if": "not that_is_you"}]
        who = {"Player": None, "Opponent": "not that_is_you", "Player.Opponent": "not that_is_you", "You": "that_is_you"}.get(t, "?")
        if who == "?" or p.get("DamageAmount"): raise Refuse("trigger DamageDone", p.line)
        for k in ("ValidSource", "ValidTarget", "CombatDamage"): p.take(k)
        src = ",".join(x for x in (s or "Card").split(",") if x.split(".")[0] != "Emblem")
        c = [x for x in (who, {"True": "combat_damage", "False": "not combat_damage"}.get(combat)) if x]
        return [{"on": "hurt", "f": "this" if own else self.bearer(self.filt(src)), **({"if": " and ".join(c)} if c else {})}]
    def t_CounterAdded(self, p):
        v, k = p.take("ValidCard"), p.take("CounterType")
        if k != "P1P1" or not v or p.take("ValidSource"): raise Refuse("trigger CounterAdded", p.line)
        run = self.svars.get(p.get("Execute") or "", "")
        # (once for each counter: the engine's trigger comes once for all of them)
        if not re.fullmatch(r"DB\$ (Draw|GainLife|LoseLife|Token|DealDamage|Mill|Scry)\b.*", run) or "SubAbility" in run: raise Refuse("trigger CounterAdded", p.line)
        self.each_counter = True
        return [{"on": "counters_put", "f": "this" if v in ("Card.Self", "Creature.Self") else self.filt(v)}]
    each_counter = False
    def chain(self, p, c):
        n, self.each_counter = self.each_counter, False
        fx = super().chain(p, c)
        return [{"do": "times", "n": "amount", "fx": fx}] if n else fx
    def t_AttackersDeclaredOneTarget(self, p):
        who, v, at, n = p.take("AttackingPlayer"), p.take("ValidAttackers"), p.take("AttackedTarget"), p.take("ValidAttackersAmount")
        if n or "Self" in (v or ""): raise Refuse("trigger AttackersDeclaredOneTarget", p.line)
        f = self.filt(v) if v else "creature"
        if who == "You": f = " | ".join(join(x, "you") for x in f.split(" | "))
        elif who not in (None, "Player"): raise Refuse("trigger AttackersDeclaredOneTarget", p.line)
        if at is None and "you" not in f.split() or "YouCtrl" in (v or "") + "" and at is None: pass
        c = {None: None, "Player": None, "Player,Planeswalker": None, "Opponent": "not that_is_you", "Player.Opponent": "not that_is_you", "You": "that_is_you", "You,Planeswalker.YouCtrl": "that_is_you", "Opponent,Planeswalker.OppCtrl": "not that_is_you"}.get(at, "?")
        if c == "?": raise Refuse("trigger AttackersDeclaredOneTarget", p.line)
        return [{"on": "attack_player", "f": f, **({"if": c} if c else {})}]
    def t_BecomesTarget(self, p):
        v, by, kind = p.take("ValidTarget"), p.take("ValidSource"), p.take("SourceType")
        if by not in ("Card.OppCtrl", "SpellAbility.OppCtrl", "Spell.OppCtrl", "Card.YouDontCtrl") or not v or p.take("FirstTime") : raise Refuse("trigger BecomesTarget", p.line)
        if kind == "Spell" or by.startswith("Spell."): raise Refuse("trigger BecomesTarget", p.line)
        f = "this" if v in ("Card.Self", "Creature.Self", "Permanent.Self") else self.all(self.filt(v))
        if f != "this" and not all("you" in x.split() for x in f.split(" | ")): raise Refuse("trigger BecomesTarget", p.line)
        return [{"on": "targeted", "f": f}]
    def t_ChangesZone(self, p):
        a, b, v = p.get("Origin"), p.get("Destination"), p.get("ValidCard")
        if a in ("Any", None) and b == "Graveyard" and v and "Self" not in v:
            for k in ("Origin", "Destination", "ValidCard"): p.take(k)
            mine, opp = [bool(re.search(x, v)) for x in (r"\bYou(Own|Ctrl)\b", r"\bOpp(Own|Ctrl)\b|YouDont")]
            f = self.filt(re.sub(r"\+?\b(You|Opp|YouDont)(Ctrl|Own)\b", "", v).replace(".+", ".").replace(".,", ",").rstrip("."), "graveyard")
            return [{"on": "buried", **({"f": f} if f != "any" else {}), **({"if": "that_is_you" if mine else "not that_is_you"} if mine or opp else {})}]
        if self.lent_dies and a == "Battlefield" and b == "Graveyard" and v in ("Card.Self", "Creature.Self"):
            for k in ("Origin", "Destination", "ValidCard"): p.take(k)
            return [{"on": "die_self"}]
        return super().t_ChangesZone(p)
    def t_SpellCast(self, p):
        no, who = p.get("ActivatorThisTurnCast"), p.get("ValidActivatingPlayer")
        if no == "EQ2" and who in ("Opponent", "Player.Opponent", "Player", None) and p.get("ValidCard") in (None, "Card"):
            for k in ("ActivatorThisTurnCast", "ValidActivatingPlayer", "ValidCard"): p.take(k)
            p.need("ValidSA", "Spell")
            return [{"on": "cast", "if": "second_spell" + (" and not that_is_you" if who and "Opp" in who else "")}]
        return super().t_SpellCast(p)

    # ---- two faces
    def x_SetState(self, p, c):
        """Transforms into its other face (`turn`: the name of that one's entry)."""
        if p.take("Mode") != "Transform" or self.other_face is None or self.thing(p.take("Defined"), c) != "self" or "ValidTgts" in p: raise Refuse("effect SetState", p.line)
        return [{"do": "turn_into", "name": self.other_face}]
    other_face = None


def join2(a, b): return b if not a else a if b in a else a + "; " + b
