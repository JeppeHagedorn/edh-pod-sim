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

/// The named deck with nothing on the battlefield, in hand or in the command zone.
fn bare(deck: &str) -> T {
    let mut t = T::of(deck);
    for q in &mut t.0.pl { q.hand.clear(); (q.cmd_zone, q.partner_zone) = (false, false) }
    t
}
fn named(t: &T, what: &str) -> usize { *t.0.deck(0).combos.iter().find(|&&k| t.0.db.combos[k].name.contains(what)).unwrap_or_else(|| panic!("{what}")) }
fn drake(law: &str, whose: u8) -> (T, usize) {
    let mut t = bare("brago");
    t.put(0, "Snow-Covered Island", 5);
    t.put(0, "Panharmonicon", 1);
    for n in ["Peregrine Drake", "Venser, Shaper Savant"] { t.hand(0, n) }
    for q in 1..4 { t.put(q, "Dragonlord's Servant", 2); }
    if !law.is_empty() { t.put(whose, law, 1); }
    let k = named(&t, "Peregrine Drake and Venser");
    (t, k)
}
const THRULL: &str = "Doorkeeper Thrull";
const NORN: &str = "Elesh Norn, Mother of Machines";
#[test]
fn what_stops_drake_and_venser() {
    for (law, goes) in [("", true), ("Rule of Law", false), ("Eidolon of Rhetoric", false), ("Archon of Emeria", false), ("Torpor Orb", false), (THRULL, false), (NORN, false),
                        ("Deafening Silence", true), ("Rest in Peace", true), ("Grafdigger's Cage", true), ("Containment Priest", true), ("Cursed Totem", true)] {
        let (mut t, k) = drake(law, 1);
        assert_eq!(t.0.combo_ready(0, k), goes, "{law}");
        t.0.main_phase();
        assert_eq!(t.0.bf.iter().all(|m| m.ctrl == 0 || m.types & LAND != 0), goes, "{law}");
    }
    // one's own Elesh Norn is no hindrance, and a permanent without abilities neither
    let (t, k) = drake(NORN, 0);
    assert!(t.0.combo_ready(0, k));
    let (mut t, k) = drake("Torpor Orb", 1);
    let i = t.0.bf.iter().position(|m| m.card == t.c("Torpor Orb")).unwrap();
    t.0.bf[i].blank = true;
    assert!(t.0.combo_ready(0, k));
    // a round needs {U} three times and the lands make it twice each; with spells that cost more the mana runs out
    let (mut t, k) = drake("", 1);
    t.0.pl[2].levy = 1;
    assert!(!t.0.combo_ready(0, k));
    let mut t = bare("brago");
    t.put(0, "Snow-Covered Island", 1);
    t.put(0, "Snow-Covered Plains", 4);
    t.put(0, "Panharmonicon", 1);
    for n in ["Peregrine Drake", "Venser, Shaper Savant"] { t.hand(0, n) }
    assert!(!t.0.combo_ready(0, k));
}
#[test]
fn drake_and_venser_can_be_answered() {
    // (the answers in the hand of player 2, which piece is lost for good, the lands of player 0 still untapped)
    for (hand, lost, still) in [(vec![], None, 6), (vec!["Counterspell"], Some("Peregrine Drake"), 1), (vec!["Terminate"], Some("Peregrine Drake"), 2), (vec!["Abrade"], None, 2)] {
        let (mut t, k) = drake("", 1);
        t.put(0, "Snow-Covered Island", 1);
        for l in ["Island", "Swamp", "Mountain"] { t.put(2, l, 2); }
        for n in &hand { t.hand(2, n) }
        t.0.log = Some(vec![]);
        t.0.act(0, Action::Combo(k));
        let log = t.0.log.take().unwrap().join("\n");
        assert_eq!(t.n(1, "Dragonlord's Servant"), if hand.is_empty() { 0 } else { 2 }, "{log}");
        // (without an answer player 2's own creatures come back to its hand)
        if !hand.is_empty() { assert!(t.0.pl[2].hand.is_empty() && log.contains("the combo is broken"), "{log}") }
        for n in ["Peregrine Drake", "Venser, Shaper Savant"] {
            let c = t.c(n);
            let q = &t.0.pl[0];
            assert_eq!((q.hand.contains(&c), q.gy.contains(&c), t.n(0, n)), if lost == Some(n) { (false, true, 0) } else { (true, false, 0) }, "{n}\n{log}");
        }
        assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && !m.tapped && m.types & LAND != 0).count(), still, "{log}");
        assert!(!t.0.in_combo);
    }
}
#[test]
fn what_stops_gravecrawler() {
    // (law, rounds a turn)
    for (law, rounds) in [("", 5), ("Rest in Peace", 0), ("Grafdigger's Cage", 0), ("Cursed Totem", 0), ("Rule of Law", 1), ("Eidolon of Rhetoric", 1), ("Archon of Emeria", 1),
                          ("Torpor Orb", 5), ("Soulless Jailer", 5), ("Deafening Silence", 5)] {
        for (payoff, what) in [("Vengeful Dead", "each opponent loses life"), ("Undead Augur", "for cards")] {
            for field in [false, true] {
                let mut t = bare("gisa");
                for n in ["Carrion Feeder", payoff] { t.put(0, n, 1); }
                t.put(0, "Swamp", 5);
                if field { t.put(0, "Gravecrawler", 1); } else { let c = t.c("Gravecrawler"); t.0.pl[0].gy.push(c) }
                if !law.is_empty() { t.put(1, law, 1); }
                let k = named(&t, what);
                let mut n = 0;
                while t.0.combo_ready(0, k) { t.0.act(0, Action::Combo(k)); n += 1 }
                assert_eq!(n, rounds, "{law} {payoff} {field}");
                assert_eq!(if payoff == "Vengeful Dead" { 40 - t.life(1) } else { 40 - t.life(0) }, rounds, "{law} {payoff}");
                assert_eq!(t.0.pl[0].cast_all, rounds);
            }
        }
    }
    // and another spell before it counts
    let mut t = bare("gisa");
    for n in ["Carrion Feeder", "Vengeful Dead", "Gravecrawler"] { t.put(0, n, 1); }
    t.put(0, "Swamp", 5);
    t.put(1, "Rule of Law", 1);
    let k = named(&t, "each opponent loses life");
    assert!(t.0.combo_ready(0, k));
    t.0.pl[0].cast_all = 1;
    assert!(!t.0.combo_ready(0, k));
}
#[test]
fn what_stops_the_snoop_that_stacks_the_library() {
    for card in ["Goblin Recruiter", "Boggart Harbinger"] {
        for (law, goes) in [("", true), ("Torpor Orb", false), (THRULL, false), (NORN, false), ("Aven Mindcensor", false), ("Cursed Totem", false), ("Rule of Law", true), ("Rest in Peace", true), ("Grafdigger's Cage", true),
                            ("Containment Priest", true), ("Stony Silence", true)] {
            for whose in [1, 0] {
                // one's own Elesh Norn and Aven Mindcensor only hinder the others
                let goes = goes || whose == 0 && [NORN, "Aven Mindcensor"].contains(&law);
                let mut t = bare("wort");
                for n in ["Conspicuous Snoop", card] { t.put(0, n, 1); }
                if !law.is_empty() { t.put(whose, law, 1); }
                let lib = ["Swamp", "Sling-Gang Lieutenant", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Kiki-Jiki, Mirror Breaker"].map(|n| t.c(n));
                t.0.pl[0].library = lib.to_vec();
                let k = named(&t, "puts Sling-Gang Lieutenant on top");
                assert_eq!(t.0.combo_ready(0, k), goes, "{card} {law} {whose}");
                t.0.main_phase();
                assert_eq!(t.0.over && t.0.pl[0].alive, goes, "{card} {law} {whose}");
            }
        }
    }
}
#[test]
fn what_stops_the_older_combos() {
    // (deck, part of the combo's name, what stops it, what doesn't)
    let all: [(&str, &str, &[&str], &[&str]); 10] = [
        ("wort", "itself, General Kreat", &["Torpor Orb", THRULL, NORN, "Cursed Totem"], &["Rest in Peace", "Rule of Law"]),
        ("wort", "itself, sacrificed for damage", &["Cursed Totem"], &["Torpor Orb", "Rest in Peace"]),
        ("wort", "Goblins die, each opponent", &["Rest in Peace", "Cursed Totem"], &["Torpor Orb"]),
        ("wort", "Goblins die, a player", &["Rest in Peace", "Cursed Totem"], &["Torpor Orb"]),
        ("wort", "Grenzo digs", &["Grafdigger's Cage", "Soulless Jailer", "Containment Priest", "Cursed Totem"], &["Torpor Orb"]),
        ("wort", "Lightning Crafter, sacrificed", &["Torpor Orb", NORN, "Containment Priest", "Cursed Totem"], &["Rule of Law"]),
        ("satya", "Thopters without end", &["Torpor Orb", THRULL, NORN, "Cursed Totem"], &["Containment Priest", "Stony Silence"]),
        ("satya", "Servos without end", &["Torpor Orb", "Containment Priest", "Cursed Totem"], &["Rule of Law"]),
        ("hapatra", "chain with Young Wolf", &["Cursed Totem"], &["Rule of Law"]),
        ("brago", "Peregrine Drake and Venser", &["Torpor Orb"], &["Stony Silence"]),
    ];
    for (deck, name, stops, lets) in all {
        for (law, yes) in stops.iter().map(|l| (l, true)).chain(lets.iter().map(|l| (l, false))) {
            let mut t = bare(deck);
            t.put(1, law, 1);
            let c = &t.0.db.combos[named(&t, name)];
            assert_eq!(t.0.law_stops(0, c), yes, "{name}: {law}");
        }
    }
}
