#!/usr/bin/env python3
"""Tests of tools/forge_partial.py: each rule on small scripts written for this, and data/library/parts.json as it is. python3 tools/test_partial.py; with FORGE=DIR also cards of a checkout of Forge."""
import json, os, pathlib, re, sys, tempfile, unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from from_forge import Forge, Refuse, ROOT
from forge_partial import READ, Half, harm, partial

NOBODY = dict(no={}, yes={}, lead={})
DRAWS = "T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ D | TriggerDescription$ When CARDNAME enters, draw a card.\nSVar:D:DB$ Draw | NumCards$ 1\n"
# (nothing that the converter will ever know)
def odd(words, kind="T", more=""): return {"T": f"T:Mode$ NoSuchEvent | Execute$ Odd | TriggerDescription$ {words}\nSVar:Odd:DB$ Draw | NumCards$ 1{more}\n", "S": f"S:Mode$ NoSuchRule | Description$ {words}{more}\n", "A": f"A:AB$ NoSuchEffect | Cost$ 2 | SpellDescription$ {words}{more}\n"}[kind]
def beast(lines, oracle, types="Creature Beast", pt="PT:3/3\n", cost="2 G"): return f"Name:Test Beast\nManaCost:{cost}\nTypes:{types}\n{pt}{lines}Oracle:{oracle}"
ENTERS = "When Test Beast enters, draw a card."


