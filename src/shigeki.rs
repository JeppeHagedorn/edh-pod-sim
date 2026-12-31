//! Shigeki, Jukai Visionary: a deck that wins by an endless loop put together from many interchangeable cards, so it isn't in the combo data.
//!
//! The loop: Channel Shigeki ({X}{X}{G}{G}) and get X cards back, cast an untap effect that makes more mana than all of it costs, cast a
//! regrowth on Shigeki, again. `solve` checks whether a loop can start now (after the arithmetic of gex-solver, which it agrees with in 97% of random positions):
//! what a round makes and costs, and the way there from this very position. `start_loop` then really plays the opening and two rounds,
//! with everybody's answers, and only then calls the mana endless. What the deck does with it: `outlet`.
//! Also here: the deck's other rules (mana of lands, activation haste, cumulative upkeep...). A child module of game.rs.
use super::*;
use crate::say;
use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

/// the id of a card in hand whose ability is being paid for
const IN_HAND: u32 = u32::MAX;

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum At { Hand, Grave, Field, Command, Away }

/// A card of the loop: cost, and where it is.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
struct Piece { card: CardId, gen: i32, green: i32, at: At }
impl Piece { fn cost(&self) -> i32 { self.gen + self.green } }

/// Everything `solve` looks at.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct LoopState {
    db: usize,
    untap: Vec<Piece>,
    regrow: Vec<Piece>,
    keeper: Vec<Piece>,
    equip: Vec<(Piece, i32)>,
    /// the cheapest equip cost of haste Equipment on the battlefield
    eq_field: Option<i32>,
    /// creatures' abilities can be used at once
    swift: bool,
    /// a Llanowar Druid on the battlefield: is it still sick?
    druid_sick: bool,
    /// Shigeki: where, and does it need haste
    at: At,
    sick: bool,
    /// the generic part of casting it from hand or the command zone, now
    cmd_gen: i32,
    /// what basics, all lands and Forests make: green, colourless; and how many of each make one more with a Keeper
    prod: [[i32; 2]; 3],
    grow: [i32; 3],
    /// green, other, only for abilities of creatures
    pool: [i32; 3],
    /// the same after casting the Keeper in hand first
    keeper_pool: Option<[i32; 3]>,
    /// another green card: in hand, in the graveyard (Rofellos's Gift)
    green_hand: bool,
    green_grave: Option<CardId>,
    /// activation haste from a card in hand (only for `best_net`)
    soon: bool,
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Step {
    /// tap everything for mana
    Float,
    /// from hand; what it returns
    Cast(CardId, Vec<CardId>),
    Commander,
    /// the haste Equipment on this creature
    Equip(CardId),
    /// sacrifice Llanowar Druid
    Crack,
    /// Shigeki's first ability
    Spin,
    Channel(Vec<CardId>),
    /// a round ends
    Round,
}
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Plan {
    pub steps: Vec<Step>,
    /// mana gained per round; 0: Peerless Recycling's gift draws an opponent out instead
    pub net: i32,
}
#[derive(Clone, Copy, PartialEq)]
enum From_ { Hand, Grave }
/// One way to do it, before it is checked against the mana.
struct Cand { net: i32, keeper: Option<From_>, equip: Option<(From_, usize)>, set: Vec<usize>, r0: usize, twice: Option<usize>, extras: Vec<(usize, usize)> }

thread_local! { static CACHE: RefCell<HashMap<LoopState, Option<Arc<Plan>>>> = RefCell::new(HashMap::new()); }

const BASICS: usize = 0;
const LANDS: usize = 1;
const FORESTS: usize = 2;
fn kind(l: &LoopPart) -> usize { match l.untap.as_str() { "basics" => BASICS, "lands" => LANDS, _ => FORESTS } }

fn pay(pool: &mut [i32; 3], gen: i32, green: i32, ability: bool) -> Option<()> {
    let own = if ability { pool[2] } else { 0 };
    if pool[0] + own < green || pool[0] + pool[1] + own < gen + green { return None }
    let a = own.min(green);
    let b = (own - a).min(gen);
    if ability { pool[2] -= a + b }
    let c = pool[1].min(gen - b);
    pool[1] -= c;
    pool[0] -= green - a + gen - b - c;
    Some(())
}
/// every nonempty set of up to n things
fn sets(n: usize) -> impl Iterator<Item = Vec<usize>> { (1u32..1 << n.min(8)).map(move |m| (0..n).filter(|k| m >> k & 1 == 1).collect()) }

impl Game {
    fn loop_part(&self, c: CardId) -> Option<&'static LoopPart> { self.def(c).r.looped.as_ref() }
    fn is_haste_equip(&self, c: CardId) -> bool { self.def(c).r.equip.as_ref().is_some_and(|q| q.aura.is_none() && q.kw.0 & HASTE != 0) }
    /// Can this regrowth return that card?
    fn regrows(&self, p: u8, r: CardId, c: CardId) -> bool {
        let Some(l) = self.loop_part(r) else { return false };
        let v = self.plain_view(c, p);
        l.regrow.iter().chain(&l.modes).any(|f| self.fits(f, &v, p, 0))
    }
    fn piece_of(&self, p: u8, card: CardId, at: At) -> Piece {
        let k = self.spell_cost(p, card, From::Hand(0), 0);
        Piece { card, gen: k.g as i32, green: k.c[4] as i32, at }
    }

