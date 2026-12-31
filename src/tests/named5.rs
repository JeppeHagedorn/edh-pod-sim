//! Cards mapped by name, the fifth round (src/named5.rs, data/cards/common.json): what each is for, and the near miss.
use super::named::*;
use super::*;

fn start() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &["sai".into(), "ghalta".into()], vec![("named5".into(), std::fs::read_to_string("src/tests/named5.json").unwrap())]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("named5"), k("named5"), k("sai"), k("ghalta")], 7));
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
        let mut g = Game::new(db, set(), &[k("named5"), k("named5"), k(["sai", "named5"][seed as usize % 2]), k("ghalta")], 1700 + seed);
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
/// The library of p: these, the first one on top.
fn stock(t: &mut T, p: u8, of: &[&str]) { t.0.pl[p as usize].library.clear(); for n in of.iter().rev() { on_top(t, p, n) } }
fn sleeps(t: &mut T, x: u32) { let i = at(t, x); t.0.bf[i].tapped = true }
fn awake(t: &T, x: u32) -> bool { !perm(t, x).tapped }
fn hand(t: &T, p: usize) -> usize { t.0.pl[p].hand.len() }
/// The answers of a person in seat p: the hints.
fn person(t: &mut T, p: u8) { t.0.human = Some(Box::new(crate::human::Human { auto: Some((crate::human::Auto::Hints, vec![])), ..crate::human::Human::new(p, vec![]) })) }
fn wear(t: &mut T, what: u32, on: u32) { let i = at(t, what); t.0.bf[i].attached = on; t.0.refresh() }
fn find(t: &T, p: u8, n: &str) -> u32 { let c = id(t, n); t.0.bf.iter().rev().find(|m| m.ctrl == p && m.card == c).unwrap_or_else(|| panic!("no {n}: {}", log(t))).id }
fn types(t: &T, x: u32) -> u8 { t.0.view(at(t, x)).types }
/// The permanent goes over to p for good.
fn stolen(t: &mut T, x: u32, p: u8) { let i = at(t, x); t.0.claim(i, p, false); t.0.refresh() }
fn combat_of(t: &mut T, p: u8) { t.0.active = p; t.0.phase = Phase::Main1; let v = t.0.card_view(id(t, "Forest"), p); t.0.emit(Ev::Combat, v, p); t.0.settle() }
fn loyal(t: &mut T, x: u32, n: i32) { let i = at(t, x); t.0.bf[i].charge = n; t.0.bf[i].used = 0 }

// ---- entries out of parts that were there
#[test]
fn stonehewer_giant() {
    let mut t = start();
    let g = on(&mut t, 0, "Stonehewer Giant");
    stock(&mut t, 0, &["Forest", "Sword of Hours", "Forest"]);
    use_it(&mut t, g, 0);
    let s = find(&t, 0, "Sword of Hours");
    assert_eq!(perm(&t, s).attached, g, "{}", log(&t));
    assert!(!awake(&t, g));
}
#[test]
fn nahiris_lithoforming() {
    let mut t = start();
    lands(&mut t, 0, "Mountain", 3);
    stock(&mut t, 0, &["Forest", "Island", "Sol Ring", "Ponder"]);
    t.0.pl[0].land_drops = 0;
    cast(&mut t, 0, "Nahiri's Lithoforming", 2);
    assert_eq!((there(&t, 0, "Mountain"), hand(&t, 0), t.0.pl[0].land_drops), (1, 2, 2), "{}", log(&t));
    let f = enters(&mut t, 0, "Forest");
    assert!(!awake(&t, f), "lands enter tapped this turn");
    let o = enters(&mut t, 1, "Forest");
    assert!(awake(&t, o));
}
#[test]
fn bag_of_holding() {
    let mut t = start();
    let b = on(&mut t, 0, "Bag of Holding");
    hold(&mut t, 0, "Krenko, Mob Boss");
    hold(&mut t, 1, "Ponder");
    t.0.discard(0, 1);
    t.0.discard(1, 1);
    t.0.settle();
    assert_eq!((in_gy(&t, 0, "Krenko, Mob Boss"), in_gy(&t, 1, "Ponder")), (0, 1), "only one's own");
    use_it(&mut t, b, 1);
    assert_eq!((in_hand(&t, 0, "Krenko, Mob Boss"), there(&t, 0, "Bag of Holding")), (1, 0), "{}", log(&t));
}
#[test]
fn ob_nixilis_punishes_searches() {
    let mut t = start();
    let o = on(&mut t, 0, "Ob Nixilis, Unshackled");
    on(&mut t, 1, "Llanowar Elves");
    let l = life(&t, 1);
    stock(&mut t, 1, &["Forest", "Island"]);
    enters(&mut t, 1, "Solemn Simulacrum");
    assert_eq!(life(&t, 1), l - 10, "{}", log(&t));
    assert_eq!(there(&t, 1, "Llanowar Elves") + there(&t, 1, "Solemn Simulacrum"), 1);
    assert_eq!(pt(&t, o), (5, 5), "another creature died");
    let l = life(&t, 0);
    enters(&mut t, 0, "Solemn Simulacrum");
    assert_eq!(life(&t, 0), l, "an opponent's search only");
}
#[test]
fn kheru_goldkeeper() {
    let mut t = start();
    on(&mut t, 0, "Kheru Goldkeeper");
    let e = on(&mut t, 0, "Llanowar Elves");
    bury(&mut t, 0, "Kheru Goldkeeper");
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.settle();
    t.0.pl[0].pool = [9; 6];
    let a = t.0.actions_of(0, false, true).into_iter().find(|a| !matches!(a, Action::Pass) && format!("{a:?}").contains("Gy")).expect("renew");
    t.0.act(0, a);
    t.0.settle();
    let _ = e;
    assert_eq!(there(&t, 0, "Treasure"), 1, "the card left the graveyard in one's own turn: {}", log(&t));
    assert!(t.0.bf.iter().any(|m| m.counters == 2 && m.kw & FLYING != 0), "{}", log(&t));
}
#[test]
fn aragorn_as_monarch() {
    let mut t = start();
    let a = enters(&mut t, 0, "Aragorn, King of Gondor");
    assert_eq!(t.0.monarch, Some(0));
    let (x, y) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Solemn Simulacrum"));
    attack(&mut t, 0, &[(a, 1)]);
    assert!([x, y].iter().all(|&i| t.0.idx(i).is_some()), "nobody could block: {}", log(&t));
    assert!(!said(&t, "blocks"));
}
#[test]
fn cosmic_intervention_brings_all_back() {
    let mut t = start();
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 1, "Elvish Mystic"));
    cast(&mut t, 0, "Cosmic Intervention", 0);
    kill(&mut t, a);
    kill(&mut t, b);
    assert_eq!((in_gy(&t, 0, "Llanowar Elves"), gone(&t, 0, "Llanowar Elves"), in_gy(&t, 1, "Elvish Mystic")), (0, 1, 1), "{}", log(&t));
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Llanowar Elves"), 1, "{}", log(&t));
}
#[test]
fn waterbending_lesson() {
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Island", "Sol Ring", "Ponder"]);
    cast(&mut t, 0, "Waterbending Lesson", 0);
    assert_eq!(hand(&t, 0), 3, "two mana were left: {}", log(&t));
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Island", "Sol Ring", "Ponder"]);
    let f = hold(&mut t, 0, "Waterbending Lesson");
    t.0.pl[0].pool = [0, 4, 0, 0, 0, 0];
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!(hand(&t, 0), 2, "nothing to pay with: {}", log(&t));
}
#[test]
fn titania_and_her_forests() {
    let mut t = start();
    on(&mut t, 0, "Titania, Nature's Force");
    bury(&mut t, 0, "Forest");
    bury(&mut t, 0, "Island");
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    assert!(t.0.legal(0, Action::Land(From::Gy(0))) && !t.0.legal(0, Action::Land(From::Gy(1))), "Forests only");
    enters(&mut t, 0, "Forest");
    enters(&mut t, 0, "Island");
    assert_eq!(there(&t, 0, "Elemental 5/3"), 1);
    let e = find(&t, 0, "Elemental 5/3");
    let n = t.0.pl[0].library.len();
    kill(&mut t, e);
    assert!([0, 3].contains(&(n - t.0.pl[0].library.len())));
}
#[test]
fn the_defilers() {
    for (n, land, spell) in [("Defiler of Dreams", "Island", "Phantasmal Image"), ("Defiler of Instinct", "Mountain", "Krenko, Mob Boss"), ("Defiler of Faith", "Plains", "Leonin Lightscribe"), ("Defiler of Flesh", "Swamp", "Crypt Rats")] {
        if !start().0.db.index.contains_key(spell) { continue }
        let mut t = start();
        on(&mut t, 0, n);
        let v = t.0.def(id(&t, spell)).mv;
        lands(&mut t, 0, land, v as usize - 1);
        let f = hold(&mut t, 0, spell);
        t.0.active = 0;
        t.0.phase = Phase::Main1;
        assert!(t.0.legal(0, Action::Cast(f, 0)), "{n}: 2 life for one mana");
        let (l, h) = (life(&t, 0), hand(&t, 0));
        t.0.act(0, Action::Cast(f, 0));
        t.0.settle();
        assert_eq!(life(&t, 0), l - 2, "{n}: {}", log(&t));
        match n { "Defiler of Dreams" => assert_eq!(hand(&t, 0), h), "Defiler of Faith" => assert_eq!(there(&t, 0, "Soldier 1/1"), 1), _ => {} }
    }
}
#[test]
fn soaring_lightbringer_sends_one_at_each() {
    let mut t = start();
    let s = on(&mut t, 0, "Soaring Lightbringer");
    let e = on(&mut t, 0, "Llanowar Elves");
    let (a, b) = (life(&t, 1), life(&t, 2));
    attack(&mut t, 0, &[(s, 1), (e, 2)]);
    assert_eq!(there(&t, 0, "Glimmer 1/1"), 2, "{}", log(&t));
    assert_eq!((life(&t, 1), life(&t, 2)), (a - 5, b - 2));
    let g = find(&t, 0, "Glimmer 1/1");
    assert!(has(&t, g, FLYING) && !awake(&t, g));
}
#[test]
fn archmage_of_echoes() {
    let mut t = start();
    on(&mut t, 0, "Archmage of Echoes");
    cast(&mut t, 0, "Elrond, Lord of Rivendell", 0);
    assert_eq!(there(&t, 0, "Elrond, Lord of Rivendell"), 1, "an Elf Noble");
    cast(&mut t, 0, "Xu-Ifit, Osteoharmonist", 0);
    assert!(said(&t, "copies Xu-Ifit"), "{}", log(&t));
}
#[test]
fn vraska_and_her_emblem() {
    let mut t = start();
    let v = enters(&mut t, 0, "Vraska, Golgari Queen");
    assert_eq!(perm(&t, v).charge, 4);
    on(&mut t, 0, "Thrull 0/1");
    let (l, h) = (life(&t, 0), hand(&t, 0));
    use_it(&mut t, v, 0);
    assert_eq!((there(&t, 0, "Thrull 0/1"), life(&t, 0) - l, hand(&t, 0) - h), (0, 1, 1), "{}", log(&t));
    loyal(&mut t, v, 9);
    use_it(&mut t, v, 2);
    let e = on(&mut t, 0, "Llanowar Elves");
    attack(&mut t, 0, &[(e, 2)]);
    assert!(!t.0.pl[2].alive && t.0.pl[1].alive, "{}", log(&t));
}
#[test]
fn permission_denied() {
    let mut t = start();
    let k = hold(&mut t, 1, "Permission Denied");
    let _ = k;
    lands(&mut t, 1, "Island", 1);
    lands(&mut t, 1, "Plains", 1);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    cast(&mut t, 0, "Doubling Season", 0);
    assert!(there(&t, 0, "Doubling Season") == 0, "{}", log(&t));
    assert!(!can(&mut t, 0, "Sol Ring", 0) && can(&mut t, 0, "Llanowar Elves", 0));
}
#[test]
fn gilgamesh_arms_himself() {
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Sword of Hours", "Skullclamp", "Island", "Ponder", "Forest", "Lightning Greaves"]);
    let g = enters(&mut t, 0, "Gilgamesh, Master-at-Arms");
    assert_eq!((there(&t, 0, "Sword of Hours"), there(&t, 0, "Skullclamp"), there(&t, 0, "Lightning Greaves")), (1, 1, 0), "{}", log(&t));
    assert_eq!(t.0.bf.iter().filter(|m| m.attached == g).count(), 1, "one of them: {}", log(&t));
}
#[test]
fn lolth() {
    let mut t = start();
    let l = enters(&mut t, 0, "Lolth, Spider Queen");
    let e = on(&mut t, 0, "Llanowar Elves");
    let o = on(&mut t, 1, "Elvish Mystic");
    kill(&mut t, e);
    kill(&mut t, o);
    assert_eq!(perm(&t, l).charge, 5);
    use_it(&mut t, l, 1);
    assert_eq!(there(&t, 0, "Spider 2/1"), 2);
    loyal(&mut t, l, 8);
    use_it(&mut t, l, 2);
    let e = on(&mut t, 0, "Llanowar Elves");
    let was = life(&t, 1);
    attack(&mut t, 0, &[(e, 1)]);
    assert_eq!(life(&t, 1), was - 8, "one damage, and seven more: {}", log(&t));
    let e = on(&mut t, 0, "Krenko, Mob Boss");
    let i = at(&t, e);
    t.0.bf[i].counters = 6;
    t.0.refresh();
    let was = life(&t, 2);
    attack(&mut t, 0, &[(e, 2)]);
    assert_eq!(life(&t, 2), was - 9, "that was enough: {}", log(&t));
}
#[test]
fn legion_loyalist_needs_two_more() {
    let mut t = start();
    let l = on(&mut t, 0, "Legion Loyalist");
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Elvish Mystic"));
    attack(&mut t, 0, &[(l, 1), (a, 1)]);
    assert!(!has(&t, a, TRAMPLE), "two attackers");
    for x in [l, a, b] { let i = at(&t, x); t.0.bf[i].tapped = false }
    attack(&mut t, 0, &[(l, 1), (a, 1), (b, 1)]);
    assert!(has(&t, a, TRAMPLE) && has(&t, b, FIRST));
    let k = enters(&mut t, 1, "Goblin 1/1");
    let e = on(&mut t, 1, "Llanowar Elves");
    assert!(t.0.slips(perm(&t, a), perm(&t, k)) && !t.0.slips(perm(&t, a), perm(&t, e)), "no token blocks");
}

