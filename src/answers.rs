//! Answers with bounce and exile: a creature of one's own out of the way of removal or a sweeper, all of them exchanged for new ones, a
//! graveyard exiled in response to what needs it. A child module of game.rs.
use super::*;
use crate::say;

impl Game {
    /// A sweeper that exiles, or deals this much damage: everyone may save the best of what would go, as from one that destroys.
    pub(super) fn sweep_rescue(&mut self, ids: &[u32], how: How, n: i32, src: &View) {
        for q in 0..self.pl.len() as u8 {
            if self.is_human(q) || !self.pl[q as usize].alive { continue }
            let mine: Vec<u32> = ids.iter().copied().filter(|&x| self.idx(x).is_some_and(|i| { let m = &self.bf[i];
                m.ctrl == q && (n == 0 || m.types & CREATURE != 0 && m.kw & INDESTRUCTIBLE == 0 && m.dmg + n >= m.t
                    && src.kw & MUTE == 0 && !self.guarded(i, src.colors, src.types) && self.pl[q as usize].no_dmg & src.colors == 0) })).collect();
            if mine.is_empty() { continue }
            self.step_aside(q, &mine);
            let best = mine.iter().filter_map(|&x| self.idx(x)).max_by(|&a, &b| self.perm_value(a).total_cmp(&self.perm_value(b)));
            let Some(i) = best else { continue };
            let id = self.bf[i].id;
            (self.sweeping, self.sweep, self.doom, self.hurt) = (true, true, Some(how), n);
            self.respond_protect(id);
            (self.sweeping, self.sweep, self.doom, self.hurt) = (false, false, None, 0);
        }
    }
    /// Does this protective card do anything against what sweeps the board?
    pub(super) fn outlasts(&self, card: CardId) -> bool {
        let r = &self.def(card).r;
        self.doom == Some(How::Destroy) && (r.protect.0 & INDESTRUCTIBLE != 0 || r.protect.0 & HEXPROOF == 0) || self.phases_out(card) || !r.prevents.is_empty()
    }
    pub(super) fn phases_out(&self, card: CardId) -> bool { self.def(card).r.spell.iter().any(|f| matches!(f, Fx::SlipOut | Fx::PhaseOut { .. })) }
    /// A spell in q's hand returns this creature of its own to hand (Unsummon), or suspends it, before the removal gets it.
    pub(super) fn whisked(&mut self, q: u8, id: u32) -> bool {
        let Some(i) = self.idx(id) else { return false };
        let m = &self.bf[i];
        if !matches!(self.doom, Some(How::Destroy | How::Exile | How::ExileUntil | How::Sacrifice | How::Bottom | How::TopOrBottom | How::Third | How::Top | How::Tuck)) { return false }
        // it comes to no harm
        if self.doom == Some(How::Destroy) && (m.kw & INDESTRUCTIBLE != 0 || self.hurt > 0 && m.dmg + self.hurt < m.t) { return false }
        // (suspended it is gone for two turns)
        let worth = self.perm_value(i);
        let Some((k, _)) = self.whiskers(q, id).into_iter().find(|x| x.1 == 0 || worth >= 7.0) else { return false };
        self.whisk(q, k, id);
        true
    }
    /// The spells in q's hand that can do this for one of its creatures: their places, and for how many turns it is suspended (0: back to hand).
    pub(super) fn whiskers(&self, q: u8, id: u32) -> Vec<(usize, i32)> {
        let Some(i) = self.idx(id) else { return vec![] };
        let m = &self.bf[i];
        // (a commander comes back to hand too: that saves only its tax, so the pilot doesn't)
        if self.stays_away(i) && !(self.is_human(q) && self.is_commander(m)) || m.owner != q || m.types & CREATURE == 0 || !self.targetable(i, q) { return vec![] }
        let h = &self.pl[q as usize].hand;
        (0..h.len()).filter(|&k| self.def(h[k]).types & INSTANT != 0).filter_map(|k| {
            let n = match self.def(h[k]).r.spell.first() {
                Some(Fx::Aim { f, fx, .. }) if matches!(fx[..], [Fx::Remove { how: How::Bounce, .. }]) && self.fits_at(f, i, q, 0) => 0,
                Some(Fx::SuspendTarget { n }) => *n,
                // --- staples
                Some(Fx::Ricochet { .. }) => 0,
                _ => return None,
            };
            self.legal(q, Action::Cast(From::Hand(k), 0)).then_some((k, n))
        }).collect()
    }
    /// It is cast on that creature.
    pub(super) fn whisk(&mut self, q: u8, k: usize, id: u32) {
        let card = self.pl[q as usize].hand[k];
        let n = match self.def(card).r.spell.first() { Some(Fx::SuspendTarget { n }) => *n, _ => 0 };
        say!(self, "  {} responds:", self.name(q));
        let (cost, v) = (self.spell_cost(q, card, From::Hand(k), 0), self.card_view(card, q));
        // --- axonil
        self.unpaid = true;
        self.pay(q, &cost, Some(&v), 0);
        if self.dead_of_barbs(q) { return }
        let unpaid = self.unpaid;
        self.pl[q as usize].hand.remove(k);
        self.to_gy(q, card);
        say!(self, "  cast {} for {}", self.def(card).name, cost.mv());
        self.say_burnt(q);
        self.stack.push(OnStack { card, ctrl: q, x: 0, mv: v.mv, target: None, warned: false });
        let stopped = self.countered(q, card, 0);
        self.on_cast(v, q, 0, unpaid);
        self.stack.pop();
        if stopped { self.countered_by = None; return }
        let Some(i) = self.idx(id) else { return };
        let it = self.bf[i].real();
        say!(self, "    {} {} ({}){}", if n > 0 { "Exile" } else { "Bounce" }, self.def(it).name, self.name(q), if n > 0 { ", suspended" } else { "" });
        self.leave(i, if n > 0 { How::Exile } else { How::Bounce });
        if n > 0 { if let Some(k) = self.pl[q as usize].gone.iter().rposition(|&x| x == it) { self.pl[q as usize].gone.remove(k); self.pl[q as usize].suspended.push((it, n)) } }
        self.refresh();
    }
    /// Synthetic Destiny in answer to a sweeper: the creatures that would go are exchanged for new ones, which enter after it.
    pub(super) fn exchanged(&mut self, fx: &'static Fx, c: &Ctx) {
        for q in self.opps(c.ctrl) {
            if self.is_human(q) { continue }
            // --- hermes
            if self.any.mirror && self.mirror_respond(q, &|g| g.apply(fx, &mut Game::again(c))) { continue }
            let Some(k) = self.pl[q as usize].hand.iter().position(|&h| self.def(h).r.before_end) else { continue };
            let a = Action::Cast(From::Hand(k), 0);
            if !self.legal(q, a) { continue }
            let sweep = |g: &mut Game| g.apply(fx, &mut Game::again(c));
            if if self.def(self.pl[q as usize].hand[k]).r.strips { self.dress(q) == Some(a) && self.dress_gain(q, a, &sweep) >= DRESS } else { self.exchange_gains(q, a, &sweep) } {
                say!(self, "  {} responds:", self.name(q));
                self.act(q, a);
            }
        }
    }
    /// The same in answer to removal aimed at one creature: is that better than losing it? Only a person's hint (the pilot had no use for it in 500 games).
    pub(super) fn destined(&self, q: u8, id: u32) -> Option<Action> {
        let how = self.doom?;
        let i = self.idx(id)?;
        if self.bf[i].types & CREATURE == 0 || how == How::Destroy && self.bf[i].kw & INDESTRUCTIBLE != 0 { return None }
        let k = self.pl[q as usize].hand.iter().position(|&h| self.exchanges(h))?;
        let a = Action::Cast(From::Hand(k), 0);
        (self.legal(q, a) && self.exchange_gains(q, a, &|g| if let Some(i) = g.idx(id) { g.go(i, how) })).then_some(a)
    }
    /// Is q better off with new creatures, cast before `kill`?
    pub(super) fn exchange_gains(&self, q: u8, a: Action, kill: &dyn Fn(&mut Game)) -> bool {
        let w = self.weights(q);
        let after = |cast: bool| {
            let mut g = self.probe();
            let mut new = vec![];
            if cast {
                let from = g.next_id;
                g.act(q, a);
                g.settle();
                // (a trial looks at once at what comes: it isn't there yet)
                while let Some(k) = g.bf.iter().position(|m| m.id >= from && m.ctrl == q) { new.push(g.bf.remove(k)) }
            }
            kill(&mut g);
            g.settle();
            g.bf.append(&mut new);
            g.refresh();
            g.score(q, &w)
        };
        after(true) > after(false) + 0.3
    }

