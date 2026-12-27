use super::*;
use crate::game::After;

const A: &str = "Ojer Axonil, Deepest Might";
const T_: &str = "Temple of Power";
const M: &str = "Snow-Covered Mountain";
const ARCHER: &str = "Firebrand Archer";
const FLAME: &str = "Kessig Flamebreather";

fn s(lands: usize) -> T {
    let mut t = T::of("axonil");
    clear(&mut t, lands);
    t
}
fn clear(t: &mut T, lands: usize) {
    t.0.pl[0].hand.clear();
    t.0.pl[0].cmd_zone = false;
    for p in 1..4 { t.0.pl[p].hand.clear() }
    if lands > 0 { t.put(0, M, lands); }
}
/// In hand and cast at once, the triggers resolved.
fn play(t: &mut T, name: &str, x: i32) {
    t.0.pl[0].hand.clear();
    t.hand(0, name);
    t.cast(x);
    t.0.settle();
}
fn use_it(t: &mut T, id: u32, k: u8) {
    assert!(t.0.legal(0, Action::Ability(id, k, 0)), "not legal");
    t.0.act(0, Action::Ability(id, k, 0));
    t.0.settle();
}
fn lives(t: &T) -> [i32; 4] { [0, 1, 2, 3].map(|p| t.life(p)) }
fn hot(t: &mut T) -> u32 { t.put(0, A, 1) }
fn wear(t: &mut T, e: u32, on: u32) { let i = t.0.idx(e).unwrap(); t.0.bf[i].attached = on; t.0.refresh(); }
fn die(t: &mut T, id: u32) { let i = t.0.idx(id).unwrap(); t.0.leave(i, How::Destroy); t.0.settle(); }

