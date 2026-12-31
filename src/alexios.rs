//! A commander that goes round the table: who controls it when, limits on attacks and blocks (it must attack, but never its owner; one
//! attacker at a time), creatures that stay tapped, multiplied combat damage, moving Equipment, adventures, chains of spells from hand.
//! A child module of game.rs.
use super::*;
use crate::say;

const SPARE: u32 = 1 << 30;
pub(super) const fn spare(id: u32) -> u32 { id | SPARE }

impl Game {
    // ---- control
    /// p gains control of permanent i, until end of turn or for as long as nothing newer says otherwise.
    pub(crate) fn claim(&mut self, i: usize, p: u8, eot: bool) {
        let m = &mut self.bf[i];
        if m.claims.is_empty() && m.ctrl != m.owner { m.claims.push((m.ctrl, false)) }
        m.claims.retain(|c| *c != (p, eot));
        m.claims.push((p, eot));
        if m.ctrl == p { return }
        let was = m.ctrl;
        (m.ctrl, m.sick, m.attacking, m.blocking, m.stolen) = (p, true, None, false, m.owner != p);
        let id = m.id;
        // --- named6
        if self.any.named { self.control_lost(i, was) }
        for f in &mut self.fights { f.1.retain(|&x| x != id) }
    }
    /// Control effects end (their player has left the game, or the turn is over): the newest of the others counts again.
    pub(super) fn claims_end(&mut self, over: impl Fn(&(u8, bool)) -> bool) {
        for i in 0..self.bf.len() {
            let m = &mut self.bf[i];
            let bare = m.stolen && m.claims.is_empty() && over(&(m.ctrl, false));
            if !bare && !m.claims.iter().any(&over) { continue }
            m.claims.retain(|c| !over(c));
            let q = m.claims.last().map_or(m.owner, |c| c.0);
            if q == m.ctrl { continue }
            let was = m.ctrl;
            (m.ctrl, m.stolen, m.sick, m.attacking, m.blocking) = (q, q != m.owner, true, None, false);
            if self.any.named { self.control_lost(i, was) }
            say!(self, "    {} controls {} again", self.name(q), self.def(self.bf[i].card).name);
        }
    }
    /// One control effect of q's on this permanent ends.
    pub(super) fn claim_ends(&mut self, id: u32, q: u8) {
        let Some(i) = self.idx(id) else { return };
        let m = &mut self.bf[i];
        m.claims.retain(|c| *c != (q, false));
        let p = m.claims.last().map_or(m.owner, |c| c.0);
        if p == m.ctrl { return }
        let was = m.ctrl;
        (m.ctrl, m.stolen, m.sick, m.attacking, m.blocking) = (p, p != m.owner, true, None, false);
        if self.any.named { self.control_lost(i, was) }
        say!(self, "    {} controls {} again", self.name(p), self.def(self.bf[i].card).name);
    }
    /// Whom permanent i works for in the long run: its owner if it goes round the table, not who has it for a turn.
    pub fn side(&self, i: usize) -> u8 {
        let m = &self.bf[i];
        if m.claims.is_empty() { return m.ctrl }
        if self.def(m.card).roams && !m.blank { return m.owner }
        m.claims.iter().rev().find(|c| !c.1).map_or(m.owner, |c| c.0)
    }

