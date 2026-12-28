//! Ivy's deck: copies of spells with one target, mutate (702.140, 731 and the rulings), Auras that do more than P/T.
use super::*;
use crate::human::*;

const IVY: &str = "Ivy, Gleeful Spellthief";
const ELF: &str = "Elvish Mystic";
const TRITON: &str = "Triton Fortune Hunter";
const TRYGON: &str = "Trygon Predator"; // 2/3 flier, no Human

fn v(lands: usize) -> T {
    let mut t = T::of("ivy");
    for q in 0..4 { let c = t.c(if q == 0 { "Forest" } else { "Mountain" }); t.0.pl[q].library = vec![c; 60] }
    if lands > 0 { t.put(0, "Breeding Pool", lands); }
    t
}
fn ivy(t: &mut T) -> u32 { t.0.pl[0].cmd_zone = false; t.put(0, IVY, 1) }
fn at(t: &T, id: u32) -> &Perm { &t.0.bf[t.0.idx(id).unwrap()] }
/// A card from hand on this target; it must be legal.
fn aim_x(t: &mut T, name: &str, x: i32, on: u32) {
    let c = t.c(name);
    t.0.pl[0].hand.insert(0, c);
    assert!(t.0.cast_at(0, x, on), "{name}: can't be cast on that");
}
fn aim(t: &mut T, name: &str, on: u32) { aim_x(t, name, 0, on) }
fn can(t: &mut T, name: &str, x: i32, on: u32) -> bool {
    let c = t.c(name);
    t.0.pl[0].hand.insert(0, c);
    let ok = t.0.legal(0, Action::At(From::Hand(0), x, on));
    t.0.pl[0].hand.remove(0);
    ok
}
fn auras(t: &T, on: u32) -> Vec<String> { t.0.bf.iter().filter(|m| m.attached == on).map(|m| t.0.def(m.card).name.clone()).collect() }
fn hand(t: &T) -> usize { t.0.pl[0].hand.len() }
fn named(t: &T, p: u8, name: &str) -> usize { t.0.bf.iter().filter(|m| m.ctrl == p && t.0.def(m.card).name == name).count() }
fn merge(t: &mut T, id: u32, name: &str, over: bool) { let c = t.c(name); t.0.merge(id, c, true, over); t.0.settle() }
/// An opponent casts the first card of its hand.
fn theirs(t: &mut T, q: u8, name: &str) {
    t.0.active = q;
    t.hand(q, name);
    let k = t.0.pl[q as usize].hand.len() - 1;
    let a = Action::Cast(From::Hand(k), 0);
    assert!(t.0.legal(q, a), "{name}");
    t.0.act(q, a);
}