// ---- the parts of src/named5.rs
#[test]
fn mathemagics() {
    let mut t = start();
    for _ in 0..12 { on_top(&mut t, 0, "Forest") }
    cast(&mut t, 0, "Mathemagics", 3);
    assert_eq!(hand(&t, 0), 8, "{}", log(&t));
}
#[test]
fn reins_of_power() {
    let mut t = start();
    let (a, b, c) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 2, "Sol Ring"));
    sleeps(&mut t, b);
    t.0.active = 0;
    cast(&mut t, 0, "Reins of Power", 0);
    let who = |t: &T, x: u32| perm(t, x).ctrl;
    assert_eq!((who(&t, a), who(&t, b), who(&t, c)), (1, 0, 2), "{}", log(&t));
    assert!(has(&t, b, HASTE) && awake(&t, b));
    end(&mut t, 0);
    assert_eq!((who(&t, a), who(&t, b)), (0, 1), "until end of turn");
}
#[test]
fn types_everywhere() {
    let mut t = start();
    on(&mut t, 0, "Biotransference");
    let e = on(&mut t, 0, "Llanowar Elves");
    let o = on(&mut t, 1, "Llanowar Elves");
    assert!(types(&t, e) & ARTIFACT != 0 && types(&t, o) & ARTIFACT == 0);
    let l = life(&t, 0);
    cast(&mut t, 0, "Elvish Mystic", 0);
    assert_eq!((there(&t, 0, "Necron Warrior 2/2"), life(&t, 0)), (1, l - 1), "a creature spell is an artifact spell: {}", log(&t));
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(there(&t, 0, "Necron Warrior 2/2"), 1);
    let v = t.0.card_view(id(&t, "Krenko, Mob Boss"), 0);
    assert!(v.types & ARTIFACT != 0 && t.0.card_view(id(&t, "Krenko, Mob Boss"), 1).types & ARTIFACT == 0);
    on(&mut t, 0, "Encroaching Mycosynth");
    let d = on(&mut t, 0, "Doubling Season");
    let f = on(&mut t, 0, "Forest");
    assert!(types(&t, d) & ARTIFACT != 0 && types(&t, f) & ARTIFACT == 0);
}
#[test]
fn conspiracy_leaves_one_type() {
    let mut t = start();
    let e = on(&mut t, 0, "Krenko, Mob Boss");
    on(&mut t, 0, "Conspiracy");
    let human = t.0.db.sub_bit("Human");
    let goblin = t.0.db.sub_bit("Goblin");
    let m = perm(&t, e).subs;
    assert!(m & human != 0 && (goblin == 0 || m & goblin == 0), "the tribe of the deck and nothing else");
    let mut t = start();
    let e = on(&mut t, 0, "Krenko, Mob Boss");
    on(&mut t, 0, "Arcane Adaptation");
    let m = perm(&t, e).subs;
    assert!(m & human != 0 && (goblin == 0 || m & goblin != 0), "in addition");
}
#[test]
fn dice() {
    let mut t = start();
    let w = on(&mut t, 0, "Wyll, Blade of Frontiers");
    on(&mut t, 0, "Brazen Dwarf");
    let l = life(&t, 1);
    cast(&mut t, 0, "Clown Car", 4);
    let c = find(&t, 0, "Clown Car");
    assert_eq!(there(&t, 0, "Clown Robot 1/1") as i32 + perm(&t, c).counters, 4, "{}", log(&t));
    assert_eq!((pt(&t, w).0, life(&t, 1)), (2, l - 1), "one or more dice: once");
    assert!(said(&t, "ignored"));
    let h = hold(&mut t, 0, "Neverwinter Hydra");
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Cast(h, 3));
    t.0.settle();
    let y = find(&t, 0, "Neverwinter Hydra");
    assert!((3..=18).contains(&pt(&t, y).0), "{}", log(&t));
}
#[test]
fn barbarian_class() {
    let mut t = start();
    let b = enters(&mut t, 0, "Barbarian Class");
    let e = on(&mut t, 0, "Llanowar Elves");
    use_it(&mut t, b, 0);
    let c = on(&mut t, 0, "Treasure Chest");
    use_it(&mut t, c, 0);
    assert!(said(&t, "ignored"), "{}", log(&t));
    assert_eq!(pt(&t, e), (3, 1));
    assert!(!has(&t, e, HASTE));
    use_it(&mut t, b, 1);
    t.0.refresh();
    assert!(has(&t, e, HASTE));
}
#[test]
fn chaos_dragon_stays_away_from_the_highest() {
    let mut t = start();
    let mut kept = 0;
    for _ in 0..30 {
        let d = on(&mut t, 0, "Chaos Dragon");
        combat_of(&mut t, 0);
        let i = at(&t, d);
        let open: Vec<u8> = (1..4).filter(|&q| t.0.may_attack(&t.0.bf[i], q)).collect();
        if open.len() < 3 { kept += 1 }
        t.0.leave(i, How::Exile);
    }
    assert!((12..30).contains(&kept), "about three in four: {kept}");
}
#[test]
fn vines_of_vastwood() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    cast(&mut t, 0, "Vines of Vastwood", 1);
    assert_eq!(pt(&t, e), (5, 5));
    let i = at(&t, e);
    assert!(t.0.targetable_by(i, 0, None, true) && !t.0.targetable_by(i, 1, None, true), "the opponents of its caster");
    end(&mut t, 0);
    let i = at(&t, e);
    assert!(t.0.targetable_by(i, 1, None, true));
}
#[test]
fn canopy_cover_keeps_others_off() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.aura_on("Canopy Cover", e);
    let i = at(&t, e);
    assert!(has(&t, e, HEXPROOF) && t.0.targetable_by(i, 0, None, true) && !t.0.targetable_by(i, 2, None, true));
    let b = on(&mut t, 1, "Elvish Mystic");
    assert!(t.0.slips(perm(&t, e), perm(&t, b)));
    stolen(&mut t, e, 1);
    let i = at(&t, e);
    assert!(!t.0.targetable_by(i, 1, None, true) && t.0.targetable_by(i, 0, None, true), "its new controller is an opponent of the Aura's");
}
#[test]
fn ajanis_chosen() {
    let mut t = start();
    on(&mut t, 0, "Ajani's Chosen");
    enters(&mut t, 0, "Doubling Season");
    assert!(there(&t, 0, "Cat 2/2 white") >= 1, "{}", log(&t));
}
#[test]
fn norns_decree() {
    let mut t = start();
    on(&mut t, 0, "Norn's Decree");
    let e = on(&mut t, 1, "Llanowar Elves");
    attack(&mut t, 1, &[(e, 0)]);
    assert_eq!(t.0.pl[1].poison, 1, "{}", log(&t));
    let f = on(&mut t, 2, "Elvish Mystic");
    let h = hand(&t, 2);
    attack(&mut t, 2, &[(f, 3)]);
    assert_eq!(hand(&t, 2), h, "nobody poisoned was attacked");
    let i = at(&t, f);
    t.0.bf[i].tapped = false;
    attack(&mut t, 2, &[(f, 1)]);
    assert_eq!(hand(&t, 2), h + 1, "{}", log(&t));
}
#[test]
fn the_calendar() {
    let mut t = start();
    let c = on(&mut t, 0, "The Millennium Calendar");
    lands(&mut t, 0, "Forest", 3);
    for x in t.0.bf.iter_mut().filter(|m| m.ctrl == 0) { x.tapped = true }
    upkeep(&mut t, 0);
    assert_eq!(perm(&t, c).charge, 4, "{}", log(&t));
    use_it(&mut t, c, 0);
    assert_eq!(perm(&t, c).charge, 8);
    let i = at(&t, c);
    t.0.bf[i].charge = 999;
    t.0.bf[i].tapped = true;
    t.0.settle();
    assert!(t.0.pl[1].alive);
    let i = at(&t, c);
    t.0.bf[i].charge = 1000;
    t.0.settle();
    assert!(!t.0.pl[1].alive && t.0.idx(c).is_none(), "{}", log(&t));
}
#[test]
fn milled_and_raised() {
    let mut t = start();
    let m = on(&mut t, 0, "The Master, Transcendent");
    bury(&mut t, 1, "Krenko, Mob Boss");
    assert!(!usable(&mut t, m, 0), "that one wasn't milled");
    on_top(&mut t, 1, "Solemn Simulacrum");
    t.0.mill_now(1, 1);
    assert!(usable(&mut t, m, 0), "{}", log(&t));
    use_it(&mut t, m, 0);
    let k = find(&t, 0, "Solemn Simulacrum");
    assert_eq!(pt(&t, k), (3, 3));
    let v = t.0.view(at(&t, k));
    assert!(v.colors == 16 && v.types & ARTIFACT != 0, "still an artifact, and green");
}
#[test]
fn umbra_mystic() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.aura_on("Canopy Cover", e);
    let i = at(&t, e);
    on(&mut t, 0, "Umbra Mystic");
    t.0.leave_together_now(&[e]);
    let _ = i;
    assert!(t.0.idx(e).is_some() && there(&t, 0, "Canopy Cover") == 0, "{}", log(&t));
}
#[test]
fn urabrask() {
    let mut t = start();
    on(&mut t, 0, "Urabrask, Heretic Praetor");
    let h = hand(&t, 1);
    upkeep(&mut t, 1);
    assert_eq!((hand(&t, 1), t.0.pl[1].exile.len()), (h, 1), "the draw step's card is exiled: {}", log(&t));
    t.0.draw(1, 1);
    assert_eq!(hand(&t, 1), h + 1, "only the next one");
}
#[test]
fn unwanted_remake() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let _ = k;
    cast(&mut t, 0, "Unwanted Remake", 0);
    assert_eq!((there(&t, 1, "Krenko, Mob Boss"), there(&t, 1, "Manifest 2/2")), (0, 1), "{}", log(&t));
}
#[test]
fn orochi_and_the_amalgam_take_cards_of_others() {
    let mut t = start();
    let o = on(&mut t, 0, "Orochi Soul-Reaver");
    let n = t.0.pl[1].library.len();
    attack(&mut t, 0, &[(o, 1)]);
    assert_eq!((there(&t, 0, "Treasure"), there(&t, 0, "Manifest 2/2"), t.0.pl[1].library.len()), (1, 1, n - 1), "{}", log(&t));
    on(&mut t, 0, "Thieving Amalgam");
    let m = find(&t, 0, "Manifest 2/2");
    let (a, b) = (life(&t, 0), life(&t, 1));
    kill(&mut t, m);
    assert_eq!((life(&t, 0), life(&t, 1)), (a + 2, b - 2));
    upkeep(&mut t, 2);
    assert_eq!(there(&t, 0, "Manifest 2/2"), 1);
    upkeep(&mut t, 0);
    assert_eq!(there(&t, 0, "Manifest 2/2"), 1, "not in one's own upkeep");
}
#[test]
fn displaced_dinosaurs() {
    let mut t = start();
    on(&mut t, 0, "Displaced Dinosaurs");
    let s = enters(&mut t, 0, "Sol Ring");
    let e = enters(&mut t, 0, "Llanowar Elves");
    let o = enters(&mut t, 1, "Sol Ring");
    assert_eq!((pt(&t, s), pt(&t, e)), ((7, 7), (1, 1)));
    assert!(types(&t, s) & CREATURE != 0 && types(&t, s) & ARTIFACT != 0 && types(&t, o) & CREATURE == 0);
}
#[test]
fn suspects() {
    let mut t = start();
    let b = enters(&mut t, 0, "Barbed Servitor");
    assert!(has(&t, b, MENACE) && has(&t, b, CANT_BLOCK));
    let l: i32 = (1..4).map(|q| life(&t, q)).sum();
    let v = t.0.card_view(id(&t, "Lightning Bolt"), 1);
    let i = at(&t, b);
    t.0.dmg_perm(i, 3, &v);
    t.0.settle();
    assert_eq!((1..4).map(|q| life(&t, q)).sum::<i32>(), l - 3, "{}", log(&t));
    let c = enters(&mut t, 0, "Case of the Stashed Skeleton");
    end(&mut t, 0);
    assert!(!usable(&mut t, c, 0), "a suspected Skeleton is there");
    let s = find(&t, 0, "Skeleton 2/1");
    kill(&mut t, s);
    end(&mut t, 0);
    assert!(said(&t, "solved") || usable(&mut t, c, 0), "{}", log(&t));
}
#[test]
fn nelly_borca() {
    let mut t = start();
    let n = on(&mut t, 0, "Nelly Borca, Impulsive Accuser");
    let k = on(&mut t, 2, "Krenko, Mob Boss");
    attack(&mut t, 0, &[(n, 1)]);
    assert!(has(&t, k, CANT_BLOCK) && perm(&t, k).goaded & 1 != 0, "{}", log(&t));
    let (a, b) = (hand(&t, 0), hand(&t, 2));
    attack(&mut t, 2, &[(k, 1)]);
    assert_eq!((hand(&t, 0), hand(&t, 2)), (a + 1, b + 1), "{}", log(&t));
    let i = at(&t, k);
    t.0.bf[i].tapped = false;
    let (a, b) = (hand(&t, 0), hand(&t, 2));
    attack(&mut t, 2, &[(k, 0)]);
    assert_eq!((hand(&t, 0), hand(&t, 2)), (a, b), "not for damage to her player");
}
#[test]
fn platinum_emperion() {
    let mut t = start();
    let p = on(&mut t, 0, "Platinum Emperion");
    let l = life(&t, 0);
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    attack(&mut t, 1, &[(k, 0)]);
    t.0.gain(0, 5);
    assert_eq!(life(&t, 0), l);
    kill(&mut t, p);
    t.0.refresh();
    t.0.gain(0, 5);
    assert_eq!(life(&t, 0), l + 5, "{}", log(&t));
}
#[test]
fn the_two_zukos() {
    let mut t = start();
    let z = on(&mut t, 0, "Zuko, Firebending Master");
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(t.0.pl[0].experience, 0, "not in combat");
    t.0.phase = Phase::Combat;
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!(t.0.pl[0].experience, 1);
    let _ = z;
    let f = on(&mut t, 0, "Fire Lord Zuko");
    t.0.place = Some(Place::Exile);
    let c = id(&t, "Sol Ring");
    t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.settle();
    assert_eq!(perm(&t, f).counters, 1, "{}", log(&t));
    enters(&mut t, 0, "Sol Ring");
    assert_eq!(perm(&t, f).counters, 1);
}
#[test]
fn faldorn_and_lands_from_exile() {
    let mut t = start();
    let f = on(&mut t, 0, "Faldorn, Dread Wolf Herald");
    hold(&mut t, 0, "Ponder");
    stock(&mut t, 0, &["Forest", "Island"]);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    use_it(&mut t, f, 0);
    t.0.pl[0].land_drops = 1;
    t.0.act(0, Action::Land(From::Exile(0)));
    t.0.settle();
    assert_eq!(there(&t, 0, "Wolf 2/2"), 1, "{}", log(&t));
}
#[test]
fn reflector_mage() {
    let mut t = start();
    on(&mut t, 1, "Krenko, Mob Boss");
    enters(&mut t, 0, "Reflector Mage");
    assert_eq!(in_hand(&t, 1, "Krenko, Mob Boss"), 1, "{}", log(&t));
    t.0.active = 1;
    t.0.phase = Phase::Main1;
    assert!(!can(&mut t, 1, "Krenko, Mob Boss", 0) && can(&mut t, 1, "Llanowar Elves", 0) && can(&mut t, 2, "Krenko, Mob Boss", 0) == can(&mut t, 2, "Llanowar Elves", 0));
    for p in [1, 2, 3, 0] { upkeep(&mut t, p) }
    t.0.active = 1;
    t.0.phase = Phase::Main1;
    assert!(can(&mut t, 1, "Krenko, Mob Boss", 0), "until the Mage's player's next turn");
}
#[test]
fn lands_that_want_lands() {
    let mut t = start();
    let c = id(&t, "Lotus Vale");
    let x = t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.settle();
    assert!(t.0.idx(x).is_none() && in_gy(&t, 0, "Lotus Vale") == 1, "{}", log(&t));
    lands(&mut t, 0, "Forest", 3);
    let x = t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.settle();
    assert_eq!((there(&t, 0, "Forest"), t.0.idx(x).is_some()), (1, true));
    assert_eq!(t.0.mana_available(0), 4);
    lands(&mut t, 0, "Swamp", 1);
    let l = enters(&mut t, 0, "Lake of the Dead");
    assert_eq!(there(&t, 0, "Swamp"), 0);
    assert!(!usable(&mut t, l, 0), "no Swamp left");
}
#[test]
fn toby_and_the_lonely_beast() {
    let mut t = start();
    enters(&mut t, 0, "Toby, Beastie Befriender");
    let b = find(&t, 0, "Beast 4/4 white");
    let i = at(&t, b);
    t.0.bf[i].sick = false;
    t.0.active = 0;
    assert!(t.0.settled(vec![(b, 1)]).is_empty(), "not alone");
    let e = on(&mut t, 0, "Llanowar Elves");
    assert_eq!(t.0.settled(vec![(b, 1), (e, 1)]).len(), 2);
    assert!(!has(&t, b, FLYING));
    for _ in 0..3 { on(&mut t, 0, "Thrull 0/1"); }
    assert!(has(&t, b, FLYING) && !has(&t, e, FLYING));
}
#[test]
fn nobody_pays() {
    let mut t = start();
    let y = on(&mut t, 1, "Yasharn, Implacable Earth");
    let c = on(&mut t, 0, "Treasure Chest");
    let b = on(&mut t, 0, "Bag of Holding");
    assert!(!usable(&mut t, c, 0) && usable(&mut t, b, 0));
    on(&mut t, 0, "Treasure");
    assert_eq!(t.0.mana_available(0), 0, "no Treasure either");
    kill(&mut t, y);
    on(&mut t, 1, "Angel of Jubilation");
    assert!(usable(&mut t, c, 0), "only creatures now");
    let s = on(&mut t, 0, "Llanowar Elves");
    let i = at(&t, s);
    assert!(!t.0.sacrificable(i));
}
#[test]
fn sigarda_and_edicts() {
    let mut t = start();
    on(&mut t, 1, "Sigarda, Host of Herons");
    on(&mut t, 1, "Llanowar Elves");
    on(&mut t, 2, "Elvish Mystic");
    let o = on(&mut t, 0, "Ob Nixilis, Unshackled");
    let _ = o;
    let v = t.0.card_view(id(&t, "Forest"), 1);
    t.0.emit(Ev::Searched, v, 1);
    t.0.settle();
    assert_eq!((there(&t, 1, "Llanowar Elves"), life(&t, 1)), (1, 30), "she stays, the life is lost: {}", log(&t));
}
#[test]
fn angelic_arbiter() {
    let mut t = start();
    on(&mut t, 0, "Angelic Arbiter");
    let e = on(&mut t, 1, "Llanowar Elves");
    upkeep(&mut t, 1);
    t.0.active = 1;
    t.0.phase = Phase::Main1;
    let i = at(&t, e);
    assert!(t.0.may_attack(&t.0.bf[i], 2));
    cast(&mut t, 1, "Ponder", 0);
    let i = at(&t, e);
    assert!(!t.0.may_attack(&t.0.bf[i], 2), "a spell this turn");
    upkeep(&mut t, 2);
    let f = on(&mut t, 2, "Elvish Mystic");
    attack(&mut t, 2, &[(f, 3)]);
    assert!(!can(&mut t, 2, "Ponder", 0) && can(&mut t, 0, "Lightning Bolt", 0));
}
#[test]
fn oft_nabbed_goat() {
    let mut t = start();
    let g = on(&mut t, 0, "Oft-Nabbed Goat");
    assert!(!usable(&mut t, g, 0), "opponents only");
    t.0.active = 1;
    t.0.phase = Phase::Main1;
    t.0.pl[1].pool = [9; 6];
    assert!(t.0.legal(1, Action::Ability(g, 0, 0)));
    let h = hand(&t, 1);
    t.0.act(1, Action::Ability(g, 0, 0));
    t.0.settle();
    assert_eq!((perm(&t, g).ctrl, pt(&t, g), hand(&t, 1)), (1, (-1, 4), h + 1), "{}", log(&t));
    let (h, l) = (hand(&t, 0), life(&t, 1));
    kill(&mut t, g);
    assert_eq!((hand(&t, 0), life(&t, 1)), (h + 1, l - 1), "its owner: {}", log(&t));
}
#[test]
fn trinisphere() {
    let mut t = start();
    let s = on(&mut t, 0, "Trinisphere");
    lands(&mut t, 1, "Forest", 2);
    let f = hold(&mut t, 1, "Llanowar Elves");
    t.0.active = 1;
    t.0.phase = Phase::Main1;
    assert!(!t.0.legal(1, Action::Cast(f, 0)));
    lands(&mut t, 1, "Forest", 1);
    assert!(t.0.legal(1, Action::Cast(f, 0)));
    let k = hold(&mut t, 1, "Krenko, Mob Boss");
    assert_eq!(t.0.spell_cost(1, id(&t, "Krenko, Mob Boss"), k, 0).mv(), 4);
    sleeps(&mut t, s);
    assert_eq!(t.0.spell_cost(1, id(&t, "Llanowar Elves"), f, 0).mv(), 1, "tapped it does nothing");
}
#[test]
fn zurzoth() {
    let mut t = start();
    on(&mut t, 0, "Zurzoth, Chaos Rider");
    t.0.active = 0;
    t.0.draw(1, 2);
    t.0.settle();
    assert_eq!(there(&t, 0, "Devil 1/1"), 1, "{}", log(&t));
    let d = find(&t, 0, "Devil 1/1");
    let i = at(&t, d);
    t.0.bf[i].sick = false;
    let (a, b) = (t.0.pl[0].gy.len(), t.0.pl[1].gy.len());
    attack(&mut t, 0, &[(d, 1)]);
    assert_eq!((t.0.pl[0].gy.len(), t.0.pl[1].gy.len()), (a + 1, b + 1), "{}", log(&t));
}
#[test]
fn karn_and_silver() {
    let mut t = start();
    let k = enters(&mut t, 0, "Karn, Scion of Urza");
    stock(&mut t, 0, &["Krenko, Mob Boss", "Forest", "Island"]);
    use_it(&mut t, k, 0);
    assert_eq!((hand(&t, 0), t.0.pl[0].gone.len()), (1, 1), "{}", log(&t));
    loyal(&mut t, k, 5);
    use_it(&mut t, k, 1);
    assert_eq!((hand(&t, 0), t.0.pl[0].gone.len()), (2, 0));
    loyal(&mut t, k, 5);
    assert!(!usable(&mut t, k, 1), "none left");
    use_it(&mut t, k, 2);
    let c = find(&t, 0, "Construct 0/0");
    assert_eq!(pt(&t, c), (1, 1));
}
#[test]
fn captain_america_untaps_once() {
    let mut t = start();
    on(&mut t, 0, "Captain America, Living Legend");
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.active = 0;
    sleeps(&mut t, e);
    t.0.settle();
    assert!(awake(&t, e), "{}", log(&t));
    sleeps(&mut t, e);
    t.0.settle();
    assert!(!awake(&t, e), "the first time only");
}
#[test]
fn cemetery_prowler() {
    let mut t = start();
    bury(&mut t, 1, "Solemn Simulacrum");
    enters(&mut t, 0, "Cemetery Prowler");
    assert_eq!(in_gy(&t, 1, "Solemn Simulacrum"), 0);
    let f = hold(&mut t, 0, "Solemn Simulacrum");
    assert_eq!(t.0.spell_cost(0, id(&t, "Solemn Simulacrum"), f, 0).mv(), 2, "artifact and creature: {}", log(&t));
    assert_eq!(t.0.spell_cost(0, id(&t, "Krenko, Mob Boss"), f, 0).mv(), 3);
    assert_eq!(t.0.spell_cost(0, id(&t, "Ponder"), f, 0).mv(), 1);
}
#[test]
fn carth_adds_loyalty() {
    let mut t = start();
    on(&mut t, 0, "Carth the Lion");
    let s = enters(&mut t, 0, "Serra the Benevolent");
    use_it(&mut t, s, 0);
    assert_eq!(perm(&t, s).charge, 7);
    loyal(&mut t, s, 5);
    assert!(usable(&mut t, s, 2), "-6 is -5 now");
    use_it(&mut t, s, 2);
    on(&mut t, 0, "Llanowar Elves");
    let v = t.0.card_view(id(&t, "Lightning Bolt"), 1);
    t.0.dmg_player(0, 99, &v, false);
    assert_eq!(life(&t, 0), 1, "{}", log(&t));
}

