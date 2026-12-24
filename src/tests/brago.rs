//! Brago's deck: flickering, copies of triggered abilities and the loops they make, more and fewer enter triggers, detain, warp, prototype.
use super::*;
use crate::human::{Auto, Human};

const BRAGO: &str = "Brago, King Eternal";
const RESONATOR: &str = "Strionic Resonator";
const CAMERA: &str = "Peter Parker's Camera";
const WALL: &str = "Wall of Omens";
const GOBLIN: &str = "Goblin Wardriver";
const DRAGON: &str = "Leyline Tyrant"; // {2}{R}{R} 4/4 flying

/// Player 0 with Brago's deck and lands that Brago can't flicker.
fn b(lands: usize) -> T {
    let mut t = T::of("brago");
    t.put(0, "Snow-Covered Island", lands / 2);
    t.put(0, "Snow-Covered Plains", lands - lands / 2);
    t
}
fn at<'a>(t: &'a T, id: u32) -> &'a Perm {
    &t.0.bf[t.0.idx(id).unwrap()]
}
fn id_of(t: &T, name: &str) -> u32 {
    t.0.bf.iter().find(|m| m.card == t.c(name)).unwrap_or_else(|| panic!("no {name}")).id
}
fn in_hand(t: &T, p: usize, name: &str) -> usize {
    t.0.pl[p].hand.iter().filter(|&&c| c == t.c(name)).count()
}
fn in_grave(t: &T, p: usize, name: &str) -> usize {
    t.0.pl[p].gy.iter().filter(|&&c| c == t.c(name)).count()
}
fn library(t: &mut T, p: u8, names: &[&str]) {
    t.0.pl[p as usize].library = names.iter().rev().map(|n| t.c(n)).collect();
}
fn they_cast(t: &mut T, p: u8, name: &str) {
    t.hand(p, name);
    t.0.active = p;
    let a = Action::Cast(From::Hand(t.0.pl[p as usize].hand.len() - 1), 0);
    assert!(t.0.legal(p, a), "not castable");
    t.0.act(p, a);
}
fn tap_all(t: &mut T, p: u8) {
    for m in &mut t.0.bf { if m.ctrl == p && m.types & LAND != 0 { m.tapped = true } }
}
/// Brago connects with player 1
fn connect(t: &mut T, brago: u32) {
    t.hit(&[(brago, 1)]);
}

// ---- the commander
#[test]
fn brago_flickers_what_gains() {
    let mut t = b(2);
    let k = t.put(0, BRAGO, 1);
    let wall = t.put(0, WALL, 1);
    let sol = t.put(0, "Sol Ring", 1);
    let i = t.0.idx(sol).unwrap();
    t.0.bf[i].tapped = true;
    connect(&mut t, k);
    assert_eq!((t.0.pl[0].hand.len(), t.0.idx(wall), t.0.idx(sol)), (1, None, None));
    assert!(!at(&t, id_of(&t, "Sol Ring")).tapped);
    assert_eq!((t.n(0, WALL), t.n(0, BRAGO), t.life(1)), (1, 1, 38));
}
#[test]
fn a_flickered_commander_returns_untapped() {
    let mut t = b(0);
    let k = t.put(0, BRAGO, 1);
    connect(&mut t, k);
    assert!(!t.0.pl[0].cmd_zone);
    assert!(!at(&t, id_of(&t, BRAGO)).tapped);
}