// ---- Ivy
#[test]
fn an_aura_on_another_creature_comes_as_a_token_for_ivy_too() {
    let mut t = v(4);
    let (i, e) = (ivy(&mut t), t.put(0, ELF, 1));
    aim(&mut t, "Mantle of the Wolf", e);
    assert_eq!((t.pt(i), t.pt(e)), ((6, 5), (5, 5)));
    let copy = t.0.bf.iter().position(|m| m.attached == i).unwrap();
    assert!(t.0.view(copy).token && t.0.def(t.0.bf[copy].card).name == "Mantle of the Wolf");
    // the token's own leaving triggers, and it goes to no graveyard
    t.0.leave(copy, How::Destroy);
    t.0.settle();
    assert_eq!((t.n(0, "Wolf 2/2"), t.0.pl[0].gy.len()), (2, 0));
}
#[test]
fn a_spell_on_ivy_herself_isnt_copied() {
    let mut t = v(4);
    let (i, e) = (ivy(&mut t), t.put(0, ELF, 1));
    aim(&mut t, "Mantle of the Wolf", i);
    assert_eq!((t.pt(i), t.pt(e), t.0.bf.iter().filter(|m| m.attached != 0).count()), ((6, 5), (1, 1), 1));
}
#[test]
fn the_copy_isnt_cast_and_its_draw_counts() {
    let mut t = v(1);
    let (_, h) = (ivy(&mut t), t.put(0, TRITON, 1));
    t.put(0, "Season of Growth", 1);
    // Pym Particles draws for the spell and its copy; heroic and Season of Growth see one cast
    aim(&mut t, "Pym Particles", h);
    assert_eq!(hand(&t), 4);
}
#[test]
fn it_resolves_first_and_even_if_the_spell_is_countered() {
    let mut t = v(1);
    let (i, e) = (ivy(&mut t), t.put(0, ELF, 1));
    t.hand(1, "Counterspell");
    t.put(1, "Island", 2);
    t.0.any.ivy = true;
    aim(&mut t, "Pym Particles", e);
    if t.0.pl[1].gy.is_empty() { return } // (the pilot let it through)
    assert!(at(&t, i).kw & UNBLOCKABLE != 0 && at(&t, e).kw & UNBLOCKABLE == 0);
    assert_eq!(hand(&t), 1);
}
#[test]
fn an_opponents_removal_on_somebody_else_is_never_copied() {
    let mut t = v(0);
    let i = ivy(&mut t);
    let g = t.put(0, "Precursor Golem", 1);
    t.0.leave(t.0.idx(g).unwrap(), How::Exile);
    let b = t.put(0, "Migratory Greathorn", 1);
    let k = t.0.idx(b).unwrap();
    t.0.bf[k].counters = 10;
    t.put(1, "Mountain", 6);
    theirs(&mut t, 1, "Chaos Warp");
    assert!(t.0.idx(i).is_some());
    assert_eq!(named(&t, 0, "Migratory Greathorn"), 0);
}
#[test]
fn an_opponents_aura_is_copied_for_her() {
    let mut t = v(0);
    let i = ivy(&mut t);
    t.put(1, "Giver of Runes", 1);
    t.put(1, "Plains", 6);
    theirs(&mut t, 1, "Battle Mastery");
    assert!(at(&t, i).kw & DOUBLE != 0, "she may copy a spell of any player");
    let k = t.0.bf.iter().find(|m| m.attached == i).unwrap();
    assert_eq!((k.ctrl, k.owner, k.copy), (0, 0, true));
}
#[test]
fn no_copy_if_she_is_no_legal_target() {
    let mut t = v(1);
    let (i, e) = (ivy(&mut t), t.put(0, ELF, 1));
    // protection from blue
    let k = t.0.idx(i).unwrap();
    t.0.bf[k].tprot = 2;
    aim(&mut t, "Pym Particles", e);
    assert_eq!((hand(&t), at(&t, i).kw & UNBLOCKABLE), (1, 0));
}
#[test]
fn a_kicked_copy_is_kicked_and_the_legend_rule_leaves_one_ivy() {
    let mut t = v(9);
    let e = { ivy(&mut t); t.put(0, TRYGON, 1) };
    aim_x(&mut t, "Rite of Replication", 1, e);
    assert_eq!((named(&t, 0, TRYGON), named(&t, 0, IVY)), (6, 1));
    assert!(t.0.bf.iter().any(|m| t.0.is_commander(m)), "the pilot keeps the card and not a token");
}
#[test]
fn with_a_nonlegendary_creature_on_top_every_copy_stays_and_copies_too() {
    let mut t = v(10);
    let (i, e) = (ivy(&mut t), t.put(0, TRYGON, 1));
    merge(&mut t, i, "Gemrazer", true);
    aim_x(&mut t, "Rite of Replication", 1, e);
    assert_eq!((named(&t, 0, TRYGON), named(&t, 0, "Gemrazer")), (6, 6));
    let all: Vec<u32> = t.0.bf.iter().filter(|m| t.0.def(m.card).name == "Gemrazer").map(|m| m.id).collect();
    for &g in &all { let k = t.0.idx(g).unwrap(); assert!(t.0.is_echo(k) && at(&t, g).kw & (FLYING | REACH | TRAMPLE) == FLYING | REACH | TRAMPLE && t.pt(g) == (4, 4)) }
    assert_eq!(all.iter().filter(|&&g| t.0.is_commander(at(&t, g))).count(), 1, "only the merged permanent with the card is the commander");
    // six of them now, each with its own copy of the next spell
    aim(&mut t, "Pym Particles", e);
    assert_eq!(hand(&t), 7);
}
#[test]
fn a_token_that_isnt_legendary_stays_beside_her() {
    let mut t = v(5);
    let e = { ivy(&mut t); t.put(0, TRYGON, 1) };
    aim(&mut t, "Quantum Misalignment", e);
    assert_eq!((named(&t, 0, TRYGON), named(&t, 0, IVY)), (2, 2));
    // a copy of that token isn't legendary either
    let k = t.0.bf.iter().find(|m| m.copy && t.0.def(m.card).name == IVY).unwrap().id;
    t.0.copy_token(k, 0, 1, false, None, None);
    t.0.settle();
    assert_eq!(named(&t, 0, IVY), 3);
    // rebound: cast again for free in the next upkeep, and copied again
    assert_eq!(t.0.pl[0].suspended.len(), 1);
    t.0.end_turn();
    for _ in 0..3 { t.0.begin_turn(); t.0.end_turn() }
    t.0.begin_turn();
    assert_eq!(named(&t, 0, TRYGON) + named(&t, 0, IVY), 5 + 1 + 3, "the original and three Ivys copy, or the spell went to one of them");
}
#[test]
fn a_player_as_a_second_target_means_no_copy() {
    let mut t = v(6);
    let e = { ivy(&mut t); t.put(0, TRITON, 1) };
    aim(&mut t, "Echocasting Symposium", e);
    assert_eq!((named(&t, 0, TRITON), named(&t, 0, IVY), hand(&t)), (2, 1, 1), "heroic sees it, Ivy doesn't");
    assert_eq!(t.0.pl[0].paradigm.len(), 1);
}
#[test]
fn errant_copies_the_copy() {
    let mut t = v(3);
    let (i, e) = (ivy(&mut t), t.put(0, TRYGON, 1));
    let r = t.put(0, "Errant, Street Artist", 1);
    aim(&mut t, "Pym Particles", e);
    assert!(at(&t, r).tapped);
    assert_eq!(hand(&t), 3);
    assert!(at(&t, i).kw & at(&t, e).kw & UNBLOCKABLE != 0);
    // she doesn't copy what was cast
    let k = t.0.idx(i).unwrap();
    t.0.leave(k, How::Exile);
    let mut t = v(3);
    let e = t.put(0, TRYGON, 1);
    let r = t.put(0, "Errant, Street Artist", 1);
    aim(&mut t, "Pym Particles", e);
    assert!(!at(&t, r).tapped);
}

