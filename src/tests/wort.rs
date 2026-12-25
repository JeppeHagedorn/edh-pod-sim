//! Wort's deck: Goblins on top of the library, borrowed abilities, champion, regeneration, combos without end.
use super::*;

const WORT: &str = "Wort, Boggart Auntie";
const GOBLIN: &str = "Goblin 1/1";
const SNOOP: &str = "Conspicuous Snoop";
const KIKI: &str = "Kiki-Jiki, Mirror Breaker";
const CRAFTER: &str = "Lightning Crafter";
const KREAT: &str = "General Kreat, the Boltbringer";
const KRENKO: &str = "Krenko, Mob Boss";
const PROSPECTOR: &str = "Skirk Prospector";
const DRAGON: &str = "Leyline Tyrant"; // {2}{R}{R} 4/4 flying

fn w(lands: usize) -> T {
    let mut t = T::of("wort");
    t.put(0, "Mountain", lands);
    t.put(0, "Swamp", lands);
    t
}
/// the library, top card first
fn library(t: &mut T, p: u8, names: &[&str]) {
    t.0.pl[p as usize].library = names.iter().rev().map(|n| t.c(n)).collect();
}
fn grave(t: &mut T, p: u8, names: &[&str]) {
    for n in names { let c = t.c(n); t.0.pl[p as usize].gy.push(c) }
}
fn has(t: &T, cards: &[CardId], name: &str) -> bool { cards.contains(&t.c(name)) }
fn at<'a>(t: &'a T, id: u32) -> &'a Perm { &t.0.bf[t.0.idx(id).unwrap()] }
/// something enters with its triggers
fn enters(t: &mut T, name: &str) -> u32 {
    let c = t.c(name);
    let id = t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.settle();
    id
}
fn use_(t: &mut T, id: u32, k: u8, x: u32) {
    let a = Action::Ability(id, k, x as i32);
    assert!(t.0.legal(0, a), "can't be activated");
    t.0.act(0, a);
}
fn combo(t: &T, name: &str) -> usize {
    let k = t.0.db.combos.iter().position(|c| c.name == name).unwrap();
    assert!(t.0.deck(0).combos.contains(&k));
    k
}

