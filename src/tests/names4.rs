//! Cards mapped by name, the fourth round (src/names4.rs, data/cards/common.json): what each is for, and the near miss.
use super::named::*;
use super::*;

fn start() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &["sai".into(), "ghalta".into()], vec![("names4".into(), std::fs::read_to_string("src/tests/names4.json").unwrap())]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("names4"), k("names4"), k("sai"), k("ghalta")], 7));
    t.0.turn = 5;
    t.0.pl[0].land_drops = 1;
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    t.0.log = Some(vec![]);
    t
}
#[test]
fn games_with_them_end() {
    use crate::human::{Auto, Human};
    let db = start().0.db;
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    for seed in 0..std::env::var("COUNT").ok().and_then(|x| x.parse().ok()).unwrap_or(24u64) {
        let mut g = Game::new(db, set(), &[k("names4"), k("names4"), k(["sai", "names4"][seed as usize % 2]), k("ghalta")], 1700 + seed);
        if seed % 3 == 0 { g.human = Some(Box::new(Human { auto: Some((Auto::Random(Rng(seed + 1)), vec![])), ..Human::new((seed % 2) as u8, vec![]) })) }
        g.mulligans();
        g.play();
        assert!(g.over, "seed {seed}");
        if let Some(h) = &g.human { for a in &h.auto.as_ref().unwrap().1 { super::seat::sound(a) } }
    }
}
fn at(t: &T, x: u32) -> usize { t.0.idx(x).unwrap() }
/// An attack of p's with these creatures, from the declaration on.
fn attack(t: &mut T, p: u8, att: &[(u32, u8)]) { for x in att { let i = at(t, x.0); t.0.bf[i].sick = false; } t.0.active = p; t.0.phase = Phase::Combat; t.0.combat(att); t.0.phase = Phase::Main2; t.0.settle() }
fn life(t: &T, p: usize) -> i32 { t.0.pl[p].life }
fn pt(t: &T, x: u32) -> (i32, i32) { let m = perm(t, x); (m.p, m.t) }
fn stock(t: &mut T, p: u8, of: &[&str]) { t.0.pl[p as usize].library.clear(); for n in of.iter().rev() { on_top(t, p, n) } }
fn sleeps(t: &mut T, x: u32) { let i = at(t, x); t.0.bf[i].tapped = true }
fn awake(t: &T, x: u32) -> bool { !perm(t, x).tapped }

fn count(t: &T, x: u32, k: &str) -> i32 { let i = at(t, x); let v = t.0.view(i); let mut c = t.0.ctx(v.ctrl, v); c.it = v; let n: crate::db::Num = serde_json::from_value(serde_json::Value::String(k.into())).unwrap(); t.0.num(&n, &c) }
fn named(t: &T, n: &str) -> Vec<u32> { let c = id(t, n); t.0.bf.iter().filter(|m| m.card == c).map(|m| m.id).collect() }

