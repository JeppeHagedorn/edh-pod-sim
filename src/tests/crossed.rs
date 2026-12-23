//! Alena's and Kastral's rules met by the cards of the other new decks.
use super::*;

const PARTY: &str = "Boarding Party"; // {5}{R}, cascade
const GILANRA: &str = "Gilanra, Caller of Wirewood"; // {2}{G}

/// Boarding Party with these cards on top of the library; `n` Mountains.
fn party(top_first: &[&str], n: usize, more: impl Fn(&mut T)) -> T {
    let mut t = T::of("alena");
    t.put(0, "Mountain", n);
    t.0.pl[0].library = top_first.iter().rev().map(|n| t.c(n)).collect();
    t.hand(0, PARTY);
    more(&mut t);
    t.cast(0);
    assert_eq!(t.n(0, PARTY), 1);
    t
}
fn count(t: &T, z: &[CardId], name: &str) -> usize { z.iter().filter(|&&c| c == t.c(name)).count() }

#[test]
fn a_cascade_pays_additional_costs() {
    // (a library that lasts: with three cards left the pilot rather doesn't draw)
    let cards = [&["Forest", "Thrill of Possibility"][..], &["Swamp"; 20]].concat();
    let t = party(&cards, 6, |t| t.hand(0, "Mountain"));
    assert_eq!((count(&t, &t.0.pl[0].gy, "Mountain"), count(&t, &t.0.pl[0].gy, "Thrill of Possibility"), t.0.pl[0].hand.len()), (1, 1, 2));
    // nothing to discard: it can't be cast and goes to the bottom
    let t = party(&cards, 6, |_| ());
    assert_eq!((t.0.pl[0].gy.len(), t.0.pl[0].hand.len(), count(&t, &t.0.pl[0].library, "Thrill of Possibility")), (0, 0, 1));
}
#[test]
fn a_cascade_from_exile_costs_two_more_with_the_interrupter() {
    let more = |t: &mut T| { t.put(1, "Aven Interrupter", 1); };
    let t = party(&["Thunderbreak Regent", "Swamp"], 7, more);
    assert_eq!((t.n(0, "Thunderbreak Regent"), t.0.pl[0].library.len()), (0, 2));
    let t = party(&["Thunderbreak Regent", "Swamp"], 8, more);
    assert_eq!((t.n(0, "Thunderbreak Regent"), t.untapped(0)), (1, 2));
}
#[test]
fn a_queller_takes_what_the_cascade_found() {
    let t = party(&["Thunderbreak Regent", "Swamp"], 6, |t| { t.put(1, "Plains", 2); t.put(1, "Island", 2); t.hand(1, "Spell Queller"); });
    let q = t.0.bf.iter().find(|m| m.card == t.c("Spell Queller")).expect("no Queller");
    assert_eq!(q.quelled, [(t.c("Thunderbreak Regent"), 0)]);
    assert_eq!((t.n(0, "Thunderbreak Regent"), t.0.pl[0].gy.len() + t.0.pl[0].gone.len(), t.0.pl[0].library.len()), (0, 0, 1));
}
#[test]
fn a_golem_stops_creatures_from_a_cascade() {
    // (Grid Monitor given away by Jon: its controller can't cast creature spells)
    let Some(golem) = db().cards.iter().find(|c| c.r.no_creatures) else { panic!("no card forbids creature spells") };
    let mut t = T::of("alena");
    let c = t.put(0, &golem.name, 1);
    assert!(t.0.idx(c).is_some());
    t.put(0, "Mountain", 6);
    t.hand(0, PARTY);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
}
#[test]
fn the_second_commander_goes_home_whoever_took_her() {
    // stolen by Loki and sacrificed
    let mut t = T::of("loki");
    let decks = ["loki", "alena", "lathliss", "lathliss"].map(|s| db().decks.iter().position(|d| d.slug == s).unwrap());
    let mut g = Game::new(db(), set(), &decks, 7);
    (g.turn, g.pl[0].land_drops) = (1, 1);
    t.0 = g;
    t.put(0, "Mountain", 1);
    t.put(0, "Loki, God of Lies", 1);
    let her = t.put(1, GILANRA, 1);
    t.0.pl[1].partner_zone = false;
    t.0.pl[0].library = vec![t.c("Mountain"); 9];
    t.hand(0, "Expedite");
    t.0.act(0, Action::At(From::Hand(0), 0, her));
    let i = t.0.idx(her).unwrap();
    assert_eq!((t.0.bf[i].ctrl, t.0.bf[i].owner), (0, 1));
    t.0.leave(i, How::Sacrifice);
    t.0.settle();
    assert!(t.0.pl[1].partner_zone && t.0.pl[1].cmd_zone && !t.0.pl[0].partner_zone);
    // exiled by Suspend: with three mana value she rather goes home than back for free
    let her = t.put(1, GILANRA, 1);
    t.0.pl[1].partner_zone = false;
    t.0.pl[0].hand.clear();
    for m in &mut t.0.bf { m.tapped = false }
    t.put(0, "Island", 1);
    t.hand(0, "Suspend");
    let a = t.0.actions(0, false).into_iter().find(|a| matches!(a, Action::At(_, _, x) if *x == her)).unwrap_or(Action::Cast(From::Hand(0), 0));
    t.0.act(0, a);
    assert!(t.0.idx(her).is_none() && t.0.pl[1].partner_zone && t.0.pl[1].suspended.is_empty());
}
#[test]
fn a_seal_makes_both_commanders_cheaper_and_prices_add_up() {
    let mut t = T::of("alena");
    let s = t.put(0, "Seal of the Guildpact", 1);
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].seal = 8 | 16;
    let g = t.c(GILANRA);
    assert_eq!(t.0.spell_cost(0, g, From::Partner, 0).mv(), 2);
}
/// Tables of new decks only.
#[test]
fn six_new_decks_are_sound() {
    conserved(["alena", "kastral", "xyris", "loki"], 700..706);
    conserved(["kastral", "irenicus", "magar", "alena"], 710..716);
    conserved(["xyris", "alena", "irenicus", "kastral"], 720..726);
    conserved(["magar", "loki", "kastral", "xyris"], 730..736);
}
#[test]
fn the_interrupters_price_comes_before_the_entwine() {
    // a copy of Savage Beating with {1}{R} to spare: with an Interrupter opposite that mana is gone
    let run = |lands: usize, tax: bool| {
        let mut t = T::of("magar");
        t.put(0, "Mountain", lands);
        if tax { t.put(1, "Aven Interrupter", 1); }
        let id = t.put(0, "Scourge of Valkas", 1);
        t.0.phase = Phase::Combat;
        let c = t.c("Savage Beating");
        t.0.cast_free(0, c, 0, After::Nowhere, false, false);
        (t.0.extra_combat, t.0.bf[t.0.idx(id).unwrap()].tkw & DOUBLE != 0, t.untapped(0) - 1)
    };
    assert_eq!(run(2, false), (1, true, 0));
    assert_eq!(run(1, true), (0, false, 1));
    assert_eq!(run(2, true), (1, false, 0));
    assert_eq!(run(4, true), (1, true, 0));
}
