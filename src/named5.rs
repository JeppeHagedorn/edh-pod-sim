//! Cards by name, the fifth round: many small rules of a card or two. What it remembers is `Fifth` (`named.fifth`, src/named.rs); the entries are in data/cards/common.json, the tests in
//! src/tests/named5.rs. A child module of game.rs; what has to be looked for goes by `any.named` (`fifth` in db.rs).
use super::*;
use crate::human::Pick;
use crate::say;

/// What these rules remember.
#[derive(Clone, Default)]
pub(crate) struct Fifth {
    /// who gives the next creature spell of this turn hexproof, by bit
    guises: u8,
    /// whose emblem has countered a spell this turn: whose, the entry
    foiled: Vec<(u8, CardId, u8)>,
    /// suspected creatures
    suspects: Vec<u32>,
    /// who can't attack whom this combat (until the turn ends)
    kept_from: Vec<(u32, u8)>,
    /// who can't cast spells with this name, until whose next turn
    unspoken: Vec<(u8, CardId, u8)>,
    /// what stays tapped, as long as which permanent is there under whose control
    held: Vec<(u32, u32, u8)>,
    /// the next such spell of this player has flash / is free; such spells cost less this turn; the next one has convoke (by bit)
    flash: Vec<(u8, &'static Filter)>,
    free: Vec<(u8, &'static Filter)>,
    less: Vec<(u8, &'static Filter, i32)>,
    pub(super) convoke: u8,
    /// what these players' opponents can't aim at this turn
    offs: Vec<(u32, u8)>,
    /// what has become tapped this turn, and whether that was just now for the first time
    tapped: Vec<u32>,
    first: bool,
    /// permanents that untapped in the untap step, and whether their triggers are still to come
    woke: i32,
    waking: bool,
    /// +1/+1 counters put on their own creatures this turn, by player / Treasures and snow permanents that paid for the last spell
    grown: [i32; 8],
    golds: [i32; 8],
    snow: i32,
    /// who has activated an ability of such a permanent this turn, by the one that made it cheaper
    acted: Vec<u32>,
    /// who has attacked with a creature this turn, by bit / whose first target of an ability this turn is over
    raided: u8,
    aimed: u8,
    /// each player's life total while it can't change, if a permanent says so
    pinned: u8,
    /// creatures that dealt combat damage to a player this turn, as they were
    hits: Vec<(View, u8)>,
    /// cards with a silver counter: whose, which
    silver: Vec<(u8, CardId)>,
    /// (cards of which only one may be played) the next number
    packs: u32,
    /// tokens that go at the next end step, unless this creature bears the Ring
    wraiths: Vec<(u32, u32)>,
    /// creatures for which damage becomes counters this turn
    growers: Vec<u32>,
    /// milled this turn: whose graveyard, which card
    milled: Vec<(u8, CardId)>,
    // ---- src/names5.rs
    /// what the next creatures or planeswalkers enter as, and when the first of them did (`State::wave`)
    pub(super) mirrored: Option<(Box<Perm>, Option<u32>)>,
    /// the spell that is being caught goes into its owner's library
    pub(super) relegated: bool,
    /// (tokens) what the present effect creates for this player instead / while those are created / who has created tokens this turn, by bit
    pub(super) twinning: Option<(u8, Option<u32>)>,
    pub(super) twinning_now: bool,
    pub(super) created: u8,
    /// the spell with deathtouch and lifelink / spells that come back at the end step, and those that wait for it: whose, which
    pub(super) deadly: Option<CardId>,
    pub(super) plumes: Vec<(u8, CardId)>,
    pub(super) feathers: Vec<(u8, CardId)>,
    /// everybody attacks to the left (or right), until the next turn of this player / who chooses how creatures attack and block this turn
    pub(super) heading: Option<(bool, u8)>,
    pub(super) warcraft: Option<u8>,
    /// Havengul Lich: which permanent, which card it has made castable this turn / whose activated abilities it has
    pub(super) havens: Vec<(u32, CardId)>,
    pub(super) skills: Vec<(u32, CardId)>,
    /// discarded this turn, and at once with what (`State::wave`)
    pub(super) tossed: Vec<(u8, CardId, u32)>,
    /// the next card that enters with a finality counter / what is sacrificed for the spell that is being cast
    pub(super) finals: Option<CardId>,
    pub(super) offered: Option<u32>,
    /// creatures that were dealt damage this turn by what this permanent notes: which permanent, which creature
    pub(super) bitten: Vec<(u32, u32)>,
}

/// (`Playable::by`) one of several cards, of which only one may be cast: in a graveyard this turn (`MUGGED`), or in exile (`PACK`)
const MUGGED: u32 = 1 << 23;
const PACK: u32 = 1 << 22;
pub(super) fn one_of(by: u32) -> bool { (MUGGED..MUGGED + 4096).contains(&by) || (PACK..PACK + 4096).contains(&by) }
pub(super) fn muggable(by: u32) -> bool { (MUGGED..MUGGED + 4096).contains(&by) }

impl Game {
    // ---- turns
    pub(super) fn named5_turn(&mut self, p: u8) {
        let old = std::mem::take(&mut self.named.fifth);
        self.named.fifth = Fifth { suspects: old.suspects, unspoken: old.unspoken.into_iter().filter(|x| x.2 != p).collect(), held: old.held, pinned: old.pinned, silver: old.silver, packs: old.packs, wraiths: old.wraiths, heading: old.heading.filter(|x| x.1 != p), feathers: old.feathers, ..Default::default() };
        let ids: Vec<u32> = self.bf.iter().map(|m| m.id).collect();
        self.named.fifth.suspects.retain(|x| ids.contains(x));
    }
    /// A turn of p's ends.
    pub(super) fn named5_ends(&mut self, _p: u8) { self.named.fifth.offs.clear() }
    /// The next end step has begun: the Wraiths of Sauron go.
    pub(super) fn wraiths_go(&mut self) {
        for (id, by) in std::mem::take(&mut self.named.fifth.wraiths) {
            if self.idx(by).is_some_and(|i| self.bf[i].kw & BEARER != 0) { continue }
            if let Some(i) = self.idx(id) { say!(self, "    {} is exiled", self.def(self.bf[i].card).name); self.leave(i, How::Exile) }
        }
    }
    /// The untap step is over: so many permanents untapped.
    pub(super) fn woke_up(&mut self, n: usize) { (self.named.fifth.woke, self.named.fifth.waking) = (n as i32, true) }
    pub(super) fn woken_up(&mut self) { self.named.fifth.waking = false }

    // ---- what is looked for
    pub(super) fn fifth_num(&self, n: &Num, c: &Ctx) -> i32 {
        match n {
            Num::ThirdUp(k) => (self.num(k, c) + 2).div_euclid(3),
            Num::Pow2(k) => 1 << self.num(k, c).clamp(0, 12),
            Num::ItGap => { let v = self.idx(c.it.id).map_or(c.it, |i| self.view(i)); (v.p - v.t).abs() }
            Num::SrcKinds => self.idx(c.src.id).map_or(0, |i| self.kinds_on(&self.bf[i]).len() as i32),
            Num::Rad => self.pl[c.ctrl as usize].rad,
            Num::AllRad => self.pl.iter().filter(|q| q.alive).map(|q| q.rad).sum(),
            Num::Hits => self.named.third.hits_of(c.ctrl),
            Num::OppsStruck => self.opps(c.ctrl).into_iter().filter(|q| self.named.fifth.hits.iter().any(|x| x.1 == *q)).count() as i32,
            Num::HurtTurn => self.pl[c.ctrl as usize].dmg_turn,
            Num::Mutated => self.idx(c.src.id).map_or(0, |i| self.bf[i].pile.len().saturating_sub(1) as i32),
            Num::GrownTurn => self.named.fifth.grown[c.ctrl as usize & 7],
            Num::GoldPaid => self.named.fifth.golds[c.ctrl as usize & 7],
            Num::SnowPaid => self.named.fifth.snow,
            Num::WokeTurn => self.named.fifth.woke,
            Num::Silvers => self.named.fifth.silver.iter().filter(|x| x.0 == c.ctrl).count() as i32,
            Num::UnderMv => self.stack.last().map_or(0, |s| self.def(s.card).mv + s.x.max(0) * self.def(s.card).cost.x as i32),
            Num::MarkedGy => self.idx(c.src.id).and_then(|i| self.bf[i].mark).map_or(0, |q| self.pl[q as usize].gy.len() as i32),
            _ => 0,
        }
    }
    pub(super) fn fifth_cond(&self, k: &Cond) -> bool {
        match k {
            Cond::FirstTap => self.named.fifth.first,
            Cond::UntapStep => self.named.fifth.waking,
            Cond::InCombat => self.phase == Phase::Combat,
            Cond::Creatureless => (0..self.pl.len() as u8).any(|q| self.pl[q as usize].alive && !self.bf.iter().any(|m| m.ctrl == q && m.types & CREATURE != 0)),
            Cond::PoisonedAttacked => self.bf.iter().any(|m| m.attacking.is_some_and(|q| self.pl[q as usize].poison > 0) && m.at == 0),
            _ => false,
        }
    }
    pub(super) fn fits_fifth(&self, w: crate::db::Fifth, v: &View, me_id: u32) -> bool {
        use crate::db::Fifth as W;
        let on = || self.idx(me_id).map_or(0, |i| self.bf[i].attached);
        match w {
            W::Freerunning => self.def(v.card).r.other.as_ref().is_some_and(|k| k.name == "freerunning"),
            W::Bitten => self.named.fifth.bitten.contains(&(me_id, v.id)),
            W::Suspected => self.named.fifth.suspects.contains(&v.id),
            W::OnBearer => { let t = on(); t != 0 && self.idx(v.id).is_some_and(|i| self.bf[i].attached == t) }
            W::UnderBearer => { let t = on(); t != 0 && self.idx(t).is_some_and(|i| self.bf[i].attached == v.id) }
            W::KinBearer => self.idx(on()).is_some_and(|i| { let b = self.view(i); b.id != v.id && (b.subs & v.subs & !self.db.other_types != 0 || b.kw & CHANGELING != 0 || v.kw & CHANGELING != 0 || { let k = |c: CardId| &self.def(c).kinds; k(b.card).iter().any(|x| k(v.card).contains(x)) }) }),
            // (cards of one name aren't told apart)
            W::Milled => self.named.log.iter().any(|x| x.0 == Ev::Sunk && x.1.card == v.card) || self.named.fifth.milled.contains(&(v.owner, v.card)),
            W::InPlay => v.id != 0 && self.idx(v.id).is_some(),
            W::Devoid => self.def(v.card).text.starts_with("Devoid"),
        }
    }
    /// What p's card is besides, wherever it is.
    pub(super) fn seen_as(&self, v: &mut View, p: u8) {
        for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank) {
            let r = &self.def(m.card).r;
            if r.one_kind && v.types & CREATURE != 0 { v.subs = v.subs & self.db.other_types | self.deck(p).tribe; v.kw &= !CHANGELING }
            if let Some((f, types, sub)) = &r.casts_as {
                if !self.fits(f, v, p, m.id) { continue }
                v.types |= types.split_whitespace().filter_map(type_bit).fold(0, |a, b| a | b);
                if !sub.is_empty() { v.subs |= self.db.sub_bit(sub) }
            }
        }
    }
    pub(super) fn umbra_mystic(&self, i: usize) -> bool { self.any.named && self.bf.iter().any(|m| m.ctrl == self.bf[i].ctrl && !m.blank && self.def(m.card).r.umbras) }
    pub(super) fn floored_while(&self, q: u8) -> bool {
        self.any.lasting && self.rulings().into_iter().any(|(p, k, id, _)| p == q && self.def(k).r.floor_if.as_ref().is_some_and(|c| self.cond(c, &self.ruling_ctx(p, k, id))))
            || self.bf.iter().any(|m| m.ctrl == q && !m.blank && self.def(m.card).r.floor_if.is_some() && self.holds_for(m, &self.def(m.card).r.floor_if))
    }
    /// The last part of `refresh` for these rules.
    pub(super) fn refresh_named5(&mut self) {
        for p in 0..self.pl.len() as u8 {
            let bit = 1 << (p & 7);
            let on = self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.fixed_life);
            let q = &mut self.pl[p as usize];
            if on && q.fixed.is_none() { q.fixed = Some(q.life); self.named.fifth.pinned |= bit }
            if !on && self.named.fifth.pinned & bit != 0 { q.fixed = None; self.named.fifth.pinned &= !bit }
        }
        if !self.named.fifth.suspects.is_empty() { for m in &mut self.bf { if self.named.fifth.suspects.contains(&m.id) && m.types & CREATURE != 0 { m.kw |= MENACE | CANT_BLOCK } } }
        // (for its own player that is hexproof)
        for k in 0..self.bf.len() {
            if self.bf[k].blank || self.bf[k].attached == 0 || !self.def(self.bf[k].card).r.keeps_off { continue }
            if let Some(j) = self.idx(self.bf[k].attached) { if self.bf[j].ctrl == self.bf[k].ctrl { self.bf[j].kw |= HEXPROOF } }
        }
    }
    /// Something enters under p's control: what it is besides (Displaced Dinosaurs).
    pub(super) fn enters_shaped(&mut self, i: usize) {
        let (p, id) = (self.bf[i].ctrl, self.bf[i].id);
        let of: Vec<&'static crate::db::EnterShape> = self.bf.iter().filter(|m| m.ctrl == p && m.id != id && !m.blank).filter_map(|m| self.def(m.card).r.enter_shape.as_ref().filter(|e| self.fits_at(&e.f, i, p, m.id))).collect();
        for e in of {
            let types = e.types.split_whitespace().filter_map(type_bit).fold(0, |a, b| a | b);
            let subs = if e.sub.is_empty() { 0 } else { self.db.sub_bit(&e.sub) };
            self.bf[i].shapes.push(blocks::Shape { types, subs, pt: e.pt, lasting: true, ..Default::default() });
            say!(self, "    {} enters as a {} as well", self.def(self.bf[i].card).name, e.sub);
            self.refresh();
        }
    }
    /// It enters with counters by the roll of X dice.
    pub(super) fn dice_grow(&mut self, i: usize, x: i32) {
        let d = self.def(self.bf[i].card).r.dice_counters;
        if d <= 0 || x <= 0 || self.bf[i].blank { return }
        let (p, id) = (self.bf[i].ctrl, self.bf[i].id);
        let n: i32 = self.dice(p, x, d).into_iter().sum();
        say!(self, "    {n} in all");
        if let Some(i) = self.idx(id) { let n = if self.any.grows { self.grown(i, n) } else { n }; self.bf[i].counters += n; self.refresh() }
    }
    /// It enters only if so many permanents are sacrificed for it (Lotus Vale).
    pub(super) fn sac_in(&mut self, p: u8, card: CardId) -> bool {
        let Some(k) = &self.def(card).r.sac_in else { return true };
        let n = self.num(&k.n, &self.ctx(p, self.card_view(card, p))).max(0) as usize;
        let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.fits_at(&k.f, i, p, 0) && g.bf[i].ctrl == p && g.sacrificable(i)).map(|i| g.bf[i].id).collect::<Vec<_>>();
        let all = of(self);
        if all.len() < n { say!(self, "    {} goes to the graveyard: nothing to sacrifice for it", self.def(card).name); return false }
        if self.is_human(p) && !self.choose_may(p, &format!("Sacrifice {n} for {}? (Else it goes to the graveyard.)", self.def(card).name), Some(card), |_| true) { return false }
        let mut order: Vec<(f32, u32)> = all.iter().map(|&x| { let i = self.idx(x).unwrap(); (self.perm_value(i) + self.def(self.bf[i].card).r.mana.iter().map(|a| a.n as f32).fold(0.0, f32::max), x) }).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let ids = self.choose_perms(p, "Sacrifice which #?", Some(card), |_| all.clone(), n, n, |_| order[..n].iter().map(|x| x.1).collect());
        for &x in &ids { if let Some(i) = self.idx(x) { say!(self, "    sacrifices {}", self.def(self.bf[i].card).name) } }
        self.go_together(&ids, How::Sacrifice, true);
        true
    }
    /// Would the pilot rather not play this land now?
    pub(crate) fn dear_land(&self, p: u8, card: CardId) -> bool {
        self.any.named && self.def(card).r.sac_in.as_ref().is_some_and(|k| {
            let n = self.num(&k.n, &self.ctx(p, self.card_view(card, p))) as usize;
            // (two lands for one that makes as much: only with more of them)
            self.many(p, &k.f, 0).len() < n || self.lands(p) < 2 + n as i32 && self.def(card).r.mana.iter().all(|a| a.n < 3)
        })
    }