// ---- mutate
#[test]
fn over_or_under_and_everything_that_stays() {
    for over in [true, false] {
        let mut t = v(0);
        let i = ivy(&mut t);
        let k = t.0.idx(i).unwrap();
        (t.0.bf[k].counters, t.0.bf[k].tapped) = (2, true);
        t.put(0, "Tanglespan Lookout", 1);
        t.0.attach_next(i);
        t.put(0, "Eel Umbra", 1);
        let had = t.0.pl[0].newcomers;
        merge(&mut t, i, "Sea-Dasher Octopus", over);
        let m = at(&t, i);
        let d = t.0.def(m.card);
        assert_eq!((d.name.as_str(), d.legendary, d.mv), if over { ("Sea-Dasher Octopus", false, 3) } else { (IVY, true, 2) });
        assert_eq!((m.p, m.t), if over { (5, 5) } else { (5, 4) });
        assert!(m.tapped && !m.sick && m.counters == 2 && m.kw & FLYING != 0 && t.0.is_echo(t.0.idx(i).unwrap()));
        assert_eq!((t.0.pl[0].newcomers, auras(&t, i).len()), (had, 1), "the same object: nothing entered");
        assert!(t.0.is_commander(m) && t.0.view(t.0.idx(i).unwrap()).commander);
        // the ability from the Octopus, wherever it lies
        t.hit(&[(i, 1)]);
        assert_eq!(hand(&t), 1);
        assert_eq!((t.life(1), t.0.pl[1].cmd_dmg[0]), (35, 5), "still the commander");
    }
}
#[test]
fn mutating_onto_another_creature_mutates_a_copy_onto_ivy() {
    let mut t = v(3);
    let (i, e) = (ivy(&mut t), t.put(0, TRYGON, 1));
    let lands = t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0).count();
    aim_x(&mut t, "Migratory Greathorn", MUTATE, e);
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0).count(), lands + 2, "both have mutated");
    let (a, b) = (at(&t, i), at(&t, e));
    assert_eq!((a.pile.len(), b.pile.len()), (2, 2));
    assert_eq!((a.pile.iter().filter(|x| x.real.is_some()).count(), b.pile.iter().filter(|x| x.real.is_some()).count()), (1, 2));
    assert!(a.kw & b.kw & FLYING != 0);
    // she dies: only her card goes anywhere, the copy is a token
    let k = t.0.idx(i).unwrap();
    t.0.leave(k, How::Destroy);
    t.0.settle();
    assert!(t.0.pl[0].cmd_zone && t.0.pl[0].gy.is_empty());
    // the other one takes both cards along
    let k = t.0.idx(e).unwrap();
    t.0.leave(k, How::Destroy);
    assert_eq!(t.0.pl[0].gy.len(), 2);
}
#[test]
fn abilities_from_below_trigger_for_each_mutation() {
    let mut t = v(0);
    let e = t.put(0, TRYGON, 1);
    t.put(1, "Sol Ring", 3);
    merge(&mut t, e, "Gemrazer", true);
    assert_eq!(t.n(1, "Sol Ring"), 2);
    let lands = t.untapped(0);
    merge(&mut t, e, "Migratory Greathorn", false);
    assert_eq!(t.n(1, "Sol Ring"), 1, "Gemrazer again");
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0).count(), 1);
    let _ = lands;
    assert_eq!((t.pt(e), at(&t, e).pile.len()), ((4, 4), 3));
}
#[test]
fn only_onto_a_nonhuman_creature_that_you_own() {
    let mut t = v(6);
    let pia = t.put(0, "Pia, Aether Ascetic", 1);
    let far = t.put(1, TRYGON, 1);
    let own = t.put(0, TRYGON, 1);
    assert!(!can(&mut t, "Gemrazer", MUTATE, pia) && !can(&mut t, "Gemrazer", MUTATE, far) && can(&mut t, "Gemrazer", MUTATE, own));
    // one that you own under somebody else's control will do
    let k = t.0.idx(own).unwrap();
    t.0.bf[k].ctrl = 1;
    assert!(can(&mut t, "Gemrazer", MUTATE, own));
    // and it isn't taken over by that
    aim_x(&mut t, "Gemrazer", MUTATE, own);
    assert_eq!((at(&t, own).ctrl, at(&t, own).owner), (1, 0));
}
#[test]
fn the_mutate_cost_replaces_the_mana_cost() {
    let mut t = v(3);
    let e = t.put(0, TRYGON, 1);
    assert!(can(&mut t, "Gemrazer", MUTATE, e));
    t.hand(0, "Gemrazer");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)), "four mana otherwise");
}
#[test]
fn it_enters_as_a_creature_if_the_target_is_gone() {
    let mut t = v(3);
    let e = t.put(0, ELF, 1);
    // (whatever triggers on the cast takes it away: here Legolas is not needed, the target is simply no longer legal)
    let k = t.0.idx(e).unwrap();
    t.0.bf[k].tprot = 0;
    let c = t.c("Gemrazer");
    t.0.pl[0].hand.insert(0, c);
    t.put(0, "Vesuvan Duplimancy", 1);
    assert!(t.0.cast_at(0, MUTATE, e));
    assert_eq!((named(&t, 0, "Gemrazer"), t.n(0, ELF)), (1, 1), "the token copies the creature as it was");
    let mut t = v(0);
    t.0.pl[0].hand.clear();
    let g = t.c("Gemrazer");
    t.0.merge(9999, g, true, true);
    assert_eq!(named(&t, 0, "Gemrazer"), 0);
}
#[test]
fn bounce_exile_and_return() {
    // to hand: every card; the commander there too, or to the command zone
    let mut t = v(0);
    let e = t.put(0, TRYGON, 1);
    merge(&mut t, e, "Gemrazer", true);
    let k = t.0.idx(e).unwrap();
    t.0.leave(k, How::Bounce);
    assert_eq!(hand(&t), 2);
    // exiled until something leaves: both come back, as two creatures
    let mut t = v(0);
    let e = t.put(0, TRYGON, 1);
    merge(&mut t, e, "Gemrazer", true);
    t.put(1, "Plains", 3);
    t.put(1, "Island", 3);
    theirs(&mut t, 1, "Detention Sphere");
    assert!(t.0.idx(e).is_none());
    let s = t.0.bf.iter().position(|m| t.0.def(m.card).name == "Detention Sphere").unwrap();
    assert_eq!(t.0.bf[s].exiled.len(), 2);
    t.0.leave(s, How::Destroy);
    t.0.settle();
    assert_eq!((named(&t, 0, "Gemrazer"), named(&t, 0, TRYGON)), (1, 1));
    // flickered: the same
    let e = t.0.bf.iter().find(|m| t.0.def(m.card).name == TRYGON).unwrap().id;
    merge(&mut t, e, "Migratory Greathorn", true);
    let was = (named(&t, 0, "Gemrazer"), t.0.pl[0].gone.len());
    t.0.flicker(&[e], 0, false, false);
    assert_eq!((named(&t, 0, "Migratory Greathorn"), named(&t, 0, TRYGON), (named(&t, 0, "Gemrazer"), t.0.pl[0].gone.len())), (1, 1, was));
}
#[test]
fn a_token_below_a_card_is_no_token_and_the_other_way_round() {
    let mut t = v(0);
    let w = t.put(0, "Beast 3/3", 1);
    merge(&mut t, w, "Gemrazer", true);
    let k = t.0.idx(w).unwrap();
    assert!(!t.0.view(k).token);
    t.0.leave(k, How::Destroy);
    assert_eq!((t.0.pl[0].gy.len(), t.n(0, "Beast 3/3")), (1, 0));
    let w = t.put(0, "Beast 3/3", 1);
    merge(&mut t, w, "Gemrazer", false);
    let k = t.0.idx(w).unwrap();
    assert!(t.0.view(k).token && t.pt(w) == (3, 3));
    t.0.leave(k, How::Destroy);
    assert_eq!(t.0.pl[0].gy.len(), 2, "the card below goes to the graveyard all the same");
}
#[test]
fn a_stolen_look_at_its_copy() {
    // a token copy of a merged permanent has the abilities of all of it, and mutates on
    let mut t = v(0);
    let i = ivy(&mut t);
    merge(&mut t, i, "Sea-Dasher Octopus", true);
    t.0.copy_token(i, 0, 1, false, None, None);
    t.0.settle();
    let c = t.0.bf.iter().find(|m| m.copy).unwrap().id;
    let k = t.0.idx(c).unwrap();
    t.0.bf[k].sick = false;
    assert!(t.0.is_echo(k) && at(&t, c).kw & FLYING != 0 && t.pt(c) == (2, 2));
    t.hit(&[(c, 1)]);
    assert_eq!((hand(&t), t.life(1), t.0.pl[1].cmd_dmg[0]), (1, 38, 0), "no commander damage from a copy");
    merge(&mut t, c, "Gemrazer", true);
    assert!(!t.0.view(t.0.idx(c).unwrap()).token);
    assert_eq!(t.0.parts(at(&t, c).card).len(), 3);
    assert!(t.0.is_echo(t.0.idx(c).unwrap()) && t.pt(c) == (4, 4));
}
#[test]
fn twenty_one_from_the_merged_commander() {
    let mut t = v(0);
    let i = ivy(&mut t);
    t.0.pl[1].cmd_dmg[0] = 17;
    merge(&mut t, i, "Gemrazer", true);
    t.hit(&[(i, 1)]);
    assert!(!t.0.pl[1].alive);
}
#[test]
fn the_pilot_mutates_over_ivy_with_something_bigger() {
    let mut t = v(3);
    let i = ivy(&mut t);
    aim_x(&mut t, "Gemrazer", MUTATE, i);
    assert_eq!(t.pt(i), (4, 4));
}

