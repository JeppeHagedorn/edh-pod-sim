//! Ojer Axonil after the review: what was wrong, each with the position that showed it.
use super::*;
use crate::game::After;
use crate::human::*;

const TEMPLE_TAX: i32 = crate::game::axonil::TEMPLE_TAX;
const A: &str = "Ojer Axonil, Deepest Might";
const T_: &str = "Temple of Power";
const M: &str = "Snow-Covered Mountain";

fn clear(t: &mut T, lands: usize) {
    for p in 0..4 { t.0.pl[p].hand.clear(); t.0.pl[p].cmd_zone = false }
    if lands > 0 { t.put(0, M, lands); }
}
fn deck(d: &str, lands: usize) -> T { let mut t = T::of(d); clear(&mut t, lands); t }
fn s(lands: usize) -> T { deck("axonil", lands) }
fn play(t: &mut T, name: &str, x: i32) { t.0.pl[0].hand.clear(); t.hand(0, name); t.cast(x); t.0.settle(); }
fn lives(t: &T) -> [i32; 4] { [0, 1, 2, 3].map(|p| t.life(p)) }
fn hot(t: &mut T) -> u32 { t.put(0, A, 1) }
fn wear(t: &mut T, e: u32, on: u32) { let i = t.0.idx(e).unwrap(); t.0.bf[i].attached = on; t.0.refresh(); }
fn die(t: &mut T, id: u32) { let i = t.0.idx(id).unwrap(); t.0.leave(i, How::Destroy); t.0.settle(); }
fn enter(t: &mut T, n: &str, p: u8) { t.0.enter(t.c(n), p, p, 0, false, false, None); t.0.settle(); }
fn all_at(t: &mut T, life: i32) { for p in 1..4 { t.0.pl[p].life = life } }
/// The main phase as a person plays it who takes every hint.
fn by_hints(t: &mut T) {
    let mut h = Human::new(0, vec![]);
    h.auto = Some((Auto::Hints, vec![]));
    t.0.human = Some(Box::new(h));
    t.0.snaps = Some(vec![]);
    t.0.main_phase();
}

// ---- cards
#[test]
fn neheb_only_in_his_own_turn() {
    let mut t = s(0);
    t.put(0, "Neheb, the Eternal", 1);
    t.0.active = 1;
    t.0.begin_turn();
    let v = t.0.view(0);
    t.0.dmg_player(1, 5, &v, false);
    t.0.phase = Phase::Combat;
    t.0.next_phase();
    assert_eq!(t.0.pl[0].pool[3], 0);
}
#[test]
fn the_mantle_is_for_ones_own() {
    let mut t = s(6);
    let a = hot(&mut t);
    t.put(1, "Tectonic Giant", 1);
    t.put(0, "Thermo-Alchemist", 1);
    t.hand(0, "Dragon Mantle");
    t.0.main_phase();
    let m = t.0.bf.iter().find(|m| m.card == t.c("Dragon Mantle")).unwrap();
    assert_eq!(m.attached, a);
    // {R} for it, five times {R}, then nine to each
    // (or ten, with a land that the Mantle has drawn)
    assert!(t.life(0) == 40 && t.life(1) <= 31, "{:?}", lives(&t));
}
#[test]
fn raiju_counts_the_modified() {
    // no other card at the table asks for modified creatures
    let mut t = s(0);
    let a = hot(&mut t);
    let r = t.put(0, "Thundering Raiju", 1);
    assert!(!t.0.any.cells);
    t.hit(&[(r, 1)]);
    // the counter goes on him: he is 5/5, and X is 1
    assert_eq!((t.pt(a).0, lives(&t)), (5, [40, 40 - 5 - 3, 35, 35]));
    let mut t = s(0);
    let a = hot(&mut t);
    let r = t.put(0, "Thundering Raiju", 1);
    let b = t.put(0, "Swiftfoot Boots", 1);
    wear(&mut t, b, a);
    t.hit(&[(r, 1)]);
    assert!(t.life(2) <= 36);
}
#[test]
fn the_palace_is_tapped_as_he_is_paid_for() {
    let mut t = s(3);
    t.put(0, "Opal Palace", 1);
    t.put(0, "Mind Stone", 1);
    t.0.pl[0].cmd_zone = true;
    t.put(1, "Island", 2);
    t.hand(1, "Counterspell");
    t.0.act(0, Action::Cast(From::Cmd, 0));
    t.0.settle();
    assert!(t.n(0, A) == 0 && t.0.pl[0].cmd_zone && t.untapped(0) == 0);
}