    /// The position as `solve` sees it. `more`: with this card in hand. `next`: as it will be next turn, everything untapped.
    pub fn loop_state(&self, p: u8, more: Option<CardId>, next: bool) -> LoopState {
        let q = &self.pl[p as usize];
        let me = self.deck(p).commander;
        let mut s = LoopState {
            db: self.db as *const Db as usize, untap: vec![], regrow: vec![], keeper: vec![], equip: vec![], eq_field: None, swift: false, druid_sick: false, at: At::Away, sick: false,
            cmd_gen: 0, prod: [[0; 2]; 3], grow: [0; 3], pool: [q.pool[4], q.pool.iter().sum::<i32>() - q.pool[4], 0], keeper_pool: None, green_hand: false, green_grave: None, soon: false,
        };
        if q.cmd_zone { s.at = At::Command }
        let mut greens = vec![];
        for (at, zone) in [(At::Hand, &q.hand), (At::Grave, &q.gy)] {
            for c in zone.iter().copied().chain(more.filter(|_| at == At::Hand)) {
                if c == me { s.at = at; continue }
                let d = self.def(c);
                let mut part = false;
                if let Some(l) = &d.r.looped {
                    if !l.untap.is_empty() { s.untap.push(self.piece_of(p, c, at)); part = true }
                    if l.regrow.is_some() || !l.modes.is_empty() { s.regrow.push(self.piece_of(p, c, at)); part = true }
                }
                if at == At::Hand && d.r.activation_haste { s.soon = true }
                if d.r.keeper { s.keeper.push(self.piece_of(p, c, at)) }
                if self.is_haste_equip(c) { s.equip.push((self.piece_of(p, c, at), d.r.equip.as_ref().unwrap().cost.mv())) }
                if d.colors & 16 != 0 {
                    if at == At::Hand && !part { s.green_hand = true }
                    if at == At::Grave && !part && !d.legendary { greens.push(c) }
                }
            }
        }
        s.green_grave = greens.into_iter().min();
        let totem = self.totem();
        for (i, m) in self.bf.iter().enumerate() {
            if m.ctrl != p { continue }
            let d = self.def(m.card);
            if m.blank && m.types & LAND == 0 { continue }
            if d.r.activation_haste { s.swift = true }
            if d.r.equip.is_some() && self.is_haste_equip(m.card) { let k = d.r.equip.as_ref().unwrap().cost.mv(); s.eq_field = Some(s.eq_field.map_or(k, |e| e.min(k))) }
            if m.types & LAND != 0 {
                let n = self.mana_at(i);
                if n == 0 { continue }
                let c = (!m.blank && d.r.mana.iter().all(|a| a.c == "C")) as usize;
                let grows = (m.subs & self.db.keepable != 0) as i32;
                for (k, ok) in [(BASICS, m.types & BASIC != 0), (LANDS, true), (FORESTS, m.subs & self.db.forest != 0)] {
                    if ok { s.prod[k][c] += n; s.grow[k] += grows }
                }
            }
            let ready = |sick: bool| !sick || m.kw & HASTE != 0 || m.swift;
            if m.card == me && !totem {
                if next || !m.tapped { (s.at, s.sick) = (At::Field, !next && !ready(m.sick)) }
            }
            if d.r.looped.as_ref().is_some_and(|l| l.crack) && (next || !m.tapped) && !totem {
                s.untap.push(self.piece_of(p, m.card, At::Field));
                s.druid_sick = !next && !ready(m.sick);
            }
        }
        if totem && !matches!(s.at, At::Hand | At::Grave) { s.at = At::Away }
        if totem { s.untap.retain(|u| !self.loop_part(u.card).unwrap().crack) }
        if s.at != At::Away { s.cmd_gen = self.spell_cost(p, me, if q.cmd_zone { From::Cmd } else { From::Hand(0) }, 0).g as i32 }
        if next {
            let extra = q.hand.iter().any(|&c| self.def(c).types & LAND != 0) as i32;
            for k in 0..3 { s.prod[k][0] += extra; s.grow[k] += extra }
            s.pool = [s.prod[LANDS][0], s.prod[LANDS][1], 0];
            for (i, m) in self.bf.iter().enumerate() {
                if m.ctrl == p && m.types & LAND == 0 && !totem {
                    s.pool[0] += self.mana_at(i);
                    if self.def(m.card).r.mana.iter().any(|a| a.abil_only) { s.pool[2] += 2 }
                }
            }
        }
        s
    }
    /// What there is to spend with everything tapped for mana.
    fn floated(&self, p: u8) -> [i32; 3] {
        let q = &self.pl[p as usize];
        let mut pool = [q.pool[4], q.pool.iter().sum::<i32>() - q.pool[4], 0];
        for s in self.sources(p, None, 0) { if s.filter.is_none() { pool[(s.mask & 16 == 0) as usize] += s.n } }
        for m in self.bf.iter().filter(|m| m.ctrl == p && self.pays_abilities(m)) { let _ = m; pool[2] += 2 }
        if let Some((_, _, n)) = self.elixir(p) { if pool[0] + pool[1] > 0 { if pool[1] > 0 { pool[1] -= 1 } else { pool[0] -= 1 } pool[0] += n } }
        pool
    }
    /// Shang-Chi, able to make its mana
    fn pays_abilities(&self, m: &Perm) -> bool {
        !m.blank && !m.tapped && self.def(m.card).r.mana.iter().any(|a| a.abil_only) && !(m.types & CREATURE != 0 && (self.totem() || m.sick && m.kw & HASTE == 0 && !m.swift))
    }
    /// Thousand-Year Elixir, untapped, a creature that makes more than its {1}, and how much that is.
    fn elixir(&self, p: u8) -> Option<(u32, u32, i32)> {
        let e = self.bf.iter().find(|m| m.ctrl == p && !m.tapped && !m.blank && self.def(m.card).r.activation_haste && m.types & ARTIFACT != 0)?;
        let usable = |i: usize| { let m = &self.bf[i]; m.ctrl == p && m.types & CREATURE != 0 && !self.totem() && m.kw & SHROUD == 0 };
        (0..self.bf.len()).filter(|&i| usable(i)).map(|i| (self.mana_at(i), self.bf[i].id)).filter(|x| x.0 >= 2).max().map(|(n, id)| (e.id, id, n))
    }
    pub(super) fn float(&mut self, p: u8) {
        let mut gone = vec![];
        for s in self.sources(p, None, 0) {
            if s.filter.is_some() { continue }
            self.bf[s.i].tapped = true;
            self.prick(p, s.i);
            self.pl[p as usize].pool[if s.mask & 16 != 0 { 4 } else { 5 }] += s.n;
            if s.sac { gone.push(self.bf[s.i].id) }
        }
        for id in gone { if let Some(i) = self.idx(id) { self.leave(i, How::Sacrifice) } }
        if let Some((e, c, n)) = self.elixir(p) {
            let one = Cost { g: 1, ..Cost::default() };
            if self.pl[p as usize].pool.iter().sum::<i32>() > 0 && self.can_pay(p, &one, None, e) {
                self.pay(p, &one, None, e);
                let i = self.idx(e).unwrap();
                self.bf[i].tapped = true;
                self.pl[p as usize].pool[4] += n;
                say!(self, "    {} untaps {}", self.def(self.bf[i].card).name, self.idx(c).map_or("", |i| &self.def(self.bf[i].card).name));
            }
        }
        self.settle();
    }
    /// The most mana that a round of a loop with these cards could gain, wherever they are. `any`: what is missing is thought of as the
    /// usual card, which halves what the answer is worth (second number); less so with a search for it at hand (`wild`, 0 to 1).
    fn best_net(&self, p: u8, s: &LoopState, wild: f32) -> (i32, f32) {
        let me = self.deck(p).commander;
        let k = !s.keeper.is_empty() as i32;
        let make = |u: usize| s.prod[u][0] + s.prod[u][1] + k * s.grow[u];
        let haste = if s.swift || s.soon { Some(0) } else { s.eq_field.or(s.equip.iter().map(|e| e.1).min()) };
        let mut f = 1.0;
        let mut gain: Vec<(i32, Option<CardId>)> = s.untap.iter().filter_map(|u| {
            let l = self.loop_part(u.card)?;
            Some((make(kind(l)) - u.cost() - if l.crack { haste? } else { 0 }, Some(u.card)))
        }).collect();
        // a Druid that waits for haste
        if gain.is_empty() {
            if let Some(u) = s.untap.iter().filter(|u| self.loop_part(u.card).is_some_and(|l| l.crack)).min_by_key(|u| u.cost()) {
                gain.push((make(FORESTS) - u.cost() - 1, Some(u.card)));
                f *= 0.65 + 0.25 * wild;
            }
        }
        if gain.is_empty() { gain.push((make(BASICS) - 3, None)); f *= 0.4 + 0.25 * wild }
        let top = gain.iter().max().copied().unwrap();
        let base = gain.iter().map(|g| (g.0 - 2).max(0)).sum::<i32>() + (top.0 - 2).min(0) - 2;
        let more: Vec<i32> = s.regrow.iter().map(|r| gain.iter().filter(|g| g.1.map_or(true, |u| self.regrows(p, r.card, u))).map(|g| g.0 - r.cost() - 2).max().unwrap_or(0).max(0)).collect();
        let sum: i32 = more.iter().sum();
        let r0 = s.regrow.iter().enumerate().filter(|(_, r)| self.regrows(p, r.card, me)).map(|(i, r)| {
            // two cards: the Druid comes back with Shigeki
            let twice = if self.loop_part(r.card).unwrap().n < 2 { 0 } else { gain.iter().filter(|g| g.1.is_some_and(|u| self.loop_part(u).unwrap().crack && self.regrows(p, r.card, u))).map(|g| g.0.max(0)).max().unwrap_or(0) };
            sum - more[i] - r.cost() - 2 + twice
        }).max();
        if r0.is_none() { f *= 0.5 }
        (base + r0.unwrap_or(sum - 4), f)
    }
    /// How a loop can start from this position, or None.
    pub fn solve(&self, p: u8, s: &LoopState) -> Option<Arc<Plan>> {
        if s.untap.is_empty() || s.regrow.is_empty() || s.at == At::Away { return None }
        if let Some(r) = CACHE.with(|c| c.borrow().get(s).cloned()) { return r }
        let r = self.solve_anew(p, s).map(Arc::new);
        CACHE.with(|c| {
            let mut c = c.borrow_mut();
            if c.len() > 50_000 { c.clear() }
            c.insert(s.clone(), r.clone());
        });
        r
    }
    fn solve_anew(&self, p: u8, s: &LoopState) -> Option<Plan> {
        let me = self.deck(p).commander;
        let part = |c: CardId| self.loop_part(c).unwrap();
        let best = |at: At| (0..s.equip.len()).filter(|&i| s.equip[i].0.at == at).min_by_key(|&i| s.equip[i].0.cost() + s.equip[i].1);
        let mut keepers = vec![None];
        for (at, f) in [(At::Hand, From_::Hand), (At::Grave, From_::Grave)] { if s.keeper.iter().any(|k| k.at == at) { keepers.push(Some(f)) } }
        let mut equips = vec![None];
        if s.eq_field.is_none() {
            if let Some(e) = best(At::Hand) { equips.push(Some((From_::Hand, e))) }
            if let Some(e) = best(At::Grave) { equips.push(Some((From_::Grave, e))) }
        }
        let mut cands: Vec<Cand> = vec![];
        for &keeper in &keepers {
            let k = keeper.is_some() as i32;
            for &equip in &equips {
                let eq = s.eq_field.or(equip.map(|e| s.equip[e.1].1));
                let gain: Vec<Option<i32>> = s.untap.iter().map(|u| {
                    let l = part(u.card);
                    let cost = u.cost() + if l.crack { match eq { Some(e) if !s.swift => e, _ if s.swift => 0, _ => return None } } else { 0 };
                    let n = s.prod[kind(l)].iter().sum::<i32>() + k * s.grow[kind(l)] - cost;
                    (n > 0).then_some(n)
                }).collect();
                let able: Vec<usize> = (0..gain.len()).filter(|&i| gain[i].is_some()).collect();
                for set in sets(able.len()) {
                    let set: Vec<usize> = set.into_iter().map(|i| able[i]).collect();
                    let base: i32 = set.iter().map(|&u| gain[u].unwrap() - 2).sum::<i32>() - 2;
                    let mut extra: Vec<(usize, usize, i32)> = (0..s.regrow.len()).filter_map(|r| {
                        let c = &s.regrow[r];
                        let (v, u) = set.iter().filter(|&&u| self.regrows(p, c.card, s.untap[u].card)).map(|&u| (gain[u].unwrap() - c.cost() - 2, u)).max_by_key(|x| x.0)?;
                        (v > 0).then_some((r, u, v))
                    }).collect();
                    extra.sort_by_key(|e| -e.2);
                    for r0 in 0..s.regrow.len() {
                        let c = &s.regrow[r0];
                        if !self.regrows(p, c.card, me) { continue }
                        let mut net = base - c.cost() - 2;
                        let l = part(c.card);
                        let twice = set.iter().copied().find(|&u| l.n >= 2 && part(s.untap[u].card).crack && self.regrows(p, c.card, s.untap[u].card));
                        if let Some(u) = twice { net += gain[u].unwrap() }
                        // the gift: a card drawn each round, for two targets each round
                        let draws = l.gift && twice.is_some();
                        let ext: Vec<_> = extra.iter().filter(|e| e.0 != r0).collect();
                        for n in (0..=ext.len()).rev() {
                            let net = net + ext[..n].iter().map(|e| e.2).sum::<i32>();
                            if net > 0 || net == 0 && draws { cands.push(Cand { net, keeper, equip, set: set.clone(), r0, twice, extras: ext[..n].iter().map(|e| (e.0, e.1)).collect() }) }
                        }
                    }
                }
            }
        }
        cands.sort_by_key(|c| (-c.net, c.set.len() + c.extras.len() + c.keeper.is_some() as usize));
        for c in &cands {
            if let Some(r) = self.play_through(p, s, c, None) { return Some(r) }
            if s.eq_field.is_none() && c.equip.is_none() { continue }
            // first a Channel with Shigeki going to the command zone, and cast again with haste
            let down: Vec<usize> = c.set.iter().copied().filter(|&u| s.untap[u].at == At::Grave).collect();
            let mut all: Vec<Vec<usize>> = sets(down.len()).collect();
            all.sort_by_key(|a| a.len());
            for a in all {
                let a: Vec<usize> = a.into_iter().map(|i| down[i]).collect();
                for k in [false, true] {
                    if k && c.keeper != Some(From_::Grave) { continue }
                    if let Some(r) = self.play_through(p, s, c, Some((&a, k))) { return Some(r) }
                }
            }
        }
        None
    }
    /// Plays this loop from the position: the opening and two rounds. Some if the second one ends with more mana than the first.
    fn play_through(&self, p: u8, s: &LoopState, c: &Cand, first: Option<(&[usize], bool)>) -> Option<Plan> {
        let me = self.deck(p).commander;
        let part = |c: CardId| self.loop_part(c).unwrap();
        let mut steps = vec![];
        let mut pool = s.pool;
        let mut keepers = 0;
        let mut haste = s.eq_field.is_some() || c.equip.is_some_and(|e| e.0 == From_::Hand);
        let eq = if s.swift { 0 } else { s.eq_field.or(c.equip.map(|e| s.equip[e.1].1)).unwrap_or(0) };
        let worn = |steps: &mut Vec<Step>, on: CardId| if !s.swift { steps.push(Step::Equip(on)) };
        // where the cards of the loop are
        let mut u_at: Vec<At> = s.untap.iter().map(|u| u.at).collect();
        let mut r_at: Vec<At> = s.regrow.iter().map(|r| r.at).collect();
        let make = |u: usize, keepers: i32| { let k = kind(part(s.untap[u].card)); [s.prod[k][0] + keepers * s.grow[k], s.prod[k][1]] };
        let crack = |u: usize| part(s.untap[u].card).crack;
        let untap = |u: usize, pool: &mut [i32; 3], keepers: i32, haste: bool, steps: &mut Vec<Step>| -> Option<()> {
            let k = &s.untap[u];
            if crack(u) && !haste && !s.swift { return None }
            pay(pool, k.gen + if crack(u) { eq } else { 0 }, k.green, false)?;
            let n = make(u, keepers);
            pool[0] += n[0];
            pool[1] += n[1];
            steps.push(Step::Cast(k.card, vec![]));
            if crack(u) { worn(steps, k.card); steps.push(Step::Crack) }
            Some(())
        };
        if c.keeper == Some(From_::Hand) {
            pool = s.keeper_pool?;
            keepers = 1;
            steps.push(Step::Cast(s.keeper.iter().find(|k| k.at == At::Hand)?.card, vec![]));
        }
        steps.push(Step::Float);
        let field = (0..s.untap.len()).find(|&u| s.untap[u].at == At::Field);
        let crack_field = |pool: &mut [i32; 3], u_at: &mut Vec<At>, steps: &mut Vec<Step>, u: usize| {
            let n = make(u, keepers);
            pool[0] += n[0];
            pool[1] += n[1];
            u_at[u] = At::Grave;
            steps.push(Step::Crack);
        };
        if let (Some(u), false) = (field, s.druid_sick) { crack_field(&mut pool, &mut u_at, &mut steps, u) }
        if let Some((From_::Hand, e)) = c.equip {
            let e = &s.equip[e].0;
            pay(&mut pool, e.gen, e.green, false)?;
            steps.push(Step::Cast(e.card, vec![]));
        }
        if let (Some(u), true, true) = (field, s.druid_sick, haste) {
            pay(&mut pool, eq, 0, false)?;
            worn(&mut steps, s.untap[u].card);
            crack_field(&mut pool, &mut u_at, &mut steps, u);
        }
        let recast = |pool: &mut [i32; 3], gen: i32, steps: &mut Vec<Step>| -> Option<()> {
            pay(pool, gen, 1, false)?;
            pay(pool, eq, 0, false)?;
            pay(pool, 1, 1, true)?;
            steps.push(Step::Commander);
            worn(steps, me);
            steps.push(Step::Spin);
            Some(())
        };
        match s.at {
            At::Hand => {}
            At::Field => {
                if s.sick {
                    if !haste { return None }
                    pay(&mut pool, eq, 0, false)?;
                    worn(&mut steps, me);
                }
                pay(&mut pool, 1, 1, true)?;
                steps.push(Step::Spin);
            }
            At::Command => {
                if !haste && !s.swift { return None }
                recast(&mut pool, s.cmd_gen, &mut steps)?;
            }
            At::Grave => {
                let r = (0..s.regrow.len()).filter(|&r| r_at[r] == At::Hand && self.regrows(p, s.regrow[r].card, me) && (!part(s.regrow[r].card).reveal || s.green_hand || self.green_piece(s, r)))
                    .min_by_key(|&r| s.regrow[r].cost())?;
                pay(&mut pool, s.regrow[r].gen, s.regrow[r].green, false)?;
                r_at[r] = At::Grave;
                steps.push(Step::Cast(s.regrow[r].card, vec![me]));
            }
            At::Away => return None,
        }
        // what is in hand already is used once before the first Channel
        let mut order = c.set.clone();
        order.sort_by_key(|&u| s.untap[u].cost());
        let can = |pool: &[i32; 3], gen: i32, green: i32| { let mut q = *pool; pay(&mut q, gen, green, false).is_some() };
        let price = |u: usize| (s.untap[u].gen + if crack(u) { eq } else { 0 }, s.untap[u].green);
        for &u in &order {
            let (g, k) = price(u);
            if u_at[u] == At::Hand && (!crack(u) || haste || s.swift) && can(&pool, g, k) {
                untap(u, &mut pool, keepers, haste, &mut steps)?;
                u_at[u] = At::Grave;
            }
        }
        for u in 0..s.untap.len() {
            if c.set.contains(&u) || u_at[u] != At::Hand || crack(u) && !haste && !s.swift { continue }
            let (g, k) = price(u);
            if make(u, keepers).iter().sum::<i32>() > g + k && can(&pool, g, k) {
                untap(u, &mut pool, keepers, haste, &mut steps)?;
                u_at[u] = At::Grave;
            }
        }
        for &(r, u) in &c.extras {
            if r_at[r] != At::Hand || u_at[u] != At::Grave || crack(u) && !haste && !s.swift || part(s.regrow[r].card).reveal { continue }
            let (g, k) = price(u);
            let q = &s.regrow[r];
            if can(&pool, q.gen + g, q.green + k) {
                pay(&mut pool, q.gen, q.green, false)?;
                steps.push(Step::Cast(q.card, vec![s.untap[u].card]));
                r_at[r] = At::Grave;
                untap(u, &mut pool, keepers, haste, &mut steps)?;
            }
        }
        let grave_keeper = s.keeper.iter().find(|k| k.at == At::Grave);
        let (mut keeper_due, mut equip_due) = (c.keeper == Some(From_::Grave), c.equip.is_some_and(|e| e.0 == From_::Grave));
        if let Some((a, with_keeper)) = first {
            let mut cards: Vec<CardId> = a.iter().map(|&u| s.untap[u].card).collect();
            let k = with_keeper;
            if k { cards.push(grave_keeper?.card) }
            if equip_due { cards.push(s.equip[c.equip?.1].0.card) }
            pay(&mut pool, 2 * cards.len() as i32, 2, true)?;
            steps.push(Step::Channel(cards));
            if k {
                let q = grave_keeper?;
                pay(&mut pool, q.gen, q.green, false)?;
                keepers += 1;
                steps.push(Step::Cast(q.card, vec![]));
                keeper_due = false;
            }
            if equip_due {
                let q = &s.equip[c.equip?.1].0;
                pay(&mut pool, q.gen, q.green, false)?;
                steps.push(Step::Cast(q.card, vec![]));
                (haste, equip_due) = (true, false);
            }
            if !haste && !s.swift { return None }
            let mut a = a.to_vec();
            a.sort_by_key(|&u| s.untap[u].cost());
            for u in a { untap(u, &mut pool, keepers, haste, &mut steps)? }
            recast(&mut pool, s.cmd_gen + if s.at == At::Command { 2 } else { self.pl[p as usize].tax }, &mut steps)?;
        }
        // Rofellos's Gift as the last card of a round needs a green card to show
        let mut show = part(s.regrow[c.r0].card).reveal && !s.green_hand;
        let mut total = [0; 2];
        for round in 0..2 {
            let mut cards: Vec<CardId> = vec![];
            for &u in &c.set { if u_at[u] == At::Grave { cards.push(s.untap[u].card); u_at[u] = At::Hand } }
            for r in c.extras.iter().map(|e| e.0).chain([c.r0]) { if r_at[r] == At::Grave { cards.push(s.regrow[r].card); r_at[r] = At::Hand } }
            if round == 0 {
                if keeper_due { cards.push(grave_keeper?.card) }
                if equip_due { cards.push(s.equip[c.equip?.1].0.card) }
                if show { cards.push(s.green_grave?); show = false }
            }
            pay(&mut pool, 2 * cards.len() as i32, 2, true)?;
            steps.push(Step::Channel(cards));
            if round == 0 && keeper_due {
                let q = grave_keeper?;
                pay(&mut pool, q.gen, q.green, false)?;
                keepers += 1;
                steps.push(Step::Cast(q.card, vec![]));
            }
            if round == 0 && equip_due {
                let q = &s.equip[c.equip?.1].0;
                pay(&mut pool, q.gen, q.green, false)?;
                haste = true;
                steps.push(Step::Cast(q.card, vec![]));
            }
            for &u in &c.set {
                untap(u, &mut pool, keepers, haste, &mut steps)?;
                u_at[u] = At::Grave;
            }
            for &(r, u) in &c.extras {
                pay(&mut pool, s.regrow[r].gen, s.regrow[r].green, false)?;
                r_at[r] = At::Grave;
                steps.push(Step::Cast(s.regrow[r].card, vec![s.untap[u].card]));
                untap(u, &mut pool, keepers, haste, &mut steps)?;
            }
            let r = &s.regrow[c.r0];
            pay(&mut pool, r.gen, r.green, false)?;
            r_at[c.r0] = At::Grave;
            steps.push(Step::Cast(r.card, [me].into_iter().chain(c.twice.map(|u| s.untap[u].card)).collect()));
            if let Some(u) = c.twice { untap(u, &mut pool, keepers, haste, &mut steps)? }
            total[round] = pool[0] + pool[1];
            steps.push(Step::Round);
        }
        let l = part(s.regrow[c.r0].card);
        (total[1] > total[0] || total[1] == total[0] && l.gift && c.twice.is_some()).then_some(Plan { steps, net: total[1] - total[0] })
    }
    /// Is there a green card among the other pieces in hand?
    fn green_piece(&self, s: &LoopState, r: usize) -> bool {
        s.untap.iter().any(|u| u.at == At::Hand) || s.regrow.iter().enumerate().any(|(i, x)| i != r && x.at == At::Hand) || s.keeper.iter().any(|k| k.at == At::Hand)
    }

