//! Cards of satya.
use super::*;

fn t() -> T {
    let mut t = T::of("satya");
    t.0.pl[0].hand.clear();
    t
}
fn act(t: &mut T, id: u32, k: u8, x: i32) {
    let a = Action::Ability(id, k, x);
    assert!(t.0.legal(0, a), "not usable");
    t.0.act(0, a);
}
fn hand(t: &T, p: usize) -> usize {
    t.0.pl[p].hand.len()
}
fn kw(t: &T, id: u32) -> u64 {
    t.0.bf[t.0.idx(id).unwrap()].kw
}
fn energy(t: &T) -> i32 {
    t.0.pl[0].energy
}
fn on(t: &T, id: u32) -> bool {
    t.0.idx(id).is_some()
}
/// Puts a card on the battlefield the way it really enters, with its triggers.
fn enters(t: &mut T, p: u8, n: &str) -> u32 {
    let c = t.c(n);
    let id = t.0.enter(c, p, p, 0, false, false, None);
    t.0.settle();
    id
}
fn cost(s: &str) -> Cost {
    s.to_string().try_into().unwrap()
}
/// The library: these on top, the first one drawn first.
fn top(t: &mut T, names: &[&str]) {
    let c: Vec<CardId> = names.iter().rev().map(|n| t.c(n)).collect();
    t.0.pl[0].library.extend(c);
}
fn to_combat(t: &mut T) {
    t.0.phase = Phase::Combat;
}

// ---- energy: getting it, paying it, mana for it
#[test]
fn energy_doublers_add_first_then_double() {
    let mut t = t();
    enters(&mut t, 0, "Aether Hub");
    assert_eq!(energy(&t), 1);
    t.put(0, "Izzet Generatorium", 1);
    enters(&mut t, 0, "Aethertide Whale");
    assert_eq!(energy(&t), 8); // 6 + 1
    t.put(0, "Aether Refinery", 1);
    enters(&mut t, 0, "Unstable Amulet");
    assert_eq!(energy(&t), 14); // (2 + 1) * 2
    enters(&mut t, 1, "Unstable Amulet");
    assert_eq!((energy(&t), t.0.pl[1].energy), (14, 2));
}
#[test]
fn mana_for_energy_only_when_it_is_needed() {
    let mut t = t();
    t.put(0, "Aether Hub", 1);
    t.put(0, "Island", 1);
    t.0.pl[0].energy = 1;
    assert!(t.0.can_pay(0, &cost("{1}{U}"), None, 0) && t.0.can_pay(0, &cost("{U}{R}"), None, 0));
    // the Hub's energy can't be spent twice, and a cost in energy comes first
    assert!(!t.0.can_pay(0, &cost("{U}{R}{E}"), None, 0));
    assert!(t.0.can_pay(0, &cost("{1}{U}{E}"), None, 0) && !t.0.can_pay(0, &cost("{2E}"), None, 0));
    t.hand(0, "Era of Innovation"); // {1}{U}
    t.cast(0);
    assert_eq!(energy(&t), 1);
    let mut t = self::t();
    t.put(0, "Aether Hub", 1);
    t.put(0, "Island", 1);
    t.0.pl[0].energy = 1;
    t.hand(0, "Izzet Generatorium"); // {U}{R}
    t.cast(0);
    assert_eq!((energy(&t), t.0.pl[0].energy_paid), (0, 1));
    t.0.pl[0].energy = 0;
    let mut t = self::t();
    t.put(0, "Aether Hub", 1);
    assert!(!t.0.can_pay(0, &cost("{R}"), None, 0) && t.0.can_pay(0, &cost("{1}"), None, 0));
}
#[test]
fn conversion_apparatus_makes_three_colours() {
    let mut t = t();
    let a = t.put(0, "Conversion Apparatus", 1);
    t.0.pl[0].energy = 4;
    assert!(t.0.can_pay(0, &cost("{U}{R}{W}"), None, 0) && !t.0.can_pay(0, &cost("{1}{U}{R}{W}"), None, 0));
    assert!(!t.0.can_pay(0, &cost("{U}{R}{W}"), None, a));
    t.put(0, "Mountain", 1);
    t.hand(0, "Whirler Virtuoso"); // {1}{U}{R}, enters with 3 energy
    t.cast(0);
    assert_eq!(energy(&t), 4);
}
#[test]
fn coveted_jewel_makes_one_colour() {
    let mut t = t();
    t.put(0, "Coveted Jewel", 1);
    assert!(t.0.can_pay(0, &cost("{U}{U}{1}"), None, 0) && !t.0.can_pay(0, &cost("{U}{W}"), None, 0));
    t.put(0, "Mountain", 1);
    assert!(t.0.can_pay(0, &cost("{U}{U}{1}{R}"), None, 0) && !t.0.can_pay(0, &cost("{U}{W}{R}"), None, 0));
}
#[test]
fn goldspan_doubles_treasures() {
    let mut t = t();
    t.put(0, "Treasure", 1);
    assert!(!t.0.can_pay(0, &cost("{R}{R}"), None, 0));
    let d = t.put(0, "Goldspan Dragon", 1);
    assert!(t.0.can_pay(0, &cost("{R}{R}"), None, 0) && !t.0.can_pay(0, &cost("{R}{U}"), None, 0));
    t.hit(&[(d, 1)]);
    assert_eq!((t.n(0, "Treasure"), t.life(1)), (2, 36));
}
#[test]
fn treasures_spent_count_for_the_marvel() {
    let mut t = t();
    t.put(0, "Aetherworks Marvel", 1);
    t.put(0, "Treasure", 1);
    t.hand(0, "Sol Ring");
    t.cast(0);
    assert_eq!((energy(&t), t.n(0, "Treasure")), (1, 0));
    // a sacrificed Hart too, but nothing that is exiled
    let h = t.put(0, "Burnished Hart", 1);
    t.put(0, "Mountain", 3);
    act(&mut t, h, 0, 0);
    assert_eq!(energy(&t), 2);
    let i = t.0.idx(t.0.bf[0].id).unwrap();
    t.0.leave(i, How::Exile);
    t.0.settle();
    assert_eq!(energy(&t), 2);
}
#[test]
fn proliferate_adds_energy() {
    let mut t = t();
    t.0.pl[0].energy = 3;
    t.0.pl[1].energy = 3;
    t.put(0, "Island", 4);
    let v = t.put(0, "Whirler Virtuoso", 1);
    let i = t.0.idx(v).unwrap();
    t.0.bf[i].counters = 1;
    t.0.refresh();
    t.hand(0, "Tezzeret's Gambit");
    t.cast(0);
    assert_eq!((energy(&t), t.0.pl[1].energy, t.pt(v), hand(&t, 0)), (4, 3, (4, 5), 2));
}
#[test]
fn generatorium_draws_after_four_energy_paid() {
    let mut t = t();
    let g = t.put(0, "Izzet Generatorium", 1);
    let v = t.put(0, "Whirler Virtuoso", 1);
    t.0.pl[0].energy = 6;
    act(&mut t, v, 0, 0);
    assert!(!t.0.legal(0, Action::Ability(g, 0, 0)));
    act(&mut t, v, 0, 0);
    act(&mut t, g, 0, 0);
    assert_eq!((t.n(0, "Thopter"), hand(&t, 0), energy(&t)), (2, 1, 0));
}
#[test]
fn blaster_hulk_is_cheaper_after_paying_energy() {
    let mut t = t();
    let v = t.put(0, "Whirler Virtuoso", 1);
    t.0.pl[0].energy = 3;
    let k = |t: &T| t.0.spell_cost(0, t.c("Blaster Hulk"), From::Hand(0), 0).mv();
    assert_eq!(k(&t), 8);
    act(&mut t, v, 0, 0);
    assert_eq!(k(&t), 5);
    t.0.pl[0].energy_paid = 9;
    assert_eq!(k(&t), 2); // {R}{R} stays
}
#[test]
fn blaster_hulk_shoots() {
    let mut t = t();
    let h = t.put(0, "Blaster Hulk", 1);
    t.0.pl[0].energy = 6;
    t.put(1, "Goldspan Dragon", 1);
    t.put(2, "Aetherstorm Roc", 1);
    // 2 more energy make 8: four damage to the Dragon, three to the Roc, one to a player
    t.hit(&[(h, 1)]);
    assert_eq!((energy(&t), t.n(1, "Goldspan Dragon"), t.n(2, "Aetherstorm Roc")), (0, 0, 0));
    assert_eq!(t.life(1) + t.life(2) + t.life(3), 120 - 8 - 1);
}