// ---- "if no mana was spent to cast it"
#[test]
fn each_spell_was_paid_for_or_not_by_itself() {
    let mut t = s(5);
    t.put(0, "Roiling Vortex", 1);
    t.hand(1, "Force of Will");
    t.hand(1, "Counterspell");
    play(&mut t, "Neheb, the Eternal", 0);
    // five mana for the one, a card and 1 life for the other
    assert_eq!(lives(&t), [40, 34, 40, 40]);
}
#[test]
fn a_protective_spell_after_a_free_one() {
    let mut t = s(0);
    t.put(0, "Roiling Vortex", 1);
    let c = t.c("Volcanic Spray");
    t.0.cast_free(0, c, 0, After::Graveyard, false, false);
    t.0.settle();
    let k = t.put(1, "Neheb, the Eternal", 1);
    t.put(1, "Forest", 1);
    t.hand(1, "Tamiyo's Safekeeping");
    let had = t.life(1);
    t.0.act(1, Action::Protect(0, k));
    t.0.settle();
    assert_eq!(t.life(1), had + 2);
}
#[test]
fn cascade_and_convoke_cost_nothing() {
    let mut t = deck("alena", 0);
    t.put(1, "Roiling Vortex", 1);
    t.put(0, "Mountain", 8);
    t.put(0, "Forest", 8);
    let k = t.c("Neheb, the Eternal");
    t.0.pl[0].library.push(k);
    t.hand(0, "Boarding Party");
    t.0.act(0, Action::Cast(From::Hand(0), 0));
    t.0.settle();
    assert_eq!((t.n(0, "Neheb, the Eternal"), t.life(0)), (1, 35));
    let mut t = deck("loki", 0);
    t.put(1, "Roiling Vortex", 1);
    t.put(0, "Tectonic Giant", 2);
    t.hand(0, "Crowd's Favor");
    t.0.act(0, Action::Cast(From::Hand(0), 0));
    t.0.settle();
    assert_eq!(t.life(0), 35);
}

// ---- lands that hurt
#[test]
fn who_dies_of_his_counterspell_counters_nothing() {
    let start = || {
        let mut t = s(4);
        hot(&mut t);
        t.put(0, "Manabarbs", 1);
        t.put(1, "Island", 2);
        t.0.pl[1].life = 8;
        t.hand(1, "Counterspell");
        t
    };
    // the pilot doesn't
    let mut t = start();
    play(&mut t, "Tectonic Giant", 0);
    assert!(t.0.pl[1].alive && t.n(0, "Tectonic Giant") == 1);
    // a person may: the Giant resolves all the same
    let mut t = start();
    t.0.human = Some(Box::new(Human::new(1, vec![Move::Act(1)])));
    play(&mut t, "Tectonic Giant", 0);
    assert!(!t.0.pl[1].alive && t.n(0, "Tectonic Giant") == 1, "{:?}", t.0.human.as_ref().unwrap().ask);
}
#[test]
fn nobody_pays_himself_to_death() {
    for (life, pays) in [(12, false), (16, false), (20, false)] {
        let mut t = s(0);
        hot(&mut t);
        t.put(0, "Manabarbs", 1);
        t.put(2, "Mystic Remora", 1);
        t.put(1, "Mountain", 4);
        t.put(1, "Sol Ring", 1);
        t.0.pl[1].life = life;
        t.0.active = 1;
        t.hand(1, "Mind Stone");
        t.0.act(1, Action::Cast(From::Hand(0), 0));
        t.0.settle();
        assert!(t.0.pl[1].alive && (t.life(1) < life) == pays, "{life}: {}", t.life(1));
    }
}

// ---- he is about to go
#[test]
fn he_burns_in_answer_to_edicts_and_damage() {
    for (n, land) in [("Syphon Flesh", "Swamp"), ("Necrotic Hex", "Swamp"), ("Blasphemous Act", "Mountain")] {
        let mut t = s(4);
        hot(&mut t);
        t.put(0, "Pyrohemia", 1);
        all_at(&mut t, 16);
        t.0.active = 1;
        t.put(1, land, 12);
        t.hand(1, n);
        t.0.act(1, Action::Cast(From::Hand(0), 0));
        t.0.settle();
        assert!(t.0.over && t.0.pl[0].alive, "{n}: {:?}", lives(&t));
    }
}
/// The owner's rule: the command zone, and from a tax of {4} on the Temple if it is the better way back.
#[test]
fn the_temple_only_when_the_tax_has_grown() {
    for person in [false, true] {
        let after = |tax: i32, crews: usize, lands: usize| {
            let mut t = s(lands);
            let a = hot(&mut t);
            if crews > 0 { t.put(0, "Lobber Crew", crews); }
            t.0.pl[0].tax = tax;
            if person {
                let mut h = Human::new(0, vec![]);
                h.auto = Some((Auto::Hints, vec![]));
                t.0.human = Some(Box::new(h));
                t.0.snaps = Some(vec![]);
            }
            die(&mut t, a);
            (t.n(0, T_), t.0.pl[0].cmd_zone)
        };
        for tax in [0, 2] { assert_eq!(after(tax, 2, 5), (0, true), "{tax}") }
        for tax in [TEMPLE_TAX, TEMPLE_TAX + 2] { assert_eq!(after(tax, 2, 5), (1, false), "{tax}") }
        // one Crew is three damage a turn: not enough. Nor is there the mana with two lands
        assert_eq!(after(TEMPLE_TAX + 2, 1, 5), (0, true));
        assert_eq!(after(TEMPLE_TAX + 2, 2, 2), (0, true));
        // he can be cast again at once
        assert_eq!(after(TEMPLE_TAX, 2, 8), (0, true));
    }
}

