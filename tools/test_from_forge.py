#!/usr/bin/env python3
"""Tests of tools/from_forge.py on small scripts written for this: python3 tools/test_from_forge.py (no checkout of Forge needed)."""
import json, pathlib, sys, tempfile, unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from from_forge import Forge, Refuse, deck_list

SCRIPTS = {
    "Test Bear": "ManaCost:1 G\nTypes:Creature Bear\nPT:2/2\nK:Trample\nOracle:Trample",
    "Test Dual": "ManaCost:no cost\nTypes:Land Plains Island\nR:Event$ Moved | ValidCard$ Card.Self | Destination$ Battlefield | ReplaceWith$ T1 | ReplacementResult$ Updated\n"
                 "SVar:T1:DB$ Tap | ETB$ True | Defined$ Self\nOracle:({T}: Add {W} or {U}.)\\nThis land enters tapped.",
    "Test Check Land": "ManaCost:no cost\nTypes:Land\nR:Event$ Moved | ValidCard$ Card.Self | Destination$ Battlefield | ReplaceWith$ T1\n"
                       "SVar:T1:DB$ Tap | ETB$ True | Defined$ Self | ConditionPresent$ Land.YouCtrl | ConditionCompare$ LE1\nA:AB$ Mana | Cost$ T | Produced$ G\n"
                       "Oracle:This land enters tapped unless you control two or more other lands.\\n{T}: Add {G}.",
    "Test Bolt": "ManaCost:R\nTypes:Instant\nA:SP$ DealDamage | ValidTgts$ Any | NumDmg$ 3\nOracle:3 damage to any target.",
    "Test Path": "ManaCost:W\nTypes:Instant\nA:SP$ ChangeZone | ValidTgts$ Creature | Origin$ Battlefield | Destination$ Exile | SubAbility$ S\n"
                 "SVar:S:DB$ ChangeZone | Optional$ True | Origin$ Library | Destination$ Battlefield | DefinedPlayer$ TargetedController | ChangeType$ Land.Basic | ChangeNum$ 1 | Tapped$ True\n"
                 "Oracle:Exile target creature. Its controller may search ...",
    "Test Lord": "ManaCost:2 R\nTypes:Creature Goblin\nPT:2/2\nS:Mode$ Continuous | Affected$ Creature.Goblin+Other+YouCtrl | AddPower$ 1 | AddToughness$ 1 | AddKeyword$ Haste\nOracle:Other Goblins you control get +1/+1 and have haste.",
    "Test Sword": "ManaCost:2\nTypes:Artifact Equipment\nK:Equip:3\nS:Mode$ Continuous | Affected$ Creature.EquippedBy | AddPower$ 2\nOracle:Equipped creature gets +2/+0.\\nEquip {3}",
    "Test Dies": "ManaCost:1 B\nTypes:Creature Rat\nPT:1/1\nT:Mode$ ChangesZone | Origin$ Battlefield | Destination$ Graveyard | ValidCard$ Card.Self | Execute$ D\nSVar:D:DB$ Draw | NumCards$ 1\nOracle:When this creature dies, draw a card.",
    "Test Kicker": "ManaCost:1 U\nTypes:Sorcery\nK:Kicker:2\nA:SP$ Draw | NumCards$ 1 | SubAbility$ S\nSVar:S:DB$ GainLife | LifeAmount$ 4 | Condition$ Kicked\nOracle:Kicker {2}\\nDraw a card. If this spell was kicked, you gain 4 life.",
    # refused: a parameter, an effect, a keyword that nobody has told the converter about; counters of other permanents
    "Test Unknown Word": "ManaCost:R\nTypes:Instant\nA:SP$ DealDamage | ValidTgts$ Any | NumDmg$ 3 | OnlyOnTuesdays$ True\nOracle:3 damage to any target.",
    "Test Unknown Effect": "ManaCost:R\nTypes:Instant\nA:SP$ FlipTheTable | Defined$ You\nOracle:Flip the table.",
    "Test Unknown Keyword": "ManaCost:R\nTypes:Creature Goblin\nPT:1/1\nK:Tablewalk\nOracle:Tablewalk",
    "Test Later Part": "ManaCost:R\nTypes:Instant\nA:SP$ DealDamage | ValidTgts$ Any | NumDmg$ 3 | SubAbility$ S\nSVar:S:DB$ FlipTheTable\nOracle:3 damage. Flip the table.",
    "Test Far Counters": "ManaCost:G\nTypes:Enchantment\nA:AB$ Draw | Cost$ 1 SubCounter<1/P1P1/Creature.YouCtrl/creature> | NumCards$ 1\nOracle:{1}, Remove a +1/+1 counter from a creature you control: Draw a card.",
    "Test Lost Life": "ManaCost:B\nTypes:Sorcery\nA:SP$ LoseLife | Defined$ Player | LifeAmount$ 2 | SubAbility$ S\nSVar:S:DB$ GainLife | LifeAmount$ AFLifeLost\nSVar:AFLifeLost:Number$0\nOracle:Each player loses 2 life. You gain that much.",
    # the script forgets the {T} that the card's text has
    "Test Misprint": "ManaCost:2\nTypes:Artifact\nA:AB$ Draw | Cost$ 2 Sac<1/CARDNAME> | NumCards$ 1\nOracle:{2}, {T}, Sacrifice this artifact: Draw a card.",
}


