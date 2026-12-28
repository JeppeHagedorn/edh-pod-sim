//! Xyris's deck: what the others draw, wheels and draw steps, tricks for one creature and Zada's copies, split and modal instants,
//! tokens as damage, mana and attackers.
use super::*;
use crate::human::*;

const XYRIS: &str = "Xyris, the Writhing Storm";
const PURPHOROS: &str = "Purphoros, God of the Forge";
const BEAR: &str = "Goblin Anarchomancer"; // 2/2

fn x(lands: &[(&str, usize)]) -> T {
    let mut t = T::of("xyris");
    for q in 0..4 { let c = t.c(if q == 0 { "Forest" } else { "Mountain" }); t.0.pl[q].library = vec![c; 60] }
    for &(n, k) in lands { t.put(0, n, k); }
    t
}
fn commander(t: &mut T) -> u32 { t.0.pl[0].cmd_zone = false; t.put(0, XYRIS, 1) }
fn at(t: &T, id: u32) -> &Perm { &t.0.bf[t.0.idx(id).unwrap()] }
fn begin(t: &mut T, q: u8) { t.0.active = q; t.0.begin_turn() }
fn snakes(t: &T) -> usize { t.n(0, "Snake") }
fn hands(t: &T) -> Vec<usize> { t.0.pl.iter().map(|q| q.hand.len()).collect() }
fn fill(t: &mut T, p: usize, n: usize) { let c = t.c("Mountain"); t.0.pl[p].hand.extend(vec![c; n]) }
fn combo(t: &T, name: &str) -> usize { *t.0.deck(0).combos.iter().find(|&&k| t.0.db.combos[k].name == name).unwrap() }
fn in_gy(t: &T, p: usize, name: &str) -> bool { t.0.pl[p].gy.contains(&t.c(name)) }
fn play(t: &mut T, name: &str, k: i32) {
    t.hand(0, name);
    let a = Action::Cast(From::Hand(t.0.pl[0].hand.len() - 1), k);
    assert!(t.0.legal(0, a), "{name}: not castable");
    t.0.act(0, a);
    t.0.settle();
}
fn can(t: &mut T, name: &str, k: i32) -> bool {
    t.hand(0, name);
    let ok = t.0.legal(0, Action::Cast(From::Hand(t.0.pl[0].hand.len() - 1), k));
    t.0.pl[0].hand.pop();
    ok
}

// ---- the commander
#[test]
fn snakes_for_every_card_but_the_first_of_the_draw_step() {
    let mut t = x(&[]);
    commander(&mut t);
    begin(&mut t, 1);
    assert_eq!((snakes(&t), t.0.pl[1].hand.len()), (0, 1));
    t.0.draw(1, 1);
    t.0.draw(2, 1);
    t.0.draw(0, 3);
    t.0.settle();
    assert_eq!(snakes(&t), 2, "a second card, and a first one outside the own draw step; nothing for her own cards");
}
#[test]
fn a_card_in_the_upkeep_is_not_the_first_of_the_draw_step() {
    let mut t = x(&[]);
    commander(&mut t);
    t.0.draw(1, 1);
    t.0.settle();
    assert_eq!(snakes(&t), 1);
    begin(&mut t, 1);
    assert_eq!(snakes(&t), 1, "the draw of the draw step itself never counts");
}
#[test]
fn both_draw_when_she_hits() {
    let mut t = x(&[]);
    let c = commander(&mut t);
    t.hit(&[(c, 1)]);
    assert_eq!((t.life(1), hands(&t), snakes(&t)), (37, vec![3, 3, 0, 0], 3));
}
#[test]
fn a_trick_on_the_unblocked_commander() {
    let mut t = x(&[("Forest", 1)]);
    let c = commander(&mut t);
    t.hand(0, "Giant Growth");
    t.hit(&[(c, 1)]);
    assert_eq!((t.life(1), hands(&t), snakes(&t)), (34, vec![6, 6, 0, 0], 6));
}

// ---- everybody draws
#[test]
fn windfall_goes_by_the_largest_hand() {
    let mut t = x(&[("Island", 3)]);
    commander(&mut t);
    fill(&mut t, 1, 5);
    fill(&mut t, 2, 2);
    play(&mut t, "Windfall", 0);
    assert_eq!((hands(&t), snakes(&t)), (vec![5; 4], 15));
    assert_eq!(t.0.pl[1].gy.len(), 5);
}
#[test]
fn reforge_the_soul_and_its_miracle() {
    let mut t = x(&[("Mountain", 5)]);
    play(&mut t, "Reforge the Soul", 0);
    assert_eq!(hands(&t), vec![7; 4]);
    // the first card of the turn, for two mana
    let mut t = x(&[("Mountain", 2)]);
    commander(&mut t);
    assert!(!can(&mut t, "Reforge the Soul", 0) && !can(&mut t, "Reforge the Soul", 1), "not from hand");
    let c = t.c("Reforge the Soul");
    t.0.pl[0].library.push(c);
    begin(&mut t, 0);
    assert_eq!((hands(&t), snakes(&t)), (vec![7; 4], 21));
    // the second one isn't
    let mut t = x(&[("Mountain", 2)]);
    t.0.pl[0].library.push(c);
    let f = t.c("Forest");
    t.0.pl[0].library.push(f);
    t.0.draw(0, 2);
    t.0.settle();
    assert_eq!(hands(&t), vec![2, 0, 0, 0]);
}
#[test]
fn wheel_of_fate_is_suspended() {
    let go = |xyris: bool, books: usize| {
        let mut t = x(&[("Mountain", 2)]);
        assert!(!can(&mut t, "Wheel of Fate", 0));
        t.hand(0, "Wheel of Fate");
        let a = t.0.actions(0, false).into_iter().find(|a| !matches!(a, Action::Pass | Action::Land(_))).expect("suspend");
        t.0.act(0, a);
        assert!(t.0.pl[0].hand.is_empty());
        if xyris { commander(&mut t); }
        for k in 1..=4 {
            for q in 0..4 { t.0.pl[q].hand.clear() }
            if k == 4 { for q in 0..4 { t.0.pl[q].library.truncate(books) } }
            begin(&mut t, 0);
            if k < 4 { assert_eq!((t.0.pl[1].hand.len(), snakes(&t)), (0, 0), "upkeep {k}") }
        }
        assert!(t.0.pl[0].suspended.is_empty());
        (t.0.pl[1].hand.len(), snakes(&t), t.0.over)
    };
    assert_eq!(go(true, 40), (7, 21, false));
    assert_eq!(go(true, 5), (0, 0, false), "nobody has seven cards left: it stays in exile");
}
#[test]
fn howling_mine_and_the_puzzle_box() {
    let mut t = x(&[]);
    commander(&mut t);
    let m = t.put(0, "Howling Mine", 1);
    begin(&mut t, 1);
    assert_eq!((t.0.pl[1].hand.len(), snakes(&t)), (2, 1));
    let i = t.0.idx(m).unwrap();
    t.0.bf[i].tapped = true;
    begin(&mut t, 2);
    assert_eq!((t.0.pl[2].hand.len(), snakes(&t)), (1, 1), "tapped: nothing");
    let mut t = x(&[]);
    commander(&mut t);
    t.put(0, "Teferi's Puzzle Box", 1);
    fill(&mut t, 3, 4);
    begin(&mut t, 3);
    assert_eq!((t.0.pl[3].hand.len(), snakes(&t), t.0.pl[3].library.len()), (5, 5, 59));
}
#[test]
fn temple_bell_rings_for_everybody() {
    let mut t = x(&[]);
    commander(&mut t);
    let b = t.put(0, "Temple Bell", 1);
    t.0.act(0, Action::Ability(b, 0, 0));
    t.0.settle();
    assert_eq!((hands(&t), snakes(&t)), (vec![1; 4], 3));
}
#[test]
fn krang_doubles_what_draws_trigger() {
    let mut t = x(&[]);
    commander(&mut t);
    let k = t.put(0, "Krang, the All-Powerful", 1);
    t.0.draw(1, 1);
    t.0.settle();
    assert_eq!((snakes(&t), at(&t, k).counters), (2, 0));
    t.0.draw(1, 2);
    t.0.settle();
    assert_eq!((snakes(&t), at(&t, k).counters), (6, 2), "the second card, his own trigger doubled too; the third one no more");
}
#[test]
fn standstill_is_for_the_opponents_of_whoever_breaks_it() {
    let mut t = x(&[("Forest", 2)]);
    t.put(0, "Standstill", 1);
    t.put(1, "Mountain", 1);
    t.hand(1, "Lightning Bolt");
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    t.0.settle();
    assert_eq!((hands(&t), t.n(0, "Standstill")), (vec![3, 0, 3, 3], 0));
}

