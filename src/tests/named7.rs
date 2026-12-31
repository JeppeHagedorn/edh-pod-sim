//! Cards mapped by name, the seventh list (src/named7.rs, data/cards/common.json): what each is for, and the near miss.
use super::named::*;
use super::*;

fn start() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &["sai".into(), "ghalta".into()], vec![("named7".into(), std::fs::read_to_string("src/tests/named7.json").unwrap())]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("named7"), k("named7"), k("sai"), k("ghalta")], 7));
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
        let mut g = Game::new(db, set(), &[k("named7"), k("named7"), k(["sai", "named7"][seed as usize % 2]), k("ghalta")], 7300 + seed);
        if seed % 3 == 0 { g.human = Some(Box::new(Human { auto: Some((Auto::Random(Rng(seed + 1)), vec![])), ..Human::new((seed % 2) as u8, vec![]) })) }
        g.mulligans();
        g.play();
        assert!(g.over, "seed {seed}");
        if let Some(h) = &g.human { for a in &h.auto.as_ref().unwrap().1 { super::seat::sound(a) } }
    }
}
fn at(t: &T, x: u32) -> usize { t.0.idx(x).unwrap() }
fn attack(t: &mut T, p: u8, att: &[(u32, u8)]) { for x in att { let i = at(t, x.0); t.0.bf[i].sick = false; } t.0.active = p; t.0.phase = Phase::Combat; t.0.combat(att); t.0.phase = Phase::Main2; t.0.settle() }
/// The beginning of a combat of p's.
fn combat(t: &mut T, p: u8) { t.0.active = p; t.0.phase = Phase::Main1; let v = t.0.card_view(id(t, "Forest"), p); t.0.emit(Ev::Combat, v, p); t.0.settle() }
fn life(t: &T, p: usize) -> i32 { t.0.pl[p].life }
fn pt(t: &T, x: u32) -> (i32, i32) { let m = perm(t, x); (m.p, m.t) }
fn stock(t: &mut T, p: u8, of: &[&str]) { t.0.pl[p as usize].library.clear(); for n in of.iter().rev() { on_top(t, p, n) } }
fn m(t: &mut T, x: u32) -> &mut Perm { let i = at(t, x); &mut t.0.bf[i] }
fn hand(t: &T, p: usize) -> usize { t.0.pl[p].hand.len() }
/// The next chapter of a Saga.
fn read_on(t: &mut T, x: u32) { let k = perm(t, x).charge; m(t, x).charge = k + 1; t.0.lore(x, k + 1) }
fn put_on(t: &mut T, x: u32, y: u32) { m(t, x).attached = y; t.0.refresh() }
/// An Aura of p's on y.
fn aura(t: &mut T, p: u8, n: &str, y: u32) -> u32 { let c = id(t, n); let x = t.0.enter(c, p, p, 0, false, false, None); if let Some(i) = t.0.idx(x) { t.0.bf[i].attached = y } t.0.drop_triggers(); t.0.refresh(); x }

