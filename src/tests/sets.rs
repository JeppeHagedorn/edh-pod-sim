//! Tests of src/sets.rs, on cards as the converter writes them: `B` of blocks.rs sets up the table.
use super::blocks::B;
use crate::db::*;
use crate::game::*;
use crate::human::*;

// ---- the tests
/// What was sacrificed for the cost, as it last was: with its counters.
#[test]
fn the_price_is_remembered() {
    let mut t = B::new();
    t.lands(0, "Forest", 4);
    let bear = t.put(0, "Grizzly Bears");
    let i = t.0.idx(bear).unwrap();
    t.0.bf[i].counters = 1;
    t.0.refresh();
    let (hand, life) = (t.cards(), t.0.pl[0].life);
    t.cast("Momentous Fall", bear as i32);
    assert!(!t.there(bear));
    assert_eq!((t.cards(), t.0.pl[0].life), (hand + 3, life + 3));
}
/// (Any number of target players): those for whom it is worth it, the rest of the ability once.
#[test]
fn target_players_and_what_follows_once() {
    let mut t = B::new();
    let priest = t.put(0, "Priest of Forgotten Gods");
    t.lands(0, "Forest", 1);
    t.put(0, "Grizzly Bears"); t.put(0, "Grizzly Bears");
    let theirs = [t.put(1, "Grizzly Bears"), t.put(2, "Grizzly Bears")];
    let (hand, life) = (t.cards(), t.0.pl.iter().map(|q| q.life).collect::<Vec<_>>());
    t.act(priest, 0, 0);
    assert_eq!(t.cards(), hand + 1, "one card, not one for each player");
    assert_eq!((0..4).map(|q| life[q] - t.0.pl[q].life).collect::<Vec<_>>(), [0, 2, 2, 2]);
    assert!(theirs.iter().all(|&id| !t.there(id)));
    assert_eq!(t.n(0, "Grizzly Bears"), 0);
}
/// What each player has: "each player who controls a creature with power 4 or greater".
#[test]
fn each_player_who_has_one() {
    let mut t = B::new();
    t.lands(0, "Plains", 4);
    t.put(0, "Hill Giant"); t.put(1, "Craw Wurm"); t.put(1, "Craw Wurm"); t.put(2, "Hill Giant");
    let hands: Vec<usize> = t.0.pl.iter().map(|q| q.hand.len()).collect();
    t.cast("Shatter the Sky", 0);
    assert_eq!((0..4).map(|q| t.0.pl[q].hand.len() - hands[q]).collect::<Vec<_>>(), [0, 1, 0, 0]);
    assert!(!t.0.bf.iter().any(|m| m.types & CREATURE != 0));
}
/// Each creature by its own power, not all of them by the first one's; and nothing happens where there is none.
#[test]
fn for_each_creature_its_own_power() {
    let mut t = B::new();
    t.lands(0, "Mountain", 5);
    t.cast("Double Trouble", 0);
    let mut t = B::new();
    t.lands(0, "Mountain", 5);
    let (a, b, c) = (t.put(0, "Grizzly Bears"), t.put(0, "Craw Wurm"), t.put(1, "Grizzly Bears"));
    t.cast("Double Trouble", 0);
    assert_eq!((t.pt(a), t.pt(b), t.pt(c)), ((4, 2), (12, 4), (2, 2)));
}
/// (If that player controls more creatures than you): the one whose end step it is.
#[test]
fn more_than_you() {
    for (mine, theirs, other, new) in [(1, 2, 0, 1), (1, 1, 5, 0), (2, 1, 0, 0)] {
        let mut t = B::new();
        t.put(0, "Keeper of the Accord");
        for _ in 1..mine { t.put(0, "Grizzly Bears"); }
        for _ in 0..theirs { t.put(1, "Grizzly Bears"); }
        for _ in 0..other { t.put(2, "Grizzly Bears"); }
        t.0.active = 1;
        t.0.end_turn();
        t.0.settle();
        assert_eq!(t.tokens(0, "Soldier"), new, "{mine} against {theirs}");
    }
}
/// Which cards went to the graveyard just now, not which lie there.
#[test]
fn the_cards_that_were_milled() {
    let mut t = B::new();
    t.lands(0, "Swamp", 6);
    for _ in 0..3 { t.grave(0, "Grizzly Bears"); }
    t.top("Forest"); t.top("Grizzly Bears"); t.top("Hill Giant"); t.top("Forest");
    let life: i32 = t.0.pl[1..].iter().map(|q| q.life).sum();
    t.cast("Liliana's Indignation", 4);
    assert_eq!(t.0.pl[1..].iter().map(|q| q.life).sum::<i32>(), life - 4, "two creature cards, two life each");
}
/// Every card of the hand, the spell itself not among them; an empty hand draws nothing.
#[test]
fn as_many_as_were_discarded() {
    let mut t = B::new();
    t.lands(0, "Mountain", 4);
    for _ in 0..3 { t.hand("Forest"); }
    let gy = t.0.pl[0].gy.len();
    t.cast("Fateful Showdown", 0);
    assert_eq!((t.cards(), t.0.pl[0].gy.len()), (3, gy + 4));
    let mut t = B::new();
    t.lands(0, "Mountain", 4);
    t.cast("Fateful Showdown", 0);
    assert_eq!(t.cards(), 0);
}
/// (Lesser mana value) than what was sacrificed, once each turn.
#[test]
fn lesser_than_what_died() {
    let mut t = B::new();
    t.put(0, "Riveteers Ascendancy");
    t.grave(0, "Hill Giant");
    let bear = t.put(0, "Grizzly Bears");
    t.sac(bear);
    assert_eq!(t.n(0, "Hill Giant"), 0, "four isn't less than two");
    let mut t = B::new();
    t.put(0, "Riveteers Ascendancy");
    t.grave(0, "Hill Giant"); t.grave(0, "Grizzly Bears");
    let (a, b) = (t.put(0, "Craw Wurm"), t.put(0, "Craw Wurm"));
    t.sac(a); t.sac(b);
    assert_eq!(t.n(0, "Hill Giant") + t.n(0, "Grizzly Bears"), 1);
    assert!(t.0.bf.iter().filter(|m| t.0.def(m.card).name == "Hill Giant").all(|m| m.tapped));
}
/// A token that is a copy of something with a trigger "if it isn't a token" makes no more of them.
#[test]
fn two_tokens_and_no_more() {
    let mut t = B::new();
    let first = t.enters(0, "Gruff Triplets");
    assert_eq!(t.n(0, "Gruff Triplets"), 3);
    t.kill(first);
    let sizes: Vec<_> = t.0.bf.iter().filter(|m| t.0.def(m.card).name == "Gruff Triplets").map(|m| (m.p, m.counters)).collect();
    assert_eq!(sizes, [(6, 3), (6, 3)]);
}
/// (As long as it's equipped), and what the ability does to the creature that the Equipment has just been attached to.
#[test]
fn equipped() {
    let mut t = B::new();
    let kor = t.put(0, "Kor Duelist");
    assert_eq!(t.at(kor).kw & DOUBLE, 0);
    let sword = t.enters(0, "Coral Sword");
    assert_eq!(t.at(sword).attached, kor);
    assert!(t.at(kor).kw & DOUBLE != 0 && t.at(kor).kw & FIRST != 0);
    assert_eq!(t.pt(kor), (2, 1));
    // (with nothing to go on)
    let mut t = B::new();
    let sword = t.enters(0, "Coral Sword");
    assert_eq!(t.at(sword).attached, 0);
}
/// As many mana as there are different powers.
#[test]
fn different_powers() {
    let mut t = B::new();
    t.put(0, "Loot, the Nexus");
    assert!(t.pays("{R}") && !t.pays("{R}{R}{R}{R}"));
    let was = (1..9).filter(|&g| t.0.can_pay(0, &Cost { g, ..Cost::default() }, None, 0)).count();
    t.put(0, "Craw Wurm"); t.put(0, "Craw Wurm"); t.put(1, "Hill Giant");
    let now = (1..9).filter(|&g| t.0.can_pay(0, &Cost { g, ..Cost::default() }, None, 0)).count();
    assert_eq!(now, was + 1);
}
/// Life lost this turn, whatever was gained since.
#[test]
fn life_lost_this_turn() {
    let mut t = B::new();
    let greven = t.put(0, "Greven, Predator Captain");
    let was = t.pt(greven).0;
    t.0.pl[0].life -= 3;
    t.0.gain(0, 5);
    t.0.refresh();
    assert_eq!(t.pt(greven).0, was + 3);
}
/// Everyone sacrifices; the card that comes back is another one, and only where you had something to give.
#[test]
fn another_card_than_that() {
    let mut t = B::new();
    t.lands(0, "Swamp", 3); t.lands(0, "Forest", 1);
    t.grave(0, "Hill Giant");
    let theirs = t.put(1, "Grizzly Bears");
    t.cast("Rise of the Witch-king", 0);
    assert!(!t.there(theirs) && t.n(0, "Hill Giant") == 0);
    let mut t = B::new();
    t.lands(0, "Swamp", 3); t.lands(0, "Forest", 1);
    t.put(0, "Craw Wurm");
    t.cast("Rise of the Witch-king", 0);
    assert_eq!(t.n(0, "Craw Wurm"), 0, "the same card");
    t.grave(0, "Hill Giant");
    t.lands(0, "Swamp", 3); t.lands(0, "Forest", 1);
    t.put(0, "Grizzly Bears");
    t.cast("Rise of the Witch-king", 0);
    assert_eq!(t.n(0, "Hill Giant") + t.n(0, "Craw Wurm"), 1);
}
/// (Sacrifice it. If you do, return that card): the card that died, not the source.
#[test]
fn the_card_of_the_event_stays_it() {
    let mut t = B::new();
    let e = t.put(0, "Angelic Renewal");
    let wurm = t.put(0, "Craw Wurm");
    t.kill(wurm);
    assert!(!t.there(e) && t.n(0, "Craw Wurm") == 1);
}
/// (If target player has exactly 10 life): the player is chosen before anyone looks.
#[test]
fn a_condition_on_the_target_player() {
    for (life, left) in [(10, 0), (11, 11)] {
        let mut t = B::new();
        t.lands(0, "Mountain", 4);
        t.0.pl[2].life = life;
        t.cast("Hidetsugu's Second Rite", 0);
        t.0.settle();
        assert_eq!(t.0.pl[2].life, left);
    }
}
/// A copy of what has died, as it last was; the copy is a token and makes no other.
#[test]
fn a_copy_of_what_has_gone() {
    let mut t = B::new();
    let s = t.put(0, "Sphinx of False Conclusions");
    t.kill(s);
    assert_eq!(t.n(0, "Sphinx of False Conclusions"), 1);
    let s = t.0.bf.iter().find(|m| t.0.def(m.card).name == "Sphinx of False Conclusions").unwrap().id;
    t.kill(s);
    assert_eq!(t.n(0, "Sphinx of False Conclusions"), 0);
}
/// What was dealt beyond lethal damage: by toughness, by damage that it had already, and nothing where it isn't lethal.
#[test]
fn excess_damage() {
    for (their, dealt, x, new) in [("Hill Giant", 0, 5, 2), ("Hill Giant", 2, 5, 4), ("Hill Giant", 0, 2, 0)] {
        let mut t = B::new();
        t.lands(0, "Mountain", x + 2);
        let giant = t.put(1, their);
        let i = t.0.idx(giant).unwrap();
        t.0.bf[i].dmg = dealt;
        t.cast("Goblin Negotiation", x as i32);
        t.0.settle();
        assert_eq!((t.tokens(0, "Goblin"), t.there(giant)), (new, x < 3), "{dealt} and {x}");
    }
}
/// A token as large as the greatest of the other attackers, attacking the same player; and its size stays.
#[test]
fn an_attacking_token_of_a_size() {
    let mut t = B::new();
    let (lead, wurm) = (t.put(0, "Ghalta and Mavren"), t.put(0, "Craw Wurm"));
    let life = t.0.pl[2].life;
    t.hit(&[(lead, 2), (wurm, 2)]);
    let n = t.tokens(0, "Dinosaur") + t.tokens(0, "Vampire");
    assert_eq!(n, 1);
    if t.tokens(0, "Dinosaur") > 0 { assert_eq!((life - t.0.pl[2].life, t.0.pl[0].life), (24, 40)) }
}
/// A token that counts for itself, for whoever has it.
#[test]
fn a_token_that_says_how_large_it_is() {
    let mut t = B::new();
    t.grave(0, "Grizzly Bears"); t.grave(0, "Grizzly Bears"); t.grave(1, "Hill Giant");
    t.lands(0, "Forest", 6);
    t.cast("Elephant Resurgence", 0);
    t.0.settle();
    let sizes: Vec<(u8, i32, i32)> = t.0.bf.iter().filter(|m| t.0.def(m.card).token).map(|m| (m.ctrl, m.p, m.t)).collect();
    assert_eq!(sizes, [(0, 2, 2), (1, 1, 1)], "those of the other players die at once");
    t.grave(0, "Hill Giant");
    t.0.refresh();
    assert_eq!(t.0.bf.iter().find(|m| m.ctrl == 0 && t.0.def(m.card).token).unwrap().p, 3);
}
/// A card exiled from a graveyard: only a creature card brings the token.
#[test]
fn the_card_that_was_exiled() {
    for (card, new) in [("Grizzly Bears", 1), ("Forest", 0)] {
        let mut t = B::new();
        let e = t.put(0, "Feral Appetite");
        t.lands(0, "Forest", 2);
        t.grave(1, card);
        t.act(e, 0, 0);
        assert_eq!((t.tokens(0, "Pest"), t.0.pl[1].gy.len()), (new, 0));
    }
}
/// (another target creature card from your graveyard): any card there is another one than a permanent, but not the card itself once it lies there.
#[test]
fn another_card_in_the_graveyard() {
    let mut t = B::new();
    let h = t.put(0, "Corpse Hauler");
    t.lands(0, "Swamp", 3);
    assert!(!t.0.legal(0, Action::Ability(h, 0, 0)), "nothing to return");
    t.grave(0, "Grizzly Bears");
    t.act(h, 0, 0);
    assert_eq!((t.cards(), t.0.pl[0].gy.len()), (1, 1));
    let mut t = B::new();
    t.lands(0, "Swamp", 5);
    t.grave(0, "Bonebind Orator");
    let use_it = |t: &B| t.0.actions_of(0, false, true).into_iter().any(|a| !matches!(a, Action::Land(_) | Action::Pass));
    assert!(!use_it(&t), "only itself");
    t.grave(0, "Grizzly Bears");
    assert!(use_it(&t));
}
/// (This or another Dinosaur ... only once each turn): one ability, though the engine has two triggers for it.
#[test]
fn two_triggers_of_one_ability_share_its_limit() {
    // (Pantlaza is mapped by hand: one trigger that notes that it was used; the pilot leaves its last cards alone)
    let mut t = B::new();
    for _ in 0..12 { t.top("Forest"); }
    for _ in 0..3 { t.top("Forest"); t.top("Ranging Raptors"); }
    t.enters(0, "Pantlaza, Sun-Favored");
    assert_eq!(t.n(0, "Ranging Raptors"), 1, "what it finds doesn't find another one");
    t.enters(0, "Ranging Raptors");
    assert_eq!(t.n(0, "Ranging Raptors"), 2);
    // the next turn it does it again
    t.0.end_turn();
    t.my_upkeep();
    t.top("Ranging Raptors");
    t.enters(0, "Ranging Raptors");
    assert_eq!(t.n(0, "Ranging Raptors"), 4);
    let mut t = B::new();
    let m = t.put(0, "MACH-1, Swooping Scoundrel");
    t.0.gain(0, 1);
    t.0.settle();
    let once = t.at(m).used;
    t.0.gain(0, 1);
    t.0.settle();
    assert_eq!((once, t.at(m).used), (1, 1), "the bit of the first one");
}
/// (Sacrifice an artifact or creature ... only once each turn): itself or another, but not both.
#[test]
fn two_prices_of_one_ability_share_its_limit() {
    let mut t = B::new();
    let s = t.put(0, "Chittering Skitterling");
    let bear = t.put(0, "Grizzly Bears");
    t.0.pl[1].poison = 3;
    assert!(t.0.legal(0, Action::Ability(s, 1, 0)));
    t.act(s, 0, bear as i32);
    assert_eq!(t.cards(), 1);
    assert!(!t.0.legal(0, Action::Ability(s, 1, 0)));
}
/// What a sacrifice for the price sets off remembers other things: the spell still knows its own.
#[test]
fn the_price_outlives_what_it_sets_off() {
    for (mikaeus, more) in [(false, (5, 4)), (true, (6, 5))] {
        let mut t = B::new();
        t.lands(0, "Forest", 6);
        if mikaeus { t.put(0, "Mikaeus, the Unhallowed"); }
        let g = t.put(0, "Noxious Gearhulk");
        let angel = t.put(1, "Serra Angel");
        let (hand, life) = (t.cards(), t.0.pl[0].life);
        t.cast("Momentous Fall", g as i32);
        assert_eq!(t.there(angel), !mikaeus, "it comes back and destroys something");
        assert_eq!((t.cards() - hand, t.0.pl[0].life - life), (more.0, more.1 + if mikaeus { 4 } else { 0 }));
    }
    // an artifact that is sacrificed, with the same in between
    for (mikaeus, food) in [(true, "Noxious Gearhulk"), (true, "Craw Wurm"), (false, "Noxious Gearhulk")] {
        let mut t = B::new();
        t.lands(0, "Plains", 1); t.lands(0, "Mountain", 5);
        if mikaeus { t.put(0, "Mikaeus, the Unhallowed"); }
        let g = t.put(0, food);
        t.put(1, "Serra Angel");
        let life = t.0.pl[0].life;
        t.cast("Foundry Helix", g as i32);
        let back = mikaeus && food == "Noxious Gearhulk";
        assert_eq!(t.0.pl[0].life - life, if food == "Noxious Gearhulk" { 4 } else { 0 } + if back { 4 } else { 0 }, "{food}");
    }
}
/// (Exile target card from a graveyard and ...): nothing at all without one.
#[test]
fn nothing_to_exile_nothing_more() {
    for n in 0..2 {
        let mut t = B::new();
        let s = t.put(0, "Armored Scrapgorger");
        for _ in 0..n { t.grave(1, "Hill Giant"); }
        t.lands(0, "Forest", 1);
        t.cast("Grizzly Bears", 0);
        assert_eq!((t.at(s).tapped, t.at(s).charge, t.0.pl[1].gy.len()), (true, n, 0));
    }
}
/// (Destroy target creature defending player controls, then a counter): the counter only if there was one to aim at.
#[test]
fn nobody_there_to_aim_at() {
    for there in [false, true] {
        let mut t = B::new();
        let g = t.put(0, "Grimgrin, Corpse-Born");
        if there { t.put(1, "Hill Giant"); }
        t.put(2, "Hill Giant");
        t.hit(&[(g, 1)]);
        assert_eq!((t.at(g).counters, t.n(1, "Hill Giant"), t.n(2, "Hill Giant")), (there as i32, 0, 1));
        let mut t = B::new();
        if there { t.put(0, "Grizzly Bears"); }
        t.0.log = Some(vec![]);
        t.enters(0, "Stockpiling Celebrant");
        assert_eq!(t.0.log.as_ref().unwrap().iter().any(|l| l.contains("ing Celebrant triggers")), there);
        let mut t = B::new();
        let a = t.put(0, "Giant Space Amoeba");
        if there { t.put(1, "Hill Giant"); }
        t.hit(&[(a, 1)]);
        assert_eq!(t.n(0, "Giant Space Amoeba"), 1 + there as usize);
    }
}
/// Player 1 casts Craw Wurm with `spare` lands to pay with; player 0 has this counterspell and ten lands. The lands it has left.
fn against(card: &str, spare: usize) -> (B, usize) {
    let mut t = B::new();
    t.lands(0, "Island", 5); t.lands(0, "Mountain", 5);
    t.lands(1, "Forest", 6 + spare);
    t.hand(card);
    let c = t.c("Craw Wurm");
    t.0.pl[1].hand.push(c);
    t.0.active = 1;
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    let left = t.0.bf.iter().filter(|m| m.ctrl == 0 && !m.tapped).count();
    (t, left)
}
/// A counterspell with {X}: just more than its victim can pay; all there is where X does more; not at all if they can pay anything.
#[test]
fn counterspells_with_x() {
    for (card, fixed) in [("Syncopate", 1), ("Clash of Wills", 1), ("Condescend", 1), ("Logic Knot", 2)] {
        for spare in [0, 3] {
            let (t, left) = against(card, spare);
            assert_eq!((t.n(1, "Craw Wurm"), t.cards(), left), (0, 0, 10 - fixed - spare - 1), "{card} against {spare}");
        }
        let (t, left) = against(card, 10);
        assert_eq!((t.n(1, "Craw Wurm"), t.cards(), left), (1, 1, 10), "{card}: they could pay");
    }
    let (t, left) = against("Mindswipe", 2);
    assert_eq!((t.n(1, "Craw Wurm"), t.0.pl[1].life, left), (0, t.0.pl[2].life - 8, 0));
    // (with mana value X: exactly that)
    let (t, left) = against("Spell Blast", 0);
    assert_eq!((t.n(1, "Craw Wurm"), left), (0, 3));
}
/// A person is asked for each X, and an X that can be paid doesn't counter it.
#[test]
fn a_person_chooses_x() {
    let play = |moves: Vec<Move>| {
        let mut t = B::new();
        t.lands(0, "Island", 5);
        t.lands(1, "Forest", 8);
        t.0.human = Some(Box::new(Human::new(0, moves)));
        t.hand("Syncopate");
        let c = t.c("Craw Wurm");
        t.0.pl[1].hand.push(c);
        t.0.active = 1;
        t.0.act(1, Action::Cast(From::Hand(0), 0));
        t
    };
    let t = play(vec![]);
    let Some(Ask::Act { choices, hint, .. }) = t.0.human.as_ref().unwrap().ask.clone() else { panic!("no question") };
    assert_eq!((choices.iter().map(|c| c.how.as_str()).collect::<Vec<_>>(), hint), (vec!["", "X = 1", "X = 2", "X = 3", "X = 4"], 3));
    assert_eq!(play(vec![Move::Act(3)]).n(1, "Craw Wurm"), 0);
    let t = play(vec![Move::Act(1)]);
    assert_eq!((t.n(1, "Craw Wurm"), t.cards()), (1, 0));
}
/// An adventure with {X} (Ysgard's Call): as many as can be paid for, or what a person says; then the card waits in exile.
#[test]
fn an_adventure_with_x() {
    let play = |moves: Option<Vec<Move>>| {
        let mut t = B::new();
        t.lands(0, "Plains", 6);
        if let Some(m) = moves { t.0.human = Some(Box::new(Human::new(0, m))) }
        t.cast("Horn of Valhalla", HALF);
        t
    };
    let t = play(None);
    assert_eq!((t.tokens(0, "Soldier"), t.0.pl[0].exile.len()), (4, 1));
    let t = play(Some(vec![Move::Pick(vec![2])]));
    assert_eq!((t.tokens(0, "Soldier"), t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0 && !m.tapped).count()), (2, 2));
}

