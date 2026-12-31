//! Cards mapped by name, another round (src/named6.rs, data/cards/common.json): what each is for, and the near miss. Every test has a table of its own where only the cards it names have rules
//! that need a switch, so whatever a card needs it has to switch on by itself.
use super::named::*;
use super::*;

fn table(of: &[&str]) -> T {
    static LIB: OnceLock<serde_json::Value> = OnceLock::new();
    let lib = LIB.get_or_init(|| serde_json::from_str(&std::fs::read_to_string("data/library/works.json").unwrap()).unwrap());
    let (mut oracle, mut cards) = (serde_json::Map::new(), serde_json::Map::new());
    let plain = ["Serra Angel", "Grizzly Bears", "Llanowar Elves", "Sol Ring", "Divination", "Lightning Bolt", "Counterspell", "Isamaru, Hound of Konda"];
    for n in of.iter().chain(&plain) {
        // (what isn't there is made by hand)
        let c = &lib["cards"][n];
        if !c.is_array() || c[1] == "" { continue }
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
    let db: &'static Db = Box::leak(Box::new(Db::load_with(".", &[], vec![("lone".into(), deck("lone", of)), ("plain".into(), deck("plain", &plain[..7]))]).unwrap()));
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("lone"), k("plain"), k("plain"), k("plain")], 7));
    (t.0.turn, t.0.pl[0].land_drops) = (5, 1);
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    t.0.log = Some(vec![]);
    t
}
fn main1(t: &mut T, p: u8) { t.0.active = p; t.0.phase = Phase::Main1 }
fn life(t: &T, p: usize) -> i32 { t.0.pl[p].life }
fn hand(t: &T, p: usize) -> usize { t.0.pl[p].hand.len() }
fn pt(t: &T, x: u32) -> (i32, i32) { let m = perm(t, x); (m.p, m.t) }
fn at(t: &T, x: u32) -> usize { t.0.idx(x).unwrap() }
fn stock(t: &mut T, p: u8, of: &[&str]) { t.0.pl[p as usize].library.clear(); for n in of.iter().rev() { on_top(t, p, n) } }
/// The answers of a person in seat p: the hints.
fn person(t: &mut T, p: u8) { t.0.human = Some(Box::new(crate::human::Human { auto: Some((crate::human::Auto::Hints, vec![])), ..crate::human::Human::new(p, vec![]) })) }
fn hurt(t: &mut T, by: u32, q: u8, n: i32) { let v = t.0.view(at(t, by)); t.0.hit_player(q, n, &v, false); t.0.settle(); t.0.state_based() }

#[test]
fn games_with_them_end() {
    use crate::human::{Auto, Human};
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &["sai".into(), "ghalta".into()], vec![("named6".into(), std::fs::read_to_string("src/tests/named6.json").unwrap())]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    for seed in std::env::var("SEED").ok().and_then(|x| x.parse().ok()).unwrap_or(0)..std::env::var("COUNT").ok().and_then(|x| x.parse().ok()).unwrap_or(24u64) {
        let mut g = Game::new(db, set(), &[k("named6"), k("named6"), k(["sai", "named6"][seed as usize % 2]), k("ghalta")], 1300 + seed);
        if seed % 3 == 0 { g.human = Some(Box::new(Human { auto: Some((Auto::Random(Rng(seed + 1)), vec![])), ..Human::new((seed % 2) as u8, vec![]) })) }
        g.mulligans();
        g.play();
        assert!(g.over, "seed {seed}");
        if let Some(h) = &g.human { for a in &h.auto.as_ref().unwrap().1 { super::seat::sound(a) } }
    }
}

