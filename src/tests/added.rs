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

// ---- what stands in for the cards that aren't mapped (web/deck.js, `fillers`)
/// Giada and Sai with a cycler and a Plains in place of two cards.
fn filled() -> &'static Db {
    static D: std::sync::OnceLock<Db> = std::sync::OnceLock::new();
    let deck = r#"{"commander": "Giada, Font of Hope", "cards": {"Plains": 35, "Lyra Dawnbringer": 20, "Youthful Valkyrie": 20, "Test Riddle (as cycler)": 23, "Test Ruin (as Plains)": 1}, "with": {
      "oracle": {"Test Riddle (as cycler)": {"cost": "", "type": "Card", "text": "{1}, Discard this card: Draw a card."}, "Test Ruin (as Plains)": {"cost": "", "type": "Basic Land — Plains", "text": "{T}: Add {W}."}},
      "cards": {"Test Riddle (as cycler)": {"blank": true, "filler": true, "needs": "no_cost", "cycle": "{1}", "cycle_do": [{"do": "draw"}], "note": "only cycling in place of Test Riddle"}, "Test Ruin (as Plains)": {"blank": true, "note": "a Plains in place of Test Ruin"}}}}"#;
    D.get_or_init(|| Db::load_with(".", &["giada".into(), "sai".into()], vec![("filled".into(), deck.into())]).unwrap())
}
/// Player 0 has `lands` Plains and these cards in hand.
fn holding(lands: usize, hand: &[&str]) -> T {
    let k = |s: &str| filled().decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(filled(), set(), &[k("filled"), k("sai"), k("sai"), k("sai")], 7));
    t.0.turn = 1;
    t.0.pl[0].cmd_zone = false;
    for _ in 0..lands { t.0.enter(filled().index["Plains"], 0, 0, 1, false, false, None); }
    t.0.refresh();
    for c in hand { t.0.pl[0].hand.push(filled().index[*c]) }
    t
}
const CYCLER: &str = "Test Riddle (as cycler)";
fn there(t: &T, n: &str) -> usize { t.0.bf.iter().filter(|m| m.ctrl == 0 && m.card == filled().index[n]).count() }
fn grave(t: &T) -> usize { t.0.pl[0].gy.iter().filter(|&&c| c == filled().index[CYCLER]).count() }

#[test]
fn a_stand_in_basic_is_a_basic_that_says_what_it_stands_for() {
    let c = &filled().cards[filled().index["Test Ruin (as Plains)"] as usize];
    assert!(c.types & BASIC != 0 && c.r.mana.len() == 1 && c.r.mana[0].c == "W" && c.r.blank && c.r.note.contains("Test Ruin"));
}
#[test]
fn a_cycler_is_never_cast_not_even_for_free() {
    let t = holding(9, &[CYCLER]);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)) && !t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    assert!(!t.0.castable_now_free(0, filled().index[CYCLER]));
}
#[test]
fn spare_mana_cycles_but_a_play_goes_first() {
    // five mana: the Angel, no mana left for the cycler
    let mut t = holding(5, &["Lyra Dawnbringer", CYCLER]);
    t.0.main_phase();
    assert_eq!((there(&t, "Lyra Dawnbringer"), grave(&t)), (1, 0));
    // six: both
    let mut t = holding(6, &["Lyra Dawnbringer", CYCLER]);
    t.0.main_phase();
    assert!(there(&t, "Lyra Dawnbringer") == 1 && grave(&t) >= 1);
}
#[test]
fn a_missing_land_is_looked_for_first() {
    // two lands, none in hand, nothing to cast yet: dig for one before the land drop is gone
    let mut t = holding(2, &["Lyra Dawnbringer", CYCLER, CYCLER]);
    t.0.pl[0].land_drops = 1;
    t.0.main_phase();
    assert!(grave(&t) >= 1);
}
#[test]
fn it_waits_for_the_end_of_the_turn_before_its_own() {
    let at = |active: u8| {
        let mut t = holding(3, &[CYCLER]);
        (t.0.active, t.0.end_step, t.0.rung) = (active, true, true);
        t.0.end_step_instants();
        grave(&t)
    };
    assert_eq!((at(1), at(2), at(3) >= 1), (0, 0, true));
}
#[test]
fn it_is_no_card_when_it_comes_to_choosing() {
    let t = holding(4, &["Lyra Dawnbringer", CYCLER, "Plains"]);
    // discarded first, no reason to keep a hand, the first one under the library
    assert_eq!(t.0.worst_card(0), Some(1));
    let id = |n: &str| filled().index[n];
    assert_eq!(t.0.hand_kind(&[id(CYCLER), id("Plains"), id("Youthful Valkyrie")]), (1, 1, 0));
    assert_eq!(t.0.bottom_card(0, 2), 1);
}
#[test]
fn games_with_stand_ins_end() {
    let k = |s: &str| filled().decks.iter().position(|d| d.slug == s).unwrap();
    let mut cycled = 0;
    for seed in 0..6 {
        let mut g = Game::new(filled(), set(), &[k("filled"), k("sai"), k("giada"), k("filled")], seed);
        g.log = Some(vec![]);
        g.mulligans();
        g.play();
        assert!(g.over, "seed {seed} never ends");
        let log = g.log.unwrap();
        cycled += log.iter().filter(|l| l.contains("cycle Test Riddle (as cycler)")).count();
        assert!(!log.iter().any(|l| l.contains("casts Test Riddle")));
    }
    assert!(cycled > 20, "{cycled}");
}
