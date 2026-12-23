//! Libraries that run out, exploit, lands that make mana for mana, playing the opponents' cards. A child module of game.rs.
use super::*;
use crate::say;

/// `Playable::by` for a card that is cast for life equal to its mana value
pub const FOR_LIFE: u32 = u32::MAX;
/// `Playable::by` for a plotted card: this and the turn it was plotted in
pub const PLOTTED: u32 = 1 << 30;
/// X from here on: the Omen on the card, with X that much less
pub const OMEN: i32 = 1000;
/// the number of the ability that Thespian's Stage keeps as a copy
pub const STAGE: u8 = 32;
/// in place of the player who gets a Zombie for a creature that is exiled instead of dying
pub(super) const NOBODY: u8 = 99;

/// A land that makes mana for mana: where it is, how much, what it costs, and for one that untaps another: which.
#[derive(Clone, Copy)]
struct Fee {
    i: usize,
    n: i32,
    fee: i32,
    again: Option<usize>,
}

impl Game {
    // ---- lands
    /// How much more mana the permanent at i makes when it is tapped for mana (Crypt Ghast).
    pub(super) fn tap_extra(&self, i: usize) -> i32 {
        let p = self.bf[i].ctrl;
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.tap_extra.as_ref().is_some_and(|f| self.fits_at(f, i, p, m.id))).count() as i32
    }
    /// What the ability of the land at i with a price makes, and the price.
    fn fee_of(&self, i: usize) -> Option<(i32, i32)> {
        let m = &self.bf[i];
        if m.blank { return None }
        let a = self.def(m.card).r.mana.iter().find(|a| a.fee > 0 && !a.again)?;
        Some((a.per.as_ref().map_or(a.n, |f| self.count(f, m.ctrl, m.id)), a.fee))
    }
    fn fees(&self, p: u8, skip: u32) -> Vec<Fee> {
        let mut out: Vec<Fee> = vec![];
        let ready = |m: &Perm| m.ctrl == p && !m.tapped && m.id != skip;
        for i in 0..self.bf.len() {
            if !ready(&self.bf[i]) { continue }
            if let Some((n, fee)) = self.fee_of(i).filter(|x| x.0 > x.1) { out.push(Fee { i, n, fee, again: None }) }
        }
        out.sort_by_key(|f| (f.fee, -f.n));
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            if !ready(m) || m.blank { continue }
            let Some(a) = self.def(m.card).r.mana.iter().find(|a| a.again) else { continue };
            let best = (0..self.bf.len()).filter(|&j| self.bf[j].ctrl == p && self.bf[j].id != skip).filter_map(|j| self.fee_of(j).map(|x| (x.0 - x.1, x, j))).max_by_key(|x| x.0);
            if let Some((_, (n, fee), j)) = best.filter(|b| b.0 > a.fee) { out.push(Fee { i, n, fee: fee + a.fee, again: Some(j) }) }
        }
        out.truncate(5);
        out
    }
    /// How much such lands add to the mana that is there.
    pub(super) fn fee_mana(&self, p: u8) -> i32 {
        let fees = self.fees(p, 0);
        if fees.is_empty() { return 0 }
        let src = self.sources(p, None, 0);
        let plain = |i: usize| src.iter().find(|s| s.i == i).map_or(0, |s| s.n);
        let start = src.iter().map(|s| s.n).sum::<i32>() + self.pl[p as usize].pool.iter().sum::<i32>();
        let mut have = start;
        for f in &fees { if have - plain(f.i) >= f.fee { have += (f.n - f.fee - plain(f.i)).max(0) } }
        have - start
    }
    /// `plan_from`, with the lands that make mana for mana: each set of them is tried, and the one that leaves most is taken.
    pub(super) fn plan_fees(&self, p: u8, src: Vec<Source>, pool: [i32; 6], cost: &Cost, skip: u32, best: bool) -> Option<Paid> {
        let base = self.plan_from(src.clone(), pool, cost);
        if base.is_some() && !best { return base }
        let fees = self.fees(p, skip);
        if fees.is_empty() { return base }
        let color = self.deck(p).colors.trailing_zeros().min(5) as usize;
        let left = |src: &[Source], pool: &[i32; 6], used: &[usize]| {
            let mut have = src.iter().filter(|s| !used.contains(&s.i)).map(|s| if s.sac { 0.6 } else { s.n as f32 }).sum::<f32>();
            // what is floating is lost at the end of the turn
            have += 0.9 * pool.iter().sum::<i32>() as f32;
            for f in fees.iter().filter(|f| !used.contains(&f.i)) {
                let own = src.iter().find(|s| s.i == f.i).map_or(0, |s| s.n) as f32;
                if have - own >= f.fee as f32 && f.again.map_or(true, |j| self.bf[j].tapped || used.contains(&j)) { have += (f.n - f.fee) as f32 - own }
            }
            have
        };
        let mut found = base.map(|b| (left(&src, &b.pool, &b.used), b));
        for set in 1..1u32 << fees.len() {
            let on = |k: usize| set >> k & 1 == 1;
            // what is untapped must have been used first
            if fees.iter().enumerate().any(|(k, f)| on(k) && f.again.is_some_and(|j| !self.bf[j].tapped && !fees.iter().enumerate().any(|(l, g)| on(l) && g.i == j))) { continue }
            let mut s: Vec<Source> = src.iter().filter(|s| !fees.iter().enumerate().any(|(k, f)| on(k) && f.i == s.i)).cloned().collect();
            let mut all = Paid { used: vec![], pool, haste: false, life: 0, energy: 0 };
            let pay = |s: &mut Vec<Source>, all: &mut Paid, k: &Cost| match self.plan_from(s.clone(), all.pool, k) {
                Some(x) => {
                    s.retain(|o| !x.used.contains(&o.i));
                    (all.pool, all.haste, all.life) = (x.pool, all.haste | x.haste, all.life + x.life);
                    all.used.extend(x.used);
                    true
                }
                None => false,
            };
            let mut ok = true;
            for (k, f) in fees.iter().enumerate() {
                if !ok || !on(k) { continue }
                ok = pay(&mut s, &mut all, &Cost { g: f.fee as u8, ..Cost::default() });
                all.pool[color] += f.n;
                all.used.push(f.i);
            }
            if !ok || !pay(&mut s, &mut all, cost) { continue }
            if !best { return Some(all) }
            let v = left(&src, &all.pool, &all.used);
            if found.as_ref().map_or(true, |b| v > b.0 + 0.01) { found = Some((v, all)) }
        }
        found.map(|f| f.1)
    }
    /// The mana of the permanent at i as the pilot counts it, `n` without the rules here.
    pub fn land_mana_at(&self, i: usize, n: i32) -> i32 {
        let more = if self.db.any_extra && n > 0 { self.tap_extra(i) } else { 0 };
        let fee = if self.db.any_fee { self.fee_of(i).map_or(0, |x| x.0 - x.1) } else { 0 };
        (n + more).max(fee)
    }
    /// All the mana p's lands make, with one more land (`tapped` lands count too).
    fn all_mana(&self, p: u8, extra: Option<CardId>) -> i32 {
        let mut l: Vec<View> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.bf[i].types & LAND != 0 && !self.bf[i].blank).map(|i| self.view(i)).collect();
        l.extend(extra.map(|c| View { id: u32::MAX, ..self.card_view(c, p) }));
        let ghasts: Vec<&Filter> = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).filter_map(|m| self.def(m.card).r.tap_extra.as_ref()).collect();
        let (mut sum, mut top, mut again) = (0, 0, 0);
        for v in &l {
            let (mut plain, mut net) = (0, 0);
            for a in &self.def(v.card).r.mana {
                if a.again { again = again.max(a.fee) } else if a.fee > 0 {
                    net = a.per.as_ref().map_or(a.n, |f| l.iter().filter(|v| self.fits(f, v, p, 0)).count() as i32) - a.fee;
                    top = top.max(net);
                } else { plain = plain.max(a.n) }
            }
            if plain > 0 { plain += ghasts.iter().filter(|f| self.fits(f, v, p, 0)).count() as i32 }
            sum += plain.max(net);
        }
        sum + if again > 0 { (top - again - 1).max(0) } else { 0 }
    }
    /// The lands on the battlefield that p could copy, one of each.
    fn copyable(&self, p: u8, not: CardId) -> Vec<CardId> {
        let mut l: Vec<CardId> = vec![];
        for m in self.bf.iter().filter(|m| m.types & LAND != 0 && !m.moon) {
            let d = self.def(m.card);
            if m.card == not || d.r.copy_land || d.types & LAND == 0 || l.contains(&m.card) || d.legendary && self.bf.iter().any(|o| o.ctrl == p && o.card == m.card) { continue }
            l.push(m.card);
        }
        l
    }
    /// What one more land of this kind is worth to p: the mana it adds, and a little for what else it does.
    pub fn land_worth(&self, p: u8, c: CardId) -> f32 {
        let now = self.all_mana(p, None);
        let d = self.def(c);
        let copies = d.r.copy_land || d.r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::CopyLand)));
        let mut more = self.all_mana(p, Some(c)) - now;
        if copies { more = more.max(self.copyable(p, c).into_iter().map(|k| self.all_mana(p, Some(k)) - now).max().unwrap_or(0)) }
        // one that will make more with the lands to come
        let grows = d.r.mana.iter().any(|a| a.fee > 0 && !a.again) && !self.bf.iter().any(|m| m.ctrl == p && m.card == c);
        1.5 * more as f32 + if grows { 1.0 } else { 0.0 } + 0.3 * d.engine.min(3.0) - 0.1 * (d.r.tapped || copies) as u8 as f32
    }
    /// The same for the land drop: which one first?
    pub fn land_order(&self, p: u8, c: CardId) -> f32 {
        let d = self.def(c);
        let swamps = 2.0 * self.all_mana(p, Some(c)) as f32 - 2.0 * self.all_mana(p, None) as f32;
        // a land that makes nothing yet waits for the others, and so does one that would only copy a basic
        let dead = d.r.mana.iter().any(|a| a.fee > 0 && !a.again) && !d.r.mana.iter().any(|a| a.fee == 0) && swamps <= 0.0;
        swamps + if dead { -9.0 } else { 0.0 }
    }
    /// Which land one that enters as a copy copies.
    pub(super) fn pick_land_copy(&mut self, p: u8, m: &Perm) -> Option<CardId> {
        if let Some(c) = self.land_choice.take() { return Some(c) }
        let mut l: Vec<(f32, CardId)> = self.copyable(p, m.card).into_iter().map(|c| (-self.land_worth(p, c), c)).collect();
        l.sort_by(|a, b| a.0.total_cmp(&b.0));
        l.truncate(6);
        let (card, owner) = (m.card, m.owner);
        let k = self.try_each(p, l.len(), |g, k| {
            g.land_choice = Some(l[k].1);
            g.enter(card, owner, p, 0, true, false, None);
        });
        l.get(k).map(|x| x.1)
    }

    // ---- cards in odd places
    /// What is sacrificed for this spell can't also be sacrificed for the mana.
    pub(super) fn set_aside(&self, card: CardId, x: i32) -> u32 {
        if self.def(card).r.sac_cost.is_none() || x <= 0 { return 0 }
        self.idx(x as u32).filter(|&i| self.def(self.bf[i].card).r.mana.iter().any(|a| a.sac || a.charge < 0)).map_or(0, |i| self.bf[i].id)
    }
    pub fn act_at(&self, i: usize, k: u8) -> Option<&'static Act> {
        let m = &self.bf[i];
        if k >= STAGE { return m.orig.filter(|_| m.stage).and_then(|c| self.def(c).r.act.get((k - STAGE) as usize)) }
        self.def(m.card).r.act.get(k as usize)
    }
    /// A plotted card can't be cast in the same turn, and only when its player could cast a sorcery.
    pub(super) fn can_play(&self, p: u8, e: &Playable) -> bool {
        e.by == FOR_LIFE || e.by & PLOTTED == 0 || e.by != PLOTTED | self.turn && self.active == p && self.phase != Phase::Combat
    }
    pub(super) fn omen_legal(&self, p: u8, f: From, x: i32) -> bool {
        let Some(c) = self.from_card(p, f).and_then(|c| self.def(c).omen) else { return false };
        x > 0 && matches!(f, From::Hand(_)) && self.can_pay(p, &self.spell_cost(p, c, f, x), Some(&self.card_view(c, p)), 0)
    }
    /// Casts the Omen: for as long as it takes the card is that spell.
    pub(super) fn cast_omen(&mut self, p: u8, f: From, x: i32) {
        let From::Hand(h) = f else { return };
        let real = self.pl[p as usize].hand[h];
        let omen = self.def(real).omen.unwrap();
        self.pl[p as usize].hand[h] = omen;
        self.act(p, Action::Cast(f, x));
        for q in &mut self.pl { for c in q.hand.iter_mut().chain(&mut q.gy).chain(&mut q.library).chain(&mut q.gone) { if *c == omen { *c = real } } }
    }
    /// The values of X worth trying besides the first eight: all of it, a player's life, a player's library.
    pub fn more_x(&self, p: u8, m: i32, xs: &mut Vec<i32>) {
        xs.push(m);
        for q in self.opps(p) { xs.extend([self.pl[q as usize].life, self.pl[q as usize].library.len() as i32 + 1, self.pl[q as usize].library.len() as i32]) }
        xs.retain(|&x| x <= m && x >= 0);
        xs.sort();
        xs.dedup();
    }
    /// The first main phase begins: copies of the spells with paradigm.
    pub(super) fn paradigms(&mut self, p: u8) {
        if self.db.any_short { self.look_for_best(p) }
        for card in self.pl[p as usize].paradigm.clone() {
            if self.over || !self.pl[p as usize].alive { return }
            let go = |g: &mut Game, k: usize| if k == 0 {
                say!(g, "  casts a copy of {}", g.def(card).name);
                g.cast_free(p, card, p, After::Nowhere, false, false)
            };
            let k = self.try_each(p, 2, go);
            go(self, k);
            self.settle();
        }
    }

    /// What would the best card of the library do now? Known at the start of the turn, for "is this creature worth a tutor?"
    fn look_for_best(&mut self, p: u8) {
        let finds = |c: CardId| self.def(c).r.trig.iter().any(|t| t.fx.iter().any(|f| matches!(f, Fx::Exploit { then, .. } if then.iter().any(|f| matches!(f, Fx::Tutor { .. })))));
        if self.playout || self.depth > 0 || !finds(self.deck(p).commander) { return }
        let c = self.deck(p).commander;
        let near = |f: From| self.spell_cost(p, c, f, 0).mv() <= self.mana_available(p) + 1;
        let q = &self.pl[p as usize];
        if !(q.cmd_zone && near(From::Cmd) || q.hand.iter().position(|&h| h == c).is_some_and(|k| near(From::Hand(k)))) { return }
        let mut l = q.library.clone();
        l.sort();
        l.dedup();
        self.pl[p as usize].best_find = self.pick_card(p, &l).map_or(0.0, |b| b.1);
        if std::env::var("SHOW").is_ok() { say!(self, "best find {:?}", self.pick_card(p, &l).map(|b| (self.def(l[b.0]).name.clone(), b.1))) }
    }

    // ---- libraries running out
    /// Cards p draws in its own turn, as far as permanents say so.
    fn draws_of(&self, p: u8) -> i32 {
        let fx = |t: &Trig| if t.on != Ev::Upkeep { 0 } else { t.fx.iter().map(|f| if let Fx::Draw { n: Num::Lit(n), who: Sel::You } = f { *n } else { 0 }).sum::<i32>() };
        1 + (self.monarch == Some(p)) as i32 + self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| self.def(m.card).r.trig.iter().map(fx).sum::<i32>()).sum::<i32>()
    }
    /// Can p get rid of a creature that makes it draw whenever it wants?
    fn outlet(&self, p: u8) -> bool {
        self.bf.iter().any(|m| m.ctrl == p && !m.blank && m.types & CREATURE == 0 && self.def(m.card).r.act.iter().any(|a| !a.sorcery && a.sac_f.is_some()))
    }
    /// In how many turns of the table, counted from now, p would draw from an empty library if nothing else happened.
    fn decked_in(&self, p: u8, outlet: bool) -> i32 {
        let n = self.pl.iter().filter(|q| q.alive).count() as i32;
        let seat = if p == self.active { n } else { let m = self.pl.len() as u8; (1..m).map(|k| (self.active + k) % m).filter(|&q| self.pl[q as usize].alive).position(|q| q == p).unwrap_or(0) as i32 + 1 };
        let drain: i32 = self.bf.iter().filter(|m| m.ctrl != p && !m.blank).map(|m| self.def(m.card).r.library_drain).sum();
        // with a way to get rid of what draws, it goes in time
        let each = drain + if outlet { 1 } else { self.draws_of(p) };
        seat + self.pl[p as usize].library.len() as i32 / each * n
    }
    /// Libraries that run out: who has to draw from an empty one first? Being the last is a win.
    /// Positive: what that is worth. Negative: how much (in %) less everything else is worth.
    pub fn race(&self, p: u8) -> f32 {
        self.race_of(p, self.outlet(p))
    }
    fn race_of(&self, p: u8, outlet: bool) -> f32 {
        let alive: Vec<u8> = (0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive).collect();
        if alive.len() < 2 || alive.iter().all(|&q| self.pl[q as usize].library.len() > 14) { return 0.0 }
        let n = alive.len() as f32;
        let own = self.decked_in(p, outlet);
        // (the last of them to go doesn't)
        let before = alive.iter().filter(|&&q| q != p).map(|&q| self.decked_in(q, self.outlet(q))).max().unwrap();
        let near = |t: i32| (tune(3).powf(t as f32 / n) - tune(3).powf(13.0)).max(0.0);
        if own > before { tune(1) * near(before) } else if own as f32 <= n { -97.0 } else { -tune(2) * near(own) }
    }
    /// The last moment to get rid of what makes p draw too much.
    pub(super) fn before_upkeep(&mut self, p: u8) {
        if !self.db.any_short || self.depth > 0 || self.over || self.race_of(p, false) >= 0.0 { return }
        let draws = |m: &Perm| m.ctrl == p && !m.blank && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::Upkeep && matches!(t.fx.first(), Some(Fx::Draw { who: Sel::You, .. })));
        let Some(t) = self.bf.iter().find(|m| m.types & CREATURE != 0 && draws(m)).map(|m| m.id) else { return };
        let mut all: Vec<Action> = vec![];
        for m in self.bf.iter().filter(|m| m.ctrl == p && m.id != t) {
            for (k, a) in self.def(m.card).r.act.iter().enumerate() { if !a.sorcery && a.sac_f.is_some() { all.push(Action::Ability(m.id, k as u8, t as i32)) } }
        }
        for a in all {
            if !self.legal(p, a) { continue }
            let mut g = self.probe();
            g.act(p, a);
            g.settle();
            // still in time next turn?
            let mut late = self.probe();
            late.draw(p, self.draws_of(p));
            if g.race_of(p, false) >= 0.0 && late.race_of(p, true) < 0.0 {
                self.act(p, a);
                self.settle();
                return;
            }
        }
    }

    // ---- creatures that come back
    /// A creature with "when this dies, return it" died: does it? (`card`: the real one)
    pub(super) fn rebounds(&mut self, m: &Perm, card: CardId) -> bool {
        if self.def(card).token || m.copy || m.myriad || self.def(card).types & CREATURE == 0 { return false }
        let Some(role) = m.rebound else { return false };
        let o = m.owner;
        say!(self, "    {} returns", self.def(card).name);
        let id = self.enter(card, o, o, 0, true, false, None);
        match role {
            None => if let Some(i) = self.idx(id) { self.add_counters(i, 1) },
            Some(r) => {
                let a = self.enter(r, m.ctrl, m.ctrl, 0, false, false, None);
                if let (Some(k), true) = (self.idx(a), self.idx(id).is_some()) { self.bf[k].attached = id }
            }
        }
        self.refresh();
        true
    }
    /// Instants in p's hand that bring a creature back.
    fn rebounders(&self, p: u8) -> Vec<usize> {
        let h = &self.pl[p as usize].hand;
        (0..h.len()).filter(|&k| self.def(h[k]).r.spell.iter().any(|f| matches!(f, Fx::Rebound { .. })) && self.legal(p, Action::Cast(From::Hand(k), 0))).collect()
    }
    /// q's creature is about to be destroyed: an instant that brings it back, if that is worth it (real games and playouts only).
    pub(super) fn save(&mut self, q: u8, id: u32) {
        if self.depth > 0 || !self.pl[q as usize].alive { return }
        let Some(i) = self.idx(id) else { return };
        if self.bf[i].types & CREATURE == 0 || self.def(self.bf[i].card).token || self.bf[i].kw & INDESTRUCTIBLE != 0 { return }
        let Some(&h) = self.rebounders(q).first() else { return };
        let a = Action::Cast(From::Hand(h), 0);
        let w = self.weights(q);
        let after = |cast: bool| {
            let mut g = self.probe();
            if cast { g.aim = Some(id); g.act(q, a) }
            if let Some(i) = g.idx(id) { g.leave(i, How::Destroy) }
            g.settle();
            g.score(q, &w)
        };
        if after(true) <= after(false) + 0.3 { return }
        say!(self, "  {} responds:", self.name(q));
        self.aim = Some(id);
        self.act(q, a);
        self.aim = None;
    }

    /// The most creatures of q with one creature type in common.
    pub(super) fn same_type(&self, q: u8) -> i32 {
        let own: Vec<&Perm> = self.bf.iter().filter(|m| m.ctrl == q && m.types & CREATURE != 0).collect();
        let every = own.iter().filter(|m| m.kw & CHANGELING != 0).count();
        let mut kinds: Vec<&str> = own.iter().flat_map(|m| self.def(m.card).kinds.iter().map(|k| k.as_str())).collect();
        kinds.sort();
        kinds.dedup();
        kinds.into_iter().map(|k| own.iter().filter(|m| m.kw & CHANGELING != 0 || self.def(m.card).kinds.iter().any(|x| x == k)).count()).max().unwrap_or(0).max(every) as i32
    }
    /// Cards in p's graveyard that match, one of each, but not the one just sacrificed for this spell.
    fn raisable(&self, p: u8, f: &Filter) -> Vec<CardId> {
        let mut l = self.pl[p as usize].gy.clone();
        if let Some(k) = self.sacked.and_then(|s| l.iter().rposition(|&c| c == s)) { l.remove(k); }
        l.retain(|&c| self.fits(f, &self.card_view(c, p), p, 0));
        l.sort();
        l.dedup();
        l
    }

    pub(super) fn apply_sidisi(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::Exploit { then, gone } => {
                let mut own: Vec<(f32, CardId, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.bf[i].types & CREATURE != 0)
                    .map(|i| (self.perm_value(i), self.bf[i].card, self.bf[i].id)).collect();
                own.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
                let mut seen: Vec<CardId> = vec![];
                own.retain(|x| x.2 == c.src.id || !seen.contains(&x.1) && { seen.push(x.1); seen.len() <= 6 });
                let mut all: Vec<Option<(u32, Option<usize>)>> = vec![None];
                all.extend(own.iter().map(|x| Some((x.2, None))));
                // this one, after an instant that brings it back to do it again
                if self.idx(c.src.id).is_some_and(|i| self.bf[i].ctrl == me) { all.extend(self.rebounders(me).first().map(|&h| Some((c.src.id, Some(h))))) }
                let (src, that, x) = (c.src, c.that, c.x);
                let go = |g: &mut Game, k: usize| {
                    let Some((id, h)) = all[k] else { return };
                    if let Some(h) = h {
                        g.aim = Some(id);
                        g.act(me, Action::Cast(From::Hand(h), 0));
                        g.aim = None;
                    }
                    let Some(i) = g.idx(id) else { return };
                    let there = *gone || g.idx(src.id).is_some();
                    let v = g.view(i);
                    say!(g, "    sacrifices {}", g.def(v.card).name);
                    g.leave(i, How::Sacrifice);
                    if there {
                        let mut c = Ctx { ctrl: me, src, it: v, that, x, n: 0, used: vec![], counting: false };
                        g.run(then, &mut c);
                        if g.depth > 0 && then.iter().any(|f| matches!(f, Fx::Tutor { .. })) { g.pl[me as usize].sought += tune(0) + tune(4) * g.pl[me as usize].best_find }
                    }
                };
                let k = self.try_each(me, all.len(), go);
                go(self, k);
            }
            Fx::TargetPlayer { opp, fx } => {
                let w = self.weights(me);
                let mut all: Vec<u8> = self.opps(me).into_iter().filter(|&q| !self.has(q, |r| r.player_hexproof)).collect();
                let lib = |q: u8| self.pl[q as usize].library.len();
                let short = |q: u8| if lib(q) < 12 { lib(q) as i32 } else { 12 };
                all.sort_by(|&a, &b| short(a).cmp(&short(b)).then(w[b as usize].total_cmp(&w[a as usize])));
                if !opp { let first = lib(me) > 12 && matches!(fx.first(), Some(Fx::Draw { .. })); all.insert(if first { 0 } else { all.len() }, me) }
                let (src, it, x, n) = (c.src, c.it, c.x, c.n);
                let go = |g: &mut Game, k: usize| if let Some(&q) = all.get(k) {
                    say!(g, "    target: {}", g.name(q));
                    let mut c = Ctx { ctrl: me, src, it, that: q, x, n, used: vec![], counting: false };
                    g.run(fx, &mut c);
                };
                let k = self.try_each(me, all.len(), go);
                go(self, k);
            }
            Fx::KeepBottom { n } => for q in 0..self.pl.len() as u8 {
                if !self.pl[q as usize].alive { continue }
                // a pilot's trial doesn't know which cards are at the bottom
                if self.hidden { self.shuffle_library(q) }
                let o = &mut self.pl[q as usize];
                if o.library.len() <= *n { continue }
                let away = o.library.split_off(*n);
                (o.known_top, o.topped, o.plan) = (false, false, None);
                let k = away.len();
                o.gone.extend(away);
                say!(self, "    {} exiles {k} cards of the library, {n} are left", self.name(q));
            },
            Fx::StealCards { n, who, keep, life } => {
                let n = self.num(n, c);
                for q in self.players(who, c) {
                    for _ in 0..n {
                        let Some(card) = self.pop_top(q) else { break };
                        say!(self, "    {} exiles {} of {} (playable)", self.name(me), self.def(card).name, self.name(q));
                        self.pl[me as usize].exile.push(Playable { card, until: if *keep { u32::MAX } else { self.turn }, burn: 0, free: *life, owner: q, any: true, by: if *life { FOR_LIFE } else { 0 } });
                    }
                }
            }
            Fx::Rebound { role } => {
                let role = role.as_ref().map(|r| self.db.index[r]);
                let mut own: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.bf[i].types & CREATURE != 0 && self.targetable(i, me)).map(|i| (-self.perm_value(i), self.bf[i].id)).collect();
                own.sort_by(|a, b| a.0.total_cmp(&b.0));
                let id = match self.force { Some(t) => t, None => match own.first() { Some(x) => x.1, None => return } };
                if let Some(i) = self.idx(id) {
                    say!(self, "    on {}", self.def(self.bf[i].card).name);
                    self.bf[i].rebound = Some(role);
                }
            }
            Fx::Tithe { life } => {
                let v = c.it;
                if v.token { return }
                let q = v.ctrl;
                // the card, in its owner's graveyard; a commander of ours may stay there for this
                let owner = std::iter::once(q).chain(0..self.pl.len() as u8).find(|&o| self.pl[o as usize].gy.contains(&v.card));
                let cmd = owner.is_none() && v.commander && self.pl[me as usize].cmd_zone && self.deck(me).commander == v.card;
                if owner.is_none() && !cmd { return }
                let owner = owner.unwrap_or(me);
                let can = self.pl[q as usize].life > *life;
                let back = |g: &mut Game| {
                    if cmd { g.pl[me as usize].cmd_zone = false } else {
                        let gy = &mut g.pl[owner as usize].gy;
                        let Some(k) = gy.iter().rposition(|&x| x == v.card) else { return };
                        gy.remove(k);
                    }
                    say!(g, "    {} returns under the control of {}", g.def(v.card).name, g.name(me));
                    let id = g.enter(v.card, owner, me, 0, false, false, None);
                    if let Some(i) = g.idx(id) { g.bf[i].finality = true }
                };
                let go = |g: &mut Game, k: usize| {
                    if k == 1 { say!(g, "    {} pays {life} life", g.name(q)); g.pl[q as usize].life -= life }
                    if (k == 1) == (q == me) { back(g) }
                };
                let k = if can { self.try_each(q, 2, go) } else { 0 };
                go(self, k);
            }
            Fx::SacrificeCostliest { f, who } => for q in self.players(who, c) {
                let own: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.fits_at(f, i, me, c.src.id)).collect();
                let mv = |i: usize| self.def(self.bf[i].card).mv;
                let Some(top) = own.iter().map(|&i| mv(i)).max() else { continue };
                let i = own.into_iter().filter(|&i| mv(i) == top).min_by(|&a, &b| self.perm_value(a).total_cmp(&self.perm_value(b))).unwrap();
                say!(self, "    {} sacrifices {}", self.name(q), self.def(self.bf[i].card).name);
                self.leave(i, How::Sacrifice);
            },
            Fx::LookAndSteal { n } => {
                let q = c.that;
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(q)).collect();
                let good = |k: usize| if self.def(seen[k]).types & LAND != 0 || !self.castable(seen[k]) { -1.0 } else { self.want(me, seen[k]) + 0.1 * self.def(seen[k]).mv as f32 };
                if let Some(k) = (0..seen.len()).max_by(|&a, &b| good(a).total_cmp(&good(b))) {
                    let card = seen.remove(k);
                    say!(self, "    exiles {} of {}", self.def(card).name, self.name(q));
                    if self.def(card).types & LAND != 0 { self.pl[q as usize].gone.push(card) } else {
                        self.pl[me as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: q, any: true, by: 0 });
                    }
                }
                self.to_bottom(q, seen);
            }
            Fx::Plot => {} // done as the ability is used
            Fx::TakeLand => {
                let q = c.that;
                let gy = &self.pl[q as usize].gy;
                let Some(k) = (0..gy.len()).filter(|&k| self.def(gy[k]).types & LAND != 0).max_by(|&a, &b| self.land_worth(me, gy[a]).total_cmp(&self.land_worth(me, gy[b]))) else { return };
                let card = self.pl[q as usize].gy.remove(k);
                say!(self, "    puts {} onto the battlefield", self.def(card).name);
                let id = self.enter(card, q, me, 0, true, false, None);
                if let Some(i) = self.idx(id) { self.bf[i].unearthed = true }
            }
            Fx::Raise { f, to } => {
                let l = self.raisable(me, f);
                if l.is_empty() { return }
                let back = |g: &mut Game, k: usize| {
                    let gy = &mut g.pl[me as usize].gy;
                    let card = gy.remove(gy.iter().position(|&x| x == l[k]).unwrap());
                    say!(g, "    returns {}", g.def(card).name);
                    if *to == To::Hand { g.pl[me as usize].hand.push(card) } else { g.enter(card, me, me, 0, false, false, None); }
                };
                let k = if *to == To::Hand { self.pick_card(me, &l).map_or(0, |x| x.0) } else {
                    // the ones that cost most first, in case there is no trying
                    let mut order: Vec<usize> = (0..l.len()).collect();
                    order.sort_by_key(|&k| -self.def(l[k]).mv);
                    order.truncate(8);
                    let k = self.try_each(me, order.len(), |g, k| back(g, order[k]));
                    order[k]
                };
                back(self, k);
            }
            Fx::Spoil => {
                for m in self.bf.iter_mut().filter(|m| m.ctrl == c.that && m.types & CREATURE != 0) {
                    (m.spoiled, m.tbase, m.tkw, m.tsafe) = (true, Some([0, 2]), 0, 0);
                }
                self.refresh();
            }
            Fx::MillToLand => {
                let q = c.that;
                let mut n = 0;
                while let Some(card) = self.pop_top(q) {
                    self.pl[q as usize].gy.push(card);
                    n += 1;
                    if self.def(card).types & LAND != 0 { break }
                }
                say!(self, "    {} puts {n} cards into the graveyard ({} left)", self.name(q), self.pl[q as usize].library.len());
            }
            Fx::Rift { f } => {
                if let Some(i) = self.idx(c.src.id) { self.leave(i, How::Exile) }
                let Some(i) = self.pick_removal_target(&Sel::Target(f.clone()), How::Bottom, c) else { return };
                let Some(i) = self.targeted(i, me) else { return };
                let x = 1 + self.rng.below(10);
                let (o, card) = (self.bf[i].owner as usize, self.bf[i].orig.unwrap_or(self.bf[i].card));
                let had = self.pl[o].library.len();
                say!(self, "    {} goes beneath the top {x} cards", self.def(card).name);
                let known = self.pl[o].known_top;
                self.leave(i, How::Bottom);
                let l = &mut self.pl[o].library;
                if l.len() > had {
                    let card = l.remove(0);
                    let k = l.len().saturating_sub(x);
                    l.insert(k, card);
                    self.pl[o].known_top = known && k < had;
                }
            }
            Fx::MayPay { cost, fx } => {
                if !self.can_pay(me, cost, None, 0) { return }
                let (src, it, that) = (c.src, c.it, c.that);
                let go = |g: &mut Game| {
                    g.pay(me, cost, None, 0);
                    let mut c = Ctx { ctrl: me, src, it, that, x: 0, n: 0, used: vec![], counting: false };
                    g.run(fx, &mut c);
                };
                // in a trial it doesn't pay: that would be a trial for each spell in a trial
                if self.depth > 0 { return }
                let w = self.weights(me);
                let mut g = self.probe();
                go(&mut g);
                g.settle();
                let rest = if g.over { 0.0 } else if self.active == me { self.prospects(me) - g.prospects(me) } else { 0.0 };
                if g.score(me, &w) - rest > self.score(me, &w) { go(self) }
            }
            Fx::CopyLand => {
                let Some(i) = self.idx(c.src.id) else { return };
                let mut l: Vec<(f32, CardId)> = self.copyable(me, self.bf[i].card).into_iter().map(|k| (-self.land_worth(me, k), k)).collect();
                l.sort_by(|a, b| a.0.total_cmp(&b.0));
                l.truncate(6);
                let id = c.src.id;
                let go = |g: &mut Game, k: usize| if let (Some(i), Some(x)) = (g.idx(id), l.get(k)) {
                    say!(g, "    becomes a copy of {}", g.def(x.1).name);
                    let m = &mut g.bf[i];
                    m.orig = m.orig.or(Some(m.card));
                    (m.card, m.stays, m.stage) = (x.1, true, true);
                    g.refresh();
                };
                let k = self.try_each(me, l.len(), go);
                go(self, k);
            }
            _ => unreachable!(),
        }
    }
    /// Is this a card that can be cast as things are (no counterspell, no copy of nothing)?
    fn castable(&self, c: CardId) -> bool {
        !self.def(c).copier && !self.def(c).r.spell.iter().any(|f| matches!(f, Fx::Counter { .. }))
    }
}
pub fn tune(k: usize) -> f32 {
    static T: std::sync::OnceLock<Vec<f32>> = std::sync::OnceLock::new();
    T.get_or_init(|| std::env::var("SID").unwrap_or("10,10,30,0.7,0,0".into()).split(',').map(|x| x.parse().unwrap()).collect())[k]
}
