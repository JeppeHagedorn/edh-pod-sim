//! Hermes's deck: Birds, polymorphs, counterspells with a price, face-down cards, phasing.
use super::*;

const HERMES: &str = "Hermes, Overseer of Elpis";
const BIRD: &str = "Bird 1/1";
const INKWELL: &str = "Inkwell Leviathan";
const STORMTIDE: &str = "Stormtide Leviathan";
const TYRANT: &str = "Tidespout Tyrant";
const DRAGON: &str = "Leyline Tyrant"; // {2}{R}{R} 4/4 flying

fn h(islands: usize) -> T {
    let mut t = T::of("hermes");
    t.put(0, "Island", islands);
    t
}
fn grave(t: &mut T, p: u8, names: &[&str]) {
    for n in names { let c = t.c(n); t.0.pl[p as usize].gy.push(c) }
}
/// the library, top card first
fn library(t: &mut T, p: u8, names: &[&str]) {
    t.0.pl[p as usize].library = names.iter().rev().map(|n| t.c(n)).collect();
}
fn has(t: &T, cards: &[CardId], name: &str) -> usize {
    cards.iter().filter(|&&c| c == t.c(name)).count()
}
fn in_hand(t: &T, p: usize, name: &str) -> usize {
    has(t, &t.0.pl[p].hand, name)
}
fn at<'a>(t: &'a T, id: u32) -> &'a Perm {
    &t.0.bf[t.0.idx(id).unwrap()]
}
fn cast_last(t: &mut T, x: i32) {
    let a = Action::Cast(From::Hand(t.0.pl[0].hand.len() - 1), x);
    assert!(t.0.legal(0, a), "not castable");
    t.0.act(0, a);
}
/// opponents' turn: player p casts the last card in hand
fn they_cast(t: &mut T, p: u8, name: &str) {
    t.hand(p, name);
    t.0.active = p;
    let a = Action::Cast(From::Hand(t.0.pl[p as usize].hand.len() - 1), 0);
    assert!(t.0.legal(p, a), "not castable");
    t.0.act(p, a);
}
fn end_turn_of(t: &mut T, p: u8) {
    t.0.active = p;
    t.0.end_turn();
}