// ---- the replacement
#[test]
fn a_ping_is_four_to_each_opponent() {
    let mut t = s(0);
    let c = t.put(0, "Unruly Catapult", 1);
    use_it(&mut t, c, 0);
    assert_eq!(lives(&t), [40, 39, 39, 39]);
    hot(&mut t);
    let i = t.0.idx(c).unwrap();
    t.0.bf[i].tapped = false;
    use_it(&mut t, c, 0);
    assert_eq!(lives(&t), [40, 35, 35, 35]);
}
#[test]
fn his_power_as_it_is_dealt_and_only_if_it_is_less() {
    let mut t = s(6);
    let a = hot(&mut t);
    let c = t.put(0, "Thermo-Alchemist", 1);
    let h = t.put(0, "Champion's Helm", 1);
    wear(&mut t, h, a);
    assert_eq!(t.pt(a), (6, 6));
    use_it(&mut t, c, 0);
    assert_eq!(lives(&t), [40, 34, 34, 34]);
    // doubled: 12
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].tp += 6;
    t.0.refresh();
    let i = t.0.idx(c).unwrap();
    t.0.bf[i].tapped = false;
    use_it(&mut t, c, 0);
    assert_eq!(lives(&t), [40, 22, 22, 22]);
}
#[test]
fn what_hurts_everybody_hurts_its_controller_as_printed() {
    let mut t = s(6);
    hot(&mut t);
    play(&mut t, "Volcanic Spray", 0);
    assert_eq!(lives(&t), [39, 36, 36, 36]);
    let sp = t.put(0, "Spear Spewer", 1);
    use_it(&mut t, sp, 0);
    assert_eq!(lives(&t), [38, 32, 32, 32]);
    let p = t.put(0, "Pyrohemia", 1);
    use_it(&mut t, p, 0);
    assert_eq!(lives(&t), [37, 28, 28, 28]);
    // the creatures took one from it (and the Spewer one from the Spray before it was there)
    let i = t.0.bf.iter().position(|m| m.card == t.c(A)).unwrap();
    assert_eq!(t.0.bf[i].dmg, 2);
}
#[test]
fn colourless_sources_and_combat_are_not_raised() {
    let mut t = s(0);
    let a = hot(&mut t);
    let mut v = t.0.view(t.0.idx(a).unwrap());
    t.0.dmg_player(1, 1, &v, true);
    v.colors = 0;
    t.0.dmg_player(1, 1, &v, false);
    assert_eq!(t.life(1), 38);
    // another player's red source: no
    let mut v = t.0.view(t.0.idx(a).unwrap());
    v.ctrl = 1;
    t.0.dmg_player(2, 1, &v, false);
    assert_eq!(t.life(2), 39);
    // more than his power stays what it is
    let v = t.0.view(t.0.idx(a).unwrap());
    t.0.dmg_player(3, 7, &v, false);
    assert_eq!(t.life(3), 33);
}
#[test]
fn creatures_and_planeswalkers_take_what_is_printed() {
    let mut t = s(4);
    hot(&mut t);
    let d = t.put(1, "Champion's Helm", 1);
    let _ = d;
    let c = t.put(1, "Agate Instigator", 1);
    play(&mut t, "Fiery Confluence", 4);
    let i = t.0.idx(c);
    assert!(i.is_none() || t.0.bf[i.unwrap()].dmg < 4);
}
#[test]
fn confluence_is_twelve() {
    let mut t = s(4);
    hot(&mut t);
    let k = db().cards[t.c("Fiery Confluence") as usize].r.mode_words.iter().position(|w| w == "3x 2 damage to each opponent").unwrap();
    play(&mut t, "Fiery Confluence", k as i32 + 1);
    assert_eq!(lives(&t), [40, 28, 28, 28]);
}
#[test]
fn without_abilities_he_raises_nothing() {
    let mut t = s(0);
    let a = hot(&mut t);
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].lizard = true;
    t.0.refresh();
    let c = t.put(0, "Lobber Crew", 1);
    use_it(&mut t, c, 0);
    assert_eq!(t.life(1), 39);
}
#[test]
fn doubled_damage_is_not_doubled_after_the_raise() {
    let mut t = s(0);
    let a = hot(&mut t);
    t.0.pl[0].times = 2;
    let v = t.0.view(t.0.idx(a).unwrap());
    // the player who is dealt it doubles first: 2, raised to 4; 3 is 6
    t.0.dmg_player(1, 1, &v, false);
    assert_eq!(t.life(1), 36);
    t.0.dmg_player(1, 3, &v, false);
    assert_eq!(t.life(1), 30);
}

// ---- the Temple
#[test]
fn he_comes_back_as_a_land_and_turns_again() {
    // (the pilot would take him to the command zone)
    let mut t = seat_choices::other("axonil", "return as a land", &["Yes"], |t| {
        clear(t, 3);
        let a = hot(t);
        t.put(0, "Lobber Crew", 1);
        t.put(0, "Sabotender", 1);
        die(t, a);
    });
    t.0.human = None;
    let arch = t.0.bf.iter().find(|m| m.card == t.c("Lobber Crew")).unwrap().id;
    // the land that enters burns (for one: he isn't there)
    assert_eq!((t.n(0, T_), t.life(1)), (1, 39));
    assert!(!t.0.pl[0].cmd_zone && t.0.pl[0].gy.is_empty());
    let i = t.0.bf.iter().position(|m| m.card == t.c(T_)).unwrap();
    assert!(t.0.bf[i].tapped && t.0.is_commander(&t.0.bf[i]) && t.0.bf[i].types == LAND);
    let id = t.0.bf[i].id;
    t.0.bf[i].tapped = false;
    // three damage so far
    assert!(!t.0.legal(0, Action::Ability(id, 0, 0)));
    use_it(&mut t, arch, 0);
    use_it(&mut t, id, 0);
    let i = t.0.idx(id).unwrap();
    assert!(t.0.bf[i].card == t.c(A) && t.0.bf[i].tapped && t.0.bf[i].types & CREATURE != 0 && t.0.is_commander(&t.0.bf[i]));
    // a destroyed Temple goes to the command zone
    let i = t.0.idx(id).unwrap();
    let tc = t.c(T_);
    t.0.turn_into(i, tc);
    t.0.refresh();
    die(&mut t, id);
    assert!(t.0.pl[0].cmd_zone && t.0.pl[0].gy.is_empty());
}
#[test]
fn exiled_or_with_nothing_to_burn_he_goes_home() {
    let mut t = s(3);
    let a = hot(&mut t);
    let i = t.0.idx(a).unwrap();
    t.0.leave(i, How::Exile);
    t.0.settle();
    assert!(t.0.pl[0].cmd_zone && t.n(0, T_) == 0);
    t.0.pl[0].cmd_zone = false;
    let a = hot(&mut t);
    die(&mut t, a);
    assert!(t.0.pl[0].cmd_zone && t.n(0, T_) == 0);
}
#[test]
fn a_token_copy_does_not_return() {
    let mut t = s(3);
    hot(&mut t);
    t.put(0, "Lobber Crew", 3);
    let c = t.c(A);
    let id = t.0.enter(c, 0, 0, 0, false, false, None);
    let i = t.0.idx(id).unwrap();
    t.0.bf[i].copy = true;
    die(&mut t, id);
    assert_eq!((t.n(0, T_), t.0.pl[0].cmd_zone), (0, false));
}