// ---- who else looks at targets
#[test]
fn golems_share_what_one_of_them_gets() {
    let mut t = v(0);
    t.put(0, "Precursor Golem", 1);
    t.put(0, "Golem 3/3", 2);
    t.put(0, "Breeding Pool", 3);
    let g = t.0.bf.iter().find(|m| t.0.def(m.card).name == "Golem 3/3").unwrap().id;
    aim(&mut t, "Overprotect", g);
    assert_eq!(t.0.bf.iter().filter(|m| m.types & CREATURE != 0).map(|m| (m.p, m.t)).collect::<Vec<_>>(), vec![(6, 6); 3]);
    // an opponent's removal takes all of them; Auras aren't copied
    aim(&mut t, "Super Intelligence", g);
    assert_eq!(t.0.bf.iter().filter(|m| m.attached != 0).count(), 1);
    t.0.end_turn();
    t.put(1, "Mountain", 3);
    theirs(&mut t, 1, "Chaos Warp");
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & CREATURE != 0).count(), 0);
}
#[test]
fn the_golem_comes_with_two_more() {
    let mut t = v(5);
    t.hand(0, "Precursor Golem");
    t.cast(0);
    assert_eq!((t.n(0, "Precursor Golem"), t.n(0, "Golem 3/3")), (1, 2));
}
#[test]
fn the_drake_draws_for_copies_too() {
    let mut t = v(1);
    let (i, e) = (ivy(&mut t), t.put(0, ELF, 1));
    merge(&mut t, i, "Stormchaser Drake", false);
    aim(&mut t, "Pym Particles", e);
    assert_eq!(hand(&t), 3, "two from the spells, one because the copy targets her");
}
#[test]
fn duplimancy_copies_the_target_of_what_is_cast() {
    let mut t = v(2);
    let i = ivy(&mut t);
    t.put(0, "Vesuvan Duplimancy", 1);
    // on Ivy herself: a second one, not legendary, which hasn't seen this cast
    aim(&mut t, "Pym Particles", i);
    assert_eq!((named(&t, 0, IVY), hand(&t)), (2, 1));
    // now each of the two copies for itself what is aimed at the other
    aim(&mut t, "Pym Particles", i);
    assert_eq!((named(&t, 0, IVY), hand(&t)), (3, 1 + 2));
}
#[test]
fn legolas_and_kamala() {
    let mut t = v(1);
    let l = t.put(0, "Legolas, Master Archer", 1);
    let k = t.put(0, "Ms. Marvel, Kamala Khan", 1);
    t.put(1, ELF, 1);
    aim(&mut t, "Pym Particles", l);
    assert_eq!((t.pt(l), hand(&t), t.pt(k)), ((2, 5), 2, (2, 4)));
    t.0.draw(0, 3);
    t.0.refresh();
    assert_eq!(t.pt(k), (5, 4), "as many as there are at any time");
    // a creature that you don't control: he shoots
    let e = t.0.bf.iter().find(|m| m.ctrl == 1).unwrap().id;
    t.put(0, "Breeding Pool", 1);
    aim(&mut t, "Twisted Image", e);
    assert!(t.0.idx(e).is_none());
    t.0.end_turn();
    assert_eq!(t.pt(k), (1, 4));
    assert_eq!(hand(&t), 5, "nothing left to resolve for Twisted Image");
}
#[test]
fn cheaper_for_the_ouphe_and_on_a_strong_back() {
    let mut t = v(1);
    let o = t.put(0, "Spellwild Ouphe", 1);
    let e = t.put(0, ELF, 1);
    let k = t.0.idx(e).unwrap();
    t.0.bf[k].tapped = true;
    assert!(can(&mut t, "Traveler's Cloak", 0, o) && !can(&mut t, "Traveler's Cloak", 0, e));
    t.0.attach_next(e);
    t.put(0, "Strong Back", 1);
    assert_eq!(t.pt(e), (3, 3), "it counts itself");
    assert!(can(&mut t, "Mantle of the Wolf", 0, e) && can(&mut t, "Traveler's Cloak", 0, e) && !can(&mut t, "Overprotect", 0, e));
    aim(&mut t, "Mantle of the Wolf", e);
    assert_eq!(t.pt(e), (9, 9));
    // the pilot's list has them although they couldn't be paid for on anybody else
    let mut t = v(1);
    let o = t.put(0, "Spellwild Ouphe", 1);
    t.hand(0, "Traveler's Cloak");
    assert!(t.0.actions(0, false).contains(&Action::At(From::Hand(0), 1, o)));
}

