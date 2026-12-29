//! Counters of every kind, costs in parts, mana: a list of kind -> number beside `counters` and `charge`, only made when it is used.
//! Empty as yet: the place for step 4 of the plan in CLAUDE.md ("Covering more cards"). A child module of game.rs. Its variants of `Fx`, `Num`, `Cond` and `Ev`,
//! its fields and its arms go to the lines marked `// --- tally` in db.rs and game.rs, one arm for all of its effects (`=> self.apply_tally(fx, c)`), and
//! what has to be looked for goes by `Any::tally`: old tables never get here. Tests: src/tests/tally.rs; converter: the class in tools/forge_costs.py.
