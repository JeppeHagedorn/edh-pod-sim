//! Tests of src/lasting.rs , on cards as the converter writes them: `B` of blocks.rs sets up the table.
use super::blocks::B;
use crate::db::*;
use crate::game::*;

// ---- the tests
/// A trigger that a creature has until end of turn: it dies and comes back with a counter, once, and not a turn later.
#[test]
fn comes_back_once() {
    for turns in [0, 1] {
        let mut t = B::new();
        t.lands(0, "Swamp", 1);
        let b = t.put(0, "Grizzly Bears");
        t.cast("Undying Malice", 0);
        if turns == 1 { t.0.end_turn() }
        t.kill(b);
        assert_eq!((t.n(0, "Grizzly Bears"), t.0.pl[0].gy.len()), (1 - turns, 1 + turns));
        if turns == 0 { let m = t.0.bf.last().unwrap(); assert_eq!((m.tapped, m.counters, m.id != b), (true, 1, true)); let id = m.id; t.kill(id); assert_eq!(t.n(0, "Grizzly Bears"), 0) }
    }
}
/// A rule for this turn: every creature spell, not those of others, and it is over with the turn; two of them count twice.
#[test]
fn for_this_turn() {
    let mut t = B::new();
    t.lands(0, "Forest", 8);
    t.cast("Glimpse of Nature", 0);
    t.cast("Glimpse of Nature", 0);
    let k = t.cards();
    t.cast("Grizzly Bears", 0);
    assert_eq!(t.cards() - k, 2);
    t.0.end_turn();
    t.0.active = 0;
    t.lands(0, "Forest", 2);
    let k = t.cards();
    t.cast("Grizzly Bears", 0);
    assert_eq!(t.cards(), k);
}
/// No damage by the creatures of opponents this turn, in a fight or otherwise; one's own deal it as ever.
#[test]
fn no_damage_this_turn() {
    let mut t = B::new();
    t.lands(0, "Forest", 3);
    t.cast("Thwart the Enemy", 0);
    let (own, foe) = (t.put(0, "Craw Wurm"), t.put(1, "Craw Wurm"));
    let life: Vec<i32> = t.0.pl.iter().map(|q| q.life).collect();
    for (s, q) in [(foe, 0), (own, 1)] { let v = t.0.view(t.0.idx(s).unwrap()); t.0.dmg_player(q, 6, &v, false) }
    assert_eq!((life[0] - t.0.pl[0].life, life[1] - t.0.pl[1].life), (0, 6));
    t.0.end_turn();
    let v = t.0.view(t.0.idx(foe).unwrap());
    t.0.dmg_player(0, 6, &v, false);
    assert_eq!(life[0] - t.0.pl[0].life, 6);
}
/// Damage by several creatures at once in a turn with such a rule: once. And an emblem that never ends.
#[test]
fn once_for_all_of_them() {
    let mut t = B::new();
    t.lands(0, "Plains", 1);
    t.lands(0, "Mountain", 1);
    let (a, b) = (t.put(0, "Grizzly Bears"), t.put(0, "Grizzly Bears"));
    t.cast("Forth Eorlingas!", 0);
    assert_eq!(t.0.monarch, None);
    t.hit(&[(a, 1), (b, 2)]);
    assert_eq!(t.0.monarch, Some(0));
    let mut t = B::new();
    let k = t.put(0, "Huatli, Radiant Champion");
    let i = t.0.idx(k).unwrap();
    t.0.bf[i].charge = 9;
    t.act(k, 2, 0);
    let n = t.cards();
    t.enters(0, "Grizzly Bears");
    t.enters(1, "Grizzly Bears");
    assert_eq!(t.cards() - n, 1);
}
/// Warp, and what begins the game on the battlefield; the Ring tempts.
#[test]
fn words() {
    let mut t = B::new();
    t.lands(0, "Mountain", 3);
    t.cast("Bygone Colossus", 1);
    assert_eq!(t.n(0, "Bygone Colossus"), 1);
    t.0.end_turn();
    assert_eq!((t.n(0, "Bygone Colossus"), t.0.pl[0].exile.len()), (0, 1));
    let mut t = B::new();
    t.lands(0, "Island", 1);
    let b = t.put(0, "Grizzly Bears");
    t.cast("Birthday Escape", 0);
    assert!(t.at(b).ring.is_some());
}
/// Prepared: its spell once, as a copy that is cast (what triggers for that does); again only when it has become prepared again.
#[test]
fn prepared() {
    let mut t = B::new();
    let k = t.enters(0, "Studious First-Year");
    t.put(0, "Guttersnipe");
    t.lands(0, "Forest", 4);
    let (n, life) = (t.0.bf.len(), t.0.pl[1].life);
    t.act(k, 0, 0);
    assert_eq!((t.0.bf.len() - n, life - t.0.pl[1].life, t.0.pl[0].gy.len()), (1, 2, 0));
    assert!(!t.0.legal(0, Action::Ability(k, 0, 0)));
}
/// Buyback: back in hand if it was paid for, else in the graveyard. A life total that becomes a number.
#[test]
fn bought_back() {
    for x in [0, 1] {
        let mut t = B::new();
        t.lands(0, "Island", 6);
        let b = t.put(1, "Craw Wurm");
        t.cast("Capsize", x);
        assert_eq!((t.there(b), t.cards(), t.0.pl[0].gy.len()), (false, x as usize, 1 - x as usize));
    }
    let mut t = B::new();
    t.lands(0, "Swamp", 7);
    (t.0.pl[2].life, t.0.pl[0].life) = (3, 9);
    t.cast("Repay in Kind", 0);
    assert_eq!(t.0.pl.iter().map(|q| q.life).collect::<Vec<_>>(), [3, 3, 3, 3]);
}
/// Token copies that are something besides: an artifact with haste that is sacrificed; a legend that died, as a 2/2 black Zombie that isn't legendary.
#[test]
fn copies_that_differ() {
    let mut t = B::new();
    t.lands(0, "Mountain", 2);
    t.put(0, "Craw Wurm");
    t.cast("Molten Duplication", 0);
    let m = t.0.bf.last().unwrap();
    assert_eq!((m.card, m.types & ARTIFACT != 0, m.p, m.kw & HASTE != 0, t.0.bf.len()), (t.c("Craw Wurm"), true, 6, true, 4));
    t.0.end_turn();
    assert_eq!(t.0.bf.len(), 3);
    let mut t = B::new();
    t.put(0, "Ratadrabik of Urborg");
    let e = t.put(0, "Endrek Sahr, Master Breeder");
    t.kill(e);
    let m = t.0.bf.last().unwrap();
    let v = t.0.view(t.0.bf.len() - 1);
    assert_eq!((m.card, m.p, m.t, m.common, v.colors >> 2 & 1, t.tokens(0, "Zombie")), (t.c("Endrek Sahr, Master Breeder"), 2, 2, true, 1, 0));
}
/// A God is a creature only with enough devotion, to two colours together; protection from a colour until the end of the turn.
#[test]
fn gods_and_protection() {
    let mut t = B::new();
    let x = t.put(0, "Xenagos, God of Revels");
    assert_eq!(t.at(x).types & CREATURE, 0);
    t.lands(0, "Glorious Anthem", 3);
    assert_eq!(t.at(x).types & CREATURE, 0);
    t.lands(0, "Fervor", 5);
    assert_ne!(t.at(x).types & CREATURE, 0);
    let mut t = B::new();
    let b = t.put(0, "Grizzly Bears");
    t.lands(0, "Plains", 1);
    t.put(1, "Lathliss, Dragon Queen");
    t.cast("Gods Willing", 0);
    assert_eq!(t.at(b).tprot, 1 << 3);
}
/// Flashback for a card in the graveyard: once, for its mana cost, and then it is exiled.
#[test]
fn flashback_for_a_turn() {
    let mut t = B::new();
    t.lands(0, "Mountain", 1);
    t.grave(0, "Shock");
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    t.enters(0, "Snapcaster Mage");
    let a = Action::Cast(From::Gy(0), 0);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!((t.0.pl[0].gy.len(), t.0.pl[0].gone.len()), (0, 1));
}
