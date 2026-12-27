use super::*;
use super::seat_choices::other;

const V: &str = "Vren, the Relentless";
const RAT: &str = "Vren's Rat 1/1";
const SERVANT: &str = "Dragonlord's Servant";

/// Player 0 plays Vren, with these lands in play.
fn v(lands: &[(&str, usize)]) -> T {
    let mut t = T::of("vren");
    for &(l, n) in lands { t.put(0, l, n); }
    for p in 0..4 { t.0.pl[p].hand.clear() }
    t
}
const DUAL: &[(&str, usize)] = &[("Swamp", 6), ("Island", 6)];
fn play(t: &mut T, name: &str, x: i32) {
    t.0.pl[0].hand.clear();
    t.hand(0, name);
    t.cast(x);
    t.0.settle();
}
fn grave(t: &mut T, p: u8, names: &[&str]) {
    let v: Vec<CardId> = names.iter().map(|n| t.c(n)).collect();
    t.0.pl[p as usize].gy = v;
}
fn library(t: &mut T, p: u8, top_first: &[&str]) {
    let v: Vec<CardId> = top_first.iter().rev().map(|n| t.c(n)).collect();
    t.0.pl[p as usize].library = v;
}
fn kill(t: &mut T, id: u32, how: How) { let i = t.0.idx(id).unwrap(); t.0.leave(i, how); t.0.settle(); }
fn creatures(t: &T, p: u8) -> usize { t.0.bf.iter().filter(|m| m.ctrl == p && m.types & CREATURE != 0).count() }
/// Another player's spell from hand, mana included.
fn theirs(t: &mut T, p: u8, name: &str, x: i32) {
    t.put(p, "Island", 4);
    t.put(p, "Swamp", 4);
    t.put(p, "Mountain", 4);
    t.hand(p, name);
    let a = Action::Cast(From::Hand(t.0.pl[p as usize].hand.len() - 1), x);
    assert!(t.0.legal(p, a), "not castable");
    t.0.act(p, a);
    t.0.settle();
}

