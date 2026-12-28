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
    let deck = r#"{"commander": "Giada, Font of Hope", "cards": {"Plains": 35, "Lyra Dawnbringer": 20, "Youthful Valkyrie": 20, "Cycler (for Test Riddle)": 23, "Plains (for Test Ruin)": 1}, "with": {
      "oracle": {"Cycler (for Test Riddle)": {"cost": "", "type": "Card", "text": "{1}, Discard this card: Draw a card."}, "Plains (for Test Ruin)": {"cost": "", "type": "Basic Land — Plains", "text": "{T}: Add {W}."}},
      "cards": {"Cycler (for Test Riddle)": {"blank": true, "filler": true, "needs": "no_cost", "cycle": "{1}", "cycle_do": [{"do": "draw"}], "note": "stands in for Test Riddle"}, "Plains (for Test Ruin)": {"blank": true, "note": "stands in for Test Ruin"}}}}"#;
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
const CYCLER: &str = "Cycler (for Test Riddle)";
fn there(t: &T, n: &str) -> usize { t.0.bf.iter().filter(|m| m.ctrl == 0 && m.card == filled().index[n]).count() }
fn grave(t: &T) -> usize { t.0.pl[0].gy.iter().filter(|&&c| c == filled().index[CYCLER]).count() }

#[test]
fn a_stand_in_basic_is_a_basic_that_says_what_it_stands_for() {
    let c = &filled().cards[filled().index["Plains (for Test Ruin)"] as usize];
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
        cycled += log.iter().filter(|l| l.contains("cycle Cycler (for Test Riddle)")).count();
        assert!(!log.iter().any(|l| l.contains("casts Test Riddle")));
    }
    assert!(cycled > 20, "{cycled}");
}