// ---- Snakes as damage
#[test]
fn tremors_and_the_god_of_the_forge() {
    let mut t = x(&[("Mountain", 3)]);
    commander(&mut t);
    let p = t.put(0, PURPHOROS, 1);
    t.put(0, "Impact Tremors", 1);
    assert_eq!(at(&t, p).types & CREATURE, 0, "devotion 3");
    t.0.draw(1, 1);
    t.0.settle();
    assert_eq!((t.life(1), t.life(2), t.life(3)), (37, 37, 37));
    t.put(0, "Shared Animosity", 1);
    assert_eq!(at(&t, p).types & CREATURE, 0, "his R, the Tremors, Xyris, the Animosity: 4");
    t.put(0, BEAR, 1);
    assert_ne!(at(&t, p).types & CREATURE, 0, "devotion 5");
    t.0.act(0, Action::Ability(p, 0, 0));
    assert_eq!(t.pt(p), (7, 5));
}
fn ready(t: &mut T, god: bool, wheel: bool) {
    commander(t);
    if god { t.hand(0, PURPHOROS) }
    if wheel { t.hand(0, "Reforge the Soul") }
}
#[test]
fn a_wheel_kills_the_table() {
    let k = "Xyris + Purphoros + Reforge the Soul";
    let mut t = x(&[("Mountain", 9)]);
    ready(&mut t, true, true);
    let c = combo(&t, k);
    assert!(t.0.combo_ready(0, c));
    t.0.main_phase();
    assert!(t.0.over && t.0.pl[0].alive, "21 Snakes, 42 damage each");
    // too little mana; no god; no wheel; no commander
    let mut t = x(&[("Mountain", 8)]);
    ready(&mut t, true, true);
    assert!(!t.0.combo_ready(0, c));
    for (god, wheel) in [(false, true), (true, false)] {
        let mut t = x(&[("Mountain", 9)]);
        ready(&mut t, god, wheel);
        assert!(!t.0.combo_ready(0, c));
    }
    let mut t = x(&[("Mountain", 9)]);
    t.hand(0, PURPHOROS);
    t.hand(0, "Reforge the Soul");
    assert!(!t.0.combo_ready(0, c));
}
#[test]
fn tremors_with_windfall_and_krang() {
    let mut t = x(&[("Mountain", 2), ("Island", 3)]);
    commander(&mut t);
    t.put(0, "Krang, the All-Powerful", 1);
    t.hand(0, "Impact Tremors");
    t.hand(0, "Windfall");
    fill(&mut t, 1, 7);
    assert!(t.0.combo_ready(0, combo(&t, "Xyris + Impact Tremors + Windfall")));
    t.0.main_phase();
    assert!(t.0.over && t.0.pl[0].alive, "42 Snakes, 42 damage each");
}
#[test]
fn the_wheel_is_countered() {
    let mut t = x(&[("Mountain", 9)]);
    t.put(0, PURPHOROS, 1);
    ready(&mut t, false, true);
    t.put(2, "Island", 2);
    t.hand(2, "Counterspell");
    t.0.main_phase();
    assert!(!t.0.over && t.0.pl[2].hand.is_empty());
    assert_eq!((snakes(&t), t.n(0, PURPHOROS)), (0, 1));
    // the god is countered: the chain ends there
    let mut t = x(&[("Mountain", 9)]);
    ready(&mut t, true, true);
    t.put(2, "Island", 2);
    t.hand(2, "Counterspell");
    t.0.act(0, Action::Combo(combo(&t, "Xyris + Purphoros + Reforge the Soul")));
    assert!(!t.0.over && in_gy(&t, 0, PURPHOROS) && t.life(1) == 40 && t.0.pl[0].hand.len() == 1);
}