#[test]
fn wort_returns_a_goblin_and_has_fear() {
    let mut t = w(3);
    let id = t.put(0, WORT, 1);
    grave(&mut t, 0, &["Dark Ritual", KRENKO]);
    library(&mut t, 0, &["Swamp", "Swamp"]);
    t.put(1, DRAGON, 1);
    let ogre = t.put(1, "Grave Titan", 1);
    let ring = t.put(1, "Steel Overseer", 1);
    let k = at(&t, id).kw;
    assert!(k & FEAR != 0);
    let red: Vec<u32> = t.0.bf.iter().filter(|b| b.ctrl == 1 && t.0.can_block(b, k)).map(|b| b.id).collect();
    assert_eq!(red, vec![ogre, ring]);
    t.0.begin_turn();
    assert!(has(&t, &t.0.pl[0].hand, KRENKO) && !has(&t, &t.0.pl[0].hand, "Dark Ritual"));
}
#[test]
fn snoop_borrows_the_abilities_of_the_top_goblin() {
    let mut t = w(2);
    let s = t.put(0, SNOOP, 1);
    library(&mut t, 0, &[KRENKO, "Swamp"]);
    use_(&mut t, s, 0, 0);
    assert_eq!(t.n(0, GOBLIN), 1); // Snoop is the only Goblin
    assert!(at(&t, s).tapped);
    // its spells may be cast from there, without haste
    let a = Action::Cast(From::Top, 1);
    assert!(t.0.actions(0, false).contains(&a));
    t.0.act(0, a);
    let k = t.0.bf.iter().find(|m| m.card == t.c(KRENKO)).unwrap();
    assert!(k.sick && k.kw & HASTE == 0);
    // now a land is on top: nothing to borrow, nothing to cast
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].tapped = false;
    assert!(!t.0.legal(0, Action::Ability(s, 0, 0)) && !t.0.actions(0, false).iter().any(|a| matches!(a, Action::Cast(From::Top, _))));
    // no abilities of a creature that isn't a Goblin
    library(&mut t, 0, &["Moggcatcher"]);
    assert!(t.0.acts(at(&t, s)).is_empty());
    // the abilities of a Goblin that don't tap it work while it is summoning sick
    library(&mut t, 0, &[PROSPECTOR]);
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].sick = true;
    let g = t.put(0, GOBLIN, 1);
    use_(&mut t, s, 0, g);
    assert_eq!(t.0.pl[0].pool[3], 1);
}
#[test]
fn recruiter_stacks_the_library_and_the_order_holds() {
    let mut t = w(2);
    library(&mut t, 0, &["Swamp", KRENKO, "Swamp", KIKI, "Swamp", "Goblin Warchief", "Mountain", CRAFTER, PROSPECTOR, "Mountain"]);
    enters(&mut t, "Goblin Recruiter");
    let k = t.0.known(0);
    assert!(k > 0);
    let top: Vec<CardId> = t.0.pl[0].library.iter().rev().take(k).copied().collect();
    assert!(top.iter().all(|&c| t.0.def(c).subs & t.0.def(t.c("Goblin Recruiter")).subs != 0));
    // a pilot's copy draws them in that order too
    let mut g = t.0.probe();
    g.draw(0, k as i32);
    assert_eq!(&g.pl[0].hand[..], &top[..]);
    assert_eq!(g.known(0), 0);
    t.0.draw(0, 1);
    assert_eq!((t.0.pl[0].hand[0], t.0.known(0)), (top[0], k - 1));
    t.0.shuffle_all(0);
    assert_eq!(t.0.known(0), 0);
}
#[test]
fn harbinger_puts_kiki_on_top_for_snoop() {
    let mut t = w(2);
    t.put(0, SNOOP, 1);
    library(&mut t, 0, &["Swamp", "Goblin Lackey", "Swamp", KIKI, "Swamp", "Munitions Expert"]);
    enters(&mut t, "Boggart Harbinger");
    assert_eq!(t.0.pl[0].library.last(), Some(&t.c(KIKI)));
}
#[test]
fn muxus_reveals_six() {
    let mut t = w(3);
    t.put(0, KREAT, 1);
    // the sixth card but not the seventh; no noncreature Goblin, no second Muxus
    library(&mut t, 0, &["Goblin Lackey", "Boggart Shenanigans", "Swamp", "Moggcatcher", KRENKO, "Goblin Chieftain", KIKI, "Swamp"]);
    let life = t.life(1);
    enters(&mut t, "Muxus, Goblin Grandee");
    for n in ["Goblin Lackey", KRENKO, "Goblin Chieftain"] { assert_eq!(t.n(0, n), 1, "{n}") }
    assert_eq!((t.n(0, "Boggart Shenanigans"), t.n(0, "Moggcatcher"), t.n(0, KIKI)), (0, 0, 0));
    let l = &t.0.pl[0].library;
    assert_eq!((l.len(), l[4]), (5, t.c(KIKI)));
    assert!(has(&t, &l[..3], "Moggcatcher") && has(&t, &l[..3], "Boggart Shenanigans"));
    assert_eq!(t.life(1), life - 4);
}
#[test]
fn muxus_brings_general_kreat_who_sees_the_others() {
    let mut t = w(3);
    library(&mut t, 0, &["Goblin Lackey", "Goblin Warchief", "Goblin Wizard", "Swamp", KREAT, "Swamp", "Swamp"]);
    let life = t.life(1);
    enters(&mut t, "Muxus, Goblin Grandee");
    assert_eq!(t.life(1), life - 3);
}
#[test]
fn muxus_grows_with_the_other_goblins() {
    let mut t = w(3);
    let m = t.put(0, "Muxus, Goblin Grandee", 1);
    t.put(0, GOBLIN, 5);
    let life = t.life(1);
    t.hit(&[(m, 1)]);
    assert_eq!(t.life(1), life - 9);
}
#[test]
fn ringleader_takes_goblins_only() {
    let mut t = w(3);
    library(&mut t, 0, &["Boggart Shenanigans", "Swamp", KRENKO, "Moggcatcher", KIKI, "Swamp"]);
    enters(&mut t, "Goblin Ringleader");
    let h = &t.0.pl[0].hand;
    assert!(h.len() == 2 && has(&t, h, "Boggart Shenanigans") && has(&t, h, KRENKO));
    assert_eq!(t.0.pl[0].library.last(), Some(&t.c(KIKI)));
    assert_eq!(t.0.pl[0].library.len(), 4);
}
#[test]
fn kiki_jiki_copies_for_a_turn() {
    let mut t = w(2);
    let k = t.put(0, KIKI, 1);
    t.0.phase = Phase::Main1;
    assert!(t.0.legal(0, Action::Ability(k, 0, 0)));
    t.put(0, KRENKO, 1); // legendary
    let s = t.put(0, "Sling-Gang Lieutenant", 1);
    use_(&mut t, k, 0, 0);
    assert_eq!((t.n(0, "Sling-Gang Lieutenant"), t.n(0, KRENKO), t.n(0, GOBLIN)), (2, 1, 2));
    let c = t.0.bf.iter().find(|m| m.card == at(&t, s).card && m.id != s).unwrap();
    assert!(c.kw & HASTE != 0);
    t.0.end_turn();
    assert_eq!((t.n(0, "Sling-Gang Lieutenant"), t.n(0, GOBLIN)), (1, 2));
}
#[test]
fn a_copy_made_in_the_last_end_step_stays_for_the_turn() {
    let mut t = w(2);
    t.put(0, KIKI, 1);
    t.put(0, "Goblin Chieftain", 1);
    t.0.active = 3;
    t.0.end_turn();
    assert_eq!(t.0.active, 0);
    assert_eq!(t.n(0, "Goblin Chieftain"), 2);
    t.0.begin_turn();
    assert!(t.0.bf.iter().all(|m| m.ctrl != 0 || !m.tapped));
    t.0.end_turn();
    assert_eq!(t.n(0, "Goblin Chieftain"), 1);
}
#[test]
fn krenkos_count_goblins() {
    let mut t = w(2);
    let k = t.put(0, KRENKO, 1);
    t.put(0, WORT, 1);
    t.put(0, "Moggcatcher", 1);
    use_(&mut t, k, 0, 0);
    assert_eq!(t.n(0, GOBLIN), 2);
    let mut t = w(2);
    let k = t.put(0, "Krenko, Tin Street Kingpin", 1);
    t.hit(&[(k, 1)]);
    assert_eq!((t.n(0, GOBLIN), at(&t, k).counters), (2, 1));
}
#[test]
fn a_championed_goblin_comes_back() {
    let mut t = w(2);
    // nothing to champion
    enters(&mut t, CRAFTER);
    assert_eq!(t.n(0, CRAFTER), 0);
    t.put(0, KIKI, 1);
    let c = enters(&mut t, CRAFTER);
    assert_eq!((t.n(0, CRAFTER), t.n(0, KIKI)), (1, 0));
    assert!(t.0.pl[0].gone.is_empty());
    let i = t.0.idx(c).unwrap();
    t.0.kill(i);
    assert_eq!(t.n(0, KIKI), 1);
    // a token is gone for good
    let mut t = w(2);
    t.put(0, GOBLIN, 1);
    let c = enters(&mut t, CRAFTER);
    let i = t.0.idx(c).unwrap();
    t.0.kill(i);
    assert_eq!(t.n(0, GOBLIN), 0);
}
#[test]
fn regeneration_saves_from_destruction() {
    let kill = |t: &mut T| {
        t.put(1, "Swamp", 4);
        t.hand(1, "Go for the Throat");
        t.0.active = 1;
        let a = Action::Cast(From::Hand(t.0.pl[1].hand.len() - 1), 0);
        assert!(t.0.legal(1, a));
        t.0.act(1, a);
    };
    // Mad Auntie taps for another Goblin
    let mut t = w(0);
    let a = t.put(0, "Mad Auntie", 1);
    let k = t.put(0, KRENKO, 1);
    t.0.aim = Some(k);
    kill(&mut t);
    assert_eq!(t.n(0, KRENKO), 1);
    assert!(at(&t, k).tapped && at(&t, a).tapped);
    // Goblin Chirurgeon sacrifices a Goblin
    let mut t = w(0);
    t.put(0, "Goblin Chirurgeon", 1);
    t.put(0, GOBLIN, 2);
    let k = t.put(0, "Goblin Warchief", 1);
    t.0.aim = Some(k);
    kill(&mut t);
    assert_eq!((t.n(0, "Goblin Warchief"), t.n(0, GOBLIN)), (1, 1));
    // a shield lasts until the end of the turn, and doesn't help against exile
    let i = t.0.idx(k).unwrap();
    t.0.bf[i].shield = 1;
    t.0.end_turn();
    assert_eq!(at(&t, k).shield, 0);
}
#[test]
fn mischief_blights_and_drains() {
    let mut t = w(2);
    let b = t.put(0, KRENKO, 1);
    let life = [t.life(0), t.life(1)];
    enters(&mut t, "Boggart Mischief");
    assert_eq!((t.n(0, "Goblin 1/1 (black and red)"), t.pt(b)), (2, (2, 2)));
    let i = t.0.idx(b).unwrap();
    t.0.kill(i);
    assert_eq!([t.life(0), t.life(1)], [life[0] + 1, life[1] - 1]);
}
#[test]
fn grub_turns_and_copies_what_it_blights() {
    let mut t = w(3);
    grave(&mut t, 0, &["Goblin Lackey"]);
    let g = enters(&mut t, "Grub, Storied Matriarch");
    assert!(has(&t, &t.0.pl[0].hand, "Goblin Lackey"));
    assert!(at(&t, g).kw & MENACE != 0);
    t.put(0, "Sling-Gang Lieutenant", 1);
    let back = t.c("Grub, Notorious Auntie");
    let i = t.0.idx(g).unwrap();
    (t.0.bf[i].orig, t.0.bf[i].turned, t.0.bf[i].card, t.0.bf[i].sick) = (Some(t.0.bf[i].card), true, back, false);
    t.0.refresh();
    t.0.phase = Phase::Main1;
    let life = t.life(1);
    t.hit(&[(g, 1)]);
    assert!(t.life(1) < life - 1, "a copy attacks too");
    t.0.end_turn();
    assert!(t.0.bf.iter().all(|m| !m.copy));
    assert_eq!(at(&t, g).card, back);
    let i = t.0.idx(g).unwrap();
    t.0.kill(i);
    assert!(has(&t, &t.0.pl[0].gy, "Grub, Storied Matriarch"));
}
#[test]
fn gempalm_incinerator_counts_every_goblin() {
    let mut t = w(1);
    t.put(0, GOBLIN, 3);
    t.put(2, GOBLIN, 1);
    let d = t.put(1, DRAGON, 1);
    library(&mut t, 0, &["Swamp"]);
    t.hand(0, "Gempalm Incinerator");
    assert!(t.0.actions(0, true).contains(&Action::Cycle(0)));
    t.0.act(0, Action::Cycle(0));
    assert!(t.0.idx(d).is_none() && has(&t, &t.0.pl[0].hand, "Swamp"));
}
#[test]
fn snowman_neither_deals_nor_takes_combat_damage() {
    let mut t = w(0);
    let s = t.put(0, "Goblin Snowman", 1);
    let d = t.put(1, "Grave Titan", 1);
    t.0.active = 1;
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].attacking = Some(0);
    let life = t.life(0);
    t.0.combat_damage(&[(d, 0, vec![s])]);
    assert!(t.0.idx(s).is_some());
    assert_eq!((at(&t, d).dmg, t.life(0)), (0, life));
    // {T}: 1 damage to what it blocks
    assert!(!t.0.legal(0, Action::Ability(s, 0, 0)));
    t.0.fights = vec![(d, vec![s])];
    t.0.act(0, Action::Ability(s, 0, 0));
    assert_eq!(at(&t, d).dmg, 1);
}
#[test]
fn squelcher_lends_its_ward_and_stops_counterspells() {
    let mut t = w(3);
    let k = t.put(0, KRENKO, 1);
    t.put(0, "Hexing Squelcher", 1);
    t.put(1, "Swamp", 2);
    t.hand(1, "Go for the Throat");
    t.0.active = 1;
    let life = t.life(1);
    t.0.aim = Some(k);
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert_eq!((t.life(1), t.n(0, KRENKO)), (life - 2, 0));
    t.put(2, "Island", 4);
    t.hand(2, "Disallow");
    t.0.active = 0;
    t.hand(0, KIKI);
    t.cast(0);
    assert_eq!((t.n(0, KIKI), t.0.pl[2].hand.len()), (1, 1));
    // the same without the Squelcher
    let mut t = w(3);
    t.put(2, "Island", 4);
    t.hand(2, "Disallow");
    t.hand(0, KIKI);
    t.cast(0);
    assert_eq!((t.n(0, KIKI), t.0.pl[2].hand.len()), (0, 0));
}
#[test]
fn grenzo_digs_from_the_bottom() {
    let mut t = w(4);
    t.hand(0, "Grenzo, Dungeon Warden");
    t.cast(1);
    let g = t.0.bf.iter().find(|m| m.card == t.c("Grenzo, Dungeon Warden")).unwrap().id;
    assert_eq!(t.pt(g), (3, 3));
    library(&mut t, 0, &["Swamp", "Muxus, Goblin Grandee", KRENKO]);
    use_(&mut t, g, 0, 0);
    use_(&mut t, g, 0, 0);
    assert_eq!((t.n(0, KRENKO), t.n(0, "Muxus, Goblin Grandee")), (1, 0));
    assert!(has(&t, &t.0.pl[0].gy, "Muxus, Goblin Grandee"));
    assert_eq!(t.0.pl[0].library, vec![t.c("Swamp")]);
}
#[test]
fn gorger_shares_a_type_or_not() {
    let mut t = w(2);
    t.put(0, "Sensation Gorger", 1);
    for q in 0..4 { t.0.pl[q].hand.clear() }
    t.hand(1, "Mountain");
    library(&mut t, 0, &["Swamp"; 30]);
    t.0.begin_turn();
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[1].hand.len()), (1, 1));
    let mut l = ["Swamp"; 30]; // (long enough that nobody saves cards)
    l[0] = KRENKO;
    library(&mut t, 0, &l);
    t.0.pl[0].hand.clear();
    t.0.begin_turn();
    // an empty hand against one card: four new ones each
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[1].hand.len(), t.0.pl[2].hand.len()), (5, 4, 4));
}
#[test]
fn instigator_hits_twice_and_lackey_once() {
    let mut t = w(1);
    let i = t.put(0, "Warren Instigator", 1);
    let l = t.put(0, "Goblin Lackey", 1);
    for n in ["Muxus, Goblin Grandee", KIKI, KRENKO, "Boggart Shenanigans"] { t.hand(0, n) }
    library(&mut t, 0, &["Swamp"; 20]);
    t.hit(&[(i, 1), (l, 1)]);
    // creatures only for the Instigator, any permanent for the Lackey
    assert!(t.0.pl[0].hand.len() == 1 && t.n(0, "Muxus, Goblin Grandee") == 1, "{:?}", t.0.pl[0].hand);
}
#[test]
fn dirge_entombs_and_returns() {
    let mut t = w(3);
    library(&mut t, 0, &["Swamp", "Pashalik Mons", "Muxus, Goblin Grandee"]);
    grave(&mut t, 0, &[PROSPECTOR, KRENKO]);
    t.hand(0, "Lively Dirge");
    t.cast(3);
    // four mana value in all: Mons and Prospector, or Krenko alone
    let n = [t.n(0, "Pashalik Mons"), t.n(0, PROSPECTOR), t.n(0, KRENKO)];
    assert!(n == [1, 1, 0] || n == [0, 0, 1], "{n:?}");
}
#[test]
fn a_treasure_pays_once() {
    let mut t = w(0);
    t.put(0, "Swamp", 1);
    let c = t.put(0, "Treasure", 1);
    t.hand(0, "Deadly Dispute");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), c as i32)));
    let g = t.put(0, GOBLIN, 1);
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), g as i32)));
    // an ability: the Treasure can't pay {U} and go back to hand too
    let mut t = w(0);
    let c = t.put(0, "Treasure", 1);
    let m = t.put(0, "Master Transmuter", 1);
    assert!(!t.0.legal(0, Action::Ability(m, 0, c as i32)));
    t.put(0, "Island", 1);
    assert!(t.0.legal(0, Action::Ability(m, 0, c as i32)));
}
#[test]
fn small_goblins() {
    // Bolg's Company: haste with another Goblin, mana for a Goblin
    let mut t = w(0);
    let b = t.put(0, "Bolg's Company", 1);
    assert!(at(&t, b).kw & HASTE == 0);
    let g = t.put(0, GOBLIN, 1);
    assert!(at(&t, b).kw & HASTE != 0);
    use_(&mut t, b, 0, g);
    assert_eq!((t.0.pl[0].pool[2], t.0.pl[0].pool[3]), (1, 1));
    // Skirk Prospector can sacrifice itself
    let mut t = w(0);
    let p = t.put(0, PROSPECTOR, 1);
    use_(&mut t, p, 1, 0);
    assert_eq!((t.0.pl[0].pool[3], t.n(0, PROSPECTOR)), (1, 0));
    // Brightstone Ritual counts everyone's Goblins
    let mut t = w(1);
    t.put(0, GOBLIN, 2);
    t.put(1, GOBLIN, 1);
    t.hand(0, "Brightstone Ritual");
    t.cast(0);
    assert_eq!(t.0.pl[0].pool[3], 3);
    // Warchief: one less, haste; Munitions Expert counts itself
    let mut t = w(1);
    t.put(0, "Goblin Warchief", 1);
    t.hand(0, "Pashalik Mons");
    t.cast(0);
    assert!(t.0.bf.iter().any(|m| m.card == t.c("Pashalik Mons") && m.kw & HASTE != 0));
    // Mons sees itself die
    let life: i32 = (1..4).map(|q| t.life(q)).sum();
    let i = t.0.bf.iter().position(|m| m.card == t.c("Pashalik Mons")).unwrap();
    t.0.kill(i);
    assert_eq!((1..4).map(|q| t.life(q)).sum::<i32>(), life - 1);
    // Dark Fortress: coloured mana the turn it enters or with a basic land
    let mut t = w(0);
    let f = t.put(0, "Dark Fortress", 1);
    t.hand(0, PROSPECTOR);
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    let i = t.0.idx(f).unwrap();
    t.0.bf[i].born = 0;
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.put(0, "Swamp", 1);
    let s = t.0.bf.len() - 1;
    t.0.bf[s].tapped = true;
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    // Crippling Fear spares Goblins
    let mut t = w(2);
    t.put(0, "Goblin Lackey", 1);
    t.put(1, "Goblin Matron", 1);
    t.put(1, "Moggcatcher", 1);
    t.hand(0, "Crippling Fear");
    t.cast(0);
    assert_eq!((t.n(0, "Goblin Lackey"), t.n(1, "Goblin Matron"), t.n(1, "Moggcatcher")), (1, 1, 0));
}
#[test]
fn kreat_makes_an_attacker() {
    let mut t = w(0);
    t.put(0, KREAT, 1);
    let g = t.put(0, "Goblin Lackey", 1);
    let life = [t.life(1), t.life(2)];
    t.hit(&[(g, 1)]);
    // the Lackey, the token, and one for the token entering
    assert_eq!([t.life(1), t.life(2)], [life[0] - 3, life[1] - 1]);
}

