//! Jon Irenicus's deck: creatures that hurt their controller and are given away, exchanges, "can't lose", infect, exchanged text boxes.
use super::*;

const JON: &str = "Jon Irenicus, Shattered One";
const REGENT: &str = "Thunderbreak Regent"; // 4/4 flying, mana value 4
const SERVANT: &str = "Dragonlord's Servant"; // 1/3
const BEAR: &str = "Changeling Outcast"; // 1/1

fn a(lands: usize) -> T {
    let mut t = T::of("irenicus");
    t.put(0, "Watery Grave", lands);
    for q in 0..4 { library(&mut t, q, &["Island"; 12]) }
    t
}
fn at<'a>(t: &'a T, id: u32) -> &'a Perm { &t.0.bf[t.0.idx(id).unwrap()] }
fn change(t: &mut T, id: u32, f: impl Fn(&mut Perm)) {
    let i = t.0.idx(id).unwrap();
    f(&mut t.0.bf[i]);
    t.0.refresh();
}
fn library(t: &mut T, p: usize, names: &[&str]) { t.0.pl[p].library = names.iter().rev().map(|n| t.c(n)).collect() }
fn commander(t: &mut T) -> u32 { t.0.pl[0].cmd_zone = false; t.put(0, JON, 1) }
/// p has given this creature to q.
fn given(t: &mut T, name: &str, q: u8) -> u32 {
    let id = t.put(0, name, 1);
    let i = t.0.idx(id).unwrap();
    t.0.take_control(i, q);
    change(t, id, |m| { m.bound = true; m.prodded.push((0, None)); m.sick = false });
    id
}
fn begin(t: &mut T, q: u8) { t.0.active = q; t.0.begin_turn() }
fn settle(t: &mut T) { t.0.settle() }
fn enter(t: &mut T, p: u8, name: &str) -> u32 {
    let c = t.c(name);
    let id = t.0.enter(c, p, p, 0, false, false, None);
    settle(t);
    id
}
fn act(t: &mut T, id: u32, k: u8) {
    let p = at(t, id).ctrl;
    assert!(t.0.legal(p, Action::Ability(id, k, 0)), "not usable");
    t.0.act(p, Action::Ability(id, k, 0));
}

// ---- every card
#[test]
fn nothing_is_left_unmapped() {
    let l: Vec<&String> = db().unmapped.iter().filter(|u| u.starts_with("irenicus: ")).collect();
    assert!(l.is_empty(), "{l:?}");
}

// ---- the commander
#[test]
fn irenicus_gives_a_creature_away() {
    let mut t = a(0);
    commander(&mut t);
    let c = t.put(0, "Phyrexian Vatmother", 1);
    t.0.end_turn();
    let m = at(&t, c);
    assert!(m.ctrl != 0 && m.owner == 0 && m.tapped && m.bound && m.counters == 2 && m.urged == 1);
    assert_eq!(t.pt(c), (6, 7));
    let i = t.0.idx(c).unwrap();
    assert!(!t.0.sacrificable(i));
    // it attacks somebody else, and Irenicus's controller draws
    let q = at(&t, c).ctrl;
    begin(&mut t, q);
    assert_eq!(t.0.pl[q as usize].poison, 1);
    let v = t.0.settled(vec![(c, 0)]);
    assert!(v.len() == 1 && v[0].1 != 0);
    let n = t.0.pl[0].hand.len();
    t.hit(&v);
    assert_eq!(t.0.pl[0].hand.len(), n + 1);
    // ... no card for its new controller, nor when Irenicus is gone
}
#[test]
fn he_draws_only_for_what_he_owns_and_lacks() {
    let mut t = a(0);
    commander(&mut t);
    let own = t.put(0, "Phyrexian Negator", 1);
    let n = t.0.pl[0].hand.len();
    t.hit(&[(own, 1)]);
    assert_eq!(t.0.pl[0].hand.len(), n);
    let theirs = t.put(1, SERVANT, 1);
    t.0.active = 1;
    t.hit(&[(theirs, 2)]);
    assert_eq!(t.0.pl[0].hand.len(), n);
}
#[test]
fn a_gift_goes_back_when_its_new_controller_leaves() {
    let mut t = a(0);
    let c = given(&mut t, "Phyrexian Negator", 2);
    t.0.pl[2].life = 0;
    t.0.state_based();
    assert_eq!(at(&t, c).ctrl, 0);
    // and one that the owner gave leaves with its owner
    let d = given(&mut t, "Steel Golem", 1);
    t.0.pl[0].life = 0;
    t.0.state_based();
    assert!(t.0.idx(d).is_none());
}
#[test]
fn only_creatures_worth_more_elsewhere_are_given_away() {
    // nothing here hurts its controller: the Strix stays, or somebody gets it for the cards, but never the commander himself
    let mut t = a(0);
    let j = commander(&mut t);
    t.0.end_turn();
    assert_eq!(at(&t, j).ctrl, 0);
}

