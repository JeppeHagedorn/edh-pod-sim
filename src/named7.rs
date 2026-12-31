//! Cards by name, the seventh list: coin flips, waterbending as a price of spells, skulk, creatures that a permanent goads, split second and flash that somebody lends, life and damage that
//! come to something else, what happened this turn. What it remembers is `Seven` (`named.seven`, src/named.rs); the entries are in data/cards/common.json, the tests in src/tests/named7.rs.
//! A child module of game.rs.
use super::*;
use crate::pilot::Target;
use crate::say;

/// `Playable::by` from here on: under a condition (`Seven::leases`).
const LEASED: u32 = 1 << 22;
pub(super) fn leased(by: u32) -> bool { by >= LEASED && by < LEASED + 256 }

/// What these rules remember.
#[derive(Clone, Default)]
pub(crate) struct Seven {
    /// this turn: the permanents that got a counter, by whom, whether it was a creature then / spells that mana from an artifact paid for
    pub(super) counted: Vec<(u32, u8, bool)>,
    rocked: Vec<(CardId, u8)>,
    /// ... who has searched a library, by bit / the players a creature or planeswalker of whom was dealt more damage than it needed
    searched: u8,
    exceeded: u8,
    /// creatures that entered this turn, and those of the last turn: under whose control, which
    came: Vec<(u8, u32)>,
    came_last: Vec<(u8, u32)>,
    /// Permanents that were cast for their escape cost.
    pub(super) escaped: Vec<u32>,
    /// creatures that dealt combat damage to a player this turn / spells cast this turn, by whom
    pub(super) prowlers: Vec<View>,
    pub(super) casts: Vec<(u8, View)>,
    /// how many Phyrexian symbols of the last planeswalker spell were paid with life
    pub(super) bled: i32,
    /// under what conditions exiled cards may be played (`Playable::by`): the source, as long as it is there or not
    leases: Vec<(View, bool, &'static Cond)>,
    /// whose graveyard goes back into the library (Gaea's Blessing)
    pub(super) blessed: Vec<u8>,
    /// the tokens that a source has made (Faerie Artisans)
    made: Vec<(u32, u32)>,
    /// permanents with `Rules::heads` and their +1/+1 counters
    heads: Vec<(u32, i32)>,
    /// blockers that have left a combat (its number)
    left: Vec<(u32, i32)>,
    /// cards that are exiled once they have been cast from the graveyard
    burns: Vec<(u8, CardId)>,
    /// the spell whose damage can't be prevented
    pub(super) baned: Option<CardId>,
    /// what is caught now is airbent
    pub(super) airs: bool,
    /// of the mana spent on the last spell: colorless, from artifacts
    paid: [i32; 2],
    /// ... what each of its mana could be, and the symbols of the cost
    units: (Vec<u8>, [u8; 5]),
    /// how many artifacts and creatures were to be tapped for the last price that was worked out
    bent: std::cell::Cell<i32>,
    /// cards discarded this turn, by whom (`Way::Discarded`)
    pub(super) tossed: Vec<View>,
}

impl Game {
    // ---- what happened
    pub(super) fn named7_turn(&mut self, _p: u8) {
        let s = &mut self.named.seven;
        (s.searched, s.exceeded) = (0, 0);
        s.counted.clear();
        s.prowlers.clear();
        s.casts.clear();
        s.rocked.clear();
        s.tossed.clear();
        s.left.clear();
        s.burns.clear();
        s.came_last = std::mem::take(&mut s.came);
    }
    pub(super) fn named7_note(&mut self, ev: Ev, it: &View, that: u8) {
        match ev {
            Ev::Searched => self.named.seven.searched |= 1 << (that & 7),
            Ev::Enter if it.types & CREATURE != 0 => self.named.seven.came.push((it.ctrl, it.id)),
            _ => {}
        }
    }
    /// Damage is about to be dealt to the permanent at i: more than it takes?
    pub(super) fn exceeds(&mut self, i: usize, n: i32, src: &View) {
        let m = &self.bf[i];
        let over = |need: i32| n > need;
        let hit = m.types & PLANESWALKER != 0 && over(m.charge.max(0))
            || m.types & CREATURE != 0 && over(if m.deathtouched { 0 } else { (m.t - m.dmg).clamp(0, if src.kw & DEATHTOUCH != 0 { 1 } else { i32::MAX }) });
        if hit { self.named.seven.exceeded |= 1 << (m.ctrl & 7) }
    }
    pub(super) fn cond7(&self, k: &Cond, c: &Ctx) -> bool {
        let (me, s) = (c.ctrl, &self.named.seven);
        match k {
            Cond::AimedAtUs => self.aimed_at_mine(me, -99) || self.stack.last().is_some_and(|x| x.ctrl != me) && self.other_targets(me).is_some_and(|t| t.0 == PLAYER | me as u32),
            Cond::AimedAtLead => self.stack.last().is_some_and(|x| x.ctrl != me) && self.other_targets(me).filter(|t| t.0 & PLAYER == 0).and_then(|t| self.idx(t.0)).is_some_and(|i| self.bf[i].ctrl == me && self.is_commander(&self.bf[i])),
            Cond::YouCounted => s.counted.iter().any(|x| x.1 == me && x.2),
            Cond::SrcCounted => s.counted.iter().any(|x| x.0 == c.src.id),
            Cond::OppSearched => (0..8).any(|q| q != me as usize && s.searched >> q & 1 == 1),
            Cond::OppExceeded => (0..8).any(|q| q != me as usize && s.exceeded >> q & 1 == 1),
            Cond::Escaped => s.escaped.contains(&c.src.id),
            Cond::CameLast => s.came_last.iter().any(|x| x.0 == me && x.1 != c.src.id),
            Cond::Prowled(f) => s.prowlers.iter().any(|v| v.ctrl == me && self.fits(f, v, me, 0)),
            Cond::YourEnd => self.active == me && self.aside && self.phase == Phase::Main2,
            _ => false,
        }
    }
    pub(super) fn num7(&self, n: &Num, c: &Ctx) -> i32 {
        match n {
            Num::Paid('C') => self.named.seven.paid[0],
            Num::Paid(_) => self.named.seven.paid[1],
            Num::PaidAll(of) => self.spent_all(*of) as i32,
            Num::FoesHurt => (0..self.pl.len()).filter(|&q| q != c.ctrl as usize).map(|q| self.pl[q].dmg_turn).sum(),
            _ => self.pl.iter().filter(|q| !q.alive).count() as i32,
        }
    }
    pub(super) fn fits7(&self, k: &More, v: &View) -> bool {
        (k.with_sub == 0 || v.subs & k.with_sub != 0 || v.kw & CHANGELING != 0)
            && (!k.vanilla || { let d = self.def(v.card); v.kw & !(MODIFIED | BEARER) == 0 && (d.text.is_empty() && d.r.trig.is_empty() && d.r.act.is_empty() && d.r.mana.is_empty() && d.r.stat.is_empty() || /* face down: turning it up is no ability of it */ d.name == "Manifest 2/2" || self.idx(v.id).is_some_and(|i| self.bf[i].blank)) })
            && (!k.milled || self.named.log.iter().any(|(e, w, _)| *e == Ev::Sunk && w.card == v.card && w.owner == v.owner) || self.past.iter().any(|(e, w)| *e == Ev::Buried && w.card == v.card && w.owner == v.owner && w.whence == Some(Place::Library)))
            // (cards of one name aren't told apart)
            && (!k.strewn || { let n = |ev: Ev| self.past.iter().filter(|(e, w)| *e == ev && w.real == v.real && w.owner == v.owner).count(); n(Ev::Buried) > n(Ev::Grave) })
    }

