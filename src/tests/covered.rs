//! Where rounds 2, 3 and 4 of the cards by name and the general parts for the converter (src/late.rs) meet: cards of one side at a table with those of another
//! (CLAUDE.md, "Rounds 3 and 4 and the general parts brought together").
use super::named::*;
use super::*;

/// A table where only these cards have rules (and a few plain ones): what they need they have to switch on themselves.
fn table(of: &[&str]) -> T {
    let read = |f: &str| -> serde_json::Value { serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap() };
    let lib = read("data/library/works.json");
    let (mut oracle, mut cards) = (serde_json::Map::new(), serde_json::Map::new());
    let plain = ["Grizzly Bears", "Serra Angel", "Craw Wurm", "Llanowar Elves", "Soul Warden", "Isamaru, Hound of Konda"];
    for n in of.iter().chain(&plain) {
        let c = &lib["cards"][n];
        assert!(c.is_array(), "{n} isn't in the library");
        if c[0] == "" && c[1] == "" { continue }
        let mut o = serde_json::json!({ "cost": c[0], "type": c[1], "text": c[3] });
        if let Some((p, t)) = c[2].as_str().unwrap().split_once('/') { o["power"] = p.into(); o["toughness"] = t.into() }
        oracle.insert(n.to_string(), o);
        if c[6].is_object() { cards.insert(n.to_string(), c[6].clone()); }
    }
    let with = serde_json::json!({ "oracle": oracle, "tokens": lib["tokens"], "cards": cards });
    let deck = |name: &str, of: &[&str]| {
        let mut m = serde_json::Map::new();
        for c in of { m.insert(c.to_string(), 1.into()); }
        for c in ["Forest", "Island", "Swamp", "Mountain", "Plains"] { m.insert(c.into(), 15.into()); }
        serde_json::json!({ "name": name, "commander": "Isamaru, Hound of Konda", "identity": "WUBRG", "cards": m, "with": with }).to_string()
    };
    let all: Vec<&str> = of.iter().chain(&plain).copied().filter(|n| !n.starts_with("Isamaru")).collect::<std::collections::BTreeSet<_>>().into_iter().collect();
    let db: &'static Db = Box::leak(Box::new(Db::load_with(".", &[], vec![("these".into(), deck("these", &all)), ("plain".into(), deck("plain", &plain[..5]))]).unwrap()));
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("these"), k("plain"), k("plain"), k("plain")], 7));
    (t.0.turn, t.0.pl[0].land_drops) = (5, 1);
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    t.0.log = Some(vec![]);
    t
}
fn at(t: &T, x: u32) -> usize { t.0.idx(x).unwrap() }
fn one(t: &T, n: &str) -> u32 { let c = id(t, n); t.0.bf.iter().find(|m| m.card == c).unwrap_or_else(|| panic!("no {n}\n{}", log(t))).id }
fn wear(t: &mut T, p: u8, n: &str, x: u32) -> u32 { let a = on(t, p, n); let i = at(t, a); t.0.bf[i].attached = x; t.0.refresh(); a }
fn attack(t: &mut T, p: u8, att: &[(u32, u8)]) { for x in att { let i = at(t, x.0); t.0.bf[i].sick = false; } t.0.active = p; t.0.phase = Phase::Combat; t.0.combat(att); t.0.phase = Phase::Main2; t.0.settle() }

