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
    knows_worlds = True
    sums = False
    def __init__(self, lib, text, name=None):
        # ("each permanent of these that is the target": the target)
        text = re.sub(r"DB\$ PutCounterAll \| ValidCards\$ (Card|Creature|Permanent|Land)\.targetedBy \|", "DB$ PutCounter | Defined$ Targeted |", text)
        super().__init__(lib, text, name)
        # (a Curse: the player that it enchants is `Perm::mark`)
        self.curse = next((k[8:].split(":")[0] for k in self.k if re.match(r"Enchant:(Player|Opponent)\b", k)), None)
    entwined = None
    def convert(self, token=False):
        e = super().convert(token)
        if self.ciphers: self.encode(e)
        # (the price has to know the target: `clause` in src/loki.rs)
        if any("of" not in x for x in e.get("aim_less", [])) and "aura" not in e.get("equip", {}):
            f = (e.get("spell") or [{"do": ""}])[0]
            if f["do"] not in ("damage", "remove", "pump", "aim", "aim_trick", "counters", "tap") or f.get("may"): raise Refuse("static ReduceCost", "a target that isn't told")
        if self.stationed is not None:
            if not self.stationed: raise Refuse("keyword Station", "nothing at a threshold")
            e["station"] = {"n": self.stationed, "worth": 3.0, **({} if self.crafts else {"never_creature": True})}
        if self.recon:
            q = e.setdefault("equip", {"cost": ""}); q["cost"] = q["reconfigure"] = self.recon
        if self.sprees and "spree" not in e: raise Refuse("keyword Spree", "no modes")
        # (which colour: that of what the others have, or of what the own deck has)
        if re.search(r"\bhued\b", str(e)):
            e.setdefault("hue", "")
            if not e.get("mana"):
                e["hue_for"] = bool(re.search(r"can't attack you|[Ss]ources? of the chosen color|opponents control|they control|estroy target|that player loses", self.head.get("Oracle", "")))
                self.play = [x for x in self.play if x != "the colour is chosen from the deck's own"]; e.pop("play", None) if e.get("play") == "the colour is chosen from the deck's own" else None
        # ("an Aura you control dies": no creature, so that isn't what the engine calls dying)
        for t in e.get("trig", []):
            if t["on"] == "die" and t.get("f") not in (None, "bearer") and all("creature" not in x.split() and any(w[:1].isupper() and self.lib.kinds.get(w) not in (None, "CreatureTypes") for w in x.split()) for x in t["f"].split(" | ")): t["on"] = "grave"
        q = e.get("equip") or {}
        if q.get("takes"):
            # (who has the creature is settled as the Aura enters)
            if "'what': 'self'" in str(e): raise Refuse("static Continuous: GainControl$", "an Aura that moves on")
            q.pop("mine", None); q.pop("helps", None)
        # (what is only good when the creature dies is good for its own)
        elif set(q) <= {"cost", "aura"} and "aura" in q and any(t["on"] == "die" and t.get("f") == "bearer" for t in e.get("trig", [])): q["helps"] = q["mine"] = True
        # (whom it blocks and who blocks it is known only then)
        for a in e.get("act", []) + [a for l in e.get("lend", []) for a in l.get("act", [])]:
            if re.search(r"\b(blocks_src|blocked_by_src|unblocked)\b", str(a)): a["combat"] = True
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
    MARKED = ("Player.EnchantedBy", "Opponent.EnchantedBy", "EnchantedPlayer")
    def keyword_of(self, w, a, l):
        if w == "Enchant" and self.curse:
            if a[0] not in ("Player", "Opponent"): raise Refuse("Aura on something else", a[0])
            self.one("marks", True); self.e["cursed"] = "opp" if a[0] == "Opponent" else "foe" if "Curse" in self.svars.get("AttachAILogic", "") else "self"
            return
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
        if self.sprees and p.get("SP") == "Charm" and p.get("MinCharmNum") == "1" and p.get("CharmNum") == str(len(p["Choices"].split(","))): [p.take(k) for k in ("SP", "CharmNum", "MinCharmNum")]; return self.tiers(p, "Spree")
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
    # ---- day and night, werewolves
    def k_Daybound(self, a, l): self.bind(False, l)
    def k_Nightbound(self, a, l): self.bind(True, l)
    def bind(self, night, l):
        if not self.other_face: raise Refuse("keyword " + l, "no other face")
        self.one("bound", [self.other_face, night])
    def dawns(self, p):
        """It becomes day as this enters, if it is neither day nor night."""
        if p.get("ValidCard") == "Card.Self" and p.get("Destination") == "Battlefield" and p.get("DayTime") == "Neither" and re.fullmatch(r"DB\$ DayTime \| Value\$ Day *(\|.*)?", self.svars.get(p.get("ReplaceWith") or "", "")): [p.take(k) for k in list(p)]; self.one("dawn", True); return True
        return False
    def r_Moved(self, p):
        if self.dawns(p): return True
        return super().r_Moved(p)
    def x_DayTime(self, p, c):
        v = p.take("Value")
        if v not in ("Day", "Night", "Switch"): raise Refuse("effect DayTime", p.line)
        return [{"do": "sky", "to": v.lower()}]
    def t_DayTimeChanges(self, p): return self.shut("sky")
    def k_Saddle(self, a, l):
        self.one("crew", int(a[0])); a[1:]; self.one("saddle", True)
    # ---- keywords that the engine has for cards mapped by hand
    def k_Station(self, a, l): self.stationed = 0
    stationed = None
    def k_Reconfigure(self, a, l):
        self.recon = self.mana_cost(a[0], l); a[1:]
    recon = None
    def k_Spree(self, a, l): self.sprees = True
    sprees = False
    def k_Exploit(self, a, l):
        t = [x for x in self.t if re.match(r"Mode\$ Exploited\b", x)]
        if len(t) != 1: raise Refuse("keyword Exploit", l)
        self.exploits = t[0]; q = P(t[0])
        q.take("Mode"); q.need("ValidCard", "Creature"); q.need("ValidSource", "Card.Self"); q.need("TriggerZones", "Battlefield", "Any"); q.take("Secondary")
        fx = self.run(q.take("Execute"), Ctx("act", that=None, it="sacrificed")); q.done("trigger Exploited")
        # (the window for answers is for spells and abilities)
        if "'do': 'counter'" in str(fx): raise Refuse("keyword Exploit", l)
        self.trigs.append({"on": "enter_self", "do": [{"do": "exploit", "then": fx}]})
    exploits = None
    def k_Bargain(self, a, l):
        self.only_way(l)
        if "X" in self.head.get("ManaCost", ""): raise Refuse("keyword Bargain", l)
        self.one("other", {"name": "bargained", "cost": self.mana_cost(self.head["ManaCost"], l), "besides": True, "sac": "artifact you | enchantment you | token you"}); self.bargains = True
    bargains = False
    def k_Rampage(self, a, l): n = int(a[0]); self.trigs.append({"on": "stopped", "f": "this", "do": [{"do": "pump", **{k: f"{-n} + {n} * #creature blocks_it" for k in "pt"}}]})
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
    def tiers(self, p, word="Tiered"):
        of = []
        for x in p.take("Choices").split(","):
            q = P(self.svars[x]); cost = q.take("ModeCost"); q.take("PrecostDesc")
            fx = self.chain(q, Ctx("spell", spell=True))
            if "'do': 'counter'" in str(fx) or "'x'" in str(fx): raise Refuse("keyword " + word, self.svars[x])
            of.append({"cost": self.mana_cost(cost, cost), "do": fx})
        p.done("Charm"); self.e.pop("needs", None); self.e.pop("trick", None)
        if word == "Tiered": self.one("one_half", True)
        self.one("spree", of)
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
        if p.get("KW") == self.COLD and p.get("Duration") == "Permanent" and not set(p) & {"NumAtt", "NumDef", "TargetMax"}: return self.cold(p, c)
        k = p.get("KW") or ""
        if re.fullmatch(r"HIDDEN CARDNAME's power and toughness are switched\.?", k.strip()):
            p.take("KW"); self.e["note"] = join2(self.e.get("note", ""), "what changes its power or toughness later this turn isn't switched any more")
            if set(p) & {"NumAtt", "NumDef", "Duration"}: raise Refuse("keyword", k)
            def swap(w):
                x = {"it": "it", "self": "src"}.get(w) or self.no("what", w)
                return [{"do": "pump", "p": f"{x}.toughness + -1 * {x}.power", "t": f"{x}.power + -1 * {x}.toughness", **({"to": w} if w != "self" else {})}]
            return self.on_thing(p, c, swap, False)
        return self.with_gifts(super().x_Pump, p, c)
    COLD = "HIDDEN This card doesn't untap during your next untap step."
    def cold(self, p, c):
        """That it stays tapped once, in its controller's next untap step."""
        p.take("KW"); p.take("Duration"); p.take("IsCurse")
        def make(w):
            if w not in ("it", "self"): raise Refuse("pump that lasts", p.line)
            return [{"do": "stiffen"}] if w == "it" else [{"do": "exert"}]
        if "ValidTgts" in p: return self.on_thing(p, c, make, True)
        return make(self.thing(p.take("Defined"), c))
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
    # hints for Forge's own player: they mean nothing in the game
    HINTS = {"HasAttackEffect", "HasCombatEffect", "MustBeBlocked", "MustAttack", "AITap", "EquipMe", "EnchantMe", "SacMe", "NonStackingAttachEffect", "UntapMe", "AIEvaluationModifier", "TargetMe"}
    def plain(self, p):
        """What a static says in more than one way is said in one. True: nothing is left of it."""
        if "Station" in p and self.stationed is not None: return self.stations(p)
        if (v := p.get("AddSVar")):
            if not all(re.match(r"SVar:(%s):" % "|".join(self.HINTS), self.svars.get(x.strip(), "")) for x in v.split("&")): return False
            del p["AddSVar"]
        if not set(p) - {"Mode", "Affected", "AffectedDefined", "Description", "Secondary", "IsPresent"}: [p.take(k) for k in list(p)]; return True
        # ("two or more conditions": both)
        d = p.get("AffectedDefined")
        if d == "AttachedBy Self": d = "Equipped" if "Equipment" in self.head["Types"] else "Enchanted"
        if d == "Enchanted" and p.get("GainControl") == "You" and not set(p) - {"Mode", "AffectedDefined", "Affected", "GainControl", "Description"}:
            if not any(re.match(r"Enchant:Creature(\.|:|$)", k) for k in self.k): raise Refuse("static Continuous: GainControl$", p.line)
            [p.take(k) for k in list(p)]; self.eq["takes"] = True; return True
        # an Aura that leaves nothing of the creature but what it says
        if d == "Enchanted" and p.get("RemoveAllAbilities") == "True" and p.get("Affected") in (None, "Creature", "Permanent"):
            q = P(p.line); q.pop("AddSVar", None)
            for k in ("Mode", "AffectedDefined", "Affected", "RemoveAllAbilities"): q.take(k)
            a, b, ty, kw, hue = q.take("SetPower"), q.take("SetToughness"), q.take("AddType"), q.take("AddKeyword"), q.take("SetColor")
            types = [x.strip() for x in ty.split("&")] if ty else []
            subs = [x for x in types if x in self.lib.kinds]
            # ("it's a 1/1 creature": a creature it is anyway)
            if q.take("RemoveCardTypes"): types = [x for x in types if x != "Creature"]; self.e["note"] = join2(self.e.get("note", ""), "it stays an artifact or a land besides, if it is one")
            if set(types) - set(subs) or len(subs) > 1 or (a is None) != (b is None) or a and not (a + b).isdigit(): raise Refuse("static Continuous: RemoveAllAbilities$", p.line)
            drop = q.take("RemoveCreatureTypes")
            if bool(drop) != bool(subs): raise Refuse("static Continuous: RemoveAllAbilities$", p.line)
            q.done("static Continuous")
            self.eq["blank"] = True
            if a: self.eq["base"] = [int(a), int(b)]
            if subs: self.eq["sub"] = subs[0]; self.eq["still"] = True
            if kw: self.eq["kw"] = self.keywords(kw)
            if hue: self.e["note"] = join2(self.e.get("note", ""), "it keeps its colour")
            self.e.setdefault("value", 0)
            [p.take(k) for k in list(p)]; return True
        if p.get("Affected") == "Player" and p.get("SetMaxHandSize") == "Unlimited" and not set(p) - {"Mode", "Affected", "SetMaxHandSize", "Description"}: [p.take(k) for k in list(p)]; self.one("no_max_all", True); return True
        return False
    def stations(self, p):
        """What a Spacecraft or a Planet has with that many charge counters."""
        n = int(p.take("Station")); p.take("Mode"); p.need("AffectedDefined", "Self"); p.need("Affected", "Card"); self.charges("CHARGE")
        if self.conds(P(" | ".join(f"{k}$ {v}" for k, v in p.items() if k in ("CheckSVar", "SVarCompare", "IsPresent", "Condition")))): raise Refuse("keyword Station", p.line)
        if (t := p.take("AddType")) not in (None, "Creature"): raise Refuse("keyword Station", p.line)
        a, b = p.take("SetPower"), p.take("SetToughness")
        if t:
            if not (a and b and a.isdigit() and b.isdigit()) or "PT" in self.head and self.head["PT"] != f"{a}/{b}": raise Refuse("keyword Station", p.line)
            self.head["PT"] = f"{a}/{b}"; self.crafts = True
        elif a or b: raise Refuse("keyword Station", p.line)
        self.stationed = max(self.stationed, n)
        k = f"charge >= {n}"
        if (w := p.take("AddKeyword")): self.stats.append({"if": k, "kw": self.keywords(w)})
        old = {x: len(getattr(self, x)) for x in ("trigs", "acts", "stats")}; was = set(self.e)
        for x in filter(None, (p.take("AddTrigger") or "").split(" & ")): self.trigger(P(self.svars[x]))
        for x in filter(None, (p.take("AddAbility") or "").split(" & ")): self.ability(P(self.svars[x]))
        for x in filter(None, (p.take("AddStaticAbility") or "").split(" & ")): self.static(P(self.svars[x]))
        if set(self.e) - was - {"value", "play", "note", "mana"}: raise Refuse("keyword Station", str(sorted(set(self.e) - was)))
        if "mana" in self.e and "mana" not in was: raise Refuse("keyword Station", "a mana ability")
        for x, m in old.items():
            for e in getattr(self, x)[m:]: e["if"] = f"{k} and {e['if']}" if "if" in e else k
        for y in ("AddSVar", "Description"): p.take(y)
        p.done("keyword Station")
        return True
    crafts = False
    def s_CantPreventDamage(self, p):
        if set(p) - {"Mode", "Description"}: raise Refuse("static CantPreventDamage", p.line)
        self.one("sure_hits", True)
    def x_TapOrUntap(self, p, c):
        if p.get("TargetingPlayer") not in (None, "You") or p.get("Tapper") not in (None, "You"): raise Refuse("effect TapOrUntap", p.line)
        return super().x_TapOrUntap(p, c)
    def hurts_(self, q): return super().hurts_(q) or q.get("DB") == "Animate" and q.get("RemoveAllAbilities") == "True"
    def r_BeginPhase(self, p):
        if p.get("Phase") == "Draw" and p.get("Skip") == "True" and p.get("ValidPlayer") == "You" and not set(p) - {"Event", "ActiveZones", "ValidPlayer", "Phase", "Skip", "Description"}:
            [p.take(k) for k in list(p)]; self.one("no_draw_step", True); return True
        up = getattr(super(), "r_BeginPhase", None)
        return up(p) if up else False
    def x_Animate(self, p, c):
        if p.get("RemoveAllAbilities") != "True": return super().x_Animate(p, c)
        p.pop("RemoveAllAbilities")
        return self.stripped(p, c)
    def x_AnimateAll(self, p, c):
        if p.get("RemoveAllAbilities") != "True": return super().x_AnimateAll(p, c)
        p.pop("RemoveAllAbilities")
        return self.stripped(p, c, "each " + self.all(self.filt(p.take("ValidCards"))))
    def stripped(self, p, c, to=None):
        """It loses all abilities, and is another creature besides."""
        what = "Animate: RemoveAllAbilities$"
        dur, a, b = p.take("Duration"), p.take("Power"), p.take("Toughness")
        types, col, over, sole, kw = [t for t in (p.take("Types") or "").split(",") if t], p.take("Colors"), p.take("OverwriteColors"), p.take("RemoveCreatureTypes"), p.take("Keywords")
        if dur not in (None, "EndOfTurn", "Permanent") or (a is None) != (b is None) or any(self.lib.kinds.get(t) not in ("CreatureTypes", "Creature") for t in types) or col and not over or c.event == "cast_self": raise Refuse(what, p.line)
        def make(w):
            e = {"do": "shape", **({"to": w} if w != "self" else {}), "strip": True}
            if a is not None: e["pt"] = [self.num(a, c), self.num(b, c)]
            if types: e["sub"] = " ".join(types)
            if sole: e["sole"] = True
            if col: e["colors"] = "".join({"White": "W", "Blue": "U", "Black": "B", "Red": "R", "Green": "G"}.get(x.strip()) or self.no(what, col) for x in col.split(",") if x.strip() != "Colorless")
            if kw: e["kw"] = self.keywords(kw)
            if dur == "Permanent": e["lasting"] = True
            return [e]
        return make(to) if to else self.on_thing(p, c, make, not all("YouCtrl" in x for x in p.get("ValidTgts", "?").split(",")))
    def r_DamageDone(self, p):
        if not (self.curse and p.get("ValidTarget") in self.MARKED): return super().r_DamageDone(p)
        p["ValidTarget"] = "Player"; n = len(self.e.get("damage", []))
        r = super().r_DamageDone(p)
        if len(self.e.get("damage", [])) != n + 1: raise Refuse("replacement DamageDone", p.line)
        self.e["damage"][n]["who"] = "marked"
        return r
    def s_CantGainLife(self, p):
        if self.curse and p.get("ValidPlayer") in self.MARKED and not set(p) - {"Mode", "ValidPlayer", "Description"}:
            p.take("ValidPlayer"); self.one("no_gain_marked", True); return
        return super().s_CantGainLife(p)
    def s_ReduceCost(self, p):
        if p.get("OnlyFirstSpell") == "True" and p.get("Activator") == "You" and "Color" not in p and p.get("ValidCard") and not re.search("kicked|faceDown", p["ValidCard"]):
            p.take("OnlyFirstSpell")
            was = {k: self.e.pop(k) for k in ("less", "less_also", "less_self") if k in self.e}
            super().s_ReduceCost(p)
            if set(self.e) & {"less_also", "less_self"}: raise Refuse("static ReduceCost", p.line)
            self.e.setdefault("less_first", []).append(self.e.pop("less")); self.e |= was
            return
        if self.prices(p): return
        return super().s_ReduceCost(p)
    AT_WHAT = r"(?:^|,)(?:Spell|Player|You|Opponent)\b|\bX\b"
    def prices(self, p):
        """Colours off a cost, less for a target, all players' spells, cheaper abilities."""
        what = "static ReduceCost"
        t, v, own = p.get("Type"), p.get("ValidCard"), p.get("ValidCard") == "Card.Self"
        def amount():
            x = self.num(p.take("Amount") or "1", Ctx("static", itself=True)); k = self.conds(p)
            if k and not isinstance(x, int): raise Refuse(what, p.line)
            return f"{x} if {k}" if k else x
        if p.get("Color") and t == "Spell" and "ValidTarget" not in p:
            hues = p.take("Color").replace(" ", "")
            if not re.fullmatch("[0-9WUBRG]+", hues): raise Refuse(what, p.line)
            p.take("Type"); p.take("ValidCard")
            if own:
                p.need("EffectZone", "All"); p.need("Activator", "You"); self.one("hue_less", [hues, amount()]); p.done(what); return True
            if p.take("IgnoreGeneric") != "True" or p.take("Activator") != "You" or p.take("Amount") not in (None, "1") or not v or re.search("[0-9]", hues): raise Refuse(what, p.line)
            p.done(what); self.one("less_hues", [self.filt(v, stack=True), hues]); return True
        if p.get("ValidTarget") and t == "Spell" and "Color" not in p:
            at = p.take("ValidTarget")
            if re.search(self.AT_WHAT, at): raise Refuse(what, p.line)
            p.take("Type"); p.take("ValidCard")
            f = {"f": self.filt(re.sub(r"\+?inZoneBattlefield", "", at).replace(".,", ",").rstrip("."))}
            if own:
                p.need("EffectZone", "All"); p.need("Activator", "You")
                if self.many_targets(): raise Refuse(what, "more than one target")
            else:
                if p.take("Activator") != "You": raise Refuse(what, p.line)
                f["of"] = self.filt(v or "Card", stack=True); self.e["note"] = "only for spells with one target"
            self.e.setdefault("aim_less", []).append(f | {"n": amount()}); p.done(what); return True
        if t == "Spell" and v and not own and p.get("Activator") in (None, "Player") and p.get("Amount", "").isdigit() and not set(p) - {"Mode", "ValidCard", "Type", "Activator", "Amount", "Description"}:
            f = self.filt(v, stack=True)
            self.e.setdefault("dues", []).append({"n": -int(p["Amount"]), **({"f": f} if f != "any" else {}), "who": "players"})
            for k in list(p): p.take(k)
            return True
        s = p.get("ValidSpell")
        if s in ("Activated.Equip", "Activated.Cycling", "Activated.!ManaAbility") or t == "Ability" and not s and v:
            if p.get("ValidTarget"):
                if not own or s != "Activated.Equip" or not p.get("Amount", "").isdigit() or set(p) - {"Mode", "ValidTarget", "ValidSpell", "Amount", "ValidCard", "Description", "Type"}: raise Refuse(what, p.line)
                self.eq["less"] = f"{p['Amount']} if it_is {self.filt(p['ValidTarget'])}"
                for k in list(p): p.take(k)
                return True
            if own or s and p.get("Activator") != "You" or v and re.search("inZone(?!Battlefield)|Self", v): raise Refuse(what, p.line)
            p.need("AffectedZone", "Battlefield"); p.need("Activator", "You"); p.need("EffectZone", "Battlefield")
            for k in ("Type", "ValidSpell", "ValidCard"): p.take(k)
            least = p.take("MinMana")
            if least not in (None, "1"): raise Refuse(what, p.line)
            f = self.all(self.filt(v.replace("+inZoneBattlefield", ""))) if v and v != "Card" else ("Equipment you" if s == "Activated.Equip" else "you")
            n = amount(); p.done(what)
            self.one("thrift", {"f": f, **({"n": n} if n != 1 else {}), **({} if least else {"all": True}), **({"equips": True} if s == "Activated.Equip" else {}), **({"cycles": s == "Activated.Cycling"} if s in ("Activated.Cycling", "Activated.!ManaAbility") else {})})
            if s != "Activated.Cycling" and s != "Activated.Equip": self.says("mana that a mana ability of theirs costs stays as it is")
            return True
        return False
    def many_targets(self):
        """A spell whose price depends on its target must have exactly one."""
        s = self.text
        if re.search(r"Origin\$ (?!Library|Battlefield)\w+ .*ValidTgts|ValidTgts.*Origin\$ (?!Library|Battlefield)\w+|TgtZone\$", s): return True
        return len(re.findall(r"ValidTgts\$", s)) + sum(k.startswith("Enchant") for k in self.k) != 1 or re.search(r"TargetMax\$ (?!1\b)|TargetMin\$ 0", s)
    def s_RaiseCost(self, p):
        what, n, t, v = "static RaiseCost", p.get("Amount") or "", p.get("Type"), p.get("ValidCard")
        rest = set(p) - {"Mode", "Description", "Type", "Amount", "Secondary"}
        def did():
            for k in list(p): p.take(k)
        opp = p.get("Activator") in ("Opponent", "Player.Opponent")
        if t == "Spell" and n.isdigit() and p.get("ValidTarget") and opp and rest == {"ValidTarget", "Activator"} and not re.search(self.AT_WHAT, p["ValidTarget"]):
            f = self.all(self.filt(re.sub(r"\+?inZoneBattlefield", "", p["ValidTarget"]).replace(".,", ",").rstrip(".")))
            self.one("aim_tax", ["this" if f == "this" else f, int(n)]); self.e["aim_tax_once"] = True; did(); return
        if t == "Spell" and n.isdigit() and v == "Card.Self" and p.get("EffectZone") == "All":
            if rest == {"ValidCard", "EffectZone", "ValidTarget"} and not re.search(self.AT_WHAT, p["ValidTarget"]) and not self.many_targets():
                self.e.setdefault("aim_less", []).append({"f": self.filt(p["ValidTarget"]), "n": -int(n)}); did(); return
            if rest == {"ValidCard", "EffectZone", "Condition"} and p["Condition"] == "NotPlayerTurn": self.one("less_self", f"-{n} if not your_turn"); did(); return
        if t == "Spell" and v and "Self" not in v and p.get("Activator") == "You":
            if rest == {"ValidCard", "Activator", "Cost"} and re.fullmatch("[WUBRG]", p["Cost"]): self.one("dearer", [self.filt(v, stack=True), p["Cost"]]); did(); return
            if rest == {"ValidCard", "Activator"} and n.isdigit(): self.e.setdefault("dues", []).append({"n": int(n), "f": self.filt(v, stack=True), "who": "you"}); did(); return
        if p.get("ValidSpell") == "Activated.!ManaAbility" and v == "Card" and n.isdigit() and rest == {"ValidSpell", "ValidCard"}:
            self.one("thrift", {"f": "any", "n": -int(n), "cycles": False}); did(); return
        if v or p.get("ValidTarget"): 
            up = getattr(super(), "s_RaiseCost", None)
            if up and "ValidTarget" not in p and "Cost" not in p and v and "Self" not in v: return up(p)
        raise Refuse(what, p.line)
    SPANS = {None: "turn", "Permanent": "ever", "UntilTheEndOfYourNextTurn": "next_turn"}
    def x_Effect(self, p, c):
        # what has been exiled may be played
        st = [self.svars.get(x.strip(), "") for x in (p.get("StaticAbilities") or "").split(",")]
        plays = [s for s in st if "MayPlay$ True" in s and "AffectedZone$ Exile" in s and "IsRemembered" in s]
        if len(plays) == 1 and p.get("RememberObjects") in ("Remembered", "RememberedCard", "Imprinted") and c.moved == "exile" and not set(p) - {"DB", "AB", "SP", "RememberObjects", "StaticAbilities", "Duration", "ForgetOnMoved", "ExileOnMoved", "SubAbility", "EffectOwner", "Name", "SpellDescription", "StackDescription"} and p.get("EffectOwner") in (None, "You"):
            s = P(plays[0]); any_ = False
            for x in st:
                if x is plays[0] or x == plays[0]: continue
                if not re.fullmatch(r"Mode\$ ManaConvert \| ValidPlayer\$ You \| ValidCard\$ Card\.IsRemembered \| ValidSA\$ Spell\.MayPlaySource \| ManaConversion\$ [^|]*Any(Color|Type) *(\|.*)?", x) or "C->" in x: raise Refuse("effect Effect", p.line)
                any_ = True
            for k in ("Mode", "MayPlay", "AffectedZone", "Secondary", "MayLookAt"): s.take(k)
            s.need("EffectZone", "Command")
            any_ = bool(s.take("MayPlayIgnoreColor") or s.take("MayPlayIgnoreType")) or any_
            free = bool(s.take("MayPlayWithoutManaCost"))
            f = self.filt(self.less(s.take("Affected"), "IsRemembered").replace("+nonLand", "+nonLand"), "graveyard"); s.done("effect Effect")
            until = self.SPANS.get(p.get("Duration"))
            if not until: raise Refuse("effect Effect", p.line)
            for k in list(p):
                if k != "SubAbility": p.take(k)
            return [{"do": "let_play", "until": until, **({"free": True} if free else {}), **({"any": True} if any_ else {}), **({"f": f} if f != "any" else {})}]
        return super().x_Effect(p, c)
    THEIRS = ("Player.Opponent", "TriggeredTarget", "TriggeredPlayer", "TriggeredDefendingPlayer", "Player", "Opponent")
    def known_chain(self, api, p, sub, c):
        # (that is about one's own library)
        if api == "Dig" and ("ValidTgts" in p or p.get("Defined") in self.THEIRS): return None
        return super().known_chain(api, p, sub, c)
    def x_Dig(self, p, c):
        # (all of the top cards of somebody else's library, exiled)
        if "ValidTgts" in p and p["ValidTgts"] in ("Opponent", "Player", "Player.Opponent") or p.get("Defined") in self.THEIRS:
            n = p.get("DigNum")
            if p.get("DestinationZone") == "Exile" and "DestinationZone2" not in p and (p.get("ChangeNum") == "All" or n == "1" or p.get("ChangeNum") == n) and not p.get("Optional") and p.get("ChangeValid") in (None, "Card") and ("ExileFaceDown" not in p or p.get("WithMayLook") == "True"):
                if p.take("ExileFaceDown"): p.take("WithMayLook"); self.says("exiled face down: nobody forgets here what it is")
                for k in ("DigNum", "DestinationZone", "RememberChanged", "ChangeNum", "ChangeValid", "Reveal", "Mandatory"): p.take(k)
                m = self.num(n, c)
                return self.on_player(p, c, lambda w: [{"do": "move", "from": "library", "top": m, "every": True, "whose": w, "to": "exile"}])
        return super().x_Dig(p, c)
    anyones = ("Creature", "Creature.Other", "Creature.YouDontCtrl+Other", "Creature.OppCtrl+Other")
    def duel(self, p, q, c):
        if q.get("TargetUnique") == "True" and q.get("ValidTgts") in ("Creature.YouDontCtrl", "Creature.OppCtrl", "Creature.YouDontCtrl,Planeswalker.YouDontCtrl", "Creature.OppCtrl,Planeswalker.OppCtrl", "Creature", "Creature,Planeswalker,Battle", "Creature,Planeswalker"): q.pop("TargetUnique")
        return super().duel(p, q, c)
    def x_ManifestDread(self, p, c):
        n = self.num(p.take("Amount") or "1", c)
        return [{"do": "manifest_dread", **({"n": n} if n != 1 else {})}]
    def x_Manifest(self, p, c):
        # (from the top of one's own library)
        if p.take("Amount") not in (None, "1") or p.take("Defined") not in (None, "TopOfLibrary"): raise Refuse("effect Manifest", p.line)
        w = self.players(p.take("DefinedPlayer"), c)
        return [{"do": "manifest", "who": w}]
    def x_Token(self, p, c):
        # (they attack without being tapped)
        awake = p.get("TokenAttacking") == "True" and "TokenTapped" not in p and c.event in ("attack_self", "attack", "attack_with")
        # (several with haste for the turn)
        many = p.get("PumpKeywords") == "Haste" and p.get("PumpDuration") == "EOT" and (p.get("TokenAmount") or "1") != "1" and p.get("TokenOwner") in (None, "You") and not set(p) & {"TokenAttacking", "AtEOT", "TokenTapped", "RememberTokens", "ImprintTokens"} and not self.next_
        if awake: p["TokenTapped"] = "True"
        if many: [p.pop(k) for k in ("PumpKeywords", "PumpDuration")]
        fx = super().x_Token(p, c)
        if awake:
            for e in fx:
                if e.get("do") == "attacking_token": e["awake"] = True
        if many: fx = [{"do": "track", "to": "battlefield", "fx": fx}, {"do": "pump", "kw": "haste", "to": "each moved"}]
        return fx
    def x_ChangeZone(self, p, c):
        # it comes back with its other face up
        if p.get("Transformed") == "True" and p.get("Origin") == "Graveyard" and p.get("Destination") == "Battlefield" and self.other_face and p.get("Defined", "Self") in ("Self", "TriggeredNewCardLKICopy", "TriggeredCardLKICopy", "CorrectedSelf") \
           and (p.get("Defined", "Self") == "Self" or c.itself) and "ValidTgts" not in p:
            for k in ("Transformed", "Origin", "Destination", "Defined"): p.take(k)
            mine = p.take("GainControl"); name = self.other_face
            if mine not in (None, "True", "You"): raise Refuse("ChangeZone", p.line)
            return [{"do": "back_as", "name": name, **({"mine": True} if mine else {})}]
        # ("from a single graveyard")
        if p.get("TargetsWithSameController") == "True" and p.get("Origin") == "Graveyard" and p.get("Destination") == "Exile":
            p.take("TargetsWithSameController")
            fx = super().x_ChangeZone(p, c)
            m = [e for e in fx if e.get("do") == "move"]
            if len(m) != 1 or not m[0].get("aim"): raise Refuse("ChangeZone: TargetsWithSameController$", p.line)
            m[0]["single"] = True
            return fx
        return super().x_ChangeZone(p, c)
    def s_Continuous(self, p):
        if self.plain(p): return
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
        if len(a) > 3 and not a[1] and not a[2] and (m := re.fullmatch(r"ReduceCost\$ (\w+)", a[3])) and "less" not in self.eq:
            x = self.svars.get(m[1], "")
            self.eq["less"] = {"Targeted$CardPower": "it.power", "Targeted$CardCounters.P1P1": "it.plus"}.get(x) or ("" if "Targeted" in x else self.num(m[1], Ctx("static", itself=True))) or self.no("keyword Equip", ":".join(a))
            a[0:]; a = [a[0]]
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
    # words of filters (src/late.rs, `Late`): wherever a card is / for permanents only
    def wants(self, p, t, low, fx):
        """A card of one's own in exile; and "choose one. If ..., you may choose both"."""
        m = fx[0] if fx else {}
        if (p.get("SP") or p.get("AB")) == "Charm" and m.get("do") == "if" and m.get("else") and m["else"][0]["do"] == "choose" and m["then"][0].get("of") == m["else"][0].get("of"): return self.wants_modes(p, m["else"][0])
        while m.get("do") == "track": m = m["fx"][0]
        if m.get("do") == "move" and m.get("aim") and not m.get("may") and m["from"] == "exile" and m.get("whose", "you") == "you" and isinstance(m.get("n", 1), int) and (p.get("SP") or p.get("AB")) != "Charm":
            return f"exile#{m.get('f', 'any')} >= {m.get('n', 1)}" + self.wants_more(p)
        return super().wants(p, t, low, fx)
    ANY = {"withFlashback": "with_flashback", "AdventureCard": "adventure", "hasABasicLandType": "basic_type", "nonSnow": "nonsnow"}
    LIVE = {"IsSaddled": "saddled", "!attacking": "unattacking", "!blocking": "unblocking", "unblocked": "unblocked", "IsRenowned": "renowned", "IsMonstrous": "monstrous", "greatestPower": "mightiest",
            "EnchantedBy Aura.YouCtrl": "aura_yours", "EnchantedBy Aura.Other": "aura_other", "CrewedThisTurn": "crewed_src"}
    # (about what an effect or an event calls "it" / about the source)
    PAIRS = {"blockingTriggeredAttacker": "blocks_it", "blockingSource": "blocks_src", "blockedBySource": "blocked_by_src"}
    def one_word(self, w, words, zone, stack, s):
        c = self.about; here = zone == "battlefield" and not stack
        if re.fullmatch("(White|Blue|Black|Red|Green)Source", w): return w[:-6].lower()
        if self.curse and zone == "graveyard" and w == "EnchantedPlayerOwn": return "own_marked"
        if self.curse and here and w in ("EnchantedPlayerCtr", "EnchantedPlayerCtrl"): return "of_marked"
        if self.curse and here and w in ("EnchantedPlayerCtrl", "attacking EnchantedPlayer", "EnchantedPlayerOwn"): return {"EnchantedPlayerCtrl": "of_marked", "EnchantedPlayerOwn": "own_marked"}.get(w, "at_marked")
        # (a spell is its controller's: who owns it is another matter)
        if stack and w in ("YouDontOwn", "OppOwn"): return "borrowed"
        if here and w == "!EnchantedBy" and not (c and c.granted): return "unworn"
        if w in self.ANY: return self.ANY[w]
        if here and w in self.LIVE: return self.LIVE[w]
        if here and w == "blockingSource" or w == "blockedBySource" and here: return self.PAIRS[w]
        if here and w == "blockingTriggeredAttacker" and c and c.it == "event": return "blocks_it"
        if (m := re.fullmatch(r"totalPT_LE(\d+)", w)) and here: return f"sum<={m[1]}"
        if here and not (c and c.granted) and w in ("DamagedBy", "DamagedBy Equipped", "DamagedBy Enchanted", "DamagedBy AttachedTo") and self.permanent: return "wounded_by_src" if w == "DamagedBy" else "wounded_by_bearer"
        if w == "ThisTurnEnteredFrom_Battlefield" and zone == "graveyard": return "recent"
        if w == "ChosenColor" and getattr(self, "color_chosen", False) and zone in ("battlefield",): self.says("the colour is chosen from the deck's own"); return "hued"
        # (each of the others than what this effect is about)
        if w in ("NotDefinedTargeted", "!targetedBy") and c and c.it == "target": return "notit"
        if w in ("!TriggeredCard", "!TriggeredCardLKICopy", "NotDefinedTriggeredCard", "NotDefinedTriggeredCardLKICopy") and c and c.it == "event" and here: return "notit"
        if w == "NotDefinedTriggeredTarget" and c and c.event == "touched" and c.it == "event" and here: return "notit"
        if (m := re.fullmatch(r"sharesCreatureTypeWith(?: (\w+))?", w)):
            who = re.sub("LKICopy$", "", m[1] or "")
            if who in ("", "Self") and self.is_("Creature") or not who and c and c.granted: return "kin_src"
            if c and (who == "TriggeredCard" and c.it == "event" or who == "Sacrificed" and c.it == "sacrificed" or who in ("Targeted", "ParentTarget") and c.it == "target"): return "kin_it"
        return super().one_word(w, words, zone, stack, s)
    LOST = {"SacrificedThisTurn": "sacrificed#", "CardsDiscardedThisTurn": "discarded#"}
    def known(self, v, c):
        n = self.known_late(v, c or self.when)
        return super().known(v, c) if n is None else n
    def known_late(self, v, c):
        ev = c.event if c else None
        if v == "TriggerCount$Amount" and ev in ("swollen", "scried", "surveiled", "puts"): return "amount"
        if v in ("TriggeredCard$CastTotalManaSpent", "TriggeredCardLKICopy$CastTotalManaSpent", "TriggeredSpellAbility$CastTotalManaSpent") and ev in ("cast", "magecraft"): return "spent"
        # ("that much damage": all that those creatures dealt)
        if v == "TriggerCount$DamageAmount" and ev == "hit_any": self.sums = True; return "x"
        if v in ("TriggeredDefendingPlayer$LifeTotal", "TriggeredPlayer$LifeTotal", "TriggeredTarget$LifeTotal") and (ev or "").startswith("attack") and c.that == "event": return "that_life"
        if v == "Count$OppGreatestLifeTotal": return "opps_max{life}"
        if (m := re.fullmatch(r"Triggered(Card|Attacker|Source)(?:LKICopy)?\$Valid ([^$]+)", v)) and c and (c.itself or c.it == "event"):
            f = self.filt(m[2])
            return Num(0, [(1, ("?src_is " if c.itself else "?it_is ") + f)])
        if v == "Count$ResolvedThisTurn" and c and not c.spell: self.ticking = True; return "ticks"
        if v == "TriggerCount$ScryNum" and ev == "scried": return "amount"
        if v == "Count$YourSpeed": return "speed"
        if self.curse and (m := re.fullmatch(r"Count\$ThisTurnEntered_Graveyard_Card\.EnchantedPlayerOwn\+!token", v or "")): return "buried#own_marked"
        if v == "Count$YouDescendedThisTurn": return "buried#noninstant nonsorcery you"
        if (m := re.fullmatch(r"Count\$Void\.(\d+)\.(\d+)", v)): return self.either(int(m[1]), int(m[2]), "left#nonland + warps >= 1")
        if (m := re.fullmatch(r"Count\$Revolt\.(\d+)\.(\d+)", v)): return self.either(int(m[1]), int(m[2]), "left#you >= 1")
        if (m := re.fullmatch(r"Count\$ValidExile ([^$]+)", v)):
            a = m[1].split(",")
            if self.keeps() and all(re.search(r"\bExiledWithSource\b", x) for x in a): return "kept#" + self.filt(self.less(m[1], "ExiledWithSource"), "graveyard")
            if all(re.search(r"\bYouOwn\b", x) for x in a): return "exile#" + self.filt(self.less(m[1], "YouOwn"), "graveyard")
            if all(re.search(r"\bOppOwn\b", x) for x in a): return "exiled_opp#" + self.filt(self.less(m[1], "OppOwn"), "graveyard")
        if (m := re.fullmatch(r"PlayerCount(PropertyYou|Opponents|RegisteredOpponents|Players)\$(Highest)?(SacrificedThisTurn|CardsDiscardedThisTurn|LifeLostThisTurn)(?: ([^$]+))?", v)):
            who, top, what, f = m.groups()
            if what == "LifeLostThisTurn": return {"PropertyYou": "life_lost"}.get(who) or (("players" if who == "Players" else "opps") + ("_max" if top else "_sum") + "{life_lost}" if top or who != "Players" else None)
            if top: return None
            x = self.filt(f or "Card", stack=True) if f else "any"
            if set(x.replace("|", " ").split()) & {"fresh", "bearer", "attacking", "tapped", "untapped", "equipped", "enchanted", "blocking", "you", "opp"}: return None
            return self.LOST[what] + " | ".join(join("" if y == "any" else y, {"PropertyYou": "you", "Players": ""}.get(who, "opp")) or "any" for y in x.split(" | "))
        if (m := re.fullmatch(r"PlayerCount(Players|Opponents|RegisteredOpponents)\$HasPropertyLostLifeThisTurn", v)): return "opps_if{life_lost >= 1}" if m[1] != "Players" else Num(0, [(1, "opps_if{life_lost >= 1}"), (1, "?life_lost >= 1")])
        # "defending player controls ...": as that player would count
        if (m := re.fullmatch(r"Count\$Valid(Graveyard|Hand|Library)? ([^$]+)", v)) and re.search(r"\bDefenderCtrl\b", m[2]) and c and c.that == "event" and ev in ("attack", "attack_self", "slips"):
            x = self.player_num(f"Valid{m[1] or ''} " + m[2].replace("DefenderCtrl", "YouCtrl")) if m[1] != "Hand" else "hand"
            return x and "that{%s}" % x
        if v == "Count$YourStartingLife": return Num(40)
        return None
    def conds(self, p, pre="", c=None):
        k = "Condition" if pre else ""
        out = []
        # a Case: "to solve", "solved"
        for x in ("Condition", "Activation"):
            if not pre and p.get(x) == "Solved" and "Case" in self.subs: p.pop(x); out.append("solved")
        pn = k + "Present" if pre else "IsPresent"
        for x in (pn, "IsPresent2"):
            if p.get(x) in ("Card.Self+!IsSolved", "Card.Self+IsSolved") and "Case" in self.subs: out.append("not solved" if "!" in p.pop(x) else "solved")
        if (m := re.fullmatch(r"(?:Card|Creature)\.Self\+counters_(GE|LE|EQ|GT|LT)(\d+)_M1M1", p.get(pn) or "")) and not p.get(k + "Compare" if pre else "PresentCompare"):
            p.pop(pn); out.append(self.compare(Num(0, [(1, "src.mark:-1/-1")]), m[1] + m[2]))
        if not pre and p.get("LifeTotal") == "You" and re.fullmatch(r"(GE|LE|EQ|GT|LT)\d+", p.get("LifeAmount") or ""):
            p.pop("LifeTotal"); out.append(self.compare(Num(0, [(1, "life")]), p.pop("LifeAmount")))
        if not pre and p.get("PresentPlayer") == "You" and p.get("PresentZone") == "Graveyard" and re.fullmatch(r"\w+", p.get("IsPresent") or ""):
            p.pop("PresentPlayer"); p["IsPresent"] += ".YouOwn"
        if not pre and "CheckSecondSVar" in p and "CheckSVar" in p:
            x, y = p.pop("CheckSecondSVar"), p.pop("SecondSVarCompare", None); out.append(self.compare(self.expr(x, c or self.when), y or "GE1", c or self.when))
        r = super().conds(p, pre, c)
        return " and ".join(out + [r] if r else out) or None
    def s_TapPowerValue(self, p):
        if p.get("ValidSA") in ("Activated.Saddle+Mount,Activated.Crew+Vehicle", "Activated.Crew+Vehicle,Activated.Saddle+Mount"): p["ValidSA"] = "Activated.Crew+Vehicle"
        return super().s_TapPowerValue(p)
    def compare(self, n, cmp, c=None):
        # (a number that stands in the place of its name)
        if (m := re.fullmatch(r"(GE|GT|LE|LT|EQ|NE)(Count\$.+)", cmp)) and self.known(m[2], c) is not None:
            cmp = m[1] + "There"; self.svars["There"] = m[2]
        return super().compare(n, cmp, c)
    def x_AlterAttribute(self, p, c):
        if p.get("Attributes") == "Saddled" and p.get("Duration") in (None, "EndOfTurn"):
            p.take("Attributes"); p.take("Duration")
            return self.on_thing(p, c, lambda w: [{"do": "mounted", "to": w}], False)
        if p.get("Attributes") == "Solved" and p.get("Defined") in (None, "Self") and "Case" in self.subs: p.take("Attributes"); p.take("Defined"); return [{"do": "solve"}]
        return super().x_AlterAttribute(p, c)
    def less(self, f, w): return re.sub(r"\+?\b%s\b" % w, "", f).replace(".+", ".").replace(".,", ",").rstrip(".")
    def modified(self, n, mods, v0, c):
        # (half of a number that is known)
        if mods in ("/HalfUp", "/HalfDown") and not n.terms: return Num((n.k + (mods == "/HalfUp")) // 2)
        return super().modified(n, mods, v0, c)
    def target(self, p, **k):
        # ("up to X target creatures", where X is a number that is known)
        if p.get("TargetMax") == "MaxTgts" and "MaxTgts" in self.svars and not self.svars["MaxTgts"].startswith("Count$Valid"): raise Refuse("targets", "TargetMax$ MaxTgts")
        return super().target(p, **k)
    def x_DealDamage(self, p, c):
        # ("if it would die this turn, exile it instead")
        d = p.get("ReplaceDyingDefined")
        if d in ("Targeted", "ThisTargetedCard", "Targeted.Creature", "ThisTargetedCard.Creature") and p.get("ValidTgts") and p.get("TargetMax") in (None, "1") and not p.get("DividedAsYouChoose"):
            p.pop("ReplaceDyingDefined")
            fx = self.x_DealDamage(p, c)
            if not (len(fx) == 1 and fx[0].get("do") in ("damage", "aim", "may")): raise Refuse("DealDamage: ReplaceDyingDefined$", p.line)
            (fx[0]["fx"] if fx[0]["do"] in ("aim", "may") else fx).append({"do": "singe"})
            return fx
        if p.get("DividedAsYouChoose") and (p.get("TargetMax") or "").isdigit() and (not (n := p.get("NumDmg") or "").isdigit() or int(n) > int(p["TargetMax"])): raise Refuse("damage divided", p.line)
        return super().x_DealDamage(p, c)
    def x_Sacrifice(self, p, c):
        # (who sacrifices is who decides)
        if p.get("Optional") == "True" and p.get("Defined") not in (None, "You", "Self") and p.get("SacValid"):
            w = self.players(p.get("Defined"), c); fx = super().x_Sacrifice(p, c)
            if w == "you": return fx
            if len(fx) != 1 or fx[0].get("do") != "sacrifice" or w != "that_player": raise Refuse("sacrifice", p.line)
            p.take("Optional"); return [{"do": "as", "who": w, "fx": [{"do": "may", "fx": [{**fx[0], "who": "you"}]}]}]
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
        if self.curse and d in self.MARKED: return "marked_player"
        if self.curse and d in ("Player.Opponent+controlsCreature.attacking Player.EnchantedBy", "Opponent.controlsCreature.attacking Player.EnchantedBy"): return "attacker"
        if ev == "slips" and d in ("TriggeredDefendingPlayer", "TriggeredDefender", "DefendingPlayer"): return "that_player"
        if ev == "touched" and d in ("TriggeredSourceSAController", "TriggeredSourceController", "TriggeredActivator"): return "that_player"
        if ev in ("cycled", "scried", "surveiled", "spread") and d in ("TriggeredPlayer", "TriggeredCardController", "TriggeredCardOwner"): return "that_player"
        return super().players(d, c)
    # only to be in the graveyard: these events reach what lies there (`emit` in src/game.rs)
    BURIED = {"upkeep", "end", "enter", "die", "cast", "draw", "gain_life", "discards", "play_land", "sacrificed", "leave", "grave", "attack", "cycled", "scried", "surveiled", "spread", "gone", "buried"}
    def trigger(self, p, granted=False):
        for k, w in (("WerewolfTransformCondition", "quiet_turn"), ("WerewolfUntransformCondition", "busy_turn")):
            if p.get(k) == "True": p.pop(k); self.late_if = w
        if self.exploits and p.line == self.exploits: [p.take(k) for k in list(p)]; return []
        # (it happens without the stack: nobody can tell)
        if p.get("Static") == "True" and p.get("Mode") in ("Phase", "Drawn", "Attacks", "DamageDone", "ChangesZone", "SpellCast", "Untaps"): p.pop("Static")
        # (it lies there, or it wouldn't trigger)
        if p.get("PresentZone") == "Graveyard" == p.get("TriggerZones") and p.get("IsPresent") in ("Card.StrictlySelf", "Card.Self") and not p.get("PresentCompare"): [p.pop(k) for k in ("PresentZone", "IsPresent")]
        n = len(self.trigs); self.sums = False; about = False
        if self.curse:
            q = self.svars.get(p.get("Execute") or "", "")
            if p.get("Mode") == "Phase" and p.get("ValidPlayer") in self.MARKED:
                for ph, more, key in (("Main2", "DB$ AddPhase | ExtraPhase$ Beginning", "second_beginning"), (None, "DB$ AddPhase | ExtraPhase$ Upkeep", "haze")):
                    if p.get("Phase") == ph and (ph or p.get("FirstUpkeep") == "True") and q.startswith(more) and not set(P(q)) - {"DB", "ExtraPhase", "ExtraPhaseDelayedTrigger", "FollowedBy", "SpellDescription", "AfterPhase"}:
                        [p.take(k) for k in list(p)]; self.one(key, True); self.e["value"] = {"haze": 1.5, "second_beginning": 6.0}[key]; return []
            for k in ("ValidPlayer", "ValidActivatingPlayer", "AttackedTarget", "ValidTarget", "Attacked"):
                if p.get(k) in self.MARKED: p[k] = "Player"; about = True
            if about and p.get("Mode") == "AttackersDeclared": p["Mode"] = "AttackersDeclaredOneTarget"
            if p.get("Mode") == "Drawn" and p.get("ValidCard") == "Card.OwnedBy Player.EnchantedBy" and "Number" not in p: p["ValidCard"] = "Card.YouOwn"; about = "drawn"
        r = self.trigger_of(p, granted)
        if about:
            if len(self.trigs) == n: raise Refuse("trigger", "about the enchanted player")
            for t in self.trigs[n:]:
                if about == "drawn": t["if"] = t["if"].replace("that_is_you", "that_is_marked")
                else: t["if"] = "that_is_marked" + (" and " + t["if"] if "if" in t else "")
        if self.sums:
            for t in self.trigs[n:] + ([x for x in r if isinstance(x, dict)] if isinstance(r, list) else []):
                if t.get("on") == "hit_any": t["sum"] = True
        self.sums = False
        return r
    def trigger_of(self, p, granted):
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
    def by_whom(self, on, p): return self.shut(on, c=self.of_whom(p.take("ValidPlayer")))
    def t_Scry(self, p): return self.by_whom("scried", p)
    def t_Surveil(self, p): return self.by_whom("surveiled", p)
    def t_Proliferate(self, p): return self.by_whom("spread", p)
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
    late_if = None
    def t_Phase(self, p):
        if self.late_if:
            w, self.late_if = self.late_if, None
            if p.get("Phase") != "Upkeep" or "ValidPlayer" in p: raise Refuse("trigger Phase", p.line)
            p.take("Phase"); return self.shut("any_upkeep", c=[w])
        return self.t_Phase_(p)
    def t_Phase_(self, p):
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
        if who == "Player": p.pop("Attacked"); c = "it_is at_player"
        if p.get("DefendingPlayerPoisoned") == "True": p.take("DefendingPlayerPoisoned"); c = "that{poison} >= 1"
        elif c: p.take("Attacked")
        got = super().t_Attacks(p)
        for t in got:
            if c: t["if"] = " and ".join(([t["if"]] if "if" in t else []) + [c if not (c == "it_is at_player" and t["on"] == "attack_self") else "src_is at_player"])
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
