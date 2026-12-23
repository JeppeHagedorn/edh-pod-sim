//! Alexios's deck: the commander that goes round the table, Equipment on a creature someone else controls, limits on attacks and blocks,
//! creatures that stay tapped, multiplied damage, Repercussion with Blasphemous Act.
use super::*;

const ALEXIOS: &str = "Alexios, Deimos of Kosmos";
const DRAGON: &str = "Leyline Tyrant"; // {2}{R}{R} 4/4 flying
const SERVO: &str = "Servo";

fn a(mountains: usize) -> T {
    let mut t = T::of("alexios");
    t.put(0, "Mountain", mountains);
    t
}
fn at<'a>(t: &'a T, id: u32) -> &'a Perm { &t.0.bf[t.0.idx(id).unwrap()] }
fn change(t: &mut T, id: u32, f: impl Fn(&mut Perm)) {
    let i = t.0.idx(id).unwrap();
    f(&mut t.0.bf[i]);
    t.0.refresh();
}
fn wear(t: &mut T, p: u8, name: &str, on: u32) -> u32 {
    // (an Aura has to enter on something)
    if t.n(p, "Servo") == 0 { t.put(p, "Servo", 1); }
    let e = t.put(p, name, 1);
    change(t, e, |m| m.attached = on);
    e
}
fn commander(t: &mut T) -> u32 { t.0.pl[0].cmd_zone = false; t.put(0, ALEXIOS, 1) }
/// Player q's upkeep and draw step.
fn begin(t: &mut T, q: u8) {
    for p in 0..4 { let c = t.c("Mountain"); if t.0.pl[p].library.is_empty() { t.0.pl[p].library.push(c) } }
    t.0.active = q;
    t.0.begin_turn();
}
/// Player q has Alexios, in its own turn, before combat.
fn lent(t: &mut T, q: u8) -> u32 {
    let id = commander(t);
    begin(t, q);
    assert_eq!(at(t, id).ctrl, q);
    id
}
fn library(t: &mut T, p: usize, names: &[&str]) { t.0.pl[p].library = names.iter().rev().map(|n| t.c(n)).collect() }
fn in_hand(t: &T, p: usize, name: &str) -> usize { t.0.pl[p].hand.iter().filter(|&&c| c == t.c(name)).count() }
fn in_grave(t: &T, p: usize, name: &str) -> usize { t.0.pl[p].gy.iter().filter(|&&c| c == t.c(name)).count() }
fn combo(t: &T) -> usize { *t.0.deck(0).combos.iter().find(|&&k| t.0.db.combos[k].name.starts_with("Repercussion")).unwrap() }
fn fight(t: &mut T, q: u8, att: &[(u32, u8)]) { t.0.active = q; t.hit(att) }