// ---- Satya
#[test]
fn satya_copies_an_attacker_and_keeps_it_for_energy() {
    let mut t = t();
    let s = t.put(0, "Satya, Aetherflux Genius", 1);
    t.put(0, "Burnished Hart", 1); // mana value 3
    t.0.pl[0].energy = 1;
    t.hit(&[(s, 1)]);
    // 3 from Satya, 2 from the attacking copy
    assert_eq!((t.n(0, "Burnished Hart"), t.life(1), energy(&t)), (2, 35, 3));
    let copy = t.0.bf.iter().find(|m| m.copy).unwrap().id;
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    assert_eq!((t.n(0, "Burnished Hart"), energy(&t)), (2, 0));
    let m = &t.0.bf[t.0.idx(copy).unwrap()];
    assert!(m.until.is_none() && !m.ransom);
    // it isn't sacrificed a turn later either
    t.0.end_turn();
    assert!(on(&t, copy));
}
#[test]
fn without_the_energy_the_copy_goes() {
    let mut t = t();
    let s = t.put(0, "Satya, Aetherflux Genius", 1);
    t.put(0, "Goldspan Dragon", 1); // mana value 5
    t.hit(&[(s, 1)]);
    assert_eq!((t.n(0, "Goldspan Dragon"), energy(&t), t.life(1)), (2, 2, 40 - 3 - 4));
    t.0.end_turn();
    assert_eq!((t.n(0, "Goldspan Dragon"), energy(&t)), (1, 2));
}
#[test]
fn a_copied_legend_costs_the_copy() {
    let mut t = t();
    t.put(0, "Brudiclad, Telchor Engineer", 1);
    let c = t.0.bf[0].id;
    t.0.copy_token(c, 0, 1, false, None, None);
    t.0.settle();
    assert!(on(&t, c) && t.0.bf.iter().all(|m| !m.copy));
}

