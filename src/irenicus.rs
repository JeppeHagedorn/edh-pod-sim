//! Creatures that hurt whoever controls them, and ways to hand them over: control given away or exchanged (for good), text boxes exchanged, creatures
//! that are goaded for the rest of the game and can't be sacrificed, "your opponents can't lose the game", infect, damage to a player as a trigger,
//! face-down cards with a morph cost, storage of a stolen card. Everything is switched by `Game::any.gifts`. A child module of game.rs.
use super::*;
use crate::pilot::life_value;
use crate::say;

/// So far below zero a permanent is worth to its controller before that player would spend removal on it.
const BURDEN: f32 = -2.0;

/// What a permanent was before it got another one's text box.
#[derive(Clone, Debug)]
pub struct Skin {
    pub card: CardId,
    orig: Option<CardId>,
    stays: bool,
    pub(super) imprint: Option<([i32; 2], u128)>,
    csub: Option<u128>,
    csub_after: Option<u128>,
    /// the permanent that keeps the text boxes exchanged
    by: u32,
}

impl Game {
    // ---- rules
    /// An opponent of p has something that says "your opponents can't lose the game".
    pub fn unlosing(&self, p: u8) -> bool {
        self.any.gifts && (self.bf.iter().any(|m| m.ctrl != p && !m.blank && self.def(m.card).r.mercy)
            // --- names2
            || self.any.lasting && self.rulings().iter().any(|x| x.0 != p && self.def(x.1).r.mercy))
    }
    /// Nothing can make q lose: a permanent of its own (Platinum Angel), a rule for the turn (Angel's Grace), or something of an opponent's. (`rare` sees only the permanents, not what they were given nor the rules.)
    pub(crate) fn cant_be_out(&self, q: u8) -> bool {
        self.any.rare & CANT_LOSE != 0 && self.rare(CANT_LOSE).any(|m| m.ctrl == q) || self.any.lasting && (self.bf.iter().any(|m| m.given.is_some() && m.ctrl == q && !m.blank && m.gifts().iter().any(|g| self.def(g.0).r.cant_lose))
            || { let l = &self.pl[q as usize]; l.alive && l.emblems.iter().copied().chain(l.rules.iter().map(|r| r.card)).any(|c| self.def(c).r.cant_lose) }) || self.unlosing(q)
            // --- named7 (Cloudsteel Kirin on one of its creatures)
            || self.any.named && self.bf.iter().any(|m| m.attached != 0 && !m.blank && self.def(m.card).r.safe_worn && self.idx(m.attached).is_some_and(|i| self.bf[i].ctrl == q))
    }
    /// It was given to its controller for good, or wears something that says so.
    pub(crate) fn bound(&self, i: usize) -> bool {
        let m = &self.bf[i];
        self.any.gifts && (m.bound || self.bf.iter().any(|a| a.attached == m.id && !a.blank && self.def(a.card).r.suit))
    }
    /// Assault Suit's "can't attack you" (its controller, or that player's planeswalkers).
    pub(super) fn suited_against(&self, m: &Perm, q: u8) -> bool {
        self.any.gifts && self.bf.iter().any(|a| a.attached == m.id && a.ctrl == q && !a.blank && self.def(a.card).r.suit)
    }
    /// How many creatures may attack q each combat.
    pub(super) fn crowd_limit(&self, q: u8) -> usize {
        if !self.any.limits { return usize::MAX }
        self.bf.iter().filter(|m| m.ctrl == q && !m.blank).map(|m| self.def(m.card).r.crawl).filter(|&n| n > 0).min().map_or(usize::MAX, |n| n as usize)
            // --- named3
            .min(if self.any.named && self.bf.iter().any(|m| m.ctrl == q && !m.blank && m.tapped && self.def(m.card).r.crawl_if.as_ref().is_some_and(|k| self.cond(k, &self.ctx(q, self.view(self.idx(m.id).unwrap()))))) { 1 } else { usize::MAX })
    }
    /// Only so many creatures attack a player with Crawlspace: those that have to first, then the biggest.
    pub(super) fn crowd_out(&self, mut a: Vec<(u32, u8)>) -> Vec<(u32, u8)> {
        for q in self.opps(self.active) {
            let n = self.crowd_limit(q);
            if a.iter().filter(|x| x.1 == q).count() <= n { continue }
            let worth = |id: u32| self.idx(id).map_or((false, 0), |i| { let m = &self.bf[i]; (m.kw & MUST_ATTACK != 0 || m.goaded | m.urged != 0, m.p) });
            let mut v: Vec<u32> = a.iter().filter(|x| x.1 == q).map(|x| x.0).collect();
            v.sort_by_key(|&id| std::cmp::Reverse(worth(id)));
            v.truncate(n);
            a.retain(|x| x.1 != q || v.contains(&x.0));
        }
        a
    }
    /// p can't cast creature spells.
    pub(super) fn golem(&self, p: u8) -> bool { self.any.gifts && self.has(p, |r| r.no_creatures) }
    /// Sower of Discord: two players are chosen. (The pilot: opponents, the one it wants to see dead first.)
    pub(super) fn choose_pair(&mut self, id: u32) {
        let Some(i) = self.idx(id) else { return };
        let (me, card) = (self.bf[i].ctrl, self.bf[i].card);
        let w = self.weights(me);
        let mut all: Vec<u8> = (0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive).collect();
        all.sort_by(|&a, &b| (a == me).cmp(&(b == me)).then(w[b as usize].total_cmp(&w[a as usize])));
        let a = self.choose_player(me, "Choose the first player", Some(card), &all, |_| all.first().copied()).unwrap_or(me);
        let rest: Vec<u8> = all.iter().copied().filter(|&q| q != a).collect();
        let Some(b) = self.choose_player(me, "Choose the second player", Some(card), &rest, |_| rest.first().copied()) else { return };
        if let Some(i) = self.idx(id) { self.bf[i].pair = 1 << a | 1 << b }
        say!(self, "    {} and {} are chosen", self.name(a), self.name(b));
    }
    /// Goaded for the rest of the game (or while somebody has it): part of `urged`.
    pub(super) fn prod(&mut self) {
        for m in &mut self.bf { for &(by, with) in &m.prodded { if with.is_none_or(|q| q == m.ctrl) { m.urged |= 1 << by } } }
    }
    /// Before state-based actions: exchanged text boxes go back once what exchanged them is gone.
    pub(super) fn unskin(&mut self) {
        for i in 0..self.bf.len() {
            let Some(by) = self.bf[i].skin.as_ref().map(|s| s.by) else { continue };
            if self.idx(by).is_some_and(|k| !self.bf[k].blank) { continue }
            let m = &mut self.bf[i];
            let s = m.skin.take().unwrap();
            (m.card, m.orig, m.stays, m.imprint, m.csub, m.csub_after) = (s.card, s.orig, s.stays, s.imprint, s.csub, s.csub_after);
            say!(self, "    {} has its own text again", self.def(self.bf[i].card).name);
        }
        self.refresh();
    }
    fn swap_text(&mut self, i: usize, j: usize, by: u32) {
        if i == j || self.bf[i].skin.is_some() || self.bf[j].skin.is_some() { return }
        let (a, b) = (self.bf[i].card, self.bf[j].card);
        say!(self, "    {} and {} exchange their text boxes", self.def(a).name, self.def(b).name);
        for (k, new) in [(i, b), (j, a)] {
            let subs = self.def(self.bf[k].card).subs;
            let base = self.base_pt(k);
            let m = &mut self.bf[k];
            m.skin = Some(Box::new(Skin { card: m.card, orig: m.orig, stays: m.stays, imprint: m.imprint, csub: m.csub, csub_after: m.csub_after, by }));
            (m.orig, m.stays, m.imprint) = (Some(m.real()), true, Some((base, 0)));
            (m.csub, m.csub_after) = (m.csub.or(Some(subs)), m.csub_after.or(Some(subs)));
            m.card = new;
            m.used = 0;
        }
        self.refresh();
    }
    /// It becomes card `new` (face down: name, types, power and toughness; layer 1). A text box it was given stays (layer 3).
    pub(crate) fn turn_into(&mut self, i: usize, new: CardId) {
        let (subs, pt) = { let d = self.def(new); (d.subs, [d.p, d.t]) };
        let m = &mut self.bf[i];
        (m.turned, m.tbase, m.tset, m.sized) = (true, None, [0, 0], None);
        if let Some(s) = &mut m.skin {
            (s.orig, s.card, s.imprint) = (Some(s.orig.unwrap_or(s.card)), new, None);
            (m.imprint, m.csub, m.csub_after) = (Some((pt, 0)), s.csub.or(Some(subs)), s.csub_after.or(Some(subs)));
        } else { (m.orig, m.card, m.imprint) = (Some(m.real()), new, None) }
    }
    /// The end of a turn: a creature type until then.
    pub(crate) fn own_type(m: &mut Perm) {
        if let Some(s) = &mut m.skin { s.csub = s.csub_after }
    }
    /// The card a permanent looks like: with another one's text box, still its own name, colours, mana value and types.
    pub(crate) fn looks(&self, m: &Perm) -> CardId { m.skin.as_ref().map_or(m.card, |s| s.card) }

