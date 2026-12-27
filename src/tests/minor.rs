//! Small repairs from the last check before a release.
use super::*;
use crate::human::*;

/// A position in the main phase of player 0 (this deck), with a library for everybody.
fn at(deck: &str, lands: &[&str]) -> T {
    let mut t = T::of(deck);
    for l in lands { t.put(0, l, 1); }
    for q in 0..4 { t.0.pl[q].library = vec![t.c("Mountain"); 30] }
    t
}

// ---- Abyssal Persecutor in the wrong hands
#[test]
fn removal_from_hand_gets_rid_of_the_persecutor_that_keeps_the_others_alive() {
    for (deck, land, card) in [("gisa", "Swamp", "Go for the Throat"), ("brago", "Plains", "Swords to Plowshares"), ("magar", "Blood Crypt", "Terminate")] {
        let mut t = at(deck, &[land; 4]);
        t.put(0, "Abyssal Persecutor", 1);
        for q in 1..4 { t.0.pl[q].life = -1 }
        t.hand(0, card);
        t.0.main_phase();
        t.0.finish_turn();
        assert!(t.0.over && t.0.pl[0].alive, "{card}");
    }
}

// ---- a sacrifice in response to every theft
#[test]
fn whoever_loses_a_creature_for_good_uses_it_first() {
    // (for a Stormdrake in return a Regisaur is let go: 3/2 flying for what is lost in any case; Ghalta isn't)
    for (card, prey) in [("Volatile Stormdrake", "Ghalta, Primal Hunger"), ("Wrong Turn", "Rotting Regisaur"), ("Modify Memory", "Rotting Regisaur"), ("Hostage Taker", "Rotting Regisaur")] {
        let mut t = at("irenicus", &["Watery Grave"; 10]);
        t.put(0, "Hasran Ogress", 1);
        let id = t.put(1, prey, 1);
        t.put(1, "Goblin Bombardment", 1);
        t.hand(0, card);
        t.0.log = Some(vec![]);
        t.cast(0);
        t.0.settle();
        assert!(t.0.idx(id).is_none() && t.0.pl[1].gy.contains(&t.c(prey)), "{card}: {:#?}", t.0.log);
    }
}

#[test]
fn who_has_to_give_a_creature_back_uses_it_first() {
    // Coveted Falcon's attack and Homeward Path: the owner gets it back
    for falcon in [true, false] {
        let mut t = at("irenicus", &[]);
        let id = t.put(0, "Rotting Regisaur", 1);
        let i = t.0.idx(id).unwrap();
        t.0.take_control(i, 1);
        t.put(1, "Goblin Bombardment", 1);
        t.0.log = Some(vec![]);
        let by = t.put(0, if falcon { "Coveted Falcon" } else { "Homeward Path" }, 1);
        if falcon { t.hit(&[(by, 2)]) } else { t.0.act(0, Action::Ability(by, 0, 0)) }
        assert!(t.0.idx(id).is_none(), "{falcon}: {:#?}", t.0.log);
    }
}

// ---- the words of the log
#[test]
fn the_log_has_no_words_of_the_engine() {
    let mut t = at("lightpaws", &["Plains"; 3]);
    t.put(0, "Light-Paws, Emperor's Voice", 1);
    t.put(1, "Dragonlord's Servant", 1);
    t.hand(0, "Chains of Custody");
    t.0.log = Some(vec![]);
    let a = t.0.actions(0, false).into_iter().find(|a| a.cast().is_some()).unwrap();
    t.0.act(0, a);
    let log = t.0.log.take().unwrap();
    assert!(log.iter().any(|l| l == "    Exile Dragonlord's Servant (P2 lathliss) until Chains of Custody leaves"), "{log:#?}");
}

// ---- Loki, just cast, and one haste spell
#[test]
fn loki_takes_the_big_creature_rather_than_run_himself() {
    for prey in ["Rotting Regisaur", "Lathliss, Dragon Queen", "Goldspan Dragon"] {
        let mut t = at("loki", &["Mountain"]);
        let id = t.put(0, "Loki, God of Lies", 1);
        let i = t.0.idx(id).unwrap();
        t.0.bf[i].sick = true;
        t.put(1, prey, 1);
        t.hand(0, "Crimson Wisps");
        t.0.log = Some(vec![]);
        t.0.main_phase();
        t.0.finish_turn();
        assert!(t.0.log.as_ref().unwrap().iter().any(|l| l.contains("takes") && l.contains(prey)), "{prey}");
    }
}

