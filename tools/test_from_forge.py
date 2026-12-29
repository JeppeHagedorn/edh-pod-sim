#!/usr/bin/env python3
"""Tests of tools/from_forge.py on small scripts written for this: python3 tools/test_from_forge.py (no checkout of Forge needed)."""
import json, pathlib, sys, tempfile, unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))
from from_forge import Forge, Refuse, deck_list

SCRIPTS = {
    "Test Bear": "ManaCost:1 G\nTypes:Creature Bear\nPT:2/2\nK:Trample\nOracle:Trample",
    "Test Dual": "ManaCost:no cost\nTypes:Land Plains Island\nR:Event$ Moved | ValidCard$ Card.Self | Destination$ Battlefield | ReplaceWith$ T1 | ReplacementResult$ Updated\n"
                 "SVar:T1:DB$ Tap | ETB$ True | Defined$ Self\nOracle:({T}: Add {W} or {U}.)\\nThis land enters tapped.",
    "Test Bosk": "ManaCost:no cost\nTypes:Land Forest\nA:AB$ Mana | Cost$ T | Produced$ Combo W B | SubAbility$ S\nSVar:S:DB$ DealDamage | NumDmg$ 1 | Defined$ You\nOracle:({T}: Add {G}.)\\n{T}: Add {W} or {B}. This land deals 1 damage to you.",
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
    # cards played from the library and the graveyard
    "Test Trail": "ManaCost:3\nTypes:Artifact\nS:Mode$ Continuous | Affected$ Land.YouOwn | MayPlay$ True | AffectedZone$ Graveyard\nOracle:You may play lands from your graveyard.",
    "Test Seer": "ManaCost:2 G\nTypes:Creature Elf\nPT:2/2\nS:Mode$ Continuous | Affected$ Card.TopLibrary+YouCtrl | AffectedZone$ Library | MayLookAt$ You\n"
                 "S:Mode$ Continuous | Affected$ Card.TopLibrary+YouCtrl,Creature.TopLibrary+nonLand+YouCtrl | AffectedZone$ Library | MayPlay$ True\n"
                 "S:Mode$ Continuous | Affected$ Creature.nonLand+YouCtrl | Condition$ PlayerTurn | MayPlay$ True | MayPlayLimit$ 1 | EffectZone$ Battlefield | AffectedZone$ Graveyard\n"
                 "Oracle:You may look at the top card of your library any time.\\nYou may play lands and cast spells from the top of your library.\\nOnce during each of your turns, you may cast a creature spell from your graveyard.",
    "Test Onlooker": "ManaCost:2 G\nTypes:Creature Elf\nPT:2/2\nS:Mode$ Continuous | Affected$ Card.TopLibrary+YouCtrl | AffectedZone$ Library | MayLookAt$ You\nOracle:You may look at the top card of your library any time.",
    "Test Forester": "ManaCost:2 G\nTypes:Creature Elf\nPT:2/2\nS:Mode$ Continuous | Affected$ Forest.YouOwn | MayPlay$ True | AffectedZone$ Graveyard\nOracle:You may play Forests from your graveyard.",
    "Test Digger": "ManaCost:1 B\nTypes:Creature Rat\nPT:1/1\nK:Dredge:3\nOracle:Dredge 3",
    "Test Chant": "ManaCost:1 G\nTypes:Sorcery\nK:Harmonize:X G G\nA:SP$ Draw | NumCards$ 1\nOracle:Draw a card.\\nHarmonize {X}{G}{G}",
    # wrong once: what two people who checked the converter found, and what was found while repairing it
    "Test Twice Paid": "ManaCost:1 B\nTypes:Creature Rat\nPT:1/1\nA:AB$ Draw | Cost$ Sac<1/Artifact> Sac<1/Creature> | NumCards$ 1\nOracle:Sacrifice an artifact and a creature: Draw a card.",
    "Test Rile": "ManaCost:R\nTypes:Sorcery\nA:SP$ DealDamage | ValidTgts$ Creature.YouCtrl | NumDmg$ 1\nOracle:1 damage to target creature you control.",
    "Test Saga": "ManaCost:1 G\nTypes:Enchantment Saga\nK:Chapter:2:A1,A2\nSVar:A1:DB$ Draw | NumCards$ 1\nSVar:A2:DB$ GainLife | LifeAmount$ 2\nOracle:I — Draw a card.\\nII — You gain 2 life.",
    "Test This Or Another": "ManaCost:1 B\nTypes:Creature Rat\nPT:1/1\nT:Mode$ ChangesZone | Origin$ Battlefield | Destination$ Graveyard | ValidCard$ Card.Self,Creature.YouCtrl | TriggerZones$ Battlefield | Execute$ D\n"
                            "SVar:D:DB$ Draw | NumCards$ 1\nOracle:Whenever this creature or another creature you control dies, draw a card.",
    "Test Look": "ManaCost:1 U\nTypes:Sorcery\nA:SP$ Dig | DigNum$ 3 | ChangeNum$ 1 | Optional$ True | ChangeValid$ Creature | DestinationZone$ Hand | DestinationZone2$ Library | LibraryPosition$ -1\n"
                 "Oracle:Look at the top three cards of your library. You may put a creature card from among them into your hand. Put the rest on the bottom.",
    "Test Another Back": "ManaCost:1 B\nTypes:Creature Rat\nPT:1/1\nT:Mode$ ChangesZone | Origin$ Battlefield | Destination$ Graveyard | ValidCard$ Card.Self | Execute$ D\n"
                         "SVar:D:DB$ ChangeZone | Origin$ Graveyard | Destination$ Hand | ValidTgts$ Creature.Other+YouOwn\nOracle:When this creature dies, return another target creature card from your graveyard to your hand.",
    "Test Fed By Its Cost": "ManaCost:1 B\nTypes:Creature Rat\nPT:1/1\nA:AB$ ChangeZone | Cost$ 1 Sac<1/Creature> | Origin$ Graveyard | Destination$ Hand | ValidTgts$ Creature.YouOwn\n"
                            "Oracle:{1}, Sacrifice a creature: Return target creature card from your graveyard to your hand.",
    "Test Fliers": "ManaCost:1 W\nTypes:Enchantment\nS:Mode$ Continuous | Affected$ Creature.withFlying+YouCtrl | AddPower$ 1\nOracle:Creatures you control with flying get +1/+0.",
    "Test Double": "ManaCost:3 U\nTypes:Creature Shapeshifter\nPT:0/0\nK:ETBReplacement:Copy:DBCopy:Optional\nSVar:DBCopy:DB$ Clone | Choices$ Creature.Other,Artifact.Other | AddTypes$ Artifact | AddKeywords$ Haste | NonLegendary$ True\nOracle:Enter as a copy.",
    "Test Mirror": "ManaCost:3 U\nTypes:Creature Shapeshifter\nPT:0/0\nK:ETBReplacement:Copy:DBCopy:Optional\nSVar:DBCopy:DB$ Clone | Choices$ Creature.Other | AddTriggers$ Trig\nOracle:Enter as a copy with a trigger.",
    "Test March": "ManaCost:1 W\nTypes:Enchantment\nS:Mode$ CanAttackDefender | ValidCard$ Creature.YouCtrl\nOracle:Creatures you control can attack as though they didn't have defender.",
    "Test Fury": "ManaCost:3 R\nTypes:Sorcery\nA:SP$ UntapAll | ValidCards$ Creature.YouCtrl | SubAbility$ DBAddCombat\nSVar:DBAddCombat:DB$ AddPhase | ExtraPhase$ Combat | FollowedBy$ Main2 | ConditionPhases$ Main1,Main2\nOracle:Untap your creatures, another combat.",
    "Test Moat": "ManaCost:3 W\nTypes:Enchantment\nS:Mode$ CantAttackUnless | ValidCard$ Creature | Target$ You | Cost$ X\nSVar:X:Count$Valid Enchantment.YouCtrl\nOracle:Creatures can't attack you unless their controller pays X.",
    "Test Fire Ninja": "ManaCost:2 R\nTypes:Creature Ninja\nPT:2/2\nK:Firebending:2\nK:Commander ninjutsu:U B\nK:Ward:Sac<1/Artifact.Legendary;Creature.Legendary/legendary artifact or legendary creature>\nOracle:Firebending 2, commander ninjutsu, ward.",
    "Test Fallout": "ManaCost:2 B\nTypes:Creature Mutant\nPT:2/2\nT:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ TrigRad\nSVar:TrigRad:DB$ Radiation | ValidTgts$ Player | Num$ 2\nT:Mode$ MilledAll | ValidPlayer$ Player | ValidCard$ Card.nonLand | TriggerZones$ Battlefield | Execute$ TrigDraw\nSVar:TrigDraw:DB$ Draw\nOracle:Rad counters.",
    "Test Pricey Ward": "ManaCost:2 B\nTypes:Creature Mutant\nPT:2/2\nK:Ward:Sac<2/Permanent>\nOracle:Ward: sacrifice two permanents.",
    "Test Walls": "ManaCost:1 W\nTypes:Enchantment\nS:Mode$ Continuous | Affected$ Creature.withDefender+YouCtrl | AddToughness$ 1\nOracle:Creatures you control with defender get +0/+1.",
    "Test Stun": "ManaCost:1 U\nTypes:Sorcery\nA:SP$ PutCounter | ValidTgts$ Creature | CounterType$ STUN | CounterNum$ 1\nOracle:Put a stun counter on target creature.",
    "Test Chains": "ManaCost:1 W\nTypes:Enchantment Aura\nK:Enchant:Creature\nS:Mode$ CantAttack,CantBlock | ValidCard$ Creature.EnchantedBy\nOracle:Enchant creature\\nEnchanted creature can't attack or block.",
    "Test Bane": "ManaCost:1 B\nTypes:Enchantment Aura\nK:Enchant:Creature\nS:Mode$ Continuous | Affected$ Creature.EnchantedBy | AddTrigger$ U\nSVar:U:Mode$ Phase | Phase$ Upkeep | ValidPlayer$ You | TriggerZones$ Battlefield | Execute$ L\n"
                 "SVar:L:DB$ LoseLife | Defined$ You | LifeAmount$ 2\nOracle:Enchant creature\\nEnchanted creature has \"At the beginning of your upkeep, you lose 2 life.\"",
    "Test Growth": "ManaCost:G\nTypes:Enchantment Aura\nK:Enchant:Land\nS:Mode$ Continuous | AffectedDefined$ Enchanted | AddAbility$ M\nSVar:M:AB$ Mana | Cost$ T | Produced$ Any\nOracle:Enchant land\\nEnchanted land has \"{T}: Add one mana of any color.\"",
    "Test Any Graveyard": "ManaCost:3 B\nTypes:Sorcery\nA:SP$ ChangeZone | Origin$ Graveyard | Destination$ Battlefield | ChangeType$ Creature | ChangeNum$ 1 | Mandatory$ True | GainControl$ True | Hidden$ True\n"
                          "Oracle:Put a creature card from a graveyard onto the battlefield under your control.",
    "Test Twice As Big": "ManaCost:1 G\nTypes:Creature Bear\nPT:2/2\nT:Mode$ Attacks | ValidCard$ Card.Self | Execute$ D\nSVar:D:DB$ Pump | Defined$ Self | NumAtt$ Double | NumDef$ Double\n"
                         "Oracle:Whenever this creature attacks, double its power and toughness until end of turn.",
    "Test Beatdown": "ManaCost:R G\nTypes:Sorcery\nA:SP$ PutCounter | ValidTgts$ Creature.YouCtrl | Condition$ Delirium | CounterType$ P1P1 | CounterNum$ 2 | SubAbility$ S\n"
                     "SVar:S:DB$ Pump | Defined$ Targeted | KW$ Haste\nOracle:Choose target creature you control. If there are ..., put two +1/+1 counters on it. It gains haste until end of turn.",
    "Test Whip": "ManaCost:2 B\nTypes:Creature Goblin\nPT:2/2\nS:Mode$ Continuous | Affected$ Goblin | AddAbility$ D\nSVar:D:AB$ Draw | Cost$ 2 | NumCards$ 1 | SpellDescription$ Draw a card. Activate only as a sorcery.\n"
                   "Oracle:All Goblins have \"{2}: Draw a card. Activate only as a sorcery.\"",
    "Test Noble Sword": "ManaCost:2\nTypes:Artifact Equipment\nK:Equip:2:Creature.YouCtrl+Legendary:legendary creature\nS:Mode$ Continuous | Affected$ Creature.EquippedBy | AddPower$ 2\nOracle:Equipped creature gets +2/+0.\\nEquip legendary creature {2}",
    # other costs, bans on casting, added land types (tools/forge_staples.py)
    "Test Free Bolt": "ManaCost:2 R\nTypes:Instant\nS:Mode$ AlternativeCost | ValidSA$ Spell.Self | EffectZone$ All | Cost$ PayLife<1> ExileFromHand<1/Card.Red+Other> | Condition$ NotPlayerTurn\n"
                      "A:SP$ DealDamage | ValidTgts$ Any | NumDmg$ 3\nOracle:If it's not your turn, you may pay 1 life and exile a red card from your hand rather than pay this spell's mana cost.\\n3 damage to any target.",
    "Test Free Rider": "ManaCost:2 R\nTypes:Instant\nK:Kicker:2\nS:Mode$ AlternativeCost | ValidSA$ Spell.Self | EffectZone$ All | Cost$ 0 | IsPresent$ Card.IsCommander+YouCtrl\nA:SP$ DealDamage | ValidTgts$ Any | NumDmg$ 3\n"
                       "Oracle:Kicker {2}\\nIf you control a commander, you may cast this spell without paying its mana cost.\\n3 damage to any target.",
    "Test Hush": "ManaCost:1 W\nTypes:Enchantment\nS:Mode$ CantBeCast | ValidCard$ Card.nonCreature | Condition$ PlayerTurn | Caster$ Opponent\nOracle:Your opponents can't cast noncreature spells during your turn.",
    "Test Limit": "ManaCost:1 W\nTypes:Enchantment\nS:Mode$ CantBeCast | ValidCard$ Card | Caster$ Opponent | NumLimitEachTurn$ 1\nOracle:Each opponent can't cast more than one spell each turn.",
    "Test Echo": "ManaCost:2 B\nTypes:Enchantment\nS:Mode$ Panharmonicon | ValidMode$ ChangesZone,ChangesZoneAll | ValidCard$ Permanent.YouCtrl | ValidCause$ Creature | Origin$ Battlefield | Destination$ Graveyard | Description$ ...\nS:Mode$ Panharmonicon | ValidCard$ Bear.Other+YouCtrl | Description$ ...\nOracle:?",
    "Test Echo Of Damage": "ManaCost:2 B\nTypes:Enchantment\nS:Mode$ Panharmonicon | ValidMode$ DamageDone | ValidCard$ Permanent.YouCtrl | ValidTarget$ Creature.YouCtrl | Description$ ...\nOracle:?",
    "Test Ledger": "ManaCost:2 B\nTypes:Enchantment\nT:Mode$ LifeLost | ValidPlayer$ You | FirstTime$ True | TriggerZones$ Battlefield | Execute$ D | TriggerDescription$ ...\nSVar:D:DB$ Draw | NumCards$ X\nSVar:X:TriggerCount$LifeAmount\nR:Event$ GainLife | ActiveZones$ Battlefield | ValidPlayer$ You | ReplaceWith$ G | Description$ ...\nSVar:G:DB$ ReplaceEffect | VarName$ LifeGained | VarValue$ Y\nSVar:Y:ReplaceCount$LifeGained/Twice\nOracle:?",
    "Test Mire": "ManaCost:2 B\nTypes:Enchantment\nS:Mode$ Continuous | Affected$ Land | AddType$ Swamp\nOracle:Each land is a Swamp in addition to its other land types.",
    # refused: a parameter, an effect, a keyword that nobody has told the converter about; counters of other permanents
    "Test Unknown Word": "ManaCost:R\nTypes:Instant\nA:SP$ DealDamage | ValidTgts$ Any | NumDmg$ 3 | OnlyOnTuesdays$ True\nOracle:3 damage to any target.",
    "Test Unknown Effect": "ManaCost:R\nTypes:Instant\nA:SP$ FlipTheTable | Defined$ You\nOracle:Flip the table.",
    "Test Unknown Keyword": "ManaCost:R\nTypes:Creature Goblin\nPT:1/1\nK:Tablewalk\nOracle:Tablewalk",
    "Test Later Part": "ManaCost:R\nTypes:Instant\nA:SP$ DealDamage | ValidTgts$ Any | NumDmg$ 3 | SubAbility$ S\nSVar:S:DB$ FlipTheTable\nOracle:3 damage. Flip the table.",
    "Test Far Counters": "ManaCost:G\nTypes:Enchantment\nA:AB$ Draw | Cost$ 1 SubCounter<1/P1P1/Creature.YouCtrl/creature> | NumCards$ 1\nOracle:{1}, Remove a +1/+1 counter from a creature you control: Draw a card.",
    "Test Lost Life": "ManaCost:B\nTypes:Sorcery\nA:SP$ LoseLife | Defined$ Player | LifeAmount$ 2 | SubAbility$ S\nSVar:S:DB$ GainLife | LifeAmount$ AFLifeLost\nSVar:AFLifeLost:Number$0\nOracle:Each player loses 2 life. You gain that much.",
    "Test Evoke": "ManaCost:4 U\nTypes:Creature Bear\nPT:2/2\nK:Evoke:U\nT:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ D\nSVar:D:DB$ Draw | Defined$ You\nOracle:When this creature enters, draw a card.\\nEvoke {U}",
    "Test Eminence": "ManaCost:B\nTypes:Legendary Creature Bear\nPT:2/2\nT:Mode$ SpellCast | ValidCard$ Card.Bear+Other | ValidActivatingPlayer$ You | TriggerZones$ Command | PresentZone$ Command | IsPresent$ Card.StrictlySelf | Execute$ D\n"
                     "T:Mode$ SpellCast | ValidCard$ Card.Bear+Other | ValidActivatingPlayer$ You | TriggerZones$ Battlefield | PresentZone$ Battlefield | IsPresent$ Card.StrictlySelf | Execute$ D\nSVar:D:DB$ Draw | Defined$ You\nOracle:Eminence",
    "Test Granite": "ManaCost:X B\nTypes:Sorcery\nA:SP$ DestroyAll | ValidCards$ Permanent.nonLand+cmcLEX\nSVar:X:Count$xPaid\nOracle:Destroy each nonland permanent with mana value X or less.",
    "Test Static X": "ManaCost:X B\nTypes:Creature Bear\nPT:2/2\nS:Mode$ Continuous | Affected$ Creature.YouCtrl+cmcLEX | AddKeyword$ Haste\nSVar:X:Count$xPaid\nOracle:?",
    "Test If You Do": "ManaCost:no cost\nTypes:Land\nT:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ A\nSVar:A:DB$ Sacrifice | RememberSacrificed$ True | SubAbility$ B\n"
                      "SVar:B:DB$ ImmediateTrigger | ConditionDefined$ Remembered | ConditionPresent$ Card | Execute$ C | SubAbility$ D\nSVar:C:DB$ GainLife | Defined$ You | LifeAmount$ 1\nSVar:D:DB$ Cleanup | ClearRemembered$ True\nA:AB$ Mana | Cost$ T | Produced$ C\nOracle:When this land enters, sacrifice it. When you do, you gain 1 life.\\n{T}: Add {C}.",
    "Test Front": "ManaCost:1 G\nTypes:Creature Bear\nPT:2/2\nA:AB$ SetState | Cost$ 5 G | Defined$ Self | Mode$ Transform\nAlternateMode:DoubleFaced\nOracle:{5}{G}: Transform this creature.\n\nALTERNATE\n\nName:Test Back\nManaCost:no cost\nColors:green\nTypes:Creature Bear\nPT:4/4\nOracle:",
    "Test Grower": "ManaCost:1 G\nTypes:Creature Bear\nPT:2/2\nA:AB$ SetState | Cost$ 5 G | Defined$ Self | Mode$ Transform\nAlternateMode:DoubleFaced\nOracle:{5}{G}: Transform this creature.\n\nALTERNATE\n\nName:Test Grown\nManaCost:no cost\nColors:green\nTypes:Creature Bear\nPT:*/*\nS:Mode$ Continuous | CharacteristicDefining$ True | SetPower$ X | SetToughness$ X\nSVar:X:Count$Valid Creature.YouCtrl\nOracle:Power and toughness each equal to the number of creatures you control.",
    "Test Birds": "ManaCost:2 U\nTypes:Creature Bear\nPT:1/2\nA:AB$ Draw | Cost$ T tapXType<2/Bear>\nOracle:{T}, Tap two untapped Bears you control: Draw a card.",
    "Test Codex": "ManaCost:2\nTypes:Artifact\nT:Mode$ Phase | Phase$ Upkeep | ValidPlayer$ You | TriggerZones$ Battlefield | Execute$ P\nSVar:P:DB$ PutCounter | Defined$ Self | CounterType$ PAGE | CounterNum$ 1\nA:AB$ Draw | Cost$ 4 T Sac<1/CARDNAME> | NumCards$ X\nSVar:X:Count$CardCounters.PAGE\nOracle:At the beginning of your upkeep, put a page counter on this artifact.\\n{4}, {T}, Sacrifice this artifact: Draw a card for each page counter on this artifact.",
    "Test Altisaur": "ManaCost:4 W\nTypes:Creature Bear\nPT:3/4\nR:Event$ DamageDone | ActiveZones$ Battlefield | ValidTarget$ Creature.Other+YouCtrl | ReplaceWith$ M | PreventionEffect$ True\nSVar:M:DB$ ReplaceDamage | Amount$ X\nSVar:X:ReplaceCount$DamageAmount/Minus.1\nOracle:Prevent all but 1 of that damage.",
    "Test Snake": "ManaCost:1 G U\nTypes:Creature Bear\nPT:2/2\nT:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ C\nSVar:C:DB$ Counter | ValidTgts$ Card | TargetType$ Spell\nOracle:When this creature enters, counter target spell.",
    # found by a third reader: what a parameter says, dropped; a part that happens twice; a sacrifice paid from the graveyard; a bad Aura taken for a good one
    "Test Thrall": "ManaCost:4 B\nTypes:Creature Bear\nPT:4/4\nT:Mode$ ChangesZone | Origin$ Battlefield | Destination$ Graveyard | ValidCard$ Creature.OppCtrl | TriggerZones$ Battlefield | Execute$ D\n"
                   "SVar:D:DB$ ChangeZone | Defined$ TriggeredNewCardLKICopy | Origin$ Graveyard | Destination$ Battlefield | GainControl$ True | StaticEffect$ A\nSVar:A:Mode$ Continuous | Affected$ Card.IsRemembered | AddType$ Goblin\nOracle:It is a Goblin, too.",
    "Test Gilder": "ManaCost:4 B\nTypes:Creature Bear\nPT:4/4\nT:Mode$ ChangesZone | Origin$ Battlefield | Destination$ Graveyard | ValidCard$ Creature.OppCtrl | TriggerZones$ Battlefield | Execute$ D\n"
                   "SVar:D:DB$ ChangeZone | Defined$ TriggeredNewCardLKICopy | Origin$ Graveyard | Destination$ Battlefield | GainControl$ True | StaticEffect$ A\nSVar:A:Mode$ Continuous | Affected$ Card.IsRemembered | AddType$ Artifact | RemoveCardTypes$ True\nOracle:It is only an artifact.",
    "Test Dice": "ManaCost:4 R\nTypes:Creature Bear\nPT:4/4\nT:Mode$ Attacks | ValidCard$ Card.Self | Execute$ D\nSVar:D:DB$ RollDice | Sides$ 20 | ResultSVar$ Result | SubAbility$ E\nSVar:E:DB$ GainLife | LifeAmount$ Result\nOracle:Roll a d20. You gain that much life.",
    "Test King": "ManaCost:B R\nTypes:Creature Bear\nPT:2/2\nA:AB$ ChangeZone | Cost$ 1 B Sac<1/Creature> | Origin$ Graveyard | Destination$ Hand | ActivationZone$ Graveyard\nOracle:{1}{B}, Sacrifice a creature: Return this card from your graveyard to your hand.",
    "Test Rot": "ManaCost:2 B\nTypes:Enchantment Aura\nK:Enchant:Creature\nS:Mode$ Continuous | Affected$ Creature.EnchantedBy | AddPower$ -X | AddToughness$ -X\nSVar:X:Count$Valid Plains.YouCtrl\nOracle:Enchant creature\\nEnchanted creature gets -1/-1 for each Plains you control.",
    # (src/bloom.rs)
    "Test Class": "ManaCost:U\nTypes:Enchantment Class\nK:Class:2:2 U:AddTrigger$ L\nSVar:L:Mode$ ClassLevelGained | ClassLevel$ 2 | ValidCard$ Card.Self | TriggerZones$ Battlefield | Execute$ D\nSVar:D:DB$ Draw | NumCards$ 2\n"
                  "K:Class:3:4 U:AddStaticAbility$ S\nSVar:S:Mode$ Continuous | Affected$ Creature.YouCtrl | AddPower$ 1\nOracle:(Gain the next level.)\\n{2}{U}: Level 2\\nWhen this Class becomes level 2, draw two cards.\\n{4}{U}: Level 3\\nCreatures you control get +1/+0.",
    "Test Walker": "ManaCost:4 W\nTypes:Legendary Planeswalker Bear\nLoyalty:4\nA:AB$ Effect | Cost$ SubCounter<7/LOYALTY> | Name$ Emblem | StaticAbilities$ S | Planeswalker$ True | Duration$ Permanent\n"
                   "SVar:S:Mode$ Continuous | EffectZone$ Command | Affected$ Creature.YouCtrl | AddPower$ 2 | AddToughness$ 2 | AddKeyword$ Flying\nOracle:−7: You get an emblem.",
    "Test Gift": "ManaCost:1 G\nTypes:Sorcery\nK:Gift\nSVar:GiftAbility:DB$ Draw | Defined$ Promised | GiftDescription$ a card\nA:SP$ GainLife | LifeAmount$ 4\nOracle:Gift a card\\nYou gain 4 life.",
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
        self.refused("Test Lost Life", "number")
        self.refused("Test Not There", "no script")
    def test_sagas_begin_at_the_first_chapter(self): self.assertEqual(self.entry("Test Saga"), {"chapters": [[{"do": "draw"}], [{"do": "life", "n": 2}]], "in_order": True})
    def test_this_or_another_counts_once(self):
        t = self.entry("Test This Or Another")["trig"]
        self.assertEqual([(x["on"], "other" in x.get("f", "").split()) for x in t], [("die_self", False), ("die", True)])
    def test_the_look_itself_is_not_optional(self): self.assertEqual([x["do"] for x in self.entry("Test Look")["spell"]], ["dig"])
    def test_another_card_is_never_itself(self): self.assertEqual(self.entry("Test Another Back")["trig"][0]["do"][0]["do"], "regrow")
    def test_whom_an_aura_is_for(self):
        self.assertTrue(self.entry("Test Chains")["equip"]["harm"])
        self.assertNotIn("creature", self.entry("Test Growth")["lend_any"])
    def test_shapes_that_were_wrong_are_refused(self):
        for n, why in (("Test Twice Paid", "cost"), ("Test Rile", "damage to a creature of its own"), ("Test Fed By Its Cost", "a target that the cost supplies"), ("Test Fliers", "keyword or size"),
                       ("Test Bane", "whose trigger"), ("Test Twice As Big", "number")):
            with self.subTest(n): self.refused(n, why)
    # ---- building blocks (tools/forge_blocks.py)
    def test_a_counter_of_any_creature_as_a_cost(self): self.assertEqual(self.entry("Test Far Counters")["act"], [{"plus_f": "creature you", "cost": "{1}", "do": [{"do": "draw"}]}])
    def test_any_graveyard(self): self.assertEqual(self.entry("Test Any Graveyard")["spell"], [{"do": "revive", "f": "creature", "whose": "players", "may": True}])
    def test_stun(self): self.assertEqual(self.entry("Test Stun")["spell"], [{"do": "stun_target", "f": "creature"}])
    def test_evoke_and_echo(self):
        self.assertEqual(self.entry("Test Evoke"), {"trig": [{"on": "enter_self", "if": "x >= 1", "do": [{"do": "remove", "how": "sacrifice", "to": "self"}]}, {"on": "enter_self", "do": [{"do": "draw"}]}], "other": {"name": "evoke", "cost": "{U}"}})
    def test_eminence(self): self.assertEqual([(t["on"], t.get("zone")) for t in self.entry("Test Eminence")["trig"]], [("cast", "command"), ("cast", None)])
    def test_x_in_a_filter(self): self.assertEqual(self.entry("Test Granite")["spell"], [{"do": "remove", "how": "destroy", "to": "each nonland mv<={x}"}])
    def test_x_is_unknown_outside_effects(self): self.refused("Test Static X", "number that varies")
    def test_if_you_do(self):
        self.assertEqual(self.entry("Test If You Do")["trig"][0]["do"], [{"do": "watch", "fx": [{"do": "remove", "how": "sacrifice", "to": "self"}]}, {"do": "if", "c": "did", "then": [{"do": "life", "n": 1}]}])
    def test_other_face(self):
        e = self.entry("Test Front")
        self.assertEqual(e["act"][0]["do"], [{"do": "turn_into", "name": "Test Back"}])
        self.assertEqual(self.forge.new["Test Back"], {"type": "Creature — Bear", "pt": [4, 4], "cost": "{2}", "colors": "G"})
    def test_other_face_of_a_size_that_varies(self): self.refused("Test Grower", "double-faced card")
    def test_tapping_others_with_itself_tapped(self): self.assertEqual(self.entry("Test Birds")["act"][0]["tap_f"], {"f": "Bear other", "n": 2})
    def test_counters_of_what_is_gone(self): self.assertEqual(self.entry("Test Codex")["act"][0]["do"], [{"do": "draw", "n": "src.charge"}])
    def test_prevented_damage(self): self.assertEqual(self.entry("Test Altisaur")["damage"], [{"most": 1, "to": "creature other you"}])
    def test_counterspell_on_a_creature(self): self.refused("Test Snake", "counter from a trigger")
    def test_what_returns_is_something_else(self):
        self.assertEqual(self.entry("Test Thrall")["trig"][0]["do"], [{"do": "return_dead", "mine": True}, {"do": "shape", "to": "it", "sub": "Goblin", "lasting": True}])
        self.refused("Test Gilder", "StaticEffect")
    def test_the_result_of_a_die_counts_once(self): self.assertEqual(self.entry("Test Dice")["trig"][0]["do"], [{"do": "roll", "sides": 20, "of": [[1, [{"do": "life", "n": "amount"}]]]}])
    def test_a_card_in_the_graveyard_is_no_sacrifice(self): self.assertEqual([("sac" in a, "sac_f" in a) for a in self.entry("Test King")["act"]], [(False, True)])
    def test_an_aura_that_shrinks(self): self.assertTrue(self.entry("Test Rot")["equip"]["harm"])
    def test_a_class(self):
        e = self.entry("Test Class")
        self.assertEqual([(a["cost"], a["if"], len(a["do"])) for a in e["act"]], [("{2}{U}", "level <= 1", 2), ("{4}{U}", "level >= 2 and level <= 2", 1)])
        self.assertEqual(e["stat"], [{"f": "creature you", "if": "level >= 3", "p": 1}])
    def test_an_emblem(self):
        self.assertEqual(self.entry("Test Walker")["act"][0]["do"], [{"do": "emblem", "name": "Emblem of Test Walker"}])
        self.assertEqual(self.forge.new["Emblem of Test Walker"]["stat"], [{"f": "creature you", "p": 2, "t": 2, "kw": "flying"}])
    def test_a_gift(self): self.assertEqual(self.entry("Test Gift"), {"kicker": "{0}", "spell": [{"do": "if", "c": "x >= 1", "then": [{"do": "give", "fx": [{"do": "draw", "who": "that_player"}]}]}, {"do": "life", "n": 4}]})
    def test_what_it_is_worth(self):
        self.assertGreater(self.entry("Test Growth").get("value", 0) + 1, 0)
        self.assertNotIn("value", self.entry("Test Bolt"))
        self.assertNotIn("value", self.entry("Test Bear"))
    def test_a_condition_is_for_its_own_part(self):
        self.assertEqual(self.entry("Test Beatdown")["spell"][0]["fx"], [{"do": "if", "c": "delirium", "then": [{"do": "counters", "n": 2, "to": "it"}]}, {"do": "pump", "kw": "haste", "to": "it"}])
    def test_a_sorcery_in_words_only(self): self.assertTrue(self.entry("Test Whip")["lend"][0]["act"][0]["sorcery"])
    def test_equip_for_legendary_creatures_only(self): self.assertEqual(self.entry("Test Noble Sword")["equip"], {"cost": "", "legend": "{2}", "nobles": True, "p": 2})
    def test_script_against_text(self): self.refused("Test Misprint", "script and text differ")
    def test_the_mana_of_a_basic_land_type_beside_other_mana(self): self.assertEqual(self.entry("Test Bosk")["mana"], [{"n": 1, "c": "G"}, {"n": 1, "c": "WB", "life": 1}])
    def test_another_cost(self):
        self.assertEqual(self.entry("Test Free Bolt")["other"], {"name": "for 1 life and a red card from hand", "if": "not your_turn", "life": 1, "exile": {"f": "red", "n": 1}, "cost": ""})
        self.refused("Test Free Rider", "static AlternativeCost")
    def test_bans(self):
        self.assertEqual(self.entry("Test Hush")["bans"], [{"mine": True, "f": "noncreature"}])
        self.refused("Test Limit", "static CantBeCast")
    def test_added_land_types(self): self.assertEqual(self.entry("Test Mire")["stat"], [{"f": "land", "sub": "Swamp"}])
    def test_triggers_once_more(self):
        self.assertEqual(self.entry("Test Echo")["twice"], [{"on": "die"}, {"f": "Bear other you"}])
        self.refused("Test Echo Of Damage", "static Panharmonicon")
    def test_life_lost_and_gained(self):
        e = self.entry("Test Ledger")
        self.assertEqual((e["trig"], e["gain_times"]), ([{"on": "lost_life", "if": "that_is_you and first_loss", "do": [{"do": "draw", "n": "amount"}]}], 2))
    def test_cards_from_elsewhere(self):
        self.assertEqual(self.entry("Test Trail")["permits"], [{"lands": True}])
        self.assertEqual(self.entry("Test Seer")["permits"], [{"top": True, "lands": True, "f": "nonland | creature nonland"}, {"f": "creature nonland", "mine": True, "once": True}])
        self.refused("Test Onlooker", "static Continuous")
        self.refused("Test Forester", "static Continuous")
        self.assertEqual((self.entry("Test Digger")["dredge"], self.entry("Test Chant")["harmonize"]), (3, "{X}{G}{G}"))
    def test_copies_combats_and_walls(self):
        e = self.entry("Test Double")
        self.assertEqual((e["clone"], e["besides"]), ("creature | artifact", {"types": "artifact", "kw": "haste", "common": True}))
        self.refused("Test Mirror", "Clone")
        self.assertEqual((self.entry("Test Walls")["stat"], self.entry("Test March")["walls_walk"]), ([{"f": "creature defender you", "t": 1}], "creature you"))
        self.assertEqual(self.entry("Test Fury")["spell"], [{"do": "untap", "to": "each creature you"}, {"do": "more_combats", "main": True}])
        self.assertEqual(self.entry("Test Moat")["attack_tax_by"], "#enchantment you")
    def test_what_the_commanders_brought(self):
        e = self.entry("Test Fire Ninja")
        self.assertEqual((e["trig"], e["sneak"], e["ninjutsu"], e["home_ninja"], e["ward_sac"]), ([{"on": "attack_self", "do": [{"do": "fire", "n": 2}]}], "{U}{B}", True, True, "artifact legendary | creature legendary"))
        self.assertEqual(self.entry("Test Fallout")["trig"], [{"on": "enter_self", "do": [{"do": "target_player", "fx": [{"do": "rad", "n": 2, "who": "that_player"}]}]}, {"on": "milled", "do": [{"do": "draw"}]}])
        self.refused("Test Pricey Ward", "keyword Ward")
    def test_facts(self): self.assertEqual(self.forge.convert("Test Bear")[1], {"cost": "{1}{G}", "type": "Creature — Bear", "power": "2", "toughness": "2", "text": "Trample"})
    def test_deck_list(self): self.assertEqual(deck_list("Deck\n1 Sol Ring\n2x Test Bear (ABC) 12\nSideboard\n1 Test Bolt"), {"Sol Ring": 1, "Test Bear": 2})


if __name__ == "__main__": unittest.main()
