//! Permission to cast (who, what, from where, when, for what, how often), changed and alternative costs, keywords made of the other blocks.
//! Empty as yet: the place for step 7 of the plan in CLAUDE.md ("Covering more cards"). A child module of game.rs. Its variants of `Fx`, `Num`, `Cond` and `Ev`,
//! its fields and its arms go to the lines marked `// --- permits` in db.rs and game.rs, one arm for all of its effects (`=> self.apply_permits(fx, c)`), and
//! what has to be looked for goes by `Any::permits`: old tables never get here. Tests: src/tests/permits.rs; converter: the class in tools/forge_words.py.
use super::*;

impl Game {
    /// What a permission or a rule changes about the cost, in generic mana (behind `Any::permits`).
    pub(super) fn permit_cost(&self, _p: u8, _card: CardId, _from: From, _x: i32) -> i32 { 0 }
}
