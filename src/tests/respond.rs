//! A person's answers at instant speed.
use super::*;
use crate::human::*;

/// Player 0 is a person who has made these moves; it is player 1's turn unless `mine`.
fn seat(t: &mut T, moves: &[Move], mine: bool) {
    (t.0.log, t.0.snaps) = (Some(vec![]), Some(vec![]));
    for q in &mut t.0.pl { q.hand.clear() }
    if !mine { t.0.active = 1 }
    t.0.human = Some(Box::new(Human::new(0, moves.to_vec())));
}
fn ask(t: &T) -> (When, String, Vec<Choice>, usize) {
    match t.0.human.as_ref().unwrap().ask.clone() { Some(Ask::Act { when, title, choices, hint, .. }) => (when, title, choices, hint), a => panic!("{a:?}") }
}
fn quiet(t: &T) -> bool { !t.0.halted() && !t.0.over }
fn theirs(t: &mut T, name: &str, x: i32) {
    t.hand(1, name);
    let a = Action::Cast(From::Hand(t.0.pl[1].hand.len() - 1), x);
    assert!(t.0.legal(1, a), "not castable");
    t.0.act(1, a);
}

#[test]
fn a_counterspell_by_hand() {
    let play = |lands: usize, moves: &[Move]| {
        let mut t = T::of("sai");
        t.put(0, "Island", lands);
        t.put(1, "Mountain", 8);
        seat(&mut t, moves, false);
        t.hand(0, "Counterspell");
        t.hand(0, "Negate");
        theirs(&mut t, "Dragonlord's Servant", 0);
        t
    };
    let t = play(2, &[]);
    let (when, title, choices, hint) = ask(&t);
    // Negate doesn't counter a creature; the pilot takes what it gets
    assert_eq!((when, title.as_str(), choices.len(), hint), (When::Respond, "P2 lathliss casts Dragonlord's Servant", 2, 1));
    let t = play(2, &[Move::Act(1)]);
    assert!(quiet(&t) && t.n(1, "Dragonlord's Servant") == 0 && t.0.pl[0].hand.len() == 1);
    let t = play(2, &[Move::Act(0)]);
    assert!(quiet(&t) && t.n(1, "Dragonlord's Servant") == 1 && t.0.pl[0].hand.len() == 2);
    // nothing to pay with: no question
    assert!(quiet(&play(1, &[])));
}
#[test]
fn a_counterspell_is_countered_back() {
    let play = |moves: &[Move]| {
        let mut t = T::of("sai");
        t.put(0, "Island", 8);
        t.put(1, "Island", 2);
        seat(&mut t, moves, true);
        t.hand(1, "Counterspell");
        t.hand(0, "Sai, Master Thopterist");
        t.hand(0, "Negate");
        t.cast(0);
        t
    };
    let (_, title, choices, _) = ask(&play(&[]));
    assert_eq!((title.as_str(), choices.len()), ("P2 lathliss casts Counterspell on your Sai, Master Thopterist", 2));
    assert_eq!(play(&[Move::Act(1)]).n(0, "Sai, Master Thopterist"), 1);
    assert_eq!(play(&[Move::Act(0)]).n(0, "Sai, Master Thopterist"), 0);
}
#[test]
fn saved_from_removal() {
    let play = |forests: usize, moves: &[Move]| {
        let mut t = T::of("ghalta");
        t.put(0, "Forest", forests);
        t.put(0, "Ghalta, Primal Hunger", 1);
        t.put(0, "Llanowar Elves", 1);
        t.put(1, "Swamp", 4);
        seat(&mut t, moves, false);
        t.hand(0, "Tamiyo's Safekeeping");
        for m in &mut t.0.bf { if m.ctrl == 0 && m.types & LAND == 0 { m.tapped = true } }
        theirs(&mut t, "Go for the Throat", 0);
        t
    };
    let t = play(1, &[]);
    let (when, title, choices, hint) = ask(&t);
    assert_eq!((when, title.as_str(), choices.len(), hint), (When::Respond, "P2 lathliss's Go for the Throat would destroy Ghalta, Primal Hunger", 2, 1));
    assert!(choices[1].to != 0);
    assert_eq!(play(1, &[Move::Act(1)]).n(0, "Ghalta, Primal Hunger"), 1);
    let t = play(1, &[Move::Act(0)]);
    assert!(quiet(&t) && t.n(0, "Ghalta, Primal Hunger") == 0 && t.0.pl[0].hand.len() == 1);
    assert!(quiet(&play(0, &[])));
}
#[test]
fn passing_until_something_aims_at_me() {
    let play = |pause: Pause, moves: &[Move]| {
        let mut t = T::of("ghalta");
        t.put(0, "Forest", 1);
        t.put(0, "Ghalta, Primal Hunger", 1);
        t.put(1, "Swamp", 4);
        seat(&mut t, moves, false);
        t.0.human.as_mut().unwrap().skip = Some((pause, t.0.turn));
        t.hand(0, "Tamiyo's Safekeeping");
        theirs(&mut t, "Go for the Throat", 0);
        t
    };
    for p in [Pause::Turn, Pause::Mine] { assert_eq!(ask(&play(p, &[])).0, When::Respond) }
    let t = play(Pause::All, &[]);
    assert!(quiet(&t) && t.n(0, "Ghalta, Primal Hunger") == 0);
    // passed as the answer to such a question: not even that any more this turn
    let mut t = play(Pause::Turn, &[Move::Pass(Pause::Turn)]);
    assert!(quiet(&t) && t.0.deaf(0));
    t.0.turn += 1;
    assert!(!t.0.deaf(0) && !t.0.skips(0));
}
#[test]
fn a_spell_that_aims_at_nobody_of_mine_waits_while_i_pass() {
    let play = |skip: Option<Pause>| {
        let mut t = T::of("sai");
        t.put(0, "Island", 3);
        t.put(2, "Scourge of Valkas", 1);
        t.put(1, "Swamp", 4);
        seat(&mut t, &[], false);
        t.0.human.as_mut().unwrap().skip = skip.map(|p| (p, t.0.turn));
        t.hand(0, "Counterspell");
        theirs(&mut t, "Go for the Throat", 0);
        t
    };
    assert_eq!(ask(&play(None)).1, "P2 lathliss casts Go for the Throat on P3 lathliss's Scourge of Valkas");
    assert!(quiet(&play(Some(Pause::Mine))));
}
#[test]
fn something_out_of_a_sweeper() {
    let play = |moves: &[Move]| {
        let mut t = T::of("brago");
        t.put(0, "Plains", 1);
        t.put(0, "Island", 2);
        t.put(0, "Peregrine Drake", 1);
        t.put(0, "Venser, Shaper Savant", 1);
        t.put(1, "Plains", 4);
        seat(&mut t, moves, false);
        t.hand(0, "Eerie Interlude");
        theirs(&mut t, "Day of Judgment", 0);
        t
    };
    let t = play(&[]);
    let (_, title, choices, hint) = ask(&t);
    assert_eq!((choices.len(), hint), (2, 1));
    assert_eq!(title, "P2 lathliss's Day of Judgment would destroy Peregrine Drake and Venser, Shaper Savant");
    let t = play(&[Move::Act(1)]);
    assert!(quiet(&t) && t.0.pl[0].gy.len() == 1);
    let t = play(&[Move::Act(0)]);
    assert!(quiet(&t) && t.0.pl[0].gy.len() == 2 && t.0.pl[0].hand.len() == 1);
}
#[test]
fn damage_to_everything_is_a_sweeper_too() {
    let play = |moves: &[Move]| {
        let mut t = T::of("gisa");
        t.put(0, "Carrion Feeder", 1);
        t.put(0, "Cryptbreaker", 1);
        t.put(1, "Mountain", 9);
        seat(&mut t, moves, false);
        theirs(&mut t, "Blasphemous Act", 0);
        t
    };
    let t = play(&[]);
    assert!(ask(&t).2.len() > 1);
    let t = play(&[Move::Act(0)]);
    assert!(quiet(&t) && t.n(0, "Carrion Feeder") == 0);
}
#[test]
fn a_combo_answered() {
    let play = |moves: &[Move], swamps: usize| {
        // Sanguine Bond and the like: whatever the table's first combo with creatures needs
        let mut t = T::of("gisa");
        t.put(0, "Swamp", swamps);
        let a = t.put(1, "Dragonlord's Servant", 1);
        let b = t.put(1, "Scourge of Valkas", 1);
        seat(&mut t, moves, false);
        t.hand(0, "Go for the Throat");
        let broken = t.0.broken(1, &[a, b]);
        let again = !t.0.over && t.0.broken(1, &[a, b]);
        (t, broken, again)
    };
    let (t, ..) = play(&[], 2);
    let (_, title, choices, hint) = ask(&t);
    assert_eq!((title.as_str(), choices.len(), hint), ("P2 lathliss goes for a combo with Dragonlord's Servant and Scourge of Valkas", 2, 1));
    // the spell, then which piece
    let (t, broken, _) = play(&[Move::Act(1), Move::Pick(vec![1])], 2);
    assert!(broken && t.n(1, "Scourge of Valkas") == 0 && t.n(1, "Dragonlord's Servant") == 1);
    // a no counts for the turn
    let (t, broken, again) = play(&[Move::Act(0)], 2);
    assert!(!broken && !again && quiet(&t));
    assert!(quiet(&play(&[], 1).0));
}
#[test]
fn instants_in_combat() {
    let play = |to: u8, block: bool, moves: &[Move]| {
        let mut t = T::of("gisa");
        t.put(0, "Swamp", 2);
        t.put(1, "Scourge of Valkas", 1);
        if block { t.put(0, "Undead Butler", 1); }
        let a = t.put(1, "Dragonlord's Servant", 1);
        seat(&mut t, moves, false);
        t.hand(0, "Go for the Throat");
        t.hit(&[(a, to)]);
        t
    };
    let (when, title, ..) = ask(&play(0, true, &[]));
    assert_eq!((when, title.as_str()), (When::Tricks, "P2 lathliss attacks you, before blocks"));
    // not now; no block; after blocks
    let t = play(0, true, &[Move::Act(0), Move::Block(vec![])]);
    assert_eq!(ask(&t).1, "P2 lathliss attacks you, after blocks");
    let t = play(0, true, &[Move::Act(0), Move::Block(vec![]), Move::Act(1), Move::Pick(vec![1])]);
    assert!(quiet(&t) && t.n(1, "Dragonlord's Servant") == 0 && t.life(0) == 40);
    let t = play(0, true, &[Move::Pass(Pause::Turn), Move::Block(vec![])]);
    assert!(quiet(&t) && t.life(0) == 39);
    // somebody else's fight: once, after blocks
    let t = play(2, false, &[]);
    assert_eq!(ask(&t).1, "P2 lathliss attacks P3 lathliss, after blocks");
    assert!(quiet(&play(2, false, &[Move::Act(0)])));
}
#[test]
fn a_pump_is_offered_after_blocks_only() {
    let play = |moves: &[Move]| {
        let mut t = T::of("alexios");
        t.put(0, "Mountain", 3);
        let a = t.put(0, "Dragonlord's Servant", 1);
        seat(&mut t, moves, true);
        t.hand(0, "Temur Battle Rage");
        t.hit(&[(a, 1)]);
        t
    };
    assert_eq!(ask(&play(&[])).1, "Your attack, after blocks");
    assert_eq!(play(&[Move::Act(1)]).life(1), 38);
    assert_eq!(play(&[Move::Act(0)]).life(1), 39);
}
#[test]
fn at_the_end_of_their_turn() {
    let play = |active: u8, moves: &[Move]| {
        let mut t = T::of("gisa");
        t.put(0, "Swamp", 2);
        t.put(1, "Scourge of Valkas", 1);
        seat(&mut t, moves, false);
        t.0.active = active;
        t.hand(0, "Go for the Throat");
        t.0.end_turn();
        t
    };
    let (when, title, choices, hint) = ask(&play(1, &[]));
    assert_eq!((when, title.as_str(), choices.len(), hint), (When::End, "The end of P2 lathliss's turn", 2, 1));
    assert_eq!(play(2, &[Move::Act(0)]).n(1, "Scourge of Valkas"), 1);
    assert_eq!(play(2, &[Move::Act(1)]).n(1, "Scourge of Valkas"), 0);
    assert!(quiet(&play(3, &[Move::Pass(Pause::Mine)])));
    // one's own turn has the second main phase for it
    assert!(quiet(&play(0, &[])));
}
// ---- what the pilot has learnt since, and a person is asked about
const PAWS: &str = "Light-Paws, Emperor's Voice";
fn stack(t: &mut T, names: &[&str]) { t.0.pl[0].library = names.iter().rev().map(|n| t.c(n)).collect() }
fn picks(t: &T) -> (String, Vec<String>, Vec<usize>, usize) {
    match t.0.human.as_ref().unwrap().ask.clone() {
        Some(Ask::Pick { title, options, hint, min, .. }) => (title, options.iter().map(|o| o.card.map_or(o.text.clone().unwrap_or_default(), |c| db().cards[c as usize].name.clone())).collect(), hint, min),
        a => panic!("{a:?}"),
    }
}
#[test]
fn a_flash_aura_that_finds_the_answer_is_offered() {
    let play = |moves: &[Move]| {
        let mut t = T::of("lightpaws");
        let l = t.put(0, PAWS, 1);
        t.put(0, "Snow-Covered Plains", 2);
        stack(&mut t, &["Snow-Covered Plains", "All That Glitters", "Mask of Law and Grace", "Snow-Covered Plains", "Snow-Covered Plains"]);
        t.put(1, "Mountain", 1);
        seat(&mut t, moves, false);
        t.hand(0, "Feather of Flight");
        theirs(&mut t, "Lightning Bolt", 0);
        (t, l)
    };
    let (t, _) = play(&[]);
    let (when, title, choices, hint) = ask(&t);
    assert_eq!((when, choices.len(), hint), (When::Respond, 2, 1), "{title} {choices:?}");
    assert_eq!(t.0.def(choices[1].card.unwrap()).name, "Feather of Flight");
    // the whole library that fits is shown, with the one that stops a red spell as the hint, and she may find nothing
    let (t, _) = play(&[Move::Act(1)]);
    let (_, options, hint, _) = picks(&t);
    assert!(options.contains(&"All That Glitters".to_string()) && options.last().unwrap() == "None", "{options:?}");
    assert_eq!(options[hint[0]], "Mask of Law and Grace");
    let at = |n: &str| options.iter().position(|o| o == n).unwrap();
    let (t, l) = play(&[Move::Act(1), Move::Pick(vec![at("Mask of Law and Grace")])]);
    assert!(quiet(&t) && t.0.idx(l).is_some() && t.n(0, "Mask of Law and Grace") == 1);
    let (t, l) = play(&[Move::Act(1), Move::Pick(vec![at("None")])]);
    assert!(quiet(&t) && t.0.idx(l).is_none(), "nobody found it for the person");
    let (t, l) = play(&[Move::Act(0)]);
    assert!(quiet(&t) && t.0.idx(l).is_none() && t.0.pl[0].hand.len() == 1);
}
#[test]
fn counters_and_edicts_for_everybody_are_asked_about() {
    for (card, x, how) in [("Black Sun's Zenith", 3, "is aimed at"), ("Blasphemous Edict", 0, "would make you sacrifice")] {
        let play = |moves: &[Move]| {
            let mut t = T::of("wort");
            t.put(0, "Goblin Bombardment", 1);
            t.put(0, "Goblin 1/1", 1);
            t.put(1, "Swamp", 12);
            seat(&mut t, moves, false);
            theirs(&mut t, card, x);
            t
        };
        let t = play(&[]);
        let (_, title, choices, _) = ask(&t);
        assert!(title.contains(how) && choices.len() == 2, "{title} {choices:?}");
        // once only, and a no is a no
        let t = play(&[Move::Act(0)]);
        assert_eq!((quiet(&t), t.n(0, "Goblin 1/1"), t.0.pl.iter().map(|q| q.life).sum::<i32>()), (true, 0, 160), "{card}");
    }
}
#[test]
fn shigeki_with_haste_step_by_step() {
    let mut t = T::of("shigeki");
    t.put(0, "Forest", 8);
    t.put(0, "Lightning Greaves", 1);
    stack(&mut t, &["Birds of Paradise"; 40]);
    seat(&mut t, &[], true);
    t.0.pl[0].cmd_zone = true;
    t.0.phase = Phase::Main2;
    assert!(t.0.actions(0, false).contains(&Action::Swift));
    t.0.main_phase();
    // the pilot does it in one go; the person is shown the first step
    let (_, _, choices, hint) = ask(&t);
    assert!(choices.iter().all(|c| !c.how.contains("with haste")), "{choices:?}");
    assert_eq!((choices[hint].kind, choices[hint].card), ("cast", Some(t.0.deck(0).commander)));
}
/// `cargo test --profile quick how_many_questions -- --ignored --nocapture`: questions a game and a round without ever passing for longer, by the
/// hints and by somebody who only plays lands and never uses an instant (the most there can be).
#[test]
#[ignore]
fn how_many_questions() {
    let n: u64 = std::env::var("GAMES").ok().and_then(|x| x.parse().ok()).unwrap_or(24);
    for deck in ["hermes", "zaffai", "brago", "gornog", "gisa", "lightpaws", "shigeki"] { for auto in [Auto::Hints, Auto::Holds] {
        let (mut by, mut turns) = (std::collections::BTreeMap::<&str, usize>::new(), 0);
        for seed in 0..n {
            let mut pod = vec!["giada", "sidisi", "ghalta"];
            pod.insert(seed as usize % 4, deck);
            let decks: Vec<usize> = pod.iter().map(|s| db().decks.iter().position(|d| d.slug == *s).unwrap()).collect();
            let mut g = Game::new(db(), set(), &decks, seed);
            let (log, p) = (vec![], seed as usize % 4);
            (g.log, g.snaps) = (Some(log), Some(vec![]));
            let mut h = Human::new(p as u8, vec![]);
            h.auto = Some((auto.clone(), vec![]));
            g.human = Some(Box::new(h));
            g.mulligans();
            g.play();
            turns += if g.pl[p].alive { g.turn } else { g.pl[p].out_turn };
            for a in g.human.unwrap().auto.unwrap().1 {
                *by.entry(match &a {
                    Ask::Act { when: When::Respond, title, .. } => if title.contains(" casts ") || title.starts_with("You cast") { "respond: spell" } else if title.contains("combo") { "respond: combo" } else { "respond: mine" },
                    Ask::Act { when: When::Tricks, title, .. } => if title.contains("before") { "tricks before" } else { "tricks after" },
                    Ask::Act { when: When::End, .. } => "end", Ask::Act { .. } => "main", Ask::Pick { .. } => "pick", Ask::Attack { .. } => "attack", Ask::Block { .. } => "block", _ => "?",
                }).or_default() += 1;
            }
        }
        let (all, rounds) = (by.values().sum::<usize>() as f32, turns as f32 / 4.0);
        let instant: usize = by.iter().filter(|x| x.0.starts_with("respond") || x.0.starts_with("tricks") || *x.0 == "end").map(|x| x.1).sum();
        println!("{deck}{}: {:.0} questions a game, {:.1} a round; at instant speed {:.0} and {:.1} ({:.1} rounds)", if let Auto::Hints = auto { "" } else { " holding everything" }, all / n as f32, all / rounds, instant as f32 / n as f32, instant as f32 / rounds, rounds / n as f32);
        println!("    a round: {}", by.iter().map(|(k, v)| format!("{k} {:.2}", *v as f32 / rounds)).collect::<Vec<_>>().join(", "));
    } }
}