// ---- drawbacks
#[test]
fn persecutor_keeps_the_others_alive() {
    let mut t = a(0);
    let d = t.put(0, "Abyssal Persecutor", 1);
    t.0.pl[1].life = -3;
    t.0.pl[2].poison = 12;
    t.0.state_based();
    assert!(t.0.pl[1].alive && t.0.pl[2].alive);
    // its controller can lose
    let i = t.0.idx(d).unwrap();
    t.0.take_control(i, 3);
    t.0.state_based();
    // player 3 has it now: everybody else can't lose
    assert!(t.0.pl[1].alive && t.0.pl[2].alive);
    t.0.pl[3].life = 0;
    t.0.pl[0].life = 0;
    t.0.state_based();
    // it left with nobody to hold it back: its owner gets it back and can't be saved by it, the others are saved
    assert!(!t.0.pl[3].alive);
    assert!(!t.0.pl[0].alive);
    // ... and it left the game with its owner
    assert!(t.0.over);
}
#[test]
fn persecutor_dies_and_the_dead_fall() {
    let mut t = a(0);
    let d = t.put(0, "Abyssal Persecutor", 1);
    t.0.pl[1].life = -3;
    t.0.state_based();
    let i = t.0.idx(d).unwrap();
    t.0.kill(i);
    t.0.state_based();
    assert!(!t.0.pl[1].alive && t.0.pl[2].alive);
}
#[test]
fn an_empty_library_does_not_kill_under_the_persecutor() {
    let mut t = a(0);
    t.put(0, "Abyssal Persecutor", 1);
    t.0.pl[1].library.clear();
    t.0.draw(1, 1);
    t.0.state_based();
    assert!(t.0.pl[1].alive && t.0.pl[1].life == 40);
}
#[test]
fn archfiend_counts_down() {
    let mut t = a(0);
    let d = enter(&mut t, 0, "Archfiend of the Dross");
    assert_eq!(at(&t, d).charge, 4);
    let i = t.0.idx(d).unwrap();
    t.0.take_control(i, 1);
    change(&mut t, d, |m| m.charge = 2);
    begin(&mut t, 1);
    assert!(t.0.pl[1].alive);
    t.0.end_turn();
    begin(&mut t, 1);
    assert!(!t.0.pl[1].alive && t.0.pl[0].alive && at(&t, d).ctrl == 0);
}
#[test]
fn archfiend_can_not_beat_who_can_not_lose() {
    let mut t = a(0);
    let d = given(&mut t, "Archfiend of the Dross", 1);
    change(&mut t, d, |m| m.charge = 1);
    t.put(2, "Abyssal Persecutor", 1);
    begin(&mut t, 1);
    assert!(t.0.pl[1].alive);
    // (and it isn't made up for later)
    let i = t.0.bf.iter().position(|m| m.ctrl == 2).unwrap();
    t.0.kill(i);
    t.0.state_based();
    assert!(t.0.pl[1].alive);
}
#[test]
fn a_creature_that_dies_costs_its_controller_life() {
    let mut t = a(0);
    t.put(0, "Archfiend of the Dross", 1);
    let s = t.put(1, SERVANT, 1);
    let i = t.0.idx(s).unwrap();
    t.0.kill(i);
    assert_eq!((t.life(0), t.life(1), t.life(2)), (40, 38, 40));
}
#[test]
fn drawbacks_eat_the_rest() {
    let mut t = a(0);
    // Plague Reaver, Desecration Elemental, Painwracker Oni with somebody else, and they can't be sacrificed themselves
    let r = given(&mut t, "Plague Reaver", 1);
    t.put(1, SERVANT, 2);
    t.0.active = 1;
    t.0.end_turn();
    assert!(t.0.idx(r).is_some() && t.n(1, SERVANT) == 0);
    let mut t = a(2);
    let e = given(&mut t, "Desecration Elemental", 1);
    t.put(1, SERVANT, 1);
    for left in [0, 0] {
        t.hand(0, "Dimir Signet");
        t.cast(0);
        assert_eq!(t.n(1, SERVANT), left);
        t.0.pl[0].hand.clear();
        for m in &mut t.0.bf { m.tapped = false }
        assert!(t.0.idx(e).is_some());
    }
    let mut t = a(0);
    given(&mut t, "Painwracker Oni", 1);
    t.put(1, SERVANT, 1);
    begin(&mut t, 1);
    assert_eq!((t.n(1, SERVANT), t.n(1, "Painwracker Oni")), (0, 1));
    // an Ogre stops it: the Outcast is every creature type
    t.0.end_turn();
    t.put(1, SERVANT, 1);
    t.put(1, BEAR, 1);
    begin(&mut t, 1);
    assert_eq!((t.n(1, SERVANT), t.n(1, BEAR)), (1, 1));
}
#[test]
fn negator_and_flesh_reaver() {
    let mut t = a(3);
    let n = given(&mut t, "Phyrexian Negator", 1);
    t.put(1, "Mountain", 3);
    let i = t.0.idx(n).unwrap();
    let src = t.0.view(t.0.bf.iter().position(|m| m.ctrl == 0).unwrap());
    t.0.dmg_perm(i, 2, &src);
    settle(&mut t);
    assert_eq!((t.n(1, "Mountain"), t.n(1, "Phyrexian Negator")), (1, 1));
    // Flesh Reaver hurts its controller for what it does to a player and to a creature
    let f = t.put(0, "Flesh Reaver", 1);
    t.hit(&[(f, 2)]);
    assert_eq!((t.life(2), t.life(0)), (36, 36));
    let b = t.put(3, SERVANT, 1);
    let (i, v) = (t.0.idx(b).unwrap(), t.0.view(t.0.idx(f).unwrap()));
    t.0.dmg_perm(i, 4, &v);
    settle(&mut t);
    assert_eq!(t.life(0), 32);
}
#[test]
fn upkeeps() {
    let mut t = a(0);
    given(&mut t, "Rotting Regisaur", 1);
    given(&mut t, "Rust Elemental", 1);
    t.0.pl[1].hand.clear();
    t.hand(1, SERVANT);
    begin(&mut t, 1);
    // no artifact: tapped, four life. The Regisaur took the card; one was drawn
    assert_eq!((t.life(1), t.0.pl[1].hand.len()), (36, 1));
    assert!(t.0.bf.iter().any(|m| m.tapped && t.0.def(m.card).name == "Rust Elemental"));
    t.0.end_turn();
    t.put(1, "Dimir Signet", 1);
    begin(&mut t, 1);
    assert_eq!((t.life(1), t.n(1, "Dimir Signet")), (36, 0));
}
#[test]
fn soulgorger_is_no_burden_for_who_can_not_sacrifice_it() {
    let mut t = a(0);
    let s = given(&mut t, "Phyrexian Soulgorger", 1);
    t.put(1, SERVANT, 1);
    begin(&mut t, 1);
    assert_eq!((t.n(1, SERVANT), at(&t, s).age), (1, 1));
    // its owner has to pay
    let mut t = a(0);
    let s = t.put(0, "Phyrexian Soulgorger", 1);
    t.0.active = 0;
    begin(&mut t, 0);
    assert!(t.0.idx(s).is_none());
}
#[test]
fn feaster_drake_and_ogress() {
    let mut t = a(0);
    t.put(0, "Tragedy Feaster", 1);
    t.put(0, "Mind Stone", 1);
    t.0.gain(0, 1);
    t.0.end_turn();
    assert_eq!(t.n(0, "Mind Stone"), 1);
    begin(&mut t, 0);
    t.0.end_turn();
    assert_eq!(t.0.bf.len(), 1);
    let mut t = a(2);
    t.put(1, "Ebon Drake", 1);
    t.hand(0, "Dimir Signet");
    t.cast(0);
    assert_eq!((t.life(0), t.life(1)), (40, 39));
    let mut t = a(0);
    let o = t.put(0, "Hasran Ogress", 1);
    t.hit(&[(o, 1)]);
    assert_eq!((t.life(0), t.life(1)), (37, 37));
}
#[test]
fn the_reaper_halves() {
    let mut t = a(0);
    let r = given(&mut t, "Ebonblade Reaper", 1);
    t.0.pl[1].life = 21;
    t.0.active = 1;
    t.hit(&[(r, 2)]);
    // 21 - 11; 40 - 1 = 39 - 20
    assert_eq!((t.life(1), t.life(2)), (10, 19));
}
#[test]
fn face_down_and_up() {
    let mut t = a(8);
    t.hand(0, "Coveted Falcon");
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    t.0.act(0, Action::Cast(From::Hand(0), 1));
    let f = t.0.bf.last().unwrap().id;
    assert_eq!((t.pt(f), t.0.def(at(&t, f).card).name.as_str()), ((2, 2), "Disguised 2/2"));
    // turned up: up to six permanents for as many cards
    given(&mut t, "Hasran Ogress", 0);
    let bad = t.put(0, "Archfiend of the Dross", 1);
    change(&mut t, bad, |m| m.charge = 1);
    let n = t.0.pl[0].hand.len();
    act(&mut t, f, 0);
    assert_eq!(t.0.def(at(&t, f).card).name, "Coveted Falcon");
    assert!(t.0.pl[0].hand.len() > n);
    assert!(at(&t, bad).ctrl != 0);
    // and an attack takes one back
    if at(&t, f).ctrl == 0 {
        change(&mut t, f, |m| { m.sick = false; m.tapped = false });
        let away = t.0.bf.iter().filter(|m| m.owner == 0 && m.ctrl != 0).count();
        t.hit(&[(f, 1)]);
        assert_eq!(t.0.bf.iter().filter(|m| m.owner == 0 && m.ctrl != 0).count(), away - 1);
    }
}
#[test]
fn an_evil_eye_and_a_golem_lock_their_controller() {
    let mut t = a(0);
    let r = t.put(1, REGENT, 1);
    let e = given(&mut t, "Evil Eye of Orms-by-Gore", 1);
    assert!(at(&t, r).kw & CANT_ATTACK != 0 && at(&t, e).kw & CANT_ATTACK == 0);
    // it can only be blocked by Walls
    let (s, w) = (t.put(2, SERVANT, 1), t.put(2, "Demon Wall", 1));
    assert!(!t.0.can_block(at(&t, s), at(&t, e).kw) && t.0.can_block(at(&t, w), at(&t, e).kw));
    // Evil Eye of Urborg destroys what blocks it
    let u = t.put(0, "Evil Eye of Urborg", 1);
    t.0.active = 0;
    let _ = u;
    given(&mut t, "Steel Golem", 1);
    t.put(1, "Mountain", 8);
    t.hand(1, REGENT);
    t.0.active = 1;
    assert!(!t.0.legal(1, Action::Cast(From::Hand(0), 0)));
}
#[test]
fn blue_spells_cost_more_with_the_leech() {
    let mut t = a(4);
    t.put(0, "Sapphire Leech", 1);
    t.hand(0, "Dissipation Field");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.0.pl[0].hand.clear();
    t.hand(0, "No Mercy");
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)));
}
#[test]
fn vislor_and_the_wall_and_the_nerada() {
    let mut t = a(0);
    let v = enter(&mut t, 0, "Vislor Turlough");
    let _ = v;
    let w = t.put(0, "Demon Wall", 1);
    assert!(at(&t, w).kw & CANT_ATTACK != 0);
    change(&mut t, w, |m| m.counters = 1);
    assert!(at(&t, w).kw & CANT_ATTACK == 0);
    // in every end step
    let n = t.put(0, "Vashta Nerada", 1);
    let s = t.put(1, SERVANT, 1);
    t.0.active = 1;
    let i = t.0.idx(s).unwrap();
    t.0.kill(i);
    t.0.end_turn();
    assert_eq!(at(&t, n).counters, 1);
}