// ---- cards that needed nothing new
#[test]
fn ashcoat_counts_rats() {
    let mut t = start();
    let a = on(&mut t, 0, "Ashcoat of the Shadow Swarm");
    let r = on(&mut t, 0, "Rat 1/1");
    let e = on(&mut t, 0, "Llanowar Elves");
    attack(&mut t, 0, &[(a, 1)]);
    assert_eq!((pt(&t, r), pt(&t, e), pt(&t, a)), ((3, 3), (1, 1), (3, 4)));
    let mut t = start();
    let a = on(&mut t, 0, "Ashcoat of the Shadow Swarm");
    let r = on(&mut t, 0, "Rat 1/1");
    let v = t.0.view(at(&t, a));
    t.0.emit(Ev::Block, v, 0);
    t.0.settle();
    assert_eq!(pt(&t, r), (3, 3), "as it blocks, too");
}
#[test]
fn planisphere_and_chakrams_on_their_heroes() {
    let mut t = start();
    let k = enters(&mut t, 0, "Astrologian's Planisphere");
    let h = t.0.bf[at(&t, k)].attached;
    assert_eq!(perm(&t, h).card, id(&t, "Hero 1/1"));
    for _ in 0..4 { on_top(&mut t, 0, "Forest") }
    t.0.active = 0;
    t.0.draw(0, 2);
    t.0.settle();
    assert_eq!(pt(&t, h), (1, 1));
    t.0.draw(0, 1);
    t.0.settle();
    assert_eq!(pt(&t, h), (2, 2), "the third card");
    t.0.draw(0, 1);
    t.0.settle();
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(pt(&t, h), (3, 3));
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(pt(&t, h), (3, 3), "no creature spell");
    let mut t = start();
    let k = enters(&mut t, 0, "Dancer's Chakrams");
    let h = t.0.bf[at(&t, k)].attached;
    let (a, e) = (on(&mut t, 0, "Ashcoat of the Shadow Swarm"), on(&mut t, 0, "Llanowar Elves"));
    assert_eq!((pt(&t, h), pt(&t, a), pt(&t, e)), ((3, 3), (5, 6), (1, 1)), "the commander, and nobody else");
    put_on(&mut t, k, a);
    assert_eq!((pt(&t, h), pt(&t, a)), ((1, 1), (5, 6)), "not twice for the commander that wears it");
    m(&mut t, k).attached = 0;
    t.0.refresh();
    assert_eq!(pt(&t, a), (3, 4), "worn by nobody");
}
#[test]
fn roku_burns_through_each_attack() {
    let mut t = start();
    on(&mut t, 0, "Avatar Roku, Firebender");
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.active = 0;
    attack(&mut t, 0, &[(e, 1)]);
    assert!(said(&t, "{R}") || said(&t, "red") || said(&t, "+3/+0"), "{}", log(&t));
    assert_eq!(t.0.pl[0].pool.iter().sum::<i32>(), 0, "gone when combat is over");
}
#[test]
fn back_to_basics_and_static_land() {
    let mut t = start();
    on(&mut t, 0, "Back to Basics");
    let (f, c) = (on(&mut t, 1, "Forest"), on(&mut t, 1, "Command Tower"));
    for x in [f, c] { m(&mut t, x).tapped = true }
    upkeep(&mut t, 1);
    assert!(!perm(&t, f).tapped && perm(&t, c).tapped);
}
#[test]
fn skulk() {
    let mut t = start();
    on(&mut t, 0, "Behind the Scenes");
    let e = on(&mut t, 0, "Llanowar Elves");
    let (a, b) = (on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 1, "Elvish Mystic"));
    assert!(!t.0.may_block(perm(&t, a), perm(&t, e)) && t.0.may_block(perm(&t, b), perm(&t, e)));
}
#[test]
fn blightwing_bandit_steals_in_their_turns() {
    let mut t = start();
    on(&mut t, 0, "Blightwing Bandit");
    for q in 0..3 { on_top(&mut t, q, "Lightning Bolt") }
    t.0.active = 0;
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(t.0.pl[0].exile.len(), 0, "not in one's own turn");
    for q in &mut t.0.pl { q.cast_all = 0 }
    t.0.active = 2;
    let f = hold(&mut t, 0, "Counterspell");
    let _ = f;
    t.0.pl[0].hand.clear();
    cast_now(&mut t, 0, "Lightning Bolt");
    assert_eq!((t.0.pl[0].exile.len(), t.0.pl[0].exile.first().map(|e| e.owner as usize)), (1, Some(2)), "{}", log(&t));
    cast_now(&mut t, 0, "Lightning Bolt");
    assert_eq!(t.0.pl[0].exile.len(), 1, "only the first one");
}
/// p casts an instant now, whoever's turn it is.
fn cast_now(t: &mut T, p: u8, n: &str) {
    let f = hold(t, p, n);
    t.0.pl[p as usize].pool = [9; 6];
    t.0.act(p, Action::Cast(f, 0));
    t.0.settle();
    t.0.pl[p as usize].pool = [0; 6];
}
#[test]
fn brigid_turns() {
    let mut t = start();
    let b = enters(&mut t, 0, "Brigid, Clachan's Heart");
    assert_eq!(there(&t, 0, "Kithkin 1/1"), 1);
    let main = |t: &mut T| { t.0.active = 0; t.0.phase = Phase::Main1; t.0.pl[0].pool = [3; 6]; let v = t.0.card_view(id(t, "Forest"), 0); t.0.emit(Ev::Main, v, 0); t.0.settle(); t.0.pl[0].pool = [0; 6] };
    main(&mut t);
    let n = perm(&t, b).card;
    if n == id(&t, "Brigid, Doun's Mind") {
        m(&mut t, b).sick = false;
        t.0.refresh();
        assert_eq!(t.0.mana_available(0), 1, "for the one Kithkin");
        let k = t.0.bf.iter().find(|m| m.card == id(&t, "Kithkin 1/1")).unwrap().id;
        kill(&mut t, k);
        main(&mut t);
        assert_eq!((perm(&t, b).card, there(&t, 0, "Kithkin 1/1")), (id(&t, "Brigid, Clachan's Heart"), 1), "one more as she turns: {}", log(&t));
    } else { panic!("she stays: {}", log(&t)) }
}
#[test]
fn case_of_the_uneaten_feast() {
    let mut t = start();
    let k = on(&mut t, 0, "Case of the Uneaten Feast");
    bury(&mut t, 0, "Llanowar Elves");
    bury(&mut t, 0, "Ponder");
    for _ in 0..4 { enters(&mut t, 0, "Elvish Mystic"); }
    assert_eq!(life(&t, 0), 44);
    end(&mut t, 0);
    assert!(!usable(&mut t, k, 0), "four life aren't enough");
    let mut t = start();
    let k = on(&mut t, 0, "Case of the Uneaten Feast");
    bury(&mut t, 0, "Llanowar Elves");
    bury(&mut t, 0, "Ponder");
    for _ in 0..5 { enters(&mut t, 0, "Elvish Mystic"); }
    end(&mut t, 0);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    use_it(&mut t, k, 0);
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Cast(From::Gy(0), 0)), "{}", log(&t));
    assert!(!t.0.legal(0, Action::Cast(From::Gy(1), 0)), "no sorcery");
}
#[test]
fn celes_counts_what_comes_from_graveyards() {
    let mut t = start();
    let c = on(&mut t, 0, "Celes, Rune Knight");
    enters(&mut t, 0, "Llanowar Elves");
    assert_eq!(pt(&t, c), (4, 4), "from nowhere");
    bury(&mut t, 0, "Elvish Mystic");
    cast(&mut t, 0, "Animate Dead", 0);
    assert_eq!(there(&t, 0, "Elvish Mystic"), 1, "{}", log(&t));
    assert_eq!(pt(&t, c), (5, 5), "{}", log(&t));
}
#[test]
fn champion_of_the_path_gives_it_back() {
    let mut t = start();
    assert!(!can(&mut t, 0, "Champion of the Path", 0), "nothing to behold");
    let _ = hold(&mut t, 0, "Life of the Party");
    cast(&mut t, 0, "Champion of the Path", 0);
    assert_eq!((there(&t, 0, "Champion of the Path"), hand(&t, 0)), (1, 0), "{}", log(&t));
    let c = t.0.bf.iter().find(|m| m.card == id(&t, "Champion of the Path")).unwrap().id;
    let l = life(&t, 1);
    enters(&mut t, 0, "Shard of the Nightbringer");
    assert_eq!(life(&t, 1), l, "no Elemental");
    kill(&mut t, c);
    assert_eq!(in_hand(&t, 0, "Life of the Party"), 1);
}
#[test]
fn colfenors_urn() {
    let mut t = start();
    let u = on(&mut t, 0, "Colfenor's Urn");
    let e = on(&mut t, 0, "Llanowar Elves");
    kill(&mut t, e);
    assert_eq!(in_gy(&t, 0, "Llanowar Elves"), 1, "too small");
    for k in 0..3 {
        let g = on(&mut t, 0, "Celes, Rune Knight");
        kill(&mut t, g);
        if k == 1 { end(&mut t, 1); assert!(t.0.idx(u).is_some()) }
    }
    end(&mut t, 1);
    assert!(t.0.idx(u).is_none());
    assert_eq!(there(&t, 0, "Celes, Rune Knight"), 1, "all three come back, and they are legendary: {}", log(&t));
    assert!(said(&t, "legend") || in_gy(&t, 0, "Celes, Rune Knight") == 2);
}
#[test]
fn consuming_tide_draws() {
    let mut t = start();
    for q in 0..4 { on(&mut t, q, "Llanowar Elves"); }
    on(&mut t, 1, "Sol Ring");
    on(&mut t, 2, "Sol Ring");
    stock(&mut t, 0, &["Forest", "Forest", "Forest"]);
    cast(&mut t, 0, "Consuming Tide", 0);
    assert_eq!((hand(&t, 0), hand(&t, 1), hand(&t, 2), hand(&t, 3)), (2, 1, 1, 0), "a card for each of the two with more: {}", log(&t));
}
#[test]
fn elspeth_and_sarkhan_at_the_end() {
    let mut t = start();
    let e = on(&mut t, 0, "Elspeth Resplendent");
    m(&mut t, e).charge = 7;
    use_it(&mut t, e, 2);
    assert_eq!(there(&t, 0, "Angel 3/3"), 5);
    let s = on(&mut t, 0, "Sarkhan Unbroken");
    m(&mut t, s).charge = 8;
    stock(&mut t, 0, &["Forest", "Scalelord Reckoner", "Llanowar Elves", "Silumgar, the Drifting Death"]);
    use_it(&mut t, s, 2);
    assert_eq!((there(&t, 0, "Scalelord Reckoner"), there(&t, 0, "Silumgar, the Drifting Death"), there(&t, 0, "Llanowar Elves")), (1, 1, 0));
}
#[test]
fn emperor_of_bones() {
    let mut t = start();
    let e = on(&mut t, 0, "Emperor of Bones");
    bury(&mut t, 1, "Krenko, Mob Boss");
    combat(&mut t, 1);
    assert_eq!(in_gy(&t, 1, "Krenko, Mob Boss"), 1, "not in their combat");
    combat(&mut t, 0);
    assert_eq!(in_gy(&t, 1, "Krenko, Mob Boss"), 0);
    use_it(&mut t, e, 0);
    assert_eq!((pt(&t, e), there(&t, 0, "Krenko, Mob Boss")), ((4, 4), 1), "{}", log(&t));
    let k = t.0.bf.iter().find(|m| m.card == id(&t, "Krenko, Mob Boss")).unwrap();
    assert!(k.kw & HASTE != 0 && k.finality);
    assert!(!usable(&mut t, e, 0) || { use_it(&mut t, e, 0); pt(&t, e) == (4, 4) }, "it adapts once");
    end(&mut t, 0);
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), in_gy(&t, 1, "Krenko, Mob Boss")), (0, 0), "sacrificed, and exiled for the counter");
}
#[test]
fn entropic_battlecruiser() {
    let mut t = start();
    let s = on(&mut t, 0, "Entropic Battlecruiser");
    for q in 0..3 { hold(&mut t, q, "Forest"); }
    t.0.discard(1, 1);
    t.0.settle();
    assert_eq!(life(&t, 1), 40, "no counter yet");
    m(&mut t, s).charge = 1;
    hold(&mut t, 1, "Forest");
    t.0.discard(1, 1);
    t.0.discard(0, 1);
    t.0.settle();
    assert_eq!((life(&t, 0), life(&t, 1)), (40, 37));
    m(&mut t, s).charge = 8;
    t.0.refresh();
    assert!(has(&t, s, FLYING) && has(&t, s, DEATHTOUCH));
    attack(&mut t, 0, &[(s, 3)]);
    assert_eq!((life(&t, 1), life(&t, 2), life(&t, 3)), (34, 37, 34), "3 for the card, or for none: {}", log(&t));
}
#[test]
fn fiendlash_hits_back() {
    let mut t = start();
    let f = on(&mut t, 0, "Fiendlash");
    let k = on(&mut t, 0, "Celes, Rune Knight");
    put_on(&mut t, f, k);
    let src = t.0.card_view(id(&t, "Lightning Bolt"), 1);
    let i = at(&t, k);
    let all: i32 = (1..4).map(|q| life(&t, q)).sum();
    t.0.dmg_perm(i, 1, &src);
    t.0.settle();
    assert_eq!((1..4).map(|q| life(&t, q)).sum::<i32>(), all - 6, "{}", log(&t));
}
#[test]
fn gavel_grows() {
    let mut t = start();
    let g = on(&mut t, 0, "Gavel of the Righteous");
    let e = on(&mut t, 0, "Llanowar Elves");
    assert!(!usable(&mut t, g, 0), "no counter to remove");
    combat(&mut t, 0);
    combat(&mut t, 1);
    assert_eq!(perm(&t, g).charge, 1);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    use_it(&mut t, g, 0);
    assert_eq!((perm(&t, g).attached, perm(&t, g).charge, pt(&t, e)), (e, 0, (1, 1)));
    for k in 1..=4 { combat(&mut t, 0); assert_eq!((pt(&t, e).0, has(&t, e, DOUBLE)), (1 + k, k == 4)) }
}
#[test]
fn ghost_town_goes_home() {
    let mut t = start();
    let g = on(&mut t, 0, "Ghost Town");
    t.0.active = 0;
    assert!(!usable(&mut t, g, 0));
    t.0.active = 1;
    t.0.pl[0].pool = [0; 6];
    t.0.act(0, Action::Ability(g, 0, 0));
    assert_eq!(in_hand(&t, 0, "Ghost Town"), 1);
}
#[test]
fn helm_of_the_ghastlord() {
    let mut t = start();
    let r = on(&mut t, 0, "Rat 1/1");
    let h = aura(&mut t, 0, "Helm of the Ghastlord", r);
    assert_eq!(pt(&t, r), (2, 2), "black only");
    hold(&mut t, 1, "Forest");
    attack(&mut t, 0, &[(r, 1)]);
    assert_eq!((hand(&t, 0), hand(&t, 1)), (0, 0), "{}", log(&t));
    let u = on(&mut t, 0, "Katara, Bending Prodigy");
    put_on(&mut t, h, u);
    hold(&mut t, 1, "Forest");
    attack(&mut t, 0, &[(u, 1)]);
    assert_eq!((hand(&t, 0), hand(&t, 1)), (1, 1), "blue only: {}", log(&t));
}
#[test]
fn kavaron_makes_robots() {
    let mut t = start();
    let k = on(&mut t, 0, "Kavaron, Memorial World");
    let e = on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 0, "Forest");
    m(&mut t, k).charge = 11;
    assert!(!usable(&mut t, k, 0));
    m(&mut t, k).charge = 12;
    use_it(&mut t, k, 0);
    assert_eq!((there(&t, 0, "Robot 2/2"), pt(&t, e), has(&t, e, HASTE)), (1, (2, 1), true));
    assert_eq!(t.0.lands(0), 1);
    assert_eq!(perm(&t, k).types & CREATURE, 0, "a planet, no creature");
}
#[test]
fn koth_and_sorin_leave_emblems() {
    let mut t = start();
    let k = on(&mut t, 0, "Koth, Fire of Resistance");
    m(&mut t, k).charge = 7;
    use_it(&mut t, k, 2);
    let all = |t: &T| (1..4).map(|q| life(t, q)).sum::<i32>();
    let l = all(&t);
    enters(&mut t, 0, "Mountain");
    assert_eq!(all(&t), l - 4, "{}", log(&t));
    enters(&mut t, 0, "Forest");
    enters(&mut t, 1, "Mountain");
    assert_eq!(all(&t), l - 4);
    let s = on(&mut t, 0, "Sorin, Lord of Innistrad");
    m(&mut t, s).charge = 6;
    let (a, b) = (on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 2, "Celes, Rune Knight"));
    use_it(&mut t, s, 2);
    assert!(t.0.idx(a).is_none() && t.0.idx(b).is_none());
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), there(&t, 0, "Celes, Rune Knight")), (1, 1), "{}", log(&t));
}
#[test]
fn lonis_takes_what_clues_reach() {
    let mut t = start();
    let l = on(&mut t, 0, "Lonis, Cryptozoologist");
    enters(&mut t, 0, "Llanowar Elves");
    enters(&mut t, 0, "Rat 1/1");
    assert_eq!(there(&t, 0, "Clue"), 1, "no Clue for a token");
    enters(&mut t, 0, "Elvish Mystic");
    for q in 1..4 { stock(&mut t, q, &["Forest", "Krenko, Mob Boss", "Forest", "Sol Ring"]) }
    m(&mut t, l).sick = false;
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    let a = Action::Ability(l, 0, 2);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    t.0.settle();
    assert_eq!((there(&t, 0, "Clue"), there(&t, 0, "Krenko, Mob Boss")), (0, 0), "too dear for two Clues: {}", log(&t));
    for q in 1..4 { stock(&mut t, q, &["Forest", "Sol Ring", "Forest", "Forest"]) }
    for _ in 0..2 { enters(&mut t, 0, "Elvish Mystic"); }
    m(&mut t, l).tapped = false;
    t.0.act(0, a);
    t.0.settle();
    assert_eq!(there(&t, 0, "Sol Ring"), 1, "{}", log(&t));
}
#[test]
fn mission_briefing_opens_one_card() {
    let mut t = start();
    bury(&mut t, 0, "Lightning Bolt");
    stock(&mut t, 0, &["Forest", "Forest", "Forest"]);
    cast(&mut t, 0, "Mission Briefing", 0);
    t.0.pl[0].pool = [9; 6];
    let k = t.0.pl[0].gy.iter().position(|&x| x == id(&t, "Lightning Bolt")).unwrap();
    assert!(t.0.legal(0, Action::Cast(From::Gy(k), 0)), "{}", log(&t));
    t.0.act(0, Action::Cast(From::Gy(k), 0));
    t.0.settle();
    assert_eq!((in_gy(&t, 0, "Lightning Bolt"), gone(&t, 0, "Lightning Bolt")), (0, 1));
}
#[test]
fn narci_and_her_sagas() {
    let mut t = start();
    on(&mut t, 0, "Narci, Fable Singer");
    let l = life(&t, 1);
    let s = on(&mut t, 0, "The Legend of Kuruk");
    stock(&mut t, 0, &["Forest"; 9]);
    for k in 1..3 {
        assert_eq!(life(&t, 1), l, "chapter {k}");
        read_on(&mut t, s);
        t.0.settle();
    }
    assert_eq!((life(&t, 1), life(&t, 0)), (l - 4, 44), "{}", log(&t));
    let h = hand(&t, 0);
    let b = on(&mut t, 0, "Back to Basics");
    let i = at(&t, b);
    t.0.leave(i, How::Sacrifice);
    t.0.settle();
    assert_eq!(hand(&t, 0), h + 1);
}
#[test]
fn olorins_searing_light_with_two_spells_in_the_graveyard() {
    for n in [1, 2] {
        let mut t = start();
        for _ in 0..n { bury(&mut t, 0, "Ponder") }
        on(&mut t, 1, "Celes, Rune Knight");
        on(&mut t, 1, "Llanowar Elves");
        on(&mut t, 2, "Llanowar Elves");
        cast(&mut t, 0, "Olórin's Searing Light", 0);
        assert_eq!((there(&t, 1, "Celes, Rune Knight"), there(&t, 1, "Llanowar Elves"), there(&t, 2, "Llanowar Elves")), (0, 1, 0));
        assert_eq!((life(&t, 1), life(&t, 2), life(&t, 3)), if n == 2 { (36, 39, 40) } else { (40, 40, 40) }, "{}", log(&t));
    }
}
#[test]
fn phoenix_chick_comes_back() {
    for n in [2, 3] {
        let mut t = start();
        bury(&mut t, 0, "Phoenix Chick");
        lands(&mut t, 0, "Mountain", 2);
        let v: Vec<(u32, u8)> = (0..n).map(|_| (on(&mut t, 0, "Llanowar Elves"), 1)).collect();
        attack(&mut t, 0, &v);
        assert_eq!(there(&t, 0, "Phoenix Chick"), n / 3, "{}", log(&t));
        if n == 3 { assert_eq!(life(&t, 1), 40 - 3 - 2, "it attacks with a counter: {}", log(&t)) }
    }
}
#[test]
fn restless_lands() {
    let mut t = start();
    let (a, b) = (on(&mut t, 0, "Restless Spire"), on(&mut t, 0, "Restless Vinestalk"));
    let k = on(&mut t, 1, "Shard of the Nightbringer");
    t.0.active = 0;
    use_it(&mut t, a, 0);
    use_it(&mut t, b, 0);
    assert_eq!((pt(&t, a), pt(&t, b), has(&t, a, FIRST), has(&t, b, TRAMPLE)), ((2, 1), (5, 5), true, true));
    t.0.active = 1;
    t.0.refresh();
    assert!(!has(&t, a, FIRST), "only in its player's turn");
    attack(&mut t, 0, &[(b, 1)]);
    assert_eq!(pt(&t, k), (3, 3), "{}", log(&t));
}
#[test]
fn sandstone_oracle_catches_up() {
    let mut t = start();
    stock(&mut t, 0, &["Forest"; 9]);
    enters(&mut t, 0, "Sandstone Oracle");
    assert_eq!(hand(&t, 0), 0);
    hold(&mut t, 0, "Forest");
    for _ in 0..5 { hold(&mut t, 2, "Forest"); }
    enters(&mut t, 0, "Sandstone Oracle");
    assert_eq!(hand(&t, 0), 5, "{}", log(&t));
}
#[test]
fn sarevoks_tome() {
    let mut t = start();
    let s = on(&mut t, 0, "Sarevok's Tome");
    assert_eq!(t.0.mana_available(0), 1);
    assert!(!usable(&mut t, s, 0), "no dungeon completed");
    let s = enters(&mut t, 0, "Sarevok's Tome");
    let _ = s;
    t.0.refresh();
    assert_eq!(t.0.mana_available(0), 4, "with the initiative two each: {}", log(&t));
}
#[test]
fn satsuki_reads_on() {
    let mut t = start();
    let s = on(&mut t, 0, "Satsuki, the Living Lore");
    on(&mut t, 0, "The Legend of Kuruk");
    t.0.pl[0].hand.clear();
    stock(&mut t, 0, &["Forest"; 9]);
    m(&mut t, s).sick = false;
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    use_it(&mut t, s, 0);
    assert_eq!(hand(&t, 0), 1, "the second chapter: {}", log(&t));
    bury(&mut t, 0, "The Kami War");
    kill(&mut t, s);
    assert_eq!(in_hand(&t, 0, "The Kami War") + in_hand(&t, 0, "The Legend of Kuruk"), 1, "{}", log(&t));
}
#[test]
fn scalelord_reckoner_answers() {
    let mut t = start();
    on(&mut t, 0, "Scalelord Reckoner");
    let d = on(&mut t, 0, "Silumgar, the Drifting Death");
    let _ = d;
    let r = on(&mut t, 1, "Sol Ring");
    let e = on(&mut t, 0, "Llanowar Elves");
    let i = at(&t, e);
    t.0.touch_now(i, 1);
    t.0.settle();
    assert!(t.0.idx(r).is_some(), "no Dragon");
    let i = t.0.bf.iter().position(|m| m.card == id(&t, "Scalelord Reckoner")).unwrap();
    t.0.touch_now(i, 1);
    t.0.settle();
    assert!(t.0.idx(r).is_none(), "{}", log(&t));
}
#[test]
fn screeching_scorchbeast() {
    let mut t = start();
    let b = on(&mut t, 0, "Screeching Scorchbeast");
    stock(&mut t, 1, &["Forest", "Ponder", "Sol Ring", "Forest", "Ponder"]);
    attack(&mut t, 0, &[(b, 1)]);
    assert_eq!((0..4).map(|q| t.0.pl[q].rad).collect::<Vec<_>>(), [2; 4]);
    t.0.mill_now(1, 3);
    t.0.settle();
    assert_eq!(there(&t, 0, "Zombie Mutant 2/2"), 2, "the lands don't count: {}", log(&t));
    t.0.mill_now(1, 2);
    t.0.settle();
    assert_eq!(there(&t, 0, "Zombie Mutant 2/2"), 2, "once a turn");
}
#[test]
fn security_bypass_alone() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    let f = on(&mut t, 0, "Elvish Mystic");
    aura(&mut t, 0, "Security Bypass", e);
    for _ in 0..3 { on(&mut t, 1, "Krenko, Mob Boss"); }
    attack(&mut t, 0, &[(e, 1), (f, 1)]);
    assert!(said(&t, "blocks Llanowar Elves"), "{}", log(&t));
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    aura(&mut t, 0, "Security Bypass", e);
    for _ in 0..3 { on(&mut t, 1, "Krenko, Mob Boss"); }
    stock(&mut t, 0, &["Ponder", "Ponder"]);
    attack(&mut t, 0, &[(e, 1)]);
    assert_eq!((life(&t, 1), pt(&t, e)), (39, (2, 2)), "alone, and it connives: {}", log(&t));
}
#[test]
fn shanid_and_legends() {
    let mut t = start();
    on(&mut t, 0, "Shanid, Sleepers' Scourge");
    stock(&mut t, 0, &["Forest"; 9]);
    cast(&mut t, 0, "Celes, Rune Knight", 0);
    let h = hand(&t, 0);
    assert_eq!(life(&t, 0), 39, "{}", log(&t));
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!((hand(&t, 0), life(&t, 0)), (h, 39));
    let f = hold(&mut t, 0, "Forest");
    t.0.act(0, Action::Land(f));
    t.0.settle();
    assert_eq!(life(&t, 0), 39, "a Forest is no legend");
}
#[test]
fn shield_sphere_wears_out() {
    let mut t = start();
    let s = on(&mut t, 1, "Shield Sphere");
    let e = on(&mut t, 0, "Llanowar Elves");
    let v = t.0.view(at(&t, s));
    let _ = e;
    for k in 1..=5 { t.0.emit(Ev::Block, v, 1); t.0.settle(); assert_eq!(pt(&t, s), (0, 6 - k)) }
    t.0.emit(Ev::Block, v, 1);
    t.0.settle();
    assert!(t.0.idx(s).is_none());
}
#[test]
fn tangle_holds_attackers() {
    let mut t = start();
    let (a, b) = (on(&mut t, 1, "Celes, Rune Knight"), on(&mut t, 1, "Llanowar Elves"));
    t.0.active = 1;
    let i = at(&t, a);
    t.0.bf[i].attacking = Some(0);
    for x in [a, b] { m(&mut t, x).tapped = true }
    cast_now(&mut t, 0, "Tangle");
    let i = at(&t, a);
    t.0.bf[i].attacking = None;
    upkeep(&mut t, 1);
    assert!(perm(&t, a).tapped && !perm(&t, b).tapped);
}
#[test]
fn balrog_and_who_can_block_it() {
    let mut t = start();
    let b = on(&mut t, 0, "The Balrog, Durin's Bane");
    let (k, e) = (on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 1, "Llanowar Elves"));
    assert!(t.0.may_block(perm(&t, k), perm(&t, b)) && !t.0.may_block(perm(&t, e), perm(&t, b)));
    kill(&mut t, b);
    assert!(t.0.idx(k).is_none(), "{}", log(&t));
}
#[test]
fn tomik_minds_two() {
    for n in [1, 2] {
        let mut t = start();
        on(&mut t, 0, "Tomik, Wielder of Law");
        stock(&mut t, 0, &["Forest"; 3]);
        let mut v = vec![(on(&mut t, 1, "Elvish Mystic"), 2)];
        for _ in 0..n { v.push((on(&mut t, 1, "Llanowar Elves"), 0)) }
        attack(&mut t, 1, &v);
        assert_eq!((life(&t, 1), hand(&t, 0)), if n == 2 { (37, 1) } else { (40, 0) }, "{}", log(&t));
    }
}
#[test]
fn urban_retreat_from_hand() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    let f = hold(&mut t, 0, "Urban Retreat");
    let _ = f;
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.pl[0].pool = [9; 6];
    let act = |t: &T| t.0.actions(0, false).into_iter().find(|a| !matches!(a, Action::Land(_) | Action::Cast(..) | Action::Pass) && format!("{a:?}").contains("Hand"));
    assert!(act(&t).is_none(), "the creature is untapped");
    m(&mut t, e).tapped = true;
    let a = act(&t).unwrap_or_else(|| panic!("{:?}", t.0.actions(0, false)));
    t.0.act(0, a);
    t.0.settle();
    assert_eq!((there(&t, 0, "Urban Retreat"), in_hand(&t, 0, "Llanowar Elves"), t.0.bf.last().unwrap().tapped), (1, 1, true), "{}", log(&t));
}
#[test]
fn vampire_socialite_after_blood() {
    let mut t = start();
    let v = on(&mut t, 0, "Vampire 1/1");
    enters(&mut t, 0, "Vampire Socialite");
    assert_eq!(pt(&t, v), (1, 1));
    t.0.lose_life_now(1, 1);
    enters(&mut t, 0, "Vampire Socialite");
    assert_eq!(pt(&t, v), (2, 2), "{}", log(&t));
    let w = enters(&mut t, 0, "Vampire 1/1");
    assert_eq!(pt(&t, w), (3, 3), "one from each of the two");
}
#[test]
fn victor_counts_to_three() {
    let mut t = start();
    on(&mut t, 0, "Victor, Valgavoth's Seneschal");
    bury(&mut t, 2, "Krenko, Mob Boss");
    for q in 1..4 { hold(&mut t, q, "Forest"); }
    enters(&mut t, 0, "Back to Basics");
    assert_eq!(hand(&t, 1), 1);
    enters(&mut t, 0, "Back to Basics");
    assert_eq!((hand(&t, 1), hand(&t, 3), there(&t, 0, "Krenko, Mob Boss")), (0, 0, 0));
    enters(&mut t, 0, "Back to Basics");
    assert_eq!(there(&t, 0, "Krenko, Mob Boss"), 1);
    bury(&mut t, 2, "Celes, Rune Knight");
    enters(&mut t, 0, "Back to Basics");
    assert_eq!(there(&t, 0, "Celes, Rune Knight"), 0, "nothing the fourth time");
}