// ---- whose creature (src/tests/removal.rs), for what watches what it moves
/// Kalitas makes a Vampire of what is destroyed: a creature borrowed for the turn fights first.
#[test]
fn what_is_borrowed_attacks_before_the_ability_that_counts_it() {
    let mut t = B::new();
    t.0.log = Some(vec![]);
    t.lands(0, "Swamp", 3);
    t.0.pl[0].cmd_zone = false;
    // (he stays at home: once he has attacked he is tapped, and the ability can't wait)
    let k = t.put(0, "Kalitas, Bloodchief of Ghet");
    let k = t.0.idx(k).unwrap();
    t.0.bf[k].tkw |= CANT_ATTACK;
    t.0.refresh();
    let id = t.put(1, "Shivan Dragon");
    let i = t.0.idx(id).unwrap();
    t.0.claim(i, 0, true);
    let i = t.0.idx(id).unwrap();
    t.0.bf[i].sick = false;
    let life = |t: &B| (1..4).map(|q| t.0.pl[q].life).sum::<i32>();
    let was = life(&t);
    t.0.main_phase();
    t.0.finish_turn();
    assert!(!t.there(id) && t.tokens(0, "Vampire") == 1 && life(&t) <= was - 5, "{:#?}", t.0.log);
}
/// With only its own creatures there the pilot doesn't cast it; a person may.
#[test]
fn a_spell_that_counts_what_it_destroys_spares_ones_own() {
    let mut t = B::new();
    t.lands(0, "Mountain", 6);
    t.put(0, "Runeclaw Bear");
    t.hand("Cinder Cloud");
    let a = Action::Cast(From::Hand(0), 0);
    assert!(!t.0.legal(0, a));
    t.0.human = Some(Box::new(Human::new(0, vec![])));
    assert!(t.0.legal(0, a));
    t.0.human = None;
    t.put(1, "Shivan Dragon");
    assert!(t.0.legal(0, a));
}
/// A creature of player 1's that player 0 has for this turn, ready to attack.
fn lent(t: &mut B, n: &str) -> u32 {
    let id = t.put(1, n);
    let i = t.0.idx(id).unwrap();
    t.0.claim(i, 0, true);
    let i = t.0.idx(id).unwrap();
    t.0.bf[i].sick = false;
    id
}
/// Up to five target creatures get -1/-1: with nobody else's there it is for none of one's own, though nothing would die of it.
#[test]
fn up_to_five_are_none_of_ones_own() {
    let mut t = B::new();
    t.0.log = Some(vec![]);
    t.0.pl[0].cmd_zone = false;
    let (a, own) = (t.put(0, "Nefashu"), t.put(0, "Shivan Dragon"));
    let i = t.0.idx(own).unwrap();
    t.0.bf[i].tapped = true;
    t.0.phase = Phase::Combat;
    t.0.combats(Some(vec![(a, 1)]));
    let p = |t: &B, id| t.0.bf[t.0.idx(id).unwrap()].p;
    assert_eq!((p(&t, a), p(&t, own)), (5, 5), "{:#?}", t.0.log);
    // (one of theirs: that one, and still none of its own)
    let mut t = B::new();
    t.0.pl[0].cmd_zone = false;
    let (a, theirs) = (t.put(0, "Nefashu"), t.put(1, "Runeclaw Bear"));
    let i = t.0.idx(theirs).unwrap();
    t.0.bf[i].tapped = true;
    t.0.phase = Phase::Combat;
    t.0.combats(Some(vec![(a, 1)]));
    assert_eq!((p(&t, a), p(&t, theirs)), (5, 1));
}
/// What taps "target creature" doesn't tap the one that is borrowed: it attacks somebody else instead.
#[test]
fn what_is_borrowed_is_not_tapped_before_it_attacks() {
    for n in ["Master Decoy", "Timin, Youthful Geist"] {
        let mut t = B::new();
        t.0.log = Some(vec![]);
        t.lands(0, "Plains", 2);
        t.0.pl[0].cmd_zone = false;
        let k = t.put(0, n);
        let k = t.0.idx(k).unwrap();
        t.0.bf[k].tkw |= CANT_ATTACK;
        t.0.refresh();
        lent(&mut t, "Shivan Dragon");
        let was = (1..4).map(|q| t.0.pl[q].life).sum::<i32>();
        t.0.main_phase();
        t.0.finish_turn();
        assert!((1..4).map(|q| t.0.pl[q].life).sum::<i32>() <= was - 5, "{n}: {:#?}", t.0.log);
        // (somebody else's is tapped as ever)
        if n == "Master Decoy" { continue }
        let mut t = B::new();
        t.lands(0, "Plains", 2);
        t.0.pl[0].cmd_zone = false;
        t.put(0, n);
        let (own, id) = (t.put(0, "Shivan Dragon"), t.put(1, "Shivan Dragon"));
        t.0.main_phase();
        t.0.combats(None);
        assert!(t.0.bf[t.0.idx(id).unwrap()].tapped && t.there(own), "{n}");
    }
}
/// Removal that is part of something bigger waits for the attack too: under a number, or as a card is turned face up.
#[test]
fn removal_within_something_else_waits_for_the_attack() {
    for n in ["Vile Requiem", "Skinthinner"] {
        let mut t = B::new();
        t.0.log = Some(vec![]);
        t.lands(0, "Swamp", 8);
        t.0.pl[0].cmd_zone = false;
        if n == "Vile Requiem" {
            let k = t.put(0, n);
            let k = t.0.idx(k).unwrap();
            t.0.bf[k].charge = 1;
        } else { t.cast(n, 1) }
        let id = lent(&mut t, "Shivan Dragon");
        let was = (1..4).map(|q| t.0.pl[q].life).sum::<i32>();
        t.0.main_phase();
        t.0.finish_turn();
        assert!(!t.there(id) && (1..4).map(|q| t.0.pl[q].life).sum::<i32>() <= was - 5, "{n}: {:#?}", t.0.log);
    }
}