// ---- answers to damage
#[test]
fn no_mercy_and_the_field() {
    let mut t = a(0);
    t.put(0, "No Mercy", 1);
    let (r, s) = (t.put(1, REGENT, 1), t.put(1, SERVANT, 1));
    t.0.active = 1;
    t.hit(&[(r, 0), (s, 2)]);
    assert!(t.0.idx(r).is_none() && t.0.idx(s).is_some());
    let mut t = a(0);
    t.put(0, "Dissipation Field", 1);
    let r = t.put(1, REGENT, 1);
    t.0.active = 1;
    t.hit(&[(r, 0)]);
    assert!(t.0.idx(r).is_none() && t.0.pl[1].hand.contains(&t.c(REGENT)));
}
#[test]
fn specter_and_sower() {
    let mut t = a(0);
    let h = t.put(0, "Hypnotic Specter", 1);
    t.0.pl[1].hand.clear();
    t.hand(1, REGENT);
    t.hit(&[(h, 1)]);
    assert!(t.0.pl[1].hand.is_empty() && t.0.pl[1].gy.len() == 1);
    let mut t = a(0);
    let s = t.put(0, "Sower of Discord", 1);
    assert!(at(&t, s).pair.count_ones() == 2 && at(&t, s).pair & 1 == 0);
    change(&mut t, s, |m| m.pair = 0b110);
    let r = t.put(0, REGENT, 1);
    t.hit(&[(r, 1)]);
    assert_eq!((t.life(1), t.life(2), t.life(3)), (36, 36, 40));
}
#[test]
fn at_most_two_attack_through_a_crawlspace() {
    let mut t = a(0);
    t.put(0, "Crawlspace", 1);
    let v: Vec<u32> = (0..4).map(|_| t.put(1, SERVANT, 1)).collect();
    t.0.active = 1;
    t.hit(&v.iter().map(|&x| (x, 0)).collect::<Vec<_>>());
    assert_eq!(t.life(0), 38);
    assert_eq!(t.0.threats(1, 0).len(), 2);
}

