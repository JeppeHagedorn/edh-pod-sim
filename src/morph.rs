//! What a permanent or card turns into: revealing until a creature, face-down cards and other sides, phasing; also searching for what
//! does most, soft counterspells, sneak. A child module of game.rs.
use super::*;
use crate::say;

/// X that stands for a spell's sneak cost
pub const SNEAK: i32 = 777;
/// What a search gives for a combo that becomes certain (`rare_gain`), against what the card does by itself
const RARE: f32 = 25.0;

/// A permanent that is phased out, with what is attached to it.
#[derive(Clone)]
pub struct Phased {
    pub ctrl: u8,
    /// for whom it works (`Game::side`): a borrowed creature that is out of the way is nobody's gain but its owner's
    pub(super) side: u8,
    pub(crate) perms: Vec<Perm>,
    /// what it was worth
    pub value: f32,
}

impl Game {
    pub(super) fn apply_morph(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            // --- moves
            Fx::Aim { f, own, may, free: true, fx } => self.aim_chosen(f, *own, *may, fx, c),
            Fx::Aim { f, own, may, fx, .. } => {
                // chosen as it was cast, or for a copy: whose it is doesn't matter then
                let given = self.force.take_if(|t| *t & PLAYER == 0);
                let (few, again) = if given.is_some() { (vec![], None) } else { self.aims_again(f, *own, *may, fx, c) };
                let all = match given {
                    Some(t) => self.idx(t).filter(|&i| self.targetable(i, me) && self.fits(&f.anyones(), &self.view(i), me, c.src.id)).map(|_| t).into_iter().collect(),
                    None => self.or_all(me, few, |i| self.fits_at(f, i, me, c.src.id) && self.targetable(i, me) && !c.used.contains(&self.bf[i].id)),
                };
                if all.is_empty() {
                    // ("up to one target": the rest happens without it)
                    self.pl[me as usize].no_target = !may;
                    return;
                }
                let at = Ctx { used: vec![], ..Game::again(c) };
                let go = |g: &mut Game, k: usize| if let Some(&id) = all.get(k) { g.aim_trial(id, fx, &at, again) };
                let title = self.titled(me, || self.target_words(fx, c));
                let k = if given.is_some() { 0 } else if *may && !own && self.only_harms_own(f, fx, c).is_some() {
                    let (none, few) = (all.len(), all.len().min(3));
                    self.ask_by(me, &title, Some(c.src.card), none + 1, |_, k| or_none(all.get(k).map(|&id| Pick::Perm(id))), |g| match g.try_each(me, few + 1, |g, k| if k > 0 { go(g, k - 1) }) { 0 => none, k => k - 1 })
                } else { self.ask_each(me, &title, Some(c.src.card), all.len() + *may as usize, |_, k| or_none(all.get(k).map(|&id| Pick::Perm(id))), go) };
                let Some(&id) = all.get(k) else { return };
                let i = self.idx(id).unwrap();
                say!(self, "    on {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                let q = self.bf[i].ctrl;
                if q != me {
                    self.respond_sac(q, &[id], &|g| go(g, k));
                    if let Some(Fx::Remove { how, .. }) = fx.first() { self.doom = Some(*how) }
                    let still = self.idx(id).and_then(|i| self.targeted(i, me));
                    self.doom = None;
                    let Some(i) = still else {
                        self.pl[me as usize].no_target = true;
                        return;
                    };
                    c.it = self.view(i);
                } else { c.it = self.view(i) }
                c.used.push(id);
                self.run(fx, c);
            }
            Fx::RevealUntil { who, alike, bottom } => {
                let types = c.it.types & PERMANENT;
                for q in self.players(who, c) {
                    self.reveal_until(q, 1, *bottom, |d| d.types & PERMANENT != 0 && if *alike { d.types & types != 0 } else { d.types & CREATURE != 0 });
                }
            }
            Fx::MassPolymorph { later } => {
                let ids: Vec<u32> = self.bf.iter().filter(|m| m.ctrl == me && m.types & CREATURE != 0).map(|m| m.id).collect();
                self.leave_together(&ids, How::Exile);
                // a pilot's trial looks at once at what comes back
                if *later && self.depth == 0 { self.returns.push((me, ids.len() as i32)) } else { self.reveal_until(me, ids.len(), false, |d| d.types & CREATURE != 0) }
            }
            Fx::Manifest { who } => for q in self.players(who, c) {
                let Some(card) = self.pop_top(q) else { continue };
                say!(self, "    {} manifests a card", self.name(q));
                self.face_down = Some(card);
                self.place = Some(Place::Library);
                self.enter(self.db.index["Manifest 2/2"], q, q, 0, false, false, None);
            },
            Fx::TurnInto { name, to } => for id in self.aim_perms(None, "Change which #?", to, c) {
                let Some(i) = self.idx(id) else { continue };
                let new = self.db.index[name];
                say!(self, "    {} becomes {name}", self.def(self.bf[i].card).name);
                self.turn_into(i, new);
                // an Equipment that is a land now
                if self.db.cards[new as usize].r.equip.is_none() { self.bf[i].attached = 0 }
                // --- late
                if self.any.tells { self.refresh(); if let Some(i) = self.idx(id) { self.tell_it(Ev::Transformed, i, me, 0) } }
            },
            Fx::TurnUp => if let Some(i) = self.idx(c.src.id) {
                if let Some(o) = self.bf[i].orig.take() {
                    (self.bf[i].card, self.bf[i].turned) = (o, false);
                    say!(self, "    {} is turned face up", self.def(o).name);
                    // --- late
                    if self.any.tells { self.refresh(); if let Some(i) = self.idx(c.src.id) { self.tell_it(Ev::Unmasked, i, me, 0) } }
                }
            },
            Fx::PhaseOut { to } => for id in self.aim_perms(None, "Which # phases out?", to, c) {
                self.phase_out(id);
            },
            Fx::Uncommand => {
                let mut all: Vec<u8> = self.bf.iter().filter(|m| self.is_commander(m)).map(|m| m.ctrl).collect();
                all.sort_by_key(|&q| (q == me, q));
                all.dedup();
                let go = |g: &mut Game, k: usize| while let Some(i) = g.bf.iter().position(|m| m.ctrl == all[k] && g.is_commander(m)) {
                    say!(g, "    {} returns to the command zone", g.def(g.bf[i].real()).name);
                    g.leave(i, How::Exile);
                };
                if all.is_empty() { return }
                let k = self.ask_each(me, "Return whose commander to the command zone?", Some(c.src.card), all.len(), |_, k| Pick::Player(all[k]), go);
                if all[k] != me { go(self, k) }
            }
            Fx::Tutor { f, gy, to, may } => {
                let f = &*f.at(c.x);
                if !*gy { self.before_search(me) }
                let from = self.search_from(me);
                let q = &self.pl[me as usize];
                let mut cards: Vec<CardId> = if *gy { q.gy.clone() } else { q.library[from..].to_vec() };
                cards.sort();
                cards.dedup();
                cards.retain(|&k| self.fits(f, &self.card_view(k, me), me, 0));
                // giving up a draw for it: what the card would do now counts, except in a trial
                let least = if self.depth > 0 || self.playout { 1.5 } else { 2.5 };
                let title = match (*gy, to) { (true, _) => "Return which card from your graveyard?", (_, Spot::Hand) => "Put which card from your library into your hand?", (_, Spot::Graveyard) => "Put which card from your library into your graveyard?", _ => "Put which card from your library near its top?" };
                let heads: Vec<Option<CardId>> = cards.iter().map(|&c| Some(c)).collect();
                let sure = if !*gy && *to == Spot::Hand {
                    self.winning_find(me, &heads, &|g, k| { g.take_out(me, cards[k]); g.shuffle_library(me); g.pl[me as usize].hand.push(cards[k]) })
                } else { None };
                let best = if sure.is_some() { sure } else { self.choose_card(me, title, Some(c.src.card), *may, &cards, |g| {
                    let best = if *may && cards.len() == 1 && least > 2.0 { Some((0, g.card_gain(me, cards[0]))) } else { g.pick_card(me, &cards) };
                    best.filter(|b| !*may || b.1 >= least).map(|b| b.0)
                }) };
                let card = best.map(|k| cards[k]);
                if let Some(card) = card {
                    let q = &mut self.pl[me as usize];
                    let l = if *gy { &mut q.gy } else { &mut q.library };
                    let k = l.iter().rposition(|&x| x == card).unwrap();
                    l.remove(k);
                    say!(self, "    {} {}", if *gy { "returns" } else { "finds" }, self.def(card).name);
                }
                if !*gy { self.shuffle_library(me) }
                let Some(card) = card else { return };
                if matches!(to, Spot::Graveyard) { self.to_gy(me, card); return }
                let q = &mut self.pl[me as usize];
                match to {
                    Spot::Hand => q.hand.push(card),
                    Spot::Graveyard => {}
                    Spot::Top => {
                        q.library.push(card);
                        (q.known_top, q.plan) = (true, Some(card));
                    }
                    Spot::ThirdFromTop => {
                        let k = q.library.len().saturating_sub(2);
                        q.library.insert(k, card);
                        q.plan = Some(card);
                    }
                }
            }
            Fx::UntapLands { n } => {
                let n = self.num(n, c).max(0) as usize;
                let mut all: Vec<(i32, u32)> = self.bf.iter().filter(|m| m.ctrl == me && m.tapped && m.types & LAND != 0)
                    .map(|m| (-self.def(m.card).r.mana.iter().map(|a| 2 * a.n - (a.c == "C") as i32).max().unwrap_or(0), m.id)).collect();
                all.sort();
                let ids: Vec<u32> = all.into_iter().map(|x| x.1).collect();
                let ids = if ids.len() > n && self.is_human(me) { self.choose_perms(me, "Untap which lands?", Some(c.src.card), |_| ids.clone(), 0, n, |_| ids[..n].to_vec()) } else { ids };
                for id in ids.into_iter().take(n) { let i = self.idx(id).unwrap(); self.bf[i].wake() }
            }
            Fx::SacrificeUnless { cost, who } => for q in self.players(who, c) {
                // pay, or one of the cheapest few
                let mut own: Vec<(f32, CardId, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.sacrificable(i)).map(|i| (self.perm_value(i), self.bf[i].card, self.bf[i].id)).collect();
                own.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
                let mut seen: Vec<CardId> = vec![];
                if !self.is_human(q) { own.retain(|x| !seen.contains(&x.1) && { seen.push(x.1); seen.len() <= 4 }) }
                let pays = self.can_pay(q, cost, None, 0) as usize;
                let go = |g: &mut Game, k: usize| if k < pays {
                    say!(g, "    {} pays {}", g.name(q), cost.mv());
                    g.pay(q, cost, None, 0);
                } else if let Some(i) = own.get(k - pays).and_then(|x| g.idx(x.2)) {
                    say!(g, "    {} sacrifices {}", g.name(q), g.def(g.bf[i].card).name);
                    g.leave(i, How::Sacrifice);
                };
                let show = |_: &Game, k: usize| own.get(k.wrapping_sub(pays)).map_or_else(|| Pick::Text(format!("Pay {}", cost_text(cost))), |x| Pick::Perm(x.2));
                let k = self.ask_each(q, "Pay, or sacrifice which #?", Some(c.src.card), own.len() + pays, show, go);
                go(self, k);
            },
            Fx::BaseAll { f, n } => {
                let n = self.num(n, c);
                say!(self, "    base power and toughness {n}/{n}");
                for id in self.each(f, c) {
                    let i = self.idx(id).unwrap();
                    let b = self.base_pt(i);
                    (self.bf[i].tset, self.bf[i].sized) = ([n - b[0], n - b[1]], None);
                }
            }
            Fx::RemoveSmall { how, f, tough } => {
                let n = self.num(tough, c);
                let mut ids = self.each(f, c);
                ids.retain(|&id| self.bf[self.idx(id).unwrap()].t <= n);
                self.human_wipe(me, &ids, Some(*how), &|g| g.leave_together(&ids, *how));
                self.leave_together(&ids, *how);
            }
            Fx::AllBecome => self.all_become(me, c.it.id),
            Fx::DrawLater => self.draws.push(me),
            Fx::PutSelf => { self.enter(c.src.card, me, me, 0, false, false, None); }
            _ => unreachable!(),
        }
    }
    /// The targets a pilot tries (`aims`), and its own best enter trigger once more, if the mana for casting it again is there.
    pub(super) fn aims_again(&self, f: &Filter, own: bool, may: bool, fx: &[Fx], c: &Ctx) -> (Vec<u32>, Option<(u32, CardId)>) {
        if matches!(fx[..], [Fx::AllBecome]) { return (self.reflections(c.ctrl), None) }
        let mut few = self.aims(f, own, c);
        // --- blocks (something good: the best of its own as well, not only the three cheapest kinds)
        if own && self.any.bloom && matches!(fx.first(), Some(Fx::Counters { .. } | Fx::Pump { .. } | Fx::Prize)) {
            let mut v: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.side(i) == c.ctrl && self.fits_at(f, i, c.ctrl, c.src.id) && self.targetable(i, c.ctrl) && !c.used.contains(&self.bf[i].id) && !few.contains(&self.bf[i].id)).map(|i| (-self.perm_value(i), self.bf[i].id)).collect();
            v.sort_by(|a, b| a.0.total_cmp(&b.0));
            few.extend(v.into_iter().take(3).map(|x| x.1));
        }
        // --- blocks (what becomes a creature for the turn: one that can attack with it)
        if let Some(Fx::Shape { types, kw, lasting: false, .. }) = fx.first().filter(|_| own && self.active == c.ctrl) {
            if types.contains("creature") {
                let mut seen = vec![];
                let ready: Vec<u32> = (0..self.bf.len()).filter(|&i| { let m = &self.bf[i]; m.ctrl == c.ctrl && !m.tapped && (!m.sick || (m.kw | kw.0) & HASTE != 0) && m.types & CREATURE == 0 && self.fits_at(f, i, c.ctrl, c.src.id) && self.targetable(i, c.ctrl) && !seen.contains(&m.card) && { seen.push(m.card); true } }).map(|i| self.bf[i].id).collect();
                if !ready.is_empty() { few = ready }
            }
        }
        // --- moves (there and back: what gains by entering again, not the cheapest; a Role: the best of its own)
        let back = matches!(fx, [Fx::Remove { how: How::Exile, to: Sel::It }, Fx::Move { .. } | Fx::Later { .. }, ..]);
        if own && (back || matches!(fx.first(), Some(Fx::Dress { .. }))) {
            let mut v: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == c.ctrl && self.fits_at(f, i, c.ctrl, c.src.id) && self.targetable(i, c.ctrl) && !c.used.contains(&self.bf[i].id) && !few.contains(&self.bf[i].id))
                .map(|i| (if back { self.flick_gain(i) } else { self.creature_value(i) }, self.bf[i].id)).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            few.extend(v.into_iter().take(3).map(|x| x.1));
        }
        // (to tap what is borrowed for this turn only keeps it from attacking somebody else)
        if !own && few.iter().any(|&id| self.idx(id).is_some_and(|i| self.idle_tap(i, fx, c.ctrl))) {
            let rest: Vec<u32> = few.iter().copied().filter(|&id| self.idx(id).is_some_and(|i| !self.idle_tap(i, fx, c.ctrl))).collect();
            if may || !rest.is_empty() { few = rest }
        }
        let again = if matches!(fx[..], [Fx::Remove { how: How::Bounce, .. }]) { self.cast_again(c.ctrl, f, c) } else { None };
        if let Some(x) = again { if !few.contains(&x.0) { few.push(x.0) } }
        (few, again)
    }
    /// A creature that p has borrowed and that can still attack for it this turn: this only taps it.
    fn idle_tap(&self, i: usize, fx: &[Fx], p: u8) -> bool {
        let m = &self.bf[i];
        m.ctrl == p && self.active == p && self.phase != Phase::Main2 && m.attacking.is_none() && self.side(i) != p && matches!(fx.first(), Some(Fx::Tap { .. })) && self.can_attack(m)
    }
    /// Something bad ("you may", "up to one target"), and nothing there for it that isn't the pilot's own: does it do without? Some(true): at once,
    /// Some(false): unless one of its own is clearly better as a target (a tie is no reason to weaken or tap them).
    pub(super) fn only_harms_own(&self, f: &Filter, fx: &[Fx], c: &Ctx) -> Option<bool> {
        let mut idle = false;
        for i in 0..self.bf.len() {
            if c.used.contains(&self.bf[i].id) || !self.unwanted(i, c.ctrl) || !self.targetable(i, c.ctrl) || !self.fits_at(f, i, c.ctrl, c.src.id) { continue }
            if !self.idle_tap(i, fx, c.ctrl) { return None }
            idle = true;
        }
        Some(idle)
    }
    /// A trial of `Fx::Aim` with this target.
    pub(super) fn aim_trial(&mut self, id: u32, fx: &'static [Fx], c: &Ctx, again: Option<(u32, CardId)>) {
        let Some(i) = self.idx(id) else { return };
        let me = c.ctrl;
        let mut c = Ctx { it: self.view(i), ..Game::again(c) };
        self.run(fx, &mut c);
        if matches!(fx[..], [Fx::AllBecome]) { self.settle(); return self.strike(me) }
        if let Some((_, card)) = again.filter(|x| x.0 == id) {
            self.settle();
            if let Some(h) = self.pl[me as usize].hand.iter().rposition(|&x| x == card) { let a = Action::Cast(From::Hand(h), 1); if self.depth > 0 && !self.over && self.legal(me, a) { self.act(me, a) } }
        }
    }
    /// What the pilot who casts a spell with `Fx::Aim` would aim it at.
    pub(super) fn aim_first(&self, f: &Filter, own: bool, fx: &'static [Fx], c: &Ctx) -> Option<u32> {
        let (few, again) = self.aims_again(f, own, false, fx, c);
        few.get(self.try_each(c.ctrl, few.len(), |g, k| g.aim_trial(few[k], fx, c, again))).copied()
    }
    /// The permanent of p's with the best enter trigger that p can cast again this turn after a bounce. Real games only.
    fn cast_again(&self, p: u8, f: &Filter, c: &Ctx) -> Option<(u32, CardId)> {
        if self.depth > 0 || self.is_human(p) || self.active != p || !matches!(self.phase, Phase::Main1 | Phase::Main2) { return None }
        let (w, mana) = (self.weights(p), self.mana_available(p));
        (0..self.bf.len()).filter(|&i| { let m = &self.bf[i]; m.ctrl == p && m.owner == p && m.id != c.src.id && !self.stays_away(i) && m.attached == 0 && self.def(m.card).mv <= mana && self.fits_at(f, i, p, c.src.id) && self.targetable(i, p) })
            .map(|i| { let m = &self.bf[i]; (self.def(m.card).r.trig.iter().filter(|t| t.on == Ev::EnterSelf).map(|t| self.fx_worth(p, m.id, &t.fx, &w)).sum::<f32>(), m.id, m.card) })
            .filter(|x| x.0 > 0.5).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| (x.1, x.2))
    }
    /// The targets worth trying: the best of the opponents' and the cheapest of our own, the likelier side first.
    fn aims(&self, f: &Filter, own: bool, c: &Ctx) -> Vec<u32> {
        let w = self.weights(c.ctrl);
        let (mut mine, mut theirs): (Vec<(f32, CardId, u32)>, Vec<(f32, CardId, u32)>) = (vec![], vec![]);
        for i in 0..self.bf.len() {
            if !self.fits_at(f, i, c.ctrl, c.src.id) || !self.targetable(i, c.ctrl) || c.used.contains(&self.bf[i].id) { continue }
            let (m, v) = (&self.bf[i], self.perm_value(i));
            if self.side(i) == c.ctrl { mine.push((v, m.card, m.id)) } else { theirs.push((-(w[self.side(i) as usize] + 0.15) * v, m.card, m.id)) }
        }
        let pick = |v: &mut Vec<(f32, CardId, u32)>, n: usize| -> Vec<u32> {
            v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.2.cmp(&b.2)));
            let mut seen: Vec<CardId> = vec![];
            v.retain(|x| !seen.contains(&x.1) && { seen.push(x.1); seen.len() <= n });
            v.iter().map(|x| x.2).collect()
        };
        let (a, b) = (pick(&mut mine, if own { 3 } else { 1 }), pick(&mut theirs, 3));
        if own { [a, b].concat() } else { [b, a].concat() }
    }
    /// p reveals cards until n of them are `ok`; those enter, the rest is shuffled in or goes to the bottom. A pilot's trial knows what
    /// is in the library but not the order: it gets typical ones, neither the best nor the worst.
    pub(super) fn reveal_until(&mut self, p: u8, n: usize, bottom: bool, ok: impl Fn(&Card) -> bool) {
        let mut found: Vec<CardId> = vec![];
        let mut rest = vec![];
        if self.depth > 0 {
            let mut all: Vec<CardId> = self.pl[p as usize].library.iter().copied().filter(|&k| ok(self.def(k))).collect();
            all.sort_by_key(|&k| (self.def(k).mv, k));
            let n = n.min(all.len());
            found.extend((0..n).map(|i| all[(2 * i + 1) * all.len() / (2 * n)]));
            for k in &found {
                let l = &mut self.pl[p as usize].library;
                let i = l.iter().position(|x| x == k).unwrap();
                l.remove(i);
            }
        } else {
            while found.len() < n {
                let Some(k) = self.pop_top(p) else { break };
                if ok(self.def(k)) { found.push(k) } else { rest.push(k) }
            }
        }
        if self.log.is_some() { say!(self, "    {} reveals {}", self.name(p), if found.is_empty() { "nothing that fits".into() } else { found.iter().map(|&k| self.def(k).name.as_str()).collect::<Vec<_>>().join(", ") }) }
        for k in found { self.place = Some(Place::Library); self.enter(k, p, p, 0, false, false, None); }
        if bottom { self.to_bottom(p, rest) } else {
            self.pl[p as usize].library.extend(rest);
            self.shuffle_library(p);
        }
    }
    /// Synthetic Destiny's second half.
    pub(super) fn creatures_return(&mut self) {
        for (p, n) in std::mem::take(&mut self.returns) {
            if self.pl[p as usize].alive { self.reveal_until(p, n as usize, false, |d| d.types & CREATURE != 0) }
        }
    }
    pub(super) fn phase_in(&mut self, p: u8) {
        if self.phased.is_empty() { return }
        let (now, later): (Vec<Phased>, Vec<Phased>) = std::mem::take(&mut self.phased).into_iter().partition(|x| x.ctrl == p);
        self.phased = later;
        for m in now.into_iter().flat_map(|x| x.perms) {
            if self.pl[m.owner as usize].alive && self.pl[m.ctrl as usize].alive { self.bf.push(m) }
        }
        self.refresh();
    }
    pub(super) fn draw_later(&mut self) {
        for p in std::mem::take(&mut self.draws) {
            // --- xyris and ivy
            if p & xyris::UP_TO_TWO != 0 { self.draw_two(p & !xyris::UP_TO_TWO); continue }
            if self.pl[p as usize].alive { self.draw(p, 1) }
        }
        self.settle();
    }
    /// Sphinx of the Second Sun: untap, upkeep, draw.
    pub(super) fn beginning_again(&mut self, p: u8) {
        say!(self, "  an additional beginning phase");
        self.phase_in(p);
        let held = if self.any.stay { self.kept_tapped(p) } else { vec![] };
        for m in self.bf.iter_mut().filter(|m| m.ctrl == p && m.tapped && !held.contains(&m.id)) {
            if m.stun > 0 { m.stun -= 1 } else { m.tapped = false }
        }
        let v = self.card_view(self.deck(p).commander, p);
        self.emit(Ev::Upkeep, v, p);
        self.emit(Ev::AnyUpkeep, v, p);
        self.settle();
        self.tick_suspended();
        self.draw_later();
        if self.over || !self.pl[p as usize].alive { return }
        // --- staples
        if self.any.zones && self.no_draw_step(p) { return }
        self.step_draw = Some(p);
        self.draw(p, 1);
        self.step_draw = None;
        self.emit(Ev::DrawStep, v, p);
        self.settle();
    }
    /// Cards that don't stay in a graveyard: however one got there, its owner shuffles it, or all of the graveyard, into the library before anybody acts again.
    /// (By the rules that is a trigger for most, so an instant could still take it out in response: not here. For Blightsteel Colossus it is what happens instead, and nobody sees it lie there.)
    pub(super) fn reshuffle(&mut self) {
        for p in 0..self.pl.len() {
            if !self.pl[p].reshuffle { continue }
            while let Some(k) = self.pl[p].gy.iter().position(|&k| self.def(k).r.reshuffle) {
                let card = self.pl[p].gy.remove(k);
                say!(self, "    {} is shuffled into the library", self.def(card).name);
                self.pl[p].library.push(card);
                self.shuffle_library(p as u8);
            }
            if let Some(&card) = self.pl[p].gy.iter().find(|&&k| self.def(k).r.reshuffle_all) {
                say!(self, "    {}: the whole graveyard of {} is shuffled into the library", self.def(card).name, self.name(p as u8));
                // (it lay there itself, for whoever sees cards leave a graveyard; a commander left there may go home instead)
                if self.any.exhumes { self.watch_piles() }
                let mut all = std::mem::take(&mut self.pl[p].gy);
                self.call_home(p as u8, &mut all);
                self.pl[p].library.extend(all);
                self.shuffle_library(p as u8);
            }
        }
    }
    /// How many cards lie on top of the one p put there, if it is among the top three.
    pub fn planned(&self, p: u8) -> Option<usize> {
        let q = &self.pl[p as usize];
        q.plan.and_then(|c| q.library.iter().rev().take(3).position(|&x| x == c))
    }
    pub(super) fn plan_gone(&mut self, p: u8, popped: Option<CardId>) {
        if self.pl[p as usize].plan == popped { self.pl[p as usize].plan = None }
    }
    /// Cards and permanents on their way to p, for `own`.
    pub fn upcoming(&self, p: u8) -> f32 {
        let mut v = 0.0;
        if self.pl[p as usize].plan.is_some() {
            // the hand counts it once it is there; a drawn card replaces another one
            if let Some(k) = self.planned(p) { v += 1.7 - 0.2 * k as f32 }
        }
        if !self.phased.is_empty() { v += self.phased.iter().filter(|x| x.side == p).map(|x| 0.9 * x.value).sum::<f32>() }
        if !self.draws.is_empty() { v += 1.9 * self.draws.iter().filter(|&&q| q == p).count() as f32 }
        if !self.returns.is_empty() {
            let left = self.pl[p as usize].library.iter().filter(|&&k| self.def(k).types & CREATURE != 0).count() as i32;
            v += 9.0 * self.returns.iter().filter(|r| r.0 == p).map(|r| r.1).sum::<i32>().min(left) as f32;
        }
        v
    }

    /// It phases out with what is attached to it.
    pub(super) fn phase_out(&mut self, id: u32) {
        let Some(i) = self.idx(id) else { return };
        let (ctrl, side) = (self.bf[i].ctrl, self.side(i));
        // (without what it could still do in this turn's attack)
        let phase = std::mem::replace(&mut self.phase, Phase::Main2);
        let value = self.perm_value(i);
        self.phase = phase;
        say!(self, "    {} phases out", self.def(self.bf[i].card).name);
        let (mut perms, rest): (Vec<Perm>, Vec<Perm>) = std::mem::take(&mut self.bf).into_iter().partition(|m| m.id == id || m.attached == id);
        self.bf = rest;
        for m in &mut perms { m.attacking = None }
        self.phased.push(Phased { ctrl, side, perms, value });
    }

    // ---- counterspells
    /// The counterspell q would use on this spell of p's: soft and narrow ones first. Soft ones only if p can't pay.
    pub(super) fn counterspell(&self, q: u8, p: u8, v: &View) -> Option<usize> {
        let h = &self.pl[q as usize].hand;
        (0..h.len()).filter(|&k| self.def(h[k]).hold && (self.legal(q, Action::Cast(From::Hand(k), 0)) || self.other_way(q, k))).filter_map(|k| {
            let d = self.def(h[k]);
            // --- names4
            if self.only_snatch && d.r.stutters { return None }
            if let Some(f) = &d.r.snatch { return self.fits(f, v, q, 0).then_some((0, 98, k)) }
            if self.only_snatch && !d.r.banishes { return None }
            // --- staples
            if self.any.staples && !self.answer_ok(q, k) { return None }
            // --- named3 (what it fits only for its other cost has to be paid so)
            if d.r.gift_counter && !self.first_counter(&d.r, q, v) && !self.legal(q, Action::Cast(From::Hand(k), 1)) { return None }
            // --- sets
            if d.cost.x > 0 { return self.dear_enough(q, p, v, k).map(|_| (if self.any.staples { self.answer_tier(q, p, v, k) } else { 0 }, 99, k)) }
            let (unless, answer) = d.r.spell.iter().find_map(|fx| match fx { Fx::Counter { f, unless, answer, .. } if self.fits(f, v, q, 0) => Some((unless, *answer)), _ => None })?;
            if let Some(n) = unless {
                // casting it can change the price (a Bird for a noncreature spell)
                let mut g = self.probe();
                g.on_cast(g.card_view(h[k], q), q, 0, false);
                g.settle();
                if self.can_pay(p, &g.tax(q, h[k], n, 0), None, 0) { return None }
            }
            Some((if self.any.staples { self.answer_tier(q, p, v, k) } else { 0 }, if answer { d.mv } else { 99 }, k))
        }).min().map(|x| x.2)
    }
    pub(super) fn tax(&self, q: u8, card: CardId, n: &Num, x: i32) -> Cost {
        Cost { g: self.num(n, &Ctx { x, ..self.ctx(q, self.card_view(card, q)) }).clamp(0, 255) as u8, ..Cost::default() }
    }
    /// q's counterspell `k`, cast for x, resolved against a spell of p's: does p pay for it?
    pub(super) fn pays_off(&mut self, q: u8, k: CardId, p: u8, x: i32) -> bool {
        // --- named5
        if self.any.named && !self.def(k).r.banishes && self.shushes(p) { (self.countered_by, self.rebuffed, self.delayed) = (None, false, 0); return true }
        for fx in &self.def(k).r.spell {
            let Fx::Counter { unless, exile, paid, .. } = fx else { continue };
            self.countered_by = Some((q, *exile));
            // --- named
            self.named.seized = self.def(k).r.commandeers || self.def(k).r.flips && { let won = self.rng.below(2) == 0; say!(self, "    {} {} the flip", self.name(q), if won { "wins" } else { "loses" }); won };
            self.rebuffed = self.def(k).r.rebuffs;
            // --- named3
            self.named.third.lapsed = self.def(k).r.lapses;
            // --- names4
            self.named.four.tucks = self.def(k).r.tucks;
            // --- vren
            self.delayed = self.def(k).r.delays;
            if self.def(k).r.or_hand && self.hand_for_it(p, k) { (self.countered_by, self.rebuffed, self.delayed) = (None, false, 0); return true }
            let Some(n) = unless else { return false };
            let cost = self.tax(q, k, n, x);
            // --- axonil (lands that hurt: not for more life than the spell is worth)
            if self.barbed > 0 && !self.is_human(p) && self.toll_worth(p, &cost, None) > self.stack.last().map_or(0.0, |s| s.mv as f32 + 2.0) { return false }
            if !self.can_pay(p, &cost, None, 0) || self.is_human(p) && !self.choose_may(p, &format!("Pay {} so that your spell isn't countered?", cost.g), Some(k), |_| true) { return false }
            say!(self, "    {} pays {}", self.name(p), cost.g);
            self.pay(p, &cost, None, 0);
            self.countered_by = None;
            self.rebuffed = false;
            let mut c = self.ctx(q, self.card_view(k, q));
            c.x = x;
            self.run(paid, &mut c);
            self.settle();
            return true;
        }
        false
    }
    /// The spell on top of the stack is a counterspell aimed at one of q's: is that worth saving?
    pub(super) fn wants_back(&self, q: u8) -> bool {
        let n = self.stack.len();
        let Some(s) = n.checked_sub(2).map(|k| self.stack[k]).filter(|s| s.ctrl == q) else { return false };
        let w = self.weights(q);
        let mut g = self.probe();
        g.stack.truncate(n - 2);
        g.resolve_spell_inner(q, s.card, s.x, false);
        g.settle();
        g.score(q, &w) - self.score(q, &w) > 2.0
    }
    /// Guile: the countered spell is exiled, and `by` may cast it for free.
    pub(super) fn steal_spell(&mut self, by: u8, card: CardId, owner: u8) {
        if self.over { return }
        if !self.pl[by as usize].alive || !self.cast_one(by, &mut vec![(card, owner)], 99, After::Graveyard) {
            if self.deck(owner).leads(card) { self.go_home(owner, card) } else { self.pl[owner as usize].gone.push(card) }
        }
        self.settle();
    }

    // ---- timing
    pub(super) fn unblocked_of(&self, p: u8) -> Vec<usize> {
        self.unblocked.iter().filter_map(|&id| self.idx(id)).filter(|&i| self.bf[i].ctrl == p && self.bf[i].attacking.is_some()).collect()
    }
    /// The unblocked attacker that sneak returns: the cheapest.
    pub(super) fn returnable(&self, p: u8) -> Option<usize> {
        self.unblocked_of(p).into_iter().min_by(|&a, &b| self.perm_value(a).total_cmp(&self.perm_value(b)))
    }
    pub(super) fn emit_attack_with(&mut self, att: &[(u32, u8)]) {
        let p = self.active;
        // --- named5
        if self.any.named { self.attack_from_below(att) }
        // --- blocks
        if self.any.eminent || self.any.loans || self.any.lasting { let of: Vec<View> = att.iter().filter_map(|a| self.idx(a.0)).map(|i| self.view(i)).collect(); self.emit_once(Ev::AttackWith, &of, p) }
        for i in 0..self.bf.len() {
            let (id, ctrl) = (self.bf[i].id, self.bf[i].ctrl);
            let d = self.def(self.bf[i].card);
            if d.trig_mask & 1 << Ev::AttackWith as u32 == 0 || self.bf[i].blank { continue }
            for (k, t) in d.r.trig.iter().enumerate() {
                if t.on != Ev::AttackWith { continue }
                // --- blocks (eminence: the same trigger once for each zone)
                if t.zone != Zone::Battlefield { continue }
                // --- sephiroth ("triggers only once each turn")
                if t.once && self.bf[i].used >> sets::ability(&d.r.trig, k) & 1 == 1 { continue }
                if let Some(v) = att.iter().filter_map(|a| self.idx(a.0)).map(|j| self.view(j)).find(|v| self.fits(&t.f, v, ctrl, id)) {
                    let src = self.view(i);
                    // --- events (what it asks has to be true now as well)
                    let (n, x) = (att.len() as i32, self.bf[i].x);
                    if t.cond.as_ref().is_some_and(|c| !self.cond(c, &Ctx { it: v, that: p, n, x, ..self.ctx(ctrl, src) })) { continue }
                    for _ in 0..1 + self.again_by(Ev::AttackWith, &v, &src, ctrl) { self.queue.push(Pending { src, ctrl, idx: k as u8, it: v, that: p, n, x }) }
                    if t.once { self.bf[i].used |= 1 << sets::ability(&d.r.trig, k) }
                }
            }
        }
    }
    /// ... and what waits for that in a graveyard (Persistent Marshstalker).
    pub(super) fn attack_from_below(&mut self, att: &[(u32, u8)]) {
        let p = self.active;
        for q in 0..self.pl.len() as u8 {
            if !self.pl[q as usize].gy_cards || !self.pl[q as usize].alive { continue }
            for j in 0..self.pl[q as usize].gy.len() {
                let c = self.pl[q as usize].gy[j];
                if !self.hot(c).gy_trig { continue }
                for (k, t) in self.def(c).r.trig.iter().enumerate() {
                    if t.zone != Zone::Graveyard || t.on != Ev::AttackWith { continue }
                    let src = self.card_view(c, q);
                    let Some(v) = att.iter().filter_map(|a| self.idx(a.0)).map(|i| self.view(i)).find(|v| self.fits(&t.f, v, q, 0)) else { continue };
                    let n = att.len() as i32;
                    if t.cond.as_ref().is_some_and(|k| !self.cond(k, &Ctx { it: v, that: p, n, ..self.ctx(q, src) })) { continue }
                    // (what comes back attacking attacks whom that one attacks)
                    let to = att.iter().find(|a| a.0 == v.id).map_or(p, |a| a.1);
                    self.queue.push(Pending { src, ctrl: q, idx: k as u8, it: v, that: to, n, x: 0 });
                }
            }
        }
    }
    /// The next player's last chance for instants whose effect comes at the end step.
    pub(super) fn before_end_step(&mut self) {
        if self.over { return }
        let Some(&p) = self.opps(self.active).first() else { return };
        if self.is_human(p) { return self.human_before_end(p) }
        if !self.pl[p as usize].hand.iter().any(|&k| self.def(k).r.before_end) { return }
        self.ending = true;
        let r = self.ranked(p, self.actions(p, true).into_iter().filter(|a| matches!(a, Action::Cast(..))).collect());
        self.ending = false;
        if let Some(&(v, a)) = r.first() {
            if v > 0.05 {
                say!(self, " {} before the end step:", self.name(p));
                self.act(p, a);
            }
        }
    }
    /// Is this the moment the pilot has in mind for the card? (A person decides alone.)
    pub(crate) fn time_for(&self, p: u8, c: CardId, instant: bool) -> bool {
        if self.is_human(p) && !self.ending { return true }
        let r = &self.def(c).r;
        // --- vren
        if r.strips && self.ending && !self.lacks_land(p) { return false }
        // --- staples
        if self.any.staples && !self.staple_time(p, c) { return false }
        if self.ending || (instant && r.before_end) { return self.ending && r.before_end && r.wait.as_ref().map_or(true, |k| self.cond(k, &self.ctx(p, self.card_view(c, p)))) }
        if r.snatch.is_some() && !self.snatcher_time(p, instant) { return false }
        // --- xyris and ivy
        if self.any.feast && (self.wheel_waits(p, &r.spell) || self.feast_waits(p, c)) { return false }
        if let Some(k) = &r.wait { if !self.cond(k, &self.ctx(p, self.card_view(c, p))) { return false } }
        true
    }

    // ---- searching
    /// The card (index) that p would like most in hand, and how much. For real it is tried out: what casting it does with everything
    /// untapped and one more land. Within a trial its general worth will do.
    pub(super) fn pick_card(&self, p: u8, cards: &[CardId]) -> Option<(usize, f32)> {
        let quick = self.depth > 0 || self.playout || cards.len() < 2;
        let v = |c: CardId| self.wished(p, c) + if quick { self.want(p, c) + self.combo_gain(p, c) } else { self.card_gain(p, c) + self.loop_gain(p, c) + RARE * self.rare_gain(p, c) };
        cards.iter().enumerate().map(|(k, &c)| (k, v(c))).fold(None, |b: Option<(usize, f32)>, x| match b { Some(y) if y.1 >= x.1 => Some(y), _ => Some(x) })
    }
    pub(super) fn card_gain(&self, p: u8, c: CardId) -> f32 {
        let d = self.def(c);
        let q = &self.pl[p as usize];
        let want = self.want(p, c);
        if d.types & LAND != 0 {
            let lands = self.bf.iter().filter(|m| m.ctrl == p && m.types & LAND != 0).count() + q.hand.iter().filter(|&&k| self.def(k).types & LAND != 0).count();
            return want + if q.fees { self.land_worth(p, c) } else { 0.0 } + if lands < 4 { 6.0 } else if lands < 6 { 2.0 } else { 0.0 };
        }
        if d.hold { return want + 0.5 }
        let mut g = self.probe();
        (g.active, g.phase) = (p, Phase::Main2);
        for m in g.bf.iter_mut().filter(|m| m.ctrl == p) { (m.tapped, m.sick) = (false, false) }
        g.pl[p as usize].pool[self.deck(p).colors.trailing_zeros().min(5) as usize] += 1;
        g.pl[p as usize].hand.push(c);
        let w = self.weights(p);
        let base = g.score(p, &w);
        let from = From::Hand(q.hand.len());
        let top = if d.cost.x > 0 || d.r.multikicker.is_some() { g.max_x(p, c, from).min(4) } else { 1 };
        let best = (0..=top).map(|x| Action::Cast(from, x)).filter(|&a| g.legal(p, a)).map(|a| {
            let mut h = g.probe();
            h.act(p, a);
            // the last piece of a combo is worth what the combo does
            let done = self.deck(p).combos.iter().filter(|&&k| !self.db.combos[k].triggered && self.db.combos[k].need.iter().any(|n| n.cards.contains(&c)) && h.legal(p, Action::Combo(k)));
            let most = done.map(|&k| { let mut x = h.probe(); x.act(p, Action::Combo(k)); x.score(p, &w) }).fold(f32::MIN, f32::max);
            h.score(p, &w).max(most) - base
        }).fold(f32::MIN, f32::max);
        if best == f32::MIN { 0.5 * want } else { want + best.max(-1.0) }
    }
}
