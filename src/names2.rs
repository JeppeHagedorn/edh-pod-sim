//! The second round of cards by name (names 161 to 345; `any.named` as in src/named.rs, whose `State` remembers for both): keywords that last beyond the turn, rules for
//! everybody (Mycosynth Lattice, Archetype of Imagination), a free spell each turn (`Offer::once`), Rooms, turns in which nobody loses, a commander that is lent from the
//! command zone. The entries are in data/cards/common.json, the tests in src/tests/names2.rs. A child module of game.rs.
use super::*;
use crate::human::{or_none, Pick};
use crate::say;

/// (`Pick`s of a single door) which of a Room's doors are open.
pub(super) const LEFT: i32 = 1;
pub(super) const RIGHT: i32 = 2;

/// What a permanent has beyond the turn (`Fx::Lasts`): who gave it, how it ends, the turn it was made in, its source (0: none).
#[derive(Clone, Copy)]
pub(crate) struct Lent { pub id: u32, pub kw: u64, pub p: i32, pub t: i32, pub by: u8, pub till: Till, pub made: u32, pub src: u32, pub at: Moment }
fn kw_words(kw: u64) -> String { (0..64).filter(|k| kw >> k & 1 == 1).map(|k| crate::db::keyword_name(1 << k)).collect::<Vec<_>>().join(", ") }

