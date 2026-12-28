//! What the comparison with Forge (tools/forge_check) and the changed scripts (tools/forge_mutate.py) found wrong in the engine.
use super::blocks::B;
use crate::db::*;
use crate::game::*;
use crate::human::{Auto, Human};

// ---- the tests
/// Player 0 is a person who chooses at random.
fn person(t: &mut B, seed: u64) { t.0.human = Some(Box::new(Human { auto: Some((Auto::Picks(Rng(0x9E37_79B9 ^ (seed + 1).wrapping_mul(0x2545F4914F6CDD1D)), vec![]), vec![])), ..Human::new(0, vec![]) })) }

#[test]
fn up_to_two_target_creatures_are_two() {
    let mut both = false;
    for seed in 0..60 {
        let mut t = B::new();
        let v = ["Runeclaw Bear"; 3].map(|n| t.put(0, n));
        person(&mut t, seed);
        t.enters(0, "Basri's Acolyte");
        let n = v.map(|b| t.pt(b).0 - 2);
        assert!(n.iter().all(|&k| k <= 1), "{n:?}");
        both |= n.iter().sum::<i32>() == 2;
    }
    assert!(both);
}
#[test]
fn a_multikicker_with_a_colour() {
    let mut t = B::new();
    t.lands(0, "Plains", 2);
    t.lands(0, "Mountain", 4);
    t.hand("Marshal's Anthem");
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)), "{{1}}{{W}} needs a third white mana");
    t.lands(0, "Plains", 1);
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 2)));
}
#[test]
fn flashback_for_less_with_a_large_commander() {
    let mut t = B::new();
    t.lands(0, "Plains", 3);
    t.put(0, "Runeclaw Bear");
    t.grave(0, "Visions of Glory");
    // {8}{W}{W} less the 6 of Edgar Markov in the command zone
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    t.lands(0, "Plains", 1);
    assert!(t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    assert_eq!(t.tokens(0, "Human"), 1);
}
#[test]
fn a_fight_needs_its_second_creature() {
    for seed in 0..40 {
        let mut t = B::new();
        t.lands(0, "Forest", 3);
        let mine = t.put(0, "Runeclaw Bear");
        let theirs = t.put(1, "Shivan Dragon");
        person(&mut t, seed);
        t.cast("Mage Duel", 0);
        // (3/4 against 5/5)
        assert!(!t.there(mine));
        assert_eq!(t.at(theirs).dmg, 3);
    }
}
#[test]
fn all_the_lands_are_taken() {
    // (nobody leaves one: the card says all of them)
    for seed in 0..20 {
        let mut t = B::new();
        for n in ["Forest", "Runeclaw Bear", "Forest", "Runeclaw Bear"] { t.top(n) }
        t.lands(0, "Forest", 2);
        person(&mut t, seed);
        t.cast("Mulch", 0);
        assert_eq!((t.cards(), t.0.pl[0].gy.len()), (2, 3));
    }
}
#[test]
fn you_may_return_a_creature() {
    let mut kept = 0;
    for seed in 0..40 {
        let mut t = B::new();
        t.lands(0, "Forest", 2);
        let cat = t.put(0, "Temur Sabertooth");
        let bear = t.put(0, "Runeclaw Bear");
        person(&mut t, seed);
        t.act(cat, 0, 0);
        assert_eq!(t.at(cat).kw & INDESTRUCTIBLE != 0, !t.there(bear));
        kept += t.there(bear) as i32;
    }
    assert!((1..40).contains(&kept));
}
/// Any creature on the battlefield is an opponent's, too, for a pilot and for a person.
#[test]
fn a_clone_of_somebody_elses_creature() {
    let mut t = B::new();
    t.put(1, "Shivan Dragon");
    t.enters(0, "Clone");
    assert_eq!(t.n(0, "Shivan Dragon"), 1);
    let mut seen = [false; 2];
    for seed in 0..40 {
        let mut t = B::new();
        t.put(0, "Runeclaw Bear");
        t.put(1, "Shivan Dragon");
        person(&mut t, seed);
        t.enters(0, "Clone");
        seen[0] |= t.n(0, "Runeclaw Bear") == 2;
        seen[1] |= t.n(0, "Shivan Dragon") == 1;
    }
    assert_eq!(seen, [true; 2]);
}
/// One mode, each with a target: without any the spell can't be cast, and a person isn't offered a mode that has none.
#[test]
fn modes_without_a_target() {
    let mut t = B::new();
    t.lands(0, "Mountain", 4);
    t.hand("Active Volcano");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.lands(1, "Island", 1);
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    for seed in 0..12 {
        let mut t = B::new();
        t.lands(0, "Mountain", 4);
        t.lands(1, "Island", 1);
        person(&mut t, seed);
        // (an Island isn't blue: only the second mode is there)
        t.cast("Active Volcano", 0);
        assert_eq!(t.n(1, "Island"), 0);
    }
}
#[test]
fn a_fight_of_an_ability_needs_both_creatures() {
    let mut t = B::new();
    t.lands(0, "Forest", 2);
    let k = t.put(0, "Ulvenwald Tracker");
    assert!(!t.0.legal(0, Action::Ability(k, 0, 0)));
    t.put(1, "Runeclaw Bear");
    assert!(t.0.legal(0, Action::Ability(k, 0, 0)));
}
/// She and up to one other target creature: she can't be blocked, whatever is chosen.
#[test]
fn this_and_another_target() {
    let mut t = B::new();
    let m = t.enters(0, "Martha Jones");
    let clue = t.0.bf.iter().find(|x| x.ctrl == 0 && x.id != m).unwrap().id;
    assert_eq!(t.at(m).kw & UNBLOCKABLE, 0);
    t.sac(clue);
    assert_ne!(t.at(m).kw & UNBLOCKABLE, 0);
}
/// Damage to what is known already (it, the source, the bearer) is dealt, by pilots, too.
#[test]
fn damage_that_isnt_aimed() {
    let mut t = B::new();
    t.put(0, "Caltrops");
    let b = t.put(1, "Goblin Piker");
    t.0.active = 1;
    t.hit(&[(b, 0)]);
    assert!(!t.there(b), "1 damage to each creature that attacks");
}
/// A price for a card that was just drawn, and at no other time.
#[test]
fn a_miracle_only_as_it_is_drawn() {
    let mut t = B::new();
    t.lands(0, "Mountain", 1);
    t.lands(0, "Island", 1);
    t.hand("Temporal Mastery");
    assert!((0..4).all(|x| !t.0.legal(0, Action::Cast(From::Hand(0), x))), "{{5}}{{U}}{{U}}, not {{1}}{{U}}");
}
#[test]
fn a_permanent_of_yours_goes_back() {
    let mut t = B::new();
    t.lands(0, "Island", 1);
    t.put(0, "Runeclaw Bear");
    t.cast("Rescue", 0);
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn noncombat_damage_is_not_combat_damage() {
    let mut t = B::new();
    let k = t.put(0, "Chandra's Spitfire");
    t.hit(&[(k, 1)]);
    assert_eq!(t.pt(k), (1, 3));
    let v = t.0.view(t.0.idx(k).unwrap());
    t.0.dmg_player(1, 1, &v, false);
    t.0.settle();
    assert_eq!(t.pt(k), (4, 3));
}
/// A mana value less than or equal to its power: the power of what asks, also for cards in a graveyard.
#[test]
fn a_filter_with_the_power_of_its_source() {
    let mut t = B::new();
    let k = t.put(0, "Carmen, Cruel Skymarcher");
    t.grave(0, "Runeclaw Bear");
    t.grave(0, "Shivan Dragon");
    t.hit(&[(k, 1)]);
    assert_eq!((t.n(0, "Runeclaw Bear"), t.n(0, "Shivan Dragon")), (1, 0));
}
/// A multikicker of colours only, what was spent on a spell as it is cast, the owner of what has gone.
#[test]
fn kicks_with_colours_only_and_what_was_spent() {
    let mut t = B::new();
    t.lands(0, "Plains", 6);
    t.hand("Lightkeeper of Emeria");
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 2)));
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 3)));
    let had = t.0.pl[0].life;
    t.cast("Lightkeeper of Emeria", 2);
    assert_eq!(t.0.pl[0].life, had + 4);
    let mut t = B::new();
    for l in ["Swamp", "Mountain", "Forest"] { t.lands(0, l, 2) }
    t.cast("Prossh, Skyraider of Kher", 0);
    assert_eq!(t.tokens(0, "Kobold"), 6);
    let mut t = B::new();
    t.lands(0, "Plains", 4);
    t.put(1, "Runeclaw Bear");
    let had = t.0.pl[1].life;
    t.cast("Misfortune's Gain", 0);
    assert_eq!(t.0.pl[1].life, had + 4);
}
/// Counters by what it cost or by the others that are there; ascend on a sorcery; modified creatures in a static; how often an ability has resolved.
#[test]
fn numbers_at_the_right_time() {
    let mut t = B::new();
    t.lands(0, "Forest", 3);
    t.cast("The Spike Cactus", 0);
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.counters == 3).count(), 1);
    let mut t = B::new();
    t.put(0, "Isamaru, Hound of Konda");
    let v = t.enters(0, "Hamlet Vanguard");
    assert_eq!(t.at(v).counters, 0, "no other Human");
    let mut t = B::new();
    t.lands(0, "Plains", 9);
    let b = t.put(0, "Runeclaw Bear");
    t.cast("Pride of Conquerors", 0);
    assert_eq!(t.pt(b), (4, 4));
    let mut t = B::new();
    let (b, u) = (t.put(0, "Runeclaw Bear"), t.put(0, "Upriser Renegade"));
    let i = t.0.idx(b).unwrap();
    t.0.bf[i].counters = 1;
    t.0.refresh();
    assert_eq!(t.pt(u).0, 3);
    let mut t = B::new();
    t.lands(0, "Forest", 4);
    let (b, k) = (t.put(0, "Runeclaw Bear"), t.put(0, "Bronze Cudgels"));
    let i = t.0.idx(k).unwrap();
    t.0.bf[i].attached = b;
    t.0.refresh();
    t.act(k, 0, 0);
    t.act(k, 0, 0);
    assert_eq!(t.pt(b).0, 5, "+1, then +2");
    let mut t = B::new();
    let l = t.put(0, "Isamaru, Hound of Konda");
    t.put(0, "Heroes' Podium");
    assert_eq!(t.pt(l), (2, 2), "no other legendary creature");
}
/// Whenever another creature enters, this fights: not the one that entered. Up to one target: without one the rest happens.
#[test]
fn who_fights_and_none_of_up_to_one() {
    let mut t = B::new();
    let m = t.put(0, "Thorn Mammoth");
    let foe = t.put(1, "Fugitive Wizard");
    let b = t.enters(0, "Isamaru, Hound of Konda");
    assert!(!t.there(foe));
    assert_eq!((t.at(m).dmg, t.at(b).dmg), (1, 0));
    let mut t = B::new();
    t.lands(0, "Plains", 3);
    t.cast("Of Herbs and Stewed Rabbit", 0);
    assert_eq!(t.n(0, "Food"), 1);
}
/// A land that comes back tapped is tapped.
#[test]
fn lands_come_back_tapped() {
    let mut t = B::new();
    t.lands(0, "Plains", 3);
    t.grave(0, "Forest");
    let id = t.put(1, "Runeclaw Bear");
    t.0.idx(id).unwrap();
    let fx: &'static Fx = Box::leak(Box::new(serde_json::from_str(r#"{"do": "raise_tapped", "f": "land"}"#).unwrap()));
    let v = t.0.view(0);
    let mut c = t.0.ctx(0, v);
    t.0.run(std::slice::from_ref(fx), &mut c);
    let f = t.c("Forest");
    assert!(t.0.bf.iter().any(|m| m.card == f && m.tapped));
}
/// An Aura that is sacrificed to return the enchanted creature: what it was on, though the Aura has gone as the ability happens.
#[test]
fn the_bearer_of_a_sacrificed_aura() {
    let mut t = B::new();
    let (b, w) = (t.put(0, "Runeclaw Bear"), t.put(0, "Phantom Wings"));
    let i = t.0.idx(w).unwrap();
    t.0.bf[i].attached = b;
    t.0.refresh();
    t.act(w, 0, 0);
    assert!(!t.there(w) && !t.there(b));
    assert_eq!(t.cards(), 1);
    let mut t = B::new();
    let (b, w) = (t.put(0, "Runeclaw Bear"), t.put(0, "Briar Shield"));
    let i = t.0.idx(w).unwrap();
    t.0.bf[i].attached = b;
    t.0.refresh();
    t.act(w, 0, 0);
    assert_eq!(t.pt(b), (5, 5));
}
/// Exile another creature card from your graveyard, used from the graveyard: not itself, and any other will do.
#[test]
fn other_cards_in_the_graveyard_pay() {
    let mut t = B::new();
    t.lands(0, "Swamp", 2);
    t.grave(0, "Scrapheap Scrounger");
    assert!(!t.0.legal(0, Action::GyAbility(0, 0)), "nothing but itself");
    t.grave(0, "Runeclaw Bear");
    assert!(t.0.legal(0, Action::GyAbility(0, 0)));
    t.0.act(0, Action::GyAbility(0, 0));
    assert_eq!((t.n(0, "Scrapheap Scrounger"), t.0.pl[0].gy.len()), (1, 0));
}
/// Return another creature, and if you do, gain life equal to its mana value: without one there is nothing, not its own mana value.
#[test]
fn nothing_returned_has_no_mana_value() {
    for with in [false, true] {
        for seed in 0..12 {
            let mut t = B::new();
            if with { t.put(0, "Runeclaw Bear"); }
            person(&mut t, seed);
            let had = t.0.pl[0].life;
            t.enters(0, "Niambi, Esteemed Speaker");
            let (bear, got) = (t.n(0, "Runeclaw Bear"), t.0.pl[0].life - had);
            assert_eq!(got, if with && bear == 0 { 2 } else { 0 });
        }
    }
}
/// X and "that creature" are still known where another player acts, and after a discard that was offered.
#[test]
fn what_an_effect_inside_another_knows() {
    let mut t = B::new();
    t.lands(0, "Swamp", 6);
    for p in 0..4 { let c = t.c("Swamp"); t.0.pl[p].hand = vec![c; 5]; }
    let had: usize = (0..4).map(|p| t.0.pl[p].hand.len()).sum();
    t.cast("Mind Shatter", 3);
    let left: usize = (0..4).map(|p| t.0.pl[p].hand.len()).sum();
    assert_eq!(had - left, 3);
    let mut seen = false;
    for seed in 0..20 {
        let mut t = B::new();
        t.hand("Swamp");
        let o = t.put(0, "Olivia, Mobilized for War");
        person(&mut t, seed);
        let b = t.enters(0, "Runeclaw Bear");
        let paid = t.cards() == 0;
        assert_eq!((t.at(b).counters, t.at(o).counters), (paid as i32, 0));
        seen |= paid;
    }
    assert!(seen);
}
/// What returns "tapped and attacking" attacks; an Aura for artifacts stays on one that is no creature.
#[test]
fn returned_attacking_and_worn_by_an_artifact() {
    let mut t = B::new();
    t.lands(0, "Swamp", 2);
    let a = t.put(0, "Alesha, Who Smiles at Death");
    t.grave(0, "Runeclaw Bear");
    let had: i32 = t.0.pl[1..].iter().map(|q| q.life).sum();
    t.hit(&[(a, 1)]);
    assert_eq!(t.n(0, "Runeclaw Bear"), 1);
    assert_eq!(had - t.0.pl[1..].iter().map(|q| q.life).sum::<i32>(), 5);
    let mut t = B::new();
    t.lands(0, "Forest", 1);
    let r = t.put(0, "Sol Ring");
    t.cast("Viridian Harvest", 0);
    assert!(t.0.bf.iter().any(|m| m.attached == r));
    let had = t.0.pl[0].life;
    t.kill(r);
    assert_eq!(t.0.pl[0].life, had + 6);
}
