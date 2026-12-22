# edh-pod-sim

Simulates four-player Commander games between real decklists, to test a deck against a pod of precons.
First goal: the five mono-coloured Foundations Commander precons against each other.

| slug | commander | status |
|---|---|---|
| `lathliss` | Lathliss, Dragon Queen (Reign of Dragons) | mapped |
| `giada` | Giada, Font of Hope (Calling All Angels) | mapped |
| `sai` | Sai, Master Thopterist (Keen Engineering) | mapped |
| `gisa` | Ghoulcaller Gisa (Wretched Ranks) | mapped |
| `ghalta` | Ghalta, Primal Hunger (Tramplesaurus Rex) | mapped |

## Web page
https://jeppehagedorn.github.io/edh-pod-sim/ runs the engine in the browser (WebAssembly, no server): watch a game, back a
winner, take a seat yourself, simulate a pod, browse the decks. Every push publishes it (`.github/workflows/pages.yml`).
```
python3 tools/build_site.py && python3 -m http.server -d site    # local copy (needs the wasm32-unknown-unknown target)
node tools/check_site.mjs                                         # the built engine against the command line
```
In your seat you decide main phases, attacks and blocks; instants at other times, targets and tricks are the pilot's.
The page uses the quick pilot, not Monte Carlo.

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
- `data/cards/*.json` (common + one per deck): what each card does, as data. `note` says where that differs from the real card, `play` where the pilot has a fixed way of using it.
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
  resolution. Protective instants can answer targeting, sweepers and combat.
- No politics or deals; mulligans follow a simple land count.

## Pilot strength (Lathliss mirror, seat 1 against three default pilots; 25% is even)
| seat 1 | win % |
|---|---|
| default pilot, against three `--greedy` ones (old: one card at a time) | 26.8 ± 1.1 |
| Monte Carlo (32 rollouts, 2 rounds) | 54.2 ± 6.3 |
| ... main-phase plays only | 52.5 ± 6.3 |
| ... attacks only | 40.4 ± 6.2 |
| ... hidden cards reshuffled before each search (a check that it doesn't peek) | 55.0 ± 5.6 |

Against the older greedy pilot, looking 4 rounds ahead (61.0 ± 4.8) was no better than 2 (62.0 ± 4.8).
The default pilot is about 900 games/s on 4 cores, one Monte Carlo seat about 4. The default is therefore well short
of good play: compare decks with Monte Carlo in every seat, or the result measures which deck forgives bad piloting.
