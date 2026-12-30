"""What opens cards beyond the most played ones: keywords made of blocks that the engine has, and what src/late.rs adds. See tools/from_forge.py.
This class comes into play on the third try only (`Latest` in tools/from_forge.py): a card that the plain converter or `General` takes is never read by it, so its entry
stays as it is. A method here goes first and asks `super()` for what it doesn't know."""
import re

from from_forge import P, Ctx, Num, Refuse, KEYWORDS, TYPES, braces, join, payable
from forge_blocks import join2

# spells whose text the engine reads as X, or that choose something else with the same number: nothing more fits in there
XS = {"kicker", "alt", "other", "spree", "sac_cost", "or_modes", "pick_one", "morph", "multikicker", "modes", "chapters", "sac_x", "life_x", "counter_or", "gift", "blight_cost", "or_discard", "price", "buyback", "tiers"}


class Late:
    mega = bestowed = None
    entwined = None
    def convert(self, token=False):
        e = super().convert(token)
        if self.ciphers: self.encode(e)
        # (a card in a graveyard has no power worked out: what its */* counts)
        star = e.get("pt") if "pt" in e else next((s["p"] for s in e.get("stat", []) if s.get("star") and "p" in s), None)
        for a in e.get("act", []):
            if a.get("zone") == "graveyard" and "'n': 'src.power'" in str(a) and star is not None: a["do"][0]["fx"][0]["n"] = star
            if "must_be_blocked" in str(a["do"]) and a.pop("combat", None): a["before"] = True
        if self.tiered and "spree" not in e: raise Refuse("keyword Tiered", "no modes")
        # (each way to cast it is told by the one number X)
        if self.mega: e["turned_up"] = [{"do": "counters"}] + e.get("turned_up", [])
        if len(XS & set(e)) > 1 and self.late_way: raise Refuse("two halves", "two ways to cast it: " + ", ".join(sorted(XS & set(e))))
        if self.bestowed:
            q = e["equip"]
            if set(q) - {"cost", "p", "t", "kw", "bestow", "helps", "sub"} or any(str(q.get(k, "")).startswith("-") for k in "pt") or {"cant_attack", "cant_block", "must_attack", "cant_untap"} & set(q.get("kw", "").split()): raise Refuse("keyword Bestow", str(sorted(q)))
            # (who has the enchanted creature's triggers of a phase would be its controller)
            q.pop("helps", None)
            e["note"] = join2(e.get("note", ""), "bestowed, it is still cast as a creature spell")
        # (the window for answers knows nothing of a second way)
        if self.late_way and "'do': 'counter'" in str(e.get("spell")): raise Refuse("modes", "a counterspell with another way to cast it")
        return e
    late_way = False
    def only_way(self, l):
        # (the window for answers knows nothing of a second way)
        if "X" in self.head.get("ManaCost", "") or self.kicked or not self.permanent and re.search(r"(SP|DB)\$ Counter ", self.text): raise Refuse("keyword " + l.split(":")[0], l)
        self.kicked = self.late_way = True

    # ---- keywords
    def keyword_of(self, w, a, l):
        if w == "Storm" and not a and self.permanent: return self.permanent_storm()
        super().keyword_of(w, a, l)
        # (without it a Saga begins with its first chapter)
        if w == "Chapter" and "Read ahead" in self.k: self.e.pop("in_order", None)
    def k_Plot(self, a, l): self.acts.append({"cost": self.mana_cost(a[0], l), "zone": "hand", "sorcery": True, "do": [{"do": "plot"}]})
    def k_A_deck_can_have_any_number_of_cards_named_CARDNAME_(self, a, l): pass
    def k_DeckLimit(self, a, l): a[0:]
    def k_Paradigm(self, a, l): self.one("paradigm", True)
    def k_Riot(self, a, l): self.one("riots", True)
    def k_Afflict(self, a, l): self.trigs.append({"on": "stopped", "f": "this", "do": [{"do": "lose_life", "n": int(a[0]), "who": "that_player"}]})
    def k_Read_ahead(self, a, l): pass
    def k_All_creatures_able_to_block_CARDNAME_do_so_(self, a, l): self.kw.append("lure")
    def k_Protection_from_everything(self, a, l): self.shield("any")
    def k_Protection_from_each_color(self, a, l): self.shield("colored")
    def k_Increment(self, a, l): self.trigs.append({"on": "cast", "f": "you", "if": "then{spent > pick{src.power <= src.toughness ? src.power : src.toughness}}", "do": [{"do": "counters"}]})
    def permanent_storm(self):
        """Storm on a permanent spell: the copies are tokens."""
        self.trigs.append({"on": "cast_self", "do": [{"do": "copy_times", "n": "stormed"}]})
    def k_Mobilize(self, a, l):
        n = self.num(a[0], Ctx("attack_self", itself=True)) if not a[0].isdigit() else int(a[0]); a[1:]
        self.trigs.append({"on": "attack_self", "do": [{"do": "attacking_token", "name": self.lib.token("r_1_1_warrior"), **({"n": n} if n != 1 else {}), "until": "sacrifice"}]})
    def k_Job_select(self, a, l): self.trigs.append({"on": "enter_self", "do": [{"do": "living_weapon", "token": self.lib.token("c_1_1_hero")}]})
    def k_Megamorph(self, a, l):
        super().keyword_of("Morph", a, l.replace("Megamorph", "Morph")); self.mega = True
    def k_Disguise(self, a, l):
        if not self.is_("Creature"): raise Refuse("keyword Disguise", l)
        self.one("morph", ["Disguised 2/2", self.mana_cost(a[0], l)]); self.one("other", {"name": "disguised", "cost": "{3}"})
    def k_Prototype(self, a, l):
        self.only_way(l)
        self.one("other", {"name": "prototype", "cost": self.mana_cost(a[0], l)}); self.one("prototype", [int(a[1]), int(a[2])])
        self.e["note"] = join2(self.e.get("note", ""), "cast as a prototype it has the colours and, as a spell, the mana value of the printed cost")
    def k_Freerunning(self, a, l):
        self.only_way(l)
        self.one("other", {"name": "freerunning", "cost": self.mana_cost(a[0], l), "if": "hit_with Assassin you | commander you"})
    def k_Jump_start(self, a, l):
        if self.permanent or "X" in self.head.get("ManaCost", ""): raise Refuse("keyword Jump-start", l)
        self.one("flashback", payable(braces(self.head["ManaCost"]))); self.one("flash_price", {"discard": 1})
    def k_Casualty(self, a, l):
        if self.permanent or len(a) > 1 or not a[0].isdigit(): raise Refuse("keyword Casualty", l)
        self.only_way(l)
        self.one("other", {"name": f"casualty {a[0]}", "besides": True, "cost": payable(braces(self.head["ManaCost"])), "sac": f"creature power>={a[0]}"})
        self.trigs.append({"on": "cast_self", "if": "x >= 1", "do": [{"do": "copy_times", "n": 1}]})
    def k_Replicate(self, a, l):
        self.only_way(l)
        self.one("multikicker", self.mana_cost(a[0], l))
        self.trigs.append({"on": "cast_self", "if": "x >= 1", "do": [{"do": "copy_times", "n": "x"}]})
    def k_Sneak(self, a, l):
        self.one("sneak", self.mana_cost(a[0], l))
        if self.kicked: raise Refuse("keyword Sneak", l)
        self.kicked = True
    def k_Entwine(self, a, l):
        if self.permanent: raise Refuse("keyword Entwine", l)
        self.only_way(l); self.one("kicker", self.mana_cost(a[0], l)); self.entwined = True
    def spell(self, p):
        if self.tiered and p.get("SP") == "Charm" and p.get("CharmNum", "1") == "1": p.take("SP"); p.take("CharmNum"); return self.tiers(p)
        super().spell(p)
        if not self.entwined: return
        fx = self.e.get("spell", [])
        if len(fx) != 1 or fx[0]["do"] not in ("choose", "choose_two"): raise Refuse("keyword Entwine", p.line)
        of, needs = fx[0]["of"], []
        # (for all of them each has to have its target)
        for x, m in zip(p["Choices"].split(","), of):
            q = P(self.svars[x]); c = self.wants(q | {"SP": q.get("DB")}, q.get("ValidTgts"), q.get("TargetMin"), m)
            if c: needs.append(c)
        every = []
        for m in of: every += ([{"do": "anew"}] if every else []) + m
        self.e["spell"] = [{"do": "if", "c": "x >= 1", "then": every, "else": fx}]
        if needs: self.e["kick_if"] = " and ".join(dict.fromkeys(needs))
    def k_Backup(self, a, l):
        """"Put a +1/+1 counter on target creature. If that's another creature, it gains the following abilities until end of turn"."""
        q = P(self.svars[a[1]]); n = int(a[0])
        if q.get("DB") != "Animate" or set(q) - {"DB", "Keywords", "Triggers", "sVars"}: raise Refuse("keyword Backup", q.line)
        gives = []
        if (k := q.get("Keywords")): gives.append({"do": "pump", "kw": self.keywords(k), "to": "it"})
        if (t := q.get("Triggers")): gives.append({"do": "grant", "name": self.entry_of("Gift", t.split(","), gift=True), "to": "it"})
        self.trigs.append({"on": "enter_self", "do": [{"do": "aim", "f": "creature", "own": True, "fx": [{"do": "counters", **({"n": n} if n > 1 else {}), "to": "it"}, {"do": "if", "c": "not it_is_self", "then": gives}]}]})
    # old keywords that are a trigger or two
    def k_Flanking(self, a, l): self.trigs.append({"on": "blocked", "f": "this", "do": [{"do": "flank"}]})
    def k_Ingest(self, a, l): self.trigs.append({"on": "hit_self", "do": [{"do": "move", "from": "library", "top": 1, "whose": "that_player", "to": "exile", "every": True}]})
    def k_Poisonous(self, a, l): self.trigs.append({"on": "hit_self", "do": [{"do": "poison", "n": int(a[0]), "who": "that_player"}]})
    def k_Soulshift(self, a, l): self.trigs.append({"on": "die_self", "do": [{"do": "may", "fx": [{"do": "recover", "f": f"Spirit mv<={int(a[0])}"}]}]})
    def k_Renown(self, a, l): self.trigs.append({"on": "hit_self", "do": [{"do": "renown", **({"n": int(a[0])} if a[0] != "1" else {})}]})
    def k_Bloodthirst(self, a, l): self.one("counters", f"{int(a[0])} if opp_damaged 1")
    def k_Unleash(self, a, l): self.one("unleash", True); self.stats.append({"if": "src.counters >= 1", "kw": "cant_block"})
    def k_Assist(self, a, l): self.says("nobody else pays for it")
    def k_Companion(self, a, l):
        # (a companion is a card outside the deck)
        a[0:]; self.e["note"] = join2(self.e.get("note", ""), "in the deck itself it is nobody's companion")
    def k_Hideaway(self, a, l): self.trigs.append({"on": "enter_self", "do": [{"do": "hideaway", "n": int(a[0])}]})
    def k_Surge(self, a, l):
        self.only_way(l); self.one("other", {"name": "surge", "cost": self.mana_cost(a[0], l), "if": "spells_cast >= 1"})
    def k_Scavenge(self, a, l):
        self.acts.append({"cost": self.mana_cost(a[0], l), "exile_self": True, "zone": "graveyard", "sorcery": True, "if": "#creature >= 1", "do": [{"do": "aim", "f": "creature", "own": True, "fx": [{"do": "counters", "n": "src.power", "to": "it"}]}]})
    def k_Reinforce(self, a, l):
        self.acts.append({"cost": self.mana_cost(a[1], l), "zone": "hand", "if": "#creature >= 1", "do": [{"do": "aim", "f": "creature", "own": True, "fx": [{"do": "counters", **({"n": int(a[0])} if a[0] != "1" else {}), "to": "it"}]}]})
    def k_Firebending(self, a, l):
        if a[0].isdigit(): return super().k_Firebending(a, l)
        n = {"X": None}.get(a[0], ""); w = (a[1] if len(a) > 1 else "").lower()
        n = {", where x is this creature's power.": "src.power", ", where x is the number of creatures you control.": "#creature you", ", where x is the number of experience counters you have.": "experience"}.get(w)
        if a[0] != "X" or not n: raise Refuse("keyword Firebending", l)
        self.trigs.append({"on": "attack_self", "do": [{"do": "times", "n": n, "fx": [{"do": "fire", "n": 1}]}]})
    def k_Hexproof(self, a, l):
        if not a: self.kw.append("hexproof"); return
        v = a[0]; a[1:]
        if v == "Card.MonoColor": self.kw.append("hexproof_from_monocolored"); return
        c = {"Card.nonColorless": "WUBRG", "White": "W", "Blue": "U", "Black": "B", "Red": "R", "Green": "G"}.get(v.removeprefix("Card."), None) if v != "Card.nonColorless" else "WUBRG"
        t = v.lower() if v in ("Instant", "Sorcery", "Artifact", "Creature", "Enchantment", "Planeswalker") else None
        if c is None and t is None: raise Refuse("keyword Hexproof", l)
        had = self.e.get("hex_from", ["", ""]); self.e["hex_from"] = [had[0] + (c or ""), (had[1] + " " + (t or "")).strip()]
    def k_HIDDEN_CARDNAME_must_be_blocked_if_able_(self, a, l): self.kw.append("must_be_blocked")
    def k_CARDNAME_must_be_blocked_if_able_(self, a, l): self.kw.append("must_be_blocked")
    def k_Prevent_all_combat_damage_that_would_be_dealt_to_CARDNAME_(self, a, l): self.harm({"to": "this", "times": 0, "combat": True})
    def k_Prevent_all_damage_that_would_be_dealt_to_CARDNAME_(self, a, l): self.harm({"to": "this", "times": 0})
    def k_Prevent_all_damage_that_would_be_dealt_by_CARDNAME_(self, a, l): self.harm({"by": "this", "times": 0})
    def k_Prevent_all_damage_that_would_be_dealt_to_and_dealt_by_CARDNAME_(self, a, l): self.harm({"to": "this", "times": 0}); self.harm({"by": "this", "times": 0})
    # one of several additional costs, each with what it does
    def k_Tiered(self, a, l):
        if "X" in self.head.get("ManaCost", "") or self.kicked: raise Refuse("keyword Tiered", l)
        self.kicked = self.late_way = self.tiered = True
    tiered = False
    def tiers(self, p):
        of = []
        for x in p.take("Choices").split(","):
            q = P(self.svars[x]); cost = q.take("ModeCost"); q.take("PrecostDesc")
            fx = self.chain(q, Ctx("spell", spell=True))
            if "'do': 'counter'" in str(fx) or "'x'" in str(fx): raise Refuse("keyword Tiered", self.svars[x])
            of.append({"cost": self.mana_cost(cost, cost), "do": fx})
        p.done("Charm"); self.e.pop("needs", None); self.e.pop("trick", None)
        self.one("one_half", True); self.one("spree", of)
    # exiled, encoded on a creature: whenever that deals combat damage to a player, a copy is cast
    def k_Cipher(self, a, l):
        if self.permanent or self.kicked or "X" in self.head.get("ManaCost", ""): raise Refuse("keyword Cipher", l)
        self.ciphers = True
    ciphers = False
    def encode(self, e):
        extra = {"spell", "needs", "play", "note", "trick", "value", "buries"}
        if set(e) - extra: raise Refuse("keyword Cipher", str(sorted(set(e) - extra)))
        cost = payable(braces(self.head["ManaCost"]))
        self.lib.new[f"{self.name} (copy)"] = {"type": self.head["Types"].split()[0], "colors": "".join(x for x in "WUBRG" if x in cost), "cost": cost} | {k: v for k, v in e.items() if k not in ("value", "play", "note", "trick")}
        self.lib.new[f"Gift of {self.name}"] = {"type": "Emblem", "trig": [{"on": "hit_self", "do": [{"do": "may", "fx": [{"do": "cast_cipher", "name": f"{self.name} (copy)"}]}]}]}
        e["spell"] = e["spell"] + [{"do": "encode", "name": f"Gift of {self.name}"}]
    # what a creature gets for the turn or from others: keywords that are triggers here
    WORDS = r"(Annihilator:\d+|Afflict:\d+|Firebending:\d+|Ingest|Flanking|Poisonous:\d+|Toxic:\d+|Persist|Undying|Exalted|Prowess|Battle cry|Melee|Soulshift:\d+|Renown:\d+|Afterlife:\d+|Mentor|Training)"
    def triggers_of(self, words):
        """What these keywords are here."""
        was, self.trigs = self.trigs, []
        try:
            for k in words:
                if k.startswith("Toxic:"): self.k_Poisonous(k.split(":")[1:], k); self.says("toxic that it gives comes as a trigger")
                elif k == "Persist": self.trigs.append({"on": "die_self", "if": "it.counters >= 0", "do": [{"do": "return_dead", "counters": -1}]})
                else: self.keyword(k)
            return self.trigs
        finally: self.trigs = was
    def gift_of(self, words):
        """An entry with these triggers, for `grant`."""
        d = {"type": "Emblem", "trig": self.triggers_of(words)}; name = "Gift of " + " and ".join(w.replace(":", " ").lower() for w in words)
        if self.lib.new.get(name, d) != d or self.lib.have.get(name, d) != d: raise Refuse("keyword", "another " + name)
        self.lib.new[name] = d
        return name
    def keywords(self, s):
        # (as `x_Pump` and `x_PumpAll` go on: the triggers become a gift)
        mine = [k.strip() for k in s.split(" & ") if re.fullmatch(self.WORDS, k.strip())]
        if mine and self.gifts is not None: self.gifts += mine; s = " & ".join(k for k in s.split(" & ") if k.strip() not in mine)
        rest = [k for k in s.split(" & ") if k.strip()]; lure = [k for k in rest if re.fullmatch(r"(HIDDEN )?CARDNAME must be blocked if able\.?", k.strip())]
        if lure: return " ".join(x for x in (super().keywords(" & ".join(k for k in rest if k not in lure)) if len(rest) > len(lure) else "", "must_be_blocked") if x)
        return super().keywords(" & ".join(rest)) if rest else ""
    gifts = None
    lent_words = False
    def with_gifts(self, fn, p, c):
        """The pump without the keywords that are triggers here, and then what gives those."""
        k = p.get("KW") or ""
        if self.gifts is not None or not any(re.fullmatch(self.WORDS, x.strip()) for x in k.split(" & ")): return fn(p, c)
        if p.get("Duration") not in (None, "EndOfTurn"): raise Refuse("pump that lasts", p.line)
        self.gifts = []
        try: fx = fn(p, c)
        finally: got, self.gifts = self.gifts, None
        name = self.gift_of(got); hits = 0
        def walk(l):
            nonlocal hits
            for i, x in reversed(list(enumerate(l))):
                for v in x.values():
                    if isinstance(v, list) and v and isinstance(v[0], dict): walk(v)
                if x.get("do") == "pump" and "kw" in x and not hits:
                    hits += 1; g = {"do": "grant", "name": name, **({"to": x["to"]} if "to" in x else {})}
                    if not x["kw"]: del x["kw"]
                    if set(x) <= {"do", "to"}: l[i] = g
                    else: l.insert(i + 1, g)
        walk(fx)
        if hits != 1: raise Refuse("keyword", k)
        return fx
    def x_Pump(self, p, c):
        k = p.get("KW") or ""
        if re.fullmatch(r"HIDDEN CARDNAME's power and toughness are switched\.?", k.strip()):
            p.take("KW"); self.e["note"] = join2(self.e.get("note", ""), "what changes its power or toughness later this turn isn't switched any more")
            if set(p) & {"NumAtt", "NumDef", "Duration"}: raise Refuse("keyword", k)
            def swap(w):
                x = {"it": "it", "self": "src"}.get(w) or self.no("what", w)
                return [{"do": "pump", "p": f"{x}.toughness + -1 * {x}.power", "t": f"{x}.power + -1 * {x}.toughness", **({"to": w} if w != "self" else {})}]
            return self.on_thing(p, c, swap, False)
        return self.with_gifts(super().x_Pump, p, c)
    def x_PumpAll(self, p, c): return self.with_gifts(super().x_PumpAll, p, c)
    def gives_trigger_words(self, p, aff):
        """... and what a static gives."""
        words = [k.strip() for k in p["AddKeyword"].split("&")]; old = r"(Melee|Exalted|Battle cry|Undying|Persist|Annihilator:\d+|Prowess|Evolve|Afterlife:\d+|Extort|Dethrone|Training|Mentor)"
        mine = [k for k in words if re.fullmatch(self.WORDS, k) and not re.fullmatch(old, k)]
        ward = [k for k in words if re.fullmatch(r"Ward:[\dWUBRG ]+", k)]; prot = [k for k in words if k.startswith("Protection:") or re.fullmatch(r"Protection from (white|blue|black|red|green|artifacts|creatures|multicolored|everything|each color)", k)]
        if (mine or ward or prot) and p.get("EffectZone") in (None, "Battlefield"):
            q = P(p.line)
            # ("as long as it is untapped": `s_Continuous` of forge_sets.py has made a condition of it)
            for k in p: q.setdefault(k, p[k])
            cond = self.conds(q); f = None if aff in ("Card.Self", "Creature.Self") else self.all(self.filt(aff if "AffectedDefined" not in p else (aff or "Creature") + ("+" if "." in (aff or "") else ".") + ("EquippedBy" if p["AffectedDefined"] == "Equipped" else "EnchantedBy")))
            if f is None: f = "this"
            if mine: self.lent_words = True; self.e.setdefault("lend", []).append({"f": f, **({"if": cond} if cond else {}), "trig": self.triggers_of(mine)})
            if ward:
                if len(ward) > 1 or "ward_if" in self.e: raise Refuse("keyword", ward[0])
                self.one("grant_ward", [f, braces(ward[0][5:])])
                if cond: self.one("ward_if", cond)
            for k in prot:
                own = cond and re.fullmatch(r"(src_untapped|src_is ([\w ]+))", cond)
                if cond and (f != "this" or not own): raise Refuse("keyword", k)
                self.e.setdefault("prot_lend", []).append([f + (" " + (own[2] or "untapped") if own else ""), self.shield_of(k)])
                if "bearer" in f.split() and "aura" in self.eq: self.eq["helps"] = True
            gone = mine + ward + prot; rest = [k for k in words if k not in gone]
            if rest: p["AddKeyword"] = " & ".join(rest)
            else: del p["AddKeyword"]; return
        # (the older way reads the line as it stands in the script)
        if "IsPresent" in p and "IsPresent" not in P(p.line) and any(re.fullmatch(old, k) for k in p.get("AddKeyword", "").split(" & ")): raise Refuse("keyword", p.line)
        super().gives_trigger_words(p, aff)
    def shield_of(self, k):
        """The filter of "protection from ..."."""
        if k.startswith("Protection from "):
            w = k[16:]; return {"everything": "any", "each color": "colored", "artifacts": "artifact", "creatures": "creature"}.get(w, w)
        v, *more = k.split(":")[1:]
        # (an exception for the Aura itself matters only where the Aura is such a thing)
        if len(more) > 1:
            if more[1] != "Card.CardUID_HostCardUID" or "Aura" in v or "Enchantment" in v: raise Refuse("keyword", k)
            hue = {"White": "W", "Blue": "U", "Black": "B", "Red": "R", "Green": "G"}.get(v.removeprefix("Card."), None)
            if not hue or hue in self.head.get("ManaCost", ""): raise Refuse("keyword", k)
        if re.search(r"Chosen|Player|OppCtrl|YouCtrl|IsRingbearer|Spell", v): raise Refuse("keyword", k)
        return self.filt(v)
    # bestow: an Aura that is a creature otherwise
    def k_Bestow(self, a, l):
        if len(a) > 1: raise Refuse("keyword Bestow", l)
        self.only_way(l); self.one("other", {"name": "bestowed", "cost": self.mana_cost(a[0], l)}); self.eq["bestow"] = True; self.bestowed = True
    def s_Continuous(self, p):
        # ("this creature and enchanted creature each get ...": both, one after the other)
        if self.bestowed_() and (aff := p.get("Affected")) in ("Card.Self,Card.EnchantedBy", "Creature.Self,Creature.EnchantedBy"):
            for x in aff.split(","):
                q = P(p.line.replace(aff, x)); q.take("Mode"); self.s_Continuous(q); q.done("static Continuous")
            for k in list(p): p.take(k)
            return
        return super().s_Continuous(p)
    def bestowed_(self): return any(k.startswith("Bestow:") for k in self.k)
    def trigger__(self, p, granted=False):
        n = len(self.trigs)
        super().trigger_(p, granted)
        if self.bestowed_():
            for t in self.trigs[n:]:
                if granted and t["on"] in ("upkeep", "end", "draw", "gain_life"): raise Refuse("static AddTrigger", "whose trigger")
    def equip(self, a):
        """"Equip commander {3}", "Equip Shaman, Warlock, or Wizard {1}", and with no other way "Equip Knight {1}"."""
        if len(a) > 1 and a[1] and not a[1].startswith("Flavor") and a[1] not in ("Creature.Legendary+YouCtrl", "Creature.YouCtrl+Legendary"):
            if len(a) > 3 and any(a[3:]) or not all("YouCtrl" in x for x in a[1].split(",")): raise Refuse("keyword Equip", ":".join(a))
            c = self.mana_cost(a[0], a[0])
            if a[1] in ("Creature.IsCommander+YouCtrl", "Creature.YouCtrl+IsCommander") and "leader" not in self.eq: self.eq["leader"] = c; return
            if "kind" in self.eq: raise Refuse("keyword Equip", ":".join(a))
            f = " | ".join(" ".join(w for w in x.split() if w not in ("you", "creature")) or "creature" for x in self.filt(a[1]).split(" | "))
            self.eq["kind"] = [f, c]; return
        return super().equip(a)
    def for_whom(self):
        super().for_whom()
        # (what it gives its creature is good for it)
        if "aura" in self.eq and "harm" not in self.eq and any("bearer" in x["f"].split() and x.get("trig") and self.lent_words for x in self.e.get("lend", [])): self.eq["helps"] = True
        # (an Aura on a land or an artifact: what destroys the land or hurts its controller goes onto somebody else's)
        if (self.eq.get("land") or self.eq.get("any")) and "harm" not in self.eq and not any(k in self.eq for k in ("p", "t", "kw")):
            bad = lambda t: t.get("f") == "bearer" and t["do"][0].get("to") == "it" and t["do"][0]["do"] == "remove" or "#bearer you" in t.get("if", "") and (t["do"][0].get("to", t["do"][0].get("who")) == "that_player") and t["do"][0]["do"] in ("damage", "lose_life", "discard", "poison")
            if any(bad(t) for t in self.trigs): self.eq["harm"] = True
        # (no plain equip cost: nobody else can wear it)
        if ("kind" in self.eq or "leader" in self.eq) and "cost" not in self.eq: self.eq["cost"] = "{99}"

    # ---- effects
    def known(self, v, c):
        if v == "TriggerCount$Amount" and c and c.event in ("swollen", "scried", "surveiled", "puts"): return "amount"
        return super().known(v, c)
    def target(self, p, **k):
        # ("up to X target creatures", where X is a number that is known)
        if p.get("TargetMax") == "MaxTgts" and "MaxTgts" in self.svars and not self.svars["MaxTgts"].startswith("Count$Valid"): raise Refuse("targets", "TargetMax$ MaxTgts")
        return super().target(p, **k)
    def x_DealDamage(self, p, c):
        if p.get("DividedAsYouChoose") and (p.get("TargetMax") or "").isdigit() and (not (n := p.get("NumDmg") or "").isdigit() or int(n) > int(p["TargetMax"])): raise Refuse("damage divided", p.line)
        return super().x_DealDamage(p, c)
    def x_Sacrifice(self, p, c):
        # (what an Aura gives its creature is said about that creature)
        if c.granted and p.get("SacValid") in (None, "Self") and p.get("Defined") in (None, "Self"): [p.take(k) for k in ("SacValid", "Defined")]; return [{"do": "remove", "how": "sacrifice", "to": "each bearer"}]
        return super().x_Sacrifice(p, c)

    # ---- triggers
    its = ("sacrificed", "hurt", "deals", "struck", "block", "stopped", "marked", "aimed", "targeted", "activates", "taps_for_mana", "sunk",
           "slips", "touched", "cycled", "explored", "transformed", "unmasked", "gone", "tap_by", "any_tapped", "woke", "puts", "buried", "card_left", "play_land")
    def thing(self, d, c):
        w = re.sub(r"LKICopy$", "", d or ""); ev = c.event
        mine = {"slips": ("TriggeredAttacker",), "touched": ("TriggeredTarget",), "blocked": ("TriggeredAttacker",)}.get(ev)
        if mine and w in mine: return "self" if c.itself else "it" if c.it == "event" else self.no("what", d)
        if ev == "blocked" and w == "TriggeredBlocker": return "self" if self.blocks_ else "blocker"
        if ev == "blocked" and self.blocks_ and w == "TriggeredCard": raise Refuse("what", d)
        return super().thing(d, c)
    def players(self, d, c):
        ev = c.event
        if ev == "slips" and d in ("TriggeredDefendingPlayer", "TriggeredDefender", "DefendingPlayer"): return "that_player"
        if ev == "touched" and d in ("TriggeredSourceSAController", "TriggeredSourceController", "TriggeredActivator"): return "that_player"
        if ev in ("cycled", "scried", "surveiled", "spread") and d in ("TriggeredPlayer", "TriggeredCardController", "TriggeredCardOwner"): return "that_player"
        return super().players(d, c)
    # only to be in the graveyard: these events reach what lies there (`emit` in src/game.rs)
    BURIED = {"upkeep", "end", "enter", "die", "cast", "draw", "gain_life", "discards", "play_land", "sacrificed", "leave", "grave", "attack", "cycled", "scried", "surveiled", "spread", "gone", "buried"}
    def trigger(self, p, granted=False):
        if p.get("TriggerZones") != "Graveyard" or p.get("Phase"): return super().trigger(p, granted)
        if granted or p.get("ActivationLimit"): raise Refuse("trigger from a zone", "Graveyard")
        n = len(self.trigs); p.take("TriggerZones"); super().trigger(p, granted)
        for t in self.trigs[n:]:
            if t["on"] not in self.BURIED or t.get("once") or t.get("batch") or t.get("zone") or "this" in str(t.get("f", "")).split(): raise Refuse("trigger from a zone", "Graveyard: " + t["on"])
            t["zone"] = "graveyard"
    blocks_ = False
    def trigger_(self, p, granted=False):
        self.blocks_ = False
        # (whoever it is about decides)
        who = p.get("OptionalDecider"); n = len(self.trigs)
        if who and who.startswith("Triggered") and who != "You":
            p.take("OptionalDecider"); self.trigger__(p, granted)
            for t in self.trigs[n:]:
                w = self.players(who, Ctx(t["on"], it="event", that="event"))
                if w not in ("its_controller", "that_player", "its_owner") or "pay" in t: raise Refuse("trigger", "OptionalDecider$ " + who)
                t["do"] = [{"do": "as", "who": w, "fx": [{"do": "may", "fx": self.as_theirs(t["do"], w)}]}]
            return
        self.trigger__(p, granted)
    def as_theirs(self, fx, w):
        """The same effects, from that player's side."""
        out = []
        for e in fx:
            if e["do"] in ("draw", "lose_life", "life", "discard") and e.get("who") == w and set(e) <= {"do", "n", "who"} and isinstance(e.get("n", 1), int): out.append({k: v for k, v in e.items() if k != "who"} | ({"who": "you"} if e["do"] == "lose_life" else {}))
            else: raise Refuse("trigger", "OptionalDecider$ and " + e["do"])
        return out
    def self_or(self, v, more=""):
        """A filter for this one and others: "this | creature other you"."""
        out = []
        for x in v.replace("+inZoneBattlefield", "").replace(".inZoneBattlefield", "").split(","):
            if re.fullmatch(r"(Card|Creature|Permanent|Artifact|Enchantment)\.(Strictly)?Self", x): out.append("this")
            elif "Self" in x: raise Refuse("trigger", v)
            else: out.append(self.bearer(self.filt(x)))
        return " | ".join(out)
    def t_AttackerUnblocked(self, p):
        if p.take("ValidDefender") not in (None, "Player"): raise Refuse("trigger AttackerUnblocked", p.line)
        return self.shut("slips", self.self_or(p.take("ValidCard")))
    def t_Untaps(self, p): return self.shut("woke", self.self_or(p.take("ValidCard")))
    def of_player(self, on, p): return self.shut(on, c=self.of_whom(p.take("ValidPlayer")))
    def t_Scry(self, p): return self.of_player("scried", p)
    def t_Surveil(self, p): return self.of_player("surveiled", p)
    def t_Proliferate(self, p): return self.of_player("spread", p)
    def t_BecomeMonstrous(self, p): return self.shut("swollen", self.self_or(p.take("ValidCard")))
    def t_Transformed(self, p): return self.shut("transformed", self.self_or(p.take("ValidCard")))
    def t_TurnFaceUp(self, p):
        if p.get("ValidCard") == "Card.Self" and "morph" in self.e and not p.get("PlayerTurn"): return super().t_TurnFaceUp(p)
        if p.get("ValidCard") == "Card.Self" and "morph" not in self.e: raise Refuse("trigger TurnFaceUp", p.line)
        return self.shut("unmasked", self.self_or(p.take("ValidCard")))
    def t_Explores(self, p):
        c = {None: [], "Land": ["amount >= 1"], "Card.nonLand": ["amount <= 0"]}.get(p.take("ValidExplored"))
        if c is None: raise Refuse("trigger Explores", p.line)
        return self.shut("explored", self.self_or(p.take("ValidCard")), c)
    def when_cycled(self, p):
        # (the card itself: what it does is part of cycling it)
        if p.get("ValidCard") in ("Card.Self", None): return super().when_cycled(p)
        p["Mode"] = "CycledToo"; p.used.discard("Mode"); self.trigger(p)
    def t_CycledToo(self, p):
        v, who = p.take("ValidCard") or "Card", p.take("ValidPlayer"); first = p.take("FirstTime")
        mine = "You" in v or who == "You"
        if "Opp" in v or who not in (None, "You") or first and not mine: raise Refuse("trigger Cycled", p.line)
        # (another one: this permanent isn't a card that is cycled)
        f = self.filt(re.sub(r"\+?\b(You(Ctrl|Own)|Other)\b", "", v).replace(".+", ".").replace(".,", ",").rstrip("."), "graveyard")
        return self.shut("cycled", f, ["that_is_you"] if mine else [], **({"once": True} if first else {}))
    def t_BecomesTarget(self, p):
        v, by, kind, first, valiant = (p.get(k) for k in ("ValidTarget", "ValidSource", "SourceType", "FirstTime", "Valiant"))
        if not first and not valiant:
            used = set(p.used)
            try: return super().t_BecomesTarget(p)
            except Refuse: p.used.clear(); p.used.update(used)
        for k in ("ValidTarget", "ValidSource", "SourceType", "FirstTime", "Valiant"): p.take(k)
        if not v or re.search(r"\bPlayer|\bSpell|(^|,)You(,|$)", v): raise Refuse("trigger BecomesTarget", p.line)
        m = re.fullmatch(r"(Card|SpellAbility|Spell|Ability|Instant|Sorcery|Aura)?(,Sorcery)?(?:\.(YouCtrl|OppCtrl|YouDontCtrl))?", by or "Card")
        if not m or m[2] and (m[1] != "Instant" or m[3]) or m[1] in ("Instant", "Sorcery", "Aura") and not m[2] or kind not in (None, "Spell", "Ability"): raise Refuse("trigger BecomesTarget", p.line)
        c = {None: [], "YouCtrl": ["that_is_you"], "OppCtrl": ["not that_is_you"], "YouDontCtrl": ["not that_is_you"]}[m[3]]
        if m[1] == "Spell" or kind == "Spell": c.append("amount >= 1")
        elif m[1] == "Ability" or kind == "Ability": c.append("amount <= 0")
        elif m[1] == "Instant": c.append("amount >= 1 and amount <= 1")
        if valiant and c != ["that_is_you"]: raise Refuse("trigger BecomesTarget", p.line)
        f = self.self_or(v)
        if (first or valiant) and f not in ("this", "bearer"): raise Refuse("trigger BecomesTarget", p.line)
        return self.shut("touched", f, c, **({"once": True} if first or valiant else {}))
    def t_Taps(self, p):
        v = p.get("ValidCard") or ""
        if v in ("Card.Self", "Creature.Self", "Permanent.Self") and not p.get("ValidPlayer") and not p.get("FirstTime"): return super().t_Taps(p)
        for k in ("ValidCard", "Attacker"): p.take(k)
        who = p.take("ValidPlayer"); c = ["then{not it_is attacking}"] if p.get("Attacker") == "False" and not who else []
        if who == "You": return self.shut("tap_by", self.self_or(v), ["that_is_you"])
        if who: raise Refuse("trigger Taps", p.line)
        return self.shut("any_tapped", self.self_or(v), c)
    def t_Sacrificed(self, p):
        p.need("Origin", "Any")
        v = p.get("ValidCard") or ""
        if "Self" in v and "," in v:
            p.take("ValidCard"); who = p.take("ValidPlayer")
            return self.shut("sacrificed", self.self_or(v), self.of_whom(who))
        return super().t_Sacrificed(p)
    def t_AttackerBlockedByCreature(self, p):
        v, b = p.take("ValidCard") or "Creature", p.take("ValidBlocker") or "Creature"
        me = ("Card.Self", "Creature.Self")
        # (what it blocks is "it"; what blocks it is the blocker)
        if b in me: self.blocks_ = True; return self.shut("blocked", self.self_or(v), ["blocked_by_self"])
        if v in me and b == "Creature": return self.shut("blocked", "this")
        raise Refuse("trigger AttackerBlockedByCreature", p.line)
    def t_CounterAdded(self, p):
        v, k, n, by = (p.get(x) for x in ("ValidCard", "CounterType", "CounterAmount", "ValidSource"))
        def take():
            for x in ("ValidCard", "CounterType", "CounterAmount", "ValidSource"): p.take(x)
        if v == "Card.Self" and k and n and (m := re.fullmatch(r"EQ(\d+)", n)) and not by:
            take(); what = "src.counters" if k == "P1P1" else "src.mark:" + self.kind(k)
            return self.shut("puts", "this", ["then{%s >= %d and %s + -1 * amount <= %d}" % (what, int(m[1]), what, int(m[1]) - 1)])
        if not k and v and not n and by in (None, "You") and p.get("ActivationLimit") == "1":
            take(); return self.shut("puts", self.self_or(v), ["that_is_you"] if by else [])
        return super().t_CounterAdded(p)
    def t_Phase(self, p):
        ph, who, of = p.get("Phase"), p.get("ValidPlayer"), p.get("CheckDefinedPlayer")
        c = []
        if who == "You.descended": who = p["ValidPlayer"] = "You"; c.append("buried#noninstant nonsorcery you >= 1")
        if of in ("You.descended", "You.committedCrimeThisTurn"): p.take("CheckDefinedPlayer"); c.append({"You.descended": "buried#noninstant nonsorcery you >= 1"}.get(of) or self.no("trigger Phase", of))
        def took(*of):
            for k in of: p.take(k)
        if ph == "Draw" and who == "You": took("Phase", "ValidPlayer"); got = self.shut("draw_step", c=["your_turn"])
        elif ph == "EndCombat" and who in ("You", "Player", None): took("Phase", "ValidPlayer"); got = self.shut("combat_end", c=["your_turn"] if who == "You" else [])
        elif ph in ("Upkeep", "End of Turn", "Draw") and who in ("Player.EnchantedController", "Player.EquippedController"):
            took("Phase", "ValidPlayer"); got = self.shut({"Upkeep": "any_upkeep", "Draw": "draw_step"}.get(ph, "any_end"), c=["that{#bearer you} >= 1"])
        else: got = super().t_Phase(p)
        for t in got:
            if c: t["if"] = " and ".join(([t["if"]] if "if" in t else []) + c)
        return got
    def t_Attacks(self, p):
        who = p.get("Attacked"); c = {"Player.withMostLife": "most_life", "Player.controlsLand_GE8": "that{#land you} >= 8"}.get(who)
        if p.get("DefendingPlayerPoisoned") == "True": p.take("DefendingPlayerPoisoned"); c = "that{poison} >= 1"
        elif c: p.take("Attacked")
        got = super().t_Attacks(p)
        for t in got:
            if c: t["if"] = " and ".join(([t["if"]] if "if" in t else []) + [c])
        return got
    def t_SpellCast(self, p):
        one, sa = p.get("IsSingleTarget"), p.get("ValidSAonCard")
        if one == "True" and p.get("TargetsValid"):
            p.take("IsSingleTarget"); got = super().t_SpellCast(p)
            if [t["on"] for t in got] != ["aimed"]: raise Refuse("trigger SpellCast: IsSingleTarget$", p.line)
            got[0]["if"] = " and ".join(([got[0]["if"]] if "if" in got[0] else []) + ["amount >= 1"]); return got
        if sa and (m := re.fullmatch(r"Spell\.ManaSpent GE(\d+)", sa)):
            p.take("ValidSAonCard"); got = super().t_SpellCast(p)
            if len(got) != 1 or got[0]["on"] != "cast": raise Refuse("trigger SpellCast: ValidSAonCard$", p.line)
            got[0]["if"] = " and ".join(([got[0]["if"]] if "if" in got[0] else []) + [f"then{{spent >= {m[1]}}}"]); return got
        return super().t_SpellCast(p)
    ZONES = {"Exile": 1, "Hand": 2, "Library": 3}
    def t_ChangesZone(self, p):
        a, b, v = p.get("Origin"), p.get("Destination"), p.get("ValidCard") or ""
        def took():
            for k in ("Origin", "Destination", "ValidCard"): p.take(k)
        to = set((b or "").split(","))
        if a == "Battlefield" and to in ({"Graveyard", "Exile"}, {"Graveyard", "Command"}, {"Hand"}, {"Exile"}, {"Library"}) or a == "Battlefield" and "Graveyard" not in to and {"Exile", "Hand", "Library"} <= to:
            took(); got = []
            for x in v.split(","):
                f = self.self_or(x)
                if "Graveyard" in to: got.append({"on": "grave", "f": f})
                if to == {"Graveyard", "Command"}: continue
                if to - {"Graveyard"}: got.append({"on": "gone", "f": f, **({"if": "amount >= %d and amount <= %d" % ((self.ZONES[next(iter(to - {"Graveyard"}))],) * 2)} if len(to - {"Graveyard"}) == 1 else {})})
            return got
        if b == "Battlefield" and a == "Graveyard":
            took(); got = []
            for x in v.split(","):
                f = self.self_or(x.replace("+YouOwn", "")) if "Self" in x else self.self_or(x)
                got.append({"on": "enter_self"} if f == "this" else {"on": "enter", "f": f})
                got[-1]["if"] = "then{from_the_grave}"
            return got
        if a == "Graveyard" and b in ("Any", None) and v and "Self" not in v:
            took(); f, w = self.whose_f(v, "graveyard"); return self.shut("card_left", f, self.of_whom({"you": "You", "opp": "Opponent", None: None}[w]))
        if a == "Library" and b == "Graveyard" and v and "Self" not in v:
            took(); f, w = self.whose_f(v.replace("+!token", "").replace(".!token", ""), "graveyard"); return self.shut("sunk", f, self.of_whom({"you": "You", "opp": "Opponent", None: None}[w]))
        return super().t_ChangesZone(p)
    def t_ChangesZoneAll(self, p):
        a, b, v, first = p.get("Origin"), p.get("Destination"), p.get("ValidCards") or "", p.get("FirstTime")
        def took():
            for k in ("Origin", "Destination", "ValidCards", "FirstTime"): p.take(k)
        if "Self" in v: return super().t_ChangesZoneAll(p)
        if a in ("Any", None) and b == "Graveyard":
            took(); f, w = self.whose_f(v.replace("+!token", "").replace(".!token", ""), "graveyard"); c = self.of_whom({"you": "You", "opp": "Opponent", None: None}[w])
            return self.shut("buried", f, c, batch=True, **({"once": True} if first else {}))
        if a == "Battlefield" and b in ("Any", None) and not first: took(); return self.shut("leave", self.self_or(v), batch=True)
        return super().t_ChangesZoneAll(p)

    # ---- the other spell on a card
    def omens(self, h):
        """An Omen: another spell from hand, after which the card is shuffled into the library."""
        e, d = self.convert(), h.convert()
        if h.permanent or not h.is_("Sorcery") or XS & set(d) or set(d) & {"needs_x", "flashback", "protect"}: raise Refuse("two halves", "Omen")
        cost = payable(braces(h.head["ManaCost"]))
        self.lib.add_half(h.name, {"type": h.facts()["type"], "cost": cost, "colors": "".join(x for x in "WUBRG" if x in cost), "omen_of": self.name, "shuffled_back": True} | d)
        self.one("omen", h.name)
        return e | {"omen": h.name}
