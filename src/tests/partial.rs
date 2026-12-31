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
    let names = ["Vectis Gloves", "Abolish", "Aven Heartstabber"];
    let db = load(&names);
    assert!(db.unmapped.is_empty());
    for n in names { let c = &db.cards[db.index[n] as usize]; assert!(!c.r.blank && c.r.note.is_empty() && !c.r.missing.is_empty(), "{n}: {}", c.r.note) }
    let c = |n: &str| &db.cards[db.index[n] as usize];
    assert_eq!(c("Vectis Gloves").r.missing, ["Artifact landwalk"]);
    // a card of ours lacks nothing
    assert!(c("Sol Ring").r.missing.is_empty());
}
#[test]
fn what_is_left_works_and_what_is_missing_does_not() {
    let db = load(&["Vectis Gloves", "Aven Heartstabber"]);
    let deck = db.decks.iter().position(|d| d.slug == "part").unwrap();
    let mut g = Game::new(db, set(), &[deck, deck], 1);
    let put = |g: &mut Game, n: &str| { let c = db.index[n]; g.any |= crate::db::Any::of(&db.cards[c as usize]); g.enter(c, 0, 0, 1, false, false, None) };
    let (bear, angel) = (put(&mut g, "Goreclaw, Terror of Qal Sisma"), put(&mut g, "Aven Heartstabber"));
    g.refresh();
    let i = g.idx(angel).unwrap();
    assert!(g.bf[i].kw & FLYING != 0 && g.bf[i].kw & PRO_RED == 0 && !g.guarded(i, 8, INSTANT));
    // the Gloves: +2/+0, no landwalk
    let base = g.bf.iter().find(|m| m.id == bear).map(|m| (m.p, m.t)).unwrap();
    let sword = put(&mut g, "Vectis Gloves");
    let i = g.idx(sword).unwrap();
    g.bf[i].attached = bear;
    g.refresh();
    let m = g.bf.iter().find(|m| m.id == bear).unwrap();
    assert_eq!((m.p, m.t), (base.0 + 2, base.1));
    assert!(m.kw == g.def(m.card).kw && db.cards[db.index["Vectis Gloves"] as usize].r.evade.is_empty());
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
