//! Alena's and Gilanra's deck: partners, cascade and discover, extra combats, big creatures.
use super::*;
use crate::human::*;

const ALENA: &str = "Alena, Kessig Trapper"; // {4}{R} 4/3 first strike
const GILANRA: &str = "Gilanra, Caller of Wirewood"; // {2}{G} 1/2
const SHRIEKWOOD: &str = "Shriekwood Devourer"; // {5}{G}{G} 7/5 trample
const HELLKITE: &str = "Hellkite Charger"; // {4}{R}{R} 5/5 flying, haste
const GIGA: &str = "Gigantosaurus"; // {G}{G}{G}{G}{G} 10/10
const PARTY: &str = "Boarding Party"; // {5}{R} 6/3 haste, cascade
const ELF: &str = "Llanowar Elves";
const DORK: &str = "Dragonlord's Servant"; // {1}{R} 1/3

fn a(forests: usize, mountains: usize) -> T {
    let mut t = T::of("alena");
    t.put(0, "Forest", forests);
    t.put(0, "Mountain", mountains);
    t
}
fn library(t: &mut T, p: usize, top_first: &[&str]) {
    t.0.pl[p].library = top_first.iter().rev().map(|n| t.c(n)).collect();
}
fn count(t: &T, z: &[CardId], name: &str) -> usize { z.iter().filter(|&&c| c == t.c(name)).count() }
fn in_hand(t: &T, name: &str) -> usize { count(t, &t.0.pl[0].hand, name) }
fn at<'a>(t: &'a T, id: u32) -> &'a Perm { &t.0.bf[t.0.idx(id).unwrap()] }
fn find(t: &T, p: u8, name: &str) -> u32 { t.0.bf.iter().filter(|m| m.ctrl == p && m.card == t.c(name)).last().unwrap().id }
fn person(t: &mut T, moves: &[Move]) {
    (t.0.log, t.0.snaps) = (Some(vec![]), Some(vec![]));
    t.0.human = Some(Box::new(Human::new(0, moves.to_vec())));
}

// ---- partners
#[test]
fn both_commanders_are_cast_from_the_command_zone_with_their_own_tax() {
    let mut t = a(6, 6);
    assert!(t.0.pl[0].cmd_zone && t.0.pl[0].partner_zone);
    t.0.act(0, Action::Cast(From::Partner, 0));
    assert_eq!((t.n(0, GILANRA), t.n(0, ALENA), t.0.pl[0].cmd_zone, t.0.pl[0].partner_zone), (1, 0, true, false));
    let i = t.0.idx(find(&t, 0, GILANRA)).unwrap();
    t.0.kill(i);
    assert!(t.0.pl[0].partner_zone);
    let (g, x) = (t.c(GILANRA), t.c(ALENA));
    assert_eq!(t.0.spell_cost(0, g, From::Partner, 0).mv(), 5);
    assert_eq!(t.0.spell_cost(0, x, From::Cmd, 0).mv(), 5);
    t.0.act(0, Action::Cast(From::Cmd, 0));
    assert_eq!((t.n(0, ALENA), t.0.pl[0].cmd_zone, t.0.pl[0].partner_zone), (1, false, true));
}
#[test]
fn commander_damage_counts_for_each_commander() {
    let mut t = a(0, 0);
    let (x, g) = (t.put(0, ALENA, 1), t.put(0, GILANRA, 1));
    for id in [x, g] { let i = t.0.idx(id).unwrap(); t.0.add_counters(i, 10) }
    t.0.pl[1].life = 200;
    t.hit(&[(x, 1), (g, 1)]);
    // 14 and 11: neither is 21
    assert!(t.0.pl[1].alive);
    assert_eq!((t.0.pl[1].cmd_dmg[0], t.0.pl[1].partner_dmg[0]), (14, 11));
    for id in [x, g] { let i = t.0.idx(id).unwrap(); t.0.bf[i].tapped = false }
    t.hit(&[(x, 1)]);
    t.0.settle();
    assert!(!t.0.pl[1].alive);
}
#[test]
fn the_deck_has_two_commanders_and_100_cards() {
    let d = &db().decks[db().decks.iter().position(|d| d.slug == "alena").unwrap()];
    assert_eq!((d.cards.len(), d.partner), (98, Some(db().index[GILANRA])));
    assert_eq!(d.colors, 8 | 16);
}

