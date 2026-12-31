//! Counters of every kind, costs in parts, mana. Step 4 of the plan in CLAUDE.md ("Covering more cards"). A child module of game.rs. Its variants of `Fx`, `Num`, `Cond`
//! and `Ev`, its fields and its arms stand at the lines marked `// --- tally` in db.rs and game.rs, one arm for all of its effects (`=> self.apply_tally(fx, c)`); what
//! has to be looked for goes by `Any::tally`. Tests: src/tests/tally.rs; converter: the class in tools/forge_costs.py.
//!
//! Counters: those with a meaning in the rules have a field of their own in `Perm` (`counters`, `stun`, `shields`, `ckw`...), the one kind that a card's text is about is
//! `Perm::charge` (`Card::kind` says what it is called, loyalty and lore are there too), and all others lie in `Perm::marks`, a list that is empty as long as nobody
//! puts any there. Whoever asks for a kind asks `kind_on`, whoever puts some `put_kind`, whoever takes some `take_kind`: these know where each kind is.
//! Costs: an `Act` is the list of what is to be paid, for abilities, spells (`Rules::price`), "you may pay" (`Fx::Pays`) and "unless" (`Fx::Unless`).
use super::*;
use crate::db::{Counted, Unmark};
use crate::say;

pub(crate) const PLUS: Counted = Counted("+1/+1");
pub(crate) const MINUS: Counted = Counted("-1/-1");
/// What a permanent was like when it left: its id, its counters.
pub(crate) type Marked = (u32, Vec<(Counted, i32)>);

/// A keyword counter (none: another kind).
pub(super) fn keyword_bits(s: &str) -> u64 { crate::db::keyword(s).unwrap_or(0) }
/// Would its controller rather not have it there?
pub(super) fn burden(k: Counted) -> bool { matches!(k.0, "-1/-1" | "stun" | "finality" | "age" | "decayed") }

