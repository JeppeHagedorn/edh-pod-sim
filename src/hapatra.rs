//! -1/-1 counters and what comes with them: who put them, wither, undying, blight, poison, counters taken off and moved; also fights,
//! artifacts that are shut down (Collector Ouphe), Autumn's Veil, and the loops of this kind of deck. A child module of game.rs.
use super::*;
use crate::say;

/// More tokens than this don't change a game (an endless loop could make any number).
const PLENTY: i32 = 40;
/// Sacrifices looked at in one chain: more than a library allows.
const CHAIN: usize = 90;
/// The same for Scurry Oak's loop.
const OAK: [i32; 6] = [90, 60, 40, 25, 12, 5];

impl Game {
    // ---- counters
    /// `by` puts n -1/-1 counters on permanent i.
    pub fn put_minus(&mut self, i: usize, n: i32, by: u8) {
        if n <= 0 { return }
        // --- staples (damage in combat isn't an effect)
        let n = self.swollen(i, n, self.hitting, by);
        let m = &mut self.bf[i];
        if m.counters > 0 { m.pairs += n.min(m.counters) }
        m.counters -= n;
        // --- named
        if self.any.puts { self.puts(i, n, Some(by)) }
        let m = &self.bf[i];
        if m.types & CREATURE == 0 { return }
        let v = self.view(i);
        self.emit_n(Ev::MinusPut, v, by, n);
    }
    /// The same as part of an effect: the log tells.
    fn wane(&mut self, i: usize, n: i32, by: u8) {
        say!(self, "    {n} -1/-1 on {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
        self.put_minus(i, n, by);
    }
    /// It comes back when it dies without +1/+1 counters: those are better not on it.
    pub(super) fn undying(&self, i: usize) -> bool {
        self.def(self.bf[i].card).r.trig.iter().any(|t| t.on == Ev::DieSelf && matches!(t.fx.first(), Some(Fx::ReturnDead { counters, .. }) if *counters > 0))
    }
    /// How many things of p's make a token whenever p puts a -1/-1 counter on a creature.
    fn makers(&self, p: u8) -> usize {
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::MinusPut && matches!(t.fx.first(), Some(Fx::Token { .. })))).count()
    }
    /// Another counter for creatures with -1/-1 counters: the opponents', and p's own if that makes a token and doesn't cost a real creature.
    pub(super) fn proliferate_minus(&mut self, p: u8) {
        for q in self.opps(p) { if self.pl[q as usize].poison > 0 { self.poison(q, 1) } }
        if !self.bf.iter().any(|m| m.counters < 0) { return }
        let makes = self.makers(p) > 0;
        let ids: Vec<u32> = self.bf.iter().enumerate().filter(|(i, m)| m.counters < 0 && m.types & CREATURE != 0 && (self.side(*i) != p || makes && (m.t > 1 || self.def(m.card).token))).map(|(_, m)| m.id).collect();
        for id in ids { if let Some(i) = self.idx(id) { self.put_minus(i, 1, p) } }
    }
    /// -1/-1 counters that p's permanents can use up, or that draw cards later.
    pub fn minus_worth(&self, p: u8) -> f32 {
        self.bf.iter().filter(|m| m.ctrl == p && m.counters < 0 && !m.blank).map(|m| {
            let r = &self.def(m.card).r;
            let each = if r.act.iter().any(|a| a.minus > 0) || r.mana.iter().any(|a| a.minus) { 1.0 } else if r.trig.iter().any(|t| t.on == Ev::DieSelf && matches!(t.fx.first(), Some(Fx::Draw { n: Num::ItMinus, .. }))) { 0.9 } else { 0.0 };
            each * (-m.counters).min(3) as f32
        }).sum()
    }
    pub(super) fn poison(&mut self, q: u8, n: i32) {
        // --- events
        let n = if self.any.events { self.swells(self.putter(q), q, n) } else { n };
        self.pl[q as usize].poison += n;
        // --- named
        if self.any.puts { self.puts_on(q, n) }
        say!(self, "    {} has {} poison counters", self.name(q), self.pl[q as usize].poison);
    }
    /// Those of them that can be sacrificed.
    pub(crate) fn givable(&self, p: u8) -> Vec<u32> {
        let mut v = self.creatures_of(p);
        v.retain(|&x| self.sacrificable(self.idx(x).unwrap()));
        v
    }
    pub(super) fn creatures_of(&self, p: u8) -> Vec<u32> {
        let mut v: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.bf[i].types & CREATURE != 0).map(|i| (self.perm_value(i), self.bf[i].id)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|x| x.1).collect()
    }
    /// n -1/-1 counters on one of p's creatures: the cheapest, the toughest, or the one that likes it.
    pub(super) fn blight(&mut self, p: u8, n: i32) {
        let ids = self.creatures_of(p);
        let Some(&first) = ids.first() else { return };
        let mut opt = vec![first];
        let mut add = |x: Option<u32>| if let Some(x) = x { if !opt.contains(&x) { opt.push(x) } };
        add(ids.iter().copied().max_by_key(|&x| self.bf[self.idx(x).unwrap()].t));
        add(ids.iter().copied().find(|&x| { let i = self.idx(x).unwrap(); self.undying(i) && self.bf[i].counters > 0 }));
        add(ids.iter().copied().find(|&x| self.def(self.bf[self.idx(x).unwrap()].card).r.act.iter().any(|a| a.minus > 0)));
        let mut opt = opt;
        // (what is only borrowed)
        if let Some(&x) = ids.iter().find(|&&x| self.on_loan(self.idx(x).unwrap(), p)) { if !opt.contains(&x) { opt.push(x) } }
        let opt = self.or_all(p, opt, |i| ids.contains(&self.bf[i].id));
        let title = self.titled(p, || format!("Put {} on which of your creatures?", minus(n)));
        let k = self.ask_each(p, &title, None, opt.len(), |_, k| Pick::Perm(opt[k]), |g, k| if let Some(i) = g.idx(opt[k]) { g.put_minus(i, n, p) });
        let i = self.idx(opt[k]).unwrap();
        self.wane(i, n, p);
        self.refresh();
    }

    // ---- protection, shut down artifacts, Autumn's Veil
    /// Activated abilities of artifacts don't work (Collector Ouphe).
    pub fn rod(&self) -> bool {
        self.any.rod && self.bf.iter().any(|m| !m.blank && self.def(m.card).r.null_rod)
    }
    /// Has permanent i protection from this source?
    pub(super) fn safe_from(&self, i: usize, src: &View) -> bool {
        let m = &self.bf[i];
        self.warded_off(m, src) || m.types & CREATURE != 0 && self.shuns_kind(m.ctrl, src.types) ||
        !m.blank && self.def(m.card).r.prot_from.as_ref().is_some_and(|f| self.fits(f, src, m.ctrl, m.id))
            // --- late
            || self.any.late && self.lent_prot(m).any(|f| self.fits(f, src, m.ctrl, m.id))
    }
    /// a has protection from b: b can't block it.
    pub fn shuns(&self, a: &Perm, b: &Perm) -> bool {
        !a.blank && self.def(a.card).r.prot_from.as_ref().is_some_and(|f| self.idx(b.id).is_some_and(|i| self.fits(f, &self.view(i), a.ctrl, a.id)))
            // --- late
            || self.any.late && self.lent_prot(a).any(|f| self.idx(b.id).is_some_and(|i| self.fits(f, &self.view(i), a.ctrl, a.id)))
    }
    /// p's spell is about to be countered by this card: Autumn's Veil in response?
    pub(super) fn veil_answers(&mut self, p: u8, by: CardId) -> bool {
        if self.depth > 0 || self.def(by).colors & 6 == 0 { return false }
        let Some(h) = self.protectors(p).into_iter().find(|&h| !self.def(self.pl[p as usize].hand[h]).r.veil.is_empty()) else { return false };
        if self.is_human(p) && !self.human_shields(p, by, Action::Cast(From::Hand(h), 0)) { return false }
        self.protect(p, h, 0);
        self.pl[p as usize].veiled
    }

    /// Creature cards that left a graveyard since the last look.
    pub(super) fn watch_graves(&mut self) {
        for q in 0..self.pl.len() {
            if !self.pl[q].watches_grave { continue }
            let now: Vec<CardId> = self.pl[q].gy.iter().copied().filter(|&c| self.def(c).types & CREATURE != 0).collect();
            let mut left = now.clone();
            let mut gone = None;
            for &c in &self.pl[q].grave_seen { if let Some(k) = left.iter().position(|&x| x == c) { left.swap_remove(k); } else { gone = Some(c) } }
            self.pl[q].grave_seen = now;
            if let Some(c) = gone { let v = self.card_view(c, q as u8); self.emit(Ev::LeaveGrave, v, q as u8) }
        }
    }

    // ---- the biggest threat
    pub(super) fn hunted(&self, p: u8) -> Option<u8> {
        self.hunt.filter(|h| h.0 == p && h.1 != NOBODY && self.pl[h.1 as usize].alive).map(|h| h.1)
    }
    /// Whom p's drain for n with one target is for: a player it kills, else the biggest threat. (A chain that has a plan: `hunt`.)
    fn drain_target(&self, p: u8, n: i32) -> Option<u8> {
        let low = || self.opps(p).into_iter().min_by_key(|&q| self.pl[q as usize].life);
        if self.hunt.is_some_and(|h| h.0 == p) { return self.hunted(p).or_else(low) }
        let dead: Vec<u8> = self.opps(p).into_iter().filter(|&q| self.pl[q as usize].life <= n).collect();
        // (more than one: the most dangerous of them)
        if let Some(q) = dead.into_iter().map(|q| (self.threat(p, q), q)).reduce(|a, b| if b.0 > a.0 { b } else { a }) { return Some(q.1) }
        self.biggest_threat(p)
    }
    /// How dangerous q looks to p, from what everybody can see: what is on the battlefield, how fast it would kill p, and how much of a combo is there.
    pub fn threat(&self, p: u8, q: u8) -> f32 {
        let board: f32 = (0..self.bf.len()).filter(|&i| self.side(i) == q && self.bf[i].types & LAND == 0).map(|i| self.perm_value(i)).sum();
        let hits: i32 = self.bf.iter().filter(|m| m.ctrl == q && m.types & CREATURE != 0 && m.kw & (CANT_ATTACK | MUTE) == 0)
            .map(|m| self.fells(p, m, hits_for(m).max(0) * self.strength(q) * if m.kw & DOUBLE != 0 { 2 } else { 1 })).sum();
        let there = self.pieces_of(q);
        let combo = self.deck(q).combos.iter().map(|&k| {
            let c = &self.db.combos[k];
            c.worth * (c.need.iter().map(|n| self.piece_among(q, n, &there, true).0).sum::<f32>() / c.need.len() as f32).powi(3)
        }).fold(0.0, f32::max);
        board + 20.0 * (hits as f32 / self.pl[p as usize].life.max(1) as f32).min(1.0) + combo + self.pl[q as usize].hand.len() as f32
    }
    pub fn biggest_threat(&self, p: u8) -> Option<u8> {
        self.opps(p).into_iter().map(|q| (self.threat(p, q), q)).reduce(|a, b| if b.0 > a.0 { b } else { a }).map(|x| x.1)
    }
    /// Sacrifices to y until the best moment to stop: whom the drains are for, how many, and whether everything goes in. The whole table if that is
    /// possible, else the biggest threat; a lesser player alone only when p is about to die or to lose what the chain needs.
    fn plan_chain(&self, me: u8, y: u32) -> (Option<u8>, usize, bool) {
        let w = self.weights(me);
        let there = self.opps(me).len();
        let big = self.biggest_threat(me);
        let peril = !self.dying.is_empty() || self.danger(me) >= 8.0;
        let base = self.score(me, &w);
        let mut best = (base, None, 0, false);
        for all_in in [false, true] {
            for aim in [None, big] {
                if best.0 >= 1e6 || there < 2 && aim.is_some() { break }
                let mut g = self.probe();
                g.hunt = Some((me, aim.unwrap_or(NOBODY)));
                for k in 1..=CHAIN {
                    let on = g.chain_step(me, y, all_in);
                    let left = g.opps(me).len();
                    let v = g.score(me, &w);
                    let hit = big.is_some_and(|q| !g.pl[q as usize].alive);
                    let ok = g.over || if left == there { !all_in } else { hit || peril } || all_in && there > 1 && left == 1;
                    if ok && v > best.0 + 0.01 { best = (v, aim, k, all_in) }
                    if !on { break }
                }
            }
        }
        (best.1, best.2, best.3)
    }

    // ---- loops
    /// Does a Blowfly Infestation trigger go on without end? It needs a creature with toughness 1 that was there when it triggered, and
    /// one more for the next trigger, which comes before the token that the counter makes.
    pub(super) fn spare_target(&self, p: u8, before: u32) -> bool {
        if self.makers(p) == 0 { return false }
        let small = |m: &&Perm| m.types & CREATURE != 0 && m.t == 1 && m.kw & SHROUD == 0 && m.ctrl == p && self.def(m.card).token;
        self.bf.iter().filter(small).count() >= 2 && self.bf.iter().filter(small).any(|m| m.id < before)
    }
    /// The first combo that this trigger's source starts, if all is there.
    fn loop_from(&mut self, p: u8, card: CardId) -> bool {
        let Some(k) = self.deck(p).combos.iter().copied().find(|&k| { let c = &self.db.combos[k]; c.triggered && c.need[0].cards.contains(&card) && self.combo_ready(p, k) }) else { return false };
        // (a person starts it, or not: asked once a turn)
        let title = self.titled(p, || format!("Start the loop: {}?", self.db.combos[k].name));
        if self.is_human(p) && self.choose_once(p, &title, Some(card), &[yes_no(0), yes_no(1)], |_| 0) == 1 { return false }
        let was = self.runs_itself(p, true);
        self.start_combo(p, k);
        self.runs_itself(p, was);
        true
    }
    /// One sacrifice to Yawgmoth in a chain: what goes, and what gets the counter (0: nothing).
    fn next_sacrifice(&self, p: u8, y: u32, all_in: bool) -> Option<(u32, u32)> {
        let mine = |m: &&Perm| m.ctrl == p && m.types & CREATURE != 0 && m.id != y;
        let tokens: Vec<&Perm> = self.bf.iter().filter(mine).filter(|m| self.def(m.card).token && m.until.is_none()).collect();
        let small = |m: &&&Perm| m.t == 1 && m.kw & INDESTRUCTIBLE == 0;
        let makers = self.makers(p);
        let wolf = (0..self.bf.len()).find(|&i| mine(&&self.bf[i]) && self.undying(i) && !self.def(self.bf[i].card).token);
        // (what has protection from its source can't get the counter)
        let src = self.idx(y).map(|i| self.view(i))?;
        let theirs = |deadly: bool| (0..self.bf.len()).filter(|&i| { let m = &self.bf[i]; m.ctrl != p && m.types & CREATURE != 0 && self.targetable(i, p) && !self.safe_from(i, &src) && self.ward_of(i).is_none() && self.def(m.card).r.ward_poison == 0 && self.def(m.card).r.ward_life == 0 && (!deadly || m.t == 1) })
            .max_by(|&a, &b| (self.creature_value(a)).total_cmp(&self.creature_value(b))).map(|i| self.bf[i].id);
        if let Some(i) = wolf.filter(|&i| self.bf[i].counters <= 0) {
            // it comes back; the counter pays for itself on a token that is replaced
            let to = theirs(true).or_else(|| tokens.iter().find(small).filter(|_| makers > 0).map(|m| m.id)).or_else(|| theirs(false));
            return Some((self.bf[i].id, to.unwrap_or(0)));
        }
        if all_in { return self.all_in(p, y, &tokens, wolf, theirs(true).or_else(|| theirs(false))) }
        let gone = tokens.iter().min_by_key(|m| (m.p + m.t, m.id))?;
        let other = tokens.iter().filter(|m| m.id != gone.id).find(small).map(|m| m.id);
        let to = if let Some(i) = wolf { self.bf[i].id } else if let Some(t) = theirs(true) { t } else if makers >= 2 && other.is_some() { other.unwrap() } else {
            theirs(false).or_else(|| self.bf.iter().filter(mine).find(|m| m.counters > 0 && m.t > 2).map(|m| m.id)).or(other).unwrap_or(0)
        };
        Some((gone.id, to))
    }
    /// The same when nothing has to be left: the other creatures go too, those that the chain runs on last, and the counters go wherever
    /// something survives them (each makes a new token).
    fn all_in(&self, p: u8, y: u32, tokens: &[&Perm], wolf: Option<usize>, theirs: Option<u32>) -> Option<(u32, u32)> {
        let last = |m: &Perm| self.def(m.card).r.trig.iter().any(|t| matches!(t.on, Ev::Die | Ev::MinusPut | Ev::Grave | Ev::TokenSacrificed));
        let mut own: Vec<(bool, f32, u32)> = (0..self.bf.len()).filter(|&i| { let m = &self.bf[i]; m.ctrl == p && m.types & CREATURE != 0 && m.id != y && !self.def(m.card).token })
            .map(|i| (last(&self.bf[i]), self.creature_value(i), self.bf[i].id)).collect();
        own.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let gone = tokens.iter().min_by_key(|m| (m.p + m.t, m.id)).map(|m| m.id).or_else(|| own.first().map(|x| x.2))?;
        if self.makers(p) == 0 { return Some((gone, theirs.unwrap_or(0))) }
        let src = self.idx(y).map(|i| self.view(i))?;
        let fine = |m: &&Perm| self.idx(m.id).is_some_and(|i| !self.safe_from(i, &src)) && m.id != gone && m.kw & SHROUD == 0 && m.kw & INDESTRUCTIBLE == 0;
        let mine = || self.bf.iter().filter(|m| m.ctrl == p && m.types & CREATURE != 0).filter(fine);
        let to = wolf.map(|i| self.bf[i].id).filter(|&w| w != gone).or(theirs).or_else(|| mine().filter(|m| m.t > 1).max_by_key(|m| (m.t, m.id)).map(|m| m.id))
            .or_else(|| tokens.iter().copied().filter(fine).next().map(|m| m.id)).or_else(|| own.iter().map(|x| x.2).find(|&x| x != gone));
        Some((gone, to.unwrap_or(0)))
    }
    /// p's Yawgmoth, or whatever sacrifices a creature for life, a counter and a card.
    fn sacrificer(&self, p: u8) -> Option<u32> {
        self.bf.iter().find(|m| m.ctrl == p && !m.blank && self.def(m.card).r.act.iter().any(|a| a.sac_f.is_some() && matches!(a.fx.first(), Some(Fx::Wane { .. })))).map(|m| m.id)
    }
    fn chain_step(&mut self, p: u8, y: u32, all_in: bool) -> bool {
        self.next_sacrifice(p, y, all_in).is_some_and(|(gone, to)| self.sacrifice_on(p, y, gone, to))
    }
    fn sacrifice_on(&mut self, p: u8, y: u32, gone: u32, to: u32) -> bool {
        let Some(i) = self.idx(y) else { return false };
        let k = self.def(self.bf[i].card).r.act.iter().position(|a| a.sac_f.is_some()).unwrap() as u8;
        let a = Action::Ability(y, k, gone as i32);
        if self.pl[p as usize].library.len() < 2 || !self.legal(p, a) { return false }
        self.wane_to = Some(to);
        self.act(p, a);
        self.wane_to = None;
        self.settle();
        !self.over && self.pl[p as usize].alive
    }

    // ---- effects
    /// Runs `go` for the target that is best; the opponents may answer. Is it one of our own?
    pub(super) fn aim_at(&mut self, me: u8, title: &str, about: CardId, ids: &[u32], may: bool, go: &dyn Fn(&mut Game, u32)) -> bool {
        if ids.is_empty() { return false }
        let k = self.ask_each(me, title, Some(about), ids.len() + may as usize, |_, k| or_none(ids.get(k).map(|&id| Pick::Perm(id))), |g, k| if let Some(&id) = ids.get(k) { go(g, id) });
        let Some(&id) = ids.get(k) else { return false };
        let q = self.bf[self.idx(id).unwrap()].ctrl;
        if q != me {
            self.respond_sac(q, &[id], &|g| go(g, id));
            if self.idx(id).and_then(|i| self.targeted(i, me)).is_none() { return false }
        }
        go(self, id);
        q == me
    }
    /// The likely targets for n -1/-1 counters: what works for the opponents (`side`) and is killed or hurt most, then our own cheap ones and those it helps.
    pub(super) fn wane_targets(&self, me: u8, n: i32, f: &Filter, c: &Ctx) -> Vec<u32> {
        let w = self.weights(me);
        let ok = |i: &usize| self.fits_at(f, *i, me, c.src.id) && self.targetable(*i, me) && !self.safe_from(*i, &c.src) && !c.used.contains(&self.bf[*i].id) && self.bf[*i].tprot & c.src.colors == 0;
        let all: Vec<usize> = (0..self.bf.len()).filter(ok).collect();
        let mut theirs: Vec<(f32, u32)> = all.iter().filter(|&&i| self.side(i) != me).map(|&i| {
            let v = self.creature_value(i);
            ((w[self.side(i) as usize] + 0.15) * if self.bf[i].t - self.bf[i].dmg <= n { v } else { v.min(1.4 * n as f32) }, self.bf[i].id)
        }).collect();
        theirs.sort_by(|a, b| b.0.total_cmp(&a.0));
        let mut out: Vec<u32> = theirs.into_iter().take(3).map(|x| x.1).collect();
        let mut mine: Vec<(f32, u32)> = all.iter().filter(|&&i| self.side(i) == me).map(|&i| (self.creature_value(i), self.bf[i].id)).collect();
        mine.sort_by(|a, b| a.0.total_cmp(&b.0));
        if let Some(x) = mine.first() { out.push(x.1) }
        let likes = |i: usize| self.undying(i) && self.bf[i].counters > 0 || self.def(self.bf[i].card).r.mana.iter().any(|a| a.minus) || self.def(self.bf[i].card).r.act.iter().any(|a| a.minus > 0);
        if let Some(x) = mine.iter().find(|x| likes(self.idx(x.1).unwrap())) { if !out.contains(&x.1) { out.push(x.1) } }
        if let Some(x) = mine.iter().max_by_key(|x| self.bf[self.idx(x.1).unwrap()].t) { if !out.contains(&x.1) { out.push(x.1) } }
        self.or_all(me, out, |i| ok(&i))
    }
    pub(super) fn fight(&mut self, a: u32, b: u32, p: i32, t: i32) {
        if let Some(i) = self.idx(a) { self.bf[i].tp += p; self.bf[i].tt += t }
        self.refresh();
        let (Some(i), Some(j)) = (self.idx(a), self.idx(b)) else { return };
        let (v, w) = (self.view(i), self.view(j));
        // --- named7
        if self.any.named { self.emit(Ev::Fights, v, v.ctrl); self.emit(Ev::Fights, w, w.ctrl) }
        self.dmg_perm(j, v.p, &v);
        if let Some(i) = self.idx(a) { self.dmg_perm(i, w.p, &w) }
    }
    pub(super) fn apply_hapatra(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::Wane { n, f, may } => {
                let n = self.num(n, c);
                if n <= 0 { return }
                let ids = match self.wane_to {
                    Some(id) => if self.idx(id).is_some_and(|i| !self.safe_from(i, &c.src)) { vec![id] } else { vec![] },
                    None => self.wane_targets(me, n, f, c),
                };
                if ids.is_empty() { return }
                let title = self.titled(me, || format!("Put {} on which #?", minus(n)));
                let k = self.ask_each(me, &title, Some(c.src.card), if self.wane_to.is_some() { 1 } else { ids.len() + *may as usize }, |_, k| or_none(ids.get(k).map(|&id| Pick::Perm(id))), |g, k| if let Some(i) = ids.get(k).and_then(|&id| g.idx(id)) { g.put_minus(i, n, me) });
                let Some(&id) = ids.get(k) else { return };
                c.used.push(id);
                let q = self.bf[self.idx(id).unwrap()].ctrl;
                if q != me {
                    self.respond_sac(q, &[id], &|g| if let Some(i) = g.idx(id) { g.put_minus(i, n, me) });
                    if self.idx(id).and_then(|i| self.targeted(i, me)).is_none() { return }
                }
                if let Some(i) = self.idx(id) { self.wane(i, n, me) }
            }
            Fx::BlightN { n } => { let n = self.num(n, c); self.blight(me, n) }
            Fx::ReturnDead { mine, tapped, counters } => {
                if c.it.real == NO_CARD { return }
                let card = c.it.real;
                let Some(q) = (0..self.pl.len() as u8).map(|k| (c.it.ctrl + k) % self.pl.len() as u8).find(|&q| self.pl[q as usize].gy.contains(&card)) else { return };
                let k = self.pl[q as usize].gy.iter().rposition(|&x| x == card).unwrap();
                self.pl[q as usize].gy.remove(k);
                say!(self, "    {} returns to the battlefield", self.def(card).name);
                let p = if *mine { me } else { q };
                self.place = Some(Place::Graveyard);
                let id = self.enter(card, q, p, 0, *tapped, false, None);
                if let (true, Some(i)) = (*counters != 0, self.idx(id)) { self.add_counters(i, *counters) }
                // --- blocks
                if let Some(i) = self.idx(id) { c.it = self.view(i) }
            }
            Fx::Unwane => if let Some(i) = self.idx(c.src.id) { if self.bf[i].counters < 0 { self.bf[i].counters = 0; say!(self, "    loses its -1/-1 counters") } }
            Fx::RemoveCounters { n } => {
                let w = self.weights(me);
                let title = self.titled(me, || format!("Remove up to {n} counters from which #?"));
                let mut v: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| {
                    let m = &self.bf[i];
                    self.targetable(i, me) && if m.ctrl == me { m.counters < 0 } else { m.counters > 0 || m.charge > 0 }
                }).map(|i| (self.perm_value(i) * if self.bf[i].ctrl == me { 1.0 } else { w[self.bf[i].ctrl as usize] + 0.15 }, self.bf[i].id)).collect();
                v.sort_by(|a, b| b.0.total_cmp(&a.0));
                let ids: Vec<u32> = v.into_iter().take(4).map(|x| x.1).collect();
                let ids = self.or_all(me, ids, |i| self.targetable(i, me) && (self.bf[i].counters != 0 || self.bf[i].charge > 0));
                let _ = self.aim_at(me, &title, c.src.card, &ids, true, &|g, id| if let Some(i) = g.idx(id) {
                    say!(g, "    counters off {}", g.def(g.bf[i].card).name);
                    let m = &mut g.bf[i];
                    if m.counters < 0 { m.counters = (m.counters + n).min(0) } else {
                        let k = m.counters.min(*n);
                        m.counters -= k;
                        m.charge -= (n - k).min(m.charge);
                    }
                });
            }
            Fx::CountersToCards => {
                // (what it does for us, permanent, how many)
                let mut v: Vec<(i32, u32, i32)> = vec![];
                for m in &self.bf {
                    let mine = m.ctrl == me;
                    if m.counters < 0 { v.push((if mine { 2 } else { 0 }, m.id, -m.counters)) }
                    if m.counters > 0 { v.push((if mine { if self.undying(self.idx(m.id).unwrap()) { 2 } else { -1 } } else { 3 }, m.id, m.counters)) }
                    if m.charge > 0 { v.push((if !mine { 3 } else if m.types & PLANESWALKER != 0 { -1 } else { 1 }, m.id, m.charge)) }
                }
                v.sort_by_key(|x| -x.0);
                let top = v.iter().map(|x| x.2).sum::<i32>().min(self.pl[me as usize].life - 1).min(self.pl[me as usize].library.len() as i32 - 1).max(0);
                let mut opt = vec![0];
                let mut sum = 0;
                for x in &v { sum += x.2; opt.push(sum.min(top)) }
                opt.extend([3, 5, 7].into_iter().filter(|&k| k < top));
                opt.sort();
                opt.dedup();
                if self.is_human(me) { opt = (0..=top).collect() } else if opt.len() > 9 { let all = std::mem::take(&mut opt); opt = (0..9).map(|k| all[k * (all.len() - 1) / 8]).collect() }
                let go = |g: &mut Game, k: usize| {
                    let mut left = opt[k];
                    for x in &v {
                        let n = x.2.min(left);
                        if n == 0 { continue }
                        left -= n;
                        let Some(i) = g.idx(x.1) else { continue };
                        let m = &mut g.bf[i];
                        if m.counters < 0 { m.counters += n } else if m.counters > 0 { m.counters -= n.min(m.counters) } else { m.charge -= n.min(m.charge) }
                    }
                    g.draw(me, opt[k]);
                    g.lose_life(me, opt[k]);
                };
                let k = self.ask_each(me, "Remove how many counters? You draw a card and lose 1 life for each", Some(c.src.card), opt.len(), |_, k| Pick::Text(opt[k].to_string()), go);
                say!(self, "    removes {} counters", opt[k]);
                go(self, k);
            }
            Fx::MoveCounter => {
                let w = self.weights(me);
                let mut opt: Vec<(u32, u32)> = vec![];
                let mut theirs: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl != me && self.bf[i].types & CREATURE != 0 && self.targetable(i, me)).collect();
                theirs.sort_by(|&a, &b| { let v = |i: usize| (w[self.bf[i].ctrl as usize] + 0.15) * self.creature_value(i) * if self.bf[i].t <= 1 { 1.0 } else { 0.3 }; v(b).total_cmp(&v(a)) });
                let own = self.creatures_of(me);
                for m in self.bf.iter().filter(|m| m.ctrl == me && m.counters != 0 && m.kw & SHROUD == 0) {
                    if m.counters < 0 {
                        opt.extend(theirs.iter().take(3).map(|&i| (m.id, self.bf[i].id)));
                        opt.extend(own.iter().find(|&&x| x != m.id).map(|&x| (m.id, x)));
                    } else if self.undying(self.idx(m.id).unwrap()) { opt.extend(own.iter().rev().find(|&&x| x != m.id).map(|&x| (m.id, x))) }
                    if opt.len() > 8 { break }
                }
                let from: Vec<u32> = self.bf.iter().filter(|m| m.ctrl == me && m.counters != 0 && m.kw & SHROUD == 0).map(|m| m.id).collect();
                let go = |g: &mut Game, x: (u32, u32)| {
                    let (Some(i), Some(j)) = (g.idx(x.0), g.idx(x.1)) else { return };
                    say!(g, "    a counter from {} to {}", g.def(g.bf[i].card).name, g.def(g.bf[j].card).name);
                    if g.bf[i].counters < 0 { g.bf[i].counters += 1; g.put_minus(j, 1, me) } else { g.bf[i].counters -= 1; g.add_counters(j, 1) }
                };
                let onto = |g: &Game, x: u32| (0..g.bf.len()).filter(|&i| g.bf[i].types & CREATURE != 0 && g.bf[i].id != x && g.targetable(i, me)).map(|i| g.bf[i].id).collect();
                let Some(x) = self.ask_pair(me, ["Move a counter from which #?", "Onto which creature?"], Some(c.src.card), &opt, from, onto, go) else { return };
                let j = self.idx(x.1).unwrap();
                if self.targeted(j, me).is_some() { go(self, x) }
            }
            Fx::Poison { n, who } => for q in self.players(who, c) { self.poison(q, *n) }
            Fx::DrainOne { n } => {
                let n = self.num(n, c);
                let (of, title) = (self.open_players(me, self.is_human(me)), self.titled(me, || format!("Which player loses {n} life?")));
                let Some(q) = self.choose_player(me, &title, Some(c.src.card), &of, |g| g.drain_target(me, n)) else { return };
                self.lose_life(q, n);
                self.gain(me, n);
            }
            Fx::Fight { p, t } => {
                let (p, t) = (self.num(p, c), self.num(t, c));
                let w = self.weights(me);
                let mut own: Vec<(i32, u32)> = self.bf.iter().filter(|m| m.ctrl == me && m.types & CREATURE != 0 && m.kw & SHROUD == 0).map(|m| (m.p + m.t + 6 * (m.kw & DEATHTOUCH != 0) as i32 + 4 * (m.kw & INDESTRUCTIBLE != 0) as i32, m.id)).collect();
                own.sort_by_key(|x| -x.0);
                let cheap = self.creatures_of(me).into_iter().find(|&x| self.bf[self.idx(x).unwrap()].kw & DEATHTOUCH != 0);
                let mut mine: Vec<u32> = cheap.into_iter().collect();
                for x in own.into_iter().take(3) { if !mine.contains(&x.1) { mine.push(x.1) } }
                let mut theirs: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl != me && self.bf[i].types & CREATURE != 0 && self.targetable(i, me))
                    .map(|i| ((w[self.bf[i].ctrl as usize] + 0.15) * self.creature_value(i), self.bf[i].id)).collect();
                theirs.sort_by(|a, b| b.0.total_cmp(&a.0));
                let mut opt: Vec<(u32, u32)> = vec![];
                for y in theirs.iter().take(4) { opt.extend(mine.iter().map(|&x| (x, y.1))) }
                // (without a second target only where the card says "up to one")
                let none = (p > 0 || t > 0) && self.optional(c, "fight");
                if opt.is_empty() && !none { return }
                if none { opt.extend(mine.iter().map(|&x| (x, 0))) }
                let own: Vec<u32> = self.or_all(me, vec![], |i| self.bf[i].ctrl == me && self.bf[i].types & CREATURE != 0 && self.bf[i].kw & SHROUD == 0);
                let foe = |_: &Game, _: u32| theirs.iter().map(|x| x.1).chain(none.then_some(0)).collect::<Vec<u32>>();
                let Some((a, b)) = self.ask_pair(me, ["Which of your creatures fights?", "It fights which creature?"], Some(c.src.card), &opt, own, foe, |g, x| g.fight(x.0, x.1, p, t)) else { return };
                // --- late
                if (self.any.tells || self.any.late) && self.idx(a).and_then(|i| self.touched(i, me, self.by_spell as i32)).is_none() { return }
                if self.idx(b).is_some() {
                    say!(self, "    {} fights {}", self.def(self.bf[self.idx(a).unwrap()].card).name, self.def(self.bf[self.idx(b).unwrap()].card).name);
                    self.respond_sac(self.bf[self.idx(b).unwrap()].ctrl, &[b], &|g| g.fight(a, b, p, t));
                    let there = self.idx(b).and_then(|i| self.targeted(i, me)).is_some();
                    return self.fight(a, if there { b } else { 0 }, p, t);
                }
                self.fight(a, b, p, t);
            }
            Fx::DestroyMv { f, mv } => {
                let mv = self.num(mv, c);
                let ids: Vec<u32> = (0..self.bf.len()).filter(|&i| self.fits_at(f, i, me, c.src.id) && self.view(i).mv == mv && self.bf[i].kw & INDESTRUCTIBLE == 0).map(|i| self.bf[i].id).collect();
                self.human_wipe(me, &ids, Some(How::Destroy), &|g| g.leave_together(&ids, How::Destroy));
                self.leave_together(&ids, How::Destroy);
            }
            Fx::ReclaimLand => {
                let q = &self.pl[me as usize];
                if self.is_human(me) {
                    let mut l: Vec<(bool, CardId)> = q.gy.iter().map(|&k| (true, k)).chain(q.hand.iter().map(|&k| (false, k))).filter(|x| self.def(x.1).types & LAND != 0).collect();
                    l.sort_by_key(|x| (!x.0, x.1));
                    l.dedup();
                    if l.is_empty() { return }
                    let show = |_: &Game, k: usize| or_none(l.get(k).map(|x| if x.0 { Pick::Card(x.1).with("in your graveyard") } else { Pick::Hand(x.1) }));
                    let k = self.ask_by(me, "Put which land onto the battlefield?", Some(c.src.card), l.len() + 1, show, |g| {
                        let from = l[0].0;
                        (0..l.len()).filter(|&k| l[k].0 == from).max_by(|&a, &b| g.want(me, l[a].1).total_cmp(&g.want(me, l[b].1))).unwrap_or(0)
                    });
                    let Some(&(gy, card)) = l.get(k) else { return };
                    let q = &mut self.pl[me as usize];
                    let z = if gy { &mut q.gy } else { &mut q.hand };
                    let at = z.iter().rposition(|&x| x == card).unwrap();
                    z.remove(at);
                    if gy { self.place = Some(Place::Graveyard) }
                    say!(self, "    {} onto the battlefield", self.def(card).name);
                    self.enter(card, me, me, 0, true, false, None);
                    return;
                }
                let best = |v: &[CardId]| (0..v.len()).filter(|&k| self.def(v[k]).types & LAND != 0).max_by(|&a, &b| self.want(me, v[a]).total_cmp(&self.want(me, v[b])));
                let card = if let Some(k) = best(&q.gy) { self.place = Some(Place::Graveyard); self.pl[me as usize].gy.remove(k) } else if let Some(k) = best(&q.hand) { self.pl[me as usize].hand.remove(k) } else { return };
                say!(self, "    {} onto the battlefield", self.def(card).name);
                self.enter(card, me, me, 0, true, false, None);
            }
            Fx::Reanimate => {
                let gy = &self.pl[me as usize].gy;
                let mut seen = vec![];
                let mut skip = c.it.id != 0;
                let mut v: Vec<(f32, CardId)> = vec![];
                for &k in gy.iter().rev() {
                    if skip && k == c.it.real { skip = false; continue }
                    let d = self.def(k);
                    if d.types & CREATURE == 0 || seen.contains(&k) { continue }
                    seen.push(k);
                    v.push((d.engine + 1.2 * d.p as f32 + 0.4 * d.t as f32, k));
                }
                v.sort_by(|a, b| b.0.total_cmp(&a.0));
                if !self.is_human(me) { v.truncate(5) }
                if v.is_empty() { return }
                let go = |g: &mut Game, k: usize| {
                    let i = g.pl[me as usize].gy.iter().rposition(|&x| x == v[k].1).unwrap();
                    g.pl[me as usize].gy.remove(i);
                    say!(g, "    returns {}", g.def(v[k].1).name);
                    g.place = Some(Place::Graveyard);
                    g.enter(v[k].1, me, me, 0, false, false, None);
                };
                let k = self.ask_each(me, "Return which creature to the battlefield?", Some(c.src.card), v.len(), |_, k| Pick::Card(v[k].1), go);
                go(self, k);
            }
            Fx::GrowOne { f } => {
                let ok = |&x: &u32| { let i = self.idx(x).unwrap(); self.bf[i].kw & SHROUD == 0 && !self.safe_from(i, &c.src) && !c.used.contains(&x) && self.fits_at(f, i, me, c.src.id) };
                let mine: Vec<u32> = self.creatures_of(me).into_iter().filter(ok).collect();
                let oak = mine.iter().copied().find(|&x| self.def(self.bf[self.idx(x).unwrap()].card).r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Squirrel))));
                let mut opt: Vec<u32> = oak.into_iter().collect();
                if oak.is_none() || self.squirrels(me) >= PLENTY {
                    opt.extend(mine.iter().copied().filter(|&x| { let m = &self.bf[self.idx(x).unwrap()]; m.counters < 0 && self.def(m.card).r.mana.is_empty() }).last());
                    for x in mine.iter().rev().take(2) { if !opt.contains(x) { opt.push(*x) } }
                }
                let opt = self.or_all(me, opt, |i| self.bf[i].types & CREATURE != 0 && self.targetable(i, me) && !c.used.contains(&self.bf[i].id) && self.fits_at(f, i, me, c.src.id));
                let go = |g: &mut Game, k: usize| if let Some(i) = g.idx(opt[k]) { g.add_counters(i, 1) };
                if opt.is_empty() { return }
                let k = self.ask_each(me, "Put a +1/+1 counter on which creature?", Some(c.src.card), opt.len(), |_, k| Pick::Perm(opt[k]), go);
                say!(self, "    +1/+1 on {}", self.def(self.bf[self.idx(opt[k]).unwrap()].card).name);
                c.used.push(opt[k]);
                go(self, k);
            }
            Fx::Infest { f } => {
                if self.infested < 2000 && self.spare_target(me, c.n as u32) && self.loop_from(me, c.src.card) { self.infested += 1000; return }
                // the target is chosen as the trigger goes on the stack: what enters by another trigger of the same death isn't there yet
                // (`c.n`: the first id that was free then)
                let first = c.n as u32;
                if first > 0 { for m in self.bf.iter().filter(|m| m.id >= first) { c.used.push(m.id) } }
                let mut ids = self.wane_targets(me, 1, f, c);
                // without an end the same tokens would come and go for ever: enough of it
                if self.infested % 1000 >= 48 {
                    let more: Vec<u32> = ids.iter().copied().filter(|&x| self.idx(x).is_some_and(|i| self.bf[i].t > 1)).collect();
                    if more.is_empty() { return }
                    ids = more;
                }
                // a long chain: trials within trials look at the best of theirs and our cheapest only
                if self.depth > 0 {
                    let one = |mine: bool| ids.iter().copied().find(|&x| self.idx(x).is_some_and(|i| (self.bf[i].ctrl == me) == mine));
                    ids = if self.depth > 1 { ids[..ids.len().min(1)].to_vec() } else { one(false).into_iter().chain(one(true)).collect() };
                }
                // (counted before the choice too: its trials go on from here)
                self.infested += 4;
                if !self.aim_at(me, "Put a -1/-1 counter on which #?", c.src.card, &ids, false, &|g, id| if let Some(i) = g.idx(id) { g.wane(i, 1, me) }) { self.infested -= 3 }
            }
            Fx::Squirrel => {
                if self.oak_steps > 0 {
                    // the Oak has to be smaller than the Squirrel when that enters
                    if let Some(y) = self.sacrificer(me) {
                        while self.oak_steps > 0 && self.idx(c.src.id).is_some_and(|i| self.bf[i].counters >= 0) {
                            self.oak_steps -= 1;
                            let small = self.next_sacrifice(me, y, false).map(|x| x.0).filter(|&x| x != c.src.id)
                                .or_else(|| self.creatures_of(me).into_iter().find(|&x| x != y && x != c.src.id && self.creature_value(self.idx(x).unwrap()) < 3.0));
                            if small.is_none_or(|x| !self.sacrifice_on(me, y, x, c.src.id)) { self.oak_steps = 0 }
                        }
                    }
                    if self.over { return }
                } else if self.squirrels(me) >= self.enough(me, 1, PLENTY) || self.loop_from(me, c.src.card) { return }
                self.enter(self.db.index["Squirrel 1/1"], me, me, 0, false, false, None);
            }
            Fx::Swarm { name, n } => {
                let k = self.db.index[name];
                let n = &if self.def(k).types & CREATURE != 0 { self.enough(me, self.def(k).p, *n) } else { *n };
                say!(self, "    makes {n} {name}");
                let from = self.queue.len();
                for _ in 0..*n { self.enter(self.db.index[name], me, me, 0, false, false, None); }
                self.queue.truncate(from);
            }
            Fx::InfestTools { n } => if let Some(i) = self.bf.iter().position(|m| m.ctrl == me && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::MinusPut && matches!(t.fx.first(), Some(Fx::Charge { .. })))) { let n = self.enough(me, 2, *n); self.add_charge(i, n) }
            Fx::OakGrows { n } => if let Some(i) = self.idx(c.src.id) { self.bf[i].counters += n }
            Fx::Bleed => for q in self.opps(me) {
                if self.cant_be_out(q) { continue }
                self.pl[q as usize].life = self.pl[q as usize].life.min(0);
            }
            Fx::YawgmothChain => {
                let Some(y) = self.sacrificer(me) else { return };
                let (aim, n, all_in) = self.plan_chain(me, y);
                self.hunt = Some((me, aim.unwrap_or(NOBODY)));
                for _ in 0..n { if !self.chain_step(me, y, all_in) { break } }
                self.hunt = None;
            }
            Fx::OakChain => {
                let big = self.biggest_threat(me).filter(|_| self.opps(me).len() > 1).map(|q| (me, q));
                let k = self.try_each(me, if big.is_some() { 12 } else { 6 }, |g, k| { g.hunt = if k < 6 { Some((me, NOBODY)) } else { big }; g.oak_steps = OAK[k % 6]; g.apply(&Fx::Squirrel, &mut Self::again(c)); g.settle(); (g.oak_steps, g.hunt) = (0, None) });
                (self.oak_steps, self.hunt) = (OAK[k % 6], if k < 6 { Some((me, NOBODY)) } else { big });
                self.apply(&Fx::Squirrel, c);
                self.settle();
                (self.oak_steps, self.hunt) = (0, None);
            }
            _ => unreachable!(),
        }
    }
    // ---- creatures that enter tapped (Wickersmith's Tools)
    /// An ability that makes tapped creatures and can be used at any time.
    pub(crate) fn sleeper(&self, a: Action) -> bool {
        if self.any.notes && self.notes_later(a) { return true }
        // --- sephiroth (back from the graveyard, tapped)
        if self.rises(a) { return true }
        // --- axonil
        if self.any.burn && self.ping_later(a) { return true }
        let Action::Ability(id, k, _) = a else { return false };
        self.idx(id).and_then(|i| self.acts(&self.bf[i]).get(k as usize)).is_some_and(|a| !a.sorcery && matches!(a.fx.first(), Some(Fx::Token { tapped: true, .. })))
    }
    /// Are they wanted now, tapped or not: does a chain of sacrifices that is ready kill somebody with them?
    fn feeds_combo(&self, p: u8, a: Action) -> bool {
        let Some(&c) = self.deck(p).combos.iter().find(|&&k| { let c = &self.db.combos[k]; !c.triggered && c.instant && c.need.iter().all(|n| self.piece(p, n).0 >= 1.0) }) else { return false };
        let mut g = self.probe();
        let there = g.opps(p).len();
        g.act(p, a);
        // --- staples (one that costs mana)
        if !g.can_pay(p, &self.db.combos[c].cost, None, 0) { return false }
        g.act(p, Action::Combo(c));
        g.over && g.pl[p as usize].alive || g.opps(p).len() < there
    }
    /// The best play (worth more than `floor`) makes tapped creatures: they come at the end of the turn before p's, and until then only
    /// what leaves the mana for it.
    pub(crate) fn save_for_end_step(&self, p: u8, r: &mut Vec<(f32, Action)>, floor: f32) {
        // --- hermes
        if self.any.mirror { self.hold_mirror(p, r, floor) }
        // --- vren (in a fight `all_tricks` has judged those that lurk)
        let sleeps = |a: Action| self.sleeper(a) || self.phase != Phase::Combat && self.lurks(p, a);
        if !r.iter().any(|x| sleeps(x.1)) || self.opps(p).is_empty() { return }
        let (mut v, mut a) = r.iter().copied().fold((f32::MIN, Action::Pass), |b, x| if x.0 > b.0 { x } else { b });
        // a spell that wins once it is a creature: its mana goes to nothing else (unless p is about to die)
        if self.any.notes && self.wins_noted(p) && !self.in_danger(p) { if let Some(x) = r.iter().find(|x| self.notes_later(x.1)) { (v, a) = (f32::MAX, x.1) } }
        if v > floor && sleeps(a) {
            if self.feeds_combo(p, a) { return }
            r.retain(|x| { let mut g = self.probe(); g.act(p, x.1); g.over || g.legal(p, a) });
        }
        r.retain(|x| !sleeps(x.1));
        if r.is_empty() { r.push((floor, Action::Pass)) }
    }
    /// So many tokens of this power kill every opponent in one attack, a blocker for each of their creatures counted off: what an endless
    /// loop makes (within what the engine takes, 150 permanents).
    fn enough(&self, p: u8, power: i32, least: i32) -> i32 {
        let need: i32 = self.opps(p).iter().map(|&q| (3 * self.pl[q as usize].life / 2 + power - 1) / power + 4 + self.bf.iter().filter(|m| m.ctrl == q && m.types & CREATURE != 0).count() as i32).sum();
        need.min(150 - self.bf.iter().filter(|m| m.ctrl == p).count() as i32).max(least)
    }
    fn squirrels(&self, p: u8) -> i32 {
        let k = self.db.index["Squirrel 1/1"];
        self.bf.iter().filter(|m| m.ctrl == p && m.card == k).count() as i32
    }
}
fn minus(n: i32) -> String { if n == 1 { "a -1/-1 counter".into() } else { format!("{n} -1/-1 counters") } }