#[test]
fn vren_exiles_and_counts() {
    let mut t = v(&[]);
    t.put(0, V, 1);
    let ids: Vec<u32> = (1..4).map(|p| t.put(p, SERVANT, 1)).collect();
    kill(&mut t, ids[0], How::Destroy);
    kill(&mut t, ids[1], How::Sacrifice);
    kill(&mut t, ids[2], How::Exile);
    assert_eq!(t.0.vanished(0), 3);
    assert!((1..4).all(|p| t.0.pl[p].gy.is_empty() && t.0.pl[p].gone.len() == 1));
    // a bounced one doesn't count, nor one of his own, nor cards from a graveyard
    let b = t.put(1, SERVANT, 1);
    kill(&mut t, b, How::Bounce);
    let own = t.put(0, "Fleshbag Marauder", 1);
    kill(&mut t, own, How::Destroy);
    assert_eq!((t.0.vanished(0), t.0.pl[0].gy.len()), (3, 1));
    t.0.end_turn();
    // with Vren four Rats: each token is 1/1 and +1/+1 for three others
    assert_eq!(t.n(0, RAT), 3);
    assert!(t.0.bf.iter().filter(|m| m.card == t.c(RAT)).all(|m| (m.p, m.t) == (4, 4)));
    t.0.begin_turn();
    assert_eq!(t.0.vanished(0), 0);
}
#[test]
fn tokens_and_blinks_count_as_well() {
    let mut t = v(&[]);
    t.put(0, V, 1);
    let a = t.put(1, "Squirrel 1/1", 1);
    kill(&mut t, a, How::Destroy);
    assert_eq!(t.0.vanished(0), 1);
    // for an opponent's Vren the same creature counts too, for its own controller not
    assert_eq!((t.0.vanished(1), t.0.vanished(2)), (0, 1));
}
#[test]
fn before_he_came() {
    // exiled before: counts; died before: doesn't
    let mut t = v(&[]);
    let (a, b) = (t.put(1, SERVANT, 1), t.put(2, SERVANT, 1));
    kill(&mut t, a, How::Exile);
    kill(&mut t, b, How::Destroy);
    t.put(0, V, 1);
    t.0.end_turn();
    assert_eq!((t.n(0, RAT), t.0.pl[2].gy.len()), (1, 1));
}
#[test]
fn rats_in_every_end_step() {
    let mut t = v(&[]);
    t.put(0, V, 1);
    t.0.active = 2;
    let a = t.put(2, SERVANT, 1);
    kill(&mut t, a, How::Destroy);
    t.0.end_turn();
    assert_eq!(t.n(0, RAT), 1);
    // he goes in the middle of the turn: nothing
    let mut t = v(&[]);
    let w = t.put(0, V, 1);
    let a = t.put(2, SERVANT, 1);
    kill(&mut t, a, How::Destroy);
    kill(&mut t, w, How::Bounce);
    t.0.end_turn();
    assert_eq!(t.n(0, RAT), 0);
}
#[test]
fn edicts_for_three_rats() {
    for (name, x) in [("Extract a Confession", 0), ("Vona's Hunger", 0), ("Sheoldred's Edict", 1), ("Fleshbag Marauder", 0), ("Merciless Executioner", 0), ("Plaguecrafter", 0), ("Accursed Marauder", 0)] {
        let mut t = v(DUAL);
        t.put(0, V, 1);
        for p in 1..4 { t.put(p, SERVANT, 1); }
        play(&mut t, name, x);
        assert_eq!((t.0.vanished(0), t.n(0, V)), (3, 1), "{name}");
        // the Marauder went for its own edict, not Vren
        assert_eq!(creatures(&t, 0), 1, "{name}");
    }
    // a Rat rather than Vren; the Marauder itself is worth less than a big Rat
    let mut t = v(DUAL);
    t.put(0, V, 1);
    t.put(0, RAT, 1);
    play(&mut t, "Merciless Executioner", 0);
    assert_eq!((t.n(0, V), creatures(&t, 0)), (1, 2));
}
#[test]
fn edicts_with_a_kind() {
    let mut t = v(DUAL);
    for p in 1..4 { t.put(p, SERVANT, 1); t.put(p, "Squirrel 1/1", 1); }
    play(&mut t, "Sheoldred's Edict", 2);
    assert_eq!((1..4).map(|p| t.n(p, "Squirrel 1/1")).sum::<usize>(), 0);
    assert_eq!((1..4).map(|p| t.n(p, SERVANT)).sum::<usize>(), 3);
    // evidence: the one with the greatest power
    let mut t = v(DUAL);
    t.put(1, SERVANT, 1);
    t.put(1, "Scourge of Valkas", 1);
    grave(&mut t, 0, &["Swarmyard Massacre", "Karn, the Great Creator"]);
    play(&mut t, "Extract a Confession", 1);
    assert_eq!((t.n(1, SERVANT), t.n(1, "Scourge of Valkas"), t.0.pl[0].gone.len()), (1, 0, 2));
}
#[test]
fn vonas_hunger_with_the_blessing() {
    let mut t = v(DUAL);
    t.put(1, SERVANT, 5);
    play(&mut t, "Vona's Hunger", 0);
    // twelve lands: the blessing, half of five rounded up
    assert!(t.0.pl[0].blessed);
    assert_eq!(creatures(&t, 1), 2);
    let mut t = v(&[("Swamp", 3)]);
    t.put(1, SERVANT, 5);
    play(&mut t, "Vona's Hunger", 0);
    assert!(!t.0.pl[0].blessed && creatures(&t, 1) == 4);
}
#[test]
fn plaguecrafter_discards_for_those_without() {
    let mut t = v(DUAL);
    t.put(1, SERVANT, 1);
    t.hand(1, "Mountain");
    t.hand(2, "Mountain");
    play(&mut t, "Plaguecrafter", 0);
    assert_eq!((t.0.pl[1].hand.len(), t.0.pl[2].hand.len(), creatures(&t, 1)), (1, 0, 0));
}
#[test]
fn voidwalker_exiles_every_card() {
    let mut t = v(DUAL);
    let d = t.put(0, "Dauthi Voidwalker", 1);
    t.0.bf.iter_mut().for_each(|m| m.sick = false);
    let a = t.put(1, "Scourge of Valkas", 1);
    kill(&mut t, a, How::Destroy);
    t.hand(1, "Mountain");
    t.0.discard_worst(1);
    assert_eq!((t.0.pl[1].gy.len(), t.0.pl[1].void.len(), t.0.pl[1].gone.len()), (0, 2, 0));
    // tokens die as always
    let s = t.put(1, "Squirrel 1/1", 1);
    kill(&mut t, s, How::Destroy);
    assert_eq!((t.0.pl[1].void.len(), t.0.vanished(0)), (2, 1));
    // his own cards go to the graveyard
    let o = t.put(0, "Fleshbag Marauder", 1);
    kill(&mut t, o, How::Destroy);
    assert_eq!(t.0.pl[0].gy.len(), 1);
    // the best of them for free
    let act = Action::Ability(d, 0, 0);
    assert!(t.0.legal(0, act));
    t.0.act(0, act);
    t.0.settle();
    let k = t.0.pl[0].exile.iter().position(|e| e.card == t.c("Scourge of Valkas")).unwrap();
    assert!(t.0.legal(0, Action::Cast(From::Exile(k), 0)));
    t.0.act(0, Action::Cast(From::Exile(k), 0));
    assert_eq!((t.n(0, "Scourge of Valkas"), t.0.pl[1].void.len(), t.untapped(0)), (1, 1, 13));
}
#[test]
fn unused_void_cards_go_back() {
    let mut t = v(&[]);
    let d = t.put(0, "Dauthi Voidwalker", 1);
    t.0.pl[1].void = vec![t.c("Scourge of Valkas")];
    t.0.act(0, Action::Ability(d, 0, 0));
    assert_eq!((t.0.pl[1].void.len(), t.0.pl[0].exile.len()), (0, 1));
    t.0.end_turn();
    assert_eq!((t.0.pl[1].void.len(), t.0.pl[0].exile.len()), (1, 0));
}
#[test]
fn both_replacements() {
    let mut t = v(&[]);
    t.put(0, V, 1);
    t.put(0, "Dauthi Voidwalker", 1);
    let a = t.put(1, SERVANT, 1);
    kill(&mut t, a, How::Destroy);
    assert_eq!((t.0.pl[1].void.len(), t.0.pl[1].gone.len(), t.0.vanished(0)), (0, 1, 1));
}
#[test]
fn shadow() {
    let mut t = v(&[]);
    let d = t.put(0, "Dauthi Voidwalker", 1);
    let b = t.put(1, SERVANT, 1);
    let (d, b) = (t.0.idx(d).unwrap(), t.0.idx(b).unwrap());
    assert!(!t.0.can_block(&t.0.bf[b], t.0.bf[d].kw) && !t.0.can_block(&t.0.bf[d], t.0.bf[b].kw));
}
#[test]
fn dress_down_takes_vren_too() {
    let mut t = v(DUAL);
    let w = t.put(0, V, 1);
    let r = t.put(0, RAT, 3);
    assert_eq!(t.pt(r), (4, 4));
    let a = t.put(1, SERVANT, 1);
    kill(&mut t, a, How::Destroy);
    play(&mut t, "Dress Down", 0);
    assert_eq!((t.pt(r), t.0.pl[0].hand.len()), ((1, 1), 1));
    assert!(t.0.bf[t.0.idx(w).unwrap()].blank);
    // what dies now goes to the graveyard, and there is no trigger in the end step; then it is over
    let b = t.put(1, SERVANT, 1);
    kill(&mut t, b, How::Destroy);
    assert_eq!(t.0.pl[1].gy.len(), 1);
    t.0.end_turn();
    assert_eq!((t.n(0, RAT), t.n(0, "Dress Down")), (3, 0));
    assert_eq!(t.pt(r), (4, 4));
}
#[test]
fn curse_of_the_swine() {
    let mut t = v(DUAL);
    t.put(0, V, 1);
    t.put(1, SERVANT, 2);
    t.put(2, SERVANT, 1);
    t.hand(0, "Curse of the Swine");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 4)));
    t.0.pl[0].hand.clear();
    play(&mut t, "Curse of the Swine", 3);
    assert_eq!((t.n(1, "Swine Boar 2/2"), t.n(2, "Swine Boar 2/2"), t.0.vanished(0)), (2, 1, 3));
}
#[test]
fn a_boar_for_a_creature_that_dies() {
    let mut t = v(DUAL);
    t.put(0, V, 1);
    t.put(1, "Scourge of Valkas", 1);
    play(&mut t, "Pongify", 0);
    assert_eq!((t.n(1, "Pongified Ape 3/3"), t.0.vanished(0), t.n(1, "Scourge of Valkas")), (1, 1, 0));
}
#[test]
fn yahenni_and_a_free_spell() {
    let mut t = v(&[("Swamp", 4)]);
    t.put(0, V, 1);
    let r = t.put(0, RAT, 3);
    for p in 1..4 { t.put(p, SERVANT, 1); }
    t.hand(0, "Yahenni's Expertise");
    t.hand(0, "Lord Skitter, Sewer King");
    t.cast(0);
    t.0.settle();
    // the Rats are 4/4: they live, and Vren 3/4 as well
    assert_eq!((t.n(0, RAT), t.n(0, V), t.0.vanished(0), t.n(0, "Lord Skitter, Sewer King")), (3, 1, 3, 1));
    assert_eq!(t.pt(r), (2, 2));
}
#[test]
fn swarmyard_counts_rats() {
    let mut t = v(DUAL);
    t.put(0, V, 1);
    t.put(0, RAT, 1);
    t.put(1, "Scourge of Valkas", 1);
    let big = t.put(2, "Utvara Hellkite", 1);
    let own = t.put(0, "Malevolent Hermit", 1);
    play(&mut t, "Swarmyard Massacre", 0);
    // Vren, a Rat and two Squirrels
    assert_eq!(t.pt(big), (2, 2));
    assert_eq!((t.n(0, "Squirrel 1/1"), t.n(0, V), t.n(1, "Scourge of Valkas"), t.0.vanished(0)), (2, 1, 0, 1));
    assert!(t.0.idx(own).is_none());
}
#[test]
fn force_of_despair() {
    let mut t = v(&[]);
    t.0.active = 1;
    t.put(0, V, 1);
    t.0.bf.iter_mut().for_each(|m| m.born = 0);
    t.put(2, SERVANT, 1);
    t.0.bf.iter_mut().for_each(|m| m.born = 0);
    t.put(1, SERVANT, 3);
    t.hand(0, "Force of Despair");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    t.hand(0, "Vona's Hunger");
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    t.0.act(0, Action::Cast(From::Hand(0), 1));
    assert_eq!((creatures(&t, 1), creatures(&t, 2), t.n(0, V), t.0.vanished(0)), (0, 1, 1, 3));
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].gone.len()), (0, 1));
    // not free in his own turn
    t.0.active = 0;
    t.hand(0, "Force of Despair");
    t.hand(0, "Vona's Hunger");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)));
}
#[test]
fn beastbinder() {
    let mut t = v(&[]);
    let a = t.put(0, "Azure Beastbinder", 1);
    let big = t.put(1, "Scourge of Valkas", 1);
    let small = t.put(1, "Squirrel 1/1", 1);
    let at = |t: &T, id: u32| t.0.idx(id).unwrap();
    assert!(!t.0.can_block(&t.0.bf[at(&t, big)], t.0.bf[at(&t, a)].kw) && t.0.can_block(&t.0.bf[at(&t, small)], t.0.bf[at(&t, a)].kw));
    t.hit(&[(a, 1)]);
    let i = at(&t, big);
    assert!(t.0.bf[i].blank && t.0.bf[i].kw & FLYING == 0 && t.pt(big) == (2, 2));
    t.0.end_turn();
    t.0.active = 1;
    t.0.begin_turn();
    assert_eq!(t.pt(big), (2, 2));
    t.0.active = 0;
    t.0.begin_turn();
    assert_eq!(t.pt(big), (4, 4));
    assert!(!t.0.bf[at(&t, big)].blank);
}
#[test]
fn braids() {
    let mut t = v(&[("Swamp", 1)]);
    t.put(0, "Braids, Arisen Nightmare", 1);
    t.put(0, RAT, 1);
    let n = t.0.pl[0].hand.len();
    t.0.end_turn();
    // nobody else has a creature, or a land
    assert_eq!(t.0.pl[0].hand.len(), n + 3);
    assert_eq!((1..4).map(|p| t.life(p)).collect::<Vec<_>>(), [38; 3]);
    assert_eq!(t.n(0, "Braids, Arisen Nightmare"), 1);
}
#[test]
fn vial() {
    let mut t = v(&[]);
    let a = t.put(0, "Aether Vial", 1);
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].charge = 2;
    t.hand(0, "Fleshbag Marauder");
    t.hand(0, "Azure Beastbinder");
    t.0.act(0, Action::Ability(a, 0, 0));
    assert_eq!((t.n(0, "Azure Beastbinder"), t.0.pl[0].hand.len()), (1, 1));
    // up to three: there is more to put
    t.0.pl[0].library = vec![t.c("Fleshbag Marauder"); 9];
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].tapped = false;
    t.0.begin_turn();
    assert_eq!(t.0.bf[t.0.idx(a).unwrap()].charge, 3);
    t.0.begin_turn();
    assert_eq!(t.0.bf[t.0.idx(a).unwrap()].charge, 3);
}
#[test]
fn altar_of_bhaal() {
    let mut t = v(DUAL);
    let a = t.put(0, "Altar of Bhaal", 1);
    let r = t.put(0, RAT, 1);
    t.put(1, SERVANT, 1);
    grave(&mut t, 0, &["Merciless Executioner"]);
    t.0.act(0, Action::Ability(a, 0, r as i32));
    t.0.settle();
    assert_eq!((t.n(0, RAT), creatures(&t, 1), t.0.pl[0].gone.len()), (0, 0, 0));
    // it came back, and went for its own edict (exile it with the Altar instead and it is gone)
    assert_eq!(t.0.pl[0].gy.len(), 1);
    // the adventure
    let mut t = v(DUAL);
    t.hand(0, "Altar of Bhaal");
    t.0.act(0, Action::Cast(From::Hand(0), HALF));
    assert_eq!((t.n(0, "Bone Skeleton 4/1"), t.0.pl[0].exile.len()), (1, 1));
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)));
}
#[test]
fn chthonian_nightmare() {
    let mut t = v(DUAL);
    play(&mut t, "Chthonian Nightmare", 0);
    assert_eq!(t.0.pl[0].energy, 3);
    let n = t.0.bf.iter().find(|m| m.card == t.c("Chthonian Nightmare")).unwrap().id;
    let m = t.put(0, "Merciless Executioner", 1);
    t.put(1, SERVANT, 2);
    // only the creature that would be sacrificed: no target
    assert!(!t.0.legal(0, Action::Ability(n, 0, 3)));
    grave(&mut t, 0, &["Fleshbag Marauder", "Azure Beastbinder"]);
    assert!(t.0.legal(0, Action::Ability(n, 0, 3)) && t.0.legal(0, Action::Ability(n, 0, 2)) && !t.0.legal(0, Action::Ability(n, 0, 1)));
    t.0.act(0, Action::Ability(n, 0, 3));
    t.0.settle();
    assert!(t.0.idx(m).is_none());
    assert_eq!((t.0.pl[0].energy, t.0.pl[0].hand.len(), creatures(&t, 1)), (0, 1, 1));
}
#[test]
fn delay_and_perplex() {
    let mut t = v(DUAL);
    t.hand(0, "Delay");
    theirs(&mut t, 1, "Scourge of Valkas", 0);
    assert_eq!((t.n(1, "Scourge of Valkas"), t.0.pl[1].suspended.len(), t.0.pl[1].gy.len()), (0, 1, 0));
    // Perplex: an empty hand is discarded gladly
    let mut t = v(DUAL);
    t.hand(0, "Perplex");
    theirs(&mut t, 1, "Scourge of Valkas", 0);
    assert_eq!(t.n(1, "Scourge of Valkas"), 1);
}
#[test]
fn drown_in_the_loch() {
    let mut t = v(DUAL);
    t.put(1, "Scourge of Valkas", 1);
    t.hand(0, "Drown in the Loch");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)) || { t.0.act(0, Action::Cast(From::Hand(0), 1)); t.n(1, "Scourge of Valkas") == 1 });
    let mut t = v(DUAL);
    t.put(1, "Scourge of Valkas", 1);
    grave(&mut t, 1, &["Mountain"; 5]);
    t.hand(0, "Drown in the Loch");
    t.0.act(0, Action::Cast(From::Hand(0), 1));
    assert_eq!(t.n(1, "Scourge of Valkas"), 0);
}
#[test]
fn hermit_by_day_and_night() {
    let mut t = v(DUAL);
    grave(&mut t, 0, &["Malevolent Hermit"]);
    let a = Action::Cast(From::Gy(0), 1);
    assert!(t.0.actions(0, false).contains(&a));
    t.0.act(0, a);
    assert_eq!((t.n(0, "Benevolent Geist"), t.untapped(0)), (1, 10));
    // his noncreature spells can't be countered
    t.put(1, "Island", 3);
    t.hand(1, "Counterspell");
    play(&mut t, "Mind Stone", 0);
    assert_eq!((t.n(0, "Mind Stone"), t.0.pl[1].hand.len()), (1, 1));
    // it is exiled instead of going to the graveyard, and the card is the Hermit again
    let g = t.0.bf.iter().find(|m| m.card == t.c("Benevolent Geist")).unwrap().id;
    let mut u = T(t.0.clone());
    kill(&mut t, g, How::Destroy);
    assert_eq!((t.0.pl[0].gy.len(), t.0.pl[0].gone.last().copied()), (0, Some(t.c("Malevolent Hermit"))));
    kill(&mut u, g, How::Bounce);
    assert_eq!(u.0.pl[0].hand.last().copied(), Some(u.c("Malevolent Hermit")));
}
#[test]
fn karn_stops_their_artifacts() {
    let mut t = v(&[]);
    t.put(0, "Sol Ring", 1);
    t.put(1, "Sol Ring", 1);
    let have = |t: &T, p: u8| t.0.mana_available(p);
    assert_eq!((have(&t, 0), have(&t, 1)), (2, 2));
    let k = t.put(0, "Karn, the Great Creator", 1);
    assert_eq!((have(&t, 0), have(&t, 1)), (2, 0));
    // +1: a creature as big as its mana value, until his next turn; at 0 it dies, exiled if Vren is there
    t.put(0, V, 1);
    t.put(2, "Treasure", 1);
    let i = t.0.idx(k).unwrap();
    t.0.bf[i].counters = 5;
    t.0.act(0, Action::Ability(k, 0, 0));
    t.0.settle();
    assert_eq!((t.n(2, "Treasure"), t.0.vanished(0)), (0, 1));
}
#[test]
fn an_artifact_wakes() {
    let t = other("vren", "becomes a creature", &["Mind Stone"], |t| {
        t.put(0, "Dowsing Dagger", 1);
        let k = t.put(0, "Karn, the Great Creator", 1);
        t.put(1, "Mind Stone", 1);
        t.put(0, "Mind Stone", 1);
        let i = t.0.idx(k).unwrap();
        t.0.bf[i].counters = 5;
        t.0.act(0, Action::Ability(k, 0, 0));
        t.0.settle();
    });
    let m = t.0.bf.iter().find(|m| m.woken.is_some()).unwrap();
    assert_eq!((m.p, m.t, m.types & CREATURE != 0), (2, 2, true));
}
#[test]
fn talion_and_the_number() {
    let mut t = v(DUAL);
    play(&mut t, "Talion, the Kindly Lord", 0);
    let i = t.0.bf.iter().position(|m| m.card == t.c("Talion, the Kindly Lord")).unwrap();
    assert!((1..=10).contains(&t.0.bf[i].number));
    t.0.bf[i].number = 4;
    let n = t.0.pl[0].hand.len();
    // a 4/4 for five; then nothing with a four
    theirs(&mut t, 1, "Teferi, Mage of Zhalfir", 0);
    assert_eq!((t.0.pl[0].hand.len(), t.life(1)), (n + 1, 38));
    theirs(&mut t, 1, "Mind Stone", 0);
    assert_eq!((t.0.pl[0].hand.len(), t.life(1)), (n + 1, 38));
}
#[test]
fn ninjutsu() {
    let mut t = v(DUAL);
    t.put(0, V, 1);
    let l = t.put(0, "Shoreline Looter", 1);
    for p in 0..4 { library(&mut t, p, &["Mind Stone", "Mountain", "Mountain", "Mountain"]) }
    t.hand(0, "Nashi, Moon Sage's Scion");
    t.0.pl[0].land_drops = 0;
    t.hit(&[(l, 1)]);
    // the Looter is home again, Nashi has hit for 3
    assert_eq!((t.n(0, "Shoreline Looter"), t.n(0, "Nashi, Moon Sage's Scion"), t.life(1)), (0, 1, 37));
    assert_eq!((1..4).map(|p| t.0.pl[p].library.len()).collect::<Vec<_>>(), [3; 3]);
}
#[test]
fn grazilaxx() {
    let mut t = v(&[]);
    t.put(0, "Grazilaxx, Illithid Scholar", 1);
    let l = t.put(0, "Shoreline Looter", 1);
    let f = t.put(0, "Rankle, Master of Pranks", 1);
    let n = t.0.pl[0].library.len();
    t.hit(&[(l, 1), (f, 2)]);
    // two players hit, two cards; the Looter's own and what Rankle brings come on top
    assert!(n - t.0.pl[0].library.len() >= 3);
}
#[test]
fn gix_pays_life_for_cards() {
    let mut t = v(DUAL);
    let g = t.put(0, "Gix, Yawgmoth Praetor", 1);
    let n = t.0.pl[0].library.len();
    t.hit(&[(g, 1)]);
    assert_eq!((t.life(0), n - t.0.pl[0].library.len()), (39, 1));
    // the top three for free
    t.0.pl[0].hand.clear();
    for _ in 0..3 { t.hand(0, "Swamp") }
    for p in 1..4 { library(&mut t, p, &["Scourge of Valkas", "Mountain", "Mind Stone", "Mountain"]) }
    t.0.phase = Phase::Main2;
    t.0.act(0, Action::Ability(g, 0, 3));
    t.0.settle();
    assert_eq!((t.n(0, "Scourge of Valkas"), t.n(0, "Mind Stone"), t.n(0, "Mountain"), t.0.pl[0].hand.len()), (1, 1, 1, 0));
}
#[test]
fn inevitable_betrayal() {
    let mut t = v(DUAL);
    t.hand(0, "Inevitable Betrayal");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    let act = t.0.actions(0, false).into_iter().find(|a| matches!(a, Action::HandAbility(..))).unwrap();
    t.0.act(0, act);
    assert_eq!(t.0.pl[0].suspended.len(), 1);
    for p in 1..4 { library(&mut t, p, &["Mountain", "Utvara Hellkite", SERVANT, "Mountain"]) }
    t.0.pl[0].suspended[0].1 = 1;
    t.0.begin_turn();
    assert_eq!(t.n(0, "Utvara Hellkite"), 1);
}
#[test]
fn leyline_from_the_opening_hand() {
    let mut t = v(DUAL);
    t.0.turn = 0;
    t.hand(0, "Leyline of Anticipation");
    t.0.openings();
    assert_eq!(t.n(0, "Leyline of Anticipation"), 1);
    // everything at instant speed
    t.0.active = 1;
    t.hand(0, "Merciless Executioner");
    for p in 1..4 { t.put(p, SERVANT, 1); }
    assert!(t.0.actions(0, true).contains(&Action::Cast(From::Hand(0), 1)));
}
#[test]
fn skitter() {
    let mut t = v(&[]);
    t.put(0, "Lord Skitter, Sewer King", 1);
    grave(&mut t, 1, &["Scourge of Valkas"]);
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert_eq!((t.n(0, "Skitter's Rat 1/1"), t.0.pl[1].gy.len(), t.0.pl[1].gone.len()), (1, 0, 1));
}
#[test]
fn the_phantom_in_the_end_step() {
    // cast with the trigger on the stack: it still counts
    let mut t = v(DUAL);
    t.put(0, V, 1);
    t.put(0, "Final-Word Phantom", 1);
    for p in 1..4 { t.put(p, SERVANT, 1); }
    t.0.active = 1;
    t.0.turn = 2;
    t.hand(0, "Extract a Confession");
    assert!(!t.0.actions(0, true).contains(&Action::Cast(From::Hand(0), 1)));
    t.0.end_turn();
    assert_eq!((t.0.pl[0].hand.len(), t.n(0, RAT)), (0, 3));
}
#[test]
fn long_goodbye_ignores_ward() {
    let mut t = v(DUAL);
    t.put(1, "Azure Beastbinder", 1);
    play(&mut t, "Long Goodbye", 0);
    assert_eq!(t.n(1, "Azure Beastbinder"), 0);
}
#[test]
fn games_are_sound() {
    conserved(["vren", "ghalta", "kastral", "sai"], 800..808);
    conserved(["wort", "vren", "brago", "sidisi"], 810..816);
    conserved(["vren", "xyris", "shigeki", "vren"], 820..826);
    conserved(["lightpaws", "borg", "vren", "magar"], 830..836);
}
#[test]
fn a_seat_with_vren() {
    for (seed, pod, seat) in [(9100, ["vren", "gisa", "satya", "hapatra"], 0u8), (9110, ["loki", "vren", "alena", "giada"], 1)] {
        super::seat::plays_in(pod, seat, seed, crate::human::Auto::Hints, 4);
        super::seat::plays_in(pod, seat, seed + 1000, crate::human::Auto::Random(Rng(seed)), 4);
    }
}
#[test]
fn exiled_instead_of_dying_is_no_death() {
    // a creature with lethal damage under an opponent's Kalitas leaves without dying
    let mut t = T::of("brago");
    t.put(0, "Dour Port-Mage", 1);
    t.put(1, "Kalitas, Traitor of Ghet", 1);
    let a = t.put(0, "Sailor of Means", 1);
    let n = t.0.pl[0].hand.len();
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].dmg = 9;
    t.0.settle();
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].gy.len()), (n + 1, 0));
}
#[test]
fn the_phantom_flashes_things_in() {
    // the end step before his own turn, without anything to count: a creature all the same
    let mut t = v(DUAL);
    t.put(0, "Final-Word Phantom", 1);
    t.0.active = 3;
    t.0.turn = 4;
    t.hand(0, "Lord Skitter, Sewer King");
    t.0.end_turn();
    assert_eq!(t.n(0, "Lord Skitter, Sewer King"), 1);
}
#[test]
fn dress_down_waits_for_the_end_of_the_turn() {
    let mut t = v(DUAL);
    t.hand(0, "Dress Down");
    assert!(t.0.actions(0, false).iter().all(|a| !matches!(a, Action::Cast(From::Hand(0), _))));
    t.0.active = 3;
    t.0.turn = 4;
    t.0.end_turn();
    assert_eq!((t.n(0, "Dress Down"), t.0.pl[0].hand.len(), t.0.pl[0].gy.len()), (0, 1, 1));
}
#[test]
fn removal_waits_for_vren() {
    let mut t = v(DUAL);
    let bear = t.put(1, "Scourge of Valkas", 1);
    let mut g = t.0.probe();
    let i = g.idx(bear).unwrap();
    g.leave(i, How::Destroy);
    assert!(t.0.too_soon(0, &g) > 0.0);
    // the others hold nothing for him, and with him there it costs nothing
    assert_eq!(t.0.too_soon(1, &g), 0.0);
    t.put(0, "Vren, the Relentless", 1);
    t.0.pl[0].cmd_zone = false;
    assert_eq!(t.0.too_soon(0, &t.0.probe()), 0.0);
}
const TALION: &str = "Talion, the Kindly Lord";
fn number(t: &T) -> i32 { t.0.bf.iter().find(|m| m.card == t.c(TALION)).unwrap().number }
/// What the seat is asked last, as text from "hint" on.
fn hint(t: &T) -> String {
    let s = format!("{:?}", t.0.human.as_ref().unwrap().ask);
    s[s.rfind("hint").unwrap()..].to_string()
}
#[test]
fn the_number_is_two() {
    // whatever has been seen; and it is what a person is told
    let set = || { let mut t = v(DUAL); for p in 1..4 { grave(&mut t, p, &["Utvara Hellkite"; 9]) } t };
    let mut t = set();
    play(&mut t, TALION, 0);
    assert_eq!(number(&t), 2);
    let mut t = set();
    t.hand(0, TALION);
    super::seat::seated(&mut t, &[]);
    t.0.act(0, Action::Cast(From::Hand(0), 0));
    t.0.settle();
    assert!(hint(&t).starts_with("hint: [1]"), "{}", hint(&t));
}
#[test]
fn no_number_without_abilities() {
    let mut t = v(DUAL);
    t.put(1, "Dress Down", 1);
    play(&mut t, TALION, 0);
    assert_eq!(number(&t), 0);
}
/// How player 0 rates the plays with this card, to three places, if the others hold `other` (their libraries hold the rest of `both`).
fn rated(pod: &str, card: &str, other: &str, both: &[&str], set: &dyn Fn(&mut T)) -> Vec<String> {
    let mut t = T::of(pod);
    for p in 0..4 { t.0.pl[p].hand.clear() }
    for l in ["Swamp", "Island", "Mountain"] { t.put(0, l, 5); }
    for p in 1..4u8 {
        t.put(p, "Scourge of Valkas", 1);
        let mut rest: Vec<CardId> = both.iter().flat_map(|n| vec![t.c(n); 10]).collect();
        for _ in 0..4 {
            t.hand(p, other);
            let c = t.c(other);
            let k = rest.iter().position(|&x| x == c).unwrap();
            rest.remove(k);
        }
        t.0.pl[p as usize].library = rest;
    }
    t.hand(0, card);
    set(&mut t);
    let a = t.0.actions(0, false);
    t.0.ranked(0, a).into_iter().map(|x| format!("{:.3} {:?}", x.0, x.1)).collect()
}
#[test]
fn nobody_sees_the_hands_it_empties() {
    // the libraries are the same but for the order: only what the others hold differs
    const BOTH: [&str; 3] = ["Mountain", "Utvara Hellkite", "Chaos Warp"];
    let none = |_: &mut T| {};
    let rankle = |t: &mut T| { t.put(0, "Rankle, Master of Pranks", 1); };
    let voids = |t: &mut T| { t.put(0, "Dauthi Voidwalker", 1); };
    for (card, set) in [("Windfall", &none as &dyn Fn(&mut T)), ("Windfall", &voids), ("Windfall", &rankle), ("Reforge the Soul", &none), ("Plaguecrafter", &none), ("Rankle, Master of Pranks", &none)] {
        let all = BOTH.map(|o| {
            let mut v = rated("vren", card, o, &BOTH, &|t: &mut T| {
                set(t);
                // (what is drawn is the same as well)
                for p in 1..4 { let c = t.c("Mind Stone"); t.0.pl[p].library.extend([c; 12]); }
            });
            v.sort();
            v
        });
        assert!(!all[0].is_empty());
        assert_eq!(all[0], all[1], "{card}");
        assert_eq!(all[0], all[2], "{card}");
    }
}
#[test]
fn the_windfall_hint_tells_nothing() {
    let f = |other: &str| {
        let mut t = v(DUAL);
        t.put(0, V, 1);
        for p in 1..4 { t.put(p, "Scourge of Valkas", 1); for _ in 0..4 { t.hand(p, other) } }
        t.hand(0, "Windfall");
        t.hand(0, "Swamp");
        t.0.pl[0].land_drops = 0;
        super::seat::seated(&mut t, &[]);
        t.0.main_phase();
        hint(&t)
    };
    let a = f("Mountain");
    assert!(["Utvara Hellkite", "Chaos Warp"].iter().all(|o| f(o) == a));
}
#[test]
fn a_betrayal_doesnt_know_the_hand() {
    let f = |held: bool| {
        let mut t = v(DUAL);
        let (big, m) = (t.c("Utvara Hellkite"), t.c("Mountain"));
        for p in 1..4 {
            t.0.pl[p].library = vec![m; 30];
            if held { t.0.pl[p].hand = vec![big, m] } else { t.0.pl[p].hand = vec![m, m]; t.0.pl[p].library[7] = big }
        }
        t.hand(0, "Yahenni's Expertise");
        t.hand(0, "Inevitable Betrayal");
        let a = t.0.actions(0, false);
        t.0.ranked(0, a).into_iter().map(|x| format!("{:.3} {:?}", x.0, x.1)).collect::<Vec<_>>()
    };
    assert_eq!(f(true), f(false));
}
#[test]
fn a_bounce_land_waits_for_a_land() {
    // as the first land it would only return itself
    let mut t = v(&[]);
    for n in ["Dimir Aqueduct", "Swamp", "Mind Stone"] { t.hand(0, n) }
    t.0.finish_turn();
    assert_eq!((t.n(0, "Swamp"), t.n(0, "Dimir Aqueduct")), (1, 0));
    // alone it is kept
    let mut t = v(&[]);
    t.hand(0, "Dimir Aqueduct");
    t.0.pl[0].land_drops = 1;
    assert_eq!(t.0.pick_land(0), None);
    // with a land there it comes, and that one returns
    let mut t = v(&[("Swamp", 1)]);
    t.hand(0, "Dimir Aqueduct");
    t.0.finish_turn();
    assert_eq!((t.n(0, "Dimir Aqueduct"), t.n(0, "Swamp")), (1, 0));
    // any such land in any deck
    let db = db();
    let bounces = |c: CardId| db.cards[c as usize].r.trig.iter().any(|t| t.on == Ev::EnterSelf && matches!(t.fx.first(), Some(Fx::ReturnLand { .. })));
    let mut n = 0;
    for d in &db.decks {
        let Some(&b) = d.cards.iter().find(|&&c| bounces(c)) else { continue };
        let Some(&l) = d.cards.iter().find(|&&c| db.cards[c as usize].types & BASIC != 0) else { continue };
        let mut t = T::of(&d.slug);
        for p in 0..4 { t.0.pl[p].hand.clear() }
        t.0.pl[0].hand = vec![b, l];
        t.0.finish_turn();
        assert!(t.0.bf.iter().any(|m| m.ctrl == 0 && m.card == l) && t.0.pl[0].hand.contains(&b), "{}", d.slug);
        n += 1;
    }
    assert!(n > 3);
}
#[test]
fn teferi_stops_free_spells_too() {
    // suspended: the last counter is gone, but it can't be cast while that ability resolves
    let mut t = v(DUAL);
    t.put(0, "Teferi, Mage of Zhalfir", 1);
    let c = t.c("Scourge of Valkas");
    t.0.pl[1].suspended.push((c, 1));
    (t.0.active, t.0.turn) = (1, 2);
    t.0.begin_turn();
    assert_eq!(t.n(1, "Scourge of Valkas"), 0);
    // and cast from anywhere for free: not for the others, for him yes
    let mut t = v(DUAL);
    let c = t.c("Scourge of Valkas");
    assert!(t.0.castable_free(1, c));
    t.put(0, "Teferi, Mage of Zhalfir", 1);
    assert!(!t.0.castable_free(1, c) && t.0.castable_free(0, c));
}
#[test]
fn an_unpaid_ward_counters_the_curse() {
    // both without the mana for the one with ward: nothing is exiled; so X is no more than can be paid for
    let set = |lands: usize| {
        let mut t = v(&[("Island", lands)]);
        t.put(1, "Hulking Raptor", 1);
        t.put(2, SERVANT, 1);
        t.hand(0, "Curse of the Swine");
        t
    };
    let mut t = set(4);
    t.0.act(0, Action::Cast(From::Hand(0), 2));
    t.0.settle();
    assert_eq!((t.n(1, "Hulking Raptor"), t.n(2, SERVANT)), (1, 1));
    let t = set(4);
    let xs = |t: &T| t.0.actions(0, false).into_iter().filter_map(|a| if let Action::Cast(From::Hand(0), x) = a { Some(x) } else { None }).max();
    assert_eq!(xs(&t), Some(1));
    let mut t = set(6);
    assert_eq!(xs(&t), Some(2));
    t.0.act(0, Action::Cast(From::Hand(0), 2));
    t.0.settle();
    assert_eq!((t.n(1, "Hulking Raptor"), t.n(2, SERVANT)), (0, 0));
}
#[test]
fn suspended_whenever_it_could_be_cast() {
    let can = |t: &T| t.0.actions(0, true).iter().any(|a| matches!(a, Action::HandAbility(..)));
    let mut t = v(DUAL);
    t.0.active = 1;
    t.hand(0, "Inevitable Betrayal");
    assert!(!can(&t));
    t.put(0, "Leyline of Anticipation", 1);
    assert!(can(&t));
    t.put(2, "Teferi, Mage of Zhalfir", 1);
    assert!(!can(&t));
}
#[test]
fn blocks_that_save_a_life() {
    // two 6/6 and a 3/1 against two 4/4 and 5 life: the 4/4 would like to eat the 3/1, but then a 6/6 comes through
    let mut t = T::of("sai");
    for p in 0..4 { t.0.pl[p].hand.clear() }
    let mut plain = |p: u8, name: &str| {
        let id = t.put(p, name, 1);
        let i = t.0.idx(id).unwrap();
        t.0.bf[i].spoiled = true;
        id
    };
    let a = ["Utvara Hellkite", "Utvara Hellkite", "Fleshbag Marauder"].map(|n| plain(0, n));
    for _ in 0..2 { plain(1, "Scourge of Valkas"); }
    t.0.pl[1].life = 5;
    t.0.refresh();
    t.hit(&a.map(|id| (id, 1)));
    assert_eq!((t.0.pl[1].alive, t.life(1)), (true, 2));
}
#[test]
fn rites_before_the_marauders_trigger() {
    let set = |moves: &[crate::human::Move]| {
        let mut t = v(DUAL);
        t.put(0, V, 1);
        for p in 1..4 { t.put(p, SERVANT, 1); }
        t.hand(0, "Fleshbag Marauder");
        t.hand(0, "Village Rites");
        super::seat::seated(&mut t, moves);
        t.0.act(0, Action::Cast(From::Hand(0), 0));
        t.0.settle();
        t
    };
    let t = set(&[]);
    let Some(crate::human::Ask::Act { title, choices, hint, .. }) = t.0.human.as_ref().unwrap().ask.clone() else { panic!("{:?}", t.0.human.as_ref().unwrap().ask) };
    assert_eq!((title.as_str(), hint), ("Fleshbag Marauder's trigger is on the stack: respond first?", 0));
    assert_eq!(t.n(1, SERVANT), 1);
    // the Marauder itself for two cards, then the others' creatures
    let rites = t.c("Village Rites");
    let k = (1..choices.len()).find(|&k| choices[k].card == Some(rites)).unwrap();
    let t = set(&[crate::human::Move::Act(k)]);
    assert!(t.0.human.as_ref().unwrap().ask.is_some() || t.0.pl[0].hand.len() == 2);
}
#[test]
fn no_ritual_for_nothing() {
    // the Marauder would only take its own controller's creature: the mana buys nothing
    let mut t = v(&[]);
    for n in ["Accursed Marauder", "Dark Ritual", "Inevitable Betrayal", "Dimir Aqueduct", "Swamp", "Counterspell", "Swamp"] { t.hand(0, n) }
    t.0.finish_turn();
    assert!(t.0.pl[0].hand.contains(&t.c("Dark Ritual")));
    // with something to take it buys an edict
    let mut t = v(&[]);
    for p in 1..4 { t.put(p, "Scourge of Valkas", 1); }
    t.put(0, V, 1);
    t.put(0, SERVANT, 1);
    for n in ["Accursed Marauder", "Dark Ritual", "Swamp"] { t.hand(0, n) }
    t.0.finish_turn();
    assert!(!t.0.pl[0].hand.contains(&t.c("Dark Ritual")));
}

