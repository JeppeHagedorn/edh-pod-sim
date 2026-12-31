//! Battles (310): Sieges. One is a permanent of its controller's that an opponent protects: everybody but the protector can attack it, the protector's creatures block. Damage takes
//! defense counters off it (`Perm::charge`), and when the last one is gone it is exiled and its controller may cast its other face for nothing. In the engine its types are
//! `BATTLE`, two bits that no other card has together, so that whatever planeswalkers can be (attacked, any target) goes for it as well; filters tell the two apart (`kinds_fit`).
//! `Rules::siege` names the other face, `Perm::mark` is the protector. The converter (tools/from_forge.py) makes the cards; tests in src/tests/battles.rs. A child module of game.rs.
use super::*;
use crate::db::{BASIC, BATTLE};
use crate::human::yes_no;
use crate::say;

/// How much of what its other face is worth depends on the counters that are gone.
const PROGRESS: f32 = 0.7;

pub(crate) fn is_battle(types: u8) -> bool { types & (BASIC | LAND) == BASIC }
/// Do a filter's card types (all of `want`, none of `not`) fit these?
/// (Asked more often than anything else.)
#[inline(always)]
pub(crate) fn kinds_fit(want: u8, not: u8, types: u8) -> bool {
    if is_battle(types) { return kinds_fit_long(want, not, types) }
    want & types == want && (not & types == 0 || not & BATTLE == BATTLE && not & !BATTLE & types == 0)
}
/// A battle.
fn kinds_fit_long(want: u8, not: u8, types: u8) -> bool {
    let rest = types & !BATTLE;
    (want & BATTLE == 0 || want & BATTLE == BATTLE) && want & rest == want & !BATTLE && not & !BATTLE & rest == 0 && not & BATTLE != BATTLE
}

impl Game {
    /// Whom an attack on this planeswalker or battle is an attack on: its controller, or who protects it.
    #[inline]
    pub(crate) fn guard_of(&self, m: &Perm) -> u8 { if is_battle(m.types) { m.mark.unwrap_or(m.ctrl) } else { m.ctrl } }
    /// The player to protect p's new Siege. The pilot: whoever has least to block with, among equals the one with most life (nobody's attack should have to go elsewhere).
    pub(super) fn pick_protector(&self, p: u8) -> Option<u8> {
        self.opps(p).into_iter().min_by_key(|&q| (self.bf.iter().filter(|m| m.ctrl == q && self.can_block(m, 0)).map(|m| 2 + m.t.max(0)).sum::<i32>(), -self.pl[q as usize].life))
    }
    /// A Siege whose protector is out, or controls it by now, gets another one (704.5x).
    pub(super) fn new_protectors(&mut self) {
        while let Some(i) = self.bf.iter().position(|m| is_battle(m.types) && m.mark.is_none_or(|q| q == m.ctrl || !self.pl[q as usize].alive)) {
            let id = self.bf[i].id;
            if self.opps(self.bf[i].ctrl).is_empty() { return }
            self.choose_mark(id);
            if self.over || self.idx(id).is_some_and(|i| self.bf[i].mark.is_none_or(|q| q == self.bf[i].ctrl)) { return }
        }
    }
    /// The last defense counter is gone: exiled, then cast as its other face. A copy of a card has no other face.
    pub(super) fn defeated(&mut self, i: usize) {
        let v = self.view(i);
        let (p, front, owner) = (v.ctrl, v.real, v.owner);
        say!(self, "    {} is defeated", self.def(v.card).name);
        let back = self.def(v.card).r.siege.as_ref().filter(|_| front == v.card).map(|n| self.db.index[n]);
        self.leave(i, How::Exile);
        let Some(back) = back else { return };
        // (it may have gone elsewhere: somebody exiles it with a void counter)
        let Some(k) = self.pl[owner as usize].gone.iter().rposition(|&x| x == front) else { return };
        if !self.pl[p as usize].alive || !self.castable_free(p, back) { return }
        let title = self.titled(p, || format!("Cast {} without paying its mana cost?", self.def(back).name));
        let useful = self.def(back).types & PERMANENT != 0 || self.takes_back(p, back);
        if !self.choose_may(p, &title, Some(back), |_| useful) { return }
        self.pl[owner as usize].gone.remove(k);
        self.named.four.siege = Some((back, front));
        self.cast_free(p, back, owner, After::Graveyard, false, false);
        self.named.four.siege = None;
        // (countered or resolved, it is the one card again)
        for q in &mut self.pl { for c in q.hand.iter_mut().chain(&mut q.gy).chain(&mut q.library).chain(&mut q.gone) { if *c == back { *c = front } } }
        let _ = yes_no;
    }
    fn takes_back(&self, p: u8, c: CardId) -> bool { self.def(c).r.needs.as_ref().is_none_or(|k| self.cond(k, &self.ctx(p, self.card_view(c, p)))) }
    /// Somebody lets this creature of theirs deal its damage as though it weren't blocked (Zilortha, Apex of Ikoria).
    pub(super) fn rammed(&self, i: usize) -> bool {
        self.any.named && self.bf.iter().any(|m| m.ctrl == self.bf[i].ctrl && !m.blank && self.def(m.card).r.rams.as_ref().is_some_and(|f| self.fits_at(f, i, m.ctrl, m.id)))
    }
    /// For the pilot: what a Siege is worth to its controller, by its other face and by how far it is.
    pub(crate) fn siege_worth(&self, m: &Perm, left: i32) -> f32 {
        let d = self.def(m.card);
        let Some(b) = d.r.siege.as_ref().map(|n| self.def(self.db.index[n])) else { return 0.0 };
        let full = if b.types & PERMANENT == 0 { 4.5 } else { b.engine + if b.types & CREATURE != 0 { 1.1 * b.p as f32 + 0.4 * b.t as f32 + 0.8 } else { 0.0 } };
        let all = d.r.charges.as_ref().map_or(4, |n| if let Num::Lit(n) = n { *n } else { 4 }).max(1);
        full.max(1.0) * if left <= 0 { 1.0 } else { 0.25 + (PROGRESS - 0.25) * (1.0 - left as f32 / all as f32).max(0.0) }
    }
    /// Pushes the damage of so many attackers at a battle beyond what it takes from its protector's life?
    pub(super) fn siege_gain(&self, i: usize, n: i32) -> f32 { let m = &self.bf[i]; if m.ctrl != self.active { return -1.0 } self.siege_worth(m, m.charge - n) - self.siege_worth(m, m.charge) }

