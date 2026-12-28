//! Ojer Axonil at a table with what was released beside him: Mirrorform, and the Bends against it.
use super::*;

const A: &str = "Ojer Axonil, Deepest Might";
const TEMPLE: &str = "Temple of Power";
const BIRD: &str = "Bird 1/1";
const FORM: &str = "Mirrorform";

/// Hermes in the first seat, with the rules that Axonil's cards need.
fn s(islands: usize) -> T {
    let mut t = T::of("hermes");
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    t.put(0, "Island", islands);
    t
}
fn mirror(t: &mut T, id: u32) {
    t.hand(0, FORM);
    let a = Action::Cast(From::Hand(t.0.pl[0].hand.len() - 1), 0);
    t.0.aim = Some(id);
    assert!(t.0.legal(0, a), "not castable");
    t.0.act(0, a);
    t.0.aim = None;
    t.0.settle();
}

#[test]
fn a_mirrored_axonil_burns_and_stays_dead() {
    let mut t = s(6);
    t.put(0, BIRD, 1);
    let stone = t.put(0, "Mind Stone", 1);
    let a = t.put(1, A, 1);
    mirror(&mut t, a);
    // the legend rule leaves one of them
    assert_eq!((t.n(0, A), t.n(1, A)), (1, 1));
    // its owner's red source deals his power, and the original does the same for the other player only
    let i = t.put(0, "Spear Spewer", 1);
    let v = t.0.view(t.0.idx(i).unwrap());
    t.0.dmg_player(2, 1, &v, false);
    assert_eq!(t.life(2), 36);
    // what dies is no double-faced card: nothing comes back as the Temple
    let last = t.0.bf.iter().position(|m| m.ctrl == 0 && m.card == t.c(A)).unwrap();
    t.0.leave(last, How::Destroy);
    t.0.settle();
    assert_eq!((t.n(0, A), t.n(0, TEMPLE), t.n(1, A), t.n(1, TEMPLE)), (0, 0, 1, 0));
    assert!(t.0.idx(stone).is_none());
}
#[test]
fn a_mirrored_temple_has_no_other_face() {
    let mut t = s(6);
    let stone = t.put(0, "Mind Stone", 1);
    let temple = t.put(1, TEMPLE, 1);
    mirror(&mut t, temple);
    assert_eq!(t.n(0, TEMPLE), 1);
    let i = t.0.idx(stone).unwrap();
    let v = t.0.view(i);
    let mut c = t.0.ctx(0, v);
    t.0.run(Box::leak(Box::new([crate::db::Fx::TurnBack])), &mut c);
    assert_eq!((t.n(0, TEMPLE), t.n(0, "Mind Stone")), (1, 0));
}
#[test]
fn bolt_bend_turns_mirrorform_away() {
    // The person at the table copies its Leviathan; whoever has Axonil makes that one a Bird
    let mut t = T::of("axonil");
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    t.put(0, "Snow-Covered Mountain", 1);
    t.put(0, A, 1);
    t.hand(0, "Bolt Bend");
    t.put(1, "Island", 6);
    let it = t.put(1, "Stormtide Leviathan", 1);
    for _ in 0..4 { t.put(1, BIRD, 1); }
    t.put(2, "Dragonlord's Servant", 1);
    t.hand(1, FORM);
    t.0.active = 1;
    let a = Action::Cast(From::Hand(0), 0);
    t.0.aim = Some(it);
    assert!(t.0.legal(1, a));
    t.0.act(1, a);
    t.0.aim = None;
    t.0.settle();
    assert!(t.n(1, "Stormtide Leviathan") <= 1 && t.0.pl[0].hand.is_empty(), "{} Leviathans", t.n(1, "Stormtide Leviathan"));
}