// ---- coins
/// Flips by the thousand: how often `f` comes true.
fn share(n: i32, mut f: impl FnMut(&mut T) -> bool) -> f32 { let mut t = start(); (0..n).filter(|_| f(&mut t)).count() as f32 / n as f32 }
#[test]
fn a_thumb_makes_two_coins_of_one() {
    let half = share(4000, |t| t.0.toss_now(0));
    assert!((half - 0.5).abs() < 0.04, "{half}");
    let mut t = start();
    on(&mut t, 0, "Krark's Thumb");
    let n = (0..4000).filter(|_| t.0.toss_now(0)).count() as f32 / 4000.0;
    assert!((n - 0.75).abs() < 0.04, "{n}");
    on(&mut t, 0, "Phantasmal Image");
    let other = (0..4000).filter(|_| t.0.toss_now(1)).count() as f32 / 4000.0;
    assert!((other - 0.5).abs() < 0.04, "not for the others: {other}");
}
#[test]
fn scoundrel_and_encounter_wait_for_a_win() {
    let mut t = start();
    let s = on(&mut t, 0, "Tavern Scoundrel");
    let c = on(&mut t, 0, "Chance Encounter");
    let o = on(&mut t, 1, "Okaun, Eye of Chaos");
    let (mut won, mut lost) = (0, 0);
    for _ in 0..40 {
        let was = (there(&t, 0, "Treasure"), perm(&t, c).charge, pt(&t, o).0);
        let w = t.0.toss_now(0);
        t.0.settle();
        let now = (there(&t, 0, "Treasure"), perm(&t, c).charge, pt(&t, o).0);
        if w { won += 1; assert_eq!((now.0, now.1), (was.0 + 2, was.1 + 1)); if won < 10 { assert_eq!(now.2, 2 * was.2, "whoever wins it") } } else { lost += 1; assert_eq!(now, was) }
        if won >= 9 { break }
    }
    assert!(won > 0 && lost > 0);
    let n = perm(&t, c).charge;
    t.0.toss_now(1);
    t.0.settle();
    assert_eq!(perm(&t, c).charge, n, "somebody else's flip");
    assert!(!t.0.over);
    m(&mut t, c).charge = 9;
    upkeep(&mut t, 0);
    assert!(!t.0.over);
    m(&mut t, c).charge = 10;
    upkeep(&mut t, 0);
    assert!(t.0.over && t.0.pl[0].alive);
    let _ = s;
}
#[test]
fn yusri_five_times() {
    let (mut free, mut five) = (0, 0);
    for seed in 0..200 {
        let mut t = start();
        t.0.rng = Rng(seed * 7919 + 1);
        let y = on(&mut t, 0, "Yusri, Fortune's Flame");
        stock(&mut t, 0, &["Forest"; 9]);
        attack(&mut t, 0, &[(y, 1)]);
        let won = hand(&t, 0) as i32;
        assert_eq!(life(&t, 0), 40 - 2 * (5 - won), "{}", log(&t));
        let f = hold(&mut t, 0, "Shard of the Nightbringer");
        let now = t.0.legal(0, Action::Cast(f, 0));
        assert_eq!(now, won == 5, "{}", log(&t));
        free += now as i32;
        five += (won == 5) as i32;
    }
    assert!(five > 0 && free == five);
}
#[test]
fn fiery_gambit_all_or_nothing() {
    let mut seen = [0; 3];
    for seed in 0..60 {
        let mut t = start();
        t.0.rng = Rng(seed * 104729 + 3);
        let k = on(&mut t, 1, "Krenko, Mob Boss");
        cast(&mut t, 0, "Fiery Gambit", 0);
        match (life(&t, 1), t.0.idx(k).is_some()) { (40, true) => seen[0] += 1, (40, false) => seen[1] += 1, (34, false) => seen[2] += 1, x => panic!("{x:?} {}", log(&t)) }
    }
    assert!(seen[0] > 20 && seen[2] > 3, "{seen:?}");
}
#[test]
fn ral_and_five_coins_nobody_wins() {
    let mut t = start();
    let r = on(&mut t, 0, "Ral Zarek");
    on(&mut t, 0, "Tavern Scoundrel");
    let (a, b) = (on(&mut t, 1, "Sol Ring"), on(&mut t, 0, "Celes, Rune Knight"));
    m(&mut t, b).tapped = true;
    use_it(&mut t, r, 0);
    assert!(!perm(&t, b).tapped, "{}", log(&t));
    let _ = a;
    m(&mut t, r).charge = 7;
    m(&mut t, r).used = 0;
    t.0.turn += 1;
    use_it(&mut t, r, 2);
    assert_eq!(there(&t, 0, "Treasure"), 0, "heads aren't won");
    assert!(said(&t, "of 5"), "{}", log(&t));
}

// ---- waterbending
#[test]
fn spirit_water_revival_with_and_without() {
    let mut t = start();
    lands(&mut t, 0, "Island", 3);
    let five: Vec<u32> = (0..5).map(|_| on(&mut t, 0, "Solemn Simulacrum")).collect();
    stock(&mut t, 0, &["Forest"; 12]);
    bury(&mut t, 0, "Ponder");
    let f = hold(&mut t, 0, "Spirit Water Revival");
    assert!(t.0.legal(0, Action::Cast(f, 0)) && !t.0.legal(0, Action::Cast(f, 1)), "five aren't six");
    let r = on(&mut t, 0, "Sol Ring");
    assert!(t.0.legal(0, Action::Cast(f, 1)), "the Ring's mana helps");
    t.0.act(0, Action::Cast(f, 1));
    t.0.settle();
    assert_eq!((hand(&t, 0), in_gy(&t, 0, "Ponder"), t.0.pl[0].boundless, gone(&t, 0, "Spirit Water Revival")), (7, 0, true, 1), "{}", log(&t));
    assert!(five.iter().filter(|&&x| perm(&t, x).tapped).count() >= 4 && perm(&t, r).tapped);
    let mut t = start();
    lands(&mut t, 0, "Island", 3);
    stock(&mut t, 0, &["Forest"; 12]);
    cast(&mut t, 0, "Spirit Water Revival", 0);
    assert_eq!((hand(&t, 0), t.0.pl[0].boundless), (2, false));
}
#[test]
fn waterbenders_restoration_takes_who_it_pays_for() {
    let mut t = start();
    lands(&mut t, 0, "Island", 2);
    let (a, b) = (on(&mut t, 0, "Celes, Rune Knight"), on(&mut t, 0, "Krenko, Mob Boss"));
    let f = hold(&mut t, 0, "Waterbender's Restoration");
    assert!(t.0.legal(0, Action::Cast(f, 2)) && !t.0.legal(0, Action::Cast(f, 3)));
    t.0.act(0, Action::Cast(f, 2));
    t.0.settle();
    assert!(t.0.idx(a).is_none() && t.0.idx(b).is_none(), "{}", log(&t));
    end(&mut t, 0);
    assert_eq!((there(&t, 0, "Celes, Rune Knight"), there(&t, 0, "Krenko, Mob Boss")), (1, 1));
}
#[test]
fn aang_bends_spells_and_creatures() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    enters(&mut t, 0, "Aang, Swift Savior");
    assert!(t.0.idx(k).is_none(), "{}", log(&t));
    assert_eq!(t.0.pl[1].exile.len(), 1);
    // (in answer to a spell)
    let mut t = start();
    lands(&mut t, 0, "Command Tower", 4);
    let a = hold(&mut t, 0, "Aang, Swift Savior");
    let _ = a;
    t.0.active = 1;
    t.0.phase = Phase::Main1;
    let f = hold(&mut t, 1, "Shard of the Nightbringer");
    t.0.pl[1].pool = [9; 6];
    t.0.act(1, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!((there(&t, 0, "Aang, Swift Savior"), there(&t, 1, "Shard of the Nightbringer"), t.0.pl[1].exile.len()), (1, 0, 1), "{}", log(&t));
    let x = t.0.bf.iter().find(|m| m.card == id(&t, "Aang, Swift Savior")).unwrap().id;
    use_it(&mut t, x, 0);
    assert_eq!(pt(&t, x), (5, 5));
    let e = on(&mut t, 0, "Llanowar Elves");
    m(&mut t, e).tapped = true;
    attack(&mut t, 0, &[(x, 2)]);
    assert_eq!((pt(&t, x), pt(&t, e)), ((6, 6), (2, 2)), "what is tapped: {}", log(&t));
}
#[test]
fn katara_makes_them_all_alike() {
    let mut t = start();
    let k = on(&mut t, 0, "Katara, Water Tribe's Hope");
    let v: Vec<u32> = (0..4).map(|_| on(&mut t, 0, "Rat 1/1")).collect();
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    assert!(!t.0.legal(0, Action::Ability(k, 0, 0)), "X can't be 0");
    assert!(t.0.legal(0, Action::Ability(k, 0, 5)) && !t.0.legal(0, Action::Ability(k, 0, 6)));
    t.0.act(0, Action::Ability(k, 0, 5));
    t.0.settle();
    assert_eq!(pt(&t, v[0]), (5, 5));
    t.0.active = 1;
    for x in v { m(&mut t, x).tapped = false }
    assert!(!t.0.legal(0, Action::Ability(k, 0, 2)), "only in her player's turn");
}

// ---- copies
#[test]
fn copies_that_are_more() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    cast(&mut t, 0, "Altered Ego", 3);
    let e = t.0.bf.iter().find(|m| m.ctrl == 0 && m.card == id(&t, "Krenko, Mob Boss")).expect("a copy").id;
    assert_eq!(pt(&t, e), (6, 6), "{}", log(&t));
    let mut t = start();
    on(&mut t, 0, "Shard of the Nightbringer");
    let u = enters(&mut t, 0, "Undercover Operative");
    assert_eq!((pt(&t, u), perm(&t, u).shields), ((8, 8), 1), "of its player's own: {}", log(&t));
    let mut t = start();
    let k2 = on(&mut t, 1, "Krenko, Mob Boss");
    let u = enters(&mut t, 0, "Undercover Operative");
    assert_eq!((perm(&t, u).card, perm(&t, u).shields), (id(&t, "Krenko, Mob Boss"), 0));
    let d = enters(&mut t, 2, "Mocking Doppelganger");
    let _ = k;
    assert_eq!(perm(&t, d).card, id(&t, "Krenko, Mob Boss"), "{}", log(&t));
    assert!(perm(&t, u).urged != 0 && perm(&t, k2).urged != 0 && perm(&t, d).urged == 0, "the others with that name");
    let i = at(&t, d);
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert_eq!(perm(&t, k2).urged, 0);
}
#[test]
fn nanogene_conversion() {
    let mut t = start();
    let (a, b, c) = (on(&mut t, 0, "Clackbridge Troll"), on(&mut t, 0, "Llanowar Elves"), on(&mut t, 1, "Rat 1/1"));
    for _ in 0..4 { on(&mut t, 0, "Llanowar Elves"); }
    for m in &mut t.0.bf { m.sick = false }
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    let f = hold(&mut t, 0, "Nanogene Conversion");
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    let k = id(&t, "Clackbridge Troll");
    let all: Vec<bool> = [a, b, c].iter().map(|&x| t.0.idx(x).is_some_and(|i| t.0.bf[i].card == k)).collect();
    assert_eq!(all, [true, true, true], "nobody is legendary twice: {}", log(&t));
    end(&mut t, 0);
    assert_eq!((perm(&t, b).card, perm(&t, c).card), (id(&t, "Llanowar Elves"), id(&t, "Rat 1/1")));
}
#[test]
fn naga_from_the_graveyard() {
    let mut t = start();
    bury(&mut t, 0, "Naga Fleshcrafter");
    let (a, b, c) = (on(&mut t, 0, "Shard of the Nightbringer"), on(&mut t, 0, "Llanowar Elves"), on(&mut t, 1, "Rat 1/1"));
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::GyAbility(0, 0)));
    t.0.act(0, Action::GyAbility(0, 0));
    t.0.settle();
    assert_eq!((pt(&t, a), pt(&t, b), pt(&t, c)), ((9, 9), (8, 8), (1, 1)), "{}", log(&t));
}
#[test]
fn scion_and_dino() {
    let mut t = start();
    let s = on(&mut t, 0, "Scion of the Ur-Dragon");
    stock(&mut t, 0, &["Forest", "Silumgar, the Drifting Death", "Llanowar Elves"]);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    use_it(&mut t, s, 0);
    assert_eq!((perm(&t, s).card, in_gy(&t, 0, "Silumgar, the Drifting Death")), (id(&t, "Silumgar, the Drifting Death"), 1), "{}", log(&t));
    end(&mut t, 0);
    assert_eq!(perm(&t, s).card, id(&t, "Scion of the Ur-Dragon"));
    let d = on(&mut t, 0, "Dino DNA");
    t.0.pl[0].gy.clear();
    bury(&mut t, 1, "Krenko, Mob Boss");
    t.0.phase = Phase::Main1;
    assert!(!usable(&mut t, d, 1));
    use_it(&mut t, d, 0);
    use_it(&mut t, d, 1);
    let k = t.0.bf.iter().find(|m| m.ctrl == 0 && m.card == id(&t, "Krenko, Mob Boss")).unwrap_or_else(|| panic!("{}", log(&t)));
    assert_eq!((k.p, k.t, k.kw & TRAMPLE != 0), (6, 6, true), "{}", log(&t));
    use_it(&mut t, d, 1);
    assert!(there(&t, 0, "Krenko, Mob Boss") >= 1, "again and again");
}