    // ---- the pilot's side
    /// The loop that can start now. (Cheap when there is none in sight.)
    pub fn loop_plan(&self, p: u8) -> Option<Arc<Plan>> {
        // (Rest in Peace: nothing comes back)
        if self.law & NO_GRAVEYARD != 0 { return None }
        let mut s = self.loop_state(p, None, false);
        if self.best_net(p, &s, 0.0).0 < 0 { return None }
        s.pool = self.floated(p);
        if let Some(k) = s.keeper.iter().find(|k| k.at == At::Hand) {
            // the Forests that don't pay for it make twice as much
            let h = self.pl[p as usize].hand.iter().position(|&c| c == k.card)?;
            let a = Action::Cast(From::Hand(h), 0);
            if self.legal(p, a) {
                let mut g = self.probe();
                (g.depth, g.in_loop) = (g.depth.max(3), true);
                g.act(p, a);
                s.keeper_pool = Some(g.floated(p));
            }
        }
        self.solve(p, &s)
    }
    pub fn loop_ready(&self, p: u8) -> bool {
        self.active == p && self.phase != Phase::Combat && !self.in_loop && self.deck(p).looper && self.pl[p as usize].alive && !self.pl[p as usize].endless && self.pl[p as usize].loops < 3 && self.loop_plan(p).is_some()
    }
    /// How near the loop is: 14 with cards for one that would gain mana, more if it can start next turn, much more if it can now.
    fn loop_near(&self, p: u8, more: Option<CardId>) -> f32 {
        if self.law & NO_GRAVEYARD != 0 { return 0.0 }
        let s = self.loop_state(p, more, false);
        let q = &self.pl[p as usize];
        let tutor = |c: &CardId| self.loop_part(*c).is_some_and(|l| l.role == "tutor");
        let wild = if q.hand.iter().chain(&more).any(tutor) { 1.0 } else if q.gy.iter().any(tutor) { 0.5 } else { 0.0 };
        let (net, f) = self.best_net(p, &s, wild);
        let mut v = 14.0 * f * if net >= 1 { 1.0 + 0.02 * net.min(10) as f32 } else { 0.87f32.powi(1 - net) };
        if s.at == At::Away { v *= 0.6 }
        if net >= 0 && f == 1.0 && s.at != At::Away {
            let mut s = self.loop_state(p, more, true);
            if s.keeper.iter().any(|k| k.at == At::Hand) {
                let mut q = s.pool;
                if pay(&mut q, 3, 1, false).is_some() { q[0] += (s.grow[LANDS] - 4).max(0); s.keeper_pool = Some(q) }
            }
            if self.solve(p, &s).is_some() { v += 16.0 }
        }
        v
    }
    /// How much nearer to the loop this card in hand would bring its player.
    pub(crate) fn loop_gain(&self, p: u8, card: CardId) -> f32 {
        if !self.deck(p).looper { return 0.0 }
        let d = self.def(card);
        let mut v = if card == self.deck(p).commander { if self.pl[p as usize].stays_down { 14.0 } else { 6.0 } } else { 0.0 };
        if d.r.looped.as_ref().is_some_and(|l| !l.untap.is_empty() || l.regrow.is_some() || !l.modes.is_empty()) || d.r.keeper || self.is_haste_equip(card) || d.r.activation_haste {
            v += (self.loop_near(p, Some(card)) - self.loop_near(p, None)).max(0.0);
        }
        v
    }
    /// What the search looks for besides cards and creatures. The weights were measured: turn of the loop with nobody in the way
    /// (test shigeki_alone; 8.6 -> 6.8) and games won in four pods (a graveyard card at 0.5 instead of 1.2: 2 points fewer).
    pub(crate) fn shigeki_value(&self, p: u8) -> f32 {
        let q = &self.pl[p as usize];
        let mut v = -5.0 * q.owes.len() as f32;
        if self.def(self.deck(p).commander).r.free_commander {
            if q.endless { return v + 130.0 }
            // its creatures are there for what they do: it doesn't win by attacking
            for (i, m) in self.bf.iter().enumerate().filter(|(_, m)| m.ctrl == p && m.types & CREATURE != 0 && m.until.is_none()) {
                v -= 0.5 * (self.creature_value(i) - if m.blank { 0.0 } else { self.def(m.card).engine }).max(0.0);
            }
            v += self.loop_near(p, None);
            v -= 0.5 * self.pl[p as usize].tax as f32;
            // the graveyard is a second hand, at {2} a card
            let mana: i32 = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p).map(|i| self.mana_at(i)).sum();
            v += 2.0 * (mana - 8).clamp(0, 8) as f32;
            v += 1.2 * q.gy.iter().filter(|&&c| self.def(c).types & LAND == 0).count().min(20) as f32;
            if self.bf.iter().any(|m| m.ctrl == p && !m.blank && (self.is_haste_equip(m.card) || self.def(m.card).r.activation_haste)) { v += 3.0 }
            if self.loop_ready(p) { v += 60.0 }
        }
        v
    }

    // ---- playing it
    /// One step for real. False if it can't be done or was answered.
    fn step(&mut self, p: u8, s: &Step) -> bool {
        let find = |g: &Game, c: CardId| g.bf.iter().filter(|m| m.ctrl == p && m.card == c && !m.blank).map(|m| m.id).last();
        let me = self.deck(p).commander;
        match s {
            Step::Float => self.float(p),
            Step::Round => {}
            Step::Cast(c, to) => {
                let Some(h) = self.pl[p as usize].hand.iter().position(|x| x == c) else { return false };
                let gift = to.len() > 1 && self.loop_part(*c).is_some_and(|l| l.gift);
                let a = Action::Cast(From::Hand(h), gift as i32);
                if !self.legal(p, a) || to.iter().any(|t| !self.pl[p as usize].gy.contains(t)) { return false }
                self.chosen = to.clone();
                self.act(p, a);
                self.chosen.clear();
                if self.fizzled || self.over { return false }
                if self.def(*c).types & PERMANENT != 0 { return find(self, *c).is_some() }
                return to.iter().all(|t| self.pl[p as usize].hand.contains(t));
            }
            Step::Commander => {
                if !self.legal(p, Action::Cast(From::Cmd, 0)) { return false }
                self.act(p, Action::Cast(From::Cmd, 0));
                if self.fizzled || self.over { return false }
                let Some(id) = find(self, me) else { return false };
                return !self.breaks(p, &[id], &|_, _| true);
            }
            Step::Equip(on) => {
                let Some(t) = find(self, *on) else { return false };
                let Some(e) = self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.is_haste_equip(m.card)).min_by_key(|m| self.def(m.card).r.equip.as_ref().unwrap().cost.mv()).map(|m| (m.id, m.attached)) else { return false };
                if e.1 != t {
                    if !self.legal(p, Action::Equip(e.0, t)) { return false }
                    self.act(p, Action::Equip(e.0, t));
                }
                return !self.breaks(p, &[t], &|_, _| true);
            }
            Step::Crack | Step::Spin => {
                let c = if *s == Step::Spin { Some(me) } else { self.bf.iter().find(|m| m.ctrl == p && self.loop_part(m.card).is_some_and(|l| l.crack)).map(|m| m.card) };
                let Some(id) = c.and_then(|c| find(self, c)) else { return false };
                if !self.legal(p, Action::Ability(id, 0, 0)) { return false }
                self.act(p, Action::Ability(id, 0, 0));
            }
            Step::Channel(cards) => {
                let Some(h) = self.pl[p as usize].hand.iter().position(|&c| c == me) else { return false };
                let k = self.def(me).r.act.iter().position(|a| a.zone == Zone::Hand).unwrap() as u8;
                let x = cards.len() as i32;
                if cards.iter().any(|c| !self.pl[p as usize].gy.contains(c)) { return false }
                let cost = self.act_cost(p, &self.def(me).r.act[k as usize], self.card_view(me, p), x);
                if !self.can_pay(p, &cost, Some(&View { id: IN_HAND, ..self.card_view(me, p) }), 0) { return false }
                self.chosen = cards.clone();
                self.channel(p, h, k, x);
                self.chosen.clear();
            }
        }
        !self.over && self.pl[p as usize].alive
    }
    /// This step's targets are gone: its cost is paid for nothing.
    pub(crate) fn wasted(&mut self, p: u8, s: &Step) {
        let (card, x) = match s { Step::Cast(c, _) => (*c, 0), Step::Channel(v) => (self.deck(p).commander, v.len() as i32), _ => return };
        let Some(h) = self.pl[p as usize].hand.iter().position(|&c| c == card) else { return };
        let v = self.card_view(card, p);
        let cost = match self.def(card).r.act.iter().find(|a| x > 0 && a.zone == Zone::Hand) { Some(a) => self.act_cost(p, a, v, x), None => self.spell_cost(p, card, From::Hand(h), 0) };
        // (as `step`: what can't be paid for isn't begun)
        let v = if x > 0 { View { id: IN_HAND, ..v } } else { v };
        if !self.can_pay(p, &cost, Some(&v), 0) { return }
        self.pay(p, &cost, Some(&v), 0);
        self.pl[p as usize].hand.remove(h);
        if x > 0 { self.pl[p as usize].cmd_zone = true } else { self.to_gy(p, card) }
    }
    /// The loop: the way there and two rounds, really played. Then it is endless.
    pub(super) fn start_loop(&mut self, p: u8) {
        let Some(plan) = self.loop_plan(p) else { return };
        self.pl[p as usize].loops += 1;
        if self.depth > 0 {
            // a trial: it will work
            let me = self.deck(p).commander;
            let q = &mut self.pl[p as usize];
            q.gy.retain(|&c| c != me);
            q.cmd_zone = false;
            self.bf.retain(|m| m.card != me || m.ctrl != p);
            if !self.pl[p as usize].hand.contains(&me) { self.pl[p as usize].hand.push(me) }
            return self.endless(p, plan.net == 0);
        }
        say!(self, "  combo: Shigeki's loop, {} per round", if plan.net > 0 { format!("+{} mana", plan.net) } else { "a card for an opponent".into() });
        self.in_loop = true;
        let (mut ends, mut ok) = (vec![], true);
        let last = plan.steps.iter().rposition(|s| matches!(s, Step::Channel(_))).unwrap();
        for (k, s) in plan.steps.iter().enumerate() {
            // Shigeki is discarded to come back, except in an opening that sends it to the command zone
            self.pl[p as usize].stays_down = k == last || !matches!(plan.steps[k + 1..last.max(k + 1)].iter().find(|s| matches!(s, Step::Commander | Step::Channel(_))), Some(Step::Commander));
            // an opponent exiles the graveyard in response to what needs it
            let needs = match s { Step::Channel(v) | Step::Cast(_, v) => !v.is_empty(), _ => false };
            if needs && self.grave_broken(p) { self.wasted(p, s); ok = false; break }
            if !self.step(p, s) { ok = false; break }
            if *s == Step::Round { ends.push(self.pl[p as usize].pool.iter().sum::<i32>()) }
        }
        self.in_loop = false;
        if !ok || ends.len() < 2 || ends[1] < ends[0] || ends[1] == ends[0] && plan.net > 0 {
            say!(self, "    the loop is broken");
            // left in the graveyard only if it can come back at once
            let me = self.deck(p).commander;
            let back = self.pl[p as usize].gy.contains(&me) && self.can_regrow_commander(p);
            self.pl[p as usize].stays_down = back;
            self.settle();
            return;
        }
        self.endless(p, plan.net == 0);
    }
    /// Does this play reveal cards from the library?
    pub(crate) fn digs_deeper(&self, p: u8, a: Action) -> bool {
        match a {
            Action::Swift => true,
            Action::Cast(f, _) => self.from_card(p, f).is_some_and(|c| self.loop_part(c).is_some_and(|l| l.role == "dig")),
            Action::Ability(id, k, _) => self.idx(id).is_some_and(|i| self.acts(&self.bf[i]).get(k as usize).is_some_and(|a| matches!(a.fx.first(), Some(Fx::Spin { .. })))),
            _ => false,
        }
    }
    /// After a play that brought cards to hand (g): the most that casting one of them right away would add.
    pub(crate) fn found_buys(&self, p: u8, g: &Game, w: &[f32; 4]) -> f32 {
        let had = &self.pl[p as usize].hand;
        let base = g.score(p, w);
        let mut seen: Vec<CardId> = vec![];
        let mut best = 0.0f32;
        for (h, &c) in g.pl[p as usize].hand.iter().enumerate() {
            if self.def(c).types & LAND != 0 || had.contains(&c) || seen.contains(&c) || c == self.deck(p).commander { continue }
            seen.push(c);
            let f = From::Hand(h);
            let x = if self.def(c).cost.x > 0 { g.max_x(p, c, f).min(8) } else { 1 };
            let a = Action::Cast(f, x);
            let a = if g.legal(p, a) { a } else { Action::Cast(f, 0) };
            if !g.legal(p, a) || g.waits(p, a) { continue }
            let mut o = g.probe();
            o.act(p, a);
            best = best.max(o.score(p, w) - base);
        }
        0.9 * best
    }
    /// What it takes to use the commander's ability this turn although it has just been cast, or is not even there: None if it can't
    /// be paid for, or if using it is an action of its own already.
    pub(super) fn swift_steps(&self, p: u8) -> Option<Vec<Step>> {
        let me = self.deck(p).commander;
        let a = self.def(me).r.act.iter().find(|a| a.tap && a.bounce)?;
        if self.phase == Phase::Combat || self.totem() { return None }
        let at = self.bf.iter().position(|m| m.ctrl == p && m.card == me && !m.blank);
        let mut v = vec![];
        let mut cost = self.act_cost(p, a, at.map_or_else(|| self.card_view(me, p), |i| self.view(i)), 0);
        if let Some(i) = at {
            let m = &self.bf[i];
            if m.tapped || !m.sick || m.kw & HASTE != 0 || m.swift { return None }
        } else {
            let hand = self.pl[p as usize].hand.iter().position(|&c| c == me);
            let from = hand.map(From::Hand).or(self.pl[p as usize].cmd_zone.then_some(From::Cmd))?;
            if !self.legal(p, Action::Cast(from, 0)) { return None }
            let k = self.spell_cost(p, me, from, 0);
            for c in 0..5 { cost.c[c] += k.c[c] }
            cost.g += k.g;
            v.push(if hand.is_some() { Step::Cast(me, vec![]) } else { Step::Commander });
        }
        if !self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.activation_haste) {
            let e = self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.is_haste_equip(m.card)).map(|m| self.def(m.card).r.equip.as_ref().unwrap().cost.mv()).min()?;
            cost.g += e as u8;
            v.push(Step::Equip(me));
        }
        v.push(Step::Spin);
        self.can_pay(p, &cost, None, 0).then_some(v)
    }
    /// The first of these steps as a play of its own.
    pub(crate) fn swift_first(&self, p: u8) -> Option<Action> {
        let me = self.deck(p).commander;
        let at = self.bf.iter().filter(|m| m.ctrl == p && m.card == me && !m.blank).map(|m| m.id).last();
        let a = match self.swift_steps(p)?.first()? {
            Step::Commander => Action::Cast(From::Cmd, 0),
            Step::Cast(c, _) => Action::Cast(From::Hand(self.pl[p as usize].hand.iter().position(|x| x == c)?), 0),
            Step::Equip(_) => Action::Equip(self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.is_haste_equip(m.card)).min_by_key(|m| self.def(m.card).r.equip.as_ref().unwrap().cost.mv())?.id, at?),
            _ => Action::Ability(at?, 0, 0),
        };
        self.legal(p, a).then_some(a)
    }
    pub(super) fn swift_spin(&mut self, p: u8) {
        for s in self.swift_steps(p).unwrap_or_default() { if !self.step(p, &s) { break } }
    }
    fn can_regrow_commander(&self, p: u8) -> bool {
        let me = self.deck(p).commander;
        let h = &self.pl[p as usize].hand;
        (0..h.len()).any(|k| self.regrows(p, h[k], me) && self.can_pay(p, &self.spell_cost(p, h[k], From::Hand(k), 0), Some(&self.card_view(h[k], p)), 0)
            && (!self.loop_part(h[k]).unwrap().reveal || h.iter().enumerate().any(|(i, &c)| i != k && self.def(c).colors & 16 != 0)))
    }

    /// What wins with these cards, all of which can be cast again every round. 3: each opponent draws their library (a gift each
    /// round), 2: each opponent's library is milled. `free`: there is mana for more than the loop.
    fn outlet(&self, p: u8, cards: &[CardId], free: bool) -> Option<(u8, CardId)> {
        let role = |r: &str| cards.iter().copied().find(|&c| self.loop_part(c).is_some_and(|l| l.role == r));
        let named = |n: &str| self.db.index.get(n).copied().filter(|c| cards.contains(c));
        let stuff = |c: CardId| self.def(c).types & (ARTIFACT | ENCHANTMENT) != 0 && !self.def(c).legendary;
        let stuffs = cards.iter().filter(|&&c| stuff(c)).count();
        let haste = self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.activation_haste) || cards.iter().any(|&c| self.def(c).r.activation_haste || self.is_haste_equip(c));
        let wear = role("wear");
        let zap = role("recycle_with").or(wear).or(named("Beast Within"));
        let peerless = cards.iter().copied().find(|&c| self.loop_part(c).is_some_and(|l| l.gift && l.regrow.is_some()));
        if let Some(c) = peerless {
            // it needs a second permanent card in the graveyard every round: one that sacrifices itself, or that a spell destroys
            let again = role("recycle").is_some() || role("recycle_with").is_some() && stuffs >= 1 || cards.iter().any(|&c| self.loop_part(c).is_some_and(|l| l.crack)) && haste
                || wear.is_some() && stuffs >= 1 || named("Beast Within").is_some() && cards.iter().any(|&c| self.def(c).types & (CREATURE | ARTIFACT | ENCHANTMENT) != 0 && !self.def(c).legendary);
            if !free || again { return Some((3, c)) }
        }
        if !free { return None }
        if let (Some(c), true) = (wear, stuffs >= 2) { return Some((3, c)) }
        if let (Some(c), true) = (role("mill"), zap.is_some()) { return Some((2, c)) }
        None
    }
    /// Can it go through the whole library with endless mana?
    fn digs(&self, p: u8, cards: &[CardId]) -> bool {
        let spins = !self.totem() && (self.bf.iter().any(|m| m.ctrl == p && !m.blank && (self.def(m.card).r.activation_haste || self.is_haste_equip(m.card))) || cards.iter().any(|&c| self.def(c).r.activation_haste || self.is_haste_equip(c)));
        spins || cards.iter().any(|&c| self.loop_part(c).is_some_and(|l| l.role == "dig"))
    }
    /// The loop runs. Every round the Channel returns every nonlegendary card in the graveyard.
    fn endless(&mut self, p: u8, draw_out: bool) {
        let me = self.deck(p).commander;
        let all = |g: &Game| -> Vec<CardId> {
            let q = &g.pl[p as usize];
            q.hand.iter().chain(&q.gy).copied().chain(g.bf.iter().filter(|m| m.owner == p && m.ctrl == p && !m.blank && !m.copy).map(|m| m.card)).filter(|&c| c != me).collect()
        };
        let mut cards = all(self);
        let mut out = self.outlet(p, &cards, !draw_out);
        if out.is_none() && !draw_out {
            let creature = |g: &Game, c: CardId| g.def(c).types & CREATURE != 0;
            let tutor = cards.iter().any(|&c| self.loop_part(c).is_some_and(|l| l.role == "tutor"));
            if tutor && !self.digs(p, &cards) {
                // creatures to hand, one a round: what gets on from there?
                let mut more = cards.clone();
                more.extend(self.pl[p as usize].library.iter().copied().filter(|&c| creature(self, c)));
                if self.outlet(p, &more, true).is_some() || self.digs(p, &more) {
                    let q = &mut self.pl[p as usize];
                    let (yes, no): (Vec<CardId>, Vec<CardId>) = q.library.iter().copied().partition(|&c| self.db.cards[c as usize].types & CREATURE != 0);
                    q.library = no;
                    q.hand.extend(yes);
                    say!(self, "    every creature card from the library to hand");
                    cards = all(self);
                    out = self.outlet(p, &cards, true);
                }
            }
            if out.is_none() && self.digs(p, &cards) {
                let mut n = 0;
                while out.is_none_or(|o| o.0 < 3) {
                    let Some(c) = self.pl[p as usize].library.pop() else { break };
                    self.to_gy(p, c);
                    cards.push(c);
                    n += 1;
                    out = self.outlet(p, &cards, true).or(out);
                }
                self.pl[p as usize].known_top = false;
                say!(self, "    goes through {n} cards of the library");
            }
        }
        let (kind, card) = out.unwrap_or((1, me));
        if self.stats.looped[p as usize].1 < kind && self.depth == 0 { self.stats.looped[p as usize] = (self.turn, kind) }
        // answers to the spell that wins: it comes back every round, so all of them are needed
        if kind > 1 { for _ in 0..12 { if !self.countered(p, card, 0) { break } } }
        let q = &mut self.pl[p as usize];
        q.endless = true;
        if !draw_out {
            q.pool[4] += 200;
            // the last Channel leaves only what is needed for it
            let db = self.db;
            let (up, down): (Vec<CardId>, Vec<CardId>) = q.gy.iter().partition(|&&c| !db.cards[c as usize].legendary);
            q.gy = down;
            q.hand.extend(up);
        }
        match kind {
            3 => {
                say!(self, "    {} with a gift, again and again: each opponent draws a whole library", self.def(card).name);
                for o in self.opps(p) {
                    let n = self.pl[o as usize].library.len() as i32 + 1;
                    if self.depth == 0 { self.draw(o, n) } else if !self.cant_be_out(o) { self.pl[o as usize].life = -999 }
                }
            }
            2 => {
                say!(self, "    {} again and again: each opponent's library is milled away", self.def(card).name);
                for o in self.opps(p) {
                    let o = &mut self.pl[o as usize];
                    o.gy.append(&mut o.library);
                }
            }
            _ => say!(self, "    endless mana"),
        }
        self.settle();
    }

    // ---- Channel
    pub fn can_channel(&self, p: u8, h: usize, k: u8, x: i32) -> bool {
        let q = &self.pl[p as usize];
        let Some(&c) = q.hand.get(h) else { return false };
        let Some(a) = self.def(c).r.act.get(k as usize).filter(|a| a.zone == Zone::Hand && a.cost.x > 0) else { return false };
        let v = View { id: IN_HAND, ..self.card_view(c, p) };
        // --- named (X is no number of targets: Shark Typhoon)
        let deep = matches!(a.fx.first(), Some(Fx::Recover { .. }));
        x >= deep as i32 && (!deep || q.gy.iter().filter(|&&c| !self.def(c).legendary).count() as i32 >= x) && self.can_pay(p, &self.act_cost(p, a, v, x), Some(&v), 0)
    }
    pub(super) fn channel(&mut self, p: u8, h: usize, k: u8, x: i32) {
        let card = self.pl[p as usize].hand[h];
        let v = View { id: IN_HAND, ..self.card_view(card, p) };
        let a = &self.def(card).r.act[k as usize];
        self.pay(p, &self.act_cost(p, a, v, x), Some(&v), 0);
        self.pl[p as usize].hand.remove(h);
        say!(self, "  Channel {} (X={x})", self.def(card).name);
        // it is discarded as a cost, the targets are chosen before: it can't be one (and is legendary)
        let mut c = self.ctx(p, v);
        c.x = x;
        // --- named (nothing that could aim at it: it is discarded first)
        if !matches!(a.fx.first(), Some(Fx::Recover { .. })) {
            self.to_gy(p, card);
            self.discarded(p, card);
            self.run(&a.fx, &mut c);
            return self.settle();
        }
        self.run(&a.fx, &mut c);
        self.to_gy(p, card);
        self.discarded(p, card);
        // outside the loop it goes to the command zone. (Left in the graveyard for a regrowth it was often forgotten there: the regrowth
        // returned something else, and the deck did nothing for the rest of the game.)
        if !self.in_loop { self.pl[p as usize].stays_down = false }
        self.settle();
    }
    /// A commander whose owner lets it go anywhere: from the graveyard or exile to the command zone, unless it is to come back.
    pub(super) fn commander_up(&mut self) {
        for p in 0..self.pl.len() {
            let c = self.deck(p as u8).commander;
            if !self.def(c).r.free_commander { continue }
            let q = &mut self.pl[p];
            if let Some(k) = q.gone.iter().position(|&x| x == c) { q.gone.remove(k); q.cmd_zone = true }
            match q.gy.iter().position(|&x| x == c) {
                Some(k) if !q.stays_down => { q.gy.remove(k); q.cmd_zone = true }
                None => q.stays_down = false,
                _ => {}
            }
        }
    }

    // ---- what lands and creatures make
    pub(super) fn refresh_shigeki(&mut self) {
        let (mut keepers, mut swift, mut levels) = (0, 0u8, 0u8);
        let mut auras: Vec<(u32, i32)> = vec![];
        for m in self.bf.iter().filter(|m| !m.blank) {
            let r = &self.def(m.card).r;
            keepers += r.keeper as i32;
            swift |= (r.activation_haste as u8) << m.ctrl;
            levels |= (r.level_grant.is_some() as u8) << m.ctrl;
            if m.attached != 0 && r.land_mana > 0 { auras.push((m.attached, r.land_mana)) }
            // --- named6
            if let (true, Some(n)) = (m.attached != 0, &r.land_mana_by) { auras.push((m.attached, self.num(n, &self.ctx(m.ctrl, self.view(self.idx(m.id).unwrap()))))) }
        }
        let keepable = self.db.keepable;
        for m in &mut self.bf {
            m.swift = swift >> m.ctrl & 1 == 1 && m.types & CREATURE != 0;
            m.levels = levels >> m.ctrl & 1 == 1;
            m.plus = if m.types & LAND == 0 { 0 } else { auras.iter().filter(|a| a.0 == m.id).map(|a| a.1).sum::<i32>() + if m.subs & keepable != 0 { keepers } else { 0 } };
        }
    }
    /// The most that one of p's Forests makes.
    pub(super) fn best_forest(&self, p: u8) -> i32 {
        self.bf.iter().filter(|m| m.ctrl == p && m.types & LAND != 0 && m.subs & self.db.forest != 0 && !m.moon).map(|m| 1 + m.plus).max().unwrap_or(0)
    }
    /// Joraga Treespeaker's last level gives other Elves its mana ability.
    pub(super) fn level_mana(&self, i: usize) -> i32 {
        let p = self.bf[i].ctrl;
        if !self.bf[i].levels { return 0 }
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).filter_map(|m| self.def(m.card).r.level_grant.as_ref().filter(|g| m.charge >= g.1).map(|g| (m.id, g)))
            .filter(|(id, g)| self.fits_at(&g.0, i, p, *id)).map(|(_, g)| g.2).max().unwrap_or(0)
    }
    /// The mana of the permanent at i, n by its own text.
    pub(crate) fn mana_with(&self, i: usize, n: i32) -> i32 {
        let m = &self.bf[i];
        let r = &self.def(m.card).r;
        let n = if m.blank && m.lizard { 0 } else if r.arbor { self.best_forest(m.ctrl) } else if r.level_grant.is_some() && m.charge < 1 { 0 } else { n };
        n.max(self.level_mana(i)) + if n > 0 { m.plus } else { 0 }
    }
    /// The part of an ability's cost that mana for abilities of creatures pays, and who makes it. It goes first.
    pub(super) fn creature_mana(&self, p: u8, cost: &Cost, spell: Option<&View>, skip: u32) -> Option<(Cost, Vec<usize>)> {
        let v = spell.filter(|v| v.id != 0 && v.types & CREATURE != 0)?;
        let (mut rest, mut used) = (*cost, vec![]);
        for (i, m) in self.bf.iter().enumerate() {
            if m.ctrl != p || m.id == skip || rest.mv() == 0 || !self.pays_abilities(m) { continue }
            let a = self.def(m.card).r.mana.iter().find(|a| a.abil_only)?;
            if a.only.as_ref().is_some_and(|f| !self.fits(f, v, p, 0)) { continue }
            let mut n = a.n;
            // one colour
            if let Some(c) = (0..5).max_by_key(|&c| rest.c[c]) { let k = n.min(rest.c[c] as i32); rest.c[c] -= k as u8; n -= k }
            rest.g -= n.min(rest.g as i32) as u8;
            used.push(i);
        }
        (!used.is_empty()).then_some((rest, used))
    }
    /// An Aura that makes a land better: one of your own, the best to untap again. None: another kind of Aura.
    pub(crate) fn pick_land_aura(&self, p: u8, q: &Equip, id: u32) -> Option<Option<usize>> {
        let f = q.aura.as_ref()?;
        if q.moon || q.land || !f.0.iter().all(|f| f.types & LAND != 0 || f.sub == self.db.forest) { return None }
        Some((0..self.bf.len()).filter(|&i| {
            let m = &self.bf[i];
            m.ctrl == p && m.types & LAND != 0 && !m.moon && self.targetable(i, p) && self.def(m.card).r.mana.iter().any(|a| a.c == "G" || self.any.ivy && (a.c.contains('G') || a.c == "any")) && self.fits(f, &self.view(i), p, id)
        }).max_by_key(|&i| { let m = &self.bf[i]; (m.subs & self.db.forest != 0, m.types & BASIC != 0, !m.tapped, m.plus, std::cmp::Reverse(m.id)) }))
    }

    // ---- defence
    pub(crate) fn shielded(&self, p: u8) -> bool { self.pl[p as usize].calm || self.pl[p as usize].aegis.is_some() || self.pl[p as usize].haven || self.any.shigeki && self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.shield) }
    pub(crate) fn kept_off(&self, i: usize, q: u8) -> bool {
        self.bf.iter().any(|m| m.ctrl == q && !m.blank && self.def(m.card).r.no_attack.as_ref().is_some_and(|f| self.fits_at(f, i, q, 0)))
            // --- staples
            || self.any.arms && self.spellbound(i, q)
    }
    /// Could the next attacks kill?
    pub(crate) fn in_danger(&self, p: u8) -> bool { self.danger(p) >= 8.0 }
    /// Veil of Summer, once a counterspell is aimed at one's own spell.
    pub(super) fn summer_answers(&mut self, p: u8) -> bool {
        if !self.any.shigeki { return false }
        let Some(h) = self.pl[p as usize].hand.iter().position(|&c| self.def(c).r.summer) else { return false };
        let a = Action::Cast(From::Hand(h), 0);
        if !self.legal(p, a) { return false }
        if self.is_human(p) { let by = self.pl[p as usize].hand[h]; if !self.human_shields(p, by, a) { return false } }
        say!(self, "  {} responds:", self.name(p));
        let keep = std::mem::take(&mut self.chosen);
        self.act(p, a);
        self.chosen = keep;
        self.fizzled = false;
        self.pl[p as usize].veil
    }
    pub(super) fn upkeep_costs(&mut self, p: u8) {
        self.upkeep_debts(p);
        if !self.pl[p as usize].alive { return }
        let ids: Vec<u32> = self.bf.iter().filter(|m| m.ctrl == p && !m.blank && (self.def(m.card).r.cumulative.is_some() || self.def(m.card).r.cumulative_life > 0)).map(|m| m.id).collect();
        for id in ids {
            let Some(i) = self.idx(id) else { continue };
            self.bf[i].age += 1;
            let (r, age) = (&self.def(self.bf[i].card).r, self.bf[i].age);
            let mut k = r.cumulative.unwrap_or_default();
            k.g = (k.g as i32 * age) as u8;
            let life = r.cumulative_life * age;
            let mut g = self.probe();
            g.bf[i].blank = true;
            g.bf.remove(i);
            // is it still needed?
            let risk = g.danger(p) - self.danger(p);
            let want = self.pl[p as usize].life > life && if life > 0 { risk >= 6.0 } else { age == 1 || risk > 1.2 * k.mv() as f32 };
            let about = self.bf[i].card;
            let title = self.titled(p, || format!("Keep {} for {}?", self.def(about).name, if life > 0 { format!("{life} life") } else { cost_text(&k) }));
            let able = self.pl[p as usize].life > life && self.can_pay(p, &k, None, 0);
            if able && self.choose_may(p, &title, Some(about), |_| want) {
                self.pay(p, &k, None, 0);
                self.lose_life(p, life);
                say!(self, "  keeps {} for {}", self.def(self.bf[i].card).name, if life > 0 { format!("{life} life") } else { format!("{} mana", k.mv()) });
            } else {
                say!(self, "  gives up {}", self.def(self.bf[i].card).name);
                self.leave(i, How::Sacrifice);
            }
        }
        self.settle();
    }
    /// What a Pact asks for at this upkeep: paid, or the game is lost.
    pub(super) fn upkeep_debts(&mut self, p: u8) {
        for k in std::mem::take(&mut self.pl[p as usize].owes) {
            if self.can_pay(p, &k, None, 0) { self.pay(p, &k, None, 0); say!(self, "  pays {} it owes", k.mv()) }
            else if !self.cant_be_out(p) {
                say!(self, "  can't pay {} it owes", k.mv());
                self.pl[p as usize].life = -999;
                self.settle();
                return;
            }
        }
    }

    // ---- effects
    fn quick_worth(&self, p: u8, c: CardId) -> f32 { self.want(p, c) + self.loop_gain(p, c) }
    /// Different cards that match, the most promising first.
    fn picks(&self, p: u8, zone: &[CardId], f: &Filter, n: usize) -> Vec<CardId> {
        let mut v: Vec<CardId> = zone.to_vec();
        v.sort();
        v.dedup();
        v.retain(|&c| self.fits(f, &self.card_view(c, p), p, 0));
        let mut v: Vec<(f32, CardId)> = v.into_iter().map(|c| (self.quick_worth(p, c), c)).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        v.truncate(n);
        v.into_iter().map(|x| x.1).collect()
    }
    fn from_grave(&mut self, p: u8, c: CardId) -> bool {
        let q = &mut self.pl[p as usize];
        let Some(k) = q.gy.iter().position(|&x| x == c) else { return false };
        q.gy.remove(k);
        q.hand.push(c);
        say!(self, "    returns {}", self.def(c).name);
        true
    }
    fn from_library(&mut self, p: u8, c: CardId) -> bool {
        let q = &mut self.pl[p as usize];
        let Some(k) = q.library.iter().position(|&x| x == c) else { return false };
        q.library.remove(k);
        say!(self, "    finds {}", self.def(c).name);
        true
    }
    /// The top n cards, revealed.
    fn reveal(&mut self, p: u8, n: i32) -> Vec<CardId> {
        let v: Vec<CardId> = (0..n).map_while(|_| self.pop_top(p)).collect();
        if self.log.is_some() { say!(self, "    reveals {}", v.iter().map(|&c| self.def(c).name.as_str()).collect::<Vec<_>>().join(", ")) }
        v
    }
    pub(super) fn apply_shigeki(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::Recover { f, n, modes } => {
                let n = self.num(n, c);
                let chosen = std::mem::take(&mut self.chosen);
                if !chosen.is_empty() { for k in chosen { self.from_grave(me, k); } return }
                if self.is_human(me) {
                    let least = if self.optional(c, "return") { 0 } else { n.max(0) as usize };
                    if modes.is_empty() && n > 2 {
                        let v = self.choose_back(me, "Return which cards to your hand?", Some(c.src.card), |g, k| g.fits(f, &g.card_view(k, me), me, 0), least, n as usize, |g| g.picks(me, &g.pl[me as usize].gy, f, n as usize));
                        for k in v { self.from_grave(me, k); }
                        return;
                    }
                    let mut left: Vec<&Filter> = modes.iter().collect();
                    for _ in 0..n {
                        let gy = self.pl[me as usize].gy.clone();
                        let ok = |g: &Game, k: CardId| if modes.is_empty() { g.fits(f, &g.card_view(k, me), me, 0) } else { left.iter().any(|f| g.fits(f, &g.card_view(k, me), me, 0)) };
                        let best = |g: &Game| {
                            let v = if modes.is_empty() { g.picks(me, &gy, f, 5) } else { left.iter().flat_map(|f| g.picks(me, &gy, f, 1)).collect() };
                            v.get(g.try_each(me, v.len(), |g, k| { g.from_grave(me, v[k]); })).and_then(|c| gy.iter().position(|x| x == c))
                        };
                        let Some(k) = self.choose_seen(me, "Return which card to your hand?", Some(c.src.card), least == 0, &gy, ok, best).map(|k| gy[k]) else { return };
                        if let Some(i) = left.iter().position(|f| self.fits(f, &self.card_view(k, me), me, 0)) { left.remove(i); }
                        self.from_grave(me, k);
                    }
                    return;
                }
                if n > 2 || !modes.is_empty() || self.depth > 0 || self.playout {
                    // one after the other, each the best that is left
                    let mut left: Vec<&Filter> = modes.iter().collect();
                    for _ in 0..n {
                        let q = &self.pl[me as usize].gy;
                        let best = if modes.is_empty() { self.picks(me, q, f, 1).first().copied() } else {
                            let all: Vec<CardId> = left.iter().flat_map(|f| self.picks(me, q, f, 1)).collect();
                            all.into_iter().max_by(|&a, &b| self.quick_worth(me, a).total_cmp(&self.quick_worth(me, b)))
                        };
                        let Some(k) = best else { break };
                        if let Some(i) = left.iter().position(|f| self.fits(f, &self.card_view(k, me), me, 0)) { left.remove(i); }
                        self.from_grave(me, k);
                    }
                    return;
                }
                for _ in 0..n {
                    let v = self.picks(me, &self.pl[me as usize].gy, f, 5);
                    if v.is_empty() { return }
                    let k = self.try_each(me, v.len(), |g, k| { g.from_grave(me, v[k]); });
                    self.from_grave(me, v[k]);
                }
            }
            Fx::UntapAll { f } => {
                if self.active == me && self.phase != Phase::Combat { self.float_lands(me, f, c) }
                for i in 0..self.bf.len() { if self.fits_at(f, i, me, c.src.id) { self.bf[i].wake() } }
            }
            Fx::AnimateLands => for m in self.bf.iter_mut().filter(|m| m.ctrl == me && m.types & LAND != 0) {
                m.crewed = true;
                m.tbase = Some([2, 2]);
            },
            Fx::CollectEvidence { n } => {
                let mut v: Vec<(f32, CardId)> = self.pl[me as usize].gy.iter().map(|&k| (self.quick_worth(me, k), k)).collect();
                v.sort_by(|a, b| (a.0 / self.def(a.1).mv.max(1) as f32 + (self.def(a.1).mv == 0) as u8 as f32 * 99.0).total_cmp(&(b.0 / self.def(b.1).mv.max(1) as f32 + (self.def(b.1).mv == 0) as u8 as f32 * 99.0)));
                let (mut sum, mut out) = (0, vec![]);
                for x in v { if sum >= *n { break } sum += self.def(x.1).mv; out.push(x) }
                // whatever wasn't needed after all stays, the most useful first
                out.sort_by(|a, b| b.0.total_cmp(&a.0));
                out.retain(|x| { let mv = self.def(x.1).mv; if sum - mv >= *n { sum -= mv; false } else { true } });
                let mut out: Vec<CardId> = out.into_iter().map(|x| x.1).collect();
                if self.is_human(me) {
                    // card by card, until it is enough
                    let (plan, mut gy, mut got) = (std::mem::take(&mut out), self.pl[me as usize].gy.clone(), 0);
                    while got < *n && !self.over {
                        let title = format!("Exile which card from your graveyard? (mana value {got} of {n})");
                        let best = |_: &Game| plan.iter().find_map(|c| gy.iter().position(|x| x == c));
                        let Some(k) = self.choose_seen(me, &title, Some(c.src.card), false, &gy, |g, k| g.def(k).mv > 0, best) else { break };
                        got += self.def(gy[k]).mv;
                        out.push(gy.remove(k));
                    }
                }
                for k in out {
                    let q = &mut self.pl[me as usize];
                    let i = q.gy.iter().position(|&x| x == k).unwrap();
                    q.gy.remove(i);
                    q.gone.push(k);
                    say!(self, "    exiles {}", self.def(k).name);
                }
            }
            Fx::Spin { n } => {
                let mut v = self.reveal(me, *n);
                let best = |g: &Game| v.iter().enumerate().filter(|(_, &k)| g.def(k).types & LAND != 0 && !(g.def(k).r.refuge && !g.in_danger(me)))
                    .max_by_key(|(_, &k)| (g.def(k).r.refuge, g.def(k).r.mana.iter().any(|a| a.c == "G"), g.def(k).types & BASIC != 0)).map(|x| x.0);
                let land = self.choose_seen(me, "Put which land onto the battlefield tapped?", Some(c.src.card), true, &v, |g, k| g.def(k).types & LAND != 0, best);
                let land = land.map(|i| v.remove(i));
                for k in v { self.to_gy(me, k) }
                if let Some(k) = land { self.place = Some(Place::Library); self.enter(k, me, me, 0, true, false, None); }
            }
            Fx::MillPick { n, f } => {
                let v = self.reveal(me, *n);
                for &k in &v { self.to_gy(me, k) }
                let person = self.is_human(me);
                let p = self.picks(me, &v, f, if person { usize::MAX } else { 4 });
                if p.is_empty() { return }
                let k = self.ask_each(me, "Put which of these cards into your hand?", Some(c.src.card), p.len() + (person && self.optional(c, " may ")) as usize, |_, k| or_none(p.get(k).map(|&k| Pick::Card(k))), |g, k| if let Some(&k) = p.get(k) { g.from_grave(me, k); });
                if let Some(&k) = p.get(k) { self.from_grave(me, k); }
            }
            Fx::WindingWay { n } => {
                // chosen before the cards are seen: whatever there is more of among what the player lacks
                let part = |g: &Game, t: u8| {
                    let l = &g.pl[me as usize].library;
                    let w: f32 = l.iter().filter(|&&k| g.def(k).types & t != 0).map(|&k| g.quick_worth(me, k)).sum();
                    w / l.len().max(1) as f32
                };
                let creature = self.ask_by(me, "Which cards go to your hand?", Some(c.src.card), 2, |_, k| Pick::Text(["Creatures", "Lands"][k].into()), |g| (part(g, CREATURE) <= part(g, LAND)) as usize) == 0;
                let t = if creature { CREATURE } else { LAND };
                say!(self, "    chooses {}", if t == LAND { "land" } else { "creature" });
                for k in self.reveal(me, *n) {
                    if self.db.cards[k as usize].types & t != 0 { self.pl[me as usize].hand.push(k) } else { self.to_gy(me, k) }
                }
            }
            Fx::Reunion => {
                let q = &self.pl[me as usize];
                let f = Filter::try_from(format!("creature mv<={}", c.x)).unwrap();
                let v = self.picks(me, &q.library, &f, if self.is_human(me) { usize::MAX } else { 8 });
                // (by the names of the types: a type that no filter mentions has no bit) every type, those of its card, what it has become
                let shown: Vec<(bool, &[String], u128)> = self.bf.iter().filter(|m| m.ctrl == me && m.types & CREATURE != 0).map(|m| (m.kw & CHANGELING != 0, self.kinds_of(m), m.subs))
                    .chain(q.hand.iter().map(|&k| self.def(k)).filter(|d| d.types & CREATURE != 0).map(|d| (d.kw & CHANGELING != 0, &d.kinds[..], d.subs))).collect();
                let two = |t: &String| { let b = self.db.sub_bit(t); shown.iter().filter(|x| x.0 || x.1.contains(t) || x.2 & b != 0).count() >= 2 };
                let kin = |k: CardId| if self.def(k).kw & CHANGELING != 0 { shown.iter().flat_map(|x| x.1).any(two) || shown.iter().filter(|x| x.0).count() >= 2 } else { self.def(k).kinds.iter().any(two) };
                let v: Vec<(CardId, bool)> = v.into_iter().map(|k| (k, kin(k))).collect();
                let go = |g: &mut Game, k: usize| {
                    let (card, field) = v[k];
                    g.from_library(me, card);
                    if field { g.place = Some(Place::Library); g.enter(card, me, me, 0, false, false, None); } else { g.pl[me as usize].hand.push(card) }
                };
                if !v.is_empty() {
                    let k = self.ask_each(me, "Search your library for which creature?", Some(c.src.card), v.len(), |_, k| Pick::Card(v[k].0).with(if v[k].1 { "onto the battlefield" } else { "to your hand" }), go);
                    go(self, k);
                }
                self.shuffle_library(me);
            }
            Fx::Uncage => {
                let f = Filter::try_from(format!("creature mv<={} mv>={}", c.x, c.x)).unwrap();
                for _ in 0..c.x {
                    let person = self.is_human(me);
                    let v = self.picks(me, &self.pl[me as usize].library, &f, if person { usize::MAX } else { 1 });
                    let Some(k) = self.choose_card(me, "Put which creature from your library into your hand?", Some(c.src.card), true, &v, |_| (!v.is_empty()).then_some(0)).map(|k| v[k]) else { break };
                    self.from_library(me, k);
                    self.pl[me as usize].hand.push(k);
                }
                self.shuffle_library(me);
            }
            Fx::FetchBest { f, to, tapped } => {
                let v = self.picks(me, &self.pl[me as usize].library, f, if self.is_human(me) { usize::MAX } else { 6 });
                // (a land that this may find goes onto the battlefield, anything else to hand)
                let go = |g: &mut Game, k: usize| {
                    g.from_library(me, v[k]);
                    if *to == To::Battlefield || g.def(v[k]).types & LAND != 0 && *tapped { g.place = Some(Place::Library); g.enter(v[k], me, me, 0, *tapped, false, None); } else { g.pl[me as usize].hand.push(v[k]) }
                };
                if !v.is_empty() {
                    let k = self.ask_each(me, "Search your library for which card?", Some(c.src.card), v.len(), |_, k| Pick::Card(v[k]), go);
                    go(self, k);
                }
                self.shuffle_library(me);
            }
            Fx::ShuffleAway { f } => {
                if let Some(i) = self.idx(c.src.id) { self.leave(i, How::Exile) }
                if let Some(i) = self.aim_removal(&Sel::Target(f.clone()), How::Bottom, c) {
                    let Some(i) = self.targeted(i, me) else { return };
                    let o = self.bf[i].owner;
                    say!(self, "    shuffles away {}", self.def(self.bf[i].card).name);
                    self.leave(i, How::Bottom);
                    self.shuffle_library(o);
                }
            }
            Fx::Owe { cost } => self.pl[me as usize].owes.push(*cost),
            Fx::Fog => { self.fog = true; say!(self, "    no combat damage this turn") }
            Fx::VeilTurn => {
                self.pl[me as usize].veil = true;
                if self.cond(&Cond::OppCastDark, c) { self.draw(me, 1) }
            }
            Fx::Lizard => if let Some(i) = self.idx(c.it.id) {
                say!(self, "    {} is a 4/4 Lizard", self.def(self.bf[i].card).name);
                self.bf[i].lizard = true;
            },
            _ => unreachable!(),
        }
    }
    /// Before an untap effect resolves: the matching lands are tapped for mana.
    fn float_lands(&mut self, p: u8, f: &Filter, c: &Ctx) {
        for s in self.sources(p, None, 0) {
            if self.bf[s.i].types & LAND == 0 || s.filter.is_some() || s.life > 0 || !self.fits_at(f, s.i, p, c.src.id) { continue }
            self.bf[s.i].tapped = true;
            self.prick(p, s.i);
            self.pl[p as usize].pool[if s.mask & 16 != 0 { 4 } else { 5 }] += s.n;
        }
    }
}