    // ---- what single Sieges do
    /// A card with another face (or another card) on its back.
    pub(crate) fn two_faced(&self, c: CardId) -> bool {
        let d = self.def(c);
        d.back.is_some() || d.r.siege.is_some() || d.night.is_some_and(|n| self.def(n).types & (INSTANT | SORCERY) == 0) || d.half.is_some_and(|h| !d.r.half_mode && self.def(h).types & PERMANENT != 0) || !crate::db::other_faces(&d.r).is_empty()
    }
    /// Lazotep Convert: a creature card in any graveyard.
    pub(super) fn buried_body(&mut self, p: u8, b: Option<&'static Body>, own: bool) -> Option<CardId> {
        let mut of: Vec<CardId> = self.pl.iter().flat_map(|q| q.gy.iter().copied()).filter(|&k| self.def(k).types & CREATURE != 0).collect();
        of.sort();
        of.dedup();
        let worth = |g: &Game, k: CardId| { let d = g.def(k); d.engine + if b.is_some_and(|b| b.pt.is_none()) { 0.6 + 1.1 * d.p.max(0) as f32 + 0.4 * d.t.max(0) as f32 } else { 0.0 } - if d.legendary && !own && g.bf.iter().any(|m| m.ctrl == p && m.card == k) { 9.0 } else { 0.0 } - if d.r.harm.is_some() { 3.0 } else { 0.0 } };
        let k = self.choose_card(p, &match b { None => "Enter as a copy of which creature card? (A 4/4 black Zombie as well.)".into(), Some(b) if b.pt.is_some() => format!("Enter as a copy of which creature card? (A 4/4 {} as well.)", b.sub), _ => "Enter as a copy of which creature card?".to_string() }, None, true, &of, |g| (0..of.len()).filter(|&k| worth(g, of[k]) > 0.5).max_by(|&a, &b| worth(g, of[a]).total_cmp(&worth(g, of[b]))));
        // --- named7 ("when you do, exile that card")
        if let (Some(k), true) = (k, b.is_some_and(|b| b.exile)) { for q in 0..self.pl.len() { if let Some(j) = self.pl[q].gy.iter().position(|&x| x == of[k]) { self.pl[q].gy.remove(j); self.pl[q].gone.push(of[k]); break } } }
        k.map(|k| of[k])
    }
    pub(super) fn apply_battles(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        let m = me as usize;
        let about = Some(c.src.card);
        match fx {
            Fx::HandAway => {
                let hand = std::mem::take(&mut self.pl[m].hand);
                let until = self.turn + self.pl.iter().filter(|q| q.alive).count() as u32;
                let n = hand.len();
                say!(self, "    exiles {n} cards from hand (playable)");
                for card in hand { self.pl[m].exile.push(Playable { card, until, burn: 0, free: false, owner: me, any: false, by: 0 }) }
                self.draw(me, n as i32);
            }
            Fx::Impound => {
                let q = c.that;
                let of: Vec<CardId> = self.pl[q as usize].hand.iter().copied().filter(|&k| self.def(k).types & LAND == 0).collect();
                if of.is_empty() { say!(self, "    nothing to exile"); return }
                // (what costs most now is held up longest)
                let k = self.choose_card(me, "Exile which card? (Its owner may play it for {2} more.)", about, true, &of, |g| (0..of.len()).max_by(|&a, &b| g.want(q, of[a]).total_cmp(&g.want(q, of[b]))));
                let Some(k) = k else { return };
                let card = of[k];
                self.unseen(q, |g| if let Some(k) = g.pl[q as usize].hand.iter().position(|&x| x == card) {
                    g.pl[q as usize].hand.remove(k);
                    g.pl[q as usize].exile.push(Playable { card, until: u32::MAX, burn: 0, free: false, owner: q, any: false, by: names4::IMPOUNDED });
                });
                say!(self, "    exiles {} from {}'s hand (castable for {{2}} more)", self.def(card).name, self.name(q));
            }
            Fx::TwoOf { f } => {
                let (mut two, mut rest): (Vec<CardId>, Vec<CardId>) = (vec![], vec![]);
                while two.len() < 2 {
                    let Some(card) = self.pop_top(me) else { break };
                    if self.fits(f, &self.card_view(card, me), me, 0) { two.push(card) } else { rest.push(card) }
                }
                say!(self, "    exiles {}", self.list_names(&two));
                let mut cards: Vec<(CardId, u8)> = two.iter().map(|&k| (k, me)).collect();
                self.cast_one(me, &mut cards, 99, After::Graveyard);
                if self.over { return }
                let of: Vec<CardId> = cards.iter().map(|x| x.0).collect();
                if let Some(k) = self.choose_card(me, "Put which into your hand?", about, false, &of, |g| (0..of.len()).max_by(|&a, &b| g.want(me, of[a]).total_cmp(&g.want(me, of[b])))) {
                    let (card, _) = cards.remove(k);
                    say!(self, "    {} to hand", self.def(card).name);
                    self.pl[m].hand.push(card);
                }
                rest.extend(cards.into_iter().map(|x| x.0));
                self.rng.shuffle(&mut rest);
                self.to_bottom(me, rest);
            }
            Fx::TapTuck => {
                let mut mine: Vec<(bool, i32, u32)> = self.bf.iter().filter(|x| x.ctrl == me && !x.tapped && x.types & CREATURE != 0).map(|x| (self.active == me && self.phase == Phase::Main1 && self.can_attack(x), x.p, x.id)).collect();
                mine.sort();
                let mine: Vec<u32> = mine.into_iter().map(|x| x.2).collect();
                let worth = |g: &Game, i: usize| g.perm_value(i) * g.weights(me)[g.bf[i].ctrl as usize].max(0.2);
                let open = |g: &Game, n: i32| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl != me && g.bf[i].types & LAND == 0 && g.view(i).mv <= n && g.targetable(i, me)).collect::<Vec<_>>();
                // (each creature tapped costs a little: the best trade)
                let n = (0..=mine.len()).max_by(|&a, &b| { let v = |n: usize| open(self, n as i32).into_iter().map(|i| worth(self, i)).fold(0.0, f32::max) - 0.8 * n as f32; v(a).total_cmp(&v(b)).then(b.cmp(&a)) }).unwrap_or(0);
                let ids = self.choose_perms(me, "Tap which creatures?", about, |_| mine.clone(), 0, 99, |_| mine[..n].to_vec());
                for &id in &ids { if let Some(i) = self.idx(id) { self.bf[i].tapped = true } }
                let n = ids.len() as i32;
                say!(self, "    taps {n} creatures");
                let Some(i) = self.choose_perm(me, "Shuffle which into its owner's library?", about, false, |g| open(g, n), |g| open(g, n).into_iter().max_by(|&a, &b| worth(g, a).total_cmp(&worth(g, b)))) else { return };
                let Some(i) = self.targeted(i, me) else { return };
                say!(self, "    {}", self.goes(self.bf[i].card, self.bf[i].owner, How::Tuck, about));
                self.leave(i, How::Tuck);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
impl Game {
    pub fn between_steps(&mut self, on: bool) { self.aside = on }
}