// ---- a land that wears out
#[test]
fn a_land_with_depletion_counters_pays_last() {
    // four other mana: two Equipment, and the Needle keeps its last counter (it paid first, so that every play looked worse than none)
    let mut t = at("alexios", &["Mountain"; 4]);
    let needle = t.put(0, "Sandstone Needle", 1);
    let i = t.0.idx(needle).unwrap();
    t.0.bf[i].charge = 1;
    t.0.pl[0].tax = 4;
    t.0.pl[0].land_drops = 0;
    for c in ["Brotherhood Regalia", "Tome of Legends", "Sword of the Animist", "Trailblazer's Boots", "Return the Favor"] { t.hand(0, c) }
    t.0.phase = Phase::Main2;
    t.0.main_phase();
    assert_eq!(t.0.pl[0].hand.len(), 3);
    assert!(t.0.idx(needle).is_some_and(|i| !t.0.bf[i].tapped && t.0.bf[i].charge == 1));
}
#[test]
fn but_it_does_pay_when_it_is_needed() {
    let mut t = at("alexios", &["Mountain"; 2]);
    let needle = t.put(0, "Sandstone Needle", 1);
    let i = t.0.idx(needle).unwrap();
    t.0.bf[i].charge = 1;
    assert_eq!(t.0.mana_available(0), 4);
    t.hand(0, "Bedlam");
    t.cast(0);
    assert!(t.n(0, "Bedlam") == 1 && t.0.idx(needle).is_none());
}

// ---- split second
#[test]
fn nobody_sacrifices_in_response_under_split_second() {
    for (card, kept) in [("Siege Smash", true), ("Expedite", false)] {
        let mut t = at("loki", &[]);
        t.put(1, "Loki, God of Lies", 1);
        t.put(1, "Mountain", 3);
        t.put(0, "Goblin Bombardment", 1);
        let id = t.put(0, "Llanowar Elves", 1);
        t.hand(1, card);
        // (one point of damage is worth the Elves)
        t.0.pl[1].life = 1;
        t.0.active = 1;
        let a = t.0.actions(1, false).into_iter().find(|a| matches!(*a, Action::At(_, _, x) if x == id)).unwrap();
        t.0.act(1, a);
        assert_eq!(t.0.idx(id).is_some(), kept, "{card}");
    }
}

// ---- one's own Persecutor or a deadly threat
/// The first player, with a Persecutor of their own and a removal spell, against somebody without life and somebody with Ghalta.
fn mercy(life: i32, threat: bool, dead: std::ops::Range<usize>) -> T {
    let mut t = at("gisa", &["Swamp"; 2]);
    t.put(0, "Abyssal Persecutor", 1);
    if threat { t.put(2, "Ghalta, Primal Hunger", 1); }
    t.0.pl[0].life = life;
    for q in dead { t.0.pl[q].life = -1 }
    t.hand(0, "Go for the Throat");
    t
}
#[test]
fn a_deadly_threat_goes_before_the_own_persecutor() {
    for life in [6, 10] {
        let mut t = mercy(life, true, 1..2);
        t.0.main_phase();
        t.0.finish_turn();
        assert!(t.n(0, "Abyssal Persecutor") == 1 && t.n(2, "Ghalta, Primal Hunger") == 0, "{life}");
    }
    // it wins at once, or nobody threatens anything: the Persecutor
    let mut t = mercy(6, true, 1..4);
    t.0.main_phase();
    t.0.finish_turn();
    assert!(t.0.over && t.0.pl[0].alive);
    let mut t = mercy(40, false, 1..2);
    t.put(2, "Dragonlord's Servant", 1);
    t.0.main_phase();
    t.0.finish_turn();
    assert!(!t.0.pl[1].alive && t.n(2, "Dragonlord's Servant") == 1);
}
#[test]
fn and_so_says_the_hint() {
    for (dead, want) in [(1..2, "Ghalta, Primal Hunger"), (1..4, "Abyssal Persecutor")] {
        let mut t = mercy(6, true, dead);
        seat::seated(&mut t, &[]);
        t.cast(0);
        let Some(Ask::Pick { options, hint, .. }) = t.0.human.as_ref().unwrap().ask.clone() else { panic!() };
        assert_eq!(options[hint[0]].card, Some(t.c(want)));
    }
}