    // ---- costs
    pub(super) fn least_three(&self) -> bool { self.bf.iter().any(|m| !m.blank && !m.tapped && self.def(m.card).r.min_three) }
    /// What p's spell costs after everything else (`k`).
    pub(super) fn last_word(&self, p: u8, card: CardId, from: From, x: i32, k: Cost) -> Cost {
        let mut k = k;
        let f = &self.named.fifth;
        if !f.free.is_empty() || !f.less.is_empty() || self.rare_less(p) {
            let v = self.view_from(card, p, from);
            if x <= 0 && x != SNEAK && f.free.iter().any(|e| e.0 == p && self.fits(e.1, &v, p, 0)) { k = Cost { x: k.x, ..Cost::default() } }
            let mut less: i32 = f.less.iter().filter(|e| e.0 == p && self.fits(e.1, &v, p, 0)).map(|e| e.2).sum();
            for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank && !m.kept.is_empty() && self.def(m.card).r.shares_less) {
                less += (v.types & !BASIC & m.kept.iter().fold(0, |a, x| a | self.def(x.0).types)).count_ones() as i32;
            }
            k.g = (k.g as i32 - less).max(0) as u8;
        }
        // (src/names5.rs)
        if x == 1 && self.def(card).r.offering { if let Some(id) = self.offered(p, card) { k = self.offering(k, id) } }
        if k.mv() < 3 && self.least_three() { k.g += (3 - k.mv()) as u8 }
        k
    }
    fn rare_less(&self, p: u8) -> bool { self.bf.iter().any(|m| m.ctrl == p && self.def(m.card).r.shares_less) }
    /// Nobody can pay life for spells and abilities.
    pub(super) fn pays_no_life(&self) -> bool { self.any.named && self.bf.iter().any(|m| !m.blank && self.def(m.card).r.no_pay.is_some()) }
    /// The permanent at i can't be sacrificed now: as a cost, or because of somebody else's spell or ability.
    pub(super) fn keeps_it(&self, i: usize) -> bool {
        match self.now {
            None => self.bf.iter().any(|m| !m.blank && self.def(m.card).r.no_pay.as_ref().is_some_and(|f| self.fits_at(f, i, m.ctrl, m.id))),
            Some(x) => x.4.ctrl != self.bf[i].ctrl && self.bf.iter().any(|m| m.ctrl == self.bf[i].ctrl && !m.blank && self.def(m.card).r.no_edict),
        }
    }
    pub(super) fn loyal_plus(&self, p: u8) -> i32 { if !self.any.named { return 0 } self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| self.def(m.card).r.loyal_plus).sum() }
    pub(super) fn surveils_more(&self, p: u8) -> i32 { if !self.any.named { return 0 } self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| self.def(m.card).r.surveil_more).sum() }
    /// An emblem of p's gives instants and sorceries retrace.
    pub(super) fn retraced(&self, p: u8, card: CardId) -> bool { self.any.named && self.def(card).types & (INSTANT | SORCERY) != 0 && self.pl[p as usize].emblems.iter().any(|&k| self.def(k).r.retraces) }
    pub(super) fn crew_to(&self, p: u8) -> Option<i32> { self.bf.iter().filter(|m| m.ctrl == p && !m.blank).filter_map(|m| self.def(m.card).r.crew_to).min() }
    /// So much less for the first ability of this permanent's kind this turn.
    pub(super) fn first_act(&self, i: usize) -> i32 {
        let p = self.bf[i].ctrl;
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank && !self.named.fifth.acted.contains(&m.id)).filter_map(|m| self.def(m.card).r.first_act_less.as_ref().filter(|k| self.fits_at(&k.f, i, p, m.id))).map(|k| self.num(&k.n, &self.ctx(p, self.view(i)))).sum()
    }
    pub(super) fn acted(&mut self, p: u8, v: &View) {
        let of: Vec<u32> = self.bf.iter().filter(|m| m.ctrl == p && self.def(m.card).r.first_act_less.as_ref().is_some_and(|k| self.fits(&k.f, v, p, m.id))).map(|m| m.id).collect();
        self.named.fifth.acted.extend(of);
    }
    /// What paid for p's spell: Treasures that are gone, snow permanents.
    pub(super) fn paid_with(&mut self, p: u8, gone: &[u32], snow: &[u32]) {
        self.named.fifth.golds[p as usize & 7] = gone.iter().filter_map(|&id| self.idx(id)).filter(|&i| self.bf[i].gilded || self.def(self.bf[i].card).kind_of("Treasure")).count() as i32;
        self.named.fifth.snow = snow.len() as i32;
    }

    // ---- casting, attacking, aiming
    pub(super) fn flash_next(&self, p: u8, card: CardId) -> bool { self.named.fifth.flash.iter().any(|x| x.0 == p && self.fits(x.1, &self.card_view(card, p), p, 0)) }
    /// p can't cast this card: a Reflector Mage, or an Angelic Arbiter after an attack.
    pub(super) fn unspoken(&self, p: u8, card: CardId) -> bool {
        self.named.fifth.unspoken.iter().any(|x| x.0 == p && self.def(x.1).called() == self.def(card).called())
            || self.named.fifth.raided >> (p & 7) & 1 == 1 && self.bf.iter().any(|m| m.ctrl != p && !m.blank && self.def(m.card).r.arbiter)
    }
    /// A spell of p's was cast: it was the next one.
    pub(super) fn cast_fifth(&mut self, p: u8, v: &View) {
        for k in 0..2 {
            let l = if k == 0 { &self.named.fifth.flash } else { &self.named.fifth.free };
            if let Some(n) = l.iter().position(|x| x.0 == p && self.fits(x.1, v, p, 0)) { if k == 0 { self.named.fifth.flash.remove(n); } else { self.named.fifth.free.remove(n); } }
        }
        self.named.fifth.convoke &= !(1 << (p & 7));
        // (an earlier one of the same name was countered)
        self.named.fifth.plumes.retain(|x| *x != (p, v.card));
        if !self.named.fifth.havens.is_empty() && v.types & CREATURE != 0 { self.lich_learns(v) }
    }
    /// It can't attack q now.
    pub(super) fn held_back(&self, m: &Perm, q: u8) -> bool {
        self.named.fifth.kept_from.contains(&(m.id, q)) || self.named.fifth.heading.is_some() && self.wrong_way(m.ctrl, q) || self.pl[m.ctrl as usize].cast_all > 0 && self.bf.iter().any(|o| o.ctrl != m.ctrl && !o.blank && self.def(o.card).r.arbiter)
    }
    pub(crate) fn out_of_reach(&self, i: usize, by: u8) -> bool {
        let id = self.bf[i].id;
        self.named.fifth.offs.iter().any(|x| x.0 == id && x.1 != by) || self.bf.iter().any(|a| a.attached == id && a.ctrl != by && !a.blank && self.def(a.card).r.keeps_off)
    }
    /// The attackers are declared.
    pub(super) fn fifth_attack(&mut self) { self.named.fifth.raided |= 1 << (self.active & 7) }
    /// What can't attack (or block) alone doesn't.
    pub(super) fn not_alone(&self, a: Vec<(u32, u8)>) -> Vec<(u32, u8)> {
        if a.len() == 1 && self.any.named && self.idx(a[0].0).is_some_and(|i| !self.bf[i].blank && self.def(self.bf[i].card).r.no_solo) { vec![] } else { a }
    }
    pub(super) fn no_lone_block(&self, q: u8, blocks: &mut [(u32, u8, Vec<u32>)]) {
        let all: Vec<u32> = blocks.iter().filter(|b| b.1 == q).flat_map(|b| b.2.iter().copied()).collect();
        if all.len() == 1 && self.idx(all[0]).is_some_and(|i| !self.bf[i].blank && self.def(self.bf[i].card).r.no_solo) { for b in blocks.iter_mut().filter(|b| b.1 == q) { b.2.clear() } }
    }
    pub(super) fn tied_up(&self) -> Vec<u32> { self.named.fifth.held.iter().filter(|x| self.idx(x.1).is_some_and(|i| self.bf[i].ctrl == x.2)).map(|x| x.0).collect() }
    /// Permanent `id` becomes tapped.
    pub(super) fn first_tap(&mut self, id: u32) {
        self.named.fifth.first = !self.named.fifth.tapped.contains(&id);
        if self.named.fifth.first { self.named.fifth.tapped.push(id) }
    }
    /// n +1/+1 counters were put on the creature at i.
    pub(super) fn grew(&mut self, i: usize, n: i32) {
        let q = self.bf[i].ctrl;
        if self.bf[i].types & CREATURE != 0 && self.putter(q) == q { self.named.fifth.grown[q as usize & 7] += n }
    }
    pub(super) fn fifth_hit(&mut self, src: &View, q: u8) { self.named.fifth.hits.push((*src, q)) }
    /// A player or permanent becomes the target of an ability of p's.
    pub(super) fn mischief(&mut self, p: u8) {
        if self.named.fifth.aimed >> (p & 7) & 1 == 1 { return }
        let n = self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.mischief).count();
        if n == 0 { return }
        self.named.fifth.aimed |= 1 << (p & 7);
        say!(self, "    {} draws a card for the target", self.name(p));
        self.draw(p, n as i32);
    }

    // ---- one of several cards
    pub(super) fn one_open(&self, e: &Playable) -> bool { !muggable(e.by) || self.pl[e.owner as usize].gy.contains(&e.card) }
    /// The card at i in p's exile is cast: the others that came with it stay where they are. Is it exiled afterwards?
    pub(super) fn one_taken(&mut self, p: u8, i: usize) -> bool {
        let (card, o, by) = { let e = &self.pl[p as usize].exile[i]; (e.card, e.owner as usize, e.by) };
        if muggable(by) { if let Some(k) = self.pl[o].gy.iter().rposition(|&x| x == card) { self.pl[o].gy.remove(k); } }
        self.named.fifth.packs |= 1 << 31;
        false
    }
    /// ... once it is out of there: the others can't be played any more.
    pub(super) fn pack_closed(&mut self, p: u8, by: u32) {
        if !one_of(by) { return }
        let q = &mut self.pl[p as usize];
        let left: Vec<(CardId, u8)> = q.exile.iter().filter(|e| e.by == by).map(|e| (e.card, e.owner)).collect();
        q.exile.retain(|e| e.by != by);
        if !muggable(by) { for (k, o) in left { self.pl[o as usize].gone.push(k) } }
    }

    pub(super) fn grows_by(&self, id: u32) -> bool { self.named.fifth.growers.contains(&id) }

    // ---- dice
    /// p rolls so many dice with that many sides; one more is rolled for each Barbarian Class and the like, and the lowest results are ignored.
    pub(super) fn dice(&mut self, p: u8, n: i32, sides: i32) -> Vec<i32> {
        if n <= 0 { return vec![] }
        let more = if self.any.named { self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.extra_die).count() as i32 } else { 0 };
        let mut all: Vec<i32> = (0..n.min(200) + more).map(|_| 1 + self.rng.below(sides as usize) as i32).collect();
        if more > 0 {
            say!(self, "    rolls {} (the lowest {} ignored)", all.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "), if more == 1 { "one is".into() } else { format!("{more} are") });
            for _ in 0..more { let k = (0..all.len()).min_by_key(|&k| all[k]).unwrap(); all.remove(k); }
        }
        all
    }
    pub(super) fn die(&mut self, p: u8, sides: i32) -> i32 { self.dice(p, 1, sides)[0] }
    /// The creature at i was cast: the next one had hexproof until its player's next turn.
    pub(super) fn guised(&mut self, i: usize) {
        let p = self.bf[i].ctrl;
        if self.named.fifth.guises >> (p & 7) & 1 == 0 { return }
        self.named.fifth.guises &= !(1 << (p & 7));
        self.bf[i].guise.0 |= HEXPROOF;
        self.refresh();
    }
    /// An emblem counters the first spell of each opponent each turn (Jace, Unraveler of Secrets).
    pub(super) fn foiled_by_rule(&mut self, p: u8, v: &View) -> bool {
        if !self.any.lasting { return false }
        let Some((q, k)) = self.rulings().into_iter().filter(|x| x.0 != p && !self.named.fifth.foiled.contains(&(x.0, x.1, p))).find(|x| self.def(x.1).r.foils.as_ref().is_some_and(|f| self.fits(f, v, x.0, 0))).map(|x| (x.0, x.1)) else { return false };
        // (only the first spell of the turn)
        if self.pl[p as usize].cast_all > 1 { return false }
        self.named.fifth.foiled.push((q, k, p));
        say!(self, "    {} counters {}", self.def(k).name, self.def(v.card).name);
        (self.countered_by, self.rebuffed, self.delayed) = (Some((q, false)), false, 0);
        true
    }

    // ---- effects
    pub(super) fn apply_named5(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let (me, about) = (c.ctrl, Some(c.src.card));
        match fx {
            Fx::WalkIt => if let Some(i) = self.idx(c.it.id).filter(|&i| self.bf[i].kw & DEFENDER != 0) {
                say!(self, "    {} can attack this turn", self.def(self.bf[i].card).name);
                self.named.more.walkers.push(c.it.id);
                self.refresh();
            },
            Fx::NextGuise => self.named.fifth.guises |= 1 << (me & 7),
            Fx::OwnerDoes { fx } => {
                let q = self.idx(c.src.id).map_or(c.src.owner, |i| self.bf[i].owner);
                if !self.pl[q as usize].alive { return }
                let mut k = Ctx { ctrl: q, used: vec![], ..Game::again(c) };
                self.run(fx, &mut k);
            }
            Fx::BurstFrom { n } => {
                let n = self.num(n, c);
                let (id, v) = (c.it.id, self.idx(c.it.id).map_or(c.it, |i| self.view(i)));
                if n > 0 {
                    let w = self.weights(me);
                    let mut of: Vec<(f32, u32)> = self.open_players(me, true).into_iter().map(|q| (if q == me { -99.0 } else if self.pl[q as usize].life <= n { 60.0 } else { n as f32 * w[q as usize] + 0.5 }, PLAYER | q as u32)).collect();
                    for i in (0..self.bf.len()).filter(|&i| self.bf[i].id != id && self.bf[i].types & (CREATURE | PLANESWALKER) != 0 && self.targetable(i, me)) {
                        let m = &self.bf[i];
                        let kills = if m.types & CREATURE != 0 { m.kw & INDESTRUCTIBLE == 0 && (m.dmg + n >= m.t || v.kw & DEATHTOUCH != 0) } else { m.charge <= n };
                        of.push((if self.side(i) == me { -50.0 } else if kills { self.perm_value(i) } else { 0.0 }, m.id));
                    }
                    of.sort_by(|a, b| b.0.total_cmp(&a.0));
                    if !self.is_human(me) { of.retain(|x| x.0 > -50.0); of.truncate(4) }
                    if !of.is_empty() {
                        let go = |g: &mut Game, k: usize| {
                            let t = of[k].1;
                            if t & PLAYER != 0 { g.dmg_player((t & 7) as u8, n, &v, false); } else if let Some(i) = g.idx(t).and_then(|i| g.targeted(i, me)) { g.dmg_perm(i, n, &v); }
                        };
                        let title = format!("{} deals {n} damage to which other target?", self.def(v.card).name);
                        let k = if self.depth > 0 { 0 } else { self.ask_each(me, &title, about, of.len(), |_, k| if of[k].1 & PLAYER != 0 { Pick::Player((of[k].1 & 7) as u8) } else { Pick::Perm(of[k].1) }, go) };
                        say!(self, "    {} deals {n} damage to {}", self.def(v.card).name, if of[k].1 & PLAYER != 0 { self.name((of[k].1 & 7) as u8) } else { self.idx(of[k].1).map_or(String::new(), |i| self.def(self.bf[i].card).name.clone()) });
                        go(self, k);
                    }
                    if let Some(i) = self.idx(id) { self.dmg_perm(i, n, &v); }
                }
            }
            Fx::DoublePowerIt => if let Some(i) = self.idx(c.it.id) {
                if self.bf[i].p < HUGE { self.bf[i].tp += self.bf[i].p; self.refresh() }
                say!(self, "    {} has power {}", self.def(self.bf[i].card).name, self.bf[i].p);
            },
            Fx::AnyFree { f } => {
                let ok = |g: &Game, k: CardId| g.def(k).types & LAND == 0 && g.fits(f, &g.card_view(k, me), me, 0) && g.castable_free(me, k);
                // (where each lies: 0 the hand, 1 the graveyard, 2 exile)
                let q = &self.pl[me as usize];
                let mut all: Vec<(CardId, u8)> = q.hand.iter().map(|&k| (k, 0)).chain(q.gy.iter().map(|&k| (k, 1))).chain(q.gone.iter().map(|&k| (k, 2))).filter(|x| ok(self, x.0)).collect();
                all.sort_by_key(|x| (-self.def(x.0).mv, x.0, x.1));
                all.dedup();
                if !self.is_human(me) { all.truncate(6) }
                if all.is_empty() || self.over { return }
                let go = |g: &mut Game, k: usize| if let Some(&(card, z)) = all.get(k) {
                    let q = &mut g.pl[me as usize];
                    let of = match z { 0 => &mut q.hand, 1 => &mut q.gy, _ => &mut q.gone };
                    let Some(h) = of.iter().position(|&x| x == card) else { return };
                    of.remove(h);
                    g.place = [None, Some(Place::Graveyard), Some(Place::Exile)][z as usize];
                    g.cast_free(me, card, me, After::Graveyard, false, false);
                    g.place = None;
                };
                let words = |k: usize| all.get(k).map_or("None".to_string(), |x| format!("{} ({})", self.db.cards[x.0 as usize].name, ["hand", "graveyard", "exile"][x.1 as usize]));
                let names: Vec<String> = (0..=all.len()).map(words).collect();
                let k = self.ask_each(me, "Cast which card without paying its mana cost?", about, all.len() + 1, |_, k| Pick::Text(names[k].clone()), go);
                go(self, k);
            }
            Fx::RollSome { n, sides, odd, even, sum, sevens } => {
                let n = self.num(n, c);
                let r = self.dice(me, n, *sides);
                if r.is_empty() { return }
                say!(self, "    rolls {} (d{sides})", r.iter().map(|x| x.to_string()).collect::<Vec<_>>().join(", "));
                if self.any.leaders { for &x in &r { self.rolled(me, x) } }
                for &x in &r { if self.over { return } c.n = x; self.run(if x % 2 == 1 { odd } else { even }, c) }
                if *sevens && r.iter().filter(|&&x| x == 6).count() == 7 { static WIN: Fx = Fx::WinGame; self.apply(&WIN, c) }
                if !sum.is_empty() { c.n = r.iter().sum(); self.run(sum, c) }
            }
            Fx::RollOff => {
                let of: Vec<u8> = self.by_turn(self.players(&Sel::Players, c));
                let mut r = vec![];
                for q in of { let x = self.die(q, 20); say!(self, "    {} rolls {x}", self.name(q)); if self.any.leaders { self.rolled(q, x) } r.push((q, x)) }
                let top = r.iter().map(|x| x.1).max().unwrap_or(0);
                for (q, x) in r { if x == top && q != me { say!(self, "    it can't attack {} this combat", self.name(q)); self.named.fifth.kept_from.push((c.src.id, q)) } }
            }
            Fx::Reins => {
                let of: Vec<u8> = self.opps(me).into_iter().filter(|&q| !self.has(q, |r| r.player_hexproof)).collect();
                let force = |g: &Game, q: u8| g.bf.iter().filter(|m| m.ctrl == q && m.types & CREATURE != 0).map(|m| m.p.max(0) + 1).sum::<i32>();
                let Some(q) = self.choose_player(me, "Exchange your creatures for this turn: with whom?", Some(c.src.card), &of, |g| of.iter().copied().max_by_key(|&q| force(g, q))) else { return };
                self.crime(me);
                let of: Vec<(u32, u8)> = self.bf.iter().filter(|m| m.types & CREATURE != 0 && (m.ctrl == me || m.ctrl == q)).map(|m| (m.id, m.ctrl)).collect();
                for &(id, _) in &of { if let Some(i) = self.idx(id) { self.bf[i].wake() } }
                if q == me { return }
                say!(self, "    {} and {} exchange their creatures for this turn", self.name(me), self.name(q));
                for &(id, p) in &of { if let Some(i) = self.idx(id) { self.claim(i, if p == me { q } else { me }, true) } }
                for &(id, _) in &of { if let Some(i) = self.idx(id) { self.bf[i].tkw |= HASTE } }
                self.refresh();
            }
            Fx::Attire { from, f, n } => {
                let t = c.it.id;
                let most = self.num(n, c).max(0) as usize;
                for _ in 0..most {
                    let Some(j) = self.idx(t) else { return };
                    let q = &self.pl[me as usize];
                    let all: Vec<(CardId, bool)> = q.hand.iter().filter(|_| from.0 & crate::db::Zones::HAND != 0).map(|&k| (k, false)).chain(q.gy.iter().filter(|_| from.0 & crate::db::Zones::GRAVEYARD != 0).map(|&k| (k, true)))
                        .filter(|&(k, _)| k != c.src.card && self.fits(f, &self.card_view(k, me), me, c.src.id) && self.def(k).r.equip.as_ref().is_some_and(|q| if q.aura.is_some() { self.wearable(q, j, me) } else { self.bf[j].types & CREATURE != 0 && !self.guarded(j, self.def(k).colors, ARTIFACT) })).collect();
                    let mut all: Vec<(CardId, bool)> = all;
                    all.sort_by_key(|x| (-self.def(x.0).mv, x.0, x.1));
                    all.dedup();
                    if !self.is_human(me) { all.retain(|x| !self.def(x.0).r.equip.as_ref().unwrap().harm); all.truncate(6) }
                    if all.is_empty() { return }
                    let go = |g: &mut Game, k: usize| if let Some(&(card, gy)) = all.get(k) {
                        let l = if gy { &mut g.pl[me as usize].gy } else { &mut g.pl[me as usize].hand };
                        let Some(k) = l.iter().rposition(|&x| x == card) else { return };
                        l.remove(k);
                        g.place = gy.then_some(Place::Graveyard);
                        let aura = g.def(card).r.equip.as_ref().is_some_and(|q| q.aura.is_some());
                        if aura { g.aura_to = Some(t) }
                        let id = g.enter(card, me, me, 0, false, false, None);
                        g.aura_to = None;
                        if let (false, Some(i)) = (aura, g.idx(id)) { g.bf[i].attached = t }
                        g.refresh();
                    };
                    let k = if self.depth > 1 { 0 } else { self.ask_each(me, "Which card enters attached to it?", about, all.len() + 1, |_, k| crate::human::or_none(all.get(k).map(|x| Pick::Card(x.0))), |g, k| go(g, k)) };
                    let Some(&(card, _)) = all.get(k) else { return };
                    say!(self, "    {} enters attached to {}", self.def(card).name, self.idx(t).map_or(String::new(), |i| self.def(self.bf[i].card).name.clone()));
                    go(self, k);
                }
            }
            Fx::Rehang { name } => {
                let aura = self.idx(c.it.id).filter(|&i| self.hot(self.bf[i].card).aura && self.bf[i].attached != 0).map(|i| self.bf[i].id);
                let id = self.enter(self.db.index[name], me, me, 0, false, false, None);
                self.refresh();
                let (Some(a), Some(j)) = (aura, self.idx(id)) else { return };
                let Some(i) = self.idx(a) else { return };
                let q = self.def(self.bf[i].card).r.equip.as_ref().unwrap();
                if !self.wearable(q, j, me) { return }
                let go = |g: &mut Game, k: usize| if k == 0 { if let Some(i) = g.idx(a) { g.bf[i].attached = id; g.refresh() } };
                let title = self.titled(me, || format!("Attach {} to the token?", self.def(self.bf[i].card).name));
                let k = self.ask_each(me, &title, about, 2, |_, k| crate::human::yes_no(k), go);
                if k == 0 { say!(self, "    attached to the token") }
                go(self, k);
            }
            Fx::Streak { fx } => {
                let mut n = 0;
                while n < 40 && self.rng.below(2) == 1 { n += 1 }
                say!(self, "    wins {n} coin flip{} before losing one", if n == 1 { "" } else { "s" });
                let was = std::mem::replace(&mut c.x, n);
                if n > 0 { self.run(fx, c) }
                c.x = was;
            }
            Fx::Portent { n } => {
                let q = c.that;
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(q)).collect();
                if seen.is_empty() { return }
                // (what its player wants most comes first; for somebody else what they want least)
                seen.sort_by(|&a, &b| self.want(q, b).total_cmp(&self.want(q, a)));
                if q != me { seen.reverse() }
                let good = seen.first().is_some_and(|&k| (self.want(q, k) >= 1.3) == (q == me));
                let all = seen.clone();
                let keep = self.ask_by(me, "Keep these cards on top, or have that player shuffle?", about, 2, |g, k| Pick::Text(if k == 0 { format!("Keep: {}", all.iter().map(|&k| g.def(k).name.as_str()).collect::<Vec<_>>().join(", ")) } else { "Shuffle".into() }), |_| !good as usize) == 0;
                if keep { self.order_top(me, about, &mut seen) }
                self.pl[q as usize].library.extend(seen.into_iter().rev());
                if keep { if q == me { self.pl[q as usize].known_top = true } } else { say!(self, "    {} shuffles", self.name(q)); self.shuffle_library(q) }
            }
            Fx::Unlore => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].charge > 0 && !g.def(g.bf[i].card).r.chapters.is_empty()).map(|i| g.bf[i].id).collect::<Vec<_>>();
                let n = of(self).len();
                // (one more go at the chapter that it has just told)
                let ids = self.choose_perms(me, "Remove a lore counter from which Sagas?", about, of, 0, n, |g| of(g));
                for &x in &ids { if let Some(i) = self.idx(x) { say!(self, "    a lore counter less on {}", self.def(self.bf[i].card).name); self.bf[i].charge -= 1 } }
                c.n = ids.len() as i32;
            }
            Fx::Suspect { to } => for id in self.sel_perms(Some(0), to, c) {
                let Some(i) = self.idx(id) else { continue };
                if self.named.fifth.suspects.contains(&id) || self.bf[i].types & CREATURE == 0 { continue }
                say!(self, "    {} is suspected", self.def(self.bf[i].card).name);
                self.named.fifth.suspects.push(id);
                self.refresh();
            },
            Fx::ManifestTop => {
                let q = c.that;
                let Some(card) = self.pop_top(q) else { return };
                say!(self, "    {} manifests the top card of {}", self.name(me), self.name(q));
                (self.face_down, self.place) = (Some(card), Some(Place::Library));
                self.enter(self.db.index["Manifest 2/2"], q, me, 0, false, false, None);
            }
            Fx::AtRandom { of } => { let k = self.rng.below(of.len()); say!(self, "    at random: {}", self.words_on(&of[k], &c.src, &c.it)); self.run(&of[k], c) }
            Fx::Unspoken => { let (q, card) = (c.it.owner, c.it.real); if card != NO_CARD { say!(self, "    {} can't cast {} until {}'s next turn", self.name(q), self.def(card).name, self.name(me)); self.named.fifth.unspoken.push((q, card, me)) } }
            Fx::HoldDown => if self.idx(c.it.id).is_some() && self.idx(c.src.id).is_some() { self.named.fifth.held.push((c.it.id, c.src.id, me)) },
            Fx::NextFlash { f } => self.named.fifth.flash.push((me, f)),
            Fx::NextFree { f } => { say!(self, "    the next such spell of {} costs nothing this turn", self.name(me)); self.named.fifth.free.push((me, f)) }
            Fx::NextConvoke => self.named.fifth.convoke |= 1 << (me & 7),
            Fx::TurnLess { f, n } => { let n = self.num(n, c); if n > 0 { say!(self, "    such spells of {} cost {n} less this turn", self.name(me)); self.named.fifth.less.push((me, f, n)) } }
            Fx::RuleEnds => { let k = c.src.card; let l = &mut self.pl[me as usize].rules; if let Some(n) = l.iter().position(|r| r.card == k) { l.remove(n); } }
            Fx::Untouched => if self.idx(c.it.id).is_some() { self.named.fifth.offs.push((c.it.id, me)) },
            Fx::Rehost { fx } => {
                let Some(t) = self.bearer_of(c.src.id).filter(|&t| self.idx(t).is_some_and(|i| self.bf[i].ctrl == me)) else { return };
                let (src, i) = (c.src.id, self.idx(t).unwrap());
                let ok = |g: &Game| (0..g.bf.len()).filter(|&j| g.bf[j].id != t && g.bf[j].ctrl == me && g.idx(src).and_then(|k| g.def(g.bf[k].card).r.equip.as_ref()).is_some_and(|q| q.aura.is_some() && g.wearable(q, j, me))).collect::<Vec<_>>();
                // (the Aura moves first, so that it doesn't fall off)
                let new = self.choose_perm(me, "Attach it to which creature?", about, false, ok, |g| ok(g).into_iter().max_by(|&a, &b| { let v = |j: usize| (g.bf[j].kw & (FLYING | UNBLOCKABLE | MENACE | TRAMPLE) != 0) as i32 * 3 + g.bf[j].p.min(4) - g.perm_value(j) as i32 / 3; v(a).cmp(&v(b)) }));
                let new = new.map(|j| self.bf[j].id);
                if let (Some(j), Some(k)) = (new, self.idx(src)) { self.bf[k].attached = j }
                if !self.sacrificed(i) { return }
                let Some(j) = new.and_then(|j| self.idx(j)) else { return };
                say!(self, "    it is attached to {} now", self.def(self.bf[j].card).name);
                self.refresh();
                self.run(fx, c);
            }
            Fx::Scorch => {
                let Some(s) = self.idx(c.src.id) else { return };
                let (v, n) = (self.view(s), self.bf[s].p);
                let w = self.weights(me);
                let ok = |g: &Game| (0..g.bf.len()).filter(|&i| g.targetable(i, me)).collect::<Vec<_>>();
                let hint = |g: &Game| ok(g).into_iter().filter(|&i| g.unwanted(i, me)).max_by(|&a, &b| { let x = |i: usize| (g.perm_value(i) + if g.bf[i].types & LAND != 0 { 2.0 } else { 0.0 }) * w[g.side(i) as usize]; x(a).total_cmp(&x(b)) });
                let Some(i) = self.choose_perm(me, "Destroy which permanent, unless its controller takes the damage?", about, false, ok, hint) else { self.pl[me as usize].no_target = true; return };
                let Some(i) = self.targeted(i, me) else { return };
                let (id, q) = (self.bf[i].id, self.bf[i].ctrl);
                let spare = |g: &Game| g.pl[q as usize].life > 2 * n && g.idx(id).is_some_and(|i| g.perm_value(i) + if g.bf[i].types & LAND != 0 { 1.5 } else { 0.0 } > 0.35 * n as f32 * if g.pl[q as usize].life < 15 { 2.0 } else { 1.0 });
                let title = self.titled(q, || format!("Have {} deal {n} damage to you, so that {} isn't destroyed?", self.def(v.card).name, self.def(self.bf[i].card).name));
                if n > 0 && self.choose_may(q, &title, about, spare) { say!(self, "    {} takes {n} damage", self.name(q)); self.dmg_player(q, n, &v, false); return }
                if let Some(i) = self.idx(id) { say!(self, "    destroys {}", self.def(self.bf[i].card).name); self.leave(i, How::Destroy) }
            }
            Fx::FreeGrave { f } => {
                let ok = |g: &Game, q: u8, k: CardId| g.fits(f, &g.card_view(k, q), me, c.src.id) && g.castable_free(me, k);
                let best = |g: &Game| (0..g.pl.len()).flat_map(|q| (0..g.pl[q].gy.len()).map(move |k| (q as u8, k))).filter(|&(q, k)| ok(g, q, g.pl[q as usize].gy[k])).max_by(|&a, &b| { let v = |x: (u8, usize)| g.free_gain(me, g.pl[x.0 as usize].gy[x.1]); v(a).total_cmp(&v(b)) });
                let Some((q, k)) = self.choose_grave(me, "Cast which card without paying its mana cost?", about, true, ok, best) else { return };
                let card = self.pl[q as usize].gy.remove(k);
                self.place = Some(Place::Graveyard);
                self.cast_free(me, card, q, After::Exile, false, false);
                self.place = None;
            }
            Fx::EachLand => {
                let mut without = vec![];
                for q in self.by_turn(self.players(&Sel::Players, c)) {
                    let k = self.choose_hand(q, "Put a land card onto the battlefield?", about, true, |g, k| g.def(k).types & LAND != 0, |g| g.pl[q as usize].hand.iter().position(|&k| g.def(k).types & LAND != 0));
                    let Some(k) = k else { without.push(q); continue };
                    let card = self.pl[q as usize].hand.remove(k);
                    say!(self, "    {} puts {} onto the battlefield", self.name(q), self.def(card).name);
                    self.enter(card, q, q, 0, false, false, None);
                }
                for q in without { if q != me { self.draw(q, 1) } }
            }
            Fx::Plunderers => {
                let pirate = self.db.sub_bit("Pirate");
                let hit = |g: &Game, q: u8| { let mut v: Vec<u32> = g.named.fifth.hits.iter().filter(|x| x.1 == q && (x.0.subs & pirate != 0 || x.0.kw & CHANGELING != 0)).map(|x| x.0.id).collect(); v.sort(); v.dedup(); v.len() >= 3 };
                let ok = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].types & LAND == 0 && hit(g, g.bf[i].ctrl) && g.targetable(i, me)).collect::<Vec<_>>();
                let Some(i) = self.choose_perm(me, "Gain control of which permanent?", about, false, ok, |g| ok(g).into_iter().filter(|&i| g.side(i) != me).max_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)))) else { self.pl[me as usize].no_target = true; return };
                let Some(i) = self.targeted(i, me) else { return };
                say!(self, "    {} gains control of {}", self.name(me), self.def(self.bf[i].card).name);
                self.claim(i, me, false);
                self.refresh();
            }
            Fx::FiveDragons => {
                let mut on: Vec<u32> = vec![];
                let dragon = self.db.sub_bit("Dragon");
                for k in 0..5 {
                    let used = on.clone();
                    let ok = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && (g.bf[i].subs & dragon != 0 || g.bf[i].kw & CHANGELING != 0) && g.bf[i].types & CREATURE != 0 && g.view(i).colors >> k & 1 == 1).collect::<Vec<_>>();
                    // (another one for each colour: first those that have no other colour that is still to come)
                    let hint = |g: &Game| ok(g).into_iter().max_by_key(|&i| (!used.contains(&g.bf[i].id), std::cmp::Reverse((g.view(i).colors >> (k + 1)).count_ones()), g.bf[i].p));
                    let Some(i) = self.choose_perm(me, &format!("A +1/+1 counter on which {} Dragon?", ["white", "blue", "black", "red", "green"][k]), about, false, ok, hint) else { continue };
                    let id = self.bf[i].id;
                    self.add_counters(i, 1);
                    if !on.contains(&id) { on.push(id) }
                }
                self.refresh();
                if on.len() >= 5 { static WIN: Fx = Fx::WinGame; say!(self, "    counters on five Dragons"); self.apply(&WIN, c) }
            }
            Fx::SwapLives { name } => {
                let of = self.open_players(me, true);
                if of.len() < 2 { self.pl[me as usize].no_target = true; return }
                // (oneself with whoever has most, else the strongest with the weakest)
                let most = |g: &Game, not: Option<u8>| of.iter().copied().filter(|&q| Some(q) != not && q != me).max_by_key(|&q| (g.pl[q as usize].life, q));
                let a = self.choose_player(me, "Which player?", about, &of, |g| most(g, None)).unwrap_or(of[0]);
                let rest: Vec<u8> = of.iter().copied().filter(|&q| q != a).collect();
                let b = self.choose_player(me, "Exchange life totals with whom?", about, &rest, |g| if g.pl[a as usize].life > g.pl[me as usize].life && rest.contains(&me) { Some(me) } else { rest.iter().copied().min_by_key(|&q| (g.pl[q as usize].life, q)) }).unwrap_or(rest[0]);
                if a != me || b != me { self.crime(me) }
                let (x, y) = (self.pl[a as usize].life, self.pl[b as usize].life);
                let stuck = |g: &Game, q: u8, up: bool| g.pl[q as usize].fixed.is_some() || g.pl[q as usize].aegis.is_some() || up && (g.any.burn && g.no_gain(q) || g.never_heals(q)) || !up && g.named.no_loss;
                if x != y && !stuck(self, a, y > x) && !stuck(self, b, x > y) {
                    say!(self, "    {} and {} exchange life totals: {y} and {x}", self.name(a), self.name(b));
                    for (q, d) in [(a, y - x), (b, x - y)] { if d > 0 { self.gain(q, d) } else { self.lose_life(q, -d) } }
                }
                let n = (self.pl[a as usize].life - self.pl[b as usize].life).abs();
                self.token_pt = Some([n, n]);
                let t = self.db.index[name];
                self.enter(t, me, me, 0, false, false, None);
                self.token_pt = None;
            }
            Fx::LetOne { until, f } => {
                self.named.fifth.packs = (self.named.fifth.packs & 4095) + 1 & 4095;
                let pack = self.named.fifth.packs;
                let last = match until { crate::db::Span2::Turn => self.turn, crate::db::Span2::Ever => u32::MAX, crate::db::Span2::NextTurn => self.my_next_end(me) };
                for v in self.moved.clone() {
                    let (card, o) = (v.real, v.owner);
                    if card == NO_CARD || !self.fits(f, &self.plain_view(card, o), me, c.src.id) || self.def(card).types & LAND != 0 && self.def(card).back.is_none() && self.def(card).types & !(LAND | BASIC) == 0 { continue }
                    if self.pl[o as usize].gy.contains(&card) {
                        self.pl[me as usize].exile.push(Playable { card, until: self.turn, burn: 0, free: false, owner: o, any: false, by: MUGGED + pack });
                    } else if let Some(k) = self.pl[o as usize].gone.iter().rposition(|&x| x == card) {
                        self.pl[o as usize].gone.remove(k);
                        self.pl[me as usize].exile.push(Playable { card, until: last, burn: 0, free: false, owner: o, any: false, by: PACK + pack });
                    } else { continue }
                    say!(self, "    {} may cast {} (one of these)", self.name(me), self.def(card).name);
                }
            }
            Fx::Embers => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & PLANESWALKER != 0 && !is_battle(g.bf[i].types) && g.bf[i].charge > 0).map(|i| g.bf[i].id).collect::<Vec<_>>();
                let n = of(self).len();
                let hint = |g: &Game| of(g).into_iter().filter(|&x| g.idx(x).is_some_and(|i| g.bf[i].charge > 1)).collect::<Vec<_>>();
                let ids = self.choose_perms(me, "Remove a loyalty counter from which planeswalkers?", about, of, 0, n, hint);
                for &x in &ids { if let Some(i) = self.idx(x) { self.bf[i].charge -= 1 } }
                static ONE: Fx = Fx::Impulse { n: Num::X, until: Until::Eot, burn: 0, free: false, spells: false };
                let was = std::mem::replace(&mut c.x, ids.len() as i32);
                if !ids.is_empty() { self.apply(&ONE, c) }
                c.x = was;
            }
            Fx::Shakedown => {
                let q = c.that;
                let Some(i) = self.idx(c.src.id) else { return };
                let n = self.bf[i].p;
                let afraid = |g: &Game| g.pl[q as usize].life <= 3 * n && !g.bf.iter().any(|m| m.ctrl == q && m.types & CREATURE != 0 && !m.tapped && m.t > n);
                if !self.choose_may(q, &format!("Have {} draw a card, so that it leaves combat?", self.name(me)), about, |g| afraid(g) || n >= 5 && g.bf.iter().filter(|m| m.ctrl == q && m.types & CREATURE != 0 && !m.tapped).count() < 2) { return }
                say!(self, "    {} pays with a card: it leaves combat", self.name(q));
                self.draw(me, 1);
                if let Some(i) = self.idx(c.src.id) { self.bf[i].wake(); (self.bf[i].attacking, self.bf[i].blocked) = (None, false); self.refresh() }
            }
            Fx::AllLeaders => {
                let ids: Vec<u32> = self.bf.iter().filter(|m| self.is_commander(m)).map(|m| m.id).collect();
                for id in ids { if let Some(i) = self.idx(id) { say!(self, "    {} gains control of {}", self.name(me), self.def(self.bf[i].card).name); self.claim(i, me, false) } }
                for q in 0..self.pl.len() as u8 {
                    if !self.pl[q as usize].alive { continue }
                    for (_, card) in self.at_home(q).collect::<Vec<_>>() {
                        if !self.call_out(q, card) { continue }
                        say!(self, "    {} puts {} onto the battlefield", self.name(me), self.def(card).name);
                        self.place = Some(Place::Command);
                        self.enter(card, q, me, 0, false, false, None);
                    }
                }
                self.refresh();
            }
            Fx::PayLifeDraw => {
                let q = &self.pl[me as usize];
                if q.fixed.is_some() || q.aegis.is_some() || self.named.no_loss { return }
                let most = q.life.min(q.library.len() as i32).clamp(0, 60);
                let room = self.def(c.src.card).r.max_hand.max(0);
                // (as many as the hand holds, with life enough for the next round)
                let hint = |g: &Game| { let q = &g.pl[me as usize]; let safe = q.life - 10 - g.danger(me) as i32; let room = if room > 0 { room } else { 7 }; (room - q.hand.len() as i32).min(safe).min(q.library.len() as i32 - 3).clamp(0, most) as usize };
                let of: Vec<i32> = (0..=most).collect();
                let n = self.choose_number(me, "Pay how much life for as many cards?", about, &of, hint) as i32;
                if n <= 0 { return }
                say!(self, "    {} pays {n} life and draws {n}", self.name(me));
                self.lose_life(me, n);
                self.draw(me, n);
            }
            Fx::Dust => {
                let by: Vec<View> = if self.named.convoked.0 == c.src.card { self.named.convoked.1.iter().filter_map(|&x| self.idx(x)).map(|i| self.view(i)).collect() } else { vec![] };
                let kin = |g: &Game, v: &View| by.iter().any(|b| b.id == v.id || b.subs & v.subs & !g.db.other_types != 0 || v.kw & CHANGELING != 0 || b.kw & CHANGELING != 0 || g.def(b.card).kinds.iter().any(|k| g.def(v.card).kinds.contains(k)));
                let ids: Vec<u32> = (0..self.bf.len()).map(|i| self.view(i)).filter(|v| v.types & (ARTIFACT | ENCHANTMENT) != 0 || v.types & CREATURE != 0 && !kin(self, v)).map(|v| v.id).collect();
                say!(self, "    exiles {} permanents", ids.len());
                self.leave_together(&ids, How::Exile);
            }
            Fx::Unfight => {
                let Some(i) = self.bearer_of(c.src.id).and_then(|t| self.idx(t)) else { return };
                c.that = self.bf[i].ctrl;
                let id = self.bf[i].id;
                (self.bf[i].attacking, self.bf[i].blocking, self.bf[i].blocked) = (None, false, false);
                for f in &mut self.fights { f.1.retain(|&x| x != id) }
            }
            Fx::GrowsByDamage => if self.idx(c.it.id).is_some() { say!(self, "    damage to {} becomes counters this turn", self.def(c.it.card).name); self.named.fifth.growers.push(c.it.id) },
            Fx::NabSelf => if let Some(i) = self.idx(c.src.id) {
                say!(self, "    {} gains control of {}", self.name(me), self.def(self.bf[i].card).name);
                self.claim(i, me, false);
                if let Some(i) = self.idx(c.src.id) { self.put_minus(i, 1, me) }
                self.refresh();
            },
            Fx::ChaosRide => {
                let devil = self.db.sub_bit("Devil");
                let mut of: Vec<u8> = self.bf.iter().filter(|m| m.ctrl == me && (m.subs & devil != 0 || m.kw & CHANGELING != 0) && m.at == 0).filter_map(|m| m.attacking).collect();
                of.push(me);
                of.sort();
                of.dedup();
                let of = self.by_turn(of);
                for &q in &of { self.draw(q, 1) }
                for q in of { let n = self.pl[q as usize].hand.len(); if n > 0 { let k = self.rng.below(n); self.discard_these(q, vec![k]); } }
            }
            Fx::ShowHand { f, fx } => {
                let ok = |g: &Game, k: CardId| g.fits(f, &g.card_view(k, me), me, 0);
                let mut of: Vec<CardId> = self.pl[me as usize].hand.iter().copied().filter(|&k| ok(self, k)).collect();
                of.sort_by_key(|&k| (-self.def(k).mv, k));
                of.dedup();
                if of.is_empty() { return }
                let base = Ctx { used: vec![], ..Game::again(c) };
                let go = |g: &mut Game, k: usize| { let mut c = Ctx { x: g.def(of[k]).mv, ..Game::again(&base) }; g.run(fx, &mut c) };
                let k = self.ask_each(me, "Reveal which card?", about, of.len(), |_, k| Pick::Card(of[k]), go);
                say!(self, "    {} reveals {}", self.name(me), self.def(of[k]).name);
                go(self, k);
            }
            Fx::Wraith => {
                if c.it.card == NO_CARD || self.def(c.it.card).types & CREATURE == 0 { return }
                let shape = blocks::Shape { subs: self.db.sub_bit("Wraith"), kw: MENACE, pt: Some([3, 3]), colors: Some(4), lasting: true, copied: true, sole: true, ..Default::default() };
                (self.garb, self.token_copy) = (Some(Box::new(events::Garb { shapes: vec![shape], ..Default::default() })), Some(None));
                let to = (c.that != me && self.pl[c.that as usize].alive).then_some(c.that);
                let id = self.enter(c.it.card, me, me, 0, true, false, to);
                if let Some(i) = self.idx(id) { c.it = self.view(i); self.named.fifth.wraiths.push((id, c.src.id)) }
            }
            Fx::HitExiled => if !c.it.token { say!(self, "    a hit counter on {}", self.def(c.it.card).name); self.named.third.hit_one(c.it.owner) },
            Fx::RaisePower { n } => {
                let mut cards: Vec<CardId> = self.pl[me as usize].gy.iter().copied().filter(|&k| self.def(k).types & CREATURE != 0).collect();
                let pw = |g: &Game, k: CardId| g.card_view(k, me).p.max(0);
                let worth = |g: &Game, k: CardId| { let d = g.def(k); d.engine + pw(g, k) as f32 + 0.4 * d.t as f32 + 0.3 };
                let mut pick: Vec<CardId> = vec![];
                if self.is_human(me) {
                    let mut left = *n;
                    cards.sort_by(|&a, &b| worth(self, b).total_cmp(&worth(self, a)).then(a.cmp(&b)));
                    while !self.over {
                        let title = format!("Return which card to the battlefield? (total power {left} or less)");
                        let Some(k) = self.choose_seen(me, &title, about, true, &cards, |g, k| pw(g, k) <= left, |g| (0..cards.len()).find(|&k| pw(g, cards[k]) <= left)) else { break };
                        left -= pw(self, cards[k]);
                        pick.push(cards.remove(k));
                    }
                } else {
                    let cap = *n as usize;
                    let mut best: Vec<(f32, Vec<CardId>)> = vec![(0.0, vec![]); cap + 1];
                    for &k in &cards {
                        let (p, v) = (pw(self, k) as usize, worth(self, k));
                        if v <= 0.0 { continue }
                        for s in (p..=cap).rev() { let x = best[s - p].0 + v; if x > best[s].0 { let mut l = best[s - p].1.clone(); l.push(k); best[s] = (x, l) } }
                    }
                    pick = best.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).map_or(vec![], |x| x.1);
                }
                for &k in &pick { let l = &mut self.pl[me as usize].gy; let n = l.iter().position(|&x| x == k).unwrap(); l.remove(n); }
                self.as_one(|g| for k in pick { say!(g, "    {} returns", g.def(k).name); g.place = Some(Place::Graveyard); g.enter(k, me, me, 0, false, false, None); });
            }
            Fx::Silver => {
                let seen: Vec<CardId> = (0..2).filter_map(|_| self.pop_top(me)).collect();
                for &k in &seen { say!(self, "    reveals {}", self.def(k).name) }
                if seen.is_empty() { return }
                // (an opponent gives the card that is worth least to its player)
                let q = self.weakest_foe(me);
                let k = if seen.len() < 2 { 0 } else { self.ask_by(q, "Which card goes to their hand? (The other is exiled, and may come later.)", about, 2, |_, k| Pick::Card(seen[k]), |g| (g.want(me, seen[1]) < g.want(me, seen[0])) as usize) };
                say!(self, "    {} comes to hand", self.def(seen[k]).name);
                self.pl[me as usize].hand.push(seen[k]);
                if seen.len() > 1 { let x = seen[1 - k]; self.pl[me as usize].gone.push(x); self.named.fifth.silver.push((me, x)) }
            }
            Fx::SilverBack => {
                let of: Vec<CardId> = self.named.fifth.silver.iter().filter(|x| x.0 == me && self.pl[me as usize].gone.contains(&x.1)).map(|x| x.1).collect();
                if of.is_empty() { return }
                let Some(k) = self.choose_card(me, "Which card comes to hand?", about, false, &of, |g| (0..of.len()).max_by(|&a, &b| g.want(me, of[a]).total_cmp(&g.want(me, of[b])))) else { return };
                let card = of[k];
                if let Some(n) = self.named.fifth.silver.iter().position(|x| *x == (me, card)) { self.named.fifth.silver.remove(n); }
                if let Some(n) = self.pl[me as usize].gone.iter().position(|&x| x == card) { self.pl[me as usize].gone.remove(n); self.pl[me as usize].hand.push(card); say!(self, "    {} comes to hand", self.def(card).name) }
            }
            _ => unreachable!(),
        }
    }
    /// The turn whose end is the end of p's next turn.
    fn my_next_end(&self, me: u8) -> u32 {
        let n = self.pl.len() as u8;
        self.turn + if self.active == me { self.alive().len() as u32 } else { (1..n).map(|k| (self.active + k) % n).take_while(|&q| q != me).filter(|&q| self.pl[q as usize].alive).count() as u32 + 1 }
    }
    /// The opponent whom p minds least.
    fn weakest_foe(&self, p: u8) -> u8 { let w = self.weights(p); self.opps(p).into_iter().min_by(|&a, &b| w[a as usize].total_cmp(&w[b as usize])).unwrap_or(p) }
}
#[cfg(test)]
impl Game {
    pub fn named_heading(&self) -> (bool, u8) { self.named.fifth.heading.unwrap() }
    pub fn leave_together_now(&mut self, ids: &[u32]) { self.leave_together(ids, How::Destroy); self.settle(); }
}