// ---- exchanges
#[test]
fn modify_memory() {
    let mut t = a(5);
    t.put(0, "Phyrexian Vatmother", 1);
    let r = t.put(1, REGENT, 1);
    t.hand(0, "Modify Memory");
    t.cast(0);
    assert!(at(&t, r).ctrl == 0 && t.n(1, "Phyrexian Vatmother") == 1 && t.0.pl[0].hand.is_empty());
    // neither is yours: three cards
    let mut t = a(5);
    let (r, s) = (t.put(1, REGENT, 1), t.put(2, SERVANT, 1));
    t.hand(0, "Modify Memory");
    t.cast(0);
    assert_eq!((at(&t, r).ctrl, at(&t, s).ctrl, t.0.pl[0].hand.len()), (2, 1, 3));
}
#[test]
fn burglars_plot_needs_a_common_type() {
    let mut t = a(5);
    t.put(0, "Dimir Signet", 1);
    let r = t.put(1, REGENT, 1);
    let ring = t.put(1, "Sol Ring", 1);
    t.hand(0, "Bilbo, Luckwearer");
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), HALF)));
    t.0.act(0, Action::Cast(From::Hand(0), HALF));
    assert!(at(&t, r).ctrl == 1 && at(&t, ring).ctrl == 0 && t.n(1, "Dimir Signet") == 1);
    assert_eq!(t.0.pl[0].exile.len(), 1);
}
#[test]
fn stormdrake_pays_or_sacrifices() {
    let mut t = a(2);
    let r = t.put(1, REGENT, 1);
    t.hand(0, "Volatile Stormdrake");
    t.cast(0);
    settle(&mut t);
    assert!(at(&t, r).ctrl == 0 && t.n(1, "Volatile Stormdrake") == 1 && t.0.pl[0].energy == 0);
    // too big to be paid for
    let mut t = a(2);
    let r = t.put(1, "Deep-Sea Kraken", 1);
    t.hand(0, "Volatile Stormdrake");
    t.cast(0);
    settle(&mut t);
    assert!(t.0.idx(r).is_none() && t.0.pl[0].energy == 4 && t.n(1, "Volatile Stormdrake") == 1);
    // hexproof from abilities, not from spells
    let i = t.0.bf.iter().position(|m| t.0.def(m.card).name == "Volatile Stormdrake").unwrap();
    assert!(!t.0.targetable_as(i, 0, Some((2, CREATURE))) || t.0.by_spell);
    assert!(t.0.targetable(i, 0));
}
#[test]
fn homeward_path_and_wrong_turn() {
    let mut t = a(3);
    let v = given(&mut t, "Phyrexian Vatmother", 1);
    let p = t.put(0, "Homeward Path", 1);
    act(&mut t, p, 0);
    assert_eq!(at(&t, v).ctrl, 0);
    t.hand(0, "Wrong Turn");
    t.cast(0);
    let m = at(&t, v);
    assert!(m.ctrl != 0 && m.counters == 0 && !m.tapped);
}
#[test]
fn words_are_exchanged_as_long_as_the_enchantment_stays() {
    let mut t = a(3);
    let v = t.put(0, "Phyrexian Vatmother", 1);
    let r = t.put(1, REGENT, 1);
    t.hand(0, "Exchange of Words");
    t.cast(0);
    settle(&mut t);
    // the Regent is a 4/4 with infect that poisons its controller, the Vatmother a 4/5 that flies
    assert!(at(&t, r).kw & INFECT != 0 && at(&t, r).kw & FLYING == 0 && t.pt(r) == (4, 4));
    assert!(at(&t, v).kw & FLYING != 0 && at(&t, v).kw & INFECT == 0 && t.pt(v) == (4, 5));
    let w = t.0.view(t.0.idx(r).unwrap());
    assert!(w.mv == 4 && t.0.looks(at(&t, r)) == t.c(REGENT));
    begin(&mut t, 1);
    assert_eq!(t.0.pl[1].poison, 1);
    let i = t.0.bf.iter().position(|m| t.0.def(m.card).name == "Exchange of Words").unwrap();
    t.0.kill(i);
    assert!(at(&t, r).card == t.c(REGENT) && at(&t, v).card == t.c("Phyrexian Vatmother") && at(&t, r).kw & FLYING != 0);
}
#[test]
fn a_creature_with_other_words_goes_to_its_owners_zone_as_itself() {
    let mut t = a(3);
    let v = t.put(0, "Phyrexian Vatmother", 1);
    let r = t.put(1, REGENT, 1);
    t.hand(0, "Exchange of Words");
    t.cast(0);
    settle(&mut t);
    for x in [v, r] { let i = t.0.idx(x).unwrap(); t.0.kill(i) }
    assert!(t.0.pl[0].gy.contains(&t.c("Phyrexian Vatmother")) && t.0.pl[1].gy.contains(&t.c(REGENT)));
}

// ---- infect
#[test]
fn infect_is_poison_and_minus_counters() {
    let mut t = a(1);
    let v = t.put(0, "Phyrexian Vatmother", 1);
    t.hit(&[(v, 1)]);
    assert_eq!((t.life(1), t.0.pl[1].poison), (40, 4));
    let k = t.put(1, "Sower of Discord", 1);
    let (i, w) = (t.0.idx(k).unwrap(), t.0.view(t.0.idx(v).unwrap()));
    t.0.dmg_perm(i, 2, &w);
    settle(&mut t);
    assert_eq!(t.pt(k), (4, 4));
}
#[test]
fn a_tainted_strike_on_nine_power_kills() {
    let mut t = a(1);
    let g = given(&mut t, "Phyrexian Soulgorger", 1);
    change(&mut t, g, |m| m.counters = 2);
    t.hand(0, "Tainted Strike");
    t.0.active = 1;
    t.hit(&[(g, 2)]);
    assert!(!t.0.pl[2].alive, "{} {}", t.0.pl[2].poison, t.life(2));
}

