//! Small repairs from the last check before a release.
use super::*;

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
