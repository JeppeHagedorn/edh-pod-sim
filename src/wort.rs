//! Goblins: cards stacked on top of the library in a known order, borrowed abilities (Conspicuous Snoop), reveals of the top cards (Muxus),
//! champion, regeneration, blight, and combos that make creatures without end. A child module of game.rs.
use super::*;
use crate::say;

/// Playouts for each of the last few choices when a search decides the next turns.
const PLAYOUTS: u64 = 9;
const FINALISTS: usize = 6;
/// No further playouts once the search has copied this many permanents (about 0.6 seconds).
const SEARCH_LIMIT: u64 = 600_000;
/// The same for permanents worked out again: only turns with dozens of noted spells get there.
const WORK_LIMIT: u64 = 6_000_000;
/// How many such searches a turn may have; then the quick look decides.
const SEARCHES: u8 = 3;

fn creatures() -> &'static Filter {
    static F: std::sync::OnceLock<Filter> = std::sync::OnceLock::new();
    F.get_or_init(|| "creature".to_string().try_into().unwrap())
}
/// what a Kiki-Jiki can copy
fn copied() -> &'static Filter {
    static F: std::sync::OnceLock<Filter> = std::sync::OnceLock::new();
    F.get_or_init(|| "creature nonlegendary".to_string().try_into().unwrap())
}

