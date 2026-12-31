//! "Target creature" is anybody's: what a player controls only for a while is removed in its own turn, once it has fought; its own things are spared.
use super::*;
use crate::human::*;
use super::seat_choices::other;

const ALEXIOS: &str = "Alexios, Deimos of Kosmos";

fn at(deck: &str, lands: &[&str], n: usize) -> T {
    let mut t = T::of(deck);
    for l in lands { t.put(0, l, n); }
    for q in 0..4 { t.0.pl[q].library = vec![t.c("Mountain"); 30] }
    t.0.log = Some(vec![]);
    t
}
/// Player 1's Alexios, at the start of player 0's turn.
fn visited(deck: &str, lands: &[&str], n: usize) -> (T, u32) {
    let mut t = at(deck, lands, n);
    t.0.pl[1].cmd_zone = false;
    let id = t.put(1, ALEXIOS, 1);
    t.0.active = 0;
    t.0.begin_turn();
    let i = t.0.idx(id).unwrap();
    assert_eq!((t.0.bf[i].ctrl, t.0.side(i)), (0, 1));
    (t, id)
}
fn turn(t: &mut T) { t.0.main_phase(); t.0.finish_turn() }

/// Every filter that says "opp" or "you" is about a target of which the card says so too: ours, and the 14,000 of the library that are converted.
#[test]
fn no_target_is_narrower_than_the_card() {
    use serde_json::Value;
    /// Effects whose `f` is what they aim at.
    const AIMED: &str = " remove_many cant_block shuffle_away rift pump_attacker regenerate grow_one steal borrow hostage wane fasten strip freeze shrink stun_target shelter duplicate aim aim_trick portion heir mark take_over hold \
        shift_counters protection_from flicker fight_it destroy_mv exile_namesakes donate trade echo_mine ";
    /// What isn't one target.
    const OTHERS: &str = " self it any_target you that_player opps players blocker its_controller its_owner weak_opp low_opp other_opps random_opp bearer theirs all each defending hand battlefield top graveyard bottom library ";
    fn aims<'a>(x: &'a Value, out: &mut Vec<&'a str>) {
        match x {
            Value::Array(v) => v.iter().for_each(|y| aims(y, out)),
            Value::Object(m) => {
                if let Some(d) = m.get("do").and_then(Value::as_str) {
                    let is = |list: &str, w: &str| list.contains(&format!(" {w} "));
                    let to = ["to", "of"].iter().filter_map(|k| m.get(*k)?.as_str()).filter(|v| !is(OTHERS, v.split(' ').next().unwrap()));
                    out.extend(to.chain(m.get("f").and_then(Value::as_str).filter(|_| is(AIMED, d))));
                }
                m.values().for_each(|y| aims(y, out))
            }
            _ => {}
        }
    }
    // (in one sentence: something is chosen, and then whose it is)
    let says = |text: &str, whose: &[&str]| text.to_lowercase().split(['.', '\n']).any(|s| {
        let at = ["target", "choose", "another", "attach", "copy", "copies", "return", "exile", "populate", " on a ", " from a ", " among ", "put ", " on up to one ", "untap a "].iter().filter_map(|w| s.find(w)).min();
        s.contains("populate") || at.is_some_and(|k| whose.iter().any(|w| s[k..].contains(w)))
    });
    let plain = |t: &str| { let mut deep = 0; t.chars().filter(|&k| { deep += (k == '(') as i32; let out = deep == 0; deep -= (k == ')') as i32; out }).collect::<String>() };
    let read = |p: &std::path::Path| serde_json::from_str::<Value>(&std::fs::read_to_string(p).unwrap()).unwrap();
    let check = |name: &str, text: &str, entry: &Value| -> usize {
        let (text, mut v) = (plain(text), vec![]);
        aims(entry, &mut v);
        for f in v.iter().flat_map(|f| f.split(" | ")) {
            let has = |w: &str| f.split(' ').any(|x| x == w);
            assert!(!has("opp") || says(&text, &["opponent", "don't control", "defending player", "that player", "attacking you", "they control", "neither own nor control"]), "{name}: opponents' only ({f})");
            assert!(!has("you") || says(&text, &["you control", "you own", "you both own and control"]), "{name}: its own only ({f})");
            assert!(!has("foe"), "{name}: what the pilot wants is no target");
        }
        v.len()
    };
    let facts = read("data/oracle.json".as_ref());
    let mut n = 0;
    for f in std::fs::read_dir("data/cards").unwrap() {
        for (name, e) in read(&f.unwrap().path())["cards"].as_object().unwrap() { let text = facts[name]["text"].as_str().unwrap_or(""); /* (the entry of a split card has both halves) */ n += check(name, if e["split"] == true { text } else { text.split(" // ").next().unwrap() }, e) }
    }
    assert!(n > 300, "{n}");
    // (converted cards that only tests know)
    for f in ["ivy_guest", "gaps_guest"] {
        let d = read(format!("src/tests/{f}.json").as_ref());
        for (name, e) in d["with"]["cards"].as_object().unwrap() { check(name, d["with"]["oracle"][name]["text"].as_str().or(facts[name]["text"].as_str()).unwrap(), e); }
    }
    let mut n = 0;
    for f in ["works", "parts"] { for (name, c) in read(format!("data/library/{f}.json").as_ref())["cards"].as_object().unwrap() { n += check(name, c[3].as_str().unwrap_or(""), &c[6]) } }
    assert!(n > 3000, "{n}");
}

