//! Paying with several colours, and the lands that make them.
use super::*;

fn cost(s: &str) -> Cost {
    s.to_string().try_into().unwrap()
}
/// Can player 0 pay this with exactly these permanents?
fn pays(deck: &str, lands: &[&str], c: &str) -> bool {
    let mut t = T::of(deck);
    for l in lands { t.put(0, l, 1); }
    t.0.can_pay(0, &cost(c), None, 0)
}
#[test]
fn the_right_land_pays_for_each_colour() {
    // the first white source isn't always the right one
    assert!(pays("borg", &["Prairie Stream", "Plains"], "{W}{U}"));
    assert!(pays("borg", &["Plains", "Prairie Stream"], "{W}{U}"));
    assert!(pays("borg", &["Arcane Sanctum", "Prairie Stream", "Isolated Chapel"], "{W}{U}{B}"));
    assert!(pays("borg", &["Isolated Chapel", "Prairie Stream", "Arcane Sanctum"], "{W}{W}{U}"));
    assert!(!pays("borg", &["Prairie Stream", "Plains", "Plains"], "{U}{U}{W}"));
    assert!(!pays("borg", &["Sol Ring", "Plains"], "{U}{1}"));
    assert!(pays("borg", &["Command Tower"], "{B}"));
}
#[test]
fn signets_and_filter_lands_need_mana_from_elsewhere() {
    assert!(!pays("zaffai", &["Izzet Signet"], "{U}"));
    assert!(pays("zaffai", &["Izzet Signet", "Sol Ring"], "{1}{U}{R}"));
    assert!(pays("zaffai", &["Izzet Signet", "Reliquary Tower"], "{U}{R}"));
    // the Island goes into the Signet, so there is only one blue
    assert!(!pays("zaffai", &["Izzet Signet", "Island"], "{U}{U}"));
    assert!(!pays("zaffai", &["Izzet Signet", "Island"], "{3}"));
    assert!(pays("zaffai", &["Study Hall", "Mountain"], "{U}"));
    assert!(pays("zaffai", &["Study Hall", "Mountain"], "{1}{R}"));
    assert!(!pays("zaffai", &["Study Hall", "Mountain"], "{U}{R}"));
    assert!(pays("satya", &["Mystic Gate", "Plains"], "{U}{U}"));
    assert!(!pays("satya", &["Mystic Gate", "Mountain"], "{U}{U}"));
    assert!(pays("satya", &["Mystic Gate", "Mountain"], "{1}{R}"));
}
#[test]
fn hybrid_and_phyrexian_mana() {
    assert!(pays("zaffai", &["Island", "Mountain"], "{U/R}{U/R}"));
    assert!(!pays("zaffai", &["Island", "Reliquary Tower"], "{U/R}{U/R}"));
    let mut t = T::of("satya");
    t.put(0, "Mountain", 4);
    let c = t.c("Tezzeret's Gambit");
    assert_eq!(t.0.def(c).mv, 4);
    t.hand(0, "Tezzeret's Gambit");
    t.cast(1);
    assert_eq!((t.life(0), t.untapped(0)), (38, 1)); // {3} and 2 life
}
#[test]
fn a_pain_land_hurts_only_for_colours() {
    let mut t = T::of("zaffai");
    t.put(0, "Shivan Reef", 1);
    t.put(0, "Island", 1);
    t.hand(0, "Sol Ring");
    t.cast(1);
    assert_eq!(t.life(0), 40);
    let mut t = T::of("zaffai");
    t.put(0, "Shivan Reef", 1);
    t.hand(0, "Ponder");
    t.cast(1);
    assert_eq!(t.life(0), 39);
}
#[test]
fn it_keeps_the_colour_that_the_hand_needs() {
    // Sol Ring for {1}: with Ponder in hand the Mountain pays, with Faithless Looting the Island
    for (card, stays) in [("Ponder", "Island"), ("Faithless Looting", "Mountain")] {
        let mut t = T::of("zaffai");
        let (a, b) = (t.put(0, "Island", 1), t.put(0, "Mountain", 1));
        t.hand(0, "Sol Ring");
        t.hand(0, card);
        t.cast(1);
        let id = if stays == "Island" { a } else { b };
        assert!(!t.0.bf[t.0.idx(id).unwrap()].tapped, "{card}");
    }
}
#[test]
fn lands_that_enter_tapped_or_not() {
    let enters = |deck: &str, others: &[&str], hand: &[&str], land: &str| {
        let mut t = T::of(deck);
        for o in others { t.put(0, o, 1); }
        for h in hand { t.hand(0, h); }
        let id = t.0.enter(t.c(land), 0, 0, 0, false, false, None);
        t.0.settle();
        t.0.bf[t.0.idx(id).unwrap()].tapped
    };
    assert!(enters("borg", &["Sol Ring"], &[], "Port Town"));
    assert!(!enters("borg", &[], &["Island"], "Port Town"));
    assert!(enters("borg", &["Plains"], &[], "Prairie Stream"));
    assert!(!enters("borg", &["Plains", "Swamp"], &[], "Prairie Stream"));
    assert!(enters("borg", &["Swamp"], &[], "Glacial Fortress"));
    assert!(!enters("borg", &["Prairie Stream"], &[], "Glacial Fortress")); // it is a Plains Island
    assert!(!enters("borg", &[], &[], "Morphic Pool"));
}
#[test]
fn bounce_and_fetch_lands() {
    let mut t = T::of("zaffai");
    let i = t.put(0, "Island", 1);
    let k = t.0.idx(i).unwrap();
    t.0.bf[k].tapped = true;
    t.put(0, "Mountain", 1);
    t.0.enter(t.c("Izzet Boilerworks"), 0, 0, 0, false, false, None);
    t.0.settle();
    assert_eq!((t.n(0, "Island"), t.n(0, "Mountain"), t.0.pl[0].hand.len()), (0, 1, 1));
    // three colours: the search takes the one that the hand misses
    let mut t = T::of("borg");
    t.put(0, "Plains", 2);
    let e = t.put(0, "Evolving Wilds", 1);
    t.hand(0, "Extraction Integrant");
    t.0.act(0, Action::Ability(e, 0, 0));
    assert_eq!((t.n(0, "Swamp"), t.n(0, "Evolving Wilds")), (1, 0));
}
#[test]
fn exotic_orchard_copies_the_opponents() {
    let mut t = T::of("zaffai");
    t.put(0, "Exotic Orchard", 1);
    assert!(!t.0.can_pay(0, &cost("{1}"), None, 0));
    t.put(1, "Mountain", 1);
    assert!(t.0.can_pay(0, &cost("{R}"), None, 0) && !t.0.can_pay(0, &cost("{U}"), None, 0));
}
#[test]
fn a_copy_is_a_token() {
    let mut t = T::of("satya");
    let a = t.put(0, "Solemn Simulacrum", 1);
    t.0.copy_token(a, 0, 1, true, None, Some(How::Sacrifice));
    t.0.refresh();
    assert_eq!(t.n(0, "Solemn Simulacrum"), 2);
    let k = t.0.bf.iter().position(|m| m.copy).unwrap();
    assert!(t.0.view(k).token && t.0.bf[k].kw & HASTE != 0 && t.0.bf[k].until.is_some());
}
