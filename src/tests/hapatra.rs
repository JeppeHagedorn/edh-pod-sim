//! Hapatra: -1/-1 counters, poison, and the loops with Yawgmoth, Blowfly Infestation and Scurry Oak.
use super::*;

/// Hapatra's deck with n Swamps and n Forests, the commander still in the command zone.
fn h(n: usize) -> T {
    let mut t = T::of("hapatra");
    t.put(0, "Swamp", n);
    t.put(0, "Forest", n);
    t
}
const HAPATRA: &str = "Hapatra, Vizier of Poisons";
const YAWG: &str = "Yawgmoth, Thran Physician";
const ELF: &str = "Llanowar Elves";
fn commander(t: &mut T) -> u32 {
    t.0.pl[0].cmd_zone = false;
    t.put(0, HAPATRA, 1)
}
fn at(t: &T, id: u32) -> &Perm {
    &t.0.bf[t.0.idx(id).unwrap()]
}
fn minus(t: &mut T, id: u32, n: i32, by: u8) {
    let i = t.0.idx(id).unwrap();
    t.0.put_minus(i, n, by);
    t.0.settle();
}
fn combo(t: &T, name: &str) -> usize {
    t.0.db.combos.iter().position(|c| c.name == name).unwrap()
}
fn die(t: &mut T, id: u32) {
    let i = t.0.idx(id).unwrap();
    t.0.kill(i);
}
fn activate(t: &mut T, id: u32, k: u8, x: u32) {
    assert!(t.0.legal(0, Action::Ability(id, k, x as i32)), "can't be activated");
    t.0.act(0, Action::Ability(id, k, x as i32));
    t.0.settle();
}
fn out(t: &T) -> usize {
    (1..4).filter(|&p| !t.0.pl[p].alive).count()
}

