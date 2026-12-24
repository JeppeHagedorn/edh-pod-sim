//! The combo facility itself, with a made-up combo.
use super::*;

const TWO: &str = r#"{"tokens": {}, "cards": {}, "combos": [
 {"name": "test", "need": ["Lathliss, Dragon Queen", "Sol Ring @ ready"], "cost": "{1}", "do": [{"do": "win_game"}]}]}"#;
fn t() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let read = |p: String| std::fs::read_to_string(p).unwrap();
    let db = D.get_or_init(|| {
        let mut maps: Vec<(String, String)> = std::fs::read_dir("data/cards").unwrap().map(|f| f.unwrap().path().display().to_string()).map(|p| (p.clone(), read(p))).collect();
        maps.push(("two".into(), TWO.into()));
        Db::build(&read("data/oracle.json".into()), &maps, &["lathliss", "gisa"].map(|s| (s.to_string(), read(format!("data/decks/{s}.json"))))).unwrap()
    });
    let mut g = Game::new(db, set(), &[0, 1, 1, 1], 7);
    (g.turn, g.pl[0].cmd_zone) = (1, false);
    for q in &mut g.pl { q.hand.clear() }
    T(g)
}
fn put(t: &mut T, p: u8, n: &str) -> u32 {
    let id = t.0.enter(t.0.db.index[n], p, p, 0, false, false, None);
    t.0.drop_triggers();
    let i = t.0.idx(id).unwrap();
    (t.0.bf[i].sick, t.0.bf[i].tapped) = (false, false);
    t.0.refresh();
    id
}
#[test]
fn a_combo_needs_all_its_pieces_and_the_mana() {
    let mut t = t();
    let k = t.0.deck(0).combos[0];
    assert!(!t.0.deck(1).combos.contains(&k));
    let ring = put(&mut t, 0, "Sol Ring");
    let one = t.0.combo_value(0);
    assert!(!t.0.combo_ready(0, k));
    put(&mut t, 0, "Lathliss, Dragon Queen");
    assert!(t.0.combo_value(0) > one);
    assert!(t.0.combo_ready(0, k) && t.0.actions(0, false).contains(&Action::Combo(k)) && !t.0.actions(0, true).contains(&Action::Combo(k)));
    let i = t.0.idx(ring).unwrap();
    t.0.bf[i].tapped = true;
    assert!(!t.0.combo_ready(0, k));
    t.0.bf[i].tapped = false;
    t.0.main_phase();
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn an_instant_breaks_a_combo() {
    let mut t = t();
    let k = t.0.deck(0).combos[0];
    put(&mut t, 0, "Sol Ring");
    put(&mut t, 0, "Lathliss, Dragon Queen");
    for _ in 0..2 { put(&mut t, 2, "Swamp"); }
    let c = t.0.db.index["Go for the Throat"];
    t.0.pl[2].hand.push(c);
    t.0.act(0, Action::Combo(k));
    assert!(!t.0.over && t.0.pl[2].hand.is_empty() && !t.0.combo_ready(0, k));
}

#[test]
fn decks_that_are_not_at_the_table_change_nothing() {
    // what is switched on goes by the four decks: this database holds all of them
    let of = |s: &str| db().decks.iter().find(|d| d.slug == s).unwrap().any;
    assert!(of("sidisi").short && of("lightpaws").wear && of("shigeki").shigeki && of("alexios").limits);
    let at = |s: &[&str]| { let ks: Vec<usize> = s.iter().map(|s| db().decks.iter().position(|d| d.slug == *s).unwrap()).collect(); Game::new(db(), set(), &ks, 1).any };
    let old = at(&["lathliss", "giada", "sai", "gisa"]);
    assert!(!old.short && !old.shigeki && !old.voltron && !old.law);
    assert!(at(&["lathliss", "sidisi", "sai", "gisa"]).short);
}
#[test]
fn the_same_game_whatever_else_is_loaded() {
    let pod = ["brago", "shigeki", "gisa", "borg"].map(String::from);
    let few: &'static Db = Box::leak(Box::new(Db::load(".", &pod).unwrap()));
    let all: Vec<usize> = pod.iter().map(|s| db().decks.iter().position(|d| d.slug == *s).unwrap()).collect();
    for seed in 1..9 {
        let play = |db: &'static Db, decks: &[usize]| { let mut g = Game::new(db, set(), decks, seed); g.play(); (g.turn, g.pl.iter().map(|q| (q.alive, q.life, q.library.len())).collect::<Vec<_>>()) };
        assert_eq!(play(few, &[0, 1, 2, 3]), play(db(), &all), "seed {seed}");
    }
}