// ---- mana
#[test]
fn gilanras_mana_draws_for_a_big_spell_only() {
    let mut t = a(5, 1);
    let g = t.put(0, GILANRA, 1);
    library(&mut t, 0, &["Forest", "Forest", "Forest"]);
    t.hand(0, "Vigor"); // {3}{G}{G}{G}
    t.cast(0);
    // six lands would pay for it: her mana is used all the same
    assert!(at(&t, g).tapped);
    assert_eq!(t.0.pl[0].hand.len(), 1);
    let mut t = a(3, 0);
    let g = t.put(0, GILANRA, 1);
    library(&mut t, 0, &["Forest", "Forest"]);
    t.hand(0, "Garruk's Uprising"); // {2}{G}
    t.cast(0);
    assert!(!at(&t, g).tapped && t.0.pl[0].hand.is_empty());
}
#[test]
fn alena_makes_mana_for_what_entered_this_turn() {
    let mut t = a(0, 0);
    let x = t.put(0, ALENA, 1);
    let i = t.0.idx(x).unwrap();
    t.0.bf[i].born = 0;
    assert_eq!(t.0.mana_available(0), 0);
    let g = t.put(0, GIGA, 1);
    assert_eq!(t.0.mana_available(0), 10);
    let i = t.0.idx(g).unwrap();
    t.0.bf[i].born = 0;
    assert_eq!(t.0.mana_available(0), 0);
}
#[test]
fn lands_tapped_for_mana_make_more() {
    let mut t = a(3, 1);
    t.put(0, "Groundchuck & Dirtbag", 1);
    assert_eq!(t.0.mana_available(0), 8);
    // {4}{R}{R}: only one Mountain, and the bonus is green
    t.hand(0, HELLKITE);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.0.pl[0].hand.clear();
    t.hand(0, SHRIEKWOOD);
    t.cast(0);
    assert_eq!(t.untapped(0) - 2, 0);
    let mut t = a(3, 1);
    t.put(0, "Regal Behemoth", 1);
    assert_eq!(t.0.mana_available(0), 4);
    t.0.monarch = Some(0);
    assert_eq!(t.0.mana_available(0), 8);
    t.hand(0, HELLKITE);
    t.cast(0);
    assert_eq!(t.n(0, HELLKITE), 1);
}
#[test]
fn selvala_makes_mana_and_whoever_has_the_greatest_creature_draws() {
    let mut t = a(1, 0);
    t.put(0, "Selvala, Heart of the Wilds", 1);
    t.put(0, SHRIEKWOOD, 1);
    // {G} in, seven out
    assert_eq!(t.0.mana_available(0), 7);
    let had = t.0.pl[1].hand.len();
    let (giga, dork) = (t.c(GIGA), t.c(DORK));
    t.0.enter(giga, 1, 1, 0, false, false, None);
    t.0.settle();
    assert_eq!(t.0.pl[1].hand.len(), had + 1);
    t.0.enter(dork, 1, 1, 0, false, false, None);
    t.0.settle();
    assert_eq!(t.0.pl[1].hand.len(), had + 1);
}

