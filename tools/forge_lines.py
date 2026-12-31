"""The lines of Forge's card scripts (K: keywords, A: abilities, T: triggers, S: statics, R: replacements) as the fields of our entries.
See tools/from_forge.py; what an ability does is in tools/forge_effects.py."""
import re

from from_forge import P, Num, Refuse, Ctx, KEYWORDS, TYPES, PLAIN, payable, braces, hues, join, COLORS
from forge_worth import prize, worth

BASICS = dict(Plains="W", Island="U", Swamp="B", Mountain="R", Forest="G")
# keywords that only matter while a deck is built, or that the engine doesn't miss
NOTHING = {"Partner", "Doctor's companion", "Choose a Background", "CARDNAME can be your commander.", "Friends forever", "Devoid"}
FLAGS = {"Storm": "storm", "Convoke": "convoke", "Delve": "delve", "Improvise": "improvise", "Demonstrate": "demonstrate", "Rebound": "rebound", "Retrace": "retrace", "Split second": "split_second"}
WALKS = {"Swamp": "swampwalk", "Island": "islandwalk", "Land.nonBasic": "nonbasic_landwalk"}


def text_keywords(text):
    """The keywords that the engine reads from the rules text by itself: lines that are nothing but keywords."""
    out = []
    for l in text.split("\n"):
        w = [x.strip().lower().replace(" ", "_") for x in l.split(" (")[0].split(",")]
        if all(x in KEYWORDS for x in w): out += w
    return out


class Fields(list):
    """The fields of a K: line after its keyword. A field that nobody has read refuses the card, as a parameter does (`P.done`): its cost may depend on
    something, or it may hold only for some cards. (The words for the reader come last: "K:Equip:2:Creature.Legendary+YouCtrl:legendary creature".)"""
    def __init__(self, a): super().__init__(a); self.used = set()
    def __getitem__(self, k):
        self.used |= set(range(*k.indices(len(self)))) if isinstance(k, slice) else {k % max(len(self), 1)}
        return super().__getitem__(k)
    def done(self, w, l):
        left = [x for k, x in enumerate(self) if k not in self.used and x and not x.startswith("Flavor") and (w, x) != ("ETBReplacement", "Other") and not (k == len(self) - 1 and WORDS.get(w) == k)]
        if left: raise Refuse(f"keyword {w}: a field", l)


# in which field the words for the reader stand
WORDS = {"Enchant": 1, "Protection": 1, "Landwalk": 1, "Affinity": 1, "Partner with": 1, "Partner": 0, "TypeCycling": 2, "Equip": 2, "etbCounter": 3}


