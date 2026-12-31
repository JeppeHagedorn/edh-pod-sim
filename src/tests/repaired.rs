//! What a second look at the cards by name of round 2 found wrong, each in company of other cards (CLAUDE.md, "Cards by name", round 2, "Mended after a second look").
use super::named::*;
use super::*;

fn start() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| {
        // (cards of the library, as a deck that somebody has added brings them)
        let read = |f: &str| -> serde_json::Value { serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap() };
        let (lib, mut deck) = (read("data/library/works.json"), read("src/tests/repaired.json"));
        let (mut oracle, mut cards) = (serde_json::Map::new(), serde_json::Map::new());
        for n in ["Dazzling Theater", "Rancor", "Levitation", "Soul Warden", "Serra Angel", "Wurmcoil Engine", "Colossal Dreadmaw", "Shivan Dragon", "Paradise Mantle", "Glorious Anthem", "Shock", "Grizzly Bears", "Sheoldred"] {
            let c = &lib["cards"][n];
            let mut o = serde_json::json!({ "cost": c[0], "type": c[1], "text": c[3] });
            if let Some((p, t)) = c[2].as_str().unwrap().split_once('/') { o["power"] = p.into(); o["toughness"] = t.into() }
            oracle.insert(n.to_string(), o);
            if c[6].is_object() { cards.insert(n.to_string(), c[6].clone()); }
            deck["cards"][n] = 1.into();
        }
        deck["with"] = serde_json::json!({ "oracle": oracle, "tokens": lib["tokens"], "cards": cards });
        Db::load_with(".", &["sai".into(), "ghalta".into()], vec![("repaired".into(), deck.to_string())]).unwrap()
    });
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("repaired"), k("repaired"), k("sai"), k("ghalta")], 7));
    t.0.turn = 5;
    t.0.pl[0].land_drops = 1;
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    t.0.log = Some(vec![]);
    t
}
fn at(t: &T, x: u32) -> usize { t.0.idx(x).unwrap() }
fn attack(t: &mut T, p: u8, att: &[(u32, u8)]) { for x in att { let i = at(t, x.0); t.0.bf[i].sick = false; } t.0.active = p; t.0.phase = Phase::Combat; t.0.combat(att); t.0.phase = Phase::Main2; t.0.settle() }
fn wear(t: &mut T, p: u8, n: &str, x: u32) -> u32 { let a = on(t, p, n); let i = at(t, a); t.0.bf[i].attached = x; t.0.refresh(); a }
fn pt(t: &T, x: u32) -> (i32, i32) { let m = perm(t, x); (m.p, m.t) }
fn turn(t: &mut T) { for m in &mut t.0.bf { m.sick = false } t.0.active = 0; t.0.finish_turn() }
fn boss(t: &mut T, p: u8) -> u32 { let c = t.0.deck(p).commander; let x = t.0.enter(c, p, p, 0, false, false, None); t.0.drop_triggers(); let i = at(t, x); t.0.bf[i].counters = 30; t.0.refresh(); x }