#[test]
fn hermes_makes_birds_for_noncreature_spells() {
    let mut t = h(12);
    t.put(0, HERMES, 1);
    t.hand(0, "Mind Stone");
    t.cast(0);
    assert_eq!(t.n(0, BIRD), 1);
    t.hand(0, "Guile");
    t.cast(0);
    assert_eq!((t.n(0, BIRD), t.n(0, "Guile")), (1, 1));
    let b = t.0.bf.iter().find(|m| m.card == t.c(BIRD)).unwrap();
    assert_eq!((b.p, b.t, b.kw & (FLYING | VIGILANCE)), (1, 1, FLYING | VIGILANCE));
}
#[test]
fn hermes_scries_once_when_any_bird_attacks() {
    // the first attacker isn't a Bird; the two lands on top aren't needed with nine in play
    for (with, bottom) in [(true, true), (false, false)] {
        let mut t = h(9);
        let l = t.put(0, HERMES, 1);
        let (b, c) = (t.put(0, BIRD, 1), t.put(0, BIRD, 1));
        library(&mut t, 0, &["Island", "Island", "Counterspell"]);
        t.hit(&if with { vec![(l, 1), (b, 1), (c, 1)] } else { vec![(l, 1)] });
        assert_eq!(*t.0.pl[0].library.last().unwrap() == t.c("Counterspell"), bottom);
    }
}
#[test]
fn polymorph_takes_a_token_and_not_the_best_creature() {
    let mut t = h(4);
    let g = t.put(0, "Guile", 1);
    t.put(0, BIRD, 1);
    library(&mut t, 0, &["Island", "Opt", INKWELL, "Island", STORMTIDE]);
    t.hand(0, "Polymorph");
    t.cast(0);
    assert!(t.0.idx(g).is_some());
    assert_eq!((t.n(0, BIRD), t.n(0, INKWELL), t.n(0, STORMTIDE)), (0, 1, 0));
    // the rest is shuffled in: nothing lost
    assert_eq!((t.0.pl[0].library.len(), t.0.pl[0].gy.len()), (4, 1));
}
#[test]
fn polymorph_without_creatures_left_goes_for_an_opponents() {
    let mut t = h(4);
    t.put(0, BIRD, 1);
    let d = t.put(1, "Utvara Hellkite", 1);
    library(&mut t, 0, &["Island", "Opt"]);
    library(&mut t, 1, &["Mountain", "Dragonlord's Servant", "Mountain"]);
    t.hand(0, "Polymorph");
    t.cast(0);
    assert!(t.0.idx(d).is_none());
    assert_eq!((t.n(0, BIRD), t.n(1, "Dragonlord's Servant")), (1, 1));
}
#[test]
fn a_trial_does_not_see_which_creature_comes() {
    // the same library in two orders: the pilot values Polymorph alike
    let v = |lib: &[&str]| {
        let mut t = h(4);
        t.put(0, BIRD, 1);
        library(&mut t, 0, lib);
        t.hand(0, "Polymorph");
        let a = t.0.actions(0, false);
        t.0.ranked(0, a)[0].0
    };
    assert_eq!(v(&["Scourge of Fleets", INKWELL, STORMTIDE, "Guile", "Island"]), v(&["Island", STORMTIDE, "Guile", INKWELL, "Scourge of Fleets"]));
}
#[test]
fn mass_polymorph_counts_every_creature() {
    let mut t = h(6);
    t.put(0, HERMES, 1);
    t.0.pl[0].cmd_zone = false;
    t.put(0, BIRD, 1);
    library(&mut t, 0, &["Island", INKWELL, "Opt", STORMTIDE, "Guile", TYRANT]);
    t.hand(0, "Mass Polymorph");
    // the Bird for casting it is there when it resolves: Hermes and two Birds
    t.cast(0);
    assert_eq!((t.n(0, INKWELL), t.n(0, STORMTIDE), t.n(0, "Guile"), t.n(0, TYRANT)), (1, 1, 1, 0));
    assert_eq!((t.n(0, BIRD), t.n(0, HERMES), t.0.pl[0].cmd_zone), (0, 0, true));
    assert_eq!(t.0.pl[0].library.len(), 3);
}
#[test]
fn mass_polymorph_waits_for_enough_creatures() {
    let can = |birds: usize, lib: &[&str]| {
        let mut t = h(6);
        t.put(0, BIRD, birds);
        library(&mut t, 0, lib);
        t.hand(0, "Mass Polymorph");
        t.0.actions(0, false).iter().any(|a| matches!(a, Action::Cast(From::Hand(_), _)))
    };
    assert!(!can(2, &[INKWELL, STORMTIDE, TYRANT, "Island"]));
    assert!(can(3, &[INKWELL, STORMTIDE, TYRANT, "Island"]));
    assert!(can(2, &[INKWELL, STORMTIDE, "Island"]));
    assert!(!can(2, &["Island"]));
}
#[test]
fn synthetic_destiny_returns_them_at_the_end_step() {
    let mut t = h(6);
    t.put(0, BIRD, 2);
    library(&mut t, 0, &["Island", INKWELL, STORMTIDE, "Island"]);
    t.hand(0, "Synthetic Destiny");
    t.cast(0);
    assert_eq!((t.n(0, BIRD), t.n(0, INKWELL)), (0, 0));
    end_turn_of(&mut t, 0);
    assert_eq!((t.n(0, INKWELL), t.n(0, STORMTIDE)), (1, 1));
}
#[test]
fn synthetic_destiny_before_the_end_step_of_the_turn_before() {
    let mut t = h(6);
    t.put(0, BIRD, 3);
    library(&mut t, 0, &["Island", INKWELL, STORMTIDE, TYRANT, "Island"]);
    t.hand(0, "Synthetic Destiny");
    end_turn_of(&mut t, 2);
    assert_eq!(t.n(0, BIRD), 3);
    end_turn_of(&mut t, 3);
    assert_eq!((t.n(0, BIRD), t.n(0, INKWELL), t.n(0, TYRANT)), (0, 1, 1));
}
#[test]
fn proteus_staff_puts_the_token_away_and_the_rest_on_the_bottom() {
    let mut t = h(3);
    let s = t.put(0, "Proteus Staff", 1);
    t.put(0, BIRD, 1);
    library(&mut t, 0, &["Island", "Opt", INKWELL, "Fabricate", "Counterspell"]);
    t.0.act(0, Action::Ability(s, 0, 0));
    assert_eq!((t.n(0, BIRD), t.n(0, INKWELL)), (0, 1));
    let l = &t.0.pl[0].library;
    assert_eq!((l.len(), l[3], l[2]), (4, t.c("Fabricate"), t.c("Counterspell")));
}
#[test]
fn reweave_finds_a_permanent_of_the_same_type() {
    let mut t = h(6);
    t.put(0, BIRD, 1);
    library(&mut t, 0, &["Island", "Mind Stone", "Opt", INKWELL]);
    t.hand(0, "Reweave");
    t.cast(0);
    // the Bird is only a creature: the artifact is passed over, the artifact creature isn't
    assert_eq!((t.n(0, BIRD), t.n(0, INKWELL), t.n(0, "Mind Stone")), (0, 1, 0));
}

