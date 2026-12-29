//! Cards that work but for a line (tools/forge_partial.py, data/library/parts.json): the engine plays what is left of them and nothing more.
use super::*;

/// A deck with these cards of the library's `parts.json`, as web/deck.js brings them along.
fn load(names: &[&str]) -> &'static Db {
    let lib: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("data/library/parts.json").unwrap()).unwrap();
    let (mut oracle, mut cards, mut count) = (serde_json::Map::new(), serde_json::Map::new(), serde_json::Map::new());
    for n in names {
        let c = &lib["cards"][n];
        assert!(!c[6]["missing"].as_array().expect(n).is_empty(), "{n}");
        let mut o = serde_json::json!({ "cost": c[0], "type": c[1], "text": c[3] });
        if let Some((p, t)) = c[2].as_str().unwrap().split_once('/') { o["power"] = p.into(); o["toughness"] = t.into() }
        oracle.insert(n.to_string(), o);
        cards.insert(n.to_string(), c[6].clone());
        count.insert(n.to_string(), 1.into());
    }
    count.insert("Forest".into(), 60.into());
    let d = serde_json::json!({ "commander": "Ghalta, Primal Hunger", "tribe": "Dinosaur", "identity": "WUBRG", "cards": count, "with": { "oracle": oracle, "tokens": lib["tokens"], "cards": cards } });
    Box::leak(Box::new(Db::load_with(".", &["ghalta".into(), "sai".into(), "giada".into(), "gisa".into()], vec![("part".into(), d.to_string())]).unwrap()))
}

#[test]
fn a_partial_card_is_no_blank_and_keeps_the_words_of_what_is_missing() {
    let names = ["Sword of Fire and Ice", "Kozilek, Butcher of Truth", "Fierce Guardianship", "Akroma's Memorial"];
    let db = load(&names);
    assert!(db.unmapped.is_empty());
    for n in names { let c = &db.cards[db.index[n] as usize]; assert!(!c.r.blank && c.r.note.is_empty() && !c.r.missing.is_empty(), "{n}: {}", c.r.note) }
    let c = |n: &str| &db.cards[db.index[n] as usize];
    assert_eq!(c("Sword of Fire and Ice").r.missing, ["Protection from red and from blue"]);
    assert!(c("Kozilek, Butcher of Truth").r.missing[0].contains("shuffles their graveyard into their library"));
    // a card of ours lacks nothing
    assert!(c("Sol Ring").r.missing.is_empty());
}
#[test]
fn what_is_left_works_and_what_is_missing_does_not() {
    let db = load(&["Sword of Fire and Ice", "Akroma's Memorial"]);
    let deck = db.decks.iter().position(|d| d.slug == "part").unwrap();
    let mut g = Game::new(db, set(), &[deck, deck], 1);
    let put = |g: &mut Game, n: &str| { let c = db.index[n]; g.any |= crate::db::Any::of(&db.cards[c as usize]); g.enter(c, 0, 0, 1, false, false, None) };
    let (bear, _) = (put(&mut g, "Goreclaw, Terror of Qal Sisma"), put(&mut g, "Akroma's Memorial"));
    g.refresh();
    let kw = g.bf.iter().find(|m| m.id == bear).unwrap().kw;
    assert!(kw & FLYING != 0 && kw & TRAMPLE != 0 && kw & HASTE != 0 && kw & PRO_RED == 0);
    // the Sword: +2/+2 and its trigger, no protection
    let base = g.bf.iter().find(|m| m.id == bear).map(|m| (m.p, m.t)).unwrap();
    let sword = put(&mut g, "Sword of Fire and Ice");
    let i = g.idx(sword).unwrap();
    g.bf[i].attached = bear;
    g.refresh();
    let m = g.bf.iter().find(|m| m.id == bear).unwrap();
    assert_eq!((m.p, m.t), (base.0 + 2, base.1 + 2));
    assert!(m.kw & PRO_RED == 0 && !db.cards[db.index["Sword of Fire and Ice"] as usize].r.trig.is_empty());
}
#[test]
fn games_with_partial_cards_end() {
    let lib: serde_json::Value = serde_json::from_str(&std::fs::read_to_string("data/library/parts.json").unwrap()).unwrap();
    let all: Vec<&str> = lib["cards"].as_object().unwrap().iter().filter(|(_, c)| c[2] != "" || c[1].as_str().unwrap().contains("Instant")).map(|(n, _)| n.as_str()).collect();
    for k in 0..4 {
        let names: Vec<&str> = all.iter().skip(k).step_by(all.len() / 38).take(38).copied().collect();
        let db = load(&names);
        let d = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
        for seed in 1..4 {
            let mut g = Game::new(db, set(), &[d("part"), d("sai"), d("giada"), d("gisa")], seed);
            g.mulligans();
            g.play();
            assert!(g.over, "{names:?} {seed} never ends");
        }
    }
}
