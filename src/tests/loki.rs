//! Loki: spells with a single target take it, and what is done with creatures on loan.
use super::*;
use super::seat_choices::other;
use crate::human::*;

const LOKI: &str = "Loki, God of Lies";
const BEAR: &str = "Palladium Myr";

/// Player 0 with Loki and so many Mountains, player 1 with this creature.
fn table(lands: usize, prey: &str) -> (T, u32) {
    let mut t = T::of("loki");
    t.put(0, "Mountain", lands);
    t.put(0, LOKI, 1);
    let id = t.put(1, prey, 1);
    t.0.log = Some(vec![]);
    (t, id)
}
fn on(k: usize, x: i32, t: u32) -> Action { Action::At(From::Hand(k), x, t) }
fn ctrl(t: &T, id: u32) -> Option<u8> { t.0.idx(id).map(|i| t.0.bf[i].ctrl) }

#[test]
fn a_cantrip_takes_the_creature_for_the_turn() {
    let (mut t, big) = table(3, "Ghalta, Primal Hunger");
    let i = t.0.idx(big).unwrap();
    t.0.bf[i].tapped = true;
    t.hand(0, "Expedite");
    t.0.pl[0].library = vec![t.c("Mountain"); 9];
    assert!(t.0.actions(0, false).contains(&on(0, 1, big)));
    assert!(!t.0.actions(0, false).contains(&Action::Cast(From::Hand(0), 1)), "its target is chosen as it is cast");
    t.0.act(0, on(0, 0, big));
    let i = t.0.idx(big).unwrap();
    assert!(t.0.bf[i].ctrl == 0 && !t.0.bf[i].tapped && t.0.bf[i].kw & HASTE != 0);
    assert_eq!(t.0.pl[0].hand.len(), 1);
    t.hit(&[(big, 2)]);
    assert_eq!((t.life(2), t.life(1)), (28, 40));
    t.0.end_turn();
    assert_eq!(ctrl(&t, big), Some(1));
}
#[test]
fn an_equipped_commander_strikes_for_its_own_damage() {
    let (mut t, big) = table(1, "Lathliss, Dragon Queen");
    let axe = t.put(1, "Obsidian Battle-Axe", 1);
    let k = t.0.idx(axe).unwrap();
    t.0.bf[k].attached = big;
    t.0.refresh();
    t.hand(0, "Expedite");
    t.0.act(0, on(0, 0, big));
    assert_eq!((t.0.bf[t.0.idx(axe).unwrap()].ctrl, t.pt(big).0), (1, 8), "the Equipment stays with its controller, and on it");
    for _ in 0..2 { let i = t.0.idx(big).unwrap(); t.0.bf[i].tapped = false; t.hit(&[(big, 2)]) }
    assert!(t.0.pl[2].alive && t.life(2) == 24);
    let i = t.0.idx(big).unwrap();
    t.0.bf[i].tapped = false;
    t.hit(&[(big, 2)]);
    assert!(!t.0.pl[2].alive, "24 damage by one commander");
}
#[test]
fn ward_is_paid_by_the_thief_and_hexproof_stops_him() {
    // (Loki's own ability doesn't target: only the spell does)
    let (mut t, _) = table(1, BEAR);
    let shy = t.put(1, "Carnage Tyrant", 1);
    t.hand(0, "Expedite");
    assert!(!t.0.legal(0, on(0, 0, shy)));
    t.put(0, "Glaring Spotlight", 1);
    assert!(t.0.legal(0, on(0, 0, shy)));
}
#[test]
fn on_another_turn_an_attacker_leaves_combat() {
    let (mut t, big) = table(1, "Ghalta, Primal Hunger");
    t.hand(0, "Expedite");
    t.0.active = 1;
    t.hit(&[(big, 0)]);
    assert_eq!((t.life(0), ctrl(&t, big)), (40, Some(0)));
    let i = t.0.idx(big).unwrap();
    assert!(t.0.bf[i].tapped, "it untaps only in Loki's own turn");
}
#[test]
fn the_pilot_kills_with_the_biggest_threat() {
    let (mut t, big) = table(1, "Ghalta, Primal Hunger");
    t.hand(0, "Expedite");
    t.0.pl[2].life = 12;
    let beasts = t.put(2, "Hulking Raptor", 3);
    for k in 0..3 { let i = t.0.idx(beasts - k).unwrap(); t.0.bf[i].tapped = true }
    t.0.finish_turn();
    assert!(!t.0.pl[2].alive && ctrl(&t, big) == Some(1), "{:?}", t.0.log);
}
#[test]
fn a_spell_with_two_targets_takes_nothing() {
    let (mut t, bear) = table(2, BEAR);
    let other = t.put(2, BEAR, 1);
    t.hand(0, "Cast into the Fire");
    assert!(t.0.lone_targets(0, t.c("Cast into the Fire"), 2).is_none());
    t.cast(2);
    assert!(t.0.bf.iter().all(|m| m.ctrl != 0 || m.id != bear && m.id != other));
}
#[test]
fn an_answered_spell_still_takes_the_creature() {
    // (the ability triggers on the cast; what becomes of the spell doesn't matter)
    let mut t = T::of("loki");
    t.put(0, "Mountain", 1);
    t.put(0, LOKI, 1);
    let big = t.put(1, "Ghalta, Primal Hunger", 1);
    t.put(1, "Island", 2);
    t.hand(1, "Counterspell");
    t.hand(0, "Expedite");
    t.0.act(0, on(0, 0, big));
    assert_eq!(ctrl(&t, big), Some(0));
}
#[test]
fn without_loki_nothing_is_taken() {
    let mut t = T::of("loki");
    t.put(0, "Mountain", 1);
    let own = t.put(0, BEAR, 1);
    let big = t.put(1, "Ghalta, Primal Hunger", 1);
    t.hand(0, "Expedite");
    t.cast(0);
    assert_eq!(ctrl(&t, big), Some(1));
    let _ = own;
}
#[test]
fn auras_come_back_for_the_next_theft() {
    let (mut t, big) = table(2, "Ghalta, Primal Hunger");
    t.hand(0, "Crown of Flames");
    t.0.act(0, on(0, 0, big));
    assert_eq!((ctrl(&t, big), t.n(0, "Crown of Flames")), (Some(0), 1));
    let crown = t.0.bf.iter().find(|m| m.card == t.c("Crown of Flames")).unwrap().id;
    assert_eq!(t.0.bf[t.0.idx(crown).unwrap()].attached, big);
    t.0.act(0, Action::Ability(crown, 1, 0));
    assert_eq!(t.0.pl[0].hand.len(), 1);
    // Mark of Fury by itself, at the end of the turn
    let (mut t, big) = table(2, "Ghalta, Primal Hunger");
    t.hand(0, "Mark of Fury");
    t.0.act(0, on(0, 0, big));
    t.0.end_turn();
    assert_eq!((t.n(0, "Mark of Fury"), t.0.pl[0].hand.contains(&t.c("Mark of Fury"))), (0, true));
}
#[test]
fn sluggishness_returns_when_its_creature_dies() {
    let (mut t, bear) = table(2, BEAR);
    t.hand(0, "Sluggishness");
    t.0.act(0, on(0, 0, bear));
    let i = t.0.idx(bear).unwrap();
    assert!(t.0.bf[i].kw & CANT_BLOCK != 0);
    t.0.leave(i, How::Sacrifice);
    t.0.settle();
    assert!(t.0.pl[0].hand.contains(&t.c("Sluggishness")));
}
#[test]
fn bazaar_trader_keeps_what_is_on_loan() {
    let (mut t, big) = table(1, "Ghalta, Primal Hunger");
    let trader = t.put(0, "Bazaar Trader", 1);
    t.hand(0, "Expedite");
    assert_eq!(ctrl(&t, big), Some(1));
    t.0.act(0, on(0, 0, big));
    t.0.act(0, Action::Ability(trader, 0, 0));
    t.0.end_turn();
    assert_eq!(ctrl(&t, big), Some(0));
}
#[test]
fn conjurers_closet_keeps_the_loot() {
    for closet in [false, true] {
        let (mut t, _) = table(1, "Ghalta, Primal Hunger");
        if closet { t.put(0, "Conjurer's Closet", 1); }
        let big = t.0.bf.iter().find(|m| m.ctrl == 1).unwrap().id;
        t.hand(0, "Expedite");
        t.0.act(0, on(0, 0, big));
        t.0.end_turn();
        assert_eq!(t.n(0, "Ghalta, Primal Hunger"), closet as usize);
    }
}
#[test]
fn what_the_closet_keeps_isnt_sacrificed() {
    let (mut t, big) = table(1, "Ghalta, Primal Hunger");
    t.put(0, "Conjurer's Closet", 1);
    let c = t.c("Greater Gargadon");
    t.0.pl[0].suspended.push((c, 9));
    t.hand(0, "Expedite");
    t.0.act(0, on(0, 0, big));
    t.0.finish_turn();
    assert_eq!(t.n(0, "Ghalta, Primal Hunger"), 1, "{:?}", t.0.log);
}
#[test]
fn thud_throws_the_loot_at_somebody() {
    let (mut t, big) = table(2, "Ghalta, Primal Hunger");
    t.hand(0, "Expedite");
    t.0.act(0, on(0, 0, big));
    t.0.pl[0].hand.clear();
    t.hand(0, "Thud");
    t.0.pl[2].life = 12;
    t.0.phase = Phase::Main2;
    t.0.act(0, on(0, big as i32, PLAYER | 2));
    assert!(!t.0.pl[2].alive && t.0.idx(big).is_none());
    // the pilot finds both by itself: the creature can't get through, Thud can
    let (mut t, _) = table(2, "Ghalta, Primal Hunger");
    t.put(2, "Palladium Myr", 3);
    t.hand(0, "Expedite");
    t.hand(0, "Thud");
    t.0.pl[2].life = 12;
    t.0.finish_turn();
    assert!(!t.0.pl[2].alive, "{:?}", t.0.log);
}
#[test]
fn magda_counts_one_crime_a_turn() {
    let (mut t, bear) = table(2, BEAR);
    let mine = t.put(0, BEAR, 1);
    t.put(0, "Magda, the Hoardmaster", 1);
    for n in ["Expedite", "Expedite"] { t.hand(0, n); }
    t.0.act(0, on(0, 0, mine));
    assert_eq!(t.n(0, "Treasure"), 0);
    t.0.act(0, on(0, 0, bear));
    assert_eq!(t.n(0, "Treasure"), 1);
    t.hand(0, "Gut Shot");
    let k = t.0.pl[0].hand.len() - 1;
    let i = t.0.bf.iter().position(|m| m.card == t.c("Treasure")).unwrap();
    t.0.bf[i].tapped = false;
    t.0.act(0, on(k, 0, PLAYER | 1));
    assert!(t.n(0, "Treasure") <= 1 && t.life(1) == 39, "once each turn");
}
#[test]
fn jabs_doubles_the_loots_triggers() {
    for jabs in [0, 1] {
        let (mut t, _) = table(1, BEAR);
        t.put(0, "Jabs, Mistress of Mockery", jabs);
        let thief = t.put(1, "Solemn Simulacrum", 1);
        t.hand(0, "Crimson Wisps");
        t.0.pl[0].library = vec![t.c("Mountain"); 9];
        t.0.act(0, on(0, 0, thief));
        let i = t.0.idx(thief).unwrap();
        let had = t.0.pl[0].hand.len();
        t.0.leave(i, How::Sacrifice);
        t.0.settle();
        assert_eq!(t.0.pl[0].hand.len() - had, 1 + jabs);
    }
}
#[test]
fn artists_talent_levels_one_after_the_other() {
    let mut t = T::of("loki");
    t.put(0, "Mountain", 9);
    let art = t.put(0, "Artist's Talent", 1);
    assert!(!t.0.legal(0, Action::Ability(art, 1, 0)));
    t.0.act(0, Action::Ability(art, 0, 0));
    assert!(!t.0.legal(0, Action::Ability(art, 0, 0)) && t.0.legal(0, Action::Ability(art, 1, 0)));
    t.0.act(0, Action::Ability(art, 1, 0));
    assert_eq!(t.0.vexed(0), 2);
    t.hand(0, "Gut Shot");
    let c = t.0.spell_cost(0, t.c("Thud"), From::Hand(0), 0);
    assert_eq!(c.g, 0);
    let gut = t.0.pl[0].hand.len() - 1;
    let a = t.0.actions(0, true).into_iter().find(|a| matches!(a, Action::Cast(From::Hand(k), _) if *k == gut)).unwrap();
    t.0.force = None;
    t.0.act(0, a);
    assert_eq!((1..4).map(|p| t.life(p)).sum::<i32>(), 117);
    let bear = t.put(0, BEAR, 1);
    t.hit(&[(bear, 1)]);
    assert_eq!((1..4).map(|p| t.life(p)).sum::<i32>(), 115, "combat damage isn't more");
}
#[test]
fn gargadon_comes_for_ten_sacrifices() {
    let mut t = T::of("loki");
    t.put(0, "Mountain", 11);
    t.hand(0, "Greater Gargadon");
    let a = t.0.actions(0, false).into_iter().find(|a| matches!(a, Action::HandAbility(..))).unwrap();
    t.0.act(0, a);
    assert_eq!(t.0.pl[0].suspended[0].1, 10);
    for _ in 0..10 {
        let id = t.0.bf.iter().find(|m| m.ctrl == 0).unwrap().id;
        assert!(t.0.legal(0, Action::Hasten(0, id)));
        t.0.act(0, Action::Hasten(0, id));
    }
    assert_eq!((t.n(0, "Greater Gargadon"), t.n(0, "Mountain")), (1, 1));
}
#[test]
fn electro_pays_out_when_he_goes() {
    let mut t = T::of("loki");
    t.put(0, "Mountain", 5);
    let e = t.put(0, "Electro, Assaulting Battery", 1);
    t.0.pl[1].life = 5;
    let i = t.0.idx(e).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert!(!t.0.pl[1].alive);
}
#[test]
fn wheels_ask_every_player() {
    let mut t = T::of("loki");
    t.put(0, "Mountain", 6);
    for p in 0..4 { t.0.pl[p].library = vec![t.c("Mountain"); 30]; t.0.pl[p].hand.clear(); }
    t.hand(0, "Snort");
    t.cast(0);
    assert_eq!(t.0.pl.iter().map(|q| q.hand.len()).collect::<Vec<_>>(), vec![5; 4]);
    assert_eq!((t.life(0), t.life(1), t.life(2), t.life(3)), (40, 35, 35, 35));
}
#[test]
fn will_of_the_jeskai_gives_flashback() {
    let mut t = T::of("loki");
    t.put(0, "Mountain", 7);
    t.put(1, BEAR, 1);
    t.hand(0, "Will of the Jeskai");
    let gut = t.c("Thud");
    let bear = t.put(0, BEAR, 1);
    t.0.pl[0].gy.push(gut);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 3)), "both only with a commander");
    t.cast(2);
    assert!(t.0.legal(0, Action::Cast(From::Gy(0), bear as i32)));
    t.0.act(0, Action::Cast(From::Gy(0), bear as i32));
    assert!(!t.0.pl[0].gy.contains(&gut) && t.0.pl[0].gone.contains(&gut));
}
#[test]
fn spikefield_hazard_exiles_what_dies() {
    let mut t = T::of("loki");
    t.put(0, "Mountain", 1);
    let c = t.c("Llanowar Elves");
    t.put(1, "Llanowar Elves", 1);
    t.hand(0, "Spikefield Hazard");
    t.0.pl[0].land_drops = 0;
    let id = t.0.bf.iter().find(|m| m.ctrl == 1).unwrap().id;
    t.0.aim = Some(id);
    t.cast(0);
    assert!(t.0.pl[1].gone.contains(&c) && !t.0.pl[1].gy.contains(&c));
}
#[test]
fn uphill_battle_taps_what_opponents_cast() {
    let mut t = T::of("loki");
    t.put(1, "Uphill Battle", 1);
    t.put(0, "Forest", 3);
    t.hand(0, BEAR);
    t.cast(0);
    assert!(t.0.bf.iter().find(|m| m.card == t.c(BEAR)).unwrap().tapped);
}
#[test]
fn tablet_plays_what_it_mills() {
    let mut t = T::of("loki");
    t.put(0, "Mountain", 3);
    let bolt = t.c("Expedite");
    t.0.pl[0].library = vec![t.c("Mountain"), bolt];
    t.hand(0, "Tablet of Discovery");
    t.cast(0);
    assert_eq!(t.0.pl[0].exile.len(), 1);
    t.0.end_turn();
    assert!(t.0.pl[0].gy.contains(&bolt));
}
#[test]
fn smoke_bomb_hides_everybody() {
    let (mut t, bear) = table(1, BEAR);
    t.put(2, "Smoke Bomb", 1);
    t.hand(0, "Expedite");
    assert!(!t.0.legal(0, on(0, 0, bear)));
}
#[test]
fn tower_and_lighthouse_open_the_way() {
    for (land, k) in [("Detection Tower", 0), ("Arcane Lighthouse", 0)] {
        let (mut t, _) = table(2, BEAR);
        let shy = t.put(1, "Carnage Tyrant", 1);
        let l = t.put(0, land, 1);
        t.hand(0, "Expedite");
        assert!(!t.0.legal(0, on(0, 0, shy)));
        t.0.act(0, Action::Ability(l, k, 0));
        assert!(t.0.legal(0, on(0, 0, shy)), "{land}");
    }
}
#[test]
fn leather_armor_moves_once_a_turn() {
    let mut t = T::of("loki");
    let a = t.put(0, "Leather Armor", 1);
    let (b, c) = (t.put(0, BEAR, 1), t.put(0, BEAR, 1));
    t.0.act(0, Action::Equip(a, b));
    assert_eq!(t.pt(b), (2, 3));
    assert!(!t.0.legal(0, Action::Equip(a, c)));
}
#[test]
fn tyrite_sanctum_makes_a_god() {
    let mut t = T::of("loki");
    t.put(0, "Mountain", 6);
    let r = t.put(0, "Electro, Assaulting Battery", 1);
    let had = t.pt(r).0;
    let l = t.put(0, "Tyrite Sanctum", 1);
    t.0.act(0, Action::Ability(l, 0, 0));
    assert_eq!(t.pt(r).0, had + 1);
    let i = t.0.idx(l).unwrap();
    t.0.bf[i].tapped = false;
    t.0.act(0, Action::Ability(l, 1, 0));
    assert!(t.0.bf[t.0.idx(r).unwrap()].kw & INDESTRUCTIBLE != 0 && t.n(0, "Tyrite Sanctum") == 0);
}
#[test]
fn humble_defector_comes_back() {
    let mut t = T::of("loki");
    t.put(0, "Mountain", 1);
    t.put(0, LOKI, 1);
    let h = t.put(0, "Humble Defector", 1);
    t.0.pl[0].library = vec![t.c("Mountain"); 20];
    t.hand(0, "Expedite");
    t.0.act(0, Action::Ability(h, 0, 0));
    assert!(ctrl(&t, h) != Some(0));
    t.0.act(0, on(0, 0, h));
    assert_eq!((ctrl(&t, h), t.0.legal(0, Action::Ability(h, 0, 0))), (Some(0), true));
}
#[test]
fn games_with_loki_are_sound() {
    conserved(["loki", "lightpaws", "giada", "wort"], 300..312);
    conserved(["alexios", "loki", "shigeki", "brago"], 400..412);
    conserved(["zaffai", "gisa", "loki", "loki"], 500..512);
}

