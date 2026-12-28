//! Bolt Bend and Redirect Lightning: the mana kept for them, and what they answer.
use super::*;
use crate::human::*;

const A: &str = "Ojer Axonil, Deepest Might";
const M: &str = "Snow-Covered Mountain";

fn s(lands: usize) -> T {
    let mut t = T::of("axonil");
    t.0.pl[0].hand.clear();
    t.0.pl[0].cmd_zone = false;
    for p in 1..4 { t.0.pl[p].hand.clear() }
    if lands > 0 { t.put(0, M, lands); }
    t
}
/// Somebody else's turn, with this creature entered for p.
fn enters(t: &mut T, p: u8, card: &str) {
    t.0.active = p;
    let c = t.c(card);
    t.0.any |= crate::db::Any::of(&t.0.db.cards[c as usize]);
    t.0.enter(c, p, p, 0, false, false, None);
    t.0.settle();
}
fn tapped(t: &T) -> usize { t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0 && m.tapped).count() }
fn hints(t: &mut T) {
    let mut h = Human::new(0, vec![]);
    h.auto = Some((Auto::Hints, vec![]));
    t.0.human = Some(Box::new(h));
    t.0.snaps = Some(vec![]);
}

#[test]
fn an_ability_is_turned_away_too() {
    for person in [false, true] {
        for bend in ["Bolt Bend", "Redirect Lightning"] {
            let mut t = s(if bend == "Bolt Bend" { 1 } else { 3 });
            let a = t.put(0, A, 1);
            t.hand(0, bend);
            let g = t.put(2, "Thunderbreak Regent", 1);
            if person { hints(&mut t) }
            // (its trigger destroys target nonland permanent an opponent controls: Regent isn't its controller's)
            enters(&mut t, 1, "Meteor Golem");
            assert!(t.0.idx(a).is_some() && t.0.idx(g).is_none() && t.0.pl[0].hand.is_empty(), "{bend} {person}");
        }
    }
}
#[test]
fn only_to_a_legal_target() {
    // "target nonland permanent an opponent controls": nothing of the Golem's controller, and nothing else is there
    let mut t = s(0);
    let a = t.put(0, A, 1);
    t.put(0, M, 1);
    t.hand(0, "Bolt Bend");
    let g = t.put(1, "Thunderbreak Regent", 1);
    enters(&mut t, 1, "Meteor Golem");
    assert!(t.0.idx(a).is_none() && t.0.idx(g).is_some());
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn damage_to_its_player_goes_to_somebody_else() {
    let mut t = s(1);
    t.put(0, A, 1);
    t.hand(0, "Bolt Bend");
    t.0.pl[0].life = 5;
    t.put(1, "Scourge of Valkas", 1);
    for _ in 0..4 { t.put(1, "Dragonlord's Servant", 1); }
    t.put(1, "Thunderbreak Regent", 4);
    enters(&mut t, 1, "Thunderbreak Regent");
    assert_eq!(t.life(0), 5);
    assert!(t.0.pl[0].hand.is_empty());
}
#[test]
fn a_mode_with_one_target_is_turned_and_two_targets_are_not() {
    let mut t = s(1);
    let a = t.put(0, A, 1);
    t.hand(0, "Bolt Bend");
    let g = t.put(1, "Thunderbreak Regent", 1);
    t.put(1, "Plains", 2);
    t.hand(1, "Destroy Evil");
    t.0.active = 1;
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert!(t.0.idx(a).is_some() && t.0.idx(g).is_none());
    let two = |n: &str| crate::game::axonil::one_target(&t.0.db.cards[t.c(n) as usize].r.trig[0].fx);
    assert!(!two("Drakuseth, Maw of Flames") && !two("Angel of the Ruins") && two("Meteor Golem"));
}
#[test]
fn another_answer_keeps_the_ability_as_it_is() {
    // nobody has a Bend, or no mana for it: he dies
    for (lands, bend) in [(0, true), (1, false)] {
        let mut t = s(lands);
        let a = t.put(0, A, 1);
        t.put(2, "Thunderbreak Regent", 1);
        if bend { t.hand(0, "Bolt Bend") }
        enters(&mut t, 1, "Meteor Golem");
        assert!(t.0.idx(a).is_none());
    }
}
/// A mana rock as the other thing to do: the pilot keeps the mana for the Bend against players who may have an answer, not against empty hands.
fn board(cards: usize) -> T {
    let mut t = s(3);
    t.put(0, A, 1);
    for p in 1..4 {
        t.put(p, "Swamp", 5);
        for _ in 0..cards { t.hand(p, "Mountain") }
    }
    t.0.pl[0].tax = 4;
    t.hand(0, "Bolt Bend");
    t
}
#[test]
fn mana_is_kept_when_an_answer_is_likely() {
    for person in [false, true] {
        for (cards, kept) in [(7, true), (0, false)] {
            let mut t = board(cards);
            t.hand(0, "Gleeful Arsonist");
            if person { hints(&mut t); t.0.human_main(0) } else { t.0.main_phase() }
            assert_eq!(tapped(&t) < 3, kept, "{cards} {person}");
        }
    }
}
#[test]
fn a_kill_is_worth_more_than_the_mana() {
    for life in [40, 12] {
        let mut t = board(7);
        t.put(0, M, 1);
        t.hand(0, "Fiery Confluence");
        for p in 1..4 { t.0.pl[p].life = life }
        t.0.pl[2].life = 12;
        t.0.main_phase();
        assert_eq!(t.0.over, life == 12);
        assert!(!t.0.pl[2].alive);
    }
}
#[test]
fn the_worth_goes_by_what_is_seen() {
    let t = board(7);
    let w = t.0.hold_worth(0);
    assert!(w > 0.0 && board(0).0.hold_worth(0) == 0.0);
    // which cards they are makes no difference
    let mut u = board(0);
    for p in 1..4 { for _ in 0..7 { u.hand(p, "Lightning Bolt") } }
    assert_eq!(u.0.hold_worth(0), w);
    let mut u = board(7);
    u.0.pl[0].tax = 0;
    assert!(u.0.hold_worth(0) < w);
    // out of reach: nothing to protect
    let b = u.put(0, "Swiftfoot Boots", 1);
    let (i, a) = (u.0.idx(b).unwrap(), u.0.bf.iter().find(|m| m.card == u.c(A)).unwrap().id);
    u.0.bf[i].attached = a;
    u.0.refresh();
    assert_eq!(u.0.hold_worth(0), 0.0);
}
