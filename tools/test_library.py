#!/usr/bin/env python3
"""Tests of tools/library.py on small faces written for this, and of data/library as it is: python3 tools/test_library.py (no checkout of Forge needed)."""
import json, pathlib, sys, unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from library import about, blank, body, identity, key, read, sides, worth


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
    def test_sizes_that_vary(self):
        self.assertEqual([body(face(PT=x)) for x in ("2/3", "*/1+*", "0/0", "-1/4")], ["2/3", "2/2", "2/2", "-1/4"]); self.assertEqual(body(face()), "")
    def test_faces_of_a_script(self):
        self.assertEqual([f["Name"] for f in sides("Name:A\nManaCost:1\nTypes:Artifact\nK:Flash\nOracle:Flash\n\nALTERNATE\n\nName:B\nTypes:Land\nOracle:x")], ["A", "B"])
    def test_values(self):
        o = lambda t, c: {"type": t, "cost": c}
        self.assertIsNone(worth({"mana": [{"n": 1, "c": "G"}]}, o("Creature — Elf", "{G}"))); self.assertIsNone(worth({"spell": []}, o("Sorcery", "{G}")))
        draws, arrives = {"trig": [{"on": "cast", "do": [{"do": "draw"}]}]}, {"trig": [{"on": "enter_self", "do": [{"do": "draw"}]}]}
        self.assertGreater(worth(draws, o("Enchantment", "{2}{U}")), worth(arrives, o("Enchantment", "{2}{U}")) + 1.5)
    def test_the_library_as_it_is(self):
        works, blanks, names = read("works"), read("blanks"), read("names")
        cards = works["cards"] | blanks["cards"]
        self.assertGreater(len(works["cards"]), 12000); self.assertEqual(len(cards), len(works["cards"]) + len(blanks["cards"])); self.assertEqual(works["forge"], blanks["forge"])
        self.assertEqual([n for n in [*names["faces"].values(), *names["worlds"].values()] if n not in cards], [])
        self.assertFalse([n for n in names["banned"] if n not in cards]); self.assertIn("Black Lotus", names["banned"])
        ours = {}
        for f in (pathlib.Path(__file__).resolve().parent.parent / "data/cards").glob("*.json"): ours |= json.loads(f.read_text(encoding="utf-8"))["cards"]
        # what is made by hand goes first; after mapping a card: tools/library.py --forge DIR
        self.assertFalse([n for n in ours if n in blanks["cards"] or n in works["cards"] and works["cards"][n][6] != 0])


if __name__ == "__main__":
    unittest.main()
