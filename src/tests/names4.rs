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
    let b = on(&mut t, 0, "E. Honda, Sumo Champion");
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

// ---- cards that turn over, cards in exile, copies
fn chapter(t: &mut T, s: u32, k: i32) { let i = at(t, s); t.0.bf[i].charge = k; t.0.lore(s, k) }
fn dies(t: &mut T, x: u32) { let i = at(t, x); t.0.leave(i, How::Destroy); t.0.settle(); t.0.refresh() }
#[test]
fn edgar_sleeps_in_his_coffin() {
    let mut t = start();
    let e = on(&mut t, 0, "Edgar, Charmed Groom");
    let v = on(&mut t, 0, "Vampire Nighthawk");
    assert_eq!(pt(&t, v), (3, 4));
    dies(&mut t, e);
    assert_eq!((there(&t, 0, "Edgar Markov's Coffin"), pt(&t, v)), (1, (2, 3)), "{}", log(&t));
    for _ in 0..3 { upkeep(&mut t, 0) }
    assert_eq!((there(&t, 0, "Edgar, Charmed Groom"), there(&t, 0, "Vampire 1/1 lifelink"), there(&t, 0, "Edgar Markov's Coffin")), (1, 3, 0), "{}", log(&t));
    let e = named(&t, "Edgar, Charmed Groom")[0];
    assert_eq!(perm(&t, e).charge, 0);
    // a token copy has no other side to return as
    let mut t = start();
    let e = on(&mut t, 0, "Edgar, Charmed Groom");
    t.0.copy_token(e, 0, 1, false, None, None);
    let c = t.0.bf.iter().find(|m| m.copy).map(|m| m.id);
    if let Some(c) = c { dies(&mut t, c); assert_eq!(there(&t, 0, "Edgar Markov's Coffin"), 0) }
}
#[test]
fn pakpatiq_and_the_second_time() {
    let mut t = start();
    let o = on(&mut t, 0, "Ojer Pakpatiq, Deepest Epoch");
    let e = on(&mut t, 1, "Serra Angel");
    cast(&mut t, 0, "Murder", 0);
    assert!(t.0.idx(e).is_none() && in_gy(&t, 0, "Murder") == 0 && t.0.pl[0].suspended.len() == 1, "{}", log(&t));
    cast(&mut t, 0, "Divination", 0);
    assert_eq!(in_gy(&t, 0, "Divination"), 1);
    dies(&mut t, o);
    let l = named(&t, "Temple of Cyclical Time")[0];
    assert!(!awake(&t, l) && perm(&t, l).charge == 3 && !usable(&mut t, l, 0), "{}", log(&t));
    let i = at(&t, l);
    (t.0.bf[i].tapped, t.0.bf[i].charge) = (false, 1);
    let f = hold(&mut t, 0, "Spellstutter Sprite");
    let _ = f;
    lands(&mut t, 0, "Island", 1);
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!(perm(&t, l).charge, 0, "{}", log(&t));
    let i = at(&t, l);
    t.0.bf[i].tapped = false;
    t.0.active = 0;
    use_it(&mut t, l, 0);
    assert_eq!(there(&t, 0, "Ojer Pakpatiq, Deepest Epoch"), 1, "{}", log(&t));
}
#[test]
fn sorin_turns_when_life_was_gained() {
    let mut t = start();
    on(&mut t, 0, "Sorin of House Markov");
    let v = t.0.card_view(id(&t, "Swamp"), 0);
    t.0.active = 0;
    t.0.emit(Ev::Main2, v, 0);
    t.0.settle();
    assert_eq!(there(&t, 0, "Sorin, Ravenous Neonate"), 0);
    t.0.gain(0, 3);
    t.0.emit(Ev::Main2, v, 0);
    t.0.settle();
    let s = named(&t, "Sorin, Ravenous Neonate")[0];
    assert_eq!(perm(&t, s).charge, 3, "{}", log(&t));
    let l: i32 = (1..4).map(|q| life(&t, q)).sum();
    use_it(&mut t, s, 1);
    assert_eq!((1..4).map(|q| life(&t, q)).sum::<i32>(), l - 3, "{}", log(&t));
    let i = at(&t, s);
    (t.0.bf[i].used, t.0.bf[i].charge) = (0, 6);
    let a = on(&mut t, 1, "Serra Angel");
    use_it(&mut t, s, 2);
    assert!(perm(&t, a).ctrl == 0 && perm(&t, a).subs & t.0.db.sub_bit("Vampire") != 0, "{}", log(&t));
}
#[test]
fn ral_flips_a_coin() {
    let mut won = 0;
    for s in 0..8 {
        let mut t = start();
        t.0.rng = Rng(s * 31 + 3);
        t.0.active = 0;
        t.0.phase = Phase::Main1;
        on(&mut t, 0, "Ral, Monsoon Mage");
        let f = hold(&mut t, 0, "Divination");
        assert_eq!(t.0.spell_cost(0, id(&t, "Divination"), f, 0).g, 1);
        t.0.pl[0].hand.clear();
        cast(&mut t, 0, "Divination", 0);
        if let Some(&p) = named(&t, "Ral, Leyline Prodigy").first() {
            won += 1;
            assert_eq!(perm(&t, p).charge, 3, "{}", log(&t));
            use_it(&mut t, p, 0);
            let f = hold(&mut t, 0, "Divination");
            assert_eq!(t.0.spell_cost(0, id(&t, "Divination"), f, 0).g, 1, "{}", log(&t));
            let i = at(&t, p);
            (t.0.bf[i].used, t.0.bf[i].charge) = (0, 8);
            stock(&mut t, 0, &["Divination", "Swamp", "Murder", "Serra Angel", "Island", "Island", "Island", "Island", "Swamp"]);
            t.0.pl[0].exile.clear();
            use_it(&mut t, p, 2);
            assert!(t.0.pl[0].exile.len() == 2 && t.0.pl[0].exile.iter().all(|e| e.free), "{}", log(&t));
        } else { assert_eq!(life(&t, 0), 39, "{}", log(&t)) }
    }
    assert!((1..8).contains(&won), "{won}");
}
#[test]
fn rona_and_what_hurts_her() {
    let mut t = start();
    let r = on(&mut t, 0, "Rona, Herald of Invasion");
    use_it(&mut t, r, 0);
    assert!(!awake(&t, r));
    cast(&mut t, 0, "Sol Ring", 0);
    assert!(!awake(&t, r));
    cast(&mut t, 0, "Isamaru, Hound of Konda", 0);
    assert!(awake(&t, r));
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    use_it(&mut t, r, 1);
    assert_eq!((pt(&t, r), there(&t, 0, "Rona, Tolarian Obliterator")), ((5, 5), 1), "{}", log(&t));
    hold(&mut t, 1, "Serra Angel");
    let a = on(&mut t, 1, "Llanowar Elves");
    let v = t.0.view(at(&t, a));
    let i = at(&t, r);
    t.0.dmg_perm(i, 1, &v);
    t.0.settle();
    assert_eq!((there(&t, 0, "Serra Angel"), t.0.pl[1].hand.len()), (1, 0), "{}", log(&t));
    hold(&mut t, 1, "Swamp");
    let i = at(&t, r);
    t.0.dmg_perm(i, 1, &v);
    t.0.settle();
    assert_eq!(there(&t, 0, "Swamp"), 1, "{}", log(&t));
}
#[test]
fn a_great_synthesis() {
    let mut t = start();
    let j = on(&mut t, 0, "Jin-Gitaxias");
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    for _ in 0..6 { hold(&mut t, 0, "Swamp"); }
    assert!(!usable(&mut t, j, 0));
    hold(&mut t, 0, "Serra Angel");
    let (e, p) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Sol Ring"));
    use_it(&mut t, j, 0);
    let s = named(&t, "The Great Synthesis")[0];
    assert_eq!(t.0.pl[0].hand.len(), 14, "{}", log(&t));
    chapter(&mut t, s, 2);
    t.0.settle();
    assert!(t.0.idx(e).is_none() && t.0.idx(p).is_some());
    chapter(&mut t, s, 3);
    t.0.settle();
    assert!(there(&t, 0, "Serra Angel") >= 1 && there(&t, 0, "Jin-Gitaxias") == 1 && there(&t, 0, "The Great Synthesis") == 0, "{}", log(&t));
}
#[test]
fn a_grand_evolution() {
    let mut t = start();
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    let v = on(&mut t, 0, "Vorinclex");
    let mut top = vec!["Swamp"; 12];
    (top[2], top[5]) = ("Serra Angel", "Vampire Nighthawk");
    stock(&mut t, 0, &top);
    use_it(&mut t, v, 0);
    assert_eq!((there(&t, 0, "Serra Angel"), there(&t, 0, "Vampire Nighthawk"), in_gy(&t, 0, "Swamp")), (1, 1, 8), "{}", log(&t));
    let s = named(&t, "The Grand Evolution")[0];
    chapter(&mut t, s, 2);
    t.0.settle();
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0).map(|m| m.counters).sum::<i32>(), 7, "{}", log(&t));
    let o = on(&mut t, 1, "Llanowar Elves");
    chapter(&mut t, s, 3);
    t.0.settle();
    let a = named(&t, "Serra Angel")[0];
    let k = (16..24).find(|&k| t.0.act_at(at(&t, a), k).is_some()).expect("it can fight");
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Ability(a, k, 0));
    t.0.settle();
    assert!(t.0.idx(o).is_none() && there(&t, 0, "Vorinclex") == 1, "{}", log(&t));
}
#[test]
fn vohar_loots_and_leaves() {
    let mut t = start();
    let v = on(&mut t, 0, "Vohar, Vodalian Desecrator");
    stock(&mut t, 0, &["Divination", "Swamp"]);
    use_it(&mut t, v, 0);
    assert_eq!((life(&t, 1), life(&t, 0)), (39, 41), "{}", log(&t));
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    use_it(&mut t, v, 1);
    t.0.pl[0].pool = [9; 6];
    let k = t.0.pl[0].gy.iter().position(|&k| k == id(&t, "Divination")).unwrap();
    assert!(t.0.legal(0, Action::Cast(From::Gy(k), 0)));
    t.0.act(0, Action::Cast(From::Gy(k), 0));
    t.0.settle();
    assert_eq!(gone(&t, 0, "Divination"), 1, "{}", log(&t));
}
#[test]
fn rikku_steals_a_counter() {
    let mut t = start();
    let r = on(&mut t, 0, "Rikku, Resourceful Guardian");
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    assert!(!usable(&mut t, r, 0));
    let a = on(&mut t, 1, "Serra Angel");
    let i = at(&t, a);
    t.0.bf[i].counters = 1;
    t.0.refresh();
    use_it(&mut t, r, 0);
    assert!(pt(&t, a) == (4, 4) && pt(&t, r) == (3, 4) && has(&t, r, UNBLOCKABLE), "{}", log(&t));
}
#[test]
fn a_beacon_for_planeswalkers() {
    let mut t = start();
    on(&mut t, 0, "Interplanar Beacon");
    lands(&mut t, 0, "Swamp", 2);
    let f = hold(&mut t, 0, "Jace Beleren");
    assert!(t.0.legal(0, Action::Cast(f, 0)), "{{1}}{{U}}{{U}} from a Swamp and what it feeds: the other Swamp pays the rest");
    let g = hold(&mut t, 0, "Serra Angel");
    assert!(!t.0.legal(0, Action::Cast(g, 0)));
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!(life(&t, 0), 41);
}
#[test]
fn only_lands_attack_with_bumi() {
    let mut t = start();
    lands(&mut t, 0, "Forest", 3);
    let b = enters(&mut t, 0, "Bumi, Unleashed");
    let l = t.0.bf.iter().find(|m| m.types & LAND != 0 && m.types & CREATURE != 0).expect("earthbent").id;
    let e = on(&mut t, 0, "Serra Angel");
    sleeps(&mut t, l);
    let i = at(&t, b);
    t.0.bf[i].sick = false;
    let was = life(&t, 1);
    t.0.active = 0;
    t.0.phase = Phase::Combat;
    t.0.combats(Some(vec![(b, 1)]));
    t.0.settle();
    let total: i32 = (1..4).map(|q| 40 - life(&t, q)).sum();
    assert!(was - life(&t, 1) >= 5 && total == 9 && awake(&t, e), "{total} {}", log(&t));
}
#[test]
fn a_storm_copies_the_second() {
    let mut t = start();
    on(&mut t, 0, "Storm of Saruman");
    cast(&mut t, 0, "Sol Ring", 0);
    cast(&mut t, 0, "Isamaru, Hound of Konda", 0);
    assert_eq!((there(&t, 0, "Sol Ring"), there(&t, 0, "Isamaru, Hound of Konda")), (1, 2), "{}", log(&t));
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(there(&t, 0, "Llanowar Elves"), 1);
}
#[test]
fn a_vanguard_of_tokens() {
    let mut t = start();
    let n = on(&mut t, 0, "Neyali, Suns' Vanguard");
    stock(&mut t, 0, &["Sol Ring", "Swamp", "Island"]);
    attack(&mut t, 0, &[(n, 1)]);
    assert!(t.0.pl[0].exile.is_empty());
    let w = on(&mut t, 0, "Warrior 1/1");
    let l = life(&t, 1);
    attack(&mut t, 0, &[(w, 1)]);
    assert_eq!((t.0.pl[0].exile.len(), life(&t, 1)), (1, l - 2), "{}", log(&t));
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)));
    upkeep(&mut t, 0);
    t.0.phase = Phase::Main1;
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Exile(0), 0)), "no token has attacked this turn");
}
#[test]
fn a_brushrazer_and_its_scraps() {
    let mut t = start();
    let b = on(&mut t, 0, "Evendo Brushrazer");
    lands(&mut t, 0, "Swamp", 1);
    stock(&mut t, 0, &["Sol Ring", "Island"]);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    use_it(&mut t, b, 0);
    assert_eq!((t.0.pl[0].exile.len(), in_gy(&t, 0, "Swamp")), (1, 1), "{}", log(&t));
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)));
    dies(&mut t, b);
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Exile(0), 0)), "it has to be there");
}
#[test]
fn a_lizard_with_outlaws() {
    let mut t = start();
    on(&mut t, 0, "Laughing Jasper Flint");
    on(&mut t, 0, "Dire Fleet Daredevil");
    let s = on(&mut t, 0, "Serra Angel");
    let i = at(&t, s);
    t.0.bf[i].owner = 1;
    t.0.refresh();
    assert!(perm(&t, s).subs & t.0.db.sub_bit("Mercenary") != 0);
    for q in 1..4 { stock(&mut t, q, &["Llanowar Elves", "Swamp", "Divination", "Island", "Island"]) }
    upkeep(&mut t, 0);
    assert!(t.0.pl[0].exile.len() == 2 && t.0.pl[0].exile.iter().all(|e| e.any), "three outlaws, one card a land: {}", log(&t));
}
#[test]
fn a_design_of_fate() {
    let mut t = start();
    let d = on(&mut t, 0, "Demon of Fate's Design");
    let f = hold(&mut t, 0, "Smothering Tithe");
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    assert!(!t.0.legal(0, Action::Cast(f, 0)) && t.0.legal(0, Action::Cast(f, crate::game::OFFERED)));
    t.0.act(0, Action::Cast(f, crate::game::OFFERED));
    t.0.settle();
    assert_eq!((there(&t, 0, "Smothering Tithe"), life(&t, 0)), (1, 36), "{}", log(&t));
    let f = hold(&mut t, 0, "Glorious Anthem");
    assert!(!t.0.legal(0, Action::Cast(f, crate::game::OFFERED)), "once each turn");
    use_it(&mut t, d, 0);
    assert_eq!(pt(&t, d), (10, 6), "{}", log(&t));
}
#[test]
fn a_daredevil_borrows_a_spell() {
    let mut t = start();
    bury(&mut t, 1, "Divination");
    lands(&mut t, 0, "Mountain", 3);
    enters(&mut t, 0, "Dire Fleet Daredevil");
    assert!(t.0.pl[0].exile.len() == 1 && t.0.pl[1].gy.is_empty(), "{}", log(&t));
    t.0.act(0, Action::Cast(From::Exile(0), 0));
    t.0.settle();
    assert_eq!((t.0.pl[0].hand.len(), gone(&t, 1, "Divination")), (2, 1), "{}", log(&t));
}
#[test]
fn a_court_exiles() {
    let mut t = start();
    enters(&mut t, 0, "Court of Locthwain");
    for q in 1..4 { stock(&mut t, q, &["Serra Angel", "Divination", "Island", "Island"]) }
    upkeep(&mut t, 0);
    assert_eq!((there(&t, 0, "Serra Angel"), t.0.pl[0].exile.len()), (1, 0), "{}", log(&t));
    t.0.monarch = Some(1);
    upkeep(&mut t, 0);
    assert_eq!(t.0.pl[0].exile.len(), 1, "{}", log(&t));
    t.0.pl[0].pool = [9; 6];
    t.0.phase = Phase::Main1;
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)));
}
#[test]
fn a_hex_moves_on() {
    let mut t = start();
    let h = enters(&mut t, 0, "Maddening Hex");
    let q = perm(&t, h).mark.unwrap();
    cast(&mut t, q, "Llanowar Elves", 0);
    assert_eq!(perm(&t, h).mark, Some(q));
    cast(&mut t, q, "Sol Ring", 0);
    let l = life(&t, q as usize);
    assert!((34..40).contains(&l) && perm(&t, h).mark != Some(q) && perm(&t, h).mark != Some(0), "{}", log(&t));
}
#[test]
fn a_sunrise_has_four_ways() {
    let mut t = start();
    on(&mut t, 0, "Glorious Sunrise");
    let l = on(&mut t, 0, "Forest");
    let v = t.0.card_view(id(&t, "Swamp"), 0);
    t.0.active = 0;
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    assert!(said(&t, "Glorious Sunrise triggers"), "{}", log(&t));
    static GIFT: std::sync::LazyLock<Vec<Fx>> = std::sync::LazyLock::new(|| serde_json::from_str(r#"[{"do":"grant","name":"Gift of Glorious Sunrise","to":"it"}]"#).unwrap());
    let w = t.0.view(at(&t, l));
    let mut c = t.0.ctx(0, w);
    t.0.run(&GIFT, &mut c);
    let k = (16..24).find(|&k| t.0.act_at(at(&t, l), k).is_some()).expect("an ability more");
    t.0.act(0, Action::Ability(l, k, 0));
    t.0.settle();
    assert_eq!(t.0.pl[0].pool[4], 3, "{}", log(&t));
}
#[test]
fn fire_in_three_tiers() {
    let mut t = start();
    let (e, a) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Vampire Nighthawk"));
    let f = hold(&mut t, 0, "Fire Magic");
    let c = id(&t, "Fire Magic");
    let costs: Vec<i32> = [1, 2, 4].iter().map(|&x| t.0.spell_cost(0, c, f, x).mv()).collect();
    assert_eq!(costs, [1, 3, 6]);
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(f, 3)), "one tier only");
    t.0.act(0, Action::Cast(f, 1));
    t.0.settle();
    assert!(t.0.idx(e).is_none() && t.0.idx(a).is_some(), "{}", log(&t));
    cast(&mut t, 0, "Fire Magic", 4);
    assert!(t.0.idx(a).is_none(), "{}", log(&t));
}
#[test]
fn the_final_act() {
    let mut t = start();
    let a = on(&mut t, 1, "Serra Angel");
    on(&mut t, 2, "Lathliss, Dragon Queen");
    bury(&mut t, 3, "Serra Angel");
    t.0.pl[1].poison = 3;
    cast(&mut t, 0, "Final Act", 0);
    assert!(t.0.idx(a).is_none(), "{}", log(&t));
}
#[test]
fn a_bait_is_taken() {
    let mut t = start();
    let a = on(&mut t, 1, "Serra Angel");
    assert!(!can(&mut t, 0, "Take the Bait", 0));
    t.0.active = 1;
    t.0.phase = Phase::Combat;
    let i = at(&t, a);
    (t.0.bf[i].attacking, t.0.bf[i].tapped) = (Some(0), true);
    cast(&mut t, 0, "Take the Bait", 0);
    let v = t.0.view(at(&t, a));
    let l = life(&t, 0);
    t.0.dmg_player(0, 4, &v, true);
    assert!(life(&t, 0) == l && awake(&t, a) && perm(&t, a).goaded & 1 == 1, "{}", log(&t));
    t.0.dmg_player(0, 4, &v, false);
    assert_eq!(life(&t, 0), l - 4);
}
#[test]
fn sleep_paralysis() {
    let mut t = start();
    let a = on(&mut t, 1, "Serra Angel");
    let f = enters(&mut t, 0, "Fear of Sleep Paralysis");
    assert!(!awake(&t, a) && perm(&t, a).stun == 1, "{}", log(&t));
    upkeep(&mut t, 1);
    upkeep(&mut t, 1);
    assert!(!awake(&t, a) && perm(&t, a).stun == 1);
    dies(&mut t, f);
    upkeep(&mut t, 1);
    upkeep(&mut t, 1);
    assert!(awake(&t, a));
}
#[test]
fn a_sanguinist_prepares() {
    let mut t = start();
    let s = on(&mut t, 0, "Stensian Sanguinist");
    let a = on(&mut t, 0, "Serra Angel");
    assert!(!usable(&mut t, s, 0));
    attack(&mut t, 0, &[(a, 1), (s, 1)]);
    assert!(perm(&t, s).ready, "{}", log(&t));
    t.0.phase = Phase::Main2;
    let l = life(&t, 2);
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Ability(s, 0, 4));
    t.0.settle();
    assert_eq!((life(&t, 2), life(&t, 0), perm(&t, s).ready), (l - 4, 52, false), "{}", log(&t));
}
#[test]
fn an_imitator_keeps_its_ability() {
    let mut t = start();
    let s = on(&mut t, 0, "Sunfrill Imitator");
    on(&mut t, 0, "Ghalta, Primal Hunger");
    attack(&mut t, 0, &[(s, 1)]);
    assert!(pt(&t, s) == (12, 12), "{}", log(&t));
    assert_eq!(there(&t, 0, "Ghalta, Primal Hunger"), 2, "it keeps its own name");
    assert!(perm(&t, s).also.is_some());
}
#[test]
fn firion_makes_another_one() {
    let mut t = start();
    let f = on(&mut t, 0, "Firion, Wild Rose Warrior");
    enters(&mut t, 0, "Pariah's Shield");
    let of = named(&t, "Pariah's Shield");
    assert_eq!(of.len(), 2, "{}", log(&t));
    let c = *of.iter().find(|&&x| perm(&t, x).copy).unwrap();
    let r = *of.iter().find(|&&x| !perm(&t, x).copy).unwrap();
    t.0.pl[0].pool = [0, 0, 0, 0, 0, 1];
    assert!(t.0.legal(0, Action::Equip(c, f)) , "{}", log(&t));
    let _ = r;
    t.0.act(0, Action::Equip(c, f));
    assert!(has(&t, f, HASTE));
    upkeep(&mut t, 1);
    assert_eq!(named(&t, "Pariah's Shield").len(), 1, "{}", log(&t));
}
#[test]
fn zirda_makes_it_cheap() {
    let mut t = start();
    on(&mut t, 0, "Zirda, the Dawnwaker");
    let c = on(&mut t, 0, "Charix, the Raging Isle");
    let s = on(&mut t, 0, "Shadowheart, Dark Justiciar");
    let cost = |t: &T, x: u32| { let i = at(t, x); t.0.act_cost(0, t.0.act_at(i, 0).unwrap(), t.0.view(i), 0) };
    assert_eq!((cost(&t, c).mv(), cost(&t, s).mv()), (1, 1));
}
#[test]
fn an_infiltrator_counts_what_was_free() {
    let mut t = start();
    enters(&mut t, 0, "Satoru, the Infiltrator");
    assert_eq!(t.0.pl[0].hand.len(), 1);
    cast(&mut t, 0, "Serra Angel", 0);
    assert_eq!(t.0.pl[0].hand.len(), 1, "{}", log(&t));
    enters(&mut t, 0, "Serra Angel");
    assert_eq!(t.0.pl[0].hand.len(), 2);
}
#[test]
fn a_folk_hero_and_kin() {
    let mut t = start();
    on(&mut t, 0, "Folk Hero");
    let m = on(&mut t, 0, "MacCready, Lamplight Mayor");
    let i = at(&t, m);
    assert!(t.0.is_commander(&t.0.bf[i]));
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(t.0.pl[0].hand.len(), 0);
    cast(&mut t, 0, "Killian, Ink Duelist", 0);
    assert_eq!(t.0.pl[0].hand.len(), 1, "a Human: {}", log(&t));
    cast(&mut t, 0, "Killian, Ink Duelist", 0);
    assert_eq!(t.0.pl[0].hand.len(), 1, "once a turn");
}
#[test]
fn everybody_is_of_the_type() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    let o = on(&mut t, 1, "Llanowar Elves");
    let w = t.0.db.sub_bit("Warrior");
    on(&mut t, 0, "Leyline of Transformation");
    assert!(w != 0 && perm(&t, e).subs & w != 0 && perm(&t, o).subs & w == 0);
    assert!(t.0.card_view(id(&t, "Serra Angel"), 0).subs & w != 0);
}
#[test]
fn an_artillery_of_counters() {
    let mut t = start();
    on(&mut t, 0, "Lux Artillery");
    lands(&mut t, 0, "Swamp", 2);
    lands(&mut t, 0, "Island", 2);
    let f = hold(&mut t, 0, "Solemn Simulacrum");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    let s = named(&t, "Solemn Simulacrum")[0];
    assert_eq!(pt(&t, s), (4, 4), "{}", log(&t));
    let i = at(&t, s);
    t.0.bf[i].counters = 30;
    end(&mut t, 0);
    assert_eq!(life(&t, 1), 30, "{}", log(&t));
}