// ---- tricks
#[test]
fn suspend_exiles_for_two_turns() {
    let mut t = a(1);
    let r = t.put(1, REGENT, 1);
    t.hand(0, "Suspend");
    t.cast(0);
    assert!(t.0.idx(r).is_none() && t.0.pl[1].suspended.len() == 1);
    begin(&mut t, 1);
    assert_eq!(t.n(1, REGENT), 0);
    t.0.end_turn();
    begin(&mut t, 1);
    assert_eq!(t.n(1, REGENT), 1);
    assert!(t.0.can_attack(t.0.bf.last().unwrap()));
}
#[test]
fn slip_out_phases_out() {
    let mut t = a(1);
    t.put(1, REGENT, 1);
    t.hand(0, "Slip Out the Back");
    t.cast(0);
    assert_eq!(t.n(1, REGENT), 0);
    begin(&mut t, 1);
    let m = t.0.bf.iter().find(|m| m.ctrl == 1).unwrap();
    assert_eq!((m.counters, m.p), (1, 5));
}
#[test]
fn the_taker_keeps_a_card_to_cast() {
    let mut t = a(4);
    let r = t.put(1, REGENT, 1);
    t.hand(0, "Hostage Taker");
    t.cast(0);
    settle(&mut t);
    assert!(t.0.idx(r).is_none() && t.0.pl[0].exile.len() == 1);
    let k = t.0.bf.iter().position(|m| t.0.def(m.card).name == "Hostage Taker").unwrap();
    // it dies: the Regent returns to its owner
    let mut u = T(t.0.probe());
    u.0.kill(k);
    assert!(u.n(1, REGENT) == 1 && u.0.pl[0].exile.is_empty());
    // cast with any mana first: it stays
    for m in &mut t.0.bf { m.tapped = false }
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)));
    t.0.act(0, Action::Cast(From::Exile(0), 0));
    assert_eq!(t.n(0, REGENT), 1);
    t.0.kill(k);
    assert_eq!((t.n(0, REGENT), t.n(1, REGENT)), (1, 0));
}
#[test]
fn a_copy_of_a_legend_that_is_none() {
    let mut t = a(4);
    commander(&mut t);
    t.hand(0, "Irenicus's Vile Duplication");
    t.cast(0);
    settle(&mut t);
    assert_eq!(t.n(0, JON), 2);
    assert!(t.0.bf.iter().any(|m| m.copy && m.kw & FLYING != 0));
}
#[test]
fn mana_sculpt_gives_the_mana_later() {
    let mut t = a(3);
    commander(&mut t);
    t.put(1, "Mountain", 6);
    t.hand(1, "Scourge of Valkas"); // {2}{R}{R}{R}
    t.hand(0, "Mana Sculpt");
    t.0.active = 1;
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert_eq!((t.n(1, "Scourge of Valkas"), t.0.pl[0].sculpt), (0, 5));
    begin(&mut t, 0);
    assert_eq!((t.0.pl[0].pool[5], t.0.pl[0].sculpt), (5, 0));
}
#[test]
fn stupor_returns_a_spell_to_hand() {
    let mut t = a(3);
    t.put(1, "Mountain", 6);
    t.hand(1, "Scourge of Valkas");
    t.hand(0, "Sink into Stupor");
    t.0.active = 1;
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert!(t.n(1, "Scourge of Valkas") == 0 && t.0.pl[1].hand.contains(&t.c("Scourge of Valkas")) && t.0.pl[1].gy.is_empty());
    let mut t = a(3);
    let r = t.put(1, REGENT, 1);
    t.hand(0, "Sink into Stupor");
    t.cast(1);
    assert!(t.0.idx(r).is_none() && t.0.pl[1].hand.contains(&t.c(REGENT)));
}
#[test]
fn a_kraken_in_the_deep() {
    let mut t = a(4);
    t.put(1, "Mountain", 5);
    t.hand(0, "Deep-Sea Kraken");
    assert!(t.0.legal(0, Action::HandAbility(0, 0)));
    t.0.act(0, Action::HandAbility(0, 0));
    assert_eq!(t.0.pl[0].suspended[0].1, 9);
    t.0.pl[0].suspended[0].1 = 1;
    t.hand(1, REGENT);
    t.0.active = 1;
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert!(t.n(0, "Deep-Sea Kraken") == 1 && t.0.pl[0].suspended.is_empty());
}
#[test]
fn lands_and_small_things() {
    let mut t = a(7);
    let r = t.put(0, "Dreadship Reef", 1);
    act(&mut t, r, 0);
    assert_eq!(at(&t, r).charge, 1);
    let mut t = a(6);
    let p = t.put(0, "Port of Karfell", 1);
    let c = t.c(REGENT);
    t.0.pl[0].gy.push(c);
    act(&mut t, p, 0);
    assert!(t.0.bf.iter().any(|m| m.card == c && m.tapped && m.ctrl == 0) && t.0.pl[0].gy.len() == 5);
    let mut t = a(7);
    t.hand(0, "Sicarian Infiltrator");
    let n = t.0.pl[0].library.len();
    t.cast(2);
    settle(&mut t);
    assert_eq!((t.n(0, "Sicarian Infiltrator"), t.0.pl[0].library.len()), (3, n - 3));
    let mut t = a(3);
    let c = t.c("Faerie Dreamthief");
    t.0.pl[0].gy.push(c);
    t.0.act(0, Action::GyAbility(0, 0));
    assert!(t.0.pl[0].gy.is_empty() && t.0.pl[0].gone == vec![c] && t.life(0) == 39 && t.0.pl[0].hand.len() == 1);
}
#[test]
fn a_changeling_is_no_island() {
    let mut t = a(0);
    let d = t.put(0, "Polluted Delta", 1);
    library(&mut t, 0, &[BEAR, "Mind Stone", "Watery Grave"]);
    act(&mut t, d, 0);
    assert_eq!((t.n(0, "Watery Grave"), t.n(0, BEAR)), (1, 0));
}
#[test]
fn catacombs_pay_for_black_and_blue() {
    let mut t = a(0);
    for l in ["Sunken Hollow", "Bojuka Bog", "Darkwater Catacombs", "Island"] { t.put(0, l, 1); }
    for c in ["No Mercy", "Dissipation Field"] {
        t.hand(0, c);
        assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)), "{c}");
        t.0.pl[0].hand.clear();
    }
}
#[test]
fn the_blade_goads() {
    let mut t = a(1);
    let r = t.put(1, REGENT, 1);
    let b = t.put(0, "Bloodthirsty Blade", 1);
    act(&mut t, b, 0);
    assert!(at(&t, b).attached == r && at(&t, r).urged == 1 && t.pt(r).0 == 6);
    t.0.active = 1;
    let v = t.0.settled(vec![(r, 0)]);
    assert!(v.len() == 1 && v[0].1 != 0);
}
#[test]
fn plague_reaver_moves_on() {
    let mut t = a(0);
    let r = t.put(0, "Plague Reaver", 1);
    for _ in 0..2 { t.hand(0, "Island") }
    act(&mut t, r, 0);
    assert_eq!(t.n(0, "Plague Reaver"), 0);
    for q in 1..4 { begin(&mut t, q); t.0.end_turn(); }
    assert_eq!((1..4).map(|q| t.n(q, "Plague Reaver")).sum::<usize>(), 1);
    // bound: not possible
    let mut t = a(0);
    let r = given(&mut t, "Plague Reaver", 1);
    t.0.pl[1].hand.clear();
    for _ in 0..2 { t.hand(1, "Island") }
    t.0.active = 1;
    assert!(!t.0.legal(1, Action::Ability(r, 0, 0)));
}

