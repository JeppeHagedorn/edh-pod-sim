//! Brago's endless loop goes on until the boards are empty: only what really costs too much stays.
use super::*;

/// The board of the opponents, repeated for each of `foes`; what is left of it (lands and others) and Brago's life.
fn swept(cards: &[&str], life: i32, foes: u8, board: &[(&str, usize)]) -> (usize, usize, i32) {
    let k = |s: &str| db().decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db(), set(), &[k("brago"), k("lathliss"), k("wort"), k("ghalta")], 5));
    t.0.turn = 41;
    let brago = t.put(0, "Brago, King Eternal", 1);
    for q in 1..=foes { for &(n, k) in board { t.put(q, n, k); } }
    for n in ["Strionic Resonator", "Sol Ring"].iter().chain(cards) { t.put(0, n, 1); }
    for p in &mut t.0.pl { p.hand.clear(); }
    t.0.pl[0].life = life;
    if std::env::var("LOG").is_ok() { t.0.log = Some(vec![]) }
    t.0.connects(brago, 1);
    for l in t.0.log.iter().flatten() { eprintln!("{l}") }
    let of = |land: bool| t.0.bf.iter().filter(|m| m.ctrl != 0 && (m.types & LAND != 0) == land).count();
    (of(true), of(false), if t.0.pl[0].alive { t.0.pl[0].life } else { -99 })
}
const REGENTS: [(&str, usize); 5] = [("Mountain", 5), ("Thunderbreak Regent", 1), ("Leyline Tyrant", 1), ("Dragon Tempest", 1), ("Arcane Signet", 1)];
const DRAGONS: [(&str, usize); 6] = [("Mountain", 5), ("Lathliss, Dragon Queen", 1), ("Leyline Tyrant", 1), ("Dragon Tempest", 1), ("Arcane Signet", 1), ("Dragon 5/5", 2)];

