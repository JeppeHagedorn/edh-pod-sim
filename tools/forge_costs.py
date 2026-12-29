"""Counters of every kind, costs in parts, mana (engine: src/tally.rs). See tools/from_forge.py.
This class comes into play on the second try only (`General` in tools/from_forge.py): a card that the plain converter
takes is never read by it, so its entry stays as it is. A method here goes first and asks `super()` for what it doesn't know.

Counters: `counters` (+1/+1, -1/-1) and `charge` (the one kind that the card's own text is about) stay what they are; `put` puts any kind on anything.
Costs: `cost` knows more parts; what an effect asks for ("you may ... If you do", "unless ...") is a `price` with the same parts as an ability's cost.
Mana: with {T}, what else using it does stands in the mana ability itself; without {T} it is an ability like any other, whose mana stays for the phase."""
import copy, json, re

from from_forge import P, Ctx, Num, Refuse, KEYWORDS, SAYS, COLORS, braces, join, payable

# counters that nobody wants on something of their own
BAD = {"M1M1", "STUN"}
# "each", "this": what a price says about the card itself
ME = ("CARDNAME", "NICKNAME", "Card.TriggeredNewCard", "Card.Self", "OriginalHost")
# parts of a cost that only this file knows, and those that make sense only while an effect resolves
MINE = {"wither", "mill", "unmark", "loyalty_x", "some_x", "also", "blight"}
ONCE = {"draw"}


