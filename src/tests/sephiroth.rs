use super::*;
use super::seat_choices::other;

const S: &str = "Sephiroth, Fallen Hero";
const COMPANION: &str = "Spirited Companion";

fn s(lands: usize) -> T {
    let mut t = T::of("sephiroth");
    t.0.pl[0].hand.clear();
    t.0.pl[0].cmd_zone = false;
    if lands > 0 { t.put(0, "Plains", lands.div_ceil(2)); }
    if lands > 1 { t.put(0, "Mountain", lands / 2); }
    t
}
fn play(t: &mut T, name: &str, x: i32) {
    t.0.pl[0].hand.clear();
    t.hand(0, name);
    t.cast(x);
    t.0.settle();
}
fn counters(t: &T, id: u32) -> i32 { t.0.bf[t.0.idx(id).unwrap()].counters }
fn add(t: &mut T, id: u32, n: i32) { let i = t.0.idx(id).unwrap(); t.0.add_counters(i, n); t.0.refresh(); }
fn kw(t: &T, id: u32) -> u64 { t.0.bf[t.0.idx(id).unwrap()].kw }
fn top(t: &mut T, p: u8, name: &str) { let c = t.c(name); t.0.pl[p as usize].library.push(c); }
/// Player 0 uses this ability of a permanent.
fn use_it(t: &mut T, id: u32, k: u8) {
    assert!(t.0.legal(0, Action::Ability(id, k, 0)), "not legal");
    t.0.act(0, Action::Ability(id, k, 0));
    t.0.settle();
}

// ---- modified
#[test]
fn what_is_modified() {
    let mut t = s(0);
    let c: Vec<u32> = (0..6).map(|_| t.put(0, COMPANION, 1)).collect();
    assert_eq!(kw(&t, c[0]) & MODIFIED, 0);
    add(&mut t, c[1], 1);
    let i = t.0.idx(c[2]).unwrap();
    t.0.bf[i].stun = 1;
    let e = t.put(1, "Explorer's Scope", 1);
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].attached = c[3];
    // an Aura of another player doesn't modify, one's own does
    for (p, on) in [(1, c[4]), (0, c[5])] {
        let k = t.c("Sticky Fingers");
        let id = t.put(p, "Explorer's Scope", 1);
        let i = t.0.idx(id).unwrap();
        (t.0.bf[i].card, t.0.bf[i].types, t.0.bf[i].attached) = (k, ENCHANTMENT, on);
    }
    t.0.refresh();
    assert_eq!(c.iter().map(|&x| kw(&t, x) & MODIFIED != 0).collect::<Vec<_>>(), [false, true, true, true, false, true]);
}
#[test]
fn the_modified_attack_as_sevens() {
    let mut t = s(0);
    let c = t.put(0, S, 1);
    let v: Vec<u32> = (0..3).map(|_| t.put(0, COMPANION, 1)).collect();
    add(&mut t, v[0], 1);
    // he, one with a counter (8/6), one that gets the cell counter (7/5), one that stays 1/1
    t.hit(&[(c, 1), (v[0], 1), (v[1], 2), (v[2], 3)]);
    assert_eq!((t.life(1), t.life(2) + t.life(3)), (25, 33 + 39));
    // it lasts until end of turn, the counter stays
    t.0.finish_turn();
    let m = v[1..].iter().filter(|&&x| kw(&t, x) & MODIFIED != 0).count();
    assert_eq!(m, 1);
    assert_eq!((t.pt(v[0]), t.pt(v[1])), ((2, 2), (1, 1)));
}
#[test]
fn only_those_modified_at_resolution() {
    let mut t = s(0);
    let c = t.put(0, S, 1);
    let v = t.put(0, COMPANION, 1);
    let l = t.put(0, "Swiftblade Vindicator", 1);
    t.0.phase = Phase::Combat;
    let _ = c;
    let src = t.0.view(t.0.idx(c).unwrap());
    let fx: &'static Fx = &db().cards[t.c(S) as usize].r.trig[0].fx[0];
    add(&mut t, v, 1);
    let mut ctx = t.0.ctx(0, src);
    t.0.apply_sephiroth(fx, &mut ctx);
    assert_eq!((t.pt(v), t.pt(l)), ((8, 6), (7, 5)));
    // one that is modified later is not among them; and one that loses its counters stays 7/5
    let w = t.put(0, COMPANION, 1);
    add(&mut t, w, 1);
    assert_eq!(t.pt(w), (2, 2));
    let i = t.0.idx(v).unwrap();
    t.0.bf[i].counters = 0;
    t.0.refresh();
    assert_eq!(t.pt(v), (7, 5));
}
#[test]
fn counters_come_before_him() {
    // Araña's counter and his own: three sevens and more
    let mut t = s(0);
    let c = t.put(0, S, 1);
    let a = t.put(0, "Araña, Heart of the Spider", 1);
    let v: Vec<u32> = (0..2).map(|_| t.put(0, COMPANION, 1)).collect();
    t.hit(&[(c, 1), (v[0], 2), (v[1], 3), (a, 2)]);
    let lost: i32 = (1..4).map(|q| 40 - t.life(q)).sum();
    // 7 for him, 8 and 7 for two of the others, the third as it is
    assert!((23..=25).contains(&lost), "{lost}");
}
#[test]
fn double_strike_on_a_seven() {
    let mut t = s(0);
    let c = t.put(0, S, 1);
    let v = t.put(0, "Swiftblade Vindicator", 1);
    t.hit(&[(c, 1), (v, 2)]);
    assert_eq!((t.life(1), t.life(2)), (33, 26));
}
#[test]
fn akki_attacks_again() {
    let mut t = s(0);
    let c = t.put(0, S, 1);
    let a = t.put(0, "Akki Battle Squad", 1);
    let v = t.put(0, COMPANION, 1);
    add(&mut t, v, 1);
    t.0.phase = Phase::Combat;
    t.0.combats(Some(vec![(c, 1), (a, 2), (v, 3)]));
    let lost: i32 = (1..4).map(|q| 40 - t.life(q).max(0)).sum();
    // (one combat: at most 22)
    assert!(lost >= 30, "{lost}");
}
#[test]
fn he_plans_the_attack() {
    // three opponents at 14 with a blocker each: six small modified creatures kill nobody without him
    let mut t = s(0);
    t.put(0, S, 1);
    for _ in 0..5 { let v = t.put(0, COMPANION, 1); add(&mut t, v, 1); }
    for q in 1..4 { t.0.pl[q].life = 14; }
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert!(t.0.over && t.0.pl[0].alive, "{:?}", t.0.pl.iter().map(|q| q.life).collect::<Vec<_>>());
}
#[test]
fn whole_board_first_then_the_attack() {
    // Unbreakable Formation makes five sevens and more out of tokens: it is cast before combat
    let mut t = s(3);
    t.put(0, S, 1);
    t.put(0, COMPANION, 5);
    for q in 1..4 { t.0.pl[q].life = 13; }
    t.hand(0, "Unbreakable Formation");
    t.0.main_phase();
    t.0.phase = Phase::Combat;
    if !t.0.over { t.0.combats(None); }
    assert!(t.0.over && t.0.pl[0].alive, "{:?}", t.0.pl.iter().map(|q| q.life).collect::<Vec<_>>());
}