// ---- Snakes as mana, attackers, tax collectors
#[test]
fn the_altar_pays_with_tokens() {
    let mut t = x(&[("Mountain", 1)]);
    t.0.pl[0].cmd_zone = false;
    let a = t.put(0, "Ashnod's Altar", 1);
    t.put(0, "Snake", 5);
    t.hand(0, PURPHOROS);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    let c = combo(&t, "tokens for mana");
    assert!(t.0.combo_ready(0, c));
    t.0.act(0, Action::Combo(c));
    assert_eq!((snakes(&t), t.n(0, PURPHOROS), t.0.pl[0].pool[5]), (3, 1, 1), "two of them are enough");
    t.0.act(0, Action::Ability(a, 0, 0));
    assert_eq!((snakes(&t), t.0.pl[0].pool[5]), (2, 3));
    // nothing to cast: no token is lost
    t.0.act(0, Action::Combo(c));
    assert_eq!(snakes(&t), 2);
    let mut t = x(&[]);
    t.put(0, "Snake", 5);
    assert!(!t.0.combo_ready(0, c));
    t.put(0, "Ashnod's Altar", 1);
    t.0.bf.retain(|m| m.card != db().index["Snake"]);
    assert!(!t.0.combo_ready(0, c));
}
#[test]
fn many_attack_together() {
    let mut t = x(&[]);
    t.put(0, "Shared Animosity", 1);
    let b = t.put(0, BEAR, 1);
    let mut a = vec![(b, 1)];
    for _ in 0..3 { a.push((t.put(0, "Snake", 1), 1)) }
    t.hit(&a);
    assert_eq!(t.life(1), 40 - 2 - 9, "three Snakes for 3 each, the Goblin alone");
    let mut t = x(&[]);
    t.put(0, "Beastmaster Ascension", 1);
    let a: Vec<(u32, u8)> = (0..7).map(|_| (t.put(0, "Snake", 1), 1)).collect();
    t.hit(&a);
    assert_eq!(t.life(1), 40 - 42);
}
#[test]
fn junk_winder_ties_down() {
    let mut t = x(&[("Island", 4)]);
    t.put(0, "Snake", 3);
    t.put(1, "Sol Ring", 1);
    play(&mut t, "Junk Winder", 0);
    let r = t.0.bf.iter().find(|m| m.card == t.c("Sol Ring")).unwrap().id;
    assert!(!at(&t, r).tapped, "she is no token herself");
    let s = t.c("Snake");
    t.0.enter(s, 0, 0, 0, false, false, None);
    t.0.settle();
    assert!(at(&t, r).tapped);
    begin(&mut t, 1);
    assert!(at(&t, r).tapped);
    begin(&mut t, 1);
    assert!(!at(&t, r).tapped);
}
#[test]
fn itlimoc() {
    let mut t = x(&[("Forest", 3)]);
    let b = t.c(BEAR);
    t.0.pl[0].library.push(b);
    play(&mut t, "Growing Rites of Itlimoc", 0);
    assert!(t.0.pl[0].hand.contains(&b));
    t.put(0, "Snake", 3);
    t.0.end_turn();
    assert_eq!(t.n(0, "Growing Rites of Itlimoc"), 1);
    t.0.active = 0;
    t.put(0, "Snake", 2);
    t.0.end_turn();
    assert_eq!((t.n(0, "Growing Rites of Itlimoc"), t.n(0, "Itlimoc, Cradle of the Sun")), (0, 1));
}

// ---- one creature
#[test]
fn zada_shares() {
    let mut t = x(&[("Forest", 1)]);
    let z = t.put(0, "Zada, Hedron Grinder", 1);
    let (b, s) = (t.put(0, BEAR, 1), t.put(0, "Snake", 1));
    let theirs = t.put(1, BEAR, 1);
    t.hand(0, "Giant Growth");
    t.hit(&[(z, 1), (b, 1), (s, 1)]);
    assert!(t.0.pl[0].hand.is_empty());
    // (their 2/2 may have blocked)
    assert!([z, b, s].iter().filter_map(|&i| t.0.idx(i)).all(|i| { let m = &t.0.bf[i]; m.p >= 4 }), "all of them have grown");
    if t.0.idx(theirs).is_some() { assert_eq!(t.pt(theirs), (2, 2)) }
}
#[test]
fn zada_needs_to_be_the_target() {
    let mut t = x(&[("Forest", 1)]);
    let (z, b) = (t.put(0, "Zada, Hedron Grinder", 1), t.put(0, BEAR, 1));
    // the engine asks for the target as the spell is cast
    t.0.human = Some(Box::new(Human::new(0, vec![])));
    let mut h = x(&[("Forest", 1)]);
    let ids = (h.put(0, "Zada, Hedron Grinder", 1), h.put(0, BEAR, 1));
    assert_eq!((z, b), ids);
    h.hand(0, "Giant Growth");
    let mut hum = Human::new(0, vec![]);
    hum.auto = Some((Auto::Hints, vec![]));
    h.0.human = Some(Box::new(hum));
    h.0.act(0, Action::Cast(From::Hand(0), 0));
    let asks = h.0.human.as_ref().unwrap().auto.as_ref().unwrap().1.clone();
    let Some(Ask::Pick { options, .. }) = asks.first() else { panic!("{asks:?}") };
    let k = options.iter().position(|o| o.card == Some(h.c(BEAR))).unwrap();
    t.hand(0, "Giant Growth");
    t.0.human = Some(Box::new(Human::new(0, vec![Move::Pick(vec![k])])));
    t.0.act(0, Action::Cast(From::Hand(0), 0));
    assert_eq!((t.pt(z), t.pt(b)), ((3, 3), (5, 5)));
}
#[test]
fn how_much_each_trick_gives() {
    let one = |name: &str, lands: &[(&str, usize)], k: i32, landed: i32| {
        let mut t = x(lands);
        let c = commander(&mut t);
        t.0.pl[0].landed = landed;
        t.hand(0, name);
        t.0.phase = Phase::Combat;
        assert!(t.0.legal(0, Action::Cast(From::Hand(0), k)), "{name}");
        t.0.act(0, Action::Cast(From::Hand(0), k));
        let m = at(&t, c);
        (m.p, m.t, m.kw, t.0.pl[0].life)
    };
    let pt = |r: (i32, i32, u64, i32)| (r.0, r.1);
    let g = [("Forest", 4), ("Island", 1)];
    assert_eq!(pt(one("Groundswell", &g, 0, 0)), (5, 7));
    assert_eq!(pt(one("Groundswell", &g, 0, 1)), (7, 9));
    assert_eq!(pt(one("Might of the Masses", &g, 0, 0)), (4, 6));
    let r = one("Chorus of Might", &g, 0, 0);
    assert_eq!((r.0, r.1, r.2 & TRAMPLE), (4, 6, TRAMPLE));
    assert_eq!(pt(one("Tyvar's Stand", &g, 3, 0)), (6, 8));
    let r = one("Mutagenic Growth", &[], 0, 0);
    assert_eq!((r.0, r.1, r.3), (5, 7, 38), "for 2 life");
    let r = one("Gaea's Gift", &g, 0, 0);
    assert!(r.0 == 4 && r.2 & (HEXPROOF | INDESTRUCTIBLE | REACH | TRAMPLE) == HEXPROOF | INDESTRUCTIBLE | REACH | TRAMPLE);
    assert_eq!(pt(one("Snakeskin Veil", &g, 0, 0)), (4, 6));
    assert_eq!(pt(one("Blossoming Defense", &g, 0, 0)), (5, 7));
    assert_eq!(pt(one("Simic Charm", &g, 1, 0)), (6, 8));
    assert_eq!(pt(one("Origin of Metalbending", &g, 2, 0)), (4, 6));
}
#[test]
fn invigorate_for_an_opponents_life() {
    let mut t = x(&[]);
    let c = commander(&mut t);
    assert!(!can(&mut t, "Invigorate", 1));
    t.put(0, "Forest", 1);
    let i = t.0.bf.iter().position(|m| m.card == db().index["Forest"]).unwrap();
    t.0.bf[i].tapped = true;
    t.0.pl[2].life = 10;
    play(&mut t, "Invigorate", 1);
    assert_eq!(t.pt(c), (7, 9));
    assert_eq!((1..4).map(|q| t.life(q)).sum::<i32>(), 93);
}
#[test]
fn yavimaya_makes_forests() {
    let mut t = x(&[("Mountain", 1), ("Yavimaya, Cradle of Growth", 1)]);
    commander(&mut t);
    assert!(can(&mut t, "Invigorate", 1) && can(&mut t, "Rampant Growth", 0), "every land taps for green");
    play(&mut t, "Rampant Growth", 0);
    t.put(1, "Mountain", 1);
    t.put(1, BEAR, 1);
    t.hand(1, "Giant Growth");
    assert!(t.0.legal(1, Action::Cast(From::Hand(0), 0)), "theirs too");
}
#[test]
fn saved_in_response() {
    for (name, extra) in [("Blossoming Defense", 2), ("Snakeskin Veil", 1), ("Tyvar's Stand", 0), ("Heroic Intervention", 0), ("Simic Charm", 0), ("Gaea's Gift", 1)] {
        let mut t = x(&[("Forest", 1), ("Island", 1)]);
        let c = commander(&mut t);
        t.hand(0, name);
        t.put(1, "Swamp", 2);
        t.hand(1, "Go for the Throat");
        t.0.active = 1;
        t.0.act(1, Action::Cast(From::Hand(0), 0));
        assert!(t.0.idx(c).is_some() && t.0.pl[0].hand.is_empty(), "{name}");
        assert_eq!(t.pt(c), (3 + extra, 5 + extra), "{name}");
    }
}

