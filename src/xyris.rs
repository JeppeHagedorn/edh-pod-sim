//! Cards for everybody: wheels, draw steps with more in them, whoever profits from what the others draw; instants for one creature, copied
//! for every other one; split cards. A child module of game.rs.
use super::*;
use crate::human::{no_yes, yes_no};
use crate::say;

/// A target that is tried out: so many of the likeliest.
const TRIED: usize = 3;
/// In `Game::draws`: this player may draw up to two cards (Arcane Denial).
pub(super) const UP_TO_TWO: u8 = 0x80;

impl Game {
    // ---- drawing
    /// The card was drawn as the first one this turn: it may be cast for its miracle cost. (`c`: from the top of p's library, now in hand.)
    pub(super) fn wonder(&mut self, p: u8, c: CardId) {
        // --- sephiroth (there it is something else)
        if self.def(c).r.hoards { return }
        let Some(k) = self.def(c).r.trig.iter().position(|t| t.on == Ev::Miracle) else { return /* --- named6 */ self.lent_wonder(p, c) };
        let v = self.card_view(c, p);
        self.queue.push(Pending { src: v, ctrl: p, idx: k as u8, it: v, that: p, n: 0, x: 0 });
    }
    /// The hand goes to the graveyard. How many cards it were.
    pub(super) fn discard_hand(&mut self, p: u8) -> i32 {
        let n = self.pl[p as usize].hand.len();
        if n > 0 { say!(self, "    {} discards {n}", self.name(p)) }
        self.discard_these(p, (0..n).collect())
    }
    /// These cards are shuffled into p's library.
    fn shuffle_in(&mut self, p: u8, mut cards: Vec<CardId>) {
        self.pl[p as usize].library.append(&mut cards);
        self.shuffle_library(p);
    }
    /// Arcane Denial, in the upkeep after: none, one or two cards.
    pub(super) fn draw_two(&mut self, p: u8) {
        if !self.pl[p as usize].alive { return }
        let n = self.choose_number(p, "Draw how many cards?", None, &[0, 1, 2], |g| 2 - g.try_each(p, 3, |g, k| { g.draw(p, 2 - k as i32); g.settle() }));
        if n > 0 { say!(self, "    {} draws {n} (Arcane Denial)", self.name(p)); self.draw(p, n as i32) }
    }
    /// The players from the active one on, in turn order.
    fn in_order(&self) -> Vec<u8> {
        let mut v = self.opps(self.active);
        if self.pl[self.active as usize].alive { v.insert(0, self.active) }
        v
    }

    /// "You may cast it": a suspended wheel stays in exile if it would do more harm than good (it can empty the libraries).
    pub(super) fn wheel_wanted(&mut self, p: u8, card: CardId) -> bool {
        if !matches!(self.def(card).r.spell.first(), Some(Fx::WheelAll { .. })) || self.only_sorcery_timing(p) { return true }
        let title = self.titled(p, || format!("Cast {}?", self.def(card).name));
        self.ask_each(p, &title, Some(card), 2, |_, k| yes_no(k), |g, k| if k == 0 { g.cast_free(p, card, p, After::Graveyard, false, false); g.settle() }) == 0
    }

