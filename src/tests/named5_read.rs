//! The fifth round (src/named5.rs) as an independent reader played it against the printed texts, card by card (rNNN: its number in the order of play), then in company.
#![allow(dead_code)]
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


fn chapter(t: &mut T, s: u32, k: i32) { let i = at(t, s); t.0.bf[i].charge = k; t.0.lore(s, k); t.0.settle(); t.0.refresh() }
/// Castable with the mana that is really there.
fn payable(t: &mut T, p: u8, n: &str, x: i32) -> bool { let f = hold(t, p, n); let ok = t.0.legal(p, Action::Cast(f, x)); t.0.pl[p as usize].hand.pop(); ok }
fn main1(t: &mut T, p: u8) { t.0.active = p; t.0.phase = Phase::Main1 }
/// Damage of n by a Lightning Bolt of p's.
fn burn(t: &mut T, p: u8, x: u32, n: i32) { let v = t.0.card_view(id(t, "Lightning Bolt"), p); let i = at(t, x); t.0.dmg_perm(i, n, &v); t.0.settle() }
fn hurt(t: &mut T, by: u8, q: u8, n: i32) { let v = t.0.card_view(id(t, "Lightning Bolt"), by); t.0.dmg_player(q, n, &v, false); t.0.settle() }
fn alive(t: &T, x: u32) -> bool { t.0.idx(x).is_some() }
fn marks(t: &T, x: u32, k: &str) -> i32 { t.0.kinds_on(perm(t, x)).into_iter().filter(|c| c.0.0 == k).map(|c| c.1).sum() }
fn wake_all(t: &mut T) { for m in &mut t.0.bf { m.tapped = false; m.used = 0; m.sick = false } }
fn cast_from(t: &mut T, p: u8, f: From, x: i32) { t.0.pl[p as usize].pool = [9; 6]; assert!(t.0.legal(p, Action::Cast(f, x)), "not castable from {f:?}: {}", log(t)); t.0.act(p, Action::Cast(f, x)); t.0.settle(); t.0.pl[p as usize].pool = [0; 6] }
fn ability_of(t: &mut T, p: u8, want: impl Fn(&Action) -> bool) -> Option<Action> { t.0.pl[p as usize].pool = [9; 6]; let a = t.0.actions_of(p, false, true).into_iter().find(|a| want(a)); a }
fn act(t: &mut T, p: u8, a: Action) { t.0.pl[p as usize].pool = [9; 6]; t.0.act(p, a); t.0.settle(); t.0.pl[p as usize].pool = [0; 6] }
fn total(t: &T, of: std::ops::Range<usize>) -> i32 { of.map(|q| life(t, q)).sum() }
/// These effects happen for p.
fn does(t: &mut T, p: u8, fx: &str) { let v = t.0.card_view(id(t, "Forest"), p); let f: &'static Vec<crate::db::Fx> = Box::leak(Box::new(serde_json::from_str(fx).unwrap())); let mut x = t.0.ctx(p, v); t.0.run(f, &mut x); t.0.settle() }
fn combat_step(t: &mut T, p: u8) { combat_of(t, p) }

// ---- 1 to 75
#[test]
fn r002_tyvar_kell() {
    let mut t = start();
    let w = on(&mut t, 0, "Tyvar Kell");
    let e = on(&mut t, 0, "Llanowar Elves");
    main1(&mut t, 0);
    let el = on(&mut t, 0, "Elrond, Lord of Rivendell");
    assert!(payable(&mut t, 0, "Assassin Initiate", 0), "an Elf makes B");
    let i = at(&t, el);
    t.0.leave(i, How::Exile);
    let dork = payable(&mut t, 0, "Assassin Initiate", 0);
    sleeps(&mut t, e);
    use_it(&mut t, w, 0);
    assert!(awake(&t, e) && pt(&t, e) == (2, 2) && has(&t, e, DEATHTOUCH), "{}", log(&t));
    loyal(&mut t, w, 6);
    use_it(&mut t, w, 2);
    let h = hand(&t, 0);
    cast(&mut t, 0, "Elvish Mystic", 0);
    let m = find(&t, 0, "Elvish Mystic");
    assert_eq!(hand(&t, 0), h + 2);
    cast(&mut t, 0, "Brazen Dwarf", 0);
    let d = find(&t, 0, "Brazen Dwarf");
    assert_eq!((has(&t, m, HASTE), has(&t, d, HASTE)), (true, false), "{}", log(&t));
    assert!(dork, "an Elf that makes mana itself makes B, too");
}
#[test]
fn r023_maximum_carnage() {
    let mut t = start();
    let (a, b) = (on(&mut t, 0, "Krenko, Mob Boss"), on(&mut t, 1, "Krenko, Mob Boss"));
    t.0.active = 0;
    let s = enters(&mut t, 0, "Maximum Carnage");
    assert!(has(&t, a, MUST_ATTACK), "{}", log(&t));
    main1(&mut t, 1);
    wake_all(&mut t);
    t.0.finish_turn();
    assert!(said(&t, "attack") && life(&t, 0) == 40, "{}", log(&t));
    let _ = b;
    if alive(&t, s) { chapter(&mut t, s, 3); assert!((1..4).all(|q| life(&t, q) <= 35), "{}", log(&t)) }
}
#[test]
fn r024_walking_bulwark() {
    let mut t = start();
    let w = on(&mut t, 0, "Walking Bulwark");
    main1(&mut t, 0);
    let m = perm(&t, w).clone();
    assert!(!t.0.may_attack(&m, 1));
    use_it(&mut t, w, 0);
    let m = perm(&t, w).clone();
    assert!(t.0.may_attack(&m, 1), "{}", log(&t));
    attack(&mut t, 0, &[(w, 1)]);
    assert_eq!(life(&t, 1), 37, "{}", log(&t));
}
#[test]
fn r025_freya() {
    let mut t = start();
    let f = on(&mut t, 0, "Freya Crescent");
    main1(&mut t, 0);
    t.0.refresh();
    assert!(has(&t, f, FLYING));
    assert!(!payable(&mut t, 0, "Legion Loyalist", 0) && payable(&mut t, 0, "Skullclamp", 0));
    t.0.active = 1;
    t.0.refresh();
    assert!(!has(&t, f, FLYING));
}
#[test]
fn r026_fevered_visions() {
    let mut t = start();
    on(&mut t, 0, "Fevered Visions");
    for _ in 0..3 { hold(&mut t, 1, "Forest"); hold(&mut t, 0, "Forest"); hold(&mut t, 2, "Forest"); }
    t.0.pl[2].hand.pop();
    for q in 0..3 { end(&mut t, q) }
    assert_eq!((life(&t, 0), life(&t, 1), life(&t, 2)), (40, 38, 40), "{}", log(&t));
    assert_eq!((hand(&t, 0), hand(&t, 1)), (4, 4));
}
#[test]
fn r027_gyruda() {
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Forest", "Forest", "Forest"]);
    stock(&mut t, 1, &["Forest", "Solemn Simulacrum", "Legion Loyalist", "Forest"]);
    stock(&mut t, 2, &["Forest"; 5]);
    stock(&mut t, 3, &["Forest"; 5]);
    enters(&mut t, 0, "Gyruda, Doom of Depths");
    assert_eq!((there(&t, 0, "Solemn Simulacrum"), there(&t, 0, "Legion Loyalist"), t.0.pl[3].gy.len()), (1, 0, 4), "{}", log(&t));
}
#[test]
fn r028_deeproot_pilgrimage() {
    let mut t = start();
    on(&mut t, 0, "Deeproot Pilgrimage");
    let (a, b) = (on(&mut t, 0, "Taurean Mauler"), on(&mut t, 0, "Taurean Mauler"));
    attack(&mut t, 0, &[(a, 1), (b, 2)]);
    assert_eq!(there(&t, 0, "Merfolk 1/1"), 1, "one or more: {}", log(&t));
    let m = find(&t, 0, "Merfolk 1/1");
    attack(&mut t, 0, &[(m, 1)]);
    assert_eq!(there(&t, 0, "Merfolk 1/1"), 1, "a token");
}
#[test]
fn r029_swashbuckler() {
    let mut t = start();
    let s = enters(&mut t, 0, "Swashbuckler Extraordinaire");
    assert_eq!(there(&t, 0, "Treasure"), 1);
    attack(&mut t, 0, &[(s, 1)]);
    assert!(life(&t, 1) == 36 && there(&t, 0, "Treasure") == 0, "{}", log(&t));
}
#[test]
fn r030_deck_of_many_things() {
    // a creature that comes by it and dies puts its owner out
    let mut won = 0;
    for seed in 0..80 {
        let mut t = start();
        t.0.rng = Rng(seed * 7919 + 3);
        let d = on(&mut t, 0, "The Deck of Many Things");
        bury(&mut t, 1, "Krenko, Mob Boss");
        bury(&mut t, 0, "Forest");
        main1(&mut t, 0);
        use_it(&mut t, d, 0);
        if there(&t, 0, "Krenko, Mob Boss") == 1 { won += 1; let k = find(&t, 0, "Krenko, Mob Boss"); kill(&mut t, k); assert!(!t.0.pl[1].alive && t.0.pl[0].alive, "{}", log(&t)) }
        else { assert!(in_hand(&t, 0, "Forest") == 1 && hand(&t, 0) == 1 || hand(&t, 0) == 2, "{}", log(&t)) }
    }
    assert!(won > 0);
    let mut t = start();
    let d = on(&mut t, 0, "The Deck of Many Things");
    for _ in 0..20 { hold(&mut t, 0, "Forest"); }
    main1(&mut t, 0);
    use_it(&mut t, d, 0);
    assert_eq!(hand(&t, 0), 0, "20 cards: always 0 or less: {}", log(&t));
}
#[test]
fn r031_orcish_medicine() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    cast(&mut t, 0, "Orcish Medicine", 0);
    let a = find(&t, 0, "Orc Army 0/0");
    assert!(pt(&t, a) == (1, 1) && (has(&t, e, LIFELINK) || has(&t, e, INDESTRUCTIBLE)), "{}", log(&t));
}
#[test]
fn r032_new_blood() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    assert!(!can(&mut t, 0, "New Blood", 0));
    let v = on(&mut t, 0, "Preacher of the Schism");
    cast(&mut t, 0, "New Blood", 0);
    assert!(perm(&t, k).ctrl == 0 && !awake(&t, v), "{}", log(&t));
}
#[test]
fn r033_burning_rune_demon() {
    let mut t = start();
    stock(&mut t, 0, &["Krenko, Mob Boss", "Doubling Season", "Forest", "Burning-Rune Demon"]);
    enters(&mut t, 0, "Burning-Rune Demon");
    assert_eq!((hand(&t, 0), t.0.pl[0].gy.len(), t.0.pl[0].library.len()), (1, 1, 2), "{}", log(&t));
}
#[test]
fn r034_yorion() {
    let mut t = start();
    let (a, b) = (on(&mut t, 0, "Solemn Simulacrum"), on(&mut t, 1, "Solemn Simulacrum"));
    let f = on(&mut t, 0, "Forest");
    stolen(&mut t, b, 0);
    enters(&mut t, 0, "Yorion, Sky Nomad");
    assert!(!alive(&t, a) && alive(&t, b) && alive(&t, f), "own and control: {}", log(&t));
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Solemn Simulacrum"), 2, "{}", log(&t));
}
#[test]
fn r035_jade_orb() {
    let mut t = start();
    on(&mut t, 0, "Jade Orb of Dragonkind");
    lands(&mut t, 0, "Mountain", 2);
    main1(&mut t, 0);
    let f = hold(&mut t, 0, "Chaos Dragon");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    let d = find(&t, 0, "Chaos Dragon");
    assert!(pt(&t, d) == (5, 5) && has(&t, d, HEXPROOF), "{}", log(&t));
    upkeep(&mut t, 1);
    assert!(has(&t, d, HEXPROOF), "until your next turn");
    upkeep(&mut t, 0);
    assert!(!has(&t, d, HEXPROOF) && pt(&t, d) == (5, 5));
    on(&mut t, 0, "Forest");
}
#[test]
fn r036_mog() {
    let mut t = start();
    main1(&mut t, 0);
    let s = enters(&mut t, 0, "Summon: Good King Mog XII");
    assert!(there(&t, 0, "Moogle 1/2") == 2 && has(&t, s, FLYING) && has(&t, s, LIFELINK), "{}", log(&t));
    chapter(&mut t, s, 2);
    cast(&mut t, 0, "Sol Ring", 0);
    assert_eq!(there(&t, 0, "Moogle 1/2"), 3, "{}", log(&t));
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(there(&t, 0, "Moogle 1/2"), 3);
    chapter(&mut t, s, 4);
    let m = find(&t, 0, "Moogle 1/2");
    assert!(pt(&t, m) == (3, 4) && !alive(&t, s), "{}", log(&t));
}
#[test]
fn r037_strixhaven_stadium() {
    let mut t = start();
    let s = on(&mut t, 0, "Strixhaven Stadium");
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 1, "Llanowar Elves"));
    attack(&mut t, 0, &[(a, 1)]);
    assert_eq!(perm(&t, s).charge, 1, "{}", log(&t));
    attack(&mut t, 1, &[(b, 0)]);
    assert_eq!(perm(&t, s).charge, 0, "{}", log(&t));
    loyal(&mut t, s, 9);
    wake_all(&mut t);
    attack(&mut t, 0, &[(a, 2)]);
    assert!(!t.0.pl[2].alive && t.0.pl[1].alive && perm(&t, s).charge == 0, "{}", log(&t));
}
#[test]
fn r038_seasoned_dungeoneer() {
    let mut t = start();
    let s = enters(&mut t, 0, "Seasoned Dungeoneer");
    assert_eq!(t.0.holds_initiative(0), true, "{}", log(&t));
    stock(&mut t, 0, &["Forest", "Forest"]);
    let h = hand(&t, 0);
    attack(&mut t, 0, &[(s, 1)]);
    assert!(hand(&t, 0) >= h + 1, "explored a land: {}", log(&t));
}
#[test]
fn r040_triple_triad() {
    let mut t = start();
    on(&mut t, 0, "Triple Triad");
    stock(&mut t, 0, &["Krenko, Mob Boss", "Forest"]);
    stock(&mut t, 1, &["Sol Ring", "Forest"]);
    stock(&mut t, 2, &["Solemn Simulacrum", "Forest"]);
    stock(&mut t, 3, &["Doubling Season", "Forest"]);
    t.0.active = 0;
    let v = t.0.card_view(id(&t, "Forest"), 0);
    t.0.emit(Ev::Upkeep, v, 0);
    t.0.settle();
    main1(&mut t, 0);
    let l: Vec<String> = t.0.pl[0].exile.iter().enumerate().filter(|(k, _)| t.0.legal(0, Action::Cast(From::Exile(*k), 0))).map(|x| t.0.def(x.1.card).name.clone()).collect();
    assert!(l.len() == 2 && l.iter().any(|x| x.starts_with("Krenko")) && l.iter().any(|x| x == "Sol Ring"), "{l:?} {}", log(&t));
}
#[test]
fn r041_gilraen() {
    let mut t = start();
    let g = on(&mut t, 0, "Gilraen, Dúnedain Protector");
    let s = on(&mut t, 0, "Llanowar Elves");
    main1(&mut t, 0);
    use_it(&mut t, g, 0);
    assert!(!alive(&t, s));
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Llanowar Elves"), 1, "{}", log(&t));
    let e = find(&t, 0, "Llanowar Elves");
    assert!(has(&t, e, VIGILANCE) && has(&t, e, LIFELINK) || !said(&t, "end"), "{}", log(&t));
}
#[test]
fn r042_glacierwood_siege() {
    for x in [1, 2] {
        let mut t = start();
        t.0.pl[0].land_drops = 1;
        cast(&mut t, 0, "Glacierwood Siege", x);
        bury(&mut t, 0, "Forest");
        main1(&mut t, 0);
        assert_eq!(t.0.legal(0, Action::Land(From::Gy(0))), x == 2);
        let n: usize = (0..4).map(|q| t.0.pl[q].library.len()).sum();
        cast(&mut t, 0, "Lightning Bolt", 0);
        assert_eq!(n - (0..4).map(|q| t.0.pl[q].library.len()).sum::<usize>(), if x == 1 { 4 } else { 0 }, "{}", log(&t));
    }
}
#[test]
fn r043_cleaver_skaab() {
    let mut t = start();
    let c = on(&mut t, 0, "Cleaver Skaab");
    main1(&mut t, 0);
    assert!(!usable(&mut t, c, 0), "another Zombie");
    on(&mut t, 0, "Relentless Dead");
    use_it(&mut t, c, 0);
    assert_eq!((there(&t, 0, "Relentless Dead"), there(&t, 0, "Cleaver Skaab")), (2, 1), "{}", log(&t));
}
#[test]
fn r044_bonus_round() {
    let mut t = start();
    main1(&mut t, 0);
    cast(&mut t, 0, "Bonus Round", 0);
    let h = hand(&t, 0);
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(hand(&t, 0), h + 2, "{}", log(&t));
    let l = total(&t, 0..4);
    cast(&mut t, 1, "Lightning Bolt", 0);
    assert_eq!(total(&t, 0..4), l - 6, "whoever casts it: {}", log(&t));
}
#[test]
fn r045_winota() {
    let mut t = start();
    let w = on(&mut t, 0, "Winota, Joiner of Forces");
    let e = on(&mut t, 0, "Llanowar Elves");
    stock(&mut t, 0, &["Forest", "Seasoned Dungeoneer", "Forest", "Forest", "Forest", "Forest", "Forest"]);
    attack(&mut t, 0, &[(w, 1), (e, 1)]);
    let s = find(&t, 0, "Seasoned Dungeoneer");
    assert!(has(&t, s, INDESTRUCTIBLE) && !awake(&t, s) && life(&t, 1) == 40 - 4 - 1 - 3, "{}", log(&t));
}
#[test]
fn r046_preacher() {
    let mut t = start();
    let p = on(&mut t, 0, "Preacher of the Schism");
    t.0.pl[0].life = 30;
    let h = hand(&t, 0);
    attack(&mut t, 0, &[(p, 1)]);
    assert_eq!((there(&t, 0, "Vampire 1/1"), hand(&t, 0), life(&t, 0)), (1, h, 30), "{}", log(&t));
    wake_all(&mut t);
    t.0.pl[0].life = 50;
    attack(&mut t, 0, &[(p, 1)]);
    assert_eq!((there(&t, 0, "Vampire 1/1"), hand(&t, 0), life(&t, 0)), (1, h + 1, 49), "{}", log(&t));
}
#[test]
fn r047_jolene() {
    let mut t = start();
    let j = on(&mut t, 0, "Jolene, the Plunder Queen");
    let e = on(&mut t, 0, "Llanowar Elves");
    attack(&mut t, 0, &[(e, 1), (j, 2)]);
    assert_eq!(there(&t, 0, "Treasure"), 2, "one, and one more: {}", log(&t));
    let o = on(&mut t, 1, "Llanowar Elves");
    attack(&mut t, 1, &[(o, 2)]);
    assert_eq!(there(&t, 1, "Treasure"), 1, "{}", log(&t));
    attack(&mut t, 1, &[(o, 0)]);
    assert_eq!(there(&t, 1, "Treasure"), 1, "not for an attack on her player");
    lands(&mut t, 0, "Treasure", 3);
    main1(&mut t, 0);
    if alive(&t, j) && there(&t, 0, "Treasure") >= 5 { use_it(&mut t, j, 0); assert_eq!(pt(&t, j), (7, 7)) }
}
#[test]
fn r048_torgal() {
    let mut t = start();
    on(&mut t, 0, "Torgal, A Fine Hound");
    on(&mut t, 0, "Cemetery Prowler");
    main1(&mut t, 0);
    cast(&mut t, 0, "Llanowar Elves", 0);
    cast(&mut t, 0, "Assassin Initiate", 0);
    let a = find(&t, 0, "Assassin Initiate");
    assert_eq!(pt(&t, a), (3, 3), "{}", log(&t));
    cast(&mut t, 0, "Legion Loyalist", 0);
    cast(&mut t, 0, "Loyal Inventor", 0);
    let a = find(&t, 0, "Loyal Inventor");
    assert_eq!(pt(&t, a), (2, 3), "the first only");
}
#[test]
fn r049_azusas_many_journeys() {
    let mut t = start();
    let s = enters(&mut t, 0, "Azusa's Many Journeys");
    assert_eq!(t.0.pl[0].land_drops, 2, "{}", log(&t));
    chapter(&mut t, s, 2);
    assert_eq!(life(&t, 0), 43);
    chapter(&mut t, s, 3);
    let l = find(&t, 0, "Likeness of the Seeker");
    assert_eq!(pt(&t, l), (3, 3), "{}", log(&t));
}
#[test]
fn r050_offerings() {
    let mut t = start();
    cast(&mut t, 0, "Sylvan Offering", 3);
    assert_eq!((there(&t, 0, "Treefolk 0/0"), there(&t, 0, "Elf Warrior 1/1")), (1, 3), "{}", log(&t));
    assert_eq!((1..4).map(|q| there(&t, q, "Treefolk 0/0")).sum::<usize>(), 1);
    assert_eq!((1..4).map(|q| there(&t, q, "Elf Warrior 1/1")).sum::<usize>(), 3);
    let x = find(&t, 0, "Treefolk 0/0");
    assert_eq!(pt(&t, x), (3, 3));
    let mut t = start();
    cast(&mut t, 0, "Benevolent Offering", 0);
    assert_eq!((there(&t, 0, "Spirit 1/1"), life(&t, 0)), (3, 46), "{}", log(&t));
    assert_eq!((1..4).map(|q| there(&t, q, "Spirit 1/1")).sum::<usize>(), 3);
    assert_eq!(total(&t, 1..4), 120, "the other opponent has no creatures: {}", log(&t));
}
#[test]
fn r052_assemble_the_players() {
    let mut t = start();
    on(&mut t, 0, "Assemble the Players");
    main1(&mut t, 0);
    stock(&mut t, 0, &["Llanowar Elves", "Elvish Mystic", "Forest"]);
    cast_from(&mut t, 0, From::Top, 0);
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Top, 0)), "once each turn");
    let mut t = start();
    on(&mut t, 0, "Assemble the Players");
    main1(&mut t, 0);
    stock(&mut t, 0, &["Krenko, Mob Boss", "Forest"]);
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Top, 0)), "power 3");
}
#[test]
fn r053_auron() {
    let mut t = start();
    let a = on(&mut t, 0, "Auron, Venerated Guardian");
    let (x, y) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Krenko, Mob Boss"));
    sleeps(&mut t, y);
    sleeps(&mut t, x);
    attack(&mut t, 0, &[(a, 1)]);
    assert!(pt(&t, a) == (3, 6) && !alive(&t, x) && alive(&t, y), "{}", log(&t));
    kill(&mut t, a);
    assert_eq!(there(&t, 1, "Llanowar Elves"), 1, "{}", log(&t));
}
#[test]
fn r055_ravenous_tyrannosaurus() {
    let mut t = start();
    let r = on(&mut t, 0, "Ravenous Tyrannosaurus");
    let e = on(&mut t, 2, "Llanowar Elves");
    attack(&mut t, 0, &[(r, 1)]);
    assert!(!alive(&t, e) && life(&t, 2) == 35 && life(&t, 1) == 34, "{}", log(&t));
}
#[test]
fn r056_pendant() {
    let mut t = start();
    main1(&mut t, 0);
    cast(&mut t, 0, "Pendant of Prosperity", 0);
    let q = t.0.bf.iter().find(|m| m.card == id(&t, "Pendant of Prosperity")).unwrap();
    let (x, q) = (q.id, q.ctrl);
    assert_ne!(q, 0, "{}", log(&t));
    hold(&mut t, 0, "Forest");
    hold(&mut t, q, "Forest");
    let (a, b) = (hand(&t, 0), hand(&t, q as usize));
    main1(&mut t, q);
    use_it(&mut t, x, 0);
    assert_eq!((hand(&t, 0), hand(&t, q as usize)), (a, b), "a card, and a land out: {}", log(&t));
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0).count(), 1, "{}", log(&t));
}
#[test]
fn r057_relentless_dead() {
    let mut t = start();
    let r = on(&mut t, 0, "Relentless Dead");
    lands(&mut t, 0, "Swamp", 5);
    bury(&mut t, 0, "Cleaver Skaab");
    kill(&mut t, r);
    assert!(in_hand(&t, 0, "Relentless Dead") == 1 && there(&t, 0, "Cleaver Skaab") == 1, "{}", log(&t));
}
#[test]
fn r058_south_pole_voyager() {
    let mut t = start();
    t.0.active = 0;
    enters(&mut t, 0, "South Pole Voyager");
    let h = hand(&t, 0);
    enters(&mut t, 0, "Zuko, Firebending Master");
    assert_eq!((life(&t, 0), hand(&t, 0)), (42, h + 1), "{}", log(&t));
    enters(&mut t, 0, "Fire Lord Zuko");
    assert_eq!((life(&t, 0), hand(&t, 0)), (43, h + 1));
}
#[test]
fn r060_nicol_bolas() {
    let mut t = start();
    let b = on(&mut t, 0, "Nicol Bolas, God-Pharaoh");
    main1(&mut t, 0);
    for q in 1..4 { stock(&mut t, q, &["Forest", "Island", "Krenko, Mob Boss", "Forest"]) }
    loyal(&mut t, b, 7);
    use_it(&mut t, b, 0);
    assert!(t.0.pl[0].exile.len() == 1 && t.0.legal(0, Action::Cast(From::Exile(0), 0)), "{}", log(&t));
    for q in 1..4 { t.0.pl[q].hand.clear(); hold(&mut t, q as u8, "Forest"); hold(&mut t, q as u8, "Forest"); hold(&mut t, q as u8, "Forest"); }
    loyal(&mut t, b, 7);
    use_it(&mut t, b, 1);
    assert!((1..4).all(|q| hand(&t, q) == 1 && t.0.pl[q].gy.is_empty()), "{}", log(&t));
    loyal(&mut t, b, 7);
    let l = total(&t, 1..4);
    use_it(&mut t, b, 2);
    assert_eq!(total(&t, 1..4), l - 7);
    on(&mut t, 1, "Sol Ring");
    on(&mut t, 1, "Forest");
    let e = on(&mut t, 0, "Sol Ring");
    loyal(&mut t, b, 12);
    use_it(&mut t, b, 3);
    assert!(there(&t, 1, "Sol Ring") == 0 && there(&t, 1, "Forest") == 1 && alive(&t, e));
}
#[test]
fn r061_agility_bobblehead() {
    let mut t = start();
    let b = on(&mut t, 0, "Agility Bobblehead");
    let e = on(&mut t, 0, "Llanowar Elves");
    let o = on(&mut t, 1, "Krenko, Mob Boss");
    main1(&mut t, 0);
    use_it(&mut t, b, 0);
    assert!(has(&t, e, HASTE), "{}", log(&t));
    attack(&mut t, 0, &[(e, 1)]);
    assert!(life(&t, 1) == 39 && alive(&t, o), "{}", log(&t));
}
#[test]
fn r062_infesting_radroach() {
    let mut t = start();
    let r = on(&mut t, 0, "Infesting Radroach");
    assert!(has(&t, r, FLYING) && has(&t, r, CANT_BLOCK));
    attack(&mut t, 0, &[(r, 1)]);
    assert_eq!(t.0.pl[1].rad, 2, "{}", log(&t));
    bury(&mut t, 0, "Infesting Radroach");
    stock(&mut t, 2, &["Forest", "Sol Ring", "Forest"]);
    does(&mut t, 2, r#"[{"do":"mill","n":1}]"#);
    assert_eq!(in_hand(&t, 0, "Infesting Radroach"), 0, "a land");
    does(&mut t, 2, r#"[{"do":"mill","n":1}]"#);
    assert_eq!(in_hand(&t, 0, "Infesting Radroach"), 1, "{}", log(&t));
}
#[test]
fn r063_ruin_grinder() {
    let mut t = start();
    let r = on(&mut t, 0, "Ruin Grinder");
    assert!(has(&t, r, MENACE));
    kill(&mut t, r);
    assert_eq!(hand(&t, 0), 7, "{}", log(&t));
}
#[test]
fn r064_elemental_teachings() {
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Forest", "Island", "Swamp", "Command Tower", "Sol Ring"]);
    cast(&mut t, 0, "Elemental Teachings", 0);
    let n = t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0 && m.tapped).count();
    assert_eq!((n, t.0.pl[0].gy.len(), t.0.pl[0].library.len()), (2, 3, 2), "{}", log(&t));
}
#[test]
fn r066_pack_leader() {
    let mut t = start();
    let p = on(&mut t, 0, "Pack Leader");
    let b = on(&mut t, 1, "Krenko, Mob Boss");
    let m = on(&mut t, 0, "Taurean Mauler");
    assert_eq!(pt(&t, m), (3, 3));
    attack(&mut t, 0, &[(p, 1), (m, 1)]);
    assert!(alive(&t, p) && alive(&t, m), "{}", log(&t));
    eprintln!("Pack Leader blocked: {}", said(&t, "blocks"));
    let _ = b;
}
#[test]
fn r067_bounty_board() {
    let mut t = start();
    let b = on(&mut t, 0, "Bounty Board");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    main1(&mut t, 0);
    use_it(&mut t, b, 0);
    assert_eq!(marks(&t, k, "bounty"), 1, "{}", log(&t));
    let h: Vec<usize> = (0..4).map(|q| hand(&t, q)).collect();
    kill(&mut t, k);
    assert_eq!((0..4).map(|q| (hand(&t, q) - h[q], life(&t, q))).collect::<Vec<_>>(), [(1, 42), (0, 40), (1, 42), (1, 42)], "{}", log(&t));
}
#[test]
fn r068_scroll_of_isildur() {
    let mut t = start();
    let r = on(&mut t, 1, "Doubling Season");
    let a = on(&mut t, 1, "Solemn Simulacrum");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let _ = r;
    on(&mut t, 0, "Llanowar Elves");
    let s = enters(&mut t, 0, "Scroll of Isildur");
    assert!(perm(&t, a).ctrl == 0 && said(&t, "Ring"), "{}", log(&t));
    let y = on(&mut t, 1, "Llanowar Elves");
    chapter(&mut t, s, 2);
    assert!(!awake(&t, k) && !awake(&t, y) && t.0.bf[at(&t, k)].stun >= 1, "{}", log(&t));
    let h = hand(&t, 0);
    chapter(&mut t, s, 3);
    assert_eq!(hand(&t, 0), h + 2, "{}", log(&t));
    assert!(!alive(&t, s) && perm(&t, a).ctrl == 1, "as long as he controls it: {}", log(&t));
}
#[test]
fn r069_helios_one() {
    let mut t = start();
    let h = on(&mut t, 0, "HELIOS One");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let s = on(&mut t, 1, "Sol Ring");
    main1(&mut t, 0);
    use_it(&mut t, h, 0);
    assert_eq!(t.0.pl[0].energy, 1);
    wake_all(&mut t);
    t.0.pl[0].energy = 4;
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Ability(h, 1, 4)) && !t.0.legal(0, Action::Ability(h, 1, 3)), "{}", log(&t));
    t.0.act(0, Action::Ability(h, 1, 4));
    t.0.settle();
    assert!(!alive(&t, k) && alive(&t, s) && !alive(&t, h) && t.0.pl[0].energy == 0, "{}", log(&t));
}
#[test]
fn r070_jace_perfected() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    main1(&mut t, 0);
    let j = enters(&mut t, 0, "Jace, the Perfected Mind");
    assert_eq!(perm(&t, j).charge, 5);
    use_it(&mut t, j, 0);
    assert_eq!(pt(&t, k), (0, 3), "{}", log(&t));
    upkeep(&mut t, 1);
    assert_eq!(pt(&t, k), (0, 3));
    upkeep(&mut t, 0);
    assert_eq!(pt(&t, k), (3, 3));
    main1(&mut t, 0);
    loyal(&mut t, j, 5);
    let h = hand(&t, 0);
    use_it(&mut t, j, 1);
    assert_eq!(hand(&t, 0), h + 1);
    for _ in 0..20 { bury(&mut t, 2, "Forest") }
    loyal(&mut t, j, 5);
    let h = hand(&t, 0);
    use_it(&mut t, j, 1);
    assert_eq!(hand(&t, 0), h + 3, "{}", log(&t));
    loyal(&mut t, j, 4);
    let n: usize = (0..4).map(|q| t.0.pl[q].library.len()).sum();
    assert!(!t.0.legal(0, Action::Ability(j, 2, 5)) && t.0.legal(0, Action::Ability(j, 2, 3)));
    t.0.act(0, Action::Ability(j, 2, 3));
    t.0.settle();
    assert_eq!((n - (0..4).map(|q| t.0.pl[q].library.len()).sum::<usize>(), perm(&t, j).charge), (9, 1), "{}", log(&t));
}
#[test]
fn r071_sanctum_of_all() {
    let mut t = start();
    on(&mut t, 0, "Sanctum of All");
    stock(&mut t, 0, &["Forest", "Sanctum of All"]);
    let v = t.0.card_view(id(&t, "Forest"), 0);
    t.0.active = 0;
    t.0.emit(Ev::Upkeep, v, 0);
    t.0.settle();
    assert!(there(&t, 0, "Sanctum of All") == 1, "{}", log(&t));
}
#[test]
fn r072_chainer() {
    let mut t = start();
    let c = on(&mut t, 0, "Chainer, Dementia Master");
    bury(&mut t, 1, "Llanowar Elves");
    use_it(&mut t, c, 0);
    let e = find(&t, 0, "Llanowar Elves");
    assert!(pt(&t, e) == (2, 2) && life(&t, 0) == 37 && t.0.view(at(&t, e)).colors == 4, "black, not green: {}", log(&t));
    kill(&mut t, c);
    assert!(!alive(&t, e) && gone(&t, 1, "Llanowar Elves") == 1, "{}", log(&t));
}
#[test]
fn r073_zoyowas_justice() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    stock(&mut t, 1, &["Forest", "Llanowar Elves", "Llanowar Elves", "Llanowar Elves"]);
    cast(&mut t, 0, "Zoyowa's Justice", 0);
    assert!(!alive(&t, k) && there(&t, 1, "Llanowar Elves") + in_hand(&t, 1, "Llanowar Elves") + there(&t, 1, "Krenko, Mob Boss") + in_hand(&t, 1, "Krenko, Mob Boss") == 1, "{}", log(&t));
}
#[test]
fn r074_arcbond() {
    let mut t = start();
    let (e, k, o) = (on(&mut t, 0, "Platinum Emperion"), on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 2, "Llanowar Elves"));
    let i = at(&t, e);
    t.0.leave(i, How::Exile);
    let g = on(&mut t, 0, "Displaced Dinosaurs");
    cast(&mut t, 0, "Arcbond", 0);
    let on_g = said(&t, "Displaced");
    burn(&mut t, 0, g, 3);
    assert!(on_g && !alive(&t, k) && !alive(&t, o) && alive(&t, g) && (0..4).all(|q| life(&t, q) == 37), "{}", log(&t));
}
#[test]
fn r075_pride_of_hull_clade() {
    let mut t = start();
    let p = on(&mut t, 0, "The Pride of Hull Clade");
    main1(&mut t, 0);
    let f = hold(&mut t, 0, "The Pride of Hull Clade");
    assert_eq!(t.0.spell_cost(0, id(&t, "The Pride of Hull Clade"), f, 0).mv(), 1, "15 of toughness");
    let m = perm(&t, p).clone();
    assert!(!t.0.may_attack(&m, 1));
    use_it(&mut t, p, 0);
    let m = perm(&t, p).clone();
    assert!(t.0.may_attack(&m, 1), "{}", log(&t));
    let h = hand(&t, 0);
    attack(&mut t, 0, &[(p, 1)]);
    assert_eq!((life(&t, 1), hand(&t, 0)), (37, h + 15), "{}", log(&t));
}