#[test]
fn what_cant_be_countered_and_what_is_cheaper() {
    let mut t = start();
    let s = on(&mut t, 0, "Surrak Dragonclaw");
    let e = on(&mut t, 0, "Llanowar Elves");
    assert!(has(&t, e, TRAMPLE) && !has(&t, s, TRAMPLE));
    on(&mut t, 0, "Thryx, the Sudden Storm");
    for (n, g) in [("Serra Angel", 2), ("Wrath of God", 2)] {
        let f = hold(&mut t, 0, n);
        let c = id(&t, n);
        assert_eq!(t.0.spell_cost(0, c, f, 0).g, if n == "Serra Angel" { g } else { g }, "{n}");
    }
    on(&mut t, 0, "Bureau Headmaster");
    let f = hold(&mut t, 0, "Skullclamp");
    let c = id(&t, "Skullclamp");
    assert_eq!(t.0.spell_cost(0, c, f, 0).mv(), 0);
}
#[test]
fn a_reactor_with_twenty_counters_wins() {
    let mut t = start();
    let r = on(&mut t, 0, "Darksteel Reactor");
    let i = at(&t, r);
    t.0.bf[i].charge = 18;
    upkeep(&mut t, 0);
    assert!(!t.0.over && perm(&t, r).charge == 19, "{}", log(&t));
    upkeep(&mut t, 0);
    assert!(t.0.over, "{}", log(&t));
}
#[test]
fn garna_asks_whether_it_attacked() {
    let mut t = start();
    on(&mut t, 0, "Garna, Bloodfist of Keld");
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Elvish Mystic"));
    let l = life(&t, 2);
    kill(&mut t, a);
    assert_eq!((life(&t, 2), t.0.pl[0].hand.len()), (l - 1, 0));
    let i = at(&t, b);
    t.0.bf[i].attacking = Some(1);
    kill(&mut t, b);
    assert_eq!((life(&t, 2), t.0.pl[0].hand.len()), (l - 1, 1), "{}", log(&t));
}
#[test]
fn anduril_looks_at_who_carries_it() {
    let mut t = start();
    let e = on(&mut t, 0, "Andúril, Flame of the West");
    let (a, l) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Isamaru, Hound of Konda"));
    let i = at(&t, e);
    t.0.bf[i].attached = a;
    t.0.refresh();
    let was = life(&t, 1);
    attack(&mut t, 0, &[(a, 1)]);
    assert_eq!((there(&t, 0, "Spirit 1/1"), life(&t, 1)), (2, was - 4), "{}", log(&t));
    let mut t = start();
    let e = on(&mut t, 0, "Andúril, Flame of the West");
    let l2 = on(&mut t, 0, "Isamaru, Hound of Konda");
    let _ = l;
    let i = at(&t, e);
    t.0.bf[i].attached = l2;
    t.0.refresh();
    let was = life(&t, 1);
    attack(&mut t, 0, &[(l2, 1)]);
    assert_eq!((there(&t, 0, "Spirit 1/1"), life(&t, 1)), (2, was - 7), "{}", log(&t));
}
#[test]
fn master_of_cruelties_leaves_one_life() {
    let mut t = start();
    let m = on(&mut t, 0, "Master of Cruelties");
    attack(&mut t, 0, &[(m, 1)]);
    assert_eq!(life(&t, 1), 1, "{}", log(&t));
}
#[test]
fn pizza_chimes_and_a_second_sun() {
    let mut t = start();
    on(&mut t, 0, "Ninja Pizza");
    let f = on(&mut t, 0, "Food");
    assert_eq!(t.0.mana_available(0), 1);
    let i = at(&t, f);
    let v = t.0.view(i);
    let _ = v;
    assert!(can(&mut t, 0, "Sol Ring", 0));
    let mut t = start();
    let c = on(&mut t, 0, "Victory Chimes");
    sleeps(&mut t, c);
    upkeep(&mut t, 1);
    assert!(awake(&t, c));
}
#[test]
fn nonbasic_lands_are_mountains_while_the_magus_lives() {
    let mut t = start();
    let m = on(&mut t, 1, "Magus of the Moon");
    let l = on(&mut t, 0, "Command Tower");
    assert!(perm(&t, l).subs & t.0.db.mountain != 0);
    kill(&mut t, m);
    assert!(perm(&t, l).subs & t.0.db.mountain == 0);
}
#[test]
fn k9_wards_only_while_untapped() {
    let mut t = start();
    let k = on(&mut t, 0, "K-9, Mark I");
    let l = on(&mut t, 0, "Isamaru, Hound of Konda");
    let e = on(&mut t, 0, "Llanowar Elves");
    assert!(t.0.ward_of(at(&t, l)).is_some() && t.0.ward_of(at(&t, e)).is_none() && t.0.ward_of(at(&t, k)).is_none());
    sleeps(&mut t, k);
    assert!(t.0.ward_of(at(&t, l)).is_none());
    let i = at(&t, k);
    t.0.bf[i].tapped = false;
    use_it(&mut t, k, 0);
    assert!(has(&t, l, UNBLOCKABLE) || has(&t, k, UNBLOCKABLE), "{}", log(&t));
}
#[test]
fn an_airbent_permanent_can_be_cast_again() {
    let mut t = start();
    let r = on(&mut t, 1, "Serra Angel");
    cast(&mut t, 0, "Airbending Lesson", 0);
    assert!(t.0.idx(r).is_none() && t.0.pl[1].exile.len() == 1 && t.0.pl[0].hand.len() == 1, "{}", log(&t));
}
#[test]
fn the_shuriken_makes_up_the_difference() {
    let mut t = start();
    let s = on(&mut t, 0, "Conformer Shuriken");
    let e = on(&mut t, 0, "Llanowar Elves");
    let a = on(&mut t, 1, "Serra Angel");
    let i = at(&t, s);
    t.0.bf[i].attached = e;
    t.0.refresh();
    attack(&mut t, 0, &[(e, 1)]);
    assert_eq!((pt(&t, e), awake(&t, a)), ((4, 4), false), "{}", log(&t));
}
#[test]
fn teferi_untaps_lands_and_puts_away() {
    let mut t = start();
    let p = on(&mut t, 0, "Teferi, Hero of Dominaria");
    let (a, b, c) = (on(&mut t, 0, "Island"), on(&mut t, 0, "Island"), on(&mut t, 0, "Island"));
    for x in [a, b, c] { sleeps(&mut t, x) }
    use_it(&mut t, p, 0);
    assert_eq!((t.0.pl[0].hand.len(), perm(&t, p).charge), (1, 5));
    end(&mut t, 0);
    assert_eq!([a, b, c].iter().filter(|x| awake(&t, **x)).count(), 2, "{}", log(&t));
    let i = at(&t, p);
    t.0.bf[i].used = 0;
    let r = on(&mut t, 1, "Serra Angel");
    let k = t.0.pl[1].library.len();
    t.0.active = 0;
    use_it(&mut t, p, 1);
    assert!(t.0.idx(r).is_none() && t.0.pl[1].library[k - 2] == id(&t, "Serra Angel"), "{}", log(&t));
    let i = at(&t, p);
    (t.0.bf[i].used, t.0.bf[i].charge) = (0, 8);
    let r = on(&mut t, 1, "Serra Angel");
    use_it(&mut t, p, 2);
    t.0.draw(0, 1);
    t.0.settle();
    assert!(t.0.idx(r).is_none() && gone(&t, 1, "Serra Angel") == 1, "{}", log(&t));
}
#[test]
fn a_battleship_wakes_at_five() {
    let mut t = start();
    let r = on(&mut t, 1, "Sol Ring");
    let e = on(&mut t, 1, "Llanowar Elves");
    let b = enters(&mut t, 0, "Extinguisher Battleship");
    assert!(t.0.idx(r).is_none() && t.0.idx(e).is_none() && t.0.idx(b).is_some(), "{}", log(&t));
    assert!(perm(&t, b).types & CREATURE == 0);
    let i = at(&t, b);
    t.0.bf[i].charge = 5;
    t.0.refresh();
    assert!(perm(&t, b).types & CREATURE != 0 && has(&t, b, FLYING | TRAMPLE) && pt(&t, b) == (10, 10));
}
#[test]
fn commanders_with_a_guild_artisan() {
    let mut t = start();
    on(&mut t, 0, "Guild Artisan");
    let c = on(&mut t, 0, "MacCready, Lamplight Mayor");
    let i = at(&t, c);
    t.0.bf[i].orig = None;
    t.0.pl[1].life = 30;
    attack(&mut t, 0, &[(c, 1)]);
    assert_eq!(there(&t, 0, "Treasure"), 0, "somebody has more life");
    let i = at(&t, c);
    t.0.bf[i].tapped = false;
    attack(&mut t, 0, &[(c, 2)]);
    assert_eq!(there(&t, 0, "Treasure"), 2, "{}", log(&t));
}
#[test]
fn a_shield_takes_the_damage() {
    let mut t = start();
    let s = on(&mut t, 0, "Pariah's Shield");
    let a = on(&mut t, 0, "Serra Angel");
    let was = life(&t, 0);
    let v = { let i = at(&t, a); t.0.view(i) };
    t.0.dmg_player(0, 3, &v, false);
    assert_eq!(life(&t, 0), was - 3, "attached to nothing");
    let i = at(&t, s);
    t.0.bf[i].attached = a;
    t.0.refresh();
    t.0.dmg_player(0, 3, &v, false);
    assert_eq!((life(&t, 0), perm(&t, a).dmg), (was - 3, 3));
}
#[test]
fn papalymo_takes_the_strongest_of_who_bled() {
    let mut t = start();
    let p = on(&mut t, 0, "Papalymo Totolymo");
    let (a, b, c) = (on(&mut t, 1, "Serra Angel"), on(&mut t, 1, "Llanowar Elves"), on(&mut t, 2, "Serra Angel"));
    t.0.lose_life(1, 1);
    use_it(&mut t, p, 0);
    assert!(t.0.idx(a).is_none() && t.0.idx(b).is_some() && t.0.idx(c).is_some(), "{}", log(&t));
    let mut t = start();
    on(&mut t, 0, "Papalymo Totolymo");
    let (l, m) = (life(&t, 2), life(&t, 0));
    cast(&mut t, 0, "Sol Ring", 0);
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!((life(&t, 2), life(&t, 0)), (l - 1, m + 1));
}
#[test]
fn a_legion_of_copies() {
    let mut t = start();
    on(&mut t, 1, "Serra Angel");
    on(&mut t, 1, "Vampire Nighthawk");
    on(&mut t, 0, "Llanowar Elves");
    cast(&mut t, 0, "Clone Legion", 0);
    assert_eq!((there(&t, 0, "Serra Angel"), there(&t, 0, "Vampire Nighthawk"), there(&t, 0, "Llanowar Elves")), (1, 1, 1), "{}", log(&t));
}
#[test]
fn charix_by_his_islands() {
    let mut t = start();
    let c = on(&mut t, 0, "Charix, the Raging Isle");
    lands(&mut t, 0, "Island", 4);
    use_it(&mut t, c, 0);
    assert_eq!(pt(&t, c), (4, 13));
    let k = id(&t, "Swords to Plowshares");
    let f = hold(&mut t, 1, "Swords to Plowshares");
    let _ = (k, f);
}
#[test]
fn dragons_that_hit_bring_more() {
    let mut t = start();
    let b = on(&mut t, 0, "Broodcaller Scourge");
    hold(&mut t, 0, "Serra Angel");
    strike(&mut t, 0, &[(b, 1)]);
    assert_eq!(there(&t, 0, "Serra Angel"), 1, "{}", log(&t));
    let mut t = start();
    on(&mut t, 0, "Broodcaller Scourge");
    let e = on(&mut t, 0, "Serra Angel");
    hold(&mut t, 0, "Llanowar Elves");
    strike(&mut t, 0, &[(e, 1)]);
    assert_eq!(there(&t, 0, "Llanowar Elves"), 0, "no Dragon");
}
#[test]
fn nylea_looks_at_the_top() {
    let mut t = start();
    let n = on(&mut t, 0, "Nylea, Keen-Eyed");
    assert!(perm(&t, n).types & CREATURE == 0);
    stock(&mut t, 0, &["Llanowar Elves", "Swamp", "Island"]);
    use_it(&mut t, n, 0);
    assert_eq!(in_hand(&t, 0, "Llanowar Elves"), 1, "{}", log(&t));
    use_it(&mut t, n, 0);
    assert_eq!(in_hand(&t, 0, "Swamp"), 0, "{}", log(&t));
}
#[test]
fn artifacts_rise() {
    let mut t = start();
    let (r, s) = (on(&mut t, 0, "Sol Ring"), on(&mut t, 0, "Skullclamp"));
    cast(&mut t, 0, "Rise and Shine", 0);
    let n = [r, s].iter().filter(|x| perm(&t, **x).types & CREATURE != 0).count();
    assert_eq!(n, 1, "{}", log(&t));
    cast(&mut t, 0, "Rise and Shine", 1);
    assert_eq!((pt(&t, r), pt(&t, s)), ((4, 4), (4, 4)), "the first one was a creature by then: {}", log(&t));
}
#[test]
fn elanor_and_the_food() {
    let mut t = start();
    enters(&mut t, 0, "Elanor Gardner");
    let l = t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0).count();
    end(&mut t, 0);
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0).count(), l, "nothing eaten");
    let f = named(&t, "Food")[0];
    t.0.active = 0;
    use_it(&mut t, f, 0);
    end(&mut t, 0);
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0).count(), l + 1, "{}", log(&t));
}
#[test]
fn citizens_for_attackers() {
    let mut t = start();
    let r = enters(&mut t, 0, "Rabble Rousing");
    assert!(perm(&t, r).hidden.is_some());
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Elvish Mystic"));
    attack(&mut t, 0, &[(a, 1), (b, 1)]);
    assert_eq!(there(&t, 0, "Citizen 1/1 GW"), 2, "{}", log(&t));
    assert!(perm(&t, r).hidden.is_some());
    for _ in 0..8 { on(&mut t, 0, "Llanowar Elves"); }
    t.0.pl[0].library.clear();
    let i = at(&t, a);
    t.0.bf[i].tapped = false;
    attack(&mut t, 0, &[(a, 1)]);
    assert!(perm(&t, r).hidden.is_none(), "{}", log(&t));
}
#[test]
fn the_warp_and_the_first_spells() {
    let mut t = start();
    on(&mut t, 0, "Shadow in the Warp");
    let f = hold(&mut t, 0, "Serra Angel");
    let c = id(&t, "Serra Angel");
    assert_eq!(t.0.spell_cost(0, c, f, 0).g, 1);
    let l = life(&t, 1);
    cast(&mut t, 1, "Llanowar Elves", 0);
    cast(&mut t, 1, "Sol Ring", 0);
    cast(&mut t, 1, "Divination", 0);
    assert_eq!(life(&t, 1), l - 2);
    cast(&mut t, 0, "Llanowar Elves", 0);
    let f = hold(&mut t, 0, "Serra Angel");
    assert_eq!(t.0.spell_cost(0, c, f, 0).g, 3);
}
#[test]
fn rashmi_and_the_first_spell() {
    let mut t = start();
    on(&mut t, 0, "Rashmi, Eternities Crafter");
    stock(&mut t, 0, &["Llanowar Elves", "Elvish Mystic", "Swamp"]);
    cast(&mut t, 0, "Serra Angel", 0);
    assert_eq!(there(&t, 0, "Llanowar Elves"), 1, "{}", log(&t));
    cast(&mut t, 0, "Serra Angel", 0);
    assert_eq!((there(&t, 0, "Elvish Mystic"), in_hand(&t, 0, "Elvish Mystic")), (0, 0));
    let mut t = start();
    on(&mut t, 0, "Rashmi, Eternities Crafter");
    stock(&mut t, 0, &["Serra Angel", "Swamp"]);
    cast(&mut t, 0, "Serra Angel", 0);
    assert_eq!(in_hand(&t, 0, "Serra Angel"), 1, "as dear as that isn't less: {}", log(&t));
}
#[test]
fn metalworker_counts_the_hand() {
    let mut t = start();
    on(&mut t, 0, "Metalworker");
    assert_eq!(t.0.mana_available(0), 0);
    hold(&mut t, 0, "Sol Ring");
    hold(&mut t, 0, "Skullclamp");
    hold(&mut t, 0, "Llanowar Elves");
    assert_eq!(t.0.mana_available(0), 4);
}
#[test]
fn maccready_both_ways() {
    let mut t = start();
    let m = on(&mut t, 0, "MacCready, Lamplight Mayor");
    let a = on(&mut t, 1, "Serra Angel");
    let (l, k) = (life(&t, 0), life(&t, 1));
    attack(&mut t, 1, &[(a, 0)]);
    assert_eq!((life(&t, 0), life(&t, 1)), (l + 2 - 4, k - 2), "{}", log(&t));
    attack(&mut t, 1, &[(a, 2)]);
    assert_eq!(life(&t, 1), k - 2, "not at you");
    t.0.active = 0;
    attack(&mut t, 0, &[(m, 2)]);
    assert!(said(&t, "MacCready"));
}
#[test]
fn a_mobilized_graveyard() {
    let mut t = start();
    let a = on(&mut t, 0, "Avenger of the Fallen");
    for _ in 0..3 { bury(&mut t, 0, "Llanowar Elves") }
    bury(&mut t, 0, "Swamp");
    let l = life(&t, 1);
    attack(&mut t, 0, &[(a, 1)]);
    assert_eq!((there(&t, 0, "Warrior 1/1"), life(&t, 1)), (3, l - 5), "{}", log(&t));
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Warrior 1/1"), 0);
}
#[test]
fn calix_copies_once_a_turn() {
    let mut t = start();
    let c = enters(&mut t, 0, "Calix, Guided by Fate");
    assert_eq!(pt(&t, c), (3, 3));
    on(&mut t, 0, "Smothering Tithe");
    attack(&mut t, 0, &[(c, 1)]);
    assert_eq!(there(&t, 0, "Smothering Tithe"), 2, "{}", log(&t));
    attack(&mut t, 0, &[(c, 1)]);
    assert_eq!(there(&t, 0, "Smothering Tithe"), 2);
}
#[test]
fn preston_only_for_what_wasnt_cast() {
    let mut t = start();
    let p = on(&mut t, 0, "Preston, the Vanisher");
    cast(&mut t, 0, "Serra Angel", 0);
    assert_eq!(there(&t, 0, "Serra Angel"), 1);
    enters(&mut t, 0, "Serra Angel");
    assert_eq!(there(&t, 0, "Serra Angel"), 3, "{}", log(&t));
    let x = t.0.bf.iter().find(|m| m.copy && m.ctrl == 0).unwrap().id;
    assert!(pt(&t, x) == (0, 1) && has(&t, x, FLYING) && t.0.view(at(&t, x)).colors == 1);
    assert!(!usable(&mut t, p, 0));
}
#[test]
fn thirst_feeds_a_commander() {
    let mut t = start();
    let k = on(&mut t, 0, "MacCready, Lamplight Mayor");
    let e = on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 1, "Serra Angel");
    cast(&mut t, 0, "Astarion's Thirst", 0);
    assert_eq!((pt(&t, k), pt(&t, e), gone(&t, 1, "Serra Angel")), ((5, 7), (1, 1), 1), "{}", log(&t));
}
#[test]
fn a_skullwinder_helps_two() {
    let mut t = start();
    for (p, n) in [(0, "Serra Angel"), (1, "Serra Angel"), (2, "Swamp"), (3, "Swamp")] { bury(&mut t, p, n) }
    enters(&mut t, 0, "Skullwinder");
    assert_eq!(in_hand(&t, 0, "Serra Angel"), 1);
    assert_eq!(in_hand(&t, 1, "Serra Angel") + in_hand(&t, 2, "Swamp") + in_hand(&t, 3, "Swamp"), 1, "{}", log(&t));
}
#[test]
fn two_hammers() {
    let mut t = start();
    let (e, l) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Isamaru, Hound of Konda"));
    let a = on(&mut t, 1, "Serra Angel");
    let h = enters(&mut t, 0, "Mjölnir, Storm Hammer");
    assert_eq!(perm(&t, h).attached, l, "{}", log(&t));
    let was = life(&t, 1);
    attack(&mut t, 0, &[(l, 1)]);
    assert!(!awake(&t, a) && perm(&t, a).stun == 1 && life(&t, 1) == was - 1 - 2, "{}", log(&t));
    let g = enters(&mut t, 0, "Mjölnir, Hammer of Thor");
    assert!(t.0.idx(a).is_none(), "{}", log(&t));
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Equip(g, l)) && !t.0.legal(0, Action::Equip(g, e)));
    let i = at(&t, g);
    t.0.bf[i].attached = l;
    let i = at(&t, h);
    t.0.bf[i].attached = 0;
    t.0.refresh();
    let was = life(&t, 2);
    strike(&mut t, 0, &[(l, 2)]);
    assert_eq!(life(&t, 2), was - 4);
}
#[test]
fn all_out_assault_untaps_once() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    cast(&mut t, 0, "All-Out Assault", 0);
    assert!(has(&t, e, DEATHTOUCH) && pt(&t, e) == (2, 2));
    sleeps(&mut t, e);
    attack(&mut t, 0, &[]);
    let b = on(&mut t, 0, "Serra Angel");
    attack(&mut t, 0, &[(b, 1)]);
    assert!(awake(&t, e), "{}", log(&t));
}
#[test]
fn a_quest_for_renewal() {
    let mut t = start();
    let q = on(&mut t, 0, "Quest for Renewal");
    let e = on(&mut t, 0, "Llanowar Elves");
    let i = at(&t, q);
    t.0.bf[i].charge = 2;
    attack(&mut t, 0, &[(e, 1)]);
    assert_eq!(perm(&t, q).charge, 3, "{}", log(&t));
    upkeep(&mut t, 1);
    assert!(!awake(&t, e));
    let i = at(&t, q);
    t.0.bf[i].charge = 4;
    upkeep(&mut t, 2);
    assert!(awake(&t, e));
}
#[test]
fn a_pilgrim_counts_cards() {
    let mut t = start();
    let p = on(&mut t, 0, "Teferi, Temporal Pilgrim");
    use_it(&mut t, p, 0);
    assert_eq!(perm(&t, p).charge, 5, "{}", log(&t));
    let i = at(&t, p);
    t.0.bf[i].used = 0;
    use_it(&mut t, p, 1);
    t.0.draw(0, 1);
    t.0.settle();
    let s = named(&t, "Spirit 2/2 vigilance")[0];
    assert_eq!((pt(&t, s), perm(&t, p).charge), ((3, 3), 4));
    let i = at(&t, p);
    (t.0.bf[i].used, t.0.bf[i].charge) = (0, 12);
    let (a, r, l) = (on(&mut t, 1, "Serra Angel"), on(&mut t, 1, "Sol Ring"), on(&mut t, 1, "Island"));
    for q in [2, 3] { t.0.pl[q].alive = false }
    use_it(&mut t, p, 2);
    assert!(t.0.idx(a).is_none() && t.0.idx(r).is_none() && t.0.idx(l).is_some() && t.0.pl[1].hand.len() == 1, "{}", log(&t));
}
#[test]
fn fire_for_a_comet() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    cast(&mut t, 0, "Sozin's Comet", 0);
    t.0.phase = Phase::Combat;
    let i = at(&t, e);
    t.0.bf[i].sick = false;
    attack(&mut t, 0, &[(e, 1)]);
    assert!(said(&t, "{R}{R}{R}{R}{R}") || said(&t, "5"), "{}", log(&t));
}
#[test]
fn chandra_awakened() {
    let mut t = start();
    let p = on(&mut t, 0, "Chandra, Awakened Inferno");
    use_it(&mut t, p, 0);
    let l = (life(&t, 1), life(&t, 0));
    upkeep(&mut t, 1);
    upkeep(&mut t, 0);
    assert_eq!((life(&t, 1), life(&t, 0)), (l.0 - 1, l.1), "{}", log(&t));
    let a = on(&mut t, 1, "Serra Angel");
    let i = at(&t, p);
    t.0.bf[i].used = 0;
    t.0.act(0, Action::Ability(p, 2, 4));
    t.0.settle();
    assert!(t.0.idx(a).is_none() && gone(&t, 1, "Serra Angel") == 1 && perm(&t, p).charge == 4, "{}", log(&t));
}
#[test]
fn an_archpriest_backs_up() {
    let mut t = start();
    let e = on(&mut t, 0, "Serra Angel");
    bury(&mut t, 0, "Vampire Nighthawk");
    let a = enters(&mut t, 0, "Archpriest of Shadows");
    let on_e = pt(&t, e) == (5, 5);
    if on_e { assert!(has(&t, e, DEATHTOUCH)); strike(&mut t, 0, &[(e, 1)]) } else { assert_eq!(pt(&t, a), (5, 5)); strike(&mut t, 0, &[(a, 1)]) }
    assert_eq!(there(&t, 0, "Vampire Nighthawk"), 1, "{}", log(&t));
}
#[test]
fn a_blessing_finds_an_aura() {
    let mut t = start();
    let e = on(&mut t, 0, "Serra Angel");
    let s = on(&mut t, 0, "Songbirds' Blessing");
    let i = at(&t, s);
    t.0.bf[i].attached = e;
    t.0.refresh();
    stock(&mut t, 0, &["Swamp", "Llanowar Elves", "Rancor", "Island"]);
    attack(&mut t, 0, &[(e, 1)]);
    assert_eq!((there(&t, 0, "Rancor") + in_hand(&t, 0, "Rancor"), t.0.pl[0].library.len()), (1, 3), "{}", log(&t));
    assert_eq!(there(&t, 0, "Rancor"), 1, "{}", log(&t));
}
#[test]
fn athreos_and_his_coins() {
    let mut t = start();
    let a = on(&mut t, 0, "Athreos, Shroud-Veiled");
    assert!(perm(&t, a).types & CREATURE == 0);
    let s = on(&mut t, 1, "Serra Angel");
    end(&mut t, 0);
    assert_eq!(count(&t, s, "it.mark:coin"), 1, "{}", log(&t));
    kill(&mut t, s);
    assert_eq!(there(&t, 0, "Serra Angel"), 1, "{}", log(&t));
    let s = on(&mut t, 1, "Vampire Nighthawk");
    end(&mut t, 0);
    if t.0.idx(s).is_some() && count(&t, s, "it.mark:coin") == 1 {
        let i = at(&t, s);
        t.0.leave(i, How::Exile);
        t.0.settle();
        assert_eq!(there(&t, 0, "Vampire Nighthawk"), 1, "{}", log(&t));
    }
}
#[test]
fn prismari_storms() {
    let mut t = start();
    on(&mut t, 0, "Prismari, the Inspiration");
    cast(&mut t, 0, "Sol Ring", 0);
    cast(&mut t, 0, "Llanowar Elves", 0);
    let h = t.0.pl[0].hand.len();
    cast(&mut t, 0, "Divination", 0);
    assert_eq!(t.0.pl[0].hand.len(), h + 6, "{}", log(&t));
}
#[test]
fn quasiduplicate_again_from_the_graveyard() {
    let mut t = start();
    on(&mut t, 0, "Serra Angel");
    cast(&mut t, 0, "Quasiduplicate", 0);
    assert_eq!(there(&t, 0, "Serra Angel"), 2);
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)), "no card to discard");
    hold(&mut t, 0, "Swamp");
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    t.0.settle();
    assert_eq!((there(&t, 0, "Serra Angel"), gone(&t, 0, "Quasiduplicate"), in_gy(&t, 0, "Swamp")), (3, 1, 1), "{}", log(&t));
}
#[test]
fn a_study_by_the_commander() {
    let mut t = start();
    t.0.pl[0].cmd_zone = true;
    let l = life(&t, 0);
    cast(&mut t, 0, "Stinging Study", 0);
    assert_eq!((t.0.pl[0].hand.len(), life(&t, 0)), (2, l - 2), "{}", log(&t));
}
#[test]
fn the_void_takes_a_creature() {
    let mut t = start();
    let v = on(&mut t, 0, "Lord of the Void");
    stock(&mut t, 1, &["Swamp", "Serra Angel", "Swamp", "Swamp", "Swamp", "Swamp", "Reassembling Skeleton", "Vampire Nighthawk", "Swamp"]);
    strike(&mut t, 0, &[(v, 1)]);
    assert_eq!((there(&t, 0, "Serra Angel"), t.0.pl[1].library.len(), gone(&t, 1, "Reassembling Skeleton")), (1, 2, 1), "{}", log(&t));
}
#[test]
fn berserk_ends_badly_for_attackers() {
    let mut t = start();
    let e = on(&mut t, 0, "Serra Angel");
    cast(&mut t, 0, "Berserk", 0);
    assert!(pt(&t, e) == (8, 4) && has(&t, e, TRAMPLE), "{}", log(&t));
    end(&mut t, 0);
    assert!(t.0.idx(e).is_some(), "it stayed at home");
    let i = at(&t, e);
    let _ = i;
    t.0.phase = Phase::Main1;
    t.0.end_step = false;
    cast(&mut t, 0, "Berserk", 0);
    attack(&mut t, 0, &[(e, 1)]);
    end(&mut t, 0);
    assert!(t.0.idx(e).is_none(), "{}", log(&t));
}
#[test]
fn the_masamune_doubles_deaths() {
    let mut t = start();
    let m = on(&mut t, 0, "The Masamune");
    let g = on(&mut t, 0, "Garna, Bloodfist of Keld");
    let i = at(&t, m);
    t.0.bf[i].attached = g;
    t.0.refresh();
    let e = on(&mut t, 0, "Llanowar Elves");
    let l = life(&t, 1);
    kill(&mut t, e);
    assert_eq!(life(&t, 1), l - 2, "{}", log(&t));
    assert!(!has(&t, g, FIRST));
    let i = at(&t, g);
    t.0.bf[i].attacking = Some(1);
    t.0.refresh();
    assert!(has(&t, g, FIRST | LURES));
}
#[test]
fn a_tortoise_and_its_lands() {
    let mut t = start();
    stock(&mut t, 0, &["Swamp", "Serra Angel", "Island", "Island"]);
    enters(&mut t, 0, "Blossoming Tortoise");
    assert_eq!(there(&t, 0, "Swamp") + there(&t, 0, "Island"), 1, "{}", log(&t));
    let l = t.0.bf.iter().find(|m| m.types & LAND != 0).unwrap();
    assert!(l.tapped);
}
#[test]
fn shadowheart_draws_by_power() {
    let mut t = start();
    let s = on(&mut t, 0, "Shadowheart, Dark Justiciar");
    assert!(!usable(&mut t, s, 0));
    on(&mut t, 0, "Serra Angel");
    use_it(&mut t, s, 0);
    assert_eq!((t.0.pl[0].hand.len(), in_gy(&t, 0, "Serra Angel")), (4, 1), "{}", log(&t));
}
#[test]
fn out_of_the_tombs_with_no_library() {
    let mut t = start();
    let o = on(&mut t, 0, "Out of the Tombs");
    let n = t.0.pl[0].library.len();
    upkeep(&mut t, 0);
    assert_eq!((perm(&t, o).charge, t.0.pl[0].gy.len()), (2, 2), "{}", log(&t));
    assert_eq!(t.0.pl[0].library.len(), n - 3);
    t.0.pl[0].library.clear();
    t.0.pl[0].gy.clear();
    bury(&mut t, 0, "Serra Angel");
    t.0.draw(0, 1);
    t.0.settle();
    assert!(there(&t, 0, "Serra Angel") == 1 && t.0.pl[0].alive, "{}", log(&t));
    t.0.draw(0, 1);
    t.0.settle();
    assert!(!t.0.pl[0].alive, "{}", log(&t));
}
#[test]
fn dihada_binds() {
    let mut t = start();
    let d = on(&mut t, 0, "Dihada, Binder of Wills");
    let l = on(&mut t, 0, "Isamaru, Hound of Konda");
    use_it(&mut t, d, 0);
    assert!(has(&t, l, VIGILANCE | LIFELINK | INDESTRUCTIBLE), "{}", log(&t));
    end(&mut t, 0);
    assert!(has(&t, l, INDESTRUCTIBLE));
    stock(&mut t, 0, &["Isamaru, Hound of Konda", "Swamp", "Serra Angel", "MacCready, Lamplight Mayor", "Island"]);
    let i = at(&t, d);
    (t.0.bf[i].used, t.0.bf[i].charge) = (0, 5);
    t.0.active = 0;
    use_it(&mut t, d, 1);
    assert_eq!((t.0.pl[0].hand.len(), there(&t, 0, "Treasure"), t.0.pl[0].gy.len()), (2, 2, 2), "{}", log(&t));
    let i = at(&t, d);
    (t.0.bf[i].used, t.0.bf[i].charge) = (0, 11);
    let a = on(&mut t, 1, "Serra Angel");
    let w = on(&mut t, 1, "Swamp");
    sleeps(&mut t, a);
    use_it(&mut t, d, 2);
    assert!(perm(&t, a).ctrl == 0 && awake(&t, a) && has(&t, a, HASTE) && perm(&t, w).ctrl == 1, "{}", log(&t));
}
#[test]
fn a_kelpie_and_the_graveyard() {
    let mut t = start();
    let k = on(&mut t, 0, "River Kelpie");
    kill(&mut t, k);
    assert_eq!((there(&t, 0, "River Kelpie"), t.0.pl[0].hand.len()), (1, 1), "{}", log(&t));
    let k = named(&t, "River Kelpie")[0];
    assert_eq!(pt(&t, k), (2, 2));
    enters(&mut t, 0, "Llanowar Elves");
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn a_contract_tempts() {
    let mut t = start();
    on(&mut t, 0, "Tempting Contract");
    upkeep(&mut t, 0);
    let others: usize = (1..4).map(|p| there(&t, p, "Treasure")).sum();
    assert_eq!(there(&t, 0, "Treasure"), others, "{}", log(&t));
}
#[test]
fn ghosts_come_back() {
    let mut t = start();
    let (a, b) = (on(&mut t, 0, "Serra Angel"), on(&mut t, 0, "Llanowar Elves"));
    let o = on(&mut t, 1, "Serra Angel");
    cast(&mut t, 0, "Ghostway", 0);
    assert!(t.0.idx(a).is_none() && t.0.idx(b).is_none() && t.0.idx(o).is_some(), "{}", log(&t));
    end(&mut t, 0);
    assert_eq!((there(&t, 0, "Serra Angel"), there(&t, 0, "Llanowar Elves")), (1, 1));
}
#[test]
fn an_expensive_taste() {
    let mut t = start();
    let n = t.0.pl[1].library.len() + t.0.pl[2].library.len() + t.0.pl[3].library.len();
    let f = hold(&mut t, 0, "Decadent Dragon");
    t.0.pl[0].pool = [9; 6];
    let a = Action::Cast(f, 1);
    let half = t.0.def(id(&t, "Decadent Dragon")).half.is_some();
    assert!(half);
    let _ = a;
    let c = *t.0.db.index.get("Expensive Taste").unwrap();
    t.0.resolve_spell_inner(0, c, 0, false);
    t.0.settle();
    assert_eq!(n - 2, t.0.pl[1].library.len() + t.0.pl[2].library.len() + t.0.pl[3].library.len(), "{}", log(&t));
    assert_eq!(t.0.pl[0].exile.len(), 2);
}
#[test]
fn a_new_hand_for_a_forgotten_creation() {
    let mut t = start();
    on(&mut t, 0, "Forgotten Creation");
    lands(&mut t, 0, "Swamp", 9);
    for _ in 0..6 { hold(&mut t, 0, "Swamp"); }
    upkeep(&mut t, 0);
    assert_eq!((t.0.pl[0].hand.len(), in_gy(&t, 0, "Swamp")), (7, 6), "{}", log(&t));
}
#[test]
fn a_future_that_costs_nothing_from_the_graveyard() {
    let mut t = start();
    cast(&mut t, 0, "Ignite the Future", 0);
    assert_eq!(t.0.pl[0].exile.len(), 3);
    assert!(t.0.pl[0].exile.iter().all(|e| !e.free));
    t.0.pl[0].exile.clear();
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    t.0.settle();
    assert!(t.0.pl[0].exile.len() == 3 && t.0.pl[0].exile.iter().all(|e| e.free), "{}", log(&t));
}
#[test]
fn a_deathmantle_brings_back() {
    let mut t = start();
    let m = on(&mut t, 0, "Nim Deathmantle");
    let a = on(&mut t, 0, "Serra Angel");
    lands(&mut t, 0, "Swamp", 4);
    kill(&mut t, a);
    assert_eq!(there(&t, 0, "Serra Angel"), 1, "{}", log(&t));
    let a = named(&t, "Serra Angel")[0];
    assert!(perm(&t, m).attached == a && pt(&t, a) == (6, 6) && has(&t, a, FEAR) && t.0.view(at(&t, a)).colors == 4, "{}", log(&t));
    kill(&mut t, a);
    assert_eq!(there(&t, 0, "Serra Angel"), 0, "no mana left");
}
#[test]
fn a_chant_for_the_dead() {
    let mut t = start();
    enters(&mut t, 0, "Deadbridge Chant");
    assert_eq!(t.0.pl[0].gy.len(), 10);
    t.0.pl[0].gy.clear();
    bury(&mut t, 0, "Serra Angel");
    upkeep(&mut t, 0);
    assert_eq!(there(&t, 0, "Serra Angel"), 1, "{}", log(&t));
    bury(&mut t, 0, "Divination");
    upkeep(&mut t, 0);
    assert_eq!(in_hand(&t, 0, "Divination"), 1, "{}", log(&t));
}
#[test]
fn hidden_until_the_end() {
    let mut t = start();
    let (a, b) = (on(&mut t, 1, "Serra Angel"), on(&mut t, 1, "Llanowar Elves"));
    cast(&mut t, 0, "Hide on the Ceiling", 2);
    assert!(t.0.idx(a).is_none() && t.0.idx(b).is_none(), "{}", log(&t));
    end(&mut t, 0);
    assert_eq!((there(&t, 1, "Serra Angel"), there(&t, 1, "Llanowar Elves")), (1, 1), "{}", log(&t));
}
#[test]
fn a_blessed_vampire_dies() {
    let mut t = start();
    let c = on(&mut t, 0, "Clavileño, First of the Blessed");
    let v = on(&mut t, 0, "Vampire Nighthawk");
    attack(&mut t, 0, &[(v, 1)]);
    kill(&mut t, v);
    assert_eq!((there(&t, 0, "Vampire Demon 4/3"), t.0.pl[0].hand.len()), (1, 1), "{}", log(&t));
    kill(&mut t, c);
    assert_eq!(there(&t, 0, "Vampire Demon 4/3"), 1);
}
#[test]
fn nibelheim_from_the_graveyard() {
    let mut t = start();
    let a = on(&mut t, 0, "Serra Angel");
    let b = on(&mut t, 1, "Serra Angel");
    hold(&mut t, 0, "Swamp");
    cast(&mut t, 0, "Nibelheim Aflame", 0);
    assert!(t.0.idx(a).is_some() && t.0.idx(b).is_none() && in_hand(&t, 0, "Swamp") == 1, "{}", log(&t));
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    t.0.settle();
    assert_eq!((in_gy(&t, 0, "Swamp"), t.0.pl[0].hand.len()), (1, 4), "{}", log(&t));
}
#[test]
fn it_came_back_wrong() {
    let mut t = start();
    on(&mut t, 1, "Serra Angel");
    cast(&mut t, 0, "Come Back Wrong", 0);
    assert_eq!(there(&t, 0, "Serra Angel"), 1, "{}", log(&t));
    end(&mut t, 0);
    assert_eq!((there(&t, 0, "Serra Angel"), in_gy(&t, 1, "Serra Angel")), (0, 1), "{}", log(&t));
}
#[test]
fn a_goblins_shadow() {
    let mut t = start();
    on(&mut t, 0, "Shadow of the Goblin");
    let l = life(&t, 1);
    cast(&mut t, 0, "Sol Ring", 0);
    assert_eq!(life(&t, 1), l);
    on(&mut t, 0, "Serra Angel");
    bury(&mut t, 0, "Quasiduplicate");
    hold(&mut t, 0, "Swamp");
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    t.0.settle();
    assert_eq!(life(&t, 1), l - 1, "{}", log(&t));
}
#[test]
fn baldins_toughness() {
    let mut t = start();
    let b = on(&mut t, 0, "Baldin, Century Herdmaster");
    for _ in 0..2 { hold(&mut t, 0, "Swamp"); }
    let l = life(&t, 1);
    attack(&mut t, 0, &[(b, 1)]);
    assert_eq!(life(&t, 1), l - 9, "{}", log(&t));
}
#[test]
fn komainu_goads() {
    let mut t = start();
    let k = on(&mut t, 0, "Komainu Battle Armor");
    let e = on(&mut t, 0, "Llanowar Elves");
    let a = on(&mut t, 1, "Serra Angel");
    let i = at(&t, k);
    t.0.bf[i].attached = e;
    t.0.refresh();
    assert!(pt(&t, e) == (3, 3) && has(&t, e, MENACE) && perm(&t, k).types & CREATURE == 0);
    strike(&mut t, 0, &[(e, 1)]);
    assert!(perm(&t, a).goaded != 0, "{}", log(&t));
}
#[test]
fn a_regent_and_its_forests() {
    let mut t = start();
    let l = life(&t, 0);
    enters(&mut t, 0, "Bloomvine Regent");
    assert_eq!(life(&t, 0), l + 3);
    enters(&mut t, 0, "Broodcaller Scourge");
    enters(&mut t, 0, "Serra Angel");
    assert_eq!(life(&t, 0), l + 6);
    let f = id(&t, "Forest");
    t.0.pl[0].library.extend([f; 3]);
    let c = id(&t, "Claim Territory");
    t.0.resolve_spell_inner(0, c, 0, false);
    t.0.settle();
    assert_eq!((there(&t, 0, "Forest"), in_hand(&t, 0, "Forest")), (1, 1), "{}", log(&t));
}
#[test]
fn a_curse_draws() {
    let mut t = start();
    on(&mut t, 0, "Curse of Verbosity");
    let foe = t.0.bf[0].foe;
    let e = on(&mut t, 0, "Llanowar Elves");
    let _ = foe;
    let mut drew = 0;
    for q in 1..4 { let h = t.0.pl[0].hand.len(); attack(&mut t, 0, &[(e, q)]); drew += t.0.pl[0].hand.len() - h; let i = at(&t, e); t.0.bf[i].tapped = false }
    assert_eq!(drew, 1, "{}", log(&t));
}
#[test]
fn a_worldsire_eats_lands() {
    let mut t = start();
    lands(&mut t, 0, "Forest", 5);
    cast(&mut t, 0, "Famished Worldsire", 0);
    assert!(there(&t, 0, "Famished Worldsire") == 1, "a land at least: {}", log(&t));
}
#[test]
fn an_eye_that_comes_back() {
    let mut t = start();
    let a = on(&mut t, 1, "Llanowar Elves");
    let e = on(&mut t, 0, "Eye of Nidhogg");
    let i = at(&t, e);
    t.0.bf[i].attached = a;
    t.0.refresh();
    let v = t.0.view(at(&t, a));
    assert!(pt(&t, a) == (4, 2) && has(&t, a, FLYING | DEATHTOUCH) && v.colors == 4 && v.subs & t.0.db.sub_bit("Elf") == 0, "{v:?}");
    kill(&mut t, a);
    assert_eq!(in_hand(&t, 0, "Eye of Nidhogg"), 1, "{}", log(&t));
}
#[test]
fn a_goal_by_a_legend() {
    let mut t = start();
    let b = on(&mut t, 0, "Blitzball");
    let (e, l) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 2, "Isamaru, Hound of Konda"));
    attack(&mut t, 0, &[(e, 1)]);
    assert!(!usable(&mut t, b, 0));
    attack(&mut t, 2, &[(l, 0)]);
    assert!(!usable(&mut t, b, 0), "its own player isn't an opponent");
    let i = at(&t, l);
    t.0.bf[i].tapped = false;
    attack(&mut t, 2, &[(l, 1)]);
    use_it(&mut t, b, 0);
    assert_eq!(t.0.pl[0].hand.len(), 2, "{}", log(&t));
}
#[test]
fn a_precious_thing_costs_life() {
    let mut t = start();
    let m = on(&mut t, 0, "My Precious");
    let e = on(&mut t, 0, "Llanowar Elves");
    let l = life(&t, 0);
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Equip(m, e));
    assert!(life(&t, 0) == l - 2 && has(&t, e, HEXPROOF | UNBLOCKABLE), "{}", log(&t));
    t.0.act(0, Action::Equip(m, e));
    let f = on(&mut t, 0, "Elvish Mystic");
    t.0.pl[0].life = 2;
    assert!(!t.0.legal(0, Action::Equip(m, f)));
}