// ---- modes and halves
#[test]
fn armed_and_dangerous() {
    let mut t = x(&[("Mountain", 2)]);
    let c = commander(&mut t);
    assert!(can(&mut t, "Armed", 1) && !can(&mut t, "Armed", 2) && !can(&mut t, "Armed", 3));
    play(&mut t, "Armed", 1);
    assert!(t.pt(c) == (4, 6) && at(&t, c).kw & DOUBLE != 0);
    t.hit(&[(c, 1)]);
    assert_eq!((t.life(1), hands(&t), snakes(&t)), (32, vec![8, 8, 0, 0], 8));
    // six mana for both halves, five are too few
    let mut t = x(&[("Mountain", 2), ("Forest", 3)]);
    commander(&mut t);
    assert!(can(&mut t, "Armed", 2) && !can(&mut t, "Armed", 3));
    t.put(0, "Forest", 1);
    assert!(can(&mut t, "Armed", 3));
}
#[test]
fn everybody_blocks_the_dangerous_one() {
    let mut t = x(&[("Forest", 4)]);
    let s = t.put(0, "Snake", 1);
    let mut a = vec![(s, 1)];
    for _ in 0..3 { a.push((t.put(0, BEAR, 1), 1)) }
    t.put(1, BEAR, 3);
    play(&mut t, "Armed", 2);
    assert_ne!(at(&t, s).kw & LURE, 0);
    t.hit(&a);
    assert_eq!((t.life(1), t.0.idx(s), t.n(1, BEAR)), (34, None, 3 - 0), "the others get through");
}
#[test]
fn decisive_denial() {
    let mut t = x(&[]);
    t.put(0, "Forest", 1);
    t.put(0, "Island", 1);
    commander(&mut t);
    let b = t.put(1, BEAR, 1);
    t.hand(0, "Decisive Denial");
    let a = Action::Cast(From::Hand(0), HALF);
    assert!(t.0.actions(0, false).contains(&a) && !t.0.actions(0, false).contains(&Action::Cast(From::Hand(0), 0)));
    t.0.act(0, a);
    assert!(t.0.idx(b).is_none() && in_gy(&t, 0, "Decisive Denial"), "a fight, and into the graveyard");
    let counter = |lands: usize| {
        let mut t = x(&[("Forest", 1), ("Island", 1)]);
        t.0.active = 1;
        for q in 1..4 { t.put(q, BEAR, 1); }
        commander(&mut t);
        t.put(1, "Mountain", lands);
        t.hand(0, "Decisive Denial");
        t.hand(1, "Blasphemous Act");
        t.0.act(1, Action::Cast(From::Hand(0), 0));
        (t.0.pl[0].hand.len(), t.n(2, BEAR))
    };
    assert_eq!((counter(5), counter(8)), ((0, 1), (1, 0)), "they can't pay 3 more; they could");
}
#[test]
fn force_of_will_for_a_blue_card() {
    let go = |blue: bool, life: i32| {
        let mut t = x(&[]);
        let c = commander(&mut t);
        t.0.pl[0].life = life;
        t.0.active = 1;
        t.put(1, "Mountain", 9);
        t.hand(0, "Force of Will");
        t.hand(0, if blue { "Windfall" } else { "Cultivate" });
        t.hand(1, "Blasphemous Act");
        t.0.act(1, Action::Cast(From::Hand(0), 0));
        (t.0.idx(c).is_some(), t.0.pl[0].hand.len(), t.0.pl[0].life)
    };
    assert_eq!(go(true, 40), (true, 0, 39));
    assert_eq!(go(false, 40), (false, 2, 40));
}
#[test]
fn wildspeaker_and_origin() {
    let mut t = x(&[("Forest", 5)]);
    commander(&mut t);
    play(&mut t, "Return of the Wildspeaker", 1);
    assert_eq!(t.0.pl[0].hand.len(), 3);
    let mut t = x(&[("Forest", 5)]);
    let c = commander(&mut t);
    play(&mut t, "Return of the Wildspeaker", 2);
    assert_eq!(t.pt(c), (6, 8));
    let mut t = x(&[("Forest", 2)]);
    t.put(1, "Sol Ring", 1);
    play(&mut t, "Origin of Metalbending", 1);
    assert_eq!(t.n(1, "Sol Ring"), 0);
}