// ---- creatures that make the others sacrifice, in their turns
/// Vren and Fleshbag Marauder in hand, each opponent with one of these.
fn tribute(theirs: &str, with: &[&str]) -> T {
    let mut t = v(DUAL);
    t.put(0, V, 1);
    t.0.pl[0].cmd_zone = false;
    for n in with { t.put(0, n, 1); }
    for p in 1..4 { t.put(p, theirs, 1); }
    t.hand(0, "Fleshbag Marauder");
    t
}
/// Is the Marauder still in hand after the own turn, and after the next one?
fn kept(mut t: T) -> (bool, bool, usize) {
    t.0.finish_turn();
    let own = t.0.pl[0].hand.contains(&t.c("Fleshbag Marauder"));
    (t.0.active, t.0.turn) = (1, 2);
    t.0.begin_turn();
    t.0.end_turn();
    let then = t.0.pl[0].hand.contains(&t.c("Fleshbag Marauder"));
    (own, then, t.n(0, RAT))
}
#[test]
fn an_edict_waits_for_the_others_turns() {
    const SMALL: &str = "Squirrel 1/1";
    // for next to nothing it can wait, with the mana for it, and Vren counts in the end step of an opponent
    for by in ["Leyline of Anticipation", "Teferi, Mage of Zhalfir", "Final-Word Phantom"] { assert_eq!(kept(tribute(SMALL, &[by])), (true, false, 3), "{by}") }
    // without a way to cast it then, or without Vren's trigger, it doesn't; nor when it takes something now
    assert!(!kept(tribute(SMALL, &[])).0);
    assert!(!kept(tribute("Scourge of Valkas", &["Leyline of Anticipation"])).0);
    let a = Action::Cast(From::Hand(0), 0);
    let mut t = tribute(SMALL, &["Leyline of Anticipation"]);
    assert!(t.0.tribute_waits(0, a));
    let i = t.0.bf.iter().position(|m| m.card == t.c(V)).unwrap();
    t.0.bf.remove(i);
    assert!(!t.0.tribute_waits(0, a));
    // nor for somebody who could die before
    let mut t = tribute(SMALL, &["Leyline of Anticipation"]);
    t.0.pl[0].life = 2;
    t.put(2, "Utvara Hellkite", 3);
    assert!(!t.0.tribute_waits(0, a));
}
#[test]
fn a_vial_waits_as_well() {
    let mut t = tribute("Squirrel 1/1", &["Aether Vial"]);
    let i = t.0.bf.iter().position(|m| m.card == t.c("Aether Vial")).unwrap();
    let id = t.0.bf[i].id;
    let a = Action::Ability(id, 0, 0);
    t.0.bf[i].charge = 3;
    assert!(t.0.tribute_waits(0, a));
    t.0.bf[i].charge = 2;
    assert!(!t.0.tribute_waits(0, a));
}
#[test]
fn the_hint_waits_with_an_edict() {
    let hint = |theirs: &str| { let mut t = tribute(theirs, &["Leyline of Anticipation"]); super::seat::seated(&mut t, &[]); let a = t.0.actions(0, false); (a.len(), t.0.main_hint(0, a)) };
    // (it is offered all the same)
    assert_eq!(hint("Squirrel 1/1"), (1, None));
    assert!(matches!(hint("Scourge of Valkas"), (1, Some(Action::Cast(From::Hand(0), _)))));
}