// ---- the repairs of round 2
#[test]
fn who_cant_lose_with_the_others_ways_to_lose() {
    // (a gift for good: round 4; "loses the game": round 3)
    let mut t = table(&["The Book of Exalted Deeds", "Angel's Grace", "Angel of Destiny"]);
    let b = on(&mut t, 0, "The Book of Exalted Deeds");
    on(&mut t, 0, "Serra Angel");
    lands(&mut t, 0, "Plains", 3);
    t.0.active = 0;
    use_it(&mut t, b, 0);
    (t.0.pl[0].poison, t.0.pl[0].life) = (10, -3);
    t.0.settle();
    assert!(t.0.pl[0].alive, "{}", log(&t));
    for grace in [false, true] {
        let mut t = table(&["Angel's Grace", "Angel of Destiny"]);
        let a = on(&mut t, 0, "Angel of Destiny");
        t.0.pl[0].life = 70;
        attack(&mut t, 0, &[(a, 1)]);
        if grace { cast(&mut t, 1, "Angel's Grace", 0) }
        end(&mut t, 0);
        assert_eq!(t.0.pl[1].alive, grace, "{}", log(&t));
    }
}
#[test]
fn abilities_go_in_order_of_time_whoever_takes_them() {
    let mut t = table(&["Tishana's Tidebinder", "Krenko, Mob Boss", "Levitation", "Rancor", "Gift of Tusks"]);
    on(&mut t, 1, "Levitation");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    t.0.refresh();
    assert!(has(&t, k, FLYING));
    hold(&mut t, 0, "Tishana's Tidebinder");
    lands(&mut t, 0, "Island", 3);
    for _ in 0..5 { on(&mut t, 1, "Goblin 1/1"); }
    t.0.active = 1;
    use_it(&mut t, k, 0);
    assert!(perm(&t, k).blank && !has(&t, k, FLYING), "what others gave before is gone, too: {}", log(&t));
    wear(&mut t, 1, "Rancor", k);
    assert!(has(&t, k, TRAMPLE), "what comes later counts");
    let x = one(&t, "Tishana's Tidebinder");
    kill(&mut t, x);
    t.0.refresh();
    assert!(!perm(&t, k).blank && has(&t, k, FLYING), "as long as it stays");
    // the converter's way of saying it
    let mut t = table(&["Levitation", "Rancor", "Gift of Tusks"]);
    on(&mut t, 1, "Levitation");
    let w = on(&mut t, 1, "Craw Wurm");
    wear(&mut t, 1, "Rancor", w);
    lands(&mut t, 0, "Island", 1);
    cast(&mut t, 0, "Gift of Tusks", 0);
    t.0.refresh();
    let m = perm(&t, w);
    // (Rancor's +2/+0 is no ability of the creature)
    assert_eq!((m.p, m.t, m.kw & (FLYING | TRAMPLE)), (5, 3, 0), "{}", log(&t));
}
#[test]
fn a_borrowed_praetor_turns_over_for_its_owner() {
    let mut t = table(&["Jin-Gitaxias", "Sorin of House Markov"]);
    let j = on(&mut t, 0, "Jin-Gitaxias");
    let i = at(&t, j);
    t.0.bf[i].ctrl = 1;
    for _ in 0..7 { hold(&mut t, 1, "Craw Wurm"); }
    lands(&mut t, 1, "Island", 4);
    t.0.active = 1;
    use_it(&mut t, j, 0);
    assert_eq!((there(&t, 0, "The Great Synthesis"), there(&t, 1, "The Great Synthesis")), (1, 0), "{}", log(&t));
}
#[test]
fn hanweir_is_seen_to_enter() {
    let mut t = table(&["Hanweir Battlements", "Hanweir Garrison"]);
    on(&mut t, 0, "Soul Warden");
    let b = on(&mut t, 0, "Hanweir Battlements");
    on(&mut t, 0, "Hanweir Garrison");
    lands(&mut t, 0, "Mountain", 5);
    let life = t.0.pl[0].life;
    use_it(&mut t, b, 1);
    assert_eq!((there(&t, 0, "Hanweir, the Writhing Township"), t.0.pl[0].life - life), (1, 1), "{}", log(&t));
}
#[test]
fn an_ability_paid_by_waterbending_leaves_what_makes_mana() {
    let mut t = table(&["Waterbender Ascension", "Paradise Mantle"]);
    let w = on(&mut t, 0, "Waterbender Ascension");
    let a = on(&mut t, 0, "Grizzly Bears");
    wear(&mut t, 0, "Paradise Mantle", a);
    on(&mut t, 0, "Serra Angel");
    lands(&mut t, 0, "Forest", 1);
    t.0.active = 0;
    // {4}: the Forest, the Bears for mana, the Mantle and the Angel by being tapped
    t.0.phase = Phase::Main1;
    let a = Action::Ability(w, 0, 0);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert!(t.0.bf.iter().filter(|m| m.id != w).all(|m| m.tapped), "{}", log(&t));
}
#[test]
fn equipment_of_the_later_rounds_is_worn() {
    for n in ["Thornbite Staff", "Andúril, Narsil Reforged", "Conformer Shuriken", "Pariah's Shield", "Mjölnir, Storm Hammer", "The Masamune"] {
        let mut t = table(&[n]);
        assert!(t.0.any.prized, "{n}");
        let (e, a) = (on(&mut t, 0, n), on(&mut t, 0, "Serra Angel"));
        lands(&mut t, 0, "Forest", 6);
        (t.0.active, t.0.phase) = (0, Phase::Main1);
        t.0.main_phase();
        assert_eq!(perm(&t, e).attached, a, "{n} {}", log(&t));
    }
}

