//! The second half of the second round of cards by name (names 161 to 345): planeswalkers used twice or in somebody else's turn, {Q}, abilities of others, copies with
//! abilities besides, mana that is only for something, votes, cards that are played from wherever they were exiled, and effects of a card or two. What it remembers is
//! `More` (`named.more`, src/named.rs); the entries are in data/cards/common.json, the tests in src/tests/names3.rs. A child module of game.rs.
use super::*;
use crate::human::{no_yes, or_none, yes_no, Pick};
use crate::say;

/// (`Playable::by`) exiled for this turn: what is left at the next end step goes to the graveyard (Glimpse the Impossible)
const GLIMPSED: u32 = u32::MAX - 78;
/// (`Playable::by`) with a stash counter on it: playable in its player's turns while Tinybones is there
const STASH: u32 = u32::MAX - 79;
/// (`Playable::by`) it lies in its owner's graveyard and may be cast from there this turn (The Great Work)
pub(super) const BURIED: u32 = u32::MAX - 80;
/// (`Perm::rebound`) it goes to its owner's hand when it dies
pub(super) const HOMEWARD: CardId = CardId::MAX - 1;

/// What these rules remember.
#[derive(Clone, Default)]
pub(crate) struct More {
    /// loyalty abilities that were activated this turn, by planeswalker / how many more The Chain Veil allows / who has activated any
    pub(super) loyal: Vec<(u32, u8)>,
    pub(super) veil: Vec<(u32, u8)>,
    pub(super) used: u8,
    /// +1/+1 counters for the next creature spell of each player
    pub(super) grown: [i32; 8],
    /// Glimpse the Impossible: whose, and the token
    glimpsed: Vec<(u8, CardId)>,
    /// so many end steps more this turn
    pub(super) ends: u8,
    /// who decides how the creatures block in this combat
    pub(super) marshal: Option<u8>,
    /// creatures with defender that can attack this turn
    pub(super) walkers: Vec<u32>,
    /// this one blocks that one this turn, if it can
    pub(super) compelled: Vec<(u32, u32)>,
    /// (worked out by `refresh`) card types that each player and their creatures have protection from
    pub(super) shunned: [u8; 8],
    /// the mana from creatures that paid for the last spell
    pub(super) beasts: i32,
    /// a land is being played (not put onto the battlefield)
    pub(super) playing: bool,
    /// (for the pilot) who knows and has ordered the next cards of the library (Lim-Dûl's Vault), until his next turn
    vaulted: u8,
    /// cards that are melded with a permanent: that one, the card, its owner
    melded: Vec<(u32, CardId, u8)>,
}

impl Game {
    // ---- turns
    pub(super) fn names3_turn(&mut self) {
        let old = std::mem::take(&mut self.named.more);
        self.named.more = More { glimpsed: old.glimpsed, melded: old.melded, vaulted: old.vaulted & !(1 << (self.active & 7)), ..Default::default() };
    }
    /// The next end step has begun: what was glimpsed and not played.
    pub(super) fn glimpses_end(&mut self) {
        for (p, token) in std::mem::take(&mut self.named.more.glimpsed) {
            let q = &mut self.pl[p as usize];
            let left: Vec<(CardId, u8)> = q.exile.iter().filter(|e| e.by == GLIMPSED).map(|e| (e.card, e.owner)).collect();
            q.exile.retain(|e| e.by != GLIMPSED);
            if left.is_empty() { continue }
            say!(self, "    {} of the exiled cards go to the graveyard", left.len());
            for &(k, o) in &left { self.to_gy(o, k) }
            for _ in &left { self.enter(token, p, p, 0, false, false, None); }
        }
    }
    /// The land card in a graveyard that this one enters as a copy of.
    pub(super) fn buried_land(&mut self, p: u8, card: CardId) -> Option<CardId> {
        let mut of: Vec<CardId> = self.pl.iter().flat_map(|q| q.gy.iter().copied()).filter(|&k| self.def(k).types & LAND != 0 && k != card).collect();
        of.sort();
        of.dedup();
        // (a land that does more than one mana of a colour; one that can't be used without what it was made for is no better)
        let worth = |g: &Game, k: CardId| { let d = g.def(k); d.engine + d.r.mana.iter().map(|a| a.n as f32 + 0.3 * if a.c == "C" { 0.0 } else if a.c.len() > 2 { 3.0 } else { a.c.len() as f32 } - if a.only.is_some() || a.cond.is_some() || a.life > 0 { 1.0 } else { 0.0 }).fold(0.0, f32::max) + if d.types & BASIC != 0 { 1.3 } else { 0.0 } - if d.legendary && g.bf.iter().any(|m| m.ctrl == p && m.card == k) { 9.0 } else { 0.0 } };
        let early = self.lands(p) < 4;
        self.choose_card(p, "Enter tapped as a copy of which land card?", Some(card), true, &of, |g| (0..of.len()).filter(|&k| worth(g, of[k]) > if early { 1.5 } else { 1.25 }).max_by(|&a, &b| worth(g, of[a]).total_cmp(&worth(g, of[b])))).map(|k| of[k])
    }

    // ---- what `refresh` does
    pub(super) fn refresh_names3(&mut self) {
        self.refresh_named3();
        self.named.more.shunned = [0; 8];
        for k in 0..self.bf.len() {
            if self.bf[k].blank { continue }
            let (r, p, id) = (&self.def(self.bf[k].card).r, self.bf[k].ctrl, self.bf[k].id);
            if r.totem_theirs { for m in self.bf.iter_mut().filter(|m| m.ctrl != p && m.types & CREATURE != 0) { m.stilled = true } }
            if r.emissary { self.named.more.shunned[p as usize & 7] |= self.bf[k].chosen }
            if let Some(f) = &r.arms_bonus {
                for i in 0..self.bf.len() {
                    if self.bf[i].types & CREATURE == 0 || !self.fits_at(f, i, p, id) { continue }
                    let x = self.bf[i].id;
                    let n = self.bf.iter().filter(|a| a.attached == x && a.types & ARTIFACT != 0 && self.def(a.card).kind_of("Equipment")).count() as i32;
                    self.bf[i].p += 2 * n;
                }
            }
        }
        for m in &mut self.bf { if self.named.more.shunned[m.ctrl as usize & 7] & CREATURE != 0 && m.types & CREATURE != 0 { m.kw |= PRO_CREATURES } }
        if !self.named.more.walkers.is_empty() { for m in &mut self.bf { if self.named.more.walkers.contains(&m.id) && m.kw & DEFENDER != 0 { m.kw &= !CANT_ATTACK } } }
    }
    /// Permanent i, or player q, has protection from sources of these types (Serra's Emissary).
    pub(super) fn shuns_kind(&self, q: u8, types: u8) -> bool { self.any.named && self.named.more.shunned[q as usize & 7] & types != 0 }

    // ---- planeswalkers
    /// May another loyalty ability of this permanent be activated this turn?
    pub(super) fn may_loyal(&self, m: &Perm) -> bool {
        if !self.any.named { return m.used >> 16 == 0 }
        let n = |l: &[(u32, u8)]| l.iter().filter(|x| x.0 == m.id).map(|x| x.1).sum::<u8>();
        let twice = self.bf.iter().any(|o| o.ctrl == m.ctrl && !o.blank && self.def(o.card).r.loyal_twice) as u8;
        // (`used` says whether there was one at all: what comes under somebody else's control is new)
        (if m.used >> 16 == 0 { 0 } else { n(&self.named.more.loyal).max(1) }) < 1 + twice + n(&self.named.more.veil)
    }
    pub(super) fn was_loyal(&mut self, p: u8, id: u32) {
        self.named.more.used |= 1 << (p & 7);
        match self.named.more.loyal.iter_mut().find(|x| x.0 == id) { Some(x) => x.1 += 1, None => self.named.more.loyal.push((id, 1)) }
    }
    /// For the pilot: a loyalty ability that The Chain Veil allows is worth something.
    pub(crate) fn veil_value(&self, p: u8) -> f32 {
        if self.active != p || self.phase == Phase::Main2 && self.end_step { return 0.0 }
        1.2 * self.named.more.veil.iter().filter(|x| self.idx(x.0).is_some_and(|i| self.bf[i].ctrl == p && self.may_loyal(&self.bf[i]))).count() as f32
    }