// ---- what needed rules of its own
/// The same position with a person in seat p who answers with these (by the beginning of the question), else as the hints say.
#[test]
fn killian_and_what_aims_at_creatures() {
    let mut t = start();
    on(&mut t, 0, "Killian, Ink Duelist");
    let a = on(&mut t, 1, "Serra Angel");
    let _ = a;
    let c = id(&t, "Murder");
    let f = hold(&mut t, 0, "Murder");
    let i = at(&t, a);
    let m = t.0.bf[i].id;
    let less = { let mut g = t.0.clone(); g.aim_for_test(m); g.spell_cost(0, c, f, 0).g };
    assert_eq!((t.0.spell_cost(0, c, f, 0).g, less), (1, 0));
    lands(&mut t, 0, "Swamp", 2);
    t.0.act(0, Action::At(f, 0, m));
    t.0.settle();
    assert!(t.0.idx(m).is_none(), "{}", log(&t));
}
#[test]
fn an_advokist_buys_peace() {
    let mut t = start();
    on(&mut t, 0, "Orzhov Advokist");
    on(&mut t, 2, "Lathliss, Dragon Queen");
    let e = on(&mut t, 1, "Llanowar Elves");
    upkeep(&mut t, 0);
    let took = pt(&t, e) == (3, 3);
    assert!(took, "{}", log(&t));
    let l = life(&t, 0);
    t.0.turn += 1;
    attack(&mut t, 1, &[(e, 0)]);
    assert_eq!(life(&t, 0), l, "{}", log(&t));
    t.0.turn += 3;
    upkeep(&mut t, 0);
}
#[test]
fn a_doctor_and_the_next_turn() {
    let mut t = start();
    let d = on(&mut t, 0, "The Second Doctor");
    sleeps(&mut t, d);
    let e = on(&mut t, 1, "Llanowar Elves");
    end(&mut t, 0);
    assert_eq!(t.0.pl[1].hand.len(), 1, "{}", log(&t));
    let l = life(&t, 0);
    t.0.turn += 1;
    attack(&mut t, 1, &[(e, 0)]);
    assert_eq!(life(&t, 0), l);
    end(&mut t, 1);
    t.0.turn += 4;
    let i = at(&t, e);
    t.0.bf[i].tapped = false;
    attack(&mut t, 1, &[(e, 0)]);
    assert_eq!(life(&t, 0), l - 1, "only that one turn: {}", log(&t));
}
#[test]
fn wounds_that_dont_heal() {
    let mut t = start();
    let w = enters(&mut t, 0, "Grievous Wound");
    let q = perm(&t, w).mark.unwrap();
    t.0.gain(q, 5);
    assert_eq!(life(&t, q as usize), 40);
    let v = t.0.view(at(&t, w));
    t.0.dmg_player(q, 1, &v, false);
    t.0.settle();
    assert_eq!(life(&t, q as usize), 19, "{}", log(&t));
    let o = (1..4).find(|&x| x != q).unwrap();
    t.0.gain(o, 5);
    assert_eq!(life(&t, o as usize), 45);
}
#[test]
fn a_nemesis_screams() {
    let mut t = start();
    let n = on(&mut t, 0, "Screaming Nemesis");
    let v = t.0.view(at(&t, n));
    let i = at(&t, n);
    t.0.pl[1].life = 2;
    t.0.dmg_perm(i, 1, &v);
    t.0.settle();
    let hurt = (0..4).find(|&q| life(&t, q) < if q == 1 { 2 } else { 40 }).expect("somebody") as u8;
    let l = life(&t, hurt as usize);
    t.0.gain(hurt, 3);
    assert_eq!(life(&t, hurt as usize), l, "{}", log(&t));
    t.0.gain(0, 3);
    assert_eq!(life(&t, 0), 43);
}
#[test]
fn omnath_keeps_green() {
    let mut t = start();
    let o = on(&mut t, 0, "Omnath, Locus of Mana");
    lands(&mut t, 0, "Forest", 3);
    lands(&mut t, 0, "Swamp", 1);
    end(&mut t, 0);
    assert_eq!((t.0.pl[0].pool[4], pt(&t, o)), (3, (4, 4)), "{}", log(&t));
    upkeep(&mut t, 1);
    end(&mut t, 1);
    assert_eq!((t.0.pl[0].pool[4], pt(&t, o)), (3, (4, 4)));
    kill(&mut t, o);
    end(&mut t, 1);
    assert_eq!(t.0.pl[0].pool[4], 0);
}
#[test]
fn ozai_burns_what_is_left() {
    let mut t = start();
    let o = on(&mut t, 0, "Ozai, the Phoenix King");
    lands(&mut t, 0, "Swamp", 6);
    assert!(!has(&t, o, FLYING));
    end(&mut t, 0);
    assert!(t.0.pl[0].pool == [0, 0, 0, 6, 0, 0] && has(&t, o, FLYING | INDESTRUCTIBLE), "{:?} {}", t.0.pl[0].pool, log(&t));
}
#[test]
fn one_land_under_the_orb() {
    let mut t = start();
    let w = on(&mut t, 0, "Winter Orb");
    let of: Vec<u32> = (0..4).map(|_| on(&mut t, 1, "Island")).collect();
    let e = on(&mut t, 1, "Llanowar Elves");
    for &x in of.iter().chain([&e]) { sleeps(&mut t, x) }
    upkeep(&mut t, 1);
    assert_eq!((of.iter().filter(|&&x| awake(&t, x)).count(), awake(&t, e)), (1, true));
    for &x in &of { sleeps(&mut t, x) }
    sleeps(&mut t, w);
    upkeep(&mut t, 1);
    assert_eq!(of.iter().filter(|&&x| awake(&t, x)).count(), 4);
}
#[test]
fn nils_taxes_counters() {
    let mut t = start();
    let n = on(&mut t, 0, "Nils, Discipline Enforcer");
    sleeps(&mut t, n);
    let (a, b) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Elvish Mystic"));
    let i = at(&t, a);
    t.0.bf[i].counters = 2;
    t.0.refresh();
    let l = life(&t, 0);
    attack(&mut t, 1, &[(a, 0), (b, 0)]);
    assert_eq!(life(&t, 0), l - 1, "only the one without counters: {}", log(&t));
    end(&mut t, 0);
    assert!(t.0.bf.iter().filter(|m| m.counters > 0).count() >= 2, "{}", log(&t));
}
#[test]
fn cats_and_wraiths() {
    let mut t = start();
    let f = on(&mut t, 0, "Feline Sovereign");
    let r = on(&mut t, 1, "Sol Ring");
    strike(&mut t, 0, &[(f, 1)]);
    assert!(t.0.idx(r).is_none(), "{}", log(&t));
    let mut t = start();
    on(&mut t, 0, "Lord of the Nazgûl");
    for _ in 0..7 { on(&mut t, 0, "Wraith 3/3"); }
    cast(&mut t, 0, "Divination", 0);
    let w = named(&t, "Wraith 3/3");
    assert_eq!((w.len(), pt(&t, w[0])), (8, (9, 9)), "the lord is the ninth: {}", log(&t));
}
#[test]
fn pippin_and_eowyn_protect() {
    let mut t = start();
    let p = on(&mut t, 0, "Pippin, Guard of the Citadel");
    let e = on(&mut t, 0, "Serra Angel");
    use_it(&mut t, p, 0);
    assert!(has(&t, e, PRO_CREATURES) && t.0.guarded(at(&t, e), 0, CREATURE) && !t.0.guarded(at(&t, e), 0, INSTANT), "{}", log(&t));
    let mut t = start();
    let l = on(&mut t, 0, "Isamaru, Hound of Konda");
    let o = on(&mut t, 0, "Llanowar Elves");
    let a = on(&mut t, 1, "Serra Angel");
    let b = on(&mut t, 1, "Vampire Nighthawk");
    enters(&mut t, 0, "Éowyn, Fearless Knight");
    assert!(t.0.idx(a).is_none() && t.0.idx(b).is_some() && perm(&t, l).tprot == 1 && perm(&t, o).tprot == 0, "{}", log(&t));
}
#[test]
fn the_brave_are_white() {
    let mut t = start();
    let (a, e) = (on(&mut t, 0, "Serra Angel"), on(&mut t, 0, "Llanowar Elves"));
    on(&mut t, 1, "Elvish Mystic");
    cast(&mut t, 0, "Brave the Elements", 0);
    assert!(perm(&t, a).tprot == 16 && perm(&t, e).tprot == 0, "{}", log(&t));
}
#[test]
fn a_virtue_nobody_can_touch() {
    let mut t = start();
    on(&mut t, 0, "Absolute Virtue");
    let a = on(&mut t, 1, "Serra Angel");
    let l = life(&t, 0);
    attack(&mut t, 1, &[(a, 0)]);
    assert_eq!(life(&t, 0), l);
    assert!(t.0.veiled(0));
}
#[test]
fn nothing_goes_to_their_graveyards() {
    let mut t = start();
    on(&mut t, 0, "Leyline of the Void");
    let (a, b) = (on(&mut t, 1, "Serra Angel"), on(&mut t, 0, "Llanowar Elves"));
    kill(&mut t, a);
    kill(&mut t, b);
    assert_eq!((gone(&t, 1, "Serra Angel"), in_gy(&t, 0, "Llanowar Elves")), (1, 1), "{}", log(&t));
    cast(&mut t, 1, "Divination", 0);
    t.0.mill_now(2, 2);
    assert!(gone(&t, 1, "Divination") == 1 && t.0.pl[2].gy.is_empty() && t.0.pl[2].gone.len() == 2, "{}", log(&t));
}
#[test]
fn a_counterbalance_reveals() {
    let mut t = start();
    on(&mut t, 0, "Counterbalance");
    stock(&mut t, 0, &["Divination", "Swamp"]);
    cast(&mut t, 1, "Llanowar Elves", 0);
    assert_eq!(there(&t, 1, "Llanowar Elves"), 1);
    cast(&mut t, 1, "Vampire Nighthawk", 0);
    assert_eq!((there(&t, 1, "Vampire Nighthawk"), in_gy(&t, 1, "Vampire Nighthawk")), (0, 1), "{}", log(&t));
    cast(&mut t, 0, "Vampire Nighthawk", 0);
    assert_eq!(there(&t, 0, "Vampire Nighthawk"), 1);
}
#[test]
fn a_sprite_stutters() {
    let mut t = start();
    lands(&mut t, 0, "Island", 2);
    hold(&mut t, 0, "Spellstutter Sprite");
    cast(&mut t, 1, "Sol Ring", 0);
    assert_eq!((there(&t, 1, "Sol Ring"), in_gy(&t, 1, "Sol Ring"), there(&t, 0, "Spellstutter Sprite")), (0, 1, 1), "{}", log(&t));
    let mut t = start();
    lands(&mut t, 0, "Island", 2);
    hold(&mut t, 0, "Spellstutter Sprite");
    cast(&mut t, 1, "Serra Angel", 0);
    assert_eq!((there(&t, 1, "Serra Angel"), there(&t, 0, "Spellstutter Sprite")), (1, 0), "too dear: {}", log(&t));
}
#[test]
fn ertai_does_one_thing() {
    let mut t = start();
    for n in ["Island", "Swamp"] { lands(&mut t, 0, n, 2) }
    hold(&mut t, 0, "Ertai Resurrected");
    cast(&mut t, 1, "Lathliss, Dragon Queen", 0);
    assert_eq!((there(&t, 1, "Lathliss, Dragon Queen"), there(&t, 0, "Ertai Resurrected"), t.0.pl[1].hand.len()), (0, 1, 1), "{}", log(&t));
    let mut t = start();
    let a = on(&mut t, 1, "Serra Angel");
    enters(&mut t, 0, "Ertai Resurrected");
    assert!(t.0.idx(a).is_none() && t.0.pl[1].hand.len() == 1, "{}", log(&t));
}
#[test]
fn matoya_draws_after_scrying() {
    let mut t = start();
    on(&mut t, 0, "Matoya, Archon Elder");
    let c = id(&t, "Divination");
    let v = t.0.card_view(c, 0);
    let mut k = t.0.ctx(0, v);
    static SCRY: [Fx; 1] = [Fx::Scry { n: 1 }];
    t.0.run(&SCRY, &mut k);
    t.0.settle();
    assert_eq!(t.0.pl[0].hand.len(), 1, "{}", log(&t));
}
#[test]
fn rats_are_toxic() {
    let mut t = start();
    let k = enters(&mut t, 0, "Karumonix, the Rat King");
    let _ = k;
    let e = on(&mut t, 0, "Llanowar Elves");
    strike(&mut t, 0, &[(e, 1)]);
    assert_eq!(t.0.pl[1].poison, 0);
    attack(&mut t, 0, &[(k, 1)]);
    assert_eq!(t.0.pl[1].poison, 1, "{}", log(&t));
}
#[test]
fn a_puzzlebox_counts_dice() {
    let mut t = start();
    let b = on(&mut t, 0, "Vexing Puzzlebox");
    let f = hold(&mut t, 0, "Llanowar Elves");
    assert!(t.0.legal(0, Action::Cast(f, 0)));
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert!((1..=20).contains(&perm(&t, b).charge), "{}", log(&t));
    assert!(!usable(&mut t, b, 0));
    let i = at(&t, b);
    (t.0.bf[i].charge, t.0.bf[i].tapped) = (100, false);
    use_it(&mut t, b, 0);
    assert_eq!(perm(&t, b).charge, 0);
}
#[test]
fn a_wall_with_roots() {
    let mut t = start();
    let w = on(&mut t, 0, "Wall of Roots");
    let i = at(&t, w);
    (t.0.bf[i].sick, t.0.bf[i].tapped) = (true, true);
    let f = hold(&mut t, 0, "Llanowar Elves");
    assert!(t.0.legal(0, Action::Cast(f, 0)));
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!(pt(&t, w), (0, 4), "{}", log(&t));
    let f = hold(&mut t, 0, "Elvish Mystic");
    assert!(!t.0.legal(0, Action::Cast(f, 0)), "once each turn");
    upkeep(&mut t, 1);
    assert_eq!(t.0.mana_available(0), 1, "but in each turn");
}
#[test]
fn a_titan_in_hand() {
    let mut t = start();
    let a = on(&mut t, 1, "Serra Angel");
    assert!(!can(&mut t, 0, "Titan's Presence", 0));
    hold(&mut t, 0, "Solemn Simulacrum");
    assert!(!can(&mut t, 0, "Titan's Presence", 0), "power 2 isn't enough");
    let b = on(&mut t, 1, "Llanowar Elves");
    cast(&mut t, 0, "Titan's Presence", 0);
    assert!(t.0.idx(a).is_some() && t.0.idx(b).is_none(), "{}", log(&t));
}
#[test]
fn yuna_summons() {
    let mut t = start();
    let y = on(&mut t, 0, "Yuna, Grand Summoner");
    let f = hold(&mut t, 0, "Llanowar Elves");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    let e = named(&t, "Llanowar Elves")[0];
    assert_eq!(pt(&t, e), (3, 3), "{}", log(&t));
    kill(&mut t, e);
    assert_eq!(pt(&t, y), (3, 7), "{}", log(&t));
}
#[test]
fn an_obliteration_by_color() {
    let mut t = start();
    let (a, b, r) = (on(&mut t, 1, "Serra Angel"), on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Sol Ring"));
    let g = on(&mut t, 0, "Garna, Bloodfist of Keld");
    cast(&mut t, 0, "Selective Obliteration", 0);
    assert!(t.0.idx(a).is_some() && t.0.idx(b).is_none() && t.0.idx(r).is_some() && t.0.idx(g).is_none(), "{}", log(&t));
}
#[test]
fn a_council_votes() {
    let mut t = start();
    let mine = on(&mut t, 0, "Serra Angel");
    let big = on(&mut t, 1, "Lathliss, Dragon Queen");
    on(&mut t, 2, "Llanowar Elves");
    cast(&mut t, 0, "Council's Judgment", 0);
    assert!(t.0.idx(mine).is_some() && t.0.idx(big).is_none(), "{}", log(&t));
}
#[test]
fn a_dilemma_for_prisoners() {
    let mut t = start();
    cast(&mut t, 0, "Prisoner's Dilemma", 0);
    assert_eq!([1, 2, 3].map(|q| life(&t, q)), [32, 32, 32], "{}", log(&t));
}
#[test]
fn minds_aglow_for_all() {
    let mut t = start();
    lands(&mut t, 0, "Island", 5);
    let f = hold(&mut t, 0, "Minds Aglow");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!([0, 1, 2, 3].map(|q| t.0.pl[q].hand.len()), [4; 4], "{}", log(&t));
}
#[test]
fn atraxa_takes_one_of_each() {
    let mut t = start();
    stock(&mut t, 0, &["Swamp", "Swamp", "Serra Angel", "Llanowar Elves", "Sol Ring", "Divination", "Murder", "Rancor", "Island", "Island", "Island"]);
    enters(&mut t, 0, "Atraxa, Grand Unifier");
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].library.len()), (6, 5), "{}", log(&t));
}
#[test]
fn an_artifact_for_a_dearer_one() {
    let mut t = start();
    let s = on(&mut t, 0, "Skullclamp");
    lands(&mut t, 0, "Island", 5);
    stock(&mut t, 0, &["Solemn Simulacrum", "Swamp"]);
    let f = hold(&mut t, 0, "Transmute Artifact");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert!(t.0.idx(s).is_none() && there(&t, 0, "Solemn Simulacrum") == 1 && t.0.untapped_lands_of(0) == 0, "{}", log(&t));
}
#[test]
fn a_deluge_of_copies() {
    let mut t = start();
    bury(&mut t, 1, "Divination");
    cast(&mut t, 0, "Mnemonic Deluge", 0);
    assert_eq!((t.0.pl[0].hand.len(), gone(&t, 1, "Divination"), gone(&t, 0, "Mnemonic Deluge")), (6, 1, 1), "{}", log(&t));
}
#[test]
fn round_after_round() {
    let mut t = start();
    on(&mut t, 0, "Solemn Simulacrum");
    let l = t.0.pl[0].library.len();
    cast(&mut t, 0, "Another Round", 1);
    assert_eq!((there(&t, 0, "Solemn Simulacrum"), l - t.0.pl[0].library.len()), (1, 2), "{}", log(&t));
}
#[test]
fn a_reckless_endeavor() {
    let mut t = start();
    let e = on(&mut t, 1, "Llanowar Elves");
    cast(&mut t, 0, "Reckless Endeavor", 0);
    assert!(t.0.idx(e).is_none() && there(&t, 0, "Treasure") >= 1, "{}", log(&t));
}
#[test]
fn a_tutelage_repeats() {
    let mut t = start();
    on(&mut t, 0, "Sphinx's Tutelage");
    for q in 1..4 { stock(&mut t, q, &["Llanowar Elves", "Elvish Mystic", "Serra Angel", "Swamp", "Island", "Island"]) }
    t.0.draw(0, 1);
    t.0.settle();
    let n: Vec<usize> = (1..4).map(|q| t.0.pl[q].gy.len()).collect();
    assert!(n.iter().sum::<usize>() == 4 && n.contains(&4), "{n:?} {}", log(&t));
}
#[test]
fn krark_flips() {
    let (mut won, mut lost) = (0, 0);
    for s in 0..12 {
        let mut t = start();
        t.0.rng = Rng(s * 77 + 5);
        on(&mut t, 0, "Krark, the Thumbless");
        cast(&mut t, 0, "Divination", 0);
        match (t.0.pl[0].hand.len(), in_hand(&t, 0, "Divination"), in_gy(&t, 0, "Divination")) { (4.., _, 1) => won += 1, (1, 1, 0) => lost += 1, x => panic!("{x:?} {}", log(&t)) }
    }
    assert!(won > 0 && lost > 0);
}
#[test]
fn auras_return_to_creatures() {
    let mut t = start();
    for n in ["Rancor", "Songbirds' Blessing", "Grievous Wound"] { bury(&mut t, 0, n) }
    on(&mut t, 0, "Serra Angel");
    cast(&mut t, 0, "Retether", 0);
    assert_eq!((there(&t, 0, "Rancor"), there(&t, 0, "Songbirds' Blessing"), in_gy(&t, 0, "Grievous Wound")), (1, 1, 1), "{}", log(&t));
}
#[test]
fn a_voyage_for_two_or_all() {
    let mut t = start();
    for n in ["Llanowar Elves", "Elvish Mystic", "Llanowar Elves", "Serra Angel"] { bury(&mut t, 0, n) }
    cast(&mut t, 0, "Haunting Voyage", 0);
    let back = there(&t, 0, "Llanowar Elves") + there(&t, 0, "Elvish Mystic");
    assert!(back == 2 || there(&t, 0, "Serra Angel") == 1, "{}", log(&t));
}
#[test]
fn a_gardener_plants_the_dead() {
    let mut t = start();
    on(&mut t, 0, "Yedora, Grave Gardener");
    let e = on(&mut t, 0, "Llanowar Elves");
    kill(&mut t, e);
    let f = named(&t, "Forest (face down)");
    assert!(f.len() == 1 && in_gy(&t, 0, "Llanowar Elves") == 0 && perm(&t, f[0]).types & CREATURE == 0, "{}", log(&t));
    kill(&mut t, f[0]);
    assert_eq!(in_gy(&t, 0, "Llanowar Elves"), 1, "it is that card again");
}
#[test]
fn florian_looks_as_deep_as_they_bled() {
    let mut t = start();
    on(&mut t, 0, "Florian, Voldaren Scion");
    lands(&mut t, 0, "Swamp", 1);
    stock(&mut t, 0, &["Swamp", "Sol Ring", "Serra Angel", "Island"]);
    t.0.lose_life(1, 2);
    t.0.active = 0;
    let v = t.0.card_view(id(&t, "Swamp"), 0);
    t.0.emit(Ev::Main2, v, 0);
    t.0.settle();
    assert!(t.0.pl[0].exile.len() == 1 && t.0.pl[0].library.len() == 3, "{}", log(&t));
}
#[test]
fn a_purse_goes_round() {
    let mut t = start();
    let b = on(&mut t, 0, "Bucknard's Everfull Purse");
    use_it(&mut t, b, 0);
    assert!((1..=4).contains(&there(&t, 0, "Treasure")) && perm(&t, b).ctrl == 3, "{}", log(&t));
}
#[test]
fn yes_man_works_for_others() {
    let mut t = start();
    let y = on(&mut t, 0, "Yes Man, Personal Securitron");
    t.0.active = 0;
    use_it(&mut t, y, 0);
    assert!(perm(&t, y).ctrl != 0 && t.0.pl[0].hand.len() == 2 && perm(&t, y).charge == 1, "{}", log(&t));
    kill(&mut t, y);
    assert_eq!(there(&t, 0, "Soldier 1/1"), 1, "{}", log(&t));
}
#[test]
fn an_angel_keeps_three() {
    let mut t = start();
    let (a, b) = (on(&mut t, 1, "Serra Angel"), on(&mut t, 2, "Vampire Nighthawk"));
    bury(&mut t, 0, "Llanowar Elves");
    let s = enters(&mut t, 0, "Angel of Serenity");
    assert!(t.0.idx(a).is_none() && t.0.idx(b).is_none(), "{}", log(&t));
    let n = perm(&t, s).kept.len();
    kill(&mut t, s);
    assert!(n >= 2 && in_hand(&t, 1, "Serra Angel") == 1 && in_hand(&t, 2, "Vampire Nighthawk") == 1, "{n} {}", log(&t));
}
#[test]
fn a_pit_of_colors() {
    let mut t = start();
    let p = enters(&mut t, 0, "Pit of Offerings");
    let i = at(&t, p);
    t.0.bf[i].tapped = false;
    assert_eq!(t.0.hues_from(0, p), Some(32));
    let mut t = start();
    bury(&mut t, 1, "Serra Angel");
    bury(&mut t, 1, "Llanowar Elves");
    let p = enters(&mut t, 0, "Pit of Offerings");
    assert!(!awake(&t, p));
    let i = at(&t, p);
    t.0.bf[i].tapped = false;
    assert_eq!(t.0.hues_from(0, p), Some(32 | 1 | 16), "{}", log(&t));
}
#[test]
fn kefka_dances() {
    let mut t = start();
    let k = on(&mut t, 0, "Kefka, Dancing Mad");
    bury(&mut t, 1, "Serra Angel");
    bury(&mut t, 2, "Swamp");
    let l = life(&t, 1);
    end(&mut t, 0);
    assert_eq!((there(&t, 0, "Serra Angel"), life(&t, 1), gone(&t, 2, "Swamp")), (1, l - 5, 1), "{}", log(&t));
    t.0.active = 0;
    t.0.refresh();
    assert!(has(&t, k, INDESTRUCTIBLE));
    t.0.active = 1;
    t.0.refresh();
    assert!(!has(&t, k, INDESTRUCTIBLE));
}