// ---- one question about one theft
/// Player 1's play against a person who says no to everything: what was asked.
fn asked(deck: &str, set: impl Fn(&mut T), play: impl Fn(&mut T)) -> (T, Vec<String>) {
    let mut t = at(deck, &[]);
    set(&mut t);
    for q in &mut t.0.pl { q.hand.clear() }
    (t.0.log, t.0.snaps, t.0.active) = (Some(vec![]), Some(vec![]), 1);
    let mut h = Human::new(0, vec![]);
    h.auto = Some((Auto::Holds, vec![]));
    t.0.human = Some(Box::new(h));
    play(&mut t);
    t.0.settle();
    let v = t.0.human.as_ref().unwrap().auto.as_ref().unwrap().1.iter().filter_map(|a| if let Ask::Act { title, .. } = a { Some(title.clone()) } else { None }).collect();
    (t, v)
}
#[test]
fn an_opponents_loki_asks_once_whatever_the_spell() {
    for (card, asks) in [("Unsummon", 1), ("Expedite", 1), ("Siege Smash", 0)] {
        let (t, v) = asked("loki", |t| {
            t.put(1, "Loki, God of Lies", 1);
            t.put(1, "Mountain", 2);
            t.put(1, "Island", 1);
            t.put(0, "Rotting Regisaur", 1);
            t.put(0, "Spawning Pit", 1);
        }, |t| {
            t.hand(1, card);
            let id = t.0.bf.iter().find(|m| m.card == t.c("Rotting Regisaur")).unwrap().id;
            let a = t.0.actions(1, false).into_iter().find(|a| matches!(*a, Action::At(_, _, x) if x == id)).or_else(|| t.0.actions(1, false).into_iter().find(|a| a.cast().is_some())).unwrap();
            t.0.act(1, a);
        });
        assert!(t.0.log.as_ref().unwrap().iter().any(|l| l.contains("takes Rotting Regisaur")), "{card}: {:#?}", t.0.log);
        assert_eq!(v.len(), asks, "{card}: {v:?}");
        assert!(v.iter().all(|s| s == "P2 lathliss's Loki, God of Lies would take Rotting Regisaur for the turn"), "{v:?}");
    }
}
#[test]
fn an_exchange_and_a_theft_ask_once() {
    let set = |t: &mut T| {
        t.put(1, "Watery Grave", 5);
        t.put(1, "Mountain", 3);
        t.put(1, "Hasran Ogress", 1);
        t.put(0, "Rotting Regisaur", 1);
        t.put(0, "Goblin Bombardment", 1);
    };
    for card in ["Modify Memory", "Loki's Scepter", "Wrong Turn", "Volatile Stormdrake", "Hostage Taker"] {
        let (t, v) = asked("irenicus", set, |t| { t.hand(1, card); let a = t.0.actions(1, false).into_iter().find(|a| a.cast().is_some()).unwrap(); t.0.act(1, a) });
        assert_eq!(v.len(), 1, "{card}: {v:?} {:#?}", t.0.log);
    }
}

// ---- split second
#[test]
fn no_trigger_is_copied_under_split_second() {
    for person in [false, true] {
        for (card, copied) in [("Siege Smash", false), ("Expedite", true)] {
            let mut t = at("loki", &["Mountain"; 5]);
            t.put(0, "Storm-Kiln Artist", 1);
            let id = t.put(0, "Llanowar Elves", 1);
            t.put(0, "Strionic Resonator", 1);
            t.hand(0, card);
            // (a person says yes to whatever is suggested)
            let mut h = Human::new(if person { 0 } else { 1 }, vec![]);
            h.auto = Some((Auto::Hints, vec![]));
            t.0.human = Some(Box::new(h));
            t.0.log = Some(vec![]);
            let k = t.0.idx(id).unwrap();
            t.0.bf[k].sick = false;
            let a = t.0.actions(0, false).into_iter().find(|a| matches!(*a, Action::At(_, _, x) if x == id)).or_else(|| t.0.actions(0, false).into_iter().find(|a| a.cast().is_some())).unwrap();
            t.0.act(0, a);
            assert_eq!(t.0.log.as_ref().unwrap().iter().any(|l| l.contains("copies the trigger")), copied, "{person} {card}: {:#?}", t.0.log);
        }
    }
}