class Lines:
    level_costs = ()
    its = ()   # (events with an "it" that only src/sets.rs asks for)
    asks_paid = False
    def proofread(self):
        """Scripts have mistakes too: the costs of the abilities have to be those that the card's text shows."""
        text = re.sub(r'\([^)]*\)|"[^"]*"', "", self.head.get("Oracle", ""))
        said, done = set(), set()
        for l in text.split("\\n"):
            m = re.match(r"([^:]*\{[^:]*): ", re.sub(r"^[A-Z][^:{]*? — ", "", l))
            if m: said.add(tuple(sorted(x for x in re.findall(r"\{([^}]+)\}", m[1]) if x != "E")))
        for l in self.a:
            if not l.startswith("AB$"): continue
            c = re.sub(r"\w+<[^>]*>|\bXMin1\b", "", P(l).get("Cost", "")).split()
            done.add(tuple(sorted(x if len(x) == 1 or x.isdigit() else "/".join(x) for x in c)))
        for k in self.level_costs: done.add(tuple(sorted(re.findall(r"\{([^}]+)\}", k))))
        said.discard(()); done.discard(())
        if said != done: raise Refuse("script and text differ", f"costs {sorted(said - done)} / {sorted(done - said)}")
        if re.search(r"[Aa]t the beginning of the end step", text) and any("End of Turn" in l and re.search(r"ValidPlayer\$ You\b", l) for l in self.t): raise Refuse("script and text differ", "whose end step")
    def convert(self, token=False):
        """The entry of this card."""
        e = self.e
        self.kw, self.eq, self.trigs, self.acts, self.manas, self.stats = [], {}, [], [], [], []
        head = {k for k in self.head if k not in ("Name", "ManaCost", "Types", "PT", "Oracle", "Loyalty", "Colors", "AlternateMode", "DeckHas", "DeckHints", "DeckNeeds", "AI", "Text", "MeldPair", "Draft", "Variant", "SetInfo", "Defense")}
        if head: raise Refuse("script", sorted(head)[0])
        # (conspiracies, schemes, planes: nothing that is in a deck)
        siege = self.is_("Battle") and self.subs == ["Siege"] and hasattr(self, "other_face")
        if not token and not siege and not any(t in TYPES for t in self.types): raise Refuse("card type", self.head["Types"])
        if self.is_("Battle") and not siege or self.is_("World") and not getattr(self, "knows_worlds", False): raise Refuse("card type", self.head["Types"])
        if "Colors" in self.head and not token and self.head.get("ManaCost", "no cost") != "no cost": raise Refuse("colour indicator")
        if "Colors" in self.head and not token: e["colors"] = hues(self.head["Colors"])
        if not token: payable(braces(self.head.get("ManaCost", ""))); self.free_x(braces(self.head.get("ManaCost", "")), "the card's cost")
        if "PT" in self.head and not re.fullmatch(r"\d+/\d+", self.head["PT"]):
            if token and not any("CharacteristicDefining" in l for l in self.s): raise Refuse("token of varying size", self.head["PT"])
            if "*" not in self.head["PT"]: raise Refuse("power and toughness", self.head["PT"])
            self.star = self.head["PT"]
        else: self.star = None
        if self.is_("Planeswalker"): e["loyalty"] = int(self.head["Loyalty"]) if self.head.get("Loyalty", "").isdigit() else self.no("loyalty", self.head.get("Loyalty"))
        self.kicked = self.over = None
        self.saying, self.cycled = False, None
        for l in self.k: self.keyword(l)
        for l in self.r: self.replacement(P(l))
        for l in self.s: self.static(P(l))
        for l in self.t: self.trigger(P(l))
        spells = [l for l in self.a if l.startswith("SP$")]
        if len(spells) > 1: raise Refuse("several spell abilities")
        for l in self.a: self.ability(P(l))
        if not token: self.proofread()
        if self.is_("Land") and not self.manas:
            # the mana of basic land types isn't in the script
            c = "".join(BASICS[x] for x in self.subs if x in BASICS)
            if c: self.manas.append({"n": 1, "c": c})
        elif self.is_("Land"):
            # (nor is it where the card has other mana as well: Murmuring Bosk)
            has = {c for a in self.manas if not set(a) & {"life", "cost", "only", "feed", "sac", "energy"} for c in ("WUBRG" if a.get("c") == "any" else a.get("c", ""))}
            self.manas[:0] = [{"n": 1, "c": BASICS[x]} for x in self.subs if x in BASICS and BASICS[x] not in has]
        if not self.permanent and not spells: raise Refuse("a spell without an effect")
        if self.star: raise Refuse("power and toughness", self.star)
        kw = [k for k in dict.fromkeys(self.kw) if token or k not in text_keywords(self.head.get("Oracle", "").replace("\\n", "\n"))]
        if kw: e["kw"] = " ".join(kw)
        if self.eq:
            self.for_whom()
            # (`helps` is only read where the pod has an Aura with more than P/T and keywords)
            if self.eq.get("helps"): self.eq["mine"] = True
            q = {"cost": self.eq.pop("cost", "")} | self.eq
            # ("equip legendary creature", and no other)
            if "legend" in q and not q["cost"]: q["nobles"] = True
            e["equip"] = q
        for k, v in (("trig", self.trigs), ("act", self.acts), ("mana", self.manas), ("stat", self.stats)):
            if v: e[k] = v
        if self.over and "X" in self.head.get("ManaCost", ""): raise Refuse("keyword Overload", "and X")
        if self.cycled:
            if "cycle" not in e: raise Refuse("trigger Cycled")
            e["cycle_do"] = self.cycled + [{"do": "draw"}]
        if self.kicked and "X" in self.head.get("ManaCost", ""): raise Refuse("kicker and X")
        if self.charge and self.is_("Planeswalker"): raise Refuse("counters on a planeswalker")
        if self.play: e["play"] = "; ".join(self.play)
        if not token and "value" not in e and (v := worth(e, self.types)) is not None: e["value"] = v
        if not token and (v := prize(e)) is not None: e["equip"]["prize"] = v
        order = ["type", "note", "kw", "tapped", "tapped_unless", "pay_untapped", "counters", "charges", "needs", "spell", "trig", "act", "mana", "stat", "equip"]
        return {k: e[k] for k in sorted(e, key=lambda k: (order.index(k) if k in order else 20 if k != "play" else 99, k))}
    def for_whom(self):
        """An Aura for an opponent's creature, or for one of its own? The engine sees it from P/T and most keywords."""
        q = self.eq
        if "aura" not in q or q.get("land"): return
        w = q["aura"].split()
        bad = {"cant_attack", "cant_block", "must_attack", "cant_untap"} & set(q.get("kw", "").split())
        if "you" in w: q["helps"] = True
        # (a number that is worked out: the engine takes any such bonus for a good one)
        elif bad or "opp" in w or str(q.get("t", "")).startswith("-") or str(q.get("p", "")).startswith("-") and "t" not in q and "kw" not in q:
            if "lend_any" in self.e: raise Refuse("static AddAbility", "to an opponent's creature")
            q["harm"] = True
        elif not any(k in q for k in ("p", "t", "kw", "base")):
            good = lambda x: x.get("to", x.get("f")) == "bearer" and (x["do"] in ("regenerate", "untap", "phase_out") or x["do"] == "counters" and not str(x.get("n", 1)).startswith("-") or x["do"] == "pump" and not any(str(x.get(k, "")).startswith("-") for k in "pt"))
            mine = lambda x: x["do"] in ("draw", "life", "token", "return_dead", "recover", "may", "search") and x.get("who", "you") == "you"
            if q.get("umbra") or "lend_any" in self.e or any(a in ("bearer", "creature bearer") for a, _ in self.e.get("evade", [])) or any("act" in x and x["f"] in ("bearer", "creature bearer", "land bearer") for x in self.e.get("lend", [])) or any(s.get("f") == "bearer" and (s.get("p", 0) not in (0,) and not str(s.get("p")).startswith("-") or "kw" in s and not set(s["kw"].split()) & {"cant_attack", "cant_block", "must_attack", "cant_untap"}) for s in self.stats) or any(good(x) for a in self.acts + self.trigs for x in a["do"]) or any(t.get("f") == "bearer" and mine(t["do"][0]) for t in self.trigs) or self.on_ones_own(): q["helps"] = True
    def on_ones_own(self):
        """An Aura that says it another way: "as long as enchanted creature is white, it gets +1/+1", "whenever enchanted creature deals damage to a player, add that much {G}", no damage to it.
        What is good for some creatures and bad for others (Clutch of Undeath) stays with the opponents: the pilot doesn't ask which one it goes to."""
        worn = [s for s in self.stats if {"bearer", "enchanted"} & set(s.get("f", "").split())]; low = lambda s: any(str(s.get(k, "")).startswith("-") for k in "pt") or "base" in s or {"cant_attack", "cant_block", "must_attack", "cant_untap"} & set(s.get("kw", "").split())
        if any(low(s) for s in worn) or any("bearer" in d.get("by", "") for d in self.e.get("damage", [])): return False
        # (what it does for its creature or its owner; an opponent's creature would do it for that opponent, or never)
        does = lambda t: t.get("f") == "bearer" and t["on"] in ("hit", "hurt", "attack") and t["do"][0].get("to", t["do"][0].get("who")) != "its_controller" and not any(str(t["do"][0].get(k, "")).startswith("-") for k in "pt")
        dies = lambda t: t.get("f") == "bearer" and t["on"] == "die" and t["do"][0]["do"] == "draw" and t["do"][0].get("who") == "its_controller"
        return bool(worn) or any(d.get("to") == "creature bearer" for d in self.e.get("damage", [])) or any(does(t) or dies(t) for t in self.trigs)
    def no(self, what, part=""): raise Refuse(what, str(part))
    def one(self, k, v):
        if k in self.e: raise Refuse("twice", k)
        self.e[k] = v

    # ---- K:
    def keyword(self, l):
        w, *a = l.split(":")
        a = Fields(a)
        self.keyword_of(w, a, l)
        a.done(w, l)
    def keyword_of(self, w, a, l):
        k = w.replace(" ", "_").lower()
        if k in KEYWORDS and not a: self.kw.append(k)
        elif w in NOTHING: pass
        elif w in FLAGS and not a:
            # (the copies are instants and sorceries only: `copy_spell`)
            if w in ("Storm", "Demonstrate") and not (self.is_("Instant") or self.is_("Sorcery")): raise Refuse("keyword " + w, l)
            self.one(FLAGS[w], True)
        elif w == "Defender": self.kw.append("cant_attack")
        elif w == "Prowess": self.trigs.append({"on": "cast", "f": "noncreature you", "do": [{"do": "pump", "p": 1, "t": 1}]})
        elif w == "Transmute":
            mv = sum(int(x) if x.isdigit() else 1 for x in self.head["ManaCost"].replace("no cost", "0").split())
            self.acts.append({"cost": self.mana_cost(a[0], l), "zone": "hand", "sorcery": True, "do": [{"do": "tutor", "f": f"mv>={mv} mv<={mv}"}]})
        elif w == "Overload": self.over = self.mana_cost(a[0], l)
        elif w == "Miracle": self.trigs.append({"on": "miracle", "do": [{"do": "miracle"}]}); self.one("other", {"name": "miracle", "cost": self.mana_cost(a[0], l), "if": "miracle"})
        elif w in ("Morph", "Megamorph") and self.is_("Creature"):
            if w == "Megamorph": raise Refuse("keyword Megamorph", l)
            self.one("morph", ["Morphed 2/2", self.mana_cost(a[0], l)]); self.one("other", {"name": "face down", "cost": "{3}"})
        elif w == "Cumulative upkeep":
            if a[0] == "1": self.trigs.append({"on": "upkeep", "do": [{"do": "cumulative_upkeep"}]})
            else: self.one("cumulative", self.mana_cost(a[0], l))
        elif w == "Squad": self.one("multikicker", self.mana_cost(a[0], l)); self.kicked = True; self.trigs.append({"on": "enter_self", "if": "x >= 1", "do": [{"do": "copy_token", "of": "it", "n": "x"}]})
        elif w == "Cascade": self.trigs.append({"on": "cast_self", "do": [{"do": "cascade"}]})
        elif w == "Exalted": self.trigs.append({"on": "attack_group", "f": "you", "if": "attackers <= 1", "do": [{"do": "pump", "p": 1, "t": 1, "to": "it"}]})
        elif w == "Battle cry": self.trigs.append({"on": "attack_self", "do": [{"do": "pump", "p": 1, "to": "each creature attacking other"}]})
        elif w == "Melee": self.trigs.append({"on": "attack_self", "do": [{"do": "pump", "p": "opps_attacked", "t": "opps_attacked"}]})
        elif w == "Undying": self.trigs.append({"on": "die_self", "if": "it.plus <= 0", "do": [{"do": "return_dead", "counters": 1}]})
        elif w == "Persist": self.trigs.append({"on": "die_self", "if": "src.counters >= 0", "do": [{"do": "regrow_self", "to": "battlefield", "counters": -1}]})
        elif w == "Evolve": self.trigs.append({"on": "enter", "f": "creature you other", "if": "outgrows", "do": [{"do": "counters"}]})
        elif w == "Extort": self.trigs.append({"on": "cast", "f": "you", "do": [{"do": "extort", "cost": "{W/B}"}]})
        elif w == "Fabricate": self.trigs.append({"on": "enter_self", "do": [{"do": "fabricate", **({"n": int(a[0])} if a[0] != "1" else {})}]})
        elif w == "Annihilator" and a[0].isdigit(): self.trigs.append({"on": "attack_self", "do": [{"do": "sacrifice", "n": int(a[0]), "f": "permanent", "who": "that_player"}]})
        elif w == "Afterlife": self.trigs.append({"on": "die_self", "do": [{"do": "token", "name": self.lib.token("wb_1_1_spirit_flying"), **({"n": int(a[0])} if a[0] != "1" else {})}]})
        elif w == "Living Weapon": self.trigs.append({"on": "enter_self", "do": [{"do": "living_weapon", "token": self.lib.token("b_0_0_phyrexian_germ")}]})
        elif w == "For Mirrodin": self.trigs.append({"on": "enter_self", "do": [{"do": "living_weapon", "token": self.lib.token("r_2_2_rebel")}]})
        elif w == "Toxic" and a[0].isdigit(): self.one("toxic", int(a[0]))
        elif w == "Crew" and a[0].isdigit() and len(a) == 1: self.one("crew", int(a[0]))
        elif w == "Landwalk" and a[0] in WALKS: self.kw.append(WALKS[a[0]])
        elif w == "Umbra armor" and self.eq.get("aura"): self.eq["umbra"] = True
        elif w == "Affinity": self.one("less_self", "#" + " | ".join(join(x, "you") for x in self.filt(a[0]).split(" | ")))
        elif w == "Undaunted": self.one("less_self", "opps")
        elif re.fullmatch(r"Protection from (white|blue|black|red|green|artifacts|creatures|multicolored)", w) and not a: self.shield(w[16:].removesuffix("s"))
        elif w == "Protection" and a: self.shield(self.filt(a[0]))
        elif w == "Equip": self.equip(a)
        elif w == "Enchant":
            v = a[0].split(".")[0]
            f = self.filt(a[0])
            if v not in ("Creature", "Permanent", "Land", "Artifact") or "," in a[0]: raise Refuse("Aura on something else", a[0])
            self.eq["aura"] = "permanent" if f == "any" else f
            if v == "Land": self.eq["land"] = True
            # (without it only creatures can wear it)
            if v in ("Permanent", "Artifact"): self.eq["any"] = True
        elif w == "Ward":
            if a[0].startswith("PayLife<") and a[0][8:-1].isdigit(): self.one("ward_life", int(a[0][8:-1]))
            elif a[0] == "Discard<1/Card>": self.one("ward_discard", 1)
            elif len(a) == 1 and (m := re.fullmatch(r"Sac<1/([^/>]+)(/[^>]*)?>", a[0])): self.one("ward_sac", self.filt(m[1].replace(";", ",")))
            elif re.fullmatch(r"[\dWUBRG ]+", a[0]): self.one("ward", braces(a[0]))
            else: raise Refuse("keyword Ward", l)
        elif w == "Cycling": self.one("cycle", self.mana_cost(a[0], l))
        elif w == "TypeCycling": self.one("cycle_to", self.filt("Land." + a[0] if a[0] == "Basic" else a[0], "library")); self.one("cycle", self.mana_cost(a[1], l))
        elif w == "Flashback":
            if not a: raise Refuse("keyword Flashback", l)
            self.one("flashback", self.mana_cost(a[0], l))
            if a[1:] and (m := re.fullmatch(r"ReduceCost\$ (\w+)", a[1])): self.one("flashback_less", self.num(m[1], Ctx("static", itself=True))); a[2:]
        elif w == "Kicker" and len(a) == 1: self.one("kicker", self.mana_cost(a[0], l)); self.kicked = True
        elif w == "Multikicker": self.one("multikicker", self.mana_cost(a[0], l)); self.kicked = True
        elif w == "Suspend" and a[0].isdigit() and len(a) == 2:
            self.acts.append({"cost": self.mana_cost(a[1], l), "zone": "hand", "sorcery": True, "do": [{"do": "suspend", "n": int(a[0])}]})
            if self.head.get("ManaCost") == "no cost": self.one("needs", "no_cost")
        elif w == "Unearth": self.acts.append({"cost": self.mana_cost(a[0], l), "zone": "graveyard", "sorcery": True, "do": [{"do": "unearth"}]})
        elif w == "Encore": self.acts.append({"cost": self.mana_cost(a[0], l), "zone": "graveyard", "sorcery": True, "do": [{"do": "encore"}]})
        elif w == "Dash": self.one("other", {"name": "dash", "cost": self.mana_cost(a[0], l), "dash": True})
        elif w == "etbCounter": self.enters_with(a, l)
        elif w == "Chapter":
            names = a[1].split(",")
            if "Saga" not in self.subs or len(names) != int(a[0]) or len(a) > 2: raise Refuse("keyword Chapter", l)
            self.one("chapters", [self.run(n, Ctx("chapter")) for n in names]); self.one("in_order", True)
        elif w == "ETBReplacement": self.as_enters(a, l)
        else: raise Refuse("keyword " + (w if len(w) < 40 else w[:40]), l)
    def shield(self, f):
        if f == "red": self.kw.append("protection_from_red")
        elif f == "creature": self.kw.append("protection_from_creatures")
        else: self.e["prot_from"] = self.e["prot_from"] + " | " + f if "prot_from" in self.e else f
    def mana_cost(self, s, l):
        a = self.cost(s)
        if set(a) - {"cost"} or "{X}" in a.get("cost", ""): raise Refuse("cost of a keyword", l)
        return a.get("cost", "{0}")
    def equip(self, a):
        if len(a) > 1 and a[1] and not a[1].startswith("Flavor"):
            if a[1] == "Creature.Legendary+YouCtrl" or a[1] == "Creature.YouCtrl+Legendary": self.eq["legend"] = self.mana_cost(a[0], a[0]); return
            # --- names3 (one creature type)
            if (m := re.fullmatch(r"([A-Z][a-z]+)\.YouCtrl", a[1])) and self.lib.kinds.get(m[1]) in ("CreatureTypes", "Creature") and "kind" not in self.eq: self.eq["kind"] = [m[1], self.mana_cost(a[0], a[0])]; return
            raise Refuse("keyword Equip", ":".join(a))
        if len(a) > 3: raise Refuse("keyword Equip", ":".join(a))
        if "cost" in self.eq: raise Refuse("keyword Equip", "two costs")
        self.eq["cost"] = self.mana_cost(a[0], a[0])
    def enters_with(self, a, l):
        """K:etbCounter:P1P1:3:condition:description"""
        kind, n = a[0], self.expr(a[1], Ctx("enter_self", itself=True))
        cond = a[2] if len(a) > 2 and a[2] not in ("", "no Condition", "no condition") else None
        if cond:
            p = P(cond)
            c = self.conds(p)
            p.done("etbCounter")
            if n.terms or not c: raise Refuse("enters with counters", l)
            v = f"{n.k} if {c}"
        else: v = n.out()
        if kind == "P1P1": self.one("counters", v)
        elif kind == "M1M1" and isinstance(v, int): self.one("counters", -v)
        elif kind in ("M1M1", "LOYALTY", "SHIELD", "STUN", "FINALITY"): raise Refuse("enters with counters", l)
        else: self.charges(kind); self.one("charges", v)
    def as_enters(self, a, l):
        """K:ETBReplacement:Copy|Other:SVar[:...]"""
        q = P(self.svars[a[1]])
        api = q.take("DB")
        if a[0] == "Copy" and api == "Clone" and a[2:] in ([], ["Optional"]):
            f = self.filt(q.take("Choices")); q.done("Clone")
            self.one("clone", " | ".join(join(*[w for w in x.split() if w != "other"]) or "permanent" for x in f.split(" | ")))
            return
        if a[0] == "Other" and api == "PutCounter" and a[2:4] == ["Mandatory", "Battlefield"] and len(a) == 5:
            q.take("ETB"); q.need("Defined", "ReplacedCard"); q.need("CounterType", "P1P1")
            n = self.num(q.take("CounterNum") or "1", Ctx("static", itself=True)); q.done("PutCounter")
            self.one("enter_with", {"f": self.filt(a[4]), "n": n})
            return
        if len(a) == 2 and api == "ChooseType" and q.get("Type") == "Creature":
            q.take("Type"); q.need("Defined", "You"); q.take("SubAbility") and self.no("as it enters", l)
            q.done("ChooseType")
            self.says("the creature type is always the deck's own")
            return
        if len(a) == 2 and api == "ChooseColor" and self.permanent and not q.get("SubAbility"):
            q.need("Defined", "You"); q.take("Exclude"); q.done("ChooseColor")
            self.color_chosen = True
            # (mana of "the chosen colour" is refused where it is used)
            return
        raise Refuse("as it enters: " + str(api), self.svars[a[1]])

    # ---- R:
    def replacement(self, p):
        ev = p.take("Event")
        if ev == "Counter":
            p.need("ValidCard", "Card.Self"); p.need("ValidSA", "Spell"); p.need("Layer", "CantHappen"); p.done("can't be countered")
            self.kw.append("uncounterable")
            return
        if ev == "Moved" and p.get("ValidCard") == "Card.Self" and p.get("Destination") == "Battlefield":
            p.take("ValidCard"); p.take("Destination"); w = p.take("ReplaceWith")
            p.done("replacement")
            self.enters_tapped(P(self.svars[w]))
            return
        if ev == "Moved" and p.get("ValidCard") in ("Land.OppCtrl+nonBasic", "Land.nonBasic+OppCtrl") and p.get("Destination") == "Battlefield":
            p.take("ValidCard"); p.take("Destination"); q = P(self.svars[p.take("ReplaceWith")]); p.done("replacement")
            q.need("DB", "Tap"); q.take("ETB"); q.need("Defined", "ReplacedCard"); q.done("replacement")
            self.e["laws"] = join(self.e.get("laws", ""), "opp_lands_tapped"); return
        raise Refuse("replacement " + str(ev), p.line)
    def enters_tapped(self, q):
        if q.take("DB") != "Tap": raise Refuse("replacement Moved", q.line)
        q.take("ETB"); q.need("Defined", "Self")
        pay, who = q.take("UnlessCost"), q.take("UnlessPayer")
        cond = self.conds(q, "Condition")
        sub = q.take("SubAbility")
        q.done("enters tapped")
        if sub:
            r = P(self.svars[sub])
            if r.take("DB") != "PutCounter": raise Refuse("replacement Moved", r.line)
            r.take("ETB"); r.need("Defined", "Self")
            self.enters_with([r.take("CounterType"), r.take("CounterNum") or "1"], r.line)
            r.done("enters with counters")
        if pay and cond: raise Refuse("replacement Moved", q.line)
        if pay:
            a = re.fullmatch(r"PayLife<(\d+)>", pay)
            b = re.fullmatch(r"Reveal<1/(.+)>", pay)
            if who not in ("You", None): raise Refuse("replacement Moved", q.line)
            if a: self.one("pay_untapped", int(a[1]))
            elif b: self.one("tapped_unless", "in_hand " + self.filt(b[1].split("/")[0].replace(";", ","), "hand"))
            else: raise Refuse("replacement Moved", pay)
        elif cond: self.one("tapped_unless", self.opposite(cond))
        else: self.one("tapped", True)
    def opposite(self, c):
        m = re.fullmatch(r"([^=]*?) (>=|<=) (\d+)", c)
        if not m or " and " in c: raise Refuse("replacement Moved", c)
        # a land doesn't count itself (in the engine it is there already)
        if re.match(r"#", m[1]): m = (m[0], "#" + " | ".join(join(x, "other") if "opp" not in x.split() else x for x in m[1][1:].split(" | ")), m[2], m[3])
        return f"{m[1]} <= {int(m[3]) - 1}" if m[2] == ">=" else f"{m[1]} >= {int(m[3]) + 1}"

    # ---- S:
    def static(self, p):
        mode = p.take("Mode") or ""
        if "," in mode:
            for m in mode.split(","): self.static(P(p.line.replace(f"Mode$ {mode}", f"Mode$ {m}")))
            return
        fn = getattr(self, "s_" + mode, None)
        if not fn: raise Refuse("static " + str(p.get("Mode")), p.line)
        fn(p)
        p.done("static " + p["Mode"])
    def s_Continuous(self, p):
        zone = p.take("EffectZone")
        cond = self.conds(p)
        aff = p.take("Affected")
        if (d := p.take("AffectedDefined")):
            if d == "AttachedBy Self": d = "Equipped" if "Equipment" in self.head["Types"] else "Enchanted"
            if d not in ("Self", "Equipped", "Enchanted") or aff not in (None, "Creature", "Permanent", "Land", "Card"): raise Refuse("static Continuous: AffectedDefined$", d)
            aff = {"Self": "Card.Self", "Equipped": "Creature.EquippedBy", "Enchanted": "Card.EnchantedBy"}[d]
            p.take("AddSVar")
        az = p.take("AffectedZone")
        if p.take("CharacteristicDefining"):
            # */*
            a, b = p.take("SetPower"), p.take("SetToughness")
            n = self.num(a or b)
            if self.star and a and b and self.num(a) != self.num(b) and not cond and re.fullmatch(r"\*\+?\d*/(\d+\+)?\*(\+\d+)?", self.star): self.stats.append({"p": self.num(a), "t": self.num(b), "star": True}); self.star = None; return
            if not self.star or (a and b and self.num(a) != self.num(b)) or cond: raise Refuse("power and toughness", p.line)
            if self.star == "*/*" and a and b: self.one("pt", n)
            else:
                m = re.fullmatch(r"(\*|\d+)/(\*|\d+)", self.star)
                if not m: raise Refuse("power and toughness", self.star)
                self.stats.append({**{k: n for k, v in (("p", a), ("t", b)) if v}, "star": True})
                # (the engine counts "*" as 0)
            self.star = None
            return
        if "AdjustLandPlays" in p and aff == "You" and not cond:
            n = p.take("AdjustLandPlays")
            if not n.isdigit(): raise Refuse("static Continuous", p.line)
            self.one("extra_lands", int(n)); return
        if "SetMaxHandSize" in p and aff == "You" and not cond: p.need("SetMaxHandSize", "Unlimited"); self.one("no_max_hand", True); return
        if "MayPlay" in p and aff and az == "Library" and "TopLibrary" in aff and not cond:
            p.take("MayPlay")
            f = self.filt(re.sub(r"\+?TopLibrary\+?|\+?YouCtrl|\+?YouOwn", lambda m: "", aff).replace(".,", ",").rstrip("."), "library") if aff.split(".")[0] in TYPES or aff.startswith("Card.") else self.no("static Continuous", p.line)
            if "land" in f or f == "any": raise Refuse("play from the top of the library", p.line)
            self.one("cast_top", f); return
        if az not in (None, "Battlefield") or not aff: raise Refuse("static Continuous", p.line)
        e = {}
        g = p.take("AddPower"), p.take("AddToughness")
        c = Ctx("static", itself=True)
        for k, v in zip("pt", g):
            if v and v.startswith("Affected"): e[k] = self.of_each_affected(v, aff); continue
            if v and self.num(v, c) != 0: e[k] = self.num(v, c)
        if "SetPower" in p and "SetToughness" in p:
            a, b = p.take("SetPower"), p.take("SetToughness")
            if not (a.isdigit() and b.isdigit()): raise Refuse("base power and toughness", p.line)
            e["base"] = [int(a), int(b)]
        if (k := p.take("AddKeyword")):
            # --- named (Equipment that protects from colours: `prot`)
            hue = [w for w in k.split(" & ") if re.fullmatch(r"Protection from (white|blue|black|red|green)", w)]
            if hue and re.fullmatch(r"(Creature|Card)\.EquippedBy", aff) and not cond and "prot" not in self.eq:
                self.eq["prot"] = "".join(sorted({"white": "W", "blue": "U", "black": "B", "red": "R", "green": "G"}[w[16:]] for w in hue)); k = " & ".join(w for w in k.split(" & ") if w not in hue)
            try: e |= {"kw": self.keywords(k)} if k else {}
            except Refuse:
                m = re.fullmatch(r"(?:(.*) & )?Ward:([\dWUBRG ]+)", k)
                if m and re.fullmatch(r"(Creature|Card)\.(EquippedBy|EnchantedBy)", aff) and not cond:
                    self.eq["ward"] = braces(m[2])
                    if m[1]: e["kw"] = self.keywords(m[1])
                    if e: self.put_static(aff, e, cond)
                    return
                m = re.fullmatch(r"Ward:([\dWUBRG ]+)", k)
                if m and len(e) == 0 and aff not in ("Card.EquippedBy", "Creature.EquippedBy") and not cond: self.one("grant_ward", [self.filt(aff), braces(m[1])]); return
                raise
        if (t := p.take("AddType")):
            # (a land that becomes a Forest or Island makes its mana in the engine; the other basic types don't)
            if t in TYPES or " & " in t or t not in self.lib.kinds or t in BASICS and t not in ("Forest", "Island"): raise Refuse("static AddType", t)
            e["sub"] = t
        if (ab := p.take("AddAbility")): return self.granted(p, ab, aff, e, cond)
        if "AddTrigger" in p: return self.granted_trigger(p, aff, e, cond)
        if not e and "prot" not in self.eq: raise Refuse("static Continuous", p.line)
        if zone == "Graveyard": st = {"zone": "graveyard"}
        elif zone in (None, "Battlefield"): st = {}
        else: raise Refuse("static Continuous", f"EffectZone$ {zone}")
        if e: self.put_static(aff, e, cond, st)
    def put_static(self, aff, e, cond, st={}):
        bearer = re.fullmatch(r"(Creature|Card|Permanent|Land)\.(EquippedBy|EnchantedBy|AttachedBy)", aff)
        if bearer and cond is None and "kw" in e and "kw" in self.eq and len(e) == 1: self.eq["kw"] = join(self.eq["kw"], e["kw"]); return
        if bearer and not cond and not any(k in self.eq for k in e):
            self.eq |= e
            return
        if aff in ("Card.Self", "Creature.Self"): st = dict(st)
        else: st = {"f": self.all(self.filt(aff))} | st
        words = st.get("f", "").replace("|", " ").split()
        # (statics are added up once, in the order of the permanents, and Equipment comes after them)
        if (w := [w for w in words if w.removeprefix("non") in KEYWORDS or re.match("power|toughness", w)]): raise Refuse("static for creatures with a keyword or size", w[0])
        if "tribe" in words and any(str(e.get(k, "")).startswith("-") for k in "pt"): raise Refuse("a creature type to harm", aff)
        if cond: st["if"] = cond
        self.stats.append(st | e)
    def granted(self, p, names, aff, e, cond):
        """Statics that give an ability."""
        if " & " in names or cond: raise Refuse("static AddAbility", p.line)
        q = P(self.svars[names])
        if q.take("AB") != "Mana" or q.take("Cost") != "T" or (q.take("Amount") or "1") != "1": raise Refuse("static AddAbility", self.svars[names])
        s = q.take("Produced")
        q.done("Mana")
        f = self.filt(aff)
        if s in ("Any", "Combo Any"): self.one("lend_any", f)
        elif s in ("W", "U", "B", "R", "G", "C") and "you" in f.split(): self.one("mana_grant", [f, s])
        else: raise Refuse("static AddAbility", p.line)
        if e: self.put_static(aff, e, cond)
    def granted_trigger(self, p, aff, e, cond):
        """An Equipment or Aura that gives a trigger: the same as a trigger of its own about the creature."""
        name = p.take("AddTrigger")
        p.take("AddSVar")
        if cond or " & " in name or not re.fullmatch(r"(Creature|Card)\.(EquippedBy|EnchantedBy)", aff): raise Refuse("static AddTrigger", p.line)
        # (it is its controller's trigger, but the pilot has these on creatures of its own)
        self.trigger(P(self.svars[name].replace("Card.Self", "Creature.EquippedBy").replace("Creature.Self", "Creature.EquippedBy")), granted=True)
        if e: self.put_static(aff, e, cond)
    def s_ReduceCost(self, p):
        v = p.take("ValidCard")
        p.need("Type", "Spell")
        who, n = p.take("Activator"), p.take("Amount")
        cond = self.conds(p)
        zone = p.take("EffectZone")
        x = self.num(n, Ctx("static", itself=True))
        if cond:
            if not isinstance(x, int): raise Refuse("static ReduceCost", p.line)
            x = f"{x} if {cond}"
        if v == "Card.Self":
            if zone != "All" or who not in (None, "You"): raise Refuse("static ReduceCost", p.line)
            self.one("less_self", x); return
        if who != "You": raise Refuse("static ReduceCost", p.line)
        if zone not in (None, "Battlefield") or p.take("Color"): raise Refuse("static ReduceCost", p.line)
        l = {"f": self.filt(v or "Card", stack=True), "n": x}
        # --- named (a second one)
        if "less" in self.e: self.e.setdefault("less_also", []).append(l)
        else: self.one("less", l)
    def s_CantBlockBy(self, p):
        a, b = p.take("ValidAttacker"), p.take("ValidBlocker")
        kw = {None: "unblockable", "Creature.powerLE2": "evade_small", "Creature.powerGTX": None, "Coward": "scares_cowards", "Creature.Coward": "scares_cowards", "Creature.nonWall": "blocked_only_by_walls"}.get(b)
        if not kw: raise Refuse("static CantBlockBy", str(b))
        cond = self.conds(p)
        if (m := re.fullmatch(r"(?:Creature|Card)\.(?:EquippedBy|EnchantedBy)\+powerLE(\d+)", a)) and not cond and kw == "unblockable": self.eq["sly"] = int(m[1]); return
        if a in ("Card.Self", "Creature.Self") and not cond: self.kw.append(kw)
        else: self.put_static(a, {"kw": kw}, cond) if not re.fullmatch(r"(Creature|Card)\.(EquippedBy|EnchantedBy)", a) else self.bearer_kw(kw, cond)
    def bearer_kw(self, kw, cond):
        if cond: raise Refuse("static with a condition")
        self.eq["kw"] = join(self.eq.get("kw", ""), kw)
    def plain_kw(self, p, kw, what):
        a, cond = p.take("ValidCard") or p.take("ValidCreature"), self.conds(p)
        if a is None: raise Refuse(what, p.line)
        if p.get("Target") or p.get("UnlessDefender"): raise Refuse(what, p.line)
        if a in ("Card.Self", "Creature.Self") and not cond: self.kw += kw.split()
        elif re.fullmatch(r"(Creature|Card)\.(EquippedBy|EnchantedBy)", a or ""): self.bearer_kw(kw, cond)
        else: self.put_static(a, {"kw": kw}, cond)
    def s_CantBlock(self, p): self.plain_kw(p, "cant_block", "static CantBlock")
    def s_CantAttack(self, p):
        if p.get("Target") == "You" and p.get("ValidCard") and "Self" not in p["ValidCard"]:
            p.take("Target"); self.one("no_attack", self.filt(p.take("ValidCard"))); return
        self.plain_kw(p, "cant_attack", "static CantAttack")
    def s_MustAttack(self, p): self.plain_kw(p, "must_attack", "static MustAttack")
    def s_MustBlock(self, p): self.plain_kw(p, "must_block", "static MustBlock")
    def s_CantAttackUnless(self, p):
        v, t, n = p.take("ValidCard"), p.take("Target"), p.take("Cost")
        p.need("AttackType")
        if v != "Creature" or t not in ("You", "You,Planeswalker.YouCtrl") or not (n or "").isdigit(): raise Refuse("static CantAttackUnless", p.line)
        self.one("attack_tax", int(n))
    def s_CastWithFlash(self, p):
        v, who = p.take("ValidCard"), p.take("Caster")
        p.need("ValidSA", "Spell")
        cond = self.conds(p)
        z = p.take("EffectZone")
        if v == "Card.Self" and cond and who in (None, "You"): self.one("flash_if", cond); return
        if who != "You" or cond or z not in (None, "Battlefield"): raise Refuse("static CastWithFlash", p.line)
        self.one("give_flash", self.filt(v, stack=True))
    def s_CantGainLife(self, p): raise Refuse("static CantGainLife", p.line)
    def s_MinMaxBlocker(self, p):
        a, lo, hi = p.take("ValidCard"), p.take("Min"), p.take("Max")
        kw = "one_blocker" if hi == "1" and not lo else "three_blockers" if lo == "3" and not hi else None
        if not kw: raise Refuse("static MinMaxBlocker", p.line)
        if a in ("Card.Self", "Creature.Self"): self.kw.append(kw)
        else: self.put_static(a, {"kw": kw}, self.conds(p))

    # ---- T:
    def when_cycled(self, p):
        if p.take("ValidCard") != "Card.Self" or self.cycled: raise Refuse("trigger Cycled", p.line)
        may, run = p.take("OptionalDecider"), P(self.svars[p.take("Execute")])
        p.take("TriggerZones"); p.done("trigger Cycled")
        if may not in (None, "You"): raise Refuse("trigger Cycled", p.line)
        fx = self.chain(run, Ctx("act"))
        if "self" in str(fx) or "src." in str(fx) or any(x["do"] == "counters" and "to" not in x for x in fx): raise Refuse("trigger Cycled", p.line)
        self.cycled = [{"do": "may", "fx": fx}] if may else fx
    def more_mana(self, p):
        """Mana on top of what lands make."""
        v, who, q = p.take("ValidCard"), p.take("Activator"), P(self.svars[p.take("Execute")])
        p.take("TriggerZones"); st = p.take("Static"); p.done("trigger TapsForMana")
        api = q.take("DB")
        if not st or who != "You" or v.split(".")[0] != "Land": raise Refuse("trigger TapsForMana", p.line)
        q.need("Defined", "You", "TriggeredActivator")
        if api == "ManaReflected":
            q.need("ColorOrType", "Type"); q.need("ReflectProperty", "Produced"); q.done("ManaReflected")
            self.one("tap_extra", self.filt(v)); return
        c = q.take("Produced")
        q.need("Amount", "1"); q.done("Mana")
        if api != "Mana" or v != "Land" or c not in ("W", "U", "B", "R", "G", "Any"): raise Refuse("trigger TapsForMana", q.line)
        self.one("tap_bonus", "*" if c == "Any" else c)
    def no_rest(self, p):
        """"When this is put into a graveyard from anywhere, shuffle it (its owner shuffles their graveyard) into the library": a rule of the engine, wherever the card comes from."""
        for k in ("Origin", "Destination", "ValidCard"): p.take(k)
        q = P(self.svars[p.take("Execute")]); p.done("trigger ChangesZone")
        api = q.take("DB")
        for k, v in (("Origin", "Graveyard"), ("Destination", "Library"), ("Shuffle", "True")):
            if q.take(k) != v: raise Refuse("trigger from Any to Graveyard", q.line)
        who = q.take("Defined")
        if api == "ChangeZoneAll" and who == "TriggeredCardOwner" and q.take("ChangeType") == "Card": kind = "reshuffle_all"
        elif api == "ChangeZone" and who == "TriggeredCardLKICopy": kind = "reshuffle"
        else: raise Refuse("trigger from Any to Graveyard", q.line)
        q.done("trigger ChangesZone"); self.one(kind, True)
    def trigger(self, p, granted=False):
        mode = p.take("Mode")
        if mode == "Cycled": return self.when_cycled(p)
        if mode == "ChangesZone" and p.get("Origin") == "Any" and p.get("Destination") == "Graveyard" and p.get("ValidCard") == "Card.Self" and not granted: return self.no_rest(p)
        if mode == "TapsForMana": return self.more_mana(p)
        fn = getattr(self, "t_" + mode, None)
        if not fn: raise Refuse("trigger " + mode, p.line)
        zones = p.take("TriggerZones")
        once = p.take("ActivationLimit")
        cond = self.conds(p)
        may = p.take("OptionalDecider")
        run = p.take("Execute")
        if p.take("Static"): raise Refuse("trigger " + mode, "Static$ True")
        got = fn(p)
        # (two events of one ability, written as two triggers: what comes after the first shares its limit)
        shares = p.get("Secondary") == "True"
        p.done("trigger " + mode)
        if zones not in (None, "Battlefield", "Stack") and not (zones == "Graveyard" and all(g["on"] in ("upkeep", "end") for g in got)): raise Refuse("trigger from a zone", zones)
        if may not in (None, "You"): raise Refuse("trigger", f"OptionalDecider$ {may}")
        if once not in (None, "1"): raise Refuse("trigger", f"ActivationLimit$ {once}")
        if run is None: raise Refuse("trigger " + mode, p.line)
        for t in got:
            itself = t["on"].endswith("_self")
            on = t["on"]
            event = {"upkeep": "", "end": "", "main": "", "combat": "", "enter_self": "enter_self"}.get(on, on)
            named = on in self.its or on in ("enter", "die", "attack", "hit", "leave", "grave", "damaged", "blocked", "counters_put", "minus_put", "attack_group") and not (t.get("f") == "this")
            if granted and t.get("f") != "bearer" and on not in ("gain_life", "upkeep", "end", "draw"): raise Refuse("static AddTrigger", p.line)
            c = Ctx(event, it="event" if named else None, that="event", itself=itself or t.get("f") == "this")
            c.granted = granted
            q = P(self.svars[run])
            # the enchanted creature's controller has this trigger: that is the Aura's only on a creature of its own
            if granted and "aura" in self.eq and "you" not in self.eq["aura"].split() and on in ("gain_life", "upkeep", "end", "draw"): raise Refuse("static AddTrigger", "whose trigger")
            cost = q.take("Cost")
            if cost is not None and "AB" not in q: raise Refuse("trigger cost", q.line)
            e = {k: v for k, v in t.items()}
            conds = [x for x in (t.get("if"), cond) if x]
            if conds: e["if"] = " and ".join(conds)
            if zones == "Graveyard": e["zone"] = "graveyard"
            if once:
                e["once"] = True
                if shares and not (self.trigs and self.trigs[-1].get("once")): raise Refuse("trigger", "Secondary$ without the first one")
                if shares or t is not got[0]: e["same"] = True
            if cost:
                a = self.cost(cost)
                self_ = a.pop("_self", False)
                self.paid = a
                if "{X}" in a.get("cost", ""): raise Refuse("trigger cost", cost)
                if set(a) == {"cost"}: e["pay"] = a["cost"]; fx = self.chain(q, c)
                elif a == {"sac": True} and on != "die_self": fx = [{"do": "sac_self_then", "then": self.chain(q, c)}]
                elif set(a) == {"life"}: fx = [{"do": "may", "fx": [{"do": "lose_life", "n": a["life"], "who": "you"}] + self.chain(q, c)}]
                elif set(a) == {"sac_f"}:
                    # (nobody can pay with what they don't have: the trigger asks for it)
                    f, n = a["sac_f"]["f"], a["sac_f"].get("n", 1)
                    f = f if "you" in f.split() else " | ".join(join(x, "you") for x in f.split(" | "))
                    c.paid, self.asks_paid = "left", False
                    fx = self.chain(q, c)
                    if "'it" in str(fx): raise Refuse("trigger cost", cost)
                    price = [{"do": "sacrifice", **({"n": n} if n > 1 else {}), "f": f, "who": "you"}]
                    if self.asks_paid: price = [{"do": "track", "to": "left", "fx": price}]
                    fx = [{"do": "may", "fx": price + fx}]
                    e["if"] = " and ".join([e["if"]] if "if" in e else []) + (" and " if "if" in e else "") + f"#{f} >= {n}"
                elif a == {"discard": 1}:
                    fx = self.chain(q, c)
                    fx = [{"do": "rummage", "discard": 1, "draw": fx[0].get("n", 1)}] if len(fx) == 1 and set(fx[0]) <= {"do", "n"} and fx[0]["do"] == "draw" and isinstance(fx[0].get("n", 1), int) else [{"do": "may_pitch", "then": fx}]
                else: raise Refuse("trigger cost", cost)
            else: fx = self.chain(q, c)
            if may and not (len(fx) == 1 and fx[0].get("may")) and "pay" not in e: fx = [{"do": "may", "fx": fx}]
            if not fx: raise Refuse("trigger without effect", p.line)
            if cost: self.feeds(self.paid | ({"sac": True} if self_ else {}), fx if "sac_f" not in self.paid else fx[0]["fx"][1:])
            # (the engine copies what instants and sorceries do, not permanents)
            if "'copy_spell'" in str(fx) and on == "cast" and not all({"instant", "sorcery"} & set(x.split()) for x in t.get("f", "").split(" | ")): raise Refuse("copy of a permanent spell", p.line)
            if on == "turned_up":
                if set(e) != {"on"}: raise Refuse("trigger TurnFaceUp", p.line)
                self.one("turned_up", fx); continue
            # an effect without its target: the whole ability does nothing
            t0 = q.get("ValidTgts")
            # ("you may": what comes with it inside)
            f0 = fx[0]["fx"] if may and len(fx) == 1 and fx[0]["do"] == "may" else fx
            if t0 and q.get("TargetMin") is None and len(f0) > 1 and f0[0]["do"] in ("remove", "pump", "damage", "raise", "recover", "regrow", "revive") and not self.is_player(t0) and "Player" not in t0.replace("TriggeredDefendingPlayer", "") and t0 != "Any":
                c0 = f"that{{#{self.of_theirs(f0[0]['to'])}}} >= 1" if "defending" in str(f0[0].get("to")) else self.there(t0, f0[0]["do"])
                if c0: e["if"] = (e["if"] + " and " if "if" in e else "") + c0
            e["do"] = fx
            if fx[0]["do"] == "attach_to_it" and e.get("f") and "you" not in e["f"].split(): e["f"] += " ours"; self.says("never goes to an opponent's creature")
            if e not in self.trigs: self.trigs.append(e)
    @staticmethod
    def of_theirs(to): return " | ".join(x + " you" for x in to.removeprefix("defending ").split(" | "))
    def there(self, v, do):
        """There is something to target. A number that is known only later (X, what the event brings) isn't looked at: there has to be one of the kind at least."""
        c = self.there_(v, do)
        if not re.search(r"\{[^}]*(\bx\b|amount|charge|counters|it\.|that_|src\.)", c): return c
        head, _, f = c.removesuffix(" >= 1").partition("#")
        return f"{head}#" + " | ".join(" ".join(w for w in x.split() if "{" not in w or "x" not in re.findall(r"\w+", w) and not re.search(r"amount|charge|counters|it\.|that_|src\.", w)) or "any" for x in f.split(" | ")) + " >= 1"
    def there_(self, v, do):
        if do == "revive":
            own, opp = "YouOwn" in v or "YouCtrl" in v, re.search(r"\b(OppOwn|OppCtrl|YouDontOwn|YouDontCtrl)\b", v)
            return ("gy#" if own else "oppgy#" if opp else "allgy#") + self.filt(re.sub(r"\+?\b(OppOwn|OppCtrl|YouDontOwn|YouDontCtrl)\b", "", v).replace(".+", ".").replace(".,", ",").rstrip("."), "graveyard") + " >= 1"
        if do in ("raise", "recover", "regrow"): return f"gy#{self.filt(v, 'graveyard')} >= 1"
        return f"#{self.all(self.filt(self.anybodys(v)))} >= 1"
    def wants(self, p, t, low, fx):
        """What has to be there for a spell or an ability to have its first target (601.2c: without one it can't be cast or activated at all)."""
        if (p.get("SP") or p.get("AB")) == "Charm" and fx[0]["do"] in ("choose", "choose_two", "choose_any", "modes"): return self.wants_modes(p, fx[0])
        # (which cards it moved is only watched; what an opponent is promised comes first)
        while fx and (fx[0]["do"] == "track" or fx[0]["do"] == "if" and fx[0]["then"] and fx[0]["then"][0]["do"] == "give" and fx[1:]): fx = fx[0]["fx"] if fx[0]["do"] == "track" else fx[1:]
        if not t and p.get("SP") and fx and p["SP"] != "Charm" and (more := self.wants_more(p)): return more.removeprefix(" and ")
        if t and p.get("SP") and self.is_player(t) and (more := self.wants_more(p)): return more.removeprefix(" and ")
        if not t or t == "Any" or (p.get("SP") or p.get("AB")) in ("Counter", "CopySpellAbility", "ChangeTargets") or self.is_player(t) or "Player" in t or "Opponent" in t or p.get("TargetType") or low is not None and not low.isdigit() or low == "0": return None
        do = fx[0]["do"]; zone = p.get("Origin") or p.get("TgtZone") or "Battlefield"
        if do == "exile_from_graveyard": c = f"allgy#{self.filt(t, 'graveyard')} >= 1"
        elif do in ("raise", "raise_tapped", "recover", "regrow", "recall", "revive"): c = self.there(t, "raise" if do in ("raise_tapped", "recall") else do)
        elif zone == "Battlefield": c = self.there(t, do)
        else: return None
        # (only a spell: what an ability aims at is left to the engine, which spares the pilot's own)
        if c and p.get("SP") and self.hurts(fx[0]): c = self.bad(c)
        if do in ("fight", "bite") and c: c += self.second
        elif c and (more := self.wants_more(p)) != f" and {c}": c += more
        return c and (c if low in (None, "1") else c.removesuffix("1") + low)
    def wants_more(self, p):
        """What the later parts aim at: the first of them that has a target of its own on the battlefield, if it comes in any case."""
        q = p
        while (x := q.get("SubAbility")) in self.svars:
            q = P(self.svars[x]); t = q.get("ValidTgts")
            if any(k.startswith("Condition") for k in q) or "UnlessCost" in q: return ""
            if not t: continue
            if q.get("TargetMin", "1") != "1" or q.get("Origin") or q.get("TgtZone") or q.get("TargetType") or re.search(r"\bAny\b|Player|Opponent", t):
                if q.get("Origin") != "Battlefield" or q.get("TargetMin", "1") != "1": return ""
            try: c = self.there(t, "remove")
            except Refuse: return ""
            return f" and {self.bad(c) if p.get('SP') and self.hurts_(q) else c}"
        return ""
    def of_each_affected(self, v, aff):
        """A number that each creature has for itself. Only "for each other one like it" can be said here: one less than there are."""
        m = re.fullmatch(r"Count\$Valid ([^$/]+)", self.svars.get(v, "")); words = lambda s: set(re.split(r"[.+]", s))
        if m and "," not in m[1] + aff and "Other" in words(m[1]) and words(m[1]) - {"Other", "Creature"} == words(aff) - {"Creature"}: return "-1 + #" + self.filt(aff)
        raise Refuse("number", f"{v}: another one for each creature")
    def wants_modes(self, p, fx):
        """The same for modes: as many as have to be chosen need something to aim at, or none."""
        lo = p.get("MinCharmNum") or p.get("CharmNum") or "1"; terms = []
        # (as many as a number says, or as it was kicked)
        if not lo.isdigit(): return None
        lo = int(lo)
        for x, m in zip(p["Choices"].split(","), fx["of"]):
            q = P(self.svars[x]); t = q.get("ValidTgts"); c = self.wants(q | {"SP" if p.get("SP") else "AB": q.get("DB")}, t, q.get("TargetMin"), m) if m else None
            if c and (k := re.fullmatch(r"([a-z]*#[^#]*) >= \d+", c.split(" and ")[-1])): terms.append(k[1])
        left = lo - (len(fx["of"]) - len(terms))
        if left <= 0: return None
        return " + ".join(dict.fromkeys(terms) if left == 1 else ("most 1 " + t for t in terms)) + f" >= {left}"
    def alternatives(self, v):
        """Self and others apart: (about itself, filter for the rest)."""
        a = (v or "Card").split(",")
        me = [x for x in a if re.search(r"\bSelf\b", x)]
        rest = [x for x in a if x not in me]
        out = []
        for x in me:
            left = re.sub(r"^(Card|Creature|Permanent)\.", "", x).split("+")
            left.remove("Self")
            if left == ["kicked"] or left == ["kicked 1"]: out.append("x >= 1")
            elif left == ["wasCast"] or left == ["wasCastByYou"]: out.append("was_cast")
            elif left == ["wasCastFromYourHandByYou"] or left == ["wasCastFromYourHand"]: out.append("cast_from_hand")
            elif left: raise Refuse("trigger about itself", x)
            else: out.append(None)
        return out, ",".join(rest) or None
    def selfish(self, own, other, v):
        """The trigger about itself, and the one about other permanents."""
        me, rest = self.alternatives(v)
        out = [{"on": own, **({"if": c} if c else {})} for c in me]
        if rest: out.append({"on": other, "f": self.apart(me, rest)})
        return out
    def apart(self, me, rest):
        """The filter for the others: without the card itself, where that has a trigger of its own."""
        f = self.bearer(self.filt(rest))
        return " | ".join(join(x, "other") if x != "bearer" else x for x in f.split(" | ")) if me else f
    def bearer(self, f): return "bearer" if f in ("creature bearer", "bearer") else self.all(f)
    def t_ChangesZone(self, p):
        a, b, v = p.take("Origin"), p.take("Destination"), p.take("ValidCard")
        if p.take("NotThisAbility"): pass
        w = v or ""
        if b == "Battlefield" and a in ("Any", None): return self.selfish("enter_self", "enter", v)
        if a == "Battlefield" and b == "Graveyard":
            out = []
            me, rest = self.alternatives(v)
            for c in me: out.append({"on": "die_self" if self.is_("Creature") else "grave_self", **({"if": c} if c else {})})
            if rest:
                f = self.apart(me, rest)
                if "waned" in f.split() and " | " not in f: out.append({"on": "die_waned", "f": " ".join(w for w in f.split() if w != "waned")})
                # ("another Goblin is put into a graveyard": it needn't be a creature)
                elif "dies" not in p.line and "put into a graveyard" in p.line and not any("creature" in x.split() for x in f.split(" | ")): out.append({"on": "grave", "f": f})
                elif all("creature" in x.split() or x.split()[0][0].isupper() for x in f.split(" | ")) or f == "bearer":
                    out.append({"on": "die", "f": f})
                else: out.append({"on": "grave", "f": f})
            return out
        if a == "Battlefield" and b in ("Any", None):
            me, rest = self.alternatives(v)
            out = []
            if me:
                if me != [None] or self.trigs and any(t["on"] == "leave" for t in self.trigs): raise Refuse("trigger ChangesZone", p.line)
                out.append({"on": "leave", "f": "this"})
            if rest: out.append({"on": "leave", "f": self.apart(me, rest)})
            return out
        raise Refuse(f"trigger from {a} to {b}", p.line)
    def t_ChangesZoneAll(self, p):
        a, b, v = p.take("Origin"), p.take("Destination"), p.take("ValidCards")
        if b == "Battlefield" and a in ("Any", None): on = "enter"
        elif a == "Battlefield" and b == "Graveyard": on = "die"
        else: raise Refuse(f"trigger from {a} to {b}, all at once", p.line)
        if "Self" in v: raise Refuse("trigger ChangesZoneAll", p.line)
        f = self.filt(v)
        if on == "die" and "creature" not in f.split(): on = "grave"
        return [{"on": on, "f": self.all(f), "batch": True}]
    def t_Attacks(self, p):
        v, who, alone = p.take("ValidCard"), p.take("Attacked"), p.take("Alone")
        out = self.selfish("attack_self", "attack", v)
        c = []
        # ("attacks a player" isn't said of an attack on a planeswalker or a battle, "a player or a planeswalker they control" not of a battle)
        if who in ("You", "You,Planeswalker.YouCtrl"): c.append("that_is_you")
        elif who in ("Player.Opponent", "Opponent", "Player.Opponent,Planeswalker.OppCtrl"): c.append("not that_is_you")
        elif who not in (None, "Player,Planeswalker", "Player,Planeswalker,Battle"): raise Refuse("trigger Attacks", f"Attacked$ {who}")
        if who and "Battle" not in who: c.append("not at_battle" if "Planeswalker" in who else "at_player")
        if alone: c.append("attackers <= 1")
        for t in out:
            if c: t["if"] = " and ".join(([t["if"]] if "if" in t else []) + c)
        return out
    def t_AttackersDeclared(self, p):
        who, v, n, at = p.take("AttackingPlayer"), p.take("ValidAttackers"), p.take("ValidAttackersAmount"), p.take("AttackedTarget")
        if at or "Self" in (v or ""): raise Refuse("trigger AttackersDeclared", p.line)
        if who not in ("You", None) or (who is None and "YouCtrl" not in (v or "")): raise Refuse("trigger AttackersDeclared", f"AttackingPlayer$ {who}")
        f = self.filt(v) if v else "creature you"
        # ("enchanted by an Aura you control" says nothing about whose creatures attack)
        if who and "you" not in f.split(): f += " you"
        t = {"on": "attack_with", "f": f}
        if n:
            if f not in ("creature you",) or not re.fullmatch(r"GE\d+", n): raise Refuse("trigger AttackersDeclared", p.line)
            return [{"on": "attack_group", "f": "you", "if": f"attackers >= {n[2:]}"}]
        return [t]
    def t_DamageDone(self, p):
        s, t, combat = p.take("ValidSource"), p.take("ValidTarget"), p.take("CombatDamage")
        if t == "Card.Self" and not s and not combat: return [{"on": "damaged", "f": "this"}]
        if combat != "True" or t not in ("Player", "Opponent", "Player.Opponent"): raise Refuse("trigger DamageDone", p.line)
        out = self.selfish("hit_self", "hit", s)
        if t != "Player":
            for x in out:
                if x["on"] == "hit" and "you" not in x["f"].split() and x["f"] != "bearer": raise Refuse("trigger DamageDone", p.line)
        return out
    def t_DamageDealtOnce(self, p):
        s, t, combat = p.take("ValidSource"), p.take("ValidTarget"), p.take("CombatDamage")
        if combat != "True" or t: raise Refuse("trigger DamageDealtOnce", p.line)
        if s in ("Card.Self", "Creature.Self"): return [{"on": "dealt_combat", "f": "this"}]
        return [{"on": "dealt_combat", "f": self.bearer(self.filt(s))}]
    def t_Sacrificed(self, p):
        v, who = p.take("ValidCard"), p.take("ValidPlayer")
        if who == "You" and v in ("Permanent.token", "Permanent.token+YouCtrl", "Card.token"): return [{"on": "token_sacrificed", "if": "that_is_you"}]
        raise Refuse("trigger Sacrificed", p.line)
    def t_TurnFaceUp(self, p):
        if p.take("ValidCard") != "Card.Self" or "morph" not in self.e: raise Refuse("trigger TurnFaceUp", p.line)
        return [{"on": "turned_up"}]
    def t_DamageDoneOnce(self, p):
        s, t, combat = p.take("ValidSource"), p.take("ValidTarget"), p.take("CombatDamage")
        if t in ("Card.Self", "Creature.Self") and not s and not combat: return [{"on": "damaged", "f": "this"}]
        if t in ("Creature.EquippedBy", "Creature.EnchantedBy") and not s and not combat: return [{"on": "damaged", "f": "bearer"}]
        if combat == "True" and t in ("Player", "Opponent") and s and "Self" not in s:
            # (creatures that others control may hit their own opponents: you among them)
            f = self.filt(s)
            return [{"on": "hit_any", "f": f, **({"if": "not that_is_you"} if t == "Opponent" and any("you" not in x.split() for x in f.split(" | ")) else {})}]
        raise Refuse("trigger DamageDoneOnce", p.line)
    def t_SpellCast(self, p):
        v, who, no = p.take("ValidCard"), p.take("ValidActivatingPlayer"), p.take("ActivatorThisTurnCast")
        p.need("ValidSA", "Spell")
        if v == "Card.Self" and who in (None, "You"): return [{"on": "cast_self"}]
        if v and "Self" in v: raise Refuse("trigger SpellCast", p.line)
        f = self.filt(v or "Card", stack=True)
        w = {"You": "you", "Opponent": "opp", "Player.Opponent": "opp", "Player": "", None: ""}.get(who)
        if w is None: raise Refuse("trigger SpellCast", f"ValidActivatingPlayer$ {who}")
        if w and any(w in x.split() for x in f.split(" | ")): w = ""
        f = " | ".join(join("" if x == "any" else x, w) for x in f.split(" | "))
        t = {"on": "cast", "f": f or "any"}
        if no:
            if no != "EQ2" or f != "you": raise Refuse("trigger SpellCast", p.line)
            t["if"] = "second_spell"
        if t["f"] == "any": del t["f"]
        return [t]
    def t_SpellCastOrCopy(self, p):
        v, who = p.take("ValidCard"), p.take("ValidActivatingPlayer")
        p.need("ValidSA", "Spell", "Instant,Sorcery", "Spell.Instant,Spell.Sorcery")
        if who != "You" or v not in ("Instant,Sorcery", None): raise Refuse("trigger SpellCastOrCopy", p.line)
        return [{"on": "magecraft", "f": "you"}]
    def t_Phase(self, p):
        ph, who = p.take("Phase"), p.take("ValidPlayer")
        on = {"Upkeep": ("upkeep", "any_upkeep"), "End of Turn": ("end", "any_end"), "Main1": ("main", None), "BeginCombat": ("combat", "combat"), "Draw": (None, "draw_step")}.get(ph)
        if not on: raise Refuse("trigger Phase", str(ph))
        if who == "You":
            if on[0] is None: raise Refuse("trigger Phase", p.line)
            return [{"on": on[0], **({"if": "your_turn"} if ph == "BeginCombat" else {})}]
        if not on[1]: raise Refuse("trigger Phase", p.line)
        if who in ("Player", None): return [{"on": on[1]}]
        if who in ("Opponent", "Player.Opponent", "Player.Other"): return [{"on": on[1], "if": "not your_turn"}]
        raise Refuse("trigger Phase", f"ValidPlayer$ {who}")
    def t_LifeGained(self, p):
        if p.take("ValidPlayer") != "You": raise Refuse("trigger LifeGained", p.line)
        return [{"on": "gain_life", "if": "that_is_you"}]
    def t_Drawn(self, p):
        v, n = p.take("ValidCard"), p.take("Number")
        c = {"Card.YouCtrl": "that_is_you", "Card.YouOwn": "that_is_you", "Card.OppOwn": "not that_is_you", "Card.OppCtrl": "not that_is_you"}.get(v) or self.no("trigger Drawn", v)
        if n not in (None, "2"): raise Refuse("trigger Drawn", f"Number$ {n}")
        return [{"on": "draw", "if": c + (" and second_card" if n else "")}]
    def t_Discarded(self, p):
        v = p.take("ValidCard")
        c = {"Card.YouCtrl": "that_is_you", "Card.YouOwn": "that_is_you", "Card.OppOwn": "not that_is_you", "Card.OppCtrl": "not that_is_you"}.get(v) or self.no("trigger Discarded", v)
        return [{"on": "discards", "if": c}]
    def t_CounterAddedOnce(self, p):
        v, k = p.take("ValidCard"), p.take("CounterType")
        if v == "Card.Self" and k == "P1P1": return [{"on": "counters_put", "f": "this"}]
        if k == "P1P1" and v and "Self" not in v: return [{"on": "counters_put", "f": self.filt(v)}]
        raise Refuse("trigger CounterAddedOnce", p.line)
    def t_AttackerBlocked(self, p):
        v, b = p.take("ValidCard"), p.take("ValidBlocker")
        if b not in (None, "Creature") or v not in ("Card.Self", "Creature.Self"): raise Refuse("trigger AttackerBlocked", p.line)
        return [{"on": "stopped", "f": "this"}]

    # ---- A:
    def ability(self, p):
        if "SP" in p: return self.spell(p)
        if "AB" not in p: raise Refuse("ability", p.line)
        cost = self.cost(p.take("Cost"))
        zone = p.take("ActivationZone")
        may_self = cost.pop("_self", False)
        a = {}
        # (one script says it in words only: Mindwhip Sliver)
        if p.take("SorcerySpeed") or "ctivate only as a sorcery" in re.sub(r'"[^"]*"', "", p.line): a["sorcery"] = True
        lim = p.take("ActivationLimit")
        if lim == "1": a["once"] = True
        elif lim: raise Refuse("ability", f"ActivationLimit$ {lim}")
        both = None
        if p["AB"] == "Mana" and "Self+ThisTurnEntered" in p.get("IsPresent", "") and "," in p["IsPresent"] and "PresentCompare" not in p:
            v = p["IsPresent"].split(","); me = [x for x in v if "Self+ThisTurnEntered" in x]
            both = me[0]; p["IsPresent"] = ",".join(x for x in v if x not in me)
        cond = self.conds(p)
        if cond: a["if"] = cond
        self.free_x(cost.get("cost", ""), p.line)
        if (r := p.take("ReduceCost")): a["less"] = self.num(r, Ctx("act", itself=True))
        if cost.pop("_discard_self", False):
            if zone != "Hand": raise Refuse("cost", p.line)
        elif zone == "Hand" and not cost.get("exile_self"): raise Refuse("ability in hand", p.line)
        # (nobody is asked for X there)
        if zone == "Graveyard" and "{X}" in cost.get("cost", ""): raise Refuse("cost", "X of an ability in the graveyard")
        if zone in ("Hand", "Graveyard"): a["zone"] = zone.lower()
        elif zone not in (None, "Battlefield"): raise Refuse("ability", f"ActivationZone$ {zone}")
        # (a card that isn't on the battlefield can't be sacrificed)
        if zone in ("Hand", "Graveyard"): may_self = False
        if p["AB"] == "ManaReflected" and not zone:
            p.take("AB"); p.need("ColorOrType", "Color"); p.need("Valid", "Land.OppCtrl"); p.need("ReflectProperty", "Produce"); p.done("ManaReflected")
            if cost != {"tap": True} or a: raise Refuse("mana ability", p.line)
            self.manas.append({"n": 1, "c": "opp"}); return
        if p["AB"] == "Mana" and not zone:
            self.mana(p, cost, a, may_self)
            if both: self.manas.append(self.manas[-1] | {"if": "just_entered"})
            return
        if p["AB"] == "Untap" and p.get("ValidTgts") == "Forest" and cost == {"tap": True} and not a and not zone and set(p) - p.used - {"AB", "ValidTgts", "SpellDescription", "TgtPrompt", "AILogic"} == set():
            self.one("arbor", True); return
        c = Ctx("act", itself=False); c.selfsac = bool(cost.get("sac"))
        t0, many = p.get("ValidTgts"), p.get("TargetMin")
        # (the engine has one number for an ability: X, or which permanent is sacrificed)
        if set(cost) & {"sac_f", "sac_many"} and "{X}" in cost.get("cost", ""): raise Refuse("cost", "X and a sacrifice to choose")
        if "sac_f" in cost and "n" not in cost["sac_f"]: c.it = "sacrificed"
        if self.is_("Planeswalker"): a.pop("sorcery", None)
        fx = self.chain(p, c)
        if not fx: raise Refuse("ability without effect", p.line)
        # (the card itself is a permanent)
        if (c0 := self.wants(p, t0, many, fx)) and (zone or c0 != "#permanent >= 1"): a["if"] = (a["if"] + " and " if "if" in a else "") + c0
        fight = len(fx) == 1 and fx[0]["do"] in ("pump",) and "to" not in fx[0] and not cost.get("tap") and "sorcery" not in a
        # (evasion: before the attack or before blocks)
        if fight and set(fx[0].get("kw", "").split()) & {"flying", "menace", "unblockable", "fear", "shadow", "swampwalk", "islandwalk", "vigilance", "haste", "reach"}: a["before"] = fx[0]["brief"] = True
        elif fight: a["combat"] = True
        # (its target is chosen before it is sacrificed)
        if cost.get("sac") or cost.get("exile_self"):
            for x in fx:
                if x["do"] == "revive": x["not_src"] = True
        self.feeds(cost, fx)
        if may_self: self.feeds({"sac": True}, fx)
        # (how often it has resolved: it counts itself)
        if re.search(r"\bticks\b", str(fx)):
            if any("tick" in str(x) for x in [*self.acts, *self.trigs]): raise Refuse("number", "Count$ResolvedThisTurn")
            fx = [{"do": "tick"}] + fx
        self.acts.append(cost | a | {"do": fx})
        self.itself_too(cost, a, fx, may_self)
    def free_x(self, cost, l):
        """{X} is what its player chooses, unless the card says what it is (Voodoo Doll: "X is the number of pin counters on it")."""
        if "{X}" in cost and self.svars.get("X", "Count$xPaid") != "Count$xPaid": raise Refuse("cost", f"X is not free: {l}")
    def itself_too(self, cost, a, fx, may_self):
        """"Sacrifice a creature" can be the creature itself, which the engine has as a second ability."""
        if not may_self: return
        # (what is said about a target isn't said about what was sacrificed)
        own = lambda l: [{k: v for k, v in x.items() if not (k == "fx" and x["do"] in ("aim", "aim_trick"))} for x in l]
        # (nothing gained by a creature that grows by sacrificing itself)
        alone = all(x["do"] in ("pump", "counters", "regenerate", "untap") and x.get("to", x.get("f", "self")) in ("self", "this") for x in fx)
        if alone or "n" in cost["sac_f"] or cost.get("sac_exile") or cost.get("sac_bounce") or "'it" in str(own(fx)):
            if not alone or any("Mode$ Sacrificed" in l or "Destination$ Graveyard" in l for l in self.t): self.says("never pays with itself for its own ability")
            self.acts[-1]["sac_f"] = dict(self.acts[-1]["sac_f"], f=" | ".join(join(x, "other") for x in self.acts[-1]["sac_f"]["f"].split(" | ")))
            return
        self.acts.append({k: v for k, v in cost.items() if k != "sac_f"} | {"sac": True} | a | ({"same": True} if a.get("once") else {}) | {"do": fx})
        f = self.acts[-2]["sac_f"]["f"]
        self.acts[-2]["sac_f"] = {"f": " | ".join(join(x, "other") for x in f.split(" | "))}
    def spell(self, p):
        cost = p.take("Cost")
        if cost:
            a = self.cost(cost)
            a.pop("_self", None)
            if a.pop("cost", "") != payable(braces(self.head.get("ManaCost", ""))): raise Refuse("cost of a spell", cost)
            if "sac_f" in a:
                f = a.pop("sac_f")
                if "X" in self.head.get("ManaCost", ""): raise Refuse("cost of a spell", "X and a sacrifice to choose")
                if "n" in f or a.pop("sac_exile", 0) or a.pop("sac_bounce", 0): raise Refuse("cost of a spell", cost)
                self.one("sac_cost", f["f"])
            if "discard" in a: self.one("discard_cost", a.pop("discard"))
            if a: raise Refuse("cost of a spell", cost)
        if self.permanent:
            # an Aura's "Attach" line, or a permanent spell with an announced X
            if p["SP"] == "Attach" and "Aura" in self.subs: p.take("SP"); p.take("ValidTgts"); p.done("Attach"); return
            if p["SP"] in ("PermanentCreature", "PermanentNoncreature"): p.take("SP"); p.take("Announce"); p.done("permanent"); return
            raise Refuse("spell", p.line)
        p.take("Announce")
        c = Ctx("spell", spell=True)
        t = p.get("ValidTgts")
        self.saying = True
        fx = self.chain(p, c)
        self.saying = False
        if not fx: raise Refuse("a spell without an effect")
        if self.over:
            if not t or len(fx) != 1: raise Refuse("keyword Overload", p.line)
            self.one("other", {"name": "overload", "cost": self.over})
            self.e.pop("trick", None)
            if fx[0]["do"] in ("aim", "aim_trick"):
                every = [dict(x, to="each " + fx[0]["f"]) for x in fx[0]["fx"] if x.get("to") == "it"]
                if len(every) != len(fx[0]["fx"]): raise Refuse("keyword Overload", p.line)
            elif fx[0]["do"] in ("remove", "damage") and "any_target" not in str(fx): every = [dict(fx[0], to="each " + fx[0]["to"])]
            else: raise Refuse("keyword Overload", p.line)
            self.e["needs"] = self.worth_it(t)
            fx = [{"do": "if", "c": "x >= 1", "then": every, "else": fx}]
        fx = self.instead(fx)
        # (205.4e: a legendary instant or sorcery is for whoever has a legendary creature or planeswalker)
        lead = "#creature legendary you | planeswalker legendary you >= 1" if self.is_("Legendary") else None
        if self.is_("Instant") and not lead and self.saves(fx):
            if "spell" in self.e and (c0 := self.wants(p, t, p.get("TargetMin"), fx)): self.e["needs"] = c0
            return
        if "needs" not in self.e and (c0 := self.wants(p, t, p.get("TargetMin"), fx)): self.e["needs"] = c0
        if lead: self.e["needs"] = lead + (" and " + self.e["needs"] if "needs" in self.e else "")
        self.one("spell", fx)
    def worth_it(self, t): return self.bad(f"#{self.all(self.filt(t))} >= 1")
    def bad(self, c):
        """There is a target for something bad: `foe` where the card doesn't say whose (for the pilot it has to work for somebody else)."""
        if not c.startswith("#"): return c
        f, _, n = c[1:].rpartition(" >= ")
        return "#" + " | ".join(x if {"opp", "you"} & set(x.split()) else self.all(x) + " foe" for x in f.split(" | ")) + " >= " + n
    def hurts(self, x):
        """Is this effect bad for its target?"""
        do, low = x["do"], lambda n: isinstance(n, (int, str)) and str(n).startswith("-")
        if do in ("watch", "track", "times", "pays", "unless"): return bool(x["fx"]) and self.hurts(x["fx"][0])
        if do == "if": return bool(x["then"]) and self.hurts(x["then"][0])
        # ("untap target creature and gain control of it")
        if do in ("aim", "aim_trick") and any(y["do"] == "control" and "by" not in y for y in x["fx"]): return True
        if do == "aim": return not x.get("own")
        if do == "aim_trick": return any(self.hurts(y) for y in x["fx"])
        if do == "pump": return low(x.get("t")) or low(x.get("p")) and "t" not in x
        return (do == "counters" and low(x.get("n")) or do in ("remove", "damage", "tap", "detain", "freeze", "stun_target", "wane", "cant_block", "shrink", "borrow", "take_over", "hold", "control", "goads", "uncount") or do == "put" and x.get("kind") in ("stun", "-1/-1", "finality", "age")
            or do == "carry" and isinstance(x.get("from"), str) and x["from"] not in ("it", "self"))
    def hurts_(self, q):
        """The same for a line of a script."""
        api = q.get("DB")
        if api == "ChangeZone": return q.get("Origin") == "Battlefield" and q.get("Destination") != "Battlefield" and "Destination$ Battlefield" not in self.rest_text(q.get("SubAbility") or "")
        if api == "Pump": return any((q.get(k) or "").startswith("-") for k in ("NumAtt", "NumDef"))
        return api in ("Destroy", "DealDamage", "Tap", "GainControl", "Goad", "RemoveCounter") or api == "PutCounter" and q.get("CounterType") in ("M1M1", "STUN")
    def instead(self, fx):
        """"2 damage to target creature; if you control a black permanent, destroy it instead": one target for both, whichever happens."""
        if len(fx) < 2 or [x["do"] for x in fx[:2]] != ["if", "if"] or any("else" in x for x in fx[:2]): return fx
        a, b = fx[:2]; m, n = (re.fullmatch(r"(.+) (<=|>=) (\d+)", x["c"]) for x in (a, b)); one, two = a["then"], b["then"]
        if not m or not n or len(one) != 1 or one[0]["do"] not in ("damage", "remove") or not any(x.get("to") == "it" for x in two): return fx
        if m[1] != n[1] or (m[2], n[2]) != ("<=", ">=") or int(n[3]) != int(m[3]) + 1 or two[0].get("to") != "it": raise Refuse("a later part", "about a target that may not be there")
        return [{"do": "if", "c": a["c"], "then": one, "else": [dict(two[0], to=one[0]["to"]), *two[1:]]}, *fx[2:]]
    def saves(self, fx):
        """An instant that saves something of yours: the engine casts it in response."""
        x = fx[0]
        safe = lambda k: {"hexproof", "indestructible", "protection"} & set(k.split())
        if x["do"] == "pump" and x.get("to") in ("each creature you", "each permanent you", "each you") and safe(x.get("kw", "")) and set(x) == {"do", "kw", "to"} and len(fx) == 1:
            self.one("protect", x["kw"]); self.one("protect_all" if "creature" in x["to"] else "protect_perms", True)
            return True
        if x["do"] in ("aim", "aim_trick") and all("you" in y.split() for y in x["f"].split(" | ")) and all(y["do"] in ("pump", "counters") and y.get("to") == "it" for y in x["fx"]):
            kw = [y["kw"] for y in x["fx"] if "kw" in y]
            if len(kw) != 1 or not safe(kw[0]): return False
            rest = [{k: v for k, v in y.items() if k != "kw"} for y in x["fx"]]
            rest = [y for y in rest if set(y) - {"do", "to"} or y["do"] == "counters"]
            life = all(y["do"] == "life" for y in fx[1:])
            # (with `protect_f` the rest happens too; without a target of its own it would be cast for that alone)
            more = not life and all(y["do"] in ("life", "scry", "surveil", "draw") for y in fx[1:])
            # (in response the engine does `protect` and `protect_do`, and of a spell with a target only its life)
            if not life and (rest or not more): return False
            if more: self.e["wait"] = "life <= -99"; self.says("only cast in response or in a fight")
            self.one("protect", kw[0])
            if x["f"] != "you" or not life: self.one("protect_f", "permanent you" if x["f"] == "you" else x["f"])
            if rest: self.one("protect_do", rest); self.one("spell", fx)
            elif fx[1:]: self.one("spell", fx[1:])
            # (a person may cast it at any time: then it does what it says)
            elif x["do"] == "aim_trick" or self.e.get("protect_f"): self.one("spell", fx)
            self.e.pop("trick", None)
            return True
        return False
    def mana(self, p, cost, a, may_self):
        p.take("AB")
        s, amount = p.take("Produced"), p.take("Amount") or "1"
        n = self.num(amount, Ctx("mana", itself=True))
        cond = a.pop("if", None)
        if a.pop("sorcery", None) or a.pop("less", None): raise Refuse("mana ability", p.line)
        only = p.take("RestrictValid")
        sub = p.take("SubAbility")
        for k in ("AINoRecursiveCheck", "NoCounter"): p.take(k) and self.no("mana ability", p.line) if k in p else None
        if s == "Chosen" or s == "Combo Chosen": raise Refuse("mana of a chosen colour", p.line)
        p.done("mana ability")
        life = cost.get("life", 0)
        if sub:
            q = P(self.svars[sub])
            if q.take("DB") != "DealDamage" or q.take("Defined") != "You": raise Refuse("mana ability with an effect", q.line)
            life += int(q.take("NumDmg")); q.done("mana ability")
        if any(k in cost for k in ("sac_f", "discard", "pitch", "plus", "minus", "loyalty", "gy_exile", "bounce")):
            if "sac_f" not in cost or life or sub or only or cond or set(cost) - {"sac_f", "tap", "cost"}: raise Refuse("mana ability", p.line)
            c = Ctx("act", it="sacrificed"); fx = self.x_Mana(P(p.line), c)
            self.acts.append(cost | a | {"do": fx}); self.itself_too(cost, a, fx, may_self)
            return
        m = {}
        if s in ("Any", "Combo Any", "Combo ColorIdentity"): m["c"] = "any"
        elif s.startswith("Combo ") and all(x in "WUBRGC" for x in s[6:].split()): m["c"] = "".join(s[6:].split())
        elif all(x in "WUBRGC" for x in s.split()):
            w = s.split()
            if len(set(w)) == 1: 
                m["c"] = w[0]
                if len(w) > 1: n = n * len(w) if isinstance(n, int) else self.no("mana ability", p.line)
            else:
                if n != 1 or len(set(w)) != len(w): raise Refuse("mana ability", p.line)
                m["c"] = "".join(w); n = len(w); m["each"] = True
        else: raise Refuse("mana ability", f"Produced$ {s}")
        if s == "Any" and n != 1: m["same"] = True
        if isinstance(n, int): m["n"] = n
        elif n == "charge": m["n"] = 1; m["per_charge"] = True
        elif re.fullmatch(r"#[^#+*]+", n) and " if " not in n and "half" not in n: m["n"] = 1; m["count"] = n
        else: m["n"] = 1; m["count"] = n
        if not cost.pop("tap", False): m["no_tap"] = True
        if cost.pop("sac", False): m["sac"] = True
        elif m.get("no_tap"): raise Refuse("mana ability", p.line)
        cost.pop("life", None)
        if life: m["life"] = life
        if (x := cost.pop("cost", None)):
            if x == "{1}" and only: m["feed"] = True
            elif x == "{1}" or re.fullmatch(r"\{\w/\w\}", x): m["filter"] = x
            elif re.fullmatch(r"\{\dE\}", x): m["energy"] = int(x[1])
            else: raise Refuse("mana ability that costs mana", x)
        if (x := cost.pop("charge", None)): m["charge"] = -x; raise Refuse("mana ability that uses counters", p.line)
        if (x := cost.pop("tap_f", None)):
            if x["f"] not in ("creature you", "creature") or x["n"] != 1: raise Refuse("mana ability", p.line)
            m["taps_creature"] = True
        if cost: raise Refuse("mana ability", p.line)
        if only: self.only(m, only)
        if cond: m["if"] = cond
        if a: raise Refuse("mana ability", p.line)
        m = {"n": m.pop("n"), "c": m.pop("c")} | m
        self.manas.append(m)
    def only(self, m, s):
        """Mana for some spells or abilities only."""
        sp, ab = [], []
        for x in s.split(","):
            w, _, f = x.partition(".")
            if w == "Spell" and f: sp.append(f)
            elif w == "Activated" and f: ab.append(f)
            elif w == "Activated": raise Refuse("mana for abilities only", s)
            else: raise Refuse("mana restriction", s)
        fix = lambda f: f if f.split("+")[0].split(".")[0] in TYPES or f.split("+")[0] in self.lib.kinds else "Card." + f
        sp, ab = [fix(x) for x in sp], [fix(x).replace("+inZoneBattlefield", "").replace(".inZoneBattlefield", "") for x in ab]
        if not sp or (ab and ab != sp): raise Refuse("mana restriction", s)
        m["only"] = self.filt(",".join(sp), stack=True)
        if ab: m["abil"] = True
