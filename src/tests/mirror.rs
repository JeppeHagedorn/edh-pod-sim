//! Mirrorform: what a copy is, what stays, when a pilot casts it and what a person may do.
use super::*;
use super::seat_choices::other;
use crate::human::{Ask, Human, Move};

const HERMES: &str = "Hermes, Overseer of Elpis";
const BIRD: &str = "Bird 1/1";
const STORMTIDE: &str = "Stormtide Leviathan";
const TYRANT: &str = "Tidespout Tyrant";
const FORM: &str = "Mirrorform";

fn h(islands: usize) -> T {
    let mut t = T::of("hermes");
    for q in &mut t.0.pl { q.hand.clear() }
    t.put(0, "Island", islands);
    t
}
fn at(t: &T, id: u32) -> &Perm { &t.0.bf[t.0.idx(id).unwrap()] }
/// the spell resolves with this target
fn mirror(t: &mut T, id: u32) {
    t.hand(0, FORM);
    let k = t.0.pl[0].hand.len() - 1;
    t.0.aim = Some(id);
    assert!(t.0.legal(0, Action::Cast(From::Hand(k), 0)), "not castable");
    t.0.act(0, Action::Cast(From::Hand(k), 0));
    t.0.aim = None;
}
fn they_cast(t: &mut T, p: u8, name: &str) {
    t.hand(p, name);
    t.0.active = p;
    let a = Action::Cast(From::Hand(t.0.pl[p as usize].hand.len() - 1), 0);
    assert!(t.0.legal(p, a), "not castable");
    t.0.act(p, a);
    t.0.settle();
}
fn all(t: &T, p: usize, name: &str) -> usize {
    let c = t.c(name);
    let q = &t.0.pl[p];
    [&q.hand, &q.gy, &q.library].iter().map(|z| z.iter().filter(|&&x| x == c).count()).sum()
}