// ---- one rule for what two sides had
#[test]
fn one_land_under_both_winters() {
    let mut t = table(&["Winter Orb", "Winter Moon", "Command Tower", "Planar Nexus"]);
    on(&mut t, 1, "Winter Orb");
    on(&mut t, 1, "Winter Moon");
    let of = [on(&mut t, 0, "Command Tower"), on(&mut t, 0, "Planar Nexus"), on(&mut t, 0, "Forest")];
    for x in of { let i = at(&t, x); t.0.bf[i].tapped = true }
    upkeep(&mut t, 0);
    assert_eq!(of.iter().filter(|&&x| !perm(&t, x).tapped).count(), 1, "{}", log(&t));
}
#[test]
fn a_teacher_and_a_master_of_ninjas() {
    // {2}{U}{B} for any creature card (Satoru), {1} less (the Silver-Fur Master)
    let mut t = table(&["Satoru Umezawa", "Silver-Fur Master"]);
    let f = hold(&mut t, 0, "Craw Wurm");
    let g = hold(&mut t, 0, "Silver-Fur Master");
    let cost = |t: &T, f: From, n: &str| t.0.ninja_cost(0, f, id(t, n)).map(|k| (k.g, k.c[1], k.c[2]));
    assert_eq!((cost(&t, f, "Craw Wurm"), cost(&t, g, "Silver-Fur Master")), (None, Some((0, 1, 1))));
    on(&mut t, 0, "Satoru Umezawa");
    assert_eq!(cost(&t, f, "Craw Wurm"), Some((2, 1, 1)));
    on(&mut t, 0, "Silver-Fur Master");
    assert_eq!(cost(&t, f, "Craw Wurm"), Some((1, 1, 1)));
}
#[test]
fn the_initiative_in_another_upkeep() {
    let mut t = table(&["Paradox Haze", "White Plume Adventurer"]);
    for q in 0..4 { let l = id(&t, "Forest"); t.0.pl[q].library = vec![l; 30] }
    enters(&mut t, 0, "White Plume Adventurer");
    enters(&mut t, 0, "Paradox Haze");
    let before = t.0.log.as_ref().unwrap().len();
    upkeep(&mut t, 0);
    let l = &t.0.log.as_ref().unwrap()[before..];
    assert_eq!((l.iter().filter(|x| x.contains("another upkeep")).count(), l.iter().filter(|x| x.contains("Undercity")).count()), (1, 2), "{}", l.join("\n"));
}
#[test]
fn scrying_and_surveilling_are_one_event_for_who_says_both() {
    let mut t = table(&["Matoya, Archon Elder", "Curate", "Opt"]);
    for q in 0..4 { let l = id(&t, "Forest"); t.0.pl[q].library = vec![l; 30] }
    on(&mut t, 0, "Matoya, Archon Elder");
    lands(&mut t, 0, "Island", 3);
    cast(&mut t, 0, "Opt", 0);
    assert_eq!(t.0.pl[0].hand.len(), 2, "{}", log(&t));
    cast(&mut t, 0, "Curate", 0);
    assert_eq!(t.0.pl[0].hand.len(), 4, "{}", log(&t));
}
#[test]
fn nothing_is_prevented_by_protection_either() {
    let mut t = table(&["Sunspine Lynx", "Silver Knight"]);
    let k = on(&mut t, 1, "Silver Knight");
    let x = on(&mut t, 0, "Sunspine Lynx");
    let v = t.0.view(at(&t, x));
    let i = at(&t, k);
    t.0.dmg_perm(i, 1, &v);
    assert_eq!(perm(&t, k).dmg, 1, "{}", log(&t));
}
#[test]
fn a_leyline_keeps_cards_out_of_what_was_milled() {
    let mut t = table(&["Leyline of the Void", "Zellix, Sanity Flayer"]);
    for q in 0..4 { let l = id(&t, "Grizzly Bears"); t.0.pl[q].library = vec![l; 30] }
    let l = id(&t, "Forest");
    t.0.pl[0].library = vec![l; 30];
    let z = on(&mut t, 0, "Zellix, Sanity Flayer");
    on(&mut t, 0, "Leyline of the Void");
    lands(&mut t, 0, "Swamp", 1);
    use_it(&mut t, z, 0);
    assert!(there(&t, 0, "Horror 1/1") == 0 && t.0.pl.iter().skip(1).any(|q| !q.gone.is_empty()), "exiled, not put into a graveyard: {}", log(&t));
}
#[test]
fn a_battle_is_no_planeswalker_for_round_three() {
    let mut t = table(&["Semester's End", "Invasion of Zendikar"]);
    let s = enters(&mut t, 0, "Invasion of Zendikar");
    let (n, q) = (perm(&t, s).charge, perm(&t, s).mark);
    assert!(n > 0 && q.is_some());
    // (what comes back "with a loyalty counter more if it is a planeswalker")
    t.0.flick(&[s], 0, false, false, 3);
    t.0.settle();
    let m = perm(&t, one(&t, "Invasion of Zendikar"));
    assert_eq!((m.charge, t.0.kinds_on(m).len()), (n, 1), "{}", log(&t));
}
#[test]
fn a_cipher_by_hand_goes_the_converters_way() {
    let mut t = table(&["Whispering Madness"]);
    for q in 0..4 { let l = id(&t, "Forest"); t.0.pl[q].library = vec![l; 30]; for _ in 0..2 { hold(&mut t, q as u8, "Craw Wurm"); } }
    let a = on(&mut t, 0, "Serra Angel");
    lands(&mut t, 0, "Swamp", 2);
    lands(&mut t, 0, "Island", 2);
    cast(&mut t, 0, "Whispering Madness", 0);
    assert_eq!(gone(&t, 0, "Whispering Madness"), 1, "{}", log(&t));
    attack(&mut t, 0, &[(a, 1)]);
    assert_eq!(t.0.log.as_ref().unwrap().iter().filter(|l| l.contains("encoded on")).count(), 1, "a copy isn't encoded: {}", log(&t));
    assert!(said(&t, "Whispering Madness (copy)"), "{}", log(&t));
}
#[test]
fn abilities_in_hand_for_less() {
    // (Zirda: {2} less, never below one mana)
    let mut t = table(&["Zirda, the Dawnwaker", "Craw Wurm"]);
    let c = id(&t, "Craw Wurm");
    let k: Cost = "{2}".to_string().try_into().unwrap();
    assert_eq!(t.0.cycle_cost(0, c, k).g, 2);
    on(&mut t, 0, "Zirda, the Dawnwaker");
    assert_eq!((t.0.cycle_cost(0, c, k).g, t.0.cycle_cost(1, c, k).g), (1, 2));
}
#[test]
fn a_kindred_spell_shares_a_type() {
    let mut t = table(&["Folk Hero", "Tarfire", "Goblin Guide", "Krenko, Mob Boss"]);
    let f = |w: &str| -> Filter { w.to_string().try_into().unwrap() };
    let g = on(&mut t, 0, "Goblin Guide");
    let v = t.0.card_view(id(&t, "Tarfire"), 0);
    let b = t.0.card_view(id(&t, "Grizzly Bears"), 0);
    let k = f("kindred");
    assert!(t.0.fits(&k, &v, 0, g) && !t.0.fits(&k, &b, 0, g));
}

