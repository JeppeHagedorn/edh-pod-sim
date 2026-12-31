//! Birds that hit several players, spells exiled from the stack, prices for aiming at a creature and for spells from graveyards and
//! exile, protection from everything. A child module of game.rs.
use super::*;
use crate::say;
use std::sync::OnceLock;

fn creature() -> &'static FNum {
    static F: OnceLock<FNum> = OnceLock::new();
    F.get_or_init(|| FNum { f: "creature".to_string().try_into().unwrap(), n: Num::Lit(1) })
}

impl Game {
    // ---- characteristics and state
    /// Magus of the Moat: creatures without flying can't attack.
    pub(super) fn moats(&mut self) {
        if !self.bf.iter().any(|m| !m.blank && self.def(m.card).r.moat) { return }
        for m in &mut self.bf { if m.types & CREATURE != 0 && m.kw & FLYING == 0 { m.kw |= CANT_ATTACK } }
    }
    /// A life total that can't change is what it was. (-999: a loss that has nothing to do with life, the empty library.)
    pub(super) fn steady(&mut self) {
        // --- staples
        for q in &mut self.pl { if let (Some(l), true) = (q.fixed, q.alive && q.life != -999) { q.life = l } }
        for q in &mut self.pl { if let (Some(l), true) = (q.aegis, q.alive && q.life != -999) { q.life = l } }
    }
    /// The colours among legendary creature cards in p's graveyard.
    pub(crate) fn fallen_colors(&self, p: u8) -> u8 {
        self.pl[p as usize].gy.iter().map(|&c| self.def(c)).filter(|d| d.legendary && d.types & CREATURE != 0).fold(0, |k, d| k | d.colors)
    }

