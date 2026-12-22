# Developer notes
- See README.md for the design. Tests: `cargo test` (rules on hand-made positions, card conservation, repeatability).
- New deck: `tools/import_deck.py`, map its cards in `data/cards/<deck>.json`, `podsim cards SLUG` lists what is missing.
  Look at the oracle text in `data/oracle.json`; don't map from memory. Every deviation goes in the card's `note`.
- A rule that any card needs goes in the engine generally (an `Fx`, `Ev`, `Cond`...), with a test.
- Copies made to try something (`probe`, `determinized`) must set `hidden`: they draw random cards, never the real ones.
- Pilot changes: measure one new seat against three old (`--greedy` is the pattern) on thousands of games.
- `--focus 0` (no targeting of the leader) gives the first seat 37% in the mirror; 1.5 and 4 give 26-27%.
