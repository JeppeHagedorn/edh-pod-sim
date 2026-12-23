//! What the decks do to each other: rules of one new deck met by the cards of another.
use super::*;

const LOKI: &str = "Loki, God of Lies";
fn loki(lands: usize) -> T {
    let mut t = T::of("loki");
    t.put(0, "Mountain", lands);
    t.put(0, LOKI, 1);
    t
}
fn ctrl(t: &T, id: u32) -> u8 { t.0.bf[t.0.idx(id).unwrap()].ctrl }

#[test]
fn hexproof_from_abilities_does_not_stop_a_spell_that_takes() {
    let mut t = loki(1);
    let drake = t.put(1, "Volatile Stormdrake", 1);
    t.0.pl[0].library = vec![t.c("Mountain"); 9];
    t.hand(0, "Expedite");
    let a = Action::At(From::Hand(0), 0, drake);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!(ctrl(&t, drake), 0);
}
#[test]
fn a_gift_that_is_bound_cannot_be_thrown() {
    let mut t = loki(1);
    let big = t.put(1, "Rotting Regisaur", 1);
    let i = t.0.idx(big).unwrap();
    (t.0.bf[i].bound, t.0.bf[i].ctrl) = (true, 0);
    t.0.refresh();
    t.hand(0, "Thud");
    assert!(t.0.actions(0, false).iter().all(|a| a.cast().is_none_or(|(_, x)| x as u32 != big)));
}
#[test]
fn every_wheel_is_a_discard_for_the_monument() {
    for wheel in ["Reforge the Soul", "Windfall", "Raphael's Technique"] {
        let mut t = T::of("magar");
        t.0.pl.iter_mut().for_each(|q| q.library = vec![]);
        for p in 0..4 { t.0.pl[p].library = vec![t.c("Mountain"); 30] }
        t.put(0, "Monument to Endurance", 1);
        for l in ["Mountain", "Island"] { t.put(0, l, 6); }
        t.hand(0, wheel);
        for _ in 0..3 { t.hand(0, "Mountain") }
        t.0.act(0, Action::Cast(From::Hand(0), 0));
        // three discards, three rewards: a card, a Treasure, 3 life
        assert!(t.life(1) == 37 && t.n(0, "Treasure") == 1, "{wheel}: {} {}", t.life(1), t.n(0, "Treasure"));
    }
}
#[test]
fn infect_and_more_damage_together() {
    // (Artist's Talent at level 3: two more damage by a source with infect are two more poison counters)
    let mut t = loki(1);
    let id = t.put(0, "Phyrexian Vatmother", 1);
    let class = t.put(0, "Artist's Talent", 1);
    let i = t.0.idx(class).unwrap();
    t.0.bf[i].charge = 9;
    let v = t.0.view(t.0.idx(id).unwrap());
    t.0.dmg_player(1, 3, &v, false);
    assert_eq!((t.life(1), t.0.pl[1].poison), (40, 5));
}
/// The three new decks at one table, and each with two of the older ones.
#[test]
fn the_new_decks_together_are_sound() {
    conserved(["loki", "magar", "irenicus", "wort"], 300..308);
    conserved(["irenicus", "brago", "magar", "loki"], 310..316);
    conserved(["loki", "hapatra", "shigeki", "magar"], 320..326);
}
