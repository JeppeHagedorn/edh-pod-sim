//! Rules with a duration that belong to no permanent, statics in layers, changed shapes, copies and gained control.
//! Empty as yet: the place for step 6 of the plan in CLAUDE.md ("Covering more cards"). A child module of game.rs. Its variants of `Fx`, `Num`, `Cond` and `Ev`,
//! its fields and its arms go to the lines marked `// --- lasting` in db.rs and game.rs, one arm for all of its effects (`=> self.apply_lasting(fx, c)`), and
//! what has to be looked for goes by `Any::lasting`: old tables never get here. Tests: src/tests/lasting.rs; converter: the class in tools/forge_lasting.py.
use super::*;

impl Game {
    /// The rules that last: after everything else in `refresh`, in the order of layers and then of time (behind `Any::lasting`).
    pub(super) fn refresh_lasting(&mut self) {}
}
