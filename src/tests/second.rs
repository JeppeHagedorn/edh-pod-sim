//! The second opinion (src/second.rs): it changes no game unless it is followed, and only what it is asked about.
use super::*;
use crate::human::Human;
use crate::second::*;

fn seat(kinds: u16, follow: bool) -> Second { Second { seat: 0, kinds, follow, top: 4, rollouts: 3, rounds: 1, check: 2, check_rounds: 1 } }
const EVERY: u16 = (1 << KINDS.len()) - 1;

/// The first four rounds: the log, and what was noted.
fn play(decks: [&str; 4], seed: u64, second: Option<Second>) -> (Vec<String>, Notes) {
    let decks = decks.map(|s| db().decks.iter().position(|d| d.slug == s).unwrap());
    let mut g = Game::new(db(), set(), &decks, seed);
    (g.log, g.second) = (Some(vec![]), second);
    g.mulligans();
    take_notes();
    while !g.over && g.turn < 20 { g.begin_turn(); g.finish_turn(); }
    (g.log.unwrap(), take_notes())
}

#[test]
fn a_second_opinion_changes_no_game() {
    let mut n = 0;
    for (k, pod) in [["hermes", "gisa", "giada", "sai"], ["loki", "gisa", "giada", "sai"], ["magar", "gisa", "giada", "sai"]].into_iter().enumerate() {
        let (plain, _) = play(pod, k as u64, None);
        let (watched, notes) = play(pod, k as u64, Some(seat(EVERY, false)));
        assert!(plain == watched, "{pod:?}");
        assert!(notes.diffs.iter().all(|d| !d.followed));
        n += notes.diffs.len();
        // the same questions get the same answers
        let again = play(pod, k as u64, Some(seat(EVERY, false))).1;
        assert_eq!(format!("{:?}", notes.diffs), format!("{:?}", again.diffs));
    }
    assert!(n > 10, "{n}");
}

#[test]
fn it_is_followed_only_where_it_is_asked() {
    let pod = ["magar", "gisa", "giada", "sai"];
    let (plain, _) = play(pod, 5, None);
    assert!(play(pod, 5, Some(seat(0, true))).0 == plain);
    let mut seen = 0;
    for seed in 5..8 {
        let notes = play(pod, seed, Some(seat(bit(Kind::Attack) | bit(Kind::Hold), true))).1;
        assert!(notes.diffs.iter().all(|d| matches!(d.kind, Kind::Attack | Kind::Hold)));
        seen += notes.diffs.iter().filter(|d| d.followed).count();
    }
    assert!(seen > 0);
}

#[test]
fn some_decks_play_the_last_opponent_by_playouts() {
    let game = |seed: u64| {
        let decks = ["loki", "gisa", "giada", "sai"].map(|s| db().decks.iter().position(|d| d.slug == s).unwrap());
        let mut g = Game::new(db(), set(), &decks, seed);
        g.log = Some(vec![]);
        g.mulligans();
        while g.turn < 24 && !g.over { g.begin_turn(); g.finish_turn(); }
        g
    };
    let (mut asked, mut seed) = (0, 0);
    while asked < 3 {
        let mut g = game(seed);
        seed += 1;
        if !(0..4).all(|p| g.pl[p].alive) { continue }
        assert!(g.duel(0).is_none(), "three opponents");
        (g.pl[2].alive, g.pl[3].alive) = (false, false);
        assert!(g.duel(0).is_some() && g.duel(1).is_none(), "Loki's deck says so, Gisa's doesn't");
        assert!(g.probe().duel(0).is_none() && g.determinized(0, 1).duel(0).is_none(), "not in trials and playouts");
        // the same position gives the same turns, the game's own random numbers aren't used, and nothing is noted down
        take_notes();
        let on = |g: &Game| {
            let r = g.ranked(0, g.actions(0, false));
            let a = g.second_main(0, &r, Action::Pass);
            assert!(a == Action::Pass || r.iter().any(|x| x.1 == a));
            a
        };
        (g.active, g.phase) = (0, Phase::Main1);
        let before = g.rng.0;
        assert!(on(&g) == on(&g) && g.rng.0 == before);
        assert_eq!((take_notes().diffs.len(), g.second.is_none()), (0, true));
        // a person with this deck decides for himself, and the hint is what the pilot would do
        let acts = || g.actions(0, false);
        let pilots = g.main_hint(0, acts());
        let mut h = g.clone();
        h.human = Some(Box::new(Human::new(0, vec![])));
        assert!(h.duel(0).is_none() && h.main_hint(0, acts()) == pilots);
        // (the pilot of a deck without `duel` sees no further than the play itself)
        h.pl[2].alive = true;
        assert!(h.duel_hint(0).is_none());
        asked += 1;
    }
}