// ---- the graveyard
fn dies(t: &mut T, id: u32, how: How) { let i = t.0.idx(id).unwrap(); t.0.leave(i, how); t.0.settle(); }
#[test]
fn he_stays_in_the_graveyard_and_comes_back() {
    let mut t = s(3);
    let v = t.put(0, COMPANION, 1);
    add(&mut t, v, 1);
    let c = t.put(0, S, 1);
    dies(&mut t, c, How::Destroy);
    assert_eq!((t.0.pl[0].cmd_zone, t.0.pl[0].rests, t.0.pl[0].gy.len()), (false, true, 1));
    t.0.settle();
    assert!(!t.0.pl[0].cmd_zone);
    let a = Action::GyAbility(0, 0);
    assert!(t.0.legal(0, a));
    // the return waits for the end of the turn before one's own
    assert!(t.0.sleeper(a));
    t.0.act(0, a);
    t.0.settle();
    assert_eq!((t.n(0, S), t.n(0, COMPANION), t.0.pl[0].rests), (1, 0, false));
    let i = t.0.bf.iter().position(|m| m.card == t.c(S)).unwrap();
    assert!(t.0.bf[i].tapped);
}
#[test]
fn he_goes_home_without_anything_to_sacrifice() {
    let mut t = s(3);
    let c = t.put(0, S, 1);
    dies(&mut t, c, How::Destroy);
    assert!(t.0.pl[0].cmd_zone && !t.0.pl[0].rests);
    // and when he is exiled
    let mut t = s(3);
    let v = t.put(0, COMPANION, 1);
    add(&mut t, v, 1);
    let c = t.put(0, S, 1);
    dies(&mut t, c, How::Exile);
    assert!(t.0.pl[0].cmd_zone);
}
#[test]
fn exiled_from_the_graveyard_he_goes_home() {
    let mut t = s(3);
    let v = t.put(0, COMPANION, 1);
    add(&mut t, v, 1);
    let c = t.put(0, S, 1);
    dies(&mut t, c, How::Destroy);
    assert!(t.0.pl[0].rests);
    let k = t.0.pl[0].gy.pop().unwrap();
    t.0.pl[0].gone.push(k);
    t.0.astray = true;
    t.0.settle();
    assert!(t.0.pl[0].cmd_zone && !t.0.pl[0].rests);
}
#[test]
fn the_person_sends_him_home() {
    let t = other("sephiroth", "in your graveyard?", &["No"], |t| {
        t.put(0, "Plains", 3);
        let v = t.put(0, COMPANION, 1);
        add(t, v, 1);
        t.0.pl[0].cmd_zone = false;
        let c = t.put(0, S, 1);
        dies(t, c, How::Destroy);
    });
    assert!(t.0.pl[0].cmd_zone);
}
#[test]
fn he_comes_back_at_the_end_of_the_turn_before_mine() {
    let mut t = s(3);
    let v = t.put(0, COMPANION, 1);
    add(&mut t, v, 1);
    let c = t.put(0, S, 1);
    dies(&mut t, c, How::Destroy);
    t.0.active = 3;
    t.0.phase = Phase::Main2;
    t.0.end_step_instants();
    assert_eq!(t.n(0, S), 1);
}

#[test]
fn a_doomed_creature_pays_for_him() {
    let mut t = s(3);
    let v = t.put(0, "Laelia, the Blade Reforged", 1);
    let w = t.put(0, COMPANION, 1);
    for x in [v, w] { add(&mut t, x, 1) }
    let c = t.put(0, S, 1);
    dies(&mut t, c, How::Destroy);
    t.0.active = 1;
    let ids = [v];
    t.0.respond_sac(0, &ids, &|g| if let Some(i) = g.idx(v) { g.leave(i, How::Destroy) });
    assert!(t.n(0, S) == 1 && t.0.idx(v).is_none() && t.0.idx(w).is_some());
}
#[test]
fn akki_only_once_a_turn() {
    let mut t = s(0);
    t.put(0, "Akki Battle Squad", 1);
    let v = t.put(0, COMPANION, 1);
    add(&mut t, v, 1);
    t.0.phase = Phase::Combat;
    t.0.combats(Some(vec![(v, 1)]));
    // (the Companion twice, the Squad at most once: six)
    let lost: i32 = (1..4).map(|q| 40 - t.life(q)).sum();
    assert!((4..=12).contains(&lost), "{lost}");
    let i = t.0.bf.iter().position(|m| m.card == t.c("Akki Battle Squad")).unwrap();
    assert_eq!(t.0.bf[i].used & 1, 1);
}