// ---- lands, mana, the rest
#[test]
fn secret_tunnel_for_two_of_a_kind() {
    let mut t = x(&[("Forest", 4)]);
    let u = t.put(0, "Secret Tunnel", 1);
    let (a, b) = (t.put(0, "Snake", 1), t.put(0, "Snake", 1));
    let g = t.put(0, BEAR, 1);
    t.0.act(0, Action::Ability(u, 0, 0));
    assert!([a, b].iter().all(|&i| at(&t, i).kw & UNBLOCKABLE != 0) && at(&t, g).kw & UNBLOCKABLE == 0);
    let mut t = x(&[("Forest", 4)]);
    let u = t.put(0, "Secret Tunnel", 1);
    let (a, b) = (t.put(0, "Snake", 1), commander(&mut t));
    t.0.act(0, Action::Ability(u, 0, 0));
    assert!([a, b].iter().all(|&i| at(&t, i).kw & UNBLOCKABLE != 0), "Xyris is a Snake too");
}
#[test]
fn enduring_vitality_stays_as_an_enchantment() {
    let mut t = x(&[]);
    let v = t.put(0, "Enduring Vitality", 1);
    t.put(0, "Snake", 2);
    assert!(can(&mut t, "Impact Tremors", 0), "Snakes tap for mana");
    let i = t.0.idx(v).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert_eq!(t.n(0, "Enduring Vitality"), 1);
    let m = t.0.bf.iter().find(|m| m.card == t.c("Enduring Vitality")).unwrap();
    assert!(m.types & CREATURE == 0 && m.types & ENCHANTMENT != 0);
    assert!(can(&mut t, "Impact Tremors", 0));
    let i = t.0.bf.iter().position(|m| m.card == t.c("Enduring Vitality")).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert_eq!(t.n(0, "Enduring Vitality"), 0, "it was no creature");
}
#[test]
fn spellskite_takes_the_shot() {
    let mut t = x(&[]);
    let c = commander(&mut t);
    t.put(0, "Spellskite", 1);
    t.put(1, "Plains", 1);
    t.0.active = 1;
    t.hand(1, "Swords to Plowshares");
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert!(t.0.idx(c).is_some());
    assert_eq!((t.n(0, "Spellskite"), t.0.pl[0].life), (0, 38), "2 life for it, none for its power");
}
#[test]
fn ramp() {
    for (name, there, hand) in [("Cultivate", 1, 1), ("Kodama's Reach", 1, 1), ("Rampant Growth", 1, 0), ("Shared Roots", 1, 0), ("Farseek", 1, 0)] {
        let mut t = x(&[("Forest", 3)]);
        let m = t.c("Mountain");
        t.0.pl[0].library.push(m);
        play(&mut t, name, 0);
        assert_eq!((t.0.bf.len(), t.0.pl[0].hand.len()), (3 + there, hand), "{name}");
        assert!(t.0.bf.last().unwrap().tapped);
    }
    let mut t = x(&[("Forest", 1), ("Island", 2)]);
    play(&mut t, "Joint Exploration", 1);
    assert_eq!((t.0.pl[0].hand.len(), t.0.bf.len()), (0, 4));
}
#[test]
fn xyris_games_are_sound() {
    conserved(["xyris", "gisa", "sai", "hermes"], 0..12);
    conserved(["xyris", "sidisi", "brago", "shigeki"], 20..30);
    conserved(["xyris"; 4], 40..50);
}

