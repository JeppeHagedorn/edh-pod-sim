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

// ---- what only a card or two do (src/deeds.rs)
#[test]
fn what_enters_from_the_graveyard_turns_grist() {
    let mut t = table(&["Grist, Voracious Larva"]);
    main1(&mut t, 0);
    lands(&mut t, 0, "Forest", 1);
    let g = on(&mut t, 0, "Grist, Voracious Larva");
    enters(&mut t, 0, "Grizzly Bears");
    assert_eq!(there(&t, 0, "Grist, the Plague Swarm"), 0, "it came from nowhere");
    t.0.place = Some(crate::game::Place::Graveyard);
    enters(&mut t, 0, "Grizzly Bears");
    assert_eq!(there(&t, 0, "Grist, the Plague Swarm"), 1, "{}", log(&t));
    let w = t.0.bf.iter().find(|m| m.card == id(&t, "Grist, the Plague Swarm")).unwrap().id;
    assert!(w != g && perm(&t, w).charge == 3);
    bury(&mut t, 0, "Serra Angel");
    let i = at(&t, w);
    t.0.bf[i].charge = 6;
    use_it(&mut t, w, 2);
    let a = t.0.bf.iter().find(|m| m.card == id(&t, "Serra Angel")).unwrap_or_else(|| panic!("{}", log(&t)));
    assert!((a.p, a.t) == (1, 1) && a.kw & FLYING != 0 && in_gy(&t, 0, "Serra Angel") == 1);
}
#[test]
fn braids_fire_burns_out_in_the_upkeep() {
    let mut t = table(&["Braid of Fire"]);
    let b = on(&mut t, 0, "Braid of Fire");
    upkeep(&mut t, 0);
    upkeep(&mut t, 0);
    assert_eq!((perm(&t, b).age, t.0.pl[0].pool), (2, [0; 6]), "{}", log(&t));
}
#[test]
fn marisi_silences_combat_and_goads() {
    let mut t = table(&["Marisi, Breaker of the Coil"]);
    let m = on(&mut t, 0, "Marisi, Breaker of the Coil");
    let (a, b) = (on(&mut t, 1, "Serra Angel"), on(&mut t, 2, "Serra Angel"));
    hold(&mut t, 1, "Lightning Bolt");
    lands(&mut t, 1, "Mountain", 1);
    t.0.active = 0;
    for (ph, ok) in [(Phase::Main1, true), (Phase::Combat, false)] { t.0.phase = ph; assert_eq!(t.0.legal(1, Action::Cast(From::Hand(0), 0)), ok) }
    let i = at(&t, a);
    t.0.bf[i].tapped = true;
    strike(&mut t, 0, &[(m, 1)]);
    assert!(perm(&t, a).goaded != 0 && perm(&t, b).goaded == 0, "{}", log(&t));
}
#[test]
fn bilbos_ring_works_in_ones_own_turn() {
    let mut t = table(&["Bilbo's Ring"]);
    let (r, b) = (on(&mut t, 0, "Bilbo's Ring"), on(&mut t, 0, "Grizzly Bears"));
    let i = at(&t, r);
    t.0.bf[i].attached = b;
    for (p, own) in [(0, true), (1, false)] { t.0.active = p; t.0.refresh(); assert_eq!(has(&t, b, UNBLOCKABLE) && has(&t, b, HEXPROOF), own) }
    t.0.active = 0;
    t.0.phase = Phase::Combat;
    t.0.combat(&[(b, 1)]);
    t.0.settle();
    assert_eq!((hand(&t, 0), life(&t, 0)), (1, 39), "{}", log(&t));
}
#[test]
fn a_radgull_gives_two_then_more() {
    let mut t = table(&["Vexing Radgull"]);
    let g = on(&mut t, 0, "Vexing Radgull");
    strike(&mut t, 0, &[(g, 1)]);
    assert_eq!(t.0.pl[1].rad, 2);
    strike(&mut t, 0, &[(g, 1)]);
    assert_eq!((t.0.pl[1].rad, t.0.pl[2].rad), (3, 0), "{}", log(&t));
}
#[test]
fn star_compass_follows_basic_lands() {
    let mut t = table(&["Star Compass", "Ancient Tomb"]);
    on(&mut t, 0, "Star Compass");
    let c = |t: &T, s: &str| t.0.can_pay(0, &Cost::try_from(s.to_string()).unwrap(), None, 0);
    assert!(!c(&t, "{1}"));
    let f = on(&mut t, 0, "Forest");
    let i = at(&t, f);
    t.0.bf[i].tapped = true;
    t.0.refresh();
    assert!(c(&t, "{G}") && !c(&t, "{U}"));
}
#[test]
fn hateful_eidolon_counts_the_auras() {
    let mut t = table(&["Hateful Eidolon", "Pacifism"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Hateful Eidolon");
    let a = on(&mut t, 1, "Serra Angel");
    for p in [0, 0, 1] { let x = on(&mut t, 0, "Pacifism"); let i = at(&t, x); (t.0.bf[i].attached, t.0.bf[i].ctrl, t.0.bf[i].owner) = (a, p, p) }
    t.0.refresh();
    let i = at(&t, a);
    t.0.leave(i, How::Destroy);
    t.0.state_based();
    t.0.settle();
    assert_eq!(hand(&t, 0), 2, "{}", log(&t));
    let b = on(&mut t, 1, "Serra Angel");
    kill(&mut t, b);
    assert_eq!(hand(&t, 0), 2);
}
#[test]
fn gollum_remembers_whom_he_hurt() {
    let mut t = table(&["Gollum, Obsessed Stalker"]);
    let g = on(&mut t, 0, "Gollum, Obsessed Stalker");
    strike(&mut t, 0, &[(g, 2)]);
    end(&mut t, 0);
    assert_eq!(life(&t, 2), 39, "nothing gained");
    t.0.gain(0, 4);
    end(&mut t, 0);
    assert_eq!((life(&t, 1), life(&t, 2)), (40, 35), "{}", log(&t));
}
#[test]
fn akroma_counts_keywords_of_the_others() {
    let mut t = table(&["Akroma, Vision of Ixidor"]);
    let (a, s, b) = (on(&mut t, 0, "Akroma, Vision of Ixidor"), on(&mut t, 0, "Serra Angel"), on(&mut t, 0, "Grizzly Bears"));
    t.0.active = 0;
    let v = t.0.card_view(id(&t, "Forest"), 0);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    assert_eq!((pt(&t, a), pt(&t, s), pt(&t, b)), ((6, 6), (6, 6), (2, 2)), "{}", log(&t));
}
#[test]
fn sab_sunen_waits_for_an_even_number() {
    let mut t = table(&["Sab-Sunen, Luxa Embodied"]);
    let s = on(&mut t, 0, "Sab-Sunen, Luxa Embodied");
    t.0.active = 0;
    assert!(t.0.can_attack(perm(&t, s)), "zero is even");
    let go = |t: &mut T| { let v = t.0.card_view(id(t, "Forest"), 0); t.0.emit(Ev::Main, v, 0); t.0.settle(); t.0.refresh() };
    go(&mut t);
    assert!(!t.0.can_attack(perm(&t, s)) && hand(&t, 0) == 2, "{}", log(&t));
    go(&mut t);
    assert!(t.0.can_attack(perm(&t, s)) && hand(&t, 0) == 2);
}
#[test]
fn champions_of_minas_tirith_ask_for_a_price() {
    let mut t = table(&["Champions of Minas Tirith"]);
    on(&mut t, 0, "Champions of Minas Tirith");
    let a = on(&mut t, 1, "Serra Angel");
    for _ in 0..4 { hold(&mut t, 1, "Forest"); }
    t.0.monarch = Some(0);
    t.0.active = 1;
    let v = t.0.card_view(id(&t, "Forest"), 1);
    t.0.emit(Ev::Combat, v, 1);
    t.0.settle();
    let to = |t: &T| t.0.attack_targets(perm(t, a));
    assert!(!to(&t).contains(&0) && to(&t).contains(&2), "{:?} {}", to(&t), log(&t));
    end(&mut t, 1);
    assert!(to(&t).contains(&0), "only for that turn");
}
#[test]
fn omo_makes_a_land_every_type() {
    let mut t = table(&["Omo, Queen of Vesuva"]);
    main1(&mut t, 0);
    let f = on(&mut t, 0, "Forest");
    let b = on(&mut t, 0, "Grizzly Bears");
    enters(&mut t, 0, "Omo, Queen of Vesuva");
    assert!(!perm(&t, f).marks.is_empty(), "{}", log(&t));
    assert!(t.0.can_pay(0, &Cost::try_from("{W}".to_string()).unwrap(), None, 0));
    let _ = b;
}
#[test]
fn aetherflux_conduit_adds_up_what_was_spent() {
    let mut t = table(&["Aetherflux Conduit"]);
    main1(&mut t, 0);
    let c = on(&mut t, 0, "Aetherflux Conduit");
    cast(&mut t, 0, "Divination", 0);
    assert_eq!(t.0.pl[0].energy, 3, "{}", log(&t));
    assert!(!usable(&mut t, c, 0));
    t.0.pl[0].energy = 50;
    t.0.pl[0].hand.clear();
    stock(&mut t, 0, &["Grizzly Bears", "Serra Angel", "Sol Ring", "Forest", "Forest", "Forest", "Forest", "Forest"]);
    use_it(&mut t, c, 0);
    assert_eq!((there(&t, 0, "Grizzly Bears"), there(&t, 0, "Serra Angel"), there(&t, 0, "Sol Ring"), hand(&t, 0)), (1, 1, 1, 4), "{}", log(&t));
}
#[test]
fn mintharas_ward_grows_with_her_experience() {
    let mut t = table(&["Minthara, Merciless Soul"]);
    let m = on(&mut t, 0, "Minthara, Merciless Soul");
    assert!(t.0.ward_of(at(&t, m)).is_none());
    end(&mut t, 0);
    assert_eq!(t.0.pl[0].experience, 0, "nothing has left");
    let b = on(&mut t, 0, "Grizzly Bears");
    kill(&mut t, b);
    end(&mut t, 0);
    t.0.refresh();
    assert_eq!((t.0.pl[0].experience, t.0.ward_of(at(&t, m)).map(|c| c.mv()), pt(&t, m)), (1, Some(1), (3, 2)));
}
#[test]
fn dream_harvest_stops_at_five() {
    let mut t = table(&["Dream Harvest"]);
    main1(&mut t, 0);
    for q in 1..4 { stock(&mut t, q, &["Forest", "Serra Angel", "Grizzly Bears", "Sol Ring"]) }
    cast(&mut t, 0, "Dream Harvest", 0);
    assert_eq!((t.0.pl[0].exile.len(), t.0.pl[1].library.len(), gone(&t, 1, "Forest")), (3, 2, 1), "{}", log(&t));
    assert!(t.0.pl[0].exile.iter().all(|e| e.free) && t.0.legal(0, Action::Cast(From::Exile(0), 0)));
    end(&mut t, 0);
    assert_eq!(t.0.pl[0].exile.len(), 0);
}
#[test]
fn the_wandering_emperor_acts_at_once_in_the_turn_she_comes() {
    let mut t = table(&["The Wandering Emperor"]);
    main1(&mut t, 1);
    let e = enters(&mut t, 0, "The Wandering Emperor");
    let a = on(&mut t, 1, "Serra Angel");
    assert!(usable(&mut t, e, 1) && !usable(&mut t, e, 2), "nobody is tapped");
    let i = at(&t, a);
    t.0.bf[i].tapped = true;
    use_it(&mut t, e, 2);
    assert_eq!((there(&t, 1, "Serra Angel"), life(&t, 0)), (0, 42));
    t.0.turn += 1;
    for m in &mut t.0.bf { m.used = 0 }
    main1(&mut t, 2);
    assert!(!usable(&mut t, e, 1), "a turn later only as a sorcery");
}
#[test]
fn kaervek_pays_for_a_black_card() {
    let mut t = table(&["Kaervek, the Punisher", "Blood Tribute", "Vampire Nighthawk"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Kaervek, the Punisher");
    bury(&mut t, 0, "Vampire Nighthawk");
    bury(&mut t, 0, "Serra Angel");
    on(&mut t, 1, "Grizzly Bears");
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!((there(&t, 0, "Vampire Nighthawk"), gone(&t, 0, "Vampire Nighthawk"), in_gy(&t, 0, "Serra Angel"), life(&t, 0)), (1, 1, 1, 38), "{}", log(&t));
    let v = t.0.bf.iter().position(|m| m.card == id(&t, "Vampire Nighthawk")).unwrap();
    assert!(t.0.bf[v].copy);
}
#[test]
fn a_mech_that_is_crewed_wakes_another() {
    let mut t = table(&["Mobilizer Mech", "Golden Argosy"]);
    main1(&mut t, 0);
    let (m, o) = (on(&mut t, 0, "Mobilizer Mech"), on(&mut t, 0, "Golden Argosy"));
    let s = on(&mut t, 0, "Serra Angel");
    person(&mut t, 0);
    t.0.act(0, Action::Crew(m));
    t.0.settle();
    assert!(perm(&t, m).crewed && perm(&t, s).tapped && perm(&t, o).types & CREATURE != 0, "{}", log(&t));
}
#[test]
fn the_argosy_takes_its_crew_out_of_the_way() {
    let mut t = table(&["Golden Argosy"]);
    main1(&mut t, 0);
    let o = on(&mut t, 0, "Golden Argosy");
    on(&mut t, 0, "Grizzly Bears");
    person(&mut t, 0);
    t.0.act(0, Action::Crew(o));
    t.0.phase = Phase::Combat;
    t.0.combat(&[(o, 1)]);
    t.0.settle();
    assert_eq!(there(&t, 0, "Grizzly Bears"), 0, "{}", log(&t));
    t.0.phase = Phase::Main2;
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Grizzly Bears"), 1);
    assert!(t.0.bf.iter().any(|m| m.card == id(&t, "Grizzly Bears") && m.tapped));
}
#[test]
fn make_an_example_leaves_one_pile() {
    let mut t = table(&["Make an Example"]);
    main1(&mut t, 0);
    for n in ["Serra Angel", "Grizzly Bears", "Llanowar Elves"] { on(&mut t, 1, n); }
    on(&mut t, 2, "Serra Angel");
    cast(&mut t, 0, "Make an Example", 0);
    assert_eq!((there(&t, 1, "Serra Angel"), there(&t, 1, "Grizzly Bears") + there(&t, 1, "Llanowar Elves"), there(&t, 2, "Serra Angel")), (0, 2, 0), "{}", log(&t));
}
#[test]
fn cruelclaw_casts_for_a_discarded_card() {
    let mut t = table(&["The Infamous Cruelclaw"]);
    let c = on(&mut t, 0, "The Infamous Cruelclaw");
    stock(&mut t, 0, &["Forest", "Serra Angel", "Sol Ring"]);
    strike(&mut t, 0, &[(c, 1)]);
    assert_eq!((there(&t, 0, "Serra Angel"), gone(&t, 0, "Serra Angel")), (0, 1), "no card to discard");
    stock(&mut t, 0, &["Forest", "Serra Angel", "Sol Ring"]);
    hold(&mut t, 0, "Forest");
    strike(&mut t, 0, &[(c, 1)]);
    assert_eq!((there(&t, 0, "Serra Angel"), in_gy(&t, 0, "Forest")), (1, 1), "{}", log(&t));
}
#[test]
fn keys_open_the_graveyard_for_enchantments() {
    let mut t = table(&["The Master of Keys", "Phyrexian Arena"]);
    main1(&mut t, 0);
    on(&mut t, 0, "The Master of Keys");
    for n in ["Phyrexian Arena", "Serra Angel", "Forest"] { bury(&mut t, 0, n) }
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)), "only two others");
    bury(&mut t, 0, "Forest");
    assert!(t.0.legal(0, Action::Cast(From::Gy(0), 0)) && !t.0.legal(0, Action::Cast(From::Gy(1), 0)));
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    t.0.settle();
    assert_eq!((there(&t, 0, "Phyrexian Arena"), t.0.pl[0].gy.len()), (1, 0));
}
#[test]
fn the_tarrasque_only_if_it_was_cast() {
    let mut t = table(&["The Tarrasque"]);
    main1(&mut t, 0);
    let a = enters(&mut t, 0, "The Tarrasque");
    assert!(!has(&t, a, HASTE) && t.0.ward_of(at(&t, a)).is_none());
    let i = at(&t, a);
    t.0.leave(i, How::Exile);
    cast(&mut t, 0, "The Tarrasque", 0);
    let a = t.0.bf.iter().find(|m| m.card == id(&t, "The Tarrasque")).unwrap().id;
    assert!(has(&t, a, HASTE) && t.0.ward_of(at(&t, a)).is_some_and(|c| c.mv() == 10));
    on(&mut t, 1, "Serra Angel");
    t.0.phase = Phase::Combat;
    t.0.combat(&[(a, 1)]);
    t.0.settle();
    assert_eq!((there(&t, 1, "Serra Angel"), perm(&t, a).dmg), (0, 4), "{}", log(&t));
}
#[test]
fn ixhel_reads_the_corrupted() {
    let mut t = table(&["Ixhel, Scion of Atraxa"]);
    on(&mut t, 0, "Ixhel, Scion of Atraxa");
    (t.0.pl[1].poison, t.0.pl[2].poison) = (3, 2);
    end(&mut t, 0);
    assert_eq!((t.0.pl[0].exile.len(), t.0.pl[0].exile[0].owner, t.0.pl[0].exile[0].any), (1, 1, true), "{}", log(&t));
}
#[test]
fn a_campfire_calls_everybody_home() {
    let mut t = table(&["Campfire"]);
    main1(&mut t, 0);
    let c = on(&mut t, 0, "Campfire");
    t.0.pl[0].cmd_zone = true;
    bury(&mut t, 0, "Serra Angel");
    let n = t.0.pl[0].library.len();
    use_it(&mut t, c, 1);
    assert_eq!((in_hand(&t, 0, "Isamaru, Hound of Konda"), t.0.pl[0].cmd_zone, t.0.pl[0].gy.len(), t.0.pl[0].library.len()), (1, false, 0, n + 1), "{}", log(&t));
}
#[test]
fn heartless_conscription_lets_all_of_them_be_cast() {
    let mut t = table(&["Heartless Conscription"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Grizzly Bears");
    on(&mut t, 1, "Serra Angel");
    on(&mut t, 1, "Sol Ring");
    cast(&mut t, 0, "Heartless Conscription", 0);
    assert_eq!((t.0.pl[0].exile.len(), there(&t, 1, "Sol Ring"), in_gy(&t, 0, "Heartless Conscription")), (2, 1, 0), "{}", log(&t));
}
#[test]
fn ragavan_comes_for_one_combat() {
    let mut t = table(&["Kari Zev, Skyship Raider"]);
    let k = on(&mut t, 0, "Kari Zev, Skyship Raider");
    t.0.active = 0;
    t.0.phase = Phase::Combat;
    t.0.combat(&[(k, 1)]);
    let was = said(&t, "Ragavan") || life(&t, 1) == 37;
    t.0.end_combat();
    t.0.settle();
    assert!(was && there(&t, 0, "Ragavan 2/1") == 0 && life(&t, 1) == 37, "{}", log(&t));
}
#[test]
fn medomai_rests_in_the_turn_he_wins() {
    let mut t = table(&["Medomai the Ageless"]);
    let m = on(&mut t, 0, "Medomai the Ageless");
    strike(&mut t, 0, &[(m, 1)]);
    assert_eq!(t.0.extra_turns, vec![0]);
    t.0.active = 0;
    t.0.end_turn();
    let i = at(&t, m);
    (t.0.bf[i].tapped, t.0.active) = (false, 0);
    t.0.refresh();
    assert!(!t.0.can_attack(perm(&t, m)));
}
#[test]
fn an_altar_adds_to_devotion() {
    let mut t = table(&["Altar of the Pantheon", "Kruphix, God of Horizons"]);
    let k = on(&mut t, 0, "Kruphix, God of Horizons");
    let n = |t: &T| t.0.num(&serde_json::from_str::<Num>("\"devotion:GU\"").unwrap(), &t.0.ctx(0, t.0.view(at(t, k))));
    assert_eq!(n(&t), 2);
    on(&mut t, 0, "Altar of the Pantheon");
    assert_eq!(n(&t), 3);
}
#[test]
fn temporal_extortion_has_a_price() {
    let mut t = table(&["Temporal Extortion"]);
    main1(&mut t, 0);
    cast(&mut t, 0, "Temporal Extortion", 0);
    let paid = (1..4).filter(|&q| life(&t, q) == 20).count();
    assert!(paid == 1 && t.0.extra_turns.is_empty() || paid == 0 && t.0.extra_turns == vec![0], "{}", log(&t));
}
#[test]
fn strong_lives_on_radiation() {
    let mut t = table(&["Strong, the Brutish Thespian"]);
    let s = on(&mut t, 0, "Strong, the Brutish Thespian");
    let v = t.0.view(at(&t, s));
    let i = at(&t, s);
    t.0.dmg_perm(i, 1, &v);
    t.0.settle();
    assert_eq!((t.0.pl[0].rad, perm(&t, s).counters), (3, 3), "{}", log(&t));
    stock(&mut t, 0, &["Sol Ring", "Forest", "Sol Ring", "Forest", "Forest"]);
    t.0.rads(0);
    assert_eq!((life(&t, 0), t.0.pl[0].rad), (42, 1));
}
#[test]
fn an_oath_makes_planeswalkers_loyal() {
    let mut t = table(&["Oath of Gideon", "Chandra, Acolyte of Flame"]);
    on(&mut t, 0, "Oath of Gideon");
    let (a, b) = (on(&mut t, 0, "Chandra, Acolyte of Flame"), on(&mut t, 1, "Chandra, Acolyte of Flame"));
    assert_eq!((perm(&t, a).charge, perm(&t, b).charge), (5, 4));
}
#[test]
fn a_tracker_explores_twice() {
    let mut t = table(&["Topography Tracker"]);
    main1(&mut t, 0);
    enters(&mut t, 0, "Topography Tracker");
    stock(&mut t, 0, &["Forest", "Forest", "Forest"]);
    let m = t.0.bf.iter().find(|m| m.card == id(&t, "Map")).unwrap().id;
    use_it(&mut t, m, 0);
    assert_eq!(in_hand(&t, 0, "Forest"), 2, "{}", log(&t));
}
#[test]
fn a_radstag_that_evolves_is_two() {
    let mut t = table(&["Watchful Radstag"]);
    main1(&mut t, 0);
    let r = on(&mut t, 0, "Watchful Radstag");
    enters(&mut t, 0, "Grizzly Bears");
    assert_eq!(there(&t, 0, "Watchful Radstag"), 1);
    enters(&mut t, 0, "Serra Angel");
    assert_eq!((there(&t, 0, "Watchful Radstag"), perm(&t, r).counters), (2, 1), "{}", log(&t));
}
#[test]
fn reyhan_passes_counters_on() {
    let mut t = table(&["Reyhan, Last of the Abzan"]);
    let r = enters(&mut t, 0, "Reyhan, Last of the Abzan");
    assert_eq!(pt(&t, r), (3, 3));
    let b = on(&mut t, 0, "Grizzly Bears");
    kill(&mut t, r);
    assert_eq!(perm(&t, b).counters, 3, "{}", log(&t));
}
#[test]
fn pirs_whim_helps_a_friend() {
    let mut t = table(&["Pir's Whim"]);
    main1(&mut t, 0);
    for q in 0..4 { on(&mut t, q, "Sol Ring"); }
    cast(&mut t, 0, "Pir's Whim", 0);
    assert_eq!((0..4).map(|q| there(&t, q, "Sol Ring")).collect::<Vec<_>>(), [1, 0, 0, 0], "{}", log(&t));
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0 && m.tapped).count(), 1);
}
#[test]
fn a_frillback_pays_for_each() {
    let mut t = table(&["Tranquil Frillback"]);
    main1(&mut t, 0);
    lands(&mut t, 0, "Forest", 2);
    on(&mut t, 1, "Sol Ring");
    enters(&mut t, 0, "Tranquil Frillback");
    assert_eq!((there(&t, 1, "Sol Ring"), life(&t, 0)), (0, 44), "{}", log(&t));
}
#[test]
fn a_memory_jar_gives_the_hands_back() {
    let mut t = table(&["Memory Jar"]);
    main1(&mut t, 0);
    let j = on(&mut t, 0, "Memory Jar");
    for q in 0..2 { hold(&mut t, q, "Serra Angel"); }
    use_it(&mut t, j, 0);
    assert_eq!((0..4).map(|q| (hand(&t, q), in_hand(&t, q as u8, "Serra Angel"))).collect::<Vec<_>>().iter().map(|x| x.0).collect::<Vec<_>>(), [7; 4]);
    end(&mut t, 0);
    assert_eq!((hand(&t, 0), hand(&t, 1), hand(&t, 2), in_hand(&t, 1, "Serra Angel"), t.0.pl[2].gy.len()), (1, 1, 0, 1, 7), "{}", log(&t));
}
#[test]
fn the_sixth_doctor_copies_one_historic_spell() {
    let mut t = table(&["The Sixth Doctor"]);
    main1(&mut t, 0);
    on(&mut t, 0, "The Sixth Doctor");
    cast(&mut t, 0, "Divination", 0);
    assert_eq!(hand(&t, 0), 2);
    cast(&mut t, 0, "Sol Ring", 0);
    cast(&mut t, 0, "Sol Ring", 0);
    assert_eq!(there(&t, 0, "Sol Ring"), 3, "{}", log(&t));
}
#[test]
fn vaan_takes_their_top_card_or_a_treasure() {
    for (m, bears, gold) in [(2, 1, 0), (0, 0, 1)] {
        let mut t = table(&["Vaan, Street Thief"]);
        let v = on(&mut t, 0, "Vaan, Street Thief");
        lands(&mut t, 0, "Forest", m);
        stock(&mut t, 1, &["Grizzly Bears", "Forest"]);
        strike(&mut t, 0, &[(v, 1)]);
        assert_eq!((there(&t, 0, "Grizzly Bears"), there(&t, 0, "Treasure")), (bears, gold), "{}", log(&t));
        assert_eq!(perm(&t, v).counters, bears as i32, "a spell that isn't its own");
        assert!(t.0.pl[0].exile.is_empty());
    }
}
#[test]
fn a_transcendent_dragon_takes_the_spell() {
    let mut t = table(&["Transcendent Dragon", "Fear of Impostors"]);
    lands(&mut t, 0, "Island", 6);
    hold(&mut t, 0, "Transcendent Dragon");
    main1(&mut t, 1);
    cast(&mut t, 1, "Serra Angel", 0);
    assert_eq!((there(&t, 0, "Serra Angel"), there(&t, 1, "Serra Angel"), there(&t, 0, "Transcendent Dragon")), (1, 0, 1), "{}", log(&t));
    let mut t = table(&["Fear of Impostors"]);
    lands(&mut t, 0, "Island", 3);
    hold(&mut t, 0, "Fear of Impostors");
    main1(&mut t, 1);
    cast(&mut t, 1, "Serra Angel", 0);
    assert_eq!((there(&t, 1, "Serra Angel"), t.0.bf.iter().filter(|m| m.ctrl == 1 && m.types & CREATURE != 0).count()), (0, 1), "{}", log(&t));
}
#[test]
fn a_duplicator_brings_artifacts_back() {
    let mut t = table(&["Esoteric Duplicator"]);
    main1(&mut t, 0);
    let d = on(&mut t, 0, "Esoteric Duplicator");
    lands(&mut t, 0, "Island", 2);
    use_it(&mut t, d, 0);
    assert_eq!(there(&t, 0, "Esoteric Duplicator"), 0);
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Esoteric Duplicator"), 1, "{}", log(&t));
}
#[test]
fn a_leader_draws_before_the_team_connives() {
    let mut t = table(&["Leader, Super-Genius"]);
    let l = on(&mut t, 0, "Leader, Super-Genius");
    stock(&mut t, 0, &["Serra Angel", "Grizzly Bears", "Forest", "Forest"]);
    t.0.active = 0;
    let v = t.0.card_view(id(&t, "Forest"), 0);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    assert_eq!((hand(&t, 0), t.0.pl[0].gy.len()), (1, 1), "{}", log(&t));
    let _ = l;
}
#[test]
fn grandeur_is_for_those_who_gain_by_it() {
    let mut t = table(&["Imposing Grandeur"]);
    main1(&mut t, 0);
    t.0.pl[0].cmd_zone = true;
    for _ in 0..4 { hold(&mut t, 1, "Forest"); }
    cast(&mut t, 0, "Imposing Grandeur", 0);
    assert_eq!((hand(&t, 0), hand(&t, 1)), (1, 4), "a commander for {{W}}: one card, and nothing for who has a hand: {}", log(&t));
}
#[test]
fn five_bloods_turn_the_bloodcaster() {
    let mut t = table(&["Voldaren Bloodcaster"]);
    let b = on(&mut t, 0, "Voldaren Bloodcaster");
    for _ in 0..3 { on(&mut t, 0, "Blood"); }
    let v = on(&mut t, 0, "Grizzly Bears");
    kill(&mut t, v);
    assert_eq!((there(&t, 0, "Blood"), perm(&t, b).card == id(&t, "Voldaren Bloodcaster")), (4, true), "{}", log(&t));
    let v = on(&mut t, 0, "Grizzly Bears");
    kill(&mut t, v);
    assert_eq!((there(&t, 0, "Blood"), perm(&t, b).card == id(&t, "Bloodbat Summoner")), (5, true));
}
#[test]
fn sarkhans_dragons_burn_who_attacks() {
    let mut t = table(&["Sarkhan the Masterless"]);
    main1(&mut t, 0);
    let s = on(&mut t, 0, "Sarkhan the Masterless");
    use_it(&mut t, s, 1);
    use_it_again(&mut t, s, 0);
    assert!(perm(&t, s).types & CREATURE != 0 && perm(&t, s).types & PLANESWALKER == 0 && pt(&t, s) == (4, 4), "{}", log(&t));
    end(&mut t, 0);
    let b = on(&mut t, 1, "Grizzly Bears");
    t.0.active = 1;
    t.0.phase = Phase::Combat;
    t.0.combat(&[(b, 0)]);
    t.0.settle();
    assert!(said(&t, "Grizzly Bears"), "{}", log(&t));
}
fn use_it_again(t: &mut T, x: u32, k: usize) { t.0.turn += 1; let i = at(t, x); t.0.bf[i].used = 0; use_it(t, x, k) }
#[test]
fn fireball_is_divided() {
    let mut t = table(&["Fireball"]);
    main1(&mut t, 0);
    for q in 1..4 { on(&mut t, q, "Grizzly Bears"); }
    cast(&mut t, 0, "Fireball", 7);
    assert_eq!((1..4).map(|q| there(&t, q, "Grizzly Bears")).sum::<usize>(), 0, "2 for each of three: {}", log(&t));
    let mut t = table(&["Fireball"]);
    main1(&mut t, 0);
    t.0.pl[2].life = 7;
    on(&mut t, 1, "Grizzly Bears");
    cast(&mut t, 0, "Fireball", 7);
    assert!(!t.0.pl[2].alive, "{}", log(&t));
}
#[test]
fn boo_is_thrown() {
    let mut t = table(&["Minsc & Boo, Timeless Heroes"]);
    main1(&mut t, 0);
    let m = enters(&mut t, 0, "Minsc & Boo, Timeless Heroes");
    assert_eq!(there(&t, 0, "Boo 1/1"), 1, "{}", log(&t));
    use_it(&mut t, m, 0);
    let b = t.0.bf.iter().find(|m| m.card == id(&t, "Boo 1/1")).unwrap().id;
    assert_eq!(pt(&t, b), (4, 4));
    use_it_again(&mut t, m, 1);
    assert_eq!((there(&t, 0, "Boo 1/1"), hand(&t, 0)), (0, 4), "{}", log(&t));
}
#[test]
fn ramses_hunts_a_player_down() {
    for with in [true, false] {
        let mut t = table(&["Ramses, Assassin Lord", "Desmond Miles"]);
        on(&mut t, 0, "Ramses, Assassin Lord");
        let d = on(&mut t, 0, if with { "Desmond Miles" } else { "Serra Angel" });
        t.0.pl[1].life = 1;
        strike(&mut t, 0, &[(d, 1)]);
        t.0.state_based();
        assert_eq!((t.0.pl[1].alive, t.0.over), (false, with), "{}", log(&t));
    }
}
#[test]
fn shredder_goes_for_everybody() {
    let mut t = table(&["Shredder, Shadow Master"]);
    let s = on(&mut t, 0, "Shredder, Shadow Master");
    strike(&mut t, 0, &[(s, 1)]);
    assert_eq!((1..4).map(|q| life(&t, q)).collect::<Vec<_>>(), [17; 3], "{}", log(&t));
    t.0.end_combat();
    assert_eq!(there(&t, 0, "Shredder, Shadow Master"), 1);
}
#[test]
fn faramir_waits_for_what_they_do() {
    for hit in [true, false] {
        let mut t = table(&["Faramir, Prince of Ithilien", "Jace, the Mind Sculptor"]);
        on(&mut t, 0, "Faramir, Prince of Ithilien");
        end(&mut t, 0);
        for q in 1..4u8 {
            t.0.turn += 1;
            // (an attack on his planeswalker is none on him)
            let b = on(&mut t, q, "Grizzly Bears");
            if hit { fight(&mut t, q, &[(b, 0)]) } else if q == 1 {
                let w = on(&mut t, 0, "Jace, the Mind Sculptor");
                person(&mut t, q);
                t.0.human.as_mut().unwrap().walkers = vec![(b, w)];
                fight(&mut t, q, &[(b, 0)]);
                t.0.human = None;
            }
            end(&mut t, q);
        }
        assert_eq!((there(&t, 0, "Human Soldier 1/1"), hand(&t, 0)), if hit { (3, 0) } else { (0, 1) }, "{}", log(&t));
    }
}
#[test]
fn roccos_guests_may_eat() {
    let mut t = table(&["Rocco, Street Chef"]);
    main1(&mut t, 0);
    let r = on(&mut t, 0, "Rocco, Street Chef");
    for q in 0..4 { stock(&mut t, q, &["Grizzly Bears", "Forest"]) }
    end(&mut t, 0);
    assert!(t.0.pl.iter().all(|q| q.exile.len() == 1), "{}", log(&t));
    main1(&mut t, 1);
    t.0.turn += 1;
    t.0.pl[1].pool = [9; 6];
    t.0.act(1, Action::Cast(From::Exile(0), 0));
    t.0.settle();
    assert_eq!((there(&t, 0, "Food"), there(&t, 1, "Grizzly Bears"), perm(&t, r).counters), (1, 1, 1), "{}", log(&t));
}
#[test]
fn combat_calligraphy() {
    let mut t = table(&["Combat Calligrapher"]);
    on(&mut t, 0, "Combat Calligrapher");
    let b = on(&mut t, 1, "Grizzly Bears");
    t.0.active = 1;
    t.0.phase = Phase::Combat;
    t.0.combat(&[(b, 2)]);
    t.0.settle();
    assert_eq!((there(&t, 1, "Inkling 2/1 flying"), life(&t, 2)), (1, 36), "{}", log(&t));
    let i = t.0.bf.iter().find(|m| m.card == id(&t, "Inkling 2/1 flying")).unwrap().id;
    assert!(t.0.kept_off(at(&t, i), 0) && !t.0.kept_off(at(&t, i), 2));
}
#[test]
fn an_illuminator_finds_one_clue_more() {
    let mut t = table(&["Erdwal Illuminator"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Erdwal Illuminator");
    enters(&mut t, 0, "Clue");
    enters(&mut t, 0, "Clue");
    assert_eq!(there(&t, 0, "Clue"), 3, "{}", log(&t));
}
#[test]
fn haunted_ones_step_out_together() {
    let mut t = table(&["Haunted One"]);
    on(&mut t, 0, "Haunted One");
    let (c, b) = (on(&mut t, 0, "Isamaru, Hound of Konda"), on(&mut t, 0, "Grizzly Bears"));
    let i = at(&t, c);
    assert!(t.0.view(i).commander);
    strike(&mut t, 0, &[(c, 1)]);
    assert_eq!((pt(&t, c), pt(&t, b)), ((4, 2), (2, 2)), "{}", log(&t));
    // (and the kin: another Hound, or a creature that is everything)
    let mut t = table(&["Haunted One", "Universal Automaton"]);
    on(&mut t, 0, "Haunted One");
    let (c, b) = (on(&mut t, 0, "Isamaru, Hound of Konda"), on(&mut t, 0, "Universal Automaton"));
    strike(&mut t, 0, &[(c, 1)]);
    assert_eq!(pt(&t, b), (3, 1));
    kill(&mut t, b);
    let b = t.0.bf.iter().find(|m| m.card == id(&t, "Universal Automaton")).unwrap_or_else(|| panic!("{}", log(&t)));
    assert_eq!(b.counters, 1);
}

// ---- the last of them
#[test]
fn a_season_of_loss_counts_what_it_has_just_killed() {
    let mut t = table(&["Season of Loss"]);
    main1(&mut t, 0);
    for _ in 0..7 { bury(&mut t, 0, "Serra Angel"); }
    for q in 1..4 { on(&mut t, q, "Grizzly Bears"); }
    t.0.pl[0].library.truncate(1);
    cast(&mut t, 0, "Season of Loss", 0);
    assert_eq!((1..4).map(|q| (life(&t, q), there(&t, q as u8, "Grizzly Bears"))).collect::<Vec<_>>(), [(33, 0); 3], "{}", log(&t));
}
#[test]
fn a_historic_creature_is_copied_too() {
    let mut t = table(&["The Sixth Doctor", "Universal Automaton"]);
    main1(&mut t, 0);
    cast(&mut t, 0, "The Sixth Doctor", 0);
    cast(&mut t, 0, "Universal Automaton", 0);
    assert_eq!(there(&t, 0, "Universal Automaton"), 2, "{}", log(&t));
}
#[test]
fn a_taskmaster_borrows_from_each() {
    let mut t = table(&["Hideous Taskmaster"]);
    main1(&mut t, 0);
    let a: Vec<u32> = (1..4).map(|q| on(&mut t, q, "Serra Angel")).collect();
    cast(&mut t, 0, "Hideous Taskmaster", 0);
    // (from how many it takes one is the pilot's choice)
    assert!(there(&t, 0, "Serra Angel") >= 1, "{}", log(&t));
    assert!(has(&t, a[0], HASTE) && has(&t, a[0], TRAMPLE));
    lands(&mut t, 1, "Forest", 2);
    t.0.phase = Phase::Combat;
    t.0.combat(&[(a[0], 1)]);
    t.0.settle();
    assert_eq!(there(&t, 1, "Forest"), 1, "annihilator");
    t.0.phase = Phase::Main2;
    end(&mut t, 0);
    assert_eq!(there(&t, 1, "Serra Angel"), 1);
}
#[test]
fn foragers_digest_what_they_hold() {
    let mut t = table(&["Bronzebeak Foragers"]);
    main1(&mut t, 0);
    on(&mut t, 1, "Serra Angel");
    on(&mut t, 2, "Sol Ring");
    let f = enters(&mut t, 0, "Bronzebeak Foragers");
    assert_eq!((there(&t, 1, "Serra Angel"), there(&t, 2, "Sol Ring"), perm(&t, f).exiled.len()), (0, 0, 2), "{}", log(&t));
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Ability(f, 0, 5));
    t.0.settle();
    assert_eq!((in_gy(&t, 1, "Serra Angel"), life(&t, 0)), (1, 45));
    kill(&mut t, f);
    assert_eq!((there(&t, 1, "Serra Angel"), there(&t, 2, "Sol Ring")), (0, 1), "only the other one comes back");
}
#[test]
fn shay_opens_them_up() {
    let mut t = table(&["Shay Cormac", "Minthara, Merciless Soul"]);
    main1(&mut t, 0);
    let s = on(&mut t, 0, "Shay Cormac");
    let m = on(&mut t, 1, "Minthara, Merciless Soul");
    t.0.pl[1].experience = 3;
    t.0.refresh();
    assert!(t.0.ward_of(at(&t, m)).is_some());
    use_it(&mut t, s, 0);
    assert!(t.0.ward_of(at(&t, m)).is_none());
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!((there(&t, 1, "Minthara, Merciless Soul"), perm(&t, s).counters), (0, 2), "{}", log(&t));
    upkeep(&mut t, 1);
    let m = on(&mut t, 1, "Minthara, Merciless Soul");
    assert!(t.0.ward_of(at(&t, m)).is_some(), "for a turn only");
}
#[test]
fn a_solar_array_lights_the_next_artifact() {
    let mut t = table(&["Solar Array", "Universal Automaton"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Solar Array");
    let f = hold(&mut t, 0, "Universal Automaton");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    let a = t.0.bf.iter().find(|m| m.card == id(&t, "Universal Automaton")).unwrap();
    assert_eq!(a.counters, 1, "one colour: {}", log(&t));
    cast(&mut t, 0, "Universal Automaton", 0);
    assert_eq!(t.0.bf.iter().filter(|m| m.card == id(&t, "Universal Automaton")).map(|m| m.counters).sum::<i32>(), 1, "only the first");
}
#[test]
fn the_gitrog_eats_its_rider() {
    let mut t = table(&["The Gitrog, Ravenous Ride"]);
    main1(&mut t, 0);
    let g = on(&mut t, 0, "The Gitrog, Ravenous Ride");
    on(&mut t, 0, "Serra Angel");
    person(&mut t, 0);
    t.0.act(0, Action::Crew(g));
    stock(&mut t, 0, &["Forest", "Island", "Sol Ring", "Divination", "Swamp"]);
    strike(&mut t, 0, &[(g, 1)]);
    assert_eq!((there(&t, 0, "Serra Angel"), hand(&t, 0), there(&t, 0, "Forest") + there(&t, 0, "Island")), (0, 2, 2), "{}", log(&t));
}
#[test]
fn tannuk_warps_red_creatures_and_artifacts() {
    let mut t = table(&["Tannuk, Steadfast Second", "Universal Automaton"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Tannuk, Steadfast Second");
    let f = hold(&mut t, 0, "Universal Automaton");
    let From::Hand(b) = hold(&mut t, 0, "Serra Angel") else { unreachable!() };
    t.0.pl[0].pool = [0, 0, 0, 3, 0, 0];
    let offered = -900;
    assert!(t.0.legal(0, Action::Cast(f, offered)) && !t.0.legal(0, Action::Cast(From::Hand(b), offered)));
    t.0.act(0, Action::Cast(f, offered));
    t.0.settle();
    assert!(there(&t, 0, "Universal Automaton") == 1 && has(&t, t.0.bf.last().unwrap().id, HASTE));
    end(&mut t, 0);
    assert_eq!((there(&t, 0, "Universal Automaton"), t.0.pl[0].exile.len()), (0, 1), "{}", log(&t));
}
#[test]
fn an_adamantoise_takes_everything() {
    let mut t = table(&["Ancient Adamantoise"]);
    let a = on(&mut t, 0, "Ancient Adamantoise");
    let b = on(&mut t, 0, "Grizzly Bears");
    let s = on(&mut t, 1, "Serra Angel");
    hurt(&mut t, s, 0, 7);
    let (v, i) = (t.0.view(at(&t, s)), at(&t, b));
    t.0.dmg_perm(i, 5, &v);
    assert_eq!((life(&t, 0), perm(&t, a).dmg, perm(&t, b).dmg), (40, 12, 0), "{}", log(&t));
    end(&mut t, 1);
    assert_eq!(perm(&t, a).dmg, 12, "it stays");
    hurt(&mut t, s, 0, 8);
    assert_eq!((there(&t, 0, "Ancient Adamantoise"), there(&t, 0, "Treasure"), gone(&t, 0, "Ancient Adamantoise")), (0, 10, 1), "{}", log(&t));
}
#[test]
fn a_desert_scorches_who_has_attacked() {
    let mut t = table(&["Desert"]);
    let d = on(&mut t, 0, "Desert");
    let e = on(&mut t, 1, "Llanowar Elves");
    t.0.active = 1;
    t.0.phase = Phase::Combat;
    t.0.combat(&[(e, 0)]);
    t.0.end_combat();
    t.0.settle();
    assert_eq!((there(&t, 1, "Llanowar Elves"), perm(&t, d).tapped, life(&t, 0)), (0, true, 39), "{}", log(&t));
}
#[test]
fn a_descendant_for_a_bear() {
    let mut t = table(&["Descendants' Fury"]);
    on(&mut t, 0, "Descendants' Fury");
    let e = on(&mut t, 0, "Llanowar Elves");
    stock(&mut t, 0, &["Forest", "Serra Angel", "Llanowar Elves", "Forest"]);
    person(&mut t, 0);
    strike(&mut t, 0, &[(e, 1)]);
    assert!(there(&t, 0, "Serra Angel") == 0 && in_gy(&t, 0, "Llanowar Elves") + there(&t, 0, "Llanowar Elves") == if t.0.idx(e).is_some() { 1 } else { 2 }, "{}", log(&t));
}
#[test]
fn tasha_reads_their_pages() {
    let mut t = table(&["Tasha, the Witch Queen"]);
    main1(&mut t, 0);
    let a = on(&mut t, 0, "Tasha, the Witch Queen");
    bury(&mut t, 1, "Divination");
    bury(&mut t, 2, "Serra Angel");
    use_it(&mut t, a, 0);
    assert_eq!((gone(&t, 1, "Divination"), in_gy(&t, 2, "Serra Angel"), hand(&t, 0)), (1, 1, 1), "{}", log(&t));
    use_it_again(&mut t, a, 1);
    assert_eq!((hand(&t, 0), there(&t, 0, "Demon 3/3"), in_gy(&t, 1, "Divination")), (3, 1, 1), "{}", log(&t));
}
#[test]
fn zenos_loses_his_friend() {
    let mut t = table(&["Zenos yae Galvus"]);
    main1(&mut t, 0);
    let (a, b) = (on(&mut t, 1, "Serra Angel"), on(&mut t, 0, "Grizzly Bears"));
    let z = enters(&mut t, 0, "Zenos yae Galvus");
    assert_eq!((t.0.idx(b).is_none(), pt(&t, a), pt(&t, z)), (true, (4, 4), (4, 4)), "{}", log(&t));
    kill(&mut t, a);
    t.0.settle();
    assert_eq!(pt(&t, z), (8, 8), "{}", log(&t));
    let q = (1..4).find(|&q| said(&t, &format!("chooses {}", t.0.name(q)))).unwrap();
    let o = (1..4).find(|&x| x != q).unwrap();
    t.0.pl[o as usize].life = 0;
    t.0.state_based();
    assert!(!t.0.over);
    t.0.pl[q as usize].life = 0;
    t.0.state_based();
    assert!(t.0.over && t.0.pl[0].alive, "{}", log(&t));
}
#[test]
fn a_mechtitan_comes_apart_again() {
    let mut t = table(&["Mechtitan Core", "Universal Automaton"]);
    main1(&mut t, 0);
    let c = on(&mut t, 0, "Mechtitan Core");
    for _ in 0..3 { on(&mut t, 0, "Universal Automaton"); }
    assert!(!usable(&mut t, c, 0));
    on(&mut t, 0, "Universal Automaton");
    use_it(&mut t, c, 0);
    assert_eq!((there(&t, 0, "Mechtitan 10/10"), there(&t, 0, "Universal Automaton"), there(&t, 0, "Mechtitan Core")), (1, 0, 0), "{}", log(&t));
    let m = t.0.bf.iter().find(|m| m.card == id(&t, "Mechtitan 10/10")).unwrap().id;
    kill(&mut t, m);
    assert_eq!((t.0.bf.iter().filter(|m| m.card == id(&t, "Universal Automaton") && m.tapped).count(), gone(&t, 0, "Mechtitan Core")), (4, 1), "{}", log(&t));
}
#[test]
fn kharn_goes_over_when_he_is_hurt() {
    let mut t = table(&["Khârn the Betrayer"]);
    let k = on(&mut t, 0, "Khârn the Betrayer");
    let s = on(&mut t, 1, "Serra Angel");
    let (v, i) = (t.0.view(at(&t, s)), at(&t, k));
    t.0.dmg_perm(i, 3, &v);
    t.0.settle();
    assert_eq!((perm(&t, k).dmg, perm(&t, k).ctrl != 0, hand(&t, 0)), (0, true, 2), "{}", log(&t));
    let q = perm(&t, k).ctrl as usize;
    kill(&mut t, k);
    t.0.settle();
    assert_eq!(hand(&t, q), 2, "who loses it by its death draws as well");
}
#[test]
fn a_culler_warps_from_the_graveyard() {
    let mut t = table(&["Timeline Culler"]);
    main1(&mut t, 0);
    bury(&mut t, 0, "Timeline Culler");
    lands(&mut t, 0, "Swamp", 2);
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)) && t.0.legal(0, Action::Cast(From::Gy(0), 1)));
    t.0.act(0, Action::Cast(From::Gy(0), 1));
    t.0.settle();
    assert_eq!((there(&t, 0, "Timeline Culler"), life(&t, 0)), (1, 38), "{}", log(&t));
    end(&mut t, 0);
    assert_eq!((there(&t, 0, "Timeline Culler"), t.0.pl[0].exile.len()), (0, 1));
}
#[test]
fn a_summon_casts_what_it_took() {
    let mut t = table(&["Summon: Esper Valigarmanda"]);
    main1(&mut t, 0);
    bury(&mut t, 1, "Divination");
    let s = enters(&mut t, 0, "Summon: Esper Valigarmanda");
    assert_eq!((perm(&t, s).kept.len(), in_gy(&t, 1, "Divination")), (1, 0), "{}", log(&t));
    lands(&mut t, 0, "Mountain", 1);
    upkeep(&mut t, 0);
    assert_eq!((perm(&t, s).kept.len(), in_gy(&t, 1, "Divination")), (0, 1), "two red mana and a Mountain: {}", log(&t));
}
#[test]
fn esper_origins_turns_into_a_summon() {
    let mut t = table(&["Esper Origins"]);
    main1(&mut t, 0);
    cast(&mut t, 0, "Esper Origins", 0);
    assert_eq!((there(&t, 0, "Summon: Esper Maduin"), life(&t, 0), in_gy(&t, 0, "Esper Origins")), (0, 42, 1));
    stock(&mut t, 0, &["Forest", "Forest", "Forest", "Forest"]);
    t.0.pl[0].pool = [9; 6];
    let g = t.0.pl[0].gy.iter().position(|&k| k == id(&t, "Esper Origins")).unwrap();
    t.0.act(0, Action::Cast(From::Gy(g), 0));
    t.0.settle();
    let m = t.0.bf.iter().find(|m| m.card == id(&t, "Summon: Esper Maduin")).unwrap_or_else(|| panic!("{}", log(&t)));
    assert!(m.finality && m.types & CREATURE != 0 && gone(&t, 0, "Esper Origins") == 0);
}
#[test]
fn fblthp_plots_from_the_top() {
    let mut t = table(&["Fblthp, Lost on the Range"]);
    main1(&mut t, 0);
    let f = on(&mut t, 0, "Fblthp, Lost on the Range");
    stock(&mut t, 0, &["Forest", "Serra Angel"]);
    assert!(!usable(&mut t, f, 0), "a land");
    t.0.pl[0].library.pop();
    use_it(&mut t, f, 0);
    assert_eq!((t.0.pl[0].exile.len(), t.0.pl[0].exile[0].free), (1, true), "{}", log(&t));
    assert!(!t.0.legal(0, Action::Cast(From::Exile(0), 0)), "not in the same turn");
    t.0.turn += 4;
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)));
}
#[test]
fn karns_emblem_uses_artifacts() {
    let mut t = table(&["Karn, Living Legacy"]);
    main1(&mut t, 0);
    let k = on(&mut t, 0, "Karn, Living Legacy");
    let i = at(&t, k);
    t.0.bf[i].charge = 7;
    use_it(&mut t, k, 2);
    let r = on(&mut t, 0, "Sol Ring");
    t.0.refresh();
    assert!(t.0.legal(0, Action::Ability(r, LENT, 0)), "{}", log(&t));
    t.0.act(0, Action::Ability(r, LENT, 0));
    t.0.settle();
    assert_eq!((perm(&t, r).tapped, (1..4).map(|q| life(&t, q)).sum::<i32>()), (true, 119), "{}", log(&t));
}
/// The first of the abilities that something else lends (src/blocks.rs).
const LENT: u8 = 16;
#[test]
fn a_pact_keeps_its_bearers_player_alive() {
    let mut t = table(&["Pact Weapon"]);
    main1(&mut t, 0);
    let (w, b) = (on(&mut t, 0, "Pact Weapon"), on(&mut t, 0, "Grizzly Bears"));
    assert!(!t.0.legal(0, Action::Equip(w, b)), "no card to discard");
    hold(&mut t, 0, "Forest");
    t.0.act(0, Action::Equip(w, b));
    t.0.settle();
    assert_eq!((perm(&t, w).attached, hand(&t, 0)), (b, 0));
    stock(&mut t, 0, &["Serra Angel", "Forest"]);
    t.0.pl[0].life = 3;
    t.0.active = 0;
    t.0.phase = Phase::Combat;
    t.0.combat(&[(b, 1)]);
    t.0.settle();
    assert_eq!((pt(&t, b), life(&t, 0), t.0.pl[0].alive), ((7, 7), -2, true), "{}", log(&t));
    kill(&mut t, b);
    t.0.state_based();
    assert!(!t.0.pl[0].alive);
}
#[test]
fn iroh_lends_flashback_in_his_own_turn() {
    let mut t = table(&["Iroh, Grand Lotus"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Iroh, Grand Lotus");
    bury(&mut t, 0, "Divination");
    bury(&mut t, 0, "Lightning Bolt");
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    assert_eq!(t.0.spell_cost(0, id(&t, "Divination"), From::Gy(0), 0).mv(), 3);
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    t.0.settle();
    assert_eq!((hand(&t, 0), gone(&t, 0, "Divination")), (2, 1), "{}", log(&t));
    main1(&mut t, 1);
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)), "not in somebody else's");
}
#[test]
fn a_colony_scatters() {
    let mut t = table(&["Tangled Colony"]);
    let c = on(&mut t, 0, "Tangled Colony");
    let s = on(&mut t, 1, "Serra Angel");
    let (v, i) = (t.0.view(at(&t, s)), at(&t, c));
    t.0.dmg_perm(i, 5, &v);
    t.0.state_based();
    t.0.settle();
    assert_eq!(there(&t, 0, "Skitter's Rat 1/1"), 5, "{}", log(&t));
}
#[test]
fn twilight_finds_one_of_each() {
    for (x, hand_, field) in [(2, 2, 0), (5, 0, 2)] {
        let mut t = table(&["Green Sun's Twilight"]);
        main1(&mut t, 0);
        stock(&mut t, 0, &["Forest", "Serra Angel", "Grizzly Bears", "Forest", "Sol Ring", "Sol Ring", "Sol Ring"]);
        cast(&mut t, 0, "Green Sun's Twilight", x);
        assert_eq!((hand(&t, 0), t.0.bf.len(), t.0.pl[0].library.len()), (hand_, field, 5), "{}", log(&t));
    }
}
#[test]
fn a_mighty_servant_wants_exactly_two() {
    for n in [1, 2] {
        let mut t = table(&["Mighty Servant of Leuk-o"]);
        main1(&mut t, 0);
        let s = on(&mut t, 0, "Mighty Servant of Leuk-o");
        for _ in 0..n { on(&mut t, 0, if n == 1 { "Serra Angel" } else { "Grizzly Bears" }); }
        person(&mut t, 0);
        t.0.act(0, Action::Crew(s));
        t.0.settle();
        strike(&mut t, 0, &[(s, 1)]);
        assert_eq!(hand(&t, 0), if n == 2 { 2 } else { 0 }, "{}", log(&t));
    }
}
#[test]
fn a_hunter_frees_one_creature_from_exile_each_turn() {
    let mut t = table(&["Tlincalli Hunter"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Tlincalli Hunter");
    let until = t.0.turn + 9;
    for n in ["Serra Angel", "Grizzly Bears", "Divination"] { let card = id(&t, n); t.0.pl[0].exile.push(crate::game::Playable { card, until, burn: 0, free: false, owner: 0, any: false, by: 0 }) }
    let o = -900;
    hold(&mut t, 0, "Serra Angel");
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), o)) && !t.0.legal(0, Action::Cast(From::Exile(2), o)) && !t.0.legal(0, Action::Cast(From::Hand(0), o)));
    t.0.act(0, Action::Cast(From::Exile(0), o));
    t.0.settle();
    assert_eq!(there(&t, 0, "Serra Angel"), 1);
    assert!(!t.0.legal(0, Action::Cast(From::Exile(0), o)), "once each turn");
}
#[test]
fn hofri_keeps_spirits_of_the_dead() {
    let mut t = table(&["Hofri Ghostforge"]);
    on(&mut t, 0, "Hofri Ghostforge");
    let b = on(&mut t, 0, "Grizzly Bears");
    kill(&mut t, b);
    let m = t.0.bf.iter().find(|m| m.card == id(&t, "Grizzly Bears")).unwrap_or_else(|| panic!("{}", log(&t)));
    assert_eq!((m.p, m.t, m.kw & HASTE != 0, gone(&t, 0, "Grizzly Bears"), in_gy(&t, 0, "Grizzly Bears")), (3, 3, true, 1, 0));
    let x = m.id;
    kill(&mut t, x);
    assert_eq!((there(&t, 0, "Grizzly Bears"), gone(&t, 0, "Grizzly Bears"), in_gy(&t, 0, "Grizzly Bears")), (0, 0, 1), "{}", log(&t));
}
#[test]
fn elvish_guidance_counts_elves() {
    let mut t = table(&["Elvish Guidance"]);
    let f = on(&mut t, 0, "Forest");
    let g = on(&mut t, 0, "Elvish Guidance");
    let i = at(&t, g);
    t.0.bf[i].attached = f;
    t.0.refresh();
    let c = |t: &T, s: &str| t.0.can_pay(0, &Cost::try_from(s.to_string()).unwrap(), None, 0);
    assert!(c(&t, "{G}") && !c(&t, "{G}{G}"));
    for q in [1, 2] { on(&mut t, q, "Llanowar Elves"); }
    t.0.refresh();
    assert!(c(&t, "{G}{G}{G}") && !c(&t, "{4}"));
}
#[test]
fn mayhem_waits_for_a_spell() {
    let mut t = table(&["Tempt with Mayhem"]);
    main1(&mut t, 0);
    lands(&mut t, 0, "Mountain", 3);
    hold(&mut t, 0, "Tempt with Mayhem");
    for q in 1..4 { on(&mut t, q, "Grizzly Bears"); }
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert!(in_gy(&t, 0, "Tempt with Mayhem") == 0 || said(&t, "copies") || said(&t, "copy"), "{}", log(&t));
}
#[test]
fn resources_are_squandered() {
    let mut t = table(&["Squandered Resources", "Ancient Tomb"]);
    main1(&mut t, 0);
    let s = on(&mut t, 0, "Squandered Resources");
    assert!(!usable(&mut t, s, 0), "no land");
    for (n, k) in [("Forest", 4), ("Ancient Tomb", 5)] {
        let l = on(&mut t, 0, n);
        let i = at(&t, l);
        t.0.bf[i].tapped = true;
        t.0.act(0, Action::Ability(s, 0, l as i32));
        assert!(t.0.pl[0].pool[k] == 1 && t.0.idx(l).is_none(), "{:?} {}", t.0.pl[0].pool, log(&t));
        t.0.pl[0].pool = [0; 6];
    }
}
#[test]
fn an_engine_makes_vehicles_kin() {
    let mut t = table(&["Lifecraft Engine", "Golden Argosy", "Universal Automaton"]);
    let e = on(&mut t, 0, "Lifecraft Engine");
    let (a, u) = (on(&mut t, 0, "Golden Argosy"), on(&mut t, 0, "Universal Automaton"));
    assert_eq!(pt(&t, u), (2, 2), "a changeling is of every type");
    for x in [e, a] { let i = at(&t, x); t.0.bf[i].crewed = true }
    t.0.refresh();
    assert_eq!((pt(&t, a), pt(&t, e)), ((4, 7), (4, 4)));
}
#[test]
fn a_cybership_takes_two_cards() {
    let mut t = table(&["Cybership"]);
    let s = on(&mut t, 0, "Cybership");
    let i = at(&t, s);
    t.0.bf[i].crewed = true;
    t.0.refresh();
    stock(&mut t, 1, &["Serra Angel", "Forest", "Island"]);
    strike(&mut t, 0, &[(s, 1)]);
    let of: Vec<(u32, u8, i32)> = t.0.bf.iter().filter(|m| m.ctrl == 0 && m.id != s).map(|m| (m.id, m.owner, m.p)).collect();
    assert_eq!((of.len(), of[0].1, of[0].2, t.0.pl[1].library.len()), (2, 1, 2, 1), "{}", log(&t));
    for x in &of { kill(&mut t, x.0) }
    assert_eq!((in_gy(&t, 1, "Serra Angel"), in_gy(&t, 1, "Forest")), (1, 1), "their owner's cards again");
}