// ---- the combo
#[test]
fn resonator_and_sol_ring_draw_the_deck() {
    for (copier, rounds) in [(RESONATOR, 20), (CAMERA, 20)] {
        let mut t = b(2);
        let k = t.put(0, BRAGO, 1);
        t.put(0, copier, 1);
        t.put(0, "Sol Ring", 1);
        t.put(0, WALL, 1);
        connect(&mut t, k);
        assert!(t.0.pl[0].hand.len() > rounds, "{copier}: {}", t.0.pl[0].hand.len());
        assert!(t.0.pl[0].library.len() >= 5, "some cards stay");
        assert_eq!((t.n(0, copier), t.n(0, "Sol Ring")), (1, 1));
        assert!(!t.0.over);
    }
}
#[test]
fn the_loop_needs_every_piece() {
    // no copier, no mana, one mana: a card or two, no more
    for set in [&["Sol Ring", WALL][..], &[RESONATOR, WALL], &[RESONATOR, "Arcane Signet", WALL], &[CAMERA, "Azorius Signet", WALL]] {
        let mut t = b(0);
        let k = t.put(0, BRAGO, 1);
        for n in set { t.put(0, n, 1); }
        connect(&mut t, k);
        assert!(t.0.pl[0].hand.len() <= 2, "{set:?}: {}", t.0.pl[0].hand.len());
    }
}
#[test]
fn two_rocks_or_untapped_lands_pay_as_well() {
    for (set, lands) in [(&[RESONATOR, "Arcane Signet", "Thought Vessel"][..], 0), (&[CAMERA, "Arcane Signet", "Azorius Signet"], 0), (&[RESONATOR, "Cloud of Faeries"], 2),
                         (&[RESONATOR, "Peregrine Drake"], 5), (&[RESONATOR, "The Mightstone and Weakstone"], 0)] {
        let mut t = b(lands);
        let k = t.put(0, BRAGO, 1);
        for n in set { t.put(0, n, 1); }
        t.put(0, WALL, 1);
        connect(&mut t, k);
        assert!(t.0.pl[0].hand.len() > 20, "{set:?}: {}", t.0.pl[0].hand.len());
    }
}
#[test]
fn a_treasure_and_one_rock_pay_as_well() {
    for (set, endless) in [(&["Thought Vessel", "Sailor of Means"][..], true), (&["Azorius Signet", "Sailor of Means"], true), (&["Sailor of Means"], false)] {
        let mut t = b(2);
        let k = t.put(0, BRAGO, 1);
        for n in set { t.put(0, n, 1); }
        t.put(0, RESONATOR, 1);
        t.put(0, WALL, 1);
        connect(&mut t, k);
        assert_eq!(t.0.pl[0].hand.len() > 20, endless, "{set:?}: {}", t.0.pl[0].hand.len());
    }
}
#[test]
fn a_land_turned_up_pays_only_once() {
    let mut t = b(2);
    let k = t.put(0, BRAGO, 1);
    for n in [RESONATOR, "Arcane Signet", WALL] { t.put(0, n, 1); }
    let s = t.put(0, "Soulherder", 1);
    // a manifested Plains
    let m = t.put(0, "Manifest 2/2", 1);
    let c = t.c("Snow-Covered Plains");
    let i = t.0.idx(m).unwrap();
    (t.0.bf[i].orig, t.0.bf[i].turned) = (Some(c), true);
    connect(&mut t, k);
    assert!(t.0.pl[0].hand.len() < 8, "{}", t.0.pl[0].hand.len());
    assert!(t.0.idx(s).map_or(true, |i| t.0.bf[i].counters < 20));
}
#[test]
fn the_loop_is_answered() {
    let mut t = b(2);
    let k = t.put(0, BRAGO, 1);
    let r = t.put(0, RESONATOR, 1);
    t.put(0, "Sol Ring", 1);
    t.put(0, WALL, 1);
    t.put(1, "Mountain", 4);
    t.hand(1, "Untimely Malfunction");
    t.0.connects(k, 1);
    assert_eq!((t.0.idx(r), in_grave(&t, 0, RESONATOR)), (None, 1));
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn reality_acid_takes_every_permanent() {
    let mut t = b(3);
    let k = t.put(0, BRAGO, 1);
    t.put(0, RESONATOR, 1);
    t.put(0, "Sol Ring", 1);
    for q in 1..4 { t.put(q, "Mountain", 4); t.put(q, GOBLIN, 1); }
    t.hand(0, "Reality Acid");
    t.cast(0);
    assert_eq!(t.0.bf.iter().filter(|m| m.card == t.c("Reality Acid") && m.attached != 0).count(), 1);
    connect(&mut t, k);
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl != 0).count(), 0);
}
#[test]
fn the_loop_gives_what_enters_gives() {
    // Treasures; every nonland permanent into the libraries; Birds
    let mut t = b(0);
    let k = t.put(0, BRAGO, 1);
    for n in [RESONATOR, "Sol Ring", "Sailor of Means"] { t.put(0, n, 1); }
    connect(&mut t, k);
    assert!(t.n(0, "Treasure") > 40);
    let mut t = b(0);
    let k = t.put(0, BRAGO, 1);
    for n in [RESONATOR, "Sol Ring", "Riptide Gearhulk"] { t.put(0, n, 1); }
    for q in 1..4 { t.put(q, GOBLIN, 3); t.put(q, "Mountain", 1); }
    connect(&mut t, k);
    assert_eq!((t.n(1, GOBLIN) + t.n(2, GOBLIN) + t.n(3, GOBLIN), t.n(1, "Mountain")), (0, 1));
    let mut t = b(0);
    let k = t.put(0, BRAGO, 1);
    for n in [RESONATOR, "Sol Ring", "Tax Collector"] { t.put(0, n, 1); }
    t.put(1, "Mountain", 7);
    connect(&mut t, k);
    assert!(t.0.pl[0].levy > 10, "{}", t.0.pl[0].levy);
    // nobody casts anything until the next turn of player 0
    t.hand(1, DRAGON);
    t.0.active = 1;
    t.0.phase = Phase::Main1;
    assert!(!t.0.legal(1, Action::Cast(From::Hand(0), 0)));
    t.0.active = 0;
    t.0.begin_turn();
    assert_eq!(t.0.pl[0].levy, 0);
}
#[test]
fn the_loop_returns_every_board_and_then_makes_birds() {
    let mut t = b(0);
    let k = t.put(0, BRAGO, 1);
    for n in [RESONATOR, "Sol Ring", "Aether Channeler"] { t.put(0, n, 1); }
    for q in 1..4 { t.put(q, GOBLIN, 5); t.put(q, "Arcane Signet", 1); t.put(q, "Mountain", 2); }
    connect(&mut t, k);
    let left: Vec<&str> = t.0.bf.iter().filter(|m| m.ctrl != 0).map(|m| t.0.def(m.card).name.as_str()).collect();
    assert_eq!(left, ["Mountain"; 6]);
    // as many as without anything to return first
    assert!(t.n(0, "Channeler's Bird") > 80, "{}", t.n(0, "Channeler's Bird"));
    assert_eq!(t.0.no_end, None);
}
#[test]
fn venser_returns_everything_within_the_loop() {
    // every permanent, lands too, also when a person has the seat; more than the rounds of an ordinary loop
    for (person, each) in [(false, 5), (true, 5), (false, 40)] {
        let mut t = b(0);
        let k = t.put(0, BRAGO, 1);
        for n in [RESONATOR, "Sol Ring", "Venser, Shaper Savant"] { t.put(0, n, 1); }
        for q in 1..4 { t.put(q, GOBLIN, each); t.put(q, "Arcane Signet", 1); t.put(q, "Mountain", 6); }
        if person { t.0.human = Some(Box::new(Human { auto: Some((Auto::Hints, vec![])), ..Human::new(0, vec![]) })); }
        connect(&mut t, k);
        let left: Vec<&str> = t.0.bf.iter().filter(|m| m.ctrl != 0).map(|m| t.0.def(m.card).name.as_str()).collect();
        assert!(left.is_empty(), "person {person}: {left:?}");
        if person { assert!(t.0.human.as_ref().unwrap().auto.as_ref().unwrap().1.len() <= 3, "{:?}", t.0.human.as_ref().unwrap().auto.as_ref().unwrap().1) }
    }
}
#[test]
fn the_pilot_keeps_the_mana_and_attacks() {
    let mut t = b(4);
    t.put(0, BRAGO, 1);
    for n in [RESONATOR, "Sol Ring", WALL] { t.put(0, n, 1); }
    t.hand(0, "Combat Thresher");
    t.0.finish_turn();
    assert!(t.0.pl[0].drawn > 25, "{}", t.0.pl[0].drawn);
}

#[test]
fn the_loop_leaves_a_library() {
    let mut t = b(6);
    let k = t.put(0, BRAGO, 1);
    for n in [RESONATOR, "Sol Ring", "Arcane Signet", "Panharmonicon", "Elesh Norn, Mother of Machines", WALL, "Helpful Hunter", "Kindly Customer", "Spirited Companion", "Dour Port-Mage"] { t.put(0, n, 1); }
    connect(&mut t, k);
    assert!(t.0.pl[0].alive && t.0.pl[0].library.len() >= 2, "{}", t.0.pl[0].library.len());
}
#[test]
fn borne_upon_a_wind_casts_the_hand_within_the_loop() {
    // three mana from the rocks: one more than a copy costs
    let mut t = b(0);
    let k = t.put(0, BRAGO, 1);
    for n in [RESONATOR, "Sol Ring", "Arcane Signet"] { t.put(0, n, 1); }
    for n in ["Borne Upon a Wind", "Riptide Gearhulk", "Sailor of Means"] { t.hand(0, n); }
    t.put(1, GOBLIN, 3);
    connect(&mut t, k);
    assert_eq!((t.n(0, "Riptide Gearhulk"), t.n(0, "Sailor of Means") > 0, t.n(1, GOBLIN)), (1, true, 0));
}
#[test]
fn a_loop_without_payoff_ends() {
    let mut t = b(0);
    let k = t.put(0, BRAGO, 1);
    for n in [CAMERA, "Sol Ring"] { t.put(0, n, 1); }
    connect(&mut t, k);
    assert_eq!((t.0.pl[0].hand.len(), t.life(1), t.0.over), (0, 38, false));
}
#[test]
fn a_missing_piece_is_worth_more() {
    let mut t = b(3);
    t.put(0, BRAGO, 1);
    t.put(0, "Arcane Signet", 1);
    let (vessel, copier, wall) = (t.c("Thought Vessel"), t.c(RESONATOR), t.c(WALL));
    let alone = t.0.combo_gain(0, vessel);
    assert!(t.0.combo_gain(0, copier) > 0.0 && alone > 0.0 && t.0.combo_gain(0, wall) == 0.0);
    t.put(0, RESONATOR, 1);
    // the second rock completes it
    assert!(t.0.combo_gain(0, vessel) > alone);
    // and isn't what is discarded
    for n in [WALL, "Thought Vessel", WALL] { t.hand(0, n); }
    let k = t.0.worst_card(0).unwrap();
    assert_ne!(t.0.pl[0].hand[k], vessel);
}

