//! Named sets, numbers and conditions about them, filters: what an effect moved, remembered objects and players, the targets by number, what a cost paid.
//! Empty as yet: the place for step 2 of the plan in CLAUDE.md ("Covering more cards"). A child module of game.rs. Its variants of `Fx`, `Num`, `Cond` and `Ev`,
//! its fields and its arms go to the lines marked `// --- sets` in db.rs and game.rs, one arm for all of its effects (`=> self.apply_sets(fx, c)`), and
//! what has to be looked for goes by `Any::sets`: old tables never get here. Tests: src/tests/sets.rs; converter: the class in tools/forge_sets.py.
