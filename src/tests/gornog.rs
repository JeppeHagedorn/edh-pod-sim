//! Cards of gornog.
use super::*;

fn new() -> T { T::of("gornog") }
/// helpers under names of their own: the test modules share T
trait Helpers {
    fn sub(&self, id: u32, s: &str) -> bool;
    fn act(&mut self, id: u32, k: usize);
    fn fights(&mut self) -> usize;
    fn at(&self, id: u32) -> &Perm;
    fn has(&self, cards: &[CardId], name: &str) -> usize;
    fn library(&mut self, p: u8, names: &[&str]);
}
impl Helpers for T {
    fn at(&self, id: u32) -> &Perm { &self.0.bf[self.0.idx(id).unwrap()] }
    fn has(&self, cards: &[CardId], name: &str) -> usize { cards.iter().filter(|&&c| c == self.c(name)).count() }
    /// the library, top card first
    fn library(&mut self, p: u8, names: &[&str]) { self.0.pl[p as usize].library = names.iter().rev().map(|n| self.c(n)).collect() }
    fn sub(&self, id: u32, s: &str) -> bool { self.at(id).subs & db().sub_bit(s) != 0 }
    fn act(&mut self, id: u32, k: usize) {
        let a = *self.0.actions(0, false).iter().find(|a| matches!(a, Action::Ability(i, j, _) if *i == id && *j as usize == k)).expect("not possible");
        self.0.act(0, a);
    }
    /// passes on to the next phases until the turn is over; the number of attacks of this creature's controller
    fn fights(&mut self) -> usize {
        let mut n = 0;
        while self.0.next_phase() { if self.0.phase == Phase::Combat { n += 1 } }
        n
    }
}