// ---- the commander
#[test]
fn alexios_goes_round_the_table() {
    let mut t = a(0);
    let id = commander(&mut t);
    change(&mut t, id, |m| m.tapped = true);
    for q in 1..4u8 {
        begin(&mut t, q);
        let m = at(&t, id);
        assert_eq!((m.ctrl, m.tapped, m.counters), (q, false, q as i32));
        assert!(m.kw & HASTE != 0 && t.0.can_attack(m));
        t.0.end_turn();
    }
    begin(&mut t, 0);
    assert_eq!((at(&t, id).ctrl, at(&t, id).counters), (0, 4));
    assert!(!at(&t, id).stolen);
}
#[test]
fn he_must_attack_but_never_his_owner() {
    let mut t = a(0);
    let id = lent(&mut t, 1);
    let m = at(&t, id);
    assert!(!t.0.may_attack(m, 0) && t.0.may_attack(m, 2));
    assert_eq!(t.0.settled(vec![(id, 0)]).len(), 1);
    assert_ne!(t.0.settled(vec![])[0].1, 0);
    // the pilot: he attacks one of the two others
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert!(t.0.idx(id).map_or(true, |i| t.0.bf[i].tapped));
    assert_eq!(t.life(0), 40);
    assert_eq!(t.life(2) + t.life(3), 80 - 5);
}
#[test]
fn he_stays_home_when_only_his_owner_is_left() {
    let mut t = a(0);
    let id = lent(&mut t, 1);
    for p in [2, 3] { t.0.pl[p].alive = false }
    assert!(!t.0.can_attack(at(&t, id)));
    assert!(t.0.settled(vec![(id, 0)]).is_empty());
    // (his owner's planeswalkers he may attack)
    let j = t.put(0, "Jeska, Thrice Reborn", 1);
    change(&mut t, j, |m| m.charge = 3);
    t.0.pl[2].alive = true;
    assert!(t.0.may_attack(at(&t, id), 0));
    fight(&mut t, 1, &[(id, 0)]);
    assert_eq!((t.life(0), t.n(0, "Jeska, Thrice Reborn")), (40, 0));
}
#[test]
fn he_cant_be_sacrificed() {
    let mut t = a(0);
    let id = lent(&mut t, 1);
    let i = t.0.idx(id).unwrap();
    assert!(!t.0.sacrificable(i));
    t.put(1, SERVO, 1);
    for want in [0, 0] {
        t.0.active = 0;
        t.0.pl[0].hand.clear();
        t.put(0, "Swamp", 4);
        t.hand(0, "Fleshbag Marauder");
        t.cast(0);
        assert_eq!((t.n(1, SERVO), t.0.idx(id).is_some()), (want, true));
    }
}
#[test]
fn he_dies_to_the_command_zone_of_his_owner() {
    let mut t = a(0);
    let id = lent(&mut t, 2);
    let i = t.0.idx(id).unwrap();
    t.0.leave(i, How::Destroy);
    assert!(t.0.pl[0].cmd_zone && t.0.pl[0].gy.is_empty() && t.0.pl[2].gy.is_empty());
}
#[test]
fn he_goes_back_to_who_had_him_before() {
    let mut t = a(0);
    let id = commander(&mut t);
    for q in [1, 2] { begin(&mut t, q); t.0.end_turn() }
    assert_eq!(at(&t, id).ctrl, 2);
    t.0.pl[2].life = 0;
    t.0.settle();
    assert_eq!(at(&t, id).ctrl, 1);
    t.0.pl[1].life = 0;
    t.0.settle();
    assert_eq!((at(&t, id).ctrl, at(&t, id).stolen), (0, false));
}
#[test]
fn he_leaves_with_his_owner() {
    let mut t = a(0);
    let id = lent(&mut t, 1);
    t.0.pl[0].life = 0;
    t.0.settle();
    assert!(t.0.idx(id).is_none());
}
#[test]
fn commander_damage_counts_whoever_has_him() {
    let mut t = a(0);
    let id = lent(&mut t, 1);
    change(&mut t, id, |m| m.counters = 17);
    fight(&mut t, 1, &[(id, 2)]);
    assert!(!t.0.pl[2].alive && t.life(2) > 0);
}
#[test]
fn his_equipment_stays_on_and_stays_his_owners() {
    let mut t = a(0);
    let id = commander(&mut t);
    let e = wear(&mut t, 0, "Rogue's Gloves", id);
    let s = wear(&mut t, 0, "Sword of the Animist", id);
    begin(&mut t, 1);
    assert_eq!((at(&t, e).attached, at(&t, e).ctrl, at(&t, s).attached), (id, 0, id));
    assert_eq!(t.pt(id), (6, 6));
    let (n, lands) = (t.0.pl[0].hand.len(), t.0.pl[1].library.len());
    library(&mut t, 0, &["Mountain", "Mountain", "Mountain"]);
    fight(&mut t, 1, &[(id, 2)]);
    // the land and the card are for the player with the Equipment
    assert_eq!((t.n(0, "Mountain"), t.0.pl[0].hand.len(), t.0.pl[1].library.len()), (1, n + 1, lands));
}
#[test]
fn only_its_controller_moves_equipment() {
    let mut t = a(2);
    let id = commander(&mut t);
    let e = wear(&mut t, 0, "Rogue's Gloves", id);
    let g = t.put(1, SERVO, 1);
    t.put(1, "Mountain", 3);
    begin(&mut t, 1);
    assert!(!t.0.legal(1, Action::Equip(e, g)));
    // (nor can the owner put it on a creature that someone else controls)
    t.0.active = 0;
    assert!(!t.0.legal(0, Action::Equip(e, g)) && !t.0.legal(0, Action::Equip(e, id)));
}
#[test]
fn the_reaver_cleaver_pays_who_controls_the_creature() {
    let mut t = a(0);
    let id = lent(&mut t, 1);
    wear(&mut t, 0, "The Reaver Cleaver", id);
    fight(&mut t, 1, &[(id, 2)]);
    assert_eq!((t.n(1, "Treasure"), t.n(0, "Treasure"), t.life(2)), (6, 0, 34));
}

