//! Two commanders (partner), and what Alena, Gilanra and their big spells do. A child module of game.rs.
use super::*;
use crate::say;

impl Game {
    // ---- the command zone
    /// p's commanders in the command zone, each with how it is cast from there.
    pub fn at_home(&self, p: u8) -> impl Iterator<Item = (From, CardId)> {
        let (q, d) = (&self.pl[p as usize], self.deck(p));
        q.cmd_zone.then_some((From::Cmd, d.commander)).into_iter().chain(d.partner.filter(|_| q.partner_zone).map(|c| (From::Partner, c)))
    }
    /// p's commander goes to the command zone.
    pub(super) fn go_home(&mut self, p: u8, card: CardId) {
        let second = self.deck(p).partner == Some(card);
        let q = &mut self.pl[p as usize];
        if second { q.partner_zone = true } else { q.cmd_zone = true }
    }
    /// A commander that would be put into its owner's hand or library: does it go to the command zone instead (903.9b)? Into hand it goes for
    /// the pilot: no tax now and none more for later, and whatever takes it out of the hand (a wheel, the hand size) brings it home after all.
    pub(super) fn homeward(&mut self, p: u8, card: CardId, hand: bool) -> bool {
        let title = self.titled(p, || format!("Put {} into the command zone instead of your {}?", self.def(card).name, if hand { "hand" } else { "library" }));
        let home = self.choose_may(p, &title, Some(card), |_| !hand);
        if home {
            say!(self, "    {} goes to the command zone", self.def(card).name);
            self.go_home(p, card);
        } else { self.astray = true }
        home
    }
    /// p's commanders among cards on their way from hand to library: those that go home are taken out.
    pub(super) fn call_home(&mut self, p: u8, cards: &mut Vec<CardId>) {
        if !self.astray { return }
        for k in (0..cards.len()).rev() { if self.deck(p).leads(cards[k]) && self.homeward(p, cards[k], false) { cards.remove(k); } }
    }
    /// Commanders that got into a graveyard or into exile from hand (discarded, countered) go to the command zone (903.9a).
    pub(super) fn strays_home(&mut self) {
        for p in 0..self.pl.len() as u8 {
            let d = self.deck(p);
            for card in std::iter::once(d.commander).chain(d.partner) {
                if self.def(card).r.free_commander { continue }
                let q = &mut self.pl[p as usize];
                // --- sephiroth (its owner left it there; exiled from there it goes home)
                if q.rests { if q.gy.contains(&card) { continue } q.rests = false }
                let from = if q.gy.contains(&card) { &mut q.gy } else if q.gone.contains(&card) { &mut q.gone } else { continue };
                from.retain(|&x| x != card);
                say!(self, "    {} goes to the command zone", self.def(card).name);
                self.go_home(p, card);
            }
        }
    }
    /// The place in p's hand of a commander that was returned there.
    pub(crate) fn held_lead(&self, p: u8) -> Option<usize> {
        if !self.astray { return None }
        self.pl[p as usize].hand.iter().position(|&c| self.deck(p).leads(c))
    }
    /// What it costs p to lose this card from hand if it is a commander (it can be cast from the command zone then, for its tax).
    pub(crate) fn lead_in_hand(&self, p: u8, card: CardId) -> Option<f32> {
        if !self.astray || !self.deck(p).leads(card) || self.def(card).r.free_commander { return None }
        let q = &self.pl[p as usize];
        Some(0.25 * if self.deck(p).partner == Some(card) { q.partner_tax } else { q.tax }.min(8) as f32)
    }
    /// An effect takes p's commander out of the command zone: is it there?
    pub(super) fn call_out(&mut self, p: u8, card: CardId) -> bool {
        let second = self.deck(p).partner == Some(card);
        if !second && self.deck(p).commander != card { return false }
        let q = &mut self.pl[p as usize];
        std::mem::replace(if second { &mut q.partner_zone } else { &mut q.cmd_zone }, false)
    }
    /// The combat damage dealt to q by this commander of o's.
    pub(super) fn led_dmg(&mut self, q: u8, o: u8, card: CardId) -> &mut i32 {
        let second = self.deck(o).partner == Some(card);
        let q = &mut self.pl[q as usize];
        if second { &mut q.partner_dmg[o as usize] } else { &mut q.cmd_dmg[o as usize] }
    }
    pub(crate) fn led_so_far(&self, q: u8, m: &Perm) -> i32 {
        let second = self.deck(m.owner).partner == Some(self.lead_of(m));
        let q = &self.pl[q as usize];
        if second { q.partner_dmg[m.owner as usize] } else { q.cmd_dmg[m.owner as usize] }
    }