// ---- copies of other triggers
#[test]
fn resonator_copies_an_enter_trigger() {
    let mut t = b(6);
    t.put(0, RESONATOR, 1);
    library(&mut t, 0, &["Kindly Customer"; 30]);
    t.hand(0, WALL);
    t.0.act(0, Action::Cast(From::Hand(0), 0));
    assert_eq!(t.0.pl[0].hand.len(), 2);
}

// ---- more and fewer enter triggers
#[test]
fn panharmonicon_and_elesh_norn_double() {
    let mut t = b(4);
    t.put(0, "Panharmonicon", 1);
    t.hand(0, WALL);
    t.cast(0);
    assert_eq!(t.0.pl[0].hand.len(), 2);
    let mut t = b(4);
    t.put(0, "Panharmonicon", 1);
    t.put(0, "Elesh Norn, Mother of Machines", 1);
    t.hand(0, WALL);
    t.cast(0);
    assert_eq!(t.0.pl[0].hand.len(), 3);
    // an enchantment is neither artifact nor creature
    let mut t = b(4);
    t.put(0, "Panharmonicon", 1);
    t.hand(0, "Omen of the Sea");
    t.cast(0);
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn elesh_norn_silences_opponents() {
    let mut t = b(0);
    t.put(0, "Elesh Norn, Mother of Machines", 1);
    t.put(1, "Mountain", 4);
    let n = t.0.pl[1].hand.len();
    they_cast(&mut t, 1, "Solemn Simulacrum");
    assert_eq!((t.0.pl[1].hand.len(), t.n(1, "Mountain")), (n, 4));
}

// ---- Reality Acid
#[test]
fn reality_acid_vanishes() {
    let mut t = b(3);
    t.put(1, DRAGON, 1);
    t.hand(0, "Reality Acid");
    t.cast(0);
    let a = id_of(&t, "Reality Acid");
    assert_eq!((at(&t, a).charge, t.n(1, DRAGON)), (3, 1));
    for _ in 0..3 { t.0.begin_turn(); t.0.active = 0; }
    assert_eq!((t.n(1, DRAGON), t.n(0, "Reality Acid"), in_grave(&t, 1, DRAGON)), (0, 0, 1));
}

// ---- instants that flicker
#[test]
fn cloudshift_and_ephemerate() {
    let mut t = b(3);
    t.put(0, WALL, 1);
    t.hand(0, "Cloudshift");
    t.cast(0);
    assert_eq!((t.0.pl[0].hand.len(), t.n(0, WALL)), (1, 1));
    let mut t = b(3);
    t.put(0, WALL, 1);
    t.hand(0, "Ephemerate");
    t.cast(0);
    assert_eq!(t.0.pl[0].hand.len(), 1);
    t.0.pl[0].hand.clear();
    t.0.begin_turn();
    // rebound, and the card for the turn
    assert_eq!((t.0.pl[0].hand.len(), in_grave(&t, 0, "Ephemerate")), (2, 1));
}
#[test]
fn ghostly_flicker_untaps_through_cloud_of_faeries() {
    let mut t = b(4);
    t.put(0, "Peregrine Drake", 1);
    t.put(0, WALL, 1);
    t.hand(0, "Ghostly Flicker");
    t.hand(0, "Combat Thresher");
    t.cast(0);
    assert_eq!((t.0.pl[0].hand.len(), t.0.mana_available(0)), (2, 4));
}
#[test]
fn a_flicker_saves_from_removal() {
    let mut t = b(2);
    t.put(0, "Glen Elendra Archmage", 1);
    tap_all(&mut t, 0);
    let i = t.0.bf.iter().position(|m| m.card == t.c("Snow-Covered Plains")).unwrap();
    t.0.bf[i].tapped = false;
    t.hand(0, "Ephemerate");
    t.put(1, "Plains", 3);
    they_cast(&mut t, 1, "Swords to Plowshares");
    assert_eq!((t.n(0, "Glen Elendra Archmage"), t.0.pl[0].hand.len(), t.life(0)), (1, 0, 40));
}
#[test]
fn eerie_interlude_dodges_a_sweeper() {
    let mut t = b(3);
    t.put(0, "Elesh Norn, Mother of Machines", 1);
    t.put(0, WALL, 1);
    t.hand(0, "Eerie Interlude");
    t.put(1, DRAGON, 1);
    t.put(1, "Plains", 6);
    they_cast(&mut t, 1, "Day of Judgment");
    assert_eq!((t.n(0, WALL), t.n(1, DRAGON), t.0.comeback.len()), (0, 0, 2));
    t.0.end_turn();
    assert_eq!((t.n(0, WALL), t.0.pl[0].hand.len()), (1, 2));
}

// ---- creatures
#[test]
fn glen_elendra_archmage_counters_twice() {
    let mut t = b(2);
    t.put(0, "Glen Elendra Archmage", 1);
    t.put(1, "Plains", 5);
    t.put(0, DRAGON, 3);
    they_cast(&mut t, 1, "Cleansing Nova");
    assert_eq!((t.n(0, DRAGON), t.n(0, "Glen Elendra Archmage")), (3, 1));
    assert_eq!(at(&t, id_of(&t, "Glen Elendra Archmage")).counters, -1);
    t.put(1, "Plains", 5);
    for m in &mut t.0.bf { m.tapped = false }
    they_cast(&mut t, 1, "Cleansing Nova");
    assert_eq!((t.n(0, DRAGON), t.n(0, "Glen Elendra Archmage"), in_grave(&t, 0, "Glen Elendra Archmage")), (3, 0, 1));
}
#[test]
fn soulherder_grows_and_flickers_at_the_end() {
    let mut t = b(0);
    let s = t.put(0, "Soulherder", 1);
    t.put(0, WALL, 1);
    t.0.end_turn();
    assert_eq!((t.pt(s), t.0.pl[0].hand.len()), ((2, 2), 1));
}
#[test]
fn thassa_is_a_creature_with_devotion() {
    let mut t = b(0);
    let s = t.put(0, "Thassa, Deep-Dwelling", 1);
    t.put(0, WALL, 1);
    assert_eq!(at(&t, s).types & CREATURE, 0);
    t.0.end_turn();
    assert_eq!(t.0.pl[0].hand.len(), 1);
    t.put(0, "Counterspell", 0);
    t.put(0, "Venser, Shaper Savant", 1);
    t.put(0, "Peregrine Drake", 1);
    assert_eq!(at(&t, s).types & CREATURE, 0);
    t.put(0, "Dour Port-Mage", 1);
    assert_ne!(at(&t, s).types & CREATURE, 0);
    assert_eq!(t.pt(s), (6, 5));
    let i = t.0.idx(id_of(&t, "Dour Port-Mage")).unwrap();
    t.0.kill(i);
    assert_eq!(at(&t, s).types & CREATURE, 0);
}
#[test]
fn port_mage_draws_once_for_all_that_leave_alive() {
    let mut t = b(0);
    t.put(0, "Dour Port-Mage", 1);
    t.put(0, "Glen Elendra Archmage", 1);
    t.put(0, "Tax Collector", 1);
    let k = t.put(0, BRAGO, 1);
    connect(&mut t, k);
    assert_eq!(t.0.pl[0].hand.len(), 1);
    let i = t.0.idx(id_of(&t, "Tax Collector")).unwrap();
    t.0.kill(i);
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn watcher_gives_the_best_of_four() {
    let mut t = b(2);
    library(&mut t, 0, &["Snow-Covered Plains", "Panharmonicon", "Snow-Covered Plains", "Snow-Covered Plains", "Snow-Covered Island"]);
    t.hand(0, "Watcher for Tomorrow");
    t.cast(0);
    let w = id_of(&t, "Watcher for Tomorrow");
    assert!(at(&t, w).tapped);
    assert_eq!((at(&t, w).hidden, t.0.pl[0].library.len()), (Some(t.c("Panharmonicon")), 4));
    let i = t.0.idx(w).unwrap();
    t.0.kill(i);
    assert_eq!(in_hand(&t, 0, "Panharmonicon"), 1);
}
#[test]
fn detained_until_the_next_turn() {
    let mut t = b(5);
    let d = t.put(1, DRAGON, 1);
    t.put(1, "Sol Ring", 1);
    let big = t.put(1, "The Mightstone and Weakstone", 1);
    t.hand(0, "Lavinia of the Tenth");
    t.cast(0);
    t.0.refresh();
    assert_ne!(at(&t, d).kw & CANT_ATTACK, 0);
    assert_ne!(at(&t, d).kw & CANT_BLOCK, 0);
    assert_eq!((at(&t, big).detained, t.0.mana_available(1)), (None, 0));
    t.0.active = 0;
    t.0.begin_turn();
    t.0.refresh();
    assert_eq!((at(&t, d).kw & CANT_ATTACK, at(&t, d).detained), (0, None));
}
#[test]
fn detention_sphere_takes_namesakes_and_gives_them_back() {
    let mut t = b(3);
    t.put(1, DRAGON, 2);
    t.put(2, DRAGON, 1);
    t.hand(0, "Detention Sphere");
    t.cast(0);
    assert_eq!(t.n(1, DRAGON) + t.n(2, DRAGON), 0);
    let i = t.0.idx(id_of(&t, "Detention Sphere")).unwrap();
    t.0.kill(i);
    assert_eq!((t.n(1, DRAGON), t.n(2, DRAGON)), (2, 1));
}
#[test]
fn riptide_gearhulk_tucks_third_from_the_top() {
    let mut t = b(5);
    t.put(1, DRAGON, 1);
    t.hand(0, "Riptide Gearhulk");
    t.cast(0);
    let l = &t.0.pl[1].library;
    assert_eq!((t.n(1, DRAGON), l[l.len() - 3]), (0, t.c(DRAGON)));
}
#[test]
fn glasspool_mimic_copies() {
    let mut t = b(3);
    t.put(0, WALL, 1);
    t.hand(0, "Glasspool Mimic");
    t.cast(0);
    assert_eq!((t.n(0, WALL), t.0.pl[0].hand.len()), (2, 1));
    // and flickered it is a Mimic again, that may copy anew
    let m = t.0.bf.iter().find(|m| m.orig.is_some()).unwrap().id;
    t.0.flicker(&[m], 0, false, false);
    assert_eq!(t.n(0, WALL), 2);
    assert_eq!(t.0.bf.iter().filter(|m| m.orig == Some(t.c("Glasspool Mimic"))).count(), 1);
}

// ---- other ways to cast
#[test]
fn prototype_is_small_until_it_is_flickered() {
    let mut t = b(3);
    t.hand(0, "Combat Thresher");
    t.cast(1);
    let c = id_of(&t, "Combat Thresher");
    assert_eq!((t.pt(c), t.0.pl[0].hand.len()), ((1, 1), 1));
    t.0.flicker(&[c], 0, false, false);
    t.0.refresh();
    assert_eq!(t.pt(id_of(&t, "Combat Thresher")), (3, 3));
}
#[test]
fn warp_leaves_and_can_be_cast_again() {
    let mut t = b(6);
    t.hand(0, "Anticausal Vestige");
    t.cast(1);
    assert_eq!((t.n(0, "Anticausal Vestige"), t.0.mana_available(0)), (1, 2));
    t.0.end_turn();
    assert_eq!(t.n(0, "Anticausal Vestige"), 0);
    assert_eq!(t.0.pl[0].exile.iter().filter(|e| e.card == t.c("Anticausal Vestige")).count(), 1);
    t.0.active = 0;
    t.0.begin_turn();
    t.0.phase = Phase::Main1;
    let k = t.0.pl[0].exile.iter().position(|e| e.card == t.c("Anticausal Vestige")).unwrap();
    assert!(t.0.legal(0, Action::Cast(From::Exile(k), 0)) && !t.0.legal(0, Action::Cast(From::Exile(k), 1)));
}

// ---- spells
#[test]
fn swan_song_and_offer_pay_the_opponent() {
    for (name, token, n) in [("Swan Song", "Swan Song Bird", 1), ("An Offer You Can't Refuse", "Treasure", 2)] {
        let mut t = b(1);
        t.put(0, "Snow-Covered Island", 1);
        t.put(0, DRAGON, 3);
        t.put(1, "Plains", 5);
        t.hand(0, name);
        they_cast(&mut t, 1, "Cleansing Nova");
        assert_eq!((t.n(0, DRAGON), t.n(1, token), t.n(0, token)), (3, n, 0), "{name}");
    }
}
#[test]
fn muddle_transmutes_for_the_resonator() {
    let mut t = b(0);
    t.put(0, "Snow-Covered Island", 3);
    library(&mut t, 0, &["Snow-Covered Plains", WALL, RESONATOR, "Snow-Covered Plains"]);
    t.put(0, BRAGO, 1);
    t.put(0, "Sol Ring", 1);
    t.hand(0, "Muddle the Mixture");
    let a = Action::Ability(0, 0, 0);
    let a = t.0.actions(0, false).into_iter().find(|x| matches!(x, Action::Ability(..) | Action::HandAbility(..)) && *x != a).unwrap();
    t.0.act(0, a);
    assert_eq!((in_hand(&t, 0, RESONATOR), in_grave(&t, 0, "Muddle the Mixture")), (1, 1));
}
#[test]
fn trinket_mage_finds_the_missing_piece() {
    let mut t = b(3);
    library(&mut t, 0, &["Snow-Covered Plains", "Arcum's Astrolabe", "Tormod's Crypt", "Sol Ring", "Snow-Covered Plains"]);
    t.put(0, BRAGO, 1);
    t.put(0, RESONATOR, 1);
    t.hand(0, "Trinket Mage");
    t.cast(0);
    assert_eq!(in_hand(&t, 0, "Sol Ring"), 1);
}
#[test]
fn teferi_allows_only_sorcery_timing() {
    let mut t = b(0);
    t.put(0, "Teferi, Time Raveler", 1);
    t.put(0, DRAGON, 1);
    t.put(1, "Plains", 4);
    t.hand(1, "Swords to Plowshares");
    assert!(!t.0.legal(1, Action::Cast(From::Hand(0), 0)));
    t.0.active = 1;
    assert!(t.0.legal(1, Action::Cast(From::Hand(0), 0)));
}
#[test]
fn mystic_remora_grows_dearer() {
    let mut t = b(1);
    t.put(0, "Mystic Remora", 1);
    t.put(1, "Mountain", 1);
    let n = t.0.pl[0].hand.len();
    they_cast(&mut t, 1, "Sol Ring");
    assert_eq!(t.0.pl[0].hand.len(), n + 1);
    t.0.active = 0;
    t.0.begin_turn();
    assert_eq!((t.n(0, "Mystic Remora"), at(&t, id_of(&t, "Mystic Remora")).charge), (1, 1));
    t.0.begin_turn();
    assert_eq!(t.n(0, "Mystic Remora"), 0);
}
#[test]
fn face_down_creatures_draw() {
    let mut t = b(5);
    t.hand(0, "They Came from the Pipes");
    t.cast(0);
    assert_eq!((t.0.pl[0].hand.len(), t.n(0, "Manifest 2/2"), t.0.pl[0].gy.len()), (2, 2, 2));
}
#[test]
fn angel_of_indemnity_raises_and_encores() {
    let mut t = b(8);
    let c = t.c(WALL);
    t.0.pl[0].gy.push(c);
    t.hand(0, "Angel of Indemnity");
    t.cast(0);
    assert_eq!((t.n(0, WALL), t.0.pl[0].hand.len()), (1, 1));
    let i = t.0.idx(id_of(&t, "Angel of Indemnity")).unwrap();
    t.0.kill(i);
    for m in &mut t.0.bf { m.tapped = false }
    let a = t.0.actions(0, false).into_iter().find(|&a| { let mut g = t.0.shallow(); g.act(0, a); g.bf.iter().filter(|m| m.card == t.c("Angel of Indemnity")).count() == 3 });
    t.0.act(0, a.unwrap());
    assert_eq!(t.n(0, "Angel of Indemnity"), 3);
    t.0.end_turn();
    assert_eq!(t.n(0, "Angel of Indemnity"), 0);
}
#[test]
fn hengegate_pathway_has_two_sides() {
    let mut t = b(0);
    t.put(0, "Snow-Covered Plains", 2);
    t.hand(0, "Hengegate Pathway");
    t.hand(0, "Counterspell");
    t.0.finish_turn();
    assert_eq!(t.n(0, "Mistgate Pathway"), 1);
}
#[test]
fn a_treasure_pays_only_once() {
    let mut t = T::of("sai");
    let m = t.put(0, "Master Transmuter", 1);
    let gem = t.put(0, "Treasure", 1);
    t.hand(0, "Myr Battlesphere");
    let a = Action::Ability(m, 0, gem as i32);
    assert!(!t.0.legal(0, a));
    t.put(0, "Island", 1);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!((t.n(0, "Myr Battlesphere"), t.n(0, "Treasure")), (1, 0));
}
#[test]
fn a_flicker_that_copies_itself_ends() {
    // Dualcaster Mage copies Cloudshift, which flickers Dualcaster Mage
    let mut t = b(1);
    t.put(0, WALL, 1);
    t.put(1, "Mountain", 3);
    t.hand(1, "Dualcaster Mage");
    t.hand(0, "Cloudshift");
    t.0.act(0, Action::Cast(From::Hand(0), 0));
    assert_eq!((t.n(0, WALL), t.0.pl[0].hand.len(), in_grave(&t, 0, "Cloudshift")), (1, 1, 1));
}
#[test]
fn brago_pods_are_sound() {
    conserved(["brago", "giada", "satya", "gornog"], 0..30);
    conserved(["brago", "zaffai", "hermes", "brago"], 50..75);
}

// ---- the loop, played to its end
#[test]
fn a_loop_that_only_pays_for_itself_grows() {
    // two mana from Sol Ring: nothing over. The lands pay for Borne Upon a Wind and one more rock, and then for everything
    let mut t = b(4);
    let k = t.put(0, BRAGO, 1);
    // (a copy has as many targets as the original)
    for n in [RESONATOR, "Sol Ring", "Lightning Greaves", "Panharmonicon"] { t.put(0, n, 1); }
    for n in ["Borne Upon a Wind", "Arcane Signet", "Riptide Gearhulk"] { t.hand(0, n); }
    t.put(1, GOBLIN, 3);
    connect(&mut t, k);
    assert_eq!((t.n(0, "Riptide Gearhulk"), t.n(1, GOBLIN)), (1, 0));
    // without the lands it can't be done
    let mut t = b(0);
    let k = t.put(0, BRAGO, 1);
    for n in [RESONATOR, "Sol Ring"] { t.put(0, n, 1); }
    for n in ["Borne Upon a Wind", "Arcane Signet", "Riptide Gearhulk"] { t.hand(0, n); }
    connect(&mut t, k);
    assert_eq!(t.n(0, "Riptide Gearhulk"), 0);
}
#[test]
fn the_lands_are_kept_for_the_loop() {
    let mut t = b(4);
    t.put(0, BRAGO, 1);
    for n in [RESONATOR, "Sol Ring"] { t.put(0, n, 1); }
    for n in ["Borne Upon a Wind", "Arcane Signet", "Riptide Gearhulk", "Panharmonicon"] { t.hand(0, n); }
    t.0.finish_turn();
    assert_eq!((t.n(0, "Riptide Gearhulk"), t.n(0, "Panharmonicon")), (1, 1));
}
#[test]
fn a_flicker_after_the_loop_takes_everything_again() {
    let mut t = b(0);
    let k = t.put(0, BRAGO, 1);
    for n in [RESONATOR, "Sol Ring"] { t.put(0, n, 1); }
    connect(&mut t, k);
    let hand = t.0.pl[0].hand.len();
    let r = t.0.idx(id_of(&t, RESONATOR)).unwrap();
    t.0.leave(r, How::Exile);
    t.put(0, WALL, 1);
    let k = id_of(&t, BRAGO);
    t.0.connects(k, 1);
    assert_eq!(t.0.pl[0].hand.len(), hand + 1);
}
#[test]
fn brago_does_not_trade_himself_with_the_loop_ready() {
    let blocks = |ready: bool| {
        let mut t = b(4);
        let k = t.put(0, BRAGO, 1);
        if ready { for n in [RESONATOR, "Sol Ring"] { t.put(0, n, 1); } }
        // 4/4: it would kill Brago, who with the Drake would kill it
        t.put(0, "Peregrine Drake", 1);
        let a = t.put(1, "Lathliss, Dragon Queen", 1);
        let i = t.0.idx(a).unwrap();
        t.0.bf[i].lost = FLYING;
        t.0.bf[i].dmg = 2;
        t.0.refresh();
        t.0.active = 1;
        let mut v = vec![(a, 0, vec![])];
        t.0.choose_blocks(0, &mut v);
        v[0].2.contains(&k)
    };
    assert!(!blocks(true));
}
#[test]
fn a_hoard_of_treasures_is_spent() {
    let mut t = b(0);
    t.put(0, "Treasure", 40);
    t.hand(0, "Panharmonicon");
    t.0.main_phase();
    assert_eq!(t.n(0, "Panharmonicon"), 1);
}

// ---- exile within the loop, for good
/// The loop, with this card, against three full boards. What is left of them, lands aside.
fn swept(card: &str, board: &[(&str, usize)], before: impl Fn(&mut T)) -> (T, Vec<String>) {
    let mut t = b(0);
    let k = t.put(0, BRAGO, 1);
    for n in [RESONATOR, "Sol Ring"] { t.put(0, n, 1); }
    for q in 1..4 { t.put(q, "Mountain", 5); for &(n, k) in board { t.put(q, n, k); } }
    t.put(0, card, 1);
    before(&mut t);
    if std::env::var("LOG").is_ok() { t.0.log = Some(vec![]) }
    t.0.connects(k, 1);
    let left = t.0.bf.iter().filter(|m| m.ctrl != 0 && m.types & LAND == 0).map(|m| t.0.def(m.card).name.clone()).collect();
    (t, left)
}
const FULL: &[(&str, usize)] = &[("Lathliss, Dragon Queen", 1), ("Leyline Tyrant", 1), ("Dragon Tempest", 1), ("Arcane Signet", 1), (GOBLIN, 2), ("Dragon 5/5", 2)];
#[test]
fn detention_sphere_exiles_everything_within_the_loop() {
    let (t, left) = swept("Detention Sphere", FULL, |_| {});
    // only the last group comes back when it leaves
    assert!(left.is_empty(), "{left:?}");
    assert!(at(&t, id_of(&t, "Detention Sphere")).exiled.len() <= 3);
    assert_eq!(t.n(1, "Mountain"), 5);
    // what it held before is taken again
    let (_, left) = swept("Detention Sphere", FULL, |t| {
        let (i, c) = (t.0.idx(id_of(t, "Detention Sphere")).unwrap(), t.c("Leyline Tyrant"));
        t.0.bf[i].exiled.push((c, 1));
    });
    assert!(left.is_empty(), "{left:?}");
}
#[test]
fn skyclave_apparition_leaves_no_token_within_the_loop() {
    let (_, left) = swept("Skyclave Apparition", &[("Arcane Signet", 2), (GOBLIN, 6), ("Dragon Tempest", 1)], |_| {});
    // (the first rounds, until it is clear that there is no end, are played the plain way)
    assert!(left.len() <= 3 && left.iter().all(|n| n == "Illusion"), "{left:?}");
}
#[test]
fn grasp_of_fate_takes_tokens_and_commanders_within_the_loop() {
    let (t, left) = swept("Grasp of Fate", &[("Lathliss, Dragon Queen", 1), ("Dragon 5/5", 4)], |t| {
        let (i, c) = (t.0.idx(id_of(t, "Grasp of Fate")).unwrap(), t.c("Leyline Tyrant"));
        for q in 1..4 { t.0.bf[i].exiled.push((c, q)) }
    });
    assert!(left.is_empty(), "{left:?}");
    // at the end it holds the best card of each again
    assert_eq!(at(&t, id_of(&t, "Grasp of Fate")).exiled.len(), 3);
}
#[test]
fn reality_acid_isnt_lost_to_what_dies_within_the_loop() {
    let (t, left) = swept("Reality Acid", FULL, |_| {});
    assert!(left.is_empty(), "{left:?}");
    assert_eq!(t.n(1, "Mountain"), 0);
}
#[test]
fn the_loop_doesnt_draw_its_player_to_death() {
    let life = |crawler: bool| {
        let mut t = b(0);
        let k = t.put(0, BRAGO, 1);
        for n in [RESONATOR, "Sol Ring", WALL] { t.put(0, n, 1); }
        if crawler { t.put(1, "Scrawling Crawler", 1); }
        t.0.pl[0].life = 17;
        connect(&mut t, k);
        (t.0.pl[0].life, t.0.pl[0].hand.len())
    };
    let (l, h) = life(true);
    assert!(l >= 9 && h > 3, "{l} {h}");
    let h = life(false).1;
    assert!(h > 20, "{h}");
}
#[test]
fn bounce_and_reality_acid_go_together() {
    // the only thing worth it is doomed: the Acid comes back instead
    let mut t = b(8);
    let tyrant = t.put(1, "Leyline Tyrant", 1);
    let a = t.put(0, "Reality Acid", 1);
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].attached = tyrant;
    t.put(2, GOBLIN, 1);
    t.hand(0, "Venser, Shaper Savant");
    t.cast(0);
    assert_eq!((in_hand(&t, 0, "Reality Acid"), in_grave(&t, 1, "Leyline Tyrant"), t.n(2, GOBLIN)), (1, 1, 1));
    // other removal takes something else than what is doomed
    let mut t = b(8);
    let tyrant = t.put(1, "Leyline Tyrant", 1);
    t.put(1, "Dragon Tempest", 1);
    let a = t.put(0, "Reality Acid", 1);
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].attached = tyrant;
    t.hand(0, "Detention Sphere");
    t.cast(0);
    assert_eq!((t.n(1, "Leyline Tyrant"), t.n(1, "Dragon Tempest")), (1, 0));
}

