//! Cards of borg.
use super::*;

fn t() -> T {
    let mut t = T::of("borg");
    t.0.pl[0].hand.clear();
    t
}
fn kw(t: &T, id: u32) -> u64 {
    t.0.bf[t.0.idx(id).unwrap()].kw
}
fn charge(t: &T, id: u32) -> i32 {
    t.0.bf[t.0.idx(id).unwrap()].charge
}
fn act(t: &mut T, id: u32, k: u8, x: i32) {
    let a = Action::Ability(id, k, x);
    assert!(t.0.legal(0, a), "not usable");
    t.0.act(0, a);
}
fn hand(t: &T, p: usize) -> usize {
    t.0.pl[p].hand.len()
}
fn cost(t: &T, n: &str) -> i32 {
    t.0.spell_cost(0, t.c(n), From::Hand(0), 0).mv()
}
fn find(t: &T, n: &str) -> u32 {
    t.0.bf.iter().find(|m| m.card == t.c(n)).unwrap_or_else(|| panic!("{n} isn't there")).id
}
fn pays(t: &T, c: &str, spell: Option<&str>) -> bool {
    let v = spell.map(|s| t.0.card_view(t.c(s), 0));
    t.0.can_pay(0, &c.to_string().try_into().unwrap(), v.as_ref(), 0)
}
/// Library of p: these cards, the last on top.
fn library(t: &mut T, p: usize, l: &[&str]) {
    t.0.pl[p].library = l.iter().map(|n| t.c(n)).collect();
}
/// The pilot plays player 0's turn from the first main phase, without its end.
fn turn(t: &mut T) {
    t.0.main_phase();
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    t.0.phase = Phase::Main2;
    t.0.main_phase();
}

#[test]
fn borg_games_are_sound() {
    conserved(["borg", "giada", "ghalta", "lathliss"], 300..330);
    conserved(["borg", "gisa", "sai", "borg"], 400..420);
}

