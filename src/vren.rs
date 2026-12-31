//! Vren, the Relentless: creatures that are exiled under opponents' control and the Rats that come of it, void counters, creatures
//! and artifacts without abilities, ninjutsu, disturb, a chosen number, countermagic with suspend. A child module of game.rs.
use super::*;
use crate::say;
use std::cmp::Reverse;

/// `exiled_instead`: with a void counter on it.
pub(super) const VOID: u8 = 98;
/// `Playable::by`: it goes back to the cards with a void counter if it isn't played.
pub const VOIDED: u32 = 1 << 28;
/// What Rats that are still to come are worth, next to those that are there.
const RATS: f32 = 0.2;
/// A 2/2 token in an opponent's hands.
const BODY: f32 = 2.8;
/// What it costs to remove a creature before Vren is there (measured: 4 against 0, +1.7 +- 1.7 points).
const HOLD: f32 = 4.0;

/// The others give up next to nothing: the least valuable creature of each, together.
const LITTLE: f32 = 6.0;
/// Creatures without abilities for a turn: what that must gain besides the card for the pilot to do it, and for a person to be asked.
pub(super) const DRESS: f32 = 2.0;
const DRESS_ASKS: f32 = 1.0;
/// Talion's number.
const TWO: i32 = 2;
/// What a creature that lurks must change in a fight.
const AMBUSH: f32 = 0.5;
/// What each opponent loses when the Ring-bearer connects (the Ring's fourth ability).
pub(crate) const RING_LOSS: i32 = 3;
/// What a spell that a player can't cast for a turn is worth, and how many of them count.
const MISSED_SPELL: f32 = 3.0;
const SPELLS: f32 = 2.0;
/// The last cards of a library with Curiosity Crafter there.
const LAST: [f32; 4] = [40.0, 20.0, 10.0, 5.0];
/// The Ring-bearer, by how often the Ring has tempted its controller.
const RING: [f32; 5] = [0.0, 0.4, 1.2, 1.7, 2.7];

impl Game {
    // ---- creatures that are exiled
    /// How many places after the active player q's turn comes.
    fn place_of(&self, q: u8) -> u8 { let n = self.pl.len() as u8; (q + n - self.active) % n }
    /// Creatures that were exiled this turn while opponents of p controlled them. In the end step those don't count that only leave by a
    /// trigger of this step which resolves after p's own (603.3b: the active player's first on the stack, so last to resolve).
    pub fn vanished(&self, p: u8) -> i32 {
        (0..self.pl.len() as u8).filter(|&q| q != p).map(|q| self.vanish[q as usize] - if self.place_of(q) < self.place_of(p) { self.leaving[q as usize] } else { 0 }).sum()
    }
    pub(super) fn creature_exiled(&mut self, q: u8) {
        self.vanish[q as usize] += 1;
        if self.leaves_late { self.leaving[q as usize] += 1 }
    }
    /// What replaces this permanent's way to the graveyard: exiled (`NOBODY`), exiled with a void counter (`VOID`). If both apply its
    /// controller chooses, and takes the way that leaves nothing for the Voidwalker.
    pub(super) fn exiled_by_vren(&self, v: &View) -> Option<u8> {
        if !self.any.vren { return None }
        let i = self.idx(v.id)?;
        if self.def(v.card).r.no_grave { return Some(NOBODY) }
        if v.types & CREATURE != 0 && self.bf.iter().any(|m| m.ctrl != v.ctrl && !m.blank && self.def(m.card).r.exile_theirs) { return Some(NOBODY) }
        // --- named
        if !v.token && self.any.named && self.devourer(self.bf[i].owner, v.ctrl).is_some() { return Some(VOID) }
        // --- names4
        if !v.token && self.leylined(self.bf[i].owner) { return Some(NOBODY) }
        (!v.token && self.voids(self.bf[i].owner)).then_some(VOID)
    }
    /// `exiled_instead` for a permanent that is on its way: a creature that goes the way of Head of the Hunt leaves a Wolf.
    pub(super) fn fate(&mut self, v: &View) -> Option<u8> {
        // --- events
        if self.any.events && self.falls_aside(v) { return Some(NOBODY) }
        let way = self.exiled_instead(v);
        if self.any.vren && self.goes_to_head(v, way) { Some(NOBODY) } else { way }
    }
    /// Head of the Hunt: does it exile this creature, that would die? Only one effect can replace that, and the creature's controller chooses
    /// (616.1). `way`: what else would (`exiled_instead`). With a plain exile (Vren) there is no Wolf, and that is what everybody
    /// takes; between a void counter or Kalitas's Zombie and a Wolf it is a question.
    pub(super) fn goes_to_head(&mut self, v: &View, way: Option<u8>) -> bool {
        if way == Some(NOBODY) || v.types & CREATURE == 0 { return false }
        let mut heads: Vec<View> = vec![];
        for i in 0..self.bf.len() {
            let m = &self.bf[i];
            if m.ctrl != v.ctrl && !m.blank && self.def(m.card).r.hunts && !heads.iter().any(|h| h.ctrl == m.ctrl) { heads.push(self.view(i)) }
        }
        if heads.is_empty() { return false }
        let n = heads.len() + way.is_some() as usize;
        let show = |g: &Game, k: usize| Pick::Text(match heads.get(k) {
            Some(h) => format!("It is exiled, {} creates a 2/2 Wolf", g.name(h.ctrl)),
            None if way == Some(VOID) => "It is exiled with a void counter".into(),
            None => format!("It is exiled, {} creates a 2/2 Zombie", g.name(way.unwrap())),
        });
        let k = self.ask_by(v.ctrl, "Which effect exiles it?", Some(v.card), n, show, |g| {
            let w = g.weights(v.ctrl);
            let harm = |k: usize| match heads.get(k) {
                Some(h) => BODY * w[h.ctrl as usize],
                None if way == Some(VOID) => g.void_harm(v, &w),
                None => BODY * w[way.unwrap() as usize],
            };
            (0..n).min_by(|&a, &b| harm(a).total_cmp(&harm(b))).unwrap_or(0)
        });
        let Some(&h) = heads.get(k) else { return false };
        let idx = self.def(h.card).r.trig.iter().position(|t| t.on == Ev::Hunted).unwrap_or(0) as u8;
        self.queue.push(Pending { src: h, ctrl: h.ctrl, idx, it: *v, that: v.ctrl, n: 0, x: 0 });
        true
    }
    /// What a void counter on this card gives those who can play it: what it is more than the best card they could play already.
    fn void_harm(&self, v: &View, w: &[f32; 4]) -> f32 {
        if v.commander { return 0.0 }
        self.opps(v.ctrl).into_iter().filter(|&q| self.has(q, |r| r.void)).map(|q| {
            let best = self.void_cards(q).iter().map(|&(c, _)| self.def(c)).filter(|d| d.types & LAND == 0).map(|d| d.mv).max().unwrap_or(0);
            0.35 * (v.mv.min(9) - best.min(9)).max(0) as f32 * w[q as usize]
        }).fold(0.0, f32::max)
    }