// ---- rules for others
#[test]
fn split_second_from_samut_and_shadow() {
    for (lord, free) in [(None, true), (Some("Samut, Tyrant of Naktamun"), false)] {
        let mut t = start();
        if let Some(n) = lord { on(&mut t, 0, n); }
        lands(&mut t, 1, "Island", 2);
        let _ = hold(&mut t, 1, "Counterspell");
        on(&mut t, 1, "Krenko, Mob Boss");
        t.0.active = 0;
        cast(&mut t, 0, "Deadly Tempest", 0);
        assert_eq!(in_hand(&t, 1, "Counterspell"), if free { 0 } else { 1 }, "{}", log(&t));
    }
    let mut t = start();
    on(&mut t, 0, "Shadow the Hedgehog");
    let k = id(&t, "Lightning Bolt");
    assert!(!t.0.splits_now(k, 0));
    on(&mut t, 0, "Sol Ring");
    lands(&mut t, 0, "Mountain", 1);
    let f = hold(&mut t, 0, "Tavern Scoundrel");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert!(t.0.splits_now(id(&t, "Tavern Scoundrel"), 0), "paid with the Ring");
    let h = hand(&t, 0);
    stock(&mut t, 0, &["Forest"; 5]);
    let s = t.0.bf.iter().find(|m| m.card == id(&t, "Shadow the Hedgehog")).unwrap().id;
    let e = on(&mut t, 0, "Llanowar Elves");
    kill(&mut t, e);
    assert_eq!(hand(&t, 0), h);
    kill(&mut t, s);
    assert_eq!(hand(&t, 0), h + 1);
}
#[test]
fn flash_for_everybody() {
    let mut t = start();
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    for q in [1, 2] { t.0.pl[q].pool = [9; 6]; }
    let e = |t: &mut T, q: u8| { let f = hold(t, q, "Llanowar Elves"); let y = t.0.legal(q, Action::Cast(f, 0)) && t.0.flash_now(q, "Llanowar Elves"); t.0.pl[q as usize].hand.clear(); y };
    assert!(!e(&mut t, 1));
    on(&mut t, 0, "Quick Sliver");
    assert!(!e(&mut t, 1), "no Sliver");
    on(&mut t, 2, "Tidal Barracuda");
    assert!(e(&mut t, 1));
    t.0.active = 2;
    assert!(!e(&mut t, 1), "not in its player's turn");
}
#[test]
fn life_that_comes_to_something_else() {
    let mut t = start();
    on(&mut t, 0, "Tainted Remedy");
    t.0.gain(1, 5);
    t.0.gain(0, 5);
    assert_eq!((life(&t, 0), life(&t, 1)), (45, 35));
    on(&mut t, 1, "Plague Drone");
    t.0.gain(0, 5);
    assert_eq!(life(&t, 0), 40);
    let mut t = start();
    on(&mut t, 0, "Phial of Galadriel");
    t.0.gain(0, 3);
    assert_eq!(life(&t, 0), 43);
    t.0.pl[0].life = 5;
    t.0.gain(0, 3);
    assert_eq!(life(&t, 0), 11);
    stock(&mut t, 0, &["Forest"; 5]);
    t.0.draw(0, 1);
    assert_eq!(hand(&t, 0), 2);
    t.0.draw(0, 1);
    assert_eq!(hand(&t, 0), 3);
}
#[test]
fn archon_as_long_as_he_reigns() {
    let mut t = start();
    enters(&mut t, 0, "Archon of Coronation");
    let e = on(&mut t, 1, "Llanowar Elves");
    for m in &mut t.0.bf { m.tapped = true }
    let bolt = t.0.card_view(id(&t, "Lightning Bolt"), 1);
    t.0.dmg_player(0, 3, &bolt, false);
    assert_eq!(life(&t, 0), 40);
    t.0.lose_life_now(0, 1);
    assert_eq!(life(&t, 0), 39, "life lost otherwise");
    attack(&mut t, 1, &[(e, 0)]);
    assert_eq!((life(&t, 0), t.0.monarch), (39, Some(1)), "the crown goes all the same");
    t.0.dmg_player(0, 3, &bolt, false);
    assert_eq!(life(&t, 0), 36);
}
#[test]
fn everlasting_torment() {
    let mut t = start();
    on(&mut t, 0, "Everlasting Torment");
    let k = on(&mut t, 1, "Shard of the Nightbringer");
    let bolt = t.0.card_view(id(&t, "Lightning Bolt"), 0);
    let i = at(&t, k);
    t.0.dmg_perm(i, 3, &bolt);
    t.0.settle();
    assert_eq!((pt(&t, k), perm(&t, k).dmg), ((5, 5), 0));
    t.0.gain(0, 5);
    assert_eq!(life(&t, 0), 40);
    on(&mut t, 1, "Solitary Confinement");
    t.0.dmg_player(1, 3, &bolt, false);
    assert_eq!(life(&t, 1), 37, "nothing prevents it");
}
#[test]
fn banefire_from_five_on() {
    for x in [4, 5] {
        let mut t = start();
        for q in 1..4 { on(&mut t, q, "Solitary Confinement"); }
        lands(&mut t, 1, "Island", 2);
        let _ = hold(&mut t, 1, "Counterspell");
        for q in 1..4 { t.0.pl[q].life = 5 }
        let bolt = t.0.card_view(id(&t, "Banefire"), 0);
        let c = id(&t, "Banefire");
        let sure = t.0.sure_now(0, c, x);
        assert_eq!(sure, x == 5);
        t.0.dmg_player(1, x, &bolt, false);
        assert_eq!(life(&t, 1), if x == 5 { 0 } else { 5 });
    }
}
#[test]
fn solemnity() {
    let mut t = start();
    on(&mut t, 0, "Solemnity");
    let e = on(&mut t, 1, "Llanowar Elves");
    let i = at(&t, e);
    t.0.add_counters(i, 2);
    t.0.refresh();
    assert_eq!(pt(&t, e), (1, 1));
    let g = on(&mut t, 0, "Gavel of the Righteous");
    combat(&mut t, 0);
    assert_eq!(perm(&t, g).charge, 0);
    let k = enters(&mut t, 0, "Koth, Fire of Resistance");
    assert_eq!(perm(&t, k).charge, 4, "planeswalkers are none of these");
}
#[test]
fn confinement() {
    let mut t = start();
    let c = on(&mut t, 0, "Solitary Confinement");
    stock(&mut t, 0, &["Forest"; 5]);
    assert_eq!(t.0.open_players(0, true).contains(&0), false, "not even by its own player");
    assert!(!t.0.open_players(1, true).contains(&0));
    hold(&mut t, 0, "Forest");
    upkeep(&mut t, 0);
    assert_eq!((hand(&t, 0), t.0.idx(c).is_some()), (0, true), "a card for it, and none drawn: {}", log(&t));
    upkeep(&mut t, 0);
    assert!(t.0.idx(c).is_none());
}
#[test]
fn static_orb_lets_two_wake() {
    let mut t = start();
    let o = on(&mut t, 1, "Static Orb");
    let v: Vec<u32> = (0..5).map(|_| on(&mut t, 0, "Forest")).collect();
    for &x in &v { m(&mut t, x).tapped = true }
    upkeep(&mut t, 0);
    assert_eq!(v.iter().filter(|&&x| !perm(&t, x).tapped).count(), 2);
    m(&mut t, o).tapped = true;
    upkeep(&mut t, 0);
    assert_eq!(v.iter().filter(|&&x| !perm(&t, x).tapped).count(), 5);
}
#[test]
fn clarion_conqueror() {
    let mut t = start();
    let (k, s, p) = (on(&mut t, 0, "Krenko, Mob Boss"), on(&mut t, 0, "Dino DNA"), on(&mut t, 0, "Koth, Fire of Resistance"));
    bury(&mut t, 0, "Llanowar Elves");
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    assert!(usable(&mut t, k, 0) && usable(&mut t, s, 0) && usable(&mut t, p, 0));
    on(&mut t, 1, "Clarion Conqueror");
    assert!(!usable(&mut t, k, 0) && !usable(&mut t, s, 0) && !usable(&mut t, p, 0));
}
#[test]
fn zurgos_warriors_stay() {
    let mut t = start();
    let z = on(&mut t, 0, "Zurgo, Thunder's Decree");
    attack(&mut t, 0, &[(z, 1)]);
    assert_eq!(there(&t, 0, "Warrior 1/1"), 2);
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Warrior 1/1"), 2, "{}", log(&t));
    let mut t = start();
    let z = on(&mut t, 0, "Zurgo, Thunder's Decree");
    attack(&mut t, 0, &[(z, 1)]);
    t.0.phase = Phase::Main2;
    let w = t.0.bf.iter().position(|m| m.card == id(&t, "Warrior 1/1")).unwrap();
    assert!(t.0.sacrificable(w), "before the end step");
    kill(&mut t, z);
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Warrior 1/1"), 0);
}
#[test]
fn liesa_costs_life() {
    let mut t = start();
    let k = id(&t, "Liesa, Shroud of Dusk");
    assert_eq!(t.0.spell_cost(0, k, From::Hand(0), 0).mv(), 5);
    on(&mut t, 0, "Liesa, Shroud of Dusk");
    cast(&mut t, 1, "Ponder", 0);
    assert_eq!((life(&t, 0), life(&t, 1)), (40, 38), "{}", log(&t));
}
#[test]
fn astor_makes_equipping_cheap() {
    let mut t = start();
    let k = on(&mut t, 0, "Nazgûl Battle-Mace");
    let e = on(&mut t, 0, "Llanowar Elves");
    lands(&mut t, 0, "Forest", 1);
    m(&mut t, e).tapped = true;
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    assert!(!t.0.legal(0, Action::Equip(k, e)));
    on(&mut t, 0, "Astor, Bearer of Blades");
    assert!(t.0.legal(0, Action::Equip(k, e)));
    on(&mut t, 1, "Astor, Bearer of Blades");
}
#[test]
fn battle_mace_takes_what_they_give_up() {
    let mut t = start();
    let k = on(&mut t, 0, "Nazgûl Battle-Mace");
    let e = on(&mut t, 0, "Llanowar Elves");
    let r = on(&mut t, 1, "Celes, Rune Knight");
    t.0.pl[1].life = 3;
    let i = at(&t, r);
    t.0.leave(i, How::Sacrifice);
    t.0.settle();
    assert_eq!(there(&t, 0, "Celes, Rune Knight"), 0, "nobody bears it");
    put_on(&mut t, k, e);
    let r = on(&mut t, 1, "Krenko, Mob Boss");
    let i = at(&t, r);
    t.0.leave(i, How::Sacrifice);
    t.0.settle();
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), life(&t, 1)), (1, 3), "{}", log(&t));
}
#[test]
fn what_happened_this_turn() {
    let mut t = start();
    let w = on(&mut t, 0, "Wakka, Devoted Guardian");
    let e = on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 1, "Lasting Tarfire");
    end(&mut t, 0);
    assert_eq!((pt(&t, e), life(&t, 0)), ((1, 1), 40));
    let i = at(&t, w);
    t.0.add_counters(i, 1);
    end(&mut t, 0);
    assert_eq!(pt(&t, e), (2, 2), "{}", log(&t));
    assert_eq!(life(&t, 0), 40, "it was somebody else who put it there");
    let mut t = start();
    on(&mut t, 0, "Ephara, God of the Polis");
    stock(&mut t, 0, &["Forest"; 9]);
    upkeep(&mut t, 1);
    assert_eq!(hand(&t, 0), 0);
    enters(&mut t, 0, "Llanowar Elves");
    upkeep(&mut t, 2);
    assert_eq!(hand(&t, 0), 1, "{}", log(&t));
    upkeep(&mut t, 3);
    assert_eq!(hand(&t, 0), 1, "that was the turn before");
    let mut t = start();
    on(&mut t, 0, "Rat King, Verminister");
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Rat 1/1"), 0);
    let e = on(&mut t, 0, "Llanowar Elves");
    kill(&mut t, e);
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Rat 1/1"), 1);
    let mut t = start();
    on(&mut t, 0, "Rith, Liberated Primeval");
    let e = on(&mut t, 1, "Solemn Simulacrum");
    let bolt = t.0.card_view(id(&t, "Lightning Bolt"), 2);
    let i = at(&t, e);
    t.0.dmg_perm(i, 2, &bolt);
    t.0.settle();
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Dragon 4/4"), 0, "exactly enough");
    let e = on(&mut t, 1, "Solemn Simulacrum");
    let i = at(&t, e);
    t.0.dmg_perm(i, 3, &bolt);
    t.0.settle();
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Dragon 4/4"), 1);
}
#[test]
fn rat_king_raises_all_of_a_name() {
    let mut t = start();
    let k = on(&mut t, 0, "Rat King, Verminister");
    for _ in 0..3 { on(&mut t, 0, "Rat 1/1"); }
    for _ in 0..3 { bury(&mut t, 0, "Shard of the Nightbringer") }
    bury(&mut t, 0, "Llanowar Elves");
    use_it(&mut t, k, 0);
    assert_eq!((there(&t, 0, "Shard of the Nightbringer"), there(&t, 0, "Llanowar Elves"), there(&t, 0, "Rat 1/1")), (3, 0, 0), "{}", log(&t));
}
#[test]
fn spells_from_what_was_milled() {
    let mut t = start();
    let r = on(&mut t, 0, "Raul, Trouble Shooter");
    bury(&mut t, 0, "Llanowar Elves");
    stock(&mut t, 0, &["Tavern Scoundrel", "Shuri, Wakandan Inventor", "Forest"]);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    use_it(&mut t, r, 0);
    t.0.pl[0].pool = [9; 6];
    let open = |t: &T, n: &str| { let k = t.0.pl[0].gy.iter().position(|&x| x == id(t, n)).unwrap(); t.0.legal(0, Action::Cast(From::Gy(k), 0)) };
    assert!(open(&t, "Tavern Scoundrel") && !open(&t, "Llanowar Elves"), "{}", log(&t));
    t.0.mill_now(0, 1);
    let k = t.0.pl[0].gy.iter().position(|&x| x == id(&t, "Tavern Scoundrel")).unwrap();
    t.0.act(0, Action::Cast(From::Gy(k), 0));
    t.0.settle();
    t.0.pl[0].pool = [9; 6];
    assert!(!open(&t, "Shuri, Wakandan Inventor"), "once a turn");
    let mut t = start();
    on(&mut t, 0, "Banon, the Returners' Leader");
    let e = on(&mut t, 0, "Llanowar Elves");
    kill(&mut t, e);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)), "from the battlefield");
    hold(&mut t, 0, "Tavern Scoundrel");
    t.0.discard(0, 1);
    t.0.settle();
    assert!(t.0.legal(0, Action::Cast(From::Gy(1), 0)), "{}", log(&t));
}
#[test]
fn other_ways_to_pay() {
    let mut t = start();
    lands(&mut t, 0, "Island", 1);
    let f = hold(&mut t, 0, "Gush");
    assert!(!t.0.legal(0, Action::Cast(f, 1)));
    lands(&mut t, 0, "Island", 1);
    stock(&mut t, 0, &["Forest"; 5]);
    t.0.act(0, Action::Cast(f, 1));
    t.0.settle();
    assert_eq!((in_hand(&t, 0, "Island"), hand(&t, 0), there(&t, 0, "Island")), (2, 4, 0), "{}", log(&t));
    let mut t = start();
    let f = hold(&mut t, 0, "Walk the Aeons");
    t.0.pl[0].pool = [9; 6];
    lands(&mut t, 0, "Island", 2);
    assert!(!t.0.legal(0, Action::Cast(f, 1)));
    lands(&mut t, 0, "Island", 1);
    assert!(t.0.legal(0, Action::Cast(f, 1)));
    t.0.act(0, Action::Cast(f, 1));
    t.0.settle();
    assert_eq!((in_hand(&t, 0, "Walk the Aeons"), in_gy(&t, 0, "Island")), (1, 3), "{}", log(&t));
    let mut t = start();
    lands(&mut t, 1, "Forest", 1);
    for n in ["Island", "Ponder", "Foil"] { hold(&mut t, 0, n); }
    t.0.active = 1;
    cast(&mut t, 1, "Shard of the Nightbringer", 0);
    assert_eq!((there(&t, 1, "Shard of the Nightbringer"), hand(&t, 0), in_gy(&t, 0, "Island"), in_gy(&t, 0, "Ponder")), (0, 0, 1, 1), "{}", log(&t));
    let mut t = start();
    for n in ["Ponder", "Ponder", "Foil"] { hold(&mut t, 0, n); }
    t.0.active = 1;
    cast(&mut t, 1, "Shard of the Nightbringer", 0);
    assert_eq!(there(&t, 1, "Shard of the Nightbringer"), 1, "no Island");
    let mut t = start();
    let f = hold(&mut t, 0, "Archive Trap");
    assert!(!t.0.legal(0, Action::Cast(f, 1)));
    stock(&mut t, 0, &["Forest"; 5]);
    stock(&mut t, 1, &["Forest"; 30]);
    let o = on(&mut t, 0, "Navigation Orb");
    use_it(&mut t, o, 0);
    assert!(!t.0.legal(0, Action::Cast(f, 1)), "its own search doesn't count");
    let o = on(&mut t, 1, "Navigation Orb");
    use_it(&mut t, o, 0);
    let f = hold(&mut t, 0, "Archive Trap");
    assert!(t.0.legal(0, Action::Cast(f, 1)), "{}", log(&t));
}
#[test]
fn counters_for_mana_from_artifacts() {
    let mut t = start();
    on(&mut t, 0, "Coin of Mastery");
    on(&mut t, 0, "Sol Ring");
    lands(&mut t, 0, "Command Tower", 3);
    let f = hold(&mut t, 0, "Shard of the Nightbringer");
    assert!(!t.0.legal(0, Action::Cast(f, 0)));
    t.0.pl[0].hand.clear();
    let f = hold(&mut t, 0, "Solemn Simulacrum");
    lands(&mut t, 0, "Command Tower", 1);
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    let s = t.0.bf.iter().find(|m| m.card == id(&t, "Solemn Simulacrum")).unwrap();
    assert_eq!(s.counters, 2, "{}", log(&t));
    let r = enters(&mut t, 0, "Llanowar Elves");
    assert_eq!(perm(&t, r).counters, 0, "it wasn't cast");
}
#[test]
fn colorless_mana_counts() {
    for ring in [true, false] {
        let mut t = start();
        if ring { on(&mut t, 0, "Sol Ring"); lands(&mut t, 0, "Labyrinth of Skophos", 1) } else { lands(&mut t, 0, "Forest", 3) }
        lands(&mut t, 0, "Forest", 4);
        bury(&mut t, 0, "Forest");
        bury(&mut t, 0, "Quandrix, the Proof");
        bury(&mut t, 0, "Shuri, Wakandan Inventor");
        bury(&mut t, 0, "Tidal Barracuda");
        bury(&mut t, 0, "Banon, the Returners' Leader");
        let c = on(&mut t, 1, "Celes, Rune Knight");
        let k = on(&mut t, 2, "Lasting Tarfire");
        let o = on(&mut t, 2, "Tainted Remedy");
        t.0.active = 0;
        let f = hold(&mut t, 0, "Desecrate Reality");
        t.0.act(0, Action::Cast(f, 0));
        t.0.settle();
        assert!(t.0.idx(c).is_none() && t.0.idx(k).is_none() && t.0.idx(o).is_some(), "{}", log(&t));
        assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & (CREATURE | ARTIFACT) != 0).count(), if ring { 1 } else { 0 }, "{}", log(&t));
    }
}
#[test]
fn faces_turned_up() {
    let mut t = start();
    on(&mut t, 0, "Zimone, Mystery Unraveler");
    stock(&mut t, 0, &["Shard of the Nightbringer", "Forest", "Forest", "Forest"]);
    t.0.active = 0;
    enters(&mut t, 0, "Forest");
    let x = t.0.bf.iter().find(|m| m.turned).expect("manifested").id;
    assert_eq!(pt(&t, x), (2, 2));
    enters(&mut t, 0, "Forest");
    assert_eq!((pt(&t, x), perm(&t, x).turned), ((8, 8), false), "{}", log(&t));
    let mut t = start();
    let h = on(&mut t, 0, "Hauntwoods Shrieker");
    assert!(!usable(&mut t, h, 0));
    stock(&mut t, 0, &["Celes, Rune Knight", "Forest", "Forest"]);
    attack(&mut t, 0, &[(h, 1)]);
    let x = t.0.bf.iter().find(|m| m.turned).expect("manifested").id;
    use_it(&mut t, h, 0);
    assert_eq!(perm(&t, x).card, id(&t, "Celes, Rune Knight"), "{}", log(&t));
    let mut t = start();
    on(&mut t, 0, "Ugin's Mastery");
    stock(&mut t, 0, &["Celes, Rune Knight", "Forest", "Forest"]);
    cast(&mut t, 0, "Shield Sphere", 0);
    let x = t.0.bf.iter().find(|m| m.turned).expect("manifested").id;
    let e = on(&mut t, 0, "Celes, Rune Knight");
    attack(&mut t, 0, &[(e, 1)]);
    assert!(perm(&t, x).turned, "four aren't six");
    let e = on(&mut t, 0, "Shard of the Nightbringer");
    attack(&mut t, 0, &[(e, 1)]);
    assert!(t.0.idx(x).is_none_or(|i| !t.0.bf[i].turned), "{}", log(&t));
}
#[test]
fn removed_from_combat() {
    let mut t = start();
    let s = on(&mut t, 0, "Spires of Orazca");
    let a = on(&mut t, 1, "Shard of the Nightbringer");
    assert!(!usable(&mut t, s, 0));
    t.0.active = 1;
    t.0.phase = Phase::Combat;
    let i = at(&t, a);
    (t.0.bf[i].attacking, t.0.bf[i].tapped) = (Some(0), true);
    use_it(&mut t, s, 0);
    assert!(perm(&t, a).attacking.is_none() && !perm(&t, a).tapped);
}
#[test]
fn party_for_everybody() {
    let mut t = start();
    enters(&mut t, 0, "Life of the Party");
    for q in 0..4 { assert_eq!(there(&t, q, "Life of the Party"), 1, "{}", log(&t)) }
    let x = t.0.bf.iter().find(|m| m.ctrl == 1 && m.card == id(&t, "Life of the Party")).unwrap().id;
    let mine = t.0.bf.iter().find(|m| m.ctrl == 0 && m.card == id(&t, "Life of the Party")).unwrap().id;
    assert!(perm(&t, x).urged != 0 && perm(&t, mine).urged == 0);
    for _ in 0..3 { upkeep(&mut t, 0) }
    assert!(perm(&t, x).urged != 0, "for the rest of the game");
}
#[test]
fn exiled_and_back() {
    let mut t = start();
    on(&mut t, 0, "Nahiri's Resolve");
    let s = on(&mut t, 0, "Solemn Simulacrum");
    stock(&mut t, 0, &["Forest"; 9]);
    end(&mut t, 0);
    if t.0.idx(s).is_none() {
        assert_eq!(there(&t, 0, "Solemn Simulacrum"), 0);
        upkeep(&mut t, 1);
        assert_eq!(there(&t, 0, "Solemn Simulacrum"), 0, "not in theirs");
        upkeep(&mut t, 0);
        assert_eq!(there(&t, 0, "Solemn Simulacrum"), 1, "{}", log(&t));
    } else { panic!("it stays: {}", log(&t)) }
    let mut t = start();
    let (a, b) = (on(&mut t, 1, "Shard of the Nightbringer"), on(&mut t, 2, "Rat 1/1"));
    cast(&mut t, 0, "Morningtide's Light", 0);
    assert!(t.0.idx(a).is_none() && t.0.idx(b).is_none(), "{}", log(&t));
    let bolt = t.0.card_view(id(&t, "Lightning Bolt"), 1);
    t.0.dmg_player(0, 3, &bolt, false);
    assert_eq!(life(&t, 0), 40);
    end(&mut t, 0);
    let x = t.0.bf.iter().find(|m| m.card == id(&t, "Shard of the Nightbringer")).expect("back");
    assert!(x.tapped && x.ctrl == 1);
    t.0.dmg_player(0, 3, &bolt, false);
    assert_eq!(life(&t, 0), 40, "until the next turn");
    upkeep(&mut t, 0);
    t.0.dmg_player(0, 3, &bolt, false);
    assert_eq!(life(&t, 0), 37);
}
#[test]
fn last_gift() {
    let mut t = start();
    for q in 0..3 { on(&mut t, q, "Llanowar Elves"); bury(&mut t, q, "Celes, Rune Knight") }
    enters(&mut t, 0, "Bringer of the Last Gift");
    assert_eq!(there(&t, 1, "Llanowar Elves"), 1, "it wasn't cast");
    cast(&mut t, 0, "Bringer of the Last Gift", 0);
    for q in 0..3 { assert_eq!((there(&t, q, "Llanowar Elves"), there(&t, q, "Celes, Rune Knight"), in_gy(&t, q, "Llanowar Elves")), (0, 1, 1), "{}", log(&t)) }
}
#[test]
fn baeloth_goads_the_weak() {
    let mut t = start();
    let b = on(&mut t, 0, "Baeloth Barrityl, Entertainer");
    let (e, c) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Celes, Rune Knight"));
    t.0.refresh();
    assert!(perm(&t, e).urged != 0 && perm(&t, c).urged == 0);
    let i = at(&t, b);
    t.0.add_counters(i, 3);
    t.0.refresh();
    assert!(perm(&t, c).urged != 0, "stronger now");
    let k = on(&mut t, 2, "Shard of the Nightbringer");
    let _ = k;
    attack(&mut t, 1, &[(e, 2)]);
    assert_eq!((t.0.idx(e).is_some(), there(&t, 0, "Treasure")), (false, 1), "{}", log(&t));
}
#[test]
fn identity_for_the_others() {
    let mut t = start();
    let k = on(&mut t, 1, "Celes, Rune Knight");
    cast(&mut t, 0, "Fractured Identity", 0);
    assert!(t.0.idx(k).is_none());
    assert_eq!((0..4).map(|q| there(&t, q, "Celes, Rune Knight")).collect::<Vec<_>>(), [1, 0, 1, 1], "{}", log(&t));
}
#[test]
fn captain_of_the_crown() {
    let mut t = start();
    enters(&mut t, 0, "Emberwilde Captain");
    for _ in 0..3 { hold(&mut t, 1, "Forest"); }
    let e = on(&mut t, 1, "Llanowar Elves");
    attack(&mut t, 1, &[(e, 0)]);
    assert_eq!(life(&t, 1), 37, "{}", log(&t));
}
#[test]
fn sidisi_climbs() {
    let mut t = start();
    let s = on(&mut t, 0, "Sidisi, Regent of the Mire");
    on(&mut t, 0, "Llanowar Elves");
    for n in ["Tavern Scoundrel", "Celes, Rune Knight"] { bury(&mut t, 0, n) }
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    use_it(&mut t, s, 0);
    assert_eq!((there(&t, 0, "Tavern Scoundrel"), there(&t, 0, "Celes, Rune Knight")), (1, 0), "{}", log(&t));
}
#[test]
fn vats_picks_a_toughness() {
    let mut t = start();
    let v = [on(&mut t, 1, "Shard of the Nightbringer"), on(&mut t, 1, "Llanowar Elves"), on(&mut t, 2, "Rat 1/1"), on(&mut t, 0, "Elvish Mystic")];
    cast(&mut t, 0, "V.A.T.S.", 0);
    assert_eq!(v.map(|x| t.0.idx(x).is_some()), [false, true, true, true], "{}", log(&t));
}
#[test]
fn tournaments_of_types() {
    let mut t = start();
    for n in ["Forest", "Forest", "Krenko, Mob Boss", "Sol Ring", "Solemn Simulacrum"] { on(&mut t, 1, n); }
    enters(&mut t, 0, "Cataclysmic Gearhulk");
    assert_eq!((there(&t, 1, "Forest"), t.0.bf.iter().filter(|m| m.ctrl == 1 && m.types & LAND == 0).count()), (2, 2), "lands stay: {}", log(&t));
    assert_eq!(there(&t, 0, "Cataclysmic Gearhulk"), 1);
    let mut t = start();
    let a = on(&mut t, 0, "Ajani, Nacatl Avenger");
    on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 0, "Elvish Mystic");
    for n in ["Forest", "Forest", "Krenko, Mob Boss", "Rat 1/1"] { on(&mut t, 1, n); }
    m(&mut t, a).charge = 4;
    use_it(&mut t, a, 2);
    assert_eq!((there(&t, 1, "Forest"), there(&t, 1, "Rat 1/1"), there(&t, 0, "Elvish Mystic")), (2, 0, 1));
}
#[test]
fn epiphany_counts_types() {
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Solemn Simulacrum", "Ponder"]);
    cast(&mut t, 0, "Occult Epiphany", 3);
    assert_eq!(there(&t, 0, "Spirit 1/1"), 4, "land, artifact, creature, sorcery: {}", log(&t));
}
#[test]
fn kroxa_stays_only_if_she_escaped() {
    // (brought back by a spell she comes from the graveyard as well, but she hasn't escaped)
    let mut t = start();
    let k = id(&t, "Kroxa, Titan of Death's Hunger");
    t.0.pl[0].gy.push(k);
    for _ in 0..5 { let c = id(&t, "Forest"); t.0.pl[0].gy.push(c) }
    let mut u = T(t.0.clone());
    u.0.pl[0].gy.remove(0);
    u.0.place = Some(Place::Graveyard);
    u.0.enter(k, 0, 0, 0, false, false, None);
    u.0.settle();
    assert!(!u.0.bf.iter().any(|m| m.card == k), "sacrificed");
    for n in ["Swamp", "Swamp", "Mountain", "Mountain"] { on(&mut t, 0, n); }
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    let at = t.0.pl[0].gy.iter().position(|&c| c == k).unwrap();
    assert!(t.0.legal(0, Action::Cast(From::Gy(at), 0)));
    t.0.act(0, Action::Cast(From::Gy(at), 0));
    t.0.settle();
    assert!(t.0.bf.iter().any(|m| m.card == k), "escaped");
}

