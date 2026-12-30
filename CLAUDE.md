# Developer notes
- See README.md for the design. Tests: `cargo test` (rules on hand-made positions, card conservation, repeatability).
- New deck: `tools/import_deck.py`, map its cards in `data/cards/<deck>.json`, `podsim cards SLUG` lists what is missing.
  Look at the oracle text in `data/oracle.json`; don't map from memory. Every deviation from the rules goes in the card's `note`; a play the pilot never considers, or a choice it always makes the same way, in `play`.
  A choice made as something resolves goes through `try_each` (each option on a copy, best position wins), not a rule per card.
- Brackets (`tools/brackets.py`, `data/brackets.json`, `data/speed.json`). A new deck gets its own so:
  1. `tools/brackets.py --spellbook DECK` names two-card combos that aren't listed yet (it sends the card names to Commander Spellbook). Put them into `combos` with `intended`: true (the deck is
     built for it: bracket 4 at least), false (an accident, or a precon as it was sold) or null (only the owner knows; it is then said in `bracket_why`).
     The owner's rule: every nonland card a combo can't do without counts, mana rocks and untappers too (lands and ordinary mana don't). Commander Spellbook lists such things as mere conditions, so go through
     the steps with the oracle texts; what takes more than the two cards gets `"needs": "what else"` and demands nothing. That a commander counts as one of the cards is our assumption, not the owner's word.
  2. `tools/brackets.py DECK` says what the rules demand (Game Changers, fast mana, combos, extra turns) and which cards to read for mass land denial. `--measure DECK`: speed with nobody in the way
     (`podsim run D,D,D,D --idle 2,3,4`) and against the common field (60 fixed threes of decks).
  3. Judge, and write `"bracket"` and `"bracket_why"` (one or two plain sentences, with the speed) into the deck file. Never below the rules (`build_site.py` refuses); above them for speed, strength or plan.
     In doubt between two: `--try DECK --in 3,4` plays it among the other decks of each; the bracket where it wins nearer to an even 25% is its own (Brago 55% / 28%: 4; Sidisi 24% in 2, 22% in 3: 2).
     The proposal is only turns and win rate (`FAST`, `STRONG`); it knows neither plan nor how well the pilot plays the deck (Loki and Jon Irenicus too low; Brago's slow loops win all the same; Magar's 4 and Loki's 3, for his play patterns, and Jon Irenicus's 3 are the owner's word).
  `decided` in `data/brackets.json`: `owner` is the owner's word (the brackets it leaves open, a deck each) and final: never change it, or such a deck's bracket, because of a measurement; the tool prints a conflict with the
  rules, and the build stops if a deck file says something else. `assumed` is what only we have taken for granted (Alexios' and Satya's combos, counting commanders): the owner may overrule it.
  After an update of the brackets: `--refresh` (Game Changers from Scryfall, says what changed; new ones need their category), the limits by hand from the article. `--within`: win rates inside each bracket.
  The field is drawn from the decks that are shown: with a new deck it is another field, so measure all of them again before comparing. Turns there are a deck's own (`Stats.turns`), not turn / 4 as in
  "last round" of `podsim run` and the page, which counts too few rounds once somebody is out. `tools/check_brackets.mjs`: badges, random pods and ranking on the page.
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
  One's own spell on the stack: `own_window` (before its cast triggers, after them; `Fx::Seize`, magecraft... wait aside meanwhile). It opens by itself only where a {T} ability can
  be used that what waits untaps again (`untapped_by`), or where the spell takes away its own target, the person's by now (`last_moment`); with `Move::Hold(true)` ("Hold priority" on the
  page: a move that answers nothing, so links and undo keep it) after each spell. Not for spells cast free while something resolves. `settle` opens it again after each trigger
  that has resolved while others wait (`between`, `next_window`; not between equal ones). With split second on the stack (`split_second`) there is no window, no copy and no answer to a cast trigger.
  `best_first` takes the mean of 12 draws and compares using it twice with using it once: whether to give the Defector up at all isn't its question
  (from a made-up position with 8 / 5 lands each, using him first won 201 / 169 of 2,000 paired games, letting it resolve 127 / 110; the score of the position alone says the opposite with 8). A pilot with Loki uses `best_first` there too (paired games against none of this: 3 of 1,000 differ, no winner).
  `src/tests/seat.rs` plays whole games by the hints and at random (`many_seats` for hundreds, all decks).
  What the pilot does by rules of its own, and what a person gets instead: `find_answer` -> `finders` are offered in `human_rescue` (`peril` makes the hint of the search and of
  the colour; the whole list is shown); `sweep_answers` -> `human_wipe` (damage and toughness are asked about where they are dealt, in `apply`; counters and edicts in
  `sweep_answers`; exile sweepers in `apply`, through `respond_sac`: every kind of sweeper asks); `Action::Swift` is not offered, its first step is the hint (`swift_first`); `keep_for_loop`, `keep_for_later`, `save_for_end_step`, `attack_first` and
  `patience` only shape hints (`main_hint`, `human_end`, `weighed_tricks`). `volley` has no hint: a person throws one by one.
  Not asked, on purpose: a counter or token more ("you may"), a card more while the library has 20 cards (`turns_down` asks about the rest: drawing from the last cards, exerting,
  turning an Equipment into a land), the creature type or colour named by Door of Destinies / Heraldic Banner / Pact of the Serpent, what is tapped for mana (tap it yourself first).
- Web page: `web/` (page), `src/web.rs` (requests), `src/human.rs` (a person's seat: the game is replayed from the seed with
  the list of moves and stops at the first open decision). `web.rs` keeps the game as it was before each turn (`SAVED`) and goes on from
  the last one that the moves agree with; `check_site.mjs` compares that with a replay from the start (`fresh`). After adding a deck run `tools/images.py`; then
  `tools/build_site.py` (it takes the names of functions out of the engine: 1.3 of 10.6 MB) and `tools/check_site.mjs`. The log's wording is parsed in `web/app.js` (`line`).
- What binds an attack (must, goaded, can't, limits, taxes) is in `Ask::Attack`, from `attack_targets` and `forced_ids`; the engine still puts
  every answer through `settled` and says in the log what it changed. A planeswalker as a target is `WALKER` + its id. Vehicles: `Action::Crew`.
- An ability's button says its line of the card (`act_line`; a test goes through every card). A filter says what the card says, about whose
  permanent it may be too (`no_target_is_narrower_than_the_card`): what the pilot wants is its own affair, see "Whose creature" below. "may" / "up to" is read from the sentence with the verb (`optional`).
- A person's questions on the page: `web/seat.js`. It says what is lit on the table (`light`), draws the panel (`views`), and turns clicks and keys into one move;
  `app.js` draws the table and calls it in `render`. Boxes that are drawn again after a click go through `redo`, which gives the keyboard's focus back.
  `Engine.batch` asks a worker for half a second's games at a time, `drop` starts one anew that is busy with a simulation nobody waits for (a table opens at once). The odds name a leader only when `leads`. A new kind of question or choice needs an entry in `light` and `views`; a suggestion is `hint`. A title and the texts of the options come from the engine and are shown as they are.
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
- Sweepers remove everything at once (`leave_together`): each dying creature sees the others die. "Each player sacrifices" too (101.4): all choose in turn order
  (`by_turn`), then everything goes (`go_together`); the same for discards (`discard_all`: a person chooses before it sees the others') and "for each opponent, exile up to one" (`held`).
- Deck experiments: `--swap SEAT --cut 'A|B' --add 'C|D' --k N` replaces N library cards in the same shuffle; `"<Basic> (tapped)"` cards exist
  only for this. `tools/deck_lab.py` runs the questions for each deck, `data/roles.json` says which card is what.
- Several colours: `plan_colors` (exact: matching of mana to symbols, Signets and filter lands included; leaves the colours the hand needs).
  Decks of one colour still use `plan_from`, so their games don't change. `color_gain` says how much a hand gains from a land; land drops, searches
  and landcycling use it. `src/tests/colors.rs`. Lands shared by several decks are in `data/cards/common.json` (made from the oracle text).
- `Fx::CopyToken` / `copy_token`: token copies of permanents (`Perm.copy`; `until`: what happens at the next end step).
- Speed: `Game::refresh` has a quick path for permanents whose own text changes nothing (`Card.plain`); the tests compare it with the long way, so
  a new field that changes P/T, types or keywords must be in both (or switch `quick` off). Many copies of one lord are counted at once (`many`).
  Trials within trials are bounded (`TRIAL_LIMIT`). `podsim run ... --slow 1000` names the games that took over a second: run it over all pods after
  mapping a deck. `tools/pgo.sh` makes a build about 1.2-1.4 times as fast, for long measurements. A speed-up must not change any game (`--csv`, same seeds; `--threads 1` when several runs share the machine).
  `Perm` has what every look at the battlefield asks for in its first 64 bytes, `Db::hot` the same of the card; a rule that few cards have and many places look for gets a bit in
  `rare` (`Game::rare`). `plan_colors` only builds its lists for the answer: whether a cost can be paid is `fits` (tests compare the two; with hundreds of mana this was 98% of some games).
- The stack: triggers within triggers go deep (`sephiroth,hapatra,wort,kastral --seed 6041003` needs between 2 and 3 MB; the release before Ojer Axonil passed it by a hair on the command line and failed on the page). Threads that play games get `STACK` (src/lib.rs),
  the page's engine the same from `tools/build_site.py`. A new place that starts threads needs it too.
- `score`: a win or a loss is worth 1e6, more than any board (at 1000 a pilot with 190 creatures would rather not attack).
- Child modules of game.rs: `spells.rs` (casting from elsewhere, copies), `warriors.rs` (extra combats, cowards, dash, spree), `morph.rs` (reveal until,
  manifest, phasing, face-down cards). `Fx` and `Ev` are shared: look for an existing one before adding (Goad / GoadTheirs, BecomeCopy / BecomeCopyOf).
- A card may be mapped in one file only; lands and rocks that several decks play belong in `common.json`.
- Mulligan tables need about 80,000 hands per deck: made from 25,000 (default fit) they cost Gornog 3.9 +- 1.5 points and Hermes 2.4 +- 1.7 (far too
  many mulligans); with `--lam 300` they were no better than the plain rule. So most decks have none (magar, loki, irenicus, alena and
  kastral neither: a table would take an estimated 60,000 CPU seconds a deck with today's pods). Check with `--oldmull 1`.
- Fast builds while mapping: `cargo test --profile quick` (45 s from nothing, seconds after a change). Same games as release.
- Combos (`src/combos.rs`, "combos" in `data/cards/*.json`): `need` ("Card / Alternative @ zone, zone"; default battlefield; ready = could use a {T} ability, able = could use one without: not detained; every piece whose activated ability the combo uses needs one of the two), `cost`,
  `if`, `casts` (cards in hand cast for real when it starts: each can be countered, each piece answered, in later rounds too while somebody could still answer: `open_answers`, at most `ROUNDS`), `recast` (a round casts the first piece from the graveyard and sacrifices it, both for real: any cost, any counterspell),
  `stopped_by` (`Laws`, and "quiet", "totem": what makes it impossible; a new combo needs a look at Rule of Law, Torpor Orb, Elesh Norn, Rest in Peace, Grafdigger's Cage,
  Cursed Totem...; `tests/combos.rs`), `do`, `worth`. Any deck with all the pieces gets it. The pilot is offered it as a play, values nearness (`combo_value`),
  and searches prefer missing pieces (`combo_gain`). An opponent's instant on a piece breaks it. `triggered` ones are started by `{"do": "combo", "name": ..}`.
  While a permanent makes a combo impossible it is worth `STOPPED` of its value, to searches and discards too unless the player holds what removes that permanent (`can_free`): 9 games won, 8 lost of 1,750 paired ones.
  An infinite loop is a combo whose `do` is its result (`win_game`, `each_opp` damage, mana...); say in `note` what is skipped.
- The last steps of a combo (`last_steps` in `src/combos.rs`, before the pilot ranks its plays): up to three plays (a missing piece, a search with each missing piece as its `quest`,
  mana, haste) after which a combo that can be paid for wins; also a loop that costs mana per round, as often as there is mana. Searches ask `winning_find` first (Seek, Fetch, Search,
  Tutor, StackLibrary): the find with which the game is won now, else one that completes a combo for the last end step. At most `LOOKS` positions, only within two missing pieces.
  A Monte Carlo seat takes them in its own main phase too (not in playouts), and the quick seats at its table play like at any other (`searches`; until then `mc.is_some()` took rules away from all four).
  A new effect that searches belongs in `finds` and must honour `quest`. The score alone sees one play ahead: a last piece in hand was worth little more than another creature.
- Deck files may have `stash` (creatures of this mana value or more belong in the library: scry, discards, mulligan bottoms), `stash_max` (more of them in
  an opening hand: the free mulligan) and `seek` (the card searches are for). Hermes: +0.94 +- 0.91 (8,000 paired games over 4 pods); the mulligan rule itself is neutral.
- Tried and dropped: a bonus for keeping counterspell mana up in one's own turn (Hermes +0.49 +- 0.76, Sai +0.37 +- 0.57), other thresholds for countering (+0.15 +- 0.70).
- Shigeki's loop (`src/shigeki.rs`): which cards take part is data (`looped`: untap / regrow / modes / gift / reveal / role), `solve` works out whether a loop can
  start (production per round against its cost, opening and two whole rounds played through), `Action::Loop` plays it card by card so that opponents can answer.
  `endless` then looks for what wins: libraries drawn out (Peerless Recycling or Wear Down with a gift) or milled (Shriekhorn), else only mana. `loop_near` is
  the search's distance to it. After a change: `tools/check_shigeki.py` (against gex-solver) and `cargo test --profile quick shigeki_alone -- --ignored --nocapture`
  (turn of the loop with nobody in the way). Everything is behind `db.any_shigeki` / `deck.looper`: other pods' games don't change.
- Getting to that loop (paired pods: Shigeki +5.92 +- 2.98 choosing, +4.53 +- 1.71 on 3,200 unseen games; the loop alone 0.3 turns sooner, 6.1 against
  gex-solver's 6.10): `Action::Swift` (cast + equip + use the commander's {T} ability in one play), creatures of a `looper` count half their body, a search in
  hand stands in for a missing piece (`wild` in `best_net`), digs are judged by the mean of 4 draws (`digs_deeper`) and by what they let it cast at once
  (`found_buys`), a Channel outside the loop sends the commander to the command zone, pieces and mana creatures attack only when a player could die (`stays_home`).
  Blocks: `easy` in `choose_blocks` (life for two rounds of every power on the table: life and trades count little, a trick is feared). By itself blocking less
  or more was neutral (-0.6 +- 1.0): most of its blocks are free or save its life.
  Tried and dropped: a mulligan table from 23,000 hands played alone (-0.026 +- 0.040 turns), Shigeki valued at 5.5 / 7 / 9 instead of 4 (+0.02 / +0.37 / +0.85
  turns), other weights of the graveyard, the hand and mana (0 to +0.1 turns), 8 or 20 draws for a dig (as good as 4).
- Seven decks were mapped side by side and merged; where to look: `src/<deck>.rs`, `src/tests/<deck>.rs`, "<deck>" at the marker comments. What the merge taught:
  - The race of the libraries (`any.short`, Doomsday Excruciator) makes the pilot careful at 14 cards or fewer: give a test of a pod with Sidisi a library of 20 or
    more unless that is what it tests. `T::put` switches on what a card from another deck brings.
    `draws_of` counts every draw that a permanent forces (upkeep, draw step, main phase, end step: `trigger_draws`), and `before_draws` runs before the upkeep's and before the end step's.
  - A card that goes to a graveyard: `to_gy` (Rest in Peace). One that enters from a library or graveyard: set `place` just before `enter` (Grafdigger's Cage).
  - What a cost sacrifices can't also make mana for it: `spared` / `alexios::spare` and `keeping`. An ability by number: `act_at` (copies, borrowed abilities).
  - Whoever holds a counterspell uses it on a spell that starts a combo (`in_combo`, `in_loop`; `wants_counter`).
- Mirrorform (Hermes, `src/mirror.rs`; what has to be looked for goes by `any.mirror`): `Fx::AllBecome` turns every nonland permanent into a copy for good (`stays`, not `turned`; `orig` is the real card, so it leaves as itself
  and a commander stays one: 21 damage, the word "commander" on the tile). Only what is printed is copied; counters, Auras, pumps, tapped and summoning-sick state stay. Loyalty and lore are no charge counters. The legend rule
  asks one question for all of them, with what each really is. Left out: a creature of the caster's that lies face down stays as it is, also when it is turned up later.
  - The pilot: `LEAST` = 60 is the gain, next attack counted, below which it isn't cast. Measured with the card in the opening hand of every game and paired with never casting it: 20 +3.1 +- 2.5,
    35 +5.8 +- 2.4, 50 +7.5 +- 2.2, 80 +7.4 +- 2.1 points (1,200 games each in six pods); 6 did nothing on 900 other games (its comparison was flawed: the other side still cast it in combat). 60 on fresh seeds: +6.9 +- 1.9 (1,500 games).
    One card of 99, so less in a real game: the list with it against the one with Insight +2.3 +- 2.1 (2,400 games, 23.8% to 26.0%; one block). Not worth it or neutral against 60: 110 (-0.8 +- 1.7), without `hold_mirror` (-0.6 +- 1.5), other `NOW` (1.0: -0.8 +- 0.7, 0.4: -0.2 +- 0.4), no answers (-0.1 +- 0.7).
    It is cast at the end of the turn before one's own (`hold_mirror` keeps the mana), at once when that is worth `NOW` of it, after blocks if that is better, and in answer to removal or a sweeper (`mirror_answer`).
  - In random pods of the shown decks (one block of 6,000 unless said otherwise, points of games won, 95%): Mirrorform for Insight +1.52 +- 0.59 (21.5% to 23.0%), +1.61 +- 0.53 on 8,000 others; against a card that does nothing Mirrorform
    +1.88 +- 0.56, Insight +0.37 +- 0.37. Insight against nothing by green decks at the table: none +0.49 +- 0.48, one +0.04 +- 0.63, two +1.00 +- 0.49, three +1.07 +- 0.54; Mirrorform is no worse than it even there (two +0.42 +- 0.76, three +0.72 +- 0.74).
    It resolved in 11% of games, on its own creature in 59% (half of all: Stormtide Leviathan, Sphinx of the Second Sun), 76% of those games won (56% of the same games with a blank), 62% by the end of its second own turn from then on.
    On the others' creatures 61% against 37%.
  - No giant left in library or on the battlefield: 4% of games, four in five of them with Sidisi at the table (her Doomsday Excruciator leaves six cards; 1% in pods without her), 13% won; Mirrorform was cast in 5 such games of 6,000 (against a blank +0.7 +- 2.1 there). It wins by coming on top of a giant, or from an opponent's.
  - Another cut instead of Insight (2,000 paired games for each of 47 cards, the best six and Insight on 6,000 fresh ones): The Regalia +1.82 +- 0.65, Insight +1.72 +- 0.61, Dispel +1.48 +- 0.61, Filter Out +1.33 +- 0.62, Long-Term Plans +1.22 +- 0.57,
    Scour for Scrap +1.18 +- 0.69, Meeting of Minds +0.75 +- 0.62. None is shown to be better or, but for Meeting of Minds, worse than Insight.
  - Candlekeep Inspiration in the same slot, among the first eight draws of every game (3,000): +2.60 +- 0.96 against a blank, Mirrorform +5.23 +- 1.20, so +2.63 +- 1.24 for Mirrorform.
  - `Deck.mirror`: searches look for it, not for `seek`, once the library has no `stash` creature left.
  - Insight is out of the list and stays mapped and tested (`src/tests/hermes_cuts.json`: the owner's sideboard card against green pods).
- Kastral (`src/kastral.rs`; what has to be looked for goes by `any.birds`): `snatch` + `Fx::Snatch` (Spell Queller, Aven Interrupter) sit where counterspells do and also stop a
  spell that can't be countered (`only_snatch`); whatever handles a countered card asks `caught` first. `aim_tax` is paid in `targeted` (only a spell: `by_spell`), `far_tax` in
  `spell_cost` and `cast_free`. `Player::aegis` (Perch Protection) holds the life total: `steady` puts it back before anybody is checked for 0.
  - Measured, not kept: attacks made up to reach two or three players, one sure attacker each (0.0 +- 1.0, 1,499 paired pods: `choose_attacks_freely` finds them, 47% of the games
    have a turn with two triggers), Queller and Interrupter as mere 2/3 and 2/2 fliers in the own main phase (-0.9 +- 1.1).
- Vren (`src/vren.rs`; what has to be looked for goes by `any.vren`): `Game::vanish` counts creatures that go to exile, by who controlled them, in one place (`put`; `pay` for one that
  is sacrificed for mana). `Num::Vanished` is that for the opponents. `exiled_instead` gives `VOID` for the Voidwalker (the card then goes to `Player::void`), `NOBODY` for Vren.
  `before_rats`: the triggers of the end step are on the stack, and whoever has a Vren among them may still act; a creature exiled then counts, one exiled in `end_step_instants` no longer does.
  `Game::bare` (Dress Down) and `Perm::numb` (Beastbinder) are part of `refresh`; `score` looks through `bare` (`dressed`), or removal in the same turn would look free.
  `disturb`: the card is its other face (`Card::night`) while it is cast and as a permanent, and itself again in every other zone.
  - `rats_due` (in `own`): the Rats that the next end step brings; `kin_loss`: what the others lose when a Rat goes. `too_soon`: removal before Vren is there costs `HOLD` for each creature.
  - Measured (paired games in random pods): `HOLD` 4 instead of 0: +1.7 +- 1.7 (1,500; 9 is no better). `RATS` (what a Rat to come counts for, against one on the battlefield): 0.4 instead of 0.8
    +3.0 +- 1.8, 0.2 instead of 0.4 +2.0 +- 1.7, 0 no different from 0.2. With more he spends an edict on three small tokens in the turn that Rankle or Talion could be cast.
    Vren's own `value` 10 instead of 6: -4.2 +- 1.9.
    Not shown either way, left alone: his `value` 3 instead of 6 (+1.1 +- 2.3). Before his tuning 37.5 +- 2.1% in random pods, after it 39.4 +- 2.0% on fresh seeds.
  - How the owner plays it (removal held and nearly every Rat sent: as before). `tribute_waits`: with Vren out and a way to cast it then (Leyline, Teferi, the Phantom, a Vial), an edict creature waits for an opponent's turn if the others would give up
    next to nothing now (`LITTLE`, the least creature of each). That is rare: an own turn with Vren, an enabler and an edict creature in hand came 53 times in 600 games, with a Vial 45 times. With Leyline and two of them put among the first cards (default
    pilot): always waiting -3.20 +- 2.41 (1,000 games; the mana goes to counterspells, the creatures act for another turn, Vren may be gone), edict instants too -4.10 +- 2.54, waiting for little +0.73 +- 0.87 (1,500), -0.20 +- 0.66 on fresh ones (3,000):
    neutral, kept as the owner's play. Waiting on in the others' turns for a better one: no gain.
    Dress Down (`dress_gain`: the position after it against the one without, less the card, mean of three trials): before a combat, with the attackers declared, before a permanent resolves (not other spells: their targets are only chosen as they resolve, and
    the pilot would seem to win by that), against combos and sweepers; from `DRESS` on, a person is asked from `DRESS_ASKS`. For the card alone only without a land in hand. Among the first cards: +1.07 +- 1.15 and +1.77 +- 1.24 (3,000 each; with 3
    instead of 2 +0.53 and +1.67). Cast for its card a turn earlier while no Rats are due: no gain. Talion's number is 2: -0.17 +- 0.62 and -0.40 +- 0.74 (3,000 each, Talion among the first cards) against counting what was seen: not shown to be worse, so
    the owner's word stands. All together in random pods +0.63 +- 0.62 and +0.33 +- 0.57 (3,000 each).
  - His owner's sideboard (Curiosity Crafter, Head of the Hunt, Hope of Ghirapur, Ringsight) is mapped, but not in the list: `src/tests/vren_side.json` is the list with the four in it, for the tests. Crafter stays in Kastral's file.
    `fate` is `exiled_instead` for a permanent that is really on its way: with Head of the Hunt (`hunts`) the creature's controller chooses which effect applies (616.1), so nobody lets him have a Wolf while Vren is there; against a
    void counter or a Zombie it is a question, by the mana value (`void_harm`). The Wolf is a trigger of its own (`Ev::Hunted`, which nobody emits). New code that takes something to a graveyard goes through `leave` / `go_together`.
    `Player::hushed` (Hope): by bit, whose next turn it waits for; `may_cast` and `no_spell` ask it. `silence_first` is the first thing in a second main phase, and only `quiet` says whom: hand size, mana, the deck's cards that nobody has seen.
    The Ring (`any.ring`): `Player::ring` counts to four, `Perm::ring` marks the bearer, `BEARER` is set by `refresh`; `View::legendary` and `is_legend` count it as legendary. Its triggers are those of the card "The Ring", which is in no zone (`ring_event`).
    `Fx::Tempt` tries every bearer together with the search that follows.
  - Measured with eight copies of the card in the list, to see anything at all (paired, 20 random pods): a silenced opponent worth `MISSED_SPELL` 3 instead of nothing -0.25 +- 0.50 (4,000) and -0.23 +- 0.57 (3,000, fresh): no gain shown, kept because it is
    what the card is for, and then only against somebody well ahead of the others; 6 costs -1.32 +- 1.21, a flier is worth more. The `RING` values instead of none: +6.50 +- 1.02 (4,000) and +5.40 +- 1.41 (2,000, fresh); three times as much +6.98 and +5.75, no
    clear difference. None of that is about whether the cards belong in the list.
  - Open: counterspells are stuck in hand at the end of 34 to 55% of the games they were
    drawn in; an attack with every Rat leaves no blockers. Karn's -2 is left out on the owner's word.
- Ojer Axonil (`src/axonil.rs`; all of it goes by `any.burn`): every damage to a player passes `dmg_player`, and there `raise_for` makes it his power (after what doubles or adds: the player who is dealt it
  orders the replacements, so doubling first is worth less to him); `raised` is the same as a question, for the pilot. `burnt` counts noncombat damage (`scorched`: by player, `seared`: by red sources, for the Temple) and
  emits `Ev::Burnt`. Lands that hurt who taps them (`Rules::barbs`: Manabarbs, Burning Earth): `pricks` says how much, `prick` deals it; whatever taps a land for mana has to call it. The damage comes before the spell: who dies of it (`dead_of_barbs`) casts and
  counters nothing. `dies_of_paying`: no pilot pays that, a person may; `toll_worth`, `answer_toll`: what the life is worth when it is about a counterspell or "unless he pays". `barbed` / `lensed` are set by `refresh`,
  so that a table without them pays nothing. `Ev::Main2` comes at the start of one's own second main phase (Neheb).
  `unpaid` (Roiling Vortex) belongs to the one spell that is being cast: `pay` clears it when mana was really spent (not by convoke), and the cast hands it to `on_cast`; every new way to cast has to do the same.
  `any.modified`: a card asks for modified creatures although nobody at the table has `any.cells` (Thundering Raiju). `Rules::burns` is only a hint: damage events per round and opponent; it doesn't set `any.burn`.
  - He dies: `as_temple` asks his owner; `Fx::Reborn` brings him back as the Temple of Power, `Fx::TurnBack` turns it. The owner of the deck: "I almost never return him as Temple of Power, but with multiple spot removals pointed at him
    meaning the commander tax is 4-6+ it might be meaningful." So the command zone, and only from a tax of {4} (`TEMPLE_TAX`) the Temple (`temple_first`), if four damage without him and {2}{R} are in reach and he couldn't be cast again at once.
  - Pilot: `fury` tries whole lines (first what raises his power, then the most damage for its mana) against its usual best play; `heat_first`: he and his Auras before the land that burns; pings last in the turn, without him in the last end step
    (`ping_later`), in answer to his removal at once (`last_burns`); `dusk`: who dies in the next upkeep or draw step counts as out; `awaken`: four damage, then the Temple.
    `fury` also starts from an engine in hand (`kindlers`: Pyrohemia, Virtue of Courage) and ends with the attack that takes out whom the burning hasn't (`last_blows`, `finish`, with Neheb's second main phase). `main_hint` goes the same way for a person.
    In answer to edicts and sweepers he burns too (`sweep_answers`). `embers` (in `score`): 2 for each living opponent and 0.07 for each point of life, so that a Fiery Confluence burns and whoever can be finished is.
  - 41.9 +- 1.8% in random pods (3,000 games, the interval by pods), before the review 38.7 on the same seeds: +3.2 +- 1.3; on 12,000 other games in 600 pods 39.3 +- 1.4 (the version before those: 39.2). Commander in round 4, wins in round 7 or 8. His power burns somebody in 86% of the games (wins 48% of those, 2% of the others);
    it burns somebody out in 49% (wins 78%). 50.8 +- 1.7% among the threes, 25.0 +- 1.5% among the fours: 4, on the owner's word ("B4 seems right to me"). Measured again after the merge (all of `data/speed.json` with it in the field): 41.1 +- 1.3% in 600 other random pods (12,000 games), 50.9 +- 1.8% among the threes as they are now, 25.8 +- 1.5% among the fours.
    Hardly cast: Darksteel Plate, Pyrohemia, Virtue of Courage, Tavern Brawler (a fifth to a third of the games they were drawn in).
  - Bolt Bend and Redirect Lightning, only in his deck (`led_by_heat`; Gornog's Bolt Bend goes the old way, against spells alone): `copy_window` is for spells whose target `other_targets` tells; abilities and spells with a mode or an "if" are
    caught where they happen. `bendable` marks what `run` gets next as a whole ability or spell; with exactly one effect that `aims`, `run_bent` asks everybody who can change the target (`bend_window`), and `aim_it` hands over the new one. A new way to use an
    ability has to set `bendable`. A new effect with a target: `aims`, `first_target`, `elsewhere`. Not covered: fights, "any number of" modes or targets (Grasp of Fate), a person's own `Fx::Aim`, `Wane` and `HitPlayer` (their target isn't known before it happens).
  - The mana for it: `hold_worth` says what it is worth until his next turn (chance of an answer from what everybody sees: cards in hand, mana, colours; more with his tax; nothing with hexproof), `hold_back` takes that off every play that spends it, `fury` off every
    line that does and also tries the lines that keep it. So a kill, or burning that is worth more, still takes all the mana. Only when he is on the table already: nobody waits a turn with him for it.
    Measured (6,000 paired games in each of two blocks): the abilities +0.09 +- 0.13; `HOLD` 3 against always tapping out -0.02 +- 0.21, 6: -0.19 +- 0.25, 12 and 25 -0.5 +- 0.4 (one block). Counting the turn he is cast in as well: -0.2 to -0.7 (one block), dropped.
    Cast in so many of the games in which they were in hand in an own main phase: Bolt Bend 6 to 7% before, 13% with abilities, 16 to 18% with `HOLD` 3 (6: 18%); Redirect Lightning 9%, 17%, 19 to 20% (6: 20 to 21%). Games with a turn of his that ends with one in hand and its mana open: 15.8% (`HOLD` 0: 14.4%), without the mana 19.4% (19.9%).
    Most of what they miss comes in the round after he was cast with the last land.
  - Manabarbs, Burning Earth, Spellshock (`taxes`). The owner: "I'd play generally manabarbs and possibly burning earth after Axonil, since they're also 4 mana cards. Spellshock can be played on curve the turn before, provided nothing else more important
    is needed." `after_him` takes them off the list while he can be cast now, the first two (Burning Earth unless `helps_already`) also when he can be cast next turn (`comes`; not when his tax is out of reach). `lays_on` is what casting one gains beyond its `value`:
    the life that `ROUNDS` (3) rounds of it take from the others less p's own, with his power, and `ON_CURVE` (2) for Spellshock in the turn before him. Before that they were worth a flat 3 whether he was there or not, below almost any creature.
    It counts for the cast alone (`ranked`, and `laid_on` for the lines of `fury`), not on the battlefield.
    Measured (paired, 95%): 2 rounds with `ON_CURVE` +0.92 +- 0.64, without it +0.85 +- 0.59, half as much +0.65 +- 0.48, twice as much +1.12 +- 0.73, 3 rounds +1.15 +- 0.71, the owner's order alone -0.05 +- 0.17 (one block, 4,000); 3 rounds on a fresh block +0.91 +- 0.50 (8,000).
    Cast in so many of the games in which they were in hand in an own main phase, before and after: Manabarbs 28 and 64%, Burning Earth 27 and 48%, Spellshock 38 and 74%; of those in which one could be cast with him there: 27 and 81%, 28 and 59%, 33 and 68%. Without him: Manabarbs 9 and 5%,
    Burning Earth 8 and 6%, Spellshock 15 and 37% (3 and 20% before he was cast for the first time). `src/tests/axonil_taxes.rs`.
  - Beside Mirrorform (`src/tests/axonil_meets.rs`): a copy of him burns like him; it doesn't come back as the Temple, and a permanent that has become a copy of the Temple for good (`stays`) doesn't turn back. Bolt Bend can change Mirrorform's target.
    Merged with the version of Vren, Sephiroth and Mirrorform: 8 pods without him x 150 games, 39 games in the two with Hermes end otherwise, all of them by Heraldic Banner, which named white in every deck and now names the commander's colour (`led_color`); with the old line of the card none.
  - `Rules::surcharge`: so much more generic mana unless the other cost is paid (Redirect Lightning).
  - Measured (paired games in random pods, 95%): the command zone instead of the Temple +1.9 +- 1.0 (2,000; before it +3.0 +- 1.5 in 1,200), against a pilot that plays for the Temple (`awaken`) still +0.7 +- 0.9 (2,400);
    `dusk` +0.7 +- 0.6 (2,400). `fury` weighed against the usual play and not only for a kill: +1.0 +- 1.7 and +0.4 (not shown, kept because it is the order one plays in). No difference: The Irencrag always as Everflame
    (+0.1 +- 0.6), pings in the own turn instead of the last end step (0.0 +- 0.5). Dropped: a value for what his power adds to the engines, -2.9 +- 1.5.
    Not shown either: `value` 6 or 9 instead of 3 for Pyrohemia (+0.2, +0.1 +- 0.5), more for Manabarbs, Burning Earth and Spellshock (+1.1 +- 0.8 on one block, -0.1 +- 0.7 on the next).
    After the review: the Temple from a tax of {4} against 6, 8 or never: +0.08 +- 0.24 (4,800 games; it happens in 2 to 3% of them, from {6} on in 0.4%, and the last three win the same games), so the owner's lowest number stands. Only when he can't be cast again
    at once: +0.10 +- 0.12 (kept, plainly right). `embers`: +1.0 +- 1.1 and -0.1 +- 1.1 (2,400 each), 0.07 alone +0.5 +- 0.7 (4,800): not shown, kept for what it plays. Dropped: the damage of the next lands counted in `danger` (-0.15 +- 0.19 for him).
- Sephiroth (`src/sephiroth.rs`; what has to be looked for goes by `any.cells`): `MODIFIED` is a keyword bit that `refresh` sets last (`modify`: a counter of any kind, Equipment, an Aura of the controller's own), so a filter can ask for
  `modified`; `Fx::Cells` fixes the set of creatures as it resolves. With `any.cells` the triggers of an attack go by `attack_rank`: counters first, then what counts modified creatures, then his, then what untaps them.
  `Player::rests`: the commander lies in the graveyard by its owner's choice (`Rules::rests`); `strays_home` leaves it there, and `rises` / `last_rise` bring it back at the end of the turn before one's own, or when a modified creature
  is about to die anyway. `hoarded(p)`: cards went into exile from p's library or graveyard (Laelia); a new effect that does so has to call it. Her trigger lies under `miracle`, which nobody emits for her.
  - The cards cut from the list are mapped as well: `src/tests/sephiroth_cuts.json` is a deck of them for the tests (`Db::load_with`), not one of the decks.
  - Measured (paired, 2,000 games each, one block): attacks planned with the 7/5 bodies +0.35 +- 0.58 and staying in the graveyard +0.25 +- 0.88, both kept as plainly right, not as shown gains. Dropped: modified creatures worth something
    for his next attack (no gain).
  - He attacks in 54% of his games (first in round 6, wins 29% of those and 2% of the others) and comes back from the graveyard in 12%. Reactive spells are hardly ever cast (Return the Favor, Boros Charm, Deflecting Palm, Dawn Charm in 7 to 22%
    of the games they were drawn in). Open: Zack Fair only in combat or when he is dying anyway, no Duty Beyond Death against a sweeper, Farewell's modes never studied over many games.
- A game must be the same whatever other decks are loaded (the page loads all, the command line four): rules that are switched on go by `Game::any` (the decks at the
  table; `Any` in db.rs), never by `db.cards`; cards are numbered by name, since choices among equals go by the number. `the_same_game_whatever_else_is_loaded` and
  `tools/check_site.mjs` check it. A new deck then leaves the others' games (and shared links) alone.
- Monte Carlo reaches positions the default pilot never does: after a new deck, also play a few dozen `watch POD --mc 1,2,3,4 --rollouts 4` games for crashes.
- No end in sight: `play` stops a game without a winner once more than 150 permanents have been on the battlefield for eight turns (Satya's copies against Pariah
  on one of his own indestructible creatures). A combo entry that makes tokens needs a limit on all creature tokens, not on that token's name: others may turn them
  into something else. Where a game hangs: `gdb -p PID -batch -ex bt` (the release build has line numbers).
- Finishing the table: `kills_all` (an attack that kills every opponent, a blocker for each creature counted off, also with two left) is one more attack to
  try; the same for two of three or one opponent changed 33 of 3,000 winners and gained nothing. Blockers are matched to what they can block (`room`): a ground army with one flyer
  among it stops one flying attacker, not all. Yawgmoth's chain is tried twice: carefully, and `all_in`
  (every creature and all toughness on her side is fuel), which counts only if it wins or leaves one opponent. Loops that make creatures make as many as kill everybody
  in one attack (`enough`, up to 150 permanents). An ability that makes tapped creatures (`sleeper`: Wickersmith's Tools) waits for the end step
  before its player's turn, and `save_for_end_step` keeps the mana for it.
- A paired measurement needs only the games that a change can touch: `watch` the old version once, look in the log for what matters, play those again.
- Waste (a sweep of 960 games for unused mana, cards held for turns, idle abilities, missed kills, bad blocks): after combat (`spare` in
  `own`) a card with nothing to wait for (`Card.simple`, `Card.draws`) is never worth more in hand than on the battlefield, and a heap of
  Treasures is worth less than its number; a permanent that fetches lands by its own sacrifice (`Card.fetches`) counts for part of them;
  a 1-power deathtouch attacker kills a double blocker too. All 17 decks, one new seat against three old, fresh seeds: +0.60 +- 0.45 points
  (5,975 games). The same rules before combat too showed no gain (+0.2 +- 0.8, then -0.5 +- 0.8 on other seeds): they push cards in front of better plays.
- Tried and dropped: fewer chump blocks while 10 life or more is left (-0.03 +- 0.38), a leader's bonus for low life totals of the others
  (+0.07 +- 0.70), cards of a colour without a source worth less (-0.08 +- 0.22).
- Whoever has a free sacrifice outlet that does damage (Wort): `volley` (`src/wort.rs`; on passing, in the second main phase, and when combat damage would kill) sacrifices
  everything if that takes opponents out one after the other: a creature for a point is never worth it, a player's last points are. `sweep_answers` (`src/game.rs`) lets
  every player use what is about to die to damage, -X/-X or an edict for all (`respond_sac` only knew removal). `sequel` (`src/pilot.rs`): a play is worth
  what a creature it gave haste to can do at once (Warchief then Krenko; Kiki-Jiki himself); this one not in playouts.
- Tried and dropped for Wort (paired, 95%): `seek` Muxus (+0.2 +- 1.4), three times the playouts or a round more for the stacks (0 +- 2.8), counting an unused land drop (-2 +- 2.8).
- Tried and dropped for Sidisi: other weights for the race of the libraries and the exploit's search (+0.3 +- 1.7), `seek` Doomsday Excruciator (-2.5 +- 3.9), playouts for what
  the exploit finds (-0.3 +- 3.9), draw spells worth less in hand (-0.3 +- 3.9). Too slow: 8 playouts each turn for "Doomsday Excruciator now or not this turn" win
  2.3 +- 1.9 points and again 2.1 +- 1.3 on fresh seeds (1,500 games), but her pods take two to four times as long. No single feature of the position (life, danger, race, hand) says when to wait.
- Waste found by watching Brago, Alexios, Gornog and Hermes, and what it became:
  - A flicker loop that only pays for itself grows (`loop_grows`): lands and Treasures pay for what gives everything flash, then for one more mana source.
    `keep_for_loop` keeps that mana before the attack, `leaves` digs deeper into the library while it is still looking. A copy has as many targets as the original.
  - `combo_stake`: a combo piece on the battlefield costs more to lose in combat. `flick_only` ends with the trigger it was for.
  - `attack_first`: a sorcery that takes away creatures ready to attack waits for the second main phase; `awaits` keeps its mana in combat.
  - Floating mana is worth what it buys (`ritual` in `ranked`). A chump block on a trampler saves only its toughness. `fells`: the last of 21 damage from any commander.
  - Goaded by its own controller: no penalty (Spectacular Showdown).
  - Dropped: casting cheap low-value permanents (Torpor Orb, Swiftfoot Boots) with spare mana: 0.0 to +0.3 points. Life counted towards 21 from Alexios (`life_left`,
    as for a voltron commander): Alexios -10 points, because everyone then saw 29 life at most.
- Light-Paws (`src/lightpaws.rs`, everything behind `Game::any.voltron`: pods without her play the same games): `find_answer` casts a flash Aura in response so that
  the search finds what stops the removal (`stops`: colour, `doom`, `hurt` damage, sweepers through `brace`); `peril` tells `FetchAura` what to look for. `patience`: a flash
  Aura is only cast early if that gains more this turn than the shield it is in hand; otherwise it is kept with its mana and cast at the end of the turn before hers.
  `guard_worth` (in `score`, her own only) weighs safety (`exposed`: each shield covers what the others leave open) and speed (`clock`: hits to 21 per opponent).
  The same terms in `own` looked 3 points better for her, but only because opponents then judge by them too (their play changes, not hers): keep them out of `own`.
- These rules were found by one search for waste per deck and then merged; where they meet:
  - What is taken out of the ranking before a play is chosen, in this order: `keep_for_loop` (Brago), `keep_for_later` (Light-Paws), `save_for_end_step` (tapped tokens);
    after it: `volley`, `better_after_combat` and its kin, `attack_first`. A new rule of this kind belongs in that list, not in the scores.
  - `choose_blocks`: `easy` (a looper with life to spare) scales what `saved` and `through` (tramplers) give. A creature's `stake` is looked up once per call.
  - Treasures: one point each up to eight before combat, much less after it (`spare`).
  - Everybody plays better now, so a deck without a rule of its own loses a little: judge a deck in pods without Shigeki and Light-Paws, whose gains the others pay for.
  - Hapatra: her own changes +1.4 +- 0.8 with old opponents, but nothing left against the new ones (they no longer lose a creature to a double-blocked Snake, and spend their mana).
  - Speed: `combo_value` stops at a combo that can't beat the best so far, and looks only at permanents that are pieces (`Deck.pieces`).
  - Measured together, all four seats changed, 17,000 fresh games: Light-Paws +4.4 +- 1.6, Shigeki +3.4 +- 1.6; Brago +2.3 +- 1.0 where neither of the two plays (on other seeds later only +0.9 +- 1.1: take about 1). The largest losses
    (Hapatra, Ghalta, Satya, Alexios, Sidisi: 1.2 to 1.6) are what the others gain. The rules for leftover mana switched off for Sidisi, Satya or Hapatra alone: +0.6 +- 0.9,
    +0.1 +- 0.8, -0.1 +- 0.5, so they stay on. Ghalta and Alexios pay for blocks that count tramplers and commander damage rightly. Pods with Light-Paws take some 15% more time.
- The owner's three rules. A rule is a property of the deck or general, never a card name; it stays unless it clearly loses games.
  - Light-Paws, "less worried when the pod's colours are covered": `covered` = how much of the removal the living opponents may have her protection stops, by the colours of their
    commanders and of what they control (public only; white and black weigh most, green least; colourless counts, so colours alone never cover everything). `exposed` uses it, and
    through it how long a flash Aura is held (`patience`); `aura_rank` values a protection Aura by what it adds to it. Sweepers and edicts are counted apart and don't change.
    Measured (hold never / always / by uncovered colours, against today's): +0.9 +- 2.7 / -5.6 +- 2.4 / -0.6 +- 0.8 on 800 games; never -2.0 +- 1.8, by colours 0.0 +- 0.5 on 2,000
    others. Half the patience: +0.6 +- 1.2 there, -0.3 +- 1.7 on the next block, so not taken. `strips`: a Ward isn't taken off without the mana to cast it again.
    Tried for speed and dropped: only the best 8 Auras weighed in a real search (-0.9 +- 1.1 points for 1% less time).
  - Hapatra, "go for it if it kills the biggest threat": `threat` (board, clock, combo pieces in public zones, hand size), `biggest_threat`. `plan_chain`: the whole table, else that
    player; a lesser player alone only in `peril` (about to die, or a piece about to go). `hunt` aims the drains of a chain, `drain_target` the others (a player it kills first).
    With and without the check of what is left against the other two (the score after it): the same win rate, +0.7 +- 1.0 each (1,500 games, 1 game apart); the check stays.
    `last_uses`: a doomed piece starts a combo that is ready (not while one is being answered: `breaking`). `kills_some`: an army kills two of three, or the biggest threat alone.
  - Shigeki, "only block when the damage could kill me": `spare_blockers` in the deck file, `last_resort_blocks`: nothing unless `worst_case` (double strike, pump abilities with the
    open mana, a small trick, commander damage, poison) reaches the life total; then the least useful creatures first, only as many as needed. Only in the real game: when the
    opponents' trials know it, they attack more, -2.5 +- 1.2 points. Without that -0.2 +- 0.8 (1,250 games) and +0.8 +- 0.7 (2,000 others). No rule at all: +0.3 +- 0.8.
    Counting the attackers still to come this round as well: -0.3 +- 0.8. On other decks (1,250 games each): Brago +0.4 +- 1.3, Sidisi -0.3 +- 1.0, Hermes -0.2 +- 1.2,
    Zaffai -0.6 +- 0.9, Wort -0.1 +- 0.8, Hapatra -2.6 +- 1.3: not set there.
    What the table can do to that life besides this combat before the player's next turn is spoken for (`reserve_for`: `sting` for abilities, triggers and sacrifices for damage on the
    battlefield, and for Shigeki the attacks of the others whose turns come first), never what is in hands. 1,200 paired games: 0.00 +- 0.40. `choose_blocks` of every other deck counts `sting`
    only (8 of 720 games changed); half of the others' attacks as well changed 34 and gained nothing: dropped.
  - General: `pile_up` (more blockers in front of a trampler when that saves the player), `kills_some`, `wins_with` (a search onto the battlefield finds the piece that wins at once).
    Together, 2,500 random pods: 3% of the games change, Hapatra +0.7 +- 0.7, Ghalta (tramplers) -1.7 +- 1.2, the others within their error.
  - All of it against the pilot before, fresh seeds: Light-Paws +0.6 +- 0.6, Hapatra +0.7 +- 0.8, Shigeki -0.2 +- 0.6 (3,000 games each); 3,000 random pods: Ghalta -1.4 +- 1.4, no
    other deck outside its error. Time about the same (Hapatra's pods up to 15% more).
  - A choice about somebody else's creature uses `stake_to` (what everybody can see), never `stake`, which counts the owner's hand.
- Partners: an optional `partner` in the deck file is a second commander with its own cast count, tax and commander damage (`From::Partner`, `at_home`,
  `Zone` checks through `deck.leads`). One commander: nothing changes. Name both wherever a tool reads `commander`.
- Alena's deck (`src/alena.rs`, everything behind `any.alena`): cascade and discover (`turn_over`, `cast_inside`), lands that make more (`source_extras`),
  extra combats in the main phase (Moraug: `wake_combat`), damage shields, Emissary of Grudges. `podsim run` prints how often each engine got going.
  Six-drops before Alena: counting her as one mana instead of three +2.20 +- 1.25 points (two: +1.37 +- 0.79; nothing at all: +2.50 +- 1.33). Monstrous
  Vortex 9 -> 15: +0.43 +- 0.53. Neutral, kept for how it looks: land drops by what they let it cast (+-0.8), not discarding lands that are still needed (+-0.3).
  Tried and dropped: Chimil 7 -> 14 and Cosmic Cube 6 -> 11 (-0.33 +- 0.51); no mulligan table (see above: needs far more hands).
  `DECK=alena` with `many_seats`: this deck in the person's seat.
- Loki (`src/loki.rs`, behind `Any.aims`, `mock`, `vex`, `guile`; pods without him play the same games):
  - Everywhere else a target is picked as the spell resolves. A player who controls something that looks at targets on the cast (`watches`: `Fx::Seize`, `Ev::Crime`)
    gets `Action::At(from, x, target)` instead of `Cast` for every spell with exactly one target (`lone_targets`; `aim_options`: the few a pilot tries). `Action::cast()` reads both.
    Ward is paid at the cast (`aim_paid`), a target that is gone lets the spell fizzle (`still_aimed`), `at_lone` puts the effect on it. New target effects that Loki's
    spells should know belong in `clause`.
  - A theft is `claim(.., eot)`; `own` counts it for its owner, so what it is good for is looked for at once: attack, then the best use of it (`with_loan`: sacrifice, Bazaar Trader,
    Conjurer's Closet). Costs take creatures on loan first (`loans_first`); one that can still attack, or gets through, isn't sacrificed yet; what the Closet keeps never is.
  - Measured on paired games: instants held for other players' turns unless a theft at home gains 3 / 1.5: -1.3 +- 1.1 / -0.4 +- 0.9 points of games won, so they are
    spent where they gain. Cantrips worth 1.6 or 3.2 in hand instead of 2.3: -1.3 +- 1.5, -1.2 +- 1.8.
- Loki's default pilot against Monte Carlo (+11 points with playouts in every decision, see `podsim split`; random pods of all 22 decks, paired games, 95%, Loki wins 10-12%). Kept:
  - `"duel": true` in a deck file (`Game::duel`, src/second.rs; only loki so far): against the last opponent it decides its own turns (main phases, attack) by three playouts of up to four plays, to the end of the turn. Never for
    a person (whose hint is worked out the same way, though: `duel_hint`), in trials or playouts, or for a seat of `--mc`. Playouts alone, against the pilot before: +2.4 +- 1.4 (628 games), fresh +1.3 +- 1.0 (674); two playouts instead of three +1.8 +- 1.2, six plus a round
    more +2.5 +- 1.6 for five times the time. With three players left as well +3.0 +- 2.1, but 2.6 times the time; with three left and nothing else, 12 playouts, -2.1 +- 6.4 (97). `DUEL_CROWD` and `DUEL_LIMIT` stop
    the few games with huge boards that took 40% of the extra time. Other decks may well gain by it: not measured.
  - `loot_ahead`: with the Closet or the Trader out, each spell in his own hand that takes a creature is worth 4 more (up to three for each such thing). +0.7 +- 0.6 on 4,917 games, the first block included, and only +0.2 +- 0.8
    on the last 2,470: small at best.
  - Together: +2.67 +- 0.95 on 3,000 fresh games (11.5% to 14.1%; 146 won, 66 lost), CPU for a pod with Loki +25% (+28% without the start of the program). 800 pods without him: every game the same, no more time.
  - Beware of card values as an experiment: Loki worth 4.5 or 3 instead of 7 won 4.4 +- 2.4 more, but nearly all of it because the opponents then left him alone (only their eyes: +4.2 +- 1.9; only his own player's: +0.6 +- 1.2,
    and with `loot_ahead` 0.0 +- 1.3 on 2,470). Not kept: a card's value is what everybody at the table sees in it.
  - Tried and dropped, about 320 games each unless said: life in a straight line +0.6 +- 2.5; a threshold for thefts +1.9 +- 3.1 (with `loot_ahead` 0.0 +- 2.1 on 871); steeper weights of the opponents +4.1 +- 3.7, fresh -2.5 +- 3.3; the score as a share
    of the table (`outcome`) +4.7 +- 3.8, fresh -2.5 +- 3.8; danger counted 40% less -1.2 +- 1.9, 50% more -2.8 +- 2.3; wheels worth 2 or 4 more -1.0 +- 1.2, -0.6 +- 1.4 (871); card draw first when short of lands -1.9 +- 2.3; what triggers
    on casts before the spells -0.1 +- 1.0 (871); a chain of thefts that kills one player -0.3 +- 2.0; not sacrificing Loki or creatures of his own for scraps -0.3 +- 1.4; not attacking with Loki +0.6 +- 3.4; no thefts at others'
    end steps for little +0.9 +- 1.4; taking blockers as well when attacked 0.0 +- 0.8 (871); life, mana and creatures weighted by a regression over 18,000 positions -0.3 +- 2.4 to +1.1 +- 2.3 (1,001); thefts worth more with a sacrifice outlet
    out +0.2 +- 0.9 (2,470).
  - Where the rest is: no kind of card or play stood out when one decision in six was checked against playouts (`more`, `hold`, tricks, end steps, each within its error). It is foresight in every turn, and general playouts cost 5 to 50 times the time.
- Hidden decks: `"hidden": true` in a deck file (none now; xyris was, as long as 12 cards were missing) keeps the deck off the page and out of all tools that take
  every deck (`tools/shown.py`); a deck named on the command line is taken all the same. `tools/images.py`
  looks up its cards all the same, and it has its synergy map and its place in `DECKS` (`src/tests/seat.rs`). To show it: take the line out, build the site, README.
- xyris, loki, magar and irenicus were mapped side by side and merged. Where they touch (`src/tests/together.rs`):
  - Every discard calls `discarded()` (Monument to Endurance), also those of the wheels (`discard_these`). Two kinds of wheel: `Fx::WheelAll` (everybody has to), `Fx::OfferWheel` (who wants to).
  - `cast_free` pays additional costs (`pick_way`, `pay_way`) and gives up if it can't; it can be countered only at a table with a deck that notes names (`Any.notes`), so that older games stay the same.
  - Targets: a spell's lone target is chosen at the cast for whoever looks at it: `Action::At` / `aimed` (loki), `solo_aim` (Zada), `aim_sel` (Spellskite: what kind of target is asked for).
    `targetable_by(.., spell)`: hexproof from abilities doesn't stop a spell whose target is chosen before `by_spell` is set.
  - A creature that Jon gave away (`bound`) can't be sacrificed: ask `sacrificable`, in costs as well.
  - Ev has room for 64 events (`trig_mask`), keywords 64 bits: free are 31, 34-37, 39, 40, 44, 45, 55, 56, 58, 60, 62, 63.
- A rule on a card's second half (adventure, omen) that is kept among the tokens belongs to the deck of its card (`Db::build`), or it would switch rules on at every table.
- The hints in a person's main phase have no limit on plays (the pilot stops after 80): what is free and can be done again must not be suggested for ever.
  `Human.moved`: an Equipment is suggested at most three times a main phase (seed 3037 of `many_seats` with `DECK=magar` never ended: Lightning Greaves to and fro).
- `guard_again`: at the end of the second main phase Equipment that protects and costs {0} goes back on the creature that would be missed most.
- The players who lose are found before any of them leaves (`safe` in `state_based`), and nobody loses any more once one is left, whoever has Abyssal Persecutor (104.2a).
  What their permanents had exiled "until this leaves" comes back (`give_back`); "when this leaves" is a trigger, which a player who has left doesn't have.
- A permanent that changes controller leaves combat (`claim`); `combat_damage` skips blockers that the defending player doesn't control any more.
- `far_choice` (playouts for one choice) runs at most `SEARCHES` times a turn: Magar has turns with dozens of combats, each with a search.
  `WORK_LIMIT` ends one that costs too much, counted in permanents worked out again (`WORKED`), not by a clock: the same seed stays the same game.
  A trial casts at most `NOTED_TRIES` noted spells (a trial within one a third): most of the time of Magar's slow games went into weighing attacks. His win rate: +0.3 +- 0.7 (1,200 paired games).
- Alena and Kastral beside the other new decks (`src/tests/crossed.rs`):
  - One cascade: `Fx::Cascade` as a `cast_self` trigger (twice for Call Forth the Tempest), `turn_over` / `cast_inside` in `src/alena.rs`. A pilot casts what it finds unless that hurts (`free_gain` >= 0, judged without what else is in the queue: a second cascade).
  - Two ways to cast for free: `cast_free` (its own turn on the stack) and `cast_inside` (while something else resolves). Both pay additional costs (`pick_way`, `pay_way`), Aven Interrupter's
    price (`pay_far_tax`: before `pick_way`, since both may want the same mana), and obey "can't cast creatures" (`golem`); a new restriction on casting belongs in both. Whatever handles a countered spell (`free_countered`, `cast_inside`, `act`) asks
    `caught` (exiled from the stack), `steal_countered` and `rebuffed` in that order.
  - A commander that leaves goes through `go_home` / `call_out` and is recognised by `deck.leads`, never by `deck.commander` alone; those in the command zone are `at_home`.
    Into hand or library its owner may put it into the command zone instead (903.9b, `homeward`: a person is asked; the pilot keeps it in hand, where it costs no tax, and never in the
    library). `held_lead` is its place in hand; from there it reaches the command zone when it is discarded or countered (903.9a, `strays_home`) or goes under the library (`call_home`).
    From a graveyard or exile it always goes to the command zone, nobody is asked.
  - Greatest and total mana value cast this turn are two fields: `cast_peak` (Rhino), `cast_mv` (Call Forth the Tempest). `Any.birds` needs `aim_tax_ok(.., spell)` wherever `targetable_by` is asked.
- What a second reading of Alena, Kastral and Xyris found, and where it is repaired (`src/tests/repairs.rs`):
  - `Game::aside`: upkeep, draw step and end step, where `phase` says Main1 or Main2 all the same. Whatever asks for "your main phase" goes through `Cond::YourMain`.
  - `end_combat` empties the mana pools: nothing is left for the next additional combat, in trials either.
  - `still`: a trigger's condition as it resolves. A condition about the event itself (second card, second spell, first attack ...) isn't asked again, inside `and` / `not` either;
    a new one of this kind belongs in its list.
  - `Perm::lend`: keywords until end of turn. Hexproof, shroud and indestructible lent this way are no value to the pilot (`Perm::brief`), what the creature has anyway is; `"brief": true` on a pump is
    for other keywords. Use it instead of writing to `tkw`.
  - A copy keeps the number of combats that untap (`wake`), and a tapped creature is still an attacker while one is ahead; otherwise Moraug attacked only in the last of them. `brings_combat`: cards that add
    a combat, lands from a spell with Moraug there included; their mana is kept (`better_kept`).
  - Modes with haste in one of them are judged with the attack (`pick_mode`); `host_first`: a permanent that rewards creatures entering (Wild Pair) goes before the creature if both can be paid.
  - Combos: zone `fresh` (entered this turn). `"needs": "no_cost"`: a card without a mana cost, cast only for free. `ways` knows the modes of spree, escalate and split cards.
  - `needs` of a spell with one target must ask for one worth it (`#creature foe >= 1`), or the pilot casts it for nothing.
  - Measured, paired seeds, before and after all of these together, random pods: Alena -0.23 +- 0.62 points (6000 games), Xyris +0.70 +- 1.33 (2000), Kastral +0.75 +- 1.15 (2000): neutral. They are kept as
    repairs of rules and plays, not as gains.
  - An index into `bf` is stale after any payment: a Treasure spent moves the others up. `targeted_by` looks the target up again after ward and after the price for aiming (it crashed twice in some 13000 games of
    random pods before).
- Searches for combo pieces (`rare_gain` in `src/combos.rs`, `RARE` in `src/morph.rs`): how much likelier the card makes a combo in the rounds left, from the cards of the library
  that could fill each gap, so that one of two trigger copiers goes before the ninth rock, but Sol Ring first while nothing is there. Paired, 95%: Hapatra +1.1 +- 0.4 (9,000 games),
  Brago +0.7 +- 0.5 (12,000, by blocks of seeds +1.0, -0.1, +1.3; nothing in pods with Ghalta, Light-Paws and Wort on fresh seeds), Wort and Alexios nothing. Weight 50 to 200: no better. Tried and dropped: the same for the best of
  N cards looked at and searches onto the battlefield (0 to +0.2), for discards (`combo_keep` already keeps pieces: not one winner changed), for a search that finds a search (-0.2).
- Removal (`removal_for_mana`, `src/pilot.rs`): a removal spell of three mana or less isn't cast on a small creature that makes mana, unless that is a commander or a combo piece,
  or it opens the way: the attack after it kills somebody, or brings `OPENS` more than without it, and that counts for the spell (without this exception it threw away wins behind a lone Elf).
  Before the exception, nine decks with such spells, 24,000 games seen from their seat: 46 won, 26 lost (+0.08 +- 0.07 points). Dropped: any small creature (Giada -0.4 +- 0.4), and a removal
  spell worth 3 or 6 more in hand whatever it takes (Brago 0.0 +- 0.7, Sidisi +0.6 +- 0.8, Borg and Gisa nothing).
- What a second reading of Brago found (`src/tests/brago.rs`, at the end):
  - Under a Containment Priest creatures aren't flickered (`bars`). Within a loop `dear` leaves out targets whose ward would take the mana for the next copy, and pays life only for what puts a price on the others.
  - What copies the trigger is judged together with the attack that needs it (`starts_loop`), so it is cast before a big creature.
  - `fighting`: a flicker cast in combat chooses its target by how that fight ends. The trial of the spell and the choice as it resolves must look at the same thing: Cloudshift was weighed on another
    creature and then took the attacking Brago out of combat, with the loop ready.
- Whose creature (`unwanted`, `riddance` in `src/irenicus.rs`, `src/tests/removal.rs`). "Target creature" is anybody's, so the data says `creature`; `opp` and `you` only where the card says so. In a condition
  (`needs`, `if`) two words are the pilot's wish and nothing to a person: `foe`, worth aiming something bad at, and `ours`, its own for what helps. Without `needs` a removal spell could be cast for its life, its storm count or its token.
  - The pilot aims at what works for somebody else (`side`), whoever controls it now: Alexios in its own turn, creatures borrowed for a turn, and its own whose burden is greater than their worth (`BURDEN`). Its own that goes round the
    table it leaves alone. With only its own there `spares_own` stops the spell: nothing else of it happens either.
  - What fights for it this turn is removed after it has fought (`attack_first`, also for abilities and creatures; in combat `borrowed` in `all_tricks`; `spent`: also what only gets weaker or can't fight any more, Cyber Conversion), if that is better; the card that waits isn't spent on something less meanwhile (`kept`): not when only the owner is left to attack, or when his
    Equipment pays its owner for the attack. A permanent about to be taken for good may be destroyed in response (`for_good`, `denies`).
  - Measured, paired with the version before, 95%, intervals by pods. 20,016 games in 1,668 random pods, another winner in 964, and 3,000 fresh games in 250 pods with Alexios: Alexios -10.09 +- 0.99 (6,336 games, 41.7% to 31.6%); Brago +1.20 +- 0.74,
    Gisa +0.78 +- 0.48, Kastral +0.75 +- 0.45, Wort and Ghalta +0.72, Vren +0.69, Zaffai +0.60, Satya and Lathliss +0.57, Shigeki +0.33 +- 0.32 (3,336 each); nobody lost beyond the margin. All of that is Alexios: in the 16,680 games without him another winner
    in 247, and nobody moved by more than 0.5 (Light-Paws -0.24 +- 0.20, Hapatra -0.36 +- 0.34: in the games that were read mostly Loki's pump spells, which go to his own creature now, and once Revitalizing Repast on a stolen creature, repaired since; Loki +0.48 +- 0.58). CPU +2%, with Alexios +20%.
  - Later: what was missed in the lists made by hand (Hostage Taker, Suspend, -1/-1 counters), and two reasons why he was removed before his attack or not at all: `attack_first` judged one copy in combat and the other in the second main phase,
    where a hand counts for less (`spare`), and after the attack the mana went elsewhere (`due` in `main_plays`: what waited comes first). A borrowed creature that is phased out counts for its owner (`Phased.side`). Repairs, not gains, fresh paired games:
    Alexios -0.10 +- 0.60 (3,000 with him), Jon Irenicus +0.13 +- 0.35 (3,000 with him); 3,552 in random pods: another winner in 71, nobody moved by more than 0.85 (Gornog -0.85 +- 0.71, Ghalta +0.85 +- 0.85, the others within the margin). CPU the same.
  - Brackets measured again: Alexios 58% among the threes and 17% among the fours (51 / 29 before, the threes with Hermes and Sephiroth then), so by strength he is between the two; he stays in 4 by the owner's word (3 or 4) and the combo.
  - Open: Bone Shards is only cast with a creature to sacrifice, never by discarding (`or_discard` is asked in the wrong branch of `actions_of`). Still narrower than the card: Steal the Show's wheel, Shriekhorn's mill and Early Harvest only for their own player,
    Tyrite Sanctum, Arbor Elf and the protective instants only for their own permanents (said in `play` or `note`).
  - Brought together with Ojer Axonil, the building blocks, the Bloomburrow precons and the library: Fiery Confluence and Skred said `opp`; eight removal spells of the precons had no `needs`, or one that their pilot's own things met. The converter says what the script says,
    and where the card says nothing about "you control" the card wins (four scripts are narrower than their card: Dueling Coach, Kenku Artificer, Konstrari Charm, Nori, and one ability of Spirit Bonds). It writes `needs` with `foe` for every removal spell with one target
    (575 entries of the library), and `ours` where only the pilot stays with its own (graft). `fits_more` asks for `foe`, `ours` and `led_color` too: what `fits` asks of a whole filter has to be there as well, or "nonblack creature" loses it.
    Control for good (`TakeOver`, `Hold`) also goes for what is only borrowed (`worth_keeping`; not for Alexios, who moves on all the same), bad Auras and counters go by `side`. The test about filters reads all entries of data/cards and the whole library as JSON.
    Auras that make a creature useless (Darksteel Mutation, Minimus Containment, Imprisoned in the Moon, Kenrith's Transformation) go on what is borrowed as well, after its attack: `attack_first` lets it fight first when both come out even, too
    (to Light-Paws the life of somebody whom her commander damage kills sooner is worth nothing).
    After the merge, 95% by pods: 1,200 games in 300 random pods of all 29 decks without a crash; Alexios 31.4 +- 1.9% of 6,000 games in 250 pods of the older decks, -0.97 +- 0.40 against the version before the merge with the same seeds: another winner in 249 games, in the games that were read
    mostly by these Auras (the rest: what the merge brought, Heraldic Banner's colour and Celestial Reunion's types). All decks wait for the next measurement.
    Who puts them on him gains by it: 1,920 paired games each in 120 pods with Alexios (without Hermes and Shigeki), 95% by pods: Light-Paws +1.6 +- 1.0, Kastral +0.9 +- 0.8, Ghalta -0.1 +- 0.8.
    A merge by hand of generated files takes entries, not lines: `data/speed.json` had lost three of the new decks and Xyris its reason (`tools/test_library.py` asks for both now).
    Brought together with Xyris, Ivy and the repairs from the comparison (`src/tests/removal.rs`, "beside Ivy"): `growth_stopped`, `ivy_options` and `only_solid` go by `side` too; an Aura that takes control goes by `worth_keeping`. Ivy's copy of something harmful (`wants_echo`) is
    declined unless she is only borrowed herself or a burden; "choose one" counts as harmful if every choice is (`hurts`: Abrade was copied for her, and aimed at her own player's creatures). Another mode of a counterspell (`or_modes`) has no `needs`: `choice_ok` asks for a target that is unwanted.
    An ability of a planeswalker that takes one permanent away (`takes_by`, inside `as` / `if` / `watch` / `may` as well: Teferi returned Alexios before he had attacked) waits for the attack of what is borrowed, and so does one that returns one's own creature (`BounceOwn`: Dour Port-Mage). A card that waits is known as such with its target chosen, too (`awaits` goes by `cast`, not by `Action::Cast`: with Ivy's cards its mana went elsewhere in combat). Library made again: the same cards as without this rule, 572 of them with `foe`.
    600 games in 60 random pods of all 31 decks without a crash; win rates not measured since.
    A commander that dies goes to the command zone at once, so no graveyard has it: "if it dies this way" asks `slain` (the deaths during `Fx::Watch`), not where the card is.
  - A new effect that harms or helps a target: `aim_perms` / `sel_perms` take `harm`; a list made by hand asks `unwanted` or splits by `side`, never by `ctrl` (`targets_for_f`, `wane_targets`), and for a person `or_all`.
- In somebody else's trial a player decides about a wheel by the number of its cards (`joins_wheel`), and its hand only gets longer, or the pilot would look into it. (Older and still so: `own` values an
  opponent's hand card by card. That cancels out as long as a play leaves the hand alone, but not when it changes what the hand can do: 2 to 8% of the attacks change with the hands of the others.)
- Slow games (open: `irenicus,sidisi,alena,alexios --seed 951000109` takes minutes, all of it in the trials of extra combats, `extra_gain` in `all_tricks`): a board that grows without end (Satya with Aethergeode Miner, Cayth and Decoction Module, when the combo's own 40 Servos are already there) took 290 s for one game.
  With more than `HEAP` permanents an ability is used at most `AGAIN` times in a main phase (counted by card: what flickers itself is a new object each time), and an attack
  that wins at once in its trial is taken without trying the others. That game now takes 3 s.
- `drain_target`: two opponents in reach of the same drain: the more dangerous of the two, not the biggest threat at the table. `last_resort_blocks` is off in playouts, like in trials.
- Everything brought together (new cards, Brago's repairs, the above) against the build before it, paired seeds, 95%: random pods of the 17 older decks, 5,990 games: no deck moved beyond noise
  (Brago +0.9 +- 1.9, Lathliss +1.0 +- 1.2, Ghalta -1.1 +- 1.3; Wort -1.2 +- 0.9 there, but +0.2 +- 0.7 in 3,000 games on fresh seeds in pods with Wort). They are repairs, not gains.
  2 of 5,600 games of random pods of all 22 decks end without a winner (`crowd`: a board without end against a lock).
- Brago's loop and the opponents' boards (`loop_set`): when a round would draw too much, what draws by itself is left out, and then a trial of a round decides creature by creature (`loop_core` first, then what
  `takes` from opponents, then the rest), so that a detour (Angel of Indemnity returns a cantrip) costs the Angel and not Venser. What takes boards may cost cards down to `FEW`, if that gets to their end.
  Dour Port-Mage sees every creature leave and can't be left out: Venser or Aether Channeler returns him to hand first (`goes_home`, `send_home`). A copy has only as many targets as the original:
  without an end to the loop the boards come before cantrips. Bounded by `most` last, not first. 900 games of Brago in random pods (some 650 loops): with one of the three on the battlefield after the turn, 89% of the
  tables were left without a nonland permanent, 86% before. The rest: hexproof, a creature cast after the loop,
  and cards that Detention Sphere or Grasp of Fate gave back when the original trigger flickered them at the end (not changed).
- `takes_mana`: the rule of `removal_for_mana` holds in combat too (`weighed_tricks`: unless the fight then saves the player, kills somebody or brings `OPENS` more), and for Reality Shift, Suspend and modes.
  Commanders that make mana (Giada, Gilanra, Selvala) and combo pieces are still fair game. 2,000 random pods of all
  shown decks, same seeds, both repairs: 45 games end otherwise, no deck more than 2 wins up or down: they are repairs, not gains.
- Review of plays (random logs of nine decks read, positions checked for missed combos). Each repair on one block of seeds, then on a fresh one, paired, 95%:
  - Wort: Conspicuous Snoop, ready, and Goblin Recruiter (two mana) or Boggart Harbinger (three) win by themselves: Kiki-Jiki on top, the last copy copies the Recruiter, who puts Sling-Gang
    Lieutenant on top. Was in the synergy map and not among the combos. With `last_steps`: +2.20 +- 1.00 (1,000 games), +2.95 +- 1.44 on 2,000 fresh ones (all changes together).
  - Magar: notes a name in response to removal (`last_uses`), keeps the mana to note a spell that adds combats (`wins_noted` in `save_for_end_step`), and looks for the line that wins this turn
    (`strike_line`: note, haste, a way past the blockers, then combats played out): +0.85 +- 0.84 on 2,000 fresh games.
  - Gornog: what mana does during a combat is weighed against a sorcery in hand that adds another one (`next` in `weighed_tricks`): +1.10 +- 0.94, then +0.85 +- 0.58.
  - Satya and Lightning Runner: energy is made before any is paid (order of one's own attack triggers), and it is paid when combats played out one after the other win (`runs_on`;
    `try_fight` sees one more combat, in which the energy only shrinks). The combo entry has `worth` 0: with 7 the searches and the board aimed at it and
    lost 0.70 +- 0.95 and 1.10 +- 1.01 (2,000 games each); without, all changes together +1.25 +- 1.08 on 2,000 fresh games.
    A trial's next combat includes what came during this one (`once_more`: the copy of Lightning Runner), or four energy never looked worth attacking for.
  - Irenicus: Abyssal Persecutor is a burden for its owner once opponents live only by it (and isn't given to somebody who would save them too); an end-step trigger that costs life by cards in
    hand counts by what it would do now (Vislor Turlough). All changes together +0.60 +- 0.93 (2,000 fresh games)
  - Lands that would enter untapped or tapped now (`tapped_unless` in `pick_land`) are told apart for every deck, not only at a table with Alena: Wort +1.20 +- 1.00, Kastral +1.00 +- 1.00,
    Satya +0.40 +- 0.92, Gornog -0.15 +- 0.26.
    "Untapped, because a spell can be cast" is judged by playing each land on a copy (`castable`, colours and all), for every deck.
  - Rules: Blowfly Infestation's target is chosen before the token of the same death is there (one token and a drain were an endless loop, wrongly; Hapatra +0.35 +- 1.44,
    all changes together); what Watcher for Tomorrow hid goes to that card's owner, not to Watcher's (`hid_of`).
  - Gisa: Gravecrawler, Carrion Feeder and Vengeful Dead or Undead Augur, {B} a round (-0.15 +- 0.58 and -0.20 +- 0.68: it hardly ever comes together; all changes together -0.90 +- 1.19, then +0.45 +- 1.06); Brago: Peregrine Drake, Venser and a doubler of triggers (never seen in the samples).
  - Small ones, kept since they are right and cost nothing (2,000 games each, measured alone and not part of the "all together" numbers): Frantic Search when its lands come back (`no_reason_to_wait`; Kastral
    +0.25 +- 0.33, Hermes +0.10 +- 0.44 on 1,000), basics discarded first with Land Tax out (`worst_card`; Light-Paws +0.05 +- 0.29), mana kept through the attack for an instant that counts
    attackers (`kept_for_attack`; Borg +0.25 +- 0.38). Not alone: a blocker whose death would hurt more than the attacker (`spite`), Pariah on what can't be destroyed.
  - All changes together, others: Kastral +0.10 +- 1.24 (2,000), Brago -0.50 +- 2.01 (1,000).
  - Tried and dropped: any ability with a mana cost in response (no game of 1,000 changed); bounce lands on turn two (Satya -0.40 +- 0.68, Magar -0.20 +- 0.55); Phyrexian Soulgorger only with
    something to sacrifice (Irenicus -0.50 +- 0.71); colours in land searches (-0.30 +- 0.34); Slip Out the Back not on opponents' creatures (-0.20 +- 0.28); Auras at once with Sigarda's Aid
    (Light-Paws -0.50 +- 0.71); the land drop after combat with Moria Marauder (0.00 +- 0.28, 6 games of 1,000 changed); Spell Queller in combat only to block (-0.10 +- 0.44).
  - Magar, Loki and Irenicus once more, the decks the pilot wins least with (lost games read, 120 of each counted: commander on round 3, 3 and 4; about 0.6 lands idle a turn; so no
    single big leak). Repairs: whoever loses a permanent to a theft or an exchange still uses it first (`before_theft`: a sacrifice, Magar's noting); under Rule of Law
    the noted creature's copy is the one spell (`copy_first`); an Equipment moves at most `WORN` times a main phase (Lightning Greaves went to and fro 80 times in a game); a ritual whose
    mana buys nothing stays in hand (`idle_ritual`); Abyssal Persecutor goes to whoever is out by it, and its holder wants to be rid of it: by a sacrifice, or by removal from hand
    (`last_mercy`; only `Fx::Remove` with one target).
    All together against the pilot before, fresh seeds: Magar +0.33 +- 0.61, Loki 0.00 +- 0.65, Irenicus -0.25 +- 0.63 (1,200 each): repairs, not gains.
    Shigeki's loop, answered, no longer tries to pay for a step it can't afford (`wasted`; a crash, 1 pod in about 60 of a trial version).
  - Tried there and dropped (480 paired games each unless said, points): commander kept out of attacks -2.08 +- 3.41 (Magar), -0.21 +- 2.55 (Irenicus); a noted name worth more -4.58 +- 3.85, a noted creature less
    -1.67 +- 2.70; Magar cast only with something to note +0.83 +- 2.52 / -0.42 +- 3.74 (weak / strong); Irenicus only with something to give -1.25 +- 1.91 / -1.46 +- 2.55; gifts' goad and draw worth half
    as much again -0.62 +- 2.12; their burden lighter -2.50 +- 2.88 / -3.75 +- 2.81, or heavier -1.46 +- 2.86 / -4.17 +- 3.14; Loki only with a theft at once +1.25 +- 3.65, then -0.42 +- 2.33 on 944 fresh games;
    his thefts at home worth more 0.00 +- 1.89, less -0.73 +- 1.79 (960); suspended Greater Gargadon worth its body -1.25 +- 1.29.
    Humble Defector given away for its cards (1.8 as a body): Loki +0.83 +- 1.53, on 1,800 fresh games -0.44 +- 0.71; Zaffai -0.06 +- 0.76; Magar, who gets it or meets its cards, -0.50 +- 0.45.
  - How far play is the limit there: one seat with Monte Carlo (12 rollouts, 1 round) against three default pilots, light pods, the same seeds: Loki 6 -> 15 of 50, Magar 15 -> 22 of 54, Irenicus 8 -> 11 of 54.
  - Known and left: Loki hardly ever uses Humble Defector (see above); Irenicus's creatures fight one that has
    Archfiend of the Dross's text and would lose its controller the game; cheap artifacts and small creatures held with idle mana (0 to +0.3 as a general rule, see above).
- Bounce and exile used in full (`src/answers.rs`, tests in `src/tests/answers.rs`; Brago's part in `src/brago.rs`):
  - Within a loop without end (`no_end`; `endless_from`: what entered since) Detention Sphere's cards never come back and Skyclave Apparition leaves no token (`put`: `forever`),
    Grasp of Fate goes on for tokens and commanders (`regrasps`) but waits while something else still takes boards (each round gives back what it holds). Reality Acid's victims are sacrificed at
    once (`doom`), unless a trial shows that the Acid would go with them (`doom_waits`: then at the end).
  - What costs life there is decided target by target, not taker by taker: `dear` (a trigger that punishes the aim, `bite`, may cost all but the last point of life; a ward paid with life
    stops at 10, or at 1 when nothing on the table could take the rest (`may_punish`), and is only paid for what puts the price on the others; `owing`: triggers that wait already). `in_turn` is the order: what costs nothing, what makes the others cost life, lands,
    and first of all what could answer each round (`armed`: Goblin Bombardment, Boggart Mischief). At the end comes what answers only its own end: Electro (`last_shot`: all the mana of his
    controller as damage, so after the lands), then what gives itself up to destroy something (Voracious Varmint, Yavimaya Steelcrusher, Goblin Cratermaker; only with the mana for it), then
    what would sweep the board (Nevinyrral's Disk). While creatures that die cost life (`costly_end`), Reality Acid takes first what isn't a creature, then what drains (below 20 life from the first round on, before the
    loop is known to be endless; Meathook Massacre II counts too: it returns Sidisi, who exploits Gray Merchant). It gets nothing from
    what can't be sacrificed (Alexios), which is nobody's prey for it and not `acid_on`. What Reality Acid enchants is nobody else's target. `loop_set` drops a taker only when a round really kills or draws too much; the loop stops before the opponents' answers cost the last points,
    but only if somebody can answer of its own accord (`may_sting`): what triggers is seen in the trial of the next round.
  - `cargo test --profile quick loop_table -- --ignored --nocapture` prints what the loop leaves for each of seven cards and each pair against twelve tables at 40, 15 and 6 life (1,008 loops;
    FOES, LIFE, CARDS pick one, LOG and LEFT show it). Compare it with the version before when anything here changes. Nonland permanents left on average at 40 / 15 / 6 life: 11.1 / 11.1 / 12.3
    (13.7 / 14.4 / 15.4 and 18.3 / 18.6 / 20.2 in the two versions that were merged here). 3,000 paired games of Brago in random pods against the version before: +0.5 +- 1.0 points, a quarter of the games changed. Four of the twelve tables can't be cleared by most cards: Collector Ouphe, The Immortal Sun or Stony Silence stops the copier, Smoke Bomb gives Brago's own creatures shroud.
  - `loop_random` (same command) does the same for tables at random, boards nobody looked at: 8.0 nonland permanents left instead of 8.5 before the order at the end was changed (1,415 loops:
    45 better, 34 of them by 5 or more; 26 worse, 3 of them by 5 or more; no more deaths). With Reality Acid alone at 7, 10 and 15 life against decks that drain 6.6 instead of 8.1 (300 loops). Since `costly_end` counts from the first round: 5.8, no deaths. Not
    solved: a few loops still stop with a board left. The deaths in `loop_table` are Yawgmoth's combo and Wort's Snoop, ready at instant speed before the loop starts; taking pieces of a combo first saved none (dropped).
  - `acid_on`: other removal leaves alone what Reality Acid takes anyway; a bounce may aim at the player's own Acid. Removal counts the cards a permanent holds in exile, and in danger
    of dying prefers the creature without which the danger is gone.
  - `sweep_rescue` (the pilot against exile and damage sweepers; a person is asked about both by `human_rescue`), `whisked` (Unsummon, Suspend on one's own creature), `exchanged` (Synthetic Destiny in answer to a sweeper; `exchange_gains` is a person's hint too), `cast_again` (Tidespout Tyrant),
    `attack_before` / `awaits_use` (Aethersquall Ancient, Nevinyrral's Disk after the attack). A person is offered Unsummon and Suspend against removal (`whiskers`), and against
    sweepers also Synthetic Destiny and abilities that take one creature out of the way (`lifts`: Aether Spellbomb, Decoction Module). `flick_saves`: Eerie Interlude cast to save a creature takes that one in any case
    (no trial of it sees the removal), others with it only after combat. Against removal of a single creature only a person is offered Synthetic Destiny (`destined` is the hint; the pilot never used it in 500 games). A phasing spell works against every sweeper (`phases_out`). `Fx::Aim` obeys `force` (a target chosen beforehand: copies of Resculpt, the question that names it).
  - Graveyards: `grave_prey` picks whose (`grave_open`: not a player with hexproof), `grave_window` lets opponents exile one in response to what digs in it, `grave_broken` does it to Shigeki's loop, `grave_waits` keeps the
    ability until then, `bog_worth` holds Bojuka Bog. A new effect that takes cards from a graveyard belongs in `raises`.
  - Measured on 3000 paired games a row, only the deck's own seat changed: nearly all of it is within +-0.5 points of zero, these are repairs and not gains. Mana kept for Aetherize
    (`ambush`, in `score`): +0.1 +- 0.4 and, on fresh games, +0.5 +- 0.5. Weights 0.15 and 0.6 instead of 0.3 were no better.
- The brackets, the review of plays and bounce / exile brought together:
  - Against the version before, paired seeds, 95%: 19,990 games in 1,999 random pods of all shown decks, another winner in 3,900. Wort +1.6 +- 1.2, Hapatra +1.3 +- 1.2, Gornog +1.0 +- 1.1;
    Giada -1.2 +- 1.0, Alexios -0.9 +- 0.9, Satya -1.5 +- 0.9 (but +0.6 +- 1.1 in 3,000 fresh games of her own); the others within +-0.9. No bracket changes.
  - Wort's Snoop line also answers Brago's loop: Moggcatcher finds Boggart Harbinger, who puts Kiki-Jiki on top. In `loop_table` that is table 0 (with Lathliss and Ghalta): 11.7 nonland permanents left on average
    instead of 11.5, 82 deaths instead of 51; the other eleven tables are the same as before.
  - A board of more than `HEAP` permanents: `one_of_each` weighs the abilities of equal permanents once (62 copies of Sphinx of the Revelation, each with every X, were 766 trials for each play), and `settle`
    adds up a crowd of equal energy triggers at once (each of the 62 sees every life gain: thousands). Seed 31014111 of satya,lathliss,kastral,wort didn't end in 25 minutes, now 13 s.
  - A game without a winner has an empty field in `--csv`, not a 0. Of the 17 in 20,000 eleven were stopped (`crowd`, more than 150 permanents) after 8 turns, two rounds, although somebody was winning: with `CROWD` at 80
    turns all of them end with a winner, in 0.6-20 s. Left: 5 where everybody goes at once, 1 with Abyssal Persecutor given to somebody who can't get rid of it.
- Four repairs side by side (rules, pilots, the decks that win least, the page) brought together:
  - Against the version before, paired seeds, 95%: 19,992 games in 1,666 random pods of all shown decks, another winner in 4,545. Giada +1.3 +- 1.1, Hapatra +1.2 +- 1.3, Light-Paws +1.0 +- 1.1;
    Hermes -1.6 +- 1.3, Brago -1.2 +- 1.4, Kastral -0.8 +- 1.3, Sidisi -0.8 +- 1.1; the others within +-0.4. On fresh seeds, 3,000 games each: Hermes -0.6 +- 1.5, Brago 0.0 +- 1.5.
  - Hermes, if he loses anything (the fresh block doesn't confirm it): probably the rule that a commander returned to hand may stay there and is cast again without tax (-1.0 +- 1.2 with the rules part alone; in 32 of 45
    games with another result for him a hand with a commander in it was the first thing that differed). Right as it is, not to be tuned away.
  - `loop_table`: 11.6 nonland permanents left and 95 deaths, as before, though commanders may go to hand now.
  - Where the parts meet: `before_draws` leaves a person alone before the end step as before the upkeep; `piece_card` knows a held commander and what is detained.
  - Large numbers: Unnatural Growth in combats without end doubled power until a list of each single mana took 13 GB (`plan_colors`: at most 128 units; `HUGE`: nothing is doubled beyond). Naru Meha or Dualcaster Mage and
    Irenicus's Vile Duplication copy each other for ever: at most 20 a turn (`copy_spell`). An Equipment that Minimus Containment made a Treasure comes off and can't be equipped or unattached any more (it paid for that with itself).
    All three came up in 20,000 random games (two of them in the version before too). After a merge play such a block, with a limit on memory and time: `ulimit -v`, `timeout`.
  - Brackets measured again, with Jon Irenicus among the 3s: none changes (Alexios 54% / 26%, Gornog 49% in 3, Irenicus 11% in 3). Speed as before: 51-52 s of CPU against 53 for the same 360 games.
- Small repairs before the release (`src/tests/minor.rs`), with a person's answers to their own spells merged in:
  - A land that wears out (Sandstone Needle, Remote Farm) pays last, like what is sacrificed (`sources`). It paid first, so every cheap card looked worse than the land it cost: that was why Alexios held
    Equipment for turns with mana to spare.
  - Loki: a spell on a creature of his player's own is judged together with the attack (`pays_in_combat`), as one that takes a creature always was. Before, haste for himself was compared without its combat.
  - `before_theft` also for a creature given to somebody else (Wrong Turn) or back to its owner (Coveted Falcon, Homeward Path). For a Volatile Stormdrake in return a middling creature is let go on purpose:
    the trial says so (Ghalta is sacrificed). A person's window against somebody's Loki is the one as the spell is cast (`respond_protect`), and at the theft only if nobody asked then (`OnStack.warned`: a spell with `Fx::Aim` has its target only by `declare`); no `respond_sac` under split second.
  - What becomes of a permanent is said in words in the log (`goes`), never by the name of `How`.
  - Paired against the version before, 2,000 games each, 95%: Alexios +0.40 +- 0.69, fresh -0.05 +- 0.79; Loki +0.40 +- 0.89, fresh -0.05 +- 0.92; Irenicus -0.55 +- 0.40, fresh -0.15 +- 0.43 (the others answer his thefts);
    Light-Paws +0.10 +- 0.39; 2,000 games in 500 random pods, 65 with another winner, no deck outside its error. Repairs, not gains.
  - Tried and dropped: Bedlam held while its player has no creature: Alexios -0.35 +- 0.33 (2 games won, 9 lost of 2,000). Into Ruric Thar for 6 life it is cast as before.
- More small repairs (`src/tests/minor.rs`):
  - One's own Persecutor or a threat (`mercy_first`): the Persecutor when that wins at once, else both on copies: not dying (`danger`) comes first, then the score.
  - One question about one theft: `aim_theft` (target and theft together); `targeted` forgets only what was asked about its own target (`heed`).
  - What one's own spell does to its target is read from how it leaves (`Game::parted`, set in `put`), not from where its card turns up. The page only looks for ": respond first?" at the end.
  - `Ask::Attack.must` is what attacks whatever is chosen, tried out with `settled`: a creature that attacks only alone may stand in for the others that have to, or be the one that must.
  - Exchanged text boxes (`skin`) keep the creature's own types beyond the turn (`csub_after`); a creature turned face down stays so with the text it was given (`turn_into`: layer 1, then layer 3).
  - Paired against the version before: 1,012 games in 253 random pods, none differs (only positions with a Persecutor, an exchange or a copied trigger can); 2,400 in 150 pods with Irenicus: 27 differ, 14 winners, his 3 won and 4 lost.
- What Monte Carlo would do otherwise, and what that wins (`src/second.rs`, `src/lab.rs`, `tools/second.py`): for finding what to teach the default pilot. `Game::second` is one seat with a second opinion: the default pilot decides as
  ever (every rule of its own stays), then its play and up to three others are played out with hidden cards reshuffled. Nobody else at the table changes. Random numbers come from the position, never from the game's own.
  - `podsim differ loki -n 40 --seed 1 --out d.json`: the default pilot's games (three other decks drawn for each seed, or name four, the watched one first; `--without DECK,DECK`); one line for each decision where the other play did
    better: turn, kind, both in words, `gain` +- `se`. The gain comes from `--check` new playouts of `--check-rounds` rounds with other hidden cards, so it isn't the maximum of noise: many are negative. `--same` checks each game against one
    without the second opinion. Then `tools/second.py d.json [--kind hold,more] [--card Magar] [--examples 20]`: sums by kind, card and pair of plays, and seeds for `podsim watch POD --seed SEED`.
  - `podsim split loki -n 100 --seed 1 --ways full,main,commander+hold@12/1 --out s.json`, `tools/second.py s.json`: games won when Monte Carlo is followed only in some kinds of decision, paired with the default pilot's on the same seeds.
    `@rollouts/rounds/check/check-rounds`. Kinds: `commander` (cast or not), `target` (same card, another target, X or mode), `spell`, `ability` (also Equipment), `hold` (pass instead), `more` (play instead of passing), `attack`, `endstep`,
    `trick` (combat), `choice` (`try_each`), `block`. `main` = the first seven, what `--mc` decides; `every` = all; `full` = a seat as `--mc` makes it (which also drops the pilot's own rules for waiting).
    A file can be added to: the same seeds with other ways are put together.
  - Not covered: counterspells and other answers on the stack, mulligans, land drops, plays the default pilot never lists. A new kind: an entry in `Kind` and a `second_*` where the pilot decides.
  - Kinds are only offered plays of their own kind, so their gains needn't add up to that of `main`. Over 100 permanents nobody is asked (`crowded`). A choice while an effect resolves is played on without the rest of that effect, as in `try_each`.
  - Measured at 4d0c24c, random pods without Wort and Brago, about 248 paired games a deck, points of games won, 95%: `main@12/1` Hermes +16.5 +- 7.2 (from 21%), Loki +11.4 +- 6.4 (17%), Magar +14.6 +- 6.9 (24%).
    By kind (210 games): `spell` +7.1 +- 7.0 / +4.3 +- 6.2 / +8.6 +- 6.1; `ability` +4.8 +- 5.1 / +0.5 +- 5.0 / +6.2 +- 5.1; `more` +1.9 +- 4.6 / +5.7 +- 5.6 / +1.0 +- 3.2; `hold` 0.0 +- 6.1 / -5.7 +- 5.2 / +2.9 +- 6.1; `commander`
    +1.4 +- 4.3 / -2.9 +- 4.8 / +1.0 +- 6.3. Attacks, blocks, tricks, targets and choices alone: nothing to be seen in 110 games (+-3 to +-8). Two rounds or 24 playouts instead of 12: no difference in 50 games (+-13 to +-18), up to 2.6 times the time.
  - What came of it for Hermes: nothing that wins games. The aim was +2 points; the two rules that were kept are worth +0.10 +- 0.68 (4,000 paired games in random pods, 22.0% before; CPU 0.144 s a game before and after). 2,000 random pods without
    Hermes: no deck clearly worse for a reason of its own (six decks have landcycling: 30 games won, 21 lost; Sai, who has none, 1 won and 8 lost), CPU unchanged.
    - Kept (`in_time`), as plainly right and free: with a creature that scries by attacking (Hermes with a Bird, scry 2) cards are drawn after the attack (alone +0.45 +- 0.78 on 1,324 games); landcycling when there is no land in hand and
      fewer than seven on the battlefield (+1.3 +- 1.0 on the first 603 games, +0.08 +- 0.68 on 1,324 fresh ones; Monte Carlo likes it in rounds 4 to 7, +2.7 +- 2.0, where the trial saw a loss).
    - The means of all options in 2,701 of Hermes's decisions (152 games, 12 playouts each), compared with their scores: the best play against passing +0.30 +- 0.31, attacks other than the pilot's -2.5 +- 0.8. No kind of decision is wrong as a whole; what
      Monte Carlo wins comes from the single position. Candidates by card, each changed and measured: Aether Barrier worth 2 less (-1.7 +- 1.3), Candlekeep Inspiration held for a bigger attack (-0.8 +- 2.0 and -3.3 +- 2.4), Rogue's Passage 3 less (+0.2 +- 0.3),
      convoke after combat (+1.3 +- 1.1, fresh +0.08 +- 0.77), all untargeted spells after combat (+1.5 +- 3.0, fresh -0.2 +- 2.1), no early bounce (0.0 +- 0.8). Also nothing (225 to 1,000 games, so only big effects are ruled out): Hermes or the Staff worth more or less, Staff always first
      in searches, small creatures worth more or less, Mass Polymorph for two or for four creatures, other limits for the scry, no mulligan for a hand with a giant or for two of them, Hermes at home, counterspell mana worth 0 or 2.5.
    - The scales of `own` (mana, life, creatures, engines, hand, the opponents, danger, `focus`), 0.6 to 1.8 times: no gain to be seen for all decks (at most +1.4 +- 1.9 to 2.4 on 660 games) or for Hermes (1,000; creatures x0.8 looked like +1.9, on 1,903 fresh games -0.6 +- 1.8).
    - A trap: a seat's own scale for `own(p)` is also what the *opponents* see when they judge that seat. Mana x0.45 for one seat looked like +11 points for every deck and +17 for Hermes: it only seemed weak and was left alone. A switch must go by who judges, not by who is judged.
    - Few playouts are no way out: `main@4/1` -2.4 +- 6.5 at 14 times the CPU time, `spell+ability@4/1` +3.2 +- 6.4 at 5 times (247 games); `main@12/1` on 52 other games -7.7 +- 14.9, so the +16.5 above is probably too high.
    - Where Hermes loses (400 watched games): 140 never see a giant (3 won), 101 of those are over before round 8; from round 3 on the mana is used up with six cards in hand. Solve the Equation finds Mass Polymorph (half of 53) and Fabricate the Staff (half of 63) by themselves.
- Magar, what the default pilot learned from that (`src/tests/magar.rs`): two repairs, far less than what Monte Carlo wins.
  - Kept: a piece that a combo wants in the graveyard counts as arriving there when it is discarded (`combo_keep`). Savage Beating, his best spell to note, was held back in hand like a piece to be cast: in 3,000 games it is discarded 509 times
    instead of 191 and noted 397 times instead of 309.
  - Kept, a rule: loyalty abilities are at sorcery speed for every planeswalker (606.3; `Db::add`). Professor Onyx's data didn't say so, and she was used in opponents' turns. No difference in wins: -0.13 +- 0.41 (1,500 paired games).
  - Both against 4d0c24c, paired, fresh seeds, 95%: 3,000 games in random pods of all decks +1.13 +- 0.70 (19.1% to 20.2%; 74 won, 40 lost). 880 games without him: every one the same. CPU time +2%. (Later games didn't show this gain again: +0.36 +- 0.45 in all, see below.)
  - His plan in those 3,000 games, before / after: a big spell in the graveyard in 82% / 84% of the games (median round 4), a big one noted 40.0% / 40.2% (round 6), the first free big spell 36.3% / 36.6% (round 6), free big casts a game 1.5 / 1.9
    (Savage Beating again and again). So he gets there no oftener and no sooner; what is noted is better. In about half of his turns with Magar and a big spell in the graveyard at hand nothing is noted: open.
  - Dropped, paired, 95%: a spell that draws before a play that can still be paid after it +0.30 +- 1.18 (2,000, and a third more time); the mana to note a big spell always kept for the end step +0.40 +- 1.32 (2,000), fresh, without
    the bonus for mana left to note, -0.48 +- 0.97 (1,470); Anger and Filth never cast and worth more in the graveyard -0.24 +- 0.64 (2,050); a creature without a way past blockers worth more -0.20 +- 0.55 (2,000).
    In one block of 3,896 games with 19 weights drawn at random (yard, evasion on the battlefield, haste, mulligans for a discard outlet, lands, hand, life, danger, blocks): none outside +-2.5, so only large effects are excluded.
  - Beware when weights in `own` are tried out: the others at the table judge the player with the same function (`weights`, `score`). With lands and hand of his counted for less he won 38% instead of 20%, only because they thought him harmless
    and left him alone. Try such a weight for his own decisions only; then nothing was left of it.
- Hermes, Loki and Magar brought together (default pilot against 4d0c24c, paired seeds, 95%, intervals by pods, points of games won):
  - 20,004 games in 1,667 random pods of all 22 decks, another winner in 1,381: Loki +2.38 +- 1.00 (10.9% to 13.3%), Magar +0.78 +- 0.74 (18.4% to 19.2%), Hermes -0.28 +- 0.73 (20.9% to 20.7%). 9,000 fresh games, every pod with Gisa, Gornog or
    Hermes: Loki +0.82 +- 1.43, Magar +0.58 +- 1.45, Hermes +0.18 +- 0.79. Both blocks: Loki +1.98 +- 0.83, Magar +0.73 +- 0.67, Hermes -0.04 +- 0.54. (All blocks together below: only Loki's gain holds.)
  - The others: Sidisi +0.78 +- 0.61, Zaffai +0.52 +- 0.53 (both have landcycling); Gisa -0.63 +- 0.37, on both blocks alike. Without Loki and Magar at the table she loses 0.33 +- 0.32, with one of them 1.5. In 83 of the 87 games without them that ended
    otherwise for her an opponent played differently first (landcycling, Hermes's attack before the draw); in 4 (1 won, 3 lost) she discarded Gravecrawler, as she should, by Magar's repair. So she pays for what the others gain. All the rest within +-0.4.
  - CPU a game: 0.141 to 0.147 s (+4.5%), pods with Loki +25%, with Magar +3%, with Hermes +4%. The slowest 1% of 2,000 games: over 1.34 s before, 1.23 s now; the slowest one 11.7 / 11.6 s. WebAssembly, 720 games each: +8% in random pods, +18% with Loki.
  - Found on the way, older than all this: Satya with Aethergeode Miner, Cayth and Decoction Module makes a creature for nothing as often as he likes, 40 in each combat, and Lightning Runner paid for combat after combat against somebody who took no damage:
    1,300 permanents, a turn that didn't end in ten minutes (irenicus,satya,sidisi,kastral, seed 71011216; 23 s now). Above `MOB` (400) permanents a choice in the attack takes the first option and
    a turn's combats are cut short (tightened since, see Vren and Sephiroth together). 2,880 games of the slowest pods and of Satya's were the same as without it.
  - The table in the README: its intervals go by pods now. By single games they were too narrow (+-1.5 where +-2 is right), and two drawings of 1,668 pods gave Shigeki 35.7 and 31.6 with the same pilot or nearly so.
  - Brackets measured again: none changes. `--measure` gives Loki 16% in the common field, 9% before (40 games won, 10 lost of 480): luck with those 60 threes, see 13% above. By turns and win rate alone the tool would put Hermes, Irenicus, Loki and Magar in 2.
- After two reviews of that (paired, 95%, points of games won):
  - All blocks of the three together against 4d0c24c, weighted by their precision (the two above, 2,476 to 2,568 games a deck, 1,040 with Loki, 3,000 in random pods, and 8,840 with the repairs below, 3,700 to 3,884 a deck):
    Loki +2.10 +- 0.51, Magar +0.36 +- 0.45, Hermes +0.16 +- 0.41. Without the first block: +2.00 +- 0.59, +0.11 +- 0.56, +0.37 +- 0.49. So Loki wins about 13% instead of 11%; for Magar and Hermes no gain is shown.
    In the 8,840 games (each pod with one of the three at least) Sai lost 1.6 +- 1.4, Irenicus 1.4 +- 1.4 and Borg 1.4 +- 1.2; in the first block, random pods, all three were within -0.5. The repairs against the state before them, the same games:
    Loki -0.21 +- 0.36, Magar +0.10 +- 0.23, Hermes -0.11 +- 0.42.
  - Repaired: landcycling had its bonus (`in_time`) even after the land for the turn, so that Giada cycled Angel of the Ruins instead of casting Dazzling Angel (loki,irenicus,giada,gisa, seed 640000150, turn 9). After the land it now needs mana that no
    spell in hand can use. The seven decks with landcycling, 5,492 games: 68 won, 60 lost against before; no bonus at all after the land drop 103 / 100, and none at any time (7,604 other games) 119 / 134: it is about looks, not wins.
  - Looked at and left: `loot_ahead` counts on a Loki who is still in the command zone (the Closet cast before him). Without that -0.37 +- 0.64 (2,684 games), without `loot_ahead` -1.01 +- 0.81: it stays as it is.
  - Tried for Magar and dropped: with him out, big spells discarded much more readily (`better_dead` 0.3 or 0.7 of what noting is worth instead of 0.1): -1.24 +- 0.94, -0.77 +- 1.10 (2,740 games).
  - Tried for Magar and dropped (paired, 2,000 games each, pods with him): a noted creature stays out of an attack on a player who has a blocker that survives it (toughness 4 or more and the like). The pilot does
    that by itself: of about 1,470 noted creatures that could attack in 400 games, 67 went at such a player, all but one of them in a group larger than the good blockers. Forbidden altogether: -0.55 +- 0.70. A noted
    creature worth more when every blocker would die (`gets_past` 0.3 or 0.5 instead of 0.15): -0.10 +- 0.60, -0.35 +- 0.88; worth less when only survivors face it (0.05): 0.00 +- 0.52; all three -0.45 +- 0.92.
  - Open: Geier Reach Sanitarium before Magar on round 3; Final Parting instead of Magar with big spells in the graveyard (magar,hermes,loki,kastral, seed 880003, turn 26); Proteus Staff on an opponent's commander while Hermes has five Birds
    (hermes,sai,alexios,lightpaws, seed 870003, turn 32); single turns of Loki's playouts that come out worse than the old rules (three playouts are few).
  - Three games the owner sent. Perch Protection with the gift, cast by Monte Carlo at 41 life with nobody near (a phased-out board looks safe for the two rounds it plays out): `no_idle_gift` offers it only
    from danger 8 on, besides `perch_answer`; Kastral +0.17 +- 0.72 (1,200 paired games, basic pilot). Irenicus kept a 1/1 with shadow: shadow counts as evasion in `gifts_value`, and a gift goaded by its
    owner is worth half to who holds it (-0.07 +- 0.88, 3,000 games: neutral, kept as the owner's play). Dropped: always giving something -1.30 +- 1.25, only what is worth less than 6 -1.57 +- 1.10 (1,464 each),
    a gift worth nothing to its holder -1.33 +- 1.04 (3,000). Krenko made one Goblin because Gornog had made him a Coward: right, but nothing said so; now the log does, and the tile (`PermSnap.13`).
- Vren and Sephiroth brought together (24 decks now; default pilot, 95%, intervals by pods):
  - Eight pods of older decks x 150 games against 39b73e6: 1,194 of 1,200 the same. One is Satya's Miner without end (ghalta,satya,zaffai,borg, seed 770151), cut shorter by the new limits below, the winner is another; the other five have a creature that is exiled instead of dying (Rest in Peace, finality counters): it no longer counts as dead, so its own death
    abilities stay silent, what waits for a death doesn't see it, and what waits for a creature to leave (Soulherder, Dour Port-Mage) does.
  - A rest of Sephiroth and an exile by Vren: he goes to the command zone (`sephiroth_does_not_rest_when_vren_exiles_him`); what he gives up to return makes a Rat. A creature without abilities (Dress Down) can still be modified.
  - 20,016 games in 1,668 random pods: Vren 42.5 +- 2.2%, Sephiroth 16.7 +- 1.5%, 6 games without a winner. The others are within about 3 points of the table before. With Vren at the table (about 400 games a deck, +-5) those lose most
    that live by few creatures or by their graveyard: Brago 27% instead of 48, Light-Paws 32 / 48, Shigeki 17 / 32, Magar 7 / 19; Alexios, Satya, Sai and Hermes don't notice him.
  - A turn that didn't end (satya,lightpaws,magar,irenicus, seed 6054008: 690 permanents; the engine before has it too): above `MOB` permanents nobody plays anything during combat, only the `AGAIN` largest attacks and none are tried,
    without looking at the combats after it, and there is one further combat at most. A minute now instead of more than fifteen.
  - Brackets measured again with both in the field: none changes. Vren: 53% among the threes, 37% among the fours, so 4. Brago 55 / 24, Alexios 51 / 29, Sidisi 24% among the twos and 22% among the threes. Sephiroth: 3 by the rules (Farewell) and by the owner's word.
  - WebAssembly against the command line, 480 games: 3 end otherwise, from choices that are worth the same but for the rounding (first difference in each: which creature gets the Equipment or is cast first). Pods of older decks have as many.
  - `tools/images.py`: Scryfall answers 429 when asked too fast; it waits a minute and goes on.
  - 60 random pods with one of the two or both x 40 games: no crash, none that hangs.
- Xyris, complete (29.8 +- 2.4% in 200 random pods x 10 games, before the critics 30.3 on other seeds; `src/xyris.rs`, the lines after "--- xyris and ivy"; before, 12 of its cards were missing; the cards that are gone are tested through `src/tests/xyris_before.json`):
  - `wheel_waits` (the owner's word: no wheel before Xyris is there): a deck whose commander `gorges` keeps wheels, Burning Inquiry, the Archivist, the Bell and Geier Reach until he is on the battlefield, miracles too, and Forced Fruition. Unless
    the wheel kills an opponent (`wheel_kills`: Razorkin Needlehead, Scrawling Crawler, Cool but Rude), or from round 5 on two mana or more are missing and no land is in hand (`comes_late`). A person may do it all the same; the hint waits.
    Paired, 95%, against wheeling whenever the score likes it: +1.8 +- 1.5 points (1,000 games), fresh +0.5 +- 1.4 (1,200). The exception for a commander who can't come: 2 games won, none lost of 870; kept because waiting is senseless then.
  - Dropped although it wins: Xyris with a `value` of 1 instead of 5: +5.5 +- 2.7 (1,000 games), fresh +4.5 +- 2.5 (1,200); 3: +2.2 +- 2.0, 8: -4.4 +- 4.3. But the opponents then don't think him worth a removal spell, and his own player doesn't protect him
    (`decisive_denial` fails). With the full 5 in everybody else's turn and 1 in his own (he is cast a little later) nothing is left of it: +1.7 +- 2.0 (1,000), fresh -0.9 +- 1.8 (1,130). Beware of such gains when tuning a value.
  - `kill_line`: before the attack, up to two plays (a permanent or ability that makes every creature bigger) after which it kills a player who otherwise lives, if the pilot's own score agrees. 29 Snakes used to stay at home with Purphoros in hand.
    +0.5 +- 0.9 (1,000 games, 16 won, 11 lost), fresh +0.3 +- 0.9 (1,200: 17 / 13): neutral, kept as plainly right.
  - `tops_now`: Mystical Tutor in the end step before his own turn, once Xyris is there (+0.2 +- 0.6, 870 games: neutral; playouts liked it; it was never cast before).
  - (The figures for waiting, `kill_line` fresh, `tops_now` and `comes_late` were taken with `value` 1.)
  - Tried and dropped (1,000 paired games each unless said): wheels after combat -1.4 +- 1.6 (800; before it the new cards can still be played); pump only for 5 points more than nothing +0.4 +- 1.0; protective instants not used as pump 0.0 +- 2.1
    (190); howling mines worth nothing before he is there -1.3 +- 2.4 (780); Shared Animosity and Beastmaster Ascension judged with the attack -0.1 +- 1.4 (800); danger counted 40% less +0.1 +- 1.2 (780); haste for him judged with the attack
    3 lost, 0 won (780); no later than round 5 for `comes_late` nothing; the Tutor at every end step -0.1 +- 1.0.
  - After two critics had read his games (paired, 95%; `guide_line`, `beacon_line`, `wheel_last` and `soars` together +0.25 +- 1.79 on 800 games, fresh +1.33 +- 2.08 on 1,200: 67 won, 51 lost; kept as plainly right, not as shown gains):
    a Spirit Guide is exiled only together with a spell that its mana makes castable, and then both at once (`guide_line`; 27 of 94 were thrown away before; a trial of the Guide alone sees nothing); Command Beacon as the land, its ability, then
    Xyris without the tax, when he can't be cast otherwise this turn (`beacon_line`, before the land is chosen); a permanent in hand comes before the wheel that would take it, if there is mana for both (`wheel_last`); an opponent's Beastmaster Ascension
    that the next attack fills counts in `danger` and is destroyed when that saves its player (`soars`). `feast_waits`: Forced Fruition isn't suggested to a person either while he isn't there.
  - Tried and dropped: Kindred Discovery worth more the more Snakes there are, and judged with the attack. With six more copies of it in the deck, 800 paired games: -1.50 +- 1.76, four times as much -2.38 +- 2.08. The draw isn't optional (65 Snakes attacking
    empty the library), five mana buy no other card that turn, and more than seven cards are discarded. So it is still cast in only half of the turns in which it could be.
  - Not played: Arcane Denial's cards aren't counted when it decides whether to counter; Kindred Discovery always names Snake. No two-card combo (Commander Spellbook knows none; Xyris + a wheel + Purphoros, Impact Tremors or Witty Roastmaster are three).
- Ivy (`src/ivy.rs`, tests in `src/tests/ivy.rs`; what has to be looked for goes by `any.ivy`; the two sideboard cards are tested through `src/tests/ivy_side.json`):
  - Whoever has such a card in the deck, and every person once an Ivy or a Precursor Golem is on the table, chooses a spell's one target as it is cast (`aims_first`: `Action::At`, with `ivy_options` for a pilot; `HALF` and X as before). What
    a spell costs then depends on the target (`aimed_less`, `Game::aim_at` while a play is only judged). Other pilots' targets are fixed by `declare` for their real spells, not in their trials: they don't reckon with Ivy.
    `on_aim` (right after the cast triggers) emits `Ev::Aimed` (a spell was cast with this target; `amount` 1: its only one) and `Ev::Marked` (it became a target, copies too), and notes who will copy it; `echo` makes the copies once those triggers have
    resolved, before the spell and even if it was countered. A new targeted effect that Ivy should copy belongs in `clause` (loki.rs) and, if it is harmful, in `hurts`. `two_targets`: no copy (Echocasting Symposium). `aim_free`: rebound and paradigm.
  - Mutate: `Action::At(from, MUTATE, creature)`. A merged permanent has `Perm::pile` (its cards and tokens, the top one first), and `Perm::card` is a number beyond the database: `Game::piles` says what card that is, everything of the topmost with the
    abilities of all (`Card::merged`; the numbers belong to the game, so they don't depend on others). `def` and `hot` know such numbers, `db.cards[..]` doesn't: never index it with a permanent's card. `Perm::real` is the card itself (instead of
    `orig.unwrap_or(card)`), `Perm::cards` all of them; what moves a permanent's card somewhere has to move all (`put_pile`, `flicker`, exile until something leaves). `Game::face` is the card to show: whatever goes to the page.
    Token copies of a merged permanent simply have its number. The new rule of a creature card has to be named in `Card::merged`, or it is lost underneath.
  - The legend rule goes by name for merged permanents; `Perm::common` (isn't legendary) is copied along; `many_legends`: Hall of Echoes. A pilot puts the bigger creature on top (`mutate_onto` tries both): then the pile isn't legendary and every copy stays.
  - A crowd of Golems: a spell is copied at most `MANY` times for them, and nobody gets more than 150 permanents from copies (a kicked Rite of Replication with three Precursor Golems took minutes).
  - Strength: 22.4 +- 2.2% in 200 random pods x 10 games, 20.8% in the common field (480), 25.5 +- 2.3% among the decks of bracket 2, 26.1 +- 2.7% of bracket 3 (before the critics 26.1 and 25.6: no difference, bracket 3 is a coin toss).
  - Kept, as plainly right (`body_first`, paired, 95%): Ivy is cast before a spell that she could copy if there is the mana for both, and another creature before a spell that would only go to her: +0.5 +- 1.8 (600 games, 15 won, 12 lost);
    the second half alone before that +1.4 +- 1.4 (500). Spells on one's own creatures are judged together with the attack (without: -2.2 +- 3.3 on 500).
  - Tried and dropped (500 paired games each): spells wait for her as long as she could come this turn or the next -0.6 +- 3.0; a spell for her alone counts for less while there is nobody else to aim at +0.4 +- 2.0; `voltron`, as Light-Paws has it,
    -12.0 +- 4.4 (probably since everybody then counts her damage towards 21; not looked into); only its parts, for her own player: how fast she kills -0.4 +- 2.5 (weight 8) and +0.8 +- 2.0 (3), how safe she is -0.4 +- 2.1; Ivy worth 6 more
    in blocks and attacks +0.3 +- 1.0 (600). (All but the last, and the +1.4 and -2.2 above, were taken while Wild Growth and Utopia Sprawl were never cast with Ivy out: repaired since.)
  - After two critics had read her games (paired, 95%, all together fresh -0.1 +- 0.5 on 1,200 games: 5 won, 6 lost: neutral, kept as plainly right): the mana for an instant that makes the attack kill somebody stays there (`pump_kills`, and the attack
    goes where it kills: `pump_attack`; alone on the first block +0.9 +- 1.0, 10 won, 3 lost of 800); an opponent's Aura on her is destroyed first when that and the best play after it are worth more than the best two plays without (`freed_first`: `ranked`
    guesses what the rest of the mana buys by the board as it is now); Hall of Echoes doesn't pay for itself and is still a land in the score (it is used about once in 80 games all the same).
    A permanent that does something for each spell aimed at a creature comes before such a spell (`watcher_first`: Vesuvan Duplimancy, Season of Growth, Ms. Marvel): -0.1 +- 0.9 (800: 8 won, 9 lost), kept as plainly right.
    Dropped: more than nine cards in hand worth next to nothing for her too -0.1 +- 0.8 (800).
  - `Perm::sized`: a base power and toughness given by a spell (`base_pt` with `it`) and when; an Aura that enters later and sets them too wins (613.7). `only_solid`: a trigger with nothing but indestructible targets takes one, and the rest of it happens.
    `protect_both` also runs for other players' protective instants while an Ivy is there, countered or not.
  - Not exact: what `podsim cards ivy` lists. Abilities that an Aura gives are the Aura's. Only the uppermost card of a merged permanent is suspended, championed or put away by the few effects that do that with one card. An effect that makes a permanent a
    copy for a turn (Hall of Echoes, a manifested card) can't be mutated onto. Bridgeworks Battle chooses its targets as it resolves, so nothing sees them.
- Vren and Sephiroth reviewed card by card, then repaired:
  - Hidden hands: an effect that takes cards from a hand goes through `discard`, `discard_these` or `unseen`; `Player::masked` then keeps what they really were out of everybody else's score. What counts cards "seen" must not look at
    `gone` or `m.orig` directly (face-down cards). Windfall and wheels depended on hidden cards before.
  - Free casts during a resolution go through `ways` / `castable_free` (none under an opposing Teferi); `playable_free` is for "you may play it this turn".
  - `last_stand` (blocks, every deck): only when the player would die with the chosen blocks. 10,000 paired games in two blocks: no deck clearly better or worse.
  - A bounce land isn't played with no other land on the battlefield. A land that animated itself (`saved_land`, only `Fx::Animate`) isn't tapped for mana before it attacks: gornog +0.22 +- 0.17 (6,000).
  - `Card.sized` marks triggers that read their own source's power; at tables with Sephiroth they resolve after what makes it bigger. Equipment that pays by attacking or by modifying is judged with the attack.
  - Whether a cost can be paid must not depend on the depth of a copy: `is_human` is true only at depth 0, `Game.seated` carries the seat into copies. After a change to mana sources run `many_seats` with DECK=gornog.
  - `PermSnap` has 15 fields; the last names cell, shield, stun, finality and keyword counters for the tile.
  - Paired against the engines before, 3,000 games each: Vren -0.27 +- 0.81, Sephiroth +0.20 +- 0.87.
  - Tried and dropped: Vren held for other players' turns with a flash enabler -1.17 +- 0.56; {3} kept for Sephiroth's return -0.33 +- 0.51; a value for attached gear -0.07 +- 0.86.
  - Open: Dark Ritual for Mind Stone instead of Vren in round 2 (vren,sai,alexios,zaffai, seed 53100); Village Rites in answer to one's own edict is offered to a person only; opponents answer Tragic Arrogance after the choices are known;
    Glimmer Lens is equipped in a third of the cases; instants (Deflecting Palm, Dawn Charm, Boros Charm, Return the Favor) and Legion Leadership are rarely cast.
- Building blocks for converted cards (`src/blocks.rs`, marked `// --- blocks` elsewhere; tests `src/tests/blocks.rs`, whose cards `tools/forge_decks.py --test` writes from the names in it: run it after adding a card there):
  delayed triggers (`Later`, `Soon`), what a permanent gives to others (`lend`: triggers and abilities, `LENT` onwards in the ability's number), eminence (`Zone::Command`, `less_home`), blocks forbidden by a filter (`evade`),
  replacements for tokens, counters and damage (`token_times`, `growth`, `damage`), changed shapes (`Fx::Shape`), other faces (`FlipOver`), the chosen colour (`H`), what an earlier part did (`Watch`, then `done` / `did`), each behind its `Any` flag.
  - Subtypes have bits per `Db`, for the decks that are loaded, and only those that some filter mentions: an effect that looks for a type by itself has to ask for it while it is parsed (`an_army`). In tests `db().sub_bit`.
  - Spells and cards that aren't on the battlefield have the id 0: ask `fits` with `HOME`, not 0, for a card in the command zone, or "another" is never true.
  - Attacks and combat damage as one event (`AttackWith`, `HitAny`...) don't go through `emit`: `emit_once` does the command zone and lent triggers for them.
  - The filter word `more` things (`More`: equipped, grown, from:exile, beside:{...}) cost time in `fits`; a deck without them never gets there.
  - `tools/forge_gaps.py` ranks what is missing by the cards it opens (its last line: what the median precon could reach with all of the list, at most). After this round 15 more parts give +2.6 points at most, 40 give +4.8.
  - Kinds of mistake the readings found: a counterspell in a mode or a trigger (it has a window of its own); one target for each player; two targets that a later part means both; the size of "it" after "it" has become the target;
    counters of what was sacrificed as a cost (`src.charge`); {T} and "tap an untapped ..." counting the source twice; keywords of a token that is another face (the engine reads keywords from card text only); "if you do" when nothing happened.
- The four Bloomburrow precons (`bello`, `zinnia`, `bumbleflower`, `hazel`; engine `src/bloom.rs`, marked `// --- blocks` elsewhere; tests `src/tests/bloom.rs`): converted first (72 to 90% of the cards), the rest by hand;
  `source` in `data/cards/<deck>.json` names the ones by hand.
  - New parts: Classes (`level`, `level_up`), `tick` (how often an ability resolved this turn), `ascend` / `blessed`, `escape`, `gift`, `emblem`, `offer` (tempting offers), `hold` (control as long as the source stays), `lend_kid` (offspring for
    every creature spell), `token_with` / `token_trio` / `swaps` (tokens that come with others), `lend_kept` (abilities of exiled cards), `free_hand`, `token_mana`. Behind `Any.bloom` / `kids` / `golds`...: old tables don't get there.
  - Zinnia's offspring is the X of `Action::Cast`: `KID - x`, so it goes with a spell that has an X of its own. Lent abilities have a hidden card of their own; the log and the questions name the one that gives them (`Card.giver`).
  - A Treasure that is a Food (Gourmand's Talent) has the abilities the Foods get, and may pay for its own by being sacrificed: after `pay` the source can be gone (`Action::Ability`).
  - Effects without targets that ask twice use up `used`: `{"do": "anew"}` between them lets the second one choose the same again (Rootcast Apprenticeship).
  - Pilot plans, in short. Bello: mana to round 3 or 4, then artifacts and enchantments of mana value 4 or more, which attack in his own turn (indestructible, a card for each hit) and don't block.
    Zinnia: cheap creatures with an ability on entering, the 2 for the copy whenever it is there; many 1/1s make her hit hard. Bumbleflower: two spells in each turn that can have two, counters on what attacks (flying), cards given to whoever is no
    threat. Hazel: tokens first, the best of them copied at each end step (a Squirrel twice), her mana from untapped tokens for one big turn; drains and Beastmaster Ascension finish. All of it is the ordinary pilot with values, no rules for one deck.
  - A commander's `value` had better be low for three of the four (the likely reason, not tested by itself: the others at the table judge with the same number and attack who has it). 1,000 games in one or two fixed pods each (+-2.5 for each number):
    Bello 8 / 5 / 2.5 / 0.5 won 14.5 / 19.7 / 24.0 / 29.6%, in another pod 5 / 0.5 won 15.1 / 24.5; Hazel 8 / 5 / 2.5 / 0.5 11.7 / 14.4 (other seeds 15.5) / 18.3 / 18.6, in another pod 21.3 / 21.4 / 20.0; Zinnia 4 / 2 / 0.3 13.1 / 15.7 / 16.5; Bumbleflower 4 / 2 / 0.3
    17.0 / 14.6 / 14.0. So 0.5, 2.5, 1 (not played itself) and 4; only Bello's is beyond doubt, on two pods. Higher values for engine cards that stay in hand (Moldervine Reclamation 7, Berserkers' Onslaught 6.5 and a few others): nothing in 1,000 games each of Hazel and Bello.
  - 3,136 games each against every three of the eight other precons: Bello 26.3 +- 2.4%, Hazel 21.0 +- 1.8, Zinnia 20.7 +- 1.9, Bumbleflower 14.8 +- 2.0; 3,000 games each in 250 random pods of all 28 decks: Bello 22.5 +- 1.7, Zinnia 19.8 +- 1.8, Hazel 19.6 +- 1.8, Bumbleflower 14.9 +- 1.5. Two games of Bello had no winner.
  - Open: Moldervine Reclamation, Berserkers' Onslaught, Helm of the Host and Ghirapur Orrery are often still in hand at the end; Riot Control and Illusionist's Gambit are hardly ever cast. Not tuned beyond the commanders.
- Xyris, Ivy, the repairs from the comparison and the building blocks brought together (`src/tests/ivy_meets.rs`, the end of `src/tests/gaps.rs`; both load a pasted deck of converted cards). Win rates not measured yet. What the merge taught:
  - Built twice: gaining control for good (`Fx::TakeOver`), one more land drop (`MoreLands`), one mana of any colour (`AddAny`: for a single one `one_mana` tries which lets the hand cast most, for every deck), five cards mapped in two files,
    and two keywords on one bit (a doubled bit doesn't compile). When both sides add keywords, look at the bits first.
  - A field of `Rules` that a building block brings has to be named in `Card::merged` as well, or it is lost under a mutating creature. What a card gives to others (`lend`) goes with its hidden cards (`loans`), in the same order.
    An effect that looks for "itself" in a graveyard finds no merged permanent there: `each_of_pile` runs it for each card (persist, "return it"). A face that returns transformed takes only its own card along (712.14a).
    `Fx::Tithe` doesn't do that yet (it would ask once per card).
  - `aims_more` / `aims_unseen` / `aims_within` (src/ivy.rs): a converted spell whose effect on the first target has a second one ("it deals damage equal to its power to target creature") isn't "one target" for Ivy, Golems or Zada. What takes control
    until end of turn (`Borrow`) counts as a target that can't be told: not copied, though by the rules it would be. What harms or changes the shape of a creature goes through `hurts`, or a trial (`wants_echo`).
  - A base power and toughness for the turn: the later effect wins only if each of them clears or sets `Perm::sized`.
  - `tools/check_added.mjs` makes its own list with two missing cards out of data/lists/1-first-flight.txt; the lists offered on the page may change without it.
- Any deck, Ojer Axonil and the building blocks brought together. What the merge taught:
  - A merge of JSON by lines can leave a key twice (a card's facts in `oracle.json`) and the same card mapped in two decks' files (Agate Instigator): merge those files by key, and look for doubles.
  - `Any` flags that are worked out from the words of a rule (`Db::add`, `words.contains`) also find a field of the same name: "shield: true" of Shigeki's switched Alena's rules on for her pods. `added.rs` checks what the older decks switch on.
  - "Shares a creature type" must go by names (`kinds`), not by bits alone: a type that no filter of the loaded decks mentions has none (Celestial Reunion, kinship).
  - Tokens that a guest brings switch rules on for that guest's tables only. Life gained is one field for both (`gained`: how much life was lost is worked out from it). Lent convoke is no mana spent either (`convokes`).
  - A delayed trigger, a trigger that a card lends and an effect inside `Fx::Watch` can be answered by a Bend like any other; `Fx::TakeOver`, `Hold`, `Times` have targets that can't be told, so what has one of these beside another target isn't "one target".
  - 800 games in eight pods of older decks against the release before (Ojer Axonil): 797 the same, in the same time; in the other three Celestial Reunion and Sensation Gorger see a type (Druid, Shaman) that they didn't before.
- Converter, lessons of this round: `tools/forge_worth.py` derives `value` from what a permanent does (a deck by hand overrules it); a parameter of the script that nobody asks for must refuse the card (`StaticEffect$` was dropped silently), and so must
  one that is used twice (dice with a result). An Aura whose bonus is computed can be a bad one (`harm`). `named:` goes by the printed name, tokens too. `tribe_of` guesses the deck's tribe when a list doesn't say it.
  A `Condition$` belongs to its own part: where a later part is about the same target, it stands inside `aim` (Beastie Beatdown did nothing without delirium), while `Activation$` is asked once, as the ability is activated (`if` of the ability,
  which the pilot looks at before it pays). "Equip legendary creature" alone is `legend` + `nobles`: without a plain cost any other creature could be equipped for nothing. To find such things compare words of the text with the entry over the whole library, not only by reading a sample.
  Forge as a whole 16,865 of 34,491 cards (48.9%); 183 precons: median share 72.6%, 22 refused, commander ready in 62, with at most ten refusals in 15.
- Partial cards (`tools/forge_partial.py`, README "But for a line"): a card that is refused only for a line or two works without them. Only after every full conversion has refused, and after all other cards, so that `works.json` and the names of its tokens
  don't change; they stand in `parts.json` (entry field `missing`: the printed lines word for word; in the engine `Rules::missing`, only shown). Report them apart, never in one figure with the whole ones.
  - The rule: `harm` (prices, drawbacks, restrictions, also what is good for everybody), `main_line` (what it is played for), `tied` (what another line needs), `EXTRA` / `CASTS` (keywords that may go; a keyword in neither refuses). A keyword that is a price must not be in them: strive was, and Harness by Force took every
    creature for three mana. `lighter` takes one keyword out of a static ("gets +2/+2 and has protection from ..."). A printed line that stays needs a line of the script behind it.
  - `tools/partial.json`: verdicts by hand. The rules never overrule "no", and `tied` holds even for "yes". After a card has been read, put its name there; `library.py` stops when a name in it is no longer refused or partial. "lead": fine as a commander; all others count as commanders that don't work (`able`, `halved` in web/deck.js).
  - Checks: `tools/test_partial.py`; `--partial` at `forge_mutate.py`, `forge_text.py` and `forge_check/run.py` looks at these cards as if they had been printed without the line (`Half`: script, text, and in Forge's own folder a copy with the shorter script), so everything else has to be equal;
    `node tools/fuzz_library.mjs --partial`. When the converter learns the missing part the card moves to `works.json` by itself.
  - What the checks and an independent reader (60 cards, weighted by play: 4 wrong, one of them better than the card) found, mended at the cause: haunt took its trigger along unsaid, bestow left a free Equipment behind, strive, counters that nothing else brings, an Aura without its protection, a creature without power. No fault was left in 160 cards played against Forge.
  - Kozilek, Ulamog and Emrakul were partial for a day, without "its owner shuffles their graveyard into their library": the owner wanted the line, not a card that can be raised. Now `reshuffle_all` beside `reshuffle` (the card alone: Worldspine Wurm), both in `Game::reshuffle` (`no_rest` in tools/forge_lines.py):
    whatever way the card got into the graveyard, it is gone before anybody acts again. By the rules that is a trigger that can be answered; not here. Blightsteel Colossus, Vigor and Guile (by hand) say `reshuffle` as well: there is no second way.
  - `PART` in web/deck.js is what such a card counts of a missing one. Measured (`tools/partial_cost.py`, twelve cards a deck, paired, 95% by decks): without a line +0.5 +- 0.6 (28 decks) and +0.2 +- 1.3 points (16 others), stand-ins +3.8 +- 1.3 and +4.4 +- 1.7 (cards of no use to the deck are worse than cyclers); without a line a deck was 0.13 (-0.02 to 0.27) and
    0.05 (-0.29 to 0.28) times as far off, a single deck 1.6 against 5.0 points beyond noise. Hence 1/3, chosen on the first block. It says nothing about a card that the deck is built on. The second block was to have 28 decks, too, and was cut to the first 16 for time, before anybody had looked at it.
- Any deck (README "Any deck"). `tools/library.py` makes `data/library/` from a Forge checkout; never edit those files by hand. Run it again after a change of `tools/from_forge.py`, a new
  Forge, or new hand-made entries (`tools/test_library.py` fails if a hand-made card isn't marked as ours). It needs a built `podsim`: the engine reads every entry (`{"check"}` in `src/web.rs`), and
  what it can't read becomes a blank. So build first: with a `podsim` from before a merge `--diff` says that thousands of cards are lost. The checks need cards that don't work yet (Amonkhet Raceway, Thunderclap Wyvern, Tide Skimmer, Thelon of Havenwood): choose others once these do. `--names`, `--images`, `--combos` ask Scryfall and Commander Spellbook; the main run keeps what they wrote.
  - `web/deck.js` has no page in it: list -> names -> checks -> deck file, and `demands` = `rules` of `tools/brackets.py` (`tools/test_deck.mjs` compares them for every deck: change both).
    `web/added.js` is the form, the storage and the links. A deck's slug is a hash of its list, so a link means the same deck everywhere.
    "Ask for these cards" (`wish` in `web/deck.js`) is a link to a new GitHub issue with the names of the missing cards: never a name that we don't know (it may be anything), nothing else of the deck, no referrer; at most 6,000 characters, the rest is counted.
  - The browser's store is the truth about kept decks: `put` / `remove` change one deck in what is stored at that moment, never write the page's own list over it (another tab, a library that didn't
    load and an entry that can't be read would all lose decks). `storage` events bring the other tabs along; a deck deleted elsewhere stays as a guest. `call`: names instead of commanders where two decks share one.
  - No win rate when it would mislead: `misleads` in `web/deck.js` is the only place that decides it (a commander is a blank, or more cards are missing than `MOST` says: 15 with stand-ins, 10 as blanks; more was never measured) and gives the reason in words. Why: with their
    unknown cards as blanks decks fell from 24% to 6% on average and their order was lost. `mute(slug)` in `web/app.js` asks it and `bare` (what somebody wanted shown anyway, for this visit only); whatever shows
    a percentage of a deck or pays by it has to ask `mute` first and put `instead(slug)` in its place. `holes` adds what such a deck does to the numbers of the others. `listing` sorts results (muted decks last, by name). What the
    lobby and Odds say about it doesn't use the word blank ("don’t work here yet"): whoever comes by a link has never read what a blank is. `again` draws the last result once more.
  - `demands`: combos that the owner of a shown deck means (`intended`) count for the shown decks only (`kind`), for an added one they are a question.
  - What the converter gets wrong is mended there, not in `library.py` (two guards were in it once; `test_library.py` now looks for both kinds in the whole library: a target chosen in the place of the first, the mana
    of a basic land type that stands only in reminder text). `WHY` turns its refusals into a person's words: a new kind of refusal wants a line there.
    `PRICE`, `small_body`: a blank must never be better than the card. Who can be a commander agrees with Scryfall's `is:commander` (3,763 names, 27 of them not in Forge yet).
  - A deck file may bring its cards along: `"with": {oracle, tokens, cards}`, and `"identity"` for "any colour" mana. `Db::build` takes ours first; an entry it can't read is a blank with a note, never an
    error. Whatever an entry can name is asked for in `lacks` / `check_names` (other faces, `token_with`, `swaps`, what it `lend`s, every effect with effects inside): a new field or effect that names a token belongs there, or
    `db.index[..]` stops the engine. `src/tests/added.rs` plays the decks of `blocks.json`, Bloomburrow and Axonil with their cards brought along and as ours, and wants the same games.
  - Creature types have 128 bits for the decks that are loaded together (`sub_types`, printed by `check_site.mjs`), not for all cards that are mapped: our decks' cards, all tokens and the engine's own types come first
    (one too many is an error), then the brought cards one by one; one that asks for a type more than there are bits is a blank that says so (`try_subs`). All types have to be asked for before the first card is added.
    What isn't a creature type stands in `NO_CREATURES` (a changeling is no Saga).
  - "The chosen type" is one for a deck. `tribe` in `web/deck.js` guesses it as `tribe_of` in `tools/from_forge.py` does (`test_deck.mjs` compares them).
  - `init` can come again with other decks; the page starts new
    workers instead, because the old `Db` is leaked (`Engine.again`; two calls at once both answer when the last worker is ready).
  - Other decks at hand must not change a game: `src/tests/added.rs` and `test_deck.mjs` check it.
  - A game that traps in the browser is left out of the odds (`Engine.sim`), more than 40 are an error. `tools/fuzz_library.mjs` found none in 13,838 of the 14,019 converted cards that aren't lands (700 games).
  - Tried and dropped: `value` for converted cards from a regression on the hand-made values (1.1 off on average, the engine's default 1.45, but -0.7 +- 1.7 points on 1,800 paired games of six decks).
  - Tried and dropped: the average mulligan table of the five decks that have one for every deck without (+0.3 +- 1.8 points over eleven decks, 800 paired games each; Alexios -7). An added deck keeps by the plain land count.
  - Stand-ins (`fillers` in `web/deck.js`; README has the table): the third argument of `file`, or `fill` of the deck, says which; the file then has `fill` and `filled` (stand-in -> card). They have names of their own ("Cycler (for X)", "Forest (for X)"), so that another deck at
    the table can have the real X or a blank X. Names that nobody knows get cyclers too, up to 100 cards.
    `FILL` = `mix` is the default: `slug`, links (`f`: c or b) and the store name only another choice, so old links and kept decks have it. `build` sets `fill` back to it when nothing can be filled, and gives `lost`: the unknown names that are kept with
    the deck (`whole` = `cards` + `lost`). Of a deck of the page `cards` are the real cards, `deal` what the engine shuffles. `fillers` and `file` go by name, not by the order of the list: the same slug has to be the same game.
  - What missing cards mean for a number is said only by `misleads`, `margin`, `doubt` (under a number), `drift` and `remark` (sentences) in `web/deck.js`; `wide` in `web/app.js` puts the margin into every interval. `remark` names what the deck really has (`deal`): a mix without a missing land is cyclers only. `standsIn(name)` reads what a stand-in is for from its name.
    In the engine `Rules.filler`: worth `FILLER` in hand (discards, wheels), no reason to keep an opening hand, never cast, not even free; cycling is worth the same whatever a trial would draw (`trade_filler`): after better plays, before them when a land is
    missing (`in_time`), else at the end step before its own turn (`own_turn_next`), and not from the last 8 cards.
  - Measured (24 decks, 4 draws each of 3, 5, 8 and 15 hidden cards, 20 games a draw and way; then 4 fresh draws of 5, 8 and 15, 12 games each; README has both together): cyclers against blanks -0.2 +- 1.5, +1.3 +- 1.5, +2.2 +- 1.6, +2.6 +- 1.6 points;
    mix against cyclers +0.1 +- 0.8, 0.0 +- 0.8, +0.4 +- 0.8, +1.1 +- 1.1. (Intervals: the wider of draws taken one by one and grouped by deck.)
    How far a single draw is off beyond noise and bias: nothing to be seen for any of them; with 8 cards more than about 3 points for blanks and cyclers and 5 for the mix would have shown. The first draws alone had 4.6 for the mix (1.2 to 6.7), the fresh ones nothing:
    chance. A mean absolute error from these games is no better than that: where the variance comes out below the noise only the bias is left of it.
    The order of the decks suffers from none of them (first draws: rank correlation with the full decks on other seeds 0.80 to 0.92, the full decks themselves 0.82). A key card among the hidden (the five with most synergy partners, `seek`): no clear difference (8 cards, blanks
    -3.1 +- 1.7 with, -2.1 +- 2.5 without; cyclers -1.8 +- 2.6, -1.4 +- 3.0). By deck mostly noise: Brago and Shigeki lose most with every kind of stand-in.
  - Watched (56 games, 8 or 15 cyclers): never cast, no hand kept for them, cycled in its own turn with mana that nothing else needs; two Islands stay up for a Counterspell in hand. The end step before its own turn comes up only when mana was held back: not once in 48 games.
  - So: the mix as the default (best or as good everywhere), a win rate up to 15 missing cards (more wasn't measured; none with a blank commander), a margin of about 1.5 times the root of their number on top of the noise of the games
    (3: 3, 8: 4, 15: 6 points; careful, a judgement). With blanks the win rate is some 0.3 points a card too low.
  - Not repaired: one game with 15 blanks in Light-Paws (eleven of them Auras) ran for more than six minutes of CPU time. Of the games with other stand-ins none took so long. The time goes into combat tricks on a crowded board (`all_tricks`, `extra_gain`, each with a whole `choose_attacks`), not into the blanks: any deck could meet it.
- Faults found by comparing Alexios, Giada and Kastral with Forge (`src/tests/gaps.rs`; most of the gap there is Forge's opponents, not our pilot). Paired games, 95%:
  - What an effect gives for a sacrifice: `sacrificed(i)` says whether the permanent really went; lists to choose from go through `sacrificable` / `victims` / `givable`. Exploit offered Alexios and paid out for him
    (Alexios +4.7 +- 1.7 in pods with Sidisi); Plumb the Forbidden, Consumed by Greed, Living Lore, `SacSelfThen` and mana from a creature that can't be sacrificed had the same fault.
    `fodder` is for sacrifices, `fodder_of` for the cost of an ability, which may exile or return them instead: that can happen to Alexios, too (Altar of Bhaal, Meloku). Converted cards say "if you do" with `Fx::Watch`
    (it counts what moved: nothing, if the sacrifice didn't happen) or `SacSelfThen`; effects that ask for a sacrifice instead of damage (`Fx::Bane`) go through `sacrificed` as well.
  - `walker_more`: a planeswalker cast before combat gets what its best ability adds to the attack that follows. With seven copies in the deck, all of these repairs together: Alexios +6.9 +- 1.6 (1,600) and +4.1 +- 1.4 on fresh
    seeds (2,000), Magar +2.3 +- 1.5 and +0.5 +- 1.2 on fresh seeds (1,200 each), Zaffai -0.2 +- 0.6 (2,400). Tried instead: the whole gain of ability and attack for the play's own value (Alexios +4.6 +- 1.5, but Zaffai -0.6 +- 0.5: any small difference counted as much as a
    large one), the same for abilities that do nothing for the attack too (Vren -1.0 +- 1.5).
  - `growth_stopped`: removal also counts what the creature's own triggers would add within a round (`growth`; `AURAS` for one that finds an Aura for each cast). In pods with Light-Paws: Giada +1.6 +- 1.4 (2,400), +1.8 +- 1.2 on fresh
    seeds (3,000); Vren +2.4 +- 2.3 and +2.8 +- 2.5, Ghalta +3.6 +- 2.0, Loki +1.4 +- 1.5. Only for spells of three mana or less: about half to three quarters of that.
  - `free_dig`: Frantic Search first of all while lands alone pay for it (`first_to_pay`: a spell that untaps lands is paid with lands, a rock's mana would be lost); before it only what makes something of its cast, if there is mana
    for both (`before_dig`: Hermes makes a Bird).
  - `narrow_pays`: mana for some spells only (Giada's: `Game.lean`) pays for an Angel only for what the other mana then buys. Both orders are played out, attack and later plays included, so an Angel that makes the attackers bigger
    comes first. No difference in wins (Giada 0.0 +- 1.6 on 1,400).
  - A deck's own use of `walker_more`, `growth_stopped`, `free_dig` and `narrow_pays`, everybody else without them: Hermes -0.1 +- 0.8, Kastral 0.0 +- 0.7 (2,600 each).
  - All of it against the engine before, 5,000 games in 250 random pods: another winner in 350, Alexios +2.4 +- 1.7. Alena (-1.1 +- 0.9 there) and Kastral (-1.2 +- 1.8) on fresh seeds: -0.3 +- 0.6 (2,000) and +1.1 +- 0.8 (3,000).
  - The final version, 3,400 games in 170 random pods, no crash and none endless: another winner in 327. Light-Paws -5.1 +- 2.4 (removal finds her sooner), Alexios +2.6 +- 2.6, Lathliss +2.1 +- 2.1, Giada +1.0 +- 2.6. Sephiroth
    (-2.4 +- 1.8 there) and Irenicus (-1.6 +- 1.4) on fresh seeds: 0.0 +- 0.8 (1,600) and +0.4 +- 0.8 (1,200); Hermes -1.2 +- 1.4 (1,400), Kastral -1.1 +- 1.3 (1,000), not by their own play (above).
  - Goaded, a creature goes for another player than who goaded it; if there is none whom it can attack without paying (Alexios can't attack his owner), for whom or whichever planeswalker it likes (`attack_targets`, `settled`;
    gornog, seed 1008 of `many_seats`, stopped the game there).
  - Open, and older than these changes: alena,shigeki,irenicus,sai, seed 93006080, is not over after minutes.
- Covering more cards. The plan has eight steps: 1 checks and empty places (done), 2 named sets, numbers and conditions (`src/sets.rs`, `tools/forge_sets.py`; done), 3 targets, moves and choices (`src/moves.rs`, `tools/forge_moves.py`; done), 4 counters, costs and mana
  (`src/tally.rs`, `tools/forge_costs.py`; done), 5 triggers, attack and block rules, replacements (`src/events.rs`, `tools/forge_events.py`; done, with the parts of 6, 7 and 8 that were cheap: `src/lasting.rs`, `tools/forge_lasting.py`, `tools/forge_words.py`), 6 rules with a duration, layers, shapes (`lasting`), 7 permission to cast and keywords,
  8 worth, faces, cards by name, the library again. Each step writes into its own engine file, converter file and `src/tests/<name>.rs`, and in db.rs and game.rs (and spells.rs, respond.rs, pilot.rs) at the lines marked `// --- <name>`, behind `Any::<name>`: effects, numbers, conditions, events, also the memory in `Ctx`, filters (`F`, `parse_f`, `matches_one`),
  selectors (`Sel`), costs (`Cost`, `Act`, `act_cost`, `pay_extra`, `can_pay`), triggers and statics, and where damage, draws, life and entering happen. Two steps that need the same place have a line each.
  - The order of the parts goes by how much their cards are played, not by how many there are: each card counts as many decks as play it (from its EDHREC rank). After step 2 the library works for 70.6% of all cards in decks (basic lands left out; an estimate from EDHREC ranks; 68.8% before),
    53.3% of all printed cards, 75.0% of the median precon, the commanders of 67 of 183 precons and 39 of the 100 most popular commanders. "Works" says nothing about how well the pilot uses it. The 197 missing ones of the 1,000 most played cards are mapped by hand (src/staples.rs); with them it is 78.3% ("Brought together with the most played cards" at the end).
    After step 3: 73.1% of the cards in decks, 56.7% of all printed ones, 77.9% of the median precon, the commanders of 74 precons and 42 of the 100 most popular (with the hand-made ones 79.9%, 57.5%, 79.7%, 93 and 100).
    After step 4 (915 more cards): 74.9%, 59.5%, 79.3%, 81 and 46 (with the hand-made ones 81.4%, 60.2%, 81.0%, 99 and 100); 24 precons have a working commander and at most ten cards left (31 with the hand-made ones).
    After step 5 (some 890 more cards): 84.0% of the cards in decks (81.9 before, both with the hand-made ones), 63.5% of all printed ones (60.8), 82.9% of the median precon (81.4), the commanders of 104 precons (101) and 99 of the 100 most popular; 39 precons with a working commander and at most ten
    cards left (34). Cards that work but for a line, apart from these: 1.05% by play (1.20 before; those that became whole left it). This was the last general step: no part that is left brings more than 0.09 points by play for a card's worth of work each (delayed triggers, 63 different ones), the next ones 0.03 to 0.07;
    a card mapped by name brings 0.01 to 0.02. From here on by name, in the order of play.
    After the first round by name (93 cards by hand, 14 more by what the converter learned): 85.3% of the cards in decks, 63.8% of all printed ones, 83.7% of the median precon, the commanders of 105 precons, 44 precons with a working commander and at most ten cards left ("Cards by name" at the end).
    After its second half (64 more of the first 160 by hand, 55 by what the converter learned): 86.1%, 64.2%, 84.0%, 105 and 47.
    After the first half of round 2 (100 of the next 185 by hand, 50 cards by the converter): 87.2%, 64.6%, 84.1%, 109 and 50.
  - `General` in `tools/from_forge.py` holds the six new converter classes and is asked only after `Converter` has refused: what converts today keeps its entry. Tokens keep the names that the library has for them
    (`Forge.named`), whatever is converted first. While all six are empty (`General.teaches`) nothing is tried twice.
  - How a new part is checked. After each block (a converter method with its engine part), before the commit, with `F="--forge DIR"`; `--new` means: cards that convert now and didn't in the library of HEAD, or have
    another entry there (`tools/forge_cards.py`; `--new COMMIT` for another starting point). The list comes from the converter, not from data/library, so `library.py` needn't have run.
    1. `tools/forge_mutate.py $F --new`, and without `--new` once at the end of a step (a minute): takes out every parameter, field and line of a script, and inside the values every word ("+Other", one of several
       kinds, "/Twice"), makes every number one greater, swaps words (yours - an opponent's, GE - GT, exile - hand, half up - down, +1/+1 - -1/-1). An entry that stays the same means a default or something dropped
       in silence. What was read and is harmless stands in `tools/forge_allowed.json`, "you may" and most changes of words only for the cards that were looked at: a new card is asked about again. `--accept KIND --why`.
    2. `tools/forge_text.py $F --new`, and without `--new` at the end (a minute): the card's text against the entry. The rules in the file itself ask for words; those in `tools/forge_exact.py` compare exactly: mana costs
       with their colours, mana made, prices, verbs (destroy, exile, sacrifice), amounts, +N/+N, sign of counters, rounding, tapped, whose turn, timing, whom, whose graveyard, triggers, targets that have to be there.
       It alone finds mistakes in Forge's scripts. READ each question against the card; `--accept` (with `--new`: for those only) settles it for this entry: `tools/forge_text_known.json` holds a fingerprint, so a later
       change of the entry asks again. A new `do`, `on` or key usually wants a line in a rule: teach the rule what the words are, don't accept fifty cards.
    3. `tools/forge_check/run.py $F --work DIR --new --each 10 --sample 40 --deep`: up to ten cards for every effect, event, key and word that no entry had before (the most played first), and 40 of the others, played
       here (`podsim trial`, src/trial.rs) and in Forge (Check.java), every choice at random; the sets of results have to be the same. About two scenes a second in Forge, kept in DIR and resumable; podsim's side
       takes seconds (`--only podsim` after a change here). A card gets others of the kind it asks for (`fitted`), and scenes by its script (`scenes`): add one there if a new part needs a situation that none has.
       - "differs": the card's text decides. What is Forge's fault, a free choice or a limit of the engine: `--accept "limit: ..."` with the card's name and `--scene` (`known.json`, by fingerprint too).
       - "forced": you can't say no here, or take less, where Forge can. - "unseen": this trigger, ability or effect could be taken out and nothing changed: the comparison says NOTHING about it. Read those cards,
         or give them a scene; "the same" counts only for what isn't listed.
    4. `tools/refuse.json`: cards that `tools/library.py` leaves out although they convert, with the reason: mistakes in Forge's scripts, mostly.
       `run.py $F --work DIR --cover 1 --fast` (about 1,000 cards, half an hour): one card for every effect, selector, number in a filter, event, key and word of the WHOLE library. After a change of the engine's shared code.
    5. A played test in src/tests/<name>.rs for each new engine part, with nothing, one and several things to aim at; `--csv` on the same seeds identical for today's decks; `FORGE=DIR tools/test_library.py`.
    How much gets through (measured by planting faults): of 39 faults in the converter each gives alarms from 1 or 2, most of them on nearly every card they touch; of 7,068 entries of sample cards that were changed by machine 1,316 slip (19%;
    before these rules 2,879), many of them because the change means nothing in the game. What nothing sees: the order of two effects, "another" and
    whose it is where the text says it twice, a condition that the position fulfils anyway, a filter word that another alternative still has, rules between several converted cards, and whether the pilot plays the card well. So still read ten new entries of
    each block with their text.
  - K: fields that nobody reads refuse the card (`Fields.done`), as parameters do.
  - Found by them and mended: "each of up to N target creatures" could aim at one creature twice (`may` hands `used` on), a multikicker's colours weren't paid (`spell_cost`), spells and abilities could be used without a target
    (`wants` in forge_lines.py asks for one with `needs` / `if`), a card that can be its own sacrifice, "you may return a land", X that the card itself gives (refused), affinity that counted opponents' permanents.
    Found by the second round, which asked the same of modes, clones, selectors and the words inside values: about 150 spells and abilities could be used with nothing to aim at (modes: `wants_modes`, `dead_modes` for a person;
    later targets: `wants_more`; X), miracles had their price at any time, "a copy of any creature" copied only your own, damage to "it" / "self" / "bearer" did nothing (21 cards), "to": "you" is the player and never
    "a permanent you control", `its_owner` was nobody once the thing had gone, numbers in filters asked a card in a graveyard for its power (`asker`), a multikicker of colours only was never paid, "noncombat" damage
    triggered in combat, `ticks` never ticked in abilities, spells with ascend gave no blessing, statics about modified creatures saw none, `mana_spent` was 0 as something enters.
    "this creature fights" was done by what had entered or died (`fight_it` with `self`), "up to one target" without a target ended the whole ability, "for each other" counted for the lord and not for each creature.
    The lesson: an effect, selector, event or number that exists can still do nothing in the one place where a card uses it, in silence. `run.py --cover 1` plays one card at least for each that there is.
  - Limits that stay (`known.json` has those of the sample): the target is chosen when the effect happens, not when it is announced; what triggers on a cost resolves after the ability; "tap or untap", "gain control" and fights offer
    a person fewer silly targets than the rules do; "creature or planeswalker" is never aimed at a planeswalker; proliferate and myriad ask nobody; a search always finds; which creature is tapped for a price is the
    engine's choice; mana left over in an upkeep lasts until the main phase; "you both own and control" looks at control only; overload and X take what the rules forbid or the other way round when there is no target; the mana of the test position has no colours that converge counts.
    Of 519 cards played most (seed 7) 7 do nothing in any scene, of 47 nothing but the card itself is seen and of 42 one part isn't: 18% that the comparison doesn't vouch for.
    Two fresh draws of 160 after the repairs: one wrong (`raise_tapped` left lands untapped, 7 cards in the library), then none. Another draw (`--sample 160 --seed N --deep`, 15 minutes) is the honest measure after each step.
  - Merged with Xyris, Ivy, the repairs and the stand-ins. What that taught:
    - The library of a merge starts from the one of the branch whose converter is newer (put its files back, then run `tools/library.py`): tokens are found again by what they do, so from the other one
      seven of them came out under new names ("Map colorless").
    - Who counts targets has to know new fields: a mode of `aim_trick` with `may` (Scale the Heights) isn't dead without one (`dead_modes`). A merged permanent's mana value is the one of its `card`, not of `real()`.
    - The two fight repairs were the same one: without a second target it pumps only where the card says "up to one".
  - Fresh draws after the merge (two of 520 cards, two with one card for each word of the whole library, about 1,000 each) found what the first ones hadn't, all older than the merge, mended at the cause and looked for in the whole library:
    Auras that are sacrificed for something about "enchanted creature" did nothing (8 cards: `bearer_of` remembers what the last one that left was on); "exile another card from your graveyard", used from the graveyard, could never be paid
    (3: `burns_for`); X and "it" were forgotten in `as` and in what follows `may_pitch` (Mind Shatter discarded nothing, Olivia put her counter on herself; 6); a number about "it" after a removal without a target was the source's own
    (Niambi gained 2 life); what returns "tapped and attacking" didn't attack (Alesha, Yore-Tiller Nephilim); an Aura for artifacts or any permanent only stayed on creatures (5: `equip.any`). Refused now: a number about the spell or the exiled card
    that was counted of the creature aimed at (3: `about_target`), storm on a permanent (3), X together with a sacrifice to choose (3: the engine has one number for both, and paid the permanent's id as mana).
    So about one card in two hundred was wrong in these draws; each new draw still finds a kind. After a finding ask the library for the same pattern: most came in groups.
  - Step 2, what a reader of 60 of its 823 cards still found (three wrong), and the same causes elsewhere:
    - "Only once each turn" belongs to the ability: where the engine needs two triggers or two abilities for it ("this or another", "enters and whenever", "sacrifice a creature": itself) the later one says `same` and shares the bit
      (`sets::ability`). `forge_exact.py` now counts both ways.
    - What effects moved (`moved`, `done`, `excess`) belongs to what resolves. Whatever resolves in between leaves it as it was: `Game::kept` / `keep_on` around triggers (`settle`), `act`, `cast_free` and `copy_spell`. A new way to resolve something needs them too.
    - An effect with a target that finds none sets `no_target`, or the converter asks for one (`if`, in `trigger` of forge_lines.py: also under "you may" and for "defending player controls", as `that{..}`; `theirs` doesn't work in a trigger's condition).
    - {X} that nobody chooses is 0: counterspells (`dear_enough`, `counter_xs`) and adventures (`cast_half`). So look where a new place casts something with X = 0.
    - (`combat` abilities that give evasion were used after blocks only, when it is too late. Now `Act::before`: weighed with the attack in the own main phase (`opens_way`, `pays_in_combat`) and once more before blocks (`tricks`); 111 entries.)
  - Step 3, targets, moves and choices (`src/moves.rs`, described at the effects in db.rs). One effect moves cards between all zones: `Fx::Move {from, to, f, n, whose, by, ...}`; around it `elect` (each player chooses permanents, then the
    chosen or the others: `picked`, `unpicked`), `control` (for a turn, or as long as the source is there), `fix` (attach), `until` (reveal until one fits), `portion` (counters divided), `parcel` (Gifts Ungiven), `goads`, `dress` (Role tokens), `modes` (any number, or none twice), and `or_modes`
    for a counterspell among modes. `General` tries the older classes first (`older` in forge_moves.py: on a refusal everything is as it was), so an entry says `raise`, `revive`, `flicker`, `tutor` where those can.
    - A target is chosen before the price is paid, the engine chooses when the effect happens: `old` leaves out what wasn't in the graveyard before (`Game::before`, kept only when some card asks: `Any::moves`). The converter sets it when a price or an earlier part could supply the target.
    - "It" after a move is the card where it is now, or nothing (`nothing()`), if none was moved. What follows about "it" has to stand inside a `may` or `target_player` that moves it (`gather`); back from the graveyard the source is another object, so "self" becomes "it" (`back`).
    - `kept`: exiled with this permanent (`Perm::kept`); for a hand or a library also `move ... to kept`. Two ways to exile with it: refused.
    - "you" as what is given away means "permanent you": in `to`, "you" is the player. An `aim` that steals or goads mustn't have `own`.
    - `Dig` without a LibraryPosition puts the card on the bottom, not on top (Jace, the Mind Sculptor).
    - `track` clears what was moved before only when it is done: its own effects may ask for it ("put a land card from among them into your hand. If you don't, ...").
    - An upper limit that is divided ("distribute four counters among any number") may be none at all, but not some of them; only "up to that many" may leave counters over (`some`).
  - Step 4, counters, costs and mana (`src/tally.rs`, `tools/forge_costs.py`, described at the fields in db.rs).
    - Counters: +1/+1 and -1/-1 are `Perm::counters`, stun, shield, finality, age and lore have their fields, `Perm::charge` is the one kind that the card itself speaks of (`Card::kind`, from its text; loyalty too), and `Perm::marks` lists
      all others. Who counts, removes or moves "counters" asks `kinds_on` / `laden`, never `charge` alone (`trial.rs` too: it showed none of the others at first). `put`, `uncount`, `carry` (from one or from each), `heir` (modular: what it had as it left), numbers
      `src.mark:k`, `it.mark:k`, `marks#f`, `plus#f`, filter words `mark:slime`, `mark:oil>=4`. HONE and MANABOND mean something of their own (Dwalin, Wrath of Sod: the creatures become lands): refused. Look at the reminder text of a new kind.
    - A stunned permanent loses a counter when any effect untaps it, not only in the untap step: `Perm::wake()` instead of `tapped = false`.
    - An `Act` is the one list of what a price can be: for abilities, `Rules::price` (additional cost of a spell; `or_kick`: or mana), `pays` ("you may ... if you do"), `unless` (asked in turn; one who pays is enough). `can_meet`, `meet`, `price_words`.
      A price with a new part needs all three, and `keep` where "it" is what was chosen before and not what is sacrificed (Vengeful Villagers put its counter on the creature it had just sacrificed).
    - "It" changes under the hands of a chain: a token with `mark` is "it" from then on, so "incubate X, where X is that spell's mana value" made 0 counters. `incubate` counts first; `life_by` keeps the number as "amount".
    - Mana: `toll` (a gate with generic mana), `gain`, `gift`, `mill` on a mana ability, `any_abil` (artifacts or any ability), `lend_mana` (abilities that others get), `pool_keeps` (stays while the turn lasts), `add_of`. Up to four gates are tried in every combination.
    - Also `earthbend`, `incubate`, `monstrous`, `bolster`, embalm and eternalize (`mummy`), devour, `ever` (exhaust, power-up), `newly` (cheaper in the turn it came: hybrid symbols take off the same ones), `thrift` (abilities cost less).
    - Older mistakes that this brought to light: `unless_pays` around an effect with a target asked who would pay before there was one (Erratic Portal, Excise, Rhystic Deluge), "activate only as a sorcery" was read out of a quoted ability (Junktown),
      `fetch` ignored "mana value X or less", `unless_pays` with {X} asked for nothing, creatures that got shield counters had no shield.
    - Devour: the pilot gives only what is worth almost nothing (0.4 for each counter; 1 if the card counts its counters, as Mycoloth does); with 1.2 it fed its Thopters to Thunder-Thrash Elder and lost 4 points by it. Random pods of the new cards alone found what no comparison had: `mana_available` was negative with Celestial Prism, a panic.
    - What a reader of 60 more found (five wrong) and what had the same causes, mended at the cause, with a played test each at the end of src/tests/tally.rs:
      - A price is one thing: its mana, what is sacrificed, what is tapped. Each was checked for itself, so one Treasure was the {B} and the sacrifice of Annihilating Glare, and X of Grim Hireling counted the Treasure that paid. `set_apart` says which
        permanents the other parts need (two parts, two permanents: Jarad's Swamp and Forest), `saving_for` / `Game::apart` keep them out of `sources` while the mana is planned and paid. A new part of a price goes there, too.
      - A spell can't be the card that is discarded for it (`hand_meets`: Lightning Axe alone in hand), and an additional cost (`Rules::price`) is paid for a free spell, or it isn't cast (`ways_to_pay`, `pay_way`).
      - What using a permanent for mana costs belongs to the ability that is used, not to the card: `Source::due` (`Due`: sacrifice, counters, life gained, cards milled, a creature tapped), `Source::alt` for a second way at another price (energy, a counter, a sacrifice: Crystal Vein
        makes {C} and stays; before, one use was the end of it). An ability from elsewhere (`lend_mana`), convoke and improvise cost nothing of that.
      - Life for mana is asked for where no other ability makes that mana (`Source::soft`): Ancient Tomb, Boseiju and Hall of the Bandit Lord were free. It is paid once for each land and has to be there (`outlives`).
      - Mana for some things only that is left over is `Player::tied` until the phase ends and pays for the same things only. The pilot counts it for nothing.
      - One mana of each colour stays that when the land has another ability (`Gate::each`, Crystal Quarry). Sources that mill share one library.
      - A permanent that is sacrificed for its mana goes the way of all others (`go_together` in `pay`): it had vanished, and never lay in a graveyard (Lotus Petal, Gemstone Mine).
      - Proliferate looks at all kinds (`proliferate_marks`). A kind that means nothing in the rules is good or bad by whose cards speak of it: Toxrill's slime on an opponent's creature grows.
      - `rooted` says who earthbent the land: it comes back to that player, at once also from "exile until", and untapped with a flicker (`flicked`).
      - "For each counter on it" is `src.marks`, never `src.charge`. "You may ... If you do, ..." is one `may`, or the pilot sees only what it loses (Primal Amulet never turned over). What gives lands a mana ability is mana for the pilot (`lent_mana`), abilities that cost less are worth something for each permanent that has one (`thrift_value`): Training Grounds and Weirding Wood were never cast before.
      - In today's decks 9 of 660 games are different, each looked at: no life for {G} with Yavimaya, Cradle of Growth; a painland at 1 life makes {C} only; a Spawn that convokes stays; mana of Tablet of Discovery and The Mightstone and Weakstone that is left over no longer pays for anything.
      - Checked: 1,400 games of random decks (28 decks, 14 pods) of step 4's cards, played twice, without a crash; 3,669 scenes of 1,267 cards have the same results before and after (they are played with mana that floats, so none of this could be seen there: what a price takes needs a position of its own). One of these games takes 200 s (53 turns), before and after.
      - Limits: damage from a land counts as life that is paid, so nobody may die of Ancient Tomb by his own will; a person doesn't choose which Treasure pays; proliferate still picks the kinds one by one where the rules add one of each; the pilot values a +1/+1 counter above a card (Ingenious Prodigy seldom draws)
        and gives Twitching Doll up only for many counters.
    - Limits: the counter "of any kind" that is removed is the engine's choice; "any number" of counters moves all; no permanent pays with itself for its own ability (Arcbound Ravager's last meal); sunburst is paid without an eye for colours; a blight goes on the creature that loses least.
      The pilot spends a 3-mana ramp enchantment or a plain fat creature no better than before: in Sai's deck Colossal Dreadmaw is 4 points worse than a blank, and so are Mycoloth, Treasonous Ogre and Maester Seymour. Titan of Industry, Solitude and Summon: Shiva are 2 to 3 better, Toxrill and Sunfall 9.
    - Read against their text: about 460 of the 915, by hand; the last 230 had one mistake (incubate, two cards). Compared with Forge: 550 cards, four more mistakes (Wrath of Sod, Power Depot, Vengeful Villagers, power-up with hybrid mana), all mended with their kind; then a fresh draw of 160 from the whole library: none wrong. In 41 of the 550 nothing but the card itself is seen; those were read.
    - A number about the source's charge counters after it has gone is what it had (`Num::Charge`), "it is ..." is false for nothing (`Cond::ItIs`), `regrow_self` hands on the new object (Sword of the Meek was never attached).
    - How it was checked: about 500 of the 1,145 new entries read; the last three random sets (62, 70, 60) had one wrong (`Dig` above, 3 cards). In Forge 678 cards (every new word ten times, and 160 of the others): the first round
      found some 15 causes, all mended at the root; the last draw of 160 over the whole library (seed 303) none, and today's decks play the same 660 games. The pilot: 25 new cards watched and played against a blank, and those are cast and used. That speaks of these 25 only:
      in a reader's 168 games of random decks 85 of the 1,076 new nonland cards that turned up in at least three were never cast (some rightly so, or for want of coloured mana). Mind Funeral is one: cards out of an opponent's library are worth nothing to the pilot.
    - What a reader of 60 more found (none wrong by itself, but in company of clones, tokens, shroud and a second card of the kind), mended at the cause, with a played test each (src/tests/moves.rs):
      - `View::real` is the card itself, for whoever looks for it in a zone: of a clone not what it copies (`View::card`), of a token or a token copy `NO_CARD`, of a merged permanent all of it (`parts`). A clone that was exiled to return was lost for good, a token fetched the real
        card of its name, even out of a library. The older effects had the same fault and use it too (`regrow_self`, `return_dead`, `tithe`, Shuffle, Encore and the like; Banishing Light on a token copy gave back a real card). A new effect that finds "it" or itself in a zone: `real`, never `card`.
      - "Another card": the source's own (`lies_alone`), not every card of its name.
      - `was_kept` and `was_on` are lists: several permanents leave together, and their triggers ask later. One slot for "the last one" is a fault waiting for a Wrath.
      - In a trial nobody knows other hands: `unseen_moves` around `Fx::Move` from them, `pick_worth` for what the best fitting card of a hand of that size is worth, by the deck; whether there is one is unknown too. (Duress found the one opponent who had a card to take, each time.)
      - A spell that takes one card from another hand is worth little in one's own (`Card::nags`), so it is cast: Duress in 26 of 30 turns that began with it in hand (0 of 81 before), Thoughtseize 15 of 36, Coercion 7 of 63. In wins no difference to be seen (600 paired games each, ten copies: +0.8, -0.3, +2.0, each +- 4).
      - Counters that are put on together come in one `counters` (Scavenged Brawler was four of them) and, divided by a person, after the last choice: Hardened Scales adds one for each creature.
      - `free` at `aim`, `fix`, `portion`: the card says "choose", not "target" (shroud and ward don't matter: `Game::no_aim`). The converter sets it for Forge's `Choices` without `ValidTgts`.
      - "One or more creatures deal combat damage to one of your opponents" with creatures of anybody: `not that_is_you` (Puppet Master).
      - A deck whose file names no creature type gets the one that most of its creatures have, as soon as a card asks for it (`most_common_type`, as `tribe_of`). It stays one for the deck: "choose a creature type" is never asked.
      - A mode for a card in the graveyard needs one there (`nothing_lies`: Obscura Charm, Soul Manipulation).
      - Checked: today's decks the same 660 games; 2,120 games of random converted decks (1,400 of them with only new cards and a dozen clones and copies each) without a crash or an endless one; a fresh draw of 160 (seed 404) with no wrong card; `--cover 1` over the whole library (1,261 cards):
        the engine before and after differ from Forge in the same 72 cards (`--fast` plays few scenes: most are one result of a dozen that Forge didn't happen to reach; the rest that were looked at are known limits: which creatures are tapped for a price, snow mana, colours paid).
      - Not mended: "commanders you own" looks at control only; what is only looked at (Mishra's Bauble) is shown to nobody; which cards are left in an opponent's library is known to who searches it (Bribery).
    - Limits: `or_modes` has the engine's X for the mode, so another mode with X is refused; who chooses two modes isn't told that fewer than two have a target; what enters attacking attacks the player its source attacks; abilities are never countered (Sublime Epiphany); triggers that ask for targets by different players are refused.
  - Step 5, triggers, attack and block rules, replacements (`src/events.rs`, `tools/forge_events.py`), and what was cheap of the rest (`src/lasting.rs`, `tools/forge_lasting.py`, `tools/forge_words.py`). Described at the fields in db.rs; `Any::events` (tables, statics, new events), `Any::blows` (damage counted
    by whom and at once), `Any::states`, `Any::lasting`.
    - Replacements: `arrivals` (enters tapped), `falls` (dies: exiled instead, and then), `shuns` (never in a graveyard), `instead` (a draw), `damage` with `do`, `half`, `more`; `growth` (counters) with `by`, `half`, `who`, `wide`; `mints` with `all`, `swap`; `twice` (a trigger once more). What replaces an event and does
      something runs after the event (`meanwhile_now`), all of one moment together (what is averted in one combat counts together).
    - A condition is asked as it triggers AND as it resolves; what is only true at that moment (first attack, a number of spells cast so far) is `then{...}` (`Cond::AsItWas`). `first_attack` is Scourge of the Throne's own and asks for the player with most life as well: not for others (Godo). Sieges: `modes: 2`, `x <= 1` is the first one.
    - `lasting`: a rule or a trigger for a turn is an entry of its own of type Emblem ("Rule of CARD", "Gift of CARD", "Emblem of CARD"), laid out by `rule` (`Player::rules`), `grant` (`Perm::given`; `ever` stays) or `emblem`. Entries about "it" of the spell that made them (`IsRemembered`) are refused.
    - `copy_as`: token copies that are something besides (`Game::garb`). `prepare` / `cast_copy`: prepared creatures, an ability that costs what the spell costs. `buyback` is a kicker. `tap_all` gives mana to whoever taps. `dues`: spells that cost more. `flash_one`, `flash_all`: flashback for a turn. `creature_if`: gods.
    - A spell that deals damage is an instant or a sorcery: Forge's `Spell` in a filter is dropped everywhere else ("any card"), so six cards took a creature's damage for a spell's (Flame Channeler, Rem Karolus). `Converter.__init__` turns it into the two types.
    - What triggers on a loyalty or other ability resolves before it (`activated` in `act_now`, then `settle`): Ajani Unrelenting's Cadet has the haste.
    - Checked: 906 cards new or changed; read in full about 430; machine changes and the text rules without an open question; in Forge some 730 cards: wrong and mended at the cause were seven kinds: the first attack, earthbend's counters (the land was no creature yet), the legend rule with tokens that don't count
      (Cadric), loyalty triggers, an Aura that takes the damage was never cast on one's own creature, a hybrid warp cost was free, spells as a source of damage. Then two fresh draws of 160: one wrong (a creature as a price beside buyback; refused), then none. What stands in `known.json` with "limit" are the harness's or the engine's: a Siege is seen in its first mode, no second main phase.
      1,400 games of random decks of the new cards twice: the first round had a panic (a mono-coloured deck, somebody else's spell, mana for creatures only: `plan_rest` tries once more without an order), the second none. Today's 31 decks play the same 715 games, for 0.8% more instructions a game.
    - The pilot: 24 new cards in ten copies against a blank, 120 to 400 games each: none far off (+7.5 to -9.2, +- 9), 22 of them watched and all cast (Past in Flames only in a deck of spells); Underrealm Lich with ten copies empties the library (-9.2 +- 7.3). Protection from a colour is used in fights only (`play` says so), a second Gods Willing on the same creature, too.
    - Limits: only untapped creatures of a defending player are aimed at; with fewer than 15 cards left it is asked whether a spell is copied where it must be; any mana pays for {S}; X may be more than there are targets.
    - What a reader of 150 more found (1 of the 60 that were drawn wrong by itself, 3 more beside another card), mended at the cause, each with a played test at the end of src/tests/events.rs and lasting.rs:
      - "That much damage" is what was dealt: `hit_player` / `hit_perm` return it, after `harmed`, `times`, `opp_times` and the rest (`dealt_with`). The combat triggers had worked it out for themselves, without `Rules::damage` (Gisela, Fiery Emancipation), and "excess" without any of them. Never work it out
        again: ask what was dealt. Where nothing was dealt nothing triggers; a player who is out after the first strike isn't hit again (Xyris drew 27 for it).
      - A `batch` trigger that waits already takes the rest of its kind before its condition and `once` are asked again: "for the first time each turn" is over with the second card (Rielle drew 1 for any number).
      - "Under its owner's control" of a card that returns itself: `theirs` in `move ... self` where the text says so (Undying Malice and seven more, Tenacious Dead, Perigee Beckoner), and `regrow_self` looks in its owner's graveyard (persist: a stolen Kitchen Finks never came back).
      - What the next token looks like is one thing, `events::Look` (copy, size, `Garb`: shapes, creature type, not legendary, another card's abilities). `enter_more` takes it once and lays it on every token that it creates (`arrayed`): before, only the first of two doubled copies was 1/1, not legendary or a Zombie,
        and what was created instead kept it (a 1/1 Angel). `token_view` is the token as it would enter: whoever asks a filter about a token to come asks that, not the printed card. An effect that makes a copy with a difference sets `Game::garb` before `enter`, never the permanent afterwards.
      - Order of what replaces a token (616.1): the best one, for a person, too. First what adds and multiplies for this token, then what puts another in its place (also in the place of what came along), then what adds to that one. So a Food with Draconic Visitor and Stridehangar Automaton is two Dragons.
      - What enters at the same time sees the others: `as_one` (tokens of one effect, doubled ones, copies, encore, a flicker) greets once at the end; mass returns have `greet` of their own.
      - "Becomes blocked" is `stopped`, once in each combat: `blocked` with `once` was once a turn (68 converted cards, Neheb and Ammit). `blocked` stays for "by a creature": once for each blocker.
      - Statics of a rule for the turn are read at every table (`rulings` says which are emblems: those are read elsewhere where `Any::bloom` is set).
      - Flashback for a turn belongs to one card: `flashy` counts the copies, one is used up as it is cast, and what has left the graveyard isn't meant any more when it comes back (`refresh_now`).
      - "Equipped creature ..., it deals": the creature does, also where the script forgets to say so (Tormentor's Helm).
      - Checked: 2,002 games of today's decks on the same seeds: 11 are different, all of them (built once without this rule to be sure) because a double striker no longer hits a player whom its first strike has put out, half of them only in what the pilot tried.
        400 games of 100 random pods of step 5's cards and 300 games from a person's seat with random answers (each played again from its moves: the same game), 300 more with today's decks: no crash. 75 entries of the library are different, two are new (Pretender's Claim, Tormentor's Helm); none was lost.
        In Forge 64 of them and of the cards named here: no difference; but no scene there has blockers, so "becomes blocked" itself is seen by nobody but the tests.
    - Limits of the same: doublers of tokens stop at 16 times (`staples::TIMES`, a guard: five Exalted Sunborns make 16 and not 32), and nobody has more than 150 permanents by them; what happens "to the token" at the end of the turn happens to the one created instead, too, also where only the copy would have had that ability;
      damage that is prevented "and that many ..." is counted before anything doubles it; of two cards of one name, one with flashback, a person sees both lit and one goes; permanents that one effect puts onto the battlefield one by one (some searches) don't all see each other.
    - In ten copies the pilot hardly casts Recoup, Nightmares and Daydreams, Mystic Speculation, Divine Light and Leyline of Sanctity from hand: `SELDOM` in tools/from_forge.py says so in their `play`. A card that is watched and stays in hand goes there.
  - After partial cards (step of their own, no new parts in the converter): 59.3% of the printed cards work whole as before, 2.8% but for a line; by play 74.9% and 2.1%.
  - `forge_text.py --accept` with single cards throws away what is settled for all others: accept over the whole library, or put the file back first.
  - Tests for new blocks: name the cards in src/tests/<name>.rs after the line `// ---- the tests`, then `tools/forge_decks.py --forge DIR --test` converts them into src/tests/blocks.json. What the checks found is in src/tests/checks.rs.
  - Brought together with the rule for removal ("Whose creature"), steps 1 and 2:
    - `wants` writes `foe` into the `needs` of every spell whose target gets something bad (`hurts`, for a later part `hurts_`): removal and damage as before, now also what comes under `track`, -N/-N, tapping, taking control, each harmful mode of a choice, and the first later
      part with a target of its own. 809 entries have it. A new effect that is bad for its target belongs into both lists. The `if` of an ability stays what the card says: there `spares_own` looks after the pilot's own.
    - Where the script says "you control" and the card doesn't (`anybodys`), what has to be there follows the card too (Spirit Bonds).
    - A target that has to be one's own is no removal: "return target creature you control" found nothing to return with the rule (`unwanted`; Rescue, Chulane and some 45 more of the library, none in our decks). `pick_threat` takes the one that is missed least (`own_only`).
    - `Fx::Track` is looked through wherever `Fx::Watch` is (`takes_by`: Kalitas waits until what is borrowed has fought), `kept` / `keep_on` keep `slain` too, `FightIt` goes by `side`, an Aura that takes an artifact goes by `worth_keeping` before the rule for artifacts.
    - `print_of` leaves `foe` out: it is no rule of the card, so what `forge_text.py` and `run.py` have settled stays settled.
    - Library made again from the one of the converter branch: 17,636 cards as there, no token under another name; 822 entries differ from it, 803 of them only in `foe`, the rest graft (`ours`), scripts narrower than their card, and modes. 26 cards that the live
      version had are refused, all with their reason (nine in `tools/refuse.json`, the others by the converter: X together with a sacrifice, storm on a permanent, a number about something else than the target).
    - The 31 decks, 2,000 games in 200 pods on the same seeds: 4 end otherwise, each from the same play on: Tamiyo, Field Researcher's "up to two target creatures" could be the same one twice, and are two now.
    - Looked at again with Alexios beside 2,903 cards of the library that harm, move or take a target (borrowed in one's own turn, in hand or on the battlefield; against his owner's or somebody else's; one's own: 13,294 short turns): his owner never removed him, and
      nobody took its own for want of another target. Mended, each older than the merge or from "up to N are N different ones": what only taps ({T}: tap target creature, some 45 cards; Skateboard) tapped him before his attack (`idle_tap`); "up to five get -1/-1" went on to one's own
      at a tie (`only_harms_own`: `May` and `Aim` with `may` do without unless one of its own is clearly better); removal under `times`, after another effect of the same ability or as a card is turned face up didn't wait for the attack (`takes_by`).
      On the seeds of the 2,000 games that changes one more: Skateboard taps Wort instead of Alexios.
    - Open: an ability with {T} of a creature that attacks itself can't wait for the attack (`attack_before` then removes what is borrowed first). Nor do these: an ability from the hand (Channel, cycling), what returns to the battlefield at once or at the end
      step (`Flicker`: Momentary Blink). "Destroy target attacking creature" is cast before the damage, not after it.
- The most played cards (`src/staples.rs`, entries in `data/cards/common.json`, tests in `src/tests/staples.rs` with the deck `staples_guest.json`; what has to be looked for goes by `any.staples`, bans and the like by a bit of `rare`).
  Batch 1: 54 cards, free and held instants, bans on casting, taxes, mana. All 620 games of the 31 decks (two pods for each) are the same as before.
  - A new restriction on casting belongs in `may_cast` (`banned`), which gets `Place::Command` for the command zone now; the halves of cards ask it themselves (`can_cast_half`, `omen_legal`). Abilities: `acts_banned`, asked by `legal`, `sources` and `can_crew`.
  - Mana: `burst` (it costs mana, in decks of any colours) is only used when a cost can't be paid otherwise (`plan_burst`: the price first, then the rest with what it makes). A land with a type that it was given makes that mana (`soil`); one that makes
    more than one mana anyway does either (the `energy` of a `Source` with the price 0). Two Reflecting Pools add nothing to each other (`land_types`). `Card::odd`: what such a permanent is worth is worked out from the board (`odd_mana`); for older cards that say
    "two if ..." it isn't, or their decks' games change (Ghalta's did). What stays tapped (Mana Vault) pays last and counts as one mana.
  - Spells that save things have `guard` and their whole effect in `spell`, not `protect`: `best_guard` tries each way to cast each of them against a sweeper, `rescuer_for` against removal of one permanent (only if it would go: `doom`, `hurt`), `staple_time` lets them into fights. A person gets them in
    `human_rescue` through `perches`. Phasing out counts `DEAR` less, twice as much for a single permanent.
  - Counterspells: with `any.staples` the order is `answer_tier` (free ones first in one's own turn, last in the others', then what costs a card, then a Pact), and the spell has to be worth that much more (`dear_answer`). `banishes`: it works on what can't be countered (`only_snatched`).
    Whether no mana was spent is known before anybody answers (`freeloads`), in trials too: the pilot sees Boromir.
  - `Fx::Retarget` works for every deck at such a table (`bends`), abilities included. `Fx::Tax` takes what else waits for the same player along: seven cards drawn are one question.
  - Silence and Ranger-Captain of Eos wait for `hush_first` (a combo or an attack that wins, while somebody could answer) and `hush_upkeep`.
  - The One Ring: `toll` is the next upkeep, `staples_value` the two after it, and `DOOMED` keeps a pilot from drawing once three rounds of its counters would kill. It still died of the Ring in 9 of 60 games (mostly after attacks had brought it low); the weight isn't measured.
  - Read in 100 games of random pasted decks with 24 of the cards each (1,500 more without a crash): every card is used, The World Tree only in tests; a Pact for a three-drop, protection against a -1/-1 counter and Teferi's Protection for a single creature came up and are repaired. Not measured: what the cards win.
  - Converter (`tools/forge_staples.py`): other costs, `bans`, added basic land types: 31 cards more. The clause "X = 1 is the other cost" excludes kickers, modes and chapters.
  Batch 2: 63 cards that replace an event, watch it, or make triggers happen once more (tests: the second half of `src/tests/staples.rs`, deck `staples_events.json`).
  All 620 games of the 31 decks are the same as before, as fast as before. Read in 90 games of random pasted decks with 11 to 26 of the cards each, some 10,000 more without a crash; Rhythm of the Wild and Annie came up once or not at all there, and what the cards win isn't measured.
  - All life lost goes through `lose_life` (damage, costs, wards, effects): never write `life -=`. It emits `Ev::LostLife` and asks for `lose_times`, both only with `any.bleeds`. Paying life is losing it, so Bloodletter doubles that too (rule 119.4, and Forge does the same).
    Exquisite Blood with Enduring Tenacity ends by itself; after `RUNS` losses within one play the rest of a drain that feeds itself comes at once (somebody had 2,400 life), and below `BOTTOMLESS` nothing is emitted any more, for a player who can't lose. `Sel::LowOpp` then avoids those (`bleeds_best`).
  - Triggers once more: `again_by`, asked wherever something is pushed onto `queue` (also triggers that are lent, `also`, once per attack or hit; not what works in a graveyard or the command zone: those are no permanents). New code that pushes a trigger has to ask it. Myriad and dethrone ask it, too.
    "Dying" for "leaves" and "put into a graveyard" is `last_dead` and `falling`. Not asked: ward, chapters, delayed triggers.
  - Cards drawn: `drawn_out` counts first (each card but the first of the own draw step), `no_more` stops afterwards, so Narset allows one of the two that an Archive makes.
  - Counters: `grown` is for +1/+1, `swelled` for all other kinds on a permanent (`rule`: a cost or a rule, which Doubling Season doesn't double), `swells` for players. A Saga that gets several lore counters reads all of those chapters (`chapters`, `reading`).
  - Tokens: `mint`. "One or more tokens ... plus one" counts once for everything that one effect creates: `minted` is emptied as each effect begins.
  - Searches: `searches_now` at the top of `apply` (and `searched` for landcycling) sees every effect that searches one's own library. A new effect of that kind belongs into its list, or Opposition Agent and Archivist of Oghma don't see it. The Agent's player chooses; what is found is exiled, the effect finds nothing.
  - Graveyards: `watch_piles` compares after every effect, so a card that is milled and taken out by the same ability counts; one that leaves and comes back within one effect doesn't.
  - Mana: `pour` (Caged Sun, Badgermole Cub, Kinnan, High Tide): more mana of a `Source`, never a trigger. A land with other colours than the chosen one makes either two of that or one of another (the `energy` with the price 0 again).
  - `Rules::fed`: what does nothing alone is worth a little for each card of the deck it works with, worked out as the deck is loaded (`Deck::fed`). The weights are guesses.
  - `spring`: Bowmasters, the Agent and the Archivist come in answer to a draw or a search, before it resolves. Otherwise they lurk. Vivi's mana is made only outside combat and only if something is cast with it (`idle_ritual`).
  - Copies of permanents stop at 150 permanents of a player, as other tokens do: Scute Swarm with doubled landfall took minutes.
  - Converter: `twice`, life lost, searches, life and cards doubled, lands from the graveyard, extra turns skipped: 20 cards more, read once against their text, without played tests.
  Batch 3: 58 cards that play from the library and the graveyard, search, return creatures or win through the library, and three partners of theirs (tests: the last part of `src/tests/staples.rs`, deck `staples_zones.json`; what has to be looked for goes by `any.zones`).
  - One rule for cards played from elsewhere, `Permit` (`Rules::permits`): from the graveyard or the `top`, `lands` and / or the spells `f`, what a spell costs instead (`life`, `exile` n others) or besides (a `land` discarded), how often (`each`: one a type and turn, `once`),
    and only in one's own turn (`mine`). `roads` lists every way to cast a card from there (the card's own flashback or an older rule: `rule` None), `way` takes the first that can be paid, `land_way` is the same for lands; `from_card`, `legal`, `spell_cost`, the pilot's list and the
    person's ask these. A person chooses in `pick_road` if the ways differ. `Game::via` holds the way while it is priced or paid. `cast_top` and `from_top` of older decks stay as they were (a `cast_top` gives haste, a permit doesn't). What a permanent has used up is in `Perm::zoned`.
    Modal cards with a land on the back: rulings let the land side be played from there, so `lands` looks at both sides.
  - Dredge replaces a draw in `draw` (`dredged`), so nothing is drawn; the pilot does it only with a deep library. Necropotence: `Player::laid`, in hand at the next own end step; the pilot pays only in `lay_cards`, just before its own end step.
  - Reanimation Auras (`equip.grave`): `enter_as` attaches nothing, `still_haunts` keeps them from going until their trigger has resolved. `ghost` is noted on the permanents before a group leaves (`mark_ghosts`), so an Aura that goes at the same time still counts; a commander then stays where it went (its player is asked).
  - Oracle: `Fx::Devout` counts devotion as it resolves; `empty_first` gives her player the window for a Consultation or a Pact while her trigger waits. That is why her combos cast only her. In somebody else's trial `Player::unread` keeps it from looking into the hand; `about_to_win` is what everybody knows (whether to counter her).
  - `zones_waits`: plays that a pilot leaves alone (Consultation without a way to win, Necromancy as an instant, the Top's draw, an Isochron Scepter with nothing for it...). `zones_value`: what lies ready elsewhere. An empty library is worth -100.
  - A counterspell on an Isochron Scepter answers spells (`engraved_answer`); that copy can be countered (`struck`).
  - Combos as data: Oracle with Consultation or Pact, Maniac with Consultation, Scepter with Dramatic Reversal (zone `held`: exiled with a permanent), Breach with Lion's Eye Diamond and Brain Freeze, Citadel with the Top and Aetherflux Reservoir. Their cards need entries by hand. The pairs are in
    `data/brackets.json` under `common`, `intended` null: the page asks.
  - The Scepter's combo is the first at instant speed that costs mana: `feeds_combo` started such a combo in its trial without asking whether it can be paid (a crash in two of 120 games). Whatever starts a combo has to ask `combo_ready` or `can_pay`.
  - All 620 games of the 31 decks are the same as before. 80 and 60 games of random pasted decks with up to 26 of the cards each were watched, some 5,000 more played without a crash. What the cards win isn't measured, and the weights (`zones_value`, `dredged`, the values) are guesses.
  - Converter: `permits`, dredge, harmonize: 36 cards more, read once against their text, without played tests. The branch for lands from the graveyard in batch 2 never worked (it left its parameters untaken), so Crucible-like cards came only now. Refused: lands of one kind (Forests),
    spells that enter tapped or are exiled later, cards that count only since this turn.
  Batch 4: 55 cards of the stack, combat, equipment, artifacts and copies (tests: the end of `src/tests/staples.rs`, deck `staples_arms.json`; what has to be looked for goes by `any.arms`, and what it remembers is in `Game::arms`).
  - Copies: `clone` with `besides` goes a way of its own (`aim_besides`, `enter_besides`): permanents of every player, tokens with their size, and what the copy is besides lies in `Perm::shapes` with `copied`, so a token copy has it, too. The older `clone` alone (Glasspool Mimic) copies
    only its player's own. In a trial `Arms::copy_id` says which one.
  - Hullbreaker Horror: `repels` makes every instant and flash card an answer to a spell, `Arms::repelled` tells `after_answers` that the spell is gone (it wasn't countered, so `only_snatched` asks as well). The pilot never returns its own permanents; two rocks that return each other are combos.
  - Narset's Reversal: a counterspell with `banishes` and `rebuffs`; the copy waits in `Arms::reverted` until the card is back in its owner's hand (a Windfall would discard it otherwise).
  - Tibalt's Trickery costs the pilot `GAMBLE` points more than another counterspell.
  - Lands: with `any.grounds` (Ashaya) `refresh` works twice: which permanents are lands is noted as a `Shape` with `ground` first, so that */* counts them. `soil` gives them their {G}.
  - Defender is a keyword bit now, `DEFENDER`, but what keeps the creature at home is still `cant_attack` in its entry. A line like "Defender, reach" gives only `DEFENDER`: the entries repeat the rest, all but Brimstone Trebuchet's (it has no reach here; with it Axonil's games change).
  - Abilities that add a combat (`battles`): only after the first attack, judged with the combat they add (`adds_combat`), and mana is kept for them (`better_kept`). With a Sword of Feast and Famine the turn goes on like that until somebody blocks.
  - `Game::arms.combats` counts the combat phases of a turn ("first_combat").
  - Devoted Druid is a source of one {G} or, for a -1/-1 counter, of two (`wear` of a `Source`); the ability itself is for people. Urza's artifacts: what makes mana by itself makes that or one {U}.
  - An ability in the graveyard that says "as a sorcery" is held back at instant speed only with `any.arms`: Axonil's, Brago's and Satya's decks have one each that their pilots use at any time. Mending that changes their games.
  - A token's rules never switch on `any.staples` or `any.arms` (the Fanatic's token did, for every pod).
  - All 620 games of the 31 decks are the same as before, as fast as before. 68 games of random pasted decks with 18 to 26 of the cards each were searched for silly play, some 2,700 more played without a crash; Hydroelectric Specimen came up there only as a land and the Archway of Innovation's
    ability not at all (both have played tests). Two players at 1 life with a Maze each and a crowd of tokens took 40 seconds. What the cards win isn't measured; the weights are guesses.
  - The converter knows clones, other combats, taxes on attacks that count something, and defender: 33 cards more, and Clone, Stunt Double and the like copy everybody's creatures now. Read once against their text, no played tests.
  Batch 5: 33 commanders with rules of their own (tests: the end of `src/tests/staples.rs`, deck `staples_court.json`, `led` puts any card of it into the command zone; what has to be looked for goes by `any.leaders`, cards that come from a library by `any.mills`; what the engine
  remembers is in `Game::court` and `Perm::court`). Ulalek stays refused: copies of everything on the stack.
  - Another cost for the spells of a player: `Rules::offer` (evoke by Ashling, blitz by Henzie), cast with X = `OFFERED`, priced by `offer_for`, whose price `offer_legal` puts into `court.price` while `legal` looks at everything else. What such a spell triggers is the first `lend` of the card that offers it
    (as offspring does): "kid" triggers for evoke, `Perm::also` for blitz. Left out: spells with {X}.
  - K'rrik: `plan` tries mana alone, then as little life as will do (`plan_pips`), for every cost there is. Whatever asks `plan` or `can_pay` sees it; what counts mana (`mana_available`) doesn't.
  - Two tokens for a mana (`pairs`) are one `Source`, the first of them; `pay` taps the other. `pairs` has to give the same answer in both places, so nothing may be tapped in between.
  - The rules of tokens and other faces count only for decks whose cards name them (`Db::named`, `leaders` for tokens): one that isn't there would switch `any.zones`, `any.bleeds` and the like on for every pod.
  - Milled is what the effects in `begin_mill` put from the library into a graveyard, once for each effect. `pop_top` and `to_gy` find out where a card came from (`court.popped`, emptied in `settle`): so N'ghathrod also takes what was surveiled away. A new effect that mills belongs into the list.
  - Rad counters are in `Player::rad`; their milling comes before "at the beginning of your first main phase" triggers. Proliferate: the pilot, and a person too, adds them to opponents only.
  - Emblems can have triggers (`emit_emblems`). `Sel`-less effects of theirs work; they have no permanent (id 0).
  - Whoever bends calls `bent_by` (Avatar Aang): earthbending and firebending do. A new effect for waterbending or airbending has to do it too, and then Aang can do all four: his transformation isn't there yet, his note says so.
  - `Fx::Roll` and Mr. House's dice emit `Ev::Rolled`. The Treasures that pay for him are chosen before the rest of the cost (`crack`).
  - Commander ninjutsu: `home_ninja`; `ninja` takes back the tax that `take` adds. The pilot keeps the mana for it as long as some attacker can't be blocked by somebody (`court_picks`), and casts her after combat otherwise.
  - Pilot: `court_picks` (Azula attacks first and casts everything else later; Alela's instants wait for the others' turns; Baylen's tokens are tapped at the end of the turn before his own; of many Foods only the three least are looked at). A creature with decayed is worth less than a card.
  - Worth of a commander: the `value` decides more than his abilities. With 4 or more Henzie, Ashling and Baylen seemed to lose games against the same card as a blank (Ashling -4.5 +- 2.7): everybody aims at him, and his player pays for him again and again. Who needs a deck built around him gets 1 to 3 and `fed`.
    The new values were chosen on seeds 50000 on and looked good there (Baylen +3.6 +- 3.2); on fresh seeds (800 paired games each) nothing of that is left: Henzie -1.5 +- 2.9, Ashling -1.2 +- 2.8, Baylen -1.4 +- 3.3, Wilhelt +1.6 +- 2.9, Hashaton +2.9 +- 2.9. No clear difference from a blank, no gain shown either.
  - One pass over all 33 commanders with the values of before (240 paired games each, 95%, two random decks around the theme per commander; with 33 of them one or two "clear" ones are chance): Sephiroth +22.9 +- 7.1, Alela +15.4 +- 6.0, Sauron +13.3 +- 7.1, Kenrith +12.9 +- 6.6, Norman Osborn +10.0 +- 6.3, Jin Sakai +9.6 +- 6.9,
    Shorikai +9.2 +- 5.9, Yuriko +9.2 +- 6.8, N'ghathrod +7.1 +- 6.3; Henzie -6.2 +- 5.4 (then changed, above); no clear difference for the others.
  - Cards of the batches before, seven copies each in two black decks (400 games): Smothering Tithe +12.8 +- 4.3, Jeska's Will +8.2 +- 4.6, Roaming Throne +7.2 +- 4.6, The One Ring +5.2 +- 4.6, Victimize +5.2 +- 4.0, Mana Drain +4.2 +- 3.5, Deflecting Swat +3.5 +- 3.3; Fierce Guardianship, Esper Sentinel and Teferi's
    Protection no clear difference; Mana Vault -7.8 +- 4.8.
  - Mana Vault was counted as a mana every turn although it stays tapped. Now it is worth `READY` while it is untapped, and less than nothing afterwards. In the two black decks (which pay life themselves) that helped little: two copies -5.5 +- 2.3 before, -4.0 +- 2.3 after, one copy -2.6 +- 1.9. In 16 different decks (1,600 games):
    one copy -0.3 +- 1.1, two -1.2 +- 1.4. So it is no better than a blank in the pilot's hands, and worse where life is short. Open: the pilot hardly ever pays the {4}, and doesn't keep the three mana for something big.
  - Blitz: `blitz_regret`, since the creature could have been cast to stay. Evoke by Ashling only for creatures that do something as they enter or die.
  - All 620 games of the 31 decks are the same as before. Random pasted decks around them, with a dozen of the other cards each: two crashes came up in some 20,000 games (both repaired, below), none in the 960 games of the last build, the slowest of which took 2.7 s; some 660 were searched for silly play.
  - Repaired on the way: Decoction Module and the like paid with the mana of the permanent that has the ability, which `bounce_with` left out (a crash in one of some 20,000 games); a card with an additional discard cast from the graveyard for a land card (Six) crashed when the land was the only one; Earthbend chose artifact creatures, which then were 0/0.
  - Converter: firebending, ninjutsu, decayed, rad counters, "ward: sacrifice one", tokens that crew better, triggers for milling and for the Ring: 52 cards more, read once against their text, without played tests. Not taught: blitz and mayhem as a card's own keyword.
  A second look (two readers: every card against its text, 1,800 games of pasted decks; tests: `src/tests/staples_checked.rs`, deck `staples_checked.json`, which has cards of all the batches):
  - Other faces lie among the `tokens`, but a card with its back up is no token: `Db::build` takes the mark away and gives them the front's mana value (`faces`: what `turn_into` itself, `flip_over` and `reborn` name; an Incubator's other side stays a token).
    Before, whatever doubles tokens doubled them, and they had mana value 0. For the pilot they stay worth their `value` or 1 (`face`), else games of older decks change (Hermes' Lost Vale). An effect with effects inside goes into `inner` (db.rs) now, which `check_names` and `faces` both use.
  - `back_of` has to be set before `enter` for whatever enters with its back up: Grafdigger's Cage looks at the front, Containment Priest at what enters (`barred`).
  - "Any color" means the deck's own colours, until a cost asks for another one: then `widen` lets those sources make it (a Treasure for a stolen card), unless the text says "color identity". Only at tables with these cards:
    older decks that steal (Loki, Vren, Satya) still can't pay for such cards; mending it changed 5 of their 620 games.
  - `Fx::Drain` gains what was lost, not n for each. `star` in a `stat`: a printed */4 is base power (the converter writes it).
  - What enters at the same time enters one after the other; `greet` then lets the later ones see the earlier ones. `raise_some`, `living_death` and `unload` call it; a search for several and flickering don't (The World Tree says so).
  - Hullbreaker Horror: `repel_casts` asks `has_target`, since `legal` doesn't look at what a counterspell is aimed at; and the pilot asks `answer_ok` (a Pact) and `too_good` (nothing with `guard` or `forbid`, but against a spell that wins).
  - Optional payments in the upkeep (`pay_spare`) come before the Pact is paid: they ask `debts` first, and what can be paid at once is paid before anything else is asked (`upkeep_debts`; a Mystic Remora took the mana, too).
  - `idles`: casts that come to nothing although they set something off (a Mox Diamond without a land, an Underworld Breach with nothing to bring back), and life for the top card down to less than `BRINK`.
  - Blitz from the graveyard or the library only where that has no price of its own (`offer_for`, `roads`): with Muldrotha, not with the Breach or the Citadel.
  - Wishclaw Talisman was worth 3.5 on the battlefield, so its player never used it (using it gives it away). With 1.5 +2.5 +- 2.9 points (480 paired games, four copies) and on fresh seeds +3.1 +- 2.2 (960); 0.5 and 2.5 did about as well on the first 480 (+2.7, +2.1).
  - Pacts in 330 games of pasted blue decks: 79 cast, none lost the game (with the mana still going to the Remora first it was 3; before all this 6 of 125).
  - A game from a seat with random answers crashed: Sylvan Library asked for a second card when only one had been drawn. `choose_card` on an empty list gives the hint back: ask before. Another one with Harmonize: the creature tapped for it was the one whose mana the rest of the cost needed (`harmony`). 2,400 games from a seat with random answers after that, without a crash.
  - Seen and left as it is: Living Death once killed its caster by cards milled at random after it (its trial had drawn others); Phyrexian Metamorph often copies a Sol Ring; a Mox Diamond cast free by Pantlaza or Etali comes to nothing.
  - How far it goes: of all cards of decks on the web, weighted by how many decks play them (basics left out), 76.7 % work (68.8 % before the five batches); the first 1,000 all do, and 99 of the 100 most played commanders (not Ulalek).
- Brought together with the most played cards (staples branched off before the rule for removal and before steps 1 and 2 of covering more cards):
  - Two things of the same name: `Any::events`, `apply_events` and src/events.rs belong to step 5 of the plan; what was `any.events` in the staples is `any.watches` / `apply_watches` now. `Any::permits` (step 7) has nothing to do with `Rules::permits` (`any.zones`).
    One thing with two names: devotion, cards in the library, life lost, greatest toughness (src/sets.rs has them; `devotion_white` and the like are other words for them), `laden` = `marked`, `bigger` = `swollen`, `mono`. "defender" is the keyword bit alone; the converter writes "defender cant_attack" for tokens.
    A regeneration shield (`shield`) counted as a counter where shield counters (`shields`) were meant (`marks_on`).
  - `any.*` are switched on by effects inside others too (`every` in src/db.rs: `inner`, again and again): a converted card has them in a `track`, a `target_player` or a mode. A new effect that contains effects goes into `inner`, else its card does nothing in silence.
  - Tokens keep the names that the library has for them although their entries got a word more (`bare` leaves out "defender" beside `cant_attack`, and `star`).
  - The rule for removal in what was mapped before it: Deadly Rollick, Snuff Out, Force of Vigor, Rakdos Charm and Chain of Vapor said `opp`; what Hullbreaker Horror returns, the type that stays for Kindred Dominance, bad counters of The Ozolith, the end of Chain of Vapor, phasing out, bestow and what is kept or
    protected (`rescuer_for`, `sheltered` from hand, Kaya's Ghostform on another permanent) go by `side`. The Horror's trigger can't wait for the attack, so it leaves what is borrowed alone until then (`borrowed`). Grim Hireling and the like wait (`takes_by` looks into `once_may`, `to_weak`, `may_sac`). Tests: the end of `src/tests/removal.rs`.
  - Counterspells: X (`dear_enough`) and the order of the staples (`answer_tier`) work together; X that is paid is no "other way" to pay. One with X that exiles would answer what can't be countered, too.
  - The checks of step 1 had never seen the 307 converted cards that are new against the live version. They asked about 88 parameters and 71 words: whose library or graveyard, and who wins, wasn't read (mended, no card had it wrong), Gisa and Geralf cast any Zombie card instead of creature spells, and harmonize made a person tap a creature, and only the strongest ones
    ("you may": eight cards that Forge plays otherwise; now the same). The rest is settled in tools/forge_allowed.json, forge_text_known.json and known.json. Played against Forge: 178 of them, every scene that counts the same or known; of 24 a part and of 19 everything but the card itself was never seen (firebending's mana, other combats, triggers that need more than a scene has).
  - Library: 18,058 of 33,855 cards work (17,636 live, 17,272 on staples), none lost against the live version, no token under another name. The 26 that only staples had are those that steps 1 and 2 refuse with a reason. Nine work only with both: Coiling Stalker, Doctor Strange, Ghalta the Immovable, Glacial Dragonhunt, Jace, Wielder of Mysteries, Nalia de'Arnise and three Traps.
    Of all cards in decks (basic lands left out, estimated from EDHREC ranks) 78.3% work (70.6% live, 76.7% staples), 54.6% of all printed cards (53.3% live; cards that exist only on screens left out), of the median precon 77.5%, the commanders of 89 of 183 precons, all of the 1,000 most played cards and 99 of the 100 most popular commanders.
  - The 31 decks, 2,000 games in 200 pods on the same seeds against the live version: all the same (on others 2 in 1,000 weren't, see below). CPU +3% (24 pods, 720 games; single pods -11 to +16%). 480 games of 80 random pods with some 25 of the most played cards and 38 converted ones in each deck, and 80 from a person's seat: no crash, none over 20 seconds.
    What the two sides win together, and whether the pilot plays the converted cards well, isn't measured; the win rates and brackets are those of before.
  - A second look at the merge (`src/tests/both_sides.rs`, deck `both_sides.json`: converted cards beside Doubling Season, Roaming Throne, Teysa, Drannith Magistrate, Opposition Agent, Urborg, Bowmasters, Narset and Smothering Tithe). Mended:
    - What is as big as there are lands of a basic type, or better with one (Nightmare, Swampbenders, Sedge Troll, Kird Ape; some 50 converted cards), didn't count those that Urborg, Yavimaya, Dryad of the Ilysian Grove or Prismatic Omen make so: its size was worked out before the land types.
      `refresh` looks twice while such a permanent is there (`sown`), only at tables with both kinds of card (`any.sows`, `any.reaps`: the latter reads the filters of `pt` and of the statics out of their Debug text).
    - The other half that is cast from the graveyard (disturb, aftermath: Spring // Mind) was judged castable with the first half's colours, timing and needs, and paid for with its own: a green spell for {1} less was a blue one for the full price, and the game crashed (`legal`: `night_of`).
    - Games of the 31 decks were not all the same as live, as the merge had said: 2 in 1,000 weren't. Two causes were mended here: Satya's copy didn't come with 150 permanents there (`swarms`: only what copies itself stops), and Ojer Axonil switched `any.watches` on, with which mana of any colour also pays
      for colours outside one's own identity (`widen`; older pods leave that out, and Loki could use a borrowed Gisa). Two are right as they are now: the back of a card has the mana value of its front (Grub, Notorious Auntie had 0, and the pilot asks for it when it weighs a trade), and an Aura on a player goes with that player (Tenuous Truce).
    - `guard_again` moved Lightning Greaves onto a borrowed creature at the end of the turn (Alexios would be missed most, or one that Loki has taken), and it went on with them. That was in the live version, too. Equipment with triggers goes to him on purpose (`worn_value`).
    - 6,000 games in 200 pods on the same seeds against live: 24 differ, 19 by the Greaves, 4 by Grub's mana value, 1 by Tenuous Truce.
    - Played: 2,400 games of 300 random pods with some 34 of the most played cards and 29 converted ones in each deck, 1,000 games from a seat with random answers in 250 such pods (each played again from its answers), and three pasted decks in the browser: one crash (the half above), none since. CPU +6% against live (24 pods, single pods -5 to +43%, not a quiet machine).
- Brought together with moves, counters and prices (steps 3 and 4 of covering more cards branched off before the most played cards and before the rule for removal):
  - What both sides had is there once:
    - Earthbend is that of src/tally.rs (`Perm::rooted`, `comes_back`; it tells `bent_by`). `Thrift` (`Rules::thrift`, `all`: down to nothing) is what makes abilities cost less, for Sam as well; `Act::wither` is the -1/-1 counter as a price, for Devoted Druid too.
    - Counters: `kinds_on`, `put_kind`, `take_kind` for all of them, so The Ozolith and Tidus move slime and oil as well (`marked_as_it_left` instead of a bag of its own; `laden` = `Game::marked`). `put_kind` asks what doubles counters (`swelled`, `swells`): a new way to put counters goes through it.
    - Mana: life gained, milled, sacrificed is in `Due`, what a source makes instead in `Source::alt` (Devoted Druid, the other type of a land, a relic, a chosen colour), always together with what that costs: a land that is a Swamp besides makes {B} without the life its own ability asks for (`soft`).
      A cost for more mana can be said in two ways, and stays so: `toll` (generic mana, a number that is the same for each colour; part of one plan, up to four at once) and `burst` (a cost with colours, or another amount for each colour: Nykthos, Castle Garenbrig, Evendo). `mana_available` counts both.
    - `inner` (db.rs) names the containers `move`, `elect`, `control`, `until`, `modes`, `pays`, `unless`: what is in them switches on `any.*`, finds its tokens and faces.
  - Searches: `Fx::Move` out of one's own library and `Fx::Parcel` are in `searches_now` (Opposition Agent, Archivist of Oghma) and in `spring`. Cards milled as a price or for mana are milled (`Game::mill`, `milling`). What one `Fx::Move` puts onto the battlefield enters together (`greet`). All life goes through `lose_life`, also that of `pays`.
  - The rule for removal ("Whose creature") in these two files:
    - `elect`, `control`, `fix`, `portion`, `heir`, `carry`, `uncount`, `put`, `goads`, `dress`, `bolster`, proliferate and devour go by `side`. Control for good asks `worth_keeping`, what is given away `keeps_worth`. `burden` says which kinds of counters are bad for what they lie on (a decayed counter also keeps it from blocking).
    - Prices: what is borrowed is sacrificed first (`loans_first`, `loan_waits`: at every table now, not only at Loki's), after its attack; its counters go first (`unmarkable`), a blight may go on it; to tap for a price it comes last while it can still attack, first afterwards (`tappers`: Opposition doesn't take it any more).
    - `takes_by` looks into `pays` and `unless` and knows `modes`, `control`, `uncount`, `carry`, bad counters and prices in counters; `hurts` (src/ivy.rs), `aims_unseen`, `aims_within`, `one_target` know the new effects.
    - The converter (`hurts`, `hurts_`) writes `foe` for them, also for "untap target creature and gain control of it" and tricks that harm: 913 entries have it.
  - A mistake of step 4 that a position beside Alexios brought to light: Resourceful Defense did nothing ("you" as the end of `carry` is the player; now "permanent you"). The machine checks never saw it, the scenes have no counters there.
  - Library made again: 20,106 of 33,855 cards work (18,058 released, 19,696 on the branch of steps 3 and 4), none lost against either, no token under another name. 15 work only with both (Ink-Eyes, Golgari Thug, Unmask, Yuffie, Mind Swords...), each read against its text;
    a 16th, Rot-Curse Rakshasa, is refused: nobody is asked for X of an ability in the graveyard, so it did nothing.
    81.9% of the cards in decks (78.3% released), 60.7% of all printed cards (54.6%), 81.4% of the median precon (77.5%), the commanders of 101 of 183 precons (89) and 99 of the 100 most popular; 34 precons have a working commander and at most ten cards left (19).
  - The 31 decks, 6,000 games in 200 pods on the same seeds against the release: 130 differ (2.2%). Each was traced by putting one thing back at a time until the first different line was gone; all of them are repairs of steps 3 and 4 or the rule above:
    60: mana that is only for some spells and is left over no longer pays for others (Tablet of Discovery in Loki's deck, The Mightstone and Weakstone in Brago's). 33: with 1 life a painland or Talisman makes {C} only. 8: a Treasure sacrificed for mana leaves like any other (Nadier's Nightblade).
    7: a colour that a land got from elsewhere costs no life. 7: "counters on it" are also -1/-1, shield and keyword counters (Angelic Sleuth, Ghalta's deck). 4: a clone, or a creature with an exchanged text box, is looked for as the card it is. 3: Grasp of Fate gives back no card for a token copy.
    3: Altar of Bhaal exiles Alexios after his attack. 2: proliferate counts all kinds. One each: a creature tapped for Collective Effort, a land's life paid once for all its mana, a -1/-1 counter as "a counter" for Reconnaissance Partition.
    The win rates and brackets are those of the release, not measured again.
  - Random pods (some 22 hand-made staples, 30 cards of steps 3 and 4 and 11 other converted ones in each deck): 1,600 games of 200 pods from the command line and 300 from a person's seat with random answers in 75 more, each played again from its answers: no crash, none endless.
  - Computing time: +2% (24 pods, 720 games on a quiet machine; single pods -22 to +42%, most of it other games).
  - Against Forge: 274 cards (every entry that the merge changed, and 160 of the new ones at random, seed 505): 15 differed, 14 of them by chance, by a known limit or by a script narrower than its card (settled in known.json); the last was Rot-Curse Rakshasa: a converted card with decayed, or a decayed counter, wasn't sacrificed
    after its attack unless some card switched `any.leaders` on. In 17 nothing but the card itself was seen.
  - Tests: src/tests/steps.rs, deck steps.json: hand-made cards beside the converted ones of these steps (Moxen, Ancient Tomb with Urborg and K'rrik, Dismember, Bloodletter, Metamorph and Eldrazi Displacer, The Ozolith with Doubling Season, Opposition Agent, N'ghathrod, Teferi's Protection), and a dozen positions with a borrowed Alexios.
- Brought together with partial cards (they branched off at the end of step 4, before the most played cards and the rule for removal):
  - 893 cards but for a line, 890 since the second look below (970 on their branch): 17 of those are made by hand now, 57 convert whole, 4 are new (Clara Oswald, Nightkin Ambusher, Visage Bandit, Zefram Cochrane), 7 went after reading. Whole: 20,112 (20,106 before; the six are Kozilek, Ulamog, Emrakul,
    Worldspine Wurm, Dread and Serra Avatar, all by `no_rest`), no other entry and no token changed. By play 81.9% whole and 1.2% but for a line, of the printed cards 60.8% and 2.6%.
  - The rule asks the converter of this side, so the prices, the effects that contain others and `foe` came by themselves (51 entries differ only in `foe`, six got `star`). `src/tests/removal.rs` reads `parts.json` too: removal without `foe` in a partial card fails there.
  - A line that nobody converted whole had hidden mistakes of the converter; with another line of the card gone they came to light, and are mended there:
    - "You may play Desert lands from your graveyard" was "cast Desert cards that are no lands" (`LANDS_BESIDES` in tools/forge_staples.py; refused now: Hazezon, Shaper of Sand). `forge_text.py` had left "nonland" out before it compared.
    - "Becomes blocked" works once a turn (`once`), which is wrong where it makes another combat (Anzrag; refused).
    - "Whenever the Ring tempts you" when the missing line is the only one that tempts (Sméagol): `tied`.
    - Questing Phelddagrif's script gives every opponent a Hippo (tools/refuse.json).
  - `tools/partial.json` has only cards that are still refused or partial. The 500 most played are read again after each merge: as cards leave, others move up (81 this time; eight more are "no" now, two of them cards that were never partial before).
  - `reshuffle_all` beside Syr Konrad: the card itself lay there and leaves with the rest (`watch_piles` first); Blightsteel Colossus never lies there. A commander left in a graveyard goes home instead of into the library (`call_home`). Limits: nobody sees Worldspine Wurm, Vigor and the like leave the graveyard again; whoever watches for creatures that die or cards that are put into a graveyard sees the Colossus get there, and Kozilek as a commander that goes
    to the command zone leaves the graveyard as it is. Test: `nobody_stays_buried` in src/tests/steps.rs.
  - Checked: the 31 decks play the same 6,000 games (200 pods) as before this merge, 40 games of 881 partial cards end, the page on desktop and phone.
  - Limit: no new measurement of what a missing line costs (`PART`); it was made before the most played cards were there.
  - A second look before the release:
    - Read against Scryfall's texts, drawn by play: 60 partial cards (seed 731902): none does anything else than what is left of its text, none is better than printed, all name the missing line (0 to 6%, 95%); one, Bitter Ordeal without gravestorm, had lost what it is played for.
      `CASTS` knows storm and gravestorm no more: copies that nobody pays for are the effect of a spell, not one more way to cast it (three cards are blanks again: Bitter Ordeal, Follow the Bodies, Ominous Harvest). 40 whole cards that are new since the release (seed 731903): one wrong (0.1 to 13%), Mark of Sakiko.
    - It went onto an opponent's creature: `for_whom` (tools/forge_lines.py) knew an Aura that helps only by plain P/T, keywords and a few effects. Now also by "as long as enchanted creature is white, it gets +1/+1", "creatures you control that are enchanted", what its creature does for its owner by damage or attack, and damage to it that is prevented (`on_ones_own`):
      18 cards, Steel of the Godhead and the other Auras of its cycle among them, fourteen of them wrong in the released version, too. Better for some and worse for others (Clutch of Undeath, Nyx Infusion) still goes to opponents only. Test: `an_aura_that_helps_stays_at_home` (src/tests/steps.rs).
    - The 31 decks, 2,000 games in 200 pods on new seeds against the release: 28 differ (1.4%), each traced back to one of the causes above (14 restricted mana, 6 life for mana with 1 life left, 2 a land's life paid once, 2 a clone as the card it is, one each: sacrificed Treasures, counters twice, cards exiled until something leaves).
    - 800 games of 100 random pods (20 partial cards, 15 new staples, 15 cards of steps 3 and 4 and 13 other converted ones in each deck; every partial card but the lands was in one) and 300 games from a person's seat with random answers in 75 more, each played again from its answers: no crash, none endless.
    - Three pasted decks (Atraxa, Edgar Markov on a phone, Miirym; ten partial cards each) played to the end on the page; the form and the opened card looked at on desktop and phone. By play 81.9% whole and 1.2% but for a line, of the printed cards 60.8% and 2.6%, as before it.
- Cards by name (`src/named.rs`, entries in `data/cards/common.json`, tests in `src/tests/named.rs` with the deck `named.json`; what has to be looked for goes by `any.named`, whatever triggers on untapping by `any.wakes`). The cards that don't work yet, in the order of how many decks play them.
  Round 1: 158 of the first 160 in two halves. The first: 94, 93 of them by hand; Light Up the Stage and 13 others further down (Swords, spectacle) by the converter.
  - What happens at once: `named.log` holds what entered, died or was milled this turn, each with the number of its `wave` (it goes on before every trigger that resolves and as `settle` begins). `came#..`, `fell#..`, `fellpower#..`, `for_came`, `raise_sunk` find what belongs to the event that a `batch` trigger is about
    (Kambal copies each token of one effect, the Nexus adds up a whole Wrath). A new "one or more" that has to know which ones: this list, not a new event.
  - `Perm::woke` counts how often a permanent has become untapped: in `wake()` and in the untap steps; `woken` makes `Ev::Woke` of it in `settle`. Nothing but `wake()` may untap for an effect, or Mesmeric Orb doesn't see it. (`Ev::Untaps` is the own untap step only.)
  - Mana of any colour (`dyes`: "all" or "acts"): `dyed` turns the cost into one that any mana pays, at the top of `plan`; {C} stays {C}, Phyrexian mana can still be life.
  - Borrowed activated abilities: `apes` (Marvin) and `lend_kept` go through `lent_acts`; with `mana_too` also the best plain mana ability (`borrowed_mana`), so Hazel's Brewmaster stays as it was.
  - Conditions (`if`) on `bans` and `permits` (`holds_for`; the Reality Chip is attached: "src_is worn:{creature}"); `shut`: the top card isn't looked at before.
  - Kardur's "attack each combat, somebody else than you": the goaded bit, set anew as each combat begins (`rampage`), so creatures that come later count too. A card that asks for goaded creatures sees them as goaded (limit).
  - `Fx::LastTurn` belongs to the extra turn it made, not to the player's next one; one that is skipped (`no_extra`) costs nothing.
  - Copies: `frail` and `noble` are parts of `Shape` with `copied`, so token copies have them. `keeps_many` (Sakashima) goes by the card under the copy. `CopyAs` forgot the size of a token (an X/X became 0/0) and what a copy was besides, `CopyOf` the latter as well: mended, no deck of ours was affected.
  - `WoundSelf` was only emitted for a creature's own card; one that is lent the trigger (Kaldra Compleat) gets it now, too.
  - The pilot: `tap_or` and a fight inside a trial decide by a rule, not by trials: with a crowd entering, or two Apex Altisaurs, trials within trials took minutes. `thaw`: what each counter less is worth (Dark Depths was never thawed before).
    Final Fortune waits for the last opponent; Scheming Symmetry, Ad Nauseam, Echoes of Eternity and Rebuff the Wicked are seldom cast (in one of six to twenty games in which they are seen), the stations on lands and most others in more than half.
  - Checked: the 31 decks play the same 3,600 games in 24 pods as before (`named` in db.rs must not be true for a card of theirs: the word "Spent" once found Alena's `ManaSpent`, and 8 games differed); 2,040 games of 170 random pods with some 40 of the cards in each deck, and 150 more, 50 of them from a seat with random answers: no crash, none over 40 seconds (four were, before the rules above). Not measured: what the cards win; the values are guesses.
  - The second half of the 160 (`apply_names` and what follows it in src/named.rs; tests in `src/tests/names.rs`, deck `names.json`): 64 more by hand, and Season of Weaving. The converter learned blitz, impending, soulbond, mayhem and "Start your engines!" with "Max speed" (55 cards).
    Left: Invasion of Ikoria (battles: a new kind of permanent that is attacked and defended by somebody else) and Emrakul, the Promised End (a player who is controlled by another: every decision asks who `p` is).
    - Copies of abilities (`echo_acts`, `copies_acts`): an ability doesn't wait on the stack here, so its copy is the same effects run once more before it (`act_copies`), with targets of its own. Never for mana abilities, never a copy of a copier.
    - `spell_copies` is the way for several copies by one effect (storm, Thousand-Year Storm): `more_copies` (Twinning Staff) adds one to each effect, not to each copy (`named.several`). Copies of permanent spells are tokens; storm on an Aura goes this way.
    - `foils` (Jin-Gitaxias) counters inside `countered_now`, before anybody answers; `commandeers` takes the way of a counterspell that `banishes`, and `resolve_to` runs for the new controller. What a trial thinks it is worth: `commandeer_gain`.
    - Counters: every place that puts some on a permanent or a player calls `puts` / `puts_on` behind `any.puts` (`Ev::Puts`, All Will Be One). A new kind of counter has to as well.
    - Cards in exile (`Playable::by`): `AIRBENT` costs {2}, `HOARD | id` is playable for life in its controller's turn as long as that permanent is there (Valgavoth; `devourer` in `to_gy`, `into_void` and `exiled_by_vren`). `STASHED`: a card that was searched for (Praetor's Grasp, Hoarding Broodlord), for the pilot worth what it is worth in hand.
    - Costs: `less_hues` (colours only), `plan_defiled` (2 life for one mana of a colour, only if the mana is lacking), `hybrids` (Leyline of the Guildpact: `Cost` holds one kind of hybrid mana, so its cost is {G}{G}{G}{G} and `spell_cost` looks for a way that can be paid), `marchers` (as many cards from hand as the mana asks for),
      `mode_costs` and `counter_modes` (Three Steps Ahead: a counterspell with other modes), `compleated` (mana before life).
    - Blood Moon (`reddens`): in `refresh_now` before the shapes, on the long way only; the red mana comes from `soil` (`any.soils`). A land doesn't enter tapped under it.
    - `tills`: land drops with a condition count from the moment on in which it holds, once a turn (`Perm::tilled`).
    - A creature that blocks more than one attacker (`blocks_more`) is in several lists of `blocks`: `shared_blow` divides its damage. It gets its second attacker after `choose_blocks`, from a person by a question of its own.
    - Limits: how often Comet Storm is kicked is said as it resolves; Siren Stormtamer sees abilities only by what they aim at in a trial (`named.aims`), not those that aim at the player; for a person All Will Be One may aim at anything; a land that something else gives a type keeps it under Blood Moon; Ardenn never attaches to a player.
    - The pilot: Orim's Chant waits for a winning turn (`hush_first`) or for the upkeep of somebody whose attack would be the end (`chant_upkeep`). The Black Gate picks whom it gets past before the attack is chosen, and the attack may go elsewhere.
    - A token with a rule that others are asked for (`Ev::ManaSpent`, Tecutlan) has to be in `leaders`: else it switches that rule on for every pod, and 6 of 720 games of the 31 decks were other games.
    - Checked: the 31 decks play the same 1,240 games in 31 pods as before (and 960 in 24 others before the last small changes); 1,584 games of 148 random pods with some 40 of the 120 new cards in each deck, no crash, the longest 19 seconds, and 150 more of the test deck, 50 of them from a seat with random answers; the converted ones against Forge (57 cards, 206 scenes: no difference but by chance and for who is attacked by a token that enters attacking; what max speed brings wasn't seen there, it takes four turns). The entries by hand can't be checked that way.
      Seldom cast by the pilot: Kozilek, the Great Distortion (one in ten games in which it is seen: {C}{C}), Orim's Chant (three in ten; it waits), Wedding Ring and Shatterskull Smashing (a third).
  - A second look at all 158 (and the 68 converted ones besides) found ten that broke a rule, each mended at its cause:
    - X belongs to the mana value of a spell: `banned` and `may_cast_for` get it (Void Winnower); the pilot's creature with X takes one less when the greatest X is forbidden. `Rules::multikicker` sits in `cost.x` but is no part of the mana value (`spell_view`): Everflowing Chalice kicked once was a spell for 2, and Spell Snare countered it.
      `plays_free` (Omniscience) takes off the printed cost and leaves what strive and kicks cost; an X is free as 0.
    - `cant_win` is the one place that knows who can't win (Platinum Angel, Abyssal Persecutor); every "wins the game" asks it first.
    - Blood Moon: a printed Mountain has lost its own mana ability as well (`soil`: `own` is nothing for a reddened land), and nothing "enters with" counters under it (`red` in `enter`).
    - `{99}` as an equip cost (`NO_EQUIP`) says there is no equip ability, whatever makes equipping free (The Aetherspark, Bloodthirsty Blade).
    - What aims at a permanent without `targeted` has to ask `shatters` (Phantasmal Image): equip, an Aura that is cast, `Fx::Fix`.
    - Whoever searches somebody else's library: `search_in(who, whose)` with `before_search_in` (Aven Mindcensor), also for `Fx::Move` out of a library.
    - The world rule (`one_world`, `any.worlds`): the newest stays; two that enter at the same moment aren't told apart.
    - The pilot: what exiles itself and comes back for cards from hand (`steps_out`, Nezahal) is for an answer only (`escape`), no play of its own; no commander is sacrificed to a land for one mana; Allosaurus Shepherd's ability before an attack; The Black Gate only if an opponent has the most life.
      Never or hardly ever used, and said so at the card: Scheming Symmetry, Rebuff the Wicked, the abilities of Twinning Staff, Siren Stormtamer and The Water Crystal.
    - Tests: the last part of `src/tests/names.rs`, with both test decks at one table (`mixed`). The 31 decks, 2,000 games in 100 pods against b19e8b2: two differ, both because Spell Snare can't counter a kicked Chalice any more.
  Round 2, names 161 to 345. The first half: 103 of them, 100 by hand and three by the converter, which learned 47 others with them (`src/names2.rs`, a second child module of game.rs that shares `State` in named.rs; entries in common.json, tests in `src/tests/names2.rs`, deck `names2.json`).
    Left for the second half: planeswalkers used twice or in others' turns (The Chain Veil, Oath of Teferi, Teferi, Ichormoon Gauntlet), {Q} and untapping as a cost (Umbral Mantle, Halo Fountain), abilities of others (Drana and Linvala), Food Chain, clones with more
    (Sakashima the Impostor, Imposter Mech, Echoing Deeps, Saheeli, Sarkhan, Likeness Looter), votes, meld, bound mana (Klauth, Karn, Inga and Esika), Virtue of Knowledge, Oko, Grist, Urabrask, both Tinybones, Gonti and the rest.
  - A free spell each turn (`Offer::once`, As Foretold, Darksteel Monolith, One with the Multiverse; without it always: Dracogenesis, Rooftop Storm) is an offer like evoke from a permanent: an action of its own (`OFFERED`), so a person may pay all the same, and two such permanents give two. Which one was used: `named.offered`, by permanent.
    An offer without a `lend` makes nothing sacrifice itself. Not for spells with X, modes or a sacrifice as they are cast (as before).
  - Rooms (`Rules::room`, `a_room` in tools/from_forge.py): the card's own entry is its left half; three entries among the tokens are the right half, both halves and neither. `turn_into` changes the permanent, so it leaves as the card it is. Cast by its right half: `other`, x = 1. One that wasn't cast enters locked (`room_enters`). `Ev::Opened` with 1 or 2 is
    the door, a second one with 3 says that both are open now. 15 Rooms by the converter; those left fail for other parts. Limit: outside the battlefield it has the mana value and colours of its left half only.
  - `Fx::Lasts` (`named.lent`): keywords and +p/+t beyond the turn, for what matches as it resolves; `refresh_names2` puts them on after everything else, `denies` (Archetype of Imagination) takes away last of all. "For as long as you control it" is `until: ever` with the source remembered.
  - Turns in which nobody loses: `Rules::floor` (Angel's Grace: damage stops at 1) and `named.no_loss` (Everybody Lives!: `lose_life` does nothing, and life can't be paid), both with a `Fx::Rule`. `unlosing` looks at such rules as well now. Every new price in life has to ask for `no_loss` where it asks for `fixed`.
  - Mycosynth Lattice (`named.drab`): `view` and `plain_view` say colorless for everything. `Rules::raw` (Frenzied Baloth): whatever prevents combat damage asks for it. A new way to prevent it has to.
  - `named.over` (`oppexcess`): excess damage by whose creature it was dealt to; `excess` adds up both sides of a fight.
  - Hellkite Courser: `call_out` without tax, `named.called` sends it home as the end step begins.
  - Mended: `Fx::Split` read a position in the list as the number (a pilot's first of two targets got one damage less; Shatterskull Smashing). A lent trigger with `once` triggered every time (nobody had one before Dionus). A permanent among the tokens whose rules are in `named` switched them on at every table: such tokens are left out like those in `leaders` now,
    and count for the decks whose cards name them (before this 376 of 1,400 games of the 31 decks were other games).
  - The later chapters of a converted Saga count for its `value` (forge_worth.py, 81 entries; a guess): There and Back Again was cast in 3 of 55 games in which it was seen.
  - Limits: the Sword of Wealth and Power's promise, Thunderclap Drake's and those of other cards (`echo_value`) count only while the player holds an instant or sorcery that can be paid for; Grafted Exoskeleton is never moved by the pilot; Bubbling Muck waits for three Swamps and isn't tied to what its mana buys;
    Eldritch Immunity and Kozilek's Command need {C}, which few decks of the trial had.
  - Checked: 1,400 games of the 31 decks in 70 pods, the same as at a41f7c6; 360 games of 60 random pods with some 40 of the 150 new cards in each deck, no crash, the longest under 4 seconds, 24 more of the test deck, eight from a seat with random answers. The converted ones weren't played against Forge. What the cards win isn't measured; the values are guesses.
