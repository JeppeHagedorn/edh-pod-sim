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

/// Every filter that says "opp" is about a card that says so too.
#[test]
fn no_target_is_narrower_than_the_card() {
    fn all<'a>(fx: &'a [Fx], out: &mut Vec<&'a Filter>) {
        for f in fx {
            match f {
                Fx::Remove { to: Sel::Target(f), .. } | Fx::Damage { to: Sel::Target(f), .. } | Fx::Tap { to: Sel::Target(f) } | Fx::Pump { to: Sel::Target(f), .. } | Fx::RemoveMany { f, .. } | Fx::CantBlock { f, .. }
                    | Fx::ShuffleAway { f } | Fx::Rift { f } | Fx::DiscardBolt { to: Sel::Target(f) } | Fx::BecomeType { to: Sel::Target(f), .. } | Fx::PumpAttacker { f, .. } | Fx::Regenerate { f } | Fx::GrowOne { f } | Fx::Untap { to: Sel::Target(f) }
                    | Fx::Counters { to: Sel::Target(f), .. } | Fx::KeywordCounter { to: Sel::Target(f), .. } | Fx::Detain { to: Sel::Target(f) } | Fx::Double { to: Sel::Target(f) } | Fx::Protection { to: Sel::Target(f) } | Fx::ProtectionFrom { f, .. }
                    | Fx::Steal { f } | Fx::Borrow { f } | Fx::Hostage { f } | Fx::Wane { f, .. } | Fx::Fasten { f } | Fx::Strip { f } | Fx::Freeze { f } | Fx::Shrink { f } | Fx::StunTarget { f } | Fx::Shelter { f, .. } | Fx::Duplicate { f, .. } => out.push(f),
                Fx::Aim { f, fx, .. } | Fx::AimTrick { f, fx } | Fx::Mark { f, fx, .. } => { out.push(f); all(fx, out) }
                Fx::If { then, other, .. } => { all(then, out); all(other, out) }
                Fx::Choose { of, .. } | Fx::ChooseAny { of } | Fx::ChooseTwo { of } => for o in of { all(o, out) },
                Fx::As { fx, .. } | Fx::May { fx } | Fx::SacSelfThen { then: fx } => all(fx, out),
                _ => {}
            }
        }
    }
    for c in db().cards.iter().filter(|c| !c.token && !c.text.is_empty()) {
        let mut v = vec![];
        let r = &c.r;
        for fx in [&r.spell, &r.cycle_do].into_iter().chain(&r.pick_one).chain(r.spree.iter().map(|m| &m.fx)).chain(r.act.iter().map(|a| &a.fx)).chain(r.trig.iter().map(|t| &t.fx)) { all(fx, &mut v) }
        let t = c.text.split(" // ").next().unwrap().to_lowercase();
        for f in v.into_iter().flat_map(|f| &f.0) {
            assert!(f.who != Who::Opp || ["opponent", "don't control", "attacking you"].iter().any(|w| t.contains(w)), "{}: opponents' only", c.name);
            assert!(f.who != Who::You || t.contains("you control") || t.contains("return a land"), "{}: its own only", c.name);
        }
    }
}

#[test]
fn alexios_attacks_first_and_then_he_is_removed() {
    for (deck, card, lands) in [("sidisi", "Infernal Grasp", ["Swamp", "Swamp"]), ("giada", "Swords to Plowshares", ["Plains", "Plains"]), ("magar", "Terminate", ["Swamp", "Mountain"]), ("sephiroth", "Stroke of Midnight", ["Plains", "Plains"]),
        ("sidisi", "Bone Shards", ["Swamp", "Swamp"]), ("magar", "Bedevil", ["Swamp", "Mountain"]), ("lathliss", "Chaos Warp", ["Mountain", "Mountain"]), ("hermes", "Rapid Hybridization", ["Island", "Island"])] {
        let (mut t, id) = visited(deck, &lands, 3);
        t.0.pl[0].cmd_zone = false;
        t.hand(0, card);
        if card == "Bone Shards" { t.put(0, "Servo", 1); }
        turn(&mut t);
        assert!(t.0.idx(id).is_none(), "{card}: {:#?}", t.0.log);
        assert_eq!((t.life(1), t.life(2) + t.life(3)), (40, 75), "{card}: {:#?}", t.0.log);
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
        "Thraben Charm", "Wear Down", "Bone Shards", "Dismember", "Long Goodbye", "Fiery Fall", "Fiery Encore", "Cast into the Fire", "Untimely Malfunction", "Siege Smash", "Destroy Evil", "Valorous Stance", "Crippling Fear"] {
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