// ---- limits on attacks and blocks
#[test]
fn silent_arbiter_lets_one_attack_and_one_block() {
    let mut t = a(0);
    t.put(0, "Silent Arbiter", 1);
    let d = t.put(1, DRAGON, 1);
    let g = t.put(1, SERVO, 1);
    fight(&mut t, 1, &[(g, 0), (d, 2)]);
    assert_eq!((t.life(0), t.life(2)), (40, 36));
    // Alexios has to attack: nothing else can, and he can't attack his owner
    let mut t = a(0);
    t.put(0, "Silent Arbiter", 1);
    t.put(1, DRAGON, 1);
    let id = lent(&mut t, 1);
    for o in t.0.attack_options() { assert_eq!(o.len(), 1); assert_eq!(o[0].0, id) }
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert_eq!((t.life(0), t.life(2) + t.life(3)), (40, 75));
    assert!(t.0.threats(2, 0).is_empty() && !t.0.threats(2, 1).is_empty());
}
#[test]
fn errantry_makes_him_attack_alone() {
    let mut t = a(0);
    let d = t.put(1, DRAGON, 1);
    let id = lent(&mut t, 1);
    wear(&mut t, 0, "Errantry", id);
    assert_eq!(t.pt(id), (8, 5));
    assert_eq!(t.0.settled(vec![(d, 0), (id, 2)]), vec![(id, 2)]);
    // without having to attack, the others may go instead
    let mut t = a(0);
    let (d, g) = (t.put(0, DRAGON, 1), t.put(0, SERVO, 1));
    wear(&mut t, 0, "Errantry", g);
    assert_eq!(t.0.settled(vec![(d, 1), (g, 1)]), vec![(d, 1)]);
    assert_eq!(t.0.settled(vec![(g, 1)]), vec![(g, 1)]);
}
#[test]
fn bedlam_stops_all_blocks() {
    let mut t = a(0);
    t.put(0, "Bedlam", 1);
    t.put(1, DRAGON, 2);
    let g = t.put(0, SERVO, 1);
    t.hit(&[(g, 1)]);
    assert_eq!(t.life(1), 39);
}
#[test]
fn trailblazers_boots_need_a_nonbasic_land() {
    for (land, block) in [("Mountain", true), ("Ghost Quarter", false)] {
        let mut t = a(0);
        let g = t.put(0, SERVO, 1);
        wear(&mut t, 0, "Trailblazer's Boots", g);
        let b = t.put(1, DRAGON, 1);
        t.put(1, land, 1);
        assert_eq!(t.0.can_block(at(&t, b), at(&t, g).kw), block);
    }
}
#[test]
fn aether_membrane_sends_the_attacker_home() {
    let mut t = a(0);
    let w = t.put(0, "Aether Membrane", 1);
    assert!(!t.0.can_attack(at(&t, w)));
    let c = t.put(1, "Lathliss, Dragon Queen", 1);
    change(&mut t, c, |m| m.kw &= !FLYING);
    t.0.pl[0].life = 6;
    fight(&mut t, 1, &[(c, 0)]);
    assert_eq!((t.life(0), t.n(1, "Lathliss, Dragon Queen")), (6, 0));
}

// ---- stax
#[test]
fn meekstone_and_smoke_keep_creatures_tapped() {
    let tapped = |t: &mut T, id| change(t, id, |m| m.tapped = true);
    let mut t = a(0);
    t.put(0, "Meekstone", 1);
    let (d, g) = (t.put(1, DRAGON, 1), t.put(1, SERVO, 1));
    tapped(&mut t, d);
    tapped(&mut t, g);
    begin(&mut t, 1);
    assert!(at(&t, d).tapped && !at(&t, g).tapped);
    let mut t = a(0);
    t.put(0, "Smoke", 1);
    let (d, g, m) = (t.put(1, DRAGON, 1), t.put(1, SERVO, 1), t.put(1, "Mountain", 1));
    for x in [d, g, m] { tapped(&mut t, x) }
    let id = commander(&mut t);
    tapped(&mut t, id);
    begin(&mut t, 1);
    // (Alexios's trigger untaps him, after the untap step)
    assert!(!at(&t, d).tapped && at(&t, g).tapped && !at(&t, m).tapped && !at(&t, id).tapped);
}
#[test]
fn torpor_orb_silences_creatures_that_enter() {
    for orb in [false, true] {
        let mut t = a(5);
        if orb { t.put(0, "Torpor Orb", 1); }
        let c = t.c("Mana Geyser");
        t.0.pl[0].gy.push(c);
        t.hand(0, "Pinnacle Monk");
        t.cast(0);
        assert_eq!(in_hand(&t, 0, "Mana Geyser"), !orb as usize);
        // artifacts still trigger
        t.put(0, "Mountain", 2);
        t.hand(0, "Gilded Pinions");
        let k = t.0.pl[0].hand.len() - 1;
        t.0.act(0, Action::Cast(From::Hand(k), 0));
        assert_eq!(t.n(0, "Treasure"), 1);
    }
}