// ---- combos
/// All the pieces: it can be started and has this result; each piece missing: it can't.
fn check(name: &str, put: &[&str], top: &str, wins: bool) {
    let make = |skip: usize| {
        let mut t = w(1);
        for (i, n) in put.iter().enumerate() { if i != skip { t.put(0, n, 1); } }
        library(&mut t, 0, &[if skip == put.len() { "Swamp" } else { top }, "Swamp", "Swamp", "Swamp"]);
        t
    };
    let mut t = make(99);
    let k = combo(&t, name);
    assert!(t.0.combo_ready(0, k), "{name} isn't ready");
    for s in 0..put.len() + (top != "Swamp") as usize {
        let t = make(s);
        assert!(!t.0.combo_ready(0, k), "{name} without {:?}", put.get(s));
    }
    assert!(t.0.actions(0, true).contains(&Action::Combo(k)));
    if wins {
        t.0.main_phase();
        assert!(t.0.over && t.0.pl[0].alive, "{name} doesn't win");
    }
    // answered: the first piece is destroyed
    let mut t = make(99);
    t.put(2, "Swamp", 2);
    t.hand(2, "Go for the Throat");
    t.0.act(0, Action::Combo(k));
    assert!(!t.0.over && t.0.pl[2].hand.is_empty(), "{name} isn't broken");
}
#[test]
fn snoop_combos() {
    for x in ["Goblin Bombardment", "Sling-Gang Lieutenant"] { check("Conspicuous Snoop copies itself, sacrificed for damage", &[SNOOP, x], KIKI, true) }
    check("Conspicuous Snoop copies itself, General Kreat", &[SNOOP, KREAT], KIKI, true);
    for x in [PROSPECTOR, "Goblin Chirurgeon"] {
        for y in ["Boggart Cursecrafter", "Boggart Mischief"] { check("Conspicuous Snoop copies itself, Goblins die, each opponent is hit", &[SNOOP, x, y], KIKI, true) }
        for y in ["Pashalik Mons", "Boggart Shenanigans"] { check("Conspicuous Snoop copies itself, Goblins die, a player is hit", &[SNOOP, x, y], KIKI, true) }
    }
}
#[test]
fn snoop_and_grenzo_dig_for_the_payoff() {
    let name = "Conspicuous Snoop copies itself for mana, Grenzo digs for the payoff";
    let make = |skip: usize| {
        let mut t = w(1);
        for (i, n) in [SNOOP, PROSPECTOR, "Grenzo, Dungeon Warden"].into_iter().enumerate() { if i != skip { t.put(0, n, 1); } }
        library(&mut t, 0, &[if skip == 3 { "Swamp" } else { KIKI }, "Swamp", if skip == 4 { "Swamp" } else { "Sling-Gang Lieutenant" }, "Swamp"]);
        t
    };
    let mut t = make(99);
    let k = combo(&t, name);
    for skip in 0..5 { assert!(!make(skip).0.combo_ready(0, k), "without piece {skip}") }
    assert!(t.0.combo_ready(0, k));
    t.0.main_phase();
    assert!(t.0.over && t.0.pl[0].alive);
    let mut t = make(99);
    t.put(2, "Swamp", 2);
    t.hand(2, "Go for the Throat");
    t.0.act(0, Action::Combo(k));
    assert!(!t.0.over);
}
#[test]
fn spells_come_before_krenko() {
    let mut t = w(2);
    t.put(0, KRENKO, 1);
    t.hand(0, PROSPECTOR);
    t.hand(0, "Goblin Lackey");
    t.0.pl[0].cmd_zone = false;
    t.0.main_phase();
    assert_eq!(t.n(0, GOBLIN), 3);
}
#[test]
fn a_summoning_sick_snoop_waits() {
    let mut t = w(1);
    let s = t.put(0, SNOOP, 1);
    t.put(0, KREAT, 1);
    library(&mut t, 0, &[KIKI, "Swamp"]);
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].sick = true;
    let k = combo(&t, "Conspicuous Snoop copies itself, General Kreat");
    assert!(!t.0.combo_ready(0, k));
    t.put(0, "Goblin Warchief", 1);
    assert!(t.0.combo_ready(0, k));
}
#[test]
fn snoop_makes_an_army_in_the_last_end_step() {
    let mut t = w(1);
    t.put(0, SNOOP, 1);
    library(&mut t, 0, &[KIKI, "Swamp", "Swamp"]);
    let k = combo(&t, "Conspicuous Snoop copies itself at the end step");
    // no use in its own turn: the copies would be tapped
    assert!(!t.0.combo_ready(0, k));
    for q in 1..4 { t.put(q, "Goblin Matron", 2); }
    t.0.active = 3;
    t.0.end_turn();
    let n = t.n(0, SNOOP);
    assert!(n > 60, "{n}");
    assert_eq!(t.0.bf.iter().filter(|m| m.card == t.c(SNOOP) && !m.tapped).count(), 1);
    t.0.begin_turn();
    // Kiki-Jiki was drawn, but they are there and have haste
    t.0.finish_turn();
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn crafter_combos() {
    for x in ["Goblin Bombardment", "Sling-Gang Lieutenant", PROSPECTOR, "Goblin Chirurgeon"] { check("Kiki-Jiki copies Lightning Crafter, sacrificed", &[CRAFTER, KIKI, x], "Swamp", true) }
    check("Kiki-Jiki copies Lightning Crafter, which shoots itself, General Kreat hits each opponent", &[CRAFTER, KIKI, KREAT], "Swamp", true);
    for x in ["Boggart Cursecrafter", "Boggart Mischief"] { check("Kiki-Jiki copies Lightning Crafter, which shoots itself, each opponent is hit", &[CRAFTER, KIKI, x], "Swamp", true) }
    for x in ["Pashalik Mons", "Boggart Shenanigans"] { check("Kiki-Jiki copies Lightning Crafter, which shoots itself, a player is hit", &[CRAFTER, KIKI, x], "Swamp", true) }
    // a copy with four toughness survives its own damage
    let mut t = w(1);
    for n in [CRAFTER, KIKI, "Pashalik Mons", "Goblin Chieftain"] { t.put(0, n, 1); }
    assert!(!t.0.combo_ready(0, combo(&t, "Kiki-Jiki copies Lightning Crafter, which shoots itself, a player is hit")));
}
/// The steps of the Crafter combo, one by one, by the ordinary rules.
#[test]
fn the_crafter_loop_step_by_step() {
    let mut t = w(1);
    let k = t.put(0, KIKI, 1);
    t.put(0, CRAFTER, 1);
    let mut p = t.put(0, PROSPECTOR, 1);
    let mut kiki = k;
    let c = t.c(CRAFTER);
    for turn in 1..4 {
        let i = t.0.idx(kiki).unwrap();
        t.0.bf[i].tapped = true;
        let orig = t.0.bf.iter().find(|m| m.card == c && !m.copy).unwrap().id;
        t.0.copy_token(orig, 0, 1, true, None, Some(How::Sacrifice));
        t.0.drop_triggers();
        // the copy champions Kiki-Jiki
        let copy = t.0.bf.iter().find(|m| m.copy).unwrap().id;
        let (kc, i) = (t.c(KIKI), t.0.idx(kiki).unwrap());
        t.0.leave(i, How::ExileUntil);
        let i = t.0.idx(copy).unwrap();
        t.0.bf[i].exiled.push((kc, 0));
        t.0.force = Some(PLAYER | 1);
        use_(&mut t, copy, 0, 0);
        t.0.force = None;
        use_(&mut t, p, 0, copy);
        kiki = t.0.bf.iter().find(|m| m.card == kc).unwrap().id;
        assert!(!at(&t, kiki).tapped && at(&t, kiki).kw & HASTE != 0);
        assert_eq!((t.life(1), t.0.pl[0].pool[3]), (40 - 3 * turn, turn));
        p = t.0.bf.iter().find(|m| m.card == t.c(PROSPECTOR)).unwrap().id;
    }
}
#[test]
fn recruiter_finds_the_winning_stack_for_muxus() {
    let mut t = w(4);
    let deck: Vec<CardId> = t.0.deck(0).cards.clone();
    t.0.pl[0].library = deck;
    let (r, m) = (t.c("Goblin Recruiter"), t.c("Muxus, Goblin Grandee"));
    t.0.pl[0].library.retain(|&c| c != r && c != m);
    t.0.shuffle_all(0);
    t.put(0, GOBLIN, 2);
    t.hand(0, "Goblin Recruiter");
    t.hand(0, "Muxus, Goblin Grandee");
    t.0.main_phase();
    assert!(t.0.over && t.0.pl[0].alive);
}
/// Two short of six mana: Skirk Prospector takes two Goblins for Muxus, and none if that isn't enough.
#[test]
fn goblins_are_sacrificed_for_the_mana_of_muxus() {
    for lands in [2, 1] {
        let mut t = w(lands);
        t.put(0, PROSPECTOR, 1);
        t.put(0, GOBLIN, 2);
        t.0.pl[0].library = vec![t.c("Goblin Warchief"), t.c("Goblin Chieftain"), t.c("Krenko, Mob Boss"), t.c("Goblin Matron"), t.c("Pashalik Mons"), t.c("Sling-Gang Lieutenant"), t.c("Goblin Ringleader")];
        let deep = vec![t.c("Swamp"); 20];
        t.0.pl[0].library.splice(0..0, deep);
        t.hand(0, "Muxus, Goblin Grandee");
        t.0.pl[0].cmd_zone = false;
        t.0.main_phase();
        assert_eq!(t.n(0, "Muxus, Goblin Grandee"), (lands == 2) as usize);
        if lands == 1 { assert_eq!((t.n(0, GOBLIN), t.n(0, PROSPECTOR)), (2, 1)) }
    }
}
#[test]
fn wort_pods_are_sound() {
    conserved(["wort", "giada", "ghalta", "lathliss"], 0..30);
    conserved(["wort", "sai", "gisa", "wort"], 50..70);
}
fn aimed(t: &mut T, life: [i32; 4]) {
    for p in 0..4 { t.0.pl[p].life = life[p] }
    t.0.phase = Phase::Main2;
}
#[test]
fn every_goblin_is_thrown_at_once() {
    // a Goblin for a point of damage is a bad trade, eight of them for the last three opponents are not
    let mut t = w(3);
    t.put(0, "Goblin Bombardment", 1);
    t.put(0, "Pashalik Mons", 1);
    for _ in 0..8 { t.put(0, GOBLIN, 1); }
    aimed(&mut t, [20, 6, 6, 5]);
    t.0.main_phase();
    assert!(t.0.over && t.0.pl[0].alive, "{:?}", t.0.pl.iter().map(|q| q.life).collect::<Vec<_>>());
}
#[test]
fn goblins_are_not_thrown_for_nothing() {
    let mut t = w(3);
    t.put(0, "Goblin Bombardment", 1);
    for _ in 0..8 { t.put(0, GOBLIN, 1); }
    aimed(&mut t, [20, 30, 30, 30]);
    t.0.main_phase();
    assert_eq!(t.n(0, GOBLIN), 8);
}
#[test]
fn an_attacker_falls_to_the_last_goblins() {
    // dead on the board, unless the attacker goes first
    let mut t = w(3);
    t.put(0, "Goblin Bombardment", 1);
    for _ in 0..4 { t.put(0, GOBLIN, 1); }
    let d: Vec<u32> = (0..3).map(|_| t.put(1, DRAGON, 1)).collect();
    aimed(&mut t, [4, 4, 40, 40]);
    t.0.active = 1;
    t.0.phase = Phase::Combat;
    let att: Vec<(u32, u8)> = d.iter().map(|&i| (i, 0)).collect();
    t.hit(&att);
    assert!(!t.0.pl[1].alive && t.0.pl[0].alive);
}
#[test]
fn the_doomed_are_thrown_before_a_sweeper() {
    // damage to each creature, -X/-X and a sacrifice of everything: twelve Goblins do a point each first
    for (card, x) in [("Blasphemous Act", 0), ("Black Sun's Zenith", 3), ("Blasphemous Edict", 0)] {
        let mut t = w(3);
        t.put(0, "Goblin Bombardment", 1);
        for _ in 0..12 { t.put(0, GOBLIN, 1); }
        for p in 0..4 { t.0.pl[p].life = 20 }
        let c = t.c(card);
        t.put(1, "Swamp", 12);
        t.put(1, "Mountain", 12);
        t.0.active = 1;
        t.0.pl[1].hand.push(c);
        let k = t.0.pl[1].hand.len() - 1;
        t.0.act(1, Action::Cast(From::Hand(k), x));
        assert_eq!(t.n(0, GOBLIN), 0);
        assert_eq!((1..4).map(|p| 20 - t.0.pl[p].life).sum::<i32>(), 12, "{card}");
    }
}
#[test]
fn haste_counts_with_what_it_lets_tap() {
    // Krenko has just come down with three Goblins: haste for him is four more now, not next turn
    for card in ["Goblin Warchief", "Goblin Chieftain"] {
        let mut t = w(2);
        for _ in 0..3 { t.put(0, GOBLIN, 1); }
        let c = t.c(KRENKO);
        t.0.enter(c, 0, 0, 0, false, false, None);
        t.0.settle();
        t.hand(0, "Goblin Matron");
        library(&mut t, 0, &["Swamp", KIKI, "Swamp"]);
        t.hand(0, card);
        for p in 1..4 { t.put(p, "Swamp", 3); }
        t.0.main_phase();
        assert!(t.n(0, card) == 1 && t.n(0, GOBLIN) >= 8, "{card}");
    }
}
#[test]
fn nobody_dies_to_repercussion_with_an_outlet() {
    // 13 damage to each creature is 13 to its controller: ten Goblins are sacrificed first
    let mut t = w(3);
    t.put(0, "Sling-Gang Lieutenant", 1);
    for _ in 0..9 { t.put(0, GOBLIN, 1); }
    t.put(1, "Repercussion", 1);
    t.put(1, "Mountain", 9);
    t.0.active = 1;
    t.hand(1, "Blasphemous Act");
    let k = t.0.pl[1].hand.len() - 1;
    t.0.act(1, Action::Cast(From::Hand(k), 0));
    t.0.settle();
    assert_eq!((t.0.pl[0].alive, t.life(0)), (true, 50));
}
// ---- the last steps of a combo
#[test]
fn a_search_for_the_last_piece_is_cast_and_wins() {
    // Goblin Matron (3) finds Lightning Crafter (4)
    for (lands, wins) in [(4, true), (2, false)] {
        let mut t = w(lands);
        t.0.pl[0].cmd_zone = false;
        t.put(0, KIKI, 1);
        t.put(0, "Sling-Gang Lieutenant", 1);
        t.hand(0, "Goblin Matron");
        library(&mut t, 0, &["Swamp", KREAT, "Swamp", CRAFTER, "Swamp"]);
        assert_eq!(t.0.last_steps(0).map(|x| x.1), wins.then_some(true));
        t.0.main_phase();
        assert_eq!(t.0.over && t.0.pl[0].alive, wins, "{lands}");
    }
}
#[test]
fn a_seat_that_searches_takes_the_last_steps_too() {
    // seat 0 searches, or another one at the table does
    for seats in [1, 2] {
        let mut t = w(4);
        t.0.mc = Some(crate::pilot::Mc { seats, rollouts: 2, top: 2, rounds: 1 });
        t.0.pl[0].cmd_zone = false;
        t.put(0, KIKI, 1);
        t.put(0, "Sling-Gang Lieutenant", 1);
        t.hand(0, "Goblin Matron");
        library(&mut t, 0, &["Swamp", KREAT, "Swamp", CRAFTER, "Swamp"]);
        t.0.main_phase();
        assert!(t.0.over && t.0.pl[0].alive, "{seats}");
    }
}
#[test]
fn a_ready_snoop_and_a_goblin_that_stacks_the_library_win() {
    // Kiki-Jiki goes on top; the last of the copies copies the Recruiter (the Harbinger), and the Lieutenant is on top
    for (card, lands) in [("Goblin Recruiter", 1), ("Boggart Harbinger", 2)] {
        for there in [true, false] {
            let mut t = w(lands);
            t.0.pl[0].cmd_zone = false;
            t.put(0, SNOOP, 1);
            t.hand(0, card);
            library(&mut t, 0, &["Swamp", KREAT, if there { "Sling-Gang Lieutenant" } else { "Swamp" }, KIKI, CRAFTER, KRENKO]);
            t.0.main_phase();
            assert_eq!(t.0.over && t.0.pl[0].alive, there, "{card}");
        }
    }
}
