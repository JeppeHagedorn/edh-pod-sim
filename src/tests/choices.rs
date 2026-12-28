//! Choices the pilot makes by trying the options, and protection in combat.
use super::*;

fn i(t: &T, id: u32) -> usize {
    t.0.idx(id).unwrap()
}
#[test]
fn valorous_stance_saves_a_blocked_attacker() {
    let mut t = T::of("giada");
    let a = t.put(0, "Thraben Watcher", 1);
    t.put(0, "Plains", 2);
    t.hand(0, "Valorous Stance");
    // toughness 3: the other mode can't destroy it
    let b = t.put(1, "Beast 3/3", 1);
    t.0.bf.iter_mut().find(|m| m.id == a).unwrap().attacking = Some(1);
    let blocks = vec![(a, 1, vec![b])];
    t.0.phase = Phase::Combat;
    t.0.combat_window(0, Some(&blocks));
    assert!(t.0.pl[0].hand.is_empty());
    assert!(t.0.bf[i(&t, a)].kw & INDESTRUCTIBLE != 0);
}
#[test]
fn stance_stays_in_hand_when_nothing_is_lost() {
    let mut t = T::of("giada");
    let a = t.put(0, "Thraben Watcher", 1);
    t.put(0, "Plains", 2);
    t.hand(0, "Valorous Stance");
    t.0.bf.iter_mut().find(|m| m.id == a).unwrap().attacking = Some(1);
    t.0.phase = Phase::Combat;
    t.0.combat_window(0, Some(&[(a, 1, vec![])]));
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn signpost_sends_a_lethal_attacker_elsewhere() {
    let mut t = T::of("sai");
    t.put(0, "Island", 3);
    t.hand(0, "Misleading Signpost");
    t.0.pl[0].life = 5;
    let a = t.put(1, "Utvara Hellkite", 1);
    t.0.active = 1;
    t.hit(&[(a, 0)]);
    assert_eq!(t.life(0), 5);
    assert_eq!(t.n(0, "Misleading Signpost"), 1);
    assert_eq!(t.life(2) + t.life(3), 74);
}
#[test]
fn signpost_in_the_main_phase_redirects_nothing() {
    let mut t = T::of("sai");
    t.put(0, "Island", 3);
    t.hand(0, "Misleading Signpost");
    t.cast(0);
    assert_eq!(t.n(0, "Misleading Signpost"), 1);
}
#[test]
fn spellbomb_saves_a_targeted_creature() {
    let mut t = T::of("sai");
    t.0.active = 1;
    t.put(0, "Island", 1);
    t.put(0, "Aether Spellbomb", 1);
    let b = t.put(0, "Myr Battlesphere", 1);
    t.put(1, "Mountain", 3);
    t.hand(1, "Chaos Warp");
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert!(t.0.idx(b).is_none());
    assert_eq!(t.0.pl[0].hand, vec![t.c("Myr Battlesphere")]);
}
#[test]
fn thirst_discards_two_lands_rather_than_the_best_artifact() {
    let mut t = T::of("sai");
    t.put(0, "Island", 9);
    for c in ["Thirst for Knowledge", "Myr Battlesphere", "Island", "Island"] { t.hand(0, c) }
    let k = t.c("Island");
    let n = t.0.pl[0].library.len();
    for x in &mut t.0.pl[0].library[n - 3..] { *x = k }
    t.0.pl[0].known_top = true;
    t.cast(0);
    assert!(t.0.pl[0].hand.contains(&t.c("Myr Battlesphere")));
    assert_eq!(t.0.pl[0].hand.len(), 4);
}
#[test]
fn battlesphere_taps_every_myr_for_a_kill() {
    let mut t = T::of("sai");
    let b = t.put(0, "Myr Battlesphere", 1);
    t.put(0, "Myr", 4);
    t.0.pl[1].life = 12;
    t.hit(&[(b, 1)]);
    assert!(!t.0.pl[1].alive);
}
#[test]
fn battlesphere_keeps_blockers_when_it_must() {
    let mut t = T::of("sai");
    let b = t.put(0, "Myr Battlesphere", 1);
    t.put(0, "Myr", 4);
    t.0.pl[0].life = 3;
    t.put(1, "Beast 3/3", 4);
    t.hit(&[(b, 2)]);
    assert!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.card == t.c("Myr") && !m.tapped).count() >= 3);
}
#[test]
fn duplicant_takes_the_creature_types() {
    let mut t = T::of("sai");
    t.put(0, "Island", 6);
    t.put(1, "Utvara Hellkite", 1);
    t.hand(0, "Duplicant");
    t.cast(0);
    let m = t.0.bf.iter().find(|m| m.card == t.c("Duplicant")).unwrap();
    assert!(m.subs & db().sub_bit("Dragon") != 0);
    assert_eq!((m.p, m.t), (6, 6));
}
#[test]
fn whirler_rogue_makes_the_strongest_attacker_unblockable() {
    let mut t = T::of("sai");
    let r = t.put(0, "Whirler Rogue", 1);
    let b = t.put(0, "Myr Battlesphere", 1);
    t.put(0, "Myr", 2);
    t.0.act(0, Action::Ability(r, 0, 0));
    assert!(t.0.bf[i(&t, b)].kw & UNBLOCKABLE != 0);
}
#[test]
fn rhonas_pumps_a_small_creature_to_attack() {
    let mut t = T::of("ghalta");
    let r = t.put(0, "Rhonas the Indomitable", 1);
    t.put(0, "Beast 3/3", 1);
    t.put(0, "Forest", 3);
    assert!(!t.0.can_attack(&t.0.bf[i(&t, r)]));
    t.0.act(0, Action::Ability(r, 1, 0));
    assert!(t.0.can_attack(&t.0.bf[i(&t, r)]));
}
#[test]
fn kenriths_can_make_our_own_dork_an_elk() {
    let mut t = T::of("ghalta");
    t.put(0, "Forest", 2);
    let e = t.put(0, "Llanowar Elves", 1);
    t.hand(0, "Kenrith's Transformation");
    t.cast(0);
    assert_eq!(t.pt(e), (3, 3));
}
#[test]
fn collective_resistance_protects_and_destroys() {
    let mut t = T::of("ghalta");
    let g = t.put(0, "Ghalta, Primal Hunger", 1);
    t.put(0, "Forest", 3);
    t.hand(0, "Collective Resistance");
    t.put(1, "Sol Ring", 1);
    t.put(1, "Mountain", 3);
    t.hand(1, "Chaos Warp");
    t.0.active = 1;
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert!(t.0.idx(g).is_some());
    assert_eq!(t.n(1, "Sol Ring"), 0);
}
#[test]
fn sign_in_blood_finishes_a_player() {
    let mut t = T::of("gisa");
    t.put(0, "Swamp", 2);
    t.hand(0, "Sign in Blood");
    t.0.pl[2].life = 2;
    t.put(2, "Utvara Hellkite", 1);
    t.cast(0);
    assert!(!t.0.pl[2].alive);
    assert_eq!(t.life(0), 40);
}
#[test]
fn cottage_wants_lands_first() {
    let play = |swamps: usize, top: bool| {
        let mut t = T::of("gisa");
        t.put(0, "Swamp", swamps);
        let g = t.c("Gravecrawler");
        let k = t.c("Liliana's Reaver");
        t.0.pl[0].gy = vec![g, k];
        t.hand(0, "Witch's Cottage");
        t.0.act(0, Action::Land(From::Hand(0)));
        assert_eq!(t.0.pl[0].library.last() == Some(&k), top);
    };
    play(3, true);
    let mut t = T::of("gisa");
    t.put(0, "Swamp", 3);
    let k = t.c("God-Eternal Bontu"); // five mana, four lands and none in hand
    t.0.pl[0].gy = vec![k];
    t.hand(0, "Witch's Cottage");
    t.0.act(0, Action::Land(From::Hand(0)));
    assert_eq!(t.0.pl[0].gy, vec![k]);
}
#[test]
fn a_graveyard_counts_only_for_a_graveyard_deck() {
    let gain = |deck: &str, card: &str| {
        let mut t = T::of(deck);
        let a = t.0.graveyard(0);
        let c = t.c(card);
        t.0.pl[0].gy.push(c);
        t.0.graveyard(0) - a
    };
    assert!(gain("gisa", "Liliana's Reaver") > 0.4);
    // Haven of the Spirit Dragon is its only way back
    assert!(gain("lathliss", "Utvara Hellkite") < 0.15);
}
#[test]
fn war_room_costs_a_life_per_colour() {
    let mut t = T::new();
    t.put(0, "Mountain", 3);
    let w = t.put(0, "War Room", 1);
    t.0.act(0, Action::Ability(w, 0, 0));
    assert_eq!((t.life(0), t.0.pl[0].hand.len()), (39, 1));
}