// ---- multiplied damage
#[test]
fn the_sound_of_drums_doubles_and_goads() {
    let mut t = a(0);
    let d = t.put(1, DRAGON, 1);
    wear(&mut t, 0, "The Sound of Drums", d);
    assert_eq!(at(&t, d).urged, 1);
    t.0.active = 1;
    assert!(t.0.settled(vec![]).iter().all(|x| x.0 == d && x.1 != 0));
    fight(&mut t, 1, &[(d, 2)]);
    assert_eq!(t.life(2), 32);
    let i = t.0.bf.iter().position(|m| m.card == t.c("The Sound of Drums")).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.refresh();
    assert_eq!(at(&t, d).urged, 0);
    // back from the graveyard
    t.put(0, "Mountain", 3);
    let c = t.c("The Sound of Drums");
    let k = t.0.pl[0].gy.iter().position(|&x| x == c).unwrap();
    assert!(t.0.legal(0, Action::GyAbility(k, 0)));
    t.0.act(0, Action::GyAbility(k, 0));
    assert_eq!(in_hand(&t, 0, "The Sound of Drums"), 1);
}
#[test]
fn jeska_triples_damage_to_her_controllers_opponents() {
    let mut t = a(0);
    let j = t.put(0, "Jeska, Thrice Reborn", 1);
    let g = t.put(0, DRAGON, 1);
    change(&mut t, j, |m| m.charge = 2);
    let x = Action::Ability(j, 0, 0);
    assert!(t.0.legal(0, x));
    t.0.act(0, x);
    assert_eq!(t.0.combat_times(g, Some(1)), 3);
    assert_eq!((t.0.combat_times(g, None), t.0.combat_times(g, Some(0))), (1, 1));
    t.hit(&[(g, 1)]);
    assert_eq!(t.life(1), 28);
    // until her controller's next turn
    begin(&mut t, 1);
    assert_eq!(t.0.combat_times(g, Some(1)), 3);
    begin(&mut t, 0);
    assert_eq!(t.0.combat_times(g, Some(1)), 1);
}
#[test]
fn jeska_enters_with_a_loyalty_counter_for_each_commander_cast() {
    let mut t = a(20);
    t.0.pl[0].tax = 4;
    t.hand(0, "Jeska, Thrice Reborn");
    t.cast(0);
    let j = t.0.bf.iter().find(|m| m.card == t.c("Jeska, Thrice Reborn")).unwrap();
    assert_eq!(j.charge, 2);
    // -X: X damage to each of up to three targets
    let id = j.id;
    t.put(1, SERVO, 1);
    let x = Action::Ability(id, 1, 2);
    assert!(t.0.legal(0, x));
    t.0.act(0, x);
    assert_eq!(t.n(0, "Jeska, Thrice Reborn"), 0);
    let lost: i32 = (1..4).map(|p| 40 - t.life(p)).sum();
    assert_eq!(lost + 2 * (1 - t.n(1, SERVO) as i32), 6);
}
#[test]
fn damage_triggers_count_the_damage_really_dealt() {
    let mut t = a(0);
    let k = t.put(0, "Kediss, Emberclaw Familiar", 1);
    let id = commander(&mut t);
    change(&mut t, id, |m| m.triple = vec![0]);
    let _ = k;
    t.hit(&[(id, 1)]);
    assert_eq!((t.life(1), t.life(2), t.life(3)), (28, 28, 28));
}