// ---- small creatures and cards
#[test]
fn draws_for_small_creatures() {
    for (card, small, big) in [("Welcoming Vampire", 1, 0), ("Enduring Innocence", 1, 0), ("Tocasia's Welcome", 1, 1), ("Mentor of the Meek", 1, 0)] {
        for (name, n) in [("Swiftblade Vindicator", small), ("Loyal Warhound", big)] {
            let mut t = s(1);
            t.put(0, card, 1);
            t.0.pl[0].hand.clear();
            let c = t.c(name);
            t.0.enter(c, 0, 0, 0, false, false, None);
            t.0.settle();
            assert_eq!(t.0.pl[0].hand.len(), n, "{card} {name}");
        }
    }
}
#[test]
fn guide_of_souls() {
    let mut t = s(0);
    let g = t.put(0, "Guide of Souls", 1);
    let v = t.put(0, COMPANION, 1);
    t.0.pl[0].energy = 3;
    let life = t.life(0);
    t.hit(&[(v, 1)]);
    assert_eq!((t.0.pl[0].energy, t.life(1), counters(&t, v), kw(&t, v) & FLYING != 0), (0, 37, 2, true));
    let _ = g;
    let c = t.c(COMPANION);
    t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.settle();
    assert_eq!((t.life(0), t.0.pl[0].energy), (life + 1, 1));
}
#[test]
fn anim_pakal() {
    let mut t = s(0);
    let a = t.put(0, "Anim Pakal, Thousandth Moon", 1);
    let v = t.put(0, COMPANION, 1);
    t.hit(&[(v, 1)]);
    assert_eq!((counters(&t, a), t.n(0, "Gnome 1/1")), (1, 1));
    // a Gnome alone doesn't count
    let g = t.0.bf.iter().find(|m| m.card == t.c("Gnome 1/1")).unwrap().id;
    let i = t.0.idx(g).unwrap();
    (t.0.bf[i].tapped, t.0.bf[i].sick) = (false, false);
    t.hit(&[(g, 1)]);
    assert_eq!(counters(&t, a), 1);
}
#[test]
fn laelia_grows_for_exiled_cards() {
    let mut t = s(0);
    let l = t.put(0, "Laelia, the Blade Reforged", 1);
    top(&mut t, 0, "Plains");
    t.hit(&[(l, 1)]);
    assert_eq!((counters(&t, l), t.life(1), t.0.pl[0].exile.len()), (1, 37, 1));
    // once for a whole graveyard, whoever exiles it
    for _ in 0..3 { let c = t.c("Plains"); t.0.pl[0].gy.push(c) }
    let sc = t.put(1, "Bojuka Bog", 1);
    let _ = sc;
    let src = t.0.plain_view(t.c("Thraben Charm"), 1);
    let mut c = t.0.ctx(1, src);
    let fx: &'static Fx = &Fx::EmptyGraves;
    t.0.apply_sephiroth(fx, &mut c);
    t.0.settle();
    assert_eq!((counters(&t, l), t.0.pl[0].gy.len()), (2, 0));
}
#[test]
fn inti_discards_and_plays() {
    let mut t = s(0);
    let i = t.put(0, "Inti, Seneschal of the Sun", 1);
    t.put(0, "Plains", 6);
    for _ in 0..4 { t.hand(0, "Plains") }
    top(&mut t, 0, "Mountain");
    t.hit(&[(i, 1)]);
    // a discard of a spare land: a counter, trample, and the top card
    assert_eq!((counters(&t, i), t.0.pl[0].exile.len(), t.0.pl[0].hand.len()), (1, 1, 3));
}
#[test]
fn arcbound_mouser_moves_its_counters() {
    let mut t = s(0);
    let m = t.put(0, "Arcbound Mouser", 1);
    assert_eq!(t.pt(m), (1, 1));
    add(&mut t, m, 2);
    let g = t.put(0, "Gnome 1/1", 1);
    dies(&mut t, m, How::Destroy);
    assert_eq!(counters(&t, g), 3);
}
#[test]
fn aerith_leaves_her_counters() {
    let mut t = s(0);
    let a = t.put(0, "Aerith Gainsborough", 1);
    let l = t.put(0, "Laelia, the Blade Reforged", 1);
    let v = t.put(0, COMPANION, 1);
    t.0.gain(0, 3);
    t.0.settle();
    assert_eq!(counters(&t, a), 1);
    dies(&mut t, a, How::Destroy);
    assert_eq!((counters(&t, l), counters(&t, v)), (1, 0));
}
#[test]
fn zack_hands_on() {
    let mut t = s(1);
    let z = t.put(0, "Zack Fair", 1);
    add(&mut t, z, 2);
    let e = t.put(0, "Explorer's Scope", 1);
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].attached = z;
    let v = t.put(0, COMPANION, 1);
    t.0.refresh();
    t.0.phase = Phase::Combat;
    let k = Action::Ability(z, 0, 0);
    if t.0.legal(0, k) { t.0.act(0, k) } else { panic!("not legal") }
    t.0.settle();
    let i = t.0.idx(e).unwrap();
    assert_eq!((counters(&t, v), t.0.bf[i].attached, kw(&t, v) & INDESTRUCTIBLE != 0), (3, v, true));
}
#[test]
fn mikaeus_spreads() {
    let mut t = s(4);
    play(&mut t, "Mikaeus, the Lunarch", 3);
    let m = t.0.bf.iter().find(|x| x.card == t.c("Mikaeus, the Lunarch")).unwrap().id;
    assert_eq!(t.pt(m), (3, 3));
    let v = t.put(0, COMPANION, 1);
    let i = t.0.idx(m).unwrap();
    t.0.bf[i].sick = false;
    use_it(&mut t, m, 1);
    assert_eq!((counters(&t, m), counters(&t, v)), (2, 1));
}
#[test]
fn lion_sash_eats() {
    let mut t = s(1);
    let l = t.put(0, "Lion Sash", 1);
    let c = t.c("Lathliss, Dragon Queen");
    t.0.pl[1].gy.push(c);
    use_it(&mut t, l, 0);
    assert_eq!((counters(&t, l), t.pt(l), t.0.pl[1].gy.len()), (1, (2, 2), 0));
}
/// Attached only when nothing else makes a creature modified.
#[test]
fn lion_sash_stays_a_creature() {
    let joins = |t: &T, l: u32| t.0.actions(0, false).iter().any(|a| matches!(a, Action::Equip(e, _) if *e == l));
    let mut t = s(4);
    for q in 0..4 { t.0.pl[q].gy.clear() }
    let l = t.put(0, "Lion Sash", 1);
    let v = t.put(0, COMPANION, 1);
    t.0.refresh();
    assert!(joins(&t, l));
    // something to eat
    let c = t.c("Lathliss, Dragon Queen");
    t.0.pl[1].gy.push(c);
    assert!(!joins(&t, l));
    t.0.pl[1].gy.clear();
    // other gear
    let g = t.put(0, "Explorer's Scope", 1);
    assert!(!joins(&t, l));
    let i = t.0.idx(g).unwrap();
    t.0.bf.remove(i);
    assert!(joins(&t, l));
    // a modified creature is there already
    let i = t.0.idx(v).unwrap();
    t.0.add_counters(i, 1);
    t.0.refresh();
    assert!(!joins(&t, l));
}
#[test]
fn stonecoil_is_protected_from_two_colours() {
    let mut t = s(4);
    play(&mut t, "Stonecoil Serpent", 4);
    let i = t.0.bf.iter().position(|x| x.card == t.c("Stonecoil Serpent")).unwrap();
    assert_eq!((t.0.bf[i].p, t.0.bf[i].kw & (REACH | TRAMPLE)), (4, REACH | TRAMPLE));
    let l = t.put(1, "Laelia, the Blade Reforged", 1);
    let b = t.put(1, S, 1);
    let i = t.0.bf.iter().position(|x| x.card == t.c("Stonecoil Serpent")).unwrap();
    assert!(t.0.may_block(&t.0.bf[t.0.idx(l).unwrap()], &t.0.bf[i]));
    assert!(!t.0.may_block(&t.0.bf[t.0.idx(b).unwrap()], &t.0.bf[i]));
}
#[test]
fn thorin_needs_a_story() {
    let mut t = s(0);
    let th = t.put(0, "Thorin Oakenshield", 1);
    let v = t.put(0, COMPANION, 1);
    t.0.settle();
    assert!(!t.0.pl[0].story && t.0.ward_of(t.0.idx(v).unwrap()).is_none());
    let a = t.put(0, "Explorer's Scope", 1);
    let b = t.put(0, "Sol Ring", 1);
    t.0.settle();
    assert!(t.0.pl[0].story && t.0.ward_of(t.0.idx(v).unwrap()).is_some());
    // for the rest of the game
    for x in [a, b] { dies(&mut t, x, How::Destroy) }
    assert!(t.0.ward_of(t.0.idx(th).unwrap()).is_some());
}
#[test]
fn vincent_hits_everybody() {
    let mut t = s(0);
    let v = t.put(0, "Vincent, Vengeful Atoner", 1);
    let p = t.pt(v).0;
    add(&mut t, v, 7 - p);
    t.hit(&[(v, 1)]);
    assert_eq!((t.life(1), t.life(2), t.life(3)), (33, 33, 33));
}
#[test]
fn bandit_with_offspring() {
    let mut t = s(4);
    play(&mut t, "Prosperous Bandit", 1);
    let v: Vec<(i32, i32)> = t.0.bf.iter().filter(|m| m.card == t.c("Prosperous Bandit")).map(|m| (m.p, m.t)).collect();
    assert_eq!(v.len(), 2);
    assert!(v.contains(&(1, 1)), "{v:?}");
}
#[test]
fn black_widow_draws_with_the_others() {
    let mut t = s(0);
    let b = t.put(0, "Black Widow, Agile Avenger", 1);
    t.0.pl[0].hand.clear();
    t.0.draw(1, 1);
    t.0.settle();
    assert_eq!(counters(&t, b), 0);
    t.0.draw(1, 1);
    t.0.settle();
    assert_eq!((counters(&t, b), t.0.pl[0].hand.len()), (1, 1));
}
#[test]
fn deflecting_palm_sends_it_back() {
    let mut t = s(2);
    let a = t.put(1, "Lathliss, Dragon Queen", 1);
    t.hand(0, "Deflecting Palm");
    t.0.active = 1;
    let (l0, l1, p) = (t.life(0), t.life(1), t.pt(a).0);
    t.hit(&[(a, 0)]);
    assert_eq!((t.life(0), t.life(1)), (l0, l1 - p));
}
#[test]
fn tragic_arrogance_keeps_one_of_each() {
    let mut t = s(5);
    let best = t.put(0, S, 1);
    t.put(0, COMPANION, 2);
    let big = t.put(1, "Lathliss, Dragon Queen", 1);
    t.put(1, "Gnome 1/1", 1);
    t.put(1, "Sol Ring", 1);
    play(&mut t, "Tragic Arrogance", 0);
    // the Companion is an enchantment as well; theirs: the Gnome serves for both types
    assert!(t.0.idx(best).is_some() && t.0.idx(big).is_none());
    assert_eq!((t.n(0, COMPANION), t.n(1, "Gnome 1/1"), t.n(1, "Sol Ring")), (1, 1, 0));
    assert_eq!(t.n(0, "Plains") + t.n(0, "Mountain"), 5);
}
#[test]
fn borrowed_knowledge() {
    let mut t = s(4);
    for _ in 0..6 { t.hand(1, "Mountain") }
    t.hand(0, "Borrowed Knowledge");
    t.hand(0, "Plains");
    let n = t.0.pl[1].hand.len();
    t.cast(1);
    t.0.settle();
    assert_eq!(t.0.pl[0].hand.len(), n);
}
#[test]
fn removal_with_gifts() {
    for (card, token) in [("Generous Gift", "Elephant 3/3"), ("Stroke of Midnight", "Human 1/1")] {
        let mut t = s(3);
        let l = t.put(1, "Lathliss, Dragon Queen", 1);
        play(&mut t, card, 0);
        assert!(t.0.idx(l).is_none());
        assert_eq!(t.n(1, token), 1);
    }
    let mut t = s(1);
    let l = t.put(1, "Lathliss, Dragon Queen", 1);
    let n = t.0.lands(1);
    play(&mut t, "Erode", 0);
    assert!(t.0.idx(l).is_none());
    assert_eq!(t.0.lands(1), n + 1);
}
#[test]
fn scope_and_lens_and_bitterthorn() {
    let mut t = s(0);
    let v = t.put(0, COMPANION, 1);
    let e = t.put(0, "Explorer's Scope", 1);
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].attached = v;
    top(&mut t, 0, "Plains");
    t.0.refresh();
    let n = t.0.lands(0);
    t.hit(&[(v, 1)]);
    assert_eq!(t.0.lands(0), n + 1);
    let mut t = s(5);
    play(&mut t, "Glimmer Lens", 0);
    let r = t.0.bf.iter().find(|m| m.card == t.c("Rebel 2/2")).unwrap().id;
    assert!(kw(&t, r) & MODIFIED != 0 && t.0.bf.iter().any(|m| m.attached == r));
    let mut t = s(5);
    play(&mut t, "Bitterthorn, Nissa's Animus", 0);
    let r = t.0.bf.iter().find(|m| m.card == t.c("Phyrexian Germ")).unwrap().id;
    let i = t.0.idx(r).unwrap();
    t.0.bf[i].sick = false;
    let n = t.0.lands(0);
    t.hit(&[(r, 1)]);
    assert_eq!((t.life(1), t.0.lands(0)), (39, n + 1));
}
#[test]
fn windbrisk_heights_counts_attackers() {
    let mut t = s(1);
    let w = t.put(0, "Windbrisk Heights", 1);
    let i = t.0.idx(w).unwrap();
    (t.0.bf[i].hidden, t.0.bf[i].hid_of) = (Some(t.c(COMPANION)), 0);
    let v: Vec<u32> = (0..3).map(|_| t.put(0, "Gnome 1/1", 1)).collect();
    t.hit(&[(v[0], 1), (v[1], 1)]);
    t.0.phase = Phase::Main2;
    assert!(!t.0.legal(0, Action::Ability(w, 0, 0)));
    t.hit(&[(v[2], 1)]);
    assert_eq!(t.0.pl[0].raiders, 3);
}
#[test]
fn lands_come_in_right() {
    let mut t = s(1);
    t.hand(0, "Boros Garrison");
    t.0.act(0, Action::Land(From::Hand(0)));
    t.0.settle();
    assert_eq!((t.0.lands(0), t.0.pl[0].hand.len()), (1, 1));
    let g = t.put(0, "Boros Garrison", 1);
    let i = t.0.idx(g).unwrap();
    assert_eq!(t.0.perm_mana(&t.0.bf[i]), 2);
}