// ---- cascade and discover
#[test]
fn cascade_casts_the_first_cheaper_spell() {
    let mut t = a(1, 6);
    library(&mut t, 0, &["Forest", "Inferno Titan", ELF, GIGA]);
    t.hand(0, PARTY);
    t.cast(0);
    assert_eq!((t.n(0, PARTY), t.n(0, ELF), t.n(0, "Inferno Titan")), (1, 1, 0));
    // what was turned over is on the bottom, and nothing went to hand
    let l = &t.0.pl[0].library;
    assert_eq!(count(&t, l, "Forest") + count(&t, l, "Inferno Titan"), 2);
    assert_eq!((l.len(), *l.last().unwrap()), (3, t.c(GIGA)));
}
#[test]
fn cascade_happens_even_if_the_spell_is_countered() {
    let mut t = a(1, 6);
    library(&mut t, 0, &[GIGA, "Forest"]);
    t.hand(0, PARTY);
    t.put(1, "Island", 4);
    t.hand(1, "Counterspell");
    t.cast(0);
    assert_eq!((t.n(0, GIGA), t.n(0, PARTY), count(&t, &t.0.pl[0].gy, PARTY)), (1, 0, 1));
}
#[test]
fn the_phoenix_comes_back_for_a_spell_with_cascade() {
    let mut t = a(1, 6);
    library(&mut t, 0, &["Forest"]);
    let ph = t.c("Aurora Phoenix");
    t.0.pl[0].gy.push(ph);
    t.hand(0, PARTY);
    t.cast(0);
    assert_eq!((in_hand(&t, "Aurora Phoenix"), t.0.pl[0].gy.len()), (1, 0));
    let mut t = a(1, 6);
    t.0.pl[0].gy.push(ph);
    t.hand(0, "Inferno Titan");
    t.cast(0);
    assert_eq!(in_hand(&t, "Aurora Phoenix"), 0);
}
#[test]
fn discover_makes_no_treasures_and_can_go_to_hand() {
    let mut t = a(1, 6);
    library(&mut t, 0, &["Forest", "Inferno Titan", ELF, "Forest"]);
    t.hand(0, "Trumpeting Carnosaur");
    t.cast(0);
    assert_eq!((t.n(0, ELF), t.n(0, "Treasure")), (1, 0));
    // the person takes it
    let play = |m: &[Move]| {
        let mut t = a(1, 6);
        library(&mut t, 0, &[ELF, "Forest"]);
        person(&mut t, m);
        t.hand(0, "Trumpeting Carnosaur");
        t.cast(0);
        t
    };
    let t = play(&[]);
    assert!(matches!(t.0.human.as_ref().unwrap().ask, Some(Ask::Pick { .. })));
    let t = play(&[Move::Pick(vec![1])]);
    assert_eq!((t.n(0, ELF), in_hand(&t, ELF)), (0, 1));
}
#[test]
fn the_vortex_discovers_before_the_creature_is_there() {
    let mut t = a(6, 2);
    t.put(0, "Monstrous Vortex", 1);
    library(&mut t, 0, &["Ghalta, Primal Hunger", "Inferno Titan", "Forest"]);
    t.hand(0, SHRIEKWOOD); // power 7, mana value 7: the Titan has 6, and is cast too: discover 6 finds nothing
    t.cast(0);
    assert_eq!((t.n(0, SHRIEKWOOD), t.n(0, "Inferno Titan")), (1, 1));
    let mut t = a(6, 2);
    t.put(0, "Monstrous Vortex", 1);
    library(&mut t, 0, &[GIGA]);
    t.hand(0, ELF);
    t.cast(0);
    assert_eq!(t.n(0, GIGA), 0);
}
#[test]
fn chimil_discovers_at_the_end_and_protects_spells() {
    let mut t = a(1, 6);
    t.put(0, "Chimil, the Inner Sun", 1);
    library(&mut t, 0, &[GIGA, "Forest"]);
    t.put(1, "Island", 4);
    t.hand(1, "Counterspell");
    t.hand(0, "Inferno Titan");
    t.cast(0);
    assert_eq!(t.n(0, "Inferno Titan"), 1);
    t.0.end_turn();
    assert_eq!(t.n(0, GIGA), 1);
}
#[test]
fn oblivion_sower_takes_lands_as_it_is_cast() {
    let mut t = a(3, 3);
    let m = t.c("Mountain");
    for q in 1..4 { t.0.pl[q].library = vec![m; 20] }
    t.0.pl[1].gone.push(m);
    t.hand(0, "Oblivion Sower");
    t.cast(0);
    let n = t.0.bf.iter().filter(|x| x.ctrl == 0 && x.owner != 0).count();
    assert!(n == 4 || n == 5, "{n}");
}
#[test]
fn primal_surge_goes_on_until_a_spell() {
    let mut t = a(8, 2);
    let mut l = vec![ELF, "Forest", GIGA, "Rishkar's Expertise", "Vigor"];
    l.extend(["Forest"; 20]);
    library(&mut t, 0, &l);
    t.hand(0, "Primal Surge");
    t.cast(0);
    assert_eq!((t.n(0, ELF), t.n(0, "Forest"), t.n(0, GIGA), t.n(0, "Vigor")), (1, 9, 1, 0));
    assert_eq!(count(&t, &t.0.pl[0].gone, "Rishkar's Expertise"), 1);
}