// ---- a person in the seat
fn seat(t: &mut T, moves: &[Move]) {
    (t.0.log, t.0.snaps) = (Some(vec![]), Some(vec![]));
    t.0.human = Some(Box::new(Human::new(0, moves.to_vec())));
}
#[test]
fn a_person_sees_every_target() {
    let play = |moves: &[Move]| {
        let (mut t, _) = table(1, "Ghalta, Primal Hunger");
        t.put(2, BEAR, 1);
        t.put(3, "Carnage Tyrant", 1);
        t.hand(0, "Expedite");
        seat(&mut t, moves);
        t.0.human_main(0);
        t
    };
    let Some(Ask::Act { choices, .. }) = play(&[]).0.human.as_ref().unwrap().ask.clone() else { panic!() };
    let how: Vec<&String> = choices.iter().filter(|c| c.card.is_some_and(|c| db().cards[c as usize].name == "Expedite")).map(|c| &c.how).collect();
    assert_eq!(how.len(), 3, "Loki, the big one and the small one, not the one with hexproof: {how:?}");
    let k = choices.iter().position(|c| c.how.contains(BEAR)).unwrap();
    let t = play(&[Move::Act(k)]);
    assert_eq!((t.n(0, BEAR), t.n(0, "Ghalta, Primal Hunger")), (1, 0));
}
#[test]
fn a_person_gives_something_away() {
    let t = other("loki", "Which", &["Bazaar Trader"], |t| {
        t.put(0, "Mountain", 1);
        let k = t.put(0, "Bazaar Trader", 1);
        t.0.act(0, Action::Ability(k, 0, 0));
    });
    assert_eq!(t.n(0, "Mountain") + t.n(0, "Bazaar Trader"), 2, "to himself, as hinted");
    let t = other("loki", "Who gains control", &["player 2"], |t| {
        let k = t.put(0, "Bazaar Trader", 1);
        t.0.act(0, Action::Ability(k, 0, 0));
    });
    assert_eq!(t.n(2, "Bazaar Trader"), 1);
}
#[test]
fn a_person_keeps_the_hand() {
    let t = other("loki", "Discard your hand and draw 7", &["No"], |t| {
        t.put(0, "Mountain", 6);
        for p in 0..4 { t.0.pl[p].library = vec![t.c("Mountain"); 30]; t.0.pl[p].hand.clear(); }
        t.hand(0, "Raphael's Technique");
        t.cast(0);
    });
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[1].hand.len()), (0, 7));
}
#[test]
fn a_person_pays_less_for_electro() {
    let t = other("loki", "Pay how much", &["2"], |t| {
        t.put(0, "Mountain", 5);
        let e = t.put(0, "Electro, Assaulting Battery", 1);
        t.0.pl[1].life = 5;
        let i = t.0.idx(e).unwrap();
        t.0.leave(i, How::Destroy);
        t.0.settle();
    });
    assert_eq!((1..4).map(|p| t.life(p)).sum::<i32>(), 83);
}
#[test]
fn a_person_casts_it_free_or_not() {
    let t = other("loki", "Cast it without paying", &["No"], |t| {
        let c = t.c("Greater Gargadon");
        t.0.pl[0].suspended.push((c, 1));
        let id = t.put(0, "Mountain", 1);
        t.0.act(0, Action::Hasten(0, id));
    });
    assert_eq!(t.n(0, "Greater Gargadon"), 0);
}
#[test]
fn a_wheel_is_judged_without_looking_into_the_others_hands() {
    let gain = |theirs: &str| {
        let mut t = T::of("loki");
        t.put(0, "Mountain", 6);
        t.put(0, LOKI, 1);
        t.hand(0, "Raphael's Technique");
        for _ in 0..2 { t.hand(0, "Mountain") }
        for q in 1..4 { t.put(q, "Mountain", 6); t.0.pl[q as usize].hand = vec![t.c(theirs); 7]; }
        t.0.ranked(0, vec![Action::Cast(From::Hand(0), 0)])[0].0
    };
    let (lands, titans) = (gain("Swamp"), gain("Grave Titan"));
    assert!((lands - titans).abs() < 0.5, "{lands} {titans}");
}