#[test]
fn soft_counterspells_need_an_opponent_without_mana() {
    // Vanquisher's Banner costs 5, Spell Pierce asks for {2} more
    for (lands, gone) in [(6, true), (7, false)] {
        let mut t = h(1);
        t.put(1, "Mountain", lands);
        t.hand(0, "Spell Pierce");
        library(&mut t, 1, &["Mountain", "Utvara Hellkite", "Utvara Hellkite", "Mountain"]);
        they_cast(&mut t, 1, "Vanquisher's Banner");
        assert_eq!(has(&t, &t.0.pl[1].gy, "Vanquisher's Banner") == 1, gone, "{lands} lands");
        assert_eq!(in_hand(&t, 0, "Spell Pierce") == 0, gone);
    }
}
#[test]
fn the_price_goes_up_with_a_flyer() {
    // Lofty Denial: {1}, with a creature with flying {4}. Hermes makes that Bird as it is cast
    for (hermes, countered) in [(false, false), (true, true)] {
        let mut t = h(2);
        if hermes { t.put(0, HERMES, 1); }
        t.put(1, "Mountain", 8);
        t.hand(0, "Lofty Denial");
        they_cast(&mut t, 1, "Vanquisher's Banner"); // 5, three left
        assert_eq!(t.n(1, "Vanquisher's Banner") == 0, countered);
        assert_eq!(t.n(0, BIRD), countered as usize);
    }
}
#[test]
fn defabricate_exiles_and_looks_at_the_type() {
    let mut t = h(2);
    t.put(1, "Mountain", 5);
    t.hand(0, "Defabricate");
    they_cast(&mut t, 1, "Vanquisher's Banner");
    assert_eq!((t.n(1, "Vanquisher's Banner"), t.0.pl[1].gy.len(), has(&t, &t.0.pl[1].gone, "Vanquisher's Banner")), (0, 0, 1));
    let mut t = h(2);
    t.put(1, "Mountain", 8);
    t.hand(0, "Defabricate");
    they_cast(&mut t, 1, "Utvara Hellkite");
    assert_eq!((t.n(1, "Utvara Hellkite"), in_hand(&t, 0, "Defabricate")), (1, 1));
}
#[test]
fn disdainful_stroke_wants_four_mana_value() {
    let mut t = h(2);
    t.put(1, "Mountain", 8);
    t.hand(0, "Disdainful Stroke");
    they_cast(&mut t, 1, "Utvara Hellkite");
    assert_eq!(t.n(1, "Utvara Hellkite"), 0);
}
#[test]
fn dispel_saves_a_spell_from_a_counterspell() {
    let mut t = h(5);
    t.put(0, BIRD, 1);
    library(&mut t, 0, &[INKWELL, "Island", "Island"]);
    t.put(1, "Island", 2);
    t.hand(1, "Counterspell");
    t.hand(0, "Dispel");
    t.hand(0, "Polymorph");
    cast_last(&mut t, 0);
    assert_eq!(t.n(0, INKWELL), 1);
    assert_eq!((has(&t, &t.0.pl[1].gy, "Counterspell"), t.0.pl[0].gy.len()), (1, 2));
}
#[test]
fn guile_casts_what_it_counters() {
    let mut t = h(2);
    t.put(0, "Guile", 1);
    t.put(1, "Mountain", 8);
    t.hand(0, "Counterspell");
    they_cast(&mut t, 1, "Utvara Hellkite");
    assert_eq!((t.n(0, "Utvara Hellkite"), t.n(1, "Utvara Hellkite")), (1, 0));
    // it is still the other player's card
    let i = t.0.bf.iter().position(|m| m.card == t.c("Utvara Hellkite")).unwrap();
    assert_eq!((t.0.bf[i].owner, t.0.pl[1].gy.len()), (1, 0));
}
#[test]
fn guile_goes_back_into_the_library() {
    let mut t = h(0);
    library(&mut t, 0, &["Island"; 5]);
    grave(&mut t, 0, &["Guile", "Opt"]);
    t.0.settle();
    assert_eq!((t.0.pl[0].gy.len(), t.0.pl[0].library.len()), (1, 6));
}
#[test]
fn guile_needs_three_blockers() {
    let mut t = h(0);
    let g = t.put(0, "Guile", 1);
    t.put(1, "Dragon 5/5", 2);
    t.0.pl[1].life = 6;
    t.hit(&[(g, 1)]);
    assert!(!t.0.pl[1].alive);
    let mut t = h(0);
    let g = t.put(0, "Guile", 1);
    t.put(1, "Dragon 5/5", 3);
    t.0.pl[1].life = 6;
    t.hit(&[(g, 1)]);
    assert!(t.0.pl[1].alive);
}