class Rules(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.TemporaryDirectory(); root = pathlib.Path(cls.dir.name)
        (root / "forge-gui/res/cardsfolder").mkdir(parents=True); (root / "forge-gui/res/tokenscripts").mkdir(); (root / "forge-gui/res/lists").mkdir()
        (root / "forge-gui/res/lists/TypeLists.txt").write_text("[CreatureTypes]\nBeast:Beasts\n[LandTypes]\nForest\n[ArtifactTypes]\nEquipment\n[EnchantmentTypes]\nAura\n")
        cls.forge = Forge(root)
    @classmethod
    def tearDownClass(cls): cls.dir.cleanup()
    def half(self, text, read=NOBODY): return partial(self.forge, "Test Beast", text, read)[0]
    def refused(self, text, why, read=NOBODY):
        with self.assertRaises(Refuse) as r: self.half(text, read)
        self.assertRegex(r.exception.part or str(r.exception), why)

    def test_a_line_more_is_left_out_and_named_in_the_cards_own_words(self):
        w = "Whenever Test Beast sings, you gain 1 life."; e = self.half(beast(DRAWS + odd(w), f"{ENTERS}\\n{w}"))
        self.assertEqual(e["missing"], [w]); self.assertEqual(e["trig"], [{"on": "enter_self", "do": [{"do": "draw"}]}])
    def test_only_the_refused_keyword_of_a_line_goes(self):
        e = self.half(beast(DRAWS + "K:Trample\nK:Banding\n", f"Trample, banding\\n{ENTERS}")); self.assertEqual(e["missing"], ["Banding"]); self.assertEqual(e["kw"], "trample")
        s = "S:Mode$ Continuous | Affected$ Creature.EquippedBy | AddPower$ 2 | AddToughness$ 2 | AddKeyword$ Trample & Protection:Card.Odd | Description$ Equipped creature gets +2/+2 and has trample and protection from odd.\nK:Equip:2\n"
        e = self.half(beast(s, "Equipped creature gets +2/+2 and has trample and protection from odd.\\nEquip {2}", "Artifact Equipment", ""))
        self.assertEqual(e["missing"], ["Protection from odd"]); self.assertEqual(e["equip"], {"cost": "{2}", "p": 2, "t": 2, "kw": "trample"})
    def test_a_drawback_a_price_or_a_restriction_is_never_left_out(self):
        for w in ("At the beginning of your upkeep, sacrifice Test Beast unless you pay {2}.", "Test Beast can't block.", "When Test Beast attacks, sacrifice it at end of combat.", "Test Beast enters tapped.", "At the beginning of your upkeep, you lose 1 life.", "Whenever Test Beast attacks, each player draws a card.",
                  "Test Beast attacks each combat if able.", "Test Beast doesn't untap during your untap step.", "As long as your devotion to green is less than five, Test Beast isn't a creature.", "Test Beast enters under the control of an opponent of your choice.", "Whenever Test Beast becomes unattached from a permanent, sacrifice that permanent.",
                  "Whenever Test Beast blocks, it gets -4/+4 until end of turn.", "You can't sacrifice Treasure tokens.", "Players have no maximum hand size.", "If Test Beast would die, exile it instead.", "Your life total becomes 1.", "When Test Beast leaves the battlefield, destroy enchanted creature.", "Test Beast can block only creatures with flying."):
            self.refused(beast(DRAWS + odd(w, "S"), f"{ENTERS}\\n{w}"), "harm")
        # a cost or restriction that is part of an additional ability doesn't matter: nobody has to use it
        self.assertEqual(harm("{2}, Sacrifice thiscard: You gain 3 life. Activate only as a sorcery."), ""); self.assertNotEqual(harm("{2}: thiscard gets +1/+0. Any player may activate this ability."), "")
        for k in ("Defender Of Old", "Echo:2 G", "Fading:3", "Vanishing:3", "Devour:1", "Champion:Creature"): self.refused(beast(DRAWS + f"K:{k}\n", f"{k.split(':')[0]}\\n{ENTERS}"), "keyword|not a line of its own")   # (or the converter knows it by now)
    def test_what_it_is_played_for_is_never_left_out(self):
        for w in ("If you tap a permanent for mana, you add three times as much, add {G}{G}.", "You may cast spells from your hand without paying their mana costs.", "Whenever you cast a spell, you gain 1 life.", "Creature spells you cast cost {2} less to cast.", "Search your library for a card."): self.refused(beast("K:Trample\n" + DRAWS + odd(w, "S"), f"Trample\\n{ENTERS}\\n{w}"), "main|harm")
        self.refused(beast("K:Trample\n" + odd("Whenever Test Beast sings, you gain 1 life."), "Trample\\nWhenever Test Beast sings, you gain 1 life."), "nothing but keywords")
        # strive is a price: without it any number of targets would cost nothing
        w = "Strive — This spell costs {2} more to cast for each target beyond the first."; self.refused(beast("A:SP$ Draw | NumCards$ 2 | SpellDescription$ Draw two cards.\nK:Strive:2\n", f"{w}\\nDraw two cards.", "Sorcery", ""), "keyword|harm|a spell")
        # an instant or a sorcery: only one more way to cast it
        spell = "A:SP$ Draw | NumCards$ 2 | SpellDescription$ Draw two cards.\n"
        self.assertEqual(self.half(beast(spell + "K:Spectacle:U\n", "Spectacle {U}\\nDraw two cards.", "Sorcery", ""))["missing"], ["Spectacle {U}"])
        self.assertEqual(self.half(beast(spell + "S:Mode$ NoSuchRule | Description$ If you control a commander, you may cast this spell without paying its mana cost.\n", "If you control a commander, you may cast this spell without paying its mana cost.\\nDraw two cards.", "Instant", ""))["spell"], [{"do": "draw", "n": 2}])
        # (copies that nobody pays for are its effect: Bitter Ordeal)
        self.refused(beast(spell + "K:Gravestorm\n", "Draw two cards.\\nGravestorm", "Sorcery", ""), "a spell without a part")
        self.refused(beast(spell + odd("You gain 3 life.", "S"), "Draw two cards.\\nYou gain 3 life.", "Sorcery", ""), "a spell without a part"); self.refused(beast("A:SP$ NoSuchEffect | SpellDescription$ Sing.\n", "Sing.", "Sorcery", ""), "without an effect|a spell")
        # a land that makes one colour: for what it does besides
        self.refused(beast("A:AB$ Mana | Cost$ T | Produced$ G | SpellDescription$ Add {G}.\n" + odd("Sing.", "A").replace("Cost$ 2", "Cost$ 2 T"), "{T}: Add {G}.\\n{2}, {T}: Sing.", "Land", "", "no cost"), "a land")
        # what is left only hurts
        hurts = "T:Mode$ Phase | Phase$ Upkeep | ValidPlayer$ You | TriggerZones$ Battlefield | Execute$ L | TriggerDescription$ At the beginning of your upkeep, you lose 1 life.\nSVar:L:DB$ LoseLife | LifeAmount$ 1\n"
        self.refused(beast(hurts + odd("Whenever Test Beast sings, you gain 1 life."), "At the beginning of your upkeep, you lose 1 life.\\nWhenever Test Beast sings, you gain 1 life."), "nothing but keywords")
    def test_what_depends_on_the_missing_line_goes_with_it(self):
        # counters that nothing else brings, what one line remembers for the other, the creature that an Aura is on
        a = "A:AB$ Draw | Cost$ SubCounter<1/CHARGE> | NumCards$ 1 | SpellDescription$ Draw a card.\n"; w = "Whenever Test Beast sings, put a charge counter on it."
        self.refused(beast(a + odd(w, "T", "").replace("DB$ Draw | NumCards$ 1", "DB$ PutCounter | CounterType$ CHARGE"), f"Remove a charge counter from Test Beast: Draw a card.\\n{w}", "Artifact", ""), "tied")
        s = "S:Mode$ Continuous | Affected$ Creature.EnchantedBy | AddPower$ 2 | Description$ Enchanted creature gets +2/+0.\n"
        e = self.half(beast(DRAWS + "K:Bestow:3 G\n" + s, f"Bestow {{3}}{{G}}\\n{ENTERS}\\nEnchanted creature gets +2/+0.", "Enchantment Creature Beast")); self.assertEqual(e["missing"], ["Bestow {3}{G}", "Enchanted creature gets +2/+0."]); self.assertNotIn("equip", e)
        w = "Whenever Test Beast sings, the Ring tempts you."; self.refused(beast(DRAWS + "T:Mode$ RingTemptsYou | ValidPlayer$ You | Execute$ D | TriggerDescription$ Whenever the Ring tempts you, draw a card.\n" + odd(w), f"{ENTERS}\\nWhenever the Ring tempts you, draw a card.\\n{w}"), "tied: the Ring")
        # a printed line that stays has something behind it: haunt lies in one keyword with what it does
        self.refused(beast(DRAWS + "K:Haunt:H\nSVar:H:DB$ Draw | NumCards$ 2\n", f"Haunt\\n{ENTERS}\\nWhen Test Beast enters or the creature it haunts dies, draw two cards."), "tied")
    def test_what_somebody_has_read_goes_before_the_rules(self):
        w = "Whenever Test Beast sings, you gain 1 life."; good = beast(DRAWS + odd(w), f"{ENTERS}\\n{w}"); self.refused(good, "read: no", NOBODY | {"no": {"Test Beast": "no"}})
        w = "Whenever you cast a spell, you gain 1 life."; great = beast(DRAWS + odd(w), f"{ENTERS}\\n{w}"); self.refused(great, "main"); self.assertEqual(self.half(great, NOBODY | {"yes": {"Test Beast": "yes"}})["missing"], [w])
    def test_no_more_than_two_lines_and_no_card_that_works(self):
        l = [f"Whenever Test Beast {x}, you gain 1 life." for x in ("sings", "dances", "sleeps")]; self.refused(beast(DRAWS + "".join(odd(w).replace("Odd", f"Odd{i}") for i, w in enumerate(l)), "\\n".join([ENTERS, *l])), "too many"); self.refused(beast(DRAWS, ENTERS), "not a line")


class Library(unittest.TestCase):
    @classmethod
    def setUpClass(cls): cls.lib = {k: json.loads((ROOT / f"data/library/{k}.json").read_text(encoding="utf-8")) for k in ("works", "parts", "blanks")}; cls.parts = cls.lib["parts"]["cards"]
    def test_a_partial_card_is_counted_once_and_never_as_whole(self):
        self.assertGreater(len(self.parts), 800); self.assertFalse(set(self.parts) & (set(self.lib["works"]["cards"]) | set(self.lib["blanks"]["cards"]))); self.assertEqual(self.lib["parts"]["forge"], self.lib["works"]["forge"])
        ours = {n for p in (ROOT / "data/cards").glob("*.json") for n in json.loads(p.read_text(encoding="utf-8"))["cards"]}; self.assertFalse(ours & set(self.parts))
        self.assertFalse([n for n, c in self.lib["works"]["cards"].items() if c[6] and "missing" in c[6]]); self.assertFalse(set(self.lib["parts"]["tokens"]) & set(self.lib["works"]["tokens"]))
    def test_the_missing_lines_stand_on_the_card_and_none_is_a_drawback(self):
        for n, c in self.parts.items():
            self.assertTrue(1 <= len(c[6]["missing"]) <= 3, n)
            for m in c[6]["missing"]: self.assertIn(m.lower(), c[3].lower(), n)
            if n not in READ["yes"]:
                for m in c[6]["missing"]:
                    if not re.match(r"[^:\"]{1,60}: ", m): self.assertNotRegex(re.sub(r"\([^)]*\)", "", m), r"^(Defender|Echo|Fading|Vanishing|Cumulative upkeep|Devour)|enters tapped|can't block|[Ss]acrifice (it|this)\b(?!.*:)|(?<!If this land )isn't a creature", n)
            self.assertFalse("equip" in c[6] and not re.search("Equipment|Aura", c[1]), n)
    def test_what_was_read(self):
        read = {*READ["read"], *READ["no"], *READ["yes"]}; self.assertGreaterEqual(len(read), 500); self.assertFalse(set(READ["no"]) & set(self.parts)); self.assertFalse(set(READ["no"]) & set(READ["yes"]))
        self.assertTrue(all(READ[k][n] for k in ("no", "yes", "lead") for n in READ[k])); self.assertEqual(self.lib["parts"]["lead"], sorted(READ["lead"]))
        for n in READ["lead"]: self.assertEqual(self.parts[n][5]["c"], 1, n)
    @unittest.skipUnless(os.environ.get("FORGE"), "FORGE=DIR: a checkout of Forge")
    def test_known_cards(self):
        f = Forge(os.environ["FORGE"]); half = lambda n: partial(f, n, f.script(n))[0]
        self.assertEqual(half("Sword of Fire and Ice")["missing"], ["Protection from red and from blue"])
        for n in ("Nyxbloom Ancient", "Omniscience", "Mogis, God of Slaughter", "Grafted Exoskeleton", "Fury", "Cloudform", "Phyrexian Metamorph", "Quark, Humble Proprietor", "Harness by Force", "Ajani's Presence", "Spectra Ward", "Surge Mare", "Unwilling Vessel", "Domesticated Watercourse", "Shape of the Wiitigo"):
            with self.assertRaises(Refuse, msg=n): half(n)
        h = Half(os.environ["FORGE"]); self.assertNotIn("rotection", h.script("Sword of Fire and Ice").split("Oracle:")[1]); self.assertEqual(h.convert("Sword of Fire and Ice")[0], {k: v for k, v in half("Sword of Fire and Ice").items() if k != "missing"})
        self.assertEqual(h.script("Sol Ring"), f.script("Sol Ring"))


if __name__ == "__main__": unittest.main()
