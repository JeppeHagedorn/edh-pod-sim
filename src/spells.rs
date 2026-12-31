//! Spells about spells: copies, storm, casting for free, suspend, delve, planeswalkers, goad. A child module of game.rs.
//!
//! A spell being cast waits on `Game::stack` while its cast triggers and the responses to it happen. A copy resolves at once, with
//! targets of its own.
use super::*;
use crate::human::{how_words, or_none, Pick, COLOUR_NAMES};
use crate::pilot::Target;
use crate::say;

const SPELL: u8 = INSTANT | SORCERY;

/// A spell that was cast and hasn't resolved.
#[derive(Clone, Copy, Debug)]
pub struct OnStack {
    pub card: CardId,
    pub ctrl: u8,
    pub x: i32,
    pub mv: i32,
    /// its target, once something else depends on it (a permanent, or `PLAYER` | seat)
    pub target: Option<u32>,
    /// a person was asked already about the creature that it lets its player's Loki take
    pub warned: bool,
}
/// Where a spell's card goes after it resolves.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum After {
    Graveyard,
    Exile,
    /// it was a copy of a card
    Nowhere,
}

impl Game {
    /// A spell as cast triggers see it: X counts for its mana value.
    pub fn spell_view(&self, card: CardId, p: u8, x: i32, from_hand: bool) -> View {
        let v = self.card_view(card, p);
        // (how often it is kicked, or its further targets, are no part of it: `Rules::multikicker`)
        let n = if self.def(card).r.multikicker.is_some() { 0 } else { self.def(card).cost.x as i32 };
        View { mv: v.mv + x * n, from_hand, whence: self.whence, ..v }
    }
    /// `unpaid`: no mana was spent to cast it (`pay` says so if `Game::unpaid` was set before the first payment).
    pub(super) fn on_cast(&mut self, v: View, p: u8, x: i32, unpaid: bool) {
        // --- names4
        #[cfg(test)]
        crate::tests::alone::note(self);
        // --- permits
        self.unpaid = unpaid;
        self.casts += 1;
        // --- blocks
        if self.any.golds { self.gold_now = std::mem::take(&mut self.golden); self.pl[p as usize].golds += self.gold_now as i32 }
        self.pl[p as usize].cast_all += 1;
        self.pl[p as usize].cast_mv += v.mv;
        if self.any.zones && self.def(v.card).r.seventh { self.pl[p as usize].approaches += 1 }
        self.pl[p as usize].cast_non += (v.types & CREATURE == 0) as i32;
        // --- named3
        self.named.third.nonart[p as usize & 7] += (v.types & ARTIFACT == 0) as i32;
        // --- named5
        if self.any.named { self.cast_fifth(p, &v) }
        self.pl[p as usize].cast_colors |= v.colors;
        // --- staples (it was the next one)
        (self.pl[p as usize].sure_next, self.pl[p as usize].tinker) = (false, false);
        // --- named3
        if v.types & SPELL != 0 { self.named.third.sure &= !(1 << (p & 7)) }
        self.emit_n(Ev::Cast, v, p, x);
        // --- names2
        if !self.named.echoes.is_empty() { self.echoed(p, v.card, x) }
        self.pl[p as usize].cast_peak = self.pl[p as usize].cast_peak.max(v.mv);
        if self.any.loans { self.lent_as_cast(v, p, x) }
        if self.def(v.card).trig_mask & 1 << Ev::CastSelf as u32 != 0 { self.cast_self(v, p, x) }
        if v.types & SPELL != 0 {
            self.pl[p as usize].spells += 1;
            self.emit_n(Ev::Magecraft, v, p, x);
        }
    }
    /// Copies that come with casting it: storm, demonstrate, Pyromancer's Goggles. `before`: spells cast earlier this turn.
    pub(super) fn on_cast_copies(&mut self, p: u8, card: CardId, x: i32, before: i32, paid: i32) {
        let r = &self.def(card).r;
        let n = paid + if r.storm { before } else { 0 }
            // --- names3
            + if self.def(card).cost.x > 0 && r.multikicker.is_none() && self.def(card).types & (INSTANT | SORCERY) != 0 { self.flourishes(p) } else { 0 };
        if n == 0 && !r.demonstrate { return }
        // --- named (the copies of a permanent spell are tokens; and one copy more: Twinning Staff)
        self.spell_copies(p, card, x, n);
        if r.demonstrate {
            let c = self.ctx(p, self.card_view(card, p));
            if self.is_human(p) {
                let of = self.opps(p);
                let show = |_: &Game, k: usize| or_none(of.get(k).map(|&q| Pick::Player(q)));
                let weak = |g: &Game| { let q = g.players(&Sel::WeakOpp, &c).first().copied(); of.iter().position(|&x| Some(x) == q).unwrap_or(of.len()) };
                let k = self.ask_by(p, "Demonstrate: you copy the spell, and so does which opponent?", Some(card), of.len() + 1, show, weak);
                if let Some(&q) = of.get(k) { self.copy_spell(p, card, x); self.copy_spell(q, card, x) }
            } else {
                self.copy_spell(p, card, x);
                if let Some(&q) = self.players(&Sel::WeakOpp, &c).first() { self.copy_spell(q, card, x) }
            }
        }
        self.settle();
    }
    /// p copies an instant or sorcery spell; the copy resolves now.
    pub fn copy_spell(&mut self, p: u8, card: CardId, x: i32) {
        // --- named
        if self.any.named && !self.named.several && (self.copies_more(p) > 0 || self.def(card).types & PERMANENT != 0) { return self.spell_copies(p, card, x, 1) }
        // --- named5
        if self.any.named && self.def(card).r.uncopied { return }
        if self.over || !self.pl[p as usize].alive { return }
        // Naru Meha copies Irenicus's Vile Duplication, which makes another Naru Meha, and so on without end: as many as win any fight will do
        let again = |m: &&Perm| m.ctrl == p && m.copy && m.born == self.turn && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::EnterSelf && matches!(t.fx.first(), Some(Fx::CopySpell { .. })));
        if self.bf.iter().filter(again).count() >= 20 { return }
        say!(self, "    {} copies {}", self.name(p), self.def(card).name);
        let v = self.spell_view(card, p, x, false);
        self.emit_n(Ev::Magecraft, v, p, x);
        let mut c = self.ctx(p, v);
        c.x = x;
        let kept = self.kept();
        if !(x > 0 && !self.def(card).r.or_modes.is_empty()) { self.run(&self.def(card).r.spell, &mut c) }
        self.run_modes(card, &mut c);
        self.keep_on(kept);
    }
    /// Casts a card (already taken from its zone) without paying: X is 0.
    pub fn cast_free(&mut self, p: u8, card: CardId, owner: u8, after: After, from_hand: bool, haste: bool) {
        let kept = self.kept();
        self.cast_free_now(p, card, owner, after, from_hand, haste);
        self.keep_on(kept);
    }
    fn cast_free_now(&mut self, p: u8, card: CardId, owner: u8, after: After, from_hand: bool, haste: bool) {
        // --- permits
        // --- xyris and ivy
        let aim = if self.any.ivy { self.aim_free(p, card) } else { None };
        let place = self.place.take().or(if from_hand { None } else { Some(Place::Exile) });
        if (self.law != 0 || self.any.vren || self.any.staples) && !self.may_cast(p, card, place) || self.def(card).types & CREATURE != 0 && self.golem(p) { return self.not_cast(p, card, owner, after, place) }
        // (additional costs are paid all the same: x is the way to do it)
        // --- axonil
        // --- permits
        self.unpaid = !std::mem::take(&mut self.prepaid);
        // (Aven Interrupter's price first: what is left says which ways there are)
        if self.any.birds && (self.ways(p, card).is_empty() || !self.pay_far_tax(p, place)) { return self.not_cast(p, card, owner, after, place) }
        let Some(x) = self.pick_way(p, card) else { return self.not_cast(p, card, owner, after, place) };
        say!(self, "    casts {} free", self.def(card).name);
        let x = self.pay_way(p, card, x);
        self.whence = place;
        let unpaid = self.unpaid;
        let v = self.spell_view(card, p, 0, from_hand);
        // --- names3 (whose card it is)
        let v = if self.any.named { View { owner, token: after == After::Nowhere, ..v } } else { v };
        self.named.third.from = self.whence;
        self.whence = None;
        self.use_discounts(p, &v);
        let before = self.casts;
        self.stack.push(OnStack { card, ctrl: p, x, mv: v.mv, target: aim, warned: false });
        // (a suspended card without a mana cost: this is how it is always cast)
        let countered = (self.any.notes || self.any.vren || self.any.staples || self.any.named || matches!(self.def(card).r.needs, Some(Cond::NoCost))) && { self.declare(); self.countered(p, card, x) };
        // --- names4 (Krark's coin is flipped before the spell resolves; what waited before goes on afterwards)
        let coin = self.unspells(p).then(|| (std::mem::take(&mut self.queue), std::mem::take(&mut self.named.four.returned)));
        self.on_cast(v, p, 0, unpaid);
        // --- xyris and ivy
        let echo = if self.any.ivy { self.on_aim(p) } else { None };
        if echo.is_some() || coin.is_some() { self.settle() }
        let mut back = false;
        if let Some((below, was)) = coin { back = std::mem::replace(&mut self.named.four.returned, was); if !self.over { self.queue.extend(below) } }
        self.on_cast_copies(p, card, x, before, 0);
        if let Some(e) = echo { self.echo(p, card, x, e) }
        self.stack.pop();
        if self.over { return }
        if countered { return self.free_countered(p, card, owner, after) }
        // --- names4
        if back {
            say!(self, "    {} returns to its owner's hand", self.def(card).name);
            if after != After::Nowhere { self.pl[owner as usize].hand.push(card) }
            return;
        }
        self.from_hand = from_hand;
        if let Some(t) = aim { return self.resolve_at(p, card, x, haste, owner, after, t) }
        self.resolve_to(p, card, x, haste, owner, after);
    }
    pub(super) fn resolve_to(&mut self, p: u8, card: CardId, x: i32, haste: bool, owner: u8, after: After) {
        let d = self.def(card);
        // --- names3
        let x = if d.types & PERMANENT != 0 && d.cost.x > 0 && d.r.multikicker.is_none() && x > 0 { x << self.flourishes(p) } else { x };
        if d.types & PERMANENT != 0 {
            let dash = x == 1 && d.r.other.as_ref().is_some_and(|k| k.dash);
            // --- named
            let blitz = x == 1 && d.r.other.as_ref().is_some_and(|k| k.blitz);
            let haste = haste || blitz || /* --- named5 */ self.any.named && self.named.fifth.hasty.contains(&(p, card));
            self.casting = true;
            self.cast_now = self.token_copy.is_none();
            let id = self.enter(card, owner, p, x, false, haste || dash, None);
            self.cast_now = false;
            if let (true, Some(i)) = (dash, self.idx(id)) { self.bf[i].until = Some(How::Bounce) }
            if let (true, Some(i)) = (blitz, self.idx(id)) { (self.bf[i].until, self.bf[i].blitzed) = (Some(How::Sacrifice), true) }
            let warp = x == 1 && d.r.other.as_ref().is_some_and(|k| k.warp);
            if warp { self.late.warped = true }
            if let (true, Some(i)) = (warp, self.idx(id)) { (self.bf[i].until, self.bf[i].warped) = (Some(How::Exile), 1) }
            return;
        }
        if d.r.ascend { self.ascends(p) }
        let from_hand = std::mem::take(&mut self.from_hand);
        let whence = self.came.take();
        let mut c = self.ctx(p, View { from_hand, whence, ..self.card_view(card, p) });
        c.x = x;
        self.buries = d.r.buries;
        // --- named5
        if self.any.named && self.named.fifth.deadly == Some(card) && after != After::Nowhere { c.src.kw |= DEATHTOUCH | LIFELINK }
        // --- blocks
        if d.r.gift && x == 1 { let v = c.src; self.emit(Ev::Gift, v, p) }
        // --- axonil (a target that `copy_window` hasn't seen)
        self.bendable = (self.any.burn || self.any.staples) && self.force.is_none() && !axonil::seen_before(&d.r.spell) && !d.r.split_second;
        if !(x > 0 && !d.r.or_modes.is_empty()) { self.run(&d.r.spell, &mut c) }
        self.bendable = false;
        self.buries = false;
        self.run_modes(card, &mut c);
        let d_back = d.r.shuffled_back;
        if d.r.paradigm && after != After::Nowhere {
            say!(self, "    {} stays in exile (paradigm)", d.name);
            return self.pl[p as usize].paradigm.push(card);
        }
        // --- late (encoded on a creature)
        if self.late.encoded.take().is_some_and(|k| k == card) && after != After::Nowhere { return self.pl[owner as usize].gone.push(card) }
        // --- names4
        let again = d.r.rebound || d.types & INSTANT != 0 && self.any.named && self.has(p, |r| r.lend_rebound);
        // --- named5 (it is exiled, for a while or for good)
        let held = self.any.named && after == After::Graveyard && d.r.exile_after.is_none() && !(again && from_hand) && !(d.r.buyback && x == 1) && self.after_it(p, card, owner, from_hand);
        let o = &mut self.pl[owner as usize];
        if again && from_hand && after == After::Graveyard {
            o.suspended.push((card, 1));
            return;
        }
        match (after, d.r.exile_after) {
            (After::Nowhere, _) => {}
            (_, Some(n)) if n > 0 => {
                o.suspended.push((card, n));
                say!(self, "    {} is exiled with {n} time counters", d.name);
            }
            (After::Exile, _) | (_, Some(_)) => o.gone.push(card),
            // --- permits
            (After::Graveyard, None) if d.r.buyback && x == 1 => { say!(self, "    {} returns to hand", d.name); self.pl[owner as usize].hand.push(card) }
            // --- staples
            (After::Graveyard, None) if d.r.seventh => { let k = o.library.len().saturating_sub(6); o.library.insert(k, card) }
            // --- named5
            (After::Graveyard, None) if held => {}
            (After::Graveyard, None) if d_back => { o.library.push(card); self.shuffle_library(owner) }
            (After::Graveyard, None) => self.to_gy(owner, card),
        }
    }
    /// Suspended cards lose a time counter; those without any are cast.
    pub(super) fn tick_suspended(&mut self) {
        let p = self.active;
        if self.pl[p as usize].suspended.is_empty() { return }
        let mut ready = vec![];
        for (card, n) in std::mem::take(&mut self.pl[p as usize].suspended) {
            if n > 1 { self.pl[p as usize].suspended.push((card, n - 1)) } else { ready.push(card) }
        }
        for card in ready {
            if self.over || !self.pl[p as usize].alive { return }
            // --- xyris
            if !self.wheel_wanted(p, card) { self.pl[p as usize].gone.push(card); continue }
            // a creature has haste (702.62a)
            self.cast_free(p, card, p, After::Graveyard, false, self.def(card).types & CREATURE != 0);
            self.settle();
        }
    }
    fn waiting(&self, f: &Filter, me: u8) -> Option<OnStack> {
        let s = *self.stack.last()?;
        let v = self.spell_view(s.card, s.ctrl, s.x, false);
        // --- named (a filter that says "noninstant nonsorcery" is for permanent spells)
        ((v.types & SPELL != 0 || self.any.named && f.0.iter().any(|x| x.not_types & SPELL != 0 || x.types & PERMANENT != 0)) && self.fits(f, &v, me, 0)).then_some(s)
    }
    /// What copies the spell on top of the stack: flash creatures in hand and abilities.
    pub(super) fn copiers(&self, q: u8) -> Vec<Action> {
        let ok = |fx: &Fx| match fx {
            Fx::CopySpell { f: Some(f), .. } => self.waiting(f, q).is_some(),
            // --- staples
            Fx::Reaim => self.stack.last().is_some_and(|s| s.ctrl != q && self.def(s.card).types & SPELL != 0) && self.other_targets(q).is_some(),
            Fx::CopyForOthers => self.other_targets(q).is_some_and(|t| !t.1.is_empty()),
            Fx::Retarget => self.stack.last().is_some_and(|s| s.ctrl != q) && self.other_targets(q).is_some_and(|t| !t.1.is_empty()),
            _ => false,
        };
        let h = &self.pl[q as usize].hand;
        let mut out: Vec<Action> = (0..h.len()).filter(|&k| self.def(h[k]).copier && self.def(h[k]).r.trig.iter().any(|t| t.fx.iter().any(ok)))
            .map(|k| Action::Cast(From::Hand(k), 1)).collect();
        for k in (0..h.len()).filter(|&k| self.def(h[k]).copier && self.def(h[k]).types & SPELL != 0) {
            let r = &self.def(h[k]).r;
            if r.spell.iter().any(ok) { out.extend([0, 1].map(|x| Action::Cast(From::Hand(k), x))) }
            for (j, m) in r.spree.iter().enumerate() { if m.fx.iter().any(ok) { out.push(Action::Cast(From::Hand(k), 1 << j)) } }
        }
        // --- named3 (flashback, or somebody lets q cast it from there)
        if self.any.named {
            let g = &self.pl[q as usize].gy;
            for k in (0..g.len()).filter(|&k| self.def(g[k]).copier && self.def(g[k]).types & SPELL != 0 && self.def(g[k]).r.spell.iter().any(ok)) { out.extend([0, 1].map(|x| Action::Cast(From::Gy(k), x))) }
        }
        for m in self.bf.iter().filter(|m| m.ctrl == q && !m.blank) {
            for (k, a) in self.def(m.card).r.act.iter().enumerate() { if a.fx.iter().any(ok) { out.push(Action::Ability(m.id, k as u8, 0)) } }
        }
        out.retain(|&a| self.legal(q, a));
        out
    }
    /// The spell on top of the stack is about to resolve: who has a way to copy it may do so. In a pilot's trial only the one
    /// who tries it (`depth` 1), whose hand is known.
    pub(super) fn copy_window(&mut self) {
        let Some(top) = self.stack.last().copied() else { return };
        if self.depth > 1 || self.split_second() { return }
        let mut all = self.opps(top.ctrl);
        if self.depth > 0 { all.clear() }
        all.insert(0, top.ctrl);
        for q in all {
            if self.is_human(q) { self.human_copies(q); continue }
            for _ in 0..4 {
                if self.over || !self.pl[q as usize].alive { return }
                let acts = self.copiers(q);
                let Some(a) = self.best_copy(q, &top, acts) else { break };
                say!(self, " {} in response:", self.name(q));
                self.act(q, a);
            }
        }
    }
    /// The way to copy the spell on top of the stack that gains q something, if one does.
    pub(super) fn best_copy(&self, q: u8, top: &OnStack, acts: Vec<Action>) -> Option<Action> {
        if acts.is_empty() { return None }
        let w = self.weights(q);
        let after = |a: Action| {
            let mut g = self.probe();
            g.act(q, a);
            if g.over { return g.score(q, &w) }
            g.force = g.stack.pop().and_then(|s| s.target);
            g.resolve_spell_inner(top.ctrl, top.card, top.x, false);
            g.force = None;
            g.settle();
            g.score(q, &w)
        };
        let base = after(Action::Pass);
        let best = acts.into_iter().map(|a| (after(a), a)).max_by(|a, b| a.0.total_cmp(&b.0)).unwrap();
        (best.0 > base + 0.05).then_some(best.1)
    }
    /// Radiant Performer: what else the spell on top of the stack could target, if it has exactly one target.
    pub(super) fn other_targets(&self, me: u8) -> Option<(u32, Vec<u32>)> {
        let s = *self.stack.last()?;
        let mut one = None;
        // (`Aim`: the target is chosen by trying)
        let mut aim = None;
        for fx in &self.def(s.card).r.spell {
            let (to, how, n) = match fx {
                Fx::Aim { f, own, may: false, free: false, fx } => {
                    if one.is_some() || aim.is_some() { return None }
                    aim = Some((f, *own, fx));
                    continue;
                }
                Fx::Damage { to: to @ (Sel::AnyTarget | Sel::Target(_)), n, .. } => (to, None, Some(n)),
                Fx::Remove { how, to: to @ Sel::Target(_) } => (to, Some(*how), None),
                _ => continue,
            };
            if one.is_some() || aim.is_some() { return None }
            one = Some((to, how, n));
        }
        // the target its controller chooses
        let mut c = self.ctx(s.ctrl, self.card_view(s.card, s.ctrl));
        c.x = s.x;
        let others = |f: &Filter, first: u32| -> Vec<u32> {
            // --- axonil (what the spell itself allows)
            if self.led_by_heat(me) || self.any.staples { return self.targets_of(f, s.ctrl, &c).into_iter().filter(|&x| x != first).collect() }
            let all = f.anyones(); (0..self.bf.len()).filter(|&i| self.bf[i].id != first && self.targetable(i, me) && self.fits(&all, &self.view(i), me, 0)).map(|i| self.bf[i].id).collect()
        };
        if let Some((f, own, fx)) = aim {
            let first = s.target.or_else(|| self.aim_first(f, own, fx, &c))?;
            return Some((first, others(f, first)));
        }
        let (to, how, n) = one?;
        let first = match how {
            Some(h) => self.pick_removal_target(to, h, &c).map(|i| self.bf[i].id),
            None => self.pick_damage_target(to, self.num(n?, &c), false, &c).map(|t| match t { Target::Player(q) => PLAYER | q as u32, Target::Perm(i) => self.bf[i].id }),
        }?;
        let first = s.target.unwrap_or(first);
        let mut out = match to {
            Sel::Target(f) => others(f, first),
            _ => others(&"creature | planeswalker".to_string().try_into().unwrap(), first),
        };
        if matches!(to, Sel::AnyTarget) {
            out.extend((0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive && (q == me || !self.veiled(q))).map(|q| PLAYER | q as u32));
        }
        out.retain(|&x| x != first);
        Some((first, out))
    }
    /// May this card be cast for free to any effect?
    pub(crate) fn castable_free(&self, p: u8, card: CardId) -> bool { !self.only_sorcery_timing(p) && self.playable_free(p, card) }
    /// The same for a card that p may cast for free later this turn, like a spell from hand.
    pub(super) fn playable_free(&self, p: u8, card: CardId) -> bool {
        let d = self.def(card);
        d.types & LAND == 0 && !d.r.filler && d.cost.x == 0 && !(d.copier && d.types & SPELL != 0) && !d.r.spell.iter().chain(d.r.spree.iter().flat_map(|m| &m.fx)).any(|x| matches!(x, Fx::Counter { .. }))
            && d.r.needs.as_ref().map_or(true, |k| matches!(k, Cond::NoCost) || self.cond(k, &self.ctx(p, self.card_view(card, p))))
            && d.r.equip.as_ref().filter(|q| q.aura.is_some() && !q.grave).map_or(true, |q| self.pick_aura_target(p, q, 0).is_some())
            && !self.ways_to_pay(p, card).is_empty()
    }
    #[cfg(test)]
    pub fn castable_now_free(&self, p: u8, card: CardId) -> bool { self.castable_free(p, card) }
    /// Casts one of these (card, owner) for free, or none; the one cast is taken out. False: none.
    pub(super) fn cast_one(&mut self, p: u8, cards: &mut Vec<(CardId, u8)>, max: i32, after: After) -> bool {
        let mut all: Vec<usize> = (0..cards.len()).filter(|&k| self.def(cards[k].0).mv <= max && self.castable_free(p, cards[k].0)).collect();
        if all.is_empty() || self.over || !self.pl[p as usize].alive { return false }
        all.sort_by_key(|&k| -self.def(cards[k].0).mv);
        if !self.is_human(p) { all.truncate(6) }
        // a trial inside a trial: the most expensive one
        let k = if self.depth >= 2 { 0 } else {
            self.ask_each(p, "Cast which card without paying its mana cost?", None, all.len() + 1, |_, k| or_none(all.get(k).map(|&k| Pick::Card(cards[k].0))), |g, k| if let Some(&k) = all.get(k) { g.cast_free(p, cards[k].0, cards[k].1, after, false, false) })
        };
        let Some(&k) = all.get(k) else { return false };
        let (card, owner) = cards.remove(k);
        self.cast_free(p, card, owner, after, false, false);
        true
    }
    fn to_pile(&mut self, p: u8, cards: Vec<CardId>, pile: Pile) {
        let q = &mut self.pl[p as usize];
        match pile {
            Pile::Hand => q.hand.extend(cards),
            Pile::Graveyard => for k in cards { self.to_gy(p, k) },
            Pile::Exile => q.gone.extend(cards),
            Pile::Bottom => self.to_bottom(p, cards),
        }
    }
    pub(super) fn shuffle_library(&mut self, p: u8) {
        let mut l = std::mem::take(&mut self.pl[p as usize].library);
        self.rng.shuffle(&mut l);
        self.pl[p as usize].library = l;
        self.pl[p as usize].plan = None;
        self.pl[p as usize].known_top = false;
        self.pl[p as usize].stacked.clear();
    }
    /// Cards delve exiles from the graveyard while casting this: what helps least there first.
    pub(super) fn delve_cards(&mut self, p: u8, card: CardId, from: From, x: i32) -> i32 {
        if !self.def(card).r.delve { return 0 }
        let with = self.spell_cost(p, card, from, x).g;
        let gy = std::mem::take(&mut self.pl[p as usize].gy);
        let without = self.spell_cost(p, card, from, x).g;
        self.pl[p as usize].gy = gy;
        (without - with) as i32
    }
    pub(super) fn delve_away(&mut self, p: u8, n: i32) {
        let cheap = |g: &Game, gy: &[CardId]| (0..gy.len()).min_by_key(|&k| { let d = g.def(gy[k]); (d.gy, d.types & SPELL != 0, d.mv) }).unwrap();
        if self.is_human(p) && n > 0 {
            let gy = self.pl[p as usize].gy.clone();
            let hint = |g: &Game| { let mut left = gy.clone(); (0..n).map(|_| left.remove(cheap(g, &left))).collect() };
            for card in self.choose_cards(p, "Delve: exile which cards from your graveyard?", None, &gy, n as usize, n as usize, hint) {
                let z = &mut self.pl[p as usize];
                if let Some(k) = z.gy.iter().position(|&x| x == card) { z.gy.remove(k); z.gone.push(card) }
            }
            say!(self, "    delve exiles {n} cards");
            return;
        }
        for _ in 0..n {
            let gy = &self.pl[p as usize].gy;
            let k = cheap(self, gy);
            let card = self.pl[p as usize].gy.remove(k);
            self.pl[p as usize].gone.push(card);
        }
        if n > 0 { say!(self, "    delve exiles {n} cards") }
    }
    /// Attackers whose player has a planeswalker may go for it instead, if that is worth more than the damage to the player.
    pub(crate) fn aim_at_walkers(&mut self) {
        if self.is_human(self.active) {
            for (a, w) in self.human.as_mut().map(|h| std::mem::take(&mut h.walkers)).unwrap_or_default() {
                let (Some(i), Some(k)) = (self.idx(a), self.idx(w)) else { continue };
                if self.bf[i].attacking != Some(self.guard_of(&self.bf[k])) { continue }
                // --- named
                if self.def(self.bf[k].card).r.alone_at && !self.bf[k].blank && self.bf.iter().any(|m| m.at == w) { continue }
                say!(self, "  {} attacked by {}", self.def(self.bf[k].card).name, self.def(self.bf[i].card).name);
                self.bf[i].at = w;
            }
            return;
        }
        if !self.bf.iter().any(|m| m.types & PLANESWALKER != 0) { return }
        let w = self.weights(self.active);
        let walkers: Vec<u32> = self.bf.iter().filter(|m| m.types & PLANESWALKER != 0 && self.guard_of(m) != self.active && m.court.shun != self.turn && !self.sheathed(m)).map(|m| m.id).collect();
        for id in walkers {
            let i = self.idx(id).unwrap();
            let (q, need) = (self.guard_of(&self.bf[i]), self.bf[i].charge);
            let mut att: Vec<(i32, u32)> = self.bf.iter().filter(|m| m.attacking == Some(q) && m.at == 0 && m.p > 0).map(|m| (m.p, m.id)).collect();
            att.sort();
            let all: i32 = att.iter().map(|a| a.0).sum();
            // --- named (nothing but one creature)
            if self.def(self.bf[i].card).r.alone_at && !self.bf[i].blank && att.len() > 1 { att.drain(..att.len() - 1); }
            // one that is enough alone, else the strongest together
            let mut go: Vec<(i32, u32)> = vec![];
            if let Some(&a) = att.iter().find(|a| a.0 >= need) { go.push(a) } else {
                for &a in att.iter().rev() { if go.iter().map(|a| a.0).sum::<i32>() < need { go.push(a) } }
            }
            let n: i32 = go.iter().map(|a| a.0).sum();
            let l = self.pl[q as usize].life;
            if go.is_empty() || all >= l { continue }
            let root = |l: i32| 3.0 * (l.max(0) as f32).sqrt();
            let gain = if is_battle(self.bf[i].types) { self.siege_gain(i, n) } else { w[q as usize] * self.perm_value(i) * (n.min(need) as f32 / need.max(1) as f32) };
            if gain <= w[q as usize] * (root(l) - root(l - n)) { continue }
            say!(self, "  {} attacked by {}", self.def(self.bf[i].card).name, go.iter().map(|a| self.def(self.bf[self.idx(a.1).unwrap()].card).name.as_str()).collect::<Vec<_>>().join(", "));
            for a in go { let k = self.idx(a.1).unwrap(); self.bf[k].at = id }
        }
    }
    /// Goaded creatures attack if able, and somebody else than whoever goaded them if able.
    pub(crate) fn goaded_attacks(&self, a: &mut Vec<(u32, u8)>) {
        for m in self.bf.iter().filter(|m| m.goaded != 0 && self.can_attack(m)) {
            let free: Vec<u8> = self.opps(self.active).into_iter().filter(|&q| m.goaded >> q & 1 == 0).collect();
            let q = free.iter().copied().find(|&q| a.iter().any(|x| x.1 == q)).or_else(|| free.iter().copied().min_by_key(|&q| self.pl[q as usize].life));
            match (a.iter_mut().find(|x| x.0 == m.id), q) {
                (Some(x), Some(q)) => if m.goaded >> x.1 & 1 == 1 { x.1 = q },
                (None, q) => if let Some(q) = q.or_else(|| self.opps(self.active).first().copied()) { a.push((m.id, q)) },
                _ => {}
            }
        }
    }
    /// Surge to Victory: creatures that dealt combat damage to a player each cast a copy of the exiled card.
    pub(super) fn surge_hits(&mut self, hits: &[(View, u8)]) {
        // many casts for each attack that is tried: then without trials of their own
        let depth = self.depth;
        if depth > 0 { self.depth = depth.max(3) }
        for (v, _) in hits {
            for card in self.pl[v.ctrl as usize].surge.clone() {
                if self.over || !self.pl[v.ctrl as usize].alive { break }
                self.cast_one(v.ctrl, &mut vec![(card, v.ctrl)], 99, After::Nowhere);
                self.settle();
            }
        }
        self.depth = depth;
    }
    /// The colour with the most to cast in it, for mana of any one colour.
    fn best_color(&mut self, p: u8, n: i32) -> usize {
        let q = &self.pl[p as usize];
        let cards: Vec<(CardId, From)> = q.hand.iter().enumerate().map(|(i, &c)| (c, From::Hand(i))).chain(q.exile.iter().enumerate().map(|(i, e)| (e.card, From::Exile(i)))).collect();
        let mut best = (-1, 0);
        let id = self.deck(p).colors;
        for k in (0..5).filter(|&k| id >> k & 1 == 1) {
            self.pl[p as usize].pool[k] += n;
            let v: i32 = cards.iter().filter(|(c, f)| self.def(*c).types & LAND == 0 && self.can_pay(p, &self.spell_cost(p, *c, *f, 1), Some(&self.card_view(*c, p)), 0)).map(|(c, _)| self.def(*c).mv).sum();
            self.pl[p as usize].pool[k] -= n;
            if v > best.0 { best = (v, k) }
        }
        best.1
    }
    pub(super) fn add_mana(&mut self, p: u8, n: i32, col: char, spells: bool, stays: bool) {
        let k = if col == '*' && !self.is_human(p) { self.best_color(p, n) } else if col == '*' { self.ask_by(p, "Mana of which colour?", None, 5, |_, k| Pick::Text(COLOUR_NAMES[k].into()), |g| g.probe().best_color(p, n)) } else { COLORS.iter().position(|x| *x == col).unwrap_or(5) };
        say!(self, "    adds {n} {}", if k == 5 { 'C' } else { COLORS[k] });
        let q = &mut self.pl[p as usize];
        if spells { q.pool_spells += n; return }
        q.pool[k] += n;
        if stays { q.pool_stays += n }
    }
    /// Base power and toughness now, without what lasts until end of turn.
    pub(super) fn base_pt(&self, i: usize) -> [i32; 2] {
        let d = self.def(self.bf[i].card);
        if let Some(([p, t], _)) = self.bf[i].imprint { return [p, t] }
        d.r.pt.as_ref().map_or([d.p, d.t], |k| { let k = self.num(k, &self.ctx(self.bf[i].ctrl, self.view(i))); [k, k] })
    }

    pub(super) fn apply_spells(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::CopySpell { f, common } => {
                let s = match f {
                    None => Some((c.it.card, c.n)),
                    Some(f) => self.waiting(f, me).map(|s| (s.card, s.x)),
                };
                let Some((card, x)) = s else { return };
                // "may": with few cards left, drawing twice can be deadly
                let no = f.is_none() && self.pl[me as usize].library.len() < 15 && self.ask_each(me, "Copy it?", Some(card), 2, |_, k| yes_no(k), |g, k| if k == 0 { g.copy_spell(me, card, x) }) == 1;
                // a copy of a spell that copies or redirects is about the spell under it
                let own = if f.is_some() && self.def(card).copier { self.stack.pop() } else { None };
                let new = self.next_id;
                if !no { self.copy_spell(me, card, x) }
                // --- named3
                if *common { for m in self.bf.iter_mut().filter(|m| m.id >= new && m.card == card) { m.common = true } }
                self.stack.extend(own);
            }
            Fx::CopyForOthers => {
                let (Some((first, all)), Some(s)) = (self.other_targets(me), self.stack.last().copied()) else { return };
                self.stack.last_mut().unwrap().target = Some(first);
                for id in all {
                    if id & PLAYER == 0 && self.idx(id).is_none() { continue }
                    self.force = Some(id);
                    self.copy_spell(me, s.card, s.x);
                    self.force = None;
                }
            }
            Fx::CastTop { n, f, mv, all, keep, rest } => {
                let (n, mv) = (self.num(n, c), self.num(mv, c));
                let mut seen: Vec<(CardId, u8)> = (0..n).filter_map(|_| self.pop_top(me)).map(|k| (k, me)).collect();
                if self.log.is_some() && !seen.is_empty() { say!(self, "    reveals {}", seen.iter().map(|x| self.def(x.0).name.as_str()).collect::<Vec<_>>().join(", ")) }
                let (mut good, other): (Vec<_>, Vec<_>) = seen.drain(..).partition(|x| self.fits(f, &self.card_view(x.0, me), me, 0));
                while self.cast_one(me, &mut good, mv, After::Graveyard) && *all {}
                self.to_pile(me, good.into_iter().map(|x| x.0).collect(), *keep);
                self.to_pile(me, other.into_iter().map(|x| x.0).collect(), *rest);
            }
            Fx::CastUntil { f, who, shuffle, keep } => for q in self.players(who, c) {
                if *shuffle { self.shuffle_library(q) }
                let mut rest = vec![];
                while let Some(card) = self.pop_top(q) {
                    if !self.fits(f, &self.card_view(card, q), me, 0) { rest.push(card); continue }
                    say!(self, "    finds {}", self.def(card).name);
                    let mut one = vec![(card, q)];
                    self.cast_one(me, &mut one, 99, After::Graveyard);
                    self.to_pile(q, one.into_iter().map(|x| x.0).collect(), *keep);
                    break;
                }
                self.to_bottom(q, rest);
            },
            Fx::CastEachTop => {
                let mut all = vec![];
                for q in std::iter::once(me).chain(self.opps(me)) { if let Some(k) = self.pop_top(q) { all.push((k, q)) } }
                say!(self, "    exiles {}", all.iter().map(|x| self.def(x.0).name.as_str()).collect::<Vec<_>>().join(", "));
                while self.cast_one(me, &mut all, 99, After::Graveyard) {}
                for (k, q) in all { self.pl[q as usize].gone.push(k) }
            }
            Fx::CastFromGraves { f } => for q in self.opps(me) {
                // the cards stay where they are until one is chosen
                let gy = &self.pl[q as usize].gy;
                let mut all: Vec<(CardId, u8)> = gy.iter().filter(|&&k| self.fits(f, &self.card_view(k, q), me, 0)).map(|&k| (k, q)).collect();
                all.sort();
                all.dedup();
                let before = all.clone();
                // taken out first, so that a trial doesn't see it in both places
                for x in &before { let g = &mut self.pl[q as usize].gy; let k = g.iter().position(|y| *y == x.0).unwrap(); g.remove(k); }
                self.place = Some(Place::Graveyard);
                self.cast_one(me, &mut all, 99, After::Exile);
                self.place = None;
                self.pl[q as usize].gy.extend(all.into_iter().map(|x| x.0));
            },
            Fx::CastCopyRandom { f } => {
                let all = self.players(&Sel::Players, c);
                let q = all[self.rng.below(all.len())];
                let gy = &self.pl[q as usize].gy;
                let mut cards: Vec<usize> = (0..gy.len()).filter(|&k| self.fits(f, &self.card_view(gy[k], q), me, 0)).collect();
                if cards.is_empty() { return }
                cards.sort_by_key(|&k| if q == me { -self.def(gy[k]).mv } else { self.def(gy[k]).mv });
                if !self.is_human(q) { cards.truncate(5) }
                let go = |g: &mut Game, k: usize| {
                    let card = g.pl[q as usize].gy.remove(k);
                    g.pl[q as usize].gone.push(card);
                    say!(g, "    {} exiles {}", g.name(q), g.def(card).name);
                    g.cast_one(me, &mut vec![(card, me)], 99, After::Nowhere);
                };
                // an opponent gives the cheapest
                let show = |g: &Game, k: usize| Pick::Card(g.pl[q as usize].gy[cards[k]]);
                let k = self.ask_by(q, "Exile which card from your graveyard? A copy of it is cast", Some(c.src.card), cards.len(), show, |g| if q == me { g.try_each(me, cards.len().min(16), |g, k| go(g, cards[k])) } else { 0 });
                go(self, cards[k]);
            }
            Fx::Surge { f } => {
                let gy = self.pl[me as usize].gy.clone();
                let ok = |g: &Game, k: CardId| g.fits(f, &g.card_view(k, me), me, 0);
                let best = |g: &Game| (0..gy.len()).filter(|&k| ok(g, gy[k])).max_by_key(|&k| (g.def(gy[k]).mv, !g.def(gy[k]).hold));
                let Some(k) = self.choose_seen(me, "Exile which card from your graveyard, to copy it with each hit?", Some(c.src.card), false, &gy, ok, best) else { return };
                let card = self.pl[me as usize].gy.remove(k);
                say!(self, "    exiles {}", self.def(card).name);
                let n = self.def(card).mv;
                self.pl[me as usize].gone.push(card);
                self.pl[me as usize].surge.push(card);
                for m in self.bf.iter_mut().filter(|m| m.ctrl == me && m.types & CREATURE != 0) { m.tp += n }
            }
            Fx::SacCastHidden => {
                let Some(card) = self.idx(c.src.id).filter(|&i| self.sacrificable(i)).and_then(|i| self.bf[i].hidden) else { return };
                if !self.castable_free(me, card) { return }
                let go = |g: &mut Game, k: usize| if let (0, Some(i)) = (k, g.idx(c.src.id)) {
                    let owner = g.bf[i].hid_of;
                    g.bf[i].hidden = None;
                    g.leave(i, How::Sacrifice);
                    g.cast_free(me, card, owner, After::Graveyard, false, false);
                };
                let title = self.titled(me, || format!("Sacrifice it to cast {}?", self.def(card).name));
                let k = self.ask_each(me, &title, Some(c.src.card), 2, |_, k| yes_no(k), go);
                go(self, k);
            }
            Fx::CastFromHand { mv } => {
                let mv = self.num(mv, c);
                let h = &self.pl[me as usize].hand;
                let mut all: Vec<usize> = (0..h.len()).filter(|&k| self.def(h[k]).mv <= mv && self.castable_free(me, h[k])).collect();
                all.sort_by_key(|&k| -self.def(h[k]).mv);
                let go = |g: &mut Game, k: usize| if let Some(&k) = all.get(k) {
                    let card = g.pl[me as usize].hand.remove(k);
                    g.cast_free(me, card, me, After::Graveyard, true, false);
                };
                let k = self.ask_each(me, "Cast which card without paying its mana cost?", Some(c.src.card), all.len() + 1, |g, k| or_none(all.get(k).map(|&k| Pick::Hand(g.pl[me as usize].hand[k]))), go);
                go(self, k);
            }
            Fx::Suspend { .. } => {} // in `act`
            Fx::Goad => {
                let mut all: Vec<(i32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl != me && self.bf[i].types & CREATURE != 0 && self.targetable(i, me))
                    .map(|i| (-self.bf[i].p, self.bf[i].id)).collect();
                all.sort();
                if !self.is_human(me) { all.truncate(5) }
                let k = self.ask_each(me, "Goad which creature?", Some(c.src.card), all.len(), |_, k| Pick::Perm(all[k].1), |g, k| if let Some(i) = g.idx(all[k].1) { (g.bf[i].goad, g.bf[i].goaded) = (Some(me), g.bf[i].goaded | 1 << me) });
                let Some(i) = all.get(k).and_then(|x| self.idx(x.1)) else { return };
                say!(self, "    goads {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                if let Some(i) = self.targeted(i, me) { (self.bf[i].goad, self.bf[i].goaded) = (Some(me), self.bf[i].goaded | 1 << me) }
            }
            // --- xyris and ivy (one target, chosen as it was cast)
            Fx::BasePt { pt, it: true } => if let Some(i) = self.idx(c.it.id) {
                say!(self, "    {} is {}/{}", self.def(self.bf[i].card).name, pt[0], pt[1]);
                self.bf[i].sized = Some((*pt, self.next_id));
            },
            Fx::BasePt { pt, .. } => {
                // the creature that gains most, first among those that attack or still can
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| (g.bf[i].ctrl == me || g.is_human(me) && g.targetable(i, me)) && g.bf[i].types & CREATURE != 0 && g.bf[i].tset == [0, 0]).collect::<Vec<_>>();
                let title = self.titled(me, || format!("Which creature becomes {}/{}?", pt[0], pt[1]));
                let best = self.choose_perm(me, &title, Some(c.src.card), false, of, |g| {
                    let main = g.active == me && g.phase == Phase::Main1;
                    of(g).into_iter().max_by_key(|&i| {
                        let (m, b) = (&g.bf[i], g.base_pt(i));
                        let gain = pt[0] - b[0];
                        (m.ctrl == me, gain > 0, m.attacking.is_some() || (main && g.can_attack(m)), gain, g.bf[i].kw & (FLYING | TRAMPLE | UNBLOCKABLE) != 0)
                    })
                });
                let Some(i) = best else { return };
                let b = self.base_pt(i);
                if b[0] >= pt[0] && !self.is_human(me) { return }
                say!(self, "    {} is {}/{}", self.def(self.bf[i].card).name, pt[0], pt[1]);
                (self.bf[i].tset, self.bf[i].sized) = ([pt[0] - b[0], pt[1] - b[1]], None);
            }
            Fx::GiveAway => {
                let o = self.opps(me);
                let go = |g: &mut Game, k: usize| if let Some(i) = g.idx(c.src.id) {
                    (g.bf[i].ctrl, g.bf[i].sick, g.bf[i].attacking) = (o[k], true, None);
                    if !g.bf[i].claims.is_empty() { g.bf[i].claims.push((o[k], false)) }
                };
                let k = self.ask_each(me, "Which opponent gets it?", Some(c.src.card), o.len(), |_, k| Pick::Player(o[k]), go);
                if o.is_empty() { return }
                say!(self, "    {} gets {}", self.name(o[k]), self.def(c.src.card).name);
                go(self, k);
            }
            Fx::RegrowRandom { f } => {
                let gy = &self.pl[me as usize].gy;
                let all: Vec<usize> = (0..gy.len()).filter(|&k| self.fits(f, &self.card_view(gy[k], me), me, 0)).collect();
                if all.is_empty() { return }
                let k = all[self.rng.below(all.len())];
                let card = self.pl[me as usize].gy.remove(k);
                say!(self, "    returns {} to hand", self.def(card).name);
                self.pl[me as usize].hand.push(card);
            }
            Fx::PutBack { n } => for _ in 0..*n {
                let Some(k) = self.choose_hand(me, "Put which card on top of your library?", Some(c.src.card), false, |_, _| true, |g| g.worst_card(me)) else { break };
                let mut card = vec![self.pl[me as usize].hand.remove(k)];
                self.call_home(me, &mut card);
                if card.is_empty() { continue }
                self.pl[me as usize].library.append(&mut card);
                self.pl[me as usize].known_top = true;
            },
            Fx::Arrange { n } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                seen.sort_by(|&a, &b| self.want(me, a).total_cmp(&self.want(me, b)));
                let good = seen.last().is_some_and(|&k| self.want(me, k) >= 1.3);
                if self.is_human(me) {
                    let about = Some(c.src.card);
                    let all: Vec<CardId> = seen.iter().rev().copied().collect();
                    // the cards on the table first, then what to do with them
                    let keep = self.ask_by(me, "Keep these cards on top, or shuffle?", about, 2, |g, k| Pick::Text(if k == 0 { format!("Keep: {}", all.iter().map(|&k| g.def(k).name.as_str()).collect::<Vec<_>>().join(", ")) } else { "Shuffle".into() }), |_| !good as usize) == 0;
                    let mut all = all;
                    if keep { self.order_top(me, about, &mut all) }
                    self.pl[me as usize].library.extend(all.into_iter().rev());
                    if keep { self.pl[me as usize].known_top = true } else { self.shuffle_library(me) }
                    return;
                }
                self.pl[me as usize].library.extend(seen);
                if good { self.pl[me as usize].known_top = true } else { self.shuffle_library(me) }
            }
            Fx::Take { n, take, f, think } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                for _ in 0..*take {
                    let best = |g: &Game| if *think {
                        let ok: Vec<usize> = (0..seen.len()).filter(|&k| g.fits(f, &g.card_view(seen[k], me), me, 0)).collect();
                        let cards: Vec<CardId> = ok.iter().map(|&k| seen[k]).collect();
                        g.pick_card(me, &cards).map(|b| ok[b.0])
                    } else { (0..seen.len()).filter(|&k| g.fits(f, &g.card_view(seen[k], me), me, 0)).max_by(|&a, &b| g.want(me, seen[a]).total_cmp(&g.want(me, seen[b]))) };
                    let may = self.is_human(me) && self.optional(c, "put");
                    let k = self.choose_seen(me, "Put which of these cards into your hand?", Some(c.src.card), may, &seen, |g, k| g.fits(f, &g.card_view(k, me), me, 0), best);
                    let Some(k) = k else { break };
                    let card = seen.remove(k);
                    say!(self, "    finds {}", self.def(card).name);
                    self.pl[me as usize].hand.push(card);
                }
                self.to_bottom(me, seen);
            }
            Fx::SplitTop => {
                let seen: Vec<CardId> = (0..3).filter_map(|_| self.pop_top(me)).collect();
                // to hand, exiled, on the bottom
                const WAYS: [[usize; 3]; 6] = [[0, 1, 2], [0, 2, 1], [1, 0, 2], [1, 2, 0], [2, 0, 1], [2, 1, 0]];
                let go = |g: &mut Game, k: usize| {
                    let [h, e, b] = WAYS[k];
                    if let Some(&x) = seen.get(h) { g.pl[me as usize].hand.push(x); say!(g, "    finds {}", g.def(x).name) }
                    if let Some(&x) = seen.get(e) {
                        say!(g, "    exiles {} (playable)", g.def(x).name);
                        g.pl[me as usize].exile.push(Playable { card: x, until: g.turn, burn: 0, free: false, owner: me, any: false, by: 0 });
                    }
                    if let Some(&x) = seen.get(b) { g.to_bottom(me, vec![x]) }
                };
                let show = |g: &Game, k: usize| {
                    let [h, e, b] = WAYS[k].map(|x| seen.get(x).map_or("-", |&x| g.def(x).name.as_str()));
                    Pick::Text(format!("{h} to your hand, {e} exiled (playable this turn), {b} to the bottom"))
                };
                let k = self.ask_each(me, "What becomes of these cards?", Some(c.src.card), 6, show, go);
                go(self, k);
            }
            Fx::DiscardBolt { to } => {
                // the worst card first
                let h = &self.pl[me as usize].hand;
                let mut all: Vec<usize> = (0..h.len()).collect();
                all.sort_by(|&a, &b| self.want(me, h[a]).total_cmp(&self.want(me, h[b])).then(h[a].cmp(&h[b])));
                all.dedup_by_key(|k| h[*k]);
                let (src, used) = (c.src, &c.used);
                let go = |g: &mut Game, k: usize| {
                    let card = all.get(k).map(|&k| g.pl[me as usize].hand.remove(k));
                    if let Some(card) = card {
                        say!(g, "    {} discards {}", g.name(me), g.def(card).name);
                        g.to_gy(me, card);
                        g.discarded(me, card);
                    }
                    g.draw(me, 1);
                    let n = card.map_or(0, |k| if g.def(k).types & LAND != 0 { 0 } else { g.def(k).mv });
                    let mut c = g.ctx(me, src);
                    c.used.extend(used);
                    if let (true, Some(Target::Perm(i))) = (n > 0, if n > 0 { g.aim_damage(to, n, false, &c) } else { None }) {
                        say!(g, "    {n} damage to {} ({})", g.def(g.bf[i].card).name, g.name(g.bf[i].ctrl));
                        if let Some(i) = g.targeted(i, me) { g.dmg_perm(i, n, &src) }
                    }
                };
                let k = if self.depth >= 2 || (self.depth > 0 && self.phase == Phase::Combat) { 0 } else { self.ask_each(me, "Discard which card?", Some(src.card), all.len(), |g, k| Pick::Hand(g.pl[me as usize].hand[all[k]]), go) };
                go(self, k);
            }
            Fx::RemoveMany { how, f, n } => {
                let w = self.weights(me);
                let mut all: Vec<(bool, f32, u32)> = (0..self.bf.len()).filter(|&i| self.targetable(i, me) && self.fits(f, &self.view(i), me, c.src.id)).map(|i| {
                    let mine = !self.unwanted(i, me);
                    (mine, if mine { self.perm_value(i) } else { -self.riddance(i, me, &w) }, self.bf[i].id)
                }).collect();
                all.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
                let mut ids = vec![];
                let all: Vec<u32> = all.into_iter().map(|x| x.2).collect();
                let optional = self.is_human(me) && self.optional(c, how_words(*how).split(' ').next().unwrap_or("").to_lowercase().as_str());
                let title = self.titled(me, || format!("{}: which permanents? ({}{n})", how_words(*how), if optional { "up to " } else { "" }));
                let least = if optional { 0 } else { *n as usize };
                for id in self.choose_perms(me, &title, Some(c.src.card), |_| all.clone(), least, *n as usize, |_| all.iter().copied().take(*n as usize).collect()) {
                    if let Some(i) = self.idx(id).and_then(|i| self.targeted(i, me)) { ids.push(self.bf[i].id) }
                }
                self.leave_together(&ids, *how);
            }
            Fx::TokenX { name, n } => {
                let n = self.num(n, c);
                say!(self, "    {} makes a {name} {n}/{n}", self.name(me));
                let id = self.enter(self.db.index[name], me, me, 0, false, false, None);
                if let Some(i) = self.idx(id) { self.bf[i].imprint = Some(([n, n], 0)) }
            }
            Fx::Loot { n } => {
                let title = self.titled(me, || format!("Discard up to {n} cards, then draw as many"));
                let k = self.may_discard(me, &title, Some(c.src.card), *n as usize, 1);
                self.draw(me, k);
            }
            Fx::EmblemGraveyard => (self.pl[me as usize].emblem, self.pl[me as usize].gy_cards) = (true, true),
            _ => unreachable!(),
        }
    }
}