#[test]
fn grasp_of_fate_leaves_thunderbreak_regent_alone_within_the_loop() {
    // each time a Dragon is targeted: 3 damage
    let (t, _) = swept("Grasp of Fate", &[("Thunderbreak Regent", 2), ("Dragon 5/5", 6)], |_| {});
    assert!(t.0.pl[0].alive && t.life(0) >= 20, "{} {:?}", t.life(0), t.0.log);
}
#[test]
fn grasp_of_fate_doesnt_cost_reality_acid_within_the_loop() {
    let (t, left) = swept("Grasp of Fate", FULL, |t| { t.put(0, "Reality Acid", 1); });
    // everything goes, lands as well
    assert_eq!((t.n(1, "Mountain") + t.n(2, "Mountain") + t.n(3, "Mountain"), left.len()), (0, 0), "{left:?}");
}

// ---- what a search is for, what removal is for
/// What Trinket Mage or Tribute Mage finds with these on the battlefield, in round 3.
fn finds(mage: &str, lands: usize, there: &[&str]) -> String {
    let mut t = b(lands);
    t.0.turn = 9;
    for n in there {
        t.put(0, n, 1);
        let c = t.c(n);
        t.0.pl[0].library.retain(|&k| k != c);
    }
    t.hand(0, mage);
    t.cast(0);
    assert_eq!(t.0.pl[0].hand.len(), 1);
    t.0.def(t.0.pl[0].hand[0]).name.clone()
}
#[test]
fn a_search_finds_the_piece_that_is_hard_to_come_by() {
    // the sources of mana are there: one of two cards that copy the trigger
    assert_eq!(finds("Trinket Mage", 3, &["Arcane Signet", "Thought Vessel"]), CAMERA);
    assert_eq!(finds("Trinket Mage", 3, &[BRAGO, "Arcane Signet", "Thought Vessel"]), CAMERA);
    assert_eq!(finds("Trinket Mage", 5, &[BRAGO, "The Mightstone and Weakstone"]), CAMERA);
    assert_eq!(finds("Tribute Mage", 5, &[BRAGO, "Sol Ring"]), RESONATOR);
    // with nothing there yet, or with a copier, the mana comes first
    assert_eq!(finds("Trinket Mage", 3, &[]), "Sol Ring");
    assert_eq!(finds("Trinket Mage", 3, &[BRAGO]), "Sol Ring");
    assert_eq!(finds("Trinket Mage", 5, &[BRAGO, RESONATOR]), "Sol Ring");
    assert_ne!(finds("Tribute Mage", 5, &[BRAGO, CAMERA]), RESONATOR);
}
#[test]
fn removal_waits_for_more_than_a_mana_creature() {
    let gain = |spell: &str, theirs: &str, turn: u32| {
        let mut t = b(2);
        t.0.turn = turn;
        t.put(1, theirs, 1);
        t.hand(0, spell);
        t.0.ranked(0, vec![Action::Cast(From::Hand(0), 0)])[0].0
    };
    for spell in ["Path to Exile", "Swords to Plowshares"] {
        for turn in [5, 25] {
            for elf in ["Llanowar Elves", "Ilysian Caryatid"] { assert!(gain(spell, elf, turn) < 0.0, "{spell} {elf} {turn}") }
        }
        assert!(gain(spell, DRAGON, 25) > 0.0, "{spell}");
        // a commander isn't ruled out, whatever it is
        assert!(gain(spell, "Lathliss, Dragon Queen", 9) > -10.0);
    }
}
#[test]
fn removal_opens_the_way_for_a_kill() {
    // a mana creature, but the only blocker between Brago's player and a win
    for spell in ["Path to Exile", "Swords to Plowshares"] {
        for (elf, life, alive) in [("Llanowar Elves", 4, 1), ("Ilysian Caryatid", 6, 1), ("Llanowar Elves", 6, 3), ("Birds of Paradise", 5, 2)] {
            let mut t = b(3);
            t.0.turn = 21;
            t.put(0, "Peregrine Drake", 1);
            t.put(0, "Riptide Gearhulk", 1);
            t.put(1, elf, 1);
            for q in 1..4 {
                t.put(q, "Forest", 5);
                (t.0.pl[q as usize].life, t.0.pl[q as usize].alive) = (if q == 1 { life } else { 40 }, q <= alive);
                t.0.pl[q as usize].hand.clear();
            }
            t.hand(0, spell);
            t.0.finish_turn();
            assert!(!t.0.pl[1].alive, "{spell} {elf} {life} {alive}");
        }
    }
}
#[test]
fn an_army_of_birds_kills_everyone_it_can() {
    let mut t = b(6);
    t.put(0, BRAGO, 1);
    t.put(0, "Channeler's Bird", 60);
    for (q, life) in [(1u8, 25), (2, 25), (3, 40)] {
        t.put(q, GOBLIN, 3);
        t.put(q, "Mountain", 6);
        t.0.pl[q as usize].life = life;
        for _ in 0..3 { t.hand(q, "Mountain"); }
    }
    t.put(1, DRAGON, 5);
    t.0.phase = Phase::Combat;
    let a = t.0.choose_attacks();
    t.0.combat(&a);
    assert!((1..4).filter(|&q| !t.0.pl[q].alive).count() >= 2);
}
#[test]
fn nothing_is_flickered_into_a_containment_priest() {
    for copier in [false, true] {
        let mut t = b(3);
        let k = t.put(0, BRAGO, 1);
        for n in [WALL, "Trinket Mage", "Aether Channeler", "Thought Vessel", "Sol Ring"] { t.put(0, n, 1); }
        if copier { t.put(0, RESONATOR, 1); }
        t.put(1, "Containment Priest", 1);
        t.0.connects(k, 2);
        for n in [BRAGO, WALL, "Trinket Mage", "Aether Channeler"] { assert_eq!(t.n(0, n), 1, "{n} {copier}"); }
        // nor by a spell
        t.hand(0, "Cloudshift");
        t.0.phase = Phase::Main2;
        t.0.main_phase();
        assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & CREATURE != 0).count(), 4);
    }
}
#[test]
fn the_loop_pays_life_only_for_what_makes_the_others_dear() {
    // (with little life too, once nothing on the table could take the rest: Goblin Bombardment has to go first)
    for (life, least, gun) in [(40, 38, false), (20, 18, false), (11, 9, false), (6, 4, false), (2, 2, false), (6, 1, true)] {
        let mut t = b(0);
        let k = t.put(0, BRAGO, 1);
        for n in [RESONATOR, "Sol Ring", "Aether Channeler"] { t.put(0, n, 1); }
        t.0.pl[0].life = life;
        t.put(1, "Hexing Squelcher", 1);
        t.put(1, GOBLIN, 8);
        if gun { t.put(1, "Goblin Bombardment", 1); }
        t.0.connects(k, 1);
        assert!(t.0.pl[0].life >= least, "{life}: {}", t.0.pl[0].life);
        assert!(gun || t.n(0, "Channeler's Bird") > 60, "{life}: {}", t.n(0, "Channeler's Bird"));
        assert_eq!(t.n(1, GOBLIN), if life > 2 { 0 } else { 8 }, "{life} {gun}");
    }
}
#[test]
fn a_ward_that_takes_the_mana_does_not_stop_the_loop() {
    for rocks in [&["Sol Ring"][..], &["Arcane Signet", "Thought Vessel"]] {
        let mut t = b(0);
        let k = t.put(0, BRAGO, 1);
        for n in [RESONATOR, "Aether Channeler"].iter().chain(rocks) { t.put(0, n, 1); }
        t.put(1, "Hulking Raptor", 1);
        t.put(2, GOBLIN, 2);
        t.0.connects(k, 1);
        assert!(t.n(0, "Channeler's Bird") > 60, "{rocks:?}: {}", t.n(0, "Channeler's Bird"));
        assert_eq!(t.n(2, GOBLIN), 0);
    }
}
#[test]
fn the_copier_is_cast_before_the_attack_that_needs_it() {
    for hand in [&["Elesh Norn, Mother of Machines", RESONATOR][..], &["Riptide Gearhulk", RESONATOR], &["Elesh Norn, Mother of Machines", CAMERA], &[RESONATOR]] {
        for lands in [5, 6] {
            let mut t = b(lands);
            t.0.turn = 25;
            let mine = [BRAGO, "Peregrine Drake", "Skyclave Apparition", "Watcher for Tomorrow"];
            for n in mine { t.put(0, n, 1); }
            for n in mine.iter().chain(hand) { let c = t.c(n); t.0.pl[0].library.retain(|&k| k != c); }
            for q in 1..4 { t.put(q, "Mountain", 5); t.put(q, GOBLIN, 2); }
            for n in hand { t.hand(0, n) }
            t.0.log = Some(vec![]);
            t.0.finish_turn();
            assert!(t.0.log.as_ref().unwrap().iter().any(|l| l.contains("combo: ")), "{hand:?} {lands}");
        }
    }
}
#[test]
fn a_flicker_in_combat_does_not_take_out_the_attacker_that_matters() {
    // the trial of the spell looks at the best target, the choice of the target at the fight it is cast in
    let mut t = b(3);
    let k = t.put(0, BRAGO, 1);
    for n in [CAMERA, "Sol Ring", "Helpful Hunter"] { t.put(0, n, 1); }
    let h = t.put(0, "Solemn Simulacrum", 1);
    for q in 1..4 { t.put(q, "Mountain", 5); }
    t.hand(0, "Cloudshift");
    for id in [k, h] { let i = t.0.idx(id).unwrap(); t.0.bf[i].attacking = Some(1); }
    t.0.phase = Phase::Combat;
    t.0.fighting = Some(Some(vec![(k, 1, vec![]), (h, 1, vec![])]));
    t.0.act(0, Action::Cast(From::Hand(0), 0));
    assert!(t.0.bf[t.0.idx(k).unwrap()].attacking.is_some());
}