// ---- Auras
#[test]
fn masks_guises_and_growths() {
    let mut t = v(0);
    let e = t.put(0, ELF, 1);
    for n in ["Ancestral Mask", "Auramancer's Guise"] { t.0.attach_next(e); t.put(0, n, 1); }
    // Mask: one other enchantment; Guise: two Auras
    assert_eq!(t.pt(e), (1 + 2 + 4, 1 + 2 + 4));
    let mut t = v(3);
    let e = t.put(0, ELF, 1);
    aim(&mut t, "Hydra's Growth", e);
    assert_eq!(t.pt(e), (2, 2));
    t.0.end_turn();
    for _ in 0..3 { t.0.begin_turn(); t.0.end_turn() }
    t.0.begin_turn();
    assert_eq!(t.pt(e), (3, 3));
}
#[test]
fn umbra_armor_and_what_attacking_brings() {
    let mut t = v(3);
    let i = ivy(&mut t);
    for n in ["Bear Umbra", "Eldrazi Conscription", "Octopus Umbra"] { t.0.attach_next(i); t.put(0, n, 1); }
    assert_eq!(t.pt(i), (20, 20));
    t.put(1, ELF, 4);
    for m in t.0.bf.iter_mut().filter(|m| m.types & LAND != 0) { m.tapped = true }
    t.hit(&[(i, 1)]);
    assert_eq!(t.n(1, ELF), 2, "annihilator 2");
    assert_eq!(t.untapped(0) - t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND == 0 && !m.tapped).count(), 3);
    assert!(!t.0.pl[1].alive || t.life(1) <= 24);
    let k = t.0.idx(i).unwrap();
    t.0.dmg_perm(k, 50, &t.0.view(k).clone());
    t.0.settle();
    assert!(t.0.idx(i).is_some() && auras(&t, i).len() == 2);
}
#[test]
fn a_lion_umbra_needs_a_modified_creature() {
    let mut t = v(2);
    let (e, o) = (t.put(0, ELF, 1), t.put(0, TRYGON, 1));
    let k = t.0.idx(o).unwrap();
    t.0.bf[k].counters = 1;
    t.0.refresh();
    assert!(!can(&mut t, "Lion Umbra", 0, e) && can(&mut t, "Lion Umbra", 0, o));
    aim(&mut t, "Lion Umbra", o);
    assert_eq!((t.pt(o), at(&t, o).kw & (REACH | VIGILANCE)), ((6, 7), REACH | VIGILANCE));
}
#[test]
fn conscience_takes_and_gives_back() {
    let mut t = v(5);
    let i = ivy(&mut t);
    let e = t.put(1, TRYGON, 1);
    aim(&mut t, "Corrupted Conscience", e);
    assert_eq!(at(&t, e).ctrl, 0);
    assert!(at(&t, i).kw & at(&t, e).kw & INFECT != 0);
    t.hit(&[(i, 2)]);
    assert_eq!((t.life(2), t.0.pl[2].poison), (40, 2));
    let k = t.0.bf.iter().position(|m| m.attached == e).unwrap();
    t.0.leave(k, How::Destroy);
    t.0.settle();
    assert_eq!((at(&t, e).ctrl, at(&t, i).ctrl), (1, 0));
}
#[test]
fn touch_stops_even_mana() {
    let mut t = v(2);
    let e = t.put(1, ELF, 1);
    let had = t.0.mana_available(1);
    aim(&mut t, "Stupefying Touch", e);
    assert_eq!((t.0.mana_available(1), hand(&t)), (had - 1, 1));
}
#[test]
fn landwalk_of_a_chosen_type() {
    let mut t = v(3);
    let e = t.put(0, ELF, 1);
    for q in 1..4 { t.put(q, "Mountain", 1); }
    let b = t.put(1, ELF, 1);
    aim(&mut t, "Traveler's Cloak", e);
    assert!(at(&t, e).kw & MOUNTAINWALK != 0);
    let (a, b) = (at(&t, e), at(&t, b));
    assert!(!t.0.can_block(b, a.kw));
}
#[test]
fn damage_as_though_it_werent_blocked() {
    let mut t = v(0);
    let e = t.put(0, TRYGON, 1);
    t.0.attach_next(e);
    t.put(0, "Indomitable Might", 1);
    let w = t.put(1, "Beast 3/3", 1);
    t.0.phase = Phase::Combat;
    let k = t.0.idx(e).unwrap();
    (t.0.bf[k].attacking, t.0.bf[k].tapped) = (Some(1), true);
    t.0.pl[1].life = 5;
    t.0.combat_damage(&[(e, 1, vec![w])]);
    assert!(!t.0.pl[1].alive);
}
#[test]
fn cards_for_hitting_and_for_drawing() {
    let mut t = v(6);
    let e = t.put(0, TRYGON, 1);
    for n in ["One with Nature", "Snake Umbra"] { t.0.attach_next(e); t.put(0, n, 1); }
    let lands = t.0.bf.iter().filter(|m| m.types & LAND != 0).count();
    aim(&mut t, "Hunter's Insight", e);
    t.hit(&[(e, 1)]);
    assert_eq!((hand(&t), t.0.bf.iter().filter(|m| m.types & LAND != 0).count()), (1 + 3, lands + 1));
    // each card that is drawn is a counter
    let mut t = v(3);
    let e = t.put(0, ELF, 1);
    let k = t.0.idx(e).unwrap();
    t.0.bf[k].tapped = true;
    aim(&mut t, "Stark's Ingenuity", e);
    t.0.draw(0, 2);
    t.0.settle();
    assert_eq!(t.pt(e), (3, 3));
}
#[test]
fn nerd_rage_with_ten_cards() {
    let mut t = v(3);
    let i = ivy(&mut t);
    t.0.draw(0, 8);
    aim(&mut t, "Nerd Rage", i);
    assert_eq!(hand(&t), 10);
    t.hit(&[(i, 1)]);
    assert_eq!(t.life(1), 28);
    t.0.end_turn();
    assert_eq!(hand(&t), 10);
}