// ---- Dress Down
/// It is the turn of player 1; Vren's player holds Dress Down.
fn dressed(with: &[&str]) -> T {
    let mut t = v(DUAL);
    t.hand(0, "Dress Down");
    for n in with { t.put(1, n, 1); }
    t.put(1, "Mountain", 12);
    (t.0.active, t.0.turn) = (1, 2);
    t
}
fn holds(t: &T) -> bool { t.0.pl[0].hand.contains(&t.c("Dress Down")) }
fn casts(t: &mut T, name: &str) {
    t.0.pl[1].hand.clear();
    t.hand(1, name);
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    t.0.settle();
}
#[test]
fn dress_down_for_a_land_only() {
    let mut t = v(DUAL);
    t.hand(0, "Dress Down");
    t.hand(0, "Island");
    (t.0.active, t.0.turn) = (3, 4);
    t.0.end_turn();
    assert!(holds(&t));
    // never in his own turn
    let mut t = v(DUAL);
    t.hand(0, "Dress Down");
    t.0.finish_turn();
    assert!(holds(&t));
}
#[test]
fn dress_down_before_a_dragon_enters() {
    // Lathliss and the Scourges would make a 5/5 and damage
    let set = || dressed(&["Lathliss, Dragon Queen", "Scourge of Valkas", "Scourge of Valkas"]);
    let mut t = set();
    casts(&mut t, "Scourge of Valkas");
    assert!(!holds(&t));
    assert_eq!((t.n(1, "Dragon 5/5"), t.n(1, "Scourge of Valkas"), t.0.pl[0].hand.len()), (0, 3, 1));
    // not for a creature that brings nothing
    let mut t = set();
    casts(&mut t, SERVANT);
    assert!(holds(&t));
    // nor without the mana, nor under an opposing Teferi
    let mut t = set();
    for m in t.0.bf.iter_mut().filter(|m| m.ctrl == 0) { m.tapped = true }
    casts(&mut t, "Scourge of Valkas");
    assert!(holds(&t) && t.n(1, "Dragon 5/5") == 1);
    let mut t = set();
    t.put(2, "Teferi, Mage of Zhalfir", 1);
    casts(&mut t, "Scourge of Valkas");
    assert!(holds(&t));
}
#[test]
fn dress_down_before_the_attack_triggers() {
    // each attacking Dragon would bring a 6/6
    let mut t = dressed(&["Utvara Hellkite", "Utvara Hellkite"]);
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert_eq!((holds(&t), t.n(1, "Dragon 6/6")), (false, 0));
    // nothing to stop
    let mut t = dressed(&[SERVANT]);
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert!(holds(&t));
}
#[test]
fn dress_down_before_the_damage() {
    // Rankle in the air: a card, a life and a creature of everybody's
    let mut t = dressed(&[]);
    let ids: Vec<(u32, u8)> = (0..3).map(|_| (t.put(1, "Rankle, Master of Pranks", 1), 0)).collect();
    for (k, &(id, _)) in ids.iter().enumerate() { let i = t.0.idx(id).unwrap(); t.0.bf[i].born = k as u32; }
    for _ in 0..3 { t.put(0, "Grazilaxx, Illithid Scholar", 1); }
    t.hit(&ids);
    assert!(!holds(&t));
}
#[test]
fn dress_down_breaks_a_combo() {
    let k = db().combos.iter().position(|c| c.name.starts_with("Gravecrawler dies again and again, each")).unwrap();
    let life = |held: bool| {
        let mut t = dressed(&["Gravecrawler", "Carrion Feeder", "Vengeful Dead"]);
        t.put(1, "Swamp", 1);
        if !held { t.0.pl[0].hand.clear() }
        t.0.act(1, Action::Combo(k));
        (t.life(0), holds(&t))
    };
    assert!(life(false).0 < 40);
    assert_eq!(life(true), (40, false));
}
#[test]
fn a_person_is_asked_about_dress_down() {
    use crate::human::{Ask, Move};
    let set = |name: &str, moves: &[Move]| { let mut t = dressed(&["Lathliss, Dragon Queen", "Scourge of Valkas", "Scourge of Valkas"]); super::seat::seated(&mut t, moves); casts(&mut t, name); t };
    let t = set("Scourge of Valkas", &[]);
    let Some(Ask::Act { title, choices, hint, .. }) = t.0.human.as_ref().unwrap().ask.clone() else { panic!("{:?}", t.0.human.as_ref().unwrap().ask) };
    assert!(title.contains("casts Scourge of Valkas"), "{title}");
    assert_eq!((choices.len(), hint), (2, 1));
    let t = set("Scourge of Valkas", &[Move::Act(1)]);
    assert_eq!((holds(&t), t.n(1, "Dragon 5/5")), (false, 0));
    let t = set("Scourge of Valkas", &[Move::Act(0)]);
    assert_eq!((holds(&t), t.n(1, "Dragon 5/5")), (true, 1));
    // not a word about what brings nothing
    assert!(set(SERVANT, &[]).0.human.as_ref().unwrap().ask.is_none());
    // before a combat
    let mut t = dressed(&["Utvara Hellkite", "Utvara Hellkite"]);
    super::seat::seated(&mut t, &[]);
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    let Some(Ask::Act { title, hint, .. }) = t.0.human.as_ref().unwrap().ask.clone() else { panic!() };
    assert!(title.starts_with("Before the combat of") && hint == 1, "{title}");
}