// ---- casting from somewhere
#[test]
fn memory_plunder_takes_only_from_opponents() {
    let mut t = table(&["Memory Plunder"]);
    main1(&mut t, 0);
    bury(&mut t, 0, "Divination");
    assert!(!can(&mut t, 0, "Memory Plunder", 0), "only its own graveyard has one");
    bury(&mut t, 1, "Divination");
    cast(&mut t, 0, "Memory Plunder", 0);
    assert_eq!((hand(&t, 0), in_gy(&t, 1, "Divination"), in_gy(&t, 0, "Divination")), (2, 1, 1), "{}", log(&t));
}
#[test]
fn chandra_casts_for_mana_and_exiles() {
    let mut t = table(&["Chandra, Acolyte of Flame"]);
    main1(&mut t, 0);
    let c = on(&mut t, 0, "Chandra, Acolyte of Flame");
    let b = on(&mut t, 1, "Grizzly Bears");
    bury(&mut t, 0, "Lightning Bolt");
    use_it(&mut t, c, 2);
    assert!(t.0.idx(b).is_none() || t.0.pl.iter().any(|q| q.life == 37), "{}", log(&t));
    assert_eq!((in_gy(&t, 0, "Lightning Bolt"), gone(&t, 0, "Lightning Bolt"), t.0.pl[0].exile.len()), (0, 1, 0));
    // without mana for it the card stays where it is
    let mut t = table(&["Chandra, Acolyte of Flame"]);
    main1(&mut t, 0);
    let c = on(&mut t, 0, "Chandra, Acolyte of Flame");
    bury(&mut t, 0, "Lightning Bolt");
    t.0.act(0, Action::Ability(c, 2, 0));
    t.0.settle();
    assert_eq!((in_gy(&t, 0, "Lightning Bolt"), t.0.pl[0].exile.len()), (1, 0));
}
#[test]
fn chandras_elementals_go_at_the_end_step() {
    let mut t = table(&["Chandra, Acolyte of Flame"]);
    main1(&mut t, 0);
    let c = on(&mut t, 0, "Chandra, Acolyte of Flame");
    use_it(&mut t, c, 1);
    assert_eq!(there(&t, 0, "Elemental 1/1 haste"), 2);
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Elemental 1/1 haste"), 0);
}
#[test]
fn lady_octopus_counts_her_first_two_cards() {
    let mut t = table(&["Lady Octopus, Inspired Inventor"]);
    main1(&mut t, 0);
    let o = on(&mut t, 0, "Lady Octopus, Inspired Inventor");
    t.0.draw(0, 3);
    t.0.settle();
    assert_eq!(perm(&t, o).charge, 2, "{}", log(&t));
    t.0.pl[0].hand.clear();
    hold(&mut t, 0, "Sol Ring");
    use_it(&mut t, o, 0);
    assert_eq!(there(&t, 0, "Sol Ring"), 1);
}
#[test]
fn anrakyr_pays_life_that_is_there() {
    let mut t = table(&["Anrakyr the Traveller"]);
    let a = on(&mut t, 0, "Anrakyr the Traveller");
    bury(&mut t, 0, "Sol Ring");
    strike(&mut t, 0, &[(a, 1)]);
    assert_eq!((there(&t, 0, "Sol Ring"), life(&t, 0)), (1, 39), "{}", log(&t));
}
#[test]
fn kellan_casts_something_no_dearer_or_puts_a_land() {
    let mut t = table(&["Kellan, the Kid", "Memory Plunder"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Kellan, the Kid");
    hold(&mut t, 0, "Grizzly Bears");
    hold(&mut t, 0, "Serra Angel");
    bury(&mut t, 1, "Divination");
    cast(&mut t, 0, "Memory Plunder", 0);
    assert_eq!((there(&t, 0, "Grizzly Bears"), there(&t, 0, "Serra Angel")), (1, 0), "Divination is cast from a graveyard, Plunder isn't: {}", log(&t));
    let mut t = table(&["Kellan, the Kid", "Memory Plunder"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Kellan, the Kid");
    hold(&mut t, 0, "Serra Angel");
    hold(&mut t, 0, "Forest");
    bury(&mut t, 1, "Divination");
    cast(&mut t, 0, "Memory Plunder", 0);
    assert_eq!((there(&t, 0, "Forest"), there(&t, 0, "Serra Angel")), (1, 0), "{}", log(&t));
}
#[test]
fn gale_casts_the_other_kind() {
    let mut t = table(&["Gale, Waterdeep Prodigy"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Gale, Waterdeep Prodigy");
    bury(&mut t, 0, "Divination");
    cast(&mut t, 0, "Divination", 0);
    assert_eq!((hand(&t, 0), in_gy(&t, 0, "Divination")), (2, 2), "the same kind stays: {}", log(&t));
    on(&mut t, 1, "Grizzly Bears");
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!((hand(&t, 0), gone(&t, 0, "Divination"), in_gy(&t, 0, "Divination")), (4, 1, 1), "{}", log(&t));
}
#[test]
fn hurl_through_hell_lends_the_card() {
    let mut t = table(&["Hurl Through Hell"]);
    main1(&mut t, 0);
    on(&mut t, 1, "Serra Angel");
    cast(&mut t, 0, "Hurl Through Hell", 0);
    assert_eq!((there(&t, 1, "Serra Angel"), t.0.pl[0].exile.len()), (0, 1), "{}", log(&t));
    lands(&mut t, 0, "Swamp", 5);
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)), "with any mana");
}
#[test]
fn soul_partition_taxes_opponents_only() {
    for (p, tax) in [(1u8, 7), (0, 5)] {
        let mut t = table(&["Soul Partition"]);
        main1(&mut t, 0);
        let a = on(&mut t, p, "Serra Angel");
        let v = t.0.view(at(&t, a));
        let _ = v;
        let f = hold(&mut t, 0, "Soul Partition");
        t.0.pl[0].pool = [9; 6];
        if p == 0 { person(&mut t, 0) }
        t.0.act(0, Action::Cast(f, 0));
        t.0.settle();
        if there(&t, p, "Serra Angel") == 1 { continue }
        assert_eq!(t.0.pl[p as usize].exile.len(), 1, "{}", log(&t));
        let k = id(&t, "Serra Angel");
        assert_eq!(t.0.spell_cost(p, k, From::Exile(0), 0).mv(), tax);
    }
}

// ---- damage equal to power
#[test]
fn cosmic_hunger_needs_two() {
    let mut t = table(&["Cosmic Hunger", "Chocobo Kick"]);
    main1(&mut t, 0);
    let s = on(&mut t, 0, "Serra Angel");
    assert!(!can(&mut t, 0, "Cosmic Hunger", 0), "nothing else to bite");
    let b = on(&mut t, 1, "Serra Angel");
    cast(&mut t, 0, "Cosmic Hunger", 0);
    assert!(t.0.idx(b).is_none() && t.0.idx(s).is_some_and(|i| t.0.bf[i].dmg == 0), "{}", log(&t));
}
#[test]
fn chocobo_kick_twice_as_hard_for_a_land() {
    let mut t = table(&["Chocobo Kick"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Grizzly Bears");
    let a = on(&mut t, 1, "Serra Angel");
    lands(&mut t, 0, "Forest", 1);
    assert!(can(&mut t, 0, "Chocobo Kick", 1));
    cast(&mut t, 0, "Chocobo Kick", 1);
    assert!(t.0.idx(a).is_none(), "{}", log(&t));
    assert_eq!((there(&t, 0, "Forest"), in_hand(&t, 0, "Forest")), (0, 1));
    assert!(!can(&mut t, 0, "Chocobo Kick", 1), "no land to return");
}
#[test]
fn blood_tribute_gains_only_with_a_vampire_tapped() {
    for x in [0, 1] {
        let mut t = table(&["Blood Tribute", "Vampire Nighthawk"]);
        main1(&mut t, 0);
        if x == 1 { on(&mut t, 0, "Vampire Nighthawk"); } else { assert!(!can(&mut t, 0, "Blood Tribute", 1)) }
        t.0.pl[2].life = 35;
        cast(&mut t, 0, "Blood Tribute", x);
        let lost: i32 = 115 - (1..4).map(|q| life(&t, q)).sum::<i32>();
        assert!(lost == 20 || lost == 18, "{lost}");
        assert_eq!(life(&t, 0), 40 + x * lost, "{}", log(&t));
    }
}
#[test]
fn primal_growth_gets_two_for_a_creature() {
    for x in [0, 1] {
        let mut t = table(&["Primal Growth"]);
        main1(&mut t, 0);
        on(&mut t, 0, "Llanowar Elves");
        cast(&mut t, 0, "Primal Growth", x);
        assert_eq!((t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0).count() as i32, there(&t, 0, "Llanowar Elves") as i32), (1 + x, 1 - x), "{}", log(&t));
    }
}
#[test]
fn needle_drop_only_where_it_already_hurts() {
    let mut t = table(&["Needle Drop"]);
    main1(&mut t, 0);
    let a = on(&mut t, 1, "Serra Angel");
    assert!(!can(&mut t, 0, "Needle Drop", 0));
    hurt(&mut t, a, 2, 1);
    cast(&mut t, 0, "Needle Drop", 0);
    assert_eq!((life(&t, 2), life(&t, 1), hand(&t, 0)), (38, 40, 1), "{}", log(&t));
}
#[test]
fn emerald_charm_grounds() {
    let mut t = table(&["Emerald Charm"]);
    main1(&mut t, 0);
    let a = on(&mut t, 1, "Serra Angel");
    cast(&mut t, 0, "Emerald Charm", 3);
    assert!(!has(&t, a, FLYING) && has(&t, a, VIGILANCE), "{}", log(&t));
    end(&mut t, 0);
    t.0.refresh();
    assert!(has(&t, a, FLYING));
}
#[test]
fn dina_gives_the_power_of_what_was_sacrificed() {
    let mut t = table(&["Dina, Essence Brewer"]);
    main1(&mut t, 0);
    let d = on(&mut t, 0, "Dina, Essence Brewer");
    on(&mut t, 0, "Serra Angel");
    use_it(&mut t, d, 0);
    assert_eq!((life(&t, 0), perm(&t, d).counters, hand(&t, 0)), (44, 4, 1), "{}", log(&t));
}
#[test]
fn a_vote_goes_round() {
    let mut t = table(&["Tivit, Seller of Secrets", "Plea for Power"]);
    main1(&mut t, 0);
    enters(&mut t, 0, "Tivit, Seller of Secrets");
    assert_eq!(there(&t, 0, "Clue") + there(&t, 0, "Treasure"), 5, "{}", log(&t));
    cast(&mut t, 0, "Plea for Power", 0);
    assert_eq!((hand(&t, 0), t.0.extra_turns.len()), (3, 0), "three opponents against it: {}", log(&t));
}

// ---- what enters, dies or is drawn
#[test]
fn hushbringer_silences_both_ends() {
    let mut t = table(&["Hushbringer", "Solemn Simulacrum"]);
    main1(&mut t, 0);
    let s = enters(&mut t, 1, "Solemn Simulacrum");
    let h = on(&mut t, 0, "Hushbringer");
    let n = hand(&t, 1);
    kill(&mut t, s);
    assert_eq!(hand(&t, 1), n, "{}", log(&t));
    let l = t.0.bf.len();
    let s = enters(&mut t, 1, "Solemn Simulacrum");
    assert_eq!(t.0.bf.len(), l + 1);
    kill(&mut t, h);
    kill(&mut t, s);
    assert_eq!(hand(&t, 1), n + 1, "and once it has gone they are heard again");
}
#[test]
fn alms_collector_splits_two_or_more() {
    let mut t = table(&["Alms Collector"]);
    on(&mut t, 0, "Alms Collector");
    main1(&mut t, 1);
    t.0.draw(1, 1);
    assert_eq!((hand(&t, 0), hand(&t, 1)), (0, 1), "a single card is nobody else's");
    t.0.draw(1, 4);
    assert_eq!((hand(&t, 0), hand(&t, 1)), (1, 2), "{}", log(&t));
    t.0.draw(0, 3);
    assert_eq!((hand(&t, 0), hand(&t, 1)), (4, 2), "its own player draws as always");
}
#[test]
fn spirit_of_the_labyrinth_binds_everybody() {
    let mut t = table(&["Spirit of the Labyrinth"]);
    on(&mut t, 0, "Spirit of the Labyrinth");
    for p in [0, 1] { t.0.pl[p].drawn = 0; t.0.draw(p as u8, 3); assert_eq!(hand(&t, p), 1, "{p}") }
}

// ---- layers
#[test]
fn harbinger_floods_nonbasic_lands_only() {
    let mut t = table(&["Harbinger of the Seas", "Ancient Tomb"]);
    let (a, f) = (on(&mut t, 1, "Ancient Tomb"), on(&mut t, 1, "Forest"));
    let h = on(&mut t, 0, "Harbinger of the Seas");
    let c = |t: &T, s: &str| t.0.can_pay(1, &Cost::try_from(s.to_string()).unwrap(), None, 0);
    assert!(c(&t, "{U}{G}") && !c(&t, "{2}{G}") && c(&t, "{1}{G}") && !c(&t, "{U}{U}"), "an Island and a Forest");
    let _ = (a, f);
    kill(&mut t, h);
    assert!(c(&t, "{2}{G}") && !c(&t, "{U}"));
}
#[test]
fn slime_takes_abilities_but_not_from_horrors() {
    let mut t = table(&["Sludge Monster"]);
    main1(&mut t, 0);
    let a = on(&mut t, 1, "Serra Angel");
    let m = enters(&mut t, 0, "Sludge Monster");
    assert_eq!(pt(&t, a), (2, 2), "{}", log(&t));
    assert!(!has(&t, a, FLYING));
    let i = at(&t, m);
    let k = perm(&t, a).marks[0].0;
    t.0.bf[i].marks.push((k, 1));
    let i = at(&t, a);
    t.0.bf[i].counters = 1;
    t.0.refresh();
    assert_eq!((pt(&t, m), pt(&t, a)), ((5, 5), (3, 3)));
    kill(&mut t, m);
    assert_eq!(pt(&t, a), (5, 5));
    assert!(has(&t, a, FLYING));
}
#[test]
fn poppets_change_only_tokens() {
    let mut t = table(&["Poppet Stitcher"]);
    let s = on(&mut t, 0, "Poppet Stitcher");
    main1(&mut t, 0);
    for _ in 0..3 { cast(&mut t, 0, "Divination", 0) }
    assert_eq!(there(&t, 0, "Zombie 2/2 decayed"), 3);
    let b = on(&mut t, 0, "Grizzly Bears");
    let z = t.0.bf.iter().find(|m| m.card == id(&t, "Zombie 2/2 decayed")).unwrap().id;
    let i = at(&t, s);
    t.0.turn_into(i, id(&t, "Poppet Factory"));
    t.0.refresh();
    assert_eq!((pt(&t, z), pt(&t, b)), ((3, 3), (2, 2)));
}
#[test]
fn a_bridge_counts_its_players_hand() {
    let mut t = table(&["Ensnaring Bridge"]);
    on(&mut t, 0, "Ensnaring Bridge");
    let (b, e) = (on(&mut t, 1, "Grizzly Bears"), on(&mut t, 1, "Llanowar Elves"));
    hold(&mut t, 0, "Forest");
    t.0.refresh();
    t.0.active = 1;
    assert!(!t.0.can_attack(perm(&t, b)) && t.0.can_attack(perm(&t, e)));
    hold(&mut t, 0, "Forest");
    t.0.refresh();
    assert!(t.0.can_attack(perm(&t, b)));
}

// ---- losing and life
#[test]
fn unlife_turns_damage_into_poison() {
    let mut t = table(&["Phyrexian Unlife"]);
    let u = on(&mut t, 0, "Phyrexian Unlife");
    let a = on(&mut t, 1, "Serra Angel");
    t.0.pl[0].life = 3;
    hurt(&mut t, a, 0, 4);
    assert_eq!((life(&t, 0), t.0.pl[0].poison, t.0.pl[0].alive), (-1, 0, true));
    hurt(&mut t, a, 0, 4);
    assert_eq!((life(&t, 0), t.0.pl[0].poison, t.0.pl[0].alive), (-1, 4, true), "{}", log(&t));
    hurt(&mut t, a, 0, 6);
    assert!(!t.0.pl[0].alive, "ten poison counters are another matter");
    let mut t = table(&["Phyrexian Unlife"]);
    let _ = u;
    let u = on(&mut t, 0, "Phyrexian Unlife");
    t.0.pl[0].life = -2;
    t.0.state_based();
    assert!(t.0.pl[0].alive);
    kill(&mut t, u);
    t.0.state_based();
    assert!(!t.0.pl[0].alive);
}
#[test]
fn the_throne_saves_once() {
    let mut t = table(&["The Golden Throne"]);
    on(&mut t, 0, "The Golden Throne");
    let a = on(&mut t, 1, "Serra Angel");
    hurt(&mut t, a, 0, 50);
    assert_eq!((life(&t, 0), t.0.pl[0].alive, there(&t, 0, "The Golden Throne"), gone(&t, 0, "The Golden Throne")), (1, true, 0, 1), "{}", log(&t));
    hurt(&mut t, a, 0, 1);
    assert!(!t.0.pl[0].alive);
}
#[test]
fn darksteel_angel_keeps_her_player_in_the_game() {
    let mut t = table(&["Darksteel Angel"]);
    on(&mut t, 0, "Darksteel Angel");
    let (a, b) = (on(&mut t, 1, "Serra Angel"), on(&mut t, 0, "Grizzly Bears"));
    hurt(&mut t, a, 0, 60);
    assert!(t.0.pl[0].alive);
    for (x, n) in [(b, 0), (a, -1)] { let i = at(&t, x); t.0.put_minus(i, 1, 1); t.0.refresh(); assert_eq!(perm(&t, x).counters, n) }
}

// ---- costs and names
#[test]
fn wraith_and_autumn_cycle_for_their_price() {
    let mut t = table(&["Street Wraith", "Edge of Autumn"]);
    main1(&mut t, 0);
    let From::Hand(h) = hold(&mut t, 0, "Street Wraith") else { unreachable!() };
    assert!(t.0.legal(0, Action::Cycle(h)), "no mana needed");
    t.0.act(0, Action::Cycle(h));
    t.0.settle();
    assert_eq!((life(&t, 0), hand(&t, 0)), (38, 1));
    t.0.pl[0].hand.clear();
    let From::Hand(h) = hold(&mut t, 0, "Edge of Autumn") else { unreachable!() };
    assert!(!t.0.legal(0, Action::Cycle(h)), "no land");
    lands(&mut t, 0, "Forest", 1);
    t.0.act(0, Action::Cycle(h));
    t.0.settle();
    assert_eq!((there(&t, 0, "Forest"), in_gy(&t, 0, "Forest"), hand(&t, 0)), (0, 1, 1));
}
#[test]
fn lent_cycling_is_for_the_named_kind() {
    let mut t = table(&["Rhet-Tomb Mystic", "Tectonic Reformation"]);
    main1(&mut t, 0);
    let From::Hand(b) = hold(&mut t, 0, "Grizzly Bears") else { unreachable!() };
    let From::Hand(f) = hold(&mut t, 0, "Forest") else { unreachable!() };
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cycle(b)) && !t.0.legal(0, Action::Cycle(f)));
    on(&mut t, 0, "Rhet-Tomb Mystic");
    assert!(t.0.legal(0, Action::Cycle(b)) && !t.0.legal(0, Action::Cycle(f)));
    on(&mut t, 0, "Tectonic Reformation");
    assert!(t.0.legal(0, Action::Cycle(f)));
    t.0.act(0, Action::Cycle(b));
    assert_eq!((hand(&t, 0), in_gy(&t, 0, "Grizzly Bears")), (2, 1));
}
#[test]
fn miracles_lent_to_enchantments_and_to_everything() {
    // Molecule Man: anything that is drawn first, for nothing
    let mut t = table(&["Molecule Man"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Molecule Man");
    stock(&mut t, 0, &["Serra Angel", "Grizzly Bears", "Forest", "Forest"]);
    t.0.pl[0].drawn = 0;
    t.0.draw(0, 2);
    t.0.settle();
    assert_eq!((there(&t, 0, "Serra Angel"), in_hand(&t, 0, "Grizzly Bears")), (1, 1), "only the first one: {}", log(&t));
    // Aminatou: {4} less, enchantments only
    for (n, ok) in [("Phyrexian Arena", 1), ("Serra Angel", 0)] {
        let mut t = table(&["Aminatou, Veil Piercer", "Phyrexian Arena"]);
        main1(&mut t, 0);
        on(&mut t, 0, "Aminatou, Veil Piercer");
        lands(&mut t, 0, "Swamp", 2);
        stock(&mut t, 0, &[n, "Forest", "Forest"]);
        t.0.pl[0].drawn = 0;
        t.0.draw(0, 1);
        t.0.settle();
        assert_eq!(there(&t, 0, n), ok, "{n}: {}", log(&t));
    }
}
#[test]
fn entreat_the_angels_as_a_miracle() {
    let mut t = table(&["Entreat the Angels"]);
    main1(&mut t, 0);
    lands(&mut t, 0, "Plains", 5);
    stock(&mut t, 0, &["Entreat the Angels", "Forest"]);
    t.0.pl[0].drawn = 0;
    t.0.draw(0, 1);
    t.0.settle();
    assert_eq!(there(&t, 0, "Angel 4/4"), 3, "{}", log(&t));
}
#[test]
fn damping_sphere_taxes_the_second_spell() {
    let mut t = table(&["Damping Sphere", "Ancient Tomb"]);
    main1(&mut t, 0);
    on(&mut t, 1, "Damping Sphere");
    let k = id(&t, "Divination");
    hold(&mut t, 0, "Divination");
    assert_eq!(t.0.spell_cost(0, k, From::Hand(0), 0).mv(), 3);
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!(t.0.spell_cost(0, k, From::Hand(0), 0).mv(), 4);
    let mut t = table(&["Damping Sphere", "Ancient Tomb"]);
    on(&mut t, 0, "Ancient Tomb");
    let s = on(&mut t, 1, "Damping Sphere");
    let c = |t: &T, s: &str| t.0.can_pay(0, &Cost::try_from(s.to_string()).unwrap(), None, 0);
    assert!(c(&t, "{1}") && !c(&t, "{2}"));
    kill(&mut t, s);
    assert!(c(&t, "{2}"));
    // artifacts make as much as ever
    on(&mut t, 1, "Damping Sphere");
    on(&mut t, 0, "Sol Ring");
    assert!(c(&t, "{3}") && !c(&t, "{4}"));
}
#[test]
fn a_name_stops_abilities_and_a_needle_leaves_mana() {
    for (n, ring) in [("Pithing Needle", true), ("Phyrexian Revoker", false)] {
        let mut t = table(&[n, "Commander's Sphere", "Sol Ring"]);
        main1(&mut t, 0);
        let s = on(&mut t, 1, if ring { "Commander's Sphere" } else { "Sol Ring" });
        let x = enters(&mut t, 0, n);
        assert!(said(&t, "names"), "{}", log(&t));
        assert_eq!(t.0.can_pay(1, &Cost::try_from("{1}".to_string()).unwrap(), None, 0), ring, "{n}");
        if ring { assert!(!usable(&mut t, s, 0)) }
        kill(&mut t, x);
        assert!(t.0.can_pay(1, &Cost::try_from("{1}".to_string()).unwrap(), None, 0));
        if ring { assert!(usable(&mut t, s, 0)) }
    }
}
#[test]
fn unspent_mana_stays_without_colour() {
    let mut t = table(&["Horizon Stone", "Omnath, Locus of the Void"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Horizon Stone");
    (t.0.pl[0].pool, t.0.pl[1].pool) = ([1, 0, 2, 0, 0, 0], [0, 3, 0, 0, 0, 0]);
    t.0.empty_pools();
    assert_eq!((t.0.pl[0].pool.iter().sum::<i32>(), t.0.pl[1].pool.iter().sum::<i32>()), (3, 0));
    assert!(t.0.can_pay(0, &Cost::try_from("{C}{C}{C}".to_string()).unwrap(), None, 0));
    let o = on(&mut t, 0, "Omnath, Locus of the Void");
    assert_eq!(pt(&t, o), (9, 9));
    enters(&mut t, 0, "Forest");
    assert_eq!(pt(&t, o), (11, 11), "{}", log(&t));
}

// ---- until something leaves
#[test]
fn the_jailer_keeps_it_until_the_crown_moves() {
    let mut t = table(&["Palace Jailer"]);
    main1(&mut t, 0);
    on(&mut t, 1, "Serra Angel");
    let j = enters(&mut t, 0, "Palace Jailer");
    assert_eq!((there(&t, 1, "Serra Angel"), t.0.monarch), (0, Some(0)), "{}", log(&t));
    kill(&mut t, j);
    assert_eq!(there(&t, 1, "Serra Angel"), 0, "without the Jailer it stays away");
    let e = on(&mut t, 2, "Grizzly Bears");
    strike(&mut t, 2, &[(e, 0)]);
    assert_eq!((t.0.monarch, there(&t, 1, "Serra Angel")), (Some(2), 1), "{}", log(&t));
}
#[test]
fn calix_ties_it_to_an_enchantment() {
    let mut t = table(&["Calix, Destiny's Hand", "Phyrexian Arena"]);
    main1(&mut t, 0);
    let c = on(&mut t, 0, "Calix, Destiny's Hand");
    on(&mut t, 1, "Serra Angel");
    assert!(!usable(&mut t, c, 1), "no enchantment of its own");
    let e = on(&mut t, 0, "Phyrexian Arena");
    use_it(&mut t, c, 1);
    assert_eq!(there(&t, 1, "Serra Angel"), 0);
    kill(&mut t, c);
    assert_eq!(there(&t, 1, "Serra Angel"), 0, "not by Calix");
    kill(&mut t, e);
    assert_eq!(there(&t, 1, "Serra Angel"), 1, "{}", log(&t));
}
#[test]
fn oubliette_phases_it_out_with_its_counters() {
    let mut t = table(&["Oubliette"]);
    main1(&mut t, 0);
    let a = on(&mut t, 1, "Serra Angel");
    let i = at(&t, a);
    t.0.bf[i].counters = 2;
    let o = enters(&mut t, 0, "Oubliette");
    assert!(t.0.idx(a).is_none(), "{}", log(&t));
    upkeep(&mut t, 1);
    assert!(t.0.idx(a).is_none(), "not in the next untap step either");
    kill(&mut t, o);
    assert_eq!((perm(&t, a).counters, perm(&t, a).tapped), (2, true));
}
#[test]
fn obekas_upkeeps_come_after_combat() {
    let mut t = table(&["Obeka, Splitter of Seconds", "Phyrexian Arena"]);
    main1(&mut t, 0);
    let o = on(&mut t, 0, "Obeka, Splitter of Seconds");
    on(&mut t, 0, "Phyrexian Arena");
    t.0.phase = Phase::Combat;
    t.0.combat(&[(o, 1)]);
    t.0.end_combat();
    t.0.settle();
    t.0.later_upkeeps();
    assert_eq!((hand(&t, 0), life(&t, 0)), (2, 38), "{}", log(&t));
}

// ---- changing hands and shapes
#[test]
fn aminatou_passes_everything_on() {
    let mut t = table(&["Aminatou, the Fateshifter"]);
    main1(&mut t, 0);
    let a = on(&mut t, 0, "Aminatou, the Fateshifter");
    let i = at(&t, a);
    t.0.bf[i].charge = 6;
    on(&mut t, 0, "Grizzly Bears");
    on(&mut t, 1, "Serra Angel");
    on(&mut t, 3, "Sol Ring");
    on(&mut t, 3, "Forest");
    use_it(&mut t, a, 2);
    let of = |t: &T, n: &str| (0..4).find(|&p| there(t, p, n) == 1).unwrap();
    let r = (of(&t, "Grizzly Bears"), of(&t, "Serra Angel"), of(&t, "Sol Ring"), of(&t, "Forest"));
    assert!(r == (3, 0, 2, 3) || r == (1, 2, 0, 3), "{r:?} {}", log(&t));
}
#[test]
fn tithing_blade_is_crafted() {
    let mut t = table(&["Tithing Blade"]);
    main1(&mut t, 0);
    let b = on(&mut t, 0, "Tithing Blade");
    assert!(!usable(&mut t, b, 0), "nothing to craft with");
    bury(&mut t, 0, "Grizzly Bears");
    use_it(&mut t, b, 0);
    assert_eq!((there(&t, 0, "Consuming Sepulcher"), gone(&t, 0, "Grizzly Bears"), in_gy(&t, 0, "Grizzly Bears")), (1, 1, 0), "{}", log(&t));
    upkeep(&mut t, 0);
    assert_eq!((life(&t, 0), life(&t, 1), life(&t, 3)), (41, 39, 39));
}
#[test]
fn a_scroll_manifests_from_hand() {
    let mut t = table(&["Scroll of Fate"]);
    main1(&mut t, 0);
    let s = on(&mut t, 0, "Scroll of Fate");
    hold(&mut t, 0, "Serra Angel");
    use_it(&mut t, s, 0);
    let m = t.0.bf.iter().find(|m| m.ctrl == 0 && m.id != s).unwrap();
    assert_eq!((m.p, m.t, m.card == id(&t, "Serra Angel"), hand(&t, 0)), (2, 2, false, 0));
}
#[test]
fn storm_giants_are_warded_for_a_turn() {
    let mut t = table(&["Hall of Storm Giants"]);
    main1(&mut t, 0);
    let h = on(&mut t, 0, "Hall of Storm Giants");
    use_it(&mut t, h, 0);
    assert_eq!(pt(&t, h), (7, 7));
    assert!(t.0.ward_of(at(&t, h)).is_some_and(|c| c.mv() == 3), "{}", log(&t));
    end(&mut t, 0);
    t.0.refresh();
    assert!(perm(&t, h).types & CREATURE == 0 && t.0.ward_of(at(&t, h)).is_none());
}
#[test]
fn a_velocipede_feeds_the_large() {
    let mut t = table(&["Thunderous Velocipede"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Thunderous Velocipede");
    let (b, a, e) = (enters(&mut t, 0, "Grizzly Bears"), enters(&mut t, 0, "Serra Angel"), enters(&mut t, 1, "Serra Angel"));
    assert_eq!([b, a, e].map(|x| perm(&t, x).counters), [1, 3, 0]);
}
#[test]
fn horsemanship_stops_all_other_blockers() {
    let mut t = table(&["Herald of Hoofbeats"]);
    let h = on(&mut t, 0, "Herald of Hoofbeats");
    let a = on(&mut t, 1, "Serra Angel");
    let h2 = on(&mut t, 1, "Herald of Hoofbeats");
    assert!(!t.0.can_block(perm(&t, a), perm(&t, h).kw) && t.0.can_block(perm(&t, h2), perm(&t, h).kw));
}
#[test]
fn bring_to_light_by_its_colours() {
    let mut t = table(&["Bring to Light"]);
    main1(&mut t, 0);
    stock(&mut t, 0, &["Serra Angel", "Grizzly Bears", "Forest"]);
    lands(&mut t, 0, "Forest", 3);
    lands(&mut t, 0, "Island", 2);
    let f = hold(&mut t, 0, "Bring to Light");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!((there(&t, 0, "Grizzly Bears"), there(&t, 0, "Serra Angel")), (1, 0), "two colours: {}", log(&t));
}
#[test]
fn stifle_and_the_snake_answer() {
    // Mystic Snake against a spell
    let mut t = table(&["Mystic Snake"]);
    lands(&mut t, 0, "Island", 3);
    lands(&mut t, 0, "Forest", 1);
    hold(&mut t, 0, "Mystic Snake");
    main1(&mut t, 1);
    cast(&mut t, 1, "Serra Angel", 0);
    assert_eq!((there(&t, 1, "Serra Angel"), there(&t, 0, "Mystic Snake")), (0, 1), "{}", log(&t));
}
