use super::*;

#[test]
fn lathliss_makes_a_token_for_nontoken_dragons_only() {
    let mut t = T::new();
    t.put(0, "Lathliss, Dragon Queen", 1);
    t.put(0, "Mountain", 5);
    t.hand(0, "Rapacious Dragon");
    t.cast(0);
    assert_eq!(t.n(0, "Dragon 5/5"), 1);
    assert_eq!(t.n(0, "Treasure"), 2);
}
#[test]
fn colourless_mana_pays_generic_only() {
    let mut t = T::new();
    t.put(0, "Sol Ring", 1);
    t.put(0, "Mountain", 1);
    t.hand(0, "Leyline Tyrant"); // 2RR
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.put(0, "Mountain", 1);
    t.cast(0);
    assert_eq!(t.n(0, "Leyline Tyrant"), 1);
    assert_eq!(t.untapped(0), 1);
}
#[test]
fn treasure_is_used_last_and_goes_away() {
    let mut t = T::new();
    t.put(0, "Mountain", 1);
    t.put(0, "Treasure", 2);
    t.hand(0, "Dragonlord's Servant");
    t.cast(0);
    assert_eq!(t.n(0, "Treasure"), 1);
}
#[test]
fn cost_reductions_stack_but_not_below_the_coloured_part() {
    let mut t = T::new();
    t.put(0, "Dragonspeaker Shaman", 1);
    t.put(0, "Dragonlord's Servant", 1);
    let (c, f) = (t.c("Thunderbreak Regent"), From::Hand(0));
    assert_eq!(t.0.spell_cost(0, c, f, 0).mv(), 2);
    assert_eq!(t.0.spell_cost(0, t.c("Anger"), f, 0).mv(), 4);
    assert_eq!(t.0.spell_cost(1, c, f, 0).mv(), 4);
}
#[test]
fn restricted_mana() {
    let mut t = T::new();
    t.put(0, "Haven of the Spirit Dragon", 1);
    t.hand(0, "Lightning Bolt");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.0.pl[0].hand.clear();
    t.put(0, "Mountain", 1);
    t.hand(0, "Shivan Devastator");
    t.cast(1);
    assert_eq!(t.0.bf.last().map(|m| (m.p, m.t)), Some((1, 1)));
}
#[test]
fn commander_tax_and_return_to_the_command_zone() {
    let mut t = T::new();
    t.put(0, "Mountain", 8);
    let a = Action::Cast(From::Cmd, 0);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert!(!t.0.pl[0].cmd_zone);
    t.hand(0, "Lightning Bolt");
    let i = t.0.bf.iter().position(|m| m.card == t.c("Lathliss, Dragon Queen")).unwrap();
    t.0.bf[i].dmg = 6;
    t.0.settle();
    assert!(t.0.pl[0].cmd_zone && t.0.pl[0].gy.is_empty());
    assert_eq!(t.0.spell_cost(0, t.c("Lathliss, Dragon Queen"), From::Cmd, 0).mv(), 8);
}
#[test]
fn twenty_one_commander_damage_kills() {
    let mut t = T::new();
    let l = t.put(0, "Lathliss, Dragon Queen", 1);
    t.0.pl[1].cmd_dmg[0] = 15;
    t.hit(&[(l, 1)]);
    assert_eq!(t.life(1), 34);
    assert!(!t.0.pl[1].alive);
}
#[test]
fn anthem_and_blasphemous_act() {
    let mut t = T::new();
    t.put(0, "Crucible of Fire", 1);
    let d = t.put(0, "Thunderbreak Regent", 1);
    let o = t.put(1, "Thunderbreak Regent", 1);
    assert_eq!((t.pt(d), t.pt(o)), ((7, 7), (4, 4)));
    assert_eq!(t.0.spell_cost(0, t.c("Blasphemous Act"), From::Hand(0), 0).mv(), 7);
    t.put(0, "Mountain", 7);
    t.hand(0, "Blasphemous Act");
    t.cast(0);
    assert_eq!(t.n(0, "Thunderbreak Regent") + t.n(1, "Thunderbreak Regent"), 0);
}
#[test]
fn magmaquake_spares_flyers() {
    let mut t = T::new();
    t.put(1, "Nogi, Draco-Zealot", 1);
    t.put(1, "Leyline Tyrant", 1);
    t.put(0, "Mountain", 6);
    t.hand(0, "Magmaquake");
    t.cast(4);
    assert_eq!((t.n(1, "Nogi, Draco-Zealot"), t.n(1, "Leyline Tyrant")), (0, 1));
}
#[test]
fn anger_in_the_graveyard_gives_haste_with_a_mountain() {
    let mut t = T::new();
    let c = t.c("Anger");
    t.0.pl[0].gy.push(c);
    let d = t.put(0, "Thunderbreak Regent", 1);
    assert_eq!(t.0.bf[t.0.idx(d).unwrap()].kw & HASTE, 0);
    t.put(0, "Mountain", 1);
    assert_ne!(t.0.bf[t.0.idx(d).unwrap()].kw & HASTE, 0);
}
#[test]
fn flying_and_double_strike() {
    let mut t = T::new();
    let v = t.put(0, "Terror of Mount Velus", 1);
    t.put(1, "Nogi, Draco-Zealot", 1);
    t.hit(&[(v, 1)]);
    assert_eq!(t.life(1), 30);
}
#[test]
fn trample_deathtouch_lifelink() {
    let mut t = T::new();
    let a = t.put(0, "Atsushi, the Blazing Sky", 1); // 4/4 flying, trample
    let e = t.put(0, "Basilisk Collar", 1);
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].attached = a;
    t.0.refresh();
    let b = t.put(1, "Dragon 6/6", 1);
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].attacking = Some(1);
    t.0.combat_damage(&[(a, 1, vec![b])]);
    assert_eq!(t.life(1), 37); // 1 deathtouch damage is lethal, 3 tramples over
    assert_eq!(t.life(0), 44);
    assert_eq!(t.n(1, "Dragon 6/6"), 0);
}
#[test]
fn atsushi_dies() {
    let mut t = T::new();
    let a = t.put(0, "Atsushi, the Blazing Sky", 1);
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].dmg = 4;
    t.0.settle();
    assert!(t.n(0, "Treasure") == 3 || t.0.pl[0].exile.len() == 2);
}
#[test]
fn scourge_of_the_throne_attacks_twice_once() {
    let mut t = T::new();
    let s = t.put(0, "Scourge of the Throne", 1);
    t.hit(&[(s, 1)]);
    // 6 (dethrone counter), then a second combat; whoever has the most life then gives a second counter
    let dealt: i32 = (1..4).map(|p| 40 - t.life(p)).sum();
    assert!(dealt == 12 || dealt == 13, "{dealt}");
}
#[test]
fn scourge_needs_the_most_life() {
    let mut t = T::new();
    let s = t.put(0, "Scourge of the Throne", 1);
    t.0.pl[1].life = 39;
    t.hit(&[(s, 1)]);
    assert_eq!(t.life(1), 34);
}
#[test]
fn myriad_hits_everyone_and_leaves() {
    let mut t = T::new();
    t.put(0, "Lathliss, Dragon Queen", 1); // the copies are tokens: no Dragons from her
    let g = t.put(0, "Goldlust Triad", 1);
    t.hit(&[(g, 2)]);
    assert_eq!((t.life(1), t.life(2), t.life(3)), (36, 36, 36));
    assert_eq!((t.n(0, "Goldlust Triad"), t.n(0, "Treasure"), t.n(0, "Dragon 5/5")), (1, 3, 0));
}
#[test]
fn utvara_makes_a_token_per_dragon() {
    let mut t = T::new();
    let u = t.put(0, "Utvara Hellkite", 1);
    let d = t.put(0, "Leyline Tyrant", 1);
    t.hit(&[(u, 1), (d, 1)]);
    assert_eq!(t.n(0, "Dragon 6/6"), 2);
    assert_eq!(t.life(1), 30);
}
#[test]
fn scourge_of_valkas_counts_itself() {
    let mut t = T::new();
    t.put(0, "Leyline Tyrant", 1);
    t.put(0, "Mountain", 5);
    t.hand(0, "Scourge of Valkas");
    t.cast(0);
    assert_eq!((1..4).map(|p| 40 - t.life(p)).sum::<i32>(), 2);
}
#[test]
fn celebration() {
    let mut t = T::new();
    let g = t.put(0, "Goddric, Cloaked Reveler", 1);
    t.0.pl[0].entered = 0;
    t.0.refresh();
    assert_eq!(t.pt(g), (3, 3));
    t.0.pl[0].entered = 2;
    t.0.refresh();
    let m = &t.0.bf[t.0.idx(g).unwrap()];
    assert_eq!((m.p, m.kw & FLYING, m.subs & db().sub_bit("Dragon") != 0), (4, FLYING, true));
}
#[test]
fn cursed_mirror_copies_for_a_turn() {
    let mut t = T::new();
    t.put(1, "Rapacious Dragon", 1);
    t.put(0, "Mountain", 3);
    t.hand(0, "Cursed Mirror");
    t.cast(0);
    assert_eq!((t.n(0, "Rapacious Dragon"), t.n(0, "Treasure")), (1, 2));
    assert_ne!(t.0.bf.iter().find(|m| m.ctrl == 0 && m.orig.is_some()).unwrap().kw & HASTE, 0);
    t.0.end_turn();
    assert_eq!((t.n(0, "Rapacious Dragon"), t.n(0, "Cursed Mirror")), (0, 1));
}
#[test]
fn spit_flame_comes_back() {
    let mut t = T::new();
    let c = t.c("Spit Flame");
    t.0.pl[0].gy.push(c);
    t.put(0, "Mountain", 5);
    t.hand(0, "Thunderbreak Regent");
    t.cast(0);
    assert_eq!(t.0.pl[0].hand, vec![c]);
    assert_eq!(t.untapped(0), 1); // the Regent
}
#[test]
fn leyline_tyrant_keeps_red_mana() {
    let mut t = T::new();
    t.put(0, "Leyline Tyrant", 1);
    t.put(0, "Mountain", 3);
    t.0.end_turn();
    assert_eq!(t.0.pl[0].pool[3], 3);
    t.0.active = 0;
    t.0.begin_turn();
    assert_eq!(t.0.mana_available(0), 6);
}
#[test]
fn mana_geyser_counts_opponents_tapped_lands() {
    let mut t = T::new();
    for p in 0..3 { t.put(p, "Mountain", 5); }
    for m in &mut t.0.bf { if m.ctrl == 1 { m.tapped = true } }
    t.hand(0, "Mana Geyser");
    t.cast(0);
    assert_eq!(t.0.pl[0].pool[3], 5);
}
#[test]
fn thunderbreak_regent_punishes_targeting() {
    let mut t = T::new();
    t.put(1, "Thunderbreak Regent", 1);
    t.put(0, "Mountain", 3);
    t.hand(0, "Spit Flame");
    t.cast(0);
    assert_eq!((t.life(0), t.n(1, "Thunderbreak Regent")), (37, 0));
}
#[test]
fn breaching_dragonstorm_returns() {
    let mut t = T::new();
    t.put(0, "Breaching Dragonstorm", 1);
    t.put(0, "Mountain", 4);
    t.hand(0, "Thunderbreak Regent");
    t.cast(0);
    assert_eq!(t.0.pl[0].hand, vec![t.c("Breaching Dragonstorm")]);
}
#[test]
fn legend_rule() {
    let mut t = T::new();
    t.put(0, "Nogi, Draco-Zealot", 2);
    t.0.settle();
    assert_eq!((t.n(0, "Nogi, Draco-Zealot"), t.0.pl[0].gy.len()), (1, 1));
}
#[test]
fn temple_needs_five_lands() {
    let mut t = T::new();
    t.put(0, "Temple of the False God", 1);
    t.put(0, "Mountain", 3);
    assert_eq!(t.0.mana_available(0), 3);
    t.put(0, "Mountain", 1);
    assert_eq!(t.0.mana_available(0), 6);
}
#[test]
fn monarch_draws_and_changes_hands() {
    let mut t = T::new();
    t.0.monarch = Some(1);
    let d = t.put(0, "Leyline Tyrant", 1);
    t.hit(&[(d, 1)]);
    assert_eq!(t.0.monarch, Some(0));
    t.0.end_turn();
    assert_eq!(t.0.pl[0].hand.len(), 1);
}

