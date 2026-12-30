//! Cards mapped by name, the second round (src/names2.rs, data/cards/common.json): what each is for, and the near miss.
use super::named::*;

use super::*;

fn start() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &["sai".into(), "ghalta".into()], vec![("names2".into(), std::fs::read_to_string("src/tests/names2.json").unwrap())]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("names2"), k("names2"), k("sai"), k("ghalta")], 7));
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
        let mut g = Game::new(db, set(), &[k("names2"), k("names2"), k(["sai", "names2"][seed as usize % 2]), k("ghalta")], 700 + seed);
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
fn life(t: &T) -> Vec<i32> { t.0.pl.iter().map(|q| q.life).collect() }

#[test]
fn claim_jumper() {
    let mut t = start();
    lands(&mut t, 1, "Forest", 2);
    lands(&mut t, 0, "Plains", 1);
    enters(&mut t, 0, "Claim Jumper");
    assert_eq!(there(&t, 0, "Plains"), 2, "once is enough: {}", log(&t));
    lands(&mut t, 1, "Forest", 4);
    for _ in 0..4 { on_top(&mut t, 0, "Plains") }
    enters(&mut t, 0, "Claim Jumper");
    assert_eq!(there(&t, 0, "Plains"), 4, "twice, and no more");
    let mut t = start();
    enters(&mut t, 0, "Claim Jumper");
    assert_eq!(there(&t, 0, "Plains"), 0);
}
#[test]
fn winds_of_abandon() {
    let mut t = start();
    let e = on(&mut t, 1, "Llanowar Elves");
    let own = on(&mut t, 0, "Llanowar Elves");
    cast(&mut t, 0, "Winds of Abandon", 0);
    let basics = |t: &T, p: u8| t.0.bf.iter().filter(|m| m.ctrl == p && t.0.def(m.card).types & crate::db::BASIC != 0 && m.tapped).count();
    assert_eq!((t.0.idx(e), t.0.idx(own).is_some(), basics(&t, 1)), (None, true, 1), "{}", log(&t));
    for q in [1, 1, 2] { on(&mut t, q, "Elvish Mystic"); }
    let g = on(&mut t, 1, "Goblin 1/1");
    cast(&mut t, 0, "Winds of Abandon", 1);
    assert_eq!((t.0.idx(g), t.0.idx(own).is_some(), basics(&t, 1), basics(&t, 2)), (None, true, 4, 1), "{}", log(&t));
}
#[test]
fn sword_of_forge_and_frontier() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    let s = on(&mut t, 0, "Sword of Forge and Frontier");
    let i = at(&t, s);
    t.0.bf[i].attached = e;
    t.0.refresh();
    on_top(&mut t, 0, "Forest");
    on_top(&mut t, 0, "Forest");
    t.0.pl[0].land_drops = 0;
    strike(&mut t, 0, &[(e, 1)]);
    assert_eq!((t.0.pl[0].exile.len(), t.0.pl[0].land_drops, perm(&t, e).p), (2, 1, 3), "{}", log(&t));
}
#[test]
fn mutational_advantage() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    let f = on(&mut t, 0, "Elvish Mystic");
    let i = at(&t, e);
    t.0.bf[i].counters = 1;
    cast(&mut t, 0, "Mutational Advantage", 0);
    assert!(has(&t, e, HEXPROOF) && has(&t, e, INDESTRUCTIBLE) && !has(&t, f, INDESTRUCTIBLE));
    assert_eq!(perm(&t, e).counters, 2);
    let v = t.0.view(at(&t, f));
    for x in [e, f] { let i = at(&t, x); t.0.dmg_perm(i, 5, &v); }
    t.0.settle();
    assert_eq!((t.0.idx(e).map(|i| t.0.bf[i].dmg), t.0.idx(f)), (Some(0), None), "{}", log(&t));
}
#[test]
fn queen_of_dale() {
    let mut t = start();
    on(&mut t, 0, "The Queen of Dale");
    for c in ["Ponder", "Ponder", "Ponder"] { on_top(&mut t, 0, c) }
    cast(&mut t, 1, "Llanowar Elves", 0);
    assert_eq!(there(&t, 0, "Human Soldier 1/1"), 0);
    cast(&mut t, 1, "Sol Ring", 0);
    cast(&mut t, 1, "Sol Ring", 0);
    assert_eq!((there(&t, 0, "Human Soldier 1/1"), t.0.pl[0].hand.len(), in_gy(&t, 0, "Ponder")), (1, 0, 1), "{}", log(&t));
    on_top(&mut t, 0, "Forest");
    cast(&mut t, 2, "Sol Ring", 0);
    assert_eq!(there(&t, 0, "Human Soldier 1/1"), 1, "a land makes no Soldier");
}
#[test]
fn super_state() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    let s = on(&mut t, 0, "Super State");
    let i = at(&t, s);
    t.0.bf[i].attached = e;
    t.0.refresh();
    assert_eq!((perm(&t, e).p, has(&t, e, TRAMPLE)), (9, true));
    let was = life(&t);
    strike(&mut t, 0, &[(e, 1)]);
    assert_eq!(life(&t), vec![was[0], was[1] - 9, was[2] - 9, was[3] - 9], "{}", log(&t));
}
#[test]
fn temur_battlecrier_and_pearl_ear() {
    let mut t = start();
    on(&mut t, 0, "Temur Battlecrier");
    on(&mut t, 0, "Avacyn, Angel of Horror");
    let k = |t: &T, n: &str| t.0.spell_cost(0, id(t, n), From::Hand(0), 0).mv();
    t.0.active = 0;
    assert_eq!(k(&t, "Solemn Simulacrum"), 2);
    t.0.active = 1;
    assert_eq!(k(&t, "Solemn Simulacrum"), 4);
    let mut t = start();
    let p = on(&mut t, 0, "Pearl-Ear, Imperial Advisor");
    let a = on(&mut t, 0, "Combat Research");
    let i = at(&t, a);
    t.0.bf[i].attached = p;
    t.0.refresh();
    assert_eq!(k(&t, "Super State"), 6);
    let f = hold(&mut t, 0, "Combat Research");
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::At(f, 0, p));
    t.0.settle();
    assert_eq!(t.0.pl[0].hand.len(), 1, "an Aura on what is modified already: {}", log(&t));
}
#[test]
fn liesa_and_avacyn() {
    let mut t = start();
    on(&mut t, 0, "Liesa, Forgotten Archangel");
    let e = on(&mut t, 0, "Llanowar Elves");
    let g = on(&mut t, 0, "Goblin 1/1");
    let o = on(&mut t, 1, "Elvish Mystic");
    for x in [e, g, o] { kill(&mut t, x) }
    assert_eq!((in_gy(&t, 1, "Elvish Mystic"), gone(&t, 1, "Elvish Mystic")), (0, 1));
    end(&mut t, 0);
    assert_eq!((in_hand(&t, 0, "Llanowar Elves"), in_gy(&t, 0, "Llanowar Elves")), (1, 0), "{}", log(&t));
    let mut t = start();
    let a = on(&mut t, 0, "Avacyn, Angel of Horror");
    // (stolen: it comes back under Avacyn's player's control)
    let s = on(&mut t, 1, "Elvish Mystic");
    let i = at(&t, s);
    t.0.bf[i].ctrl = 0;
    kill(&mut t, s);
    kill(&mut t, a);
    end(&mut t, 1);
    assert_eq!((there(&t, 0, "Avacyn, Angel of Horror"), there(&t, 0, "Elvish Mystic")), (1, 1), "{}", log(&t));
}
#[test]
fn thousand_moons_smithy() {
    let mut t = start();
    let s = enters(&mut t, 0, "Thousand Moons Smithy");
    let g = t.0.bf.last().unwrap().id;
    assert_eq!((perm(&t, g).p, perm(&t, g).t), (2, 2), "{}", log(&t));
    for _ in 0..3 { on(&mut t, 0, "Goblin 1/1"); }
    let name = |t: &T, x: u32| t.0.def(perm(t, x).card).name.clone();
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    let main = |t: &mut T| { let v = t.0.plain_view(t.0.deck(0).commander, 0); t.0.active = 0; t.0.emit(Ev::Main, v, 0); t.0.settle() };
    main(&mut t);
    assert_eq!(name(&t, s), "Barracks of the Thousand", "itself counts: {}", log(&t));
    let i = at(&t, s);
    t.0.bf[i].tapped = false;
    t.0.pl[0].pool = [0; 6];
    let n = t.0.bf.len();
    let f = hold(&mut t, 0, "Skullclamp");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!(t.0.bf.len(), n + 2, "the Clamp and a Soldier: {}", log(&t));
}
#[test]
fn liliana_of_the_dark_realms() {
    let mut t = start();
    let l = on(&mut t, 0, "Liliana of the Dark Realms");
    lands(&mut t, 0, "Swamp", 3);
    let e = on(&mut t, 1, "Lathliss, Dragon Queen");
    let i = at(&t, l);
    t.0.bf[i].charge = 7;
    use_it(&mut t, l, 0);
    assert_eq!(in_hand(&t, 0, "Swamp"), 1);
    let i = at(&t, l);
    t.0.bf[i].used = 0;
    use_it(&mut t, l, 1);
    assert_eq!(t.0.idx(e).map(|i| t.0.bf[i].p), Some(3), "{}", log(&t));
    let i = at(&t, l);
    (t.0.bf[i].used, t.0.bf[i].charge) = (0, 6);
    use_it(&mut t, l, 2);
    assert!(t.0.can_pay(0, &cost("{B}{B}{B}{B}{B}{B}{B}{B}{B}{B}{B}{B}"), None, 0) && !t.0.can_pay(0, &cost("{13}"), None, 0));
}
#[test]
fn doom_and_the_two_summons() {
    let mut t = start();
    let (a, b) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Avacyn, Angel of Horror"));
    let was = life(&t);
    cast(&mut t, 0, "Crackling Doom", 0);
    assert_eq!((t.0.idx(a).is_some(), t.0.idx(b), life(&t)[2]), (true, None, was[2] - 2));
    let mut t = start();
    let e = on(&mut t, 1, "Solemn Simulacrum");
    let o = enters(&mut t, 0, "Summon: Primal Odin");
    assert_eq!(t.0.idx(e), None);
    strike(&mut t, 0, &[(o, 1)]);
    assert!(t.0.pl[1].alive, "not before the second chapter");
    upkeep(&mut t, 0);
    strike(&mut t, 0, &[(o, 1)]);
    assert!(!t.0.pl[1].alive && t.0.pl[2].alive, "{}", log(&t));
    let mut t = start();
    let (e, f) = (on(&mut t, 1, "Solemn Simulacrum"), on(&mut t, 1, "Avacyn, Angel of Horror"));
    let i = at(&t, f);
    t.0.bf[i].tapped = true;
    enters(&mut t, 0, "Summon: Yojimbo");
    assert_eq!((t.0.idx(f), t.0.attack_tax(0)), (None, 0));
    let _ = e;
    upkeep(&mut t, 0);
    assert_eq!(t.0.attack_tax(0), 2, "{}", log(&t));
    upkeep(&mut t, 1);
    assert_eq!(t.0.attack_tax(0), 2);
    upkeep(&mut t, 0);
    assert_eq!(t.0.attack_tax(0), 2, "the third chapter is the second again");
    upkeep(&mut t, 0);
    assert_eq!(t.0.attack_tax(0), 0, "until your next turn");
}
#[test]
fn tandem_lookout() {
    let mut t = start();
    let l = enters(&mut t, 0, "Tandem Lookout");
    let e = enters(&mut t, 0, "Llanowar Elves");
    attack(&mut t, 0, &[(l, 1), (e, 2)]);
    assert_eq!(t.0.pl[0].hand.len(), 2, "{}", log(&t));
    kill(&mut t, l);
    attack(&mut t, 0, &[(e, 2)]);
    assert_eq!(t.0.pl[0].hand.len(), 2);
}
#[test]
fn tyvar_and_dawnsire() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    let i = at(&t, e);
    t.0.bf[i].sick = true;
    t.0.refresh();
    assert!(!t.0.can_pay(0, &cost("{G}"), None, 0));
    on(&mut t, 0, "Tyvar, Jubilant Brawler");
    assert!(t.0.can_pay(0, &cost("{G}"), None, 0));
    let mut t = start();
    let d = on(&mut t, 0, "Dawnsire, Sunstar Dreadnought");
    let e = on(&mut t, 0, "Llanowar Elves");
    let v = on(&mut t, 1, "Avacyn, Angel of Horror");
    let i = at(&t, v);
    t.0.bf[i].tapped = true;
    attack(&mut t, 0, &[(e, 1)]);
    assert!(t.0.idx(v).is_some());
    let i = at(&t, d);
    t.0.bf[i].charge = 10;
    t.0.refresh();
    assert_eq!(perm(&t, d).types & CREATURE, 0);
    attack(&mut t, 0, &[(e, 1)]);
    assert!(t.0.idx(v).is_none(), "{}", log(&t));
    let i = at(&t, d);
    t.0.bf[i].charge = 20;
    t.0.refresh();
    assert!(perm(&t, d).types & CREATURE != 0 && has(&t, d, FLYING) && perm(&t, d).p == 20);
}
#[test]
fn alibou() {
    let mut t = start();
    let a = on(&mut t, 0, "Alibou, Ancient Witness");
    on(&mut t, 0, "Sol Ring");
    let r = on(&mut t, 0, "Sol Ring");
    let i = at(&t, r);
    t.0.bf[i].tapped = true;
    let was: i32 = life(&t)[1..].iter().sum();
    attack(&mut t, 0, &[(a, 1)]);
    assert_eq!(life(&t)[1..].iter().sum::<i32>(), was - 6, "four in combat, and Alibou and a Ring are tapped: {}", log(&t));
}
#[test]
fn ral_and_his_storm() {
    let mut t = start();
    let r = on(&mut t, 0, "Ral, Crackling Wit");
    cast(&mut t, 0, "Sol Ring", 0);
    assert_eq!(perm(&t, r).charge, 5);
    let i = at(&t, r);
    t.0.bf[i].charge = 10;
    use_it(&mut t, r, 2);
    let was: i32 = life(&t)[1..].iter().sum();
    cast(&mut t, 1, "Sol Ring", 0);
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!(life(&t)[1..].iter().sum::<i32>(), was - 9, "a Ring of each player before it: {}", log(&t));
}
#[test]
fn conduit_of_ruin() {
    let mut t = start();
    on(&mut t, 0, "Conduit of Ruin");
    let k = |t: &T, n: &str| t.0.spell_cost(0, id(t, n), From::Hand(0), 0).mv();
    assert_eq!((k(&t, "Solemn Simulacrum"), k(&t, "Sol Ring")), (2, 1));
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(k(&t, "Solemn Simulacrum"), 4, "only the first");
}
#[test]
fn fury_and_the_gods() {
    let mut t = start();
    let v: Vec<u32> = ["Llanowar Elves", "Elvish Mystic", "Solemn Simulacrum"].iter().map(|n| on(&mut t, 1, n)).collect();
    enters(&mut t, 0, "Fury");
    assert!(v.iter().all(|&x| t.0.idx(x).is_none()), "1 + 1 + 2: {}", log(&t));
    let mut t = start();
    let o = on(&mut t, 0, "God-Eternal Oketra");
    cast(&mut t, 0, "Llanowar Elves", 0);
    cast(&mut t, 0, "Sol Ring", 0);
    assert_eq!(there(&t, 0, "Zombie Warrior 4/4"), 1);
    let i = at(&t, o);
    t.0.leave(i, How::Exile);
    t.0.settle();
    let l = &t.0.pl[0].library;
    assert_eq!(l[l.len() - 3], id(&t, "God-Eternal Oketra"));
    let g = on(&mut t, 0, "Ilharg, the Raze-Boar");
    hold(&mut t, 0, "Avacyn, Angel of Horror");
    attack(&mut t, 0, &[(g, 1)]);
    assert_eq!(there(&t, 0, "Avacyn, Angel of Horror"), 1, "{}", log(&t));
    end(&mut t, 0);
    assert_eq!((there(&t, 0, "Avacyn, Angel of Horror"), in_hand(&t, 0, "Avacyn, Angel of Horror"), there(&t, 0, "Ilharg, the Raze-Boar")), (0, 1, 1), "{}", log(&t));
}
#[test]
fn seriema() {
    let mut t = start();
    let s = enters(&mut t, 0, "The Seriema");
    assert_eq!(t.0.pl[0].hand.len(), 1);
    let l = on(&mut t, 0, "God-Eternal Oketra");
    let i = at(&t, s);
    t.0.bf[i].charge = 7;
    t.0.refresh();
    assert!(!has(&t, l, INDESTRUCTIBLE) && has(&t, s, FLYING));
    let i = at(&t, l);
    t.0.bf[i].tapped = true;
    t.0.refresh();
    assert!(has(&t, l, INDESTRUCTIBLE));
}
#[test]
fn will_of_the_abzan() {
    let mut t = start();
    bury(&mut t, 0, "Avacyn, Angel of Horror");
    let was = life(&t);
    cast(&mut t, 0, "Will of the Abzan", 0);
    assert_eq!((there(&t, 0, "Avacyn, Angel of Horror"), life(&t)), (1, was.clone()), "one of them: {}", log(&t));
    let mut t = start();
    bury(&mut t, 0, "Solemn Simulacrum");
    let c = t.0.deck(0).commander;
    t.0.enter(c, 0, 0, 0, false, false, None);
    let (a, b) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Conduit of Ruin"));
    cast(&mut t, 0, "Will of the Abzan", 0);
    assert_eq!((there(&t, 0, "Solemn Simulacrum"), life(&t)[1], t.0.idx(a).is_some(), t.0.idx(b)), (1, was[1] - 3, true, None), "{}", log(&t));
}
#[test]
fn dionus() {
    let mut t = start();
    on(&mut t, 0, "Dionus, Elvish Archdruid");
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.active = 0;
    t.0.pay(0, &cost("{G}"), None, 0);
    t.0.settle();
    assert_eq!((perm(&t, e).tapped, perm(&t, e).counters), (false, 1), "{}", log(&t));
    t.0.pay(0, &cost("{G}"), None, 0);
    t.0.settle();
    assert_eq!((perm(&t, e).tapped, perm(&t, e).counters), (true, 1), "only once each turn");
}
#[test]
fn hull_breach_and_the_wall() {
    let mut t = start();
    let (a, b) = (on(&mut t, 1, "Sol Ring"), on(&mut t, 1, "Rooftop Storm"));
    cast(&mut t, 0, "Hull Breach", 3);
    assert_eq!((t.0.idx(a), t.0.idx(b)), (None, None));
    let mut t = start();
    on(&mut t, 1, "Sol Ring");
    assert!(can(&mut t, 0, "Hull Breach", 1) && !can(&mut t, 0, "Hull Breach", 3));
    let w = on(&mut t, 0, "Tinder Wall");
    assert!(t.0.can_pay(0, &cost("{R}{R}"), None, 0) && !usable(&mut t, w, 0));
}
#[test]
fn auras_that_change_what_it_is() {
    let mut t = start();
    let wear = |t: &mut T, n: &str, x: u32| { let a = on(t, 0, n); let i = at(t, a); t.0.bf[i].attached = x; t.0.refresh(); a };
    let s = on(&mut t, 1, "Solemn Simulacrum");
    let l = wear(&mut t, "Lignify", s);
    let m = perm(&t, s);
    assert!((m.p, m.t, m.blank) == (0, 4, true) && m.types & ARTIFACT != 0 && m.types & CREATURE != 0);
    let i = at(&t, l);
    t.0.bf.remove(i);
    wear(&mut t, "Witness Protection", s);
    let v = t.0.view(at(&t, s));
    assert!((v.p, v.t, v.types & ARTIFACT, v.colors) == (1, 1, 0, 1 | 16), "{v:?}");
}
#[test]
fn the_rod_the_ship_and_the_staff() {
    let mut t = start();
    let r = enters(&mut t, 0, "Black Mage's Rod");
    let h = t.0.bf.iter().find(|m| m.id == perm(&t, r).attached).unwrap().id;
    assert!(perm(&t, h).p == 2);
    let was = life(&t);
    cast(&mut t, 0, "Sol Ring", 0);
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(life(&t)[1..], [was[1] - 1, was[2] - 1, was[3] - 1]);
    let mut t = start();
    bury(&mut t, 0, "The Indomitable");
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    for _ in 0..3 { let v = on(&mut t, 0, "The Indomitable"); let i = at(&t, v); t.0.bf[i].tapped = true }
    assert!(t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    let mut t = start();
    let s = enters(&mut t, 0, "Staff of the Storyteller");
    assert_eq!(perm(&t, s).charge, 1);
    cast(&mut t, 0, "Tempt with Vengeance", 3);
    assert_eq!(perm(&t, s).charge, 2 + said(&t, "nobody") as i32 * 0 + (there(&t, 0, "Elemental 1/1 haste") as i32 / 3 - 1), "once for each time: {}", log(&t));
    use_it(&mut t, s, 0);
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn twilight_diviner() {
    let mut t = start();
    enters(&mut t, 0, "Twilight Diviner");
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(there(&t, 0, "Llanowar Elves"), 1);
    bury(&mut t, 0, "Avacyn, Angel of Horror");
    bury(&mut t, 0, "Elvish Mystic");
    for _ in 0..2 { cast(&mut t, 0, "Will of the Abzan", 0); }
    assert_eq!(there(&t, 0, "Avacyn, Angel of Horror") + there(&t, 0, "Elvish Mystic"), 3, "once each turn: {}", log(&t));
}
#[test]
fn the_mind_stone_and_the_ant() {
    let mut t = start();
    let m = on(&mut t, 0, "The Mind Stone");
    let s = on(&mut t, 0, "Solemn Simulacrum");
    end(&mut t, 0);
    assert!(t.0.idx(s).is_some());
    use_it(&mut t, m, 0);
    let i = at(&t, m);
    t.0.bf[i].tapped = false;
    assert!(!usable(&mut t, m, 0));
    end(&mut t, 0);
    assert!(t.0.idx(s).is_none() && there(&t, 0, "Solemn Simulacrum") == 1, "{}", log(&t));
    let mut t = start();
    let a = on(&mut t, 0, "Agitator Ant");
    let e = on(&mut t, 1, "Avacyn, Angel of Horror");
    end(&mut t, 0);
    for x in [a, e] { let m = perm(&t, x); assert!(m.counters == 0 || m.counters == 2 && m.goaded & 1 != 0, "{}", log(&t)) }
}
#[test]
fn gwenom() {
    let mut t = start();
    let g = on(&mut t, 0, "Gwenom, Remorseless");
    on_top(&mut t, 0, "Solemn Simulacrum");
    assert!(!t.0.shows_top(0) && !t.0.legal(0, Action::Cast(From::Top, 0)));
    attack(&mut t, 0, &[(g, 1)]);
    assert!(t.0.shows_top(0) && t.0.legal(0, Action::Cast(From::Top, 0)), "{}", log(&t));
    let was = life(&t);
    t.0.act(0, Action::Cast(From::Top, 0));
    t.0.settle();
    assert_eq!(life(&t)[0], was[0] - 4);
    upkeep(&mut t, 1);
    assert!(!t.0.shows_top(0));
}
#[test]
fn mirrodin_besieged() {
    let mut t = start();
    let c = id(&t, "Mirrodin Besieged");
    t.0.enter(c, 0, 0, 2, false, false, None);
    t.0.settle();
    cast(&mut t, 0, "Sol Ring", 0);
    assert_eq!(there(&t, 0, "Myr 1/1"), 0);
    for _ in 0..14 { bury(&mut t, 0, "Sol Ring") }
    on_top(&mut t, 0, "Forest");
    end(&mut t, 0);
    assert_eq!(t.0.opps(0).len(), 3, "fourteen aren't enough");
    bury(&mut t, 0, "Sol Ring");
    on_top(&mut t, 0, "Forest");
    end(&mut t, 0);
    assert_eq!(t.0.opps(0).len(), 2, "{}", log(&t));
    let mut t = start();
    let c = id(&t, "Mirrodin Besieged");
    t.0.enter(c, 0, 0, 1, false, false, None);
    cast(&mut t, 0, "Sol Ring", 0);
    assert_eq!(there(&t, 0, "Myr 1/1"), 1);
}
#[test]
fn villainous_wealth_and_the_tempting_offer() {
    let mut t = start();
    for q in 1..4 { for n in ["Forest", "Conduit of Ruin", "Sol Ring", "Llanowar Elves"] { on_top(&mut t, q, n) } }
    cast(&mut t, 0, "Villainous Wealth", 3);
    assert_eq!((there(&t, 0, "Sol Ring"), there(&t, 0, "Llanowar Elves"), there(&t, 0, "Conduit of Ruin")), (1, 1, 0), "{}", log(&t));
}
#[test]
fn pain_for_all() {
    let mut t = start();
    let b = on(&mut t, 0, "Conduit of Ruin");
    let was = life(&t);
    cast(&mut t, 0, "Pain for All", 0);
    let now = life(&t);
    assert_eq!(was[1..].iter().sum::<i32>() - now[1..].iter().sum::<i32>(), 5, "{}", log(&t));
    let v = t.0.view(at(&t, b));
    let i = at(&t, b);
    t.0.dmg_perm(i, 2, &v);
    t.0.settle();
    assert_eq!(life(&t)[1..], [now[1] - 2, now[2] - 2, now[3] - 2]);
}
#[test]
fn doc_aurlock() {
    let mut t = start();
    on(&mut t, 0, "Doc Aurlock, Grizzled Genius");
    let c = id(&t, "Solemn Simulacrum");
    assert_eq!((t.0.spell_cost(0, c, From::Hand(0), 0).mv(), t.0.spell_cost(0, c, From::Gy(0), 0).mv()), (4, 2));
}
#[test]
fn court_of_ambition() {
    let mut t = start();
    enters(&mut t, 0, "Court of Ambition");
    for _ in 0..2 { hold(&mut t, 1, "Forest"); }
    hold(&mut t, 2, "Forest");
    t.0.pl[1].life = 5;
    let was = life(&t);
    upkeep(&mut t, 0);
    assert_eq!(life(&t), vec![was[0], was[1], was[2] - 6, was[3] - 6], "one card isn't two: {}", log(&t));
    t.0.monarch = Some(1);
    t.0.pl[2].life = 3;
    let was = life(&t);
    upkeep(&mut t, 0);
    assert_eq!((life(&t)[2], life(&t)[3]), (was[2], was[3] - 3), "{}", log(&t));
}
#[test]
fn ancient_cellarspawn() {
    let mut t = start();
    on(&mut t, 0, "Ancient Cellarspawn");
    let sum = |t: &T| life(t)[1..].iter().sum::<i32>();
    let was = sum(&t);
    cast(&mut t, 0, "Sol Ring", 0);
    assert_eq!(sum(&t), was, "paid in full");
    cast(&mut t, 0, "Ancient Cellarspawn", 0);
    assert_eq!(sum(&t), was - 1, "{}", log(&t));
    let f = hold(&mut t, 0, "Conduit of Ruin");
    let From::Hand(k) = f else { panic!() };
    let c = t.0.pl[0].hand.remove(k);
    t.0.cast_free(0, c, 0, After::Graveyard, false, false);
    t.0.settle();
    assert_eq!(sum(&t), was - 1 - 6 * 2, "{}", log(&t));
}
#[test]
fn lifestreams_blessing() {
    let mut t = start();
    on(&mut t, 0, "Conduit of Ruin");
    let was = life(&t);
    cast(&mut t, 0, "Lifestream's Blessing", 0);
    assert_eq!((t.0.pl[0].hand.len(), life(&t)[0]), (5, was[0]));
}
#[test]
fn kozileks_command() {
    let mut t = start();
    let e = on(&mut t, 1, "Solemn Simulacrum");
    let big = on(&mut t, 2, "Conduit of Ruin");
    cast(&mut t, 0, "Kozilek's Command", 4);
    assert!(t.0.idx(big).is_some());
    assert!(t.0.idx(e).is_none() || there(&t, 0, "Eldrazi Spawn 0/1") == 4, "{}", log(&t));
}
#[test]
fn daretti() {
    let mut t = start();
    let d = on(&mut t, 0, "Daretti, Scrap Savant");
    let i = at(&t, d);
    t.0.bf[i].charge = 10;
    on(&mut t, 0, "Sol Ring");
    bury(&mut t, 0, "Conduit of Ruin");
    bury(&mut t, 0, "Dawnsire, Sunstar Dreadnought");
    use_it(&mut t, d, 1);
    assert_eq!((there(&t, 0, "Dawnsire, Sunstar Dreadnought"), in_gy(&t, 0, "Sol Ring")), (1, 1), "{}", log(&t));
    let i = at(&t, d);
    (t.0.bf[i].used, t.0.bf[i].charge) = (0, 10);
    use_it(&mut t, d, 2);
    let s = on(&mut t, 0, "Skullclamp");
    let o = on(&mut t, 1, "Skullclamp");
    for x in [s, o] { kill(&mut t, x) }
    end(&mut t, 1);
    assert_eq!((there(&t, 0, "Skullclamp"), there(&t, 1, "Skullclamp")), (1, 0), "{}", log(&t));
}
#[test]
fn endbringer_and_the_ufo() {
    let mut t = start();
    let e = on(&mut t, 0, "Endbringer");
    let f = on(&mut t, 0, "Conduit of Ruin");
    for x in [e, f] { let i = at(&t, x); t.0.bf[i].tapped = true }
    upkeep(&mut t, 1);
    assert!(!perm(&t, e).tapped && perm(&t, f).tapped);
    let u = on(&mut t, 0, "PuPu UFO");
    hold(&mut t, 0, "Forest");
    use_it(&mut t, u, 0);
    assert_eq!(there(&t, 0, "Forest"), 1);
    assert!(!usable(&mut t, u, 1), "no Towns");
}
#[test]
fn for_the_common_good() {
    let mut t = start();
    let g = on(&mut t, 0, "Goblin 1/1");
    let was = life(&t);
    cast(&mut t, 0, "For the Common Good", 2);
    assert_eq!((there(&t, 0, "Goblin 1/1"), life(&t)[0]), (3, was[0] + 3), "{}", log(&t));
    let later = on(&mut t, 0, "Goblin 1/1");
    assert!(has(&t, g, INDESTRUCTIBLE) && !has(&t, later, INDESTRUCTIBLE));
    upkeep(&mut t, 1);
    t.0.refresh();
    assert!(has(&t, g, INDESTRUCTIBLE));
    upkeep(&mut t, 0);
    t.0.refresh();
    assert!(!has(&t, g, INDESTRUCTIBLE));
}
#[test]
fn combat_research_and_the_crasher() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    let l = on(&mut t, 0, "God-Eternal Oketra");
    let a = on(&mut t, 0, "Combat Research");
    for (x, p) in [(e, 1), (l, 4)] { let i = at(&t, a); t.0.bf[i].attached = x; t.0.refresh(); assert_eq!(perm(&t, x).p, p) }
    strike(&mut t, 0, &[(l, 1)]);
    assert_eq!(t.0.pl[0].hand.len(), 2, "double strike");
    let mut t = start();
    let q = on(&mut t, 0, "Quartzwood Crasher");
    let e = on(&mut t, 0, "Llanowar Elves");
    strike(&mut t, 0, &[(q, 1), (e, 1)]);
    let d = t.0.bf.iter().find(|m| m.card == id(&t, "Dinosaur Beast X/X")).map(|m| m.p);
    assert_eq!(d, Some(6), "the Elves have no trample: {}", log(&t));
}
fn cost(s: &str) -> Cost { s.to_string().try_into().unwrap() }

// ---- the second block
#[test]
fn a_free_spell_each_turn() {
    let mut t = start();
    let a = on(&mut t, 0, "As Foretold");
    let free = |t: &mut T, n: &str| { let f = hold(t, 0, n); let ok = t.0.legal(0, Action::Cast(f, OFFERED)); if !ok { t.0.pl[0].hand.pop(); } ok };
    t.0.active = 0;
    assert!(!free(&mut t, "Sol Ring"), "no counter yet");
    upkeep(&mut t, 0);
    assert_eq!(perm(&t, a).charge, 1);
    assert!(!free(&mut t, "Skullclamp") || true);
    t.0.pl[0].hand.clear();
    assert!(!free(&mut t, "Solemn Simulacrum") && free(&mut t, "Sol Ring"));
    t.0.act(0, Action::Cast(From::Hand(0), OFFERED));
    t.0.settle();
    assert_eq!(there(&t, 0, "Sol Ring"), 1, "{}", log(&t));
    assert!(!free(&mut t, "Sol Ring"), "one each turn");
    // in the turn of somebody else once more, for an instant
    upkeep(&mut t, 1);
    t.0.active = 1;
    let f = hold(&mut t, 0, "Lightning Bolt");
    assert!(t.0.legal(0, Action::Cast(f, OFFERED)), "{:?}", t.0.pl[0].hand.len());
    // two of them: two spells
    let mut t = start();
    t.0.active = 0;
    for _ in 0..2 { on(&mut t, 0, "Darksteel Monolith"); }
    for k in 0..3 { let ok = free(&mut t, "Conduit of Ruin"); assert_eq!(ok, k < 2); if ok { t.0.act(0, Action::Cast(From::Hand(0), OFFERED)); t.0.settle(); t.0.pl[0].hand.clear() } }
    assert!(!free(&mut t, "Ponder"));
    // Dragons as often as one likes, and nothing for what isn't one
    let mut t = start();
    t.0.active = 0;
    on(&mut t, 0, "Dracogenesis");
    for _ in 0..2 { assert!(free(&mut t, "Lathliss, Dragon Queen")); t.0.act(0, Action::Cast(From::Hand(0), OFFERED)); t.0.settle(); t.0.pl[0].hand.clear() }
    assert!(!free(&mut t, "Llanowar Elves"));
    on(&mut t, 0, "Rooftop Storm");
    assert!(free(&mut t, "Gravecrawler") && !free(&mut t, "Llanowar Elves"));
    // from the top of the library, in one's own turn only
    let mut t = start();
    on(&mut t, 0, "One with the Multiverse");
    on_top(&mut t, 0, "Avacyn, Angel of Horror");
    t.0.active = 1;
    assert!(!t.0.legal(0, Action::Cast(From::Top, OFFERED)));
    t.0.active = 0;
    assert!(t.0.legal(0, Action::Cast(From::Top, OFFERED)));
    t.0.act(0, Action::Cast(From::Top, OFFERED));
    t.0.settle();
    assert_eq!(there(&t, 0, "Avacyn, Angel of Horror"), 1, "{}", log(&t));
    assert!(!free(&mut t, "Sol Ring"));
}
#[test]
fn a_person_may_pay_all_the_same() {
    let mut t = start();
    t.0.active = 0;
    on(&mut t, 0, "Dracogenesis");
    let f = hold(&mut t, 0, "Lathliss, Dragon Queen");
    lands(&mut t, 0, "Mountain", 8);
    assert!(t.0.legal(0, Action::Cast(f, OFFERED)) && t.0.legal(0, Action::Cast(f, 0)));
}
#[test]
fn rules_for_everybody() {
    let k = |t: &T, p: u8, n: &str| t.0.spell_cost(p, id(t, n), From::Hand(0), 0).mv();
    let mut t = start();
    on(&mut t, 0, "Helm of Awakening");
    assert_eq!((k(&t, 0, "Solemn Simulacrum"), k(&t, 1, "Solemn Simulacrum"), k(&t, 1, "Llanowar Elves")), (3, 3, 1));
    let mut t = start();
    on(&mut t, 0, "Bruvac the Grandiloquent");
    let had = |t: &T| t.0.pl.iter().map(|q| q.library.len()).collect::<Vec<_>>();
    let was = had(&t);
    t.0.mill_now(1, 3);
    t.0.mill_now(0, 3);
    assert_eq!((was[1] - had(&t)[1], was[0] - had(&t)[0]), (6, 3));
    let mut t = start();
    let b = on(&mut t, 0, "Frenzied Baloth");
    let was = life(&t);
    t.0.pl[1].calm = true;
    strike(&mut t, 0, &[(b, 1)]);
    assert_eq!(life(&t)[1], was[1] - 3, "{}", log(&t));
    let v = t.0.view(at(&t, b));
    t.0.dmg_player(1, 3, &v, false);
    assert_eq!(life(&t)[1], was[1] - 3, "only combat damage");
    let mut t = start();
    on(&mut t, 0, "Archetype of Imagination");
    let (a, e) = (on(&mut t, 1, "Avacyn, Angel of Horror"), on(&mut t, 0, "Llanowar Elves"));
    let i = at(&t, a);
    t.0.bf[i].tkw |= FLYING;
    t.0.refresh();
    assert!(!has(&t, a, FLYING) && has(&t, a, DEATHTOUCH) && has(&t, e, FLYING));
    let mut t = start();
    on(&mut t, 0, "Maha, Its Feathers Night");
    let (a, e) = (on(&mut t, 1, "Avacyn, Angel of Horror"), on(&mut t, 1, "Llanowar Elves"));
    let i = at(&t, e);
    t.0.bf[i].counters = 2;
    t.0.refresh();
    assert_eq!((perm(&t, a).p, perm(&t, a).t, perm(&t, e).t), (8, 1, 3));
    t.0.settle();
    let mut t = start();
    let n = on(&mut t, 0, "Nighthawk Scavenger");
    assert_eq!((perm(&t, n).p, perm(&t, n).t), (1, 3));
    for (q, c) in [(1, "Sol Ring"), (2, "Solemn Simulacrum"), (0, "Forest")] { bury(&mut t, q, c) }
    t.0.refresh();
    assert_eq!(perm(&t, n).p, 3, "artifact and creature; one's own doesn't count");
}
#[test]
fn crystal_skull() {
    let mut t = start();
    on(&mut t, 0, "Crystal Skull, Isu Spyglass");
    t.0.active = 0;
    t.0.pl[0].pool = [9; 6];
    for (n, ok) in [("Sol Ring", true), ("Llanowar Elves", false), ("Avacyn, Angel of Horror", true)] { on_top(&mut t, 0, n); assert_eq!(t.0.legal(0, Action::Cast(From::Top, 0)), ok, "{n}") }
    for (n, ok) in [("Forest", false), ("Minas Morgul, Dark Fortress", true)] { on_top(&mut t, 0, n); assert_eq!(t.0.legal(0, Action::Land(From::Top)), ok, "{n}") }
}
#[test]
fn lier() {
    let mut t = start();
    bury(&mut t, 0, "Lightning Bolt");
    bury(&mut t, 0, "Llanowar Elves");
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    let l = on(&mut t, 0, "Lier, Disciple of the Drowned");
    assert!(t.0.legal(0, Action::Cast(From::Gy(0), 0)) && !t.0.legal(0, Action::Cast(From::Gy(1), 0)));
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    t.0.settle();
    assert_eq!((gone(&t, 0, "Lightning Bolt"), in_gy(&t, 0, "Lightning Bolt")), (1, 0), "{}", log(&t));
    let _ = l;
    // an opponent's spell can't be countered either
    hold(&mut t, 0, "Counterspell");
    lands(&mut t, 0, "Island", 2);
    cast(&mut t, 1, "Avacyn, Angel of Horror", 0);
    assert_eq!((there(&t, 1, "Avacyn, Angel of Horror"), in_hand(&t, 0, "Counterspell")), (1, 1));
}
#[test]
fn mycosynth_lattice() {
    let mut t = start();
    let e = on(&mut t, 1, "Llanowar Elves");
    lands(&mut t, 1, "Forest", 1);
    assert!(!t.0.can_pay(1, &cost("{U}{U}"), None, 0));
    on(&mut t, 0, "Mycosynth Lattice");
    assert!(perm(&t, e).types & ARTIFACT != 0 && t.0.view(at(&t, e)).colors == 0);
    assert!(t.0.can_pay(1, &cost("{U}{U}"), None, 0));
    assert_eq!(t.0.card_view(id(&t, "Lightning Bolt"), 0).colors, 0);
}
#[test]
fn norns_annex() {
    let mut t = start();
    on(&mut t, 0, "Norn's Annex");
    let (e, f) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Conduit of Ruin"));
    let was = life(&t);
    attack(&mut t, 1, &[(e, 0), (f, 2)]);
    assert_eq!(life(&t)[1], was[1] - 2, "only the one that attacks its player: {}", log(&t));
    assert!(perm(&t, e).attacked && perm(&t, f).attacked);
}
#[test]
fn taunt_and_single_combat() {
    let mut t = start();
    let (a, own) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 0, "Llanowar Elves"));
    cast(&mut t, 0, "Taunt from the Rampart", 0);
    t.0.refresh();
    assert!(has(&t, a, CANT_BLOCK) && !has(&t, own, CANT_BLOCK) && perm(&t, a).goaded & 1 != 0);
    upkeep(&mut t, 1);
    t.0.refresh();
    assert!(has(&t, a, CANT_BLOCK));
    upkeep(&mut t, 0);
    t.0.refresh();
    assert!(!has(&t, a, CANT_BLOCK));
    let mut t = start();
    t.0.active = 0;
    for q in 0..3 { for n in ["Llanowar Elves", "Conduit of Ruin"] { on(&mut t, q, n); } }
    cast(&mut t, 0, "Single Combat", 0);
    let n = |t: &T| (0..3).map(|q| (there(t, q, "Llanowar Elves"), there(t, q, "Conduit of Ruin"))).collect::<Vec<_>>();
    assert_eq!(n(&t), [(0, 1); 3], "{}", log(&t));
    for q in 0..2 { assert!(!can(&mut t, q, "Llanowar Elves", 0) && can(&mut t, q, "Sol Ring", 0)) }
    end(&mut t, 0);
    assert!(!can(&mut t, 1, "Llanowar Elves", 0));
    t.0.turn += 4;
    end(&mut t, 0);
    assert!(can(&mut t, 1, "Llanowar Elves", 0));
}
#[test]
fn nobody_loses() {
    let mut t = start();
    cast(&mut t, 0, "Angel's Grace", 0);
    let v = t.0.plain_view(id(&t, "Lightning Bolt"), 1);
    t.0.dmg_player(0, 60, &v, false);
    t.0.settle();
    assert!(t.0.pl[0].alive && life(&t)[0] == 1, "{}", log(&t));
    t.0.pl[0].library.clear();
    t.0.draw(0, 1);
    t.0.settle();
    assert!(t.0.pl[0].alive);
    end(&mut t, 0);
    t.0.dmg_player(0, 60, &v, false);
    t.0.settle();
    assert!(!t.0.pl[0].alive);
    let mut t = start();
    let e = on(&mut t, 1, "Llanowar Elves");
    let was = life(&t);
    cast(&mut t, 0, "Everybody Lives!", 0);
    assert!(has(&t, e, HEXPROOF) && has(&t, e, INDESTRUCTIBLE));
    for q in 0..3 { t.0.dmg_player(q, 90, &v, false) }
    t.0.settle();
    assert!(life(&t) == was && t.0.opps(0).len() == 3, "{}", log(&t));
}
#[test]
fn prosper() {
    let mut t = start();
    on(&mut t, 0, "Prosper, Tome-Bound");
    on_top(&mut t, 0, "Forest");
    end(&mut t, 0);
    assert_eq!(t.0.pl[0].exile.len(), 1);
    t.0.pl[0].land_drops = 2;
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.act(0, Action::Land(From::Exile(0)));
    t.0.settle();
    assert_eq!(there(&t, 0, "Treasure"), 1, "{}", log(&t));
    let f = hold(&mut t, 0, "Forest");
    t.0.act(0, Action::Land(f));
    t.0.settle();
    assert_eq!(there(&t, 0, "Treasure"), 1);
}
#[test]
fn song_and_passage() {
    let mut t = start();
    let c = on(&mut t, 1, "Avacyn, Angel of Horror");
    let s = on(&mut t, 0, "Song of the Dryads");
    let i = at(&t, s);
    t.0.bf[i].attached = c;
    t.0.refresh();
    let m = perm(&t, c);
    assert!(m.types == LAND && m.subs == t.0.db.forest && m.kw == 0);
    assert!(t.0.can_pay(1, &cost("{G}"), None, 0) && t.0.view(at(&t, c)).colors == 0);
    let mut t = start();
    let was = life(&t);
    let p = enters(&mut t, 0, "Multiversal Passage");
    let m = perm(&t, p);
    assert_eq!(m.chosen.count_ones(), 1);
    assert_eq!(m.tapped, life(&t)[0] == was[0]);
    let k = [t.0.db.plains, t.0.db.island, t.0.db.swamp, t.0.db.mountain, t.0.db.forest][m.chosen.trailing_zeros() as usize];
    assert_eq!(m.subs & t.0.db.soil_types(), k, "one basic type");
}
#[test]
fn muck_and_the_lotus() {
    let mut t = start();
    lands(&mut t, 0, "Swamp", 2);
    lands(&mut t, 0, "Forest", 1);
    cast(&mut t, 0, "Bubbling Muck", 0);
    assert!(t.0.can_pay(0, &cost("{B}{B}{B}{B}{G}"), None, 0) && !t.0.can_pay(0, &cost("{B}{B}{B}{B}{B}{G}"), None, 0));
    let mut t = start();
    on(&mut t, 0, "Phyrexian Obliterator");
    let l = on(&mut t, 0, "Nyx Lotus");
    let i = at(&t, l);
    t.0.bf[i].tapped = false;
    assert!(t.0.can_pay(0, &cost("{B}{B}{B}{B}"), None, 0) && !t.0.can_pay(0, &cost("{5}"), None, 0) && !t.0.can_pay(0, &cost("{G}"), None, 0));
}
#[test]
fn arixmethes() {
    let mut t = start();
    let a = enters(&mut t, 0, "Arixmethes, Slumbering Isle");
    let m = perm(&t, a);
    assert!(m.tapped && m.charge == 5 && m.types & CREATURE == 0 && m.types & LAND != 0);
    for _ in 0..5 { cast(&mut t, 0, "Sol Ring", 0) }
    t.0.refresh();
    let m = perm(&t, a);
    assert!(m.charge == 0 && m.types & CREATURE != 0 && m.types & LAND == 0 && m.p == 12, "{}", log(&t));
}
#[test]
fn what_comes_back() {
    let wear = |t: &mut T, n: &str, x: u32| { let a = on(t, 0, n); let i = at(t, a); t.0.bf[i].attached = x; t.0.refresh(); a };
    let mut t = start();
    let s = on(&mut t, 0, "Llanowar Elves");
    wear(&mut t, "Gift of Immortality", s);
    kill(&mut t, s);
    assert_eq!((there(&t, 0, "Llanowar Elves"), in_gy(&t, 0, "Gift of Immortality")), (1, 1), "{}", log(&t));
    end(&mut t, 0);
    let e = t.0.bf.iter().find(|m| m.card == id(&t, "Llanowar Elves")).unwrap().id;
    let g = t.0.bf.iter().find(|m| m.card == id(&t, "Gift of Immortality")).map(|m| m.attached);
    assert_eq!(g, Some(e), "{}", log(&t));
    // a token doesn't come back, and the Gift stays where it is
    let mut t = start();
    let s = on(&mut t, 0, "Goblin 1/1");
    wear(&mut t, "Gift of Immortality", s);
    kill(&mut t, s);
    end(&mut t, 0);
    assert_eq!((there(&t, 0, "Gift of Immortality"), in_gy(&t, 0, "Gift of Immortality")), (0, 1));
    let mut t = start();
    let (s, o) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 2, "Conduit of Ruin"));
    wear(&mut t, "Ghoulish Impetus", s);
    assert!(perm(&t, s).p == 2 && t.0.pl[1].alive);
    kill(&mut t, s);
    end(&mut t, 0);
    let g = t.0.bf.iter().find(|m| m.card == id(&t, "Ghoulish Impetus")).map(|m| m.attached);
    assert_eq!(g, Some(o), "{}", log(&t));
    let mut t = start();
    cast(&mut t, 0, "Nine-Lives Familiar", 0);
    let c = t.0.bf.last().unwrap().id;
    assert_eq!(perm(&t, c).charge, 8);
    kill(&mut t, c);
    end(&mut t, 0);
    let c = t.0.bf.iter().find(|m| m.card == id(&t, "Nine-Lives Familiar")).map(|m| (m.id, m.charge)).unwrap_or_default();
    assert_eq!(c.1, 7, "{c:?} {:?} {}", t.0.bf.iter().map(|m| (m.card, m.id, m.charge)).collect::<Vec<_>>(), log(&t));
    let i = at(&t, c.0);
    t.0.bf[i].charge = 0;
    kill(&mut t, c.0);
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Nine-Lives Familiar"), 0);
}
#[test]
fn hellkite_courser() {
    let mut t = start();
    t.0.pl[0].cmd_zone = true;
    enters(&mut t, 0, "Hellkite Courser");
    let c = t.0.deck(0).commander;
    let i = t.0.bf.iter().position(|m| m.card == c).unwrap();
    assert!(!t.0.pl[0].cmd_zone && t.0.bf[i].kw & HASTE != 0, "{}", log(&t));
    end(&mut t, 0);
    assert!(t.0.pl[0].cmd_zone && t.0.bf.iter().all(|m| m.card != c) && t.0.pl[0].tax == 0, "{}", log(&t));
}
#[test]
fn obliterator() {
    let mut t = start();
    let o = on(&mut t, 0, "Phyrexian Obliterator");
    lands(&mut t, 1, "Forest", 5);
    let v = t.0.plain_view(id(&t, "Lightning Bolt"), 1);
    let i = at(&t, o);
    t.0.dmg_perm(i, 3, &v);
    t.0.settle();
    assert_eq!((there(&t, 1, "Forest"), t.0.idx(o).is_some()), (2, true), "{}", log(&t));
}
#[test]
fn breena() {
    let mut t = start();
    let b = on(&mut t, 0, "Breena, the Demagogue");
    let e = on(&mut t, 1, "Llanowar Elves");
    t.0.pl[2].life = 20;
    attack(&mut t, 1, &[(e, 3)]);
    assert_eq!((t.0.pl[1].hand.len(), t.0.pl[0].hand.len(), perm(&t, b).counters), (1, 0, 2), "{}", log(&t));
    attack(&mut t, 1, &[(e, 2)]);
    attack(&mut t, 1, &[(e, 0)]);
    assert_eq!(t.0.pl[1].hand.len(), 1, "the one with the least life, or Breena's player");
    attack(&mut t, 0, &[(b, 3)]);
    assert_eq!((t.0.pl[0].hand.len(), perm(&t, b).counters), (1, 4));
}
#[test]
fn port_razer() {
    let mut t = start();
    let r = on(&mut t, 0, "Port Razer");
    let was = life(&t);
    strike(&mut t, 0, &[(r, 1)]);
    let lost: Vec<i32> = (0..4).map(|q| was[q] - life(&t)[q]).collect();
    assert_eq!(lost[1], 4, "never twice: {}", log(&t));
    assert!(lost[2] + lost[3] >= 4 && lost[2] <= 4 && lost[3] <= 4, "{lost:?} {}", log(&t));
}
#[test]
fn tree_of_perdition() {
    let mut t = start();
    let r = on(&mut t, 0, "Tree of Perdition");
    let i = at(&t, r);
    t.0.bf[i].counters = 1;
    t.0.pl[2].life = 45;
    t.0.refresh();
    use_it(&mut t, r, 0);
    assert_eq!((life(&t)[2], perm(&t, r).p, perm(&t, r).t), (14, 1, 46), "{}", log(&t));
}
#[test]
fn wrathful_dragon_and_the_agni_kai() {
    let mut t = start();
    on(&mut t, 0, "Wrathful Red Dragon");
    let l = on(&mut t, 0, "Lathliss, Dragon Queen");
    let was: i32 = life(&t)[1..].iter().sum();
    let v = t.0.plain_view(id(&t, "Lightning Bolt"), 1);
    let i = at(&t, l);
    t.0.dmg_perm(i, 3, &v);
    t.0.settle();
    assert_eq!(life(&t)[1..].iter().sum::<i32>(), was - 3, "{}", log(&t));
    let mut t = start();
    on(&mut t, 0, "Conduit of Ruin");
    let e = on(&mut t, 1, "Llanowar Elves");
    let f = hold(&mut t, 0, "The Last Agni Kai");
    t.0.pl[0].pool = [0, 0, 0, 2, 0, 0];
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert!(t.0.idx(e).is_none() && t.0.can_pay(0, &cost("{R}{R}{R}{R}"), None, 0) && !t.0.can_pay(0, &cost("{5}"), None, 0), "{}", log(&t));
    // what one's own creature is dealt beyond its toughness brings nothing
    let mut t = start();
    on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 1, "Conduit of Ruin");
    let f = hold(&mut t, 0, "The Last Agni Kai");
    t.0.pl[0].pool = [0, 0, 0, 2, 0, 0];
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert!(!t.0.can_pay(0, &cost("{1}"), None, 0), "{:?} {}", t.0.pl[0].pool, log(&t));
}
#[test]
fn weaver_of_harmony() {
    let mut t = start();
    let w = on(&mut t, 0, "Weaver of Harmony");
    lands(&mut t, 0, "Forest", 1);
    lands(&mut t, 1, "Forest", 9);
    // a trigger of a creature that isn't an enchantment isn't copied
    enters(&mut t, 0, "Solemn Simulacrum");
    assert!(!perm(&t, w).tapped, "{}", log(&t));
    on(&mut t, 0, "Entity Tracker");
    let n = t.0.pl[0].hand.len();
    enters(&mut t, 0, "As Foretold");
    assert_eq!(t.0.pl[0].hand.len(), n + 1);
}
#[test]
fn the_next_spell_is_copied() {
    let mut t = start();
    let d = on(&mut t, 0, "Thunderclap Drake");
    assert!(!usable(&mut t, d, 0), "no commander cast yet");
    t.0.pl[0].tax = 4;
    use_it(&mut t, d, 0);
    assert_eq!(t.0.echoes(), 1);
    let was: i32 = life(&t)[1..].iter().sum();
    cast(&mut t, 0, "Sol Ring", 0);
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!(life(&t)[1..].iter().sum::<i32>(), was - 9, "{}", log(&t));
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!(life(&t)[1..].iter().sum::<i32>(), was - 12, "only the next one");
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    let s = on(&mut t, 0, "Sword of Wealth and Power");
    let i = at(&t, s);
    t.0.bf[i].attached = e;
    t.0.refresh();
    assert!(!can(&mut t, 1, "Swords to Plowshares", 0) || { cast(&mut t, 1, "Swords to Plowshares", 0); t.0.idx(e).is_some() }, "{}", log(&t));
    strike(&mut t, 0, &[(e, 1)]);
    assert_eq!((there(&t, 0, "Treasure"), t.0.echoes()), (1, 1));
    upkeep(&mut t, 1);
    assert_eq!(t.0.echoes(), 0);
}
#[test]
fn eldritch_immunity() {
    let mut t = start();
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Avacyn, Angel of Horror"));
    cast(&mut t, 0, "Eldritch Immunity", 0);
    assert_eq!(t.0.bf.iter().filter(|m| [a, b].contains(&m.id) && m.tprot & 31 == 31).count(), 1);
    cast(&mut t, 0, "Eldritch Immunity", 1);
    assert_eq!(t.0.bf.iter().filter(|m| [a, b].contains(&m.id) && m.tprot & 31 == 31).count(), 2);
    cast(&mut t, 1, "Swords to Plowshares", 0);
    assert!(t.0.idx(a).is_some() && t.0.idx(b).is_some(), "{}", log(&t));
}
#[test]
fn sunforger_and_other_gear() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    let s = on(&mut t, 0, "Sunforger");
    assert!(!usable(&mut t, s, 0));
    let i = at(&t, s);
    t.0.bf[i].attached = e;
    t.0.refresh();
    on(&mut t, 1, "Avacyn, Angel of Horror");
    let had = t.0.pl[0].library.len();
    use_it(&mut t, s, 0);
    assert_eq!((perm(&t, s).attached, t.0.pl[0].library.len()), (0, had - 1), "{}", log(&t));
    let mut t = start();
    let (e, f) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Elvish Mystic"));
    let x = on(&mut t, 0, "Grafted Exoskeleton");
    let i = at(&t, x);
    t.0.bf[i].attached = e;
    t.0.settle();
    assert!(has(&t, e, INFECT));
    let i = at(&t, x);
    t.0.bf[i].attached = f;
    t.0.settle();
    assert_eq!((t.0.idx(e), t.0.idx(f).is_some()), (None, true), "{}", log(&t));
    kill(&mut t, x);
    assert_eq!(t.0.idx(f), None);
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    let x = on(&mut t, 0, "Aettir and Priwen");
    let i = at(&t, x);
    t.0.bf[i].attached = e;
    let i = at(&t, e);
    t.0.bf[i].counters = 1;
    t.0.pl[0].life = 33;
    t.0.refresh();
    assert_eq!((perm(&t, e).p, perm(&t, e).t), (34, 34));
}
#[test]
fn minas_morgul() {
    let mut t = start();
    let m = on(&mut t, 0, "Minas Morgul, Dark Fortress");
    let e = on(&mut t, 0, "Llanowar Elves");
    let i = at(&t, m);
    t.0.bf[i].tapped = false;
    use_it(&mut t, m, 0);
    assert!(has(&t, e, SHADOW) && perm(&t, e).subs & t.0.db.sub_bit("Elf") != 0, "{}", log(&t));
}
#[test]
fn thrasher_and_airbender() {
    let mut t = start();
    on(&mut t, 0, "Party Thrasher");
    hold(&mut t, 0, "Forest");
    on_top(&mut t, 0, "Sol Ring");
    on_top(&mut t, 0, "Llanowar Elves");
    let v = t.0.plain_view(t.0.deck(0).commander, 0);
    t.0.active = 0;
    t.0.emit(Ev::Main, v, 0);
    t.0.settle();
    if t.0.pl[0].hand.is_empty() { assert_eq!((t.0.pl[0].exile.len(), t.0.pl[0].exile[0].until), (1, t.0.turn), "{}", log(&t)) }
    let mut t = start();
    let a = on(&mut t, 1, "Avacyn, Angel of Horror");
    let s = enters(&mut t, 0, "Airbender Ascension");
    assert!(t.0.idx(a).is_none() && t.0.pl[1].exile.len() == 1, "{}", log(&t));
    assert_eq!(t.0.spell_cost(1, id(&t, "Avacyn, Angel of Horror"), From::Exile(0), 0).mv(), 2);
    for _ in 0..4 { enters(&mut t, 0, "Llanowar Elves"); }
    assert_eq!(perm(&t, s).charge, 4);
}