// ---- counters
#[test]
fn hapatra_makes_a_snake_for_each_creature_you_put_counters_on() {
    let mut t = h(0);
    let e = t.put(1, "Dragon 5/5", 1);
    let f = commander(&mut t);
    minus(&mut t, e, 3, 0);
    assert_eq!((t.n(0, "Snake 1/1"), t.pt(e)), (1, (2, 2)));
    minus(&mut t, e, 1, 1);
    assert_eq!(t.n(0, "Snake 1/1"), 1); // an opponent put that one
    t.hit(&[(f, 1)]);
    // Hapatra's hit: a counter on the Dragon that is left at 1/1
    assert!(t.0.idx(e).is_none());
    assert_eq!((t.n(0, "Snake 1/1"), t.life(1)), (2, 38));
}
#[test]
fn black_suns_zenith_triggers_for_every_creature() {
    let mut t = h(3);
    commander(&mut t);
    t.put(0, "Nest of Scarabs", 1);
    t.put(1, "Dragon 5/5", 1);
    t.hand(0, "Black Sun's Zenith");
    t.cast(3);
    t.0.settle();
    // Hapatra died with a counter on her, but triggered for both creatures; three Insects for each
    assert_eq!((t.n(0, "Snake 1/1"), t.n(0, "Insect 1/1"), t.0.pl[0].cmd_zone), (2, 6, true));
}
#[test]
fn plus_and_minus_counters_cancel_and_undying_sees_it() {
    let mut t = h(0);
    let w = t.put(0, "Young Wolf", 1);
    die(&mut t, w);
    let w = t.0.bf.iter().find(|m| m.card == t.c("Young Wolf")).unwrap().id;
    assert_eq!(t.pt(w), (2, 2));
    minus(&mut t, w, 1, 0);
    assert_eq!((t.pt(w), at(&t, w).counters), ((1, 1), 0));
    die(&mut t, w);
    assert_eq!(t.n(0, "Young Wolf"), 1);
    let w = t.0.bf.iter().find(|m| m.card == t.c("Young Wolf")).unwrap().id;
    // two counters at once: it dies while the +1/+1 counter is still on it
    minus(&mut t, w, 2, 0);
    assert_eq!((t.n(0, "Young Wolf"), t.0.pl[0].gy.len()), (0, 1));
}
#[test]
fn creatures_that_enter_with_counters_count() {
    let mut t = h(3);
    commander(&mut t);
    t.hand(0, "Carnifex Demon");
    t.cast(0);
    t.0.settle();
    let d = t.0.bf.iter().find(|m| m.card == t.c("Carnifex Demon")).unwrap().id;
    assert_eq!((t.pt(d), t.n(0, "Snake 1/1")), ((4, 4), 1));
    let e = t.put(1, "Dragon 5/5", 1);
    t.put(0, "Swamp", 1);
    activate(&mut t, d, 0, 0);
    // on the Dragon, Hapatra and the Snake, not on the Demon
    assert_eq!((t.pt(d), t.pt(e), t.n(0, "Snake 1/1")), ((5, 5), (4, 4), 3));
}
#[test]
fn wither_leaves_counters() {
    let mut t = h(0);
    let g = t.put(0, "Necroskitter", 1);
    t.put(0, "Nest of Scarabs", 1);
    let e = t.put(1, ELF, 1);
    let d = t.put(1, "Dragon 5/5", 1);
    let (i, v) = (t.0.idx(d).unwrap(), t.0.view(t.0.idx(g).unwrap()));
    t.0.dmg_perm(i, 1, &v);
    t.0.settle();
    assert_eq!((t.pt(d), at(&t, d).dmg, t.n(0, "Insect 1/1")), ((4, 4), 0, 1));
    // a creature of an opponent that dies with a counter comes over
    let i = t.0.idx(e).unwrap();
    t.0.dmg_perm(i, 1, &v);
    t.0.settle();
    assert_eq!((t.n(0, ELF), t.n(1, ELF)), (1, 0));
}
#[test]
fn massacre_girl_gives_wither_and_draws() {
    let mut t = h(0);
    t.put(0, "Massacre Girl, Known Killer", 1);
    let b = t.put(0, "Collector Ouphe", 1);
    let e = t.put(1, ELF, 1);
    let v = t.0.view(t.0.idx(b).unwrap());
    let i = t.0.idx(e).unwrap();
    t.0.dmg_perm(i, 2, &v);
    t.0.settle();
    assert_eq!(t.0.pl[0].hand.len(), 1);
    let e = t.put(1, ELF, 1);
    die(&mut t, e);
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn proliferate_reaches_minus_counters_and_poison() {
    let mut t = h(0);
    t.put(0, "Evolution Sage", 1);
    commander(&mut t);
    let e = t.put(1, "Dragon 5/5", 1);
    minus(&mut t, e, 1, 0);
    t.0.pl[2].poison = 9;
    t.hand(0, "Swamp");
    t.0.act(0, Action::Land(From::Hand(0)));
    t.0.settle();
    assert_eq!((t.pt(e), t.n(0, "Snake 1/1"), t.0.pl[2].alive, t.0.pl[1].poison), ((3, 3), 2, false, 0));
}
#[test]
fn fynn_poisons_with_deathtouch() {
    let mut t = h(0);
    let f = t.put(0, "Fynn, the Fangbearer", 1);
    let s = t.put(0, "Snake 1/1", 1);
    let e = t.put(0, ELF, 1);
    t.hit(&[(f, 1), (s, 1), (e, 1)]);
    assert_eq!((t.0.pl[1].poison, t.life(1)), (4, 37));
}
#[test]
fn the_serpent_society_wards_and_punishes() {
    let mut t = h(0);
    let s = t.put(0, "The Serpent Society", 1);
    let i = t.0.idx(s).unwrap();
    assert!(t.0.targetable(i, 1));
    t.0.pl[1].poison = 5;
    assert!(!t.0.targetable(i, 1));
    t.put(1, ELF, 1);
    let k = t.put(0, "Snake 1/1", 1);
    die(&mut t, k);
    assert_eq!(t.n(1, ELF), 0);
    t.put(1, ELF, 1);
    let k = t.put(0, ELF, 1);
    die(&mut t, k);
    assert_eq!(t.n(1, ELF), 1);
}
#[test]
fn channeler_makes_mana_from_counters() {
    let mut t = T::of("hapatra");
    let c = t.put(0, "Channeler Initiate", 1);
    assert_eq!(t.0.mana_available(0), 0);
    let i = t.0.idx(c).unwrap();
    t.0.bf[i].counters = -3;
    t.0.refresh();
    assert_eq!((t.0.mana_available(0), t.pt(c)), (1, (0, 1)));
    t.hand(0, "Young Wolf");
    t.cast(0);
    assert_eq!((t.pt(c), at(&t, c).tapped), ((1, 2), true));
}
#[test]
fn wickerbough_elder_spends_its_counter() {
    let mut t = h(1);
    let w = t.put(0, "Wickerbough Elder", 1);
    assert_eq!(t.pt(w), (3, 3));
    t.put(1, "Sol Ring", 1);
    activate(&mut t, w, 0, 0);
    assert_eq!((t.pt(w), t.n(1, "Sol Ring")), ((4, 4), 0));
    assert!(!t.0.legal(0, Action::Ability(w, 0, 0)));
}
#[test]
fn urchins_draw_and_ammit_shrinks() {
    let mut t = h(0);
    let u = t.put(0, "Dusk Urchins", 1);
    minus(&mut t, u, 3, 1);
    assert_eq!(t.0.pl[0].hand.len(), 3);
    let a = t.put(0, "Ammit Eternal", 1);
    t.put(0, "Nest of Scarabs", 1);
    t.put(1, "Forest", 1);
    t.0.active = 1;
    t.hand(1, "Elvish Mystic");
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert_eq!((t.pt(a), t.n(0, "Insect 1/1")), ((4, 4), 1));
    t.0.active = 0;
    t.hit(&[(a, 2)]);
    assert_eq!((t.pt(a), t.life(2)), ((5, 5), 36));
}
#[test]
fn eventides_shadow_and_nesting_grounds() {
    let mut t = h(3);
    let a = t.put(0, "Ammit Eternal", 1);
    minus(&mut t, a, 4, 1);
    t.hand(0, "Eventide's Shadow");
    t.cast(0);
    assert_eq!((t.pt(a), t.0.pl[0].hand.len(), t.life(0)), ((5, 5), 4, 36));
    let mut t = h(1);
    let g = t.put(0, "Nesting Grounds", 1);
    let a = t.put(0, "Ammit Eternal", 1);
    minus(&mut t, a, 1, 1);
    let e = t.put(1, ELF, 1);
    commander(&mut t);
    activate(&mut t, g, 0, 0);
    assert_eq!((t.pt(a), t.0.idx(e), t.n(0, "Snake 1/1")), ((5, 5), None, 1));
}
#[test]
fn blight_is_a_cost_or_three_mana() {
    let mut t = h(1);
    t.put(1, "Dragon 5/5", 1);
    t.hand(0, "Bogslither's Embrace");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)) && !t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    let s = t.put(0, "Snake 1/1", 1);
    t.cast(0);
    t.0.settle();
    assert_eq!((t.0.idx(s), t.n(1, "Dragon 5/5")), (None, 0));
    let mut t = h(3);
    t.put(1, "Dragon 5/5", 1);
    t.hand(0, "Bogslither's Embrace");
    t.cast(1);
    assert_eq!((t.n(1, "Dragon 5/5"), t.untapped(0)), (0, 1));
}
#[test]
fn incremental_blight_hits_three() {
    let mut t = h(3);
    t.put(1, "Dragon 5/5", 1);
    t.put(2, "Elvish Mystic", 1);
    t.hand(0, "Incremental Blight");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.put(3, ELF, 1);
    t.cast(0);
    let left: i32 = t.0.bf.iter().filter(|m| m.types & CREATURE != 0).map(|m| m.t).sum();
    assert_eq!(left, 2);
}
#[test]
fn flourishing_defenses_sees_everyones_counters() {
    let mut t = h(0);
    t.put(0, "Flourishing Defenses", 1);
    let e = t.put(1, "Dragon 5/5", 1);
    minus(&mut t, e, 2, 2);
    assert_eq!(t.n(0, "Elf Warrior 1/1"), 2);
}
#[test]
fn obelisk_spider_wounds_and_drains() {
    let mut t = h(0);
    let s = t.put(0, "Obelisk Spider", 1);
    let e = t.put(1, YAWG, 1);
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].attacking = Some(1);
    t.0.combat_damage(&[(s, 1, vec![e])]);
    t.0.settle();
    assert_eq!((at(&t, e).counters, t.life(0), t.life(3)), (-1, 41, 39));
}

