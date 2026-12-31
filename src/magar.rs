//! Magar's deck: spells that are noted and enter face down, free spells with their additional costs, mass reanimation.
//! A child module of game.rs.
use super::*;
use crate::say;

/// How many noted spells one trial casts. With a dozen of these creatures and four combats a trial was half a second, for every attack weighed.
/// A trial within a trial (each attack after each play): a third of that.
const NOTED_TRIES: u8 = 9;
/// The creature that a noted card is.
const NOTED: &str = "Noted Spell";

impl Game {
    // ---- casting for free: additional costs
    /// The ways to pay the additional costs of a spell that is cast without paying its mana cost, as its X: 1 the kicker or the other
    /// cost, a permanent's id for a sacrifice. None: it can't be cast.
    pub(super) fn ways(&self, p: u8, card: CardId) -> Vec<i32> {
        // (cast while something resolves is no time for a sorcery, not even in p's own main phase: Teferi)
        if self.only_sorcery_timing(p) { return vec![] }
        self.ways_to_pay(p, card)
    }
    pub(crate) fn ways_to_pay(&self, p: u8, card: CardId) -> Vec<i32> {
        let r = &self.def(card).r;
        if let Some(f) = &r.sac_cost { return self.victims(p, f).into_iter().map(|id| id as i32).collect() }
        if !r.spree.is_empty() {
            // a split card is one half; escalate and spree are paid all the same
            let dear = |x: i32| !r.split && !r.escalate_tap && !self.can_pay(p, &self.mode_cost(card, x), Some(&self.card_view(card, p)), 0);
            return (1..1 << r.spree.len()).filter(|&x: &i32| (!r.split || x.count_ones() == 1) && self.choice_ok(p, card, From::Top, x) && !dear(x)).collect();
        }
        let q = &self.pl[p as usize];
        let mut v = vec![];
        // (tally: an additional cost is paid for a free spell, too; `or_kick`: or mana)
        let own = self.card_view(card, p);
        let priced = r.price.as_ref().is_none_or(|a| self.can_meet(p, a, &View { id: 0, ..own }));
        if r.or_kick && r.kicker.as_ref().is_some_and(|k| self.can_pay(p, k, Some(&own), 0)) { v.push(1) }
        // --- named6 (it is a kicker: without it, or with it)
        if r.kick_price { v.push(0); if priced { v.push(1) } return v }
        if priced && (q.hand.len() >= r.discard_cost as usize || r.or_life > 0 && q.life > r.or_life) { v.push(0) }
        if r.sac_instead && r.other.as_ref().and_then(|k| k.sac.as_ref()).is_some_and(|f| !self.victims(p, f).is_empty()) { v.push(1) }
        if let (true, Some(k), Some(0)) = (self.any.notes, &r.kicker, v.first()) {
            if r.kick_if.as_ref().is_none_or(|c| self.cond(c, &self.ctx(p, own))) && self.can_pay(p, k, Some(&own), 0) { v.push(1) }
        }
        v
    }
    /// What the chosen modes of a spree card cost.
    fn mode_cost(&self, card: CardId, x: i32) -> Cost {
        let mut k = Cost::default();
        for (_, m) in self.def(card).r.spree.iter().enumerate().filter(|(j, _)| x >> j & 1 == 1) {
            k.g += m.cost.g;
            for i in 0..5 { k.c[i] += m.cost.c[i] }
        }
        k
    }
    /// One of these ways, the pilot's or the person's.
    pub(super) fn pick_way(&mut self, p: u8, card: CardId) -> Option<i32> {
        let v = self.ways(p, card);
        if v.len() < 2 { return v.first().copied() }
        let d = self.def(card);
        let show = |g: &Game, k: usize| if d.r.sac_cost.is_some() { Pick::Perm(v[k] as u32) } else {
            Pick::Text(if !d.r.spree.is_empty() { crate::human::mode_words(d, v[k]) } else { match (v[k], &d.r.other) {
                (1, Some(o)) => o.name.clone(),
                (1, _) => format!("With the extra cost {}", d.r.kicker.as_ref().map_or(String::new(), cost_text)),
                _ if d.r.discard_cost > 0 => "Discarding".into(),
                _ => { let _ = g; "As it is".into() }
            } })
        };
        let title = self.titled(p, || format!("Cast {} how?", d.name));
        // (more combats can't be judged here: both modes are always better than one)
        let k = self.ask_by(p, &title, Some(card), v.len(), show, |g| if d.r.sac_cost.is_some() { 0 } else if d.extra { v.len() - 1 } else {
            g.try_each(p, v.len(), |g, k| { let x = g.pay_way(p, card, v[k]); g.resolve_to(p, card, x, false, p, After::Nowhere) })
        });
        v.get(k).copied()
    }
    /// Pays for it. Returns X for the resolution.
    pub(super) fn pay_way(&mut self, p: u8, card: CardId, x: i32) -> i32 {
        let r = &self.def(card).r;
        if !r.spree.is_empty() && !r.split && !r.escalate_tap {
            let v = self.card_view(card, p);
            self.pay(p, &self.mode_cost(card, x), Some(&v), 0);
        }
        if r.sac_cost.is_some() || r.sac_instead && x == 1 || !r.spree.is_empty() { return self.pay_choice(p, card, x) }
        if r.discard_cost > 0 {
            let short = self.pl[p as usize].hand.len() < r.discard_cost as usize;
            let life = r.or_life > 0 && (short || self.pl[p as usize].life > r.or_life
                && self.ask_by(p, "Pay life or discard?", Some(card), 2, |_, k| Pick::Text(if k == 0 { format!("Pay {} life", r.or_life) } else { "Discard".into() }), |g| !g.rather_life(p, r.or_life) as usize) == 0);
            if life { self.lose_life(p, r.or_life) } else { for _ in 0..r.discard_cost { self.discard_worst(p); } }
        }
        // --- tally
        if let Some(a) = r.price.as_ref().filter(|_| r.asks_price(x)) { let v = View { id: 0, ..self.card_view(card, p) }; let mut k = self.ctx(p, v); self.meet(p, a, v, &mut k); if k.it.id != 0 { self.sacked = Some(k.it.real).filter(|&x| x != NO_CARD) } }
        if let (1, Some(k)) = (x, &r.kicker) {
            let v = self.card_view(card, p);
            say!(self, "    and pays {}", cost_text(k));
            self.pay(p, k, Some(&v), 0);
        }
        x
    }
    /// A spell that was cast for free has been countered.
    pub(super) fn free_countered(&mut self, p: u8, card: CardId, owner: u8, after: After) {
        // --- staples (whatever countered it has resolved, this one hasn't)
        self.struck = false;
        let (by, exile) = self.countered_by.take().unwrap_or((p, false));
        // --- names4
        self.ungrown(p, card);
        // --- named
        if std::mem::take(&mut self.named.seized) { self.aims_anew(); self.resolve_to(by, card, 0, false, owner, after); return self.settle() }
        if self.any.named { self.foiled(by, p) }
        let home = std::mem::take(&mut self.rebuffed);
        let late = std::mem::take(&mut self.delayed);
        // --- named3
        let lapsed = std::mem::take(&mut self.named.third.lapsed);
        // (exiled from the stack: a copy is just gone)
        if after == After::Nowhere { self.snatched = None }
        if after != After::Nowhere && !self.caught(card, owner) {
            if self.has(by, |r| r.steal_countered) { self.steal_spell(by, card, owner) }
            else if late > 0 && after != After::Exile { self.pl[owner as usize].suspended.push((card, late)) }
            else if home && after != After::Exile { self.sent_back(owner, card) }
            else if lapsed && after != After::Exile { self.lapse(owner, card) }
            else if exile || after == After::Exile { self.pl[owner as usize].gone.push(card) } else { self.to_gy(owner, card) }
        }
        // --- staples
        if self.arms.reverted.is_some() { self.copy_reverted() }
        self.settle();
    }
    /// Every discard comes through here.
    pub(super) fn discarded(&mut self, p: u8, card: CardId) {
        self.tossed = Some(card);
        // --- staples
        if self.any.leaders { self.pl[p as usize].pitched.push(card) }
        self.emit_n(Ev::Discards, self.plain_view(card, p), p, 1);
        // --- names3
        if self.any.named { self.maddened(p, card) }
    }
    /// An Equipment that hides only what is small (Thieves' Tools).
    pub(super) fn slip_by(&mut self) {
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            if m.attached == 0 || m.blank { continue }
            let Some(n) = self.def(m.card).r.equip.as_ref().and_then(|q| q.sly) else { continue };
            if let Some(j) = self.idx(m.attached) { if self.bf[j].p <= n { self.bf[j].kw |= UNBLOCKABLE } }
        }
    }
    /// How many additional combats there are at most. A noted Savage Beating goes on until somebody blocks it.
    pub(crate) fn most_combats(&self) -> i32 {
        if self.bf.len() > crate::pilot::MOB { return 0 }
        if self.any.notes { if self.depth > 0 || self.playout { 5 } else { 150 } } else if self.depth > 0 { 20 } else { 60 }
    }
    /// Is a card worth this mana at the beginning of the turn? Not if it is needed for something in hand.
    pub(super) fn pays_at_upkeep(&self, p: u8, cost: &Cost) -> bool {
        let mana = self.mana_available(p);
        let rest = mana + 1 - cost.mv();
        !self.pl[p as usize].hand.iter().copied().chain(self.at_home(p).map(|x| x.1)).any(|c| { let d = self.def(c); d.types & LAND == 0 && d.mv > rest && d.mv <= mana + 1 })
    }

    // ---- the pilot
    /// Does p's commander note names, or something it controls?
    pub(crate) fn noter(&self, p: u8) -> bool {
        self.def(self.deck(p).commander).notes() || self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).notes())
    }
    /// Does p control something that takes a creature past the blockers?
    fn has_way(&self, p: u8) -> bool {
        self.bf.iter().any(|m| m.ctrl == p && !m.blank && { let r = &self.def(m.card).r; r.overrun || r.equip.as_ref().is_some_and(|q| q.sly.is_some() || q.kw.0 & (UNBLOCKABLE | FLYING) != 0) })
    }
    /// What casting this for free each time it connects is worth.
    pub(crate) fn note_value(&self, p: u8, card: CardId) -> f32 {
        let d = self.def(card);
        if d.types & (INSTANT | SORCERY) == 0 || !d.r.spree.is_empty() || d.cost.x > 0 || d.r.spell.iter().any(|f| matches!(f, Fx::Counter { .. })) { return 0.0 }
        if d.extra {
            // as many combats as it connects: everything with a way past the blockers, little without
            return if self.has_way(p) || self.opps(p).iter().any(|&q| !self.bf.iter().any(|m| m.ctrl == q && m.types & CREATURE != 0 && m.kw & CANT_BLOCK == 0)) { 24.0 } else { 9.0 };
        }
        match &d.r.noted { Some(n) => (self.num(n, &self.ctx(p, self.plain_view(card, p))) as f32).clamp(0.0, 22.0), None => 0.8 * d.mv as f32 }
    }
    /// A combo of p's is complete but for the creature that a card in its graveyard becomes.
    pub(crate) fn wins_noted(&self, p: u8) -> bool {
        self.deck(p).combos.iter().any(|&k| { let c = &self.db.combos[k]; c.triggered && c.need.iter().all(|n| self.piece(p, n).0 >= 1.0) })
            && !self.bf.iter().any(|m| m.ctrl == p && m.noted.is_some_and(|k| self.def(k).extra))
    }
    /// The first of up to four plays (a name noted, haste, a way past the blockers) after which attacking wins the game with a spell that adds a combat
    /// each time it connects.
    pub(crate) fn strike_line(&self, p: u8) -> Option<Action> {
        if self.depth > 0 || self.playout || self.active != p || self.phase != Phase::Main1 || self.haste_for(p).is_none() && !self.bf.iter().any(|m| m.ctrl == p && self.again_and_again(m)) { return None }
        let waiting = self.bf.iter().any(|m| m.ctrl == p && self.again_and_again(m));
        if !waiting && !(self.noter(p) && self.pl[p as usize].gy.iter().any(|&k| self.def(k).extra)) || !self.attack_ahead() || self.strikes_home(p) { return None }
        let mut left = 60;
        self.line_from(p, 4, &mut left)
    }
    fn again_and_again(&self, m: &Perm) -> bool { !m.blank && m.noted.is_some_and(|k| self.def(k).extra) }
    /// Such a creature attacks now, nobody can block it, and it goes on until everybody is out.
    fn strikes_home(&self, p: u8) -> bool {
        self.bf.iter().any(|m| m.ctrl == p && self.again_and_again(m) && self.can_attack(m) && self.gets_past(m, true) >= 0.7) && { let mut g = self.trial(); g.phase = Phase::Combat; g.chain = true; g.combats_on(p, 60); g.over && g.pl[p as usize].alive }
    }
    fn line_from(&self, p: u8, steps: u8, left: &mut u32) -> Option<Action> {
        for a in self.actions(p, false) {
            let useful = match a {
                Action::Ability(id, k, _) => self.idx(id).and_then(|i| self.act_at(i, k)).is_some_and(|a| match a.fx.first() {
                    Some(Fx::NoteDown) => !self.bf.iter().any(|m| m.ctrl == p && self.again_and_again(m)),
                    Some(Fx::Pump { kw, .. } | Fx::PumpAttacker { kw, .. }) => kw.0 & (HASTE | UNBLOCKABLE | FLYING) != 0,
                    _ => false,
                }),
                Action::Equip(_, t) => self.idx(t).is_some_and(|i| self.again_and_again(&self.bf[i])),
                _ => false,
            };
            if !useful || *left == 0 { continue }
            *left -= 1;
            let mut g = self.trial();
            g.act(p, a);
            g.settle();
            if g.over || !g.pl[p as usize].alive { continue }
            if g.strikes_home(p) || steps > 1 && g.line_from(p, steps - 1, left).is_some() { return Some(a) }
        }
        None
    }
    /// How likely it is to connect in its controller's next combat.
    fn gets_through(&self, m: &Perm) -> f32 {
        if m.kw & CANT_ATTACK != 0 || m.p <= 0 { return 0.05 }
        let now = self.active == m.ctrl && self.attack_ahead();
        if now && !self.can_attack(m) { return 0.6 * self.gets_past(m, false) }
        self.gets_past(m, now)
    }
    fn gets_past(&self, m: &Perm, now: bool) -> f32 {
        if m.kw & UNBLOCKABLE != 0 { return 0.9 }
        let open = self.opps(m.ctrl).iter().any(|&q| !self.bf.iter().any(|b| b.ctrl == q && if b.tapped && !now { let mut b = b.clone(); b.tapped = false; self.may_block(&b, m) } else { self.may_block(b, m) }));
        if open { 0.7 } else if self.has_way(m.ctrl) { 0.5 } else { 0.15 }
    }
    /// What a creature is worth beyond its body for the spell that it is.
    pub(crate) fn noted_spell(&self, m: &Perm) -> f32 {
        if m.blank { return 0.0 }
        let v = m.noted.map_or(0.0, |k| self.gets_through(m) * self.note_value(m.ctrl, k));
        // Rule of Law: one copy a turn, of whichever connects first
        let second = || self.bf.iter().take_while(|o| o.id != m.id).any(|o| o.ctrl == m.ctrl && o.noted.is_some() && !o.blank);
        if self.law & ONE_SPELL != 0 && second() { 0.2 * v } else { v }
    }
    /// Only one spell a turn (Rule of Law), and a creature that is a spell may still connect: its copy is that spell, not a card from the hand.
    pub(crate) fn copy_first(&self, p: u8) -> bool {
        self.active == p && self.attack_ahead() && self.pl[p as usize].cast_all == 0
            && self.bf.iter().any(|m| m.ctrl == p && !m.blank && m.noted.is_some_and(|k| self.note_value(p, k) >= 3.0) && self.can_attack(m) && self.gets_past(m, true) >= 0.5)
    }
    /// The spells that can become creatures.
    pub(crate) fn noted_worth(&self, p: u8) -> f32 {
        if !self.noter(p) { return 0.0 }
        let mut all: Vec<f32> = self.pl[p as usize].gy.iter().map(|&k| self.note_value(p, k)).collect();
        all.sort_by(|a, b| b.total_cmp(a));
        all.iter().zip([0.12, 0.06, 0.03]).map(|(a, b)| a * b).sum()
    }
    /// How much rather p has this card in the graveyard than another one.
    pub(crate) fn better_dead(&self, p: u8, card: CardId) -> f32 {
        if self.noter(p) { 0.1 * self.note_value(p, card) } else { 0.0 }
    }
    /// What a card is worth that a search puts into the graveyard.
    fn burial(&self, p: u8, card: CardId) -> f32 {
        let d = self.def(card);
        let gy = &self.pl[p as usize].gy;
        if gy.contains(&card) && d.types & CREATURE != 0 { return 0.0 }
        let noted = if self.noter(p) { self.note_value(p, card) } else { 0.0 };
        let stat = d.r.stat.iter().any(|s| s.zone == Zone::Graveyard && s.cond.as_ref().is_none_or(|k| self.cond(k, &self.ctx(p, self.plain_view(card, p)))));
        // swampwalk is only worth something against a Swamp
        let walk = d.kw & SWAMPWALK == 0 || self.opps(p).iter().any(|&q| self.bf.iter().any(|m| m.ctrl == q && m.types & LAND != 0 && m.subs & self.db.swamp != 0));
        noted + if stat && walk { 7.0 } else { 0.0 } + if d.types & CREATURE != 0 { self.deck(p).recursion * d.mv as f32 } else { 0.0 } + if d.gy { 1.0 } else { 0.0 }
    }
    /// Haste for a creature that enters now: something in the graveyard or on the battlefield, or what gives it to one for this much mana.
    fn haste_for(&self, p: u8) -> Option<i32> {
        if self.pl[p as usize].gy.iter().any(|&k| self.def(k).r.stat.iter().any(|s| s.zone == Zone::Graveyard && s.kw.0 & HASTE != 0 && s.cond.as_ref().is_none_or(|c| self.cond(c, &self.ctx(p, self.plain_view(k, p)))))) { return Some(0) }
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).filter_map(|m| {
            let r = &self.def(m.card).r;
            if r.stat.iter().any(|s| s.f.is_some() && s.kw.0 & HASTE != 0) { return Some(0) }
            if let Some(q) = r.equip.as_ref().filter(|q| q.aura.is_none() && q.kw.0 & HASTE != 0) { return Some(q.cost.mv()) }
            r.act.iter().filter(|a| a.fx.iter().any(|f| matches!(f, Fx::Pump { kw, to: Sel::Each(_), .. } if kw.0 & HASTE != 0))).map(|a| a.cost.mv()).min()
        }).min()
    }
    /// Noting a name with nothing to do for the creature this turn: it waits for the end of the turn before p's own.
    pub(crate) fn notes_later(&self, a: Action) -> bool {
        let Action::Ability(id, k, _) = a else { return false };
        let Some(i) = self.idx(id) else { return false };
        let p = self.bf[i].ctrl;
        self.acts(&self.bf[i]).get(k as usize).is_some_and(|a| matches!(a.fx.first(), Some(Fx::NoteDown))
            && !(self.active == p && self.attack_ahead() && self.phase != Phase::Combat && self.haste_for(p).is_some_and(|n| a.cost.mv() + n <= self.mana_available(p))))
    }
    /// These are judged together with the attack.
    pub(crate) fn notes_now(&self, p: u8, a: Action) -> bool {
        match a {
            Action::Ability(id, k, _) => self.idx(id).is_some_and(|i| self.acts(&self.bf[i]).get(k as usize).is_some_and(|a| match a.fx.first() {
                Some(Fx::NoteDown) => self.haste_for(p) == Some(0),
                // haste for everybody
                Some(Fx::Pump { kw, .. }) => kw.0 & HASTE != 0 && self.bf.iter().any(|m| m.ctrl == p && m.noted.is_some() && m.sick),
                _ => false,
            })),
            Action::Equip(_, t) => self.idx(t).is_some_and(|i| self.bf[i].noted.is_some()),
            _ => false,
        }
    }
    /// Would double strike now kill a player that the damage alone doesn't?
    fn strike_kills(&self, p: u8) -> bool {
        self.opps(p).iter().any(|&q| {
            let n: i32 = self.bf.iter().filter(|m| m.ctrl == p && m.attacking == Some(q) && m.at == 0 && self.unblocked.contains(&m.id) && m.kw & DOUBLE == 0).map(|m| m.p.max(0)).sum();
            let l = self.pl[q as usize].life;
            n < l && 2 * n >= l
        })
    }
    /// The creature with a use for untapping now: one that attacked, a noted spell first.
    fn best_rouse(&self, p: u8) -> Option<usize> {
        (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.bf[i].types & CREATURE != 0 && self.targetable(i, p))
            .max_by_key(|&i| { let m = &self.bf[i]; (m.tapped && (!m.sick || m.kw & HASTE != 0) && m.kw & CANT_ATTACK == 0, m.noted.is_some(), m.p) })
    }

    // ---- effects
    fn more_combat(&mut self) {
        say!(self, "    an additional combat phase");
        if self.phase == Phase::Combat { self.extra_combat += 1 } else { self.more.insert(0, Phase::Combat) }
    }
    /// The copy of a noted card, cast without paying its mana cost.
    fn cast_noted(&mut self, p: u8, card: CardId) {
        if self.over || !self.pl[p as usize].alive || !self.castable_free(p, card) { return }
        if self.depth > 0 && !(self.chain && self.def(card).extra) {
            if self.tried >= if self.depth == 1 { NOTED_TRIES } else { NOTED_TRIES / 3 } { return }
            self.tried += 1;
        }
        let title = self.titled(p, || format!("Cast a copy of {} without paying its mana cost?", self.def(card).name));
        // (a trial inside a trial, or one that only another combat would show: always)
        let sure = self.depth >= 2 || self.def(card).extra;
        let k = self.ask_by(p, &title, Some(card), 2, |_, k| yes_no(k), |g| if sure { 0 } else { g.try_each(p, 2, |g, k| if k == 0 { g.cast_free(p, card, p, After::Nowhere, false, false) }) });
        if k > 0 { return }
        let depth = self.depth;
        if depth > 0 { self.depth = depth.max(2) }
        self.cast_free(p, card, p, After::Nowhere, false, false);
        self.depth = depth;
    }
    /// Takes these cards (and whose graveyard they are in) onto the battlefield under p's control, all together.
    fn raise(&mut self, p: u8, cards: Vec<(CardId, u8)>) {
        for (card, q) in cards {
            say!(self, "    {} from {}'s graveyard", self.def(card).name, self.name(q));
            self.place = Some(Place::Graveyard);
            self.enter(card, q, p, 0, false, false, None);
        }
    }
    fn take_dead(&mut self, q: u8, card: CardId) {
        let gy = &mut self.pl[q as usize].gy;
        if let Some(k) = gy.iter().rposition(|&x| x == card) { gy.remove(k); }
    }
    /// Exiles cards from the top of q's library until a nonland card. The lands stay in exile.
    pub(super) fn exile_to_spell(&mut self, q: u8) -> Option<CardId> {
        while let Some(k) = self.pop_top(q) {
            say!(self, "    {} exiles {}", self.name(q), self.def(k).name);
            if self.def(k).types & LAND == 0 { return Some(k) }
            self.pl[q as usize].gone.push(k);
        }
        None
    }
    pub(super) fn apply_magar(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::NoteDown => {
                let gy = self.pl[me as usize].gy.clone();
                let ok = |g: &Game, k: CardId| g.def(k).types & (INSTANT | SORCERY) != 0;
                let best = |g: &Game| (0..gy.len()).filter(|&j| ok(g, gy[j])).map(|j| (g.note_value(me, gy[j]), j)).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1);
                let Some(j) = self.choose_seen(me, "Note the name of which instant or sorcery card? (it becomes a 3/3 creature)", Some(c.src.card), false, &gy, ok, best) else { return };
                let card = gy[j];
                self.take_dead(me, card);
                say!(self, "    notes {}: it is a 3/3 creature", self.def(card).name);
                self.face_down = Some(card);
                self.place = Some(Place::Graveyard);
                let id = self.enter(self.db.index[NOTED], me, me, 0, false, false, None);
                if let Some(i) = self.idx(id) { self.bf[i].noted = Some(card) }
            }
            Fx::CastNoted => if let Some(k) = c.src.noted { self.cast_noted(me, k) },
            Fx::Onslaught => {
                let k = if c.x >= 1 { 2 } else {
                    self.ask_by(me, "Choose one", Some(c.src.card), 2, |_, k| Pick::Text(["Creatures you control gain double strike until end of turn", "Untap all creatures you control and get an additional combat phase"][k].into()), |g| !g.strike_kills(me) as usize)
                };
                let mine = |m: &&mut Perm| m.ctrl == me && m.types & CREATURE != 0;
                if k != 1 {
                    say!(self, "    double strike");
                    for m in self.bf.iter_mut().filter(mine) { m.tkw |= DOUBLE }
                }
                if k != 0 {
                    for m in self.bf.iter_mut().filter(mine) { m.wake() }
                    self.more_combat();
                }
            }
            Fx::Rouse => {
                let all = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].types & CREATURE != 0 && g.targetable(i, me)).collect::<Vec<_>>();
                let Some(i) = self.choose_perm(me, "Untap which creature?", Some(c.src.card), false, all, |g| g.best_rouse(me)) else { return };
                self.bf[i].wake();
                say!(self, "    untaps {}", self.def(self.bf[i].card).name);
                self.more_combat();
            }
            Fx::HarvestGraves { mill } => {
                let all: Vec<u8> = [me].into_iter().chain(self.opps(me)).filter(|&q| self.pl[q as usize].alive).collect();
                for &q in &all { for _ in 0..*mill { if let Some(k) = self.pop_top(q) { self.to_gy(q, k) } } }
                let mut got = vec![];
                for &q in &all {
                    let mut of: Vec<CardId> = self.pl[q as usize].gy.iter().copied().filter(|&k| self.def(k).types & (CREATURE | PLANESWALKER) != 0).collect();
                    of.sort_by_key(|&k| (-self.def(k).mv, k));
                    of.dedup();
                    if of.is_empty() { continue }
                    if !self.is_human(me) { of.truncate(if self.depth > 0 { 1 } else { 5 }) }
                    let title = self.titled(me, || format!("Put which card from {} graveyard onto the battlefield?", if q == me { "your".into() } else { format!("{}'s", self.name(q)) }));
                    let k = self.ask_each(me, &title, Some(c.src.card), of.len(), |_, k| Pick::Card(of[k]), |g, k| { g.take_dead(q, of[k]); g.raise(me, vec![(of[k], q)]) });
                    self.take_dead(q, of[k]);
                    got.push((of[k], q));
                }
                self.raise(me, got);
            }
            Fx::RaiseEverything { f } => {
                let mut got = vec![];
                for q in 0..self.pl.len() as u8 {
                    if !self.pl[q as usize].alive { continue }
                    let gy = std::mem::take(&mut self.pl[q as usize].gy);
                    let (back, rest): (Vec<CardId>, Vec<CardId>) = gy.into_iter().partition(|&k| self.fits(f, &self.card_view(k, q), me, 0));
                    self.pl[q as usize].gy = rest;
                    got.extend(back.into_iter().map(|k| (k, q)));
                }
                self.raise(me, got);
            }
            Fx::FaceVillainy { n } => for q in self.opps(me) {
                if self.over || !self.pl[me as usize].alive { return }
                if !self.pl[q as usize].alive { continue }
                let show = |_: &Game, k: usize| Pick::Text(if k == 0 { "Exile cards until a nonland card, which may be cast for free".into() } else { format!("Exile your top {n} cards and take damage equal to their total mana value") });
                // nobody knows the cards: what they are on average, against what a free spell is worth
                let hint = |g: &Game| {
                    let cards = &g.deck(q).cards;
                    let dmg = cards.iter().map(|&k| g.def(k).mv).sum::<i32>() * n / cards.len().max(1) as i32;
                    let l = g.pl[q as usize].life;
                    let lost = 3.0 * ((l.max(0) as f32).sqrt() - ((l - dmg).max(0) as f32).sqrt());
                    (l > 2 * dmg && lost < 3.0) as usize
                };
                let k = self.ask_by(q, "You choose one", Some(c.src.card), 2, show, hint);
                if k == 0 {
                    if let Some(card) = self.exile_to_spell(q) {
                        let mut one = vec![(card, q)];
                        self.cast_one(me, &mut one, 99, After::Graveyard);
                        for (k, q) in one { self.pl[q as usize].gone.push(k) }
                    }
                } else {
                    let mut sum = 0;
                    for _ in 0..*n {
                        let Some(k) = self.pop_top(q) else { break };
                        say!(self, "    {} exiles {}", self.name(q), self.def(k).name);
                        sum += self.def(k).mv;
                        self.pl[q as usize].gone.push(k);
                    }
                    say!(self, "    {sum} damage to {}", self.name(q));
                    self.dmg_player(q, sum, &c.src, false);
                }
                self.settle();
            },
            Fx::CastTheirTops => {
                let mut found = vec![];
                for q in self.opps(me) { if let Some(k) = self.exile_to_spell(q) { found.push((k, q)) } }
                while !self.over && self.cast_one(me, &mut found, 99, After::Graveyard) { self.settle() }
                for (k, q) in found { self.pl[q as usize].gone.push(k) }
            }
            Fx::MayGive { sac, then } => {
                let give = self.victims(me, sac);
                let hand = !self.pl[me as usize].hand.is_empty();
                let mut opts = vec![0];
                if hand { opts.push(1) }
                if !give.is_empty() { opts.push(2) }
                let src = c.src;
                let go = |g: &mut Game, k: usize| {
                    let did = match opts[k] {
                        1 => g.discard_worst(me).is_some(),
                        2 => {
                            let v = g.choose_perms(me, "Sacrifice which #?", Some(src.card), |_| give.clone(), 1, 1, |_| give[..1].to_vec());
                            v.first().and_then(|&id| g.idx(id)).map(|i| { say!(g, "    sacrifices {}", g.def(g.bf[i].card).name); g.leave(i, How::Sacrifice) }).is_some()
                        }
                        _ => false,
                    };
                    if did { let mut c = g.ctx(me, src); g.run(then, &mut c) }
                };
                let title = self.titled(me, || format!("Give up something for: {}?", self.words(then)));
                let k = self.ask_each(me, &title, Some(c.src.card), opts.len(), |_, k| Pick::Text(["No", "Discard a card", "Sacrifice a permanent"][opts[k]].into()), go);
                go(self, k);
            }
            Fx::LookKeep { n } => {
                let seen: Vec<CardId> = (0..*n).filter_map(|_| self.pop_top(me)).collect();
                if seen.is_empty() { return }
                let go = |g: &mut Game, k: usize| for (j, &card) in seen.iter().enumerate() { if j == k { g.pl[me as usize].hand.push(card) } else { g.to_gy(me, card) } };
                let k = self.ask_each(me, "Put which of these cards into your hand? (the rest go to the graveyard)", Some(c.src.card), seen.len(), |_, k| Pick::Card(seen[k]), go);
                if self.log.is_some() { say!(self, "    {} to hand, into the graveyard: {}", self.def(seen[k]).name, self.names(&seen.iter().enumerate().filter(|x| x.0 != k).map(|x| *x.1).collect::<Vec<_>>())) }
                go(self, k);
            }
            Fx::Bury { f } => {
                let all = self.found(me, f);
                self.bury_one(me, &all, c.src.card);
                self.shuffle_library(me);
            }
            Fx::PartCards => {
                let all = self.found(me, &Filter::default());
                self.bury_one(me, &all, c.src.card);
                let all = self.found(me, &Filter::default());
                if let Some(k) = self.choose_card(me, "Put which card from your library into your hand?", Some(c.src.card), false, &all, |g| g.pick_card(me, &all).map(|x| x.0)) {
                    say!(self, "    {} to hand", self.def(all[k]).name);
                    self.take_out(me, all[k]);
                    self.pl[me as usize].hand.push(all[k]);
                }
                self.shuffle_library(me);
            }
            Fx::SacrificeStrongest => {
                let mut gone = vec![];
                for q in self.opps(me) {
                    let ties = |g: &Game| {
                        let v: Vec<usize> = (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == q && g.bf[i].types & CREATURE != 0).collect();
                        let most = v.iter().map(|&i| g.bf[i].p).max();
                        v.into_iter().filter(|&i| Some(g.bf[i].p) == most && g.sacrificable(i)).collect::<Vec<_>>()
                    };
                    if let Some(i) = self.choose_perm(q, "Sacrifice which creature?", Some(c.src.card), false, ties, |g| ties(g).into_iter().min_by(|&a, &b| g.creature_value(a).total_cmp(&g.creature_value(b)))) { gone.push(self.bf[i].id) }
                }
                self.leave_together(&gone, How::Sacrifice);
            }
            Fx::DiscardOrBleed { n, times } => for _ in 0..*times {
                for q in self.opps(me) {
                    let hand = !self.pl[q as usize].hand.is_empty();
                    if hand && self.choose_may(q, &format!("Discard a card? (else you lose {n} life)"), Some(c.src.card), |g| if g.depth > 0 { let l = g.pl[q as usize].life; l <= *n || crate::pilot::life_value(l) - crate::pilot::life_value(l - n) >= Game::blind_loss(1, g.pl[q as usize].hand.len()) } else { !g.rather_life(q, *n) }) { self.discard(q, 1); } else { self.lose_life(q, *n) }
                }
            },
            Fx::SyphonHands => {
                let all = self.opps(me);
                let n = self.discard_all(&all, 1);
                self.draw(me, n);
            }
            Fx::SwipeFrom { f } => {
                let q = c.that;
                let all = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == q && g.targetable(i, me) && g.fits_at(f, i, me, c.src.id)).collect::<Vec<_>>();
                if let Some(i) = self.choose_perm(me, "Gain control of which #?", Some(c.src.card), false, all, |g| all(g).into_iter().max_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)))).and_then(|i| self.aim_theft(i, me, false)) { self.take_control(i, me) }
            }
            Fx::ChooseTwo { of } => {
                let pairs: Vec<(usize, usize)> = (0..of.len()).flat_map(|a| (a + 1..of.len()).map(move |b| (a, b))).collect();
                let cx = &*c;
                let go = |g: &mut Game, k: usize| for j in [pairs[k].0, pairs[k].1] { g.run(&of[j], &mut Game::again(cx)) };
                let k = if self.is_human(me) {
                    let dead = self.dead_modes(me, of, c);
                    let mut on: Vec<usize> = (0..of.len()).filter(|k| dead >> k & 1 == 0).collect();
                    // (one with a target at least: two there have to be)
                    if on.len() < 2 { on = (0..of.len()).collect() }
                    let names = self.mode_names(c.src.card, of);
                    let o: Vec<Pick> = on.iter().map(|&k| Pick::Text(names[k].clone())).collect();
                    let v = self.choose_some(me, "Choose two", Some(c.src.card), &o, 2, 2, |g| {
                        let k = g.try_each(me, pairs.len(), &go);
                        let at = |m: usize| on.iter().position(|&x| x == m);
                        match (at(pairs[k].0), at(pairs[k].1)) { (Some(a), Some(b)) => vec![a, b], _ => vec![0, 1] }
                    });
                    let mut v: Vec<usize> = v.into_iter().map(|k| on[k]).collect();
                    v.sort();
                    pairs.iter().position(|p| v == [p.0, p.1]).unwrap_or(0)
                } else { self.try_each(me, pairs.len(), &go) };
                go(self, k);
            }
            _ => unreachable!(),
        }
    }
    /// One of these cards from the library into the graveyard: the pilot plays its next turns out with the likeliest.
    fn bury_one(&mut self, p: u8, all: &[CardId], about: CardId) {
        if all.is_empty() { return }
        let go = |g: &mut Game, k: usize| { g.take_out(p, all[k]); g.shuffle_library(p); g.to_gy(p, all[k]) };
        let quick = |g: &Game, k: usize| g.burial(p, all[k]);
        let k = if self.is_human(p) { self.choose_card(p, "Put which card from your library into your graveyard?", Some(about), false, all, |g| Some(g.quickest(all.len(), &quick))).unwrap_or(0) } else { self.far_choice(p, all.len(), &quick, &go) };
        say!(self, "    {} into the graveyard", self.def(all[k]).name);
        self.take_out(p, all[k]);
        self.to_gy(p, all[k]);
    }
}