// ---- what a fresh reader found
fn fight(t: &mut T, p: u8, att: &[(u32, u8)]) { t.0.active = p; t.0.phase = Phase::Combat; t.0.combats(Some(att.to_vec())); t.0.settle() }
fn away(t: &mut T, x: u32, how: How) { let i = at(t, x); t.0.leave(i, how); t.0.settle(); t.0.refresh() }
fn which(t: &T, p: u8, n: &str) -> u32 { t.0.bf.iter().rev().find(|m| m.ctrl == p && m.card == id(t, n)).unwrap_or_else(|| panic!("no {n}\n{}", log(t))).id }
fn many(t: &T, p: u8, n: &str) -> usize { t.0.bf.iter().filter(|m| m.ctrl == p && m.card == id(t, n)).count() }
/// Cast from hand with all the mana it may need.
fn play(t: &mut T, p: u8, n: &str, x: i32) { t.0.pl[p as usize].pool = [20; 6]; hold(t, p, n); let k = t.0.pl[p as usize].hand.len() - 1; t.0.act(p, Action::Cast(From::Hand(k), x)); t.0.settle(); t.0.refresh() }

#[test]
fn liliana_pays_for_x_and_brings_her_zombie() {
    let mut t = table(&["Liliana, Heretical Healer"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Liliana, Heretical Healer");
    let b = on(&mut t, 0, "Grizzly Bears");
    away(&mut t, b, How::Destroy);
    assert_eq!(many(&t, 0, "Zombie 2/2"), 1, "{}", log(&t));
    let w = which(&t, 0, "Liliana, Defiant Necromancer");
    bury(&mut t, 0, "Serra Angel");
    bury(&mut t, 0, "Grizzly Bears");
    assert!(!t.0.legal(0, Action::Ability(w, 1, 5)) && t.0.legal(0, Action::Ability(w, 1, 2)));
    t.0.act(0, Action::Ability(w, 1, 2)); t.0.settle();
    assert_eq!((perm(&t, w).charge, many(&t, 0, "Grizzly Bears")), (1, 1));
    assert!(!t.0.legal(0, Action::Ability(w, 0, 0)), "once a turn");
}
#[test]
fn raubahn_has_a_ward_of_his_own() {
    let mut t = table(&["Raubahn, Bull of Ala Mhigo", "Murder"]);
    let r = on(&mut t, 0, "Raubahn, Bull of Ala Mhigo");
    let p = pt(&t, r).0;
    main1(&mut t, 1);
    play(&mut t, 1, "Murder", 0);
    assert_eq!((life(&t, 1), many(&t, 0, "Raubahn, Bull of Ala Mhigo")), (40 - p, 0), "{}", log(&t));
}
#[test]
fn the_elk_is_bestowed_on_somebody_elses() {
    let mut t = table(&["Trickster's Elk"]);
    main1(&mut t, 0);
    hold(&mut t, 0, "Trickster's Elk");
    t.0.pl[0].pool = [20; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)) && t.0.legal(0, Action::Cast(From::Hand(0), 0)), "nothing to enchant");
    t.0.pl[0].hand.clear();
    let (own, a) = (on(&mut t, 0, "Serra Angel"), on(&mut t, 1, "Serra Angel"));
    play(&mut t, 0, "Trickster's Elk", 1);
    assert_eq!((pt(&t, a), pt(&t, own)), ((3, 3), (4, 4)), "{}", log(&t));
    assert_eq!(perm(&t, a).kw & FLYING, 0);
    away(&mut t, a, How::Exile);
    let e = which(&t, 0, "Trickster's Elk");
    assert!(perm(&t, e).types & CREATURE != 0 && perm(&t, e).attached == 0, "a creature again");
}
#[test]
fn kayas_tokens_come_twice_this_turn() {
    let mut t = table(&["Kaya, Geist Hunter", "Raise the Alarm"]);
    main1(&mut t, 0);
    let k = on(&mut t, 0, "Kaya, Geist Hunter");
    t.0.act(0, Action::Ability(k, 1, 0)); t.0.settle();
    play(&mut t, 0, "Raise the Alarm", 0);
    play(&mut t, 1, "Raise the Alarm", 0);
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0).count(), 5, "{}", log(&t));
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 1).count(), 2);
}
#[test]
fn arcane_heist_goes_on_as_a_cipher() {
    let mut t = table(&["Arcane Heist"]);
    main1(&mut t, 0);
    let b = on(&mut t, 0, "Grizzly Bears");
    bury(&mut t, 1, "Divination");
    bury(&mut t, 2, "Divination");
    play(&mut t, 0, "Arcane Heist", 0);
    assert_eq!(hand(&t, 0), 2);
    fight(&mut t, 0, &[(b, 3)]);
    assert_eq!(hand(&t, 0), 4, "{}", log(&t));
}
#[test]
fn kujata_burns_for_what_was_discarded() {
    let mut t = table(&["Summon: Kujata"]);
    main1(&mut t, 0);
    let k = on(&mut t, 0, "Summon: Kujata");
    let i = at(&t, k);
    t.0.bf[i].charge = 2;
    hold(&mut t, 0, "Serra Angel");
    t.0.bf[i].charge = 3; t.0.lore(k, 3); t.0.settle();
    assert_eq!((life(&t, 1), life(&t, 3), hand(&t, 0)), (35, 35, 2), "{}", log(&t));
}
#[test]
fn what_rakdos_took_is_gone_after_the_end_step() {
    let mut t = table(&["Rakdos, the Muscle"]);
    main1(&mut t, 0);
    let r = on(&mut t, 0, "Rakdos, the Muscle");
    on(&mut t, 0, "Grizzly Bears");
    t.0.act(0, Action::Ability(r, 0, 0)); t.0.settle();
    let turn = t.0.turn;
    assert!(t.0.pl[0].exile.len() == 2 && t.0.pl[0].exile.iter().all(|e| e.until == turn), "{}", log(&t));
    // in somebody else's turn: until his own next one ends
    t.0.pl[0].exile.clear();
    (t.0.active, t.0.turn) = (1, turn + 1);
    let b = on(&mut t, 0, "Grizzly Bears");
    away(&mut t, b, How::Sacrifice);
    assert!(t.0.pl[0].exile.len() == 2 && t.0.pl[0].exile.iter().all(|e| e.until == turn + 4), "{}", log(&t));
}
#[test]
fn shadow_of_mortality_is_never_dearer() {
    let mut t = table(&["Shadow of Mortality"]);
    hold(&mut t, 0, "Shadow of Mortality");
    let cost = |t: &T| t.0.spell_cost(0, id(t, "Shadow of Mortality"), From::Hand(0), 0).mv();
    t.0.pl[0].life = 60;
    assert_eq!(cost(&t), 15);
    t.0.pl[0].life = 33;
    assert_eq!(cost(&t), 8);
}
#[test]
fn lozhan_sees_the_adventure_and_not_its_creature() {
    let mut t = table(&["Lozhan, Dragons' Legacy", "Tlincalli Hunter"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Lozhan, Dragons' Legacy");
    let all = |t: &T| (1..4).map(|q| life(t, q)).sum::<i32>();
    play(&mut t, 0, "Tlincalli Hunter", 0);
    assert_eq!(all(&t), 120, "{}", log(&t));
    bury(&mut t, 0, "Grizzly Bears");
    play(&mut t, 0, "Tlincalli Hunter", HALF);
    assert!(all(&t) < 120, "{}", log(&t));
}
#[test]
fn a_food_for_each_player_attacked() {
    let mut t = table(&["Apothecary White"]);
    let a = on(&mut t, 0, "Apothecary White");
    let (b, c) = (on(&mut t, 0, "Grizzly Bears"), on(&mut t, 0, "Grizzly Bears"));
    fight(&mut t, 0, &[(a, 1), (b, 1), (c, 2)]);
    assert_eq!(many(&t, 0, "Food"), 2, "{}", log(&t));
}
#[test]
fn rocco_sees_lands_from_exile() {
    let mut t = table(&["Rocco, Street Chef"]);
    let r = on(&mut t, 0, "Rocco, Street Chef");
    main1(&mut t, 1);
    let f = id(&t, "Forest");
    t.0.pl[1].land_drops = 2;
    t.0.pl[1].exile.push(Playable { card: f, until: 99, burn: 0, free: false, owner: 1, any: false, by: 0 });
    t.0.act(1, Action::Land(From::Exile(0))); t.0.settle();
    assert_eq!((many(&t, 0, "Food"), perm(&t, r).counters), (1, 1), "{}", log(&t));
    hold(&mut t, 1, "Forest");
    t.0.act(1, Action::Land(From::Hand(0))); t.0.settle();
    assert_eq!(many(&t, 0, "Food"), 1, "from hand: nothing");
}
#[test]
fn what_carnage_raises_has_to_attack() {
    let mut t = table(&["Carnage, Crimson Chaos"]);
    main1(&mut t, 0);
    bury(&mut t, 0, "Grizzly Bears");
    play(&mut t, 0, "Carnage, Crimson Chaos", 0);
    let b = which(&t, 0, "Grizzly Bears");
    assert!(perm(&t, b).kw & MUST_ATTACK != 0);
    t.0.end_turn();
    let i = at(&t, b);
    t.0.bf[i].sick = false;
    t.0.refresh();
    assert!(perm(&t, b).kw & MUST_ATTACK != 0, "for good");
    fight(&mut t, 0, &[(b, 1)]);
    assert_eq!(many(&t, 0, "Grizzly Bears"), 0, "{}", log(&t));
}
#[test]
fn the_idol_annihilates_once_it_is_a_creature() {
    let mut t = table(&["Idol of False Gods"]);
    let x = on(&mut t, 0, "Idol of False Gods");
    for _ in 0..3 { on(&mut t, 1, "Forest"); }
    let i = at(&t, x);
    t.0.bf[i].counters = 8;
    t.0.refresh();
    assert_eq!(pt(&t, x), (8, 8));
    fight(&mut t, 0, &[(x, 1)]);
    assert_eq!((many(&t, 1, "Forest"), life(&t, 1)), (1, 32), "{}", log(&t));
}
#[test]
fn airbending_another_means_another() {
    let mut t = table(&["Aang, Airbending Master", "Aang, the Last Airbender"]);
    main1(&mut t, 0);
    let a = on(&mut t, 0, "Serra Angel");
    play(&mut t, 0, "Aang, Airbending Master", 0);
    assert!(t.0.idx(a).is_none(), "the only other creature\n{}", log(&t));
    assert_eq!((many(&t, 0, "Aang, Airbending Master"), t.0.pl[0].exile.len()), (1, 1));
    // "up to one": its own stays; alone it finds nothing
    play(&mut t, 0, "Aang, the Last Airbender", 0);
    assert_eq!((many(&t, 0, "Aang, Airbending Master"), many(&t, 0, "Aang, the Last Airbender")), (1, 1), "{}", log(&t));
    for seed in 0..12 {
        let mut t = table(&["Aang, Airbending Master"]);
        main1(&mut t, 0);
        t.0.human = Some(Box::new(crate::human::Human { auto: Some((crate::human::Auto::Random(Rng(seed + 1)), vec![])), ..crate::human::Human::new(0, vec![]) }));
        play(&mut t, 0, "Aang, Airbending Master", 0);
        assert_eq!(many(&t, 0, "Aang, Airbending Master"), 1);
    }
}
#[test]
fn reyhan_sees_a_commander_go_home() {
    let mut t = table(&["Reyhan, Last of the Abzan"]);
    let r = on(&mut t, 0, "Reyhan, Last of the Abzan");
    let had = perm(&t, r).counters;
    let c = on(&mut t, 0, "Isamaru, Hound of Konda");
    let b = on(&mut t, 0, "Grizzly Bears");
    for x in [c, b] { let i = at(&t, x); t.0.bf[i].counters += 2; }
    t.0.refresh();
    away(&mut t, b, How::Exile);
    assert_eq!(t.0.bf.iter().filter(|m| m.id == r).map(|m| m.counters).sum::<i32>(), had, "exiled: nothing");
    away(&mut t, c, How::Exile);
    assert!(t.0.pl[0].cmd_zone, "{}", log(&t));
    assert_eq!(t.0.bf.iter().map(|m| m.counters).sum::<i32>(), had + 2, "{}", log(&t));
}
#[test]
fn tapping_a_creature_aims_at_it() {
    let mut t = table(&["Hylda's Crown of Winter", "Diffusion Sliver"]);
    let s = on(&mut t, 0, "Diffusion Sliver");
    let h = on(&mut t, 1, "Hylda's Crown of Winter");
    for _ in 0..5 { on(&mut t, 1, "Forest"); }
    main1(&mut t, 1);
    t.0.act(1, Action::Ability(h, 0, 0)); t.0.settle();
    let used = t.0.bf.iter().filter(|m| m.ctrl == 1 && m.types & LAND != 0 && m.tapped).count();
    assert_eq!((used, perm(&t, s).tapped), (2, true), "{}", log(&t));
}
#[test]
fn zenos_weakens_without_a_friend() {
    let mut t = table(&["Zenos yae Galvus"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Grizzly Bears");
    play(&mut t, 0, "Zenos yae Galvus", 0);
    assert_eq!((many(&t, 0, "Grizzly Bears"), many(&t, 0, "Zenos yae Galvus")), (0, 1), "{}", log(&t));
}
#[test]
fn grave_betrayal_adds_black() {
    let mut t = table(&["Grave Betrayal"]);
    main1(&mut t, 0);
    on(&mut t, 0, "Grave Betrayal");
    let a = on(&mut t, 1, "Serra Angel");
    away(&mut t, a, How::Destroy);
    t.0.end_turn();
    let a = which(&t, 0, "Serra Angel");
    assert_eq!(t.0.view(at(&t, a)).colors & 31, 5, "white and black\n{}", log(&t));
}
