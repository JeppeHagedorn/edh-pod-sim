//! What the comparison with Forge (tools/forge_check) and the changed scripts (tools/forge_mutate.py) found wrong in the engine.
use super::blocks::B;
use crate::db::*;
use crate::game::*;
use crate::human::{Auto, Human};

// ---- the tests
/// Player 0 is a person who chooses at random.
fn person(t: &mut B, seed: u64) { t.0.human = Some(Box::new(Human { auto: Some((Auto::Picks(Rng(0x9E37_79B9 ^ (seed + 1).wrapping_mul(0x2545F4914F6CDD1D)), vec![]), vec![])), ..Human::new(0, vec![]) })) }

#[test]
fn up_to_two_target_creatures_are_two() {
    let mut both = false;
    for seed in 0..60 {
        let mut t = B::new();
        let v = ["Runeclaw Bear"; 3].map(|n| t.put(0, n));
        person(&mut t, seed);
        t.enters(0, "Basri's Acolyte");
        let n = v.map(|b| t.pt(b).0 - 2);
        assert!(n.iter().all(|&k| k <= 1), "{n:?}");
        both |= n.iter().sum::<i32>() == 2;
    }
    assert!(both);
}
#[test]
fn a_multikicker_with_a_colour() {
    let mut t = B::new();
    t.lands(0, "Plains", 2);
    t.lands(0, "Mountain", 4);
    t.hand("Marshal's Anthem");
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)), "{{1}}{{W}} needs a third white mana");
    t.lands(0, "Plains", 1);
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 2)));
}
#[test]
fn flashback_for_less_with_a_large_commander() {
    let mut t = B::new();
    t.lands(0, "Plains", 3);
    t.put(0, "Runeclaw Bear");
    t.grave(0, "Visions of Glory");
    // {8}{W}{W} less the 6 of Edgar Markov in the command zone
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    t.lands(0, "Plains", 1);
    assert!(t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    assert_eq!(t.tokens(0, "Human"), 1);
}
#[test]
fn a_fight_needs_its_second_creature() {
    for seed in 0..40 {
        let mut t = B::new();
        t.lands(0, "Forest", 3);
        let mine = t.put(0, "Runeclaw Bear");
        let theirs = t.put(1, "Shivan Dragon");
        person(&mut t, seed);
        t.cast("Mage Duel", 0);
        // (3/4 against 5/5)
        assert!(!t.there(mine));
        assert_eq!(t.at(theirs).dmg, 3);
    }
}
#[test]
fn all_the_lands_are_taken() {
    // (nobody leaves one: the card says all of them)
    for seed in 0..20 {
        let mut t = B::new();
        for n in ["Forest", "Runeclaw Bear", "Forest", "Runeclaw Bear"] { t.top(n) }
        t.lands(0, "Forest", 2);
        person(&mut t, seed);
        t.cast("Mulch", 0);
        assert_eq!((t.cards(), t.0.pl[0].gy.len()), (2, 3));
    }
}
#[test]
fn you_may_return_a_creature() {
    let mut kept = 0;
    for seed in 0..40 {
        let mut t = B::new();
        t.lands(0, "Forest", 2);
        let cat = t.put(0, "Temur Sabertooth");
        let bear = t.put(0, "Runeclaw Bear");
        person(&mut t, seed);
        t.act(cat, 0, 0);
        assert_eq!(t.at(cat).kw & INDESTRUCTIBLE != 0, !t.there(bear));
        kept += t.there(bear) as i32;
    }
    assert!((1..40).contains(&kept));
}