    // ---- one creature, or all of them
    /// Zada, or whatever else p has that copies a spell with one target for the rest.
    pub(super) fn is_solo(&self, i: usize, p: u8) -> bool {
        self.any.solo && self.bf[i].ctrl == p && !self.bf[i].blank && self.def(self.bf[i].card).r.copies_solo
    }
    /// The effects of this spell in this mode, if the one creature that they are for is all that it targets. (Both halves of a fused card can
    /// be for the same one: then these are the effects of the first.)
    pub(super) fn one_target(&self, card: CardId, x: i32) -> Option<(&'static Filter, &'static [Fx])> {
        let r = &self.def(card).r;
        let mut found = None;
        let modes = r.spree.iter().enumerate().filter(|(k, _)| x >> k & 1 == 1).map(|(_, m)| &m.fx);
        if self.aims_more(card, x) { return None }
        for fx in r.spell.iter().chain(modes.flatten()).chain(r.or_modes.get((x - 1).max(0) as usize).filter(|_| x > 0).into_iter().flatten()).chain(r.pick_one.get((x - 1).max(0) as usize).into_iter().flatten()) {
            match fx {
                Fx::AimTrick { f, fx, .. } => match found {
                    None => found = Some((f, &fx[..])),
                    Some((g, _)) if format!("{f:?}") == format!("{g:?}") => {}
                    _ => return None,
                },
                Fx::Pump { to: Sel::Target(_), .. } | Fx::Counters { to: Sel::Target(_), .. } | Fx::Remove { to: Sel::Target(_), .. } | Fx::Damage { to: Sel::Target(_) | Sel::AnyTarget, .. } | Fx::Fight { .. } | Fx::Aim { .. } => return None,
                _ => {}
            }
        }
        found
    }
    /// With Zada the target is chosen as the spell is cast: her trigger looks at it.
    pub(super) fn solo_aim(&mut self, p: u8, card: CardId, x: i32) -> Option<u32> {
        if !(0..self.bf.len()).any(|i| self.is_solo(i, p)) { return None }
        let (f, fx) = self.one_target(card, x)?;
        let v = self.card_view(card, p);
        let mut c = self.ctx(p, v);
        c.x = x;
        let i = self.pick_trick(f, fx, &c)?;
        // two halves: both for her, or each for its own
        let both = self.def(card).r.split && x.count_ones() > 1;
        if both && (!self.is_solo(i, p) || self.is_human(p) && !self.choose_may(p, &format!("Aim both halves at {}?", self.def(self.bf[i].card).name), Some(card), |_| true)) { return None }
        Some(self.bf[i].id)
    }
    /// "Copy that spell for each other creature you control that the spell could target": the copies resolve first.
    pub(super) fn solo_copies(&mut self, p: u8, card: CardId, x: i32) {
        let Some(t) = self.stack.last().and_then(|s| s.target) else { return };
        if self.over || !self.idx(t).is_some_and(|i| self.is_solo(i, p)) { return }
        let Some((f, _)) = self.one_target(card, x) else { return };
        let ids: Vec<u32> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.bf[i].id != t && self.bf[i].types & CREATURE != 0 && self.targetable(i, p) && self.fits_at(f, i, p, 0)).map(|i| self.bf[i].id).collect();
        if ids.is_empty() { return }
        say!(self, "    {} triggers", self.def(self.bf[self.idx(t).unwrap()].card).name);
        for id in ids {
            if self.over { break }
            self.force = Some(id);
            self.aims_anew();
            self.copy_spell(p, card, x);
        }
        self.force = None;
        self.settle();
    }
    /// The same for an instant that was cast to save her.
    pub(super) fn solo_protect(&mut self, p: u8, card: CardId, id: u32) {
        let r = &self.def(card).r;
        if r.protect_all || r.protect_perms || !self.idx(id).is_some_and(|i| self.is_solo(i, p)) { return }
        let ids: Vec<u32> = self.bf.iter().filter(|m| m.ctrl == p && m.id != id && m.types & CREATURE != 0).map(|m| m.id).collect();
        if !ids.is_empty() { say!(self, "    copied for {} more", ids.len()) }
        for id in ids { self.protect_one(p, card, id) }
    }
    /// What a protective instant does to the permanent it saves, besides the keywords.
    pub(super) fn protect_one(&mut self, p: u8, card: CardId, id: u32) {
        let r = &self.def(card).r;
        let Some(i) = self.idx(id) else { return };
        self.bf[i].lend(r.protect.0, false);
        if r.protect_counters > 0 { self.add_counters(i, r.protect_counters) }
        if !r.protect_do.is_empty() { self.protect_extra(p, card, id) }
    }
    pub(super) fn protect_extra(&mut self, p: u8, card: CardId, id: u32) {
        let Some(i) = self.idx(id) else { return };
        let mut c = self.ctx(p, self.card_view(card, p));
        c.it = self.view(i);
        self.run(&self.def(card).r.protect_do, &mut c);
    }

    /// Who blocks whom right now (after blocks).
    fn blocks_now(&self) -> Option<Vec<(u32, u8, Vec<u32>)>> {
        if self.before_blocks || self.fights.is_empty() && !self.bf.iter().any(|m| m.attacking.is_some()) { return None }
        Some(self.bf.iter().filter_map(|m| Some((m.id, m.attacking?, self.fights.iter().find(|f| f.0 == m.id).map_or(vec![], |f| f.1.clone())))).collect())
    }
    /// The creatures that such a spell is likely for, the likeliest first.
    fn trick_targets(&self, f: &Filter, fx: &[Fx], c: &Ctx) -> Vec<usize> {
        let me = c.ctrl;
        let lure = fx.iter().any(|x| matches!(x, Fx::Pump { kw, .. } if kw.0 & LURE != 0));
        let fight = self.bf.iter().any(|m| m.attacking.is_some());
        let mine: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.bf[i].types & CREATURE != 0 && self.targetable(i, me) && self.fits_at(f, i, me, c.src.id)).collect();
        let fights = |m: &Perm| m.attacking.is_some() || self.fights.iter().any(|x| x.1.contains(&m.id)) || !fight && self.attack_ahead() && self.can_attack(m);
        let others = mine.iter().filter(|&&i| fights(&self.bf[i])).count();
        let mut v: Vec<((i32, f32), usize)> = mine.into_iter().map(|i| {
            let m = &self.bf[i];
            let draws = self.draws_by_hitting(m) && !m.blank;
            let rank = if lure {
                // everything that can block goes to the least of the attackers
                if !fights(m) { 9 } else if m.kw & (FLYING | UNBLOCKABLE) != 0 { 5 } else { 0 }
            } else if self.is_solo(i, me) && others > fights(m) as usize { 0 } else if !fights(m) { 9 } else if m.attacking.is_some() && !m.blocked || m.kw & TRAMPLE != 0 { if draws { 1 } else { 2 } } else { 3 };
            ((rank, if lure { self.creature_value(i) } else { -(m.p as f32) - 0.1 * self.creature_value(i) }), i)
        }).collect();
        v.sort_by(|a, b| a.0.0.cmp(&b.0.0).then(a.0.1.total_cmp(&b.0.1)).then(a.1.cmp(&b.1)));
        // several of the same are one
        let mut seen: Vec<(CardId, i32, i32, bool, bool)> = vec![];
        v.retain(|x| { let m = &self.bf[x.1]; let k = (m.card, m.p, m.t, m.attacking.is_some(), m.blocked); !seen.contains(&k) && { seen.push(k); true } });
        v.into_iter().map(|x| x.1).collect()
    }
    /// The pilot's target for an instant that helps one creature, or the person's.
    pub(super) fn pick_trick(&mut self, f: &'static Filter, fx: &'static [Fx], c: &Ctx) -> Option<usize> {
        let me = c.ctrl;
        if let Some(i) = self.force.and_then(|t| self.idx(t)) { return Some(i).filter(|&i| self.targetable(i, me) && self.fits_at(f, i, me, c.src.id)) }
        let title = self.titled(me, || self.target_words(fx, c));
        let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.targetable(i, me) && g.fits_at(f, i, me, c.src.id)).collect::<Vec<_>>();
        self.choose_perm(me, &title, Some(c.src.card), false, of, |g| {
            let mut v = g.trick_targets(f, fx, c);
            if v.len() < 2 || g.depth > 1 || g.bf.len() > 80 { return v.first().copied() }
            v.truncate(TRIED);
            let ids: Vec<u32> = v.iter().map(|&i| g.bf[i].id).collect();
            let blocks = g.blocks_now();
            let k = g.try_each(me, ids.len(), |h, k| {
                let Some(i) = h.idx(ids[k]) else { return };
                let mut all = vec![ids[k]];
                if h.is_solo(i, me) { all.extend(h.bf.iter().filter(|m| m.ctrl == me && m.id != ids[k] && m.types & CREATURE != 0).map(|m| m.id)) }
                for id in all {
                    let Some(i) = h.idx(id) else { continue };
                    let mut c = Game::again(c);
                    c.it = h.view(i);
                    h.run(fx, &mut c);
                }
                h.refresh();
                if blocks.is_some() { h.fight_on(blocks.as_deref()) } else if h.bf.iter().any(|m| m.attacking.is_some()) { h.fight_on(None) } else if h.depth == 1 && h.attack_ahead() && h.active == me { h.attack_now() }
            });
            Some(v[k])
        })
    }

    // ---- "all creatures able to block it do so"
    /// Whoever can block such an attacker leaves whatever else it would have blocked.
    pub(crate) fn lured_blocks(&self, q: u8, blocks: &mut [(u32, u8, Vec<u32>)]) {
        let lures: Vec<usize> = (0..blocks.len()).filter(|&k| blocks[k].1 == q && self.idx(blocks[k].0).is_some_and(|i| self.bf[i].kw & LURE != 0)).collect();
        if lures.is_empty() || self.one_fighter() { return }
        for b in self.bf.iter().filter(|m| m.ctrl == q && m.types & CREATURE != 0) {
            if lures.iter().any(|&k| blocks[k].2.contains(&b.id)) { continue }
            let to = lures.iter().copied().find(|&k| {
                let a = &self.bf[self.idx(blocks[k].0).unwrap()];
                self.may_block(b, a) && !(a.kw & ONE_BLOCKER != 0 && !blocks[k].2.is_empty())
            });
            let Some(to) = to else { continue };
            for x in blocks.iter_mut() { x.2.retain(|&id| id != b.id) }
            blocks[to].2.push(b.id);
        }
        // not enough of them
        for &k in &lures {
            let kw = self.bf[self.idx(blocks[k].0).unwrap()].kw;
            let least = if kw & THREE_BLOCKERS != 0 { 3 } else if kw & MENACE != 0 { 2 } else { 1 };
            if blocks[k].2.len() < least { blocks[k].2.clear() }
        }
        for b in blocks.iter_mut().filter(|b| b.1 == q) {
            let kw = self.idx(b.0).map_or(0, |i| self.bf[i].kw);
            if kw & MENACE != 0 && b.2.len() < 2 || kw & THREE_BLOCKERS != 0 && b.2.len() < 3 { b.2.clear() }
        }
    }

    // ---- creature types
    pub(super) fn kin(&self, a: &Perm, b: &Perm) -> bool {
        if a.kw & CHANGELING != 0 || b.kw & CHANGELING != 0 { return a.types & b.types & CREATURE != 0 }
        if a.subs & b.subs & !self.db.other_types != 0 { return true }
        self.kinds_of(a).iter().any(|k| self.kinds_of(b).contains(k))
    }
    /// Other attacking creatures that share a creature type with this one.
    pub(super) fn attacking_kin(&self, id: u32) -> i32 {
        let Some(i) = self.idx(id) else { return 0 };
        self.bf.iter().filter(|m| m.attacking.is_some() && m.id != id && m.types & CREATURE != 0 && self.kin(m, &self.bf[i])).count() as i32
    }

    // ---- answers
    /// Forced to go for something else: q's Spellskite takes the place of permanent i as the target.
    pub(super) fn lightning_rod(&mut self, i: usize, by: u8) -> Option<usize> {
        let q = self.bf[i].ctrl;
        let to = self.aim_sel?;
        let (rod, cost) = (0..self.bf.len()).find_map(|k| {
            let m = &self.bf[k];
            let cost = self.def(m.card).r.takes_aim.as_ref()?;
            let fits = match to { Sel::Target(f) => self.fits(f, &self.view(k), by, 0), Sel::AnyTarget => m.types & CREATURE != 0, _ => false };
            (m.ctrl == q && k != i && !m.blank && fits && self.targetable(k, by) && self.can_pay(q, cost, None, 0) && !(m.types & CREATURE != 0 && self.totem()) && self.law & STONY == 0 && !self.rodded(q)).then_some((k, cost))
        })?;
        let title = self.titled(q, || format!("Change the target from {} to {}?", self.def(self.bf[i].card).name, self.def(self.bf[rod].card).name));
        if !self.choose_may(q, &title, Some(self.bf[rod].card), |g| g.perm_value(i) > g.perm_value(rod) + 1.5) { return None }
        let id = self.bf[rod].id;
        say!(self, "  {} makes {} the target", self.name(q), self.def(self.bf[rod].card).name);
        self.pay(q, cost, None, id);
        self.idx(id)
    }

    /// A counterspell that can only be paid for the other way (Force of Will).
    pub(super) fn other_way(&self, q: u8, h: usize) -> bool {
        self.def(self.pl[q as usize].hand[h]).r.other.is_some() && self.legal(q, Action::Cast(From::Hand(h), 1))
    }
    /// How the pilot pays for a counterspell: with mana if it can.
    pub(super) fn counter_way(&self, q: u8, p: u8, v: &View, h: usize) -> i32 {
        // --- blocks
        let r = &self.def(self.pl[q as usize].hand[h]).r;
        if let (true, Some(s)) = (r.gift_counter, self.stack.last()) { let _ = s; return !self.first_counter(r, q, v) as i32 }
        // --- named (whatever else it can do for the mana)
        if r.counter_modes > 0 { return (r.counter_modes..=r.or_modes.len() as i32).rev().find(|&x| self.legal(q, Action::Cast(From::Hand(h), x))).unwrap_or(0) }
        // --- sets
        if let Some(x) = self.dear_enough(q, p, v, h) { return x }
        // --- staples (for nothing, if it can be had for nothing)
        if self.any.staples && self.free_way(q, h) { return 1 }
        !self.legal(q, Action::Cast(From::Hand(h), 0)) as i32
    }
    /// An opponent of p's gains life for a cost: the weakest one, rather not one that is under attack.
    pub(super) fn gift_life(&mut self, p: u8, card: CardId, n: i32) {
        let of = self.opps(p);
        let q = self.choose_player(p, "Which opponent gains the life?", Some(card), &of, |g| {
            let w = g.weights(p);
            of.iter().copied().min_by(|&a, &b| { let k = |q: u8| (g.bf.iter().any(|m| m.attacking == Some(q)), w[q as usize]); k(a).0.cmp(&k(b).0).then(k(a).1.total_cmp(&k(b).1)) })
        });
        if let Some(q) = q { say!(self, "    {} gains {n}", self.name(q)); self.gain(q, n) }
    }

    // ---- mana from tokens
    /// The least of p's creatures that can be spared.
    fn spare_creatures(&self, p: u8) -> Vec<u32> {
        let mut v: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.bf[i].types & CREATURE != 0 && self.sacrificable(i) && self.def(self.bf[i].card).token).map(|i| (self.creature_value(i), self.bf[i].id)).filter(|x| x.0 < 4.0).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        v.into_iter().take(16).map(|x| x.1).collect()
    }
    fn feed_altar(&mut self, p: u8, n: usize, ids: &[u32], each: i32) {
        for &id in &ids[..n.min(ids.len())] {
            let Some(i) = self.idx(id) else { continue };
            say!(self, "    sacrifices {}", self.def(self.bf[i].card).name);
            self.leave(i, How::Sacrifice);
            self.pl[p as usize].pool[5] += each;
        }
        self.settle();
    }
    /// The spells that are too expensive now, but not with some tokens on the altar: how many it takes.
    fn within_reach(&self, p: u8, ids: &[u32], each: i32) -> Vec<(Action, CardId, usize)> {
        let q = &self.pl[p as usize];
        let mut from: Vec<(From, CardId)> = q.hand.iter().enumerate().map(|(k, &c)| (From::Hand(k), c)).collect();
        from.extend(self.at_home(p));
        let mut out: Vec<(Action, CardId, usize)> = vec![];
        for (f, c) in from {
            let d = self.def(c);
            if d.types & LAND != 0 || d.hold || d.r.trick || d.copier || d.cost.x > 0 || out.iter().any(|x| x.1 == c) { continue }
            for x in if d.r.pick_one.is_empty() && d.r.spree.is_empty() { 0..1 } else { 1..4 } {
                let a = Action::Cast(f, x);
                if self.legal(p, a) { continue }
                let n = (1..=ids.len()).find(|&n| { let mut g = self.probe(); g.pl[p as usize].pool[5] += each * n as i32; for id in &ids[..n] { if let Some(i) = g.idx(*id) { g.bf.remove(i); } } g.legal(p, a) });
                if let Some(n) = n { out.push((a, c, n)) }
            }
        }
        out
    }

    pub(super) fn apply_xyris(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::WheelAll { shuffle: true, .. } => {
                let all = self.in_order();
                let mut k = vec![];
                for &q in &all {
                    let mut hand = self.unseen(q, |g| std::mem::take(&mut g.pl[q as usize].hand));
                    self.call_home(q, &mut hand);
                    k.push(hand.len() as i32);
                    self.shuffle_in(q, hand);
                }
                for (q, n) in all.into_iter().zip(k) { say!(self, "    {} shuffles {n} cards into the library and draws {n}", self.name(q)); self.draw(q, n) }
            }
            Fx::Churn { n } => {
                let all = self.in_order();
                for &q in &all { say!(self, "    {} draws {n}", self.name(q)); self.draw(q, *n) }
                // chosen first, discarded together
                let of: Vec<(u8, Vec<usize>)> = all.into_iter().filter(|&q| self.pl[q as usize].alive).map(|q| {
                    let h = self.pl[q as usize].hand.len();
                    let mut v: Vec<usize> = (0..h).collect();
                    self.rng.shuffle(&mut v);
                    v.truncate(*n as usize);
                    (q, v)
                }).collect();
                for (q, v) in of {
                    self.discard_these(q, v);
                }
            }
            Fx::TheyDrawLater => if self.pl[c.that as usize].alive { self.draws.push(c.that | UP_TO_TWO) },
            Fx::WheelAll { n, .. } => {
                let all = self.in_order();
                let gone: Vec<i32> = all.iter().map(|&q| self.discard_hand(q)).collect();
                let n = n.as_ref().map_or(gone.into_iter().max().unwrap_or(0), |n| self.num(n, c));
                for q in all { say!(self, "    {} draws {n}", self.name(q)); self.draw(q, n) }
            }
            Fx::HandUnder { who } => for q in self.players(who, c) {
                let mut hand = self.unseen(q, |g| std::mem::take(&mut g.pl[q as usize].hand));
                let n = hand.len() as i32;
                self.call_home(q, &mut hand);
                self.to_bottom(q, hand);
                say!(self, "    {} draws {n} new cards", self.name(q));
                self.draw(q, n);
            },
            Fx::Miracle => {
                let card = c.src.card;
                let at = |g: &Game| g.pl[me as usize].hand.iter().rposition(|&k| k == card);
                let Some(h) = at(self) else { return };
                let a = Action::Cast(From::Hand(h), 1);
                self.wondrous = true;
                // (a person decides)
                let waits = !self.is_human(me) && self.wheel_waits(me, &self.def(card).r.spell);
                if !waits && !self.only_sorcery_timing(me) && self.may_cast(me, card, None) && self.choice_ok(me, card, From::Hand(h), 1) && self.can_pay(me, &self.spell_cost(me, card, From::Hand(h), 1), Some(&self.card_view(card, me)), 0) {
                    let title = self.titled(me, || format!("Cast {} for its miracle cost?", self.def(card).name));
                    if self.ask_each(me, &title, Some(card), 2, |_, k| no_yes(k), |g, k| if k == 1 { g.act(me, a) }) == 1 { self.act(me, a) }
                }
                self.wondrous = false;
            }
            Fx::AimTrick { f, fx, may } => {
                // (cast without a target by somebody who chooses targets as they cast)
                if *may && self.force.is_none() && c.src.id == 0 && self.human.as_ref().is_some_and(|h| h.seat == me) && self.aims_first(me, true) { return }
                let Some(i) = self.pick_trick(f, fx, c) else { self.pl[me as usize].no_target = !may; return };
                say!(self, "    on {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                let Some(i) = self.targeted(i, me) else { self.pl[me as usize].no_target = true; return };
                c.it = self.view(i);
                c.used.push(c.it.id);
                self.run(fx, c);
            }
            Fx::Freeze { f } => {
                let ahead = self.attack_ahead() && self.active == me;
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.targetable(i, me) && g.fits_at(f, i, me, c.src.id)).collect::<Vec<_>>();
                let best = self.choose_perm(me, "Tap which #?", Some(c.src.card), false, of, |g| {
                    let w = g.weights(me);
                    of(g).into_iter().map(|i| {
                        let m = &g.bf[i];
                        let v = if m.types & CREATURE != 0 { g.creature_value(i) * if ahead && !m.tapped { 1.5 } else { 1.0 } } else { 0.0 } + 2.0 * g.mana_at(i) as f32;
                        ((w[g.side(i) as usize] + 0.15) * v * if m.exerted && m.tapped { 0.0 } else if m.tapped { 0.6 } else { 1.0 }, i)
                    }).max_by(|a, b| a.0.total_cmp(&b.0).then(b.1.cmp(&a.1))).map(|x| x.1)
                });
                let Some(i) = best else { return };
                say!(self, "    taps {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                if let Some(i) = self.targeted(i, me) { (self.bf[i].tapped, self.bf[i].exerted) = (true, true) }
            }
            Fx::BreakStandstill { n } => {
                let Some(i) = self.idx(c.src.id) else { return };
                self.leave(i, How::Sacrifice);
                let n = self.num(n, c);
                for q in self.in_order() { if q != c.that { say!(self, "    {} draws {n}", self.name(q)); self.draw(q, n) } }
            }
            Fx::TwoSlip => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & CREATURE != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                let with = |g: &Game, a: u32| -> Vec<u32> { let i = g.idx(a).unwrap(); of(g).into_iter().filter(|&k| k != i && g.kin(&g.bf[i], &g.bf[k])).map(|k| g.bf[k].id).collect() };
                let mut v: Vec<(bool, i32, u32)> = of(self).into_iter().map(|i| { let m = &self.bf[i]; (!(m.attacking.is_some() || self.can_attack(m)) || m.kw & UNBLOCKABLE != 0, -m.p, m.id) }).collect();
                v.sort();
                let first: Vec<u32> = v.iter().map(|x| x.2).filter(|&a| !with(self, a).is_empty()).collect();
                // the strongest, each with the strongest of its kind
                let few: Vec<(u32, u32)> = first.iter().take(TRIED).filter_map(|&a| { let k = with(self, a); Some((a, v.iter().map(|x| x.2).find(|b| k.contains(b))?)) }).collect();
                let go = |g: &mut Game, x: (u32, u32)| {
                    for id in [x.0, x.1] { if let Some(i) = g.idx(id) { g.bf[i].tkw |= UNBLOCKABLE } }
                    g.refresh();
                };
                let pair = self.ask_pair(me, ["Which creature can't be blocked?", "And which other one that shares a type with it?"], Some(c.src.card), &few, first, with, |g, x| { go(g, x); if g.attack_ahead() && g.active == me && g.depth == 1 && !g.bf.iter().any(|m| m.attacking.is_some()) { g.attack_now() } });
                let Some(x) = pair else { return };
                say!(self, "    {} and {} can't be blocked", self.def(self.bf[self.idx(x.0).unwrap()].card).name, self.def(self.bf[self.idx(x.1).unwrap()].card).name);
                go(self, x);
            }
            Fx::ReturnHusk => {
                let card = c.src.real;
                let Some(q) = std::iter::once(me).chain(0..self.pl.len() as u8).find(|&q| self.pl[q as usize].gy.contains(&card)) else { return };
                let k = self.pl[q as usize].gy.iter().rposition(|&x| x == card).unwrap();
                self.pl[q as usize].gy.remove(k);
                say!(self, "    {} returns as an enchantment", self.def(card).name);
                self.husk_now = true;
                self.place = Some(Place::Graveyard);
                self.enter(card, q, q, 0, false, false, None);
                self.husk_now = false;
            }
            Fx::Fuel { each } => {
                let ids = self.spare_creatures(me);
                let all = self.within_reach(me, &ids, *each);
                if all.is_empty() { return }
                let go = |g: &mut Game, k: usize| if let Some(&(a, _, n)) = all.get(k) {
                    g.feed_altar(me, n, &ids, *each);
                    if !g.over && g.legal(me, a) { g.act(me, a) }
                };
                let k = self.ask_each(me, "Cast which card with mana from tokens?", Some(c.src.card), all.len(), |_, k| Pick::Card(all[k].1), go);
                go(self, k);
            }
            _ => unreachable!(),
        }
    }

    // ---- the pilot
    // --- xyris and ivy
    /// Everybody draws at once: a wheel, or a card for each player.
    pub(crate) fn is_wheel(fx: &[Fx]) -> bool { matches!(fx.first(), Some(Fx::WheelAll { .. } | Fx::Churn { .. } | Fx::Draw { who: Sel::Players, .. })) }
    /// A player whose commander lives on what the others draw keeps such a play until the commander is there: before, it only helps them.
    /// Not if he can't come any more in reasonable time.
    pub(crate) fn wheel_waits(&self, p: u8, fx: &'static [Fx]) -> bool {
        if !self.any.feast || !Game::is_wheel(fx) || !self.lives_on_draws(p) { return false }
        if self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.is_commander(m) && self.def(m.card).r.gorges) { return false }
        !self.wheel_kills(p, fx) && !self.comes_late(p)
    }
    /// Is this wheel the end of an opponent, by what its cards cost them (Razorkin Needlehead, Cool but Rude)?
    fn wheel_kills(&self, p: u8, fx: &'static [Fx]) -> bool {
        let hurts = |m: &Perm| m.ctrl == p && !m.blank && self.def(m.card).r.trig.iter().any(|t| matches!(t.on, Ev::Draw | Ev::Discards) && matches!(t.fx.first(), Some(Fx::Damage { .. } | Fx::LoseLife { .. })));
        if self.depth > 0 || !self.bf.iter().any(hurts) { return false }
        let mut g = self.probe();
        let v = g.card_view(g.deck(p).commander, p);
        let mut c = g.ctx(p, v);
        g.run(fx, &mut c);
        g.settle();
        g.pl[p as usize].alive && g.pl.iter().filter(|q| q.alive).count() < self.pl.iter().filter(|q| q.alive).count()
    }
    /// Forced Fruition: seven cards for each spell of the others. Nobody else gains by that before the commander is there.
    pub(crate) fn feast_waits(&self, p: u8, c: CardId) -> bool { self.def(c).r.feeds > 1 && self.lives_on_draws(p) && !self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.gorges) }
    pub(crate) fn lives_on_draws(&self, p: u8) -> bool { self.def(self.deck(p).commander).r.gorges }
    /// The same for a play (a person may make it all the same).
    pub(crate) fn waits_for_lead(&self, p: u8, a: Action) -> bool {
        match a {
            Action::Ability(id, k, _) => self.idx(id).and_then(|i| self.act_at(i, k)).is_some_and(|a| self.wheel_waits(p, &a.fx)),
            _ => a.cast().and_then(|(f, _)| self.from_card(p, f)).is_some_and(|c| self.wheel_waits(p, &self.def(c).r.spell) || self.feast_waits(p, c)),
        }
    }
    /// An Aura or the like that grows with the attacks: how much bigger each of q's creatures is once this attack has charged it (Beastmaster Ascension).
    pub(crate) fn soars(&self, i: usize, attackers: i32) -> i32 {
        let m = &self.bf[i];
        if m.blank { return 0 }
        let r = &self.def(m.card).r;
        if !r.trig.iter().any(|t| t.on == Ev::Attack && matches!(t.fx.first(), Some(Fx::Charge { .. }))) { return 0 }
        r.stat.iter().filter_map(|s| match (&s.f, &s.cond, &s.p) { (Some(_), Some(Cond::Ge(Num::Charge, n)), Num::Lit(p)) if m.charge < *n && m.charge + attackers >= *n => Some(*p), _ => None }).sum()
    }
    /// The commander from the command zone by way of the hand, without the tax (Command Beacon), when he can't be cast otherwise this turn: the next step.
    pub(crate) fn beacon_line(&self, p: u8) -> Option<Action> {
        if !self.any.feast || self.depth > 0 || self.playout || !self.lives_on_draws(p) || self.active != p { return None }
        let q = &self.pl[p as usize];
        let lead = self.deck(p).commander;
        let x = self.def(lead).plain_x();
        // (he is in hand by now)
        if self.astray { if let Some(h) = self.held_lead(p).filter(|&h| self.legal(p, Action::Cast(From::Hand(h), x))) { return Some(Action::Cast(From::Hand(h), x)) } }
        if !q.cmd_zone || q.tax == 0 || self.legal(p, Action::Cast(From::Cmd, x)) { return None }
        let frees = |c: CardId| self.def(c).r.act.iter().position(|a| matches!(a.fx.first(), Some(Fx::CommanderToHand)));
        let use_it = |g: &Game| g.bf.iter().filter(|m| m.ctrl == p && !m.blank).find_map(|m| { let a = Action::Ability(m.id, frees(m.card)? as u8, 0); if !g.legal(p, a) { return None } let mut h = g.probe(); h.act(p, a); h.settle(); let k = h.held_lead(p)?; h.legal(p, Action::Cast(From::Hand(k), x)).then_some(a) });
        // another land may do as well, or is played first in any case
        if let Some(f) = self.pick_land(p) {
            let mut g = self.probe();
            g.act(p, Action::Land(f));
            g.settle();
            if g.legal(p, Action::Cast(From::Cmd, x)) || use_it(&g).is_some() { return Some(Action::Land(f)) }
            let k = q.hand.iter().position(|&c| self.def(c).types & LAND != 0 && frees(c).is_some())?;
            let mut g = self.probe();
            g.act(p, Action::Land(From::Hand(k)));
            g.settle();
            return use_it(&g).map(|_| Action::Land(From::Hand(k)));
        }
        use_it(self)
    }
    /// A card in hand that is exiled for mana (the Spirit Guides) and what this mana makes castable: how much both together are worth. The card alone is wasted.
    pub(crate) fn guide_line(&self, p: u8) -> Option<(f32, Action, Action)> {
        if !self.any.feast || self.depth > 0 || self.playout || !self.lives_on_draws(p) || self.active != p { return None }
        let hand = &self.pl[p as usize].hand;
        let guides: Vec<usize> = (0..hand.len()).filter(|&k| !hand[..k].contains(&hand[k]) && self.legal(p, Action::HandAbility(k, 0)) && Self::is_guide(self.def(hand[k]), 0)).collect();
        if guides.is_empty() { return None }
        let (w, can) = (self.weights(p), self.castable(p));
        let base = self.score(p, &w);
        guides.into_iter().filter_map(|k| {
            let mut g = self.probe();
            g.act(p, Action::HandAbility(k, 0));
            let new = g.castable(p);
            if new.iter().all(|c| can.contains(c)) { return None }
            let acts: Vec<Action> = g.actions(p, false).into_iter().filter(|a| a.cast().and_then(|(f, _)| g.from_card(p, f)).is_some_and(|c| !can.contains(&c)) && !g.waits(p, *a)).collect();
            let (v, a) = g.ranked(p, acts).into_iter().next()?;
            (v > 0.05).then(|| (v + g.score(p, &w) - base, Action::HandAbility(k, 0), a))
        }).filter(|x| x.0 > 0.05).max_by(|a, b| a.0.total_cmp(&b.0))
    }
    /// Ability k of this card in hand: exile it for mana.
    pub(crate) fn is_guide(d: &Card, k: usize) -> bool { d.r.act.get(k).is_some_and(|a| a.zone == Zone::Hand && a.exile_self && matches!(a.fx.first(), Some(Fx::AddMana { .. }))) }
    /// Before a wheel that takes one's own hand: a permanent in it that is worth casting and leaves the mana for the wheel.
    pub(crate) fn wheel_last(&self, p: u8, a: Action, r: &[(f32, Action)]) -> Option<Action> {
        if !self.any.feast || self.depth > 0 || !self.lives_on_draws(p) { return None }
        let card = self.from_card(p, a.cast()?.0)?;
        if !matches!(self.def(card).r.spell.first(), Some(Fx::WheelAll { .. } | Fx::Churn { .. })) { return None }
        r.iter().filter(|x| x.0 > 0.05).map(|x| x.1).find(|&b| {
            let Some((From::Hand(_), _)) = b.cast() else { return false };
            if !b.cast().and_then(|(f, _)| self.from_card(p, f)).is_some_and(|c| self.def(c).types & PERMANENT != 0) { return false }
            let mut g = self.probe();
            g.act(p, b);
            g.settle();
            !g.over && g.pl[p as usize].hand.iter().position(|&c| c == card).is_some_and(|k| g.actions(p, false).iter().any(|x| x.cast().is_some_and(|(f, _)| f == From::Hand(k))))
        })
    }
    /// The first of up to two plays after which the attack kills a player who otherwise lives: a bonus for all, or a permanent that brings one.
    pub(crate) fn kill_line(&self, p: u8) -> Option<Action> {
        if self.depth > 0 || self.playout || self.phase != Phase::Main1 || !self.lives_on_draws(p) || self.bf.len() > 160 { return None }
        if self.bf.iter().filter(|m| m.ctrl == p && m.p > 0 && self.can_attack(m)).count() < 3 { return None }
        let w = self.weights(p);
        let after = |g: &Game| { let mut h = g.probe(); h.settle(); h.attack_now(); if h.over && h.pl[p as usize].alive { (0, 1e6) } else if !h.pl[p as usize].alive { (9, -1e6) } else { (h.pl.iter().filter(|q| q.alive).count(), h.score(p, &w)) } };
        let (base, plain) = after(self);
        let good = |g: &Game, a: Action| match a {
            Action::Ability(id, k, _) => g.idx(id).and_then(|i| g.act_at(i, k)).is_some_and(|a| matches!(a.fx.first(), Some(Fx::Pump { to: Sel::Each(_), .. }))),
            _ => a.cast().and_then(|(f, _)| g.from_card(p, f)).is_some_and(|c| { let d = g.def(c); d.r.overrun || d.types & PERMANENT != 0 && d.types & LAND == 0
                && (!d.r.stat.is_empty() || d.r.trig.iter().any(|t| matches!(t.on, Ev::Attack | Ev::Enter)) || d.r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::Pump { to: Sel::Each(_), .. })))) || d.r.pick_one.iter().chain([&d.r.spell]).any(|x| matches!(x.first(), Some(Fx::Pump { to: Sel::Each(_), .. }))) }),
        };
        let mut best: Option<((usize, f32), Action)> = None;
        for a in self.actions(p, false).into_iter().filter(|&a| good(self, a)).take(10) {
            let mut g = self.probe();
            g.act(p, a);
            g.settle();
            let mut v = after(&g);
            if v.0 >= base && !g.over && g.pl[p as usize].alive {
                for b in g.actions(p, false).into_iter().filter(|&b| good(&g, b)).take(6) {
                    let mut h = g.probe();
                    h.act(p, b);
                    let x = after(&h);
                    if x.0 < v.0 || x.0 == v.0 && x.1 > v.1 { v = x }
                }
            }
            if v.0 < base && v.1 > plain && best.is_none_or(|(b, _)| v.0 < b.0 || v.0 == b.0 && v.1 > b.1) { best = Some((v, a)) }
        }
        best.map(|x| x.1)
    }
    /// In the end step before p's own turn: a card for the top of the library (Mystical Tutor) is a wheel then, or what else the turn needs. The trial only sees
    /// one card less in hand.
    pub(crate) fn tops_now(&self, p: u8, a: Action) -> f32 {
        if self.opps(self.active).first() != Some(&p) || !self.lives_on_draws(p) || self.depth > 0 { return 0.0 }
        let there = self.bf.iter().any(|m| m.ctrl == p && self.is_commander(m));
        if !there { return 0.0 }
        if a.cast().and_then(|(f, _)| self.from_card(p, f)).is_some_and(|c| matches!(self.def(c).r.spell.first(), Some(Fx::StackLibrary { .. }))) { 4.0 } else { 0.0 }
    }
    /// From the fifth round on, with two mana or more missing and no land in hand: the new cards may bring him sooner than waiting does.
    fn comes_late(&self, p: u8) -> bool {
        let q = &self.pl[p as usize];
        let cost = self.def(self.deck(p).commander).mv + q.tax;
        let mana: i32 = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p).map(|i| self.mana_at(i)).sum();
        let lands = q.hand.iter().filter(|&&c| self.def(c).types & LAND != 0).count() as i32;
        cost - mana > 1 && lands == 0 && self.turn > 4 * self.pl.len() as u32
    }
    /// Cards that everybody draws are only worth something to a player who gains by what the others draw.
    pub(crate) fn feast(&self, p: u8) -> f32 {
        let eats = |c: CardId| self.def(c).r.gorges;
        let there = self.bf.iter().filter(|m| m.ctrl == p && !m.blank && eats(m.card)).count() as f32;
        let hope = if there > 0.0 { there } else if self.at_home(p).any(|x| eats(x.1)) || self.held_lead(p).is_some_and(|h| eats(self.pl[p as usize].hand[h])) { 0.35 } else { 0.0 };
        let opps = self.opps(p);
        let mut v = 0.0;
        for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank) {
            let r = &self.def(m.card).r;
            if r.feeds == 0 { continue }
            let n = if r.feeds < 0 { opps.iter().map(|&q| self.pl[q as usize].hand.len()).sum::<usize>() as f32 } else { r.feeds as f32 * opps.len() as f32 };
            v += 0.8 * hope * n * 0.6 * self.left().min(3.0);
        }
        v
    }
    fn draws_by_hitting(&self, m: &Perm) -> bool {
        self.def(m.card).r.trig.iter().any(|t| t.on == Ev::HitSelf && matches!(t.fx.first(), Some(Fx::Draw { .. })))
    }
    /// One mana of any of the deck's colours: the one that lets the hand cast most, then the one it is shortest of.
    pub(super) fn one_mana(&mut self, me: u8, by: CardId) {
        let mask = self.deck(me).colors;
        let own: Vec<usize> = (0..5).filter(|k| mask >> k & 1 == 1).collect();
        if own.is_empty() { self.pl[me as usize].pool[5] += 1; return }
        let k = self.ask_by(me, "Add mana of which colour?", Some(by), own.len(), |_, k| Pick::Text(COLOUR_NAMES[own[k]].into()), |g| {
            if own.len() == 1 { return 0 }
            let buys = |k: usize| {
                let mut h = g.probe();
                h.pl[me as usize].pool[own[k]] += 1;
                let all = h.castable(me);
                (all.iter().map(|&c| h.def(c).mv).sum::<i32>(), g.pl[me as usize].hand.iter().copied().chain(g.at_home(me).map(|x| x.1)).map(|c| (g.def(c).cost.c[own[k]] as i32 - g.pl[me as usize].pool[own[k]]).max(0)).sum::<i32>())
            };
            (0..own.len()).max_by_key(|&k| (buys(k), std::cmp::Reverse(k))).unwrap()
        });
        say!(self, "    adds {} mana", COLOUR_NAMES[own[k]]);
        self.pl[me as usize].pool[own[k]] += 1;
    }
}