// ---- what enters
#[test]
fn defense_of_the_heart_fetches_two_creatures() {
    let mut t = a(0, 0);
    t.put(0, "Defense of the Heart", 1);
    library(&mut t, 0, &["Forest", ELF, GIGA, "Vigor", "Forest"]);
    t.put(1, DORK, 2);
    t.0.turn = 4;
    t.0.active = 0;
    t.0.begin_turn();
    assert_eq!(t.n(0, "Defense of the Heart"), 1);
    t.put(1, DORK, 1);
    library(&mut t, 0, &["Forest", ELF, GIGA, "Vigor", "Forest"]);
    t.0.begin_turn();
    assert_eq!((t.n(0, "Defense of the Heart"), t.n(0, GIGA), t.n(0, "Vigor"), t.n(0, ELF)), (0, 1, 1, 0));
}
#[test]
fn wild_pair_finds_the_same_total() {
    let mut t = a(1, 7);
    t.put(0, "Wild Pair", 1);
    library(&mut t, 0, &[ELF, GIGA, SHRIEKWOOD, "Forest"]);
    t.hand(0, "Inferno Titan"); // 6/6, and 7/5
    t.cast(0);
    assert_eq!((t.n(0, SHRIEKWOOD), t.n(0, GIGA)), (1, 0));
    // not cast from hand
    library(&mut t, 0, &[SHRIEKWOOD]);
    let v = t.c("Vigor");
    t.0.enter(v, 0, 0, 0, false, false, None);
    t.0.settle();
    assert_eq!(t.n(0, SHRIEKWOOD), 1);
}
#[test]
fn kodama_puts_one_more_permanent_and_that_is_all() {
    let mut t = a(0, 0);
    t.put(0, "Kodama of the East Tree", 1);
    for _ in 0..3 { t.hand(0, "Forest") }
    t.0.act(0, Action::Land(From::Hand(0)));
    t.0.settle();
    // the second Forest came with it, the third stays
    assert_eq!((t.n(0, "Forest"), in_hand(&t, "Forest")), (2, 1));
}
#[test]
fn ragebeast_makes_newcomers_fight() {
    let mut t = a(3, 4);
    t.put(0, "Gruul Ragebeast", 1);
    t.put(1, HELLKITE, 1);
    t.hand(0, "Inferno Titan");
    t.cast(0);
    assert_eq!((t.n(1, HELLKITE), t.n(0, "Inferno Titan")), (0, 1));
}
#[test]
fn bane_grows_for_each_permanent_destroyed() {
    let mut t = a(6, 0);
    t.put(1, "Sol Ring", 1);
    t.put(2, "Dragon Tempest", 1);
    t.hand(0, "Bane of Progress");
    t.cast(0);
    assert_eq!((t.n(1, "Sol Ring"), t.n(2, "Dragon Tempest")), (0, 0));
    assert_eq!(t.pt(find(&t, 0, "Bane of Progress")), (4, 4));
}
#[test]
fn hands_and_toughness_count_for_those_that_enter_small() {
    let mut t = a(6, 0);
    for q in 0..4 { t.0.pl[q].hand.clear() }
    for _ in 0..5 { t.hand(1, "Forest") }
    t.hand(0, "Realm Seekers");
    t.hand(0, "Forest");
    t.cast(0);
    assert_eq!(t.pt(find(&t, 0, "Realm Seekers")), (6, 6));
    let mut t = a(6, 0);
    t.put(0, GIGA, 1);
    t.put(0, ELF, 1);
    t.hand(0, "Towering Titan");
    t.cast(0);
    assert_eq!(t.pt(find(&t, 0, "Towering Titan")), (11, 11));
}
#[test]
fn tribute_is_the_opponents_choice() {
    let mut t = a(6, 0);
    t.hand(0, "Nessian Wilds Ravager");
    t.put(1, HELLKITE, 1);
    t.cast(0);
    let grown = t.pt(find(&t, 0, "Nessian Wilds Ravager")).0 == 12;
    assert!(grown != (t.n(1, HELLKITE) == 0), "both or neither");
}