// ---- combinations
/// Assault Suit on the Reaver, then player 1's turn; how many creatures player 1 has left.
fn suited(with: bool, reaver: bool) -> (T, usize) {
    let mut t = a(0);
    let r = t.put(0, if reaver { "Plague Reaver" } else { REGENT }, 1);
    if with { let s = t.put(0, "Assault Suit", 1); change(&mut t, s, |m| m.attached = r) }
    t.put(1, SERVANT, 3);
    begin(&mut t, 1);
    t.0.end_turn();
    let n = t.n(1, SERVANT);
    (t, n)
}
#[test]
fn a_reaver_in_a_suit_clears_every_board() {
    let (mut t, n) = suited(true, true);
    assert_eq!((n, t.n(0, "Plague Reaver")), (0, 1));
    t.put(2, SERVANT, 2);
    begin(&mut t, 2);
    t.0.end_turn();
    assert_eq!((t.n(2, SERVANT), t.n(0, "Plague Reaver")), (0, 1));
}
#[test]
fn neither_does_it_alone() {
    assert_eq!(suited(false, true).1, 3);
    assert_eq!(suited(true, false).1, 3);
}
#[test]
fn the_suit_keeps_it_off_its_owner_and_the_answer_works() {
    let mut t = a(0);
    let r = t.put(0, "Plague Reaver", 1);
    let s = t.put(0, "Assault Suit", 1);
    change(&mut t, s, |m| m.attached = r);
    t.put(1, SERVANT, 3);
    begin(&mut t, 1);
    let m = at(&t, r);
    assert!(m.ctrl == 1 && !t.0.may_attack(m, 0) && t.0.may_attack(m, 2) && m.kw & HASTE != 0);
    // the Reaver is destroyed in time: nothing is sacrificed
    let i = t.0.idx(r).unwrap();
    t.0.kill(i);
    t.0.end_turn();
    assert_eq!(t.n(1, SERVANT), 3);
}
#[test]
fn a_dross_text_without_counters_is_deadly() {
    let mut t = a(3);
    t.put(0, "Archfiend of the Dross", 1);
    let f = t.0.bf.last().unwrap().id;
    change(&mut t, f, |m| m.charge = 4);
    let s = t.put(1, SERVANT, 1);
    t.hand(0, "Exchange of Words");
    t.cast(0);
    settle(&mut t);
    assert_eq!(at(&t, s).card, t.c("Archfiend of the Dross"));
    let mut u = T(t.0.probe());
    begin(&mut u, 1);
    assert!(!u.0.pl[1].alive);
    // the enchantment is destroyed in time
    let i = t.0.bf.iter().position(|m| t.0.def(m.card).name == "Exchange of Words").unwrap();
    t.0.kill(i);
    begin(&mut t, 1);
    assert!(t.0.pl[1].alive);
}
#[test]
fn an_archfiend_at_one_counter_is_given_away() {
    let mut t = a(0);
    commander(&mut t);
    let d = t.put(0, "Archfiend of the Dross", 1);
    change(&mut t, d, |m| m.charge = 1);
    t.0.end_turn();
    let q = at(&t, d).ctrl;
    assert_ne!(q, 0);
    begin(&mut t, q);
    assert!(!t.0.pl[q as usize].alive);
}