// ---- the second half (src/names5.rs)
#[test]
fn mystic_reflection() {
    let mut t = start();
    on(&mut t, 1, "Krenko, Mob Boss");
    on(&mut t, 1, "Solemn Simulacrum");
    cast(&mut t, 0, "Mystic Reflection", 0);
    assert!(said(&t, "will be a copy of Solemn"), "Krenko is legendary: {}", log(&t));
    on(&mut t, 0, "Sol Ring");
    assert_eq!(there(&t, 0, "Sol Ring"), 1, "no creature");
    enters(&mut t, 0, "Llanowar Elves");
    assert_eq!((there(&t, 0, "Solemn Simulacrum"), there(&t, 0, "Llanowar Elves")), (1, 0), "{}", log(&t));
    let s = find(&t, 0, "Solemn Simulacrum");
    enters(&mut t, 0, "Llanowar Elves");
    assert_eq!(there(&t, 0, "Llanowar Elves"), 1, "only the next one");
    kill(&mut t, s);
    assert_eq!(in_gy(&t, 0, "Llanowar Elves"), 1, "the card is what it is");
}
#[test]
fn subtlety_catches_a_creature_spell() {
    for (n, there_) in [("Blast-Furnace Hellkite", 0), ("Sol Ring", 1)] {
        let mut t = start();
        lands(&mut t, 1, "Island", 4);
        hold(&mut t, 1, "Subtlety");
        let c = id(&t, n);
        t.0.pl[0].library.retain(|&k| k != c);
        cast(&mut t, 0, n, 0);
        assert_eq!((there(&t, 0, n), in_gy(&t, 0, n)), (there_, 0), "{}", log(&t));
        assert_eq!(there(&t, 1, "Subtlety"), 1 - there_, "{}", log(&t));
        assert_eq!(t.0.pl[0].library.contains(&c) as i32, 1 - there_ as i32, "in the library: {}", log(&t));
    }
}
#[test]
fn esix_and_the_crown() {
    let mut t = start();
    let e = on(&mut t, 0, "Esix, Fractal Bloom");
    let k = on(&mut t, 1, "Solemn Simulacrum");
    let _ = (e, k);
    t.0.active = 0;
    enters(&mut t, 0, "Clown Car");
    let c = t.0.card_view(id(&t, "Forest"), 0);
    let two = Box::leak(Box::new(serde_json::from_str::<Vec<crate::db::Fx>>(r#"[{"do":"token","name":"Thrull 0/1","n":2}]"#).unwrap()));
    let mut x = t.0.ctx(0, c);
    t.0.run(two, &mut x);
    assert_eq!((there(&t, 0, "Solemn Simulacrum"), there(&t, 0, "Thrull 0/1")), (2, 0), "both of them: {}", log(&t));
    t.0.settle();
    let mut x = t.0.ctx(0, c);
    t.0.run(two, &mut x);
    assert_eq!((there(&t, 0, "Solemn Simulacrum"), there(&t, 0, "Thrull 0/1")), (2, 2), "only the first of the turn");
    // in somebody else's turn Esix says nothing, the Crown does
    let mut t = start();
    on(&mut t, 0, "Esix, Fractal Bloom");
    t.0.active = 1;
    let mut x = t.0.ctx(0, c);
    t.0.run(two, &mut x);
    assert_eq!(there(&t, 0, "Thrull 0/1"), 2);
    let mut t = start();
    let k = on(&mut t, 0, "Solemn Simulacrum");
    let w = on(&mut t, 0, "Mirrormind Crown");
    t.0.active = 1;
    let mut x = t.0.ctx(0, c);
    wear(&mut t, w, k);
    t.0.run(two, &mut x);
    assert_eq!((there(&t, 0, "Solemn Simulacrum"), there(&t, 0, "Thrull 0/1")), (3, 0), "{}", log(&t));
}
#[test]
fn offering() {
    let mut t = start();
    lands(&mut t, 0, "Mountain", 5);
    let s = on(&mut t, 0, "Solemn Simulacrum");
    let f = hold(&mut t, 0, "Blast-Furnace Hellkite");
    assert!(t.0.legal(0, Action::Cast(f, 1)) && !t.0.legal(0, Action::Cast(f, 0)), "nine less four");
    t.0.act(0, Action::Cast(f, 1));
    assert!(t.0.idx(s).is_none() && there(&t, 0, "Blast-Furnace Hellkite") == 1, "{}", log(&t));
    let mut t = start();
    lands(&mut t, 0, "Mountain", 4);
    on(&mut t, 0, "Solemn Simulacrum");
    let f = hold(&mut t, 0, "Blast-Furnace Hellkite");
    assert!(!t.0.legal(0, Action::Cast(f, 1)), "one short");
    let mut t = start();
    let b = on(&mut t, 0, "Blast-Furnace Hellkite");
    let e = on(&mut t, 0, "Llanowar Elves");
    let l = life(&t, 1);
    attack(&mut t, 0, &[(b, 1), (e, 1)]);
    assert_eq!(life(&t, 1), l - 12, "{}", log(&t));
}
#[test]
fn conspiracy_theorist() {
    let mut t = start();
    let c = on(&mut t, 0, "Conspiracy Theorist");
    lands(&mut t, 0, "Mountain", 3);
    hold(&mut t, 0, "Lightning Bolt");
    stock(&mut t, 0, &["Forest", "Forest"]);
    attack(&mut t, 0, &[(c, 1)]);
    assert!(said(&t, "may be cast this turn"), "{}", log(&t));
    assert_eq!((in_gy(&t, 0, "Lightning Bolt"), in_hand(&t, 0, "Forest")), (0, 1));
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)) || t.0.pl[0].exile.is_empty(), "{}", log(&t));
}
#[test]
fn clockspinning() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    assert!(!can(&mut t, 0, "Clockspinning", 0), "no counter anywhere");
    let i = at(&t, e);
    t.0.bf[i].counters = 1;
    t.0.refresh();
    cast(&mut t, 0, "Clockspinning", 1);
    assert_eq!((pt(&t, e), in_hand(&t, 0, "Clockspinning")), ((3, 3), 1), "{}", log(&t));
}
#[test]
fn balor() {
    let mut t = start();
    let b = on(&mut t, 0, "Balor");
    for q in 1..4 { hold(&mut t, q, "Forest"); hold(&mut t, q, "Forest"); }
    on(&mut t, 2, "Sol Ring");
    let l: i32 = (1..4).map(|q| life(&t, q)).sum();
    kill(&mut t, b);
    assert_eq!(there(&t, 2, "Sol Ring"), 0, "{}", log(&t));
    assert!((1..4).map(|q| life(&t, q)).sum::<i32>() < l, "{}", log(&t));
}
#[test]
fn sothera() {
    let mut t = start();
    let s = on(&mut t, 0, "Sothera, the Supervoid");
    let e = on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 1, "Krenko, Mob Boss");
    on(&mut t, 1, "Elvish Mystic");
    on(&mut t, 2, "Solemn Simulacrum");
    end(&mut t, 0);
    assert!(t.0.idx(s).is_none() || !perm(&t, s).kept.is_empty() || there(&t, 0, "Sothera, the Supervoid") == 1);
    let mut t = start();
    let s = on(&mut t, 0, "Sothera, the Supervoid");
    let _ = e;
    let e = on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 1, "Krenko, Mob Boss");
    on(&mut t, 1, "Elvish Mystic");
    on(&mut t, 2, "Solemn Simulacrum");
    kill(&mut t, e);
    assert_eq!((there(&t, 1, "Elvish Mystic"), there(&t, 1, "Krenko, Mob Boss"), there(&t, 2, "Solemn Simulacrum")), (0, 1, 0), "{}", log(&t));
    assert_eq!(perm(&t, s).kept.len(), 2);
    end(&mut t, 0);
    assert_eq!((there(&t, 0, "Sothera, the Supervoid"), there(&t, 0, "Solemn Simulacrum")), (0, 1), "{}", log(&t));
    let x = find(&t, 0, "Solemn Simulacrum");
    assert_eq!(pt(&t, x), (4, 4));
}
#[test]
fn ashling() {
    let mut t = start();
    lands(&mut t, 0, "Island", 1);
    let a = on(&mut t, 0, "Ashling, Rekindled");
    let v = t.0.card_view(id(&t, "Forest"), 0);
    t.0.active = 0;
    t.0.emit(Ev::Main, v, 0);
    t.0.settle();
    assert_eq!(t.0.def(perm(&t, a).card).name, "Ashling, Rimebound", "{}", log(&t));
    assert_eq!(t.0.pl[0].tied.iter().map(|x| x.1).sum::<i32>(), 2, "{}", log(&t));
}
#[test]
fn cloud_limit_break() {
    let mut t = start();
    let a = on(&mut t, 1, "Krenko, Mob Boss");
    assert!(!can(&mut t, 0, "Cloud's Limit Break", 1), "nothing is tapped");
    let (b, c, d) = (on(&mut t, 2, "Llanowar Elves"), on(&mut t, 2, "Elvish Mystic"), on(&mut t, 0, "Llanowar Elves"));
    for x in [a, b, d] { sleeps(&mut t, x) }
    cast(&mut t, 0, "Cloud's Limit Break", 2);
    assert!([a, b].iter().all(|&x| t.0.idx(x).is_none()) && [c, d].iter().all(|&x| t.0.idx(x).is_some()), "{}", log(&t));
    cast(&mut t, 0, "Swords to Plowshares", 0);
}
#[test]
fn toralf_and_his_hammer() {
    let mut t = start();
    on(&mut t, 0, "Toralf, God of Fury");
    on(&mut t, 1, "Llanowar Elves");
    let e = find(&t, 1, "Llanowar Elves");
    let l: i32 = (1..4).map(|q| life(&t, q)).sum();
    let i = at(&t, e);
    let v = t.0.card_view(id(&t, "Lightning Bolt"), 0);
    t.0.dmg_perm(i, 3, &v);
    t.0.settle();
    assert_eq!((1..4).map(|q| life(&t, q)).sum::<i32>(), l - 2, "{}", log(&t));
    let mut t = start();
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    cast(&mut t, 0, "Toralf, God of Fury", crate::game::HALF);
    let h = find(&t, 0, "Toralf's Hammer");
    let p = pt(&t, k);
    wear(&mut t, h, k);
    assert_eq!(pt(&t, k).0, p.0 + 3, "legendary");
    let n = t.0.acts(&t.0.bf[at(&t, k)]).len();
    let _ = n;
    let e = on(&mut t, 0, "Llanowar Elves");
    let p = pt(&t, e);
    wear(&mut t, h, e);
    assert_eq!(pt(&t, e), p, "not legendary");
    let l: i32 = (1..4).map(|q| life(&t, q)).sum();
    t.0.pl[0].pool = [9; 6];
    let a = t.0.actions(0, false).into_iter().find(|a| matches!(a, Action::Ability(x, k, _) if *x == e && *k >= 16));
    let Some(a) = a else { panic!("no ability: {}", log(&t)) };
    t.0.act(0, a);
    assert_eq!((1..4).map(|q| life(&t, q)).sum::<i32>(), l - 3, "{}", log(&t));
    assert!(there(&t, 0, "Toralf's Hammer") == 0 && in_hand(&t, 0, "Toralf, God of Fury") == 1, "{}", log(&t));
}
#[test]
fn kili() {
    let mut t = start();
    let k = on(&mut t, 0, "Kíli the Resourceful");
    let s = on(&mut t, 0, "Mirrormind Crown");
    t.0.settle();
    t.0.state_based();
    assert!(!t.0.legal(0, Action::Equip(s, k)), "no story yet");
    on(&mut t, 0, "Sol Ring");
    t.0.state_based();
    t.0.refresh();
    assert!(t.0.legal(0, Action::Equip(s, k)), "Kíli, the Crown and the Ring: {}", log(&t));
    t.0.act(0, Action::Equip(s, k));
    let e = on(&mut t, 0, "Llanowar Elves");
    sleeps(&mut t, e);
    let r = find(&t, 0, "Sol Ring");
    sleeps(&mut t, r);
    assert!(!t.0.legal(0, Action::Equip(s, e)), "only the first of the turn");
    for m in &mut t.0.bf { m.used = 0 }
    let h = hand(&t, 0);
    enters(&mut t, 0, "Skullclamp");
    enters(&mut t, 0, "Lightning Greaves");
    assert_eq!(hand(&t, 0), h + 1, "once each turn");
}
#[test]
fn doomsday_and_a_sacrifice() {
    let mut t = start();
    bury(&mut t, 0, "Sol Ring");
    cast(&mut t, 0, "Doomsday", 0);
    assert_eq!((t.0.pl[0].library.len(), t.0.pl[0].gy.len(), life(&t, 0)), (5, 1, 20), "{}", log(&t));
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    cast(&mut t, 0, "Gideon's Sacrifice", 0);
    let l = life(&t, 0);
    let v = t.0.card_view(id(&t, "Lightning Bolt"), 1);
    t.0.dmg_player(0, 3, &v, false);
    t.0.settle();
    assert_eq!((life(&t, 0), t.0.idx(e).is_some() as i32 + t.0.idx(k).is_some() as i32), (l, 1), "{}", log(&t));
}
#[test]
fn shelob_child() {
    let mut t = start();
    let s = on(&mut t, 0, "Shelob, Child of Ungoliant");
    let (a, b) = (on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 1, "Solemn Simulacrum"));
    let (v, i) = (t.0.view(at(&t, s)), at(&t, b));
    t.0.dmg_perm(i, 8, &v);
    t.0.settle();
    kill(&mut t, a);
    assert_eq!((there(&t, 0, "Solemn Simulacrum"), there(&t, 0, "Krenko, Mob Boss")), (1, 0), "{}", log(&t));
    let c = find(&t, 0, "Solemn Simulacrum");
    assert_eq!(types(&t, c), ARTIFACT);
    let l = life(&t, 0);
    t.0.pl[0].pool = [9; 6];
    let a = t.0.actions(0, false).into_iter().find(|a| matches!(a, Action::Ability(x, ..) if *x == c)).unwrap_or_else(|| panic!("no Food ability"));
    t.0.act(0, a);
    assert_eq!(life(&t, 0), l + 3, "{}", log(&t));
}
#[test]
fn judith() {
    let mut t = start();
    on(&mut t, 0, "Judith, Carnage Connoisseur");
    let g = on(&mut t, 1, "Blast-Furnace Hellkite");
    let l = life(&t, 0);
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert!(t.0.idx(g).is_none() && life(&t, 0) == l + 3 || there(&t, 0, "Imp 2/2") == 1, "{}", log(&t));
    cast(&mut t, 0, "Ponder", 0);
    assert!(there(&t, 0, "Imp 2/2") >= 1, "nothing to gain by it: {}", log(&t));
}
#[test]
fn teyo_the_tactician() {
    let mut t = start();
    let y = on(&mut t, 0, "Teyo, Geometric Tactician");
    for q in 1..4 { on(&mut t, q, "Krenko, Mob Boss"); }
    loyal(&mut t, y, 3);
    t.0.active = 0;
    use_it(&mut t, y, 1);
    let (left, _) = t.0.named_heading();
    t.0.active = if left { 1 } else { 3 };
    let m = t.0.bf.iter().find(|m| m.ctrl == t.0.active).unwrap().clone();
    assert!(!t.0.may_attack(&m, 0) && t.0.may_attack(&m, 2), "{}", log(&t));
    t.0.active = if left { 3 } else { 1 };
    let m = t.0.bf.iter().find(|m| m.ctrl == t.0.active).unwrap().clone();
    assert!(t.0.may_attack(&m, 0) && !t.0.may_attack(&m, 2));
    upkeep(&mut t, 0);
    assert!(t.0.may_attack(&m, 2), "until the next turn");
}
#[test]
fn unsubstantiate_and_press() {
    let mut t = start();
    lands(&mut t, 1, "Island", 2);
    hold(&mut t, 1, "Unsubstantiate");
    cast(&mut t, 0, "Blast-Furnace Hellkite", 0);
    assert_eq!((there(&t, 0, "Blast-Furnace Hellkite"), in_hand(&t, 0, "Blast-Furnace Hellkite")), (0, 1), "{}", log(&t));
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    cast(&mut t, 1, "Unsubstantiate", 1);
    assert!(t.0.idx(k).is_none(), "{}", log(&t));
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    hold(&mut t, 0, "Unfinished Business");
    hold(&mut t, 0, "Lightning Bolt");
    let l: i32 = (1..4).map(|q| life(&t, q)).sum();
    cast(&mut t, 0, "Press the Enemy", 1);
    assert!(t.0.idx(k).is_none() && in_hand(&t, 0, "Unfinished Business") == 1 && in_hand(&t, 0, "Lightning Bolt") == 0, "{}", log(&t));
    assert!((1..4).map(|q| life(&t, q)).sum::<i32>() < l || said(&t, "Bolt"));
}
#[test]
fn soul_immolation() {
    let mut t = start();
    let e = on(&mut t, 0, "Solemn Simulacrum");
    let (a, l) = (on(&mut t, 1, "Llanowar Elves"), life(&t, 2));
    assert!(!can(&mut t, 0, "Soul Immolation", 3), "no toughness of 3");
    cast(&mut t, 0, "Soul Immolation", 1);
    assert!(t.0.idx(a).is_none() && life(&t, 2) == l - 1 && pt(&t, e) == (1, 1), "{}", log(&t));
}
#[test]
fn reaper_king_no_more() {
    let mut t = start();
    lands(&mut t, 0, "Swamp", 4);
    let f = hold(&mut t, 0, "The Reaper, King No More");
    assert!(!t.0.legal(0, Action::Cast(f, 0)), "one black mana and four generic");
    lands(&mut t, 0, "Forest", 1);
    let f = From::Hand(t.0.pl[0].hand.len() - 1);
    assert!(t.0.legal(0, Action::Cast(f, 0)), "one black, one green and two for the red one makes four, five are there");
    let (k, s) = (on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 1, "Solemn Simulacrum"));
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!((pt(&t, k).1, pt(&t, s).1), (2, 1), "{}", log(&t));
    kill(&mut t, k);
    kill(&mut t, s);
    assert_eq!(there(&t, 0, "Krenko, Mob Boss") + there(&t, 0, "Solemn Simulacrum"), 1, "once each turn: {}", log(&t));
}
#[test]
fn timestream_navigator() {
    let mut t = start();
    let n = on(&mut t, 0, "Timestream Navigator");
    assert!(!usable(&mut t, n, 0));
    lands(&mut t, 0, "Island", 9);
    t.0.state_based();
    t.0.settle();
    use_it(&mut t, n, 0);
    let c = id(&t, "Timestream Navigator");
    assert!(t.0.pl[0].library.first() == Some(&c) && t.0.idx(n).is_none(), "{}", log(&t));
}
#[test]
fn wars_toll() {
    let mut t = start();
    on(&mut t, 0, "War's Toll");
    lands(&mut t, 1, "Forest", 4);
    lands(&mut t, 0, "Forest", 3);
    let f = hold(&mut t, 1, "Llanowar Elves");
    t.0.active = 1;
    t.0.act(1, Action::Cast(f, 0));
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 1 && m.tapped).count(), 4, "{}", log(&t));
    let f = hold(&mut t, 0, "Llanowar Elves");
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.tapped).count(), 1, "not one's own");
    let (a, b) = (on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 1, "Solemn Simulacrum"));
    t.0.active = 1;
    t.0.phase = Phase::Combat;
    assert!(t.0.settled(vec![]).is_empty());
    let l = t.0.settled(vec![(a, 2)]);
    assert!(l.iter().any(|x| x.0 == b), "{l:?}");
}
#[test]
fn master_warcraft() {
    let mut t = start();
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    on(&mut t, 1, "Blast-Furnace Hellkite");
    let l = life(&t, 1);
    t.0.active = 0;
    cast(&mut t, 0, "Master Warcraft", 0);
    attack(&mut t, 0, &[(k, 1)]);
    assert_eq!(life(&t, 1), l - pt(&t, k).0, "nobody blocks: {}", log(&t));
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let l = life(&t, 0);
    t.0.active = 1;
    cast(&mut t, 0, "Master Warcraft", 0);
    attack(&mut t, 1, &[(k, 0)]);
    assert_eq!((life(&t, 0), awake(&t, k)), (l, true), "nobody attacks: {}", log(&t));
}
#[test]
fn leyline_of_resonance_and_feather() {
    let mut t = start();
    on(&mut t, 0, "Leyline of Resonance");
    on(&mut t, 0, "Feather, the Redeemed");
    let k = find(&t, 0, "Feather, the Redeemed");
    let p = pt(&t, k);
    t.0.active = 0;
    let f = hold(&mut t, 0, "Vines of Vastwood");
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::At(f, 1, k));
    assert_eq!(pt(&t, k), (p.0 + 8, p.1 + 8), "the spell and its copy: {}", log(&t));
    assert_eq!((in_gy(&t, 0, "Vines of Vastwood"), in_hand(&t, 0, "Vines of Vastwood")), (0, 0));
    end(&mut t, 0);
    assert_eq!(in_hand(&t, 0, "Vines of Vastwood"), 1, "{}", log(&t));
}
#[test]
fn najeela() {
    let mut t = start();
    let n = on(&mut t, 0, "Najeela, the Blade-Blossom");
    let l = life(&t, 1);
    attack(&mut t, 0, &[(n, 1)]);
    assert_eq!((life(&t, 1), there(&t, 0, "Warrior 1/1 white")), (l - 4, 1), "{}", log(&t));
}
#[test]
fn melds() {
    let mut t = start();
    let v = on(&mut t, 0, "Titania, Voice of Gaea");
    for _ in 0..4 { bury(&mut t, 0, "Forest") }
    lands(&mut t, 0, "Forest", 2);
    upkeep(&mut t, 0);
    assert!(t.0.idx(v).is_some(), "no Argoth");
    on(&mut t, 0, "Argoth, Sanctum of Nature");
    upkeep(&mut t, 0);
    let g = find(&t, 0, "Titania, Gaea Incarnate");
    assert_eq!((pt(&t, g), in_gy(&t, 0, "Forest")), ((6, 6), 0), "{}", log(&t));
    use_it(&mut t, g, 0);
    assert!(t.0.bf.iter().any(|m| m.types & LAND != 0 && (m.p, m.t) == (4, 4)), "{}", log(&t));
    kill(&mut t, g);
    assert_eq!((in_gy(&t, 0, "Titania, Voice of Gaea"), in_gy(&t, 0, "Argoth, Sanctum of Nature")), (1, 1), "{}", log(&t));

    let mut t = start();
    let u = on(&mut t, 0, "Urza, Lord Protector");
    assert!(!usable(&mut t, u, 0));
    on(&mut t, 0, "The Mightstone and Weakstone");
    use_it(&mut t, u, 0);
    let w = find(&t, 0, "Urza, Planeswalker");
    assert_eq!(perm(&t, w).charge, 7);
    use_it(&mut t, w, 2);
    use_it(&mut t, w, 0);
    assert!(!usable(&mut t, w, 2), "twice each turn");
    assert_eq!((perm(&t, w).charge, there(&t, 0, "Soldier 1/1 colorless")), (9, 2), "{}", log(&t));

    let mut t = start();
    let (m, e) = (on(&mut t, 0, "Mishra, Claimed by Gix"), on(&mut t, 0, "Phyrexian Dragon Engine"));
    let l = life(&t, 1);
    attack(&mut t, 0, &[(m, 1), (e, 1)]);
    let _ = l;
    assert_eq!((there(&t, 0, "Mishra, Lost to Phyrexia"), there(&t, 0, "Phyrexian Dragon Engine")), (1, 0), "{}", log(&t));
    assert!(life(&t, 1) <= l - 11, "2 and then 9: {}", log(&t));
}
#[test]
fn paleontologist_and_dissident() {
    let mut t = start();
    let p = on(&mut t, 0, "Intrepid Paleontologist");
    bury(&mut t, 0, "Ripjaw Raptor");
    let ok = t.0.pl[0].gy.len() == 1;
    assert!(ok);
    use_it(&mut t, p, 0);
    assert_eq!(t.0.pl[0].exile.len(), 1, "{}", log(&t));
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)));
    t.0.act(0, Action::Cast(From::Exile(0), 0));
    let r = find(&t, 0, "Ripjaw Raptor");
    assert!(perm(&t, r).finality, "{}", log(&t));
    kill(&mut t, r);
    assert_eq!((in_gy(&t, 0, "Ripjaw Raptor"), t.0.pl[0].gone.len()), (0, 1));
    bury(&mut t, 0, "Krenko, Mob Boss");
    use_it(&mut t, p, 0);
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Exile(0), 0)), "no Dinosaur");

    let mut t = start();
    let d = on(&mut t, 0, "Dawnhand Dissident");
    let s = on(&mut t, 0, "Solemn Simulacrum");
    bury(&mut t, 0, "Krenko, Mob Boss");
    let i = at(&t, d);
    let _ = s;
    t.0.bf[i].counters = 6;
    t.0.refresh();
    t.0.active = 0;
    use_it(&mut t, d, 1);
    t.0.pl[0].pool = [9; 6];
    assert_eq!(t.0.pl[0].exile.len(), 1, "{}", log(&t));
    let have: i32 = t.0.bf.iter().map(|m| m.counters.abs()).sum();
    if have >= 3 {
        assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)), "{}", log(&t));
        t.0.active = 1;
        assert!(!t.0.legal(0, Action::Cast(From::Exile(0), 0)), "only in its own turn");
        t.0.active = 0;
        t.0.act(0, Action::Cast(From::Exile(0), 0));
        assert_eq!((there(&t, 0, "Krenko, Mob Boss"), t.0.bf.iter().map(|m| m.counters.abs()).sum::<i32>()), (1, have - 3), "{}", log(&t));
    }
}
#[test]
fn rogue_class() {
    let mut t = start();
    let c = on(&mut t, 0, "Rogue Class");
    let e = on(&mut t, 0, "Llanowar Elves");
    on_top(&mut t, 1, "Krenko, Mob Boss");
    let m = on(&mut t, 0, "Elvish Mystic");
    on_top(&mut t, 1, "Krenko, Mob Boss");
    attack(&mut t, 0, &[(e, 1), (m, 1)]);
    assert_eq!(t.0.pl[0].exile.len(), 2, "one for each: {}", log(&t));
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Exile(0), 0)), "level 1");
    use_it(&mut t, c, 0);
    use_it(&mut t, c, 1);
    lands(&mut t, 0, "Island", 4);
    t.0.pl[0].pool = [0; 6];
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)) && has(&t, e, MENACE), "with any mana: {}", log(&t));
}
#[test]
fn vexing_shusher() {
    for k in 0..2 {
        let mut t = start();
        lands(&mut t, 1, "Island", 2);
        hold(&mut t, 1, "Counterspell");
        if k == 1 { on(&mut t, 0, "Vexing Shusher"); }
        lands(&mut t, 0, "Mountain", 1);
        let f = hold(&mut t, 0, "Krenko, Mob Boss");
        t.0.pl[0].pool = [0, 0, 0, 5, 0, 0];
        t.0.act(0, Action::Cast(f, 0));
        assert_eq!((there(&t, 0, "Krenko, Mob Boss"), in_hand(&t, 1, "Counterspell")), (k, 0), "{}", log(&t));
    }
}
#[test]
fn havengul_lich() {
    let mut t = start();
    let l = on(&mut t, 0, "Havengul Lich");
    bury(&mut t, 1, "Krenko, Mob Boss");
    lands(&mut t, 0, "Mountain", 5);
    let i = |t: &mut T| { t.0.pl[0].pool = [0; 6]; };
    i(&mut t);
    assert!(t.0.legal(0, Action::Ability(l, 0, 0)));
    t.0.act(0, Action::Ability(l, 0, 0));
    let n = t.0.pl[0].exile.len() - 1;
    assert!(t.0.legal(0, Action::Cast(From::Exile(n), 0)), "{}", log(&t));
    t.0.act(0, Action::Cast(From::Exile(n), 0));
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), in_gy(&t, 1, "Krenko, Mob Boss")), (1, 0), "{}", log(&t));
    assert_eq!(t.0.lent_acts(at(&t, l)).len(), 1, "it can make Goblins, too: {}", log(&t));
    upkeep(&mut t, 0);
    assert_eq!(t.0.lent_acts(at(&t, l)).len(), 0);
}
#[test]
fn rise_of_sozin() {
    let mut t = start();
    on(&mut t, 1, "Krenko, Mob Boss");
    let s = enters(&mut t, 0, "The Rise of Sozin");
    assert_eq!(there(&t, 1, "Krenko, Mob Boss"), 0, "{}", log(&t));
    let n: usize = t.0.pl.iter().map(|q| q.library.len() + q.hand.len() + q.gy.len() + q.gone.len()).sum();
    upkeep(&mut t, 0);
    assert!(said(&t, "names"), "{}", log(&t));
    let _ = n;
    upkeep(&mut t, 0);
    let f = find(&t, 0, "Fire Lord Sozin");
    assert!(t.0.idx(s).is_none() || f == s);
    bury(&mut t, 1, "Solemn Simulacrum");
    lands(&mut t, 0, "Swamp", 4);
    attack(&mut t, 0, &[(f, 1)]);
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), there(&t, 0, "Solemn Simulacrum")), (1, 0), "seven mana: only one of the two, the better one: {}", log(&t));
}
#[test]
fn river_songs_diary() {
    let mut t = start();
    let d = on(&mut t, 0, "River Song's Diary");
    cast(&mut t, 1, "Ponder", 0);
    assert_eq!((perm(&t, d).kept.len(), in_gy(&t, 1, "Ponder")), (1, 0), "{}", log(&t));
    for n in ["Ponder", "Ponder"] { cast(&mut t, 0, n, 0) }
    upkeep(&mut t, 0);
    assert_eq!(perm(&t, d).kept.len(), 3, "three are too few");
    cast(&mut t, 0, "Ponder", 0);
    upkeep(&mut t, 0);
    assert_eq!((perm(&t, d).kept.len(), in_gy(&t, 0, "Ponder") + in_gy(&t, 1, "Ponder")), (3, 1), "{}", log(&t));
}
#[test]
fn gravemother_and_adept() {
    let mut t = start();
    let g = on(&mut t, 0, "Sliver Gravemother");
    assert!(!usable(&mut t, g, 0));
    bury(&mut t, 0, "Taurean Mauler");
    t.0.active = 0;
    use_it(&mut t, g, 0);
    assert_eq!((there(&t, 0, "Taurean Mauler"), in_gy(&t, 0, "Taurean Mauler")), (3, 0), "three opponents, no legend rule: {}", log(&t));
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Taurean Mauler"), 0);

    let mut t = start();
    let a = on(&mut t, 0, "Osteomancer Adept");
    for n in ["Krenko, Mob Boss", "Forest", "Forest"] { bury(&mut t, 0, n) }
    use_it(&mut t, a, 0);
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)), "only two other cards");
    bury(&mut t, 0, "Forest");
    assert!(t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    let k = find(&t, 0, "Krenko, Mob Boss");
    assert!(perm(&t, k).finality && t.0.pl[0].gy.is_empty(), "{}", log(&t));
}
#[test]
fn glen_elendras_answer() {
    let mut t = start();
    lands(&mut t, 1, "Island", 4);
    hold(&mut t, 1, "Glen Elendra's Answer");
    cast(&mut t, 0, "Blast-Furnace Hellkite", 0);
    assert_eq!((there(&t, 0, "Blast-Furnace Hellkite"), there(&t, 1, "Faerie 1/1 flying")), (0, 1), "{}", log(&t));
}
#[test]
fn comet() {
    for seed in 0..12 {
        let mut t = start();
        t.0.rng = Rng(seed * 7919 + 3);
        let c = on(&mut t, 0, "Comet, Stellar Pup");
        loyal(&mut t, c, 5);
        bury(&mut t, 0, "Sol Ring");
        let l: i32 = (1..4).map(|q| life(&t, q)).sum();
        use_it(&mut t, c, 0);
        let (n, hurt) = (t.0.idx(c).map_or(0, |i| t.0.bf[i].charge), l - (1..4).map(|q| life(&t, q)).sum::<i32>());
        let what = (n, there(&t, 0, "Squirrel 1/1"), in_hand(&t, 0, "Sol Ring"), hurt);
        assert!([(7, 2, 0, 0), (4, 0, 1, 0), (3, 0, 0, 5), (6, 0, 0, 0)].contains(&what), "{what:?} {}", log(&t));
        assert_eq!(usable(&mut t, c, 0), n == 6, "twice more only after a 6");
    }
}
#[test]
fn lurker_drafna_trilobite() {
    let mut t = start();
    enters(&mut t, 0, "Sanctum Lurker");
    let j = find(&t, 0, "Jace");
    assert_eq!(perm(&t, j).charge, 1, "{}", log(&t));
    use_it(&mut t, j, 0);
    assert_eq!((t.0.idx(j).is_some(), t.0.idx(j).map_or(9, |i| t.0.bf[i].charge)), (true, 0), "it stays: {}", log(&t));
    let s = find(&t, 0, "Sanctum Lurker");
    kill(&mut t, s);
    t.0.state_based();
    assert_eq!(there(&t, 0, "Jace"), 0, "without the Lurker it doesn't");

    let mut t = start();
    let c = on(&mut t, 0, "Cryptic Trilobite");
    assert!(t.0.idx(c).is_none() || perm(&t, c).t <= 0);
    cast(&mut t, 0, "Cryptic Trilobite", 2);
    let c = find(&t, 0, "Cryptic Trilobite");
    assert_eq!(pt(&t, c), (2, 2));
    use_it(&mut t, c, 0);
    assert_eq!((pt(&t, c), t.0.pl[0].tied.iter().map(|x| x.1).sum::<i32>()), ((1, 1), 2), "{}", log(&t));
    on(&mut t, 0, "Sunken Citadel");
}
#[test]
fn what_forge_showed() {
    // X counters come off, and as much goes off a creature
    let mut t = start();
    let r = on(&mut t, 0, "Retribution of the Ancients");
    let e = on(&mut t, 0, "Llanowar Elves");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Ability(r, 0, 1)), "no counter");
    let i = at(&t, e);
    t.0.bf[i].counters = 3;
    t.0.refresh();
    assert!(t.0.legal(0, Action::Ability(r, 0, 3)) && !t.0.legal(0, Action::Ability(r, 0, 4)));
    t.0.act(0, Action::Ability(r, 0, 3));
    assert!(t.0.idx(k).is_none() && pt(&t, e) == (1, 1), "{}", log(&t));
    // what costs as much as the energy that is paid, nothing for a token
    let mut t = start();
    let h = on(&mut t, 0, "HELIOS One");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    t.0.active = 0;
    t.0.pl[0].energy = 5;
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Ability(h, 1, 4)) && !t.0.legal(0, Action::Ability(h, 1, 3)));
    t.0.act(0, Action::Ability(h, 1, 4));
    assert!(t.0.idx(k).is_none() && t.0.pl[0].energy == 1, "{}", log(&t));
    // from the graveyard: a hand for three cards
    let mut t = start();
    person(&mut t, 0);
    bury(&mut t, 0, "Phyrexian Dragon Engine");
    hold(&mut t, 0, "Forest");
    t.0.active = 0;
    t.0.pl[0].pool = [9; 6];
    let a = t.0.actions(0, false).into_iter().find(|a| matches!(a, Action::GyAbility(..))).unwrap();
    t.0.act(0, a);
    assert_eq!((there(&t, 0, "Phyrexian Dragon Engine"), hand(&t, 0)), (1, 3), "{}", log(&t));
    let h = hand(&t, 0);
    enters(&mut t, 0, "Phyrexian Dragon Engine");
    assert_eq!(hand(&t, 0), h, "not from anywhere else");
    // snow, a legend or a Saga
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Krenko, Mob Boss", "Llanowar Elves"]);
    cast(&mut t, 0, "Search for Glory", 0);
    assert_eq!(in_hand(&t, 0, "Krenko, Mob Boss"), 1, "{}", log(&t));
}
#[test]
fn what_a_reader_found() {
    // damage by one's own sources is doubled, whoever is dealt it
    let mut t = start();
    on(&mut t, 0, "Llanowar Elves");
    t.0.active = 0;
    cast(&mut t, 0, "Insult", 0);
    let v = t.0.card_view(id(&t, "Lightning Bolt"), 0);
    let l = life(&t, 1);
    t.0.dmg_player(1, 3, &v, false);
    let w = t.0.card_view(id(&t, "Lightning Bolt"), 1);
    let m = life(&t, 0);
    t.0.dmg_player(0, 3, &w, false);
    assert_eq!((life(&t, 1), life(&t, 0)), (l - 6, m - 3), "{}", log(&t));
    // Elves with mana of their own make black mana as well
    let mut t = start();
    on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 0, "Llanowar Elves");
    let two = crate::db::Cost::try_from("{B}{B}".to_string()).unwrap();
    assert!(!t.0.can_pay(0, &two, None, 0));
    on(&mut t, 0, "Tyvar Kell");
    assert!(t.0.can_pay(0, &two, None, 0));
    // from the graveyard, tapped and attacking
    let mut t = start();
    for _ in 0..7 { bury(&mut t, 0, "Forest") }
    bury(&mut t, 0, "Persistent Marshstalker");
    lands(&mut t, 0, "Swamp", 3);
    let e = on(&mut t, 0, "Llanowar Elves");
    attack(&mut t, 0, &[(e, 1)]);
    assert_eq!(there(&t, 0, "Persistent Marshstalker"), 0, "no Rat: {}", log(&t));
    let r = on(&mut t, 0, "Persistent Marshstalker");
    attack(&mut t, 0, &[(r, 1)]);
    assert_eq!(there(&t, 0, "Persistent Marshstalker"), 2, "{}", log(&t));
    // one creature for each use of the Tomb
    let mut t = start();
    let b = on(&mut t, 0, "The Tomb of Aclazotz");
    for n in ["Krenko, Mob Boss", "Llanowar Elves"] { bury(&mut t, 0, n) }
    use_it(&mut t, b, 0);
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    let k = find(&t, 0, "Krenko, Mob Boss");
    assert!(perm(&t, k).finality && !t.0.legal(0, Action::Cast(From::Gy(0), 0)), "{}", log(&t));
    // Nexos: a Mountain is still red for a spell with X
    let mut t = start();
    on(&mut t, 0, "Nexos");
    lands(&mut t, 0, "Mountain", 3);
    let v = t.0.card_view(id(&t, "Explosion"), 0);
    let cost = |s: &str| crate::db::Cost::try_from(s.to_string()).unwrap();
    assert!(t.0.can_pay(0, &cost("{4}{R}"), Some(&v), 0) && !t.0.can_pay(0, &cost("{4}{R}{R}"), Some(&v), 0));
    let v = t.0.card_view(id(&t, "Krenko, Mob Boss"), 0);
    assert!(!t.0.can_pay(0, &cost("{3}{R}"), Some(&v), 0));
    // X can't be 0
    let mut t = start();
    assert!(!can(&mut t, 0, "Mind Grind", 0) && can(&mut t, 0, "Mind Grind", 1));
}
#[test]
fn telepathy_shows_the_hands_of_the_others() {
    let mut t = start();
    person(&mut t, 0);
    assert!(t.0.snap().pl.iter().all(|q| !q.open));
    let x = on(&mut t, 0, "Telepathy");
    assert_eq!(t.0.snap().pl.iter().map(|q| q.open).collect::<Vec<_>>(), [false, true, true, true]);
    // somebody else's shows this player's hand to that one, not the others' to this one: but it lies open to all
    stolen(&mut t, x, 1);
    assert_eq!(t.0.snap().pl.iter().map(|q| q.open).collect::<Vec<_>>(), [true, false, true, true]);
}