#[test]
fn alexios_attacks_first_and_then_he_is_removed() {
    for (deck, card, lands) in [("sidisi", "Infernal Grasp", ["Swamp", "Swamp"]), ("giada", "Swords to Plowshares", ["Plains", "Plains"]), ("magar", "Terminate", ["Swamp", "Mountain"]), ("sephiroth", "Stroke of Midnight", ["Plains", "Plains"]),
        ("sidisi", "Bone Shards", ["Swamp", "Swamp"]), ("magar", "Bedevil", ["Swamp", "Mountain"]), ("lathliss", "Chaos Warp", ["Mountain", "Mountain"]), ("hermes", "Rapid Hybridization", ["Island", "Island"]),
        ("axonil", "Skred", ["Snow-Covered Mountain", "Snow-Covered Mountain"])] {
        let (mut t, id) = visited(deck, &lands, 3);
        t.0.pl[0].cmd_zone = false;
        t.hand(0, card);
        if card == "Bone Shards" { t.put(0, "Servo", 1); }
        turn(&mut t);
        assert!(t.0.idx(id).is_none(), "{card}: {:#?}", t.0.log);
        assert_eq!((t.life(1), t.life(2) + t.life(3)), (40, 75), "{card}: {:#?}", t.0.log);
    }
}
/// An Aura that makes a creature useless goes on what is borrowed too, once it has fought.
#[test]
fn a_bad_aura_waits_for_his_attack() {
    for (deck, card, land) in [("hermes", "Imprisoned in the Moon", "Island"), ("lightpaws", "Darksteel Mutation", "Plains"), ("ghalta", "Kenrith's Transformation", "Forest")] {
        let (mut t, id) = visited(deck, &[land], 4);
        t.0.pl[0].cmd_zone = false;
        t.hand(0, card);
        turn(&mut t);
        let i = t.0.idx(id).unwrap();
        assert!(t.0.bf.iter().any(|m| m.attached == id), "{card}: {:#?}", t.0.log);
        assert_eq!((t.life(1), t.life(2) + t.life(3)), (40, 75), "{card} {}/{}: {:#?}", t.0.bf[i].p, t.0.bf[i].t, t.0.log);
    }
}
/// Not for removal as such, but the same: exiled for a while, turned into something else.
#[test]
fn what_is_borrowed_is_a_target_for_these_too() {
    for alone in [false, true] {
        for (deck, card) in [("irenicus", "Hostage Taker"), ("irenicus", "Suspend"), ("kastral", "Cyber Conversion")] {
            let (mut t, id) = visited(deck, &["Island", "Swamp"], 2);
            t.0.pl[0].cmd_zone = false;
            for n in ["Servo", "Scourge of Valkas"] { let i = t.put(0, n, 1); let i = t.0.idx(i).unwrap(); t.0.bf[i].tapped = true; }
            if alone { for q in 2..4 { t.0.pl[q].alive = false } }
            t.hand(0, card);
            turn(&mut t);
            let there = t.0.idx(id).map(|i| t.0.bf[i].p < 4);
            assert_eq!(there, (card == "Cyber Conversion").then_some(true), "{card} {alone}: {:#?}", t.0.log);
            // (without his abilities he may attack his owner too)
            let hit = if alone && card == "Cyber Conversion" { 3 } else { 0 };
            assert_eq!((t.n(0, "Servo"), t.n(0, "Scourge of Valkas"), t.life(1)), (1, 1, 40 - hit), "{card}: {:#?}", t.0.log);
            if !alone { assert_eq!(t.life(2) + t.life(3), 75, "{card}: {:#?}", t.0.log) }
        }
    }
}
/// The cards left in hand count for less after combat: that must not speak against attacking first.
#[test]
fn a_full_hand_is_no_reason_to_remove_him_before_he_attacks() {
    let (mut t, id) = visited("irenicus", &["Island"], 1);
    t.0.pl[0].cmd_zone = false;
    for c in ["Suspend", "Deep-Sea Kraken", "Vislor Turlough", "Phyrexian Vatmother", "Hypnotic Specter", "Flesh Reaver"] { t.hand(0, c) }
    turn(&mut t);
    assert!(t.0.idx(id).is_none() && t.life(2) + t.life(3) == 75, "{:#?}", t.0.log);
}
/// Mana for one of the two only: the removal that waited comes before the mana rock that looks better once he has fought.
#[test]
fn what_waited_for_his_attack_comes_first_after_it() {
    let (mut t, id) = visited("gisa", &["Swamp"], 1);
    t.0.pl[0].cmd_zone = false;
    for c in ["Swamp", "Go for the Throat", "Arcane Signet", "Liliana's Reaver", "Sign in Blood", "Patchwork Banner"] { t.hand(0, c) }
    turn(&mut t);
    assert!(t.0.idx(id).is_none() && t.life(2) + t.life(3) == 75, "{:#?}", t.0.log);
}
/// Phased out he comes back all the same: no gain, and no reason to miss his attack.
#[test]
fn he_is_not_phased_out_instead_of_attacking() {
    let (mut t, id) = visited("irenicus", &["Island"], 1);
    t.0.pl[0].cmd_zone = false;
    t.hand(0, "Slip Out the Back");
    turn(&mut t);
    assert!(t.0.idx(id).is_some() && t.life(2) + t.life(3) == 75, "{:#?}", t.0.log);
}
/// Loki chooses the target as he casts it: the card that waits for the borrowed creature isn't spent on something less during combat.
#[test]
fn a_card_that_waits_for_the_borrowed_creature_is_kept_for_it() {
    let (mut t, id) = visited("loki", &["Mountain"], 3);
    t.0.pl[0].cmd_zone = false;
    let k = t.put(0, "Loki, God of Lies", 1);
    let i = t.0.idx(k).unwrap();
    t.0.bf[i].tapped = true;
    t.put(1, "Spinerock Knoll", 1);
    t.put(1, "Zephyr Boots", 1);
    t.hand(0, "Chaos Warp");
    turn(&mut t);
    assert!(t.0.idx(id).is_none() && t.n(1, "Spinerock Knoll") == 1, "{:#?}", t.0.log);
    assert_eq!(t.life(2) + t.life(3), 75, "{:#?}", t.0.log);
}
/// A -1/-1 counter that kills what is borrowed counts as one on an opponent's.
#[test]
fn a_counter_goes_on_what_is_borrowed() {
    let (mut t, id) = visited("hapatra", &[], 0);
    let i = t.0.idx(id).unwrap();
    t.0.bf[i].dmg = t.0.bf[i].t - 1;
    t.put(0, "Scourge of Valkas", 1);
    let c = t.c("Contagion Clasp");
    t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.settle();
    assert!(t.0.idx(id).is_none() && t.n(0, "Scourge of Valkas") == 1, "{:#?}", t.0.log);
}
#[test]
fn planeswalkers_are_targets_where_the_card_says_so() {
    for (card, land) in [("Fateful Absence", "Plains"), ("Consuming Corruption", "Swamp")] {
        let mut t = at("magar", &[land], 5);
        t.0.pl[0].cmd_zone = false;
        let id = t.put(1, "Professor Onyx", 1);
        let i = t.0.idx(id).unwrap();
        t.0.bf[i].charge = 5;
        t.hand(0, card);
        t.cast(0);
        t.0.settle();
        assert!(t.0.idx(id).is_none(), "{card}: {:#?}", t.0.log);
    }
}
#[test]
fn a_person_may_reinforce_anybodys() {
    let t = other("gornog", "Put", &["Dragonlord's Servant"], |t| {
        t.put(0, "Mountain", 2);
        t.put(0, "Rotting Regisaur", 1);
        t.put(1, "Dragonlord's Servant", 1);
        t.hand(0, "Brighthearth Banneret");
        t.0.act(0, Action::HandAbility(0, 0));
    });
    assert!(t.0.bf.iter().any(|m| m.ctrl == 1 && m.counters == 1));
}
#[test]
fn alexios_is_removed_at_once_when_only_his_owner_is_left() {
    let (mut t, id) = visited("giada", &["Plains"], 2);
    for q in 2..4 { t.0.pl[q].alive = false }
    t.hand(0, "Swords to Plowshares");
    turn(&mut t);
    assert!(t.0.idx(id).is_none() && t.life(1) == 40, "{:#?}", t.0.log);
}
#[test]
fn his_owner_leaves_him_alone() {
    let mut t = at("sidisi", &["Swamp"], 4);
    let id = t.put(0, ALEXIOS, 1);
    t.0.active = 1;
    t.0.begin_turn();
    assert_eq!(t.0.bf[t.0.idx(id).unwrap()].ctrl, 1);
    t.hand(0, "Infernal Grasp");
    let c = t.0.ctx(0, t.0.card_view(t.c("Infernal Grasp"), 0));
    assert_eq!(t.0.pick_removal_target(&Sel::Target("creature".to_string().try_into().unwrap()), How::Destroy, &c), None);
    t.0.end_step_instants();
    assert!(t.0.idx(id).is_some() && t.0.pl[0].hand.len() == 1);
}
/// Nobody else has anything: not one of these is spent on the player's own permanents, or for its life, its token or its card alone.
#[test]
fn removal_is_not_spent_on_ones_own() {
    for card in ["Swords to Plowshares", "Path to Exile", "Terminate", "Bedevil", "Go for the Throat", "Infernal Grasp", "Withering Torment", "Tendrils of Corruption", "Consuming Corruption", "Anguished Unmaking", "Bitter Triumph", "Deliver from Chaos",
        "Return to Dust", "Beast Within", "Invoke the Divine", "Exorcise", "Fateful Absence", "Chaos Warp", "Spit Flame", "Abrade", "Pyrophobia", "Sundering Eruption", "Bogslither's Embrace", "Erode", "Generous Gift", "Stroke of Midnight", "Rip Apart",
        "Thraben Charm", "Wear Down", "Bone Shards", "Dismember", "Long Goodbye", "Fiery Fall", "Fiery Encore", "Cast into the Fire", "Untimely Malfunction", "Siege Smash", "Destroy Evil", "Valorous Stance", "Crippling Fear", "Skred"] {
        let mut t = at("lathliss", &["Plains", "Island", "Swamp", "Mountain", "Forest"], 3);
        let mine: Vec<u32> = ["Scourge of Valkas", "Rotting Regisaur", "Sol Ring", "Boggart Shenanigans"].iter().map(|n| t.put(0, n, 1)).collect();
        t.0.pl[0].cmd_zone = false;
        t.hand(0, card);
        t.0.phase = Phase::Main2;
        t.0.main_phase();
        assert!(mine.iter().all(|&id| t.0.idx(id).is_some()) && t.n(0, "Mountain") == 3, "{card}: {:#?}", t.0.log);
        if card != "Crippling Fear" && card != "Fiery Encore" && card != "Abrade" { assert_eq!(t.0.pl[0].hand.len(), 1, "{card}: {:#?}", t.0.log) }
    }
}
#[test]
fn enter_triggers_spare_ones_own() {
    for card in ["Loran of the Third Path", "Angel of the Ruins", "Duplicant", "Dawnbringer Cleric", "Aether Channeler", "The Mightstone and Weakstone", "Munitions Expert"] {
        let mut t = at("lathliss", &[], 0);
        let mine: Vec<u32> = ["Scourge of Valkas", "Boggart Shenanigans"].iter().map(|n| t.put(0, n, 1)).collect();
        let c = t.c(card);
        t.0.enter(c, 0, 0, 0, false, false, None);
        t.0.settle();
        assert!(mine.iter().all(|&id| t.0.idx(id).is_some()) && t.n(0, card) == 1, "{card}: {:#?}", t.0.log);
    }
}
/// It loses the game for its controller at the next upkeep.
#[test]
fn a_burden_is_worth_a_removal_spell() {
    let mut t = at("irenicus", &["Plains"], 1);
    let id = t.put(0, "Archfiend of the Dross", 1);
    let i = t.0.idx(id).unwrap();
    t.0.bf[i].charge = 1;
    t.0.bf[i].tapped = true;
    t.hand(0, "Swords to Plowshares");
    turn(&mut t);
    assert!(t.0.idx(id).is_none(), "{:#?}", t.0.log);
}
#[test]
fn burn_kills_what_is_borrowed() {
    let (mut t, id) = visited("zaffai", &["Mountain"], 7);
    t.hand(0, "Fiery Fall");
    turn(&mut t);
    assert!(t.0.idx(id).is_none() && t.life(2) + t.life(3) == 75, "{:#?}", t.0.log);
}
#[test]
fn rather_gone_than_somebody_elses_for_good() {
    for grasp in [true, false] {
        let mut t = at("satya", &["Island"], 5);
        t.0.pl[0].energy = 12;
        let id = t.put(1, "Ghalta, Primal Hunger", 1);
        t.put(1, "Swamp", 2);
        if grasp { t.hand(1, "Infernal Grasp") }
        t.hand(0, "Confiscation Coup");
        t.cast(0);
        t.0.settle();
        assert_eq!((t.0.idx(id).is_none(), t.n(0, "Ghalta, Primal Hunger")), (grasp, !grasp as usize), "{:#?}", t.0.log);
    }
}

