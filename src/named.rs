//! Rules of cards that are mapped by name, in the order of how much they are played (what `any.named` looks for): what entered or died together, whatever
//! becomes untapped, creatures that have to attack somebody else, borrowed activated abilities, mana of any colour, what a counterspell sets off, and effects
//! of a card or two. The entries are in data/cards/common.json. A child module of game.rs.
use super::*;
use crate::human::{yes_no, Pick};
use crate::say;

/// What these rules remember.
#[derive(Clone, Default)]
pub(crate) struct State {
    /// what has entered, died or gone from a library into a graveyard this turn, and when (`wave`: what happens at once has the same number)
    pub(super) log: Vec<(Ev, View, u32)>,
    pub(super) wave: u32,
    /// whose opponents' creatures have to attack somebody else, until that player's next turn (Kardur)
    furies: Vec<u8>,
    /// who loses at the end of an extra turn, and whether it has begun
    last: Vec<(u8, bool)>,
    /// the mana spent on the last spell that was cast
    pub(super) spent: i32,
    /// this proliferating is one of several
    pub(super) again: bool,
    /// (worked out by `refresh`) who may spend mana as though it were of any colour: 1 for everything, 2 for abilities of their creatures
    dyes: [u8; 8],
}
impl State {
    pub(super) fn last_begins(&mut self, p: u8) { if let Some(x) = self.last.iter_mut().rev().find(|x| x.0 == p && !x.1) { x.1 = true } }
    pub(super) fn last_skipped(&mut self, p: u8) { if let Some(k) = self.last.iter().rposition(|x| x.0 == p && !x.1) { self.last.remove(k); } }
}
static LOSE: Fx = Fx::LoseGame;

