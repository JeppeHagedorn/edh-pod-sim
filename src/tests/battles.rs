//! Battles (src/battles.rs): who protects one, who may attack it, what happens when it is defeated; and each Siege that is mapped by hand.
use super::named::*;
use super::*;
use crate::human::{Ask, Human, Move, WALKER};

fn start() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &["sai".into(), "ghalta".into()], vec![("names4".into(), std::fs::read_to_string("src/tests/names4.json").unwrap())]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("names4"), k("names4"), k("sai"), k("ghalta")], 7));
    t.0.turn = 5;
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    t.0.log = Some(vec![]);
    t
}
fn at(t: &T, x: u32) -> usize { t.0.idx(x).unwrap() }
fn life(t: &T, p: usize) -> i32 { t.0.pl[p].life }
fn pt(t: &T, x: u32) -> (i32, i32) { let m = perm(t, x); (m.p, m.t) }
fn stock(t: &mut T, p: u8, of: &[&str]) { t.0.pl[p as usize].library.clear(); for n in of.iter().rev() { on_top(t, p, n) } }
fn first(t: &T, n: &str) -> u32 { let c = id(t, n); t.0.bf.iter().find(|m| m.card == c).unwrap_or_else(|| panic!("no {n}: {}", log(t))).id }
/// A Siege of player 0's, protected by player 1.
fn siege(t: &mut T, n: &str) -> u32 { let s = enters(t, 0, n); if let Some(i) = t.0.idx(s) { t.0.bf[i].mark = Some(1) } s }
/// Its counters are gone, by damage from nowhere.
fn defeat(t: &mut T, s: u32) { let i = at(t, s); let v = t.0.view(i); let n = t.0.bf[i].charge; t.0.dmg_perm(i, n, &v); t.0.settle() }
fn main1(t: &mut T, p: u8) { t.0.active = p; t.0.phase = Phase::Main1; t.0.between_steps(false) }