// ---- one's own spell and trigger on the stack
/// Player 0 is a person with Loki who has made these moves; cards on top of the library to draw.
fn sit(moves: &[Move], lands: usize) -> T {
    let mut t = T::of("loki");
    t.put(0, "Mountain", lands);
    t.put(0, LOKI, 1);
    t.0.pl[0].library = vec![t.c("Mountain"); 20];
    (t.0.log, t.0.snaps) = (Some(vec![]), Some(vec![]));
    t.0.human = Some(Box::new(Human::new(0, moves.to_vec())));
    t
}
/// The question the game has stopped at: title, what can be done, the hint.
fn asked(t: &T) -> Option<(String, Vec<(String, u32)>, usize)> {
    let n = |c: Option<CardId>| c.map_or(String::new(), |c| db().cards[c as usize].name.clone());
    match t.0.human.as_ref().unwrap().ask.clone()? {
        Ask::Act { title, choices, hint, .. } => Some((title, choices.iter().map(|c| (n(c.card), c.on)).collect(), hint)),
        Ask::Pick { title, options, hint, .. } => Some((title, options.iter().map(|o| (o.player.map_or(n(o.card), |p| format!("player {p}")), 0)).collect(), hint.first().copied().unwrap_or(0))),
        a => panic!("{a:?}"),
    }
}
#[test]
fn the_defector_is_used_in_response_to_lokis_trigger() {
    let play = |moves: &[Move], again: bool| {
        let mut t = sit(moves, 1);
        let d = t.put(0, "Humble Defector", 1);
        t.hand(0, "Expedite");
        t.0.act(0, on(0, 0, d));
        if again && !t.0.over { t.0.act(0, Action::Ability(d, 0, 0)) }
        (t, d)
    };
    let (t, d) = play(&[], false);
    let (title, can, hint) = asked(&t).unwrap();
    assert_eq!(title, "Loki's trigger will untap Humble Defector: respond first?");
    assert_eq!(can[1..], [("Humble Defector".to_string(), d)]);
    assert_eq!(hint, 1, "two cards for nothing");
    // which opponent gets him is the person's choice
    let (t, _) = play(&[Move::Act(1)], false);
    let (title, can, _) = asked(&t).unwrap();
    assert_eq!((title.as_str(), can.len()), ("Which opponent gets it?", 3));
    assert_eq!(can[1].0, "player 2");
    // he comes back untapped and with haste, the spell resolves (one card), and he does it again
    let (t, d) = play(&[Move::Act(1), Move::Pick(vec![1])], false);
    let i = t.0.idx(d).unwrap();
    assert!(!t.0.over && ctrl(&t, d) == Some(0) && !t.0.bf[i].tapped && t.0.bf[i].kw & HASTE != 0);
    assert_eq!(t.0.pl[0].hand.len(), 3);
    let (t, d) = play(&[Move::Act(1), Move::Pick(vec![1]), Move::Pick(vec![2])], true);
    assert!(!t.0.halted());
    assert_eq!((t.0.pl[0].hand.len(), ctrl(&t, d)), (5, Some(3)));
    // "no": as before
    let (t, d) = play(&[Move::Act(0)], false);
    assert_eq!((t.0.halted(), t.0.pl[0].hand.len(), ctrl(&t, d)), (false, 1, Some(0)));
    assert_eq!(t.0.pl[0].gy, [t.c("Expedite")]);
}
#[test]
fn used_again_with_the_spell_still_on_the_stack() {
    let play = |moves: &[Move]| {
        let mut t = sit(moves, 1);
        let d = t.put(0, "Humble Defector", 1);
        t.hand(0, "Expedite");
        // (the switch is thrown in the main phase, by a move that answers nothing)
        t.0.act(0, on(0, 0, d));
        (t, d)
    };
    let mut m = vec![Move::Hold(true), Move::Act(1), Move::Pick(vec![0])];
    let (t, d) = play(&m);
    let (title, can, _) = asked(&t).unwrap();
    assert_eq!((title.as_str(), &can[1]), ("Your Expedite is on the stack: respond first?", &("Humble Defector".into(), d)));
    m.extend([Move::Act(1), Move::Pick(vec![2])]);
    let (t, d) = play(&m);
    // the spell still has its target, whoever controls him by now
    assert!(!t.0.halted() && ctrl(&t, d) == Some(3) && t.0.bf[t.0.idx(d).unwrap()].kw & HASTE != 0);
    assert_eq!(t.0.pl[0].hand.len(), 5);
}
#[test]
fn stolen_burnt_and_sacrificed_before_it_dies() {
    let play = |moves: &[Move], pit: usize, prey: &str| {
        let mut t = sit(moves, 1);
        t.put(0, "Spawning Pit", pit);
        let e = t.put(1, prey, 1);
        t.hand(0, "Spikefield Hazard");
        t.0.act(0, on(0, 0, e));
        (t, e)
    };
    let (t, _) = play(&[], 1, "Llanowar Elves");
    let (title, can, hint) = asked(&t).unwrap();
    assert_eq!((title.as_str(), can[1].0.as_str(), hint), ("Your Spikefield Hazard will exile Llanowar Elves: respond first?", "Spawning Pit", 1));
    let (t, e) = play(&[Move::Act(1)], 1, "Llanowar Elves");
    let pit = t.0.bf.iter().find(|m| m.card == t.c("Spawning Pit")).unwrap();
    assert!(!t.0.halted() && ctrl(&t, e).is_none() && pit.charge == 1);
    // (it was sacrificed: in the graveyard, not exiled by the damage)
    assert_eq!(t.0.pl[1].gy, [t.c("Llanowar Elves")]);
    // nothing to sacrifice it to, or it lives: no question
    assert!(!play(&[], 0, "Llanowar Elves").0.0.halted());
    let (t, e) = play(&[], 1, "Ghalta, Primal Hunger");
    assert!(!t.0.halted() && ctrl(&t, e) == Some(0));
}
#[test]
fn no_window_where_nothing_matters_but_with_the_switch() {
    let play = |holds: bool, moves: &[Move], more: &str| {
        let mut t = sit(moves, 3);
        t.0.human.as_mut().unwrap().hold = holds;
        let bear = t.put(1, "Dragonlord's Servant", 1);
        t.hand(0, "Expedite");
        if !more.is_empty() { t.hand(0, more) }
        t.0.act(0, on(0, 0, bear));
        t
    };
    assert!(!play(false, &[], "Crimson Wisps").0.halted());
    let t = play(true, &[], "Crimson Wisps");
    let (title, can, hint) = asked(&t).unwrap();
    assert_eq!((title.as_str(), hint), ("Loki's trigger will take Dragonlord's Servant: respond first?", 0));
    assert!(can.iter().any(|c| c.0 == "Crimson Wisps"));
    // after the trigger the spell itself
    let t = play(true, &[Move::Act(0)], "Crimson Wisps");
    assert_eq!(asked(&t).unwrap().0, "Your Expedite is on the stack: respond first?");
    // nothing legal to do, or switched off at the first question: no other
    assert!(!play(true, &[], "").0.halted());
    assert!(!play(true, &[Move::Hold(false), Move::Act(0)], "Crimson Wisps").0.halted());
}
#[test]
fn an_opponents_loki_takes_it_answered() {
    let play = |moves: &[Move]| {
        let mut t = T::of("loki");
        let l = t.put(1, LOKI, 1);
        t.put(1, "Mountain", 1);
        t.put(0, "Spawning Pit", 1);
        let e = t.put(0, "Llanowar Elves", 1);
        for q in &mut t.0.pl { q.hand.clear() }
        t.hand(1, "Expedite");
        t.0.active = 1;
        (t.0.log, t.0.snaps) = (Some(vec![]), Some(vec![]));
        t.0.human = Some(Box::new(Human::new(0, moves.to_vec())));
        t.0.act(1, on(0, 0, e));
        (t, e, l)
    };
    let (t, _, _) = play(&[]);
    let (title, can, _) = asked(&t).unwrap();
    assert_eq!((title.as_str(), can[1].0.as_str()), ("P2 lathliss's Loki, God of Lies would take Llanowar Elves for the turn", "Spawning Pit"));
    let (t, e, _) = play(&[Move::Act(1)]);
    assert!(!t.0.halted() && ctrl(&t, e).is_none() && t.0.pl[0].gy == [t.c("Llanowar Elves")]);
    let (t, e, _) = play(&[Move::Act(0)]);
    assert_eq!((t.0.halted(), ctrl(&t, e)), (false, Some(1)));
}
#[test]
fn the_pilot_uses_the_defector_first() {
    let mut t = T::of("loki");
    t.put(0, "Mountain", 1);
    t.put(0, LOKI, 1);
    let d = t.put(0, "Humble Defector", 1);
    t.0.pl[0].library = vec![t.c("Mountain"); 20];
    t.hand(0, "Expedite");
    t.0.act(0, on(0, 0, d));
    assert_eq!((t.0.pl[0].hand.len(), ctrl(&t, d), t.0.bf[t.0.idx(d).unwrap()].tapped), (3, Some(0), false));
}
#[test]
fn split_second_leaves_no_window() {
    for moves in [vec![], vec![Move::Hold(true)]] {
        let mut t = sit(&moves, 3);
        t.0.human.as_mut().unwrap().hold = !moves.is_empty();
        let d = t.put(0, "Humble Defector", 1);
        t.hand(0, "Siege Smash");
        t.hand(0, "Expedite");
        let k = t.c("Siege Smash");
        let h = t.0.pl[0].hand.iter().position(|&c| c == k).unwrap();
        // (the second mode: +3/+2)
        let a = t.0.actions(0, false).into_iter().find(|a| matches!(*a, Action::At(From::Hand(j), _, id) if j == h && id == d)).unwrap();
        t.0.act(0, a);
        assert!(!t.0.halted(), "{:?}", asked(&t));
        let i = t.0.idx(d).unwrap();
        assert!(t.0.bf[i].p == 5 && t.0.bf[i].kw & HASTE != 0 && t.0.pl[0].hand == [t.c("Expedite")]);
    }
}
#[test]
fn split_second_when_an_opponents_loki_takes_it() {
    let mut t = T::of("loki");
    t.put(1, LOKI, 1);
    t.put(1, "Mountain", 2);
    t.put(0, "Spawning Pit", 1);
    let e = t.put(0, "Llanowar Elves", 1);
    for q in &mut t.0.pl { q.hand.clear() }
    t.hand(1, "Siege Smash");
    t.0.active = 1;
    (t.0.log, t.0.snaps) = (Some(vec![]), Some(vec![]));
    t.0.human = Some(Box::new(Human::new(0, vec![])));
    let a = t.0.actions(1, false).into_iter().find(|a| matches!(*a, Action::At(_, _, id) if id == e)).unwrap();
    t.0.act(1, a);
    assert_eq!((t.0.halted(), ctrl(&t, e)), (false, Some(1)));
}
#[test]
fn using_it_first_is_the_hint_whatever_is_drawn() {
    // the real library: lands and spells, in many orders
    for lands in [1, 3, 5, 8] {
        for seed in 0..12u64 {
            let mut t = sit(&[], lands);
            let lib = T::of("loki").0.pl[0].library.clone();
            assert!(lib.len() > 50);
            t.0.pl[0].library = lib;
            t.0.rng.0 ^= (seed + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15);
            let d = t.put(0, "Humble Defector", 1);
            t.hand(0, "Expedite");
            t.0.act(0, on(0, 0, d));
            assert_eq!(asked(&t).unwrap().2, 1, "{lands} lands, {seed}");
        }
    }
}
#[test]
fn a_window_between_the_triggers() {
    let play = |moves: &[Move]| {
        let mut t = sit(moves, 1);
        t.put(0, "Storm-Kiln Artist", 1);
        t.put(0, "Artist's Talent", 1);
        let d = t.put(0, "Humble Defector", 1);
        t.hand(0, "Expedite");
        t.0.act(0, on(0, 0, d));
        (t, d)
    };
    // (he is used, an opponent chosen; Loki's trigger brings him back, the others still wait)
    let mut m = vec![Move::Hold(true), Move::Act(1), Move::Pick(vec![0])];
    let (t, d) = play(&m);
    let (title, can, _) = asked(&t).unwrap();
    assert_eq!((title.as_str(), &can[1]), ("Triggers of Artist's Talent, Storm-Kiln Artist are on the stack: respond first?", &("Humble Defector".into(), d)));
    assert_eq!((t.0.pl[0].hand.len(), t.0.bf.iter().filter(|m| m.card == t.c("Treasure")).count()), (2, 0));
    m.extend([Move::Act(1), Move::Pick(vec![0])]);
    let (t, d) = play(&m);
    assert_eq!((t.0.pl[0].hand.len(), ctrl(&t, d)), (4, Some(1)));
    // without the switch only where something is untapped again: the next question is the Talent's own
    let (t, _) = play(&[Move::Act(1), Move::Pick(vec![0])]);
    assert!(asked(&t).is_none_or(|a| !a.0.ends_with("respond first?")), "{:?}", asked(&t));
}