// ---- the third part of the list
#[test]
fn karazikar_and_who_attacks_whom() {
    let mut t = start();
    let k = on(&mut t, 0, "Karazikar, the Eye Tyrant");
    let e = on(&mut t, 1, "Llanowar Elves");
    let f = on(&mut t, 2, "Llanowar Elves");
    attack(&mut t, 0, &[(k, 1)]);
    assert!(perm(&t, e).tapped && perm(&t, e).goaded & 1 == 1 && !perm(&t, f).tapped, "{}", log(&t));
    // an opponent attacks another one; and then its player
    let (a, b) = (hand(&t, 0), hand(&t, 2));
    attack(&mut t, 2, &[(f, 1)]);
    assert_eq!((hand(&t, 0), hand(&t, 2), life(&t, 0), life(&t, 2)), (a + 1, b + 1, 39, 39), "{}", log(&t));
    m(&mut t, f).tapped = false;
    attack(&mut t, 2, &[(f, 0)]);
    assert_eq!(hand(&t, 0), a + 1);
}
#[test]
fn nissa_pays_life_for_what_is_missing() {
    for (n, l, c) in [(7, 40, 7), (6, 38, 5), (5, 36, 3)] {
        let mut t = start();
        lands(&mut t, 0, "Forest", n);
        t.0.active = 0;
        t.0.phase = Phase::Main1;
        let f = hold(&mut t, 0, "Nissa, Ascended Animist");
        assert!(t.0.legal(0, Action::Cast(f, 0)));
        t.0.act(0, Action::Cast(f, 0));
        t.0.settle();
        let k = id(&t, "Nissa, Ascended Animist");
        assert_eq!((life(&t, 0), t.0.bf.iter().find(|m| m.card == k).unwrap().charge), (l, c), "{n} lands: {}", log(&t));
    }
    let mut t = start();
    let n = on(&mut t, 0, "Nissa, Ascended Animist");
    m(&mut t, n).charge = 6;
    t.0.active = 0;
    use_it(&mut t, n, 0);
    let h = id(&t, "Phyrexian Horror X/X");
    assert_eq!(t.0.bf.iter().find(|m| m.card == h).map(|m| (m.p, m.t)), Some((7, 7)));
}
#[test]
fn prowl_asks_who_hit() {
    let mut t = start();
    on(&mut t, 0, "Hunting Velociraptor");
    let k = on(&mut t, 0, "Llanowar Elves");
    let r = on(&mut t, 0, "Rampant Frogantua");
    let d = id(&t, "Dinosaurs on a Spaceship");
    attack(&mut t, 0, &[(k, 1), (r, 1)]);
    assert!(!t.0.prowls(0, d));
    let mut t = start();
    let v = on(&mut t, 0, "Hunting Velociraptor");
    attack(&mut t, 0, &[(v, 1)]);
    assert!(t.0.prowls(0, d) && !t.0.prowls(1, d));
    lands(&mut t, 0, "Mountain", 3);
    let f = hold(&mut t, 0, "Dinosaurs on a Spaceship");
    assert!(t.0.legal(0, Action::Cast(f, OFFERED)) && !t.0.legal(0, Action::Cast(f, 0)));
}
#[test]
fn notorious_throng() {
    let mut t = start();
    let k = on(&mut t, 0, "Faerie Rogue 1/1");
    let l = on(&mut t, 0, "Rampant Frogantua");
    attack(&mut t, 0, &[(k, 1), (l, 2)]);
    lands(&mut t, 0, "Island", 6);
    let f = hold(&mut t, 0, "Notorious Throng");
    assert!(t.0.legal(0, Action::Cast(f, 1)));
    t.0.act(0, Action::Cast(f, 1));
    t.0.settle();
    assert_eq!(there(&t, 0, "Faerie Rogue 1/1"), 1 + 4, "{}", log(&t));
    assert!(said(&t, "extra turn") || said(&t, "another turn"), "{}", log(&t));
}
#[test]
fn afterlife_takes_one_of_each() {
    let mut t = start();
    for p in 0..3 { bury(&mut t, p, "Llanowar Elves"); bury(&mut t, p, "Krenko, Mob Boss"); }
    for _ in 0..4 { bury(&mut t, 0, "Forest"); }
    cast(&mut t, 0, "Afterlife from the Loam", 0);
    assert_eq!(there(&t, 0, "Krenko, Mob Boss") + there(&t, 0, "Llanowar Elves"), 3, "{}", log(&t));
    let z = t.0.db.sub_bit("Zombie");
    assert!(t.0.bf.iter().filter(|m| m.types & CREATURE != 0 && m.ctrl == 0).all(|m| m.subs & z != 0 || z == 0));
    assert!(t.0.bf.iter().any(|m| m.owner == 2 && m.ctrl == 0));
}
#[test]
fn benthic_anomaly_adds_them_up() {
    let mut t = start();
    on(&mut t, 1, "Krenko, Mob Boss");
    on(&mut t, 1, "Llanowar Elves");
    on(&mut t, 2, "Hunting Velociraptor");
    cast(&mut t, 0, "Benthic Anomaly", 0);
    let c = t.0.bf.iter().find(|m| m.ctrl == 0 && m.copy).expect("a copy");
    assert_eq!((c.p, c.t), (6, 5), "{}", log(&t));
    let i = at(&t, c.id);
    assert_eq!(t.0.view(i).colors & 31, 0);
}
#[test]
fn necrotic_ooze_has_what_lies_there() {
    let mut t = start();
    let o = on(&mut t, 0, "Necrotic Ooze");
    m(&mut t, o).sick = false;
    assert!(t.0.lent_acts(at(&t, o)).is_empty());
    bury(&mut t, 2, "Krenko, Mob Boss");
    let l = t.0.lent_acts(at(&t, o)).len();
    assert_eq!(l, 1);
    let e = t.0.mana_available(0);
    bury(&mut t, 1, "Llanowar Elves");
    assert_eq!(t.0.mana_available(0), e + 1, "their mana, too");
    m(&mut t, o).tapped = true;
    assert_eq!(t.0.mana_available(0), e);
}
#[test]
fn neyith_draws_for_blocks_and_fights() {
    let mut t = start();
    let n = on(&mut t, 0, "Neyith of the Dire Hunt");
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 1, "Llanowar Elves"));
    let h = hand(&t, 0);
    t.0.brawl_now(a, b);
    t.0.settle();
    assert_eq!(hand(&t, 0), h + 1);
    let c = on(&mut t, 1, "Rat 1/1");
    t.0.brawl_now(c, n);
    t.0.settle();
    assert_eq!(hand(&t, 0), h + 2, "whoever started it");
}
#[test]
fn shadowgrange_archfiend() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let e = on(&mut t, 1, "Llanowar Elves");
    let b = on(&mut t, 2, "Rampant Frogantua");
    enters(&mut t, 0, "Shadowgrange Archfiend");
    assert!(t.0.idx(k).is_none() && t.0.idx(e).is_some() && t.0.idx(b).is_none(), "{}", log(&t));
    assert_eq!(life(&t, 0), 43, "the greatest of them, not all");
    // madness
    for (l, there_) in [(40, 1), (7, 0)] {
        let mut t = start();
        lands(&mut t, 0, "Swamp", 3);
        t.0.pl[0].life = l;
        hold(&mut t, 0, "Shadowgrange Archfiend");
        t.0.discard(0, 1);
        t.0.settle();
        assert_eq!((there(&t, 0, "Shadowgrange Archfiend"), life(&t, 0)), (there_, l - 8 * there_ as i32), "{}", log(&t));
    }
}
#[test]
fn elturel_survivors_count_their_lands() {
    let mut t = start();
    let s = on(&mut t, 0, "Elturel Survivors");
    lands(&mut t, 0, "Mountain", 2);
    lands(&mut t, 1, "Forest", 5);
    lands(&mut t, 2, "Forest", 3);
    assert_eq!(pt(&t, s), (0, 4));
    attack(&mut t, 0, &[(s, 1)]);
    assert_eq!((life(&t, 1), life(&t, 2), life(&t, 3)), (35, 37, 40), "each copy by its own defender: {}", log(&t));
}
#[test]
fn larcenist_makes_treasures() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let r = on(&mut t, 2, "Sol Ring");
    let g = on(&mut t, 0, "Llanowar Elves");
    let l = enters(&mut t, 0, "Kitesail Larcenist");
    assert!(perm(&t, k).types & CREATURE == 0 && perm(&t, k).gilded && perm(&t, r).gilded && !perm(&t, g).gilded, "{}", log(&t));
    let i = at(&t, l);
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert!(perm(&t, k).types & CREATURE != 0 && !perm(&t, k).gilded);
}
#[test]
fn guff_rewrites() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let s = on(&mut t, 2, "Sol Ring");
    for p in 1..3 { stock(&mut t, p, &["Forest"; 30]); }
    cast(&mut t, 0, "Guff Rewrites History", 0);
    // (the only nonland card there is what was shuffled in)
    assert!(t.0.idx(k).is_none() && t.0.idx(s).is_none());
    assert_eq!((there(&t, 1, "Krenko, Mob Boss"), there(&t, 2, "Sol Ring")), (1, 1), "{}", log(&t));
}
#[test]
fn prisoners_one_of_three() {
    let mut t = start();
    stock(&mut t, 1, &["Forest", "Krenko, Mob Boss", "Llanowar Elves", "Island"]);
    for p in 2..4 { t.0.pl[p].library.truncate(0) }
    lands(&mut t, 0, "Mountain", 4);
    cast(&mut t, 0, "You Find Some Prisoners", 2);
    let l = &t.0.pl[0].exile;
    assert_eq!(l.len(), 1, "{}", log(&t));
    assert!(l[0].any && l[0].until > t.0.turn);
}
#[test]
fn collective_voyage_is_for_all() {
    let mut t = start();
    lands(&mut t, 0, "Forest", 3);
    for p in 0..4 { stock(&mut t, p, &["Forest", "Island", "Swamp", "Ponder"]); }
    let f = hold(&mut t, 0, "Collective Voyage");
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    let n = |t: &T, p: u8| t.0.bf.iter().filter(|m| m.ctrl == p && m.types & LAND != 0).count();
    assert_eq!((n(&t, 0), n(&t, 1), n(&t, 3)), (5, 2, 2), "{}", log(&t));
}
#[test]
fn sokrates_prevents_and_all_draw() {
    let mut t = start();
    let s = on(&mut t, 0, "Sokrates, Athenian Teacher");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    assert!(perm(&t, s).kw & HEXPROOF != 0);
    m(&mut t, s).tapped = true;
    let g = id(&t, "Gift of Sokrates");
    m(&mut t, k).given = Some(Box::new(vec![(g, false)]));
    let (a, b) = (hand(&t, 0), hand(&t, 1));
    attack(&mut t, 1, &[(k, 0)]);
    assert_eq!((life(&t, 0), hand(&t, 0), hand(&t, 1)), (40, a + 1, b + 1), "{}", log(&t));
}
#[test]
fn phyrexian_censor_allows_one() {
    let mut t = start();
    on(&mut t, 1, "Phyrexian Censor");
    lands(&mut t, 0, "Island", 6);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    let f = hold(&mut t, 0, "Ponder");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    t.0.pl[0].hand.clear();
    let f = hold(&mut t, 0, "Ponder");
    assert!(!t.0.legal(0, Action::Cast(f, 0)));
    let f = hold(&mut t, 0, "Phyrexian Censor");
    lands(&mut t, 0, "Plains", 3);
    assert!(t.0.legal(0, Action::Cast(f, 0)), "a Phyrexian spell");
    let (e, c) = (enters(&mut t, 2, "Llanowar Elves"), enters(&mut t, 2, "Phyrexian Censor"));
    assert!(perm(&t, e).tapped && !perm(&t, c).tapped);
}
#[test]
fn breeches_plunders_who_was_hit() {
    let mut t = start();
    let b = on(&mut t, 0, "Breeches, Brazen Plunderer");
    let k = on(&mut t, 0, "Kitesail Larcenist");
    let e = on(&mut t, 0, "Llanowar Elves");
    attack(&mut t, 0, &[(b, 1), (k, 2), (e, 3)]);
    let of: Vec<u8> = t.0.pl[0].exile.iter().map(|x| x.owner).collect();
    assert_eq!(of, [1, 2], "{}", log(&t));
}
#[test]
fn faerie_artisans_keep_one() {
    let mut t = start();
    on(&mut t, 0, "Faerie Artisans");
    enters(&mut t, 1, "Llanowar Elves");
    let e = t.0.bf.iter().find(|m| m.ctrl == 0 && m.copy).unwrap();
    assert!(e.types & ARTIFACT != 0 && e.types & CREATURE != 0);
    enters(&mut t, 1, "Rat 1/1");
    assert_eq!(there(&t, 0, "Llanowar Elves"), 1, "a token isn't copied");
    enters(&mut t, 2, "Krenko, Mob Boss");
    assert_eq!((there(&t, 0, "Llanowar Elves"), there(&t, 0, "Krenko, Mob Boss")), (0, 1), "{}", log(&t));
}
#[test]
fn theater_of_horrors_waits_for_blood() {
    let mut t = start();
    let h = on(&mut t, 0, "Theater of Horrors");
    lands(&mut t, 0, "Forest", 3);
    stock(&mut t, 0, &["Llanowar Elves", "Ponder"]);
    upkeep(&mut t, 0);
    assert_eq!(t.0.pl[0].exile.len(), 1, "{}", log(&t));
    t.0.phase = Phase::Main1;
    let a = Action::Cast(From::Exile(0), 0);
    assert!(!t.0.legal(0, a.clone()));
    t.0.lose_life(2, 1);
    assert!(t.0.legal(0, a.clone()));
    t.0.active = 1;
    assert!(!t.0.legal(0, a.clone()), "only in its player's turn");
    t.0.active = 0;
    let i = at(&t, h);
    t.0.leave(i, How::Destroy);
    assert!(!t.0.legal(0, a));
}
#[test]
fn flameshape_needs_a_wizard() {
    let mut t = start();
    lands(&mut t, 0, "Forest", 3);
    stock(&mut t, 0, &["Llanowar Elves", "Llanowar Elves", "Ponder"]);
    cast(&mut t, 0, "Gandalf, Goblins' Bane", HALF);
    assert_eq!(t.0.pl[0].exile.len(), 3, "two cards and Gandalf: {}", log(&t));
    let k = t.0.pl[0].exile.iter().position(|e| e.card == id(&t, "Llanowar Elves")).unwrap();
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    assert!(!t.0.legal(0, Action::Cast(From::Exile(k), 0)));
    on(&mut t, 0, "Tam, Mindful First-Year");
    assert!(t.0.legal(0, Action::Cast(From::Exile(k), 0)));
}
#[test]
fn captain_howler_pumps_for_cards() {
    let mut t = start();
    let h = on(&mut t, 0, "Captain Howler, Sea Scourge");
    for _ in 0..3 { hold(&mut t, 0, "Forest"); }
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.discard(0, 2);
    t.0.settle();
    assert_eq!(pt(&t, h), (9, 4), "{}", log(&t));
    let n = hand(&t, 0);
    attack(&mut t, 0, &[(h, 1)]);
    assert_eq!(hand(&t, 0), n + 1);
}
#[test]
fn kaito_is_a_ninja_in_his_turn() {
    let mut t = start();
    let k = on(&mut t, 0, "Kaito, Bane of Nightmares");
    m(&mut t, k).charge = 4;
    t.0.active = 0;
    t.0.refresh();
    assert!(perm(&t, k).types & CREATURE != 0 && pt(&t, k) == (3, 4) && has(&t, k, HEXPROOF));
    use_it(&mut t, k, 0);
    assert_eq!(pt(&t, k), (4, 5), "the emblem");
    t.0.active = 1;
    t.0.refresh();
    assert!(perm(&t, k).types & CREATURE == 0 && !has(&t, k, HEXPROOF));
}
#[test]
fn instill_energy_attacks_at_once() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    let a = aura(&mut t, 0, "Instill Energy", e);
    m(&mut t, e).sick = true;
    t.0.active = 0;
    assert_eq!((perm(&t, a).attached, t.0.can_attack(perm(&t, e)), has(&t, e, HASTE)), (e, true, false));
    assert_eq!(t.0.mana_available(0), 0, "but it isn't ready for {{T}}");
    m(&mut t, e).tapped = true;
    use_it(&mut t, a, 0);
    assert!(!perm(&t, e).tapped && !usable(&mut t, a, 0));
}
#[test]
fn arvinox_casts_what_he_took() {
    let mut t = start();
    let a = on(&mut t, 0, "Mind Flayer, the Shadow");
    assert!(perm(&t, a).types & CREATURE == 0);
    stock(&mut t, 1, &["Forest", "Krenko, Mob Boss"]);
    stock(&mut t, 2, &["Ponder", "Island"]);
    stock(&mut t, 3, &["Ponder"]);
    end(&mut t, 0);
    let l: Vec<CardId> = t.0.pl[0].exile.iter().map(|e| e.card).collect();
    assert_eq!(l, [id(&t, "Krenko, Mob Boss")], "only the permanent spell, from the bottom: {}", log(&t));
    lands(&mut t, 0, "Forest", 4);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)), "with mana of any colour");
}
#[test]
fn cloudsteel_kirin_keeps_its_player() {
    let mut t = start();
    let (k, e) = (on(&mut t, 0, "Cloudsteel Kirin"), on(&mut t, 0, "Llanowar Elves"));
    put_on(&mut t, k, e);
    assert!(perm(&t, k).types & CREATURE == 0 && has(&t, e, FLYING));
    t.0.lose_life(0, 50);
    t.0.settle();
    assert!(t.0.pl[0].alive);
    put_on(&mut t, k, 0);
    t.0.settle();
    assert!(!t.0.pl[0].alive);
}
#[test]
fn mirror_shield_kills_deathtouch() {
    for (n, dies) in [("Radioactive Spider", true), ("Llanowar Elves", false)] {
        let mut t = start();
        let (s, k) = (on(&mut t, 0, "Mirror Shield"), on(&mut t, 0, "Krenko, Mob Boss"));
        put_on(&mut t, s, k);
        let r = on(&mut t, 1, n);
        let v = t.0.view(at(&t, r));
        t.0.emit_n(Ev::Blocked, v, 1, k as i32);
        t.0.settle();
        assert_eq!(t.0.idx(r).is_none(), dies, "{}", log(&t));
        let v = t.0.view(at(&t, k));
        t.0.emit_n(Ev::Blocked, v, 0, 0);
        assert!(t.0.idx(k).is_some());
    }
}
#[test]
fn clackbridge_troll_and_the_goats() {
    let mut t = start();
    let k = enters(&mut t, 0, "Clackbridge Troll");
    let goats: usize = (1..4).map(|p| there(&t, p, "Goat 0/1")).sum();
    assert_eq!(goats, 3);
    let h = hand(&t, 0);
    combat(&mut t, 0);
    if perm(&t, k).tapped { assert_eq!((life(&t, 0), hand(&t, 0), (1..4).map(|p| there(&t, p, "Goat 0/1")).sum::<usize>()), (43, h + 1, 2), "{}", log(&t)) } else { assert_eq!((life(&t, 0), hand(&t, 0)), (40, h)) }
}
#[test]
fn dinosaurs_arrive_one_by_one() {
    let mut t = start();
    let d = id(&t, "Dinosaurs on a Spaceship");
    t.0.pl[0].suspended.push((d, 2));
    t.0.active = 0;
    t.0.travel_now();
    assert_eq!((there(&t, 0, "Dinosaur 2/2 flying haste"), there(&t, 0, "Dinosaurs on a Spaceship")), (1, 0));
    t.0.travel_now();
    assert_eq!((there(&t, 0, "Dinosaur 2/2 flying haste"), there(&t, 0, "Dinosaurs on a Spaceship")), (2, 1), "{}", log(&t));
}
#[test]
fn tam_hides_them_from_their_colours() {
    let mut t = start();
    let (a, g) = (on(&mut t, 0, "Tam, Mindful First-Year"), on(&mut t, 0, "Llanowar Elves"));
    let ok = |t: &T, x: u32, k: u8| t.0.targetable_by(at(t, x), 1, Some((k, INSTANT)), true);
    assert!(!ok(&t, g, 16) && ok(&t, g, 8) && ok(&t, a, 16) && ok(&t, g, 0));
    m(&mut t, a).sick = false;
    use_it(&mut t, a, 0);
    assert!(!ok(&t, g, 8) || !ok(&t, a, 8), "all colours: {}", log(&t));
}
#[test]
fn spider_heroes_only() {
    let mut t = start();
    let s = on(&mut t, 0, "Radioactive Spider");
    lands(&mut t, 0, "Forest", 2);
    stock(&mut t, 0, &["Radioactive Spider", "Superior Spider-Man", "Celes, Rune Knight"]);
    use_it(&mut t, s, 0);
    assert_eq!((in_hand(&t, 0, "Superior Spider-Man"), in_hand(&t, 0, "Radioactive Spider")), (1, 0), "{}", log(&t));
}
#[test]
fn frogantua_and_lotus() {
    let mut t = start();
    let r = on(&mut t, 0, "Rampant Frogantua");
    stock(&mut t, 0, &["Forest", "Ponder", "Island", "Swamp"]);
    attack(&mut t, 0, &[(r, 1)]);
    assert_eq!((there(&t, 0, "Forest"), there(&t, 0, "Island"), there(&t, 0, "Swamp")), (1, 1, 0), "{}", log(&t));
    t.0.pl[3].alive = false;
    t.0.refresh();
    assert_eq!(pt(&t, r), (13, 13));
    let l = on(&mut t, 0, "Radiant Lotus");
    let s = [on(&mut t, 0, "Sol Ring"), on(&mut t, 0, "Skullclamp")];
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.act(0, Action::Ability(l, 0, 2));
    assert!(s.iter().all(|&x| t.0.idx(x).is_none()));
    assert_eq!(t.0.pl[0].pool.iter().sum::<i32>(), 6, "{}", log(&t));
}
#[test]
fn omnath_reveals_and_keeps() {
    let mut t = start();
    on(&mut t, 0, "Omnath, Locus of All");
    stock(&mut t, 0, &["Omnath, Locus of All", "Ponder"]);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    let v = t.0.card_view(id(&t, "Forest"), 0);
    t.0.emit(Ev::Main, v, 0);
    t.0.settle();
    assert_eq!((in_hand(&t, 0, "Omnath, Locus of All"), t.0.pl[0].pool.iter().sum::<i32>()), (1, 3), "{}", log(&t));
    t.0.emit(Ev::Main, v, 0);
    t.0.settle();
    assert_eq!((in_hand(&t, 0, "Ponder"), t.0.pl[0].pool.iter().sum::<i32>()), (1, 3), "one symbol is too few");
    let was = t.0.pl[0].pool;
    assert_eq!(t.0.pool_kept(0, was)[2], 3);
}
#[test]
fn lost_and_damned_from_elsewhere() {
    let mut t = start();
    on(&mut t, 0, "The Lost and the Damned");
    lands(&mut t, 0, "Island", 1);
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(there(&t, 0, "Spawn 3/3"), 0);
    enters(&mut t, 0, "Forest");
    assert_eq!(there(&t, 0, "Spawn 3/3"), 0);
    t.0.place = Some(Place::Graveyard);
    enters(&mut t, 0, "Forest");
    assert_eq!(there(&t, 0, "Spawn 3/3"), 1, "{}", log(&t));
}
#[test]
fn decayed_ones_and_the_curse() {
    let mut t = start();
    bury(&mut t, 0, "Rot-Curse Rakshasa");
    let (k, e) = (on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 2, "Rampant Frogantua"));
    lands(&mut t, 0, "Swamp", 4);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    for a in t.0.actions(0, false) { if format!("{a:?}").contains("Gy") || format!("{a:?}").contains("Grave") { t.0.act(0, a); break } }
    t.0.settle();
    assert_eq!(gone(&t, 0, "Rot-Curse Rakshasa"), 1, "{}", log(&t));
    let d = Counted("decayed");
    assert_eq!((t.0.kind_on(perm(&t, k), d), t.0.kind_on(perm(&t, e), d)), (1, 1), "{}", log(&t));
}
#[test]
fn serras_wings_make_a_legend() {
    let mut t = start();
    let (e, f) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Llanowar Elves"));
    let a = aura(&mut t, 0, "On Serra's Wings", e);
    assert!(t.0.view(at(&t, e)).legendary && !t.0.view(at(&t, f)).legendary);
    t.0.settle();
    assert_eq!(there(&t, 0, "Llanowar Elves"), 2);
    aura(&mut t, 0, "On Serra's Wings", f);
    t.0.settle();
    assert_eq!(there(&t, 0, "Llanowar Elves"), 1, "two legends of one name; and the Auras are legendary, too: {}", log(&t));
    let _ = a;
}
#[test]
fn ruxa_and_the_plain_ones() {
    let mut t = start();
    on(&mut t, 0, "Ruxa, Patient Professor");
    let (r, e) = (on(&mut t, 0, "Rat 1/1"), on(&mut t, 0, "Llanowar Elves"));
    assert_eq!((pt(&t, r), pt(&t, e)), ((2, 2), (1, 1)));
    let v = on(&mut t, 0, "Faerie Rogue 1/1");
    assert_eq!(pt(&t, v), (1, 1), "a keyword is an ability");
}
#[test]
fn monastery_siege_taxes() {
    for x in [1, 2] {
        let mut t = start();
        let (s, k) = (on(&mut t, 0, "Monastery Siege"), on(&mut t, 0, "Krenko, Mob Boss"));
        m(&mut t, s).x = x;
        lands(&mut t, 1, "Mountain", 2);
        t.0.active = 1;
        t.0.phase = Phase::Main1;
        t.0.by_spell = true;
        assert_eq!(t.0.targetable_by(at(&t, k), 1, Some((8, INSTANT)), true), true);
        let i = at(&t, k);
        t.0.touch_now(i, 1);
        let tapped = t.0.bf.iter().filter(|m| m.ctrl == 1 && m.tapped).count();
        assert_eq!(tapped, if x == 2 { 2 } else { 0 }, "mode {x}");
    }
}
#[test]
fn bodies_from_graveyards() {
    let mut t = start();
    bury(&mut t, 2, "Krenko, Mob Boss");
    let b = enters(&mut t, 0, "Body Double");
    assert_eq!((perm(&t, b).card, in_gy(&t, 2, "Krenko, Mob Boss")), (id(&t, "Krenko, Mob Boss"), 1), "{}", log(&t));
    kill(&mut t, b);
    assert_eq!(in_gy(&t, 0, "Body Double"), 1);
    let s = enters(&mut t, 0, "Superior Spider-Man");
    assert_eq!((perm(&t, s).card, pt(&t, s), in_gy(&t, 2, "Krenko, Mob Boss"), gone(&t, 2, "Krenko, Mob Boss")), (id(&t, "Krenko, Mob Boss"), (4, 4), 0, 1), "{}", log(&t));
    // his own name: no legend rule with a real Krenko
    on(&mut t, 0, "Krenko, Mob Boss");
    t.0.settle();
    assert_eq!(there(&t, 0, "Krenko, Mob Boss"), 2);
    let e = enters(&mut t, 1, "Body Double");
    assert!(t.0.idx(e).is_some() || in_gy(&t, 1, "Body Double") == 1);
}
#[test]
fn tyvar_grows_who_makes_mana() {
    let mut t = start();
    on(&mut t, 0, "Tyvar the Bellicose");
    let e = on(&mut t, 0, "Llanowar Elves");
    m(&mut t, e).sick = false;
    t.0.active = 0;
    cast(&mut t, 0, "Rat King, Verminister", 0);
    let mut t = start();
    on(&mut t, 0, "Tyvar the Bellicose");
    let e = on(&mut t, 0, "Llanowar Elves");
    attack(&mut t, 0, &[(e, 1)]);
    assert!(has(&t, e, DEATHTOUCH));
    m(&mut t, e).tapped = false;
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.pay(0, &Cost { c: [0, 0, 0, 0, 1], ..Cost::default() }, None, 0);
    t.0.settle();
    assert_eq!(perm(&t, e).counters, 1, "{}", log(&t));
}
#[test]
fn chaos_defiler_hits_one() {
    let mut t = start();
    let of: Vec<u32> = (1..4).map(|p| on(&mut t, p, "Sol Ring")).collect();
    let d = enters(&mut t, 0, "Chaos Defiler");
    assert_eq!(of.iter().filter(|&&x| t.0.idx(x).is_none()).count(), 1, "{}", log(&t));
    kill(&mut t, d);
    assert_eq!(of.iter().filter(|&&x| t.0.idx(x).is_none()).count(), 2);
}
#[test]
fn hatchery_slivers() {
    let mut t = start();
    on(&mut t, 0, "Hatchery Sliver");
    lands(&mut t, 0, "Forest", 8);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    let f = hold(&mut t, 0, "Hatchery Sliver");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!(there(&t, 0, "Hatchery Sliver"), 1 + 4, "eight mana for four: {}", log(&t));
}
#[test]
fn earthshape_by_the_land() {
    let mut t = start();
    lands(&mut t, 0, "Plains", 1);
    let (e, k, r) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Krenko, Mob Boss"), on(&mut t, 0, "Clackbridge Troll"));
    cast(&mut t, 0, "Earthshape", 0);
    assert!(has(&t, e, HEXPROOF) && has(&t, k, INDESTRUCTIBLE) && !has(&t, r, INDESTRUCTIBLE), "{}", log(&t));
}
#[test]
fn stasis_coffin_protects() {
    let mut t = start();
    let s = on(&mut t, 0, "The Stasis Coffin");
    lands(&mut t, 0, "Forest", 2);
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    use_it(&mut t, s, 0);
    assert_eq!(gone(&t, 0, "The Stasis Coffin"), 1);
    attack(&mut t, 1, &[(k, 0)]);
    assert_eq!(life(&t, 0), 40, "{}", log(&t));
}
#[test]
fn crystalline_giant_has_each_once() {
    let mut t = start();
    let g = on(&mut t, 0, "Crystalline Giant");
    for _ in 0..12 { combat(&mut t, 0) }
    assert!(has(&t, g, FLYING) && has(&t, g, FIRST) && has(&t, g, DEATHTOUCH) && has(&t, g, HEXPROOF) && has(&t, g, LIFELINK) && has(&t, g, MENACE) && has(&t, g, REACH) && has(&t, g, TRAMPLE) && has(&t, g, VIGILANCE));
    assert_eq!(perm(&t, g).counters, 1);
}
#[test]
fn disorienting_choice() {
    let mut t = start();
    let (a, b) = (on(&mut t, 1, "Doubling Season"), on(&mut t, 2, "Lightning Greaves"));
    stock(&mut t, 0, &["Forest", "Island", "Swamp", "Ponder"]);
    cast(&mut t, 0, "Disorienting Choice", 0);
    let left = [a, b].iter().filter(|&&x| t.0.idx(x).is_some()).count();
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0 && m.tapped).count(), left, "{}", log(&t));
}
#[test]
fn chandra_plays_red_ones() {
    let mut t = start();
    let c = on(&mut t, 0, "Chandra, Dressed to Kill");
    m(&mut t, c).charge = 7;
    stock(&mut t, 0, &["Forest", "Lightning Bolt", "Ponder", "Lightning Bolt", "Island", "Swamp"]);
    t.0.active = 0;
    use_it(&mut t, c, 2);
    assert_eq!(t.0.pl[0].exile.len(), 2, "{}", log(&t));
    lands(&mut t, 0, "Mountain", 3);
    let all = |t: &T| (0..4).map(|p| life(t, p)).sum::<i32>();
    let was = all(&t);
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert!(all(&t) <= was - 3, "{}", log(&t));
}
#[test]
fn kimahri_learns() {
    let mut t = start();
    let k = on(&mut t, 0, "Kimahri, Valiant Guardian");
    let e = on(&mut t, 1, "Clackbridge Troll");
    combat(&mut t, 0);
    let c = perm(&t, k);
    assert_eq!((c.card, c.counters, pt(&t, k)), (id(&t, "Clackbridge Troll"), 1, (9, 9)), "{}", log(&t));
    assert!(has(&t, k, VIGILANCE) && perm(&t, e).tapped);
    combat(&mut t, 0);
    assert_eq!(perm(&t, k).counters, 2, "he keeps the ability");
}
#[test]
fn jhoira_and_the_doctor() {
    let mut t = start();
    let j = on(&mut t, 0, "Jhoira of the Ghitu");
    lands(&mut t, 0, "Island", 2);
    hold(&mut t, 0, "Forest");
    hold(&mut t, 0, "Shadowgrange Archfiend");
    use_it(&mut t, j, 0);
    let a = id(&t, "Shadowgrange Archfiend");
    assert_eq!(t.0.pl[0].suspended, [(a, 4)]);
    let d = on(&mut t, 0, "The Tenth Doctor");
    lands(&mut t, 0, "Mountain", 7);
    use_it(&mut t, d, 0);
    assert_eq!(t.0.pl[0].suspended, [(a, 1)], "{}", log(&t));
    stock(&mut t, 0, &["Forest", "Krenko, Mob Boss", "Ponder"]);
    attack(&mut t, 0, &[(d, 1)]);
    assert_eq!(t.0.pl[0].suspended, [(a, 1), (id(&t, "Krenko, Mob Boss"), 3)]);
}
#[test]
fn mirror_mage_kicked() {
    let mut t = start();
    cast(&mut t, 0, "Jace, Mirror Mage", 1);
    let j = id(&t, "Jace, Mirror Mage");
    let mut l: Vec<i32> = t.0.bf.iter().filter(|m| m.card == j).map(|m| m.charge).collect();
    l.sort();
    assert_eq!(l, [1, 4], "{}", log(&t));
    let x = t.0.bf.iter().find(|m| m.card == j && m.charge == 4).unwrap().id;
    stock(&mut t, 0, &["Ponder"]);
    use_it(&mut t, x, 1);
    assert_eq!(perm(&t, x).charge, 3);
}
#[test]
fn dreadhorde_for_life() {
    let mut t = start();
    bury(&mut t, 1, "Krenko, Mob Boss");
    bury(&mut t, 2, "Llanowar Elves");
    bury(&mut t, 0, "Ponder");
    cast(&mut t, 0, "Command the Dreadhorde", 0);
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), there(&t, 0, "Llanowar Elves"), life(&t, 0)), (1, 1, 35), "{}", log(&t));
}
#[test]
fn ochre_jelly_splits() {
    for (n, half) in [(1, 0), (5, 2)] {
        let mut t = start();
        let c = id(&t, "Ochre Jelly");
        let j = t.0.enter(c, 0, 0, n, false, false, None);
        t.0.settle();
        kill(&mut t, j);
        assert_eq!(there(&t, 0, "Ochre Jelly"), 0);
        end(&mut t, 0);
        assert_eq!(t.0.bf.iter().find(|m| m.card == c).map_or(0, |m| m.counters), half, "{}", log(&t));
    }
}
#[test]
fn solstice_by_mountains() {
    for (n, free) in [(4, 0), (5, 1)] {
        let mut t = start();
        lands(&mut t, 0, "Mountain", n);
        stock(&mut t, 0, &["Forest", "Krenko, Mob Boss"]);
        cast(&mut t, 0, "Solstice Revelations", 0);
        assert_eq!((there(&t, 0, "Krenko, Mob Boss"), in_hand(&t, 0, "Krenko, Mob Boss")), (free, 1 - free), "{}", log(&t));
    }
}
#[test]
fn armory_automaton_takes_them_all() {
    let mut t = start();
    let g = [on(&mut t, 0, "Skullclamp"), on(&mut t, 1, "Lightning Greaves")];
    let a = enters(&mut t, 0, "Armory Automaton");
    assert!(g.iter().all(|&x| perm(&t, x).attached == a), "{}", log(&t));
}
#[test]
fn protean_hydra_grows_heads() {
    let mut t = start();
    let c = id(&t, "Protean Hydra");
    let h = t.0.enter(c, 0, 0, 5, false, false, None);
    t.0.settle();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let v = t.0.view(at(&t, k));
    let i = at(&t, h);
    t.0.dmg_perm(i, 2, &v);
    t.0.settle();
    assert_eq!(perm(&t, h).counters, 3, "{}", log(&t));
    end(&mut t, 0);
    assert_eq!(perm(&t, h).counters, 7);
}
#[test]
fn unexplained_absence_cloaks() {
    let mut t = start();
    let (k, s) = (on(&mut t, 1, "Clackbridge Troll"), on(&mut t, 2, "Rampant Frogantua"));
    cast(&mut t, 0, "Unexplained Absence", 0);
    assert!(t.0.idx(k).is_none() && t.0.idx(s).is_none(), "{}", log(&t));
    assert_eq!((there(&t, 1, "Cloaked 2/2"), there(&t, 2, "Cloaked 2/2"), there(&t, 0, "Cloaked 2/2")), (1, 1, 0), "{}", log(&t));
}
#[test]
fn negotiations_give_three() {
    let mut t = start();
    let (h, g) = (hand(&t, 0), t.0.pl[0].gy.len());
    cast(&mut t, 0, "Hostile Negotiations", 0);
    assert_eq!((hand(&t, 0), t.0.pl[0].gy.len(), life(&t, 0)), (h + 3, g + 4, 37), "{}", log(&t));
}
#[test]
fn sawhorn_doubles_for_one() {
    let mut t = start();
    let s = on(&mut t, 0, "Sawhorn Nemesis");
    m(&mut t, s).mark = Some(2);
    let k = on(&mut t, 0, "Llanowar Elves");
    let e = on(&mut t, 1, "Rat 1/1");
    attack(&mut t, 0, &[(k, 2)]);
    assert_eq!(life(&t, 2), 38, "{}", log(&t));
    attack(&mut t, 1, &[(e, 3)]);
    assert_eq!(life(&t, 3), 39);
}
#[test]
fn mythos_of_snapdax_and_its_colours() {
    for (land, mine) in [("Plains", false), ("Mountain", true)] {
        let mut t = start();
        let (a, b) = (on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 1, "Llanowar Elves"));
        lands(&mut t, 0, "Plains", 2);
        lands(&mut t, 0, land, 1);
        lands(&mut t, 0, if mine { "Swamp" } else { "Plains" }, 1);
        let f = hold(&mut t, 0, "Mythos of Snapdax");
        t.0.active = 0;
        t.0.phase = Phase::Main1;
        t.0.act(0, Action::Cast(f, 0));
        t.0.settle();
        assert_eq!((t.0.idx(a).is_some(), t.0.idx(b).is_some()), (!mine, mine), "{}", log(&t));
    }
}
#[test]
fn invoke_calamity_two_for_six() {
    let mut t = start();
    bury(&mut t, 0, "Lightning Bolt");
    bury(&mut t, 0, "Disorienting Choice");
    bury(&mut t, 0, "Mythos of Snapdax");
    cast(&mut t, 0, "Invoke Calamity", 0);
    let n = gone(&t, 0, "Lightning Bolt") + gone(&t, 0, "Disorienting Choice") + gone(&t, 0, "Mythos of Snapdax");
    assert!(n >= 1 && gone(&t, 0, "Disorienting Choice") + gone(&t, 0, "Mythos of Snapdax") <= 1, "{}", log(&t));
    assert_eq!(gone(&t, 0, "Invoke Calamity"), 1);
}
#[test]
fn flash_only_for_its_price() {
    let mut t = start();
    lands(&mut t, 0, "Forest", 6);
    on(&mut t, 0, "Llanowar Elves");
    let f = hold(&mut t, 0, "Saproling Symbiosis");
    t.0.active = 1;
    let of: Vec<Action> = t.0.actions(0, true).into_iter().filter(|a| matches!(a, Action::Cast(x, _) if *x == f)).collect();
    assert_eq!(of, [Action::Cast(f, 1)]);
}
#[test]
fn chain_lightning_goes_back() {
    let mut t = start();
    lands(&mut t, 1, "Mountain", 4);
    for p in 2..4 { t.0.pl[p].alive = false }
    cast(&mut t, 0, "Chain Lightning", 0);
    // (two copies for each side can't be: the caster has no mana left)
    assert_eq!((life(&t, 0), life(&t, 1)), (37, 37), "{}", log(&t));
    let mut t = start();
    for p in 2..4 { t.0.pl[p].alive = false }
    cast(&mut t, 0, "Chain Lightning", 0);
    assert_eq!((life(&t, 0), life(&t, 1)), (40, 37), "nobody can pay");
}
#[test]
fn finale_of_promise() {
    for (x, hits) in [(2, 1), (10, 3)] {
        let mut t = start();
        bury(&mut t, 0, "Lightning Bolt");
        bury(&mut t, 0, "Ponder");
        bury(&mut t, 0, "Guff Rewrites History");
        cast(&mut t, 0, "Finale of Promise", x);
        let lost: i32 = (1..4).map(|p| 40 - life(&t, p)).sum();
        assert_eq!((lost, gone(&t, 0, "Lightning Bolt") + gone(&t, 0, "Guff Rewrites History"), gone(&t, 0, "Ponder")), (3 * hits, 1, 1), "{}", log(&t));
        assert_eq!(t.0.pl[0].hand.len(), hits as usize);
    }
}
#[test]
fn goldberry_carries_counters() {
    let mut t = start();
    let (g, h, k) = (on(&mut t, 0, "Goldberry, River-Daughter"), on(&mut t, 0, "Protean Hydra"), on(&mut t, 0, "Krenko, Mob Boss"));
    m(&mut t, h).counters = 5;
    m(&mut t, h).shields = 1;
    t.0.active = 0;
    use_it(&mut t, g, 0);
    assert_eq!((perm(&t, g).counters, perm(&t, g).shields, perm(&t, h).counters), (1, 1, 4), "{}", log(&t));
    let n = hand(&t, 0);
    m(&mut t, g).tapped = false;
    lands(&mut t, 0, "Island", 1);
    use_it(&mut t, g, 1);
    assert_eq!((perm(&t, g).counters, perm(&t, g).shields, hand(&t, 0)), (0, 0, n + 1), "{}", log(&t));
    assert!(perm(&t, k).counters + perm(&t, h).counters >= 5);
}
#[test]
fn flash_photography_of_ones_own() {
    let mut t = start();
    on(&mut t, 0, "Rat 1/1");
    on(&mut t, 1, "Clackbridge Troll");
    lands(&mut t, 0, "Island", 4);
    t.0.active = 1;
    let f = hold(&mut t, 0, "Flash Photography");
    let of: Vec<Action> = t.0.actions(0, true).into_iter().filter(|a| matches!(a, Action::Cast(x, _) if *x == f)).collect();
    assert_eq!(of, [Action::Cast(f, 1)]);
    t.0.act(0, Action::Cast(f, 1));
    t.0.settle();
    assert_eq!(there(&t, 0, "Clackbridge Troll"), 0, "{}", log(&t));
    cast(&mut t, 0, "Flash Photography", 0);
    assert_eq!(there(&t, 0, "Clackbridge Troll"), 1, "{} {:?}", log(&t), t.0.bf.iter().map(|m| (m.ctrl, &t.0.db.cards[m.card as usize].name)).collect::<Vec<_>>());
}
#[test]
fn waves_and_visions() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    on(&mut t, 0, "Skullclamp");
    lands(&mut t, 0, "Island", 2);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    let f = hold(&mut t, 0, "Crashing Wave");
    // (the artifact pays for X)
    assert!(t.0.legal(0, Action::Cast(f, 1)) && !t.0.legal(0, Action::Cast(f, 2)));
    t.0.act(0, Action::Cast(f, 1));
    t.0.settle();
    assert_eq!((perm(&t, k).tapped, perm(&t, k).stun), (true, 3), "{}", log(&t));
    bury(&mut t, 1, "Krenko, Mob Boss");
    bury(&mut t, 2, "Llanowar Elves");
    cast(&mut t, 0, "Foggy Swamp Visions", 2);
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), there(&t, 0, "Llanowar Elves")), (1, 1), "{}", log(&t));
    end(&mut t, 0);
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), there(&t, 0, "Llanowar Elves")), (0, 0));
}
#[test]
fn gaeas_blessing_brings_it_all_back() {
    let mut t = start();
    bury(&mut t, 0, "Ponder");
    stock(&mut t, 0, &["Forest", "Gaea's Blessing", "Island", "Swamp"]);
    t.0.mill_now(0, 2);
    t.0.settle();
    assert_eq!((t.0.pl[0].gy.len(), t.0.pl[0].library.len()), (0, 5), "{}", log(&t));
    // not from hand
    hold(&mut t, 0, "Gaea's Blessing");
    t.0.discard(0, 1);
    t.0.settle();
    assert_eq!(in_gy(&t, 0, "Gaea's Blessing"), 1);
}
#[test]
fn pramikon_shows_the_way() {
    for (x, to) in [(1, 1), (2, 3)] {
        let mut t = start();
        let p = on(&mut t, 2, "Pramikon, Sky Rampart");
        m(&mut t, p).x = x;
        let e = on(&mut t, 0, "Llanowar Elves");
        m(&mut t, e).sick = false;
        t.0.active = 0;
        assert_eq!(t.0.attack_targets(perm(&t, e)), [to]);
        t.0.pl[to as usize].alive = false;
        assert_eq!(t.0.attack_targets(perm(&t, e)), [2]);
    }
}
#[test]
fn quandrix_command() {
    let mut t = start();
    let (k, e) = (on(&mut t, 1, "Clackbridge Troll"), on(&mut t, 0, "Llanowar Elves"));
    cast(&mut t, 0, "Quandrix Command", 1);
    assert_eq!((t.0.idx(k), perm(&t, e).counters), (None, 2), "{}", log(&t));
    assert!(!can(&mut t, 0, "Quandrix Command", 4), "no spell to counter");
}
#[test]
fn solstice_burns_for_nothing() {
    let mut t = start();
    lands(&mut t, 0, "Mountain", 2);
    stock(&mut t, 0, &["Forest", "Lightning Bolt"]);
    cast(&mut t, 0, "Solstice Revelations", 0);
    assert_eq!((in_gy(&t, 0, "Lightning Bolt"), in_hand(&t, 0, "Lightning Bolt")), (1, 0), "{}", log(&t));
}
#[test]
fn watery_grasp_takes_it_along() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let a = aura(&mut t, 0, "Watery Grasp", k);
    lands(&mut t, 0, "Island", 4);
    on(&mut t, 0, "Skullclamp");
    let n = t.0.pl[1].library.len();
    use_it(&mut t, a, 0);
    assert_eq!((t.0.idx(k), t.0.idx(a), t.0.pl[1].library.len(), in_gy(&t, 0, "Watery Grasp")), (None, None, n + 1, 1), "{}", log(&t));
}
#[test]
fn an_additional_cost_is_bent() {
    let mut t = start();
    lands(&mut t, 0, "Island", 2);
    let of: Vec<u32> = (0..5).map(|k| on(&mut t, 0, if k < 2 { "Skullclamp" } else { "Rat 1/1" })).collect();
    let f = hold(&mut t, 0, "Benevolent River Spirit");
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    assert!(t.0.legal(0, Action::Cast(f, 0)));
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert!(there(&t, 0, "Benevolent River Spirit") == 1 && of.iter().all(|&x| perm(&t, x).tapped), "{}", log(&t));
    let f = hold(&mut t, 0, "Benevolent River Spirit");
    lands(&mut t, 0, "Island", 5);
    assert!(!t.0.legal(0, Action::Cast(f, 0)), "five lands and the first Spirit are six of seven");
}
#[test]
fn two_reckoners_come_to_an_end() {
    let mut t = start();
    let of = [on(&mut t, 0, "Scalelord Reckoner"), on(&mut t, 1, "Scalelord Reckoner")];
    t.0.by_spell = true;
    let i = at(&t, of[0]);
    t.0.touch_now(i, 1);
    t.0.settle();
    assert!(of.iter().any(|&x| t.0.idx(x).is_none()), "{}", log(&t));
}
#[test]
fn bending_leaves_a_creature_for_the_drum() {
    let mut t = start();
    let k = on(&mut t, 0, "Katara, Bending Prodigy");
    on(&mut t, 0, "Springleaf Drum");
    for _ in 0..3 { on(&mut t, 0, "Rat 1/1"); }
    lands(&mut t, 0, "Island", 2);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    // two lands, the Drum with a creature, and three creatures that help: six
    let n = hand(&t, 0);
    assert!(t.0.legal(0, Action::Ability(k, 0, 0)));
    t.0.act(0, Action::Ability(k, 0, 0));
    t.0.settle();
    assert_eq!(hand(&t, 0), n + 1, "{}", log(&t));
    assert!(!t.0.legal(0, Action::Ability(k, 0, 0)));
}

