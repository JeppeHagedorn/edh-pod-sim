"""Permission to cast (who, what, from where, when, for what, how often), changed and alternative costs, keywords made of the other blocks (engine: src/permits.rs). See tools/from_forge.py.
Only the words that the engine knew already have their place here so far: warp, the Leylines, the Ring; the rest is step 7. This class comes into play on the second try only (`General` in tools/from_forge.py): a card that the plain converter
takes is never read by it, so its entry stays as it is. A method here goes first and asks `super()` for what it doesn't know."""
import re

from from_forge import P, Refuse, braces, payable


class Words:
    preparing = None
    def proofread(self):
        # (after its own abilities, before the entry is put together)
        if self.preparing: self.prepares(self.preparing)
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
    def x_SetLife(self, p, c):
        n = self.num(p.take("LifeAmount"), c)
        if "'it" in str(n) and "ValidTgts" in p: raise Refuse("effect SetLife", p.line)
        return self.on_player(p, c, lambda w: [{"do": "life_is", "n": n, **({"who": w} if w != "you" else {})}])
    def x_RingTemptsYou(self, p, c):
        p.need("Defined", "You")
        return [{"do": "tempt"}]