#[test]
fn everything_but_lands_becomes_the_copy() {
    let mut t = h(8);
    let (stone, clamp, bird) = (t.put(0, "Mind Stone", 1), t.put(0, "Skullclamp", 1), t.put(0, BIRD, 1));
    let god = t.put(0, HERMES, 1);
    let it = t.put(1, STORMTIDE, 1);
    let theirs = t.put(1, "Dragonlord's Servant", 1);
    let i = t.0.idx(clamp).unwrap();
    t.0.bf[i].attached = god;
    mirror(&mut t, it);
    // his own trigger was first: the new Bird is one of them
    assert_eq!((t.n(0, STORMTIDE), t.n(0, BIRD), t.n(0, HERMES), t.n(0, "Island")), (5, 0, 0, 8));
    assert_eq!((t.pt(stone), t.pt(clamp), t.pt(bird), t.pt(god)), ((8, 8), (8, 8), (8, 8), (8, 8)));
    assert_eq!(at(&t, clamp).attached, 0);
    assert!(at(&t, theirs).card == t.c("Dragonlord's Servant"));
    // what they could do is gone: no mana, no Bird
    assert!(t.0.actions(0, false).iter().all(|a| !matches!(a, Action::Ability(x, ..) if *x == stone || *x == clamp)));
    t.hand(0, "Opt");
    let k = t.0.pl[0].hand.len() - 1;
    t.0.act(0, Action::Cast(From::Hand(k), 0));
    assert_eq!((t.n(0, BIRD), t.n(0, STORMTIDE)), (0, 5));
    // what was there can attack, the new one can't; it lasts
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.card == t.c(STORMTIDE) && m.sick).count(), 1);
    t.0.end_turn();
    assert_eq!(t.n(0, STORMTIDE), 5);
}
#[test]
fn what_leaves_is_the_real_card() {
    let mut t = h(6);
    let (stone, bird, god) = (t.put(0, "Mind Stone", 1), t.put(0, BIRD, 1), t.put(0, HERMES, 1));
    let it = t.put(1, STORMTIDE, 1);
    mirror(&mut t, it);
    let before = all(&t, 0, "Mind Stone");
    for (id, how) in [(stone, How::Destroy), (bird, How::Bounce)] { let i = t.0.idx(id).unwrap(); t.0.leave(i, how); t.0.settle(); }
    assert_eq!((all(&t, 0, "Mind Stone"), all(&t, 0, STORMTIDE), all(&t, 0, BIRD)), (before + 1, t.0.pl[0].library.iter().filter(|&&c| c == t.c(STORMTIDE)).count(), 0));
    // still the commander: 21 damage, and the command zone
    let d = t.0.pl[1].life;
    t.hit(&[(god, 1)]);
    assert_eq!((d - t.life(1), t.0.is_commander(at(&t, god))), (8, true));
    t.0.pl[0].cmd_zone = false;
    let i = t.0.idx(god).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert!(t.0.pl[0].cmd_zone);
}
#[test]
fn only_what_is_printed_is_copied() {
    // counters, Auras, pumps and tapped state stay where they are
    let mut t = h(6);
    let (a, b) = (t.put(0, BIRD, 1), t.put(0, BIRD, 1));
    let it = t.put(1, "Dragonlord's Servant", 1);
    let (i, k) = (t.0.idx(it).unwrap(), t.0.idx(b).unwrap());
    t.0.bf[i].counters = 3;
    t.0.bf[i].tapped = true;
    t.0.bf[i].tp = 5;
    t.0.bf[k].counters = 2;
    t.0.refresh();
    mirror(&mut t, it);
    let p = t.0.def(t.c("Dragonlord's Servant"));
    assert_eq!((t.pt(a), t.pt(b)), ((p.p, p.t), (p.p + 2, p.t + 2)));
    assert!(!at(&t, a).tapped);
}
#[test]
fn an_x_is_zero_and_nothing_enters() {
    // Everflowing Chalice comes without its counters; Scourge of Fleets doesn't enter
    let mut t = h(6);
    let stone = t.put(0, "Mind Stone", 1);
    let cup = t.put(0, "Everflowing Chalice", 1);
    let i = t.0.idx(cup).unwrap();
    t.0.bf[i].charge = 2;
    mirror(&mut t, cup);
    assert_eq!((t.n(0, "Everflowing Chalice"), at(&t, stone).charge, at(&t, cup).charge), (2, 0, 2));
    let mut t = h(6);
    t.put(0, BIRD, 2);
    let it = t.put(0, "Scourge of Fleets", 1);
    let foe = t.put(1, "Dragonlord's Servant", 1);
    mirror(&mut t, it);
    assert_eq!((t.n(0, "Scourge of Fleets"), t.0.idx(foe).is_some()), (3, true));
}
#[test]
fn a_size_until_end_of_turn_and_the_real_guile() {
    // Candlekeep Inspiration first: what was a creature stays 3/3 this turn (layer 7b), what becomes one is 8/8; then all are 8/8
    let mut t = h(20);
    let (bird, stone) = (t.put(0, BIRD, 1), t.put(0, "Mind Stone", 1));
    let it = t.put(1, STORMTIDE, 1);
    for n in ["Opt", "Impulse", "Polymorph"] { let c = t.c(n); t.0.pl[0].gy.push(c) }
    t.hand(0, "Candlekeep Inspiration");
    t.cast(0);
    assert_eq!((t.pt(bird), t.pt(stone)), ((3, 3), (0, 0)));
    mirror(&mut t, it);
    assert_eq!((t.pt(bird), t.pt(stone), t.n(0, STORMTIDE)), ((3, 3), (8, 8), 2));
    t.0.end_turn();
    assert_eq!((t.pt(bird), t.pt(stone)), ((8, 8), (8, 8)));
    // a Mind Stone that is a Guile goes to the graveyard, a Guile that is something else into the library
    let mut t = h(20);
    let (stone, guile) = (t.put(0, "Mind Stone", 1), t.put(0, "Guile", 1));
    mirror(&mut t, guile);
    let i = t.0.idx(stone).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert!(t.0.pl[0].gy.contains(&t.c("Mind Stone")));
    let it = t.put(1, STORMTIDE, 1);
    mirror(&mut t, it);
    let i = t.0.idx(guile).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    let g = t.c("Guile");
    assert!(!t.0.pl[0].gy.contains(&g) && t.0.pl[0].library.contains(&g));
}
#[test]
fn a_legend_leaves_one() {
    let mut t = h(6);
    t.put(0, BIRD, 2);
    t.put(0, "Mind Stone", 1);
    let it = t.put(1, "Lathliss, Dragon Queen", 1);
    mirror(&mut t, it);
    assert_eq!((t.n(0, "Lathliss, Dragon Queen"), t.n(1, "Lathliss, Dragon Queen"), t.n(0, BIRD)), (1, 1, 0));
    // a person says which: the Stone, not a Bird
    let t = other("hermes", "same legend", &["really Mind Stone"], |t| {
        for q in &mut t.0.pl { q.hand.clear() }
        t.put(0, "Island", 6);
        t.put(0, BIRD, 2);
        t.put(0, "Mind Stone", 1);
        let it = t.put(1, "Lathliss, Dragon Queen", 1);
        mirror(t, it);
    });
    let m = t.0.bf.iter().find(|m| m.ctrl == 0 && m.card == t.c("Lathliss, Dragon Queen")).unwrap();
    assert_eq!(m.orig, Some(t.c("Mind Stone")));
}
#[test]
fn a_land_a_walker_and_an_aura() {
    // all become a land of the opponents'
    let mut t = h(6);
    let (a, b) = (t.put(0, BIRD, 1), t.put(0, "Mind Stone", 1));
    let it = t.put(1, "Mountain", 1);
    mirror(&mut t, it);
    assert_eq!((t.n(0, "Mountain"), t.n(0, "Island")), (2, 6));
    assert!([a, b].iter().all(|&x| at(&t, x).types & LAND != 0 && at(&t, x).types & CREATURE == 0));
    // a planeswalker without loyalty dies
    let mut t = h(6);
    t.put(0, BIRD, 1);
    let it = t.put(1, "Jaya Ballard", 1);
    let i = t.0.idx(it).unwrap();
    t.0.bf[i].charge = 5;
    mirror(&mut t, it);
    assert_eq!((t.n(0, BIRD), t.n(0, "Jaya Ballard"), t.n(1, "Jaya Ballard")), (0, 0, 1));
    // an Aura that is none any more stays, attached to nothing; what it did to its land is over
    let mut t = h(9);
    let held = t.put(1, "Dragonlord's Servant", 1);
    t.hand(0, "Imprisoned in the Moon");
    t.cast(0);
    let moon = t.0.bf.iter().find(|m| m.card == t.c("Imprisoned in the Moon")).unwrap().id;
    assert!(at(&t, held).types & CREATURE == 0);
    let it = t.put(1, "Scourge of Valkas", 1);
    mirror(&mut t, it);
    assert_eq!((t.n(0, "Scourge of Valkas"), at(&t, moon).attached), (1, 0));
    assert!(at(&t, held).types & CREATURE != 0);
}
#[test]
fn who_cant_be_the_target() {
    let mut t = h(6);
    t.put(0, BIRD, 1);
    let ok = |t: &T, id: u32| t.0.targetable(t.0.idx(id).unwrap(), 0);
    let shroud = t.put(0, "Inkwell Leviathan", 1);
    assert!(!ok(&t, shroud));
    assert!(!t.0.reflections(0).contains(&shroud));
}
#[test]
fn a_face_down_creature_stays_face_down() {
    let mut t = h(8);
    let it = t.put(1, STORMTIDE, 1);
    let down = t.put(0, TYRANT, 1);
    t.0.active = 0;
    t.hand(0, "Cyber Conversion");
    let k = t.0.pl[0].hand.len() - 1;
    t.0.aim = Some(down);
    t.0.act(0, Action::Cast(From::Hand(k), 0));
    t.0.aim = None;
    assert_eq!(t.pt(down), (2, 2));
    mirror(&mut t, it);
    assert_eq!(t.pt(down), (2, 2));
}
#[test]
fn the_pilot_waits_for_the_end_of_the_turn_before_its_own() {
    // Birds and a Stormtide Leviathan across the table: at the end of player 3's turn, and then they swim
    let mut t = h(6);
    t.put(0, HERMES, 1);
    t.put(0, BIRD, 4);
    t.put(2, STORMTIDE, 1);
    t.hand(0, FORM);
    t.0.active = 1;
    t.0.end_turn();
    assert_eq!(t.n(0, STORMTIDE), 0);
    t.0.active = 3;
    t.0.end_turn();
    assert_eq!(t.n(0, STORMTIDE), 6);
}
#[test]
fn the_pilot_attacks_at_once_when_that_is_as_good() {
    let mut t = h(6);
    t.put(0, HERMES, 1);
    t.put(0, BIRD, 6);
    t.put(2, STORMTIDE, 1);
    t.hand(0, FORM);
    for q in 1..4 { t.0.pl[q].life = 16 }
    t.0.active = 0;
    t.0.finish_turn();
    assert!(t.0.over || t.life(1) + t.life(2) + t.life(3) <= 0, "{} {} {}", t.life(1), t.life(2), t.life(3));
}
#[test]
fn the_pilot_keeps_its_engine_when_there_is_nothing_to_become() {
    let mut t = h(6);
    t.put(0, HERMES, 1);
    for n in ["Mind Stone", "Skullclamp", "Arcane Signet"] { t.put(0, n, 1); }
    t.put(0, BIRD, 2);
    t.put(1, "Dragonlord's Servant", 1);
    t.hand(0, FORM);
    t.0.active = 0;
    t.0.finish_turn();
    t.0.active = 3;
    t.0.end_turn();
    assert_eq!(all(&t, 0, FORM) - t.0.pl[0].library.iter().filter(|&&c| c == t.c(FORM)).count(), 1);
    assert_eq!(t.n(0, HERMES), 1);
}
#[test]
fn removal_on_the_one_to_copy_is_answered() {
    for (spell, lands) in [("Swords to Plowshares", 6), ("Swords to Plowshares", 5)] {
        let mut t = h(lands);
        t.put(1, "Snow-Covered Plains", 4);
        t.put(0, BIRD, 4);
        t.put(0, STORMTIDE, 1);
        t.hand(0, FORM);
        they_cast(&mut t, 1, spell);
        assert_eq!(t.n(0, STORMTIDE), if lands == 6 { 4 } else { 0 });
    }
}
#[test]
fn a_sweeper_is_answered_when_the_copies_survive_it() {
    let board = |spell: &str, moves: Option<&[Move]>| {
        let mut t = h(6);
        t.put(1, "Mountain", 9);
        t.put(1, "Snow-Covered Plains", 6);
        t.put(0, BIRD, 5);
        t.put(2, STORMTIDE, 1);
        t.hand(0, FORM);
        if let Some(m) = moves { t.0.human = Some(Box::new(Human::new(0, m.to_vec()))) }
        they_cast(&mut t, 1, spell);
        t
    };
    // 2 damage: five leviathans instead of nothing
    let t = board("Breath Weapon", None);
    assert_eq!((t.n(0, STORMTIDE), t.n(0, BIRD)), (5, 0));
    // 13 damage: nothing helps, the card is kept
    let t = board("Blasphemous Act", None);
    assert_eq!((t.n(0, STORMTIDE), t.n(0, BIRD), t.0.pl[0].hand.len()), (0, 0, 1));
    // a person is asked, with the same hint
    for (spell, does) in [("Breath Weapon", true), ("Blasphemous Act", false)] {
        let t = board(spell, Some(&[]));
        let Some(Ask::Act { choices, hint, .. }) = t.0.human.as_ref().unwrap().ask.clone() else { panic!("{spell}: no question") };
        assert_eq!((choices.len(), hint), (2, does as usize), "{spell}");
    }
}
#[test]
fn a_person_chooses_the_target_and_the_moment() {
    // any nonland or land permanent, a legend and one's own too
    let t = other("hermes", "become copies of which", &["Mind Stone"], |t| {
        for q in &mut t.0.pl { q.hand.clear() }
        t.put(0, "Island", 6);
        t.put(0, BIRD, 2);
        t.put(0, "Mind Stone", 1);
        t.put(1, STORMTIDE, 1);
        t.hand(0, FORM);
        t.cast(0);
    });
    assert_eq!((t.n(0, "Mind Stone"), t.n(0, BIRD)), (3, 0));
    // offered in answer to removal, hinted at, and it does it
    let play = |moves: &[Move]| {
        let mut t = h(6);
        t.put(1, "Snow-Covered Plains", 4);
        t.put(0, BIRD, 4);
        t.put(0, STORMTIDE, 1);
        t.hand(0, FORM);
        t.0.human = Some(Box::new(Human::new(0, moves.to_vec())));
        they_cast(&mut t, 1, "Swords to Plowshares");
        t
    };
    let t = play(&[]);
    let Some(Ask::Act { title, choices, hint, .. }) = t.0.human.as_ref().unwrap().ask.clone() else { panic!("no question") };
    assert!(title.contains(STORMTIDE) && choices.len() == 2 && hint == 1, "{title} {} {hint}", choices.len());
    let t = play(&[Move::Act(1)]);
    let Some(Ask::Pick { options, hint, .. }) = t.0.human.as_ref().unwrap().ask.clone() else { panic!("no target") };
    assert_eq!(options[hint[0]].card, Some(t.c(STORMTIDE)));
    let t = play(&[Move::Act(1), Move::Pick(hint)]);
    assert_eq!((t.n(0, STORMTIDE), t.n(0, BIRD)), (4, 0));
    let t = play(&[Move::Act(0)]);
    assert_eq!((t.n(0, STORMTIDE), t.n(0, BIRD)), (0, 4));
}
#[test]
fn the_tutors_look_for_it_when_nothing_big_is_left() {
    let mut t = h(3);
    let of = |t: &T, n: &[&str]| -> Vec<CardId> { n.iter().map(|n| t.c(n)).collect() };
    t.0.pl[0].library = of(&t, &["Proteus Staff", FORM, STORMTIDE]);
    assert_eq!(t.0.sought(0), Some(t.c("Proteus Staff")));
    t.0.pl[0].library = of(&t, &["Proteus Staff", FORM, "Opt"]);
    assert_eq!(t.0.sought(0), Some(t.c(FORM)));
}
#[test]
fn insight_still_works() {
    // (a card for the sideboard: it is in no list, only in the tests' own deck)
    assert!(!db().decks.iter().any(|d| d.slug == "hermes" && d.cards.contains(&db().index["Insight"])));
    let mut t = T::of("hermes_cuts");
    t.put(0, "Insight", 1);
    t.put(1, "Forest", 1);
    they_cast(&mut t, 1, "Elvish Mystic");
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
