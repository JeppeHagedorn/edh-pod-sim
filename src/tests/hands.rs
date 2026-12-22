//! Opening hands.
use super::*;

fn start(mull: Mull, seed: u64) -> Game {
    let mut g = Game::new(db(), set(), &[0, 1, 2, 3], seed);
    for q in &mut g.pl { q.mull = mull }
    g.log = Some(vec![]);
    g.mulligans();
    g
}
fn taken(g: &Game, p: usize) -> usize {
    let me = format!("{} mulligans ", g.name(p as u8));
    g.log.as_ref().unwrap().iter().find_map(|l| l.strip_prefix(&me)?.chars().next()?.to_digit(10)).unwrap_or(0) as usize
}
#[test]
fn the_first_mulligan_is_free_and_no_card_is_lost() {
    let mut most = 0;
    for seed in 0..200 {
        for mull in [Mull::Table, Mull::Count] {
            let g = start(mull, seed);
            for p in 0..4 {
                let k = taken(&g, p);
                most = most.max(k);
                assert_eq!(g.pl[p].hand.len(), 7 - k.saturating_sub(1));
                let mut all = [g.pl[p].hand.clone(), g.pl[p].library.clone()].concat();
                let mut deck = db().decks[g.pl[p].deck as usize].cards.clone();
                all.sort();
                deck.sort();
                assert_eq!(all, deck);
            }
        }
    }
    assert_eq!(most, 3);
}
#[test]
fn a_kept_hand_is_worth_the_next_mulligan() {
    for seed in 0..200 {
        let g = start(Mull::Table, seed);
        for p in 0..4 {
            let (k, h) = (taken(&g, p), &g.pl[p].hand);
            let t = db().decks[g.pl[p].deck as usize].hands.as_ref().unwrap();
            assert!(k == 3 || t.of(h.len(), g.hand_kind(h)) >= t.next[k]);
            assert!(!(k < 2 && [0, 7].contains(&g.hand_kind(h).0)), "kept {:?}", g.hand_kind(h));
        }
    }
}
#[test]
fn one_players_mulligan_leaves_the_other_hands_alone() {
    assert!((0..200).any(|s| { let (a, b) = (start(Mull::Table, s), start(Mull::Count, s)); taken(&a, 0) != taken(&b, 0) && (1..4).any(|p| a.pl[p].hand == b.pl[p].hand) }));
}
#[test]
fn a_forced_hand_has_the_size_asked_for() {
    for n in 5..=7 { assert!(start(Mull::Force(n), 3).pl.iter().all(|q| q.hand.len() == n as usize)) }
}