// ---- what a spell does to its own target, in words
#[test]
fn the_question_says_where_it_goes() {
    for (card, prey, says) in [
        ("Chaos Warp", "Llanowar Elves", "shuffle Llanowar Elves into your library"),
        ("Unsummon", "Llanowar Elves", "return Llanowar Elves to your hand"),
        ("Go for the Throat", "Llanowar Elves", "kill Llanowar Elves"),
        ("Condemn", "Llanowar Elves", "put Llanowar Elves on the bottom of your library"),
        ("Swords to Plowshares", "Llanowar Elves", "exile Llanowar Elves"),
        ("Swords to Plowshares", "Loki, God of Lies", "send Loki, God of Lies to the command zone"),
        ("Reweave", "Llanowar Elves", "make you sacrifice Llanowar Elves"),
        ("Ephemerate", "Llanowar Elves", "exile Llanowar Elves and return it"),
    ] {
        let mut t = at("loki", &["Mountain"; 3]);
        t.put(0, "Loki, God of Lies", 1);
        let id = if prey.starts_with("Loki") { t.0.bf.last().unwrap().id } else { t.put(0, prey, 1) };
        t.put(0, "Spawning Pit", 1);
        if card == "Condemn" { let i = t.0.idx(id).unwrap(); t.0.bf[i].attacking = Some(1) }
        t.0.pl[0].cmd_zone = false;
        let c = t.c(card);
        seat::seated(&mut t, &[]);
        // (as it is about to resolve)
        t.0.stack.push(OnStack { card: c, ctrl: 0, x: 0, mv: 1, target: Some(id), warned: false });
        t.0.own_window(0, false, true, true);
        let Some(Ask::Act { title, .. }) = t.0.human.as_ref().unwrap().ask.clone() else { panic!("{card}: nothing asked") };
        assert_eq!(title, format!("Your {card} will {says}: respond first?"));
    }
}

#[test]
fn a_chaos_warp_on_ones_own_with_loki() {
    let play = |moves: &[Move]| {
        let mut t = at("loki", &["Mountain"; 3]);
        t.put(0, "Loki, God of Lies", 1);
        t.put(0, "Llanowar Elves", 1);
        t.put(0, "Spawning Pit", 1);
        t.put(1, "Mountain", 1);
        seat::seated(&mut t, moves);
        t.hand(0, "Chaos Warp");
        t.cast(0);
        t
    };
    // (its target is asked for as it is cast)
    let t = play(&[]);
    let Some(Ask::Pick { options, .. }) = t.0.human.as_ref().unwrap().ask.clone() else { panic!() };
    let own = options.iter().position(|o| o.card == Some(t.c("Llanowar Elves"))).unwrap();
    let t = play(&[Move::Pick(vec![own])]);
    let Some(Ask::Act { title, .. }) = t.0.human.as_ref().unwrap().ask.clone() else { panic!() };
    assert_eq!(title, "Your Chaos Warp will shuffle Llanowar Elves into your library: respond first?");
}

// ---- who has to attack
#[test]
fn a_creature_that_attacks_only_alone_can_stand_in_for_the_others() {
    // goaded twice: more to fulfil than the other's one; once each: either of them; not at all: the other
    for (a, b, n) in [(6u8, 2u8, 1), (2, 2, 0), (0, 2, 2)] {
        let mut t = at("alexios", &[]);
        let one = t.put(0, "Llanowar Elves", 1);
        let two = t.put(0, "Lathliss, Dragon Queen", 1);
        t.put(0, "Errantry", 1);
        let e = t.0.bf.iter().position(|m| m.card == t.c("Errantry"));
        if let Some(e) = e { t.0.bf[e].attached = one }
        for (id, by) in [(one, a), (two, b)] { let i = t.0.idx(id).unwrap(); t.0.bf[i].goaded = by }
        t.0.refresh();
        seat::seated(&mut t, &[]);
        t.0.phase = Phase::Combat;
        t.0.combats(None);
        let ask = t.0.human.as_ref().unwrap().ask.clone().unwrap();
        seat::sound(&ask);
        let Ask::Attack { must, alone, .. } = &ask else { panic!("{ask:?}") };
        assert_eq!((alone, must), (&vec![one], &match n { 1 => vec![one], 2 => vec![two], _ => vec![] }), "{ask:?}");
    }
}

