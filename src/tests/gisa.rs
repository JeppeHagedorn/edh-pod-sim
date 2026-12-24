use super::*;

const Z: &str = "Zombie 2/2";
fn t() -> T {
    T::of("gisa")
}
fn use_(t: &mut T, id: u32, k: u8, x: u32) {
    let a = Action::Ability(id, k, x as i32);
    assert!(t.0.legal(0, a), "not usable");
    t.0.act(0, a);
}
fn gy(t: &mut T, p: usize, names: &[&str]) {
    for n in names {
        let c = t.c(n);
        t.0.pl[p].gy.push(c);
    }
}
fn kill(t: &mut T, id: u32) {
    let i = t.0.idx(id).unwrap();
    t.0.bf[i].dmg = 99;
    t.0.settle();
}
fn upkeep(t: &mut T) {
    t.0.active = 0;
    t.0.begin_turn();
}

#[test]
fn gisa_counts_boosted_power() {
    let mut t = t();
    let g = t.put(0, "Ghoulcaller Gisa", 1);
    t.put(0, "Swamp", 1);
    t.put(0, "Lord of the Accursed", 1);
    let c = t.put(0, "Champion of the Perished", 1);
    let i = t.0.idx(c).unwrap();
    t.0.bf[i].counters = 3; // 1 + 3 + 1 from the lord
    t.0.refresh();
    use_(&mut t, g, 0, c);
    assert_eq!(t.n(0, Z), 5);
}
#[test]
fn the_pilot_feeds_gisa_well() {
    // with the Muse at low life or a big body around, some sacrifice is worth it: a 6/6 makes six Zombies
    let mut t = t();
    let g = t.put(0, "Ghoulcaller Gisa", 1);
    t.put(0, "Swamp", 1);
    t.put(0, "Gravecrawler", 1);
    let b = t.put(0, "Josu Vess, Lich Knight", 1);
    let i = t.0.idx(b).unwrap();
    t.0.bf[i].tp = 6;
    t.0.refresh();
    t.0.main_phase();
    assert!(t.0.bf[t.0.idx(g).unwrap()].tapped);
    assert_eq!(t.n(0, Z), 10);
}
#[test]
fn sacrifice_outlets_and_death_triggers() {
    let mut t = t();
    let a = t.put(0, "Ayara, First of Locthwain", 1);
    for n in ["Midnight Reaper", "Undead Augur", "Headless Rider", "Open the Graves", "Vengeful Dead"] { t.put(0, n, 1); }
    let c = t.put(0, "Gravecrawler", 1);
    use_(&mut t, a, 0, c);
    // Ayara, Reaper and Augur each draw; Rider and Open the Graves each make a Zombie, for which Ayara drains
    assert_eq!(t.0.pl[0].hand.len(), 3);
    assert_eq!(t.n(0, Z), 2);
    assert_eq!(t.life(1), 40 - 1 - 2);
    assert_eq!(t.life(0), 40 - 2 + 2);
}
#[test]
fn tokens_dont_trigger_nontoken_abilities() {
    let mut t = t();
    let f = t.put(0, "Carrion Feeder", 1);
    for n in ["Midnight Reaper", "Undead Augur", "Headless Rider", "Open the Graves"] { t.put(0, n, 1); }
    let z = t.put(0, Z, 1);
    use_(&mut t, f, 0, z);
    assert_eq!((t.0.pl[0].hand.len(), t.n(0, Z)), (1, 0)); // the Augur only
    assert_eq!(t.pt(f), (2, 2));
}
#[test]
fn gravecrawler_loop() {
    let mut t = t();
    let f = t.put(0, "Carrion Feeder", 1);
    t.put(0, "Diregraf Colossus", 1);
    t.put(0, "Bontu's Monument", 1);
    t.put(0, "Swamp", 2);
    let c = t.put(0, "Gravecrawler", 1);
    use_(&mut t, f, 0, c);
    for k in 1..=2 {
        let a = Action::Cast(From::Gy(0), 0);
        assert!(t.0.legal(0, a));
        t.0.act(0, a);
        assert_eq!((t.n(0, Z), t.life(1), t.life(0)), (k, 40 - k as i32, 40 + k as i32));
        let c = t.0.bf.iter().find(|m| m.card == t.c("Gravecrawler")).unwrap().id;
        use_(&mut t, f, 0, c);
    }
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0))); // out of mana: no free loop
}
#[test]
fn gravecrawler_needs_a_zombie() {
    let mut t = t();
    gy(&mut t, 0, &["Gravecrawler"]);
    t.put(0, "Swamp", 1);
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    t.put(0, Z, 1);
    assert!(t.0.legal(0, Action::Cast(From::Gy(0), 0)));
}
#[test]
fn tokens_are_zombies_for_everything() {
    let mut t = t();
    let ch = t.put(0, "Champion of the Perished", 1);
    let b = t.put(0, "Death Baron", 1);
    t.put(1, "Nogi, Draco-Zealot", 1); // 3/3
    t.put(0, "Noxious Ghoul", 1);
    t.put(0, "Swamp", 5);
    t.hand(0, "Liliana's Mastery");
    t.cast(0);
    assert_eq!(t.n(0, Z), 2);
    assert_eq!(t.pt(ch), (1 + 2 + 2, 5)); // counters, Baron, Mastery
    assert_eq!(t.pt(b), (3, 3));
    let z = t.0.bf.iter().find(|m| m.card == t.c(Z)).unwrap();
    assert_eq!((z.p, z.kw & DEATHTOUCH), (4, DEATHTOUCH));
    let n = t.0.bf.iter().find(|m| m.ctrl == 1).unwrap();
    assert_eq!((n.p, n.t), (1, 1)); // twice -1/-1
}
#[test]
fn endless_ranks_and_muse() {
    let mut t = t();
    t.put(0, "Endless Ranks of the Dead", 1);
    t.put(0, Z, 5);
    upkeep(&mut t);
    assert_eq!(t.n(0, Z), 7);
    let mut t = T::of("gisa");
    t.put(0, "Graveborn Muse", 1);
    t.put(0, Z, 3);
    upkeep(&mut t);
    assert_eq!((t.life(0), t.0.pl[0].hand.len()), (36, 5));
}
#[test]
fn the_pilot_wont_die_to_its_muse() {
    let mut t = t();
    t.put(0, "Swamp", 4);
    t.put(0, Z, 6);
    t.0.pl[0].life = 6;
    t.0.pl[0].cmd_zone = false;
    t.hand(0, "Graveborn Muse");
    t.0.main_phase();
    assert_eq!(t.n(0, "Graveborn Muse"), 0);
}
#[test]
fn gray_merchant_devotion() {
    let mut t = t();
    t.put(0, "Phyrexian Arena", 1); // BB
    t.put(0, "Undead Augur", 1); // BB
    t.put(0, "Swamp", 5);
    t.hand(0, "Gray Merchant of Asphodel"); // BB
    t.cast(0);
    assert_eq!((t.life(1), t.life(2), t.life(3), t.life(0)), (34, 34, 34, 58));
}
#[test]
fn zul_ashur_casts_from_the_graveyard() {
    let mut t = t();
    let z = t.put(0, "Zul Ashur, Lich Lord", 1);
    t.put(0, "Diregraf Colossus", 1);
    t.put(0, "Swamp", 6);
    gy(&mut t, 0, &["Gravecrawler", "Grave Titan", "Gray Merchant of Asphodel"]);
    assert!(!t.0.legal(0, Action::Cast(From::Gy(2), 0)));
    use_(&mut t, z, 0, 0);
    assert_eq!((t.n(0, "Gray Merchant of Asphodel"), t.n(0, Z)), (1, 1)); // the Titan is no Zombie; Colossus saw the cast
    assert_eq!(t.untapped(0), 3); // Colossus, one Swamp, the Merchant (its token is tapped)
}
#[test]
fn zul_ashur_ward_costs_life() {
    let mut t = T::new();
    t.put(1, "Zul Ashur, Lich Lord", 1);
    t.put(0, "Mountain", 1);
    t.hand(0, "Lightning Bolt");
    t.0.pl[1].life = 400; // the face isn't tempting
    t.0.pl[2].life = 400;
    t.0.pl[3].life = 400;
    t.cast(0);
    assert_eq!((t.n(1, "Zul Ashur, Lich Lord"), t.life(0)), (0, 38));
}
#[test]
fn oversold_cemetery() {
    let mut t = t();
    t.put(0, "Oversold Cemetery", 1);
    gy(&mut t, 0, &["Gravecrawler", "Grave Titan", "Carrion Feeder"]);
    upkeep(&mut t);
    assert_eq!(t.0.pl[0].gy.len(), 3);
    gy(&mut t, 0, &["Undead Butler"]);
    upkeep(&mut t);
    assert!(t.0.pl[0].hand.contains(&t.c("Grave Titan")));
}
#[test]
fn undead_butler() {
    let mut t = t();
    let b = t.put(0, "Undead Butler", 1);
    gy(&mut t, 0, &["Gray Merchant of Asphodel", "Swamp"]);
    kill(&mut t, b);
    assert_eq!(t.0.pl[0].hand, vec![t.c("Gray Merchant of Asphodel")]);
    assert_eq!(t.0.pl[0].gy, vec![t.c("Swamp")]);
}
#[test]
fn kalitas_replaces_deaths() {
    let mut t = t();
    let k = t.put(0, "Kalitas, Traitor of Ghet", 1);
    let a = t.put(1, "Atsushi, the Blazing Sky", 1);
    t.put(2, "Dragon 5/5", 1);
    kill(&mut t, a);
    assert_eq!((t.n(0, Z), t.n(1, "Treasure"), t.0.pl[1].gy.len(), t.0.pl[1].exile.len()), (1, 0, 0, 0)); // no death trigger
    // edicts too, but not for tokens
    t.put(1, "Nogi, Draco-Zealot", 1);
    t.put(0, "Swamp", 8);
    t.hand(0, "Syphon Flesh");
    t.cast(0);
    assert_eq!(t.n(0, Z), 1 + 1 + 2);
    assert_eq!(t.n(2, "Dragon 5/5"), 0);
    let z = t.0.bf.iter().find(|m| m.card == t.c(Z)).unwrap().id;
    use_(&mut t, k, 0, z);
    assert_eq!(t.pt(k), (5, 6));
}
#[test]
fn edicts_take_the_least_valuable() {
    let mut t = t();
    t.put(0, "Swamp", 3);
    t.put(0, "Carrion Feeder", 1);
    t.put(0, "Grave Titan", 1);
    t.put(1, "Leyline Tyrant", 1);
    t.put(1, "Dragonmaster Outcast", 1);
    t.hand(0, "Fleshbag Marauder");
    t.cast(0);
    assert_eq!((t.n(0, "Carrion Feeder"), t.n(0, "Grave Titan"), t.n(1, "Leyline Tyrant"), t.n(1, "Dragonmaster Outcast")), (0, 1, 1, 0));
}
#[test]
fn consumed_by_greed_takes_the_greatest() {
    let mut t = t();
    t.put(0, "Swamp", 3);
    t.put(1, "Dragon 6/6", 1);
    t.put(1, "Dragonmaster Outcast", 1);
    gy(&mut t, 0, &["Grave Titan"]);
    t.hand(0, "Consumed by Greed");
    t.cast(0);
    assert_eq!((t.n(1, "Dragon 6/6"), t.n(1, "Dragonmaster Outcast")), (0, 1));
    assert_eq!(t.0.pl[0].hand, vec![t.c("Grave Titan")]);
    assert_eq!((1..4).map(|p| t.0.pl[p].hand.len()).sum::<usize>(), 1);
}
#[test]
fn josu_kicked_and_not() {
    let mut t = t();
    t.put(0, "Swamp", 10);
    t.hand(0, "Josu Vess, Lich Knight");
    t.cast(1);
    assert_eq!((t.n(0, "Zombie Knight 2/2"), t.untapped(0)), (8, 9));
    let mut t = T::of("gisa");
    t.put(0, "Swamp", 4);
    t.hand(0, "Josu Vess, Lich Knight");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    t.cast(0);
    assert_eq!(t.n(0, "Zombie Knight 2/2"), 0);
}
#[test]
fn flashback_exiles() {
    let mut t = t();
    t.put(0, "Swamp", 11);
    t.hand(0, "Moan of the Unhallowed");
    t.cast(0);
    assert_eq!((t.n(0, Z), t.0.pl[0].gy.len()), (2, 1));
    let a = Action::Cast(From::Gy(0), 0);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!((t.n(0, Z), t.0.pl[0].gy.len(), t.0.pl[0].exile.len()), (4, 0, 0));
}
#[test]
fn army_is_tapped() {
    let mut t = t();
    t.put(0, "Swamp", 8);
    t.hand(0, "Army of the Damned");
    t.cast(0);
    assert_eq!((t.n(0, Z), t.untapped(0)), (13, 0));
}
#[test]
fn cryptbreaker_taps_sick_zombies() {
    let mut t = t();
    let c = t.put(0, "Cryptbreaker", 1);
    t.put(0, Z, 2);
    for m in &mut t.0.bf { m.sick = true }
    use_(&mut t, c, 1, 0);
    assert_eq!((t.0.pl[0].hand.len(), t.life(0), t.untapped(0)), (1, 39, 0));
}
#[test]
fn reaper_eats_an_opponents_creature_first() {
    let mut t = t();
    let c = t.put(0, "Cemetery Reaper", 1);
    t.put(0, "Swamp", 3);
    gy(&mut t, 0, &["Grave Titan"]);
    gy(&mut t, 1, &["Lightning Bolt", "Dragonmaster Outcast"]);
    use_(&mut t, c, 0, 0);
    assert_eq!((t.0.pl[0].gy.len(), t.0.pl[1].gy.len(), t.n(0, Z)), (1, 1, 1));
    assert_eq!(t.0.bf.last().map(|m| m.p), Some(3));
}
#[test]
fn swamps_count() {
    let mut t = t();
    t.put(0, "Swamp", 4);
    t.put(0, "Witch's Cottage", 1); // a Swamp
    t.put(1, "Dragon 5/5", 1);
    t.put(1, "Dragon 6/6", 1);
    t.hand(0, "Mutilate");
    t.cast(0);
    assert_eq!((t.n(1, "Dragon 5/5"), t.n(1, "Dragon 6/6")), (0, 1));
    let mut t = T::of("gisa");
    t.put(0, "Swamp", 5);
    t.put(1, "Dragon 5/5", 1);
    t.hand(0, "Consuming Corruption");
    t.cast(0);
    assert_eq!((t.n(1, "Dragon 5/5"), t.life(0)), (0, 45));
}
#[test]
fn bontu_draws_and_comes_back() {
    let mut t = t();
    t.put(0, "Swamp", 14);
    t.put(0, "Undead Augur", 1);
    t.hand(0, "God-Eternal Bontu");
    let lib = t.0.pl[0].library.len();
    t.cast(0);
    let gone = t.0.pl[0].gy.len();
    assert!(gone >= 3, "spare lands become cards: {gone}");
    assert_eq!(t.0.pl[0].library.len(), lib - gone);
    let b = t.0.bf.iter().find(|m| m.card == t.c("God-Eternal Bontu")).unwrap().id;
    kill(&mut t, b);
    let l = &t.0.pl[0].library;
    assert!(l[l.len() - 3..].contains(&t.c("God-Eternal Bontu")));
}
#[test]
fn razorlash_returns() {
    let mut t = t();
    gy(&mut t, 0, &["Razorlash Transmogrant"]);
    t.put(0, "Swamp", 2);
    let a = Action::GyAbility(0, 0);
    assert!(!t.0.legal(0, a));
    t.put(1, "War Room", 4);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!(t.0.bf.last().map(|m| (m.p, m.t)), Some((4, 2)));
    assert!(t.0.pl[0].gy.is_empty());
}
#[test]
fn graveyard_sizes() {
    let mut t = t();
    let w = t.put(0, "Wight of Precinct Six", 1);
    let s = t.put(0, "Soulless One", 1);
    gy(&mut t, 1, &["Anger", "Lightning Bolt", "Taurean Mauler"]); // the Mauler is a Zombie as well
    gy(&mut t, 0, &["Gravecrawler"]);
    t.0.refresh();
    assert_eq!((t.pt(w), t.pt(s)), ((3, 3), (4, 4)));
}
#[test]
fn conditional_tapped_lands() {
    let mut t = t();
    gy(&mut t, 0, &["Liliana's Reaver"]);
    t.hand(0, "Witch's Cottage");
    t.0.act(0, Action::Land(From::Hand(0)));
    assert!(t.0.bf[0].tapped && t.0.pl[0].gy.len() == 1);
    t.put(0, "Swamp", 2);
    t.0.pl[0].land_drops = 1;
    t.hand(0, "Witch's Cottage");
    t.0.act(0, Action::Land(From::Hand(0)));
    assert!(!t.0.bf.last().unwrap().tapped);
    assert_eq!(t.0.pl[0].library.last(), Some(&t.c("Liliana's Reaver")));
}
#[test]
fn marchesas_decree_and_reaver() {
    let mut t = T::new();
    t.put(1, "Marchesa's Decree", 1);
    let d = t.put(0, "Leyline Tyrant", 1);
    t.hit(&[(d, 1)]);
    assert_eq!((t.life(0), t.life(1)), (39, 36));
    let mut t = T::of("gisa");
    let r = t.put(0, "Liliana's Reaver", 1);
    t.hand(1, "Anger");
    t.hit(&[(r, 1)]);
    assert_eq!((t.0.pl[1].hand.len(), t.n(0, Z)), (0, 1));
}
#[test]
fn gisa_games_are_sound() {
    conserved(["gisa", "lathliss", "gisa", "lathliss"], 0..30);
}
#[test]
fn two_cards_for_two_mana_nobody_else_wants() {
    // a full hand of cards that cost too much: the draw may not hang on what the copy happens to find
    let mut cast = 0;
    for seed in 0..12 {
        let mut t = t();
        t.0.rng = Rng(seed);
        t.0.pl[0].hand.clear();
        t.put(0, "Swamp", 2);
        for n in ["Diregraf Colossus", "Mutilate", "Headless Rider", "Night's Whisper", "Marchesa's Decree", "Death Baron", "God-Eternal Bontu"] { t.hand(0, n); }
        t.0.phase = Phase::Main2;
        t.0.main_phase();
        cast += t.0.pl[0].hand.iter().all(|&c| t.0.def(c).name != "Night's Whisper") as u8;
    }
    assert!(cast >= 10, "{cast}"); // (6 when the cards drawn by the copy decided it)
}
#[test]
fn gravecrawler_goes_round_for_black_mana() {
    // {B} a round: each opponent loses 1 life; what kills all of them goes before anything else
    for (life, lands, wins) in [(5, 5, true), (6, 5, false)] {
        let mut t = T::of("gisa");
        t.0.pl[0].cmd_zone = false;
        t.put(0, "Carrion Feeder", 1);
        t.put(0, "Vengeful Dead", 1);
        t.put(0, "Swamp", lands);
        gy(&mut t, 0, &["Gravecrawler"]);
        t.hand(0, "Undead Augur");
        for q in 1..4 { t.0.pl[q].life = life }
        t.0.main_phase();
        assert_eq!(t.0.over && t.0.pl[0].alive, wins, "{life}");
    }
}