// ---- the sideboard
const HEAD: &str = "Head of the Hunt";
const WOLF: &str = "Wolf 2/2";
const HOPE: &str = "Hope of Ghirapur";
const VOIDWALKER: &str = "Dauthi Voidwalker";
/// Player 0 plays the list with the four cards of the sideboard in it.
fn side(lands: &[(&str, usize)]) -> T {
    let mut t = T::of("vren_side");
    for &(l, n) in lands { t.put(0, l, n); }
    for p in 0..4 { t.0.pl[p].hand.clear() }
    t
}
fn tempted(t: &mut T, n: u8, id: u32) {
    t.0.pl[0].ring = n;
    let i = t.0.idx(id).unwrap();
    t.0.bf[i].ring = Some(0);
    t.0.refresh();
}
#[test]
fn head_alone_makes_a_wolf_for_each() {
    let mut t = side(&[]);
    t.put(0, HEAD, 1);
    let (a, b, k) = (t.put(1, SERVANT, 1), t.put(2, SERVANT, 1), t.put(3, "Squirrel 1/1", 1));
    kill(&mut t, a, How::Destroy);
    kill(&mut t, b, How::Sacrifice);
    // a token too
    kill(&mut t, k, How::Destroy);
    assert_eq!((t.n(0, WOLF), t.0.vanished(0)), (3, 3));
    assert!(t.0.pl[1].gy.is_empty() && t.0.pl[1].gone.len() == 1);
    // exiled or bounced it wouldn't have died, and his own creatures do
    let (a, b, own) = (t.put(1, SERVANT, 1), t.put(1, SERVANT, 1), t.put(0, "Fleshbag Marauder", 1));
    kill(&mut t, a, How::Exile);
    kill(&mut t, b, How::Bounce);
    kill(&mut t, own, How::Destroy);
    assert_eq!((t.n(0, WOLF), t.0.pl[0].gy.len()), (3, 1));
}
#[test]
fn head_goes_with_the_others() {
    // it dies at the same time: they are still exiled, and there are Wolves
    let mut t = side(&[]);
    let mut all = vec![t.put(0, HEAD, 1)];
    for p in 1..4 { all.push(t.put(p, SERVANT, 1)) }
    t.0.leave_together(&all, How::Destroy);
    t.0.settle();
    assert_eq!((t.n(0, HEAD), t.n(0, WOLF), t.0.pl[0].gy.len()), (0, 3, 1));
    // the same by damage
    let mut t = side(&[]);
    let mut all = vec![t.put(0, HEAD, 1)];
    for p in 1..4 { all.push(t.put(p, SERVANT, 1)) }
    for id in all { let i = t.0.idx(id).unwrap(); t.0.bf[i].dmg = 9 }
    t.0.settle();
    assert_eq!((t.n(0, HEAD), t.n(0, WOLF)), (0, 3));
}
#[test]
fn with_vren_nobody_chooses_the_wolf() {
    let mut t = side(&[]);
    t.put(0, V, 1);
    t.put(0, HEAD, 1);
    let ids: Vec<u32> = (1..4).map(|p| t.put(p, SERVANT, 1)).collect();
    kill(&mut t, ids[0], How::Destroy);
    t.0.leave_together(&ids[1..], How::Sacrifice);
    t.0.settle();
    assert_eq!((t.n(0, WOLF), t.0.vanished(0)), (0, 3));
    t.0.end_turn();
    assert_eq!(t.n(0, RAT), 3);
}
#[test]
fn void_counter_or_wolf() {
    // a small card is no loss: the void; a big one that could be cast for free: rather a Wolf
    for (card, wolves) in [(SERVANT, 0), ("Lathliss, Dragon Queen", 1), ("Utvara Hellkite", 1)] {
        if !db().index.contains_key(card) { continue }
        let mut t = side(&[]);
        t.put(0, VOIDWALKER, 1);
        t.put(0, HEAD, 1);
        let a = t.put(1, card, 1);
        let commander = t.0.is_commander(&t.0.bf[t.0.idx(a).unwrap()]);
        kill(&mut t, a, How::Destroy);
        if commander { assert_eq!(t.n(0, WOLF), 0); continue }
        assert_eq!((t.n(0, WOLF), t.0.pl[1].void.len()), (wolves, 1 - wolves), "{card}");
    }
    // a token has no card for the void: a Wolf
    let mut t = side(&[]);
    t.put(0, VOIDWALKER, 1);
    t.put(0, HEAD, 1);
    let a = t.put(1, "Squirrel 1/1", 1);
    kill(&mut t, a, How::Destroy);
    assert_eq!(t.n(0, WOLF), 1);
}
#[test]
fn a_person_chooses_void_or_wolf() {
    let t = other("vren_side", "Which effect exiles it?", &["Wolf"], |t| {
        t.put(1, VOIDWALKER, 1);
        t.put(1, HEAD, 1);
        let a = t.put(0, "Fleshbag Marauder", 1);
        kill(t, a, How::Destroy);
    });
    assert_eq!((t.n(1, WOLF), t.0.pl[0].void.len()), (1, 0));
}
#[test]
fn head_under_dress_down() {
    let mut t = side(&[]);
    t.put(0, HEAD, 1);
    t.put(0, "Dress Down", 1);
    let a = t.put(1, SERVANT, 1);
    kill(&mut t, a, How::Destroy);
    assert_eq!((t.n(0, WOLF), t.0.pl[1].gy.len()), (0, 1));
}
#[test]
fn crafter_draws_for_rats() {
    let mut t = side(&[]);
    t.put(0, "Curiosity Crafter", 1);
    let r: Vec<u32> = (0..3).map(|_| t.put(0, RAT, 1)).collect();
    let m = t.put(0, "Fleshbag Marauder", 1);
    // three tokens draw a card each, the card doesn't
    t.hit(&[(r[0], 1), (r[1], 2), (r[2], 2), (m, 3)]);
    assert_eq!(t.0.pl[0].hand.len(), 3);
}
#[test]
fn crafter_sends_the_rats() {
    // into creatures that would eat a Rat or two, which it doesn't risk for the damage alone
    let sent = |with: bool| {
        let mut t = side(DUAL);
        if with { t.put(0, "Curiosity Crafter", 1); }
        t.put(0, "Skitter's Rat 1/1", 4);
        for p in 1..4 { t.put(p, SERVANT, 1); }
        (t.0.active, t.0.phase) = (0, Phase::Main1);
        let rat = t.c("Skitter's Rat 1/1");
        t.0.choose_attacks().iter().filter(|a| t.0.bf[t.0.idx(a.0).unwrap()].card == rat).count()
    };
    let (with, without) = (sent(true), sent(false));
    assert!(with == 4 && without < 4, "{with} {without}");
}
#[test]
fn crafter_doesnt_draw_him_out() {
    // ten Rats that nobody blocks, and six cards in the library: the draws are no choice, so some stay home
    let mut t = side(DUAL);
    t.put(0, "Curiosity Crafter", 1);
    t.put(0, "Skitter's Rat 1/1", 10);
    library(&mut t, 0, &["Island"; 6]);
    (t.0.active, t.0.phase) = (0, Phase::Main1);
    let a = t.0.choose_attacks();
    let rat = t.c("Skitter's Rat 1/1");
    let n = a.iter().filter(|a| t.0.bf[t.0.idx(a.0).unwrap()].card == rat).count();
    assert!(n < 6, "{n} attack");
}
#[test]
fn hope_silences_who_it_hit() {
    let mut t = side(DUAL);
    let h = t.put(0, HOPE, 1);
    assert!(!t.0.legal(0, Action::Ability(h, 0, 0)));
    t.hit(&[(h, 2)]);
    assert!(t.0.legal(0, Action::Ability(h, 0, 0)));
    t.0.phase = Phase::Main2;
    t.0.act(0, Action::Ability(h, 0, 0));
    t.0.settle();
    assert_eq!(t.0.pl.iter().map(|q| q.hushed).collect::<Vec<_>>(), [0, 0, 1, 0]);
    for p in [1, 2] {
        t.put(p, "Mountain", 9);
        t.put(p, "Island", 3);
        for n in [SERVANT, "Sol Ring", "Counterspell"] { t.hand(p, n) }
    }
    let can = |t: &T, p: u8, k: usize| t.0.may_cast(p, t.0.pl[p as usize].hand[k], None);
    // creature spells and lands still, nothing else, in his turn and in others'
    assert!(can(&t, 2, 0) && !can(&t, 2, 1) && !can(&t, 2, 2) && can(&t, 1, 1));
    t.0.finish_turn();
    while t.0.active != 0 {
        assert_eq!(t.0.pl[2].hushed, 1);
        t.0.begin_turn();
        t.0.finish_turn();
    }
    assert_eq!(t.0.pl[2].hushed, 1);
    t.0.begin_turn();
    assert_eq!(t.0.pl[2].hushed, 0);
}
#[test]
fn hope_waits_for_the_turn_of_who_left() {
    let mut t = side(&[]);
    t.0.pl[2].hushed = 1;
    t.0.active = 3;
    t.0.pl[0].alive = false;
    t.0.finish_turn();
    assert_eq!((t.0.active, t.0.pl[2].hushed), (1, 0));
}
#[test]
fn hope_goes_for_the_full_hand() {
    // the one who is ahead and has seven cards, not those with an empty hand; and it is the first thing after combat
    let mut t = side(DUAL);
    let h = t.put(0, HOPE, 1);
    for p in 1..4 { t.put(p, "Mountain", if p == 3 { 9 } else { 2 }); }
    t.put(3, "Sol Ring", 1);
    for _ in 0..7 { t.hand(3, "Mountain") }
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    assert_eq!(t.0.choose_attacks(), [(h, 3)]);
    t.hit(&[(h, 3)]);
    t.0.phase = Phase::Main2;
    assert_eq!(t.0.silence_first(0), Some(Action::Ability(h, 0, 0)));
    t.0.main_phase();
    assert_eq!((t.n(0, HOPE), t.0.pl[3].hushed), (0, 1));
}
#[test]
fn hope_looks_at_no_hidden_card() {
    // what is in the hand makes no difference, only how many cards
    let v = |card: &str| {
        let mut t = side(DUAL);
        let h = t.put(0, HOPE, 1);
        for _ in 0..4 { t.hand(1, card) }
        t.hit(&[(h, 1)]);
        t.0.phase = Phase::Main2;
        t.0.silence_first(0).is_some()
    };
    assert_eq!(v("Mountain"), v("Blasphemous Act"));
}
#[test]
fn ringsight_finds_a_kindred_card() {
    // Hope alone is legendary but colourless; the Ring makes another creature legendary, a black one: only black cards
    let mut t = side(DUAL);
    let r = t.put(0, "Fleshbag Marauder", 1);
    library(&mut t, 0, &["Sol Ring", "Counterspell", "Gix, Yawgmoth Praetor", "Island"]);
    play(&mut t, "Ringsight", 0);
    let has = |t: &T, n: &str| t.0.pl[0].hand.contains(&t.c(n));
    assert!(has(&t, "Gix, Yawgmoth Praetor") && t.0.pl[0].hand.len() == 1);
    let i = t.0.idx(r).unwrap();
    assert_eq!((t.0.bf[i].ring, t.0.pl[0].ring, t.0.view(i).legendary), (Some(0), 1, true));
    // no creature: the Ring tempts all the same, nothing is found
    let mut t = side(DUAL);
    library(&mut t, 0, &["Counterspell", "Gix, Yawgmoth Praetor", "Sol Ring"]);
    play(&mut t, "Ringsight", 0);
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].ring, t.0.pl[0].library.len()), (0, 1, 3));
    // a colourless bearer: nothing either
    let mut t = side(DUAL);
    t.put(0, HOPE, 1);
    library(&mut t, 0, &["Counterspell", "Sol Ring"]);
    play(&mut t, "Ringsight", 0);
    assert_eq!(t.0.pl[0].hand.len(), 0);
}
#[test]
fn a_person_chooses_the_bearer() {
    let play = |t: &mut T| {
        t.put(0, "Swamp", 4);
        t.put(0, "Island", 4);
        t.put(0, "Fleshbag Marauder", 1);
        t.put(0, "Malevolent Hermit", 1);
        t.0.pl[0].hand.clear();
        library(t, 0, &["Counterspell", "Gix, Yawgmoth Praetor"]);
        t.hand(0, "Ringsight");
        t.cast(0);
        t.0.settle();
    };
    let mut asked = 0;
    for (who, card) in [("Marauder", "Gix, Yawgmoth Praetor"), ("Hermit", "Counterspell")] {
        let r = std::panic::catch_unwind(|| other("vren_side", "Which creature becomes your Ring-bearer?", &[who], play));
        // (the hint is one of the two)
        let Ok(t) = r else { continue };
        asked += 1;
        assert!(t.0.pl[0].hand.contains(&t.c(card)));
    }
    assert_eq!(asked, 1);
}
#[test]
fn ring_one_no_bigger_blocker() {
    let mut t = side(&[]);
    let r = t.put(0, "Fleshbag Marauder", 1);
    let (big, small) = (t.put(1, "Lathliss, Dragon Queen", 1), t.put(1, SERVANT, 1));
    tempted(&mut t, 1, r);
    let may = |t: &T, b: u32, a: u32| t.0.may_block(&t.0.bf[t.0.idx(b).unwrap()], &t.0.bf[t.0.idx(a).unwrap()]);
    assert!(!may(&t, big, r) && may(&t, small, r));
    // power counts as it is now, and it is no ability: Dress Down doesn't change it
    t.put(0, "Dress Down", 1);
    assert!(!may(&t, big, r));
    // under another player's control it is no Ring-bearer any more, nor when it comes back
    let i = t.0.idx(r).unwrap();
    t.0.bf[i].ctrl = 2;
    t.0.refresh();
    assert_eq!((t.0.bf[i].ring, t.0.bf[i].kw & BEARER), (None, 0));
}
#[test]
fn ring_two_to_four() {
    for n in 1..=4 {
        let mut t = side(&[]);
        let r = t.put(0, "Fleshbag Marauder", 1);
        tempted(&mut t, n, r);
        library(&mut t, 0, &["Island", "Swamp"]);
        let lives: Vec<i32> = (0..4).map(|p| t.life(p)).collect();
        t.hit(&[(r, 1)]);
        // loot from two, three life of each opponent at four
        assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].gy.len()), (0, (n >= 2) as usize), "{n}");
        let lost: Vec<i32> = (0..4).map(|p| lives[p] - t.life(p)).collect();
        let k = if n == 4 { 3 } else { 0 };
        assert_eq!(lost, [0, 3 + k, k, k], "{n}");
    }
}
#[test]
fn ring_three_takes_the_blocker() {
    for (n, vren) in [(2, false), (3, false), (3, true)] {
        let mut t = side(&[]);
        let r = t.put(0, "Fleshbag Marauder", 1);
        if vren { t.put(0, V, 1); }
        // it must block, and would live
        let b = t.put(1, SERVANT, 1);
        let j = t.0.idx(b).unwrap();
        (t.0.bf[j].tset, t.0.bf[j].tkw) = ([0, 20], MUST_BLOCK);
        t.0.refresh();
        tempted(&mut t, n, r);
        library(&mut t, 0, &["Island", "Swamp"]);
        t.hit(&[(r, 1)]);
        assert_eq!(t.life(1), 40);
        assert_eq!(t.0.idx(b).is_none(), n == 3);
        if vren { assert_eq!(t.0.vanished(0), 1) }
    }
}
#[test]
fn the_ring_ends_at_four() {
    let mut t = side(DUAL);
    t.put(0, "Fleshbag Marauder", 1);
    for k in 1..=5 {
        for i in 0..t.0.bf.len() { t.0.bf[i].tapped = false }
        play(&mut t, "Ringsight", 0);
        assert_eq!(t.0.pl[0].ring, k.min(4));
        assert_eq!(t.0.bf.iter().filter(|m| m.ring.is_some()).count(), 1);
    }
}
#[test]
fn games_with_the_sideboard_are_sound() {
    conserved(["vren_side", "ghalta", "kastral", "sai"], 840..846);
    conserved(["wort", "vren_side", "gisa", "sidisi"], 850..854);
    conserved(["vren_side", "vren_side", "shigeki", "vren"], 860..864);
    for (seed, pod, seat) in [(9200, ["vren_side", "gisa", "satya", "hapatra"], 0u8), (9210, ["vren", "vren_side", "alena", "giada"], 0), (9220, ["loki", "vren_side", "sephiroth", "magar"], 1)] {
        super::seat::plays_in(pod, seat, seed, crate::human::Auto::Hints, 4);
        super::seat::plays_in(pod, seat, seed + 1000, crate::human::Auto::Random(Rng(seed)), 4);
    }
}