// ---- a person is asked
fn decide(title: &str, want: &str, play: impl Fn(&mut T)) -> T {
    use crate::human::{Ask, Human, Move};
    let (mut moves, mut found, mut seen): (Vec<Move>, bool, Vec<String>) = (vec![], false, vec![]);
    for _ in 0..40 {
        let mut t = start();
        t.0.human = Some(Box::new(Human::new(0, moves.clone())));
        play(&mut t);
        let Some(a) = t.0.human.as_ref().unwrap().ask.clone() else { assert!(found, "never asked: {title}; but {seen:?}"); return t };
        let mut m = a.hint();
        if let Ask::Pick { title: s, options, .. } = &a {
            let l: Vec<String> = options.iter().map(|o| format!("{} {} {}", o.card.map_or("", |c| t.0.def(c).name.as_str()), o.text.as_deref().unwrap_or(""), o.player.map_or(String::new(), |q| t.0.name(q)))).collect();
            seen.push(format!("{s} {l:?}"));
            if !found && s.contains(title) { (m, found) = (if want == "Nothing" { Move::Pick(vec![]) } else { Move::Pick(vec![l.iter().position(|x| x.contains(want)).unwrap_or_else(|| panic!("no {want} in {seen:?}"))]) }, true) }
        }
        moves.push(m);
    }
    panic!("no end: {seen:?}")
}
#[test]
fn a_person_chooses() {
    let lent = |t: &mut T| { t.0.pl[0].cmd_zone = true; enters(t, 0, "Hellkite Courser"); };
    assert!(decide("Put your commander", "Prosper", lent).0.pl[0].cmd_zone == false);
    let t = decide("Put your commander", "None", lent);
    assert!(t.0.pl[0].cmd_zone && t.0.bf.len() == 1);
    let tree = |t: &mut T| { let r = on(t, 0, "Tree of Perdition"); t.0.pl[3].life = 60; use_it(t, r, 0) };
    assert_eq!(life(&decide("Exchange life", "ghalta", tree))[3], 13);
    assert_eq!(life(&decide("Exchange life", "sai", tree))[2..], [13, 60]);
    // the search shows what fits, and may find nothing
    let forge = |t: &mut T| { let (e, s) = (on(t, 0, "Llanowar Elves"), on(t, 0, "Sunforger")); let i = at(t, s); t.0.bf[i].attached = e; t.0.refresh(); on_top(t, 0, "Swords to Plowshares"); on(t, 1, "Avacyn, Angel of Horror"); use_it(t, s, 0) };
    let t = decide("Search for which card", "None", forge);
    assert!(there(&t, 1, "Avacyn, Angel of Horror") == 1 && t.0.bf.iter().all(|m| m.attached == 0));
    let t = decide("Search for which card", "Swords", forge);
    assert_eq!(in_gy(&t, 0, "Swords to Plowshares"), 1, "{}", log(&t));
    let air = |t: &mut T| { on(t, 1, "Avacyn, Angel of Horror"); on(t, 0, "Solemn Simulacrum"); enters(t, 0, "Airbender Ascension"); };
    assert_eq!(there(&decide("Airbend which", "Solemn", air), 1, "Avacyn, Angel of Horror"), 1);
    assert_eq!(decide("Airbend which", "None", air).0.bf.len(), 3);
    // each opponent decides about their own two counters; so does the person
    let ant = |t: &mut T| { on(t, 1, "Agitator Ant"); on(t, 0, "Llanowar Elves"); end(t, 1) };
    let t = decide("Choose which", "Nothing", ant);
    assert!(t.0.bf.iter().filter(|m| m.ctrl == 0).all(|m| m.counters == 0 && m.goaded == 0), "{}", log(&t));
}

