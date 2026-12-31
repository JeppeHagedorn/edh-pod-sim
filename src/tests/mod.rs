//! Rules tests on hand-made positions. Player 0 is active, in the first main phase, with an empty hand.
use crate::db::*;
use crate::game::*;
use std::sync::OnceLock;

fn db() -> &'static Db {
    static D: OnceLock<Db> = OnceLock::new();
    // --- sephiroth (the same deck with the cards that were cut)
    let cuts = include_str!("sephiroth_cuts.json");
    let side = include_str!("vren_side.json");
    // --- hermes (the same)
    let gone = include_str!("hermes_cuts.json");
    // --- xyris and ivy (the list of Xyris that was twelve cards short)
    let before = include_str!("xyris_before.json");
    let ivy_side = include_str!("ivy_side.json");
    D.get_or_init(|| Db::load_with(".", &["ghalta", "giada", "gisa", "lathliss", "sai", "zaffai", "borg", "satya", "gornog", "hermes", "wort", "sidisi", "brago", "hapatra", "alexios", "lightpaws", "shigeki", "xyris", "loki", "magar", "irenicus", "alena", "kastral", "vren", "sephiroth", "axonil", "ivy"].map(String::from), vec![("cuts".into(), cuts.into()), ("vren_side".into(), side.into()), ("hermes_cuts".into(), gone.into()), ("xyris_before".into(), before.into()), ("ivy_side".into(), ivy_side.into()), ("board".into(), include_str!("axonil_board.json").into())]).unwrap())
}
fn set() -> &'static Settings {
    static S: OnceLock<Settings> = OnceLock::new();
    S.get_or_init(|| Settings { focus: 1.5, max_turns: 200 })
}
struct T(Game);
impl T {
    fn new() -> T {
        T::of("lathliss")
    }
    /// Player 0 plays this deck, the others Lathliss.
    fn of(deck: &str) -> T {
        let k = |s: &str| db().decks.iter().position(|d| d.slug == s).unwrap();
        let decks = [k(deck), k("lathliss"), k("lathliss"), k("lathliss")];
        let mut g = Game::new(db(), set(), &decks, 7);
        g.turn = 1;
        g.pl[0].land_drops = 1;
        T(g)
    }
    fn c(&self, n: &str) -> CardId {
        *self.0.db.index.get(n).unwrap_or_else(|| panic!("{n}"))
    }
    /// n permanents, no longer summoning sick, enter triggers dropped
    fn put(&mut self, p: u8, name: &str, n: usize) -> u32 {
        let c = self.c(name);
        // (a card from another deck brings its rules along)
        self.0.any |= crate::db::Any::of(&self.0.db.cards[c as usize]);
        let mut id = 0;
        for _ in 0..n {
            id = self.0.enter(c, p, p, 1, false, false, None);
            self.0.drop_triggers();
            let i = self.0.idx(id).unwrap();
            self.0.bf[i].sick = false;
            self.0.bf[i].tapped = false;
        }
        self.0.refresh();
        id
    }
    fn hand(&mut self, p: u8, name: &str) {
        let c = self.c(name);
        self.0.pl[p as usize].hand.push(c);
    }
    fn cast(&mut self, x: i32) {
        assert!(self.0.legal(0, Action::Cast(From::Hand(0), x)), "not castable");
        self.0.act(0, Action::Cast(From::Hand(0), x));
    }
    fn n(&self, p: u8, name: &str) -> usize {
        self.0.bf.iter().filter(|m| m.ctrl == p && m.card == self.c(name)).count()
    }
    fn pt(&self, id: u32) -> (i32, i32) {
        let m = &self.0.bf[self.0.idx(id).unwrap()];
        (m.p, m.t)
    }
    fn untapped(&self, p: u8) -> usize {
        self.0.bf.iter().filter(|m| m.ctrl == p && !m.tapped).count()
    }
    fn hit(&mut self, att: &[(u32, u8)]) {
        self.0.phase = Phase::Combat;
        self.0.combats(Some(att.to_vec()));
    }
    fn life(&self, p: usize) -> i32 {
        self.0.pl[p].life
    }
}

