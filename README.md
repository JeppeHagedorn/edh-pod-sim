# edh-pod-sim

Simulates four-player Commander games between real decklists, to test a deck against a pod of precons.
Twelve precons (`"kind": "precon"` in the deck file) and nineteen decks built by hand (`"playgroup"`).

| slug | commander | win % |
|---|---|---|
| `lathliss` | Lathliss, Dragon Queen (Reign of Dragons) | 29.5 ± 1.9 |
| `giada` | Giada, Font of Hope (Calling All Angels) | 26.9 ± 1.9 |
| `sai` | Sai, Master Thopterist (Keen Engineering) | 20.7 ± 1.6 |
| `gisa` | Ghoulcaller Gisa (Wretched Ranks) | 13.4 ± 1.3 |
| `ghalta` | Ghalta, Primal Hunger (Tramplesaurus Rex) | 28.7 ± 1.8 |
| `satya` | Satya, Aetherflux Genius (Creative Energy, precon) | 18.3 ± 1.5 |
| `zaffai` | Zaffai, Thunder Conductor (Prismari Performance, precon) | 12.7 ± 1.3 |
| `borg` | the Borg (We Are the Borg, precon) | 18.6 ± 1.5 |
| `bello` | Bello, Bard of the Brambles (Animated Army, precon) | 22.5 ± 1.7 |
| `zinnia` | Zinnia, Valley's Voice (Family Matters, precon) | 19.8 ± 1.8 |
| `bumbleflower` | Ms. Bumbleflower (Peace Offering, precon) | 14.9 ± 1.5 |
| `hazel` | Hazel of the Rootbloom (Squirreled Away, precon) | 19.6 ± 1.8 |
| `gornog` | Gornog, the Red Reaper (Warriors) | 33.1 ± 2.0 |
| `hermes` | Hermes, Overseer of Elpis (Polymorph) | 21.7 ± 1.5 |
| `wort` | Wort, Boggart Auntie (Goblins) | 19.6 ± 1.5 |
| `sidisi` | Sidisi, Undead Vizier (Doomsday Excruciator) | 20.8 ± 1.6 |
| `brago` | Brago, King Eternal (flicker) | 45.4 ± 2.1 |
| `hapatra` | Hapatra, Vizier of Poisons (-1/-1 counters, Yawgmoth) | 34.1 ± 2.0 |
| `alexios` | Alexios, Deimos of Kosmos (goes round the table) | 40.8 ± 2.1 |
| `lightpaws` | Light-Paws, Emperor's Voice (Auras) | 45.8 ± 2.0 |
| `shigeki` | Shigeki, Jukai Visionary (endless Channel loop) | 30.4 ± 2.1 |
| `loki` | Loki, God of Lies (spells that steal their target) | 13.7 ± 1.4 |
| `magar` | Magar of the Magic Strings (spells that are creatures) | 18.2 ± 1.4 |
| `irenicus` | Jon Irenicus, Shattered One (gives its creatures away) | 9.0 ± 1.0 |
| `alena` | Alena, Kessig Trapper and Gilanra, Caller of Wirewood (partners; mana, then cascade and discover) | 17.7 ± 1.4 |
| `kastral` | Kastral, the Windcrested (Birds) | 21.4 ± 1.5 |
| `vren` | Vren, the Relentless (removal; what dies becomes Rats) | 42.5 ± 2.2 |
| `sephiroth` | Sephiroth, Fallen Hero (modified creatures attack as 7/5) | 16.7 ± 1.5 |
| `axonil` | Ojer Axonil, Deepest Might (burns all opponents out at once) | 41.1 ± 1.3 |
| `xyris` | Xyris, the Writhing Storm (wheels; what the others draw becomes Snakes) | 29.8 ± 2.4 |
| `ivy` | Ivy, Gleeful Spellthief (spells aimed at others are copied for her; mutate) | 22.4 ± 2.2 |