// ---- --- xyris and ivy: the cards of the whole list
#[test]
fn three_more_wheels() {
    let mut t = x(&[("Mountain", 3)]);
    commander(&mut t);
    fill(&mut t, 2, 3);
    play(&mut t, "Wheel of Fortune", 0);
    assert_eq!((hands(&t), snakes(&t), t.0.pl[2].gy.len()), (vec![7; 4], 21, 3));
    // Winds of Change: into the library, not the graveyard, and each as many as they had
    let mut t = x(&[("Mountain", 1)]);
    commander(&mut t);
    for (q, n) in [(0, 2), (1, 4), (3, 1)] { fill(&mut t, q, n) }
    play(&mut t, "Winds of Change", 0);
    assert_eq!((hands(&t), snakes(&t)), (vec![2, 4, 0, 1], 5));
    assert!(t.0.pl[1].gy.is_empty() && t.0.pl[1].library.len() == 60);
    // Burning Inquiry: everybody discards three, whatever they had
    let mut t = x(&[("Mountain", 1)]);
    commander(&mut t);
    fill(&mut t, 1, 2);
    play(&mut t, "Burning Inquiry", 0);
    assert_eq!((hands(&t), snakes(&t)), (vec![0, 2, 0, 0], 9));
    assert_eq!((1..4).map(|q| t.0.pl[q].gy.len()).collect::<Vec<_>>(), [3, 3, 3]);
}
#[test]
fn the_archivist_wheels_by_the_largest_hand() {
    let mut t = x(&[("Island", 1)]);
    commander(&mut t);
    let a = t.put(0, "Jace's Archivist", 1);
    fill(&mut t, 0, 1);
    fill(&mut t, 3, 5);
    t.0.act(0, Action::Ability(a, 0, 0));
    t.0.settle();
    assert_eq!((hands(&t), snakes(&t)), (vec![5; 4], 15));
    assert!(at(&t, a).tapped && t.untapped(0) == 16, "the Island, the Archivist; Xyris and fifteen Snakes don't tap");
}
#[test]
fn arcane_denial_gives_cards_in_the_next_upkeep() {
    let mut t = x(&[("Island", 2)]);
    t.0.pl[0].cmd_zone = false;
    t.put(0, BEAR, 3);
    t.put(1, "Mountain", 9);
    t.0.active = 1;
    t.hand(0, "Arcane Denial");
    t.hand(1, "Blasphemous Act");
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    t.0.settle();
    assert_eq!((t.n(0, BEAR), hands(&t)), (3, vec![0; 4]));
    begin(&mut t, 2);
    assert_eq!(hands(&t), vec![1, 2, 1, 0]);
    begin(&mut t, 3);
    assert_eq!(hands(&t), vec![1, 2, 1, 1], "once only");
}
#[test]
fn spell_snare_sees_two() {
    let go = |card: &str| {
        let mut t = x(&[("Island", 1)]);
        t.put(0, BEAR, 1);
        t.put(1, "Swamp", 4);
        t.put(1, "Mountain", 9);
        t.0.active = 1;
        t.hand(0, "Spell Snare");
        t.hand(1, card);
        t.0.act(1, Action::Cast(From::Hand(0), 0));
        (t.n(0, BEAR), t.0.pl[0].hand.len())
    };
    assert_eq!(go("Go for the Throat"), (1, 0));
    assert_eq!(go("Blasphemous Act"), (0, 1));
}
#[test]
fn seven_cards_for_a_spell() {
    let mut t = x(&[]);
    commander(&mut t);
    t.put(0, "Forced Fruition", 1);
    t.put(1, "Forest", 1);
    t.hand(1, "Llanowar Elves");
    t.0.active = 1;
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    t.0.settle();
    assert_eq!((t.0.pl[1].hand.len(), snakes(&t)), (7, 7));
    t.put(0, "Forest", 1);
    play(&mut t, "Giant Growth", 0);
    assert_eq!(hands(&t)[0], 0, "not for its controller");
}
#[test]
fn whoever_draws_is_hurt() {
    let mut t = x(&[]);
    let n = t.put(0, "Razorkin Needlehead", 1);
    t.put(0, "Scrawling Crawler", 1);
    let first = |t: &T| at(t, n).kw & FIRST != 0;
    assert!(first(&t));
    begin(&mut t, 1);
    assert_eq!((t.life(1), t.life(2), first(&t)), (38, 40, false), "the draw of the turn as well");
    begin(&mut t, 0);
    assert_eq!((t.life(1), t.life(2), t.life(0), hands(&t)), (36, 38, 40, vec![2, 2, 1, 1]));
    assert!(first(&t));
}
#[test]
fn the_roastmaster_counts_creatures() {
    let mut t = x(&[]);
    commander(&mut t);
    t.put(0, "Witty Roastmaster", 1);
    t.0.draw(2, 2);
    t.0.settle();
    assert_eq!((t.life(1), t.life(2), t.life(0)), (38, 38, 40));
    let c = t.c(BEAR);
    t.0.enter(c, 1, 1, 0, false, false, None);
    t.0.settle();
    assert_eq!(t.life(1), 38, "theirs don't");
}
#[test]
fn a_card_for_each_snake() {
    let mut t = x(&[]);
    commander(&mut t);
    t.put(0, "Kindred Discovery", 1);
    t.0.draw(1, 3);
    t.0.settle();
    assert_eq!((snakes(&t), t.0.pl[0].hand.len()), (3, 3));
    let i = t.0.bf.iter().position(|m| m.card == t.c("Snake")).unwrap();
    t.0.bf[i].sick = false;
    let (s, b) = (t.0.bf[i].id, t.put(0, BEAR, 1));
    t.hit(&[(s, 1), (b, 1)]);
    assert_eq!(t.0.pl[0].hand.len(), 4, "the Goblin is no Snake");
    // Lotus Cobra is
    let c = t.c("Lotus Cobra");
    t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.settle();
    assert_eq!(t.0.pl[0].hand.len(), 5);
}
#[test]
fn mana_for_a_land() {
    let mut t = x(&[]);
    t.put(0, "Lotus Cobra", 1);
    t.hand(0, "Forest");
    t.hand(0, "Goblin Anarchomancer");
    t.0.act(0, Action::Land(From::Hand(0)));
    t.0.settle();
    assert_eq!(t.0.pl[0].pool.iter().sum::<i32>(), 1);
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)), "a Forest and the red mana of the Cobra");
}
#[test]
fn the_elf_in_hand_is_mana() {
    let mut t = x(&[("Mountain", 1)]);
    t.hand(0, "Elvish Spirit Guide");
    t.hand(0, BEAR);
    let a = t.0.actions_of(0, false, true).into_iter().find(|a| matches!(a, Action::HandAbility(..))).expect("exile it");
    t.0.act(0, a);
    assert_eq!((t.0.pl[0].pool[4], t.0.pl[0].hand.len(), t.0.pl[0].gy.len()), (1, 1, 0));
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)));
}
#[test]
fn mystical_tutor_puts_it_on_top() {
    let mut t = x(&[("Island", 4)]);
    commander(&mut t);
    for q in 1..4 { fill(&mut t, q, 6) }
    let c = t.c("Windfall");
    t.0.pl[0].library.insert(3, c);
    t.0.pl[0].library.insert(9, db().index["Purphoros, God of the Forge"]);
    play(&mut t, "Mystical Tutor", 0);
    assert_eq!((t.0.pl[0].library.last(), t.0.pl[0].library.len(), t.0.pl[0].hand.len()), (Some(&c), 62, 0));
}
#[test]
fn a_class_with_three_levels() {
    let mut t = x(&[("Mountain", 6)]);
    let c = t.put(0, "Cool but Rude", 1);
    let s = t.put(0, "Snake", 1);
    fill(&mut t, 0, 1);
    t.hit(&[(s, 1)]);
    assert_eq!((t.0.pl[0].gy.len(), t.life(2)), (1, 40), "a card for a card; no damage at level 1");
    let mut t2 = x(&[("Mountain", 6)]);
    let c2 = t2.put(0, "Cool but Rude", 1);
    let up = |t: &mut T, c: u32, k: u8| { assert!(t.0.legal(0, Action::Ability(c, k, 0)), "level {}", k + 2); t.0.act(0, Action::Ability(c, k, 0)); t.0.settle() };
    assert!(!t2.0.legal(0, Action::Ability(c2, 1, 0)), "one after the other");
    up(&mut t2, c2, 0);
    assert!(!t2.0.legal(0, Action::Ability(c2, 0, 0)));
    fill(&mut t2, 0, 4);
    play(&mut t2, "Burning Inquiry", 0);
    assert_eq!((t2.life(1), t2.life(0)), (34, 40), "2 for each of three discards");
    t2.put(0, "Mountain", 2);
    let n = t2.0.pl[0].hand.len();
    up(&mut t2, c2, 1);
    assert_eq!((t2.0.pl[0].hand.len(), t2.life(1)), (n, 32), "a card found, one discarded at random");
    assert!(!t2.0.legal(0, Action::Ability(c2, 0, 0)) && !t2.0.legal(0, Action::Ability(c2, 1, 0)));
    let _ = c;
}
#[test]
fn four_new_lands() {
    let mut t = x(&[]);
    let b = t.put(0, "Cascade Bluffs", 1);
    assert!(can(&mut t, "Sol Ring", 0) && !can(&mut t, "Counterspell", 0), "{{C}}, and nothing to pay for the other ability with");
    t.put(0, "Mountain", 1);
    assert!(can(&mut t, "Counterspell", 0) && can(&mut t, "Impact Tremors", 0) && !can(&mut t, "Rampant Growth", 0));
    let _ = b;
    let mut t = x(&[("Flooded Grove", 1), ("Forest", 1)]);
    t.put(0, "Forest", 1);
    assert!(can(&mut t, "Counterspell", 0) && !can(&mut t, "Reforge the Soul", 0));
    let enters = |name: &str, out: usize| {
        let mut t = x(&[]);
        for q in 1..=out { t.0.pl[q].alive = false }
        t.hand(0, name);
        t.hand(0, "Winds of Change");
        t.0.act(0, Action::Land(From::Hand(0)));
        (t.0.bf[0].tapped, t.0.pl[0].life)
    };
    assert_eq!((enters("Rejuvenating Springs", 0), enters("Rejuvenating Springs", 2)), ((false, 40), (true, 40)));
    assert_eq!(enters("Steam Vents", 0), (false, 38));
}