// ---- Equipment
#[test]
fn umezawas_jitte_counts_and_pays() {
    let mut t = a(0);
    let d = t.put(0, DRAGON, 1);
    let e = wear(&mut t, 0, "Umezawa's Jitte", d);
    // (the pilot may use counters at once: -1/-1 would only matter with creatures about)
    t.hit(&[(d, 1)]);
    let used = (40 - 4) - t.life(1) + (t.life(0) - 40);
    assert!(at(&t, e).charge as i32 * 2 + used >= 4 || at(&t, e).charge == 2, "{} {}", at(&t, e).charge, used);
    change(&mut t, e, |m| m.charge = 3);
    let g = t.put(1, SERVO, 1);
    t.0.act(0, Action::Ability(e, 1, 0));
    assert!(t.0.idx(g).is_none());
    let life = t.life(0);
    t.0.act(0, Action::Ability(e, 2, 0));
    assert_eq!((t.life(0), at(&t, e).charge), (life + 2, 1));
    t.0.phase = Phase::Combat;
    t.0.act(0, Action::Ability(e, 0, 0));
    t.0.refresh();
    assert_eq!(t.pt(d), (6, 6));
}
#[test]
fn jitte_triggers_in_an_opponents_attack_with_him() {
    let mut t = a(0);
    let id = lent(&mut t, 1);
    let e = wear(&mut t, 0, "Umezawa's Jitte", id);
    fight(&mut t, 1, &[(id, 2)]);
    let spent = (t.life(0) - 40) / 2;
    assert_eq!(at(&t, e).charge as i32 + spent, 2);
}
#[test]
fn brotherhood_regalia_wards_and_costs_less_for_legends() {
    let mut t = a(1);
    let e = t.put(0, "Brotherhood Regalia", 1);
    let g = t.put(0, SERVO, 1);
    let id = commander(&mut t);
    assert!(t.0.legal(0, Action::Equip(e, id)) && !t.0.legal(0, Action::Equip(e, g)));
    t.0.act(0, Action::Equip(e, id));
    t.0.refresh();
    assert!(at(&t, id).kw & UNBLOCKABLE != 0);
    let has_ward = |t: &T| t.0.ward_of(t.0.idx(id).unwrap());
    let mine = has_ward(&t);
    begin(&mut t, 1);
    assert_eq!(mine, has_ward(&t));
    assert_ne!(format!("{:?}", mine), format!("{:?}", t.0.ward_of(t.0.idx(g).unwrap())));
}
#[test]
fn hammer_and_kitesail_attach_themselves() {
    let mut t = a(12);
    let id = commander(&mut t);
    t.hand(0, "Cliffhaven Kitesail");
    t.cast(0);
    t.0.refresh();
    assert!(at(&t, id).kw & FLYING != 0);
    t.hand(0, "Hammer of Nazahn");
    t.cast(0);
    t.0.refresh();
    assert_eq!(t.pt(id), (6, 4));
    t.hand(0, "Mask of Memory");
    t.cast(0);
    let m = t.0.bf.iter().find(|m| m.card == t.c("Mask of Memory")).unwrap();
    assert_eq!(m.attached, id);
}
#[test]
fn two_handed_axe_and_its_adventure() {
    let mut t = a(6);
    let d = t.put(0, DRAGON, 1);
    t.hand(0, "Two-Handed Axe");
    let x = Action::Cast(From::Hand(0), HALF);
    assert!(t.0.legal(0, x));
    t.0.act(0, x);
    t.0.refresh();
    assert!(at(&t, d).kw & DOUBLE != 0 && t.0.pl[0].hand.is_empty() && t.0.pl[0].gy.is_empty());
    assert_eq!(t.untapped(0), 5);
    // from exile, as the artifact
    let c = Action::Cast(From::Exile(0), 0);
    assert!(t.0.legal(0, c), "{:?}", t.0.pl[0].exile.len());
    t.0.act(0, c);
    let e = t.0.bf.iter().find(|m| m.card == t.c("Two-Handed Axe")).unwrap().id;
    change(&mut t, e, |m| m.attached = d);
    t.0.end_turn();
    t.0.active = 0;
    t.hit(&[(d, 1)]);
    assert_eq!(t.life(1), 32);
}
#[test]
fn pip_boy_and_the_spear_choose() {
    let mut t = a(0);
    let d = t.put(0, DRAGON, 1);
    wear(&mut t, 0, "Pip-Boy 3000", d);
    wear(&mut t, 0, "The Spear of Leonidas", d);
    library(&mut t, 0, &["Mountain", "Mountain", "Mountain"]);
    t.hit(&[(d, 1)]);
    let changed = t.life(1) < 36 || t.n(0, "Phobos") == 1 || t.0.pl[0].library.len() < 3;
    assert!(changed);
}
#[test]
fn magnetic_theft_moves_anyones_equipment() {
    let mut t = a(1);
    let d = t.put(0, DRAGON, 1);
    let o = t.put(1, SERVO, 1);
    let e = wear(&mut t, 1, "Umezawa's Jitte", o);
    t.hand(0, "Magnetic Theft");
    t.cast(0);
    assert_eq!((at(&t, e).attached, at(&t, e).ctrl), (d, 1));
}
#[test]
fn latullas_orders_destroys_what_the_player_hit_has() {
    let mut t = a(0);
    let d = t.put(0, DRAGON, 1);
    wear(&mut t, 0, "Latulla's Orders", d);
    t.put(1, "Sol Ring", 1);
    t.put(2, "Sol Ring", 1);
    t.hit(&[(d, 1)]);
    assert_eq!((t.n(1, "Sol Ring"), t.n(2, "Sol Ring")), (0, 1));
}