// ---- the rest
#[test]
fn switched_and_switched_back() {
    let mut t = v(2);
    let e = t.put(0, TRYGON, 1);
    aim(&mut t, "Twisted Image", e);
    assert_eq!(t.pt(e), (3, 2));
    // what comes later changes the toughness it had: 3/3 instead of 2/4
    let k = t.0.idx(e).unwrap();
    t.0.bf[k].tp = 1;
    t.0.refresh();
    assert_eq!(t.pt(e), (3, 3));
    aim(&mut t, "Twisted Image", e);
    assert_eq!(t.pt(e), (3, 3));
    t.0.end_turn();
    assert_eq!(t.pt(e), (2, 3));
}
#[test]
fn up_to_one_target() {
    let mut t = v(3);
    t.hand(0, "Scale the Heights");
    let (drops, life) = (t.0.pl[0].land_drops, t.life(0));
    assert!(t.0.actions(0, false).contains(&Action::Cast(From::Hand(0), 1)));
    t.cast(0);
    assert_eq!((t.life(0), hand(&t), t.0.pl[0].land_drops), (life + 2, 1, drops + 1));
}
#[test]
fn eutropia_sees_the_token_aura_as_well() {
    let mut t = v(2);
    let e = { ivy(&mut t); t.put(0, "Eutropia the Twice-Favored", 1) };
    aim(&mut t, "Eel Umbra", e);
    assert_eq!(t.0.bf.iter().map(|m| m.counters).sum::<i32>(), 2);
}
#[test]
fn recruited_again_from_the_graveyard() {
    let mut t = v(7);
    let e = t.put(0, TRYGON, 1);
    let c = t.c("Multiversal Recruitment");
    t.0.pl[0].gy.push(c);
    let a = Action::At(From::Gy(0), 0, e);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!((named(&t, 0, TRYGON), t.0.pl[0].gy.len(), t.0.pl[0].gone.len()), (2, 0, 1));
}
#[test]
fn both_halves_of_repudiate() {
    let mut t = v(3);
    let e = { ivy(&mut t); t.put(0, TRYGON, 1) };
    t.hand(0, "Repudiate");
    let a = Action::At(From::Hand(0), HALF, e);
    assert!(t.0.actions(0, false).contains(&a));
    t.0.act(0, a);
    // (the copy for Ivy: another Ivy, and the legend rule)
    assert_eq!((named(&t, 0, TRYGON), named(&t, 0, IVY), t.0.pl[0].gy.len()), (2, 1, 1));
    // an ability that hurts is countered
    let mut t = v(2);
    t.put(0, TRYGON, 3);
    t.hand(0, "Repudiate");
    t.0.active = 1;
    t.put(1, "Mountain", 6);
    theirs(&mut t, 1, "Inferno Titan");
    assert_eq!((named(&t, 0, TRYGON), t.0.pl[0].gy.len()), (3, 1));
}
#[test]
fn three_modes_of_the_charm() {
    let mut t = v(2);
    let i = ivy(&mut t);
    let e = t.put(0, ELF, 1);
    aim_x(&mut t, "Quandrix Charm", 2, e);
    assert_eq!((t.pt(i), t.pt(e)), ((5, 5), (5, 5)), "the copy has the same mode");
    let mut t = v(2);
    let r = t.put(1, "Propaganda", 1);
    aim_x(&mut t, "Quandrix Charm", 1, r);
    assert!(t.0.idx(r).is_none());
}
#[test]
fn the_hall_is_a_creature_and_legends_may_be_many() {
    let mut t = v(5);
    let i = ivy(&mut t);
    let h = t.put(0, "Hall of Echoes", 1);
    let a = Action::Ability(h, 0, 0);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!(named(&t, 0, IVY), 2);
    assert!(at(&t, h).types & LAND == 0 && !t.0.is_commander(at(&t, h)) && t.0.is_commander(at(&t, i)));
    t.0.copy_token(i, 0, 3, false, None, None);
    t.0.settle();
    assert_eq!(named(&t, 0, IVY), 5);
    t.0.end_turn();
    assert_eq!((named(&t, 0, IVY), named(&t, 0, "Hall of Echoes")), (1, 1));
}
#[test]
fn trygon_and_snatcher() {
    let mut t = v(0);
    let e = t.put(0, TRYGON, 1);
    t.put(1, "Sol Ring", 1);
    let s = t.put(2, "Sol Ring", 1);
    t.hit(&[(e, 1)]);
    assert_eq!((t.n(1, "Sol Ring"), t.n(2, "Sol Ring")), (0, 1));
    merge(&mut t, e, "Souvenir Snatcher", true);
    assert_eq!(at(&t, s).ctrl, 0);
}
#[test]
fn pia_finds_an_enchantment() {
    let mut t = v(9);
    let c = t.c("Eldrazi Conscription");
    t.0.pl[0].library[10] = c;
    t.hand(0, "Pia, Aether Ascetic");
    t.hand(0, "Forest");
    t.cast(0);
    assert_eq!((t.0.pl[0].hand.clone(), t.0.pl[0].gy.len()), (vec![c], 1));
}