// ---- assimilate
#[test]
fn the_queen_assimilates_from_the_library() {
    let mut t = t();
    for p in 1..4 { library(&mut t, p, &["Mountain", "Scourge of Valkas", "Mountain", "Lightning Bolt"]) }
    t.put(0, "Command Tower", 7);
    t.0.act(0, Action::Cast(From::Cmd, 0));
    let s = find(&t, "Scourge of Valkas"); // 4/4, a counter, the Queen's +2/+2
    let m = &t.0.bf[t.0.idx(s).unwrap()];
    assert_eq!((m.ctrl, m.counters, t.pt(s)), (0, 1, (7, 7)));
    assert_ne!((m.types & ARTIFACT, m.owner), (0, 0));
    // a Borg and no Dragon any more
    let f = |s: &str| Filter::try_from(s.to_string()).unwrap();
    assert_eq!((t.0.count(&f("Borg you"), 0, 0), t.0.count(&f("Dragon"), 0, 0)), (2, 0));
    // the skipped cards are at the bottom
    let o = m.owner as usize;
    assert_eq!((t.0.pl[o].library.len(), t.0.pl[o].library[2]), (3, t.c("Mountain")));
    // it dies: its owner's graveyard
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].dmg = 7;
    t.0.settle();
    assert_eq!((t.0.pl[o].gy.clone(), t.0.pl[0].gy.len()), (vec![t.c("Scourge of Valkas")], 0));
}
#[test]
fn an_assimilated_artifact_triggers_conquest_mission() {
    let mut t = t();
    let c = t.put(0, "Conquest Mission", 1);
    for p in 1..4 { library(&mut t, p, &["Mountain", "Scourge of Valkas"]) }
    t.put(0, "Command Tower", 5);
    t.hand(0, "Gift of Perfection");
    t.cast(0);
    assert_eq!((t.n(0, "Scourge of Valkas"), t.n(0, "Borg"), charge(&t, c)), (1, 1, 1));
    // the creature cards not taken went to the bottom
    assert_eq!(t.0.pl[1..].iter().map(|q| q.library.len()).sum::<usize>(), 5);
    let i = t.0.idx(c).unwrap();
    t.0.bf[i].charge = 5;
    t.0.enter(t.c("Skullclamp"), 0, 0, 0, false, false, None);
    t.0.settle();
    assert_eq!(t.n(0, "Borg"), 3); // the sixth counter: two
}
#[test]
fn assimilate_the_wounded_takes_only_what_fell_this_turn() {
    let mut t = t();
    t.0.pl[1].gy = vec![t.c("Scourge of Valkas")];
    t.put(1, "Dragonmaster Outcast", 1);
    t.put(2, "Terror of Mount Velus", 1);
    t.put(0, "Command Tower", 6);
    t.hand(0, "Toxic Deluge");
    t.cast(5);
    assert_eq!(t.life(0), 35);
    t.hand(0, "Assimilate the Wounded");
    t.cast(0);
    assert_eq!((t.n(0, "Dragonmaster Outcast"), t.n(0, "Terror of Mount Velus"), t.n(0, "Scourge of Valkas")), (1, 1, 0));
    assert_eq!(t.0.pl[1].gy, vec![t.c("Scourge of Valkas")]);
}
#[test]
fn the_assessor_brings_back_what_it_exiled() {
    let mut t = t();
    t.0.pl[2].gy = vec![t.c("Scourge of Valkas"), t.c("Lightning Bolt")];
    t.put(0, "Command Tower", 5);
    t.hand(0, "Assimilation Assessor");
    t.cast(0);
    assert!(t.0.pl[2].gy.is_empty());
    let a = find(&t, "Assimilation Assessor");
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].sick = false;
    t.hit(&[(a, 1)]);
    assert_eq!((t.n(0, "Scourge of Valkas"), t.life(1)), (1, 35));
    assert_eq!(t.0.bf[t.0.idx(a).unwrap()].kept, vec![(t.c("Lightning Bolt"), 2)]);
}
#[test]
fn the_best_of_both_worlds() {
    let mut t = t();
    t.put(1, "Lathliss, Dragon Queen", 1);
    t.put(1, "Swiftfoot Boots", 1);
    let b = t.put(0, "Borg", 1);
    t.put(0, "Command Tower", 6);
    t.hand(0, "The Best of Both Worlds");
    // no read ahead
    assert_eq!(t.0.actions(0, false).iter().filter(|a| matches!(a, Action::Cast(From::Hand(0), _))).count(), 1);
    t.cast(1);
    let l = find(&t, "Lathliss, Dragon Queen");
    assert_eq!((t.0.bf[t.0.idx(l).unwrap()].ctrl, t.pt(l)), (0, (7, 7)));
    for p in 0..4 { library(&mut t, p, &["Island"; 9]) }
    t.0.pl[0].hand.clear();
    t.0.active = 0;
    t.0.begin_turn();
    assert_eq!((t.pt(b), t.pt(l)), ((3, 3), (9, 9)));
    // its owner's commander damage, not ours
    t.hit(&[(l, 2)]);
    assert_eq!((t.0.pl[2].cmd_dmg[1], t.0.pl[2].cmd_dmg[0]), (9, 0));
    t.0.begin_turn();
    assert_eq!((t.n(0, "Lathliss, Dragon Queen"), t.n(1, "Lathliss, Dragon Queen"), t.n(0, "The Best of Both Worlds")), (0, 1, 0));
    let l = find(&t, "Lathliss, Dragon Queen");
    assert_eq!((t.pt(l), t.0.bf[t.0.idx(l).unwrap()].borg), ((6, 6), false));
}
#[test]
fn a_stolen_creature_goes_back_when_the_thief_is_out() {
    let mut t = t();
    let d = t.put(1, "Terror of Mount Velus", 1);
    t.put(0, "Command Tower", 6);
    t.hand(0, "The Best of Both Worlds");
    t.cast(1);
    t.0.pl[0].life = 0;
    t.0.settle();
    assert_eq!(t.0.bf[t.0.idx(d).unwrap()].ctrl, 1);
}

