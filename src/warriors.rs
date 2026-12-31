//! Rules around the attack: additional combat and main phases, Cowards, tokens that enter attacking, forced attacks and blocks, multiplied
//! damage, other ways to pay for a spell (dash, overload, spree, a sacrifice), lands on the back of spells. A child module of game.rs.
use super::*;
use crate::pilot::Target;
use crate::say;

impl Game {
    // ---- phases
    /// Goes on to the next phase; false: the turn is over.
    pub fn next_phase(&mut self) -> bool {
        if !self.more.is_empty() {
            self.back.get_or_insert(self.phase);
            self.phase = self.more.remove(0);
            // --- axonil
            if self.any.burn && self.phase == Phase::Main2 { self.after_combat() }
            return true;
        }
        self.phase = match self.back.take().unwrap_or(self.phase) { Phase::Main1 => Phase::Combat, Phase::Combat => Phase::Main2, Phase::Main2 => {
            // --- named3
            if self.late_combat() { self.back = Some(Phase::Main2); self.phase = self.more.remove(0); return true }
            return false
        } };
        if self.phase == Phase::Main2 { self.sculpted(self.active) }
        // --- axonil
        if self.any.burn && self.phase == Phase::Main2 { self.after_combat() }
        true
    }
    /// Full Throttle, at the beginning of a combat.
    pub fn untap_attackers(&mut self) {
        if self.throttle { for m in &mut self.bf { if m.attacked && m.types & CREATURE != 0 { m.wake() } } }
    }
    /// Does this attack without being ready? `q`: against this player.
    pub(crate) fn rushes(&self, m: &Perm, q: Option<u8>) -> bool {
        // --- named7 (Instill Energy)
        self.any.named && self.bf.iter().any(|o| o.attached == m.id && !o.blank && self.def(o.card).r.spurs) ||
        self.any.rush && self.bf.iter().filter(|o| !o.blank && self.def(o.card).r.rush).any(|o| match q {
            Some(q) => q != o.ctrl,
            None => o.ctrl == m.ctrl || self.opps(o.ctrl).iter().any(|&q| q != m.ctrl),
        })
    }
    /// Activated abilities of creatures don't work (Cursed Totem).
    pub fn totem(&self) -> bool {
        self.any.totem && self.bf.iter().any(|m| !m.blank && self.def(m.card).r.totem)
    }
    /// A copy that keeps its own name.
    pub(super) fn renamed(&self, m: &Perm) -> bool {
        m.orig.is_some_and(|o| self.def(o).r.own_name)
    }

    #[cfg(test)]
    pub fn kill(&mut self, i: usize) {
        self.leave(i, How::Destroy);
        self.settle();
    }