// ---- damage
#[test]
fn vigor_turns_damage_into_counters() {
    let mut t = a(0, 0);
    let v = t.put(0, "Vigor", 1);
    let e = t.put(0, ELF, 1);
    let src = t.0.view(t.0.idx(v).unwrap());
    let i = t.0.idx(e).unwrap();
    t.0.dmg_perm(i, 3, &src);
    assert_eq!(t.pt(e), (1, 1));
    t.0.settle();
    assert_eq!(t.pt(e), (4, 4));
    // not itself; and it goes back into the library
    t.0.pl[0].library.clear();
    let i = t.0.idx(v).unwrap();
    t.0.dmg_perm(i, 6, &src);
    t.0.settle();
    assert_eq!((t.n(0, "Vigor"), t.0.pl[0].gy.len(), t.0.pl[0].library.len()), (0, 0, 1));
}
#[test]
fn the_duo_doubles_damage_to_opponents() {
    let mut t = a(0, 0);
    let d = t.put(0, "Fiendish Duo", 1);
    let l = t.life(1);
    t.hit(&[(d, 1)]);
    assert_eq!(l - t.life(1), 10);
    // not to its controller, and not to creatures
    let h = t.put(1, HELLKITE, 1);
    let src = t.0.view(t.0.idx(h).unwrap());
    let (mine, other) = (t.life(0), t.life(2));
    t.0.dmg_player(0, 3, &src, false);
    t.0.dmg_player(2, 3, &src, false);
    assert_eq!((mine - t.life(0), other - t.life(2)), (3, 6));
}
#[test]
fn hydra_omnivore_hits_everybody() {
    let mut t = a(0, 0);
    let h = t.put(0, "Hydra Omnivore", 1);
    let l = [1, 2, 3].map(|q| t.life(q));
    t.hit(&[(h, 2)]);
    assert_eq!([1, 2, 3].map(|q| l[q - 1] - t.life(q)), [8, 8, 8]);
}
#[test]
fn siege_behemoth_goes_past_blockers() {
    let mut t = a(0, 0);
    let (s, g) = (t.put(0, "Siege Behemoth", 1), t.put(0, GIGA, 1));
    let b = t.put(1, DORK, 1);
    for (id, q) in [(s, 1u8), (g, 1)] { let i = t.0.idx(id).unwrap(); t.0.bf[i].attacking = Some(q) }
    let l = t.life(1);
    t.0.combat_damage(&[(s, 1, vec![]), (g, 1, vec![b])]);
    assert_eq!(l - t.life(1), 17);
    // without it the blocker takes it all
    let mut t = a(0, 0);
    let g = t.put(0, GIGA, 1);
    let b = t.put(1, DORK, 1);
    let i = t.0.idx(g).unwrap();
    t.0.bf[i].attacking = Some(1);
    let l = t.life(1);
    t.0.combat_damage(&[(g, 1, vec![b])]);
    assert_eq!(l, t.life(1));
}
#[test]
fn borborygmos_throws_lands() {
    let mut t = a(0, 0);
    let b = t.put(0, "Borborygmos Enraged", 1);
    assert!(!t.0.legal(0, Action::Ability(b, 0, 0)));
    t.hand(0, GIGA);
    assert!(!t.0.legal(0, Action::Ability(b, 0, 0)));
    t.hand(0, "Forest");
    t.0.pl[1].life = 3;
    t.0.act(0, Action::Ability(b, 0, 0));
    t.0.settle();
    assert_eq!((t.0.pl[1].alive, in_hand(&t, "Forest"), in_hand(&t, GIGA)), (false, 0, 1));
    library(&mut t, 0, &["Forest", GIGA, "Mountain", "Forest"]);
    t.hit(&[(b, 2)]);
    assert_eq!((in_hand(&t, "Forest"), in_hand(&t, "Mountain"), t.0.pl[0].library.len()), (1, 1, 1));
}
#[test]
fn ruric_thar_hits_any_player_for_a_noncreature_spell() {
    let mut t = a(6, 0);
    t.put(1, "Ruric Thar, the Unbowed", 1);
    let l = t.life(0);
    t.hand(0, "Garruk's Uprising");
    t.cast(0);
    assert_eq!(l - t.life(0), 6);
    t.hand(0, ELF);
    t.cast(0);
    assert_eq!(l - t.life(0), 6);
}
#[test]
fn a_shield_counter_moves_and_saves() {
    let mut t = a(0, 0);
    let c = t.put(0, "Diamond City", 1);
    let g = t.put(0, GIGA, 1);
    t.0.pl[0].newcomers = 1;
    assert!(!t.0.legal(0, Action::Ability(c, 0, 0)));
    t.0.pl[0].newcomers = 2;
    t.0.act(0, Action::Ability(c, 0, 0));
    assert_eq!((at(&t, c).shields, at(&t, g).shields), (0, 1));
    let src = t.0.view(t.0.idx(g).unwrap());
    let i = t.0.idx(g).unwrap();
    t.0.dmg_perm(i, 50, &src);
    t.0.settle();
    assert_eq!((at(&t, g).shields, at(&t, g).dmg), (0, 0));
}

