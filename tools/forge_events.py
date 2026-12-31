"""More things to trigger on, rules for attacks and blocks, and one place for each event that is replaced (damage, draws, life, tokens, counters, entering, skipped steps) (engine: src/events.rs). See tools/from_forge.py.
This class comes into play on the second try only (`General` in tools/from_forge.py): a card that the plain converter
takes is never read by it, so its entry stays as it is. A method here goes first and asks `super()` for what it doesn't know.

What replaces an event speaks of "ReplacedCard" and the like where a trigger says "TriggeredCard": `effects_of` reads it as a trigger's effect. A mode that is chosen as a
permanent enters (the Sieges) is X, and what belongs to a mode asks for it (`in_mode`)."""
import re

from from_forge import P, Ctx, Refuse, TYPES, join

NOW = (("ReplacedCardLKI", "TriggeredCard"), ("ReplacedCard", "TriggeredCard"), ("ReplacedTarget", "TriggeredTarget"), ("ReplacedPlayer", "TriggeredPlayer"), ("ReplacedSource", "TriggeredSource"), ("ReplaceCount$DamageAmount", "TriggerCount$DamageAmount"))
# (what a replaced event may say without changing anything)
# (a trigger's own words for a condition)
FLAGS = {"FirstCombat": "first_combat", "FirstAttack": "then{not src_is attacked}", "Threshold": "gy#any >= 7", "Metalcraft": "#artifact you >= 3", "Delirium": "delirium", "Hellbent": "hand <= 0", "Ferocious": "#creature you power>=4 >= 1", "Revolt": "left#you >= 1",
         "OpponentTurn": "not your_turn", "Blessing": "blessed", "FatefulHour": "life <= 5"}
CHECKED = {"You.hasInitiative": "initiative", "You.isMonarch": "monarch", "You.withMostLife": "most_life"}
# (what the engine asks only as it triggers)
ONCE = {"at_player", "at_battle", "not at_battle", "first_combat", "most_life", "first_spell", "second_spell", "first_gain", "first_loss", "that_is_you", "not that_is_you", "combat_damage", "not combat_damage", "you_put", "second_card"}


def ands(s):
    """The conditions of an "and", whole ones in braces."""
    out, deep = [""], 0
    for w in re.split(r"( and )", s):
        if w == " and " and not deep: out.append(""); continue
        deep += w.count("{") - w.count("}"); out[-1] += w
    return [x for x in out if x]


IDLE = {"ActiveZones", "Description", "ReplacementResult", "Secondary", "AILogic", "Layer", "AlwaysReplace", "PreventionEffect"}