impl Game {
    // ---- the top of the library
    /// How many cards on top of p's library p has put there in a known order.
    pub fn known(&self, p: u8) -> usize {
        let q = &self.pl[p as usize];
        if !q.stacked.is_empty() && q.library.ends_with(&q.stacked) { q.stacked.len() } else { 0 }
    }
    /// The top card, just taken away, was the uppermost of the stacked ones.
    pub(super) fn unstack(&mut self, p: u8, popped: Option<CardId>) {
        let q = &mut self.pl[p as usize];
        if q.stacked.is_empty() || q.stacked.last() != popped.as_ref() { return }
        if q.library.ends_with(&q.stacked[..q.stacked.len() - 1]) { q.stacked.pop(); }
    }
    /// These cards (the first will be on top) come out of the library, the rest is shuffled, and they go on top.
    fn stack_top(&mut self, p: u8, cards: &[CardId]) {
        let l = &mut self.pl[p as usize].library;
        for c in cards {
            let k = l.iter().position(|x| x == c).unwrap();
            l.remove(k);
        }
        self.shuffle_library(p);
        let q = &mut self.pl[p as usize];
        q.library.extend(cards.iter().rev());
        q.stacked = cards.iter().rev().copied().collect();
        q.known_top = !cards.is_empty();
    }
    /// The activated abilities of a permanent, those of the top card of the library included.
    pub fn acts(&self, m: &Perm) -> &'static [Act] {
        let r = &self.def(m.card).r;
        if r.top_acts && !m.blank {
            if let (Some(&c), Some(f)) = (self.pl[m.ctrl as usize].library.last(), &r.cast_top) {
                if self.fits(f, &self.card_view(c, m.ctrl), m.ctrl, 0) { return &self.def(c).r.act }
            }
        }
        &r.act
    }
    /// Can it use a {T} ability now?
    pub fn fresh(&self, m: &Perm) -> bool {
        !m.tapped && (m.types & CREATURE == 0 || !m.sick || m.kw & HASTE != 0)
    }
    /// p has something to do in the end step that costs no mana.
    pub fn free_end_step(&self, p: u8) -> bool {
        self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.fresh(m) && {
            let r = &self.def(m.card).r;
            r.top_acts || r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::Mirror)))
        })
    }

    #[cfg(test)]
    pub fn shuffle_all(&mut self, p: u8) { self.shuffle_library(p) }

    // ---- regeneration, ward
    /// A regeneration shield is used up instead of i being destroyed.
    pub(super) fn regenerates(&mut self, i: usize) -> bool {
        if self.bf[i].shield <= 0 || self.buries { return false }
        say!(self, "    {} regenerates", self.def(self.bf[i].card).name);
        let m = &mut self.bf[i];
        m.shield -= 1;
        (m.tapped, m.dmg, m.deathtouched, m.attacking) = (true, 0, false, None);
        let id = m.id;
        self.fights.retain(|f| f.0 != id);
        for f in &mut self.fights { f.1.retain(|&x| x != id) }
        true
    }
    pub(super) fn go(&mut self, i: usize, how: How) {
        if how == How::Destroy && (self.bf[i].kw & INDESTRUCTIBLE != 0 || self.regenerates(i)) { return }
        self.leave(i, how)
    }
    /// Life for the ward that other permanents give this one.
    pub(super) fn lent_ward(&self, i: usize) -> i32 {
        let (id, p) = (self.bf[i].id, self.bf[i].ctrl);
        self.bf.iter().filter(|m| m.ctrl == p && m.id != id && !m.blank).filter_map(|m| self.def(m.card).r.lend_ward_life.as_ref().map(|w| (m, w)))
            .filter(|(m, w)| self.fits_at(&w.f, i, p, m.id)).map(|(m, w)| self.num(&w.n, &self.ctx(p, self.view(self.idx(m.id).unwrap())))).sum()
    }

    // ---- for the pilot
    /// What the cards stacked on the library, those a permanent will return, and copies for the next turn are worth.
    pub fn wort_value(&self, p: u8) -> f32 {
        let q = &self.pl[p as usize];
        let mut v = 0.0;
        let k = self.known(p);
        if k > 0 {
            let top: Vec<CardId> = q.library.iter().rev().take(k.min(7)).copied().collect();
            let mut part = 0.45;
            for &c in top.iter().take(4) {
                v += part * (self.want(p, c) - 0.7).max(0.0);
                part *= 0.6;
            }
            // cards in hand that will take them all at once
            let mut most = 0.0f32;
            for &h in &q.hand {
                for t in self.def(h).r.trig.iter().filter(|t| t.on == Ev::EnterSelf) {
                    let Some(Fx::RevealTake { n, f, to }) = t.fx.first() else { continue };
                    let sum: i32 = top.iter().take(*n as usize).filter(|&&c| self.fits(f, &self.card_view(c, p), p, 0)).map(|&c| self.def(c).mv + 1).sum();
                    most = most.max(sum as f32 * if *to == To::Battlefield { 0.45 } else { 0.25 });
                }
            }
            v += most;
        }
        for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank) {
            let r = &self.def(m.card).r;
            if let Some(f) = &r.regrows {
                v += 0.6 * q.gy.iter().filter(|&&c| self.fits(f, &self.card_view(c, p), p, 0)).map(|&c| self.want(p, c)).fold(0.0, f32::max).min(4.0);
            }
            if !m.exiled.is_empty() && r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Champion { .. }))) {
                v += m.exiled.iter().filter(|x| x.1 == p).map(|x| 0.5 * self.def(x.0).mv as f32).sum::<f32>();
            }
            // made in the end step: there for the whole next turn
            if self.end_step && m.copy && m.until.is_some() && m.born == self.turn { v += 0.6 * m.p.max(0) as f32 + 0.3 }
        }
        v
    }
    /// One option of several that decide the next turns: a quick look at each, then the best few are played out against everybody.
    pub(crate) fn far_choice(&mut self, p: u8, n: usize, quick: &dyn Fn(&Game, usize) -> f32, go: &dyn Fn(&mut Game, usize)) -> usize {
        if n < 2 { return 0 }
        let mut v: Vec<(f32, usize)> = (0..n).map(|k| (quick(self, k), k)).collect();
        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        if self.depth > 0 || self.playout || self.bf.len() > 60 { return v[0].1 } // (a huge board: playouts take seconds)
        let all = if self.bf.len() > 40 { PLAYOUTS / 3 } else { PLAYOUTS };
        // a turn with one combat after the other: only the first few are searched
        if self.searched.0 != self.turn { self.searched = (self.turn, 0) }
        if self.searched.1 >= SEARCHES { return v[0].1 }
        self.searched.1 += 1;
        v.truncate(FINALISTS);
        let seed = self.rng.next();
        for x in &mut v { x.0 = 0.0 }
        // the better half goes on; each option meets the same hidden cards, and a search that has cost too much stops
        let start = crate::pilot::COPIED.with(|t| t.get());
        let worked = crate::pilot::WORKED.with(|t| t.get());
        'search: for r in 0..all {
            if r == all / 3 { v.truncate(FINALISTS / 2) }
            let mut out = vec![];
            for (_, k) in &v {
                // (an unfinished round says nothing)
                if crate::pilot::WORKED.with(|t| t.get()) - worked > WORK_LIMIT { break 'search }
                let mut g = self.determinized(p, seed.wrapping_add(r * 0x9E37));
                go(&mut g, *k);
                g.settle();
                out.push(g.playout(p, 2));
            }
            for (x, n) in v.iter_mut().zip(out) { x.0 += n }
            if r + 1 == all / 3 { v.sort_by(|a, b| b.0.total_cmp(&a.0)) }
            if crate::pilot::COPIED.with(|t| t.get()) - start > SEARCH_LIMIT { break }
        }
        v.sort_by(|a, b| b.0.total_cmp(&a.0));
        v[0].1
    }
    /// How good the position is with these cards on top.
    fn stacked_score(&self, p: u8, cards: &[CardId]) -> f32 {
        let mut g = self.probe();
        g.stack_top(p, cards);
        g.own(p)
    }
    /// Before a spell that takes the top cards of the library: one that puts the right ones there, if there is mana for both.
    pub fn stack_first(&self, p: u8, a: Action, all: &[(f32, Action)]) -> Option<Action> {
        let has = |a: Action, ok: fn(&Fx) -> bool| matches!(a, Action::Cast(f, _) if self.from_card(p, f).is_some_and(|c| self.def(c).r.trig.iter().any(|t| t.on == Ev::EnterSelf && t.fx.iter().any(ok))));
        if !has(a, |f| matches!(f, Fx::RevealTake { .. })) { return None }
        let Action::Cast(from, x) = a else { return None };
        let card = self.from_card(p, from)?;
        let w = self.weights(p);
        let mut now = self.probe();
        now.act(p, a);
        let mut best = (now.score(p, &w) + now.prospects(p) + 0.5, None);
        for &(_, b) in all.iter().filter(|x| has(x.1, |f| matches!(f, Fx::StackLibrary { .. }))) {
            let mut g = self.probe();
            g.act(p, b);
            let Some(h) = g.pl[p as usize].hand.iter().position(|&c| c == card).map(|h| Action::Cast(From::Hand(h), x)).filter(|&h| g.legal(p, h)) else { continue };
            g.act(p, h);
            let v = g.score(p, &w) + g.prospects(p);
            if v > best.0 { best = (v, Some(b)) }
        }
        best.1
    }
    /// Before an ability that costs no mana and counts permanents (Krenko): a spell that makes it bigger, if there is one.
    pub fn cast_first(&self, p: u8, a: Action, all: &[(f32, Action)]) -> Option<Action> {
        let Action::Ability(id, k, _) = a else { return None };
        let act = self.acts(&self.bf[self.idx(id)?]).get(k as usize)?;
        if act.cost.mv() > 0 || !matches!(act.fx.first(), Some(Fx::Token { n: Num::Count(_), .. })) { return None }
        let w = self.weights(p);
        let mut best = (0.3, None);
        for &(_, b) in all.iter().filter(|x| x.0 > 0.0 && matches!(x.1, Action::Cast(..))).take(4) {
            let both = |x: Action, y: Action| {
                let mut g = self.probe();
                g.act(p, x);
                g.legal(p, y).then(|| { g.act(p, y); g.score(p, &w) })
            };
            let (Some(first), Some(last)) = (both(b, a), both(a, b)) else { continue };
            if first - last > best.0 { best = (first - last, Some(b)) }
        }
        best.1
    }
    /// Before a creature: a permanent that does something whenever a creature enters (Wild Pair), if there is mana for both and that order is better.
    pub fn host_first(&self, p: u8, a: Action, all: &[(f32, Action)]) -> Option<Action> {
        let Action::Cast(from @ From::Hand(_), x) = a else { return None };
        let card = self.from_card(p, from)?;
        if self.depth > 0 || self.def(card).types & CREATURE == 0 { return None }
        let hosts = |b: Action| matches!(b, Action::Cast(f, _) if self.from_card(p, f).is_some_and(|c| c != card && self.def(c).types & PERMANENT != 0
            && self.def(c).r.trig.iter().any(|t| t.on == Ev::Enter && t.f.0.iter().any(|f| f.types & CREATURE != 0))));
        let w = self.weights(p);
        let then = |g: &mut Game, c: CardId, x: i32| {
            let h = g.pl[p as usize].hand.iter().position(|&k| k == c).map(|h| Action::Cast(From::Hand(h), x)).filter(|&h| g.legal(p, h));
            h.map(|h| { g.act(p, h); g.score(p, &w) })
        };
        let mut best = (0.3, None);
        for &(_, b) in all.iter().filter(|x| hosts(x.1)).take(2) {
            let Action::Cast(f, y) = b else { continue };
            let mut g = self.probe();
            g.act(p, b);
            let Some(first) = then(&mut g, card, x) else { continue };
            let mut g = self.probe();
            g.act(p, a);
            let last = if matches!(f, From::Hand(_)) { then(&mut g, self.from_card(p, f)?, y) } else { None };
            let last = last.unwrap_or_else(|| g.score(p, &w));
            if first - last > best.0 { best = (first - last, Some(b)) }
        }
        best.1
    }
    /// Creatures sacrificed for the mana that a card still needs (Skirk Prospector): the first sacrifice, if that is
    /// worth more than the play `best`.
    pub fn burst(&self, p: u8, best: Action) -> Option<Action> {
        if self.depth > 0 || self.playout || self.searches(p) { return None }
        let ritual = |a: &Act| !a.tap && a.cost.mv() == 0 && matches!(a.fx.first(), Some(Fx::AddMana { .. }));
        // (source, ability, itself): the others first, it last
        let mut outs: Vec<(u32, u8, bool)> = self.bf.iter().filter(|m| m.ctrl == p && !m.blank)
            .flat_map(|m| self.acts(m).iter().enumerate().filter(|(_, a)| (a.sac || a.sac_f.is_some()) && ritual(a)).map(|(k, a)| (m.id, k as u8, a.sac)).collect::<Vec<_>>()).collect();
        if outs.is_empty() { return None }
        outs.sort_by_key(|o| o.2);
        let next = |g: &Game| outs.iter().find_map(|&(id, k, own)| {
            let a = g.acts(&g.bf[g.idx(id)?]).get(k as usize)?.clone();
            let x = if own { 0 } else { *g.fodder(p, a.sac_f.as_ref()?, id).first()? as i32 };
            let a = Action::Ability(id, k, x);
            g.legal(p, a).then_some(a)
        });
        let first = next(self)?;
        let w = self.weights(p);
        let mut now = self.probe();
        if best != Action::Pass { now.act(p, best) }
        let mut top = now.score(p, &w) + now.prospects(p) + 0.5;
        let mut found = None;
        let q = &self.pl[p as usize];
        let mut seen: Vec<CardId> = vec![];
        for f in (0..q.hand.len()).map(From::Hand).chain([From::Cmd, From::Partner]) {
            let Some(c) = self.from_card(p, f) else { continue };
            let d = self.def(c);
            let a = Action::Cast(f, 0);
            if seen.contains(&c) || d.types & PERMANENT == 0 || d.types & LAND != 0 || d.cost.x > 0 || self.legal(p, a) { continue }
            seen.push(c);
            let mut g = self.probe();
            for _ in 0..6 {
                let Some(s) = next(&g) else { break };
                g.act(p, s);
                if g.over || !g.pl[p as usize].alive { break }
                if !g.legal(p, a) { continue }
                g.act(p, a);
                let v = g.score(p, &w) + g.prospects(p);
                if v > top { top = v; found = Some(first) }
                break;
            }
        }
        found
    }
    /// Everything sacrificed at once for damage: a creature at a time is never worth it, a player's last points of life are.
    /// Which opponents fall one after the other, and in what order, if `judge` likes the end better than `base`.
    pub fn volley(&self, p: u8, base: f32, judge: &dyn Fn(&mut Game) -> f32) -> Option<Vec<u8>> {
        if self.depth > 0 || self.bf.len() > 150 { return None }
        let (outs, most) = self.outlets(p);
        if outs.is_empty() { return None }
        let mut opps: Vec<u8> = self.opps(p).into_iter().filter(|&q| self.pl[q as usize].life <= most && !self.veiled(q) && !self.has(q, |r| r.player_hexproof || r.cant_lose)).collect();
        if opps.is_empty() { return None }
        opps.sort_by_key(|&q| self.pl[q as usize].life);
        let mut best = (base + 0.5, None);
        for first in 0..opps.len() {
            let mut order = opps.clone();
            let q = order.remove(first);
            order.insert(0, q);
            let mut g = self.probe();
            for k in 0..order.len() {
                if !g.volley_on(p, order[k], &outs) { break }
                let v = if g.over { g.score(p, &self.weights(p)) } else { let mut h = g.probe(); judge(&mut h) };
                if v > best.0 { best = (v, Some(order[..=k].to_vec())) }
                if g.over { break }
            }
        }
        best.1
    }
    /// Abilities that sacrifice creatures for nothing else, as often as one likes, where each does damage by itself or by what watches creatures
    /// die: (minus the damage, permanent, ability), and about how much there is in all.
    pub fn outlets(&self, p: u8) -> (Vec<(i32, u32, u8)>, i32) {
        let hits = |f: &Fx| match f { Fx::Damage { n: Num::Lit(n), to: Sel::AnyTarget | Sel::Opps, .. } | Fx::HitPlayer { n: Num::Lit(n), .. } | Fx::LoseLife { n: Num::Lit(n), who: Sel::Opps } => *n, _ => 0 };
        let mine = || self.bf.iter().filter(|m| m.ctrl == p && !m.blank);
        if !mine().any(|m| self.acts(m).iter().any(|a| a.sac_f.is_some() && !a.tap && a.cost.mv() == 0)) { return (vec![], 0) }
        let each: i32 = mine().map(|m| self.def(m.card).r.trig.iter().filter(|t| matches!(t.on, Ev::Die | Ev::Grave)).map(|t| t.fx.iter().map(hits).sum::<i32>()).sum::<i32>()).sum();
        let mut outs: Vec<(i32, u32, u8)> = vec![];
        let mut most = 0;
        for m in mine() {
            for (k, a) in self.acts(m).iter().enumerate() {
                let n = a.fx.iter().map(hits).sum::<i32>();
                if a.tap || a.sorcery || a.fights() || a.cost.mv() > 0 || a.sac_f.is_none() || a.sac_bounce || n + each == 0 || matches!(a.fx.first(), Some(Fx::Regenerate { .. })) { continue }
                let f = a.sac_f.as_ref().unwrap();
                // (a creature can go itself, last; Goblin Bombardment can't)
                let left = self.fodder(p, f, m.id).len() as i32 + self.idx(m.id).is_some_and(|i| self.fits_at(&f.f, i, p, m.id)) as i32;
                most = most.max(left * (n + each) * self.strength(p));
                outs.push((-n, m.id, k as u8));
            }
        }
        outs.sort();
        (outs, most)
    }
    /// Sacrifices for damage until q is out; false if that isn't enough.
    fn volley_on(&mut self, p: u8, q: u8, outs: &[(i32, u32, u8)]) -> bool {
        for _ in 0..200 {
            if self.over || !self.pl[q as usize].alive { return true }
            if !self.pl[p as usize].alive { return false }
            let next = outs.iter().find_map(|&(_, id, k)| {
                let a = self.act_at(self.idx(id)?, k)?;
                let x = *self.fodder(p, a.sac_f.as_ref()?, id).iter().find(|&&x| !outs.iter().any(|o| o.1 == x)).or(self.fodder(p, a.sac_f.as_ref()?, id).first())?;
                let a = Action::Ability(id, k, x as i32);
                self.legal(p, a).then_some(a)
            }).or_else(|| {
                // the source itself, last
                let &(_, id, _) = outs.first()?;
                let i = self.idx(id)?;
                (0..self.acts(&self.bf[i]).len()).map(|k| Action::Ability(id, k as u8, 0)).find(|&a| { let Action::Ability(_, k, _) = a else { return false }; let x = &self.acts(&self.bf[i])[k as usize]; x.sac && !x.tap && x.cost.mv() == 0 && self.legal(p, a) })
            });
            let Some(a) = next else { return false };
            self.volley_at = Some((p, q));
            self.act(p, a);
            self.settle();
            self.volley_at = None;
        }
        false
    }
    /// The volley on the players that `volley` named.
    pub fn fire(&mut self, p: u8, at: &[u8]) {
        let (outs, _) = self.outlets(p);
        say!(self, "  {} sacrifices everything it takes for damage", self.name(p));
        for &q in at { if !self.volley_on(p, q, &outs) { return } }
    }
    /// The cards that p could cast right now, one of them.
    pub fn castable(&self, p: u8) -> Vec<CardId> {
        let q = &self.pl[p as usize];
        let from = (0..q.hand.len()).map(From::Hand).chain([From::Cmd, From::Partner]).chain((0..q.exile.len()).map(From::Exile));
        from.filter_map(|f| self.from_card(p, f).filter(|&c| self.def(c).types & LAND == 0 && self.can_pay(p, &self.spell_cost(p, c, f, self.def(c).plain_x()), Some(&self.card_view(c, p)), 0))).collect()
    }
    /// An attack that kills these opponents, the first as surely as possible, even if each of their creatures blocks one of the strongest it can
    /// block; and the attackers that it doesn't need. None: not all of them.
    fn kills_each(&self, mine: &[usize], of: &[u8]) -> Option<(Vec<(u32, u8)>, Vec<usize>)> {
        let hit = |i: usize| hits_for(&self.bf[i]) * self.strength(self.bf[i].ctrl) * if self.bf[i].kw & DOUBLE != 0 { 2 } else { 1 };
        let mut left: Vec<usize> = mine.iter().copied().filter(|&i| hits_for(&self.bf[i]) > 0).collect();
        if left.iter().map(|&i| hit(i)).sum::<i32>() < of.iter().map(|&q| self.pl[q as usize].life).sum() { return None }
        left.sort_by_key(|&i| -hits_for(&self.bf[i]));
        let mut out = vec![];
        for &q in of {
            let blk: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.can_block(&self.bf[i], 0)).collect();
            let mut life = self.pl[q as usize].life;
            // which of them each attacker sent there can be blocked by, and by which it is now (creatures without reach are no blockers for a flyer)
            let mut can: Vec<Vec<usize>> = vec![];
            let mut by: Vec<Option<usize>> = vec![None; blk.len()];
            left.retain(|&i| {
                if life <= 0 { return true }
                out.push((self.bf[i].id, q));
                can.push((0..blk.len()).filter(|&b| self.may_block(&self.bf[blk[b]], &self.bf[i])).collect());
                if !Self::room(can.len() - 1, &can, &mut by, &mut vec![false; blk.len()]) { life -= hit(i) }
                false
            });
            if life > 0 { return None }
        }
        Some((out, left))
    }
    /// Finds a blocker for attacker a, others changing theirs if need be. (The strongest attackers come first, so what is left over is the least that comes through.)
    fn room(a: usize, can: &[Vec<usize>], by: &mut [Option<usize>], seen: &mut [bool]) -> bool {
        for &b in &can[a] {
            if std::mem::replace(&mut seen[b], true) { continue }
            if by[b].is_none_or(|o| Self::room(o, can, by, seen)) { by[b] = Some(a); return true }
        }
        false
    }
    /// The same for every opponent.
    pub fn kills_all(&self, mine: &[usize], opps: &[u8]) -> Option<Vec<(u32, u8)>> {
        let (mut out, left) = self.kills_each(mine, opps)?;
        // nobody is left to attack back: the rest makes sure
        for (k, &i) in left.iter().enumerate() { out.push((self.bf[i].id, opps[k % opps.len()])) }
        Some(out)
    }
    /// Two of three opponents, or the biggest threat alone: as many as an army can kill for sure in one attack. What isn't needed stays home, or attacks
    /// where nothing can happen to it (`safe`).
    pub(crate) fn kills_some(&self, mine: &[usize], opps: &[u8], safe: &dyn Fn(usize, u8) -> bool) -> Vec<Vec<(u32, u8)>> {
        let mut order: Vec<(f32, u8)> = opps.iter().map(|&q| (-self.threat(self.active, q), q)).collect();
        order.sort_by(|a, b| a.0.total_cmp(&b.0));
        let o: Vec<u8> = order.into_iter().map(|x| x.1).collect();
        let sets: Vec<Vec<u8>> = if o.len() > 2 { vec![vec![o[0], o[1]], vec![o[0], o[2]], vec![o[1], o[2]], vec![o[0]]] } else { vec![vec![o[0]]] };
        let mut res = vec![];
        for of in sets {
            if of.len() == 1 && !res.is_empty() { break }
            let Some((out, left)) = self.kills_each(mine, &of) else { continue };
            // the rest makes sure, or goes for the others too
            let with = |to: Vec<u8>| out.iter().copied().chain(left.iter().filter_map(|&i| to.iter().find(|&&q| safe(i, q)).map(|&q| (self.bf[i].id, q)))).collect::<Vec<_>>();
            res.push(with(of.clone()));
            res.push(with(o.iter().copied().filter(|q| !of.contains(q)).chain(of.iter().copied()).collect()));
        }
        res
    }
    pub(super) fn names(&self, cards: &[CardId]) -> String {
        cards.iter().map(|&c| self.def(c).name.as_str()).collect::<Vec<_>>().join(", ")
    }
    /// One of each kind of p's matching permanents, the least valuable first.
    fn kinds(&self, p: u8, f: &Filter, me: u32, most: usize) -> Vec<u32> {
        let mut v: Vec<(f32, CardId, i32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.fits_at(f, i, p, me))
            .map(|i| (self.perm_value(i), self.bf[i].card, self.bf[i].counters, self.bf[i].id)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.3.cmp(&b.3)));
        let mut seen: Vec<(CardId, i32)> = vec![];
        v.retain(|x| !seen.contains(&(x.1, x.2)) && { seen.push((x.1, x.2)); true });
        if v.len() > most { v.drain(1..=v.len() - most); }
        v.into_iter().map(|x| x.3).collect()
    }
    /// The library's different matching cards.
    pub(super) fn found(&self, p: u8, f: &Filter) -> Vec<CardId> {
        let mut v = self.pl[p as usize].library.clone();
        v.sort();
        v.dedup();
        v.retain(|&c| self.fits(f, &self.card_view(c, p), p, 0));
        v
    }
    /// `far_choice` for whoever decides. (The person's hint takes the quick look: playouts would use up the game's own random numbers.)
    pub(super) fn quickest(&self, n: usize, quick: &dyn Fn(&Game, usize) -> f32) -> usize {
        (0..n).map(|k| (quick(self, k), k)).fold((f32::MIN, 0), |b, x| if x.0 > b.0 { x } else { b }).1
    }
    pub(super) fn take_out(&mut self, p: u8, card: CardId) {
        let l = &mut self.pl[p as usize].library;
        let k = l.iter().position(|&x| x == card).unwrap();
        l.remove(k);
    }

    pub(super) fn apply_wort(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::Blight { then } => {
                let f = creatures();
                let ids = self.or_all(me, self.kinds(me, f, 0, 6), |i| self.bf[i].ctrl == me && self.bf[i].types & CREATURE != 0);
                let (src, that) = (c.src, c.that);
                let go = |g: &mut Game, k: usize| if let Some(i) = k.checked_sub(1).and_then(|k| g.idx(ids[k])) {
                    say!(g, "    blights {}", g.def(g.bf[i].card).name);
                    g.add_counters(i, -1);
                    g.run(then, &mut Ctx { that, ..g.ctx(me, src) });
                };
                let title = self.titled(me, || format!("Put a -1/-1 counter on which of your creatures? For it: {}", self.words(then)));
                let k = self.ask_each(me, &title, Some(src.card), ids.len() + 1, |_, k| or_none(k.checked_sub(1).map(|k| Pick::Perm(ids[k]))), go);
                go(self, k);
            }
            Fx::BlightCopy => {
                let f = creatures();
                let few = self.kinds(me, f, 0, 7);
                let n = few.len() + 1;
                let ids = self.or_all(me, few, |i| self.bf[i].ctrl == me && self.bf[i].types & CREATURE != 0);
                let at = self.idx(c.src.id).and_then(|i| self.bf[i].attacking).or(Some(c.that));
                let go = |g: &mut Game, k: usize| if let Some(i) = k.checked_sub(1).and_then(|k| g.idx(ids[k])) {
                    say!(g, "    blights {}", g.def(g.bf[i].card).name);
                    g.add_counters(i, -1);
                    g.copy_token(ids[k - 1], me, 1, false, at, Some(How::Sacrifice));
                };
                let k = self.ask_by(me, "Put a -1/-1 counter on which of your creatures, to copy it?", Some(c.src.card), ids.len() + 1, |_, k| or_none(k.checked_sub(1).map(|k| Pick::Perm(ids[k]))), |g| g.try_fight(me, n, go));
                go(self, k);
            }
            Fx::StackLibrary { f, max, plans, then } => {
                let all = self.found(me, f);
                let max = max.unwrap_or(usize::MAX);
                let mut opts: Vec<Vec<CardId>> = vec![];
                if plans.is_empty() { opts.extend(all.iter().map(|&c| vec![c])) }
                for plan in plans {
                    let mut o: Vec<CardId> = vec![];
                    for entry in plan.iter().chain(then) {
                        let one = entry.split(" / ").filter_map(|n| self.db.index.get(n)).find(|c| all.contains(c) && !o.contains(c));
                        if let (Some(&c), true) = (one, o.len() < max) { o.push(c) }
                    }
                    if !opts.contains(&o) { opts.push(o) }
                }
                // finding nothing leaves whatever comes
                opts.push(vec![]);
                if self.is_human(me) {
                    let v = self.choose_cards(me, "Put which cards on top of your library? (the first one on top)", Some(c.src.card), &all, 0, max, |g| opts[g.quickest(opts.len(), &|g, k| g.stacked_score(me, &opts[k]))].clone());
                    return self.stack_top(me, &v);
                }
                let heads: Vec<Option<CardId>> = opts.iter().map(|o| o.first().copied()).collect();
                let sure = self.winning_find(me, &heads, &|g, k| g.stack_top(me, &opts[k]));
                let k = sure.unwrap_or_else(|| self.far_choice(me, opts.len(), &|g, k| g.stacked_score(me, &opts[k]), &|g, k| g.stack_top(me, &opts[k])));
                if self.log.is_some() { say!(self, "    {} puts on top: {}", self.name(me), if opts[k].is_empty() { "nothing".into() } else { self.names(&opts[k]) }) }
                self.stack_top(me, &opts[k]);
            }
            Fx::Seek { f } => {
                let all = self.found(me, f);
                let quick = |g: &Game, k: usize| if g.depth > 0 || g.playout { g.want(me, all[k]) + g.combo_gain(me, all[k]) } else { g.card_gain(me, all[k]) };
                let k = if self.is_human(me) { self.choose_card(me, "Put which card from your library into your hand?", Some(c.src.card), true, &all, |g| Some(g.quickest(all.len(), &quick))).unwrap_or(all.len()) } else {
                    let go = |g: &mut Game, k: usize| {
                        g.take_out(me, all[k]);
                        g.shuffle_library(me);
                        g.pl[me as usize].hand.push(all[k]);
                    };
                    let heads: Vec<Option<CardId>> = all.iter().map(|&c| Some(c)).collect();
                    let sure = self.winning_find(me, &heads, &go);
                    sure.unwrap_or_else(|| self.far_choice(me, all.len(), &quick, &go))
                };
                if let Some(&card) = all.get(k) {
                    say!(self, "    finds {}", self.def(card).name);
                    self.take_out(me, card);
                    self.pl[me as usize].hand.push(card);
                }
                self.shuffle_library(me);
            }
            Fx::RevealTake { n, f, to } => {
                let cards: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                if self.log.is_some() { say!(self, "    reveals {}", self.names(&cards)) }
                let (mut good, rest): (Vec<CardId>, Vec<CardId>) = cards.into_iter().partition(|&k| self.fits(f, &self.card_view(k, me), me, 0));
                self.to_bottom(me, rest);
                if *to == To::Hand { self.pl[me as usize].hand.extend(good); return }
                // they enter together: what watches others enter must see them all
                good.sort_by_key(|&k| !self.def(k).r.trig.iter().any(|t| t.on == Ev::Enter));
                for k in good { self.place = Some(Place::Library); self.enter(k, me, me, 0, false, false, None); }
            }
            Fx::BottomDig => {
                let l = &mut self.pl[me as usize].library;
                if l.is_empty() { return }
                let known = l.len() - 1;
                // a trial doesn't know the bottom card
                if self.hidden { let k = self.rng.below(known.max(1)); l.swap(0, k) }
                let card = l.remove(0);
                say!(self, "    {} from the bottom", self.def(card).name);
                let power = self.idx(c.src.id).map_or(c.src.p, |i| self.bf[i].p);
                let v = self.card_view(card, me);
                if v.types & CREATURE != 0 && v.p <= power {
                    // it enters from the graveyard, or from exile if that is where it went (rulings)
                    self.place = Some(if self.law & NO_GRAVEYARD != 0 { Place::Exile } else { Place::Graveyard });
                    self.enter(card, me, me, 0, false, false, None);
                } else { self.to_gy(me, card) }
            }
            Fx::Regenerate { f } => {
                let all = |g: &Game| (0..g.bf.len()).filter(|&i| g.targetable(i, me) && g.fits_at(f, i, me, c.src.id)).collect();
                let best = self.choose_perm(me, "Regenerate which creature?", Some(c.src.card), false, all, |g| {
                    let fighting = |m: &Perm| g.fights.iter().any(|x| x.0 == m.id || x.1.contains(&m.id));
                    (0..g.bf.len()).filter(|&i| {
                        let m = &g.bf[i];
                        m.ctrl == me && m.shield == 0 && m.kw & INDESTRUCTIBLE == 0 && g.targetable(i, me) && g.fits_at(f, i, me, c.src.id) && if g.dying.is_empty() { fighting(m) } else { g.dying.contains(&m.id) }
                    }).max_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)))
                });
                match best {
                    Some(i) => {
                        say!(self, "    a regeneration shield for {}", self.def(self.bf[i].card).name);
                        self.bf[i].shield += 1;
                    }
                    None => self.pl[me as usize].no_target = true,
                }
            }
            Fx::Champion { f } => {
                let src = c.src.id;
                if self.idx(src).is_none() { return }
                let ids: Vec<u32> = self.kinds(me, f, src, 6).into_iter().filter(|&x| x != src).collect();
                let ids = self.or_all(me, ids, |i| self.bf[i].ctrl == me && self.bf[i].id != src && self.fits_at(f, i, me, src));
                let go = |g: &mut Game, k: usize| match (ids.get(k).and_then(|&x| g.idx(x)), g.idx(src)) {
                    (Some(i), Some(s)) => {
                        let m = &g.bf[i];
                        let (card, owner) = (m.real(), m.owner);
                        let back = !m.copy && !g.def(card).token && !g.is_commander(m) && !g.uproots(m, card);
                        say!(g, "    champions {}", g.def(g.bf[i].card).name);
                        // it doesn't go to exile for good: whatever leaves brings it back
                        if back { g.bf[s].exiled.push((card, owner)) }
                        g.leave(i, if back { How::ExileUntil } else { How::Exile });
                    }
                    (_, Some(s)) => {
                        say!(g, "    nothing to champion: sacrificed");
                        g.leave(s, How::Sacrifice)
                    }
                    _ => {}
                };
                let k = self.ask_each(me, "Champion which creature?", Some(c.src.card), ids.len() + 1, |_, k| ids.get(k).map_or_else(|| Pick::Text("None: sacrifice it".into()), |&x| Pick::Perm(x)), go);
                go(self, k);
            }
            Fx::Mirror => {
                let f = copied();
                let mut ids = self.kinds(me, f, 0, 9);
                ids.reverse();
                ids.retain(|&id| self.targetable(self.idx(id).unwrap(), me));
                let ids = self.or_all(me, ids, |i| self.bf[i].ctrl == me && self.targetable(i, me) && self.fits_at(f, i, me, 0));
                if ids.is_empty() { self.pl[me as usize].no_target = true; return }
                let go = |g: &mut Game, k: usize| g.copy_token(ids[k], me, 1, true, None, Some(How::Sacrifice));
                let k = self.ask_each(me, "Copy which creature?", Some(c.src.card), ids.len(), |_, k| Pick::Perm(ids[k]), go);
                go(self, k);
            }
            Fx::SwarmCopy => {
                let blockers = self.bf.iter().filter(|m| m.ctrl != me && m.types & CREATURE != 0).count() as i32;
                let life: i32 = self.opps(me).iter().map(|&q| (self.pl[q as usize].life + 1) / 2).sum();
                let room = 150 - self.bf.iter().filter(|m| m.ctrl == me).count() as i32;
                let n = (blockers + life + 5).min(120).min(room).max(1);
                let from = self.next_id;
                self.copy_token(c.src.id, me, n, true, None, Some(How::Sacrifice));
                // each was tapped to make the next one
                let last = self.bf.iter().filter(|m| m.ctrl == me && m.id >= from).map(|m| m.id).max().unwrap_or(0);
                for m in &mut self.bf { if m.id == c.src.id || m.ctrl == me && m.id >= from && m.id != last && m.card == c.src.card { m.tapped = true } }
            }
            Fx::Fetch { f } => {
                // --- tally ("mana value X or less")
                let f = &*f.at(c.x);
                let mut all: Vec<(f32, CardId)> = self.found(me, f).into_iter().map(|k| (self.def(k).mv as f32 + 0.5 * self.def(k).engine + 3.0 * self.combo_gain(me, k), k)).collect();
                all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
                if !self.is_human(me) { all.truncate(if self.quest.is_some() { usize::MAX } else if self.depth > 0 { 5 } else { 16 }) }
                let go = |g: &mut Game, k: usize| if let Some(&(_, card)) = all.get(k) {
                    g.take_out(me, card);
                    g.shuffle_library(me);
                    say!(g, "    finds {}", g.def(card).name);
                    g.place = Some(Place::Library);
                    g.enter(card, me, me, 0, false, false, None);
                };
                let heads: Vec<Option<CardId>> = all.iter().map(|x| Some(x.1)).collect();
                let sure = self.winning_find(me, &heads, &go);
                let k = if let Some(k) = sure { k } else { self.ask_each(me, "Put which card from your library onto the battlefield?", Some(c.src.card), all.len(), |_, k| Pick::Card(all[k].1), go) };
                if all.is_empty() { self.shuffle_library(me) } else { go(self, k) }
            }
            Fx::HitPlayer { n, loss } => {
                let n = self.num(n, c);
                let of: Vec<u8> = self.opps(me).into_iter().filter(|&q| !self.has(q, |r| r.player_hexproof) && self.volley_at.is_none_or(|v| v == (me, q))).chain(self.is_human(me).then_some(me)).collect();
                let title = self.titled(me, || if *loss { format!("Which player loses {n} life?") } else { format!("Deal {n} damage to which player?") });
                // --- axonil (Bolt Bend has chosen)
                let given = self.force.filter(|t| t & PLAYER != 0).map(|t| (t & !PLAYER) as u8);
                let best = if given.is_some() { given } else { self.choose_player(me, &title, Some(c.src.card), &of, |g| {
                    let w = g.weights(me);
                    let worth = |q: u8| {
                        let l = g.pl[q as usize].life;
                        let v = if l <= n && !g.has(q, |r| r.cant_lose) { 1000.0 } else { 0.0 };
                        v + w[q as usize] * (100.0 / (l.max(1) as f32).sqrt())
                    };
                    of.iter().copied().max_by(|&a, &b| worth(a).total_cmp(&worth(b)))
                }) };
                match best {
                    Some(q) => {
                        say!(self, "    {n} {} {}", if *loss { "life lost by" } else { "damage to" }, self.name(q));
                        if *loss { self.lose_life(q, n) } else { let from = c.src; self.dmg_player(q, n, &from, false) }
                    }
                    None => self.pl[me as usize].no_target = true,
                }
            }
            Fx::Endless { targeted } => for q in self.opps(me) {
                if *targeted && self.has(q, |r| r.player_hexproof) { continue }
                let n = self.pl[q as usize].life.max(0) + 20;
                say!(self, "    {n} or more damage to {}", self.name(q));
                let from = c.src;
                self.dmg_player(q, n, &from, false);
            },
            Fx::DamageBlocked { n } => {
                let n = self.num(n, c);
                let at = self.fights.iter().find(|f| f.1.contains(&c.src.id)).and_then(|f| self.idx(f.0)).filter(|&i| self.targetable(i, me));
                match at.and_then(|i| self.targeted(i, me)) {
                    Some(i) => { let from = c.src; self.dmg_perm(i, n, &from) }
                    None => self.pl[me as usize].no_target = true,
                }
            }
            Fx::ProtectionFrom { f, color } => {
                let mask = mask_of(color);
                // one that fights something of that colour
                let all = |g: &Game| (0..g.bf.len()).filter(|&i| g.targetable(i, me) && g.fits_at(f, i, me, c.src.id)).collect();
                let title = self.titled(me, || format!("Which creature gets protection from {}?", COLOUR_NAMES[mask.trailing_zeros().min(5) as usize].to_lowercase()));
                let best = self.choose_perm(me, &title, Some(c.src.card), false, all, |g| {
                    let foe = |id: u32| g.idx(id).is_some_and(|i| g.def(g.bf[i].card).colors & mask != 0);
                    (0..g.bf.len()).filter(|&i| {
                        let m = &g.bf[i];
                        m.ctrl == me && m.tprot & mask == 0 && g.fits_at(f, i, me, c.src.id) && g.fights.iter().any(|x| x.0 == m.id && x.1.iter().any(|&b| foe(b)) || x.1.contains(&m.id) && foe(x.0))
                    }).max_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)))
                });
                match best { Some(i) => self.bf[i].tprot |= mask, None => self.pl[me as usize].no_target = true }
            }
            Fx::MayPay { cost, fx } => {
                if !self.can_pay(me, cost, None, 0) { return }
                // (X and the amount, too: a spell that is copied has them)
                let (src, it, that, x, n) = (c.src, c.it, c.that, c.x, c.n);
                let go = |g: &mut Game, k: usize| if k == 1 {
                    g.pay(me, cost, None, 0);
                    g.run(fx, &mut Ctx { it, that, x, n, ..g.ctx(me, src) });
                };
                let title = self.titled(me, || format!("Pay {} for: {}?", cost_text(cost), self.words_on(fx, &src, &it)));
                // --- named7 (Roar of Resistance: no trial sees the fight that comes after it)
                if let ([Fx::Pump { to: to @ Sel::Each(_), .. }], Phase::Combat) = (&fx[..], self.phase) {
                    let n = self.sel_perms(None, to, c).len();
                    if n == 0 && !self.is_human(me) { return }
                    let free = |g: &Game| !(0..g.pl[me as usize].hand.len()).any(|k| g.legal(me, Action::Cast(From::Hand(k), 0)));
                    let k = self.choose_may(me, &title, Some(src.card), |g| n > 1 || free(g)) as usize;
                    return go(self, k);
                }
                let k = self.ask_each(me, &title, Some(src.card), 2, |_, k| no_yes(k), go);
                go(self, k);
            }
            Fx::Entomb => {
                // the most wanted ones; with the other mode of the spell, those that it returns first
                let both = c.x & 2 != 0;
                let score = |g: &Game, k: CardId| {
                    let d = g.def(k);
                    g.want(me, k) + g.combo_gain(me, k) + if d.gy { 2.0 } else { 0.0 } + if both && d.types & CREATURE != 0 && d.mv <= 4 { 6.0 + d.engine } else { 0.0 }
                };
                let lands = self.is_human(me);
                let mut all: Vec<(f32, CardId)> = self.found(me, &Filter::default()).into_iter().filter(|&k| lands || self.def(k).types & LAND == 0).map(|k| (score(self, k), k)).collect();
                all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
                if !self.is_human(me) { all.truncate(if self.depth > 0 { 5 } else { 14 }) }
                let back = self.def(c.src.card).r.spree.get(1).filter(|_| both).map(|s| &s.fx);
                let go = |g: &mut Game, k: usize| if let Some(&(_, card)) = all.get(k) {
                    g.take_out(me, card);
                    g.shuffle_library(me);
                    say!(g, "    {} into the graveyard", g.def(card).name);
                    g.to_gy(me, card);
                };
                let src = c.src;
                let k = self.ask_each(me, "Put which card from your library into your graveyard?", Some(src.card), all.len(), |_, k| Pick::Card(all[k].1), |g, k| { go(g, k); if let Some(fx) = back { let mut c = g.ctx(me, src); g.run(fx, &mut c) } });
                go(self, k);
            }
            Fx::ReturnTotal { f, n, mv } => {
                let mut cards: Vec<CardId> = self.pl[me as usize].gy.iter().copied().filter(|&k| self.def(k).mv <= *mv && self.fits(f, &self.card_view(k, me), me, 0)).collect();
                cards.sort_by_key(|&k| (-self.def(k).mv, k));
                if self.is_human(me) {
                    // one after the other, within the total
                    let (mut o, mut left): (Vec<CardId>, i32) = (vec![], *mv);
                    for _ in 0..*n {
                        let title = format!("Return which card to the battlefield? (total mana value {left} or less)");
                        let Some(k) = self.choose_seen(me, &title, Some(c.src.card), true, &cards, |g, k| g.def(k).mv <= left, |g| (0..cards.len()).find(|&k| g.def(cards[k]).mv <= left)) else { break };
                        left -= self.def(cards[k]).mv;
                        o.push(cards.remove(k));
                    }
                    for card in &o {
                        let gy = &mut self.pl[me as usize].gy;
                        let i = gy.iter().position(|x| x == card).unwrap();
                        gy.remove(i);
                    }
                    for card in o {
                        say!(self, "    {} returns", self.def(card).name);
                        self.place = Some(Place::Graveyard);
                        self.enter(card, me, me, 0, false, false, None);
                    }
                    return;
                }
                let mut opts: Vec<Vec<CardId>> = vec![];
                for (i, &a) in cards.iter().enumerate() {
                    if *n > 1 { for &b in &cards[i + 1..] { if self.def(a).mv + self.def(b).mv <= *mv { opts.push(vec![a, b]) } } }
                    opts.push(vec![a]);
                }
                let worth = |o: &Vec<CardId>| o.iter().map(|&k| self.def(k).mv as f32 + self.def(k).engine + 3.0 * self.combo_gain(me, k)).sum::<f32>();
                opts.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
                opts.dedup();
                opts.truncate(if self.depth > 0 { 4 } else { 14 });
                let go = |g: &mut Game, k: usize| if let Some(o) = opts.get(k) {
                    for card in o {
                        let gy = &mut g.pl[me as usize].gy;
                        let i = gy.iter().position(|x| x == card).unwrap();
                        gy.remove(i);
                    }
                    for &card in o {
                        say!(g, "    {} returns", g.def(card).name);
                        g.place = Some(Place::Graveyard);
                        g.enter(card, me, me, 0, false, false, None);
                    }
                };
                let k = self.try_each(me, opts.len(), go);
                go(self, k);
            }
            Fx::Kinship { fx } => {
                if self.hidden && !self.top_known(me) { self.top_unknown(me) }
                let Some(&top) = self.pl[me as usize].library.last() else { return };
                self.pl[me as usize].known_top = true;
                // (by the names of the types too: one that no filter mentions has no bit)
                let (a, b) = (self.def(top), self.def(c.src.card));
                if a.subs & c.src.subs & !self.db.other_types == 0 && !a.kinds.iter().any(|t| b.kinds.contains(t)) { return }
                let src = c.src;
                let go = |g: &mut Game, k: usize| if k == 1 {
                    say!(g, "    reveals {}", g.def(top).name);
                    g.run(fx, &mut g.ctx(me, src));
                };
                let title = self.titled(me, || format!("Reveal {} for: {}?", self.def(top).name, self.words(fx)));
                let k = self.ask_each(me, &title, Some(src.card), 2, |_, k| no_yes(k), go);
                go(self, k);
            }
            _ => unreachable!(),
        }
    }
}