// ---- the cards that were cut
#[test]
fn practiced_offense_and_flashback() {
    let mut t = s(5);
    let v = t.put(0, COMPANION, 3);
    play(&mut t, "Practiced Offense", 0);
    assert_eq!(counters(&t, v), 1);
    assert_eq!(t.0.pl[0].gy.len(), 1);
    assert!(t.0.bf.iter().any(|m| m.kw & (DOUBLE | LIFELINK) != 0));
    assert!(t.0.legal(0, Action::Cast(From::Gy(0), 0)));
}
#[test]
fn duty_beyond_death() {
    let mut t = s(2);
    let g = t.put(0, "Gnome 1/1", 1);
    let v = t.put(0, "Laelia, the Blade Reforged", 1);
    play(&mut t, "Duty Beyond Death", g as i32);
    assert_eq!((t.n(0, "Gnome 1/1"), counters(&t, v), kw(&t, v) & INDESTRUCTIBLE != 0), (0, 1, true));
}
#[test]
fn zenith_on_the_second_spell() {
    let mut t = s(4);
    t.put(0, "Cosmogrand Zenith", 1);
    for k in 0..2 {
        play(&mut t, COMPANION, 0);
        let soldiers = t.n(0, "Human Soldier 1/1");
        let grown = t.0.bf.iter().filter(|m| m.counters > 0).count();
        assert_eq!(soldiers + grown > 0, k == 1);
    }
}
#[test]
fn closet_gives_and_gets() {
    let mut t = s(0);
    let c = t.put(0, "Costume Closet", 1);
    let v = t.put(0, COMPANION, 1);
    use_it(&mut t, c, 0);
    assert_eq!((counters(&t, c), counters(&t, v)), (1, 1));
    dies(&mut t, v, How::Destroy);
    assert_eq!(counters(&t, c), 2);
}
#[test]
fn raiju_counts_the_others() {
    let mut t = s(0);
    let r = t.put(0, "Thundering Raiju", 1);
    let v = t.put(0, COMPANION, 1);
    let w = t.put(0, "Gnome 1/1", 1);
    add(&mut t, v, 1);
    let _ = w;
    t.hit(&[(r, 1)]);
    // one or two others are modified, by the choice for the new counter
    let n = [v, w].iter().filter(|&&x| kw(&t, x) & MODIFIED != 0).count() as i32;
    assert_eq!((t.life(2), t.life(3)), (40 - n, 40 - n));
    assert_eq!(n, 2);
}
#[test]
fn javelineers_and_slice() {
    let mut t = s(0);
    let j = t.put(0, "Icatian Javelineers", 1);
    assert!(kw(&t, j) & MODIFIED != 0);
    use_it(&mut t, j, 0);
    assert_eq!(kw(&t, j) & MODIFIED, 0);
    let mut t = s(0);
    t.put(0, "Mountain", 1);
    t.hand(0, "Ghostfire Slice");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.put(1, S, 1);
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    assert_eq!(t.0.card_view(t.c("Ghostfire Slice"), 0).colors, 0);
}
#[test]
fn scholar_fetches() {
    let mut t = s(0);
    let h = t.put(0, "Scholar of New Horizons", 1);
    t.put(1, "Mountain", 3);
    let n = t.0.lands(0);
    use_it(&mut t, h, 0);
    assert_eq!((t.0.lands(0), counters(&t, h)), (n + 1, 0));
    let mut t = s(4);
    let h = t.put(0, "Scholar of New Horizons", 1);
    t.0.pl[0].hand.clear();
    use_it(&mut t, h, 0);
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn scrollsmith_gives_back_a_spell() {
    let mut t = s(3);
    let (a, b) = (t.c("Boros Charm"), t.c("Plains"));
    t.0.pl[0].gy.extend([a, b]);
    play(&mut t, "Practiced Scrollsmith", 0);
    assert_eq!(t.0.pl[0].exile.iter().map(|e| e.card).collect::<Vec<_>>(), [a]);
}
#[test]
fn legion_leadership_is_a_spell_or_a_land() {
    const L: &str = "Legion Leadership";
    // a 3/1 has power 6 and first strike until end of turn
    let mut t = s(2);
    t.hand(0, L);
    let a = t.put(0, "Loyal Warhound", 1);
    let p = t.pt(a).0;
    assert_eq!(p, 3);
    t.0.phase = Phase::Combat;
    t.0.act(0, Action::Cast(From::Hand(0), 0));
    t.0.settle();
    assert_eq!((t.pt(a).0, kw(&t, a) & FIRST != 0), (2 * p, true));
    assert!(t.0.pl[0].gy.contains(&t.c(L)));
    t.0.finish_turn();
    assert_eq!((t.pt(a).0, kw(&t, a) & FIRST), (p, 0));
    // the pilot casts it after blocks when that kills
    let mut t = s(2);
    let a = t.put(0, "Loyal Warhound", 1);
    t.hand(0, L);
    let d = t.put(1, "Lathliss, Dragon Queen", 1);
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].tapped = true;
    t.0.pl[1].life = 2 * p;
    t.hit(&[(a, 1)]);
    assert!(t.life(1) <= 0, "{}", t.life(1));
    // short of lands it is a land, tapped, of both colours; the card again when it leaves
    let mut t = s(1);
    t.hand(0, L);
    let Some(f) = t.0.pick_land(0) else { panic!("no land") };
    t.0.act(0, Action::Land(f));
    let m = t.0.bf.last().unwrap();
    assert!(m.card == t.c("Legion Stronghold") && m.tapped);
    let i = t.0.bf.len() - 1;
    t.0.bf[i].tapped = false;
    t.0.refresh();
    t.0.kill(i);
    assert!(t.0.pl[0].gy.contains(&t.c(L)));
    // with another land in hand, or with five on the battlefield, it stays a spell
    let mut t = s(1);
    t.hand(0, L);
    t.hand(0, "Mountain");
    assert!(matches!(t.0.pick_land(0), Some(From::Hand(1))));
    let mut t = s(5);
    t.hand(0, L);
    assert!(t.0.pick_land(0).is_none());
}
#[test]
fn rotisserie_is_eaten() {
    let mut t = s(6);
    let r = t.put(0, "Rotisserie Elemental", 1);
    let i = t.0.idx(r).unwrap();
    t.0.bf[i].charge = 2;
    t.hit(&[(r, 1)]);
    let gone = t.0.idx(r).is_none();
    // three counters and the sacrifice: four cards, or it goes on
    assert_eq!(t.0.pl[0].exile.len(), if gone { 4 } else { 0 });
    if !gone { assert_eq!(t.0.bf[t.0.idx(r).unwrap()].charge, 3) }
}
#[test]
fn brynhildr_chapters() {
    let mut t = s(2);
    top(&mut t, 0, S);
    play(&mut t, "Summon: Brynhildr", 0);
    assert_eq!(t.0.pl[0].exile.len(), 1);
    // nobody can play it in time: the next chapter makes it playable again
    t.0.finish_turn();
    assert_eq!((t.0.pl[0].exile.len(), t.0.pl[0].gone.len()), (0, 1));
    while t.0.active != 0 { t.0.begin_turn(); t.0.finish_turn(); }
    t.0.begin_turn();
    assert_eq!((t.0.pl[0].exile.len(), t.0.pl[0].haste_next), (1, true));
}
#[test]
fn farewell_leaves_ones_own_creatures() {
    let f = |mine: &[&str], theirs: &[&str], gy: usize| {
        let mut t = s(6);
        for n in mine { t.put(0, n, 1); }
        for q in 1..4 { for n in theirs { t.put(q, n, 1); } }
        for q in 1..4 { for _ in 0..gy { let c = t.c("Lathliss, Dragon Queen"); t.0.pl[q as usize].gy.push(c) } }
        play(&mut t, "Farewell", 0);
        t
    };
    // artifacts of the others go, one's own creatures stay
    let t = f(&["Laelia, the Blade Reforged", "Swiftblade Vindicator"], &["Sol Ring", "Mind's Eye"], 1);
    assert_eq!((t.n(0, "Laelia, the Blade Reforged"), t.n(1, "Mind's Eye"), t.0.pl[1].gy.len()), (1, 0, 0));
    // behind on creatures, they go
    let t = f(&["Swiftblade Vindicator"], &["Lathliss, Dragon Queen"], 0);
    assert_eq!((t.n(0, "Swiftblade Vindicator"), t.n(1, "Lathliss, Dragon Queen")), (0, 0));
}
#[test]
fn games_with_sephiroth_are_sound() {
    conserved(["sephiroth", "kastral", "gisa", "ghalta"], 0..10);
    conserved(["sai", "sephiroth", "hapatra", "loki"], 20..28);
    conserved(["sephiroth", "sephiroth", "shigeki", "satya"], 40..46);
    conserved(["cuts", "xyris", "sephiroth", "giada"], 60..68);
}