#[test]
fn nobody_loses_in_these_turns() {
    for n in ["Angel's Grace", "Everybody Lives!"] {
        // poison, life that was lost, commander damage
        let mut t = start();
        cast(&mut t, 0, n, 0);
        (t.0.pl[0].poison, t.0.pl[0].life) = (10, -2);
        t.0.settle();
        t.0.refresh();
        assert!(t.0.pl[0].alive, "{n}\n{}", log(&t));
        let mut t = start();
        t.0.pl[0].life = 60;
        let x = boss(&mut t, 1);
        cast(&mut t, 0, n, 0);
        attack(&mut t, 1, &[(x, 0)]);
        assert!(t.0.pl[0].alive && t.0.pl[0].cmd_dmg.iter().chain(&t.0.pl[0].partner_dmg).any(|&d| d >= 21), "{n}\n{}", log(&t));
        // it is over with the turn
        end(&mut t, 1);
        upkeep(&mut t, 2);
        t.0.settle();
        assert!(!t.0.pl[0].alive, "{n}\n{}", log(&t));
    }
}
#[test]
fn grace_is_for_its_caster_and_lives_for_everybody() {
    for (n, all) in [("Angel's Grace", false), ("Everybody Lives!", true)] {
        let mut t = start();
        cast(&mut t, 0, n, 0);
        for q in 0..3 { t.0.pl[q].poison = 10 }
        t.0.settle();
        t.0.refresh();
        assert_eq!((0..3).map(|q| t.0.pl[q].alive).collect::<Vec<_>>(), [true, all, all], "{n}\n{}", log(&t));
    }
}
#[test]
fn all_abilities_are_those_of_others_too() {
    let mut t = start();
    on(&mut t, 1, "Levitation");
    on(&mut t, 1, "Concordant Crossroads");
    on(&mut t, 1, "Glorious Anthem");
    let c = on(&mut t, 1, "Grizzly Bears");
    wear(&mut t, 1, "Swiftfoot Boots", c);
    let k = on(&mut t, 1, "Goblin 1/1");
    cast(&mut t, 1, "For the Common Good", 1);
    assert!(has(&t, k, INDESTRUCTIBLE) && has(&t, c, FLYING) && has(&t, c, HASTE) && has(&t, c, HEXPROOF));
    cast(&mut t, 0, "Final Showdown", 1);
    assert!(!has(&t, c, FLYING | HASTE | HEXPROOF) && !has(&t, k, INDESTRUCTIBLE), "{}", log(&t));
    assert_eq!(pt(&t, c), (3, 3), "a bonus is no ability");
    // what comes later counts
    on(&mut t, 1, "Levitation");
    assert!(has(&t, c, FLYING));
    let late = on(&mut t, 1, "Llanowar Elves");
    assert!(has(&t, late, HASTE | FLYING), "it came afterwards");
    end(&mut t, 0);
    t.0.refresh();
    assert!(has(&t, c, HEXPROOF) && has(&t, c, HASTE), "until end of turn");
}
#[test]
fn an_aura_that_takes_abilities_and_the_order_in_time() {
    let mut t = start();
    on(&mut t, 1, "Levitation");
    let (a, b) = (on(&mut t, 1, "Grizzly Bears"), on(&mut t, 1, "Serra Angel"));
    wear(&mut t, 0, "Lignify", b);
    assert!(has(&t, a, FLYING) && !has(&t, b, FLYING) && pt(&t, b) == (0, 4));
    // Boots that are put on afterwards; the same pair moved from another creature
    let k = wear(&mut t, 1, "Swiftfoot Boots", a);
    let i = at(&t, k);
    t.0.bf[i].attached = b;
    t.0.refresh();
    assert!(has(&t, b, HEXPROOF) && !has(&t, a, HEXPROOF));
    // Darksteel Mutation gives and takes itself
    wear(&mut t, 0, "Darksteel Mutation", a);
    assert!(has(&t, a, INDESTRUCTIBLE) && !has(&t, a, FLYING) && pt(&t, a) == (0, 1));
}
#[test]
fn maha_and_what_comes_after_her() {
    let mut t = start();
    let (a, b) = (on(&mut t, 1, "Serra Angel"), on(&mut t, 1, "Shivan Dragon"));
    wear(&mut t, 0, "Lignify", a);
    on(&mut t, 0, "Maha, Its Feathers Night");
    t.0.refresh();
    assert_eq!((pt(&t, a), pt(&t, b)), ((0, 1), (5, 1)), "she came last");
    wear(&mut t, 0, "Lignify", b);
    assert_eq!((pt(&t, a), pt(&t, b)), ((0, 1), (0, 4)), "Lignify came last");
}
#[test]
fn a_melded_permanent_enters() {
    let mut t = start();
    on(&mut t, 0, "Soul Warden");
    on(&mut t, 0, "Impact Tremors");
    let g = on(&mut t, 0, "Gisela, the Broken Blade");
    on(&mut t, 0, "Bruna, the Fading Light");
    let i = at(&t, g);
    t.0.bf[i].counters = 2;
    let l: Vec<i32> = t.0.pl.iter().map(|q| q.life).collect();
    end(&mut t, 0);
    let b = t.0.bf.iter().find(|m| t.0.def(m.card).name.starts_with("Brisela")).unwrap_or_else(|| panic!("{}", log(&t)));
    assert_eq!((b.p, b.t, b.sick, t.0.pl[0].life - l[0], l[1] - t.0.pl[1].life), (9, 10, true, 1, 1), "{}", log(&t));
    let x = b.id;
    assert_eq!(there(&t, 0, "Gisela, the Broken Blade") + there(&t, 0, "Bruna, the Fading Light"), 0);
    kill(&mut t, x);
    let gy = |n: &str| t.0.pl[0].gy.iter().filter(|&&c| t.0.def(c).name == n).count();
    assert_eq!((gy("Gisela, the Broken Blade"), gy("Bruna, the Fading Light"), t.0.pl[0].gone.len()), (1, 1, 0));
}
#[test]
fn convoke_is_no_mana() {
    let mut t = start();
    on(&mut t, 0, "Ancient Cellarspawn");
    cast(&mut t, 0, "Dazzling Theater", 0);
    for _ in 0..3 { on(&mut t, 0, "Grizzly Bears"); }
    lands(&mut t, 0, "Plains", 2);
    let was: i32 = t.0.pl[1..].iter().map(|q| q.life).sum();
    let f = hold(&mut t, 0, "Serra Angel");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!(was - t.0.pl[1..].iter().map(|q| q.life).sum::<i32>(), 3, "{}", log(&t));
}
#[test]
fn whose_the_great_work_is() {
    for n in ["Urabrask", "Sheoldred"] {
        let mut t = start();
        let u = on(&mut t, 1, n);
        let i = at(&t, u);
        t.0.take_control(i, 0);
        let v = t.0.view(at(&t, u));
        let fx = &t.0.def(v.card).r.act.iter().find(|a| matches!(a.fx[0], Fx::FlipOver { .. })).unwrap().fx;
        let mut c = t.0.ctx(0, v);
        t.0.run(fx, &mut c);
        t.0.settle();
        let back = if n == "Urabrask" { "The Great Work" } else { "The True Scriptures" };
        assert_eq!((there(&t, 0, back), there(&t, 1, back)), (0, 1), "{n}\n{}", log(&t));
    }
}
#[test]
fn the_other_face_flies() {
    let mut t = start();
    let x = on(&mut t, 0, "Terra, Magical Adept");
    assert!(!has(&t, x, FLYING), "that is Esper Terra");
}
#[test]
fn a_copy_is_no_card() {
    let mut t = start();
    on(&mut t, 0, "Prosper, Tome-Bound");
    let k = id(&t, "Improvisation Capstone");
    let shock = id(&t, "Shock");
    t.0.cast_free(0, shock, 0, crate::game::After::Nowhere, false, false);
    t.0.settle();
    assert_eq!(there(&t, 0, "Treasure"), 0, "{}", log(&t));
    t.0.pl[0].library.clear();
    t.0.cast_free(0, k, 0, crate::game::After::Exile, false, false);
    t.0.settle();
    assert_eq!(there(&t, 0, "Treasure"), 1, "{}", log(&t));
}
#[test]
fn an_aura_is_no_equipment() {
    let mut t = start();
    on(&mut t, 0, "Mycosynth Lattice");
    let b = on(&mut t, 0, "Bruenor Battlehammer");
    let was = perm(&t, b).p;
    wear(&mut t, 0, "Rancor", b);
    assert_eq!(perm(&t, b).p, was + 2);
    wear(&mut t, 0, "Swiftfoot Boots", b);
    assert_eq!(perm(&t, b).p, was + 4);
}
#[test]
fn any_two_players_manifest() {
    let ready = |t: &mut T| { *t = { let mut n = start(); n.0.human = t.0.human.take(); n }; for q in 0..3 { for _ in 0..2 { hold(t, q, "Forest"); } } cast(t, 0, "Kozilek, the Broken Reality", 0); };
    let t = ready_twice(&[("Which player manifests", "P2"), ("Which player manifests", "P3")], ready);
    assert_eq!([0, 1, 2].map(|q| there(&t, q, "Manifest 2/2")), [0, 2, 2], "{}", log(&t));
    assert_eq!(t.0.pl[0].hand.len(), 6);
}
/// Plays with a person in seat 0 who answers these questions so, in this order, and all others by the hints.
fn ready_twice(want: &[(&str, &str)], play: impl Fn(&mut T)) -> T {
    use crate::human::{Ask, Human, Opt};
    let label = |g: &Game, o: &Opt| o.player.map_or(String::new(), |q| format!("P{} ", q + 1)) + o.card.map_or("", |c| g.def(c).name.as_str()) + o.text.as_deref().unwrap_or("");
    let mut moves = vec![];
    let mut k = 0;
    for _ in 0..80 {
        let mut t = start();
        t.0.human = Some(Box::new(Human::new(0, moves.clone())));
        play(&mut t);
        let Some(a) = t.0.human.as_ref().unwrap().ask.clone() else { assert_eq!(k, want.len(), "{}", log(&t)); return t };
        let mut m = a.hint();
        if let Ask::Pick { title, options, .. } = &a {
            if k < want.len() && title.contains(want[k].0) {
                let at = options.iter().position(|o| label(&t.0, o).starts_with(want[k].1)).unwrap_or_else(|| panic!("{title}: no {}", want[k].1));
                m = crate::human::Move::Pick(vec![at]);
                k += 1;
            }
        }
        moves.push(m);
    }
    panic!("it never ends")
}
#[test]
fn klauths_mana_in_a_few_questions() {
    use std::cell::RefCell;
    let asked = RefCell::new(0);
    let t = ready_twice(&[("Add mana of which colour", "Green"), ("How much", "7"), ("Add mana of which colour", "Red")], |t| {
        *t = { let mut n = start(); n.0.human = t.0.human.take(); n };
        let k = on(t, 0, "Klauth, Unrivaled Ancient");
        let d = on(t, 0, "Shivan Dragon");
        *asked.borrow_mut() += 1;
        attack(t, 0, &[(k, 1), (d, 1)]);
    });
    let n: i32 = t.0.pl[0].tied.iter().map(|x| x.1).sum();
    assert_eq!((n, t.0.pl[0].tied.iter().find(|x| x.0 == 4).map(|x| x.1)), (9, Some(7)), "{}", log(&t));
    assert!(*asked.borrow() < 12, "{} questions", asked.borrow());
}
#[test]
fn avacyn_before_liesa() {
    let mut t = start();
    on(&mut t, 0, "Liesa, Forgotten Archangel");
    on(&mut t, 0, "Avacyn, Angel of Horror");
    let e = on(&mut t, 1, "Serra Angel");
    let i = at(&t, e);
    t.0.take_control(i, 0);
    kill(&mut t, e);
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Serra Angel"), 1, "{}", log(&t));
    let t = ready_twice(&[("What happens first", "It returns to its owner")], |t| {
        *t = { let mut n = start(); n.0.human = t.0.human.take(); n };
        on(t, 0, "Liesa, Forgotten Archangel");
        on(t, 0, "Avacyn, Angel of Horror");
        let b = on(t, 0, "Grizzly Bears");
        kill(t, b);
        end(t, 0);
    });
    assert_eq!((there(&t, 0, "Grizzly Bears"), t.0.pl[0].hand.iter().filter(|&&c| t.0.def(c).name == "Grizzly Bears").count()), (0, 1), "{}", log(&t));
}
#[test]
fn a_ward_paid_by_waterbending_leaves_what_makes_mana() {
    let mut t = start();
    let u = on(&mut t, 1, "The Unagi of Kyoshi Island");
    lands(&mut t, 0, "Forest", 1);
    let b = on(&mut t, 0, "Grizzly Bears");
    let a = on(&mut t, 0, "Serra Angel");
    wear(&mut t, 0, "Paradise Mantle", b);
    let i = at(&t, b);
    t.0.bf[i].sick = false;
    // {4}: the Forest, the Bears for mana, the Mantle and the Angel by being tapped
    let i = at(&t, u);
    assert!(t.0.aims_at(i, 0) && perm(&t, b).tapped && perm(&t, a).tapped);
    let i = at(&t, u);
    assert!(!t.0.aims_at(i, 0), "nothing is left to pay with");
}

