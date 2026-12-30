"""Targets, moves between zones, choices: one move with all its parts in place of pairs of zones, cards and players chosen into a set (engine: src/moves.rs). See tools/from_forge.py.
This class comes into play on the second try only (`General` in tools/from_forge.py): a card that the plain converter takes is never read by it, so its entry stays as it is.

Most methods here ask the older ones first (`older`: as if nobody had asked if they refuse) and then say it in the general form: `move` for cards that aren't on the battlefield."""
import copy, json, re

from from_forge import P, Num, Refuse, SAYS, TYPES, KEYWORDS, join

ZONES = {"Graveyard": "graveyard", "Hand": "hand", "Exile": "exile", "Library": "library"}
OWN = r"\b(YouOwn|YouCtrl)\b"
THEIRS = r"\b(OppOwn|OppCtrl|YouDontOwn|YouDontCtrl)\b"
IT = {"Targeted", "ParentTarget", "ThisTargetedCard", "Remembered", "RememberedLKI", "RememberedCard", "TriggeredCard", "TriggeredCardLKICopy", "TriggeredNewCard", "TriggeredNewCardLKICopy", "DelayTriggerRemembered", "DelayTriggerRememberedLKI"}


class Moves:
    def older(self, fn, p, c):
        """What the older parts make of it, if they understand all of it; None otherwise, with everything as it was."""
        k = set(p.used), dict(p), dict(vars(c)), copy.deepcopy(self.e), list(self.play), dict(self.svars), dict(self.lib.new)
        hard, self.hard = getattr(self, "hard", 0), 1
        mine = {x: getattr(self, x) for x in ("charge", "also", "skip", "next_", "watching", "about", "word", "attacking", "own_size") if x in self.__dict__}
        try:
            fx = fn(p, c)
            if any(x not in p.used and x not in SAYS for x in p): raise Refuse("left over")
            if fx is None: raise Refuse("nothing")
            return fx
        except (Refuse, TypeError, KeyError, ValueError, AttributeError, IndexError):
            p.used, own = k[0], k[1]
            p.clear(); p.update(own); vars(c).clear(); vars(c).update(k[2])
            self.e.clear(); self.e.update(k[3]); self.play[:] = k[4]; self.svars = k[5]; self.lib.new = k[6]
            for x in ("charge", "also", "skip", "next_", "watching", "about", "word", "attacking", "own_size"):
                if x in mine: setattr(self, x, mine[x])
                elif x in self.__dict__: delattr(self, x)
            return None
        finally: self.hard = hard

    def target(self, p, each=False):
        """(One target for each opponent: also "artifact or enchantment that player controls".)"""
        v, hi, lo = p.get("ValidTgts"), p.get("TargetMax"), p.get("TargetMin") or "1"
        if each and v and "," in v and p.get("TargetsForEachPlayer") == "True" and hi in self.svars and self.svars[hi] == "PlayerCountOpponents$Amount" and lo in ("0", hi) and all(re.search(r"\b(OppCtrl|YouDontCtrl|OppOwn|YouDontOwn)\b", x) for x in v.split(",")):
            for k in ("ValidTgts", "TargetMin", "TargetMax", "TargetsForEachPlayer"): p.take(k)
            return {"f": v, "min": 0 if lo == "0" else 1, "max": 1, "each": True}
        return super().target(p, each)
    # ---- one move with all its parts
    def goal(self, p, to, c):
        """Where the cards go, and as what: the fields of `move`."""
        e = {}
        if to == "Library":
            pos, sh = p.take("LibraryPosition"), p.take("Shuffle")
            p.take("RandomOrder"); p.take("Reorder")
            if sh == "True" and pos is None: e["to"] = "shuffle"
            elif sh in (None, "False", "True") and pos in (None, "0"): e["to"] = "top"
            elif pos == "-1": e["to"] = "bottom"
            elif pos == "2": e["to"] = "third"
            else: raise Refuse("place in the library", p.line)
            if sh == "True" and e["to"] != "shuffle" and "Library" not in (p.get("Origin") or ""): raise Refuse("place in the library", p.line)
        else:
            if to not in ("Battlefield", "Hand", "Exile", "Graveyard", "Stay"): raise Refuse("place", str(to))
            e["to"] = to.lower()
            if to == "Exile" and self.keeps(): e["to"] = "kept"
        if to == "Exile":
            if p.take("ExileFaceDown"): self.says("exiled face down: nobody forgets here what it is")
        if to == "Battlefield":
            if p.take("Tapped") == "True": e["tapped"] = True
            if (a := p.take("Attacking")):
                if a != "True" or c.event not in ("attack_self", "attack", "attack_with"): raise Refuse("place", p.line)
                e["attacking"] = True
            k, n = p.take("WithCountersType"), p.take("WithCountersAmount") or "1"
            fx = []
            if k in ("P1P1", "M1M1"): e["counters"] = self.expr(n, c).times(1 if k == "P1P1" else -1).out()
            elif k == "FINALITY" and n == "1": e["finality"] = True
            elif k and k.replace(" ", "_").lower() in KEYWORDS and n == "1": fx.append({"do": "keyword_counter", "kw": k.replace(" ", "_").lower(), "to": "it"})
            elif k: raise Refuse("counters", p.line)
            self.also = p.take("StaticEffect")
            if self.also: fx += self.turned_into()
            if fx: e["fx"] = fx
        return e
    def keeps(self):
        """Does the card ask later which cards were exiled with it?"""
        r = self.permanent and bool(re.search(r"\bExiledWith(Source)?\b", self.text))
        # (what returns by itself is kept in another place)
        if r and ("UntilHostLeavesPlay" in self.text or re.search(r"Exile<|ExileFrom|Dig\w* \|.*Exile", self.text)): raise Refuse("exiled with it", "in two ways")
        # (delve, a price: what isn't one of these effects)
        if r and ("Destination$ Exile" not in self.text or "Delve" in self.k): raise Refuse("exiled with it", "by something else")
        return r
    def bare(self, v):
        """The filter without whose the cards are, and whose: you, opps, players."""
        a = v.split(",")
        own, other = [bool(re.search(OWN, x)) for x in a], [bool(re.search(THEIRS, x)) for x in a]
        if any(own) and not all(own) or any(other) and not all(other): raise Refuse("whose cards", v)
        w = re.sub(r"\+?(YouOwn|YouCtrl|OppOwn|OppCtrl|YouDontOwn|YouDontCtrl)\b", "", v).replace(".+", ".").replace(".,", ",").rstrip(".")
        return w, "you" if own[0] else "opps" if other[0] else None
    def cards(self, v, zones):
        """A filter for cards in these zones."""
        w, who = self.bare(v)
        if any("ExiledWithSource" in x for x in w.split(",")): w = re.sub(r"\+?ExiledWithSource", "", w).replace(".+", ".").replace(".,", ",").rstrip(".")
        f = self.filt(w, zones[0] if len(zones) == 1 else "graveyard")
        if re.search(r"[~{]x\b|mv<=x", f) and "library" not in zones: pass
        return ({} if f == "any" else {"f": f}), who
    def said(self): return self.head.get("Oracle", "")
    def x_ChangeZone(self, p, c):
        # ("return it to your hand; to the battlefield instead if ...": it is chosen, and then something happens to it)
        aside = "ValidTgts" in p and not self.is_player(p["ValidTgts"]) and p.get("Origin") in ZONES and any(k.startswith("Condition") for k in p) and re.search(r"\b(Targeted|ParentTarget)", self.rest_text(self.next_ or ""))
        if aside:
            q = P(" | ".join(f"{k}$ {v}" for k, v in p.items() if k in ("ValidTgts", "TargetMin", "TargetMax", "Origin")) + " | Destination$ Stay")
            for k in ("ValidTgts", "TargetMin", "TargetMax", "Hidden"): p.take(k)
            fx = self.move(q, c); q.done("target")
            was = c.hole, c.each; c.it = "target"
            fx[0]["fx"] += self.move(self.known_card(p), c); c.hole, c.each = was
            return fx
        # (what the card asks for later has to be told apart from what else lies in exile)
        self.single = False
        r = self.older(super().x_ChangeZone, p, c) if not (self.keeps() and p.get("Destination") == "Exile") else None
        return r if r is not None else self.move(p, c)
    def known_card(self, p):
        """The same line about the card that has been chosen."""
        for k in ("ValidTgts", "TargetMin", "TargetMax"): p.pop(k, None)
        p["Defined"] = "Targeted"
        return p
    def parcel(self, p, s, t, c):
        for k in ("Origin", "Destination", "Reveal", "RememberChanged", "Mandatory", "NoLooking"): p.take(k)
        if p.take("Shuffle") != "False" or p.get("ValidTgts"): return None
        e = {"do": "parcel", "f": self.filt(p.take("ChangeType") or "Card", "library"), "n": self.num(p.take("ChangeNum") or "1", c)}
        if p.take("DifferentNames"): e["unlike"] = True
        who = s.take("Chooser")
        if s.take("ValidTgts") == "Opponent" and who == "Targeted" or who == "Opponent": pass
        elif who in (None, "You"): e["mine"] = True
        else: return None
        for k in ("DB", "DefinedPlayer", "NoLooking", "Hidden", "Origin", "ChangeType", "Mandatory", "Shuffle", "SubAbility", "ForgetChanged"): s.take(k)
        n, a = s.take("ChangeNum") or "1", s.take("Destination")
        if s.take("Tapped") == "True" and a == "Battlefield": e["tapped"] = True
        if not n.isdigit() or t.take("DB") not in ("ChangeZoneAll", "ChangeZone") or "Card.IsRemembered" != t.take("ChangeType") and t.take("Defined") != "Remembered" or t.take("Origin") != "Library": return None
        b = t.take("Destination"); t.take("Shuffle"); m = t.take("ChangeNum"); nxt = t.take("SubAbility"); t.take("Mandatory"); t.take("NoLooking"); t.take("Hidden")
        place = {"Hand": "hand", "Graveyard": "graveyard", "Battlefield": "battlefield"}
        if a not in place or b not in place or b == "Battlefield" or m and int(m) + int(n) < (e["n"] if isinstance(e["n"], int) else 99): return None
        p.done("ChangeZone"); s.done("ChangeZone"); t.done("ChangeZone")
        return [e | {"take": int(n), "first": place[a], "rest": place[b]}] + self.after(nxt, c)
    def x_Shuffle(self, p, c):
        if self.players(p.take("Defined"), c) != "you": raise Refuse("effect Shuffle", p.line)
        p.take("Optional")
        return [{"do": "move", "from": "library", "n": 0, "to": "shuffle"}]
    def x_Proliferate(self, p, c):
        n = self.num(p.take("Amount") or "1", c)
        return [{"do": "proliferate"}] * n if isinstance(n, int) else [{"do": "times", "n": n, "fx": [{"do": "proliferate"}]}]
    def x_Goad(self, p, c):
        r = self.older(super().x_Goad, p, c)
        return r if r is not None else self.on_thing(p, c, lambda w: [{"do": "goads", "to": w}], True)
    def x_ChooseType(self, p, c):
        """The deck's own type, as everywhere."""
        if p.take("Type") != "Creature" or self.players(p.take("Defined"), c) != "you" or set(p) & {"ValidTgts", "InvalidTypes", "Amount", "AtRandom"}: raise Refuse("effect ChooseType", p.line)
        self.says("the creature type is always the deck's own")
        return []
    def x_ChoosePlayer(self, p, c):
        """"Choose an opponent": as a target, though it isn't one."""
        ch = p.take("Choices"); p.take("Protect")
        if self.players(p.take("Defined"), c) != "you" or ch not in ("Player.Opponent", "Opponent", "Player", None, "Player.Other") or set(p) & {"Random", "ValidTgts", "Optional"} or not self.next_: raise Refuse("effect ChoosePlayer", p.line)
        k = c.but(that="target"); k.was = c.that
        was, self.elected = self.elected, True
        try: fx = self.run(self.next_, k)
        finally: self.elected = was
        self.skip = True
        self.e["note"] = "; ".join(x for x in (self.e.get("note"), "the player is chosen as if by a target") if x)
        return [{"do": "target_player", **({"opp": True} if ch and "Opp" in ch or ch == "Player.Other" else {}), "fx": fx}]
    elected = False
    def players(self, d, c):
        if self.elected and d in ("ChosenPlayer", "Player.Chosen", "Chosen"): return "that_player"
        return super().players(d, c)
    def x_Token(self, p, c):
        """An Aura token (a Role) on a creature."""
        on = p.get("AttachedTo")
        if on is None: return super().x_Token(p, c)
        p.take("AttachedTo"); s = p.take("TokenScript")
        if p.take("TokenAmount") not in (None, "1") or p.take("TokenOwner") not in (None, "You") or "," in s: raise Refuse("token", p.line)
        name = self.lib.token(s)
        if "ValidTgts" in p: return self.on_thing(p, c, lambda w: [{"do": "dress", "name": name, "to": w}], "cursed" in s)
        return [{"do": "dress", "name": name, "to": self.thing(on, c)}]
    def x_ExchangeControl(self, p, c):
        t, d = self.target(p), p.take("Defined")
        if not t or self.is_player(t["f"]): raise Refuse("effect ExchangeControl", p.line)
        e = {"do": "trade", "f": self.filt(t["f"])}
        if d == "Self" and t["max"] == 1 and t["min"] == 1: return [e | {"itself": True}]
        if d is None and t["max"] == t["min"] == 2: return [e]
        raise Refuse("effect ExchangeControl", p.line)
    def moves(self, api, books, p, sub, c):
        """(One card that has moved is "it", also for what happens later in the turn: no set is needed.)"""
        t = re.sub(r"(Clear|Forget)\w+\$ \w+", "", self.rest_text(sub))
        if api == "ChangeZone" and self.single and "RememberChanged" in books and c.it in ("target", "it") and not c.each and re.search(r"\bRemembered|DelayTriggerRemembered", t) and not re.search(r"IsRemembered|Remembered(LKI)?\$(Amount|Valid)|Count\$Remembered", t + "".join(self.svars.get(w, "") for w in re.findall(r"\$ (\w+)", t))) and not self.asks_whether(sub): return None
        return super().moves(api, books, p, sub, c)
    single = False
    # ---- exiled and returned
    def known_chain(self, api, p, sub, c):
        s = P(self.svars[sub]) if sub in self.svars else None
        # the back face that exiles itself and returns with its front
        if api == "ChangeZone" and p.get("Origin") == "Battlefield" and p.get("Destination") == "Exile" and s and self.other_face and self.head.get("ManaCost", "no cost") == "no cost" and p.get("Defined", "Self") == "Self" and "ValidTgts" not in p \
           and s.get("DB") == "ChangeZone" and s.get("Origin") == "Exile" and s.get("Destination") == "Battlefield" and s.get("Defined") in ("Remembered", "Self", "RememberedLKI", "CorrectedSelf") and "Transformed" not in s:
            for k in ("Origin", "Destination", "Defined", "RememberChanged", "ForgetOtherRemembered"): p.take(k); s.take(k)
            s.take("DB"); s.take("GainControl"); self.tidy(s.take("SubAbility"))
            cond = self.conds(p, "Condition", c)
            p.done("ChangeZone"); s.done("ChangeZone")
            fx = [{"do": "flip_over", "name": self.other_face}]
            return [{"do": "if", "c": cond, "then": fx}] if cond else fx
        if api == "ChangeZone" and p.get("Origin") == "Battlefield" and p.get("Destination") == "Exile" and s and "Duration" not in p and "ValidTgts" in p and not self.is_player(p["ValidTgts"]):
            back = s.get("DB") == "ChangeZone" and s.get("Destination") == "Battlefield" and s.get("Origin") in ("All", "Exile") and s.get("Defined") in IT
            later = s.get("DB") == "DelayedTrigger" and s.get("Mode") == "Phase" and s.get("Phase") == "End of Turn" and s.get("RememberObjects") in ("RememberedLKI", "Remembered", "Targeted") and s.get("ValidPlayer") in (None, "Player")
            if back or later and "Destination$ Battlefield" in self.svars.get(s.get("Execute"), ""): return self.flick(p, s, c, later)
        if s and api == "LoseLife" and s.get("DB") == "GainLife" and s.get("LifeAmount") == "AFLifeLost" and s.get("Defined") == "TriggeredCardController" and c.itself: self.svars[sub] = self.svars[sub].replace("TriggeredCardController", "You")
        # (what isn't followed by the leave to play them: they are only exiled)
        if api == "Dig" and p.get("DestinationZone") == "Exile" and p.get("ChangeNum") == "All" and (not s or s.get("DB") not in ("Effect", "Play", "ChooseCard") and not re.search("MayPlay|DB\\$ (Play|Effect)", self.rest_text(sub))): return None
        if api == "ChangeZoneAll" and p.get("Origin") != "Battlefield": return None
        # "discard up to two cards, then draw that many"
        if s and api == "Discard" and "RememberDiscarded" in p and s.get("DB") == "Draw" and self.svars.get(s.get("NumCards") or "") == "Remembered$Amount" and p.get("Mode") == "TgtChoose" and self.players(p.get("Defined"), c) == "you" and s.get("Defined") in (None, "You") and not any(k.startswith("Condition") for k in [*p, *s]) and (p.get("AnyNumber") == "True" or p.get("Optional") == "True" and (p.get("NumCards") or "").isdigit()):
            n = 99 if p.get("AnyNumber") == "True" else int(p["NumCards"])
            for k in ("AnyNumber", "Optional", "NumCards", "Mode", "Defined"): p.take(k)
            for k in ("DB", "NumCards", "Defined"): s.take(k)
            nxt = s.take("SubAbility"); p.done("Discard"); s.done("Draw")
            return [{"do": "loot", "n": n}] + self.after(nxt, c)
        # "search for four cards, an opponent chooses two of them"
        if s and api == "ChangeZone" and p.get("Origin") == "Library" and p.get("Destination") == "Library" and s.get("DB") == "ChangeZone" and s.get("ChangeType") == "Card.IsRemembered" and s.get("SubAbility") in self.svars and (r := self.parcel(p, s, P(self.svars[s["SubAbility"]]), c)): return r
        if api == "GainControl" and p.get("LoseControl") == "EOT":
            q = P(p.line); old = self.older(lambda a, b: super(Moves, self).borrow(a, sub, b), q, c)
            if old is None: return None
            for k in list(p): p.take(k)
            return old
        return super().known_chain(api, p, sub, c)
    def flick(self, p, s, c, later):
        """Exiled, and back at once or at the next end step, perhaps changed."""
        for k in ("Origin", "Destination", "RememberLKI", "Mandatory"): p.take(k)
        q, nxt = s, s.take("SubAbility")
        if later:
            for k in ("DB", "Mode", "Phase", "RememberObjects", "ValidPlayer"): s.take(k)
            q = P(self.svars[s.take("Execute")]); s.done("DelayedTrigger"); self.tidy(q.take("SubAbility"))
            if q.get("Defined") not in ("DelayTriggerRememberedLKI", "DelayTriggerRemembered"): raise Refuse("flicker", q.line)
        if any(k.startswith("Condition") for k in q): raise Refuse("flicker", q.line)
        q.take("DB"); q.take("Origin"); q.take("Defined"); to = q.take("Destination"); gain = q.take("GainControl")
        for k in ("Imprint", "RememberChanged", "ForgetOtherRemembered", "ForgetChanged"): q.take(k)
        if gain not in (None, "True", "You"): raise Refuse("whose control", q.line)
        if p.take("TargetsWithDifferentControllers"): raise Refuse("number of targets", p.line)
        t = self.target(p, each=True); cond = self.conds(p, "Condition", c)
        may = p.take("Optional") == "True" or p.take("OptionalDecider") == "You"
        f = self.filt(t["f"]); g = self.goal(q, to, c); q.done("ChangeZone"); p.done("ChangeZone")
        if "n" in t or t.get("each") and (later or may): raise Refuse("number of targets", p.line)
        more = {k: v for k, v in g.items() if k != "to"}
        about = bool(nxt) and re.search(r"\b(Targeted|ParentTarget|Remembered\w*|Imprinted)\b", re.sub(r"(Clear|Forget)\w+\$ \w+", "", self.rest_text(nxt)))
        if not more and not about and not t.get("each"):
            e = {"do": "flicker", "f": f, **({"n": t["max"]} if t["max"] > 1 else {})}
            if t["min"] == 0 or may: e["may"] = True
            elif t["max"] > 1 and t["min"] == t["max"]: e["exact"] = True
            if gain: e["under_you"] = True
            if later: e["later"] = True
            if "you" not in f.split(): self.says("never aimed at what somebody else controls")
            fx = [e]; rest = self.after(nxt, c)
        else:
            if t["max"] != 1 and not t.get("each"): raise Refuse("number of targets", p.line)
            back = {"do": "move", "from": "exile", "card": "it", **({} if gain else {"theirs": True}), **g}
            inner = [{"do": "remove", "how": "exile", "to": "it"}, {"do": "later", "at": "end", "fx": [back]} if later else back]
            rest = []
            if about:
                c.it, c.mem = "target", "target"
                if not self.all_about(nxt, r"\b(Targeted|ParentTarget|Remembered|Imprinted)\w*") or later: raise Refuse("a later part about the target", p.line)
                inner += self.run(nxt, c)
            else: rest = self.after(nxt, c)
            if t.get("each"): raise Refuse("number of targets", p.line)
            fx = [{"do": "aim", "f": f, **({"own": True} if "opp" not in f.split() else {}), **({"may": True} if t["min"] == 0 or may else {}), "fx": inner}]
        if cond: fx = [{"do": "if", "c": cond, "then": fx}]
        return fx + rest
    def x_Pump(self, p, c):
        if p.get("TgtZone") in ZONES and "ValidTgts" in p and not (set(p) & {"NumAtt", "NumDef", "KW", "Defined", "Duration"}): return self.pick_card(p, c)
        return super().x_Pump(p, c)
    def x_TargetOnly(self, p, c): return self.x_Pump(p, c)
    def pick_card(self, p, c):
        """A card that is only chosen: what happens to it comes later."""
        if "ValidTgts" in self.rest_text(self.next_ or ""): raise Refuse("a later part about several targets", p.line)
        p["Origin"], p["Destination"] = p.get("TgtZone"), "Stay"
        return self.move(p, c)
    # ---- a target is chosen before the price is paid
    def ability(self, p):
        # (boast: only if it attacked this turn, and once)
        if p.get("Boast") == "True" and "IsPresent" not in p and "ActivationLimit" not in p: p.pop("Boast"); p["IsPresent"] = "Card.Self+attackedThisTurn"; p["ActivationLimit"] = "1"
        return super().ability(p)
    def feeds(self, cost, fx):
        try: return super().feeds(cost, fx)
        except Refuse as x:
            if x.what != "a target that the cost supplies": raise
        # (dice: the numbers beside the effects)
        except AttributeError:
            if '"roll"' not in json.dumps(fx): raise
            return super().feeds(cost, [y for x in fx for y in ([z for _, l in x["of"] for z in l] if x.get("do") == "roll" else [x])])
        def old(l):
            for x in l:
                if isinstance(x, dict):
                    if x.get("do") in ("recover", "regrow", "raise", "raise_tapped", "recall", "revive", "exile_from_graveyard"): self.as_move(x)
                    for v in x.values():
                        if isinstance(v, list): old(v)
                elif isinstance(x, list): old(x)
        old(fx)
        super().feeds(cost, fx)
    def as_move(self, x):
        """One of the older effects that return a card, as a move."""
        do, e = x["do"], {"do": "move", "from": "graveyard", "aim": True}
        if set(x) - {"do", "f", "n", "to", "counters", "whose", "tapped", "haste", "until", "may", "not_src"}: raise Refuse("a target that the cost supplies", str(x))
        to = {"recover": "hand", "recall": "top", "exile_from_graveyard": "exile", "raise_tapped": "battlefield", "revive": "battlefield"}.get(do) or x.get("to", "hand")
        for k in ("f", "n", "whose", "tapped", "haste", "until", "may", "counters"):
            if k in x: e[k] = x[k]
        if do == "exile_from_graveyard": e["whose"] = "players"
        if do == "raise_tapped": e["tapped"] = True
        if e.get("f") == "any": del e["f"]
        x.clear(); x.update(e | {"to": to})
    def x_ImmediateTrigger(self, p, c):
        """("When you do": its targets are chosen then.)"""
        fx = super().x_ImmediateTrigger(p, c)
        for x in fx:
            if x.get("do") == "move": x["_now"] = True
        return fx
    def move(self, p, c):
        a, b = p.take("Origin"), p.take("Destination")
        if "Battlefield" in (a or "").split(","): return self.from_battlefield(p, c, a, b)
        if p.get("Duration") or not b: raise Refuse(f"from {a} to {b}", p.line)
        v, d, ty = p.get("ValidTgts"), p.get("Defined"), p.get("ChangeType")
        # cards of a player who is the target
        if v and self.is_player(v): return self.of_target_player(p, c, a, b)
        zones = [ZONES[x] for x in (a or "All").split(",") if x in ZONES] if a not in (None, "All") else ["graveyard", "exile", "hand", "library"]
        if a not in (None, "All") and len(zones) != len(a.split(",")): raise Refuse(f"from {a} to {b}", p.line)
        p.take("Hidden"); p.take("NoLooking"); p.take("TgtZone")
        # (searched for in several zones: "your library and/or graveyard")
        if (o := p.take("OriginAlternative")):
            if a != "Library" or not ty or any(x not in ZONES for x in o.split(",")): raise Refuse(f"from {a} to {b}", p.line)
            p.take("AlternativeMessage"); p.take("OriginAlternativePresent"); zones += [ZONES[x] for x in o.split(",")]
        if p.get("ChangeType") is None and not v and not d and a in ("Hand", "Library"): ty = p["ChangeType"] = "Card"
        elif ty is None and not v: p.need("ChangeNum", "1")
        if "ExiledWithSource" in (ty or v or "") and zones == ["exile"]: self.keeps()
        if "ExiledWithSource" in (ty or v or "") and zones == ["exile"]: zones = ["kept"]
        if d == "ExiledWith" and zones == ["exile"]: zones, d, ty, p["ChangeType"], p["ChangeNum"], p["Mandatory"] = ["kept"], None, "Card", "Card", "99", "True"; p["Defined"] = "You"
        if d == "TopOfLibrary" and c.it == "it": d = p["Defined"] = "Remembered"
        e = {"do": "move", "from": " ".join(zones)}
        g = self.goal(p, b, c); fx = g.pop("fx", [])
        gain = p.take("GainControl")
        if gain not in (None, "True", "You"): raise Refuse("whose control", p.line)
        # ("you may" stands around the whole effect: `chain`)
        opt = False
        if v:
            t = self.target(p, each=True)
            f, who = self.cards(t["f"], zones); e |= f
            if (w := p.take("TargetsWithDefinedController")): who = self.players(w, c)
            # (some scripts forget to say whose graveyard, where the text does)
            if who is None and zones == ["graveyard"] and re.search(r"from your graveyard", self.said()) and not re.search(r"from (a|any|an opponent's|target [^.]*) graveyard|graveyards", self.said()): who = "you"
            who = who or "players"
            if p.take("Defined") not in (None, "Targeted"): raise Refuse("target", p.line)
            if (m := p.take("MaxTotalTargetCMC")): e["sum"] = self.num(m, c)
            if t.get("each"): e["each"] = True
            elif "n" in t: e["n"] = t["n"]
            elif t["max"] != 1: e["n"] = t["max"]
            if t["min"] == 0 or opt: e["may"] = True
            elif t["max"] > 1 and t["min"] != t["max"]:
                # ("one, two or three": one has to be there)
                if zones != ["graveyard"] or not c.spell or who not in ("you", "opps", "players"): raise Refuse("number of targets", p.line)
                e["may"] = True; self.e["needs"] = f"{ {'you': 'gy', 'opps': 'oppgy', 'players': 'allgy'}[who]}#{e.get('f', 'any')} >= {t['min']}"
            e["aim"] = True
            if who != "you": e["whose"] = who
            if who in ("opps", "players") and zones == ["graveyard"] and t["max"] != 1 and not t.get("each") and re.search(r"cards (with [^.]*)?(from|in) (an opponent's|a single) graveyard", self.said()):
                e["single"] = True
                if not e.get("may") and not isinstance(e.get("n", 1), int): raise Refuse("number of targets", p.line)
            c.it, c.hole = "target", fx
            c.each = t["max"] != 1 or "n" in t or bool(t.get("each"))
        elif ty:
            if d and p.get("DefinedPlayer"): raise Refuse("whose cards", p.line)
            of = p.take("DefinedPlayer") or p.take("Defined"); p.take("Defined")
            who = self.players(of, c)
            p.take("ChangeType")
            n = p.take("ChangeNum") or "1"
            known = bool(c.moved) and "IsRemembered" in ty
            f, own = self.cards(ty, zones); e |= f
            if zones == ["kept"] and not own: own = "kept"
            if zones == ["kept"] and n == "99" : n = "1"; e["every"] = True
            if own == "opps" and who == "you": who = "opps"
            elif own == "opps": raise Refuse("whose cards", p.line)
            # (the script needn't say whose graveyard; the text does)
            elif who == "you" and own is None and "hand" not in zones and "library" not in zones and not known and re.search(r"from (a|any|all|each) (single )?(player's )?graveyards?|in (a|any|all|each) (player's )?graveyards?|cards? from (a|any) graveyard", self.said()): raise Refuse("whose cards", p.line)
            if own == "kept": e["whose"] = who = "players"
            elif who != "you":
                e["whose"] = who
                if who in ("players", "opps") and own != "opps": e["each"] = True; e["by"] = "that_player"
                elif who == "that_player": e["by"] = "that_player"
                elif own != "opps": raise Refuse("whose cards", p.line)
            if (ch := p.take("Chooser")):
                w = self.players(ch, c)
                if w == "you": e.pop("by", None)
                elif w == "that_player": e["by"] = w
                else: raise Refuse("who chooses", p.line)
            if p.take("AtRandom") == "True": e["random"] = True; e.pop("by", None)
            must = p.take("Mandatory") == "True"
            # (only a library may be searched in vain: the text says who may leave it)
            if not set(zones) - {"graveyard", "hand"} and not re.search(r"\bmay\b|\bup to\b|any number|\bunless\b|\bif you do\b", self.head.get("Oracle", ""), re.I): must = True
            if p.take("DifferentNames"): e["unlike"] = True
            p.take("NoShuffle")
            n = self.num(n, c)
            if n != 1: e["n"] = n
            if n in ("hand", "gy#any") or n == "#" + self.filt("Card") or isinstance(n, str) and re.fullmatch(r"(hand|gy)#.*", n): e.pop("n"); e["n"] = 99; self.any_number = True
            if opt or not must and not e.get("random"): e["may"] = True
            if p.take("ShuffleNonMandatory"): pass
            if set(zones) == {"library"} and "each" in e: e["whose"] = who
            if n == 1 and "each" not in e: c.it = "it"
        else:
            # cards that are known
            p.take("Defined")
            if d in (None, "Self"): e["card"] = "self"
            elif d in IT:
                try: w = self.thing(d, c)
                except Refuse:
                    if d in ("TriggeredCard", "TriggeredCardLKICopy", "TriggeredNewCardLKICopy", "TriggeredNewCard") and c.it == "event": w = "it"
                    elif d in ("Remembered", "RememberedLKI", "RememberedCard") and c.moved: w = "each moved"
                    else: raise
                e["card"] = w
            elif d in ("Valid Card.Self & ValidGraveyard Card.YouOwn",) and e["from"] == "graveyard exile hand library" and g["to"] == "shuffle":
                return [{"do": "remove", "how": "tuck", "to": "self"}, {"do": "move", "from": "graveyard", "every": True, "to": "shuffle"}]
            else: raise Refuse("what", str(d))
            who = "you" if e["card"] == "self" else "its"
            if opt: e["may"] = True
            if c.it not in ("target", "event") or e["card"] == "it": pass
        # (itself: to its owner where the text says so; whoever had it as it died isn't always the owner)
        if g["to"] == "battlefield" and not gain and (who != "you" or re.search(r"under (its|their) owner", self.said())): e["theirs"] = True
        e |= g
        e["fx"] = fx
        self.single = not (set(e) & {"every", "each"}) and e.get("n", 1) == 1 and e.get("card") in (None, "it", "self")
        # (what follows speaks of the card that has moved, not of the target: it needn't stand inside)
        if self.single and v and not re.search(r"\b(Targeted|ParentTarget)", self.rest_text(self.next_ or "")): c.hole = None
        return [e]
    def of_target_player(self, p, c, a, b):
        """"Search target opponent's library", "target player puts a card from their hand ...": the player is the target, and then "that player"."""
        def inner(q, c2):
            for k in ("Origin", "Destination"): q[k] = {"Origin": a, "Destination": b}[k]; q.used.discard(k)
            if not q.get("DefinedPlayer"): q["DefinedPlayer"] = "Targeted"
            ch = q.get("Chooser")
            # (it is you who looks through it, unless the script says otherwise)
            if ch is None and "Library" in (a or "") or ch is None and q.get("Hidden") != "True": q["Chooser"] = "You"
            if q.get("Chooser") in ("Targeted", "ThisTargetedPlayer"): q["Chooser"] = "Targeted"
            q["ChangeType"] = re.sub(r"\+?\b(TargetedPlayerOwn|TargetedPlayerCtrl)\b", "", q.get("ChangeType") or "Card").rstrip(".").replace(".+", ".")
            return self.move(q, c2)
        r = self.aimed(p, c, inner)
        if r is None: raise Refuse("target", p.line)
        return r
    def from_battlefield(self, p, c, a, b):
        """Off the battlefield, in the ways that the older parts don't have."""
        if a != "Battlefield" or p.get("Duration"): raise Refuse(f"from {a} to {b}", p.line)
        how = {"Hand": "bounce", "Exile": "exile"}.get(b)
        if b == "Exile" and p.take("ExileFaceDown"): self.says("exiled face down: nobody forgets here what it is")
        if b == "Library":
            pos, sh = p.take("LibraryPosition"), p.take("Shuffle")
            how = "tuck" if sh == "True" and pos is None else {None: "top", "0": "top", "-1": "bottom", "2": "third"}.get(pos)
            if "AlternativeDestinationMessage" in p or not how or sh == "True" and how != "tuck": raise Refuse("place in the library", p.line)
        if not how: raise Refuse(f"from {a} to {b}", p.line)
        if "ValidTgts" in p or "ChangeType" not in p:
            if p.take("TargetsWithDifferentControllers"): raise Refuse("number of targets", p.line)
            fx = self.remove(how, p, c)
            if how == "exile" and self.keeps():
                keep = {"do": "move", "from": "exile", "card": "it", "to": "kept"}
                if c.hole is not None: c.hole.append(keep)
                elif len(fx) == 1 and fx[0]["do"] == "remove": fx.append(keep)
                elif len(fx) == 1 and fx[0]["do"] == "may": fx[0]["fx"].append(keep)
                else: raise Refuse("exiled with it", p.line)
            return fx
        # a permanent that its player chooses as it happens
        w = self.players(p.take("DefinedPlayer") or p.take("Defined"), c)
        f = self.filt(p.take("ChangeType")); n = p.take("ChangeNum") or "1"; must = p.take("Mandatory") == "True"; p.take("Hidden")
        ch = p.take("Chooser")
        if ch and self.players(ch, c) != w or w == "you" and n != "1" and not n.isdigit() or b == "Exile" and self.keeps(): raise Refuse("from Battlefield", p.line)
        if n != "1" or w != "you" or "you" not in f.split() or " | " in f:
            f = " | ".join(" ".join(x for x in a.split() if x != "you") or "permanent" for a in f.split(" | ")); m = self.num(n, c)
            return [{"do": "elect", "f": f, **({"who": w} if w != "you" else {}), **({"n": m} if m != 1 else {}), "least": m if must else 0, "own": True, "fx": [{"do": "remove", "how": how, "to": "each picked"}]}]
        fx = [{"do": "aim", "f": f, "own": True, "free": True, "fx": [{"do": "remove", "how": how, "to": "it"}], **({} if must else {"may": True})}]
        return fx if w == "you" else [{"do": "as", "who": w, "fx": fx}]

    def x_ChangeZoneAll(self, p, c):
        r = self.older(super().x_ChangeZoneAll, p, c) if not (self.keeps() and p.get("Destination") == "Exile") else None
        return r if r is not None else self.move_all(p, c)
    def move_all(self, p, c):
        a, b, v = p.take("Origin"), p.take("Destination"), p.take("ChangeType") or "Card"
        p.take("UseAllOriginZones")
        d = p.take("Defined") or p.take("DefinedPlayer")
        if p.get("ValidTgts"):
            if a == "Battlefield" or not self.is_player(p["ValidTgts"]): raise Refuse(f"all from {a} to {b}", p.line)
            def inner(q, c2):
                q["Origin"], q["Destination"], q["ChangeType"], q["Defined"] = a, b, re.sub(r"\+?\b(TargetedPlayerOwn|TargetedPlayerCtrl)\b", "", v).rstrip(".").replace(".+", "."), "Targeted"
                q.used -= {"Origin", "Destination", "ChangeType", "Defined"}
                return self.move_all(q, c2)
            return self.aimed(p, c, inner)
        if a == "Battlefield":
            if d: raise Refuse(f"all from {a} to {b}", p.line)
            how = {"Hand": "bounce", "Exile": "exile"}.get(b)
            if b == "Library":
                pos, sh = p.take("LibraryPosition"), p.take("Shuffle"); p.take("RandomOrder")
                how = "tuck" if sh == "True" and pos is None else {None: "top", "0": "top", "-1": "bottom"}.get(pos)
            if not how: raise Refuse(f"all from {a} to {b}", p.line)
            fx = [{"do": "remove", "how": how, "to": "each " + self.all(self.filt(v))}]
            return [{"do": "track", "to": "left", "fx": fx}, {"do": "move", "from": "exile", "card": "each moved", "to": "kept"}] if how == "exile" and self.keeps() else fx
        zones = [ZONES[x] for x in a.split(",") if x in ZONES]
        if len(zones) != len(a.split(",")): raise Refuse(f"all from {a} to {b}", p.line)
        e = {"do": "move", "from": " ".join(zones)}
        g = self.goal(p, b, c); fx = g.pop("fx", [])
        gain = p.take("GainControl")
        if gain not in (None, "True", "You"): raise Refuse("whose control", p.line)
        if "IsRemembered" in v and c.moved and not d:
            f = self.moved_f(self.bare(v)[0].replace("+IsRemembered", "").replace("IsRemembered", "").rstrip("."))
            e["card"] = "each " + ("moved" if f == "any" else " | ".join(join(x, "moved") for x in f.split(" | "))); who = "its"
        else:
            if "ExiledWithSource" in v and zones == ["exile"]: zones = ["kept"]; e["from"] = "kept"
            f, own = self.cards(v, zones); e |= f; e["every"] = True
            who = self.players(d, c) if d else own or "players"
            if d and own == "opps": raise Refuse("whose cards", p.line)
            if who != "you": e["whose"] = who
        if g["to"] == "battlefield" and not gain and who != "you": e["theirs"] = True
        return [e | g | ({"fx": fx} if fx else {})]

    # ---- control
    SPAN = {"EOT": "eot", "LeavesPlay": "gone", "LeavesPlay,LoseControl": "gone", "LoseControl,LeavesPlay": "gone", None: None}
    def x_GainControl(self, p, c):
        r = self.older(super().x_GainControl, p, c)
        if r is not None: return r
        lose, who, every = p.take("LoseControl"), p.take("NewController"), p.take("AllValid")
        if lose not in self.SPAN: raise Refuse("effect GainControl", f"LoseControl$ {lose}")
        e = {"do": "control", **({"until": self.SPAN[lose]} if lose else {})}
        if (who or "You") != "You": e["by"] = self.players(who, c)
        if p.take("Untap") == "True": e["untap"] = True
        if (k := p.take("AddKWs")): e["kw"] = self.keywords(k)
        if every:
            if re.search("TargetedPlayer|Remembered", every) and not self.of_that(every, c): raise Refuse("effect GainControl", p.line)
            if lose == "EOT" and c.spell: self.e["overrun"] = True
            return [{**e, "to": "each " + self.all(self.filt(every))}]
        fx = []; t = self.target(p, each=True)
        if t is None: return [{**e, "to": self.thing(p.take("Defined"), c)}]
        p.need("Defined", "Targeted")
        if self.is_player(t["f"]): raise Refuse("target", t["f"])
        f = self.filt(t["f"]); e["fx"] = fx
        c.it, c.hole = "target", fx
        if t.get("each"): c.each = True; return [{"do": "each_opp", "fx": [{**e, "to": "defending " + self.of_each(t), **({"may": True} if t["min"] == 0 else {})}]}]
        if (w := self.theirs(t["f"], c)): f = w
        # (in "to", "you" is the player)
        e["to"] = "permanent" if f == "any" else "permanent you" if f == "you" else f
        if t["max"] == 1: return [{**e, **({"may": True} if t["min"] == 0 else {})}]
        c.each = True
        return self.times([e], t)
    def x_GainControlVariant(self, p, c):
        if p.get("AllValid") != "Creature" or p.get("ChangeController") != "CardOwner": raise Refuse("effect GainControlVariant", p.line)
        p.take("AllValid"); p.take("ChangeController")
        return [{"do": "go_home"}]
    # ---- attaching, fighting
    def x_Attach(self, p, c):
        r = self.older(super().x_Attach, p, c)
        if r is not None: return r
        ob, d, ch = p.take("Object"), p.take("Defined"), p.take("Choices")
        t = self.target(p)
        # ("attach an Equipment you control to it", or "attach it to a creature you control": what isn't named is chosen)
        if ch and d and not ob: return [{"do": "fix", "what": self.filt(ch), "to": self.thing(d, c), "free": True}]
        # (what the text calls a target is one, whatever is chosen is not)
        free = {"free": True} if ch and not t else {}
        if ch: t = {"f": ch, "min": 1, "max": 1}
        if t and (t["max"] != 1 or self.is_player(t["f"])): raise Refuse("effect Attach", p.line)
        def what(x):
            if x in (None, "Self"): return "self"
            if x.startswith("Valid "): return "each " + self.filt(x[6:])
            if "Targeted" in x and t: return "target"
            return self.thing(x, c)
        may = {"may": True} if t and t["min"] == 0 else {}
        f = self.filt(t["f"]) if t else None
        if t and ob in ("ParentTarget",) and self.gear:
            # (the Equipment was chosen before it: both together)
            return [{"do": "fix", "what": self.gear, "to": f, **may, **free}]
        a, b = what(ob), what(d) if d else "target" if t else "self"
        if a == "target": a = f
        if b == "target": b = f
        if a.startswith("each ") and a != "each moved" or b.startswith("each ") and b != "each moved": raise Refuse("effect Attach", p.line)
        return [{"do": "fix", "what": a, "to": b, **may, **free}]
    gear = None
    def of_each(self, t): return super().of_each(t) or "permanent"
    def other_words(self, api, p, v, d, c):
        # ("each player may choose": who doesn't, chooses none)
        if api == "ChooseCard" and p.pop("Optional", None) == "True": p["MinAmount"] = "0"
        if v and d in ("ThisTargetedCard", "ThisTargetedPlayer"): p["Defined"] = "Targeted"
        # (damage that was dealt to its target is remembered)
        if api == "DealDamage" and not v and "RememberDamaged" in p and self.thing_or(d, c) == "it": p.pop("RememberDamaged"); c.mem = "target"
        # "that creature and all other creatures with the same name"
        for k in ("ValidCards", "ChangeType"):
            if (m := re.fullmatch(r"TargetedCard\.Self,(\w+)\.NotDefinedTargeted\+sharesNameWith Targeted|(\w+)\.TargetedCard\.Self,\w+\.NotDefinedTargeted\+sameName", p.get(k) or "")) and c.it == "target": p[k] = (m[1] or m[2]) + ".Namesake"
        if api == "DealDamage" and v and "Player" not in v and v != "Any" and "RememberDamaged" in p: p["RememberTargets"] = p.pop("RememberDamaged")
        # (the card on top that was looked at: what isn't put anywhere is still there)
        if api == "ChangeZone" and d in ("Remembered", "TopOfLibrary") and c.it == "it" and c.mem == "target":
            for k in ("ForgetChanged", "RememberChanged"): p.pop(k, None)
        # "deals damage to the player or planeswalker it's attacking"
        if d.startswith("TriggeredDefender.Opponent & Valid Planeswalker") and c.that == "event": p["Defined"] = "TriggeredDefendingPlayer"; self.says("a planeswalker that is attacked isn't dealt this damage, its controller is")
        if api in ("TargetOnly", "Pump") and v and self.is_player(v) and not (set(p) & {"NumAtt", "NumDef", "KW"}): return self.only_player(p, c)
        s = P(self.svars[p["SubAbility"]]) if p.get("SubAbility") in self.svars else None
        # "attach target Equipment you control to target creature you control"
        if api in ("Pump", "TargetOnly") and v and s and s.get("DB") == "Attach" and s.get("Object") == "ParentTarget" and s.get("ValidTgts") and (p.get("TargetMax") or "1") == "1" and not (set(p) & {"NumAtt", "NumDef", "KW"}):
            was, self.gear = self.gear, self.filt(v)
            try:
                for k in ("ValidTgts", "TargetMin", "TargetMax", "SubAbility", "TargetUnique"): p.take(k)
                name = p["SubAbility"]; q = P(self.svars[name]); nxt = q.get("SubAbility")
                if nxt and re.search("Targeted|ParentTarget", self.rest_text(nxt)): raise Refuse("a later part about the target", p.line)
                p.done(api) if False else None
                if p.get("TargetMin") == "0": q["TargetMin"] = "0"
                q.take("DB"); q.take("SubAbility"); r = self.x_Attach(q, c); q.done("Attach")
                self.seek = f"#{self.gear} >= 1"
                return r + (self.run(nxt, c) if nxt else [])
            finally: self.gear = was
        return super().other_words(api, p, v, d, c)
    def only_player(self, p, c):
        """A player who is only chosen: what happens comes later."""
        for k in ("DB", "SP", "AB", "IsCurse", "Duration"): p.take(k)
        sub = p.take("SubAbility"); cond = self.conds(p, "Condition", c)
        if cond or not sub: raise Refuse("target", p.line)
        fx = self.on_player(p, c, lambda w: []); hole = c.hole; p.done("Pump")
        if hole is None: raise Refuse("target", p.line)
        hole += self.run(sub, c); c.that = c.was
        return fx
    def x_Fight(self, p, c):
        r = self.older(super().x_Fight, p, c)
        if r is not None: return r
        t, d = self.target(p), p.take("Defined")
        if not t or t["max"] != 1 or self.is_player(t["f"]): raise Refuse("effect Fight", p.line)
        w = self.thing(d, c)
        e = {"do": "fight_it", "f": self.filt(t["f"]), **({"may": True} if t["min"] == 0 else {})}
        if w == "it": return [e]
        if w == "bearer": return [{"do": "for_all", "f": "creature bearer", "fx": [e]}]
        raise Refuse("effect Fight", p.line)
    # ---- cards from hands
    def x_Discard(self, p, c):
        r = self.older(super().x_Discard, p, c)
        if r is not None: return r
        mode = p.take("Mode"); n = self.num(p.take("NumCards") or "1", c); v = p.take("DiscardValid"); un = p.take("UnlessType")
        if un and mode == "TgtChoose":
            if self.players(p.take("Defined"), c) != "you" or not isinstance(n, int): raise Refuse("discard", p.line)
            return [{"do": "discard_unless", "n": n, "f": self.filt(un, "hand")}]
        if mode not in ("RevealYouChoose", "LookYouChoose", "Hand", "TgtChoose") or mode == "TgtChoose" and not v: raise Refuse("discard", str(mode))
        def make(w):
            e = {"do": "move", "from": "hand", **(self.cards(v, ["hand"])[0] if v else {}), **({"whose": w} if w != "you" else {}), "to": "discard"}
            if mode == "Hand": return [e | {"every": True}]
            if n != 1: e["n"] = n
            if mode == "TgtChoose":
                if w in ("players", "opps"): e["each"] = True
                if w != "you": e["by"] = "that_player"
            return [e]
        return self.on_player(p, c, make)
    # ---- the top of a library
    def x_Dig(self, p, c):
        r = self.older(super().x_Dig, p, c)
        if r is not None: return r
        if p.get("ValidTgts"):
            if not self.is_player(p["ValidTgts"]): raise Refuse("target", p["ValidTgts"])
            return self.aimed(p, c, self.dig_of) or self.no("target", p.line)
        return self.dig(p, c)
    def dig_of(self, q, c):
        q["Defined"] = "Targeted"
        return self.dig(q, c)
    def dig(self, p, c):
        n, k, v = self.num(p.take("DigNum"), c), p.take("ChangeNum") or "1", p.take("ChangeValid")
        a, b = p.take("DestinationZone") or "Hand", p.take("DestinationZone2") or "Library"
        l1, l2 = p.take("LibraryPosition"), p.take("LibraryPosition2")
        who = self.players(p.take("Defined"), c); opt = p.take("Optional") == "True"
        if p.take("ExileFaceDown"): self.says("exiled face down: nobody forgets here what it is")
        p.take("WithMayLook"); p.take("SkipReorder")
        place = lambda z, l, end: {"Library": {"0": "top", "-1": "bottom", None: end}.get(l) or self.no("place in the library", p.line), "Hand": "hand", "Graveyard": "graveyard", "Exile": "exile", "Battlefield": "battlefield"}.get(z) or self.no("dig", p.line)
        e = {"do": "move", "from": "library", "top": n, "to": place(a, l1, "bottom"), "rest": place(b, l2, "bottom")}
        if e["to"] == "battlefield" and p.take("Tapped") == "True": e["tapped"] = True
        if e["to"] == "battlefield" and p.take("GainControl") == "True": pass
        elif e["to"] == "battlefield" and who != "you": e["theirs"] = True
        if e["rest"] == "top":
            del e["rest"]
            if not self.svars.get(p.get("SubAbility") or "", "").startswith("DB$ Shuffle"): self.says("the others stay in the order they are in")
        if v:
            f = self.cards(v, ["library"])[0].get("f")
            if f: e["f"] = f.replace("mv<=x", "mv<={x}")
        if who != "you": e["whose"] = who
        if who in ("players", "opps"): e["each"] = True
        if k == "All": e["every"] = True
        elif k == "Any": e["may"] = True; e |= {"n": n} if n != 1 else {}
        elif (m := self.num(k, c)) != 1: e["n"] = m
        if k not in ("All", "Any") and opt: e["may"] = True
        if k == "All" and opt:
            if n != 1: raise Refuse("dig", p.line)
            del e["every"]; e["may"] = True
        if e.get("every") and "f" not in e: e.pop("rest", None)
        if n == 1 or k == "1" and "each" not in e: c.it = "it"
        return [e]
    def x_DigUntil(self, p, c):
        r = self.older(super().x_DigUntil, p, c)
        if r is not None: return r
        if p.get("ValidTgts"): return self.aimed(p, c, self.dig_until_of) or self.no("target", p.line)
        return self.dig_until(p, c)
    def dig_until_of(self, q, c):
        q["Defined"] = "Targeted"
        return self.dig_until(q, c)
    def dig_until(self, p, c):
        v, n = p.take("Valid") or "Card", self.num(p.take("Amount") or "1", c)
        a, b = p.take("FoundDestination"), p.take("RevealedDestination")
        l1, l2, sh = p.take("FoundLibraryPosition"), p.take("RevealedLibraryPosition"), p.take("Shuffle")
        opt, tap = p.take("OptionalFoundMove") == "True", p.take("Tapped") == "True"
        p.take("RevealRandomOrder"); gain = p.take("GainControl")
        who = self.players(p.take("Defined"), c)
        if l1 or not a and not b: raise Refuse("effect DigUntil", p.line)
        place = {"Graveyard": "graveyard", "Exile": "exile", "Hand": "hand", "Battlefield": "battlefield"}
        rest = place.get(b) if b != "Library" else "shuffle" if sh == "True" else "bottom" if l2 == "-1" else None
        # (without a place of its own the card goes with the others)
        to = place.get(a) or (rest if not a or a == b else None)
        if not to or not rest or rest == "battlefield": raise Refuse("effect DigUntil", p.line)
        e = {"do": "until", "f": self.cards(v, ["library"])[0].get("f", "any"), **({"n": n} if n != 1 else {}), "to": to, "rest": rest}
        if who != "you": e["whose"] = who
        if to == "battlefield" and tap: e["tapped"] = True
        if to == "battlefield" and not gain and who != "you": e["theirs"] = True
        if opt:
            if b == "Library" and not (l2 == "-1" or sh == "True"): raise Refuse("effect DigUntil", p.line)
            e["may"] = True
        if n == 1 and who not in ("players", "opps"): c.it = "it"
        return [e]
    def z_Stack(self, to, p, c):
        """"Shuffle this spell into its owner's library"."""
        if to == "Library" and c.spell and p.get("Defined") in (None, "Self", "Parent") and p.get("Shuffle") == "True" and "LibraryPosition" not in p and "ValidTgts" not in p and not any(k.startswith("Condition") for k in p):
            p.take("Defined"); p.take("Shuffle"); self.e["shuffled_back"] = True
            return []
        return super().z_Stack(to, p, c)
    def impulse(self, p, q, c):
        """What follows may ask which cards were exiled."""
        nxt = q.get("SubAbility")
        if not nxt or not re.search(r"\bRemembered|IsRemembered", re.sub(r"(Clear|Forget)\w+", "", self.rest_text(nxt))) or c.moved: return super().impulse(p, q, c)
        q.pop("SubAbility")
        fx = [{"do": "track", "to": "exile", "fx": super().impulse(p, q, c)}]
        c.moved = "exile"
        return fx + self.run(nxt, c)
    def x_Sacrifice(self, p, c):
        # (a creature that was cast from the graveyard has escaped)
        if p.get("ConditionNotPresent") == "Card.Self+escaped" and any(k.startswith("Escape:") for k in self.k):
            p.take("ConditionNotPresent"); self.says("cast from the graveyard in any way it has escaped")
            return [{"do": "if", "c": "not src_is from:graveyard", "then": super().x_Sacrifice(p, c)}]
        return super().x_Sacrifice(p, c)
    def x_PeekAndReveal(self, p, c):
        """The top card is looked at, and what follows is about it."""
        n, v = p.take("PeekAmount") or "1", p.take("RevealValid"); opt = p.take("RevealOptional") == "True"
        for k in ("NoPeek", "NoReveal", "RememberRevealed", "RememberPeeked", "ImprintRevealed"): p.take(k)
        rest = re.sub(r"(Clear|Forget)\w+\$ \w+", "", self.rest_text(self.next_ or ""))
        asked = re.search(r"\b(Remembered\w*|IsRemembered|Imprinted|IsImprinted)\b", rest)
        if not asked:
            # (what is only looked at tells nobody anything here)
            if "ValidTgts" in p: self.target(p)
            p.take("Defined"); self.says("what is only looked at is shown to nobody: neither the pilot nor a person learns it")
            return []
        if n != "1" or self.players(p.take("Defined"), c) != "you" or "ValidTgts" in p: raise Refuse("effect PeekAndReveal", p.line)
        e = {"do": "move", "from": "library", "top": 1, "to": "stay"}
        # "if it's a land card, you may put it into your hand. If you don't, you may put it into your graveyard"
        if "TopOfLibrary" in rest:
            q = P(self.svars[self.next_]); r = P(self.svars.get(q.get("SubAbility") or "", ""))
            for k in ("DB", "Defined", "Origin", "Destination", "SubAbility", "ForgetChanged", "RememberChanged"): q.take(k)
            for k in ("DB", "Defined", "Origin", "Destination", "SubAbility", "Optional", "OptionalDecider", "ConditionDefined", "ConditionPresent", "ConditionCompare"): r.take(k)
            q.done("ChangeZone"); r.done("ChangeZone"); self.tidy(r.get("SubAbility"))
            if not (v and opt and q.get("Defined") == "Remembered" and (q.get("Origin"), q.get("Destination")) == ("Library", "Hand") and (r.get("Defined"), r.get("Origin"), r.get("Destination")) == ("TopOfLibrary", "Library", "Graveyard") and (r.get("Optional") == "True" or r.get("OptionalDecider") == "You") and r.get("ConditionCompare") == "EQ0"): raise Refuse("effect PeekAndReveal", p.line)
            self.skip = True
            to = lambda z: {"do": "move", "from": "library", "card": "it", "to": z}
            return [e, {"do": "if", "c": "it_is " + self.cards(v, ["library"])[0].get("f", "any"), "then": [{"do": "choose", "of": [[to("hand")], [to("graveyard")], []]}], "else": [{"do": "may", "fx": [to("graveyard")]}]}]
        f = self.cards(v, ["library"])[0] if v else {}
        if "IsRemembered" in rest: raise Refuse("effect PeekAndReveal", p.line)
        e |= f
        if opt: e["may"] = True
        c.it, c.mem = "it", "target"
        return [e]
    # ---- chosen permanents
    def x_ChooseCard(self, p, c):
        """"Each player chooses a creature, then sacrifices the rest": what follows is about what was chosen."""
        if p.get("ChoiceZone", "Battlefield") != "Battlefield" or set(p) & {"ValidTgts", "ChooseEach", "WithTotalPower", "WithDifferentPowers", "RememberChosen", "ImprintChosen"}: raise Refuse("effect ChooseCard", p.line)
        for k in ("ChoiceZone", "Reveal", "StartingWith"): p.take(k)
        who = self.players(p.take("Defined"), c); n = self.num(p.take("Amount") or "1", c)
        lo, must, opt = p.take("MinAmount"), p.take("Mandatory") == "True", p.take("Optional")
        own = p.take("ControlledByPlayer")
        if own not in (None, "Chooser"): raise Refuse("effect ChooseCard", p.line)
        f = self.filt(p.take("Choices")); rand = p.take("AtRandom") == "True"
        if not self.next_: raise Refuse("effect ChooseCard", p.line)
        rest = self.rest_text(self.next_)
        nots = bool(re.search("nonChosenCard|!ChosenCard", rest)); yes = bool(re.search(r"(?<!non)(?<!!)\bChosenCard\b", re.sub("ClearChosenCard", "", rest)))
        if nots == yes: raise Refuse("effect ChooseCard", p.line)
        was, self.chosen = self.chosen, True
        try: fx = self.run(self.next_, c)
        finally: self.chosen = was
        self.skip = True
        least = n if (must or rand) and not lo else self.num(lo, c) if lo else 0
        e = {"do": "elect", "f": f, **({"who": who} if who != "you" else {}), **({"n": n} if n != 1 else {}), "least": least, **({"own": True} if own else {}), **({"random": True} if rand else {}), **({"keep": True} if nots else {}), "fx": fx}
        # (something good happens to what is chosen)
        if yes and not re.search(r"DB\$ (Destroy|Sacrifice|DealDamage|Tap\b|Goad|GainControl)|Destination\$ (Exile|Hand|Library)", rest): e["keep"] = True
        return [e]
    chosen = False
    def one_word(self, w, words, zone, stack, s):
        if self.chosen and zone == "battlefield" and w in ("ChosenCard", "nonChosenCard", "!ChosenCard"): return "picked" if w == "ChosenCard" else "unpicked"
        if zone == "battlefield" and not stack:
            if w == "IsGoaded": return "goaded"
            if w == "Namesake": return "namesake"
            if w in ("greatestPowerControlledByRemembered", "greatestPowerControlledByTargeted", "greatestPowerControlledByChosen"): return "strongest"
        return super().one_word(w, words, zone, stack, s)
    def thing(self, d, c):
        if d == "ChosenCard" and self.chosen: return "each picked"
        if d in ("TriggeredTarget", "TriggeredTargetLKICopy") and c.itself and c.event.startswith("damaged"): return "self"
        return super().thing(d, c)
    def x_SacrificeAll(self, p, c):
        r = self.older(super().x_SacrificeAll, p, c)
        if r is not None: return r
        v, who, d = p.take("ValidCards"), p.take("Controller"), p.take("Defined")
        if "ValidTgts" in p: raise Refuse("sacrifice", p.line)
        if d and not v: return [{"do": "remove", "how": "sacrifice", "to": self.thing(d, c)}]
        if not v or d: raise Refuse("sacrifice", p.line)
        f = self.all(self.filt(v))
        if who:
            w = self.players(who, c)
            if w not in ("you", "that_player"): raise Refuse("sacrifice", p.line)
            f = " | ".join(join(x, "you" if w == "you" else "theirs") for x in f.split(" | "))
        return [{"do": "remove", "how": "sacrifice", "to": "each " + f}]
    # ---- counters
    def x_PutCounter(self, p, c):
        r = self.older(super().x_PutCounter, p, c)
        if r is not None: return r
        div = p.take("DividedAsYouChoose"); kind = p.take("CounterType") or "P1P1"
        if div and kind == "P1P1":
            up = p.take("DividedUpTo"); p.take("CounterNum"); n = self.num(div, c); ch = None
            if (ch := p.take("Choices")): f, hi, lo = self.filt(ch), p.take("ChoiceAmount") or "1", p.take("MinChoiceAmount") or "0"; p.take("ChoiceOptional")
            else: f, hi, lo = self.filt(self.anybodys(p.take("ValidTgts"))), p.take("TargetMax") or "1", p.take("TargetMin") or "1"
            m = self.num(hi, c)
            # ("they gain trample": those that got some)
            if re.search(r"Defined\$ (Parent)?Target(ed)?\b", self.rest_text(p.get("SubAbility") or "")): self.chosen = True; c.it = None; p["SubAbility"] = self.renamed(p["SubAbility"])
            return [{"do": "portion", "n": n, "f": f, **({"most": m} if m != n else {}), **({"may": True} if lo == "0" or up else {}), **({"some": True} if up else {}), **({"free": True} if ch else {})}]
        many = p.take("CounterTypes")
        if many and "CounterType" not in p:
            ks = [k.strip() for k in many.split(",")]; n = p.take("CounterNum") or "1"
            if n != "1" or any(k.replace(" ", "_").lower() not in KEYWORDS and k != "P1P1" for k in ks): raise Refuse("counters", p.line)
            # (several +1/+1 counters are put there at once)
            m = ks.count("P1P1")
            return self.on_thing(p, c, lambda w: [{"do": "keyword_counter", "kw": k.replace(" ", "_").lower(), "to": w} if k != "P1P1" else {"do": "counters", **({"n": m} if m != 1 else {}), **({"to": w} if w != "self" else {})} for k in dict.fromkeys(ks)], False)
        if (a := p.take("Adapt")) and kind == "P1P1":
            if p.take("CounterNum"): raise Refuse("counters", p.line)
            n = self.num(a, c)
            return [{"do": "if", "c": "src.counters <= 0", "then": [{"do": "counters", **({"n": n} if n != 1 else {})}]}]
        raise Refuse("counters", p.line)
    def on_thing(self, p, c, make, harm):
        """"Up to one target creature" of an instant."""
        try: return super().on_thing(p, c, make, harm)
        except Refuse as x:
            if (x.what, x.part) != ("number of targets", "0 to 1"): raise
        for k in ("ValidTgts", "TargetMin", "TargetMax", "Defined"): p.used.discard(k)
        q, p["TargetMin"] = p["TargetMin"], "1"
        fx = super().on_thing(p, c, make, harm); p["TargetMin"] = q
        fx[0]["may"] = True
        return fx
    # ---- modes
    def x_Charm(self, p, c):
        names = p.get("Choices", "").split(","); apis = [P(self.svars[x]) for x in names if x in self.svars]
        for k in ("AdditionalDescription", "AdditionalDescription2"): p.take(k)
        at = [k for k, q in enumerate(apis) if q.get("DB") == "Counter"]
        hi, lo = p.get("CharmNum") or "1", p.get("MinCharmNum")
        lo = lo or hi
        once, again = p.take("ChoiceRestriction"), p.take("CanRepeatModes")
        for q in apis:
            if q.get("UnlessPayer") == "ThisTargetedController": q.pop("UnlessPayer")
        for x in names:
            if x in self.svars: self.svars[x] = self.svars[x].replace("UnlessPayer$ ThisTargetedController", "UnlessPayer$ TargetedController")
        # (abilities aren't countered here: that mode is left out)
        ab = [k for k, q in enumerate(apis) if q.get("DB") == "Counter" and q.get("TargetType") == "Activated,Triggered"]
        if at and ab and len(at) == 2 and lo == "1" and hi == str(len(names)) and not once and not again:
            names.pop(ab[0]); apis.pop(ab[0]); at = [k for k, q in enumerate(apis) if q.get("DB") == "Counter"]; hi = str(len(names))
            self.says("never counters an ability")
        if at and c.spell and lo == "1" and hi == str(len(names)) and len(names) > 1 and not once and not again and len(at) == 1 and "TargetType$ Spell" in apis[at[0]].line and not self.e.get("or_modes"):
            for k in ("Choices", "CharmNum", "MinCharmNum"): p.take(k)
            needs = self.e.get("needs"); of = []
            for x in names:
                of.append(self.chain(P(self.svars[x]), c.but())); self.e.pop("needs", None)
            if needs or self.e.get("trick"): raise Refuse("modes", "one that counters")
            own = of.pop(at[0])
            self.e["or_modes"] = [[{"do": "modes", "least": 1, "most": len(of), "of": of}]]
            return own + [{"do": "modes", "least": 0, "most": len(of), "of": of}]
        if at:
            # a counterspell as one of the modes: that is what the spell is to the window for answers, and the other modes are other ways to cast it
            many = again == "True" and hi == lo == "3" and not any("Pawprint" in q.line for q in apis)
            if len(at) != 1 or not c.spell or once or again and not many or not many and (hi, lo) not in (("1", "1"), ("2", "2")) or "TargetType$ Spell" not in apis[at[0]].line or self.e.get("or_modes"): raise Refuse("modes", "one that counters")
            for k in ("Choices", "CharmNum", "MinCharmNum"): p.take(k)
            needs = self.e.get("needs"); of = []
            for x in names:
                of.append(self.chain(P(self.svars[x]), c.but())); self.e.pop("needs", None)
            if needs or self.e.get("trick"): raise Refuse("modes", "one that counters")
            own = of.pop(at[0]); names.pop(at[0])
            if hi == "1": self.e["or_modes"] = of; return own
            if many:
                self.says("never counters twice with one spell")
                rest = lambda n: {"do": "times", "n": n, "fx": [{"do": "anew"}, {"do": "choose", "of": of}]}
                self.e["or_modes"] = [[rest(3)]]
                return own + [rest(2)]
            if any(self.wants(P(self.svars[x]) | {"AB": P(self.svars[x]).get("DB")}, P(self.svars[x]).get("ValidTgts"), P(self.svars[x]).get("TargetMin"), m) for x, m in zip(names, of)) and len(of) < 3: raise Refuse("modes", "one that counters")
            self.e["or_modes"] = [[{"do": "choose_two", "of": of}]]
            return own + [{"do": "choose", "of": of}]
        cond = re.fullmatch(r"Count\$Compare (\w+) (\w\w\d+)\.(\d+)\.1", hi)
        if (hi, lo) in (("1", "1"), ("2", "2")) and once is None and again is None or lo == "1" and hi == str(len(names)) and once is None and again is None: return super().x_Charm(p, c)
        for k in ("Choices", "CharmNum", "MinCharmNum"): p.take(k)
        of = []; needs = self.e.get("needs")
        for x in names:
            of.append(self.chain(P(self.svars[x]), c.but())); self.e.pop("needs", None)
        if needs: self.e["needs"] = needs
        if once:
            if once not in ("ThisTurn", "ThisGame") or (hi, lo) != ("1", "1") or c.spell: raise Refuse("modes", once)
            return [{"do": "choose", "fresh": True, "of": of}] if once == "ThisTurn" else [{"do": "modes", "least": 1, "most": 1, "ever": True, "of": of}]
        if again:
            if hi != lo or not hi.isdigit() or any(re.search(r"Pawprint", q.line) for q in apis): raise Refuse("modes", "the same one again")
            return [{"do": "times", "n": int(hi), "fx": [{"do": "anew"}, {"do": "choose", "of": of}]}]
        if cond and lo == "1":
            k = self.compare(self.expr(cond[1], c), cond[2])
            most = int(cond[3])
            return [{"do": "if", "c": k, "then": [{"do": "modes", "least": 1, "most": most, "of": of}], "else": [{"do": "choose", "of": of}]}]
        a, b = self.num(lo, c), self.num(hi, c)
        return [{"do": "modes", "least": a, "most": b, "of": of}]
    # ---- what has to be there
    def wants(self, p, t, low, fx):
        m = fx[0] if fx else {}
        while m.get("do") == "track": m = m["fx"][0]
        if m.get("do") == "move" and m.get("aim") and not m.get("may") and (p.get("SP") or p.get("AB")) != "Charm":
            zones, whose = m["from"].split(), m.get("whose", "you")
            if zones != ["graveyard"] or whose not in ("you", "opps", "players") or not isinstance(m.get("n", 1), int): return None
            if m.get("single"): return f"{whose}_max{{gy#{m.get('f', 'any')}}} >= {m['n']}" + self.wants_more(p)
            return f"{ {'you': 'gy', 'opps': 'oppgy', 'players': 'allgy'}[whose]}#{m.get('f', 'any')} >= {m.get('n', 1)}" + self.wants_more(p)
        if m.get("do") == "target_player" and len(m["fx"]) >= 1 and (y := m["fx"][0]).get("do") == "control" and y.get("by") and not y.get("may") and y["to"] not in ("self", "it", "bearer"): return f"#{y['to']} >= 1"
        if m.get("do") == "each_opp" and (y := m["fx"][0]).get("do") == "control" and not y.get("may") and isinstance(y["to"], str) and y["to"].startswith("defending ") and "|" not in y["to"]: return f"#{y['to'][10:]} opp >= 1"
        return super().wants(p, t, low, fx)
    def renamed(self, n):
        """The same parts with ChosenCard for Targeted, in names of their own."""
        s = self.svars[n]
        if re.search(r"Defined\$ (?:Parent)?Target(?:ed)?\b", s) is None: raise Refuse("a target that is several", s)
        k = n + "~"; self.svars[k] = re.sub(r"Defined\$ (?:Parent)?Target(?:ed)?\b", "Defined$ ChosenCard", s)
        m = re.search(r"SubAbility\$ (\w+)", s)
        if m and "Targeted" in self.rest_text(m[1]): raise Refuse("a target that is several", s)
        return k
    def convert(self, token=False):
        e = super().convert(token)
        def has_x(o): return isinstance(o, str) and re.search(r"(?<![\w#])x(?!\w)", o) is not None or isinstance(o, dict) and any(has_x(v) for v in o.values()) or isinstance(o, list) and any(has_x(v) for v in o)
        # (which mode is what the engine has X for)
        if "or_modes" in e and "{X}" in self.head.get("ManaCost", "").replace("X", "{X}") and has_x(e["or_modes"]): raise Refuse("modes", "X in another mode than the counterspell")
        # back from the graveyard it is another object: what follows is about "it"
        def back(l):
            for k, x in enumerate(l):
                if not isinstance(x, dict): continue
                if x.get("do") == "move" and x.get("card") == "self" and x.get("to") == "battlefield" and "graveyard" in x["from"]: now(l[k + 1:])
                for v in x.values():
                    if isinstance(v, list): back(v)
        def now(o):
            for x in o if isinstance(o, list) else [o]:
                if isinstance(x, list): now(x); continue
                if not isinstance(x, dict): continue
                if x.get("do") in ("counters", "pump") and "to" not in x: x["to"] = "it"
                for k in ("to", "what"):
                    if x.get(k) == "self": x[k] = "it"
                for v in x.values():
                    if isinstance(v, (list, dict)): now(v)
        for a in e.get("act", []) + e.get("trig", []): back(a["do"])
        # (only a permanent can be copied)
        def seen(l):
            for k, x in enumerate(l):
                if isinstance(x, list): seen(x); continue
                if not isinstance(x, dict): continue
                if x.get("do") == "move" and x.get("to") != "battlefield" and any(isinstance(y, dict) and y.get("do") == "copy_token" and y.get("of") in ("it", "each moved") for y in l[k + 1:] + x.get("fx", [])): raise Refuse("copy", "of a card that isn't on the battlefield")
                for v in x.values():
                    if isinstance(v, list): seen(v)
        seen([e.get("spell", []), *(a["do"] for a in e.get("act", []) + e.get("trig", []))])
        # (a target that isn't chosen first: what came before can't supply it, nor can the price)
        def aimed(l, late):
            for x in l:
                if not isinstance(x, (dict, list)): continue
                if isinstance(x, list): aimed(x, late); continue
                if x.get("do") == "move" and x.get("aim") and late and not x.get("_now") and "graveyard" in x["from"]: x["old"] = True
                for k, v in x.items():
                    if isinstance(v, list) and v and isinstance(v[0], (dict, list)) and k != "_": aimed(v, late)
                if x.get("do") not in ("move", "life", "tick", "scry"): late = True
        pays = lambda a: bool(set(a) & {"sac", "sac_f", "sac_many", "discard", "discard_x", "pitch"})
        for a in e.get("act", []): aimed(a["do"], pays(a) or a.get("zone") == "hand")
        for a in e.get("trig", []): aimed(a["do"], False)
        for a in e.get("chapters", []): aimed(a, False)
        for a in e.get("spree", []): aimed(a["do"], False)
        aimed(e.get("spell", []), bool(set(e) & {"sac_cost", "discard_cost", "pitch_cost"}))
        # (what is chosen first, before a price that is paid on resolving, has to be there too)
        for x in e.get("spell", []):
            y = (x.get("then") or [{}])[0] if x.get("do") == "if" else {}
            if y.get("do") == "move" and y.get("aim") and y.get("old") and not y.get("may") and y["from"] == "graveyard" and "needs" not in e and isinstance(y.get("n", 1), int):
                e["needs"] = f"{ {'you': 'gy', 'opps': 'oppgy', 'players': 'allgy'}[y.get('whose', 'you')]}#{y.get('f', 'any')} >= {y.get('n', 1)}"
        # what follows about "it" belongs to the part that finds it, if that is one that may not happen or is about a player
        def gather(l):
            k = 0
            while k < len(l):
                x = l[k]
                if isinstance(x, dict):
                    if x.get("do") in ("may", "target_player") and x["fx"] and x["fx"][-1].get("do") == "move" and x["fx"][-1].get("card") is None:
                        while k + 1 < len(l) and isinstance(l[k + 1], dict) and (l[k + 1].get("to") == "it" or "it_is" in str(l[k + 1].get("c", ""))): x["fx"].append(l.pop(k + 1))
                    for v in x.values():
                        if isinstance(v, list): gather(v)
                elif isinstance(x, list): gather(x)
                k += 1
        gather([e.get("spell", []), *(a["do"] for a in e.get("act", []) + e.get("trig", []) + e.get("spree", [])), *e.get("chapters", [])])
        def tidy(x):
            if isinstance(x, dict):
                x.pop("_now", None)
                # (what is stolen or goaded is somebody else's)
                if x.get("do") == "aim" and any(y.get("do") in ("control", "goads") for y in x["fx"]): x.pop("own", None)
                if x.get("do") in ("move", "control") and x.get("fx") == []: del x["fx"]
                # (a second target may be the same creature)
                if x.get("do") == "control" and x.get("fx") and x["fx"][0].get("do") == "aim" and "other" not in x["fx"][0]["f"]: x["fx"].insert(0, {"do": "anew"})
                for v in x.values(): tidy(v)
            elif isinstance(x, list):
                for v in x: tidy(v)
        tidy(e)
        return e