// ---- spells
#[test]
fn song_mad_treachery_borrows_for_a_turn() {
    let mut t = a(5);
    let d = t.put(1, DRAGON, 1);
    t.hand(0, "Song-Mad Treachery");
    t.cast(0);
    assert!(at(&t, d).ctrl == 0 && t.0.can_attack(at(&t, d)));
    t.0.end_turn();
    assert_eq!((at(&t, d).ctrl, at(&t, d).stolen), (1, false));
}
#[test]
fn pyroblast_counters_or_destroys() {
    let mut t = a(1);
    let w = t.put(1, "Inkwell Leviathan", 1);
    let _ = w;
    t.put(1, "Hermes, Overseer of Elpis", 1);
    t.hand(0, "Pyroblast");
    t.cast(1);
    assert_eq!(t.n(1, "Hermes, Overseer of Elpis"), 0);
    // nothing blue: only the counterspell is left
    let mut t = a(1);
    t.put(1, DRAGON, 1);
    t.hand(0, "Red Elemental Blast");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)));
}
#[test]
fn not_of_this_world_protects_its_own() {
    let mut t = a(0);
    let id = commander(&mut t);
    change(&mut t, id, |m| m.counters = 4); // 8/8: free
    t.put(1, "Swamp", 4);
    t.hand(1, "Go for the Throat");
    t.hand(0, "Not of This World");
    t.0.active = 1;
    let x = Action::Cast(From::Hand(0), 0);
    let _ = x;
    let k = t.0.pl[1].hand.len() - 1;
    let x = Action::Cast(From::Hand(k), 0);
    assert!(t.0.legal(1, x));
    t.0.act(1, x);
    assert!(t.0.idx(id).is_some());
    assert_eq!(in_grave(&t, 0, "Not of This World"), 1);
}
#[test]
fn demand_answers_takes_a_card_or_an_artifact() {
    let mut t = a(4);
    t.hand(0, "Demand Answers");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)) && !t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    t.put(0, "Treasure", 1);
    library(&mut t, 0, &["Mountain", "Mountain", "Mountain"]);
    t.cast(1);
    assert_eq!((t.n(0, "Treasure"), t.0.pl[0].hand.len()), (0, 2));
    t.hand(0, "Demand Answers");
    let x = Action::Cast(From::Hand(2), 0);
    assert!(t.0.legal(0, x));
}
#[test]
fn gamble_finds_and_discards_at_random() {
    let mut t = a(1);
    library(&mut t, 0, &["Mountain", "Repercussion", "Mountain"]);
    t.hand(0, "Gamble");
    t.cast(0);
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].library.len(), t.0.pl[0].gy.len()), (0, 2, 2));
}
#[test]
fn command_beacon_brings_the_commander_untaxed() {
    let mut t = a(4);
    let b = t.put(0, "Command Beacon", 1);
    t.0.pl[0].tax = 6;
    t.0.act(0, Action::Ability(b, 0, 0));
    assert_eq!((in_hand(&t, 0, ALEXIOS), t.0.pl[0].cmd_zone, t.n(0, "Command Beacon")), (1, false, 0));
    t.cast(0);
    assert_eq!((t.n(0, ALEXIOS), t.0.pl[0].tax), (1, 6));
    assert!(!t.0.legal(0, Action::Ability(b, 0, 0)));
}
#[test]
fn siege_smash_and_wild_magic_surge() {
    let mut t = a(2);
    t.put(1, "Sol Ring", 1);
    t.hand(0, "Siege Smash");
    t.cast(1);
    assert_eq!(t.n(1, "Sol Ring"), 0);
    let mut t = a(2);
    let g = t.put(0, DRAGON, 1);
    t.hand(0, "Siege Smash");
    t.cast(2);
    t.0.refresh();
    assert_eq!(t.pt(g), (7, 6));
    let mut t = a(2);
    let d = t.put(1, DRAGON, 1);
    library(&mut t, 1, &["Mountain", "Sol Ring", "Utvara Hellkite", "Mountain"]);
    t.hand(0, "Wild Magic Surge");
    t.cast(0);
    assert!(t.0.idx(d).is_none());
    assert_eq!((t.n(1, "Utvara Hellkite"), t.0.pl[1].library.len()), (1, 3));
}
#[test]
fn shadowspear_strips_hexproof() {
    let mut t = a(1);
    let e = t.put(0, "Shadowspear", 1);
    let d = t.put(1, DRAGON, 1);
    wear(&mut t, 1, "Swiftfoot Boots", d);
    assert!(at(&t, d).kw & HEXPROOF != 0);
    t.0.act(0, Action::Ability(e, 0, 0));
    t.0.refresh();
    assert!(at(&t, d).kw & HEXPROOF == 0 && at(&t, d).kw & HASTE != 0);
    t.0.end_turn();
    t.0.refresh();
    assert!(at(&t, d).kw & HEXPROOF != 0);
}

