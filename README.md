# edh-pod-sim

Simulates four-player Commander games between real decklists, to test a deck against a pod of precons.
Twelve precons (`"kind": "precon"` in the deck file) and nineteen decks built by hand (`"playgroup"`).

| slug | commander | win % |
|---|---|---|
| `lathliss` | Lathliss, Dragon Queen (Reign of Dragons) | 29.4 ± 1.8 |
| `giada` | Giada, Font of Hope (Calling All Angels) | 28.0 ± 1.9 |
| `sai` | Sai, Master Thopterist (Keen Engineering) | 20.5 ± 1.8 |
| `gisa` | Ghoulcaller Gisa (Wretched Ranks) | 13.0 ± 1.3 |
| `ghalta` | Ghalta, Primal Hunger (Tramplesaurus Rex) | 28.3 ± 1.8 |
| `satya` | Satya, Aetherflux Genius (Creative Energy, precon) | 17.3 ± 1.4 |
| `zaffai` | Zaffai, Thunder Conductor (Prismari Performance, precon) | 14.3 ± 1.4 |
| `borg` | the Borg (We Are the Borg, precon) | 17.8 ± 1.4 |
| `bello` | Bello, Bard of the Brambles (Animated Army, precon) | 22.7 ± 1.6 |
| `zinnia` | Zinnia, Valley's Voice (Family Matters, precon) | 18.5 ± 1.6 |
| `bumbleflower` | Ms. Bumbleflower (Peace Offering, precon) | 13.0 ± 1.2 |
| `hazel` | Hazel of the Rootbloom (Squirreled Away, precon) | 18.5 ± 1.6 |
| `gornog` | Gornog, the Red Reaper (Warriors) | 34.6 ± 2.1 |
| `hermes` | Hermes, Overseer of Elpis (Polymorph) | 22.8 ± 1.7 |
| `wort` | Wort, Boggart Auntie (Goblins) | 18.9 ± 1.5 |
| `sidisi` | Sidisi, Undead Vizier (Doomsday Excruciator) | 18.6 ± 1.7 |
| `brago` | Brago, King Eternal (flicker) | 48.5 ± 2.2 |
| `hapatra` | Hapatra, Vizier of Poisons (-1/-1 counters, Yawgmoth) | 34.4 ± 2.0 |
| `alexios` | Alexios, Deimos of Kosmos (goes round the table) | 33.5 ± 2.1 |
| `lightpaws` | Light-Paws, Emperor's Voice (Auras) | 44.4 ± 2.3 |
| `shigeki` | Shigeki, Jukai Visionary (endless Channel loop) | 30.5 ± 2.1 |
| `loki` | Loki, God of Lies (spells that steal their target) | 12.9 ± 1.3 |
| `magar` | Magar of the Magic Strings (spells that are creatures) | 18.9 ± 1.6 |
| `irenicus` | Jon Irenicus, Shattered One (gives its creatures away) | 9.2 ± 1.1 |
| `alena` | Alena, Kessig Trapper and Gilanra, Caller of Wirewood (partners; mana, then cascade and discover) | 17.3 ± 1.5 |
| `kastral` | Kastral, the Windcrested (Birds) | 24.2 ± 1.8 |
| `vren` | Vren, the Relentless (removal; what dies becomes Rats) | 42.0 ± 2.1 |
| `sephiroth` | Sephiroth, Fallen Hero (modified creatures attack as 7/5) | 20.3 ± 1.6 |
| `axonil` | Ojer Axonil, Deepest Might (burns all opponents out at once) | 45.3 ± 2.2 |
| `xyris` | Xyris, the Writhing Storm (wheels; what the others draw becomes Snakes) | 35.0 ± 2.0 |
| `ivy` | Ivy, Gleeful Spellthief (spells aimed at others are copied for her; mutate) | 21.8 ± 1.8 |

Win rates: 24,180 games in 2,015 random pods of all 31 decks, default pilot, every deck equally often (25% is even; about 3,100 games per deck, 95% intervals that count which opponents a deck happened to get). All of them were measured together, with the version of December 30, 2026. Five games had no winner.
Against the eight other precons, every three of them equally often (3,136 games each): Bello 26.3 ± 2.4, Hazel 21.0 ± 1.8, Zinnia 20.7 ± 1.9, Ms. Bumbleflower 14.8 ± 2.0.
Vren and Sephiroth are new here, Loki, Magar, Jon Irenicus, Alena and Kastral nearly so: the pilot probably plays most of them below their real strength.