// ---- when to wheel, when to strike
/// What the pilot does with it in its main phases: was it cast?
fn wheels(t: &mut T, name: &str) -> bool {
    t.hand(0, name);
    let c = t.c(name);
    t.0.main_phase();
    !t.0.pl[0].hand.contains(&c) && t.0.pl[0].gy.contains(&c)
}
#[test]
fn a_wheel_waits_for_her() {
    for (name, land) in [("Wheel of Fortune", "Mountain"), ("Windfall", "Island"), ("Winds of Change", "Mountain"), ("Burning Inquiry", "Mountain")] {
        for there in [false, true] {
            let mut t = x(&[(land, 4)]);
            if there { commander(&mut t); }
            for q in 1..4 { fill(&mut t, q, 5) }
            assert_eq!(wheels(&mut t, name), there, "{name}");
        }
    }
    // the abilities too, and the Bell
    for name in ["Jace's Archivist", "Temple Bell"] {
        for there in [false, true] {
            let mut t = x(&[("Island", 3)]);
            if there { commander(&mut t); }
            let a = t.put(0, name, 1);
            for q in 1..4 { fill(&mut t, q, 5) }
            assert_eq!(t.0.actions(0, false).contains(&Action::Ability(a, 0, 0)), there, "{name}");
        }
    }
    // drawn as the first card of the turn it stays in hand
    let mut t = x(&[("Mountain", 2)]);
    let c = t.c("Reforge the Soul");
    t.0.pl[0].library.push(c);
    begin(&mut t, 0);
    assert_eq!((hands(&t), t.0.pl[0].hand[0]), (vec![1, 0, 0, 0], c));
}
#[test]
fn a_wheel_that_kills_waits_for_nobody() {
    let mut t = x(&[("Mountain", 3)]);
    t.put(0, "Razorkin Needlehead", 1);
    t.0.pl[2].life = 7;
    t.put(2, BEAR, 6);
    assert!(wheels(&mut t, "Wheel of Fortune") && !t.0.pl[2].alive);
    let mut t = x(&[("Mountain", 3)]);
    t.put(0, "Razorkin Needlehead", 1);
    t.0.pl[2].life = 8;
    t.put(2, BEAR, 6);
    assert!(!wheels(&mut t, "Wheel of Fortune"));
}
#[test]
fn a_wheel_waits_for_nobody_who_is_far_away() {
    for (turn, tax, land, cast) in [(17, 2, false, true), (17, 2, true, false), (9, 2, false, false), (17, 0, false, false)] {
        let mut t = x(&[("Mountain", if tax > 0 { 5 } else { 4 })]);
        t.0.turn = turn;
        t.0.pl[0].tax = tax;
        t.0.pl[0].land_drops = 0;
        for q in 1..4 { fill(&mut t, q, 6) }
        let b = t.c(BEAR);
        t.0.pl[0].library = vec![b; 60];
        if land { t.hand(0, "Forest") }
        assert_eq!(wheels(&mut t, "Wheel of Fortune"), cast, "turn {turn}, tax {tax}, a land in hand: {land}");
    }
}
#[test]
fn forced_fruition_waits_too() {
    for there in [false, true] {
        let mut t = x(&[("Island", 7)]);
        if there { commander(&mut t); }
        t.hand(0, "Forced Fruition");
        t.0.main_phase();
        assert_eq!(t.n(0, "Forced Fruition") == 1, there);
    }
}
#[test]
fn a_tutor_in_the_turn_before() {
    for there in [false, true] {
        let mut t = x(&[("Island", 4)]);
        if there { commander(&mut t); }
        for q in 1..4 { fill(&mut t, q, 6) }
        let c = t.c("Windfall");
        t.0.pl[0].library.insert(3, c);
        t.hand(0, "Mystical Tutor");
        t.0.active = 2;
        t.0.end_step_instants();
        assert_eq!(t.0.pl[0].hand.len(), 1, "not yet");
        t.0.active = 3;
        t.0.end_step_instants();
        assert_eq!(t.0.pl[0].library.last() == Some(&c), there);
    }
}
#[test]
fn a_person_wheels_whenever_they_like() {
    let mut t = x(&[("Mountain", 3)]);
    t.0.human = Some(Box::new(Human::new(0, vec![])));
    t.hand(0, "Wheel of Fortune");
    t.0.main_phase();
    let Some(Ask::Act { choices, hint, .. }) = t.0.human.as_ref().unwrap().ask.as_ref() else { panic!() };
    assert_eq!((choices.len(), *hint), (2, 0), "it is offered, and the suggestion is to wait");
}
#[test]
fn the_forge_first_then_the_attack() {
    // 29 Snakes against 30 life and two blockers: the god and his ability make it enough
    let mut t = x(&[("Mountain", 7)]);
    t.put(0, "Snake", 29);
    for q in 1..4 { t.put(q, BEAR, 2); }
    t.0.pl[1].life = 30;
    t.hand(0, PURPHOROS);
    t.0.main_phase();
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert!(!t.0.pl[1].alive);
}