class Convert(unittest.TestCase):
    @classmethod
    def setUpClass(cls):
        cls.dir = tempfile.TemporaryDirectory()
        root = pathlib.Path(cls.dir.name)
        for n, s in SCRIPTS.items():
            p = root / "forge-gui/res/cardsfolder/t" / (Forge.slug(n) + ".txt")
            p.parent.mkdir(parents=True, exist_ok=True)
            p.write_text(f"Name:{n}\n{s}\n", encoding="utf-8")
        types = root / "forge-gui/res/lists/TypeLists.txt"
        types.parent.mkdir(parents=True)
        types.write_text("[BasicTypes]\nPlains\nIsland\n[CreatureTypes]\nBear:Bears\nGoblin:Goblins\nRat:Rats\n[ArtifactTypes]\nEquipment\n", encoding="utf-8")
        cls.forge = Forge(root)

    @classmethod
    def tearDownClass(cls): cls.dir.cleanup()

    def entry(self, n): return self.forge.convert(n)[0]
    def refused(self, n, why):
        with self.assertRaises(Refuse) as r: self.forge.convert(n)
        self.assertIn(why, str(r.exception))

    def test_keywords_come_from_the_text(self): self.assertEqual(self.entry("Test Bear"), {})
    def test_basic_land_types_make_mana(self): self.assertEqual(self.entry("Test Dual"), {"tapped": True, "mana": [{"n": 1, "c": "WU"}]})
    def test_a_land_does_not_count_itself(self): self.assertEqual(self.entry("Test Check Land")["tapped_unless"], "#land you other >= 2")
    def test_damage(self): self.assertEqual(self.entry("Test Bolt")["spell"], [{"do": "damage", "n": 3, "to": "any_target"}])
    def test_their_search(self):
        e = self.entry("Test Path")
        self.assertEqual(e["spell"][0], {"do": "remove", "how": "exile", "to": "creature"})
        self.assertEqual(e["spell"][1], {"do": "as", "who": "its_controller", "fx": [{"do": "search", "f": "land basic", "to": "battlefield", "tapped": True}]})
        self.assertEqual(e["needs"], "#creature >= 1")
    def test_lord(self): self.assertEqual(self.entry("Test Lord")["stat"], [{"f": "creature Goblin other you", "p": 1, "t": 1, "kw": "haste"}])
    def test_equipment(self): self.assertEqual(self.entry("Test Sword")["equip"], {"cost": "{3}", "p": 2})
    def test_dies(self): self.assertEqual(self.entry("Test Dies")["trig"], [{"on": "die_self", "do": [{"do": "draw"}]}])
    def test_kicker(self):
        self.assertEqual(self.entry("Test Kicker"), {"kicker": "{2}", "spell": [{"do": "draw"}, {"do": "if", "c": "x >= 1", "then": [{"do": "life", "n": 4}]}]})
    def test_nothing_is_guessed(self):
        self.refused("Test Unknown Word", "OnlyOnTuesdays")
        self.refused("Test Unknown Effect", "FlipTheTable")
        self.refused("Test Unknown Keyword", "Tablewalk")
        self.refused("Test Later Part", "FlipTheTable")
        self.refused("Test Far Counters", "cost")
        self.refused("Test Lost Life", "number")
        self.refused("Test Not There", "no script")
    def test_script_against_text(self): self.refused("Test Misprint", "script and text differ")
    def test_facts(self): self.assertEqual(self.forge.convert("Test Bear")[1], {"cost": "{1}{G}", "type": "Creature — Bear", "power": "2", "toughness": "2", "text": "Trample"})
    def test_deck_list(self): self.assertEqual(deck_list("Deck\n1 Sol Ring\n2x Test Bear (ABC) 12\nSideboard\n1 Test Bolt"), {"Sol Ring": 1, "Test Bear": 2})


if __name__ == "__main__": unittest.main()