/// He died with two events a round on the table and three mana left: ping, turn the Temple back.
#[test]
fn the_pilot_turns_the_temple_back() {
    let mut t = s(3);
    let tp = t.put(0, T_, 1);
    let i = t.0.idx(tp).unwrap();
    t.0.bf[i].orig = Some(t.c(A));
    t.put(0, "Lobber Crew", 1);
    t.put(0, "Lightning-Rig Crew", 1);
    t.0.main_phase();
    let i = t.0.idx(tp).unwrap();
    assert!(t.0.bf[i].card == t.c(A) && t.0.bf[i].tapped);
    assert_eq!(t.life(1), 38);
}
/// One life left, and it is his upkeep next: the Vortex, not the commander for all the mana.
#[test]
fn the_vortex_that_wins_comes_first() {
    let mut t = s(5);
    t.0.pl[0].cmd_zone = true;
    for p in 1..4 { t.0.pl[p].life = 1 }
    t.hand(0, "Roiling Vortex");
    t.0.main_phase();
    assert_eq!(t.n(0, "Roiling Vortex"), 1);
}

// ---- engines
#[test]
fn a_spell_between_two_pings() {
    let mut t = s(4);
    hot(&mut t);
    t.put(0, "Thermo-Alchemist", 1);
    t.put(0, ARCHER, 1);
    t.put(0, FLAME, 1);
    t.put(2, "Neheb, the Eternal", 1);
    // the pilot pings in answer to the untap, and once more afterwards; Archer and Flamebreather each once
    t.hand(0, "Skred");
    t.0.main_phase();
    assert_eq!(t.life(1), 40 - 4 * 4);
}
#[test]
fn creatures_that_enter_and_their_copies() {
    let mut t = s(8);
    hot(&mut t);
    t.put(0, "Witty Roastmaster", 1);
    // the Instigator and its copy: Roastmaster twice, Instigator once (for its copy)
    play(&mut t, "Agate Instigator", 1);
    assert_eq!(t.n(0, "Agate Instigator"), 2);
    assert_eq!(t.life(1), 40 - 4 * 3);
    let i = t.0.bf.iter().rposition(|m| m.card == t.c("Agate Instigator")).unwrap();
    assert_eq!((t.0.bf[i].p, t.0.bf[i].t), (1, 1));
    // the Ardent with warp: both Instigators and the Roastmaster; it leaves in the end step
    play(&mut t, "Weftstalker Ardent", 1);
    assert_eq!(t.life(1), 40 - 4 * 6);
    t.0.finish_turn();
    assert_eq!(t.n(0, "Weftstalker Ardent"), 0);
}
#[test]
fn unearthed_gatekeeper() {
    let mut t = s(1);
    t.put(0, "Impact Tremors", 1);
    let c = t.c("Molten Gatekeeper");
    t.0.pl[0].gy.push(c);
    t.0.pl[0].gy_cards = true;
    assert!(t.0.legal(0, Action::GyAbility(0, 0)));
    t.0.act(0, Action::GyAbility(0, 0));
    t.0.settle();
    assert_eq!((t.n(0, "Molten Gatekeeper"), t.life(1)), (1, 39));
    t.0.finish_turn();
    assert_eq!((t.n(0, "Molten Gatekeeper"), t.0.pl[0].gy.len()), (0, 0));
}
#[test]
fn eidolon_spellshock_and_arsonist() {
    let mut t = s(5);
    t.put(0, "Spellshock", 1);
    t.put(0, "Eidolon of the Great Revel", 1);
    play(&mut t, "Volcanic Spray", 0);
    assert_eq!(t.life(0), 40 - 2 - 2 - 1);
    assert_eq!(t.life(1), 39);
    // four mana: the Eidolon says nothing
    let mut t = s(4);
    t.put(0, "Eidolon of the Great Revel", 1);
    play(&mut t, "Tectonic Giant", 0);
    assert_eq!(t.life(0), 40);
    // the Arsonist: his power, as an opponent casts
    let mut t = s(0);
    t.put(0, "Gleeful Arsonist", 1);
    t.put(1, "Mountain", 4);
    t.0.active = 1;
    t.hand(1, "Seething Song");
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    t.0.settle();
    assert_eq!(lives(&t), [40, 39, 40, 40]);
    let id = t.0.bf[0].id;
    die(&mut t, id);
    assert_eq!(t.pt(t.0.bf.iter().find(|m| m.card == t.c("Gleeful Arsonist")).unwrap().id), (2, 3));
}
#[test]
fn needlehead_counts_every_card() {
    let mut t = s(0);
    t.put(0, "Razorkin Needlehead", 1);
    t.0.draw(1, 3);
    t.0.draw(0, 2);
    t.0.settle();
    assert_eq!(lives(&t), [40, 37, 40, 40]);
    let n = t.0.bf[0].id;
    let k = |t: &T| t.0.bf[t.0.idx(n).unwrap()].kw & FIRST != 0;
    assert!(k(&t));
    t.0.active = 1;
    t.0.refresh();
    assert!(!k(&t));
}
#[test]
fn lands_that_burn() {
    let mut t = s(0);
    t.put(0, "Zo-Zu the Punisher", 1);
    t.put(0, "Sabotender", 1);
    for p in 0..2 {
        t.0.enter(t.c(M), p, p, 0, false, false, None);
        t.0.settle();
    }
    // Zo-Zu: two to whoever it was
    assert_eq!(lives(&t), [38, 40 - 1 - 2, 39, 39]);
}
#[test]
fn ferocidon_and_no_life() {
    let mut t = s(0);
    t.put(0, "Rampaging Ferocidon", 1);
    t.0.enter(t.c(ARCHER), 1, 1, 0, false, false, None);
    t.0.settle();
    t.0.gain(1, 5);
    assert_eq!(lives(&t), [40, 39, 40, 40]);
    let mut t = s(2);
    let v = t.put(0, "Roiling Vortex", 1);
    t.0.gain(1, 1);
    use_it(&mut t, v, 0);
    t.0.gain(1, 5);
    t.0.gain(0, 5);
    assert_eq!(lives(&t), [45, 41, 40, 40]);
    t.0.begin_turn();
    t.0.settle();
    t.0.gain(1, 5);
    // (one damage at the upkeep of player 0)
    assert_eq!((t.life(0), t.life(1)), (44, 46));
}
#[test]
fn a_spell_for_nothing_costs_five() {
    let mut t = s(3);
    t.put(0, "Roiling Vortex", 1);
    play(&mut t, "Volcanic Spray", 0);
    assert_eq!(t.life(0), 39);
    let c = t.c("Volcanic Spray");
    t.0.cast_free(0, c, 0, After::Graveyard, false, false);
    t.0.settle();
    assert_eq!(t.life(0), 39 - 5 - 1);
}
#[test]
fn upkeeps_burn() {
    let mut t = s(0);
    t.put(0, "Sulfuric Vortex", 1);
    hot(&mut t);
    t.0.begin_turn();
    t.0.active = 1;
    t.0.begin_turn();
    assert_eq!(lives(&t), [38, 36, 40, 40]);
}