// ---- other rules
#[test]
fn the_ouphe_shuts_artifacts_down() {
    let mut t = T::of("hapatra");
    t.put(0, "Sol Ring", 1);
    let c = t.put(0, "Contagion Clasp", 1);
    t.put(0, "Swamp", 4);
    assert!(t.0.mana_available(0) == 6 && t.0.legal(0, Action::Ability(c, 0, 0)));
    t.put(1, "Collector Ouphe", 1);
    assert!(t.0.mana_available(0) == 4 && !t.0.legal(0, Action::Ability(c, 0, 0)));
}
#[test]
fn roots_lend_mana_and_grow() {
    let mut t = T::of("hapatra");
    t.put(0, "Insidious Roots", 1);
    t.put(0, "Snake 1/1", 2);
    t.put(0, "Collector Ouphe", 1);
    assert_eq!(t.0.mana_available(0), 2);
    let w = t.put(0, "Young Wolf", 1);
    die(&mut t, w);
    // the Wolf left the graveyard: a Plant with a counter
    assert_eq!((t.n(0, "Plant 0/1"), t.n(0, "Young Wolf")), (1, 1));
    assert_eq!(t.0.bf.iter().find(|m| m.card == t.c("Plant 0/1")).map(|m| (m.p, m.t)), Some((1, 2)));
}
#[test]
fn yawgmoth_is_safe_from_humans() {
    let mut t = h(0);
    let y = t.put(1, YAWG, 1);
    let f = commander(&mut t);
    let v = t.0.view(t.0.idx(f).unwrap());
    let i = t.0.idx(y).unwrap();
    t.0.dmg_perm(i, 2, &v);
    assert_eq!(at(&t, y).dmg, 0);
    assert!(!t.0.may_block(at(&t, f), at(&t, y)) && t.0.may_block(at(&t, y), at(&t, f)));
    // and Hapatra's trigger can't target him
    t.hit(&[(f, 2)]);
    assert_eq!(at(&t, y).counters, 0);
}
#[test]
fn autumns_veil_answers_blue_and_black() {
    let mut t = h(3);
    t.put(1, "Island", 2);
    t.hand(1, "Counterspell");
    t.hand(0, "Massacre Girl, Known Killer");
    t.hand(0, "Autumn's Veil");
    t.cast(0);
    assert_eq!((t.n(0, "Massacre Girl, Known Killer"), t.0.pl[0].hand.len(), t.0.pl[1].hand.len()), (1, 0, 0));
    let mut t = h(1);
    let y = t.put(0, YAWG, 1);
    t.put(1, "Swamp", 2);
    t.hand(1, "Go for the Throat");
    t.hand(0, "Autumn's Veil");
    t.0.active = 1;
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert!(t.0.idx(y).is_some() && t.0.pl[0].veiled);
}
#[test]
fn plumb_draws_for_each_sacrifice() {
    let mut t = h(1);
    t.put(0, "Snake 1/1", 3);
    t.hand(0, "Plumb the Forbidden");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 4)));
    t.cast(2);
    assert_eq!((t.n(0, "Snake 1/1"), t.0.pl[0].hand.len(), t.life(0)), (1, 3, 37));
}
#[test]
fn warp_leaves_and_comes_back_later() {
    let mut t = h(3);
    t.hand(0, "Susurian Voidborn");
    t.cast(1);
    assert_eq!((t.n(0, "Susurian Voidborn"), t.untapped(0)), (1, 6));
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    assert_eq!((t.n(0, "Susurian Voidborn"), t.0.pl[0].exile.len()), (0, 1));
    t.0.active = 0;
    assert!(!t.0.legal(0, Action::Cast(From::Exile(0), 1)) && t.0.legal(0, Action::Cast(From::Exile(0), 0)));
}
#[test]
fn fights_and_lands_on_the_back() {
    let mut t = h(2);
    t.put(0, "Snake 1/1", 1);
    t.put(1, "Dragon 5/5", 1);
    t.hand(0, "Bridgeworks Battle");
    t.cast(0);
    assert_eq!((t.n(1, "Dragon 5/5"), t.n(0, "Snake 1/1")), (0, 0));
    t.hand(0, "Khalni Ambush");
    t.0.act(0, Action::Land(From::Hand(0)));
    assert_eq!(t.n(0, "Khalni Territory"), 1);
}
#[test]
fn blast_zone_and_fabled_passage() {
    let mut t = h(2);
    let z = t.put(0, "Blast Zone", 1);
    t.put(1, "Sol Ring", 1);
    t.put(1, "Mind Stone", 1);
    activate(&mut t, z, 1, 0);
    assert_eq!((t.n(1, "Sol Ring"), t.n(1, "Mind Stone")), (0, 1));
    let f = t.put(0, "Fabled Passage", 1);
    let had = t.untapped(0);
    activate(&mut t, f, 0, 0);
    assert_eq!(t.untapped(0), had);
    let mut t = h(1);
    let f = t.put(0, "Fabled Passage", 1);
    activate(&mut t, f, 0, 0);
    assert_eq!(t.untapped(0), 2);
}
#[test]
fn cauldron_and_ferocity_bring_creatures_back() {
    let mut t = h(2);
    let c = t.put(0, "Cauldron of Essence", 1);
    let s = t.put(0, "Snake 1/1", 1);
    assert!(!t.0.legal(0, Action::Ability(c, 0, s as i32)));
    let g = t.c("Carnifex Demon");
    t.0.pl[0].gy.push(g);
    activate(&mut t, c, 0, s);
    assert_eq!((t.n(0, "Carnifex Demon"), t.life(0), t.life(2)), (1, 41, 39));
    let mut t = h(1);
    let y = t.put(0, YAWG, 1);
    t.hand(0, "Ferocity of the Hunt");
    t.cast(0);
    assert_eq!(t.pt(y), (3, 4));
    die(&mut t, y);
    assert_eq!((t.n(0, YAWG), t.n(0, "Ferocity of the Hunt")), (1, 0));
}
#[test]
fn despair_from_the_graveyard() {
    let mut t = h(2);
    let s = t.put(0, "Snake 1/1", 1);
    t.hand(0, "Driven");
    t.cast(0);
    t.hit(&[(s, 1)]);
    assert_eq!(t.0.pl[0].hand.len(), 1);
    let mut t = h(2);
    let s = t.put(0, "Snake 1/1", 1);
    let d = t.c("Driven");
    t.0.pl[0].gy.push(d);
    t.hand(1, "Mountain");
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    t.hit(&[(s, 1)]);
    assert_eq!((t.0.pl[1].hand.len(), t.0.pl[0].hand.len(), t.0.pl[0].gone.len()), (0, 0, 1));
}
#[test]
fn profane_tutor_only_with_suspend() {
    let mut t = h(1);
    t.hand(0, "Profane Tutor");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)) && t.0.legal(0, Action::HandAbility(0, 0)));
    t.0.act(0, Action::HandAbility(0, 0));
    assert_eq!(t.0.pl[0].suspended.len(), 1);
}
#[test]
fn bats_see_tokens_come_and_go() {
    let mut t = h(0);
    t.put(0, "Mirkwood Bats", 1);
    let y = t.put(0, YAWG, 1);
    let s = t.put(0, "Snake 1/1", 1);
    activate(&mut t, y, 0, s);
    assert_eq!(t.life(1), 39);
    t.put(0, "Pitiless Plunderer", 1);
    let s = t.put(0, ELF, 1);
    die(&mut t, s);
    assert_eq!(t.life(1), 38);
}