#[test]
fn gornog_makes_cowards_that_cannot_block_warriors() {
    let mut t = new();
    let g = t.put(0, "Gornog, the Red Reaper", 1); // 2/3
    let a = t.put(1, "Leyline Tyrant", 1);
    let b = t.put(2, "Leyline Tyrant", 1);
    t.hit(&[(g, 1)]);
    // the trigger makes the only possible blocker a Coward: 2 + 1 damage
    assert_eq!(t.life(1), 37);
    assert!(t.sub(a, "Coward") && !t.sub(a, "Dragon") && !t.sub(b, "Coward"));
    // (the page says so)
    let said = |t: &T, id: u32| t.0.snap().bf.iter().find(|m| m.0 == id).unwrap().13.clone();
    assert_eq!((said(&t, a).as_str(), said(&t, b).as_str()), ("Coward", ""));
    // it lasts
    t.0.end_turn();
    t.0.refresh();
    assert!(t.sub(a, "Coward"));
}
#[test]
fn gornog_triggers_once_per_attacked_player() {
    let mut t = new();
    let g = t.put(0, "Gornog, the Red Reaper", 1);
    let m = t.put(0, "Bloodmark Mentor", 1); // 1/1 Goblin Warrior
    let o = t.put(0, "Ogre Battledriver", 1); // 3/3 Ogre Warrior
    let ids: Vec<u32> = [1, 1, 2].iter().map(|&p| t.put(p, "Leyline Tyrant", 1)).collect();
    t.0.turn = 5;
    t.hit(&[(g, 1), (m, 1), (o, 2)]);
    assert_eq!(ids.iter().filter(|&&i| t.0.idx(i).is_some() && t.sub(i, "Coward")).count(), 2);
}
#[test]
fn boldwyr_cowards_and_warriors_until_end_of_turn() {
    let mut t = new();
    let b = t.put(0, "Boldwyr Intimidator", 1);
    let s = t.put(0, "Goblin Cratermaker", 1);
    let d = t.put(1, "Leyline Tyrant", 1);
    t.put(0, "Mountain", 4);
    t.act(b, 0);
    assert!(t.sub(d, "Coward"));
    assert!(!t.0.can_block(t.at(d), t.at(b).kw));
    let _ = s;
    t.0.end_turn();
    t.0.refresh();
    assert!(t.sub(d, "Dragon") && !t.sub(d, "Coward"));
}
#[test]
fn celebrant_gives_one_more_combat_and_untaps_the_others() {
    let mut t = new();
    let c = t.put(0, "Combat Celebrant", 1); // 4/1
    let o = t.put(0, "Thunderbreak Regent", 1); // 4/4
    t.hit(&[(c, 1), (o, 1)]);
    // the Celebrant doesn't untap: 8, then 4
    assert_eq!(40 * 3 - t.life(1) - t.life(2) - t.life(3), 12);
    assert!(t.at(c).exerted);
}
#[test]
fn relentless_assault_adds_a_combat_and_a_main_phase() {
    let mut t = new();
    t.put(0, "Mountain", 4);
    let a = t.put(0, "Warchief Giant", 1);
    let b = t.put(0, "Goblin Wardriver", 1);
    for id in [a, b] { let i = t.0.idx(id).unwrap(); t.0.bf[i].tapped = true }
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].attacked = true;
    t.0.phase = Phase::Main2;
    t.hand(0, "Relentless Assault");
    t.cast(0);
    // only creatures that attacked untap
    assert!(!t.at(a).tapped && t.at(b).tapped);
    assert!(t.0.next_phase() && t.0.phase == Phase::Combat);
    assert!(t.0.next_phase() && t.0.phase == Phase::Main2);
    assert!(!t.0.next_phase());
}
#[test]
fn extra_combats_cast_in_the_first_main_phase_come_first() {
    let mut t = new();
    t.put(0, "Mountain", 6);
    t.hand(0, "Full Throttle");
    t.cast(0);
    // two additional ones and the usual one
    assert_eq!(t.fights(), 3);
    assert_eq!(t.0.phase, Phase::Main2);
}
#[test]
fn full_throttle_untaps_attackers_every_time() {
    let mut t = new();
    t.put(0, "Mountain", 6);
    t.put(1, "Grand Melee", 1); // it has to attack
    let a = t.put(0, "Thunderbreak Regent", 1);
    t.0.phase = Phase::Main2;
    let i = t.0.idx(a).unwrap();
    (t.0.bf[i].attacked, t.0.bf[i].tapped) = (true, true);
    t.hand(0, "Full Throttle");
    t.cast(0);
    t.0.coming();
    assert_eq!(120 - t.life(1) - t.life(2) - t.life(3), 8);
}
#[test]
fn fury_of_the_horde_for_two_red_cards() {
    let mut t = new();
    t.hand(0, "Fury of the Horde");
    t.hand(0, "Bulk Up");
    t.0.phase = Phase::Main2;
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    t.hand(0, "Sol Ring");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    t.hand(0, "Fling");
    t.cast(1);
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].gone.len()), (1, 2));
    assert_eq!(t.fights(), 1);
}
#[test]
fn grim_reapers_sprint_is_cheaper_after_a_death() {
    let mut t = new();
    let c = t.c("Grim Reaper's Sprint");
    assert_eq!(t.0.spell_cost(0, c, From::Hand(0), 0).mv(), 5);
    let v = t.put(1, "Leyline Tyrant", 1);
    let i = t.0.idx(v).unwrap();
    t.0.kill(i);
    assert_eq!(t.0.spell_cost(0, c, From::Hand(0), 0).mv(), 2);
    let a = t.put(0, "Thunderbreak Regent", 1);
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].tapped = true;
    t.put(0, "Mountain", 2);
    t.hand(0, "Grim Reaper's Sprint");
    t.0.phase = Phase::Main2;
    t.cast(0);
    assert_eq!(t.pt(a), (6, 6));
    assert!(!t.at(a).tapped);
    assert_eq!(t.fights(), 1);
}
#[test]
fn overpowering_attack_freerunning_needs_commander_damage() {
    let mut t = new();
    t.put(0, "Mountain", 3);
    let o = t.put(0, "Thunderbreak Regent", 1);
    let g = t.put(0, "Gornog, the Red Reaper", 1);
    t.hand(0, "Overpowering Attack");
    t.hit(&[(o, 1)]);
    t.0.phase = Phase::Main2;
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    t.hit(&[(g, 1)]);
    t.0.phase = Phase::Main2;
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    t.cast(1);
    assert!(!t.at(o).tapped && !t.at(g).tapped);
}
#[test]
fn great_train_heist_modes() {
    let mut t = new();
    t.put(0, "Mountain", 6);
    let c = t.c("Great Train Heist"); // {R} + {2}{R} / {2} / {R}
    for (x, mv) in [(1, 4), (2, 3), (4, 2), (3, 6), (7, 7)] { assert_eq!(t.0.spell_cost(0, c, From::Hand(0), x).mv(), mv) }
    t.hand(0, "Great Train Heist");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)) && !t.0.legal(0, Action::Cast(From::Hand(0), 7)));
    let a = t.put(0, "Thunderbreak Regent", 1);
    // outside combat: untap, no additional combat
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].tapped = true;
    t.cast(3);
    assert_eq!(t.pt(a).0, 5);
    assert!(!t.at(a).tapped && t.0.extra_combat == 0 && t.0.more.is_empty());
}
#[test]
fn infantry_shield_mobilizes_the_bearers_power() {
    let mut t = new();
    let a = t.put(0, "Thunderbreak Regent", 1); // 4/4
    let s = t.put(0, "Infantry Shield", 1);
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].attached = a;
    t.0.refresh();
    t.hit(&[(a, 1)]);
    assert_eq!(t.life(1), 40 - 4 - 4);
    assert_eq!(t.n(0, "Warrior 1/1"), 4);
    t.0.end_turn();
    t.0.settle();
    assert_eq!(t.n(0, "Warrior 1/1"), 0);
}
#[test]
fn dash_returns_to_hand() {
    let mut t = new();
    t.put(0, "Mountain", 2);
    t.hand(0, "Zurgo Bellstriker");
    t.cast(1);
    t.0.refresh();
    let z = t.0.bf.last().unwrap().id;
    assert!(t.0.can_attack(t.at(z)));
    assert_eq!(t.untapped(0), 1);
    t.0.end_turn();
    t.0.settle();
    assert_eq!(t.has(&t.0.pl[0].hand, "Zurgo Bellstriker"), 1);
}
#[test]
fn flamerush_rider_copies_an_attacker_until_end_of_combat() {
    let mut t = new();
    let r = t.put(0, "Flamerush Rider", 1); // 3/3
    let f = t.put(0, "Thunderbreak Regent", 1); // 4/4
    t.hit(&[(r, 1), (f, 1)]);
    assert_eq!(t.life(1), 40 - 11);
    assert_eq!(t.n(0, "Thunderbreak Regent"), 1);
}
#[test]
fn wardriver_battle_cry_and_headliner_mobilize() {
    let mut t = new();
    let w = t.put(0, "Goblin Wardriver", 1); // 2/2
    let f = t.put(0, "Thunderbreak Regent", 1);
    t.hit(&[(w, 1), (f, 1)]);
    assert_eq!(t.life(1), 40 - 2 - 5);
    let h = t.put(0, "Stadium Headliner", 1); // 1/1
    t.hit(&[(h, 2)]);
    assert_eq!(t.life(2), 40 - 2);
}
#[test]
fn damage_is_doubled_and_tripled() {
    let mut t = new();
    t.put(0, "Gratuitous Violence", 1);
    let f = t.put(0, "Thunderbreak Regent", 1);
    t.hit(&[(f, 1)]);
    assert_eq!(t.life(1), 32);
    t.0.phase = Phase::Main1;
    t.put(0, "Mountain", 5);
    t.hand(0, "Isengard Unleashed");
    t.cast(0);
    let i = t.0.idx(f).unwrap();
    t.0.bf[i].tapped = false;
    t.hit(&[(f, 1)]);
    assert_eq!(t.life(1), 32 - 24);
    t.0.end_turn();
    t.0.begin_turn();
    assert_eq!(t.0.pl[0].times, 1);
}
#[test]
fn violence_does_not_double_a_spell_but_a_scamp() {
    let mut t = new();
    t.put(0, "Gratuitous Violence", 1);
    t.put(0, "Mountain", 2);
    let d = t.put(1, "Lathliss, Dragon Queen", 1); // 6/6
    t.0.pl[1].life = 100;
    t.hand(0, "Fling");
    let f = t.put(0, "Thunderbreak Regent", 1);
    t.cast(f as i32); // 4 damage, not 8
    assert!(t.0.idx(d).is_some());
    assert_eq!(t.n(0, "Thunderbreak Regent"), 0);
}
#[test]
fn fling_kills_a_player() {
    for card in ["Fling", "Kazuul's Fury"] {
        let mut t = new();
        t.put(0, "Mountain", 3);
        t.0.pl[2].life = 4;
        let f = t.put(0, "Thunderbreak Regent", 1);
        t.hand(0, card);
        t.cast(f as i32);
        assert!(t.life(2) <= 0);
    }
}
#[test]
fn spells_with_a_land_on_the_back() {
    let mut t = new();
    t.hand(0, "Kazuul's Fury");
    t.0.act(0, Action::Land(From::Hand(0)));
    let m = t.0.bf.last().unwrap();
    assert!(m.card == t.c("Kazuul's Cliffs") && m.tapped && m.owner == 0);
    // it is the card again when it leaves
    let i = t.0.bf.len() - 1;
    t.0.kill(i);
    assert_eq!(t.has(&t.0.pl[0].gy, "Kazuul's Fury"), 1);
    // no life for a land that isn't needed at once
    t.0.pl[0].land_drops = 1;
    t.hand(0, "Sundering Eruption");
    t.0.act(0, Action::Land(From::Hand(0)));
    assert!(t.0.bf.last().unwrap().tapped);
    assert_eq!(t.life(0), 40);
    t.0.pl[0].land_drops = 1;
    t.hand(0, "Zurgo Bellstriker");
    t.hand(0, "Sundering Eruption");
    t.0.act(0, Action::Land(From::Hand(1)));
    assert!(!t.0.bf.last().unwrap().tapped);
    assert_eq!(t.life(0), 37);
}
#[test]
fn sundering_eruption_replaces_the_land() {
    let mut t = new();
    t.put(0, "Mountain", 3);
    t.put(1, "War Room", 1);
    let d = t.put(1, "Goblin Wardriver", 1);
    let f = t.put(1, "Leyline Tyrant", 1);
    t.library(1, &["Sol Ring", "Mountain"]);
    t.hand(0, "Sundering Eruption");
    t.cast(0);
    assert_eq!((t.n(1, "War Room"), t.n(1, "Mountain")), (0, 1));
    assert!(!t.0.can_block(t.at(d), 0) && t.0.can_block(t.at(f), 0));
}
#[test]
fn cursed_totem_stops_creatures() {
    let mut t = new();
    let k = t.put(0, "Kargan Dragonlord", 1);
    t.put(0, "Mountain", 1);
    assert!(t.0.actions(0, false).iter().any(|a| matches!(a, Action::Ability(i, ..) if *i == k)));
    t.put(0, "Paradise Druid", 1);
    assert_eq!(t.0.mana_available(0), 2);
    t.put(1, "Cursed Totem", 1);
    assert!(!t.0.actions(0, false).iter().any(|a| matches!(a, Action::Ability(i, ..) if *i == k)));
    assert_eq!(t.0.mana_available(0), 1);
}
#[test]
fn dragonlord_levels_up() {
    let mut t = new();
    let k = t.put(0, "Kargan Dragonlord", 1);
    t.put(0, "Mountain", 9);
    assert_eq!((t.pt(k), t.at(k).kw), ((2, 2), 0));
    for _ in 0..4 { t.act(k, 0) }
    assert_eq!(t.pt(k), (4, 4));
    assert!(t.at(k).kw & FLYING != 0 && t.at(k).kw & TRAMPLE == 0);
    for _ in 0..4 { t.act(k, 0) }
    assert_eq!(t.pt(k), (8, 8));
    assert!(t.at(k).kw & TRAMPLE != 0);
}
#[test]
fn gogo_copies_and_is_itself_again() {
    let mut t = new();
    let g = t.put(0, "Gogo, Mysterious Mime", 1);
    let f = t.put(0, "Gornog, the Red Reaper", 1);
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    // both 2/3 +2, and the copy isn't put away by the legend rule
    assert!(t.0.idx(g).is_some() && t.0.idx(f).is_some());
    assert_eq!(t.n(0, "Gornog, the Red Reaper"), 2);
    assert_eq!(120 - t.life(1) - t.life(2) - t.life(3), 8);
    t.0.end_turn();
    assert_eq!(t.n(0, "Gogo, Mysterious Mime"), 1);
}
#[test]
fn grand_melee_forces_attacks_and_blocks() {
    let mut t = new();
    t.put(1, "Grand Melee", 1);
    let a = t.put(0, "Goblin Wardriver", 1);
    let b = t.put(1, "Brighthearth Banneret", 1);
    t.0.phase = Phase::Combat;
    let i = t.0.idx(a).unwrap();
    assert!(t.0.bf[i].kw & MUST_ATTACK != 0);
    t.hit(&[(a, 1)]);
    // the 1/1 had to block the 2/2
    assert!(t.0.idx(b).is_none() && t.life(1) == 40);
}
#[test]
fn saddlebrute_and_warmonger() {
    let mut t = new();
    let a = t.put(0, "Thunderbreak Regent", 1);
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].sick = true;
    assert!(!t.0.can_attack(t.at(a)) || t.at(a).kw & HASTE != 0);
    t.put(1, "Frenzied Saddlebrute", 1);
    t.put(1, "Frontier Warmonger", 1);
    // as though it had haste, but not against the Saddlebrute's controller
    assert!(t.0.can_attack(t.at(a)));
    t.hit(&[(a, 2)]);
    assert_eq!(t.life(2), 36);
    assert!(t.at(a).kw & MENACE != 0);
}
#[test]
fn kazuul_asks_for_three_mana() {
    let mut t = new();
    t.put(1, "Kazuul, Tyrant of the Cliffs", 1);
    let a = t.put(0, "Thunderbreak Regent", 1);
    let b = t.put(0, "Goblin Wardriver", 1);
    t.hit(&[(a, 1), (b, 2)]);
    assert_eq!(t.n(1, "Ogre 3/3"), 1);
    let mut t = new();
    t.put(1, "Kazuul, Tyrant of the Cliffs", 1);
    let a = t.put(0, "Thunderbreak Regent", 1);
    t.put(0, "Mountain", 3);
    t.hit(&[(a, 1)]);
    assert_eq!((t.n(1, "Ogre 3/3"), t.untapped(0)), (0, 0));
}
#[test]
fn overload_and_its_single_target() {
    for (x, left) in [(0, 2), (1, 0)] {
        let mut t = new();
        t.put(0, "Mountain", 4);
        t.put(0, "Sol Ring", 1);
        t.put(1, "Sol Ring", 1);
        t.put(2, "Sol Ring", 2);
        t.hand(0, "Vandalblast");
        t.cast(x);
        assert_eq!(t.n(1, "Sol Ring") + t.n(2, "Sol Ring"), left);
        assert_eq!(t.n(0, "Sol Ring"), 1);
    }
}
#[test]
fn spectacular_showdown_counters_stay() {
    let mut t = new();
    t.put(0, "Mountain", 7);
    let a = t.put(0, "Thunderbreak Regent", 1);
    let b = t.put(1, "Leyline Tyrant", 1);
    t.hand(0, "Spectacular Showdown");
    t.cast(1);
    t.0.refresh();
    for id in [a, b] { assert!(t.at(id).kw & DOUBLE != 0 && t.at(id).goaded == 1) }
    t.0.end_turn();
    t.0.refresh();
    assert!(t.at(b).kw & DOUBLE != 0);
}
#[test]
fn rally_the_horde_goes_on_while_the_last_card_is_a_spell() {
    let mut t = new();
    t.put(0, "Mountain", 6);
    t.library(0, &["Fling", "Mountain", "Bulk Up", "Sol Ring", "Fling", "Mountain", "Fling", "Fling", "Fling"]);
    t.hand(0, "Rally the Horde");
    t.cast(0);
    // 2 nonland cards, then 2 more, and the sixth is a land
    assert_eq!(t.n(0, "Warrior 1/1"), 4);
    assert_eq!(t.0.pl[0].library.len(), 3);
}
#[test]
fn neheb_discards_for_mana_that_stays() {
    let mut t = new();
    let n = t.put(0, "Neheb, Dreadhorde Champion", 1);
    for _ in 0..3 { t.hand(0, "Mountain") }
    // (with more below: a pilot whose library is about to run out doesn't draw)
    let mut cards = vec!["Zurgo Bellstriker", "Goblin Wardriver", "Sol Ring", "Fling"];
    cards.extend(["Mountain"; 20]);
    t.library(0, &cards);
    t.0.pl[0].land_drops = 0;
    t.hit(&[(n, 1)]);
    t.0.phase = Phase::Main2;
    let k = t.has(&t.0.pl[0].gy, "Mountain");
    assert!(k > 0);
    assert_eq!(t.0.pl[0].hand.len(), 3);
    assert_eq!(t.0.mana_available(0), k as i32);
}
#[test]
fn bolt_bend_turns_a_bolt_around() {
    let mut t = new();
    let c = t.c("Bolt Bend");
    assert_eq!(t.0.spell_cost(1, c, From::Hand(0), 0).mv(), 4);
    let f = t.put(1, "Thunderbreak Regent", 1);
    t.0.refresh();
    assert_eq!(t.0.spell_cost(1, c, From::Hand(0), 0).mv(), 1);
    t.put(1, "Mountain", 1);
    t.put(0, "Mountain", 1);
    let own = t.put(0, "Goblin Wardriver", 1);
    t.hand(1, "Bolt Bend");
    t.hand(0, "Lightning Bolt");
    t.cast(0);
    assert!(t.0.idx(f).is_some());
    assert_eq!(t.has(&t.0.pl[1].gy, "Bolt Bend"), 1);
    assert!(t.0.idx(own).is_none() || (0..4).any(|p| t.life(p) < 40));
}
#[test]
fn flare_for_a_creature_copies_a_spell() {
    let mut t = new();
    t.put(0, "Mountain", 5);
    t.hand(0, "Rally the Horde");
    t.hand(0, "Flare of Duplication");
    // a token is no sacrifice
    t.put(0, "Warrior 1/1", 1);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(1), 1)));
}
#[test]
fn ghitu_encampment_attacks_and_is_a_land_again() {
    let mut t = new();
    let g = t.put(0, "Ghitu Encampment", 1);
    t.put(0, "Mountain", 2);
    t.act(g, 0);
    t.0.refresh();
    assert_eq!(t.pt(g), (2, 1));
    assert!(t.sub(g, "Warrior") && t.at(g).types & (CREATURE | LAND) == CREATURE | LAND);
    t.hit(&[(g, 1)]);
    assert_eq!(t.life(1), 38);
    t.0.end_turn();
    t.0.refresh();
    assert!(t.at(g).types & CREATURE == 0);
}
#[test]
fn enlist_adds_the_power_of_a_creature_that_stays_home() {
    let mut t = new();
    let s = t.put(0, "Yavimaya Steelcrusher", 1); // 2/2
    let f = t.put(0, "Thunderbreak Regent", 1); // 4/4
    t.hit(&[(s, 1)]);
    assert_eq!(t.life(1), 34);
    assert!(t.at(f).tapped);
}
#[test]
fn bulk_up_and_pyrophobia() {
    let mut t = new();
    t.put(0, "Mountain", 6);
    let f = t.put(0, "Thunderbreak Regent", 1);
    t.hand(0, "Bulk Up");
    t.cast(0);
    t.0.refresh();
    assert_eq!(t.pt(f), (8, 4));
    let d = t.put(1, "Lathliss, Dragon Queen", 1);
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].csub = Some(db().sub_bit("Coward"));
    t.hand(0, "Pyrophobia");
    t.cast(0);
    t.0.refresh();
    assert!(!t.0.can_block(t.at(d), 0));
}
#[test]
fn greaves_shroud_and_battle_axe() {
    let mut t = new();
    let f = t.put(0, "Thunderbreak Regent", 1);
    let g = t.put(0, "Lightning Greaves", 1);
    let i = t.0.idx(g).unwrap();
    t.0.bf[i].attached = f;
    t.0.refresh();
    let i = t.0.idx(f).unwrap();
    assert!(!t.0.targetable(i, 0) && !t.0.targetable(i, 1));
    t.put(0, "Obsidian Battle-Axe", 1);
    t.put(0, "Mountain", 2);
    t.hand(0, "Goblin Wardriver");
    t.cast(0);
    t.0.refresh();
    let w = t.0.bf.last().unwrap().id;
    assert_eq!(t.pt(w), (4, 3));
}
#[test]
fn disrupt_decorum_and_lovisa() {
    let mut t = new();
    t.put(0, "Mountain", 4);
    let d = t.put(1, "Leyline Tyrant", 1);
    let w = t.put(0, "Goblin Wardriver", 1);
    t.put(1, "Lovisa Coldeyes", 1);
    // each Warrior, whoever controls it
    assert_eq!(t.pt(w), (4, 4));
    t.hand(0, "Disrupt Decorum");
    t.cast(0);
    assert_eq!(t.at(d).goaded, 1);
    assert_eq!(t.at(w).goaded, 0);
}
#[test]
fn the_pilot_keeps_mana_for_a_second_combat() {
    // five mana: Relentless Assault after the attack kills a second player, a creature first doesn't
    let mut t = new();
    t.put(0, "Mountain", 5);
    t.put(0, "Thunderbreak Regent", 3);
    for p in 1..4 {
        t.0.pl[p].life = 12;
        for _ in 0..2 {
            // no blockers now
            let i = { let id = t.put(p as u8, "Lathliss, Dragon Queen", 1); t.0.idx(id).unwrap() };
            t.0.bf[i].tapped = true;
        }
    }
    t.hand(0, "Relentless Assault");
    t.hand(0, "Thunderbreak Regent");
    t.0.finish_turn();
    assert_eq!((1..4).filter(|&p| t.life(p) <= 0).count(), 2);
}
#[test]
fn gornog_pods_are_sound() {
    conserved(["gornog", "lathliss", "giada", "ghalta"], 500..530);
    conserved(["gornog", "zaffai", "sai", "gornog"], 600..620);
}
#[test]
fn a_ritual_waits_for_something_to_pay_for() {
    // Relentless Assault is only cast after the first attack: so is the Mana Geyser that pays for it
    let mut t = new();
    t.put(0, "Mountain", 5);
    t.put(0, "Goblin Wardriver", 1);
    for q in 1..4 { t.put(q, "Mountain", 4); }
    for m in &mut t.0.bf { if m.ctrl != 0 { m.tapped = true } }
    for n in ["Mana Geyser", "Relentless Assault"] { t.hand(0, n); }
    t.0.phase = Phase::Main1;
    t.0.main_phase();
    assert_eq!(t.0.pl[0].hand.len(), 2);
    t.hit(&[]);
    let mut t2 = new();
    t2.put(0, "Mountain", 5);
    t2.hand(0, "Mana Geyser");
    for q in 1..4 { t2.put(q, "Mountain", 4); }
    for m in &mut t2.0.bf { if m.ctrl != 0 { m.tapped = true } }
    t2.0.finish_turn();
    assert_eq!(t2.0.pl[0].hand.len(), 1);
}
#[test]
fn double_strike_for_two_mana_is_cast() {
    // it goads its own creature, which attacks anyway
    let mut t = new();
    t.put(0, "Mountain", 2);
    let g = t.put(0, "Gornog, the Red Reaper", 1);
    t.hand(0, "Spectacular Showdown");
    t.0.finish_turn();
    assert!(t.at(g).kw & DOUBLE != 0);
}
#[test]
fn the_mana_for_another_combat_is_not_spent_in_the_first() {
    // Bonders' Enclave draws a card for four mana during the fight; Relentless Assault afterwards kills a second player
    for (card, used) in [("Relentless Assault", false), ("Mountain", true)] {
        let mut t = new();
        let land = t.put(0, "Bonders' Enclave", 1);
        t.put(0, "Mountain", 3);
        let ids: Vec<(u32, u8)> = (0..3).map(|_| (t.put(0, "Thunderbreak Regent", 1), 1)).collect();
        for p in 1..4 {
            t.0.pl[p].life = 12;
            let i = { let id = t.put(p as u8, "Lathliss, Dragon Queen", 1); t.0.idx(id).unwrap() };
            t.0.bf[i].tapped = true;
        }
        t.0.pl[0].hand.clear();
        t.hand(0, card);
        t.0.phase = Phase::Combat;
        t.0.combat(&ids);
        assert_eq!(t.0.bf[t.0.idx(land).unwrap()].tapped, used, "{card}");
    }
}

#[test]
fn a_dear_creature_does_not_block_the_scamp() {
    // the Scamp 1/1 dies to any blocker, and then deals its power to it: Light-Paws 2/2 would die of both, the Servant 1/3 not
    for (name, blocks) in [("Light-Paws, Emperor's Voice", false), ("Dragonlord's Servant", true)] {
        let mut t = T::of("gornog");
        let a = t.put(1, "Cacophony Scamp", 1);
        t.put(0, name, 1);
        let mut v = vec![(a, 0, vec![])];
        t.0.choose_blocks(0, &mut v);
        assert_eq!(!v[0].2.is_empty(), blocks, "{name}");
    }
}