    /// It shares a creature type with a creature of p's.
    pub(super) fn shares_kind(&self, v: &View, p: u8) -> bool {
        let d = self.def(v.card);
        self.bf.iter().filter(|m| m.ctrl == p && m.types & CREATURE != 0).any(|m| m.kw & CHANGELING != 0 || m.subs & v.subs & !self.db.other_types != 0 || self.def(m.card).kinds.iter().any(|t| d.kinds.contains(t)))
    }
    /// The crew number, also of a copy that is a Vehicle only because of its own card.
    pub(crate) fn crew_of_mech(&self, m: &Perm) -> Option<i32> {
        // --- named7
        if let Some(n) = self.def(m.card).r.crew.filter(|_| self.any.named).and_then(|n| self.crew_down(m.ctrl).map(|k| k.min(n))) { return Some(n) }
        self.def(m.card).r.crew.or_else(|| m.orig.filter(|_| self.any.named && !m.blank).and_then(|o| { let r = &self.def(o).r; r.crew.filter(|_| r.besides.as_ref().is_some_and(|b| b.mech)) }))
    }

    // ---- costs
    /// What equipping costs where that isn't plain: Fighter Class, "Equip Wizard {1}", less for each colour of the creature.
    pub(super) fn equip_named(&self, p: u8, q: &Equip, t: u32) -> Option<Cost> {
        let less: i32 = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).filter_map(|m| self.def(m.card).r.less_equip.as_ref().map(|n| self.num(n, &self.ctx(p, self.view(self.idx(m.id).unwrap()))))).sum();
        if less <= 0 && q.kind.is_none() && !q.per_hue { return None }
        let j = self.idx(t)?;
        let v = self.view(j);
        let mut of = vec![q.cost];
        if let Some((f, k)) = &q.kind { if self.fits(f, &v, p, 0) { of.push(*k) } }
        if let Some(k) = q.legend { if self.is_legend(&self.bf[j]) { of.push(k) } }
        if let Some(k) = q.leader { if self.is_commander(&self.bf[j]) { of.push(k) } }
        let less = less + if q.per_hue { (v.colors & 31).count_ones() as i32 } else { 0 };
        of.into_iter().map(|k| Cost { g: (k.g as i32 - less).max(0) as u8, ..k }).min_by_key(|k| k.mv())
    }
    /// The tapped permanents that could be untapped as a cost, those that gain most by it first.
    pub(super) fn sleepers(&self, p: u8, f: &FNum, id: u32) -> Vec<u32> {
        let mut v: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.bf[i].tapped && self.fits_at(&f.f, i, p, id)).map(|i| (-self.perm_value(i), self.bf[i].id)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|x| x.1).collect()
    }

    /// Untapped artifacts and creatures of p's that make no mana: each may pay {1} of a ward that is paid by waterbending.
    pub(super) fn benders(&self, p: u8) -> Vec<u32> {
        // (nor what makes mana because of something else, like a Paradise Mantle: the rest is paid with that; a Treasure, which would be gone, comes last)
        let all = self.sources(p, None, 0);
        let mana: Vec<usize> = all.iter().filter(|s| !s.goes()).map(|s| s.i).collect();
        let mut v: Vec<(bool, i32, u32)> = self.bf.iter().enumerate().filter(|(i, m)| m.ctrl == p && !m.tapped && m.types & (ARTIFACT | CREATURE) != 0 && !mana.contains(i)).map(|(i, m)| (all.iter().any(|s| s.i == i), m.p, m.id)).collect();
        v.sort();
        // --- named7 (the other token of a pair that makes mana, and a creature for each Springleaf Drum, stay for the rest)
        let twos: Vec<u32> = self.pairs(p, None, 0).into_iter().map(|x| self.bf[x.1].id).collect();
        v.retain(|x| !twos.contains(&x.2));
        let mut drums = mana.iter().filter(|&&i| self.def(self.bf[i].card).r.mana.iter().any(|a| a.taps_creature)).count();
        while drums > 0 { let Some(k) = v.iter().rposition(|x| self.idx(x.2).is_some_and(|i| self.bf[i].types & CREATURE != 0)) else { break }; v.remove(k); drums -= 1 }
        v.into_iter().map(|x| x.2).collect()
    }
    /// The least number of them, up to `most`, with which the rest of this cost can be paid.
    pub(super) fn bent_with(&self, p: u8, w: &Cost, most: i32) -> Option<i32> {
        let of = self.benders(p);
        let was = self.apart.borrow().clone();
        let gone: Vec<u32> = self.sources(p, None, 0).iter().filter(|s| s.goes()).map(|s| self.bf[s.i].id).collect();
        let ok = |k: i32, all: bool| {
            let set = was.iter().copied().chain(of.iter().enumerate().filter(|x| x.0 < k as usize || all && gone.contains(x.1)).map(|x| (*x.1, true))).collect();
            self.saving_for(Some(set), || self.can_pay(p, &Cost { g: (w.g as i32 - k) as u8, ..*w }, None, 0))
        };
        let top = most.min(of.len() as i32).min(w.g as i32);
        // (first without giving up a Treasure for mana, else as few of them as will do)
        (0..=top).find(|&k| ok(k, true)).or_else(|| if gone.iter().any(|x| of.contains(x)) { (0..=top).rev().find(|&k| ok(k, false)) } else { None })
    }
    pub(super) fn bent(&self, by: u8, w: &Cost) -> Option<i32> { self.bent_with(by, w, i32::MAX) }
    pub(crate) fn ward_bends(&self, i: usize, by: u8, w: &Cost) -> bool { self.any.named && self.def(self.bf[i].card).r.ward_bend && self.bent(by, w).is_some() }
    /// What is left to pay of this ward once the others are tapped.
    pub(super) fn bend(&mut self, i: usize, by: u8, w: Cost) -> Cost {
        if !self.ward_bends(i, by, &w) { return w }
        let k = self.bent(by, &w).unwrap();
        for id in self.benders(by).into_iter().take(k as usize) { let j = self.idx(id).unwrap(); self.bf[j].tapped = true }
        Cost { g: (w.g as i32 - k) as u8, ..w }
    }
    /// A card in p's hand whose instant half copies an ability, if it can be paid for (Virtue of Knowledge).
    pub(super) fn half_copier(&self, p: u8) -> Option<Action> {
        let h = &self.pl[p as usize].hand;
        (0..h.len()).find(|&k| self.def(h[k]).half.is_some_and(|c| matches!(self.def(c).r.spell.first(), Some(Fx::CopyTrigger)) && self.can_cast_half(p, From::Hand(k), h[k]))).map(|k| Action::Cast(From::Hand(k), HALF))
    }
    /// For the pilot: mana that is only for creature spells (Food Chain) is worth something with such a card at hand.
    pub(crate) fn meant_value(&self, p: u8) -> f32 {
        let q = &self.pl[p as usize];
        let top = if self.named.more.vaulted >> (p & 7) & 1 == 1 { 3.5 } else { 0.0 };
        if self.active != p || !q.tied.iter().any(|t| t.2.n == 0) { return top }
        top + (0..q.hand.len()).map(|k| (From::Hand(k), q.hand[k])).chain(q.cmd_zone.then_some((From::Cmd, self.deck(p).commander)))
            .filter(|&(f, c)| self.def(c).types & CREATURE != 0 && self.legal(p, Action::Cast(f, if self.def(c).cost.x > 0 { 1 } else { 0 }))).map(|(_, c)| 0.5 * self.field_worth(c)).fold(0.0, f32::max)
    }

    // ---- cards in exile
    /// May this be played now? (None: these rules say nothing about it.)
    pub(super) fn may_stash(&self, p: u8, e: &Playable) -> Option<bool> {
        match e.by {
            GLIMPSED => Some(true),
            STASH => Some(self.active == p && e.owner != p && self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.stashes)),
            // --- named3
            _ if self.may_betray(e).is_some() => self.may_betray(e),
            BURIED => Some(self.pl[e.owner as usize].gy.contains(&e.card)),
            // --- named7
            x if named7::leased(x) => Some(self.may_lease(p, x)),
            // --- names4
            _ => self.may_play4(p, e),
        }
    }
    /// The card at i in p's exile is cast: it leaves the graveyard that it lies in. Is it exiled afterwards?
    pub(super) fn out_of_grave(&mut self, p: u8, i: usize) -> bool {
        let e = &self.pl[p as usize].exile[i];
        // --- names4
        if e.by == names4::POACHED { return true }
        if e.by != BURIED { return false }
        let (card, o) = (e.card, e.owner as usize);
        if let Some(k) = self.pl[o].gy.iter().rposition(|&x| x == card) { self.pl[o].gy.remove(k); }
        true
    }
    /// Cards that may be cast from exile whoever put them there (Squee), and what an open graveyard has.
    pub(super) fn squees(&mut self) {
        for q in 0..self.pl.len() {
            let Some(k) = self.pl[q].gone.iter().position(|&k| self.def(k).r.returns) else { continue };
            let card = self.pl[q].gone.remove(k);
            self.pl[q].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: q as u8, any: false, by: 0 });
        }
    }
    /// A card with madness was discarded: it may be cast for that cost.
    pub(super) fn maddened(&mut self, p: u8, card: CardId) {
        let Some(cost) = self.def(card).r.madness else { return };
        // --- named7
        let life = self.def(card).r.madness_life;
        if life > 0 && !self.can_bleed(p, life) { return }
        if self.over || !self.can_pay(p, &cost, None, 0) || !self.castable_free(p, card) { return }
        let Some(k) = self.pl[p as usize].gy.iter().rposition(|&x| x == card) else { return };
        let go = |g: &mut Game| { g.pl[p as usize].gy.remove(k); g.pay(p, &cost, None, 0); if life > 0 { g.lose_life(p, life) } say!(g, "    {} has madness", g.def(card).name); g.cast_free(p, card, p, After::Graveyard, false, false) };
        if self.ask_each(p, &format!("Cast {} for its madness cost?", self.def(card).name), Some(card), 2, |_, k| yes_no(k), |g, k| if k == 0 { go(g) }) == 0 { go(self) }
    }

    /// The pilot: Equipment that gives its bearer an ability and nothing else, on the creature that makes most of it.
    pub(crate) fn worn_prizes(&self, p: u8) -> f32 {
        let mut v = 0.0;
        for m in self.bf.iter().filter(|m| m.ctrl == p && m.attached != 0 && !m.blank) {
            let (r, Some(j)) = (&self.def(m.card).r, self.idx(m.attached).filter(|&j| self.bf[j].ctrl == p)) else { continue };
            let Some(e) = r.equip.as_ref().filter(|e| e.prize > 0.0) else { continue };
            let b = &self.bf[j];
            let hits = r.trig.iter().chain(r.lend.iter().zip(&self.def(m.card).loans).flat_map(|(_, &k)| &self.def(k).r.trig)).any(|t| matches!(t.on, Ev::Hit | Ev::HitSelf));
            v += e.prize * if hits {
                // (it has to come through)
                if b.kw & CANT_ATTACK != 0 { 0.1 } else { (0.3 + 0.14 * b.p.clamp(0, 5) as f32) * if b.kw & (FLYING | UNBLOCKABLE | SHADOW | PRO_CREATURES | FEAR) != 0 { 1.0 } else { 0.65 } }
            } else {
                0.8 + 0.02 * self.creature_value(j).clamp(0.0, 10.0) + if r.twice.is_empty() || b.blank { 0.0 } else { 0.3 * self.def(b.card).r.trig.len().min(3) as f32 }
            };
        }
        v
    }

    // ---- triggers
    /// The attack of `it` makes an ability of its own trigger: how often that is copied (Firebender Ascension).
    pub(super) fn stoked(&mut self, ev: Ev, it: &View, src: &View, p: u8) -> usize {
        if !matches!(ev, Ev::AttackSelf | Ev::Attack | Ev::AttackGroup | Ev::AttackPlayer | Ev::AttackWith) || it.id != src.id || it.id == 0 || it.types & CREATURE == 0 { return 0 }
        let mut n = 0;
        for i in 0..self.bf.len() {
            if self.bf[i].ctrl != p || self.bf[i].blank || !self.def(self.bf[i].card).r.stokes { continue }
            self.add_charge(i, 1);
            if self.bf[i].charge >= 4 { n += 1; say!(self, "    {} copies the ability", self.def(self.bf[i].card).name) }
        }
        n
    }
    /// So many instances of Unbound Flourishing does p have.
    pub(super) fn flourishes(&self, p: u8) -> i32 { if self.any.named { self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.flourish).count().min(6) as i32 } else { 0 } }
    /// n damage that would have been dealt to q was prevented.
    pub(super) fn averted(&mut self, q: u8, n: i32) {
        if !self.any.named || n <= 0 { return }
        let v = self.plain_view(self.deck(q).commander, q);
        self.emit_n(Ev::Averted, v, q, n);
    }

    /// What was told to block this attacker does so if it can.
    pub(crate) fn compel(&self, q: u8, blocks: &mut [(u32, u8, Vec<u32>)]) {
        for &(b, a) in &self.named.more.compelled {
            let (Some(i), Some(j)) = (self.idx(b), self.idx(a)) else { continue };
            if self.bf[i].ctrl != q || !self.can_block(&self.bf[i], self.bf[j].kw) || !blocks.iter().any(|x| x.0 == a && x.1 == q) { continue }
            for x in blocks.iter_mut() { x.2.retain(|&y| y != b); if x.0 == a { x.2.push(b) } }
        }
    }

    // ---- melded permanents
    /// The other half of a melded permanent goes where the first one went.
    pub(super) fn unmeld(&mut self) {
        if self.named.more.melded.is_empty() { return }
        let there = |g: &Game, id: u32| g.idx(id).is_some();
        let gone: Vec<(u32, CardId, u8)> = self.named.more.melded.iter().copied().filter(|x| !there(self, x.0)).collect();
        self.named.more.melded.retain(|x| self.bf.iter().any(|m| m.id == x.0));
        for (_, card, q) in gone {
            // (both were hers: where Gisela lies now)
            let first = q as usize;
            let up = |k: &CardId| self.def(*k).r.trig.iter().flat_map(|t| &t.fx).chain(self.def(*k).r.act.iter().flat_map(|a| &a.fx)).any(|f| matches!(f, Fx::Meld { .. }));
            let l = &self.pl[first];
            if l.gy.iter().any(up) { self.to_gy(q, card) } else if l.hand.iter().any(up) { self.pl[q as usize].hand.push(card) } else if l.gone.iter().any(up) { self.pl[q as usize].gone.push(card) } else { self.to_bottom(q, vec![card]) }
        }
    }

    // ---- choices
    /// What a card would be worth on the battlefield, roughly.
    fn field_worth(&self, k: CardId) -> f32 { let d = self.def(k); d.engine + if d.types & CREATURE != 0 { d.p as f32 + 0.4 * d.t as f32 } else { 0.0 } + 0.1 * d.mv as f32 }
    /// (a vote) q would rather have one of its permanents taken than let an extra turn happen.
    fn sells(&self, q: u8) -> bool {
        let best = (0..self.bf.len()).filter(|&i| self.bf[i].owner == q).map(|i| self.perm_value(i)).fold(0.0, f32::max);
        best < 10.0
    }

    // ---- for tests
    /// The attack trigger of this permanent, aimed at t.
    #[cfg(test)]
    pub fn queue_aim(&mut self, t: u32, v: View) {
        let (Fx::Aim { fx, .. }, mut c) = (&self.def(v.card).r.trig[0].fx[0], self.ctx(v.ctrl, v)) else { return };
        c.it = self.view(self.idx(t).unwrap());
        self.run(fx, &mut c);
        self.settle();
    }
    #[cfg(test)]
    pub fn safe_there(&self, i: usize, src: &View) -> bool { self.safe_from(i, src) }
    #[cfg(test)]
    pub fn lore(&mut self, id: u32, n: i32) { self.chapters(id, n) }
    #[cfg(test)]
    pub fn aims_at(&mut self, i: usize, p: u8) -> bool { self.targeted(i, p).is_some() }

    // ---- effects
    pub(super) fn apply_names3(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let (me, about) = (c.ctrl, Some(c.src.card));
        match fx {
            Fx::NextGrown { n } => { let n = self.num(n, c); self.named.more.grown[me as usize & 7] += n; say!(self, "    the next creature spell of {} this turn gets a +1/+1 counter", self.name(me)) }
            Fx::VeilMore => {
                say!(self, "    another loyalty ability of each planeswalker of {} may be activated", self.name(me));
                let of: Vec<u32> = self.bf.iter().filter(|m| m.ctrl == me && m.types & PLANESWALKER != 0).map(|m| m.id).collect();
                for id in of { match self.named.more.veil.iter_mut().find(|x| x.0 == id) { Some(x) => x.1 += 1, None => self.named.more.veil.push((id, 1)) } }
            }
            Fx::DoubleOwn => {
                let q = &mut self.pl[me as usize];
                let (e, x) = (q.energy, q.experience);
                q.experience += x;
                if e > 0 { self.gain_energy(me, e) }
                say!(self, "    the counters of {} are doubled", self.name(me));
            }
            Fx::Reap { n } => {
                let n = self.num(n, c).max(0);
                let mut seen: Vec<CardId> = (0..n).map_while(|_| self.pop_top(me)).collect();
                if seen.is_empty() { return }
                say!(self, "    reveals {}", seen.iter().map(|&k| self.def(k).name.as_str()).collect::<Vec<_>>().join(", "));
                for (kind, title) in [(CREATURE, "Put which creature onto the battlefield?"), (LAND, "Put which land onto the battlefield?")] {
                    let of: Vec<CardId> = seen.iter().copied().filter(|&k| self.def(k).types & kind != 0).collect();
                    let Some(k) = self.choose_card(me, title, about, true, &of, |g| (0..of.len()).max_by(|&a, &b| g.field_worth(of[a]).total_cmp(&g.field_worth(of[b])))) else { continue };
                    seen.remove(seen.iter().position(|&x| x == of[k]).unwrap());
                    self.place = Some(Place::Library);
                    self.enter(of[k], me, me, 0, false, false, None);
                }
                self.rng.shuffle(&mut seen);
                self.to_bottom(me, seen);
            }
            Fx::Unhook => {
                let of: Vec<(u32, u32)> = self.bf.iter().filter(|a| a.attached != 0 && a.types & ARTIFACT != 0 && self.def(a.card).kind_of("Equipment")).filter_map(|a| self.idx(a.attached).filter(|&j| self.bf[j].ctrl == me && self.bf[j].types & CREATURE != 0).map(|_| (a.id, a.attached))).collect();
                if of.is_empty() { self.pl[me as usize].no_target = true; return }
                let go = |g: &mut Game, k: usize| {
                    let Some(&(a, t)) = of.get(k) else { return };
                    if let Some(i) = g.idx(a) { g.bf[i].attached = 0 }
                    let Some(j) = g.idx(t) else { return };
                    g.bf[j].tapped = true;
                    g.bf[j].tkw |= INDESTRUCTIBLE;
                    say!(g, "    {} is indestructible this turn", g.def(g.bf[j].card).name);
                    g.refresh();
                };
                let k = self.ask_each(me, "Unattach which Equipment?", about, of.len() + 1, |_, k| or_none(of.get(k).map(|x| Pick::Perm(x.0))), go);
                go(self, k);
            }
            Fx::Elk { to, sub, pt, colors } => for id in self.aim_perms(None, "Which # becomes that?", to, c) {
                let Some(i) = self.idx(id) else { continue };
                say!(self, "    {} loses all abilities and is a {}/{} {sub}", self.def(self.bf[i].card).name, pt[0], pt[1]);
                let subs = self.db.sub_bit(sub);
                (self.bf[i].tkw, self.bf[i].tsafe, self.bf[i].guise) = (0, 0, (0, 0));
                // (what comes later counts)
                let lost = Some(self.bf[i].ckw);
                self.bf[i].shapes.push(blocks::Shape { types: CREATURE, subs, pt: Some(*pt), colors: Some(mask_of(colors) & 31), lasting: true, stripped: true, lost, sole: true, ..Default::default() });
            },
            Fx::StripAll { to } => for id in self.sel_perms(None, to, c) {
                let Some(i) = self.idx(id) else { continue };
                (self.bf[i].tkw, self.bf[i].tsafe, self.bf[i].guise) = (0, 0, (0, 0));
                let lost = Some(self.bf[i].ckw);
                self.bf[i].shapes.push(blocks::Shape { stripped: true, lost, ..Default::default() });
            },
            Fx::Glimpse { n, name } => {
                for _ in 0..*n {
                    let Some(card) = self.pop_top(me) else { break };
                    say!(self, "    exiles {} (playable)", self.def(card).name);
                    self.pl[me as usize].exile.push(Playable { card, until: self.turn, burn: 0, free: false, owner: me, any: false, by: GLIMPSED });
                }
                let k = self.db.index[name];
                self.named.more.glimpsed.push((me, k));
            }
            Fx::Brand { name } => {
                let card = self.db.index[name];
                self.pl[c.that as usize].rules.push(lasting::Rule { card, id: 0, until: Till::Next, made: self.turn, whose: Some(me) });
            }
            Fx::TopsBut { n } => {
                let mut found = vec![];
                for p in self.by_turn((0..self.pl.len() as u8).filter(|&p| self.pl[p as usize].alive).collect()) { if let Some(k) = self.exile_to_spell(p) { found.push((k, p)) } }
                if found.is_empty() { return }
                // (the opponent that has most to lose chooses)
                let of = self.opps(me);
                let w = self.weights(me);
                let Some(q) = self.choose_player(me, "Which opponent chooses?", about, &of, |_| of.iter().copied().min_by(|&a, &b| w[a as usize].total_cmp(&w[b as usize]))) else { return };
                let cards: Vec<CardId> = found.iter().map(|x| x.0).collect();
                let k = self.choose_card(q, "Choose a card that can't be cast", about, false, &cards, |g| (0..cards.len()).max_by(|&a, &b| { let v = |k: usize| g.def(cards[k]).mv as f32 + g.field_worth(cards[k]); v(a).total_cmp(&v(b)) }));
                if let Some(k) = k { let (card, o) = found.remove(k); say!(self, "    {} chooses {}", self.name(q), self.def(card).name); self.pl[o as usize].gone.push(card) }
                for _ in 0..*n { if self.over || !self.pl[me as usize].alive || !self.cast_one(me, &mut found, 99, After::Graveyard) { break } self.settle() }
                for (k, p) in found { self.pl[p as usize].gone.push(k) }
            }
            Fx::EndAgain => if self.named.more.ends == 0 { say!(self, "    another end step follows"); self.named.more.ends = 1 },
            Fx::KeepUnder { n } => {
                let most = self.num(n, c);
                let mut kept: Vec<u32> = vec![];
                for q in self.by_turn((0..self.pl.len() as u8).filter(|&p| self.pl[p as usize].alive).collect()) {
                    let own: Vec<(u32, i32, f32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.bf[i].types & CREATURE != 0).map(|i| (self.bf[i].id, self.bf[i].p, self.perm_value(i))).collect();
                    let mut mine: Vec<u32> = vec![];
                    if self.is_human(q) {
                        loop {
                            let sum: i32 = own.iter().filter(|x| mine.contains(&x.0)).map(|x| x.1).sum();
                            let of: Vec<u32> = own.iter().filter(|x| !mine.contains(&x.0) && sum + x.1 <= most).map(|x| x.0).collect();
                            if of.is_empty() || self.over { break }
                            let got = self.choose_perms(q, "Keep which creature?", about, |_| of.clone(), 0, 1, |_| of.iter().take(1).copied().collect());
                            let Some(&x) = got.first() else { break };
                            mine.push(x);
                        }
                    } else {
                        // the most value with that much power together
                        let cap = most.max(0) as usize;
                        let mut best: Vec<(f32, Vec<u32>)> = vec![(0.0, vec![]); cap + 1];
                        for &(id, p, v) in &own {
                            let p = p.max(0) as usize;
                            if p > cap { continue }
                            for s in (p..=cap).rev() { let x = best[s - p].0 + v.max(0.01); if x > best[s].0 { let mut l = best[s - p].1.clone(); l.push(id); best[s] = (x, l) } }
                        }
                        mine = best.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).map_or(vec![], |x| x.1);
                    }
                    kept.extend(mine);
                }
                let of: Vec<u32> = self.bf.iter().filter(|m| m.types & CREATURE != 0 && !kept.contains(&m.id)).map(|m| m.id).collect();
                let of: Vec<u32> = of.into_iter().filter(|&id| self.idx(id).is_some_and(|i| self.sacrificable(i))).collect();
                self.leave_together(&of, How::Sacrifice);
            }
            Fx::Vouch => {
                let ok = |g: &Game, i: usize| { let m = &g.bf[i]; m.types & CREATURE != 0 && m.rebound.is_none() && g.view(i).laden && g.targetable(i, me) };
                let Some(i) = self.choose_perm(me, "Which # returns to its owner's hand when it dies?", about, false, |g| (0..g.bf.len()).filter(|&i| ok(g, i)).collect(), |g| (0..g.bf.len()).filter(|&i| ok(g, i) && g.bf[i].ctrl == me).max_by(|&a, &b| {
                    let v = |i: usize| g.perm_value(i) + if g.dying.contains(&g.bf[i].id) { 50.0 } else { 0.0 };
                    v(a).total_cmp(&v(b))
                })) else { self.pl[me as usize].no_target = true; return };
                let Some(i) = self.targeted(i, me) else { return };
                say!(self, "    {} returns to its owner's hand if it dies this turn", self.def(self.bf[i].card).name);
                self.bf[i].rebound = Some(Some(HOMEWARD));
            }
            Fx::Vault => {
                let mut seen: Vec<CardId> = (0..5).map_while(|_| self.pop_top(me)).collect();
                if seen.is_empty() { return }
                let lands = self.lands(me);
                let mana = self.mana_available(me);
                let mut paid = 0;
                loop {
                    let life = self.pl[me as usize].life;
                    if self.pl[me as usize].library.len() < 5 || life <= 1 || self.pl[me as usize].fixed.is_some() || self.named.no_loss || self.over { break }
                    // (the best of five that are worth having: what the library has on average isn't looked at)
                    let worth = |g: &Game, k: CardId| { let d = g.def(k); if d.types & LAND != 0 { return if lands < 4 { 5.0 } else { 1.0 } } if d.types & PERMANENT == 0 { return d.r.value.unwrap_or(3.0) + 0.2 * d.mv as f32 } g.field_worth(k) - (d.mv - mana - 2).max(0) as f32 };
                    let stay = |g: &Game| { let best = seen.iter().map(|&k| worth(g, k)).fold(0.0, f32::max); best >= 6.0 - 0.5 * paid as f32 || life <= 12 || paid >= 6 };
                    let title = "Pay 1 life, put these cards on the bottom and look at the next five?";
                    let k = self.ask_by(me, &format!("{title} ({})", seen.iter().map(|&k| self.def(k).name.as_str()).collect::<Vec<_>>().join(", ")), about, 2, |_, k| no_yes(k), |g| !stay(g) as usize);
                    if k == 0 { break }
                    self.lose_life(me, 1);
                    paid += 1;
                    self.to_bottom(me, std::mem::take(&mut seen));
                    seen = (0..5).map_while(|_| self.pop_top(me)).collect();
                }
                if paid > 0 { say!(self, "    {} pays {paid} life", self.name(me)) }
                self.shuffle_library(me);
                self.pl[me as usize].library.extend(seen.iter().rev());
                static ORDER: Fx = Fx::Rearrange { n: 5 };
                if !seen.is_empty() { self.apply(&ORDER, c) }
                self.named.more.vaulted |= 1 << (me & 7);
            }
            Fx::OneMore => {
                // (what kinds there are: +1/+1, -1/-1, loyalty, lore, its own, others)
                let kinds = |g: &Game, i: usize| {
                    let m = &g.bf[i];
                    let mut v: Vec<Counted> = vec![];
                    if m.counters > 0 { v.push(Counted::of("+1/+1")) }
                    if m.counters < 0 { v.push(Counted::of("-1/-1")) }
                    if m.charge > 0 { v.push(if m.types & PLANESWALKER != 0 { Counted::of("loyalty") } else if !g.def(m.card).r.chapters.is_empty() { Counted::of("lore") } else { Counted::of("charge") }) }
                    for (k, n) in [("shield", m.shields), ("stun", m.stun)] { if n > 0 { v.push(Counted::of(k)) } }
                    v.extend(m.marks.iter().filter(|x| x.1 > 0).map(|x| x.0));
                    v
                };
                let mut of: Vec<(f32, u32, Counted)> = vec![];
                for i in 0..self.bf.len() {
                    if !self.targetable(i, me) { continue }
                    for k in kinds(self, i) {
                        let good = !matches!(k.0, "-1/-1" | "stun");
                        of.push((self.perm_value(i) + if k.0 == "loyalty" { 4.0 } else { 0.0 } + if good == (self.side(i) == me) { 100.0 } else { 0.0 }, self.bf[i].id, k));
                    }
                }
                if of.is_empty() { self.pl[me as usize].no_target = true; return }
                of.sort_by(|a, b| b.0.total_cmp(&a.0));
                if !self.is_human(me) { of.retain(|x| x.0 >= 100.0); of.truncate(5) }
                let go = |g: &mut Game, k: usize| if let Some(&(_, id, kind)) = of.get(k) { if let Some(i) = g.idx(id) { say!(g, "    another {} counter on {}", kind.0, g.def(g.bf[i].card).name); if kind.0 == "charge" { g.add_charge(i, 1) } else { g.put_kind(i, kind, 1, me) } g.refresh() } };
                let k = self.ask_each(me, "Another counter where?", about, of.len() + 1, |g, k| or_none(of.get(k).map(|x| Pick::Perm(x.1).with(format!("{} on {}", x.2.0, g.def(g.bf[g.idx(x.1).unwrap()].card).name)))), go);
                go(self, k);
            }
            Fx::Again => self.done = 1,
            Fx::Resemble => {
                if self.idx(c.src.id).is_none() { return }
                let q = me as usize;
                // (how much generic mana the cards to come would save, by what they share with it)
                let gain = |g: &Game, k: usize| {
                    let q = &g.pl[q];
                    let t = g.def(q.hand[k]).types & !BASIC;
                    let n = |c: &CardId| if g.def(*c).types & t != 0 { g.def(*c).cost.g.min(2) as f32 } else { 0.0 };
                    q.hand.iter().enumerate().filter(|x| x.0 != k).map(|x| n(x.1)).sum::<f32>() * 0.6 + q.library.iter().map(n).sum::<f32>() / q.library.len().max(1) as f32 * 3.0 - g.want(me, q.hand[k])
                };
                let ok = |g: &Game, k: CardId| g.def(k).types & LAND == 0;
                let Some(k) = self.choose_hand(me, "Exile which nonland card from your hand with it?", about, true, ok, |g| (0..g.pl[q].hand.len()).filter(|&k| ok(g, g.pl[q].hand[k])).max_by(|&a, &b| gain(g, a).total_cmp(&gain(g, b))).filter(|&k| gain(g, k) > 0.0 || g.pl[q].hand.len() > 2)) else { return };
                let card = self.pl[q].hand.remove(k);
                say!(self, "    {} is exiled with it", self.def(card).name);
                if let Some(i) = self.idx(c.src.id) { (self.bf[i].hidden, self.bf[i].hid_of) = (Some(card), me) }
            }
            Fx::Bombard => {
                let q = me as usize;
                let of: Vec<usize> = (0..self.pl[q].gy.len()).filter(|&k| self.def(self.pl[q].gy[k]).types & (INSTANT | SORCERY) != 0).collect();
                let Some(i) = self.idx(c.src.id) else { return };
                if !of.is_empty() {
                    let k = of[self.rng.below(of.len())];
                    let card = self.pl[q].gy.remove(k);
                    say!(self, "    exiles {}", self.def(card).name);
                    self.bf[i].kept.push((card, me));
                }
                let mut cards = self.bf[i].kept.clone();
                while !self.over && self.pl[q].alive && self.cast_one(me, &mut cards, 99, After::Nowhere) { self.settle() }
            }
            Fx::Liken { f, of, common: alike } => {
                let alike = *alike;
                let src = c.src.id;
                let ok = |g: &Game, f: &Filter, i: usize| g.fits_at(f, i, me, src) && g.targetable(i, me);
                let firsts: Vec<u32> = (0..self.bf.len()).filter(|&i| ok(self, f, i)).map(|i| self.bf[i].id).collect();
                let second = |g: &Game, a: u32| (0..g.bf.len()).filter(|&i| g.bf[i].id != a && ok(g, of, i) && g.idx(a).is_none_or(|j| g.bf[j].card != g.bf[i].card)).map(|i| g.bf[i].id).collect::<Vec<_>>();
                let mut few: Vec<(u32, u32)> = vec![];
                // (the least of what may change, and the best to be like)
                let mut a = firsts.clone();
                a.sort_by(|&x, &y| { let v = |x: u32| self.perm_value(self.idx(x).unwrap()); v(x).total_cmp(&v(y)) });
                for x in a.into_iter().take(3) { let mut b = second(self, x); b.sort_by(|&x, &y| { let v = |x: u32| self.perm_value(self.idx(x).unwrap()); v(y).total_cmp(&v(x)) }); few.extend(b.into_iter().take(4).map(|y| (x, y))) }
                if few.is_empty() { self.pl[me as usize].no_target = true; return }
                let is = |g: &mut Game, (a, b): (u32, u32)| {
                    let Some(j) = g.idx(b) else { return };
                    let m = &g.bf[j];
                    let (card, common, imprint) = (m.card, m.common, m.imprint);
                    g.becomes(a, card, common || alike, imprint, true);
                    if let Some(i) = g.idx(a) { g.bf[i].shapes.push(blocks::Shape { types: ARTIFACT, ..Default::default() }) }
                    g.refresh();
                };
                let try_it = |g: &mut Game, x: (u32, u32)| { is(g, x); if g.active == me && g.phase == Phase::Main1 && g.depth > 0 { g.attack_now() } };
                let Some(x) = self.ask_pair(me, ["Change which #?", "Into a copy of which #?"], about, &few, firsts, second, try_it) else { return };
                is(self, x);
            }
            Fx::Augury { n } => {
                let mut seen: Vec<CardId> = (0..*n).map_while(|_| self.pop_top(me)).collect();
                if seen.is_empty() { return }
                say!(self, "    exiles {}", seen.iter().map(|&k| self.def(k).name.as_str()).collect::<Vec<_>>().join(", "));
                let of: Vec<CardId> = seen.iter().copied().filter(|&k| self.def(k).types & LAND != 0).collect();
                if let Some(k) = self.choose_card(me, "Put which land onto the battlefield?", about, true, &of, |g| (0..of.len()).max_by(|&a, &b| g.field_worth(of[a]).total_cmp(&g.field_worth(of[b])))) {
                    seen.remove(seen.iter().position(|&x| x == of[k]).unwrap());
                    self.place = Some(Place::Exile);
                    self.enter(of[k], me, me, 0, false, false, None);
                    self.settle();
                }
                // (a spell of each type: which type a card with two of them counts as, is the one that fewer of the others have)
                let mut types: Vec<u8> = vec![CREATURE, ARTIFACT, ENCHANTMENT, INSTANT, SORCERY, PLANESWALKER];
                while !types.is_empty() && !self.over && self.pl[me as usize].alive {
                    let all = types.iter().fold(0, |a, t| a | t);
                    let (mut may, rest): (Vec<(CardId, u8)>, Vec<CardId>) = (seen.iter().filter(|&&k| self.def(k).types & all != 0).map(|&k| (k, me)).collect(), seen.iter().copied().filter(|&k| self.def(k).types & all == 0).collect());
                    let was: Vec<CardId> = may.iter().map(|x| x.0).collect();
                    if !self.cast_one(me, &mut may, 99, After::Graveyard) { break }
                    self.settle();
                    let left: Vec<CardId> = may.iter().map(|x| x.0).collect();
                    let cast = was.iter().copied().find(|k| was.iter().filter(|x| *x == k).count() > left.iter().filter(|x| *x == k).count());
                    let t = self.def(cast.unwrap()).types & all;
                    let k = (0..types.len()).filter(|&k| types[k] & t != 0).min_by_key(|&k| left.iter().filter(|&&x| self.def(x).types & types[k] != 0).count()).unwrap();
                    types.remove(k);
                    seen = left.into_iter().chain(rest).collect();
                }
                self.pl[me as usize].gone.extend(seen);
            }
            Fx::ManifestHands { n } => {
                // (any two players; the pilot takes itself and the biggest threat, which loses the choice of when, and draws for it)
                let of: Vec<u8> = self.open_players(me, true).into_iter().filter(|&q| !self.pl[q as usize].hand.is_empty()).collect();
                let w = self.weights(me);
                let foe = of.iter().copied().filter(|&q| q != me && self.pl[q as usize].hand.len() >= *n as usize).max_by(|&a, &b| w[a as usize].total_cmp(&w[b as usize]));
                let want: Vec<u8> = of.iter().copied().filter(|&q| q == me).chain(foe).collect();
                let mut to: Vec<u8> = vec![];
                for k in 0..2 {
                    let left: Vec<u8> = of.iter().copied().filter(|q| !to.contains(q)).collect();
                    let k = self.ask_by(me, &format!("Which player manifests {n} cards from hand?"), about, left.len() + 1, |_, k| or_none(left.get(k).map(|&q| Pick::Player(q))), |_| want.get(k).and_then(|q| left.iter().position(|x| x == q)).unwrap_or(left.len()));
                    match left.get(k) { Some(&q) => to.push(q), None => break }
                }
                let mut drawn = 0;
                for q in to {
                    for _ in 0..*n {
                        let (lands, mana) = (self.lands(q), self.mana_available(q));
                        let least = |g: &Game| { let h = &g.pl[q as usize].hand; (0..h.len()).min_by(|&a, &b| g.hand_value(q, h[a], lands, mana).total_cmp(&g.hand_value(q, h[b], lands, mana))) };
                        let Some(k) = self.choose_hand(q, "Manifest which card?", about, false, |_, _| true, least) else { break };
                        let card = self.pl[q as usize].hand.remove(k);
                        self.face_down = Some(card);
                        self.enter(self.db.index["Manifest 2/2"], q, q, 0, false, false, None);
                        drawn += 1;
                    }
                }
                say!(self, "    {drawn} cards are manifested");
                self.draw(me, drawn);
            }
            Fx::Vat => {
                let (card, q) = (c.it.real, c.it.owner);
                let Some(i) = self.idx(c.src.id) else { return };
                let Some(k) = self.pl[q as usize].gy.iter().rposition(|&x| x == card) else { return };
                let now = self.bf[i].kept.iter().map(|x| self.field_worth(x.0)).fold(-1.0, f32::max);
                if !self.choose_may(me, &format!("Exile {} with it?", self.def(card).name), about, |g| g.field_worth(card) > now) { return }
                self.pl[q as usize].gy.remove(k);
                say!(self, "    exiles {} with it", self.def(card).name);
                let old = std::mem::replace(&mut self.bf[i].kept, vec![(card, q)]);
                for (k, o) in old { self.to_gy(o, k) }
            }
            Fx::WithKept { fx } => {
                let Some(&(card, _)) = self.idx(c.src.id).and_then(|i| self.bf[i].kept.last()) else { self.pl[me as usize].no_target = true; return };
                c.it = self.card_view(card, me);
                self.run(fx, c);
            }
            Fx::AddFor { n, ab } => {
                let n = self.num(n, c);
                if n <= 0 { return }
                let id = if ab.c == "any" { self.deck(me).colors } else { mask_of(&ab.c) };
                let left: Vec<usize> = (0..6).filter(|k| id >> k & 1 == 1).collect();
                let left = if left.is_empty() { vec![5] } else { left };
                let v0 = c.src;
                let only = ab.only.as_ref();
                // (what the cards that it can pay for ask for)
                let need = |g: &Game, k: usize| -> i32 {
                    let q = &g.pl[me as usize];
                    let had = q.pool[k] + q.tied.iter().filter(|t| t.0 as usize == k).map(|t| t.1).sum::<i32>();
                    if k == 5 { return -1 }
                    q.hand.iter().copied().chain(g.at_home(me).map(|x| x.1)).filter(|&h| only.is_none_or(|f| g.fits(f, &g.card_view(h, me), me, v0.id))).map(|h| (g.def(h).cost.c[k] as i32 - had).max(0)).sum::<i32>() * 10 - had
                };
                // (a person says how much of a colour at once: 21 mana aren't 21 questions)
                if self.is_human(me) && n > 1 && !ab.same && left.len() > 1 {
                    let (mut open, mut rest) = (left.clone(), n);
                    while rest > 0 && !self.over {
                        let k = if open.len() == 1 { 0 } else { self.ask_by(me, &format!("Add mana of which colour? ({rest} left)"), about, open.len(), |_, k| Pick::Text(COLOUR_NAMES.get(open[k]).copied().unwrap_or("Colourless").into()), |g| (0..open.len()).max_by_key(|&k| (need(g, open[k]), -(k as i32))).unwrap_or(0)) };
                        let c = open.remove(k);
                        let of: Vec<i32> = (1..=rest).rev().collect();
                        let m = if open.is_empty() || rest == 1 { rest } else { of[self.choose_number(me, "How much of it?", about, &of, |_| 0)] };
                        rest -= m;
                        let t = &mut self.pl[me as usize].tied;
                        match t.iter_mut().find(|t| t.0 as usize == c && std::ptr::eq(t.2, &**ab)) { Some(t) => t.1 += m, None => t.push((c as u8, m, ab)) }
                    }
                    say!(self, "    adds {n} mana that is only for some things");
                    return;
                }
                let mut last = None;
                for _ in 0..n.min(200) {
                    let k = match last.filter(|_| ab.same || left.len() == 1) { Some(k) => k, None => left[self.ask_by(me, "Add mana of which colour?", about, left.len(), |_, k| Pick::Text(COLOUR_NAMES.get(left[k]).copied().unwrap_or("Colourless").into()), |g| (0..left.len()).max_by_key(|&k| (need(g, left[k]), -(k as i32))).unwrap_or(0))] };
                    last = Some(k);
                    let t = &mut self.pl[me as usize].tied;
                    match t.iter_mut().find(|t| t.0 as usize == k && std::ptr::eq(t.2, &**ab)) { Some(t) => t.1 += 1, None => t.push((k as u8, 1, ab)) }
                }
                say!(self, "    adds {n} mana that is only for some things");
            }
            Fx::Council => {
                let all: Vec<u8> = std::iter::once(me).chain(self.opps(me)).collect();
                let mut money = vec![];
                for q in all {
                    let k = self.ask_by(q, "Vote for time (an extra turn) or money (a permanent of yours)?", about, 2, |_, k| Pick::Text(["Time", "Money"][k].into()), |g| (q != me && g.sells(q)) as usize);
                    say!(self, "    {} votes for {}", self.name(q), ["time", "money"][k]);
                    if k == 0 { self.extra_turns.push(me) } else { money.push(q) }
                }
                for q in money {
                    let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].owner == q).collect::<Vec<_>>();
                    let Some(i) = self.choose_perm(me, "Gain control of which permanent?", about, false, of, |g| of(g).into_iter().max_by(|&a, &b| { let v = |i: usize| g.perm_value(i) + if g.bf[i].ctrl == me { -50.0 } else { 0.0 }; v(a).total_cmp(&v(b)) })) else { continue };
                    say!(self, "    {} takes {}", self.name(me), self.def(self.bf[i].card).name);
                    self.take_control(i, me);
                    self.refresh();
                }
            }
            Fx::Charms { of } => {
                // two modes, each for another player
                let open: Vec<u8> = self.open_players(me, true);
                let mut all: Vec<(usize, u8, usize, u8)> = vec![];
                let weak = self.players(&Sel::WeakOpp, c).first().copied();
                for a in 0..of.len() { for b in a + 1..of.len() { for &p in &open { for &q in &open {
                    if p == q || !self.is_human(me) && !(p == me && Some(q) == weak || q == me && Some(p) == weak) { continue }
                    all.push((a, p, b, q));
                } } } }
                let that = c.that;
                let base = Ctx { used: vec![], ..Game::again(c) };
                let go = |g: &mut Game, k: usize| if let Some(&(a, p, b, q)) = all.get(k) { let mut c = Game::again(&base); c.that = p; g.run(&of[a], &mut c); c.that = q; g.run(&of[b], &mut c) };
                let show = |g: &Game, k: usize| or_none(all.get(k).map(|&(a, p, b, q)| Pick::Text(format!("{}: {}; {}: {}", g.name(p), g.words_on(&of[a], &base.src, &base.it), g.name(q), g.words_on(&of[b], &base.src, &base.it)))));
                let k = self.ask_each(me, "Choose two, each for another player", about, all.len() + 1, show, go);
                go(self, k);
                c.that = that;
            }
            Fx::Marshal => { say!(self, "    {} chooses how creatures block", self.name(me)); self.named.more.marshal = Some(me) }
            Fx::Wonder { n } => {
                let mut found: Vec<(CardId, u8)> = vec![];
                for q in self.opps(me) {
                    let mut rest = vec![];
                    while let Some(k) = self.pop_top(q) { if self.def(k).types & (INSTANT | SORCERY) != 0 { say!(self, "    {} exiles {}", self.name(q), self.def(k).name); found.push((k, q)); break } rest.push(k) }
                    self.pl[q as usize].library.extend(rest);
                    self.shuffle_library(q);
                }
                for _ in 0..*n { if self.over || !self.pl[me as usize].alive || !self.cast_one(me, &mut found, 99, After::Graveyard) { break } self.settle() }
                for (k, q) in found { self.pl[q as usize].gone.push(k) }
            }
            Fx::Boneyard => {
                let q = c.that as usize;
                let Some(k) = self.pl[q].gy.iter().rposition(|&x| x == c.it.card) else { return };
                let card = self.pl[q].gy.remove(k);
                say!(self, "    {} is exiled with a stash counter", self.def(card).name);
                self.pl[me as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: q as u8, any: true, by: STASH });
            }
            Fx::PickGrave { f } => {
                let q = c.that;
                let mut of: Vec<CardId> = self.pl[q as usize].gy.iter().copied().filter(|&k| self.fits(f, &self.card_view(k, q), me, 0)).collect();
                of.sort_by_key(|&k| (-self.def(k).mv, k));
                of.dedup();
                let way = |g: &mut Game, card: CardId| -> Option<Action> {
                    let k = g.pl[q as usize].gy.iter().rposition(|&x| x == card)?;
                    g.pl[q as usize].gy.remove(k);
                    let until = g.turn;
                    g.pl[me as usize].exile.push(Playable { card, until, burn: 0, free: false, owner: q, any: true, by: 0 });
                    let i = g.pl[me as usize].exile.len() - 1;
                    let x = g.def(card).plain_x();
                    let best = if g.def(card).cost.x > 0 { (0..=12).rev().map(|x| Action::Cast(From::Exile(i), x)).find(|&a| g.legal(me, a)) } else { [x, 0].into_iter().map(|x| Action::Cast(From::Exile(i), x)).find(|&a| g.legal(me, a)) };
                    if best.is_none() { g.pl[me as usize].exile.pop(); g.pl[q as usize].gy.push(card) }
                    best
                };
                of.retain(|&k| way(&mut self.probe(), k).is_some());
                if !self.is_human(me) { of.truncate(5) }
                if of.is_empty() { return }
                let go = |g: &mut Game, k: usize| if let Some(&card) = of.get(k) { if let Some(a) = way(g, card) { g.act(me, a) } };
                let k = self.ask_each(me, "Cast which card from that graveyard?", about, of.len() + 1, |_, k| or_none(of.get(k).map(|&k| Pick::Card(k))), go);
                go(self, k);
            }
            Fx::Meld { with, name } => {
                let me_id = c.src.id;
                let Some(i) = self.idx(me_id).filter(|&i| self.bf[i].owner == me && self.bf[i].ctrl == me && !self.def(self.bf[i].real()).token) else { return };
                let Some(j) = self.bf.iter().position(|m| m.id != me_id && m.ctrl == me && m.owner == me && !m.copy && self.def(m.real()).name == *with) else { return };
                let (other, new) = (self.bf[j].real(), self.db.index[name]);
                say!(self, "    {} and {with} meld into {name}", self.def(self.bf[i].card).name);
                let front = self.bf[i].real();
                // (both leave, and one new permanent enters)
                let bosses = [self.is_commander(&self.bf[i]), self.is_commander(&self.bf[j])];
                self.leave_together(&[me_id, self.bf[j].id], How::Exile);
                let out = |g: &mut Game, k: CardId, boss: bool| if boss { g.call_out(me, k) } else { let l = &mut g.pl[me as usize].gone; l.iter().rposition(|&x| x == k).map(|n| l.remove(n)).is_some() };
                if !out(self, front, bosses[0]) { return }
                if !out(self, other, bosses[1]) { self.pl[me as usize].gone.push(front); return }
                self.back_of = Some(front);
                let id = self.enter(new, me, me, 0, false, false, None);
                self.named.more.melded.push((id, other, me));
                self.refresh();
            }
            Fx::LikeCard { name } => {
                let mana = self.mana_available(me);
                let mut of: Vec<CardId> = self.pl[me as usize].gy.iter().copied().filter(|&k| self.def(k).types & CREATURE != 0 && self.def(k).mv <= mana).collect();
                of.sort();
                of.dedup();
                of.retain(|&k| self.can_pay(me, &Cost { g: self.def(k).mv as u8, ..Cost::default() }, None, c.src.id));
                of.sort_by(|&a, &b| self.field_worth(b).total_cmp(&self.field_worth(a)));
                if !self.is_human(me) { of.truncate(4) }
                if of.is_empty() || self.idx(c.src.id).is_none() { self.pl[me as usize].no_target = true; return }
                let id = c.src.id;
                let also = self.db.index[name];
                let go = |g: &mut Game, k: usize| if let Some(&card) = of.get(k) {
                    g.crime(me);
                    g.pay(me, &Cost { g: g.def(card).mv as u8, ..Cost::default() }, None, id);
                    g.becomes(id, card, false, None, false);
                    if let Some(i) = g.idx(id) {
                        let m = &mut g.bf[i];
                        m.shapes.retain(|s| !s.copied);
                        m.shapes.push(blocks::Shape { kw: FLYING, lasting: true, copied: true, ..Default::default() });
                        m.also = Some(also);
                    }
                    g.refresh();
                };
                let k = self.ask_each(me, "Pay its mana value and become a copy of which card?", about, of.len() + 1, |_, k| or_none(of.get(k).map(|&k| Pick::Card(k))), go);
                if k >= of.len() { self.pl[me as usize].no_target = true }
                go(self, k);
            }
            Fx::LikeIt => {
                let (id, t) = (c.src.id, c.it.id);
                if id == t || self.idx(id).is_none() { return }
                let Some(j) = self.idx(t) else { return };
                let (card, imprint) = (self.bf[j].card, self.bf[j].imprint);
                let go = |g: &mut Game| {
                    g.becomes(id, card, false, imprint, true);
                    if let Some(i) = g.idx(id) { g.bf[i].shapes.push(blocks::Shape { noble: true, ..Default::default() }) }
                    g.refresh();
                };
                let title = self.titled(me, || format!("Become a copy of {} this turn?", self.def(card).name));
                if self.ask_each(me, &title, about, 2, |_, k| yes_no(k), |g, k| { if k == 0 { go(g) } if g.active == me && g.phase == Phase::Main1 { g.attack_now() } }) == 0 { go(self) }
            }
            Fx::GraveTurn => {
                for q in self.opps(me) {
                    let of: Vec<CardId> = self.pl[q as usize].gy.iter().copied().filter(|&k| self.def(k).types & (INSTANT | SORCERY) != 0).collect();
                    for card in of { let until = self.turn; self.pl[me as usize].exile.push(Playable { card, until, burn: 0, free: false, owner: q, any: false, by: BURIED }) }
                }
                say!(self, "    {} may cast instants and sorceries from any graveyard this turn", self.name(me));
            }
            Fx::RegenAll { to } => for id in self.sel_perms(None, to, c) { if let Some(i) = self.idx(id) { self.bf[i].shield += 1 } },
            Fx::Compel => {
                let a = c.it.id;
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].types & CREATURE != 0 && g.bf[i].ctrl != me && !g.bf[i].tapped && g.targetable(i, me)).collect::<Vec<_>>();
                // (one that dies and doesn't kill)
                let gain = |g: &Game, i: usize| { let Some(j) = g.idx(a) else { return -1.0 }; let (x, y) = (&g.bf[j], &g.bf[i]); if !g.can_block(y, x.kw) { return -1.0 } let (kills, dies) = (x.p >= y.t - y.dmg && y.kw & INDESTRUCTIBLE == 0, y.p >= x.t - x.dmg && x.kw & INDESTRUCTIBLE == 0); if kills { g.perm_value(i) - if dies { g.perm_value(j) } else { 0.0 } } else { -1.0 } };
                let Some(i) = self.choose_perm(me, "Which creature must block it if able?", about, true, of, |g| of(g).into_iter().filter(|&i| gain(g, i) > 0.0).max_by(|&a, &b| gain(g, a).total_cmp(&gain(g, b)))) else { return };
                let Some(i) = self.targeted(i, me) else { return };
                say!(self, "    {} has to block {} if it can", self.def(self.bf[i].card).name, self.def(c.it.card).name);
                let b = self.bf[i].id;
                self.named.more.compelled.push((b, a));
            }
            Fx::WalkOut => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].kw & DEFENDER != 0 && !g.named.more.walkers.contains(&g.bf[i].id) && g.targetable(i, me)).collect::<Vec<_>>();
                let Some(i) = self.choose_perm(me, "Which creature can attack as though it didn't have defender?", about, false, of, |g| of(g).into_iter().filter(|&i| g.bf[i].ctrl == me && g.bf[i].kw & CANT_ATTACK != 0 && !g.bf[i].tapped && (!g.bf[i].sick || g.bf[i].kw & HASTE != 0)).max_by_key(|&i| (g.bf[i].t.max(g.bf[i].p), g.bf[i].id))) else { self.pl[me as usize].no_target = true; return };
                let Some(i) = self.targeted(i, me) else { return };
                say!(self, "    {} can attack this turn", self.def(self.bf[i].card).name);
                let id = self.bf[i].id;
                self.named.more.walkers.push(id);
                self.refresh();
            }
            _ => unreachable!(),
        }
    }
}