// ---- combos
#[test]
fn blowfly_drains_the_table() {
    for (maker, drain) in [("Nest of Scarabs", "Blood Artist"), ("Flourishing Defenses", "Obelisk Spider"), (HAPATRA, "Mirkwood Bats")] {
        let mut t = h(0);
        t.0.pl[0].cmd_zone = false;
        t.put(0, "Blowfly Infestation", 1);
        t.put(0, maker, 1);
        t.put(0, drain, 1);
        t.put(0, "Snake 1/1", 1);
        let s = t.put(0, "Snake 1/1", 1);
        // it triggers off a counter that kills a token while another one is there
        minus(&mut t, s, 1, 0);
        assert!(t.0.over && t.0.pl[0].alive, "{maker} {drain}");
    }
}
#[test]
fn blowfly_needs_a_payoff_and_a_second_token() {
    // no drain
    let mut t = h(0);
    t.put(0, "Blowfly Infestation", 1);
    t.put(0, "Nest of Scarabs", 1);
    let s = t.put(0, "Snake 1/1", 2);
    minus(&mut t, s, 1, 0);
    assert_eq!((out(&t), t.0.over), (0, false));
    // no token maker
    let mut t = h(0);
    t.put(0, "Blowfly Infestation", 1);
    t.put(0, "Blood Artist", 1);
    let s = t.put(0, "Snake 1/1", 2);
    minus(&mut t, s, 1, 0);
    assert_eq!(out(&t), 0);
    // nothing else with toughness 1 as it triggers
    let mut t = h(0);
    t.put(0, "Blowfly Infestation", 1);
    t.put(0, "Nest of Scarabs", 1);
    t.put(0, "Obelisk Spider", 1);
    let s = t.put(0, "Snake 1/1", 1);
    minus(&mut t, s, 1, 0);
    assert_eq!(out(&t), 0);
}
#[test]
fn blowfly_is_answered() {
    let mut t = h(0);
    commander(&mut t);
    t.put(0, "Blowfly Infestation", 1);
    t.put(0, "Blood Artist", 1);
    t.put(1, "Swamp", 2);
    t.hand(1, "Go for the Throat");
    let s = t.put(0, "Snake 1/1", 2);
    minus(&mut t, s, 1, 0);
    assert_eq!((out(&t), t.0.pl[1].hand.len()), (0, 0));
}
#[test]
fn blowfly_makes_treasures_and_charges_the_tools() {
    let mut t = h(0);
    t.put(0, "Blowfly Infestation", 1);
    t.put(0, "Nest of Scarabs", 1);
    t.put(0, "Pitiless Plunderer", 1);
    let s = t.put(0, "Snake 1/1", 2);
    minus(&mut t, s, 1, 0);
    assert!(t.n(0, "Treasure") >= 25 && !t.0.over);
    let mut t = h(3);
    t.put(0, "Blowfly Infestation", 1);
    t.put(0, "Nest of Scarabs", 1);
    let w = t.put(0, "Wickersmith's Tools", 1);
    let s = t.put(0, "Snake 1/1", 2);
    minus(&mut t, s, 1, 0);
    assert!(at(&t, w).charge >= 40);
    activate(&mut t, w, 0, 0);
    assert!(t.n(0, "Scarecrow 2/2") >= 40);
}
#[test]
fn scurry_oak_and_the_denizen() {
    let mut t = h(2);
    t.put(0, "Scurry Oak", 1);
    t.hand(0, "Ivy Lane Denizen");
    t.cast(0);
    assert!(t.n(0, "Squirrel 1/1") >= 123 && !t.0.over);
    // the other order
    let mut t = h(2);
    t.put(0, "Ivy Lane Denizen", 1);
    t.hand(0, "Scurry Oak");
    t.cast(0);
    assert!(t.n(0, "Squirrel 1/1") >= 123);
    // alone: one Squirrel for evolving
    let mut t = h(2);
    t.put(0, "Scurry Oak", 1);
    t.hand(0, "Collector Ouphe");
    t.cast(0);
    assert_eq!(t.n(0, "Squirrel 1/1"), 1);
    // with the Bats that is the end
    let mut t = h(2);
    t.put(0, "Scurry Oak", 1);
    t.put(0, "Mirkwood Bats", 1);
    t.hand(0, "Ivy Lane Denizen");
    t.cast(0);
    assert!(t.0.over);
    // answered
    let mut t = h(2);
    t.put(0, "Scurry Oak", 1);
    t.put(1, "Swamp", 2);
    t.hand(1, "Go for the Throat");
    t.hand(0, "Ivy Lane Denizen");
    t.cast(0);
    assert_eq!((t.n(0, "Squirrel 1/1"), t.n(0, "Scurry Oak") + t.n(0, "Ivy Lane Denizen")), (0, 1));
}
#[test]
fn yawgmoth_and_scurry_oak() {
    let go = |drain: &str, others: usize| {
        let mut t = h(2);
        t.put(0, "Scurry Oak", 1);
        t.put(0, drain, 1);
        t.put(0, ELF, others);
        t.hand(0, YAWG);
        t.cast(0);
        t
    };
    // Yawgmoth makes the Oak evolve; two others to start with, each Squirrel is the next sacrifice
    let t = go("Zulaport Cutthroat", 2);
    assert!(t.0.over && t.0.pl[0].alive);
    let t = go("Collector Ouphe", 2);
    assert!(!t.0.over && t.n(0, "Squirrel 1/1") == 1);
    let t = go("Zulaport Cutthroat", 0);
    assert!(!t.0.over);
}
const CHAIN: &str = "Yawgmoth's chain with a drain";
#[test]
fn yawgmoths_chain_with_a_drain() {
    let mut t = h(0);
    t.put(0, YAWG, 1);
    t.put(0, "Snake 1/1", 2);
    t.put(0, "Zulaport Cutthroat", 1);
    t.0.pl[0].life = 5;
    let k = combo(&t, CHAIN);
    assert!(!t.0.combo_ready(0, k));
    t.put(0, "Nest of Scarabs", 1);
    commander(&mut t);
    assert!(t.0.combo_ready(0, k) && t.0.actions(0, true).contains(&Action::Combo(k)));
    // two makers: a sacrifice and a counter on a token are both replaced; two drains for each card
    let had = t.0.pl[0].library.len();
    t.0.act(0, Action::Combo(k));
    assert!(t.0.over && t.0.pl[0].alive && had - t.0.pl[0].library.len() <= 21);
}
#[test]
fn yawgmoths_chain_with_one_maker_uses_what_opponents_have() {
    let mut t = h(0);
    t.put(0, YAWG, 1);
    t.put(0, "Snake 1/1", 1);
    t.put(0, "Bastion of Remembrance", 1);
    t.put(0, "Nest of Scarabs", 1);
    let e = t.put(1, "Dragon 5/5", 2);
    let k = combo(&t, CHAIN);
    t.0.act(0, Action::Combo(k));
    // each counter on a Dragon is a new Insect
    assert!(t.0.idx(e).is_none() && t.n(1, "Dragon 5/5") == 0 && t.life(2) <= 30 && !t.0.over);
}
#[test]
fn yawgmoths_chain_is_answered() {
    let mut t = h(0);
    let y = t.put(0, YAWG, 1);
    t.put(0, "Snake 1/1", 2);
    t.put(0, "Blood Artist", 1);
    t.put(0, "Nest of Scarabs", 1);
    commander(&mut t);
    t.put(2, "Swamp", 2);
    t.hand(2, "Go for the Throat");
    t.0.act(0, Action::Combo(combo(&t, CHAIN)));
    assert!(!t.0.over && t.0.pl[2].hand.is_empty() && (t.0.idx(y).is_none() || t.0.pl[0].cmd_zone || t.n(0, "Blood Artist") == 0));
}
#[test]
fn yawgmoth_and_the_wolf() {
    let mut t = h(0);
    t.put(0, YAWG, 1);
    t.put(0, "Young Wolf", 1);
    t.put(0, "Zulaport Cutthroat", 1);
    let k = combo(&t, "Yawgmoth's chain with Young Wolf");
    assert!(!t.0.combo_ready(0, k));
    t.put(0, "Nest of Scarabs", 1);
    t.put(0, "Insect 1/1", 1);
    assert!(t.0.combo_ready(0, k));
    t.0.act(0, Action::Combo(k));
    assert!(t.0.over && t.0.pl[0].alive);
    // without a drain it is cards for life
    let mut t = h(0);
    t.put(0, YAWG, 1);
    t.put(0, "Young Wolf", 1);
    t.put(0, "Nest of Scarabs", 1);
    t.put(0, "Insect 1/1", 1);
    t.0.act(0, Action::Combo(k));
    assert!(!t.0.over && t.0.pl[0].hand.len() >= 3 && t.life(0) == 40 - t.0.pl[0].hand.len() as i32);
}
#[test]
fn the_pilot_finds_the_last_piece() {
    // Diabolic Tutor with everything but a drain
    let mut t = h(4);
    commander(&mut t);
    t.put(0, YAWG, 1);
    t.put(0, "Snake 1/1", 3);
    t.put(0, "Nest of Scarabs", 1);
    t.hand(0, "Diabolic Tutor");
    t.0.main_phase();
    assert!(t.0.over && t.0.pl[0].alive);
    let mut t = h(4);
    t.put(0, "Scurry Oak", 1);
    t.hand(0, "Diabolic Tutor");
    t.0.pl[0].cmd_zone = false;
    // (it would rather have Chord of Calling, for the Denizen next turn)
    let chord = t.c("Chord of Calling");
    t.0.pl[0].library.retain(|&c| c != chord);
    t.0.main_phase();
    assert!(t.n(0, "Squirrel 1/1") >= 123);
}
#[test]
fn a_treasure_is_not_sacrificed_twice() {
    // Deadly Dispute ({1}{B}): the only Treasure can't pay for it and be the sacrifice too
    let mut t = h(0);
    t.put(0, "Swamp", 1);
    let k = t.put(0, "Treasure", 1);
    t.0.pl[0].hand.clear();
    t.hand(0, "Deadly Dispute");
    let i = 0;
    assert!(!t.0.legal(0, Action::Cast(From::Hand(i), k as i32)));
    let k = t.put(0, "Treasure", 1);
    assert!(t.0.legal(0, Action::Cast(From::Hand(i), k as i32)));
    t.0.act(0, Action::Cast(From::Hand(i), k as i32));
    assert_eq!(t.n(0, "Treasure"), 1); // the one it makes
}
#[test]
fn a_treasure_does_not_feed_a_filter_for_nothing() {
    // sacrificed for an ability without mana cost, with a filter land that only the Treasure could feed
    let mut t = T::of("satya");
    t.put(0, "Skycloud Expanse", 1);
    let k = t.put(0, "Treasure", 1);
    let f = t.put(0, "Professional Face-Breaker", 1);
    activate(&mut t, f, 0, k);
    assert_eq!((t.n(0, "Treasure"), t.0.pl[0].exile.len()), (0, 1));
    assert!(!at(&t, t.0.bf[0].id).tapped);
}
#[test]
fn hapatra_pods_are_sound() {
    conserved(["hapatra", "giada", "ghalta", "lathliss"], 0..30);
    conserved(["hapatra", "sai", "gisa", "hapatra"], 50..70);
    conserved(["hapatra", "hermes", "borg", "gornog"], 80..95);
}

