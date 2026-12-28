//! Faults that a comparison with another engine found: sacrifices that don't happen, a planeswalker before combat, growth to come, a spell that
//! costs nothing, mana for some spells only.
use super::*;

const ALEXIOS: &str = "Alexios, Deimos of Kosmos";
const SIDISI: &str = "Sidisi, Undead Vizier";
const JESKA: &str = "Jeska, Thrice Reborn";
const PAWS: &str = "Light-Paws, Emperor's Voice";
const GIADA: &str = "Giada, Font of Hope";
const SERVO: &str = "Servo";

fn of(deck: &str, land: &str, n: usize) -> T {
    let mut t = T::of(deck);
    t.0.pl[0].hand.clear();
    (t.0.pl[0].cmd_zone, t.0.pl[0].land_drops) = (false, 0);
    if n > 0 { t.put(0, land, n); }
    t.0.log = Some(vec![]);
    t
}
fn said(t: &T, what: &str) -> usize { t.0.log.as_ref().unwrap().iter().filter(|l| l.contains(what)).count() }
fn held(t: &T, name: &str) -> bool { t.0.pl[0].hand.contains(&t.c(name)) }
fn wear(t: &mut T, name: &str, on: u32) {
    let e = t.put(0, name, 1);
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].attached = on;
    t.0.refresh();
}

