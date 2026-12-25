//! Cards that several of the later decks share (data/cards/common.json).
use super::*;

#[test]
fn black_suns_zenith_shrinks_everything_and_is_shuffled_back() {
    let mut t = T::of("sidisi");
    t.put(0, "Swamp", 4);
    let a = t.put(1, "Dragonlord's Servant", 1); // 1/3
    let b = t.put(1, "Thunderbreak Regent", 1); // 4/4
    t.hand(0, "Black Sun's Zenith");
    let n = t.0.pl[0].library.len();
    t.cast(2);
    assert!(t.0.idx(a).is_some() && t.pt(b) == (2, 2));
    assert!(t.0.pl[0].library.len() == n + 1 && t.0.pl[0].gy.is_empty());
}
#[test]
fn chord_of_calling_finds_up_to_x_and_convokes() {
    let mut t = T::of("hapatra");
    t.put(0, "Forest", 3);
    t.put(0, "Ilysian Caryatid", 2);
    t.hand(0, "Chord of Calling");
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 2)) && !t.0.legal(0, Action::Cast(From::Hand(0), 3)));
    let n = t.0.bf.len();
    t.cast(2);
    assert_eq!(t.0.bf.len(), n + 1);
    assert!(t.0.def(t.0.bf.last().unwrap().card).mv <= 2);
}
#[test]
fn depletion_lands_give_out() {
    let mut t = T::of("lightpaws");
    let f = t.put(0, "Remote Farm", 1);
    assert_eq!(t.0.mana_available(0), 2);
    for left in [1, 0] {
        t.hand(0, "Giada, Font of Hope");
        t.cast(0);
        if left == 1 { let i = t.0.idx(f).unwrap(); assert_eq!(t.0.bf[i].charge, 1); t.0.bf[i].tapped = false; }
    }
    assert!(t.0.idx(f).is_none());
}
#[test]
fn springleaf_drum_taps_a_creature() {
    let mut t = T::of("lightpaws");
    t.put(0, "Springleaf Drum", 1);
    assert_eq!(t.0.mana_available(0), 0);
    let c = t.put(0, "Giada, Font of Hope", 1);
    let i = t.0.idx(c).unwrap();
    t.0.bf[i].sick = true;
    assert_eq!(t.0.mana_available(0), 1);
    t.hand(0, "Swords to Plowshares");
    t.put(1, "Thunderbreak Regent", 1);
    t.cast(0);
    assert!(t.0.bf[t.0.idx(c).unwrap()].tapped);
}
#[test]
fn deadly_dispute_costs_an_artifact_or_a_creature() {
    let mut t = T::of("wort");
    t.put(0, "Swamp", 2);
    t.hand(0, "Deadly Dispute");
    assert!(t.0.actions(0, false).iter().all(|a| !matches!(a, Action::Cast(..))));
    let s = t.put(0, "Sol Ring", 1);
    let a = t.0.actions(0, false).into_iter().find(|a| matches!(a, Action::Cast(..))).unwrap();
    t.0.act(0, a);
    assert!(t.0.idx(s).is_none() && t.0.pl[0].hand.len() == 2 && t.n(0, "Treasure") == 1);
}
#[test]
fn malfunction_and_lands() {
    let mut t = T::of("alexios");
    t.put(0, "Mountain", 2);
    let s = t.put(1, "Sol Ring", 1);
    t.hand(0, "Untimely Malfunction");
    t.cast(0);
    assert!(t.0.idx(s).is_none());
    // tapped or not
    let mut t = T::of("wort");
    let mut enters = |n: &str| { let c = t.c(n); let id = t.0.enter(c, 0, 0, 0, false, false, None); let i = t.0.idx(id).unwrap(); !t.0.bf[i].tapped };
    assert!(enters("Blackcleave Cliffs"));
    assert!(!enters("Raucous Theater"));
    assert!(enters("Blackcleave Cliffs"));
    assert!(!enters("Blackcleave Cliffs"));
    assert!(!enters("Turbulent Crater"));
}
#[test]
fn a_treasure_is_not_sacrificed_twice() {
    // Deadly Dispute costs {1}{B} and an artifact: a Swamp and one Treasure are not enough, two are
    let mut t = T::of("wort");
    t.put(0, "Swamp", 1);
    t.put(0, "Treasure", 1);
    t.hand(0, "Deadly Dispute");
    assert!(t.0.actions(0, false).iter().all(|a| !matches!(a, Action::Cast(..))));
    t.put(0, "Treasure", 1);
    let a = t.0.actions(0, false).into_iter().find(|a| matches!(a, Action::Cast(..))).unwrap();
    t.0.act(0, a);
    assert_eq!((t.n(0, "Treasure"), t.0.pl[0].hand.len()), (1, 2));
}

/// Who took whom out, and in which turn of theirs: for tools/brackets.py.
#[test]
fn the_statistics_say_who_took_whom_out() {
    let mut t = T::of("alena");
    t.0.stats.turns = [4, 3, 3, 3];
    t.0.stats.hit = [255; 4];
    // damage counts for whoever dealt it, also in somebody else's turn
    t.0.active = 1;
    t.0.pl[2].life = 3;
    let g = t.c("Gigantosaurus");
    let src = t.0.card_view(g, 0);
    t.0.dmg_player(2, 3, &src, false);
    t.0.state_based();
    assert_eq!(t.0.stats.outs[2], (0, 4));
    // without damage: whose turn it is; in the loser's own turn nobody
    t.0.pl[3].life = 0;
    t.0.state_based();
    assert_eq!(t.0.stats.outs[3], (1, 3));
    t.0.pl[1].life = 0;
    t.0.state_based();
    assert_eq!(t.0.stats.outs[1], (255, 3));
    assert_eq!(t.0.stats.outs[0], (0, 0));
}

#[test]
fn a_crowd_is_no_draw() {
    // nobody can do anything but draw: a dozen rounds with more than 150 permanents, and the last one with cards wins
    let mut t = T::new();
    let c = t.c("Mountain");
    for p in 0..4 {
        t.put(p, "Mountain", 40);
        t.0.pl[p as usize].library = vec![c; if p == 2 { 13 } else { 11 }];
        t.0.pl[p as usize].hand.clear();
        t.0.pl[p as usize].cmd_zone = false;
    }
    t.0.play();
    assert!(t.0.over && t.0.pl[2].alive, "stopped on turn {}", t.0.turn);
}
