use super::*;

fn t() -> T {
    let mut t = T::of("sai");
    t.0.pl[0].hand.clear();
    t
}
fn kw(t: &T, id: u32) -> u32 {
    t.0.bf[t.0.idx(id).unwrap()].kw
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

#[test]
fn casting_artifacts_makes_thopters_and_draws() {
    let mut t = t();
    t.put(0, "Sai, Master Thopterist", 1);
    t.put(0, "Vedalken Archmage", 1);
    t.put(0, "Island", 2);
    t.hand(0, "Mind Stone");
    t.cast(0);
    assert_eq!((t.n(0, "Thopter"), hand(&t, 0)), (1, 1));
}
#[test]
fn sai_eats_wellspring_and_retriever() {
    let mut t = t();
    let s = t.put(0, "Sai, Master Thopterist", 1);
    t.put(0, "Ichor Wellspring", 1);
    t.put(0, "Myr Retriever", 1);
    t.put(0, "Steel Hellkite", 1);
    t.put(0, "Island", 2);
    act(&mut t, s, 0, 0);
    // a card from Sai, one from the Wellspring, and the Retriever returns the Wellspring, never itself
    assert_eq!(hand(&t, 0), 3);
    assert!(t.0.pl[0].hand.contains(&t.c("Ichor Wellspring")));
    assert_eq!(t.0.pl[0].gy, vec![t.c("Myr Retriever")]);
    assert_eq!(t.n(0, "Steel Hellkite"), 1);
}
#[test]
fn affinity_and_artifact_counts() {
    let mut t = t();
    let m = t.put(0, "Master of Etherium", 1);
    let th = t.put(0, "Thopter", 3);
    t.put(0, "Darksteel Citadel", 1);
    let b = t.put(0, "Broodstar", 1);
    assert_eq!((t.pt(m), t.pt(th), t.pt(b)), ((5, 5), (2, 2), (5, 5)));
    assert_eq!((cost(&t, "Thoughtcast"), cost(&t, "Thought Monitor"), cost(&t, "Broodstar")), (1, 2, 5));
    t.put(0, "Etherium Sculptor", 1);
    assert_eq!(cost(&t, "Thought Monitor"), 1); // six artifacts and the Sculptor, blue stays
    t.put(0, "Island", 3);
    assert_eq!(cost(&t, "Spire Golem"), 2);
}
#[test]
fn equipment_scales_and_omnitool_digs() {
    let mut t = t();
    let th = t.put(0, "Thopter", 1);
    let e = t.put(0, "Adaptive Omnitool", 1);
    t.put(0, "Island", 3);
    t.0.act(0, Action::Equip(e, th));
    assert_eq!(t.pt(th), (3, 3));
    t.hit(&[(th, 1)]);
    assert_eq!((t.life(1), hand(&t, 0)), (37, 1));
}
#[test]
fn nettlecyst_brings_a_germ() {
    let mut t = t();
    t.put(0, "Island", 3);
    t.put(0, "Propaganda", 1);
    t.hand(0, "Nettlecyst");
    t.cast(0);
    let g = t.0.bf.iter().find(|m| m.card == t.c("Phyrexian Germ")).expect("germ").id;
    assert_eq!(t.pt(g), (2, 2));
}
#[test]
fn kappa_improvises_and_grows() {
    let mut t = t();
    t.put(0, "Island", 1);
    t.put(0, "Thopter", 4);
    t.hand(0, "Kappa Cannoneer");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.put(0, "Ichor Wellspring", 1);
    t.cast(0);
    let k = t.0.bf.iter().find(|m| m.card == t.c("Kappa Cannoneer")).unwrap().id;
    assert_eq!((t.pt(k), kw(&t, k) & UNBLOCKABLE), ((5, 5), UNBLOCKABLE));
    assert_eq!(t.untapped(0), 1);
}
#[test]
fn kappa_ward() {
    let mut t = t();
    let k = t.put(1, "Kappa Cannoneer", 1);
    t.put(0, "Counterspell", 0);
    let c = t.0.ctx(0, t.0.card_view(t.c("Meteor Golem"), 0));
    let f = Sel::try_from("creature opp".to_string()).unwrap();
    assert!(t.0.pick_removal_target(&f, How::Destroy, &c).is_none());
    t.put(0, "Island", 4);
    assert_eq!(t.0.pick_removal_target(&f, How::Destroy, &c), t.0.idx(k));
}
#[test]
fn artifacts_tapped_for_cards_and_unblockable() {
    let mut t = t();
    let d = t.put(0, "Shimmer Dragon", 1);
    assert_eq!(kw(&t, d) & HEXPROOF, 0);
    t.put(0, "Ichor Wellspring", 1);
    t.put(0, "Aether Spellbomb", 1);
    let w = t.put(0, "Whirler Rogue", 1);
    let m = t.put(0, "Master of Etherium", 1);
    t.put(0, "Chief of the Foundry", 1);
    assert_ne!(kw(&t, d) & HEXPROOF, 0);
    act(&mut t, d, 0, 0);
    assert_eq!(hand(&t, 0), 1);
    let m2 = t.put(0, "Mazemind Tome", 2);
    act(&mut t, w, 0, 0);
    assert_ne!(kw(&t, m) & UNBLOCKABLE, 0);
    assert!(t.0.bf[t.0.idx(m2).unwrap()].tapped);
}
#[test]
fn draw_triggers() {
    let mut t = t();
    let c = t.put(0, "Psychosis Crawler", 1);
    t.put(0, "Thopter Fabricator", 1);
    t.put(0, "Scrawling Crawler", 1);
    t.0.draw(0, 3);
    t.0.settle();
    assert_eq!((t.life(1), t.n(0, "Thopter")), (37, 1)); // second draw only, once
    assert_eq!(t.pt(c), (3, 3));
    t.0.draw(1, 2);
    t.0.settle();
    assert_eq!((t.life(1), t.life(2)), (35, 37));
}
#[test]
fn minds_eye_pays_for_opponents_draws() {
    let mut t = t();
    t.put(0, "Mind's Eye", 1);
    t.put(0, "Island", 1);
    t.0.draw(1, 2);
    t.0.settle();
    assert_eq!(hand(&t, 0), 1);
}
#[test]
fn forsaken_monument() {
    let mut t = t();
    t.put(0, "Forsaken Monument", 1);
    t.put(0, "Sol Ring", 1);
    let p = t.put(0, "Palladium Myr", 1);
    let k = t.put(0, "Silver Myr", 1);
    let blue = t.put(0, "Etherium Sculptor", 1);
    assert_eq!(t.0.mana_available(0), 7);
    assert_eq!((t.pt(p), t.pt(k), t.pt(blue)), ((4, 4), (3, 3), (1, 2)));
    t.hand(0, "Meteor Golem");
    t.cast(0);
    assert_eq!(t.life(0), 42);
}
#[test]
fn transmuter_cheats_and_reuses() {
    let mut t = t();
    let m = t.put(0, "Master Transmuter", 1);
    let w = t.put(0, "Ichor Wellspring", 1);
    t.put(0, "Island", 1);
    t.hand(0, "Myr Battlesphere");
    act(&mut t, m, 0, w as i32);
    assert_eq!((t.n(0, "Myr Battlesphere"), t.n(0, "Myr"), t.n(0, "Ichor Wellspring")), (1, 4, 0));
    assert_eq!(t.0.pl[0].hand, vec![t.c("Ichor Wellspring")]);
}
#[test]
fn battlesphere_attack() {
    let mut t = t();
    let b = t.put(0, "Myr Battlesphere", 1);
    t.put(0, "Myr", 4);
    t.hit(&[(b, 1)]);
    assert_eq!(t.life(1), 28);
}
#[test]
fn vehicles_need_a_crew() {
    let mut t = t();
    let s = t.put(0, "Skysovereign, Consul Flagship", 1);
    t.put(1, "Dragonlord's Servant", 1);
    assert!(!t.0.can_attack(&t.0.bf[t.0.idx(s).unwrap()]));
    let c = t.put(0, "Etherium Sculptor", 3);
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert_eq!((1..4).map(|p| 40 - t.life(p)).sum::<i32>(), 6);
    assert_eq!(t.n(1, "Dragonlord's Servant"), 0);
    assert!(t.0.bf[t.0.idx(c).unwrap()].tapped);
}
#[test]
fn shimmer_myr_gives_flash() {
    let mut t = t();
    t.put(0, "Shimmer Myr", 1);
    t.put(0, "Island", 6);
    t.hand(0, "Steel Hellkite");
    t.0.active = 1;
    t.0.end_step_instants();
    assert_eq!(t.n(0, "Steel Hellkite"), 1);
}
#[test]
fn graaz_makes_juggernauts() {
    let mut t = t();
    let g = t.put(0, "Graaz, Unstoppable Juggernaut", 1);
    let th = t.put(0, "Thopter", 2);
    t.put(0, "Chief of the Foundry", 1);
    assert_eq!((t.pt(th), t.pt(g)), ((6, 4), (8, 6)));
    assert_ne!(kw(&t, th) & MUST_ATTACK, 0);
    let b = t.put(0, "Darksteel Juggernaut", 1);
    assert_eq!(t.pt(b), (6, 4));
}
#[test]
fn padeem_protects_and_draws() {
    let mut t = t();
    t.put(0, "Padeem, Consul of Innovation", 1);
    let r = t.put(0, "Mind Stone", 1);
    assert_ne!(kw(&t, r) & HEXPROOF, 0);
    t.put(1, "Herald's Horn", 1);
    let n = hand(&t, 0);
    t.0.begin_turn();
    assert_eq!(hand(&t, 0), n + 1);
    t.put(0, "Steel Hellkite", 1);
    t.0.begin_turn();
    assert_eq!(hand(&t, 0), n + 3);
}
#[test]
fn counterspell_and_negate() {
    let mut t = t();
    t.put(1, "Island", 2);
    let c = t.c("Negate");
    t.0.pl[1].hand = vec![c];
    t.put(0, "Island", 7);
    t.hand(0, "Meteor Golem");
    t.put(1, "Steel Hellkite", 1);
    t.cast(0);
    assert_eq!(t.n(0, "Meteor Golem"), 1); // a creature spell
    let c = t.c("Counterspell");
    t.0.pl[1].hand = vec![c];
    for m in &mut t.0.bf { m.tapped = false }
    t.hand(0, "Utvara Hellkite");
    t.0.pl[0].pool = [0, 0, 0, 2, 0, 0];
    t.cast(0);
    assert_eq!((t.n(0, "Utvara Hellkite"), t.0.pl[1].hand.len()), (0, 0));
}
#[test]
fn aetherize_in_their_combat() {
    let mut t = t();
    let a = t.put(1, "Dragon 6/6", 1);
    let b = t.put(1, "Leyline Tyrant", 1);
    t.put(0, "Island", 4);
    t.hand(0, "Aetherize");
    t.0.active = 1;
    t.hit(&[(a, 0), (b, 0)]);
    assert_eq!((t.life(0), t.n(1, "Dragon 6/6"), t.n(1, "Leyline Tyrant")), (40, 0, 0));
}
#[test]
fn propaganda_taxes() {
    let mut t = t();
    t.put(1, "Propaganda", 1);
    let a = t.put(0, "Steel Hellkite", 1);
    let b = t.put(0, "Meteor Golem", 1);
    t.put(0, "Island", 3);
    t.hit(&[(a, 1), (b, 1)]);
    assert_eq!(t.life(1), 35);
}
#[test]
fn fall_from_favor() {
    let mut t = t();
    let d = t.put(1, "Leyline Tyrant", 1);
    t.put(0, "Island", 3);
    t.hand(0, "Fall from Favor");
    t.cast(0);
    assert_eq!(t.0.monarch, Some(0));
    let tapped = |t: &T| t.0.bf[t.0.idx(d).unwrap()].tapped;
    assert!(tapped(&t));
    t.0.active = 1;
    t.0.begin_turn();
    assert!(tapped(&t));
    t.0.monarch = Some(1);
    t.0.begin_turn();
    assert!(!tapped(&t));
}
#[test]
fn all_is_dust_spares_colourless() {
    let mut t = t();
    t.put(0, "Island", 7);
    t.put(0, "Thopter", 2);
    t.put(0, "Master of Etherium", 1);
    t.put(1, "Dragon 6/6", 2);
    t.put(1, "Sol Ring", 1);
    t.hand(0, "All Is Dust");
    t.cast(0);
    assert_eq!((t.n(0, "Thopter"), t.n(0, "Master of Etherium"), t.n(1, "Dragon 6/6"), t.n(1, "Sol Ring"), t.n(0, "Island")), (2, 0, 0, 1, 7));
}
#[test]
fn disk_spares_lands_and_the_indestructible() {
    let mut t = t();
    let d = t.put(0, "Nevinyrral's Disk", 1);
    t.put(0, "Darksteel Juggernaut", 1);
    t.put(0, "Island", 1);
    t.put(1, "Crucible of Fire", 1);
    t.put(1, "Leyline Tyrant", 2);
    act(&mut t, d, 0, 0);
    assert_eq!(t.0.bf.len(), 2);
}
#[test]
fn hellkite_after_connecting() {
    let mut t = t();
    let h = t.put(0, "Steel Hellkite", 1);
    t.put(0, "Island", 4);
    t.put(1, "Nogi, Draco-Zealot", 1);
    t.put(2, "Nogi, Draco-Zealot", 1);
    assert!(!t.0.legal(0, Action::Ability(h, 1, 3)));
    t.0.bf.iter_mut().for_each(|m| if m.ctrl == 1 { m.tapped = true });
    let mut b = t.0.shallow();
    b.combat(&[(h, 1)]);
    t.0 = b;
    for m in &mut t.0.bf { if m.ctrl == 0 { m.tapped = false } }
    act(&mut t, h, 1, 3);
    assert_eq!((t.n(1, "Nogi, Draco-Zealot"), t.n(2, "Nogi, Draco-Zealot")), (0, 1));
}
#[test]
fn duplicant_takes_the_size() {
    let mut t = t();
    t.put(1, "Utvara Hellkite", 1);
    t.put(1, "Dragon 6/6", 1);
    t.put(0, "Island", 6);
    t.hand(0, "Duplicant");
    t.cast(0);
    let d = t.0.bf.iter().find(|m| m.card == t.c("Duplicant")).unwrap().id;
    assert_eq!((t.pt(d), t.n(1, "Utvara Hellkite")), ((6, 6), 0));
    t.0.end_turn();
    assert_eq!(t.pt(d), (6, 6));
}
#[test]
fn logbook_tome_and_overseer() {
    let mut t = t();
    let l = t.put(0, "Tamiyo's Logbook", 1);
    let o = t.put(0, "Steel Overseer", 1);
    let th = t.put(0, "Thopter", 3);
    t.put(0, "Island", 2); // five less one per other artifact, plus blue
    act(&mut t, l, 0, 0);
    assert_eq!((hand(&t, 0), t.untapped(0)), (1, 4));
    act(&mut t, o, 0, 0);
    assert_eq!((t.pt(th), t.pt(o)), ((2, 2), (2, 2)));
    let m = t.put(0, "Mazemind Tome", 1);
    for _ in 0..4 {
        for p in &mut t.0.bf { p.tapped = false }
        act(&mut t, m, 0, 0);
    }
    assert_eq!((t.n(0, "Mazemind Tome"), t.life(0), hand(&t, 0)), (0, 44, 5));
}
#[test]
fn thirst_discards_one_artifact() {
    let mut t = t();
    t.put(0, "Island", 3);
    t.hand(0, "Thirst for Knowledge");
    t.hand(0, "Mind Stone");
    t.cast(0);
    assert!(hand(&t, 0) == 3 && t.0.pl[0].gy.len() == 2);
}
#[test]
fn spy_network() {
    let mut t = t();
    t.put(0, "Thopter Spy Network", 1);
    let a = t.put(0, "Thopter", 2);
    let b = t.0.bf[t.0.idx(a).unwrap() - 1].id;
    t.hit(&[(a, 1), (b, 1)]);
    assert_eq!(hand(&t, 0), 1);
    t.0.begin_turn();
    assert_eq!(t.n(0, "Thopter"), 3);
}
#[test]
fn games_are_sound() {
    conserved(["sai", "lathliss", "sai", "lathliss"], 0..30);
}
