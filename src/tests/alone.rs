//! Does each card switch on what it needs? The test deck of a round has all its cards, so nobody misses a flag there. Here every test can be run once more with nothing switched on but what the
//! cards that came up in it ask for themselves: `ALONE=note cargo test --profile quick`, then `ALONE=play cargo test --profile quick` (the names lie in target/alone/, one file a test).
//! `tools/alone.py` does both and says for each test that then fails which flag would mend it.
//! And `every_card_by_itself` plays the scenes of `podsim alone` (src/alone.rs).
use super::*;
use crate::db::Any;
use std::collections::{BTreeSet, HashSet};

fn mode() -> &'static str { static M: OnceLock<String> = OnceLock::new(); M.get_or_init(|| std::env::var("ALONE").unwrap_or_default()) }
fn file() -> Option<std::path::PathBuf> { std::thread::current().name().map(|n| std::path::Path::new("target/alone").join(n.replace("::", "."))) }
fn ours() -> &'static HashSet<String> {
    static O: OnceLock<HashSet<String>> = OnceLock::new();
    O.get_or_init(|| crate::db::maps_of(".").unwrap().iter().flat_map(|(_, t)| serde_json::from_str::<serde_json::Value>(t).unwrap()["tokens"].as_object().cloned().unwrap_or_default().into_iter().map(|x| x.0)).collect())
}
thread_local! { static SEEN: std::cell::RefCell<BTreeSet<(usize, CardId)>> = const { std::cell::RefCell::new(BTreeSet::new()) }; }

/// (from `Game::settle`) What lies on the table, in hands and graveyards.
pub fn note(g: &Game) {
    if mode() != "note" || g.depth > 0 { return }
    SEEN.with_borrow_mut(|s| {
        let had = s.len();
        s.extend(g.bf.iter().flat_map(|m| [m.card, m.real()]).chain(g.stack.iter().map(|x| x.card)).chain(g.pl.iter().flat_map(|q| q.hand.iter().chain(&q.gy).copied().chain(q.exile.iter().map(|e| e.card)))).chain(g.pl.iter().enumerate().filter(|(_, q)| q.cmd_zone).map(|(p, _)| g.db.decks[g.pl[p].deck as usize].commander)).filter(|&c| (c as usize) < g.db.cards.len()).map(|c| (g.db as *const Db as usize, c)));
        if s.len() == had { return }
        let Some(f) = file() else { return };
        std::fs::create_dir_all("target/alone").unwrap();
        let mut old: BTreeSet<String> = std::fs::read_to_string(&f).unwrap_or_default().lines().map(String::from).collect();
        old.extend(s.iter().filter(|x| x.0 == g.db as *const Db as usize).map(|x| g.db.cards[x.1 as usize].name.clone()));
        std::fs::write(f, old.into_iter().collect::<Vec<_>>().join("\n")).unwrap();
    });
}
/// (from `Game::new`)
pub fn narrow(db: &Db, any: Any) -> Any {
    if mode() != "play" { return any }
    let Some(names) = file().and_then(|f| std::fs::read_to_string(f).ok()) else { return any };
    // (ALONE_AND=flag: what if this one were on?)
    let and = std::env::var("ALONE_AND").ok().and_then(Any::by_name).map_or(db.floor, |x| db.floor | x.1);
    names.lines().filter_map(|n| db.index.get(n)).fold(and, |a, &c| a | db.alone(c, &|t| !ours().contains(t)))
}
/// All cards made by hand, and some converted ones, each alone in the scenes of src/trial.rs. What makes a difference without being missing stands here with the reason.
#[test]
fn every_card_by_itself() {
    if mode() != "" { return }
    // the pilot's own lists of targets and its care about small libraries, not a rule of a card
    const HABITS: [&str; 2] = ["bloom", "short"];
    let (n, v) = crate::alone::gaps(None, &crate::alone::some(100, 7).unwrap(), 1).unwrap();
    let bad: Vec<String> = v.iter().filter(|g| !g.flags.iter().all(|f| HABITS.contains(f))).map(|g| format!("{} ({}) needs {}", g.card, g.scene, g.flags.join(" or "))).collect();
    assert!(n > 2500 && bad.is_empty(), "{n} cards: {bad:#?}");
}