// ---- the pilot
#[test]
fn the_pilot_aims_at_somebody_else() {
    let mut t = v(4);
    let i = ivy(&mut t);
    let e = t.put(0, TRYGON, 1);
    t.hand(0, "Mantle of the Wolf");
    t.0.main_phase();
    assert_eq!((auras(&t, i).len(), auras(&t, e).len()), (1, 1));
}
#[test]
fn ivy_and_a_body_come_before_the_spell() {
    // six mana: Ivy first, then the Umbra for the Elf and her
    let mut t = v(6);
    t.0.pl[0].land_drops = 0;
    let e = t.put(0, "Tanglespan Lookout", 1);
    t.hand(0, "Mantle of the Wolf");
    t.0.main_phase();
    assert_eq!((named(&t, 0, IVY), auras(&t, e).len(), t.0.bf.iter().filter(|m| m.attached != 0).count()), (1, 1, 2));
    // and somebody to aim at before what would only go to her
    let mut t = v(6);
    t.0.pl[0].land_drops = 0;
    let i = ivy(&mut t);
    t.hand(0, "Mantle of the Wolf");
    t.hand(0, "Spellwild Ouphe");
    t.0.main_phase();
    assert_eq!((auras(&t, i).len(), t.0.bf.iter().filter(|m| m.attached != 0).count()), (1, 2));
}
#[test]
fn the_smaller_one_goes_under() {
    let mut t = v(3);
    let i = ivy(&mut t);
    merge(&mut t, i, "Sawtusk Demolisher", true);
    aim_x(&mut t, "Gemrazer", MUTATE, i);
    assert_eq!((t.pt(i), t.0.parts(at(&t, i).card).len(), t.0.def(at(&t, i).card).legendary), ((6, 6), 3, false));
}
#[test]
fn a_shield_for_two() {
    let mut t = v(2);
    let i = ivy(&mut t);
    let k = t.put(0, "Eldrazi Conscription", 0);
    let _ = k;
    t.0.attach_next(i);
    t.put(0, "Eldrazi Conscription", 1);
    let e = t.put(0, TRYGON, 1);
    t.hand(0, "Overprotect");
    t.0.active = 1;
    let k = t.0.idx(i).unwrap();
    t.0.doomed_by(Some(How::Exile), 0);
    assert!(t.0.aimed_at(k, 1).is_none(), "hexproof in answer");
    assert!(at(&t, i).kw & at(&t, e).kw & HEXPROOF != 0);
}
#[test]
fn a_person_is_asked_about_the_copy_and_where_it_mutates() {
    let mut t = v(3);
    let i = ivy(&mut t);
    let e = t.put(0, TRYGON, 1);
    t.hand(0, "Sea-Dasher Octopus");
    let acts = t.0.actions_of(0, false, true);
    assert!(acts.contains(&Action::At(From::Hand(0), MUTATE, i)) && acts.contains(&Action::At(From::Hand(0), MUTATE, e)));
    let mut h = Human::new(0, vec![Move::Pick(vec![0]), Move::Pick(vec![1]), Move::Pick(vec![0])]);
    h.next = 0;
    t.0.human = Some(Box::new(h));
    t.0.act(0, Action::At(From::Hand(0), MUTATE, e));
    assert!(!t.0.halted());
    assert_eq!((t.0.def(at(&t, i).card).name.as_str(), t.0.def(at(&t, e).card).name.as_str()), (IVY, "Sea-Dasher Octopus"));
    let s = t.0.snap();
    let n = t.0.db.cards.len();
    assert!(s.bf.iter().all(|m| (m.1 as usize) < n), "the page knows only cards");
}

// ---- whole games
#[test]
fn ivy_pods_are_sound() {
    conserved(["ivy", "lightpaws", "sai", "ghalta"], 0..8);
    conserved(["brago", "ivy", "vren", "xyris"], 20..26);
    conserved(["ivy", "ivy", "loki", "irenicus"], 40..44);
}
#[test]
fn land_auras_are_cast_as_ever() {
    let mut t = v(0);
    t.put(0, "Forest", 1);
    ivy(&mut t);
    t.hand(0, "Utopia Sprawl");
    t.0.main_phase();
    assert_eq!(t.n(0, "Utopia Sprawl"), 1);
}
/// More of them: `DECK=ivy COUNT=40 cargo test --profile quick many_seats -- --ignored --nocapture`.
#[test]
fn a_person_plays_ivy() {
    for seed in 0..6u64 {
        let auto = if seed % 2 == 0 { Auto::Hints } else { Auto::Random(Rng(seed)) };
        let mut pod = [["ivy", "sai", "giada", "gisa"], ["ivy", "lightpaws", "ghalta", "lathliss"], ["ivy", "vren", "gornog", "zaffai"]][seed as usize / 2];
        let seat = (seed % 4) as u8;
        pod.swap(0, seat as usize);
        super::seat::plays_in(pod, seat, seed, auto, 4);
    }
}