    // ---- prices
    /// How much more a spell costs p from here (Aven Interrupter).
    pub(super) fn far_tax(&self, p: u8, from: From) -> i32 {
        if !self.any.birds || !matches!(from, From::Gy(_) | From::Exile(_)) { return 0 }
        self.bf.iter().filter(|m| m.ctrl != p && !m.blank).map(|m| self.def(m.card).r.far_tax).sum()
    }
    /// The same for a spell that an effect lets p cast for free. False: p can't pay.
    pub(super) fn pay_far_tax(&mut self, p: u8, place: Option<Place>) -> bool {
        if !matches!(place, Some(Place::Graveyard | Place::Exile)) { return true }
        let n = self.far_tax(p, From::Gy(0));
        if n == 0 { return true }
        let k = Cost { g: n as u8, ..Cost::default() };
        if !self.can_pay(p, &k, None, 0) { return false }
        say!(self, "    {} pays {n} more", self.name(p));
        self.pay(p, &k, None, 0);
        true
    }
    /// {1} less for each colour chosen for a Seal that the card has.
    pub(super) fn seal_less(&self, p: u8, card: CardId) -> i32 {
        self.bf.iter().filter(|m| m.ctrl == p && m.seal != 0 && !m.blank).map(|m| (m.seal & self.def(card).colors).count_ones() as i32).sum()
    }
    /// Two colours: the pilot takes those of most of its cards.
    pub(super) fn choose_seal(&mut self, id: u32) {
        let Some(i) = self.idx(id) else { return };
        let (p, card) = (self.bf[i].ctrl, self.bf[i].card);
        let of: Vec<Pick> = COLOUR_NAMES[..5].iter().map(|n| Pick::Text(n.to_string())).collect();
        let v = self.choose_some(p, "Choose two colours", Some(card), &of, 2, 2, |g| {
            let n = |k: usize| g.deck(p).cards.iter().filter(|&&c| g.def(c).types & LAND == 0 && g.def(c).colors >> k & 1 == 1).count();
            let mut v: Vec<usize> = (0..5).collect();
            v.sort_by_key(|&k| (std::cmp::Reverse(n(k)), k));
            v.truncate(2);
            v
        });
        if self.over { return }
        say!(self, "    chooses {}", v.iter().map(|&k| COLOUR_NAMES[k].to_lowercase()).collect::<Vec<_>>().join(" and "));
        if let Some(i) = self.idx(id) { self.bf[i].seal = v.iter().fold(0, |a, k| a | 1 << k) }
    }
    /// What aiming a spell of `by` at permanent i costs on top (Esior, Jubilant Skybonder), and whether that covers other targets as well.
    fn aim_tax(&self, i: usize, by: u8) -> (i32, bool) {
        let q = self.bf[i].ctrl;
        if q == by { return (0, false) }
        let (mut n, mut once) = (0, false);
        for m in self.bf.iter().filter(|m| m.ctrl == q && !m.blank) {
            let r = &self.def(m.card).r;
            let Some((f, k)) = &r.aim_tax else { continue };
            // --- named7 (a mode of Monastery Siege)
            if r.aim_tax_if.as_ref().is_some_and(|k| { let v = self.view(self.idx(m.id).unwrap()); !self.cond(k, &Ctx { x: self.mode_of(&v), ..self.ctx(q, v) }) }) { continue }
            if r.aim_tax_once && self.aim_covered || !self.fits_at(f, i, q, m.id) { continue }
            n += k;
            once |= r.aim_tax_once;
        }
        (n, once)
    }
    pub(crate) fn aim_tax_ok(&self, i: usize, by: u8, spell: bool) -> bool {
        if !spell { return true }
        let n = self.aim_tax(i, by).0;
        n == 0 || self.can_pay(by, &Cost { g: n as u8, ..Cost::default() }, None, 0)
    }
    /// False: `by` can't pay, so the spell does nothing to it.
    pub(crate) fn pay_aim_tax(&mut self, i: usize, by: u8) -> bool {
        if !self.by_spell { return true }
        self.charge_aim(i, by)
    }
    fn charge_aim(&mut self, i: usize, by: u8) -> bool {
        let (n, once) = self.aim_tax(i, by);
        if n == 0 { return true }
        let k = Cost { g: n as u8, ..Cost::default() };
        if !self.can_pay(by, &k, None, 0) { return false }
        say!(self, "    {} pays {n} more to aim at {}", self.name(by), self.def(self.bf[i].card).name);
        self.pay(by, &k, None, 0);
        self.aim_covered |= once;
        true
    }
    /// The same for an Aura spell that has just resolved: it comes off if the price can't be paid.
    pub(super) fn aura_price(&mut self, id: u32) {
        let Some(i) = self.idx(id) else { return };
        let (p, on) = (self.bf[i].ctrl, self.bf[i].attached);
        let Some(j) = self.idx(on) else { return };
        if !self.charge_aim(j, p) { if let Some(i) = self.idx(id) { self.bf[i].attached = 0 } }
    }
    /// Taps n of these for a cost.
    pub(super) fn tap_for(&mut self, p: u8, f: &FNum, n: usize, card: CardId) {
        let ids = self.choose_perms(p, &format!("Tap {n} of these #s for the cost"), Some(card), |g| g.tappers(p, f, 0), n, n, |g| g.tappers(p, f, 0).into_iter().take(n).collect());
        if self.over { return }
        say!(self, "    taps {}", ids.iter().filter_map(|&x| self.idx(x)).map(|i| self.def(self.bf[i].card).name.as_str()).collect::<Vec<_>>().join(", "));
        for x in ids { if let Some(i) = self.idx(x) { self.bf[i].tapped = true } }
    }
    pub(super) fn any_creature(&self) -> &'static FNum { creature() }
    /// Escalate: a creature to tap for each mode beyond the first, and a target for each mode that needs one.
    pub(super) fn escalates(&self, p: u8, card: CardId, x: i32) -> bool {
        let v = self.card_view(card, p);
        self.tappers(p, creature(), 0).len() + 1 >= x.count_ones() as usize && self.def(card).r.spree.iter().enumerate().filter(|(k, _)| x >> k & 1 == 1).all(|(_, m)| match m.fx.first() {
            Some(Fx::Remove { to: Sel::Target(f), .. }) => (0..self.bf.len()).any(|i| self.targetable_as(i, p, Some((v.colors, v.types))) && self.fits_at(f, i, p, 0) && (self.is_human(p) || !f.wide() || self.unwanted(i, p))),
            _ => true,
        })
    }
    /// Card k in p's graveyard can be exiled for a cost of `about`. ("Other": not itself, where it lies there; no card in a graveyard has a number of its own.)
    pub(super) fn burns_for(&self, p: u8, f: &FNum, k: CardId, about: CardId) -> bool {
        let other = f.f.0.iter().any(|x| x.other);
        !(other && k == about) && self.fits(&f.f, &self.card_view(k, p), p, if other { u32::MAX } else { 0 })
    }
    /// Exiles n matching cards from p's graveyard for a cost, what p wants back least.
    pub(super) fn exile_from_gy(&mut self, p: u8, f: &FNum, n: usize, about: CardId) {
        let ok = |g: &Game, k: CardId| g.burns_for(p, f, k, about);
        let l = self.choose_back(p, "Exile which card from your graveyard?", Some(about), ok, n, n, |g| {
            let mut l: Vec<CardId> = g.pl[p as usize].gy.iter().copied().filter(|&k| ok(g, k)).collect();
            let worth = |k: CardId| { let d = g.def(k); if d.r.outrider { return -1.0 } d.engine + d.p as f32 + 0.5 * d.mv as f32 };
            l.sort_by(|&a, &b| worth(a).total_cmp(&worth(b)).then(a.cmp(&b)));
            l.truncate(n);
            l
        });
        for c in l {
            let gy = &mut self.pl[p as usize].gy;
            if let Some(k) = gy.iter().position(|&x| x == c) { gy.remove(k); }
            say!(self, "    exiles {} from the graveyard", self.def(c).name);
            self.pl[p as usize].gone.push(c);
        }
        // --- sephiroth
        self.hoarded(p);
    }

