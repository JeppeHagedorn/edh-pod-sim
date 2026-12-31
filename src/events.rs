//! More things to trigger on, rules for attacks and blocks, and one place for each event that is replaced: what enters (`Rules::arrivals`), what would die
//! (`falls`, `shuns`), a card drawn (`instead`), damage (`Harm::fx`), counters (`Growth`: whose, by whom, half), tokens (`Mint::swap`). A child module of
//! game.rs; what has to be looked for goes by `Any::events`: tables without such a card never get here. Tests: src/tests/events.rs; converter: tools/forge_events.py.
use super::*;
use crate::say;

/// What an event that was replaced still does: it happens before anybody looks at the board again (`Game::settle`).
#[derive(Clone)]
pub(super) struct Meant {
    src: View,
    it: View,
    that: u8,
    n: i32,
    fx: &'static [Fx],
    /// this card (and whose), now in exile, is exiled with the source
    keep: Option<(CardId, u8)>,
}

/// Damage that has been dealt: to a permanent (`it`, as it was then) or to player q.
#[derive(Clone)]
pub(super) struct Blow {
    src: View,
    it: Option<View>,
    q: u8,
    n: i32,
    combat: bool,
}

/// What a token copy is besides what it copies: types, colours, size, a creature type for all others (`sub`), not legendary, another card's abilities.
#[derive(Clone, Default)]
pub(super) struct Garb {
    pub(super) shapes: Vec<blocks::Shape>,
    pub(super) common: bool,
    pub(super) also: Option<CardId>,
    pub(super) sub: Option<u128>,
    /// no copy at all, but what is created instead of one
    pub(super) other: bool,
}

/// How the token that is to be created will look: a copy (and what happens to it later), its size, `Garb`.
#[derive(Clone, Default)]
pub(super) struct Look {
    pub(super) copy: Option<Option<How>>,
    pub(super) pt: Option<[i32; 2]>,
    garb: Option<Box<Garb>>,
}

impl Game {
    /// The mode that was chosen as this permanent entered.
    pub(super) fn mode_of(&self, v: &View) -> i32 { if v.id != 0 && self.def(v.card).r.modes > 0 { self.idx(v.id).map_or(0, |i| self.bf[i].x) } else { 0 } }

    // ---- what enters
    /// The permanent at i enters tapped, or untapped (`ready`): is that settled, so that nothing is paid for it any more?
    pub(super) fn arrives(&mut self, i: usize, ready: bool) -> bool {
        let v = self.view(i);
        // (a mode is chosen as it enters, also if it wasn't cast)
        let (card, p) = (self.bf[i].card, self.bf[i].ctrl);
        if self.def(card).r.modes > 1 && self.bf[i].x == 0 {
            let words: Vec<String> = self.def(card).text.lines().filter_map(|l| l.strip_prefix("• ")).map(String::from).collect();
            let n = self.def(card).r.modes as usize;
            self.bf[i].x = 1 + self.ask_by(p, "Which one?", Some(card), n, |_, k| Pick::Text(words.get(k).cloned().unwrap_or_else(|| format!("Mode {}", k + 1))), |_| 0) as i32;
        }
        let (mut ready, mut tapped) = (ready, false);
        for m in self.bf.iter().filter(|m| !m.blank && m.id != v.id) {
            for a in &self.def(m.card).r.arrivals {
                if !self.fits(&a.f, &v, m.ctrl, m.id) || a.cond.as_ref().is_some_and(|k| !self.cond(k, &self.ctx(m.ctrl, self.view(self.idx(m.id).unwrap())))) { continue }
                if a.tapped { tapped = true } else { ready = true }
            }
        }
        // --- named5 (rules for a turn)
        if self.any.lasting {
            for (q, card, id, _) in self.rulings() {
                for a in &self.def(card).r.arrivals {
                    if self.fits(&a.f, &v, q, id) && a.cond.as_ref().is_none_or(|k| self.cond(k, &self.ruling_ctx(q, card, id))) { if a.tapped { tapped = true } else { ready = true } }
                }
            }
        }
        // (if both hold, its controller chooses the order)
        if ready { self.bf[i].tapped = false } else if tapped { self.bf[i].tapped = true }
        ready
    }