// ---- mana
#[test]
fn arena_of_glory_exerts_for_haste() {
    // {3}{R} for Alexios with three lands besides the Arena: the {R} for its second ability makes {R}{R}
    let mut t = a(3);
    let l = t.put(0, "Arena of Glory", 1);
    t.0.pl[0].cmd_zone = true;
    let x = Action::Cast(From::Cmd, 0);
    assert!(t.0.legal(0, x));
    t.0.act(0, x);
    let m = t.0.bf.iter().find(|m| m.card == t.c(ALEXIOS)).unwrap();
    assert!(m.kw & HASTE != 0 && at(&t, l).exerted);
    begin(&mut t, 0);
    assert!(at(&t, l).tapped);
}
#[test]
fn generator_servant_and_the_spirit_guide() {
    let mut t = a(2);
    let s = t.put(0, "Generator Servant", 1);
    t.0.act(0, Action::Cast(From::Cmd, 0));
    let m = t.0.bf.iter().find(|m| m.card == t.c(ALEXIOS)).unwrap();
    assert!(m.kw & HASTE != 0 && t.0.idx(s).is_none());
    let mut t = a(1);
    t.hand(0, "Generator Servant");
    t.hand(0, "Simian Spirit Guide");
    let x = t.0.actions(0, false).into_iter().find(|x| matches!(x, Action::HandAbility(1, ..))).expect("no mana from the hand");
    t.0.act(0, x);
    assert_eq!((t.0.pl[0].pool[3], t.0.pl[0].gone.len(), t.0.pl[0].gy.len()), (1, 1, 0));
    t.cast(0);
}
#[test]
fn valakut_needs_five_other_mountains() {
    for (n, hurt) in [(4, 0), (5, 3)] {
        let mut t = a(n);
        t.put(0, "Valakut, the Molten Pinnacle", 1);
        let c = t.c("Mountain");
        t.0.enter(c, 0, 0, 0, false, false, None);
        t.0.settle();
        assert_eq!((1..4).map(|p| 40 - t.life(p)).sum::<i32>(), hurt);
    }
}
#[test]
fn mana_never_eats_what_the_play_needs() {
    // the only artifact is a Treasure: it is the sacrifice, not the mana
    let mut t = a(1);
    t.put(0, "Treasure", 1);
    t.hand(0, "Demand Answers");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    t.put(0, "Mountain", 1);
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    // Generator Servant can't pay for equipping itself
    let mut t = a(1);
    let s = t.put(0, "Generator Servant", 1);
    let e = t.put(0, "Rogue's Gloves", 1);
    assert!(!t.0.legal(0, Action::Equip(e, s)));
    t.put(0, "Mountain", 1);
    t.0.act(0, Action::Equip(e, s));
    assert_eq!(at(&t, e).attached, s);
}
#[test]
fn a_borrowed_creature_goes_back_to_who_had_it() {
    let mut t = a(5);
    let d = t.put(1, DRAGON, 1);
    let i = t.0.idx(d).unwrap();
    t.0.take_control(i, 2);
    t.hand(0, "Song-Mad Treachery");
    t.cast(0);
    assert_eq!(at(&t, d).ctrl, 0);
    t.0.end_turn();
    assert_eq!((at(&t, d).ctrl, at(&t, d).stolen), (2, true));
}
#[test]
fn smoke_and_meekstone_with_an_extra_beginning_phase() {
    let mut t = a(0);
    t.put(0, "Smoke", 1);
    let (d, g) = (t.put(0, DRAGON, 1), t.put(0, SERVO, 1));
    for x in [d, g] { change(&mut t, x, |m| m.tapped = true) }
    assert_eq!(t.0.held_down(0), vec![g]);
    t.put(0, "Meekstone", 1);
    assert_eq!(t.0.held_down(0), vec![d]);
}