    // ---- spells exiled from the stack, counter abilities with a price
    /// Is this the moment for a creature that exiles a spell as it enters, if there is no such spell? In a fight (as a blocker), or at the
    /// end of the turn before p's own.
    pub(super) fn snatcher_time(&self, p: u8, instant: bool) -> bool {
        instant && self.active != p && (!self.end_step || self.extra_turns.is_empty() && self.opps(self.active).first() == Some(&p))
    }
    /// A spell that can't be countered can still be exiled.
    pub(super) fn only_snatched(&mut self, p: u8, card: CardId, x: i32) -> bool {
        let v = self.spell_view(card, p, x, false);
        self.only_snatch = true;
        let mut out = false;
        for q in self.opps(p) {
            if self.is_human(q) {
                if let Some(x) = self.human_counter(q, p, card, x, &v) { out = x; break }
            // --- staples
            } else if self.any.arms && self.repels(q, p, card, x, &v) { out = true; break
            } else if let Some(h) = self.counterspell(q, p, &v).filter(|_| self.wants_counter(q, p, card, x)) {
                say!(self, "  {} responds:", self.name(q));
                // --- staples
                let (k, way) = (self.pl[q as usize].hand[h], if self.any.staples { self.counter_way(q, p, &v, h) } else { 0 });
                self.act(q, Action::Cast(From::Hand(h), way));
                if self.any.staples && !self.fizzled && self.def(k).r.banishes { self.pays_off(q, k, p, way); }
                if !self.fizzled && self.pl[q as usize].alive { out = true; break }
            }
        }
        self.only_snatch = false;
        out
    }
    /// The spell that would have been countered was exiled by a permanent instead: it waits there, or is plotted.
    pub(super) fn caught(&mut self, card: CardId, owner: u8) -> bool {
        // --- names4
        if self.any.named && self.stuttered(card, owner) { return true }
        let Some((id, plot)) = self.snatched.take() else { return false };
        let name = &self.def(card).name;
        if self.deck(owner).leads(card) {
            say!(self, "    {name} goes to the command zone");
            self.go_home(owner, card);
        // --- named7
        } else if std::mem::take(&mut self.named.seven.airs) {
            say!(self, "    {name} is airbent");
            self.pl[owner as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner, any: false, by: named::AIRBENT });
        } else if plot {
            say!(self, "    {name} is exiled and plotted");
            self.pl[owner as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: true, owner, any: false, by: PLOTTED | self.turn });
        } else {
            say!(self, "    {name} is exiled");
            match self.idx(id) { Some(i) => self.bf[i].quelled.push((card, owner)), None => self.pl[owner as usize].gone.push(card) }
        }
        true
    }
    /// What exiled these spells has left the battlefield: their owners may cast them for free.
    pub(super) fn release(&mut self) {
        while !self.freed.is_empty() {
            let (card, q) = self.freed.remove(0);
            if self.over || !self.pl[q as usize].alive { continue }
            if !self.cast_one(q, &mut vec![(card, q)], 99, After::Graveyard) { self.pl[q as usize].gone.push(card) }
        }
    }
    /// The price of an ability that counters a spell unless it is paid.
    pub(crate) fn price(&self, a: Action) -> Option<u8> {
        let Action::Ability(id, k, _) = a else { return None };
        let i = self.idx(id)?;
        // --- staples (a counterspell on an Isochron Scepter)
        if self.casts_engraved(a) { return self.engraved_counter(&self.bf[i]).and_then(|c| match c { Fx::Counter { unless: Some(n), .. } => Some(self.num(n, &self.ctx(self.bf[i].ctrl, self.view(i))).max(0) as u8), _ => None }) }
        match self.act_at(i, k)?.fx.first() { Some(Fx::Counter { unless: Some(n), .. }) => Some(self.num(n, &self.ctx(self.bf[i].ctrl, self.view(i))).max(0) as u8), _ => None }
    }
    pub(super) fn source_card(&self, a: Action) -> Option<CardId> {
        if let Action::Ability(id, ..) = a { self.idx(id).map(|i| self.bf[i].card) } else { None }
    }
    /// Does p pay it?
    pub(crate) fn buys_off(&mut self, p: u8, price: Option<u8>, by: Option<CardId>) -> bool {
        let Some(g) = price else { return false };
        let cost = Cost { g, ..Cost::default() };
        // --- axonil
        if self.barbed > 0 && !self.is_human(p) && self.toll_worth(p, &cost, None) > self.stack.last().map_or(0.0, |s| s.mv as f32 + 2.0) { return false }
        if self.over || !self.can_pay(p, &cost, None, 0) || !self.choose_may(p, &format!("Pay {g} so that your spell isn't countered?"), by, |_| true) { return false }
        say!(self, "    {} pays {g}", self.name(p));
        self.pay(p, &cost, None, 0);
        true
    }

    /// Perch Protection with the gift in q's hand, if it can be cast.
    pub(super) fn perches(&self, q: u8) -> Vec<Action> {
        if !self.any.birds && !self.any.staples { return vec![] }
        let h = &self.pl[q as usize].hand;
        let mut v: Vec<Action> = (0..h.len()).filter(|&k| self.def(h[k]).r.spell.iter().any(|x| matches!(x, Fx::Perch))).map(|k| Action::Cast(From::Hand(k), 1)).filter(|&a| self.legal(q, a)).collect();
        // --- staples
        if self.any.staples { v.extend(self.rescuers(q)) }
        v
    }
    /// Many of q's permanents are about to go: does everything phase out instead?
    pub(super) fn perch_answer(&mut self, q: u8, kill: &dyn Fn(&mut Game)) {
        if self.depth > 0 || self.over || self.is_human(q) { return }
        // --- staples
        if self.any.staples { return self.guard_all(q, kill) }
        let Some(&a) = self.perches(q).first() else { return };
        let w = self.weights(q);
        let after = |a: Option<Action>| {
            let mut g = self.probe();
            if let Some(a) = a { g.act(q, a) }
            kill(&mut g);
            g.settle();
            g.score(q, &w)
        };
        if after(Some(a)) <= after(None) + 0.5 { return }
        say!(self, "  {} responds:", self.name(q));
        self.act(q, a);
    }

    // ---- combat
    /// Senu: a legendary creature of p's attacks and isn't blocked, so the card comes back from exile, attacking.
    pub(super) fn outriders(&mut self, p: u8, blocks: &mut Vec<(u32, u8, Vec<u32>)>) {
        // (once each: what dies at once and is exiled again wasn't there when it triggered)
        let there: Vec<CardId> = self.pl[p as usize].gone.iter().copied().filter(|&c| self.def(c).r.outrider && !self.pl[p as usize].face_down.contains(&c)).collect();
        for card in there {
            let open: Vec<u32> = blocks.iter().filter(|b| b.2.is_empty()).map(|b| b.0).collect();
            if !open.iter().any(|&id| self.idx(id).is_some_and(|i| self.bf[i].ctrl == p && self.is_legend(&self.bf[i]))) { return }
            let opps = self.opps(p);
            // whom nothing else reaches, then who has least life
            let q = self.choose_player(p, "Which player does it attack?", Some(card), &opps, |g| {
                let hit = |q: u8| blocks.iter().any(|b| b.1 == q && b.2.is_empty());
                opps.iter().copied().min_by_key(|&q| (hit(q), g.pl[q as usize].life))
            });
            let Some(q) = q else { return };
            let Some(k) = self.pl[p as usize].gone.iter().position(|&c| c == card) else { continue };
            self.pl[p as usize].gone.remove(k);
            say!(self, "    {} returns from exile, attacking {}", self.def(card).name, self.name(q));
            let id = self.enter(card, p, p, 0, false, false, Some(q));
            self.settle();
            if self.over { return }
            if self.idx(id).is_some() { blocks.push((id, q, vec![])) }
        }
    }
    /// Duelist's Heritage: which attacker (its place in `all`; past the end: none).
    fn duel_pick(&self, me: u8, all: &[u32]) -> usize {
        if self.depth > 0 {
            let v = |id: u32| {
                let m = &self.bf[self.idx(id).unwrap()];
                let q = m.attacking.unwrap_or(me);
                let open = !self.bf.iter().any(|b| b.ctrl == q && self.may_block(b, m));
                if q == me || m.kw & DOUBLE != 0 { 0.0 } else { hits_for(m) as f32 * if open { 1.0 } else { 0.4 } + if m.ctrl == me && open { 3.0 } else { 0.0 } }
            };
            return (0..all.len()).filter(|&k| v(all[k]) > 0.0).max_by(|&a, &b| v(all[a]).total_cmp(&v(all[b])).then(b.cmp(&a))).unwrap_or(all.len());
        }
        let go = |g: &mut Game, k: usize| if let Some(i) = all.get(k).and_then(|&x| g.idx(x)) { g.bf[i].tkw |= DOUBLE; g.refresh() };
        if self.active == me { return self.try_fight(me, all.len() + 1, go) }
        let mut some: Vec<usize> = vec![all.len()];
        some.extend(0..all.len());
        some[self.try_each(me, some.len(), |g, k| {
            go(g, some[k]);
            g.settle();
            if g.over { return }
            g.before_blocks = false;
            g.fight_on(None);
        })]
    }

    // ---- effects
    /// Do the creatures at i and j share a creature type?
    fn akin(&self, i: usize, j: usize) -> bool {
        let own = |m: &Perm| -> &[String] { if m.blank || m.borg { &[] } else { self.kinds_of(m) } };
        let (a, b) = (&self.bf[i], &self.bf[j]);
        let bits = |m: &Perm| m.subs & !self.db.other_types;
        let some = |m: &Perm| bits(m) != 0 || !own(m).is_empty();
        let every = |m: &Perm| m.kw & CHANGELING != 0 && !m.blank;
        every(a) && some(b) || every(b) && some(a) || bits(a) & bits(b) != 0 || own(a).iter().any(|k| own(b).contains(k))
    }
    pub(super) fn apply_birds(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        let about = Some(c.src.card);
        match fx {
            Fx::Roost { f } => {
                let ok = |g: &Game, k: CardId| g.fits(f, &g.card_view(k, me), me, 0);
                // the graveyard first: the hand can still be cast
                let mut all: Vec<(bool, CardId)> = vec![];
                for (hand, l) in [(false, &self.pl[me as usize].gy), (true, &self.pl[me as usize].hand)] {
                    for &k in l { if ok(self, k) && !all.contains(&(hand, k)) { all.push((hand, k)) } }
                }
                all.sort_by_key(|&(_, k)| -self.def(k).mv);
                if all.is_empty() { return }
                if !self.is_human(me) { all.truncate(7) }
                let go = |g: &mut Game, k: usize| if let Some(&(hand, card)) = all.get(k) {
                    let l = if hand { &mut g.pl[me as usize].hand } else { &mut g.pl[me as usize].gy };
                    let at = l.iter().position(|&x| x == card).unwrap();
                    l.remove(at);
                    say!(g, "    puts {} onto the battlefield from {}", g.def(card).name, if hand { "hand" } else { "the graveyard" });
                    if !hand { g.place = Some(Place::Graveyard) }
                    let id = g.enter(card, me, me, 0, false, false, None);
                    if let Some(i) = g.idx(id) { g.bf[i].finality = true }
                };
                let k = if self.depth > 1 { 0 } else {
                    self.ask_each(me, "Put which card onto the battlefield, with a finality counter?", about, all.len() + 1, |_, k| or_none(all.get(k).map(|&(hand, k)| if hand { Pick::Hand(k) } else { Pick::Card(k).with("graveyard".to_string()) })), go)
                };
                go(self, k);
            }
            Fx::Snatch { plot } => {
                let Some(s) = self.stack.last().copied() else { return };
                let v = self.spell_view(s.card, s.ctrl, s.x, false);
                if s.ctrl == me || !self.def(c.src.card).r.snatch.as_ref().is_some_and(|f| self.fits(f, &v, me, 0)) { return }
                self.snatched = Some((c.src.id, *plot));
            }
            Fx::HomeThen { then } => {
                let Some(i) = self.idx(c.src.id) else { return };
                say!(self, "    {} returns to hand", self.def(c.src.card).name);
                self.leave(i, How::Bounce);
                self.run(then, c);
            }
            Fx::RaiseLess { f } => {
                let mut l = self.pl[me as usize].gy.clone();
                // "another": not the one that died
                if !c.it.token { if let Some(k) = l.iter().rposition(|&k| k == c.it.real) { l.remove(k); } }
                l.retain(|&k| self.def(k).mv < c.it.mv && self.fits(f, &self.card_view(k, me), me, 0));
                l.sort_by_key(|&k| (-self.def(k).mv, k));
                l.dedup();
                if l.is_empty() { return }
                if !self.is_human(me) { l.truncate(7) }
                let go = |g: &mut Game, k: usize| {
                    let gy = &mut g.pl[me as usize].gy;
                    let card = gy.remove(gy.iter().position(|&x| x == l[k]).unwrap());
                    say!(g, "    returns {}", g.def(card).name);
                    g.place = Some(Place::Graveyard);
                    g.enter(card, me, me, 0, false, false, None);
                };
                let k = if self.depth > 1 { 0 } else { self.ask_each(me, "Return which card to the battlefield?", about, l.len(), |_, k| Pick::Card(l[k]), go) };
                go(self, k);
            }
            Fx::AsPlayer { fx } => {
                let of = self.open_players(me, true);
                let Some(q) = self.choose_player(me, "Which player?", about, &of, |_| of.contains(&me).then_some(me)) else { return };
                c.ctrl = q;
                self.run(fx, c);
                c.ctrl = me;
            }
            Fx::Connive => {
                self.draw(me, 1);
                let Some(k) = self.discard_worst(me) else { return };
                if self.def(k).types & LAND == 0 { if let Some(i) = self.idx(c.src.id) { self.add_counters(i, 1) } }
            }
            Fx::Duel => {
                let mut all: Vec<u32> = vec![];
                let person = self.is_human(me);
                let key = |g: &Game, id: u32| { let m = &g.bf[g.idx(id).unwrap()]; (m.card, m.p, m.t, m.kw, m.attacking, m.counters) };
                for i in 0..self.bf.len() {
                    let id = self.bf[i].id;
                    if self.bf[i].attacking.is_none() || !self.targetable(i, me) || !person && (all.len() >= 10 || all.iter().any(|&o| key(self, o) == key(self, id))) { continue }
                    all.push(id);
                }
                if all.is_empty() { return }
                let k = self.ask_by(me, "Which attacking creature gains double strike?", about, all.len() + 1, |_, k| or_none(all.get(k).map(|&x| Pick::Perm(x))), |g| g.duel_pick(me, &all));
                let Some(i) = all.get(k).and_then(|&x| self.idx(x)) else { return };
                say!(self, "    {} ({}) gains double strike", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                if self.bf[i].ctrl != me { let v = self.view(i); self.emit_n(Ev::Targeted, v, me, 0) }
                self.bf[i].tkw |= DOUBLE;
            }
            Fx::Calm => {
                self.pl[me as usize].calm = true;
                say!(self, "    damage to {} is prevented this turn", self.name(me));
            }
            Fx::Hush => {
                let all = |g: &Game| (0..g.bf.len()).collect::<Vec<usize>>();
                let i = self.choose_perm(me, "Prevent the damage of which #?", about, false, all, |g| {
                    let foe = |i: usize| g.bf[i].ctrl != me && g.bf[i].types & CREATURE != 0 && g.bf[i].kw & MUTE == 0;
                    let fights = |i: usize| g.bf[i].attacking == Some(me) || g.fights.iter().any(|(a, b)| *a == g.bf[i].id && b.iter().any(|&x| g.idx(x).is_some_and(|k| g.bf[k].ctrl == me)) || b.contains(&g.bf[i].id));
                    (0..g.bf.len()).filter(|&i| foe(i) && fights(i)).max_by_key(|&i| (hits_for(&g.bf[i]) * if g.bf[i].kw & DOUBLE != 0 { 2 } else { 1 }, g.bf[i].id))
                });
                let Some(i) = i else { return };
                say!(self, "    {} deals no damage this turn", self.def(self.bf[i].card).name);
                self.bf[i].tkw |= MUTE;
            }
            Fx::TwoDraw => {
                let mut of = self.open_players(me, true);
                of.sort_by_key(|&q| (q != me, q));
                let pairs: Vec<(u8, u8)> = (0..of.len()).flat_map(|a| (a + 1..of.len()).map(move |b| (a, b))).map(|(a, b)| (of[a], of[b])).collect();
                if pairs.is_empty() { return }
                let go = |g: &mut Game, k: usize| { g.draw(pairs[k].0, 1); g.draw(pairs[k].1, 1) };
                let k = self.ask_each(me, "Which two players draw a card?", about, pairs.len(), |g, k| Pick::Text(format!("{} and {}", if pairs[k].0 == me { "you".into() } else { g.name(pairs[k].0) }, g.name(pairs[k].1))), go);
                go(self, k);
            }
            Fx::Winnow => {
                let mut gone: Vec<u32> = vec![];
                for q in std::iter::once(me).chain(self.opps(me)) {
                    let own: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.bf[i].types & CREATURE != 0).collect();
                    if own.is_empty() { continue }
                    let title = self.titled(me, || format!("{}: which creature stays, with those that share a type with it?", if q == me { "Yours".into() } else { self.name(q) }));
                    let i = self.choose_perm(me, &title, about, false, |_| own.clone(), |g| {
                        let kept = |i: usize| own.iter().filter(|&&j| j == i || g.akin(i, j)).map(|&j| g.perm_value(j)).sum::<f32>() * if q == me { 1.0 } else { -1.0 };
                        own.iter().copied().fold(None, |b: Option<(f32, usize)>, i| { let v = kept(i); if b.is_some_and(|b| b.0 >= v) { b } else { Some((v, i)) } }).map(|x| x.1)
                    });
                    let Some(i) = i else { continue };
                    say!(self, "    {} keeps {}", self.name(q), self.def(self.bf[i].card).name);
                    gone.extend(own.iter().filter(|&&j| j != i && !self.akin(i, j) && self.sacrificable(j)).map(|&j| self.bf[j].id));
                }
                if self.over { return }
                let kill = |g: &mut Game| g.leave_together(&gone, How::Sacrifice);
                for q in self.opps(me) {
                    let mine: Vec<u32> = gone.iter().copied().filter(|&x| self.idx(x).is_some_and(|i| self.bf[i].ctrl == q)).collect();
                    if mine.is_empty() { continue }
                    if self.is_human(q) { self.human_wipe(me, &mine, Some(How::Sacrifice), &kill) } else { self.respond_sac(q, &mine, &kill) }
                }
                self.leave_together(&gone, How::Sacrifice);
            }
            Fx::GiftTurn => {
                let opps = self.opps(me);
                if c.x < 1 || opps.is_empty() { return }
                let k = self.ask_each(me, "Who takes an extra turn after this one?", about, opps.len(), |_, k| Pick::Player(opps[k]), |g, k| g.extra_turns.push(opps[k]));
                say!(self, "    {} takes an extra turn after this one", self.name(opps[k]));
                self.extra_turns.push(opps[k]);
            }
            Fx::Perch => {
                if c.x < 1 { return }
                // worth nearly what it was: lands and all
                let before = self.own(me);
                // (what others have attached to them goes and comes back with them)
                let mine: Vec<u32> = self.bf.iter().filter(|m| m.ctrl == me).map(|m| m.id).collect();
                let (mut perms, rest): (Vec<Perm>, Vec<Perm>) = std::mem::take(&mut self.bf).into_iter().partition(|m| m.ctrl == me || mine.contains(&m.attached));
                self.bf = rest;
                for m in &mut perms { (m.attacking, m.blocking) = (None, false) }
                say!(self, "    all permanents of {} phase out; nothing touches {} until their next turn", self.name(me), self.name(me));
                let value = (before - self.own(me)).max(0.0) * 1.08;
                self.phased.push(Phased { ctrl: me, side: me, perms, value });
                self.pl[me as usize].aegis = Some(self.pl[me as usize].life);
            }
            _ => unreachable!(),
        }
    }
}
