//! More things to trigger on, rules for attacks and blocks, and one place for each event that is replaced (damage, draws, life, tokens, counters, entering, skipped steps).
//! Empty as yet: the place for step 5 of the plan in CLAUDE.md ("Covering more cards"). A child module of game.rs. Its variants of `Fx`, `Num`, `Cond` and `Ev`,
//! its fields and its arms go to the lines marked `// --- events` in db.rs and game.rs, one arm for all of its effects (`=> self.apply_events(fx, c)`), and
//! what has to be looked for goes by `Any::events`: old tables never get here. Tests: src/tests/events.rs; converter: the class in tools/forge_events.py.
use super::*;

impl Game {
    /// Triggers on an event that `emit` doesn't look for by itself (behind `Any::events`).
    pub(super) fn emit_events(&mut self, _ev: Ev, _it: View, _that: u8, _n: i32) {}
}