    // ---- no noncreature spells
    pub(super) fn no_spell(&self, p: u8, card: CardId) -> bool { self.pl[p as usize].hushed != 0 && self.def(card).types & CREATURE == 0 }
    /// Hope of Ghirapur: the players it dealt combat damage this turn that p may target.
    pub(super) fn silenced_by(&self, p: u8, id: u32) -> Vec<u8> {
        let hit = self.idx(id).map_or(0, |i| self.bf[i].hit);
        self.opps(p).into_iter().filter(|&q| hit >> q & 1 == 1 && !self.veiled(q)).collect()
    }
    /// What q will miss without noncreature spells for a turn, from what everybody knows: how many cards are in hand, and which cards of the
    /// deck nobody has seen yet.
    fn quiet(&self, q: u8) -> f32 {
        let s = &self.pl[q as usize];
        let mut seen: Vec<CardId> = self.bf.iter().filter(|m| m.owner == q).map(|m| m.real()).chain(s.gy.iter().copied()).chain(s.gone.iter().copied()).chain(s.void.iter().copied()).collect();
        let mana = self.lands(q) + 2;
        let (mut all, mut sum) = (0, 0.0);
        for &c in &self.deck(q).cards {
            if let Some(k) = seen.iter().position(|&x| x == c) { seen.swap_remove(k); continue }
            all += 1;
            let d = self.def(c);
            if d.types & (CREATURE | LAND) != 0 { continue }
            sum += if d.types & INSTANT != 0 { 1.3 } else { 1.0 } * if d.mv <= mana { 1.0 } else { 0.3 };
        }
        // (the card for the turn as well)
        MISSED_SPELL * ((s.hand.len() + 1) as f32 * sum / all.max(1) as f32).min(SPELLS)
    }
    /// The one of these players who should be silent, and what that is worth to p.
    fn best_silence(&self, of: &[u8], w: &[f32; 4]) -> Option<(u8, f32)> {
        of.iter().filter(|&&q| self.pl[q as usize].hushed == 0).map(|&q| (q, w[q as usize] * self.quiet(q))).max_by(|a, b| a.1.total_cmp(&b.1))
    }
    /// For `score`: opponents who are silent, and those that Hope of Ghirapur can still silence this turn.
    pub(crate) fn silence_worth(&self, p: u8, w: &[f32; 4]) -> f32 {
        let mut v = 0.0;
        for q in self.opps(p) { if self.pl[q as usize].hushed != 0 { v += w[q as usize] * self.quiet(q) } }
        if self.active != p { return v }
        for (i, m) in self.bf.iter().enumerate() {
            if m.ctrl != p || m.hit == 0 || m.blank || !self.def(m.card).r.act.iter().any(|a| matches!(a.fx.first(), Some(Fx::Silence))) { continue }
            if let Some(b) = self.best_silence(&self.silenced_by(p, m.id), w) { v += 0.9 * (b.1 - self.creature_value(i)).max(0.0) }
        }
        v
    }
    /// The second main phase begins: nobody answers better than somebody who can't, so this comes first, if it is worth the creature.
    pub(crate) fn silence_first(&self, p: u8) -> Option<Action> {
        if !self.any.vren || self.active != p || self.phase != Phase::Main2 { return None }
        for (i, m) in self.bf.iter().enumerate() {
            if m.ctrl != p || m.hit == 0 || m.blank { continue }
            let Some(k) = self.def(m.card).r.act.iter().position(|a| matches!(a.fx.first(), Some(Fx::Silence))) else { continue };
            let a = Action::Ability(m.id, k as u8, 0);
            if !self.legal(p, a) { continue }
            if self.best_silence(&self.silenced_by(p, m.id), &self.weights(p)).is_some_and(|b| b.1 > self.creature_value(i)) { return Some(a) }
        }
        None
    }