// ---- station and charge counters
#[test]
fn station_makes_a_creature_at_the_threshold() {
    let mut t = t();
    let c = t.put(0, "Class-4 Tactical Cube", 1);
    let a = t.put(0, "Assimilation Assessor", 1); // power 5
    let b = t.put(0, "Borg", 2);
    let k = 0;
    act(&mut t, c, k, a as i32);
    assert!(!t.0.legal(0, Action::Ability(c, k, a as i32)), "it is tapped");
    assert_eq!((charge(&t, c), t.0.bf[t.0.idx(c).unwrap()].types & CREATURE, t.pt(b)), (5, 0, (1, 1)));
    act(&mut t, c, k, b as i32);
    assert_eq!(charge(&t, c), 6);
    let b2 = t.put(0, "Command Subadjunct", 1);
    // even a summoning-sick one
    let i = t.0.idx(b2).unwrap();
    t.0.bf[i].sick = true;
    act(&mut t, c, k, b2 as i32);
    // 8 counters: 4/4 flier, and +1/+1 for itself too
    assert_eq!((t.pt(c), kw(&t, c) & FLYING, t.pt(b), charge(&t, c)), ((5, 5), FLYING, (2, 2), 8));
    assert!(t.0.can_attack(&t.0.bf[t.0.idx(c).unwrap()]));
}
#[test]
fn scout_sphere_vessel_and_hub() {
    let mut t = t();
    let s = t.put(0, "Borg Scout Sphere", 1);
    let v = t.put(0, "Type-03 Borg Vessel", 1);
    let h = t.put(0, "Transwarp Hub", 1);
    let b = t.put(0, "Borg", 1);
    let set = |t: &mut T, id: u32, n: i32| { let i = t.0.idx(id).unwrap(); t.0.bf[i].charge = n; t.0.refresh() };
    assert_eq!(cost(&t, "Mind Stone"), 1);
    set(&mut t, s, 5);
    assert_eq!(kw(&t, b) & FLYING, 0);
    set(&mut t, s, 6);
    assert_eq!((kw(&t, b) & FLYING, kw(&t, s) & FLYING, t.pt(s)), (FLYING, FLYING, (5, 5)));
    t.put(0, "Island", 1);
    t.hand(0, "Mind Stone");
    set(&mut t, v, 7);
    t.cast(0);
    assert_eq!(t.n(0, "Borg"), 2);
    assert!(!t.0.legal(0, Action::Ability(h, 0, 0)));
    set(&mut t, h, 3);
    act(&mut t, h, 0, 0);
    assert_eq!(t.0.bf[t.0.idx(h).unwrap()].types & CREATURE, 0);
    assert_eq!(t.0.bf.iter().filter(|m| m.kw & UNBLOCKABLE != 0).count(), 1);
}
#[test]
fn transwarp_hub_mills_and_takes_artifacts() {
    let mut t = t();
    library(&mut t, 0, &["Plains", "Skullclamp", "Sol Ring", "Island", "Hugh, First of Many", "Disallow"]);
    t.put(0, "Command Tower", 3);
    t.hand(0, "Transwarp Hub");
    t.cast(0);
    assert_eq!((hand(&t, 0), t.0.pl[0].gy.len(), t.0.pl[0].library.len()), (2, 3, 1));
    assert!(t.0.pl[0].hand.contains(&t.c("Hugh, First of Many")));
}
#[test]
fn optimization_annex_adds_one_each_time() {
    let mut t = t();
    t.put(0, "Optimization Annex", 1);
    t.put(0, "Command Tower", 6);
    t.hand(0, "Astral Cornucopia");
    t.cast(2);
    let a = find(&t, "Astral Cornucopia");
    assert_eq!(charge(&t, a), 3);
    // three mana of one colour, not of two
    assert!(pays(&t, "{B}{B}{B}", None) && pays(&t, "{2}{W}", None));
    assert!(!pays(&t, "{W}{U}", None) && !pays(&t, "{4}", None));
    let c = t.put(0, "Class-4 Tactical Cube", 1);
    let b = t.put(0, "Borg", 1);
    act(&mut t, c, 0, b as i32);
    assert_eq!(charge(&t, c), 2);
    let m = t.put(0, "Conquest Mission", 1); // no artifact, no charge counter
    t.0.enter(t.c("Skullclamp"), 0, 0, 0, false, false, None);
    t.0.settle();
    assert_eq!(charge(&t, m), 1);
}
#[test]
fn everflowing_chalice_multikicked() {
    let mut t = t();
    t.put(0, "Swamp", 5);
    t.hand(0, "Everflowing Chalice");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 3)));
    t.cast(2);
    assert_eq!((charge(&t, find(&t, "Everflowing Chalice")), t.untapped(0)), (2, 2));
    assert_eq!(t.0.def(t.c("Everflowing Chalice")).mv, 0);
    assert!(pays(&t, "{2}{B}", None) && !pays(&t, "{1}{B}{B}", None));
    // Forsaken Monument: one more for each tap
    t.put(0, "Forsaken Monument", 1);
    assert!(pays(&t, "{3}{B}", None) && !pays(&t, "{4}{B}", None));
}
#[test]
fn queens_diamond_pays_for_the_commander_only() {
    let mut t = t();
    let d = t.put(0, "Queen's Diamond", 1);
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].charge = 5;
    t.put(0, "Arcane Sanctum", 2);
    assert!(!pays(&t, "{3}", Some("Mind Stone")));
    // {4}{W}{U}{B}: two colours from the lands, the rest from the Diamond
    assert!(t.0.legal(0, Action::Cast(From::Cmd, 0)));
    t.0.bf[i].charge = 8;
    t.0.refresh();
    assert_eq!((t.pt(d), kw(&t, d) & (FLYING | VIGILANCE | HASTE)), ((5, 5), FLYING | VIGILANCE | HASTE));
}
#[test]
fn seven_discards_a_spell_for_two_counters() {
    let mut t = t();
    let s = t.put(0, "Seven of Nine, Tertiary Adjunct", 1);
    let c = t.put(0, "Everflowing Chalice", 1);
    library(&mut t, 0, &["Disallow", "Disallow"]);
    act(&mut t, s, 0, 0);
    assert_eq!((hand(&t, 0), t.0.pl[0].gy.len(), charge(&t, c)), (0, 1, 3));
}
#[test]
fn reconnaissance_partition_removes_any_counter() {
    let mut t = t();
    library(&mut t, 0, &["Disallow", "Disallow", "Disallow", "Disallow"]);
    let r = t.put(0, "Reconnaissance Partition", 1);
    assert_eq!(charge(&t, r), 2);
    let i = t.0.idx(r).unwrap();
    t.0.bf[i].counters = 1;
    for k in 0..3 {
        let i = t.0.idx(r).unwrap();
        t.0.bf[i].tapped = false;
        act(&mut t, r, 0, 0);
        assert_eq!(hand(&t, 0), k + 1); // no basic land left to find
    }
    assert_eq!((charge(&t, r), t.pt(r)), (0, (3, 3)));
    let i = t.0.idx(r).unwrap();
    t.0.bf[i].tapped = false;
    assert!(!t.0.legal(0, Action::Ability(r, 0, 0)));
}
#[test]
fn maturation_chamber_and_door_of_destinies() {
    let mut t = t();
    let m = t.put(0, "Maturation Chamber", 1);
    let d = t.put(0, "Door of Destinies", 1);
    let b = t.put(0, "Borg", 1);
    t.put(0, "Command Tower", 7);
    t.hand(0, "Command Subadjunct");
    t.cast(0);
    t.hand(0, "Mind Stone"); // no Borg
    t.cast(0);
    assert_eq!((charge(&t, m), charge(&t, d), t.pt(b)), (2, 1, (2, 2)));
    act(&mut t, m, 0, 0);
    assert_eq!((t.n(0, "Borg"), charge(&t, m)), (3, 2));
}
#[test]
fn the_pilot_stations_instead_of_a_feeble_attack() {
    // two more counters make the Cube a 5/5 flier with +1/+1 for all
    let mut t = t();
    let c = t.put(0, "Class-4 Tactical Cube", 1);
    let i = t.0.idx(c).unwrap();
    t.0.bf[i].charge = 5;
    let s = t.put(0, "Command Subadjunct", 1);
    turn(&mut t);
    assert_eq!(charge(&t, c), 7);
    assert!(t.0.bf[t.0.idx(s).unwrap()].tapped);
    // ready before combat, so it attacked at once
    assert!(t.0.pl[1..].iter().any(|q| q.life <= 35));
    // a kill is worth more than counters, or than the creature's own {T} ability
    let mut t = self::t();
    let c = t.put(0, "Class-4 Tactical Cube", 1);
    let r = t.put(0, "Reconnaissance Partition", 1);
    t.put(0, "Island", 6);
    t.put(1, "Mountain", 6);
    let d = t.put(1, "Terror of Mount Velus", 1);
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].tapped = true;
    t.0.pl[1].life = 3;
    turn(&mut t);
    assert_eq!((charge(&t, c), charge(&t, r), t.0.pl[1].alive), (0, 2, false));
}

