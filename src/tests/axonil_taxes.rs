//! When Ojer Axonil's deck casts what taxes everybody: Manabarbs and Burning Earth after him, Spellshock in the turn before. The pilot, and the hints.
use super::*;
use crate::human::*;
const A: &str = "Ojer Axonil, Deepest Might";
const M: &str = "Snow-Covered Mountain";

fn s(lands: usize, home: bool) -> T {
    let mut t = T::of("axonil");
    t.0.bf.clear();
    for q in &mut t.0.pl { (q.cmd_zone, q.land_drops) = (false, 0); q.hand.clear(); }
    if lands > 0 { t.put(0, M, lands); }
    t.0.pl[0].cmd_zone = home;
    t.0.refresh();
    t
}
fn go(t: &mut T, hints: bool) {
    if hints {
        let mut h = Human::new(0, vec![]);
        h.auto = Some((Auto::Hints, vec![]));
        t.0.human = Some(Box::new(h));
        t.0.snaps = Some(vec![]);
    }
    t.0.main_phase();
    t.0.settle();
}
/// Each once for the pilot, once by the hints.
fn both(f: impl Fn(bool)) { for hints in [false, true] { f(hints) } }

#[test]
fn he_comes_before_the_enchantments() {
    both(|hints| for n in ["Manabarbs", "Burning Earth"] {
        let mut t = s(4, true);
        for p in 1..4 { t.put(p, "Command Tower", 5); }
        t.hand(0, n);
        go(&mut t, hints);
        assert_eq!((t.n(0, A), t.n(0, n)), (1, 0), "{n} {hints}");
    });
}
#[test]
fn he_first_and_then_the_barbs_in_one_turn() {
    both(|hints| {
        let mut t = s(8, true);
        for p in 1..4 { t.put(p, "Forest", 5); }
        t.hand(0, "Manabarbs");
        go(&mut t, hints);
        assert_eq!((t.n(0, A), t.n(0, "Manabarbs"), t.life(0)), (1, 1, 40), "{hints}");
    });
}
#[test]
fn the_barbs_wait_for_the_turn_he_comes() {
    both(|hints| {
        // {2} more for him: next turn, with a land
        let mut t = s(5, true);
        t.0.pl[0].tax = 2;
        t.hand(0, "Manabarbs");
        go(&mut t, hints);
        assert_eq!(t.n(0, "Manabarbs"), 0, "{hints}");
        // in hand again he costs four
        let mut t = s(3, false);
        t.put(0, "Mind Stone", 1);
        t.hand(0, "Manabarbs");
        t.hand(0, A);
        go(&mut t, hints);
        assert_eq!((t.n(0, A), t.n(0, "Manabarbs")), (1, 0), "{hints}");
    });
}
#[test]
fn burning_earth_when_he_costs_too_much_or_it_helps_already() {
    both(|hints| for (tax, theirs, cast) in [(8, 5, 1), (2, 5, 1), (2, 1, 0)] {
        let mut t = s(5, true);
        t.0.pl[0].tax = tax;
        for p in 1..4 { t.put(p, "Command Tower", theirs); }
        t.hand(0, "Burning Earth");
        go(&mut t, hints);
        assert_eq!(t.n(0, "Burning Earth"), cast, "{tax} {theirs} {hints}");
    });
}
#[test]
fn spellshock_the_turn_before_him() {
    both(|hints| {
        let mut t = s(3, true);
        t.hand(0, "Spellshock");
        t.hand(0, "Spear Spewer");
        t.hand(0, M);
        go(&mut t, hints);
        assert_eq!(t.n(0, "Spellshock"), 1, "{hints}");
        // with something more important to do
        let mut t = s(3, true);
        t.hand(0, "Spellshock");
        t.hand(0, "The Irencrag");
        t.hand(0, "Sol Ring");
        go(&mut t, hints);
        assert!(t.n(0, "Sol Ring") == 1, "{hints}");
        // and not in the turn in which he can come
        let mut t = s(4, true);
        t.hand(0, "Spellshock");
        go(&mut t, hints);
        assert_eq!((t.n(0, A), t.n(0, "Spellshock")), (1, 0), "{hints}");
    });
}
#[test]
fn with_him_there_they_are_cast() {
    both(|hints| for (n, lands) in [("Manabarbs", 4), ("Burning Earth", 4), ("Spellshock", 3)] {
        let mut t = s(lands, false);
        t.put(0, A, 1);
        for p in 1..4 { t.put(p, "Command Tower", 5); }
        t.hand(0, n);
        t.hand(0, "Lobber Crew");
        t.hand(0, "Hazoret's Monument");
        go(&mut t, hints);
        assert_eq!(t.n(0, n), 1, "{n} {hints}");
        // nobody has a nonbasic land: something else then
        let mut t = s(4, false);
        t.put(0, A, 1);
        for p in 1..4 { t.put(p, "Forest", 5); }
        t.hand(0, "Burning Earth");
        t.hand(0, "Tectonic Giant");
        go(&mut t, hints);
        assert_eq!((t.n(0, "Burning Earth"), t.n(0, "Tectonic Giant")), (0, 1), "{hints}");
    });
}