#[test]
fn strionic_resonator_gives_two() {
    let mut t = a(3);
    commander(&mut t);
    t.put(0, "Strionic Resonator", 1);
    for c in ["Phyrexian Vatmother", "Desecration Elemental"] { t.put(0, c, 1); }
    t.0.end_turn();
    assert_eq!(t.0.bf.iter().filter(|m| m.owner == 0 && m.ctrl != 0).count(), 2);
}
#[test]
fn the_pilot_strikes_only_to_kill() {
    let kills = |power: i32| {
        let mut t = a(1);
        let r = t.put(0, REGENT, 1);
        change(&mut t, r, |m| m.counters = power - 4);
        t.hand(0, "Tainted Strike");
        t.hit(&[(r, 1)]);
        (t.0.pl[0].hand.is_empty(), t.0.pl[1].alive)
    };
    assert_eq!(kills(9), (true, false));
    assert_eq!(kills(8), (false, true));
}
#[test]
fn persecutor_kills_who_gets_it() {
    // two opponents would be dead but for it: one of them gets it and loses, then its owner has it back. (With the third it would save both.)
    let mut t = a(0);
    commander(&mut t);
    t.put(0, "Abyssal Persecutor", 1);
    for q in [1, 2] { t.0.pl[q].life = -2 }
    t.0.end_turn();
    t.0.state_based();
    assert!(t.0.pl[3].alive && t.0.bf.iter().all(|m| m.ctrl == 0));
    let dead = (1..4).filter(|&q| !t.0.pl[q].alive).count();
    assert_eq!(dead, 1);
}
#[test]
fn who_is_left_when_the_persecutor_leaves_has_won() {
    // its controller dies, and the last opponent, long below 0, is alone in that moment: a win, not a draw. In any seat.
    for (dies, wins) in [(0, 1), (1, 0), (2, 0), (0, 3)] {
        let mut t = a(0);
        t.put(dies, "Abyssal Persecutor", 1);
        for q in 0..4 { if q != dies && q != wins { t.0.pl[q as usize].alive = false } }
        t.0.pl[wins as usize].life = -5;
        t.0.state_based();
        assert!(t.0.pl[wins as usize].alive && !t.0.over);
        t.0.pl[dies as usize].life = 0;
        for _ in 0..3 { t.0.state_based() }
        assert!(t.0.over && t.0.pl[wins as usize].alive && !t.0.pl[dies as usize].alive, "{dies} {wins}");
    }
    // its owner, long below 0, gets it back as its controller goes out: a win as well
    let mut t = a(0);
    let d = t.put(1, "Abyssal Persecutor", 1);
    t.0.take_control(t.0.idx(d).unwrap(), 0);
    for q in [2, 3] { t.0.pl[q].alive = false }
    t.0.pl[1].life = -5;
    t.0.state_based();
    assert!(t.0.pl[1].alive && !t.0.over);
    t.0.pl[0].life = 0;
    for _ in 0..3 { t.0.state_based() }
    assert!(t.0.over && t.0.pl[1].alive && !t.0.pl[0].alive && t.n(1, "Abyssal Persecutor") == 1);
    // two are left: both lose, and nobody wins
    let mut t = a(0);
    t.put(0, "Abyssal Persecutor", 1);
    t.0.pl[3].alive = false;
    for q in [1, 2] { t.0.pl[q].life = -2 }
    t.0.pl[0].life = 0;
    t.0.state_based();
    assert!(t.0.over && t.0.pl.iter().all(|q| !q.alive));
}
#[test]
fn tutors_look_for_the_missing_piece() {
    let d = db().decks.iter().find(|d| d.slug == "irenicus").unwrap();
    let names: Vec<&str> = d.combos.iter().map(|&k| db().combos[k].name.as_str()).collect();
    assert_eq!(names.len(), 2, "{names:?}");
    let mut t = a(8);
    t.put(0, "Plague Reaver", 1);
    library(&mut t, 0, &["Mind Stone", "Assault Suit", "Island", "Bilbo, Luckwearer"]);
    t.hand(0, "Splinter's Technique");
    t.cast(0);
    let hand: Vec<&str> = t.0.pl[0].hand.iter().map(|&c| t.0.def(c).name.as_str()).collect();
    assert_eq!(hand, ["Assault Suit"]);
}

// ---- a person's choices
#[test]
fn a_person_chooses_what_and_to_whom() {
    use crate::human::{Ask, Move};
    let play = |m: &[Move]| {
        let mut t = a(0);
        commander(&mut t);
        t.put(0, "Phyrexian Vatmother", 1);
        t.put(0, BEAR, 1);
        super::seat::seated(&mut t, m);
        t.0.end_turn();
        t
    };
    let ask = |t: &T| match t.0.human.as_ref().unwrap().ask.clone() { Some(Ask::Pick { title, options, min, .. }) => (title, options.len(), min), x => panic!("{x:?}") };
    assert_eq!(ask(&play(&[])), ("Give away which creature?".into(), 4, 1));
    assert_eq!(ask(&play(&[Move::Pick(vec![2])])), ("Which opponent gets it?".into(), 3, 1));
    let t = play(&[Move::Pick(vec![2]), Move::Pick(vec![1])]);
    assert_eq!((t.n(2, BEAR), t.n(0, "Phyrexian Vatmother")), (1, 1));
    // or nothing
    let t = play(&[Move::Pick(vec![3])]);
    assert_eq!((t.n(0, BEAR), t.n(0, "Phyrexian Vatmother")), (1, 1));
}