impl Game {
    // ---- what `refresh` does last
    pub(super) fn refresh_names2(&mut self) {
        for k in 0..self.named.lent.len() {
            let Lent { id, kw, p, t, by, till, src, at, .. } = self.named.lent[k];
            // (as long as its controller controls what says so)
            if till == Till::Ever && src != 0 && self.idx(src).is_none_or(|i| self.bf[i].ctrl != by) { self.named.lent[k].id = 0; continue }
            if let Some(i) = self.idx(id) { let kw = if self.cuts.iter().any(|c| c.0 == i && at < c.1) { 0 } else { kw }; self.bf[i].kw |= kw; if self.bf[i].types & CREATURE != 0 { self.bf[i].p += p; self.bf[i].t += t } }
        }
        self.named.drab = false;
        for i in 0..self.bf.len() { if self.bf[i].tbase.is_none() { self.bf[i].tbase_at = (0, 0) } else if self.bf[i].tbase_at == (0, 0) { self.bf[i].tbase_at = self.moment() } }
        for k in 0..self.bf.len() {
            if self.bf[k].blank { continue }
            let (r, p, id) = (&self.def(self.bf[k].card).r, self.bf[k].ctrl, self.bf[k].id);
            if r.lattice { self.named.drab = true; self.named.lattice_dyes() }
            if let Some((f, n)) = &r.base_tough {
                for i in 0..self.bf.len() { if self.bf[i].types & CREATURE != 0 && self.fits_at(f, i, p, id) && self.based_since(i) < self.since(id) { let m = &mut self.bf[i]; m.t += n - m.base[1]; m.base[1] = *n } }
            }
            // (its life total: worked out again whenever the board is, and that is after every loss of life that matters to it)
            if r.typed { let all = [self.db.plains, self.db.island, self.db.swamp, self.db.mountain, self.db.forest]; let m = &mut self.bf[k]; if m.chosen != 0 { m.subs |= all[m.chosen.trailing_zeros().min(4) as usize] } }
            if r.vital { if let Some(j) = self.idx(self.bf[k].attached) { let l = self.pl[p as usize].life; let m = &mut self.bf[j]; m.p += l - m.base[0]; m.t += l - m.base[1]; m.base = [l, l] } }
        }
        // (last: what they lose they can't have by anything else)
        for k in 0..self.bf.len() {
            if self.bf[k].blank { continue }
            let (r, p, id) = (&self.def(self.bf[k].card).r, self.bf[k].ctrl, self.bf[k].id);
            if let Some((f, kw)) = &r.denies { for i in 0..self.bf.len() { if self.fits_at(f, i, p, id) { self.bf[i].kw &= !kw.0 } } }
        }
    }
    /// Since when the permanent at i has the base power and toughness that it has now (0: they are printed).
    fn based_since(&self, i: usize) -> Moment {
        let m = &self.bf[i];
        let worn = self.bf.iter().filter(|a| a.attached == m.id && self.def(a.card).r.equip.as_ref().is_some_and(|e| e.base.is_some())).map(|a| a.hung.1);
        let all = self.bf.iter().filter(|o| !o.blank).filter(|o| self.def(o.card).r.stat.iter().any(|s| s.f.as_ref().is_some_and(|f| (s.base.is_some() || s.base_mv || s.base_num.is_some()) && self.fits_at(f, i, o.ctrl, o.id)))).map(|o| self.since(o.id));
        worn.chain(all).chain(m.shapes.iter().filter(|s| s.pt.is_some()).map(|s| s.at)).chain([m.tbase_at]).max().unwrap_or((0, 0))
    }
    /// A turn of p's begins: what lasted until then is over.
    pub(super) fn names2_turn(&mut self, p: u8) {
        let turn = self.turn;
        let there: Vec<u32> = self.bf.iter().map(|m| m.id).collect();
        self.named.lent.retain(|x| there.contains(&x.id));
        self.named.lent.retain(|x| !(x.till == Till::Eot || x.by == p && x.till == Till::Next && x.made < turn));
        self.named.fought.clear();
        self.named.echoes.clear();
        self.named.offered.clear();
        self.named.lent_once.clear();
        self.named.mucks = 0;
        self.named.cellar.clear();
        self.named.no_loss = false;
    }
    /// ... and ends.
    pub(super) fn names2_ends(&mut self, p: u8) {
        let turn = self.turn;
        self.named.lent.retain(|x| !(x.by == p && x.till == Till::MyEnd && x.made < turn));
    }
    /// Equipment that has become unattached from something takes it along (Grafted Exoskeleton).
    pub(super) fn torn_off(&mut self) {
        self.squees();
        self.unmeld();
        let is: Vec<(u32, u32, u8, CardId)> = self.bf.iter().filter(|m| m.attached != 0 && !m.blank && self.def(m.card).r.binds).map(|m| (m.id, m.attached, m.ctrl, m.card)).collect();
        let was = std::mem::replace(&mut self.named.bound, is.clone());
        for (id, t, _, card) in was {
            if is.iter().any(|x| x.0 == id && x.1 == t) { continue }
            let Some(i) = self.idx(t) else { continue };
            say!(self, "    {} is torn off {}, which is sacrificed", self.def(card).name, self.def(self.bf[i].card).name);
            if self.sacrificable(i) { self.leave(i, How::Sacrifice) }
        }
    }
    /// Combat damage can't be prevented.
    pub(super) fn raw(&self) -> bool { /* --- late */ self.any.late && self.sure_hits() || self.any.named && self.bf.iter().any(|m| !m.blank && self.def(m.card).r.raw) }
    /// No spell can be countered.
    pub(super) fn all_sure(&self) -> bool { self.any.named && self.bf.iter().any(|m| !m.blank && self.def(m.card).r.sure_all) }
    /// p's instants and sorceries in the graveyard have flashback for their mana cost.
    pub(super) fn flashes(&self, p: u8, card: CardId) -> bool {
        self.any.named && self.def(card).types & (INSTANT | SORCERY) != 0 && self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.flashes)
    }
    /// What attacking q costs in {W/P} for each creature.
    pub(crate) fn attack_toll(&self, q: u8) -> i32 {
        if !self.any.named { return 0 }
        self.bf.iter().filter(|m| m.ctrl == q && !m.blank).map(|m| self.def(m.card).r.attack_toll).sum()
    }
    /// So much of n damage makes q lose life (Angel's Grace: down to 1).
    pub(super) fn floored(&self, q: u8, n: i32) -> i32 {
        if self.any.named && self.pl[q as usize].life >= 1 && (self.has(q, |r| r.floor) || self.floored_while(q)) { n.min(self.pl[q as usize].life - 1) } else { n }
    }

    /// The Equipment on it, or it itself, keeps such a spell off (`Equip::wards`).
    pub(super) fn warded_off(&self, b: &Perm, src: &View) -> bool {
        self.any.named && src.types & (INSTANT | SORCERY) != 0 && self.bf.iter().any(|a| a.attached == b.id && !a.blank && self.def(a.card).r.equip.as_ref().is_some_and(|q| q.wards.as_ref().is_some_and(|f| self.fits(f, src, a.ctrl, a.id))))
    }
    /// Does this copier of triggers take the one that is about to resolve?
    pub(super) fn copies_it(&self, m: &Perm) -> bool {
        self.def(m.card).r.copy_src.as_ref().is_none_or(|f| self.named.about.is_some_and(|v| self.fits(f, &v, m.ctrl, m.id)))
    }
    /// What waits for the next instant or sorcery is worth something to a player who holds one that can be paid for.
    pub(crate) fn echo_value(&self, p: u8) -> f32 {
        let mut n: i32 = self.named.echoes.iter().filter(|e| e.0 == p).map(|e| e.1.min(4)).sum();
        // --- named5 (a rule for the turn that copies every such spell: Bonus Round)
        n += self.pl[p as usize].rules.iter().filter(|r| self.def(r.card).r.trig.iter().any(|t| t.on == Ev::Cast && t.fx.iter().any(|f| matches!(f, Fx::As { fx, .. } if matches!(fx.first(), Some(Fx::CopySpell { .. })))))).count() as i32;
        let q = &self.pl[p as usize];
        // (what the open cellar still lets it cast)
        if self.named.cellar.contains(&p) {
            let k = (0..q.gy.len()).filter(|&k| self.def(q.gy[k]).types & LAND == 0 && self.legal(p, Action::Cast(From::Gy(k), 0))).count().min(3);
            if k > 0 { return 1.5 * k as f32 }
        }
        if n == 0 { return 0.0 }
        let ok = (0..q.hand.len()).any(|k| self.def(q.hand[k]).types & (INSTANT | SORCERY) != 0 && self.legal(p, Action::Cast(From::Hand(k), if self.def(q.hand[k]).cost.x > 0 { 1 } else { 0 })));
        if ok { 2.5 * n as f32 } else { 0.0 }
    }

    // ---- a free spell each turn
    /// May this offer be used by p for a card from there?
    pub(super) fn offer_open(&self, p: u8, o: &Offer, id: u32, f: From) -> bool {
        !(o.once && self.named.offered.contains(&id) || o.mine && self.active != p || o.near && !matches!(f, From::Hand(_) | From::Top))
    }
    pub(super) fn offer_used(&mut self, giver: CardId, p: u8) {
        if !self.def(giver).r.offer.as_ref().is_some_and(|o| o.once) { return }
        if let Some(m) = self.bf.iter().find(|m| m.ctrl == p && m.card == giver && !self.named.offered.contains(&m.id)) { self.named.offered.push(m.id) }
    }

    // ---- Rooms
    /// A Room enters: only the door that was paid for is open, and none if it wasn't cast.
    pub(super) fn room_enters(&mut self, i: usize, cast: bool, x: i32) {
        let Some([right, _, shut]) = &self.def(self.bf[i].card).r.room else { return };
        if cast && x != 1 { return }
        let new = self.db.index[if cast { right } else { shut }];
        self.turn_into(i, new);
    }
    /// The trigger of the door that was opened by casting it.
    pub(super) fn room_opened(&mut self, id: u32, x: i32) {
        let Some(i) = self.idx(id) else { return };
        let v = self.view(i);
        self.emit_n(Ev::Opened, v, v.ctrl, if x == 1 { RIGHT } else { LEFT });
    }

    // ---- the next spell
    /// p has cast an instant or sorcery: the copies that were promised for it.
    pub(super) fn echoed(&mut self, p: u8, card: CardId, x: i32) {
        if self.def(card).types & (INSTANT | SORCERY) == 0 { return }
        let n: Vec<i32> = self.named.echoes.iter().filter(|e| e.0 == p).map(|e| e.1).collect();
        self.named.echoes.retain(|e| e.0 != p);
        for n in n { if n > 0 { say!(self, "    {} is copied", self.def(card).name); self.spell_copies(p, card, x, n) } }
    }

    // ---- effects
    pub(super) fn apply_names2(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let (me, about) = (c.ctrl, Some(c.src.card));
        match fx {
            Fx::Lasts { kw, p, t, to, until } => {
                let (p, t) = (self.num(p, c), self.num(t, c));
                let at = self.moment();
                for id in self.sel_perms(None, to, c) {
                    let Some(i) = self.idx(id) else { continue };
                    say!(self, "    {} {} for a while", self.def(self.bf[i].card).name, if kw.0 == 0 { format!("gets {p:+}/{t:+}") } else { format!("has {}", kw_words(kw.0)) });
                    self.named.lent.push(Lent { id, kw: kw.0, p, t, by: me, till: *until, made: self.turn, src: c.src.id, at });
                }
            }
            Fx::Cellar => { say!(self, "    {} may cast spells from the graveyard this turn", self.name(me)); self.named.cellar.push(me) }
            Fx::Muck => { say!(self, "    Swamps make {{B}} more until end of turn"); self.named.mucks += 1 }
            Fx::Perdition => {
                let Some(i) = self.idx(c.src.id) else { return };
                let t = self.bf[i].t;
                let of: Vec<u8> = self.opps(me).into_iter().filter(|&q| !self.veiled(q)).collect();
                let Some(q) = self.choose_player(me, "Exchange life with which opponent?", about, &of, |g| of.iter().copied().max_by_key(|&q| (g.pl[q as usize].life, q))) else { return };
                self.crime(me);
                let l = self.pl[q as usize].life;
                if self.pl[q as usize].fixed.is_some() || self.pl[q as usize].aegis.is_some() || self.named.no_loss && t < l { return }
                say!(self, "    {} has {t} life now, the toughness of {} is {l}", self.name(q), self.def(self.bf[i].card).name);
                if t < l { self.lose_life(q, l - t) } else { self.gain(q, t - l) }
                // (that is its base toughness for good: counters and bonuses come on top)
                if let Some(i) = self.idx(c.src.id) { let p = self.bf[i].base[0]; self.bf[i].shapes.push(blocks::Shape { pt: Some([p, l]), lasting: true, ..Default::default() }) }
            }
            Fx::Active { fx } => {
                let mut k = Ctx { ctrl: self.active, src: c.src, it: c.it, that: c.that, x: c.x, n: c.n, used: vec![], counting: false };
                self.run(fx, &mut k);
            }
            Fx::NextCopies { n } => {
                let n = self.num(n, c);
                say!(self, "    the next instant or sorcery {} casts this turn is copied {n} time{}", self.name(me), if n == 1 { "" } else { "s" });
                if n > 0 { self.named.echoes.push((me, n)) }
            }
            Fx::EachColor { to } => for id in self.aim_perms(None, "Protection for which #?", to, c) {
                let Some(i) = self.idx(id) else { continue };
                say!(self, "    {} has protection from each color", self.def(self.bf[i].card).name);
                self.bf[i].tprot |= 31;
            },
            Fx::CallOver => {
                let all: Vec<CardId> = self.at_home(me).map(|x| x.1).collect();
                let of: Vec<Option<CardId>> = all.iter().copied().map(Some).chain([None]).collect();
                let k = self.ask_each(me, "Put your commander onto the battlefield until the end of the turn?", about, of.len(), |_, k| or_none(of[k].map(Pick::Card)), |g, k| if let Some(card) = of[k] { g.call_over(me, card) });
                if let Some(card) = of[k] { self.call_over(me, card) }
            }
            Fx::SearchCast { f } => {
                self.before_search(me);
                let q = me as usize;
                let mut all: Vec<CardId> = self.pl[q].library[self.search_from(me)..].iter().copied().filter(|&k| self.fits(f, &self.card_view(k, me), me, 0) && self.castable_free(me, k)).collect();
                all.sort();
                all.dedup();
                let go = |g: &mut Game, k: Option<CardId>| {
                    if let Some(k) = k { g.take_out(me, k); }
                    g.shuffle_library(me);
                    if let Some(k) = k { g.cast_free(me, k, me, After::Graveyard, false, false) }
                };
                let of: Vec<Option<CardId>> = all.into_iter().map(Some).chain([None]).collect();
                let k = self.ask_each(me, "Search for which card and cast it?", about, of.len(), |_, k| or_none(of[k].map(Pick::Card)), |g, k| go(g, of[k]));
                go(self, of[k]);
            }
            Fx::AirbendOne { f } => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.fits_at(f, i, me, 0) && g.targetable(i, me)).collect::<Vec<_>>();
                let w = self.weights(me);
                let worth = |g: &Game, i: usize| g.perm_value(i) * w[g.side(i) as usize] - 2.0;
                let Some(i) = self.choose_perm(me, "Airbend which #?", about, true, of, |g| of(g).into_iter().filter(|&i| g.side(i) != me && worth(g, i) > 0.0).max_by(|&a, &b| worth(g, a).total_cmp(&worth(g, b)))) else { return };
                let Some(i) = self.targeted(i, me) else { return };
                self.airbent(i);
            }
            Fx::Cling => {
                let (card, t) = (c.src.real, c.it.id);
                let q = c.src.owner as usize;
                let Some(j) = self.idx(t) else { return };
                let Some(k) = self.pl[q].gy.iter().rposition(|&x| x == card) else { return };
                if !self.def(card).r.equip.as_ref().is_some_and(|e| self.wearable(e, j, me)) { return }
                self.pl[q].gy.remove(k);
                say!(self, "    {} returns, attached to {}", self.def(card).name, self.def(self.bf[j].card).name);
                (self.place, self.aura_to) = (Some(Place::Graveyard), Some(t));
                self.enter(card, q as u8, me, 0, false, false, None);
                self.aura_to = None;
            }
            Fx::AllLive => {
                say!(self, "    no player loses life this turn");
                self.named.no_loss = true;
                for q in self.pl.iter_mut().filter(|q| q.alive) { q.hexed = true }
            }
            Fx::Unlock { name, door } => {
                let Some(i) = self.idx(c.src.id) else { return };
                let new = self.db.index[name];
                say!(self, "    unlocks a door: {name}");
                self.turn_into(i, new);
                self.refresh();
                let Some(i) = self.idx(c.src.id) else { return };
                let v = self.view(i);
                self.emit_n(Ev::Opened, v, me, *door);
                if self.def(new).r.act.iter().all(|a| !matches!(a.fx.first(), Some(Fx::Unlock { .. }))) { self.emit_n(Ev::Opened, v, me, LEFT + RIGHT) }
            }
            _ => unreachable!(),
        }
    }
    /// The permanent at i is airbent.
    pub(super) fn airbent(&mut self, i: usize) {
        let (id, card, q, token) = (self.bf[i].id, self.bf[i].real(), self.bf[i].owner, self.view(i).token);
        say!(self, "    {} is airbent", self.def(self.bf[i].card).name);
        self.leave(i, How::Exile);
        if token || self.idx(id).is_some() { return }
        let l = &mut self.pl[q as usize].gone;
        let Some(k) = l.iter().rposition(|&x| x == card) else { return };
        l.remove(k);
        self.pl[q as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: q, any: false, by: named::AIRBENT });
    }
    fn call_over(&mut self, me: u8, card: CardId) {
        if !self.call_out(me, card) { return }
        say!(self, "    {} comes for a turn", self.def(card).name);
        let id = self.enter(card, me, me, 0, false, true, None);
        let at = self.moment();
        self.named.lent.push(Lent { id, kw: HASTE, p: 0, t: 0, by: me, till: Till::Ever, made: self.turn, src: 0, at });
        self.named.called.push(id);
    }
    /// The next end step has begun: whoever was called goes home.
    pub(super) fn sent_home(&mut self) {
        self.glimpses_end();
        self.betrayal_ends();
        // --- named5
        self.wraiths_go();
        self.feathers_fall();
        for id in std::mem::take(&mut self.named.called) {
            let Some(i) = self.idx(id) else { continue };
            say!(self, "    {} returns to the command zone", self.def(self.bf[i].real()).name);
            self.leave(i, How::Exile);
        }
    }

    // ---- for tests
    #[cfg(test)]
    pub fn echoes(&self) -> usize { self.named.echoes.len() }
}