    // ---- mana
    /// Can each of these symbols be paid by another one of these mana (which colours each could be, as bits)?
    fn matched(asks: &[usize], units: &[u8]) -> bool {
        fn place(c: usize, units: &[u8], of: &mut [Option<usize>], seen: &mut [bool]) -> bool {
            (0..units.len()).any(|u| units[u] >> c & 1 == 1 && !seen[u] && { seen[u] = true; of[u].is_none_or(|d| place(d, units, of, seen)) && { of[u] = Some(c); true } })
        }
        let mut at = vec![None; units.len()];
        asks.iter().all(|&c| { let mut seen = vec![false; units.len()]; place(c, units, &mut at, &mut seen) })
    }
    /// Was mana of each of these colours spent on the last spell, besides what its coloured symbols took?
    fn spent_all(&self, of: u8) -> bool {
        let (units, pips) = &self.named.seven.units;
        let mut asks: Vec<usize> = (0..5).flat_map(|k| std::iter::repeat_n(k, pips[k].max((of >> k & 1 == 1) as u8) as usize)).collect();
        asks.truncate(20);
        Game::matched(&asks, units)
    }
    /// The mana that a spell is paid with: how much of it is colorless, and how much comes from artifacts. What is left over in `pool` wasn't spent.
    pub(super) fn note_paid(&mut self, p: u8, used: &[usize], pool: &[i32; 6], spell: Option<&View>, cost: &Cost) {
        let was = self.pl[p as usize].pool;
        // (its colours, can it be colorless, from an artifact, is it one of several of that source)
        let mut of: Vec<(u8, bool, bool, bool)> = (0..5).flat_map(|k| std::iter::repeat_n((1u8 << k, false, false, false), (was[k] - pool[k]).clamp(0, 20) as usize)).collect();
        of.extend(std::iter::repeat_n((0, true, false, false), (was[5] - pool[5]).clamp(0, 20) as usize));
        for &i in used {
            if self.convokes(i, spell) { continue }
            let (n, d) = (self.mana_at(i).clamp(1, 20), self.def(self.bf[i].card));
            let mask = d.r.mana.iter().fold(0, |k, a| k | self.makes(p, a)) & 31;
            let clear = !self.bf[i].gilded && d.r.mana.iter().any(|a| a.c == "C");
            for _ in 0..n { of.push((mask, clear, self.bf[i].types & ARTIFACT != 0, n > 1)) }
        }
        for k in 0..6 { for _ in 0..(pool[k] - was[k]).clamp(0, 40) {
            let Some(j) = of.iter().rposition(|u| u.3 && if k < 5 { u.0 >> k & 1 == 1 } else { u.1 }).or_else(|| of.iter().rposition(|u| u.3)) else { break };
            of.remove(j);
        } }
        // (what may be either is colorless wherever the coloured symbols can do without it)
        let asks: Vec<usize> = (0..5).flat_map(|k| std::iter::repeat_n(k, cost.c[k] as usize)).take(20).collect();
        let mut units: Vec<u8> = of.iter().map(|u| u.0).collect();
        self.named.seven.units = (units.clone(), cost.c);
        let mut clear = 0;
        for (k, u) in of.iter().enumerate() {
            if !u.1 { continue }
            let mask = std::mem::take(&mut units[k]);
            if mask == 0 || Game::matched(&asks, &units) { clear += 1 } else { units[k] = mask }
        }
        let rock = of.iter().filter(|u| u.2).count() as i32;
        self.named.seven.paid = [clear, rock];
        if let (true, Some(v)) = (rock > 0, spell) { self.named.seven.rocked.push((v.card, p)) }
    }
    /// Waterbend: how much less of the generic mana of its kicker this spell needs, once as few artifacts and creatures as needed are tapped for the rest.
    pub(super) fn bent_off(&self, p: u8, full: &Cost, x: i32, d: &Card) -> i32 {
        let most = d.r.bends_n + if d.r.multikicker.is_some() { x.max(0) } else if x == 1 { d.r.kicker.map_or(0, |k| k.g as i32) } else { 0 };
        let n = self.bent_with(p, full, most).unwrap_or(0);
        self.named.seven.bent.set(n);
        n
    }
    /// ... and those are tapped, before the mana is paid.
    pub(super) fn bend_spell(&mut self, p: u8, d: &'static Card, x: i32) {
        let n = self.named.seven.bent.get();
        for id in self.benders(p).into_iter().take(n.max(0) as usize) { let i = self.idx(id).unwrap(); self.bf[i].tapped = true; say!(self, "    taps {}", self.def(self.bf[i].card).name) }
        if self.any.leaders && (x > 0 || d.r.bends_n > 0) { self.bent_by(p, staples::WATER_BENT) }
    }
    /// What the spell costs besides mana by the rules here: can p pay it?
    pub(super) fn can_pay7(&self, p: u8, card: CardId, f: From, _x: i32) -> bool {
        let d = self.def(card);
        !(d.r.tax_life && f == From::Cmd) || { let t = self.pl[p as usize].tax; t == 0 || self.pl[p as usize].life >= t && !self.life_stays(p) }
    }
    /// ... and it is paid.
    pub(super) fn pay7(&mut self, p: u8, card: CardId, f: From) {
        if self.def(card).r.tax_life && f == From::Cmd { let t = self.pl[p as usize].tax - 2; if t > 0 { say!(self, "    {} pays {t} life", self.name(p)); self.lose_life(p, t) } }
    }
    fn life_stays(&self, p: u8) -> bool { let q = &self.pl[p as usize]; q.fixed.is_some() || q.aegis.is_some() || self.named.no_loss }
    /// What of p's goes back to hand for such a cost, the least useful first.
    pub(super) fn homing(&self, p: u8, f: &Filter, dies: bool) -> Vec<u32> {
        let mut v: Vec<(bool, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.fits_at(f, i, p, 0) && (!dies || self.sacrificable(i))).map(|i| (!self.bf[i].tapped, self.bf[i].id)).collect();
        v.sort();
        v.into_iter().map(|x| x.1).collect()
    }
    pub(super) fn send_homes(&mut self, p: u8, card: CardId, e: &'static FNum, dies: bool) {
        let n = self.num(&e.n, &self.ctx(p, self.card_view(card, p))) as usize;
        let of = self.choose_perms(p, if dies { "Sacrifice which #?" } else { "Return which # to hand?" }, Some(card), |g| g.homing(p, &e.f, dies), n, n, |g| g.homing(p, &e.f, dies).into_iter().take(n).collect());
        for &id in &of { if let Some(i) = self.idx(id) { say!(self, "    {} {}", if dies { "sacrifices" } else { "returns" }, self.def(self.bf[i].card).name) } }
        self.go_together(&of, if dies { How::Sacrifice } else { How::Bounce }, true);
    }
    /// The cards in hand that fit these filters, each another one (None: there aren't enough). `not`: the place of the card itself.
    fn pitches(&self, p: u8, of: &[Filter], not: Option<usize>) -> Option<Vec<usize>> {
        let h = &self.pl[p as usize].hand;
        let mut out: Vec<usize> = vec![];
        for f in of {
            let k = (0..h.len()).filter(|&k| Some(k) != not && !out.contains(&k) && self.fits(f, &self.card_view(h[k], p), p, 0)).min_by(|&a, &b| self.want(p, h[a]).total_cmp(&self.want(p, h[b])))?;
            out.push(k);
        }
        Some(out)
    }
    pub(super) fn pitchable(&self, p: u8, of: &[Filter], from: From) -> bool { of.is_empty() || self.pitches(p, of, if let From::Hand(k) = from { Some(k) } else { None }).is_some() }
    pub(super) fn pitch_all(&mut self, p: u8, card: CardId, of: &'static [Filter]) {
        // (the card itself has left the hand; what only one card fits comes first in the list)
        let mut gone = vec![];
        for (n, f) in of.iter().enumerate() {
            let hint = self.pitches(p, &of[n..], None).map(|v| v[0]);
            let Some(k) = self.choose_hand(p, "Discard which card?", Some(card), false, |g, k| g.fits(f, &g.card_view(k, p), p, 0), |_| hint) else { continue };
            gone.push(self.pl[p as usize].hand.remove(k));
        }
        let n = self.pl[p as usize].hand.len();
        self.pl[p as usize].hand.extend(&gone);
        self.discard_these(p, (n..n + gone.len()).collect());
    }
    // ---- graveyards
    /// Every matching card that lies there now may be cast this turn.
    pub(super) fn open_all(&mut self, p: u8, f: &Filter) {
        let all: Vec<CardId> = self.pl[p as usize].gy.iter().copied().filter(|&k| self.def(k).types & LAND == 0 && self.fits(f, &self.card_view(k, p), p, 0)).collect();
        say!(self, "    {} cards may be cast from the graveyard", all.len());
        self.pl[p as usize].opened.extend(all);
    }
    /// ... and this one is exiled afterwards.
    pub(super) fn burns7(&mut self, p: u8, card: CardId) { self.named.seven.burns.push((p, card)) }
    pub(super) fn burns_after(&mut self, p: u8, card: CardId) -> bool { let l = &mut self.named.seven.burns; l.iter().position(|x| *x == (p, card)).map(|k| l.remove(k)).is_some() }