// ---- what a last reader found, and cards of all sides together
#[test]
fn enchanted_by_an_aura_of_yours_whoever_attacks_with_it() {
    let mut t = table(&["Killian, Decisive Mentor", "Cryoshatter", "Pacifism"]);
    on(&mut t, 0, "Killian, Decisive Mentor");
    let (a, b) = (on(&mut t, 1, "Craw Wurm"), on(&mut t, 2, "Craw Wurm"));
    wear(&mut t, 0, "Pacifism", a);
    wear(&mut t, 1, "Pacifism", b);
    for (p, x, n) in [(2, b, 0), (1, a, 1)] {
        attack(&mut t, p, &[(x, 3)]);
        assert_eq!(t.0.pl[0].hand.len(), n, "{}", log(&t));
    }
}
#[test]
fn the_first_card_cycled_in_a_turn() {
    for before in [false, true] {
        let mut t = table(&["Valiant Rescuer", "Tranquil Thicket"]);
        if !before { on(&mut t, 0, "Valiant Rescuer"); }
        lands(&mut t, 0, "Forest", 2);
        (t.0.active, t.0.phase) = (0, Phase::Main1);
        for k in 0..2 {
            hold(&mut t, 0, "Tranquil Thicket");
            let k0 = t.0.pl[0].hand.len() - 1;
            t.0.act(0, Action::Cycle(k0));
            t.0.settle();
            if k == 0 && before { on(&mut t, 0, "Valiant Rescuer"); }
        }
        assert_eq!(there(&t, 0, "Human Soldier 1/1"), !before as usize, "{}", log(&t));
    }
}
#[test]
fn two_upkeeps_under_a_curse() {
    let mut t = table(&["Curse of Unbinding", "Paradox Haze"]);
    for n in ["Curse of Unbinding", "Paradox Haze"] { let c = on(&mut t, 0, n); let i = at(&t, c); t.0.bf[i].mark = Some(1) }
    for n in ["Forest", "Serra Angel", "Forest", "Forest", "Craw Wurm", "Forest"] { on_top(&mut t, 1, n) }
    upkeep(&mut t, 1);
    assert_eq!((there(&t, 0, "Craw Wurm"), there(&t, 0, "Serra Angel"), t.0.pl[1].gy.len()), (1, 1, 3), "{}", log(&t));
}
#[test]
fn counters_of_renown_and_what_they_set_off() {
    let mut t = table(&["Constable of the Realm", "Hardened Scales"]);
    let c = on(&mut t, 0, "Constable of the Realm");
    on(&mut t, 0, "Hardened Scales");
    let s = on(&mut t, 1, "Serra Angel");
    let i = at(&t, s);
    t.0.bf[i].tapped = true;
    attack(&mut t, 0, &[(c, 1)]);
    assert_eq!((perm(&t, c).counters, there(&t, 1, "Serra Angel")), (3, 0), "{}", log(&t));
    kill(&mut t, c);
    assert_eq!(there(&t, 1, "Serra Angel"), 1, "{}", log(&t));
}
#[test]
fn unearthed_and_lent_abilities() {
    let mut t = table(&["Canoptek Tomb Sentinel", "Guardian Scalelord"]);
    let s = enters(&mut t, 0, "Canoptek Tomb Sentinel");
    on(&mut t, 1, "Serra Angel");
    kill(&mut t, s);
    lands(&mut t, 0, "Forest", 7);
    (t.0.active, t.0.phase) = (0, Phase::Main1);
    let a = t.0.actions(0, false).into_iter().find(|x| matches!(x, Action::GyAbility(..))).expect("unearth");
    t.0.act(0, a);
    t.0.settle();
    assert_eq!(there(&t, 1, "Serra Angel"), 0, "{}", log(&t));
    // (a Wurm with the Dragon's abilities: seven power bring back a Wurm)
    let w = on(&mut t, 0, "Craw Wurm");
    bury(&mut t, 0, "Craw Wurm");
    let g = enters(&mut t, 0, "Guardian Scalelord");
    let to = if perm(&t, w).counters == 1 { w } else { g };
    attack(&mut t, 0, &[(to, 1)]);
    assert_eq!((there(&t, 0, "Craw Wurm"), has(&t, w, FLYING) || to == g), (2, true), "{}", log(&t));
}
#[test]
fn a_copied_prototype_at_full_speed() {
    let mut t = table(&["Mendicant Core, Guidelight", "Rust Goliath"]);
    let m = on(&mut t, 0, "Mendicant Core, Guidelight");
    lands(&mut t, 0, "Forest", 6);
    for _ in 0..4 {
        t.0.turn += 4;
        upkeep(&mut t, 0);
        attack(&mut t, 0, &[(m, 1)]);
    }
    t.0.pl[0].hand.clear();
    t.0.bf.iter_mut().for_each(|m| m.tapped = false);
    cast(&mut t, 0, "Rust Goliath", 1);
    let c = id(&t, "Rust Goliath");
    let mut of: Vec<_> = t.0.bf.iter().filter(|m| m.card == c).map(|m| (m.p, m.t)).collect();
    of.sort();
    assert_eq!(of, [(3, 5), (3, 5)], "{}", log(&t));
}
/// `words` leaves out what is empty and nothing else.
#[test]
fn brief_words_say_it_all() {
    let mut n = 0;
    for f in std::fs::read_dir("data/cards").unwrap().map(|f| f.unwrap().path()).chain([std::path::PathBuf::from("data/library/works.json")]) {
        let j: serde_json::Value = serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap();
        for v in ["cards", "tokens"].iter().filter_map(|s| j[s].as_object()).flat_map(|o| o.values()).map(|v| if v.is_array() { &v[6] } else { v }) {
            let Ok(r) = serde_json::from_value::<Rules>(v.clone()) else { continue };
            let said = |w: &str| -> std::collections::BTreeSet<String> {
                let id = w.split(|c: char| !c.is_alphanumeric() && c != '_').filter(|x| x.starts_with(|c: char| c.is_uppercase()) && !["None", "Rules"].contains(x)).map(String::from);
                id.chain(w.match_indices(": true").map(|(k, _)| w[..k].rsplit(|c: char| !c.is_alphanumeric() && c != '_').next().unwrap().to_string())).collect()
            };
            assert_eq!(said(&format!("{r:?}")), said(&crate::db::words(&r)));
            n += 1;
        }
    }
    assert!(n > 20_000);
}