/// "Gain control of target creature" of the converted cards: also of one that is only borrowed, but not of one that goes on round the table.
#[test]
fn what_is_borrowed_can_be_kept() {
    let fx: &'static [Fx] = Vec::leak(serde_json::from_str(r#"[{"do": "take_over", "f": "creature"}]"#).unwrap());
    for name in ["Scourge of Valkas", ALEXIOS] {
        let mut t = at("satya", &[], 0);
        t.0.pl[1].cmd_zone = false;
        let (id, small) = (t.put(1, name, 1), t.put(2, "Servo", 1));
        let i = t.0.idx(id).unwrap();
        t.0.claim(i, 0, true);
        let mut c = t.0.ctx(0, t.0.card_view(t.c("Confiscation Coup"), 0));
        t.0.run(fx, &mut c);
        let side = |id| t.0.side(t.0.idx(id).unwrap());
        assert_eq!((side(id), side(small)), if name == ALEXIOS { (1, 0) } else { (0, 2) }, "{:#?}", t.0.log);
    }
}
/// What `aim` does to a target is as bad for a borrowed creature's owner, and as good.
#[test]
fn converted_effects_know_whose_creature_it_is() {
    let harm: &'static [Fx] = Vec::leak(serde_json::from_str(r#"[{"do": "aim", "f": "creature", "fx": [{"do": "remove", "how": "exile", "to": "it"}]}]"#).unwrap());
    let help: &'static [Fx] = Vec::leak(serde_json::from_str(r#"[{"do": "aim", "f": "creature", "own": true, "fx": [{"do": "counters", "n": 3, "to": "it"}]}]"#).unwrap());
    for bad in [true, false] {
        let mut t = at("satya", &[], 0);
        let (id, mine) = (t.put(1, "Scourge of Valkas", 1), t.put(0, "Dragonlord's Servant", 1));
        let i = t.0.idx(id).unwrap();
        t.0.claim(i, 0, true);
        t.0.phase = Phase::Main2;
        let mut c = t.0.ctx(0, t.0.card_view(t.c("Confiscation Coup"), 0));
        t.0.run(if bad { harm } else { help }, &mut c);
        t.0.refresh();
        assert_eq!((t.0.idx(id).is_none(), t.0.idx(mine).map(|i| t.0.bf[i].counters)), (bad, Some(if bad { 0 } else { 3 })), "{:#?}", t.0.log);
    }
}