// ---- a loop that draws by a detour still takes the boards
/// What the opponents (8 nonland permanents and 6 lands each) keep after the loop with these cards: nonland permanents, lands, cards in the library.
fn left_after(cards: &[&str], grave: &[&str], library: usize) -> (usize, usize, usize) {
    let mut t = b(6);
    let k = t.put(0, BRAGO, 1);
    for n in [RESONATOR, "Sol Ring", "Azorius Signet"].iter().chain(cards) { t.put(0, n, 1); }
    for n in grave { let c = t.c(n); t.0.pl[0].gy.push(c); }
    for q in 1..4 { t.put(q, GOBLIN, 7); t.put(q, "Arcane Signet", 1); t.put(q, "Mountain", 6); }
    t.0.pl[0].library.truncate(library);
    connect(&mut t, k);
    assert!(t.0.pl[0].alive);
    let of = |land: bool| t.0.bf.iter().filter(|m| m.ctrl != 0 && (m.types & LAND != 0) == land).count();
    (of(false), of(true), t.0.pl[0].library.len())
}
#[test]
fn an_angel_that_returns_cantrips_does_not_stop_the_loop() {
    let grave = [WALL, "Helpful Hunter", "Spirited Companion", "Kindly Customer"];
    for library in [16, 30] {
        let (perms, lands, cards) = left_after(&["Venser, Shaper Savant", "Angel of Indemnity"], &grave, library);
        assert_eq!((perms, lands), (0, 0), "{library}");
        assert!(cards >= 10, "{library}: {cards}");
        assert_eq!(left_after(&["Riptide Gearhulk", "Angel of Indemnity"], &grave, library).0, 0, "{library}");
    }
}
#[test]
fn a_port_mage_that_draws_does_not_stop_the_loop() {
    // Venser and Aether Channeler return him to hand first; Riptide Gearhulk is done before the library is
    for library in [16, 30] {
        for taker in ["Venser, Shaper Savant", "Aether Channeler", "Riptide Gearhulk"] {
            let (perms, lands, cards) = left_after(&[taker, "Dour Port-Mage"], &[], library);
            assert_eq!(perms, 0, "{taker} {library}");
            if taker.starts_with("Venser") { assert_eq!(lands, 0) }
            assert!(cards >= 5, "{taker} {library}: {cards}");
        }
    }
}
#[test]
fn the_creatures_that_pay_for_the_loop_may_draw_until_the_boards_are_gone() {
    // Peregrine Drake pays, and Dour Port-Mage draws whenever he leaves: eight rounds of Riptide Gearhulk are enough
    let mut t = b(6);
    let k = t.put(0, BRAGO, 1);
    for n in [RESONATOR, "Peregrine Drake", "Riptide Gearhulk", "Dour Port-Mage"] { t.put(0, n, 1); }
    for q in 1..4 { t.put(q, GOBLIN, 8); }
    t.0.pl[0].library.truncate(18);
    connect(&mut t, k);
    assert_eq!((t.n(1, GOBLIN), t.n(2, GOBLIN), t.n(3, GOBLIN)), (0, 0, 0));
    assert!(t.0.pl[0].alive && t.0.pl[0].library.len() >= 5, "{}", t.0.pl[0].library.len());
}
#[test]
fn watcher_under_another_player_gives_the_card_to_its_owner() {
    let mut t = b(2);
    library(&mut t, 0, &["Panharmonicon", "Snow-Covered Plains", "Snow-Covered Plains", "Snow-Covered Plains"]);
    // player 1's Watcher, reanimated by player 0: it hides a card of player 0's
    let c = t.c("Watcher for Tomorrow");
    let w = t.0.enter(c, 1, 0, 0, false, false, None);
    t.0.settle();
    let i = t.0.idx(w).unwrap();
    assert!(t.0.bf[i].hidden.is_some());
    t.0.kill(i);
    assert_eq!((in_hand(&t, 0, "Panharmonicon"), in_hand(&t, 1, "Panharmonicon")), (1, 0));
}
#[test]
fn drake_and_venser_empty_the_table() {
    for (lands, helper, gone) in [(5, "Panharmonicon", true), (5, "Elesh Norn, Mother of Machines", true), (4, "Panharmonicon", false)] {
        let mut t = b(0);
        t.0.pl[0].cmd_zone = false;
        t.put(0, "Snow-Covered Island", lands);
        t.put(0, helper, 1);
        for n in ["Peregrine Drake", "Venser, Shaper Savant"] { t.hand(0, n) }
        for q in 1..4 { t.put(q, "Dragonlord's Servant", 2); }
        t.0.main_phase();
        assert_eq!(t.0.bf.iter().all(|m| m.ctrl == 0 || m.types & LAND != 0), gone, "{lands} {helper}");
    }
}
/// Lightning Greaves that were moved off Brago so that his trigger can return him go back on him in the second main phase.
#[test]
fn the_greaves_go_back_on_the_best_creature() {
    for (bearer, moved) in [("Witch Enchanter", true), (BRAGO, false)] {
        let mut t = b(0);
        let ids: Vec<u32> = [BRAGO, "Witch Enchanter", "Trinket Mage"].iter().map(|n| t.put(0, n, 1)).collect();
        let g = t.put(0, "Lightning Greaves", 1);
        let i = t.0.idx(g).unwrap();
        t.0.bf[i].attached = ids[if bearer == BRAGO { 0 } else { 1 }];
        t.0.refresh();
        t.0.log = Some(vec![]);
        t.0.phase = Phase::Main2;
        t.0.main_phase();
        let i = t.0.idx(g).unwrap();
        assert_eq!(t.0.bf[i].attached, ids[0]);
        // (and they aren't sent around for nothing)
        assert_eq!(t.0.log.as_ref().unwrap().iter().filter(|l| l.contains("equip")).count(), moved as usize);
    }
}
/// Trinket Mage gets what the loop lacks: mana beside a trigger copier, else the Camera once there is a rock for it.
#[test]
fn trinket_mage_finds_what_the_loop_lacks() {
    for (there, finds) in [(&[][..], "Sol Ring"), (&[RESONATOR], "Sol Ring"), (&[RESONATOR, "Azorius Signet"], "Sol Ring"), (&["Sol Ring"], "Peter Parker's Camera"), (&["Azorius Signet", "Thought Vessel"], "Peter Parker's Camera")] {
        for (home, held) in [(false, false), (true, false), (false, true)] {
            let mut t = b(5);
            t.0.turn = 21;
            if home { t.0.pl[0].cmd_zone = true } else { t.put(0, BRAGO, 1); }
            for c in there {
                if held { t.hand(0, c) } else { t.put(0, c, 1); }
                let id = t.c(c);
                t.0.pl[0].library.retain(|&x| x != id);
            }
            t.0.log = Some(vec![]);
            t.hand(0, "Trinket Mage");
            let k = t.0.pl[0].hand.len() - 1;
            t.0.act(0, Action::Cast(From::Hand(k), 0));
            let log = t.0.log.take().unwrap();
            let first = log.iter().find_map(|l| l.trim().strip_prefix("finds ")).unwrap();
            assert_eq!(first, finds, "{there:?} {home} {held}");
        }
    }
}
/// With little life left the first victims of Reality Acid are those whose end costs nothing, before the loop is known to be without end.
#[test]
fn the_acid_starts_with_what_ends_for_free() {
    let mut t = b(0);
    let k = t.put(0, BRAGO, 1);
    t.0.pl[0].life = 6;
    for n in ["Zulaport Cutthroat", "Glissa Sunslayer", "Bastion of Remembrance", "Cauldron of Essence", "Carnifex Demon"] { t.put(1, n, 1); }
    // (the Aura needs something to enchant)
    for n in [RESONATOR, "Sol Ring", "Reality Acid"] { t.put(0, n, 1); }
    t.0.connects(k, 1);
    assert!(t.0.pl[0].alive);
    let left = t.0.bf.iter().filter(|m| m.ctrl == 1).count();
    assert_eq!(left, 0, "life {}", t.0.pl[0].life);
}