    /// The creature types beyond those that cards here ask for, unless something has set its type.
    pub(crate) fn kinds_of(&self, m: &Perm) -> &'static [String] {
        if m.lizard || m.skin.as_ref().map_or(m.csub, |s| s.csub).is_some() { &[] } else { &self.def(self.looks(m)).kinds }
    }

    /// q gets permanent i for good.
    fn give(&mut self, i: usize, q: u8) {
        say!(self, "    {} gets {} ({})", self.name(q), self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
        self.claim(i, q, false);
    }
    /// The controllers of two permanents change places.
    fn trade(&mut self, i: usize, j: usize) {
        let (a, b) = (self.bf[i].ctrl, self.bf[j].ctrl);
        if a == b { return }
        self.give(i, b);
        self.give(j, a);
    }
    /// At the beginning of p's upkeep: Plague Reaver comes back under p's control.
    pub(super) fn come_over(&mut self, p: u8) {
        let mut rest = vec![];
        for (card, owner, to) in std::mem::take(&mut self.back_to) {
            if to != p { rest.push((card, owner, to)); continue }
            let gy = &mut self.pl[owner as usize].gy;
            let Some(k) = gy.iter().rposition(|&c| c == card) else { continue };
            gy.remove(k);
            say!(self, "    {} returns under {}'s control", self.def(card).name, self.name(p));
            self.place = Some(Place::Graveyard);
            self.enter(card, owner, p, 0, false, false, None);
        }
        self.back_to = rest;
    }
    /// A main phase of p begins: {C} from Mana Sculpt.
    pub(super) fn sculpted(&mut self, p: u8) {
        let n = std::mem::take(&mut self.pl[p as usize].sculpt);
        if n == 0 { return }
        say!(self, "    {} adds {n} {{C}}", self.name(p));
        self.pl[p as usize].pool[5] += n;
    }
    /// An opponent of the owner cast a spell: a suspended Deep-Sea Kraken loses a time counter.
    pub(super) fn drawn_nearer(&mut self, by: u8) {
        for q in 0..self.pl.len() {
            if q == by as usize { continue }
            for k in 0..self.pl[q].suspended.len() { if self.def(self.pl[q].suspended[k].0).r.hastens { self.pl[q].suspended[k].1 -= 1 } }
        }
    }
    /// The last time counter went outside an upkeep.
    pub(super) fn wake(&mut self) -> bool {
        for q in 0..self.pl.len() as u8 {
            if !self.pl[q as usize].alive { continue }
            let Some(k) = self.pl[q as usize].suspended.iter().position(|s| s.1 <= 0) else { continue };
            let (card, _) = self.pl[q as usize].suspended.remove(k);
            self.cast_free(q, card, q, After::Graveyard, false, self.def(card).types & CREATURE != 0);
            return true;
        }
        false
    }
    /// The permanent that held a card for its controller to cast is gone: the card returns, unless it was cast.
    pub(super) fn hostage_back(&mut self, m: &Perm) {
        let Some((card, owner, by)) = m.hostage else { return };
        let l = &mut self.pl[by as usize].exile;
        let Some(k) = l.iter().position(|e| e.card == card && e.by == m.id) else { return };
        l.remove(k);
        if !self.pl[owner as usize].alive { return }
        say!(self, "    {} returns", self.def(card).name);
        self.enter(card, owner, owner, 0, false, false, None);
    }
    /// The mana spent on the spell on top of the stack (its answer resolves and is off the stack).
    fn answered_mana(&self) -> i32 {
        let Some(s) = self.stack.last() else { return 0 };
        self.spent.iter().rev().find(|x| x.0 == s.card && x.1 == s.ctrl).map_or(0, |x| x.2)
    }

    // ---- effects
    pub(super) fn apply_gifts(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        let about = Some(c.src.card);
        match fx {
            Fx::LoseGame => {
                if self.cant_be_out(me) { say!(self, "    {} can't lose the game", self.name(me)); return }
                say!(self, "    {} loses the game", self.name(me));
                self.pl[me as usize].beaten = true;
            }
            Fx::HalveLife { who } => for q in self.players(who, c) {
                let n = (self.pl[q as usize].life + 1).max(0) / 2;
                self.lose_life(q, n);
                say!(self, "    {} loses {n} life ({})", self.name(q), self.pl[q as usize].life);
            },
            Fx::Donate { f, itself, may, counters, tap, goad, bind } => {
                let ok = |g: &Game, i: usize| if *itself { g.bf[i].id == c.src.id } else { g.fits_at(f, i, me, c.src.id) && g.targetable(i, me) };
                let all: Vec<u32> = (0..self.bf.len()).filter(|&i| ok(self, i)).map(|i| self.bf[i].id).collect();
                let opps: Vec<u8> = if *itself { self.opps(me) } else { self.open_players(me, false) };
                let go = |g: &mut Game, id: u32, q: u8| {
                    let Some(i) = g.idx(id) else { return };
                    let i = if *itself { i } else { match g.targeted(i, me) { Some(i) => i, None => return } };
                    if g.bf[i].ctrl != q { g.give(i, q) } else { g.claim(i, q, false) }
                    if *counters > 0 { g.add_counters(i, *counters) }
                    let m = &mut g.bf[i];
                    m.tapped |= *tap;
                    m.bound |= *bind;
                    let prod = (me, itself.then_some(q));
                    if *goad && !m.prodded.contains(&prod) { m.prodded.push(prod) }
                };
                let few = self.presents(me, &all, &opps);
                let Some((id, q)) = self.ask_gift(me, about, all, &opps, *may, &few, &go) else { return };
                // (somebody else's creature: what its controller can still do with it)
                if self.idx(id).is_some_and(|i| self.bf[i].ctrl != me) && !self.before_theft(id, q, false) { self.pl[me as usize].no_target = true; return }
                go(self, id, q);
            }
            Fx::Trade { f, itself, alike, then, neither, mine: own_f } => {
                // --- names3
                let first = |g: &Game, i: usize| g.fits_at(own_f.as_ref().unwrap_or(f), i, me, c.src.id) && g.targetable(i, me);
                let fits = |g: &Game, i: usize| g.fits_at(f, i, me, c.src.id) && g.targetable(i, me);
                let shares = |g: &Game, a: usize, b: usize| !*alike || g.bf[a].types & g.bf[b].types & PERMANENT != 0;
                let go = |g: &mut Game, (a, b): (u32, u32)| {
                    let Some(i) = g.idx(a) else { return false };
                    if !*itself && g.targeted(i, me).is_none() { return false }
                    let Some(j) = g.idx(b).and_then(|j| g.targeted(j, me)) else { return false };
                    let Some(i) = g.idx(a) else { return false };
                    if g.bf[i].ctrl == g.bf[j].ctrl { return false }
                    g.trade(i, j);
                    true
                };
                let mut firsts: Vec<u32> = if *itself { self.idx(c.src.id).map(|i| self.bf[i].id).into_iter().collect() } else { (0..self.bf.len()).filter(|&i| first(self, i)).map(|i| self.bf[i].id).collect() };
                let second = |g: &Game, a: u32| { let Some(i) = g.idx(a) else { return vec![] }; (0..g.bf.len()).filter(|&j| g.bf[j].ctrl != g.bf[i].ctrl && fits(g, j) && shares(g, i, j)).map(|j| g.bf[j].id).collect::<Vec<_>>() };
                firsts.retain(|&a| !second(self, a).is_empty());
                let few = self.swaps(me, &firsts, |g, a| second(g, a), !neither.is_empty());
                let mine = |g: &Game, (a, b): (u32, u32)| [a, b].iter().any(|&x| g.idx(x).is_some_and(|i| g.bf[i].ctrl == me));
                let after = |g: &mut Game, x: (u32, u32)| {
                    let (own, src) = (mine(g, x), g.idx(x.1).map(|i| g.view(i)));
                    let mut c = Ctx { ctrl: me, src: c.src, it: src.unwrap_or(c.src), that: me, x: 0, n: 0, used: vec![], counting: false };
                    if go(g, x) { g.run(then, &mut c) }
                    if !own { g.run(neither, &mut c) }
                };
                let pick = if *itself {
                    let Some(&a) = firsts.first() else { return };
                    let of = second(self, a);
                    let few: Vec<u32> = few.iter().map(|x| x.1).collect();
                    let hint = |g: &Game| few.get(g.try_each(me, few.len(), |g, k| after(g, (a, few[k])))).and_then(|&id| g.idx(id));
                    self.choose_perm(me, "Exchange it for which #?", about, false, |g| of.iter().filter_map(|&x| g.idx(x)).collect(), hint).map(|i| (a, self.bf[i].id))
                } else { self.ask_pair(me, ["Exchange which #?", "For which #?"], about, &few, firsts, second, after) };
                // (what its controller can still do with it, on hearing that it goes)
                if let Some((a, b)) = pick {
                    for id in [a, b] {
                        let Some(q) = self.idx(id).map(|i| self.bf[i].ctrl).filter(|&q| q != me) else { continue };
                        let take = |g: &mut Game| if let (Some(i), Some(j)) = (g.idx(a), g.idx(b)) { g.trade(i, j) };
                        self.for_good = true;
                        self.respond_sac(q, &[id], &take);
                        self.for_good = false;
                        self.denies(q, id, &take);
                    }
                }
                match pick { Some(x) => after(self, x), None => self.pl[me as usize].no_target = true }
                self.heed(&[]);
            }
            Fx::KeepForEnergy => {
                let Some(i) = self.idx(c.it.id) else { return };
                let (id, mv, card) = (c.it.id, self.def(self.looks(&self.bf[i])).mv, self.bf[i].card);
                let can = self.pl[me as usize].energy >= mv;
                let go = |g: &mut Game, k: usize| if k == 0 && can { g.spend_energy(me, mv) } else if let Some(i) = g.idx(id) {
                    say!(g, "    {} sacrifices {}", g.name(me), g.def(g.bf[i].card).name);
                    g.leave(i, How::Sacrifice);
                };
                let k = if can { self.ask_each(me, &format!("Pay {mv} energy to keep it?"), Some(card), 2, |_, k| Pick::Text(["Pay", "Sacrifice it"][k].into()), go) } else { 1 };
                go(self, k);
            }
            Fx::SwapText { itself } => {
                let by = c.src.id;
                let fits = |g: &Game, i: usize| g.bf[i].types & CREATURE != 0 && (*itself || g.targetable(i, me)) && g.bf[i].skin.is_none();
                let firsts: Vec<u32> = (0..self.bf.len()).filter(|&i| fits(self, i) && (!*itself || self.bf[i].id == by)).map(|i| self.bf[i].id).collect();
                if firsts.len() < if *itself { 1 } else { 2 } { return }
                let second = |g: &Game, a: u32| (0..g.bf.len()).filter(|&j| g.bf[j].id != a && fits(g, j)).map(|j| g.bf[j].id).collect::<Vec<_>>();
                let mut few = self.swaps(me, &firsts, |g, a| second(g, a), true);
                // what is a burden for one's own creature may be none for it with this text: every pair of the best few was listed
                few.truncate(24);
                let go = |g: &mut Game, (a, b): (u32, u32)| {
                    let Some(i) = g.idx(a).and_then(|i| g.targeted(i, me)) else { return };
                    let a = g.bf[i].id;
                    let Some(j) = g.idx(b).and_then(|j| g.targeted(j, me)) else { return };
                    if let (Some(i), true) = (g.idx(a), g.idx(by).is_some()) { g.swap_text(i, j, by) }
                };
                let Some(x) = self.ask_pair(me, ["Exchange the text of which #?", "With the text of which #?"], about, &few, firsts, second, go) else { return };
                go(self, x);
            }
            Fx::Fasten { f } => {
                let src = c.src.id;
                let ok = |g: &Game, i: usize| g.fits_at(f, i, me, src) && g.targetable(i, me);
                let few = self.targets_for_f(me, ok);
                let all = self.or_all(me, few, |i| ok(self, i));
                if all.is_empty() { self.pl[me as usize].no_target = true; return }
                let go = |g: &mut Game, k: usize| if let Some(i) = g.idx(all[k]).and_then(|i| g.targeted(i, me)) {
                    let id = g.bf[i].id;
                    if let Some(s) = g.idx(src) { g.bf[s].attached = id; g.refresh() }
                };
                let k = self.ask_each(me, "Attach it to which #?", about, all.len(), |_, k| Pick::Perm(all[k]), go);
                go(self, k);
                // --- sets (what follows may be about it)
                if let Some(i) = self.idx(all[k]) { c.it = self.view(i) }
                if let Some(i) = self.idx(all[k]) { say!(self, "    {} is attached to {}", self.def(c.src.card).name, self.def(self.bf[i].card).name) }
            }
            Fx::GoHome => {
                for q in 0..self.pl.len() as u8 {
                    let ids: Vec<u32> = self.bf.iter().filter(|m| m.types & CREATURE != 0 && m.ctrl == q && m.owner != q).map(|m| m.id).collect();
                    if q == me || ids.is_empty() { continue }
                    self.respond_sac(q, &ids, &|g: &mut Game| for &id in &ids { if let Some(i) = g.idx(id) { let o = g.bf[i].owner; g.claim(i, o, false) } });
                }
                for i in 0..self.bf.len() { if self.bf[i].types & CREATURE != 0 && self.bf[i].ctrl != self.bf[i].owner { let o = self.bf[i].owner; self.take_control(i, o) } }
            }
            Fx::TakeBack => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].owner == me && g.bf[i].ctrl != me && g.targetable(i, me)).map(|i| g.bf[i].id).collect::<Vec<_>>();
                let ids = of(self);
                if ids.is_empty() { return }
                let go = |g: &mut Game, k: usize| if let Some(i) = ids.get(k).and_then(|&id| g.idx(id)).and_then(|i| g.targeted(i, me)) { g.take_control(i, me) };
                let k = self.ask_each(me, "Gain control of which #?", about, ids.len(), |_, k| Pick::Perm(ids[k]), go);
                if ids.get(k).is_some_and(|&id| !self.before_theft(id, me, false)) { return }
                go(self, k);
            }
            Fx::GiveMany => {
                let opps = self.open_players(me, false);
                if opps.is_empty() { return }
                let go = |g: &mut Game, q: u8, ids: &[u32]| {
                    let mut n = 0;
                    for &id in ids { if let Some(i) = g.idx(id) { if g.bf[i].ctrl == me { g.give(i, q); n += 1 } } }
                    g.draw(me, n);
                };
                let mut own: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.targetable(i, me)).map(|i| (self.perm_value(i) - self.burden(i), self.bf[i].id)).collect();
                own.sort_by(|a, b| a.0.total_cmp(&b.0));
                let few: Vec<(u8, usize)> = std::iter::once((opps[0], 0)).chain(opps.iter().flat_map(|&q| (1..=own.len().min(6)).map(move |k| (q, k)))).collect();
                let first = |k: usize| own.iter().take(k).map(|x| x.1).collect::<Vec<_>>();
                let best = few[self.try_each(me, few.len(), |g, k| go(g, few[k].0, &first(few[k].1)))];
                let q = self.choose_player(me, "Which opponent gains control?", about, &opps, |_| Some(best.0)).unwrap_or(best.0);
                let all: Vec<u32> = own.iter().map(|x| x.1).collect();
                let n = all.len();
                let ids = self.choose_perms(me, "Give which permanents? (a card for each)", about, |_| all, 0, n, |_| first(best.1));
                go(self, q, &ids);
            }
            Fx::Unmask => if let Some(i) = self.idx(c.src.id) {
                let Some(o) = self.bf[i].orig.take() else { return };
                (self.bf[i].card, self.bf[i].turned) = (o, false);
                say!(self, "    {} is turned face up", self.def(o).name);
                self.refresh();
                let i = self.idx(c.src.id).unwrap();
                let mut c = self.ctx(me, self.view(i));
                // --- late
                self.tell_it(Ev::Unmasked, i, me, 0);
                self.run(&self.def(o).r.turned_up, &mut c);
            },
            Fx::LendBearer => {
                let q = c.that;
                let Some(j) = self.idx(c.src.id).map(|i| self.bf[i].attached).and_then(|t| self.idx(t)) else { return };
                if q == me || !self.pl[q as usize].alive { return }
                let card = self.bf[j].card;
                let title = self.titled(me, || format!("Let {} have {} this turn?", self.name(q), self.def(card).name));
                if !self.choose_may(me, &title, about, |g| g.lends(me, j, q)) { return }
                let Some(j) = self.idx(c.src.id).map(|i| self.bf[i].attached).and_then(|t| self.idx(t)) else { return };
                say!(self, "    {} has {} this turn", self.name(q), self.def(card).name);
                self.claim(j, q, true);
                self.bf[j].wake();
            }
            Fx::MovesOn => {
                let opps = self.opps(me);
                let (card, owner) = (c.src.real, self.pl.iter().position(|q| q.gy.last() == Some(&c.src.real)).map_or(me, |q| q as u8));
                if opps.is_empty() || card == NO_CARD { return }
                // (a trial doesn't wait for the upkeep: as if it were there)
                let go = |g: &mut Game, k: usize| if g.depth > 0 {
                    if let Some(n) = g.pl[owner as usize].gy.iter().rposition(|&x| x == card) { g.pl[owner as usize].gy.remove(n); g.enter(card, owner, opps[k], 0, false, false, None); }
                } else { g.back_to.push((card, owner, opps[k])) };
                let k = self.ask_each(me, "Which opponent gets it?", about, opps.len(), |_, k| Pick::Player(opps[k]), go);
                say!(self, "    {} will return under {}'s control", self.def(card).name, self.name(opps[k]));
                go(self, k);
            }
            Fx::CumulativeSacrifice => {
                let Some(i) = self.idx(c.src.id) else { return };
                let id = c.src.id;
                self.bf[i].age += 1;
                let n = self.bf[i].age as usize;
                let mut own: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&k| self.bf[k].ctrl == me && self.bf[k].id != id && self.bf[k].types & CREATURE != 0 && self.sacrificable(k)).map(|k| (self.perm_value(k) - self.burden(k), self.bf[k].id)).collect();
                own.sort_by(|a, b| a.0.total_cmp(&b.0));
                let own: Vec<u32> = own.into_iter().map(|x| x.1).collect();
                let go = |g: &mut Game, k: usize| if k == 1 && own.len() >= n {
                    let v = g.choose_perms(me, "Sacrifice which creatures?", Some(c.src.card), |_| own.clone(), n, n, |_| own[..n].to_vec());
                    for x in v { if let Some(k) = g.idx(x) { say!(g, "    {} sacrifices {}", g.name(me), g.def(g.bf[k].card).name); g.leave(k, How::Sacrifice) } }
                } else if let Some(i) = g.idx(id) {
                    if !g.sacrificable(i) { say!(g, "    {} can't be sacrificed", g.def(g.bf[i].card).name); return }
                    say!(g, "    {} sacrifices {}", g.name(me), g.def(g.bf[i].card).name);
                    g.leave(i, How::Sacrifice);
                };
                let k = if own.len() < n { 0 } else { self.ask_each(me, &format!("Cumulative upkeep: sacrifice {n}?"), about, 2, |_, k| Pick::Text(["Let it go", "Sacrifice creatures"][k].into()), go) };
                go(self, k);
            }
            Fx::Discord => {
                let Some(i) = self.idx(c.src.id) else { return };
                let pair = self.bf[i].pair;
                if pair >> c.that & 1 == 0 { return }
                for q in 0..self.pl.len() as u8 {
                    if q == c.that || pair >> q & 1 == 0 || !self.pl[q as usize].alive { continue }
                    self.lose_life(q, c.n);
                    say!(self, "    {} loses {} life ({})", self.name(q), c.n, self.pl[q as usize].life);
                }
            }
            Fx::Rearrange { n } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                seen.sort_by(|&a, &b| self.want(me, b).total_cmp(&self.want(me, a)));
                self.order_top(me, about, &mut seen);
                let some = !seen.is_empty();
                self.pl[me as usize].library.extend(seen.into_iter().rev());
                self.pl[me as usize].known_top |= some;
            }
            Fx::RaiseTapped { f } => {
                let from = self.next_id;
                let raise: &'static Fx = self.raiser(f, c);
                let _ = raise;
                for m in self.bf.iter_mut().filter(|m| m.id >= from && m.ctrl == me && (m.types & CREATURE != 0 || m.id == from)) { m.tapped = true }
            }
            Fx::SuspendTarget { n } => {
                let all = self.or_all(me, self.targets_for(me), |i| self.bf[i].types & CREATURE != 0 && self.targetable(i, me));
                let go = |g: &mut Game, k: usize| if let Some(i) = all.get(k).and_then(|&id| g.idx(id)).and_then(|i| g.targeted(i, me)) {
                    let (card, owner) = (g.bf[i].real(), g.bf[i].owner);
                    let lost = g.def(card).token || g.bf[i].copy || g.bf[i].myriad;
                    // a commander may go to the command zone instead: not if it comes back for free
                    let com = g.is_commander(&g.bf[i]) && g.def(card).mv + if g.deck(owner).partner == Some(card) { g.pl[owner as usize].partner_tax } else { g.pl[owner as usize].tax } <= 3;
                    let com = g.is_commander(&g.bf[i]) && g.choose_may(owner, "Put your commander into the command zone?", Some(card), |_| com);
                    let Some(i) = g.idx(all[k]) else { return };
                    say!(g, "    Exile {} ({}){}", g.def(card).name, g.name(owner), if lost || com { "" } else { ", suspended" });
                    let boss = g.is_commander(&g.bf[i]);
                    g.leave(i, How::Exile);
                    if lost || com { return }
                    if boss { g.call_out(owner, card); } else if let Some(k) = g.pl[owner as usize].gone.iter().rposition(|&x| x == card) { g.pl[owner as usize].gone.remove(k); }
                    g.pl[owner as usize].suspended.push((card, *n));
                };
                if all.is_empty() { self.pl[me as usize].no_target = true; return }
                let k = self.ask_each(me, "Suspend which #?", about, all.len(), |_, k| Pick::Perm(all[k]), go);
                go(self, k);
            }
            Fx::SlipOut => {
                let slip = |g: &mut Game, id: u32| {
                    let Some(i) = g.idx(id) else { return };
                    g.add_counters(i, 1);
                    // (hexproof stood for being gone)
                    g.bf[i].tkw &= !HEXPROOF;
                    let v = g.view(i);
                    g.run(&[Fx::PhaseOut { to: Sel::It }], &mut Ctx { ctrl: me, src: c.src, it: v, that: me, x: 0, n: 0, used: vec![], counting: false });
                };
                // in answer to a spell: that creature
                if c.it.id != 0 && self.idx(c.it.id).is_some() { return slip(self, c.it.id) }
                let all = self.or_all(me, self.targets_for(me), |i| self.bf[i].types & CREATURE != 0 && self.targetable(i, me));
                if all.is_empty() { self.pl[me as usize].no_target = true; return }
                let go = |g: &mut Game, k: usize| if let Some(i) = g.idx(all[k]).and_then(|i| g.targeted(i, me)) { let id = g.bf[i].id; slip(g, id) };
                let k = self.ask_each(me, "Which # phases out?", about, all.len(), |_, k| Pick::Perm(all[k]), go);
                go(self, k);
            }
            Fx::TaintedStrike => {
                // the pilot only kills with it: attackers that get through, with enough power for the tenth poison counter
                let kills = |g: &Game, i: usize| { let m = &g.bf[i]; m.attacking.is_some_and(|q| q != me && (!m.blocked || m.kw & TRAMPLE != 0) && (m.p + 1) * if m.kw & DOUBLE != 0 { 2 } else { 1 } >= 10 - g.pl[q as usize].poison) };
                let mut few: Vec<(i32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].types & CREATURE != 0 && self.targetable(i, me) && kills(self, i))
                    .map(|i| { let m = &self.bf[i]; (-m.p - if m.blocked && m.kw & TRAMPLE == 0 { 0 } else { 50 }, m.id) }).collect();
                few.sort();
                few.truncate(4);
                let mut few: Vec<u32> = few.into_iter().map(|x| x.1).collect();
                if few.is_empty() && self.depth > 0 { self.pl[me as usize].no_target = true; return }
                if few.is_empty() { few.extend(self.creatures_of(me).last()) }
                let all = self.or_all(me, few, |i| self.bf[i].types & CREATURE != 0 && self.targetable(i, me));
                if all.is_empty() { self.pl[me as usize].no_target = true; return }
                let go = |g: &mut Game, k: usize| if let Some(i) = g.idx(all[k]).and_then(|i| g.targeted(i, me)) { g.bf[i].tp += 1; g.bf[i].tkw |= INFECT; g.refresh() };
                let n = all.len();
                let k = self.ask_by(me, "Which # gets +1/+0 and infect?", about, n, |_, k| Pick::Perm(all[k]), |g| g.try_fight(me, n.min(4), go));
                go(self, k);
                if let Some(i) = self.idx(all[k]) { say!(self, "    {} has infect ({}/{})", self.def(self.bf[i].card).name, self.bf[i].p, self.bf[i].t) }
            }
            Fx::Hostage { f } => {
                let ok = |g: &Game, i: usize| g.fits_at(f, i, me, c.src.id) && g.bf[i].id != c.src.id && g.targetable(i, me);
                let mut few = self.targets_for_f(me, |g, i| ok(g, i));
                few.truncate(5);
                let all = self.or_all(me, few, |i| ok(self, i));
                if all.is_empty() { return }
                let src = c.src.id;
                let go = |g: &mut Game, k: usize| if let Some(i) = g.idx(all[k]) {
                    let owner = g.bf[i].ctrl;
                    if owner != me && g.depth == 0 { g.respond_sac(owner, &[all[k]], &|g| if let Some(i) = g.idx(all[k]) { g.go(i, How::Exile) }) }
                    let Some(i) = g.idx(all[k]).and_then(|i| g.targeted(i, me)) else { return };
                    let (card, owner) = (g.bf[i].real(), g.bf[i].owner);
                    // the source left already: nothing is exiled
                    let Some(s) = g.idx(src) else { return };
                    let gone = g.uproots(&g.bf[i], card) || g.def(card).token || g.bf[i].copy || g.bf[i].myriad || g.is_commander(&g.bf[i]);
                    say!(g, "    Exile {} ({})", g.def(card).name, g.name(owner));
                    if gone { return g.leave(i, How::Exile) }
                    g.bf[s].hostage = Some((card, owner, me));
                    g.leave(i, How::ExileUntil);
                    g.pl[me as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner, any: true, by: src });
                };
                let k = self.ask_each(me, "Exile which #?", about, all.len(), |_, k| Pick::Perm(all[k]), go);
                go(self, k);
            }
            Fx::Duplicate { f, kw } => {
                let all = self.or_all(me, self.models(me, f), |i| self.fits_at(f, i, me, c.src.id) && self.targetable(i, me));
                if all.is_empty() { self.pl[me as usize].no_target = true; return }
                let go = |g: &mut Game, k: usize| {
                    let from = g.next_id;
                    g.copy_token(all[k], me, 1, false, None, None);
                    for m in g.bf.iter_mut().filter(|m| m.id >= from && m.copy) { (m.ckw, m.common) = (m.ckw | kw.0, true) }
                    g.refresh();
                };
                let k = self.ask_each(me, "Copy which #?", about, all.len(), |_, k| Pick::Perm(all[k]), go);
                go(self, k);
            }
            Fx::Sculpt => {
                let n = self.answered_mana();
                if n > 0 { self.pl[me as usize].sculpt += n; say!(self, "    {} will have {n} {{C}}", self.name(me)) }
            }
            _ => unreachable!(),
        }
    }
    /// Raise with another ending: the choice is that of `Fx::Raise`.
    fn raiser(&mut self, f: &'static Filter, c: &mut Ctx) -> &'static Fx {
        // (one for each filter in the data, made once)
        static MADE: std::sync::Mutex<Vec<(usize, &'static Fx)>> = std::sync::Mutex::new(vec![]);
        let key = f as *const Filter as usize;
        let mut l = MADE.lock().unwrap();
        let fx = match l.iter().find(|x| x.0 == key) { Some(x) => x.1, None => { let x: &'static Fx = Box::leak(Box::new(Fx::Raise { f: f.clone(), to: To::Battlefield })); l.push((key, x)); x } };
        drop(l);
        self.apply(fx, c);
        fx
    }
    /// The creature and who gets it. For a person two questions.
    #[allow(clippy::too_many_arguments)]
    fn ask_gift(&mut self, me: u8, about: Option<CardId>, all: Vec<u32>, opps: &[u8], may: bool, few: &[(u32, u8)], go: &dyn Fn(&mut Game, u32, u8)) -> Option<(u32, u8)> {
        if all.is_empty() || opps.is_empty() { return None }
        let best = |g: &Game, with: Option<u32>| {
            let few: Vec<(u32, u8)> = few.iter().copied().filter(|x| with.is_none_or(|a| a == x.0)).collect();
            let none = may && with.is_none();
            let k = g.try_each(me, few.len() + none as usize, |g, k| if let Some(&(id, q)) = few.get(k) { go(g, id, q) });
            few.get(k).copied()
        };
        if self.over || !self.is_human(me) { return best(self, None) }
        let hint = |g: &Game| best(g, None).and_then(|x| g.idx(x.0));
        let i = self.choose_perm(me, "Give away which #?", about, may, |g| all.iter().filter_map(|&x| g.idx(x)).collect(), hint)?;
        let id = self.bf[i].id;
        let q = self.choose_player(me, "Which opponent gets it?", about, opps, |g| best(g, Some(id)).map(|x| x.1).or(opps.first().copied()))?;
        Some((id, q))
    }

    // ---- the pilot
    /// Creatures worth pointing something at: the best few that work for somebody else, whoever controls them now, and what is most of a burden to oneself.
    fn targets_for(&self, me: u8) -> Vec<u32> { self.targets_for_f(me, |g, i| g.bf[i].types & CREATURE != 0 && g.targetable(i, me)) }
    fn targets_for_f(&self, me: u8, ok: impl Fn(&Game, usize) -> bool) -> Vec<u32> {
        let w = self.weights(me);
        let mut v: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| ok(self, i)).map(|i| {
            let v = self.perm_value(i);
            (if self.side(i) == me { self.burden(i) - v } else { v * (0.3 + w[self.side(i) as usize]) }, self.bf[i].id)
        }).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mine = |id: u32| self.idx(id).is_some_and(|i| self.side(i) == me);
        let own: Option<u32> = v.iter().map(|x| x.1).find(|&x| mine(x));
        let mut v: Vec<u32> = v.into_iter().map(|x| x.1).filter(|&x| !mine(x)).take(5).collect();
        v.extend(own);
        v
    }
    /// The gifts worth trying: what is most of a burden for its value, for every opponent. (An opponent's creature can be a gift too.)
    fn presents(&self, me: u8, all: &[u32], opps: &[u8]) -> Vec<(u32, u8)> {
        let mut v: Vec<(f32, u32)> = all.iter().filter_map(|&id| self.idx(id).map(|i| {
            let v = self.perm_value(i);
            (if self.bf[i].ctrl == me { self.burden(i).max(self.burden_to(i, opps.first().copied().unwrap_or(me))) - 0.6 * v } else { 0.5 * v - 4.0 }, id)
        })).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.truncate(if self.depth > 0 { 2 } else { 4 });
        // (Abyssal Persecutor goes to somebody without life, who is out then; in any other hands it saves them)
        let lost = |q: u8| self.pl[q as usize].life <= 0 && !self.has(q, |r| r.cant_lose);
        let saves = |i: usize, q: u8| !self.bf[i].blank && self.def(self.bf[i].card).r.mercy && !lost(q) && opps.iter().any(|&o| lost(o));
        v.iter().flat_map(|x| opps.iter().map(|&q| (x.1, q))).filter(|x| self.idx(x.0).is_some_and(|i| self.bf[i].ctrl != x.1 && !saves(i, x.1))).collect()
    }
    /// The exchanges worth trying: little or a burden for much. `others`: two opponents' creatures as well.
    fn swaps(&self, me: u8, firsts: &[u32], second: impl Fn(&Game, u32) -> Vec<u32>, others: bool) -> Vec<(u32, u32)> {
        let v = |id: u32| self.idx(id).map_or(0.0, |i| self.perm_value(i) - self.burden(i));
        let mine = |id: u32| self.idx(id).is_some_and(|i| self.bf[i].ctrl == me);
        let mut own: Vec<u32> = firsts.iter().copied().filter(|&x| mine(x)).collect();
        own.sort_by(|&a, &b| v(a).total_cmp(&v(b)));
        // (what is worst for its controller, and the biggest)
        let last = own.last().copied();
        own.truncate(4);
        own.extend(last.filter(|x| !own.contains(x)));
        let best = |a: u32, n: usize| { let mut s: Vec<u32> = second(self, a).into_iter().filter(|&x| !mine(x)).collect(); s.sort_by(|&a, &b| v(b).total_cmp(&v(a))); s.truncate(n); s };
        let mut out: Vec<(u32, u32)> = own.iter().flat_map(|&a| best(a, 4).into_iter().map(move |b| (a, b))).collect();
        if others {
            let mut o: Vec<u32> = firsts.iter().copied().filter(|&x| !mine(x)).collect();
            o.sort_by(|&a, &b| v(b).total_cmp(&v(a)));
            let ends: Vec<u32> = o.iter().copied().take(1).chain(o.last().copied()).collect();
            for a in ends { let mut s = best(a, usize::MAX); s.reverse(); out.extend(s.into_iter().take(2).map(|b| (a, b))) }
        }
        out
    }
    /// What copying gives most.
    fn models(&self, me: u8, f: &Filter) -> Vec<u32> {
        let mut v: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.fits_at(f, i, me, 0) && self.targetable(i, me)).map(|i| (self.perm_value(i), self.bf[i].id)).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v.truncate(4);
        v.into_iter().map(|x| x.1).collect()
    }
    /// Assault Suit: is it good to let q have creature j this turn?
    fn lends(&self, me: u8, j: usize, q: u8) -> bool {
        // what happens at the end of q's turn (Plague Reaver, Vislor Turlough)
        let hurts = self.def(self.bf[j].card).r.trig.iter().any(|t| t.on == Ev::End && !self.bf[j].blank);
        if hurts { return self.burden_to(j, q) > 0.5 }
        // q attacks somebody else with it, while it isn't there to block for its owner
        self.opps(me).len() >= 2 && self.bf[j].p >= 3 && self.pl[me as usize].life > 15
    }
    /// How bad it is to control creature i, in points of `own` (about a mana's worth of board each).
    pub(crate) fn burden(&self, i: usize) -> f32 { self.burden_to(i, self.side(i)) }
    pub(crate) fn burden_to(&self, i: usize, p: u8) -> f32 {
        if !self.any.gifts || self.bf[i].blank || self.bf[i].until.is_some() { return 0.0 }
        let m = &self.bf[i];
        let r = &self.def(m.card).r;
        let mut v = r.harm.as_ref().map_or(0.0, |k| { let v = self.view(i); self.num(k, &self.ctx(p, View { ctrl: p, ..v })) as f32 });
        let q = &self.pl[p as usize];
        // it alone keeps opponents in the game: whoever has 0 life left is out as soon as it is given to them. Whoever holds it can't win while it is there.
        if r.mercy {
            let out = self.opps(p).into_iter().filter(|&o| self.pl[o as usize].life <= 0 && !self.has(o, |r| r.cant_lose)).count();
            if out > 0 { v += if out == self.opps(p).len() { 60.0 } else { 25.0 * out as f32 } }
        }
        // the life its trigger costs in p's end step: deadly with a full hand
        for t in r.trig.iter().filter(|t| t.on == Ev::End) {
            let Some(Fx::LoseLife { n, .. }) = t.fx.iter().find(|f| matches!(f, Fx::LoseLife { who: Sel::You, .. })) else { continue };
            let drawn = t.fx.iter().filter(|f| matches!(f, Fx::Draw { .. })).count() as i32;
            let view = self.view(i);
            let n = self.num(n, &self.ctx(p, View { ctrl: p, ..view })) + drawn;
            v += if n >= q.life { 45.0 } else { (life_value(q.life) - life_value(q.life - n) - 0.5 * n as f32).max(0.0) };
        }
        for t in &r.trig {
            match (t.on, t.fx.first()) {
                // sacrifices all the others
                (Ev::End | Ev::Upkeep, Some(Fx::Remove { how: How::Sacrifice, to: Sel::Each(_) })) =>
                    v += (0..self.bf.len()).filter(|&k| k != i && self.bf[k].ctrl == p && self.bf[k].types & CREATURE != 0 && self.sacrificable(k)).map(|k| self.creature_worth(k)).sum::<f32>(),
                (_, Some(Fx::Charge { .. })) if t.fx.iter().any(|f| matches!(f, Fx::If { then, .. } if matches!(then.first(), Some(Fx::LoseGame)))) => if !self.unlosing(p) {
                    v += match m.charge { ..=1 => 45.0, _ if self.hands_out(p) => 18.0 / m.charge as f32 - 2.0, 2 => 20.0, 3 => 10.0, _ => 6.0 };
                },
                (Ev::AttackSelf, Some(Fx::HalveLife { .. })) => v += 0.35 * 3.0 * (q.life.max(0) as f32).sqrt(),
                _ => {}
            }
        }
        v
    }
    /// p's permanent that alone keeps opponents without life in the game (Abyssal Persecutor).
    pub(crate) fn last_mercy(&self, p: u8) -> Option<usize> {
        if !self.any.gifts { return None }
        let mut all = (0..self.bf.len()).filter(|&i| !self.bf[i].blank && self.def(self.bf[i].card).r.mercy);
        let (Some(i), None) = (all.next(), all.next()) else { return None };
        (self.bf[i].ctrl == p && self.opps(p).into_iter().any(|o| self.pl[o as usize].life <= 0 && !self.has(o, |r| r.cant_lose))).then_some(i)
    }
    /// Should p's removal take its own Persecutor i rather than permanent j? Yes if that wins the game; else not if it would then die to what
    /// it could have removed, and only if the position is no worse.
    pub(crate) fn mercy_first(&self, p: u8, i: usize, j: usize, how: How) -> bool {
        if self.opps(p).into_iter().all(|o| self.pl[o as usize].life <= 0 && !self.has(o, |r| r.cant_lose)) { return true }
        let w = self.weights(p);
        let after = |k: usize| { let mut g = self.probe(); g.leave(k, how); g.settle(); (g.over || g.danger(p) < 8.0, g.score(p, &w)) };
        let (own, other) = (after(i), after(j));
        if own.0 != other.0 { own.0 } else { own.1 >= other.1 }
    }
    /// Whoever controls it, permanent i works for somebody else than p (borrowed for the turn, or on its way round the table), or p would rather be rid of it:
    /// what a pilot aims removal at. (Its own that goes round the table is nobody else's work.)
    pub(crate) fn unwanted(&self, i: usize, p: u8) -> bool {
        self.side(i) != p || self.bf[i].ctrl == p && self.any.gifts && (self.keeps_worth(i) < BURDEN || self.last_mercy(p) == Some(i))
    }
    /// What permanent i is worth to who has it, below zero if its burden is greater.
    pub(super) fn keeps_worth(&self, i: usize) -> f32 { self.perm_value(i) + if self.bf[i].types & CREATURE != 0 { self.below(i) } else { 0.0 } }
    /// What p gains if permanent i goes: what its side loses (and p, whom it threatens); of its own, what is the burden.
    pub(crate) fn riddance(&self, i: usize, p: u8, w: &[f32; 4]) -> f32 {
        let q = self.side(i);
        if q == p { -self.keeps_worth(i) } else { (w[q as usize] + 0.15) * self.perm_value(i) }
    }
    /// There are targets, but only p's own, at which its pilot doesn't aim.
    pub(crate) fn spares_own(&self, to: &Sel, c: &Ctx) -> bool {
        let Sel::Target(f) = to else { return false };
        !self.is_human(c.ctrl) && f.wide() && (0..self.bf.len()).any(|i| self.bf[i].ctrl == c.ctrl && self.targetable(i, c.ctrl) && self.fits_at(f, i, c.ctrl, c.src.id))
    }
    /// Removal turned on the player's own permanent i, where the card allows it.
    pub(crate) fn takes_own(&self, f: &Filter, i: usize, how: How, c: &Ctx) -> bool {
        self.targetable(i, c.ctrl) && !c.used.contains(&self.bf[i].id) && self.bf[i].tprot & c.src.colors == 0
            && !(how == How::Destroy && self.bf[i].kw & INDESTRUCTIBLE != 0) && self.fits_at(f, i, c.ctrl, c.src.id)
    }
    /// The creature's value with its burden, below zero if that is greater (`creature_value` stops at 0.1).
    pub(crate) fn weighed(&self, i: usize, v: f32) -> f32 {
        let m = &self.bf[i];
        let p = self.side(i);
        let mut v = v - self.burden(i);
        // somebody else's present: it fights for them, and doesn't stay to block
        if m.prodded.iter().any(|x| x.0 != p && x.1.is_none_or(|q| q == m.ctrl)) { v -= m.p.max(0) as f32 * if m.kw & FLYING == 0 { 0.8 } else { 0.45 } }
        // a gift that has to attack somebody else is half a creature for who holds it (as nothing: 1.3 points worse; always giving: 1.3-1.6 worse)
        if v > 0.0 && m.owner != m.ctrl && m.prodded.iter().any(|x| x.0 == m.owner && x.1.is_none()) { v *= 0.5 }
        // its owner can pass it on (too late for a trigger of the same end step)
        let ends = || self.def(m.card).r.trig.iter().any(|t| t.on == Ev::End && matches!(t.fx.first(), Some(Fx::Remove { .. })));
        if v < 0.0 && m.owner == p && m.ctrl == p && self.hands_out(p) && !ends() && self.targetable(i, p) { v *= 0.4 }
        v
    }
    /// p's commander gives a creature away every turn.
    fn hands_out(&self, p: u8) -> bool {
        self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::End && matches!(t.fx.first(), Some(Fx::Donate { .. }))))
    }
    /// What p has of the creatures given away, and of cards on their way.
    pub(crate) fn gifts_value(&self, p: u8) -> f32 {
        let mut v = 0.5 * self.pl[p as usize].sculpt.min(8) as f32;
        // a creature exiled for two turns is hardly gone
        for &(c, n) in self.pl[p as usize].suspended.iter().filter(|s| s.1 <= 2) {
            let d = self.def(c);
            if d.types & CREATURE != 0 { v += (0.75 * (1.1 * d.p.max(0) as f32 + 0.4 * d.t.max(0) as f32 + 0.8 + d.engine) - (2.0 + 0.3 * d.mv as f32 - 0.3 * n as f32)).max(0.0) }
        }
        let draws = self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.trig.iter().any(|t| matches!(t.cond, Some(Cond::ItIsYours))));
        let two = self.opps(p).len() > 1;
        let mut spare = false;
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            if m.types & CREATURE == 0 { continue }
            let side = self.side(i);
            if m.owner == p && side != p {
                let goaded = m.prodded.iter().any(|x| x.0 == p && x.1.is_none_or(|q| q == m.ctrl));
                if draws && m.kw & CANT_ATTACK == 0 { v += if goaded { 1.3 } else { 0.7 } * self.left().min(3.2) }
                if goaded && two { v += 0.75 * m.p.max(0) as f32 * if m.kw & (FLYING | UNBLOCKABLE | FEAR | TRAMPLE | SHADOW) != 0 { 1.3 } else { 1.0 } }
            } else if side == p && m.ctrl == p && self.def(m.card).r.harm.is_some() && !m.blank { spare = true }
            // Assault Suit on what does harm at the end of its controller's turn: for each opponent once a round
            if m.ctrl == p && m.p > 0 && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::End && matches!(t.fx.first(), Some(Fx::Remove { .. }))) && !m.blank
                && self.bf.iter().any(|a| a.attached == m.id && a.ctrl == p && !a.blank && self.def(a.card).r.suit) {
                v += 3.0 + 0.5 * self.opps(p).into_iter().map(|q| self.burden_to(i, q)).sum::<f32>();
            }
            // the negative part that `creature_value` hides
            if side == p { v += self.below(i) }
        }
        if spare && self.hands_out(p) { v += 2.0 }
        v
    }
}