// ---- the attack
#[test]
fn moraug_adds_a_combat_for_each_land() {
    let mut t = a(0, 0);
    let m = t.put(0, "Moraug, Fury of Akoum", 1);
    t.hand(0, "Forest");
    t.0.phase = Phase::Main2;
    let i = t.0.idx(m).unwrap();
    (t.0.bf[i].tapped, t.0.bf[i].strikes) = (true, 1);
    t.0.act(0, Action::Land(From::Hand(0)));
    t.0.settle();
    assert_eq!(t.pt(m), (7, 6));
    assert!(t.0.next_phase() && t.0.phase == Phase::Combat);
    let before: i32 = (1..4).map(|q| t.life(q)).sum();
    t.0.combats(None);
    // attacked for the second time
    assert_eq!(before - (1..4).map(|q| t.life(q)).sum::<i32>(), 8);
    assert!(!t.0.next_phase());
    // not in combat
    let f = t.c("Forest");
    t.0.phase = Phase::Combat;
    t.0.enter(f, 0, 0, 0, false, false, None);
    t.0.settle();
    assert!(t.0.next_phase() && t.0.phase == Phase::Main2);
}
#[test]
fn with_moraug_lands_wait_for_the_second_main_phase() {
    let mut t = a(3, 3);
    t.put(0, "Moraug, Fury of Akoum", 1);
    for q in 1..4 { t.0.pl[q].life = 100 }
    t.hand(0, "Forest");
    t.0.finish_turn();
    // 7 and 8
    assert_eq!((1..4).map(|q| t.life(q)).sum::<i32>(), 285);
}
#[test]
fn jurin_must_be_blocked_and_counts_their_creatures() {
    let mut t = a(0, 0);
    let j = t.put(0, "Jurin, Leading the Charge", 1); // 4/6
    let g = t.put(0, GIGA, 1);
    t.put(1, DORK, 3);
    let l = t.life(1);
    t.hit(&[(j, 1), (g, 1)]);
    // a Servant had to block; the others may chump
    assert!(t.n(1, DORK) < 3);
    assert!(l - t.life(1) == 13 || t.life(1) == l, "{}", l - t.life(1));
}
#[test]
fn doors_and_raph_bring_creatures_into_the_attack() {
    let mut t = a(0, 0);
    let e = t.put(0, ELF, 1);
    t.put(0, "Doors of Durin", 1);
    library(&mut t, 0, &["Forest", GIGA, "Forest"]);
    let l: i32 = (1..4).map(|q| t.life(q)).sum();
    t.hit(&[(e, 1)]);
    assert_eq!(l - (1..4).map(|q| t.life(q)).sum::<i32>(), 11);
    let g = find(&t, 0, GIGA);
    // Llanowar Elves: hexproof until the next turn
    assert!(at(&t, g).kw & HEXPROOF != 0 && at(&t, g).kw & TRAMPLE == 0 && at(&t, g).tapped);
    t.0.begin_turn();
    assert!(at(&t, g).kw & HEXPROOF == 0);
    let mut t = a(0, 0);
    let r = t.put(0, "Raph & Mikey, Troublemakers", 1);
    library(&mut t, 0, &["Forest", "Mountain", GIGA, ELF]);
    t.hit(&[(r, 1)]);
    assert_eq!((t.n(0, GIGA), t.n(0, ELF), t.0.pl[0].library.len()), (1, 0, 3));
}
#[test]
fn the_cube_casts_up_to_the_greatest_power() {
    let mut t = a(0, 0);
    t.put(0, "Cosmic Cube", 1);
    let g = t.put(0, "Inferno Titan", 1);
    library(&mut t, 0, &["Forest", SHRIEKWOOD, GIGA, "Forest", "Forest", "Forest", "Vigor"]);
    t.hit(&[(g, 1)]);
    assert_eq!((t.n(0, GIGA), t.n(0, SHRIEKWOOD), t.0.pl[0].library.len()), (1, 0, 6));
}
#[test]
fn rhino_draws_after_a_big_spell() {
    let mut t = a(0, 0);
    let r = t.put(0, "Rhino, Barreling Brute", 1);
    t.0.pl[0].hand.clear();
    t.hit(&[(r, 1)]);
    assert_eq!(t.0.pl[0].hand.len(), 0);
    t.0.pl[0].cast_peak = 4;
    let i = t.0.idx(r).unwrap();
    t.0.bf[i].tapped = false;
    t.hit(&[(r, 1)]);
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn emissary_turns_a_spell_of_the_chosen_opponent_around() {
    let mut t = a(0, 0);
    let e = t.put(0, "Emissary of Grudges", 1);
    let g = t.put(0, GIGA, 1);
    let b = t.put(1, HELLKITE, 1);
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].foe = Some(2);
    // another opponent's removal
    t.put(1, "Swamp", 2);
    t.put(2, "Swamp", 2);
    t.0.active = 1;
    t.hand(1, "Go for the Throat");
    let k = t.0.pl[1].hand.len() - 1;
    t.0.act(1, Action::Cast(From::Hand(k), 0));
    assert_eq!(t.n(0, GIGA) + t.n(0, "Emissary of Grudges"), 1);
    let _ = (g, b);
    let mut t = a(0, 0);
    let e = t.put(0, "Emissary of Grudges", 1);
    t.put(0, GIGA, 1);
    t.put(1, HELLKITE, 1);
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].foe = Some(1);
    t.put(1, "Swamp", 2);
    t.0.active = 1;
    t.hand(1, "Go for the Throat");
    let k = t.0.pl[1].hand.len() - 1;
    t.0.act(1, Action::Cast(From::Hand(k), 0));
    assert_eq!((t.n(0, GIGA), t.n(1, HELLKITE), at(&t, e).foe), (1, 0, None));
}

