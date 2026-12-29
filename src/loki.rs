//! Loki: control of the only target of each spell. A spell's target is chosen as it is cast (`Action::At`) wherever something looks at it
//! then; what a creature on loan is good for; crimes; creatures given away for good; wheels that each player may join.
//! A child module of game.rs.
use super::*;
use crate::human::Pick;
use crate::pilot::life_value;
use crate::say;

/// `Playable::by`: the card was milled, and goes to the graveyard if it isn't played.
pub const MILLED: u32 = 1 << 29;

impl Action {
    /// The spell cast with this, whether its target was chosen or not.
    pub fn cast(self) -> Option<(From, i32)> {
        match self { Action::Cast(f, x) | Action::At(f, x, _) => Some((f, x)), _ => None }
    }
}

impl Game {
    // ---- who looks at targets
    /// p has something that takes the only target of a spell.
    pub fn seizes(&self, p: u8) -> bool {
        self.has(p, |r| r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Seize))))
    }
    /// ... or that minds crimes.
    pub fn watches(&self, p: u8) -> bool {
        self.has(p, |r| r.trig.iter().any(|t| t.on == Ev::Crime || matches!(t.fx.first(), Some(Fx::Seize))))
    }
    pub(super) fn crime(&mut self, p: u8) {
        if !self.any.aims { return }
        let v = self.card_view(self.deck(p).commander, p);
        self.emit(Ev::Crime, v, p);
    }
    /// Effects that target an opponent, or a card in an opponent's graveyard, without going through `targeted`.
    pub(super) fn crimes(&mut self, fx: &Fx, p: u8) {
        let dead = || self.opps(p).iter().any(|&q| !self.pl[q as usize].gy.is_empty());
        if match fx {
            Fx::GiveAway | Fx::HitPlayer { .. } | Fx::DrainOne { .. } => !self.opps(p).is_empty(),
            Fx::ExileGraveyard | Fx::ExileGraveyardCard | Fx::ExileFromGraveyard { .. } => dead(),
            _ => false,
        } { self.crime(p) }
    }
    /// Hexproof of opponents' creatures doesn't stop p.
    pub fn pierces(&self, p: u8) -> bool {
        self.pl[p as usize].pierce || self.has(p, |r| r.pierce)
    }
    /// Player q can be targeted by p.
    pub fn open_to(&self, q: u8, p: u8) -> bool {
        !self.veiled(q) || self.pl[p as usize].pierce
    }
    /// How often the abilities of the permanent at i trigger besides (Jabs).
    pub(super) fn mocked(&self, i: usize) -> usize {
        let m = &self.bf[i];
        if m.owner == m.ctrl { return 0 }
        self.bf.iter().filter(|k| k.ctrl == m.ctrl && !k.blank && self.def(k.card).r.mock).count()
    }
    /// Noncombat damage of p's sources to opponents and what they control: that much more.
    pub fn vexed(&self, p: u8) -> i32 {
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).filter_map(|m| self.def(m.card).r.vex.filter(|v| m.charge >= v.0)).map(|v| v.1).sum()
    }

    // ---- one target
    /// Does t fit as the target of this effect? None: it has no target (that this module knows).
    fn clause(&self, fx: &Fx, t: u32, p: u8, card: CardId) -> Option<bool> {
        let perm = |f: &Filter| self.idx(t).is_some_and(|i| self.fits_at(f, i, p, 0));
        let kind = |k: u8| self.idx(t).is_some_and(|i| self.bf[i].types & k != 0);
        Some(match fx {
            Fx::Damage { to: Sel::AnyTarget, .. } => t & PLAYER != 0 || kind(CREATURE | PLANESWALKER),
            Fx::Pump { to: Sel::Target(f), .. } | Fx::Damage { to: Sel::Target(f), .. } | Fx::Remove { to: Sel::Target(f), .. } => perm(f),
            Fx::CantBlock { f, max } => perm(f) && self.idx(t).is_some_and(|i| self.bf[i].p <= self.num(max, &self.ctx(p, self.card_view(card, p)))),
            Fx::AimFighter { .. } => kind(CREATURE),
            Fx::AimTrick { f, .. } => perm(f),
            Fx::Choose { of, .. } => {
                let of: Vec<Option<bool>> = of.iter().map(|m| match &m[..] { [f] => self.clause(f, t, p, card), _ => None }).collect();
                if of.iter().any(|m| m.is_none()) { return None }
                of.contains(&Some(true))
            }
            // --- blocks (what a converted spell does under a condition, or with an eye on what came of it)
            Fx::If { then: fx, other, .. } if self.any.ivy && other.is_empty() => return self.clause_in(fx, t, p, card),
            Fx::Watch { fx } | Fx::Track { fx, .. } if self.any.ivy => return self.clause_in(fx, t, p, card),
            // --- xyris and ivy
            Fx::Aim { f, may: false, .. } | Fx::Counters { to: Sel::Target(f), .. } | Fx::Tap { to: Sel::Target(f) } if self.any.ivy => perm(f),
            _ => return None,
        })
    }
    /// The one of these effects that has a target.
    fn clause_in(&self, fxs: &[Fx], t: u32, p: u8, card: CardId) -> Option<bool> {
        let mut v = fxs.iter().filter_map(|f| self.clause(f, t, p, card));
        let one = v.next()?;
        if v.next().is_some() { None } else { Some(one) }
    }
    /// Everything this spell can target, if it has exactly one target. (`x` as in `Action::Cast`.)
    pub fn lone_targets(&self, p: u8, card: CardId, x: i32) -> Option<Vec<u32>> {
        if x >= OMEN || x == HALF { return None }
        let d = self.def(card);
        let src = Some((d.colors, d.types));
        let of = || (0..self.bf.len()).filter(|&i| self.targetable_by(i, p, src, true));
        if d.r.equip.as_ref().is_some_and(|q| q.grave) { return None }
        if let Some(q) = d.r.equip.as_ref().filter(|q| q.aura.is_some()) {
            // --- xyris and ivy (Wild Growth: nobody looks at what enchants a land)
            if self.any.ivy && self.pick_land_aura(p, q, 0).is_some() { return None }
            return Some(of().filter(|&i| self.wearable(q, i, p)).map(|i| self.bf[i].id).collect());
        }
        let mode: &[Fx] = d.r.pick_one.get((x - 1).max(0) as usize).map_or(&[], |m| m);
        // --- xyris and ivy (halves of split cards, other modes of a counterspell)
        let modes = if self.any.ivy { self.modes_of(card, x) } else { d.r.spell.iter().chain(mode).collect() };
        if self.any.ivy && modes.iter().any(|f| ivy::aims_unseen(f) || self.clause(f, 0, p, card).is_none() && ivy::aims_within(f)) { return None }
        let mut one = modes.into_iter().filter(|f| self.clause(f, 0, p, card).is_some());
        let (fx, None) = (one.next()?, one.next()) else { return None };
        let mut out: Vec<u32> = of().map(|i| self.bf[i].id).filter(|&t| self.clause(fx, t, p, card) == Some(true)).collect();
        if matches!(fx, Fx::Damage { to: Sel::AnyTarget, .. }) {
            out.extend((0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive && (q == p || self.open_to(q, p))).map(|q| PLAYER | q as u32));
        }
        Some(out)
    }
    pub(super) fn can_aim(&self, p: u8, f: From, x: i32, t: u32) -> bool {
        // --- xyris and ivy (the other half of a card)
        if x == HALF { return self.legal_at(p, f, x, t) && self.from_card(p, f).and_then(|c| self.def(c).half).and_then(|h| self.lone_targets(p, h, 0)).is_some_and(|v| v.contains(&t)) }
        self.legal_at(p, f, x, t) && self.from_card(p, f).is_some_and(|c| !(self.def(c).r.sac_cost.is_some() && x as u32 == t) && self.lone_targets(p, c, x).is_some_and(|v| v.contains(&t)))
    }
    /// The targets a pilot tries (`full`: all that the rules allow), if the spell has one target.
    pub fn aim_options(&self, p: u8, card: CardId, x: i32, instant: bool, full: bool) -> Option<Vec<u32>> {
        let all = self.lone_targets(p, card, x)?;
        if full { return Some(all) }
        let thief = self.seizes(p);
        let mine = self.active == p;
        let fight = self.bf.iter().any(|m| m.attacking.is_some());
        let v: Vec<usize> = all.iter().filter_map(|&t| self.idx(t)).collect();
        let mut out: Vec<u32> = all.iter().copied().filter(|t| t & PLAYER != 0 && *t != PLAYER | p as u32).collect();
        let mut take = |n: usize, key: &dyn Fn(usize) -> Option<f32>| {
            let mut k: Vec<(f32, u32)> = v.iter().filter_map(|&i| Some((-key(i)?, self.bf[i].id))).collect();
            k.sort_by(|a, b| a.0.total_cmp(&b.0));
            for (_, id) in k.into_iter().take(n) { if !out.contains(&id) { out.push(id) } }
        };
        let theirs = |i: usize| self.bf[i].types & CREATURE != 0 && self.bf[i].ctrl != p && self.side(i) != p;
        let big = |i: usize| self.creature_value(i) + 1.5 * self.bf[i].p.max(0) as f32;
        let few = self.def(card).r.sac_cost.is_some() as usize;
        if !mine && fight { take(4 - few, &|i| (theirs(i) && self.bf[i].attacking.is_some()).then(|| big(i))) }
        else if mine && self.attack_ahead() && !instant {
            if thief {
                take(4 - few, &|i| (theirs(i) && self.bf[i].p > 0).then(|| big(i)));
                take(2, &|i| (theirs(i) && self.can_block(&self.bf[i], 0)).then(|| (self.bf[i].t + self.bf[i].p) as f32));
            }
        } else if mine && fight { take(3, &|i| (theirs(i) && self.can_block(&self.bf[i], 0)).then(|| (self.bf[i].t + self.bf[i].p) as f32)) }
        else if thief { take(2, &|i| theirs(i).then(|| self.creature_value(i))) }
        // without the theft the effect itself has to be good: what it kills or removes, and one's own best
        let d = self.def(card);
        let harms = |f: &Fx| matches!(f, Fx::Damage { .. } | Fx::Remove { .. } | Fx::CantBlock { .. } | Fx::Choose { .. });
        if d.r.spell.iter().chain(d.r.pick_one.iter().flatten()).any(harms) || d.r.equip.as_ref().is_some_and(|q| q.harm) {
            take(2, &|i| (self.side(i) != p).then(|| self.perm_value(i)));
            take(1, &|i| (self.side(i) != p && self.bf[i].types & CREATURE != 0).then(|| self.creature_value(i) - 2.0 * (self.bf[i].t - self.bf[i].dmg) as f32));
        } else {
            take(1, &|i| (self.bf[i].ctrl == p && self.bf[i].types & CREATURE != 0 && (!fight || self.bf[i].attacking.is_some() || self.bf[i].blocking)).then(|| big(i)));
            if mine && !fight { take(1, &|i| (self.bf[i].ctrl == p && self.bf[i].types & CREATURE != 0 && (self.bf[i].tapped || self.bf[i].sick && self.bf[i].kw & HASTE == 0)).then(|| big(i))) }
        }
        Some(out)
    }
    /// A spell cast in some other way than from the list of plays: its target, now that the cast begins. True: it has been chosen.
    pub(super) fn aim_late(&mut self, p: u8, card: CardId, x: i32) -> bool {
        if !self.seizes(p) { return false }
        let Some(all) = self.lone_targets(p, card, x) else { return false };
        if let Some(t) = self.aim { return all.contains(&t) }
        if all.is_empty() { return false }
        let k = self.ask_by(p, "Which target?", Some(card), all.len(), |_, k| if all[k] & PLAYER != 0 { Pick::Player((all[k] & !PLAYER) as u8) } else { Pick::Perm(all[k]) }, |g| {
            let few = g.aim_options(p, card, x, g.active != p, false).unwrap_or_default();
            few.iter().find(|&&t| t & PLAYER == 0).or(few.first()).and_then(|t| all.iter().position(|a| a == t)).unwrap_or(0)
        });
        self.aim = Some(all[k]);
        true
    }
    /// The spell on top of the stack has its target: ward has to be paid, and a crime may have been committed. False: it is countered.
    pub(super) fn aim_paid(&mut self, p: u8) -> bool {
        let Some(t) = self.stack.last().and_then(|s| s.target) else { return true };
        if t & PLAYER != 0 { if t != PLAYER | p as u32 { self.crime(p) } return true }
        let Some(i) = self.idx(t).filter(|&i| self.bf[i].ctrl != p) else { return true };
        if !self.seizes(p) { self.crime(p); return true }
        let card = self.stack.last().unwrap().card;
        (self.by_spell, self.by_colors) = (true, self.def(card).colors);
        self.snatch = true;
        let ok = self.targeted(i, p).is_some() || self.idx(t).is_none();
        self.snatch = false;
        if !ok { say!(self, "    {} is countered (ward)", self.def(card).name) }
        ok
    }
    /// Its target is still there and can still be targeted.
    pub(super) fn still_aimed(&mut self, p: u8, card: CardId) -> bool {
        let d = self.def(card);
        let ok = self.force.is_none_or(|t| if t & PLAYER != 0 { self.pl[(t & !PLAYER) as usize].alive } else { self.idx(t).is_some_and(|i| self.bf[i].ctrl == p || self.targetable_by(i, p, Some((d.colors, d.types)), true)) && self.idx(t).is_some_and(|i| self.bf[i].kw & SHROUD == 0) });
        if !ok { say!(self, "    {} has no target any more", d.name) }
        ok
    }
    /// The effect of a spell whose target was chosen as it was cast. False: it goes on in the usual way.
    pub(super) fn at_lone(&mut self, fx: &'static Fx, c: &mut Ctx) -> bool {
        let Some((card, t)) = self.lone.filter(|x| c.src.id == 0 && c.src.card == x.0) else { return false };
        let me = c.ctrl;
        match fx {
            Fx::Pump { p, t: q, kw, to: Sel::Target(_), brief } => {
                let (p, q) = (self.num(p, c), self.num(q, c));
                let Some(i) = self.idx(t) else { return true };
                say!(self, "    on {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].owner));
                let m = &mut self.bf[i];
                (m.tp, m.tt) = (m.tp + p, m.tt + q);
                m.lend(kw.0, *brief);
            }
            Fx::CantBlock { .. } => if let Some(i) = self.idx(t) {
                say!(self, "    {} ({}) can't block", self.def(self.bf[i].card).name, self.name(self.bf[i].owner));
                self.bf[i].tkw |= CANT_BLOCK
            },
            Fx::AimFighter { fx } => if let Some(i) = self.idx(t) {
                say!(self, "    on {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].owner));
                c.it = self.view(i);
                self.run(fx, c);
            },
            Fx::Choose { of, .. } => {
                let used = of.iter().enumerate().filter(|(_, m)| !m.iter().any(|f| self.clause(f, t, me, card) == Some(true))).fold(0, |a, (k, _)| a | 1 << k);
                if let Some(k) = self.choose_mode(me, card, of, used, |g| g.pick_mode(of, used, c)) { self.run(&of[k], c) }
            }
            _ => return false,
        }
        true
    }

    // ---- creatures on loan
    pub fn on_loan(&self, i: usize, p: u8) -> bool { self.bf[i].ctrl == p && self.side(i) != p }
    /// Somebody else's creature, that a spell would take.
    pub fn is_loan_target(&self, p: u8, t: u32) -> bool {
        self.idx(t).is_some_and(|i| self.bf[i].types & CREATURE != 0 && self.bf[i].ctrl != p && self.side(i) != p)
    }
    /// What has to be given back anyway is sacrificed first, the best of it before the rest.
    pub(super) fn loans_first(&self, p: u8, v: &mut [(f32, u32)]) {
        for x in v { if self.idx(x.1).is_some_and(|i| !self.bf[i].claims.is_empty() && self.on_loan(i, p)) { x.0 = -100.0 - x.0 } }
    }
    /// The permanent that this play sacrifices.
    fn given_up(&self, p: u8, a: Action) -> Option<u32> {
        match a {
            Action::Hasten(_, id) => Some(id),
            Action::Ability(id, k, x) if x > 0 => self.idx(id).and_then(|i| self.act_at(i, k)).filter(|a| a.sac_f.is_some() && !a.sac_bounce).map(|_| x as u32),
            _ => a.cast().filter(|&(f, _)| self.from_card(p, f).is_some_and(|c| self.def(c).r.sac_cost.is_some())).map(|(_, x)| x as u32),
        }
    }
    /// It would sacrifice a creature on loan that can still attack.
    pub(crate) fn loan_waits(&self, p: u8, a: Action) -> bool {
        self.phase == Phase::Main1 && self.active == p && self.given_up(p, a).and_then(|id| self.idx(id)).is_some_and(|i| self.on_loan(i, p) && self.bf[i].p > 0 && self.can_attack(&self.bf[i]))
    }
    /// The creature that `a` takes may be good for something once it has fought (g, worth v): sacrificed for a cost, or kept for good.
    pub(crate) fn with_loan(&self, p: u8, a: Action, g: &Game, v: f32, w: &[f32; 4]) -> f32 {
        let Action::At(_, _, t) = a else { return v };
        if self.depth > 0 || g.over || !g.pl[p as usize].alive || !self.seizes(p) || !self.is_loan_target(p, t) { return v }
        let Some(i) = g.idx(t).filter(|&i| g.on_loan(i, p)) else { return v };
        let mine = g.active == p;
        let mut h = g.probe();
        if mine { h.phase = Phase::Main2 }
        let best = h.actions_of(p, !mine, false).into_iter().filter(|&a| h.given_up(p, a) == Some(t) || h.hands_over(a)).take(8)
            .map(|a| { let mut k = h.probe(); k.act(p, a); k.settle(); k.score(p, w) }).fold(v, f32::max);
        let closet = !g.def(g.bf[i].card).token && g.keeper(p);
        if closet { best.max(v + 0.9 * (1.0 + w[g.bf[i].owner as usize]) * g.creature_value(i)) } else { best }
    }
    fn hands_over(&self, a: Action) -> bool {
        matches!(a, Action::Ability(id, k, _) if self.idx(id).and_then(|i| self.act_at(i, k)).is_some_and(|a| matches!(a.fx.first(), Some(Fx::HandOver { .. }))))
    }
    /// The end of the turn brings back a creature under p's control (Conjurer's Closet): the best one on loan stays for good.
    fn keeper(&self, p: u8) -> bool {
        self.active == p && self.has(p, |r| r.trig.iter().any(Self::brings_under))
    }
    /// What the spells in p's hand that will take a creature are worth beyond the card, to p (nobody else knows them): with something that keeps the
    /// creature for good (Bazaar Trader, Conjurer's Closet) each of them is a creature, up to three for each such thing.
    pub(crate) fn loot_ahead(&self, p: u8) -> f32 {
        let takes = |c: CardId| self.def(c).r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::Seize)));
        if !self.seizes(p) && !(self.pl[p as usize].cmd_zone && takes(self.deck(p).commander)) { return 0.0 }
        let keeps = |m: &Perm| { let r = &self.def(m.card).r; r.trig.iter().any(Self::brings_under) || r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::HandOver { .. }))) };
        let n = self.bf.iter().filter(|m| m.ctrl == p && !m.blank && keeps(m)).count();
        if n == 0 { return 0.0 }
        let spells = self.pl[p as usize].hand.iter().filter(|&&c| {
            let r = &self.def(c).r;
            r.sac_cost.is_none() && (r.equip.as_ref().is_some_and(|q| q.aura.is_some()) || r.spell.iter().chain(r.pick_one.iter().flatten()).any(|f| self.clause(f, 0, p, c).is_some()))
        }).count();
        (0..spells.min(3 * n)).map(|i| 4.0 * 0.8f32.powi((i / n) as i32)).sum()
    }
    fn brings_under(t: &Trig) -> bool { t.on == Ev::End && matches!(t.fx.first(), Some(Fx::Flicker { under_you: true, .. })) }
    /// ... so it isn't sacrificed.
    pub(crate) fn keep_loot(&self, p: u8, r: &mut Vec<(f32, Action)>) {
        if !self.keeper(p) { return }
        let best = (0..self.bf.len()).filter(|&i| self.on_loan(i, p) && !self.def(self.bf[i].card).token).max_by(|&a, &b| self.creature_value(a).total_cmp(&self.creature_value(b))).map(|i| self.bf[i].id);
        let Some(best) = best else { return };
        r.retain(|x| self.given_up(p, x.1) != Some(best));
        if r.is_empty() { r.push((0.0, Action::Pass)) }
    }
    /// Before blocks one's own fighters aren't made bigger yet; and a creature on loan that gets through deals its damage before it is
    /// sacrificed (the second main phase is still to come).
    pub(crate) fn too_early(&self, p: u8, a: Action, blocks: Option<&[(u32, u8, Vec<u32>)]>) -> bool {
        if self.active == p {
            if let Some(i) = self.given_up(p, a).and_then(|id| self.idx(id)).filter(|&i| self.on_loan(i, p)) {
                let (m, held) = (&self.bf[i], blocks.is_some_and(|b| b.iter().any(|x| x.0 == self.bf[i].id && !x.2.is_empty())));
                if m.attacking.is_some() && (!held || m.kw & TRAMPLE != 0) { return true }
            }
        }
        blocks.is_none() && matches!(a, Action::At(_, _, t) if self.idx(t).is_some_and(|i| self.bf[i].ctrl == p))
    }

    // ---- a suspended card that sacrifices hasten
    pub(super) fn can_hasten(&self, p: u8, k: usize, id: u32) -> bool {
        self.pl[p as usize].suspended.get(k).and_then(|s| self.def(s.0).r.time_sac.as_ref())
            .is_some_and(|f| self.idx(id).is_some_and(|i| self.bf[i].ctrl == p && self.sacrificable(i) && self.fits_at(f, i, p, 0)))
    }
    pub(crate) fn hasten_options(&self, p: u8, full: bool) -> Vec<Action> {
        let mut out = vec![];
        for (k, s) in self.pl[p as usize].suspended.iter().enumerate() {
            let Some(f) = &self.def(s.0).r.time_sac else { continue };
            let mut seen: Vec<CardId> = vec![];
            for id in self.victims(p, f) {
                let m = &self.bf[self.idx(id).unwrap()];
                if !full && (seen.len() > 5 || seen.contains(&m.card)) { continue }
                seen.push(m.card);
                out.push(Action::Hasten(k, id));
            }
        }
        out
    }
    pub(super) fn hasten(&mut self, p: u8, k: usize, id: u32) {
        let (card, n) = self.pl[p as usize].suspended[k];
        let i = self.idx(id).unwrap();
        say!(self, "  sacrifice {} for {} ({} time counters left)", self.def(self.bf[i].card).name, self.def(card).name, n - 1);
        self.leave(i, How::Sacrifice);
        // (what dies may have changed the list)
        let Some(k) = self.pl[p as usize].suspended.iter().position(|s| *s == (card, n)) else { return self.settle() };
        if n > 1 { self.pl[p as usize].suspended[k].1 = n - 1 } else {
            self.pl[p as usize].suspended.remove(k);
            if self.only_sorcery_timing(p) || self.choose_may(p, "Cast it without paying its mana cost?", Some(card), |_| true) { self.cast_free(p, card, p, After::Graveyard, false, true) } else { self.pl[p as usize].gone.push(card) }
        }
        self.settle()
    }

    // ---- effects
    /// Would p rather have n new cards than this hand? From what p itself knows. In somebody else's trial (`by`: who tries it): from the number of its cards.
    fn joins_wheel(&self, p: u8, n: i32, burn: i32, by: u8) -> bool {
        let q = &self.pl[p as usize];
        if q.library.len() as i32 <= n + 3 || burn > 0 && q.life <= burn { return false }
        let mana = self.mana_available(p).max(self.lands(p));
        let mut lands = self.lands(p);
        let hand: f32 = q.hand.iter().map(|&c| { let v = self.hand_value(p, c, lands, mana); if self.def(c).types & LAND != 0 { lands += 1 } v }).sum();
        let new = 1.75 * n as f32 - if burn > 0 { life_value(q.life) - life_value(q.life - burn) } else { 0.0 };
        let hand = if self.depth > 0 && p != by { 1.5 * q.hand.len() as f32 } else { hand };
        new > hand + 0.5
    }
    pub(super) fn apply_loki(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        let about = Some(c.src.card);
        match fx {
            Fx::Seize => {
                let Some(i) = self.stack.last().filter(|s| s.ctrl == me).and_then(|s| s.target).and_then(|t| self.idx(t)).filter(|&i| self.bf[i].types & CREATURE != 0) else { return };
                let id = self.bf[i].id;
                // (a person may have been asked when the spell was cast: `respond_protect`; not if its target is only chosen as it resolves)
                if !self.is_human(self.bf[i].ctrl) { if !self.before_theft(id, me, true) { return } }
                else if !self.stack.last().is_some_and(|s| s.warned) {
                    self.snatch = true;
                    let there = self.before_theft(id, me, true);
                    self.snatch = false;
                    self.heed(&[]);
                    if !there { return }
                }
                let i = self.idx(id).unwrap();
                if self.bf[i].ctrl != me {
                    say!(self, "    {} takes {} ({}) for the turn", self.name(me), self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                    self.claim(i, me, true);
                }
                if self.active == me {
                    self.bf[i].wake();
                    self.bf[i].tkw |= HASTE;
                }
            }
            Fx::HandOver { f } => {
                let all = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.targetable(i, me) && g.fits_at(f, i, me, c.src.id)).collect::<Vec<_>>();
                let best = |g: &Game| all(g).into_iter().filter(|&i| g.on_loan(i, me)).max_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)));
                let Some(i) = self.choose_perm(me, "Which # goes to a new controller?", about, false, all, best) else { self.pl[me as usize].no_target = true; return };
                let id = self.bf[i].id;
                let mut of = self.open_players(me, false);
                of.insert(0, me);
                let Some(q) = self.choose_player(me, "Who gains control of it?", about, &of, |_| Some(me)) else { return };
                if q != me { self.crime(me) }
                let Some(i) = self.idx(id) else { return };
                say!(self, "    {} gains control of {} for good", self.name(q), self.def(self.bf[i].card).name);
                self.claim(i, q, false);
            }
            Fx::PayX => {
                let mut n = 0u8;
                while n < 100 && self.can_pay(me, &Cost { g: n + 1, ..Cost::default() }, None, 0) { n += 1 }
                let of = self.open_players(me, true);
                if n == 0 || of.is_empty() { return }
                let w = self.weights(me);
                let best = |g: &Game, n: i32| of.iter().copied().filter(|&q| q != me).max_by(|&a, &b| {
                    let v = |q: u8| { let l = g.pl[q as usize].life; w[q as usize] * if n >= l { 100.0 } else { life_value(l) - life_value(l - n) } };
                    v(a).total_cmp(&v(b))
                });
                let src = c.src;
                let ks: Vec<i32> = (0..=n as i32).collect();
                let k = self.choose_number(me, "Pay how much for that much damage to a player?", about, &ks, |g| {
                    n as usize * g.try_each(me, 2, |g, k| if let (1, Some(q)) = (k, best(g, n as i32)) { g.pay(me, &Cost { g: n, ..Cost::default() }, None, 0); g.dmg_player(q, n as i32, &src, false) })
                }) as i32;
                if k == 0 { return }
                self.pay(me, &Cost { g: k as u8, ..Cost::default() }, None, 0);
                let Some(q) = self.choose_player(me, &format!("{k} damage to which player?"), about, &of, |g| best(g, k)) else { return };
                if q != me { self.crime(me) }
                say!(self, "    pays {k}: {k} damage to {}", self.name(q));
                self.dmg_player(q, k, &c.src, false);
            }
            Fx::OfferWheel { n, burn } => {
                let all = self.pl.len() as u8;
                let title = format!("Discard your hand and draw {n} cards?");
                let mut yes = vec![];
                for k in 0..all {
                    let q = (self.active + k) % all;
                    if !self.pl[q as usize].alive { continue }
                    let burn = if q == me { 0 } else { *burn };
                    if self.choose_may(q, &title, about, |g| g.joins_wheel(q, *n, burn, me)) { yes.push(q) }
                }
                // (in a trial the others' hands stay unseen: they only get longer)
                let trial = self.depth > 0;
                for &q in &yes {
                    let k = self.pl[q as usize].hand.len();
                    if trial && q != me { continue }
                    say!(self, "    {} discards {k} cards and draws {n}", self.name(q));
                    self.discard(q, k);
                }
                for &q in &yes { let had = if trial && q != me { self.pl[q as usize].hand.len() as i32 } else { 0 }; self.draw(q, (*n - had).max(0)) }
                if *burn > 0 { for q in yes { if q != me { say!(self, "    {burn} damage to {}", self.name(q)); self.dmg_player(q, *burn, &c.src, false) } } }
            }
            Fx::Pierce => self.pl[me as usize].pierce = true,
            Fx::Bare => for m in self.bf.iter_mut().filter(|m| m.ctrl != me && m.types & CREATURE != 0) { m.lost |= HEXPROOF | SHROUD },
            Fx::MillPlay => if let Some(card) = self.pop_top(me) {
                say!(self, "    mills {} (playable this turn)", self.def(card).name);
                self.pl[me as usize].exile.push(Playable { card, until: self.turn, burn: 0, free: false, owner: me, any: false, by: MILLED });
            },
            Fx::FlashAll => {
                let v: Vec<CardId> = self.pl[me as usize].gy.iter().copied().filter(|&k| self.def(k).types & (INSTANT | SORCERY) != 0).collect();
                say!(self, "    {} cards gain flashback", v.len());
                self.pl[me as usize].flashy = v;
            }
            Fx::Firebend { n } => {
                let all = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & CREATURE != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                let i = self.choose_perm(me, "Which # gains firebending?", about, false, all, |g| all(g).into_iter().max_by_key(|&i| (g.can_attack(&g.bf[i]), g.bf[i].p)));
                if let Some(i) = i { self.bf[i].fire += n }
            }
            Fx::Singe => if let Some(i) = self.idx(c.it.id).filter(|_| c.used.contains(&c.it.id)) { self.bf[i].singed = true },
            Fx::Deify | Fx::Immortal => {
                let up = matches!(fx, Fx::Deify);
                let god = self.db.sub_bit("God");
                let all = |g: &Game| (0..g.bf.len()).filter(|&i| g.targetable(i, me) && if up { g.bf[i].types & CREATURE != 0 && g.view(i).legendary } else { g.bf[i].subs & god != 0 }).collect::<Vec<_>>();
                let best = |g: &Game| all(g).into_iter().filter(|&i| g.side(i) == me && (up || g.bf[i].ckw & INDESTRUCTIBLE == 0)).max_by(|&a, &b| g.creature_value(a).total_cmp(&g.creature_value(b)));
                let Some(i) = self.choose_perm(me, if up { "Which # becomes a God?" } else { "Which God gets an indestructible counter?" }, about, false, all, best) else { self.pl[me as usize].no_target = true; return };
                let Some(i) = self.targeted(i, me) else { return };
                if up { self.bf[i].god = true; self.add_counters(i, 1) } else { self.bf[i].ckw |= INDESTRUCTIBLE }
            }
            Fx::Expend { then } => {
                let Some(i) = self.idx(c.src.id) else { return };
                if !self.sacrificed(i) { return }
                self.refresh();
                self.run(then, c);
            }
            _ => {}
        }
    }
}