## Brackets
Every deck has its Commander bracket (the system of [December 14, 2026](https://magic.wizards.com/en/news/announcements/commander-brackets-beta-update-december-14-2026)) in its file, with the reason: `"bracket"`, `"bracket_why"`. It is a judgement from what the
rules demand (Game Changers, fast mana, two-card combos that are meant), the plan of the deck and its measured speed. The page shows it on every deck, deals random pods by bracket and ranks the decks inside one.

What the owner of the decks has said stands above rules and measurements (`"decided"` in `data/brackets.json`): Light-Paws, Shigeki, Hapatra, Magar, Vren, Ojer Axonil and Xyris in 4, Wort, Loki, Gornog and Jon Irenicus in 3, Hermes, Sephiroth (without Farewell) and Ivy in 2, Sidisi 3 at most, Alexios and Brago 3 or 4.
Two-card combos are counted by the owner's rule: every nonland card that a combo can't do without counts, mana rocks and cards that untap lands too; lands and ordinary mana don't. So Brago with Strionic Resonator, which also needs
a Sol Ring or the like, is none. Assumed, not the owner's word: that a commander counts as one of the cards, that Alexios means Repercussion + Blasphemous Act as a way to win, and that Satya's Lightning Runner is not the plan.

| in doubt | among the decks of bracket 2 | of bracket 3 | of bracket 4 | so |
|---|---|---|---|---|
| `brago` | | 55.4 ± 1.7 | 26.0 ± 1.6 | 4 |
| `vren` | | 52.9 ± 1.7 | 39.2 ± 1.7 | 4 |
| `alexios` | | 57.9 ± 1.8 | 17.0 ± 1.3 | 4 |
| `sidisi` | 24.1 ± 1.5 | 21.7 ± 1.4 | | 2 |
| `axonil` | | 50.9 ± 1.8 | 25.8 ± 1.5 | 4 |
| `ivy` | 25.5 ± 2.3 | 26.1 ± 2.7 | | 2 |

These trials are older than the measurement of all 31 decks below: they were made before the four Bloomburrow precons were in bracket 2 and before removal could take a creature that is only borrowed (Brago's, Vren's and Sidisi's among the decks of bracket 3, and Sidisi's in 2, also before Hermes and Sephiroth moved from 3 to 2).

Win % in 3,000 games or a few more in each field (Ivy: 1,000), against every three of its decks equally often, seats rotated (`--try`).

| bracket | deck | win % inside the bracket | first opponent out / win, nobody in the way | win %, common field | what sets it |
|---|---|---|---|---|---|
| 2 Battlecruiser | `lathliss` | 37.4 ± 3.5 | turn 7 / 9 | 30 | precon |
| 2 Battlecruiser | `giada` | 34.4 ± 3.4 | turn 7 / 9 | 28 | precon |
| 2 Battlecruiser | `ghalta` | 34.2 ± 3.4 | turn 6 / 8 | 25 | precon |
| 2 Battlecruiser | `ivy` | 31.0 ± 3.3 | turn 6 / 8 | 22 | the owner's word; no Game Changer; an even share among the decks of bracket 3 too (26%) |
| 2 Battlecruiser | `bello` | 26.3 ± 3.1 | turn 7 / 8 | 23 | precon |
| 2 Battlecruiser | `sidisi` | 26.2 ± 3.2 | turn 9 / 11 | 22 | Doomsday Excruciator, slow; 22% among the decks of bracket 3 |
| 2 Battlecruiser | `sai` | 26.1 ± 3.1 | turn 7 / 9 | 19 | precon |
| 2 Battlecruiser | `kastral` | 25.3 ± 3.1 | turn 8 / 9 | 20 | counterspells and sweepers would do in 3 |
| 2 Battlecruiser | `hermes` | 24.5 ± 3.1 | turn 8 / 11 | 23 | the owner's word; no Game Changer, slow; 34% among the decks of bracket 3 |
| 2 Battlecruiser | `borg` | 23.5 ± 3.0 | turn 8 / 9 | 17 | precon |
| 2 Battlecruiser | `sephiroth` | 22.2 ± 3.0 | turn 6 / 8 | 17 | no Game Changer since Farewell is in the sideboard; 32% among the decks of bracket 3 |
| 2 Battlecruiser | `zinnia` | 22.1 ± 3.0 | turn 7 / 9 | 19 | precon; Combat Celebrant and Helm of the Host (endless combats) are there by accident |
| 2 Battlecruiser | `hazel` | 21.6 ± 3.0 | turn 7 / 9 | 18 | precon |
| 2 Battlecruiser | `zaffai` | 16.4 ± 2.6 | turn 8 / 10 | 15 | precon |
| 2 Battlecruiser | `bumbleflower` | 14.5 ± 2.5 | turn 8 / 10 | 15 | precon |
| 2 Battlecruiser | `gisa` | 14.4 ± 2.5 | turn 8 / 9 | 13 | precon |
| 3 Clash | `gornog` | 53.6 ± 2.2 | turn 7 / 9 | 31 | the owner's word; fast attacks, extra combats; close to 4 by strength |
| 3 Clash | `wort` | 24.6 ± 1.8 | turn 7 / 8 | 18 | the owner's word; Entomb, combos of three cards or more (Conspicuous Snoop and Goblin Recruiter fetch their other two themselves) |
| 3 Clash | `satya` | 23.8 ± 1.9 | turn 7 / 8 | 18 | Farewell (a Game Changer) in a precon; Lightning Runner taken as a strong card, not the plan |
| 3 Clash | `loki` | 17.0 ± 1.6 | turn 9 / 14 | 12 | the owner's word, for its play patterns: steals the big threats in anybody's turn, table talk |
| 3 Clash | `alena` | 16.7 ± 1.6 | turn 6 / 7 | 16 | much mana early; 4 if Hellkite Charger + Shriekwood Devourer is meant as a combo |
| 3 Clash | `irenicus` | 14.0 ± 1.6 | turn 9 / 10 | 6 | the owner's word; gives its creatures away, slow; 4 if Exchange of Words + Archfiend of the Dross is meant as a combo |
| 4 High-Power | `lightpaws` | 37.8 ± 2.6 | turn 4 / 6 | 45 | the owner's word; Serra's Sanctum (fast mana), speed |
| 4 High-Power | `vren` | 37.6 ± 2.6 | turn 9 / 12 | 43 | strength: wins 53% among the decks of bracket 3; cheap removal and a growing army of Rats, no combo, no Game Changer |
| 4 High-Power | `brago` | 30.2 ± 2.4 | turn 8 / 9 | 47 | strength: wins 55% among the decks of bracket 3; loops of three cards or more |
| 4 High-Power | `axonil` | 29.5 ± 2.4 | turn 6 / 7 | 45 | the owner's word ("B4 seems right to me"); wins 51% among the decks of bracket 3; burns everybody out at once |
| 4 High-Power | `hapatra` | 23.5 ± 2.3 | turn 7 / 8 | 33 | the owner's word; Scurry Oak + Ivy Lane Denizen, Blowfly Infestation + Hapatra |
| 4 High-Power | `alexios` | 19.7 ± 2.2 | turn 5 / 6 | 35 | Repercussion + Blasphemous Act (taken as meant), Gamble; wins 58% among the decks of bracket 3, but only 20% here since the others may destroy him in their own turn |
| 4 High-Power | `shigeki` | 19.3 ± 2.1 | turn 6 / 6 | 29 | the owner's word; an endless loop is the whole deck; 3 Game Changers |
| 4 High-Power | `xyris` | 16.9 ± 2.1 | turn 7 / 7 | 32 | the owner's word; three Game Changers, no combo of two cards; wins 43% among the decks of bracket 3 |
| 4 High-Power | `magar` | 10.3 ± 1.6 | turn 7 / 8 | 18 | the owner's word; huge spells for free; Savage Beating again and again |

Inside the bracket: 3,000 games for each bracket, each deck equally often (about 750 games per deck in bracket 2, 2,000 in 3 and 1,300 in 4; "among the decks of bracket 3" in the last column is from the older trials above). Turns are medians of the deck's own turns against three players with nothing but lands (200 games). Common field: 480 games per deck (± 4) against the same 60 threes of random decks.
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
Filters are words (`creature you power>=4`, `non-Dragon`, alternatives with `|`; subtypes capitalised) and say what the card says: `opp` only where the card
means an opponent's. `foe` and `ours` in a condition are what the pilot waits for; a person may do otherwise. The full
vocabulary is the enums in `src/db.rs`.
An effect can say what it moved: `{"do": "track", "to": "graveyard", "fx": [{"do": "mill", "n": 4}]}`, and then `moved#creature` is how many of these were creature cards, `movedpower#any` their
power, `each moved` they themselves (`to`: graveyard, hand, exile, battlefield; `left` for what has left the battlefield, `excess` for damage beyond what was lethal). Numbers of others stand in braces: `that{hand}` (the
player it is about), `opps_max{#land you}`, `opps_if{life_lost >= 1}`; two numbers are compared as `that{#creature you} > #creature you`; `src_is equipped` asks about the source itself.

Cards that many decks play are in `data/cards/common.json`, whether one of the decks here has them or not. The parts made for the most played ones (`src/staples.rs`):
```json
"other": {"name": "for a blue card", "cost": "", "if": "not your_turn", "exile": {"f": "blue", "n": 1}}      another cost instead of the mana cost ("a_commander": you control one)
"bans": [{"mine": true, "acts": true}]                       opponents can't cast spells (`f`: these, `far`: not from hand), `mine`: in your turn, `acts`: nor use abilities
"mana": [{"n": 1, "c": "devotion", "burst": "{2}"}]          mana that costs mana; `c` may be "lands" (any type your lands could make), "among" (colours of what `among` names)
"guard": true                                                what the card does saves things: the pilot keeps it for an answer or a fight
{"do": "tax", "cost": "{2}", "fx": [...]}                    unless that player pays; several at once are one question
{"do": "forbid", "f": "noncreature"}                         opponents can't cast these this turn
```

What replaces an event, what watches it, and triggers that happen once more (the second half of the same file):
```json
"twice": [{"f": "creature legendary you"}, {"on": "die"}]    triggered abilities of these permanents happen once more; `on`: only those that "attack"ing or "die"ing creatures or a "land" that enters cause
{"on": "lost_life", "f": "opp", "do": [...]}                 a player loses life, by damage and by paying too ("amount"); also "searched", "any_tapped", "cards_left" and "card_left" (a graveyard), "pinged" (exactly 1 damage)
"draw_times": 2, "gain_times": 2, "lose_times": 2            so many times as much; `draw_cap`: opponents draw one card each turn, `wins_empty`: an empty library wins
"mints": [{"f": "creature", "times": 3}, {"name": "Food"}]   these tokens three times; one Food more with all that is created together
"growth": [{"f": "you", "times": 2, "all": true}]            counters of every kind; `costs`: those of costs and of the rules as well
"tap_more": ["creature you", "G"]                            one mana more for tapping these ("=": of a type it made, "H": of the chosen colour, if it made that)
"stat": [{"p": "#creature you", "star": true}]              a printed */4: base power, not a bonus
"fed": ["creature does:trigger", 0.4, 6]                     for the pilot: worth 0.4 for each such card of the deck, up to 6 (`Db::does`)
"springs": "search"                                          a creature with flash that waits for an opponent's search (or "draw")
```

What is played from the library and the graveyard, searches and returns (the last part of the same file):
```json
"permits": [{"lands": true}]                                 lands from the graveyard. `f`: spells that match, `top`: from the top of the library (which its player then knows)
"permits": [{"top": true, "lands": true, "f": "nonland", "life": true}]      ... for life instead of mana; `exile`: n other cards of the graveyard as well, `land`: a land card discarded
"permits": [{"lands": true, "f": "nonland noninstant nonsorcery", "each": true, "mine": true}]      one of each permanent type each turn (`once`: one card), only in its player's turn
"dredge": 3, "dredge_lands": 2                               instead of a draw; the second one for every land card in the graveyard
"harmonize": "{X}{G}{G}{G}{G}"                               from the graveyard for this, less the power of a creature that is tapped for it
"equip": {"aura": "creature", "grave": true, "doom": true}   an Aura that enters without a creature; its trigger {"do": "haunt", "f": "creature"} brings one from any graveyard
"ghost": true                                                (Aura) what it enchants returns when it dies or is exiled
"other": {"name": "bargained", "cost": "...", "besides": true, "sac": "..."}       a cost on top of the card's own
{"do": "raise_some", "f": "creature", "n": 2, "exact": true, "sac": "creature you"}    several from the graveyard, chosen first (`apart`: each with another mana value)
{"do": "summon", "f": "creature mv<=x", "gy": true}          from the library (or the graveyard) onto the battlefield
{"do": "once_may", "fx": [...]}, {"do": "may_sac", "f": "creature you other", "then": [...]}, {"do": "reveal_for", "f": "creature"}
```

The stack, combat, equipment, artifacts and copies (the end of the same file):
```json
"clone": "creature | artifact", "besides": {"types": "artifact"}      enters as a copy of one of these, whoever controls it, and is this as well: `sub`, `kw`, `counters` (so many more), `common` (not legendary), `spent` (only up to the mana spent on it)
"attack_tax_by": "#enchantment you"                          creatures can't attack you unless so much is paid for each; `spellbound`: not at all if an Aura of yours is on them
"walls_walk": "creature you"                                 these attack as though they didn't have defender (a filter may ask for "defender")
"taps_for": "artifact you", "taps_color": "U"                these can be tapped for {U}
"mana": [{"n": 2, "c": "G", "gain": 2}, {"n": 2, "c": "G", "wanes": true}]      2 life as well; or for a -1/-1 counter
"equip": {"cost": "{5}", "leader": "{3}", "alien": true, "loses": "flying"}     "equip commander", protection from the colours the deck doesn't have, a keyword less
"equip_free": "#artifact you >= 3"                           your Equipment has equip {0} while this holds
"equip": {"cost": "", "p": 1, "t": 1, "bestow": true}, "other": {"name": "bestowed", "cost": "{1}{G}"}      a creature, or an Aura as long as it is attached
"aim_life": 3                                                opponents' spells that target it cost so much life
"barren": true                                               a land without mana: none for an opening hand
{"do": "repel"}                                              (on "cast") a spell or a nonland permanent goes back to its owner's hand: any instant answers a spell then
{"do": "cull", "how": "destroy"}                             a creature type is named, all other creatures go
{"do": "gather"}, {"do": "decant"}                           counters of every kind stay behind when a creature leaves, and move to another
{"do": "more_combats", "main": true}                         (in an ability, too) another combat, and a main phase; the condition "first_combat" for "if it's the first combat phase"
```

Commanders with rules of their own (`any.leaders`, the last part of the same file):
```json
"pips": true                                                 for each {B} in any cost its controller may pay 2 life (the pilot only for what mana doesn't pay)
"offer": {"name": "evoke", "f": "Elemental noninstant nonsorcery", "cost": "{4}", "hand": true}      these spells may be cast for this instead; what then triggers is the first `lend`, on "kid"
"offer": {"name": "blitz", "f": "creature mv>=4", "less": "commander_casts", "blitz": true}          for their own mana cost, less so much: haste, sacrificed at the end step, and the triggers of the first `lend` are theirs
"ward_sac": "Food"                                           ward: sacrifice one of these
"sneak": "{U}{B}", "ninjutsu": true, "home_ninja": true      commander ninjutsu: from the command zone, without tax
"pair_mana": "token you"                                     two of these, tapped, make one mana of any colour
"crews": 2                                                   crews Vehicles as though its power were 2 greater
"less_acts": {"f": "Food you", "n": 1}                       their activated abilities cost {1} less
"one_free": "Elf you | Faerie you", {"do": "glean", "n": 2}  cards from an opponent's library, one of which may be cast for nothing each turn, up to so much mana value
"permits": [{"f": "nonland", "tossed": true}]                mayhem: from the graveyard, if it was discarded this turn
{"do": "rad", "who": "players"}                              a rad counter each; {"on": "milled"}: nonland cards were milled ("amount")
{"on": "rolled"}, {"on": "tempted"}, {"on": "chapter_done"}, {"on": "bent"}      a die ("amount"), the Ring, the last chapter of a Saga, earthbending and firebending
{"do": "fire", "n": 2}                                       firebending: {R}{R} until the end of combat
{"do": "turn_into", "name": "..."}, {"do": "emblem", "name": "..."}              another face; an emblem may have triggers now
```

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
Cards mapped by name, one after the other (`src/named.rs`, `src/names2.rs`, `src/names3.rs`, `src/named3.rs`, `src/names4.rs`, `src/dungeons.rs`, `src/battles.rs`), and the general parts of `src/late.rs`:
```json
{"on": "woke", "do": [...]}                                  a permanent becomes untapped, whenever and by whatever; "foils": something of a player's (`that_is_you`) counters a spell
"came#artifact you", "fellpower#creature you"                what entered, or the power of what died, together with what this triggered for (a trigger with "batch": true)
{"do": "for_came", "f": "token opp", "fx": [...]}            the same, one by one as "it"
{"do": "pay_up_to", "most": "amount", "fx": [...]}           {X}, but no more than that; the rest with X
{"do": "repeat", "fx": [{"do": "watch", "fx": [...]}, ...]}  again and again as long as something moves
"dyes": "all"                                                mana as though it were of any colour ("acts": for abilities of creatures only)
"apes": "creature you"                                       it has their activated abilities; `mana_too`: and the best plain mana ability
"prot_all": ["creature you", "BR"]                           protection from these colours; on Equipment "prot": "BR"
"less_also": [{"f": "blue", "n": 1}]                         a second reduction beside `less`
"equip": {"cost": "{99}"}                                    an Equipment without an equip ability: it is attached in other ways only
"echo_acts": ["any", "{2}"]                                  activated abilities of what matches are copied, for this cost if there is one
"soulbond": true, {"f": "creature paired", ...}              it can be paired; "paired" is it and that one, as long as those two are
"other": {"name": "blitz", "cost": "{1}{R}", "blitz": true}  another cost: haste, sacrificed at the end, and a card when it dies
"engines": true, "speed >= 4"                                start your engines, and max speed; "mayhem": "{2}{U}": from the graveyard in the turn it was discarded
"less_hues": ["tribe", "WUBRG"]                              less mana of these colours only; "defiles": ["green ...", "G"]: one {G} may be 2 life
"reddens": "land nonbasic"                                   these lands are Mountains and nothing else
{"on": "puts", "if": "that_is_you", "do": [...]}             a player puts counters of any kind on something or somebody (`amount`)
{"do": "pawprints", "n": 5, "of": [[1, [...]], [2, [...]]]}  modes at so many pawprints each, as often as they fit
"offer": {"name": "...", "f": "colorless", "cost": "{0}", "once": true, "hand": true}   one such spell each turn for {0} ("mine": in your turns, "near": not from graveyard or exile)
{"do": "lasts", "kw": "indestructible", "p": 1, "to": "each token you", "until": "next"}   until your next turn ("ever": as long as you control the source), for what matches now
{"do": "next_copies", "n": 1}                                the next instant or sorcery you cast this turn is copied
"room": ["Right", "Left // Right", "Left (locked)"]          a Room: what it is with other doors open; {"do": "unlock"} opens one, "opened" is the trigger (`amount`: 1, 2, and 3 for both)
"denies": ["creature opp", "flying"]                         they lose it and can't have it; "base_tough": ["creature opp", 1]
{"on": "hit_any", "sum": true, "do": [...]}                  X is the damage that those creatures dealt to the player
{"cost": "{3}", "untap": true, "do": [...]}                  {Q} in the cost of an ability; "untap_f": {"f": "creature", "n": 2}: untap two tapped creatures of yours
"loyal_twice": true                                          loyalty abilities twice each turn; "loyal_any": its own in every turn, at instant speed
{"do": "add_for", "n": 3, "ab": {"c": "any", "only": "creature", "lasts": true}}   mana that is only for creatures (until the turn ends)
"besides": {"also": "Entry", "noble": true}                  a copy that has the abilities of another entry, too, and is legendary
{"do": "elk", "to": "it", "sub": "Elk", "pt": [3, 3], "colors": "G"}   it loses all abilities and is that for good
"madness": "{1}{R}"                                          discarded, it may be cast for this; "returns": castable from exile, whoever put it there
"equip": {"cost": "{3}", "kind": ["Wizard", "{1}"]}          a cheaper equip cost for one kind of creature; "per_hue": less for each of its colours; "less_equip": all your equip costs
{"do": "flicker", ..., "later": true, "plus": true}          what comes back has a counter more; "every": all of them, nobody chooses
"besides": {"vanish": 3, "also": "Vanishing"}                a copy with time counters (not if what it copies has vanishing); "lone": of these card types and no other
{"do": "shape", ..., "next": true}                           until your next turn; {"do": "steal_cards", "next": true}: until the end of it
"damage": [{"who": "you", "by": "opp", "back": true, "do": [...]}]   prevented, and "it" is the source of the damage
{"cost": "{3}", "anyone": true, "do": [...]}                 any player may activate it; "sent": true: it enters under the control of an opponent
"twobrid": ["B", 3]                                          {2/B}{2/B}{2/B}; "mana": [{"n": 1, "c": "gates"}]: any colour that a Gate of yours could make
"from_home": "{1}{G}{W}{U}"                                  an ability of the commander in the command zone: onto the battlefield; "leads_tokens": 2: your commanders' controllers' creature tokens get +2/+2
"haze": true (with "marks": true, "cursed": "self")          the enchanted player has another upkeep after the first one of a turn
"raw_own": true, "sure_hits": true                           combat damage by your creatures, or any damage, can't be prevented
"one_block": true, "land_cap": true, "one_nonartifact": true rules for blocks and casting (Mirri; Lavinia; Ethersworn Canonist); "no_search": opponents can't search their libraries
{"do": "encode", "name": "..."}                              cipher: the creature has this entry's abilities; {"do": "cast_cipher", "name": "... (copy)"}: such a copy is cast for nothing
{"do": "late_combat"}, {"do": "end_turn"}                    another combat after the second main phase; the turn ends
{"do": "roll", "sides": 20, "plus": "maxpower", "of": [...]} a die with something added
"stung_you", "singular", "sunk", "unnamed:Tiamat"            (filters) dealt you combat damage this turn; no other permanent of its player has its name; put into that graveyard this turn; not of this name
"siege": "Awakened Skyclave", "charges": 3, "marks": true    a battle: an opponent protects it, and once its counters are gone it is cast as this (src/battles.rs)
{"do": "venture"}, {"do": "initiative"}, "if": "completed"   the next room of a dungeon ("rooms" of its entry), taking the initiative, having completed a dungeon (src/dungeons.rs)
"act": [{"cost": "{4}", "bends": true, ...}]                 waterbend: artifacts and creatures may be tapped for it; "unlike": 3: sacrifice three artifact tokens with different names
"price": {"behold": "Elf"}, "ninjas": "{2}{U}{B}"            an Elf is exiled as a cost and kept; creature cards in hand have ninjutsu for this
{"on": "scried"}, "surveiled", "foreseen" (either), "spread"    a player scries, surveils, proliferates (`amount`); "cycled" (`amount`: how many by that player this turn), "touched" (becomes a target), "explored", "swollen" (monstrous), "gone"
"marks": true, "cursed": "foe"                               enchant player: {"do": "damage", "to": "marked_player"}, "creature of_marked", "that_is_marked"; "self": the pilot takes itself, "opp": only an opponent
"aim_less": [{"f": "creature tapped", "n": 3}]               {3} less if it targets one ("of": for matching spells you cast; below 0: more); "hue_less": ["UU", "1 if ..."]: colours off
"thrift": {"f": "Equipment you", "equips": true, "all": true}   equip abilities cost {1} less; "cycles": cycling
{"do": "let_play", "until": "next_turn", "any": true}        you may play what was exiled just now ("free", "ever", "turn")
{"do": "shape", "to": "it", "strip": true, "pt": [1, 1]}     it loses all abilities and is 1/1 until end of turn
"station": {"n": 8}, "saddle": true, "bound": ["Other Face", false], {"do": "solve"}   Spacecraft, Mounts, day and night, Cases
{"do": "flips", "n": 5, "win": [...], "fx": [...]}           coins (X: how many were won; "until": until one is lost); "thumb": true: two for each, one ignored; {"on": "won"}
"kicker": "{6}", "bends": true                               waterbend for the kicker (or "multikicker": "{1}": X); "bends_n": 5: with every cast
"goads_all": "creature opp", "splits": "...", "flash_all": "..."   goaded as long as they match; your spells with split second; flash for everybody
"offer": {"f": "Dinosaur", "cost": "{2}{R}", "prowl": true}  prowl for others; "if": "prowl:Rogue" for a card of its own
"body": {"pt": [4, 4], "sub": "Hero", "exile": true}         it may enter as a copy of a creature card in a graveyard ({}: just so); "ooze": true: it has the abilities of all of them
{"do": "let_play", "until": "ever", "if": "...", "tied": true}   playable whenever that holds, as long as the source is there; "one": true: one of the cards just exiled
{"do": "suspend_card", "n": 4}, {"do": "time_travel", "n": 3}   a card from hand gets time counters; "ticking": what happens whenever a suspended card loses one
"milled", "strewn", "vanilla", "with:Hero"                   (filters) milled this turn; put into a graveyard from elsewhere than the battlefield this turn; without abilities; and a Hero as well
"paid:C", "paid:rock", "paid_all:BR", "dealt", "fallen"      (numbers) mana spent: colorless, from artifacts, of both colours; damage dealt to your opponents this turn; players who have lost
"birthing" n: look at the top n cards, then a creature for one of them, of a mana value at most one greater; "at_foes" (a filter): attacks an opponent or a planeswalker of theirs; "track" to "discarded": wherever it went
```
What a permanent is worth to the pilot while it stays (`value`) is worked out from what it does (`tools/forge_worth.py`): a guess, to be tried out for the cards a deck lives by.
Measured on Forge's 183 Commander precons, whose cards are mostly new to the project: with the cards mapped already 89% of the nonbasic cards of the
median deck work (61% before the building blocks of `src/blocks.rs`), 8 of its cards are left to map, and the commander is ready in 124 of the 183 (34
before). With the commander ready and at most ten cards left there are 85 (9 before), and the complete ones among them are decks finished by hand. Of all cards in Forge 70% work.
Another 1.3% of the printed cards work but for a line (71.0% whole); counted by how much they are played some 0.4% (an estimate, too), and that is not in the numbers here. Counted by how much they are played, about 91.6% of the cards in decks work (basic lands left out; an estimate: the number of decks comes from each card's EDHREC rank through 24 points where both are known). "Works" means everywhere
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
If cards are missing, "Ask for these cards" opens a new issue in this repository with their names filled in (and nothing else about the deck); whoever wants them sends it.
```
node tools/deck.mjs list.txt --out my.json           # the same on the command line
target/release/podsim run my.json,sai,wort,giada     # a deck file from anywhere
```
The cards come from the **library**, `data/library/`: every card of a checkout of Forge, converted by `tools/from_forge.py`.

| 33,855 cards of Forge (2026-12-27) | |
|---|---|
| made by hand (they always go first) | 3,167 |
| converted whole | 20,635 |
| converted but for a line or two: they play without it, and say so | 469 |
| not yet: **blanks** | 9,584 |

**But for a line.** A card that the converter refuses only for a line or two works without them: Vectis Gloves without their landwalk, Abolish at its full price only (`tools/forge_partial.py`, `data/library/parts.json`). It never counts as one that works whole. In the form, on the
deck's page and at the table it is marked (✂), with the missing line in the card's own words; opened, the card has that line crossed out. It stays refused when what is missing is a price, a drawback or a restriction (it would be better than the card), when the card is played for that line, when another line needs
it, and an instant or a sorcery may lack only one more way to cast it (not the copies of storm or gravestorm: they are its effect). The 500 most played of them were read by eye, and the verdicts are in `tools/partial.json`. As a commander such a card counts as one that doesn't work, but for the 30 that somebody has read and found fine there.
What a missing line costs: cards that work whole lost one line that this rule would let go. Three such cards, four copies each, went into decks of the page in the place of twelve of their nonland cards; same shuffles, same opponents, 600 games a deck and way. Points of win rate against the whole cards, 95% over the decks:

| twelve cards | first seeds (28 decks, 84 cards) | other seeds (16 decks, 48 cards) | together (26,400 games a way) |
|---|---|---|---|
| without a line | +0.5 ± 0.6 | +0.2 ± 1.3 | +0.4 ± 0.6 |
| stand-ins instead | +3.8 ± 1.3 | +4.4 ± 1.7 | +4.0 ± 1.0 |

So no loss is to be seen, and more than 0.02 points a card is unlikely on average. (The stand-ins win more than the whole cards because these were drawn at random and don't belong to the deck: what counts is how far off it is.) A single deck was off by about 1.6 points beyond the noise, with stand-ins by 5.
A card without a line counts as a third of a missing one: chosen on the first seeds, where it was 0.13 (-0.02 to 0.27) of the way, and careful on the others, too (0.05, -0.29 to 0.28).

A blank keeps its type and cost: lands and mana rocks make their mana, a creature is a body with its size (its mana value where the size varies) and keywords, everything else does
nothing. It is kept from being more than the card itself: no mana from a rock that stays tapped or has to be paid for otherwise, one mana from a land, no body of more than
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
python3 tools/forge_partial.py --forge ../forge "Vectis Gloves"   # what is missing, or why a card stays refused
python3 tools/partial_cost.py --forge ../forge --rank FILE   # what a missing line costs, in games
python3 tools/library.py --forge ../forge            # makes the library again (1-3 minutes); says what is new, changed or lost (--diff: only says it)
node tools/fuzz_library.mjs                          # random decks of converted cards: does one stop the engine?
node tools/test_deck.mjs; python3 tools/test_library.py
node tools/check_added.mjs [--phone]                 # adding a deck on the built page (Playwright)
```
The library is about 1.4 MB compressed and is loaded only when somebody adds a deck or has one. How far it goes: the lists of the 183 Commander precons that Forge has, put in as they are.

| Forge's 183 Commander precons | decks |
|---|---|
| no card missing: the twelve on the page | 12 |
| the commander works, at most ten cards missing: they get a win rate whatever takes their place (Token Triumph 3, First Flight 4, Land's Wrath 4⅓, Elven Empire 5 and others) | 27 |
| the commander works, 11 to 15 missing: a win rate with stand-ins, none if they are left blank | 41 |
| the commander works, more than 15 missing | 24 |
| the commander doesn't work | 79 |

(A card without a line is a third of a missing one here. In all 183 there are 132 of them; as missing cards the counts would be 27, 39, 26 and 79.) The median precon has 14 cards missing. Before the building blocks of `src/blocks.rs` and `src/bloom.rs` the four from Bloomburrow had 18 to 35 blanks each, their commanders among them.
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