// ---- the pilot
#[test]
fn it_wears_what_gives_an_ability_only() {
    for n in ["The Key to the Vault", "Wizard's Staff", "Umbral Mantle", "Paradise Mantle", "Dragonfire Blade"] {
        let mut t = start();
        lands(&mut t, 0, "Island", 8);
        for n in ["Serra Angel", "Llanowar Elves", n] { on(&mut t, 0, n); }
        turn(&mut t);
        assert!(said(&t, &format!("equip {n} to Serra Angel")) || n == "Paradise Mantle" && said(&t, "equip Paradise Mantle"), "{n}\n{}", log(&t));
    }
}
#[test]
fn it_uses_the_shadow() {
    let mut t = start();
    on(&mut t, 0, "Minas Morgul, Dark Fortress");
    lands(&mut t, 0, "Swamp", 6);
    on(&mut t, 0, "Shivan Dragon");
    on(&mut t, 0, "Colossal Dreadmaw");
    for q in 1..4 { on(&mut t, q, "Wurmcoil Engine"); }
    turn(&mut t);
    assert!(said(&t, "activate Minas Morgul"), "{}", log(&t));
}
#[test]
fn it_keeps_final_showdown() {
    let mut t = start();
    lands(&mut t, 0, "Plains", 3);
    hold(&mut t, 0, "Final Showdown");
    on(&mut t, 0, "Grizzly Bears");
    for q in 1..4 { on(&mut t, q, "Serra Angel"); on(&mut t, q, "Krenko, Mob Boss"); }
    turn(&mut t);
    assert!(!said(&t, "cast Final Showdown"), "{}", log(&t));
    // with mana for the last mode it is a sweeper
    let mut t = start();
    lands(&mut t, 0, "Plains", 7);
    hold(&mut t, 0, "Final Showdown");
    for q in 1..4 { on(&mut t, q, "Serra Angel"); on(&mut t, q, "Krenko, Mob Boss"); }
    turn(&mut t);
    assert!(said(&t, "cast Final Showdown"), "{}", log(&t));
}
#[test]
fn no_veil_without_planeswalkers() {
    let mut t = start();
    lands(&mut t, 0, "Swamp", 7);
    hold(&mut t, 0, "The Chain Veil");
    on(&mut t, 0, "Grizzly Bears");
    turn(&mut t);
    assert!(!said(&t, "cast The Chain Veil"), "{}", log(&t));
    let mut t = start();
    lands(&mut t, 0, "Swamp", 8);
    hold(&mut t, 0, "The Chain Veil");
    t.0.pl[0].library.clear();
    for _ in 0..5 { on_top(&mut t, 0, "Forest"); }
    let w = on(&mut t, 0, "Teferi, Master of Time");
    let i = at(&t, w);
    t.0.bf[i].charge = 5;
    turn(&mut t);
    assert!(said(&t, "cast The Chain Veil"), "{}", log(&t));
}
