# Developer notes
- See README.md for the design. Tests: `cargo test` (rules on hand-made positions, card conservation, repeatability).
- New deck: `tools/import_deck.py`, map its cards in `data/cards/<deck>.json`, `podsim cards SLUG` lists what is missing.
  Look at the oracle text in `data/oracle.json`; don't map from memory. Every deviation from the rules goes in the card's `note`; a play the pilot never considers, or a choice it always makes the same way, in `play`.
  A choice made as something resolves goes through `try_each` (each option on a copy, best position wins), not a rule per card.
- A rule that any card needs goes in the engine generally (an `Fx`, `Ev`, `Cond`...), with a test.
- Copies made to try something (`probe`, `determinized`) must set `hidden`: they draw random cards, never the real ones.
- Pilot changes: measure one new seat against three old (`--greedy` is the pattern) on thousands of games.
- `--focus 0` (no targeting of the leader) gives the first seat 37% in the mirror; 1.5 and 4 give 26-27%.
- A person's choices (`src/human.rs`): in place of the pilot's own choice write `choose_card` / `choose_hand` / `choose_perm` / `choose_mode` / `choose_may` /
  `ask_each` (a `try_each` with the options in words) / `choose_some` (several), with the pilot's choice as the hint closure (it only runs when it is needed; it must
  not change anything). They return the hint at once for everyone else and in copies. Lists cut short for speed (`truncate`) are cut for the pilot only
  (`if !self.is_human(p)`); a library is never shown in its order. After a question the game is `over` but the code runs on: a loop must end then too.
  `'#'` in a title becomes what the options are (creature, land, ...). More of them for one job each: `aim_perms`, `aim_removal`, `aim_damage`, `divide`, `sift`
  (scry, surveil), `choose_back` / `choose_grave`, `search_pick`, `ask_pair`, `choose_number`, `may_discard`. A loop or combo that has been started asks nothing (`runs_itself`).
  A new test of a choice goes into `src/tests/seat_choices.rs` (`other`: that question answered otherwise, all else by the hints).
  Windows at instant speed are in `src/respond.rs`: `human_counter`, `human_rescue` (one for everything that saves a permanent or still uses it; the pilot's rules for
  that are spread over `respond_sac`, `save`, `respond_protect`, `step_aside`), `human_wipe` (call it before anything that takes many at once), `human_breaks`,
  `human_tricks` (opens only if a play changes the fight, `stirs`), `human_end`. With a person at the table a spell's one target is chosen as it is cast (`declare`), so that
  the question can name it. `cargo test --profile quick how_many_questions -- --ignored --nocapture`: questions a round.
  `src/tests/seat.rs` plays whole games by the hints and at random (`many_seats` for hundreds, all decks).
- Web page: `web/` (page), `src/web.rs` (requests), `src/human.rs` (a person's seat: the game is replayed from the seed with
  the list of moves and stops at the first open decision). `web.rs` keeps the game as it was before each turn (`SAVED`) and goes on from
  the last one that the moves agree with; `check_site.mjs` compares that with a replay from the start (`fresh`). After adding a deck run `tools/images.py`; then
  `tools/build_site.py` and `tools/check_site.mjs`. The log's wording is parsed in `web/app.js` (`line`).
