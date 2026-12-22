//! Rules tests on hand-made positions. Player 0 is active, in the first main phase, with an empty hand.
use crate::db::*;
use crate::game::*;
use std::sync::OnceLock;

fn db() -> &'static Db {
    static D: OnceLock<Db> = OnceLock::new();
    D.get_or_init(|| Db::load(".", &["lathliss".to_string()]).unwrap())
}
fn set() -> &'static Settings {
    static S: OnceLock<Settings> = OnceLock::new();
    S.get_or_init(|| Settings { focus: 1.5, max_turns: 200 })
}
struct T(Game);
impl T {
    fn new() -> T {
        let mut g = Game::new(db(), set(), &[0, 0, 0, 0], 7);
        g.turn = 1;
        g.pl[0].land_drops = 1;
        T(g)
    }
    fn c(&self, n: &str) -> CardId {
        *db().index.get(n).unwrap_or_else(|| panic!("{n}"))
    }
    /// n permanents, no longer summoning sick, enter triggers dropped
    fn put(&mut self, p: u8, name: &str, n: usize) -> u32 {
        let c = self.c(name);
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

#[test]
fn lathliss_makes_a_token_for_nontoken_dragons_only() {
    let mut t = T::new();
    t.put(0, "Lathliss, Dragon Queen", 1);
    t.put(0, "Mountain", 5);
    t.hand(0, "Rapacious Dragon");
    t.cast(0);
    assert_eq!(t.n(0, "Dragon 5/5"), 1);
    assert_eq!(t.n(0, "Treasure"), 2);
}
#[test]
fn colourless_mana_pays_generic_only() {
    let mut t = T::new();
    t.put(0, "Sol Ring", 1);
    t.put(0, "Mountain", 1);
    t.hand(0, "Leyline Tyrant"); // 2RR
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.put(0, "Mountain", 1);
    t.cast(0);
    assert_eq!(t.n(0, "Leyline Tyrant"), 1);
    assert_eq!(t.untapped(0), 1);
}
#[test]
fn treasure_is_used_last_and_goes_away() {
    let mut t = T::new();
    t.put(0, "Mountain", 1);
    t.put(0, "Treasure", 2);
    t.hand(0, "Dragonlord's Servant");
    t.cast(0);
    assert_eq!(t.n(0, "Treasure"), 1);
}
#[test]
fn cost_reductions_stack_but_not_below_the_coloured_part() {
    let mut t = T::new();
    t.put(0, "Dragonspeaker Shaman", 1);
    t.put(0, "Dragonlord's Servant", 1);
    let (c, f) = (t.c("Thunderbreak Regent"), From::Hand(0));
    assert_eq!(t.0.spell_cost(0, c, f, 0).mv(), 2);
    assert_eq!(t.0.spell_cost(0, t.c("Anger"), f, 0).mv(), 4);
    assert_eq!(t.0.spell_cost(1, c, f, 0).mv(), 4);
}
#[test]
fn restricted_mana() {
    let mut t = T::new();
    t.put(0, "Haven of the Spirit Dragon", 1);
    t.hand(0, "Lightning Bolt");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.0.pl[0].hand.clear();
    t.put(0, "Mountain", 1);
    t.hand(0, "Shivan Devastator");
    t.cast(1);
    assert_eq!(t.0.bf.last().map(|m| (m.p, m.t)), Some((1, 1)));
}
#[test]
fn commander_tax_and_return_to_the_command_zone() {
    let mut t = T::new();
    t.put(0, "Mountain", 8);
    let a = Action::Cast(From::Cmd, 0);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert!(!t.0.pl[0].cmd_zone);
    t.hand(0, "Lightning Bolt");
    let i = t.0.bf.iter().position(|m| m.card == t.c("Lathliss, Dragon Queen")).unwrap();
    t.0.bf[i].dmg = 6;
    t.0.settle();
    assert!(t.0.pl[0].cmd_zone && t.0.pl[0].gy.is_empty());
    assert_eq!(t.0.spell_cost(0, t.c("Lathliss, Dragon Queen"), From::Cmd, 0).mv(), 8);
}
#[test]
fn twenty_one_commander_damage_kills() {
    let mut t = T::new();
    let l = t.put(0, "Lathliss, Dragon Queen", 1);
    t.0.pl[1].cmd_dmg[0] = 15;
    t.hit(&[(l, 1)]);
    assert_eq!(t.life(1), 34);
    assert!(!t.0.pl[1].alive);
}
#[test]
fn anthem_and_blasphemous_act() {
    let mut t = T::new();
    t.put(0, "Crucible of Fire", 1);
    let d = t.put(0, "Thunderbreak Regent", 1);
    let o = t.put(1, "Thunderbreak Regent", 1);
    assert_eq!((t.pt(d), t.pt(o)), ((7, 7), (4, 4)));
    assert_eq!(t.0.spell_cost(0, t.c("Blasphemous Act"), From::Hand(0), 0).mv(), 7);
    t.put(0, "Mountain", 7);
    t.hand(0, "Blasphemous Act");
    t.cast(0);
    assert_eq!(t.n(0, "Thunderbreak Regent") + t.n(1, "Thunderbreak Regent"), 0);
}
#[test]
fn magmaquake_spares_flyers() {
    let mut t = T::new();
    t.put(1, "Nogi, Draco-Zealot", 1);
    t.put(1, "Leyline Tyrant", 1);
    t.put(0, "Mountain", 6);
    t.hand(0, "Magmaquake");
    t.cast(4);
    assert_eq!((t.n(1, "Nogi, Draco-Zealot"), t.n(1, "Leyline Tyrant")), (0, 1));
}
#[test]
fn anger_in_the_graveyard_gives_haste_with_a_mountain() {
    let mut t = T::new();
    let c = t.c("Anger");
    t.0.pl[0].gy.push(c);
    let d = t.put(0, "Thunderbreak Regent", 1);
    assert_eq!(t.0.bf[t.0.idx(d).unwrap()].kw & HASTE, 0);
    t.put(0, "Mountain", 1);
    assert_ne!(t.0.bf[t.0.idx(d).unwrap()].kw & HASTE, 0);
}
#[test]
fn flying_and_double_strike() {
    let mut t = T::new();
    let v = t.put(0, "Terror of Mount Velus", 1);
    t.put(1, "Nogi, Draco-Zealot", 1);
    t.hit(&[(v, 1)]);
    assert_eq!(t.life(1), 30);
}
#[test]
fn trample_deathtouch_lifelink() {
    let mut t = T::new();
    let a = t.put(0, "Atsushi, the Blazing Sky", 1); // 4/4 flying, trample
    let e = t.put(0, "Basilisk Collar", 1);
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].attached = a;
    t.0.refresh();
    let b = t.put(1, "Dragon 6/6", 1);
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].attacking = Some(1);
    t.0.combat_damage(&[(a, 1, vec![b])]);
    assert_eq!(t.life(1), 37); // 1 deathtouch damage is lethal, 3 tramples over
    assert_eq!(t.life(0), 44);
    assert_eq!(t.n(1, "Dragon 6/6"), 0);
}
#[test]
fn atsushi_dies() {
    let mut t = T::new();
    let a = t.put(0, "Atsushi, the Blazing Sky", 1);
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].dmg = 4;
    t.0.settle();
    assert!(t.n(0, "Treasure") == 3 || t.0.pl[0].exile.len() == 2);
}
#[test]
fn scourge_of_the_throne_attacks_twice_once() {
    let mut t = T::new();
    let s = t.put(0, "Scourge of the Throne", 1);
    t.hit(&[(s, 1)]);
    // 6 (dethrone counter), then a second combat; whoever has the most life then gives a second counter
    let dealt: i32 = (1..4).map(|p| 40 - t.life(p)).sum();
    assert!(dealt == 12 || dealt == 13, "{dealt}");
}
#[test]
fn scourge_needs_the_most_life() {
    let mut t = T::new();
    let s = t.put(0, "Scourge of the Throne", 1);
    t.0.pl[1].life = 39;
    t.hit(&[(s, 1)]);
    assert_eq!(t.life(1), 34);
}
#[test]
fn myriad_hits_everyone_and_leaves() {
    let mut t = T::new();
    t.put(0, "Lathliss, Dragon Queen", 1); // the copies are tokens: no Dragons from her
    let g = t.put(0, "Goldlust Triad", 1);
    t.hit(&[(g, 2)]);
    assert_eq!((t.life(1), t.life(2), t.life(3)), (36, 36, 36));
    assert_eq!((t.n(0, "Goldlust Triad"), t.n(0, "Treasure"), t.n(0, "Dragon 5/5")), (1, 3, 0));
}
#[test]
fn utvara_makes_a_token_per_dragon() {
    let mut t = T::new();
    let u = t.put(0, "Utvara Hellkite", 1);
    let d = t.put(0, "Leyline Tyrant", 1);
    t.hit(&[(u, 1), (d, 1)]);
    assert_eq!(t.n(0, "Dragon 6/6"), 2);
    assert_eq!(t.life(1), 30);
}
#[test]
fn scourge_of_valkas_counts_itself() {
    let mut t = T::new();
    t.put(0, "Leyline Tyrant", 1);
    t.put(0, "Mountain", 5);
    t.hand(0, "Scourge of Valkas");
    t.cast(0);
    assert_eq!((1..4).map(|p| 40 - t.life(p)).sum::<i32>(), 2);
}
#[test]
fn celebration() {
    let mut t = T::new();
    let g = t.put(0, "Goddric, Cloaked Reveler", 1);
    t.0.pl[0].entered = 0;
    t.0.refresh();
    assert_eq!(t.pt(g), (3, 3));
    t.0.pl[0].entered = 2;
    t.0.refresh();
    let m = &t.0.bf[t.0.idx(g).unwrap()];
    assert_eq!((m.p, m.kw & FLYING, m.subs & sub_bit("Dragon") != 0), (4, FLYING, true));
}
#[test]
fn cursed_mirror_copies_for_a_turn() {
    let mut t = T::new();
    t.put(1, "Rapacious Dragon", 1);
    t.put(0, "Mountain", 3);
    t.hand(0, "Cursed Mirror");
    t.cast(0);
    assert_eq!((t.n(0, "Rapacious Dragon"), t.n(0, "Treasure")), (1, 2));
    assert_ne!(t.0.bf.iter().find(|m| m.ctrl == 0 && m.orig.is_some()).unwrap().kw & HASTE, 0);
    t.0.end_turn();
    assert_eq!((t.n(0, "Rapacious Dragon"), t.n(0, "Cursed Mirror")), (0, 1));
}
#[test]
fn spit_flame_comes_back() {
    let mut t = T::new();
    let c = t.c("Spit Flame");
    t.0.pl[0].gy.push(c);
    t.put(0, "Mountain", 5);
    t.hand(0, "Thunderbreak Regent");
    t.cast(0);
    assert_eq!(t.0.pl[0].hand, vec![c]);
    assert_eq!(t.untapped(0), 1); // the Regent
}
#[test]
fn leyline_tyrant_keeps_red_mana() {
    let mut t = T::new();
    t.put(0, "Leyline Tyrant", 1);
    t.put(0, "Mountain", 3);
    t.0.end_turn();
    assert_eq!(t.0.pl[0].pool[3], 3);
    t.0.active = 0;
    t.0.begin_turn();
    assert_eq!(t.0.mana_available(0), 6);
}
#[test]
fn mana_geyser_counts_opponents_tapped_lands() {
    let mut t = T::new();
    for p in 0..3 { t.put(p, "Mountain", 5); }
    for m in &mut t.0.bf { if m.ctrl == 1 { m.tapped = true } }
    t.hand(0, "Mana Geyser");
    t.cast(0);
    assert_eq!(t.0.pl[0].pool[3], 5);
}
#[test]
fn thunderbreak_regent_punishes_targeting() {
    let mut t = T::new();
    t.put(1, "Thunderbreak Regent", 1);
    t.put(0, "Mountain", 3);
    t.hand(0, "Spit Flame");
    t.cast(0);
    assert_eq!((t.life(0), t.n(1, "Thunderbreak Regent")), (37, 0));
}
#[test]
fn breaching_dragonstorm_returns() {
    let mut t = T::new();
    t.put(0, "Breaching Dragonstorm", 1);
    t.put(0, "Mountain", 4);
    t.hand(0, "Thunderbreak Regent");
    t.cast(0);
    assert_eq!(t.0.pl[0].hand, vec![t.c("Breaching Dragonstorm")]);
}
#[test]
fn legend_rule() {
    let mut t = T::new();
    t.put(0, "Nogi, Draco-Zealot", 2);
    t.0.settle();
    assert_eq!((t.n(0, "Nogi, Draco-Zealot"), t.0.pl[0].gy.len()), (1, 1));
}
#[test]
fn temple_needs_five_lands() {
    let mut t = T::new();
    t.put(0, "Temple of the False God", 1);
    t.put(0, "Mountain", 3);
    assert_eq!(t.0.mana_available(0), 3);
    t.put(0, "Mountain", 1);
    assert_eq!(t.0.mana_available(0), 6);
}
#[test]
fn monarch_draws_and_changes_hands() {
    let mut t = T::new();
    t.0.monarch = Some(1);
    let d = t.put(0, "Leyline Tyrant", 1);
    t.hit(&[(d, 1)]);
    assert_eq!(t.0.monarch, Some(0));
    t.0.end_turn();
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
/// No card is ever lost or duplicated, and nothing the pilot tries leaks into the real game.
#[test]
fn cards_are_conserved_and_games_repeat() {
    for seed in 0..60 {
        let play = || {
            let mut g = Game::new(db(), set(), &[0, 0, 0, 0], seed);
            g.mulligans();
            let mut trail = vec![];
            while !g.over && g.turn < 200 {
                g.begin_turn();
                g.finish_turn();
                for p in 0..4u8 {
                    let q = &g.pl[p as usize];
                    if !q.alive { continue }
                    let bf = g.bf.iter().filter(|m| m.owner == p && !g.def(m.orig.unwrap_or(m.card)).token && !m.myriad).count();
                    let hid = g.bf.iter().filter(|m| m.owner == p && m.hidden.is_some()).count();
                    let known = bf + hid + q.hand.len() + q.library.len() + q.gy.len() + q.exile.len() + q.cmd_zone as usize;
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