// ---- a person may aim at anything the card allows
#[test]
fn a_person_may_remove_its_own() {
    for card in ["Swords to Plowshares", "Path to Exile"] {
        let t = other("giada", "Exile which", &["Scourge of Valkas"], |t| {
            t.put(0, "Plains", 1);
            t.put(0, "Scourge of Valkas", 1);
            t.put(1, "Dragonlord's Servant", 1);
            t.hand(0, card);
            t.cast(0);
        });
        assert_eq!((t.n(0, "Scourge of Valkas"), t.n(1, "Dragonlord's Servant")), (0, 1));
    }
}
#[test]
fn a_person_may_cast_it_with_only_its_own_creatures_there() {
    let mut t = at("giada", &["Plains"], 1);
    t.put(0, "Scourge of Valkas", 1);
    t.hand(0, "Swords to Plowshares");
    let a = Action::Cast(From::Hand(0), 0);
    assert!(!t.0.legal(0, a));
    t.0.human = Some(Box::new(Human::new(0, vec![])));
    assert!(t.0.legal(0, a));
}
#[test]
fn up_to_one_target_can_be_none() {
    let mut t = at("brago", &[], 0);
    t.put(0, "Sol Ring", 1);
    t.0.human = Some(Box::new(Human::new(0, vec![])));
    let c = t.c("Loran of the Third Path");
    t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.settle();
    let Some(Ask::Pick { options, hint, .. }) = t.0.human.as_ref().unwrap().ask.clone() else { panic!("not asked") };
    assert_eq!((options.len(), hint), (2, vec![1]));
}
#[test]
fn a_person_may_help_others() {
    let t = other("ghalta", "gets the ability", &["Dragonlord's Servant"], |t| {
        t.put(0, "Forest", 4);
        let id = t.put(0, "Rogue's Passage", 1);
        t.put(0, "Rotting Regisaur", 1);
        t.put(1, "Dragonlord's Servant", 1);
        t.0.act(0, Action::Ability(id, 0, 0));
    });
    assert!(t.0.bf.iter().any(|m| m.ctrl == 1 && m.kw & UNBLOCKABLE != 0));
}
#[test]
fn alexios_cant_be_exploited() {
    let (mut t, id) = visited("sidisi", &[], 0);
    let c = t.c("Sidisi, Undead Vizier");
    t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.settle();
    assert!(t.0.idx(id).is_some() && t.0.pl[0].hand.len() <= 1 && !t.0.log.as_ref().unwrap().iter().any(|l| l.contains("sacrifices Alexios")), "{:#?}", t.0.log);
}