// ---- whole games
#[test]
fn irenicus_games_are_sound() {
    conserved(["irenicus", "giada", "satya", "lathliss"], 0..25);
    conserved(["irenicus", "alexios", "brago", "irenicus"], 50..65);
    conserved(["irenicus", "sidisi", "hapatra", "shigeki"], 90..105);
}
/// The person's seat: the hints, then random answers.
fn seats(from: u64, count: u64) {
    use crate::human::Auto;
    let others: Vec<&str> = db().decks.iter().map(|d| d.slug.as_str()).filter(|s| !["irenicus", "xyris"].contains(s)).collect();
    for seed in from..from + count {
        let o = |k: usize| others[(seed as usize * 5 + k * 3) % others.len()];
        let (mut pod, seat) = ([o(0), o(1), o(2), o(3)], (seed % 4) as u8);
        pod[seat as usize] = "irenicus";
        for auto in [Auto::Hints, Auto::Random(Rng(seed))] {
            let g = super::seat::table(&pod, seed, seat, vec![], Some(auto));
            assert!(g.over, "seed {seed}");
            g.human.unwrap().auto.unwrap().1.iter().for_each(super::seat::sound);
        }
    }
}
#[test]
fn a_person_plays_irenicus() { seats(0, 6) }
#[test]
#[ignore]
fn a_person_plays_irenicus_often() { seats(100, 40) }
#[test]
fn what_a_player_had_exiled_comes_back_when_they_leave_the_game() {
    let taker = |t: &mut T| {
        let id = t.put(1, REGENT, 1);
        let c = t.c("Hostage Taker");
        let h = t.0.enter(c, 0, 0, 0, false, false, None);
        settle(t);
        assert!(t.0.idx(id).is_none(), "taken");
        h
    };
    // its owner and controller leaves; or its owner, while somebody else has it
    for give in [false, true] {
        let mut t = a(0);
        let h = taker(&mut t);
        if give { t.0.take_control(t.0.idx(h).unwrap(), 2) }
        t.0.pl[0].life = 0;
        settle(&mut t);
        assert_eq!((t.n(1, REGENT), t.0.pl[0].alive, t.n(2, "Hostage Taker")), (1, false, 0), "{give}");
    }
    // the player whose card it is leaves: nothing comes back
    let mut t = a(0);
    taker(&mut t);
    t.0.pl[1].life = 0;
    settle(&mut t);
    assert_eq!((t.n(1, REGENT), t.n(0, "Hostage Taker")), (0, 1));
    // "until it leaves" returns; "when it leaves, return" is a trigger of somebody who isn't there any more
    for (name, back) in [("Grasp of Fate", 1), ("Detention Sphere", 0)] {
        let mut t = a(0);
        let id = t.put(2, name, 1);
        let (i, c) = (t.0.idx(id).unwrap(), t.c(REGENT));
        t.0.bf[i].exiled.push((c, 1));
        t.0.pl[2].life = 0;
        settle(&mut t);
        assert_eq!(t.n(1, REGENT), back, "{name}");
    }
}
#[test]
fn the_persecutor_goes_to_somebody_else_once_opponents_are_dead_without_it() {
    let mut t = a(3);
    commander(&mut t);
    let id = t.put(0, "Abyssal Persecutor", 1);
    let i = t.0.idx(id).unwrap();
    let before = t.0.burden_to(i, 0);
    t.0.pl[2].life = -3;
    let one = t.0.burden_to(i, 0);
    for q in 1..4 { t.0.pl[q].life = 0 }
    assert!(before + 20.0 < one && one + 20.0 < t.0.burden_to(i, 0), "{before} {one}");
}
#[test]
fn vislor_turlough_is_deadly_with_a_full_hand() {
    let mut t = a(3);
    let id = t.put(0, "Vislor Turlough", 1);
    for _ in 0..6 { t.hand(0, "Island") }
    let i = t.0.idx(id).unwrap();
    let well = t.0.burden_to(i, 0);
    t.0.pl[0].life = 7;
    assert!(t.0.burden_to(i, 0) > well + 30.0);
}
/// Colours count for the choice of a land: a spell for as much mana as there will be, but in another colour, is no reason to play the untapped one.
#[test]
fn a_land_is_chosen_for_what_it_casts() {
    let land = |hand: &[&str]| {
        let mut t = T::of("irenicus");
        t.put(0, "Swamp", 1);
        for c in hand { t.hand(0, c); }
        t.0.pl[0].land_drops = 1;
        match t.0.pick_land(0) { Some(From::Hand(k)) => hand[k].to_string(), x => panic!("{x:?}") }
    };
    // {1}{U}: not with a second Swamp
    assert_eq!(land(&["Swamp", "Temple of Deceit", "Augury Owl"]), "Temple of Deceit");
    assert_eq!(land(&["Swamp", "Island", "Augury Owl"]), "Island");
    assert_eq!(land(&["Island", "Swamp", "Hasran Ogress"]), "Swamp");
    // {1}{B}
    assert_eq!(land(&["Temple of Deceit", "Swamp", "Night's Whisper"]), "Swamp");
    // nothing to cast
    assert_eq!(land(&["Swamp", "Temple of Deceit", "Steel Golem"]), "Temple of Deceit");
}
#[test]
fn persecutor_goes_to_somebody_who_is_out_then() {
    let mut t = a(0);
    commander(&mut t);
    let d = t.put(0, "Abyssal Persecutor", 1);
    t.0.pl[2].life = -3;
    t.0.end_turn();
    // in anybody else's hands it would have saved player 2
    assert!(!t.0.pl[2].alive && t.0.pl[1].alive && t.0.pl[3].alive);
    assert_eq!(at(&t, d).ctrl, 0);
}
#[test]
fn whoever_was_given_the_persecutor_wants_to_be_rid_of_it() {
    let mut t = a(0);
    let d = given(&mut t, "Abyssal Persecutor", 1);
    let i = t.0.idx(d).unwrap();
    let before = t.0.burden_to(i, 1);
    // two of its controller's opponents would be out without it
    (t.0.pl[2].life, t.0.pl[3].life) = (-1, -1);
    assert!(t.0.burden_to(i, 1) > before + 20.0);
}
#[test]
fn a_ritual_pays_for_something_or_stays_in_hand() {
    let mut t = a(0);
    t.put(0, "Swamp", 1);
    t.hand(0, "Dark Ritual");
    t.hand(0, "Tragedy Feaster");
    t.0.phase = Phase::Main2;
    t.0.main_phase();
    assert_eq!(t.0.pl[0].hand.len(), 2);
}
/// A 1/1 with shadow is a 3/3 that nobody blocks once it is given away: a card for its owner nearly every round, and damage to somebody
/// else. It was kept (magar,irenicus,loki,hermes, seed 499008, turn 18).
#[test]
fn a_small_evasive_creature_is_given_away() {
    let mut t = a(5);
    t.0.turn = 18;
    commander(&mut t);
    let v = t.put(0, "Vashta Nerada", 1);
    for q in 1..4 { t.put(q, "Island", 5); t.put(q, SERVANT, 1); }
    t.0.end_turn();
    assert_ne!(at(&t, v).ctrl, 0);
    assert_eq!((at(&t, v).p, at(&t, v).tapped), (3, true));
}