// ---- everything that the entries of data/ can do, a card from elsewhere can do too
/// The log of a game of deck 0 against three of deck 1.
fn log(db: &'static Db, seed: u64) -> Vec<String> {
    let mut g = Game::new(db, set(), &[0, 1, 1, 1], seed);
    g.log = Some(vec![]);
    g.mulligans();
    g.play();
    g.log.unwrap()
}
fn maps() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = std::fs::read_dir("data/cards").unwrap().map(|e| e.unwrap().path().to_str().unwrap().to_string()).filter(|p| p.ends_with(".json")).map(|p| (p.clone(), read(&p))).collect();
    v.sort();
    v
}
fn build(oracle: &serde_json::Value, maps: &[(String, String)], deck: &serde_json::Value) -> &'static Db {
    Box::leak(Box::new(Db::build(&oracle.to_string(), maps, &[("mine".into(), deck.to_string()), ("lathliss".into(), read("data/decks/lathliss.json"))]).unwrap()))
}
/// The same deck twice: its cards among ours, and brought along.
fn same_either_way(oracle: &serde_json::Value, ours: &[(String, String)], brought: &serde_json::Value, rest: &[(String, String)], deck: &serde_json::Value) {
    let mut guest = deck.clone();
    guest["with"] = serde_json::json!({ "oracle": {}, "tokens": brought["tokens"], "cards": brought["cards"] });
    let (a, b) = (build(oracle, ours, deck), build(oracle, rest, &guest));
    let blank: Vec<_> = b.cards.iter().filter(|c| c.r.blank).map(|c| format!("{}: {}", c.name, c.r.note)).collect();
    assert!(blank.is_empty(), "{blank:?}");
    assert_eq!(a.cards.iter().map(|c| &c.name).collect::<Vec<_>>(), b.cards.iter().map(|c| &c.name).collect::<Vec<_>>());
    for (x, y) in a.cards.iter().zip(&b.cards) { assert_eq!((x.engine, x.loans.len(), x.r.asks_modified, x.blooms), (y.engine, y.loans.len(), y.r.asks_modified, y.blooms), "{}", x.name) }
    for seed in 1..9 { assert!(log(a, seed) == log(b, seed), "{} {seed}", deck["commander"]) }
}
#[test]
fn the_building_blocks_work_for_brought_cards() {
    let mine: serde_json::Value = serde_json::from_str(include_str!("blocks.json")).unwrap();
    let mut oracle: serde_json::Value = serde_json::from_str(&read("data/oracle.json")).unwrap();
    for (k, v) in mine["oracle"].as_object().unwrap() { oracle[k] = v.clone() }
    let (rest, mut ours) = (maps(), maps());
    ours.push(("blocks".into(), serde_json::json!({ "tokens": mine["tokens"], "cards": mine["cards"] }).to_string()));
    same_either_way(&oracle, &ours, &mine, &rest, &mine["deck"]);
}
#[test]
fn the_cards_of_newer_decks_work_for_brought_cards() {
    let oracle: serde_json::Value = serde_json::from_str(&read("data/oracle.json")).unwrap();
    for slug in ["bello", "zinnia", "bumbleflower", "hazel", "axonil", "sephiroth"] {
        let ours = maps();
        // (what other decks need of its cards and tokens stays)
        let (mine, rest): (Vec<_>, Vec<_>) = ours.iter().cloned().partition(|m| m.0.ends_with(&format!("/{slug}.json")));
        let brought: serde_json::Value = serde_json::from_str(&mine[0].1).unwrap();
        let mut deck: serde_json::Value = serde_json::from_str(&read(&format!("data/decks/{slug}.json"))).unwrap();
        deck["tribe"] = deck["tribe"].as_str().unwrap_or("").into();
        let mut rest: Vec<(String, String)> = rest;
        for m in &mut rest { let mut v: serde_json::Value = serde_json::from_str(&m.1).unwrap(); v["combos"] = serde_json::json!([]); m.1 = v.to_string() }
        let mut all = rest.clone();
        all.push(mine[0].clone());
        let mut v: serde_json::Value = serde_json::from_str(&all.last().unwrap().1).unwrap();
        v["combos"] = serde_json::json!([]);
        all.last_mut().unwrap().1 = v.to_string();
        same_either_way(&oracle, &all, &brought, &rest, &deck);
    }
}
/// A deck of these cards (name: entry), all of them {1} artifacts, and Forests.
fn guest(cards: &serde_json::Value, tokens: serde_json::Value) -> serde_json::Value {
    let names: Vec<&String> = cards.as_object().unwrap().keys().collect();
    let mut oracle: serde_json::Map<String, serde_json::Value> = names.iter().map(|n| (n.to_string(), serde_json::json!({ "cost": "{1}", "type": "Artifact", "text": "?" }))).collect();
    oracle.insert("Head of It".into(), serde_json::json!({ "cost": "{1}", "type": "Legendary Creature — Bear", "power": "1", "toughness": "1", "text": "" }));
    let mut list: serde_json::Map<String, serde_json::Value> = names.iter().map(|n| (n.to_string(), 1.into())).collect();
    list.insert("Forest".into(), 60.into());
    serde_json::json!({ "commander": "Head of It", "tribe": "Bear", "cards": list, "with": { "oracle": oracle, "tokens": tokens, "cards": cards } })
}
fn with(decks: &[(&str, &serde_json::Value)]) -> Db { Db::load_with(".", &["sai".into()], decks.iter().map(|d| (d.0.to_string(), d.1.to_string())).collect()).unwrap() }
#[test]
fn what_a_brought_card_needs_and_doesnt_get_is_named() {
    let lend = |fx: serde_json::Value| serde_json::json!({ "lend": [{ "f": "creature you", "trig": [{ "on": "die", "do": [fx] }] }] });
    let token = |n: &str| serde_json::json!({ "do": "token", "name": n });
    let cards = serde_json::json!({
        "Lends Well": lend(token("Own 1/1")), "Lends a Token": lend(token("Nowhere 1/1")), "Lends Nonsense": lend(serde_json::json!({ "do": "no such thing" })),
        "Lends Modified": { "lend": [{ "f": "creature you modified", "act": [{ "tap": true, "do": [{ "do": "draw" }] }] }] },
        "Brings Tokens": { "token_with": "Nowhere 1/1" }, "Swaps Tokens": { "swaps": [["Food", "Nowhere 1/1", 1]] }, "Turns Over": { "trig": [{ "on": "enter_self", "do": [{ "do": "flip_over", "name": "Its Other Face" }] }] },
        "Turns to Nothing": { "trig": [{ "on": "enter_self", "do": [{ "do": "flip_over", "name": "No Face" }] }] }, "Has an Emblem": { "spell": [{ "do": "emblem", "name": "No Emblem" }] },
        "Later On": { "spell": [{ "do": "later", "at": "end", "fx": [token("Nowhere 1/1")] }] }, "Wants the Broken One": { "spell": [token("Broken 1/1")] }, "Of a Kind": { "is_tribe": true, "stat": [{ "f": "tribe creature you", "p": 1, "t": 1 }] }
    });
    let deck = guest(&cards, serde_json::json!({
        "Own 1/1": { "type": "Token Creature — Bear", "pt": [1, 1] }, "Broken 1/1": { "type": "Token Creature — Bear", "pt": [1, 1], "trig": [{ "on": "die_self", "do": [token("Nowhere 1/1")] }] },
        "Its Other Face": { "type": "Artifact Creature — Bear", "pt": [4, 4], "trig": [{ "on": "die_self", "do": [{ "do": "flip_over", "name": "Turns Over" }] }] } }));
    let db = with(&[("mine", &deck)]);
    let c = |n: &str| &db.cards[db.index[n] as usize];
    let gone: Vec<&str> = cards.as_object().unwrap().keys().map(|n| n.as_str()).filter(|n| c(n).r.blank).collect();
    assert_eq!(gone, ["Brings Tokens", "Has an Emblem", "Later On", "Lends Nonsense", "Lends a Token", "Swaps Tokens", "Turns to Nothing", "Wants the Broken One"]);
    for n in &gone { assert!(!c(n).r.note.is_empty(), "{n}") }
    assert!(c("Lends a Token").r.note.contains("Nowhere 1/1") && c("Lends Nonsense").r.note.contains("no such thing"));
    assert!(c("Lends Modified").r.asks_modified && !c("Lends Well").r.asks_modified && c("Lends Well").loans.len() == 1);
    // the check that the library is made with says the same (and names the token)
    let bad = Db::check(&maps(), &deck["with"].to_string()).unwrap();
    let mut names: Vec<&str> = bad.iter().map(|b| b.0.as_str()).collect();
    names.sort();
    let mut want = gone.clone();
    want.push("Broken 1/1");
    want.sort();
    assert_eq!(names, want);
    // "the chosen type" is the deck's
    let d = db.decks.iter().find(|d| d.slug == "mine").unwrap();
    assert!(d.tribe != 0 && c("Own 1/1").subs & d.tribe != 0);
}
#[test]
fn creature_types_have_bits_for_the_decks_that_are_loaded() {
    // a hundred types for each of two decks: one of them fits, of the second some don't; alone each is whole
    let deck = |a: char| guest(&(0..100).map(|i| (format!("Lord {a}{i}"), serde_json::json!({ "stat": [{ "f": format!("T{a}{i} creature you other"), "p": 1, "t": 1 }] }))).collect::<serde_json::Map<_, _>>().into(), serde_json::json!({}));
    let (a, b) = (deck('a'), deck('b'));
    let blanks = |db: &Db| db.cards.iter().filter(|c| c.r.blank).count();
    for d in [&a, &b] { let db = with(&[("one", d)]); assert_eq!(blanks(&db), 0); assert!((100..=128).contains(&db.sub_types.len()), "{}", db.sub_types.len()) }
    let both = with(&[("one", &a), ("two", &b)]);
    assert_eq!(both.sub_types.len(), 128);
    assert!((60..100).contains(&blanks(&both)), "{}", blanks(&both));
    assert!(both.cards.iter().filter(|c| c.r.blank).all(|c| c.r.note.contains("creature types")));
    // what other decks need is there in any case
    assert!(["Island", "Bear"].iter().all(|s| both.sub_bit(s) != 0));
}
#[test]
fn a_changeling_is_no_saga_and_no_gate() {
    let cards = serde_json::json!({ "Asks for Sagas": { "stat": [{ "f": "Saga you", "p": 1, "t": 1 }, { "f": "Gate you", "p": 1, "t": 1 }, { "f": "Bear you", "p": 1, "t": 1 }] } });
    let db = with(&[("mine", &guest(&cards, serde_json::json!({ "Shape 1/1": { "type": "Token Creature — Shapeshifter", "pt": [1, 1], "kw": "changeling" } })))]);
    let s = db.cards[db.index["Shape 1/1"] as usize].subs;
    assert!(s & db.sub_bit("Bear") != 0 && s & db.sub_bit("Saga") == 0 && s & db.sub_bit("Gate") == 0 && db.sub_bit("Saga") != 0);
}
#[test]
fn tokens_of_a_guest_switch_nothing_on_for_the_others() {
    let cards = serde_json::json!({ "Lends Well": { "spell": [{ "do": "token", "name": "Lender 1/1" }] } });
    let db = with(&[("mine", &guest(&cards, serde_json::json!({ "Lender 1/1": { "type": "Token Creature — Bear", "pt": [1, 1], "damage": [{ "times": 2, "who": "opps" }] } })))]);
    assert!(!db.any.harms && db.decks.iter().all(|d| d.any.harms == (d.slug == "mine")));
}
/// Two decks brought the same field once: life gained this turn is counted once, and not at all where life stays as it is.
#[test]
fn life_gained_is_counted_once() {
    let db: &'static Db = Box::leak(Box::new(Db::load(".", &["axonil".into(), "hazel".into()]).unwrap()));
    let mut g = Game::new(db, set(), &[0, 1, 1, 1], 3);
    g.gain(1, 3);
    g.gain(1, 2);
    assert_eq!((g.pl[1].gained, g.pl[1].life), (5, 45));
}
/// A creature type that no filter of the loaded decks names has no bit; cards that share it share it all the same (Celestial Reunion: two Druids in sight, the Keeper is a Druid).
#[test]
fn types_are_shared_without_a_bit() {
    let db: &'static Db = Box::leak(Box::new(Db::load(".", &["shigeki".into()]).unwrap()));
    assert_eq!(db.sub_bit("Druid"), 0);
    for (hand, field) in [(true, 1), (false, 0)] {
        let mut g = Game::new(db, set(), &[0, 0, 0, 0], 7);
        let c = |n: &str| db.index[n];
        (g.turn, g.pl[0].land_drops) = (1, 1);
        for q in &mut g.pl { q.hand.clear() }
        for n in ["Forest", "Forest", "Forest", "Forest", "Forest", "Arbor Elf"] { let id = g.enter(c(n), 0, 0, 0, false, false, None); let i = g.idx(id).unwrap(); (g.bf[i].sick, g.bf[i].tapped) = (false, false); }
        g.drop_triggers();
        g.refresh();
        if hand { g.pl[0].hand.push(c("Boreal Druid")) }
        g.pl[0].hand.push(c("Celestial Reunion"));
        g.pl[0].library = vec![c("Forest"), c("Keeper of Progenitus")];
        let k = g.pl[0].hand.len() - 1;
        g.act(0, Action::Cast(From::Hand(k), 4));
        assert_eq!(g.bf.iter().filter(|m| m.card == c("Keeper of Progenitus")).count(), field);
    }
}
/// What an old deck's cards switch on is only what they need: no rule of the newer decks, whose words may be in an old entry too ("shield").
#[test]
fn old_decks_switch_no_new_rules_on() {
    let db = Db::load(".", &["shigeki", "ghalta", "gisa", "lathliss", "loki", "magar", "irenicus", "brago"].map(String::from)).unwrap();
    for d in &db.decks {
        let a = &d.any;
        assert!(![a.alena, a.bloom, a.kids, a.golds, a.loans, a.eminent, a.harms, a.grows, a.burn, a.wounds, a.nexus].contains(&true), "{}: {:?}", d.slug, [a.alena, a.bloom, a.kids, a.golds, a.loans, a.eminent, a.harms, a.grows, a.burn, a.wounds, a.nexus]);
    }
}