    // ---- what would go to a graveyard
    /// This permanent would, and is exiled (or shuffled into the library) instead.
    pub(super) fn falls_aside(&mut self, v: &View) -> bool {
        let Some(i) = self.idx(v.id) else { return false };
        if let (false, Some(how)) = (self.bf[i].blank, self.def(self.bf[i].card).r.shuns) {
            if how == How::Tuck { self.shunning.push(v.id) }
            return true
        }
        let hit = self.bf.iter().filter(|m| !m.blank).find_map(|m| self.def(m.card).r.falls.iter().find(|x| self.fits(&x.f, v, m.ctrl, m.id)).map(|x| (m.id, x)));
        // --- named5 (a rule for the turn)
        if hit.is_none() && self.any.lasting {
            let Some((q, card, rid, x)) = self.rulings().into_iter().find_map(|(q, card, rid, _)| self.def(card).r.falls.iter().find(|x| self.fits(&x.f, v, q, rid)).map(|x| (q, card, rid, x))) else { return false };
            if !x.fx.is_empty() { let src = self.ruling_ctx(q, card, rid).src; self.meanwhile.push(Meant { src, it: *v, that: v.ctrl, n: 0, fx: &x.fx, keep: None }) }
            return true
        }
        let Some((id, x)) = hit else { return false };
        let keep = (x.keep && !v.token).then(|| (self.bf[i].real(), self.bf[i].owner));
        if !x.fx.is_empty() || keep.is_some() { self.meanwhile.push(Meant { src: self.view(self.idx(id).unwrap()), it: *v, that: v.ctrl, n: 0, fx: &x.fx, keep }) }
        true
    }
    pub(super) fn shunned(&mut self, m: &Perm, how: How) -> How {
        match self.shunning.iter().position(|&x| x == m.id) { Some(k) => { self.shunning.remove(k); How::Tuck } None => how }
    }
    /// The same for a card of q's that is no permanent.
    pub(super) fn kept_out(&mut self, q: u8, card: CardId) -> bool {
        let Some(how) = self.def(card).r.shuns else { return false };
        if how == How::Tuck {
            say!(self, "    {} is shuffled into the library", self.def(card).name);
            self.pl[q as usize].library.push(card);
            self.shuffle_library(q);
        } else { self.pl[q as usize].gone.push(card) }
        true
    }
    /// What the events that were replaced do instead.
    pub(super) fn meanwhile_now(&mut self) {
        for e in std::mem::take(&mut self.meanwhile) {
            if let Some((card, q)) = e.keep {
                let gone = &mut self.pl[q as usize].gone;
                if let (Some(k), Some(i)) = (gone.iter().rposition(|&c| c == card), self.idx(e.src.id)) { self.pl[q as usize].gone.remove(k); self.bf[i].kept.push((card, q)) }
            }
            if e.fx.is_empty() || self.over { continue }
            say!(self, "    {}", self.def(e.src.card).name);
            let mut c = Ctx { it: e.it, that: e.that, n: e.n, ..self.ctx(e.src.ctrl, e.src) };
            let kept = self.kept();
            self.run(e.fx, &mut c);
            self.keep_on(kept);
        }
    }

