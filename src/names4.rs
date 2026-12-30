//! The fourth round of cards by name: what a player or a creature can't do until later, mana that stays, protection from kinds of things, spells countered by what triggers
//! or enters, votes and secret choices, and effects of a card or two. What it remembers is `Four` (`named.four`, src/named.rs); the entries are in data/cards/common.json,
//! the tests in src/tests/names4.rs. A child module of game.rs.
use super::*;

/// What these rules remember.
#[derive(Clone, Default)]
pub(crate) struct Four {}

impl Game {
    pub(super) fn names4_cond(&self, k: &Cond, c: &Ctx) -> bool {
        match k {
            Cond::BeforeDamage => self.phase != Phase::Main2 && !self.end_step,
            // (whoever controls the creature; one that has left counts only if it was c's own)
            Cond::LegendHit => self.pl[c.ctrl as usize].hits.iter().any(|v| v.legendary)
                || (0..self.bf.len()).any(|i| { let m = &self.bf[i]; m.hit != 0 && self.is_legend(m) && self.opps(c.ctrl).iter().any(|&q| m.hit >> q & 1 == 1) }),
            _ => false,
        }
    }
    /// The life that equipping with this costs.
    pub(super) fn equip_life(&self, card: CardId) -> i32 { self.def(card).r.equip.as_ref().map_or(0, |q| q.life) }
}
