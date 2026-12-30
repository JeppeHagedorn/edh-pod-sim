#!/usr/bin/env python3
"""Tests of tools/library.py on small faces written for this, and of data/library as it is: python3 tools/test_library.py (no checkout of Forge needed)."""
import json, os, pathlib, sys, unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from library import about, blank, body, facts, identity, key, read, sides
from brackets import OWNER, ROOT, SPEED, load, rules
from shown import shown


def face(**k): return dict(dict(Name="X", ManaCost="1 G", Types="Creature Bear", Oracle="", K=[]), **k)


class Library(unittest.TestCase):
    def test_names(self):
        self.assertEqual(key("Lim-Dûl's Vault"), key("lim dul's  vault")); self.assertEqual(key("Æther Vial"), "aethervial")
    def test_identity_counts_costs_rules_and_other_faces_but_no_reminders(self):
        self.assertEqual(identity([face(Oracle="{W/P}, {T}: Draw a card. (Then add {R}.)"), face(ManaCost="no cost", Types="Land Island", Oracle="")]), "WUG")
        self.assertEqual(identity([face(ManaCost="3", Types="Artifact", Oracle="{T}: Add {C}.")]), "")
        self.assertEqual(identity([face(ManaCost="no cost", Colors="red")]), "R")
    def test_who_can_be_a_commander(self):
        self.assertEqual(about([face(Types="Legendary Creature Bear", K=["Partner with:Toothy, Imaginary Friend:Toothy"])]), {"c": 1, "p": "with Toothy, Imaginary Friend"})
        self.assertEqual(about([face()]), 0)
        self.assertEqual(about([face(Types="Legendary Planeswalker Teferi", Oracle="Teferi can be your commander.")]), {"c": 1})
        self.assertEqual(about([face(Oracle="A deck can have up to seven cards named X.")]), {"n": 7})
        self.assertEqual(about([face(Oracle="Take an extra turn after this one.")]), {"x": 1})
        self.assertEqual(about([face(Oracle="Delve (It pays.)\\nTake an extra turn after this one.")]), {"x": 1})
        craft = lambda s: about([dict(face(Types="Legendary Artifact Spacecraft"), S=[s])])
        self.assertEqual(craft("Mode$ Continuous | Station$ 8 | AddType$ Creature | SetPower$ 5 | SetToughness$ 5"), {"c": 1}); self.assertEqual(craft("Mode$ Continuous | Station$ 20 | AddAbility$ X"), 0)
        self.assertEqual(about([dict(face(Types="Legendary Planeswalker Grist"), S=["Mode$ Continuous | ExcludeZone$ Battlefield | SetPower$ 1 | AddType$ Creature & Insect"])]), {"c": 1})
    def test_a_blank_land_makes_its_mana_and_a_creature_is_a_body(self):
        f = lambda t, o: blank(face(ManaCost="no cost", Types=t, Oracle=o), None)
        self.assertEqual(f("Land", "X enters tapped.\\n{T}: Add {G} or {W}.\\nSomething else."), {"blank": True, "mana": [{"n": 1, "c": "GW"}], "tapped": True})
        self.assertEqual(f("Land Swamp", "({T}: Add {B}.)"), {"blank": True, "mana": [{"n": 1, "c": "B"}]})
        self.assertEqual(f("Land", "{T}: Tap target creature."), {"blank": True})
        self.assertEqual(blank(face(K=["Flying", "Ward:2", "Defender"]), None), {"blank": True, "kw": "flying cant_attack"})
        # a rule about what its mana is for: none at all
        self.assertEqual(blank(face(Oracle="{T}: Add {G}{G}. Spend this mana only on Bears."), None), {"blank": True})
        # no cost: nobody can cast it, it isn't free
        self.assertEqual(blank(face(ManaCost="no cost", Types="Sorcery"), None), {"blank": True, "needs": "no_cost"})
    def test_a_blank_is_never_more_than_the_card(self):
        rock = lambda o: blank(face(ManaCost="1", Types="Artifact", Oracle=o), None).get("mana")
        for o in ("X doesn't untap during your untap step.\\n{T}: Add {C}{C}{C}.", "If X would enter, you may discard a land card instead.\\n{T}: Add one mana of any color.", "{T}: Add one mana of any color among legendary creatures you control.",
                  "At the beginning of your upkeep, flip a coin. If you lose the flip, X deals 3 damage to you.\\n{T}: Add {C}{C}."): self.assertIsNone(rock(o), o)
        self.assertEqual(rock("{T}: Add {C}{C}.\\n{2}, {T}, Sacrifice X: Draw a card."), [{"n": 2, "c": "C"}])
        self.assertEqual(blank(face(Types="Artifact", Oracle="X enters tapped.\\n{T}: Add {G}."), None), {"blank": True, "mana": [{"n": 1, "c": "G"}], "tapped": True})
        self.assertEqual(blank(face(ManaCost="no cost", Types="Land", Oracle="When you play another land, sacrifice X.\\n{T}: Add {C}{C}."), None)["mana"], [{"n": 1, "c": "C"}])
        size = lambda pt, cost: facts(face(PT=pt, ManaCost=cost), True)[2]
        self.assertEqual([size("12/12", "1"), size("7/7", "B B"), size("3/3", "1 G"), size("0/7", "1 W"), size("*/*", "3 G")], ["2/2", "3/3", "3/3", "0/7", "4/4"])
        god = face(Types="Legendary Enchantment Creature God", PT="5/5", Oracle="Indestructible\\nAs long as your devotion to blue is less than five, X isn't a creature.")
        self.assertEqual(facts(god, True)[1:], ["Legendary Enchantment — God", ""]); self.assertEqual(facts(god)[2], "5/5")
        self.assertIn("Creature", facts(face(PT="5/5", Types="Enchantment Creature Avatar", Oracle="Impending 4 (It isn't a creature until the last is removed.)"), True)[1])
    def test_what_the_converter_once_got_wrong(self):
        """On every converted card: a target chosen inside the first one's place (Decimate destroyed only its last), and a basic land type's mana that stands only in reminder text (Murmuring Bosk)."""
        def lost(x):
            if isinstance(x, list): return any(map(lost, x))
            return isinstance(x, dict) and (x.get("do") == "aim" and [y.get("do") for y in x.get("fx", [])] == ["aim"] or any(map(lost, x.values())))
        self.assertTrue(lost({"spell": [{"do": "aim", "f": "land", "fx": [{"do": "aim", "f": "land", "fx": []}]}]}))
        lands = 0
        for n, c in (read("works")["cards"] | read("parts")["cards"]).items():
            self.assertFalse(lost(c[6]), n)
            if not c[6] or "Land" not in c[1] or c[1].startswith("Basic "): continue
            has = {x for a in c[6].get("mana", []) for x in ("WUBRG" if a.get("c") == "any" else a.get("c") or "")}
            for t, x in zip(("Plains", "Island", "Swamp", "Mountain", "Forest"), "WUBRG"):
                if t in c[1].split(): self.assertIn(x, has, n); lands += 1
        self.assertGreater(lands, 60)
    def test_sizes_that_vary(self):
        self.assertEqual([body(face(PT=x)) for x in ("2/3", "*/1+*", "0/0", "-1/4")], ["2/3", "2/2", "2/2", "-1/4"]); self.assertEqual(body(face()), "")
    def test_faces_of_a_script(self):
        self.assertEqual([f["Name"] for f in sides("Name:A\nManaCost:1\nTypes:Artifact\nK:Flash\nOracle:Flash\n\nALTERNATE\n\nName:B\nTypes:Land\nOracle:x")], ["A", "B"])
    def test_the_library_as_it_is(self):
        works, parts, blanks, names = read("works"), read("parts"), read("blanks"), read("names")
        cards = works["cards"] | parts["cards"] | blanks["cards"]
        self.assertGreater(len(works["cards"]), 12000); self.assertEqual(len(cards), len(works["cards"]) + len(parts["cards"]) + len(blanks["cards"])); self.assertEqual(works["forge"], blanks["forge"])
        self.assertEqual([n for n in [*names["faces"].values(), *names["worlds"].values()] if n not in cards], [])
        self.assertFalse([n for n in names["banned"] if n not in cards]); self.assertIn("Black Lotus", names["banned"])
        ours = {}
        for f in (pathlib.Path(__file__).resolve().parent.parent / "data/cards").glob("*.json"): ours |= json.loads(f.read_text(encoding="utf-8"))["cards"]
        # what is made by hand goes first; after mapping a card: tools/library.py --forge DIR
        self.assertFalse([n for n in ours if n in blanks["cards"] or n in parts["cards"] or n in works["cards"] and works["cards"][n][6] != 0])
    def test_no_deck_lost_its_measurement_in_a_merge(self):
        self.assertEqual(sorted(json.loads(SPEED.read_text())["decks"]), shown(ROOT))
    def test_a_bracket_above_the_rules_says_why(self):
        """A deck that nobody has measured has its bracket from the rules or from its owner, and says so."""
        done = json.loads(SPEED.read_text())["decks"]
        for s in OWNER:
            if s not in done and load(s)["bracket"] > rules(s)["floor"]: self.assertIn("owner's word", load(s)["bracket_why"], s)
    @unittest.skipUnless(os.environ.get("FORGE"), "FORGE=DIR: a checkout of Forge")
    def test_the_order_of_conversion_changes_nothing(self):
        """Every entry stands in the library as the converter makes it, tokens and halves of cards included, whichever card comes first."""
        from forge_cards import converted
        from from_forge import Forge
        f = Forge(os.environ["FORGE"]); works = read("works"); now = converted(f, 5)
        same = lambda e, l: json.loads(json.dumps(e)) == l or l is None and not set(e) & {"adventure_half", "back", "trig", "act", "stat", "spell"}
        self.assertEqual([n for n, (e, _) in now.items() if n not in works["cards"] or works["cards"][n][6] != 0 and not same(e, works["cards"][n][6])], [])
        self.assertEqual({n for n, c in works["cards"].items() if c[6] != 0} - set(now), set()); self.assertEqual([n for n, t in works["tokens"].items() if json.loads(json.dumps(f.new.get(n))) != t], [])
        # and the partial ones after them, each out of its script again
        from forge_partial import partial
        parts = read("parts"); again = {n: partial(f, n, f.script(n))[0] for n in reversed(parts["cards"])}
        self.assertEqual([n for n, e in again.items() if json.loads(json.dumps(e)) != parts["cards"][n][6]], []); self.assertEqual([n for n, t in parts["tokens"].items() if json.loads(json.dumps(f.new.get(n))) != t], [])


if __name__ == "__main__":
    unittest.main()