    // ---- cards drawn
    /// Something else happens instead of the next card that p would draw. (What happens isn't replaced by the same permanent again: 614.5.)
    pub(super) fn draws_otherwise(&mut self, p: u8) -> bool {
        let first = self.step_draw == Some(p);
        let mut all: Vec<(u32, &'static Instead)> = vec![];
        for m in self.bf.iter().filter(|m| !m.blank && !self.replacing.contains(&m.id)) {
            for x in &self.def(m.card).r.instead {
                let whose = match x.who.as_str() { "opps" => m.ctrl != p, "players" => true, _ => m.ctrl == p };
                if whose && !(x.extra && first) && x.cond.as_ref().is_none_or(|k| self.cond(k, &self.ctx(m.ctrl, self.view(self.idx(m.id).unwrap())))) { all.push((m.id, x)) }
            }
        }
        // --- named5 (rules for a while: `replacing` has them by their card)
        let ruled = |k: CardId| u32::MAX - k as u32;
        let mut rules: Vec<(u8, CardId, u32, &'static Instead)> = vec![];
        if self.any.named {
            for (q, k, id, _) in self.rulings() {
                if self.replacing.contains(&ruled(k)) { continue }
                for x in &self.def(k).r.instead {
                    let whose = match x.who.as_str() { "opps" => q != p, "players" => true, _ => q == p };
                    if whose && !(x.extra && first) && x.cond.as_ref().is_none_or(|y| self.cond(y, &self.ruling_ctx(q, k, id))) { rules.push((q, k, id, x)) }
                }
            }
        }
        for (q, k, id, x) in rules {
            let mut c = Ctx { that: p, ..self.ruling_ctx(q, k, id) };
            if x.may && !self.choose_may(q, &format!("{}: replace the card?", self.def(k).name), Some(k), |_| true) { continue }
            say!(self, "    {} instead of a card for {}", self.def(k).name, self.name(p));
            if first { self.step_draw = None }
            self.replacing.push(ruled(k));
            let kept = self.kept();
            self.run(&x.fx, &mut c);
            self.keep_on(kept);
            self.replacing.pop();
            return true
        }
        for (id, x) in all {
            let Some(i) = self.idx(id) else { continue };
            let (src, ctrl) = (self.view(i), self.bf[i].ctrl);
            let mut c = Ctx { that: p, ..self.ctx(ctrl, src) };
            if x.may && !self.choose_may(ctrl, &format!("{}: replace the card?", self.def(src.card).name), Some(src.card), |_| true) { continue }
            say!(self, "    {} instead of a card for {}", self.def(src.card).name, self.name(p));
            if first { self.step_draw = None }
            self.replacing.push(id);
            let kept = self.kept();
            self.run(&x.fx, &mut c);
            self.keep_on(kept);
            self.replacing.pop();
            return true
        }
        false
    }

    // ---- damage
    /// Every rule about damage: whose, the permanent that has it (0: none), the entry it is written in. Those that last for a while, too.
    pub(super) fn harms(&self) -> impl Iterator<Item = (u8, u32, CardId, &'static Harm)> + '_ {
        let more = if self.any.lasting { self.rulings() } else { vec![] };
        self.bf.iter().filter(|m| !m.blank).map(|m| (m.ctrl, m.card, m.id)).chain(more.into_iter().map(|x| (x.0, x.1, x.2))).flat_map(|(p, card, id)| self.def(card).r.damage.iter().map(move |h| (p, id, card, h)))
    }
    /// All of this damage is prevented, and something happens instead. (What is prevented at the same time counts together.)
    pub(super) fn averts(&mut self, n: i32, src: &View, i: Option<usize>, q: u8, combat: bool) -> bool {
        if !self.any.harms || n <= 0 { return false }
        let it = i.map_or(*src, |i| self.view(i));
        let hit = self.harms().find(|&(p, id, card, h)| {
            !h.fx.is_empty() && h.combat.is_none_or(|c| c == combat)
                && match i { Some(i) => h.to.as_ref().is_some_and(|f| self.fits_at(f, i, p, id)), None => match h.who.as_str() { "you" => q == p, "opps" => q != p, "players" => true, _ => false } }
                && h.by.as_ref().is_none_or(|f| self.fits(f, src, p, id)) && h.cond.as_ref().is_none_or(|k| self.cond(k, &self.ruling_ctx(p, card, id)))
        });
        let Some((p, id, card, h)) = hit else { return false };
        // --- named3
        let it = if h.back { *src } else { it };
        match self.meanwhile.iter_mut().find(|e| e.src.id == id && std::ptr::eq(e.fx, &h.fx[..]) && e.it.id == it.id && e.that == q) {
            Some(e) => e.n += n,
            None => { let src = self.ruling_ctx(p, card, id).src; self.meanwhile.push(Meant { src, it, that: q, n, fx: &h.fx, keep: None }) }
        }
        true
    }
    /// Combat damage that is prevented altogether: it isn't dealt, so nothing triggers for it.
    pub(super) fn sift_hits(&mut self, to_perm: &mut Vec<(u32, i32, View)>, to_player: &mut Vec<(u8, i32, View)>, hits: &mut Vec<(View, u8)>) {
        let mut stay = vec![];
        for &(q, n, v) in to_player.iter() { stay.push(!(self.any.events && self.averts(n, &v, None, q, true)) && self.harmed(n, &v, None, q, true) != (0, 0)) }
        let mut k = stay.iter();
        to_player.retain(|_| *k.next().unwrap());
        let mut k = stay.iter();
        hits.retain(|_| *k.next().unwrap());
        let mut stay = vec![];
        for &(id, n, v) in to_perm.iter() { stay.push(self.idx(id).is_none_or(|i| !(self.any.events && self.averts(n, &v, Some(i), self.bf[i].ctrl, true)))) }
        let mut k = stay.iter();
        to_perm.retain(|_| *k.next().unwrap());
    }

    // ---- counters and tokens
    /// Who puts counters somewhere: whose effect it is, or else the player who has the permanent.
    pub(super) fn putter(&self, p: u8) -> u8 { self.now.map_or(p, |n| n.4.ctrl) }
    /// Does this rule for more (or fewer) counters look at what lies on a permanent of p's?
    pub(super) fn reaches(&self, g: &Growth, m: &Perm, p: u8, by: Option<u8>) -> bool {
        (m.ctrl == p || g.wide) && !g.only_who && (g.by.is_empty() || (g.by == "you") == (by.unwrap_or_else(|| self.putter(p)) == m.ctrl)) && self.grows_now(g, m)
    }
    /// So many counters with all of these rules: what adds, then what multiplies, and what halves them at last.
    pub(super) fn more_of<'a>(&'a self, n: i32, of: impl Iterator<Item = (&'a Perm, &'static Growth)>) -> i32 {
        let of: Vec<&Growth> = of.map(|x| x.1).collect();
        let n = of.iter().fold(n + of.iter().map(|g| g.plus).sum::<i32>(), |a, g| a.saturating_mul(g.times).min(HUGE));
        of.iter().filter(|g| g.half).fold(n, |a, _| a / 2)
    }
    /// What the next token was to look like: `enter_more` takes it for all that it creates.
    pub(super) fn look(&mut self) -> Look { Look { copy: self.token_copy.take(), pt: self.token_pt.take(), garb: self.garb.take() } }
    /// This token as it would enter.
    pub(super) fn token_view(&self, card: CardId, p: u8, look: &Look) -> View {
        let mut v = View { token: true, ..self.plain_view(card, p) };
        if let Some(pt) = look.pt { (v.p, v.t) = (pt[0], pt[1]) }
        if let Some(g) = &look.garb {
            v.legendary &= !g.common;
            if let Some(s) = g.sub { v.subs = s }
            for s in &g.shapes {
                (v.types, v.subs, v.kw) = (v.types | s.types, v.subs | s.subs, v.kw | s.kw);
                if let Some(pt) = s.pt { (v.p, v.t) = (pt[0], pt[1]) }
                if let Some(k) = s.colors { v.colors = k }
            }
        }
        v
    }
    /// The token that p creates instead of this one.
    pub(super) fn swapped(&self, card: CardId, p: u8, look: &Look) -> Option<CardId> {
        let (mut v, mut new) = (self.token_view(card, p, look), None);
        for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank) {
            for x in &self.def(m.card).r.mints {
                let Some(name) = &x.swap else { continue };
                if self.fits(&x.f, &v, p, m.id) { let k = self.db.index[name]; new = Some(k); v = self.token_view(k, p, &Look::default()) }
            }
        }
        new
    }
    /// This token, or the one that is created instead, enters next: it isn't a copy any more, and nothing that the copy would have been. (What was to happen to the token later happens to the other.)
    pub(super) fn arrayed(&mut self, card: CardId, p: u8, look: &Look) -> CardId {
        let new = if self.any.events { self.swapped(card, p, look) } else { None };
        (self.token_copy, self.token_pt, self.garb) = if new.is_some() { (look.copy, None, Some(Box::new(Garb { other: true, ..Default::default() }))) } else { (look.copy, look.pt, look.garb.clone()) };
        new.unwrap_or(card)
    }
    /// All that enters while this is done enters at the same time: each sees the others.
    pub(super) fn as_one(&mut self, go: impl FnOnce(&mut Game)) {
        if self.arriving { return go(self) }
        let from = self.next_id;
        self.arriving = true;
        go(self);
        self.arriving = false;
        if self.next_id > from + 1 { let ids: Vec<u32> = self.bf.iter().map(|m| m.id).filter(|&x| x >= from).collect(); self.greet(&ids) }
    }

    // ---- damage that is dealt at once
    pub(super) fn dealt_to(&mut self, src: &View, i: Option<usize>, q: u8, n: i32, combat: bool) {
        let it = i.map(|i| self.view(i));
        self.blows.push(Blow { src: *src, it, q, n, combat })
    }
    /// Everything that comes at once has been dealt: what triggers for it, once with all of it.
    pub(super) fn count_blows(&mut self) {
        let all = std::mem::take(&mut self.blows);
        let was = self.hitting;
        for combat in [true, false] {
            let all: Vec<&Blow> = all.iter().filter(|b| b.combat == combat).collect();
            if all.is_empty() { continue }
            self.hitting = combat;
            // (a spell has no id: it is known by its card)
            let mut by: Vec<(View, i32)> = vec![];
            for b in &all { match by.iter_mut().find(|x| x.0.id == b.src.id && x.0.card == b.src.card) { Some(x) => x.1 += b.n, None => by.push((b.src, b.n)) } }
            for (v, n) in by { self.emit_n(Ev::Deals, v, v.ctrl, n) }
            let mut at: Vec<(View, i32)> = vec![];
            for b in &all { if let Some(v) = b.it { match at.iter_mut().find(|x| x.0.id == v.id) { Some(x) => x.1 += b.n, None => at.push((v, b.n)) } } }
            for (v, n) in at { self.emit_n(Ev::Struck, v, v.ctrl, n) }
            for q in 0..self.pl.len() as u8 {
                let n = all.iter().filter(|b| b.it.is_none() && b.q == q).map(|b| b.n).sum::<i32>();
                if n > 0 { let v = all.iter().find(|b| b.it.is_none() && b.q == q).unwrap().src; self.emit_n(Ev::HurtOnce, v, q, n) }
            }
            let bit = 1u128 << Ev::HitAll as u32;
            // --- lasting (rules for this turn that ask for it)
            if self.any.lasting {
                for (p, card, id, _) in self.rulings() {
                    for (k, t) in self.def(card).r.trig.iter().enumerate().filter(|t| t.1.on == Ev::HitAll) {
                        let hits: Vec<&&Blow> = all.iter().filter(|b| b.it.is_none() && b.q != p && self.fits(&t.f, &b.src, p, id)).collect();
                        let n = (0..self.pl.len() as u8).filter(|&q| hits.iter().any(|b| b.q == q)).count() as i32;
                        if n == 0 { continue }
                        let c = Ctx { it: hits[0].src, that: hits[0].q, n, ..self.ruling_ctx(p, card, id) };
                        if t.cond.as_ref().is_none_or(|k| self.cond(k, &c)) { self.queue.push(Pending { src: c.src, ctrl: p, idx: k as u8, it: c.it, that: c.that, n, x: 0 }) }
                    }
                }
            }
            for i in 0..self.bf.len() {
                let (id, card, p) = (self.bf[i].id, self.bf[i].card, self.bf[i].ctrl);
                if self.hot(card).trig_mask & bit == 0 || self.bf[i].blank { continue }
                for (k, t) in self.def(card).r.trig.iter().enumerate().filter(|t| t.1.on == Ev::HitAll) {
                    let hits: Vec<&&Blow> = all.iter().filter(|b| b.it.is_none() && b.q != p && self.fits(&t.f, &b.src, p, id)).collect();
                    let n = (0..self.pl.len() as u8).filter(|&q| hits.iter().any(|b| b.q == q)).count() as i32;
                    if n == 0 { continue }
                    let (src, it, that) = (self.view(i), hits[0].src, hits[0].q);
                    if t.cond.as_ref().is_some_and(|c| !self.cond(c, &Ctx { it, that, n, ..self.ctx(p, src) })) || t.once && self.bf[i].used >> sets::ability(&self.def(card).r.trig, k) & 1 == 1 { continue }
                    if t.once { self.bf[i].used |= 1 << sets::ability(&self.def(card).r.trig, k) }
                    for _ in 0..1 + self.again_by(Ev::HitAny, &it, &src, p) { self.queue.push(Pending { src, ctrl: p, idx: k as u8, it, that, n, x: self.bf[i].x }) }
                }
            }
        }
        self.hitting = was;
    }

    // ---- what makes spells dearer
    pub(super) fn dues(&self, p: u8, v: &View) -> i32 {
        let mut g = 0;
        for (i, m) in self.bf.iter().enumerate().filter(|x| !x.1.blank) {
            for d in &self.def(m.card).r.dues {
                let who = match d.who.as_str() { "opps" => p != m.ctrl, "you" => p == m.ctrl, "waiting" => p != self.active, _ => true };
                if who && self.fits(&d.f, v, p, m.id) && d.cond.as_ref().is_none_or(|k| self.cond(k, &self.ctx(m.ctrl, self.view(i)))) { g += d.n }
            }
        }
        // --- named3, names4 (rules that belong to no permanent: one for a while, an emblem)
        if self.any.lasting {
            for (q, card, id, _) in self.rulings() {
                for d in &self.def(card).r.dues {
                    let who = match d.who.as_str() { "you" => p == q, "opps" => p != q, "waiting" => p != self.active, _ => true };
                    if who && self.fits(&d.f, v, p, id) { g += d.n }
                }
            }
        }
        g
    }

    // ---- other events
    /// p activates this ability of a permanent.
    pub(super) fn activated(&mut self, p: u8, v: View, ab: &Act) {
        // --- named5
        if self.any.named { self.acted(p, &v) }
        // (605.1a: what could add mana, has no target and isn't a loyalty ability)
        let mana = ab.loyalty.is_none() && !ab.fx.is_empty() && ab.fx.iter().any(|f| matches!(f, Fx::AddMana { .. } | Fx::AddAny { .. } | Fx::AddMix { .. } | Fx::AddOf { .. } | Fx::AddFor { .. }));
        if !mana { self.emit_n(Ev::Activates, v, p, ab.loyalty.is_some() as i32) }
    }
    /// State triggers (603.8): each once, until something else has resolved.
    pub(super) fn look_at_states(&mut self, done: &mut Vec<(u32, CardId, u8)>) -> bool {
        let bit = 1u128 << Ev::State as u32;
        let n = self.queue.len();
        for (i, own) in (0..self.bf.len()).flat_map(|i| std::iter::once((i, None)).chain(self.bf[i].gifts().iter().map(move |g| (i, Some(g.0))))).collect::<Vec<_>>() {
            let (id, p) = (self.bf[i].id, self.bf[i].ctrl);
            let card = own.unwrap_or(self.bf[i].card);
            if self.hot(card).trig_mask & bit == 0 || self.bf[i].blank { continue }
            for (k, t) in self.def(card).r.trig.iter().enumerate().filter(|t| t.1.on == Ev::State) {
                let src = View { card, ..self.view(i) };
                if done.contains(&(id, card, k as u8)) || t.cond.as_ref().is_some_and(|c| !self.cond(c, &self.ctx(p, src))) { continue }
                done.push((id, card, k as u8));
                self.queue.push(Pending { src, ctrl: p, idx: k as u8, it: src, that: p, n: 0, x: self.bf[i].x });
            }
        }
        self.queue.len() > n
    }
    /// `state_based`: the other legend of i's name, without those that don't count.
    pub(super) fn twin_of(&self, i: usize, twin: &dyn Fn(usize) -> bool, rank: &dyn Fn(&Perm) -> u8) -> Option<usize> {
        (i + 1..self.bf.len()).filter(|&j| twin(j) && !self.no_legend_rule(j)).max_by_key(|&j| rank(&self.bf[j]))
    }
    pub(super) fn no_legend_rule(&self, i: usize) -> bool { self.any.named && self.keeps_many(i) || self.bf.iter().any(|m| m.ctrl == self.bf[i].ctrl && !m.blank && self.def(m.card).r.many.as_ref().is_some_and(|f| self.fits_at(f, i, m.ctrl, m.id))) }
    pub(super) fn cond_events(&self, k: &Cond, c: &Ctx) -> bool {
        match k {
            Cond::AsItWas(k) => self.cond(k, c),
            Cond::SpellIs(f) => self.stack.last().is_some_and(|s| self.fits(f, &self.card_view(s.card, s.ctrl), c.ctrl, c.src.id)),
            Cond::YouPut => self.putter(c.it.ctrl) == c.ctrl,
            _ => false,
        }
    }
}
