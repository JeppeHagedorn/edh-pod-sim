//! Targets, moves between zones, choices: several slots for targets, one move with all its parts in place of pairs of zones, cards and players chosen into a set.
//! Empty as yet: the place for step 3 of the plan in CLAUDE.md ("Covering more cards"). A child module of game.rs. Its variants of `Fx`, `Num`, `Cond` and `Ev`,
//! its fields and its arms go to the lines marked `// --- moves` in db.rs and game.rs, one arm for all of its effects (`=> self.apply_moves(fx, c)`), and
//! what has to be looked for goes by `Any::moves`: old tables never get here. Tests: src/tests/moves.rs; converter: the class in tools/forge_moves.py.