    // ---- coins
    /// p flips a coin: is it won? (`call`: somebody wins or loses it.) Each Krark's Thumb makes it two, and one of them is ignored.
    pub(super) fn toss(&mut self, p: u8, about: Option<CardId>, call: bool) -> bool {
        let n = 1usize << self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.thumb).count().min(4);
        let won = (0..n).filter(|_| self.rng.below(2) == 0).count();
        if n > 1 { say!(self, "    {n} coins, {won} of them {}", if call { "won" } else { "heads" }) }
        let out = won > 0 && (won == n || self.choose_may(p, if call { "Keep a coin that is won?" } else { "Keep heads?" }, about, |_| true));
        if out && call { let v = self.plain_view(self.deck(p).commander, p); self.emit(Ev::Won, v, p) }
        out
    }

    // ---- rules of permanents
    fn rules7<'a, T>(&'a self, f: impl Fn(&'static Rules) -> Option<T> + 'a) -> impl Iterator<Item = (usize, T)> + 'a {
        self.bf.iter().enumerate().filter(|(_, m)| !m.blank).filter_map(move |(i, m)| f(&self.def(m.card).r).map(|x| (i, x)))
    }
    /// Creatures that a permanent goads as long as it is there (Baeloth): part of `urged`.
    pub(super) fn urge_all(&mut self) {
        let of: Vec<(usize, &'static Filter)> = self.rules7(|r| r.goads_all.as_ref()).chain(self.bf.iter().enumerate().filter(|(_, m)| !m.blank).filter_map(|(i, m)| m.also.and_then(|k| self.def(k).r.goads_all.as_ref()).map(|f| (i, f)))).collect();
        if of.is_empty() { return }
        for (k, f) in of {
            let (p, id) = (self.bf[k].ctrl, self.bf[k].id);
            let c = Ctx { it: self.view(k), ..self.ctx(p, self.view(k)) };
            let hit: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].types & CREATURE != 0 && self.fits_for(f, i, p, id, &c)).collect();
            for i in hit { self.bf[i].urged |= 1 << p }
        }
    }
    /// ... `f` with numbers and names that are about the permanent itself.
    fn fits_for(&self, f: &Filter, i: usize, p: u8, id: u32, c: &Ctx) -> bool {
        f.0.iter().any(|x| x.more.as_ref().is_some_and(|k| k.namesake)) && i != self.idx(id).unwrap_or(usize::MAX) && self.def(self.bf[i].card).called() == self.def(c.src.card).called()
            || !f.0.iter().any(|x| x.more.as_ref().is_some_and(|k| k.namesake)) && self.fits_at(f, i, p, id)
    }
    /// Somebody lets this spell on the stack have split second.
    pub(super) fn splits(&self, s: &OnStack) -> bool {
        self.bf.iter().any(|m| m.ctrl == s.ctrl && !m.blank && { let r = &self.def(m.card).r; r.splits.as_ref().is_some_and(|f| self.fits(f, &self.spell_view(s.card, s.ctrl, s.x, false), s.ctrl, 0) && (!r.splits_rock || self.named.seven.rocked.contains(&(s.card, s.ctrl)))) })
    }
    pub(super) fn flash_for_all(&self, p: u8, card: CardId) -> bool { self.rules7(|r| r.flash_all.as_ref()).any(|(_, f)| self.fits(f, &self.card_view(card, p), p, 0)) }
    /// The life that p would gain is lost instead.
    pub(super) fn soured(&self, p: u8) -> bool { self.bf.iter().any(|m| m.ctrl != p && !m.blank && self.def(m.card).r.sours) }
    pub(super) fn gains_more(&self, p: u8, n: i32) -> i32 {
        self.rules7(|r| r.gain_times_if.as_ref()).filter(|(i, x)| self.bf[*i].ctrl == p && self.cond(&x.1, &self.ctx(p, self.view(*i)))).fold(n, |a, (_, x)| a.saturating_mul(x.0).min(1_000_000))
    }
    /// Damage doesn't cost p life.
    pub(super) fn is_stoic(&self, p: u8) -> bool { self.rules7(|r| r.stoic.as_ref()).any(|(i, k)| self.bf[i].ctrl == p && self.cond(k, &self.ctx(p, self.view(i)))) }
    pub(super) fn all_wither(&self) -> bool { self.rules7(|r| r.withers.then_some(())).next().is_some() }
    /// A spell with X that now can't be countered, and whose damage can't be prevented (Banefire).
    pub(super) fn bane_sure(&mut self, p: u8, card: CardId, x: i32) -> bool {
        let on = self.def(card).r.banes.as_ref().is_some_and(|k| self.cond(k, &Ctx { x, ..self.ctx(p, self.card_view(card, p)) }));
        self.named.seven.baned = on.then_some(card);
        on
    }
    pub(super) fn walkers_hushed(&self) -> bool { self.rules7(|r| r.hush_walkers.then_some(())).next().is_some() }
    /// The permanent at i can't be sacrificed for now.
    pub(super) fn clings(&self, i: usize) -> bool {
        let p = self.bf[i].ctrl;
        self.rules7(|r| r.clings.as_ref()).any(|(k, (f, c))| self.bf[k].ctrl == p && self.fits_at(f, i, p, self.bf[k].id) && self.cond(c, &self.ctx(p, self.view(k))))
    }
    /// An equip ability that something else gives this player's Equipment.
    pub(super) fn equip_down(&self, p: u8, k: Cost) -> Cost { self.rules7(|r| r.equip_for).filter(|(i, _)| self.bf[*i].ctrl == p).map(|x| x.1).chain([k]).min_by_key(|k| (k.mv(), k.c)).unwrap() }
    pub(super) fn crew_down(&self, p: u8) -> Option<i32> { self.rules7(|r| r.crew_for).filter(|(i, _)| self.bf[*i].ctrl == p).map(|x| x.1).min() }
    /// The permanents that stay tapped in p's untap step because only so many may untap (Static Orb): `held` do anyway.
    pub(super) fn few_wake(&mut self, p: u8, held: &[u32]) -> Vec<u32> {
        let Some(n) = self.rules7(|r| (r.untaps > 0).then_some(r.untaps)).filter(|(i, _)| !self.bf[*i].tapped).map(|x| x.1).min() else { return vec![] };
        let of: Vec<u32> = self.bf.iter().filter(|m| m.ctrl == p && m.tapped && m.stun == 0 && m.kw & CANT_UNTAP == 0 && !m.exerted && !held.contains(&m.id)).map(|m| m.id).collect();
        if of.len() <= n as usize { return vec![] }
        // (first a land or two while there are few, then what is worth most)
        let best = |g: &Game| {
            let mut v: Vec<(f32, u32)> = of.iter().map(|&id| { let i = g.idx(id).unwrap(); let d = g.def(g.bf[i].card); (d.r.mana.iter().map(|a| 3.0 + a.n as f32).fold(0.0, f32::max) + if g.bf[i].types & CREATURE != 0 { 0.8 * g.bf[i].p as f32 } else { 0.0 } + 0.2 * d.engine, id) }).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
            v.into_iter().take(n as usize).map(|x| x.1).collect::<Vec<_>>()
        };
        let up = self.choose_perms(p, "Untap which #?", None, |_| of.clone(), 0, n as usize, best);
        of.into_iter().filter(|x| !up.contains(x)).collect()
    }
    /// What a copy enters with because of its own card: +1/+1 counters, a shield counter if the same player controls what it copies.
    pub(super) fn copy_extra(&self, m: &mut Perm, j: usize, b: &'static Besides, x: i32, p: u8, card: CardId) -> i32 {
        if b.shielded && self.bf[j].ctrl == p { m.shields += 1 }
        let is = m.types & CREATURE != 0 || !b.grow.is_none();
        b.grow.as_ref().filter(|_| is).map_or(0, |n| self.num(n, &Ctx { x, ..self.ctx(p, self.card_view(card, p)) }))
    }

    /// Legendary by an Aura.
    pub(super) fn refresh_named7(&mut self) {
        for m in &mut self.bf { m.noble = false }
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            if m.attached == 0 || m.blank || !self.def(m.card).r.equip.as_ref().is_some_and(|e| e.noble) { continue }
            if let Some(j) = self.idx(m.attached) { self.bf[j].noble = true }
        }
    }
    /// A creature of p's that shares a type with this card has dealt combat damage to a player this turn.
    pub fn prowls(&self, p: u8, card: CardId) -> bool {
        let (d, types) = (self.def(card), self.db.other_types);
        self.named.seven.prowlers.iter().any(|v| v.ctrl == p && (v.kw & CHANGELING != 0 && !d.kinds.is_empty() || d.kw & CHANGELING != 0 || v.subs & d.subs & !types != 0 || self.def(v.card).kinds.iter().any(|t| d.kinds.contains(t))))
    }
    /// Whom what enters attacking attacks: the player that the event is about, or somebody else if that is its own player.
    pub(super) fn whom_to_join(&mut self, p: u8, that: u8) -> u8 {
        if that != p { return that }
        let o = self.opps(p);
        let hint = |g: &Game| g.bf.iter().find_map(|m| m.attacking.filter(|_| m.ctrl == p)).or_else(|| o.iter().copied().min_by_key(|&q| g.pl[q as usize].life));
        self.choose_player(p, "It enters attacking whom?", None, &o, hint).unwrap_or(that)
    }
    /// Pramikon: q isn't the nearest opponent of p's in the direction that was chosen.
    pub(super) fn wrong_way(&self, p: u8, q: u8) -> bool {
        self.bf.iter().filter(|m| !m.blank && self.def(m.card).r.one_way).any(|m| {
            let n = self.pl.len() as u8;
            // (the next in turn order sits to the left)
            (1..n).map(|k| if m.x == 2 { (p + n - k) % n } else { (p + k) % n }).find(|&o| self.pl[o as usize].alive) != Some(q)
        })
    }
    /// Creature cards in all graveyards, each once.
    pub(super) fn oozed(&self) -> Vec<CardId> {
        let mut of: Vec<CardId> = self.pl.iter().flat_map(|q| q.gy.iter().copied()).filter(|&k| self.def(k).types & CREATURE != 0 && !self.def(k).r.ooze).collect();
        of.sort();
        of.dedup();
        of
    }
    /// Somebody can pay so much life.
    pub(super) fn can_bleed(&self, p: u8, n: i32) -> bool { self.pl[p as usize].life >= n && !self.life_stays(p) && (self.is_human(p) || self.pl[p as usize].life > n + 6) }
    /// A planeswalker spell with several Phyrexian symbols that mana alone can't pay: as few of them as possible are paid with life. (How many; the cost is then the rest.)
    pub(super) fn bleed_few(&self, p: u8, cost: &mut Cost, v: &View) -> i32 {
        for k in 1..=cost.h.1 as i32 {
            let left = cost.h.1 - k as u8;
            let rest = Cost { h: (if left == 0 { 0 } else { cost.h.0 & !64 }, left), ..*cost };
            if self.pl[p as usize].life > 2 * k && self.can_pay(p, &rest, Some(v), 0) { *cost = rest; return k }
        }
        0
    }
    /// Permanents that have lost +1/+1 counters since the last look.
    pub(super) fn heads_lost(&mut self) {
        for q in std::mem::take(&mut self.named.seven.blessed) {
            if self.pl[q as usize].gy.is_empty() { continue }
            say!(self, "    the graveyard of {} is shuffled into the library", self.name(q));
            if self.any.exhumes { self.watch_piles() }
            let all = std::mem::take(&mut self.pl[q as usize].gy);
            self.pl[q as usize].library.extend(all);
            self.shuffle_library(q);
        }
        let now: Vec<(u32, i32)> = self.bf.iter().filter(|m| !m.blank && self.def(m.card).r.heads).map(|m| (m.id, m.counters.max(0))).collect();
        if now.is_empty() && self.named.seven.heads.is_empty() { return }
        let was = std::mem::replace(&mut self.named.seven.heads, now.clone());
        for (id, n) in now {
            let Some(k) = was.iter().find(|x| x.0 == id).map(|x| x.1 - n).filter(|&k| k > 0) else { continue };
            let v = self.view(self.idx(id).unwrap());
            self.emit_n(Ev::Shed, v, v.ctrl, k);
        }
    }
    /// The conditions under which cards may be played from exile, as a mark for `Playable::by`.
    pub(super) fn lease(&mut self, src: View, tied: bool, k: &'static Cond) -> u32 {
        let l = &mut self.named.seven.leases;
        let at = l.iter().position(|x| x.0.id == src.id && x.0.ctrl == src.ctrl && std::ptr::eq(x.2, k) && src.id != 0).unwrap_or_else(|| { l.push((src, tied, k)); l.len() - 1 });
        LEASED + at.min(255) as u32
    }
    pub(super) fn may_lease(&self, p: u8, by: u32) -> bool {
        let Some((src, tied, k)) = self.named.seven.leases.get((by - LEASED) as usize) else { return true };
        let v = match self.idx(src.id) { Some(i) if self.bf[i].ctrl == p && !self.bf[i].blank => self.view(i), _ if *tied => return false, _ => *src };
        self.cond(k, &self.ctx(p, v))
    }
    /// A time counter has been removed from each of these suspended cards of p's.
    pub(super) fn tick_more(&mut self, p: u8, of: Vec<CardId>) {
        for card in of { let mut c = self.ctx(p, self.card_view(card, p)); let fx = &self.def(card).r.ticking; self.run(fx, &mut c); if self.over { return } }
    }

    pub(super) fn left_fight(&self, id: u32) -> bool { self.named.seven.left.contains(&(id, self.arms.combats)) }

    // ---- effects
    pub(super) fn apply_named7(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let (me, about) = (c.ctrl, Some(c.src.card));
        match fx {
            Fx::Unfight { f, untap } => {
                let fights = |g: &Game, i: usize| g.bf[i].attacking.is_some() || g.bf[i].blocking && !g.left_fight(g.bf[i].id);
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.fits_at(f, i, me, c.src.id) && g.targetable(i, me) && fights(g, i)).collect::<Vec<_>>();
                let w = self.weights(me);
                let v = |g: &Game, i: usize| { let m = &g.bf[i]; if g.side(i) == me { if m.blocked { 0.1 * g.perm_value(i) } else { -1.0 } } else { m.p as f32 * match m.attacking { Some(q) if q == me => 3.0, Some(q) => -0.2 * w[q as usize], None => 0.5 } } };
                let Some(i) = self.choose_perm(me, "Remove which creature from combat?", about, false, of, |g| of(g).into_iter().max_by(|&a, &b| v(g, a).total_cmp(&v(g, b)))) else { self.pl[me as usize].no_target = true; return };
                let Some(i) = self.targeted(i, me) else { return };
                say!(self, "    {} leaves combat", self.def(self.bf[i].card).name);
                (self.bf[i].attacking, self.bf[i].blocked) = (None, false);
                let id = self.bf[i].id;
                self.bf[i].blocking = false;
                self.named.seven.left.push((id, self.arms.combats));
                if *untap { self.bf[i].wake() }
            }
            Fx::Flips { n, until, stop, call, heads, win, lose, fx } => {
                let n = self.num(n, c);
                let n = if *call { let of: Vec<i32> = (1..=n).collect(); let l = self.pl[me as usize].life; let k = self.choose_number(me, "How many coins?", about, &of, |_| if l > 12 { of.len() - 1 } else { (l / 5).clamp(0, of.len() as i32 - 1) as usize }); of.get(k).copied().unwrap_or(1) } else { n };
                let (mut won, mut lost) = (0, false);
                while !self.over && self.pl[me as usize].alive && (*until || won + 1 <= n) {
                    if *until && *stop && won > 0 && !self.choose_may(me, &format!("{won} won: flip another coin?"), about, |_| won < 2) { break }
                    if won >= 40 { break }
                    let w = self.toss(me, about, !*heads);
                    say!(self, "    {}", match (*heads, w) { (false, true) => "wins the flip", (false, false) => "loses the flip", (true, true) => "heads", _ => "tails" });
                    lost |= !w;
                    if *until { if w { won += 1; self.run(win, c) } else { self.run(lose, c); break } } else { return self.flip_all(n, w, *heads, win, lose, fx, c) }
                }
                if *stop && lost { return }
                let was = std::mem::replace(&mut c.x, won);
                self.run(fx, c);
                c.x = was;
            }
            Fx::FaceUp { f, beast, aim } => {
                let real = |g: &Game, i: usize| g.bf[i].orig;
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].turned && g.fits_at(f, i, me, c.src.id) && real(g, i).is_some() && (!*aim || g.targetable(i, me))).collect::<Vec<_>>();
                let ok = |g: &Game, i: usize| real(g, i).is_some_and(|k| { let d = g.def(k); d.types & if *beast { CREATURE } else { PERMANENT } != 0 });
                let v = |g: &Game, i: usize| real(g, i).map_or(0.0, |k| { let d = g.def(k); d.engine + if d.types & CREATURE != 0 { d.p as f32 + 0.4 * d.t as f32 - 2.8 } else { -1.0 } });
                let mine = |g: &Game| of(g).into_iter().filter(|&i| g.bf[i].ctrl == me && ok(g, i) && v(g, i) > 0.0).max_by(|&a, &b| v(g, a).total_cmp(&v(g, b)));
                let Some(i) = self.choose_perm(me, "Turn which permanent face up?", about, !*aim, of, mine) else { return };
                let Some(i) = (if *aim { self.targeted(i, me) } else { Some(i) }) else { return };
                let id = self.bf[i].id;
                let Some(k) = self.bf[i].orig else { return };
                if *aim { say!(self, "    {} is revealed", self.def(k).name); if !ok(self, i) || self.bf[i].ctrl != me && !self.is_human(me) || !self.choose_may(me, "Turn it face up?", about, |_| true) { return } }
                // (an instant or sorcery card stays face down)
                if !ok(self, i) { say!(self, "    {} is revealed and stays face down", self.def(k).name); return }
                let up = Ctx { ctrl: me, src: self.view(i), ..self.ctx(me, self.view(i)) };
                (self.bf[i].card, self.bf[i].orig, self.bf[i].turned) = (k, None, false);
                say!(self, "    {} is turned face up", self.def(k).name);
                self.refresh();
                if let Some(i) = self.idx(id) {
                    self.tell_it(Ev::Unmasked, i, me, 0);
                    let mut up = Ctx { src: self.view(i), it: self.view(i), ..up };
                    self.run(&self.def(k).r.turned_up, &mut up);
                }
            }
            Fx::AirbendAny => {
                if let Some(s) = self.stack.last().copied().filter(|s| s.ctrl != me && self.def(c.src.card).r.snatch.is_some() && s.card != c.src.card) {
                    let v = self.spell_view(s.card, s.ctrl, s.x, false);
                    if self.def(c.src.card).r.snatch.as_ref().is_some_and(|f| self.fits(f, &v, me, 0)) {
                        self.named.seven.airs = true;
                        self.snatched = Some((c.src.id, false));
                        return;
                    }
                }
                static F: std::sync::OnceLock<Fx> = std::sync::OnceLock::new();
                let fx = F.get_or_init(|| Fx::AirbendOne { f: "creature other".to_string().try_into().unwrap() });
                self.apply(fx, c);
            }
            Fx::GoadEver { to } => for id in self.sel_perms(Some(0), to, c) { if let Some(i) = self.idx(id) { say!(self, "    {} is goaded for the rest of the game", self.def(self.bf[i].card).name); self.bf[i].prodded.push((me, None)) } },
            Fx::BeLike => {
                let Some(v) = self.moved.first().copied() else { return };
                self.becomes(c.src.id, v.card, false, None, true);
            }
            Fx::AllLike { of, fx, to } => {
                let mut all: Vec<u32> = (0..self.bf.len()).filter(|&i| self.fits_at(of, i, me, c.src.id) && self.targetable(i, me)).map(|i| self.bf[i].id).collect();
                if all.is_empty() { self.pl[me as usize].no_target = true; return }
                if !self.is_human(me) { all.sort_by(|&a, &b| { let v = |x: u32| self.creature_value(self.idx(x).unwrap()); v(b).total_cmp(&v(a)) }); all.truncate(4) }
                let base = Ctx { used: vec![], ..Game::again(c) };
                let is = |g: &mut Game, k: usize, c: &mut Ctx| {
                    let Some(j) = g.idx(all[k]).and_then(|i| g.targeted(i, me)) else { return };
                    c.it = g.view(j);
                    g.run(fx, c);
                    g.alike_all(all[k], to, c);
                };
                // (what it is good for is the attack that follows)
                let go = |g: &mut Game, k: usize| { is(g, k, &mut Game::again(&base)); if g.depth > 0 && g.active == me && g.phase == Phase::Main1 { g.attack_now() } };
                let k = if self.depth > 1 { 0 } else { self.ask_each(me, "Which creature do the others become copies of?", about, all.len(), |_, k| crate::human::Pick::Perm(all[k]), go) };
                is(self, k, c);
            }
            Fx::ChainBolt { n } => {
                let cost = Cost { c: [0, 0, 0, 2, 0], ..Cost::default() };
                let mut by = me;
                for _ in 0..12 {
                    let c = Ctx { x: 0, ..self.ctx(by, View { ctrl: by, ..c.src }) };
                    let to = match self.aim_damage(&Sel::AnyTarget, *n, true, &c) {
                        Some(Target::Player(q)) => { if q != by { self.crime(by) } self.dmg_player(q, *n, &c.src, false); q }
                        Some(Target::Perm(i)) => { let Some(i) = self.targeted(i, by) else { return }; let q = self.bf[i].ctrl; self.dmg_perm(i, *n, &c.src); q }
                        None => { if by == me { self.pl[me as usize].no_target = true } return }
                    };
                    self.refresh();
                    if self.over || !self.pl[to as usize].alive || self.pl[to as usize].life <= 0 || !self.can_pay(to, &cost, None, 0) { return }
                    // (the mana has nothing better to do in somebody else's turn)
                    let idle = self.active != to;
                    let title = self.titled(to, || format!("Pay {{R}}{{R}} for a copy of {}?", self.def(c.src.card).name));
                    if !self.choose_may(to, &title, about, |_| idle) { return }
                    self.pay(to, &cost, None, 0);
                    say!(self, "    {} copies {}", self.name(to), self.def(c.src.card).name);
                    by = to;
                }
            }
            Fx::Promise => for kind in [INSTANT, SORCERY] {
                let all: Vec<(CardId, bool)> = self.pl[me as usize].gy.iter().filter(|&&k| self.def(k).types & kind != 0 && self.def(k).mv <= c.x).map(|&k| (k, true)).collect();
                let card = self.cast_lying(me, all, After::Exile);
                if self.over { return }
                if let (Some(card), true) = (card, c.x >= 10) { for _ in 0..2 { self.copy_spell(me, card, 0); if self.over { return } } }
            },
            Fx::River { give } => {
                let Some(id) = self.idx(c.src.id).map(|i| self.bf[i].id) else { return };
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].id != id && g.targetable(i, me)).collect::<Vec<_>>();
                if *give {
                    // (onto who grows by them)
                    let best = |g: &Game| of(g).into_iter().filter(|&i| g.side(i) == me && g.bf[i].types & CREATURE != 0).max_by(|&a, &b| g.creature_value(a).total_cmp(&g.creature_value(b)));
                    let Some(i) = self.choose_perm(me, "Move counters onto which #?", about, false, of, best).and_then(|i| self.targeted(i, me)) else { self.pl[me as usize].no_target = true; return };
                    let to = self.bf[i].id;
                    let mut n = 0;
                    for (k, have) in self.kinds_on(&self.bf[self.idx(id).unwrap()]) {
                        let ways: Vec<i32> = (0..=have).collect();
                        let m = ways[self.choose_number(me, &format!("Move how many {} counters?", k.0), about, &ways, |_| ways.len() - 1)];
                        let Some(i) = self.idx(id) else { break };
                        let m = self.take_kind(i, k, m);
                        if let (Some(j), true) = (self.idx(to), m > 0) { self.put_kind(j, k, m, me); n += m }
                    }
                    self.refresh();
                    if n > 0 { self.draw(me, 1) }
                } else {
                    let new = |g: &Game, i: usize| { let own = &g.bf[g.idx(id).unwrap()]; g.kinds_on(&g.bf[i]).into_iter().filter(|x| g.kind_on(own, x.0) == 0).map(|x| x.0).collect::<Vec<_>>() };
                    let best = |g: &Game| of(g).into_iter().max_by_key(|&i| (new(g, i).len(), g.kinds_on(&g.bf[i]).iter().map(|x| x.1).sum::<i32>()));
                    let Some(i) = self.choose_perm(me, "Move counters from which #?", about, false, of, best).and_then(|i| self.targeted(i, me)) else { self.pl[me as usize].no_target = true; return };
                    let from = self.bf[i].id;
                    for k in new(self, i) {
                        let Some(i) = self.idx(from) else { break };
                        let n = self.take_kind(i, k, 1);
                        if let (Some(j), true) = (self.idx(id), n > 0) { self.put_kind(j, k, 1, me) }
                    }
                    self.refresh();
                }
            }
            Fx::Plunderers => for q in self.opps(me).into_iter().filter(|q| c.x >> q & 1 == 1) {
                let Some(card) = self.pop_top(q) else { continue };
                say!(self, "    {} loses {} from the top of the library (playable this turn)", self.name(q), self.def(card).name);
                self.pl[me as usize].exile.push(Playable { card, until: self.turn, burn: 0, free: false, owner: q, any: true, by: 0 });
            },
            Fx::Abduct => for q in self.opps(me) {
                if self.pl[q as usize].library.is_empty() { continue }
                let card = self.pl[q as usize].library.remove(0);
                say!(self, "    {} loses the bottom card of the library, face down", self.name(q));
                let t = self.def(card).types;
                if t & PERMANENT != 0 && t & LAND == 0 { self.pl[me as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: q, any: true, by: 0 }) } else { self.pl[q as usize].gone.push(card) }
            },
            Fx::SuspendCard { n } => {
                let ok = |g: &Game, k: CardId| g.def(k).types & LAND == 0;
                // (what there isn't the mana for within the next turns)
                let lands = self.bf.iter().filter(|m| m.ctrl == me && m.types & LAND != 0).count() as i32;
                let v = |g: &Game, k: CardId| { let d = g.def(k); d.mv as f32 + if d.mv > lands + 2 { 2.0 } else { -4.0 } - if d.r.needs.is_some() || d.r.guard || d.r.spell.iter().any(|f| matches!(f, Fx::Counter { .. })) { 5.0 } else { 0.0 } };
                let Some(k) = self.choose_hand(me, "Suspend which card?", about, false, ok, |g| { let h = &g.pl[me as usize].hand; (0..h.len()).filter(|&k| ok(g, h[k])).max_by(|&a, &b| v(g, h[a]).total_cmp(&v(g, h[b]))) }) else { return };
                let card = self.pl[me as usize].hand.remove(k);
                say!(self, "    {} is exiled with {n} time counters", self.def(card).name);
                self.pl[me as usize].suspended.push((card, *n));
            }
            Fx::Allons { n } => loop {
                let Some(card) = self.pop_top(me) else { return };
                say!(self, "    exiles {}", self.def(card).name);
                if self.def(card).types & LAND == 0 { self.pl[me as usize].suspended.push((card, *n)); return }
                self.pl[me as usize].gone.push(card);
            },
            Fx::TimeTravel { n } => for _ in 0..*n {
                let of = std::mem::take(&mut self.pl[me as usize].suspended);
                let (mut ready, mut ticked, mut keep) = (vec![], vec![], vec![]);
                for (card, k) in of {
                    let title = self.titled(me, || format!("{}: {k} time counters", self.def(card).name));
                    match self.ask_by(me, &title, Some(card), 3, |_, k| Pick::Text(["Remove one", "Add one", "Leave them"][k].into()), |_| 0) {
                        0 => { ticked.push(card); if k > 1 { keep.push((card, k - 1)) } else { ready.push(card) } }
                        1 => keep.push((card, k + 1)),
                        _ => keep.push((card, k)),
                    }
                }
                self.pl[me as usize].suspended = keep;
                let time = Counted("time");
                for id in self.bf.iter().filter(|m| m.ctrl == me).map(|m| m.id).collect::<Vec<_>>() {
                    let Some(i) = self.idx(id).filter(|&i| self.kind_on(&self.bf[i], time) > 0) else { continue };
                    let title = self.titled(me, || format!("{}: a time counter", self.def(self.bf[i].card).name));
                    match self.ask_by(me, &title, about, 3, |_, k| Pick::Text(["Add one", "Remove one", "Leave them"][k].into()), |_| 0) { 0 => self.put_kind(i, time, 1, me), 1 => { self.take_kind(i, time, 1); } _ => {} }
                }
                ticked.retain(|&k| !self.def(k).r.ticking.is_empty());
                self.tick_more(me, ticked);
                self.cast_ready(me, ready);
                if self.over { return }
            },
            Fx::GiantKind => {
                let Some(i) = self.idx(c.src.id) else { return };
                let of: Vec<Counted> = ["flying", "first_strike", "deathtouch", "hexproof", "lifelink", "menace", "reach", "trample", "vigilance", "+1/+1"].into_iter().map(Counted).filter(|&k| self.kind_on(&self.bf[i], k) == 0).collect();
                if of.is_empty() { return }
                let k = of[self.rng.below(of.len())];
                say!(self, "    {} gets a {} counter", self.def(self.bf[i].card).name, k.0.replace('_', " "));
                self.put_kind(i, k, 1, me);
            }
            Fx::Cannon => {
                let mut of = vec![];
                for q in self.opps(me) {
                    let all = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == q && g.bf[i].types & LAND == 0).collect::<Vec<_>>();
                    let title = self.titled(me, || format!("Which nonland permanent of {}?", self.name(q)));
                    if let Some(i) = self.choose_perm(me, &title, about, false, all, |g| all(g).into_iter().max_by(|&a, &b| { let v = |i: usize| if g.side(i) == me { -1.0 } else if g.bf[i].kw & INDESTRUCTIBLE != 0 { 0.0 } else { g.perm_value(i) }; v(a).total_cmp(&v(b)) })) { of.push(self.bf[i].id) }
                }
                if of.is_empty() { return }
                let id = of[self.rng.below(of.len())];
                if let Some(i) = self.idx(id) { say!(self, "    {} is hit", self.def(self.bf[i].card).name); self.go_together(&[id], How::Destroy, false) }
            }
            Fx::Quandary => {
                let mut of: Vec<u32> = vec![];
                for q in self.opps(me) {
                    let all = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == q && g.bf[i].types & (ARTIFACT | ENCHANTMENT) != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                    let title = self.titled(me, || format!("Which artifact or enchantment of {}?", self.name(q)));
                    let Some(i) = self.choose_perm(me, &title, about, true, all, |g| all(g).into_iter().max_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)))) else { continue };
                    if let Some(i) = self.targeted(i, me) { of.push(self.bf[i].id) }
                }
                for &id in &of {
                    let Some(i) = self.idx(id) else { continue };
                    let (q, card) = (self.bf[i].ctrl, self.bf[i].card);
                    // (a land for the caster is worth about as much as a land)
                    let little = self.perm_value(i) < 1.5;
                    let title = self.titled(q, || format!("Exile {}? (Else {} gets a land.)", self.def(card).name, self.name(me)));
                    if self.choose_may(q, &title, Some(card), |_| little) { if let Some(i) = self.idx(id) { self.leave(i, How::Exile) } }
                }
                let n = of.iter().filter(|&&id| self.idx(id).is_some()).count() as i32;
                if n > 0 { static LANDS: std::sync::OnceLock<Vec<Fx>> = std::sync::OnceLock::new(); let fx = LANDS.get_or_init(|| serde_json::from_str(r#"[{"do": "search", "f": "land", "n": "x", "to": "battlefield", "tapped": true}]"#).unwrap()); let was = std::mem::replace(&mut c.x, n); self.run(fx, c); c.x = was }
            }
            Fx::Larceny => {
                let Some(src) = self.idx(c.src.id).map(|i| self.bf[i].id) else { return };
                let mut of: Vec<u32> = vec![];
                for q in self.round_from(me) {
                    let all = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == q && g.bf[i].id != src && g.bf[i].types & (ARTIFACT | CREATURE) != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                    let title = self.titled(me, || format!("Which artifact or creature of {} becomes a Treasure?", self.name(q)));
                    let best = |g: &Game| all(g).into_iter().filter(|&i| g.side(i) != me && g.perm_value(i) > 1.5).max_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)));
                    let Some(i) = self.choose_perm(me, &title, about, true, all, best) else { continue };
                    if let Some(i) = self.targeted(i, me) { of.push(self.bf[i].id) }
                }
                if self.idx(src).is_none() { return }
                for id in of {
                    let Some(i) = self.idx(id) else { continue };
                    say!(self, "    {} is a Treasure now", self.def(self.bf[i].card).name);
                    self.bf[i].shapes.push(blocks::Shape { gild: true, lasting: true, tie: Some(src), ..Default::default() });
                    (self.bf[i].attacking, self.bf[i].blocking) = (None, false);
                }
                self.refresh();
            }
            Fx::Amalgam => {
                let mut of: Vec<u32> = vec![];
                for q in self.opps(me) {
                    let all = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == q && g.bf[i].types & CREATURE != 0).collect::<Vec<_>>();
                    let title = self.titled(me, || format!("Which creature of {}?", self.name(q)));
                    if let Some(i) = self.choose_perm(me, &title, about, false, all, |g| all(g).into_iter().max_by(|&a, &b| { let v = |i: usize| g.bf[i].p.max(0) as f32 * 1.1 + g.bf[i].t as f32 * 0.4 + g.def(g.bf[i].card).engine; v(a).total_cmp(&v(b)) })) { of.push(self.bf[i].id) }
                }
                if of.is_empty() { return }
                let (p, t) = of.iter().filter_map(|&id| self.idx(id)).fold((0, 0), |a, i| (a.0 + self.bf[i].p, a.1 + self.bf[i].t));
                let v = |g: &Game, id: u32| g.idx(id).map_or(0.0, |i| { let d = g.def(g.bf[i].card); d.engine + 0.8 * (g.bf[i].kw & (FLYING | TRAMPLE | HASTE | UNBLOCKABLE)).count_ones() as f32 });
                let k = self.choose_perms(me, "Which of them is copied?", about, |_| of.clone(), 1, 1, |g| of.iter().copied().max_by(|&a, &b| v(g, a).total_cmp(&v(g, b))).into_iter().collect());
                let Some(i) = k.first().and_then(|&x| self.idx(x)) else { return };
                let m = &self.bf[i];
                let (card, common) = (m.card, m.common);
                let mut shapes: Vec<blocks::Shape> = m.shapes.iter().filter(|s| s.copied).cloned().collect();
                shapes.push(blocks::Shape { types: CREATURE, subs: self.db.sub_bit("Eldrazi"), sole: true, only: true, pt: Some([p, t]), colors: Some(0), lasting: true, copied: true, ..Default::default() });
                (self.garb, self.token_copy) = (Some(Box::new(events::Garb { shapes, common, ..Default::default() })), Some(None));
                self.enter(card, me, me, 0, false, false, None);
            }
            Fx::Negotiate => {
                let piles: Vec<Vec<CardId>> = (0..2).map(|_| (0..3).filter_map(|_| self.pop_top(me)).collect()).collect();
                if piles[0].is_empty() { return }
                let words = |g: &Game, p: &Vec<CardId>| if p.is_empty() { "nothing".to_string() } else { p.iter().map(|&k| g.def(k).name.as_str()).collect::<Vec<_>>().join(", ") };
                let worth = |g: &Game, p: &Vec<CardId>| p.iter().map(|&k| g.want(me, k)).sum::<f32>();
                // (the good one is shown: whoever sees it gives the other)
                let up = self.ask_by(me, "Which pile is turned face up?", about, 2, |g, k| Pick::Text(words(g, &piles[k])), |g| (worth(g, &piles[0]) >= worth(g, &piles[1])) as usize);
                say!(self, "    face up: {}", words(self, &piles[up]));
                let o = self.opps(me);
                let Some(by) = self.choose_player(me, "Which opponent chooses a pile?", about, &o, |g| g.players(&Sel::WeakOpp, &g.ctx(me, g.card_view(c.src.card, me))).first().copied()).or(o.first().copied()) else { return };
                // (what an average pile is worth, for who sees only one of them)
                let shown = worth(self, &piles[up]);
                let mean = 3.0 * 1.6;
                let title = self.titled(by, || format!("Which pile goes to the hand of {}?", self.name(me)));
                let k = self.ask_by(by, &title, about, 2, |g, k| Pick::Text(if k == 0 { words(g, &piles[up]) } else { "the pile that lies face down".into() }), |_| (shown > mean) as usize);
                let to = if k == 0 { up } else { 1 - up };
                say!(self, "    {} gives {}", self.name(by), if k == 0 { "the pile that is face up" } else { "the pile that is face down" });
                self.pl[me as usize].hand.extend(&piles[to]);
                for &x in &piles[1 - to] { self.to_gy(me, x) }
            }
            Fx::Artisan => {
                let src = c.src.id;
                let Some(card) = (if let Some(i) = self.idx(c.it.id) { Some(self.bf[i].card) } else if c.it.card != NO_CARD { Some(c.it.card) } else { None }) else { return };
                let (common, mut shapes) = self.idx(c.it.id).map_or((false, vec![]), |i| (self.bf[i].common, self.bf[i].shapes.iter().filter(|s| s.copied).cloned().collect::<Vec<_>>()));
                shapes.push(blocks::Shape { types: ARTIFACT, lasting: true, copied: true, ..Default::default() });
                let from = self.next_id;
                (self.garb, self.token_copy) = (Some(Box::new(events::Garb { shapes, common, ..Default::default() })), Some(None));
                self.enter(card, me, me, 0, false, false, None);
                let new: Vec<u32> = self.bf.iter().filter(|m| m.id >= from && m.ctrl == me && self.hot(m.real()).token | m.copy).map(|m| m.id).collect();
                let old: Vec<u32> = self.named.seven.made.iter().filter(|x| x.0 == src).map(|x| x.1).collect();
                self.named.seven.made.retain(|x| x.0 != src);
                self.named.seven.made.extend(new.into_iter().map(|x| (src, x)));
                self.go_together(&old, How::Exile, false);
            }
            Fx::ReplicateOwn => {
                let cost = self.def(c.it.card).cost;
                self.replicate_ask(&cost, c);
            }
            Fx::OmnathTop => {
                let Some(card) = self.pop_top(me) else { return };
                let d = self.def(card);
                let n = d.cost.c.iter().map(|&x| x as i32).sum::<i32>() + d.cost.h.1 as i32;
                if n >= 3 && d.colors & 31 != 0 && self.choose_may(me, &format!("Reveal {} for three mana of its colours?", d.name), Some(card), |_| true) {
                    say!(self, "    reveals {}", d.name);
                    let of: Vec<usize> = (0..5).filter(|k| d.colors >> k & 1 == 1).collect();
                    for _ in 0..3 {
                        let words: Vec<i32> = (0..of.len() as i32).collect();
                        let k = if of.len() < 2 { 0 } else { self.ask_by(me, "Add which mana?", about, words.len(), |_, k| Pick::Text(format!("{{{}}}", ["W", "U", "B", "R", "G"][of[k]])), |g| (0..of.len()).max_by_key(|&k| (g.pl[me as usize].hand.iter().map(|&x| g.def(x).cost.c[of[k]] as i32).sum::<i32>() - 2 * g.pl[me as usize].pool[of[k]], of.len() - k)).unwrap()) };
                        self.pl[me as usize].pool[of[k]] += 1;
                    }
                }
                self.pl[me as usize].hand.push(card);
            }
            Fx::Cloak { who } => for q in self.players(who, c) {
                let Some(card) = self.pop_top(q) else { continue };
                say!(self, "    {} cloaks a card", self.name(q));
                self.face_down = Some(card);
                self.place = Some(Place::Library);
                self.enter(self.db.index["Cloaked 2/2"], q, q, 0, false, false, None);
            },
            Fx::Calamity { n, mv } => {
                let mut left = *mv;
                for _ in 0..*n {
                    let ok = |k: CardId| self.def(k).types & (INSTANT | SORCERY) != 0 && self.def(k).mv <= left;
                    let l = &self.pl[me as usize];
                    let all: Vec<(CardId, bool)> = l.gy.iter().filter(|&&k| ok(k)).map(|&k| (k, true)).chain(l.hand.iter().filter(|&&k| ok(k)).map(|&k| (k, false))).collect();
                    let Some(card) = self.cast_lying(me, all, After::Exile) else { return };
                    left -= self.def(card).mv;
                    if self.over { return }
                }
            }
            Fx::Birthing { n } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                // (the card and what is sacrificed for it are chosen before anything happens)
                let of = |g: &Game, mv: i32| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & CREATURE != 0 && g.sacrificable(i) && g.view(i).mv + 1 >= mv).collect::<Vec<_>>();
                let least = |g: &Game, mv: i32| of(g, mv).into_iter().min_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)));
                let ok = |g: &Game, k: CardId| g.def(k).types & CREATURE != 0 && !of(g, g.def(k).mv).is_empty();
                let gain = |g: &Game, k: CardId| { let d = g.def(k); d.engine + d.p as f32 + 0.4 * d.t as f32 + 0.1 * d.mv as f32 - least(g, d.mv).map_or(0.0, |i| g.perm_value(i)) };
                let best = |g: &Game| (0..seen.len()).filter(|&k| ok(g, seen[k]) && gain(g, seen[k]) > 0.5).max_by(|&a, &b| gain(g, seen[a]).total_cmp(&gain(g, seen[b])));
                match self.choose_seen(me, "Put which of these cards onto the battlefield? (You sacrifice a creature for it.)", about, true, &seen, ok, best) {
                    Some(k) => {
                        let card = seen.remove(k);
                        let mv = self.def(card).mv;
                        if let Some(i) = self.choose_perm(me, "Sacrifice which #?", about, false, |g| of(g, mv), |g| least(g, mv)) {
                            say!(self, "    sacrifices {} and finds {}", self.def(self.bf[i].card).name, self.def(card).name);
                            self.leave(i, How::Sacrifice);
                            self.place = Some(Place::Library);
                            self.enter(card, me, me, 0, false, false, None);
                        } else { seen.push(card) }
                    }
                    None => if self.is_human(me) { if let Some(i) = self.choose_perm(me, "Sacrifice a # all the same?", about, true, |g| of(g, 0), |_| None) { self.leave(i, How::Sacrifice) } }
                }
                self.to_bottom(me, seen);
            }
            Fx::SameTough => {
                let of: Vec<(u32, i32, f32)> = (0..self.bf.len()).filter(|&i| self.bf[i].types & CREATURE != 0 && self.targetable(i, me)).map(|i| (self.bf[i].id, self.bf[i].t, if self.unwanted(i, me) { self.creature_value(i) } else { -self.creature_value(i) - 1.0 })).collect();
                let worth = |t: i32| of.iter().filter(|x| x.1 == t && x.2 > 0.0).map(|x| x.2).sum::<f32>();
                let mut ts: Vec<i32> = of.iter().map(|x| x.1).collect();
                ts.sort();
                ts.dedup();
                if ts.is_empty() { self.pl[me as usize].no_target = true; return }
                let k = self.choose_number(me, "Destroy creatures with which toughness?", about, &ts, |_| (0..ts.len()).max_by(|&a, &b| worth(ts[a]).total_cmp(&worth(ts[b]))).unwrap());
                let t = ts[k.min(ts.len() - 1)];
                let all: Vec<u32> = of.iter().filter(|x| x.1 == t).map(|x| x.0).collect();
                let n = all.len();
                let ids = self.choose_perms(me, "Destroy which #?", about, |_| all, 0, n, |_| of.iter().filter(|x| x.1 == t && x.2 > 0.0).map(|x| x.0).collect());
                let ids: Vec<u32> = ids.into_iter().filter(|&id| self.idx(id).and_then(|i| self.targeted(i, me)).is_some()).collect();
                for &id in &ids { if let Some(i) = self.idx(id) { say!(self, "    destroys {}", self.def(self.bf[i].card).name) } }
                self.leave_together(&ids, How::Destroy);
            }
            _ => {}
        }
    }
    /// p may cast one of these cards for nothing, each from its graveyard (true) or hand: all stay where they are until one is chosen.
    fn cast_lying(&mut self, p: u8, mut all: Vec<(CardId, bool)>, after: After) -> Option<CardId> {
        all.retain(|x| self.castable_free(p, x.0));
        if all.is_empty() || self.over || !self.pl[p as usize].alive { return None }
        all.sort_by_key(|x| -self.def(x.0).mv);
        all.dedup();
        if !self.is_human(p) { all.truncate(6) }
        let go = |g: &mut Game, k: usize| {
            let Some(&(card, gy)) = all.get(k) else { return };
            let l = &mut g.pl[p as usize];
            let z = if gy { &mut l.gy } else { &mut l.hand };
            let Some(j) = z.iter().rposition(|&x| x == card) else { return };
            z.remove(j);
            g.cast_free(p, card, p, after, false, false)
        };
        let k = if self.depth >= 2 { 0 } else { self.ask_each(p, "Cast which card without paying its mana cost?", None, all.len() + 1, |_, k| all.get(k).map_or(Pick::Text("None".into()), |x| Pick::Card(x.0)), go) };
        go(self, k);
        all.get(k).map(|x| x.0)
    }
    /// These permanents become copies of the one with that id until end of turn, not legendary.
    fn alike_all(&mut self, id: u32, to: &Sel, c: &Ctx) {
        let Some(j) = self.idx(id) else { return };
        let (card, imprint) = (self.bf[j].card, self.bf[j].imprint);
        let besides: Vec<blocks::Shape> = self.bf[j].shapes.iter().filter(|s| s.copied).cloned().collect();
        for t in self.sel_perms(None, to, c) {
            if t == id || self.idx(t).is_none() { continue }
            self.becomes(t, card, true, imprint, true);
            if let Some(i) = self.idx(t) { self.bf[i].shapes.extend(besides.iter().map(|s| blocks::Shape { lasting: false, copied: false, ..s.clone() })) }
        }
        self.refresh();
    }
    /// n coins at once, the first of them is known: `win` and `lose` for each, then `fx` with the number that were won.
    #[allow(clippy::too_many_arguments)]
    fn flip_all(&mut self, n: i32, first: bool, heads: bool, win: &'static [Fx], lose: &'static [Fx], fx: &'static [Fx], c: &mut Ctx) {
        let mut won = first as i32;
        for _ in 1..n.min(100) {
            let w = self.toss(c.ctrl, Some(c.src.card), !heads);
            won += w as i32;
        }
        if n > 1 { say!(self, "    {won} of {n}") }
        for _ in 0..won { if self.over { return } self.run(win, c) }
        for _ in won..n { if self.over { return } self.run(lose, c) }
        let was = std::mem::replace(&mut c.x, won);
        self.run(fx, c);
        c.x = was;
    }
    // ---- for the tests
    pub fn touch_now(&mut self, i: usize, by: u8) { self.targeted(i, by); }
}
#[cfg(test)]
impl Game {
    pub fn brawl_now(&mut self, a: u32, b: u32) { self.fight(a, b, 0, 0); self.settle() }
    pub fn travel_now(&mut self) { self.tick_suspended(); self.settle() }
    pub fn pool_kept(&self, p: usize, was: [i32; 6]) -> [i32; 6] { self.pool_after(p, was, [0; 6]) }
    pub fn toss_now(&mut self, p: u8) -> bool { let w = self.toss(p, None, true); self.settle(); w }
    pub fn splits_now(&self, card: CardId, p: u8) -> bool { self.splits(&OnStack { card, ctrl: p, x: 0, mv: 0, target: None, warned: false }) }
    pub fn flash_now(&self, p: u8, n: &str) -> bool { self.flashes_by(p, self.db.index[n]) }
    pub fn sure_now(&mut self, p: u8, card: CardId, x: i32) -> bool { self.bane_sure(p, card, x) }
}