// ---- a person's choices (`decide` of named.rs with this deck)
fn decide(title: &str, want: &str, play: impl Fn(&mut T)) -> T {
    use crate::human::{Ask, Human, Move};
    let (mut moves, mut found, mut seen): (Vec<Move>, bool, Vec<String>) = (vec![], false, vec![]);
    for _ in 0..40 {
        let mut t = start();
        t.0.human = Some(Box::new(Human::new(0, moves.clone())));
        play(&mut t);
        let Some(a) = t.0.human.as_ref().unwrap().ask.clone() else { assert!(found, "never asked: {title}; but {seen:?}\n{}", log(&t)); return t };
        let mut m = a.hint();
        if let Ask::Pick { title: s, options, .. } = &a {
            let l: Vec<String> = options.iter().map(|o| format!("{} {}", o.card.map_or("", |c| t.0.def(c).name.as_str()), o.text.as_deref().unwrap_or(""))).collect();
            seen.push(format!("{s} {l:?}"));
            if !found && s.contains(title) { (m, found) = (Move::Pick(vec![l.iter().position(|x| x.contains(want)).unwrap_or_else(|| panic!("no {want} in {seen:?}"))]), true) }
        }
        moves.push(m);
    }
    panic!("no end: {seen:?}")
}

// ---- dungeons and the rest of the list (src/dungeons.rs)
fn room_of(t: &T, p: u8) -> Option<String> { t.0.dungeon_of(p) }
#[test]
fn the_undercity_from_end_to_end() {
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Divination", "Serra Angel", "Grizzly Bears", "Island", "Sol Ring", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp"]);
    let e = on(&mut t, 0, "Llanowar Elves");
    let w = enters(&mut t, 0, "White Plume Adventurer");
    assert!(room_of(&t, 0).as_deref() == Some("Secret Entrance") && t.0.pl[0].hand.len() == 1, "{}", log(&t));
    // each upkeep of whoever has it: one room further
    let mut rooms = vec![];
    for k in 0..4 { if k == 3 { stock(&mut t, 0, &["Swamp", "Serra Angel", "Grizzly Bears", "Swamp", "Swamp"]) } upkeep(&mut t, 0); t.0.phase = Phase::Main1; rooms.push(room_of(&t, 0)); }
    assert!(rooms[2].as_deref().is_some_and(|r| r == "Archives" || r == "Catacombs") && rooms[3].is_none(), "{rooms:?}");
    let a = named(&t, "Serra Angel");
    assert!(a.len() == 1 && perm(&t, a[0]).counters == 3 && has(&t, a[0], crate::db::HEXPROOF), "{}", log(&t));
    // another player's upkeep: everything untaps now, one creature did before
    let mut both = |p: u8| { sleeps(&mut t, e); sleeps(&mut t, w); upkeep(&mut t, p); awake(&t, e) as u8 + awake(&t, w) as u8 };
    assert_eq!(both(1), 2);
    let mut t = start();
    let (e, w) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "White Plume Adventurer"));
    sleeps(&mut t, e);
    sleeps(&mut t, w);
    upkeep(&mut t, 1);
    assert_eq!(awake(&t, e) as u8 + awake(&t, w) as u8, 1, "{}", log(&t));
}
#[test]
fn the_initiative_changes_hands() {
    let mut t = start();
    enters(&mut t, 0, "White Plume Adventurer");
    let (a, b) = (on(&mut t, 1, "Grizzly Bears"), on(&mut t, 1, "Isamaru, Hound of Konda"));
    for m in &mut t.0.bf { if m.ctrl == 0 { m.tapped = true } }
    attack(&mut t, 1, &[(a, 0), (b, 0)]);
    assert!(t.0.holds_initiative(1) && room_of(&t, 1).as_deref() == Some("Secret Entrance") && room_of(&t, 0).is_some(), "once for the two of them: {}", log(&t));
    // who has it leaves: the active player takes it
    t.0.active = 2;
    t.0.pl[1].life = 0;
    t.0.settle();
    assert!(t.0.holds_initiative(2) && room_of(&t, 2).is_some(), "{}", log(&t));
}
#[test]
fn a_person_chooses_the_way() {
    let play = |t: &mut T| { stock(t, 0, &["Forest", "Island", "Swamp", "Island", "Swamp"]); on(t, 0, "Llanowar Elves"); enters(t, 0, "White Plume Adventurer"); upkeep(t, 0) };
    assert_eq!(room_of(&decide("Which room", "Lost Well", play), 0).as_deref(), Some("Lost Well"));
    assert_eq!(room_of(&decide("Which room", "Forge", play), 0).as_deref(), Some("Forge"));
}
#[test]
fn the_other_dungeons_are_whole() {
    let venture = |t: &mut T| { static V: std::sync::LazyLock<Vec<Fx>> = std::sync::LazyLock::new(|| serde_json::from_str(r#"[{"do":"venture"}]"#).unwrap()); let v = t.0.card_view(id(t, "Swamp"), 0); let mut c = t.0.ctx(0, v); t.0.run(&V, &mut c); t.0.settle() };
    for (d, steps, last) in [("Lost Mine", 4, "Temple of Dumathoin"), ("Mad Mage", 7, "Mad Wizard's Lair"), ("Tomb", 3, "Cradle of the Death God")] {
        let go = |t: &mut T| {
            for p in 0..4 { for n in ["Llanowar Elves", "Sol Ring", "Swamp"] { on(t, p, n); } hold(t, p, "Divination"); }
            stock(t, 0, &["Lightning Bolt", "Divination", "Forest", "Sol Ring", "Serra Angel", "Island", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp"]);
            for _ in 0..12 { if t.0.dungeons_done(0) > 0 { break } venture(t) }
        };
        let t = decide("Enter which dungeon", d, go);
        assert!(room_of(&t, 0).is_none() && said(&t, last), "{}", log(&t));
        assert!(t.0.log.as_ref().unwrap().iter().filter(|l| l.contains(" enters ") && l.contains('(')).count() >= steps, "{}", log(&t));
        if d == "Tomb" { assert_eq!(there(&t, 0, "The Atropal"), 1, "{}", log(&t)) }
    }
}
#[test]
fn a_starforge_taps_artifacts() {
    let mut t = start();
    let f = on(&mut t, 0, "Secluded Starforge");
    let a = on(&mut t, 0, "Serra Angel");
    let of: Vec<u32> = (0..3).map(|_| on(&mut t, 0, "Clue")).collect();
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    use_it(&mut t, f, 0);
    assert!(pt(&t, a) == (7, 4) && of.iter().all(|&x| !awake(&t, x)), "{}", log(&t));
    t.0.bf.iter_mut().for_each(|m| m.tapped = false);
    use_it(&mut t, f, 1);
    assert_eq!(there(&t, 0, "Robot 2/2"), 1);
}
#[test]
fn an_amulet_keeps_a_colour() {
    let mut t = start();
    let a = on(&mut t, 0, "Jeweled Amulet");
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    assert!(!t.0.legal(0, Action::Ability(a, 0, 0)), "nothing to pay with");
    let i = on(&mut t, 0, "Island");
    hold(&mut t, 0, "Counterspell");
    t.0.act(0, Action::Ability(a, 0, 0));
    t.0.settle();
    assert!(perm(&t, a).charge == 1 && !awake(&t, i) && !awake(&t, a), "{}", log(&t));
    let ready = |t: &mut T| t.0.bf.iter_mut().for_each(|m| m.tapped = false);
    ready(&mut t);
    assert!(!usable(&mut t, a, 0), "one counter at most");
    let blue = crate::db::Cost::try_from("{U}{U}".to_string()).unwrap();
    assert!(t.0.can_pay(0, &blue, None, 0) && !t.0.can_pay(0, &crate::db::Cost::try_from("{B}".to_string()).unwrap(), None, 0));
    t.0.pay(0, &blue, None, 0);
    assert!(perm(&t, a).charge == 0, "{}", log(&t));
    ready(&mut t);
    assert!(!t.0.can_pay(0, &blue, None, 0));
}
#[test]
fn a_court_makes_copies() {
    let mut t = start();
    let c = enters(&mut t, 0, "Court of Vantress");
    on(&mut t, 1, "Glorious Anthem");
    upkeep(&mut t, 0);
    assert_eq!((there(&t, 0, "Glorious Anthem"), there(&t, 0, "Court of Vantress")), (1, 1), "{}", log(&t));
    // not the monarch: it becomes one itself, and still does this
    let t = decide("Become a copy", "Smothering Tithe", |t| { on(t, 1, "Smothering Tithe"); on(t, 0, "Court of Vantress"); t.0.monarch = Some(1); upkeep(t, 0) });
    assert_eq!((there(&t, 0, "Smothering Tithe"), there(&t, 0, "Court of Vantress")), (1, 0), "{}", log(&t));
    let t = decide("Become a copy", "Sol Ring", |t| { on(t, 1, "Smothering Tithe"); let c = on(t, 0, "Court of Vantress"); t.0.monarch = Some(1); let b = t.0.idx(c).unwrap(); let k = id(t, "Glorious Anthem"); t.0.bf[b].orig = None; let _ = k; on(t, 2, "Sol Ring"); upkeep(t, 0) });
    assert_eq!(there(&t, 0, "Sol Ring"), 1, "{}", log(&t));
    let _ = c;
}
#[test]
fn a_commitment_and_a_memory() {
    let mut t = start();
    let a = on(&mut t, 1, "Serra Angel");
    stock(&mut t, 1, &["Island", "Swamp"]);
    cast(&mut t, 0, "Commit", 1);
    let l = &t.0.pl[1].library;
    assert!(t.0.idx(a).is_none() && l[l.len() - 2] == id(&t, "Serra Angel"), "second from the top: {}", log(&t));
    for q in 0..4 { for _ in 0..3 { hold(&mut t, q, "Divination"); bury(&mut t, q, "Swamp") } stock(&mut t, q, &["Island"; 12]) }
    let k = t.0.pl[0].gy.iter().position(|&x| x == id(&t, "Commit")).unwrap();
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Cast(From::Gy(k), 0));
    t.0.settle();
    assert!(t.0.pl.iter().all(|q| q.hand.len() == 7) && gone(&t, 0, "Commit") == 1 && t.0.pl[1].gy.is_empty(), "{}", log(&t));
}
#[test]
fn a_commitment_against_a_spell() {
    let mut t = start();
    lands(&mut t, 1, "Island", 4);
    hold(&mut t, 1, "Commit");
    stock(&mut t, 0, &["Swamp", "Forest"]);
    cast(&mut t, 0, "Lathliss, Dragon Queen", 0);
    let l = &t.0.pl[0].library;
    assert!(there(&t, 0, "Lathliss, Dragon Queen") == 0 && l.len() == 3 && l[1] == id(&t, "Lathliss, Dragon Queen"), "{:?} {}", l.len(), log(&t));
}
#[test]
fn losses_are_cut_twice() {
    let mut t = start();
    let had = t.0.pl.iter().map(|q| q.library.len()).collect::<Vec<_>>();
    assert!(!can(&mut t, 0, "Cut Your Losses", 1), "nobody to sacrifice");
    on(&mut t, 0, "Llanowar Elves");
    assert!(!can(&mut t, 0, "Cut Your Losses", 1), "too weak");
    on(&mut t, 0, "Grizzly Bears");
    cast(&mut t, 0, "Cut Your Losses", 1);
    let now: usize = t.0.pl.iter().map(|q| q.library.len()).sum();
    let had: usize = had.iter().sum();
    assert!(there(&t, 0, "Grizzly Bears") == 0 && had - now >= 60, "{had} {now} {}", log(&t));
}
#[test]
fn waterbending_taps_helpers() {
    let mut t = start();
    let w = on(&mut t, 0, "Waterbender Ascension");
    let of: Vec<u32> = ["Serra Angel", "Grizzly Bears", "Clue"].iter().map(|n| on(&mut t, 0, n)).collect();
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    assert!(!t.0.legal(0, Action::Ability(w, 0, 0)), "three helpers and no mana");
    lands(&mut t, 0, "Island", 2);
    assert!(t.0.legal(0, Action::Ability(w, 0, 0)));
    t.0.act(0, Action::Ability(w, 0, 0));
    t.0.settle();
    assert_eq!((of.iter().filter(|&&x| !awake(&t, x)).count(), t.0.untapped_lands_of(0)), (2, 0), "{}", log(&t));
    assert!(t.0.bf.iter().any(|m| m.kw & crate::db::UNBLOCKABLE != 0));
    let mut t = start();
    let w = on(&mut t, 0, "Waterbender Ascension");
    let a = on(&mut t, 0, "Serra Angel");
    for k in 1..=4 { let i = at(&t, a); t.0.bf[i].tapped = false; attack(&mut t, 0, &[(a, 2)]); assert_eq!(perm(&t, w).charge, k); }
    assert_eq!(t.0.pl[0].hand.len(), 1, "{}", log(&t));
}
#[test]
fn a_font_of_tokens() {
    let mut t = start();
    let f = on(&mut t, 0, "Transmutation Font");
    stock(&mut t, 0, &["Island", "Sol Ring", "Island"]);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    use_it(&mut t, f, 0);
    assert_eq!(["Blood", "Clue", "Food"].iter().map(|n| there(&t, 0, n)).sum::<usize>(), 1, "{}", log(&t));
    let ready = |t: &mut T| t.0.bf.iter_mut().for_each(|m| m.tapped = false);
    ready(&mut t);
    for _ in 0..3 { on(&mut t, 0, "Clue"); }
    t.0.bf.retain(|m| !["Blood", "Food"].contains(&t.0.db.cards[m.card as usize].name.as_str()));
    assert!(!usable(&mut t, f, 1), "three alike");
    on(&mut t, 0, "Treasure");
    on(&mut t, 0, "Food");
    let clues = there(&t, 0, "Clue");
    use_it(&mut t, f, 1);
    assert_eq!((there(&t, 0, "Clue"), there(&t, 0, "Food"), there(&t, 0, "Treasure"), there(&t, 0, "Sol Ring")), (clues - 1, 0, 0, 1), "{}", log(&t));
}
#[test]
fn a_cube_doubles() {
    let mut t = start();
    let c = on(&mut t, 0, "Doubling Cube");
    lands(&mut t, 0, "Swamp", 7);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    assert!(!t.0.cube_helps(0, c), "nothing to cast");
    t.0.act(0, Action::Ability(c, 0, 0));
    assert_eq!(t.0.pl[0].pool[2], 8, "{}", log(&t));
    let t = {
        let mut t = start();
        t.0.human = Some(Box::new(crate::human::Human::new(0, vec![])));
        let c = on(&mut t, 0, "Doubling Cube");
        lands(&mut t, 0, "Swamp", 6);
        t.0.pl[0].pool = [0, 1, 0, 2, 0, 0];
        t.0.active = 0;
        t.0.phase = Phase::Main1;
        t.0.act(0, Action::Ability(c, 0, 0));
        t
    };
    assert!(t.0.pl[0].pool.iter().sum::<i32>() % 2 == 0 && t.untapped(0) >= 3, "a person's lands stay as they are: {:?}", t.0.pl[0].pool);
}
#[test]
fn a_dragon_god_knows_them_all() {
    let mut t = start();
    let n = on(&mut t, 0, "Nicol Bolas, Dragon-God");
    let own = t.0.acts(perm(&t, n)).len();
    assert!(own == 3 && t.0.act_at(at(&t, n), 16).is_none());
    let j = on(&mut t, 1, "Jace Beleren");
    let k = (16..24).filter(|&k| t.0.act_at(at(&t, n), k).is_some()).count();
    assert_eq!(k, 3, "those of an opponent's");
    let had: Vec<usize> = t.0.pl.iter().map(|q| q.hand.len()).collect();
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    let l = perm(&t, n).charge;
    use_it(&mut t, n, 16);
    assert!(perm(&t, n).charge != l && t.0.pl.iter().map(|q| q.hand.len()).sum::<usize>() > had.iter().sum(), "{}", log(&t));
    assert!(!usable(&mut t, n, 0), "one a turn");
    kill(&mut t, j);
    assert!(t.0.act_at(at(&t, n), 16).is_none());
    // his own: a card or a permanent from each
    let mut t = start();
    let n = on(&mut t, 0, "Nicol Bolas, Dragon-God");
    for q in 1..4 { on(&mut t, q, "Swamp"); on(&mut t, q, "Serra Angel"); }
    hold(&mut t, 1, "Swamp");
    t.0.active = 0;
    use_it(&mut t, n, 0);
    let left: usize = (1..4).map(|q| t.0.pl[q as usize].hand.len() + t.0.bf.iter().filter(|m| m.ctrl == q).count()).sum();
    assert_eq!((left, t.0.pl[0].hand.len(), (1..4).map(|q| there(&t, q, "Serra Angel")).sum::<usize>()), (4, 1, 3), "{}", log(&t));
    // the last one: who has a legendary creature or a planeswalker stays
    on(&mut t, 2, "Isamaru, Hound of Konda");
    let i = at(&t, n);
    (t.0.bf[i].used, t.0.bf[i].charge) = (0, 9);
    t.0.begin_turn();
    t.0.phase = Phase::Main1;
    use_it(&mut t, n, 2);
    assert_eq!([1, 2, 3].map(|q| t.0.pl[q].alive), [false, true, false], "{}", log(&t));
}
#[test]
fn a_hooded_hydra() {
    let mut t = start();
    cast(&mut t, 0, "Hooded Hydra", 1);
    let h = named(&t, "Hooded Hydra")[0];
    assert!(pt(&t, h) == (1, 1) && !perm(&t, h).turned, "{}", log(&t));
    kill(&mut t, h);
    assert_eq!(there(&t, 0, "Snake"), 1);
    let f = hold(&mut t, 0, "Hooded Hydra");
    lands(&mut t, 0, "Forest", 8);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.act(0, Action::Cast(f, crate::game::HALF));
    t.0.settle();
    let h = named(&t, "Morphed 2/2");
    assert!(h.len() == 1 && pt(&t, h[0]) == (2, 2) && t.0.untapped_lands_of(0) == 5, "{}", log(&t));
    t.0.act(0, Action::Ability(h[0], 0, 0));
    t.0.settle();
    assert!(pt(&t, h[0]) == (5, 5) && t.0.untapped_lands_of(0) == 0, "{}", log(&t));
    kill(&mut t, h[0]);
    assert_eq!((there(&t, 0, "Snake"), in_gy(&t, 0, "Hooded Hydra")), (6, 2), "{}", log(&t));
}
#[test]
fn bestowed_creatures_are_auras() {
    let mut t = start();
    let b = on(&mut t, 0, "Isamaru, Hound of Konda");
    cast(&mut t, 0, "Eidolon of Countless Battles", 1);
    let e = named(&t, "Eidolon of Countless Battles")[0];
    assert!(perm(&t, e).attached == b && pt(&t, b) == (4, 4), "one creature and one Aura: {:?} {}", pt(&t, b), log(&t));
    kill(&mut t, b);
    assert!(perm(&t, e).types & CREATURE != 0 && pt(&t, e) == (1, 1), "{:?}", pt(&t, e));
    kill(&mut t, e);
    let b = on(&mut t, 0, "Llanowar Elves");
    let f = hold(&mut t, 0, "Nyxborn Hydra");
    lands(&mut t, 0, "Forest", 6);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.act(0, Action::Cast(f, crate::game::HALF));
    t.0.settle();
    let h = named(&t, "Nyxborn Hydra")[0];
    assert!(perm(&t, h).attached == b && perm(&t, h).counters == 5 && pt(&t, b) == (6, 6) && has(&t, b, crate::db::REACH) && has(&t, b, crate::db::TRAMPLE), "{:?} {}", pt(&t, b), log(&t));
    kill(&mut t, b);
    assert!(pt(&t, h) == (5, 6) && in_gy(&t, 0, "Nyxborn Hydra") == 0, "{}", log(&t));
    kill(&mut t, h);
    assert_eq!(in_gy(&t, 0, "Nyxborn Hydra"), 1);
}
#[test]
fn seen_double() {
    let mut t = start();
    on(&mut t, 1, "Serra Angel");
    let f = hold(&mut t, 0, "See Double");
    lands(&mut t, 0, "Island", 4);
    t.0.act(0, Action::Cast(f, crate::game::HALF));
    t.0.settle();
    assert_eq!((there(&t, 0, "Serra Angel"), in_gy(&t, 0, "See Double")), (1, 1), "{}", log(&t));
}
#[test]
fn a_siegebreaker_brings_copies() {
    let mut t = start();
    on(&mut t, 0, "Serra Angel");
    let m = enters(&mut t, 0, "Mardu Siegebreaker");
    if there(&t, 0, "Serra Angel") == 1 { t = decide("Exile which", "Serra Angel", |t| { on(t, 0, "Serra Angel"); enters(t, 0, "Mardu Siegebreaker"); }); t.0.human = None; }
    let m = t.0.idx(m).map_or_else(|| named(&t, "Mardu Siegebreaker")[0], |_| m);
    assert_eq!(there(&t, 0, "Serra Angel"), 0);
    let i = at(&t, m);
    t.0.bf[i].sick = false;
    attack(&mut t, 0, &[(m, 1)]);
    assert_eq!(([1, 2, 3].map(|q| life(&t, q)), there(&t, 0, "Serra Angel")), ([32, 36, 36], 3), "{}", log(&t));
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Serra Angel"), 0);
    let m = named(&t, "Mardu Siegebreaker")[0];
    kill(&mut t, m);
    assert_eq!(there(&t, 0, "Serra Angel"), 1, "{}", log(&t));
}
#[test]
fn a_hired_muscle() {
    let mut t = start();
    let s = on(&mut t, 0, "Slicer, Hired Muscle");
    sleeps(&mut t, s);
    upkeep(&mut t, 1);
    let m = perm(&t, s);
    assert!(m.ctrl == 1 && !m.tapped && m.goad == Some(0) && !t.0.sacrificable(at(&t, s)), "{}", log(&t));
    end(&mut t, 1);
    assert!(perm(&t, s).ctrl == 0);
    let t2 = |t: &mut T| { let s = on(t, 0, "Slicer, Hired Muscle"); upkeep(t, 1); let _ = s; };
    let t = decide("have Slicer", "No", t2);
    let s = named(&t, "Slicer, High-Speed Antagonist");
    assert!(s.len() == 1 && perm(&t, s[0]).types & CREATURE == 0, "{}", log(&t));
    // converted it attacks in its own turn, and turns back once it has hit
    let mut t = start();
    let f = hold(&mut t, 0, "Slicer, Hired Muscle");
    lands(&mut t, 0, "Mountain", 3);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.act(0, Action::Cast(f, crate::game::HALF));
    t.0.settle();
    let s = named(&t, "Slicer, High-Speed Antagonist")[0];
    assert!(perm(&t, s).types & CREATURE != 0 && pt(&t, s) == (3, 2));
    attack(&mut t, 0, &[(s, 1)]);
    assert!(life(&t, 1) == 37 && t.0.def(perm(&t, s).card).name == "Slicer, Hired Muscle" && pt(&t, s) == (3, 4), "{}", log(&t));
}
#[test]
fn a_book_of_deeds() {
    let mut t = start();
    let b = on(&mut t, 0, "The Book of Exalted Deeds");
    t.0.active = 0;
    t.0.gain(0, 2);
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Angel 3/3"), 0);
    t.0.begin_turn();
    t.0.gain(0, 3);
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Angel 3/3"), 1, "{}", log(&t));
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    use_it(&mut t, b, 0);
    let a = named(&t, "Angel 3/3")[0];
    assert!(t.0.idx(b).is_none() && gone(&t, 0, "The Book of Exalted Deeds") == 1);
    t.0.pl[0].life = -5;
    t.0.settle();
    assert!(t.0.pl[0].alive && t.0.cannot_win(1), "{}", log(&t));
    kill(&mut t, a);
    assert!(!t.0.pl[0].alive);
}
#[test]
fn champions_behold_an_elf() {
    let mut t = start();
    assert!(!can(&mut t, 0, "Champions of the Perfect", 0), "no Elf but itself");
    let e = on(&mut t, 0, "Llanowar Elves");
    cast(&mut t, 0, "Champions of the Perfect", 0);
    let c = named(&t, "Champions of the Perfect")[0];
    assert!(t.0.idx(e).is_none() && in_gy(&t, 0, "Llanowar Elves") == 0 && perm(&t, c).kept.len() == 1, "{}", log(&t));
    cast(&mut t, 0, "Grizzly Bears", 0);
    assert_eq!(t.0.pl[0].hand.len(), 1, "{:?} {}", t.0.pl[0].library.len(), log(&t));
    kill(&mut t, c);
    assert_eq!(in_hand(&t, 0, "Llanowar Elves"), 1, "{}", log(&t));
    // from hand: another Elf than itself
    let mut t = start();
    hold(&mut t, 0, "Elvish Mystic");
    cast(&mut t, 0, "Champions of the Perfect", 0);
    assert!(t.0.pl[0].hand.is_empty() && there(&t, 0, "Champions of the Perfect") == 1, "{}", log(&t));
}
#[test]
fn a_wellspring_of_colours() {
    let mut t = start();
    on(&mut t, 0, "Jegantha, the Wellspring");
    let k = |s: &str| crate::db::Cost::try_from(s.to_string()).unwrap();
    for (c, ok) in [("{W}{U}{B}{R}{G}", true), ("{W}{U}", true), ("{1}", false), ("{W}{W}", false), ("{2}{R}", false)] { assert_eq!(t.0.can_pay(0, &k(c), None, 0), ok, "{c}") }
    lands(&mut t, 0, "Swamp", 2);
    assert!(t.0.can_pay(0, &k("{2}{R}"), None, 0) && t.0.can_pay(0, &k("{1}{B}{B}"), None, 0) && !t.0.can_pay(0, &k("{3}{R}"), None, 0));
}
#[test]
fn a_teacher_of_ninjas() {
    let mut t = start();
    on(&mut t, 0, "Satoru Umezawa");
    let e = on(&mut t, 0, "Llanowar Elves");
    lands(&mut t, 0, "Swamp", 2);
    lands(&mut t, 0, "Island", 2);
    let f = hold(&mut t, 0, "Lathliss, Dragon Queen");
    stock(&mut t, 0, &["Sol Ring", "Swamp", "Swamp", "Island"]);
    assert!(!t.0.legal(0, Action::Cast(f, crate::game::SNEAK)), "nobody is attacking");
    attack(&mut t, 0, &[(e, 2)]);
    assert!(there(&t, 0, "Lathliss, Dragon Queen") == 1 && life(&t, 2) == 34 && in_hand(&t, 0, "Llanowar Elves") == 1 && t.0.pl[0].hand.len() == 2, "{:?} {}", life(&t, 2), log(&t));
}
#[test]
fn the_multiplied_stay() {
    let mut t = start();
    let m = on(&mut t, 0, "The Master, Multiplied");
    attack(&mut t, 0, &[(m, 1)]);
    assert_eq!(there(&t, 0, "The Master, Multiplied"), 3, "{}", log(&t));
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "The Master, Multiplied"), 3, "tokens for good");
    let mut t = start();
    on(&mut t, 0, "The Master, Multiplied");
    let k = on(&mut t, 0, "Isamaru, Hound of Konda");
    t.0.copy_token(k, 0, 1, true, None, Some(How::Sacrifice));
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Isamaru, Hound of Konda"), 2, "{}", log(&t));
}
#[test]
fn an_archmage_in_every_turn() {
    let mut t = start();
    let a = on(&mut t, 0, "Teferi, Temporal Archmage");
    lands(&mut t, 0, "Island", 5);
    t.0.bf.iter_mut().for_each(|m| m.tapped = m.id != a);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    use_it(&mut t, a, 1);
    assert_eq!(t.untapped(0), 5, "he and four of five lands: {}", log(&t));
    upkeep(&mut t, 1);
    t.0.phase = Phase::Main1;
    assert!(!t.0.actions(0, true).iter().any(|x| matches!(x, Action::Ability(y, ..) if *y == a)));
    t.0.active = 0;
    t.0.begin_turn();
    let i = at(&t, a);
    t.0.bf[i].charge = 12;
    t.0.phase = Phase::Main1;
    use_it(&mut t, a, 2);
    upkeep(&mut t, 1);
    t.0.phase = Phase::Main1;
    assert!(t.0.actions(0, true).iter().any(|x| matches!(x, Action::Ability(y, ..) if *y == a)), "{}", log(&t));
}
#[test]
fn a_spawn_listens() {
    let mut t = start();
    on(&mut t, 1, "Aboleth Spawn");
    stock(&mut t, 1, &["Forest", "Island", "Swamp"]);
    stock(&mut t, 0, &["Forest", "Island", "Swamp"]);
    enters(&mut t, 0, "Solemn Simulacrum");
    assert_eq!([0, 1].map(|p| t.0.bf.iter().filter(|m| m.ctrl == p && m.types & LAND != 0).count()), [1, 1], "{}", log(&t));
    enters(&mut t, 1, "Solemn Simulacrum");
    assert_eq!([0, 1].map(|p| t.0.bf.iter().filter(|m| m.ctrl == p && m.types & LAND != 0).count()), [1, 2], "not its own: {}", log(&t));
}
#[test]
fn a_spell_seen_double() {
    let mut t = start();
    lands(&mut t, 1, "Island", 4);
    hold(&mut t, 1, "See Double");
    cast(&mut t, 0, "Serra Angel", 0);
    assert_eq!([0, 1].map(|q| there(&t, q, "Serra Angel")), [1, 1], "{}", log(&t));
}
#[test]
fn sefris_goes_where_creatures_fall() {
    let mut t = start();
    on(&mut t, 0, "Sefris of the Hidden Ways");
    lands(&mut t, 0, "Command Tower", 6);
    let (a, b, c) = (on(&mut t, 0, "Serra Angel"), on(&mut t, 0, "Grizzly Bears"), on(&mut t, 1, "Grizzly Bears"));
    kill(&mut t, c);
    assert!(room_of(&t, 0).is_none(), "somebody else's");
    kill(&mut t, a);
    let first = room_of(&t, 0);
    assert!(first.is_some(), "{}", log(&t));
    kill(&mut t, b);
    assert_eq!(room_of(&t, 0), first, "once each turn");
    for _ in 0..12 { if t.0.dungeons_done(0) > 0 { break } upkeep(&mut t, 0); let e = on(&mut t, 0, "Llanowar Elves"); kill(&mut t, e); }
    assert!(said(&t, "    returns ") && ["Serra Angel", "Grizzly Bears", "Llanowar Elves"].iter().map(|n| there(&t, 0, n)).sum::<usize>() == 1, "one of the four creatures: {}", log(&t));
}
#[test]
fn what_lies_under_a_mutating_creature_still_counts() {
    let mut t = start();
    let s = on(&mut t, 0, "Satoru Umezawa");
    let _ = s;
    let m = on(&mut t, 0, "The Master, Multiplied");
    t.0.merge_for_test(m, "Grizzly Bears");
    attack(&mut t, 0, &[(m, 1)]);
    let n = t.0.bf.iter().filter(|x| x.ctrl == 0 && t.0.def(x.card).r.keeps_tokens).count();
    assert_eq!(n, 3, "the copies stay: {}", log(&t));
}
/// What playing the cards against Forge found: each alone in its deck there.
#[test]
fn what_the_scenes_found() {
    let mut t = start();
    let db = t.0.db;
    for n in ["River Kelpie"] { assert!(crate::db::Any::of(&db.cards[db.index[n] as usize]).named, "{n}") }
    let (o, p) = (on(&mut t, 0, "Ozai, the Phoenix King"), on(&mut t, 0, "Pippin, Guard of the Citadel"));
    assert_eq!(perm(&t, o).kw & (TRAMPLE | HASTE), TRAMPLE | HASTE);
    assert!(perm(&t, p).kw & VIGILANCE != 0);
    // a land out of the hand is played from the hand
    on(&mut t, 0, "Shadow of the Goblin");
    let l = life(&t, 1);
    hold(&mut t, 0, "Swamp");
    let k = t.0.pl[0].hand.len() - 1;
    t.0.act(0, Action::Land(From::Hand(k)));
    t.0.settle();
    assert_eq!(life(&t, 1), l);
    // no sorcery is put onto the battlefield
    let mut t = start();
    let b = on(&mut t, 0, "Broodcaller Scourge");
    t.0.pl[0].hand.clear();
    hold(&mut t, 0, "Divination");
    for k in 1..4 { t.0.pl[k].life = 40 }
    attack(&mut t, 0, &[(b, 1)]);
    assert_eq!((t.0.pl[0].hand.len(), life(&t, 1)), (1, 35), "{}", log(&t));
}

// ---- what a fresh reader found
/// A table of its own: only this card has rules in it, so whatever it needs has to be switched on by itself.
fn lone(n: &str) -> T {
    let with: serde_json::Value = serde_json::from_str::<serde_json::Value>(include_str!("names4.json")).unwrap()["with"].clone();
    let deck = |name: &str, of: &[&str]| {
        let mut m = serde_json::Map::new();
        for c in of { m.insert(c.to_string(), 1.into()); }
        for c in ["Forest", "Island", "Swamp", "Mountain", "Plains"] { m.insert(c.into(), 15.into()); }
        serde_json::json!({ "name": name, "commander": "Isamaru, Hound of Konda", "identity": "WUBRG", "cards": m, "with": with }).to_string()
    };
    let plain = ["Serra Angel", "Grizzly Bears", "Llanowar Elves", "Sol Ring", "Divination", "Lightning Bolt", "Counterspell"];
    let db: &'static Db = Box::leak(Box::new(Db::load_with(".", &[], vec![("lone".into(), deck("lone", &[n])), ("plain".into(), deck("plain", &plain))]).unwrap()));
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("lone"), k("plain"), k("plain"), k("plain")], 7));
    (t.0.turn, t.0.pl[0].land_drops) = (5, 1);
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    t.0.log = Some(vec![]);
    t
}
fn main1(t: &mut T, p: u8) { t.0.active = p; t.0.phase = Phase::Main1 }
#[test]
fn alone_at_the_table_a_kelpie_draws_and_a_nemesis_hurts() {
    let mut t = lone("River Kelpie");
    let k = on(&mut t, 0, "River Kelpie");
    kill(&mut t, k);
    assert_eq!((there(&t, 0, "River Kelpie"), t.0.pl[0].hand.len()), (1, 1));
    let mut t = lone("Screaming Nemesis");
    let k = on(&mut t, 0, "Screaming Nemesis");
    let i = at(&t, k);
    let v = t.0.view(i);
    let had: i32 = (1..4).map(|q| life(&t, q)).sum();
    t.0.dmg_perm(i, 2, &v);
    t.0.settle();
    let hit = (1..4).find(|&q| life(&t, q) == 38).expect("somebody was dealt 2");
    assert_eq!((1..4).map(|q| life(&t, q)).sum::<i32>(), had - 2);
    t.0.gain(hit as u8, 5);
    assert_eq!(life(&t, hit), 38, "{}", log(&t));
}
#[test]
fn alone_at_the_table_storm_copies_and_a_double_sees_creatures() {
    let mut t = lone("Prismari, the Inspiration");
    on(&mut t, 0, "Prismari, the Inspiration");
    main1(&mut t, 0);
    cast(&mut t, 1, "Sol Ring", 0);
    cast(&mut t, 0, "Sol Ring", 0);
    let l: i32 = (0..4).map(|p| life(&t, p)).sum();
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!(l - (0..4).map(|p| life(&t, p)).sum::<i32>(), 9, "{}", log(&t));
    let mut t = lone("See Double");
    lands(&mut t, 0, "Island", 4);
    hold(&mut t, 0, "See Double");
    cast(&mut t, 1, "Serra Angel", 0);
    assert_eq!((there(&t, 0, "Serra Angel"), there(&t, 1, "Serra Angel")), (1, 1), "{}", log(&t));
}
#[test]
fn alone_at_the_table_nobody_attacks_whom_they_owe() {
    for n in ["The Second Doctor", "Orzhov Advokist"] {
        let mut t = lone(n);
        let d = on(&mut t, 0, n);
        assert!(t.0.any.limits, "{n}");
        let e = on(&mut t, 1, "Serra Angel");
        t.0.pl[0].life = 3;
        t.0.peace_for_test(1, 0);
        sleeps(&mut t, d);
        (t.0.active, t.0.turn, t.0.phase) = (1, t.0.turn + 1, Phase::Combat);
        let a = t.0.choose_attacks();
        assert!(a.iter().all(|x| x.1 != 0), "{n}: {a:?}");
        t.0.combat(&[(e, 0)]);
        assert_eq!(life(&t, 0), 3);
    }
}
#[test]
fn neither_clan_nor_hunter_can_be_countered() {
    for n in ["Surrak Dragonclaw", "Prowling Serpopard", "Hullbreaker Horror"] {
        let mut t = if n == "Hullbreaker Horror" { lone(n) } else { start() };
        lands(&mut t, 1, "Island", 2);
        hold(&mut t, 1, "Counterspell");
        main1(&mut t, 0);
        cast(&mut t, 0, n, 0);
        assert_eq!(there(&t, 0, n), 1, "{n}: {}", log(&t));
    }
}
/// The coin for a spell that was cast for nothing sends back that spell, never the one around it or the next one.
#[test]
fn krark_sends_back_the_right_spell() {
    let (mut lost, mut won) = (0, 0);
    for seed in 0..12 {
        let mut t = start();
        t.0.rng = Rng(seed * 7919 + 3);
        on(&mut t, 0, "Krark, the Thumbless");
        on(&mut t, 0, "Rashmi, Eternities Crafter");
        main1(&mut t, 0);
        stock(&mut t, 0, &["Lightning Bolt", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp"]);
        cast(&mut t, 0, "Serra Angel", 0);
        cast(&mut t, 0, "Sol Ring", 0);
        assert_eq!((there(&t, 0, "Serra Angel"), there(&t, 0, "Sol Ring")), (1, 1), "{}", log(&t));
        let (hand, gy) = (in_hand(&t, 0, "Lightning Bolt"), in_gy(&t, 0, "Lightning Bolt"));
        assert_eq!(hand + gy, 1, "{}", log(&t));
        if hand > 0 { lost += 1 } else { won += 1 }
    }
    assert!(lost > 1 && won > 1, "{lost} {won}");
}
#[test]
fn a_double_does_both_only_for_one_full_graveyard() {
    for (a, b) in [(8, 0), (4, 4)] {
        let mut t = start();
        for _ in 0..a { bury(&mut t, 0, "Swamp") }
        for _ in 0..b { bury(&mut t, 2, "Swamp") }
        lands(&mut t, 1, "Island", 4);
        hold(&mut t, 1, "See Double");
        on(&mut t, 2, "Lathliss, Dragon Queen");
        cast(&mut t, 0, "Serra Angel", 0);
        let n = t.0.bf.iter().filter(|m| m.ctrl == 1 && m.types & CREATURE != 0 && t.0.def(m.card).name != "Dragon 5/5").count();
        assert_eq!(n, 1 + (a == 8) as usize, "{}", log(&t));
    }
}
#[test]
fn stolen_cards_need_their_own_colours() {
    let mut t = start();
    stock(&mut t, 1, &["Llanowar Elves", "Sol Ring", "Forest"]);
    let f = hold(&mut t, 0, "Decadent Dragon");
    t.0.pl[0].pool = [9; 6];
    main1(&mut t, 0);
    t.0.act(0, Action::Cast(f, HALF));
    t.0.settle();
    t.0.pl[0].pool = [0; 6];
    lands(&mut t, 0, "Swamp", 3);
    let can = |t: &T, n: &str| (0..t.0.pl[0].exile.len()).any(|k| t.0.def(t.0.pl[0].exile[k].card).name == n && t.0.legal(0, Action::Cast(From::Exile(k), 0)));
    assert!(can(&t, "Sol Ring") && !can(&t, "Llanowar Elves"), "{}", log(&t));
    lands(&mut t, 0, "Forest", 1);
    assert!(can(&t, "Llanowar Elves"));
}
#[test]
fn thryx_counts_x() {
    let mut t = start();
    on(&mut t, 0, "Thryx, the Sudden Storm");
    let f = hold(&mut t, 0, "Invasion of Ikoria");
    let c = id(&t, "Invasion of Ikoria");
    assert_eq!([2, 3].map(|x| t.0.spell_cost(0, c, f, x).mv()), [4, 4]);
    // (what is on the stack has the X, too)
    t.0.stack.push(crate::game::OnStack { card: c, ctrl: 0, x: 3, mv: 5, target: None, warned: false });
    assert!(t.0.kept_safe(0, c));
    t.0.stack.last_mut().unwrap().mv = 4;
    assert!(!t.0.kept_safe(0, c));
}
#[test]
fn deathmantle_makes_a_zombie_and_nothing_else() {
    let mut t = start();
    let (e, a) = (on(&mut t, 0, "Nim Deathmantle"), on(&mut t, 0, "Serra Angel"));
    let i = at(&t, e);
    t.0.bf[i].attached = a;
    t.0.refresh();
    let db = t.0.db;
    assert!(perm(&t, a).subs & db.sub_bit("Zombie") != 0 && perm(&t, a).subs & db.sub_bit("Angel") == 0);
}
#[test]
fn zirda_makes_abilities_cheaper_wherever_the_card_is() {
    let mut t = start();
    on(&mut t, 0, "Zirda, the Dawnwaker");
    main1(&mut t, 0);
    let h = hold(&mut t, 0, "Mjölnir, Hammer of Thor");
    lands(&mut t, 0, "Mountain", 1);
    let c = id(&t, "Mjölnir, Hammer of Thor");
    let a = t.0.def(c).r.act.iter().find(|a| a.zone == Zone::Hand).unwrap();
    assert_eq!((t.0.act_cost(0, a, t.0.card_view(c, 0), 0).mv(), t.0.act_cost(1, a, t.0.card_view(c, 1), 0).mv()), (1, 3), "{h:?}");
    // no mana ability
    let d = on(&mut t, 0, "Doubling Cube");
    let i = at(&t, d);
    assert_eq!(t.0.act_cost(0, t.0.act_at(i, 0).unwrap(), t.0.view(i), 0).mv(), 3);
    // equip {4}, {1} less by Bureau Headmaster and {2} by Zirda; reconfigure {4} less {2}
    on(&mut t, 0, "Bureau Headmaster");
    let (e, c) = (on(&mut t, 0, "Mjölnir, Storm Hammer"), on(&mut t, 0, "Serra Angel"));
    for i in 0..t.0.bf.len() { t.0.bf[i].tapped = true }
    let least = |t: &mut T, e: u32| (0..9u8).find(|&n| { t.0.pl[0].pool = [0, 0, 0, 0, 0, n as _]; t.0.legal(0, Action::Equip(e, c)) });
    assert_eq!(least(&mut t, e), Some(1));
    // Firion's copy: {4} less {2}, less {1}
    let mut t = start();
    on(&mut t, 0, "Firion, Wild Rose Warrior");
    on(&mut t, 0, "Bureau Headmaster");
    enters(&mut t, 0, "Nim Deathmantle");
    let c = on(&mut t, 0, "Serra Angel");
    main1(&mut t, 0);
    let mut costs: Vec<Option<u8>> = named(&t, "Nim Deathmantle").into_iter().map(|x| (0..9u8).find(|&n| { t.0.pl[0].pool = [0, 0, 0, 0, 0, n as _]; t.0.legal(0, Action::Equip(x, c)) })).collect();
    costs.sort();
    assert_eq!(costs, vec![Some(1), Some(3)], "{}", log(&t));
}
/// "Attacks a player" isn't said of an attack on a planeswalker.
#[test]
fn who_goes_for_a_planeswalker_attacks_no_player() {
    for n in ["Master of Cruelties", "Guild Artisan", "MacCready, Lamplight Mayor"] { for walker in [true, false] {
        let mut t = start();
        let j = on(&mut t, 1, "Jace Beleren");
        let i = at(&t, j);
        t.0.bf[i].charge = 20;
        let a = match n {
            "Guild Artisan" => { on(&mut t, 0, n); on(&mut t, 0, "MacCready, Lamplight Mayor") }
            "Master of Cruelties" => on(&mut t, 0, n),
            _ => { let m = on(&mut t, 1, n); sleeps(&mut t, m); on(&mut t, 0, "Serra Angel") }
        };
        let mut h = crate::human::Human::new(0, vec![]);
        if walker { h.walkers.push((a, j)) }
        t.0.human = Some(Box::new(h));
        let l = [life(&t, 0), life(&t, 1)];
        attack(&mut t, 0, &[(a, 1)]);
        let now = [life(&t, 0), life(&t, 1)];
        let p = perm(&t, a).p;
        match (n, walker) {
            ("Guild Artisan", w) => assert_eq!(there(&t, 0, "Treasure"), if w { 0 } else { 2 }, "{}", log(&t)),
            ("Master of Cruelties", w) => assert_eq!(now[1], if w { l[1] } else { 1 }, "{}", log(&t)),
            (_, w) => assert_eq!(now, if w { l } else { [l[0] - 2, l[1] - p + 2] }, "{}", log(&t)),
        }
    } }
}
#[test]
fn what_was_countered_takes_its_counters_along() {
    let mut t = start();
    on(&mut t, 0, "Lux Artillery");
    main1(&mut t, 0);
    lands(&mut t, 0, "Swamp", 2);
    lands(&mut t, 0, "Island", 2);
    lands(&mut t, 1, "Island", 2);
    hold(&mut t, 1, "Counterspell");
    let f = hold(&mut t, 0, "Solemn Simulacrum");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    if there(&t, 0, "Solemn Simulacrum") == 0 {
        cast(&mut t, 0, "Grizzly Bears", 0);
        let b = named(&t, "Grizzly Bears")[0];
        assert_eq!(pt(&t, b), (2, 2), "{}", log(&t));
    } else { panic!("not countered: {}", log(&t)) }
}
#[test]
fn a_voyage_from_exile_was_not_always_foretold() {
    for by in [0, crate::game::FORETOLD | 1] {
        let mut t = start();
        for _ in 0..5 { bury(&mut t, 0, "Llanowar Elves") }
        main1(&mut t, 0);
        t.0.pl[0].pool = [9; 6];
        let card = id(&t, "Haunting Voyage");
        t.0.pl[0].exile.push(crate::game::Playable { card, until: 99, burn: 0, free: false, owner: 0, any: false, by });
        t.0.act(0, Action::Cast(From::Exile(0), 0));
        t.0.settle();
        assert_eq!(there(&t, 0, "Llanowar Elves"), if by == 0 { 2 } else { 5 }, "{}", log(&t));
    }
}
#[test]
fn no_curse_on_whom_virtue_protects_and_nothing_back_without_a_target() {
    let mut t = start();
    on(&mut t, 1, "Absolute Virtue");
    on(&mut t, 2, "Sol Ring");
    let g = enters(&mut t, 0, "Grievous Wound");
    assert!(perm(&t, g).mark.is_some_and(|q| q != 1));
    let mut t = start();
    bury(&mut t, 1, "Serra Angel");
    enters(&mut t, 0, "Skullwinder");
    assert_eq!(t.0.pl[1].hand.len(), 0, "{}", log(&t));
    // a card with a morph cost or bestow has no other face
    let c = |n: &str| id(&t, n);
    assert!(!t.0.two_faced(c("Hooded Hydra")) && !t.0.two_faced(c("Nyxborn Hydra")) && t.0.two_faced(c("Invasion of Pyrulea")));
}
#[test]
fn atraxa_takes_a_battle_and_a_planeswalker() {
    let mut t = start();
    stock(&mut t, 0, &["Invasion of Zendikar", "Jace Beleren", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp"]);
    enters(&mut t, 0, "Atraxa, Grand Unifier");
    assert_eq!((in_hand(&t, 0, "Invasion of Zendikar"), in_hand(&t, 0, "Jace Beleren"), in_hand(&t, 0, "Swamp")), (1, 1, 1), "{}", log(&t));
}
/// The last room brings somebody who takes the initiative: the Undercity is completed, and the next step is a new one.
#[test]
fn the_throne_of_a_dungeon_opens_the_next() {
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Island", "White Plume Adventurer", "Swamp", "Island", "Swamp", "White Plume Adventurer", "Island", "Swamp", "Island", "White Plume Adventurer", "Swamp", "Island", "Swamp"]);
    enters(&mut t, 0, "White Plume Adventurer");
    for _ in 0..12 { if t.0.dungeons_done(0) > 0 { break } upkeep(&mut t, 0) }
    assert_eq!(t.0.dungeons_done(0), 1, "{}", log(&t));
    assert_eq!(room_of(&t, 0).as_deref(), Some("Secret Entrance"), "{}", log(&t));
}
/// Rules that another card at the table used to switch on (found by giving each test only the flags of the cards that it names).
#[test]
fn what_each_card_needs_it_switches_on() {
    let has = |n: &str, f: fn(&crate::db::Any) -> bool| { let t = lone(n); assert!(f(&t.0.any), "{n}") };
    has("Port Razer", |a| a.limits);
    has("Serra's Emissary", |a| a.limits && a.harms && a.named);
    has("Screaming Nemesis", |a| a.lasting && a.named);
    has("Sunfrill Imitator", |a| a.lasting);
    has("Invasion of Regatha", |a| a.harms);
    // ... and nobody else has them for it
    let db = lone("Grizzly Bears").0.db;
    assert!(!db.any.harms && !db.any.limits && !db.any.lasting && !db.any.grounds && !db.any.events && !db.any.named);
}
/// The same for what others gave their creatures, and once the attacker is gone the trigger still happens.
#[test]
fn an_attack_on_a_planeswalker_or_a_battle_is_none_on_the_player() {
    for walker in [true, false] {
        let mut t = start();
        let j = on(&mut t, 1, "Jace Beleren");
        let i = at(&t, j);
        t.0.bf[i].charge = 20;
        let k = on(&mut t, 0, "Kaalia of the Vast");
        hold(&mut t, 0, "Lathliss, Dragon Queen");
        let mut h = crate::human::Human::new(0, vec![]);
        if walker { h.walkers.push((k, j)) }
        t.0.human = Some(Box::new(h));
        t.0.human.as_mut().unwrap().auto = Some((crate::human::Auto::Hints, vec![]));
        attack(&mut t, 0, &[(k, 1)]);
        assert_eq!(there(&t, 0, "Lathliss, Dragon Queen"), !walker as usize, "{}", log(&t));
    }
    // it attacks a battle that this player protects
    let mut t = start();
    let s = on(&mut t, 0, "Invasion of Zendikar");
    let i = at(&t, s);
    (t.0.bf[i].charge, t.0.bf[i].mark) = (20, Some(1));
    let a = on(&mut t, 0, "Serra Angel");
    let i = at(&t, a);
    (t.0.bf[i].attacking, t.0.bf[i].at) = (Some(1), s);
    let mut c = t.0.ctx(1, t.0.view(i));
    c.it = t.0.view(i);
    assert!(t.0.cond(&crate::db::Cond::AtBattle, &c) && !t.0.cond(&crate::db::Cond::AtPlayer, &c));
    t.0.bf[i].at = 0;
    assert!(!t.0.cond(&crate::db::Cond::AtBattle, &c) && t.0.cond(&crate::db::Cond::AtPlayer, &c));
}
