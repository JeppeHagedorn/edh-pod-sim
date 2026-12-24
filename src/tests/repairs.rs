//! Faults that a second reading of Alena's, Kastral's and Xyris's decks found.
use super::*;

const MORAUG: &str = "Moraug, Fury of Akoum";
const CHARGER: &str = "Hellkite Charger";
const ALENA: &str = "Alena, Kessig Trapper";
const GIGA: &str = "Gigantosaurus";

fn of(deck: &str) -> T {
    let mut t = T::of(deck);
    (t.0.pl[0].cmd_zone, t.0.pl[0].partner_zone) = (false, false);
    t.0.log = Some(vec![]);
    t
}
fn said(t: &T, what: &str) -> usize { t.0.log.as_ref().unwrap().iter().filter(|l| l.contains(what)).count() }
fn lives(t: &mut T, n: i32) { for q in 1..4 { t.0.pl[q].life = n } }
fn land(t: &mut T) { let f = t.c("Forest"); t.0.enter(f, 0, 0, 0, false, false, None); }

#[test]
fn moraug_attacks_in_every_combat_he_adds() {
    for n in 1..4 {
        let mut t = of("alena");
        let m = t.put(0, MORAUG, 1);
        lives(&mut t, 100);
        t.0.phase = Phase::Combat;
        t.0.combats(None);
        t.0.phase = Phase::Main2;
        for _ in 0..n { land(&mut t) }
        t.0.settle();
        while t.0.next_phase() { if t.0.phase == Phase::Combat { t.0.combats(None) } }
        assert_eq!(t.0.bf[t.0.idx(m).unwrap()].strikes, n + 1);
    }
}
#[test]
fn a_copy_knows_that_the_next_combat_untaps() {
    let mut t = of("alena");
    let m = t.put(0, MORAUG, 1);
    t.0.phase = Phase::Main2;
    land(&mut t);
    t.0.settle();
    let mut g = t.0.shallow();
    assert_eq!(g.wakes(), 1);
    let i = g.idx(m).unwrap();
    g.bf[i].tapped = true;
    assert!(g.next_phase() && g.phase == Phase::Combat);
    g.combats(None);
    assert_eq!(g.bf[g.idx(m).unwrap()].strikes, 1);
}
#[test]
fn landfall_in_the_upkeep_or_the_end_step_is_no_combat() {
    let mut t = of("alena");
    t.put(0, MORAUG, 1);
    t.0.aside = true;
    land(&mut t);
    t.0.settle();
    assert_eq!((t.0.wakes(), t.0.more.len()), (0, 0));
    t.0.aside = false;
    land(&mut t);
    t.0.settle();
    assert_eq!((t.0.wakes(), t.0.more.len()), (1, 1));
    // a whole turn's beginning and end
    t.0.begin_turn();
    assert!(!t.0.aside);
    t.0.end_turn();
    assert!(t.0.aside);
}
#[test]
fn defense_of_the_heart_with_kodama_adds_no_combat() {
    let mut t = of("alena");
    t.put(0, MORAUG, 1);
    t.put(0, "Defense of the Heart", 1);
    for q in 1..4 { t.put(q, "Dragonlord's Servant", 3); }
    let c = ["Forest", "Forest", "Kodama of the East Tree", "Vigor"].map(|n| t.c(n));
    t.0.pl[0].library = c.to_vec();
    for _ in 0..2 { t.hand(0, "Forest") }
    t.0.active = 0;
    t.0.begin_turn();
    assert_eq!(t.n(0, "Kodama of the East Tree"), 1);
    assert!(t.n(0, "Forest") > 0 && said(&t, "an additional combat") == 0);
}
#[test]
fn traverse_keeps_its_mana_with_moraug() {
    let mut t = of("alena");
    t.put(0, "Forest", 5);
    t.put(0, MORAUG, 1);
    lives(&mut t, 80);
    t.hand(0, "Garruk's Uprising");
    t.hand(0, "Traverse the Outlands");
    t.0.phase = Phase::Main1;
    t.0.finish_turn();
    assert!(said(&t, "cast Traverse the Outlands") == 1, "{:?}", t.0.log);
    assert!(said(&t, "attack") > 4);
}
#[test]
fn mana_of_one_combat_is_gone_in_the_next() {
    for (mountains, more) in [(0, 1), (4, 1), (7, 2)] {
        let mut t = of("alena");
        t.put(0, "Mountain", mountains);
        t.put(0, "Forest", 1);
        let h = t.put(0, CHARGER, 1);
        t.put(0, "Selvala, Heart of the Wilds", 1);
        t.put(0, GIGA, 1);
        lives(&mut t, 200);
        t.hit(&[(h, 1)]);
        assert_eq!(said(&t, "additional combat"), more, "{mountains} Mountains");
        assert_eq!(t.0.pl[0].pool.iter().sum::<i32>(), 0);
    }
}
#[test]
fn kogla_with_haste_wins_instead_of_fighting() {
    for (life, tapped, turn) in [(7, true, 41), (1, false, 41), (7, true, 9)] {
        let mut t = of("alena");
        t.put(0, "Forest", 3);
        t.put(0, "Mountain", 3);
        t.0.turn = turn;
        for q in [2, 3] { t.0.pl[q].alive = false }
        t.0.pl[1].life = life;
        t.put(1, "Dragonlord's Servant", 2);
        if tapped { for m in &mut t.0.bf { if m.ctrl == 1 { m.tapped = true } } }
        t.hand(0, "Kogla and Yidaro");
        t.0.phase = Phase::Main1;
        t.0.finish_turn();
        assert!(t.0.over && t.0.pl[0].alive, "at {life}");
    }
}
#[test]
fn alena_the_charger_and_a_fresh_gearhulk_never_stop() {
    let name = "Hellkite Charger, Alena and Pyrewood Gearhulk: endless combats";
    let mut t = of("alena");
    let k = *t.0.deck(0).combos.iter().find(|&&k| t.0.db.combos[k].name == name).unwrap();
    let ids = [t.put(0, CHARGER, 1), t.put(0, ALENA, 1)];
    assert!(t.0.combo_gain(0, t.c("Pyrewood Gearhulk")) > 2.0);
    let c = t.c("Pyrewood Gearhulk");
    t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.settle();
    assert!(t.0.combo_ready(0, k) && !t.0.actions(0, false).contains(&Action::Combo(k)));
    lives(&mut t, 60);
    let mut next = T(t.0.clone());
    t.hit(&ids.map(|i| (i, 1)));
    assert!(t.0.over && t.0.pl[0].alive);
    // a turn later the Gearhulk is no newcomer
    next.0.turn += 1;
    assert!(!next.0.combo_ready(0, k));
}
#[test]
fn defense_of_the_heart_finds_the_combo() {
    let mut t = of("alena");
    t.put(0, ALENA, 1);
    t.put(0, "Defense of the Heart", 1);
    for q in 1..4 { t.put(q, "Dragonlord's Servant", 3); }
    let c = ["Forest", "Vigor", "Pyrewood Gearhulk", GIGA, "Inferno Titan", CHARGER, "Soul of the Harvest", "Forest"].map(|n| t.c(n));
    t.0.pl[0].library = c.to_vec();
    t.0.active = 0;
    t.0.begin_turn();
    assert_eq!((t.n(0, CHARGER), t.n(0, "Pyrewood Gearhulk")), (1, 1), "{:?}", t.0.log);
    t.0.finish_turn();
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn wild_pair_comes_before_the_creature() {
    let mut t = of("alena");
    t.put(0, "Forest", 7);
    t.put(0, "Mountain", 5);
    let c = ["Forest", "Vigor", "Soul of the Harvest", "Forest"].map(|n| t.c(n));
    t.0.pl[0].library = c.repeat(4);
    t.hand(0, "Wild Pair");
    t.hand(0, "Inferno Titan");
    t.0.phase = Phase::Main1;
    t.0.finish_turn();
    assert!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & CREATURE != 0).count() >= 2, "{:?}", t.0.log);
}
#[test]
fn shriekwood_looks_only_at_declared_attackers() {
    let mut t = of("alena");
    t.put(0, "Forest", 9);
    let att = [t.put(0, "Shriekwood Devourer", 1), t.put(0, "Raph & Mikey, Troublemakers", 1)];
    for m in &mut t.0.bf { if m.types & LAND != 0 { m.tapped = true } }
    let g = t.c(GIGA);
    t.0.pl[0].library = vec![g; 3];
    t.hit(&att.map(|i| (i, 1)));
    assert_eq!(t.n(0, GIGA), 1);
    assert_eq!(t.0.bf.iter().filter(|m| m.types & LAND != 0 && !m.tapped).count(), 7);
}
#[test]
fn realm_seekers_from_the_hand_counts_itself() {
    let mut t = of("alena");
    for q in 0..4 { t.0.pl[q].hand.clear() }
    t.put(0, "Kodama of the East Tree", 1);
    for _ in 0..2 { t.hand(1, "Forest") }
    t.hand(0, "Realm Seekers");
    let v = t.c("Vigor");
    t.0.enter(v, 0, 0, 0, false, false, None);
    t.0.settle();
    let s = t.c("Realm Seekers");
    let id = t.0.bf.iter().find(|m| m.card == s).unwrap().id;
    assert_eq!(t.pt(id), (3, 3));
}
#[test]
fn endless_combats_beat_high_life_totals() {
    let mut t = of("alena");
    t.put(0, "Forest", 5);
    t.put(0, "Mountain", 2);
    let att = [t.put(0, CHARGER, 1), t.put(0, "Shriekwood Devourer", 1)];
    lives(&mut t, 100);
    t.hit(&att.map(|i| (i, 1)));
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn the_second_card_counts_among_many() {
    for n in [1, 2, 3, 7] {
        let mut t = of("kastral");
        t.put(0, "Faerie Mastermind", 1);
        t.put(0, "Gleaming Splendor", 1);
        let h = t.0.pl[0].hand.len();
        t.0.draw(1, n);
        t.0.settle();
        let once = (n > 1) as usize;
        assert_eq!((t.0.pl[0].hand.len() - h, t.n(0, "Treasure")), (once, once), "{n} cards");
        // its own cards don't count
        t.0.draw(0, 3);
        t.0.settle();
        assert_eq!(t.n(0, "Treasure"), once);
    }
}
#[test]
fn two_hawks_return_together() {
    let mut t = of("kastral");
    let h = [t.put(0, "Cartographer's Hawk", 1), t.put(0, "Cartographer's Hawk", 1)];
    t.put(1, "Forest", 1);
    t.hit(&h.map(|i| (i, 1)));
    assert_eq!(t.n(0, "Cartographer's Hawk"), 0);
}
#[test]
fn a_trick_waits_for_combat_before_a_bounce_land_too() {
    let mut t = of("xyris");
    for n in ["Forest", "Island", "Mountain"] { t.put(0, n, 1); }
    t.put(0, "Forest", 2);
    t.put(0, "Goblin Anarchomancer", 1);
    for q in 1..4 { t.put(q, "Dragonlord's Servant", 3); }
    t.hand(0, "Tyvar's Stand");
    t.hand(0, "Simic Growth Chamber");
    t.0.phase = Phase::Main1;
    t.0.main_phase();
    assert_eq!((said(&t, "Tyvar's Stand"), t.n(0, "Simic Growth Chamber")), (0, 1));
}
#[test]
fn condemn_wants_an_attacker_of_somebody_else() {
    let mut t = of("kastral");
    t.put(0, "Plains", 1);
    let k = t.put(0, "Cartographer's Hawk", 1);
    t.hand(0, "Condemn");
    let i = t.0.idx(k).unwrap();
    t.0.phase = Phase::Combat;
    t.0.bf[i].attacking = Some(1);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    let o = t.put(1, "Dragonlord's Servant", 1);
    let i = t.0.idx(o).unwrap();
    t.0.bf[i].attacking = Some(0);
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)));
}
#[test]
fn a_shield_for_a_turn_is_no_lasting_value() {
    for (card, x) in [("Tyvar's Stand", 0), ("Simic Charm", 2), ("Blossoming Defense", 0)] {
        let mut t = of("xyris");
        t.put(0, "Forest", 2);
        t.put(0, "Island", 1);
        let id = t.put(0, "Goblin Anarchomancer", 1);
        let v = t.0.creature_value(t.0.idx(id).unwrap());
        t.0.phase = Phase::Main2;
        let base = t.0.creature_value(t.0.idx(id).unwrap());
        t.hand(0, card);
        t.cast(x);
        let i = t.0.idx(id).unwrap();
        assert!(t.0.bf[i].kw & HEXPROOF != 0, "{card}");
        assert!(t.0.creature_value(i) <= base + 0.01, "{card}: {v} {base} {}", t.0.creature_value(i));
        t.0.end_turn();
        assert!(t.0.bf[t.0.idx(id).unwrap()].kw & HEXPROOF == 0);
    }
    // what a creature has anyway stays worth it
    let mut t = of("alena");
    let g = t.put(0, "Darksteel Juggernaut", 1);
    let i = t.0.idx(g).unwrap();
    let v = t.0.creature_value(i);
    t.0.bf[i].lend(INDESTRUCTIBLE, false);
    t.0.refresh();
    assert_eq!(t.0.creature_value(i), v);
}
#[test]
fn a_perched_permanent_keeps_the_auras_of_others() {
    let mut t = of("kastral");
    let k = t.put(0, "Cartographer's Hawk", 1);
    let a = t.put(1, "Darksteel Mutation", 1);
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].attached = k;
    t.0.refresh();
    t.put(0, "Plains", 6);
    t.hand(0, "Perch Protection");
    t.cast(1);
    assert!(t.0.idx(k).is_none() && t.0.idx(a).is_none() && t.0.pl[1].gy.is_empty());
    t.0.active = 0;
    t.0.begin_turn();
    assert_eq!(t.0.bf[t.0.idx(a).unwrap()].attached, k);
    assert!(t.0.bf[t.0.idx(k).unwrap()].kw & INDESTRUCTIBLE != 0);
}
#[test]
fn an_empty_library_loses_whatever_the_life_total() {
    let mut t = of("kastral");
    t.put(0, "Plains", 6);
    t.hand(0, "Perch Protection");
    t.cast(1);
    t.0.pl[0].library.clear();
    t.0.draw(0, 1);
    t.0.settle();
    assert!(!t.0.pl[0].alive);
}
#[test]
fn a_spell_with_modes_or_without_a_cost_comes_back_from_the_queller() {
    for card in ["Lightning Bolt", "Collective Effort", "Armed", "Wheel of Fate"] {
        let mut t = of("kastral");
        t.0.any |= crate::db::Any::of(&t.0.db.cards[t.c(card) as usize]);
        t.put(0, "Cartographer's Hawk", 1);
        t.put(1, GIGA, 1);
        let c = t.c(card);
        assert!(t.0.castable_now_free(0, c), "{card}");
        t.0.pl[0].hand.push(c);
        if card == "Wheel of Fate" { assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0))) }
        if card == "Collective Effort" {
            t.0.pl[0].hand.clear();
            t.0.cast_free(0, c, 0, After::Graveyard, false, false);
            t.0.settle();
            assert_eq!(t.n(1, GIGA), 0);
            assert!(t.0.pl[0].gy.contains(&c));
        }
    }
}
#[test]
fn a_suspended_wheel_can_be_countered() {
    let mut t = of("xyris");
    t.put(1, "Island", 4);
    t.hand(1, "Counterspell");
    t.hand(0, "Forest");
    let w = t.c("Wheel of Fate");
    t.0.any.notes = false;
    t.0.cast_free(0, w, 0, After::Graveyard, false, false);
    t.0.settle();
    let c = t.c("Counterspell");
    assert!(t.0.pl[1].gy.contains(&c) || t.0.pl[1].hand.len() == 7, "{:?}", t.0.log);
}
#[test]
fn both_halves_for_zada_are_copied() {
    let mut t = of("xyris");
    t.put(0, "Forest", 4);
    t.put(0, "Mountain", 4);
    let z = t.put(0, "Zada, Hedron Grinder", 1);
    let o = [t.put(0, "Goblin Anarchomancer", 1), t.put(0, "Cartographer's Hawk", 1)];
    let was = o.map(|i| t.pt(i));
    t.hand(0, "Armed");
    t.cast(3);
    assert!(t.0.bf[t.0.idx(z).unwrap()].kw & DOUBLE != 0, "{:?}", t.0.log);
    for (i, w) in o.into_iter().zip(was) {
        assert_eq!(t.pt(i), (w.0 + 1, w.1 + 1));
        assert!(t.0.bf[t.0.idx(i).unwrap()].kw & (DOUBLE | LURE) == DOUBLE | LURE);
    }
}
#[test]
fn a_spell_for_a_creature_of_somebody_else_needs_one() {
    for (deck, card, land) in [("gornog", "Pyrophobia", "Mountain"), ("zaffai", "Fiery Fall", "Mountain")] {
        let mut t = of(deck);
        t.put(0, land, 7);
        t.put(0, "Dragonlord's Servant", 1);
        t.hand(0, card);
        let a = Action::Cast(From::Hand(0), 0);
        assert!(!t.0.legal(0, a), "{card}");
        t.put(1, "Dragonlord's Servant", 1);
        assert!(t.0.legal(0, a), "{card}");
    }
}
#[test]
fn resculpt_needs_an_artifact_or_a_creature_of_anybody() {
    // (its text names no controller: a 4/4 for an artifact of its own is a choice)
    let mut t = of("zaffai");
    t.put(0, "Island", 7);
    t.hand(0, "Resculpt");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.put(0, "Sol Ring", 1);
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)));
}
#[test]
fn a_ward_paid_with_treasures_still_finds_its_creature() {
    let mut t = of("kastral");
    t.put(0, "Plains", 1);
    t.put(0, "Treasure", 3);
    t.put(1, "Spinewoods Armadillo", 1);
    t.hand(0, "Path to Exile");
    t.cast(0);
    assert_eq!((t.n(0, "Treasure"), t.n(1, "Spinewoods Armadillo")), (0, 0), "{:?}", t.0.log);
}
#[test]
fn removal_is_not_cast_without_a_target() {
    for (deck, spell) in [("magar", "Terminate"), ("magar", "Bedevil"), ("borg", "Bitter Triumph"), ("lathliss", "Abrade"), ("giada", "Swords to Plowshares"), ("giada", "Invoke the Divine"),
                          ("gisa", "Tendrils of Corruption"), ("hapatra", "Bogslither's Embrace"), ("borg", "Anguished Unmaking")] {
        let mut t = T::of(deck);
        for land in ["Swamp", "Mountain", "Plains", "Forest"] { t.put(0, land, 4); }
        t.put(0, "Goblin Wardriver", 1);
        t.hand(0, "Mountain");
        t.hand(0, spell);
        let casts = |t: &T| t.0.actions(0, false).into_iter().any(|a| matches!(a, Action::Cast(From::Hand(1), _)));
        assert!(!casts(&t), "{spell} without a target");
        t.put(1, "Goblin Wardriver", 1);
        t.put(1, "Dragon Tempest", 1);
        assert!(casts(&t), "{spell}");
    }
}