// ---- flash creatures in the others' fights
const DOG: &str = "Long-Bodied Grey Dog";
/// Player 3's turn, the last before player 0's, with these creatures of player 3 attacking him.
fn attacked(t: &mut T, by: &[&str]) -> Vec<u32> {
    let v: Vec<(u32, u8)> = by.iter().map(|n| (t.put(3, n, 1), 0)).collect();
    (t.0.active, t.0.turn) = (3, 4);
    t.hit(&v);
    v.into_iter().map(|a| a.0).collect()
}
#[test]
fn the_dog_brings_a_tapped_treasure() {
    let mut t = side(DUAL);
    play(&mut t, DOG, 0);
    let tr = t.0.bf.iter().find(|m| m.card == t.c("Treasure")).unwrap();
    assert!(tr.tapped);
    let d = &t.0.bf[t.0.idx(t.0.bf.iter().find(|m| m.card == t.c(DOG)).unwrap().id).unwrap()];
    assert!((d.p, d.t) == (2, 2) && d.kw & REACH != 0 && t.0.def(d.card).colors == 0 && t.0.def(d.card).kw & FLASH != 0);
}
#[test]
fn the_dog_ambushes() {
    // it eats a small attacker, a flyer too, and is exiled by Vren: a Rat at that end step
    for (who, flies) in [("Vren's Rat 1/1", false), (HOPE, true)] {
        let mut t = side(DUAL);
        t.put(0, V, 1);
        t.0.pl[0].cmd_zone = false;
        for i in 0..t.0.bf.len() { if t.0.def(t.0.bf[i].card).types & CREATURE != 0 { t.0.bf[i].tapped = true } }
        t.hand(0, DOG);
        let a = attacked(&mut t, &[who])[0];
        assert!(t.0.idx(a).is_none() && t.n(0, DOG) == 1 && t.life(0) == 40, "{who} {flies}");
        assert_eq!(t.0.vanished(0), 1);
        t.0.end_turn();
        assert_eq!(t.n(0, RAT), 1);
    }
}
#[test]
fn the_dog_saves_its_player() {
    // a flyer that would kill him: only reach helps, and it dies for him
    let mut t = side(DUAL);
    t.0.pl[0].life = 5;
    t.hand(0, DOG);
    attacked(&mut t, &["Lathliss, Dragon Queen"]);
    assert!(t.0.pl[0].alive && t.life(0) == 5 && t.n(0, DOG) == 0 && t.n(0, "Treasure") == 1);
    // the Phantom flies: the same
    let mut t = v(DUAL);
    t.0.pl[0].life = 5;
    t.hand(0, "Final-Word Phantom");
    attacked(&mut t, &["Lathliss, Dragon Queen"]);
    assert!(t.0.pl[0].alive && t.life(0) == 5);
}
#[test]
fn the_dog_waits_for_the_last_end_step() {
    // nothing to win in this fight (a 6/6 that costs six life of forty) nor in his own turn
    let mut t = side(DUAL);
    t.hand(0, DOG);
    t.0.main_phase();
    assert_eq!(t.n(0, DOG), 0);
    attacked(&mut t, &["Lathliss, Dragon Queen"]);
    assert_eq!((t.n(0, DOG), t.life(0)), (0, 34));
    // not in the end step of the first opponent, only in that of the last
    for (p, n) in [(1, 0), (3, 1)] {
        let mut t = side(DUAL);
        t.hand(0, DOG);
        (t.0.active, t.0.turn) = (p, 4);
        t.0.end_turn();
        assert_eq!(t.n(0, DOG), n, "{p}");
    }
}
#[test]
fn anything_with_flash_can_block_at_once() {
    // Head of the Hunt by its own flash, an ordinary creature by Leyline or Teferi, one through the Vial
    for (with, card) in [("", HEAD), ("Leyline of Anticipation", "Fleshbag Marauder"), ("Teferi, Mage of Zhalfir", "Lord Skitter, Sewer King"), ("Aether Vial", "Gix, Yawgmoth Praetor")] {
        let mut t = side(if with == "Aether Vial" { &[] } else { DUAL });
        if with != "" {
            let i = t.put(0, with, 1);
            let i = t.0.idx(i).unwrap();
            if with == "Aether Vial" { t.0.bf[i].charge = 3 } else { t.0.bf[i].tapped = true }
        }
        t.0.pl[0].life = 3;
        t.0.pl[0].cmd_zone = false;
        t.hand(0, card);
        attacked(&mut t, &["Fleshbag Marauder"]);
        assert!(t.0.pl[0].alive && t.life(0) == 3, "{with} {card}");
    }
    // without any of them it is too late
    let mut t = side(DUAL);
    t.0.pl[0].life = 3;
    t.0.pl[0].cmd_zone = false;
    t.hand(0, "Lord Skitter, Sewer King");
    attacked(&mut t, &["Fleshbag Marauder"]);
    assert!(!t.0.pl[0].alive);
}
#[test]
fn a_person_flashes_in_a_blocker() {
    // the question comes before blocks, the hint is the Dog, and it can block then
    let mut t = side(DUAL);
    t.hand(0, DOG);
    t.0.human = Some(Box::new(crate::human::Human::new(0, vec![])));
    let a = t.put(3, HOPE, 1);
    (t.0.active, t.0.turn) = (3, 4);
    t.hit(&[(a, 0)]);
    let Some(crate::human::Ask::Act { title, choices, hint, .. }) = t.0.human.as_ref().unwrap().ask.clone() else { panic!("not asked") };
    assert!(title.contains("before blocks") && choices[hint].card == Some(t.c(DOG)), "{title} {choices:?}");
}
#[test]
fn rats_crew_the_regalia() {
    // a Rat that came this turn can't attack but crews; the attack finds the next land, tapped, the rest goes to the bottom
    let mut t = side(DUAL);
    let r = t.put(0, "Skitter's Rat 1/1", 1);
    t.put(0, "The Regalia", 1);
    let i = t.0.idx(r).unwrap();
    t.0.bf[i].sick = true;
    t.0.refresh();
    library(&mut t, 0, &["Counterspell", "Negate", "Island", "Swamp"]);
    (t.0.active, t.0.phase) = (0, Phase::Combat);
    let n = t.n(0, "Island");
    t.0.combats(None);
    assert_eq!((t.n(0, "Island"), t.0.pl[0].library.len(), t.0.pl[0].library.last().copied()), (n + 1, 3, Some(t.c("Swamp"))));
    assert!(t.0.bf[t.0.idx(r).unwrap()].tapped && t.0.pl.iter().any(|q| q.life == 36));
    // a tapped one can't, and without a creature it stays where it is
    let mut t = side(DUAL);
    let r = t.put(0, "Skitter's Rat 1/1", 1);
    let g = t.put(0, "The Regalia", 1);
    let i = t.0.idx(r).unwrap();
    t.0.bf[i].tapped = true;
    assert!(!t.0.legal(0, Action::Crew(g)));
}
