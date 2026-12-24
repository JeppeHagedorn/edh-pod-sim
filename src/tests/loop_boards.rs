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
/// Boards made of real decks. (All cards and pairs against twelve tables: `loop_table`.)
#[test]
fn full_boards_go_home() {
    for foes in [8, 9] { for life in [40, 15, 6] {
        let r = loop_table::left(&["Venser, Shaper Savant"], foes, life);
        assert!(r.2 > 0 && r.0 + r.1 <= 1, "{foes} {life}: {r:?}");
    } }
}