impl Game {
    // ---- what is looked for
    /// For the pilot: what these rules are worth to p (ice that is gone from Dark Depths).
    pub(crate) fn named_value(&self, p: u8) -> f32 {
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| { let r = &self.def(m.card).r; if r.thaw == 0.0 { 0.0 } else { let n = match &r.charges { Some(Num::Lit(n)) => *n, _ => 0 }; r.thaw * (n - m.charge).clamp(0, n) as f32 } }).sum()
    }
    /// The condition of a rule of this permanent holds, or it has none.
    pub(super) fn holds_for(&self, m: &Perm, k: &Option<Cond>) -> bool {
        k.as_ref().is_none_or(|k| self.idx(m.id).is_some_and(|i| self.cond(k, &self.ctx(m.ctrl, self.view(i)))))
    }
    /// A turn of p's begins.
    pub(super) fn named_turn(&mut self, p: u8) {
        self.named.log.clear();
        self.named.furies.retain(|&q| q != p);
        for m in &mut self.bf { if m.quiet { (m.quiet, m.stilled) = (false, false) } }
    }
    /// The creatures of the active player attack whoever else has made them (508.1d: goaded is what comes nearest, and has the same rules).
    pub(super) fn rampage(&mut self) {
        let p = self.active;
        for q in self.named.furies.clone().into_iter().filter(|&q| q != p && self.pl[q as usize].alive) {
            for m in self.bf.iter_mut().filter(|m| m.ctrl == p && m.types & CREATURE != 0) { m.goaded |= 1 << q }
        }
    }
    /// The last part of `refresh` for these rules.
    pub(super) fn refresh_named(&mut self) {
        if !self.any.ivy { for m in &mut self.bf { m.stilled = m.quiet } }
        self.named.dyes = [0; 8];
        for k in 0..self.bf.len() {
            if self.bf[k].blank { continue }
            let (r, p, id) = (&self.def(self.bf[k].card).r, self.bf[k].ctrl, self.bf[k].id);
            if !r.dyes.is_empty() { self.named.dyes[p as usize & 7] |= if r.dyes == "all" { 1 } else { 2 } }
            if let Some((f, c)) = &r.prot_all {
                let c = COLORS.iter().enumerate().filter(|(_, x)| c.contains(**x)).fold(0, |a, (i, _)| a | 1u8 << i);
                for i in 0..self.bf.len() { if self.fits_at(f, i, p, id) { self.bf[i].aprot |= c } }
            }
            if let Some(f) = &r.twins_bonus {
                for i in 0..self.bf.len() {
                    if self.bf[i].types & CREATURE == 0 || !self.fits_at(f, i, p, id) { continue }
                    let n = (0..self.bf.len()).filter(|&j| j != i && self.bf[j].ctrl == self.bf[i].ctrl && self.bf[j].types & CREATURE != 0 && (self.bf[j].card == self.bf[i].card || self.any.ivy && self.same_name(self.bf[j].card, self.bf[i].card))).count() as i32;
                    self.bf[i].p += n;
                    self.bf[i].t += n;
                }
            }
        }
    }
    /// What this costs somebody who may spend mana as though it were mana of any colour ({C} stays what it is).
    pub(super) fn dyed(&self, p: u8, cost: &Cost, spell: Option<&View>) -> Option<Cost> {
        if !self.any.named { return None }
        let k = self.named.dyes[p as usize & 7];
        if k == 0 || k & 1 == 0 && !spell.is_some_and(|v| v.id != 0 && v.ctrl == p && v.types & CREATURE != 0) { return None }
        let n: u8 = cost.c.iter().sum();
        if n == 0 && (cost.h.1 == 0 || cost.h.0 == 32) { return None }
        Some(Cost { c: [0; 5], g: cost.g.saturating_add(n), h: if cost.h.0 == 32 { cost.h } else { (cost.h.0 | 63, cost.h.1) }, ..*cost })
    }
    /// How much less p's spell costs by `Rules::less_also`.
    pub(super) fn less_also(&self, p: u8, v: &View) -> i32 {
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).flat_map(|m| self.def(m.card).r.less_also.iter().map(move |l| (m, l))).filter(|(m, l)| self.fits(&l.f, v, p, m.id)).map(|(_, l)| self.num(&l.n, &self.ctx(p, *v))).sum()
    }
    pub(super) fn hand_less(&self, p: u8) -> usize {
        if !self.any.named { return 0 }
        self.bf.iter().filter(|m| m.ctrl != p && !m.blank).map(|m| self.def(m.card).r.hand_less.max(0) as usize).sum()
    }
    pub(super) fn mills_more(&self, p: u8) -> i32 { self.bf.iter().filter(|m| m.ctrl != p && !m.blank).map(|m| self.def(m.card).r.mill_more).sum() }
    /// A spell of p's was countered by something of `by`'s.
    pub(super) fn foiled(&mut self, by: u8, p: u8) {
        if by == p { return }
        let v = self.plain_view(self.deck(by).commander, by);
        self.emit(Ev::Foils, v, by);
    }
    /// The permanent at i has become a target: an illusion is sacrificed.
    pub(super) fn shatters(&mut self, i: usize) -> bool {
        if !self.bf[i].shapes.iter().any(|s| s.frail) || self.bf[i].blank || !self.sacrificable(i) { return false }
        say!(self, "    {} became a target and is sacrificed", self.def(self.bf[i].card).name);
        self.leave(i, How::Sacrifice);
        true
    }
    /// A copy that has kept what its own card says about the legend rule (Sakashima).
    pub(super) fn keeps_many(&self, i: usize) -> bool {
        self.bf.iter().any(|m| m.ctrl == self.bf[i].ctrl && !m.blank && m.orig.is_some_and(|o| { let r = &self.def(o).r; r.keeps_many && r.many.as_ref().is_some_and(|f| self.fits_at(f, i, m.ctrl, m.id)) }))
    }
    /// Triggers for everything that has become untapped.
    pub(super) fn woken(&mut self) {
        let up: Vec<(View, u8, u8)> = (0..self.bf.len()).filter(|&i| self.bf[i].woke > 0).map(|i| (self.view(i), self.bf[i].ctrl, self.bf[i].woke)).collect();
        for m in &mut self.bf { m.woke = 0 }
        for (v, q, n) in up { for _ in 0..n { self.emit(Ev::Woke, v, q) } }
    }

    // ---- borrowed abilities
    /// The cards whose activated abilities the permanent at i has besides its own (Marvin).
    fn others_cards(&self, i: usize) -> Vec<CardId> {
        let m = &self.bf[i];
        let Some(f) = self.def(m.card).r.apes.as_ref().filter(|_| !m.blank) else { return vec![] };
        let mut out: Vec<CardId> = (0..self.bf.len()).filter(|&j| j != i && !self.bf[j].blank && self.bf[j].card != m.card && self.fits_at(f, j, m.ctrl, m.id)).map(|j| self.bf[j].card).collect();
        out.sort();
        out.dedup();
        out
    }
    pub(super) fn aped(&self, i: usize) -> Vec<(CardId, &'static Act)> {
        self.others_cards(i).into_iter().filter(|&k| self.def(k).r.apes.is_none()).flat_map(|k| self.def(k).r.act.iter().filter(|a| a.zone == Zone::Battlefield && a.loyalty.is_none()).map(move |a| (k, a))).collect()
    }
    /// The best plain mana ability among the borrowed ones.
    pub(super) fn borrowed_mana(&self, i: usize) -> Option<&'static ManaAb> {
        let own = self.def(self.bf[i].card);
        let mut of = if own.r.mana_too && own.r.apes.is_some() { self.others_cards(i) } else { vec![] };
        for m in self.bf.iter().filter(|m| !m.blank && !m.kept.is_empty()) {
            let r = &self.def(m.card).r;
            if r.mana_too && r.lend_kept.as_ref().is_some_and(|f| self.fits_at(f, i, m.ctrl, m.id)) { of.extend(m.kept.iter().map(|k| k.0).filter(|&k| self.def(k).types & CREATURE != 0)) }
        }
        let plain = |a: &&ManaAb| !(a.sac || a.feed || a.exert || a.abil_only || a.taps_creature || a.per_charge || a.wears || a.wanes || a.minus || a.each) && a.filter.is_none() && a.burst.is_none() && a.count.is_none() && a.per.is_none() && a.cond.is_none() && a.among.is_none()
            && a.toll == 0 && a.energy == 0 && a.charge == 0 && a.fee == 0 && a.life == 0 && a.mill == 0 && a.only.is_none() && !["opp", "own", "lands", "fallen", "devotion", "H"].contains(&a.c.as_str());
        of.into_iter().flat_map(|k| self.def(k).r.mana.iter()).filter(plain).max_by_key(|a| (a.n, a.c == "any", a.c.len()))
    }

    // ---- numbers
    /// When it happened that `it` entered (died, was milled).
    fn wave_of(&self, ev: Ev, it: &View) -> Option<u32> {
        self.named.log.iter().rev().find(|(e, v, _)| *e == ev && if it.id != 0 { v.id == it.id } else { v.card == it.card }).map(|x| x.2)
    }
    fn together(&self, ev: Ev, f: &Filter, c: &Ctx) -> Vec<View> {
        let Some(w) = self.wave_of(ev, &c.it) else { return vec![] };
        self.named.log.iter().filter(|(e, v, k)| *e == ev && *k == w && self.fits(f, v, c.ctrl, c.src.id)).map(|x| x.1).collect()
    }
    pub(super) fn named_num(&self, n: &Num, c: &Ctx) -> i32 {
        match n {
            Num::Came(ev, power, f) => { let v = self.together(*ev, f, c); if *power { v.iter().map(|v| v.p).sum::<i32>().max(0) } else { v.len() as i32 } }
            Num::BeforePast(f) => {
                let casts: Vec<&View> = self.past.iter().filter(|(e, v)| *e == Ev::Cast && v.ctrl == c.ctrl).map(|x| &x.1).collect();
                let end = casts.iter().rposition(|v| v.card == c.it.card).unwrap_or(casts.len());
                casts[..end].iter().filter(|v| self.fits(f, v, c.ctrl, c.src.id)).count() as i32
            }
            Num::Spent => if self.unpaid { 0 } else { self.named.spent },
            _ => 0,
        }
    }
    /// The end step of p's turn: that was the last one (Final Fortune).
    pub(super) fn last_ends(&mut self, p: u8) {
        let Some(k) = self.named.last.iter().position(|x| *x == (p, true)) else { return };
        self.named.last.remove(k);
        let mut c = self.ctx(p, self.plain_view(self.deck(p).commander, p));
        self.apply(&LOSE, &mut c);
    }

    // ---- effects
    pub(super) fn apply_named(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let (me, about) = (c.ctrl, Some(c.src.card));
        match fx {
            Fx::Rampage => {
                self.named.furies.push(me);
                for m in self.bf.iter_mut().filter(|m| m.ctrl != me && m.types & CREATURE != 0) { m.goaded |= 1 << me }
                say!(self, "    until {}'s next turn everybody else's creatures attack, and somebody else if they can", self.name(me));
            }
            Fx::TapOr { fx } => {
                let q = c.that;
                let Some(i) = self.idx(c.it.id).filter(|&i| !self.bf[i].tapped) else { return self.run(fx, c) };
                let title = format!("Tap {}?", self.def(self.bf[i].card).name);
                // (what makes mana in its own turn and a big blocker stay untapped; no trial: whole crowds enter at once)
                let (m, own) = (&self.bf[i], self.active == q);
                let stays = own && self.def(m.card).makes_mana() && !(m.types & CREATURE != 0 && m.sick) || m.types & CREATURE != 0 && m.p + m.t >= 8 && !own;
                if self.choose_may(q, &title, about, |_| !stays) {
                    say!(self, "    {} taps {}", self.name(q), self.def(c.it.card).name);
                    self.bf[i].tapped = true;
                } else { self.run(fx, c) }
            }
            Fx::PayUpTo { most, fx } => {
                let most = self.num(most, c).clamp(0, 99);
                let pay = |k: i32| Cost { g: k as u8, ..Cost::default() };
                let n = (1..=most).take_while(|&k| self.can_pay(me, &pay(k), None, 0)).last().unwrap_or(0);
                if n == 0 { return }
                let (that, it, src, amount) = (c.that, c.it, c.src, c.n);
                let of: Vec<i32> = (0..=n).collect();
                let k = self.choose_number(me, "Pay how much for X?", about, &of, |g| n as usize * g.try_each(me, 2, |g, k| if k == 1 { g.pay(me, &pay(n), None, 0); let mut c = Ctx { that, it, n: amount, x: n, ..g.ctx(me, src) }; g.run(fx, &mut c) })) as i32;
                if k == 0 { return }
                self.pay(me, &pay(k), None, 0);
                say!(self, "    {} pays {k}", self.name(me));
                c.x = k;
                self.run(fx, c);
            }
            Fx::Nauseam => loop {
                let q = &self.pl[me as usize];
                if q.library.is_empty() || self.over || !q.alive { return }
                // (what the pilot has left has to outlive the dearest card of the deck and the next round of attacks)
                let dear = q.library.iter().map(|&k| self.def(k).mv).max().unwrap_or(0);
                let go = q.life > dear + 14 && q.library.len() > 12 && q.hand.len() < 14;
                if !self.choose_may(me, "Reveal another card, put it into your hand and lose life equal to its mana value?", about, |_| go) { return }
                let Some(k) = self.pop_top(me) else { return };
                let n = self.def(k).mv;
                say!(self, "    reveals {}: {n} life", self.def(k).name);
                self.pl[me as usize].hand.push(k);
                self.lose_life(me, n);
                if self.pl[me as usize].life <= 0 && !self.has(me, |r| r.cant_lose) { return }
            },
            Fx::Mirage { f, stays } => {
                let id = c.src.id;
                let ok = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].id != id && g.fits_at(f, i, me, id) && g.targetable(i, me)).collect::<Vec<_>>();
                let mut of: Vec<u32> = ok(self).into_iter().map(|i| self.bf[i].id).collect();
                if self.idx(id).is_none() || of.is_empty() { self.pl[me as usize].no_target = true; return }
                if !self.is_human(me) {
                    of.sort_by(|&a, &b| { let v = |x: u32| self.perm_value(self.idx(x).unwrap()); v(b).total_cmp(&v(a)) });
                    let mut seen = vec![];
                    of.retain(|&x| { let k = self.bf[self.idx(x).unwrap()].card; !seen.contains(&k) && { seen.push(k); true } });
                    of.truncate(6);
                }
                let stays = *stays;
                let is = |g: &mut Game, x: u32| if let Some(j) = g.idx(x) { let m = &g.bf[j]; let (card, common, imprint) = (m.card, m.common, m.imprint); g.becomes(id, card, common, imprint, !stays) };
                let k = self.ask_each(me, "Become a copy of which #?", about, of.len(), |_, k| Pick::Perm(of[k]), |g, k| { is(g, of[k]); if g.active == me && g.phase == Phase::Main1 { g.attack_now() } g.end_copies() });
                let Some(i) = self.idx(of[k]).and_then(|i| self.targeted(i, me)) else { return };
                let x = self.bf[i].id;
                is(self, x);
            }
            Fx::ForCame { f, fell, fx } => {
                let all = self.together(if *fell { Ev::Die } else { Ev::Enter }, f, c);
                for v in all {
                    let was = c.it;
                    c.it = self.idx(v.id).map_or(v, |i| self.view(i));
                    self.run(fx, c);
                    c.it = was;
                }
            }
            Fx::RaiseSunk { f } => {
                let mut of: Vec<CardId> = self.together(Ev::Sunk, f, c).into_iter().map(|v| v.card).filter(|k| self.pl[me as usize].gy.contains(k)).collect();
                of.sort();
                of.dedup();
                let k = self.choose_card(me, "Put which # onto the battlefield?", about, false, &of, |g| (0..of.len()).max_by(|&a, &b| { let v = |k: usize| { let d = g.def(of[k]); d.engine + (d.p + d.t) as f32 }; v(a).total_cmp(&v(b)) }));
                let Some(card) = k.map(|k| of[k]) else { return };
                let Some(i) = self.pl[me as usize].gy.iter().rposition(|&x| x == card) else { return };
                self.pl[me as usize].gy.remove(i);
                say!(self, "    puts {} onto the battlefield", self.def(card).name);
                self.enter(card, me, me, 0, false, false, None);
            }
            Fx::Quiet { to } => for id in self.aim_perms(Some(0), "The abilities of which #?", to, c) {
                let Some(i) = self.idx(id) else { continue };
                say!(self, "    abilities of {} can't be activated this turn", self.def(self.bf[i].card).name);
                (self.bf[i].quiet, self.bf[i].stilled) = (true, true);
            },
            Fx::ScryBy { n } => { let n = self.num(n, c).clamp(0, 30); self.scry(me, n, c.src.card) }
            Fx::Rack => {
                let hand = self.pl[me as usize].hand.clone();
                let of: Vec<Pick> = hand.iter().map(|&k| Pick::Hand(k)).collect();
                let most = hand.len().min(self.pl[me as usize].library.len());
                // whatever is worth less than an unknown card
                let bad = |g: &Game| {
                    let mut v: Vec<(f32, usize)> = (0..hand.len()).map(|k| (g.want(me, hand[k]) + g.combo_keep(me, hand[k]), k)).filter(|x| x.0 < 1.5).collect();
                    v.sort_by(|a, b| a.0.total_cmp(&b.0));
                    v.truncate(most);
                    v.into_iter().map(|x| x.1).collect::<Vec<_>>()
                };
                let mut v = if self.is_human(me) { self.choose_some(me, "Exchange which cards for as many from the top of your library?", about, &of, 0, most, bad) } else { bad(self) };
                v.sort();
                let mut cards: Vec<CardId> = v.iter().rev().map(|&k| self.pl[me as usize].hand.remove(k)).collect();
                let n = cards.len();
                for _ in 0..n { if let Some(k) = self.pop_top(me) { self.pl[me as usize].hand.push(k) } }
                say!(self, "    exchanges {n} cards with the top of the library");
                // (what comes on top first is drawn last)
                while !cards.is_empty() {
                    let k = if cards.len() == 1 { 0 } else { self.choose_card(me, "Which card next onto your library? The last one lies on top", about, false, &cards, |g| (0..cards.len()).min_by(|&a, &b| g.want(me, cards[a]).total_cmp(&g.want(me, cards[b])))).unwrap_or(0) };
                    let card = cards.remove(k);
                    self.pl[me as usize].library.push(card);
                }
            }
            Fx::TryTop { burn } => {
                let Some(card) = self.pop_top(me) else { return self.scorch(me, *burn, c) };
                say!(self, "    exiles {}", self.def(card).name);
                let d = self.def(card);
                let until = self.turn;
                self.pl[me as usize].exile.push(Playable { card, until, burn: 0, free: false, owner: me, any: false, by: 0 });
                let at = |g: &Game| g.pl[me as usize].exile.iter().rposition(|e| e.card == card && e.until == until);
                let can = |g: &Game| at(g).and_then(|k| { let xs: Vec<i32> = if d.cost.x > 0 { (0..=12).rev().collect() } else { vec![d.plain_x(), 0, 1] }; xs.into_iter().map(|x| Action::Cast(From::Exile(k), x)).find(|&a| g.legal(me, a)) });
                let way = if d.types & LAND != 0 { None } else { can(self) };
                let (src, n) = (c.src, *burn);
                let k = if way.is_none() { 1 } else { self.ask_each(me, &format!("Cast {}?", d.name), about, 2, |_, k| yes_no(k), |g, k| if k == 0 { g.act(me, way.unwrap()) } else { let c = g.ctx(me, src); g.scorch(me, n, &c) }) };
                if k == 0 { self.act(me, way.unwrap()) }
                if let Some(k) = at(self).filter(|_| k == 1) { self.pl[me as usize].exile.remove(k); self.pl[me as usize].gone.push(card) }
                if k == 1 { self.scorch(me, *burn, c) }
            }
            Fx::Sap { n } => {
                let n = self.num(n, c);
                let all: i32 = self.opps(me).into_iter().map(|q| self.hit_player(q, n, &c.src, false)).sum();
                say!(self, "    {n} damage to each opponent, {all} life for {}", self.name(me));
                self.gain(me, all);
            }
            Fx::LastTurn => {
                say!(self, "    {} takes an extra turn after this one, and loses at the end of it", self.name(me));
                self.extra_turns.push(me);
                self.named.last.push((me, false));
            }
            Fx::Repeat { fx } => for _ in 0..60 {
                self.done = 0;
                self.run(fx, c);
                if self.done == 0 || self.over { break }
            },
            Fx::CopyTimes { n } => for _ in 0..self.num(n, c).clamp(0, 40) { self.copy_spell(me, c.it.card, c.n) },
            Fx::Vast { n } => for q in std::iter::once(me).chain(self.opps(me)).collect::<Vec<_>>() {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(q)).collect();
                for (title, kind) in [("Put which land card into your hand?", LAND), ("Put which instant or sorcery card into your hand?", INSTANT | SORCERY)] {
                    let of: Vec<usize> = (0..seen.len()).filter(|&k| self.def(seen[k]).types & kind != 0).collect();
                    let cards: Vec<CardId> = of.iter().map(|&k| seen[k]).collect();
                    let k = self.choose_card(q, title, about, true, &cards, |g| (0..cards.len()).max_by(|&a, &b| g.want(q, cards[a]).total_cmp(&g.want(q, cards[b]))));
                    let Some(k) = k else { continue };
                    let card = seen.remove(of[k]);
                    say!(self, "    {} takes {}", self.name(q), self.def(card).name);
                    self.pl[q as usize].hand.push(card);
                }
                self.to_bottom(q, seen);
            },
            _ => {}
        }
    }
    /// Looks at the top n cards of p's library and puts any of them on the bottom.
    pub(super) fn scry(&mut self, me: u8, n: i32, about: CardId) {
        let mut seen: Vec<CardId> = (0..n).filter_map(|_| self.pop_top(me)).collect();
        let mut keep = vec![];
        if self.is_human(me) {
            let (go, stay) = self.sift(me, "Put which of the top cards on the bottom of your library?", Some(about), seen.clone(), |g| (0..seen.len()).filter(|&k| !g.wants_on_top(me, seen[k])).collect());
            self.to_bottom(me, go);
            (seen, keep) = (vec![], stay.into_iter().rev().collect());
        }
        while let Some(k) = seen.pop() {
            if self.wants_on_top(me, k) { keep.push(k) } else { self.to_bottom(me, vec![k]) }
        }
        self.pl[me as usize].library.extend(keep);
    }
    fn scorch(&mut self, me: u8, n: i32, c: &Ctx) {
        say!(self, "    {n} damage to each opponent");
        for q in self.opps(me) { self.dmg_player(q, n, &c.src, false) }
    }
}

#[cfg(test)]
impl Game {
    pub fn mill_now(&mut self, p: u8, n: i32) { self.mill(p, n); self.settle() }
    pub fn shows_top(&self, p: u8) -> bool { self.sees_top(p) }
    pub fn rampaging(&mut self) { self.rampage() }
    pub fn proliferate_now(&mut self, p: u8) { let mut c = self.ctx(p, self.plain_view(self.deck(p).commander, p)); self.apply(&Fx::Proliferate, &mut c); self.settle() }
}