// ---- artifact creatures with abilities from others
#[test]
fn combat_damage_abilities_for_every_artifact_creature() {
    let mut t = t();
    let l = t.put(0, "Locutus of Borg", 1);
    let n = t.put(0, "Supplementation Node", 1);
    t.put(0, "Co-Option Adjutant", 1);
    t.put(0, "Hive Mind Coprocessor", 1);
    let p = t.put(1, "Dragonmaster Outcast", 1);
    let _ = p;
    library(&mut t, 0, &["Disallow"; 9]);
    let o = t.0.enter(t.c("Dragonmaster Outcast"), 0, 0, 0, false, false, None); // no artifact
    let i = t.0.idx(o).unwrap();
    t.0.bf[i].sick = false;
    t.hit(&[(l, 2), (n, 2), (o, 2)]);
    // 3 + 2 + 1 damage, 3 from Locutus' lifelink, 1 life paid for each of two cards
    assert_eq!((t.life(2), t.life(0)), (34, 41));
    assert_eq!((t.n(0, "Borg"), hand(&t, 0)), (2, 4));
    assert_eq!((t.pt(l), t.pt(n), t.pt(o)), ((4, 4), (3, 3), (1, 1)));
}
#[test]
fn jurati_copies_an_artifact_token() {
    let mut t = t();
    let j = t.put(0, "Jurati, Cordial Queen", 1);
    let b = t.put(0, "Borg", 1);
    let v = t.put(0, "Type-03 Borg Vessel", 1);
    t.0.copy_token(v, 0, 1, false, None, None);
    t.0.drop_triggers();
    t.hit(&[(j, 1), (b, 2)]);
    // one for each player hit, of the better token: the copy of the Vessel
    assert_eq!((t.n(0, "Type-03 Borg Vessel"), t.n(0, "Borg")), (4, 1));
}
#[test]
fn integrant_shrinks_blockers() {
    let mut t = t();
    t.put(0, "Extraction Integrant", 1);
    let n = t.put(0, "Reconnaissance Partition", 1);
    assert_ne!(kw(&t, n) & MENACE, 0);
    let o = t.put(1, "Dragonmaster Outcast", 1);
    let d = t.put(1, "Terror of Mount Velus", 1);
    t.0.pl[1].life = 3; // it has to block, with two
    t.hit(&[(n, 1)]);
    assert_eq!((t.life(1), t.n(1, "Dragonmaster Outcast"), t.pt(d)), (3, 0, (4, 4)));
    let _ = o;
}
#[test]
fn one_gives_ward_and_the_rest() {
    let mut t = T::of("borg");
    let k = t.put(1, "One, Borg Evolved", 1);
    let b = t.put(1, "Borg", 1);
    assert_eq!(kw(&t, b), FLYING | DOUBLE | VIGILANCE | MENACE | LIFELINK);
    let (i, j) = (t.0.idx(k).unwrap(), t.0.idx(b).unwrap());
    assert!(!t.0.targetable(i, 0) && !t.0.targetable(j, 0));
    t.put(0, "Command Tower", 4);
    t.0.pl[0].hand.clear();
    t.hand(0, "Anguished Unmaking");
    t.cast(0); // {1}{W}{B}, one land left: the ward can't be paid
    assert_eq!((t.n(1, "One, Borg Evolved"), t.n(1, "Borg")), (1, 1));
    t.put(0, "Command Tower", 4);
    t.hand(0, "Anguished Unmaking");
    t.cast(0);
    assert_eq!((t.n(1, "One, Borg Evolved"), t.untapped(0)), (0, 0));
}
#[test]
fn ambulatory_reactor_lends_mana_for_artifacts() {
    let mut t = t();
    let r = t.put(0, "Ambulatory Reactor", 1);
    t.put(0, "Borg", 2);
    assert!(pays(&t, "{3}", Some("Mind Stone")) && !pays(&t, "{4}", Some("Mind Stone")));
    assert!(!pays(&t, "{1}", Some("Thoughtcast")) && !pays(&t, "{1}", None));
    let s = t.put(0, "Skullclamp", 1);
    t.0.act(0, Action::Equip(s, r)); // an ability of an artifact
    assert_eq!((t.pt(r), t.untapped(0)), ((3, 4), 3));
    let i = t.0.idx(r).unwrap();
    t.0.bf[i].sick = true;
    for m in &mut t.0.bf { m.tapped = false }
    assert!(!pays(&t, "{3}", Some("Mind Stone")), "a summoning-sick creature can't tap for mana");
}
#[test]
fn korok_counts_the_players_attacked() {
    let mut t = t();
    let k = t.put(0, "Korok, Liberated Rage", 1);
    let b = t.put(0, "Borg", 1);
    let h = t.put(0, "Reclamation Specialist", 1);
    t.hit(&[(k, 1), (b, 2)]);
    assert_eq!((t.life(1), t.life(2), t.pt(h)), (36, 37, (4, 4)));
}