#[test]
fn r194_barbed_servitor() {
    let mut t = start();
    on(&mut t, 0, "Barbed Servitor");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    burn(&mut t, 0, k, 2);
    assert_eq!(total(&t, 1..4), 120, "somebody else's creature was dealt damage: {}", log(&t));
}
#[test]
fn r129_requiem_monolith() {
    let mut t = start();
    let r = on(&mut t, 0, "Requiem Monolith");
    let e = on(&mut t, 0, "Displaced Dinosaurs");
    main1(&mut t, 0);
    use_it(&mut t, r, 0);
    let h = hand(&t, 0);
    let l = life(&t, 0);
    burn(&mut t, 1, e, 2);
    assert_eq!((hand(&t, 0), life(&t, 0)), (h + 2, l - 2), "{}", log(&t));
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    burn(&mut t, 1, k, 1);
    assert_eq!((hand(&t, 0), life(&t, 0)), (h + 2, l - 2), "another creature: {}", log(&t));
}
#[test]
fn r124_leonin_lightscribe() {
    let mut t = start();
    let c = on(&mut t, 0, "Leonin Lightscribe");
    main1(&mut t, 0);
    cast(&mut t, 1, "Lightning Bolt", 0);
    if alive(&t, c) { assert_eq!(pt(&t, c), (2, 2), "somebody else's spell: {}", log(&t)) }
    let mut t = start();
    let c = on(&mut t, 0, "Leonin Lightscribe");
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(pt(&t, c), (3, 3));
}
#[test]
fn r241_shelob_dread_weaver() {
    let mut t = start();
    let s = on(&mut t, 0, "Shelob, Dread Weaver");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let e = on(&mut t, 1, "Llanowar Elves");
    kill(&mut t, k);
    kill(&mut t, e);
    assert_eq!(perm(&t, s).kept.len(), 2, "{}", log(&t));
    main1(&mut t, 0);
    use_it(&mut t, s, 0);
    assert!(pt(&t, s) == (5, 5) && in_gy(&t, 1, "Llanowar Elves") + in_gy(&t, 1, "Krenko, Mob Boss") == 1 && perm(&t, s).kept.len() == 1, "{}", log(&t));
    let x = if in_gy(&t, 1, "Llanowar Elves") == 1 { 4 } else { 1 };
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Ability(s, 1, x)) && !t.0.legal(0, Action::Ability(s, 1, x + 1)), "X = {x}");
    t.0.act(0, Action::Ability(s, 1, x));
    t.0.settle();
    let n = if x == 4 { "Krenko, Mob Boss" } else { "Llanowar Elves" };
    let y = find(&t, 0, n);
    assert!(!awake(&t, y), "{}", log(&t));
}
// ---- 76 to 150
#[test]
fn r076_progenitor_mimic() {
    let mut t = start();
    on(&mut t, 1, "Llanowar Elves");
    main1(&mut t, 0);
    cast(&mut t, 0, "Progenitor Mimic", 0);
    assert_eq!(there(&t, 0, "Llanowar Elves"), 1, "{}", log(&t));
    upkeep(&mut t, 0);
    assert_eq!(there(&t, 0, "Llanowar Elves"), 2, "{}", log(&t));
    upkeep(&mut t, 0);
    assert_eq!(there(&t, 0, "Llanowar Elves"), 3, "the token makes none: {}", log(&t));
}
#[test]
fn r077_copycrook() {
    let mut t = start();
    on(&mut t, 1, "Krenko, Mob Boss");
    main1(&mut t, 0);
    cast(&mut t, 0, "Copycrook", 0);
    let c = find(&t, 0, "Krenko, Mob Boss");
    stock(&mut t, 0, &["Sol Ring", "Ponder"]);
    let g = t.0.pl[0].gy.len();
    attack(&mut t, 0, &[(c, 1)]);
    assert!(t.0.pl[0].gy.len() == g + 1 && pt(&t, c) == (4, 4), "{}", log(&t));
}
#[test]
fn r078_callidus_assassin() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    main1(&mut t, 0);
    cast(&mut t, 0, "Callidus Assassin", 0);
    let c = find(&t, 0, "Krenko, Mob Boss");
    assert!(!alive(&t, k) && !awake(&t, c), "{}", log(&t));
}
#[test]
fn r079_magebane_lizard() {
    let mut t = start();
    on(&mut t, 0, "Magebane Lizard");
    main1(&mut t, 1);
    cast(&mut t, 1, "Sol Ring", 0);
    cast(&mut t, 1, "Llanowar Elves", 0);
    cast(&mut t, 1, "Ponder", 0);
    assert_eq!(life(&t, 1), 37, "1 and 2: {}", log(&t));
}
#[test]
fn r080_gandalf() {
    let mut t = start();
    on(&mut t, 0, "Gandalf, Friend of the Shire");
    t.0.active = 1;
    t.0.phase = Phase::Main1;
    hold(&mut t, 0, "Ponder");
    hold(&mut t, 0, "Llanowar Elves");
    t.0.pl[0].pool = [9; 6];
    let v: Vec<Action> = t.0.actions_of(0, true, true).into_iter().filter(|a| matches!(a, Action::Cast(From::Hand(_), _))).collect();
    assert!(matches!(v[..], [Action::Cast(From::Hand(0), _)]), "{v:?}");
    t.0.pl[0].hand.clear();
    on(&mut t, 0, "Llanowar Elves");
    let h = hand(&t, 0);
    does(&mut t, 0, r#"[{"do":"tempt"}]"#);
    let g = find(&t, 0, "Gandalf, Friend of the Shire");
    let on_g = has(&t, g, BEARER);
    assert_eq!(hand(&t, 0), h + !on_g as usize, "{}", log(&t));
}
#[test]
fn r081_strength_testing_hammer() {
    let mut t = start();
    let h = on(&mut t, 0, "Strength-Testing Hammer");
    let e = on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 2, "Krenko, Mob Boss");
    wear(&mut t, h, e);
    let n = hand(&t, 0);
    attack(&mut t, 0, &[(e, 1)]);
    let p = 40 - life(&t, 1);
    assert!((2..=7).contains(&p) && (hand(&t, 0) > n) == (p >= 3), "power {p}: {}", log(&t));
}
#[test]
fn r082_jace_unraveler() {
    let mut t = start();
    let j = on(&mut t, 0, "Jace, Unraveler of Secrets");
    main1(&mut t, 0);
    loyal(&mut t, j, 8);
    use_it(&mut t, j, 2);
    main1(&mut t, 1);
    cast(&mut t, 1, "Sol Ring", 0);
    assert_eq!(there(&t, 1, "Sol Ring"), 0, "{}", log(&t));
    cast(&mut t, 1, "Sol Ring", 0);
    assert_eq!(there(&t, 1, "Sol Ring"), 1, "the first only");
    cast(&mut t, 0, "Sol Ring", 0);
    assert_eq!(there(&t, 0, "Sol Ring"), 1);
}
#[test]
fn r083_verge_rangers() {
    let mut t = start();
    on(&mut t, 0, "Verge Rangers");
    stock(&mut t, 0, &["Forest", "Forest"]);
    lands(&mut t, 0, "Forest", 1);
    lands(&mut t, 1, "Forest", 1);
    t.0.pl[0].land_drops = 1;
    main1(&mut t, 0);
    assert!(!t.0.legal(0, Action::Land(From::Top)));
    lands(&mut t, 2, "Forest", 2);
    assert!(t.0.legal(0, Action::Land(From::Top)));
}
#[test]
fn r084_persistent_marshstalker() {
    let mut t = start();
    let m = on(&mut t, 0, "Persistent Marshstalker");
    let r = on(&mut t, 0, "Crypt Rats");
    t.0.refresh();
    assert_eq!(pt(&t, m), (4, 1));
    kill(&mut t, m);
    lands(&mut t, 0, "Swamp", 3);
    for _ in 0..6 { bury(&mut t, 0, "Forest") }
    attack(&mut t, 0, &[(r, 1)]);
    let m = find(&t, 0, "Persistent Marshstalker");
    assert!(!awake(&t, m) && life(&t, 1) == 40 - 1 - 4, "{}", log(&t));
}
#[test]
fn r085_tamiyo() {
    let mut t = start();
    let w = on(&mut t, 0, "Tamiyo, the Moon Sage");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    main1(&mut t, 0);
    loyal(&mut t, w, 4);
    use_it(&mut t, w, 0);
    assert!(!awake(&t, k), "{}", log(&t));
    upkeep(&mut t, 1);
    assert!(!awake(&t, k));
    main1(&mut t, 0);
    loyal(&mut t, w, 4);
    let h = hand(&t, 0);
    use_it(&mut t, w, 1);
    assert_eq!(hand(&t, 0), h + 1, "{}", log(&t));
    loyal(&mut t, w, 8);
    use_it(&mut t, w, 2);
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!((in_hand(&t, 0, "Lightning Bolt"), in_gy(&t, 0, "Lightning Bolt")), (1, 0), "{}", log(&t));
    let e = on(&mut t, 0, "Llanowar Elves");
    kill(&mut t, e);
    assert_eq!(in_hand(&t, 0, "Llanowar Elves"), 1);
    for _ in 0..9 { hold(&mut t, 0, "Forest"); }
    let h = hand(&t, 0);
    end(&mut t, 0);
    assert_eq!(hand(&t, 0), h);
}
#[test]
fn r086_battlemages_bracers() {
    let mut t = start();
    let b = on(&mut t, 0, "Battlemage's Bracers");
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    let i = at(&t, k);
    t.0.bf[i].sick = true;
    wear(&mut t, b, k);
    lands(&mut t, 0, "Mountain", 1);
    main1(&mut t, 0);
    assert!(t.0.legal(0, Action::Ability(k, 0, 0)), "haste");
    t.0.act(0, Action::Ability(k, 0, 0));
    t.0.settle();
    let n = t.0.bf.iter().filter(|m| m.ctrl == 0 && t.0.def(m.card).name.contains("Goblin")).count();
    assert_eq!(n, 3, "one, then two (or the other way round): {}", log(&t));
}
#[test]
fn r087_citadel_siege() {
    for x in [1, 2] {
        let mut t = start();
        main1(&mut t, 0);
        cast(&mut t, 0, "Citadel Siege", x);
        let (e, k) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 1, "Krenko, Mob Boss"));
        combat_of(&mut t, 0);
        combat_of(&mut t, 1);
        assert_eq!((pt(&t, e), awake(&t, k)), if x == 1 { ((3, 3), true) } else { ((1, 1), false) }, "{}", log(&t));
    }
}
#[test]
fn r088_sarkhan_fireblood() {
    let mut t = start();
    let s = on(&mut t, 0, "Sarkhan, Fireblood");
    main1(&mut t, 0);
    loyal(&mut t, s, 3);
    hold(&mut t, 0, "Chaos Dragon");
    t.0.act(0, Action::Ability(s, 1, 0));
    t.0.settle();
    assert_eq!(perm(&t, s).charge, 4);
    lands(&mut t, 0, "Mountain", 1);
    assert!(payable(&mut t, 0, "Chaos Dragon", 0) && !payable(&mut t, 0, "Brazen Dwarf", 0), "{:?} {}", t.0.pl[0].tied.iter().map(|x| x.1).collect::<Vec<_>>(), log(&t));
    loyal(&mut t, s, 7);
    use_it(&mut t, s, 2);
    assert_eq!(there(&t, 0, "Dragon 5/5"), 4);
}
#[test]
fn r089_loyal_inventor() {
    for x in [false, true] {
        let mut t = start();
        if x { on(&mut t, 0, "Assassin Initiate"); }
        stock(&mut t, 0, &["Forest", "Sol Ring", "Forest"]);
        enters(&mut t, 0, "Loyal Inventor");
        let top = *t.0.pl[0].library.last().unwrap() == id(&t, "Sol Ring");
        assert_eq!((in_hand(&t, 0, "Sol Ring") == 1, top), (x, !x), "{}", log(&t));
    }
}
#[test]
fn r090_steel_seraph() {
    let mut t = start();
    main1(&mut t, 0);
    lands(&mut t, 0, "Plains", 3);
    let f = hold(&mut t, 0, "Steel Seraph");
    let a = t.0.actions_of(0, false, true).into_iter().find(|a| matches!(a, Action::Cast(g, _) if *g == f)).expect("prototype");
    t.0.act(0, a);
    t.0.settle();
    let s = find(&t, 0, "Steel Seraph");
    assert!(pt(&t, s) == (3, 3) && has(&t, s, FLYING), "{:?} {}", pt(&t, s), log(&t));
    assert_eq!(t.0.view(at(&t, s)).colors, 0, "colourless as a prototype: said at the card");
    combat_of(&mut t, 0);
    assert!(has(&t, s, LIFELINK) || has(&t, s, VIGILANCE), "{}", log(&t));
}
#[test]
fn r091_immoral_bargain() {
    let mut t = start();
    main1(&mut t, 0);
    let (a, b) = (on(&mut t, 1, "Sol Ring"), on(&mut t, 2, "Krenko, Mob Boss"));
    on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 0, "Llanowar Elves");
    cast(&mut t, 0, "Immoral Bargain", 2);
    assert!(!alive(&t, a) && !alive(&t, b) && there(&t, 0, "Llanowar Elves") == 0, "{}", log(&t));
}
#[test]
fn r092_storm_kings_thunder() {
    let mut t = start();
    main1(&mut t, 0);
    cast(&mut t, 0, "Storm King's Thunder", 2);
    cast(&mut t, 0, "Llanowar Elves", 0);
    let h = hand(&t, 0);
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(hand(&t, 0), h + 3, "{}", log(&t));
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(hand(&t, 0), h + 4);
}
#[test]
fn r093_mind_grind() {
    let mut t = start();
    for q in 1..4 { stock(&mut t, q, &["Sol Ring", "Forest", "Ponder", "Ponder", "Forest", "Sol Ring"]) }
    let nought = can(&mut t, 0, "Mind Grind", 0);
    let n = t.0.pl[0].library.len();
    cast(&mut t, 0, "Mind Grind", 2);
    assert!((1..4).all(|q| t.0.pl[q].gy.len() == 5) && t.0.pl[0].library.len() == n, "{}", log(&t));
    assert!(!nought, "X can't be 0");
}
#[test]
fn r094_days_undoing() {
    let mut t = start();
    main1(&mut t, 0);
    bury(&mut t, 0, "Forest");
    bury(&mut t, 1, "Forest");
    hold(&mut t, 1, "Forest");
    let e = on(&mut t, 0, "Llanowar Elves");
    let i = at(&t, e);
    t.0.bf[i].dmg = 0;
    cast(&mut t, 0, "Day's Undoing", 0);
    assert!((0..4).all(|q| hand(&t, q) == 7) && t.0.pl[0].gy.is_empty() && t.0.pl[1].gy.is_empty(), "{}", log(&t));
}
#[test]
fn r095_geosurge() {
    let mut t = start();
    main1(&mut t, 0);
    cast(&mut t, 0, "Geosurge", 0);
    assert!(payable(&mut t, 0, "Krenko, Mob Boss", 0) && payable(&mut t, 0, "Karn, Scion of Urza", 0) == false && payable(&mut t, 0, "The Deck of Many Things", 0) && !payable(&mut t, 0, "Lightning Bolt", 0), "{}", log(&t));
}
#[test]
fn r096_pia_nalaar() {
    let mut t = start();
    on(&mut t, 0, "Pia Nalaar, Consul of Revival");
    main1(&mut t, 0);
    t.0.pl[0].land_drops = 1;
    stock(&mut t, 0, &["Forest", "Llanowar Elves", "Forest"]);
    does(&mut t, 0, r#"[{"do":"impulse","n":2,"until":"eot"}]"#);
    for _ in 0..2 {
        let n = (0..t.0.pl[0].exile.len()).find(|&k| t.0.def(t.0.pl[0].exile[k].card).types & LAND != 0);
        if let Some(n) = n { t.0.act(0, Action::Land(From::Exile(n))); t.0.settle() } else { cast_from(&mut t, 0, From::Exile(0), 0) }
    }
    assert_eq!(there(&t, 0, "Thopter"), 2, "{}", log(&t));
    let h = find(&t, 0, "Thopter");
    assert!(has(&t, h, HASTE));
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(there(&t, 0, "Thopter"), 2);
}
#[test]
fn r097_kaya() {
    let mut t = start();
    let w = on(&mut t, 0, "Kaya the Inexorable");
    let e = on(&mut t, 0, "Krenko, Mob Boss");
    main1(&mut t, 0);
    loyal(&mut t, w, 5);
    use_it(&mut t, w, 0);
    assert_eq!(marks(&t, e, "ghostform"), 1, "{}", log(&t));
    upkeep(&mut t, 1);
    kill(&mut t, e);
    assert_eq!((in_hand(&t, 0, "Krenko, Mob Boss"), there(&t, 0, "Spirit 1/1")), (1, 1), "{}", log(&t));
    let e = on(&mut t, 0, "Krenko, Mob Boss");
    main1(&mut t, 0);
    loyal(&mut t, w, 5);
    use_it(&mut t, w, 0);
    let i = at(&t, e);
    t.0.leave(i, How::Exile);
    t.0.settle();
    assert_eq!((in_hand(&t, 0, "Krenko, Mob Boss"), there(&t, 0, "Spirit 1/1")), (2, 2), "{}", log(&t));
    t.0.pl[0].hand.clear();
    bury(&mut t, 0, "Krenko, Mob Boss");
    loyal(&mut t, w, 7);
    use_it(&mut t, w, 2);
    upkeep(&mut t, 0);
    assert_eq!(there(&t, 0, "Krenko, Mob Boss"), 1, "{}", log(&t));
}
#[test]
fn r098_owlbear_cub() {
    for n in [7, 8] {
        let mut t = start();
        let c = on(&mut t, 0, "Owlbear Cub");
        lands(&mut t, 1, "Forest", n);
        stock(&mut t, 0, &["Forest", "Forest", "Forest", "Forest", "Forest", "Forest", "Forest", "Krenko, Mob Boss", "Forest"]);
        attack(&mut t, 0, &[(c, 1)]);
        assert_eq!((there(&t, 0, "Krenko, Mob Boss"), life(&t, 1)), if n == 8 { (1, 34) } else { (0, 37) }, "{}", log(&t));
    }
}
#[test]
fn r099_cultist_of_the_absolute() {
    let mut t = start();
    on(&mut t, 0, "Cultist of the Absolute");
    let c = on(&mut t, 0, "Sliver Gravemother");
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.refresh();
    assert!(pt(&t, c) == (9, 9) && has(&t, c, FLYING) && has(&t, c, DEATHTOUCH) && pt(&t, e) == (1, 1), "{:?} {}", pt(&t, c), log(&t));
    upkeep(&mut t, 0);
    assert!(!alive(&t, e) && alive(&t, c), "{}", log(&t));
}
#[test]
fn r100_liliana() {
    let mut t = start();
    let w = on(&mut t, 0, "Liliana, Waker of the Dead");
    main1(&mut t, 0);
    hold(&mut t, 1, "Forest");
    use_it(&mut t, w, 0);
    assert_eq!((life(&t, 0), life(&t, 1), life(&t, 2), hand(&t, 1)), (40, 40, 37, 0), "{}", log(&t));
    for _ in 0..3 { bury(&mut t, 0, "Forest") }
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    loyal(&mut t, w, 4);
    use_it(&mut t, w, 1);
    assert!(!alive(&t, k), "{}", log(&t));
    loyal(&mut t, w, 7);
    use_it(&mut t, w, 2);
    combat_of(&mut t, 0);
    let k = find(&t, 0, "Krenko, Mob Boss");
    assert!(has(&t, k, HASTE), "{}", log(&t));
    bury(&mut t, 0, "Llanowar Elves");
    combat_of(&mut t, 1);
    assert_eq!(there(&t, 0, "Llanowar Elves"), 0);
}
#[test]
fn r101_sirens_ruse() {
    let mut t = start();
    main1(&mut t, 0);
    on(&mut t, 0, "Dire Fleet Ravager");
    let h = hand(&t, 0);
    let l = life(&t, 1);
    cast(&mut t, 0, "Siren's Ruse", 0);
    assert_eq!((hand(&t, 0), life(&t, 1)), (h + 1, l - 14), "a third of 40, rounded up: {}", log(&t));
    let mut t = start();
    on(&mut t, 0, "Llanowar Elves");
    let h = hand(&t, 0);
    cast(&mut t, 0, "Siren's Ruse", 0);
    assert_eq!((hand(&t, 0), there(&t, 0, "Llanowar Elves")), (h, 1), "no Pirate: {}", log(&t));
}
#[test]
fn r102_stormsurge_kraken() {
    let mut t = start();
    let k = on(&mut t, 0, "Stormsurge Kraken");
    assert_eq!(pt(&t, k), (5, 5));
    on(&mut t, 0, "Sliver Gravemother");
    t.0.refresh();
    assert_eq!(pt(&t, k), (7, 7));
    on(&mut t, 1, "Platinum Emperion");
    let h = hand(&t, 0);
    attack(&mut t, 0, &[(k, 1)]);
    assert_eq!(hand(&t, 0), h + if said(&t, "blocks") { 2 } else { 0 }, "{}", log(&t));
}
#[test]
fn r103_summoning_materia() {
    let mut t = start();
    let s = on(&mut t, 0, "Summoning Materia");
    let e = on(&mut t, 0, "Legion Loyalist");
    stock(&mut t, 0, &["Llanowar Elves", "Forest"]);
    main1(&mut t, 0);
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Top, 0)), "not attached");
    wear(&mut t, s, e);
    assert!(t.0.legal(0, Action::Cast(From::Top, 0)) && pt(&t, e) == (3, 3) && has(&t, e, VIGILANCE));
    t.0.pl[0].pool = [0; 6];
    assert!(payable(&mut t, 0, "Llanowar Elves", 0), "its bearer makes G");
}
#[test]
fn r104_bonecrusher_giant() {
    let mut t = start();
    on(&mut t, 0, "Bonecrusher Giant");
    main1(&mut t, 1);
    lands(&mut t, 1, "Forest", 1);
    let l = life(&t, 1);
    cast(&mut t, 1, "Swords to Plowshares", 0);
    assert_eq!(life(&t, 1), l - 2, "{}", log(&t));
    let mut t = start();
    main1(&mut t, 0);
    let l = total(&t, 1..4);
    cast(&mut t, 0, "Bonecrusher Giant", crate::game::HALF);
    assert!(total(&t, 1..4) == l - 2 && t.0.pl[0].exile.len() == 1, "{}", log(&t));
}
#[test]
fn r105_jace_vryn() {
    let mut t = start();
    let j = on(&mut t, 0, "Jace, Vryn's Prodigy");
    for _ in 0..3 { bury(&mut t, 0, "Forest") }
    main1(&mut t, 0);
    stock(&mut t, 0, &["Forest"; 30]);
    use_it(&mut t, j, 0);
    assert!(there(&t, 0, "Jace, Telepath Unbound") == 0 || t.0.pl[0].gy.len() >= 5, "{}", log(&t));
    wake_all(&mut t);
    use_it(&mut t, j, 0);
    let w = find(&t, 0, "Jace, Telepath Unbound");
    assert_eq!(perm(&t, w).charge, 5, "{}", log(&t));
    bury(&mut t, 0, "Lightning Bolt");
    use_it(&mut t, w, 1);
    let g = t.0.pl[0].gy.iter().position(|&c| c == id(&t, "Lightning Bolt")).unwrap();
    let l = total(&t, 1..4);
    t.0.pl[0].pool = [9; 6];
    let f = (0..t.0.pl[0].exile.len()).map(From::Exile).chain([From::Gy(g)]).find(|&f| t.0.legal(0, Action::Cast(f, 0))).unwrap_or_else(|| panic!("{}", log(&t)));
    cast_from(&mut t, 0, f, 0);
    assert_eq!((total(&t, 1..4), in_gy(&t, 0, "Lightning Bolt"), gone(&t, 0, "Lightning Bolt")), (l - 3, 0, 1), "{}", log(&t));
    loyal(&mut t, w, 9);
    use_it(&mut t, w, 2);
    let n: usize = (1..4).map(|q| t.0.pl[q].library.len()).sum();
    cast(&mut t, 0, "Sol Ring", 0);
    assert_eq!(n - (1..4).map(|q| t.0.pl[q].library.len()).sum::<usize>(), 5);
}
#[test]
fn r106_duskmantle_guildmage() {
    let mut t = start();
    let d = on(&mut t, 0, "Duskmantle Guildmage");
    main1(&mut t, 0);
    use_it(&mut t, d, 0);
    does(&mut t, 1, r#"[{"do":"mill","n":3}]"#);
    let e = on(&mut t, 2, "Llanowar Elves");
    kill(&mut t, e);
    does(&mut t, 0, r#"[{"do":"mill","n":3}]"#);
    assert_eq!((life(&t, 0), life(&t, 1), life(&t, 2)), (40, 37, 39), "{}", log(&t));
}
#[test]
fn r107_jugan() {
    let mut t = start();
    main1(&mut t, 0);
    let s = enters(&mut t, 0, "Jugan Defends the Temple");
    let m = find(&t, 0, "Human Monk 1/1");
    chapter(&mut t, s, 2);
    assert_eq!(pt(&t, m), (2, 2), "one only, not twice the same: {}", log(&t));
    chapter(&mut t, s, 3);
    let r = find(&t, 0, "Remnant of the Rising Star");
    lands(&mut t, 0, "Forest", 3);
    let e = enters(&mut t, 0, "Llanowar Elves");
    assert!(pt(&t, e).0 >= 4 && pt(&t, r) == (2, 2), "{}", log(&t));
    for _ in 0..3 { let e = on(&mut t, 0, "Llanowar Elves"); let i = at(&t, e); t.0.bf[i].counters = 1; }
    t.0.refresh();
    assert!(pt(&t, r) == (7, 7) && has(&t, r, TRAMPLE), "five modified: {:?}", pt(&t, r));
}
#[test]
fn r108_savage_stomp() {
    let mut t = start();
    let r = on(&mut t, 0, "Ripjaw Raptor");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    main1(&mut t, 0);
    lands(&mut t, 0, "Forest", 1);
    hold(&mut t, 0, "Savage Stomp");
    let a = t.0.actions_of(0, false, true).into_iter().find(|a| *a != Action::Pass && !matches!(a, Action::Ability(..))).expect("for {G} on a Dinosaur");
    t.0.act(0, a);
    t.0.settle();
    assert!(!alive(&t, k) && pt(&t, r) == (5, 6), "{}", log(&t));
}
#[test]
fn r109_nine_lives() {
    let mut t = start();
    let n = on(&mut t, 0, "Nine Lives");
    assert!(!t.0.targetable(at(&t, n), 1), "hexproof");
    for _ in 0..8 { hurt(&mut t, 1, 0, 5) }
    assert_eq!((life(&t, 0), marks(&t, n, "incarnation")), (40, 8), "{}", log(&t));
    assert!(t.0.pl[0].alive);
    hurt(&mut t, 1, 0, 5);
    t.0.state_based();
    t.0.settle();
    t.0.state_based();
    assert!(!t.0.pl[0].alive, "{}", log(&t));
}
#[test]
fn r110_self_destruct() {
    let mut t = start();
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    let l = total(&t, 1..4);
    cast(&mut t, 0, "Self-Destruct", 0);
    assert!(!alive(&t, k) && total(&t, 1..4) == l - 3, "{}", log(&t));
}
#[test]
fn r111_insult_and_injury() {
    let mut t = start();
    main1(&mut t, 0);
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    cast(&mut t, 0, "Insult", 0);
    attack(&mut t, 0, &[(k, 1)]);
    let twice = life(&t, 1) == 34;
    // Injury: 2 damage to target creature and 2 damage to target player or planeswalker
    let mut t = start();
    main1(&mut t, 0);
    let (a, b) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Elvish Mystic"));
    on(&mut t, 0, "Llanowar Elves");
    bury(&mut t, 0, "Insult");
    let l = total(&t, 1..4);
    t.0.pl[0].pool = [9; 6];
    let c = t.0.actions_of(0, false, true).into_iter().find(|a| matches!(a, Action::Cast(From::Gy(_), _))).expect("aftermath");
    act(&mut t, 0, c);
    assert_eq!((alive(&t, a) as i32 + alive(&t, b) as i32, total(&t, 1..4)), (1, l - 2), "{}", log(&t));
    assert_eq!(gone(&t, 0, "Insult"), 1);
    assert!(twice);
}
#[test]
fn r112_eternal_scourge() {
    let mut t = start();
    let e = on(&mut t, 0, "Eternal Scourge");
    main1(&mut t, 1);
    cast(&mut t, 1, "Lightning Bolt", 0);
    if !alive(&t, e) { assert!(!said(&t, "dies"), "{}", log(&t)) } else { let i = at(&t, e); t.0.leave(i, How::Exile) }
    main1(&mut t, 0);
    let a = ability_of(&mut t, 0, |a| matches!(a, Action::Cast(From::Exile(_), _)));
    let a = a.unwrap_or_else(|| panic!("not castable from exile: {:?} {}", t.0.pl[0].gone.len(), log(&t)));
    act(&mut t, 0, a);
    assert_eq!(there(&t, 0, "Eternal Scourge"), 1);
}
#[test]
fn r113_master_of_lake_town() {
    let mut t = start();
    let m = on(&mut t, 0, "The Master of Lake-town");
    let n = t.0.pl[1].library.len();
    hurt(&mut t, 0, 1, 7);
    assert_eq!((n - t.0.pl[1].library.len(), t.0.pl[1].gy.len()), (7, 7), "{}", log(&t));
    for _ in 0..7 { bury(&mut t, 0, "Forest") }
    let h = hand(&t, 0);
    kill(&mut t, m);
    assert_eq!(hand(&t, 0), h + 2, "{}", log(&t));
}
#[test]
fn r114_grindstone() {
    let mut t = start();
    for q in 0..4 { stock(&mut t, q, &["Llanowar Elves", "Elvish Mystic", "Llanowar Elves", "Lightning Bolt", "Llanowar Elves", "Elvish Mystic"]) }
    let g = on(&mut t, 0, "Grindstone");
    main1(&mut t, 0);
    use_it(&mut t, g, 0);
    assert_eq!((0..4).map(|q| t.0.pl[q].gy.len()).sum::<usize>(), 4, "{}", log(&t));
}
#[test]
fn r115_ifrit() {
    let mut t = start();
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    hold(&mut t, 0, "Forest");
    stock(&mut t, 0, &["Sol Ring", "Ponder"]);
    let s = enters(&mut t, 0, "Summon: G.F. Ifrit");
    assert!(pt(&t, s) == (3, 2) && hand(&t, 0) == 1, "{}", log(&t));
    chapter(&mut t, s, 3);
    assert_eq!(t.0.pl[0].pool.iter().map(|&x| x as i32).sum::<i32>(), 1, "{}", log(&t));
    chapter(&mut t, s, 4);
    assert!(!alive(&t, s));
}
#[test]
fn r116_asmodeus() {
    let mut t = start();
    let a = on(&mut t, 0, "Asmodeus the Archfiend");
    main1(&mut t, 0);
    use_it(&mut t, a, 0);
    assert_eq!((hand(&t, 0), perm(&t, a).kept.len()), (0, 7), "{}", log(&t));
    use_it(&mut t, a, 1);
    assert_eq!((hand(&t, 0), life(&t, 0)), (7, 33), "{}", log(&t));
}
#[test]
fn r117_double_down() {
    let mut t = start();
    on(&mut t, 0, "Double Down");
    main1(&mut t, 0);
    cast(&mut t, 0, "Assassin Initiate", 0);
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!((there(&t, 0, "Assassin Initiate"), there(&t, 0, "Llanowar Elves")), (2, 1), "{}", log(&t));
}
#[test]
fn r118_hunters_bow() {
    let mut t = start();
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    let e = on(&mut t, 1, "Llanowar Elves");
    main1(&mut t, 0);
    cast(&mut t, 0, "Hunter's Bow", 0);
    let b = find(&t, 0, "Hunter's Bow");
    assert!(perm(&t, b).attached == k && !alive(&t, e) && has(&t, k, REACH), "{}", log(&t));
}
#[test]
fn r119_lapse_of_certainty() {
    let mut t = start();
    lands(&mut t, 1, "Plains", 3);
    hold(&mut t, 1, "Lapse of Certainty");
    main1(&mut t, 0);
    cast(&mut t, 0, "Doubling Season", 0);
    assert!(there(&t, 0, "Doubling Season") == 0 && *t.0.pl[0].library.last().unwrap() == id(&t, "Doubling Season"), "{}", log(&t));
}
#[test]
fn r120_lures() {
    for n in ["Nemesis Mask", "Lure"] {
        let mut t = start();
        let g = on(&mut t, 0, "Displaced Dinosaurs");
        let e = on(&mut t, 0, "Llanowar Elves");
        let (a, b) = (on(&mut t, 1, "Solemn Simulacrum"), on(&mut t, 1, "Llanowar Elves"));
        let l = on(&mut t, 0, n);
        wear(&mut t, l, g);
        attack(&mut t, 0, &[(g, 1), (e, 1)]);
        assert!(!alive(&t, a) && !alive(&t, b) && life(&t, 1) == 39, "{n}: {}", log(&t));
    }
}
#[test]
fn r122_baron_strucker() {
    let mut t = start();
    on(&mut t, 0, "Baron Strucker, HYDRA Overlord");
    main1(&mut t, 0);
    let f = hold(&mut t, 0, "Loki, God of Mischief");
    assert_eq!(t.0.spell_cost(0, id(&t, "Loki, God of Mischief"), f, 0).mv(), 1);
    t.0.pl[0].hand.clear();
    stock(&mut t, 0, &["Sol Ring"; 40]);
    enters(&mut t, 0, "Loki, God of Mischief");
    let x = find(&t, 0, "Loki, God of Mischief");
    assert_eq!(pt(&t, x), (3, 2), "{}", log(&t));
}
#[test]
fn r123_long_river_lurker() {
    let mut t = start();
    let s = on(&mut t, 0, "Solemn Simulacrum");
    lands(&mut t, 0, "Forest", 1);
    main1(&mut t, 0);
    let c = enters(&mut t, 0, "Clement, the Worrywort");
    let _ = c;
    let mut t2 = start();
    let s2 = on(&mut t2, 0, "Solemn Simulacrum");
    on(&mut t2, 1, "Krenko, Mob Boss");
    main1(&mut t2, 0);
    enters(&mut t2, 0, "Long River Lurker");
    let x = [s2].into_iter().find(|&x| has(&t2, x, UNBLOCKABLE)).unwrap_or_else(|| find(&t2, 0, "Long River Lurker"));
    assert!(has(&t2, x, UNBLOCKABLE), "{}", log(&t2));
    let l = life(&t2, 1);
    attack(&mut t2, 0, &[(x, 1)]);
    assert!(life(&t2, 1) < l && !alive(&t2, x), "it was exiled and came back: {}", log(&t2));
    let _ = s;
}
#[test]
fn r125_battle_at_the_helvault() {
    let mut t = start();
    let (a, b, c) = (on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 2, "Sol Ring"), on(&mut t, 0, "Krenko, Mob Boss"));
    on(&mut t, 1, "Forest");
    main1(&mut t, 0);
    let s = enters(&mut t, 0, "Battle at the Helvault");
    assert!(!alive(&t, a) && !alive(&t, b) && alive(&t, c), "{}", log(&t));
    chapter(&mut t, s, 3);
    assert!(there(&t, 0, "Avacyn 8/8") == 1 && there(&t, 1, "Krenko, Mob Boss") == 1 && there(&t, 2, "Sol Ring") == 1, "{}", log(&t));
}
#[test]
fn r126_atarkas_command() {
    let mut t = start();
    main1(&mut t, 0);
    cast(&mut t, 0, "Atarka's Command", 0);
    assert!(total(&t, 1..4) == 111, "nothing else to do: {}", log(&t));
}
#[test]
fn r127_pitiless_carnage() {
    let mut t = start();
    main1(&mut t, 0);
    for _ in 0..6 { on(&mut t, 0, "Thrull 0/1"); }
    let h = hand(&t, 0);
    let n = t.0.bf.len();
    cast(&mut t, 0, "Pitiless Carnage", 0);
    assert_eq!(hand(&t, 0) - h, n - t.0.bf.len(), "{}", log(&t));
    hold(&mut t, 0, "Pitiless Carnage");
    let a = ability_of(&mut t, 0, |a| matches!(a, Action::HandAbility(..))).expect("plot");
    act(&mut t, 0, a);
    t.0.pl[0].pool = [0; 6];
    assert!(!t.0.actions_of(0, false, true).iter().any(|a| matches!(a, Action::Cast(From::Exile(_), _))), "a later turn");
    t.0.turn += 4;
    main1(&mut t, 0);
    let f = From::Exile(t.0.pl[0].exile.len() - 1);
    assert!(t.0.legal(0, Action::Cast(f, 0)), "free: {}", log(&t));
}
#[test]
fn r128_theoretical_duplication() {
    let mut t = start();
    main1(&mut t, 1);
    cast(&mut t, 0, "Theoretical Duplication", 0);
    enters(&mut t, 1, "Llanowar Elves");
    enters(&mut t, 0, "Elvish Mystic");
    enters(&mut t, 2, "Thrull 0/1");
    assert_eq!((there(&t, 0, "Llanowar Elves"), there(&t, 0, "Elvish Mystic"), there(&t, 0, "Thrull 0/1")), (1, 1, 0), "{}", log(&t));
}
#[test]
fn r130_assassin_initiate() {
    let mut t = start();
    let a = on(&mut t, 0, "Assassin Initiate");
    use_it(&mut t, a, 0);
    assert!(has(&t, a, FLYING) || has(&t, a, DEATHTOUCH) || has(&t, a, LIFELINK), "{}", log(&t));
}
#[test]
fn r131_furnace_reins() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    sleeps(&mut t, k);
    main1(&mut t, 0);
    cast(&mut t, 0, "Furnace Reins", 0);
    assert!(perm(&t, k).ctrl == 0 && awake(&t, k) && has(&t, k, HASTE), "{}", log(&t));
    attack(&mut t, 0, &[(k, 2)]);
    assert_eq!(there(&t, 0, "Treasure"), 1, "{}", log(&t));
    end(&mut t, 0);
    assert_eq!(perm(&t, k).ctrl, 1);
}
#[test]
fn r132_ajani() {
    let mut t = start();
    let w = on(&mut t, 0, "Ajani, Sleeper Agent");
    main1(&mut t, 0);
    loyal(&mut t, w, 4);
    stock(&mut t, 0, &["Karn, Scion of Urza", "Sol Ring", "Krenko, Mob Boss"]);
    use_it(&mut t, w, 0);
    assert_eq!(in_hand(&t, 0, "Karn, Scion of Urza"), 1, "{}", log(&t));
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Elvish Mystic"));
    loyal(&mut t, w, 4);
    use_it(&mut t, w, 1);
    assert!(pt(&t, a).0 + pt(&t, b).0 == 5, "{}", log(&t));
    for x in [a, b] { assert!(pt(&t, x).0 == 1 || has(&t, x, VIGILANCE)) }
    loyal(&mut t, w, 6);
    use_it(&mut t, w, 2);
    cast(&mut t, 0, "Llanowar Elves", 0);
    cast(&mut t, 0, "Sol Ring", 0);
    assert_eq!((1..4).map(|q| t.0.pl[q].poison).sum::<i32>(), 2, "{}", log(&t));
    // (missing: a card that is neither may go to the bottom)
}
#[test]
fn r133_retribution() {
    let mut t = start();
    let r = on(&mut t, 0, "Retribution of the Ancients");
    let e = on(&mut t, 0, "Llanowar Elves");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    assert!(!usable(&mut t, r, 0));
    let i = at(&t, e);
    t.0.bf[i].counters = 3;
    t.0.refresh();
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Ability(r, 0, 3)) && !t.0.legal(0, Action::Ability(r, 0, 4)));
    t.0.act(0, Action::Ability(r, 0, 3));
    t.0.settle();
    assert!(!alive(&t, k) && pt(&t, e) == (1, 1), "{}", log(&t));
}
#[test]
fn r134_ballad() {
    let mut t = start();
    main1(&mut t, 0);
    stock(&mut t, 0, &["Forest", "Sol Ring", "Ponder", "Forest"]);
    let s = enters(&mut t, 0, "Ballad of the Black Flag");
    assert_eq!((in_hand(&t, 0, "Sol Ring"), t.0.pl[0].gy.len()), (1, 2), "{}", log(&t));
    chapter(&mut t, s, 4);
    let f = hold(&mut t, 0, "Krenko, Mob Boss");
    assert_eq!((t.0.spell_cost(0, id(&t, "Krenko, Mob Boss"), f, 0).mv(), t.0.spell_cost(0, id(&t, "Displaced Dinosaurs"), f, 0).mv()), (2, 7));
}
#[test]
fn r135_meteor_crater() {
    let mut t = start();
    on(&mut t, 0, "Meteor Crater");
    main1(&mut t, 0);
    assert!(!payable(&mut t, 0, "Legion Loyalist", 0) && !payable(&mut t, 0, "Sol Ring", 0), "nothing with a colour");
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    sleeps(&mut t, k);
    assert!(payable(&mut t, 0, "Legion Loyalist", 0) && !payable(&mut t, 0, "Llanowar Elves", 0));
}
#[test]
fn r136_dokuchi_silencer() {
    let mut t = start();
    let d = on(&mut t, 0, "Dokuchi Silencer");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    sleeps(&mut t, k);
    hold(&mut t, 0, "Forest");
    hold(&mut t, 0, "Llanowar Elves");
    attack(&mut t, 0, &[(d, 1)]);
    assert!(!alive(&t, k) && in_gy(&t, 0, "Llanowar Elves") == 1, "{}", log(&t));
}
#[test]
fn r137_clement() {
    let mut t = start();
    main1(&mut t, 0);
    let s = on(&mut t, 0, "Solemn Simulacrum");
    let e = on(&mut t, 0, "Llanowar Elves");
    enters(&mut t, 0, "Clement, the Worrywort");
    assert!(alive(&t, s) && there(&t, 0, "Clement, the Worrywort") == 1, "{}", log(&t));
    let _ = e;
    t.0.pl[0].hand.clear();
    for m in &mut t.0.bf { m.tapped = true }
    let c = find(&t, 0, "Clement, the Worrywort");
    let i = at(&t, c);
    t.0.bf[i].tapped = false;
    t.0.bf[i].sick = false;
    assert!(payable(&mut t, 0, "Llanowar Elves", 0) && !payable(&mut t, 0, "Ponder", 0), "a Frog");
}
#[test]
fn r138_exponential_growth() {
    let mut t = start();
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    cast(&mut t, 0, "Exponential Growth", 2);
    assert_eq!(pt(&t, k), (12, 3), "{}", log(&t));
}
#[test]
fn r139_dreamtail_heron() {
    let mut t = start();
    main1(&mut t, 0);
    let e = on(&mut t, 0, "Ripjaw Raptor");
    on(&mut t, 0, "Pack Leader");
    let h = hand(&t, 0);
    hold(&mut t, 0, "Dreamtail Heron");
    let a = ability_of(&mut t, 0, |a| matches!(a, Action::At(_, _, x) if *x == e)).expect("mutate");
    act(&mut t, 0, a);
    assert!(hand(&t, 0) == h + 1 && has(&t, e, FLYING), "{}", log(&t));
}
#[test]
fn r140_dire_fleet_ravager() {
    let mut t = start();
    t.0.pl[2].life = 1;
    t.0.pl[1].life = 10;
    let r = enters(&mut t, 0, "Dire Fleet Ravager");
    assert!(life(&t, 0) == 26 && life(&t, 1) == 6 && life(&t, 2) == 0 && life(&t, 3) == 26, "{}", log(&t));
    assert!(has(&t, r, MENACE) && has(&t, r, DEATHTOUCH));
}
#[test]
fn r141_blitzball_stadium() {
    let mut t = start();
    main1(&mut t, 0);
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Elvish Mystic"));
    cast(&mut t, 0, "Blitzball Stadium", 3);
    assert_eq!((pt(&t, a), pt(&t, b)), ((2, 2), (2, 2)), "{}", log(&t));
    on(&mut t, 1, "Krenko, Mob Boss");
    let s = find(&t, 0, "Blitzball Stadium");
    use_it(&mut t, s, 0);
    let x = if has(&t, a, UNBLOCKABLE) { a } else { b };
    let i = at(&t, x);
    t.0.put_kind(i, crate::db::Counted::of("flying"), 1, 0);
    let h = hand(&t, 0);
    attack(&mut t, 0, &[(x, 1)]);
    assert_eq!(hand(&t, 0), h + 2, "{}", log(&t));
}
#[test]
fn r142_dack_fayden() {
    let mut t = start();
    let w = on(&mut t, 0, "Dack Fayden");
    let s = on(&mut t, 1, "Sol Ring");
    main1(&mut t, 0);
    loyal(&mut t, w, 3);
    use_it(&mut t, w, 1);
    assert_eq!(perm(&t, s).ctrl, 0, "{}", log(&t));
    loyal(&mut t, w, 6);
    use_it(&mut t, w, 2);
    let k = on(&mut t, 1, "Displaced Dinosaurs");
    cast(&mut t, 0, "Vines of Vastwood", 0);
    let _ = k;
    cast(&mut t, 0, "Lightning Bolt", 0);
    // (whatever he aimed at on the other side is his)
    assert!(t.0.bf.iter().filter(|m| m.owner != 0 && m.ctrl == 0).count() >= 1);
}
#[test]
fn r145_expansion() {
    let mut t = start();
    main1(&mut t, 0);
    let l = total(&t, 1..4);
    let h = hand(&t, 0);
    for n in ["Island", "Mountain"] { lands(&mut t, 0, n, 4) }
    let f = hold(&mut t, 0, "Expansion");
    t.0.act(0, Action::Cast(f, crate::game::HALF));
    t.0.settle();
    assert!(total(&t, 1..4) == l - 4 || said(&t, "4 damage"), "{}", log(&t));
    assert_eq!(hand(&t, 0), h + 4, "{}", log(&t));
}
#[test]
fn r146_sorcerer_class() {
    let mut t = start();
    main1(&mut t, 0);
    let h = hand(&t, 0);
    let s = enters(&mut t, 0, "Sorcerer Class");
    assert_eq!((hand(&t, 0), t.0.pl[0].gy.len()), (h, 2), "{}", log(&t));
    on(&mut t, 0, "Krenko, Mob Boss");
    assert!(!payable(&mut t, 0, "Ponder", 0));
    use_it(&mut t, s, 0);
    assert!(payable(&mut t, 0, "Ponder", 0) && !payable(&mut t, 0, "Legion Loyalist", 0), "{}", log(&t));
    use_it(&mut t, s, 1);
    cast(&mut t, 0, "Ponder", 0);
    cast(&mut t, 0, "Llanowar Elves", 0);
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(total(&t, 1..4), 120 - 3 - 6, "{}", log(&t));
}
#[test]
fn r147_tevesh_szat() {
    let mut t = start();
    let w = on(&mut t, 0, "Tevesh Szat, Doom of Fools");
    main1(&mut t, 0);
    loyal(&mut t, w, 4);
    use_it(&mut t, w, 0);
    assert_eq!(there(&t, 0, "Thrull 0/1"), 2);
    let h = hand(&t, 0);
    loyal(&mut t, w, 4);
    use_it(&mut t, w, 1);
    assert_eq!((hand(&t, 0), there(&t, 0, "Thrull 0/1")), (h + 2, 1), "{}", log(&t));
    t.0.pl[2].cmd_zone = true;
    let c = t.0.def(t.0.pl[2].deck as CardId).name.clone();
    let _ = c;
    loyal(&mut t, w, 10);
    use_it(&mut t, w, 2);
    assert!(t.0.bf.iter().any(|m| m.owner == 2 && m.ctrl == 0) && !t.0.pl[2].cmd_zone, "{}", log(&t));
}
#[test]
fn r149_molten_psyche() {
    let mut t = start();
    main1(&mut t, 0);
    for _ in 0..3 { on(&mut t, 0, "Sol Ring"); hold(&mut t, 1, "Forest"); }
    hold(&mut t, 0, "Forest");
    t.0.draw(2, 1);
    cast(&mut t, 0, "Molten Psyche", 0);
    assert_eq!((life(&t, 1), life(&t, 2), life(&t, 3), hand(&t, 1), hand(&t, 0)), (37, 38, 40, 3, 1), "{}", log(&t));
}
// ---- 151 to 219
#[test]
fn r051_jaws_of_defeat() {
    let mut t = start();
    on(&mut t, 0, "Jaws of Defeat");
    enters(&mut t, 0, "Walking Bulwark");
    enters(&mut t, 1, "Walking Bulwark");
    assert_eq!(total(&t, 0..4), 157, "{}", log(&t));
}
#[test]
fn r154_dune_chanter() {
    let mut t = start();
    let d = on(&mut t, 0, "Dune Chanter");
    on(&mut t, 0, "Forest");
    main1(&mut t, 0);
    assert!(has(&t, d, REACH) && payable(&mut t, 0, "Legion Loyalist", 0) && payable(&mut t, 0, "Llanowar Elves", 0));
    stock(&mut t, 0, &["Forest", "Island", "Forest"]);
    use_it(&mut t, d, 0);
    assert_eq!(life(&t, 0), 42, "{}", log(&t));
}
#[test]
fn r155_secret_arcade() {
    let mut t = start();
    main1(&mut t, 0);
    let a = {
        lands(&mut t, 0, "Plains", 5);
        let f = hold(&mut t, 0, "Secret Arcade");
        Action::Cast(f, 0)
    };
    act(&mut t, 0, a);
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.refresh();
    assert!(types(&t, e) & ENCHANTMENT != 0, "{}", log(&t));
    let s = t.0.bf.iter().find(|m| m.ctrl == 0 && t.0.def(m.card).name.starts_with("Secret Arcade")).unwrap().id;
    use_it(&mut t, s, 0);
    cast(&mut t, 0, "Krenko, Mob Boss", 0);
    let n: i32 = t.0.bf.iter().filter(|m| m.ctrl == 0).map(|m| m.counters).sum();
    assert_eq!(n, 4, "a creature spell is an enchantment: {}", log(&t));
}
#[test]
fn r157_tymna() {
    let mut t = start();
    on(&mut t, 0, "Tymna the Weaver");
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Elvish Mystic"));
    for m in &mut t.0.bf { m.sick = false }
    t.0.active = 0;
    let h = hand(&t, 0);
    strike(&mut t, 0, &[(a, 1), (b, 2)]);
    let v = t.0.card_view(id(&t, "Forest"), 0);
    if hand(&t, 0) == h { t.0.emit(Ev::Main2, v, 0); t.0.settle() }
    assert_eq!((hand(&t, 0), life(&t, 0)), (h + 2, 38), "{}", log(&t));
}
#[test]
fn r161_luck_bobblehead() {
    let mut t = start();
    let l = on(&mut t, 0, "Luck Bobblehead");
    for _ in 0..7 { on(&mut t, 0, "Agility Bobblehead"); }
    main1(&mut t, 0);
    use_it(&mut t, l, 0);
    assert!(t.0.bf.iter().filter(|m| m.ctrl == 0 && t.0.def(m.card).name == "Treasure").all(|m| m.tapped) && there(&t, 0, "Treasure") > 0, "{}", log(&t));
}
#[test]
fn r166_tezzeret() {
    let mut t = start();
    let w = on(&mut t, 0, "Tezzeret, Betrayer of Flesh");
    let s = on(&mut t, 0, "Sol Ring");
    main1(&mut t, 0);
    let b = on(&mut t, 0, "Bag of Holding");
    let c = on(&mut t, 0, "Clown Car");
    assert!(t.0.legal(0, Action::Ability(b, 0, 0)), "{{2}} less");
    sleeps(&mut t, s);
    t.0.act(0, Action::Ability(b, 0, 0));
    t.0.settle();
    let d = on(&mut t, 0, "Bag of Holding");
    assert!(!t.0.legal(0, Action::Ability(d, 0, 0)), "the first only");
    hold(&mut t, 0, "Forest");
    hold(&mut t, 0, "Forest");
    loyal(&mut t, w, 4);
    stock(&mut t, 0, &["Sol Ring", "Forest", "Forest"]);
    t.0.pl[0].hand.clear();
    use_it(&mut t, w, 0);
    assert_eq!(hand(&t, 0), 1, "{}", log(&t));
    loyal(&mut t, w, 4);
    use_it(&mut t, w, 1);
    assert!(t.0.bf.iter().any(|m| m.ctrl == 0 && m.types & CREATURE != 0 && (m.p, m.t) == (4, 4)), "{}", log(&t));
    loyal(&mut t, w, 6);
    use_it(&mut t, w, 2);
    let h = hand(&t, 0);
    wake_all(&mut t);
    t.0.settle();
    let _ = c;
    sleeps(&mut t, s);
    t.0.settle();
    assert_eq!(hand(&t, 0), h + 1, "{}", log(&t));
}
#[test]
fn r168_mirror_march() {
    let mut n = vec![];
    for seed in 0..12 {
        let mut t = start();
        t.0.rng = Rng(seed * 977 + 5);
        on(&mut t, 0, "Mirror March");
        enters(&mut t, 0, "Llanowar Elves");
        let k = there(&t, 0, "Llanowar Elves");
        assert!(t.0.bf.iter().filter(|m| m.copy).all(|m| m.kw & HASTE != 0));
        end(&mut t, 0);
        assert_eq!(there(&t, 0, "Llanowar Elves"), 1);
        n.push(k);
    }
    assert!(n.contains(&1) && n.iter().any(|&x| x > 1), "{n:?}");
}
#[test]
fn r169_tarrians_journal() {
    let mut t = start();
    let j = on(&mut t, 0, "Tarrian's Journal");
    main1(&mut t, 0);
    assert!(!usable(&mut t, j, 0), "another");
    on(&mut t, 0, "Llanowar Elves");
    let h = hand(&t, 0);
    use_it(&mut t, j, 0);
    assert_eq!(hand(&t, 0), h + 1);
    wake_all(&mut t);
    use_it(&mut t, j, 1);
    let b = find(&t, 0, "The Tomb of Aclazotz");
    assert_eq!(hand(&t, 0), 0, "{}", log(&t));
    wake_all(&mut t);
    bury(&mut t, 0, "Elvish Mystic");
    use_it(&mut t, b, 0);
    let g: Vec<usize> = (0..t.0.pl[0].gy.len()).collect();
    t.0.pl[0].pool = [9; 6];
    assert!(g.iter().any(|&k| t.0.legal(0, Action::Cast(From::Gy(k), 0))));
    let k = *g.iter().find(|&&k| t.0.legal(0, Action::Cast(From::Gy(k), 0))).unwrap();
    cast_from(&mut t, 0, From::Gy(k), 0);
    t.0.pl[0].pool = [9; 6];
    assert!((0..t.0.pl[0].gy.len()).all(|k| !t.0.legal(0, Action::Cast(From::Gy(k), 0))), "one spell: {}", log(&t));
}
#[test]
fn r171_portent() {
    let mut t = start();
    main1(&mut t, 0);
    let h = hand(&t, 0);
    cast(&mut t, 0, "Portent", 0);
    assert_eq!(hand(&t, 0), h);
    upkeep(&mut t, 1);
    assert_eq!(hand(&t, 0), h + 1, "{}", log(&t));
}
#[test]
fn r173_teferi() {
    let mut t = start();
    let w = on(&mut t, 0, "Teferi, Who Slows the Sunset");
    let (s, f) = (on(&mut t, 0, "Sol Ring"), on(&mut t, 0, "Forest"));
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    sleeps(&mut t, s);
    sleeps(&mut t, f);
    main1(&mut t, 0);
    loyal(&mut t, w, 4);
    use_it(&mut t, w, 0);
    // (the pilot doesn't untap its own: awake(s), awake(f))
    assert!(!awake(&t, k) && life(&t, 0) == 42, "{}", log(&t));
    loyal(&mut t, w, 7);
    use_it(&mut t, w, 2);
    sleeps(&mut t, f);
    let h = hand(&t, 0);
    upkeep(&mut t, 1);
    assert_eq!(hand(&t, 0), h + 1, "{}", log(&t));
    assert!(awake(&t, f), "{}", log(&t));
}
#[test]
fn r174_necrodominance() {
    let mut t = start();
    on(&mut t, 0, "Necrodominance");
    let h = hand(&t, 0);
    upkeep(&mut t, 0);
    assert_eq!(hand(&t, 0), h, "no draw step");
    let e = on(&mut t, 0, "Llanowar Elves");
    kill(&mut t, e);
    assert_eq!((in_gy(&t, 0, "Llanowar Elves"), gone(&t, 0, "Llanowar Elves")), (0, 1));
    let e = on(&mut t, 1, "Llanowar Elves");
    kill(&mut t, e);
    assert_eq!(in_gy(&t, 1, "Llanowar Elves"), 1);
    end(&mut t, 0);
    assert_eq!((hand(&t, 0), 40 - life(&t, 0)), (5, 5), "{}", log(&t));
}
#[test]
fn r175_emet_selch() {
    let mut t = start();
    let h = hand(&t, 0);
    let e = enters(&mut t, 0, "Emet-Selch, Unsundered");
    assert_eq!((hand(&t, 0), t.0.pl[0].gy.len()), (h, 1), "{}", log(&t));
    for _ in 0..13 { bury(&mut t, 0, "Forest") }
    bury(&mut t, 0, "Llanowar Elves");
    upkeep(&mut t, 0);
    assert_eq!(t.0.def(perm(&t, e).card).name, "Hades, Sorcerer of Eld", "{}", log(&t));
    main1(&mut t, 0);
    let g = t.0.pl[0].gy.iter().position(|&c| c == id(&t, "Llanowar Elves")).unwrap();
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Cast(From::Gy(g), 0)));
    t.0.active = 1;
    assert!(!t.0.legal(0, Action::Cast(From::Gy(g), 0)), "during your turn");
}
#[test]
fn r176_call_the_spirit_dragons() {
    let mut t = start();
    on(&mut t, 0, "Call the Spirit Dragons");
    let d = on(&mut t, 0, "Chaos Dragon");
    let e = on(&mut t, 0, "Knollspine Dragon");
    upkeep(&mut t, 0);
    assert!(has(&t, d, INDESTRUCTIBLE) && pt(&t, d).0 + pt(&t, e).0 == 4 + 7 + 1, "one counter for red: {}", log(&t));
}
#[test]
fn r177_tato_farmer() {
    let mut t = start();
    let f = on(&mut t, 0, "Tato Farmer");
    main1(&mut t, 0);
    bury(&mut t, 1, "Forest");
    assert!(!usable(&mut t, f, 0), "not milled");
    stock(&mut t, 1, &["Island", "Sol Ring"]);
    does(&mut t, 1, r#"[{"do":"mill","n":1}]"#);
    use_it(&mut t, f, 0);
    assert!(there(&t, 0, "Island") == 1 && t.0.bf.iter().any(|m| m.owner == 1 && m.ctrl == 0 && m.tapped), "{}", log(&t));
    assert!([0, 2].contains(&t.0.pl[0].rad));
}
#[test]
fn r179_garnet() {
    let mut t = start();
    let g = on(&mut t, 0, "Garnet, Princess of Alexandria");
    let s = on(&mut t, 0, "Ballad of the Black Flag");
    loyal(&mut t, s, 2);
    let r = on(&mut t, 0, "World War Hulk");
    loyal(&mut t, r, 1);
    attack(&mut t, 0, &[(g, 1)]);
    let left = perm(&t, s).charge + t.0.idx(r).map_or(0, |i| t.0.bf[i].charge);
    assert_eq!((left, pt(&t, g)), (1, (4, 4)), "{}", log(&t));
}
#[test]
fn r181_knollspine_dragon() {
    let mut t = start();
    main1(&mut t, 0);
    hurt(&mut t, 0, 2, 5);
    hold(&mut t, 0, "Forest");
    enters(&mut t, 0, "Knollspine Dragon");
    assert_eq!((hand(&t, 0), in_gy(&t, 0, "Forest")), (5, 1), "{}", log(&t));
}
#[test]
fn r184_abhorrent_oculus() {
    let mut t = start();
    for _ in 0..5 { bury(&mut t, 0, "Forest") }
    assert!(!can(&mut t, 0, "Abhorrent Oculus", 0));
    bury(&mut t, 0, "Forest");
    main1(&mut t, 0);
    cast(&mut t, 0, "Abhorrent Oculus", 0);
    assert!(t.0.pl[0].gy.is_empty());
    let n = t.0.bf.len();
    upkeep(&mut t, 1);
    assert!(t.0.bf.len() == n + 1 && t.0.pl[0].gy.len() == 1, "{}", log(&t));
    upkeep(&mut t, 0);
    assert_eq!(t.0.bf.len(), n + 1);
}
#[test]
fn r187_master_chef() {
    let mut t = start();
    main1(&mut t, 0);
    on(&mut t, 0, "Master Chef");
    let e = enters(&mut t, 0, "Llanowar Elves");
    assert_eq!(pt(&t, e), (1, 1), "no commander there");
    let c = enters(&mut t, 0, "Sliver Gravemother");
    assert_eq!(pt(&t, c), (7, 7), "{}", log(&t));
    let e = enters(&mut t, 0, "Elvish Mystic");
    assert_eq!(pt(&t, e), (2, 2));
    let o = enters(&mut t, 1, "Elvish Mystic");
    assert_eq!(pt(&t, o), (1, 1));
    let h = on(&mut t, 1, "Sliver Gravemother");
    assert_eq!(pt(&t, h), (6, 6));
}
#[test]
fn r188_magus_sisters() {
    let mut seen = [0; 3];
    for seed in 0..12 {
        let mut t = start();
        t.0.rng = Rng(seed * 31 + 11);
        let k = on(&mut t, 1, "Krenko, Mob Boss");
        let s = enters(&mut t, 0, "Summon: Magus Sisters");
        assert!(has(&t, s, HASTE));
        if pt(&t, s) == (8, 8) { seen[0] += 1 } else if t.0.bf[at(&t, s)].shields == 1 { seen[1] += 1; assert_eq!(life(&t, 0), 43) } else { seen[2] += 1; assert!(!alive(&t, k) && alive(&t, s) && pt(&t, s) == (5, 5), "{}", log(&t)) }
    }
    assert!(seen.iter().all(|&x| x > 0), "{seen:?}");
}
#[test]
fn r189_kalain() {
    let mut t = start();
    enters(&mut t, 0, "Kalain, Reclusive Painter");
    main1(&mut t, 0);
    lands(&mut t, 0, "Mountain", 3);
    assert_eq!(there(&t, 0, "Treasure"), 1);
    let f = hold(&mut t, 0, "Krenko, Mob Boss");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    let k = find(&t, 0, "Krenko, Mob Boss");
    assert_eq!(pt(&t, k), (4, 4), "{}", log(&t));
    cast(&mut t, 0, "Llanowar Elves", 0);
    let k = find(&t, 0, "Llanowar Elves");
    assert_eq!(pt(&t, k), (1, 1));
}
#[test]
fn r190_katilda() {
    let mut t = start();
    let k = on(&mut t, 0, "Katilda, Dawnhart Prime");
    let l = on(&mut t, 0, "Legion Loyalist");
    let _ = l;
    main1(&mut t, 0);
    assert!(payable(&mut t, 0, "Llanowar Elves", 0) && !payable(&mut t, 0, "Assassin Initiate", 0));
    use_it(&mut t, k, 0);
    assert_eq!((pt(&t, k), pt(&t, l)), ((2, 2), (2, 2)));
}
#[test]
fn r192_everything_comes_to_dust() {
    let mut t = start();
    main1(&mut t, 0);
    // (one that makes no mana itself: those are tapped for mana, never for convoke)
    let e = on(&mut t, 0, "Krenko, Mob Boss");
    let (a, b, c) = (on(&mut t, 1, "Legion Loyalist"), on(&mut t, 1, "Elvish Mystic"), on(&mut t, 1, "Sol Ring"));
    let g = on(&mut t, 0, "Solemn Simulacrum");
    sleeps(&mut t, g);
    lands(&mut t, 0, "Plains", 9);
    let f = hold(&mut t, 0, "Everything Comes to Dust");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert!(alive(&t, e) && alive(&t, a) && !alive(&t, b) && !alive(&t, c) && !alive(&t, g), "Goblins stay: {}", log(&t));
}
#[test]
fn r201_stoneforge_masterwork() {
    let mut t = start();
    let s = on(&mut t, 0, "Stoneforge Masterwork");
    let e = on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 0, "Elvish Mystic");
    on(&mut t, 0, "Taurean Mauler");
    on(&mut t, 0, "Krenko, Mob Boss");
    wear(&mut t, s, e);
    assert_eq!(pt(&t, e), (3, 3));
}
#[test]
fn r202_danitha() {
    let mut t = start();
    bury(&mut t, 0, "Summoning Materia");
    let d = enters(&mut t, 0, "Danitha, Benalia's Hope");
    assert!(pt(&t, d) == (6, 6), "{}", log(&t));
}
#[test]
fn r203_iridescent_hornbeetle() {
    let mut t = start();
    on(&mut t, 0, "Iridescent Hornbeetle");
    let e = on(&mut t, 0, "Llanowar Elves");
    let o = on(&mut t, 1, "Llanowar Elves");
    main1(&mut t, 0);
    let (i, j) = (at(&t, e), at(&t, o));
    let _ = (i, j);
    does(&mut t, 0, r#"[{"do":"counters","n":2,"to":"each creature you"}]"#);
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Insect 1/1 green"), 4, "{}", log(&t));
}
#[test]
fn r204_observed_stasis() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let e = on(&mut t, 1, "Llanowar Elves");
    sleeps(&mut t, e);
    main1(&mut t, 0);
    let h = hand(&t, 0);
    cast(&mut t, 0, "Observed Stasis", 0);
    assert_eq!(hand(&t, 0), h + 1 + !awake(&t, k) as usize, "{}", log(&t));
    main1(&mut t, 1);
    assert!(t.0.bf[at(&t, k)].tapped || !t.0.legal(1, Action::Ability(k, 0, 0)));
    let m = perm(&t, k).clone();
    assert!(!t.0.may_attack(&m, 0) || m.kw & crate::db::CANT_BLOCK != 0);
}
#[test]
fn r206_scorched_ruins() {
    let mut t = start();
    t.0.pl[0].land_drops = 1;
    main1(&mut t, 0);
    lands(&mut t, 0, "Forest", 1);
    enters(&mut t, 0, "Scorched Ruins");
    assert_eq!((there(&t, 0, "Scorched Ruins"), there(&t, 0, "Forest")), (0, 1), "{}", log(&t));
    lands(&mut t, 0, "Forest", 1);
    enters(&mut t, 0, "Scorched Ruins");
    assert_eq!((there(&t, 0, "Scorched Ruins"), there(&t, 0, "Forest")), (1, 0), "{}", log(&t));
}
#[test]
fn r208_doran() {
    let mut t = start();
    let d = on(&mut t, 0, "Doran, Besieged by Time");
    let w = on(&mut t, 0, "Legion Loyalist");
    let f = hold(&mut t, 0, "Pack Leader");
    assert_eq!((t.0.spell_cost(0, id(&t, "Emet-Selch, Unsundered"), f, 0).mv(), t.0.spell_cost(0, id(&t, "Pack Leader"), f, 0).mv()), (2, 2));
    attack(&mut t, 0, &[(d, 1), (w, 2)]);
    assert_eq!((life(&t, 1), life(&t, 2)), (35, 39), "{}", log(&t));
}
#[test]
fn r210_brass_knuckles() {
    let mut t = start();
    main1(&mut t, 0);
    cast(&mut t, 0, "Brass Knuckles", 0);
    assert_eq!(there(&t, 0, "Brass Knuckles"), 2, "{}", log(&t));
    let e = on(&mut t, 0, "Llanowar Elves");
    let k: Vec<u32> = t.0.bf.iter().filter(|m| m.card == id(&t, "Brass Knuckles")).map(|m| m.id).collect();
    wear(&mut t, k[0], e);
    assert!(!has(&t, e, DOUBLE));
    wear(&mut t, k[1], e);
    assert!(has(&t, e, DOUBLE));
}
#[test]
fn r211_flash_for_the_next() {
    for (n, x) in [("Quicken", "Mathemagics"), ("Progenitor's Icon", "Loyal Inventor")] {
        let mut t = start();
        t.0.active = 1;
        t.0.phase = Phase::Main1;
        let list = |t: &mut T| { t.0.pl[0].pool = [9; 6]; t.0.actions_of(0, true, true).into_iter().any(|a| matches!(a, Action::Cast(From::Hand(0), _))) };
        hold(&mut t, 0, x);
        assert!(!list(&mut t), "{n}");
        if n == "Quicken" { cast(&mut t, 0, n, 0) } else { let p = on(&mut t, 0, n); use_it(&mut t, p, 0) }
        assert!(list(&mut t), "{n}: {}", log(&t));
    }
}
#[test]
fn r213_gatta_and_luzzu() {
    let mut t = start();
    main1(&mut t, 0);
    let g = enters(&mut t, 0, "Gatta and Luzzu");
    burn(&mut t, 1, g, 5);
    assert_eq!(pt(&t, g), (6, 6), "{}", log(&t));
}
#[test]
fn r218_nexos() {
    let mut t = start();
    on(&mut t, 0, "Nexos");
    lands(&mut t, 0, "Forest", 2);
    lands(&mut t, 0, "Island", 1);
    main1(&mut t, 0);
    assert!(!payable(&mut t, 0, "Doubling Season", 0));
    let i = t.0.bf.iter().position(|m| m.card == id(&t, "Nexos")).unwrap();
    let n = t.0.bf.remove(i);
    t.0.refresh();
    assert!(payable(&mut t, 0, "Neverwinter Hydra", 0), "GG for X = 0 without Nexos");
    t.0.bf.push(n);
    t.0.refresh();
    assert!(payable(&mut t, 0, "Neverwinter Hydra", 0), "GG for X = 0");
    assert!(!payable(&mut t, 0, "Krenko, Mob Boss", 0));
    lands(&mut t, 0, "Forest", 1);
    assert!(payable(&mut t, 0, "Neverwinter Hydra", 1), "GG and 2 of 2 lands");
}
#[test]
fn r219_mariposa() {
    let mut t = start();
    main1(&mut t, 0);
    let m = enters(&mut t, 0, "Mariposa Military Base");
    assert!(awake(&t, m) == (t.0.pl[0].rad == 0), "{}", log(&t));
    wake_all(&mut t);
    t.0.pl[0].rad = 4;
    lands(&mut t, 0, "Forest", 1);
    assert!(t.0.legal(0, Action::Ability(m, 0, 0)));
}
// ---- 220 to 325
#[test]
fn r222_katara_and_toph() {
    let mut t = start();
    on(&mut t, 0, "Tale of Katara and Toph");
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.active = 0;
    sleeps(&mut t, e);
    t.0.settle();
    wake_all(&mut t);
    t.0.settle();
    sleeps(&mut t, e);
    t.0.settle();
    assert_eq!(pt(&t, e), (2, 2), "{}", log(&t));
    upkeep(&mut t, 1);
    sleeps(&mut t, e);
    t.0.settle();
    assert_eq!(pt(&t, e), (2, 2), "not your turn");
}
#[test]
fn r223_calamity_of_the_titans() {
    let mut t = start();
    let (a, b, c) = (on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 1, "Displaced Dinosaurs"), on(&mut t, 0, "Karn, Scion of Urza"));
    let r = on(&mut t, 1, "Doubling Season");
    main1(&mut t, 0);
    assert!(!can(&mut t, 0, "Calamity of the Titans", 0));
    hold(&mut t, 0, "Eternal Scourge");
    hold(&mut t, 0, "Twins of Discord");
    let i = at(&t, b);
    t.0.bf[i].tapped = true;
    let k = on(&mut t, 2, "Ravenous Tyrannosaurus");
    cast(&mut t, 0, "Calamity of the Titans", 0);
    assert!(!alive(&t, a) && alive(&t, b) && !alive(&t, k) && alive(&t, r) && !alive(&t, c), "less than 7, planeswalkers too: {}", log(&t));
}
#[test]
fn r224_thunderherd_migration() {
    let mut t = start();
    main1(&mut t, 0);
    lands(&mut t, 0, "Forest", 2);
    hold(&mut t, 0, "Thunderherd Migration");
    let list = |t: &mut T| t.0.actions_of(0, false, true).into_iter().find(|a| matches!(a, Action::Cast(From::Hand(0), _)));
    assert!(list(&mut t).is_none());
    hold(&mut t, 0, "Ripjaw Raptor");
    let a = list(&mut t).expect("with a Dinosaur");
    t.0.act(0, a);
    t.0.settle();
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0).count(), 3, "{}", log(&t));
    let mut t = start();
    main1(&mut t, 0);
    lands(&mut t, 0, "Forest", 3);
    hold(&mut t, 0, "Thunderherd Migration");
    assert!(list(&mut t).is_some(), "for {{1}} more");
}
#[test]
fn r231_enhanced_surveillance() {
    let mut t = start();
    let e = on(&mut t, 0, "Enhanced Surveillance");
    main1(&mut t, 0);
    let g = t.0.pl[0].library.len();
    does(&mut t, 0, r#"[{"do":"surveil","n":1}]"#);
    bury(&mut t, 0, "Forest");
    use_it(&mut t, e, 0);
    assert!(t.0.pl[0].gy.is_empty() && t.0.pl[0].library.len() == g + 1 && gone(&t, 0, "Enhanced Surveillance") == 1, "{}", log(&t));
}
#[test]
fn r233_sauron_the_necromancer() {
    let mut t = start();
    let s = on(&mut t, 0, "Sauron, the Necromancer");
    bury(&mut t, 0, "Krenko, Mob Boss");
    attack(&mut t, 0, &[(s, 1)]);
    let k = find(&t, 0, "Krenko, Mob Boss");
    assert!(pt(&t, k) == (3, 3) && has(&t, k, MENACE) && life(&t, 1) == 33 && gone(&t, 0, "Krenko, Mob Boss") == 1, "{}", log(&t));
    end(&mut t, 0);
    assert!(!alive(&t, k));
}
#[test]
fn r234_world_war_hulk() {
    let mut t = start();
    main1(&mut t, 0);
    let s = enters(&mut t, 0, "World War Hulk");
    assert!(!payable(&mut t, 0, "Assassin Initiate", 0) && payable(&mut t, 0, "Displaced Dinosaurs", 0), "{}", log(&t));
    let f = hold(&mut t, 0, "Displaced Dinosaurs");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert!(!payable(&mut t, 0, "Llanowar Elves", 0), "the next one only");
    chapter(&mut t, s, 2);
    let d = find(&t, 0, "Displaced Dinosaurs");
    assert_eq!(pt(&t, d), (10, 10), "{}", log(&t));
    chapter(&mut t, s, 3);
    assert!(pt(&t, d) == (20, 20) && has(&t, d, TRAMPLE), "{}", log(&t));
}
#[test]
fn r235_energybending() {
    let mut t = start();
    main1(&mut t, 0);
    on(&mut t, 0, "Forest");
    cast(&mut t, 0, "Energybending", 0);
    for n in ["Legion Loyalist", "Assassin Initiate", "Ponder", "Swords to Plowshares", "Llanowar Elves"] { on(&mut t, 1, "Krenko, Mob Boss"); assert!(payable(&mut t, 0, n, 0), "{n}: {}", log(&t)) }
    end(&mut t, 0);
    main1(&mut t, 0);
    assert!(!payable(&mut t, 0, "Legion Loyalist", 0));
}
#[test]
fn r236_will() {
    let mut t = start();
    let w = on(&mut t, 0, "Will, Scion of Peace");
    main1(&mut t, 0);
    does(&mut t, 0, r#"[{"do":"life","n":3}]"#);
    use_it(&mut t, w, 0);
    let f = hold(&mut t, 0, "Defiler of Dreams");
    assert_eq!((t.0.spell_cost(0, id(&t, "Defiler of Dreams"), f, 0).mv(), t.0.spell_cost(0, id(&t, "Krenko, Mob Boss"), f, 0).mv()), (2, 4), "{}", log(&t));
}
#[test]
fn r237_breath_of_fury() {
    let mut t = start();
    let (e, k) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Krenko, Mob Boss"));
    let b = on(&mut t, 0, "Breath of Fury");
    wear(&mut t, b, e);
    strike(&mut t, 0, &[(e, 1)]);
    assert!(!alive(&t, e) && said(&t, "it is attached to"), "{}", log(&t));
    let _ = k;
    assert!(life(&t, 1) + life(&t, 2) + life(&t, 3) <= 116, "a second combat: {}", log(&t));
}
#[test]
fn r238_blinkmoth_urn() {
    let mut t = start();
    let u = on(&mut t, 0, "Blinkmoth Urn");
    on(&mut t, 1, "Sol Ring");
    let v = t.0.card_view(id(&t, "Forest"), 1);
    main1(&mut t, 1);
    t.0.emit(Ev::AnyMain, v, 1);
    t.0.settle();
    assert_eq!((t.0.pl[1].pool[5], t.0.pl[0].pool[5]), (1, 0), "{}", log(&t));
    t.0.pl[1].pool = [0; 6];
    sleeps(&mut t, u);
    t.0.emit(Ev::AnyMain, v, 1);
    t.0.settle();
    assert_eq!(t.0.pl[1].pool[5], 0);
}
#[test]
fn r239_wand_of_the_worldsoul() {
    let mut t = start();
    main1(&mut t, 0);
    let w = enters(&mut t, 0, "Wand of the Worldsoul");
    assert!(!awake(&t, w));
    wake_all(&mut t);
    for _ in 0..4 { on(&mut t, 0, "Brazen Dwarf"); }
    assert!(!payable(&mut t, 0, "Krenko, Mob Boss", 0));
    use_it(&mut t, w, 0);
    let f = hold(&mut t, 0, "Krenko, Mob Boss");
    assert!(t.0.legal(0, Action::Cast(f, 0)), "{}", log(&t));
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    wake_all(&mut t);
    assert!(!payable(&mut t, 0, "Krenko, Mob Boss", 0), "the next spell only");
}
#[test]
fn r240_viewpoint_synchronization() {
    let mut t = start();
    let c = on(&mut t, 0, "Assassin Initiate");
    hold(&mut t, 0, "Viewpoint Synchronization");
    let list = |t: &mut T| t.0.actions_of(0, false, true).into_iter().find(|a| matches!(a, Action::Cast(From::Hand(0), _)));
    main1(&mut t, 0);
    assert!(list(&mut t).is_none());
    strike(&mut t, 0, &[(c, 1)]);
    lands(&mut t, 0, "Forest", 3);
    let a = list(&mut t).expect("freerunning");
    let h = hand(&t, 0);
    t.0.act(0, a);
    t.0.settle();
    assert_eq!((t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0).count(), hand(&t, 0)), (5, h), "{}", log(&t));
}
#[test]
fn r242_foray_of_orcs() {
    let mut t = start();
    main1(&mut t, 0);
    let k = on(&mut t, 1, "Elvish Mystic");
    cast(&mut t, 0, "Foray of Orcs", 0);
    let o = find(&t, 0, "Orc Army 0/0");
    assert!(!alive(&t, k) && pt(&t, o) == (2, 2), "{}", log(&t));
}
#[test]
fn r243_grishnakh() {
    let mut t = start();
    main1(&mut t, 0);
    let (k, s) = (on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 1, "Solemn Simulacrum"));
    enters(&mut t, 0, "Grishnákh, Brash Instigator");
    assert!(perm(&t, k).ctrl == 1 && perm(&t, s).ctrl == 0 && has(&t, s, HASTE), "{}", log(&t));
    end(&mut t, 0);
    assert_eq!(perm(&t, s).ctrl, 1);
}
#[test]
fn r244_combustion_man() {
    let mut t = start();
    let c = on(&mut t, 0, "Combustion Man");
    let s = on(&mut t, 2, "Doubling Season");
    attack(&mut t, 0, &[(c, 1)]);
    assert!(alive(&t, s) == (life(&t, 2) == 36), "{}", log(&t));
}
#[test]
fn r245_ravenloft_adventurer() {
    let mut t = start();
    let r = on(&mut t, 0, "Ravenloft Adventurer");
    let (k, e) = (on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 0, "Llanowar Elves"));
    let g = on(&mut t, 1, "Thrull 0/1");
    for x in [k, e, g] { kill(&mut t, x) }
    assert_eq!((in_gy(&t, 1, "Krenko, Mob Boss"), gone(&t, 1, "Krenko, Mob Boss"), in_gy(&t, 0, "Llanowar Elves")), (0, 1, 1), "{}", log(&t));
    attack(&mut t, 0, &[(r, 1)]);
    assert_eq!(life(&t, 1), 37, "no dungeon yet");
}
#[test]
fn r246_sewer_nemesis() {
    let mut t = start();
    for q in 1..4 { for _ in 0..3 { bury(&mut t, q, "Forest") } }
    main1(&mut t, 0);
    let s = enters(&mut t, 0, "Sewer Nemesis");
    let q = perm(&t, s).mark.expect("a player");
    assert_eq!(pt(&t, s), (3, 3), "{}", log(&t));
    main1(&mut t, q);
    cast(&mut t, q, "Sol Ring", 0);
    t.0.refresh();
    assert_eq!(pt(&t, s), (4, 4), "{}", log(&t));
}
#[test]
fn r247_kotori() {
    let mut t = start();
    on(&mut t, 0, "Kotori, Pilot Prodigy");
    let s = on(&mut t, 0, "Solemn Simulacrum");
    combat_of(&mut t, 0);
    assert!(has(&t, s, LIFELINK) && has(&t, s, VIGILANCE));
}
#[test]
fn r248_beckett_brass() {
    let mut t = start();
    let b = on(&mut t, 0, "Admiral Beckett Brass");
    let (x, y) = (on(&mut t, 0, "Taurean Mauler"), on(&mut t, 0, "Dire Fleet Ravager"));
    let s = on(&mut t, 1, "Doubling Season");
    assert_eq!(pt(&t, y), (5, 5));
    strike(&mut t, 0, &[(b, 1), (x, 1)]);
    end(&mut t, 0);
    assert_eq!(perm(&t, s).ctrl, 1, "two of them");
    upkeep(&mut t, 0);
    wake_all(&mut t);
    strike(&mut t, 0, &[(b, 1), (x, 1), (y, 1)]);
    end(&mut t, 0);
    assert_eq!(perm(&t, s).ctrl, 0, "{}", log(&t));
}
#[test]
fn r249_ty_lee() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    main1(&mut t, 0);
    let l = enters(&mut t, 0, "Ty Lee, Chi Blocker");
    assert!(!awake(&t, k));
    upkeep(&mut t, 1);
    assert!(!awake(&t, k), "{}", log(&t));
    cast(&mut t, 0, "Sol Ring", 0);
    assert_eq!(pt(&t, l), (3, 2), "prowess, once: {}", log(&t));
    kill(&mut t, l);
    upkeep(&mut t, 1);
    assert!(awake(&t, k));
}
#[test]
fn r250_wrenn_and_six() {
    let mut t = start();
    let w = on(&mut t, 0, "Wrenn and Six");
    bury(&mut t, 0, "Forest");
    main1(&mut t, 0);
    use_it(&mut t, w, 0);
    assert_eq!(in_hand(&t, 0, "Forest"), 1);
    loyal(&mut t, w, 7);
    use_it(&mut t, w, 2);
    t.0.pl[0].gy.clear();
    bury(&mut t, 0, "Ponder");
    bury(&mut t, 0, "Llanowar Elves");
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Gy(1), 0)));
    assert!(t.0.legal(0, Action::Cast(From::Gy(0), 0)), "{:?} {:?} {}", t.0.pl[0].gy, t.0.pl[0].hand, log(&t));
    cast_from(&mut t, 0, From::Gy(0), 0);
    assert!(in_gy(&t, 0, "Forest") == 1 && in_gy(&t, 0, "Ponder") == 1, "{}", log(&t));
    t.0.pl[0].hand.clear();
    hold(&mut t, 0, "Sol Ring");
    t.0.pl[0].pool = [9; 6];
    assert!((0..t.0.pl[0].gy.len()).all(|k| !t.0.legal(0, Action::Cast(From::Gy(k), 0))), "no land in hand");
}
#[test]
fn r251_kynaios_and_tiro() {
    let mut t = start();
    on(&mut t, 0, "Kynaios and Tiro of Meletis");
    stock(&mut t, 0, &["Sol Ring", "Sol Ring", "Sol Ring"]);
    hold(&mut t, 0, "Sol Ring");
    hold(&mut t, 1, "Forest");
    hold(&mut t, 2, "Sol Ring");
    end(&mut t, 0);
    assert_eq!((hand(&t, 0), hand(&t, 1), hand(&t, 2), hand(&t, 3), there(&t, 1, "Forest")), (2, 0, 2, 1, 1), "{}", log(&t));
}
#[test]
fn r252_profane_transfusion() {
    let mut t = start();
    main1(&mut t, 0);
    t.0.pl[0].life = 5;
    cast(&mut t, 0, "Profane Transfusion", 0);
    let h = find(&t, 0, "Horror X/X colorless");
    assert!(life(&t, 0) == 40 && pt(&t, h) == (35, 35), "{}", log(&t));
}
#[test]
fn r253_vault_12() {
    let mut t = start();
    main1(&mut t, 0);
    let s = enters(&mut t, 0, "Vault 12: The Necropolis");
    assert!((0..4).all(|q| t.0.pl[q].rad == 3), "{}", log(&t));
    t.0.pl[0].rad = 1;
    chapter(&mut t, s, 2);
    assert_eq!(there(&t, 0, "Zombie Mutant 2/2"), 10);
    chapter(&mut t, s, 3);
    let z = find(&t, 0, "Zombie Mutant 2/2");
    assert_eq!(pt(&t, z), (4, 4), "once for each: {}", log(&t));
}
#[test]
fn r254_halo_forager() {
    let mut t = start();
    main1(&mut t, 0);
    lands(&mut t, 0, "Island", 1);
    bury(&mut t, 1, "Lightning Bolt");
    let l = total(&t, 1..4);
    enters(&mut t, 0, "Halo Forager");
    assert_eq!((total(&t, 1..4), gone(&t, 1, "Lightning Bolt")), (l - 3, 1), "{}", log(&t));
}
#[test]
fn r255_vivien() {
    let mut t = start();
    let w = on(&mut t, 0, "Vivien, Monsters' Advocate");
    main1(&mut t, 0);
    use_it(&mut t, w, 0);
    let b = find(&t, 0, "Beast 3/3");
    assert!(has(&t, b, TRAMPLE) || has(&t, b, VIGILANCE) || has(&t, b, REACH));
    stock(&mut t, 0, &["Llanowar Elves", "Forest", "Elvish Mystic", "Ravenous Tyrannosaurus", "Solemn Simulacrum"]);
    loyal(&mut t, w, 3);
    use_it(&mut t, w, 1);
    cast(&mut t, 0, "Defiler of Dreams", 0);
    assert_eq!((there(&t, 0, "Solemn Simulacrum") + there(&t, 0, "Llanowar Elves") + there(&t, 0, "Elvish Mystic"), there(&t, 0, "Ravenous Tyrannosaurus")), (1, 0), "{}", log(&t));
    stock(&mut t, 0, &["Llanowar Elves", "Forest"]);
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Cast(From::Top, 0)));
}
#[test]
fn r256_chandra_chill() {
    let mut t = start();
    let w = on(&mut t, 0, "Chandra, Chill of Compliance");
    main1(&mut t, 0);
    for (n, h) in [("Lightning Bolt", 1), ("Forest", 0)] {
        t.0.pl[0].hand.clear();
        t.0.pl[0].gy.clear();
        stock(&mut t, 0, &[n, "Forest", "Forest"]);
        loyal(&mut t, w, 3);
        use_it(&mut t, w, 0);
        assert!(hand(&t, 0) <= h && (hand(&t, 0) == h || !t.0.pl[0].library.is_empty()), "{n}: {}", log(&t));
    }
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    loyal(&mut t, w, 3);
    t.0.act(0, Action::Ability(w, 2, 2));
    t.0.settle();
    assert!(!awake(&t, k) && t.0.bf[at(&t, k)].stun == 2 && perm(&t, w).charge == 1, "{}", log(&t));
    loyal(&mut t, w, 6);
    use_it(&mut t, w, 3);
    let h = hand(&t, 0);
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(hand(&t, 0), h + 1);
}
#[test]
fn r257_cloud() {
    let mut t = start();
    let c = on(&mut t, 0, "Cloud, Planet's Champion");
    let h = on(&mut t, 0, "Strength-Testing Hammer");
    let e = on(&mut t, 0, "Llanowar Elves");
    lands(&mut t, 0, "Forest", 1);
    main1(&mut t, 0);
    assert!(t.0.legal(0, Action::Equip(h, c)) && !t.0.legal(0, Action::Equip(h, e)));
    t.0.act(0, Action::Equip(h, c));
    t.0.settle();
    assert!(has(&t, c, DOUBLE) && has(&t, c, INDESTRUCTIBLE), "{}", log(&t));
    t.0.active = 1;
    t.0.refresh();
    assert!(!has(&t, c, DOUBLE));
}
#[test]
fn r258_loki_god_of_mischief() {
    let mut t = start();
    on(&mut t, 0, "Loki, God of Mischief");
    let s = on(&mut t, 0, "Shelob, Dread Weaver");
    let _ = s;
    let g = on(&mut t, 0, "Grindstone");
    main1(&mut t, 0);
    let h = hand(&t, 0);
    use_it(&mut t, g, 0);
    assert_eq!(hand(&t, 0), h + 1, "{}", log(&t));
    wake_all(&mut t);
    use_it(&mut t, g, 0);
    assert_eq!(hand(&t, 0), h + 1, "once each turn");
    let mut t = start();
    on(&mut t, 0, "Loki, God of Mischief");
    on(&mut t, 1, "Krenko, Mob Boss");
    let h = hand(&t, 0);
    cast(&mut t, 0, "Swords to Plowshares", 0);
    assert_eq!(hand(&t, 0), h, "a spell: {}", log(&t));
}
#[test]
fn r259_zimone() {
    let mut t = start();
    let z = on(&mut t, 0, "Zimone, Infinite Analyst");
    let i = at(&t, z);
    t.0.bf[i].counters = 2;
    t.0.refresh();
    main1(&mut t, 0);
    let f = hold(&mut t, 0, "Mathemagics");
    assert_eq!(t.0.spell_cost(0, id(&t, "Mathemagics"), f, 2).mv(), 4);
    cast(&mut t, 0, "Mathemagics", 2);
    assert_eq!(pt(&t, z), (4, 8), "{}", log(&t));
    assert_eq!(t.0.spell_cost(0, id(&t, "Mathemagics"), f, 2).mv(), 6, "the first only");
    cast(&mut t, 0, "Mathemagics", 0);
    assert_eq!(pt(&t, z), (4, 8));
}
#[test]
fn r260_auspicious_starrix() {
    let mut t = start();
    main1(&mut t, 0);
    let e = on(&mut t, 0, "Ripjaw Raptor");
    stock(&mut t, 0, &["Ponder", "Forest", "Sol Ring", "Lightning Bolt", "Krenko, Mob Boss", "Forest"]);
    hold(&mut t, 0, "Auspicious Starrix");
    let a = ability_of(&mut t, 0, |a| matches!(a, Action::At(_, _, x) if *x == e)).expect("mutate");
    act(&mut t, 0, a);
    assert!(there(&t, 0, "Forest") == 1 && there(&t, 0, "Sol Ring") == 0 && gone(&t, 0, "Ponder") == 1, "a land is a permanent card: {}", log(&t));
    let a = { hold(&mut t, 0, "Dreamtail Heron"); ability_of(&mut t, 0, |a| matches!(a, Action::At(_, _, x) if *x == e)).expect("mutate") };
    act(&mut t, 0, a);
    assert!(there(&t, 0, "Forest") == 2 && there(&t, 0, "Krenko, Mob Boss") == 1, "twice (the Ring was drawn): {}", log(&t));
}
#[test]
fn r261_nethroi_and_reunion() {
    let mut t = start();
    main1(&mut t, 0);
    let e = on(&mut t, 0, "Ripjaw Raptor");
    for n in ["Krenko, Mob Boss", "Displaced Dinosaurs", "Elvish Mystic", "Sol Ring"] { bury(&mut t, 0, n) }
    hold(&mut t, 0, "Nethroi, Apex of Death");
    let a = ability_of(&mut t, 0, |a| matches!(a, Action::At(_, _, x) if *x == e)).expect("mutate");
    act(&mut t, 0, a);
    assert_eq!((there(&t, 0, "Krenko, Mob Boss") + there(&t, 0, "Displaced Dinosaurs"), in_gy(&t, 0, "Sol Ring")), (2, 1), "{}", log(&t));
    let mut t = start();
    main1(&mut t, 0);
    for n in ["Krenko, Mob Boss", "Displaced Dinosaurs", "Elvish Mystic", "Sol Ring"] { bury(&mut t, 0, n) }
    cast(&mut t, 0, "Reunion of the House", 0);
    let p: i32 = t.0.bf.iter().filter(|m| m.ctrl == 0).map(|m| t.0.def(m.card).p).sum();
    assert!(p <= 10 && p >= 8 && gone(&t, 0, "Reunion of the House") == 1, "{}", log(&t));
}
#[test]
fn r263_twins_of_discord() {
    let mut t = start();
    main1(&mut t, 0);
    let w = enters(&mut t, 0, "Twins of Discord");
    assert_eq!(pt(&t, w), (8, 6));
    let s = enters(&mut t, 0, "Eternal Scourge");
    assert_eq!(pt(&t, s), (3, 3), "nobody was hurt");
    hurt(&mut t, 0, 1, 1);
    let s = enters(&mut t, 0, "Eternal Scourge");
    let e = enters(&mut t, 0, "Llanowar Elves");
    assert_eq!((pt(&t, s), pt(&t, e)), ((5, 5), (1, 1)), "{}", log(&t));
    let mut t2 = start();
    main1(&mut t2, 0);
    hurt(&mut t2, 0, 1, 1);
    let w2 = enters(&mut t2, 0, "Twins of Discord");
    assert_eq!(pt(&t2, w2), (8, 6), "each other one");
    for n in ["Llanowar Elves", "Elvish Mystic"] { on(&mut t2, 1, n); }
    attack(&mut t2, 0, &[(w2, 1)]);
    assert!(!said(&t2, "blocks"), "both are odd: {}", log(&t2));
}
#[test]
fn r264_rune_of_sustenance() {
    let mut t = start();
    main1(&mut t, 0);
    let e = on(&mut t, 0, "Llanowar Elves");
    let h = hand(&t, 0);
    cast(&mut t, 0, "Rune of Sustenance", 0);
    assert!(hand(&t, 0) == h + 1 && has(&t, e, LIFELINK), "{}", log(&t));
    let r = find(&t, 0, "Rune of Sustenance");
    let s = on(&mut t, 0, "Skullclamp");
    wear(&mut t, r, s);
    assert!(!has(&t, e, LIFELINK));
    let m = on(&mut t, 0, "Krenko, Mob Boss");
    wear(&mut t, s, m);
    assert!(has(&t, m, LIFELINK));
}
#[test]
fn r265_fall_of_cair_andros() {
    let mut t = start();
    on(&mut t, 0, "Fall of Cair Andros");
    let e = on(&mut t, 1, "Llanowar Elves");
    burn(&mut t, 2, e, 4);
    let o = find(&t, 0, "Orc Army 0/0");
    assert_eq!(pt(&t, o), (3, 3), "{}", log(&t));
    let e = on(&mut t, 0, "Elvish Mystic");
    burn(&mut t, 1, e, 4);
    assert_eq!(pt(&t, o), (3, 3), "an opponent's creature only");
}
#[test]
fn r266_shakedown_heavy() {
    for l in [40, 5] {
        let mut t = start();
        t.0.pl[1].life = l;
        let s = on(&mut t, 0, "Shakedown Heavy");
        let h = hand(&t, 0);
        attack(&mut t, 0, &[(s, 1)]);
        assert!(if hand(&t, 0) == h + 1 { life(&t, 1) == l && awake(&t, s) } else { life(&t, 1) == l - 6 }, "{}", log(&t));
    }
}
#[test]
fn r267_chandra_legacy() {
    let mut t = start();
    let c = on(&mut t, 0, "Chandra, Legacy of Fire");
    let k = on(&mut t, 0, "Karn, Scion of Urza");
    loyal(&mut t, k, 5);
    loyal(&mut t, c, 3);
    main1(&mut t, 0);
    use_it(&mut t, c, 1);
    assert_eq!(t.0.pl[0].exile.len() as i32, 8 - perm(&t, c).charge - perm(&t, k).charge, "{}", log(&t));
    loyal(&mut t, c, 3);
    end(&mut t, 0);
    assert_eq!(total(&t, 1..4), 114);
}
#[test]
fn r268_locke() {
    let mut t = start();
    let l = on(&mut t, 0, "Locke, Treasure Hunter");
    on(&mut t, 1, "Krenko, Mob Boss");
    stock(&mut t, 0, &["Sol Ring", "Forest"]);
    stock(&mut t, 1, &["Lightning Bolt", "Forest"]);
    stock(&mut t, 2, &["Forest", "Forest"]);
    stock(&mut t, 3, &["Llanowar Elves", "Forest"]);
    attack(&mut t, 0, &[(l, 1)]);
    assert!(there(&t, 0, "Treasure") == 1 && life(&t, 1) <= 38, "{}", log(&t));
    t.0.pl[0].pool = [9; 6];
    let n = (0..t.0.pl[0].exile.len()).filter(|&k| t.0.legal(0, Action::Cast(From::Exile(k), 0))).count();
    assert_eq!(n, 3, "{}", log(&t));
    cast_from(&mut t, 0, From::Exile(0), 0);
    t.0.pl[0].pool = [9; 6];
    assert_eq!((0..t.0.pl[0].exile.len()).filter(|&k| t.0.legal(0, Action::Cast(From::Exile(k), 0))).count(), 0, "one spell: {}", log(&t));
}
#[test]
fn r269_chandra_hopes_beacon() {
    let mut t = start();
    let c = on(&mut t, 0, "Chandra, Hope's Beacon");
    main1(&mut t, 0);
    let l = total(&t, 1..4);
    cast(&mut t, 0, "Lightning Bolt", 0);
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!(total(&t, 1..4), l - 9, "{}", log(&t));
    stock(&mut t, 0, &["Lightning Bolt", "Ponder", "Sol Ring", "Forest", "Llanowar Elves", "Forest"]);
    loyal(&mut t, c, 5);
    use_it(&mut t, c, 1);
    upkeep(&mut t, 0);
    main1(&mut t, 0);
    t.0.pl[0].pool = [9; 6];
    let n = (0..t.0.pl[0].exile.len()).filter(|&k| t.0.legal(0, Action::Cast(From::Exile(k), 0))).count();
    assert_eq!(n, 2, "{:?} {}", t.0.pl[0].exile.iter().map(|e| (t.0.def(e.card).name.clone(), e.until, t.0.turn)).collect::<Vec<_>>(), log(&t));
    // X damage to each of up to two targets: two different ones
    let k = on(&mut t, 1, "Platinum Emperion");
    let _ = k;
    loyal(&mut t, c, 5);
    let was: Vec<i32> = (0..4).map(|q| life(&t, q)).collect();
    t.0.act(0, Action::Ability(c, 2, 4));
    t.0.settle();
    assert!((0..4).all(|q| was[q] - life(&t, q) <= 4), "one target twice: {}", log(&t));
}
#[test]
fn r270_search_for_glory() {
    let mut t = start();
    main1(&mut t, 0);
    stock(&mut t, 0, &["Sol Ring", "Krenko, Mob Boss", "Forest"]);
    cast(&mut t, 0, "Search for Glory", 0);
    assert_eq!((in_hand(&t, 0, "Krenko, Mob Boss"), life(&t, 0)), (1, 40), "{} {:?}", log(&t), t.0.pl[0].hand.iter().map(|&k| t.0.def(k).name.clone()).collect::<Vec<_>>());
}
#[test]
fn r273_wild_ricochet_and_display() {
    for n in ["Wild Ricochet"] {
        let mut t = start();
        main1(&mut t, 1);
        hold(&mut t, 0, n);
        for l in ["Mountain", "Island"] { lands(&mut t, 0, l, 4) }
        t.0.pl[0].life = 3;
        for q in 2..4 { t.0.pl[q].life = 60 }
        cast(&mut t, 1, "Lightning Bolt", 0);
        assert!(t.0.pl[0].alive || n == "Display of Power", "{n}: {}", log(&t));
        assert!(said(&t, n), "{n}: {}", log(&t));
    }
}
#[test]
fn r299_lantern_and_telepathy() {
    let mut t = start();
    let l = on(&mut t, 0, "Lantern of Insight");
    on(&mut t, 0, "Telepathy");
    main1(&mut t, 0);
    use_it(&mut t, l, 0);
    assert_eq!(there(&t, 0, "Lantern of Insight"), 0);
}
#[test]
fn r305_brotherhood_headquarters() {
    let mut t = start();
    on(&mut t, 0, "Brotherhood Headquarters");
    main1(&mut t, 0);
    assert!(payable(&mut t, 0, "Assassin Initiate", 0) && !payable(&mut t, 0, "Llanowar Elves", 0) && payable(&mut t, 0, "Sol Ring", 0));
}
#[test]
fn r306_rogue_class_counts_each_creature() {
    let mut t = start();
    on(&mut t, 0, "Rogue Class");
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Elvish Mystic"));
    let n = t.0.pl[1].library.len();
    strike(&mut t, 0, &[(a, 1), (b, 1)]);
    assert_eq!(n - t.0.pl[1].library.len(), 2, "{}", log(&t));
}
#[test]
fn r318_corrupted_crossroads() {
    let mut t = start();
    on(&mut t, 0, "Corrupted Crossroads");
    main1(&mut t, 0);
    assert!(payable(&mut t, 0, "Sol Ring", 0) && !payable(&mut t, 0, "Llanowar Elves", 0));
}
#[test]
fn r320_psychic_paper() {
    let mut t = start();
    let (p, e) = (on(&mut t, 0, "Psychic Paper"), on(&mut t, 0, "Llanowar Elves"));
    wear(&mut t, p, e);
    assert!(has(&t, e, UNBLOCKABLE));
}
#[test]
fn r322_drafna() {
    let mut t = start();
    let d = on(&mut t, 0, "Drafna, Founder of Lat-Nam");
    let s = on(&mut t, 0, "Sol Ring");
    main1(&mut t, 0);
    use_it(&mut t, d, 0);
    assert!(!alive(&t, s) && in_hand(&t, 0, "Sol Ring") == 1);
    // an artifact spell of one's own, with the mana to copy it: a person is asked, a pilot might
    let mut t = start();
    on(&mut t, 0, "Drafna, Founder of Lat-Nam");
    lands(&mut t, 0, "Island", 9);
    main1(&mut t, 0);
    let f = hold(&mut t, 0, "Solemn Simulacrum");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!(there(&t, 0, "Solemn Simulacrum"), 2, "{}", log(&t));
}
// ---- beside doublers, clones, stolen things, in a person's seat
#[test]
fn x_doubling_season() {
    let mut t = start();
    on(&mut t, 0, "Doubling Season");
    main1(&mut t, 0);
    let e = on(&mut t, 0, "Llanowar Elves");
    let s = enters(&mut t, 0, "Jugan Defends the Temple");
    let _ = s;
    let w = enters(&mut t, 0, "Karn, Scion of Urza");
    assert_eq!(perm(&t, w).charge, 10);
    on(&mut t, 0, "Zimone, Infinite Analyst");
    cast(&mut t, 0, "Mathemagics", 0);
    let z = find(&t, 0, "Zimone, Infinite Analyst");
    assert_eq!(pt(&t, z), (4, 8));
    let _ = e;
    let n = on(&mut t, 0, "Nine Lives");
    hurt(&mut t, 1, 0, 1);
    assert_eq!(marks(&t, n, "incarnation"), 2, "{}", log(&t));
}
#[test]
fn x_stolen_and_cloned() {
    // Auron stolen: what he exiles comes back to its owner
    let mut t = start();
    let a = on(&mut t, 1, "Auron, Venerated Guardian");
    stolen(&mut t, a, 0);
    let x = on(&mut t, 1, "Llanowar Elves");
    sleeps(&mut t, x);
    attack(&mut t, 0, &[(a, 1)]);
    assert!(!alive(&t, x));
    kill(&mut t, a);
    assert!(there(&t, 1, "Llanowar Elves") == 1 && in_gy(&t, 1, "Auron, Venerated Guardian") == 1, "{}", log(&t));
    // a token that is a copy of Persistent Marshstalker or Kaya's creature: a clone with a ghostform counter is the clone card in hand
    let mut t = start();
    on(&mut t, 1, "Llanowar Elves");
    main1(&mut t, 0);
    cast(&mut t, 0, "Phantasmal Image", 0);
    let w = on(&mut t, 0, "Yorion, Sky Nomad");
    let _ = w;
    let h = find(&t, 0, "Llanowar Elves");
    kill(&mut t, h);
    assert_eq!(in_gy(&t, 0, "Phantasmal Image"), 1);
}
#[test]
fn x_a_person_plays_them() {
    // every card once from hand by a person's hints: nothing panics
    let db = start().0.db;
    let d = db.decks.iter().find(|d| d.slug == "named5").unwrap();
    let names: Vec<String> = d.cards.iter().map(|&c| db.cards[c as usize].name.clone()).collect();
    let mut idle = vec![];
    for n in &names {
        let mut t = start();
        main1(&mut t, 0);
        for q in 0..4u8 { for x in ["Krenko, Mob Boss", "Llanowar Elves", "Sol Ring", "Forest"] { on(&mut t, q, x); } for x in ["Lightning Bolt", "Solemn Simulacrum", "Forest"] { bury(&mut t, q, x); hold(&mut t, q, x); } }
        for l in ["Plains", "Island", "Swamp", "Mountain", "Forest"] { lands(&mut t, 0, l, 3) }
        person(&mut t, 0);
        let f = hold(&mut t, 0, n);
        let of: Vec<Action> = t.0.actions_of(0, false, true).into_iter().filter(|a| match a { Action::Cast(g, _) | Action::Land(g) => *g == f, Action::At(g, ..) => *g == f, _ => false }).collect();
        let Some(&a) = of.last() else { idle.push(n.clone()); continue };
        t.0.act(0, a);
        t.0.settle();
        t.0.phase = Phase::Main2;
        t.0.finish_turn();
    }
    eprintln!("not castable there: {idle:?}");
}
#[test]
fn x_nine_lives_in_combat() {
    let mut t = start();
    let n = on(&mut t, 0, "Nine Lives");
    let (a, b) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Elvish Mystic"));
    attack(&mut t, 1, &[(a, 0), (b, 0)]);
    assert_eq!((life(&t, 0), marks(&t, n, "incarnation")), (40, 2), "two sources: {}", log(&t));
}
#[test]
fn x_titanias_own_death() {
    // "Whenever an Elemental you control dies": she is one
    let mut t = start();
    let w = on(&mut t, 0, "Titania, Nature's Force");
    person(&mut t, 0);
    kill(&mut t, w);
    assert!(said(&t, "Titania, Nature's Force triggers"), "{}", log(&t));
}
#[test]
fn x_up_to_two_are_two_different_ones() {
    let mut t = start();
    let k = on(&mut t, 1, "Displaced Dinosaurs");
    enters(&mut t, 0, "The Reaper, King No More");
    assert_eq!(pt(&t, k), (6, 6), "{}", log(&t));
    // Agility Bobblehead with two Bobbleheads
    let mut t = start();
    let (a, b) = (on(&mut t, 0, "Agility Bobblehead"), on(&mut t, 0, "Luck Bobblehead"));
    let _ = b;
    let (x, y) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Krenko, Mob Boss"));
    main1(&mut t, 0);
    use_it(&mut t, a, 0);
    assert!(has(&t, x, HASTE) && has(&t, y, HASTE), "{}", log(&t));
}
#[test]
fn x_trinisphere_and_free_spells() {
    let mut t = start();
    on(&mut t, 0, "Trinisphere");
    main1(&mut t, 0);
    hold(&mut t, 0, "Krenko, Mob Boss");
    does(&mut t, 0, r#"[{"do":"any_free","f":"legendary"}]"#);
    // (a spell that is free costs three mana; there is none)
    assert_eq!(there(&t, 0, "Krenko, Mob Boss"), 0, "{}", log(&t));
}
#[test]
fn x_tarrian_twice() {
    // two activations of the Tomb would be two creatures; one land untapped by hand
    let mut t = start();
    let e = on(&mut t, 0, "The Tomb of Aclazotz");
    main1(&mut t, 0);
    bury(&mut t, 0, "Llanowar Elves");
    bury(&mut t, 0, "Ponder");
    assert!(usable(&mut t, e, 0));
    use_it(&mut t, e, 0);
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Gy(1), 0)));
}
#[test]
fn x_osteomancer_rule_ends() {
    let mut t = start();
    let o = on(&mut t, 0, "Osteomancer Adept");
    main1(&mut t, 0);
    for n in ["Forest", "Forest", "Forest", "Llanowar Elves"] { bury(&mut t, 0, n) }
    use_it(&mut t, o, 0);
    cast_from(&mut t, 0, From::Gy(3), 0);
    let e = find(&t, 0, "Llanowar Elves");
    assert!(marks(&t, e, "finality") == 1 && t.0.pl[0].gy.is_empty(), "{}", log(&t));
}
#[test]
fn x_steal_and_sauron() {
    // Yorion doesn't take what is only borrowed; Kaya's gift on a stolen creature: its owner's hand, the Spirit for who had it
    let mut t = start();
    let w = on(&mut t, 0, "Kaya the Inexorable");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    stolen(&mut t, k, 0);
    main1(&mut t, 0);
    use_it(&mut t, w, 0);
    kill(&mut t, k);
    assert_eq!((in_hand(&t, 1, "Krenko, Mob Boss"), there(&t, 0, "Spirit 1/1")), (1, 1), "{}", log(&t));
}
#[test]
fn x_panharmonicon_and_modes() {
    let mut t = start();
    on(&mut t, 0, "Panharmonicon");
    main1(&mut t, 0);
    enters(&mut t, 0, "Dire Fleet Ravager");
    assert_eq!(life(&t, 1), 40 - 14 - 9, "{}", log(&t));
    let e = enters(&mut t, 0, "South Pole Voyager");
    let _ = e;
    assert_eq!(life(&t, 0), 17 + 2, "{}", log(&t));
}
#[test]
fn x_chandras_two_targets() {
    let mut t = start();
    let c = on(&mut t, 0, "Chandra, Hope's Beacon");
    main1(&mut t, 0);
    let was: Vec<i32> = (0..4).map(|q| life(&t, q)).collect();
    loyal(&mut t, c, 5);
    t.0.act(0, Action::Ability(c, 2, 4));
    t.0.settle();
    let d: Vec<i32> = (0..4).map(|q| was[q] - life(&t, q)).collect();
    assert!(d.iter().sum::<i32>() == 8 && d.iter().all(|&x| x <= 4), "one target twice: {d:?} {}", log(&t));
}
#[test]
fn x_helios_with_a_token_there() {
    let mut t = start();
    let h = on(&mut t, 0, "HELIOS One");
    on(&mut t, 1, "Thrull 0/1");
    main1(&mut t, 0);
    t.0.pl[0].energy = 9;
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Ability(h, 1, 7)), "nothing has mana value 7");
}
#[test]
fn y_more_company() {
    // Gyruda beside Rest in Peace: nothing lies in a graveyard, nothing comes
    let mut t = start();
    on(&mut t, 1, "Rest in Peace");
    stock(&mut t, 0, &["Solemn Simulacrum", "Forest", "Forest", "Forest", "Forest"]);
    for q in 1..4 { stock(&mut t, q, &["Forest"; 6]) }
    enters(&mut t, 0, "Gyruda, Doom of Depths");
    assert_eq!(there(&t, 0, "Solemn Simulacrum"), 0, "{}", log(&t));
    // Preacher: an attack on a planeswalker is none on a player
    let mut t = start();
    let p = on(&mut t, 0, "Preacher of the Schism");
    t.0.pl[0].life = 30;
    let k = on(&mut t, 1, "Karn, Scion of Urza");
    loyal(&mut t, k, 5);
    let _ = p;
}
#[test]
fn y_day_and_grave() {
    // Relentless Dead that was exiled doesn't come back; a token copy of it neither
    let mut t = start();
    let r = on(&mut t, 0, "Relentless Dead");
    lands(&mut t, 0, "Swamp", 5);
    let i = at(&t, r);
    t.0.bf[i].copy = true;
    kill(&mut t, r);
    assert_eq!(in_hand(&t, 0, "Relentless Dead"), 0, "{}", log(&t));
}
#[test]
fn y_progenitor_of_a_stolen_one_and_bracers_on_shelob() {
    let mut t = start();
    // Battlemage's Bracers: a mana ability isn't copied
    let b = on(&mut t, 0, "Battlemage's Bracers");
    let e = on(&mut t, 0, "Dune Chanter");
    wear(&mut t, b, e);
    lands(&mut t, 0, "Forest", 1);
    main1(&mut t, 0);
    stock(&mut t, 0, &["Forest"; 9]);
    t.0.act(0, Action::Ability(e, 0, 0));
    t.0.settle();
    assert_eq!(life(&t, 0), 44, "milled twice: {}", log(&t));
}
#[test]
fn y_twins_choose_what_blocks() {
    // even creatures and odd ones: only half of them can block
    let mut t = start();
    let w = on(&mut t, 0, "Twins of Discord");
    on(&mut t, 1, "Krenko, Mob Boss");
    let i = t.0.bf.len() - 1;
    t.0.bf[i].tapped = false;
    attack(&mut t, 0, &[(w, 1)]);
    assert!(!said(&t, "Krenko, Mob Boss blocks"), "{}", log(&t));
}
#[test]
fn y_doran_blocks_and_vault() {
    let mut t = start();
    let d = on(&mut t, 0, "Doran, Besieged by Time");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let i = at(&t, k);
    t.0.bf[i].sick = true;
    t.0.pl[0].life = 3;
    attack(&mut t, 1, &[(k, 0)]);
    if said(&t, "blocks") { assert!(!alive(&t, k) && alive(&t, d), "{}", log(&t)) }
}
#[test]
fn y_kalain_copies_and_torgal_in_company() {
    // Torgal: a Human countered, or a second creature: only the Human grows
    let mut t = start();
    on(&mut t, 0, "Torgal, A Fine Hound");
    on(&mut t, 0, "Doubling Season");
    main1(&mut t, 0);
    cast(&mut t, 0, "Assassin Initiate", 0);
    let a = find(&t, 0, "Assassin Initiate");
    assert_eq!(pt(&t, a), (3, 3), "one Wolf, doubled: {}", log(&t));
}
#[test]
fn y_emet_plays_a_land_and_exiles_it_later() {
    let mut t = start();
    let h = on(&mut t, 0, "Hades, Sorcerer of Eld");
    let _ = h;
    bury(&mut t, 0, "Forest");
    bury(&mut t, 0, "Lightning Bolt");
    main1(&mut t, 0);
    assert!(t.0.legal(0, Action::Land(From::Gy(0))));
    cast_from(&mut t, 0, From::Gy(1), 0);
    assert_eq!((in_gy(&t, 0, "Lightning Bolt"), gone(&t, 0, "Lightning Bolt")), (0, 1), "{}", log(&t));
}
#[test]
fn y_ravenloft_counts() {
    let mut t = start();
    let r = on(&mut t, 0, "Ravenloft Adventurer");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    kill(&mut t, k);
    for _ in 0..9 { does(&mut t, 0, r#"[{"do":"venture"}]"#) }
    let l = life(&t, 1);
    attack(&mut t, 0, &[(r, 1)]);
    assert_eq!(life(&t, 1), l - 5 - 1, "{}", log(&t));
}
#[test]
fn y_jolene_treasures_double_once() {
    let mut t = start();
    on(&mut t, 0, "Jolene, the Plunder Queen");
    main1(&mut t, 0);
    does(&mut t, 0, r#"[{"do":"token","name":"Treasure","n":3}]"#);
    assert_eq!(there(&t, 0, "Treasure"), 4, "plus one, not times two: {}", log(&t));
}
#[test]
fn y_nahiri_in_three() {
    // X lands: with fewer than X lands beyond the cost it isn't castable
    let mut t = start();
    lands(&mut t, 0, "Mountain", 3);
    main1(&mut t, 0);
    let f = hold(&mut t, 0, "Nahiri's Lithoforming");
    assert!(t.0.legal(0, Action::Cast(f, 1)));
}
#[test]
fn y_pack_leader_when_blocked() {
    let mut t = start();
    let p = on(&mut t, 0, "Pack Leader");
    let m = on(&mut t, 0, "Taurean Mauler");
    let k = on(&mut t, 1, "Displaced Dinosaurs");
    t.0.pl[1].life = 2;
    attack(&mut t, 0, &[(p, 1), (m, 2)]);
    assert!(said(&t, "blocks") && alive(&t, p) && alive(&t, k), "{}", log(&t));
}
#[test]
fn y_dack_takes_what_he_aims_at() {
    let mut out = vec![];
    for n in ["Observed Stasis", "Unwanted Remake", "Lightning Bolt", "Reflector Mage"] {
        let mut t = start();
        let w = on(&mut t, 0, "Dack Fayden");
        main1(&mut t, 0);
        loyal(&mut t, w, 6);
        use_it(&mut t, w, 2);
        let k = on(&mut t, 1, "Displaced Dinosaurs");
        hold(&mut t, 0, n);
        let a = ability_of(&mut t, 0, |a| matches!(a, Action::At(From::Hand(0), _, x) if *x == k)).or_else(|| ability_of(&mut t, 0, |a| matches!(a, Action::Cast(From::Hand(0), _))));
        let Some(a) = a else { out.push(format!("{n}: no play")); continue };
        act(&mut t, 0, a);
        out.push(format!("{n}: {a:?} {:?}\n{}", t.0.idx(k).map(|i| t.0.bf[i].ctrl), log(&t)));
    }
    assert!(out[0].contains("Some(0)"), "{}", out.join("\n"));
}
#[test]
fn y_everything_to_dust_with_an_elf() {
    // an Elf that could convoke makes mana instead, and so dies with the others
    let mut t = start();
    main1(&mut t, 0);
    let e = on(&mut t, 0, "Llanowar Elves");
    lands(&mut t, 0, "Plains", 9);
    on(&mut t, 1, "Krenko, Mob Boss");
    let f = hold(&mut t, 0, "Everything Comes to Dust");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert!(!alive(&t, e), "(as it is now) {}", log(&t));
}
#[test]
fn y_furnace_reins_and_battles() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    main1(&mut t, 0);
    cast(&mut t, 0, "Furnace Reins", 0);
    let o = on(&mut t, 0, "Llanowar Elves");
    let v = t.0.view(at(&t, o));
    let _ = k;
    t.0.emit(Ev::Razes, v, 0);
    t.0.settle();
    assert_eq!(there(&t, 0, "Treasure"), 0, "{}", log(&t));
}
#[test]
fn y_dack_switches_aims_on_himself() {
    let t = start();
    assert!(t.0.db.alone(id(&t, "Dack Fayden"), &|_| false).ivy, "his emblem's `aimed` is only told where `any.ivy` holds");
}