// ---- the pilot, and the hints
#[test]
fn burning_and_the_attack_are_one_kill() {
    // twelve from the Confluence, four from the Crew, eight in combat; the Eidolon can wait
    let mut t = s(4);
    let a = hot(&mut t);
    t.put(0, "Lobber Crew", 1);
    let e = t.put(0, "Neheb, the Eternal", 1);
    let _ = (a, e);
    t.0.pl[2].alive = false;
    t.0.pl[3].alive = false;
    t.0.pl[1].life = 24;
    t.hand(0, "Eidolon of the Great Revel");
    t.hand(0, "Fiery Confluence");
    t.0.begin_turn();
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    for m in &mut t.0.bf { m.tapped = false }
    t.0.finish_turn();
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn pyrohemia_from_hand_wins() {
    for hints in [false, true] {
        let mut t = s(8);
        hot(&mut t);
        t.put(0, "Spellshock", 1);
        t.hand(0, "Mind Stone");
        t.hand(0, "Pyrohemia");
        all_at(&mut t, 16);
        if hints { by_hints(&mut t) } else { t.0.main_phase() }
        assert!(t.0.over && t.0.pl[0].alive, "{hints}");
    }
}
#[test]
fn he_comes_first_from_hand_too() {
    for hints in [false, true] {
        let mut t = s(4);
        t.put(0, "Sabotender", 1);
        t.hand(0, A);
        t.hand(0, M);
        if hints { by_hints(&mut t) } else { t.0.main_phase() }
        assert_eq!(t.life(1), 36, "{hints}");
    }
}
#[test]
fn the_land_comes_last() {
    for hints in [false, true] {
        let mut t = s(8);
        hot(&mut t);
        t.put(0, "Sabotender", 1);
        t.put(0, "Hammer of Nazahn", 1);
        t.hand(0, "Bulk Up");
        t.hand(0, M);
        if hints { by_hints(&mut t) } else { t.0.main_phase() }
        assert_eq!(t.life(1), 28, "{hints}");
    }
}
#[test]
fn the_hints_pump_before_the_ping() {
    for (n, life) in [("Bulk Up", 28), ("Champion's Helm", 34)] {
        let mut t = s(4);
        hot(&mut t);
        t.put(0, "Thermo-Alchemist", 1);
        t.hand(0, n);
        by_hints(&mut t);
        assert!(t.life(1) <= life, "{n}: {}", t.life(1));
    }
    let mut t = s(3);
    hot(&mut t);
    t.put(0, "Thermo-Alchemist", 1);
    t.put(0, "Castle Embereth", 1);
    by_hints(&mut t);
    assert_eq!(t.life(1), 35);
}
#[test]
fn a_big_confluence_burns() {
    let mut t = s(4);
    let a = hot(&mut t);
    let h = t.put(0, "Champion's Helm", 1);
    let d = t.put(0, "Draconic Destiny", 1);
    wear(&mut t, h, a);
    wear(&mut t, d, a);
    for p in 1..3 { t.put(p, "Sol Ring", 1); }
    t.hand(0, "Fiery Confluence");
    all_at(&mut t, 26);
    t.0.main_phase();
    assert!(t.life(1) <= 5, "{:?}", lives(&t));
}
#[test]
fn pings_in_the_last_end_step_need_no_mana() {
    let mut t = s(0);
    t.put(0, "Thermo-Alchemist", 1);
    t.put(0, "Brimstone Trebuchet", 1);
    t.0.active = 3;
    t.0.phase = Phase::Main2;
    t.0.end_step_instants();
    assert_eq!(t.life(1), 38);
}
#[test]
fn zo_zu_after_the_land() {
    let mut t = s(4);
    t.hand(0, "Zo-Zu the Punisher");
    t.hand(0, M);
    t.0.main_phase();
    assert_eq!((t.n(0, "Zo-Zu the Punisher"), t.life(0)), (1, 40));
}
#[test]
fn who_is_nearly_dead_is_finished() {
    // one player at 2 with nothing left, another at 36
    let mut t = s(0);
    hot(&mut t);
    t.put(0, "Kessig Flamebreather", 1);
    t.0.pl[1].life = 2;
    t.0.pl[2].life = 36;
    t.put(2, "Thunderbreak Regent", 1);
    t.0.phase = Phase::Combat;
    let a = t.0.choose_attacks();
    assert!(a.iter().any(|x| x.1 == 1), "{a:?}");
}
#[test]
fn a_creature_that_enters_burns_through_him() {
    let mut t = s(0);
    hot(&mut t);
    t.put(0, "Impact Tremors", 1);
    enter(&mut t, "Spear Spewer", 0);
    assert_eq!(lives(&t), [40, 36, 36, 36]);
}
