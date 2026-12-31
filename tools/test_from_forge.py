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
    "Test Your Turn": "ManaCost:1 U\nTypes:Instant\nS:Mode$ ReduceCost | ValidCard$ Card.Self | Type$ Spell | Amount$ 1 | PlayerTurn$ You | EffectZone$ All\nA:SP$ Tap | ValidTgts$ Creature\n"
                      "Oracle:This spell costs {1} less to cast during your turn.\\nTap target creature.",
    "Test Lord Of Others": "ManaCost:2 R\nTypes:Creature Goblin\nPT:2/2\nT:Mode$ ChangesZone | Origin$ Battlefield | Destination$ Graveyard | ValidCard$ Creature.Goblin+Other+YouCtrl | TriggerZones$ Battlefield | Execute$ D\n"
                           "SVar:D:DB$ GainLife | LifeAmount$ X\nSVar:X:Count$Valid Creature.YouCtrl/Twice\nOracle:Whenever another Goblin you control dies, you gain 2 life for each creature you control.",
    "Test Bolt": "ManaCost:R\nTypes:Instant\nA:SP$ DealDamage | ValidTgts$ Any | NumDmg$ 3\nOracle:3 damage to any target.",
    "Test Path": "ManaCost:W\nTypes:Instant\nA:SP$ ChangeZone | ValidTgts$ Creature | Origin$ Battlefield | Destination$ Exile | SubAbility$ S\n"
                 "SVar:S:DB$ ChangeZone | Optional$ True | Origin$ Library | Destination$ Battlefield | DefinedPlayer$ TargetedController | ChangeType$ Land.Basic | ChangeNum$ 1 | Tapped$ True\n"
                 "Oracle:Exile target creature. Its controller may search ...",
    "Test Lord": "ManaCost:2 R\nTypes:Creature Goblin\nPT:2/2\nS:Mode$ Continuous | Affected$ Creature.Goblin+Other+YouCtrl | AddPower$ 1 | AddToughness$ 1 | AddKeyword$ Haste\nOracle:Other Goblins you control get +1/+1 and have haste.",
    "Test Guard Sword": "ManaCost:3\nTypes:Artifact Equipment\nK:Equip:2\nS:Mode$ Continuous | Affected$ Creature.EquippedBy | AddPower$ 2 | AddToughness$ 2 | AddKeyword$ Trample & Protection from red & Protection from blue\nOracle:Equipped creature gets +2/+2 and has trample and protection from red and from blue.\\nEquip {2}",
    "Test Stage": "ManaCost:2 R\nTypes:Sorcery\nK:Spectacle:R\nA:SP$ Draw | NumCards$ 2\nOracle:Spectacle {R}\\nDraw two cards.",
    "Test Pair": "ManaCost:2 U\nTypes:Creature Spirit\nPT:2/2\nK:Soulbond\nS:Mode$ Continuous | Affected$ Creature.PairedWith,Creature.Self+Paired | AddKeyword$ Flying\nOracle:Soulbond\\nAs long as this creature is paired with another creature, both creatures have flying.",
    "Test Racer": "ManaCost:1 R\nTypes:Creature Goblin\nPT:2/1\nK:Start your engines\nK:Blitz:R\nS:Mode$ Continuous | AffectedDefined$ Self | Condition$ MaxSpeed | AddStaticAbility$ M\nSVar:M:Mode$ Continuous | Secondary$ True | AffectedDefined$ Self | AddPower$ 2\nOracle:Start your engines!\\nMax speed — This creature gets +2/+0.\\nBlitz {R}",
    "Test Overlord": "ManaCost:3 G G\nTypes:Enchantment Creature Avatar\nPT:6/6\nK:Impending:4:1 G\nOracle:Impending 4—{1}{G}",
    "Test Raver": "ManaCost:2 R\nTypes:Creature Goblin\nPT:2/1\nK:Madness:1 R\nOracle:Madness {1}{R}",
    "Test Raver X": "ManaCost:X R\nTypes:Creature Goblin\nPT:2/1\nK:Madness:X R\nOracle:Madness {X}{R}",
    "Test Swinger": "ManaCost:2 W\nTypes:Creature Spider\nPT:2/2\nK:Web-slinging:W\nOracle:Web-slinging {W}",
    "Test Lance": "ManaCost:2\nTypes:Artifact Equipment\nK:Equip:1:Goblin.YouCtrl:Goblin you control\nK:Equip:3\nS:Mode$ Continuous | Affected$ Creature.EquippedBy | AddPower$ 2\nOracle:Equipped creature gets +2/+0.\\nEquip Goblin {1}\\nEquip {3}",
    "Test Arbiter": "ManaCost:2 W U\nTypes:Creature Human\nPT:2/3\nS:Mode$ ReduceCost | ValidCard$ Card.White | Type$ Spell | Activator$ You | Amount$ 1\nS:Mode$ ReduceCost | ValidCard$ Card.Blue | Type$ Spell | Activator$ You | Amount$ 1\nOracle:White spells you cast cost {1} less to cast.\\nBlue spells you cast cost {1} less to cast.",
    "Test Sword": "ManaCost:2\nTypes:Artifact Equipment\nK:Equip:3\nS:Mode$ Continuous | Affected$ Creature.EquippedBy | AddPower$ 2\nOracle:Equipped creature gets +2/+0.\\nEquip {3}",
    "Test Dies": "ManaCost:1 B\nTypes:Creature Rat\nPT:1/1\nT:Mode$ ChangesZone | Origin$ Battlefield | Destination$ Graveyard | ValidCard$ Card.Self | Execute$ D\nSVar:D:DB$ Draw | NumCards$ 1\nOracle:When this creature dies, draw a card.",
    "Test Bender": "ManaCost:1 U\nTypes:Creature Human\nPT:2/2\nA:AB$ Draw | Cost$ Waterbend<3> T | NumCards$ 1\nOracle:Waterbend {3}, {T}: Draw a card.",
    "Test Bent Always": "ManaCost:U U\nTypes:Sorcery\nS:Mode$ RaiseCost | ValidCard$ Card.Self | Activator$ You | Type$ Spell | Cost$ Waterbend<5> | EffectZone$ All\nA:SP$ Draw | NumCards$ 2\nOracle:As an additional cost to cast this spell, waterbend {5}.\\nDraw two cards.",
    "Test Bent Perhaps": "ManaCost:U U\nTypes:Sorcery\nS:Mode$ OptionalCost | EffectZone$ All | ValidCard$ Card.Self | ValidSA$ Spell | Cost$ Waterbend<4>\nA:SP$ Draw | NumCards$ X\nSVar:X:Count$OptionalGenericCostPaid.3.1\nOracle:As an additional cost to cast this spell, you may waterbend {4}.\\nDraw a card. If this spell's additional cost was paid, draw three cards instead.",
    "Test Kicker": "ManaCost:1 U\nTypes:Sorcery\nK:Kicker:2\nA:SP$ Draw | NumCards$ 1 | SubAbility$ S\nSVar:S:DB$ GainLife | LifeAmount$ 4 | Condition$ Kicked\nOracle:Kicker {2}\\nDraw a card. If this spell was kicked, you gain 4 life.",
    # cards played from the library and the graveyard
    "Test Trail": "ManaCost:3\nTypes:Artifact\nS:Mode$ Continuous | Affected$ Land.YouOwn | MayPlay$ True | AffectedZone$ Graveyard\nOracle:You may play lands from your graveyard.",
    "Test Seer": "ManaCost:2 G\nTypes:Creature Elf\nPT:2/2\nS:Mode$ Continuous | Affected$ Card.TopLibrary+YouCtrl | AffectedZone$ Library | MayLookAt$ You\n"
                 "S:Mode$ Continuous | Affected$ Card.TopLibrary+YouCtrl,Creature.TopLibrary+nonLand+YouCtrl | AffectedZone$ Library | MayPlay$ True\n"
                 "S:Mode$ Continuous | Affected$ Creature.nonLand+YouCtrl | Condition$ PlayerTurn | MayPlay$ True | MayPlayLimit$ 1 | EffectZone$ Battlefield | AffectedZone$ Graveyard\n"
                 "Oracle:You may look at the top card of your library any time.\\nYou may play lands and cast spells from the top of your library.\\nOnce during each of your turns, you may cast a creature spell from your graveyard.",
    "Test Onlooker": "ManaCost:2 G\nTypes:Creature Elf\nPT:2/2\nS:Mode$ Continuous | Affected$ Card.TopLibrary+YouCtrl | AffectedZone$ Library | MayLookAt$ You\nOracle:You may look at the top card of your library any time.",
    "Test Forester": "ManaCost:2 G\nTypes:Creature Elf\nPT:2/2\nS:Mode$ Continuous | Affected$ Forest.YouOwn | MayPlay$ True | AffectedZone$ Graveyard\nOracle:You may play Forests from your graveyard.",
    "Test Nomad": "ManaCost:2 G\nTypes:Creature Elf\nPT:2/2\nS:Mode$ Continuous | Affected$ Desert.YouOwn | MayPlay$ True | AffectedZone$ Graveyard\nOracle:You may play Desert lands from your graveyard.",
    "Test Quaker": "ManaCost:2 G\nTypes:Creature Elf\nPT:2/2\nT:Mode$ AttackerBlocked | ValidCard$ Card.Self | Execute$ U | TriggerDescription$ x\nSVar:U:DB$ UntapAll | ValidCards$ Creature.YouCtrl | SubAbility$ C\nSVar:C:DB$ AddPhase | ExtraPhase$ Combat | AfterPhase$ EndCombat\nOracle:Whenever Test Quaker becomes blocked, untap each creature you control. After this combat phase, there is an additional combat phase.",
    "Test Digger": "ManaCost:1 B\nTypes:Creature Rat\nPT:1/1\nK:Dredge:3\nOracle:Dredge 3",
    "Test Chant": "ManaCost:1 G\nTypes:Sorcery\nK:Harmonize:X G G\nA:SP$ Draw | NumCards$ 1\nOracle:Draw a card.\\nHarmonize {X}{G}{G}",
    # wrong once: what two people who checked the converter found, and what was found while repairing it
    "Test Twice Paid": "ManaCost:1 B\nTypes:Creature Rat\nPT:1/1\nA:AB$ Draw | Cost$ Sac<1/Artifact> Sac<1/Creature> | NumCards$ 1\nOracle:Sacrifice an artifact and a creature: Draw a card.",
    "Test Steel": "ManaCost:1 G\nTypes:Enchantment Aura\nK:Enchant:Creature\nS:Mode$ Continuous | Affected$ Creature.EnchantedBy+White | AddPower$ 1 | AddToughness$ 1\nS:Mode$ Continuous | Affected$ Creature.EnchantedBy+Blue | AddPower$ 1 | AddToughness$ 1\nOracle:Enchant creature\\nAs long as enchanted creature is white, it gets +1/+1.",
    "Test Clutch": "ManaCost:1 G\nTypes:Enchantment Aura\nK:Enchant:Creature\nS:Mode$ Continuous | Affected$ Creature.EnchantedBy+White | AddPower$ 3 | AddToughness$ 3\nS:Mode$ Continuous | Affected$ Creature.EnchantedBy+nonWhite | AddPower$ -3 | AddToughness$ -3\nOracle:Enchant creature\\nIt gets +3/+3 as long as it's white. Otherwise, it gets -3/-3.",
    "Test Mark": "ManaCost:1 G\nTypes:Enchantment Aura\nK:Enchant:Creature\nT:Mode$ DamageDone | ValidSource$ Card.EnchantedBy | ValidTarget$ Player | CombatDamage$ True | Execute$ D\nSVar:D:DB$ Draw | NumCards$ X\nSVar:X:TriggerCount$DamageAmount\nOracle:Enchant creature\\nWhenever enchanted creature deals combat damage to a player, draw that many cards.",
    "Test Backfire": "ManaCost:1 G\nTypes:Enchantment Aura\nK:Enchant:Creature\nT:Mode$ DamageDone | ValidSource$ Creature.EnchantedBy | ValidTarget$ You | Execute$ D\nSVar:D:DB$ DealDamage | Defined$ TriggeredSourceController | NumDmg$ 2\nOracle:Enchant creature\\nWhenever enchanted creature deals damage to you, 2 damage to its controller.",
    "Test Shelter": "ManaCost:1 G\nTypes:Enchantment Aura\nK:Enchant:Creature\nR:Event$ DamageDone | ActiveZones$ Battlefield | ValidTarget$ Creature.EnchantedBy | Prevent$ True\nOracle:Enchant creature\\nPrevent all damage that would be dealt to enchanted creature.",
    "Test Muzzle": "ManaCost:1 G\nTypes:Enchantment Aura\nK:Enchant:Creature\nR:Event$ DamageDone | ActiveZones$ Battlefield | ValidSource$ Creature.EnchantedBy | Prevent$ True\nOracle:Enchant creature\\nPrevent all damage that would be dealt by enchanted creature.",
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
    # (src/battles.rs, src/dungeons.rs)
    "Test Siege": "ManaCost:1 G\nTypes:Battle Siege\nDefense:4\nT:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ D\nSVar:D:DB$ Draw | Defined$ You\nAlternateMode:DoubleFaced\nOracle:When this Siege enters, draw a card.\n\nALTERNATE\n\nName:Test Won\nManaCost:no cost\nColors:green\nTypes:Creature Bear\nPT:3/3\nOracle:",
    "Test Other Battle": "ManaCost:1 G\nTypes:Battle\nDefense:4\nOracle:",
    "Test Cave": "ManaCost:1 G\nTypes:Sorcery\nA:SP$ Destroy | ValidTgts$ Permanent.nonBattle+nonLand,Battle | SubAbility$ V\nSVar:V:DB$ Venture | Defined$ You\nOracle:Destroy it. Venture into the dungeon.",
    "Test Initiate": "ManaCost:1 G\nTypes:Creature Bear\nPT:2/2\nT:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ I\nSVar:I:DB$ TakeInitiative\nT:Mode$ DungeonCompleted | ValidPlayer$ You | TriggerZones$ Battlefield | Execute$ D\nSVar:D:DB$ Draw | Defined$ You | NumCards$ X\nSVar:X:DungeonsCompleted$Amount\nOracle:When this creature enters, you take the initiative.\\nWhenever you complete a dungeon, draw a card for each dungeon you've completed.",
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
    # whose permanent it may be
    "Test Murder": "ManaCost:1 B\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Creature,Planeswalker\nOracle:Destroy target creature or planeswalker.",
    "Test Theirs": "ManaCost:1 B\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Creature.OppCtrl\nOracle:Destroy target creature an opponent controls.",
    "Test Coach": "ManaCost:1 G\nTypes:Creature Bear\nPT:2/2\nT:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ D\nSVar:D:DB$ PutCounter | ValidTgts$ Creature.YouCtrl | CounterType$ P1P1 | CounterNum$ 1\n"
                  "Oracle:When this creature enters, put a +1/+1 counter on target creature.\\nCreatures you control have trample.",
    "Test Own Coach": "ManaCost:1 G\nTypes:Creature Bear\nPT:2/2\nT:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ D\nSVar:D:DB$ PutCounter | ValidTgts$ Creature.YouCtrl | CounterType$ P1P1 | CounterNum$ 1\n"
                      "Oracle:When this creature enters, put a +1/+1 counter on target creature you control.",
    "Test Two Harms": "ManaCost:1 R\nTypes:Instant\nA:SP$ Charm | Choices$ A,B\nSVar:A:DB$ Destroy | ValidTgts$ Artifact\nSVar:B:DB$ DealDamage | ValidTgts$ Creature | NumDmg$ 2\nOracle:Choose one —\\n• Destroy target artifact.\\n• 2 damage to target creature.",
    "Test Harm Later": "ManaCost:3 B\nTypes:Sorcery\nA:SP$ GainLife | LifeAmount$ 3 | SubAbility$ D\nSVar:D:DB$ Destroy | ValidTgts$ Creature.nonBlack\nOracle:You gain 3 life. Destroy target nonblack creature.",
    "Test Weakness": "ManaCost:B\nTypes:Sorcery\nA:SP$ Pump | ValidTgts$ Creature | NumAtt$ -2 | NumDef$ -2\nOracle:Target creature gets -2/-2 until end of turn.",
    "Test Strength": "ManaCost:G\nTypes:Sorcery\nA:SP$ Pump | ValidTgts$ Creature | NumAtt$ +2 | NumDef$ +2\nOracle:Target creature gets +2/+2 until end of turn.",
    "Test Wide Shield": "ManaCost:1 W\nTypes:Creature Bear\nPT:2/2\nA:AB$ Pump | Cost$ 1 | ValidTgts$ Creature.nonBear+YouCtrl | KW$ Indestructible\nOracle:{1}: Target non-Bear creature gains indestructible until end of turn.",
    "Test Graft": "ManaCost:1 G\nTypes:Creature Bear\nPT:0/0\nK:Graft:2\nOracle:Graft 2",
    # (found by tools/forge_mutate.py, forge_text.py and forge_check)
    "Test Visions": "ManaCost:4 W\nTypes:Sorcery\nA:SP$ GainLife | LifeAmount$ 2\nK:Flashback:8 W W:ReduceCost$ X:This spell costs {X} less to cast this way.\n"
                    "SVar:X:Count$ValidBattlefield,Command Card.IsCommander+YouOwn$GreatestCardManaCost\nOracle:You gain 2 life.\\nFlashback {8}{W}{W}. This spell costs {X} less to cast this way.",
    "Test Odd Field": "ManaCost:4 W\nTypes:Creature Bear\nPT:2/2\nK:Dash:2 W:OnlyOnTuesdays$ True\nOracle:Dash {2}{W}",
    "Test Serpent": "ManaCost:X R\nTypes:Creature Bear\nPT:2/1\nK:etbCounter:P1P0:X\nSVar:X:Count$xPaid\nOracle:It enters with X +1/+0 counters on it.",
    "Test Doll": "ManaCost:6\nTypes:Artifact\nA:AB$ DealDamage | Cost$ X X T | ValidTgts$ Any | NumDmg$ X\nSVar:X:Count$CardCounters.PIN\nOracle:{X}{X}, {T}: X damage to any target. X is the number of pin counters on it.",
    "Test Herd": "ManaCost:5 G\nTypes:Creature Bear\nPT:4/4\nK:Affinity:Goblin,Rat:Goblins and Rats\nOracle:Affinity for Goblins and Rats",
    "Test Blast": "ManaCost:R\nTypes:Instant\nA:SP$ Destroy | ValidTgts$ Creature.attacking\nOracle:Destroy target attacking creature.",
    "Test Plague Lord": "ManaCost:3 B\nTypes:Creature Bear\nPT:2/2\nA:AB$ Pump | Cost$ Sac<1/Creature> | ValidTgts$ Creature | NumAtt$ -1 | NumDef$ -1\nOracle:Sacrifice a creature: Target creature gets -1/-1 until end of turn.",
    "Test Home": "ManaCost:3 U\nTypes:Creature Bear\nPT:2/2\nT:Mode$ ChangesZone | Destination$ Battlefield | ValidCard$ Card.Self | Execute$ Go\nSVar:Go:DB$ ChangeZone | Origin$ Battlefield | Destination$ Hand | Hidden$ True | ChangeType$ Land.YouCtrl | ChangeNum$ 1\nOracle:When this creature enters, you may return a land you control to its owner's hand.",
    "Test Two Down": "ManaCost:R\nTypes:Sorcery\nA:SP$ DealDamage | ValidTgts$ Any.!Goblin | NumDmg$ 2\nOracle:2 damage to any target that isn't a Goblin.",
    "Test Legend": "ManaCost:X R\nTypes:Legendary Sorcery\nA:SP$ Draw | NumCards$ X\nSVar:X:Count$xPaid\nOracle:(You may cast a legendary sorcery only if you control a legendary creature or planeswalker.)\\nDraw X cards.",
    # --- sets (tools/forge_sets.py)
    "Test Those Milled": "ManaCost:3 B\nTypes:Sorcery\nA:SP$ Mill | NumCards$ 4 | RememberMilled$ True | SubAbility$ L\nSVar:L:DB$ GainLife | LifeAmount$ X | SubAbility$ C\nSVar:C:DB$ Cleanup | ClearRemembered$ True\n"
                         "SVar:X:Remembered$Valid Creature\nOracle:Mill four cards. You gain life equal to the number of creature cards milled this way.",
    "Test Their Hand": "ManaCost:2 R\nTypes:Sorcery\nA:SP$ DealDamage | ValidTgts$ Player | NumDmg$ X\nSVar:X:TargetedPlayer$CardsInHand\nOracle:Test Their Hand deals damage to target player equal to the number of cards in that player's hand.",
    "Test Exactly Ten": "ManaCost:3 R\nTypes:Instant\nA:SP$ DealDamage | ValidTgts$ Player | ConditionCheckSVar$ X | ConditionSVarCompare$ EQ10 | NumDmg$ 10\nSVar:X:TargetedPlayer$LifeTotal\nOracle:If target player has exactly 10 life, Test Exactly Ten deals 10 damage to that player.",
    "Test More Than You": "ManaCost:2 W\nTypes:Creature Bear\nPT:2/2\nT:Mode$ Phase | Phase$ End of Turn | ValidPlayer$ Opponent | TriggerZones$ Battlefield | CheckSVar$ X | SVarCompare$ GTY | Execute$ D\nSVar:D:DB$ Draw | NumCards$ 1\n"
                          "SVar:X:Count$Valid Creature.ControlledBy TriggeredPlayer\nSVar:Y:Count$Valid Creature.YouCtrl\nOracle:At the beginning of each opponent's end step, if that player controls more creatures than you, draw a card.",
    "Test Equipped": "ManaCost:1 W\nTypes:Creature Bear\nPT:2/2\nS:Mode$ Continuous | Affected$ Card.Self | IsPresent$ Card.Self+equipped | AddPower$ 1\nOracle:As long as this creature is equipped, it gets +1/+0.",
    "Test Excess": "ManaCost:X R\nTypes:Sorcery\nA:SP$ DealDamage | ValidTgts$ Creature | NumDmg$ X | ExcessSVar$ E | SubAbility$ L\nSVar:L:DB$ GainLife | LifeAmount$ E\nSVar:X:Count$xPaid\nOracle:Test Excess deals X damage to target creature. You gain life equal to the excess damage.",
    "Test Any Number Of Them": "ManaCost:3 B\nTypes:Sorcery\nA:SP$ Dig | DigNum$ 5 | ChangeNum$ Any | Optional$ True | DestinationZone2$ Graveyard | RememberChanged$ True | SubAbility$ L\nSVar:L:DB$ LoseLife | LifeAmount$ X\nSVar:X:Remembered$Amount\n"
                               "Oracle:Look at the top five cards of your library. You may put any number of them into your hand and the rest into your graveyard. You lose 1 life for each card put into your hand this way.",
    "Test Two Words": "ManaCost:1 W\nTypes:Enchantment\nS:Mode$ Continuous | Affected$ Creature.namedTest_Bear+YouCtrl | AddPower$ 1\nOracle:Creatures you control named Test Bear get +1/+0.",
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
        self.assertEqual(e["needs"], "#creature foe >= 1")
    def test_whose_permanent(self):
        """The filter says what the card says, whatever a pilot would aim at; `needs` is what the pilot waits for."""
        e = self.entry("Test Murder")
        self.assertEqual((e["needs"], e["spell"]), ("#creature foe | planeswalker foe >= 1", [{"do": "remove", "how": "destroy", "to": "creature | planeswalker"}]))
        self.assertEqual(self.entry("Test Theirs")["needs"], "#creature opp >= 1")
        # (the script says "you control", the card doesn't)
        self.assertEqual(self.entry("Test Coach")["trig"][0]["do"][0]["f"], "creature")
        self.assertEqual(self.entry("Test Own Coach")["trig"][0]["do"][0]["f"], "creature you")
        self.assertEqual(self.entry("Test Graft")["trig"][0]["f"], "creature other ours")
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
        for n, why in (("Test Twice Paid", "cost"), ("Test Rile", "damage to a creature of its own"), ("Test Fliers", "keyword or size"),
                       ("Test Bane", "whose trigger"), ("Test Twice As Big", "number")):
            with self.subTest(n): self.refused(n, why)
    # ---- named sets, numbers, conditions, filters (tools/forge_sets.py)
    def test_the_cards_that_were_moved(self): self.assertEqual(self.entry("Test Those Milled")["spell"], [{"do": "track", "to": "graveyard", "fx": [{"do": "mill", "n": 4}]}, {"do": "life", "n": "moved#creature"}])
    def test_a_number_of_the_target_player(self): self.assertEqual(self.entry("Test Their Hand")["spell"], [{"do": "target_player", "fx": [{"do": "damage", "n": "that{hand}", "to": "that_player"}]}])
    def test_the_player_is_chosen_before_the_condition(self):
        self.assertEqual(self.entry("Test Exactly Ten")["spell"], [{"do": "target_player", "fx": [{"do": "if", "c": "that{life} >= 10 and that{life} <= 10", "then": [{"do": "damage", "n": 10, "to": "that_player"}]}]}])
    def test_two_numbers_compared(self): self.assertEqual(self.entry("Test More Than You")["trig"][0]["if"], "not your_turn and that{#creature you} > #creature you")
    def test_as_long_as_it_is_equipped(self): self.assertEqual(self.entry("Test Equipped")["stat"], [{"if": "src_is equipped", "p": 1}])
    def test_excess_damage(self): self.assertEqual(self.entry("Test Excess")["spell"], [{"do": "track", "to": "excess", "fx": [{"do": "damage", "n": "x", "to": "creature"}]}, {"do": "life", "n": "excess"}])
    def test_any_number_of_them_is_refused(self): self.refused("Test Any Number Of Them", "number")
    def test_a_name_with_an_underscore(self): self.assertEqual(self.entry("Test Two Words")["stat"], [{"f": "creature named:Test~Bear you", "p": 1}])
    # ---- building blocks (tools/forge_blocks.py)
    def test_a_counter_of_any_creature_as_a_cost(self): self.assertEqual(self.entry("Test Far Counters")["act"], [{"plus_f": "creature you", "cost": "{1}", "do": [{"do": "draw"}]}])
    def test_any_graveyard(self): self.assertEqual(self.entry("Test Any Graveyard")["spell"], [{"do": "revive", "f": "creature", "whose": "players"}])   # (Mandatory$: no "may")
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
    def test_an_aura_that_helps_in_other_words(self):
        """Steel of the Godhead, Mark of Sakiko and Inviolability went onto an opponent's creature."""
        for n in ("Steel", "Mark", "Shelter"): self.assertTrue(self.entry(f"Test {n}")["equip"].get("mine"), n)
        for n in ("Clutch", "Backfire", "Muzzle"): self.assertNotIn("mine", self.entry(f"Test {n}")["equip"], n)
    def test_a_class(self):
        e = self.entry("Test Class")
        self.assertEqual([(a["cost"], a["if"], len(a["do"])) for a in e["act"]], [("{2}{U}", "level <= 1", 2), ("{4}{U}", "level >= 2 and level <= 2", 1)])
        self.assertEqual(e["stat"], [{"f": "creature you", "if": "level >= 3", "p": 1}])
    def test_an_emblem(self):
        self.assertEqual(self.entry("Test Walker")["act"][0]["do"], [{"do": "emblem", "name": "Emblem of Test Walker"}])
        self.assertEqual(self.forge.new["Emblem of Test Walker"]["stat"], [{"f": "creature you", "p": 2, "t": 2, "kw": "flying"}])
    def test_waterbending_as_a_price(self):
        self.assertEqual(self.entry("Test Bender")["act"], [{"tap": True, "cost": "{3}", "bends": True, "do": [{"do": "draw"}]}])
        self.assertEqual({k: v for k, v in self.entry("Test Bent Always").items() if k != "value"}, {"bends": True, "bends_n": 5, "spell": [{"do": "draw", "n": 2}]})
        e = self.entry("Test Bent Perhaps")
        self.assertEqual((e["kicker"], e["bends"], "bends_n" in e), ("{4}", True, False))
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
    def test_a_flashback_that_costs_less(self): self.assertEqual(self.entry("Test Visions")["flashback_less"], "commander_mv_here")
    def test_every_field_of_a_keyword_is_read(self): self.refused("Test Odd Field", "a field")
    def test_counters_that_are_more_than_a_number(self): self.refused("Test Serpent", "counters")
    def test_an_x_that_nobody_chooses(self): self.refused("Test Doll", "X is not free")
    def test_affinity_for_several_types_counts_yours_only(self): self.assertEqual(self.entry("Test Herd")["less_self"], "#Goblin you | Rat you")
    def test_no_target_no_spell(self): self.assertEqual(self.entry("Test Blast")["needs"], "#creature attacking foe >= 1")
    def test_what_the_pilot_waits_for(self):
        """`foe` for whatever is bad for its target, in modes and later parts too; an ability asks only for what the card says."""
        needs = lambda n: self.entry(n).get("needs")
        self.assertEqual(needs("Test Two Harms"), "#artifact foe + #creature foe >= 1"); self.assertEqual(needs("Test Harm Later"), "#creature nonblack foe >= 1")
        self.assertEqual(needs("Test Weakness"), "#creature foe >= 1"); self.assertEqual(needs("Test Strength"), "#creature >= 1")
        self.assertEqual(self.entry("Test Wide Shield")["act"][0]["if"], "#creature non-Bear >= 1")
    def test_it_can_be_its_own_sacrifice(self): self.assertEqual([a.get("sac", a.get("sac_f")) for a in self.entry("Test Plague Lord")["act"]], [{"f": "creature other"}, True])
    def test_you_may_return_a_land(self): self.assertEqual(self.entry("Test Home")["trig"][0]["do"], [{"do": "may", "fx": [{"do": "return_land"}]}])
    def test_any_target_but_some(self): self.refused("Test Two Down", "target")
    def test_a_legendary_sorcery(self): self.assertEqual(self.entry("Test Legend")["needs"], "#creature legendary you | planeswalker legendary you >= 1")
    def test_whose_turn_makes_it_cheaper(self): self.assertEqual(self.entry("Test Your Turn")["less_self"], "1 if your_turn")
    # ---- the checks themselves
    def test_a_word_without_effect_is_found(self):
        import forge_mutate as M
        self.assertEqual({w for w, _ in M.inside("Creature.Goblin+Other+YouCtrl")}, {"-Goblin", "-Other", "-YouCtrl", "YouCtrl>OppCtrl"})
        self.assertEqual(dict(M.inside("Creature.Goblin+Other,Artifact"))["-Goblin"], "Creature.Other,Artifact"); self.assertEqual(dict(M.inside("Creature,Artifact"))["-,Artifact"], "Creature")
        self.assertEqual(dict(M.inside("Count$Valid Creature.YouCtrl/HalfUp"))["HalfUp>HalfDown"], "Count$Valid Creature.YouCtrl/HalfDown"); self.assertEqual(dict(M.inside("GE3")), {"+1": "GE4", "GE>GT": "GT3"})
        # (what Forge shows of a cost is no part of it, and one of itself can't be two)
        self.assertEqual({w for w, _ in M.inside("2 Sac<1/Creature.Other/another creature> Sac<1/CARDNAME>")}, {"+1", "-Other"})
        self.assertEqual([w for w in M.silent(self.forge, "Test Lord Of Others")[0] if w[2].startswith("~")], [])
        # a converter that overlooks "Other"
        import from_forge as X
        try:
            was, X.PLAIN["Other"] = X.PLAIN["Other"], ""
            self.assertIn(("ChangesZone", "ValidCard", "~-Other"), M.silent(self.forge, "Test Lord Of Others")[0])
        finally: X.PLAIN["Other"] = was
    def test_what_is_allowed_for_some_cards_only(self):
        from forge_mutate import allowed
        ok = {"Optional$ True": ["why", "Bear"], "~-Emblem": "x"}
        self.assertEqual(allowed(("Dig", "Optional", "True"), ok, "Bear"), "why"); self.assertIsNone(allowed(("Dig", "Optional", "True"), ok, "Rat"))
    def test_tokens_keep_the_names_of_the_library(self):
        f = Forge(self.forge.root); f.named = {"Rat 1/1 old": {"type": "Creature Token — Rat", "pt": [1, 1]}}; f.called = {f.bare(t): n for n, t in f.named.items()}
        self.assertEqual(f.called[f.bare({"pt": [1, 1], "type": "Creature Token — Rat", "note": "x"})], "Rat 1/1 old")
    def test_the_exact_rules(self):
        from forge_exact import exact
        from forge_text import plain
        ask = lambda text, e, script=None, given=(): set(exact("X", text, plain(text, "X"), e, list(given), script))
        kill = lambda how, **k: {"act": [{"cost": "{1}{B}", "tap": True, "if": "#creature >= 1", "do": [{"do": "remove", "how": how, "to": "creature"}], **k}]}
        text = "{1}{B}, {T}: Destroy target creature."; script = "Name:X\nA:AB$ Destroy | Cost$ 1 B T | ValidTgts$ Creature\n"
        self.assertEqual(ask(text, kill("destroy"), script), set()); self.assertEqual(ask(text, kill("sacrifice"), script), {"verb"}); self.assertEqual(ask(text, kill("destroy", cost="{1}{R}"), script), {"mana cost"})
        self.assertEqual(ask(text, kill("destroy", **{"if": None}), script), {"target"}); self.assertEqual(ask(text, kill("destroy", tap=False), script), {"price"})
        self.assertEqual(ask("{T}: Add {G}{G}.", {"mana": [{"n": 2, "c": "G"}]}), set()); self.assertEqual(ask("{T}: Add {G}{G}.", {"mana": [{"n": 3, "c": "G"}]}), {"mana exactly"})
        self.assertEqual(ask("{T}, Pay 1 life: Add {G}.", {"mana": [{"n": 1, "c": "G"}]}), {"mana exactly", "price"})
        one = lambda *fx: {"spell": list(fx)}
        self.assertEqual(ask("Put a -1/-1 counter on target creature.", one({"do": "counters", "n": 1, "to": "creature"})), {"sign of counters"}); self.assertEqual(ask("You gain 3 life.", one({"do": "life", "n": 4})), {"amount"})
        self.assertEqual(ask("Each opponent loses 1 life.", one({"do": "lose_life", "n": 1, "who": "players"})), {"whom"}); self.assertEqual(ask("Search your library for a land card and put it onto the battlefield tapped.", one({"do": "search", "f": "land", "to": "battlefield"})), {"tapped"})
        self.assertEqual(ask("At the beginning of your end step, draw a card.", {"trig": [{"on": "any_end", "do": [{"do": "draw"}]}]}), {"whose turn"}); self.assertEqual(ask("When X enters, draw a card.", {"trig": [{"on": "enter", "do": [{"do": "draw"}]}]}), {"shape"})
        self.assertEqual(ask("You draw half your library, rounded up.", one({"do": "draw", "n": "half library"})), {"rounding"}); self.assertEqual(ask("Target creature gets +2/+1 until end of turn.", one({"do": "pump", "p": 2, "t": 2, "to": "creature"})), {"size"})
        self.assertEqual(ask("{2}: Draw a card. Activate only as a sorcery.", {"act": [{"cost": "{2}", "do": [{"do": "draw"}]}]}), {"timing"}); self.assertEqual(ask("When X enters, you may destroy target artifact.", {"trig": [{"on": "enter_self", "do": [{"do": "remove", "how": "destroy", "to": "artifact"}]}]}), {"choice"})
        two = lambda **k: {"trig": [{"on": "enter_self", "once": True, "do": [{"do": "draw"}]}, {"on": "gain_life", "if": "that_is_you", "once": True, **k, "do": [{"do": "draw"}]}]}
        text = "When X enters and whenever you gain life, draw a card. This ability triggers only once each turn."
        self.assertIn("timing", ask(text, two())); self.assertNotIn("timing", ask(text, two(same=True)))
    def test_one_part_at_a_time(self):
        sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent / "forge_check"))
        from run import parts_of, words_of
        e = {"trig": [{"on": "die", "do": [{"do": "draw"}]}], "act": [{"do": []}, {"do": [1]}], "value": 2}
        self.assertEqual([k for k, _ in parts_of(e)], ["trig[0]", "act[0]", "act[1]"]); self.assertEqual(parts_of(e)[0][1], {"act": e["act"], "value": 2}); self.assertEqual(parts_of(e)[1][1]["act"], [{"do": [1]}])
        self.assertLessEqual({"do draw", "on die"}, words_of(e))
    def test_a_parameter_without_effect_is_found(self):
        from forge_mutate import silent, allowed
        found, n = silent(self.forge, "Test Dies")
        self.assertIn(("Draw", "NumCards", "1"), found); self.assertNotIn(("ChangesZone", "ValidCard", "Card.Self"), found); self.assertGreater(n, 4)
        self.assertEqual(allowed(("Draw", "NumCards", "1"), {"NumCards$ 1": "why"}), "why"); self.assertIsNone(allowed(("Draw", "NumCards", "2"), {"NumCards$ 1": "why"}))
    def test_words_against_the_entry(self):
        from forge_text import questions
        ask = lambda text, e: set(questions("X", text, e, {}))
        self.assertEqual(ask("Destroy target nontoken creature an opponent controls.", {"spell": [{"do": "remove", "how": "destroy", "to": "creature nontoken opp"}]}), set())
        self.assertEqual(ask("Destroy target nontoken creature.", {"spell": [{"do": "remove", "how": "destroy", "to": "creature"}]}), {"nontoken"})
        self.assertEqual(ask("Draw three cards.", {"spell": [{"do": "draw", "n": 2}]}), {"number in the text only"})
        self.assertEqual(ask("{T}: Add {G}{G}.", {"mana": [{"n": 1, "c": "G"}]}), {"mana", "number in the text only"})
    def test_two_sets_of_results(self):
        sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent / "forge_check"))
        from run import compare
        t = lambda life, table: f"life {life} | hand A,B | table {table} || life 20 | hand  | table C"
        pod = lambda *l, n=900: {"out": {x: 1 for x in l}, "bad": {}, "n": n, "full": True}
        forge = lambda *l, n=900, free=1: {"out": {x: [1, free] for x in l}, "bad": {}, "n": n, "full": True}
        a, b, c = t(20, "X; Y"), t(18, "X; Y"), t(18, "X")
        self.assertEqual(compare(pod(a, b), forge(a, b))[0], "same")
        self.assertEqual(compare(pod(a, b), forge(a)), ("differs", ["only podsim (1 of 2): 0 life: 18 (nearest there: 20)"]))
        self.assertEqual(compare(pod(a), forge(a, b))[0], "differs")
        # somebody said no, or an opponent chose: podsim doesn't have to have it
        self.assertEqual(compare(pod(a), {**forge(a, b), "out": {a: [1, 1], b: [1, 0]}})[0], "same")
        # you said no, or took less: a person here has to be able to do that, too
        self.assertEqual(compare(pod(a), {**forge(a, b), "out": {a: [3, 3, 0], b: [2, 0, 2]}})[0], "forced"); self.assertEqual(compare(pod(a, b), {**forge(a, b), "out": {a: [3, 3, 0], b: [2, 0, 2]}})[0], "same")
        # too few games in Forge to have seen all of it: no part of the result is new
        self.assertEqual(compare(pod(a, b, c), forge(a, c, n=9))[0], "thin"); self.assertEqual(compare(pod(a), forge())[0], "differs"); self.assertEqual(compare(pod(), forge())[0], "none")
    def test_a_number_about_something_else_than_the_target(self):
        """"Whenever you cast a spell, target creature gets +X/+0, X its mana value": inside `aim` "it" is the creature, so the card is refused rather than counted wrong. Storm on a permanent is a trigger that makes tokens."""
        head = "Name:Q\nManaCost:2 R\n%s\nOracle:q\n"
        no = lambda s: self.assertRaises(Refuse, self.forge.convert_text, "Q", head % s)
        cast = "Types:Enchantment\nT:Mode$ SpellCast | ValidCard$ Card | ValidActivatingPlayer$ You | Execute$ E | TriggerZones$ Battlefield\nSVar:E:DB$ Pump | ValidTgts$ Creature | NumAtt$ +X\nSVar:X:"
        no(cast + "TriggeredSpellAbility$CardManaCostLKI"); self.forge.convert_text("Q", head % (cast + "Count$YourLifeTotal"))
        no("Types:Sorcery\nA:SP$ ChangeZone | ValidTgts$ Creature | Origin$ Battlefield | Destination$ Exile | SubAbility$ C\nSVar:C:DB$ PutCounter | Choices$ Creature.YouCtrl | CounterType$ P1P1 | CounterNum$ X\nSVar:X:Targeted$CardPower")
        self.assertEqual(self.forge.convert_text("Q", head % "Types:Creature Dragon\nPT:4/4\nK:Storm")[0]["trig"][0]["on"], "cast_self"); self.assertTrue(self.forge.convert_text("Q", head % "Types:Sorcery\nK:Storm\nA:SP$ Draw")[0]["storm"])
    def test_parts_of_one_ability_share_its_limit(self):
        """"This or another ... only once each turn" is one ability, and so is one with two events or two prices."""
        head = "Name:Q\nManaCost:2 R\nTypes:Creature Goblin\nPT:1/1\n%s\nSVar:D:DB$ Draw\nOracle:q\n"
        of = lambda s, k: [(x.get("once"), x.get("same")) for x in self.forge.convert_text("Q", head % s)[0][k]]
        enters = "T:Mode$ ChangesZone | Origin$ Any | Destination$ Battlefield | ValidCard$ %s | ActivationLimit$ 1 | Execute$ D"
        self.assertEqual(of(enters % "Card.Self,Goblin.YouCtrl+Other", "trig"), [(True, None), (True, True)])
        self.assertEqual(of(enters % "Card.Self" + "\nT:Mode$ LifeGained | ValidPlayer$ You | ActivationLimit$ 1 | Secondary$ True | Execute$ D", "trig"), [(True, None), (True, True)])
        self.assertEqual(of(enters % "Card.Self" + "\nT:Mode$ LifeGained | ValidPlayer$ You | ActivationLimit$ 1 | Execute$ D", "trig"), [(True, None), (True, None)])
        self.assertEqual(of("A:AB$ Draw | Cost$ Sac<1/Creature> | ActivationLimit$ 1", "act"), [(True, None), (True, True)])
    def test_a_trigger_without_its_target_does_nothing_more(self):
        head = "Name:Q\nManaCost:2 R\nTypes:Creature Goblin\nPT:1/1\nT:Mode$ Attacks | ValidCard$ Card.Self | Execute$ E%s\nSVar:E:DB$ Destroy | ValidTgts$ %s | SubAbility$ C\nSVar:C:DB$ PutCounter | CounterType$ P1P1 | CounterNum$ 1\nOracle:q\n"
        cond = lambda *x: self.forge.convert_text("Q", head % x)[0]["trig"][0].get("if")
        self.assertEqual(cond("", "Creature.ControlledBy TriggeredDefendingPlayer"), "that{#creature you} >= 1")
        self.assertEqual(cond(" | OptionalDecider$ You", "Creature.YouCtrl+Other"), "#creature you other >= 1")
    def test_moves(self):
        """What a move needs around it: a target from before the price, "it" inside the part that moves it, "a permanent you control", the bottom of a library, as many to aim at as it says."""
        of = lambda s, text="q": self.forge.convert_text("Q", f"Name:Q\nManaCost:2 B\n{s}\nOracle:{text}\n")[0]
        back = "ValidTgts$ Artifact.YouOwn | Origin$ Graveyard | Destination$ Battlefield"
        e = of(f"Types:Artifact\nA:AB$ ChangeZone | Cost$ T Sac<1/Artifact> | {back}", "{T}, Sacrifice an artifact: Return target artifact card from your graveyard to the battlefield.")
        self.assertEqual((e["act"][0]["if"], e["act"][0]["do"][0]["old"]), ("gy#artifact >= 1", True))
        e = of("Types:Sorcery\nA:SP$ ChangeZone | ValidTgts$ Opponent | Origin$ Hand | Destination$ Exile | DefinedPlayer$ Targeted | Chooser$ You | ChangeType$ Card.nonLand | ChangeNum$ 1 | RememberChanged$ True | SubAbility$ S\n"
               "SVar:S:DB$ GainLife | LifeAmount$ 2 | ConditionDefined$ Remembered | ConditionPresent$ Creature")
        self.assertEqual([(x["do"], [y["do"] for y in x["fx"]]) for x in e["spell"]], [("target_player", ["move", "if"])])
        e = of("Types:Sorcery\nA:SP$ Pump | ValidTgts$ Opponent | SubAbility$ G\nSVar:G:DB$ GainControl | ValidTgts$ Permanent.YouCtrl | NewController$ ParentTarget")
        self.assertEqual((e["needs"], e["spell"][0]["fx"][0]["to"]), ("#permanent you >= 1", "permanent you"))
        e = of("Types:Sorcery\nA:SP$ Dig | ValidTgts$ Opponent | DigNum$ 1 | ChangeNum$ Any | DestinationZone$ Library | LibraryPosition2$ 0")
        self.assertEqual((e["spell"][0]["fx"][0]["to"], e["spell"][0]["fx"][0]["may"]), ("bottom", True))
        e = of("Types:Sorcery\nA:SP$ PutCounter | ValidTgts$ Creature | CounterType$ P1P1 | CounterNum$ 4 | TargetMin$ 0 | TargetMax$ 4 | DividedAsYouChoose$ 4")
        self.assertEqual(e["spell"], [{"do": "portion", "n": 4, "f": "creature", "may": True}])
    def test_harm_among_moves_and_counters(self):
        """`foe` for what takes control or goads; a permanent of yours is not you."""
        of = lambda s, text="q": self.forge.convert_text("Q", f"Name:Q\nManaCost:2 R\n{s}\nOracle:{text}\n")[0]
        e = of("Types:Sorcery\nA:SP$ Untap | ValidTgts$ Creature | SubAbility$ G\nSVar:G:DB$ GainControl | Defined$ Targeted | LoseControl$ EOT | AddKWs$ Haste")
        self.assertEqual(e["needs"], "#creature foe >= 1")
        e = of("Types:Enchantment\nA:AB$ MoveCounter | Cost$ 4 W | ValidTgts$ Permanent.YouCtrl | TargetMin$ 2 | TargetMax$ 2 | CounterType$ Any | CounterNum$ Any",
               "{4}{W}: Move any number of counters from target permanent you control to another target permanent you control.")
        self.assertEqual((e["act"][0]["do"][0]["from"], e["act"][0]["do"][0]["to"]), ("permanent you", "permanent you"))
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
        self.refused("Test Forester", "static Continuous"); self.refused("Test Nomad", "static Continuous")
        # (it becomes blocked: tools/forge_events.py)
        self.assertEqual(self.forge.convert("Test Quaker")[0]["trig"], [{"on": "stopped", "f": "this", "do": [{"do": "untap", "to": "each creature you"}, {"do": "more_combats"}]}])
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
    def test_what_the_first_round_by_name_brought(self):
        self.assertEqual(self.entry("Test Guard Sword")["equip"], {"cost": "{2}", "prot": "RU", "p": 2, "t": 2, "kw": "trample"})
        self.assertEqual(self.entry("Test Stage")["other"], {"name": "spectacle", "cost": "{R}", "if": "opps_lost >= 1"})
        e = self.entry("Test Arbiter"); self.assertEqual((e["less"], e["less_also"]), ({"f": "white", "n": 1}, [{"f": "blue", "n": 1}]))
    def test_and_its_second_half(self):
        e = self.entry("Test Pair"); self.assertEqual((e["soulbond"], e["stat"]), (True, [{"f": "creature paired", "kw": "flying"}])); self.assertEqual([t["do"] for t in e["trig"]], [[{"do": "bond"}], [{"do": "bond", "it": True}]])
        e = self.entry("Test Racer"); self.assertEqual((e["engines"], e["stat"], e["other"]), (True, [{"p": 2, "if": "speed >= 4"}], {"name": "blitz", "cost": "{R}", "blitz": True}))
        e = self.entry("Test Overlord"); self.assertEqual((e["enters"], e["creature_if"], e["other"]), ([["time", "4 if x >= 1"]], "src.mark:time <= 0", {"name": "impending", "cost": "{1}{G}"})); self.assertEqual(e["trig"][0]["on"], "end")
    def test_what_the_second_round_brought(self):
        self.assertEqual(self.entry("Test Raver"), {"madness": "{1}{R}"}); self.refused("Test Raver X", "keyword Madness")
        self.assertEqual(self.entry("Test Swinger"), {"other": {"name": "web-slinging", "cost": "{W}", "sac": "creature tapped", "home": True}})
        self.assertEqual(self.entry("Test Lance")["equip"], {"cost": "{3}", "kind": ["Goblin", "{1}"], "p": 2})
    def test_battles_and_dungeons(self):
        self.assertEqual(self.entry("Test Siege"), {"trig": [{"on": "enter_self", "do": [{"do": "draw"}]}], "siege": "Test Won", "charges": 4, "marks": True, "value": 0})
        self.assertEqual(self.forge.new["Test Won"], {"type": "Creature — Bear", "pt": [3, 3], "cost": "{2}", "colors": "G"})
        self.refused("Test Other Battle", "card type")
        self.assertEqual(self.entry("Test Cave")["spell"], [{"do": "remove", "how": "destroy", "to": "nonbattle nonland | battle"}, {"do": "venture"}])
        self.assertEqual(self.entry("Test Initiate")["trig"], [{"on": "enter_self", "do": [{"do": "initiative"}]}, {"on": "completed", "if": "that_is_you", "do": [{"do": "draw", "n": "dungeons"}]}])
    def test_facts(self): self.assertEqual(self.forge.convert("Test Bear")[1], {"cost": "{1}{G}", "type": "Creature — Bear", "power": "2", "toughness": "2", "text": "Trample"})
    def test_deck_list(self): self.assertEqual(deck_list("Deck\n1 Sol Ring\n2x Test Bear (ABC) 12\nSideboard\n1 Test Bolt"), {"Sol Ring": 1, "Test Bear": 2})


if __name__ == "__main__": unittest.main()