#[test]
fn stormtide_makes_islands_and_grounds_creatures() {
    let mut t = h(0);
    let s = t.put(0, STORMTIDE, 1);
    let guile = t.put(0, "Guile", 1);
    let bird = t.put(0, BIRD, 1);
    t.put(0, "Rogue's Passage", 1);
    t.put(1, "Mountain", 1);
    t.put(1, "Dragon 5/5", 1);
    t.0.refresh();
    let can = |t: &T, id| t.0.can_attack(at(t, id));
    assert!(can(&t, s) && can(&t, bird) && !can(&t, guile));
    // islandwalk: their Mountain is an Island, so nothing blocks it
    t.hit(&[(s, 1)]);
    assert_eq!(t.life(1), 32);
    // and the Passage taps for blue
    t.hand(0, "Unsummon");
    t.cast(0);
}
#[test]
fn islandwalk_without_an_island_can_be_blocked() {
    let mut t = h(0);
    let s = t.put(0, INKWELL, 1);
    t.put(1, "Mountain", 1);
    t.put(1, "Utvara Hellkite", 1);
    t.0.pl[1].life = 7;
    t.hit(&[(s, 1)]);
    assert!(t.0.pl[1].alive); // blocked; one point of trample damage
    assert_eq!(t.life(1), 6);
    let mut t = h(0);
    let s = t.put(0, INKWELL, 1);
    t.put(1, "Island", 1);
    t.put(1, "Utvara Hellkite", 1);
    t.hit(&[(s, 1)]);
    assert_eq!(t.life(1), 33);
}
#[test]
fn shroud_stops_our_own_equipment_too() {
    let mut t = h(5);
    let c = t.put(0, "Skullclamp", 1);
    let i = t.put(0, INKWELL, 1);
    assert!(!t.0.legal(0, Action::Equip(c, i)));
    let k = t.0.idx(i).unwrap();
    assert!(!t.0.targetable(k, 0) && !t.0.targetable(k, 1));
}
#[test]
fn skullclamp_on_a_bird_draws_two() {
    let mut t = h(1);
    t.put(0, "Guile", 1);
    t.put(0, TYRANT, 1);
    t.put(0, STORMTIDE, 1);
    let c = t.put(0, "Skullclamp", 1);
    let b = t.put(0, BIRD, 1);
    // the pilot has the idea although three creatures are better
    assert!(t.0.actions(0, false).contains(&Action::Equip(c, b)));
    let l = t.0.pl[0].library.len();
    t.0.act(0, Action::Equip(c, b));
    assert_eq!((t.n(0, BIRD), t.0.pl[0].hand.len(), t.0.pl[0].library.len()), (0, 2, l - 2));
}
#[test]
fn tidespout_tyrant_bounces_on_every_spell() {
    let mut t = h(2);
    t.put(0, TYRANT, 1);
    t.put(1, DRAGON, 2);
    t.hand(0, "Mind Stone");
    t.cast(0);
    assert_eq!((t.n(1, DRAGON), in_hand(&t, 1, DRAGON)), (1, 1));
}
#[test]
fn scourge_of_fleets_counts_islands() {
    let mut t = h(7);
    t.put(1, "Dragon 5/5", 1);
    let big = t.put(1, "Drakuseth, Maw of Flames", 1); // 7/7
    t.put(0, "Rogue's Passage", 1);
    let j = t.0.idx(big).unwrap();
    t.0.bf[j].counters = 1; // 8/8: more than seven Islands
    t.hand(0, "Scourge of Fleets");
    t.cast(0);
    assert_eq!((t.n(1, "Dragon 5/5"), t.n(1, "Drakuseth, Maw of Flames"), t.n(0, "Scourge of Fleets")), (0, 1, 1));
}
#[test]
fn sphinx_adds_a_beginning_phase_after_the_second_main() {
    let mut t = h(4);
    let s = t.put(0, "Sphinx of the Second Sun", 1);
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].tapped = true;
    for m in &mut t.0.bf { m.tapped = true }
    t.0.pl[0].land_drops = 0;
    library(&mut t, 0, &["Island"; 9]);
    t.0.phase = Phase::Main2;
    t.0.finish_turn();
    assert_eq!((t.untapped(0), t.0.pl[0].hand.len()), (5, 1));
}
#[test]
fn aether_barrier_taxes_creature_spells_of_everyone() {
    // Guile for 6 of 7 Islands: {1} is paid; of 6: a permanent goes, the pilot's cheapest
    for (n, lost) in [(7, 0), (6, 1)] {
        let mut t = h(n);
        t.put(0, "Aether Barrier", 1);
        t.put(0, BIRD, 1);
        t.hand(0, "Guile");
        t.cast(0);
        assert_eq!((t.n(0, BIRD), t.n(0, "Guile")), (1 - lost, 1), "{n}");
    }
    let mut t = h(0);
    t.put(0, "Aether Barrier", 1);
    t.put(1, "Mountain", 8);
    they_cast(&mut t, 1, "Utvara Hellkite");
    assert_eq!((t.n(1, "Mountain"), t.n(1, "Utvara Hellkite")), (7, 1));
}