// ---- repairs
use super::seat::seated;
/// Player 1 casts this spell in its main phase.
fn theirs(t: &mut T, name: &str) {
    (t.0.active, t.0.phase) = (1, Phase::Main1);
    t.hand(1, name);
    let h = t.0.pl[1].hand.len() - 1;
    t.0.act(1, Action::Cast(From::Hand(h), t.0.def(t.0.pl[1].hand[h]).plain_x().min(t.0.def(t.0.pl[1].hand[h]).r.pick_one.len() as i32)));
    t.0.settle();
}
fn resting(t: &mut T) { let c = t.c(S); t.0.pl[0].gy.push(c); t.0.pl[0].rests = true; }
fn hint(t: &T) -> Option<crate::human::Move> { t.0.human.as_ref().unwrap().ask.as_ref().map(|a| a.hint()) }
#[test]
fn a_doomed_creature_brings_him_back_by_the_hint() {
    // what the pilot does is the person's hint
    for person in [false, true] {
        let mut t = s(3);
        t.put(1, "Swamp", 4);
        let v = t.put(0, "Grenzo, Havoc Raiser", 1);
        add(&mut t, v, 1);
        resting(&mut t);
        if person { seated(&mut t, &[]) }
        theirs(&mut t, "Go for the Throat");
        if person { assert_eq!(hint(&t), Some(crate::human::Move::Act(1))) } else { assert_eq!((t.n(0, S), t.0.idx(v)), (1, None)) }
    }
}
#[test]
fn minus_five_is_answered_too() {
    let mut t = s(3);
    let v = t.put(0, "Grenzo, Havoc Raiser", 1);
    add(&mut t, v, 1);
    resting(&mut t);
    t.0.active = 1;
    t.0.enter(t.c("The Mightstone and Weakstone"), 1, 1, 0, false, false, None);
    t.0.settle();
    assert_eq!((t.n(0, S), t.0.idx(v)), (1, None));
}
#[test]
fn krenko_attacks_as_a_seven() {
    for modified in [false, true] {
        let mut t = s(0);
        let c = t.put(0, S, 1);
        let k = t.put(0, "Krenko, Tin Street Kingpin", 1);
        if modified { add(&mut t, k, 1) }
        t.hit(&[(c, 1), (k, 2)]);
        assert_eq!(t.n(0, "Goblin 1/1"), if modified { 9 } else { 8 });
    }
}
#[test]
fn vincents_counter_comes_first() {
    let mut t = s(0);
    let v = t.put(0, "Vincent, Vengeful Atoner", 1);
    add(&mut t, v, 3);
    t.hit(&[(v, 1)]);
    assert_eq!((t.life(1), t.life(2), t.life(3), t.pt(v)), (34, 34, 34, (7, 7)));
}
#[test]
fn gear_goes_on_an_attacker() {
    for (gear, lands) in [("Pip-Boy 3000", 2), ("Explorer's Scope", 1), ("Glimmer Lens", 2)] {
        let mut t = s(lands);
        t.put(0, S, 1);
        t.put(0, "Loyal Warhound", 2);
        t.put(0, gear, 1);
        t.0.main_phase();
        assert!(t.0.bf.iter().any(|m| m.attached != 0), "{gear}");
    }
}
#[test]
fn the_ox_is_not_tapped_for_mana() {
    let mut t = s(3);
    let b = t.put(0, "Restless Bivouac", 1);
    t.0.act(0, Action::Ability(b, 0, 0));
    t.0.settle();
    t.hand(0, "Swiftblade Vindicator");
    t.hand(0, "Zack Fair");
    assert_eq!(t.0.mana_available(0), 0);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(1), 1)));
    // after combat, or for a person, it is a land like any other
    t.0.phase = Phase::Main2;
    assert!(t.0.legal(0, Action::Cast(From::Hand(1), 1)));
    t.0.phase = Phase::Main1;
    seated(&mut t, &[]);
    assert!(t.0.legal(0, Action::Cast(From::Hand(1), 1)));
    // (in the copies that try it as well; but it isn't the hint)
    assert!(t.0.probe().legal(0, Action::Cast(From::Hand(1), 1)) && t.0.probe().probe().legal(0, Action::Cast(From::Hand(1), 1)));
    assert!(!t.0.legal_without_it(0, Action::Cast(From::Hand(1), 1)));
}
#[test]
fn lands_that_all_became_creatures_still_make_mana() {
    let mut t = T::of("shigeki");
    t.0.drop_triggers();
    t.put(0, "Forest", 9);
    t.hand(0, "Rude Awakening");
    t.0.act(0, Action::Cast(From::Hand(0), 1));
    t.0.settle();
    // (8 are tapped for it, the ninth in response)
    assert_eq!(t.0.mana_available(0), 10);
}
#[test]
fn zack_gives_himself_for_another() {
    for person in [false, true] {
        let mut t = s(1);
        t.put(1, "Swamp", 4);
        let c = t.put(0, S, 1);
        let z = t.put(0, "Zack Fair", 1);
        add(&mut t, z, 1);
        if person { seated(&mut t, &[]) }
        theirs(&mut t, "Go for the Throat");
        if person { assert_eq!(hint(&t), Some(crate::human::Move::Act(1))); continue }
        assert_eq!((t.0.idx(c).is_some(), t.0.idx(z)), (true, None));
        assert_eq!(counters(&t, c), 2);
    }
    // from exile he saves nobody
    let mut t = s(1);
    t.put(1, "Plains", 4);
    let c = t.put(0, S, 1);
    let z = t.put(0, "Zack Fair", 1);
    theirs(&mut t, "Swords to Plowshares");
    assert_eq!((t.0.idx(c), t.0.idx(z).is_some()), (None, true));
}
#[test]
fn combat_abilities_for_a_person_at_any_time() {
    let mut t = s(6);
    let z = t.put(0, "Zack Fair", 1);
    let h = t.put(0, "Sunhome, Fortress of the Legion", 1);
    let (a, b) = (Action::Ability(z, 0, 0), Action::Ability(h, 0, 0));
    let v = t.0.actions(0, false);
    assert!(!v.contains(&a) && !v.contains(&b));
    seated(&mut t, &[]);
    let v = t.0.actions(0, false);
    assert!(v.contains(&a) && v.contains(&b));
    // but they alone don't keep the main phase open, nor are they the hint
    t.0.human_main(0);
    assert!(!t.0.over);
    t.hand(0, COMPANION);
    t.0.human_main(0);
    let Some(crate::human::Ask::Act { choices, .. }) = &t.0.human.as_ref().unwrap().ask else { panic!() };
    assert!(choices.len() >= 4);
}
#[test]
fn sunhome_before_combat() {
    let t = other("sephiroth", "gets the ability", &[COMPANION], |t| {
        t.0.pl[0].hand.clear();
        t.put(0, "Plains", 2);
        t.put(0, "Mountain", 2);
        t.put(0, COMPANION, 1);
        t.put(0, "Loyal Warhound", 1);
        let h = t.put(0, "Sunhome, Fortress of the Legion", 1);
        t.0.act(0, Action::Ability(h, 0, 0));
        t.0.settle();
    });
    assert!(t.0.bf.iter().any(|m| m.card == t.c(COMPANION) && m.kw & DOUBLE != 0));
}
#[test]
fn palm_against_a_spell() {
    for (life, person) in [(4, false), (4, true), (40, false)] {
        let mut t = s(2);
        t.put(1, "Mountain", 4);
        t.0.pl[0].life = life;
        t.hand(0, "Deflecting Palm");
        if person { seated(&mut t, &[]) }
        // (at the player: nothing else to shoot at)
        let v = t.0.card_view(t.c("Ghostfire Slice"), 1);
        t.0.active = 1;
        t.0.dmg_player(0, 4, &v, false);
        if person { assert_eq!(hint(&t), Some(crate::human::Move::Act(1))); continue }
        assert_eq!((t.life(0), t.life(1)), if life == 4 { (4, 36) } else { (36, 40) });
    }
}
#[test]
fn stonecoil_is_protected_from_its_own_side() {
    let mut t = s(2);
    let c = t.put(0, S, 1);
    add(&mut t, c, 1);
    let st = t.0.enter(t.c("Stonecoil Serpent"), 0, 0, 3, false, false, None);
    t.0.drop_triggers();
    let i = t.0.idx(st).unwrap();
    let red_white = db().cards[t.c(S) as usize].colors;
    assert!(!t.0.targetable_as(i, 0, Some((red_white, CREATURE))) && t.0.targetable_as(i, 0, Some((1, CREATURE))));
    assert!(!t.0.targetable_as(i, 1, Some((red_white, INSTANT))) && t.0.targetable_as(i, 1, Some((4, INSTANT))));
    t.0.phase = Phase::Combat;
    let (src, fx) = (t.0.view(t.0.idx(c).unwrap()), &db().cards[t.c(S) as usize].r.trig[0].fx);
    let mut ctx = t.0.ctx(0, src);
    t.0.run(fx, &mut ctx);
    assert_eq!(t.0.bf[t.0.idx(st).unwrap()].cells, 0);
    // (it is modified by its counters all the same)
    assert_eq!(t.pt(st), (10, 8));
}
#[test]
fn without_its_target_nothing_of_it_happens() {
    // the person aims at a creature of somebody else, who makes it hexproof in response
    for answer in [false, true] {
        let t = other("sephiroth", "cell counter", &["Lathliss, Dragon Queen"], |t| {
            t.0.pl[0].hand.clear();
            let c = t.put(0, S, 1);
            let v = t.put(0, COMPANION, 1);
            add(t, v, 1);
            t.put(1, "Lathliss, Dragon Queen", 1);
            t.put(1, "Forest", 3);
            if answer { t.hand(1, "Tamiyo's Safekeeping") }
            t.0.phase = Phase::Combat;
            let (src, fx) = (t.0.view(t.0.idx(c).unwrap()), &db().cards[t.c(S) as usize].r.trig[0].fx);
            let mut ctx = t.0.ctx(0, src);
            t.0.run(fx, &mut ctx);
        });
        let v = t.0.bf.iter().find(|m| m.card == t.c(COMPANION)).unwrap();
        assert_eq!((v.p, v.t), if answer { (2, 2) } else { (8, 6) });
    }
}
#[test]
fn a_snapshot_names_the_counters() {
    let mut t = s(0);
    let v = t.put(0, COMPANION, 1);
    let i = t.0.idx(v).unwrap();
    (t.0.bf[i].cells, t.0.bf[i].shields, t.0.bf[i].ckw) = (1, 2, FLYING);
    let snap = t.0.snap();
    assert_eq!(snap.bf.iter().find(|m| m.0 == v).unwrap().14, "cell, 2 shield, flying");
}
#[test]
fn diamond_city_shields_a_creature() {
    let mut t = s(0);
    let d = t.put(0, "Diamond City", 1);
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].shields = 1;
    let v = t.put(0, "Swiftblade Vindicator", 1);
    t.0.pl[0].newcomers = 2;
    t.0.main_phase();
    assert!(kw(&t, v) & MODIFIED != 0 && t.0.bf[t.0.idx(v).unwrap()].shields == 1);
}