#[test]
fn thefts_to_come_count_with_a_keeper() {
    let with = |keeper: Option<&str>, hand: &[&str]| {
        let mut t = table(4, BEAR).0;
        if let Some(k) = keeper { t.put(0, k, 1); }
        for c in hand { t.hand(0, c); }
        t
    };
    let ahead = |keeper, hand: &[&str]| with(keeper, hand).0.loot_ahead(0);
    // each spell that takes a creature is one kept for good; three at most for one Closet
    for k in ["Conjurer's Closet", "Bazaar Trader"] {
        let one = ahead(Some(k), &["Expedite"]);
        assert!(one > 2.0 && ahead(Some(k), &["Expedite", "Crown of Flames"]) > one, "{k}");
        assert_eq!(ahead(Some(k), &["Expedite"; 3]), ahead(Some(k), &["Expedite"; 4]), "{k}");
        // a wheel takes nothing, and what costs a creature has other uses
        assert_eq!(ahead(Some(k), &["Reforge the Soul", "Thud", "Mountain"]), 0.0, "{k}");
    }
    assert_eq!(ahead(None, &["Expedite"]), 0.0);
    // Loki may come back from the command zone; elsewhere he is no help
    let mut t = with(Some("Conjurer's Closet"), &["Expedite"]);
    let loki = t.c(LOKI);
    t.0.bf.retain(|m| m.card != loki);
    t.0.pl[0].cmd_zone = false;
    assert_eq!(t.0.loot_ahead(0), 0.0);
    t.0.pl[0].cmd_zone = true;
    assert!(t.0.loot_ahead(0) > 2.0);
    // the others don't know what he holds
    let score = |hand| { let t = with(Some("Conjurer's Closet"), &[hand]); t.0.score(1, &[0.4, 0.0, 0.3, 0.3]) };
    assert_eq!(score("Expedite"), score("Impolite Entrance"));
}