    // ---- the Ring
    pub(super) fn is_legend(&self, m: &Perm) -> bool { self.def(m.card).legendary || m.ring.is_some() || m.noble }
    /// The colours of p's legendary creatures.
    pub(super) fn legend_colours(&self, p: u8) -> u8 {
        (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.bf[i].types & CREATURE != 0).map(|i| self.view(i)).filter(|v| v.legendary).fold(0, |k, v| k | v.colors) & 31
    }
    /// `refresh`: a Ring-bearer that another player controls is none any more, and it isn't an ability of the creature that it is hard to block.
    pub(super) fn show_bearer(&mut self) {
        for m in &mut self.bf {
            if m.ring.is_some_and(|q| q != m.ctrl) { m.ring = None }
            if m.ring.is_some() && m.types & CREATURE != 0 { m.kw |= BEARER }
        }
    }
    /// b has greater power than the Ring-bearer a.
    pub(crate) fn too_big(&self, b: &Perm, a: &Perm) -> bool { a.kw & BEARER != 0 && b.p > a.p }
    fn bear(&mut self, p: u8, id: u32) {
        for m in &mut self.bf { if m.ring == Some(p) { m.ring = None } }
        if let Some(i) = self.idx(id) { self.bf[i].ring = Some(p) }
        self.refresh();
    }
    /// The Ring's triggers: its controller's Ring-bearer (v) attacks, becomes blocked by the creature n, or connects.
    pub(super) fn ring_event(&mut self, v: &View, ev: Ev, that: u8, n: i32) {
        let p = v.ctrl;
        let need = match ev { Ev::AttackSelf => 2, Ev::Blocked => 3, _ => 4 };
        if self.pl[p as usize].ring < need || !self.idx(v.id).is_some_and(|i| self.bf[i].ring == Some(p)) { return }
        let card = self.db.index["The Ring"];
        let Some(k) = self.def(card).r.trig.iter().position(|t| t.on == ev) else { return };
        self.queue.push(Pending { src: self.card_view(card, p), ctrl: p, idx: k as u8, it: *v, that, n, x: 0 });
    }
    /// End of combat: those that blocked the Ring-bearer are sacrificed.
    pub(super) fn ring_blockers(&mut self) {
        let ids: Vec<u32> = self.bf.iter().filter(|m| m.fated).map(|m| m.id).collect();
        for m in &mut self.bf { m.fated = false }
        if !ids.is_empty() { self.go_together(&ids, How::Sacrifice, false) }
    }
    /// The Ring and its bearer, for `own`: a creature that somebody can block is worth less as one.
    fn ring_value(&self, p: u8) -> f32 {
        let all = RING[self.pl[p as usize].ring.min(4) as usize];
        let Some(m) = self.bf.iter().find(|m| m.ring == Some(p) && m.types & CREATURE != 0) else { return 0.4 * all };
        if m.kw & CANT_ATTACK != 0 { return 0.4 * all }
        let o = self.opps(p);
        let open = o.iter().filter(|&&q| !self.bf.iter().any(|b| b.ctrl == q && self.may_block(b, m))).count();
        all * (0.6 + 0.4 * open as f32 / o.len().max(1) as f32)
    }
    /// Cards that would go to q's graveyard are exiled with a void counter.
    pub(super) fn voids(&self, q: u8) -> bool {
        self.any.vren && self.bf.iter().any(|m| m.ctrl != q && !m.blank && self.def(m.card).r.void)
    }
    /// The card has just been exiled with `VOID` for a reason.
    pub(super) fn into_void(&mut self, q: u8, card: CardId) {
        // --- named
        if self.any.named { if let Some((p, id)) = self.devourer(q, q) { return self.devour_card(p, id, q, card) } }
        let q = &mut self.pl[q as usize];
        if let Some(k) = q.gone.iter().rposition(|&c| c == card) { q.gone.remove(k); q.void.push(card) }
    }
    /// The Rats that the next end step brings, for `own`: each of them and each Rat there is now is bigger for every new one.
    fn rats_due(&self, p: u8) -> f32 {
        if self.rung || self.bare || self.turn == 0 { return 0.0 }
        let vren = self.bf.iter().filter(|m| m.ctrl == p && !m.blank && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::AnyEnd && matches!(t.fx.first(), Some(Fx::Token { n: Num::Vanished, .. })))).count() as i32;
        if vren == 0 { return 0.0 }
        let n = self.vanished(p) * vren;
        if n <= 0 { return 0.0 }
        let (rats, small) = self.rats(p);
        RATS * 1.4 * (n * (rats + n) + small * n) as f32
    }
    /// p's Rats, and how many of them grow with the others.
    pub(crate) fn rats(&self, p: u8) -> (i32, i32) {
        let (rat, small) = (self.db.sub_bit("Rat"), self.db.index["Vren's Rat 1/1"]);
        let mine = || self.bf.iter().filter(|m| m.ctrl == p && m.types & CREATURE != 0);
        (mine().filter(|m| m.subs & rat != 0).count() as i32, mine().filter(|m| m.card == small && !m.blank).count() as i32)
    }
    /// What losing permanent i costs besides itself: the Rats that count it are smaller.
    pub(crate) fn kin_loss(&self, i: usize) -> f32 {
        if !self.any.vren { return 0.0 }
        let m = &self.bf[i];
        if m.types & CREATURE == 0 || m.subs & self.db.sub_bit("Rat") == 0 { return 0.0 }
        let small = self.rats(m.ctrl).1 - (m.card == self.db.index["Vren's Rat 1/1"]) as i32;
        1.4 * small.max(0) as f32
    }
    pub(crate) fn vren_value(&self, p: u8) -> f32 {
        let mut v = self.rats_due(p);
        // the best card that waits for the Voidwalker
        if self.has(p, |r| r.void) {
            let best = self.void_cards(p).iter().map(|&(c, _)| self.def(c)).filter(|d| d.types & LAND == 0).map(|d| d.mv).max().unwrap_or(0);
            let best = self.opps(p).into_iter().map(|q| self.likely(q, self.pl[q as usize].voided)).fold(best, i32::max);
            v += 0.35 * best.min(9) as f32;
        }
        if self.pl[p as usize].ring > 0 { v += self.ring_value(p) }
        // Curiosity Crafter draws for every token that connects, like it or not: no attack may empty the library
        let left = self.pl[p as usize].library.len();
        if left < LAST.len() && self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::Hit && matches!(t.fx.first(), Some(Fx::Draw { .. })))) { v -= LAST[left] }
        v
    }

    /// On a copy: this card was in the library and another one in the hand. What the hand is worth to the others stays as it was.
    fn trade_in(&mut self, q: u8, card: CardId) {
        let was = self.own(q);
        let h = &mut self.pl[q as usize];
        let (Some(at), Some(top)) = (h.hand.iter().position(|&c| c == card), h.library.pop()) else { return };
        h.hand[at] = top;
        h.library.push(card);
        *self.pl[q as usize].masked.get_or_insert(0.0) += self.own(q) - was;
    }
    /// The highest mana value to be expected among n cards of q that nobody has seen.
    fn likely(&self, q: u8, n: usize) -> i32 {
        if n == 0 { return 0 }
        let mut v: Vec<i32> = self.deck(q).cards.iter().map(|&k| self.def(k)).map(|d| if d.types & LAND != 0 { 0 } else { d.mv }).collect();
        v.sort_by_key(|&k| Reverse(k));
        v.get(v.len() / (n + 1)).copied().unwrap_or(0)
    }

    // ---- what permanents lose or become
    /// `refresh`: does something take all abilities from this permanent? (`types` without that)
    pub(super) fn numbed(&self, i: usize, types: u8) -> bool {
        let m = &self.bf[i];
        m.numb.is_some() || self.bare && (types & CREATURE != 0 || m.borg || m.lizard)
    }
    /// Keywords that others gave the creatures without abilities are gone as well; what restricts them isn't an ability.
    pub(super) fn strip_kws(&mut self) {
        for m in self.bf.iter_mut().filter(|m| m.types & CREATURE != 0 && (m.numb.is_some() || self.bare)) { m.kw &= CANT_ATTACK | CANT_BLOCK }
    }
    /// Activated abilities of p's artifacts can't be activated.
    pub fn rodded(&self, p: u8) -> bool {
        self.rod() || self.any.vren && self.bf.iter().any(|m| m.ctrl != p && !m.blank && self.def(m.card).r.rods_theirs)
    }
    /// A trial with creatures that have no abilities for this turn only: what the board is without that.
    pub(crate) fn dressed(&self) -> Option<Game> {
        if !self.bare { return None }
        let mut g = self.shallow();
        g.queue.clear();
        g.rung = true;
        while let Some(i) = g.bf.iter().position(|m| self.def(m.card).r.strips) { g.bf.remove(i); }
        g.refresh();
        Some(g)
    }

    // ---- timing
    /// Does this creature make the others sacrifice as it enters?
    pub(crate) fn takes_tribute(&self, c: CardId) -> bool {
        let d = self.def(c);
        let foes = |s: &Sel| matches!(s, Sel::Players | Sel::Opps);
        d.types & CREATURE != 0 && d.r.trig.iter().any(|t| t.on == Ev::EnterSelf && t.fx.iter().any(|f| matches!(f, Fx::Plague) || matches!(f, Fx::Sacrifice { who, .. } if foes(who))))
    }
    /// A Vren of p's whose trigger counts at each end step.
    pub(crate) fn counts_rats(&self, p: u8) -> bool {
        self.any.vren && !self.bare && self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.trig.iter().any(|t| t.on == Ev::AnyEnd && matches!(t.fx.first(), Some(Fx::Token { n: Num::Vanished, .. }))))
    }
    /// Can p cast this in another player's turn (in the end step at the latest)?
    pub(crate) fn casts_late(&self, p: u8, c: CardId) -> bool {
        let d = self.def(c);
        !self.only_sorcery_timing(p) && (d.types & INSTANT != 0 || d.kw & FLASH != 0 || self.flashes_by(p, c) || self.has(p, |r| r.flash_end)
            || self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.give_flash.as_ref().is_some_and(|g| self.fits(g, &self.card_view(c, p), p, 0))))
    }
    /// A creature with flash that has nothing to do before its controller's next turn ("lurks" in the data): it waits in hand, for a fight or for the last end step.
    pub(crate) fn lurks(&self, p: u8, a: Action) -> bool {
        matches!(a, Action::Cast(f @ From::Hand(_), _) if self.from_card(p, f).is_some_and(|c| self.def(c).r.lurks))
    }
    /// In another player's fight, `now` is the position with this creature in it and `base` the one without it: what counts is only how much
    /// better that is than the same creature after the fight. So it comes to save life or a player, or to kill an attacker.
    pub(crate) fn ambushes(&self, q: u8, a: Action, now: f32, base: f32, blocks: Option<&[(u32, u8, Vec<u32>)]>, w: &[f32; 4]) -> f32 {
        let mut g = self.probe();
        g.fight_on(blocks);
        if g.over || !g.pl[q as usize].alive { return now }
        if g.legal(q, a) { g.act(q, a) }
        now - g.score(q, w) - AMBUSH + base
    }
    /// p's own turn, with Vren there: a creature that makes the others sacrifice, or what puts one onto the battlefield, can wait for one of their
    /// turns if they would give up next to nothing now.
    pub(crate) fn tribute_waits(&self, p: u8, a: Action) -> bool {
        if !self.any.vren || self.active != p || self.depth > 0 { return false }
        let ours = match a {
            Action::Cast(f, _) => self.from_card(p, f).is_some_and(|c| self.takes_tribute(c) && self.casts_late(p, c)),
            Action::Ability(id, k, _) => self.idx(id).is_some_and(|i| matches!(self.act_at(i, k).and_then(|a| a.fx.first()), Some(Fx::Vial { .. }))
                && self.pl[p as usize].hand.iter().any(|&c| self.def(c).mv == self.bf[i].charge && self.takes_tribute(c))),
            _ => false,
        };
        if !ours || !self.counts_rats(p) || self.in_danger(p) { return false }
        let least = |q: u8| (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.bf[i].types & CREATURE != 0).map(|i| self.perm_value(i)).min_by(f32::total_cmp).unwrap_or(0.0);
        self.opps(p).into_iter().map(least).sum::<f32>() <= LITTLE
    }

    // ---- creatures without abilities for a turn
    /// The card that takes them, if q can cast it now.
    pub(crate) fn dress(&self, q: u8) -> Option<Action> {
        if !self.any.vren || self.bare || !self.pl[q as usize].alive || self.split_second() || self.only_sorcery_timing(q) { return None }
        let k = self.pl[q as usize].hand.iter().position(|&c| self.def(c).r.strips)?;
        Some(Action::Cast(From::Hand(k), 0)).filter(|&a| self.legal(q, a))
    }
    /// What it gains q, besides the card it draws, if it comes before `then` and not at all. (The mean of three trials: cards are drawn in them.)
    pub(super) fn dress_gain(&self, q: u8, a: Action, then: &dyn Fn(&mut Game)) -> f32 {
        let w = self.weights(q);
        let once = |k: u64| {
            let mut now = self.probe();
            now.rng.0 ^= k;
            let mut o = now.shallow();
            now.act(q, a);
            now.settle();
            let card = (now.score(q, &w) - self.score(q, &w)).max(0.0);
            if !now.over { then(&mut now); now.settle() }
            then(&mut o);
            o.settle();
            now.score(q, &w) - o.score(q, &w) - card
        };
        let first = once(0);
        if first < DRESS_ASKS { first } else { (first + once(0x9E37_79B9) + once(0x7F4A_7C15)) / 3.0 }
    }
    /// The combat of the active player from its beginning.
    fn whole_combat(&mut self) {
        self.phase = Phase::Combat;
        let v = self.card_view(self.deck(self.active).commander, self.active);
        self.emit(Ev::Combat, v, self.active);
        self.settle();
        self.attack_now();
    }
    /// Before an opponent's combat begins: triggers of its beginning and of the attack haven't happened yet.
    pub(super) fn dress_before_combat(&mut self) {
        if self.depth > 0 { return }
        for q in self.opps(self.active) {
            if self.over { return }
            let Some(a) = self.dress(q) else { continue };
            let now = self.dress_gain(q, a, &|g| g.whole_combat());
            if now < DRESS_ASKS { continue }
            // (once the attackers are declared they can't stay at home any more: before that only if it does more)
            let w = self.weights(q);
            let after = |now: bool| { let mut g = self.probe(); if now { g.act(q, a); g.settle() } else { g.dresser = Some(q) } g.whole_combat(); g.settle(); g.score(q, &w) };
            let want = now >= DRESS && after(true) > after(false) - 0.5;
            let title = self.titled(q, || format!("Before the combat of {}'s turn", self.name(self.active)));
            if !self.dresses(q, a, &title, None, want) { continue }
            say!(self, " {} before combat:", self.name(q));
            self.act(q, a);
            self.settle();
        }
    }
    /// The pilot does what it wants, a person is asked.
    fn dresses(&mut self, q: u8, a: Action, title: &str, about: Option<CardId>, want: bool) -> bool {
        if !self.is_human(q) { return want }
        self.human_answer(q, title, about, false, |_| vec![a], |_, _| if want { a } else { Action::Pass }).is_some() && !self.over
    }
    /// With the attackers declared: triggers of combat damage, keywords and sizes.
    pub(crate) fn dress_in_fight(&self, q: u8, blocks: Option<&[(u32, u8, Vec<u32>)]>) -> Option<Action> {
        if self.depth > 0 || self.over || q == self.active || !self.bf.iter().any(|m| m.attacking.is_some()) { return None }
        let a = self.dress(q)?;
        (self.dress_gain(q, a, &|g| g.fight_on(blocks)) >= DRESS).then_some(a)
    }
    /// In response to p's permanent spell: what would trigger as it enters.
    pub(super) fn dress_for_spell(&mut self, p: u8, card: CardId, x: i32) {
        if self.depth > 0 || self.active != p || self.def(card).types & PERMANENT == 0 { return }
        for q in self.opps(p) {
            if self.over { return }
            let Some(a) = self.dress(q) else { continue };
            // (an Aura has its target by now)
            let on = self.stack.last().and_then(|s| s.target).or_else(|| self.def(card).r.equip.as_ref().filter(|e| e.aura.is_some()).and_then(|e| self.pick_aura_target(p, e, 0)).map(|i| self.bf[i].id));
            let v = self.dress_gain(q, a, &|g| { g.aura_to = on; g.resolve_spell_inner(p, card, x, false) });
            if v < DRESS_ASKS { continue }
            let title = if self.is_human(q) { self.told(q, p, card, x).0 } else { String::new() };
            if !self.dresses(q, a, &title, Some(card), v >= DRESS) { continue }
            if let Some(s) = self.stack.last_mut() { s.target = on }
            say!(self, "  {} responds:", self.name(q));
            self.act(q, a);
        }
    }
    /// p has no land for the next turn.
    pub(crate) fn lacks_land(&self, p: u8) -> bool {
        let land = |c: &CardId| self.def(*c).types & LAND != 0 || self.def(*c).back.is_some();
        !self.pl[p as usize].hand.iter().any(land)
    }
    /// In an opponent's end step p casts everything as though it had flash.
    pub(crate) fn late_flash(&self, p: u8) -> bool {
        self.any.vren && self.in_end && self.active != p && self.has(p, |r| r.flash_end)
    }
    /// The triggers of the end step wait: whoever controls a Vren among them may still add to the count.
    pub(super) fn before_rats(&mut self) {
        if self.over { return }
        for p in self.by_turn((0..self.pl.len() as u8).collect()) {
            let waits = |g: &Game| g.queue.iter().any(|q| q.ctrl == p && matches!(g.def(q.src.card).r.trig[q.idx as usize].fx.first(), Some(Fx::Token { n: Num::Vanished, .. })));
            if !self.pl[p as usize].alive || !waits(self) { continue }
            for _ in 0..6 {
                if self.over || !self.pl[p as usize].alive { break }
                // (the triggers are kept apart while it resolves)
                let after = |g: &mut Game, a: Action| {
                    let held = std::mem::take(&mut g.queue);
                    g.act(p, a);
                    let new = std::mem::replace(&mut g.queue, held);
                    g.queue.extend(new);
                };
                let best = |g: &Game, acts: Vec<Action>| {
                    let w = g.weights(p);
                    let v = |a: Action| { let mut h = g.probe(); if a != Action::Pass { after(&mut h, a) } h.settle(); h.rung = true; h.score(p, &w) };
                    let base = v(Action::Pass);
                    let (mut top, mut pick) = (base + 0.05, Action::Pass);
                    for a in acts { if a == Action::Pass { continue } let x = v(a); if x > top { (top, pick) = (x, a) } }
                    pick
                };
                let a = if self.is_human(p) {
                    let title = format!("The end step of {} turn begins ({} creatures of your opponents were exiled this turn)", if p == self.active { "your".into() } else { format!("{}'s", self.name(self.active)) }, self.vanished(p));
                    match self.human_act(p, crate::human::When::End, &title, None, |g| g.actions(p, true), |g, acts| best(g, acts.iter().copied().filter(|&a| !g.tribute_waits(p, a) && !g.lurks(p, a)).collect())) { Some(a) => a, None => break }
                } else {
                    let mut acts = self.actions(p, true);
                    acts.retain(|&a| !self.tribute_waits(p, a) && !self.lurks(p, a));
                    if acts.is_empty() { break }
                    best(self, acts)
                };
                if a == Action::Pass || self.over { break }
                say!(self, " {} as the end step begins:", self.name(p));
                after(self, a);
                if !waits(self) { break }
            }
        }
    }
    /// Before the end step: a commander whose trigger comes then, if it can be cast at instant speed.
    pub(super) fn flash_leader(&mut self) {
        for p in self.opps(self.active) {
            if self.over || !self.pl[p as usize].alive { return }
            if !self.pl[p as usize].cmd_zone || !self.def(self.deck(p).commander).r.exile_theirs || self.vanished(p) == 0 { continue }
            let acts = |g: &Game| g.actions(p, true).into_iter().filter(|a| matches!(a, Action::Cast(From::Cmd, _))).collect::<Vec<_>>();
            let hint = |g: &Game, acts: &[Action]| g.ranked(p, acts.to_vec()).first().filter(|r| r.0 > 0.05).map_or(Action::Pass, |r| r.1);
            let a = if self.is_human(p) {
                let title = format!("Before the end step of {}'s turn", self.name(self.active));
                self.human_act(p, crate::human::When::End, &title, None, acts, hint).unwrap_or(Action::Pass)
            } else { let v = acts(self); if v.is_empty() { continue } hint(self, &v) };
            if a == Action::Pass || self.over { continue }
            say!(self, " {} before the end step:", self.name(p));
            self.act(p, a);
        }
    }
    /// Cards that may begin the game on the battlefield, the starting player's first.
    pub(crate) fn openings(&mut self) {
        for p in self.by_turn((0..self.pl.len() as u8).collect()) {
            while let Some(k) = self.pl[p as usize].hand.iter().position(|&c| self.def(c).r.opening) {
                let card = self.pl[p as usize].hand[k];
                let title = self.titled(p, || format!("Begin the game with {} on the battlefield?", self.def(card).name));
                if !self.choose_may(p, &title, Some(card), |_| true) || self.over { break }
                self.pl[p as usize].hand.remove(k);
                say!(self, "{} begins with {} on the battlefield", self.name(p), self.def(card).name);
                self.enter(card, p, p, 0, false, false, None);
            }
        }
        self.settle();
    }

    // ---- ways to cast
    /// Ninjutsu: an ability, so nothing that counters or forbids spells stops it.
    pub(super) fn ninja_legal(&self, p: u8, f: From, card: CardId) -> bool {
        // --- staples (commander ninjutsu)
        (matches!(f, From::Hand(_)) || self.any.leaders && matches!(f, From::Cmd | From::Partner) && self.def(card).r.home_ninja) && self.returnable(p).is_some() && self.ninja_cost(p, f, card).is_some_and(|k| self.can_pay(p, &k, None, 0))
    }
    pub(super) fn ninja(&mut self, p: u8, f: From) {
        let card = self.from_card(p, f).unwrap();
        let cost = self.ninja_cost(p, f, card).unwrap();
        self.pay(p, &cost, None, 0);
        let Some(i) = self.choose_perm(p, "Return which unblocked attacker to hand?", Some(card), false, |g| g.unblocked_of(p), |g| g.returnable(p)) else { return };
        if self.over { return }
        let (q, at) = (self.bf[i].attacking, self.bf[i].at);
        say!(self, "  ninjutsu: {} returns to hand for {}", self.def(self.bf[i].card).name, self.def(card).name);
        // (the hand's order changes with the card that comes back: this one is found by its place first)
        self.take(p, f);
        // --- staples (it isn't cast: no tax now, nor for this later)
        match f { From::Cmd => self.pl[p as usize].tax -= 2, From::Partner => self.pl[p as usize].partner_tax -= 2, _ => {} }
        self.leave(i, How::Bounce);
        let id = self.enter(card, p, p, 0, true, false, q);
        if let Some(i) = self.idx(id) { self.bf[i].at = at; self.unblocked.push(id) }
        // --- names4
        if self.any.named { let v = self.plain_view(card, p); self.emit(Ev::Ninja, v, p) }
        self.settle();
    }
    /// The blocks with those attackers that came after them (ninjutsu): nobody blocks these.
    pub(super) fn with_ninjas(&self, blocks: &[(u32, u8, Vec<u32>)]) -> Vec<(u32, u8, Vec<u32>)> {
        let mut b = blocks.to_vec();
        for m in self.bf.iter().filter(|m| self.unblocked.contains(&m.id) || m.ctrl == self.active && (self.def(m.card).r.ninjutsu || self.any.named && self.bf.iter().any(|o| o.ctrl == m.ctrl && self.def(o.card).r.ninjas.is_some()))) {
            if let (Some(q), false) = (m.attacking, b.iter().any(|x| x.0 == m.id)) { if self.pl[q as usize].alive { b.push((m.id, q, vec![])) } }
        }
        b
    }
    /// Disturb: the card in p's graveyard is its other face for as long as this takes, and the permanent for good.
    pub(super) fn night_of(&self, p: u8, f: From) -> Option<CardId> {
        let From::Gy(_) = f else { return None };
        self.from_card(p, f).and_then(|c| self.def(c).night)
    }
    pub(super) fn cast_night(&mut self, p: u8, f: From, x: i32, night: CardId) {
        let From::Gy(k) = f else { return };
        let real = std::mem::replace(&mut self.pl[p as usize].gy[k], night);
        self.act(p, Action::Cast(f, x));
        for m in self.bf.iter_mut().filter(|m| m.card == night && m.orig.is_none() && !m.copy) { (m.orig, m.turned) = (Some(real), true) }
        for q in &mut self.pl {
            // (it is exiled if it would go to a graveyard: countered)
            while let Some(k) = q.gy.iter().position(|&c| c == night) { q.gy.remove(k); q.gone.push(real) }
            for c in q.hand.iter_mut().chain(&mut q.library).chain(&mut q.gone) { if *c == night { *c = real } }
            for s in &mut q.suspended { if s.0 == night { s.0 = real } }
        }
    }
    /// p's spells of this kind can't be countered (Benevolent Geist).
    pub(crate) fn kept_safe(&self, p: u8, card: CardId) -> bool {
        self.any.vren && self.def(card).types & CREATURE == 0 && self.has(p, |r| r.sure_noncreature)
            || self.any.watches && self.has(p, |r| r.sure_f.as_ref().is_some_and(|f| self.fits(f, &self.on_stack_view(card, p), p, 0)))
    }
    // --- names4
    /// A spell with the mana value it has on the stack (X counts).
    fn on_stack_view(&self, card: CardId, p: u8) -> View {
        let v = self.card_view(card, p);
        self.stack.last().filter(|s| s.card == card && s.ctrl == p).map_or(v, |s| View { mv: s.mv, ..v })
    }
    /// Perplex: does p discard their hand so that the spell on the stack isn't countered?
    pub(super) fn hand_for_it(&mut self, p: u8, by: CardId) -> bool {
        let Some(s) = self.stack.last().copied() else { return false };
        let n = self.pl[p as usize].hand.len();
        let hint = |g: &Game| n == 0 || {
            let w = g.weights(p);
            let mut h = g.probe();
            h.stack.pop();
            let mut kept = h.probe();
            let hand = std::mem::take(&mut h.pl[p as usize].hand);
            h.pl[p as usize].gy.extend(hand);
            h.resolve_spell_inner(p, s.card, s.x, false);
            h.settle();
            kept.settle();
            h.score(p, &w) > kept.score(p, &w)
        };
        if !self.choose_may(p, "Discard your hand so that your spell isn't countered?", Some(by), hint) { return false }
        say!(self, "    {} discards the hand", self.name(p));
        self.discard(p, n);
        true
    }
    /// Talion: a number from 1 to n. The pilot takes 2, the owner's number (`TWO`).
    pub(super) fn choose_number_for(&mut self, id: u32, most: i32) {
        let Some(i) = self.idx(id) else { return };
        let (p, card) = (self.bf[i].ctrl, self.bf[i].card);
        let of: Vec<i32> = (1..=most).collect();
        let k = self.choose_number(p, "Choose a number", Some(card), &of, |_| of.iter().position(|&n| n == TWO).unwrap_or(0));
        if self.over { return }
        say!(self, "    chooses {}", of[k]);
        if let Some(i) = self.idx(id) { self.bf[i].number = of[k] }
    }
    pub(super) fn has_number(&self, c: &Ctx) -> bool {
        let Some(i) = self.idx(c.src.id) else { return true };
        let n = self.bf[i].number;
        // (it came without its abilities: none was chosen)
        if n == 0 { return false }
        c.it.mv == n || self.def(c.it.card).types & CREATURE != 0 && (c.it.p == n || c.it.t == n)
    }
    /// X for a sorcery that exiles X creatures: no more than there are targets (for the pilot: opponents' creatures).
    pub(super) fn herd_max(&self, p: u8) -> i32 {
        let all: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].types & CREATURE != 0 && (self.is_human(p) || self.unwanted(i, p)) && self.targetable(i, p)).collect();
        // (one more ward than can be paid would counter the spell)
        let mana = self.mana_available(p) - 2;
        let mut wards: Vec<i32> = all.iter().map(|&i| self.ward_of(i).map_or(0, |w| w.mv())).collect();
        wards.sort();
        let mut sum = 0;
        wards.into_iter().take_while(|w| { sum += w + 1; *w == 0 || sum <= mana }).count() as i32
    }
    /// The cards with a void counter that opponents of p own.
    pub(crate) fn void_cards(&self, p: u8) -> Vec<(CardId, u8)> {
        let mut v: Vec<(CardId, u8)> = self.opps(p).into_iter().flat_map(|q| self.pl[q as usize].void.iter().map(move |&c| (c, q))).collect();
        v.sort();
        v.dedup_by_key(|x| x.0);
        v
    }
    /// A card with "play one of these" is taken from exile: the others can't be played any more.
    pub(super) fn one_of_moon(&mut self, p: u8, card: CardId) {
        let q = &mut self.pl[p as usize];
        let Some(g) = q.moon.iter().find(|x| x.0 == card).map(|x| x.1) else { return };
        let (gone, stay): (Vec<_>, Vec<_>) = q.moon.drain(..).partition(|x| x.1 == g);
        q.moon = stay;
        for (c, _) in gone {
            if c == card { continue }
            let q = &mut self.pl[p as usize];
            if let Some(k) = q.exile.iter().position(|e| e.card == c && e.until == self.turn) { let e = q.exile.remove(k); self.pl[e.owner as usize].gone.push(c) }
        }
    }
    /// The number of counters at which an Aether Vial does most: creatures in hand, and those still to be drawn.
    fn vial_at(&self, p: u8, n: i32) -> f32 {
        let q = &self.pl[p as usize];
        let fits = |c: &&CardId| { let d = self.def(**c); d.types & CREATURE != 0 && d.mv == n };
        2.0 * q.hand.iter().filter(fits).count() as f32 + 8.0 * q.library.iter().filter(fits).count() as f32 / q.library.len().max(1) as f32
    }
    fn wants_charge(&self, p: u8, n: i32) -> bool {
        let now = self.vial_at(p, n);
        (n + 1..=8).map(|m| self.vial_at(p, m) * 0.8f32.powi(m - n - 1)).fold(0.0, f32::max) > now
    }
    /// Is this creature of p's better in hand than in the fight that the creature `by` has just joined?
    fn wants_retreat(&self, i: usize, by: &[u32]) -> bool {
        let m = &self.bf[i];
        let there: Vec<&Perm> = self.bf.iter().filter(|b| by.contains(&b.id)).collect();
        let dies = m.kw & INDESTRUCTIBLE == 0 && there.iter().any(|b| b.p >= m.t - m.dmg || b.kw & DEATHTOUCH != 0);
        let kills: f32 = there.iter().filter(|b| b.kw & INDESTRUCTIBLE == 0 && (m.p >= b.t - b.dmg || m.kw & DEATHTOUCH != 0)).filter_map(|b| self.idx(b.id)).map(|j| self.creature_value(j)).fold(0.0, f32::max);
        if self.def(m.card).token || m.copy { return false }
        let again = self.def(m.real()).r.trig.iter().any(|t| t.on == Ev::EnterSelf) && self.def(m.card).mv <= self.mana_available(m.ctrl);
        let lost = if dies { self.stake(i) } else { 0.0 };
        lost > kills * 0.5 + 0.5 || again && kills < 2.0
    }

    pub(super) fn apply_vren(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        let about = Some(c.src.card);
        match fx {
            Fx::Retreat => self.retreat(c),
            Fx::Gnaw => {
                let best = |g: &Game| g.opps(me).into_iter().flat_map(|q| (0..g.pl[q as usize].gy.len()).map(move |k| (q, k)))
                    .max_by_key(|&(q, k)| { let d = g.def(g.pl[q as usize].gy[k]); (d.gy, d.types & CREATURE != 0 && g.deck(q).recursion > 0.0, d.types & CREATURE != 0, d.mv) });
                if let Some((q, k)) = self.choose_grave(me, "Exile which card from an opponent's graveyard?", about, true, |_, q, _| q != me, best) {
                    let card = self.pl[q as usize].gy.remove(k);
                    self.pl[q as usize].gone.push(card);
                    say!(self, "    {} is exiled from the graveyard of {}", self.def(card).name, self.name(q));
                    self.hoarded(q);
                }
            }
            Fx::VialCharge => {
                let Some(i) = self.idx(c.src.id) else { return };
                let n = self.bf[i].charge;
                let title = self.titled(me, || format!("Put a charge counter on it? (it has {n})"));
                if self.choose_may(me, &title, about, |g| g.wants_charge(me, n)) { if let Some(i) = self.idx(c.src.id) { self.add_charge(i, 1) } }
            }
            Fx::Vial { f } => {
                let n = self.idx(c.src.id).map_or(c.src.charge, |i| self.bf[i].charge);
                let mut all: Vec<CardId> = self.pl[me as usize].hand.iter().copied().filter(|&k| self.def(k).mv == n && self.fits(f, &self.card_view(k, me), me, 0)).collect();
                all.sort();
                all.dedup();
                if all.is_empty() { return }
                let go = |g: &mut Game, k: usize| if let Some(&card) = all.get(k) {
                    let h = &mut g.pl[me as usize].hand;
                    let at = h.iter().position(|&x| x == card).unwrap();
                    h.remove(at);
                    say!(g, "    puts {} onto the battlefield", g.def(card).name);
                    g.enter(card, me, me, 0, false, false, None);
                };
                let k = self.ask_each(me, "Put which card from your hand onto the battlefield?", about, all.len() + 1, |_, k| or_none(all.get(k).map(|&k| Pick::Hand(k))), go);
                go(self, k);
            }
            Fx::Silence => {
                let of: Vec<u8> = self.opps(me).into_iter().filter(|&q| c.n >> q & 1 == 1 && !self.veiled(q)).collect();
                let q = self.choose_player(me, "Who can't cast noncreature spells until your next turn?", about, &of, |g| g.best_silence(&of, &g.weights(me)).map(|b| b.0).or(of.first().copied()));
                let Some(q) = q else { return };
                say!(self, "    {} can't cast noncreature spells until the next turn of {}", self.name(q), self.name(me));
                self.pl[q as usize].hushed |= 1 << me;
            }
            Fx::Tempt { then } => {
                let q = &mut self.pl[me as usize];
                q.ring = (q.ring + 1).min(4);
                say!(self, "    the Ring tempts {} ({})", self.name(me), self.pl[me as usize].ring);
                let mut all: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == me && self.bf[i].types & CREATURE != 0).collect();
                if !self.is_human(me) {
                    // one of each kind, the best ones; the Ring-bearer they have
                    all.sort_by(|&a, &b| self.bf[b].ring.cmp(&self.bf[a].ring).then(self.creature_value(b).total_cmp(&self.creature_value(a))));
                    let kind = |i: usize| { let m = &self.bf[i]; (m.card, m.p, m.kw, m.tapped, m.sick, m.ring) };
                    let mut kinds = vec![];
                    all.retain(|&i| !kinds.contains(&kind(i)) && { kinds.push(kind(i)); true });
                    all.truncate(8);
                }
                let all: Vec<u32> = all.into_iter().map(|i| self.bf[i].id).collect();
                if !all.is_empty() {
                    let k = self.ask_each(me, "Which creature becomes your Ring-bearer?", about, all.len(), |_, k| Pick::Perm(all[k]), |g, k| { g.bear(me, all[k]); g.run(then, &mut Self::again(c)) });
                    self.bear(me, all[k]);
                    say!(self, "    {} is the Ring-bearer of {}", self.def(self.bf[self.idx(all[k]).unwrap()].card).name, self.name(me));
                }
                self.run(then, c);
                // --- staples
                if self.any.leaders { let v = self.plain_view(self.deck(me).commander, me); self.emit(Ev::Tempted, v, me) }
            }
            Fx::RingBlock => if let Some(i) = self.idx(c.n as u32) { self.bf[i].fated = true },
            Fx::Strip { f } => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl != me && g.targetable(i, me) && g.fits_at(f, i, me, c.src.id)).collect::<Vec<usize>>();
                let mut few: Vec<u32> = { let mut v = of(self); v.sort_by(|&a, &b| self.perm_value(b).total_cmp(&self.perm_value(a))); v.truncate(8); v.into_iter().map(|i| self.bf[i].id).collect() };
                if self.is_human(me) { few = of(self).into_iter().map(|i| self.bf[i].id).collect() }
                if few.is_empty() { return }
                let go = |g: &mut Game, k: usize| if let Some(i) = few.get(k).and_then(|&id| g.idx(id)) { g.bf[i].numb = Some(me); g.refresh() };
                let k = if self.is_human(me) { self.ask_by(me, "Which one loses its abilities?", about, few.len() + 1, |_, k| or_none(few.get(k).map(|&id| Pick::Perm(id))), |g| g.try_fight(me, few.len(), go)) } else { self.try_fight(me, few.len(), go) };
                let Some(i) = few.get(k).and_then(|&id| self.idx(id)) else { return };
                let Some(i) = self.targeted(i, me) else { return };
                say!(self, "    {} ({}) loses all abilities", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                self.bf[i].numb = Some(me);
                self.refresh();
            }
            Fx::Tribulation { f } => {
                let mine = self.victims(me, f);
                if mine.is_empty() { return }
                // of each combination of card types the one it can spare best
                let mut few: Vec<u32> = vec![];
                if self.is_human(me) { few = mine } else {
                    let mut kinds: Vec<(u8, CardId)> = vec![];
                    for id in mine { let m = &self.bf[self.idx(id).unwrap()]; let k = (m.types & !BASIC, if m.types & CREATURE != 0 { m.card } else { 0 }); if !kinds.contains(&k) { kinds.push(k); few.push(id) } }
                    few.truncate(6);
                }
                let go = |g: &mut Game, k: usize| if let Some(i) = few.get(k).and_then(|&id| g.idx(id)) {
                    let types = g.bf[i].types & !BASIC;
                    say!(g, "    {} sacrifices {}", g.name(me), g.def(g.bf[i].card).name);
                    g.leave(i, How::Sacrifice);
                    g.tribulation(me, types, about);
                };
                let k = self.ask_each(me, "Sacrifice which permanent?", about, few.len() + 1, |_, k| or_none(few.get(k).map(|&id| Pick::Perm(id))), go);
                go(self, k);
            }
            Fx::RaiseX { f } => {
                let mut l = self.raisable(me, f, c.src.id);
                self.sacked = None;
                l.retain(|&k| self.def(k).mv == c.x);
                if l.is_empty() { return }
                let go = |g: &mut Game, k: usize| {
                    let gy = &mut g.pl[me as usize].gy;
                    let Some(at) = gy.iter().position(|&x| x == l[k]) else { return };
                    let card = gy.remove(at);
                    say!(g, "    returns {}", g.def(card).name);
                    g.place = Some(Place::Graveyard);
                    g.enter(card, me, me, 0, false, false, None);
                };
                let k = self.ask_each(me, "Return which card to the battlefield?", about, l.len(), |_, k| Pick::Card(l[k]), go);
                go(self, k);
            }
            Fx::Herd { name } => {
                static F: std::sync::OnceLock<Sel> = std::sync::OnceLock::new();
                let to = F.get_or_init(|| Sel::Target("creature".to_string().try_into().unwrap()));
                let mut ids: Vec<u32> = vec![];
                for k in 0..c.x {
                    let Some(i) = self.aim_removal(to, How::Exile, c) else {
                        // (X creatures are targets: the one whose ward can't be paid any more counters the whole spell)
                        let dear = (0..self.bf.len()).find(|&i| self.bf[i].types & CREATURE != 0 && self.bf[i].ctrl != me && !c.used.contains(&self.bf[i].id) && self.ward_of(i).is_some_and(|w| !self.can_pay(me, &w, None, 0)));
                        let Some(i) = dear.filter(|_| k > 0 && !self.kept_safe(me, c.src.card)) else { break };
                        say!(self, "    the ward of {} isn't paid: countered", self.def(self.bf[i].card).name);
                        return;
                    };
                    c.used.push(self.bf[i].id);
                    if self.over { return }
                    if let Some(i) = self.targeted(i, me) { ids.push(self.bf[i].id) }
                }
                let to: Vec<u8> = ids.iter().filter_map(|&id| self.idx(id)).map(|i| self.bf[i].ctrl).collect();
                self.leave_together(&ids, How::Exile);
                let token = self.db.index[name];
                for q in to { self.enter(token, q, q, 0, false, false, None); }
            }
            Fx::FromVoid => {
                let all = self.void_cards(me);
                if all.is_empty() { return }
                let main = self.active == me && self.phase != Phase::Combat;
                let ok = |g: &Game, k: CardId| { let d = g.def(k); if d.types & LAND != 0 { main && g.pl[me as usize].land_drops > 0 } else { g.playable_free(me, k) && (main || d.types & INSTANT != 0 && !g.only_sorcery_timing(me)) } };
                // (in a trial it is played at once)
                let trial = |g: &mut Game, k: usize| {
                    let (card, q) = all[k];
                    if !ok(g, card) { return }
                    g.from_void(card, q);
                    if g.def(card).types & LAND != 0 { g.pl[me as usize].land_drops -= 1; g.enter(card, q, me, 0, false, false, None); }
                    else if g.only_sorcery_timing(me) {
                        // (Teferi: not while this resolves, but right after it)
                        let e = &mut g.pl[me as usize].exile;
                        e.push(Playable { card, until: g.turn, burn: 0, free: true, owner: q, any: false, by: VOIDED });
                        let a = Action::Cast(From::Exile(e.len() - 1), 0);
                        if g.legal(me, a) { g.act(me, a) }
                    } else { g.cast_free(me, card, q, After::Graveyard, false, false) }
                };
                let k = self.ask_by(me, "Play which card this turn without paying for it?", about, all.len(), |_, k| Pick::Card(all[k].0), |g| {
                    let mut few: Vec<usize> = (0..all.len()).filter(|&k| ok(g, all[k].0)).collect();
                    few.sort_by_key(|&k| (Reverse(g.def(all[k].0).mv), k));
                    few.truncate(6);
                    if few.is_empty() { 0 } else { few[g.try_each(me, few.len(), |g, k| trial(g, few[k]))] }
                });
                if self.over { return }
                if self.depth > 0 { return trial(self, k) }
                let (card, q) = all[k];
                self.from_void(card, q);
                say!(self, "    {} may play {} of {}", self.name(me), self.def(card).name, self.name(q));
                self.pl[me as usize].exile.push(Playable { card, until: self.turn, burn: 0, free: true, owner: q, any: false, by: VOIDED });
            }
            Fx::BloodPrice => {
                let p = c.it.ctrl;
                if !self.pl[p as usize].alive || self.pl[p as usize].life < 1 { return }
                if !self.choose_may(p, "Pay 1 life to draw a card?", about, |g| g.pl[p as usize].life > 2 && g.pl[p as usize].library.len() > 3) { return }
                self.lose_life(p, 1);
                say!(self, "    {} pays 1 life and draws a card", self.name(p));
                self.draw(p, 1);
            }
            Fx::Plunder => {
                let of = self.open_players(me, false);
                let Some(q) = self.choose_player(me, "Exile cards of whose library?", about, &of, |g| of.iter().copied().max_by_key(|&q| (g.pl[q as usize].library.len() as i32 >= c.x, g.deep(q, 0)))) else { return };
                let mut cards: Vec<(CardId, u8)> = (0..c.x).filter_map(|_| self.pop_top(q)).map(|k| (k, q)).collect();
                say!(self, "    exiles {} of {}", cards.iter().map(|k| self.def(k.0).name.as_str()).collect::<Vec<_>>().join(", "), self.name(q));
                if !cards.is_empty() { self.hoarded(q) }
                // (as it resolves, so a land only in one's own turn; that isn't timed by the phase)
                while self.active == me && self.pl[me as usize].land_drops > 0 {
                    let lands: Vec<usize> = (0..cards.len()).filter(|&k| self.def(cards[k].0).types & LAND != 0).collect();
                    if lands.is_empty() { break }
                    let show: Vec<CardId> = lands.iter().map(|&k| cards[k].0).collect();
                    let Some(k) = self.choose_card(me, "Play which land?", about, true, &show, |_| Some(0)) else { break };
                    let (card, q) = cards.remove(lands[k]);
                    self.pl[me as usize].land_drops -= 1;
                    say!(self, "    plays {}", self.def(card).name);
                    self.enter(card, q, me, 0, false, false, None);
                }
                while self.cast_one(me, &mut cards, 99, After::Graveyard) { self.settle() }
                for (k, q) in cards { self.pl[q as usize].gone.push(k) }
            }
            Fx::Betray { f } => {
                let of = self.open_players(me, false);
                let Some(q) = self.choose_player(me, "Search whose library?", about, &of, |g| of.iter().copied().max_by_key(|&q| (!g.pl[q as usize].library.is_empty(), g.deep(q, 3)))) else { return };
                let from = self.search_in(me, q);
                if self.hidden && from > 0 { self.shuffle_library(q) }
                // (on a copy: whoever tries this doesn't know which cards are in the hand instead)
                let blind = self.depth > 0 && self.hidden && from == 0;
                let mut all: Vec<CardId> = self.pl[q as usize].library[from..].iter().chain(self.pl[q as usize].hand.iter().filter(|_| blind)).copied().filter(|&k| self.fits(f, &self.card_view(k, q), q, 0)).collect();
                all.sort_by_key(|&k| (Reverse(self.def(k).mv), k));
                all.dedup();
                if !all.is_empty() {
                    if !self.is_human(me) { let worth = |k: CardId| { let d = self.def(k); d.engine + d.p as f32 + 0.4 * d.t as f32 + 0.5 * d.mv as f32 }; all.sort_by(|&a, &b| worth(b).total_cmp(&worth(a))); all.truncate(8) }
                    let go = |g: &mut Game, k: usize| {
                        if blind && !g.pl[q as usize].library.contains(&all[k]) { g.trade_in(q, all[k]) }
                        let Some(at) = g.pl[q as usize].library.iter().position(|&x| x == all[k]) else { return };
                        g.pl[q as usize].library.remove(at);
                        say!(g, "    takes {} from the library of {}", g.def(all[k]).name, g.name(q));
                        g.place = Some(Place::Library);
                        g.enter(all[k], q, me, 0, false, false, None);
                    };
                    let k = self.ask_each(me, "Which creature do you take?", about, all.len(), |_, k| Pick::Card(all[k]), go);
                    go(self, k);
                }
                self.shuffle_library(q);
            }
            Fx::WakeArtifact => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].types & ARTIFACT != 0 && g.bf[i].types & CREATURE == 0 && g.targetable(i, me)).collect::<Vec<usize>>();
                let mut few: Vec<u32> = of(self).into_iter().map(|i| self.bf[i].id).collect();
                if !self.is_human(me) {
                    // what dies of it, and what can attack
                    let use_ = |i: usize| { let m = &self.bf[i]; let mv = self.def(m.card).mv; if mv == 0 { (m.ctrl != me) as i32 * (20 + self.perm_value(i) as i32) } else if m.ctrl == me && !m.sick && !m.tapped { mv } else { 0 } };
                    few.retain(|&id| use_(self.idx(id).unwrap()) > 0);
                    few.sort_by_key(|&id| Reverse(use_(self.idx(id).unwrap())));
                    // (an artifact of theirs gone for good comes before one of his own that attacks once)
                    let gone = few.first().is_some_and(|&id| { let m = &self.bf[self.idx(id).unwrap()]; m.ctrl != me && self.def(m.card).mv == 0 });
                    few.truncate(if gone { 1 } else { 5 });
                }
                let go = |g: &mut Game, k: usize| if let Some(i) = few.get(k).and_then(|&id| g.idx(id)) { g.bf[i].woken = Some(me); g.refresh() };
                let k = self.ask_each(me, "Which artifact becomes a creature?", about, few.len() + 1, |_, k| or_none(few.get(k).map(|&id| Pick::Perm(id))), go);
                let Some(i) = few.get(k).and_then(|&id| self.idx(id)) else { return };
                let Some(i) = self.targeted(i, me) else { return };
                say!(self, "    {} ({}) becomes a creature", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
                self.bf[i].woken = Some(me);
                self.refresh();
            }
            Fx::Moonlight => {
                let mut cards: Vec<(CardId, u8)> = vec![];
                for q in self.by_turn((0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive).collect()) {
                    if let Some(k) = self.pop_top(q) { say!(self, "    exiles {} of {}", self.def(k).name, self.name(q)); cards.push((k, q)); self.hoarded(q) }
                }
                let push = |g: &mut Game, (card, q): (CardId, u8)| g.pl[me as usize].exile.push(Playable { card, until: g.turn, burn: 0, free: true, owner: q, any: false, by: FOR_LIFE });
                if self.is_human(me) {
                    let n = c.src.id << 8 | self.turn & 255;
                    for k in cards { push(self, k); self.pl[me as usize].moon.push((k.0, n)) }
                    return;
                }
                // the pilot decides now which one it will play
                let life = self.pl[me as usize].life;
                let worth = |&(k, _): &(CardId, u8)| {
                    let d = self.def(k);
                    if d.types & LAND != 0 { return if self.pl[me as usize].land_drops > 0 && self.active == me { 4.0 } else { -1.0 } }
                    if d.mv + 3 > life || !self.playable_free(me, k) || (d.types & INSTANT == 0 || self.only_sorcery_timing(me)) && self.active != me { return -1.0 }
                    (if self.depth > 0 { self.free_gain(me, k).min(4.0) + d.mv as f32 } else { self.card_gain(me, k) }) - (crate::pilot::life_value(life) - crate::pilot::life_value(life - d.mv))
                };
                let best = (0..cards.len()).map(|k| (worth(&cards[k]), k)).fold((0.0f32, usize::MAX), |b, x| if x.0 > b.0 { x } else { b }).1;
                for (k, x) in cards.into_iter().enumerate() { if k == best { push(self, x) } else { self.pl[x.1 as usize].gone.push(x.0) } }
            }
            Fx::Plague => {
                let mut gone: Vec<u32> = vec![];
                let mut empty: Vec<u8> = vec![];
                for q in self.by_turn((0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive).collect()) {
                    let ok = |g: &Game| { let mut v: Vec<u32> = (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == q && g.bf[i].types & (CREATURE | PLANESWALKER) != 0 && !is_battle(g.bf[i].types) && g.sacrificable(i)).map(|i| g.bf[i].id).collect();
                        v.sort_by(|&a, &b| { let v = |x: u32| { let i = g.idx(x).unwrap(); g.perm_value(i) + g.kin_loss(i) }; v(a).total_cmp(&v(b)) }); v };
                    let all = ok(self);
                    if all.is_empty() { empty.push(q); continue }
                    for id in self.choose_perms(q, "Sacrifice which #?", about, ok, 1, 1, |_| all[..1].to_vec()) { gone.push(id) }
                    if self.over { return }
                }
                for &id in &gone { if let Some(i) = self.idx(id) { say!(self, "    {} sacrifices {}", self.name(self.bf[i].ctrl), self.def(self.bf[i].card).name) } }
                self.go_together(&gone, How::Sacrifice, true);
                self.discard_all(&empty, 1);
            }
            Fx::Hunger => {
                if self.bf.iter().filter(|m| m.ctrl == me).count() >= 10 && !self.pl[me as usize].blessed {
                    self.pl[me as usize].blessed = true;
                    say!(self, "    {} has the city's blessing", self.name(me));
                }
                let half = self.pl[me as usize].blessed;
                let mut gone: Vec<u32> = vec![];
                for q in self.by_turn(self.opps(me)) {
                    let all: Vec<u32> = { let mut v: Vec<usize> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.bf[i].types & CREATURE != 0 && self.sacrificable(i)).collect(); v.sort_by(|&a, &b| self.perm_value(a).total_cmp(&self.perm_value(b))); v.into_iter().map(|i| self.bf[i].id).collect() };
                    let have = self.bf.iter().filter(|m| m.ctrl == q && m.types & CREATURE != 0).count();
                    let n = if half { have.div_ceil(2) } else { 1 }.min(all.len());
                    if n == 0 { continue }
                    gone.extend(self.choose_perms(q, "Sacrifice which #?", about, |_| all.clone(), n, n, |_| all[..n].to_vec()));
                    if self.over { return }
                }
                for &id in &gone { if let Some(i) = self.idx(id) { say!(self, "    {} sacrifices {}", self.name(self.bf[i].ctrl), self.def(self.bf[i].card).name) } }
                self.go_together(&gone, How::Sacrifice, true);
            }
            _ => unreachable!(),
        }
    }
    /// Braids: what the others do about a sacrificed permanent of these card types.
    fn tribulation(&mut self, me: u8, types: u8, about: Option<CardId>) {
        let (mut gone, mut spared) = (vec![], vec![]);
        for q in self.by_turn(self.opps(me)) {
            let mut all: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == q && self.bf[i].types & types != 0 && self.sacrificable(i)).map(|i| (self.perm_value(i), self.bf[i].id)).collect();
            all.sort_by(|a, b| a.0.total_cmp(&b.0));
            let ids: Vec<u32> = all.iter().map(|x| x.1).collect();
            let life = self.pl[q as usize].life;
            // 2 life and somebody else's card
            let price = 0.8 + crate::pilot::life_value(life) - crate::pilot::life_value(life - 2);
            let v = if ids.is_empty() { vec![] } else { self.choose_perms(q, "Sacrifice one of these #s, or lose 2 life and let Braids's player draw a card", about, |_| ids.clone(), 0, 1, |_| all.first().filter(|x| x.0 < price || life <= 2).map(|x| x.1).into_iter().collect()) };
            if self.over { return }
            match v.first() { Some(&id) => gone.push(id), None => spared.push(q) }
        }
        for &id in &gone { if let Some(i) = self.idx(id) { say!(self, "    {} sacrifices {}", self.name(self.bf[i].ctrl), self.def(self.bf[i].card).name) } }
        self.go_together(&gone, How::Sacrifice, true);
        for q in spared {
            say!(self, "    {} loses 2 life, {} draws a card", self.name(q), self.name(me));
            self.lose_life(q, 2);
            self.draw(me, 1);
        }
    }
    /// How good q's deck is to steal from: the average mana value of its spells (of the best creatures, if `top` > 0).
    fn deep(&self, q: u8, top: usize) -> i32 {
        let mut v: Vec<i32> = self.deck(q).cards.iter().map(|&k| self.def(k)).filter(|d| d.types & LAND == 0 && (top == 0 || d.types & CREATURE != 0)).map(|d| d.mv).collect();
        v.sort_by_key(|&k| Reverse(k));
        if top > 0 { v.truncate(top) }
        v.iter().sum::<i32>() * 100 / v.len().max(1) as i32
    }
    fn from_void(&mut self, card: CardId, q: u8) {
        let l = &mut self.pl[q as usize].void;
        if let Some(k) = l.iter().position(|&x| x == card) { l.remove(k); }
    }
    pub(super) fn retreat(&mut self, c: &Ctx) {
        let (Some(i), by) = (self.idx(c.it.id), c.n as u32) else { return };
        // (once for each attacker, however many block it)
        let all = self.fights.iter().find(|f| f.0 == c.it.id).map_or(vec![by], |f| f.1.clone());
        if all.first() != Some(&by) { return }
        let me = c.ctrl;
        let owner = self.bf[i].owner;
        let title = self.titled(me, || format!("Return {} to its owner's hand?", self.def(self.bf[i].card).name));
        if !self.choose_may(me, &title, Some(c.src.card), |g| owner == me && g.wants_retreat(i, &all)) { return }
        let Some(i) = self.idx(c.it.id) else { return };
        say!(self, "    {} returns to hand", self.def(self.bf[i].card).name);
        self.leave(i, How::Bounce);
    }
}

impl Game {
    /// What removal costs p before its commander is there that turns dead creatures into tokens: `g` is the game after it.
    pub(crate) fn too_soon(&self, p: u8, g: &Game) -> f32 {
        if g.over || !self.def(self.deck(p).commander).r.exile_theirs || !self.pl[p as usize].cmd_zone || self.pl[p as usize].tax > 4 { return 0.0 }
        let n = |g: &Game| g.bf.iter().filter(|m| m.ctrl != p && m.types & CREATURE != 0).count() as i32;
        let gone = n(self) - n(g);
        if gone <= 0 || g.bf.iter().any(|m| m.ctrl == p && self.def(m.card).r.exile_theirs) { return 0.0 }
        HOLD * gone as f32
    }
}