// ---- tokens
#[test]
fn refinery_makes_a_token_as_big_as_the_energy() {
    let mut t = t();
    let r = t.put(0, "Aether Refinery", 1);
    t.0.pl[0].energy = 3;
    act(&mut t, r, 0, 0);
    // 1 doubled on top of 3; what isn't in the token is still in the bank
    let a = t.0.bf.iter().find(|m| m.card == t.c("Aetherborn")).map_or(0, |m| m.p);
    assert_eq!(a + energy(&t), 5);
    assert!(a > 0);
    // and a copy of the token is as big
    let id = t.0.bf.last().unwrap().id;
    t.0.copy_token(id, 0, 1, false, None, None);
    t.0.settle();
    assert_eq!(t.0.bf.last().unwrap().p, a);
}
#[test]
fn fabricate_and_cayth() {
    let mut t = t();
    let c = enters(&mut t, 0, "Cayth, Famed Mechanist");
    // a counter (4/4) or a Servo
    assert_eq!(t.pt(c).0 - 3 + t.n(0, "Servo") as i32, 1);
    let servos = t.n(0, "Servo");
    let h = enters(&mut t, 0, "Burnished Hart");
    assert_eq!(t.pt(h).0 - 2 + (t.n(0, "Servo") - servos) as i32, 1);
    // tokens don't get it
    let n = t.0.bf.len();
    enters(&mut t, 0, "Thopter");
    assert_eq!((t.0.bf.len(), t.pt(t.0.bf.last().unwrap().id)), (n + 1, (1, 1)));
}
#[test]
fn angel_of_invention() {
    let mut t = t();
    let v = t.put(0, "Whirler Virtuoso", 1);
    let a = enters(&mut t, 0, "Angel of Invention");
    assert_eq!(t.pt(v), (3, 4));
    if t.n(0, "Servo") == 2 { assert_eq!(t.pt(a), (2, 1)) } else { assert_eq!(t.pt(a), (4, 3)) }
}
#[test]
fn cayth_populates_or_proliferates() {
    let mut t = t();
    let c = t.put(0, "Cayth, Famed Mechanist", 1);
    t.put(0, "Construct 6/12", 1);
    t.put(0, "Mountain", 2);
    act(&mut t, c, 0, 0);
    assert_eq!(t.n(0, "Construct 6/12"), 2);
}
#[test]
fn brudiclad_turns_tokens_into_the_best_one() {
    let mut t = t();
    let b = t.put(0, "Brudiclad, Telchor Engineer", 1);
    t.put(0, "Construct 6/12", 1);
    t.put(0, "Servo", 2);
    to_combat(&mut t);
    t.0.combats(None);
    // two Servos and the new Myr
    assert_eq!((t.n(0, "Construct 6/12"), t.n(0, "Servo"), t.n(0, "Phyrexian Myr")), (4, 0, 0));
    assert_eq!(t.pt(b), (4, 4));
    assert!(t.0.bf.iter().filter(|m| m.card == t.c("Construct 6/12")).all(|m| m.kw & HASTE != 0));
}
#[test]
fn legion_loyalty_gives_myriad() {
    let mut t = t();
    let v = t.put(0, "Whirler Virtuoso", 1);
    t.put(0, "Legion Loyalty", 1);
    t.hit(&[(v, 1)]);
    // the copies enter and give energy (maybe spent on Thopters already), hit the other two players, and are gone after combat
    assert_eq!((t.life(1), t.life(2), t.life(3)), (38, 38, 38));
    assert_eq!((t.n(0, "Whirler Virtuoso"), energy(&t) + 3 * t.n(0, "Thopter") as i32), (1, 6));
}
#[test]
fn demonstrate_gives_a_copy_each() {
    let mut t = t();
    t.put(0, "Silverquill Lecturer", 1);
    t.put(0, "Mountain", 4);
    t.hand(0, "Solemn Simulacrum");
    t.cast(0);
    let theirs: usize = (1..4).map(|p| t.n(p, "Solemn Simulacrum")).sum();
    // none, or one more for us and one for one opponent
    assert!((t.n(0, "Solemn Simulacrum"), theirs) == (2, 1) || (t.n(0, "Solemn Simulacrum"), theirs) == (1, 0));
    assert_eq!(t.0.bf.iter().filter(|m| m.copy).count(), 2 * theirs);
}