// ---- what two critics found
#[test]
fn the_charm_changes_the_creature_it_was_cast_for() {
    let mut t = v(2);
    let (e, g) = (t.put(0, ELF, 1), t.put(0, TRYGON, 1));
    aim_x(&mut t, "Quandrix Charm", 2, g);
    assert_eq!((t.pt(e), t.pt(g)), ((1, 1), (5, 5)));
    // an opponent's as well, and Ivy gets a copy of her own
    let mut t = v(2);
    let (i, e, d) = (ivy(&mut t), t.put(0, ELF, 1), t.put(1, "Sawtusk Demolisher", 1));
    aim_x(&mut t, "Quandrix Charm", 2, d);
    assert_eq!((t.pt(i), t.pt(e), t.pt(d)), ((5, 5), (1, 1), (5, 5)));
    t.0.end_turn();
    assert_eq!((t.pt(i), t.pt(d)), ((2, 1), (6, 6)));
}
#[test]
fn a_person_isnt_asked_twice_whom_the_charm_changes() {
    let mut t = v(2);
    let (e, g) = (t.put(0, ELF, 1), t.put(0, TRYGON, 1));
    t.hand(0, "Quandrix Charm");
    t.0.human = Some(Box::new(Human::new(0, vec![])));
    t.0.act(0, Action::At(From::Hand(0), 2, g));
    let ask = t.0.human.as_ref().unwrap().ask.clone();
    assert!(!matches!(&ask, Some(Ask::Pick { title, .. }) if title.contains("5/5")), "{ask:?}");
    t.0.human = None;
    t.0.over = false;
    assert_eq!(t.pt(e), (1, 1));
}
#[test]
fn of_charm_and_umbra_the_later_one_counts() {
    let mut t = v(9);
    let g = t.put(0, TRYGON, 1);
    aim(&mut t, "Octopus Umbra", g);
    aim_x(&mut t, "Quandrix Charm", 2, g);
    assert_eq!(t.pt(g), (5, 5));
    t.0.end_turn();
    assert_eq!(t.pt(g), (8, 8));
    let mut t = v(9);
    let g = t.put(0, TRYGON, 1);
    aim_x(&mut t, "Quandrix Charm", 2, g);
    aim(&mut t, "Octopus Umbra", g);
    assert_eq!(t.pt(g), (8, 8));
    // without the Umbra the Charm is still there
    let u = t.0.bf.iter().position(|m| m.attached == g).unwrap();
    t.0.leave(u, How::Exile);
    t.0.settle();
    assert_eq!(t.pt(g), (5, 5));
}
#[test]
fn ivy_copies_what_an_opponent_casts_in_answer() {
    let table = || {
        let mut t = v(0);
        let i = ivy(&mut t);
        t.put(1, "Forest", 2);
        let g = t.put(1, TRYGON, 1);
        let k = t.0.idx(g).unwrap();
        t.0.bf[k].counters = 12;
        t.put(2, "Swamp", 2);
        t.hand(1, "Snakeskin Veil");
        (t, i, g)
    };
    let (mut t, i, g) = table();
    theirs(&mut t, 2, "Go for the Throat");
    assert_eq!((at(&t, g).counters, at(&t, i).counters), (13, 1), "both");
    // countered: her copy resolves all the same
    let (mut t, i, g) = table();
    let c = t.0.pl[1].hand.pop().unwrap();
    assert!(t.0.protect_both(1, c, g, false));
    assert_eq!((at(&t, g).counters, at(&t, i).counters), (12, 1));
}
#[test]
fn errant_waits_for_a_copy() {
    let mut t = v(4);
    ivy(&mut t);
    let r = t.put(0, "Errant, Street Artist", 1);
    assert!(t.0.actions(0, false).iter().chain(&t.0.actions(0, true)).all(|a| !matches!(a, Action::Ability(id, ..) if *id == r)));
}
#[test]
fn an_indestructible_target_still_brings_its_beast() {
    let mut t = v(4);
    for q in 1..4 { t.0.pl[q].library.truncate(30) }
    let g = t.put(0, TRYGON, 1);
    let c = t.put(1, "Darksteel Citadel", 1);
    merge(&mut t, g, "Sawtusk Demolisher", true);
    assert!(t.0.idx(c).is_some());
    assert_eq!(t.n(1, "Beast 3/3"), 1);
}
#[test]
fn bridgeworks_battle_without_anybody_to_fight() {
    let mut t = v(3);
    let g = t.put(0, TRYGON, 1);
    t.hand(0, "Bridgeworks Battle");
    t.cast(0);
    assert_eq!(t.pt(g), (4, 5));
}
#[test]
fn scale_the_heights_without_a_target() {
    let mut t = v(3);
    let g = t.put(0, TRYGON, 1);
    t.hand(0, "Scale the Heights");
    t.0.human = Some(Box::new(Human::new(0, vec![])));
    let a = Action::Cast(From::Hand(0), 0);
    let all = t.0.actions_of(0, false, true);
    assert!(all.iter().any(|&x| matches!(x, Action::Cast(From::Hand(0), _))) && all.iter().any(|&x| matches!(x, Action::At(From::Hand(0), _, id) if id == g)), "{all:?}");
    let life = t.life(0);
    t.0.act(0, *all.iter().find(|x| matches!(x, Action::Cast(From::Hand(0), _))).unwrap_or(&a));
    assert!(t.0.human.as_ref().unwrap().ask.is_none());
    assert_eq!((t.pt(g), t.life(0), hand(&t)), ((2, 3), life + 2, 1));
}
#[test]
fn ivy_is_set_free_first() {
    let mut t = v(6);
    let i = ivy(&mut t);
    let e = t.put(0, TRYGON, 1);
    t.put(1, "Sol Ring", 1);
    // (an opponent's Aura on her)
    let m = t.put(1, "Darksteel Mutation", 1);
    let k = t.0.idx(m).unwrap();
    t.0.bf[k].attached = i;
    t.0.refresh();
    assert_eq!((t.pt(i), at(&t, i).blank), ((0, 1), true));
    t.0.turn = 30;
    for n in ["Origin of Metalbending", "Auramancer's Guise"] { t.hand(0, n) }
    t.0.main_phase();
    assert!(t.0.idx(m).is_none() && !at(&t, i).blank);
    assert_eq!((auras(&t, i).len(), auras(&t, e).len()), (1, 1), "and then she gets a copy");
}
#[test]
fn the_mana_for_the_last_points_is_kept() {
    let mut t = v(4);
    let g = t.put(0, TRYGON, 1);
    t.0.pl[1].life = 5;
    t.put(1, "Goblin Anarchomancer", 5);
    t.0.turn = 30;
    for n in ["Overprotect", TRITON, "Trygon Predator"] { t.hand(0, n) }
    t.0.pl[0].cmd_zone = false;
    t.0.main_phase();
    assert!(t.0.can_pay(0, &Cost { g: 2, ..Cost::default() }, None, 0), "nothing cast yet");
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert!(!t.0.pl[1].alive && t.0.idx(g).is_some());
}
#[test]
fn the_hall_as_one_more_attacker() {
    // five mana with nothing else to pay for, and a creature as large as that
    let mut t = v(5);
    let g = t.put(0, "Sawtusk Demolisher", 1);
    let h = t.put(0, "Hall of Echoes", 1);
    t.0.pl[0].cmd_zone = false;
    t.0.turn = 30;
    let a = t.0.actions(0, false);
    let r = t.0.ranked(0, a);
    assert!(r.iter().any(|x| x.1 == Action::Ability(h, 0, 0) && x.0 > 0.05), "{r:?}");
    t.0.main_phase();
    assert_eq!(t.pt(h), t.pt(g));
}
#[test]
fn the_duplimancy_comes_before_what_it_copies() {
    // nine mana: the enchantment first, then the Aura on the Trygon, whose copy stays without being legendary
    let mut t = v(9);
    ivy(&mut t);
    let g = t.put(0, TRYGON, 1);
    t.0.turn = 30;
    for n in ["Mantle of the Wolf", "Vesuvan Duplimancy"] { t.hand(0, n) }
    t.0.main_phase();
    assert_eq!((named(&t, 0, TRYGON), auras(&t, g).len()), (2, 1));
}