// ---- the kill
fn board(t: &mut T, n: usize) { for p in 1..4 { t.put(p, SERVO, n); } }
#[test]
fn repercussion_with_blasphemous_act_kills_the_table() {
    // {1}{R}{R} and then {R} for eight creatures or more
    let mut t = a(4);
    board(&mut t, 4);
    t.hand(0, "Blasphemous Act");
    let k = combo(&t);
    assert!(!t.0.combo_ready(0, k));
    t.hand(0, "Repercussion");
    assert!(t.0.combo_ready(0, k));
    t.0.main_phase();
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn the_kill_needs_all_its_mana() {
    let mut t = a(3);
    board(&mut t, 4);
    t.hand(0, "Blasphemous Act");
    t.hand(0, "Repercussion");
    let k = combo(&t);
    assert!(!t.0.combo_ready(0, k));
    // Repercussion is there already: one mana is enough
    t.0.pl[0].hand.pop();
    t.put(0, "Repercussion", 1);
    assert!(t.0.combo_ready(0, k));
}
#[test]
fn its_own_creatures_hurt_last() {
    let mut t = a(1);
    board(&mut t, 4);
    t.put(0, SERVO, 4);
    t.put(0, "Repercussion", 1);
    t.0.pl[0].life = 30;
    t.hand(0, "Blasphemous Act");
    t.cast(0);
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn an_answer_to_the_kill() {
    // a counterspell on Blasphemous Act
    let mut t = a(4);
    board(&mut t, 4);
    t.hand(0, "Blasphemous Act");
    t.hand(0, "Repercussion");
    t.put(2, "Island", 3);
    t.hand(2, "Counterspell");
    let k = combo(&t);
    t.0.act(0, Action::Combo(k));
    assert!(!t.0.over && t.n(1, SERVO) + (t.0.pl[0].hand.len()) >= 4, "not answered");
    // Repercussion destroyed in response: only the creatures die
    let mut t = a(4);
    board(&mut t, 4);
    t.hand(0, "Blasphemous Act");
    t.hand(0, "Repercussion");
    t.put(2, "Plains", 3);
    t.hand(2, "Invoke the Divine");
    t.0.act(0, Action::Combo(k));
    assert!(!t.0.over);
    assert_eq!((t.n(0, "Repercussion"), t.n(1, SERVO), t.life(1)), (0, 0, 40));
    // creature removal is no answer to an enchantment
    let mut t = a(4);
    board(&mut t, 4);
    t.hand(0, "Blasphemous Act");
    t.hand(0, "Repercussion");
    t.put(2, "Swamp", 2);
    t.hand(2, "Go for the Throat");
    t.0.act(0, Action::Combo(k));
    assert!(t.0.over && t.0.pl[0].alive);
}

#[test]
fn alexios_pods_are_sound() {
    conserved(["alexios", "giada", "satya", "lathliss"], 0..30);
    conserved(["alexios", "sai", "gisa", "alexios"], 50..70);
    conserved(["alexios", "borg", "hermes", "gornog"], 90..110);
}
#[test]
fn a_small_blocker_does_not_stop_a_trampler() {
    // 1 of 6 damage at 40 life is no reason to lose Kediss
    let mut t = T::of("alexios");
    let k = t.put(0, "Kediss, Emberclaw Familiar", 1);
    let a = t.put(1, "Leyline Tyrant", 1);
    let i = t.0.idx(a).unwrap();
    (t.0.bf[i].lost, t.0.bf[i].kw) = (FLYING, TRAMPLE);
    t.0.bf[i].p = 14;
    t.0.active = 1;
    let mut v = vec![(a, 0, vec![])];
    t.0.choose_blocks(0, &mut v);
    assert!(!v[0].2.contains(&k));
}
#[test]
fn the_last_of_21_commander_damage_is_deadly() {
    // 40 life, but 17 already taken from Alexios
    let mut t = T::of("alexios");
    let a = t.put(0, "Alexios, Deimos of Kosmos", 1);
    let b = t.put(1, "Goblin Wardriver", 1);
    t.0.pl[1].cmd_dmg[0] = 17;
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].kw &= !TRAMPLE;
    let mut v = vec![(a, 1, vec![])];
    t.0.choose_blocks(1, &mut v);
    assert_eq!(v[0].2, vec![b]);
}