    // ---- graveyards
    fn exiles_graveyard(fx: Option<&Fx>) -> bool { matches!(fx, Some(Fx::ExileGraveyard | Fx::ExileGraveyards | Fx::ExileAllGraveyards)) }
    /// q's abilities that exile a graveyard and can be used now.
    fn grave_answers(&self, q: u8) -> Vec<Action> {
        self.bf.iter().filter(|m| m.ctrl == q && !m.blank).flat_map(|m| self.def(m.card).r.act.iter().enumerate().filter(|(_, a)| !a.sorcery && Self::exiles_graveyard(a.fx.first())).map(|(k, _)| Action::Ability(m.id, k as u8, 0)))
            .filter(|&a| self.legal(q, a)).collect()
    }
    /// May this ability of q's exile that player's graveyard? (Hexproof: not if it targets the player.)
    fn grave_open(&self, q: u8, a: Action, whose: u8) -> bool {
        let Action::Ability(id, k, _) = a else { return false };
        whose == q || !self.veiled(whose) || self.idx(id).and_then(|i| self.act_at(i, k)).is_some_and(|a| matches!(a.fx.first(), Some(Fx::ExileAllGraveyards)))
    }
    /// Does this get something from a graveyard?
    pub(super) fn raises(fx: &Fx) -> bool {
        matches!(fx, Fx::Raise { .. } | Fx::RaiseTapped { .. } | Fx::RaiseEverything { .. } | Fx::Reanimate | Fx::ReturnDead { .. } | Fx::RegrowAll { .. } | Fx::ReturnTotal { .. } | Fx::NoteDown
            // --- staples
            | Fx::RaiseSome { .. } | Fx::Haunt { .. } | Fx::LivingDeath | Fx::ExperiencedReturn)
    }
    /// It is about to: an opponent may exile a graveyard in response.
    pub(super) fn grave_window(&mut self, fx: &'static Fx, c: &Ctx) {
        for q in self.opps(c.ctrl) {
            if self.over { continue }
            let acts = self.grave_answers(q);
            if acts.is_empty() { continue }
            let w = self.weights(q);
            let after = |a: Action, whose: u8| {
                let mut g = self.probe();
                g.prey = Some(whose);
                g.act(q, a);
                g.settle();
                g.apply(fx, &mut Game::again(c));
                g.settle();
                g.score(q, &w)
            };
            let base = after(Action::Pass, q);
            let mut best = (base + 0.5, None);
            for &a in &acts { for whose in 0..self.pl.len() as u8 {
                if !self.pl[whose as usize].alive || self.pl[whose as usize].gy.is_empty() || !self.grave_open(q, a, whose) { continue }
                let v = after(a, whose);
                if v > best.0 { best = (v, Some((a, whose))) }
            } }
            self.exile_in_response(q, c.src.card, acts[0], best.1);
        }
    }
    /// Player q does, or is asked about, the best of it.
    fn exile_in_response(&mut self, q: u8, to: CardId, first: Action, best: Option<(Action, u8)>) -> bool {
        let a = best.map_or(first, |b| b.0);
        let Action::Ability(id, ..) = a else { return false };
        let by = self.bf[self.idx(id).unwrap()].card;
        let title = self.titled(q, || format!("Exile a graveyard with {} in response to {}?", self.def(by).name, self.def(to).name));
        if !self.choose_may(q, &title, Some(by), |_| best.is_some()) || self.over { return false }
        say!(self, "  {} responds:", self.name(q));
        self.prey = best.map(|b| b.1);
        self.act(q, a);
        self.prey = None;
        true
    }
    /// Player p's loop needs its graveyard: an opponent exiles it in response.
    pub(super) fn grave_broken(&mut self, p: u8) -> bool {
        for q in self.opps(p) {
            if self.over { continue }
            let Some(a) = self.grave_answers(q).into_iter().find(|&a| self.grave_open(q, a, p)) else { continue };
            if self.exile_in_response(q, self.deck(p).commander, a, Some((a, p))) && self.pl[p as usize].gy.is_empty() { return true }
        }
        false
    }
    /// Somebody at the table lives from the graveyard, and an ability to exile it can wait for the moment it is needed.
    pub(crate) fn grave_waits(&self, p: u8, a: Action) -> bool {
        let Action::Ability(id, k, _) = a else { return false };
        self.idx(id).and_then(|i| self.act_at(i, k)).is_some_and(|a| Self::exiles_graveyard(a.fx.first()))
            && self.opps(p).into_iter().any(|q| self.deck(q).looper && !self.pl[q as usize].endless || self.noter(q))
    }
    /// The opponent whose graveyard is worth most to exile, of those that can be targeted, and how much.
    pub(crate) fn grave_prey(&self, p: u8) -> Option<(f32, u8)> {
        let w = self.weights(p);
        let mut g = self.shallow();
        g.log = None;
        self.opps(p).into_iter().filter(|&q| !self.pl[q as usize].gy.is_empty() && !self.veiled(q)).map(|q| {
            let worth = |g: &Game| g.own(q) + g.graveyard(q);
            let had = worth(&g);
            let gy = std::mem::take(&mut g.pl[q as usize].gy);
            let v = (w[q as usize] + 0.15) * (had - worth(&g));
            g.pl[q as usize].gy = gy;
            (v, q)
        }).max_by(|a, b| a.0.total_cmp(&b.0).then_with(|| self.pl[a.1 as usize].gy.len().cmp(&self.pl[b.1 as usize].gy.len())).then(b.1.cmp(&a.1)))
    }
    /// A land that exiles a graveyard as it enters.
    pub(crate) fn is_bog(&self, c: CardId) -> bool { let d = self.def(c); d.types & LAND != 0 && d.r.trig.iter().any(|t| t.on == Ev::EnterSelf && Self::exiles_graveyard(t.fx.first())) }
    /// What such a land would do now; None if there is nobody at the table who needs a graveyard.
    pub(crate) fn bog_worth(&self, p: u8) -> Option<f32> {
        if !self.opps(p).into_iter().any(|q| self.deck(q).recursion > 0.0 || self.deck(q).looper || self.noter(q)) { return None }
        Some(self.grave_prey(p).map_or(0.0, |x| x.0))
    }
    /// q's instants that destroy or exile its own permanent `id`, which somebody is about to take for good.
    pub(crate) fn deniers(&self, q: u8, id: u32) -> Vec<Action> {
        let Some(i) = self.idx(id) else { return vec![] };
        let takes = |c: CardId| {
            let d = self.def(c);
            let x = self.ctx(q, self.card_view(c, q));
            d.types & INSTANT != 0 && matches!(d.r.spell.first(), Some(Fx::Remove { how: how @ (How::Destroy | How::Exile), to: Sel::Target(f) }) if self.targetable_as(i, q, Some((d.colors, d.types))) && self.takes_own(f, i, *how, &x))
        };
        let h = &self.pl[q as usize].hand;
        let all: Vec<Action> = (0..h.len()).filter(|&k| takes(h[k])).map(|k| Action::Cast(From::Hand(k), 0)).collect();
        if all.is_empty() { return all }
        let mut g = self.shallow();
        g.aim = Some(id);
        all.into_iter().filter(|&a| g.legal(q, a)).collect()
    }
    /// The best of them, if q is better off with it than after the theft (`take`).
    pub(crate) fn denial(&self, q: u8, id: u32, take: &dyn Fn(&mut Game)) -> Option<Action> {
        if self.perm_value(self.idx(id)?) < 5.0 { return None }
        let all = self.deniers(q, id);
        if all.is_empty() { return None }
        let w = self.weights(q);
        let after = |a: Option<Action>| {
            let mut g = self.probe();
            if let Some(a) = a { g.aim = Some(id); g.act(q, a); g.aim = None }
            if g.idx(id).is_some() { take(&mut g) }
            g.settle();
            g.score(q, &w)
        };
        let least = after(None) + 0.5;
        all.into_iter().map(|a| (after(Some(a)), a)).filter(|x| x.0 > least).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    }
    /// Somebody is about to take permanent `id` of q's for good: rather than that q removes it.
    pub(crate) fn denies(&mut self, q: u8, id: u32, take: &dyn Fn(&mut Game)) {
        if self.depth > 0 || self.is_human(q) || self.split_second() { return }
        let Some(a) = self.denial(q, id, take) else { return };
        say!(self, "  {} responds:", self.name(q));
        self.deny(q, id, a);
    }
    pub(crate) fn deny(&mut self, q: u8, id: u32, a: Action) {
        self.aim = Some(id);
        self.act(q, a);
        self.aim = None;
    }
}