// ---- what a fresh reader found
#[test]
fn a_finished_saga_is_sacrificed() {
    let mut t = start();
    on(&mut t, 0, "Narci, Fable Singer");
    let k = on(&mut t, 0, "Kiora Bests the Sea God");
    stock(&mut t, 0, &["Forest"; 5]);
    m(&mut t, k).charge = 2;
    read_on(&mut t, k);
    t.0.settle();
    assert!(t.0.idx(k).is_none());
    assert_eq!(hand(&t, 0), 1, "{}", log(&t));
}
#[test]
fn kirol_taps_two_and_once_a_turn() {
    let mut t = start();
    let k = on(&mut t, 0, "Kirol, Attentive First-Year");
    m(&mut t, k).tapped = true;
    for _ in 0..5 { on(&mut t, 0, "Rat 1/1"); }
    let used = |t: &T| t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & CREATURE != 0 && m.tapped).count();
    stock(&mut t, 0, &["Forest"; 9]);
    let n = |t: &T| t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0).count();
    enters(&mut t, 0, "Solemn Simulacrum");
    assert_eq!((n(&t), used(&t)), (2, 3), "{}", log(&t));
    enters(&mut t, 0, "Solemn Simulacrum");
    assert_eq!((n(&t), used(&t)), (3, 3), "only once: {}", log(&t));
    let mut t = start();
    on(&mut t, 0, "Kirol, Attentive First-Year");
    stock(&mut t, 0, &["Forest"; 9]);
    let c = id(&t, "Solemn Simulacrum");
    let v = t.0.card_view(c, 0);
    let x = t.0.enter(c, 0, 0, 0, false, false, None);
    let i = at(&t, x);
    t.0.bf[i].tapped = true;
    let _ = v;
    t.0.settle();
    assert_eq!(n(&t), 1, "alone he can't");
}
#[test]
fn tokens_and_commanders_count_as_they_leave() {
    let mut t = start();
    on(&mut t, 1, "Kraken 8/8 hexproof");
    on(&mut t, 2, "Llanowar Elves");
    enters(&mut t, 0, "Shadowgrange Archfiend");
    assert_eq!(life(&t, 0), 48, "{}", log(&t));
    let mut t = start();
    on(&mut t, 1, "Kraken 8/8 hexproof");
    bury(&mut t, 0, "Ponder");
    bury(&mut t, 0, "Sleep");
    cast(&mut t, 0, "Olórin's Searing Light", 0);
    assert_eq!((life(&t, 1), life(&t, 2)), (32, 40), "{}", log(&t));
    let mut t = start();
    let r = on(&mut t, 1, "Sol Ring");
    let i = at(&t, r);
    t.0.bf[i].copy = true;
    let e = on(&mut t, 0, "Llanowar Elves");
    cast(&mut t, 0, "Ruinous Intrusion", 0);
    assert_eq!((t.0.idx(r).is_none(), perm(&t, e).counters), (true, 1), "{}", log(&t));
}
#[test]
fn glorious_gale_looks_at_the_spell() {
    for (n, ring) in [("Krenko, Mob Boss", 1), ("Llanowar Elves", 0)] {
        let mut t = start();
        on(&mut t, 0, "Rat 1/1");
        hold(&mut t, 0, "Glorious Gale");
        lands(&mut t, 0, "Island", 2);
        cast(&mut t, 1, n, 0);
        if in_gy(&t, 0, "Glorious Gale") == 0 { assert_eq!(ring, 0, "{}", log(&t)); continue }
        assert_eq!(t.0.pl[0].ring as i32, ring, "{}", log(&t));
    }
}
#[test]
fn solidarity_doubles_ones_own() {
    let mut t = start();
    let (a, b, c) = (on(&mut t, 0, "Rat 1/1"), on(&mut t, 0, "Rat 1/1"), on(&mut t, 1, "Rat 1/1"));
    on(&mut t, 0, "Kraken 8/8 hexproof");
    for x in [a, b, c] { m(&mut t, x).counters = 2 }
    t.0.refresh();
    cast(&mut t, 0, "Solidarity of Heroes", 1);
    assert_eq!([a, b, c].map(|x| perm(&t, x).counters), [4, 4, 2], "{}", log(&t));
}
#[test]
fn phial_asks_for_each_card() {
    let mut t = start();
    on(&mut t, 0, "Phial of Galadriel");
    stock(&mut t, 0, &["Forest"; 9]);
    t.0.draw(0, 2);
    assert_eq!(hand(&t, 0), 3);
    t.0.draw(0, 2);
    assert_eq!(hand(&t, 0), 5);
}
#[test]
fn only_mana_that_was_spent_counts() {
    let mut t = start();
    on(&mut t, 0, "Coin of Mastery");
    on(&mut t, 0, "Sol Ring");
    lands(&mut t, 0, "Swamp", 1);
    let f = hold(&mut t, 0, "Emperor of Bones");
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!(t.0.bf.iter().find(|m| m.card == id(&t, "Emperor of Bones")).unwrap().counters, 1, "{}", log(&t));
    // a painland makes {C}, unless its colour is needed
    for (coasts, forests, n) in [(5, 2, 2), (6, 1, 2), (7, 0, 2), (0, 7, 0)] {
        let mut t = start();
        lands(&mut t, 0, "Yavimaya Coast", coasts);
        lands(&mut t, 0, "Forest", forests);
        let f = hold(&mut t, 0, "Drowner of Truth");
        t.0.active = 0;
        t.0.phase = Phase::Main1;
        assert!(t.0.legal(0, Action::Cast(f, 0)));
        t.0.act(0, Action::Cast(f, 0));
        t.0.settle();
        assert_eq!(there(&t, 0, "Eldrazi Spawn 0/1"), n, "{coasts}: {}", log(&t));
    }
}
#[test]
fn bending_with_treasures_sick_elves_and_a_tax() {
    // five Treasures are tapped, not spent
    let mut t = start();
    lands(&mut t, 0, "Island", 2);
    for _ in 0..5 { on(&mut t, 0, "Treasure"); }
    let f = hold(&mut t, 0, "Benevolent River Spirit");
    assert!(t.0.legal(0, Action::Cast(f, 0)));
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!((there(&t, 0, "Benevolent River Spirit"), there(&t, 0, "Treasure")), (1, 5), "{}", log(&t));
    // one of them has to pay {U}: four are left to tap
    let mut t = start();
    lands(&mut t, 0, "Island", 1);
    for _ in 0..6 { on(&mut t, 0, "Treasure"); }
    let f = hold(&mut t, 0, "Benevolent River Spirit");
    assert!(t.0.legal(0, Action::Cast(f, 0)));
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!((there(&t, 0, "Benevolent River Spirit"), there(&t, 0, "Treasure")), (1, 5), "{}", log(&t));
    // what has just come can't make mana, but it can help
    for (n, ok) in [(5, true), (4, false)] {
        let mut t = start();
        lands(&mut t, 0, "Island", 2);
        for _ in 0..n { let e = on(&mut t, 0, "Llanowar Elves"); m(&mut t, e).sick = true }
        let f = hold(&mut t, 0, "Benevolent River Spirit");
        assert_eq!(t.0.legal(0, Action::Cast(f, 0)), ok);
    }
}
#[test]
fn calamity_leaves_the_hand_alone() {
    let mut t = start();
    stock(&mut t, 0, &["Forest"; 20]);
    for q in 1..4 { stock(&mut t, q, &["Forest"; 20]) }
    bury(&mut t, 0, "Windfall");
    hold(&mut t, 0, "Glorious Gale");
    for q in 1..4 { for _ in 0..5 { hold(&mut t, q, "Forest"); } }
    cast(&mut t, 0, "Invoke Calamity", 0);
    assert_eq!((gone(&t, 0, "Windfall"), in_gy(&t, 0, "Glorious Gale")), (1, 1), "{}", log(&t));
}
#[test]
fn roar_for_who_attacks_a_walker() {
    let mut t = start();
    on(&mut t, 0, "Roar of Resistance");
    lands(&mut t, 0, "Mountain", 2);
    let (a, b) = (on(&mut t, 0, "Krenko, Mob Boss"), on(&mut t, 0, "Rat 1/1"));
    let w = on(&mut t, 1, "Jace, Mirror Mage");
    m(&mut t, w).charge = 9;
    let mut h = crate::human::Human { auto: Some((crate::human::Auto::Hints, vec![])), ..crate::human::Human::new(0, vec![]) };
    h.walkers.push((a, w));
    t.0.human = Some(Box::new(h));
    attack(&mut t, 0, &[(a, 1), (b, 1)]);
    assert!(9 - t.0.idx(w).map_or(0, |i| t.0.bf[i].charge) == 5, "3 and 2 more: {}", log(&t));
}
#[test]
fn birthing_ritual_looks_first() {
    let mut t = start();
    on(&mut t, 0, "Birthing Ritual");
    let r = on(&mut t, 0, "Llanowar Elves");
    stock(&mut t, 0, &["Forest", "Forest", "Krenko, Mob Boss", "Forest", "Forest", "Forest", "Forest", "Rot-Curse Rakshasa"]);
    end(&mut t, 0);
    assert!(t.0.idx(r).is_some() && t.0.pl[0].library.len() == 8, "nothing for an Elf: {}", log(&t));
    stock(&mut t, 0, &["Forest", "Rot-Curse Rakshasa", "Krenko, Mob Boss"]);
    end(&mut t, 0);
    assert!(t.0.idx(r).is_none() && there(&t, 0, "Rot-Curse Rakshasa") == 1 && t.0.pl[0].library.len() == 2, "{}", log(&t));
}
#[test]
fn discarded_into_exile() {
    let mut t = start();
    on(&mut t, 3, "Rest in Peace");
    for q in 1..4 { hold(&mut t, q, if q == 1 { "Forest" } else { "Sol Ring" }); }
    enters(&mut t, 0, "Kroxa, Titan of Death's Hunger");
    assert_eq!([1, 2, 3].map(|q| life(&t, q)), [37, 40, 40], "{}", log(&t));
    let mut t = start();
    on(&mut t, 3, "Rest in Peace");
    stock(&mut t, 0, &["Sol Ring"; 9]);
    cast(&mut t, 0, "Occult Epiphany", 2);
    assert_eq!(there(&t, 0, "Spirit 1/1"), 1, "{}", log(&t));
}
#[test]
fn ruxa_and_a_face_down_card() {
    let mut t = start();
    on(&mut t, 0, "Ruxa, Patient Professor");
    let m = on(&mut t, 0, "Manifest 2/2");
    assert_eq!(pt(&t, m), (3, 3));
}
#[test]
fn a_kicker_is_bent_from_the_command_zone_too() {
    // (Katara, Seeking Revenge would be cast so; here the spell itself, with its price raised)
    let mut t = start();
    lands(&mut t, 0, "Island", 2);
    let of: Vec<u32> = (0..5).map(|_| on(&mut t, 0, "Skullclamp")).collect();
    let c = id(&t, "Benevolent River Spirit");
    t.0.pl[0].exile.push(Playable { card: c, until: 99, burn: 0, free: false, owner: 0, any: false, by: 0 });
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)));
    t.0.act(0, Action::Cast(From::Exile(0), 0));
    t.0.settle();
    assert!(there(&t, 0, "Benevolent River Spirit") == 1 && of.iter().all(|&x| perm(&t, x).tapped), "{}", log(&t));
}