#[test]
fn cyber_conversion_turns_a_creature_face_down() {
    let mut t = h(2);
    let d = t.put(1, "Utvara Hellkite", 1);
    t.hand(0, "Cyber Conversion");
    t.cast(0);
    let v = t.0.view(t.0.idx(d).unwrap());
    assert_eq!((t.pt(d), v.types, v.kw & FLYING, v.mv, v.token, v.colors), ((2, 2), CREATURE | ARTIFACT, 0, 0, false, 0));
    // it stays so, and is itself again elsewhere
    end_turn_of(&mut t, 0);
    assert_eq!(t.pt(d), (2, 2));
    t.0.active = 0;
    t.hand(0, "Unsummon");
    for m in &mut t.0.bf { m.tapped = false }
    t.cast(0);
    assert_eq!(in_hand(&t, 1, "Utvara Hellkite"), 1);
}
#[test]
fn a_face_down_commander_is_still_the_commander() {
    let mut t = h(5);
    t.0.pl[1].cmd_zone = false;
    let l = t.put(1, "Lathliss, Dragon Queen", 1);
    t.hand(0, "Cyber Conversion");
    t.cast(0);
    assert!(t.0.is_commander(at(&t, l)));
    t.hand(0, "Leadership Vacuum");
    t.cast(0);
    assert!(t.0.idx(l).is_none() && t.0.pl[1].cmd_zone);
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn reality_shift_manifests_and_a_creature_can_be_turned_up() {
    let mut t = h(2);
    t.put(1, "Utvara Hellkite", 1);
    library(&mut t, 1, &[DRAGON, "Mountain"]);
    t.put(1, "Mountain", 4);
    t.hand(0, "Reality Shift");
    t.cast(0);
    assert_eq!((t.n(1, "Utvara Hellkite"), t.n(1, "Manifest 2/2")), (0, 1));
    let m = t.0.bf.iter().find(|m| m.orig.is_some()).unwrap().id;
    assert_eq!(t.pt(m), (2, 2));
    assert!(t.0.legal(1, Action::Ability(m, 0, 0)));
    t.0.act(1, Action::Ability(m, 0, 0));
    assert_eq!((t.n(1, DRAGON), t.pt(m), t.untapped(1)), (1, (4, 4), 1));
    // a land can't
    let mut t = h(2);
    t.put(1, "Utvara Hellkite", 1);
    library(&mut t, 1, &["Mountain", "Mountain"]);
    t.put(1, "Mountain", 4);
    t.hand(0, "Reality Shift");
    t.cast(0);
    let m = t.0.bf.iter().find(|m| m.orig.is_some()).unwrap().id;
    assert!(!t.0.legal(1, Action::Ability(m, 0, 0)));
}
#[test]
fn rapid_hybridization_gives_a_frog_lizard() {
    let mut t = h(1);
    t.put(1, "Utvara Hellkite", 1);
    t.hand(0, "Rapid Hybridization");
    t.cast(0);
    assert_eq!((t.n(1, "Utvara Hellkite"), t.n(1, "Frog Lizard 3/3")), (0, 1));
}
#[test]
fn imprisoned_in_the_moon_leaves_a_colourless_land() {
    let mut t = h(3);
    t.0.pl[1].cmd_zone = false;
    let l = t.put(1, "Lathliss, Dragon Queen", 1);
    t.hand(0, "Imprisoned in the Moon");
    t.cast(0);
    assert_eq!(t.n(0, "Imprisoned in the Moon"), 1);
    let v = t.0.view(t.0.idx(l).unwrap());
    assert_eq!((v.types, v.colors, v.kw & FLYING), (LAND, 0, 0));
    assert_eq!(t.0.mana_available(1), 1);
    assert!(!t.0.pl[1].cmd_zone);
    // free again without the Aura
    let i = t.0.bf.iter().position(|m| m.card == t.c("Imprisoned in the Moon")).unwrap();
    t.0.bf.remove(i);
    t.0.refresh();
    t.0.refresh();
    assert_eq!((t.pt(l), t.0.mana_available(1)), ((6, 6), 0));
}
#[test]
fn phased_out_until_its_controllers_untap() {
    let mut t = h(1);
    let e = t.put(1, "Tome of Legends", 1);
    let b = t.put(1, "Basilisk Collar", 1);
    let d = t.put(1, "Utvara Hellkite", 1);
    let k = t.0.idx(b).unwrap();
    t.0.bf[k].attached = d;
    t.0.refresh();
    t.hand(0, "Talon Gates of Madara");
    t.0.act(0, Action::Land(From::Hand(0)));
    // gone with its Equipment, without leaving the battlefield
    assert!(t.0.idx(d).is_none() && t.0.idx(b).is_none() && t.0.idx(e).is_some());
    assert_eq!((t.0.pl[1].gy.len(), t.0.pl[1].hand.len()), (0, 0));
    t.0.active = 2;
    t.0.begin_turn();
    assert!(t.0.idx(d).is_none());
    t.0.active = 1;
    t.0.begin_turn();
    assert_eq!(at(&t, b).attached, d);
}
#[test]
fn a_card_at_the_next_upkeep() {
    let mut t = h(1);
    library(&mut t, 0, &["Opt", "Island", "Island"]);
    t.hand(0, "Sapphire Charm"); // nothing to target: the draw
    t.cast(0);
    assert_eq!(t.0.pl[0].hand.len(), 0);
    t.0.active = 1;
    t.0.begin_turn();
    assert_eq!(in_hand(&t, 0, "Opt"), 1);
}

#[test]
fn chalice_enters_with_a_counter_for_each_kick() {
    let mut t = h(5);
    t.hand(0, "Everflowing Chalice");
    assert!(t.0.actions(0, false).contains(&Action::Cast(From::Hand(0), 2)));
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 3)));
    t.cast(2);
    assert_eq!((t.untapped(0), t.0.mana_available(0)), (2, 3)); // an Island and the Chalice
    let mut t = h(0);
    t.hand(0, "Everflowing Chalice");
    t.cast(0);
    assert_eq!((t.n(0, "Everflowing Chalice"), t.0.mana_available(0)), (1, 0));
}
#[test]
fn dowsing_dagger_becomes_lost_vale() {
    let mut t = h(2);
    t.hand(0, "Dowsing Dagger");
    t.cast(0);
    assert_eq!((1..4).map(|p| t.n(p, "Plant 0/2")).sum::<usize>(), 2);
    let d = t.0.bf.iter().find(|m| m.card == t.c("Dowsing Dagger")).unwrap().id;
    let b = t.put(0, BIRD, 1);
    for m in &mut t.0.bf { m.tapped = false }
    t.0.act(0, Action::Equip(d, b));
    assert_eq!(t.pt(b), (3, 2));
    t.hit(&[(b, 1)]);
    assert_eq!((t.life(1), t.n(0, "Lost Vale"), t.pt(b)), (37, 1, (1, 1)));
    assert_eq!((at(&t, d).types, t.0.mana_available(0)), (LAND, 3));
    // for good, and in another zone it is the Dagger again
    end_turn_of(&mut t, 0);
    assert_eq!(t.n(0, "Lost Vale"), 1);
    assert_eq!(at(&t, d).orig, Some(t.c("Dowsing Dagger")));
}
#[test]
fn convoke_taps_creatures_even_new_ones() {
    let mut t = h(1);
    t.put(0, BIRD, 3);
    for m in &mut t.0.bf { m.sick = true }
    t.hand(0, "Meeting of Minds"); // {3}{U}
    t.cast(0);
    assert_eq!((t.untapped(0), t.0.pl[0].hand.len()), (0, 2));
}
#[test]
fn sneak_returns_an_unblocked_attacker() {
    let mut t = h(1);
    t.put(0, HERMES, 1);
    let (a, b) = (t.put(0, BIRD, 1), t.put(0, BIRD, 1));
    t.hand(0, "Donatello's Technique");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)) && !t.0.legal(0, Action::Cast(From::Hand(0), SNEAK)));
    t.hit(&[(a, 1), (b, 1)]);
    // one Bird went home (a token: gone), Hermes made another
    assert_eq!((t.life(1), t.n(0, BIRD), t.0.pl[0].hand.len(), t.untapped(0)), (39, 2, 2, 3));
}
#[test]
fn frantic_search_untaps_three_lands() {
    let mut t = h(4);
    t.hand(0, "Island");
    t.hand(0, "Frantic Search");
    cast_last(&mut t, 0);
    assert_eq!((t.untapped(0), t.0.pl[0].hand.len(), t.0.pl[0].gy.len()), (4, 1, 3));
}
#[test]
fn long_term_plans_third_from_the_top() {
    let mut t = h(3);
    t.put(0, BIRD, 1);
    library(&mut t, 0, &["Island", "Polymorph", "Island", "Island", INKWELL, "Island"]);
    t.hand(0, "Long-Term Plans");
    t.cast(0);
    // with a Bird out and a creature in the library: Polymorph
    let l = &t.0.pl[0].library;
    assert_eq!((l[l.len() - 3], t.0.planned(0)), (t.c("Polymorph"), Some(2)));
    t.0.draw(0, 1);
    assert_eq!(t.0.planned(0), Some(1));
}
#[test]
fn tutors_look_for_what_is_missing() {
    // no creature in play: Polymorph would do nothing, so not that
    let mut t = h(5);
    library(&mut t, 0, &["Polymorph", INKWELL, "Island", "Lórien Revealed"]);
    t.hand(0, "Solve the Equation");
    t.cast(0);
    assert_eq!(in_hand(&t, 0, "Polymorph"), 0);
    let mut t = h(3);
    t.put(0, BIRD, 1);
    library(&mut t, 0, &["Polymorph", INKWELL, "Island", "Lórien Revealed"]);
    t.hand(0, "Solve the Equation");
    t.cast(0);
    assert_eq!(in_hand(&t, 0, "Polymorph"), 1);
    // Fabricate doesn't take the Leviathan nobody can cast
    let mut t = h(3);
    library(&mut t, 0, &[INKWELL, "Sky Diamond", "Island"]);
    t.hand(0, "Fabricate");
    t.cast(0);
    assert_eq!((in_hand(&t, 0, INKWELL), in_hand(&t, 0, "Sky Diamond")), (0, 1));
}
#[test]
fn scour_for_scrap_does_both() {
    let mut t = h(4);
    library(&mut t, 0, &["Mind Stone", "Island"]);
    grave(&mut t, 0, &["Sky Diamond", "Opt"]);
    t.hand(0, "Scour for Scrap");
    t.cast(0);
    assert_eq!((in_hand(&t, 0, "Mind Stone"), in_hand(&t, 0, "Sky Diamond")), (1, 1));
}
#[test]
fn tolaria_west_transmutes_for_mana_value_zero() {
    let mut t = h(5);
    library(&mut t, 0, &["Mind Stone", "Everflowing Chalice", "Opt"]);
    t.hand(0, "Tolaria West");
    let a = Action::HandAbility(0, 0);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!((in_hand(&t, 0, "Everflowing Chalice"), has(&t, &t.0.pl[0].gy, "Tolaria West"), t.untapped(0)), (1, 1, 2));
}
#[test]
fn mystic_sanctuary_needs_three_other_islands() {
    for (n, up) in [(2, false), (3, true)] {
        let mut t = h(n);
        t.put(0, BIRD, 1);
        library(&mut t, 0, &["Island", INKWELL]);
        grave(&mut t, 0, &["Polymorph"]);
        t.hand(0, "Mystic Sanctuary");
        t.0.act(0, Action::Land(From::Hand(0)));
        assert_eq!(t.untapped(0) == n + 2, up);
        assert_eq!(*t.0.pl[0].library.last().unwrap() == t.c("Polymorph"), up);
    }
}
#[test]
fn talon_gates_from_hand() {
    let mut t = h(4);
    t.hand(0, "Talon Gates of Madara");
    let d = t.put(1, "Utvara Hellkite", 1);
    t.0.act(0, Action::HandAbility(0, 0));
    assert_eq!((t.n(0, "Talon Gates of Madara"), t.0.pl[0].gy.len(), t.0.pl[0].land_drops), (1, 0, 1));
    assert!(t.0.idx(d).is_none());
}
#[test]
fn lens_turns_colourless_into_blue_and_horizon_costs_life() {
    let mut t = h(0);
    t.put(0, "Mind Stone", 1);
    t.put(0, "Prismatic Lens", 1);
    t.hand(0, "Unsummon");
    t.put(1, DRAGON, 1);
    t.cast(0);
    assert_eq!((t.n(1, DRAGON), t.untapped(0)), (0, 0));
    let mut t = h(1);
    t.put(0, "Horizon of Progress", 1);
    t.put(1, DRAGON, 1);
    t.hand(0, "Unsummon");
    t.cast(0);
    assert_eq!(t.life(0), 40); // the Island pays
    t.put(1, DRAGON, 1);
    t.hand(0, "Unsummon");
    t.cast(0);
    assert_eq!(t.life(0), 39);
}
#[test]
fn roadside_blowout_is_cheap_for_mana_value_one() {
    let mut t = h(1);
    t.put(1, "Utvara Hellkite", 1);
    t.hand(0, "Roadside Blowout");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    let mut t = h(1);
    t.hand(0, "Roadside Blowout");
    t.put(1, "Minion of the Mighty", 1); // {R}
    t.cast(1);
    assert_eq!((t.n(1, "Minion of the Mighty"), t.0.pl[0].hand.len()), (0, 1));
}
#[test]
fn flood_maw_with_and_without_the_gift() {
    let mut t = h(1);
    t.put(1, "Vanquisher's Banner", 1);
    t.hand(0, "Into the Flood Maw");
    t.cast(1);
    assert_eq!((t.n(1, "Vanquisher's Banner"), (1..4).map(|p| t.n(p, "Fish 1/1")).sum::<usize>()), (0, 1));
    assert!(t.0.bf.iter().any(|m| m.card == t.c("Fish 1/1") && m.tapped));
}
#[test]
fn mass_bounce() {
    let mut t = h(4);
    t.put(0, "Mind Stone", 1);
    t.put(1, "Vanquisher's Banner", 1);
    t.put(1, DRAGON, 1);
    t.hand(0, "Filter Out");
    t.cast(0);
    assert_eq!((t.n(1, DRAGON), in_hand(&t, 0, "Mind Stone"), in_hand(&t, 1, "Vanquisher's Banner")), (1, 1, 1));
    let mut t = h(4);
    t.put(0, "Guile", 1);
    t.put(1, DRAGON, 2);
    t.hand(0, "Wash Out");
    t.cast(0);
    assert_eq!((t.n(0, "Guile"), t.n(1, DRAGON)), (1, 0));
}
#[test]
fn candlekeep_inspiration_counts_graveyard_and_exile() {
    let mut t = h(5);
    let b = t.put(0, BIRD, 2);
    grave(&mut t, 0, &["Opt", "Polymorph", "Mind Stone", "Impulse"]);
    let e = t.c("Flood of Recollection");
    t.0.pl[0].gone.push(e);
    t.hand(0, "Candlekeep Inspiration");
    t.cast(0);
    assert_eq!(t.pt(b), (4, 4)); // not the Stone, and itself is still on the stack
    end_turn_of(&mut t, 0);
    assert_eq!(t.pt(b), (1, 1));
}
#[test]
fn divergent_equation_pays_x_twice_and_is_exiled() {
    let mut t = h(5);
    grave(&mut t, 0, &["Opt", "Polymorph", "Impulse", "Mind Stone"]);
    t.hand(0, "Divergent Equation");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 3)));
    t.cast(2);
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].gy.len(), t.0.pl[0].gone.len()), (2, 2, 1));
}
#[test]
fn bident_and_insight_draw() {
    let mut t = h(0);
    t.put(0, "Bident of Thassa", 1);
    let (a, b) = (t.put(0, BIRD, 1), t.put(0, BIRD, 1));
    t.hit(&[(a, 1), (b, 2)]);
    assert_eq!(t.0.pl[0].hand.len(), 2);
    let mut t = h(0);
    t.put(0, "Insight", 1);
    t.put(1, "Forest", 1);
    t.0.active = 1;
    they_cast(&mut t, 1, "Elvish Mystic");
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn the_regalia_finds_a_land() {
    let mut t = h(0);
    t.put(0, "The Regalia", 1);
    t.put(0, BIRD, 1);
    library(&mut t, 0, &["Opt", "Island", "Counterspell"]);
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    // one Bird crews it
    assert_eq!((t.n(0, "Island"), t.life(1) + t.life(2) + t.life(3)), (1, 116));
}
#[test]
fn hermes_pods_are_sound() {
    conserved(["hermes", "giada", "ghalta", "lathliss"], 0..40);
    conserved(["hermes", "sai", "gisa", "hermes"], 50..80);
}

#[test]
fn searches_find_the_staff_and_scry_buries_giants() {
    let mut t = T::of("hermes");
    t.put(0, "Island", 3);
    assert!(!t.0.wants_on_top(0, t.c("Inkwell Leviathan")) && t.0.wants_on_top(0, t.c("Polymorph")));
    // (without the rock that would pay for it sooner)
    let rock = t.c("Everflowing Chalice");
    t.0.pl[0].library.retain(|&c| c != rock);
    t.hand(0, "Fabricate");
    t.cast(0);
    let names: Vec<&str> = t.0.pl[0].hand.iter().map(|&c| t.0.def(c).name.as_str()).collect();
    assert_eq!(names, ["Proteus Staff"]);
    // cast when it can be
    t.put(0, "Island", 3);
    t.0.main_phase();
    assert_eq!(t.n(0, "Proteus Staff"), 1);
    // with enough mana a giant is a card like any other
    t.put(0, "Island", 9);
    assert!(t.0.wants_on_top(0, t.c("Sphinx of the Second Sun")));
}
#[test]
fn creatures_attack_before_they_are_exchanged() {
    let mut t = T::of("hermes");
    t.put(0, "Island", 8);
    let a = t.put(0, "Goblin Wardriver", 4);
    let _ = a;
    t.hand(0, "Mass Polymorph");
    t.0.finish_turn();
    let hurt: i32 = (1..4).map(|q| 40 - t.life(q)).sum();
    assert_eq!((t.n(0, "Goblin Wardriver"), hurt >= 8), (0, true), "{hurt}");
}
#[test]
fn the_mana_for_a_spell_that_waits_is_kept_in_combat() {
    let mut t = T::of("hermes");
    t.put(0, "Island", 6);
    t.put(0, "Goblin Wardriver", 4);
    t.put(1, "Leyline Tyrant", 1);
    for n in ["Mass Polymorph", "Into the Flood Maw"] { t.hand(0, n); }
    t.0.finish_turn();
    assert_eq!(t.n(0, "Goblin Wardriver"), 0);
}
#[test]
fn cards_are_drawn_after_the_attack_that_scries() {
    let gain = |bird: bool, main: Phase| {
        let mut t = h(4);
        t.put(0, HERMES, 1);
        t.put(0, if bird { BIRD } else { "Guile" }, 1);
        for m in &mut t.0.bf { m.sick = false }
        library(&mut t, 0, &["Island", "Opt", "Island", "Opt", "Island"]);
        t.hand(0, "Winged Words");
        t.0.phase = main;
        t.0.ranked(0, vec![Action::Cast(From::Hand(0), 0)])[0].0
    };
    assert!(gain(true, Phase::Main1) < 0.0);
    assert!(gain(true, Phase::Main2) > 0.0);
    // without a Bird there is nothing to wait for
    assert!(gain(false, Phase::Main1) > 0.0);
}
#[test]
fn an_island_is_fetched_when_none_is_in_hand() {
    let gain = |land: bool, lands: usize, drops: i32| {
        let mut t = h(lands);
        library(&mut t, 0, &["Opt", "Island", "Opt", "Island"]);
        t.hand(0, "Lórien Revealed");
        if land { t.hand(0, "Island") }
        t.0.pl[0].land_drops = drops;
        t.0.ranked(0, vec![Action::Cycle(0)])[0].0
    };
    assert!(gain(false, 4, 1) > 0.0);
    assert!(gain(true, 4, 1) <= 0.0);
    assert!(gain(false, 8, 1) <= 0.0);
    // once a land has been played the mana goes to a spell, and only what no spell needs to the land for the next turn
    let next = |other: &str| {
        let mut t = h(3);
        library(&mut t, 0, &["Opt", "Island", "Opt", "Island"]);
        t.hand(0, "Lórien Revealed");
        t.hand(0, other);
        t.0.pl[0].land_drops = 0;
        t.0.ranked(0, vec![Action::Cycle(0)])[0].0
    };
    assert!(next("Proteus Staff") <= 0.0);
    assert!(next("Guile") > 0.0);
}