// ---- costs
#[test]
fn hugh_replicates_artifact_spells() {
    let mut t = t();
    t.put(0, "Hugh, First of Many", 1);
    let c = t.put(0, "Conquest Mission", 1);
    t.put(0, "Command Tower", 11);
    t.hand(0, "Assimilation Assessor");
    t.cast(0); // 5, and twice {2}{U}
    assert_eq!((t.n(0, "Assimilation Assessor"), t.0.bf.iter().filter(|m| m.card == t.c("Command Tower") && !m.tapped).count()), (3, 0));
    assert_eq!(t.0.bf.iter().filter(|m| m.copy).count(), 2);
    assert_eq!(charge(&t, c), 1); // the copies are tokens
    // paid for together: one blue source for each, though either could make the generic mana
    let mut t = self::t();
    t.put(0, "Swamp", 4);
    t.put(0, "Island", 2);
    t.put(0, "Hugh, First of Many", 1);
    t.hand(0, "Mind Stone");
    let k = t.0.pick_replicas(0, &"{2}{U}".to_string().try_into().unwrap(), t.c("Mind Stone"), 0);
    assert_eq!(k, 2);
    t.0.replicate(0, &"{2}{U}".to_string().try_into().unwrap(), 2, t.c("Mind Stone"), 0);
    assert_eq!(t.n(0, "Mind Stone"), 2);
    // a copy has the same X
    let mut t = self::t();
    t.put(0, "Hugh, First of Many", 1);
    t.put(0, "Command Tower", 9);
    t.hand(0, "Astral Cornucopia");
    t.cast(2);
    let n: Vec<i32> = t.0.bf.iter().filter(|m| m.card == t.c("Astral Cornucopia")).map(|m| m.charge).collect();
    assert_eq!(n, vec![2, 2]);
}
#[test]
fn vox_gives_the_next_spells_undaunted() {
    let mut t = t();
    t.put(0, "Command Tower", 12);
    t.hand(0, "Võx, Child of the Collective");
    t.cast(0);
    assert_eq!((cost(&t, "Ambulatory Reactor"), cost(&t, "Class-4 Tactical Cube"), cost(&t, "Mind Stone")), (1, 1, 2));
    t.hand(0, "Ambulatory Reactor");
    t.cast(0);
    // the next one only; the Spacecraft is still to come
    assert_eq!((cost(&t, "Ambulatory Reactor"), cost(&t, "Class-4 Tactical Cube")), (4, 1));
    t.0.pl[3].alive = false;
    assert_eq!(cost(&t, "Class-4 Tactical Cube"), 2);
    t.0.pl[3].alive = true;
    library(&mut t, 0, &["Island"; 9]);
    t.0.begin_turn(); // our next turn's first main phase
    assert_eq!((cost(&t, "Ambulatory Reactor"), cost(&t, "Class-4 Tactical Cube")), (1, 1));
}
#[test]
fn bitter_triumph_takes_a_card_or_three_life() {
    let mut t = t();
    t.put(1, "Terror of Mount Velus", 1);
    t.put(0, "Swamp", 2);
    t.hand(0, "Bitter Triumph");
    t.cast(0);
    assert_eq!((t.n(1, "Terror of Mount Velus"), t.life(0)), (0, 37));
    t.put(1, "Terror of Mount Velus", 1);
    t.put(0, "Swamp", 2);
    t.0.pl[0].life = 3;
    t.hand(0, "Bitter Triumph");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.hand(0, "Disallow");
    t.cast(0);
    assert_eq!((t.life(0), hand(&t, 0)), (3, 0));
}
#[test]
fn toxic_deluge_pays_x_life() {
    let mut t = t();
    t.put(0, "Swamp", 3);
    let b = t.put(0, "Ambulatory Reactor", 1); // 2/5
    t.put(1, "Dragonmaster Outcast", 1); // 1/1
    t.put(2, "Hulking Raptor", 1); // 5/3
    t.hand(0, "Toxic Deluge");
    let mut xs: Vec<i32> = t.0.actions(0, false).iter().filter_map(|a| if let Action::Cast(From::Hand(0), x) = a { Some(*x) } else { None }).collect();
    xs.sort();
    assert_eq!(xs, vec![1, 3, 5]);
    t.cast(3);
    assert_eq!((t.life(0), t.pt(b), t.n(1, "Dragonmaster Outcast"), t.n(2, "Hulking Raptor")), (37, (-1, 2), 0, 0));
}