// ---- finishing the table
#[test]
fn a_chain_that_wins_spends_everything() {
    let mut t = h(0);
    t.put(0, YAWG, 1);
    t.put(0, "Snake 1/1", 1);
    t.put(0, "Zulaport Cutthroat", 1);
    t.put(0, "Nest of Scarabs", 1);
    t.put(0, "Evolution Sage", 1);
    t.put(0, "Dragon 5/5", 1);
    let k = combo(&t, CHAIN);
    // nobody else has a creature: the counters go on her own, and those die for it in the end
    for q in 1..4 { t.0.pl[q].life = 9 }
    t.0.act(0, Action::Combo(k));
    assert!(t.0.over && t.0.pl[0].alive);
    // not enough for anybody: nothing is thrown away
    let mut t = h(0);
    t.put(0, YAWG, 1);
    t.put(0, "Snake 1/1", 1);
    t.put(0, "Zulaport Cutthroat", 1);
    t.put(0, "Nest of Scarabs", 1);
    t.put(0, "Dragon 5/5", 1);
    t.0.act(0, Action::Combo(k));
    assert!(!t.0.over && t.n(0, YAWG) == 1 && t.n(0, "Zulaport Cutthroat") == 1 && t.n(0, "Dragon 5/5") == 1);
}
#[test]
fn the_tools_wait_for_the_turn_before_hers() {
    let mut t = h(3);
    let w = t.put(0, "Wickersmith's Tools", 1);
    let i = t.0.idx(w).unwrap();
    t.0.bf[i].charge = 12;
    t.hand(0, "Glissa Sunslayer");
    // 7 mana with the Tools, which cost {5} and tap: Glissa would take what they need
    t.0.phase = Phase::Main1;
    t.0.main_phase();
    assert_eq!((t.n(0, "Scarecrow 2/2"), t.n(0, "Glissa Sunslayer"), t.n(0, "Wickersmith's Tools")), (0, 0, 1));
    // not at the first opponent's end step, but at the last one's
    t.0.end_step = true;
    t.0.active = 1;
    t.0.end_step_instants();
    assert_eq!(t.n(0, "Scarecrow 2/2"), 0);
    t.0.active = 3;
    t.0.end_step_instants();
    assert_eq!(t.n(0, "Scarecrow 2/2"), 12);
}
#[test]
fn a_crowd_kills_everybody_at_once() {
    let mut t = h(2);
    t.put(0, "Scurry Oak", 1);
    t.put(1, ELF, 3);
    t.hand(0, "Ivy Lane Denizen");
    t.cast(0);
    assert!(t.n(0, "Squirrel 1/1") >= 123);
    for m in &mut t.0.bf { m.sick = false }
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert!(t.0.over && t.0.pl[0].alive);
    // two left, each with a creature that could block and kill
    let mut t = h(0);
    t.0.pl[3].alive = false;
    t.put(1, "Dragon 5/5", 1);
    t.put(2, "Dragon 5/5", 1);
    t.0.pl[1].life = 10;
    t.0.pl[2].life = 10;
    t.put(0, "Scarecrow 2/2", 12);
    for m in &mut t.0.bf { m.sick = false }
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn nothing_else_takes_the_mana_of_the_tools() {
    let mut t = h(3);
    let w = t.put(0, "Wickersmith's Tools", 1);
    let i = t.0.idx(w).unwrap();
    t.0.bf[i].charge = 12;
    commander(&mut t);
    // {4}: put a counter more on the Dragon, a Snake for Hapatra
    let c = t.put(0, "Contagion Clasp", 1);
    let e = t.put(1, "Dragon 5/5", 1);
    minus(&mut t, e, 1, 0);
    t.0.end_step = true;
    t.0.active = 1;
    t.0.end_step_instants();
    assert!(!at(&t, c).tapped && !at(&t, w).tapped);
    t.0.active = 3;
    t.0.end_step_instants();
    assert!(t.n(0, "Scarecrow 2/2") >= 12);
}

// ---- the biggest threat
/// Yawgmoth, Blood Artist, a token maker and three Snakes; the first opponent has the board, the second the least life.
fn hunt(lives: [i32; 3]) -> (T, usize) {
    let mut t = h(0);
    t.put(0, YAWG, 1);
    t.put(0, "Snake 1/1", 3);
    t.put(0, "Blood Artist", 1);
    t.put(1, "Dragon 5/5", 3);
    t.put(2, ELF, 1);
    for q in 0..3 { t.0.pl[q + 1].life = lives[q] }
    // (nothing of theirs can kill her, and she has life to pay)
    t.0.pl[0].life = 60;
    let k = combo(&t, "Yawgmoth's chain with a crowd");
    (t, k)
}
#[test]
fn the_threat_is_what_everybody_sees() {
    let (mut t, _) = hunt([40, 3, 40]);
    assert_eq!(t.0.biggest_threat(0), Some(1));
    // the cards in a hand don't count, only how many
    let was = t.0.threat(0, 2);
    t.hand(2, "Dragon 5/5");
    let one = t.0.threat(0, 2);
    t.0.pl[2].hand.clear();
    t.hand(2, "Swamp");
    assert!(one > was && t.0.threat(0, 2) == one);
}
#[test]
fn a_chain_goes_for_the_biggest_threat() {
    let (mut t, k) = hunt([3, 2, 40]);
    t.0.act(0, Action::Combo(k));
    assert!(!t.0.pl[1].alive && t.0.pl[2].alive, "lives {:?}", [t.life(1), t.life(2), t.life(3)]);
}
#[test]
fn a_chain_waits_when_it_only_kills_a_lesser_player() {
    let (mut t, k) = hunt([40, 2, 40]);
    t.0.act(0, Action::Combo(k));
    assert!(t.0.pl[2].alive);
    // unless she is about to die herself
    let (mut t, k) = hunt([40, 2, 40]);
    t.0.pl[0].life = 6;
    t.0.act(0, Action::Combo(k));
    assert!(!t.0.pl[2].alive);
}
#[test]
fn an_army_kills_two_of_three() {
    let mut t = h(0);
    let s = t.put(0, "Snake 1/1", 30);
    for m in &mut t.0.bf { m.sick = false }
    for (q, n) in [(1, 10), (2, 14), (3, 40)] { t.0.pl[q].life = n }
    t.put(1, ELF, 1);
    let a = t.0.choose_attacks();
    assert!(t.0.idx(s).is_some());
    t.hit(&a);
    assert!(!t.0.pl[1].alive && !t.0.pl[2].alive && t.0.pl[3].alive, "{:?}", [t.life(1), t.life(2), t.life(3)]);
}
#[test]
fn a_crowd_stands_in_front_of_a_trampler() {
    let mut t = h(0);
    let g = t.put(1, "Ghalta, Primal Hunger", 1);
    t.put(0, "Snake 1/1", 8);
    t.0.active = 1;
    // 12 tramples: three of them leave 9 of 10
    t.0.pl[0].life = 10;
    let mut b = vec![(g, 0, vec![])];
    t.0.choose_blocks(0, &mut b);
    assert_eq!(b[0].2.len(), 3);
    // eight aren't enough: the ones more would die for nothing
    t.0.pl[0].life = 4;
    let mut b = vec![(g, 0, vec![])];
    t.0.choose_blocks(0, &mut b);
    assert!(b[0].2.len() <= 1, "{}", b[0].2.len());
}
#[test]
fn a_search_finds_the_drain_that_wins() {
    let mut t = h(6);
    t.put(0, YAWG, 1);
    t.put(0, "Snake 1/1", 12);
    // with the Bats each sacrifice costs her a life, with the Cutthroat it gives that back
    t.0.pl[0].life = 5;
    for q in 1..4 { t.0.pl[q].life = 10 }
    t.0.pl[0].library = vec![t.c("Mirkwood Bats"), t.c("Zulaport Cutthroat"), t.c("Forest"), t.c("Forest")];
    for _ in 0..30 { let f = t.c("Forest"); t.0.pl[0].library.insert(0, f) }
    t.hand(0, "Chord of Calling");
    t.cast(5);
    t.0.settle();
    assert_eq!(t.n(0, "Zulaport Cutthroat"), 1);
}
#[test]
fn yawgmoth_puts_no_counter_on_himself() {
    // (protection from Humans) not enough for four life each without it
    let mut t = h(0);
    let y = t.put(0, YAWG, 1);
    t.put(0, "Snake 1/1", 1);
    t.put(0, "Zulaport Cutthroat", 1);
    t.put(0, "Nest of Scarabs", 1);
    for q in 1..4 { t.0.pl[q].life = 4 }
    t.0.act(0, Action::Combo(combo(&t, CHAIN)));
    assert!(!t.0.over && at(&t, y).counters == 0);
}
#[test]
fn a_blocker_does_not_know_the_attackers_hand() {
    let blocks = |hand: [&str; 3]| {
        let mut t = h(0);
        let z = t.put(0, "Zulaport Cutthroat", 1);
        t.put(1, ELF, 1);
        for c in hand { t.hand(0, c) }
        let mut b = vec![(z, 1, vec![])];
        t.0.choose_blocks(1, &mut b);
        b[0].2.len()
    };
    assert_eq!(blocks(["Swamp"; 3]), blocks(["Blowfly Infestation", "Ivy Lane Denizen", YAWG]));
}
#[test]
fn a_drain_takes_out_one_of_two_who_are_almost_dead() {
    let mut t = h(2);
    t.put(0, ELF, 1);
    t.put(0, YAWG, 1);
    t.put(0, "Blood Artist", 1);
    t.0.pl[1].life = 1;
    t.0.pl[2].life = 1;
    t.put(3, "Ghalta, Primal Hunger", 1);
    let i = t.0.bf.iter().position(|m| m.ctrl == 0 && t.0.def(m.card).name == ELF).unwrap();
    t.0.leave(i, How::Sacrifice);
    t.0.settle();
    assert_eq!((1..3).filter(|&q| !t.0.pl[q].alive).count(), 1);
}
#[test]
fn blowfly_aims_before_the_next_token_is_there() {
    // one Snake dies: Hapatra's new one enters by a trigger of the same death and can't be the target; Hapatra herself is the only one
    let mut t = h(0);
    commander(&mut t);
    t.put(0, "Blowfly Infestation", 1);
    t.put(0, "Blood Artist", 1);
    let s = t.put(0, "Snake 1/1", 1);
    minus(&mut t, s, 1, 0);
    assert!(!t.0.over);
    assert!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.card == t.c("Snake 1/1")).count() >= 1);
}