class Events:
    # ---- what is chosen as it enters, and what it means
    modes_of = ()
    def as_enters(self, a, l):
        q = P(self.svars.get(a[1] if len(a) > 1 else "", ""))
        if a[0] == "Other" and len(a) == 2 and q.get("DB") == "GenericChoice" and q.get("SetChosenMode") == "True" and q.get("Defined", "You") == "You" and not set(q) - {"DB", "Choices", "Defined", "SetChosenMode", "AILogic", "ShowChoice", "SpellDescription"} and self.permanent and "Class" not in self.subs:
            names = q["Choices"].split(",")
            if any(not re.match(r"DB\$ Nothing( \||$)", self.svars.get(n, "")) for n in names) or not 2 <= len(names) <= 5 or "X" in self.head.get("ManaCost", ""): raise Refuse("as it enters: GenericChoice", q.line)
            # (the sides have the names of the choices, or what is printed for them)
            self.modes_of = {n: k for k, n in enumerate(names, 1)} | {self.svars[n].split("SpellDescription$ ")[-1].strip(): k for k, n in enumerate(names, 1)}
            self.one("modes", len(names)); return
        return super().as_enters(a, l)
    def in_mode(self, p):
        """"• Jeskai — ...": the abilities of one mode, with the question for it."""
        k = self.modes_of.get(re.fullmatch(r"(?:Card|Permanent)\.ChosenMode(.+)", p.get("Affected") or "")[1]); n = self.e["modes"]
        if not k or set(p) - {"Mode", "AffectedDefined", "Affected", "AddTrigger", "AddStaticAbility", "AddAbility", "AddReplacementEffect", "Description", "LockInText", "Secondary", "AddSVar"}: raise Refuse("static Continuous: AffectedDefined$", p.line)
        c = "x <= 1" if k == 1 else f"x >= {k}" + (f" and x <= {k}" if k < n else "")
        lists = lambda: {"twice": self.e.get("twice", []), "growth": self.e.get("growth", []), "damage": self.e.get("damage", []), "stat": self.stats, "trig": self.trigs, "act": self.acts}
        was, keys = {a: len(b) for a, b in lists().items()}, set(self.e)
        for x in (p.get("AddTrigger") or "").split(" & "):
            if x: self.trigger(P(self.svars[x]))
        for x in (p.get("AddStaticAbility") or "").split(" & "):
            if x: self.static(P(self.svars[x]))
        for x in (p.get("AddAbility") or "").split(" & "):
            if x: self.ability(P(self.svars[x]))
        for x in (p.get("AddReplacementEffect") or "").split(" & "):
            if x: self.replacement(P(self.svars[x]))
        if set(self.e) - keys - {"twice", "growth", "damage", "value", "play", "note"}: raise Refuse("static Continuous: AffectedDefined$", "a mode with " + str(sorted(set(self.e) - keys)))
        for a, b in lists().items():
            for x in b[was[a]:]: x["if"] = c + (" and " + x["if"] if "if" in x else "")
        for x in list(p): p.take(x)

    # ---- S:
    def s_Continuous(self, p):
        if self.modes_of and "ChosenMode" in (p.get("Affected") or ""): return self.in_mode(p)
        return super().s_Continuous(p)

    # ---- R:
    def effects_of(self, name, c):
        """The effects of a replacement, read as those of a trigger."""
        todo, seen = [name], {}
        while todo:
            n = todo.pop()
            if n in seen or n not in self.svars: continue
            s = self.svars[n]; seen[n] = s
            todo += re.findall(r"\w+", s)
        if any("Replaced" in s or "ReplaceCount" in s for s in seen.values()):
            for n, s in seen.items():
                for a, b in NOW: s = s.replace(a, b)
                self.svars[n] = s
        fx = self.run(name, c)
        if not fx or "Replaced" in str(fx): raise Refuse("replacement", self.svars[name])
        return fx
    def r_Moved(self, p):
        no = Refuse("replacement Moved", p.line)
        w = P(self.svars.get(p.get("ReplaceWith") or "", ""))
        v, a, b = p.get("ValidCard") or p.get("ValidLKI"), p.get("Origin"), p.get("Destination")
        extra = set(p) - IDLE - {"Event", "ValidCard", "ValidLKI", "Origin", "Destination", "ReplaceWith"}
        me = v in ("Card.Self", "Creature.Self", "Permanent.Self")
        if not v or not w: return False
        if b == "Battlefield" and me and not extra and a is None: return self.comes_in(p, w)
        if b == "Battlefield" and "Self" not in v and a is None:
            # how others enter
            cond = self.conds(P(" | ".join(f"{k}$ {p[k]}" for k in p if k in extra)))
            if extra - {"IsPresent", "CheckSVar", "SVarCompare", "Condition", "PresentCompare"} or w.get("ETB") != "True" or w.get("Defined") != "ReplacedCard" or set(w) - {"DB", "ETB", "Defined"} or w.get("DB") not in ("Tap", "Untap"): raise no
            f = self.all(self.filt(v)); tapped = w["DB"] == "Tap"
            for k in list(p): p.take(k)
            if f == "land you" and not tapped and not cond: self.one("lands_ready", True); return True
            if tapped and not cond:
                got = [" ".join(sorted(x.split())) for x in f.split(" | ")]
                laws = {"creature opp": "opp_creatures_tapped", "land nonbasic opp": "opp_lands_tapped"}
                if all(x in laws for x in got): self.e["laws"] = join(self.e.get("laws", ""), *[laws[x] for x in got]); return True
                if sorted(got) == ["artifact opp", "creature opp"]: self.e["laws"] = join(self.e.get("laws", ""), "opp_tapped"); return True
            # (as long as this one is tapped, others are: it doesn't mean itself, and it isn't there yet)
            self.e.setdefault("arrivals", []).append({"f": f, **({"tapped": True} if tapped else {}), **({"if": cond} if cond else {})})
            return True
        if b != "Graveyard" or extra: raise no
        q = P(w.line); to = q.get("Destination")
        if q.get("DB") != "ChangeZone" or q.get("Defined") not in ("ReplacedCard",): raise no
        ends = not q.get("SubAbility") and not set(q) - {"DB", "Hidden", "Origin", "Destination", "Defined", "Reveal", "Shuffle"}
        if me and a is None and ends and to in ("Exile", "Library") and (to == "Exile" or q.get("Shuffle") == "True"):
            for k in list(p): p.take(k)
            self.one("shuns", "exile" if to == "Exile" else "tuck"); return True
        if a != "Battlefield" or to != "Exile" or set(q) - {"DB", "Hidden", "Origin", "Destination", "Defined", "SubAbility", "WithCountersType"} or "WithCountersType" in q: raise no
        f = "this" if me else self.all(self.filt(v))
        if not me and "Self" in v: raise no
        for k in list(p): p.take(k)
        e = {"f": f}
        if "ExiledWithSource" in self.whole(): e["keep"] = True; self.exiles_with = True
        if q.get("SubAbility"): e["do"] = self.effects_of(q["SubAbility"], Ctx("die", it="event", that="event", itself=me))
        self.e.setdefault("falls", []).append(e)
        return True
    def whole(self): return "\n".join([*self.a, *self.t, *self.s, *self.svars.values()])
    def comes_in(self, p, w):
        """How it enters itself: "you may behold a Jace. If you don't, this land enters tapped"."""
        f = None
        if w.get("DB") == "Tap" and w.get("ETB") == "True" and set(w) <= {"DB", "ETB", "Defined", "UnlessCost", "UnlessPayer"} and w.get("UnlessPayer", "You") == "You" and (m := re.fullmatch(r"Behold<1/([^>/]+)(/[^>]*)?>", w.get("UnlessCost") or "")): f = m[1]
        elif w.get("DB") == "Reveal" and w.get("Optional") == "True" and w.get("RememberRevealed") == "True" and set(w) <= {"DB", "RevealValid", "Optional", "RememberRevealed", "SubAbility"}:
            q = P(self.svars.get(w.get("SubAbility") or "", "")); n = self.svars.get(q.get("ConditionCheckSVar") or "", "")
            m = re.fullmatch(r"Count\$RememberedSize/Plus\.(\w+)", n)
            if q.get("DB") == "Tap" and q.get("ConditionSVarCompare") == "EQ0" and m and self.svars.get(m[1]) in (f"Count$Valid {w['RevealValid']}.inZoneBattlefield+YouCtrl", f"Count$Valid {w['RevealValid']}.YouCtrl"): f = w["RevealValid"]
        if not f: return False
        for k in list(p): p.take(k)
        self.one("tapped_unless", "behold " + self.filt(f)); return True
    def r_DamageDone(self, p):
        """Damage that is prevented, and what happens instead; halves; numbers that vary."""
        w = P(self.svars.get(p.get("ReplaceWith") or "", ""))
        for k in ("Delirium", "Revolt"):
            if p.get(k) == "True": p.pop(k); p["Condition"] = k
        amount = w.get("Amount") or w.get("VarValue") or ""
        n = self.svars.get(amount, amount); m = re.fullmatch(r"ReplaceCount\$DamageAmount/(Plus\.([A-Za-z]\w*)|HalfUp|Twice|Thrice|Plus\.\d+|Times\.\d+)", n)
        prevented = p.get("PreventionEffect") == "True" and w.get("DB") not in ("ReplaceDamage", "ReplaceEffect", None) or w.get("DB") == "Mill" and p.get("ValidTarget")
        if not prevented and w.get("DB") == "ReplaceEffect" and w.get("VarName") == "Affected" and w.get("VarType") == "Card" and w.get("VarValue") in ("Equipped", "Enchanted") and p.get("ValidTarget") == "You" and not set(p) - IDLE - {"Event", "ValidTarget", "ReplaceWith", "DamageTarget"} and self.on_creature():
            for k in list(p): p.take(k)
            self.eq["pariah"] = True; return True
        if not prevented and not (m and (m[2] or m[1] == "HalfUp" and w.get("DB") == "ReplaceDamage" or n is amount)): return super().r_DamageDone(p)
        e = {}
        src, to, combat, mode = p.take("ValidSource"), p.take("ValidTarget"), p.take("IsCombat"), p.take("ExecuteMode")
        for k in ("Event", "ReplaceWith", "Prevent", *IDLE): p.take(k)
        # ("while it has a +1/+1 counter on it")
        g = re.fullmatch(r"Card\.Self\+(counters_G[ET]\d+_P1P1)", to or "")
        if g: to = "Card.Self"; e["if"] = self.compare_counters(g[1])
        if (c := self.conds(p)): e["if"] = c
        p.done("replacement DamageDone")
        who, perms = "", []
        for t in (to or "Player,Permanent").split(","):
            k = {"You": "you", "Player.You": "you", "Opponent": "opps", "Player.Opponent": "opps", "Player": "players"}.get(t)
            if k: who = k if not who else self.no("replacement DamageDone", p.line)
            else: perms.append(t)
        if who: e["who"] = who
        if perms == ["Card.EquippedBy"] or perms == ["Creature.EquippedBy"] or perms == ["Creature.EnchantedBy"] or perms == ["Card.EnchantedBy"]: e["to"] = "bearer"
        elif perms in (["Card.Self"], ["Creature.Self"]): e["to"] = "this"
        elif perms: e["to"] = self.all(self.filt(",".join(perms)))
        if src:
            s = ",".join(x for x in src.split(",") if x.split(".")[0] != "Emblem")
            if s in ("Card.Self", "Creature.Self"): e["by"] = "this"
            elif s != "Card": e["by"] = self.filt(s)
        if combat: e["combat"] = combat == "True"
        if prevented:
            if who and perms: raise Refuse("replacement DamageDone", p.line)
            fx = self.effects_of(self.name_of(w), Ctx("hurt" if who else "damaged", it="event", that="event", itself=e.get("to") == "this"))
            # (what comes once for each source, and not once for all of it, would count too few here)
            if mode in ("PerSource", "PerTarget") and "amount" not in str(fx): raise Refuse("replacement DamageDone", p.line)
            if "'it" in str(fx) and who: raise Refuse("replacement DamageDone", p.line)
            e["do"] = fx
        elif m[1] == "HalfUp": e["half"] = True
        elif w.get("DB") == "ReplaceEffect" and re.fullmatch(r"Twice|Thrice|Times\.\d+|Plus\.\d+", m[1]):
            if m[1].startswith("Plus"): e["plus"] = int(m[1][5:])
            else: e["times"] = {"Twice": 2, "Thrice": 3}.get(m[1]) or int(m[1][6:])
        elif m[2]: e["more"] = self.num(m[2], Ctx("static", itself=True))
        else: raise Refuse("replacement DamageDone", p.line)
        self.harm(e)
        return True
    def name_of(self, w):
        return next(k for k, v in self.svars.items() if v == w.line)
    def on_creature(self): return self.is_("Artifact") and "Equipment" in self.subs or "aura" in self.eq
    def compare_counters(self, w):
        m = re.fullmatch(r"counters_(GE|GT)(\d+)_P1P1", w)
        return f"src.counters >= {int(m[2]) + (m[1] == 'GT')}"
    def r_AddCounter(self, p):
        """More counters, or fewer: whose, on what, by whom."""
        no = Refuse("replacement AddCounter", p.line)
        w = P(self.svars.get(p.get("ReplaceWith") or "", "")); m = re.fullmatch(r"ReplaceCount\$CounterNum/(Plus\.(\d+)|Twice|HalfDown)", self.svars.get(w.get("Amount") or "", ""))
        kind, by = p.get("ValidCounterType"), p.get("ValidSource")
        if w.get("DB") != "ReplaceCounter" or set(w) - {"DB", "Amount", "ValidSource", "ValidCounterType", "ChooseCounter"} or not m or kind not in (None, "P1P1") or by not in (None, "You", "Opponent") or set(p) - IDLE - {"Event", "ValidCard", "ValidObject", "ValidPlayer", "ValidCounterType", "ValidSource", "ReplaceWith", "EffectOnly"}: raise no
        e = {"by": {"You": "you", "Opponent": "opps"}[by]} if by else {}
        e |= {"plus": int(m[2])} if m[2] else {"times": 2} if m[1] == "Twice" else {"half": True}
        v = [x.replace("YourTeamCtrl", "YouCtrl") for x in (p.get("ValidCard") or p.get("ValidObject") or "").split(",") if x] + [x for x in (p.get("ValidPlayer") or "").split(",") if x]
        who = [x for x in v if x in ("You", "Player")]; perms = [x for x in v if x not in who]
        if any(x in ("Opponent", "Player.Opponent") for x in v) or not v: raise no
        if kind is None: e["all"] = True
        # (a cost is no effect, but it puts them there as well)
        if kind is None and p.get("EffectOnly") != "True": e["costs"] = True
        e["who"] = {"You": "you", "Player": "any"}[who[0]] if who else "none"
        if who and kind: raise no
        if perms:
            f = "this" if perms in (["Card.Self"], ["Creature.Self"]) else self.all(self.filt(",".join(perms)))
            e["f"] = f
            if f != "this" and not all("you" in x.split() for x in f.split(" | ")): e["wide"] = True
        else: e["f"] = "any"; e["only_who"] = True
        for k in list(p): p.take(k)
        self.e.setdefault("growth", []).append(e)
        return True
    def r_CreateToken(self, p):
        """Tokens of every player, other tokens instead, and one more with them."""
        no = Refuse("replacement CreateToken", p.line)
        w = P(self.svars.get(p.get("ReplaceWith") or "", "")); v, who = p.get("ValidToken"), p.get("ValidPlayer")
        if w.get("DB") != "ReplaceToken" or set(p) - IDLE - {"Event", "ValidToken", "ValidPlayer", "ReplaceWith", "EffectOnly"} or set(w) - {"DB", "Type", "Amount", "TokenScript", "SpellDescription"}: raise no
        mine = who == "You" or v and all("YouCtrl" in x for x in v.split(","))
        f = self.filt(v) if v else "any"
        f = " | ".join(" ".join(y for y in x.split() if y != "you") or "any" for x in f.split(" | "))
        kind, n, ts = w.get("Type"), w.get("Amount", "1"), (w.get("TokenScript") or "").split(",")
        if kind == "Amount" and not mine and not who and not v and n in ("2", "Twice", "1"): e = {"f": f, "times": 2, "all": True}
        elif kind == "Amount" and mine and n in ("2", "Twice", "1"): e = {"f": f, "times": 2}
        elif kind == "AddToken" and mine and n == "1" and len(ts) == 1: e = {"f": f, "name": self.lib.token(ts[0])}
        elif kind == "ReplaceToken" and mine and len(ts) == 1 and "Amount" not in w: e = {"f": f, "swap": self.lib.token(ts[0])}
        elif kind == "ReplaceToken" and mine and len(ts) == 2 and v and self.lib.token(ts[0]) == v.split(".")[0]: e = {"f": f, "name": self.lib.token(ts[1])}
        else: raise no
        for k in list(p): p.take(k)
        self.e.setdefault("mints", []).append(e)
        return True
    def r_Draw(self, p):
        if super().r_Draw(p): return True
        who = {"You": "you", "Opponent": "opps", "Player.Opponent": "opps", "Player": "players"}.get(p.get("ValidPlayer"))
        if not who or set(p) - IDLE - {"Event", "ValidPlayer", "ReplaceWith", "Optional", "NotFirstCardInDrawStep", "Hellbent", "IsPresent", "PresentZone", "PresentCompare", "CheckSVar", "SVarCompare"}: raise Refuse("replacement Draw", p.line)
        e = {"who": who}
        if p.take("Hellbent"): e["if"] = "hand <= 0"
        if (c := self.conds(p)): e["if"] = c
        if p.take("Optional"): e["may"] = True
        if p.take("NotFirstCardInDrawStep"): e["extra"] = True
        run = p.take("ReplaceWith")
        for k in list(p): p.take(k)
        e["do"] = self.effects_of(run, Ctx("draw", that="event"))
        self.e.setdefault("instead", []).append(e)
        return True

    # ---- what one player chooses
    def x_PutCounter(self, p, c):
        """"Put a flying, lifelink, or +1/+1 counter on it"."""
        k = p.get("CounterType") or ""
        if "," not in k: return super().x_PutCounter(p, c)
        if "ValidTgts" in p and not re.search(r"\d", k): return super().x_PutCounter(p, c)
        if "ValidTgts" in p or p.get("CounterNum", "1") != "1": raise Refuse("counters", k)
        rest = p.line; of = []
        for x in k.split(","):
            q = P(rest.replace(f"CounterType$ {k}", f"CounterType$ {x}")); q.take("DB"); q.take("AB"); q.take("SP"); q.take("SubAbility"); q.take("Cost")
            of.append(super().x_PutCounter(q, c)); q.done("PutCounter")
        for x in list(p): p.take(x)
        return [{"do": "choose", "of": of}]
    def for_whom(self):
        super().for_whom()
        # (what hurts the creature that wears it is for an opponent's)
        if "aura" in self.eq and not self.eq.get("helps") and any(t.get("f") == "bearer" and t["do"][0]["do"] == "damage" and t["do"][0].get("to") == "it" for t in self.trigs): self.eq["harm"] = True
    def x_GenericChoice(self, p, c):
        """"Choose one" of an ability that isn't a Charm."""
        if not {"AILogic", "ShowChoice"} & set(p) and "Defined" in p: return super().x_GenericChoice(p, c)
        v = p.take("Choices"); p.need("Defined", "You"); p.take("AILogic"); p.take("ShowChoice")
        if set(p) - p.used - {"SpellDescription", "StackDescription"}: raise Refuse("effect GenericChoice", p.line)
        of = [self.run(x, c.but()) for x in v.split(",")]
        if any("'it'" in str(x) and "'aim'" not in str(x) for x in of): raise Refuse("effect GenericChoice", p.line)
        return [{"do": "choose", "of": of}]

    # ---- T: what a line says about when it triggers, in words that are no condition of a script
    def trigger_(self, p, granted=False):
        # (what is announced to every card in a graveyard; attacks and damage by several at once aren't)
        if p.get("TriggerZones") == "Graveyard" and p.get("Mode") in ("CommitCrime", "AttackersDeclared", "LifeGained", "Drawn", "Sacrificed", "DiscardedAll", "RingTemptsYou", "CounterAddedOnce", "LandPlayed", "Taps") and not granted and not re.search(r"\bSelf\b", p.get("ValidCard") or ""):
            p["TriggerZones"] = "Battlefield"; n = len(self.trigs); self.trigger_(p)
            for t in self.trigs[n:]:
                if t["on"] in ("attack_with", "attack_player", "hit_any", "hit_all", "state") or t["on"].endswith("_self") or set(t) & {"once", "batch"} or any(x in ONCE - {"that_is_you", "not that_is_you"} or x.startswith("then{") for x in ands(t.get("if", ""))) or re.search(r"'to': 'self'|src\.|'charge'", str(t)): raise Refuse("trigger from a zone", "Graveyard")
                t["zone"] = "graveyard"
            return
        more = []
        for k, w in FLAGS.items():
            if p.get(k) == "True": p.pop(k); more.append(w)
        # ("while you're the monarch": it isn't asked again)
        loose = p.pop("NoResolvingCheck", None)
        if (d := p.get("CheckDefinedPlayer")) in CHECKED: p.pop("CheckDefinedPlayer"); more.append(CHECKED[d])
        n = len(self.trigs)
        super().trigger_(p, granted)
        for t in self.trigs[n:]:
            if more: t["if"] = " and ".join(([t["if"]] if "if" in t else []) + more)
            if loose and "if" in t: t["if"] = " and ".join(x if x in ONCE else "then{%s}" % x for x in ands(t["if"]))
            # (what works in a graveyard isn't asked for its condition before it resolves)
            if t.get("zone") == "graveyard" and any(x in ONCE or x.startswith("then{") for x in ands(t.get("if", ""))): raise Refuse("trigger from a zone", "Graveyard")
    its = ("sacrificed", "hurt", "deals", "struck", "block", "stopped", "marked", "aimed", "targeted", "activates", "taps_for_mana", "sunk")
    def known(self, v, c):
        ev = c.event if c else ""
        if v in ("TriggerCount$DamageAmount", "TriggerCount$Amount", "TriggeredPlayersTargets$Amount", "TriggerObjectsAttackers$Amount"):
            if v.endswith("$DamageAmount") and ev in ("deals", "struck", "hurt_once"): return "amount"
            if v == "TriggerCount$Amount" and ev == "discards" or v.startswith("TriggeredPlayers") and ev == "hit_all" or v.startswith("TriggerObjects") and ev in ("attack_group", "attack_player"): return "amount"
        # (X of a spell that somebody casts is known to nobody else)
        if v == "Count$xPaid" and ev in ("aimed", "marked", "magecraft", "hurt", "deals"): raise Refuse("number", v)
        if ev == "cast" and re.fullmatch(r"TriggeredCard(LKICopy)?\$CardManaCost(LKI)?", v): return "it.mv"
        return super().known(v, c)
    def players(self, d, c):
        ev = c.event
        if c.that == "event":
            if ev == "draw" and d in ("TriggeredCardOwner", "TriggeredCardController", "TriggeredPlayer"): return "that_player"
            if ev in ("activates", "taps_for_mana") and d in ("TriggeredActivator", "TriggeredPlayer", "TriggeredCardController"): return "that_player"
            if ev == "attack_group" and d == "TriggeredAttackingPlayer": return "that_player"
            if ev == "attack_player" and d in ("TriggeredAttackingPlayer", "TriggeredAttackerController"): return "its_controller"
            if ev == "hurt_once" and d in ("TriggeredTarget", "TriggeredPlayer"): return "that_player"
            if ev in ("aimed", "marked") and d in ("TriggeredActivator", "TriggeredSourceController", "TriggeredPlayer"): return "that_player"
            if ev == "cast" and d in ("TriggeredCardController", "TriggeredActivator", "TriggeredPlayer"): return "that_player"
            if ev == "sunk" and d in ("TriggeredCardOwner", "TriggeredCardController"): return "that_player"
        if ev in ("deals", "struck", "block", "stopped", "wound_self") and c.it == "event" and d in ("TriggeredSourceController", "TriggeredCardController", "TriggeredTargetController", "TriggeredBlockerController", "TriggeredAttackerController"):
            if d in {"deals": ("TriggeredSourceController",), "struck": ("TriggeredTargetController", "TriggeredCardController"), "block": ("TriggeredBlockerController",), "stopped": ("TriggeredAttackerController",)}.get(ev, ()): return "its_controller"
        return super().players(d, c)
    def thing(self, d, c):
        w = re.sub(r"LKICopy$", "", d or ""); ev = c.event
        if ev == "wound_self" and w == "TriggeredTarget": return "blocker"
        mine = {"deals": "TriggeredSource", "struck": "TriggeredTarget", "block": "TriggeredBlocker", "stopped": "TriggeredAttacker", "marked": "TriggeredTarget", "aimed": "TriggeredTarget", "targeted": "TriggeredTarget", "activates": "TriggeredCard", "taps_for_mana": "TriggeredCard"}.get(ev)
        if mine:
            if w == mine: return "self" if c.itself else "it" if c.it == "event" else self.no("what", d)
            if w.startswith("Triggered"): raise Refuse("what", d)
        return super().thing(d, c)
    # who casts, draws, commits a crime: the player of the event
    def of_whom(self, who):
        w = {"You": ["that_is_you"], "Player": [], None: [], "Each": [], "Opponent": ["not that_is_you"], "Player.Opponent": ["not that_is_you"], "Player.Active": ["their_turn"], "Player.!Active": ["not their_turn"],
             "Opponent.!Active": ["not that_is_you", "not their_turn"], "Player.Opponent+!Active": ["not that_is_you", "not their_turn"], "Player.!Active+Opponent": ["not that_is_you", "not their_turn"], "Opponent.Active": ["not that_is_you", "their_turn"], "Player.Opponent+Active": ["not that_is_you", "their_turn"]}.get(who)
        if w is None: raise Refuse("trigger", f"whose: {who}")
        return list(w)
    def shut(self, on, f=None, c=(), **more):
        """One trigger, with its filter and conditions where there are any."""
        return [{"on": on, **({"f": f} if f and f != "any" else {}), **({"if": " and ".join(c)} if c else {}), **more}]
    def whose_f(self, v, zone="battlefield", stack=False):
        """A filter without whose it is, and that (you, opp or None)."""
        w = "you" if v and all(re.search(r"\bYou(Ctrl|Own)\b", x) for x in v.split(",")) else "opp" if v and all(re.search(r"\bOpp(Ctrl|Own)\b", x) for x in v.split(",")) else None
        if not w and re.search(r"\b(You|Opp|YouDont)(Ctrl|Own)\b", v or ""): raise Refuse("trigger", v)
        f = re.sub(r"\+?\b(You|Opp)(Ctrl|Own)\b", "", v or "Card").replace(".+", ".").replace(".,", ",").rstrip(".")
        return (self.filt(f, stack=True) if stack else self.filt(f, zone)), w
    def t_SpellCast(self, p):
        v, who, nth, at = p.get("ValidCard"), p.get("ValidActivatingPlayer"), p.get("ActivatorThisTurnCast"), p.get("TargetsValid")
        me = v and re.fullmatch(r"Card\.Self(\+kicked( 1)?)?", v)
        if me and who in (None, "You") and not nth and not at:
            for k in ("ValidCard", "ValidActivatingPlayer"): p.take(k)
            p.need("ValidSA", "Spell")
            if me[1] and not self.kicked: raise Refuse("trigger SpellCast", p.line)
            return self.shut("cast_self", c=["x >= 1"] if me[1] else [])
        if not nth and not at and not (who and "Active" in who) or v and "Self" in v: return super().t_SpellCast(p)
        for k in ("ValidCard", "ValidActivatingPlayer", "ActivatorThisTurnCast", "TargetsValid"): p.take(k)
        p.need("ValidSA", "Spell")
        c = self.of_whom(who)
        f, w = self.whose_f(v, stack=True)
        if w and not (w == "you" and who == "You" or w == "opp" and "Opp" in (who or "")): raise Refuse("trigger SpellCast", p.line)
        if nth:
            m = re.fullmatch(r"(EQ|GE|GT)(\d)", nth)
            if not m: raise Refuse("trigger SpellCast", p.line)
            lo = int(m[2]) + (m[1] == "GT")
            if lo == 1 and m[1] == "EQ" and f == "any": c.append("first_spell")
            elif lo == 2 and m[1] == "EQ" and f == "any": c.append("second_spell")
            else:
                n = "that{cast#%s}" % " | ".join(join("" if x == "any" else x, "you") for x in f.split(" | "))
                c.append("then{%s}" % (f"{n} <= 1" if (lo, m[1]) == (1, "EQ") else f"{n} >= {lo}" + (f" and {n} <= {lo}" if m[1] == "EQ" else "")))
        if at:
            # (the engine's event is about the one target that is chosen as the spell is cast)
            f0 = "this" if at in ("Card.Self", "Creature.Self") else self.all(self.filt(at.replace("+inZoneBattlefield", "").replace(".inZoneBattlefield", "")))
            if f != "any": c.append("spell_is " + f)
            self.e["note"] = "; ".join(x for x in (self.e.get("note"), "of a spell with several targets only the first is looked at") if x)
            return self.shut("aimed", f0, c)
        return self.shut("cast", f, c)
    def t_Drawn(self, p):
        v, who, n = p.get("ValidCard"), p.get("ValidPlayer"), p.get("Number")
        if who is None and n in (None, "2") and v not in (None, "Card") and "Active" not in v: return super().t_Drawn(p)
        for k in ("ValidCard", "ValidPlayer", "Number"): p.take(k)
        f, w = self.whose_f(v, "library") if v else ("any", None)
        if f != "any" or w and who: raise Refuse("trigger Drawn", p.line)
        c = self.of_whom({"you": "You", "opp": "Opponent"}[w] if w else who)
        if n: c.append(f"nth_draw {int(n)}")
        return self.shut("draw", c=c)
    def t_LifeGained(self, p):
        if p.take("FirstTime"): return self.shut("gain_life", c=[super().t_LifeGained(p)[0]["if"], "first_gain"])
        return super().t_LifeGained(p)
    def t_DiscardedAll(self, p):
        f, w = self.whose_f(p.take("ValidCard"), "graveyard"); c = self.of_whom(p.take("ValidPlayer") or {"you": "You", "opp": "Opponent"}.get(w))
        if p.take("FirstTime"):
            if c != ["that_is_you"]: raise Refuse("trigger DiscardedAll", p.line)
            c.append("then{discarded#%s <= 1}" % join("" if f == "any" else f, "you"))
        return self.shut("discards", f, c, batch=True)
    def t_CommitCrime(self, p): return self.shut("crime", c=self.of_whom(p.take("ValidPlayer")))
    def t_CounterAddedOnce(self, p):
        by = p.take("ValidSource")
        if by not in (None, "You"): raise Refuse("trigger CounterAddedOnce", p.line)
        got = super().t_CounterAddedOnce(p)
        if by: got[0]["if"] = "you_put"
        return got
    def t_ChangesZoneAll(self, p):
        a, b, v = p.get("Origin"), p.get("Destination"), p.get("ValidCards") or "Card"
        if (a, b) not in (("Graveyard", "Any"), ("Graveyard", None), ("Library", "Graveyard")) or "Self" in v: return super().t_ChangesZoneAll(p)
        for k in ("Origin", "Destination", "ValidCards"): p.take(k)
        f, w = self.whose_f(v, "graveyard"); c = self.of_whom({"you": "You", "opp": "Opponent", None: None}[w])
        if a == "Library": return self.shut("sunk", f, c, batch=True)
        return self.shut("cards_left", c=c) if f == "any" else self.shut("card_left", f, c, batch=True)
    # ---- damage
    def t_DamageDone(self, p):
        s, t, combat, n = p.get("ValidSource"), p.get("ValidTarget"), p.get("CombatDamage"), p.get("DamageAmount")
        me = s and re.fullmatch(r"(Card|Creature|Permanent)\.Self", s)
        def take():
            for k in ("ValidSource", "ValidTarget", "CombatDamage", "DamageAmount"): p.take(k)
        if t == "Creature" and combat == "True" and me and not n: take(); return self.shut("wound_self")
        if n:
            m = re.fullmatch(r"G([ET])(\d+)", n)
            if not m or t not in ("Player", "Opponent", "Player.Opponent", "You"): raise Refuse("trigger DamageDone", p.line)
            p.pop("DamageAmount"); got = super().t_DamageDone(p)
            if len(got) != 1 or got[0]["on"] not in ("hurt", "hit", "hit_self"): raise Refuse("trigger DamageDone", p.line)
            got[0]["if"] = " and ".join([got[0]["if"]] if "if" in got[0] else []) + (" and " if "if" in got[0] else "") + f"amount >= {int(m[2]) + (m[1] == 'T')}"
            return got
        return super().t_DamageDone(p)
    def t_DamageDoneOnce(self, p):
        s, t, combat, n = p.get("ValidSource"), p.get("ValidTarget"), p.get("CombatDamage"), p.get("DamageAmount")
        def take():
            for k in ("ValidSource", "ValidTarget", "CombatDamage", "DamageAmount"): p.take(k)
        kind = {"True": ["combat_damage"], "False": ["not combat_damage"], None: []}[combat]
        some = lambda x: x in (None, "Card", "Card,Emblem")
        big = []
        if n:
            m = re.fullmatch(r"G([ET])(\d+)", n)
            if not m: raise Refuse("trigger DamageDoneOnce", p.line)
            big = [f"amount >= {int(m[2]) + (m[1] == 'T')}"]
        if t == "You" and s and not some(s) and combat == "True" and not n:
            f = self.filt(s); take()
            return self.shut("hit_any", f, ["that_is_you"])
        if t in ("You", "Player", "Opponent", "Player.Opponent") and some(s): take(); return self.shut("hurt_once", c=self.of_whom(t) + kind + big)
        if s in ("Card.Self", "Creature.Self") and t is None: take(); return self.shut("deals", "this", kind + big)
        if t and some(s) and not self.is_player(t.split(",")[0]):
            me = t in ("Card.Self", "Creature.Self")
            if me and not kind and not big: return super().t_DamageDoneOnce(p)
            if not me and "Self" in t: raise Refuse("trigger DamageDoneOnce", p.line)
            take(); return self.shut("struck", "this" if me else self.bearer(self.filt(t)), kind + big)
        return super().t_DamageDoneOnce(p)
    def t_DamageDealtOnce(self, p):
        s, t, combat = p.get("ValidSource"), p.get("ValidTarget"), p.get("CombatDamage")
        if combat == "True" and not t: return super().t_DamageDealtOnce(p)
        if combat or t not in (None, "Player,Permanent", "Permanent,Player") or not s: raise Refuse("trigger DamageDealtOnce", p.line)
        for k in ("ValidSource", "ValidTarget"): p.take(k)
        me = s in ("Card.Self", "Creature.Self", "Permanent.Self")
        if not me and "Self" in s: raise Refuse("trigger DamageDealtOnce", p.line)
        # (only permanents: a spell of that kind would be one as well)
        return self.shut("deals", "this" if me else self.bearer(self.filt(s.replace("RedSource", "Red"))))
    def t_DamageAll(self, p):
        s, t, combat = p.take("ValidSource"), p.take("ValidTarget"), p.take("CombatDamage")
        if t not in ("Opponent", "Player.Opponent", "Player") or not s and t == "Player" or combat == "False": raise Refuse("trigger DamageAll", p.line)
        f = self.filt((s or "Card").replace("+inZoneBattlefield", ""))
        if t == "Player" and not all("you" in x.split() for x in f.split(" | ")): raise Refuse("trigger DamageAll", p.line)
        return self.shut("hit_all", f, ["combat_damage"] if combat else [])
    # ---- fights
    def t_Blocks(self, p):
        v = p.take("ValidCard") or "Creature"
        if p.take("ValidBlocked") or "Self" in v and v not in ("Card.Self", "Creature.Self"): raise Refuse("trigger Blocks", p.line)
        return self.shut("block", "this" if "Self" in v else self.bearer(self.filt(v)))
    def t_AttackerBlocked(self, p):
        v, b = p.get("ValidCard"), p.get("ValidBlocker")
        def take():
            for k in ("ValidCard", "ValidBlocker"): p.take(k)
        if b in ("Card.Self", "Creature.Self") and v in (None, "Creature", "Card"): take(); return self.shut("blocked", "creature", ["blocked_by_self"])
        if b in (None, "Creature"):
            if v and ("Self" not in v or v in ("Card.Self", "Creature.Self")): take(); return self.shut("stopped", "this" if "Self" in v else self.bearer(self.filt(v)))
        return super().t_AttackerBlocked(p)
    def t_BecomesTarget(self, p):
        v, by, kind = p.get("ValidTarget"), p.get("ValidSource"), p.get("SourceType")
        if by in ("Spell", "Spell.YouCtrl", "Spell.OppCtrl") and v and not kind and not p.get("FirstTime") and "Spell" not in v and "Player" not in v and "You" not in v.split(","):
            for k in ("ValidTarget", "ValidSource"): p.take(k)
            if "Self" in v and v not in ("Card.Self", "Creature.Self", "Permanent.Self"): raise Refuse("trigger BecomesTarget", p.line)
            f = "this" if "Self" in v else self.bearer(self.filt(v.replace("+inZoneBattlefield", "").replace(".inZoneBattlefield", "")))
            return self.shut("marked", f, self.of_whom({"Spell": None, "Spell.YouCtrl": "You", "Spell.OppCtrl": "Opponent"}[by]))
        return super().t_BecomesTarget(p)
    def t_AttackersDeclared(self, p):
        who, v, n, at = p.get("AttackingPlayer"), p.get("ValidAttackers"), p.get("ValidAttackersAmount"), p.get("AttackedTarget")
        def take():
            for k in ("AttackingPlayer", "ValidAttackers", "ValidAttackersAmount", "AttackedTarget"): p.take(k)
        m = re.fullmatch(r"GE(\d+)", n or "GE1")
        if not m: return super().t_AttackersDeclared(p)
        if at in ("You", "You,Planeswalker.YouCtrl") and who in ("Player.Opponent", "Opponent", "Player", None) and v in (None, "Creature") and not n:
            take(); return self.shut("attack_player", "creature", ["that_is_you"])
        if at: return super().t_AttackersDeclared(p)
        if v in ("Card.Self", "Creature.Self") and not n and who in (None, "You"): take(); return self.shut("attack_self")
        if who in ("Player", None) and v in (None, "Creature"): take(); return self.shut("attack_group", c=[f"amount >= {m[1]}"] if n else [])
        if who == "You" and v and "Self" in v and not n:
            if any("Self" in x and x not in ("Card.Self", "Creature.Self") for x in v.split(",")): raise Refuse("trigger AttackersDeclared", p.line)
            take(); return self.shut("attack_with", " | ".join("this" if "Self" in x else join(self.filt(x), "you") for x in v.split(",")))
        return super().t_AttackersDeclared(p)
    def t_AttackersDeclaredOneTarget(self, p):
        m = re.fullmatch(r"GE(\d+)", p.get("ValidAttackersAmount") or "")
        if m and p.get("AttackingPlayer") == "You" and p.get("ValidAttackers") in (None, "Creature", "Creature.YouCtrl"):
            p.pop("ValidAttackersAmount"); got = super().t_AttackersDeclaredOneTarget(p)
            got[0]["if"] = (got[0]["if"] + " and " if "if" in got[0] else "") + f"amount >= {m[1]}"
            return got
        return super().t_AttackersDeclaredOneTarget(p)
    # ---- phases, states, abilities, mana
    def t_Phase(self, p):
        ph, k, who = p.get("Phase"), p.get("PhaseCount"), p.get("ValidPlayer")
        on = {("Main2", None): ["main2"], ("Main", "2"): ["main2"], ("Main", "1"): ["main"], ("Main1,Main2", None): ["main", "main2"], ("Main", None): ["main", "main2"]}.get((ph, k))
        if on and who == "You": [p.take(x) for x in ("Phase", "PhaseCount", "ValidPlayer")]; return [{"on": x} for x in on]
        return super().t_Phase(p)
    def t_Always(self, p): return self.shut("state")
    # ---- Rooms (`Rules::room`; the door of a half is `self.door`)
    def t_UnlockDoor(self, p):
        who, v, this = (p.get(k) for k in ("ValidPlayer", "ValidCard", "ThisDoor"))
        if who != "You" or v != "Card.Self" or this != "True" or not hasattr(self, "door"): raise Refuse("trigger UnlockDoor", p.line)
        for k in ("ValidPlayer", "ValidCard", "ThisDoor"): p.take(k)
        return [{"on": "opened", "f": "this", "if": f"amount >= {self.door} and amount <= {self.door}"}]
    def t_FullyUnlock(self, p):
        who, v = p.get("ValidPlayer"), p.get("ValidCard")
        if who != "You" or v not in (None, "Card", "Room"): raise Refuse("trigger FullyUnlock", p.line)
        for k in ("ValidPlayer", "ValidCard"): p.take(k) if k in p else None
        return [{"on": "opened", "f": "you", "if": "amount >= 3"}]
    def t_AbilityCast(self, p):
        v, who, sa = p.take("ValidCard"), p.take("ValidActivatingPlayer"), p.take("ValidSA")
        c = self.of_whom(who)
        if sa == "Activated.Loyalty": c.append("amount >= 1")
        elif sa not in ("SpellAbility.!ManaAbility", "Activated.!ManaAbility"): raise Refuse("trigger AbilityCast", p.line)
        if v and any("inZoneBattlefield" not in x and "inRealZoneBattlefield" not in x for x in v.split(",")) or not v and sa != "Activated.Loyalty": raise Refuse("trigger AbilityCast", p.line)
        f = self.filt(re.sub(r"[.+]in(Real)?ZoneBattlefield", "", v)) if v else None
        return self.shut("activates", self.all(f) if f and f != "permanent" else None, c)
    def more_mana(self, p):
        """"Whenever you tap a Swamp for mana, add an additional {B}": for every permanent that matches; and what isn't mana."""
        v, who, q = p.get("ValidCard"), p.get("Activator"), P(self.svars.get(p.get("Execute") or "", ""))
        if set(p) - {"Mode", "ValidCard", "Activator", "Execute", "Static", "TriggerZones", "TriggerDescription"} and p.get("Static"): raise Refuse("trigger TapsForMana", p.line)
        if p.get("Static") == "True" and who == "You" and v and not re.search("Self|AttachedBy|EnchantedBy|EquippedBy", v):
            c = q.get("Produced") if q.get("DB") == "Mana" and (q.get("Amount") or "1") == "1" and not set(q) - {"DB", "Produced", "Amount", "Defined"} else "=" if q.get("DB") == "ManaReflected" and q.get("ColorOrType") == "Type" and q.get("ReflectProperty") == "Produced" and not set(q) - {"DB", "ColorOrType", "ReflectProperty", "Defined"} else None
            if c in ("W", "U", "B", "R", "G", "=") and q.get("Defined", "You") in ("You", "TriggeredActivator"):
                f = " | ".join(join(x, "you") for x in self.filt(v).split(" | "))
                for k in list(p): p.take(k)
                self.one("tap_more", [f, c]); return
        if p.get("Static") == "True" and who is None and v and not re.search("Self|AttachedBy|EnchantedBy|EquippedBy|You|Opp", v) and q.get("Defined") in ("TriggeredActivator", "TriggeredCardController", "TriggeredPlayer"):
            c = "=" if q.get("DB") == "ManaReflected" and q.get("ColorOrType") == "Type" and q.get("ReflectProperty") == "Produced" and not set(q) - {"DB", "ColorOrType", "ReflectProperty", "Defined"} else q.get("Produced") if q.get("DB") == "Mana" and (q.get("Amount") or "1") == "1" and not set(q) - {"DB", "Produced", "Amount", "Defined"} else None
            if c in ("W", "U", "B", "R", "G", "="):
                f = self.filt(v)
                for k in list(p): p.take(k)
                self.one("tap_all", [f, c]); return
        if not p.get("Static") and v and not p.get("Produced"): return self.trigger_of_mana(p)
        super().more_mana(p)
    def trigger_of_mana(self, p):
        p["Mode"] = "TapsForManaToo"; p.used.discard("Mode")
        self.trigger_(p)
    def t_TapsForManaToo(self, p):
        v, who = p.take("ValidCard"), p.take("Activator")
        if "Self" in v and v not in ("Card.Self", "Creature.Self", "Permanent.Self"): raise Refuse("trigger TapsForMana", p.line)
        if "Self" not in v and "Opp" not in (who or ""): self.says("doesn't think of it as it taps for mana")
        return self.shut("taps_for_mana", "this" if "Self" in v else self.bearer(self.filt(v)), self.of_whom(who))
    def r_ProduceMana(self, p):
        q = P(self.svars.get(p.get("ReplaceWith") or "", "")); n = q.get("ReplaceAmount") or ""
        if p.get("ValidActivator") != "You" or q.get("DB") != "ReplaceMana" or set(q) != {"DB", "ReplaceAmount"} or not n.isdigit() or set(p) - IDLE - {"Event", "ValidActivator", "ValidCard", "ReplaceWith"} or "Self" in p["ValidCard"]: raise Refuse("replacement ProduceMana", p.line)
        f = self.filt(p["ValidCard"])
        for k in list(p): p.take(k)
        self.one("tap_times", ["you" if f in ("permanent", "any") else " | ".join(join(x, "you") for x in f.split(" | ")), int(n)]); return True

    # ---- S: once more, no life, no legend rule
    def s_Panharmonicon(self, p):
        mode, v, cause, to, out = [p.get(k) for k in ("ValidMode", "ValidCard", "ValidCause", "Destination", "Origin")]
        def take(*more):
            for k in ("ValidMode", "ValidCard", "ValidCause", "Destination", "Origin", "Secondary", *more): p.take(k)
            p.done("static Panharmonicon"); self.e.setdefault("value", 3.0)
        put = lambda x: self.e.setdefault("twice", []).append(x)
        if v == "Permanent.YouCtrl" and mode == "ChangesZone,ChangesZoneAll" and cause and "Self" not in cause:
            f = self.all(self.filt(cause))
            if (out, to) == (None, "Battlefield") and cause != "Land": take(); self.one("enter_double", f); return
            if (out, to) == ("Battlefield", None): take(); put({"on": "leave", "by": f}); return
        if v == "Permanent.YouCtrl" and mode == "DamageDone,DamageDoneOnce,DamageDealtOnce,DamageAll" and p.get("ValidSource") == "Creature.YouCtrl" and p.get("CombatDamage") == "True" and p.get("ValidTarget") == "Player":
            take("ValidSource", "CombatDamage", "ValidTarget"); put({"on": "hit"}); return
        if v and not mode and not cause and not out and not to and re.fullmatch(r"(Card\.Self\+equipped|Equipment\.Attached|Creature\.EquippedBy|,)+", v):
            take(); put({"f": " | ".join({"Card.Self+equipped": "this equipped", "Equipment.Attached": "Equipment on_src", "Creature.EquippedBy": "bearer"}[x] for x in v.split(","))}); return
        return super().s_Panharmonicon(p)
    def s_CantGainLife(self, p):
        who = p.take("ValidPlayer"); p.take("Secondary")
        if self.conds(p) or who not in ("Player", None, "Opponent", "Player.Opponent"): raise Refuse("static CantGainLife", p.line)
        self.one("no_gain_opps" if "Opp" in (who or "") else "no_gain", True)
    def s_IgnoreLegendRule(self, p):
        v = p.take("ValidCard") or ""
        if self.conds(p) or not v or not all("YouCtrl" in x for x in v.split(",")): raise Refuse("static IgnoreLegendRule", p.line)
        self.one("many", self.all(self.filt(v)))