// ---- the others
#[test]
fn protection_from_the_blockers_colour() {
    let mut t = t();
    t.put(0, "Command Tower", 3);
    let a = t.put(0, "Assimilation Assessor", 1);
    let d = t.put(1, "Terror of Mount Velus", 1);
    t.hand(0, "Borg Incursion");
    t.cast(0);
    let i = t.0.idx(a).unwrap();
    assert_eq!((t.0.bf[i].tprot, t.n(0, "Borg")), (8, 2)); // red
    let k = t.0.idx(d).unwrap();
    assert!(t.0.can_block(&t.0.bf[k], t.0.bf[i].kw) && !t.0.may_block(&t.0.bf[k], &t.0.bf[i]));
    // red damage is prevented, and it can't be a target
    let v = t.0.view(k);
    t.0.dmg_perm(i, 9, &v);
    assert_eq!(t.0.bf[i].dmg, 0);
    let c = t.0.ctx(1, t.0.card_view(t.c("Lightning Bolt"), 1));
    assert!(t.0.pick_removal_target(&Sel::try_from("creature opp".to_string()).unwrap(), How::Destroy, &c).is_none());
    t.hit(&[(a, 1)]);
    assert_eq!(t.life(1), 35);
    library(&mut t, 0, &["Island"]);
    t.0.end_turn();
    assert_eq!(t.0.bf[t.0.idx(a).unwrap()].tprot, 0);
}
#[test]
fn unwinding_clock_untaps_artifacts_in_every_turn() {
    let mut t = t();
    t.put(0, "Unwinding Clock", 1);
    let s = t.put(0, "Sol Ring", 1);
    let l = t.put(0, "Island", 1);
    for m in &mut t.0.bf { m.tapped = true }
    library(&mut t, 1, &["Mountain"; 3]);
    t.0.active = 1;
    t.0.begin_turn();
    assert_eq!((t.0.bf[t.0.idx(s).unwrap()].tapped, t.0.bf[t.0.idx(l).unwrap()].tapped), (false, true));
}
#[test]
fn skullclamp_draws_two() {
    let mut t = t();
    let b = t.put(0, "Borg", 1);
    let s = t.put(0, "Skullclamp", 1);
    t.put(0, "Island", 1);
    t.0.act(0, Action::Equip(s, b));
    assert_eq!((t.n(0, "Borg"), hand(&t, 0)), (0, 2));
}
#[test]
fn join_the_collective_counts_nonartifacts() {
    let mut t = t();
    t.put(0, "Command Tower", 7);
    let q = t.put(0, "Hugh, First of Many", 1);
    t.put(0, "Darksteel Plate", 1);
    t.put(1, "Dragonmaster Outcast", 2);
    t.put(2, "Seraph of the Sword", 1);
    t.put(2, "Borg", 1);
    let p = find(&t, "Darksteel Plate");
    let i = t.0.idx(p).unwrap();
    t.0.bf[i].attached = q;
    t.0.refresh();
    t.hand(0, "Join the Collective");
    t.cast(0);
    assert_eq!((t.n(0, "Hugh, First of Many"), t.n(0, "Borg"), t.n(2, "Borg")), (1, 3, 0));
}
#[test]
fn battle_of_wolf_359_spares_artifacts() {
    let mut t = t();
    t.put(0, "Command Tower", 5);
    let b = t.put(0, "Borg", 3);
    t.put(1, "Hulking Raptor", 1); // 5/3
    let d = t.put(1, "Lathliss, Dragon Queen", 1);
    t.hand(0, "Battle of Wolf 359");
    t.cast(0);
    assert_eq!((t.n(1, "Hulking Raptor"), t.pt(d), t.pt(b)), (0, (3, 3), (1, 1)));
}
#[test]
fn shore_leave_planet_copies_a_creature() {
    let mut t = t();
    let s = t.put(0, "Shore Leave Planet", 1);
    let q = t.put(0, "The Borg Queen", 1);
    t.put(0, "Island", 4);
    assert!(!t.0.legal(0, Action::Ability(s, 0, 0)), "it doesn't pay with itself");
    t.put(0, "Island", 1);
    for p in 1..4 { library(&mut t, p, &["Mountain"; 3]) }
    act(&mut t, s, 0, 0);
    // both stay: the copy isn't legendary; each gives +2/+2
    assert_eq!((t.n(0, "The Borg Queen"), t.pt(s), t.pt(q)), (2, (8, 8), (8, 8)));
    assert!(!t.0.is_commander(&t.0.bf[t.0.idx(s).unwrap()]));
    t.hit(&[(s, 1)]);
    assert_eq!((t.life(1), t.0.pl[1].cmd_dmg[0]), (32, 0));
    t.0.end_turn();
    assert_eq!((t.n(0, "Shore Leave Planet"), t.n(0, "The Borg Queen"), t.pt(q)), (1, 1, (6, 6)));
}
#[test]
fn academy_ruins_puts_an_artifact_on_top() {
    let mut t = t();
    let a = t.put(0, "Academy Ruins", 1);
    t.put(0, "Island", 2);
    t.0.pl[0].gy = vec![t.c("Disallow"), t.c("Skullclamp"), t.c("The Immortal Sun")];
    act(&mut t, a, 0, 0);
    // known, so a copy of the game draws it too
    let mut g = t.0.probe();
    g.draw(0, 1);
    assert_eq!(g.pl[0].hand, vec![t.c("The Immortal Sun")]);
    assert_eq!(t.0.pl[0].gy.len(), 2);
}
#[test]
fn locutus_from_hand() {
    let mut t = t();
    t.put(0, "Isolated Chapel", 2);
    t.put(1, "Mire Triton", 1); // 2/2
    t.hand(0, "Locutus, the One Who Speaks");
    assert!(t.0.actions(0, true).contains(&Action::Cycle(0)), "at instant speed too");
    t.0.act(0, Action::Cycle(0));
    assert_eq!((t.n(1, "Mire Triton"), t.life(0), hand(&t, 0), t.0.pl[0].gy.len()), (0, 42, 0, 1));
}
#[test]
fn emergency_regeneration_answers_a_sweeper() {
    let mut t = t();
    t.put(1, "Plains", 2);
    t.put(1, "Assimilation Assessor", 1);
    t.put(1, "Borg", 2);
    t.put(1, "Segovian Angel", 1);
    t.0.pl[1].hand.clear();
    t.hand(1, "Emergency Regeneration");
    t.put(0, "Command Tower", 7);
    t.hand(0, "Join the Collective");
    t.cast(0);
    assert_eq!((t.n(1, "Borg"), t.n(1, "Assimilation Assessor"), t.n(1, "Segovian Angel"), t.n(0, "Borg")), (2, 1, 0, 1));
}
#[test]
fn return_to_dust_and_collective_override() {
    let mut t = t();
    t.put(0, "Command Tower", 4);
    t.put(1, "Sol Ring", 1);
    t.put(2, "Bad Moon", 1);
    t.hand(0, "Return to Dust");
    t.cast(0);
    assert_eq!((t.n(1, "Sol Ring"), t.n(2, "Bad Moon")), (0, 0)); // in the main phase: both
    // both modes with a commander, for each attacking creature
    let mut t = self::t();
    t.put(0, "Command Tower", 4);
    let q = t.put(0, "The Borg Queen", 1);
    let b = t.put(0, "Borg", 1);
    for (id, p) in [(q, 1), (b, 2)] { let i = t.0.idx(id).unwrap(); t.0.bf[i].attacking = Some(p) }
    t.hand(0, "Collective Override");
    t.cast(0);
    assert_eq!((t.n(0, "Borg"), hand(&t, 0)), (3, 2));
}
#[test]
fn small_ones() {
    let mut t = t();
    // Stratagem Emulator: its power, the Queen's bonus included
    let e = t.put(0, "Stratagem Emulator", 1);
    t.put(0, "The Borg Queen", 1);
    let r = t.put(0, "Reclamation Specialist", 1);
    t.put(0, "Island", 1);
    act(&mut t, r, 0, e as i32);
    assert_eq!((t.n(0, "Borg"), hand(&t, 0)), (4, 1));
    // Deliver from Chaos: the mana value in Borg
    t.put(1, "Lathliss, Dragon Queen", 1);
    t.put(0, "Command Tower", 5);
    t.0.pl[0].hand.clear();
    t.hand(0, "Deliver from Chaos");
    t.cast(0);
    assert_eq!((t.n(1, "Lathliss, Dragon Queen"), t.n(0, "Borg")), (0, 10));
    // The Immortal Sun: a second card, cheaper spells, +1/+1
    let mut t = self::t();
    t.put(0, "The Immortal Sun", 1);
    let b = t.put(0, "Borg", 1);
    library(&mut t, 0, &["Island"; 5]);
    t.0.begin_turn();
    assert_eq!((hand(&t, 0), t.pt(b), cost(&t, "Mind Stone")), (2, (2, 2), 1));
    // Dispatch: exile with three artifacts
    t.put(0, "Plains", 1);
    t.put(1, "Lathliss, Dragon Queen", 1);
    t.0.pl[0].hand.clear();
    t.hand(0, "Dispatch");
    t.put(0, "Skullclamp", 1);
    t.cast(0);
    assert_eq!(t.n(1, "Lathliss, Dragon Queen"), 0);
}
#[test]
fn a_filter_land_nobody_can_feed_is_left_alone() {
    let mut t = t();
    t.put(0, "Skycloud Expanse", 1); // {1}, {T}: {W}{U}
    assert!(pays(&t, "{0}", None) && !pays(&t, "{1}", None));
    t.put(0, "Swamp", 1);
    assert!(pays(&t, "{B}", None) && pays(&t, "{W}{U}", None) && !pays(&t, "{B}{U}", None));
    // so a Spacecraft can be stationed with no other mana around
    let mut t = self::t();
    t.put(0, "Skycloud Expanse", 1);
    let h = t.put(0, "Transwarp Hub", 1);
    let b = t.put(0, "Borg", 1);
    act(&mut t, h, 1, b as i32);
    assert_eq!(charge(&t, h), 1);
}
#[test]
fn the_mana_for_collective_override_waits_for_the_attack() {
    // four lands: Conquest Mission first would take the mana; five attackers are five Borg and five cards
    let run = |attackers: usize| {
        let mut t = T::of("borg");
        t.0.pl[0].hand.clear();
        t.0.pl[0].cmd_zone = false;
        t.put(0, "Island", 2);
        t.put(0, "Plains", 2);
        t.put(0, "Thunderbreak Regent", attackers);
        t.hand(0, "Conquest Mission");
        t.hand(0, "Collective Override");
        let c = t.0.actions(0, false).into_iter().find(|a| matches!(a, Action::Cast(From::Hand(0), _))).unwrap();
        t.0.kept_for_attack(0, c)
    };
    assert_eq!([0, 1, 5].map(run), [false, false, true]);
}