- What binds an attack (must, goaded, can't, limits, taxes) is in `Ask::Attack`, from `attack_targets` and `forced_ids`; the engine still puts
  every answer through `settled` and says in the log what it changed. A planeswalker as a target is `WALKER` + its id. Vehicles: `Action::Crew`.
- An ability's button says its line of the card (`act_line`; a test goes through every card). Removal mapped as `opp` for the pilot's sake is
  widened for a person where the card allows its own (`allowed`); "may" / "up to" is read from the sentence with the verb (`optional`).
- A person's questions on the page: `web/seat.js`. It says what is lit on the table (`light`), draws the panel (`views`), and turns clicks and keys into one move;
  `app.js` draws the table and calls it in `render`. A new kind of question or choice needs an entry in `light` and `views`; a suggestion is `hint`. A title and the texts of the options come from the engine and are shown as they are.
  A new choice, from end to end: `choose_*` in the engine where the pilot decides (with a test), nothing on the page as long as it is an act, pick, attack or block.
  `node tools/play_page.mjs [--phone] [--wild] [--pod ..] [--seed ..] [--shots DIR]` plays a whole game in the browser by clicking the suggestions (`--wild`: anything) (needs Playwright).
- Monte Carlo on the page: `Tape` (`src/human.rs`) records each choice; the page sends it back with the next request, which allows
  a few new decisions (`think`) and then stops. `check_site.mjs` checks that this gives the same game as one go.
- Attack search: `choose_attacks_freely` also moves single attackers (`depth == 0`), not in Monte Carlo playouts (`playout`).
- Tried and dropped: valuing engine cards by turns left times how much of the deck feeds them (-1.0 to -1.3 points), planning
  chains of sacrifices (-0.03), holding mana for Mind's Eye (+0.07).
- Card values (`value`) for Gisa and Sai were tuned with `tools/tune_values.py` (its ± is one standard error): Sai +4.75 points, mostly
  Propaganda 3 -> 7; Gisa +1.1, mostly her own value 5 -> 3 (so she is cast later). Tuned for the default pilot, against these five decks.
- Mulligans: `tools/mulligans.py` writes each deck's table; run it again when a deck's list changes a lot or the pilot does. `--oldmull SEATS`
  plays by the old land count, for paired comparisons (each player's mulligans use their own random numbers).
- Tuned values for the other three (12,000 fresh paired games each, 95%): Giada +1.27 +- 0.48, Ghalta +1.88 +- 0.50, Lathliss +3.23 +- 0.71.
- Blocks count a creature's mana (`stake`): Ilysian Caryatid no longer trades with a 1/1. Neutral (36,000 paired Ghalta games: 557 won, 553
  lost). Counting mana the same way when picking removal targets and sacrifices: -0.06 +- 0.15, dropped.
- Sweepers remove everything at once (`leave_together`): each dying creature sees the others die.
- Deck experiments: `--swap SEAT --cut 'A|B' --add 'C|D' --k N` replaces N library cards in the same shuffle; `"<Basic> (tapped)"` cards exist
  only for this. `tools/deck_lab.py` runs the questions for each deck, `data/roles.json` says which card is what.
- Several colours: `plan_colors` (exact: matching of mana to symbols, Signets and filter lands included; leaves the colours the hand needs).
  Decks of one colour still use `plan_from`, so their games don't change. `color_gain` says how much a hand gains from a land; land drops, searches
  and landcycling use it. `src/tests/colors.rs`. Lands shared by several decks are in `data/cards/common.json` (made from the oracle text).
- `Fx::CopyToken` / `copy_token`: token copies of permanents (`Perm.copy`; `until`: what happens at the next end step).
- Speed: `Game::refresh` has a quick path for permanents whose own text changes nothing (`Card.plain`); the tests compare it with the long way, so
  a new field that changes P/T, types or keywords must be in both (or switch `quick` off). Many copies of one lord are counted at once (`many`).
  Trials within trials are bounded (`TRIAL_LIMIT`). `podsim run ... --slow 1000` names the games that took over a second: run it over all pods after
  mapping a deck. `tools/pgo.sh` makes a build about 1.2-1.4 times as fast, for long measurements. A speed-up must not change any game (`--csv`, same seeds).
- `score`: a win or a loss is worth 1e6, more than any board (at 1000 a pilot with 190 creatures would rather not attack).
- Child modules of game.rs: `spells.rs` (casting from elsewhere, copies), `warriors.rs` (extra combats, cowards, dash, spree), `morph.rs` (reveal until,
  manifest, phasing, face-down cards). `Fx` and `Ev` are shared: look for an existing one before adding (Goad / GoadTheirs, BecomeCopy / BecomeCopyOf).
- A card may be mapped in one file only; lands and rocks that several decks play belong in `common.json`.
- Mulligan tables need about 80,000 hands per deck: made from 25,000 (default fit) they cost Gornog 3.9 +- 1.5 points and Hermes 2.4 +- 1.7 (far too
  many mulligans); with `--lam 300` they were no better than the plain rule. So the five newer decks have none. Check with `--oldmull 1`.
- Fast builds while mapping: `cargo test --profile quick` (45 s from nothing, seconds after a change). Same games as release.
- Combos (`src/combos.rs`, "combos" in `data/cards/*.json`): `need` ("Card / Alternative @ zone, zone"; default battlefield; ready = could use a {T} ability), `cost`,
  `if`, `spell` (can be countered), `do`, `worth`. Any deck with all the pieces gets it. The pilot is offered it as a play, values nearness (`combo_value`),
  and searches prefer missing pieces (`combo_gain`). An opponent's instant on a piece breaks it. `triggered` ones are started by `{"do": "combo", "name": ..}`.
  An infinite loop is a combo whose `do` is its result (`win_game`, `each_opp` damage, mana...); say in `note` what is skipped.
- Deck files may have `stash` (creatures of this mana value or more belong in the library: scry, discards, mulligan bottoms), `stash_max` (more of them in
  an opening hand: the free mulligan) and `seek` (the card searches are for). Hermes: +0.94 +- 0.91 (8,000 paired games over 4 pods); the mulligan rule itself is neutral.
- Tried and dropped: a bonus for keeping counterspell mana up in one's own turn (Hermes +0.49 +- 0.76, Sai +0.37 +- 0.57), other thresholds for countering (+0.15 +- 0.70).
- Shigeki's loop (`src/shigeki.rs`): which cards take part is data (`looped`: untap / regrow / modes / gift / reveal / role), `solve` works out whether a loop can
  start (production per round against its cost, opening and two whole rounds played through), `Action::Loop` plays it card by card so that opponents can answer.
  `endless` then looks for what wins: libraries drawn out (Peerless Recycling or Wear Down with a gift) or milled (Shriekhorn), else only mana. `loop_near` is
  the search's distance to it. After a change: `tools/check_shigeki.py` (against gex-solver) and `cargo test --profile quick shigeki_alone -- --ignored --nocapture`
  (turn of the loop with nobody in the way). Everything is behind `db.any_shigeki` / `deck.looper`: other pods' games don't change.
- Seven decks were mapped side by side and merged; where to look: `src/<deck>.rs`, `src/tests/<deck>.rs`, "<deck>" at the marker comments. What the merge taught:
  - The race of the libraries (`any.short`, Doomsday Excruciator) makes the pilot careful at 14 cards or fewer: give a test of a pod with Sidisi a library of 20 or
    more unless that is what it tests. `T::put` switches on what a card from another deck brings.
  - A card that goes to a graveyard: `to_gy` (Rest in Peace). One that enters from a library or graveyard: set `place` just before `enter` (Grafdigger's Cage).
  - What a cost sacrifices can't also make mana for it: `spared` / `alexios::spare` and `keeping`. An ability by number: `act_at` (copies, borrowed abilities).
  - Whoever holds a counterspell uses it on a spell that starts a combo (`in_combo`, `in_loop`; `wants_counter`).
- A game must be the same whatever other decks are loaded (the page loads all, the command line four): rules that are switched on go by `Game::any` (the decks at the
  table; `Any` in db.rs), never by `db.cards`; cards are numbered by name, since choices among equals go by the number. `the_same_game_whatever_else_is_loaded` and
  `tools/check_site.mjs` check it. A new deck then leaves the others' games (and shared links) alone.
- Monte Carlo reaches positions the default pilot never does: after a new deck, also play a few dozen `watch POD --mc 1,2,3,4 --rollouts 4` games for crashes.
- No end in sight: `play` stops a game without a winner once more than 150 permanents have been on the battlefield for eight turns (Satya's copies against Pariah
  on one of his own indestructible creatures). A combo entry that makes tokens needs a limit on all creature tokens, not on that token's name: others may turn them
  into something else. Where a game hangs: `gdb -p PID -batch -ex bt` (the release build has line numbers).
