//! Decks from elsewhere that bring their cards along ("with"; web/deck.js makes them).
use super::*;

/// 60 Swamps, Sol Ring (ours) and four cards that data/ doesn't have.
const DECK: &str = r#"{"commander": "Tester of Decks", "identity": "BG", "tribe": "Rat", "cards": {"Swamp": 60, "Sol Ring": 1, "Test Rats": 1, "Test Riddle": 1, "Test Ruin": 1, "Test Token Maker": 1},
 "with": {"oracle": {
   "Tester of Decks": {"cost": "{1}{B}", "type": "Legendary Creature — Rat", "power": "2", "toughness": "2", "text": "Menace"},
   "Sol Ring": {"cost": "{9}", "type": "Artifact", "text": "not ours"},
   "Test Rats": {"cost": "{B}", "type": "Creature — Rat", "power": "1", "toughness": "1", "text": ""},
   "Test Riddle": {"cost": "{B}", "type": "Sorcery", "text": "?"},
   "Test Ruin": {"cost": "", "type": "Land", "text": ""},
   "Test Token Maker": {"cost": "{B}", "type": "Sorcery", "text": "?"}},
  "tokens": {"Test Token 3/3": {"type": "Token Creature — Rat", "pt": [3, 3]}},
  "cards": {
   "Sol Ring": {"mana": [{"n": 9, "c": "C"}]},
   "Tester of Decks": {"trig": [{"on": "enter_self", "do": [{"do": "token", "name": "Test Token 3/3"}]}]},
   "Test Riddle": {"spell": [{"do": "no such thing"}]},
   "Test Ruin": {"blank": true, "note": "its mana has a rule", "mana": [{"n": 1, "c": "G"}]},
   "Test Token Maker": {"spell": [{"do": "token", "name": "No Such Token"}]}}}}"#;
fn read(p: &str) -> String { std::fs::read_to_string(p).unwrap() }
fn load() -> Db { Db::load_with(".", &["sai".into(), "wort".into()], vec![("mine".into(), DECK.into())]).unwrap() }

#[test]
fn a_deck_brings_its_cards_along_and_ours_go_first() {
    let db = load();
    let c = |n: &str| &db.cards[db.index[n] as usize];
    assert!(db.unmapped.is_empty());
    assert_eq!((c("Sol Ring").mv, c("Sol Ring").r.mana[0].n), (1, 2));
    assert_eq!((c("Tester of Decks").p, c("Tester of Decks").kw & MENACE != 0, c("Test Token 3/3").token), (2, true, true));
    let d = db.decks.iter().find(|d| d.slug == "mine").unwrap();
    // black by its cost, green by its identity
    assert_eq!(d.colors, 0b10100);
}
#[test]
fn what_cant_be_read_is_a_blank_that_says_why() {
    let db = load();
    let c = |n: &str| &db.cards[db.index[n] as usize].r;
    assert!(c("Test Riddle").blank && c("Test Riddle").note.contains("no such thing"));
    assert!(c("Test Token Maker").blank && c("Test Token Maker").note.contains("No Such Token"));
    assert!(c("Test Ruin").blank && c("Test Ruin").mana.len() == 1 && !c("Tester of Decks").blank);
    let bad = Db::check(&[("common".into(), read("data/cards/common.json"))], &serde_json::from_str::<serde_json::Value>(DECK).unwrap()["with"].to_string()).unwrap();
    assert_eq!(bad.iter().map(|b| b.0.as_str()).collect::<Vec<_>>(), ["Test Riddle", "Test Token Maker"]);
}
#[test]
fn games_with_it_end_and_the_others_games_stay_the_same() {
    let (a, b) = (load(), Db::load(".", &["sai".into(), "wort".into()]).unwrap());
    let (a, b): (&'static Db, &'static Db) = (Box::leak(Box::new(a)), Box::leak(Box::new(b)));
    let play = |db: &'static Db, slugs: [&str; 4], seed: u64| {
        let decks = slugs.map(|s| db.decks.iter().position(|d| d.slug == s).unwrap());
        let mut g = Game::new(db, set(), &decks, seed);
        g.log = Some(vec![]);
        g.mulligans();
        g.play();
        assert!(g.over, "{slugs:?} {seed} never ends");
        g.log.unwrap()
    };
    for seed in 1..4 {
        assert_eq!(play(a, ["sai", "wort", "sai", "wort"], seed), play(b, ["sai", "wort", "sai", "wort"], seed));
        assert!(play(a, ["mine", "sai", "wort", "sai"], seed).iter().any(|l| l.contains("Tester of Decks")));
    }
}
#[test]
fn the_page_can_change_its_decks() {
    let maps: Vec<(String, String)> = std::fs::read_dir("data/cards").unwrap().map(|e| { let p = e.unwrap().path(); (p.display().to_string(), read(p.to_str().unwrap())) }).collect();
    let init = |more: &[(&str, &str)]| {
        let mut decks = vec![("sai".to_string(), read("data/decks/sai.json"))];
        decks.extend(more.iter().map(|(a, b)| (a.to_string(), b.to_string())));
        let r: serde_json::Value = serde_json::from_str(&crate::web::handle(&serde_json::json!({ "init": { "oracle": read("data/oracle.json"), "maps": maps, "decks": decks } }).to_string())).unwrap();
        r["cards"].as_array().unwrap().iter().filter(|c| c[7] == 1).count()
    };
    let sim = |d: [&str; 2]| crate::web::handle(&serde_json::json!({ "sim": { "decks": d, "seed": 1, "n": 2 } }).to_string());
    assert_eq!(init(&[]), 0);
    let one = sim(["sai", "sai"]);
    assert!(sim(["sai", "mine"]).contains("no deck mine"));
    assert_eq!(init(&[("mine", DECK)]), 3);
    assert_eq!(sim(["sai", "sai"]), one);
    assert!(sim(["sai", "mine"]).contains("games"));
}