// ---- abilities paid with energy
#[test]
fn aurora_shifter_becomes_a_copy_and_keeps_its_ability() {
    let mut t = t();
    let s = t.put(0, "Aurora Shifter", 1);
    let d = t.put(0, "Goldspan Dragon", 1);
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].tapped = true;
    t.0.pl[0].energy = 3;
    to_combat(&mut t);
    let v = t.0.view(0);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    assert_eq!((t.n(0, "Goldspan Dragon"), t.pt(s), energy(&t)), (2, (4, 4), 1));
    t.0.combats(Some(vec![(s, 1)]));
    // four damage: four energy, by the ability it kept; the Dragon's own trigger makes a Treasure
    assert_eq!((t.life(1), energy(&t), t.n(0, "Treasure")), (36, 5, 1));
    // for good, and it is an Aurora Shifter again elsewhere
    t.0.end_turn();
    assert_eq!(t.pt(s), (4, 4));
    let i = t.0.idx(s).unwrap();
    t.0.leave(i, How::Destroy);
    assert!(t.0.pl[0].gy.contains(&t.c("Aurora Shifter")));
}
#[test]
fn miner_and_whale_get_out_of_the_way() {
    let mut t = t();
    let m = t.put(0, "Aethergeode Miner", 1);
    t.0.pl[0].energy = 2;
    let bolt = t.c("Lightning Bolt");
    t.0.pl[1].hand = vec![bolt];
    t.put(1, "Mountain", 1);
    // no creature but the Miner, and nobody to finish off
    t.0.active = 1;
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    if energy(&t) == 0 {
        assert!(!on(&t, m) && t.n(0, "Aethergeode Miner") == 1);
    } else { assert!(on(&t, m)) }
}
#[test]
fn battlewagon_and_harvester() {
    let mut t = t();
    let b = t.put(0, "Bespoke Battlewagon", 1);
    act(&mut t, b, 0, 0);
    assert_eq!(energy(&t), 2);
    assert!(!t.0.legal(0, Action::Ability(b, 2, 0)));
    t.0.pl[0].energy = 7;
    act(&mut t, b, 3, 0);
    let i = t.0.idx(b).unwrap();
    assert!(t.0.bf[i].types & CREATURE != 0 && energy(&t) == 3);
    t.0.bf[i].tapped = false;
    act(&mut t, b, 2, 0);
    assert_eq!((hand(&t, 0), energy(&t)), (1, 0));
    t.0.end_turn();
    assert!(t.0.bf[t.0.idx(b).unwrap()].types & CREATURE == 0);
}
#[test]
fn squall_bounces_all_others() {
    let mut t = t();
    let a = t.put(0, "Aethersquall Ancient", 1);
    t.put(0, "Thopter", 1);
    t.put(1, "Rapacious Dragon", 1);
    t.0.pl[0].energy = 5;
    t.0.turn = 0;
    t.0.begin_turn();
    assert_eq!(energy(&t), 8);
    act(&mut t, a, 0, 0);
    assert!(on(&t, a) && t.n(0, "Thopter") == 0 && t.n(1, "Rapacious Dragon") == 0);
    assert!(t.0.pl[1].hand.contains(&t.c("Rapacious Dragon")));
}
#[test]
fn roc_pays_to_tap_a_blocker() {
    let mut t = t();
    let r = enters(&mut t, 0, "Aetherstorm Roc");
    assert_eq!(energy(&t), 1); // its own entering counts
    t.0.pl[0].energy = 2;
    let i = t.0.idx(r).unwrap();
    t.0.bf[i].sick = false;
    let d = t.put(1, "Dragon 5/5", 1);
    t.hit(&[(r, 1)]);
    assert_eq!((energy(&t), t.pt(r), t.life(1)), (0, (4, 4), 36));
    assert!(t.0.bf[t.0.idx(d).unwrap()].tapped);
}
#[test]
fn marvel_casts_from_the_top_six() {
    let mut t = t();
    let m = t.put(0, "Aetherworks Marvel", 1);
    t.0.pl[0].energy = 6;
    top(&mut t, &["Island", "Burnished Hart", "Blaster Hulk", "Plains", "Plains", "Mountain"]);
    let n = t.0.pl[0].library.len();
    act(&mut t, m, 0, 0);
    assert_eq!((t.n(0, "Blaster Hulk"), energy(&t), t.0.pl[0].library.len()), (1, 0, n - 1));
}
#[test]
fn raptor_casts_for_energy_only_from_hand() {
    let go = |from_hand: bool, card: &str| {
        let mut t = t();
        top(&mut t, &["Island", card, "Plains"]);
        let n = t.0.pl[0].library.len();
        if from_hand {
            t.put(0, "Mountain", 2);
            t.hand(0, "Amped Raptor");
            t.cast(0);
        } else { enters(&mut t, 0, "Amped Raptor"); }
        (t.n(0, card), energy(&t), n - t.0.pl[0].library.len())
    };
    assert_eq!(go(true, "Izzet Generatorium"), (1, 0, 2));
    assert_eq!(go(true, "Burnished Hart"), (0, 2, 2)); // costs 3
    assert_eq!(go(false, "Izzet Generatorium"), (0, 2, 0));
}
#[test]
fn lightning_runner_fights_twice() {
    let mut t = t();
    let r = t.put(0, "Lightning Runner", 1);
    let h = t.put(0, "Salvation Colossus", 1);
    t.0.pl[0].energy = 6;
    for p in 1..4 { t.0.pl[p].life = 34 }
    to_combat(&mut t);
    t.0.combats(None);
    // (2 + 2) * 2 and 9 damage, then (2 + 4) * 2 and 9; the second attack gives 2 energy
    let lost: i32 = (1..4).map(|p| 34 - t.life(p)).sum();
    assert_eq!((lost, energy(&t)), (38, 2)); // enough for one player
    assert!(on(&t, r) && on(&t, h));
}
#[test]
fn salvation_colossus_unearthed() {
    let mut t = t();
    let c = t.c("Salvation Colossus");
    t.0.pl[0].gy.push(c);
    let v = t.put(0, "Whirler Virtuoso", 1);
    t.0.pl[0].energy = 8;
    let a = Action::GyAbility(0, 0);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!((t.n(0, "Salvation Colossus"), energy(&t)), (1, 0));
    let id = t.0.bf.last().unwrap().id;
    t.hit(&[(id, 1), (v, 1)]);
    assert_eq!(t.life(1), 40 - 9 - 4); // the Virtuoso has +2/+2
    t.0.end_turn();
    assert!(!on(&t, id) && !t.0.pl[0].gy.contains(&c));
}
#[test]
fn sphinx_turns_life_into_cards() {
    let mut t = t();
    let s = t.put(0, "Sphinx of the Revelation", 1);
    t.hit(&[(s, 1)]);
    assert_eq!((t.life(0), energy(&t)), (44, 4));
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].tapped = false;
    t.put(0, "Island", 2);
    t.put(0, "Plains", 1);
    assert!(!t.0.legal(0, Action::Ability(s, 0, 5)));
    act(&mut t, s, 0, 3);
    assert_eq!((hand(&t, 0), energy(&t)), (3, 1));
}
#[test]
fn electromancer_counts_excess_damage() {
    let mut t = t();
    let e = t.put(0, "Overclocked Electromancer", 1);
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].counters = 3;
    t.0.refresh();
    t.put(1, "Servo", 1);
    t.0.pl[1].life = 4;
    // 5 power doubled: a Servo that chumps takes 10, nine too many
    t.hit(&[(e, 1)]);
    assert_eq!((t.n(1, "Servo"), energy(&t), t.pt(e)), (0, 9, (10, 5)));
}
#[test]
fn stone_idol_and_cartographer() {
    let mut t = t();
    let s = t.put(0, "Stone Idol Generator", 1);
    let c = t.put(0, "Roil Cartographer", 1);
    enters(&mut t, 0, "Island");
    assert_eq!(energy(&t), 1);
    t.0.pl[0].energy = 11;
    t.hit(&[(c, 1)]);
    assert_eq!(energy(&t), 12);
    act(&mut t, s, 0, 0);
    assert_eq!(t.n(0, "Construct 6/12"), 1);
    let i = t.0.idx(c).unwrap();
    t.0.bf[i].tapped = false;
    act(&mut t, c, 0, 0);
    assert_eq!((hand(&t, 0), energy(&t)), (3, 0));
}
#[test]
fn scurry_counts_its_gremlins() {
    let mut t = t();
    t.put(0, "Whirler Virtuoso", 1);
    let s = enters(&mut t, 0, "Scurry of Gremlins");
    assert_eq!((t.n(0, "Gremlin"), energy(&t)), (2, 3));
    t.0.pl[0].energy = 4;
    act(&mut t, s, 0, 0);
    let g = t.0.bf.last().unwrap().id;
    assert_eq!(t.pt(g), (2, 1));
    assert!(kw(&t, g) & HASTE != 0);
}