    /// Something worth a line in the reports.
    pub(crate) fn mark(&mut self, p: u8, what: &'static str) {
        if self.depth == 0 && !self.playout { self.marks.push((p, what, self.turn)) }
    }
    // ---- rules asked for in game.rs
    /// p casts this card for free as part of what is resolving now: what waits on the stack goes on waiting below it. The card has left
    /// its zone. False: the law doesn't let p cast it (the caller puts it somewhere).
    pub(super) fn cast_inside(&mut self, p: u8, card: CardId, from: Place) -> bool {
        if (self.law != 0 || self.any.vren || self.any.staples) && !self.may_cast(p, card, Some(from)) || self.def(card).types & CREATURE != 0 && self.golem(p) { return false }
        // --- axonil
        self.unpaid = true;
        // (additional costs are paid all the same: x is the way to do it)
        if self.any.birds && (self.ways(p, card).is_empty() || !self.pay_far_tax(p, Some(from))) { return false }
        let Some(x) = self.pick_way(p, card) else { return false };
        say!(self, "    casts {} free", self.def(card).name);
        let x = self.pay_way(p, card, x);
        let unpaid = self.unpaid;
        let below = std::mem::take(&mut self.queue);
        self.whence = Some(from);
        let v = self.spell_view(card, p, 0, false);
        self.whence = None;
        self.use_discounts(p, &v);
        let before = self.casts;
        self.stack.push(OnStack { card, ctrl: p, x, mv: v.mv, target: None, warned: false });
        self.declare();
        let countered = self.countered(p, card, x);
        let by = self.countered_by.take();
        let home = std::mem::take(&mut self.rebuffed);
        // --- named3
        let lapsed = std::mem::take(&mut self.named.third.lapsed);
        // --- names4
        let was = std::mem::take(&mut self.named.four.returned);
        self.on_cast(v, p, 0, unpaid);
        self.settle();
        let back = std::mem::replace(&mut self.named.four.returned, was);
        if !self.over && self.pl[p as usize].alive { self.on_cast_copies(p, card, x, before, 0) }
        let top = self.stack.pop();
        if self.over || !self.pl[p as usize].alive { return true }
        if countered {
            let (q, exile) = by.unwrap_or((p, false));
            if self.caught(card, p) {} else if self.has(q, |r| r.steal_countered) { self.steal_spell(q, card, p) } else if home { self.sent_back(p, card) } else if lapsed { self.lapse(p, card) } else if exile { self.pl[p as usize].gone.push(card) } else { self.to_gy(p, card) }
        } else if back {
            say!(self, "    {} returns to its owner's hand", self.def(card).name);
            self.pl[p as usize].hand.push(card);
        } else {
            self.force = top.and_then(|s| s.target);
            let aura = self.force.is_some() && self.def(card).r.equip.as_ref().is_some_and(|q| q.aura.is_some());
            if aura { self.aura_to = self.force.take() }
            self.from_hand = false;
            self.resolve_to(p, card, x, false, p, After::Graveyard);
            self.force = None;
            if aura { self.aura_to = None }
        }
        self.settle();
        self.fizzled = false;
        if !self.over { self.queue.extend(below) }
        true
    }
    /// Exiles from the top until a nonland card fits; it is cast, or goes to hand (`hand`) or to the bottom with the others.
    fn turn_over(&mut self, p: u8, hand: bool, fits: impl Fn(i32) -> bool) {
        let mut rest = vec![];
        let mut found = None;
        while let Some(card) = self.pop_top(p) {
            let d = self.def(card);
            if d.types & LAND == 0 && fits(d.mv) { found = Some(card); break }
            rest.push(card);
        }
        let Some(card) = found else { return self.to_bottom(p, rest) };
        say!(self, "    {} exiles {}{}", self.name(p), self.def(card).name, if rest.is_empty() { String::new() } else { format!(" after {} others", rest.len()) });
        // (the others are on the bottom before anything else happens: only what is cast could tell the difference)
        let cast = self.takes_free(p, card);
        self.to_bottom(p, rest);
        if cast && self.cast_inside(p, card, Place::Exile) { return }
        if hand {
            say!(self, "    {} to hand", self.def(card).name);
            self.pl[p as usize].hand.push(card);
        } else { self.to_bottom(p, vec![card]) }
    }
    /// Does p cast this for free? One that hurts whoever casts it (Ruric Thar) is judged by what the casting does as well.
    pub(super) fn takes_free(&mut self, p: u8, card: CardId) -> bool {
        // (by itself: what else is waiting to happen, a second cascade, isn't its doing)
        let waiting = std::mem::take(&mut self.queue);
        let yes = self.worth_free(p, card);
        self.queue = waiting;
        yes
    }
    fn worth_free(&mut self, p: u8, card: CardId) -> bool {
        if !self.castable_free(p, card) { return false }
        let hurts = self.depth == 0 && !self.is_human(p) && self.bf.iter().any(|m| !m.blank && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::Cast && t.fx.iter().any(|f| matches!(f, Fx::Damage { to: Sel::ThatPlayer, .. } | Fx::LoseLife { who: Sel::ThatPlayer, .. }))));
        if hurts {
            let w = self.weights(p);
            let mut g = self.probe();
            g.no_crowd();
            g.cast_inside(p, card, Place::Exile);
            g.settle();
            if g.score(p, &w) <= self.score(p, &w) { return false }
        }
        // (what changes nothing by itself is still a spell cast)
        if self.is_human(p) { self.may_free(p, card) } else { self.free_gain(p, card) >= 0.0 }
    }
    pub(crate) fn wakes(&self) -> i32 { self.wake }
    /// Moraug: each land in a main phase adds a combat that untaps the creatures. Before the attack that is worth nothing to those that
    /// are untapped anyway, so lands wait for the second main phase.
    pub(crate) fn lands_wait(&self, p: u8) -> bool {
        self.any.alena && self.active == p && self.phase == Phase::Main1 && self.depth == 0 && self.more.is_empty()
            && self.land_wakes(p) && self.bf.iter().any(|m| m.p > 0 && self.can_attack(m))
    }
    /// Does a land that enters for p add a combat?
    pub(crate) fn land_wakes(&self, p: u8) -> bool {
        self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::WakeCombat))))
    }
    pub(super) fn refresh_alena(&mut self) {
        let n: Vec<i32> = (0..self.pl.len() as u8).map(|p| self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.strike_bonus).count() as i32).collect();
        if n.iter().all(|&n| n == 0) { return }
        for m in &mut self.bf { if m.types & CREATURE != 0 { m.p += n[m.ctrl as usize] * m.strikes } }
    }
    /// What each land tapped for mana adds for p: green, any colour.
    pub(super) fn land_bonus(&self, p: u8) -> (i32, i32) {
        let mut b = (0, 0);
        for m in self.bf.iter().filter(|m| m.ctrl == p && !m.blank) {
            let r = &self.def(m.card).r;
            let Some(c) = r.tap_bonus else { continue };
            if r.tap_bonus_if.as_ref().is_some_and(|k| !self.cond(k, &self.ctx(p, self.view(self.idx(m.id).unwrap())))) { continue }
            if c == 'G' { b.0 += 1 } else { b.1 += 1 }
        }
        b
    }
    pub(super) fn source_extras(&self, p: u8, spell: Option<&View>, out: &mut [Source]) {
        let more = self.land_bonus(p);
        for s in out {
            let m = &self.bf[s.i];
            if m.types & LAND != 0 && s.n > 0 { s.more = more }
            if m.blank || self.def(m.card).trig_mask & 1 << Ev::ManaSpent as u32 == 0 { continue }
            let pays = spell.is_some_and(|v| v.id == 0 && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::ManaSpent && self.fits(&t.f, v, p, m.id)));
            if pays { s.first = true } else { s.keep = true }
        }
    }
    /// Mana of these permanents was spent on this spell.
    pub(super) fn mana_spent(&mut self, p: u8, v: &View, used: &[usize]) {
        for &i in used {
            let card = self.bf[i].card;
            if self.bf[i].blank || self.def(card).trig_mask & 1 << Ev::ManaSpent as u32 == 0 { continue }
            for (k, t) in self.def(card).r.trig.iter().enumerate() {
                if t.on == Ev::ManaSpent && self.fits(&t.f, v, p, self.bf[i].id) {
                    let src = self.view(i);
                    for _ in 0..1 + self.again_by(Ev::ManaSpent, v, &src, p) { self.queue.push(Pending { src, ctrl: p, idx: k as u8, it: *v, that: p, n: 1, x: 0 }) }
                }
            }
        }
    }
    /// The triggers of a card as it is cast.
    pub(super) fn cast_self(&mut self, v: View, p: u8, x: i32) {
        for (k, t) in self.def(v.card).r.trig.iter().enumerate() {
            if t.on == Ev::CastSelf { self.queue.push(Pending { src: v, ctrl: p, idx: k as u8, it: v, that: p, n: x, x }) }
        }
    }
    /// How often damage to q counts: its opponents may double it.
    pub(crate) fn opp_times(&self, q: u8) -> i32 {
        if !self.any.alena { return 1 }
        1 << self.bf.iter().filter(|m| m.ctrl != q && !m.blank && self.def(m.card).r.opp_double).count().min(8)
    }
    /// The same for damage by p to its opponents (their own effects aside).
    pub(crate) fn opp_strength(&self, p: u8) -> i32 {
        if !self.any.alena { return 1 }
        1 << self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.opp_double).count().min(8)
    }
    /// A shield counter goes instead of the permanent at i.
    pub(super) fn shield_saves(&mut self, i: usize) -> bool {
        if self.bf[i].shields <= 0 { return false }
        self.bf[i].shields -= 1;
        self.bf[i].deathtouched = false;
        say!(self, "    a shield counter saves {}", self.def(self.bf[i].card).name);
        true
    }
    /// Is this damage to the permanent at i prevented (a shield counter, Vigor)?
    pub(super) fn prevented(&mut self, i: usize, n: i32) -> bool {
        let (id, p) = (self.bf[i].id, self.bf[i].ctrl);
        if self.bf[i].types & CREATURE != 0 && self.bf.iter().any(|m| m.ctrl == p && m.id != id && !m.blank && self.def(m.card).r.vigor) {
            say!(self, "    {n} damage to {} becomes +1/+1 counters", self.def(self.bf[i].card).name);
            self.add_counters(i, n);
            return true;
        }
        if self.bf[i].shields > 0 { return self.shield_saves(i) }
        false
    }
    /// Does the blocked attacker at i assign its damage as though it weren't blocked? `by`: its blockers that are still there.
    pub(super) fn goes_past(&mut self, i: usize, q: u8, by: &[usize]) -> bool {
        let p = self.bf[i].ctrl;
        if !self.bf.iter().any(|m| m.ctrl == p && m.attacking.is_some() && !m.blank && self.def(m.card).r.ram) && self.bf[i].kw & PASSES == 0 && !self.rammed(i) { return false }
        let (n, kw) = (hits_for(&self.bf[i]).max(0), self.bf[i].kw);
        let title = if self.is_human(p) { format!("{} is blocked: assign its damage as though it weren't?", self.def(self.bf[i].card).name) } else { String::new() };
        let card = self.bf[i].card;
        let by = by.to_vec();
        self.choose_may(p, &title, Some(card), |g| {
            let life = g.pl[q as usize].life;
            // all that attack q together
            let all: i32 = g.bf.iter().filter(|m| m.attacking == Some(q) && m.ctrl == p).map(|m| hits_for(m).max(0)).sum::<i32>() * g.strength(p);
            if all >= life { return true }
            let root = |l: i32| 3.0 * (l.max(0) as f32).sqrt();
            let mut left = n;
            let mut felled = 0.0;
            for &j in &by {
                let need = if kw & DEATHTOUCH != 0 { 1 } else { (g.bf[j].t - g.bf[j].dmg).max(0) };
                if left >= need && g.bf[j].kw & INDESTRUCTIBLE == 0 { felled += 0.35 * g.creature_value(j); left -= need }
            }
            let hit = n * g.strength(p);
            let over = if kw & TRAMPLE != 0 { left * g.strength(p) } else { 0 };
            root(life) - root(life - hit) > felled + root(life) - root(life - over)
        })
    }
    /// The beginning of a combat phase that Moraug added.
    pub(super) fn wake_up(&mut self) {
        self.wake -= 1;
        let p = self.active;
        for m in &mut self.bf { if m.ctrl == p && m.types & CREATURE != 0 { m.wake() } }
    }
    /// An opponent chosen in secret: the strongest one.
    pub(super) fn choose_foe(&mut self, id: u32) {
        let i = self.idx(id).unwrap();
        let (p, card) = (self.bf[i].ctrl, self.bf[i].card);
        let of = self.opps(p);
        let q = self.choose_player(p, "Secretly choose an opponent", Some(card), &of, |g| { let w = g.weights(p); of.iter().copied().max_by(|&a, &b| w[a as usize].total_cmp(&w[b as usize])) });
        self.bf[i].foe = q;
    }
    pub(super) fn foe_aims(&self, c: &Ctx) -> bool {
        let Some(foe) = self.idx(c.src.id).and_then(|i| self.bf[i].foe) else { return false };
        let Some(s) = self.stack.last() else { return false };
        s.ctrl == foe && self.other_targets(c.ctrl).is_some_and(|(at, _)| at == PLAYER | c.ctrl as u32 || at & PLAYER == 0 && self.idx(at).is_some_and(|i| self.bf[i].ctrl == c.ctrl))
    }
    /// Discards a matching card as a cost: lands first, what is wanted least.
    pub(super) fn pitch(&mut self, p: u8, f: &Filter, about: CardId) {
        let ok = |g: &Game, k: CardId| g.fits(f, &g.card_view(k, p), p, 0);
        let k = self.choose_hand(p, "Discard which card?", Some(about), false, ok, |g| {
            let h = &g.pl[p as usize].hand;
            (0..h.len()).filter(|&k| ok(g, h[k])).min_by(|&a, &b| (g.def(h[a]).mv, g.want(p, h[a])).partial_cmp(&(g.def(h[b]).mv, g.want(p, h[b]))).unwrap())
        });
        if let Some(k) = k { self.discard_at(p, k); }
    }
    /// A creature card (taken from the library) enters attacking a player of p's choice, or not at all (`may`: back on top).
    fn join_attack(&mut self, p: u8, card: CardId, about: CardId, may: bool, kw: u64) {
        let of = self.opps(p);
        if of.is_empty() { return }
        let go = |g: &mut Game, k: usize| if let Some(&q) = of.get(k) {
            g.place = Some(Place::Library);
            let id = g.enter(card, p, p, 0, true, false, Some(q));
            if let Some(i) = g.idx(id) { g.bf[i].guise = (kw, p) }
        } else { g.pl[p as usize].library.push(card) };
        let title = if self.is_human(p) { format!("{} enters attacking whom?", self.def(card).name) } else { String::new() };
        let n = of.len() + may as usize;
        let k = self.ask_by(p, &title, Some(about), n, |_, k| or_none(of.get(k).map(|&q| Pick::Player(q))), |g| if g.depth > 0 { 0 } else { g.try_fight(p, n, go) });
        if let Some(&q) = of.get(k) { say!(self, "    {} enters attacking {}", self.def(card).name, self.name(q)) }
        go(self, k);
    }

    pub(super) fn apply_alena(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        let about = Some(c.src.card);
        if matches!(fx, Fx::Cascade | Fx::Discover { .. } | Fx::CubeCast { .. } | Fx::FetchPair { .. } | Fx::AttackingTop { .. } | Fx::RevealAttacking | Fx::WakeCombat | Fx::SurgeOn | Fx::PairUp) { self.mark(me, self.def(c.src.card).name.as_str()) }
        match fx {
            Fx::Cascade => {
                self.mark(me, "cascade or discover");
                let mv = c.it.mv;
                self.turn_over(me, false, |n| n < mv)
            }
            Fx::Discover { n } => {
                self.mark(me, "cascade or discover");
                let max = self.num(n, c);
                self.turn_over(me, true, |n| n <= max)
            }
            Fx::CubeCast { n, mv } => {
                let max = self.num(mv, c);
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                let mut can: Vec<usize> = (0..seen.len()).filter(|&k| self.def(seen[k]).mv <= max && self.castable_free(me, seen[k])).collect();
                can.sort_by_key(|&k| -self.def(seen[k]).mv);
                if self.is_human(me) && can.is_empty() {
                    let of: Vec<Pick> = seen.iter().map(|&k| Pick::Card(k)).collect();
                    self.choose_some(me, "The top cards (none can be cast)", about, &of, 0, 0, |_| vec![]);
                }
                let go = |g: &mut Game, k: usize| if let Some(&k) = can.get(k) { g.cast_inside(me, seen[k], Place::Library); };
                let k = self.ask_by(me, "Cast which of the top cards without paying its mana cost?", about, can.len() + 1, |_, k| or_none(can.get(k).map(|&k| Pick::Card(seen[k]))), |g| if g.depth > 0 { 0 } else { g.try_fight(me, can.len() + 1, go) });
                let card = can.get(k).map(|&k| seen.remove(k));
                self.to_bottom(me, seen);
                if let Some(card) = card { if !self.cast_inside(me, card, Place::Library) { self.to_bottom(me, vec![card]) } }
            }
            Fx::FetchPair { f } => {
                let mut all: Vec<(f32, CardId)> = self.found(me, f).into_iter().map(|k| (self.def(k).mv as f32 + 0.5 * self.def(k).engine + 3.0 * self.combo_gain(me, k), k)).collect();
                all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
                let all: Vec<CardId> = all.into_iter().map(|x| x.1).collect();
                let go = |g: &mut Game, x: &[CardId]| {
                    for &k in x { g.take_out(me, k) }
                    g.shuffle_library(me);
                    for &k in x {
                        say!(g, "    finds {}", g.def(k).name);
                        g.place = Some(Place::Library);
                        g.enter(k, me, me, 0, false, false, None);
                    }
                };
                let best = |g: &Game| {
                    let n = all.len().min(if g.depth > 0 { 3 } else { 9 });
                    // the pieces of a combo go together
                    let mut opt: Vec<Vec<CardId>> = vec![];
                    for i in 0..n { for j in i + 1..n { opt.push(vec![all[i], all[j]]) } }
                    if opt.is_empty() { return all.clone() }
                    let k = g.try_each(me, opt.len(), |g, k| go(g, &opt[k]));
                    opt.swap_remove(k)
                };
                let of: Vec<Pick> = all.iter().map(|&k| Pick::Card(k)).collect();
                let x = if self.is_human(me) && !self.over {
                    self.choose_some(me, "Put up to two creature cards onto the battlefield", about, &of, 0, 2, |g| best(g).iter().filter_map(|k| all.iter().position(|x| x == k)).collect()).into_iter().map(|k| all[k]).collect()
                } else { best(self) };
                go(self, &x);
            }
            Fx::AttackingTop { n, grants } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                let beast = |g: &Game, k: CardId| g.def(k).types & CREATURE != 0;
                let top = if self.is_human(me) {
                    let best = |g: &Game| (0..seen.len()).filter(|&k| !beast(g, seen[k])).collect();
                    let (go, mut stay) = self.sift(me, "Put which of the top cards on the bottom of your library?", about, seen.clone(), best);
                    self.to_bottom(me, go);
                    let top = if stay.is_empty() { self.pop_top(me) } else { Some(stay.remove(0)) };
                    self.pl[me as usize].library.extend(stay.into_iter().rev());
                    top
                } else {
                    let best = (0..seen.len()).filter(|&k| beast(self, seen[k])).max_by(|&a, &b| (self.def(seen[a]).mv as f32 + self.def(seen[a]).engine).total_cmp(&(self.def(seen[b]).mv as f32 + self.def(seen[b]).engine)));
                    let top = best.map(|k| seen.remove(k));
                    if top.is_some() {
                        for k in seen { if self.wants_on_top(me, k) { self.pl[me as usize].library.push(k) } else { self.to_bottom(me, vec![k]) } }
                        top
                    } else { self.to_bottom(me, seen); self.pop_top(me) }
                };
                let Some(top) = top else { return };
                if !beast(self, top) { return self.pl[me as usize].library.push(top) }
                // (it counts itself: an Elf gives itself hexproof)
                let kw = grants.iter().filter(|(f, _)| self.fits(f, &self.card_view(top, me), me, 0) || (0..self.bf.len()).any(|i| self.fits_at(f, i, me, 0))).fold(0, |k, g| k | g.1.0);
                self.join_attack(me, top, c.src.card, true, kw);
            }
            Fx::RevealAttacking => {
                let mut rest = vec![];
                let mut found = None;
                if self.depth > 0 {
                    // a trial gets a typical one
                    let mut all: Vec<CardId> = self.pl[me as usize].library.iter().copied().filter(|&k| self.def(k).types & CREATURE != 0).collect();
                    all.sort_by_key(|&k| (self.def(k).mv, k));
                    if !all.is_empty() { let k = all[all.len() / 2]; self.take_out(me, k); found = Some(k) }
                } else {
                    while let Some(k) = self.pop_top(me) { if self.def(k).types & CREATURE != 0 { found = Some(k); break } rest.push(k) }
                }
                self.to_bottom(me, rest);
                if let Some(k) = found { self.join_attack(me, k, c.src.card, false, 0) }
            }
            Fx::FightIt { f, may, own } => {
                let it = if *own { c.src.id } else { c.it.id };
                if self.idx(it).is_none() { return }
                let w = self.weights(me);
                let mut all: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].id != it && self.targetable(i, me) && self.fits_at(f, i, me, c.src.id))
                    .map(|i| { let q = self.side(i); (if q == me { -1.0 } else { w[q as usize] + 0.15 } * self.creature_value(i), self.bf[i].id) }).collect();
                all.sort_by(|a, b| b.0.total_cmp(&a.0));
                if !self.is_human(me) { all.truncate(if self.depth > 0 { 3 } else { 8 }) }
                if all.is_empty() { return }
                let n = all.len() + *may as usize;
                let title = self.titled(me, || format!("{} fights which creature?", self.def(if *own { c.src.card } else { c.it.card }).name));
                let go = |g: &mut Game, k: usize| if let Some(x) = all.get(k) { g.fight(it, x.1, 0, 0) };
                let k = self.ask_by(me, &title, about, n, |_, k| or_none(all.get(k).map(|x| Pick::Perm(x.1))), |g| {
                    // --- named (two that fight whenever they are hurt: no trials within trials)
                    if g.any.named && g.depth > 0 { let (p, t) = g.idx(it).map_or((0, 0), |i| (g.bf[i].p, g.bf[i].t - g.bf[i].dmg)); return all.iter().position(|x| g.idx(x.1).is_some_and(|i| g.bf[i].p < t && g.bf[i].t - g.bf[i].dmg <= p)).unwrap_or(if *may { all.len() } else { 0 }) }
                    g.try_fight(me, n, go)
                });
                let Some(x) = all.get(k) else { return };
                let Some(i) = self.targeted(self.idx(x.1).unwrap(), me) else { return };
                say!(self, "    {} fights {} ({})", self.def(c.it.card).name, self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                go(self, k);
            }
            Fx::SpillLand { n } => {
                let mut seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                let land = |g: &Game, k: CardId| g.def(k).types & LAND != 0;
                let best = |g: &Game| (0..seen.len()).filter(|&k| land(g, seen[k])).max_by(|&a, &b| g.land_worth(me, seen[a]).total_cmp(&g.land_worth(me, seen[b])));
                if let Some(k) = self.choose_seen(me, "Put which land onto the battlefield tapped?", about, false, &seen, |g, k| land(g, k), best) {
                    let card = seen.remove(k);
                    say!(self, "    puts {} onto the battlefield", self.def(card).name);
                    self.place = Some(Place::Library);
                    self.enter(card, me, me, 0, true, false, None);
                }
                for k in seen { self.to_gy(me, k) }
            }
            Fx::Tribute { n, fx } => {
                let id = c.src.id;
                let of = self.opps(me);
                if of.is_empty() || self.idx(id).is_none() { return }
                // what q would do: the counters, or what happens without them?
                let pays = |g: &Game, q: u8| {
                    let w = g.weights(q);
                    let after = |grow: bool| {
                        let mut g = g.probe();
                        if grow { if let Some(i) = g.idx(id) { g.add_counters(i, *n) } } else { let mut c = g.ctx(me, g.view(g.idx(id).unwrap())); c.it = c.src; g.run(fx, &mut c) }
                        g.settle();
                        g.score(q, &w)
                    };
                    if g.depth > 0 { return true }
                    after(true) >= after(false)
                };
                let pick = |g: &Game| {
                    let w = g.weights(me);
                    // whoever lets it fight, else the one it matters least to
                    of.iter().copied().max_by(|&a, &b| (g.depth == 0 && !pays(g, a), -w[a as usize]).partial_cmp(&(g.depth == 0 && !pays(g, b), -w[b as usize])).unwrap())
                };
                let Some(q) = self.choose_player(me, "Tribute: which opponent decides?", about, &of, pick) else { return };
                let title = if self.is_human(q) { format!("Tribute: put {n} +1/+1 counters on {}?", self.def(c.src.card).name) } else { String::new() };
                if self.choose_may(q, &title, about, |g| pays(g, q)) {
                    say!(self, "    {} pays tribute", self.name(q));
                    if let Some(i) = self.idx(id) { self.add_counters(i, *n) }
                } else {
                    say!(self, "    {} doesn't pay tribute", self.name(q));
                    self.run(fx, c);
                }
            }
            Fx::HordeBonus => {
                let n: Vec<i32> = (0..self.pl.len() as u8).map(|q| self.bf.iter().filter(|m| m.ctrl == q && m.types & CREATURE != 0).count() as i32).collect();
                for m in &mut self.bf { if let (true, 0, Some(q)) = (m.ctrl == me, m.at, m.attacking) { m.tp += n[q as usize] } }
                self.refresh();
            }
            Fx::Follow => {
                let max = c.it.mv;
                let mut all: Vec<CardId> = self.pl[me as usize].hand.iter().copied().filter(|&k| self.def(k).types & PERMANENT != 0 && self.def(k).mv <= max).collect();
                all.sort_by_key(|&k| (-self.def(k).mv, k));
                all.dedup();
                if !self.is_human(me) { all.truncate(6) }
                if all.is_empty() { return }
                let go = |g: &mut Game, k: usize| if let Some(&card) = all.get(k) {
                    let h = &mut g.pl[me as usize].hand;
                    let at = h.iter().position(|&x| x == card).unwrap();
                    h.remove(at);
                    say!(g, "    puts {} onto the battlefield", g.def(card).name);
                    let id = g.next_id;
                    g.followed.push(id);
                    g.entering = 1;
                    g.enter(card, me, me, 0, false, false, None);
                    g.entering = 0;
                };
                let n = all.len() + 1;
                let k = self.ask_by(me, "Put which card from your hand onto the battlefield?", about, n, |_, k| or_none(all.get(k).map(|&k| Pick::Hand(k))), |g| if g.depth > 0 { 0 } else { g.try_fight(me, n, go) });
                go(self, k);
            }
            Fx::WakeCombat => {
                say!(self, "    an additional combat phase");
                self.more.insert(0, Phase::Combat);
                self.wake += 1;
            }
            Fx::SowLands { n } => {
                let q = c.that;
                for _ in 0..*n { if let Some(k) = self.pop_top(q) { say!(self, "    {} exiles {}", self.name(q), self.def(k).name); self.pl[q as usize].gone.push(k) } }
                let land = |g: &Game, k: CardId| g.def(k).types & LAND != 0;
                let mut all: Vec<CardId> = self.pl[q as usize].gone.iter().copied().filter(|&k| land(self, k)).collect();
                for o in &self.pl { all.extend(o.exile.iter().filter(|e| e.owner == q && land(self, e.card)).map(|e| e.card)) }
                if all.is_empty() { return }
                let of: Vec<Pick> = all.iter().map(|&k| Pick::Card(k)).collect();
                let n = all.len();
                let take = self.choose_some(me, "Put which of these lands onto the battlefield?", about, &of, 0, n, |_| (0..n).collect());
                for k in take {
                    let card = all[k];
                    if let Some(j) = self.pl[q as usize].gone.iter().position(|&x| x == card) { self.pl[q as usize].gone.remove(j); } else {
                        for o in &mut self.pl { if let Some(j) = o.exile.iter().position(|e| e.owner == q && e.card == card) { o.exile.remove(j); break } }
                    }
                    say!(self, "    {} gets {}", self.name(me), self.def(card).name);
                    self.enter(card, q, me, 0, false, false, None);
                }
            }
            Fx::SurgeOn => {
                let mut done = 0;
                loop {
                    let Some(card) = self.pop_top(me) else { return };
                    let d = self.def(card);
                    say!(self, "    exiles {}", d.name);
                    if d.types & PERMANENT == 0 { return self.pl[me as usize].gone.push(card) }
                    // what draws for each creature must not empty the library
                    let draws = self.bf.iter().filter(|m| m.ctrl == me && !m.blank && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::Enter && matches!(t.fx.first(), Some(Fx::Draw { .. })))).count();
                    let title = if self.is_human(me) { format!("Put {} onto the battlefield and go on?", d.name) } else { String::new() };
                    let on = self.choose_may(me, &title, Some(card), |g| g.pl[me as usize].library.len() > 8 + draws * (done + 3) && (g.depth == 0 || done < 8));
                    if !on { return self.pl[me as usize].gone.push(card) }
                    self.enter(card, me, me, 0, false, false, None);
                    done += 1;
                }
            }
            Fx::PairUp => {
                let n = self.idx(c.it.id).map_or(c.it.p + c.it.t, |i| self.bf[i].p + self.bf[i].t);
                let mut all: Vec<(f32, CardId)> = self.found(me, &"creature".to_string().try_into().unwrap()).into_iter().filter(|&k| { let v = self.card_view(k, me); v.p + v.t == n })
                    .map(|k| (self.def(k).mv as f32 + 0.5 * self.def(k).engine + 3.0 * self.combo_gain(me, k), k)).collect();
                all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
                if all.is_empty() { return }
                if !self.is_human(me) && self.depth > 0 { all.truncate(3) }
                let go = |g: &mut Game, k: usize| if let Some(&(_, card)) = all.get(k) {
                    g.take_out(me, card);
                    g.shuffle_library(me);
                    say!(g, "    finds {}", g.def(card).name);
                    g.place = Some(Place::Library);
                    g.enter(card, me, me, 0, false, false, None);
                };
                let k = self.ask_each(me, "Put which card from your library onto the battlefield?", about, all.len() + 1, |_, k| or_none(all.get(k).map(|x| Pick::Card(x.1))), go);
                go(self, k);
            }
            Fx::MoveShield => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].types & CREATURE != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                let best = |g: &Game| of(g).into_iter().filter(|&i| g.bf[i].ctrl == me && g.bf[i].shields == 0).max_by(|&a, &b| g.creature_value(a).total_cmp(&g.creature_value(b)));
                let Some(i) = self.choose_perm(me, "Move the shield counter to which creature?", about, false, of, best).and_then(|i| self.targeted(i, me)) else { return };
                let Some(j) = self.idx(c.src.id).filter(|&j| self.bf[j].shields > 0) else { return };
                self.bf[j].shields -= 1;
                self.bf[i].shields += 1;
                say!(self, "    the shield counter moves to {}", self.def(self.bf[i].card).name);
            }
            Fx::FoeKnown => if let Some(i) = self.idx(c.src.id) { self.bf[i].foe = None },
            Fx::ShuffleSelf => if let Some(k) = self.pl[me as usize].gy.iter().position(|&k| k == c.src.real) {
                self.pl[me as usize].gy.remove(k);
                self.pl[me as usize].library.push(c.src.real);
                self.shuffle_library(me);
            },
            _ => unreachable!(),
        }
    }
}