// ---- beside Ivy, and with her cards
const IVY: &str = "Ivy, Gleeful Spellthief";

/// He fights first; the removal isn't copied for her, also where its target or its mode is chosen as it is cast.
#[test]
fn alexios_goes_and_ivy_stays() {
    for (card, land) in [("Swords to Plowshares", "Plains"), ("Terminate", "Mountain"), ("Rapid Hybridization", "Island"), ("Bedevil", "Swamp"), ("Fateful Absence", "Plains")] {
        let (mut t, id) = visited("ivy", &[land, "Swamp"], 2);
        t.0.pl[0].cmd_zone = false;
        let i = t.put(0, IVY, 1);
        t.hand(0, card);
        turn(&mut t);
        assert!(t.0.idx(id).is_none() && t.0.idx(i).is_some(), "{card}: {:#?}", t.0.log);
        // (Ivy may go for his owner)
        assert!(t.life(1) >= 38 && t.life(2) + t.life(3) <= 75, "{card}: {:#?}", t.0.log);
    }
}
/// "Choose one", and each of them harms: nothing for her either, and nothing to aim at one's own.
#[test]
fn a_choice_of_harm_is_harm() {
    let mut t = at("ivy", &["Mountain"], 2);
    t.0.pl[0].cmd_zone = false;
    let (i, mine) = (t.put(0, IVY, 1), t.put(0, "Trygon Predator", 1));
    t.hand(0, "Abrade");
    t.0.phase = Phase::Main2;
    t.0.main_phase();
    assert!(t.0.idx(i).is_some() && t.0.idx(mine).is_some() && t.0.pl[0].hand.len() == 1, "{:#?}", t.0.log);
    let e = t.put(1, "Trygon Predator", 1);
    assert!(t.0.cast_at(0, 0, e));
    assert!(t.0.idx(i).is_some() && t.0.idx(e).is_none(), "{:#?}", t.0.log);
}
/// Somebody else's Ivy, borrowed for the turn: she fights, and then a copy of the removal is for her.
#[test]
fn a_borrowed_ivy_gets_the_copy() {
    let mut t = at("ivy", &["Plains"], 2);
    for q in 0..2 { t.0.pl[q].cmd_zone = false }
    let (i, e) = (t.put(1, IVY, 1), t.put(2, "Scourge of Valkas", 1));
    let k = t.0.idx(i).unwrap();
    t.0.claim(k, 0, true);
    t.0.bf[k].sick = false;
    t.0.phase = Phase::Main2;
    t.hand(0, "Swords to Plowshares");
    assert!(t.0.cast_at(0, 0, e));
    assert!(t.0.idx(i).is_none() && t.0.idx(e).is_none(), "{:#?}", t.0.log);
}
/// Its own enchantments are no reason to cast the Charm, for a person they are targets.
#[test]
fn the_charm_spares_ones_own_enchantments() {
    let mut t = at("ivy", &["Breeding Pool"], 2);
    t.0.pl[0].cmd_zone = false;
    let mine = t.put(0, "Boggart Shenanigans", 1);
    t.hand(0, "Quandrix Charm");
    let a = Action::At(From::Hand(0), 1, mine);
    assert!(!t.0.legal(0, a));
    t.0.phase = Phase::Main2;
    t.0.main_phase();
    assert!(t.0.idx(mine).is_some(), "{:#?}", t.0.log);
    t.0.human = Some(Box::new(Human::new(0, vec![])));
    assert!(t.0.legal(0, a));
}
/// What a removed creature would have become counts for whom it works, not for who controls it now.
#[test]
fn growth_is_its_owners() {
    for lent in [false, true] {
        let mut t = at("giada", &["Plains"], 2);
        let id = t.put(lent as u8, "Light-Paws, Emperor's Voice", 1);
        let i = t.0.idx(id).unwrap();
        t.0.claim(i, !lent as u8, true);
        t.hand(0, "Swords to Plowshares");
        let mut g = t.0.shallow();
        let i = g.idx(id).unwrap();
        g.bf.remove(i);
        let w = t.0.weights(0);
        assert_eq!(t.0.growth_stopped(0, Action::Cast(From::Hand(0), 0), &g, &w) > 0.0, lent);
    }
}
/// A planeswalker that could send him home at once: he fights before that.
#[test]
fn a_planeswalker_waits_for_his_attack() {
    let (mut t, id) = visited("brago", &["Plains", "Island"], 2);
    t.0.pl[0].cmd_zone = false;
    t.hand(0, "Teferi, Time Raveler");
    turn(&mut t);
    assert_eq!((t.life(1), t.life(2) + t.life(3), t.n(0, "Teferi, Time Raveler")), (40, 75, 1), "{:#?}", t.0.log);
    assert!(t.0.idx(id).is_none(), "{:#?}", t.0.log);
}
/// The same for an ability that returns one's own creature (that is, the one that is borrowed) to its owner's hand.
#[test]
fn a_return_waits_for_his_attack() {
    let (mut t, id) = visited("brago", &["Plains", "Island"], 2);
    t.0.pl[0].cmd_zone = false;
    let k = t.put(0, "Dour Port-Mage", 1);
    turn(&mut t);
    assert_eq!((t.life(1), t.life(2) + t.life(3)), (40, 75), "{:#?}", t.0.log);
    assert!(t.0.idx(id).is_none() && t.0.idx(k).is_some(), "{:#?}", t.0.log);
}
/// A spell whose target is chosen as it is cast is kept for after the attack like any other.
#[test]
fn what_waits_is_known_with_its_target() {
    let (mut t, _) = visited("ivy", &["Island"], 3);
    t.0.pl[0].cmd_zone = false;
    t.hand(0, "Imprisoned in the Moon");
    let c = *t.0.pl[0].hand.last().unwrap();
    assert!(t.0.aims_first(0, false));
    t.0.phase = Phase::Main1;
    t.0.main_phase();
    assert!(t.0.awaits == Some(c) && t.0.pl[0].hand.len() == 1, "{:#?}", t.0.log);
}

