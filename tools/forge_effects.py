"""What the abilities of Forge's card scripts do, in our format: one method for each of its effects (`x_Draw`, `x_Destroy`...).

Each returns a list of effects and takes every parameter it understands from `p`; what it doesn't understand is refused by its caller (see
tools/from_forge.py). `c` says what "it" and "that player" are at this point.
"""
import json, re

from from_forge import P, Num, Refuse, Card, KEYWORDS, TYPES, payable, braces, join, COLORS

ANY = {"Any", "Creature,Player,Planeswalker", "Creature,Planeswalker,Player", "Player,Creature,Planeswalker", "Creature,Planeswalker,Battle,Player"}
# memory within one ability: nothing by itself; whoever reads it has to be understood
BOOKS = {"RememberChanged", "RememberTargets", "RememberObjects", "RememberTokens", "RememberDrawn", "RememberDiscarded", "RememberDestroyed", "RememberSacrificed", "RememberMilled",
         "RememberDamaged", "RememberTapped", "RememberCounteredCMC", "ClearRemembered", "ClearImprinted", "ClearChosenCard", "ClearNamedCard", "ClearTriggered", "ClearChosenPlayer", "ForgetOtherRemembered", "ForgetOtherTargets", "Imprint", "ImprintTokens",
         "RememberLKI", "RememberOriginalTokens", "RememberFound", "RememberSearched", "RememberControlled", "RememberPumped", "ForgetChanged"}


# what an effect's memory is about, where that is the one thing the engine calls "it" afterwards
MEMORY = {"ChangeZone": {"RememberChanged", "RememberTargets", "RememberLKI"}, "Destroy": {"RememberDestroyed", "RememberTargets", "RememberLKI"}, "Pump": {"RememberTargets", "RememberObjects", "RememberPumped"},
          "Token": {"RememberTokens"}, "PutCounter": {"RememberTargets"}, "GainControl": {"RememberTargets", "RememberControlled"}, "TargetOnly": {"RememberTargets"}, "Tap": {"RememberTapped", "RememberTargets"},
          "Untap": {"RememberTargets"}, "DealDamage": {"RememberTargets"}, "Animate": {"RememberTargets"}, "Dig": {"RememberChanged"}}


def join_other(f): return f + ("+" if "." in f else ".") + "Other"