// ---- face down with somebody else's text
#[test]
fn a_cyberman_with_exchanged_words() {
    let mut t = at("irenicus", &["Watery Grave"; 3]);
    let v = t.put(0, "Phyrexian Vatmother", 1);
    let r = t.put(1, "Rotting Regisaur", 1);
    t.hand(0, "Exchange of Words");
    t.cast(0);
    t.0.settle();
    let subs = |t: &T, id: u32| t.0.bf[t.0.idx(id).unwrap()].subs;
    let was = (subs(&t, v), subs(&t, r));
    // its creature types are its own, on the next turn too (they were the other one's then)
    t.0.phase = Phase::Main2;
    t.0.finish_turn();
    assert_eq!((subs(&t, v), subs(&t, r)), was);
    // face down: a 2/2 artifact creature, whatever it was, and the text it was given stays
    let new = t.c("Cyberman 2/2");
    let i = t.0.idx(v).unwrap();
    t.0.turn_into(i, new);
    for _ in 0..2 {
        t.0.refresh();
        let m = &t.0.bf[t.0.idx(v).unwrap()];
        assert_eq!((m.types, t.pt(v), t.0.looks(m), m.card), (ARTIFACT | CREATURE, (2, 2), new, t.c("Rotting Regisaur")));
        for m in &mut t.0.bf { m.csub = m.csub_after; Game::own_type(m) }
    }
    // without the enchantment it is still face down, the other one itself again
    let i = t.0.bf.iter().position(|m| m.card == t.c("Exchange of Words")).unwrap();
    t.0.kill(i);
    t.0.refresh();
    let m = &t.0.bf[t.0.idx(v).unwrap()];
    assert!(m.card == new && m.types == ARTIFACT | CREATURE && t.pt(v) == (2, 2) && t.0.bf[t.0.idx(r).unwrap()].card == t.c("Rotting Regisaur"));
    let i = t.0.idx(v).unwrap();
    t.0.kill(i);
    assert!(t.0.pl[0].gy.contains(&t.c("Phyrexian Vatmother")));
}
/// The game in which the two ways to work out a permanent's types differed.
#[test]
fn the_game_with_the_cyberman() {
    seat::plays_in(["irenicus", "hermes", "loki", "magar"], 2, 900118, Auto::Random(Rng(900118)), 1);
}

// ---- a board beyond all measure
/// Satya with a free loop that makes a creature each time (Aethergeode Miner), an attacker that pays for more combats and an opponent who takes no damage: with 1,300 creatures a turn didn't end in an hour.
#[test]
fn a_turn_ends_with_hundreds_of_creatures() {
    let mut t = at("satya", &["Mountain"; 4]);
    let runner = t.put(0, "Lightning Runner", 1);
    let few = t.0.most_combats();
    t.put(0, "Storm Crow", 420);
    assert!(few > 5 && t.0.most_combats() == 0);
    // a choice in the attack isn't tried out any more
    t.0.phase = Phase::Combat;
    t.0.before_blocks = true;
    let i = t.0.idx(runner).unwrap();
    t.0.bf[i].attacking = Some(1);
    assert_eq!(t.0.try_fight(0, 2, |_, _| panic!("a trial")), 0);
    // with energy for a hundred combats the turn has one more, and all of them attack
    t.0.before_blocks = false;
    t.0.bf[i].attacking = None;
    t.0.pl[0].energy = 800;
    for p in 1..4 { t.0.pl[p].life = 100_000 }
    t.0.combats(None);
    let hit: i32 = (1..4).map(|p| 100_000 - t.0.pl[p].life).sum();
    assert!((420..=2_000).contains(&hit), "{hit}");
}

// ---- what a spell was paid with
#[test]
fn the_log_says_what_was_sacrificed_for_mana() {
    let mut t = at("loki", &["Mountain"; 5]);
    t.put(0, "Treasure", 1);
    t.hand(0, "Oliphaunt");
    t.0.log = Some(vec![]);
    t.cast(0);
    let log = t.0.log.as_ref().unwrap().join("\n");
    assert!(log.contains("cast Oliphaunt for 6") && log.contains("sacrifices 1 Treasure for mana"), "{log}");
}