// ---- the most played cards (src/staples.rs), which were mapped before this rule
/// Player 0 plays the cards of a file of the staples; Alexios is player 1's and visits.
fn visited_there(file: &str, lands: &[&str], n: usize) -> (T, u32) {
    static D: std::sync::OnceLock<Vec<(&str, Db)>> = std::sync::OnceLock::new();
    let load = |name: &'static str, text: &str| (name, Db::load_with(".", &["alexios".into(), "sai".into(), "gisa".into()], vec![("staples".into(), text.into())]).unwrap());
    let all = D.get_or_init(|| vec![load("guest", include_str!("staples_guest.json")), load("arms", include_str!("staples_arms.json")), load("events", include_str!("staples_events.json"))]);
    let db = &all.iter().find(|x| x.0 == file).unwrap().1;
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("staples"), k("alexios"), k("sai"), k("gisa")], 7));
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    for q in 0..4 { t.0.pl[q].library = vec![t.c("Mountain"); 30] }
    for l in lands { t.put(0, l, n); }
    t.0.log = Some(vec![]);
    let id = t.put(1, ALEXIOS, 1);
    t.0.active = 0;
    t.0.begin_turn();
    assert_eq!(t.0.side(t.0.idx(id).unwrap()), 1);
    (t, id)
}
#[test]
fn staples_remove_him_after_his_attack() {
    for (file, card, lands) in [("guest", "Deadly Rollick", ["Swamp", "Swamp"]), ("guest", "Snuff Out", ["Swamp", "Swamp"]), ("arms", "Chain of Vapor", ["Island", "Island"]), ("events", "Grim Hireling", ["Swamp", "Swamp"])] {
        let (mut t, id) = visited_there(file, &lands, 2);
        if card == "Grim Hireling" { let h = t.put(0, card, 1); let i = t.0.idx(h).unwrap(); t.0.bf[i].tapped = true; t.put(0, "Treasure", 6); } else { t.hand(0, card) }
        turn(&mut t);
        assert!(t.0.idx(id).is_none(), "{card}: {:#?}", t.0.log);
        assert_eq!((t.life(1), t.life(2) + t.life(3)), (40, 75), "{card}: {:#?}", t.0.log);
    }
}
/// With only one's own there none of them is cast; a person may.
#[test]
fn staples_spare_ones_own() {
    for (file, card, own, lands) in [("guest", "Deadly Rollick", "Llanowar Elves", ["Swamp", "Swamp"]), ("guest", "Snuff Out", "Llanowar Elves", ["Swamp", "Swamp"]), ("guest", "Force of Vigor", "Sol Ring", ["Forest", "Forest"]), ("arms", "Chain of Vapor", "Sol Ring", ["Island", "Island"])] {
        let (mut t, id) = visited_there(file, &lands, 2);
        let i = t.0.idx(id).unwrap();
        t.0.bf.remove(i);
        t.put(0, own, 1);
        t.hand(0, card);
        assert!(!t.0.actions_of(0, false, true).iter().any(|a| a.cast().is_some()), "{card}");
        turn(&mut t);
        assert_eq!((t.n(0, own), t.0.pl[0].hand.len() > 0), (1, true), "{card}: {:#?}", t.0.log);
        t.0.human = Some(Box::new(Human::new(0, vec![])));
        t.0.active = 0;
        for m in &mut t.0.bf { m.tapped = false }
        assert!(t.0.actions_of(0, false, true).iter().any(|a| a.cast().is_some()), "{card}: a person may aim at its own");
    }
}
/// Hullbreaker Horror returns what is borrowed only once it has fought, and rather that than one's own.
#[test]
fn the_horror_returns_him_after_the_attack() {
    for (phase, gone) in [(Phase::Main1, false), (Phase::Main2, true)] {
        let (mut t, id) = visited_there("arms", &["Island"], 3);
        t.put(0, "Hullbreaker Horror", 1);
        t.0.phase = phase;
        t.hand(0, "Sol Ring");
        let k = t.0.pl[0].hand.iter().position(|&c| t.0.def(c).name == "Sol Ring").unwrap();
        t.0.act(0, Action::Cast(From::Hand(k), 0));
        assert_eq!((t.0.idx(id).is_none(), t.n(0, "Hullbreaker Horror")), (gone, 1), "{:#?}", t.0.log);
    }
}
/// A creature type is named: a borrowed Human counts among the others' creatures.
#[test]
fn a_type_that_stays_isnt_his() {
    let (mut t, id) = visited_there("arms", &["Swamp"], 8);
    t.put(0, "Serra Angel", 1);
    t.0.phase = Phase::Main2;
    t.hand(0, "Kindred Dominance");
    let k = t.0.pl[0].hand.iter().position(|&c| t.0.def(c).name == "Kindred Dominance").unwrap();
    t.0.act(0, Action::Cast(From::Hand(k), 0));
    assert_eq!((t.0.idx(id).is_none(), t.n(0, "Serra Angel")), (true, 1), "{:#?}", t.0.log);
}
/// Equipment that protects for nothing stays with one's own at the end of the turn, not with him, who goes on to the next player with it.
#[test]
fn greaves_arent_left_on_him() {
    let (mut t, id) = visited("shigeki", &["Forest"], 1);
    let elf = t.put(0, "Llanowar Elves", 1);
    let g = t.put(0, "Lightning Greaves", 1);
    t.0.phase = Phase::Main2;
    turn(&mut t);
    let on = t.0.bf[t.0.idx(g).unwrap()].attached;
    assert_eq!((on, t.0.idx(id).is_some()), (elf, true), "{:#?}", t.0.log);
}
