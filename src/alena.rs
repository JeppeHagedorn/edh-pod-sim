//! Two commanders (partner), and what Alena, Gilanra and their big spells do. A child module of game.rs.
use super::*;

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
        let second = self.deck(m.owner).partner == Some(m.orig.unwrap_or(m.card));
        let q = &self.pl[q as usize];
        if second { q.partner_dmg[m.owner as usize] } else { q.cmd_dmg[m.owner as usize] }
    }
}