class Effects:
    watching = False
    # (a chain ends before this part: tools/forge_sets.py)
    stop = None
    def apart_from(self, sub, c): return None
    def own_target(self, sub, c): return False
    def moves(self, api, books, p, sub, c): return None
    # ---- chains
    def rest_text(self, name, seen=None):
        """Every script line that an SVar leads to."""
        seen = seen if seen is not None else set()
        if name in seen or name not in self.svars: return ""
        seen.add(name)
        s = self.svars[name]
        return s + "".join("\n" + self.rest_text(w, seen) for w in re.findall(r"\w+", s) if w in self.svars and w not in seen)
    def run(self, name, c):
        """The effects of an SVar that is an ability."""
        if name not in self.svars: raise Refuse("script", f"no SVar {name}")
        return self.chain(P(self.svars[name]), c)
    def chain(self, p, c):
        api = p.take("DB") or p.take("AB") or p.take("SP") or p.take("ST")
        if not api: raise Refuse("script", p.line)
        sub = p.take("SubAbility")
        if sub and sub == self.stop: sub = None
        self.about = c
        books = {k for k in p if k in BOOKS and not k.startswith("Clear")}
        for k in list(p):
            if k in BOOKS: p.take(k)
        special = self.known_chain(api, p, sub, c)
        if special is not None: return special
        fn = getattr(self, "x_" + api, None)
        if api == "ChangeZone" and p.get("Origin") == "Library": self.others_choice(p, c)
        if not fn: raise Refuse("effect " + api, p.line)
        cond = self.conds(p, "Condition", c)
        # ("defending player may draw a card": whoever may does)
        who = p.take("OptionalDecider")
        may = p.take("Optional") == "True" or who == "You" or who == "True" and p.get("Defined", "You") == "You"
        # (looking at the cards, or milling them, isn't optional; the engine's effects take nothing where nothing fits)
        if api in ("Dig", "Play"): may = False
        cost, payer, switched = p.take("UnlessCost") if api != "Counter" else None, p.take("UnlessPayer") if api != "Counter" else None, p.take("UnlessSwitched")
        inner = p.take("Cost") if "DB" in p.used and p.get("DB") else None
        if inner: raise Refuse("cost", p.line)
        c.hole, self.next_, self.skip, c.each = None, sub, False, False
        fx = fn(p, c)
        self.about = c
        # (what the card that returns is besides itself: whoever makes the effect has to have said it)
        if self.also: raise Refuse("StaticEffect", self.svars.get(self.also, self.also))
        if self.skip: sub = self.skip if isinstance(self.skip, str) else None
        # which cards did it move? (only src/sets.rs keeps them: tools/forge_sets.py)
        to = self.moves(api, books, p, sub, c) if sub and fx else None
        # "if you do": did anything move?
        hole_ = c.hole if fx and c.hole is not None else None
        if to: pass
        elif sub and books & {"RememberChanged", "RememberSacrificed", "RememberDiscarded", "RememberDestroyed", "RememberTapped", "RememberMilled"} and api in ("ChangeZone", "Sacrifice", "Discard", "Destroy", "SacrificeAll", "DestroyAll", "ChangeZoneAll", "Mill") and self.asks_whether(sub) and fx:
            c.watched = True
            # (what follows about the target happens inside: so does the watching)
            if hole_ is not None: hole_[:] = [{"do": "watch", "fx": list(hole_)}]
            else: self.watching = True
        # what later parts call "Remembered": the target, or the one token or card this was about
        if books and api != "Cleanup": c.mem = "target" if (c.it == "target" and not c.each or c.it == "it") and books & MEMORY.get(api, set()) else None
        p.done(api)
        hole = c.hole
        if cost: fx = self.unless(fx, cost, payer or "", bool(switched), c)
        if cost and hole is not None: hole = None
        if may: fx = [{"do": "may", "fx": fx}]
        # (outside of "you may": who declines moves nothing)
        if self.watching: fx, self.watching = [{"do": "watch", "fx": fx}], False
        # ("two counters on it if ..., then it deals damage": the condition is for this part only, what follows about the target happens anyway;
        # so the target is chosen, and the part of it that has the condition stands inside)
        if cond and sub and hole and self.with_or_without(sub): hole[:] = [{"do": "if", "c": cond, "then": list(hole)}]
        # ("if target player has exactly 10 life": the player is chosen, and then looked at)
        elif cond and "that{" in cond and hole and "Targeted" in self.svars.get(p.get("ConditionCheckSVar"), ""): hole[:] = [{"do": "if", "c": cond, "then": list(hole)}]
        elif cond: fx = [{"do": "if", "c": cond, "then": fx}]
        # (around "you may" and conditions: where nothing happened, nothing has moved)
        if to: fx = self.track(to, fx, hole, sub, c, p)
        if api == "Cleanup" and "ClearRemembered" in p: c.moved = None
        if sub:
            # (what is said about the card that was destroyed or moved happens only if one was)
            rest = re.sub(r"ConditionDefined\$ Remembered|(Clear|Forget)\w+\$ \w+", "", self.rest_text(sub))
            if not to and c.mem == "target" and books & {"RememberDestroyed", "RememberChanged"} and api in ("Destroy", "ChangeZone") and re.search(r"\bRemembered(LKI|Controller|Owner|Card)?\b", rest) and not re.search(r"\b(Targeted|ParentTarget)\w*", rest) and hole is not None:
                if not self.all_about(sub, r"\bRemembered"): raise Refuse("a later part about the target", p.line)
                if hole[-1:] and hole[-1]["do"] != "watch": hole[:] = [{"do": "watch", "fx": list(hole)}]
                hole.append({"do": "if", "c": "did", "then": self.run(sub, c)})
                return fx
            uses = re.search(r"Targeted|ParentTarget", self.rest_text(sub))
            if uses and hole is None and c.it != "target" and c.that != "target" and not self.own_target(sub, c): raise Refuse("a later part about the target", p.line)
            if uses and cost: raise Refuse("a later part about the target", p.line)
            # ("you may discard a card. When you do, target ...": what has a target of its own isn't part of what may be declined)
            if uses and may and hole is None and not (c.it != "target" and c.that != "target" and self.own_target(sub, c)):
                fx[0]["fx"] += self.run(sub, c)
                return fx
            if uses and hole is not None and c.each and (cut := self.apart_from(sub, c)):
                # (what isn't about the targets any more happens once, whoever was chosen)
                was, self.stop = self.stop, cut
                try: hole += self.run(sub, c)
                finally: self.stop = was
                c.it = None if c.it == "target" else c.it; c.that = c.was if c.that == "target" else c.that; c.each = False
                fx = fx + self.run(cut, c)
            elif uses and hole is not None:
                # (several targets: what follows happens for each of them, so all of it must be about them)
                if c.each and not self.all_about(sub): raise Refuse("a later part about the targets", p.line)
                hole += self.run(sub, c)
            else:
                if hole is not None: c.it = None if c.it == "target" else c.it; c.that = c.was if c.that == "target" else c.that
                fx = fx + self.run(sub, c)
        return fx
    def with_or_without(self, name):
        """Is a later part about the target that this one has chosen?"""
        return bool(re.search(r"\b(Targeted|ParentTarget)", self.rest_text(name)))
    def asks_whether(self, name):
        t = self.rest_text(name)
        return bool(re.search(r"ConditionDefined\$ Remembered", t) and re.search(r"ConditionPresent\$ Card(\s|$|\|)", t)) or "Remembered$Amount" in t + "".join(self.svars.get(w, "") for w in re.findall(r"\$ (\w+)", t))
    def all_about(self, name, of=r"\b(Targeted|ParentTarget)\w*"):
        """Is every part from here on about the target?"""
        while name:
            q = P(self.svars[name])
            if q.get("DB") != "Cleanup" and not re.search(of, re.split(r"\|\s*SubAbility\$", q.line)[0]): return False
            name = q.get("SubAbility")
        return True
    def others_choice(self, p, c):
        """"Its controller may search": they do (nobody has anything against a land)."""
        try: w = self.players(p.get("DefinedPlayer") or p.get("Defined"), c)
        except Refuse: return
        if w != "you": p.pop("Optional", None); p.pop("OptionalDecider", None)
    def unless(self, fx, cost, payer, switched, c):
        # (who pays is, or has, the target: it is chosen first)
        if payer in ("Targeted", "TargetedPlayer", "TargetedController") and not switched and len(fx) == 1:
            x = fx[0]
            if x["do"] == "remove" and set(x) == {"do", "how", "to"} and c.it == "target" and not re.match(r"it$|self$|each |defending ", x["to"]): x = {"do": "aim", "f": x["to"], "fx": [dict(x, to="it")]}
            if x["do"] in ("aim", "aim_trick", "target_player"): return [{**x, "fx": self.unless(x["fx"], cost, payer, switched, c)}]
        a = self.cost(cost)
        if set(a) != {"cost"}: raise Refuse("unless cost", cost)
        if switched and payer == "You" and "{X}" not in a["cost"]: return [{"do": "may_pay", "cost": a["cost"], "fx": fx}]
        if not switched and payer == "You" and "{X}" not in a["cost"] and fx == [{"do": "remove", "how": "sacrifice", "to": "self"}]: return [{"do": "keep_for", "cost": a["cost"]}]
        if not switched and payer in ("TargetedController", "TriggeredCardController", "TriggeredActivator", "TargetedPlayer") and c.it: return [{"do": "unless_pays", "cost": a["cost"], "fx": fx}]
        if not switched and payer in ("TriggeredActivator", "TriggeredPlayer") and c.that == "event": return [{"do": "unless_pays", "cost": a["cost"], "fx": fx}]
        raise Refuse("unless cost", f"{payer} {cost}")

    # chains that are one thing in our format
    def known_chain(self, api, p, sub, c):
        s = self.svars.get(sub or "", "")
        if api == "ChangeZone" and p.get("Origin") == "Battlefield" and p.get("Destination") == "Exile" and "Origin$ Exile" in s and "Destination$ Battlefield" in s and "Duration" not in p:
            return self.flicker(p, P(s), c)
        if api == "ChangeZone" and p.get("Origin") == "Battlefield" and p.get("Destination") == "Exile" and "DB$ DelayedTrigger" in s and "Duration" not in p: return self.flicker_later(p, P(s), c)
        if api in ("Pump", "TargetOnly") and "ValidTgts" in p and re.match(r"DB\$ (Fight|DealDamage)", s) and "NumAtt" in p or api == "TargetOnly" and re.match(r"DB\$ (Fight|DealDamage)", s):
            r = self.duel(p, P(s), c)
            if r is not None: return r
        if api in ("DestroyAll", "ChangeZoneAll") and "Remembered$Amount" in self.rest_text(sub or "", set()) + "".join(self.svars.get(w, "") for w in re.findall(r"\$ (\w+)", self.rest_text(sub or ""))) and ("RememberDestroyed" in p or "RememberChanged" in p): return self.tally(p, sub, api, c)
        if api == "GainControl" and p.get("LoseControl") == "EOT": return self.borrow(p, sub, c)
        if api == "LoseLife" and re.match(r"DB\$ GainLife", s) and "LifeAmount$ AFLifeLost" in s and p.get("Defined") in ("Opponent", "Player.Opponent"):
            q = P(s); q.take("DB"); q.take("LifeAmount"); q.need("Defined", "You"); nxt = q.take("SubAbility"); q.done("GainLife")
            p.take("Defined"); n = self.num(p.take("LifeAmount"), c); p.done("LoseLife")
            return [{"do": "drain", "n": n}] + self.after(nxt, c)
        if api == "Dig" and p.get("DestinationZone") == "Exile" and p.get("ChangeNum") == "All": return self.impulse(p, P(s), c)
        if api == "ChangeZone" and p.get("Origin") == "Library" and p.get("Destination") == "Library" and p.get("ChangeNum") == "2" and "IsRemembered" in s: return self.cultivate(p, P(s), c)
        if api == "Discard" and p.get("RememberDiscarded") == "True" and re.search(r"DB\$ Draw", s) and p.get("Optional") == "True": return self.rummage(p, P(s), c)
        if api == "Tap" and "CounterType$ STUN" in s and "Targeted" in s: return self.stun(p, P(s), c)
        if api == "Mana" and re.search(r"DB\$ DealDamage", s) and self.permanent: return None
        return None
    def tidy(self, name):
        """What follows must be bookkeeping only."""
        while name:
            q = P(self.svars[name])
            if q.take("DB") != "Cleanup": raise Refuse("effect after", self.svars[name])
            name = q.take("SubAbility")
            for k in list(q):
                if k in BOOKS: q.take(k)
            q.done("Cleanup")
    def after(self, name, c):
        """The rest of a chain after one of the known ones."""
        if not name: return []
        if re.search(r"Remembered|Imprinted|Targeted|ParentTarget", re.sub(r"(Clear|Forget)\w+", "", self.rest_text(name))): raise Refuse("effect after", self.svars[name])
        return self.run(name, c)
    def flicker(self, p, q, c):
        for k in ("Origin", "Destination"): p.take(k); q.take(k)
        q.take("DB"); d = q.take("Defined")
        p.take("RememberLKI")
        if d not in ("Remembered", "Targeted", "RememberedLKI", "ParentTarget", "DelayTriggerRememberedLKI"): raise Refuse("flicker", q.line)
        gain = q.take("GainControl")
        t = self.target(p)
        if t and not all("YouCtrl" in x for x in t["f"].split(",")): raise Refuse("flicker", p.line)
        nxt = q.take("SubAbility")
        for k in list(q):
            if k in BOOKS: q.take(k)
        cond = self.conds(p, "Condition", c)
        may = p.take("Optional") == "True" or p.take("OptionalDecider") == "You"
        own = p.take("Defined")
        p.done("ChangeZone"); q.done("ChangeZone")
        if own == "Self" and not t and not gain: fx = [{"do": "blink"}]
        elif t and not own:
            if t["max"] is None: raise Refuse("targets", p.line)
            fx = [{"do": "flicker", "f": self.filt(t["f"]), "n": t["max"]}]
            if t["max"] == 1: del fx[0]["n"]
            if t["min"] == 0: fx[0]["may"] = True
            elif t["max"] > 1: fx[0]["exact"] = True
            if gain: fx[0]["under_you"] = True
        else: raise Refuse("flicker", p.line)
        if may: fx = [{"do": "may", "fx": fx}] if "f" not in fx[0] else [fx[0] | {"may": True}]
        if cond: fx = [{"do": "if", "c": cond, "then": fx}]
        return fx + self.after(nxt, c)
    def flicker_later(self, p, q, c):
        """Exiled now, back at the beginning of the next end step."""
        q.take("DB"); q.need("Mode", "Phase"); q.need("Phase", "End of Turn"); q.need("RememberObjects", "RememberedLKI", "Remembered", "Targeted")
        run, nxt = q.take("Execute"), q.take("SubAbility")
        if q.take("ValidPlayer") not in (None, "Player"): raise Refuse("flicker", q.line)
        q.done("DelayedTrigger")
        r = P(self.svars[run])
        r.take("DB")
        r.need("Origin", "Exile"); r.need("Destination", "Battlefield"); r.need("Defined", "DelayTriggerRememberedLKI", "DelayTriggerRemembered")
        gain = r.take("GainControl"); self.tidy(r.take("SubAbility"))
        for k in list(r):
            if k in BOOKS: r.take(k)
        r.done("ChangeZone")
        for k in ("Origin", "Destination", "RememberLKI"): p.take(k)
        t = self.target(p)
        cond = self.conds(p, "Condition", c)
        may = p.take("Optional") == "True" or p.take("OptionalDecider") == "You"
        p.done("ChangeZone")
        if not t or cond or not all("YouCtrl" in x for x in t["f"].split(",")): raise Refuse("flicker", p.line)
        e = {"do": "flicker", "f": self.filt(t["f"]), **({"n": t["max"]} if t["max"] > 1 else {}), "later": True}
        if t["min"] == 0 or may: e["may"] = True
        elif t["max"] > 1: e["exact"] = True
        if gain: e["under_you"] = True
        return [e] + self.after(nxt, c)
    anyones = ("Creature", "Creature.Other")
    def duel(self, p, q, c):
        """Your creature fights another one, or deals damage equal to its power to it."""
        own = q.get("ValidTgts") in self.anyones and q.get("TargetUnique") == "True"
        if own: q.take("TargetUnique")
        elif q.get("ValidTgts") not in ("Creature.YouDontCtrl", "Creature.OppCtrl", "Creature.YouDontCtrl,Planeswalker.YouDontCtrl", "Creature.OppCtrl,Planeswalker.OppCtrl"): return None
        api = q.take("DB")
        q.take("ValidTgts")
        # (without the second creature it can't be cast or used either, unless that one is "up to one")
        self.second = "" if q.get("TargetMin") == "0" else " and #creature opp >= 1"
        t = self.target(p)
        if not t or t["f"] != "Creature.YouCtrl" or t["max"] != 1 or t["min"] != 1 or q.take("TargetMin") == "0" and api != "Fight": return None
        a, b = p.take("NumAtt"), p.take("NumDef")
        if api == "Fight":
            q.need("Defined", "ParentTarget", "Targeted"); q.need("TargetMax", "1")
            e = {"do": "fight", **({"p": self.num(a, c)} if a and a != "0" else {}), **({"t": self.num(b, c)} if b and b != "0" else {})}
            # ("fights up to one": nobody has to; where the bonus comes either way only the whole could be left out)
            if not self.second and len(e) == 1: e = {"do": "may", "fx": [e]}
        else:
            if a or b: return None
            q.need("DamageSource", "ParentTarget", "Targeted")
            if self.svars.get(q.take("NumDmg")) not in ("ParentTargeted$CardPower", "Targeted$CardPower"): return None
            over = q.take("ExcessDamage")
            if q.take("ExcessSVar") or over and (over not in ("ThisTargetedController", "TargetedController") or q.take("ExcessDamageCondition") != "Card.withTrample"): return None
            e = {"do": "bite", **({"excess": True} if over else {})}
        nxt = q.take("SubAbility")
        if p.take("KW"): return None
        p.done("fight"); q.done("fight")
        if own: self.says("never aimed at two creatures of its own")
        if c.spell: self.e["needs"] = "#creature you >= 1" + self.second
        return [e] + self.after(nxt, c)
    def tally(self, p, sub, api, c):
        """A sweeper that counts what it hit."""
        if api == "DestroyAll": f = p.get("ValidCards")
        else: f = p.get("ChangeType")
        fx = getattr(self, "x_" + api)(p, c)
        p.done(api)
        c.tally = True
        # (what is counted leaves the battlefield)
        if fx[0]["do"] != "remove": raise Refuse("a later part", "how many cards it were")
        return [{"do": "tally", "fx": fx, "count": self.all(self.filt(f))}] + self.run(sub, c)
    def borrow(self, p, sub, c):
        """Until end of turn, untapped and with haste."""
        t = self.target(p)
        p.take("LoseControl")
        got = {"untap": p.take("Untap") == "True", "haste": p.take("AddKWs") == "Haste"}
        p.done("GainControl")
        if not t or t["max"] != 1: raise Refuse("effect GainControl", p.line)
        while sub and not all(got.values()):
            q = P(self.svars[sub]); api = q.take("DB")
            q.need("Defined", "Targeted")
            if api == "Untap" and not got["untap"]: got["untap"] = True
            elif api == "Pump" and q.take("KW") == "Haste": got["haste"] = True
            else: raise Refuse("effect GainControl", q.line)
            sub = q.take("SubAbility"); q.done(api)
        if not all(got.values()): raise Refuse("effect GainControl", p.line)
        return self.maybe([{"do": "borrow", "f": self.filt(t["f"])}], t) + self.after(sub, c)
    def may_play(self, q, c, one):
        """An Effect that lets you play what was just exiled: (until, only spells, free)."""
        if q.take("DB") != "Effect": raise Refuse("exile from the library", q.line)
        if q.take("RememberObjects") not in ("Remembered", "RememberedCard"): raise Refuse("exile from the library", q.line)
        st = q.take("StaticAbilities")
        q.need("ForgetOnMoved", "Exile"); q.need("ExileOnMoved", "Exile"); q.take("Name")
        dur = q.take("Duration")
        s = P(self.svars[st])
        s.need("Mode", "Continuous"); s.need("MayPlay", "True"); s.need("AffectedZone", "Exile"); s.need("EffectZone", "Command")
        a = s.take("Affected")
        free = s.take("MayPlayWithoutManaCost") == "True"
        if a not in ("Card.IsRemembered", "Card.nonLand+IsRemembered", "Card.IsRemembered+nonLand"): raise Refuse("exile from the library", s.line)
        s.done("may play")
        until = {None: "eot", "UntilTheEndOfYourNextTurn": "next_turn", "UntilYourNextEndStep": "my_end"}.get(dur)
        if not until: raise Refuse("exile from the library", f"Duration$ {dur}")
        return until, "nonLand" in a, free
    def impulse(self, p, q, c):
        if not q.line: raise Refuse("exile from the library", p.line)
        p.need("Defined", "You"); p.take("DestinationZone"); p.take("ChangeNum")
        n = self.num(p.take("DigNum"), c)
        cond, may = self.conds(p, "Condition", c), p.take("Optional")
        p.done("Dig")
        until, spells, free = self.may_play(q, c, n == 1)
        nxt = q.take("SubAbility")
        if self.conds(q, "Condition", c): raise Refuse("exile from the library", q.line)
        q.done("Effect")
        fx = {"do": "impulse", "n": n, "until": until}
        if n == 1: del fx["n"]
        if spells: fx["spells"] = True
        if free: fx["free"] = True
        fx = [fx]
        if may: fx = [{"do": "may", "fx": fx}]
        if cond: fx = [{"do": "if", "c": cond, "then": fx}]
        return fx + self.after(nxt, c)
    def cultivate(self, p, q, c):
        """Two lands, one onto the battlefield and one to hand."""
        f = self.filt(p.take("ChangeType"), "library")
        for k in ("Origin", "Destination", "ChangeNum", "Shuffle"): p.take(k)
        p.done("ChangeZone")
        out = []
        for _ in range(2):
            q.take("DB"); q.need("Origin", "Library"); q.need("ChangeType", "Land.IsRemembered", "Card.IsRemembered"); q.need("ChangeNum", "1"); q.need("Shuffle", "False")
            d = q.take("Destination")
            if d not in ("Battlefield", "Hand"): raise Refuse("search", q.line)
            e = {"do": "search", "f": f}
            if d == "Battlefield": e["to"] = "battlefield"
            if q.take("Tapped") == "True": e["tapped"] = True
            out.append(e)
            nxt = q.take("SubAbility")
            q.done("ChangeZone")
            q = P(self.svars.get(nxt or "", ""))
        return out + self.after(nxt, c)
    def rummage(self, p, q, c):
        for k in ("RememberDiscarded", "Optional"): p.take(k)
        p.need("Defined", "You"); p.need("Mode", "TgtChoose")
        n = int(p.take("NumCards") or 1)
        p.done("Discard")
        q.take("DB"); q.need("Defined", "You"); q.need("ConditionDefined", "Remembered"); q.need("ConditionPresent", "Card"); q.need("ConditionCompare", "GE1"); q.need("ConditionCheckSVar", "X"); q.need("UnlessCost")
        d = q.take("NumCards") or "1"
        nxt = q.take("SubAbility")
        q.done("Draw")
        if not d.isdigit() or "X" in q: raise Refuse("discard, then draw", q.line)
        return [{"do": "rummage", "discard": n, "draw": int(d)}] + self.after(nxt, c)
    def stun(self, p, q, c):
        # (a stun counter lasts until it is removed, `freeze` for one untap step)
        raise Refuse("counters", q.line)

    # ---- who and what
    def anybodys(self, v):
        """Some scripts aim only at your own what the card aims at anybody's (Dueling Coach, Konstrari Charm): the card's text decides."""
        text = re.sub(r"\([^)]*\)", "", self.head.get("Oracle", "").replace("\\n", ". "))
        if "YouCtrl" not in v or not re.search(r"\btarget\b", text, re.I) or re.search(r"\btarget\b[^.]*\b(you (control|own)|your)\b", text, re.I): return v
        return ",".join(re.sub(r"\.$", "", re.sub(r"\+?\bYouCtrl\b\+?", lambda m: "+" if m[0].startswith("+") and m[0].endswith("+") else "", x)) for x in v.split(","))
    def target(self, p, each=False):
        v = p.take("ValidTgts")
        if not each and "TargetsForEachPlayer" in p: raise Refuse("number of targets", "one for each player")
        if v is None: return None
        if p.get("Origin", "Battlefield") == "Battlefield": v = self.anybodys(v)
        lo, hi = p.take("TargetMin") or "1", p.take("TargetMax") or "1"
        if hi == "OneEach" and p.get("TargetsForEachPlayer") == "True" and self.svars.get(hi) == "PlayerCountOpponents$Amount" and lo in ("0", "OneEach") and re.fullmatch(r"\w+(\.[\w+]+)?", v) and re.search(r"\b(OppCtrl|YouDontCtrl)\b", v):
            p.take("TargetsForEachPlayer")
            return {"f": v, "min": 0 if lo == "0" else 1, "max": 1, "each": True}
        if not (lo.isdigit() and hi.isdigit()):
            if hi in ("OneEach",) or not (lo == "0" or lo == hi): raise Refuse("number of targets", f"{lo} to {hi}")
            if hi == "MaxTgts": return {"f": v, "min": 0, "max": 99, "n": f"#{self.filt(v)}"}
            return {"f": v, "min": 0 if lo == "0" else 1, "max": 99, "n": self.num(hi, self.about)}
        return {"f": v, "min": int(lo), "max": int(hi)}
    def maybe(self, fx, t): return [{"do": "may", "fx": fx}] if t["min"] == 0 else fx
    def is_player(self, f): return all(a.split(".")[0] in ("Player", "Opponent") for a in f.split(","))
    def times(self, fx, t):
        """The same for each of several targets (the engine takes another one each time)."""
        if "n" in t: return [{"do": "times", "n": t["n"], "fx": fx if t["min"] else [{"do": "may", "fx": fx}]}]
        if t["max"] > 6: raise Refuse("number of targets", str(t["max"]))
        if t["min"] > 1 and not self.saying: return [{"do": "if", "c": f"#{self.filt(t['f'])} >= {t['min']}", "then": fx * t["min"] + [{"do": "may", "fx": fx}] * (t["max"] - t["min"])}]
        if t["min"] > 1:
            self.e.setdefault("needs", f"#{self.filt(t['f'])} >= {t['min']}")
        return [x for k in range(t["max"]) for x in (fx if k < t["min"] else [{"do": "may", "fx": fx}])]
    def players(self, d, c):
        """Forge's Defined$ for players -> ours."""
        if d in (None, "You", "Controller"): return "you"
        if d in ("Player", "Each"): return "players"
        if d in ("Opponent", "Player.Opponent", "Player.Other", "OpponentsOf You"): return "opps"
        if d in ("Targeted", "TargetedPlayer", "ParentTarget", "ThisTargetedPlayer") and c.that == "target": return "that_player"
        if d == "TriggeredCardController" and c.itself: return "you"
        if d in ("TargetedController", "TargetedPlayer") and c.it == "countered": return "that_player"
        if d in ("TargetedController", "ParentTargetedController", "TargetedOwner", "ThisTargetedController") and c.it == "target": return "its_controller" if d != "TargetedOwner" else "its_owner"
        if d in ("RememberedController", "RememberedOwner") and c.mem == "target": return "its_controller"
        if d in ("TriggeredSourceController", "TriggeredAttackerController", "TriggeredCardController") and c.it == "event" and c.event in ("hit", "hurt", "attack", "die", "enter", "leave", "grave", "blocked"): return "its_controller"
        if d in ("Remembered", "Player.IsRemembered") and c.that == "each": return "that_player"
        if c.that == "event":
            ok = {"attack": ("TriggeredDefendingPlayer", "TriggeredAttackedTarget", "DefendingPlayer"), "attack_self": ("TriggeredDefendingPlayer", "TriggeredAttackedTarget", "DefendingPlayer"),
                  "hit": ("TriggeredTarget", "TriggeredPlayer"), "hit_self": ("TriggeredTarget", "TriggeredPlayer"), "hit_any": ("TriggeredTarget", "TriggeredPlayer"),
                  "cast": ("TriggeredActivator", "TriggeredCardController", "TriggeredPlayer", "TriggeredSpellAbilityController"), "any_upkeep": ("TriggeredPlayer",), "draw_step": ("TriggeredPlayer",), "any_end": ("TriggeredPlayer",),
                  "draw": ("TriggeredPlayer", "TriggeredCardController"), "discards": ("TriggeredPlayer", "TriggeredCardController"), "gain_life": ("TriggeredPlayer",), "attack_group": ("TriggeredAttackingPlayer",),
                  "die": ("TriggeredCardController",), "enter": ("TriggeredCardController",), "leave": ("TriggeredCardController",), "grave": ("TriggeredCardController",)}.get(c.event, ())
            if d in ok: return "that_player"
        if c.event in ("blocked", "stopped") and d in ("TriggeredDefendingPlayer", "DefendingPlayer"): return "that_player"
        if d in ("TriggeredCardController", "TriggeredActivator", "TriggeredPlayer", "TriggeredAttackingPlayer") and c.event in ("play_land", "sacrificed", "buried", "attack_player") and c.that == "event" and (c.event != "attack_player" or "Attacking" in d): return "that_player" if c.event != "attack_player" else "its_controller"
        if d in ("TriggeredTarget", "TriggeredPlayer", "TriggeredAttackedTarget", "TriggeredDefendingPlayer") and c.event in ("hurt", "attack_player") and c.that == "event": return "that_player"
        raise Refuse("who", str(d))
    def thing(self, d, c):
        """Forge's Defined$ for permanents -> ours."""
        if d in (None, "Self", "CardUID"): return "bearer" if c.granted else "self"
        if d in ("Equipped", "Enchanted", "AttachedTo Self"): return "bearer"
        if d in ("Targeted", "ParentTarget", "TargetedCard", "ThisTargetedCard") and c.it == "target": return "it"
        if d in ("Remembered", "RememberedCard", "RememberedLKI", "DelayTriggerRemembered", "DelayTriggerRememberedLKI", "Imprinted") and c.mem == "target": return "it"
        if re.fullmatch(r"Triggered(Card|Attacker|Source|Target|NewCard|Blocker)(LKICopy)?", d) and c.it == "event":
            w = re.sub("Triggered|LKICopy|New", "", d)
            if w == "Target" and c.event not in ("damaged",): raise Refuse("what", d)
            if w == "Blocker": raise Refuse("what", d)
            if c.event == "cast": raise Refuse("what", d)
            return "it"
        if re.fullmatch(r"Triggered(Card|Attacker|Source|NewCard)(LKICopy)?", d) and c.itself: return "self"
        if d.startswith("Valid "): return "each " + self.filt(d[6:])
        raise Refuse("what", str(d))
    def on_player(self, p, c, make, key="Defined"):
        """An effect on players: each of `Defined`, or a target."""
        t = self.target(p)
        if t is None:
            d = p.take(key)
            return [e for x in (d.split(" & ") if d else [None]) for e in make(self.players(x, c))]
        if not self.is_player(t["f"]) or t["max"] != 1: raise Refuse("target", t["f"])
        f = t["f"]
        opp = f in ("Opponent", "Player.Opponent", "Player.OpponentCtrl", "Player.Other")
        if not opp and f != "Player": raise Refuse("target", f)
        p.need("Defined", "Targeted")
        fx = make("that_player")
        c.was, c.that, c.hole = c.that, "target", fx
        return self.maybe([{"do": "target_player", **({"opp": True} if opp else {}), "fx": fx}], t)
    def about_target(self, make):
        """What is done to a target that is chosen now. Inside, "it" is that target: a number about what the parts before (or the event) had as "it" would be counted of the wrong thing."""
        try: outer = make("self")
        except Refuse: outer = []
        if re.search(r'"(n|p|t)": "[^"]*\bit\.', json.dumps(outer)): raise Refuse("a later part about something else than its target", json.dumps(outer))
        return make("it")
    def on_thing(self, p, c, make, harm):
        """An effect on permanents that isn't removal: `aim` tries each likely target, and what follows may speak of "it"."""
        t = self.target(p, each=True)
        if t is None and " & " in (p.get("Defined") or "") and "Valid" not in p["Defined"]: return [e for x in p.take("Defined").split(" & ") for e in make(self.thing(x, c))]
        if t is None: return make(self.thing(p.take("Defined"), c))
        p.need("Defined", "Targeted")
        if t.get("each"):
            c.it = "many"
            return [{"do": "each_opp", "fx": self.maybe(make("defending " + self.of_each(t)), t)}]
        if (f := self.theirs(t["f"], c)):
            if t["max"] != 1: raise Refuse("number of targets", p.line)
            c.it = "many"
            return self.maybe(make(f), t)
        f = self.filt(t["f"])
        if t["max"] != 1:
            inner = self.about_target(make)
            fx = self.times([{"do": "aim", "f": f, **({} if harm else {"own": True}), "fx": inner}], t)
            c.it, c.hole, c.each = "target", inner, True
            return fx
        fx = self.about_target(make)
        trick = self.is_("Instant") and c.spell and not harm and "creature" in f.split()
        a = {"do": "aim_trick", "f": f, "fx": fx} if trick else {"do": "aim", "f": f, "fx": fx}
        if trick: self.e["trick"] = True
        elif not harm: a["own"] = True
        if t["min"] == 0 and not trick: a["may"] = True
        elif t["min"] == 0: raise Refuse("number of targets", "0 to 1")
        c.it, c.hole = "target", fx
        return [a]
    def of_each(self, t): return self.all(" ".join(w for w in self.filt(t["f"]).split() if w != "opp"))
    def theirs(self, v, c):
        """Targets of the player that an attack is about: "defending creature"."""
        rx = r"\+?(ControlledBy (Player\.)?Triggered(Target|DefendingPlayer|AttackedTarget)|DefenderCtrl)"
        if not re.search(rx, v) or c.that != "event" or c.event not in ("attack", "attack_self", "hit", "hit_self", "hit_any"): return None
        if not all(re.search(rx, x) for x in v.split(",")): raise Refuse("target", v)
        return "defending " + self.all(self.filt(",".join(re.sub(rx, "", x).rstrip(".").replace(".+", ".") for x in v.split(","))))
    def keywords(self, s):
        """"Flying & First Strike" -> "flying first_strike"."""
        out = []
        for k in s.split(" & "):
            k = k.strip()
            w = k.replace("HIDDEN ", "").rstrip(".").replace(" ", "_").lower()
            special = {"unblockable": "unblockable", "cardname_can't_block": "cant_block", "defender": "cant_attack", "cardname_can't_attack": "cant_attack", "cardname_can't_be_blocked": "unblockable",
                       "cardname_attacks_each_combat_if_able": "must_attack", "cardname_attacks_each_turn_if_able": "must_attack", "cardname_can't_attack_or_block": "cant_attack cant_block",
                       "all_creatures_able_to_block_cardname_do_so": "lure", "landwalk:swamp": "swampwalk", "landwalk:island": "islandwalk"}
            if w in KEYWORDS: out.append(w)
            elif w in special: out += special[w].split()
            else: raise Refuse("keyword", k)
        return " ".join(out)

    # ---- effects
    def x_Cleanup(self, p, c): return []
    def x_BlankLine(self, p, c): return []
    def x_ImmediateTrigger(self, p, c):
        e = p.take("Execute")
        return self.run(e, c)
    def x_Draw(self, p, c):
        n = self.num(p.take("NumCards") or "1", c)
        if p.take("Upto"): self.says("draws all the cards it may")
        def make(w):
            e = {"do": "draw"}
            if n != 1: e["n"] = n
            if w != "you": e["who"] = w
            return [e]
        return self.on_player(p, c, make)
    def x_Discard(self, p, c):
        mode = p.take("Mode")
        n = self.num(p.take("NumCards") or "1", c)
        if mode not in ("TgtChoose", "Random", "Hand"): raise Refuse("discard", str(mode))
        def make(w):
            if mode == "Hand":
                if w != "you": raise Refuse("discard", "a player's whole hand")
                return [{"do": "discard", "n": "hand"}]
            e = {"do": "discard" if mode == "TgtChoose" else "discard_random"}
            if n != 1: e["n"] = n
            if mode == "Random":
                # (inside "as" every number is the other player's)
                if w != "you" and isinstance(n, str) and n != "x": raise Refuse("discard", "a number of yours, at random")
                if w != "you": e = {"do": "as", "who": w, "fx": [e]}
            elif w != "you": e["who"] = w
            return [e]
        return self.on_player(p, c, make)
    def x_Mill(self, p, c):
        n = self.num(p.take("NumCards") or "1", c)
        p.need("Destination", "Graveyard")
        return self.on_player(p, c, lambda w: [{"do": "mill", "n": n, **({"who": w} if w != "you" else {})}])
    def x_GainLife(self, p, c):
        n = self.num(p.take("LifeAmount"), c)
        return self.on_player(p, c, lambda w: [{"do": "life", "n": n, **({"who": w} if w != "you" else {})}])
    def x_LoseLife(self, p, c):
        n = self.num(p.take("LifeAmount"), c)
        return self.on_player(p, c, lambda w: [{"do": "lose_life", "n": n, "who": w}])
    def x_Poison(self, p, c):
        n = int(p.take("Num") or 1)
        return self.on_player(p, c, lambda w: [{"do": "poison", "n": n, "who": w}])
    def x_Scry(self, p, c): return self.look("scry", "ScryNum", p, c)
    def x_Surveil(self, p, c): return self.look("surveil", "Amount", p, c)
    def look(self, do, key, p, c):
        n = self.num(p.take(key) or "1", c)
        if not isinstance(n, int): raise Refuse(do, str(n))
        if self.players(p.take("Defined"), c) != "you": raise Refuse(do, p.line)
        return [{"do": do, "n": n}]
    def x_Investigate(self, p, c):
        n = self.num(p.take("Num") or "1", c)
        return self.on_player(p, c, lambda w: [{"do": "token", "name": self.clue(), **({"n": n} if n != 1 else {}), **({"who": w} if w != "you" else {})}])
    def clue(self): return "Clue"
    def x_Proliferate(self, p, c):
        n = int(p.take("Amount") or 1)
        return [{"do": "proliferate"} for _ in range(n)]
    def x_BecomeMonarch(self, p, c):
        if self.players(p.take("Defined"), c) != "you": raise Refuse("monarch", p.line)
        return [{"do": "monarch"}]
    def x_AddTurn(self, p, c):
        p.need("NumTurns", "1")
        if self.players(p.take("Defined"), c) != "you": raise Refuse("extra turn", p.line)
        return [{"do": "extra_turn"}]
    def x_Fog(self, p, c): return [{"do": "fog"}]
    def x_PutEnergy(self, p, c): return self.energy(p.take("CounterNum"), c)
    def energy(self, n, c): return [{"do": "energy", "n": self.num(n or "1", c)}]
    def x_Destroy(self, p, c):
        no = p.take("NoRegen")
        if no: self.e["buries"] = True
        return self.remove("destroy", p, c)
    def remove(self, how, p, c):
        t = self.target(p, each=True)
        if t is None:
            w = self.thing(p.take("Defined"), c)
            if w == "bearer": w = "each bearer"
            if w == "it": c.it = c.it
            return [{"do": "remove", "how": how, "to": w}]
        p.need("Defined", "Targeted")
        if self.is_player(t["f"]): raise Refuse("target", t["f"])
        if t.get("each"):
            c.it = "many"
            return [{"do": "each_opp", "fx": self.maybe([{"do": "remove", "how": how, "to": "defending " + self.of_each(t)}], t)}]
        f = self.theirs(t["f"], c) or self.filt(t["f"])
        inner = [{"do": "remove", "how": how, "to": "permanent" if f == "any" else "permanent you" if f == "you" else f}]   # ("you" alone is the player)
        fx = self.times(inner, t) if t["max"] != 1 else self.maybe(inner, t)
        c.it = "target"
        if t["max"] != 1: c.hole, c.each = inner, True
        elif t["min"] == 0: c.hole = inner
        elif re.search(r"\bRemembered", self.rest_text(self.next_ or "")): c.hole = fx
        return fx
    def x_DestroyAll(self, p, c):
        if p.take("NoRegen"): self.e["buries"] = True
        return [{"do": "remove", "how": "destroy", "to": "each " + self.all(self.filt(p.take("ValidCards")))}]
    def all(self, f): return "permanent" if f == "any" else f
    def x_DealDamage(self, p, c):
        n = self.num(p.take("NumDmg"), c)
        src = p.take("DamageSource")
        by = {}
        if src is not None:
            w = self.thing(src, c)
            if w == "it": by = {"by_it": True}
            elif w != "self": raise Refuse("damage source", src)
        # (the script forgets it: Tormentor's Helm)
        elif c.it == "event" and re.search(r"(equipped|enchanted) creature[^.\n]*, it deals", self.head.get("Oracle", ""), re.I): by = {"by_it": True}
        div = p.take("DividedAsYouChoose")
        if div:
            v, lo, hi = p.take("ValidTgts"), p.take("TargetMin"), p.take("TargetMax")
            if v in ANY or v == "Any": return [{"do": "divide", "n": n, "any": True}]
            if v in ("Creature.OppCtrl", "Creature.YouDontCtrl"): return [{"do": "divide", "n": n}]
            raise Refuse("damage divided", p.line)
        t = self.target(p)
        if t is None:
            d = p.take("Defined")
            try: w = self.players(d if d is not None else "?", c)
            except Refuse: w = self.thing(d if d is not None else "?", c)
            return [{"do": "damage", "n": n, "to": w, **by}]
        p.need("Defined", "Targeted")
        f = t["f"]
        if f in ANY:
            fx = self.times([{"do": "damage", "n": n, "to": "any_target", **by}], t)
            c.it = "many"
            return fx
        if f in ("Player,Planeswalker", "Opponent,Planeswalker", "Player.Opponent,Planeswalker"):
            f = f.split(",")[0]; self.says("never aimed at a planeswalker")
        if self.is_player(f):
            if by: raise Refuse("damage source", src)
            if f == "Player" and t["max"] == 1 and not c.spell and not t["min"] == 0:
                fx = [{"do": "damage", "n": n, "to": "that_player"}]
                c.was, c.that, c.hole = c.that, "target", fx
                return [{"do": "target_player", "fx": fx}]
            p["ValidTgts"], p["TargetMin"] = f, str(t["min"])
            return self.on_player(p, c, lambda w: [{"do": "damage", "n": n, "to": w}])
        w = self.theirs(f, c)
        # (the engine never aims damage at its own side)
        if all("you" in x.split() for x in self.filt(f if not w else "Creature").split(" | ")): raise Refuse("damage to a creature of its own", f)
        if not w and ("Player" in f or "Opponent" in f): raise Refuse("target", f)
        fx = self.times([{"do": "damage", "n": n, "to": w or self.filt(f), **by}], t)
        c.it = "target"
        if t["max"] != 1: c.it = "many"
        return fx
    def x_DamageAll(self, p, c):
        n = self.num(p.take("NumDmg"), c)
        v, w = p.take("ValidCards"), p.take("ValidPlayers")
        out = []
        if v: out.append({"do": "damage", "n": n, "to": "each " + self.all(self.filt(v))})
        if w: out.append({"do": "damage", "n": n, "to": self.players(w, c)})
        return out
    def x_Tap(self, p, c):
        if p.take("ETB"): raise Refuse("enters tapped", p.line)
        return self.on_thing(p, c, lambda w: [{"do": "tap", "to": w}], True)
    def x_TargetOnly(self, p, c): return self.x_Pump(p, c)
    def x_Untap(self, p, c):
        if p.take("UntapUpTo"):
            if p.take("UntapType") != "Land": raise Refuse("effect Untap", p.line)
            return [{"do": "untap_lands", "n": self.num(p.take("Amount"), c)}]
        return self.untap(p, c)
    def untap(self, p, c): return self.on_thing(p, c, lambda w: [{"do": "untap", "to": w}], False)
    def of_player(self, p, c, fn):
        """All of a target player's."""
        t = self.target(p)
        if not self.is_player(t["f"]) or t["max"] != 1 or t["min"] != 1: raise Refuse("target", t["f"])
        c.was, c.that = c.that, "target"
        q = P("ValidCards$ x"); del q["ValidCards"]
        for k in p:
            if k not in p.used: q[k] = p.take(k)
        fx = [dict(e, to=" | ".join(join(x if i else x[5:], "theirs") if x != "each permanent" else "theirs" for i, x in enumerate(e["to"].split(" | ")))) for e in fn(q, c)]
        for e in fx: e["to"] = "each " + e["to"]
        q.done("on a player's")
        c.hole = fx
        return [{"do": "target_player", **({"opp": True} if t["f"].startswith(("Opponent", "Player.Opponent")) else {}), "fx": fx}]
    def x_TapAll(self, p, c): return self.of_player(p, c, self.x_TapAll) if "ValidTgts" in p else [{"do": "tap", "to": "each " + self.all(self.filt(p.take("ValidCards")))}]
    def x_UntapAll(self, p, c): return self.of_player(p, c, self.x_UntapAll) if "ValidTgts" in p else [{"do": "untap", "to": "each " + self.all(self.filt(p.take("ValidCards")))}]
    def x_Phases(self, p, c):
        return self.on_thing(p, c, lambda w: [{"do": "phase_out", "to": w}], False)
    def x_Pump(self, p, c):
        if p.get("NumAtt") == "Double" and p.get("KW") is None:
            both = p.take("NumDef") == "Double"
            if p.take("NumDef") not in (None, "Double"): raise Refuse("number", "Double")
            p.take("NumAtt")
            if (m := re.fullmatch(r"Valid (.+)", p.get("Defined") or "")) and both: p.take("Defined"); return [{"do": "double", "to": "each " + self.all(self.filt(m[1]))}]
            def twice(w):
                k = {"it": "it", "self": "src"}.get(w)
                # (the engine knows its own power as a number, not its own toughness)
                if not k or both and k == "src": raise Refuse("number", "Double")
                return [{"do": "pump", "p": k + ".power", **({"t": k + ".toughness"} if both else {}), **({"to": w} if w != "self" else {})}]
            return self.on_thing(p, c, twice, False)
        a, d, k = self.expr(p.take("NumAtt") or "0", c), self.expr(p.take("NumDef") or "0", c), p.take("KW")
        if p.take("Duration") not in (None, "EndOfTurn"): raise Refuse("pump that lasts", p.line)
        e = {"do": "pump"}
        if a.out() != 0: e["p"] = a.out()
        if d.out() != 0: e["t"] = d.out()
        if k: e["kw"] = self.keywords(k)
        minus = lambda n: n.k < 0 or any(x < 0 for x, _ in n.terms)
        harm = minus(a) or minus(d) or (len(e) == 2 and e.get("kw") in ("cant_block", "must_attack", "cant_attack", "cant_attack cant_block"))
        if len(e) == 1:
            if "ValidTgts" not in p: return []
            # a target for what follows
            return self.on_thing(p, c, lambda w: [], self.harmful_rest(p))
        return self.on_thing(p, c, lambda w: [e | ({"to": w} if w != "self" else {})], harm)
    def harmful_rest(self, p):
        return bool(re.search(r"DB\$ (Destroy|DealDamage|Sacrifice|Tap|Goad|GainControl)|M1M1|NumDef\$ -", self.rest_text(p.get("SubAbility", ""))))
    def x_PumpAll(self, p, c):
        if "ValidTgts" in p: return self.of_player(p, c, self.x_PumpAll)
        a, d, k = self.num(p.take("NumAtt") or "0", c), self.num(p.take("NumDef") or "0", c), p.take("KW")
        if p.take("Duration") not in (None, "EndOfTurn"): raise Refuse("pump that lasts", p.line)
        e = {"do": "pump"}
        if a != 0: e["p"] = a
        if d != 0: e["t"] = d
        if k: e["kw"] = self.keywords(k)
        return [e | {"to": "each " + self.all(self.filt(p.take("ValidCards")))}]
    def x_PutCounter(self, p, c):
        kind = p.take("CounterType") or "P1P1"
        n = self.expr(p.take("CounterNum") or "1", c)
        if p.take("ETB"): raise Refuse("enters with counters", p.line)
        if kind.upper() == "EXPERIENCE" and (p.take("Defined") or "You") == "You": return [{"do": "experience", **({"n": n.out()} if n.out() != 1 else {})}]
        if kind == "ENERGY": p.need("Defined", "You"); return [{"do": "energy", "n": n.out()}]
        div = p.take("DividedAsYouChoose")
        if div: raise Refuse("counters divided", p.line)
        if (ch := p.take("Choices")):
            # ("on a creature you control", which isn't targeted)
            p.need("ChoiceAmount", "1"); p.take("ChoiceOptional")
            if kind != "P1P1" or p.get("Defined") or p.get("ValidTgts"): raise Refuse("counters", p.line)
            fx = self.about_target(lambda w: [{"do": "counters", **({"n": n.out()} if n.out() != 1 else {}), "to": w}])
            c.it, c.hole = "target", fx
            return [{"do": "aim", "f": self.filt(ch), "own": True, "free": True, "fx": fx}]
        if kind in ("P1P1", "M1M1"):
            n = n.times(1 if kind == "P1P1" else -1).out()
            def make(w): return [{"do": "counters", **({"n": n} if n != 1 else {}), **({"to": w} if w != "self" else {})}]
            return self.on_thing(p, c, make, kind == "M1M1")
        k = kind.replace(" ", "_").lower()
        if k in KEYWORDS and n.out() == 1: return self.on_thing(p, c, lambda w: [{"do": "keyword_counter", "kw": k, "to": w}], False)
        if kind == "STUN" and n.out() == 1 and "ValidTgts" in p:
            t = self.target(p)
            if t["max"] == 1: c.it = "many"; return self.maybe([{"do": "stun_target", "f": self.filt(t["f"])}], t)
        if kind in ("STUN", "LOYALTY", "SHIELD", "POISON", "EXPERIENCE", "FINALITY") or self.thing(p.take("Defined"), c) != "self" or "ValidTgts" in p: raise Refuse("counters", p.line)
        self.charges(kind)
        return [{"do": "charge", **({"n": n.out()} if n.out() != 1 else {})}]
    def x_PutCounterAll(self, p, c):
        kind = p.take("CounterType") or "P1P1"
        if kind not in ("P1P1", "M1M1"): raise Refuse("counters", p.line)
        n = self.expr(p.take("CounterNum") or "1", c).times(1 if kind == "P1P1" else -1).out()
        return [{"do": "counters", **({"n": n} if n != 1 else {}), "to": "each " + self.all(self.filt(p.take("ValidCards")))}]
    def x_Token(self, p, c):
        n = self.num(p.take("TokenAmount") or "1", c)
        who = p.take("TokenOwner")
        tapped = p.take("TokenTapped") == "True"
        attack = p.take("TokenAttacking")
        kw, end = p.take("PumpKeywords"), p.take("AtEOT")
        p.need("PumpDuration", "EOT")
        if kw not in (None, "Haste") or end not in (None, "Sacrifice", "Exile") or (kw or end) and (n != 1 or attack or who not in (None, "You")): raise Refuse("token", p.line)
        self.next_ = self.next_ or ""
        mark = bool(kw or end) or n == 1 and "," not in p["TokenScript"] and bool(re.search(r"\b(Remembered|Imprinted)\b", re.sub(r"(Clear|Forget)\w+", "", self.rest_text(self.next_)))) and bool({"RememberTokens", "ImprintTokens"} & set(p)) and "RepeatEach" not in self.rest_text(self.next_)
        out = []
        for s in p.take("TokenScript").split(","):
            if (a := p.take("TokenPower")) or p.get("TokenToughness"):
                if a != p.take("TokenToughness") or n != 1 or tapped or attack or kw or end or who not in (None, "You"): raise Refuse("token of varying size", s)
                out.append({"do": "sized_token", "name": self.lib.token(s, sized=True), "n": self.num(a, c)}); continue
            if self.lib.sized(s): raise Refuse("token of varying size", s)
            name = self.lib.token(s)
            e = {"do": "token", "name": name}
            if n != 1: e["n"] = n
            if attack:
                if not tapped or who not in (None, "You"): raise Refuse("token", p.line)
                if attack == "Remembered" and c.that == "each": pass
                elif attack != "True" and self.players(attack, c) != "that_player": raise Refuse("token", p.line)
                elif c.event not in ("attack_self", "attack", "attack_with"): raise Refuse("token", p.line)
                e["do"] = "attacking_token"
            elif tapped: e["tapped"] = True
            w = self.players(who, c)
            if w != "you": e["who"] = w
            if mark and e["do"] == "token": e["mark"] = True
            out.append(e)
            if kw: out.append({"do": "pump", "kw": "haste", "to": "it"})
            if end: out.append({"do": "at_end", "how": end.lower(), "to": "it"})
        if mark: c.it = "it"
        return out
    def x_Sacrifice(self, p, c):
        v = p.take("SacValid")
        n = self.num(p.take("Amount") or "1", c)
        if v in (None, "Self"):
            p.need("Defined", "Self")
            return [{"do": "remove", "how": "sacrifice", "to": "self"}]
        f = self.all(self.filt(v))
        if isinstance(n, str) and "#" in n and p.get("Optional") == "True": self.says("\"any number\" is all of them or none")
        return self.on_player(p, c, lambda w: [{"do": "sacrifice", **({"n": n} if n != 1 else {}), "f": f, "who": w}])
    def x_SacrificeAll(self, p, c):
        d = p.take("Defined")
        if d in ("Self", "Enchanted", "Equipped"): return [{"do": "remove", "how": "sacrifice", "to": "self" if d == "Self" else "each bearer"}]
        raise Refuse("sacrifice", p.line)
    def x_Counter(self, p, c):
        # (a creature that counters as it enters: the engine's window is for spells and activated abilities)
        if not c.spell and c.event != "act": raise Refuse("counter from a trigger", p.line)
        p.need("TargetType", "Spell")
        t = self.target(p)
        cost, payer = p.take("UnlessCost"), p.take("UnlessPayer")
        dest = p.take("Destination")
        if not t or t["max"] != 1 or t["min"] != 1: raise Refuse("counter", p.line)
        e = {"do": "counter", "f": self.filt(t["f"], stack=True)}
        if cost:
            if payer not in (None, "TargetedController"): raise Refuse("counter", p.line)
            if cost.isdigit() or cost == "X": e["unless"] = self.num(cost, c)
            else:
                try: e["unless"] = self.num(cost, c)
                except Refuse: raise Refuse("counter unless", cost)
        if dest == "Exile": e["exile"] = True
        elif dest: raise Refuse("counter", f"Destination$ {dest}")
        c.it = "countered"
        return [e]
    def x_Charm(self, p, c):
        names = p.take("Choices").split(",")
        n, lo = p.take("CharmNum") or "1", p.take("MinCharmNum")
        lo = lo or n
        of, needs = [], self.e.get("needs")
        for x in names:
            q = P(self.svars[x])
            of.append(self.chain(q, c.but()))
            # (what one mode needs isn't what the whole needs: `wants_modes`)
            self.e.pop("needs", None)
            # (counterspells have a window of their own, which looks at the whole spell)
            if "'do': 'counter'" in str(of[-1]): raise Refuse("modes", "one that counters")
        if needs: self.e["needs"] = needs
        if (n, lo) == ("1", "1"): do = "choose"
        elif (n, lo) == ("2", "2") and len(of) > 2: do = "choose_two"
        elif lo == "1" and n == str(len(of)): do = "choose_any"
        else: raise Refuse("modes", f"{lo} to {n} of {len(of)}")
        return [{"do": do, "of": of}]
    def x_GenericChoice(self, p, c):
        if self.players(p.take("Defined"), c) != "you": raise Refuse("effect GenericChoice", p.line)
        return [{"do": "choose", "of": [self.run(x, c.but()) for x in p.take("Choices").split(",")]}]
    def x_Fight(self, p, c):
        t = self.target(p)
        d = p.take("Defined")
        if t and d in ("Self", "TriggeredCardLKICopy") and t["max"] == 1 and self.thing(d, c) == "self":
            # ("it" is what entered, died or was discarded in these: this creature is the one that fights)
            return [{"do": "fight_it", "f": self.filt(t["f"]), **({"may": True} if t["min"] == 0 else {}), **({} if c.itself or c.event in ("", "act", "spell", "chapter") else {"self": True})}]
        raise Refuse("effect Fight", p.line)
    def x_GainControl(self, p, c):
        t = self.target(p)
        if not t or t["max"] != 1 or p.take("LoseControl") or p.take("NewController") not in (None, "You"): raise Refuse("effect GainControl", p.line)
        extra = [{"do": "untap", "to": "it"}] if p.take("Untap") == "True" else []
        if (k := p.take("AddKWs")): extra.append({"do": "pump", "kw": self.keywords(k), "to": "it"})
        c.it = "target"
        f = self.filt(t["f"])
        if "you" in f.split(): raise Refuse("effect GainControl", p.line)
        fx = [{"do": "take_over", "f": f}] + extra
        c.hole = fx
        return self.maybe(fx, t)
    def x_Goad(self, p, c):
        if (m := re.fullmatch(r"Valid (.+)", p.get("Defined") or "")) and "ValidTgts" not in p: p.take("Defined"); return [{"do": "goad_all", "f": self.filt(m[1])}]
        t = self.target(p, each=True)
        if t and t.get("each") and t["f"] in ("Creature.OppCtrl", "Creature.YouDontCtrl"): return [{"do": "each_opp", "fx": self.maybe([{"do": "goad_theirs"}], t)}]
        if t and t["max"] == 1 and re.fullmatch(r"Creature\.(ControlledBy TriggeredTarget|ControlledBy TriggeredDefendingPlayer|DefenderCtrl)", t["f"]) and c.that == "event": return self.maybe([{"do": "goad_theirs"}], t)
        raise Refuse("effect Goad", p.line)
    def x_GoadAll(self, p, c): return [{"do": "goad_all", "f": self.filt(p.take("ValidCards"))}]
    def x_CopySpellAbility(self, p, c):
        t = self.target(p)
        p.take("MayChooseTarget"); p.need("Amount", "1"); p.need("Controller", "You"); p.need("TargetType", "Spell")
        if t and t["max"] == 1 and all(x.split(".")[0] in ("Instant", "Sorcery") for x in t["f"].split(",")): return [{"do": "copy_spell", "f": self.filt(t["f"], stack=True)}]
        if not t and p.take("Defined") in ("TriggeredSpellAbility", "TriggeredCard") and c.event in ("cast", "magecraft"): return [{"do": "copy_spell"}]
        raise Refuse("effect CopySpellAbility", p.line)
    def x_Discover(self, p, c): return [{"do": "discover", "n": self.num(p.take("Num"), c)}]
    def x_DigUntil(self, p, c):
        p.need("Valid", "Creature"); p.need("FoundDestination", "Battlefield"); p.need("RevealedDestination", "Library"); p.need("GainControl", "You"); p.need("Amount", "1"); p.take("RevealRandomOrder")
        pos, sh = p.take("RevealedLibraryPosition"), p.take("Shuffle")
        if not (pos == "-1") and sh != "True" or self.players(p.take("Defined"), c) != "you" or p.get("Valid") != "Creature": raise Refuse("effect DigUntil", p.line)
        return [{"do": "reveal_until", "who": "you", **({"bottom": True} if pos == "-1" else {})}]
    def x_CopyPermanent(self, p, c):
        if p.take("Populate"): return [{"do": "copy_token", "of": "creature token you"}] * int(p.take("NumCopies") or 1)
        t = self.target(p)
        n = self.num(p.take("NumCopies") or "1", c)
        kw, end = p.take("AddKeywords") or p.take("PumpKeywords"), p.take("AtEOT")
        p.need("PumpDuration", "EOT")
        if kw not in (None, "Haste"): raise Refuse("copy", kw)
        if end not in (None, "Sacrifice", "Exile"): raise Refuse("copy", end)
        if t:
            if t["max"] != 1: raise Refuse("copy", p.line)
            of = self.filt(t["f"])
            # ("you" alone is the player)
            if of == "you": of = "permanent you"
        else:
            w = self.thing(p.take("Defined"), c)
            if w == "bearer": raise Refuse("copy", p.line)
            of = w
        e = {"do": "copy_token", "of": of}
        if n != 1: e["n"] = n
        if kw: e["haste"] = True
        if end: e["until"] = end.lower()
        return self.maybe([e], t) if t else [e]
    def x_Regenerate(self, p, c):
        t = self.target(p)
        if t:
            if t["max"] != 1: raise Refuse("regenerate", p.line)
            return [{"do": "regenerate", "f": self.filt(t["f"])}]
        w = self.thing(p.take("Defined"), c)
        if w not in ("self", "bearer"): raise Refuse("regenerate", w)
        return [{"do": "regenerate", "f": "this" if w == "self" else "bearer"}]
    def x_Animate(self, p, c):
        """Lands and artifacts that become creatures until end of turn."""
        if "ValidTgts" in p or p.get("Duration") or p.get("Defined", "Self") != "Self" or not self.simple_animate(p): return self.shape(p, c)
        self.thing(p.take("Defined"), c)
        a, b, types, kw = p.take("Power"), p.take("Toughness"), (p.take("Types") or "").split(","), p.take("Keywords")
        col, _ = p.take("Colors"), p.take("OverwriteColors")
        p.take("RemoveCreatureTypes")
        if not (a and b and a.isdigit() and b.isdigit()): raise Refuse("effect Animate", p.line)
        subs = [t for t in types if t not in TYPES]
        if len(subs) != 1: raise Refuse("effect Animate", p.line)
        self.note_colors(col)
        e = {"pt": [int(a), int(b)], "sub": subs[0]}
        # "and can't be blocked this turn" as a part of its own
        sub = P(self.svars.get(self.next_, "") or "")
        if sub.take("DB") == "Effect" and sub.get("StaticAbilities") and "Mode$ CantBlockBy" in self.svars.get(sub["StaticAbilities"], "") and not sub.get("SubAbility") and "ValidBlocker" not in self.svars[sub["StaticAbilities"]] and not kw: kw = "Unblockable"; self.skip = True
        if kw: e["kw"] = self.keywords(kw)
        if self.is_("Land"): return [{"do": "animate"} | e]
        if self.is_("Creature"): return [{"do": "become"} | e]
        if self.is_("Artifact") or self.is_("Enchantment"): return [{"do": "shape", "pt": e["pt"], "types": "creature" if "Artifact" not in types else "artifact creature", "sub": e["sub"], **({"kw": e["kw"]} if "kw" in e else {})}]
        raise Refuse("effect Animate", p.line)
    def x_Connive(self, p, c):
        if self.thing(p.take("Defined"), c) != "self" or p.take("ConniveNum"): raise Refuse("connive", p.line)
        return [{"do": "connive"}]
    def x_RepeatEach(self, p, c):
        who, sub = p.take("RepeatPlayers"), p.take("RepeatSubAbility")
        if who not in ("Opponent", "Player.Opponent", "OppCtrl", "Player.Other"): raise Refuse("effect RepeatEach", p.line)
        fx = self.run(sub, c.but(that="each"))
        return [{"do": "each_opp", "fx": fx}]
    def x_Attach(self, p, c):
        t = self.target(p)
        if t and not p.take("Object") and t["max"] == 1 and "Equipment" in self.subs: return self.maybe([{"do": "fasten", "f": self.filt(t["f"])}], t)
        if not t and "Equipment" in self.subs and self.thing(p.take("Defined"), c) == "it": return [{"do": "attach_to_it"}]
        raise Refuse("effect Attach", p.line)
    def x_Mana(self, p, c):
        """Mana from a spell, or from a triggered ability."""
        p.need("Defined", "You")
        s, n = p.take("Produced"), self.num(p.take("Amount") or "1", c)
        if s in ("Any", "Combo Any", "Combo ColorIdentity"):
            if s == "Any" and n != 1: raise Refuse("mana", p.line)
            p.need("PersistentMana")
            return [{"do": "add_any", "n": n}]
        out = []
        for x in dict.fromkeys(s.split()):
            if x not in "WUBRGC": raise Refuse("mana", s)
            k = s.split().count(x)
            if k > 1 and n != 1: raise Refuse("mana", p.line)
            out.append({"do": "add_mana", "n": k if k > 1 else n, "c": x})
        return out
    # looking at the top of the library
    def x_Dig(self, p, c):
        n, k = p.take("DigNum"), p.take("ChangeNum") or "1"
        if (r := self.sight(n, k, p, c)) is not None: return r
        if not n.isdigit(): raise Refuse("dig", f"DigNum$ {n}")
        n = int(n)
        v, to, rest = p.take("ChangeValid"), p.take("DestinationZone") or "Hand", p.take("DestinationZone2") or "Library"
        where, w2 = p.take("LibraryPosition"), p.take("LibraryPosition2")
        opt = p.take("Optional")
        if self.players(p.take("Defined"), c) != "you": raise Refuse("dig", p.line)
        tapped = p.take("Tapped")
        f = self.filt(v, "library").replace("mv<=x", "mv<={x}") if v else "any"
        if rest == "Library" and w2 in (None, "-1") or rest == "Graveyard": pass
        else: raise Refuse("dig", p.line)
        if to == "Hand" and rest == "Library":
            if k in ("Any", "All") and f != "any": return [{"do": "reveal_take", "n": n, "f": f, "to": "hand"}]
            if not k.isdigit(): raise Refuse("dig", p.line)
            if k == "1" and f != "any": return [{"do": "dig", "n": n, "f": f}]
            return [{"do": "take", "n": n, "take": int(k), **({"f": f} if f != "any" else {})}]
        if to == "Hand" and rest == "Graveyard":
            if k == "1" and f == "any" and not opt: return [{"do": "look_keep", "n": n}]
            if k.isdigit() and f != "any": return [{"do": "mill_take", "n": n, "f": f, "take": int(k)}]
        if to == "Battlefield" and rest == "Library" and k == "1" and f != "any" and not tapped:
            m = re.search(r" ?mv<=(\d+)", f)
            return [{"do": "dig_up_to", "n": n, "f": re.sub(r" ?mv<=\d+", "", f), "mv": int(m[1]) if m else 99}]
        if to == "Battlefield" and rest == "Library" and k in ("Any", "All") and not tapped: return [{"do": "reveal_take", "n": n, "f": f, "to": "battlefield"}]
        raise Refuse("dig", p.line)
    def x_RearrangeTopOfLibrary(self, p, c):
        n = p.take("NumCards")
        if self.players(p.take("Defined"), c) != "you" or not (n or "").isdigit(): raise Refuse("rearrange", p.line)
        if p.take("MayShuffle"): return [{"do": "arrange", "n": int(n)}]
        return [{"do": "rearrange", "n": int(n)}]
    # cards that go from zone to zone
    def x_ChangeZone(self, p, c):
        a, b = p.take("Origin"), p.take("Destination")
        fn = getattr(self, f"z_{(a or '').replace(',', '_')}", None)
        if not fn: raise Refuse(f"from {a} to {b}", p.line)
        r = fn(b, p, c)
        if r is None: raise Refuse(f"from {a} to {b}", p.line)
        return r
    def z_Battlefield(self, to, p, c):
        dur = p.take("Duration")
        if dur: how = "exile_until" if dur in ("UntilHostLeavesPlay",) and to == "Exile" else None
        elif to == "Library":
            pos = p.take("LibraryPosition"); alt = p.take("AlternativeDestinationMessage")
            how = {"-1": "bottom", "2": "third"}.get(pos)
        else: how = {"Exile": "exile", "Hand": "bounce"}.get(to)
        if not how: return None
        if p.get("Hidden") == "True" or "ChangeType" in p:
            # a permanent of yours, not targeted
            f = self.filt(p.take("ChangeType"))
            p.need("ChangeNum", "1")
            if how != "bounce" or self.players(p.take("DefinedPlayer") or p.take("Defined"), c) != "you": return None
            if f == "land you": return [{"do": "return_land"}] if p.take("Mandatory") == "True" else [{"do": "may", "fx": [{"do": "return_land"}]}]
            return [{"do": "bounce_own", "f": f}]
        return self.remove(how, p, c)
    def z_Library(self, to, p, c):
        n, f = p.take("ChangeNum") or "1", self.filt(p.take("ChangeType") or "Card", "library")
        who = p.take("DefinedPlayer") or p.take("Defined")
        if "ValidTgts" in p: return None
        tapped = p.take("Tapped") == "True"
        pos = p.take("LibraryPosition"); p.need("Shuffle", "True", "False" if to == "Library" else "True"); p.need("Mandatory", "True")
        share = p.take("DifferentNames") or p.take("ShareLandType")
        if share: return None
        n = self.num(n, c)
        w = self.players(who, c)
        if to == "Battlefield" and w in ("players", "opps") and "land" in f: self.says("nobody declines a land") ; return [{"do": "as", "who": w, "fx": [{"do": "search", "f": f, **({"n": n} if n != 1 else {}), "to": "battlefield", **({"tapped": True} if tapped else {})}]}]
        if to == "Battlefield":
            if "land" in f or all(x.split()[0] in ("Plains", "Island", "Swamp", "Mountain", "Forest", "basic", "Gate", "Desert") for x in f.split(" | ")):
                fx = [{"do": "search", "f": f, **({"n": n} if n != 1 else {}), "to": "battlefield", **({"tapped": True} if tapped else {})}]
            elif n == 1 and not tapped: fx = [{"do": "fetch", "f": f}]
            else: return None
        elif to == "Hand":
            land = "land" in f.split() or f.split()[0] in ("Plains", "Island", "Swamp", "Mountain", "Forest")
            fx = [{"do": "tutor", "f": f}] if n == 1 and not land else [{"do": "search", "f": f, **({"n": n} if n != 1 else {}), "to": "hand"}]
        elif to == "Library" and pos in (None, "0") and n == 1: fx = [{"do": "tutor", "f": f, "to": "top"}]
        elif to == "Library" and pos == "2" and n == 1: fx = [{"do": "tutor", "f": f, "to": "third_from_top"}]
        elif to == "Graveyard" and n == 1: fx = [{"do": "bury", "f": f}]
        else: return None
        if w == "you": return fx
        if w in ("its_controller", "that_player", "its_owner") and to == "Battlefield": return [{"do": "as", "who": w, "fx": fx}]
        return None
    def z_Graveyard(self, to, p, c):
        t = self.target(p)
        d = p.take("Defined")
        tapped = p.take("Tapped") == "True"
        ctype, cnum = p.take("WithCountersType"), p.take("WithCountersAmount")
        self.attacking = p.take("Attacking")
        if self.attacking and (to != "Battlefield" or not tapped or c.event not in ("attack_self", "attack") or self.attacking != "True"): return None
        self.also = p.take("StaticEffect")
        self.word = None
        if ctype and ctype.replace(" ", "_").lower() in KEYWORDS and to == "Battlefield" and (cnum or "1") == "1": self.word = ctype.replace(" ", "_").lower(); ctype = None
        if ctype not in (None, "P1P1"): return None
        ctr = {"counters": int(cnum or 1)} if ctype else {}
        if t is None and "ChangeType" not in p:
            if d and d.startswith("DelayTriggerRemembered") and c.mem == "self": d = "Self"
            if d in ("Self", None, "TriggeredCard", "TriggeredCardLKICopy", "TriggeredNewCardLKICopy") and (d in ("Self", None) or c.itself):
                if tapped: return None
                if to == "Hand" and not ctr: return [{"do": "regrow_self"}]
                if to == "Battlefield": return [{"do": "regrow_self", "to": "battlefield", **ctr}]
                return None
            if d in ("TriggeredCard", "TriggeredCardLKICopy", "TriggeredNewCardLKICopy") and c.event == "die" and to == "Battlefield":
                g = p.take("GainControl")
                return [{"do": "return_dead", **({"mine": True} if g else {}), **({"tapped": True} if tapped else {}), **ctr}] + ([{"do": "keyword_counter", "kw": self.word, "to": "it"}] if self.word else []) + self.turned_into()
            return None
        mine_now = p.take("GainControl")
        if self.word: return None
        if t: v, lo, hi = t["f"], t["min"], t["max"]
        else:
            v, lo, hi = p.take("ChangeType"), int(p.get("Mandatory") == "True"), p.take("ChangeNum") or "1"
            if not hi.isdigit(): t = {"n": self.num(hi, c), "min": 0}; hi = "99"
            if self.players(d, c) != "you": return None
            hi = int(hi)
            p.need("Mandatory", "True")
        p.take("Hidden")
        mine = all("YouOwn" in x or "YouCtrl" in x for x in v.split(","))
        # (without a target the script needn't say whose graveyard; the text does)
        if not mine and (not t or "f" not in t): mine = bool(re.search(r"your\b[^.]*\bgraveyard|graveyard (to|onto|and)", self.head.get("Oracle", ""))) and not re.search(r"from (a|any|all) (single )?graveyard|in (a|any|all) graveyard", self.head.get("Oracle", ""))
        own = re.search(r"\b(OppOwn|OppCtrl|YouDontOwn|YouDontCtrl)\b", v)
        # (under its owner's control: the engine's effect makes it yours)
        if to == "Battlefield" and not mine and not mine_now: raise Refuse("from Graveyard to Battlefield", "under its owner's control")
        if own and to == "Battlefield": return self.revive(self.filt(re.sub(r"\+?(OppOwn|OppCtrl|YouDontOwn|YouDontCtrl)", "", v).replace(".+", ".").replace(".,", ",").rstrip("."), "graveyard"), "opps", t, hi, lo, tapped, ctr)
        f = self.filt(v, "graveyard")
        if to == "Exile": return ([{"do": "exile_from_graveyard", "f": f}] if lo else [{"do": "may", "fx": [{"do": "exile_from_graveyard", "f": f}]}]) if hi == 1 and not mine and "Opp" not in v else None
        if to == "Battlefield" and not mine and "Opp" not in v and "Dont" not in v: return self.revive(f, "players", t, hi, lo, tapped, ctr)
        if not mine: return None
        if to == "Hand" and not ctr and hi == 1 and lo == 1 and t and re.search(r"Targeted|ParentTarget", self.rest_text(self.next_ or "")): c.it = "target"; return [{"do": "regrow", "f": f}]
        if to == "Hand" and not ctr and "n" in (t or {}): return [{"do": "recover", "f": f, "n": t["n"]}]
        if to == "Hand" and not ctr:
            e = {"do": "recover" if hi > 1 or t else "regrow", "f": f, **({"n": hi} if hi > 1 else {})}
            if lo > 1: self.e["needs"] = f"gy#{f} >= {lo}"
            # (only `regrow` knows that "another" isn't the card itself)
            if "other" in f.split(): e["do"] = "regrow"
            return self.maybe([e], {"min": lo}) if hi == 1 else [e]
        if to == "Battlefield" and ("n" in (t or {}) or hi != 1 or self.also or self.attacking): return self.revive(f, "you", t, hi, lo, tapped, ctr)
        if to == "Battlefield" and re.search(r"Targeted|ParentTarget|Remembered", self.rest_text(self.next_ or "")) and "other" not in f.split(): c.it = "target"; return self.revive(f, "you", t, hi, lo, tapped, ctr)
        if to == "Battlefield" and hi == 1:
            if "other" in f.split() and not ctr:
                if tapped: return None
                fx = [{"do": "regrow", "f": f, "to": "battlefield"}]
            elif tapped and not ctr: fx = [{"do": "raise_tapped", "f": f}]
            elif tapped: return None
            elif ctr: fx = [{"do": "regrow", "f": f, "to": "battlefield", **ctr}]
            else: fx = [{"do": "raise", "f": f, "to": "battlefield"}]
            return self.maybe(fx, {"min": lo})
        if to == "Library" and hi == 1 and "other" not in f.split() and p.take("LibraryPosition") in (None, "0"): return self.maybe([{"do": "recall", "f": f}], {"min": lo})
        return None
    def z_Hand(self, to, p, c):
        f, n, d = p.take("ChangeType"), p.take("ChangeNum") or "1", p.take("DefinedPlayer") or p.take("Defined")
        if "ValidTgts" in p or not f or n != "1" or self.players(d, c) != "you" or to != "Battlefield": return None
        tapped = p.take("Tapped") == "True"
        if p.get("Attacking") == "True" and tapped and c.event in ("attack_self", "attack"): p.take("Attacking"); return [{"do": "cheat_attacking", "f": self.filt(f, "hand")}]
        # (it is always "you may", and the engine's effect lets the player decline)
        return [{"do": "put_from_hand", "f": self.filt(f, "hand"), **({"tapped": True} if tapped else {})}]
    def x_ChangeZoneAll(self, p, c):
        a, b, v = p.take("Origin"), p.take("Destination"), p.take("ChangeType")
        how = {"Exile": "exile", "Hand": "bounce"}.get(b)
        if a == "Battlefield" and how and v: return [{"do": "remove", "how": how, "to": "each " + self.all(self.filt(v))}]
        t = self.target(p)
        if a == "Graveyard" and b == "Exile":
            if t and self.is_player(t["f"]) and v == "Card" and t["f"] == "Player" and t["max"] == 1: return [{"do": "exile_graveyard"}]
            if not t and v == "Card" and p.take("Defined") in (None, "Player"): return [{"do": "exile_all_graveyards"}]
            if not t and v in ("Card.OppOwn", "Card.OppCtrl", "Card.YouDontOwn"): return [{"do": "exile_graveyards"}]
        raise Refuse(f"all from {a} to {b}", p.line)
    def x_Effect(self, p, c):
        """An effect that lasts for the turn: only the few that say the same as a keyword."""
        st, rem = p.take("StaticAbilities"), p.get("RememberObjects")
        if st and "," not in st and "AdjustLandPlays$" in self.svars.get(st, "") and "Triggers" not in p:
            s = P(self.svars[st]); s.need("Mode", "Continuous"); s.need("Affected", "You"); s.need("EffectZone", "Command"); n = s.take("AdjustLandPlays"); s.done("effect"); p.take("Name")
            return [{"do": "more_lands", **({"n": self.num(n, c)} if n != "1" else {})}]
        p.need("ExileOnMoved", "Battlefield"); p.need("ForgetOnMoved", "Battlefield")
        if not st or "," in st: raise Refuse("effect Effect", p.line)
        s = P(self.svars[st])
        m = s.take("Mode")
        s.need("EffectZone", "Command")
        who = s.take("ValidAttacker") if m == "CantBlockBy" else s.take("ValidCard") if m == "CantBlock" else None
        kw = {"CantBlockBy": "unblockable", "CantBlock": "cant_block"}.get(m)
        if not kw: raise Refuse("effect Effect", f"{m}: {p.line}")
        s.done("effect")
        if "IsRemembered" not in (who or ""):
            f = self.filt(who or "Creature")
            if m == "CantBlock": return [{"do": "no_block", "f": f}]
            return [{"do": "pump", "kw": kw, "to": "each " + f}]
        if "ValidTgts" in p:
            also = []
            # ("this and up to one other target creature")
            if rem == "Self & Targeted" and p["ValidTgts"].startswith("Creature"): also = [{"do": "pump", "kw": kw}]; p["ValidTgts"] = p["ValidTgts"] if "Other" in p["ValidTgts"] else join_other(p["ValidTgts"])
            elif rem not in (None, "Targeted"): raise Refuse("effect Effect", p.line)
            return also + self.on_thing(p, c, lambda w: [{"do": "pump", "kw": kw, "to": w}], m == "CantBlock")
        w = self.thing(rem, c)
        return [{"do": "pump", "kw": kw, **({"to": w} if w != "self" else {})}]