#[test]
fn a_battle_is_no_planeswalker() {
    let mut t = start();
    let s = siege(&mut t, "Invasion of Zendikar");
    let v = t.0.view(at(&t, s));
    let fits = |t: &T, f: &str| t.0.fits(&f.to_string().try_into().unwrap(), &v, 0, 0);
    for (f, ok) in [("planeswalker", false), ("battle", true), ("permanent", true), ("nonland", true), ("noncreature", true), ("nonbattle", false), ("nonplaneswalker", true), ("basic", false), ("artifact", false), ("creature | planeswalker", false)] { assert_eq!(fits(&t, f), ok, "{f}") }
    let j = on(&mut t, 0, "Jace Beleren");
    let w = t.0.view(at(&t, j));
    let fits = |f: &str| t.0.fits(&f.to_string().try_into().unwrap(), &w, 0, 0);
    assert!(fits("planeswalker") && !fits("battle") && fits("nonbattle") && !fits("nonplaneswalker") && !fits("basic"));
    let f = on(&mut t, 0, "Forest");
    let w = t.0.view(at(&t, f));
    let fits = |f: &str| t.0.fits(&f.to_string().try_into().unwrap(), &w, 0, 0);
    assert!(fits("basic land") && fits("nonbattle") && !fits("battle") && fits("nonplaneswalker"));
}
#[test]
fn a_siege_is_defeated_and_turns_over() {
    let mut t = start();
    let s = siege(&mut t, "Invasion of Zendikar");
    assert!(perm(&t, s).charge == 3 && t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0 && m.tapped).count() == 2, "{}", log(&t));
    let a = on(&mut t, 0, "Serra Angel");
    t.0.active = 0;
    t.0.phase = Phase::Combat;
    let m = t.0.bf[at(&t, a)].clone();
    assert!(t.0.attack_targets(&m).contains(&(WALKER + s)));
    // the pilot's Angel goes for it
    t.0.combat(&[(a, 1)]);
    t.0.settle();
    let b = first(&t, "Awakened Skyclave");
    assert!(life(&t, 1) == 40 && t.0.idx(s).is_none() && pt(&t, b) == (4, 4) && perm(&t, b).types & (LAND | CREATURE) == LAND | CREATURE, "{}", log(&t));
    assert!(said(&t, "Invasion of Zendikar is defeated") && gone(&t, 0, "Invasion of Zendikar") == 0);
    kill(&mut t, b);
    assert_eq!((in_gy(&t, 0, "Invasion of Zendikar"), in_gy(&t, 0, "Awakened Skyclave")), (1, 0), "{}", log(&t));
}
#[test]
fn its_protector_blocks_and_cannot_attack_it() {
    let mut t = start();
    let s = siege(&mut t, "Invasion of Zendikar");
    let (a, b) = (on(&mut t, 1, "Serra Angel"), on(&mut t, 2, "Serra Angel"));
    for (x, p, ok) in [(a, 1u8, false), (b, 2, true)] {
        t.0.active = p;
        let m = t.0.bf[at(&t, x)].clone();
        assert_eq!(t.0.attack_targets(&m).contains(&(WALKER + s)), ok, "{p}");
    }
    // somebody else's attack on it is one on its protector, whose creatures block
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.active = 0;
    t.0.phase = Phase::Combat;
    let i = at(&t, e);
    (t.0.bf[i].attacking, t.0.bf[i].at) = (Some(1), s);
    t.0.combat_damage(&[(e, 1, vec![a])]);
    t.0.settle();
    assert!(perm(&t, s).charge == 3 && t.0.idx(e).is_none(), "{}", log(&t));
}
#[test]
fn a_person_attacks_a_battle() {
    let mut moves = vec![];
    for _ in 0..12 {
        let mut t = start();
        t.0.human = Some(Box::new(Human::new(0, moves.clone())));
        let s = siege(&mut t, "Invasion of Zendikar");
        let a = on(&mut t, 0, "Serra Angel");
        t.0.active = 0;
        t.0.phase = Phase::Combat;
        let att = t.0.human_attacks();
        match t.0.human.as_ref().unwrap().ask.clone() {
            Some(Ask::Attack { walkers, .. }) => { assert_eq!(walkers, vec![(s, 1)]); moves.push(Move::Attack(vec![(a, WALKER + s)])) }
            Some(q) => moves.push(q.hint()),
            None => { assert_eq!(att, vec![(a, 1)]); t.0.combat(&att); t.0.settle(); assert!(t.0.human.as_ref().unwrap().ask.is_some() || t.0.idx(s).is_none(), "{}", log(&t)); return }
        }
    }
    panic!("never asked who attacks");
}
#[test]
fn a_new_protector_when_the_old_one_is_out() {
    let mut t = start();
    let s = siege(&mut t, "Invasion of Zendikar");
    t.0.pl[1].life = 0;
    t.0.settle();
    let q = perm(&t, s).mark.unwrap();
    assert!(q == 2 || q == 3, "{}", log(&t));
    // whoever takes it can't protect it any more
    let i = at(&t, s);
    t.0.claim(i, q, false);
    t.0.settle();
    assert!(perm(&t, s).ctrl == q && perm(&t, s).mark != Some(q), "{}", log(&t));
}
#[test]
fn doubled_defense_and_copies() {
    let mut t = start();
    on(&mut t, 0, "Doubling Season");
    let s = siege(&mut t, "Invasion of Zendikar");
    assert_eq!(perm(&t, s).charge, 6);
    // a token copy of it has no other face
    t.0.copy_token(s, 0, 1, false, None, None);
    t.0.settle();
    let c: Vec<u32> = t.0.bf.iter().filter(|m| m.copy && m.charge > 0).map(|m| m.id).collect();
    assert!(!c.is_empty(), "{}", log(&t));
    defeat(&mut t, c[0]);
    assert!(!t.0.db.index.get("Awakened Skyclave").is_some_and(|&k| t.0.bf.iter().any(|m| m.card == k)), "{}", log(&t));
}
#[test]
fn a_countered_face_is_the_card_again() {
    let mut t = start();
    let s = siege(&mut t, "Invasion of Fiora");
    let l = on(&mut t, 1, "Island");
    let _ = l;
    lands(&mut t, 1, "Island", 2);
    hold(&mut t, 1, "Counterspell");
    defeat(&mut t, s);
    assert!(t.0.bf.iter().all(|m| t.0.def(m.card).name != "Marchesa, Resolute Monarch") || in_hand(&t, 1, "Counterspell") == 1, "{}", log(&t));
    if in_hand(&t, 1, "Counterspell") == 0 { assert_eq!(in_gy(&t, 0, "Invasion of Fiora"), 1, "{}", log(&t)) }
}
#[test]
fn ikoria_and_its_apex() {
    let mut t = start();
    stock(&mut t, 0, &["Island", "Serra Angel", "Swamp"]);
    bury(&mut t, 0, "Grizzly Bears");
    cast(&mut t, 0, "Invasion of Ikoria", 2);
    assert_eq!((there(&t, 0, "Grizzly Bears"), there(&t, 0, "Serra Angel")), (1, 0), "{}", log(&t));
    let s = first(&t, "Invasion of Ikoria");
    assert_eq!(perm(&t, s).charge, 6);
    defeat(&mut t, s);
    let z = first(&t, "Zilortha, Apex of Ikoria");
    assert!(pt(&t, z) == (8, 8) && has(&t, z, crate::db::REACH));
    let b = on(&mut t, 1, "Llanowar Elves");
    t.0.active = 0;
    t.0.phase = Phase::Combat;
    let i = at(&t, z);
    (t.0.bf[i].attacking, t.0.bf[i].sick) = (Some(1), false);
    t.0.combat_damage(&[(z, 1, vec![b])]);
    t.0.settle();
    assert_eq!(life(&t, 1), 32, "as though it weren't blocked: {}", log(&t));
}
#[test]
fn fiora_takes_one_kind_or_both() {
    let mut t = start();
    let (a, b) = (on(&mut t, 1, "Serra Angel"), on(&mut t, 2, "Isamaru, Hound of Konda"));
    let mine = on(&mut t, 0, "Lathliss, Dragon Queen");
    let s = siege(&mut t, "Invasion of Fiora");
    assert!(t.0.idx(a).is_none() && t.0.idx(mine).is_some() && t.0.idx(b).is_some(), "{}", log(&t));
    defeat(&mut t, s);
    let m = first(&t, "Marchesa, Resolute Monarch");
    let had = t.0.pl[0].hand.len();
    upkeep(&mut t, 0);
    assert_eq!((t.0.pl[0].hand.len(), life(&t, 0)), (had + 2, 39), "no combat damage since the last turn: {}", log(&t));
    let e = on(&mut t, 1, "Llanowar Elves");
    for x in &mut t.0.bf { if x.ctrl == 0 { x.tapped = true } }
    strike(&mut t, 1, &[(e, 0)]);
    let (h, l) = (t.0.pl[0].hand.len(), life(&t, 0));
    upkeep(&mut t, 0);
    assert_eq!((t.0.pl[0].hand.len(), life(&t, 0)), (h + 1, l), "{}", log(&t));
    // her attack takes counters
    let w = on(&mut t, 1, "Grizzly Bears");
    let i = at(&t, w);
    t.0.bf[i].counters = 3;
    strike(&mut t, 0, &[(m, 1)]);
    assert!(t.0.idx(w).is_none_or(|i| t.0.bf[i].counters == 0), "{}", log(&t));
}
#[test]
fn tarkir_counts_dragons() {
    let mut t = start();
    hold(&mut t, 0, "Lathliss, Dragon Queen");
    let a = on(&mut t, 1, "Vampire Nighthawk");
    let s = siege(&mut t, "Invasion of Tarkir");
    assert!(t.0.idx(a).is_none() || (1..4).map(|q| life(&t, q)).sum::<i32>() == 117, "{}", log(&t));
    defeat(&mut t, s);
    let d = first(&t, "Defiant Thundermaw");
    let sum = |t: &T| (1..4).map(|q| life(t, q)).sum::<i32>();
    let l = sum(&t);
    let i = at(&t, d);
    t.0.bf[i].sick = false;
    strike(&mut t, 0, &[(d, 2)]);
    assert_eq!(sum(&t), l - 6, "{}", log(&t));
}
#[test]
fn kaldheim_gives_the_hand_back_later() {
    let mut t = start();
    hold(&mut t, 0, "Serra Angel");
    hold(&mut t, 0, "Swamp");
    stock(&mut t, 0, &["Forest", "Divination", "Sol Ring", "Island"]);
    let s = siege(&mut t, "Invasion of Kaldheim");
    assert!(t.0.pl[0].hand.len() == 2 && t.0.pl[0].exile.len() == 2, "{}", log(&t));
    main1(&mut t, 0);
    t.0.pl[0].pool = [9; 6];
    assert!((0..2).any(|k| t.0.legal(0, Action::Cast(From::Exile(k), 0))));
    defeat(&mut t, s);
    let p = first(&t, "Pyre of the World Tree");
    let sum = |t: &T| (1..4).map(|q| life(t, q)).sum::<i32>();
    use_it(&mut t, p, 0);
    assert!(sum(&t) == 118 && t.0.pl[0].exile.len() == 3, "{}", log(&t));
}
#[test]
fn amonkhet_brings_a_body_back() {
    let mut t = start();
    for q in 1..4 { hold(&mut t, q, "Swamp"); }
    let s = siege(&mut t, "Invasion of Amonkhet");
    assert!(t.0.pl[0].hand.len() == 1 && (1..4).all(|q| t.0.pl[q].hand.is_empty() && t.0.pl[q].gy.len() == 4) && t.0.pl[0].gy.len() == 3, "{}", log(&t));
    for q in 0..4 { t.0.pl[q].gy.clear() }
    bury(&mut t, 2, "Krenko, Mob Boss");
    defeat(&mut t, s);
    let k = first(&t, "Krenko, Mob Boss");
    let z = t.0.db.sub_bit("Zombie");
    assert!(pt(&t, k) == (4, 4) && perm(&t, k).subs & z == z && t.0.view(at(&t, k)).colors == 4 | 8, "{:?} {}", pt(&t, k), log(&t));
    kill(&mut t, k);
    assert_eq!(in_gy(&t, 0, "Invasion of Amonkhet"), 1, "{}", log(&t));
}
#[test]
fn gobakhan_makes_a_spell_dearer() {
    let mut t = start();
    for q in 1..4 { hold(&mut t, q, "Divination"); }
    let s = siege(&mut t, "Invasion of Gobakhan");
    let q = (1..4).find(|&q| t.0.pl[q].hand.is_empty()).unwrap_or_else(|| panic!("{}", log(&t)));
    assert_eq!(t.0.pl[q].exile.len(), 1);
    lands(&mut t, q as u8, "Island", 4);
    main1(&mut t, q as u8);
    assert!(!t.0.legal(q as u8, Action::Cast(From::Exile(0), 0)), "three and two more");
    on(&mut t, q as u8, "Island");
    assert!(t.0.legal(q as u8, Action::Cast(From::Exile(0), 0)));
    defeat(&mut t, s);
    let l = first(&t, "Lightshield Array");
    let e = on(&mut t, 0, "Llanowar Elves");
    strike(&mut t, 0, &[(e, 1)]);
    end(&mut t, 0);
    assert_eq!(perm(&t, e).counters, 1, "{}", log(&t));
    use_it(&mut t, l, 0);
    assert!(has(&t, e, crate::db::HEXPROOF) && has(&t, e, crate::db::INDESTRUCTIBLE) && t.0.idx(l).is_none());
}
#[test]
fn tolvada_and_capenna() {
    let mut t = start();
    bury(&mut t, 0, "Invasion of Zendikar");
    let s = siege(&mut t, "Invasion of Tolvada");
    assert_eq!(there(&t, 0, "Invasion of Zendikar"), 0, "no battle");
    defeat(&mut t, s);
    bury(&mut t, 0, "Serra Angel");
    siege(&mut t, "Invasion of Tolvada");
    assert_eq!(there(&t, 0, "Serra Angel"), 1, "{}", log(&t));
    end(&mut t, 0);
    let g = first(&t, "Spirit 1/1 flying");
    assert!(pt(&t, g) == (2, 1) && has(&t, g, crate::db::LIFELINK), "{}", log(&t));
    let mut t = start();
    on(&mut t, 0, "Clue");
    let a = on(&mut t, 1, "Serra Angel");
    let s = siege(&mut t, "Invasion of New Capenna");
    assert!(t.0.idx(a).is_none() && there(&t, 0, "Clue") == 0, "{}", log(&t));
    defeat(&mut t, s);
    let f = first(&t, "Holy Frazzle-Cannon");
    let (e, m, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Elvish Mystic"), on(&mut t, 0, "Grizzly Bears"));
    main1(&mut t, 0);
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Equip(f, e));
    t.0.settle();
    strike(&mut t, 0, &[(e, 1)]);
    assert_eq!([e, m, b].map(|x| perm(&t, x).counters), [1, 1, 0], "{}", log(&t));
}
#[test]
fn phyrexia_sends_for_teferi() {
    let mut t = start();
    cast(&mut t, 0, "Invasion of New Phyrexia", 3);
    assert_eq!(there(&t, 0, "Knight 2/2 vigilance white and blue"), 3);
    let s = first(&t, "Invasion of New Phyrexia");
    defeat(&mut t, s);
    let w = first(&t, "Teferi Akosa of Zhalfir");
    assert_eq!(perm(&t, w).charge, 4);
    main1(&mut t, 0);
    use_it(&mut t, w, 1);
    let k = first(&t, "Knight 2/2 vigilance white and blue");
    assert!(pt(&t, k) == (3, 2) && t.0.ward_of(at(&t, k)).is_some(), "{}", log(&t));
    let i = at(&t, w);
    (t.0.bf[i].charge, t.0.bf[i].used) = (5, 0);
    t.0.begin_turn();
    main1(&mut t, 0);
    let a = on(&mut t, 1, "Vampire Nighthawk");
    let big = on(&mut t, 1, "Lathliss, Dragon Queen");
    use_it(&mut t, w, 2);
    assert!(t.0.idx(a).is_none() && t.0.idx(big).is_some() && t.0.bf.iter().filter(|m| m.ctrl == 0 && m.tapped && m.types & CREATURE != 0).count() == 3, "{}", log(&t));
}
#[test]
fn arcavios_alara_ravnica() {
    let mut t = start();
    stock(&mut t, 0, &["Swamp", "Lightning Bolt", "Swamp"]);
    let s = siege(&mut t, "Invasion of Arcavios");
    assert_eq!(in_hand(&t, 0, "Lightning Bolt"), 1);
    defeat(&mut t, s);
    stock(&mut t, 0, &["Swamp"; 9]);
    cast(&mut t, 0, "Divination", 0);
    assert_eq!(t.0.pl[0].hand.len(), 5, "twice two cards: {}", log(&t));
    let mut t = start();
    stock(&mut t, 0, &["Swamp", "Serra Angel", "Grizzly Bears", "Island", "Sol Ring", "Forest", "Forest", "Forest"]);
    let s = siege(&mut t, "Invasion of Alara");
    assert!(there(&t, 0, "Grizzly Bears") + there(&t, 0, "Sol Ring") == 1 && in_hand(&t, 0, "Grizzly Bears") + in_hand(&t, 0, "Sol Ring") == 1 && t.0.pl[0].library.len() == 6, "{}", log(&t));
    let a = on(&mut t, 1, "Serra Angel");
    defeat(&mut t, s);
    assert!(t.0.idx(a).is_none() && in_gy(&t, 0, "Invasion of Alara") == 1, "{}", log(&t));
    let mut t = start();
    let (a, b) = (on(&mut t, 1, "Serra Angel"), on(&mut t, 1, "Edgar, Charmed Groom"));
    let s = siege(&mut t, "Invasion of Ravnica");
    assert!(t.0.idx(a).is_none() && t.0.idx(b).is_some(), "white and black stays: {}", log(&t));
    let s2 = siege(&mut t, "Invasion of Ravnica");
    assert!(t.0.idx(b).is_some());
    let _ = s2;
    defeat(&mut t, s);
    stock(&mut t, 0, &["Swamp", "Ral, Monsoon Mage", "Edgar, Charmed Groom", "Swamp", "Swamp", "Swamp", "Swamp"]);
    cast(&mut t, 0, "Edgar, Charmed Groom", 0);
    assert_eq!(in_hand(&t, 0, "Edgar, Charmed Groom"), 1, "{}", log(&t));
}
#[test]
fn regatha_kamigawa_ulgrotha() {
    let mut t = start();
    let e = on(&mut t, 1, "Llanowar Elves");
    let s = siege(&mut t, "Invasion of Regatha");
    assert!(t.0.idx(e).is_none() && (1..4).map(|q| life(&t, q)).sum::<i32>() == 116, "{}", log(&t));
    defeat(&mut t, s);
    let l = (1..4).map(|q| life(&t, q)).sum::<i32>();
    cast(&mut t, 0, "Lightning Bolt", 0);
    let d = first(&t, "Disciples of the Inferno");
    assert!((1..4).map(|q| life(&t, q)).sum::<i32>() == l - 5 && pt(&t, d) == (5, 5), "{}", log(&t));
    let mut t = start();
    let a = on(&mut t, 2, "Serra Angel");
    let s = siege(&mut t, "Invasion of Kamigawa");
    assert!(perm(&t, a).tapped && perm(&t, a).stun == 1, "{}", log(&t));
    defeat(&mut t, s);
    let r = first(&t, "Rooftop Saboteurs");
    let b = siege(&mut t, "Invasion of Zendikar");
    let had = t.0.pl[0].hand.len();
    t.0.active = 0;
    t.0.phase = Phase::Combat;
    let i = at(&t, r);
    (t.0.bf[i].attacking, t.0.bf[i].at) = (Some(1), b);
    t.0.combat_damage(&[(r, 1, vec![])]);
    t.0.settle();
    assert!(perm(&t, b).charge == 1 && t.0.pl[0].hand.len() == had + 1, "{}", log(&t));
    let mut t = start();
    let s = siege(&mut t, "Invasion of Ulgrotha");
    assert!(life(&t, 0) == 43 && (1..4).map(|q| life(&t, q)).sum::<i32>() == 117, "{}", log(&t));
    defeat(&mut t, s);
    let g = first(&t, "Grandmother Ravi Sengir");
    let e = on(&mut t, 1, "Llanowar Elves");
    kill(&mut t, e);
    assert!(perm(&t, g).counters == 1 && life(&t, 0) == 44);
}
#[test]
fn lorwyn_muraganda_pyrulea_xerex_vryn() {
    let mut t = start();
    lands(&mut t, 0, "Forest", 3);
    let (a, b) = (on(&mut t, 1, "Serra Angel"), on(&mut t, 1, "Vampire Nighthawk"));
    let s = siege(&mut t, "Invasion of Lorwyn");
    assert!(t.0.idx(a).is_some() && t.0.idx(b).is_none(), "power four is too much: {}", log(&t));
    defeat(&mut t, s);
    let w = first(&t, "Winnowing Forces");
    assert_eq!(pt(&t, w), (3, 3));
    let mut t = start();
    let (m, o) = (on(&mut t, 0, "Serra Angel"), on(&mut t, 1, "Vampire Nighthawk"));
    let s = siege(&mut t, "Invasion of Muraganda");
    assert!(perm(&t, m).counters == 1 || t.0.idx(o).is_none(), "{}", log(&t));
    defeat(&mut t, s);
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Invasion of Zendikar", "Forest", "Divination", "Sol Ring"]);
    let s = siege(&mut t, "Invasion of Pyrulea");
    assert_eq!(t.0.pl[0].hand.len(), 1, "{}", log(&t));
    defeat(&mut t, s);
    let g = first(&t, "Gargantuan Slabhorn");
    let z = siege(&mut t, "Invasion of Zendikar");
    defeat(&mut t, z);
    let z = first(&t, "Awakened Skyclave");
    assert!(has(&t, z, crate::db::TRAMPLE) && t.0.ward_of(at(&t, z)).is_some() && has(&t, g, crate::db::TRAMPLE), "{}", log(&t));
    let e = on(&mut t, 0, "Llanowar Elves");
    assert!(!has(&t, e, crate::db::TRAMPLE));
    let mut t = start();
    let a = on(&mut t, 1, "Serra Angel");
    let s = siege(&mut t, "Invasion of Xerex");
    assert!(t.0.idx(a).is_none() && in_hand(&t, 1, "Serra Angel") == 1, "{}", log(&t));
    defeat(&mut t, s);
    let v = first(&t, "Vertex Paladin");
    assert_eq!(pt(&t, v), (1, 1));
    on(&mut t, 0, "Llanowar Elves");
    assert_eq!(pt(&t, v), (2, 2));
    let mut t = start();
    let s = siege(&mut t, "Invasion of Vryn");
    assert_eq!(t.0.pl[0].hand.len(), 2);
    defeat(&mut t, s);
    lands(&mut t, 0, "Mountain", 2);
    main1(&mut t, 0);
    for q in 1..4 { t.0.pl[q].life = 6 }
    let f = hold(&mut t, 0, "Lightning Bolt");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!(((1..4).filter(|&q| !t.0.pl[q].alive).count(), there(&t, 0, "Overloaded Mage-Ring")), (1, 0), "{}", log(&t));
}
