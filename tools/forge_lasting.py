"""Rules with a duration that belong to no permanent ("whenever a creature dies this turn", "prevent all damage that would be dealt this turn by ..."), emblems, and triggers that permanents have until end of turn
(engine: src/lasting.rs). See tools/from_forge.py. Statics in layers, changed shapes, copies and gained control would be the rest of step 6.
This class comes into play on the second try only (`General` in tools/from_forge.py): a card that the plain converter
takes is never read by it, so its entry stays as it is. A method here goes first and asks `super()` for what it doesn't know.

A rule is an entry of its own among the tokens, named after its card (`entry_of`): it is converted as if its lines stood on a card."""
import re

from from_forge import P, Ctx, Refuse, hues

LASTS = {None: "eot", "EndOfTurn": "eot", "UntilYourNextTurn": "next", "UntilTheEndOfYourNextTurn": "my_end", "Permanent": "ever"}
# what a rule may consist of (the engine asks emblems and rules for these: `Game::rulings`, `Game::has`)
RULES = {"trig", "stat", "damage", "no_max_hand", "player_hexproof", "extra_lands"}


class Lasting:
    def entry_of(self, kind, trigs=(), statics=(), repl=(), gift=False):
        """The lines as an entry of their own; its name."""
        was = self.stats, self.trigs, self.acts, self.manas, self.kw, self.eq, self.e, self.play, self.kicked
        self.stats, self.trigs, self.acts, self.manas, self.kw, self.eq, self.e, self.play = [], [], [], [], [], {}, {}, []
        try:
            for x in statics:
                q = P(self.svars[x]); q.need("EffectZone", "Command"); q.pop("EffectZone", None); self.static(q)
            for x in repl:
                q = P(self.svars[x]); q.need("ActiveZones", "Command"); q.pop("ActiveZones", None); self.replacement(q)
            for x in trigs:
                q = P(self.svars[x]); z = q.get("TriggerZones")
                if z not in (None, "Command", "Battlefield", "Battlefield,Command") or q.get("OneOff") or q.get("Static"): raise Refuse("effect Effect", q.line)
                q.pop("TriggerZones", None); self.trigger(q)
            e = {**self.e, **({"stat": self.stats} if self.stats else {}), **({"trig": self.trigs} if self.trigs else {})}
            if self.acts or self.manas or self.kw or self.eq or self.play or set(e) - RULES - {"value"} or not set(e) & RULES: raise Refuse("effect Effect", str(sorted(e)))
            if any("f" not in s or set(s) - {"f", "p", "t", "kw", "if"} for s in self.stats): raise Refuse("effect Effect", str(self.stats))
            t = str(e)
            # (what belongs to a permanent: counters on it, a price that sacrifices it)
            if re.search(r"'(charge|src\.charge|graft|sac_self_then|regrow_self|keep_for|once|pay|tick|zone)'", t) or not gift and re.search(r"'self'|src\.|_self'|'this'", t): raise Refuse("effect Effect", t)
        finally: self.stats, self.trigs, self.acts, self.manas, self.kw, self.eq, self.e, self.play, self.kicked = was
        # (for the pilot: what it is worth while it lasts; what a fight shows by itself is worth nothing besides)
        e.pop("value", None)
        if kind == "Rule": e["value"] = (2.2 if self.is_("Instant") or self.is_("Sorcery") else 1.0) if "trig" in e else 1.0 if any(d.get("times", 1) > 1 for d in e.get("damage", [])) else 0.2
        e = {"type": "Emblem", **e}
        for k in ("", " II", " III", " IV"):
            name = f"{kind} of {self.name}{k}"
            if self.lib.new.get(name, e) == e and self.lib.have.get(name, e) == e: self.lib.new[name] = e; return name
        raise Refuse("effect Effect", "too many of them")
    def x_Effect(self, p, c):
        if (fx := self.older(super().x_Effect, p, c)) is not None: return fx
        no = Refuse("effect Effect", p.line)
        till = LASTS.get(p.get("Duration"))
        known = {"StaticAbilities", "Triggers", "ReplacementEffects", "Duration", "Name", "Image", "EffectOwner", "Stackable", "Planeswalker", "Ultimate", "AILogic", "AINoRecursiveCheck", "SpellDescription", "StackDescription", "Condition"}
        if not till or set(p) - p.used - known or p.get("EffectOwner") not in (None, "You"): raise no
        emblem = "Emblem" in (p.get("Name") or "")
        # (a second one like it changes nothing: not told apart, so only where that is all the same)
        name = self.entry_of("Emblem" if emblem else "Rule", *((p.get(k) or "").split(",") if p.get(k) else () for k in ("Triggers", "StaticAbilities", "ReplacementEffects")))
        for k in known - {"Condition"}: p.take(k)
        if self.is_("Instant") and "'damage'" in str(self.lib.new[name]) and c.spell: self.e["trick"] = True
        return [{"do": "emblem", "name": name} if emblem else {"do": "rule", "name": name, **({"until": till} if till != "eot" else {})}]
    def x_CopyPermanent(self, p, c):
        """A copy "except it's an artifact in addition to its other types", "that's tapped", "except it has flying"."""
        if p.get("AtEOTTrig"): p["AtEOT"] = p.pop("AtEOTTrig")
        if not {"AddTypes", "AddColors", "TokenTapped"} & set(p) and p.get("AddKeywords") in (None, "Haste"): return super().x_CopyPermanent(p, c)
        t = self.target(p) if "ValidTgts" in p else None; n = self.num(p.take("NumCopies") or "1", c)
        if t and t["max"] != 1 or p.get("Origin") or p.get("TgtZone") or p.take("Controller") not in (None, "You"): raise Refuse("copy", p.line)
        of = self.all(self.filt(t["f"])) if t else self.thing(p.take("Defined"), c)
        if of == "you": of = "permanent you"
        if of == "bearer" and c.event in ("die", "die_self", "leave"): raise Refuse("copy", p.line)
        e = {"do": "copy_as", "of": of, **({"n": n} if n != 1 else {})}
        types, subs = [], []
        for x in (p.take("AddTypes") or "").split(" & "):
            if x in ("Artifact", "Creature", "Enchantment"): types.append(x.lower())
            elif x and x in self.lib.kinds: subs.append(x)
            elif x: raise Refuse("copy", x)
        if types: e["types"] = " ".join(types)
        if subs: e["sub"] = " ".join(subs)
        a, b = p.take("SetPower"), p.take("SetToughness")
        if (a is None) != (b is None) or a and not (a.isdigit() and b.isdigit()): raise Refuse("copy", p.line)
        if a: e["pt"] = [int(a), int(b)]
        if (k := p.take("AddColors")): e["colors"] = hues(k)
        kw = [x for k in ("AddKeywords", "PumpKeywords") for x in (p.take(k) or "").split(" & ") if x]
        p.need("PumpDuration", "EOT")
        if "Haste" in kw: e["haste"] = True; kw.remove("Haste")
        if kw: e["kw"] = self.keywords(" & ".join(kw))
        if p.take("TokenTapped"): e["tapped"] = True
        if p.take("NonLegendary"): e["common"] = True
        end = p.take("AtEOT")
        if end not in (None, "Sacrifice", "Exile"): raise Refuse("copy", end)
        if end: e["until"] = end.lower()
        if t and t["min"] == 0: e["may"] = True
        if t: c.it = "many"
        return [e]
    def x_Animate(self, p, c):
        """"Until end of turn, target creature gains "When this creature dies, ..."": the trigger as an entry of its own."""
        if "Triggers" not in p: return super().x_Animate(p, c)
        rest = set(p) - p.used - {"Triggers", "ValidTgts", "Defined", "TgtPrompt", "Duration", "Keywords", "Power", "Toughness", "SpellDescription", "StackDescription", "TargetMin", "TargetMax", "IsCurse", "AILogic"}
        if rest or p.get("Duration") not in (None, "Permanent", "EndOfTurn"): raise Refuse("Animate: Triggers$", p.line)
        name = self.entry_of("Gift", p.take("Triggers").split(","), gift=True); ever = p.take("Duration") == "Permanent"
        more = {}
        if (k := p.take("Keywords")): more["kw"] = self.keywords(k)
        for a, b in (("Power", "p"), ("Toughness", "t")):
            if p.take(a) is not None: raise Refuse("Animate: Triggers$", p.line)
        if more and ever: raise Refuse("pump that lasts", p.line)
        # (a spell on the stack has no such thing here)
        if c.event == "cast_self" and p.get("Defined", "Self") == "Self" and "ValidTgts" not in p: raise Refuse("Animate: Triggers$", p.line)
        def make(w): return ([{"do": "pump", **more, "to": w}] if more else []) + [{"do": "grant", "name": name, "to": w, **({"ever": True} if ever else {})}]
        return self.on_thing(p, c, make, False)