impl Game {
    // ---- counters
    /// What the counters are called that `charge` counts on this permanent.
    fn own_kind(&self, m: &Perm) -> Counted {
        let d = self.def(m.card);
        if is_battle(m.types) { Counted("defense") } else if m.types & PLANESWALKER != 0 { Counted("loyalty") } else if !d.r.chapters.is_empty() { Counted("lore") } else { d.kind.unwrap_or(Counted("charge")) }
    }
    /// All counters on it, kind by kind.
    pub(crate) fn kinds_on(&self, m: &Perm) -> Vec<(Counted, i32)> {
        let mut out = vec![(PLUS, m.counters.max(0) + m.pairs), (MINUS, (-m.counters).max(0) + m.pairs), (self.own_kind(m), m.charge), (Counted("stun"), m.stun), (Counted("shield"), m.shields),
            (Counted("finality"), m.finality as i32), (Counted("age"), m.age), (Counted("cell"), m.cells)];
        out.extend((0..64).filter(|k| m.ckw >> k & 1 == 1).map(|k| (Counted::of(crate::db::keyword_name(1 << k)), 1)));
        out.extend(m.marks.iter().copied());
        out.retain(|x| x.1 > 0);
        out
    }
    /// The same for something that may have left: as it last was.
    pub(super) fn kinds_of_it(&self, v: &View) -> Vec<(Counted, i32)> {
        if let Some(i) = self.idx(v.id) { return self.kinds_on(&self.bf[i]) }
        if let Some(x) = self.was_marked.iter().rev().find(|x| x.0 == v.id && v.id != 0) { return x.1.clone() }
        let mut out = vec![(PLUS, v.counters.max(0) + v.pairs), (MINUS, (-v.counters).max(0) + v.pairs), (self.def(v.card).kind.unwrap_or(Counted("charge")), v.charge)];
        out.retain(|x| x.1 > 0);
        out
    }
    pub(crate) fn kind_on(&self, m: &Perm, k: Counted) -> i32 {
        match k.0 {
            "+1/+1" => m.counters.max(0) + m.pairs, "-1/-1" => (-m.counters).max(0) + m.pairs, "stun" => m.stun, "shield" => m.shields, "finality" => m.finality as i32, "age" => m.age, "cell" => m.cells,
            _ => {
                let kw = keyword_bits(k.0);
                if kw != 0 { (m.ckw & kw != 0) as i32 } else { m.marks.iter().filter(|x| x.0 == k).map(|x| x.1).sum::<i32>() + if self.own_kind(m) == k { m.charge.max(0) } else { 0 } }
            }
        }
    }
    /// n counters of this kind are put on permanent i by `by`.
    pub(crate) fn put_kind(&mut self, i: usize, k: Counted, n: i32, by: u8) {
        if n <= 0 { return }
        // --- staples (what doubles counters: the other three ask for it themselves)
        let n = if !self.any.watches || matches!(k.0, "+1/+1" | "-1/-1") || k == self.own_kind(&self.bf[i]) && !matches!(k.0, "loyalty" | "lore") { n } else {
            self.swollen(i, n, false, by)
        };
        // --- named (the others say it themselves)
        if self.any.puts && !matches!(k.0, "+1/+1" | "-1/-1") && !(keyword_bits(k.0) == 0 && !matches!(k.0, "stun" | "shield" | "finality" | "age" | "cell" | "loyalty" | "lore") && k == self.own_kind(&self.bf[i])) { self.puts(i, n, Some(by)) }
        match k.0 {
            "+1/+1" => self.add_counters(i, n),
            "-1/-1" => self.put_minus(i, n, by),
            "stun" => self.bf[i].stun += n,
            "shield" => self.bf[i].shields += n,
            "finality" => self.bf[i].finality = true,
            "age" => self.bf[i].age += n,
            "cell" => self.bf[i].cells += n,
            "defense" if is_battle(self.bf[i].types) => self.bf[i].charge += n,
            "loyalty" if self.bf[i].types & PLANESWALKER != 0 && !is_battle(self.bf[i].types) => self.bf[i].charge += n,
            "lore" if !self.def(self.bf[i].card).r.chapters.is_empty() => {
                let id = self.bf[i].id;
                let from = self.bf[i].charge + 1;
                self.bf[i].charge += n;
                self.chapters(id, from);
            }
            _ => {
                let kw = keyword_bits(k.0);
                if kw != 0 { self.bf[i].ckw |= kw } else if self.own_kind(&self.bf[i]) == k { self.add_charge(i, n) } else {
                    let m = &mut self.bf[i];
                    match m.marks.iter_mut().find(|x| x.0 == k) { Some(x) => x.1 += n, None => m.marks.push((k, n)) }
                }
            }
        }
    }
    /// Up to n counters of this kind come off permanent i. How many did?
    pub(crate) fn take_kind(&mut self, i: usize, k: Counted, n: i32) -> i32 {
        let n = n.min(self.kind_on(&self.bf[i], k)).max(0);
        if n == 0 { return 0 }
        let own = self.own_kind(&self.bf[i]) == k;
        let m = &mut self.bf[i];
        // (both kinds lie on it until the next state-based action: `pairs`)
        let mut off = |up: i32| { let free = (m.counters * up).max(0).min(n); m.pairs -= n - free; m.counters -= up * n };
        match k.0 {
            "+1/+1" => off(1), "-1/-1" => off(-1), "stun" => m.stun -= n, "shield" => m.shields -= n, "finality" => m.finality = false, "age" => m.age -= n, "cell" => m.cells -= n,
            _ => {
                let kw = keyword_bits(k.0);
                if kw != 0 { m.ckw &= !kw } else if own { m.charge -= n } else if let Some(x) = m.marks.iter_mut().find(|x| x.0 == k) { x.1 -= n; m.marks.retain(|x| x.1 > 0) }
            }
        }
        n
    }
    /// It leaves: what lay on it, for whoever asks later.
    pub(super) fn marked_as_it_left(&mut self, m: &Perm) {
        let of = self.kinds_on(m);
        if of.is_empty() { return }
        if self.was_marked.len() > 40 { self.was_marked.drain(..20); }
        self.was_marked.push((m.id, of));
    }
    /// "with a slime counter on it" (`More::tallied`).
    pub(super) fn fits_tally(&self, of: &[(Counted, i32, i32)], v: &View) -> bool {
        of.iter().all(|&(k, lo, hi)| {
            let n = self.idx(v.id).map_or_else(|| self.kinds_of_it(v).iter().filter(|x| x.0 == k).map(|x| x.1).sum(), |i| self.kind_on(&self.bf[i], k));
            (lo..=hi).contains(&n)
        })
    }
    pub(super) fn num_tally(&self, n: &Num, c: &Ctx) -> i32 {
        let of = |v: &View, k: Counted| self.kinds_of_it(v).iter().filter(|x| x.0 == k).map(|x| x.1).sum();
        match n {
            Num::SrcMark(k) => of(&c.src, *k),
            Num::ItMark(k) => of(&c.it, *k),
            Num::MarksOn(plus, f) => (0..self.bf.len()).filter(|&i| self.fits_at(f, i, c.ctrl, c.src.id))
                .map(|i| if *plus { self.kind_on(&self.bf[i], PLUS) } else { self.kinds_on(&self.bf[i]).iter().map(|x| x.1).sum() }).sum(),
            _ => unreachable!(),
        }
    }
    /// The counter of i that `by` takes off first: from what is its own a burden, from others what helps them. None: better none at all.
    fn first_off(&self, i: usize, by: u8, up_to: bool) -> Option<Counted> {
        let m = &self.bf[i];
        let of = self.kinds_on(m);
        let mine = self.side(i) == by;
        let rank = |k: Counted| match k.0 { "+1/+1" | "loyalty" => 0, "shield" => 1, _ if keyword_bits(k.0) != 0 => 2, _ => 3 };
        let good = of.iter().filter(|x| burden(x.0) == mine).map(|x| x.0).min_by_key(|&k| rank(k));
        good.or_else(|| if up_to { None } else { of.iter().map(|x| x.0).max_by_key(|&k| rank(k)) })
    }
    /// Proliferate, for the kinds that game.rs doesn't look at itself: one more wherever that serves p. A counter without a meaning in the rules means what the
    /// cards on the table say about it: on an opponent's permanent it is p's if a card of p's speaks of it (slime, bounty), on p's own likewise.
    pub(super) fn proliferate_marks(&mut self, p: u8) {
        if self.bf.iter().all(|m| m.marks.is_empty() && m.shields == 0 && m.age == 0 && m.cells == 0) { return }
        let mut to = vec![];
        for (i, m) in self.bf.iter().enumerate() {
            for (k, _) in self.kinds_on(m) {
                if matches!(k.0, "+1/+1" | "-1/-1" | "stun" | "finality") || keyword_bits(k.0) != 0 || k == self.own_kind(m) { continue }
                let words = format!("{} counter", k.0);
                let speaks = |o: &Perm| !o.blank && self.def(o.card).text.contains(&words);
                let by = |mine: bool| self.bf.iter().any(|o| o.id != m.id && (o.ctrl == p) == mine && speaks(o));
                let mine = self.side(i) == p;
                let good = if burden(k) { !mine } else if k.0 == "shield" { mine } else if mine { speaks(m) || by(true) || !by(false) } else { !speaks(m) && by(true) };
                if good { to.push((i, k)) }
            }
        }
        for (i, k) in to { self.put_kind(i, k, 1, p) }
    }
    // ---- costs
    /// Permanents of p that this cost can take a counter from, those first that lose least by it.
    fn unmarkable(&self, p: u8, u: &Unmark, id: u32) -> Vec<u32> {
        let mut v: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.fits_at(&u.f, i, p, id)).filter_map(|i| {
            let m = &self.bf[i];
            let of = self.kinds_on(m);
            let worst = |k: Counted| if burden(k) { -5.0 } else { match k.0 {
                "+1/+1" => if m.types & CREATURE != 0 && m.t <= 1 { 50.0 } else { 1.0 },
                "loyalty" => if m.charge <= 1 { 50.0 } else { 3.0 }, "lore" => 0.1, "shield" => 1.5, _ if keyword_bits(k.0) != 0 => 1.2, _ => 0.7f32 } };
            let v = match u.kind { Some(k) => of.iter().find(|x| x.0 == k).map(|x| worst(x.0)), None => of.iter().map(|x| worst(x.0)).min_by(|a, b| a.total_cmp(b)) }?;
            // (what is only borrowed loses nothing that p would miss)
            Some((if self.side(i) != p { -10.0 } else { v }, m.id))
        }).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|x| x.1).collect()
    }
    /// How many counters there are for an ability that takes X of them off.
    pub(crate) fn marks_for(&self, p: u8, a: &Act, id: u32) -> Option<i32> {
        let u = a.unmark.as_ref().filter(|u| matches!(u.n, Num::X))?;
        Some(self.unmarkable(p, u, id).into_iter().filter_map(|id| self.idx(id)).map(|i| { let m = &self.bf[i]; match u.kind { Some(k) => self.kind_on(m, k), None => self.kinds_on(m).iter().map(|x| x.1).sum() } }).sum())
    }
    /// Can the parts of this cost that only this file knows be paid? (`Game::can_use` asks.)
    pub(super) fn can_tally(&self, p: u8, a: &Act, v: &View, x: i32) -> bool {
        (!a.some_x || x >= 1) && self.pl[p as usize].library.len() as i32 >= a.mill
            && (a.blight == 0 || self.bf.iter().any(|m| m.ctrl == p && m.types & CREATURE != 0))
            && a.unmark.as_ref().is_none_or(|u| {
                let all: i32 = self.unmarkable(p, u, v.id).into_iter().filter_map(|id| self.idx(id)).map(|i| { let m = &self.bf[i]; match u.kind { Some(k) => self.kind_on(m, k), None => self.kinds_on(m).iter().map(|x| x.1).sum() } }).sum();
                all >= self.num(&u.n, &Ctx { /* --- named5 */ x, ..self.ctx(p, *v) })
            })
            && a.also.as_ref().is_none_or(|b| self.can_meet(p, b, v) && self.set_apart(p, a, v, x).is_some())
    }
    pub(super) fn pay_tally(&mut self, p: u8, a: &Act, v: View, x: i32, c: &mut Ctx) {
        if let Some(u) = &a.unmark {
            for _ in 0..self.num(&u.n, c) {
                let i = self.choose_perm(p, "Remove a counter from which #?", Some(v.card), false, |g| g.unmarkable(p, u, v.id).into_iter().filter_map(|id| g.idx(id)).collect(), |g| g.unmarkable(p, u, v.id).first().and_then(|&id| g.idx(id)));
                let Some(i) = i else { break };
                match u.kind { Some(k) => { say!(self, "    a {} counter off {}", k.0, self.def(self.bf[i].card).name); self.take_kind(i, k, 1); } None => self.uncount(p, i) }
            }
            self.refresh();
        }
        if a.wither > 0 { if let Some(i) = self.idx(v.id) { self.put_minus(i, a.wither, p) } }
        if a.mill > 0 { self.mill(p, a.mill) }
        if a.blight > 0 { self.blight(p, a.blight) }
        if let Some(b) = &a.also {
            // (two permanents: what the other part needs isn't for this one)
            let kept: Vec<u32> = match &a.sac_f {
                Some(_) if x > 0 => vec![x as u32],
                Some(f) => { let of = self.price_fodder(p, a, f, v.id); if of.len() as i32 > self.num(&f.n, c) { vec![] } else { of } }
                None => vec![],
            };
            self.meet_but(p, b, v, c, &kept);
        }
    }
    pub(super) fn mill(&mut self, p: u8, n: i32) {
        let was = self.any.mills.then(|| self.milling());
        // --- named
        let n = if n > 0 && self.any.named { n * self.mills_times(p) + self.mills_more(p) } else { n };
        for _ in 0..n { if let Some(k) = self.pop_top(p) { say!(self, "    mills {}", self.def(k).name); self.to_gy(p, k) } }
        if let Some(was) = was { self.end_mill(was, p) }
    }
    /// Which permanents the parts of this price need, so that its mana doesn't come from them: what is to be sacrificed isn't sacrificed for mana
    /// (it may be tapped for mana first), what is to be tapped isn't tapped. None: there aren't enough of them, or one would have to do for two.
    pub(super) fn set_apart(&self, p: u8, a: &Act, v: &View, x: i32) -> Option<Vec<(u32, bool)>> {
        let also = a.also.as_ref().and_then(|b| b.sac_f.as_ref().map(|f| (b, f)));
        if a.sac_many.is_none() && a.tap_f.is_none() && also.is_none() && a.sac_f.is_none() { return Some(vec![]) }
        let n = |f: &FNum| self.num(&f.n, &self.ctx(p, *v)).max(0) as usize;
        let burns = |id: u32| self.idx(id).is_some_and(|i| self.bf[i].gilded || self.burns(i));
        let mut out: Vec<(u32, bool)> = vec![];
        let mut take = |mut of: Vec<u32>, n: usize, later: &[u32]| -> bool {
            of.retain(|k| out.iter().all(|o| o.0 != *k));
            of.sort_by_key(|k| (later.contains(k), burns(*k)));
            out.extend(of.iter().take(n).map(|&k| (k, false)));
            of.len() >= n
        };
        // (X can be what is sacrificed)
        let chosen = a.sac_f.is_some() && a.sac_many.is_none() && !a.cost.ex && x > 0;
        let first: Vec<u32> = match &a.sac_f { Some(_) if chosen => vec![x as u32], Some(f) => self.price_fodder(p, a, f, v.id), None => vec![] };
        if let Some((b, f)) = also { if !take(self.price_fodder(p, b, f, v.id), n(f), &first) { return None } }
        if let Some(f) = &a.sac_f { if !take(first, if chosen { 1 } else { n(f) }, &[]) { return None } }
        if let Some(f) = &a.sac_many { if !take(self.many(p, f, v.id), x.max(0) as usize, &[]) { return None } }
        if let Some(f) = &a.tap_f {
            let of = self.tappers(p, f, v.id);
            if of.len() < n(f) { return None }
            out.extend(of.into_iter().take(n(f)).map(|k| (k, true)));
        }
        Some(out)
    }
    /// Does permanent i give mana only once?
    fn burns(&self, i: usize) -> bool { let m = &self.bf[i]; self.def(m.card).r.mana.iter().any(|a| a.sac || a.charge < 0 && m.charge <= 1) }
    /// What the additional cost of a spell needs (`set_apart`).
    pub(super) fn priced(&self, p: u8, card: CardId, from: From, x: i32) -> Option<Vec<(u32, bool)>> {
        let r = &self.def(card).r;
        // --- named3
        if let (Some(f), true) = (&r.sac_less, x > 0) { let of = self.many(p, f, 0); return (of.len() >= x as usize).then(|| of.into_iter().take(x as usize).map(|id| (id, false)).collect()) }
        match &r.price { Some(a) if !(r.or_kick && x == 1) => self.set_apart(p, a, &View { id: 0, ..self.view_from(card, p, from) }, 0), _ => Some(vec![]) }
    }
    /// What f says with these permanents set apart; false if there aren't enough.
    pub(super) fn saving_for(&self, of: Option<Vec<(u32, bool)>>, f: impl FnOnce() -> bool) -> bool {
        let Some(of) = of else { return false };
        if of.is_empty() { return f() }
        let was = self.apart.replace(of);
        let r = f();
        self.apart.replace(was);
        r
    }
    /// The cards that a spell cast from here asks for as well: never itself. `hand`: how many others there are.
    pub(super) fn hand_meets(&self, p: u8, a: &Act, from: From, hand: i32) -> bool {
        let own = |k: usize| from == From::Hand(k);
        hand >= a.discard + a.pitch.is_some() as i32
            && a.pitch.as_ref().is_none_or(|f| self.pl[p as usize].hand.iter().enumerate().any(|(k, &c)| !own(k) && self.fits(f, &self.card_view(c, p), p, 0)))
            && a.gy_exile.as_ref().is_none_or(|f| match from {
                From::Gy(g) => { let q = &self.pl[p as usize].gy; (0..q.len()).filter(|&k| k != g && self.burns_for(p, f, q[k], NO_CARD)).count() as i32 >= self.num(&f.n, &self.ctx(p, self.view_from(q[g], p, from))) }
                _ => true,
            })
    }
    // ---- mana
    /// May mana of this ability pay for that (`Game::sources`)?
    pub(super) fn serves(&self, a: &ManaAb, spell: Option<&View>, p: u8) -> bool {
        a.only.as_ref().is_none_or(|f| a.any_abil && spell.is_none_or(|v| v.id != 0) || spell.is_some_and(|v| (v.id == 0 || a.abil) && self.fits(f, v, p, 0)))
    }
    /// What an ability that another permanent gives to i makes (for the pilot; what is only for something doesn't count).
    pub(crate) fn lent_mana(&self, i: usize) -> i32 {
        let p = self.bf[i].ctrl;
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).filter_map(|m| self.def(m.card).r.lend_mana.as_ref().map(|l| (m.id, l)))
            .chain(self.pl[p as usize].emblems.iter().filter_map(|&k| self.def(k).r.lend_mana.as_ref().map(|l| (0, l)))).chain(self.lenders(p))
            .filter(|(id, l)| l.1.only.is_none() && self.fits_at(&l.0, i, p, *id)).map(|(_, l)| l.1.n).max().unwrap_or(0)
    }
    /// Life that is paid for mana has to be there, for all of it together. (Damage from a land is taken for the same: nobody dies of his own land.)
    pub(super) fn outlives(&self, p: u8, cost: &Cost, spell: Option<&View>, skip: u32) -> bool {
        let life = self.pl[p as usize].life;
        // --- named5
        if self.any.named && self.pays_no_life() { return self.plan(p, cost, spell, skip, true).is_none_or(|x| x.life == 0) }
        if life > 12 || cost.h.0 & 64 == 0 && !self.bf.iter().any(|m| m.ctrl == p && !m.tapped && self.def(m.card).r.mana.iter().any(|a| a.life > 0)) { return true }
        self.plan(p, cost, spell, skip, true).is_none_or(|x| x.life == 0 || x.life < life)
    }
    /// What is left of mana that is only for something doesn't join the pool: `left` of it comes from what was tapped now.
    pub(super) fn untie(&mut self, p: u8, pool: &mut [i32; 6], left: Vec<Tied>, spell: Option<&View>) {
        let mut out: Vec<Tied> = vec![];
        for (c, n, a) in left {
            let n = n.min(pool[c as usize]);
            pool[c as usize] -= n;
            if n > 0 { out.push((c, n, a)) }
        }
        for (c, n, a) in std::mem::take(&mut self.pl[p as usize].tied) {
            if !self.serves(a, spell, p) { out.push((c, n, a)); continue }
            // (it went first)
            let n = (pool[c as usize] - self.pl[p as usize].pool[c as usize]).clamp(0, n);
            pool[c as usize] -= n;
            if n > 0 { out.push((c, n, a)) }
        }
        self.pl[p as usize].tied = out;
    }
    // ---- costs, again
    /// What p would sacrifice for a price without being asked.
    fn price_fodder(&self, p: u8, a: &Act, f: &FNum, id: u32) -> Vec<u32> {
        let mut v = self.fodder_of(p, a, f, id);
        // ("sacrifice a creature", in what follows as it dies or enters: itself as well, but last)
        if let Some(i) = self.idx(id) { if self.bf[i].ctrl == p && self.fits_at(&f.f, i, p, id) && self.sacrificable(i) && !f.f.0.iter().any(|f| f.other) { v.push(id) } }
        v
    }
    /// Can p pay all of this now? The source is v: "sacrifice this", "exile this card from your graveyard", counters from it.
    pub(crate) fn can_meet(&self, p: u8, a: &Act, v: &View) -> bool {
        let i = self.idx(v.id);
        let own = |ok: &dyn Fn(usize) -> bool| i.is_some_and(|i| self.bf[i].ctrl == p && ok(i));
        // (what is sacrificed isn't chosen by the engine's X here: it is asked for below)
        let rest = Act { sac_f: None, ..a.clone() };
        self.can_use(p, &rest, *v, 0) && self.pl[p as usize].library.len() as i32 >= a.draw
            && (!a.sac || own(&|i| self.sacrificable(i))) && (!a.bounce || own(&|_| true)) && (!a.tap || own(&|i| !self.bf[i].tapped))
            && (a.charge == 0 || own(&|i| self.bf[i].charge >= a.charge)) && (a.minus == 0 || own(&|i| -self.bf[i].counters >= a.minus))
            && (!a.exile_self || i.is_some() || v.real != NO_CARD && self.pl[v.owner as usize].gy.contains(&v.real))
            && self.saving_for(self.set_apart(p, a, v, 0), || self.can_pay(p, &self.act_cost(p, a, *v, 0), None, 0))
    }
    /// Pays it (`can_meet` says whether it can be). What was sacrificed is "it".
    pub(crate) fn meet(&mut self, p: u8, a: &Act, v: View, c: &mut Ctx) -> bool { self.meet_but(p, a, v, c, &[]) }
    /// The same without sacrificing any of `kept`.
    fn meet_but(&mut self, p: u8, a: &Act, v: View, c: &mut Ctx, kept: &[u32]) -> bool {
        let cost = self.act_cost(p, a, v, 0);
        if cost.mv() > 0 || cost.e > 0 {
            *self.apart.borrow_mut() = self.set_apart(p, a, &v, 0).unwrap_or_default();
            self.pay(p, &cost, None, 0);
            self.apart.borrow_mut().clear();
        }
        if let Some(i) = self.idx(v.id) {
            let m = &mut self.bf[i];
            m.tapped |= a.tap; m.charge -= a.charge; m.counters += a.minus; m.counters -= a.plus;
        }
        self.pay_extra(p, &Act { sac_f: None, ..a.clone() }, v, 0, c);
        if a.draw > 0 { self.draw(p, a.draw) }
        if let Some(f) = &a.sac_f {
            let n = self.num(&f.n, c).max(0) as usize;
            let of = |g: &Game| { let mut v = g.price_fodder(p, a, f, v.id); v.retain(|k| !kept.contains(k)); v };
            let title = if a.sac_bounce { "Return which # to hand?" } else if a.sac_exile { "Exile which #?" } else { "Sacrifice which #?" };
            let ids = self.choose_perms(p, title, Some(v.card), of, n, n, |g| of(g).into_iter().take(n).collect());
            for &id in &ids { if let Some(i) = self.idx(id) { c.it = self.view(i); say!(self, "    {} {}", if a.sac_bounce { "returns" } else if a.sac_exile { "exiles" } else { "sacrifices" }, self.def(self.bf[i].card).name) } }
            if self.any.sets { self.moved = ids.iter().filter_map(|&id| self.idx(id)).map(|i| self.view(i)).collect() }
            self.leave_together(&ids, if a.sac_bounce { How::Bounce } else if a.sac_exile { How::Exile } else { How::Sacrifice });
        }
        if a.bounce { if let Some(i) = self.idx(v.id) { self.leave(i, How::Bounce) } }
        if a.sac { if let Some(i) = self.idx(v.id) { say!(self, "    sacrifices {}", self.def(v.card).name); self.leave(i, How::Sacrifice) } }
        if a.exile_self {
            if let Some(i) = self.idx(v.id) { self.leave(i, How::Exile) } else if let Some(k) = self.pl[v.owner as usize].gy.iter().rposition(|&x| x == v.real) {
                self.pl[v.owner as usize].gy.remove(k);
                self.pl[v.owner as usize].gone.push(v.real);
                say!(self, "    exiles {} from the graveyard", self.def(v.real).name);
                self.hoarded(v.owner);
            }
        }
        true
    }
    /// The price of `Fx::Pays`; with `keep` "it" stays what it was, not what is sacrificed.
    pub(crate) fn meets(&mut self, p: u8, a: &Act, keep: bool, c: &mut Ctx) -> bool {
        let it = c.it;
        let done = self.meet(p, a, c.src, c);
        if keep { c.it = it }
        done
    }
    /// The price in words, for a person.
    fn price_words(&self, a: &Act) -> String {
        let mut v = vec![];
        let n = |n: &Num| match n { Num::Lit(1) => "one".to_string(), Num::Lit(n) => n.to_string(), _ => "some".into() };
        if a.cost.mv() > 0 || a.cost.e > 0 { v.push(format!("pay {}", cost_text(&a.cost))) }
        if a.life > 0 { v.push(format!("pay {} life", a.life)) }
        if a.life_by.is_some() { v.push("pay that much life".into()) }
        if a.discard > 0 { v.push(if a.discard == 1 { "discard a card".into() } else { format!("discard {} cards", a.discard) }) }
        if a.pitch.is_some() { v.push("discard a card of that kind".into()) }
        if a.draw > 0 { v.push(if a.draw == 1 { "draw a card".into() } else { format!("draw {} cards", a.draw) }) }
        if let Some(f) = &a.sac_f { v.push(format!("{} {} of what the card says", if a.sac_bounce { "return" } else if a.sac_exile { "exile" } else { "sacrifice" }, n(&f.n))) }
        if let Some(f) = &a.tap_f { v.push(format!("tap {} of what the card says", n(&f.n))) }
        if let Some(f) = &a.gy_exile { v.push(format!("exile {} from your graveyard", n(&f.n))) }
        if a.sac { v.push("sacrifice it".into()) }
        if a.exile_self { v.push("exile it".into()) }
        if a.bounce { v.push("return it to hand".into()) }
        if a.mill > 0 { v.push(format!("mill {}", a.mill)) }
        if a.plus > 0 || a.charge > 0 || a.unmark.is_some() || a.plus_f.is_some() || a.any_counter { v.push("remove counters".into()) }
        if v.is_empty() { "pay".into() } else { v.join(" and ") }
    }
    /// Power-up: in the turn it entered it costs less by the permanent's own mana cost, colour by colour (117.7c: what is left over of a colour comes off the generic mana).
    pub(crate) fn newly(&self, v: &View, mut k: Cost) -> Cost {
        let Some(i) = self.idx(v.id).filter(|&i| self.bf[i].born == self.turn) else { return k };
        let own = self.def(self.bf[i].card).cost;
        let mut g = own.g as i32;
        // (a hybrid symbol stands for either of its halves, on both sides)
        let both = if k.h.0 == own.h.0 { k.h.1.min(own.h.1) } else { 0 };
        k.h.1 -= both;
        let mut mine = own.h.1 - both;
        for c in 0..5 {
            let n = k.c[c].min(own.c[c]);
            k.c[c] -= n;
            let half = |h: u8, a: u8, b: u8| if h >> c & 1 == 1 { a.min(b) } else { 0 };
            let (a, b) = (half(own.h.0, mine, k.c[c]), half(k.h.0, k.h.1, own.c[c] - n));
            (mine, k.c[c], k.h.1) = (mine - a, k.c[c] - a, k.h.1 - b);
            g += (own.c[c] - n - b) as i32;
        }
        g += mine as i32;
        k.g = (k.g as i32 - g).max(0) as u8;
        k
    }
    /// (mana) So much less do abilities of this permanent cost.
    pub(super) fn thrift(&self, v: &View, k: Cost, mana: bool) -> Cost { self.thrift_of(v, k, mana, false) }
    /// What an ability of v's costs after all (`mana`: a mana ability; `equip`: an equip ability).
    pub(super) fn thrift_of(&self, v: &View, mut k: Cost, mana: bool, equip: bool) -> Cost {
        let at = self.idx(v.id);
        let (mut less, mut all) = (0, 0);
        for (m, t) in self.bf.iter().filter(|m| !m.blank).filter_map(|m| self.def(m.card).r.thrift.as_ref().map(|t| (m, t))) {
            // --- names4 (`wide`: wherever the card is)
            if t.wide && (mana || v.ctrl != m.ctrl) { continue }
            if t.wide || (equip || !t.equips) && t.cycles != Some(true) && at.is_some_and(|i| self.fits_at(&t.f, i, m.ctrl, m.id)) { *if t.all { &mut all } else { &mut less } += self.num(&t.n, &self.ctx(m.ctrl, *v)) }
        }
        // ("this effect can't reduce the mana in that cost to less than one mana")
        let rest = k.mv() - k.g as i32;
        if less < 0 { k.g = (k.g as i32 - less).min(200) as u8 }
        if less > 0 && k.g > 0 { k.g = (k.g as i32 - less).max((rest == 0) as i32) as u8 }
        k.g = (k.g as i32 - all).max(0) as u8;
        // --- named5
        if self.any.named && !equip && !mana { if let Some(i) = at { k.g = (k.g as i32 - self.first_act(i)).max(0) as u8 } }
        k
    }
    // --- names4
    /// Abilities of p's cost less, also those of cards in hand (Zirda).
    pub(super) fn thrifty(&self, p: u8) -> bool { self.any.tally && self.has(p, |r| r.thrift.as_ref().is_some_and(|t| t.wide)) }
    /// (for the pilot) What it is worth that abilities cost less: by how many permanents have one with generic mana in its cost.
    pub(crate) fn thrift_value(&self, p: u8) -> f32 {
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).filter_map(|m| self.def(m.card).r.thrift.as_ref().map(|t| (m.id, t))).map(|(id, t)| {
            let t: &crate::db::Thrift = t;
            if matches!(t.n, Num::Lit(x) if x < 0) { return 0.0 }
            if t.cycles == Some(true) { return 0.5 * self.pl[p as usize].hand.iter().filter(|&&c| self.def(c).r.cycle.is_some()).count().min(4) as f32 }
            let k = (0..self.bf.len()).filter(|&i| self.fits_at(&t.f, i, p, id) && { let m = &self.bf[i]; !m.blank && !t.equips && self.acts(m).iter().any(|a| a.zone == Zone::Battlefield && (a.cost.g > 0 || a.cost.x > 0)) || self.def(m.card).r.equip.as_ref().is_some_and(|q| q.cost.g > 0) }).count();
            1.6 * k.min(3) as f32
        }).sum()
    }
    /// Devour: what p gives as it enters, and how many counters that makes. The pilot gives what is worth less than the counters.
    pub(super) fn devours(&mut self, p: u8, card: CardId, f: &FNum, bare: bool) -> i32 {
        let n = self.num(&f.n, &self.ctx(p, self.card_view(card, p)));
        let of = self.victims(p, &f.f);
        if of.is_empty() || n <= 0 { return 0 }
        // (counters alone are worth little: more for a card that counts them)
        let few = if self.def(card).text.contains("for each +1/+1 counter on") || self.def(card).text.contains("number of +1/+1 counters on") { 1.0 } else { 0.4 };
        let hint = |g: &Game| {
            let mut v: Vec<u32> = of.iter().copied().filter(|&id| g.idx(id).is_some_and(|i| g.side(i) != p || g.perm_value(i) + g.kin_loss(i) < few * n as f32)).collect();
            // (a 0/0 has to eat something)
            if v.is_empty() && bare { v.extend(of.first()) }
            v
        };
        let ids = self.choose_perms(p, "Sacrifice which? It gets counters for each", Some(card), |_| of.clone(), 0, of.len(), hint);
        for &id in &ids { if let Some(i) = self.idx(id) { say!(self, "    {} devours {}", self.def(card).name, self.def(self.bf[i].card).name) } }
        self.leave_together(&ids, How::Sacrifice);
        ids.len() as i32 * n
    }
    /// Is it such a land, and a card that can come back?
    pub(super) fn uproots(&self, m: &Perm, card: CardId) -> bool { m.rooted.is_some_and(|q| self.pl[q as usize].alive) && !self.def(card).token && !m.copy && !m.myriad && !self.is_commander(m) }
    /// A land that was made a creature for good comes back when it dies or is exiled.
    pub(super) fn comes_back(&mut self, m: &Perm, card: CardId, how: How) -> bool {
        let Some(by) = m.rooted.filter(|_| self.uproots(m, card)) else { return false };
        // (a flicker returns it itself, before the trigger could)
        if !matches!(how, How::Destroy | How::Sacrifice | How::Exile | How::ExileUntil) || how == How::Exile && self.flicked { return false }
        say!(self, "    {} returns", self.def(card).name);
        self.place = Some(if matches!(how, How::Exile | How::ExileUntil) { Place::Exile } else { Place::Graveyard });
        self.enter(card, m.owner, by, 0, true, false, None);
        self.refresh();
        true
    }
    /// Counters go from permanent a to permanent b (`Fx::Carry`).
    fn carry(&mut self, a: u32, b: u32, kind: Option<&Counted>, n: Option<&Num>, all: bool, c: &Ctx) {
        let (me, about) = (c.ctrl, Some(c.src.card));
        let (Some(i), Some(_)) = (self.idx(a), self.idx(b)) else { return };
        if a == b { return }
        let mut of = self.kinds_on(&self.bf[i]);
        if let Some(k) = kind { of.retain(|x| x.0 == *k) }
        if of.is_empty() { return }
        let mv = |g: &mut Game, k: Counted, n: i32| { let Some(i) = g.idx(a) else { return }; let n = g.take_kind(i, k, n); g.refresh(); if let Some(j) = g.idx(b) { g.put_kind(j, k, n, me) } };
        if all { for (k, n) in of { mv(self, k, n) } return self.refresh() }
        if let Some(n) = n {
            for _ in 0..self.num(n, c) {
                let Some(i) = self.idx(a) else { break };
                let now: Vec<Counted> = self.kinds_on(&self.bf[i]).into_iter().map(|x| x.0).filter(|k| kind.is_none_or(|x| x == k)).collect();
                if now.is_empty() { break }
                let k = self.ask_each(me, "Move which counter?", about, now.len(), |_, k| Pick::Text(format!("a {} counter", now[k].0)), |g, k| mv(g, now[k], 1));
                mv(self, now[k], 1);
            }
            return self.refresh();
        }
        // (any number: none, half or all of each kind; a person says how many)
        for (kind, have) in of {
            let ways: Vec<i32> = if self.is_human(me) { (0..=have).collect() } else { let mut v = vec![0, have / 2, have]; v.dedup(); v };
            let k = self.ask_each(me, &format!("Move how many {} counters?", kind.0), about, ways.len(), |_, k| Pick::Text(ways[k].to_string()), |g, k| mv(g, kind, ways[k]));
            mv(self, kind, ways[k]);
        }
        self.refresh();
    }
    /// The two permanents of `Fx::Carry`; a filter stands for one that is chosen here: from where the counters do least, to where they do most.
    fn both_ends(&mut self, from: &Sel, to: &Sel, kind: Option<&Counted>, c: &Ctx) -> (Option<u32>, Option<u32>) {
        let me = c.ctrl;
        let end = |g: &mut Game, s: &Sel, not: Option<u32>, give: bool| -> Option<u32> {
            let Sel::Target(f) = s else { return g.sel_perms(None, s, c).first().copied() };
            let of = |g: &Game| (0..g.bf.len()).filter(|&i| Some(g.bf[i].id) != not && g.targetable(i, me) && g.fits_at(f, i, me, c.src.id)).collect::<Vec<_>>();
            let has = |g: &Game, i: usize| match kind { Some(k) => g.kind_on(&g.bf[i], *k), None => g.kinds_on(&g.bf[i]).iter().filter(|x| !burden(x.0)).map(|x| x.1).sum::<i32>() };
            let hint = |g: &Game| {
                let all = of(g);
                if give { all.iter().copied().filter(|&i| has(g, i) > 0).max_by(|&a, &b| { let v = |i: usize| if g.side(i) != me { 5.0 } else { 0.0 } - g.perm_value(i) + has(g, i) as f32; v(a).total_cmp(&v(b)) }).or(all.first().copied()) }
                else { all.into_iter().filter(|&i| g.side(i) == me).max_by(|&a, &b| { let c = |i: usize| g.bf[i].types & CREATURE != 0; c(a).cmp(&c(b)).then(g.perm_value(a).total_cmp(&g.perm_value(b))) }) }
            };
            let i = g.choose_perm(me, if give { "Move counters from which #?" } else { "Move them onto which #?" }, Some(c.src.card), false, of, hint)?;
            g.targeted(i, me).map(|i| g.bf[i].id)
        };
        let a = end(self, from, match to { Sel::It => Some(c.it.id), _ => None }, true);
        if a.is_none() { return (None, None) }
        let b = end(self, to, a, false);
        (a, b)
    }
    // ---- effects
    pub(super) fn apply_tally(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        let about = Some(c.src.card);
        match fx {
            Fx::Put { kind, n, to } => {
                let n = self.num(n, c);
                if n <= 0 { return }
                for id in self.sel_perms(burden(*kind).then_some(0), to, c) {
                    let Some(i) = self.idx(id) else { continue };
                    say!(self, "    {n} {} on {} ({})", kind.0, self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                    self.put_kind(i, *kind, n, me);
                }
                self.refresh();
            }
            Fx::Heir { f, it, plus, may, free } => {
                let mut of = self.kinds_of_it(if *it { &c.it } else { &c.src });
                if *plus { of.retain(|x| x.0 == PLUS) }
                self.no_aim = *free;
                let mut v: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.targetable(i, me) && self.fits_at(f, i, me, c.src.id)).map(|i| (if self.side(i) == me { self.perm_value(i) } else { -self.perm_value(i) }, self.bf[i].id)).collect();
                v.sort_by(|a, b| b.0.total_cmp(&a.0));
                let few: Vec<u32> = v.into_iter().take(4).map(|x| x.1).collect();
                let all = self.or_all(me, few, |i| self.targetable(i, me) && self.fits_at(f, i, me, c.src.id));
                self.no_aim = false;
                if all.is_empty() { self.pl[me as usize].no_target = true; return }
                let go = |g: &mut Game, id: u32| for &(k, n) in &of { if let Some(i) = g.idx(id) { g.put_kind(i, k, n, me) } };
                let k = self.ask_each(me, "Put its counters on which #?", about, all.len() + *may as usize, |_, k| or_none(all.get(k).map(|&id| Pick::Perm(id))), |g, k| if let Some(&id) = all.get(k) { go(g, id) });
                let Some(i) = all.get(k).and_then(|&id| self.idx(id)) else { return };
                say!(self, "    its counters on {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                let Some(i) = (if *free { Some(i) } else { self.targeted(i, me) }) else { return };
                let id = self.bf[i].id;
                go(self, id);
                self.refresh();
            }
            Fx::Uncount { kind, n, all, up_to, to } => {
                let n = if *all { i32::MAX } else { self.num(n, c) };
                let mut sum = 0;
                for id in self.sel_perms(Some(0), to, c) {
                    if let Some(k) = kind { if let Some(i) = self.idx(id) { sum += self.take_kind(i, *k, n) } continue }
                    for _ in 0..n.min(60) {
                        let Some(i) = self.idx(id) else { break };
                        let of = self.kinds_on(&self.bf[i]);
                        if of.is_empty() { break }
                        let best = |g: &Game| g.first_off(i, me, *up_to).and_then(|k| of.iter().position(|x| x.0 == k)).unwrap_or(of.len());
                        let k = self.ask_by(me, "Remove which counter?", about, of.len() + *up_to as usize, |_, k| of.get(k).map_or(Pick::Text("None".into()), |x| Pick::Text(format!("a {} counter", x.0.0))), best);
                        let Some(x) = of.get(k) else { break };
                        sum += self.take_kind(i, x.0, 1);
                    }
                }
                if sum > 0 { say!(self, "    {sum} counters removed") }
                c.n = sum;
                self.refresh();
            }
            // (from each of them)
            Fx::Carry { kind, n, all, from: Sel::Each(f), to } => {
                let Some(b) = self.both_ends(&Sel::It, to, kind.as_ref(), c).1 else { return };
                for a in self.each(f, c) { self.carry(a, b, kind.as_ref(), n.as_ref(), *all, c) }
                self.refresh();
            }
            Fx::Carry { kind, n, all, from, to } => {
                let (Some(a), Some(b)) = self.both_ends(from, to, kind.as_ref(), c) else { return };
                self.carry(a, b, kind.as_ref(), n.as_ref(), *all, c);
            }
            Fx::Earthbend { n } => {
                let n = self.num(n, c);
                let lands = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & LAND != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                let mut few: Vec<(bool, bool, i32, i32, u32)> = lands(self).into_iter().map(|i| { let m = &self.bf[i]; let d = self.def(m.card);
                    // (one that was earthbent before, or the plainest land; an artifact creature that is a land would be a 0/0)
                    (m.rooted.is_none(), m.rooted.is_none() && m.types & CREATURE != 0, d.r.act.len() as i32 + d.r.mana.iter().map(|a| a.n + (a.c.len() as i32 - 1).min(3)).sum::<i32>(), m.p, m.id) }).collect();
                few.sort();
                let mut v: Vec<u32> = few.iter().take(1).map(|x| x.4).collect();
                v.extend(few.iter().filter(|x| x.0 && self.idx(x.4).is_some_and(|i| !self.bf[i].tapped)).take(1).map(|x| x.4));
                v.extend(few.iter().filter(|x| x.0 && self.idx(x.4).is_some_and(|i| self.bf[i].tapped)).take(1).map(|x| x.4));
                v.dedup();
                let all = self.or_all(me, v, |i| lands(self).contains(&i));
                if all.is_empty() { self.pl[me as usize].no_target = true; return }
                let go = |g: &mut Game, k: usize| if let Some(i) = g.idx(all[k]) {
                    if g.bf[i].rooted.is_none() { g.bf[i].shapes.push(blocks::Shape { types: CREATURE, kw: HASTE, pt: Some([0, 0]), lasting: true, ..Default::default() }); g.refresh() }
                    g.bf[i].rooted = Some(me);
                    g.add_counters(i, n);
                    g.refresh();
                };
                let k = self.ask_each(me, "Earthbend which land?", about, all.len(), |_, k| Pick::Perm(all[k]), go);
                if let Some(i) = self.idx(all[k]) { say!(self, "    earthbends {n}: {}", self.def(self.bf[i].card).name); c.it = self.view(i) }
                go(self, k);
                if self.any.leaders { self.bent_by(me, staples::EARTH_BENT) }
            }
            Fx::Mummy { big } => {
                let card = c.src.real;
                if card == NO_CARD { return }
                say!(self, "    {} makes a token copy of {}", self.name(me), self.def(card).name);
                self.token_copy = Some(None);
                if *big { self.token_pt = Some([4, 4]) }
                let shape = blocks::Shape { subs: self.db.sub_bit("Zombie"), colors: Some(if *big { 4 } else { 1 }), lasting: true, ..Default::default() };
                self.garb = Some(Box::new(events::Garb { shapes: vec![shape], ..Default::default() }));
                self.enter(card, me, me, 0, false, false, None);
            }
            Fx::Monstrous { n } => {
                let n = self.num(n, c);
                let Some(i) = self.idx(c.src.id).filter(|&i| self.bf[i].worn_out >> 63 == 0) else { return };
                say!(self, "    {} becomes monstrous", self.def(self.bf[i].card).name);
                self.bf[i].worn_out |= 1 << 63;
                self.add_counters(i, n);
                self.refresh();
                // --- late
                if let Some(i) = self.idx(c.src.id) { self.tell_it(Ev::Swollen, i, me, n) }
            }
            Fx::Bolster { n } => {
                let n = self.num(n, c);
                if n <= 0 { return }
                let of = |g: &Game| {
                    let all: Vec<usize> = (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & CREATURE != 0).collect();
                    let least = all.iter().map(|&i| g.bf[i].t).min().unwrap_or(0);
                    all.into_iter().filter(|&i| g.bf[i].t == least).collect::<Vec<_>>()
                };
                let i = self.choose_perm(me, "Put +1/+1 counters on which #?", about, false, of, |g| of(g).into_iter().max_by(|&a, &b| (g.side(a) == me).cmp(&(g.side(b) == me)).then(g.perm_value(a).total_cmp(&g.perm_value(b)))));
                if let Some(i) = i { say!(self, "    bolsters {} ({n})", self.def(self.bf[i].card).name); self.add_counters(i, n); self.refresh() }
            }
            Fx::Incubate { name, n } => {
                let (n, had): (i32, Vec<u32>) = (self.num(n, c), self.bf.iter().map(|m| m.id).collect());
                let card = self.db.index[name];
                if self.bf.iter().filter(|m| m.ctrl == me).count() >= 150 { return }
                say!(self, "    {} makes {name} ({n})", self.name(me));
                let id = self.enter(card, me, me, 0, false, false, None);
                if let Some(i) = self.idx(id) { c.it = self.view(i) }
                for i in 0..self.bf.len() { if self.bf[i].card == card && !had.contains(&self.bf[i].id) { self.add_counters(i, n) } }
                self.refresh();
            }
            Fx::TurnToken { name } => if let Some(i) = self.idx(c.src.id) {
                say!(self, "    {} becomes {name}", self.def(self.bf[i].card).name);
                self.bf[i].card = self.db.index[name];
                self.refresh();
            },
            Fx::Pays { price, fx, keep } => {
                let life = price.life_by.as_ref().map_or(0, |n| self.num(n, c).max(0));
                if !self.can_meet(me, price, &c.src) || life > 0 && self.pl[me as usize].life - price.life <= life { return }
                let at = Ctx { used: vec![], ..Game::again(c) };
                let go = |g: &mut Game, k: usize, c: &mut Ctx| if k == 1 && g.meets(me, price, *keep, c) { if life > 0 { g.lose_life(me, life); c.n = life } g.run(fx, c) };
                let title = self.titled(me, || format!("You may {}. If you do: {}. Do it?", self.price_words(price), self.words_on(fx, &c.src, &c.it)));
                let k = self.ask_each(me, &title, about, 2, |_, k| no_yes(k), |g, k| go(g, k, &mut Game::again(&at)));
                if k == 1 { say!(self, "    {}: {}", self.name(me), self.price_words(price)) }
                go(self, k, c);
            }
            Fx::Unless { price, who, fx } => {
                // ("unless any player pays": they are asked in turn, and one is enough)
                let of: Vec<u8> = self.by_turn(self.players(who, c)).into_iter().filter(|&q| self.pl[q as usize].alive).collect();
                for q in of {
                let at = Ctx { used: vec![], ..Game::again(c) };
                let go = |g: &mut Game, k: usize| { let mut c = Game::again(&at); if k == 0 { g.meet(q, price, View { ctrl: q, ..c.src }, &mut c); } else { g.run(fx, &mut c) } };
                if !self.can_meet(q, price, &View { ctrl: q, ..c.src }) { continue }
                let title = self.titled(q, || format!("{}? If not: {}", self.price_words(price), self.words_on(fx, &c.src, &c.it)));
                let k = self.ask_each(q, &title, about, 2, |_, k| yes_no(k), go);
                if k == 0 { say!(self, "    {}: {}", self.name(q), self.price_words(price)); go(self, 0); return }
                }
                self.run(fx, &mut Ctx { used: vec![], ..Game::again(c) });
            }
            Fx::AddOf { n, of, unlike, same, stays } => {
                let n = self.num(n, c);
                let id = if of == "any" { self.deck(me).colors } else { mask_of(of) };
                let mut left: Vec<usize> = (0..6).filter(|k| id >> k & 1 == 1).collect();
                if left.is_empty() { left.push(5) }
                let need = |g: &Game, k: usize| -> i32 { let q = &g.pl[me as usize]; if k == 5 { return -1 } q.hand.iter().copied().chain(g.at_home(me).map(|x| x.1)).map(|h| (g.def(h).cost.c[k] as i32 - q.pool[k]).max(0)).sum::<i32>() * 10 - q.pool[k] };
                let mut last = None;
                for _ in 0..n.min(200) {
                    if left.is_empty() { break }
                    let k = match last.filter(|_| *same) { Some(k) => k, None => {
                        let k = self.ask_by(me, "Add mana of which colour?", about, left.len(), |_, k| Pick::Text(COLOUR_NAMES.get(left[k]).copied().unwrap_or("Colourless").into()), |g| (0..left.len()).max_by_key(|&k| (need(g, left[k]), -(k as i32))).unwrap_or(0));
                        if *unlike { left.remove(k) } else { left[k] }
                    } };
                    last = Some(k);
                    let q = &mut self.pl[me as usize];
                    q.pool[k] += 1;
                    if *stays { q.pool_keeps[k] += 1 }
                }
                if n > 0 { say!(self, "    adds {n} mana") }
            }
            _ => unreachable!(),
        }
    }
}