/// No card is ever lost or duplicated, and nothing the pilot tries leaks into the real game.
fn conserved(slugs: [&str; 4], seeds: std::ops::Range<u64>) {
    let deck = |s: [&str; 4]| s.map(|s| db().decks.iter().position(|d| d.slug == s).unwrap());
    for seed in seeds {
        let play = || {
            let mut g = Game::new(db(), set(), &deck(slugs), seed);
            g.mulligans();
            let mut trail = vec![];
            while !g.over && g.turn < 200 {
                g.begin_turn();
                g.finish_turn();
                for p in 0..4u8 {
                    let q = &g.pl[p as usize];
                    if !q.alive { continue }
                    let bf = g.bf.iter().filter(|m| m.owner == p && !g.def(m.orig.unwrap_or(m.card)).token && !m.myriad && !m.copy).count();
                    // (a merged permanent is more than one card)
                    let bf = bf + g.bf.iter().filter(|m| m.owner == p && !m.pile.is_empty()).map(|m| m.pile.iter().filter(|x| x.real.is_some()).count() as i32 - (!m.myriad && !m.copy) as i32).sum::<i32>() as usize;
                    let hid = g.bf.iter().filter(|m| m.hid_of == p && m.hidden.is_some()).count();
                    let known = bf + hid + q.hand.len() + q.library.len() + q.gy.len() + g.pl.iter().flat_map(|o| &o.exile).filter(|e| e.owner == p).count() + q.cmd_zone as usize + q.partner_zone as usize;
                    trail.push((known, q.life));
                    // cards exiled for good (unplayed impulse draws, Breaching Dragonstorm) are the only leak
                    assert!(known <= 100, "seed {seed} turn {}: {known} cards", g.turn);
                }
            }
            assert!(g.over, "seed {seed} never ends");
            trail
        };
        assert_eq!(play(), play());
    }
}
#[test]
fn lathliss_mirror_is_sound() {
    conserved(["lathliss"; 4], 0..60);
}
#[test]
fn mixed_pod_is_sound() {
    conserved(["sai", "gisa", "ghalta", "lathliss"], 100..130);
    conserved(["giada", "sai", "gisa", "ghalta"], 200..230);
}

mod answers;
// --- blocks
mod blocks;
mod checks;
// --- sets
mod sets;
// --- moves
mod moves;
// --- tally
mod tally;
// --- events
mod events;
// --- lasting
mod lasting;
// --- permits
mod permits;
// --- late
mod late;
mod bloom;
mod combos;
mod seat;
mod seat_choices;
mod seat_rules;
mod respond;
mod shared;
mod xyris;
mod loki;
mod magar;
mod irenicus;
mod alena;
mod kastral;
// --- vren
mod vren;
mod crossed;
mod together;
mod repairs;
mod gaps;
mod rules;
mod minor;
mod removal;
mod second;
mod lightpaws;
mod alexios;
mod hapatra;
mod shigeki;
mod sidisi;
mod brago;
mod loop_boards;
mod loop_table;
mod wort;
mod choices;
mod lathliss;
mod giada;
mod sai;
mod gisa;
mod ghalta;
mod hands;
mod colors;
mod zaffai;
mod borg;
mod satya;
mod gornog;
mod hermes;
mod mirror;
mod sephiroth;
// --- axonil
mod axonil;
mod axonil_repairs;
mod axonil_bends;
mod axonil_taxes;
mod axonil_meets;
mod added;
mod both_sides;
mod steps;
mod partial;
// --- xyris and ivy
mod ivy;
mod ivy_meets;
// --- staples
mod staples;
// --- named
mod named;
mod names;
mod names2;
mod names3;
// --- names4
mod names4;
mod battles;
pub(crate) mod alone;
mod repaired;
// --- named3
mod named3;
// --- named5
mod named5;
mod named5_read;
// (rounds 2 to 4 and the general parts at one table)
mod covered;