Win rates: 20,016 games in 1,668 random pods of the 24 decks without `axonil` and the four from Bloomburrow, default pilot (25% is even; about 3,300 games per deck, 95% intervals that count which opponents a deck happened to get).
Ojer Axonil came later: 12,000 games in 600 random pods with the others as they were then. So did the four precons `bello`, `zinnia`, `bumbleflower` and `hazel`: 3,000 games each in 250 pods with three random others of the 28 decks without `axonil`. `xyris` and `ivy` are the newest: 2,000 games each in 200 random pods with the first 24 (Ivy's with Xyris among them). The others haven't been measured again with any of these seven at the table.
Against the eight other precons, every three of them equally often (3,136 games each): Bello 26.3 ± 2.4, Hazel 21.0 ± 1.8, Zinnia 20.7 ± 1.9, Ms. Bumbleflower 14.8 ± 2.0.
Sephiroth's list has changed since (Long-Bodied Grey Dog, Lightning Greaves, The Regalia; no Farewell): about 23% on a smaller sample. Vren and Sephiroth are new here, Loki, Magar, Jon Irenicus, Alena and Kastral nearly so: the pilot probably plays most of them below their real strength.

## Brackets
Every deck has its Commander bracket (the system of [December 14, 2026](https://magic.wizards.com/en/news/announcements/commander-brackets-beta-update-december-14-2026)) in its file, with the reason: `"bracket"`, `"bracket_why"`. It is a judgement from what the
rules demand (Game Changers, fast mana, two-card combos that are meant), the plan of the deck and its measured speed. The page shows it on every deck, deals random pods by bracket and ranks the decks inside one.

What the owner of the decks has said stands above rules and measurements (`"decided"` in `data/brackets.json`): Light-Paws, Shigeki, Hapatra, Magar, Vren, Ojer Axonil and Xyris in 4, Wort, Loki, Gornog and Jon Irenicus in 3, Hermes, Sephiroth (without Farewell) and Ivy in 2, Sidisi 3 at most, Alexios and Brago 3 or 4.
Two-card combos are counted by the owner's rule: every nonland card that a combo can't do without counts, mana rocks and cards that untap lands too; lands and ordinary mana don't. So Brago with Strionic Resonator, which also needs
a Sol Ring or the like, is none. Assumed, not the owner's word: that a commander counts as one of the cards, that Alexios means Repercussion + Blasphemous Act as a way to win, and that Satya's Lightning Runner is not the plan.

| in doubt | among the decks of bracket 2 | of bracket 3 | of bracket 4 | so |
|---|---|---|---|---|
| `brago` | | 55.4 ± 1.7 | 23.8 ± 1.5 | 4 |
| `vren` | | 52.9 ± 1.7 | 37.2 ± 1.7 | 4 |
| `alexios` | | 51.2 ± 1.7 | 28.6 ± 1.6 | 4 |
| `sidisi` | 24.1 ± 1.5 | 21.7 ± 1.4 | | 2 |
| `axonil` | | 50.9 ± 1.8 | 25.8 ± 1.5 | 4 |
| `ivy` | 25.5 ± 2.3 | 26.1 ± 2.7 | | 2 |

The percentages inside a bracket were measured before Hermes and Sephiroth moved from 3 to 2, before Ojer Axonil came to 4 and before the four Bloomburrow precons came to 2, except their own; those four have none yet.

Win % in 3,000 games or a few more in each field (Ivy: 1,000), against every three of its decks equally often, seats rotated (`--try`).

| bracket | deck | win % inside the bracket | first opponent out / win, nobody in the way | win %, common field | what sets it |
|---|---|---|---|---|---|
| 2 Battlecruiser | `ghalta` | 35.3 ± 2.6 | turn 6 / 8 | 27 | precon |
| 2 Battlecruiser | `giada` | 34.3 ± 2.6 | turn 7 / 9 | 28 | precon |
| 2 Battlecruiser | `lathliss` | 33.7 ± 2.5 | turn 7 / 9 | 25 | precon |
| 2 Battlecruiser | `sidisi` | 26.2 ± 2.4 | turn 9 / 11 | 19 | Doomsday Excruciator, slow; 22% among the decks of bracket 3 |
| 2 Battlecruiser | `kastral` | 24.9 ± 2.3 | turn 8 / 9 | 22 | counterspells and sweepers would do in 3 |
| 2 Battlecruiser | `sai` | 23.5 ± 2.3 | turn 7 / 9 | 18 | precon |
| 2 Battlecruiser | `ivy` | 25.5 ± 2.3 | turn 6 / 8 | 21 | the owner's word; no Game Changer; an even share among the decks of bracket 3 too (26%) |
| 2 Battlecruiser | `borg` | 22.1 ± 2.2 | turn 8 / 9 | 17 | precon |
| 2 Battlecruiser | `hermes` | 22.9 ± 1.4 | turn 8 / 11 | 25 | the owner's word; no Game Changer, slow; 34% among the decks of bracket 3 |
| 2 Battlecruiser | `sephiroth` | 20.5 ± 1.4 | turn 6 / 8 | 20 | no Game Changer since Farewell is in the sideboard; 32% among the decks of bracket 3 |
| 2 Battlecruiser | `zaffai` | 13.0 ± 1.8 | turn 8 / 10 | 16 | precon |
| 2 Battlecruiser | `gisa` | 11.5 ± 1.7 | turn 8 / 9 | 14 | precon |
| 2 Battlecruiser | `bello` | | turn 7 / 8 | 21 | precon |
| 2 Battlecruiser | `hazel` | | turn 7 / 9 | 18 | precon |
| 2 Battlecruiser | `zinnia` | | turn 7 / 9 | 16 | precon; Combat Celebrant and Helm of the Host (endless combats) are there by accident |
| 2 Battlecruiser | `bumbleflower` | | turn 8 / 10 | 15 | precon |
| 3 Clash | `gornog` | 49.3 ± 2.5 | turn 7 / 9 | 33 | the owner's word; fast attacks, extra combats; close to 4 by strength |
| 3 Clash | `wort` | 26.9 ± 2.2 | turn 7 / 8 | 20 | the owner's word; Entomb, combos of three cards or more (Conspicuous Snoop and Goblin Recruiter fetch their other two themselves) |
| 3 Clash | `satya` | 19.9 ± 2.0 | turn 7 / 8 | 17 | Farewell (a Game Changer) in a precon; Lightning Runner taken as a strong card, not the plan |
| 3 Clash | `loki` | 17.8 ± 1.9 | turn 9 / 14 | 11 | the owner's word, for its play patterns: steals the big threats in anybody's turn, table talk |
| 3 Clash | `alena` | 15.5 ± 1.8 | turn 6 / 7 | 17 | much mana early; 4 if Hellkite Charger + Shriekwood Devourer is meant as a combo |
| 3 Clash | `irenicus` | 10.9 ± 1.6 | turn 9 / 10 | 8 | the owner's word; gives its creatures away, slow; 4 if Exchange of Words + Archfiend of the Dross is meant as a combo |
| 4 High-Power | `vren` | 38.3 ± 2.3 | turn 9 / 12 | 43 | strength: wins 53% among the decks of bracket 3; cheap removal and a growing army of Rats, no combo, no Game Changer |
| 4 High-Power | `lightpaws` | 36.5 ± 2.3 | turn 4 / 6 | 45 | the owner's word; Serra's Sanctum (fast mana), speed |
| 4 High-Power | `alexios` | 26.3 ± 2.1 | turn 5 / 6 | 43 | Repercussion + Blasphemous Act (taken as meant), Gamble; wins 51% among the decks of bracket 3 |
| 4 High-Power | `brago` | 25.8 ± 2.1 | turn 8 / 9 | 43 | strength: wins 55% among the decks of bracket 3; loops of three cards or more |
| 4 High-Power | `axonil` | 25.8 ± 1.5 | turn 6 / 7 | 39 | the owner's word ("B4 seems right to me"); wins 51% among the decks of bracket 3; burns everybody out at once |
| 4 High-Power | `hapatra` | 24.2 ± 2.0 | turn 7 / 8 | 34 | the owner's word; Scurry Oak + Ivy Lane Denizen, Blowfly Infestation + Hapatra |
| 4 High-Power | `xyris` | 17.7 ± 2.2 | turn 7 / 7 | 27 | the owner's word; three Game Changers, no combo of two cards; wins 43% among the decks of bracket 3 |
| 4 High-Power | `shigeki` | 15.4 ± 1.7 | turn 6 / 6 | 31 | the owner's word; an endless loop is the whole deck; 3 Game Changers |
| 4 High-Power | `magar` | 9.2 ± 1.4 | turn 7 / 8 | 20 | the owner's word; huge spells for free; Savage Beating again and again |

Inside the bracket: 3,000 games each, seats rotated (Xyris 1,120, Ivy 1,320, and the others without them). Turns are medians of the deck's own turns against three players with nothing but lands (200 games). Common field: 480 games per deck (± 4) against the same 60 threes of random decks.
Read the figures with care: the pilot is no person. It plays Loki, Magar and Jon Irenicus below their strength; Brago, Vren and Hapatra win late or all at once (Vren needs opponents with creatures), so their median turn says little about how a game with them feels;
and nobody answers anything when nobody is in the way.
```
python3 tools/brackets.py [DECK]            # what the rules demand, speed, a proposal, the bracket it has
python3 tools/brackets.py --measure [DECK]  # the speed again; --within: win rates inside the brackets
python3 tools/brackets.py --try DECK --in 3,4 # the deck among the others of each bracket: where is its share even?
python3 tools/brackets.py --refresh         # Game Changers from Scryfall, and what changed; --spellbook DECK: two-card combos not listed yet
node tools/check_brackets.mjs # brackets on the built page (Playwright)
```

## Web page
https://edh.wouh.me/ runs the engine in the browser (WebAssembly, no server): watch a game, back a
winner, take a seat yourself, simulate a pod, browse the decks, explore what works together in them. Decks can be added by anyone, see [Any deck](#any-deck). Every push publishes it (`.github/workflows/pages.yml`).
```
python3 tools/build_site.py && python3 -m http.server -d site    # local copy (needs the wasm32-unknown-unknown target)
node tools/check_site.mjs                                         # the built engine against the command line
node tools/play_page.mjs --pod sai,wort,brago,giada --seed 5       # a whole game in the browser by the suggestions (Playwright)
```
In your seat you decide the opening hand, main phases, attacks, blocks, discards, targets of removal and damage, modes and
searches, optional costs and nearly every other choice, and everything at instant speed: counterspells, saving what is about to
go, answers to a combo, fights before and after blocks, the end of the others' turns. It asks only when there is a real choice and
a play you can pay for. You can pass for the turn, until your next turn (what aims at you still asks), or whatever happens; your own
turn always ends such a pass. After a spell of your own you are asked where a response matters (use a creature that Loki is about to untap,
sacrifice what your spell is about to kill); with "Hold priority" after each one, before its triggers and before it resolves. Attacks go for players or planeswalkers, and the page keeps to what must, can't or has to pay to attack.
You crew your Vehicles yourself: before your combat, or when you are attacked. Not possible: Venser returning a spell. The
pilot taps your mana, orders triggers and runs a loop that you start.
What can be chosen is lit on the table and in your hand; the suggestion is one click. Keys: Space the main button, H the suggestion, U undo,
E end the turn, A all attack, 1-9 the options, Esc clear. A long press (or a click on a card that isn't lit) reads a card.
Pilots: quick, or Monte Carlo (24 playouts per option at the table; 12 in Odds, for every seat or for one deck). Monte
Carlo thinks while the game is being shown. The suggestions in your own seat are always the quick pilot's.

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
  so it never sees the library order. One deck (Loki, `"duel"` in its file) plays the last opponent by three short playouts of each play.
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
An effect can say what it moved: `{"do": "track", "to": "graveyard", "fx": [{"do": "mill", "n": 4}]}`, and then `moved#creature` is how many of these were creature cards, `movedpower#any` their
power, `each moved` they themselves (`to`: graveyard, hand, exile, battlefield; `left` for what has left the battlefield, `excess` for damage beyond what was lethal). Numbers of others stand in braces: `that{hand}` (the
player it is about), `opps_max{#land you}`, `opps_if{life_lost >= 1}`; two numbers are compared as `that{#creature you} > #creature you`; `src_is equipped` asks about the source itself.

### Entries from Forge
`tools/from_forge.py` converts the card scripts of [Forge](https://github.com/Card-Forge/forge) (GPL-3.0) into such entries, from card names or
a deck list. Converted data comes from there, and the file it is written to says so (`source`); so this project is under the GPL-3.0, too
([LICENSE](LICENSE)). A card is converted only if every parameter of its script is understood; the others are refused with the part that fails.
```
python3 tools/from_forge.py --forge ../forge --deck list.txt --out data/cards/mydeck.json --oracle   # what is refused goes to stderr
python3 tools/forge_measure.py --forge ../forge            # against the entries made by hand, and on Forge's precon lists
python3 tools/forge_gaps.py --forge ../forge               # what is missing, by how many cards it would open; --decks: how complete each precon is
python3 tools/forge_decks.py --forge ../forge --out DIR    # the precons as decks to play (what is refused is a blank card)
python3 tools/test_from_forge.py                           # tests (no checkout of Forge needed)
```
What a permanent is worth to the pilot while it stays (`value`) is worked out from what it does (`tools/forge_worth.py`): a guess, to be tried out for the cards a deck lives by.
Measured on Forge's 183 Commander precons, whose cards are mostly new to the project: with the cards mapped already 79% of the nonbasic cards of the
median deck work (61% before the building blocks of `src/blocks.rs`), 17 of its cards are left to map, and the commander is ready in 81 of the 183 (34
before). With the commander ready and at most ten cards left there are only 24 (9 before), and the complete ones among them are decks finished by hand. Of all cards in Forge 59% work.
Another 2.8% of the printed cards work but for a line (59.3% whole); counted by how much they are played 2.1% (an estimate from EDHREC ranks, too), and that is not in the numbers here. Counted by how much they are played, 74.9% of the cards in decks work (basic lands left out; an estimate: the number of decks comes from each card's EDHREC rank through 24 points where both are known). "Works" means everywhere
here that the entry says what the card does and the engine does it, not that the pilot makes good use of it: it sees no use in milling opponents, for one (Maddening Cacophony).
Newly converted cards were read against their printed text at random, about 45 at a time: each reading but the last found one to four wrong conversions
(some 5%), which were repaired or refused together with everything of their kind; the last 40, and 40 of the cards that the latest parts opened, had none (95% interval: up to 5% wrong), but critics who looked for a kind of mistake instead of at random still found some, last eight kinds. So read what
matters for a deck. Of the hand-made cards that weren't looked at while it was written the converter does 57%, 79% of these the same way; the entries
that differ in the other half are the same rule in other words, or nearer to the text than ours. What is refused most: triggers and replacements that
last a turn, some triggers for spells, modal counterspells, votes, copies until end of turn; no single one of them opens many cards.

**Checked by machine.** Reading finds little, so four checks look for wrong cards: `tools/forge_mutate.py` (does every word of a script change the entry, also inside the values?), `tools/forge_text.py` (words, numbers,
costs, verbs, targets and timing of the printed text against the entry), `tools/forge_check/` (a sample of converted cards, weighted by how much they are played, played in Forge itself and here from one position with every choice made at random: the sets
of what can come of it have to be the same) and `tools/refuse.json` (cards whose script in Forge contradicts the card). Before the repairs 20 of
the 520 (3.8%) were wrong: ten could be cast or used without a target, ten did something else than the card says (Marshal's Anthem was kicked for {2} instead of {1}{W}, Basri's Acolyte put both counters on
one creature). All of that is mended at its cause, about 1,900 entries changed (nearly all only by asking for a target); in 160 cards drawn afterwards there were two more, both only about what a person may
decline, mended too. A second round with sharper checks (planted faults showed what slipped through) found 8 more among the 520, so 28 (5.4%) were wrong at first: seven were again castable or usable with
nothing to aim at, now modal spells and fights. 259 entries changed in the whole library and 6 cards are refused again; most of these faults came to light when one card for each effect, selector,
event, key and word of the library (about 1,000) was played in the same way. Today none of the 520 differs without a known reason; 19 differ by limits of the engine (`tools/forge_check/known.json`). For
96 of them (18%) at least one ability was never seen at work in a test position: those are covered by the other checks only. Two fresh draws of 160 cards after all repairs had one wrong card more (a land that came back
untapped, mended) and none. Larger ones after the next merge (two of 520, and two of about 1,000 with one card for each word) found nine more kinds, 34 cards in the whole library: Mind Shatter discarded nothing, Alesha's creature
came back without attacking, Auras sacrificed for something about "enchanted creature" did nothing. Mended, or refused (nine). So about one in two hundred of the cards drawn was still wrong before that, none of 160 drawn after it; expect some all the same, above all where a
test position shows nothing. The 823 cards that came with named sets, numbers and conditions (`src/sets.rs`) were all read and all played in both programs (a fifth of them show nothing there but the card itself): about a dozen kinds of mistakes came out and were mended or
refused before they got into the library, 27 that had been made by hand before say the same as the hand's entries, and a fresh draw of 160 cards of the whole library had no wrong one.
That doesn't make them right: of 60 drawn from these 823 afterwards (by how much they are played) and played in positions made for them three were wrong (5%, 95% interval 1 to 14%), Pantlaza among them, who discovered twice a turn.
The checks are blind to rules across two triggers and to several cards together. The three and nine more cards with the same causes are mended: two triggers or prices of one ability share "only once each turn" (Pantlaza, MACH-1, Chittering
Skitterling), what a spell's price sets off no longer changes what the spell remembers (Momentous Fall and four others), and nothing happens without a target (Armored Scrapgorger, Grimgrin, Stockpiling Celebrant). The pilot now also casts
counterspells with {X} (Syncopate and seven others), which it never did before. In a fresh draw of 160 cards none did anything that its text doesn't say, but adventures with {X} were always cast for 0 (Horn of Valhalla, An Unexpected Party):
mended. 26 of the 160 showed nothing but the card itself, 11 had parts that never showed.
One card more for each word of the library (1,188) showed four older ones that could never be used ("another creature card in your graveyard" found none, Corpse Hauler), mended.
Of the 1,145 cards that came with moves, choices and control (`src/moves.rs`) 60 were drawn in the same way: every entry said what its card says, but four (7%, 95% interval 3 to 16%) went wrong beside a clone, a token copy or a creature with shroud: a clone that
was exiled to return was lost, a token brought back the real card of its name. Two more of some 300 read besides were wrong by themselves (Puppet Master, String Puller; Scavenged Brawler). All mended at the cause, also in the older effects that shared it, and the pilot no longer
knows which opponent holds the card that Duress can take. The machine checks don't see such faults: the test positions have no clones and no second card of the kind.
```
python3 tools/forge_mutate.py --forge ../forge; python3 tools/forge_text.py --forge ../forge        # a minute each
python3 tools/forge_check/run.py --forge ../forge --work DIR --sample 520 --seed 7 --deep           # needs a built Forge (its jar with all dependencies) and a JDK
```

## Any deck
On the page, "Add a deck" takes a pasted list (Moxfield, Archidekt, Magic Online, Arena, Forge, plain text) and says at once what is wrong with it, how
many of its cards work, and which bracket the rules demand. Tables (`.csv`) with a column for the name are read too. Six lists are there to start from (`data/lists/`:
Commander precons that nobody has gone through by hand). A list can name its bracket (`Bracket = 4` above it: the owner's word). The deck can then do what the others can: odds against the precons, the playgroup, a bracket or any random
pod, a game to watch, a seat. It stays in the browser (localStorage); a link holds the whole deck. There is no server.
```
node tools/deck.mjs list.txt --out my.json           # the same on the command line
target/release/podsim run my.json,sai,wort,giada     # a deck file from anywhere
```
The cards come from the **library**, `data/library/`: every card of a checkout of Forge, converted by `tools/from_forge.py`.

| 33,855 cards of Forge (2026-12-27) | |
|---|---|
| made by hand (they always go first) | 1,877 |
| converted whole | 17,819 |
| converted but for a line or two: they play without it, and say so | 973 |
| not yet: **blanks** | 13,186 |

**But for a line.** A card that the converter refuses only for a line or two works without them: Sword of Fire and Ice without its protection, Force of Vigor at its full price only (`tools/forge_partial.py`, `data/library/parts.json`). It never counts as one that works whole. In the form, on the
deck's page and at the table it is marked (✂), with the missing line in the card's own words; opened, the card has that line crossed out. It stays refused when what is missing is a price, a drawback or a restriction (it would be better than the card), when the card is played for that line, when another line needs
it, and an instant or a sorcery may lack only one more way to cast it. The 500 most played of them were read by eye, and the verdicts are in `tools/partial.json`. As a commander such a card counts as one that doesn't work, but for the 35 that somebody has read and found fine there. Known and left: the
three Eldrazi that shuffle themselves out of the graveyard (Kozilek, Ulamog, Emrakul) can be brought back from it here.
What a missing line costs: cards that work whole lost one line that this rule would let go. Three such cards, four copies each, went into decks of the page in the place of twelve of their nonland cards; same shuffles, same opponents, 600 games a deck and way. Points of win rate against the whole cards, 95% over the decks:

| twelve cards | first seeds (28 decks, 84 cards) | other seeds (16 decks, 48 cards) | together (26,400 games a way) |
|---|---|---|---|
| without a line | +0.5 ± 0.6 | +0.2 ± 1.3 | +0.4 ± 0.6 |
| stand-ins instead | +3.8 ± 1.3 | +4.4 ± 1.7 | +4.0 ± 1.0 |

So no loss is to be seen, and more than 0.02 points a card is unlikely on average. (The stand-ins win more than the whole cards because these were drawn at random and don't belong to the deck: what counts is how far off it is.) A single deck was off by about 1.6 points beyond the noise, with stand-ins by 5.
A card without a line counts as a third of a missing one: chosen on the first seeds, where it was 0.13 (-0.02 to 0.27) of the way, and careful on the others, too (0.05, -0.29 to 0.28).

A blank keeps its type and cost: lands and mana rocks make their mana, a creature is a body with its size (its mana value where the size varies) and keywords, everything else does
nothing. It is kept from being more than the card itself: no mana from a rock that stays tapped or has to be paid for otherwise (Mana Vault, Mox Diamond), one mana from a land, no body of more than
its mana value plus one in power (a 12/12 for one mana has a price that isn't known), and a God is no creature. Blanks are counted and named wherever the deck or a result of it is shown: such a deck is likely better than its result.

**Stand-ins.** Something else can take the place of the missing cards; the form and the page of an added deck have a switch for it, and it goes along with the deck when it is kept or sent as a link:
"Basics and cyclers" (`mix`, the default: a missing land or what makes mana is a basic land, any other card has only "{1}, discard this: draw a card" and is never cast), "Cyclers only" (`cyclers`) or "Leave them blank" (`blanks`).
On the command line: `node tools/deck.mjs list.txt --fill mix|cyclers|blanks`. A stand-in is called "Forest (for Amonkhet Raceway)" or "Cycler (for Fact or Fiction)", at the table, in the log and in the suggestions, and has a plain face
instead of the real card's picture. Names that nobody knows count as missing cards and get cyclers, up to 100 cards. A commander never gets a stand-in. Which is nearest to the truth: random cards of the 24 decks
were hidden (four draws for each deck and number, half of them first among cards that the converter can't read; for 5, 8 and 15 cards the first three columns have four more, drawn afresh as a check) and filled in, 51,000 games, against the full deck with the same pods and seeds. Points of win rate against the full deck, 95%:

| cards hidden | blanks | cyclers | mix | left out (a smaller deck) | all basic lands |
|---|---|---|---|---|---|
| 3 | -0.7 ± 1.2 | -1.2 ± 1.5 | -1.1 ± 1.7 | -2.5 ± 3.0 | |
| 5 | -1.0 ± 1.1 | +0.3 ± 1.5 | +0.3 ± 1.4 | -0.5 ± 3.1 | |
| 8 | -2.7 ± 1.2 | -0.5 ± 1.6 | -0.1 ± 1.6 | -1.5 ± 2.3 | -0.6 ± 2.4 |
| 15 | -5.2 ± 1.6 | -2.6 ± 1.7 | -1.5 ± 1.9 | -1.6 ± 2.3 | -3.1 ± 2.3 |
| a card | -0.33 ± 0.10 | -0.13 ± 0.12 | -0.07 ± 0.13 | -0.14 ± 0.15 | -0.18 ± 0.14 |

So with three to five cards missing it makes no difference that these games show; from eight on blanks are too weak (cyclers are 2.2 ± 1.6 points better with 8 cards, 2.6 ± 1.6 with 15), and cyclers and the mix are about as good as each other. The commander was never among the hidden cards: a deck without its commander isn't measured by this.

A win rate of a deck with missing cards has its margin next to it: the noise of the games plus 1.5 points times the root of the number of missing cards (4 points for 8 cards; a careful judgement from these games, not an interval), and with blanks a word that it is about a third of a point per card too low. A card that lacks only a line counts as a third of a missing one, there and in the limit below.

**No win rate for a deck that is mostly not there.** When its commander doesn't work, or more than 15 of its cards don't (more than 10 if they are left as blanks), the page gives no win rate for that deck by itself, in the form, on the deck's page, in
the lobby (where it can't be backed for points either) and in Odds. It says why, and "Show it anyway" shows the number with the remark. Among the results such decks stand last, by name: their order would say what the number may not. Measured: decks whose unknown cards were made blanks fell from 24% to 6% of
their games on average, and the order among them was lost, so such a number says nothing about the deck, not even whether it is better than another. The other decks of its pod or ranking keep their
numbers with a word that they are off, too: they play against a deck that is weaker than the real one. Watching and playing such a deck is always possible.
```
python3 tools/forge_partial.py --forge ../forge "Sword of Fire and Ice"   # what is missing, or why a card stays refused
python3 tools/partial_cost.py --forge ../forge --rank FILE   # what a missing line costs, in games
python3 tools/library.py --forge ../forge            # makes the library again (1-3 minutes); says what is new, changed or lost (--diff: only says it)
node tools/fuzz_library.mjs                          # random decks of converted cards: does one stop the engine?
node tools/test_deck.mjs; python3 tools/test_library.py
node tools/check_added.mjs [--phone]                 # adding a deck on the built page (Playwright)
```
The library is about 1.4 MB compressed and is loaded only when somebody adds a deck or has one. How far it goes: the lists of all 184 Commander precons that Forge has, put in as they are.

| Forge's 184 Commander precons | decks |
|---|---|
| no card missing: the twelve on the page | 12 |
| the commander works, at most ten cards missing: they get a win rate whatever takes their place | 12 |
| the commander works, 11 to 15 missing: a win rate with stand-ins, none if they are left blank | 23 |
| the commander works, more than 15 missing | 35 |
| the commander doesn't work (one of them lacks only a line) | 102 |

(A card without a line is a third of a missing one here. In all 184 there are 161 of them; without them the same counts would be 12, 12, 21 and the median 17.) The median precon has 16 cards missing. Before the building blocks of `src/blocks.rs` and `src/bloom.rs` the four from Bloomburrow had 18 to 35 blanks each, their commanders among them.
Two-card combos of an added deck are only asked about (those that this page's own decks are judged by, and pairs from [Commander Spellbook](https://commanderspellbook.com)), never counted.
Forge's data and what is made from it are under GPL-3.0, like this repository; the page links to the licence.

How much is lost when nobody has looked at a card: six decks made by hand, with every card that converts (about 70%) replaced by its conversion, won 22.1% of 1,800 games instead of 24.4%
(-2.4 ± 2.0 points, same seeds).

## Synergies
`data/synergy/*.json` tags every card by hand from its oracle text: the themes it `feeds` and those it
`needs`, plus lines worth looking for and cards that get in each other's way. The engine doesn't read these; they are for people and
for checking the pilot.
```
python3 tools/synergy.py gisa     # every card tagged? themes and partners
python3 tools/line_use.py gisa    # how often each line comes together, what the sacrifice outlets take (--mc: with Monte Carlo)
python3 tools/card_use.py gisa    # per card: played, stuck in hand, win rate when drawn
python3 tools/tune_values.py gisa # tries other values for the deck's engine cards (about 20 minutes)
```

## What the engine leaves out
- No real stack: a spell can be countered once, then resolves; triggers resolve in order. Targets are picked on
  resolution, or as a spell is cast where something looks at them then (Loki, Zada, Ivy). Protective instants can answer targeting, sweepers and combat.
- No politics or deals.

## Mulligans
Each deck has a table (`"mulligan"` in its file) of what an opening hand is worth by lands, cheap spells and cheap mana sources. A hand
is kept if it is worth at least as much as the next mulligan; the first one is free. The card put on the bottom is the one whose
loss leaves the best hand. A deck without a table keeps 3-5 lands, or 2 with three cheap cards.
```
python3 tools/mulligans.py             # every deck (about 4 minutes; needs numpy); or name the new deck
```
Against the plain land count (one new seat, three old, fresh seeds, 72,000 paired games): +0.60 ± 0.27 points on average; Lathliss +1.2 ± 0.7,
Sai +0.9 ± 0.6, Gisa +0.7 ± 0.5, Giada +0.2 ± 0.6, Ghalta +0.1 ± 0.8. An earlier 32,000 games gave +0.48 ± 0.40. Only 33-48% of first
sevens are kept. The table is made for the default pilot, whose games last long: it likes expensive spells in the opening hand.


## Pilot strength (Lathliss mirror, seat 1 against three default pilots; 25% is even)
| seat 1 | win % |
|---|---|
| default pilot, against three `--greedy` ones (old: one card at a time) | 26.8 ± 1.1 |
| Monte Carlo (32 rollouts, 2 rounds) | 54.2 ± 6.3 |
| ... main-phase plays only | 52.5 ± 6.3 |
| ... attacks only | 40.4 ± 6.2 |
| ... hidden cards reshuffled before each search (a check that it doesn't peek) | 55.0 ± 5.6 |

Against the older greedy pilot, looking 4 rounds ahead (61.0 ± 4.8) was no better than 2 (62.0 ± 4.8).
The default pilot plays about 350 games/s on 4 cores. It is well short of good play, and about equally so for each deck. One deck with Monte Carlo (12 rollouts,
200 games) against three default pilots; 95% intervals:
| deck (the other three from Giada, Lathliss, Ghalta, Gisa) | default | Monte Carlo | odds |
|---|---|---|---|
| Gisa | 6.9 ± 0.9 | 15.5 ± 5.0 | ×2.5 |
| Sai | 13.1 ± 1.2 | 27.0 ± 6.2 | ×2.5 |
| Giada (with Gisa) | 30.7 ± 1.7 | 48.5 ± 6.9 | ×2.1 |

So compare decks with the same pilot in every seat, Monte Carlo when the difference matters.

## Next: tuning a deck, not only measuring it
Each is a question about a deck, answered by swapping cards and playing the same seeds (small differences need thousands of games):
- **Number of lands**: try ±1 to ±4 lands against the deck's weakest spells; also count games stuck on mana and games flooded.
- **Colour fixing against colourless mana**: matters most with several colours. Needs lands that make a choice of colours, payment that
  picks the right source, and mulligans that look at colours. Report how often a spell in hand has the mana but not the colours.
- **Tapped lands**: what one costs compared with a basic, by the turn it is played, and a pilot that plays it when the mana isn't needed.
- **Mana rocks**: how many, and at which cost (one, two or three mana), against more lands.
- **Removal and protection**: how many answers a deck wants, which threats go unanswered, how often protection saves something.
- **One-time card draw** (draw two or three) and
- **Repeatable effects** (a card or a Treasure every turn): worth per mana by the turn they are cast; the second kind needs time and
  a board that protects it, so the pod's speed decides.

The natural tool is one command: a deck and a category in, the best count and its interval out. Tags like those in `data/synergy`
can name the categories.
