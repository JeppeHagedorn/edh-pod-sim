//! Modified creatures (equipped, enchanted by their controller, or with a counter of any kind) and what Sephiroth and his company do with
//! them; a commander that rests in the graveyard; damage sent back; an enduring story. A child module of game.rs.
use super::*;
use crate::human::{no_yes, or_none};
use crate::say;

/// Targets that are tried out: so many of the likeliest.
const TRIED: usize = 5;
/// `Playable::by` of a card that Brynhildr exiled: it comes back with her next chapters.
pub(crate) const CHAINED: u32 = u32::MAX - 77;

/// What was on a permanent as it left the battlefield (Zack Fair hands it on).
#[derive(Clone)]
pub struct Relic { id: u32, counters: i32, charge: i32, cells: i32, stun: i32, shields: i32, ckw: u64, finality: bool, gear: Vec<u32> }

impl Game {
    // ---- modified
    /// (at the end of `refresh`) `MODIFIED` for the creatures that are.
    pub(super) fn modify(&mut self) {
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            if m.types & CREATURE != 0 && Self::marked(m) { self.bf[i].kw |= MODIFIED }
        }
        for k in 0..self.bf.len() {
            let (to, ctrl) = (self.bf[k].attached, self.bf[k].ctrl);
            if to == 0 { continue }
            let aura = self.hot(self.bf[k].card).aura;
            if let Some(i) = self.idx(to).filter(|&i| self.bf[i].types & CREATURE != 0 && (!aura || self.bf[i].ctrl == ctrl)) { self.bf[i].kw |= MODIFIED }
        }
    }
    /// A counter of any kind.
    pub(super) fn marked(m: &Perm) -> bool {
        m.counters != 0 || m.charge > 0 || m.pairs > 0 || m.cells > 0 || m.stun > 0 || m.shields > 0 || m.age > 0 || m.ckw != 0 && !m.common || m.finality || !m.marks.is_empty()
    }
    /// The counters that a snapshot has no number for: "cell, shield".
    pub(crate) fn other_counters(m: &Perm) -> String {
        let mut v: Vec<String> = vec![];
        for (n, what) in [(m.cells, "cell"), (m.shields, "shield"), (m.stun, "stun"), (m.finality as i32, "finality")] { if n > 0 { v.push(if n > 1 { format!("{n} {what}") } else { what.into() }) } }
        if m.ckw != 0 && !m.common { v.extend((0..64).filter(|k| m.ckw >> k & 1 == 1).map(|k| keyword_name(1 << k).replace('_', " "))) }
        for (k, n) in &m.marks { v.push(if *n > 1 { format!("{n} {}", k.0) } else { k.0.into() }) }
        // --- vren
        if m.ring.is_some() { v.push("Ring-bearer".into()) }
        v.join(", ")
    }
    /// A counter of p's choice comes off this permanent.
    pub(super) fn uncount(&mut self, p: u8, i: usize) {
        let m = &self.bf[i];
        let of: Vec<(&str, bool)> = vec![("a -1/-1 counter", m.counters < 0 || m.pairs > 0), ("a stun counter", m.stun > 0), ("a cell counter", m.cells > 0), ("a +1/+1 counter", m.counters > 0),
            ("another counter", m.charge > 0), ("a shield counter", m.shields > 0), ("a keyword counter", m.ckw != 0), ("one more counter", !m.marks.is_empty())];
        let of: Vec<&str> = of.into_iter().filter(|x| x.1).map(|x| x.0).collect();
        // (a cell counter does nothing but modify: it goes first, unless it is the only one)
        let k = self.ask_by(p, "Remove which counter?", Some(m.card), of.len(), |_, k| Pick::Text(of[k].into()), |_| 0);
        let Some(&what) = of.get(k) else { return };
        say!(self, "    removes {what} from {}", self.def(self.bf[i].card).name);
        let m = &mut self.bf[i];
        match what {
            "a -1/-1 counter" => if m.counters < 0 { m.counters += 1 } else { m.pairs -= 1; m.counters += 1 },
            "a stun counter" => m.stun -= 1,
            "a cell counter" => m.cells -= 1,
            "a +1/+1 counter" => m.counters -= 1,
            "another counter" => m.charge -= 1,
            "a shield counter" => m.shields -= 1,
            "one more counter" => { m.marks[0].1 -= 1; m.marks.retain(|x| x.1 > 0) }
            _ => m.ckw &= m.ckw - 1,
        }
    }
    pub(super) fn countable(&self, p: u8) -> bool { self.bf.iter().any(|m| m.ctrl == p && Self::marked(m)) }
    /// (cost) A counter from a permanent of p's: from where it does least.
    pub(super) fn pay_counter(&mut self, p: u8, about: CardId) {
        let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == p && Self::marked(&g.bf[i])).collect::<Vec<_>>();
        let i = self.choose_perm(p, "Remove a counter from which #?", Some(about), false, of, |g| {
            let cost = |i: usize| {
                let m = &g.bf[i];
                if m.stun > 0 || m.counters < 0 { return -5.0 }
                let all = m.counters.max(0) + m.charge + m.cells;
                // the last one makes a creature unmodified (or kills it)
                let last = m.types & CREATURE != 0 && all == 1 && m.kw & MODIFIED != 0;
                let body = m.types & CREATURE != 0 && m.counters > 0 && m.cells == 0;
                if m.types & PLANESWALKER != 0 || body && m.t <= 1 { return 50.0 }
                (if body { 1.0 } else if m.types & CREATURE == 0 { 0.8 } else { 0.3 }) + if last { 0.6 } else { 0.0f32 }
            };
            of(g).into_iter().min_by(|&a, &b| cost(a).total_cmp(&cost(b)))
        });
        if let Some(i) = i { self.uncount(p, i) }
    }
    pub(super) fn relic(&mut self, m: &Perm) {
        self.relic = Some(Relic { id: m.id, counters: m.counters, charge: m.charge, cells: m.cells, stun: m.stun, shields: m.shields, ckw: m.ckw, finality: m.finality,
            gear: self.bf.iter().filter(|x| x.attached == m.id && !self.hot(x.card).aura).map(|x| x.id).collect() });
    }
    /// Does this trigger look at its own creature's power (Krenko, Vincent)? Whatever makes that bigger goes first.
    pub(super) fn sized(&self, q: &Pending) -> bool { q.idx < 32 && self.def(q.src.card).sized >> q.idx & 1 == 1 }
    /// The order in which the attacking player puts its triggers on the stack: counters first, then what counts modified creatures, then
    /// Sephiroth, then what goes by its own power, and last what untaps them.
    fn attack_rank(&self, q: &Pending) -> u8 {
        let Some(t) = self.def(q.src.card).r.trig.get(q.idx as usize) else { return 0 };
        let has = |ok: &dyn Fn(&Fx) -> bool| t.fx.iter().any(ok);
        if has(&|f| matches!(f, Fx::Cells { .. })) { 4 } else if has(&|f| matches!(f, Fx::MoreCombats { .. } | Fx::ExtraCombat)) { 6 } else if self.sized(q) { 5 }
            else if has(&|f| matches!(f, Fx::Mark { fx, .. } if fx.iter().any(|f| matches!(f, Fx::Damage { .. })))) { 2 } else if self.pays_energy(q) { 1 } else { 0 }
    }
    pub(super) fn stack_attack(&mut self, p: u8) {
        let mut l = std::mem::take(&mut self.queue);
        l.sort_by_key(|q| self.attack_rank(q));
        // Krenko, not modified yet, modifies himself if he goes first: the cell counter is then free for another creature
        let first = |q: &Pending| self.sized(q) && self.idx(q.src.id).is_some_and(|i| self.bf[i].kw & MODIFIED == 0) && self.def(q.src.card).r.trig[q.idx as usize].fx.iter().any(|f| matches!(f, Fx::Counters { to: Sel::Src, .. }));
        if self.depth == 0 && l.iter().any(|q| self.attack_rank(q) == 4) && l.iter().any(first) {
            let mut early = l.clone();
            early.sort_by_key(|q| if first(q) { 0 } else { self.attack_rank(q) });
            self.queue = l.clone();
            self.before_blocks = true;
            if self.try_fight(p, 2, |g, k| if k == 1 { g.queue = early.clone() }) == 1 { l = early }
        }
        self.queue = l;
    }

    // ---- cards from library and graveyard into exile
    /// One or more cards went into exile from p's library or graveyard.
    pub(super) fn hoarded(&mut self, p: u8) {
        if !self.any.cells { return }
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            if m.ctrl != p || m.blank || !self.def(m.card).r.hoards { continue }
            let Some(k) = self.def(m.card).r.trig.iter().position(|t| t.on == Ev::Miracle) else { continue };
            let v = self.view(i);
            // (what triggers while the attack's triggers resolve resolves before the rest of them)
            self.queue.insert(0, Pending { src: v, ctrl: p, idx: k as u8, it: v, that: p, n: 0, x: 0 });
        }
    }

    // ---- an enduring story
    pub(super) fn stories(&mut self) {
        for i in 0..self.bf.len() {
            let (card, p) = (self.bf[i].card, self.bf[i].ctrl);
            if self.bf[i].blank || !self.def(card).r.storied || self.pl[p as usize].story { continue }
            let n = (0..self.bf.len()).filter(|&k| self.bf[k].ctrl == p && (self.bf[k].types & ARTIFACT != 0 || self.view(k).legendary || !self.def(self.bf[k].card).r.chapters.is_empty())).count();
            if n >= 3 {
                self.pl[p as usize].story = true;
                say!(self, "    {} has an enduring story", self.name(p));
            }
        }
    }

    // ---- the commander in the graveyard
    /// p's commander died: does it stay in the graveyard?
    pub(super) fn rests(&mut self, p: u8, card: CardId) -> bool {
        let title = self.titled(p, || format!("Leave {} in your graveyard? (Else it goes to the command zone.)", self.def(card).name));
        let stays = self.choose_may(p, &title, Some(card), |g| g.better_there(p, card));
        if stays {
            say!(self, "    {} stays in the graveyard", self.def(card).name);
            (self.pl[p as usize].rests, self.astray) = (true, true);
        }
        stays
    }
    /// Its own ability is cheaper than the command zone, if there will be something to sacrifice for it.
    fn better_there(&self, p: u8, card: CardId) -> bool {
        let Some(a) = self.def(card).r.act.iter().find(|a| a.zone == Zone::Graveyard) else { return false };
        let again = self.def(card).mv + self.pl[p as usize].tax;
        let left = self.bf.iter().filter(|m| m.ctrl == p && m.types & CREATURE != 0).count();
        let ready = self.bf.iter().any(|m| m.ctrl == p && m.types & CREATURE != 0 && m.kw & MODIFIED != 0);
        a.cost.mv() + 1 < again && (ready || left > 0 || self.pl[p as usize].hand.iter().any(|&c| self.def(c).types & CREATURE != 0 && self.def(c).mv <= 3))
    }

    /// The ability that brings a card back from the graveyard, tapped.
    pub(super) fn rises(&self, a: Action) -> bool {
        let Action::GyAbility(g, k) = a else { return false };
        self.any.cells && (0..self.pl.len()).any(|p| self.pl[p].gy.get(g).is_some_and(|&c| self.def(c).r.act.get(k as usize).is_some_and(|a| matches!(a.fx.first(), Some(Fx::Rise))
            // (a creature that dies in this fight anyway is the best price)
            && !a.sac_f.as_ref().is_some_and(|f| !self.fights.is_empty() && self.fodder(p as u8, f, 0).first().is_some_and(|&x| self.falls(x))))))
    }
    /// Back from the graveyard for a modified creature that is about to die.
    pub(super) fn last_rise(&self, p: u8, doomed: &[u32]) -> Vec<Action> {
        let mut v = vec![];
        for (g, &c) in self.pl[p as usize].gy.iter().enumerate() {
            for (k, a) in self.def(c).r.act.iter().enumerate() {
                let a_ = Action::GyAbility(g, k as u8);
                if self.rises(a_) && a.sac_f.as_ref().is_some_and(|f| self.fodder(p, f, 0).iter().any(|x| doomed.contains(x))) && self.legal(p, a_) { v.push(a_) }
            }
        }
        v
    }
    /// Does this creature die in the fight, as far as can be seen?
    pub(super) fn falls(&self, id: u32) -> bool {
        let Some(m) = self.idx(id).map(|i| &self.bf[i]) else { return false };
        if m.kw & INDESTRUCTIBLE != 0 { return false }
        let foes: Vec<&Perm> = self.fights.iter().filter(|f| f.0 == id).flat_map(|f| &f.1).chain(self.fights.iter().filter(|f| f.1.contains(&id)).map(|f| &f.0)).filter_map(|&x| self.idx(x)).map(|i| &self.bf[i]).collect();
        foes.iter().any(|x| x.kw & DEATHTOUCH != 0 && x.p > 0) || !foes.is_empty() && foes.iter().map(|x| hits_for(x)).sum::<i32>() >= m.t - m.dmg
    }
    /// The creature whose attack makes the modified ones big, if it could attack.
    fn leads_sevens(&self, m: &Perm) -> Option<[i32; 2]> {
        if m.blank { return None }
        self.def(m.card).r.trig.iter().filter(|t| t.on == Ev::AttackSelf).flat_map(|t| &t.fx).find_map(|f| if let Fx::Cells { pt } = f { Some(*pt) } else { None })
    }
    /// Attacks that only make sense with the sizes that the creatures will have.
    pub(crate) fn attacks_as_sevens(&self, out: &mut Vec<Vec<(u32, u8)>>) {
        let p = self.active;
        let Some((id, pt)) = self.bf.iter().filter(|m| m.ctrl == p && self.can_attack(m)).find_map(|m| Some((m.id, self.leads_sevens(m)?))) else { return };
        if self.bf.iter().filter(|m| self.can_attack(m)).count() < 2 { return }
        let mut g = self.probe();
        let on = g.bf.iter().filter(|m| g.can_attack(m) && m.id != id && m.kw & MODIFIED == 0 && m.p < pt[0]).max_by_key(|m| (m.kw & (FLYING | UNBLOCKABLE | TRAMPLE | DOUBLE) != 0, std::cmp::Reverse(m.p), m.id)).map(|m| m.id);
        g.seven(p, pt, on);
        for mut o in g.attacks_now() {
            if o.is_empty() { continue }
            if !o.iter().any(|x| x.0 == id) { let q = o[0].1; o.push((id, q)) }
            if !out.contains(&o) { out.push(o) }
        }
    }
    /// Is this Equipment good for the attack itself: what its bearer brings by attacking, or that it is modified then?
    pub(crate) fn arms(&self, p: u8, gear: CardId) -> bool {
        self.def(gear).r.trig.iter().any(|t| t.on == Ev::Attack) || self.bf.iter().any(|m| m.ctrl == p && self.leads_sevens(m).is_some() && self.can_attack(m))
    }
    /// A commander that waits in the graveyard.
    // (measured: modified creatures worth something for his next attack: no gain)
    pub(crate) fn sephiroth_value(&self, p: u8) -> f32 {
        let q = &self.pl[p as usize];
        // (0.8 for its ability is counted elsewhere)
        if q.rests { 1.2 } else { 0.0 }
    }

    // ---- damage sent back
    /// Does this damage meet a promise to prevent it (`Fx::Palm`)? Then its source's controller takes it.
    pub(super) fn palmed(&mut self, q: u8, n: i32, src: &View) -> bool {
        let Some(k) = self.pl[q as usize].palms.iter().position(|x| self.palm_for(x, src)) else { return false };
        let (_, _, by) = self.pl[q as usize].palms.remove(k);
        let n = self.dealt_with(n, src, q, self.phase == Phase::Combat && src.attacking);
        say!(self, "    {} prevents {n} damage of {} to {}", self.def(by).name, self.def(src.card).name, self.name(q));
        let v = self.plain_view(by, q);
        self.dmg_player(src.ctrl, n, &v, false);
        say!(self, "    {} deals {n} to {} (life {})", self.def(by).name, self.name(src.ctrl), self.pl[src.ctrl as usize].life);
        true
    }
    /// A spell or ability is about to deal n damage to q: Deflecting Palm in answer to it? (Attackers are dealt with in combat.)
    pub(super) fn palm_answer(&mut self, q: u8, n: i32, src: &View) {
        if src.ctrl == q || self.split_second() || self.pl[q as usize].palms.iter().any(|x| self.palm_for(x, src)) { return }
        let life = self.pl[q as usize].life;
        // (not a question for each point)
        if n < life && n < 3 { return }
        let hand = &self.pl[q as usize].hand;
        let Some(a) = (0..hand.len()).filter(|&k| matches!(self.def(hand[k]).r.spell.first(), Some(Fx::Palm))).map(|k| Action::Cast(From::Hand(k), self.def(hand[k]).plain_x())).find(|&a| self.legal(q, a)) else { return };
        let good = |g: &Game| {
            let lost = |p: u8| { let l = g.pl[p as usize].life; crate::pilot::life_value(l) - crate::pilot::life_value(l - n) };
            n >= life || lost(q) + g.weights(q)[src.ctrl as usize] * lost(src.ctrl) > 2.5
        };
        if self.is_human(q) {
            let title = format!("{} of {} would deal {n} damage to you", self.def(src.card).name, self.name(src.ctrl));
            if self.human_answer(q, &title, Some(src.card), true, |_| vec![a], |g, _| if good(g) { a } else { Action::Pass }).is_none() { return }
        } else if !good(self) { return }
        let was = (self.force.take(), self.doom, self.hurt, self.sweep, self.src_of, self.by_spell, self.by_colors, self.human.as_ref().and_then(|h| h.by));
        say!(self, "  {} responds:", self.name(q));
        self.palm_at = Some((src.id, src.card));
        self.act(q, a);
        self.palm_at = None;
        (self.force, self.doom, self.hurt, self.sweep, self.src_of, self.by_spell, self.by_colors) = (was.0, was.1, was.2, was.3, was.4, was.5, was.6);
        if let Some(h) = &mut self.human { h.by = was.7 }
    }
    fn palm_for(&self, x: &(u32, CardId, CardId), src: &View) -> bool { if x.0 != 0 { x.0 == src.id } else { src.id == 0 && x.1 == src.card } }
    /// The combat damage that is prevented so: it hits nobody, and is dealt back after the rest.
    pub(super) fn palm_hits(&self, to: &mut Vec<(u8, i32, View)>, hits: &mut Vec<(View, u8)>) -> Vec<(u8, i32, View)> {
        let mut back = vec![];
        for q in 0..self.pl.len() as u8 {
            for x in &self.pl[q as usize].palms {
                let Some(k) = to.iter().position(|t| t.0 == q && self.palm_for(x, &t.2)) else { continue };
                back.push(to.remove(k));
                hits.remove(k);
            }
        }
        back
    }

    // ---- targets for a counter
    /// The likeliest targets of `Fx::Mark` for the pilot: attackers first, then those that aren't modified, then the strongest; equal ones once.
    pub(super) fn mark_few(&self, f: &Filter, c: &Ctx) -> Vec<u32> {
        let me = c.ctrl;
        let key = |m: &Perm| (m.card, m.p, m.t, m.kw, m.attacking, m.counters);
        let mut all: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.targetable(i, me) && self.fits_at(f, i, me, c.src.id)).collect();
        let soon = |m: &Perm| m.attacking.is_some() || self.can_attack(m);
        all.sort_by_key(|&i| { let m = &self.bf[i]; (m.id == c.src.id, m.attacking.is_none(), !soon(m), m.kw & MODIFIED != 0, m.kw & (FLYING | UNBLOCKABLE | TRAMPLE | MENACE) == 0, -m.p, m.id) });
        let mut out: Vec<usize> = vec![];
        for i in all { if !out.iter().any(|&k| key(&self.bf[k]) == key(&self.bf[i])) { out.push(i) } }
        // (some that are modified already as well: a flying counter, trample)
        if out.len() > TRIED {
            let best = out.iter().skip(TRIED - 1).copied().max_by_key(|&i| self.bf[i].p);
            out.truncate(TRIED - 1);
            out.extend(best);
        }
        out.into_iter().map(|i| self.bf[i].id).collect()
    }
    fn seven(&mut self, me: u8, pt: [i32; 2], on: Option<u32>) {
        if let Some(i) = on.and_then(|x| self.idx(x)) { self.bf[i].cells += 1; self.refresh(); }
        for m in self.bf.iter_mut().filter(|m| m.ctrl == me && m.types & CREATURE != 0 && m.kw & MODIFIED != 0) { (m.tset, m.sized) = ([pt[0] - m.base[0], pt[1] - m.base[1]], None) }
        self.refresh();
    }
    /// Lion Sash is worth more as a creature that eats graveyards and is modified by it: it is attached only if p has no modified creature and
    /// no other way to one (the Sash's own meal, other Equipment that can be attached).
    pub(crate) fn sash_stays_free(&self, p: u8, v: &mut Vec<Action>) {
        if !self.any.cells { return }
        let sash = |c: CardId| { let r = &self.def(c).r; r.equip.as_ref().is_some_and(|e| e.reconfigure.is_some()) && r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::EatCard))) };
        let joins = |a: &Action| matches!(*a, Action::Equip(e, t) if t != 0 && self.idx(e).is_some_and(|i| self.bf[i].attached == 0 && sash(self.bf[i].card)));
        if !v.iter().any(joins) { return }
        let has = self.bf.iter().any(|m| m.ctrl == p && m.types & CREATURE != 0 && m.kw & MODIFIED != 0);
        let other = v.iter().any(|a| match *a {
            Action::Equip(e, _) => self.idx(e).is_some_and(|i| !sash(self.bf[i].card)),
            Action::Ability(e, k, _) => self.idx(e).and_then(|i| self.act_at(i, k)).is_some_and(|x| matches!(x.fx.first(), Some(Fx::EatCard)))
                && self.pl.iter().any(|q| q.gy.iter().any(|&c| self.def(c).types & PERMANENT != 0)),
            _ => false,
        });
        if has || other { v.retain(|a| !joins(a)) }
    }
    /// What a graveyard's owner would miss, for `Fx::EatCard` and the like.
    fn kept_there(&self, p: u8, c: CardId) -> bool { self.def(c).gy || self.deck(p).leads(c) }

    pub(crate) fn apply_sephiroth(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        let about = Some(c.src.card);
        match fx {
            Fx::Mark { f, may, fx } => {
                let title = self.titled(me, || self.target_words(fx, c));
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.targetable(i, me) && g.fits_at(f, i, me, c.src.id)).collect::<Vec<_>>();
                let forced = self.force.and_then(|t| self.idx(t)).filter(|&i| self.targetable(i, me) && self.fits_at(f, i, me, c.src.id));
                let best = if forced.is_some() { forced } else {
                    self.choose_perm(me, &title, about, *may, of, |g| {
                        let few = g.mark_few(f, c);
                        let go = |h: &mut Game, k: usize| if let Some(i) = h.idx(few[k]) {
                            let mut c = Game::again(c);
                            c.it = h.view(i);
                            h.run(fx, &mut c);
                        };
                        // (before combat: by the attack that follows)
                        let k = if !g.before_blocks && g.depth == 0 && g.active == me && g.attack_ahead() { g.best_for_attack(me, few.len(), go) } else { g.try_fight(me, few.len(), go) };
                        few.get(k).and_then(|&x| g.idx(x))
                    })
                };
                let Some(i) = best else { self.pl[me as usize].no_target = true; return };
                say!(self, "    on {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                let Some(i) = self.targeted(i, me) else { self.pl[me as usize].no_target = true; return };
                c.it = self.view(i);
                c.used.push(c.it.id);
                self.run(fx, c);
            }
            Fx::Cells { pt } => {
                let any = Filter(vec![F { types: CREATURE, pow: (-1_000_000, 1_000_000), tough: (-1_000_000, 1_000_000), mv: (-1_000_000, 1_000_000), plain: true, ..F::default() }]);
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.targetable(i, me) && g.bf[i].types & CREATURE != 0).collect::<Vec<_>>();
                let i = self.choose_perm(me, "Put a cell counter on which creature?", about, true, of, |g| {
                    let mut few = g.mark_few(&any, c);
                    // (one that is modified already gains nothing)
                    if few.iter().any(|&x| g.idx(x).is_some_and(|i| g.bf[i].kw & MODIFIED == 0)) { few.retain(|&x| g.idx(x).is_some_and(|i| g.bf[i].kw & MODIFIED == 0)) } else { few.truncate(1) }
                    let k = g.try_fight(me, few.len(), |h, k| h.seven(me, *pt, Some(few[k])));
                    few.get(k).and_then(|&x| g.idx(x))
                });
                let on = i.and_then(|i| self.targeted(i, me)).map(|i| self.bf[i].id);
                // (its only target is no longer one, or the ward wasn't paid: nothing of it happens)
                if self.over || i.is_some() && on.is_none() { return }
                if let Some(i) = on.and_then(|x| self.idx(x)) { say!(self, "    a cell counter on {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl)) }
                self.seven(me, *pt, on);
                say!(self, "    {} modified creatures are {}/{}", self.bf.iter().filter(|m| m.ctrl == me && m.types & CREATURE != 0 && m.kw & MODIFIED != 0).count(), pt[0], pt[1]);
                self.mark(me, "cells");
            }
            Fx::Rise => {
                let Some(k) = self.pl[me as usize].gy.iter().position(|&x| x == c.src.real) else { return };
                self.pl[me as usize].gy.remove(k);
                self.pl[me as usize].rests = false;
                self.place = Some(Place::Graveyard);
                self.enter(c.src.real, me, me, 0, true, false, None);
                self.mark(me, "rise");
            }
            Fx::MayPitch { then } => {
                let hand = &self.pl[me as usize].hand;
                if hand.is_empty() { return }
                let all: Vec<usize> = if self.is_human(me) { (0..hand.len()).collect() } else { self.worst_card(me).into_iter().collect() };
                let (src, it, that, x, n) = (c.src, c.it, c.that, c.x, c.n);
                let go = |g: &mut Game, k: usize| if let Some(&h) = all.get(k) {
                    if g.discard_at(me, h).is_some() { g.run(then, &mut Ctx { it, that, x, n, ..g.ctx(me, src) }) }
                };
                let k = self.ask_by(me, "Discard a card?", about, all.len() + 1, |g, k| or_none(all.get(k).map(|&h| Pick::Hand(g.pl[me as usize].hand[h]))), |g| {
                    let worst = g.worst_card(me).and_then(|w| all.iter().position(|&x| x == w)).unwrap_or(0);
                    if g.try_fight(me, 2, |g, k| if k == 0 { go(g, worst) }) == 0 { worst } else { all.len() }
                });
                go(self, k);
            }
            Fx::Palm => {
                // what is on the stack, then what is on the battlefield
                let spells: Vec<(CardId, u8)> = self.stack.iter().rev().map(|s| (s.card, s.ctrl)).collect();
                let perms: Vec<u32> = self.bf.iter().map(|m| m.id).collect();
                let show = |_: &Game, k: usize| if k < spells.len() { Pick::Card(spells[k].0) } else { Pick::Perm(perms[k - spells.len()]) };
                let n = spells.len() + perms.len();
                if n == 0 { return }
                if let Some((id, card)) = self.palm_at.take() {
                    say!(self, "    the next damage of {} to {} is prevented", self.def(card).name, self.name(me));
                    self.pl[me as usize].palms.push((id, card, c.src.card));
                    return
                }
                let k = self.ask_by(me, "Prevent the next damage of which source?", about, n, show, |g| {
                    // the attacker that would hit hardest; else a spell of somebody else, else the biggest creature
                    let hits = |i: usize| hits_for(&g.bf[i]) * if g.bf[i].kw & TRAMPLE == 0 && g.fights.iter().any(|f| f.0 == g.bf[i].id) { 0 } else { 1 };
                    let best = (0..g.bf.len()).filter(|&i| g.bf[i].attacking == Some(me) && hits(i) > 0).max_by_key(|&i| (hits(i), g.bf[i].id));
                    if let Some(i) = best { return spells.len() + i }
                    if let Some(k) = spells.iter().position(|s| s.1 != me) { return k }
                    (0..g.bf.len()).filter(|&i| g.bf[i].ctrl != me && g.bf[i].types & CREATURE != 0).max_by_key(|&i| (g.bf[i].p, g.bf[i].id)).map_or(0, |i| spells.len() + i)
                });
                let (id, card) = if k < spells.len() { (0, spells[k].0) } else { let i = self.idx(perms[k - spells.len()]).unwrap(); (self.bf[i].id, self.bf[i].card) };
                say!(self, "    the next damage of {} to {} is prevented", self.def(card).name, self.name(me));
                self.pl[me as usize].palms.push((id, card, c.src.card));
            }
            Fx::Arrogance => {
                let mut gone: Vec<u32> = vec![];
                for q in std::iter::once(me).chain(self.opps(me)) {
                    let mut kept: Vec<u32> = vec![];
                    for (bit, word) in [(CREATURE, "creature"), (ARTIFACT, "artifact"), (ENCHANTMENT, "enchantment"), (PLANESWALKER, "planeswalker")] {
                        let own: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.bf[i].types & bit != 0 && self.bf[i].types & LAND == 0).collect();
                        if own.is_empty() { continue }
                        let title = self.titled(me, || format!("{}: which {word} stays?", if q == me { "Yours".into() } else { self.name(q) }));
                        let i = self.choose_perm(me, &title, about, false, |_| own.clone(), |g| {
                            let v = |i: usize| g.perm_value(i) + if q == me { g.def(g.bf[i].card).token as u8 as f32 * -0.01 } else { 0.0 };
                            // of your own the best that doesn't stay yet; of theirs one that stays anyway, else the least
                            if q == me { own.iter().copied().max_by(|&a, &b| (!kept.contains(&g.bf[a].id)).cmp(&!kept.contains(&g.bf[b].id)).then(v(a).total_cmp(&v(b)))) }
                                else { own.iter().copied().min_by(|&a, &b| (!kept.contains(&g.bf[a].id)).cmp(&!kept.contains(&g.bf[b].id)).then(v(a).total_cmp(&v(b)))) }
                        });
                        if let Some(i) = i { if !kept.contains(&self.bf[i].id) { kept.push(self.bf[i].id) } }
                    }
                    if self.over { return }
                    if !kept.is_empty() { say!(self, "    {} keeps {}", self.name(q), kept.iter().filter_map(|&x| self.idx(x)).map(|i| self.def(self.bf[i].card).name.as_str()).collect::<Vec<_>>().join(", ")) }
                    gone.extend((0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.bf[i].types & LAND == 0 && !kept.contains(&self.bf[i].id) && self.sacrificable(i)).map(|i| self.bf[i].id));
                }
                let kill = |g: &mut Game| g.leave_together(&gone, How::Sacrifice);
                for q in self.opps(me) {
                    let mine: Vec<u32> = gone.iter().copied().filter(|&x| self.idx(x).is_some_and(|i| self.bf[i].ctrl == q)).collect();
                    if mine.is_empty() { continue }
                    if self.is_human(q) { self.human_wipe(me, &mine, Some(How::Sacrifice), &kill) } else { self.respond_sac(q, &mine, &kill) }
                }
                self.leave_together(&gone, How::Sacrifice);
            }
            Fx::HandOn => {
                let Some(r) = self.relic.take().filter(|r| r.id == c.src.id) else { return };
                let you = Filter(vec![F { types: CREATURE, who: Who::You, pow: (-1_000_000, 1_000_000), tough: (-1_000_000, 1_000_000), mv: (-1_000_000, 1_000_000), plain: true, ..F::default() }]);
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.targetable(i, me) && g.bf[i].types & CREATURE != 0).collect::<Vec<_>>();
                let hand = |g: &mut Game, id: u32, gear: Option<u32>| {
                    let Some(i) = g.idx(id) else { return };
                    g.bf[i].lend(INDESTRUCTIBLE, true);
                    if r.counters != 0 { g.add_counters(i, r.counters) }
                    let m = &mut g.bf[i];
                    (m.charge, m.cells, m.stun, m.shields, m.ckw, m.finality) = (m.charge + r.charge, m.cells + r.cells, m.stun + r.stun, m.shields + r.shields, m.ckw | r.ckw, m.finality | r.finality);
                    if let Some(e) = gear.and_then(|e| g.idx(e)) { g.bf[e].attached = id }
                    g.refresh();
                };
                let gear: Vec<u32> = r.gear.iter().copied().filter(|&e| self.idx(e).is_some()).collect();
                let i = self.choose_perm(me, "Which creature gets its counters and is indestructible?", about, false, of, |g| {
                    let few = g.mark_few(&you, c);
                    // (in answer to what would destroy a creature: that one)
                    let about_to = few.iter().copied().filter(|x| g.dying.contains(x)).filter_map(|x| g.idx(x)).max_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)));
                    if about_to.is_some() { return about_to }
                    let k = g.try_fight(me, few.len(), |h, k| hand(h, few[k], gear.first().copied()));
                    few.get(k).and_then(|&x| g.idx(x))
                });
                let Some(i) = i.and_then(|i| self.targeted(i, me)) else { return };
                let id = self.bf[i].id;
                let e = self.ask_by(me, "Attach which Equipment to it?", about, gear.len(), |_, k| Pick::Perm(gear[k]), |g| (0..gear.len()).max_by(|&a, &b| g.perm_value(g.idx(gear[a]).unwrap()).total_cmp(&g.perm_value(g.idx(gear[b]).unwrap()))).unwrap_or(0));
                say!(self, "    on {}", self.def(self.bf[i].card).name);
                hand(self, id, gear.get(e).copied());
            }
            Fx::Offspring { it } => {
                let card = if *it { c.it.card } else { c.src.card };
                say!(self, "    {} gets a 1/1 copy of {}", self.name(me), self.def(card).name);
                (self.token_copy, self.token_pt) = (Some(None), Some([1, 1]));
                self.enter(card, me, me, 0, false, false, None);
            }
            Fx::TopLand => {
                let Some(card) = self.pop_top(me) else { return };
                let land = self.def(card).types & LAND != 0;
                let k = self.choose_seen(me, "Put it onto the battlefield tapped?", about, true, &[card], |g, x| g.def(x).types & LAND != 0, |_| Some(0).filter(|_| land));
                if k.is_some() && land {
                    say!(self, "    {} enters tapped", self.def(card).name);
                    self.place = Some(Place::Library);
                    self.enter(card, me, me, 0, true, false, None);
                } else {
                    self.pl[me as usize].library.push(card);
                    self.pl[me as usize].known_top = true;
                }
            }
            Fx::EatCard => {
                let of: Vec<u8> = self.open_players(me, true);
                let best = self.choose_grave(me, "Exile which card from a graveyard?", about, false, |_, q, _| of.contains(&q), |g| {
                    of.iter().flat_map(|&q| (0..g.pl[q as usize].gy.len()).map(move |k| (q, k))).max_by_key(|&(q, k)| {
                        let x = g.pl[q as usize].gy[k];
                        let d = g.def(x);
                        let theirs = q != me;
                        (theirs || !g.kept_there(q, x), d.types & PERMANENT != 0, theirs, theirs && g.kept_there(q, x), theirs && d.types & CREATURE != 0 && g.deck(q).recursion > 0.0, if theirs { d.mv } else { -d.mv }, std::cmp::Reverse((q, k)))
                    })
                });
                let Some((q, k)) = best else { self.pl[me as usize].no_target = true; return };
                let card = self.pl[q as usize].gy.remove(k);
                self.pl[q as usize].gone.push(card);
                say!(self, "    exiles {} from {}'s graveyard", self.def(card).name, self.name(q));
                self.hoarded(q);
                if self.def(card).types & PERMANENT != 0 { if let Some(i) = self.idx(c.src.id) { self.add_counters(i, 1) } }
            }
            Fx::Knowledge { same } => {
                let of: Vec<u8> = self.open_players(me, false);
                let q = if *same { None } else {
                    let q = self.choose_player(me, "Draw as many cards as which opponent has in hand?", about, &of, |g| of.iter().copied().max_by_key(|&q| (g.pl[q as usize].hand.len(), std::cmp::Reverse(q))));
                    if q.is_none() { self.pl[me as usize].no_target = true; return }
                    q
                };
                let had = self.discard_hand(me);
                let n = q.map_or(had, |q| self.pl[q as usize].hand.len() as i32);
                self.draw(me, n);
            }
            Fx::Reclaim { f } => {
                let ok = |g: &Game, q: u8, k: CardId| q == me && g.fits(f, &g.card_view(k, me), me, 0);
                let best = self.choose_grave(me, "Exile which card from your graveyard? (You may cast it until the end of your next turn.)", about, false, ok, |g| {
                    let mana = g.mana_available(me).max(g.lands(me));
                    (0..g.pl[me as usize].gy.len()).filter(|&k| ok(g, me, g.pl[me as usize].gy[k]))
                        .max_by(|&a, &b| { let v = |k: usize| { let d = g.def(g.pl[me as usize].gy[k]); d.r.value.unwrap_or(if d.types & PERMANENT != 0 { d.engine } else { 2.0 }) + if d.mv > mana + 1 { -10.0 } else { 0.0 } }; v(a).total_cmp(&v(b)) }).map(|k| (me, k))
                });
                let Some((_, k)) = best else { return };
                let card = self.pl[me as usize].gy.remove(k);
                say!(self, "    exiles {} (castable until the end of the next turn)", self.def(card).name);
                let until = self.turn + self.pl.iter().filter(|p| p.alive).count() as u32;
                self.pl[me as usize].exile.push(Playable { card, until, burn: 0, free: false, owner: me, any: false, by: 0 });
                self.hoarded(me);
            }
            Fx::FetchOrHand { f } => {
                self.before_search(me);
                let more = self.opps(me).into_iter().any(|q| self.lands(q) > self.lands(me));
                if let Some(k) = self.search_pick(me, f, 0, about, "Search for which card?", more) {
                    let card = self.pl[me as usize].library.remove(k);
                    say!(self, "    finds {}", self.def(card).name);
                    if more && self.choose_may(me, "Put it onto the battlefield tapped? (Else into your hand.)", Some(card), |_| true) {
                        self.place = Some(Place::Library);
                        self.enter(card, me, me, 0, true, false, None);
                    } else { self.pl[me as usize].hand.push(card) }
                }
                self.shuffle_library(me);
            }
            Fx::Chain => {
                let Some(card) = self.pop_top(me) else { return };
                say!(self, "    exiles {} (playable)", self.def(card).name);
                let until = self.turn;
                self.pl[me as usize].exile.push(Playable { card, until, burn: 0, free: false, owner: me, any: false, by: CHAINED });
                if let Some(i) = self.idx(c.src.id) { self.bf[i].chain = Some(card) }
                self.hoarded(me);
            }
            Fx::NextHaste => {
                self.pl[me as usize].haste_next = true;
                // another lore counter: what the first chapter exiled may be played again this turn
                let Some(card) = self.idx(c.src.id).and_then(|i| self.bf[i].chain) else { return };
                let (turn, q) = (self.turn, &mut self.pl[me as usize]);
                if let (Some(k), Some(j)) = (q.chained.iter().position(|&x| x == card), q.gone.iter().rposition(|&x| x == card)) {
                    q.chained.remove(k);
                    q.gone.remove(j);
                    q.exile.push(Playable { card, until: turn, burn: 0, free: false, owner: me, any: false, by: CHAINED });
                    say!(self, "    {} may be played this turn", self.def(card).name);
                }
            }
            Fx::EmptyGraves => for q in self.open_players(me, true) {
                if self.pl[q as usize].gy.is_empty() { continue }
                let title = self.titled(me, || format!("Exile the graveyard of {}?", if q == me { "yourself".into() } else { self.name(q) }));
                if self.ask_by(me, &title, about, 2, |_, k| no_yes(k), |_| (q != me) as usize) == 1 {
                    say!(self, "    exiles the graveyard of {}", self.name(q));
                    self.exile_graveyard(q);
                }
            },
            _ => unreachable!(),
        }
    }
}
