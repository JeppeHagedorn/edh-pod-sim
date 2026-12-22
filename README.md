# edh-pod-sim

Simulates four-player Commander games between real decklists, to test a deck against a pod of precons.
First goal: the five mono-coloured Foundations Commander precons against each other.

| slug | commander | status |
|---|---|---|
| `lathliss` | Lathliss, Dragon Queen (Reign of Dragons) | mapped |
| `giada` | Giada, Font of Hope (Calling All Angels) | list imported |
| `sai` | Sai, Master Thopterist (Keen Engineering) | list imported |
| `gisa` | Ghoulcaller Gisa (Wretched Ranks) | list imported |
| `ghalta` | Ghalta, Primal Hunger (Tramplesaurus Rex) | list imported |

## Use
```
cargo build --release
target/release/podsim run lathliss,lathliss,lathliss,lathliss -n 2000      # win rates
target/release/podsim run ... --mc 1 --rollouts 32 --rounds 2              # seat 1 plays with Monte Carlo
target/release/podsim watch lathliss,lathliss,lathliss,lathliss --seed 3   # one game, play by play
target/release/podsim cards lathliss                                       # what is exact, approximated, missing
cargo test                                                                 # rules tests
```
Seats rotate with the seed, so every deck starts equally often. The same seed always gives the same game.
`--focus F` (default 1.5) is how much more players go after the strongest opponent (0: all opponents alike).

## How it works
- `data/oracle.json`: card facts (cost, type, text), imported by `tools/import_deck.py SLUG MTGJSON_NAME`.
- `data/cards.json`: what each card does, as data. `note` says where that differs from the real card.
- `src/db.rs` parses both (an unknown word is an error), `src/game.rs` has the rules, `src/pilot.rs` the decisions.
- The default pilot has no deck-specific code: it tries each legal play on a copy of the game and keeps the best
  score (board, mana, cards, life, minus the opponents' and the damage it is exposed to). Copies draw random cards,
  so it never sees the library order.
- Monte Carlo (`--mc`) plays the best few options out from positions with the hidden cards reshuffled.

## Mapping a card
Keyword lines ("Flying, haste") and basic lands are read from the oracle text. The rest, for example:
```json
"Lathliss, Dragon Queen": {
 "trig": [{"on": "enter", "f": "Dragon creature you other nontoken", "do": [{"do": "token", "name": "Dragon 5/5"}]}],
 "act": [{"cost": "{1}{R}", "combat": true, "do": [{"do": "pump", "p": 1, "to": "each Dragon creature you"}]}]}
```
Filters are words (`creature you power>=4`, `non-Dragon`, alternatives with `|`; subtypes capitalised). The full
vocabulary is the enums in `src/db.rs`.

## What the engine leaves out
- No real stack: a spell can be countered once, then resolves; triggers resolve in order. Targets are picked on
  resolution, so nothing is saved in response.
- Instants are cast in your own main phases or at the end of other players' turns, not during combat.
- No politics or deals; mulligans follow a simple land count.