// ---- lands that hurt
#[test]
fn manabarbs_for_everybody() {
    let mut t = s(3);
    t.put(0, "Manabarbs", 1);
    t.put(0, "Mind Stone", 1);
    // the stone first, then two lands
    play(&mut t, "Unruly Catapult", 0);
    assert_eq!(t.life(0), 38);
    hot(&mut t);
    t.put(1, "Mountain", 3);
    t.0.active = 1;
    t.hand(1, "Seething Song");
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    t.0.settle();
    assert_eq!(t.life(1), 40 - 12);
}
#[test]
fn who_dies_of_his_lands_casts_nothing() {
    let mut t = s(3);
    t.put(0, "Manabarbs", 1);
    t.0.pl[0].life = 3;
    t.hand(0, "Unruly Catapult");
    // the pilot doesn't do it
    t.0.main_phase();
    assert!(t.0.pl[0].alive && !t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    // (a person may)
    t.0.act(0, Action::Cast(From::Hand(0), 0));
    assert!(!t.0.pl[0].alive && t.n(0, "Unruly Catapult") == 0);
}
#[test]
fn burning_earth_only_nonbasics() {
    let mut t = s(2);
    t.put(0, "Burning Earth", 1);
    t.put(0, "War Room", 1);
    play(&mut t, "Volcanic Spray", 0);
    assert_eq!(t.life(0), 39);
}
#[test]
fn the_lens_doubles_for_all() {
    let mut t = s(5);
    t.put(1, M, 2);
    let had = t.0.mana_available(1);
    play(&mut t, "Extraplanar Lens", 0);
    let n = t.0.bf.iter().filter(|m| m.ctrl == 0 && m.card == t.c(M)).count();
    assert_eq!((n, t.0.mana_available(1)), (4, 2 * had));
    for m in &mut t.0.bf { m.tapped = false }
    assert_eq!(t.0.mana_available(0), 8);
    let l = t.0.bf.iter().position(|m| m.card == t.c("Extraplanar Lens")).unwrap();
    t.0.leave(l, How::Destroy);
    t.0.settle();
    t.0.refresh();
    assert_eq!(t.0.mana_available(0), 4);
}

// ---- the rest
#[test]
fn neheb_counts_what_they_lost() {
    let mut t = s(0);
    t.put(0, "Neheb, the Eternal", 1);
    let c = t.put(0, "Lobber Crew", 1);
    t.0.begin_turn();
    while t.0.active != 0 { t.0.begin_turn() }
    let i = t.0.idx(c).unwrap();
    t.0.bf[i].tapped = false;
    t.0.pl[0].hand.clear();
    use_it(&mut t, c, 0);
    t.0.gain(1, 7);
    t.0.phase = Phase::Combat;
    t.0.next_phase();
    assert_eq!(t.0.pl[0].pool[3], 3);
}
#[test]
fn incinerator_costs_less_and_burns_on() {
    let mut t = s(1);
    hot(&mut t);
    let d = t.put(1, "Lobber Crew", 1);
    let c = t.put(0, "Lobber Crew", 1);
    use_it(&mut t, c, 0);
    // twelve damage
    play(&mut t, "Chandra's Incinerator", 0);
    let i = t.0.idx(c).unwrap();
    t.0.bf[i].tapped = false;
    use_it(&mut t, c, 0);
    assert!(t.0.idx(d).is_none());
}
#[test]
fn virtue_turns_damage_into_cards() {
    let mut t = s(0);
    hot(&mut t);
    t.put(0, "Virtue of Courage", 1);
    let c = t.put(0, "Lobber Crew", 1);
    use_it(&mut t, c, 0);
    // four for each opponent, but not more than it can use
    let n = t.0.pl[0].exile.len();
    assert!(n >= 8 && n % 4 == 0, "{n}");
    assert!(t.0.pl[0].exile.iter().all(|e| e.until == t.0.turn));
}
#[test]
fn embereth_blaze_then_the_enchantment() {
    let mut t = s(2);
    hot(&mut t);
    t.hand(0, "Virtue of Courage");
    t.0.act(0, Action::Cast(From::Hand(0), HALF));
    t.0.settle();
    assert_eq!(lives(&t).iter().sum::<i32>(), 156);
    assert_eq!(t.0.pl[0].exile.len(), 1);
}
#[test]
fn valakut_exploration_burns_what_is_not_played() {
    let mut t = s(0);
    hot(&mut t);
    t.put(0, "Valakut Exploration", 1);
    for _ in 0..2 { t.0.enter(t.c(M), 0, 0, 0, true, false, None); t.0.settle(); }
    assert_eq!(t.0.pl[0].exile.len(), 2);
    t.0.pl[0].exile.truncate(2);
    let gy = t.0.pl[0].gy.len();
    t.0.end_turn();
    // (two damage each, raised to four, once)
    assert_eq!((t.0.pl[0].exile.len(), t.0.pl[0].gy.len()), (0, gy + 2));
    assert_eq!(t.life(1), 36);
}
#[test]
fn the_brawler_exiles_and_raises() {
    let mut t = s(0);
    let a = hot(&mut t);
    t.put(0, "Tavern Brawler", 1);
    let k = t.c("Tectonic Giant");
    // (the turn's draw comes after the upkeep)
    t.0.pl[0].library.push(k);
    t.0.begin_turn();
    let i = t.0.idx(a).unwrap();
    assert_eq!((t.0.bf[i].p, t.0.pl[0].exile.len()), (8, 1));
}
#[test]
fn palace_helm_and_everflame() {
    let mut t = s(3);
    t.put(0, "Opal Palace", 1);
    t.put(0, "Mind Stone", 1);
    t.0.pl[0].cmd_zone = true;
    t.0.act(0, Action::Cast(From::Cmd, 0));
    t.0.settle();
    let a = t.0.bf.iter().find(|m| m.card == t.c(A)).unwrap().id;
    assert_eq!((t.pt(a), t.untapped(0)), ((5, 5), 1));
    let h = t.put(0, "Champion's Helm", 1);
    let b = t.put(0, ARCHER, 1);
    wear(&mut t, h, b);
    assert_eq!(t.0.bf[t.0.idx(b).unwrap()].kw & HEXPROOF, 0);
    wear(&mut t, h, a);
    assert!(t.0.bf[t.0.idx(a).unwrap()].kw & HEXPROOF != 0 && t.pt(a) == (7, 7));
    let e = t.put(0, "Everflame, Heroes' Legacy", 1);
    wear(&mut t, e, a);
    assert_eq!(t.pt(a), (10, 10));
}
#[test]
fn draconic_destiny_comes_back() {
    let mut t = s(3);
    let a = hot(&mut t);
    play(&mut t, "Draconic Destiny", 0);
    assert_eq!(t.pt(a), (5, 5));
    assert!(t.0.bf[t.0.idx(a).unwrap()].kw & (FLYING | HASTE) == FLYING | HASTE);
    die(&mut t, a);
    assert!(t.0.pl[0].hand.contains(&t.c("Draconic Destiny")));
}
#[test]
fn pyrohemia_goes_with_the_last_creature() {
    let mut t = s(0);
    t.put(0, "Pyrohemia", 1);
    t.0.end_turn();
    assert_eq!(t.n(0, "Pyrohemia"), 0);
}
#[test]
fn tectonic_giant_attacks() {
    let mut t = s(0);
    hot(&mut t);
    let g = t.put(0, "Tectonic Giant", 1);
    for p in 1..4 { t.0.pl[p].life = 4 + 3 * (p == 1) as i32 }
    // four to each: two die at once, the last by the attack
    t.hit(&[(g, 1)]);
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn skred_and_the_banner() {
    let mut t = s(5);
    let d = t.put(1, "Lobber Crew", 1);
    play(&mut t, "Skred", 0);
    assert!(t.0.idx(d).is_none());
    let a = hot(&mut t);
    t.put(0, "Heraldic Banner", 1);
    assert_eq!(t.pt(a), (5, 4));
}
#[test]
fn the_sideboard() {
    let mut t = s(3);
    let c = t.put(0, "Cinder Pyromancer", 1);
    use_it(&mut t, c, 0);
    assert_eq!(lives(&t).iter().sum::<i32>(), 159);
    let mut t = s(0);
    t.put(0, "Enchanter's Bane", 1);
    let e = t.put(1, "Virtue of Courage", 1);
    t.0.pl[1].life = 4;
    t.0.end_turn();
    // she would die of five damage
    assert!(t.0.idx(e).is_none() && t.0.pl[1].alive);
}

// ---- the pilot
#[test]
fn he_comes_before_the_pings() {
    let mut t = s(4);
    t.put(0, "Lobber Crew", 2);
    t.0.pl[0].cmd_zone = true;
    t.0.main_phase();
    assert_eq!((t.n(0, A), t.life(1)), (1, 32));
}
#[test]
fn without_him_the_pings_wait_for_the_end_step() {
    let mut t = s(2);
    t.put(0, "Lobber Crew", 1);
    t.0.main_phase();
    assert_eq!(t.life(1), 40);
    t.0.active = 3;
    t.0.end_step_instants();
    assert_eq!(t.life(1), 39);
}
#[test]
fn pyrohemia_burns_the_table_out() {
    let mut t = s(5);
    hot(&mut t);
    t.put(0, "Pyrohemia", 1);
    for p in 1..4 { t.0.pl[p].life = 17 }
    // four times four to each, one more after he has died of it
    t.0.main_phase();
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn the_pump_comes_first() {
    let mut t = s(2);
    hot(&mut t);
    t.put(0, "Lobber Crew", 2);
    for p in 1..4 { t.0.pl[p].life = 16 }
    t.hand(0, "Bulk Up");
    t.0.main_phase();
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn he_burns_while_he_dies() {
    let mut t = s(1);
    hot(&mut t);
    t.put(0, "Lobber Crew", 2);
    t.put(1, "Swamp", 5);
    t.0.active = 1;
    t.hand(1, "Feed the Swarm");
    let a = t.0.bf.iter().find(|m| m.card == t.c(A)).unwrap().id;
    t.0.force = Some(a);
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    t.0.settle();
    assert!(t.0.idx(a).is_none_or(|i| t.0.bf[i].card != t.c(A)));
    assert_eq!(t.life(2), 32);
}
#[test]
fn games_are_sound() {
    conserved(["axonil", "gisa", "sidisi", "giada"], 0..12);
    conserved(["axonil", "xyris", "brago", "wort"], 0..10);
    conserved(["axonil"; 4], 0..8);
}
/// The Bends turn a removal spell away from him, with the mana left for it.
#[test]
fn a_bend_saves_him() {
    for (bend, lands) in [("Bolt Bend", 1), ("Redirect Lightning", 3)] {
        let mut t = s(lands);
        let a = hot(&mut t);
        t.put(0, "Lobber Crew", 1);
        t.put(0, "Impact Tremors", 1);
        let g = t.put(1, "Tectonic Giant", 1);
        t.put(1, M, 4);
        t.hand(0, bend);
        t.hand(1, "Skred");
        t.0.active = 1;
        t.0.act(1, Action::Cast(From::Hand(0), 0));
        t.0.settle();
        assert!(t.0.idx(a).is_some() && t.0.idx(g).is_none() && t.0.pl[0].hand.is_empty(), "{bend}");
    }
}