class Costs:
    def convert(self, token=False):
        e = super().convert(token)
        # ("if it has none left, sacrifice it and gain 4 life", which the script says twice: asked once, before it is gone)
        # (what isn't about "up to one target" happens without one, too)
        free = lambda x: x.get("do") in ("lose_life", "life", "draw", "scry", "surveil", "energy", "token", "mill", "if") and not re.search(r'"it(?!em)|its_|moved|"did"|amount', json.dumps(x))
        def one(l):
            k = 0
            while k < len(l):
                x = l[k]
                if isinstance(x, dict) and x.get("do") in ("aim", "aim_trick") and x.get("may") and any(free(y) for y in x["fx"]):
                    a, b = [], []
                    while x["fx"] and free(x["fx"][0]): a.append(x["fx"].pop(0))
                    while x["fx"] and free(x["fx"][-1]): b.insert(0, x["fx"].pop())
                    if x["fx"]: l[k:k + 1] = a + [x] + b; k += len(a)
                    else: x["fx"] = a + b
                if isinstance(x, list): one(x)
                elif isinstance(x, dict):
                    while x.get("do") == "if" and "else" not in x and k + 1 < len(l) and isinstance(l[k + 1], dict) and l[k + 1].get("do") == "if" and l[k + 1].get("c") == x["c"] and "else" not in l[k + 1] and "charge" in x["c"]: x["then"] = x["then"] + l.pop(k + 1)["then"]
                    # ("you may ... If you do, ...": judged and asked as one)
                    if x.get("do") == "may" and k + 1 < len(l) and isinstance(l[k + 1], dict) and l[k + 1].get("do") == "if" and "else" not in l[k + 1] and l[k + 1]["c"] in ("did", "amount >= 1"): x["fx"] = x["fx"] + [l.pop(k + 1)]
                    for v in x.values():
                        if isinstance(v, list): one(v)
                k += 1
        one([e.get("spell", []), *(a["do"] for a in e.get("act", []) + e.get("trig", []))])
        return e
    def chain(self, p, c):
        # ("if it has three or more, remove them. If you do, ...": if not, none came off, whatever the event's number was)
        # ("that player controls")
        if (who := p.get("TargetsWithDefinedController") or "") in ("TriggeredPlayer", "TriggeredTarget", "TriggeredDefendingPlayer") and "ValidTgts" in p and "," not in p["ValidTgts"] and p.get("Origin", "Battlefield") == "Battlefield":
            p.take("TargetsWithDefinedController"); p["ValidTgts"] += ("+" if "." in p["ValidTgts"] else ".") + "ControlledBy " + who
        some = (p.get("DB") or p.get("AB") or p.get("SP")) == "RemoveCounter" and ("RememberAmount" in p or "RememberRemoved" in p) and any(k.startswith("Condition") for k in p)
        fx = super().chain(p, c)
        return self.none_yet(c) + fx if some else fx
    # ---- counters
    def kind(self, k):
        """What the engine calls this kind of counter."""
        w = k.replace(" ", "_").lower()
        if k in ("P1P1", "M1M1"): return "+1/+1" if k == "P1P1" else "-1/-1"
        if re.fullmatch(r"[PM]\d+[PM]\d+", k) or w in ("any", "all", "existingcounter", "eachfromsource", "eachnoton", "energy", "poison", "experience", "rad", "ticket", "hone", "manabond"): raise Refuse("counters", k)
        return w
    def lays(self, k, n, w):
        """n counters of this kind on `w`."""
        if k in ("P1P1", "M1M1"):
            n = n.times(1 if k == "P1P1" else -1).out()
            return [{"do": "counters", **({"n": n} if n != 1 else {}), **({"to": w} if w != "self" else {})}]
        if w == "self" and k not in ("STUN", "SHIELD", "LOYALTY", "FINALITY", "LORE", "AGE", "CELL") and k.replace(" ", "_").lower() not in KEYWORDS:
            # (its own kind; a second one lies apart)
            if self.charge in (None, k): self.charges(k); return [{"do": "charge", **({"n": n.out()} if n.out() != 1 else {})}]
        return [{"do": "put", "kind": self.kind(k), **({"n": n.out()} if n.out() != 1 else {}), **({"to": w} if w != "self" else {})}]
    def stun(self, p, q, c): return None   # ("tap it and put a stun counter on it": two effects)
    def x_PutCounter(self, p, c):
        r = self.older(super().x_PutCounter, p, c)
        if r is not None: return r
        for k, do in (("Bolster", "bolster"), ("Monstrosity", "monstrous")):
            if k in p:
                if p.take("CounterNum") or p.get("CounterType") not in (None, "P1P1"): raise Refuse("counters", p.line)
                n = self.num(p.take(k), c); p.take("CounterType"); return [{"do": do, **({"n": n} if n != 1 else {})}]
        if any(k in p for k in ("ETB", "DividedAsYouChoose", "Adapt", "ForColor", "RememberCostMana", "TargetsForEachPlayer")): raise Refuse("counters", p.line)
        kinds = [k.strip() for k in (p.take("CounterTypes") or p.take("CounterType") or "P1P1").split(",")]
        one_of = len(kinds) > 1 and "CounterTypes" not in p
        if "CounterType" in p: p.take("CounterType")
        if (s := p.take("EachFromSource")) or kinds == ["EachFromSource"]:
            return self.heir(p, c, s)
        each = p.take("CounterNumPerDefined")
        if each:
            m = re.fullmatch(r"Valid (.+)", p.get("Defined") or "")
            v = self.svars.get(each, "")
            n = {"Count$CardPower": "it.power", "Count$CardToughness": "it.toughness", "Count$CardManaCost": "it.mv", "Count$CardCounters.P1P1": "it.plus"}.get(v)
            if not m or not n or kinds != ["P1P1"]: raise Refuse("counters", p.line)
            p.take("Defined"); p.take("CounterNum")
            return [{"do": "for_all", "f": self.all(self.filt(m[1])), "fx": [{"do": "counters", "n": n, "to": "it"}]}]
        n = self.expr(p.take("CounterNum") or "1", c)
        if len(kinds) > 1 and not one_of and n.out() != 1: raise Refuse("counters", p.line)
        for k in kinds: self.kind(k)
        p.take("RememberPut")
        # ("when you do": it always does)
        if p.get("RememberAmount") and n.out() == 1 and len(kinds) == 1 and (sub := self.svars.get(p.get("SubAbility") or "", "")).startswith("DB$ ImmediateTrigger") and "TriggerAmount$ Count$RememberedNumber |" in sub + " |":
            p.take("RememberAmount"); sub = re.sub(r"\| *TriggerAmount\$ [^|]*", "", sub)
            # (the condition is said twice)
            if (a := re.search(r"\| *IsPresent\$ ([^|]+?) *(?=\||$)", sub)) and re.search(r"ConditionPresent\$ " + re.escape(a[1]) + r" *(\||$)", sub): sub = sub.replace(a[0], "")
            self.svars[p["SubAbility"]] = sub
        def make(w):
            # ("your choice of a +1/+1 or a trample counter")
            if one_of: return [{"do": "choose", "of": [self.lays(k, n, w) for k in kinds]}]
            return [x for k in dict.fromkeys(kinds) for x in self.lays(k, Num(kinds.count(k)) if len(kinds) > 1 else n, w)]
        harm = bool(set(kinds) & BAD) or not all(k in ("P1P1", "SHIELD", "LOYALTY", "CHARGE") or k.replace(" ", "_").lower() in KEYWORDS for k in kinds) and not re.search(r"\b(YouCtrl|YouOwn)\b", p.get("ValidTgts") or p.get("Choices") or "")
        if (ch := p.take("Choices")):
            if p.get("Defined") or p.get("ValidTgts"): raise Refuse("counters", p.line)
            m, may = p.take("ChoiceAmount") or "1", p.take("ChoiceOptional"); least = p.take("MinChoiceAmount")
            f = self.filt(ch)
            fx = self.about_target(make)
            c.it, c.hole = "target", fx
            a = {"do": "aim", "f": f, **({} if harm else {"own": True}), **({"may": True} if may or least == "0" else {}), "free": True, "fx": fx}
            if m == "1": return [a]
            c.each = True
            return [{"do": "times", "n": self.num(m, c), "fx": [a]}]
        d = p.get("Defined")
        if d in ("Remembered", "RememberedLKI", "Imprinted") and "ValidTgts" not in p and c.moved in ("battlefield",):
            p.take("Defined"); return [{"do": "for_all", "f": "any", "moved": True, "fx": make("it")}]
        return self.on_thing(p, c, make, harm)
    def heir(self, p, c, s):
        """"Put its counters on target creature you control." """
        p.take("CounterNum")
        it = self.thing(s, c)
        if it not in ("self", "it") or p.get("Defined"): raise Refuse("counters", p.line)
        v = p.get("Choices"); t = None if v else self.target(p)
        if v: p.take("Choices"); may = p.take("ChoiceOptional")
        elif not t or t["max"] != 1: raise Refuse("counters", p.line)
        f = self.filt(v or t["f"])
        c.it = "many"
        return [{"do": "heir", "f": f, **({"it": True} if it == "it" else {}), **({"may": True} if (may if v else t["min"] == 0) else {}), **({"free": True} if v else {})}]
    def x_PutCounterAll(self, p, c):
        r = self.older(super().x_PutCounterAll, p, c)
        if r is not None: return r
        if "ValidTgts" in p or p.get("ValidZone") not in (None, "Battlefield"): raise Refuse("counters", p.line)
        p.take("ValidZone")
        n = self.expr(p.take("CounterNum") or "1", c)
        out = self.lays(p.take("CounterType") or "P1P1", n, "each " + self.all(self.filt(p.take("ValidCards"))))
        if (v := p.take("ValidCards2")): out += self.lays(p.take("CounterType2") or "P1P1", n, "each " + self.all(self.filt(v)))
        return out
    def x_RemoveCounter(self, p, c):
        k, n = p.take("CounterType"), p.take("CounterNum") or "1"
        up = p.take("UpTo"); e = {"do": "uncount"}
        text = self.head.get("Oracle", "")
        if k == "Any" and re.search(r"[Rr]emove up to \w+ counters", text): up = True
        if re.search(r"[Rr]emove [^.]*\bany number of\b", text): raise Refuse("effect RemoveCounter", "from any number of them")
        # (how many came off is "amount" for what follows)
        if p.take("RememberAmount") or p.take("RememberRemoved"): c.counted = True
        if k in ("Any", "All") : pass
        else: e["kind"] = self.kind(k)
        if n == "All" or k == "All": e["all"] = True
        elif n == "Any": raise Refuse("effect RemoveCounter", p.line)
        else:
            m = self.num(n, c)
            if m != 1: e["n"] = m
        if up: e["up_to"] = True
        if up and "kind" in e: raise Refuse("effect RemoveCounter", p.line)
        if (ch := p.take("Choices")):
            may = p.take("ChoiceOptional")
            if p.get("Defined") or p.get("ValidTgts"): raise Refuse("effect RemoveCounter", p.line)
            fx = [e | {"to": "it"}]; c.it, c.hole = "target", fx
            return self.none_yet(c) + [{"do": "aim", "f": self.filt(ch), "own": True, **({"may": True} if may else {}), "free": True, "fx": fx}]
        if "ValidTgts" not in p and self.thing(p.get("Defined"), c) == "self" and "kind" in e and k not in ("P1P1", "M1M1", "STUN", "SHIELD", "LOYALTY", "LORE", "FINALITY", "AGE"):
            # (its own kind)
            p.take("Defined"); self.charges(k)
            if c.counted: return [e | {"kind": self.kind(k)}]
            if e.get("all"): return [{"do": "charge", "n": "-1 * charge"}]
            m = Num(e.get("n")) if isinstance(e.get("n", 1), int) and "n" in e else Num(1) if "n" not in e else None
            if m is None: raise Refuse("effect RemoveCounter", p.line)
            return [{"do": "if", "c": f"charge >= {m.k}", "then": [{"do": "charge", "n": -m.k}]}]
        t = "ValidTgts" in p
        fx = self.on_thing(p, c, lambda w: [e | ({"to": w} if w != "self" else {})], k not in ("M1M1", "STUN"))
        return (self.none_yet(c) if t else []) + fx
    @staticmethod
    def none_yet(c):
        """(nothing to aim at, or declined: then none came off)"""
        return [{"do": "uncount", "n": 0}] if c.counted else []
    def x_MoveCounter(self, p, c):
        r = self.older(super().x_MoveCounter, p, c)
        if r is not None: return r
        k, n, src, vs, d = p.take("CounterType"), p.take("CounterNum") or "1", p.take("Source"), p.take("ValidSource"), p.take("Defined")
        e = {"do": "carry"}
        if k in ("Any", "All"): pass
        else: e["kind"] = self.kind(k)
        if n == "All" or k == "All" and n in ("Any", "All"): e["all"] = True
        elif n != "Any": e["n"] = self.num(n, c)
        two = p.get("TargetMin") == p.get("TargetMax") == "2"
        if two and not (src or vs or d or "TargetsWithSameController" in p):
            # (from one to the other)
            p.take("TargetMin"); p.take("TargetMax"); f = self.all(self.filt(p.take("ValidTgts")))
            # ("you" alone is the player)
            if f == "you": f = "permanent you"
            self.e.setdefault("needs", f"#{f} >= 2") if c.spell else None
            return [e | {"from": f, "to": f}]
        if vs:
            # (from any number of them: here from one)
            if d not in ("Targeted", "Self") or e.get("n"): raise Refuse("effect MoveCounter", p.line)
            w = self.thing(d, c)
            return [e | {"from": "each " + self.all(self.filt(vs))} | {"to": w}]
        if "TargetMin" in p and p["TargetMin"] != "1": raise Refuse("effect MoveCounter", p.line)
        if not src and d and "ValidTgts" in p and p.get("Defined"): p.take("Defined"); src, d = d, None
        w = self.thing(src, c) if src else "self"
        if "ValidTgts" in p:
            # (what the source was before the target is chosen)
            if w != "self" or d: raise Refuse("effect MoveCounter", p.line)
            return self.on_thing(p, c, lambda t: [e | {"to": t}], k == "M1M1")
        to = self.thing(d, c)
        if {w, to} != {"self", "it"}: raise Refuse("effect MoveCounter", p.line)
        return [e | ({"from": w} if w != "self" else {}) | {"to": to}]
    def x_Earthbend(self, p, c):
        n = self.num(p.take("Num") or "1", c)
        t = p.get("Defined") or p.get("ValidTgts")
        if t: raise Refuse("effect Earthbend", p.line)
        # (what follows about the land is about "it")
        c.it, c.hole = None, None
        return [{"do": "earthbend", "n": n}]
    def x_Incubate(self, p, c):
        n, times, d = self.num(p.take("Amount") or "1", c), p.take("Times") or "1", p.take("Defined")
        if d not in (None, "You") or not times.isdigit(): raise Refuse("effect Incubate", p.line)
        return [{"do": "incubate", "name": self.incubator(), "n": n}] * int(times)
    def incubator(self):
        """A token that has another side: {2}: transform it."""
        if "Phyrexian Token" not in self.lib.new and "Phyrexian Token" not in self.lib.have:
            self.lib.new["Phyrexian Token"] = {"type": "Artifact Creature — Phyrexian", "pt": [0, 0]}; self.lib.said["Phyrexian Token"] = ""
        if "Incubator" not in self.lib.new and "Incubator" not in self.lib.have:
            self.lib.new["Incubator"] = {"type": "Artifact — Incubator", "act": [{"cost": "{2}", "do": [{"do": "turn_token", "name": "Phyrexian Token"}]}], "value": 2.0}; self.lib.said["Incubator"] = "{2}: Transform this token."
        return "Incubator"
    def x_Endure(self, p, c):
        """N +1/+1 counters on it, or an N/N Spirit."""
        n = self.num(p.take("Num") or "1", c); w = self.thing(p.take("Defined"), c)
        if w not in ("self", "it"): raise Refuse("effect Endure", p.line)
        name = self.lib.token("w_x_x_spirit", sized=True)
        return [{"do": "choose", "of": [[{"do": "counters", **({"n": n} if n != 1 else {}), **({"to": w} if w != "self" else {})}], [{"do": "token_x", "name": name, "n": n}]]}]
    # ---- filters, numbers and conditions about counters
    def one_word(self, w, words, zone, stack, s):
        if zone == "battlefield" and not stack and (m := re.fullmatch(r"counters_(GE|GT|LE|LT|EQ)(\d+)_(\w+)", w)) and m[3] not in ("P1P1",) and not (m[3] == "M1M1" and w == "counters_GE1_M1M1"):
            n = int(m[2]); k = self.kind(m[3]); lo, hi = {"GE": (n, None), "GT": (n + 1, None), "LE": (None, n), "LT": (None, n - 1), "EQ": (n, n)}[m[1]]
            return " ".join(([f"mark:{k}" + (f">={lo}" if lo != 1 else "")] if lo else []) + ([f"mark:{k}<={hi}"] if hi is not None else []))
        return super().one_word(w, words, zone, stack, s)
    def expr(self, s, c=None):
        # (what is counted stands in the place of its name)
        if "$" in s and s.strip() not in self.svars: return self.count(s.strip(), c)
        return super().expr(s, c)
    def about_self(self, v):
        """"As long as it has a shield counter on it": one of the kinds that are counted apart."""
        if (m := re.fullmatch(r"(?:Card|Creature|Permanent)\.(?:Self\+)?counters_(GE|LE|EQ|GT|LT)(\d+)_(STUN|SHIELD|AGE|FINALITY)(?:\+Self)?", v)): return self.compare(Num(0, [(1, "src.mark:" + self.kind(m[3]))]), m[1] + m[2])
        return super().about_self(v)
    def known(self, v, c):
        if (m := re.fullmatch(r"Count\$Valid ([^$]+)\$CardCounters\.(P1P1|ALL)", v)): return ("plus#" if m[2] == "P1P1" else "marks#") + self.filt(m[1])
        # (kinds that the engine counts apart from the card's own)
        if (m := re.fullmatch(r"(Count|TriggeredCard(?:LKICopy)?)\$CardCounters\.(STUN|SHIELD|FINALITY|AGE)", v)) and (m[1] == "Count" or c and c.itself): return "src.mark:" + self.kind(m[2])
        if (m := re.fullmatch(r"TriggeredCard(LKICopy)?\$CardCounters\.(\w+)", v)) and m[2] not in ("P1P1", "ALL", "M1M1") and c and (c.itself or c.it == "event"):
            if c.itself: self.charges(m[2]); return "src.charge"
            return "it.mark:" + self.kind(m[2])
        if v == "Count$CardCounters.ALL" and c and c.event in ("act", "die_self", "leave_self") and self.charge and not re.search(r"P1P1|M1M1", self.text): return "src.marks"
        if v in ("Count$RememberedNumber", "Count$RememberedSize", "Remembered$Amount") and c and c.counted: return "amount"
        return super().known(v, c)
    def enters_with(self, a, l):
        kind = a[0]
        if "," in kind or " " in kind and kind.replace(" ", "_").lower() not in KEYWORDS:
            # ("EACH P1P1,Flying": one of each; without that word it would be a choice)
            if not kind.startswith("EACH ") or a[1] != "1" or len(a) > 2 and a[2] not in ("", "no Condition", "no condition"): raise Refuse("enters with counters", l)
            for k in kind[5:].split(","): self.enters_with([k.strip(), "1"], l)
            return
        if kind not in ("STUN", "SHIELD", "FINALITY", "LOYALTY") and kind.replace(" ", "_").lower() not in KEYWORDS: return super().enters_with(a, l)
        if len(a) > 2 and a[2] not in ("", "no Condition", "no condition"): raise Refuse("enters with counters", l)
        self.e.setdefault("enters", []).append([self.kind(kind), self.num(a[1], Ctx("enter_self", itself=True))])

    # ---- costs
    def cost(self, s, p=None):
        rest, a, sacs = [], {}, 0
        x = bool(re.search(r"(^|\s)X(\s|$)", s))
        def one(k, v):
            if k in a: raise Refuse("cost", s)
            a[k] = v
        for t in re.findall(r"\w+<[^>]*>|\S+", s):
            m = re.fullmatch(r"(\w+)<([^/>]*)/?([^>]*)>", t)
            w, n, f = (m[1], m[2], m[3].split("/")) if m else (t, "", [""])
            if t == "XMin1": one("some_x", True)
            elif w == "AddCounter" and f[0] == "M1M1" and n.isdigit() and f[1:2] in ([], ["CARDNAME"], ["NICKNAME"]): one("wither", int(n))
            elif w == "Mill" and n.isdigit(): one("mill", int(n))
            elif w == "Draw" and n.isdigit() and f[0] == "You": one("draw", int(n))
            elif w == "Blight" and n.isdigit(): one("blight", int(n))
            elif w == "ExileAnyGrave" and n == "1" and f[0] in ME: one("exile_self", True)
            elif w == "SubCounter" and n == "X" and f[0] == "LOYALTY": one("loyalty", 0); one("loyalty_x", True)
            elif w == "SubCounter" and n == "X" and f[0] not in ("P1P1", "M1M1") and f[1:2] in ([], ["CARDNAME"], ["NICKNAME"]): self.charges(f[0]); one("charge_x", True)
            elif w == "RemoveAnyCounter" and n.isdigit() and len(f) > 1 and f[1] not in ("CARDNAME", "NICKNAME", ""):
                one("unmark", {**({"kind": self.kind(f[0])} if f[0] != "Any" else {}), **({"n": int(n)} if n != "1" else {}), "f": self.mine_(self.filt(f[1].replace(";", ",")))})
            elif w == "RemoveAnyCounter" and n == "1" and f[0] == "Any": one("any_counter", True)
            elif w == "SubCounter" and n.isdigit() and len(f) > 1 and f[1] not in ("CARDNAME", "NICKNAME", "") and not (n == "1" and f[0] == "P1P1" and re.fullmatch(r"(Creature|Permanent)\.YouCtrl", f[1])):
                one("unmark", {"kind": self.kind(f[0]), **({"n": int(n)} if n != "1" else {}), "f": self.mine_(self.filt(f[1].replace(";", ",")))})
            elif w == "Sac" and n == "X" and f[0] not in ("CARDNAME", "NICKNAME"):
                one("sac_many", self.mine_(self.filt(f[0].replace(";", ","))))
            elif w == "SubCounter" and len(f) > 1 and f[1] in ("CARDNAME", "NICKNAME") : rest.append(f"SubCounter<{n}/{f[0]}>")
            elif w == "Sac" and f[0] not in ("CARDNAME", "NICKNAME") and n.isdigit() and (x or sacs):
                # (X and what is sacrificed, or two different sacrifices: the second is chosen as it is paid)
                q = {"sac_f": {"f": self.mine_(self.filt(f[0].replace(";", ","))), **({"n": int(n)} if n != "1" else {})}}
                if "also" in a: raise Refuse("cost", s)
                a["also"] = q; sacs += 1
            else: rest.append(t); sacs += w == "Sac" and f[0] not in ("CARDNAME", "NICKNAME")
        b = super().cost(" ".join(rest), p) if rest else {}
        if set(a) & set(b): raise Refuse("cost", s)
        # (the same cards can't pay twice)
        if "also" in a and set(b) & {"sac_f", "tap_f"}:
            words = lambda q: {y for y in q["f"].split() if y[:1].isupper()}
            u, v = words(b.get("sac_f") or b["tap_f"]), words(a["also"]["sac_f"])
            if not u or not v or u & v: raise Refuse("cost", s)
        return b | a
    @staticmethod
    def mine_(f): return " | ".join(join(x, "you") for x in f.split(" | "))
    def price(self, s):
        """The cost of something that is asked for as an effect resolves."""
        a = self.cost(s); a.pop("_self", None)
        if set(a) & {"tap", "loyalty", "loyalty_x", "charge_x", "some_x", "sac_many", "_discard_self"} or "{X}" in a.get("cost", ""): raise Refuse("cost", s)
        return a
    def granted(self, p, names, aff, e, cond):
        """"Lands you control have '{T}: Add two mana of any one color'." """
        if (s := self.svars.get(names, "")).startswith("AB$ Mana"):
            q = P(s); q.take("AB"); cost = self.cost(q.take("Cost")); s, n, only = q.take("Produced"), q.take("Amount") or "1", q.take("RestrictValid"); q.done("static AddAbility")
            if (n != "1" or only or "life" in cost) and set(cost) <= {"tap", "life"} and cost.get("tap") and n.isdigit() and s in ("Any", "W", "U", "B", "R", "G", "C") and not cond and not e:
                m = {"n": int(n), "c": "any" if s == "Any" else s, **({"same": True} if s == "Any" and n != "1" else {}), **({"life": cost["life"]} if "life" in cost else {})}
                if only: self.only(m, only)
                if m.get("abil"): raise Refuse("static AddAbility", p.line)
                self.one("lend_mana", [self.all(self.filt(aff)), m])
                if self.eq.get("land"): self.eq["helps"] = self.eq["mine"] = True; self.says("always on a land of its own")
                return
        return super().granted(p, names, aff, e, cond)
    def wants(self, p, t, low, fx):
        if fx and fx[0].get("do") == "carry" and fx[0].get("from") == fx[0].get("to"): return f"#{fx[0]['to']} >= 2"
        return super().wants(p, t, low, fx)
    def feeds(self, cost, fx):
        # (its target would be chosen after the price is paid, with one more card there)
        if set(cost) & {"mill", "also"}:
            s = json.dumps(fx)
            if re.search(r'"do": "(recover|raise|raise_tapped|recall|regrow|revive|cast_freely|exile_from_graveyard)"|"from": "[^"]*graveyard', s) and not re.search(r'"card": "self"|"regrow_self"', s): raise Refuse("a target that the cost supplies", s[:80])
        return super().feeds(cost, fx)
    def ability(self, p):
        if "AB" not in p: return super().ability(p)
        if re.search(r"\bDraw<", p.get("Cost") or ""): raise Refuse("cost", p["Cost"])
        ever, newly = p.take("Exhaust"), p.take("PowerUp"); k = len(self.acts)
        super().ability(p)
        if ever or newly:
            if len(self.acts) != k + 1: raise Refuse("ability", "Exhaust$")
            self.acts[k]["ever"] = True
            if newly: self.acts[k]["newly"] = True
    def unless(self, fx, cost, payer, switched, c):
        try: return super().unless(fx, cost, payer, switched, c)
        except Refuse as x:
            if x.what != "unless cost": raise
        a = self.price(cost)
        # (mana alone: the older parts know who can pay when)
        if set(a) <= {"cost"} or not fx: raise Refuse("unless cost", cost)
        if switched:
            if payer != "You": raise Refuse("unless cost", f"{payer} {cost}")
            return [{"do": "pays", "price": a, "fx": fx, **({"keep": True} if "sac_f" in a and re.search(r'"(to|c|n)": "(it|its)\b', json.dumps(fx)) else {})}]
        w = "you" if payer == "You" else self.players(payer, c)
        if w not in ("you", "that_player", "its_controller", "opps", "players"): raise Refuse("unless cost", f"{payer} {cost}")
        return [{"do": "unless", "price": a, **({"who": w} if w != "that_player" else {}), "fx": fx}]
    # ("you may sacrifice a creature. When you do, ...", where the older parts don't know the price)
    def trigger(self, p, granted=False):
        run = self.svars.get(p.get("Execute") or "", ""); m = re.search(r"\bCost\$ ([^|]+)", run)
        if not m or not run.startswith("AB$"): return super().trigger(p, granted)
        keep = copy.deepcopy((self.e, self.trigs, self.play, self.svars, self.charge)); line = p.line
        try: return super().trigger(p, granted)
        except Refuse as x:
            if not x.what.startswith(("trigger cost", "cost")): raise
        self.e.clear(); self.e.update(keep[0]); self.trigs[:], self.play[:], self.svars, self.charge = keep[1], keep[2], keep[3], keep[4]
        n = p["Execute"]
        self.svars[n + "^"] = re.sub(r"\| *Cost\$ [^|]+", "", "DB$" + run[3:]).strip()
        self.svars[n + "'"] = f"DB$ Priced | Price$ {m[1].strip()} | Then$ {n}^"
        return super().trigger(P(re.sub(r"Execute\$ \w+", f"Execute$ {n}'", line)), granted)
    def x_Priced(self, p, c):
        t, then, by = p.take("Price"), p.take("Then"), None
        # (as much life as a number says)
        if (m := re.search(r"PayLife<(\w+)>", t)) and not m[1].isdigit():
            if self.svars.get(m[1], "Count$xPaid") == "Count$xPaid": raise Refuse("cost PayLife", t)
            by = self.num(m[1], c); t = t.replace(m[0], "")
        a = self.price(t) if t.strip() else {}
        if by is not None: a["life_by"] = by
        if "sac_f" in a and "n" not in a["sac_f"]: c.it = "sacrificed"
        elif "sac_f" in a: c.paid, self.asks_paid = "left", False
        fx = self.run(then, c)
        self.feeds(a, fx)
        if not fx: raise Refuse("trigger cost", p.line)
        # (the same number later on is the life that was paid, whatever "it" is by then)
        if isinstance(by, str): fx = json.loads(json.dumps(fx).replace(json.dumps(by), '"amount"'))
        return [{"do": "pays", "price": a, "fx": fx}]
    def spell(self, p):
        """Additional costs that aren't one creature sacrificed or cards discarded."""
        r = p.get("Cost")
        if not r or self.permanent: return super().spell(p)
        a = self.cost(r); a.pop("_self", None); mana = a.pop("cost", "")
        if set(a) <= {"sac_f", "discard"} and "n" not in a.get("sac_f", {}) and not a.get("sac_exile") and not a.get("sac_bounce"): return super().spell(p)
        if mana != payable(braces(self.head.get("ManaCost", ""))): raise Refuse("cost of a spell", r)
        if "sac_many" in a or not a or set(a) & {"tap", "sac", "loyalty", "loyalty_x", "charge_x", "charge", "plus", "minus", "some_x", "exile_self", "draw", "energy", "wither"}: raise Refuse("cost of a spell", r)
        if "also" in a and len(a) == 1: a = a["also"]
        if self.kicked or self.over or "other" in self.e or "flashback" in self.e: raise Refuse("cost of a spell", r)
        self.e["price"] = a
        q = P(re.sub(r"\| *Cost\$ [^|]+", "", p.line)); super().spell(q)
        self.feeds(a, self.e.get("spell", []))
        if "Sacrificed$" in self.text: raise Refuse("cost of a spell", r)
        p.used |= set(p)

    # ---- mana
    def as_enters(self, a, l):
        q = P(self.svars[a[1]])
        if len(a) == 2 and q.get("DB") == "ChooseColor" and self.permanent and not q.get("SubAbility") and re.search(r"Produced\$ (Combo )?Chosen", self.text):
            q.take("DB"); q.need("Defined", "You"); not_ = q.take("Exclude"); q.done("ChooseColor")
            self.one("hue", "".join(COLORS[x.strip().lower()] for x in not_.split(",")) if not_ else "")
            self.color_chosen = True
            return
        return super().as_enters(a, l)
    def mana(self, p, cost, a, may_self):
        keep = copy.deepcopy((self.manas, self.acts, self.e, self.play, dict(p), cost, a, self.trigs)); used = set(p.used); charge = self.charge
        try:
            super().mana(p, cost, a, may_self)
            if self.manas != keep[0] and self.mixed(): raise Refuse("mana ability", "one of several is a sacrifice")
            return
        except Refuse as x: first = x
        self.manas[:], self.acts[:], self.play[:], self.trigs[:] = keep[0], keep[1], keep[3], keep[7]
        self.e.clear(); self.e.update(keep[2]); p.clear(); p.update(keep[4]); p.used = used; self.charge = charge
        cost.clear(); cost.update(keep[5]); a.clear(); a.update(keep[6])
        p.take("AB")
        s, amount = p.take("Produced"), p.take("Amount") or "1"
        only, sub, spent = p.take("RestrictValid"), p.take("SubAbility"), p.take("TriggersWhenSpent")
        haste, on, sure = p.take("AddsKeywords"), p.take("AddsKeywordsValid"), p.take("AddsNoCounter")
        p.done("mana ability")
        if s in ("Special",) or s.startswith("Special"): raise Refuse("mana ability", f"Produced$ {s}")
        if haste and haste != "Haste": raise Refuse("mana ability", p.line)
        cost.pop("_self", None)
        self.free_x(cost.get("cost", ""), p.line)
        if spent or haste or sure or "tap" in cost and not set(cost) & {"sac_f", "discard", "pitch", "unmark", "plus", "gy_exile", "tap_f", "wither", "blight", "charge_x"} and "{X}" not in cost.get("cost", ""):
            if a.get("once") and "tap" in cost: a.pop("once")
            return self.tapped(p, cost, a, s, amount, only, sub, spent, haste, on, sure)
        # what isn't {T}: an ability whose mana stays in the pool for the phase
        if only or a.get("sorcery"): raise Refuse("mana ability", p.line)
        c = Ctx("act", itself=False)
        if "sac_f" in cost and "n" not in cost["sac_f"]: c.it = "sacrificed"
        fx = self.pool(s, amount, c, p)
        if sub: fx = fx + self.run(sub, c)
        self.acts.append(cost | a | {"do": fx})
        if may_self: self.itself_too(cost, a, fx, may_self)
    def mixed(self):
        """The engine has one source for a permanent: what is a sacrifice for one ability would be one for all, and the same for what using it does."""
        return len(self.manas) > 1 and (len({bool(m.get("sac")) for m in self.manas}) > 1 or any(len({m.get(k, 0) for m in self.manas}) > 1 for k in ("charge", "gain", "mill")))
    def pool(self, s, amount, c, p):
        n = self.num(amount, c)
        if s in ("Any", "Combo Any", "Combo ColorIdentity"): return [{"do": "add_any", "n": n}] if n == 1 or s != "Any" else [{"do": "add_of", "n": n, "of": "any", "same": True}]
        if s.startswith("Combo ") and all(x in "WUBRGC" for x in s[6:].split()): return [{"do": "add_of", "n": n, "of": "".join(s[6:].split())}]
        w = s.split()
        if not w or any(x not in "WUBRGC" for x in w) or n != 1 and len(set(w)) > 1: raise Refuse("mana", s)
        return [{"do": "add_mana", "n": w.count(x) if w.count(x) > 1 and n == 1 else n if w.count(x) == 1 else self.no("mana", s), "c": x} for x in dict.fromkeys(w)]
    def tapped(self, p, cost, a, s, amount, only, sub, spent, haste, on, sure):
        """A mana ability with {T}, with all that using it does."""
        m, n = {}, self.num(amount, Ctx("mana", itself=True))
        unlike = False
        if s in ("Any", "Combo Any", "Combo ColorIdentity"): m["c"] = "any"
        elif s == "Combo AnyDifferent": raise Refuse("mana ability", f"Produced$ {s}")
        elif s == "Chosen": m["c"] = "H"
        elif s == "Combo Chosen": raise Refuse("mana ability", f"Produced$ {s}")
        elif s.startswith("Combo ") and all(x in "WUBRGC" for x in s[6:].split()): m["c"] = "".join(s[6:].split())
        elif s and all(x in "WUBRGC" for x in s.split()):
            w = s.split()
            if len(set(w)) == 1: m["c"] = w[0]; n = n * len(w) if isinstance(n, int) else n if len(w) == 1 else self.no("mana ability", p.line)
            elif n != 1 or len(set(w)) != len(w): raise Refuse("mana ability", p.line)
            else: m["c"] = "".join(w); n = len(w); m["each"] = True
        else: raise Refuse("mana ability", f"Produced$ {s}")
        if m["c"] == "H" and "hue" not in self.e: raise Refuse("mana of a chosen colour", p.line)
        if s == "Any" and n != 1: m["same"] = True
        if isinstance(n, int): m["n"] = n
        else: m["n"] = 1; m["count"] = n
        cost.pop("tap", None)
        if cost.pop("sac", False): m["sac"] = True
        life = cost.pop("life", 0)
        if (x := cost.pop("cost", None)):
            if x == "{1}" or re.fullmatch(r"\{\w/\w\}", x): m["filter"] = x
            elif re.fullmatch(r"\{\d\}", x): m["toll"] = int(x[1])
            else: raise Refuse("mana ability that costs mana", x)
        if (x := cost.pop("mill", None)): m["mill"] = x
        # (the last counter goes, and so does the permanent: the script says it as an effect)
        left = cost.pop("charge", None)
        if cost: raise Refuse("mana ability", p.line)
        while sub:
            q = P(self.svars[sub]); api = q.take("DB"); sub = q.take("SubAbility")
            if api == "DealDamage" and q.take("Defined") == "You": life += int(q.take("NumDmg"))
            elif api == "LoseLife" and q.take("Defined") in (None, "You"): life += int(q.take("LifeAmount"))
            elif api == "GainLife":
                k = {None: "gain", "You": "gain", "Player.Opponent": "gift", "Opponent": "gift"}.get(q.take("Defined"))
                if not k or k in m or not q.get("LifeAmount", "").isdigit(): raise Refuse("mana ability with an effect", q.line)
                m[k] = int(q.take("LifeAmount"))
            elif api == "PutCounter" and left is None and "charge" not in m:
                q.need("Defined", "Self"); k, x = q.take("CounterType"), q.take("CounterNum") or "1"
                if k in ("P1P1", "M1M1", "STUN", None) or not x.isdigit(): raise Refuse("mana ability with an effect", q.line)
                self.charges(k); m["charge"] = int(x)
            elif api == "Sacrifice" and left == 1:
                q.need("SacValid", "Self"); q.need("Defined", "Self", "You")
                if not re.fullmatch(r"Card\.Self\+counters_EQ0_%s" % self.charge, q.take("ConditionPresent") or ""): raise Refuse("mana ability with an effect", q.line)
                m["charge"] = -1; left = None
            else: raise Refuse("mana ability with an effect", q.line)
            q.done("mana ability with an effect")
        if left is not None:
            if left != 1 or m.get("sac"): raise Refuse("mana ability that uses counters", p.line)
            m["wears"] = True
        if life: m["life"] = life
        if only: self.only(m, only)
        if haste: m["haste"] = self.filt((on or "Spell.Creature").replace("Spell.", ""), stack=True)
        if sure:
            if sure != "!Permanent": raise Refuse("mana ability", p.line)
            m["sure"] = True; m["sure_f"] = "instant | sorcery"
        if (cond := a.pop("if", None)): m["if"] = cond
        if a: raise Refuse("mana ability", p.line)
        if spent:
            if self.manas or len([l for l in self.a if l.startswith("AB$ Mana")]) > 1: raise Refuse("mana ability: TriggersWhenSpent$", spent)
            q = P(self.svars[spent]); q.need("Mode", "SpellCast"); q.need("ValidActivatingPlayer", "You"); f = self.filt(q.take("ValidCard") or "Card", stack=True); run = q.take("Execute"); q.done("mana ability")
            fx = self.run(run, Ctx("cast"))
            if "'it" in str(fx): raise Refuse("mana ability: TriggersWhenSpent$", spent)
            self.trigs.append({"on": "mana_spent", **({"f": f} if f != "any" else {}), "do": fx})
        m = {"n": m.pop("n"), "c": m.pop("c")} | m
        self.manas.append(m)
        if self.mixed(): raise Refuse("mana ability", "one of several does something")
    def only(self, m, s):
        if s == "CantCastNonArtifactSpells": m["only"] = "artifact"; m["any_abil"] = True; return
        # (abilities, whatever they are of; no spell has this mana value)
        if s == "Activated": m["only"] = "mv<=-1"; m["any_abil"] = True; return
        return super().only(m, s)
    def x_Mana(self, p, c):
        r = self.older(super().x_Mana, p, c)
        if r is not None: return r
        p.need("Defined", "You")
        s, n, stays = p.take("Produced"), p.take("Amount") or "1", p.take("PersistentMana") == "True"
        if s and all(x in "WUBRGC" for x in s.split()) and stays:
            n = self.num(n, c); w = s.split()
            if n != 1 and len(set(w)) > 1: raise Refuse("mana", p.line)
            return [{"do": "add_of", "n": w.count(x) if n == 1 else n if len(w) == 1 else self.no("mana", s), "of": x, "stays": True} for x in dict.fromkeys(w)]
        if p.get("RestrictValid") == "Spell": raise Refuse("Mana: RestrictValid$", p.line)
        fx = self.pool(s or "", n, c, p)
        if stays:
            for k, x in enumerate(fx):
                if x["do"] == "add_any": x = fx[k] = {"do": "add_of", **({"n": x["n"]} if x["n"] != 1 else {"n": 1}), "of": "any"}
                if x["do"] != "add_of": raise Refuse("Mana: PersistentMana$", p.line)
                x["stays"] = True
        return fx

    def x_Counter(self, p, c):
        # (that is where a countered spell goes)
        if p.get("Destination") == "Graveyard": p.pop("Destination")
        return super().x_Counter(p, c)
    # ---- statics and keywords
    def s_Continuous(self, p):
        """"-1/-1 for each slime counter on them": what the creature has, not the source."""
        v = [k for k in ("AddPower", "AddToughness") if re.search(r"^[+-]?Affected\w+$", p.get(k) or "")]
        if not v: return super().s_Continuous(p)
        m = [re.fullmatch(r"Count\$CardCounters\.(\w+)", self.svars.get(p[k].lstrip("+-"), "")) for k in v]
        if not any(m): return super().s_Continuous(p)
        if not all(m) or len({x[1] for x in m}) > 1: raise Refuse("number AffectedX", p.line)
        n = len(self.stats)
        for k in v: p[k] = "-1" if p[k][0] == "-" else "1"
        super().s_Continuous(p)
        if len(self.stats) != n + 1: raise Refuse("number AffectedX", p.line)
        self.stats[n]["by_mark"] = self.kind(m[0][1])
    def s_ReduceCost(self, p):
        if p.get("Type") != "Ability": return super().s_ReduceCost(p)
        p.take("Type"); f, n = p.take("ValidCard"), p.take("Amount") or "1"
        if p.take("MinMana") != "1" or not n.isdigit(): raise Refuse("static ReduceCost", p.line)
        p.need("AffectedZone", "Battlefield"); p.need("Activator", "You")
        p.done("static ReduceCost")
        self.one("thrift", {"f": self.all(self.filt(f)), **({"n": int(n)} if n != "1" else {})})
        self.says("mana that a mana ability of theirs costs stays as it is")
    def k_Evoke(self, a, l):
        m = re.fullmatch(r"ExileFromHand<1/([^/>]+)(/[^>]*)?>", a[0])
        if not m: return super().k_Evoke(a, l)
        f = self.filt(m[1].replace("+Other", "").replace(".Other", ""), "hand")
        self.way("evoke", "{0}", l); self.e["other"]["exile"] = {"f": f, "n": 1}
        self.trigs.append({"on": "enter_self", "if": "x >= 1", "do": [{"do": "remove", "how": "sacrifice", "to": "self"}]})
        self.evoked = True
    def k_AlternateAdditionalCost(self, a, l):
        """"Sacrifice a creature or pay {3}{B}": the mana as a kicker, or else the price."""
        if len(a) != 2 or "X" in self.head.get("ManaCost", "") or self.kicked: raise Refuse("keyword AlternateAdditionalCost", l)
        x, y = self.cost(a[0]), self.cost(a[1])
        if set(y) != {"cost"} or "cost" in x or "{X}" in y["cost"]: raise Refuse("keyword AlternateAdditionalCost", l)
        x.pop("_self", None)
        if set(x) - {"sac_f", "discard", "pitch", "tap_f", "gy_exile", "life", "unmark", "blight"}: raise Refuse("keyword AlternateAdditionalCost", l)
        self.e["price"] = x; self.e["or_kick"] = True; self.one("kicker", y["cost"]); self.kicked = True
    def mummy(self, a, big):
        c = self.cost(a[0])
        if set(c) - {"cost", "discard"} or "{X}" in c.get("cost", ""): raise Refuse("cost of a keyword", a[0])
        self.acts.append(c | {"zone": "graveyard", "exile_self": True, "sorcery": True, "do": [{"do": "mummy", **({"big": True} if big else {})}]})
        self.e["note"] = "the token has the card's mana value, not 0"
    def k_Eternalize(self, a, l): self.mummy(a, True)
    def k_Embalm(self, a, l): self.mummy(a, False)
    def k_Modular(self, a, l):
        self.one("counters", int(a[0]) if a[0].isdigit() else self.no("keyword Modular", l))
        self.trigs.append({"on": "die_self" if self.is_("Creature") else "grave_self", "if": "src.counters >= 1", "do": [{"do": "heir", "f": "creature artifact", "plus": True, "may": True}]})
    def k_Devour(self, a, l):
        if len(a) > 1 and a[1] not in ("Food", "Artifact") or not a[0].isdigit(): raise Refuse("keyword Devour", l)
        f = self.mine_(self.filt(a[1])) if len(a) > 1 else "creature you"
        if re.search(r"Devoured", self.text): raise Refuse("keyword Devour", "what it devoured")
        self.one("devour", {"f": f, "n": int(a[0])})
    def k_Mentor(self, a, l): self.trigs.append({"on": "attack_self", "do": [{"do": "aim", "f": "creature attacking power<={-1~+~src.power}", "own": True, "fx": [{"do": "counters", "to": "it"}]}]})
    def k_Training(self, a, l): self.trigs.append({"on": "attack_self", "if": "#creature attacking other you power>={1~+~src.power} >= 1", "do": [{"do": "counters"}]})
    def k_Sunburst(self, a, l):
        if self.is_("Creature"): self.one("counters", "converge")
        else: self.charges("CHARGE"); self.one("charges", "converge")
        self.says("pays without an eye for the number of colours")