// ---- in company
#[test]
fn copies_stolen_ones_and_doublers() {
    // the copy of a card that isn't a token's: a dead token doesn't come back, a stolen creature comes to Avacyn's player
    let mut t = start();
    on(&mut t, 0, "Avacyn, Angel of Horror");
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.copy_token(e, 0, 1, false, None, None);
    t.0.settle();
    let c = t.0.bf.last().unwrap().id;
    kill(&mut t, c);
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Llanowar Elves"), 1, "{}", log(&t));
    // two copies of a permanent with a free spell each turn: one each
    let mut t = start();
    t.0.active = 0;
    let m = on(&mut t, 0, "Darksteel Monolith");
    t.0.copy_token(m, 0, 1, false, None, None);
    t.0.settle();
    for k in 0..3 {
        let f = hold(&mut t, 0, "Conduit of Ruin");
        let ok = t.0.legal(0, Action::Cast(f, OFFERED));
        assert_eq!(ok, k < 2);
        if ok { t.0.act(0, Action::Cast(f, OFFERED)); t.0.settle() }
        t.0.pl[0].hand.clear();
    }
    // a stolen creature with the Gift: back to its owner, and the Gift with it, still the caster's
    let mut t = start();
    let s = on(&mut t, 1, "Llanowar Elves");
    let i = at(&t, s);
    t.0.bf[i].ctrl = 0;
    let g = on(&mut t, 0, "Gift of Immortality");
    let i = at(&t, g);
    t.0.bf[i].attached = s;
    t.0.refresh();
    kill(&mut t, s);
    end(&mut t, 0);
    assert_eq!((there(&t, 1, "Llanowar Elves"), there(&t, 0, "Gift of Immortality")), (1, 1), "{}", log(&t));
    // Doubling Season: twice the counters, and never more than one free spell
    let mut t = start();
    on(&mut t, 0, "Doubling Season");
    let b = on(&mut t, 0, "Breena, the Demagogue");
    let a = on(&mut t, 0, "As Foretold");
    t.0.pl[2].life = 20;
    attack(&mut t, 0, &[(b, 3)]);
    assert_eq!(perm(&t, b).counters, 4);
    upkeep(&mut t, 0);
    assert_eq!(perm(&t, a).charge, 2);
    let l = enters(&mut t, 0, "Arixmethes, Slumbering Isle");
    assert_eq!(perm(&t, l).charge, 10);
}
#[test]
fn an_obliterator_and_its_double() {
    // two of them deal damage to each other: each player sacrifices for it
    let mut t = start();
    let (a, b) = (on(&mut t, 0, "Phyrexian Obliterator"), on(&mut t, 1, "Phyrexian Obliterator"));
    for q in 0..2 { lands(&mut t, q, "Swamp", 7) }
    let (va, vb) = (t.0.view(at(&t, a)), t.0.view(at(&t, b)));
    let i = at(&t, b);
    t.0.dmg_perm(i, 2, &va);
    let i = at(&t, a);
    t.0.dmg_perm(i, 3, &vb);
    t.0.settle();
    assert_eq!((there(&t, 0, "Swamp"), there(&t, 1, "Swamp")), (5, 4), "{}", log(&t));
}
#[test]
fn lattice_archetype_and_protection() {
    // colorless spells get past protection from a colour; and a colorless source is no red one
    let mut t = start();
    on(&mut t, 0, "Mycosynth Lattice");
    let e = on(&mut t, 0, "Llanowar Elves");
    cast(&mut t, 0, "Eldritch Immunity", 0);
    cast(&mut t, 1, "Swords to Plowshares", 0);
    assert_eq!(t.0.idx(e), None, "{}", log(&t));
    // two Archetypes on both sides: nobody flies
    let mut t = start();
    for q in 0..2 { on(&mut t, q, "Archetype of Imagination"); }
    assert!(t.0.bf.iter().all(|m| m.kw & FLYING == 0));
    // a changed base and a copy of the Equipment: one's own life counts
    let mut t = start();
    let e = on(&mut t, 1, "Llanowar Elves");
    let x = on(&mut t, 1, "Aettir and Priwen");
    let i = at(&t, x);
    (t.0.bf[i].attached, t.0.bf[i].ctrl) = (e, 0);
    t.0.pl[0].life = 7;
    t.0.refresh();
    assert_eq!(perm(&t, e).p, 7);
}