    // ---- damage
    /// How often damage from this source counts against q and q's permanents.
    pub fn times(&self, src: &View, q: u8) -> i32 {
        let mut n = 1;
        if self.any.double && src.types & CREATURE != 0 { n = self.doubles(src.ctrl) }
        if q != src.ctrl { n *= self.pl[src.ctrl as usize].times }
        n
    }
    fn doubles(&self, p: u8) -> i32 {
        1 << self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.double_damage).count().min(8)
    }
    /// The same for p's creatures against an opponent.
    pub fn strength(&self, p: u8) -> i32 {
        self.pl[p as usize].times * if self.any.double { self.doubles(p) } else { 1 } * self.opp_strength(p)
    }
    /// Creatures dealt combat damage to players.
    pub(super) fn count_hits(&mut self, hits: &[(View, u8)]) {
        for (v, q) in hits {
            if v.kw & HIT_DRAWS != 0 { self.draw(v.ctrl, 1) }
            if v.kw & HIT_DISCARDS != 0 { self.discard(*q, 1); }
            if self.any.hits { self.pl[v.ctrl as usize].hits.push(*v) }
            for _ in 0..self.pl[v.ctrl as usize].loot.iter().filter(|x| *x == q).count() {
                say!(self, "    {} makes 1 Treasure", self.name(v.ctrl));
                self.enter(self.db.treasure, v.ctrl, v.ctrl, 0, true, false, None);
            }
        }
    }

    // ---- paying in another way
    /// What p may sacrifice for a cost, least valuable first.
    pub fn victims(&self, p: u8, f: &Filter) -> Vec<u32> {
        let mut v: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.sacrificable(i) && self.fits_at(f, i, p, 0)).map(|i| (self.perm_value(i) + self.kin_loss(i), self.bf[i].id)).collect();
        self.loans_first(p, &mut v);
        v.sort_by(|a, b| a.0.total_cmp(&b.0));
        v.into_iter().map(|x| x.1).collect()
    }
    pub(super) fn choice_ok(&self, p: u8, card: CardId, from: From, x: i32) -> bool {
        let r = &self.def(card).r;
        if !r.spree.is_empty() && !(1..1 << r.spree.len()).contains(&x) { return false }
        // --- blocks
        if r.one_half && x.count_ones() != 1 { return false }
        if r.escalate_tap && !self.escalates(p, card, x) { return false }
        if r.or_discard && x == 0 { return self.pl[p as usize].hand.len() > matches!(from, From::Hand(_)) as usize }
        if let Some(f) = &r.sac_cost { if !self.victims(p, f).contains(&(x as u32)) { return false } }
        if !r.pick_one.is_empty() { return (1..=r.pick_one.len() as i32).contains(&x) && (x < r.pick_one.len() as i32 || r.last_if.as_ref().is_none_or(|k| self.cond(k, &self.ctx(p, self.card_view(card, p))))) }
        if !r.or_modes.is_empty() { return (0..=r.or_modes.len() as i32).contains(&x) && (x == 0 || {
            // (a pilot casts what harms only at what it wants gone)
            let any = self.is_human(p) || !self.hurts(card, x);
            self.lone_targets(p, card, x).is_none_or(|v| v.iter().any(|&t| any || self.idx(t).is_some_and(|i| self.unwanted(i, p)))) && !self.nothing_lies(&r.or_modes[(x - 1) as usize], p)
        }) }
        if let (1, Some(f)) = (x, &r.counter_or) { return (0..self.bf.len()).any(|i| self.targetable(i, p) && self.fits_at(f, i, p, 0) && (self.is_human(p) || !f.wide() || self.unwanted(i, p))) }
        if x == 0 && r.blight_cost > 0 && !self.bf.iter().any(|m| m.ctrl == p && m.types & CREATURE != 0) { return false }
        // --- named3
        if let Some(f) = &r.sac_less { return x >= 0 && self.many(p, f, 0).len() >= x as usize }
        if r.sac_x { return x >= 0 && self.givable(p).len() >= x as usize }
        let (1, Some(k)) = (x, &r.other) else { return true };
        let v = self.card_view(card, p);
        k.cond.as_ref().map_or(true, |c| self.cond(c, &self.ctx(p, v))) && (k.life == 0 || self.pl[p as usize].life > k.life)
            && k.sac.as_ref().map_or(true, |f| !self.victims(p, f).is_empty())
            // --- named7
            && k.homes.as_ref().is_none_or(|e| self.homing(p, &e.f, !k.home).len() as i32 >= self.num(&e.n, &self.ctx(p, v))) && self.pitchable(p, &k.pitches, from)
            && k.exile.as_ref().map_or(true, |e| {
                let have = self.pl[p as usize].hand.iter().enumerate().filter(|&(i, &h)| from != From::Hand(i) && self.fits(&e.f, &self.card_view(h, p), p, 0)).count();
                have as i32 >= self.num(&e.n, &self.ctx(p, v))
            })
    }
    /// The part of the cost that isn't mana. Returns X for the resolution: a sacrificed creature becomes its power.
    pub(super) fn pay_choice(&mut self, p: u8, card: CardId, x: i32) -> i32 {
        let r = &self.def(card).r;
        if r.or_discard && x == 0 { self.discard_worst(p); return 0 }
        if r.sac_cost.is_some() {
            // (a Treasure spent for the mana may set off its death: then that was the sacrifice)
            let Some(i) = self.idx(x as u32) else { return 0 };
            let pw = if r.sac_mv { self.def(self.bf[i].card).mv } else { self.bf[i].p.max(0) };
            self.sacked = Some(self.bf[i].real());
            // --- sets
            if self.any.sets { self.moved = vec![self.view(i)] }
            say!(self, "    sacrifices {}", self.def(self.bf[i].card).name);
            self.leave(i, How::Sacrifice);
            return pw;
        }
        if !r.spree.is_empty() { say!(self, "    modes {}", (0..r.spree.len()).filter(|k| x >> k & 1 == 1).map(|k| (k + 1).to_string()).collect::<Vec<_>>().join(", ")) }
        if r.escalate_tap && x.count_ones() > 1 { self.tap_for(p, &self.any_creature().clone(), x.count_ones() as usize - 1, card) }
        if r.blight_cost > 0 && x == 0 { self.blight(p, r.blight_cost) }
        // --- named3
        if let Some(f) = &r.sac_less { if x > 0 { let v = self.card_view(card, p); self.sac_many(p, f, View { id: 0, ..v }, x) } return 0 }
        if r.sac_x {
            let n = x as usize;
            for id in self.choose_perms(p, "Sacrifice which creatures?", Some(card), |g| g.givable(p), n, n, |g| g.givable(p).into_iter().take(n).collect()) {
                let i = self.idx(id).unwrap();
                say!(self, "    sacrifices {}", self.def(self.bf[i].card).name);
                self.leave(i, How::Sacrifice);
            }
            return x;
        }
        let (1, Some(k)) = (x, &r.other) else { return x };
        say!(self, "    {}", k.name);
        if let Some(f) = &k.sac {
            let v = self.choose_perms(p, "Sacrifice which #?", Some(card), |g| g.victims(p, f), 1, 1, |g| g.victims(p, f).into_iter().take(1).collect());
            if let Some(i) = v.first().and_then(|&v| self.idx(v)) {
                // --- names3
                say!(self, "    {} {}", if k.home { "returns" } else { "sacrifices" }, self.def(self.bf[i].card).name);
                self.leave(i, if k.home { How::Bounce } else { How::Sacrifice });
            }
        }
        // --- named7
        if let Some(e) = &k.homes { self.send_homes(p, card, e, !k.home) }
        if !k.pitches.is_empty() { self.pitch_all(p, card, &k.pitches) }
        if let Some(e) = &k.exile {
            for _ in 0..self.num(&e.n, &self.ctx(p, self.card_view(card, p))) {
                let ok = |g: &Game, k: CardId| g.fits(&e.f, &g.card_view(k, p), p, 0);
                let best = |g: &Game| { let h = &g.pl[p as usize].hand; (0..h.len()).filter(|&i| ok(g, h[i])).min_by(|&a, &b| g.want(p, h[a]).total_cmp(&g.want(p, h[b]))) };
                let i = self.choose_hand(p, "Exile which card from your hand?", Some(card), false, ok, best).unwrap();
                let c = self.pl[p as usize].hand.remove(i);
                say!(self, "    exiles {}", self.def(c).name);
                self.pl[p as usize].gone.push(c);
            }
        }
        // --- xyris
        if k.life > 0 { self.lose_life(p, k.life) }
        if k.gift_life > 0 { self.gift_life(p, card, k.gift_life) }
        x
    }
    /// Spree: the chosen modes.
    pub(super) fn run_modes(&mut self, card: CardId, c: &mut Ctx) {
        for (k, m) in self.def(card).r.spree.iter().enumerate() { if c.x >> k & 1 == 1 { self.run(&m.fx, c) } }
        if let (Some(m), true) = (self.def(card).r.or_modes.get((c.x - 1).max(0) as usize), c.x > 0) { self.run(m, c) }
        if let Some(m) = self.def(card).r.pick_one.get((c.x - 1).max(0) as usize) { self.run(m, c) }
    }
    /// A land that enters tapped unless its controller pays life: worth it if a spell in hand needs just this mana.
    pub(super) fn pay_or_tapped(&mut self, i: usize, life: i32) {
        let p = self.bf[i].ctrl;
        let q = &self.pl[p as usize];
        let mana = self.mana_available(p);
        let need = self.active == p && q.life > 4 * life && q.hand.iter().enumerate().map(|(k, &c)| (From::Hand(k), c)).chain(self.at_home(p))
            .any(|(f, c)| self.def(c).types & LAND == 0 && self.spell_cost(p, c, f, self.def(c).plain_x()).mv() == mana);
        let (card, enough) = (self.bf[i].card, self.pl[p as usize].life > life);
        let title = self.titled(p, || format!("Pay {life} life so that it enters untapped?"));
        if if enough { self.choose_may(p, &title, Some(card), |_| need) } else { need } {
            say!(self, "    pays {life} life");
            self.lose_life(p, life);
        } else { self.bf[i].tapped = true }
    }

    // ---- effects
    /// Opponents' creatures (or q's) that may be targeted, the most useful blockers first; those that already can't block last.
    fn blockers(&self, me: u8, src: u32, f: &Filter, max: i32, q: Option<u8>) -> Vec<u32> {
        let mut v: Vec<(bool, f32, u32)> = (0..self.bf.len()).filter(|&i| {
            let m = &self.bf[i];
            m.ctrl != me && q.map_or(true, |q| m.ctrl == q) && m.types & CREATURE != 0 && m.p <= max && self.targetable(i, me) && self.fits_at(f, i, me, src)
        }).map(|i| (!self.can_block(&self.bf[i], SCARES), -self.creature_value(i), self.bf[i].id)).collect();
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        v.into_iter().map(|x| x.2).collect()
    }
    /// Which of these targets makes the attack go best: the one being fought, or the one to come. In a pilot's trial the first.
    pub(super) fn best_for_attack(&self, p: u8, n: usize, go: impl Fn(&mut Game, usize)) -> usize {
        if self.depth > 0 || n < 2 { return 0 }
        self.try_each(p, n, |g, k| {
            go(g, k);
            g.refresh();
            if g.bf.iter().any(|m| m.attacking.is_some()) { g.fight_on(None) } else if g.attack_ahead() && g.active == p { g.attack_now() }
        })
    }
    fn set_type(&mut self, id: u32, sub: &str, lasting: bool) {
        let Some(i) = self.idx(id) else { return };
        let d = self.def(self.bf[i].card);
        let k = self.db.sub_bit(sub) | if d.kw & CHANGELING != 0 { 0 } else { d.subs & self.db.other_types };
        self.bf[i].csub = Some(k);
        if lasting { self.bf[i].csub_after = Some(k) }
        self.bf[i].subs = k;
    }
    pub(super) fn apply_warriors(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::Exert => if let Some(i) = self.idx(c.src.id) { self.bf[i].exerted = true },
            Fx::MoreCombats { n, main } => {
                let n = self.num(n, c);
                say!(self, "    {} additional combat phase{}", n, if n > 1 { "s" } else { "" });
                if self.phase == Phase::Combat { self.extra_combat += n } else {
                    if *main { self.more.insert(0, Phase::Main2) }
                    for _ in 0..n { self.more.insert(0, Phase::Combat) }
                }
            }
            Fx::UntapEachCombat => self.throttle = true,
            Fx::BecomeType { sub, to, lasting } => {
                let bit = self.db.sub_bit(sub);
                let ids = match to {
                    Sel::Defending(f) => self.blockers(me, c.src.id, f, i32::MAX, Some(c.that)),
                    // (what isn't meant to keep it from blocking is for its own attackers)
                    Sel::Target(f) if sub != "Coward" => {
                        let mut v: Vec<(i32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.bf[i].subs & bit == 0 && self.targetable(i, me) && self.fits_at(f, i, me, c.src.id) && self.can_attack(&self.bf[i])).map(|i| (-self.bf[i].p, self.bf[i].id)).collect();
                        v.sort();
                        self.or_all(me, v.into_iter().map(|x| x.1).collect(), |i| self.targetable(i, me) && self.fits_at(f, i, me, c.src.id))
                    }
                    Sel::Target(f) => self.or_all(me, self.blockers(me, c.src.id, f, i32::MAX, None), |i| self.targetable(i, me) && self.fits_at(f, i, me, c.src.id)),
                    _ => self.sel_perms(None, to, c),
                };
                let title = self.titled(me, || format!("Which creature becomes a {sub}?"));
                let k = self.ask_by(me, &title, Some(c.src.card), ids.len(), |_, k| Pick::Perm(ids[k]), |g| g.best_for_attack(me, ids.len().min(5), |g, k| g.set_type(ids[k], sub, *lasting)));
                let Some(i) = ids.get(k).and_then(|&x| self.idx(x)) else { return };
                // (Krenko as a Coward makes a Goblin fewer: he isn't one any more)
                let was: Vec<&str> = if self.bf[i].csub.is_some() { vec![] } else { self.kinds_of(&self.bf[i]).iter().map(|s| s.as_str()).filter(|&s| s != sub).collect() };
                let lost = if was.is_empty() || self.bf[i].kw & CHANGELING != 0 { String::new() } else { format!(" and is no {} any more", was.join(" ")) };
                say!(self, "    {} ({}) becomes a {sub}{lost}", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                if let Some(i) = self.targeted(i, me) { let id = self.bf[i].id; self.set_type(id, sub, *lasting) }
            }
            Fx::NoBlock { f } => self.no_block.push(f),
            Fx::CantBlock { f, max } => {
                let max = self.num(max, c);
                let ids = self.or_all(me, self.blockers(me, c.src.id, f, max, None), |i| self.bf[i].p <= max && self.targetable(i, me) && self.fits_at(f, i, me, c.src.id));
                let k = self.ask_by(me, "Which creature can't block this turn?", Some(c.src.card), ids.len(), |_, k| Pick::Perm(ids[k]), |g| g.best_for_attack(me, ids.len().min(5), |g, k| if let Some(i) = g.idx(ids[k]) { g.bf[i].tkw |= CANT_BLOCK }));
                let Some(i) = ids.get(k).and_then(|&x| self.idx(x)) else { return };
                say!(self, "    {} ({}) can't block", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                if let Some(i) = self.targeted(i, me) { self.bf[i].tkw |= CANT_BLOCK }
            }
            Fx::AttackingToken { name, n, until, awake } => {
                let n = self.num(n, c).min(150 - self.bf.iter().filter(|m| m.ctrl == me).count() as i32);
                if n <= 0 { return }
                say!(self, "    {} makes {n} {name}, attacking", self.name(me));
                let at = self.idx(c.it.id).map_or(0, |i| self.bf[i].at);
                // (a trigger for the whole attack doesn't say whom: the player "it" attacks)
                let whom = Some(c.that).filter(|&q| q != me).or_else(|| self.idx(c.it.id).and_then(|i| self.bf[i].attacking)).filter(|&q| q != me && self.pl[q as usize].alive);
                for _ in 0..n {
                    let from = self.next_id;
                    self.enter(self.db.index[name], me, me, 0, !*awake, false, whom);
                    // (and what a doubler adds)
                    for m in self.bf.iter_mut().filter(|m| m.id >= from && m.ctrl == me) { (m.until, m.at) = (*until, at) }
                }
            }
            Fx::CopyAttacker => {
                let Some((q, at)) = self.idx(c.src.id).map(|i| (self.bf[i].attacking, self.bf[i].at)) else { return };
                let mut all: Vec<(f32, u32, CardId)> = (0..self.bf.len()).filter(|&i| {
                    let m = &self.bf[i];
                    m.id != c.src.id && m.attacking.is_some() && m.ctrl == me && self.targetable(i, me) && !self.is_legend(m)
                }).map(|i| (-self.creature_value(i), self.bf[i].id, self.bf[i].card)).collect();
                all.sort_by(|a, b| a.0.total_cmp(&b.0));
                all.dedup_by_key(|x| x.2);
                let go = |g: &mut Game, k: usize| {
                    let id = g.enter_as(all[k].2, me, me, 0, true, false, q, true);
                    if let Some(i) = g.idx(id) { g.bf[i].at = at }
                };
                let k = self.ask_by(me, "Copy which attacker?", Some(c.src.card), all.len(), |_, k| Pick::Perm(all[k].1), |g| g.best_for_attack(me, all.len().min(4), go));
                if all.is_empty() { return }
                say!(self, "    {} gets a copy of {}", self.name(me), self.def(all[k].2).name);
                go(self, k);
            }
            Fx::Mime => {
                let mut all: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| {
                    let m = &self.bf[i];
                    m.id != c.src.id && m.ctrl == me && m.types & CREATURE != 0 && m.orig.is_none() && m.types & LAND == 0 && self.targetable(i, me)
                }).map(|i| (-self.creature_value(i) - self.bf[i].p as f32, self.bf[i].id)).collect();
                all.sort_by(|a, b| a.0.total_cmp(&b.0));
                let person = self.is_human(me);
                if !person { all.truncate(5) }
                let go = |g: &mut Game, k: usize| {
                    let (Some(i), Some(j)) = (g.idx(c.src.id), all.get(k).and_then(|x| g.idx(x.1))) else { return };
                    g.bf[i].orig = Some(g.bf[i].card);
                    g.bf[i].card = g.bf[j].card;
                    for m in [i, j] {
                        g.bf[m].tp += 2;
                        g.bf[m].tkw |= HASTE | MUST_ATTACK;
                    }
                };
                let n = all.len();
                let k = if self.depth > 0 { 0 } else {
                    self.ask_each(me, "Become a copy of which creature?", Some(c.src.card), n + 1, |_, k| or_none(all.get(k).map(|x| Pick::Perm(x.1))), |g, k| {
                        go(g, k);
                        g.refresh();
                        g.attack_now();
                        // it is worth itself again afterwards
                        if let Some(i) = g.idx(c.src.id) { if let Some(o) = g.bf[i].orig.take() { g.bf[i].card = o } }
                    })
                };
                if let Some(x) = all.get(k) { say!(self, "    {} becomes a copy of {}", self.def(c.src.card).name, self.def(self.bf[self.idx(x.1).unwrap()].card).name) }
                go(self, k);
            }
            Fx::Enlist => {
                let mut all: Vec<(i32, u32)> = self.bf.iter().filter(|m| m.ctrl == me && m.id != c.src.id && m.types & CREATURE != 0 && m.attacking.is_none() && !m.tapped && m.p > 0 && (!m.sick || m.kw & HASTE != 0))
                    .map(|m| (-m.p, m.id)).collect();
                all.sort();
                if !self.is_human(me) { all.truncate(3) }
                let go = |g: &mut Game, k: usize| {
                    let (Some(i), Some(j)) = (g.idx(c.src.id), all.get(k).and_then(|x| g.idx(x.1))) else { return };
                    g.bf[j].tapped = true;
                    g.bf[i].tp += g.bf[j].p;
                };
                let n = if all.is_empty() { 0 } else { all.len() + 1 };
                let k = self.ask_by(me, "Tap which creature to add its power?", Some(c.src.card), n, |_, k| or_none(all.get(k).map(|x| Pick::Perm(x.1))), |g| g.best_for_attack(me, n, go));
                if let Some(x) = all.get(k) { say!(self, "    enlists {}", self.def(self.bf[self.idx(x.1).unwrap()].card).name) }
                go(self, k);
            }
            Fx::May { fx } => {
                // --- blocks
                // (two Enduring Scalelords: each time is tried out with all that follow; so on a copy the loop ends some time)
                self.mays += 1;
                if self.depth > 0 && self.mays > 40 { return }
                let (src, it, that, x, n) = (c.src, c.it, c.that, c.x, c.n);
                // ("up to two target creatures" are two of these: what one has aimed at isn't there for the next)
                let used = c.used.clone();
                let go = |g: &mut Game, k: usize| if k == 0 { g.run(fx, &mut Ctx { ctrl: me, src, it, that, x, n, used: used.clone(), counting: false }) };
                let title = self.titled(me, || format!("You may: {}. Do it?", self.words_on(fx, &c.src, &c.it)));
                // (nothing there for something bad but its own: not at a tie)
                let spare = match fx.first() { Some(Fx::Aim { f, own: false, fx, .. }) => self.only_harms_own(f, fx, c), _ => None };
                let k = match spare {
                    Some(idle) => self.ask_by(me, &title, Some(src.card), 2, |_, k| yes_no(k), |g| if idle { 1 } else { 1 - g.try_each(me, 2, |g, k| go(g, 1 - k)) }),
                    None => self.ask_each(me, &title, Some(src.card), 2, |_, k| yes_no(k), go),
                };
                if k == 0 {
                    let mut inner = Ctx { ctrl: me, src, it, that, x, n, used, counting: false };
                    self.run(fx, &mut inner);
                    c.used = inner.used;
                }
            }
            Fx::As { who, fx } => for q in self.players(who, c) {
                let mut k = Ctx { it: c.it, that: c.that, x: c.x, n: c.n, ..self.ctx(q, c.src) };
                self.run(fx, &mut k);
            },
            Fx::UnlessPays { cost, fx } => {
                // --- tally ({X}: what was chosen for the spell)
                let cost = &Cost { g: (cost.g as i32 + cost.x as i32 * c.x).clamp(0, 250) as u8, x: 0, ..*cost };
                let q = c.it.ctrl;
                if self.pl[q as usize].alive && self.can_pay(q, cost, None, 0) {
                    // it is paid if the mana has nothing better to do
                    let title = self.titled(q, || format!("Pay {}? If not: {}", cost_text(cost), self.words(fx)));
                    if self.choose_may(q, &title, Some(c.src.card), |s| { let mut g = s.probe(); g.pay(q, cost, None, 0); s.prospects(q) - g.prospects(q) + s.toll_worth(q, cost, None) < 2.5 }) {
                        say!(self, "    {} pays {}", self.name(q), cost.mv());
                        self.pay(q, cost, None, 0);
                        return;
                    }
                }
                self.run(fx, c);
            }
            Fx::GoadAll { f } => for id in self.each(f, c) {
                let i = self.idx(id).unwrap();
                self.bf[i].goaded |= 1 << me;
            },
            Fx::KeywordCounter { kw, to, goad } => {
                let go = |g: &mut Game, ids: &[u32]| for &id in ids {
                    let Some(i) = g.idx(id) else { continue };
                    g.bf[i].ckw |= kw.0;
                    if *goad { g.bf[i].goaded |= 1 << me }
                };
                let Sel::Target(f) = to else {
                    let ids = self.sel_perms(None, to, c);
                    return go(self, &ids);
                };
                // our best attackers, or an opponent's strongest creatures (for the goading)
                let mut all: Vec<(bool, i32, u32)> = (0..self.bf.len()).filter(|&i| self.targetable(i, me) && self.fits_at(f, i, me, c.src.id)).map(|i| {
                    let m = &self.bf[i];
                    (!(m.ctrl == me && self.can_attack(m) && m.kw & kw.0 == 0), -m.p, m.id)
                }).collect();
                all.sort();
                let mut few: Vec<u32> = all.iter().filter(|x| !x.0).take(3).map(|x| x.2).collect();
                few.extend(all.iter().filter(|x| x.0).take(4).map(|x| x.2));
                let n = few.len();
                let few = self.or_all(me, few, |i| all.iter().any(|x| x.2 == self.bf[i].id));
                let k = self.ask_by(me, "Which # gets the counter?", Some(c.src.card), few.len(), |_, k| Pick::Perm(few[k]), |g| g.best_for_attack(me, n, |g, k| go(g, &few[k..k + 1])));
                let Some(i) = few.get(k).and_then(|&x| self.idx(x)) else { return };
                say!(self, "    on {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                if let Some(i) = self.targeted(i, me) { let id = self.bf[i].id; go(self, &[id]) }
            }
            Fx::DoublePower => {
                let mine = |g: &Game| (0..g.bf.len()).filter(|&i| (g.bf[i].ctrl == me || g.is_human(me)) && g.bf[i].types & CREATURE != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                let best = self.choose_perm(me, "Double the power of which creature?", Some(c.src.card), false, mine, |g| mine(g).into_iter().find(|&i| g.fuels(me, i)).or_else(|| mine(g).into_iter().max_by_key(|&i| {
                    let m = &g.bf[i];
                    (m.ctrl == me, m.attacking.is_some() || g.can_attack(m), !m.blocked || m.kw & TRAMPLE != 0, m.p * if m.kw & DOUBLE != 0 { 2 } else { 1 })
                })));
                if let Some(i) = best {
                    say!(self, "    {} has power {}", self.def(self.bf[i].card).name, 2 * self.bf[i].p);
                    if self.bf[i].p < HUGE { self.bf[i].tp += self.bf[i].p }
                }
            }
            Fx::DamageTimes { n } => self.pl[me as usize].times = (self.pl[me as usize].times * n).min(1000),
            Fx::TreasureOnHit => {
                let of = self.open_players(me, false);
                let q = self.choose_player(me, "Treasures for damage to which opponent?", Some(c.src.card), &of, |g| g.opps(me).into_iter().max_by_key(|&q| (g.bf.iter().filter(|m| m.attacking == Some(q) && !m.blocked).count(), -g.pl[q as usize].life)));
                if let Some(q) = q { self.pl[me as usize].loot.push(q) }
            }
            Fx::DiscardForMana => {
                let go = |g: &mut Game, k: usize| {
                    let n = (0..k).filter(|_| g.discard_worst(me).is_some()).count() as i32;
                    g.draw(me, n);
                    if n > 0 { g.add_mana(me, n, 'R', false, true) }
                };
                let most = self.pl[me as usize].hand.len().min(self.pl[me as usize].library.len()).min(7);
                let best = |s: &Game| {
                    let mut best = (f32::MIN, 0);
                    if s.depth < 2 {
                        let w = s.weights(me);
                        for k in 0..=most {
                            let mut g = s.probe();
                            go(&mut g, k);
                            g.settle();
                            let v = g.score(me, &w) + g.prospects(me);
                            if v > best.0 + 0.01 { best = (v, k) }
                        }
                    }
                    best.1
                };
                if self.is_human(me) {
                    let o: Vec<Pick> = self.pl[me as usize].hand.iter().map(|&c| Pick::Hand(c)).collect();
                    let v = self.choose_some(me, "Discard any number of cards: draw one and add {R} for each", Some(c.src.card), &o, 0, o.len(), |g| g.worst(me, best(g)));
                    let n = self.discard_these(me, v);
                    self.draw(me, n);
                    if n > 0 { self.add_mana(me, n, 'R', false, true) }
                    return;
                }
                let k = best(self);
                go(self, k);
            }
            Fx::Rally { name } => {
                let mut n = 0;
                loop {
                    let mut last = None;
                    for _ in 0..3 {
                        let Some(card) = self.pop_top(me) else { break };
                        say!(self, "    exiles {}", self.def(card).name);
                        self.pl[me as usize].gone.push(card);
                        let spell = self.def(card).types & LAND == 0;
                        n += spell as i32;
                        last = Some(spell);
                    }
                    if last != Some(true) || self.pl[me as usize].library.is_empty() { break }
                }
                say!(self, "    {} makes {n} {name}", self.name(me));
                for _ in 0..n { self.enter(self.db.index[name], me, me, 0, false, false, None); }
            }
            Fx::AttachToIt => {
                let (src, it) = (c.src.id, c.it.id);
                let go = |g: &mut Game, k: usize| if let (0, Some(i), Some(_)) = (k, g.idx(src), g.idx(it)) { g.bf[i].attached = it };
                let title = self.titled(me, || format!("Attach it to {}?", self.def(c.it.card).name));
                // (a person has the choice only where the card gives one)
                let k = if self.is_human(me) && !self.optional(c, "attach") { 0 } else { self.ask_each(me, &title, Some(c.src.card), 2, |_, k| yes_no(k), go) };
                if k == 0 { say!(self, "    attached to {}", self.def(c.it.card).name) }
                go(self, k);
            }
            Fx::Retarget => {
                // --- axonil
                if let Some(b) = self.bending.take() { return self.bend_to(me, b) }
                let Some((_, mut all)) = self.other_targets(me) else { return };
                let s = *self.stack.last().unwrap();
                all.retain(|&x| x & PLAYER != 0 || self.idx(x).is_some_and(|i| self.targetable(i, s.ctrl)));
                all.sort_by(|&a, &b| { let v = |x: u32| if x & PLAYER != 0 { 99.0 } else { self.idx(x).map_or(0.0, |i| self.perm_value(i)) }; v(b).total_cmp(&v(a)) });
                if !self.is_human(me) { all.truncate(10) }
                if all.is_empty() { return }
                let show = |_: &Game, k: usize| if all[k] & PLAYER != 0 { Pick::Player((all[k] & !PLAYER) as u8) } else { Pick::Perm(all[k]) };
                let k = self.ask_each(me, "Which new target?", Some(s.card), all.len(), show, |g, k| {
                    let s = g.stack.pop().unwrap();
                    g.force = Some(all[k]);
                    g.resolve_spell_inner(s.ctrl, s.card, s.x, false);
                    g.force = None;
                });
                self.stack.last_mut().unwrap().target = Some(all[k]);
                let t = if all[k] & PLAYER != 0 { Target::Player((all[k] & !PLAYER) as u8) } else { Target::Perm(self.idx(all[k]).unwrap()) };
                say!(self, "    {} now targets {}", self.def(s.card).name, match t { Target::Player(q) => self.name(q), Target::Perm(i) => format!("{} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl)) });
            }
            Fx::Animate { pt, sub, kw } => if let Some(i) = self.idx(c.src.id) {
                self.bf[i].crewed = true;
                self.bf[i].tbase = Some(*pt);
                self.bf[i].tsub |= self.db.sub_bit(sub);
                self.bf[i].tkw |= kw.0;
            },
            _ => unreachable!(),
        }
    }
}