// ---- the combo
fn charge(lands: usize, pieces: &[&str]) -> T {
    let mut t = a(lands - 2, 2);
    let ids: Vec<u32> = pieces.iter().map(|n| t.put(0, n, 1)).collect();
    for q in 1..4 { t.0.pl[q].life = 60 }
    t.hit(&ids.iter().map(|&i| (i, 1)).collect::<Vec<_>>());
    t
}
#[test]
fn endless_combats_with_seven_lands() {
    let t = charge(7, &[HELLKITE, SHRIEKWOOD]);
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn no_endless_combats_without_a_piece_or_with_six_lands() {
    for t in [charge(6, &[HELLKITE, SHRIEKWOOD]), charge(7, &[HELLKITE, GIGA]), charge(7, &[SHRIEKWOOD, GIGA])] {
        assert!(!t.0.over);
        assert!((1..4).map(|q| t.life(q)).sum::<i32>() > 100);
    }
}
#[test]
fn six_lands_are_enough_with_groundchuck() {
    let t = charge(6, &[HELLKITE, SHRIEKWOOD, "Groundchuck & Dirtbag"]);
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn tapped_lands_are_untapped_first() {
    let mut t = a(5, 2);
    let (h, s) = (t.put(0, HELLKITE, 1), t.put(0, SHRIEKWOOD, 1));
    for m in &mut t.0.bf { if m.types & LAND != 0 { m.tapped = true } }
    t.hit(&[(h, 1), (s, 1)]);
    assert!(t.0.over || (1..4).map(|q| t.life(q)).sum::<i32>() < 60);
}
#[test]
fn a_blocker_that_kills_the_charger_ends_it() {
    let mut t = a(5, 2);
    let (h, s) = (t.put(0, HELLKITE, 1), t.put(0, SHRIEKWOOD, 1));
    for q in 1..4 { t.0.pl[q].life = 60 }
    t.put(1, "Lathliss, Dragon Queen", 2); // flying 6/6
    t.put(1, "Scourge of Valkas", 1);
    t.hit(&[(h, 1), (s, 1)]);
    assert!(!t.0.over);
}
#[test]
fn defense_of_the_heart_fetches_the_combo() {
    let mut t = a(5, 2);
    t.put(0, "Defense of the Heart", 1);
    library(&mut t, 0, &["Forest", ELF, HELLKITE, "Vigor", "Inferno Titan", SHRIEKWOOD, GIGA, "Forest"]);
    t.put(1, DORK, 3);
    t.0.begin_turn();
    assert_eq!((t.n(0, HELLKITE), t.n(0, SHRIEKWOOD)), (1, 1));
}
#[test]
fn games_are_sound() {
    conserved(["alena", "sai", "gisa", "ghalta"], 0..15);
    conserved(["lathliss", "alena", "brago", "sidisi"], 20..35);
    conserved(["hermes", "wort", "alena", "alena"], 40..50);
}
#[test]
fn lands_that_are_still_needed_are_not_discarded() {
    let mut t = a(1, 4);
    for c in ["Mountain", "Inferno Titan", GIGA, "Vigor", SHRIEKWOOD] { t.hand(0, c); }
    assert_ne!(t.0.worst_card(0), Some(0));
}
#[test]
fn a_land_that_lets_something_be_cast_comes_first() {
    // Cinder Glade would enter tapped with one basic
    let mut t = a(0, 1);
    for c in ["Cinder Glade", "Mountain", "Copperline Gorge", ELF] { t.hand(0, c); }
    t.0.pl[0].land_drops = 1;
    assert!(matches!(t.0.pick_land(0), Some(From::Hand(2))));
}
/// Unnatural Growth doubles at every combat, and with combats without end Selvala had a thousand million mana: a list of each of them filled the memory.
#[test]
fn power_without_end_neither_fills_the_memory_nor_wraps_around() {
    let mut t = a(1, 1);
    let g = t.put(0, "Unnatural Growth", 1);
    let c = t.put(0, "Ghalta, Primal Hunger", 1);
    t.put(0, "Selvala, Heart of the Wilds", 1);
    let double = &t.0.def(t.c("Unnatural Growth")).r.trig[0].fx;
    for _ in 0..40 {
        let mut x = t.0.ctx(0, t.0.view(t.0.idx(g).unwrap()));
        t.0.run(double, &mut x);
        t.0.refresh();
    }
    assert!((500_000..=1_000_000).contains(&at(&t, c).p), "{}", at(&t, c).p);
    let i = t.0.idx(c).unwrap();
    t.0.bf[i].tp = 2_000_000_000;
    t.0.refresh();
    t.hand(0, PARTY);
    t.cast(0);
    assert_eq!(t.n(0, PARTY), 1);
}