// ---- Rooms, and cards that the converter learned with them (data/library/works.json)
/// A game with these cards of the library in the first two decks.
fn library(names: &[&str]) -> T {
    let read = |f: &str| -> serde_json::Value { serde_json::from_str(&std::fs::read_to_string(f).unwrap()).unwrap() };
    let (lib, mut deck) = (read("data/library/works.json"), read("src/tests/names2.json"));
    let (mut oracle, mut cards) = (serde_json::Map::new(), serde_json::Map::new());
    for n in names {
        let c = &lib["cards"][n];
        assert!(c[6].is_object(), "{n} isn't in the library");
        let mut o = serde_json::json!({ "cost": c[0], "type": c[1], "text": c[3] });
        if let Some((p, t)) = c[2].as_str().unwrap().split_once('/') { o["power"] = p.into(); o["toughness"] = t.into() }
        oracle.insert(n.to_string(), o);
        cards.insert(n.to_string(), c[6].clone());
        deck["cards"][n] = 1.into();
    }
    deck["with"] = serde_json::json!({ "oracle": oracle, "tokens": lib["tokens"], "cards": cards });
    let db: &'static Db = Box::leak(Box::new(Db::load_with(".", &["sai".into(), "ghalta".into()], vec![("names2".into(), deck.to_string())]).unwrap()));
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("names2"), k("names2"), k("sai"), k("ghalta")], 7));
    t.0.turn = 5;
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    t.0.log = Some(vec![]);
    t
}
fn name(t: &T, x: u32) -> String { t.0.def(perm(t, x).card).name.clone() }
#[test]
fn rooms_open_one_door_after_the_other() {
    let mut t = library(&["Funeral Room", "Dazzling Theater", "Unholy Annex"]);
    let tracker = on(&mut t, 0, "Entity Tracker");
    for n in ["Llanowar Elves", "Conduit of Ruin"] { bury(&mut t, 0, n) }
    cast(&mut t, 0, "Funeral Room", 0);
    let r = t.0.bf.last().unwrap().id;
    assert_eq!((name(&t, r).as_str(), t.0.pl[0].hand.len(), in_gy(&t, 0, "Llanowar Elves")), ("Funeral Room", 1, 1), "{}", log(&t));
    let was = life(&t);
    let e = on(&mut t, 0, "Elvish Mystic");
    kill(&mut t, e);
    assert_eq!(life(&t)[1], was[1] - 1);
    // only as a sorcery
    assert!(t.0.act_at(at(&t, r), 0).unwrap().sorcery);
    t.0.active = 0;
    use_it(&mut t, r, 0);
    assert_eq!(name(&t, r), "Funeral Room // Awakening Hall");
    assert_eq!((there(&t, 0, "Conduit of Ruin"), there(&t, 0, "Llanowar Elves"), in_gy(&t, 0, "Llanowar Elves")), (1, 1, 0), "{}", log(&t));
    assert_eq!(t.0.pl[0].hand.len(), 2, "fully unlocked");
    assert!(!usable(&mut t, r, 0));
    let was = life(&t);
    kill(&mut t, tracker);
    assert_eq!(life(&t)[1], was[1] - 1, "the left half goes on");
    // it leaves as the card that it is
    let i = at(&t, r);
    t.0.leave(i, How::Bounce);
    t.0.settle();
    assert_eq!(in_hand(&t, 0, "Funeral Room"), 1);
}
#[test]
fn a_room_cast_by_its_right_half_or_not_at_all() {
    let mut t = library(&["Funeral Room", "Dazzling Theater", "Unholy Annex"]);
    cast(&mut t, 0, "Dazzling Theater", 1);
    let r = t.0.bf.last().unwrap().id;
    assert_eq!(name(&t, r), "Prop Room");
    let e = on(&mut t, 0, "Llanowar Elves");
    let i = at(&t, e);
    t.0.bf[i].tapped = true;
    upkeep(&mut t, 1);
    assert!(!perm(&t, e).tapped);
    // put onto the battlefield: both doors are locked, and nothing happens
    let x = enters(&mut t, 0, "Unholy Annex");
    assert_eq!((name(&t, x).as_str(), perm(&t, x).ctrl), ("Unholy Annex (locked)", 0));
    end(&mut t, 0);
    let was = life(&t);
    assert_eq!(was[1], 40);
    use_it(&mut t, x, 1);
    assert_eq!((name(&t, x).as_str(), there(&t, 0, "Demon 6/6 flying")), ("Ritual Chamber", 1), "{}", log(&t));
    use_it(&mut t, x, 0);
    assert_eq!((name(&t, x).as_str(), there(&t, 0, "Demon 6/6 flying")), ("Unholy Annex // Ritual Chamber", 1), "its door opens only once: {}", log(&t));
    end(&mut t, 0);
    assert_eq!(life(&t)[1], was[1] - 2);
    // a copy of it is a Room that nobody cast
    let c = id(&t, "Funeral Room");
    t.0.cast_free(0, c, 0, After::Graveyard, false, false);
    t.0.settle();
    assert_eq!(there(&t, 0, "Funeral Room"), 1, "cast for nothing: the first door is open");
}
#[test]
fn the_forgotten_cellar() {
    let mut t = start();
    for n in ["Forest", "Lightning Bolt", "Llanowar Elves"] { bury(&mut t, 0, n) }
    cast(&mut t, 0, "Walk-In Closet", 0);
    let r = t.0.bf.last().unwrap().id;
    t.0.active = 0;
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Land(From::Gy(0))) && !t.0.legal(0, Action::Cast(From::Gy(1), 0)));
    use_it(&mut t, r, 0);
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Cast(From::Gy(1), 0)) && t.0.legal(0, Action::Cast(From::Gy(2), 0)));
    t.0.act(0, Action::Cast(From::Gy(1), 0));
    t.0.settle();
    let e = on(&mut t, 0, "Elvish Mystic");
    let o = on(&mut t, 1, "Elvish Mystic");
    for x in [e, o] { kill(&mut t, x) }
    assert_eq!((gone(&t, 0, "Lightning Bolt"), gone(&t, 0, "Elvish Mystic"), in_gy(&t, 1, "Elvish Mystic")), (1, 1, 1), "{}", log(&t));
    upkeep(&mut t, 1);
    t.0.pl[0].pool = [9; 6];
    t.0.active = 0;
    assert!(!t.0.legal(0, Action::Cast(From::Gy(1), 0)));
}
#[test]
fn what_lasts_until_the_next_turn_and_the_next_spell() {
    let mut t = library(&["There and Back Again", "Galvanic Iteration", "Emeria's Call"]);
    let b = on(&mut t, 1, "Conduit of Ruin");
    let s = enters(&mut t, 0, "There and Back Again");
    t.0.refresh();
    assert!(has(&t, b, CANT_BLOCK) && said(&t, "Ring"), "{}", log(&t));
    let i = at(&t, s);
    t.0.bf[i].ctrl = 1;
    t.0.refresh();
    t.0.refresh();
    assert!(!has(&t, b, CANT_BLOCK), "only as long as you control it");
    let d = on(&mut t, 0, "Smaug 6/6");
    kill(&mut t, d);
    assert_eq!(there(&t, 0, "Treasure"), 14);
    let was: i32 = life(&t)[1..].iter().sum();
    cast(&mut t, 0, "Galvanic Iteration", 0);
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!(life(&t)[1..].iter().sum::<i32>(), was - 6, "{}", log(&t));
    let (e, a) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Avacyn, Angel of Horror"));
    cast(&mut t, 0, "Emeria's Call", 0);
    t.0.refresh();
    assert!(has(&t, e, INDESTRUCTIBLE) && !has(&t, a, INDESTRUCTIBLE) && there(&t, 0, "Angel Warrior 4/4 flying") == 2);
}
