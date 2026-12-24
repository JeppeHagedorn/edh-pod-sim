//! Brago's endless loop against boards made of real decks: what it leaves, card by card and in pairs.
use super::*;

pub const TAKERS: [&str; 7] = ["Venser, Shaper Savant", "Riptide Gearhulk", "Aether Channeler", "Reality Acid", "Detention Sphere", "Grasp of Fate", "Skyclave Apparition"];
const FOES: [[&str; 3]; 12] = [["lathliss", "ghalta", "wort"], ["giada", "gisa", "sai"], ["zaffai", "borg", "satya"], ["gornog", "hermes", "sidisi"], ["hapatra", "alexios", "lightpaws"],
    ["shigeki", "xyris", "loki"], ["magar", "irenicus", "lathliss"], ["wort", "giada", "gornog"], ["lathliss", "lathliss", "wort"], ["satya", "ghalta", "gisa"], ["sidisi", "borg", "hapatra"], ["irenicus", "lightpaws", "sai"]];

/// Nonland permanents and lands left to the opponents, and the life left (-99: dead).
pub fn left(cards: &[&str], foes: usize, life: i32) -> (usize, usize, i32) { left_of(cards, FOES[foes], foes, life) }
/// `pick`: which ten cards of each deck are on the battlefield.
pub fn left_of(cards: &[&str], f: [&str; 3], pick: usize, life: i32) -> (usize, usize, i32) {
    let k = |s: &str| db().decks.iter().position(|d| d.slug == s).unwrap();
    let mut g = Game::new(db(), set(), &[k("brago"), k(f[0]), k(f[1]), k(f[2])], 7);
    g.turn = 41;
    let mut t = T(g);
    let brago = t.put(0, "Brago, King Eternal", 1);
    for q in 1..4u8 {
        let d = &db().decks[k(f[q as usize - 1])];
        let mut names: Vec<&str> = d.cards.iter().map(|&c| &db().cards[c as usize]).filter(|c| c.types & (CREATURE | ARTIFACT | ENCHANTMENT) != 0 && c.types & LAND == 0 && c.r.equip.is_none()).map(|c| c.name.as_str()).collect();
        names.sort();
        names.dedup();
        // (another ten for each table, the same ones for every version)
        let step = 1 + (pick * 5 + q as usize * 3) % 7;
        let n = names.len();
        let mut at = pick * 11 + q as usize;
        for _ in 0..10 { at += step; t.put(q, names[at % n], 1); }
        t.put(q, &db().cards[d.commander as usize].name, 1);
        t.put(q, "Goblin 1/1", 2);
        t.put(q, "Forest", 5);
    }
    for n in ["Strionic Resonator", "Sol Ring"].iter().chain(cards) { t.put(0, n, 1); }
    t.0.pl[0].life = life;
    for q in 1..4 { t.0.pl[q].life = 40; t.0.pl[q].hand.clear(); }
    if std::env::var("LOG").is_ok() { t.0.log = Some(vec![]) }
    t.0.connects(brago, 1);
    for l in t.0.log.iter().flatten() { eprintln!("{l}") }
    let of = |land: bool| t.0.bf.iter().filter(|m| m.ctrl != 0 && (m.types & LAND != 0) == land).count();
    if std::env::var("LEFT").is_ok() { for m in &t.0.bf { if m.ctrl != 0 { eprintln!("   {} {}", m.ctrl, t.0.def(m.card).name) } } }
    (of(false), of(true), if t.0.pl[0].alive { t.0.pl[0].life } else { -99 })
}
/// The whole table (`FOES`, `LIFE`, `CARDS`: only these), for comparing two versions:
/// `cargo test --profile quick loop_table -- --ignored --nocapture`.
#[test]
#[ignore]
fn loop_table() {
    let only = |k: &str, v: String| std::env::var(k).map_or(true, |x| x == v);
    for foes in 0..FOES.len() { for life in [40, 15, 6] { for a in 0..7 { for b in a..7 {
        if !only("FOES", foes.to_string()) || !only("LIFE", life.to_string()) || !only("CARDS", format!("{a}{b}")) { continue }
        let cards: Vec<&str> = if a == b { vec![TAKERS[a]] } else { vec![TAKERS[a], TAKERS[b]] };
        let t0 = std::time::Instant::now();
        let (n, l, life_left) = left(&cards, foes, life);
        println!("\nROW {foes} {life} {a}{b} {n} {l} {life_left} {}", t0.elapsed().as_millis());
    } } } }
}