#[test]
fn exploit_pays_only_for_a_creature_that_really_goes() {
    // with somebody else to sacrifice, and without
    for small in [true, false] {
        let mut t = of("sidisi", "Swamp", 5);
        t.put(0, ALEXIOS, 1);
        if small { t.put(0, SERVO, 1); }
        let demon = t.c("Gray Merchant of Asphodel");
        let swamp = t.c("Swamp");
        t.0.pl[0].library = vec![swamp; 40];
        t.0.pl[0].library.push(demon);
        t.0.pl[0].cmd_zone = true;
        t.0.act(0, Action::Cast(From::Cmd, 0));
        assert_eq!((t.n(0, ALEXIOS), said(&t, "sacrifices Alexios")), (1, 0));
        let gone = t.n(0, SIDISI) == 0 || small && t.n(0, SERVO) == 0;
        assert_eq!(t.0.pl[0].hand.len(), gone as usize, "a card is found for a creature, and only for one");
        if small { assert!(gone) }
    }
}
#[test]
fn who_cant_be_sacrificed_pays_for_nothing() {
    // as a cost
    let mut t = of("hapatra", "Swamp", 2);
    t.put(0, ALEXIOS, 1);
    t.hand(0, "Plumb the Forbidden");
    let x = |n| Action::Cast(From::Hand(0), n);
    assert_eq!((t.0.legal(0, x(0)), t.0.legal(0, x(1))), (true, false));
    t.put(0, SERVO, 1);
    assert_eq!((t.0.legal(0, x(1)), t.0.legal(0, x(2))), (true, false));
    t.0.act(0, x(1));
    assert_eq!((t.n(0, ALEXIOS), t.n(0, SERVO), t.0.pl[0].hand.len()), (1, 0, 2));
    // itself, for what it brings
    for suit in [false, true] {
        let mut t = of("sephiroth", "Mountain", 0);
        let e = t.put(0, "Rotisserie Elemental", 1);
        if suit { wear(&mut t, "Assault Suit", e) }
        let n = t.0.pl[0].library.len();
        t.hit(&[(e, 1)]);
        if suit { assert_eq!((t.n(0, "Rotisserie Elemental"), t.0.pl[0].library.len()), (1, n)) }
        assert_eq!(t.n(0, "Rotisserie Elemental") == 1, t.0.pl[0].library.len() == n);
    }
}
#[test]
fn the_greatest_creature_stays_and_no_smaller_one_goes_for_it() {
    let mut t = of("gisa", "Swamp", 3);
    let a = t.put(1, ALEXIOS, 1);
    t.put(1, SERVO, 1);
    t.hand(0, "Consumed by Greed");
    t.cast(0);
    assert_eq!((t.0.idx(a).is_some(), t.n(1, SERVO), said(&t, "sacrifices")), (true, 1, 0));
    // as strong as the greatest: that one goes
    let d = t.put(1, "Leyline Tyrant", 1);
    t.put(0, "Swamp", 3);
    t.hand(0, "Consumed by Greed");
    t.0.act(0, Action::Cast(From::Hand(t.0.pl[0].hand.len() - 1), 0));
    assert_eq!((t.0.idx(a).is_some(), t.0.idx(d).is_some()), (true, false));
}
#[test]
fn jeska_is_cast_for_the_attack_that_she_makes_deadly() {
    let mut t = of("alexios", "Mountain", 3);
    let a = t.put(0, ALEXIOS, 1);
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].counters = 4;
    // opponents worth taking out, who can't block now
    for p in 1..4 {
        t.put(p, "Mountain", 5);
        let d = t.put(p, "Leyline Tyrant", 1);
        let i = t.0.idx(d).unwrap();
        t.0.bf[i].tapped = true;
    }
    t.0.refresh();
    // (cast once: she enters with one loyalty)
    t.0.pl[0].tax = 2;
    t.hand(0, JESKA);
    t.hand(0, "Latulla's Orders");
    t.0.main_phase();
    assert_eq!(t.n(0, JESKA), 1);
    assert_eq!(t.0.combat_times(a, Some(1)), 3);
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert_eq!((1..4).filter(|&p| !t.0.pl[p].alive).count(), 1);
}
#[test]
fn removal_goes_to_the_commander_that_would_grow() {
    let mut t = of("giada", "Plains", 3);
    let l = t.put(1, PAWS, 1);
    for n in ["Grasp of Fate", "Arcane Signet", "Segovian Angel"] { t.hand(0, n) }
    t.0.main_phase();
    assert!(t.0.idx(l).is_none());
}
#[test]
fn frantic_search_comes_before_what_taps_the_lands() {
    for lands in [2, 3] {
        let mut t = of("kastral", "Island", lands);
        t.put(0, "Sol Ring", 1);
        for n in ["Frantic Search", "Island", "Island", "Arcane Signet"] { t.hand(0, n) }
        t.0.main_phase();
        assert_eq!(held(&t, "Frantic Search"), lands < 3, "{lands}");
    }
}
#[test]
fn frantic_search_is_paid_with_the_lands_that_it_untaps() {
    let mut t = of("kastral", "Island", 3);
    let ring = t.put(0, "Sol Ring", 1);
    t.hand(0, "Frantic Search");
    let mana = t.0.mana_available(0);
    t.cast(0);
    assert!(!t.0.bf[t.0.idx(ring).unwrap()].tapped);
    assert_eq!(t.0.mana_available(0), mana);
}
#[test]
fn hermes_comes_before_the_spell_that_costs_nothing() {
    // with mana for both she makes a Bird of it; else the search comes first, and the mana for her is still there
    for (lands, birds) in [(7, 1), (4, 0)] {
        let mut t = of("hermes", "Island", lands);
        t.0.pl[0].cmd_zone = true;
        t.0.pl[0].library = vec![t.c("Island"); 40];
        for n in ["Frantic Search", "Island", "Island"] { t.hand(0, n) }
        t.0.main_phase();
        assert!(!held(&t, "Frantic Search"), "{lands}");
        assert_eq!((t.n(0, "Hermes, Overseer of Elpis"), t.n(0, "Bird 1/1")), (1, birds), "{lands}");
    }
}
#[test]
fn mana_for_angels_pays_for_the_angel_after_the_attack() {
    let mut t = of("giada", "Plains", 3);
    let g = t.put(0, GIADA, 1);
    t.hand(0, "Youthful Valkyrie");
    t.hand(0, "Metallic Mimic");
    // two and two: with the lands alone only one of them
    t.0.main_phase();
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    t.0.phase = Phase::Main2;
    t.0.main_phase();
    assert_eq!((t.n(0, "Youthful Valkyrie"), t.n(0, "Metallic Mimic")), (1, 1));
    assert!(t.0.bf[t.0.idx(g).unwrap()].tapped);
    assert!((1..4).any(|p| t.life(p) < 40), "she attacked first");
    // nothing else to pay for: she stays untapped to block
    let mut t = of("giada", "Plains", 3);
    let g = t.put(0, GIADA, 1);
    t.hand(0, "Youthful Valkyrie");
    t.0.phase = Phase::Main2;
    t.cast(0);
    assert!(!t.0.bf[t.0.idx(g).unwrap()].tapped);
}
#[test]
fn an_angel_that_makes_the_attack_bigger_comes_before_it() {
    for tome in [false, true] {
        let mut t = of("giada", "Plains", 5);
        let g = t.put(0, GIADA, 1);
        for _ in 0..3 { t.put(0, "Youthful Valkyrie", 1); }
        t.hand(0, "Lyra Dawnbringer");
        if tome {
            let b = t.put(0, "Tome of Legends", 1);
            let i = t.0.idx(b).unwrap();
            t.0.bf[i].charge = 2;
        }
        t.0.main_phase();
        assert_eq!(t.n(0, "Lyra Dawnbringer"), 1, "{tome}");
        assert!(!t.0.bf[t.0.idx(g).unwrap()].tapped);
    }
}
#[test]
fn a_goaded_alexios_may_attack_who_goaded_him_if_nobody_else_is_left() {
    // his owner has a planeswalker, but is no player whom he can attack
    let mut t = of("alexios", "Mountain", 0);
    t.0.pl[3].alive = false;
    let a = t.0.enter(t.c(ALEXIOS), 1, 0, 1, false, false, None);
    let j = t.put(1, "Karn, the Great Creator", 1);
    t.0.drop_triggers();
    let i = t.0.idx(a).unwrap();
    (t.0.bf[i].sick, t.0.bf[i].goaded) = (false, 4);
    let k = t.0.idx(j).unwrap();
    t.0.bf[k].charge = 3;
    t.0.refresh();
    let to = |t: &T| t.0.attack_targets(&t.0.bf[t.0.idx(a).unwrap()]);
    assert_eq!(to(&t), [crate::human::WALKER + j, 2]);
    assert_eq!(t.0.settled(vec![(a, 2)]), [(a, 2)]);
    // with another player there he must go for that one
    t.0.pl[3].alive = true;
    assert_eq!(to(&t), [3]);
    for q in [1, 2] { assert_eq!(t.0.settled(vec![(a, q)]), [(a, 3)]) }
}
#[test]
fn a_goaded_alexios_may_attack_a_planeswalker_of_his_owner() {
    // seed 1008 with random answers: only his owner is left, and has one
    let mut t = of("alexios", "Mountain", 0);
    for p in [2, 3] { t.0.pl[p].alive = false }
    let a = t.0.enter(t.c(ALEXIOS), 1, 0, 1, false, false, None);
    let j = t.put(1, "Karn, the Great Creator", 1);
    t.0.drop_triggers();
    let i = t.0.idx(a).unwrap();
    (t.0.bf[i].sick, t.0.bf[i].goaded) = (false, 2);
    let k = t.0.idx(j).unwrap();
    t.0.bf[k].charge = 3;
    t.0.refresh();
    let m = &t.0.bf[t.0.idx(a).unwrap()];
    assert_eq!(t.0.attack_targets(m), [crate::human::WALKER + j]);
}