/// Player 0 has Swords to Plowshares and three open mana while player 1 attacks with these; does the spell go? (blocked: by a creature of player 0)
fn swords_in_combat(theirs: &str, attacker: &str, at: u8, life: i32, turn: u32, blocks: bool) -> bool {
    let mut t = T::of("brago");
    t.0.turn = turn;
    t.put(0, "Snow-Covered Plains", 3);
    t.hand(0, "Swords to Plowshares");
    t.0.pl[0].life = life;
    if !theirs.is_empty() { t.put(1, theirs, 1); }
    let a = t.put(1, attacker, 1);
    t.0.active = 1;
    t.0.phase = Phase::Combat;
    t.0.bf.iter_mut().find(|m| m.id == a).unwrap().attacking = Some(at);
    if blocks { t.0.combat_window(0, Some(&[(a, at, vec![])])) } else { t.0.combat_window(0, None) }
    t.0.pl[0].hand.is_empty()
}
#[test]
fn removal_does_not_go_on_a_mana_creature_in_combat() {
    for turn in [5, 9, 21] {
        for elf in ["Ilysian Caryatid", "Arbor Elf", "Birds of Paradise"] {
            for blocks in [false, true] {
                // somebody else is attacked, or this player by a small creature, or by the elf itself
                assert!(!swords_in_combat(elf, "Elvish Mystic", 2, 40, turn, blocks), "{elf} {turn} {blocks}");
                assert!(!swords_in_combat(elf, "Elvish Mystic", 0, 40, turn, blocks), "{elf} {turn} {blocks}");
            }
        }
    }
    // it would be the last point of life; or something worth the card is there
    assert!(swords_in_combat("", "Elvish Mystic", 0, 1, 9, true));
    assert!(!swords_in_combat("", "Elvish Mystic", 0, 40, 9, true));
    assert!(swords_in_combat("Ilysian Caryatid", "Leyline Tyrant", 0, 20, 21, true));
}
#[test]
fn removal_on_a_mana_creature_waits_in_the_own_attack_too() {
    // it blocks: the attacker stays blocked, whatever becomes of it
    let mut t = T::of("brago");
    t.0.turn = 21;
    t.put(0, "Snow-Covered Plains", 1);
    t.hand(0, "Swords to Plowshares");
    let a = t.put(0, "Beast 3/3", 1);
    let c = t.put(0, "Tax Collector", 1);
    let e = t.put(1, "Birds of Paradise", 1);
    for m in &mut t.0.bf { if m.id == a || m.id == c { m.attacking = Some(1) } }
    t.0.phase = Phase::Combat;
    t.0.combat_window(0, Some(&[(a, 1, vec![e]), (c, 1, vec![])]));
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn every_kind_of_cheap_removal_waits_for_more_than_a_mana_creature() {
    for (deck, spell, land) in [("hermes", "Reality Shift", "Island"), ("irenicus", "Suspend", "Island"), ("giada", "Swords to Plowshares", "Plains"), ("brago", "Path to Exile", "Plains")] {
        let gain = |theirs: &str| {
            let mut t = T::of(deck);
            t.0.turn = 25;
            t.put(0, land, 3);
            t.put(1, theirs, 1);
            t.hand(0, spell);
            t.0.ranked(0, vec![Action::Cast(From::Hand(0), 0)])[0].0
        };
        assert!(gain("Ilysian Caryatid") < -10.0, "{spell}");
        // (a creature that is worth a card isn't ruled out; Suspend only borrows it)
        assert!(gain("Leyline Tyrant") > if spell == "Suspend" { -10.0 } else { 0.0 }, "{spell}");
    }
}