// ---- interactions that shortcuts used to break
fn kw(t: &T, id: u32) -> u64 {
    t.0.bf[t.0.idx(id).unwrap()].kw
}
fn find(t: &T, name: &str) -> u32 {
    t.0.bf.iter().rev().find(|m| m.card == t.c(name)).unwrap().id
}
#[test]
fn orb_of_dragonkind_filters_colourless_and_pays_for_dragon_abilities() {
    let mut t = T::new();
    t.put(0, "Orb of Dragonkind", 1);
    t.put(0, "Sol Ring", 1);
    t.hand(0, "Nogi, Draco-Zealot"); // 1RR, not a Dragon
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.0.pl[0].hand.clear();
    t.put(0, "Dragonlord's Servant", 1);
    t.hand(0, "Leyline Tyrant"); // 1RR: {1} for the Orb's RR, 1 from the Ring
    t.cast(0);
    assert_eq!(t.untapped(0), 2); // the Servant and the Tyrant
}
#[test]
fn orb_alone_makes_nothing_and_pumps_dragons() {
    let mut t = T::new();
    let l = t.put(0, "Lathliss, Dragon Queen", 1);
    t.put(0, "Orb of Dragonkind", 1);
    let a = Action::Ability(l, 0, 0);
    assert!(!t.0.legal(0, a));
    t.put(0, "Mountain", 1);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!(t.pt(l), (7, 6));
    // not for other abilities
    let mut t = T::new();
    let r = t.put(0, "Bonders' Enclave", 1);
    t.put(0, "Lathliss, Dragon Queen", 1);
    t.put(0, "Orb of Dragonkind", 1);
    t.put(0, "Mountain", 2);
    assert!(!t.0.legal(0, Action::Ability(r, 0, 0)));
}
#[test]
fn carnelian_orb_gives_the_commander_haste_and_is_saved_for_dragons() {
    let mut t = T::new();
    let o = t.put(0, "Carnelian Orb of Dragonkind", 1);
    t.put(0, "Mountain", 5);
    t.0.act(0, Action::Cast(From::Cmd, 0));
    assert_ne!(kw(&t, find(&t, "Lathliss, Dragon Queen")) & HASTE, 0);
    let mut t = T::new();
    let o2 = t.put(0, "Carnelian Orb of Dragonkind", 1);
    t.put(0, "Mountain", 1);
    t.hand(0, "Lightning Bolt");
    t.cast(0);
    assert!(!t.0.bf[t.0.idx(o2).unwrap()].tapped);
    let _ = o;
}
#[test]
fn siege_on_dragons_pings_for_leaving_tokens() {
    let mut t = T::new();
    let s = t.put(0, "Outpost Siege", 1);
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].x = 2;
    let g = t.put(0, "Goldlust Triad", 1);
    t.hit(&[(g, 1)]);
    let lost: i32 = (1..4).map(|p| 40 - t.life(p)).sum();
    assert_eq!(lost, 12 + 2); // two myriad copies exiled
    t.0.active = 0;
    t.0.begin_turn();
    assert!(t.0.pl[0].exile.is_empty());
}
#[test]
fn thrasher_modes_once_each_and_other_opponents_only() {
    let mut t = T::new();
    let d = t.put(0, "Parapet Thrasher", 1);
    let u = t.put(0, "Leyline Tyrant", 1);
    let v = t.put(0, "Skyline Despot", 1);
    t.hit(&[(d, 1), (u, 2), (v, 3)]);
    // no artifacts around: impulse once, 4 to the two others once; the third hit takes the artifact mode, for nothing
    assert_eq!(t.0.pl[0].exile.len(), 1);
    assert_eq!((1..4).map(|p| 40 - t.life(p)).sum::<i32>(), 4 + 4 + 5 + 8);
}
#[test]
fn thrasher_destroys_the_damaged_players_artifact() {
    let mut t = T::new();
    let d = t.put(0, "Parapet Thrasher", 1);
    t.put(1, "Fire Diamond", 1);
    t.put(2, "Sol Ring", 1);
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].used = 0b11 << 16;
    t.hit(&[(d, 1)]);
    assert_eq!((t.n(1, "Fire Diamond"), t.n(2, "Sol Ring")), (0, 1));
}
#[test]
fn horn_leaves_other_cards_on_top() {
    let mut t = T::new();
    t.put(0, "Herald's Horn", 1);
    let (m, r) = (t.c("Mountain"), t.c("Taurean Mauler"));
    t.0.pl[0].library.push(m);
    t.0.begin_turn();
    assert_eq!(t.0.pl[0].hand, vec![m]);
    t.0.pl[0].library.push(m);
    t.0.pl[0].library.push(r); // every creature type
    t.0.begin_turn();
    assert_eq!(t.0.pl[0].hand, vec![m, r, m]);
}
#[test]
fn copies_draw_a_known_top_card_but_not_the_next() {
    let mut t = T::new();
    let m = t.c("Anger");
    t.0.pl[0].library.push(m);
    t.0.pl[0].known_top = true;
    let mut g = t.0.probe();
    g.draw(0, 1);
    assert_eq!(g.pl[0].hand, vec![m]);
    assert!(!g.pl[0].known_top);
}
#[test]
fn mirror_as_a_dragon_triggers_everything() {
    let mut t = T::new();
    t.put(0, "Lathliss, Dragon Queen", 1);
    t.put(0, "Dragon Tempest", 1);
    let k = t.c("Cursed Mirror");
    // a copy of a token Dragon is not a token
    let c = t.c("Dragon 6/6");
    t.0.enter_copy(k, c, 0);
    t.0.settle();
    assert_eq!(t.n(0, "Dragon 5/5"), 1);
    assert_eq!((1..4).map(|p| 40 - t.life(p)).sum::<i32>(), 3 + 3); // two enter, three Dragons by then
}
#[test]
fn mirror_may_copy_an_opposing_legend_but_not_our_own() {
    let mut t = T::new();
    t.put(1, "Lathliss, Dragon Queen", 1);
    t.put(0, "Mountain", 3);
    t.hand(0, "Cursed Mirror");
    t.cast(0);
    assert_eq!(t.n(0, "Lathliss, Dragon Queen"), 1);
    let mut t = T::new();
    t.put(0, "Lathliss, Dragon Queen", 1);
    t.put(0, "Mountain", 3);
    t.hand(0, "Cursed Mirror");
    t.cast(0);
    assert_eq!((t.n(0, "Lathliss, Dragon Queen"), t.n(0, "Cursed Mirror")), (1, 1));
}
#[test]
fn mirror_does_not_die_as_a_zero_zero() {
    let mut t = T::new();
    let d = t.put(1, "Shivan Devastator", 1);
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].counters = 9;
    t.0.refresh();
    t.put(0, "Mountain", 3);
    t.hand(0, "Cursed Mirror");
    t.cast(0);
    assert_eq!(t.n(0, "Cursed Mirror"), 1);
}
#[test]
fn dragonhawk_on_an_opponents_turn_waits_for_our_end_step() {
    let mut t = T::new();
    t.0.active = 2;
    let c = t.c("Dragonhawk, Fate's Tempest");
    t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.settle();
    assert_eq!(t.0.pl[0].exile.len(), 1);
    t.0.end_turn(); // 2
    t.0.begin_turn();
    t.0.end_turn(); // 3
    assert_eq!((t.life(1), t.0.pl[0].exile.len()), (40, 1));
    t.0.begin_turn(); // ours
    t.0.pl[0].hand.clear();
    t.0.end_turn();
    assert_eq!((t.life(1), t.life(2), t.life(3), t.0.pl[0].exile.len()), (38, 38, 38, 0));
}
#[test]
fn mauler_is_a_dragon_everywhere() {
    let mut t = T::new();
    t.put(0, "Lathliss, Dragon Queen", 1);
    t.put(0, "Crucible of Fire", 1);
    t.put(0, "Dragonlord's Servant", 1);
    t.put(0, "Mountain", 2);
    t.hand(0, "Taurean Mauler");
    t.cast(0);
    assert_eq!(t.n(0, "Dragon 5/5"), 1);
    assert_eq!(t.pt(find(&t, "Taurean Mauler")), (5, 5));
}
#[test]
fn sarkhan_counts_as_a_dragon_after_his_trigger() {
    let mut t = T::new();
    let s = t.put(0, "Sarkhan, Dragon Ascendant", 1);
    t.put(0, "Crucible of Fire", 1);
    t.put(0, "Mountain", 4);
    t.hand(0, "Thunderbreak Regent");
    t.cast(0);
    assert_eq!(t.pt(s), (6, 6));
    assert_ne!(kw(&t, s) & FLYING, 0);
    t.0.end_turn();
    assert_eq!(t.pt(s), (3, 3));
}
#[test]
fn goddric_entering_second_is_a_dragon_for_lathliss() {
    let mut t = T::new();
    t.put(0, "Lathliss, Dragon Queen", 1);
    t.0.pl[0].entered = 1;
    t.put(0, "Mountain", 3);
    t.hand(0, "Goddric, Cloaked Reveler");
    t.cast(0);
    assert_eq!(t.n(0, "Dragon 5/5"), 1);
}
#[test]
fn drakuseth_needs_different_targets() {
    let mut t = T::new();
    let d = t.put(0, "Drakuseth, Maw of Flames", 1);
    t.hit(&[(d, 1)]);
    let mut lost: Vec<i32> = (1..4).map(|p| 40 - t.life(p)).collect();
    lost[0] -= 7;
    lost.sort();
    assert_eq!(lost, vec![3, 3, 4]);
}
#[test]
fn minion_brings_a_dragon_and_attacks_with_the_team() {
    let mut t = T::new();
    let m = t.put(0, "Minion of the Mighty", 1);
    let l = t.put(0, "Lathliss, Dragon Queen", 1);
    t.hand(0, "Shivan Devastator");
    t.hand(0, "Utvara Hellkite");
    t.hit(&[(m, 1), (l, 1)]);
    assert_eq!((t.n(0, "Utvara Hellkite"), t.n(0, "Dragon 5/5"), t.n(0, "Dragon 6/6")), (1, 1, 0));
    assert_eq!(t.life(1), 40 - 12);
}
#[test]
fn charger_keeps_the_mana_for_a_second_combat() {
    let mut t = T::new();
    t.put(0, "Hellkite Charger", 1);
    t.put(0, "Leyline Tyrant", 2);
    t.put(0, "Mountain", 7);
    t.hand(0, "Dragonspeaker Shaman");
    t.0.pl[0].cmd_zone = false;
    for p in 1..4 { t.0.pl[p].life = 24 } // two combats kill, one doesn't
    t.0.finish_turn();
    assert_eq!((1..4).filter(|&p| !t.0.pl[p].alive).count(), 1);
}
#[test]
fn mana_does_not_last_through_phases_without_the_tyrant() {
    for (tyrant, left) in [(0, 0), (1, 3)] {
        let mut t = T::new();
        t.put(0, "Leyline Tyrant", tyrant);
        t.0.pl[0].pool = [0, 0, 0, 3, 0, 2];
        t.hit(&[]);
        assert_eq!((t.0.pl[0].pool[3], t.0.pl[0].pool[5]), (left, 0));
    }
}
#[test]
fn hidden_lands_take_the_land_drop() {
    let mut t = T::new();
    let k = t.put(0, "Spinerock Knoll", 1);
    t.put(0, "Mountain", 1);
    let i = t.0.idx(k).unwrap();
    t.0.bf[i].hidden = Some(t.c("Mountain"));
    t.0.pl[2].dmg_turn = 7;
    t.0.pl[0].land_drops = 0;
    t.0.act(0, Action::Ability(k, 0, 0));
    assert_eq!(t.n(0, "Mountain"), 1);
}
#[test]
fn warstorm_surge_damage_comes_from_the_creature() {
    let mut t = T::new();
    t.put(0, "Warstorm Surge", 1);
    let c = t.c("Leyline Tyrant");
    let id = t.0.enter(c, 0, 0, 0, false, false, None);
    let i = t.0.idx(id).unwrap();
    t.0.bf[i].tkw = LIFELINK;
    t.0.settle();
    assert_eq!(t.life(0), 44);
}
#[test]
fn thundermane_casts_from_the_top_with_haste() {
    let mut t = T::new();
    t.put(0, "Thundermane Dragon", 1);
    t.put(0, "Mountain", 4);
    let c = t.c("Thunderbreak Regent");
    t.0.pl[0].library.push(c);
    t.0.act(0, Action::Cast(From::Top, 0));
    assert_ne!(kw(&t, find(&t, "Thunderbreak Regent")) & HASTE, 0);
}
#[test]
fn anger_is_the_first_discard() {
    let mut t = T::new();
    for n in ["Thunderbreak Regent", "Anger", "Lightning Bolt"] { t.hand(0, n) }
    assert_eq!(t.0.worst_card(0), Some(1));
}
/// Instants at the end of a turn come before damage wears off, and boosts given then end with the turn.
#[test]
fn end_step_burn_adds_to_the_turns_damage() {
    let mut t = T::new();
    let d = t.put(0, "Utvara Hellkite", 1); // 6/6
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].dmg = 3;
    t.put(1, "Mountain", 1);
    t.hand(1, "Lightning Bolt");
    t.0.end_turn();
    assert_eq!(t.n(0, "Utvara Hellkite"), 0);
}
#[test]
fn cleanup_happens_when_the_active_player_dies_in_the_end_step() {
    let mut t = T::new();
    let d = t.put(1, "Utvara Hellkite", 1);
    let i = t.0.idx(d).unwrap();
    (t.0.bf[i].dmg, t.0.bf[i].tp) = (3, 2);
    t.0.monarch = Some(0);
    t.0.pl[0].library.clear();
    t.0.end_turn();
    assert!(!t.0.pl[0].alive);
    assert_eq!((t.pt(d), t.0.bf[t.0.idx(d).unwrap()].dmg), ((6, 6), 0));
}
#[test]
fn tokens_come_before_what_counts_them() {
    // Lathliss's 5/5 is there when Dragonhawk counts: herself, Dragonhawk, the token
    let mut t = T::of("lathliss");
    t.put(0, "Lathliss, Dragon Queen", 1);
    t.put(0, "Mountain", 5);
    t.hand(0, "Dragonhawk, Fate's Tempest");
    t.cast(1);
    assert_eq!(t.0.pl[0].exile.len(), 3);
}
#[test]
fn swapping_cards_keeps_the_rest_of_the_shuffle() {
    let mut t = T::of("lathliss");
    let (cut, add) = (t.c("Mountain"), t.c("Mountain (tapped)"));
    let before = t.0.pl[0].library.clone();
    t.0.swap_cards(0, &[cut], &[add], 5, 1);
    let after = &t.0.pl[0].library;
    let moved: Vec<_> = before.iter().zip(after).filter(|(a, b)| a != b).collect();
    assert_eq!(moved.len(), 5);
    assert!(moved.iter().all(|(a, b)| **a == cut && **b == add));
    assert!(t.0.def(add).r.tapped && !t.0.def(cut).r.tapped);
}
#[test]
fn mana_to_spare_is_spent_on_what_is_left() {
    // nobody to wear the Boots, no Dragons for the Crucible: still better on the battlefield than in hand
    for (n, k) in [("Swiftfoot Boots", 2), ("Crucible of Fire", 4)] {
        let mut t = T::new();
        t.0.pl[0].hand.clear();
        t.put(0, "Mountain", k);
        t.hand(0, n);
        t.0.phase = Phase::Main2;
        t.0.main_phase();
        assert_eq!(t.n(0, n), 1, "{n}");
    }
}
#[test]
fn a_heap_of_treasures_is_spent() {
    let mut t = T::new();
    t.0.pl[0].hand.clear();
    t.0.pl[0].cmd_zone = false;
    t.put(0, "Mountain", 1);
    t.put(0, "Treasure", 9);
    t.hand(0, "Outpost Siege");
    t.0.phase = Phase::Main2;
    t.0.main_phase();
    assert_eq!(t.n(0, "Outpost Siege"), 1);
}