#[test]
fn the_loop_goes_on_when_a_round_costs_life() {
    let (land, other, life) = swept(&["Venser, Shaper Savant"], 40, 3, &REGENTS);
    assert_eq!((land, other), (0, 0));
    assert!(life >= 22, "{life}");
}
#[test]
fn a_thorn_on_one_board_leaves_no_board_standing() {
    let mut board = DRAGONS.to_vec();
    board.push(("Metropolis Reformer", 1));
    let r = swept(&["Venser, Shaper Savant", "Grasp of Fate"], 40, 3, &board);
    assert_eq!((r.0, r.1), (0, 0), "{r:?}");
    let r = swept(&["Venser, Shaper Savant"], 12, 1, &board);
    assert_eq!((r.0, r.1), (0, 0), "{r:?}");
    assert!(r.2 > 0);
}
#[test]
fn the_sphere_leaves_to_the_acid_what_it_enchants() {
    let goblins = [("Mountain", 5), ("Goblin Lackey", 3), ("Goblin Chieftain", 1), ("Sol Ring", 1)];
    for board in [&DRAGONS[..], &goblins] {
        let r = swept(&["Reality Acid", "Detention Sphere"], 40, 3, board);
        assert_eq!((r.0, r.1), (0, 0), "{r:?}");
    }
}
#[test]
fn the_loop_takes_what_could_answer_it_first_and_what_would_sweep_it_last() {
    // each Goblin given up in answer would cost a permanent: the Bombardment is gone before that adds up
    let r = swept(&["Venser, Shaper Savant"], 40, 1, &[("Mountain", 5), ("Goblin Bombardment", 1), ("Boggart Mischief", 1), ("Goblin 1/1", 6), ("Sol Ring", 1)]);
    assert_eq!((r.0, r.1), (0, 0), "{r:?}");
    assert!(r.2 > 30, "{r:?}");
    // the Disk destroys everything in answer to being taken: by then nothing else is left
    let r = swept(&["Venser, Shaper Savant"], 40, 1, &[("Mountain", 5), ("Nevinyrral's Disk", 1), ("Arcane Signet", 3), ("Goblin 1/1", 3)]);
    assert_eq!((r.0, r.1), (0, 0), "{r:?}");
}
#[test]
fn the_loop_does_not_cost_the_last_points_of_life() {
    for cards in [&["Venser, Shaper Savant"][..], &["Riptide Gearhulk"], &["Grasp of Fate"], &["Reality Acid", "Detention Sphere"]] {
        for life in [3, 6, 15] {
            // (without Leyline Tyrant: its controller may answer its death with as much damage as there is mana)
            let r = swept(cards, life, 3, &[("Mountain", 5), ("Thunderbreak Regent", 1), ("Dragon 5/5", 2), ("Arcane Signet", 1)]);
            assert!(r.2 > 0, "{cards:?} {life}: {r:?}");
        }
    }
}
const FULL: [(&str, usize); 7] = [("Mountain", 5), ("Arcane Signet", 1), ("Sol Ring", 1), ("Mind Stone", 1), ("Utvara Hellkite", 1), ("Scourge of Valkas", 1), ("Skyline Despot", 1)];
/// Three opponents with full boards, the first so many of them with one card more.
fn swept_with(cards: &[&str], life: i32, extra: &[&str], who: std::ops::RangeInclusive<u8>) -> (usize, usize, i32) {
    let k = |s: &str| db().decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db(), set(), &[k("brago"), k("lathliss"), k("wort"), k("ghalta")], 5));
    t.0.turn = 41;
    let brago = t.put(0, "Brago, King Eternal", 1);
    for q in 1..4 {
        for (n, k) in FULL { t.put(q, n, k); }
        if who.contains(&q) { for e in extra { t.put(q, e, 1); } }
    }
    for n in ["Strionic Resonator", "Sol Ring"].iter().chain(cards) { t.put(0, n, 1); }
    for p in &mut t.0.pl { p.hand.clear(); }
    t.0.pl[0].life = life;
    if std::env::var("LOG").is_ok() { t.0.log = Some(vec![]) }
    t.0.connects(brago, 1);
    for l in t.0.log.iter().flatten() { eprintln!("{l}") }
    let of = |land: bool| t.0.bf.iter().filter(|m| m.ctrl != 0 && (m.types & LAND != 0) == land).count();
    (of(true), of(false), if t.0.pl[0].alive { t.0.pl[0].life } else { -99 })
}
/// Voracious Varmint destroys Sol Ring or the taker as it is taken, once: by then nothing else is left.
#[test]
fn one_shots_are_taken_last() {
    for extra in ["Voracious Varmint", "Yavimaya Steelcrusher", "Goblin Cratermaker"] { for life in [40, 15, 7] {
        let r = swept_with(&["Riptide Gearhulk"], life, &[extra], 1..=1);
        assert!(r.1 == 0 && r.2 > 0, "{extra} {life}: {r:?}");
        let r = swept_with(&["Venser, Shaper Savant"], life, &[extra], 1..=1);
        assert_eq!((r.0, r.1), (0, 0), "{extra} {life}: {r:?}");
    } }
}
/// Alexios can't be sacrificed: the Acid goes to everything else first, and the loop ends.
#[test]
fn the_acid_gets_nothing_from_what_cant_be_sacrificed() {
    for life in [40, 7] {
        let r = swept_with(&["Reality Acid"], life, &["Alexios, Deimos of Kosmos"], 2..=3);
        assert_eq!((r.0, r.1, r.2), (0, 2, life), "{life}: {r:?}");
    }
}
/// Electro turns the mana that is left into damage as he goes: the lands go first, then he does no harm.
#[test]
fn electro_goes_when_his_mana_is_gone() {
    for cards in [&["Reality Acid"][..], &["Venser, Shaper Savant"]] {
        let r = swept_with(cards, 7, &["Electro, Assaulting Battery"], 1..=1);
        assert_eq!(r, (0, 0, 7), "{cards:?}");
    }
}
/// What drains as creatures die costs a few points a round: gone, the loop goes on to the end.
#[test]
fn a_loop_that_bleeds_takes_what_makes_it_bleed() {
    for cards in [&["Reality Acid", "Aether Channeler"][..], &["Reality Acid"]] { for life in [15, 10, 7] {
        let r = swept_with(cards, life, &["Zulaport Cutthroat", "Grave Venerations", "Pitiless Plunderer", "Meathook Massacre II"], 1..=1);
        assert!((r.0, r.1) == (0, 0) && r.2 > 0, "{cards:?} {life}: {r:?}");
        // (Blood Artist sees everybody's creatures die)
        let r = swept_with(cards, life, &["Blood Artist"], 1..=1);
        assert!((r.0, r.1) == (0, 0) && r.2 > 0, "Blood Artist, {cards:?} {life}: {r:?}");
    } }
}
/// Boards made of real decks. (All cards and pairs against twelve tables: `loop_table`.)
#[test]
fn full_boards_go_home() {
    for foes in [8, 9] { for life in [40, 15, 6] {
        let r = loop_table::left(&["Venser, Shaper Savant"], foes, life);
        assert!(r.2 > 0 && r.0 + r.1 <= 1, "{foes} {life}: {r:?}");
    } }
}
/// Tables, boards, cards and life at random (`FROM`, `N`: which numbers; `DECKS`, `CARDS`, `LIFE`: only these, separated by `|`), for comparing two versions on boards nobody looked at:
/// `cargo test --profile quick loop_random -- --ignored --nocapture`.
#[test]
#[ignore]
fn loop_random() {
    let num = |k: &str, d: u64| std::env::var(k).ok().and_then(|x| x.parse().ok()).unwrap_or(d);
    let (from, n) = (num("FROM", 0), num("N", 500));
    let decks: Vec<&str> = db().decks.iter().map(|d| d.slug.as_str()).filter(|&s| s != "brago").collect();
    let given = |k: &str| std::env::var(k).ok().map(|x| x.split('|').map(String::from).collect::<Vec<_>>());
    let (only, takers, lives) = (given("DECKS"), given("CARDS"), given("LIFE"));
    let decks: Vec<&str> = decks.into_iter().filter(|d| only.as_ref().is_none_or(|o| o.iter().any(|x| x == d))).collect();
    for seed in from..from + n {
        let mut x = seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0x5851_F42D_4C95_7F2D;
        let mut below = |n: usize| { for _ in 0..3 { x ^= x << 13; x ^= x >> 7; x ^= x << 17 } (x >> 20) as usize % n };
        let f = [0; 3].map(|_| decks[below(decks.len())]);
        let (pick, a, b) = (below(1000), below(7), below(7));
        let life = [40, 25, 15, 10, 7][below(5)];
        let cards: Vec<&str> = if a == b { vec![loop_table::TAKERS[a]] } else { vec![loop_table::TAKERS[a], loop_table::TAKERS[b]] };
        let cards = takers.as_ref().map_or(cards, |t| t.iter().map(|x| x.as_str()).collect());
        let life = lives.as_ref().map_or(life, |l| l[seed as usize % l.len()].parse().unwrap());
        let t0 = std::time::Instant::now();
        // (a few cards don't stay on a battlefield made by hand)
        let Ok(r) = std::panic::catch_unwind(|| loop_table::left_of(&cards, f, pick, life)) else { continue };
        println!("\nROW {seed} {}/{} {life} {a}{b} {} {} {} {}", f.join("/"), pick, r.0, r.1, r.2, t0.elapsed().as_millis());
    }
}