// ---- what two critics found
/// What the person in the first seat is advised to do in this main phase.
fn advice(t: &mut T) -> Option<Move> {
    t.0.human = Some(Box::new(Human::new(0, vec![])));
    t.0.main_phase();
    t.0.human.as_ref().unwrap().ask.as_ref().map(|a| a.hint())
}
#[test]
fn a_spirit_guide_only_with_something_to_cast() {
    let hand = |t: &T, n: &str| t.0.pl[0].hand.contains(&t.c(n));
    let mut t = x(&[("Mountain", 1), ("Island", 1)]);
    t.0.pl[0].land_drops = 0;
    for n in ["Simian Spirit Guide", "Elvish Spirit Guide", "Wheel of Fortune"] { t.hand(0, n) }
    t.0.main_phase();
    assert!(hand(&t, "Simian Spirit Guide") && hand(&t, "Elvish Spirit Guide"), "nothing to pay for");
    let mut t = x(&[("Mountain", 1), ("Island", 1)]);
    t.0.pl[0].land_drops = 0;
    for n in ["Elvish Spirit Guide", "Rampant Growth"] { t.hand(0, n) }
    t.0.main_phase();
    assert!(!hand(&t, "Elvish Spirit Guide") && in_gy(&t, 0, "Rampant Growth"));
    // the same as advice
    let mut t = x(&[("Mountain", 1), ("Island", 1)]);
    t.0.pl[0].land_drops = 0;
    for n in ["Elvish Spirit Guide", "Rampant Growth"] { t.hand(0, n) }
    assert!(!matches!(advice(&mut t), Some(Move::Act(0)) | None));
}
#[test]
fn from_the_beacon_without_the_tax() {
    for on_table in [false, true] {
        let mut t = x(&[("Breeding Pool", 3), ("Steam Vents", 2)]);
        t.0.pl[0].tax = 2;
        if on_table { t.put(0, "Command Beacon", 1); t.0.pl[0].land_drops = 0; } else { t.hand(0, "Command Beacon"); t.hand(0, "Forest"); }
        t.0.main_phase();
        assert_eq!((t.n(0, XYRIS), t.n(0, "Command Beacon"), t.0.pl[0].tax), (1, 0, 2));
    }
    // not while he costs no more than he should
    let mut t = x(&[("Breeding Pool", 3), ("Steam Vents", 2)]);
    t.hand(0, "Command Beacon");
    t.0.main_phase();
    assert_eq!((t.n(0, XYRIS), t.n(0, "Command Beacon")), (1, 1));
}
#[test]
fn nobody_is_advised_to_feed_the_others() {
    let mut t = x(&[("Island", 6)]);
    t.hand(0, "Forced Fruition");
    assert_eq!(advice(&mut t), Some(Move::Act(0)));
    let mut t = x(&[("Island", 6)]);
    commander(&mut t);
    t.hand(0, "Forced Fruition");
    assert_ne!(advice(&mut t), Some(Move::Act(0)));
}
#[test]
fn the_discovery_before_the_winds() {
    let mut t = x(&[("Island", 6), ("Mountain", 1)]);
    commander(&mut t);
    t.put(0, "Snake", 9);
    for q in 1..4 { fill(&mut t, q, 6) }
    for n in ["Winds of Change", "Kindred Discovery"] { t.hand(0, n) }
    t.0.main_phase();
    assert_eq!(t.n(0, "Kindred Discovery"), 1);
}
#[test]
fn nine_snakes_and_an_ascension_are_a_danger() {
    let mut t = x(&[]);
    t.put(1, "Snake", 9);
    let before = t.0.danger(0);
    let a = t.put(1, "Beastmaster Ascension", 1);
    let i = t.0.idx(a).unwrap();
    assert_eq!((t.0.soars(i, 6), t.0.soars(i, 7)), (0, 5));
    assert!(t.0.danger(0) > before + 8.0);
    assert!(at(&t, a).charge == 0);
}

// ---- a person has the deck
const OTHERS: [&str; 17] = ["ghalta", "giada", "gisa", "lathliss", "sai", "zaffai", "borg", "satya", "gornog", "hermes", "wort", "sidisi", "brago", "hapatra", "alexios", "lightpaws", "shigeki"];
fn table(seed: u64, moves: Vec<Move>, auto: Option<Auto>) -> Game {
    let seat = (seed % 4) as usize;
    let mut pod: Vec<&str> = [0, 5, 11].map(|j| OTHERS[(seed as usize + j) % 17]).to_vec();
    pod.insert(seat, "xyris");
    let decks: Vec<usize> = pod.iter().map(|s| db().decks.iter().position(|d| d.slug == *s).unwrap()).collect();
    let mut g = Game::new(db(), set(), &decks, seed);
    (g.log, g.snaps) = (Some(vec![]), Some(vec![]));
    let mut h = Human::new(seat as u8, moves);
    h.auto = auto.map(|a| (a, vec![]));
    g.human = Some(Box::new(h));
    g.mulligans();
    g.play();
    g
}
/// A whole game with these answers, and the same one again from the moves, stopped half way and to the end.
fn seat_game(seed: u64, auto: Auto) -> Vec<String> {
    let mut g = table(seed, vec![], Some(auto));
    let h = g.human.take().unwrap();
    let asks = h.auto.unwrap().1;
    let log = g.log.unwrap();
    for a in &asks { if let Ask::Pick { options, min, max, hint, title, .. } = a { assert!(!title.is_empty() && (*min..=*max).contains(&hint.len()) && hint.iter().all(|k| *k < options.len()), "{a:?}") } }
    let k = asks.len() / 2;
    let r = table(seed, h.moves[..k].to_vec(), None);
    assert_eq!(r.human.unwrap().ask.as_ref(), Some(&asks[k]), "seed {seed}, question {k}");
    assert!(table(seed, h.moves.clone(), None).log.unwrap() == log, "seed {seed}: another game");
    asks.iter().filter_map(|a| if let Ask::Pick { title, .. } = a { Some(title.clone()) } else { None }).collect()
}
#[test]
fn a_person_plays_xyris() {
    for seed in 0..4 { seat_game(seed, Auto::Hints); }
    for seed in 4..8 { seat_game(seed, Auto::Random(Rng(seed))); }
}
/// `COUNT=40 cargo test --profile quick xyris_seats -- --ignored --nocapture`: more of them, and what was asked.
#[test]
#[ignore]
fn xyris_seats() {
    let count = std::env::var("COUNT").ok().and_then(|x| x.parse().ok()).unwrap_or(40);
    let mut n = std::collections::BTreeMap::<String, usize>::new();
    for seed in 100..100 + count {
        for a in [Auto::Hints, Auto::Random(Rng(seed))] { for t in seat_game(seed, a) { *n.entry(t).or_default() += 1 } }
    }
    println!("{n:?}");
}