    // ---- attacks and blocks
    /// (Its owner's planeswalkers it can attack.)
    pub fn may_attack(&self, m: &Perm, q: u8) -> bool {
        if self.suited_against(m, q) { return false }
        // --- blocks
        if self.any.limits && self.bf.iter().any(|a| a.attached == m.id && a.ctrl == q && !a.blank && self.def(a.card).r.vow) { return false }
        if (m.vowed | m.shy) >> q & 1 == 1 { return false }
        // --- names4
        if self.at_peace(m.ctrl, q) { return false }
        // --- names2
        if self.any.named && self.named.fought.contains(&(m.id, q)) { return false }
        // --- named3
        if self.any.named && m.kw & CANT_ATTACK != 0 && m.kw & DEFENDER != 0 && !self.grudges(m, Some(q)) { return false }
        m.kw & NOT_ITS_OWNER == 0 || q != m.owner || self.bf.iter().any(|w| self.guard_of(w) == q && w.types & PLANESWALKER != 0)
    }
    /// Silent Arbiter.
    pub fn one_fighter(&self) -> bool {
        self.any.limits && self.bf.iter().any(|m| !m.blank && self.def(m.card).r.one_fighter)
    }
    fn urgent(m: &Perm) -> bool { m.kw & MUST_ATTACK != 0 || m.goaded | m.urged != 0 }
    /// What of this attack the rules allow.
    pub(super) fn within_limits(&self, att: &[(u32, u8)]) -> Vec<(u32, u8)> {
        let at = |id: u32| self.idx(id).map(|i| &self.bf[i]);
        let mut a: Vec<(u32, u8)> = att.iter().copied().filter(|&(id, q)| at(id).is_some_and(|m| self.may_attack(m, q))).collect();
        if a.len() < 2 { return a }
        let pick = |x: &(u32, u8)| { let m = at(x.0).unwrap(); (Game::urgent(m), m.p) };
        if self.one_fighter() { return a.iter().max_by_key(|x| pick(x)).copied().into_iter().collect() }
        if let Some(&x) = a.iter().find(|x| at(x.0).unwrap().kw & ALONE != 0) {
            if Game::urgent(at(x.0).unwrap()) { return vec![x] }
            a.retain(|x| at(x.0).unwrap().kw & ALONE == 0);
        }
        self.crowd_out(a)
    }
    /// The attack closest to this one that follows the rules: whatever has to attack does (if it can without paying), a goaded creature
    /// somebody else than who goaded it, and where not everything can attack, what fulfils the most of these requirements.
    pub(crate) fn settled(&self, mut a: Vec<(u32, u8)>) -> Vec<(u32, u8)> {
        let opps = self.opps(self.active);
        a.retain(|&(id, q)| self.idx(id).is_some_and(|i| self.can_attack(&self.bf[i]) && self.heads_for(&self.bf[i], q)));
        let first = a.first().map(|x| x.1);
        let mut need: Vec<(u32, u32)> = vec![];
        let mut more = vec![];
        for m in self.bf.iter().filter(|m| Game::urgent(m) && self.can_attack(m)) {
            let by = m.goaded | m.urged;
            let all: Vec<u8> = opps.iter().copied().filter(|&q| self.heads_for(m, q) && self.attack_tax(q) == 0).collect();
            if all.is_empty() { continue }
            // (goaded: its owner's planeswalker is no other player)
            let other = |q: u8| by >> q & 1 == 0 && (by == 0 || m.kw & NOT_ITS_OWNER == 0 || q != m.owner);
            let good: Vec<u8> = all.iter().copied().filter(|&q| other(q)).collect();
            let n = (m.kw & MUST_ATTACK != 0) as u32 + by.count_ones() * if good.is_empty() { 1 } else { 2 };
            need.push((m.id, n));
            let of = if good.is_empty() { &all } else { &good };
            let q = first.filter(|q| of.contains(q)).unwrap_or_else(|| *of.iter().min_by_key(|&&q| (self.pl[q as usize].life, q)).unwrap());
            match a.iter_mut().find(|x| x.0 == m.id) {
                Some(x) => if !other(x.1) && !good.is_empty() { x.1 = q },
                None => more.push((m.id, q)),
            }
        }
        let score = |id: u32| need.iter().find(|n| n.0 == id).map_or(0, |n| n.1);
        if self.one_fighter() {
            // (max_by_key takes the last of equals: what was asked for goes last)
            return more.iter().chain(a.iter().rev()).max_by_key(|x| score(x.0)).copied().into_iter().collect();
        }
        let alone = |id: u32| self.idx(id).is_some_and(|i| self.bf[i].kw & ALONE != 0);
        let best = more.iter().chain(&a).copied().filter(|x| alone(x.0)).max_by_key(|x| score(x.0));
        if let Some(x) = best {
            let asked = a.len() == 1 && a[0].0 == x.0;
            let rest: Vec<(u32, u8)> = a.iter().chain(&more).copied().filter(|y| !alone(y.0)).collect();
            let sum: u32 = rest.iter().map(|y| score(y.0)).sum();
            return if score(x.0) > sum || score(x.0) == sum && asked { vec![x] } else { rest };
        }
        a.extend(more);
        self.crowd_out(a)
    }
    /// Mana that each creature attacking q costs.
    pub(crate) fn attack_tax(&self, q: u8) -> i32 {
        // --- names2
        let ruled: i32 = if self.any.lasting { self.rulings().iter().filter(|x| x.0 == q).map(|x| self.def(x.1).r.attack_tax).sum() } else { 0 };
        let plain: i32 = self.rare(ATTACK_TAX).filter(|m| m.ctrl == q).map(|m| (m, &self.def(m.card).r)).filter(|(m, r)| !(r.attack_tax_untapped && m.tapped)).map(|(m, r)| r.attack_tax + r.attack_tax_by.as_ref().map_or(0, |n| self.num(n, &self.ctx(q, self.view(self.idx(m.id).unwrap()))))).sum();
        ruled + plain
    }
    /// The ways to attack when only one creature may, each creature with each player.
    pub(crate) fn single_attacks(&self) -> Vec<Vec<(u32, u8)>> {
        let mut mine: Vec<&Perm> = self.bf.iter().filter(|m| self.can_attack(m)).collect();
        mine.sort_by_key(|m| (!Game::urgent(m), -m.p, m.id));
        mine.truncate(8);
        let mut out = vec![vec![]];
        for m in mine { for q in self.opps(self.active) { out.push(vec![(m.id, q)]) } }
        out
    }
    /// A creature that can't attack its owner goes for one of the owner's planeswalkers.
    pub(super) fn walkers_only(&mut self) {
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            if m.kw & NOT_ITS_OWNER == 0 || m.at != 0 || m.attacking != Some(m.owner) { continue }
            let (p, q) = (m.p, m.owner);
            let best = (0..self.bf.len()).filter(|&k| self.guard_of(&self.bf[k]) == q && self.bf[k].types & PLANESWALKER != 0).max_by_key(|&k| (self.bf[k].charge <= p, self.bf[k].charge));
            if let Some(k) = best {
                say!(self, "  {} attacked by {}", self.def(self.bf[k].card).name, self.def(self.bf[i].card).name);
                self.bf[i].at = self.bf[k].id;
            }
        }
    }
    /// Goaded by an Aura, while it is attached.
    pub(super) fn urge(&mut self) {
        for m in &mut self.bf { m.urged = 0 }
        for i in 0..self.bf.len() {
            if self.bf[i].attached == 0 || self.bf[i].blank || !self.def(self.bf[i].card).r.goads { continue }
            let q = self.bf[i].ctrl;
            if let Some(j) = self.idx(self.bf[i].attached) { self.bf[j].urged |= 1 << q }
        }
    }
    /// How many times its damage this creature deals in combat, to a player or (None) a permanent.
    pub fn combat_times(&self, id: u32, to: Option<u8>) -> i32 {
        if !self.any.combat_times { return 1 }
        let twice = self.bf.iter().filter(|a| a.attached == id && !a.blank && self.def(a.card).r.twice_combat).count().min(8) as u32;
        let three = to.and_then(|q| Some(self.bf[self.idx(id)?].triple.iter().filter(|&&j| j != q).count().min(8))).unwrap_or(0) as u32;
        2i32.pow(twice) * 3i32.pow(three)
    }
    /// Aether Membrane: what it blocks goes back to hand.
    pub(crate) fn sends_home(&self, m: &Perm) -> bool {
        self.any.limits && !m.blank && self.def(m.card).r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::BounceAfterCombat)))
    }
    /// For the pilot: what q could attack p with in its next turn.
    pub(crate) fn threats(&self, q: u8, p: u8) -> Vec<(i32, u64)> {
        let strength = self.strength(q);
        let hit = |m: &Perm| (self.fells(p, m, m.p * strength * self.combat_times(m.id, Some(p)) * if m.kw & DOUBLE != 0 { 2 } else { 1 }), m.kw);
        let round = |m: &&Perm| self.def(m.card).roams && !m.blank && m.p > 0 && m.kw & CANT_ATTACK == 0;
        let fair = |m: &Perm| self.opps(q).iter().any(|&o| self.may_attack(m, o));
        let lent: Vec<&Perm> = self.bf.iter().filter(round).filter(|m| fair(m)).collect();
        let one = self.one_fighter();
        let hurts = |m: &&Perm| self.may_attack(m, p);
        if let Some(m) = lent.iter().find(|m| one || m.kw & ALONE != 0) { return Some(*m).filter(hurts).map(|m| hit(m)).into_iter().collect() }
        let mut v: Vec<(i32, u64)> = (0..self.bf.len()).filter(|&i| {
            let m = &self.bf[i];
            self.side(i) == q && m.types & CREATURE != 0 && m.kw & CANT_ATTACK == 0 && m.p > 0 && m.until.is_none() && !(self.def(m.card).roams && !m.blank)
                && !((m.goaded | m.urged) >> p & 1 == 1 && self.opps(q).len() > 1) && !(self.any.stay && m.tapped && self.stays_down(i))
        }).map(|i| hit(&self.bf[i])).collect();
        if one { v.sort_by_key(|a| -a.0); v.truncate(1) }
        v.extend(lent.into_iter().filter(hurts).map(hit));
        let n = self.crowd_limit(p);
        if v.len() > n { v.sort_by_key(|a| -a.0); v.truncate(n) }
        v
    }

    /// The pilot: Equipment with triggers on the creature that attacks in everybody's turn (measured: 4 against 0 is worth
    /// about 3.5 points of win rate).
    pub(crate) fn worn_value(&self, p: u8) -> f32 {
        let mut v = 0.0;
        for m in self.bf.iter().filter(|m| m.ctrl == p && m.attached != 0 && !m.blank) {
            let Some(j) = self.idx(m.attached) else { continue };
            if !self.def(self.bf[j].card).roams || self.bf[j].blank { continue }
            if self.def(m.card).r.trig.iter().any(|t| matches!(t.on, Ev::Hit | Ev::Attack | Ev::DealtCombat)) { v += 4.0 }
        }
        v
    }

    // ---- creatures that stay tapped
    fn too_heavy(&self, m: &Perm) -> bool {
        self.bf.iter().filter(|o| !o.blank).filter_map(|o| self.def(o.card).r.heavy_stay).any(|k| m.p >= k)
    }
    /// Tapped creatures of p that Meekstone and Smoke keep from untapping in p's untap step.
    pub(crate) fn held_down(&self, p: u8) -> Vec<u32> { self.held_but(p, None) }
    /// The same in the untap step itself: a person says which creature untaps under Smoke.
    pub(crate) fn kept_tapped(&mut self, p: u8) -> Vec<u32> {
        if !self.is_human(p) { return self.held_down(p) }
        let held = self.held_down(p);
        let open = |g: &Game, i: usize| { let m = &g.bf[i]; m.ctrl == p && m.tapped && m.types & CREATURE != 0 && m.stun == 0 && !m.exerted && !g.too_heavy(m) };
        let of = |g: &Game| (0..g.bf.len()).filter(|&i| open(g, i)).collect::<Vec<usize>>();
        if of(self).iter().all(|&i| !held.contains(&self.bf[i].id)) { return held }
        let i = self.choose_perm(p, "Untap which creature?", None, false, of, |g| of(g).into_iter().find(|&i| !held.contains(&g.bf[i].id)));
        self.held_but(p, i)
    }
    fn held_but(&self, p: u8, one: Option<usize>) -> Vec<u32> {
        let tapped: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.bf[i].tapped && self.bf[i].types & CREATURE != 0).collect();
        let (mut held, free): (Vec<usize>, Vec<usize>) = tapped.into_iter().partition(|&i| self.too_heavy(&self.bf[i]));
        if self.bf.iter().any(|o| !o.blank && self.def(o.card).r.one_untap) {
            let best = one.or_else(|| free.iter().copied().filter(|&i| self.bf[i].stun == 0 && !self.bf[i].exerted).max_by(|&a, &b| self.stake(a).total_cmp(&self.stake(b))));
            held.extend(free.into_iter().filter(|&i| Some(i) != best));
        }
        held.into_iter().map(|i| self.bf[i].id).collect()
    }
    /// The pilot: a tapped creature that won't untap by itself.
    pub(crate) fn stays_down(&self, i: usize) -> bool {
        let m = &self.bf[i];
        if self.def(m.card).roams && !m.blank { return false }
        self.too_heavy(m) || self.bf.iter().any(|o| !o.blank && self.def(o.card).r.one_untap)
            && self.bf.iter().any(|o| o.ctrl == m.ctrl && o.tapped && o.types & CREATURE != 0 && (o.p, o.id) > (m.p, m.id))
    }

    pub(crate) fn triggers_waiting(&self) -> usize { self.queue.len() }

    // ---- mana
    /// Not to be used for mana: this permanent, or with SPARE only if making mana sacrifices it (it is needed for another part of the cost).
    pub(super) fn skipped(&self, m: &Perm, skip: u32) -> bool {
        m.id == skip & !SPARE && (skip & SPARE == 0 || self.def(m.card).r.mana.iter().any(|a| a.sac || a.no_tap))
    }
    /// What casting this with this X will sacrifice.
    pub(super) fn spared(&self, p: u8, card: CardId, x: i32) -> u32 {
        let r = &self.def(card).r;
        if r.sac_cost.is_some() { return x as u32 | SPARE }
        match &r.other { Some(k) if x == 1 => k.sac.as_ref().and_then(|f| self.victims(p, f).first().copied()).map_or(0, |id| id | SPARE), _ => 0 }
    }
    /// Arena of Glory: {R}{R} for {R} and an exert, for haste. Worth it for a big creature that can still attack.
    pub(super) fn exert_for(&self, p: u8, i: usize, a: &ManaAb, spell: Option<&View>) -> bool {
        let Some(v) = spell.filter(|v| v.id == 0 && self.active == p && self.phase == Phase::Main1 && v.p >= 3 && v.mv >= 2 && v.kw & HASTE == 0) else { return false };
        a.haste.as_ref().is_some_and(|f| self.fits(f, v, p, 0))
            && (self.pl[p as usize].pool[3] > 0 || self.bf.iter().enumerate().any(|(j, m)| j != i && m.ctrl == p && !m.tapped && m.types & LAND != 0 && self.def(m.card).r.mana.iter().any(|a| a.c == "R")))
    }
    pub(super) fn exert_lands(&mut self, used: &[usize]) {
        let hasty = |g: &Game, i: usize, exert: bool| g.def(g.bf[i].card).r.mana.iter().any(|a| a.haste.is_some() && a.exert == exert);
        if used.iter().any(|&i| hasty(self, i, false)) { return }
        if let Some(&i) = used.iter().find(|&&i| hasty(self, i, true)) {
            say!(self, "    exerts {}", self.def(self.bf[i].card).name);
            self.bf[i].exerted = true;
        }
    }

    // ---- adventures
    pub(super) fn can_cast_half(&self, p: u8, f: From, card: CardId) -> bool {
        let Some(h) = self.def(card).half else { return false };
        // --- blocks (a commander with two faces can be cast as either)
        if !(matches!(f, From::Hand(_)) || matches!(f, From::Cmd | From::Partner) && self.def(h).types & PERMANENT != 0) { return false }
        // --- vren
        if self.any.vren && self.no_spell(p, h) { return false }
        // --- staples
        if self.any.staples && self.banned(p, h, if matches!(f, From::Hand(_)) { None } else { Some(Place::Command) }, 0) { return false }
        self.def(h).r.needs.as_ref().map_or(true, |k| self.cond(k, &self.ctx(p, self.card_view(h, p)))) && self.can_pay(p, &self.spell_cost(p, h, f, 0), Some(&self.card_view(h, p)), 0)
    }
    /// The card goes on an adventure: afterwards it waits in exile to be cast.
    pub(super) fn cast_half(&mut self, p: u8, f: From) {
        let card = self.from_card(p, f).unwrap();
        let h = self.def(card).half.unwrap();
        // --- sets (an adventure with {X}: the pilot's is as large as it can be, a person is asked)
        let x = if self.def(h).cost.x == 0 { 0 } else {
            let v = self.card_view(h, p);
            let all: Vec<i32> = (0..=self.mana_available(p)).take_while(|&x| self.can_pay(p, &self.spell_cost(p, h, f, x), Some(&v), 0)).collect();
            all[self.choose_number(p, "X for the adventure?", Some(card), &all, |_| all.len() - 1)]
        };
        let cost = self.spell_cost(p, h, f, x);
        let mut v = self.spell_view(h, p, x, true);
        // --- named6 (an Adventure spell, as long as a card asks for one)
        let r = &self.def(card).r;
        if self.any.named && !r.half_mode && r.morph.is_none() && !r.equip.as_ref().is_some_and(|q| q.bestow) { v.subs |= self.db.sub_bit("Adventure") }
        self.fizzled = false;
        let before = self.casts;
        // --- axonil
        self.unpaid = true;
        self.pay(p, &cost, Some(&v), 0);
        if self.dead_of_barbs(p) { return }
        let unpaid = self.unpaid;
        self.take(p, f);
        self.use_discounts(p, &v);
        say!(self, "  cast {} for {}", self.def(h).name, cost.mv());
        self.say_burnt(p);
        let aim = if self.any.ivy { self.aim.take().filter(|_| std::mem::take(&mut self.aimed)) } else { None };
        self.stack.push(OnStack { card: h, ctrl: p, x, mv: v.mv, target: aim, warned: false });
        let countered = self.countered(p, h, x);
        self.on_cast(v, p, x, unpaid);
        // --- xyris and ivy
        let echo = if self.any.ivy { self.on_aim(p) } else { None };
        self.own_window(p, true, !countered, false);
        self.settle();
        if let Some(e) = echo { self.echo(p, h, x, e) }
        if countered {
            let exile = self.countered_by.take().is_some_and(|b| b.1);
            // --- blocks
            if matches!(f, From::Cmd | From::Partner) { self.go_home(p, card) } else if self.caught(card, p) {} else if exile { self.pl[p as usize].gone.push(card) } else { self.to_gy(p, card) }
            self.stack.pop();
            self.fizzled = true;
            return;
        }
        if self.over || !self.pl[p as usize].alive { self.stack.pop(); return }
        self.on_cast_copies(p, h, x, before, 0);
        self.own_window(p, false, true, false);
        self.copy_window();
        self.stack.pop();
        if self.over || !self.pl[p as usize].alive { return }
        let after = |g: &mut Game| if let Some(t) = aim { g.resolve_at(p, h, x, false, p, After::Nowhere, t) } else { g.resolve_to(p, h, x, false, p, After::Nowhere) };
        // --- blocks
        if self.def(h).types & PERMANENT != 0 {
            self.back_of = Some(card);
            self.from_hand = matches!(f, From::Hand(_));
            let new = self.next_id;
            after(self);
            self.back_of = None;
            // --- names4 (a card with {X} that is cast face down: the permanent is like any other of the kind)
            if let Some((name, _)) = self.def(card).r.morph.as_ref().filter(|_| self.def(card).cost.x > 0) {
                if let Some(i) = self.bf.iter().position(|m| m.id >= new && m.card == h && m.orig == Some(card)) { self.bf[i].card = self.db.index[name]; self.refresh() }
            }
            // --- names4 (a bestowed card with {X}: from here on it is the card itself, attached or not)
            if self.def(card).r.equip.as_ref().is_some_and(|q| q.bestow) {
                if let Some(i) = self.bf.iter().position(|m| m.id >= new && m.card == h && m.orig == Some(card)) {
                    (self.bf[i].card, self.bf[i].orig, self.bf[i].turned) = (card, None, false);
                    let id = self.bf[i].id;
                    self.bestow(id);
                    self.refresh();
                }
            }
            return self.settle();
        }
        after(self);
        // --- xyris
        if self.def(card).r.half_mode { self.to_gy(p, card); return self.settle() }
        self.pl[p as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: p, any: false, by: 0 });
        self.settle();
    }

    // ---- a chain of spells from hand
    fn in_play(&self, p: u8, c: CardId) -> Option<u32> {
        self.bf.iter().find(|m| m.ctrl == p && !m.blank && m.card == c).map(|m| m.id)
    }
    /// The next card of the chain that is still to be cast, and how. None: it isn't there or can't be paid.
    fn link(&self, p: u8, c: CardId) -> Option<Action> {
        let h = self.pl[p as usize].hand.iter().position(|&x| x == c)?;
        Some(Action::Cast(From::Hand(h), self.def(c).plain_x())).filter(|&a| self.legal(p, a))
    }
    pub(super) fn can_chain(&self, p: u8, names: &[String]) -> bool {
        let ids: Vec<CardId> = names.iter().filter_map(|n| self.db.index.get(n).copied()).collect();
        if ids.len() < names.len() { return false }
        let todo: Vec<CardId> = ids.into_iter().filter(|&c| self.in_play(p, c).is_none()).collect();
        if todo.iter().any(|c| !self.pl[p as usize].hand.contains(c)) { return false }
        let Some((&last, before)) = todo.split_last() else { return false };
        if before.is_empty() { return self.link(p, last).is_some() }
        let mut g = self.probe();
        for &c in before {
            let Some(a) = g.link(p, c) else { return false };
            g.act(p, a);
        }
        g.link(p, last).is_some()
    }
    /// The last spell of a chain is about to resolve: an opponent whom it would hurt may take away what it needs.
    pub(super) fn break_chain(&mut self, p: u8, card: CardId, x: i32) {
        for &k in &self.deck(p).combos {
            let Some(Fx::CastChain { names }) = self.db.combos[k].fx.first() else { continue };
            let ids: Vec<CardId> = names.iter().map(|n| self.db.index[n]).collect();
            if ids.last() != Some(&card) { continue }
            let there: Vec<u32> = ids.iter().filter_map(|&c| self.in_play(p, c)).collect();
            if there.len() + 1 < ids.len() { continue }
            if self.breaks(p, &there, &|g, q| g.wants_counter(q, p, card, x)) { say!(self, "    the combo is broken") }
        }
    }
    /// The spell waiting to resolve has its one target among me's permanents (a creature with power n or more).
    pub(super) fn aimed_at_mine(&self, me: u8, n: i32) -> bool {
        if self.stack.last().map_or(true, |s| s.ctrl == me) { return false }
        let Some((t, _)) = self.other_targets(me).filter(|t| t.0 & PLAYER == 0) else { return false };
        self.idx(t).is_some_and(|i| self.bf[i].ctrl == me && (n < 0 || self.bf[i].types & CREATURE != 0 && self.bf[i].p >= n))
    }

    // ---- effects
    /// Creatures that fight for p, whoever controls them, the most dangerous attackers first.
    fn fighters(&self, p: u8) -> Vec<u32> {
        let mut v: Vec<(bool, bool, i32, u32)> = (0..self.bf.len()).filter(|&i| self.side(i) == p && self.bf[i].types & CREATURE != 0 && self.targetable(i, p)).map(|i| {
            let m = &self.bf[i];
            let fights = m.attacking.is_some() || self.can_attack(m) && !self.bf.iter().any(|m| m.attacking.is_some());
            (!fights, m.blocked && m.kw & TRAMPLE == 0, -m.p, m.id)
        }).collect();
        v.sort();
        v.into_iter().map(|x| x.3).collect()
    }
    pub(super) fn apply_loans(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::PassAround => if let (Some(i), true) = (self.idx(c.src.id), self.pl[c.that as usize].alive) {
                if self.bf[i].ctrl != c.that { self.take_control(i, c.that) } else { self.claim(i, c.that, false) }
                self.bf[i].wake();
                self.bf[i].tkw |= HASTE;
                self.add_counters(i, 1);
            },
            Fx::Borrow { f } => {
                let mut all: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| (self.is_human(me) || self.bf[i].ctrl != me && self.side(i) != me) && self.targetable(i, me) && self.fits_at(f, i, me, c.src.id))
                    .map(|i| (-self.creature_value(i) - self.bf[i].p as f32, self.bf[i].id)).collect();
                all.sort_by(|a, b| a.0.total_cmp(&b.0));
                if !self.is_human(me) { all.truncate(5) }
                let go = |g: &mut Game, i: usize| {
                    g.claim(i, me, true);
                    g.bf[i].wake();
                    g.bf[i].tkw |= HASTE;
                };
                let k = self.ask_by(me, "Take control of which # until end of turn?", Some(c.src.card), all.len(), |_, k| Pick::Perm(all[k].1), |g| g.best_for_attack(me, all.len().min(5), |g, k| if let Some(i) = g.idx(all[k].1) { go(g, i) }));
                let Some(i) = all.get(k).and_then(|x| self.idx(x.1)) else { self.pl[me as usize].no_target = true; return };
                say!(self, "    {} takes {} ({}) for the turn", self.name(me), self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                if let Some(i) = self.aim_theft(i, me, true) { go(self, i) }
            }
            Fx::AttachNew { may } => {
                let e = c.it.id;
                let mut all: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.bf[i].types & CREATURE != 0 && self.bf[i].id != e && self.targetable(i, me))
                    .map(|i| (-self.creature_value(i), self.bf[i].id)).collect();
                all.sort_by(|a, b| a.0.total_cmp(&b.0));
                if !self.is_human(me) { all.truncate(4) }
                if all.is_empty() { return }
                let go = |g: &mut Game, k: usize| if let (Some(x), Some(i)) = (all.get(k), g.idx(e)) { g.bf[i].attached = x.1 };
                let k = self.ask_each(me, "Attach it to which creature?", Some(c.it.card), all.len() + *may as usize, |_, k| or_none(all.get(k).map(|x| Pick::Perm(x.1))), go);
                if let Some(x) = all.get(k) { say!(self, "    attached to {}", self.def(self.bf[self.idx(x.1).unwrap()].card).name) }
                go(self, k);
            }
            Fx::CommanderToHand => {
                let of: Vec<CardId> = self.at_home(me).map(|x| x.1).collect();
                let go = |g: &mut Game, k: usize| if g.call_out(me, of[k]) { g.astray = true; g.pl[me as usize].hand.push(of[k]) };
                if of.is_empty() { return }
                let card = of[self.ask_each(me, "Put which commander into your hand?", Some(c.src.card), of.len(), |_, k| Pick::Card(of[k]), go)];
                self.call_out(me, card);
                say!(self, "    {} to hand", self.def(card).name);
                self.astray = true;
                self.pl[me as usize].hand.push(card);
            },
            Fx::DiscardRandom { n } => for _ in 0..self.num(n, c) {
                let h = self.pl[me as usize].hand.len();
                if h == 0 { return }
                let k = self.rng.below(h);
                let card = self.pl[me as usize].hand.remove(k);
                say!(self, "    {} discards {} at random", self.name(me), self.def(card).name);
                self.to_gy(me, card);
                self.discarded(me, card);
            },
            Fx::BounceAfterCombat => if let Some(i) = self.idx(c.it.id) { self.bf[i].bounced = true },
            Fx::TripleHits => if let Some(i) = self.idx(c.it.id) { self.bf[i].triple.push(me) },
            Fx::MoveEquipment => {
                let mut es: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| {
                    let m = &self.bf[i];
                    self.targetable(i, me) && m.types & CREATURE == 0 && !m.blank && self.def(m.card).r.equip.as_ref().is_some_and(|q| q.aura.is_none())
                }).map(|i| { let d = self.def(self.bf[i].card); (-d.mv as f32 - d.r.equip.as_ref().map_or(0, |q| q.cost.mv()) as f32 - (self.bf[i].ctrl == me) as u8 as f32, self.bf[i].id) }).collect();
                es.sort_by(|a, b| a.0.total_cmp(&b.0));
                let gear: Vec<u32> = es.iter().map(|e| e.1).collect();
                es.truncate(5);
                let who = self.fighters(me);
                let all: Vec<(u32, u32)> = who.iter().take(2).flat_map(|&t| es.iter().map(move |e| (e.1, t))).filter(|&(e, t)| self.idx(e).is_some_and(|i| self.bf[i].attached != t)).collect();
                let go = |g: &mut Game, k: usize| if let Some(i) = g.idx(all[k].0) { g.bf[i].attached = all[k].1 };
                let pair = if self.is_human(me) {
                    let on = |g: &Game, e: u32| (0..g.bf.len()).filter(|&i| g.bf[i].types & CREATURE != 0 && g.targetable(i, me) && g.idx(e).is_some_and(|k| g.bf[k].attached != g.bf[i].id)).map(|i| g.bf[i].id).collect();
                    self.ask_pair(me, ["Move which Equipment?", "Attach it to which creature?"], Some(c.src.card), &all, gear, on, |g, x| { if let Some(i) = g.idx(x.0) { g.bf[i].attached = x.1 } g.refresh(); if g.bf.iter().any(|m| m.attacking.is_some()) { g.fight_on(None) } else if g.attack_ahead() && g.active == me { g.attack_now() } })
                } else { all.get(self.best_for_attack(me, all.len(), go)).copied() };
                let Some((e, t)) = pair else { self.pl[me as usize].no_target = true; return };
                say!(self, "    {} on {}", self.def(self.bf[self.idx(e).unwrap()].card).name, self.def(self.bf[self.idx(t).unwrap()].card).name);
                let i = self.idx(e).unwrap();
                self.bf[i].attached = t;
            }
            Fx::StripKeywords { kw } => for m in self.bf.iter_mut().filter(|m| m.ctrl != me) { m.lost |= m.kw & kw.0 },
            Fx::ChooseFight { of } => {
                let x = &*c;
                let Some(k) = self.choose_mode(me, c.src.card, of, 0, |g| Some(g.best_for_attack(me, of.len(), |g, k| g.run(&of[k], &mut Game::again(x))))) else { return };
                self.run(&of[k], c);
            }
            Fx::AimFighter { fx } => {
                let title = self.titled(me, || self.target_words(fx, c));
                let all = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].types & CREATURE != 0 && g.targetable(i, me)).collect();
                let Some(i) = self.choose_perm(me, &title, Some(c.src.card), false, all, |g| g.fighters(me).first().and_then(|&id| g.idx(id))) else { self.pl[me as usize].no_target = true; return };
                say!(self, "    on {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                c.it = self.view(i);
                self.run(fx, c);
            }
            Fx::Shrink { f } => {
                // what it kills, else what fights us, or whatever gets weaker most
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].types & CREATURE != 0 && g.targetable(i, me) && g.fits_at(f, i, me, c.src.id)).collect::<Vec<_>>();
                let best = self.choose_perm(me, "Which creature gets -1/-1?", Some(c.src.card), false, of, |g| {
                    let w = g.weights(me);
                    of(g).into_iter().filter(|&i| g.side(i) != me)
                        .map(|i| (if g.bf[i].t - g.bf[i].dmg <= 1 { 10.0 + (w[g.side(i) as usize] + 0.15) * g.perm_value(i) } else { g.bf[i].attacking.is_some() as u8 as f32 - 0.1 * g.bf[i].t as f32 }, i))
                        .max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
                });
                let Some(i) = best else { self.pl[me as usize].no_target = true; return };
                say!(self, "    -1/-1 for {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                if let Some(i) = self.targeted(i, me) { self.bf[i].tp -= 1; self.bf[i].tt -= 1 }
            }
            Fx::CastChain { names } => for n in names {
                let id = self.db.index[n];
                if self.over || self.in_play(me, id).is_some() { continue }
                let Some(a) = self.link(me, id) else { return };
                self.act(me, a);
                // (a permanent that was countered: the rest is a decision of its own)
                if self.fizzled || self.def(id).types & (INSTANT | SORCERY) == 0 && self.in_play(me, id).is_none() { return }
            },
            _ => unreachable!(),
        }
    }
}