// ---- the others
#[test]
fn ripper_reconfigures() {
    let mut t = t();
    let r = t.put(0, "Razorfield Ripper", 1);
    let v = t.put(0, "Burnished Hart", 1);
    t.0.pl[0].energy = 5;
    // no mana: the energy pays
    t.0.act(0, Action::Equip(r, v));
    assert!(t.0.bf[t.0.idx(r).unwrap()].types & CREATURE == 0 && energy(&t) == 2);
    assert!(!t.0.legal(0, Action::Equip(r, 0)));
    t.hit(&[(v, 1)]);
    assert_eq!((energy(&t), t.pt(v), t.life(1)), (3, (5, 5), 35));
    t.put(0, "Island", 2);
    t.0.act(0, Action::Equip(r, 0));
    assert!(t.0.bf[t.0.idx(r).unwrap()].types & CREATURE != 0 && energy(&t) == 3);
}
#[test]
fn a_ripper_that_cannot_attack_goes_onto_one_that_can() {
    let mut t = t();
    let r = t.put(0, "Razorfield Ripper", 1);
    let i = t.0.idx(r).unwrap();
    t.0.bf[i].sick = true;
    t.put(0, "Thopter", 1);
    t.put(0, "Island", 2);
    t.0.pl[0].energy = 6;
    for p in 1..4 { t.0.pl[p].life = 8 } // the Thopter hits for 1 + 7
    t.0.phase = Phase::Main1;
    t.0.main_phase();
    assert!(t.0.bf[t.0.idx(r).unwrap()].attached != 0);
}
#[test]
fn aether_heart_gives_a_turn() {
    let mut t = t();
    let h = enters(&mut t, 0, "Gonti's Aether Heart");
    assert_eq!(energy(&t), 2);
    enters(&mut t, 0, "Sol Ring");
    assert_eq!(energy(&t), 4);
    t.0.pl[0].energy = 8;
    act(&mut t, h, 0, 0);
    assert!(!on(&t, h) && !t.0.pl[0].gy.contains(&t.c("Gonti's Aether Heart")));
    t.0.end_turn();
    assert_eq!(t.0.active, 0);
    t.0.end_turn();
    assert_eq!(t.0.active, 1);
    // taken on somebody else's turn: the order goes on from there
    t.0.extra_turns.push(0);
    t.0.end_turn();
    assert_eq!(t.0.active, 0);
    t.0.end_turn();
    assert_eq!(t.0.active, 2);
}
#[test]
fn coup_takes_what_the_energy_pays_for() {
    let mut t = t();
    let big = t.put(1, "Goldspan Dragon", 1); // mana value 5: too much for 4 energy
    let small = t.put(2, "Burnished Hart", 1);
    t.put(0, "Island", 5);
    t.hand(0, "Confiscation Coup");
    t.cast(0);
    assert_eq!((t.n(0, "Burnished Hart"), energy(&t)), (1, 1));
    assert!(t.0.bf[t.0.idx(big).unwrap()].ctrl == 1 && t.0.bf[t.0.idx(small).unwrap()].sick);
    // it is still its owner's card
    let i = t.0.idx(small).unwrap();
    t.0.leave(i, How::Destroy);
    assert!(t.0.pl[2].gy.contains(&t.c("Burnished Hart")));
}
#[test]
fn jewel_goes_to_whoever_gets_through() {
    let mut t = t();
    let j = t.put(0, "Coveted Jewel", 1);
    let d = t.put(1, "Dragon 5/5", 1);
    let n = hand(&t, 1);
    t.0.active = 1;
    t.hit(&[(d, 2)]);
    assert_eq!(t.0.bf[t.0.idx(j).unwrap()].ctrl, 0);
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].tapped = false;
    t.hit(&[(d, 0)]);
    let m = &t.0.bf[t.0.idx(j).unwrap()];
    assert_eq!((m.ctrl, m.owner, m.tapped, hand(&t, 1)), (1, 0, false, n + 3));
    // and it comes home when that player is out
    t.0.pl[1].life = 0;
    t.0.settle();
    assert_eq!(t.0.bf[t.0.idx(j).unwrap()].ctrl, 0);
}
#[test]
fn apparition_leaves_an_illusion() {
    let mut t = t();
    let ring = t.put(1, "Burnished Hart", 1);
    let a = enters(&mut t, 0, "Skyclave Apparition");
    assert!(!on(&t, ring));
    let i = t.0.idx(a).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    let m = t.0.bf.iter().find(|m| m.card == t.c("Illusion")).unwrap();
    assert_eq!((m.ctrl, m.p, m.t), (1, 3, 3));
}
#[test]
fn midnight_clock_at_twelve() {
    let mut t = t();
    let c = t.put(0, "Midnight Clock", 1);
    let i = t.0.idx(c).unwrap();
    t.0.bf[i].charge = 10;
    let (a, b) = (t.c("Farewell"), t.c("Sol Ring"));
    t.0.pl[0].gy.push(a);
    t.0.pl[0].hand.push(b);
    let all = t.0.pl[0].library.len() + 2;
    // every upkeep, not only its controller's
    t.0.active = 1;
    t.0.begin_turn();
    assert_eq!(t.0.bf[t.0.idx(c).unwrap()].charge, 11);
    t.0.active = 2;
    t.0.begin_turn();
    assert!(!on(&t, c));
    assert_eq!((hand(&t, 0), t.0.pl[0].gy.len(), t.0.pl[0].library.len()), (7, 0, all - 7));
}
#[test]
fn coalition_relic_stores_mana() {
    let mut t = t();
    let r = t.put(0, "Coalition Relic", 1);
    act(&mut t, r, 0, 0);
    assert_eq!(t.0.bf[t.0.idx(r).unwrap()].charge, 1);
    t.0.begin_turn();
    assert_eq!((t.0.pl[0].pool.iter().sum::<i32>(), t.0.mana_available(0), t.0.bf[t.0.idx(r).unwrap()].charge), (1, 2, 0));
}
#[test]
fn hourglass_counts_and_returns() {
    let mut t = t();
    let h = t.put(0, "Hourglass of the Lost", 1);
    t.0.pl[0].gy = ["Burnished Hart", "Mind Stone", "Aethergeode Miner", "Plains", "Akroma's Will"].map(|n| *db().index.get(n).unwrap_or(&0)).into_iter().filter(|&c| c != 0).collect();
    t.hand(0, "Jolted Awake"); // {W}
    t.0.pl[0].energy = 0;
    assert!(t.0.can_pay(0, &cost("{W}"), None, 0));
    t.0.act(0, Action::Ability(h, 0, 0));
    let i = t.0.idx(h).unwrap();
    assert_eq!((t.0.bf[i].charge, t.0.pl[0].pool[0]), (1, 1));
    t.0.bf[i].charge = 3;
    t.0.bf[i].tapped = false;
    act(&mut t, h, 1, 2);
    // mana value 2 only: the Miner, not the Hart, the land or the spell
    assert_eq!((t.n(0, "Aethergeode Miner"), t.n(0, "Burnished Hart"), t.n(0, "Plains")), (1, 0, 0));
    assert!(!on(&t, h));
}
#[test]
fn hourglass_gets_a_counter_as_it_pays() {
    let mut t = t();
    let h = t.put(0, "Hourglass of the Lost", 1);
    let v = t.c("Burnished Hart");
    t.0.pl[0].gy.push(v);
    t.hand(0, "Jolted Awake");
    t.cast(0);
    assert_eq!(t.0.bf[t.0.idx(h).unwrap()].charge, 1);
    // 2 energy are too few for the Hart
    assert_eq!((energy(&t), t.n(0, "Burnished Hart")), (2, 0));
}
#[test]
fn jolted_awake_returns_a_card() {
    let mut t = t();
    t.put(0, "Plains", 1);
    let v = t.c("Burnished Hart");
    t.0.pl[0].gy.push(v);
    t.0.pl[0].energy = 1;
    t.hand(0, "Jolted Awake");
    t.cast(0);
    assert_eq!((energy(&t), t.n(0, "Burnished Hart")), (0, 1));
}
#[test]
fn localized_destruction_spares_one_power() {
    let mut t = t();
    let g = t.put(0, "Blaster Hulk", 1);
    t.put(0, "Servo", 1);
    t.put(1, "Dragon 5/5", 1);
    t.put(0, "Plains", 5);
    t.0.pl[0].energy = 7;
    t.hand(0, "Localized Destruction");
    t.cast(0);
    assert_eq!((on(&t, g), t.n(0, "Servo"), t.n(1, "Dragon 5/5"), energy(&t)), (true, 0, 0, 0));
}
#[test]
fn farewell_leaves_what_is_ours() {
    let mut t = t();
    t.put(0, "Gonti's Aether Heart", 1);
    t.put(1, "Dragon 5/5", 3);
    t.put(0, "Plains", 6);
    let c = t.c("Rapacious Dragon");
    t.0.pl[1].gy.push(c);
    t.hand(0, "Farewell");
    t.cast(0);
    assert_eq!((t.n(1, "Dragon 5/5"), t.n(0, "Gonti's Aether Heart")), (0, 1));
}
#[test]
fn akromas_will_with_and_without_a_commander() {
    let mut t = t();
    let v = t.put(0, "Whirler Virtuoso", 1);
    t.put(0, "Satya, Aetherflux Genius", 1);
    t.put(0, "Plains", 4);
    t.hand(0, "Akroma's Will");
    t.cast(0);
    let all = FLYING | VIGILANCE | DOUBLE | LIFELINK | INDESTRUCTIBLE | PROTECTION;
    assert_eq!(kw(&t, v) & all, all);
    // coloured creatures can't block it, coloured damage does nothing, colourless damage does
    let d = t.put(1, "Dragon 5/5", 1);
    let s = t.put(1, "Servo", 1);
    let (i, j, k) = (t.0.idx(v).unwrap(), t.0.idx(d).unwrap(), t.0.idx(s).unwrap());
    assert!(!t.0.can_block(&t.0.bf[j], PROTECTION) && t.0.can_block(&t.0.bf[k], PROTECTION));
    let (x, y) = (t.0.view(j), t.0.view(k));
    t.0.dmg_perm(i, 5, &x);
    assert_eq!(t.0.bf[i].dmg, 0);
    t.0.dmg_perm(i, 1, &y);
    assert_eq!(t.0.bf[i].dmg, 1);
    let mut t = self::t();
    let v = t.put(0, "Whirler Virtuoso", 1);
    t.put(0, "Plains", 4);
    t.hand(0, "Akroma's Will");
    t.cast(0);
    assert!(matches!(kw(&t, v) & all, k if k == FLYING | VIGILANCE | DOUBLE || k == LIFELINK | INDESTRUCTIBLE | PROTECTION));
}
#[test]
fn grenzo_goads_or_steals() {
    let mut t = t();
    t.put(0, "Grenzo, Havoc Raiser", 1);
    let v = t.put(0, "Whirler Virtuoso", 1);
    let c = t.c("Rapacious Dragon"); // {4}{R}
    t.0.pl[1].library.push(c);
    t.put(0, "Island", 5);
    t.hit(&[(v, 1)]);
    let e = &t.0.pl[0].exile;
    assert!(e.len() == 1 && e[0].card == c && e[0].owner == 1 && e[0].any);
    // red mana isn't needed, and the card ends in its owner's graveyard
    t.0.phase = Phase::Main2;
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)));
    t.0.act(0, Action::Cast(From::Exile(0), 0));
    assert_eq!((t.n(0, "Rapacious Dragon"), t.n(0, "Treasure")), (1, 2));
    let i = t.0.bf.iter().position(|m| m.card == c).unwrap();
    t.0.leave(i, How::Destroy);
    assert!(t.0.pl[1].gy.contains(&c) && !t.0.pl[0].gy.contains(&c));
}
#[test]
fn a_goaded_creature_attacks_somebody_else() {
    let mut t = t();
    let d = t.put(1, "Dragon 5/5", 1);
    // it would die to any of them, and has the most to gain from player 1
    for p in [0, 2, 3] { t.put(p, "Dragon 6/6", 2); }
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].goaded = 1;
    t.0.active = 1;
    to_combat(&mut t);
    let a = t.0.choose_attacks();
    assert!(a.len() == 1 && a[0].1 != 0);
    // until the goader's next turn
    t.0.active = 0;
    t.0.begin_turn();
    assert_eq!(t.0.bf[t.0.idx(d).unwrap()].goaded, 0);
}
#[test]
fn the_gearhulk_draws_or_burns() {
    let mut t = t();
    top(&mut t, &["Blaster Hulk", "Farewell", "Goldspan Dragon"]); // 8 + 6 + 5
    enters(&mut t, 0, "Combustible Gearhulk");
    let lost: i32 = (1..4).map(|p| 40 - t.life(p)).sum();
    assert!((hand(&t, 0), lost, t.0.pl[0].gy.len()) == (3, 0, 0) || (hand(&t, 0), lost, t.0.pl[0].gy.len()) == (0, 19, 3));
}
#[test]
fn amulet_keeps_one_card_and_pings() {
    let mut t = t();
    let a = t.put(0, "Unstable Amulet", 1);
    t.0.pl[0].energy = 4;
    top(&mut t, &["Sol Ring", "Mind's Desire"].iter().copied().filter(|n| db().index.contains_key(*n)).collect::<Vec<_>>());
    act(&mut t, a, 0, 0);
    assert_eq!(t.0.pl[0].exile.len(), 1);
    t.0.end_turn();
    assert_eq!(t.0.pl[0].exile.len(), 1); // still there
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].tapped = false;
    t.0.active = 0;
    t.put(0, "Island", 1);
    t.0.act(0, Action::Cast(From::Exile(0), 0));
    assert_eq!((t.life(1), t.life(2), t.life(3), t.n(0, "Sol Ring")), (39, 39, 39, 1));
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].tapped = false;
    act(&mut t, a, 0, 0);
    let first = t.0.pl[0].exile[0].card;
    t.0.pl[0].energy = 2;
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].tapped = false;
    top(&mut t, &["Farewell"]);
    act(&mut t, a, 0, 0);
    assert_eq!(t.0.pl[0].exile.iter().map(|e| e.card).collect::<Vec<_>>(), vec![t.c("Farewell")]);
    let _ = first;
}
#[test]
fn racer_gives_jump_start() {
    let mut t = t();
    let r = t.put(0, "Filigree Racer", 1);
    let c = t.c("Tezzeret's Gambit");
    t.0.pl[0].gy.push(c);
    t.put(0, "Island", 4);
    t.hand(0, "Sol Ring");
    t.0.pl[0].energy = 2;
    let i = t.0.idx(r).unwrap();
    t.0.bf[i].crewed = true;
    t.0.refresh();
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    t.hit(&[(r, 1)]);
    assert_eq!(energy(&t), 0);
    assert!(t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    // the Sol Ring is discarded, two cards are drawn, the spell is exiled
    assert_eq!((hand(&t, 0), t.0.pl[0].gy.clone()), (2, vec![t.c("Sol Ring")]));
}
#[test]
fn face_breaker_plays_the_top_card() {
    let mut t = t();
    let f = t.put(0, "Professional Face-Breaker", 1);
    t.hit(&[(f, 1)]);
    assert_eq!(t.n(0, "Treasure"), 1);
    let x = t.0.bf.iter().find(|m| m.card == t.0.db.treasure).unwrap().id as i32;
    act(&mut t, f, 0, x);
    assert_eq!((t.n(0, "Treasure"), t.0.pl[0].exile.len()), (0, 1));
}
#[test]
fn satya_pod_is_sound() {
    conserved(["satya", "giada", "ghalta", "lathliss"], 300..330);
    conserved(["satya", "satya", "gisa", "sai"], 400..420);
}
#[test]
fn winning_beats_any_board() {
    // the board alone is worth more than 1000: the pilot still ends the game
    let mut t = T::of("satya");
    for _ in 0..60 { t.put(0, "Angel of Invention", 1); }
    for q in 2..4 { t.0.pl[q].alive = false; }
    t.0.pl[1].life = 2;
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert!(t.0.over);
}
#[test]
fn thopters_and_servos_without_end() {
    let start = |names: &[&str], energy: i32| {
        let mut t = T::of("satya");
        for n in names { t.put(0, n, 1); }
        t.0.pl[0].energy = energy;
        let k = t.0.deck(0).combos.iter().copied().find(|&k| t.0.combo_ready(0, k));
        if let Some(k) = k { t.0.start_combo(0, k) }
        // (40 or more: as many as kill everybody)
        (k.is_some(), t.n(0, "Thopter").min(40), t.n(0, "Servo").min(40), t.0.pl[0].energy)
    };
    const A: &str = "Whirler Virtuoso";
    const H: &str = "Gonti's Aether Heart";
    assert_eq!(start(&[A, H, "Decoction Module"], 3), (true, 40, 0, 0));
    assert_eq!(start(&[A, H, "Aether Refinery"], 3), (true, 40, 0, 80));
    assert_eq!(start(&[A, H, "Decoction Module", "Aetherstorm Roc"], 3), (true, 40, 0, 40));
    assert_eq!(start(&["Aethergeode Miner", "Cayth, Famed Mechanist", "Decoction Module"], 2), (true, 0, 40, 0));
    // no energy to start with, or nothing that brings the third energy
    assert!(!start(&[A, H, "Decoction Module"], 2).0);
    assert!(!start(&[A, H], 9).0);
}
#[test]
fn tokens_without_end_stop_once_there_are_enough() {
    // (Brudiclad turns the Thopters into something else: all creature tokens count, not only Thopters)
    let mut t = T::of("satya");
    for n in ["Whirler Virtuoso", "Gonti's Aether Heart", "Aether Refinery", "Salvation Colossus", "Brudiclad, Telchor Engineer"] { t.put(0, n, 1); }
    t.0.pl[0].energy = 99;
    let ready = |t: &T| t.0.deck(0).combos.iter().any(|&k| t.0.combo_ready(0, k));
    assert!(ready(&t));
    t.put(0, "Thopter", 41);
    assert!(!ready(&t));
    let c = t.c("Salvation Colossus");
    for m in t.0.bf.iter_mut().filter(|m| m.card == t.0.db.index["Thopter"]) { (m.card, m.copy) = (c, true) }
    for m in &mut t.0.bf { if m.card == c { m.counters = 200 } } // (a creature of 209/209 is still a creature)
    t.0.refresh();
    assert_eq!(t.n(0, "Salvation Colossus"), 42);
    assert!(!ready(&t));
}
#[test]
fn a_crowd_of_colossi_pumps_at_once() {
    // 20 of them attack: each gets +2/+2 from the 19 others, the Thopter from all 20
    let mut t = T::of("satya");
    let ids: Vec<u32> = (0..20).map(|_| t.put(0, "Salvation Colossus", 1)).collect();
    let small = t.put(0, "Thopter", 1);
    for _ in 0..20 { t.0.pl[1].library.push(0) }
    t.0.pl[1].life = 9999;
    t.hit(&ids.iter().map(|&i| (i, 1)).collect::<Vec<_>>());
    let pt = |id: u32| { let m = &t.0.bf[t.0.idx(id).unwrap()]; (m.p, m.t) };
    assert!(ids.iter().all(|&i| pt(i) == (9 + 38, 9 + 38)), "{:?}", pt(ids[0]));
    assert_eq!(pt(small), (41, 41));
}
#[test]
fn bauble_is_cast_with_the_first_mana_and_used_for_a_land() {
    let mut t = t();
    t.put(0, "Plains", 1);
    t.hand(0, "Wayfarer's Bauble");
    t.0.main_phase();
    assert_eq!(t.n(0, "Wayfarer's Bauble"), 1);
    t.put(0, "Plains", 2);
    for m in &mut t.0.bf { m.tapped = false }
    t.0.pl[0].cmd_zone = false;
    let before = t.0.lands(0);
    t.0.main_phase();
    assert_eq!((t.n(0, "Wayfarer's Bauble"), t.0.lands(0)), (0, before + 1));
}
#[test]
fn an_army_without_end_is_big_enough_at_some_point() {
    // the Miner pays for itself with the Module, and each round makes a Servo
    let activations = |servos: usize| {
        let mut t = T::of("satya");
        for n in ["Aethergeode Miner", "Decoction Module", "Cayth, Famed Mechanist"] { t.put(0, n, 1); }
        t.put(0, "Servo", servos);
        t.0.pl[0].energy = 4;
        t.0.log = Some(vec![]);
        t.0.main_phase();
        t.0.log.as_ref().unwrap().iter().filter(|l| l.contains("activate Aethergeode Miner")).count()
    };
    assert!(activations(160) <= 3);
    // (up to 40 tokens the combo makes them all at once)
    assert!(activations(45) > 3);
}
#[test]
fn lightning_runner_and_satya_attack_without_end() {
    // Satya's trigger first: 2 + 2 + 4 = 8 energy for the next combat, and each one brings another Runner
    let run = |e: i32| {
        let mut t = T::of("satya");
        t.0.pl[0].cmd_zone = false;
        t.put(0, "Satya, Aetherflux Genius", 1);
        t.put(0, "Lightning Runner", 1);
        t.0.pl[0].energy = e;
        t.0.phase = Phase::Combat;
        t.0.combats(None);
        t
    };
    let t = run(6);
    assert!(t.0.over && t.0.pl[0].alive);
    assert!(!run(0).0.over);
}
#[test]
fn a_crowd_of_sphinxes_is_quick() {
    // each of 40 that connect gains 4 life, and all 40 see that: 1,600 triggers of 4 energy
    let mut t = T::of("satya");
    t.put(0, "Sphinx of the Revelation", 40);
    t.0.log = Some(vec![]);
    let att: Vec<(u32, u8)> = t.0.bf.iter().map(|m| (m.id, 1)).collect();
    t.0.combat(&att);
    assert_eq!(t.0.pl[0].life, 40 + 40 * 4);
    assert_eq!(t.0.pl[0].energy, 40 * 40 * 4);
    // seed 31014111 of satya, lathliss, kastral, wort: 62 of them, each weighed with every X, didn't end in 25 minutes
    let mut t = T::of("satya");
    t.put(0, "Island", 6);
    t.put(0, "Plains", 6);
    t.put(0, "Sphinx of the Revelation", 160);
    t.0.pl[0].energy = 30;
    let draws = |t: &T| t.0.actions(0, false).into_iter().filter(|a| matches!(a, Action::Ability(id, ..) if t.0.def(t.0.bf[t.0.idx(*id).unwrap()].card).name == "Sphinx of the Revelation")).collect::<Vec<_>>();
    let v = draws(&t);
    assert_eq!(v.len(), 2, "{v:?}");
    // the first one has been used: the next one takes its place
    let i = t.0.bf.iter().position(|m| m.types & CREATURE != 0).unwrap();
    t.0.bf[i].tapped = true;
    assert_eq!(draws(&t).len(), 2);
}
/// With 4 energy the attack of both makes 8: that pays for one more combat, in which the copy of the Runner makes energy as well, and there is as much left as
/// if the Runner had stayed at home.
#[test]
fn lightning_runner_attacks_for_one_more_combat() {
    for (life, e) in [(12, 4), (20, 4), (40, 4), (40, 5)] {
        let mut t = T::of("satya");
        t.0.pl[0].cmd_zone = false;
        t.put(0, "Satya, Aetherflux Genius", 1);
        t.put(0, "Lightning Runner", 1);
        t.0.pl[0].energy = e;
        for q in 1..4 { t.0.pl[q].life = life }
        t.0.log = Some(vec![]);
        t.0.phase = Phase::Combat;
        t.0.combats(None);
        assert!(t.0.log.as_ref().unwrap().iter().any(|l| l.contains("additional combat")), "{life} {e}");
        assert!(energy(&t) >= 5, "{life} {e}: {}", energy(&t));
    }
}
