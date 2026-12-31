//! Cards mapped by name, the third round (src/named3.rs, data/cards/common.json): what each is for, and the near miss.
use super::named::*;
use super::*;

/// The first of the abilities that something else lends (src/blocks.rs).
const LENT: u8 = 16;
fn start() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &["sai".into(), "ghalta".into()], vec![("named3".into(), std::fs::read_to_string("src/tests/named3.json").unwrap())]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("named3"), k("named3"), k("sai"), k("ghalta")], 7));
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
        let mut g = Game::new(db, set(), &[k("named3"), k("named3"), k(["sai", "named3"][seed as usize % 2]), k("ghalta")], 1300 + seed);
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

fn tapped(t: &mut T, x: u32) -> &mut Perm { let i = at(t, x); &mut t.0.bf[i] }
fn hand(t: &T, p: usize) -> usize { t.0.pl[p].hand.len() }
/// The answers of a person in seat p: the hints, but this for a question that begins so.
fn person(t: &mut T, p: u8) { t.0.human = Some(Box::new(crate::human::Human { auto: Some((crate::human::Auto::Hints, vec![])), ..crate::human::Human::new(p, vec![]) })) }

// ---- plain entries
#[test]
fn siege_gang_lieutenant() {
    let mut t = start();
    let s = on(&mut t, 0, "Siege-Gang Lieutenant");
    let combat = |t: &mut T| { t.0.active = 0; t.0.phase = Phase::Main1; let v = t.0.card_view(id(t, "Forest"), 0); t.0.emit(Ev::Combat, v, 0); t.0.settle() };
    combat(&mut t);
    assert_eq!(there(&t, 0, "Goblin 1/1"), 0, "no commander");
    on(&mut t, 0, "Camellia, the Seedmiser");
    combat(&mut t);
    assert_eq!(there(&t, 0, "Goblin 1/1"), 2, "{}", log(&t));
    let g = t.0.bf.iter().find(|m| m.card == id(&t, "Goblin 1/1")).unwrap().id;
    assert!(has(&t, g, HASTE) && !has(&t, s, HASTE));
    let l: i32 = (1..4).map(|q| life(&t, q)).sum();
    use_it(&mut t, s, 0);
    assert_eq!(there(&t, 0, "Goblin 1/1") as i32 + (1..4).map(|q| life(&t, q)).sum::<i32>(), l, "{}", log(&t));
}
#[test]
fn railway_brawler_doubles_what_comes() {
    let mut t = start();
    on(&mut t, 0, "Railway Brawler");
    let e = enters(&mut t, 0, "Llanowar Elves");
    let x = enters(&mut t, 1, "Llanowar Elves");
    assert_eq!((pt(&t, e), pt(&t, x)), ((2, 2), (1, 1)));
    let two = enters(&mut t, 0, "Railway Brawler");
    assert_eq!(pt(&t, two), (10, 10), "not itself, but the other one");
}
#[test]
fn thornbite_staff() {
    let mut t = start();
    let s = on(&mut t, 0, "Thornbite Staff");
    let e = on(&mut t, 0, "Llanowar Elves");
    let i = at(&t, s);
    t.0.bf[i].attached = e;
    t.0.refresh();
    let v = on(&mut t, 1, "Elvish Mystic");
    use_it(&mut t, e, LENT as usize);
    assert!(said(&t, "damage") || t.0.idx(v).is_none(), "{}", log(&t));
    sleeps(&mut t, e);
    if t.0.idx(v).is_some() { kill(&mut t, v) } else { let w = on(&mut t, 1, "Elvish Mystic"); kill(&mut t, w) }
    assert!(awake(&t, e));
}
#[test]
fn protean_hulk_finds_six() {
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Solemn Simulacrum", "Llanowar Elves", "Elvish Mystic", "Railway Brawler", "Forest"]);
    let h = on(&mut t, 0, "Protean Hulk");
    kill(&mut t, h);
    let n = there(&t, 0, "Solemn Simulacrum") * 4 + there(&t, 0, "Llanowar Elves") + there(&t, 0, "Elvish Mystic") + there(&t, 0, "Railway Brawler") * 5;
    assert_eq!(n, 6, "{}", log(&t));
}
#[test]
fn anduril_and_the_blessing() {
    let mut t = start();
    let a = on(&mut t, 0, "Andúril, Narsil Reforged");
    let (e, f) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Elvish Mystic"));
    let i = at(&t, a);
    t.0.bf[i].attached = e;
    t.0.refresh();
    attack(&mut t, 0, &[(e, 1)]);
    assert_eq!((pt(&t, e), pt(&t, f)), ((2, 2), (2, 2)), "{}", log(&t));
    lands(&mut t, 0, "Forest", 8);
    t.0.settle();
    for x in [e, f] { let i = at(&t, x); t.0.bf[i].tapped = false }
    attack(&mut t, 0, &[(f, 1)]);
    assert_eq!(pt(&t, f), (2, 2), "the other one doesn't bear it");
    attack(&mut t, 0, &[(e, 1)]);
    assert_eq!(pt(&t, f), (4, 4));
}
#[test]
fn aclazotz() {
    let mut t = start();
    let a = on(&mut t, 0, "Aclazotz, Deepest Betrayal");
    hold(&mut t, 1, "Forest");
    hold(&mut t, 2, "Ponder");
    for _ in 0..4 { on_top(&mut t, 0, "Forest") }
    attack(&mut t, 0, &[(a, 1)]);
    assert_eq!((hand(&t, 1), hand(&t, 2), hand(&t, 0), there(&t, 0, "Bat 1/1")), (0, 0, 1, 1), "a card for the one without, a Bat for the land: {}", log(&t));
    kill(&mut t, a);
    let l = t.0.bf.iter().find(|m| m.card == id(&t, "Temple of the Dead")).expect("the Temple").id;
    assert!(!awake(&t, l));
    tapped(&mut t, l).tapped = false;
    assert!(usable(&mut t, l, 0));
    for q in 0..4 { for _ in 0..2 { hold(&mut t, q, "Forest"); } }
    assert!(!usable(&mut t, l, 0), "everybody has two cards");
}
#[test]
fn linvala_stops_the_others() {
    let mut t = start();
    on(&mut t, 0, "Linvala, Keeper of Silence");
    let (a, b) = (on(&mut t, 0, "Krenko, Mob Boss"), on(&mut t, 1, "Krenko, Mob Boss"));
    assert!(usable(&mut t, a, 0) && !usable(&mut t, b, 0));
    on(&mut t, 1, "Llanowar Elves");
    assert_eq!(t.0.mana_available(1), 0, "mana abilities neither");
}
#[test]
fn emiel() {
    let mut t = start();
    let e = on(&mut t, 0, "Emiel the Blessed");
    on(&mut t, 0, "Forest");
    let s = enters(&mut t, 0, "Elvish Mystic");
    assert_eq!(pt(&t, s), (2, 2), "{}", log(&t));
    let x = enters(&mut t, 0, "Llanowar Elves");
    assert_eq!(pt(&t, x), (1, 1), "the mana is gone");
    use_it(&mut t, e, 0);
    assert_eq!(there(&t, 0, "Elvish Mystic") + there(&t, 0, "Llanowar Elves"), 2);
    assert!(t.0.idx(s).is_none() || t.0.idx(x).is_none(), "one of them has been away");
}
#[test]
fn bloodthirster_goes_on_to_the_next_player() {
    let mut t = start();
    let b = on(&mut t, 0, "Bloodthirster");
    t.0.active = 0;
    t.0.phase = Phase::Combat;
    t.0.combats(Some(vec![(b, 1)]));
    assert!((1..4).all(|q| life(&t, q) == 34), "{:?} {}", (1..4).map(|q| life(&t, q)).collect::<Vec<_>>(), log(&t));
}
#[test]
fn danny_pink_draws_once_for_each() {
    let mut t = start();
    on(&mut t, 0, "Danny Pink");
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 1, "Llanowar Elves"));
    for _ in 0..4 { on_top(&mut t, 0, "Forest") }
    for x in [a, a, b] { let i = at(&t, x); t.0.add_counters(i, 1); t.0.settle() }
    assert_eq!(hand(&t, 0), 1);
}
#[test]
fn fangs_of_kalonia() {
    let mut t = start();
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Elvish Mystic"));
    let c = on(&mut t, 1, "Elvish Mystic");
    let i = at(&t, b);
    t.0.bf[i].counters = 2;
    cast(&mut t, 0, "Fangs of Kalonia", 1);
    assert_eq!((pt(&t, a), pt(&t, b), pt(&t, c)), ((3, 3), (7, 7), (1, 1)), "{}", log(&t));
    cast(&mut t, 0, "Fangs of Kalonia", 0);
    assert_eq!([a, b].iter().filter(|&&x| perm(&t, x).counters != if x == a { 2 } else { 6 }).count(), 1);
}
#[test]
fn rakdos_wants_blood_first() {
    let mut t = start();
    assert!(!can(&mut t, 0, "Rakdos, Lord of Riots", 0));
    t.0.lose_life_now(1, 3);
    assert!(can(&mut t, 0, "Rakdos, Lord of Riots", 0));
    on(&mut t, 0, "Rakdos, Lord of Riots");
    let s = id(&t, "Solemn Simulacrum");
    assert_eq!(t.0.spell_cost(0, s, From::Hand(0), 0).mv(), 1);
}
#[test]
fn bronze_dragon() {
    let mut t = start();
    let d = on(&mut t, 0, "Ancient Bronze Dragon");
    strike(&mut t, 0, &[(d, 1)]);
    assert!(perm(&t, d).counters > 0, "{}", log(&t));
}
#[test]
fn anzrag_and_a_blocker() {
    let mut t = start();
    let a = on(&mut t, 0, "Anzrag, the Quake-Mole");
    let e = on(&mut t, 0, "Llanowar Elves");
    sleeps(&mut t, e);
    on(&mut t, 1, "Elvish Mystic");
    use_it(&mut t, a, 0);
    assert!(has(&t, a, LURES));
    t.0.active = 0;
    t.0.phase = Phase::Combat;
    t.0.combat(&[(a, 1)]);
    assert!(awake(&t, e) && t.0.extra_combat == 1, "{}", log(&t));
}
#[test]
fn toph_the_teacher() {
    let mut t = start();
    for _ in 0..3 { on(&mut t, 0, "Forest"); }
    bury(&mut t, 0, "Lightning Bolt");
    hold(&mut t, 0, "Forest");
    enters(&mut t, 0, "Toph, Hardheaded Teacher");
    assert_eq!((in_hand(&t, 0, "Lightning Bolt"), in_gy(&t, 0, "Forest")), (1, 1), "{}", log(&t));
    cast(&mut t, 0, "Ponder", 0);
    let n = |t: &T| t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0).map(|m| m.counters).sum::<i32>();
    assert_eq!(n(&t), 1);
    cast(&mut t, 0, "Germination Practicum", 0);
    assert!(n(&t) >= 3, "a Lesson counts twice: {}", log(&t));
}
#[test]
fn afflict() {
    let mut t = start();
    let c = on(&mut t, 0, "Cyberman Patrol");
    let e = on(&mut t, 0, "Llanowar Elves");
    let (a, b) = (on(&mut t, 1, "Solemn Simulacrum"), on(&mut t, 1, "Elvish Mystic"));
    let _ = (a, b);
    let v = t.0.view(at(&t, c));
    t.0.emit_n(Ev::Stopped, v, 1, 1);
    let v = t.0.view(at(&t, e));
    t.0.emit_n(Ev::Stopped, v, 1, 1);
    t.0.settle();
    assert_eq!(life(&t, 1), 37, "only artifact creatures: {}", log(&t));
    let m = on(&mut t, 0, "Lost Monarch of Ifnir");
    let v = t.0.view(at(&t, m));
    t.0.emit_n(Ev::Stopped, v, 1, 2);
    t.0.settle();
    assert_eq!(life(&t, 1), 34);
}
#[test]
fn lost_monarch_looks_back() {
    let mut t = start();
    let m = on(&mut t, 0, "Lost Monarch of Ifnir");
    stock(&mut t, 0, &["Forest", "Llanowar Elves", "Forest", "Forest"]);
    strike(&mut t, 0, &[(m, 1)]);
    let v = t.0.card_view(id(&t, "Forest"), 0);
    t.0.emit(Ev::Main2, v, 0);
    t.0.settle();
    assert_eq!((t.0.pl[0].library.len(), in_hand(&t, 0, "Llanowar Elves")), (1, 1), "{}", log(&t));
}
#[test]
fn estrids_invocation_goes_and_comes() {
    let mut t = start();
    on(&mut t, 0, "Doubling Season");
    let e = enters(&mut t, 0, "Estrid's Invocation");
    assert_eq!(there(&t, 0, "Doubling Season"), 2);
    upkeep(&mut t, 0);
    let _ = e;
    assert_eq!(there(&t, 0, "Doubling Season"), 2, "{}", log(&t));
    let mut t = start();
    enters(&mut t, 0, "Estrid's Invocation");
    assert_eq!(there(&t, 0, "Estrid's Invocation"), 1, "nothing to copy");
}
#[test]
fn camellia() {
    let mut t = start();
    let c = on(&mut t, 0, "Camellia, the Seedmiser");
    let s = on(&mut t, 0, "Squirrel 1/1");
    assert!(has(&t, s, MENACE) && !usable(&mut t, c, 0) && !usable(&mut t, c, 1));
    on(&mut t, 0, "Food");
    use_it(&mut t, c, 0);
    assert_eq!((there(&t, 0, "Food"), there(&t, 0, "Squirrel 1/1")), (0, 2), "{}", log(&t));
    assert_eq!(perm(&t, s).counters, 1);
    for _ in 0..3 { bury(&mut t, 0, "Forest") }
    use_it(&mut t, c, 1);
    assert_eq!((in_gy(&t, 0, "Forest"), perm(&t, s).counters, perm(&t, c).counters), (0, 2, 0));
}
#[test]
fn legend_of_kyoshi() {
    let mut t = start();
    on(&mut t, 0, "Railway Brawler");
    lands(&mut t, 0, "Forest", 1);
    for _ in 0..9 { on_top(&mut t, 0, "Swamp") }
    let s = enters(&mut t, 0, "The Legend of Kyoshi");
    assert_eq!(hand(&t, 0), 5);
    chapter(&mut t, s, 2);
    t.0.settle();
    let f = t.0.bf.iter().find(|m| m.card == id(&t, "Forest")).unwrap();
    assert!(f.counters == 5 && f.subs & t.0.db.island != 0 && f.types & CREATURE != 0, "{}", log(&t));
    chapter(&mut t, s, 3);
    t.0.settle();
    t.0.refresh();
    let k = t.0.bf.iter().find(|m| m.card == id(&t, "Avatar Kyoshi")).expect("Kyoshi").id;
    let f = t.0.bf.iter().find(|m| m.card == id(&t, "Forest")).unwrap();
    assert!(f.kw & HEXPROOF != 0);
    tapped(&mut t, k).sick = false;
    assert!(t.0.mana_available(0) >= 5);
}
#[test]
fn dark_rites() {
    let mut t = start();
    let m = on(&mut t, 0, "Master of Dark Rites");
    assert!(!usable(&mut t, m, 0), "nobody to sacrifice");
    on(&mut t, 0, "Elvish Mystic");
    use_it(&mut t, m, 0);
    let (a, b) = (id(&t, "Bloodthirster"), id(&t, "Krenko, Mob Boss"));
    let v = t.0.card_view(a, 0);
    let w = t.0.card_view(b, 0);
    let k = Cost { c: [0, 0, 1, 0, 0], g: 2, ..Cost::default() };
    assert!(t.0.can_pay(0, &k, Some(&v), 0) && !t.0.can_pay(0, &k, Some(&w), 0), "{}", log(&t));
}
#[test]
fn howlsquad_heavy() {
    let mut t = start();
    let h = on(&mut t, 0, "Howlsquad Heavy");
    let g = on(&mut t, 0, "Goblin 1/1");
    assert!(has(&t, g, HASTE) && !has(&t, h, HASTE));
    let v = t.0.card_view(id(&t, "Forest"), 0);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    t.0.refresh();
    assert_eq!(t.0.bf.iter().filter(|m| m.kw & MUST_ATTACK != 0).count(), 1);
    assert_eq!(t.0.mana_available(0), 0, "not fast enough yet");
}
#[test]
fn expel_the_interlopers() {
    let mut t = start();
    let own = on(&mut t, 0, "Llanowar Elves");
    let (a, b) = (on(&mut t, 1, "Railway Brawler"), on(&mut t, 2, "Protean Hulk"));
    cast(&mut t, 0, "Expel the Interlopers", 0);
    assert!(t.0.idx(own).is_some() && t.0.idx(a).is_none() && t.0.idx(b).is_none(), "{}", log(&t));
}
#[test]
fn outcaster_trailblazer() {
    let mut t = start();
    on_top(&mut t, 0, "Forest");
    on_top(&mut t, 0, "Forest");
    enters(&mut t, 0, "Outcaster Trailblazer");
    assert_eq!(t.0.pl[0].pool.iter().sum::<i32>(), 1);
    enters(&mut t, 0, "Llanowar Elves");
    assert_eq!(hand(&t, 0), 0);
    enters(&mut t, 0, "Railway Brawler");
    assert_eq!(hand(&t, 0), 1);
}
#[test]
fn eclipsed_realms_asks_for_the_type() {
    let mut t = start();
    on(&mut t, 0, "Eclipsed Realms");
    let (g, o) = (id(&t, "Krenko, Mob Boss"), id(&t, "Bloodthirster"));
    let red = Cost { c: [0, 0, 0, 1, 0], ..Cost::default() };
    let (v, w) = (t.0.card_view(g, 0), t.0.card_view(o, 0));
    assert!(t.0.can_pay(0, &red, Some(&v), 0) && !t.0.can_pay(0, &red, Some(&w), 0));
}
#[test]
fn lazotep_plating() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    cast(&mut t, 0, "Lazotep Plating", 0);
    assert!(has(&t, e, HEXPROOF) && t.0.pl[0].hexed && there(&t, 0, "Zombie Army 0/0") == 1, "{}", log(&t));
}
#[test]
fn lurrus_once_a_turn() {
    let mut t = start();
    on(&mut t, 0, "Lurrus of the Dream-Den");
    for n in ["Llanowar Elves", "Elvish Mystic", "Solemn Simulacrum", "Lightning Bolt"] { bury(&mut t, 0, n) }
    t.0.active = 0;
    t.0.pl[0].pool = [9; 6];
    let ok = |t: &T, k: usize| t.0.legal(0, Action::Cast(From::Gy(k), 0));
    assert!(ok(&t, 0) && ok(&t, 1) && !ok(&t, 2) && !ok(&t, 3));
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    t.0.pl[0].pool = [9; 6];
    assert!(there(&t, 0, "Llanowar Elves") == 1 && !ok(&t, 0));
}
#[test]
fn archetypes() {
    let mut t = start();
    on(&mut t, 0, "Archetype of Endurance");
    on(&mut t, 0, "Archetype of Aggression");
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 1, "Railway Brawler"));
    let i = at(&t, b);
    t.0.bf[i].tkw |= HEXPROOF;
    t.0.refresh();
    assert!(has(&t, a, HEXPROOF | TRAMPLE) && has(&t, a, TRAMPLE) && !has(&t, b, TRAMPLE) && !has(&t, b, HEXPROOF));
}
#[test]
fn geode_rager() {
    let mut t = start();
    on(&mut t, 0, "Geode Rager");
    let (a, b) = (on(&mut t, 1, "Railway Brawler"), on(&mut t, 2, "Llanowar Elves"));
    enters(&mut t, 0, "Forest");
    assert_eq!([a, b].iter().filter(|&&x| perm(&t, x).goaded & 1 != 0).count(), 1, "one player's: {}", log(&t));
}
#[test]
fn project_purity() {
    let mut t = start();
    for q in 0..4 { for _ in 0..5 { on_top(&mut t, q, "Forest") } }
    let c = id(&t, "Struggle for Project Purity");
    let x = t.0.enter(c, 0, 0, 1, false, false, None);
    upkeep(&mut t, 0);
    assert_eq!((hand(&t, 0), hand(&t, 1), hand(&t, 3)), (4, 1, 1), "three for theirs, one for the turn: {}", log(&t));
    let i = at(&t, x);
    t.0.leave(i, How::Exile);
    t.0.enter(c, 0, 0, 2, false, false, None);
    let (a, b) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Elvish Mystic"));
    attack(&mut t, 1, &[(a, 0), (b, 0)]);
    assert_eq!(t.0.pl[1].rad, 4, "{}", log(&t));
}
#[test]
fn fatal_push_and_revolt() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    assert!(!can(&mut t, 0, "Fatal Push", 0), "four is too much");
    let e = on(&mut t, 0, "Llanowar Elves");
    kill(&mut t, e);
    assert!(can(&mut t, 0, "Fatal Push", 0));
    cast(&mut t, 0, "Fatal Push", 0);
    assert!(t.0.idx(k).is_none());
}
#[test]
fn vorpal_sword() {
    let mut t = start();
    let (s, e) = (on(&mut t, 0, "Vorpal Sword"), on(&mut t, 0, "Llanowar Elves"));
    let i = at(&t, s);
    t.0.bf[i].attached = e;
    t.0.refresh();
    strike(&mut t, 0, &[(e, 1)]);
    assert!(t.0.pl[1].alive && life(&t, 1) == 37);
    t.0.phase = Phase::Main1;
    use_it(&mut t, s, 0);
    tapped(&mut t, e).tapped = false;
    strike(&mut t, 0, &[(e, 1)]);
    assert!(!t.0.pl[1].alive && t.0.pl[2].alive, "{}", log(&t));
}
#[test]
fn cemetery_tampering() {
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Forest", "Protean Hulk", "Forest", "Forest", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp"]);
    let c = enters(&mut t, 0, "Cemetery Tampering");
    assert_eq!(perm(&t, c).hidden, Some(id(&t, "Protean Hulk")));
    upkeep(&mut t, 0);
    assert_eq!((t.0.pl[0].gy.len(), there(&t, 0, "Protean Hulk")), (3, 0));
    for _ in 0..17 { bury(&mut t, 0, "Forest") }
    upkeep(&mut t, 0);
    assert_eq!(there(&t, 0, "Protean Hulk"), 1, "{}", log(&t));
}
#[test]
fn gisa_takes_them() {
    let mut t = start();
    on(&mut t, 0, "Gisa, Glorious Resurrector");
    let (a, b, c) = (on(&mut t, 1, "Railway Brawler"), on(&mut t, 0, "Llanowar Elves"), on(&mut t, 1, "Goblin 1/1"));
    for x in [a, b, c] { kill(&mut t, x) }
    assert_eq!((in_gy(&t, 1, "Railway Brawler"), in_gy(&t, 0, "Llanowar Elves")), (0, 1));
    upkeep(&mut t, 0);
    t.0.refresh();
    let m = t.0.bf.iter().find(|m| m.card == id(&t, "Railway Brawler")).expect("it comes").clone();
    assert!(m.ctrl == 0 && m.owner == 1 && m.kw & DECAYED != 0 && m.kw & CANT_BLOCK != 0, "{}", log(&t));
}
#[test]
fn nazgul() {
    let mut t = start();
    let a = enters(&mut t, 0, "Nazgûl");
    assert_eq!((t.0.pl[0].ring, perm(&t, a).counters), (1, 1), "{}", log(&t));
    let b = enters(&mut t, 0, "Nazgûl");
    assert_eq!((perm(&t, a).counters, perm(&t, b).counters), (3, 2), "both trigger");
}
#[test]
fn hollowmurk_siege() {
    let mut t = start();
    let c = id(&t, "Hollowmurk Siege");
    for _ in 0..3 { on_top(&mut t, 0, "Forest") }
    t.0.enter(c, 0, 0, 1, false, false, None);
    let e = on(&mut t, 0, "Llanowar Elves");
    for _ in 0..2 { let i = at(&t, e); t.0.add_counters(i, 1); t.0.settle() }
    assert_eq!(hand(&t, 0), 1);
    let mut t = start();
    t.0.enter(c, 0, 0, 2, false, false, None);
    let e = on(&mut t, 0, "Llanowar Elves");
    attack(&mut t, 0, &[(e, 1)]);
    assert!(perm(&t, e).counters == 1 && has(&t, e, MENACE), "{}", log(&t));
}
#[test]
fn dance_of_the_manse() {
    let mut t = start();
    for n in ["Sol Ring", "Doubling Season", "Lightning Greaves"] { bury(&mut t, 0, n) }
    cast(&mut t, 0, "Dance of the Manse", 2);
    assert_eq!((there(&t, 0, "Sol Ring"), there(&t, 0, "Lightning Greaves"), there(&t, 0, "Doubling Season")), (1, 1, 0), "{}", log(&t));
    assert!(t.0.bf.iter().all(|m| m.types & CREATURE == 0));
    bury(&mut t, 0, "Sol Ring");
    cast(&mut t, 0, "Dance of the Manse", 6);
    assert_eq!(t.0.bf.iter().filter(|m| m.types & CREATURE != 0 && m.p == 4).count(), 2);
}
#[test]
fn hideous_laughter() {
    let mut t = start();
    stock(&mut t, 1, &["Protean Hulk", "Forest", "Protean Hulk", "Protean Hulk", "Protean Hulk"]);
    cast(&mut t, 0, "Tasha's Hideous Laughter", 0);
    assert_eq!((t.0.pl[1].library.len(), gone(&t, 1, "Protean Hulk")), (1, 3), "{}", log(&t));
}
#[test]
fn the_endstone() {
    let mut t = start();
    on(&mut t, 0, "The Endstone");
    for _ in 0..4 { on_top(&mut t, 0, "Forest") }
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(hand(&t, 0), 1);
    t.0.pl[0].land_drops = 1;
    t.0.act(0, Action::Land(From::Hand(0)));
    assert_eq!(hand(&t, 0), 1);
    end(&mut t, 0);
    assert_eq!(life(&t, 0), 20);
}
#[test]
fn ardyn() {
    let mut t = start();
    on(&mut t, 0, "Ardyn, the Usurper");
    bury(&mut t, 1, "Protean Hulk");
    let v = t.0.card_view(id(&t, "Forest"), 0);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    t.0.refresh();
    let m = t.0.bf.iter().find(|m| m.card == id(&t, "Protean Hulk")).expect("a copy");
    assert!((m.p, m.t) == (5, 5) && m.kw & (HASTE | LIFELINK) == HASTE | LIFELINK && m.subs & t.0.db.sub_bit("Demon") != 0 && t.0.view(at(&t, m.id)).token && !m.tapped, "{}", log(&t));
}
#[test]
fn ransacked_lab() {
    let mut t = start();
    let c = on(&mut t, 0, "Case of the Ransacked Lab");
    for _ in 0..9 { on_top(&mut t, 0, "Forest") }
    for _ in 0..3 { cast(&mut t, 0, "Faithless Looting", 0) }
    end(&mut t, 0);
    assert_eq!(perm(&t, c).charge, 0, "three aren't enough");
    let mut t = start();
    let c = on(&mut t, 0, "Case of the Ransacked Lab");
    for _ in 0..30 { on_top(&mut t, 0, "Forest") }
    for _ in 0..4 { cast(&mut t, 0, "Faithless Looting", 0) }
    t.0.active = 0;
    end(&mut t, 0);
    assert_eq!(perm(&t, c).charge, 1, "{}", log(&t));
    let n = hand(&t, 0);
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!(hand(&t, 0), n + 1);
}
#[test]
fn marang_river_regent() {
    let mut t = start();
    let (a, b, c) = (on(&mut t, 1, "Protean Hulk"), on(&mut t, 2, "Railway Brawler"), on(&mut t, 0, "Llanowar Elves"));
    enters(&mut t, 0, "Marang River Regent");
    assert!(t.0.idx(a).is_none() && t.0.idx(b).is_none() && t.0.idx(c).is_some(), "{}", log(&t));
}
#[test]
fn inspiring_leader_needs_the_leader() {
    let mut t = start();
    on(&mut t, 0, "Inspiring Leader");
    let g = on(&mut t, 0, "Goblin 1/1");
    assert_eq!(pt(&t, g), (1, 1));
    on(&mut t, 0, "Camellia, the Seedmiser");
    t.0.refresh();
    let e = on(&mut t, 0, "Llanowar Elves");
    assert_eq!((pt(&t, g), pt(&t, e)), ((3, 3), (1, 1)));
}
#[test]
fn doppelgang() {
    let mut t = start();
    on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 1, "Protean Hulk");
    cast(&mut t, 0, "Doppelgang", 2);
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0).count(), 5, "{}", log(&t));
}
#[test]
fn defend_the_rider() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    cast(&mut t, 0, "Defend the Rider", 1);
    assert!(has(&t, e, HEXPROOF) && has(&t, e, INDESTRUCTIBLE));
    cast(&mut t, 0, "Defend the Rider", 2);
    assert_eq!(there(&t, 0, "Pilot 1/1"), 1);
}
#[test]
fn fandaniel() {
    let mut t = start();
    on(&mut t, 0, "Fandaniel, Telophoroi Ascian");
    for _ in 0..2 { bury(&mut t, 0, "Lightning Bolt") }
    on(&mut t, 1, "Goblin 1/1");
    let e = on(&mut t, 2, "Llanowar Elves");
    end(&mut t, 0);
    assert_eq!((life(&t, 1), life(&t, 3)), (36, 36), "{}", log(&t));
    assert!(life(&t, 2) == 36 && t.0.idx(e).is_some() || life(&t, 2) == 40 && t.0.idx(e).is_none());
}
#[test]
fn redoubled_stormsinger() {
    let mut t = start();
    let r = on(&mut t, 0, "Redoubled Stormsinger");
    let old = on(&mut t, 0, "Goblin 1/1");
    let i = at(&t, old);
    t.0.bf[i].born = 1;
    on(&mut t, 0, "Goblin 1/1");
    t.0.active = 0;
    attack(&mut t, 0, &[(r, 1)]);
    assert_eq!(there(&t, 0, "Goblin 1/1"), 3, "{}", log(&t));
}
#[test]
fn uncivil_unrest() {
    let mut t = start();
    on(&mut t, 0, "Uncivil Unrest");
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Goblin 1/1"));
    let i = at(&t, a);
    t.0.bf[i].counters = 1;
    t.0.refresh();
    strike(&mut t, 0, &[(a, 1), (b, 2)]);
    assert_eq!((life(&t, 1), life(&t, 2)), (36, 39), "{}", log(&t));
}
#[test]
fn inspirit() {
    let mut t = start();
    let s = on(&mut t, 0, "Inspirit, Flagship Vessel");
    let r = on(&mut t, 0, "Solemn Simulacrum");
    assert!(perm(&t, s).types & CREATURE == 0 && !has(&t, r, INDESTRUCTIBLE));
    let i = at(&t, s);
    t.0.bf[i].charge = 8;
    t.0.refresh();
    assert!(perm(&t, s).types & CREATURE != 0 && has(&t, s, FLYING) && has(&t, r, INDESTRUCTIBLE) && !has(&t, s, INDESTRUCTIBLE));
    let v = t.0.card_view(id(&t, "Forest"), 0);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    assert_eq!(perm(&t, r).counters, 1, "{}", log(&t));
}
#[test]
fn time_stretch() {
    let mut t = start();
    cast(&mut t, 0, "Time Stretch", 0);
    assert_eq!(t.0.extra_turns, vec![0, 0]);
}
#[test]
fn athreos() {
    let mut t = start();
    let a = on(&mut t, 0, "Athreos, God of Passage");
    assert!(perm(&t, a).types & CREATURE == 0);
    let e = on(&mut t, 0, "Llanowar Elves");
    for q in 1..4 { t.0.pl[q].life = 2 }
    kill(&mut t, e);
    assert_eq!(in_hand(&t, 0, "Llanowar Elves"), 1, "nobody can pay: {}", log(&t));
    let e = on(&mut t, 1, "Elvish Mystic");
    kill(&mut t, e);
    assert_eq!(in_hand(&t, 0, "Elvish Mystic"), 0);
}
#[test]
fn zellix() {
    let mut t = start();
    let z = on(&mut t, 0, "Zellix, Sanity Flayer");
    for q in 0..4 { stock(&mut t, q, &["Llanowar Elves", "Elvish Mystic", "Forest", "Forest", "Forest", "Forest"]) }
    use_it(&mut t, z, 0);
    assert_eq!(there(&t, 0, "Horror 1/1"), 1, "one for both: {}", log(&t));
    tapped(&mut t, z).tapped = false;
    use_it(&mut t, z, 0);
}
#[test]
fn mendicant_core() {
    let mut t = start();
    let m = on(&mut t, 0, "Mendicant Core, Guidelight");
    on(&mut t, 0, "Sol Ring");
    t.0.refresh();
    assert_eq!(pt(&t, m), (2, 3));
    cast(&mut t, 0, "Sol Ring", 0);
    assert_eq!(there(&t, 0, "Sol Ring"), 2, "not fast enough for a copy");
}
#[test]
fn tezzeret_master_of_the_bridge() {
    let mut t = start();
    let z = on(&mut t, 0, "Tezzeret, Master of the Bridge");
    for _ in 0..3 { on(&mut t, 0, "Sol Ring"); }
    let k = id(&t, "Krenko, Mob Boss");
    assert_eq!(t.0.spell_cost(0, k, From::Hand(0), 0).mv(), 2);
    use_it(&mut t, z, 0);
    assert_eq!((life(&t, 0), life(&t, 1), life(&t, 3)), (43, 37, 37));
    stock(&mut t, 0, &["Forest", "Sol Ring", "Solemn Simulacrum", "Llanowar Elves", "Skullclamp"]);
    tapped(&mut t, z).charge = 8;
    tapped(&mut t, z).used = 0;
    use_it(&mut t, z, 2);
    assert_eq!((there(&t, 0, "Sol Ring"), there(&t, 0, "Solemn Simulacrum"), there(&t, 0, "Skullclamp"), gone(&t, 0, "Llanowar Elves")), (4, 1, 1, 1), "{}", log(&t));
}
#[test]
fn test_of_endurance() {
    let mut t = start();
    on(&mut t, 0, "Test of Endurance");
    upkeep(&mut t, 0);
    assert!(!t.0.over);
    t.0.pl[0].life = 50;
    upkeep(&mut t, 0);
    assert!(t.0.over);
}
#[test]
fn elspeth_conquers_death() {
    let mut t = start();
    let (a, b) = (on(&mut t, 1, "Protean Hulk"), on(&mut t, 1, "Llanowar Elves"));
    bury(&mut t, 0, "Krenko, Mob Boss");
    let e = enters(&mut t, 0, "Elspeth Conquers Death");
    assert!(t.0.idx(a).is_none() && t.0.idx(b).is_some() && gone(&t, 1, "Protean Hulk") == 1);
    chapter(&mut t, e, 2);
    t.0.settle();
    let (s, p) = (id(&t, "Sol Ring"), id(&t, "Llanowar Elves"));
    assert_eq!((t.0.spell_cost(1, s, From::Hand(0), 0).mv(), t.0.spell_cost(1, p, From::Hand(0), 0).mv(), t.0.spell_cost(0, s, From::Hand(0), 0).mv()), (3, 1, 1));
    chapter(&mut t, e, 3);
    t.0.settle();
    let k = t.0.bf.iter().find(|m| m.card == id(&t, "Krenko, Mob Boss")).expect("back");
    assert_eq!(k.counters, 1, "{}", log(&t));
}
#[test]
fn grima() {
    let mut t = start();
    let g = on(&mut t, 0, "Gríma, Saruman's Footman");
    stock(&mut t, 1, &["Forest", "Llanowar Elves", "Time Stretch", "Forest"]);
    strike(&mut t, 0, &[(g, 1)]);
    assert_eq!(t.0.extra_turns, vec![0, 0], "{}", log(&t));
    assert_eq!(t.0.pl[1].library.len(), 3);
}
#[test]
fn golems_and_artifacts() {
    let mut t = start();
    for _ in 0..3 { on(&mut t, 0, "Sol Ring"); }
    let (g, s) = (id(&t, "Mycosynth Golem"), id(&t, "Solemn Simulacrum"));
    assert_eq!((t.0.spell_cost(0, g, From::Hand(0), 0).mv(), t.0.spell_cost(0, s, From::Hand(0), 0).mv()), (8, 4));
    on(&mut t, 0, "Mycosynth Golem");
    assert_eq!(t.0.spell_cost(0, s, From::Hand(0), 0).mv(), 0);
}
#[test]
fn crawling_sensation() {
    let mut t = start();
    on(&mut t, 0, "Crawling Sensation");
    stock(&mut t, 0, &["Forest", "Forest", "Forest", "Forest", "Forest"]);
    upkeep(&mut t, 0);
    assert_eq!(there(&t, 0, "Insect 1/1 green"), 1, "{}", log(&t));
    let f = on(&mut t, 0, "Forest");
    kill(&mut t, f);
    assert_eq!(there(&t, 0, "Insect 1/1 green"), 1, "only the first time each turn");
}
#[test]
fn the_ten_rings() {
    let mut t = start();
    on(&mut t, 0, "The Ten Rings");
    for _ in 0..20 { on_top(&mut t, 0, "Forest") }
    hold(&mut t, 0, "Forest");
    end(&mut t, 0);
    assert_eq!(hand(&t, 0), 10);
}
#[test]
fn champions_from_beyond() {
    let mut t = start();
    for _ in 0..9 { on_top(&mut t, 0, "Forest") }
    cast(&mut t, 0, "Champions from Beyond", 8);
    let h: Vec<(u32, u8)> = t.0.bf.iter().filter(|m| m.card == id(&t, "Hero 1/1")).map(|m| (m.id, 1)).collect();
    assert_eq!(h.len(), 8);
    attack(&mut t, 0, &h[..3]);
    assert_eq!((hand(&t, 0), life(&t, 1)), (0, 37));
    for x in &h { tapped(&mut t, x.0).tapped = false }
    attack(&mut t, 0, &h);
    assert!(hand(&t, 0) == 1 && !t.0.pl[1].alive, "eight 5/5: {}", log(&t));
}
#[test]
fn riverchurn_monument() {
    let mut t = start();
    let m = on(&mut t, 0, "Riverchurn Monument");
    let n: Vec<usize> = (0..4).map(|q| t.0.pl[q].library.len()).collect();
    use_it(&mut t, m, 0);
    let mut hit = 0;
    for q in 0..4 { let d = n[q] - t.0.pl[q].library.len(); assert!(d == 0 || d == 2); hit += d }
    let _ = hit;
    tapped(&mut t, m).tapped = false;
    let had: Vec<usize> = (0..4).map(|q| t.0.pl[q].gy.len()).collect();
    let n: Vec<usize> = (0..4).map(|q| t.0.pl[q].library.len()).collect();
    use_it(&mut t, m, 1);
    for q in 0..4 { let d = n[q] - t.0.pl[q].library.len(); assert!(d == 0 || d == had[q]) }
    tapped(&mut t, m).tapped = false;
    assert!(!usable(&mut t, m, 1));
}
#[test]
fn flayer_of_loyalties() {
    let mut t = start();
    let e = on(&mut t, 1, "Llanowar Elves");
    lands(&mut t, 2, "Forest", 4);
    sleeps(&mut t, e);
    cast(&mut t, 0, "Flayer of Loyalties", 0);
    let m = perm(&t, e);
    assert!(m.ctrl == 0 && (m.p, m.t) == (10, 10) && !m.tapped && m.kw & HASTE != 0 && m.kw & TRAMPLE != 0, "{}", log(&t));
    attack(&mut t, 0, &[(e, 2)]);
    assert_eq!(there(&t, 2, "Forest"), 2);
}
#[test]
fn lunar_convocation() {
    let mut t = start();
    let c = on(&mut t, 0, "Lunar Convocation");
    end(&mut t, 0);
    assert_eq!((life(&t, 1), there(&t, 0, "Bat 1/1")), (40, 0));
    let mut t = start();
    let _ = c;
    let c = on(&mut t, 0, "Lunar Convocation");
    on_top(&mut t, 0, "Forest");
    t.0.gain(0, 1);
    use_it(&mut t, c, 0);
    end(&mut t, 0);
    assert_eq!((life(&t, 1), there(&t, 0, "Bat 1/1")), (39, 1), "{}", log(&t));
}
#[test]
fn dalkovan_encampment() {
    let mut t = start();
    let d = enters(&mut t, 0, "Dalkovan Encampment");
    assert!(!awake(&t, d));
    on(&mut t, 0, "Swamp");
    let d = enters(&mut t, 0, "Dalkovan Encampment");
    assert!(awake(&t, d));
    use_it(&mut t, d, 0);
    let e = on(&mut t, 0, "Llanowar Elves");
    attack(&mut t, 0, &[(e, 1)]);
    assert_eq!((there(&t, 0, "Warrior 1/1"), life(&t, 1)), (2, 37), "{}", log(&t));
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Warrior 1/1"), 0);
}
#[test]
fn one_ring_to_rule_them_all() {
    let mut t = start();
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    let (a, b) = (on(&mut t, 1, "Protean Hulk"), on(&mut t, 1, "Rakdos, Lord of Riots"));
    let n = t.0.pl[2].library.len();
    let s = enters(&mut t, 0, "One Ring to Rule Them All");
    assert_eq!(n - t.0.pl[2].library.len(), 3, "{}", log(&t));
    chapter(&mut t, s, 2);
    t.0.settle();
    assert!(t.0.idx(k).is_some() && t.0.idx(a).is_none() && t.0.idx(b).is_some());
    t.0.pl[3].gy.clear();
    let c = t.0.pl[1].gy.iter().filter(|&&k| t.0.def(k).types & CREATURE != 0).count() as i32;
    chapter(&mut t, s, 3);
    t.0.settle();
    assert_eq!((life(&t, 1), life(&t, 3)), (40 - c, 40));
}
#[test]
fn ovika() {
    let mut t = start();
    on(&mut t, 0, "Ovika, Enigma Goliath");
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(there(&t, 0, "Phyrexian Goblin 1/1"), 0);
    cast(&mut t, 0, "Doubling Season", 0);
    assert_eq!(there(&t, 0, "Phyrexian Goblin 1/1"), 5, "{}", log(&t));
    assert!(t.0.bf.iter().filter(|m| m.card == id(&t, "Phyrexian Goblin 1/1")).all(|m| m.kw & HASTE != 0));
}
#[test]
fn parhelion() {
    let mut t = start();
    let v = on(&mut t, 0, "Parhelion II");
    let i = at(&t, v);
    t.0.bf[i].crewed = true;
    t.0.refresh();
    attack(&mut t, 0, &[(v, 1)]);
    assert_eq!((there(&t, 0, "Angel 4/4 flying vigilance"), life(&t, 1)), (2, 27), "{}", log(&t));
}
#[test]
fn gilded_drake() {
    let mut t = start();
    let h = on(&mut t, 1, "Protean Hulk");
    let d = enters(&mut t, 0, "Gilded Drake");
    assert_eq!((perm(&t, h).ctrl, perm(&t, d).ctrl), (0, 1), "{}", log(&t));
    let mut t = start();
    let d = enters(&mut t, 0, "Gilded Drake");
    assert!(t.0.idx(d).is_none(), "nothing to exchange it for");
}
#[test]
fn derevi() {
    let mut t = start();
    let l = on(&mut t, 0, "Protean Hulk");
    sleeps(&mut t, l);
    enters(&mut t, 0, "Derevi, Empyrial Tactician");
    assert!(awake(&t, l) || (0..t.0.bf.len()).any(|i| t.0.bf[i].ctrl != 0 && t.0.bf[i].tapped), "{}", log(&t));
}

/// Chapter k of a Saga.
fn chapter(t: &mut T, x: u32, k: i32) { tapped(t, x).charge = k; t.0.lore(x, k); t.0.settle(); t.0.refresh() }

// ---- with rules of their own (src/named3.rs)
#[test]
fn mnemonic_betrayal() {
    let mut t = start();
    for (q, n) in [(1, "Lightning Bolt"), (1, "Forest"), (2, "Llanowar Elves"), (0, "Ponder")] { bury(&mut t, q, n) }
    cast(&mut t, 0, "Mnemonic Betrayal", 0);
    assert!((1..3).all(|q| t.0.pl[q].gy.is_empty()) && in_gy(&t, 0, "Ponder") == 1 && gone(&t, 0, "Mnemonic Betrayal") == 1);
    t.0.pl[0].pool = [0, 9, 0, 0, 0, 0];
    let k = t.0.pl[0].exile.iter().position(|e| e.card == id(&t, "Llanowar Elves")).unwrap();
    assert!(t.0.legal(0, Action::Cast(From::Exile(k), 0)), "blue mana will do");
    t.0.act(0, Action::Cast(From::Exile(k), 0));
    end(&mut t, 0);
    assert_eq!((in_gy(&t, 1, "Lightning Bolt"), in_gy(&t, 1, "Forest"), there(&t, 0, "Llanowar Elves"), t.0.pl[0].exile.len()), (1, 1, 1, 0), "{}", log(&t));
}
#[test]
fn planar_nexus() {
    let mut t = start();
    let n = on(&mut t, 0, "Planar Nexus");
    let f = Filter::try_from("Desert".to_string());
    // (only types that something asks for have a bit)
    let bits = t.0.db.sub_bit("Desert") | t.0.db.sub_bit("Gate");
    assert_eq!(perm(&t, n).subs & bits, bits);
    assert!(f.is_ok() && perm(&t, n).subs & t.0.db.soil_types() == 0);
}
#[test]
fn dollmakers_shop() {
    let mut t = start();
    cast(&mut t, 0, "Dollmaker's Shop", 0);
    let e = on(&mut t, 0, "Llanowar Elves");
    let toy = on(&mut t, 0, "Toy 1/1");
    attack(&mut t, 0, &[(toy, 1)]);
    assert_eq!(there(&t, 0, "Toy 1/1"), 1);
    attack(&mut t, 0, &[(e, 1)]);
    assert_eq!(there(&t, 0, "Toy 1/1"), 2);
    let s = t.0.bf.iter().find(|m| m.card == id(&t, "Dollmaker's Shop")).unwrap().id;
    let c = on(&mut t, 0, "Llanowar Elves");
    tapped(&mut t, c).counters = 1;
    use_it(&mut t, s, 0);
    t.0.refresh();
    assert_eq!((pt(&t, e), pt(&t, c)), ((4, 4), (5, 5)), "{}", log(&t));
}
#[test]
fn yawgmoths_will() {
    let mut t = start();
    for n in ["Forest", "Lightning Bolt", "Llanowar Elves"] { bury(&mut t, 0, n) }
    cast(&mut t, 0, "Yawgmoth's Will", 0);
    assert_eq!(gone(&t, 0, "Yawgmoth's Will"), 1, "it goes there itself");
    t.0.pl[0].land_drops = 1;
    assert!(t.0.legal(0, Action::Land(From::Gy(0))));
    t.0.act(0, Action::Land(From::Gy(0)));
    t.0.pl[0].pool = [9; 6];
    let k = t.0.pl[0].gy.iter().position(|&c| c == id(&t, "Lightning Bolt")).unwrap();
    t.0.act(0, Action::Cast(From::Gy(k), 0));
    assert_eq!((there(&t, 0, "Forest"), gone(&t, 0, "Lightning Bolt")), (1, 1), "{}", log(&t));
    end(&mut t, 0);
    upkeep(&mut t, 1);
    t.0.active = 0;
    let k = t.0.pl[0].gy.iter().position(|&c| c == id(&t, "Llanowar Elves")).unwrap();
    assert!(!t.0.legal(0, Action::Cast(From::Gy(k), 0)));
}
#[test]
fn the_lord_of_pain() {
    let mut t = start();
    on(&mut t, 0, "The Lord of Pain");
    t.0.gain(1, 3);
    assert_eq!(life(&t, 1), 40);
    t.0.active = 1;
    cast(&mut t, 1, "Doubling Season", 0);
    let l: Vec<i32> = (0..4).map(|q| life(&t, q)).collect();
    assert!(l[1] == 40 && l[0] == 40 && l[2] + l[3] == 75, "{l:?} {}", log(&t));
    cast(&mut t, 1, "Doubling Season", 0);
    assert_eq!(l, (0..4).map(|q| life(&t, q)).collect::<Vec<_>>(), "only the first spell");
}
#[test]
fn raptors_and_vindicator() {
    let mut t = start();
    let r = on(&mut t, 0, "Wrathful Raptors");
    let v = on(&mut t, 0, "Phyrexian Vindicator");
    let src = t.0.view(at(&t, r));
    let i = at(&t, r);
    t.0.dmg_perm(i, 3, &View { ctrl: 1, ..src });
    t.0.settle();
    let sum = |t: &T| (0..4).map(|q| life(t, q)).sum::<i32>();
    assert_eq!((sum(&t), life(&t, 0)), (157, 40), "{}", log(&t));
    let i = at(&t, v);
    t.0.dmg_perm(i, 7, &View { ctrl: 1, ..src });
    t.0.settle();
    assert_eq!((sum(&t), perm(&t, v).dmg), (150, 0), "{}", log(&t));
}
#[test]
fn ultima() {
    let mut t = start();
    let u = on(&mut t, 0, "Ultima, Origin of Oblivion");
    let c = on(&mut t, 1, "Command Tower");
    attack(&mut t, 0, &[(u, 1)]);
    t.0.refresh();
    let m = perm(&t, c);
    assert!(m.moon && m.blank, "{}", log(&t));
    let col = Cost { h: (32, 1), ..Cost::default() };
    assert!(t.0.can_pay(1, &col, None, 0) && t.0.mana_available(1) == 1);
    kill(&mut t, u);
    t.0.refresh();
    assert!(perm(&t, c).moon, "as long as the counter is there");
    // {C} is doubled for her player only
    on(&mut t, 0, "Ultima, Origin of Oblivion");
    on(&mut t, 0, "Forest");
    assert_eq!(t.0.mana_available(0), 1);
    on(&mut t, 0, "Planar Nexus");
    assert_eq!(t.0.mana_available(0), 3);
    assert!(t.0.can_pay(0, &Cost { h: (32, 2), ..Cost::default() }, None, 0));
}
#[test]
fn ugins_labyrinth() {
    let mut t = start();
    hold(&mut t, 0, "Railway Brawler");
    let l = enters(&mut t, 0, "Ugin's Labyrinth");
    assert_eq!((t.0.mana_available(0), hand(&t, 0)), (1, 1), "a green card won't do");
    assert!(!usable(&mut t, l, 0));
    let mut t = start();
    hold(&mut t, 0, "Mycosynth Golem");
    let l = enters(&mut t, 0, "Ugin's Labyrinth");
    assert_eq!((t.0.mana_available(0), hand(&t, 0)), (2, 0), "{}", log(&t));
    use_it(&mut t, l, 0);
    assert_eq!((in_hand(&t, 0, "Mycosynth Golem"), t.0.mana_available(0)), (1, 0));
}
#[test]
fn minds_dilation() {
    let mut t = start();
    on(&mut t, 0, "Mind's Dilation");
    stock(&mut t, 1, &["Krenko, Mob Boss", "Forest", "Forest"]);
    t.0.active = 1;
    cast(&mut t, 1, "Sol Ring", 0);
    cast(&mut t, 1, "Sol Ring", 0);
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), t.0.pl[1].library.len()), (1, 2), "{}", log(&t));
}
#[test]
fn mirri() {
    let mut t = start();
    let m = on(&mut t, 0, "Mirri, Weatherlight Duelist");
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Elvish Mystic"));
    for _ in 0..3 { on(&mut t, 1, "Railway Brawler"); }
    attack(&mut t, 0, &[(m, 1), (a, 1), (b, 1)]);
    let blocks = t.0.log.as_ref().unwrap().iter().filter(|l| l.contains(" blocks ")).count();
    assert_eq!(blocks, 1, "{}", log(&t));
    let m = on(&mut t, 0, "Mirri, Weatherlight Duelist");
    let att: Vec<(u32, u8)> = t.0.bf.iter().filter(|x| x.ctrl == 1).map(|x| (x.id, 0)).collect();
    assert!(att.len() > 1);
    t.0.active = 1;
    assert_eq!(t.0.settled(att.clone()).len(), att.len());
    sleeps(&mut t, m);
    assert_eq!(t.0.settled(att).len(), 1);
}
#[test]
fn questing_beast() {
    let mut t = start();
    let q = on(&mut t, 0, "Questing Beast");
    t.0.pl[1].calm = true;
    strike(&mut t, 0, &[(q, 1)]);
    assert_eq!(life(&t, 1), 36, "{}", log(&t));
    let w = on(&mut t, 1, "Tezzeret, Master of the Bridge");
    let v = t.0.view(at(&t, q));
    t.0.emit_n(Ev::HitSelf, v, 1, 4);
    t.0.settle();
    assert_eq!(perm(&t, w).charge, 1, "{}", log(&t));
    let v = t.0.view(at(&t, q));
    t.0.dmg_player(1, 3, &v, false);
    assert_eq!(life(&t, 1), 36, "other damage can be prevented");
}
#[test]
fn ashiok() {
    let mut t = start();
    let a = on(&mut t, 0, "Ashiok, Dream Render");
    stock(&mut t, 1, &["Forest", "Llanowar Elves", "Forest", "Forest", "Forest", "Forest"]);
    bury(&mut t, 2, "Forest");
    bury(&mut t, 0, "Forest");
    use_it(&mut t, a, 0);
    assert!((1..4).all(|q| t.0.pl[q].gy.is_empty()) && in_gy(&t, 0, "Forest") == 1, "{}", log(&t));
    let had = t.0.pl[1].library.len();
    cast(&mut t, 1, "Tiamat", 0);
    assert_eq!((hand(&t, 1), t.0.pl[1].library.len()), (0, had));
    stock(&mut t, 0, &["Forest", "Marang River Regent"]);
    cast(&mut t, 0, "Tiamat", 0);
    assert_eq!(in_hand(&t, 0, "Marang River Regent"), 1, "her own player may");
}
#[test]
fn zenith_chronicler() {
    let mut t = start();
    on(&mut t, 0, "Zenith Chronicler");
    for q in 0..4 { for _ in 0..4 { on_top(&mut t, q, "Forest") } }
    cast(&mut t, 1, "Sol Ring", 0);
    assert_eq!(hand(&t, 0), 0);
    for _ in 0..2 { cast(&mut t, 1, "Camellia, the Seedmiser", 0) }
    assert_eq!((0..4).map(|q| hand(&t, q)).collect::<Vec<_>>(), [1, 0, 1, 1], "{}", log(&t));
}
#[test]
fn mari() {
    let mut t = start();
    let m = on(&mut t, 0, "Mari, the Killing Quill");
    let (a, b) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Goblin 1/1"));
    kill(&mut t, a);
    kill(&mut t, b);
    assert_eq!((gone(&t, 1, "Llanowar Elves"), has(&t, m, DEATHTOUCH)), (1, true));
    on_top(&mut t, 0, "Forest");
    strike(&mut t, 0, &[(m, 2)]);
    assert_eq!(there(&t, 0, "Treasure"), 0, "no card of theirs");
    strike(&mut t, 0, &[(m, 1)]);
    strike(&mut t, 0, &[(m, 1)]);
    assert_eq!((there(&t, 0, "Treasure"), hand(&t, 0)), (2, 1), "one card, one counter: {}", log(&t));
}
#[test]
fn folio_of_fancies() {
    let mut t = start();
    let f = on(&mut t, 0, "Folio of Fancies");
    for q in 0..4 { stock(&mut t, q, &["Forest"; 12]) }
    t.0.pl[0].pool = [0, 0, 0, 0, 0, 4];
    assert!(t.0.legal(0, Action::Ability(f, 0, 2)) && !t.0.legal(0, Action::Ability(f, 0, 3)));
    t.0.act(0, Action::Ability(f, 0, 2));
    assert!((0..4).all(|q| hand(&t, q) == 2));
    tapped(&mut t, f).tapped = false;
    use_it(&mut t, f, 1);
    assert_eq!((t.0.pl[0].gy.len(), t.0.pl[2].gy.len()), (0, 2));
    for _ in 0..9 { hold(&mut t, 1, "Forest"); }
    end(&mut t, 1);
    assert_eq!(hand(&t, 1), 11);
}
#[test]
fn nalfeshnee() {
    let mut t = start();
    on(&mut t, 0, "Nalfeshnee");
    let k = id(&t, "Railway Brawler");
    let until = t.0.turn;
    t.0.pl[0].exile.push(Playable { card: k, until, burn: 0, free: false, owner: 0, any: false, by: 0 });
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Cast(From::Exile(0), 0));
    t.0.settle();
    assert_eq!(there(&t, 0, "Railway Brawler"), 2, "{}", log(&t));
    assert_eq!(t.0.bf.iter().filter(|m| m.card == k && m.kw & HASTE != 0).count(), 1);
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Railway Brawler"), 1);
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(there(&t, 0, "Llanowar Elves"), 1, "not from hand");
}
#[test]
fn river_of_tears() {
    let mut t = start();
    on(&mut t, 0, "River of Tears");
    let (u, b) = (Cost { c: [0, 1, 0, 0, 0], ..Cost::default() }, Cost { c: [0, 0, 1, 0, 0], ..Cost::default() });
    assert!(t.0.can_pay(0, &u, None, 0) && !t.0.can_pay(0, &b, None, 0));
    enters(&mut t, 0, "Dalkovan Encampment");
    assert!(t.0.can_pay(0, &u, None, 0), "put there isn't played");
    let f = hold(&mut t, 0, "Dalkovan Encampment");
    t.0.act(0, Action::Land(f));
    assert!(!t.0.can_pay(0, &u, None, 0) && t.0.can_pay(0, &b, None, 0));
}
#[test]
fn appa_and_the_extortionist() {
    let mut t = start();
    let e = on(&mut t, 1, "Protean Hulk");
    let x = enters(&mut t, 0, "Aerial Extortionist");
    let _ = x;
    assert!(t.0.idx(e).is_none() && t.0.pl[1].exile.len() == 1);
    on_top(&mut t, 0, "Forest");
    t.0.active = 1;
    t.0.pl[1].pool = [0, 0, 0, 0, 3, 0];
    assert!(!t.0.legal(1, Action::Cast(From::Exile(0), 0)), "for its own cost");
    t.0.pl[1].pool = [9; 6];
    t.0.act(1, Action::Cast(From::Exile(0), 0));
    assert_eq!((there(&t, 1, "Protean Hulk"), hand(&t, 0)), (1, 1), "{}", log(&t));
    let mut t = start();
    let s = on(&mut t, 0, "Solemn Simulacrum");
    lands(&mut t, 0, "Plains", 2);
    enters(&mut t, 0, "Appa, Steadfast Guardian");
    assert!(t.0.idx(s).is_none(), "{}", log(&t));
    t.0.pl[0].pool = [0, 0, 0, 0, 0, 2];
    t.0.act(0, Action::Cast(From::Exile(0), 0));
    assert_eq!((there(&t, 0, "Solemn Simulacrum"), there(&t, 0, "Ally 1/1")), (1, 1), "{}", log(&t));
}
#[test]
fn weathered_sentinels() {
    let mut t = start();
    let s = on(&mut t, 0, "Weathered Sentinels");
    let e = on(&mut t, 1, "Llanowar Elves");
    t.0.active = 0;
    assert!(!t.0.can_attack(&t.0.bf[at(&t, s)]));
    attack(&mut t, 1, &[(e, 0)]);
    end(&mut t, 1);
    t.0.active = 0;
    upkeep(&mut t, 0);
    let m = perm(&t, s).clone();
    assert!(t.0.can_attack(&m) && t.0.may_attack(&m, 1) && !t.0.may_attack(&m, 2));
    attack(&mut t, 0, &[(s, 1)]);
    assert_eq!(life(&t, 1), 35, "{}", log(&t));
}
#[test]
fn nowhere_to_run() {
    let mut t = start();
    let a = on(&mut t, 1, "Llanowar Elves");
    let b = on(&mut t, 1, "Ovika, Enigma Goliath");
    let i = at(&t, b);
    t.0.bf[i].tkw |= HEXPROOF;
    t.0.refresh();
    enters(&mut t, 0, "Nowhere to Run");
    t.0.refresh();
    assert!(t.0.idx(a).is_none() || pt(&t, b) == (3, 3), "{}", log(&t));
    let i = at(&t, b);
    assert!(!has(&t, b, HEXPROOF) && t.0.ward_of(i).is_none() && t.0.targetable(i, 2) && life(&t, 0) == 40);
    let o = on(&mut t, 0, "Sovereign Okinec Ahau");
    assert!(t.0.ward_of(at(&t, o)).is_some());
}
#[test]
fn foyer_and_glimmer() {
    let mut t = start();
    cast(&mut t, 0, "Charred Foyer", 0);
    stock(&mut t, 0, &["Doubling Season", "Forest", "Forest"]);
    upkeep(&mut t, 0);
    assert_eq!(t.0.pl[0].exile.len(), 1);
    assert!(!t.0.legal(0, Action::Cast(From::Exile(0), OFFERED)));
    let s = t.0.bf.iter().find(|m| m.card == id(&t, "Charred Foyer")).unwrap().id;
    let v = t.0.view(at(&t, s));
    let a = &t.0.def(id(&t, "Charred Foyer")).r.act[0];
    assert_eq!(t.0.act_cost(0, a, v, 0).mv(), 6);
    on(&mut t, 0, "Inquisitive Glimmer");
    assert_eq!(t.0.act_cost(0, a, v, 0).mv(), 5);
    use_it(&mut t, s, 0);
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), OFFERED)), "{}", log(&t));
    t.0.act(0, Action::Cast(From::Exile(0), OFFERED));
    assert_eq!(there(&t, 0, "Doubling Season"), 1);
}
#[test]
fn fraying_sanity() {
    let mut t = start();
    enters(&mut t, 0, "Fraying Sanity");
    let q = (1..4).find(|&q| t.0.bf.iter().any(|m| m.mark == Some(q))).expect("somebody");
    for x in 1..4 { stock(&mut t, x, &["Forest"; 9]) }
    kill_cards(&mut t, q, 3);
    end(&mut t, 2);
    assert_eq!(t.0.pl[q as usize].library.len(), 6, "{}", log(&t));
    let o = (1..4).find(|&x| x != q).unwrap();
    assert_eq!(t.0.pl[o as usize].library.len(), 9);
}
fn kill_cards(t: &mut T, q: u8, n: usize) { for _ in 0..n { let l = on(t, q, "Forest"); kill(t, l) } }
#[test]
fn irma() {
    let mut t = start();
    let i = on(&mut t, 0, "Irma, Part-Time Mutant");
    let h = on(&mut t, 0, "Protean Hulk");
    let combat = |t: &mut T| { let v = t.0.card_view(id(t, "Forest"), 0); t.0.emit(Ev::Combat, v, 0); t.0.settle(); t.0.refresh() };
    combat(&mut t);
    assert_eq!(pt(&t, i), (7, 7), "{}", log(&t));
    kill(&mut t, h);
    let b = on(&mut t, 0, "Bloodthirster");
    let _ = b;
    combat(&mut t);
    assert_eq!((pt(&t, i), has(&t, i, FLYING)), ((8, 8), true), "she still has the ability: {}", log(&t));
    kill(&mut t, i);
    assert_eq!(in_gy(&t, 0, "Irma, Part-Time Mutant"), 1);
}
#[test]
fn okinec_ahau() {
    let mut t = start();
    let o = on(&mut t, 0, "Sovereign Okinec Ahau");
    let e = on(&mut t, 0, "Llanowar Elves");
    tapped(&mut t, e).counters = 2;
    t.0.refresh();
    attack(&mut t, 0, &[(o, 1)]);
    assert_eq!((pt(&t, e), pt(&t, o)), ((5, 5), (3, 4)), "{}", log(&t));
}
#[test]
fn sunspine_lynx() {
    let mut t = start();
    lands(&mut t, 1, "Command Tower", 2);
    lands(&mut t, 0, "Forest", 3);
    t.0.pl[1].calm = true;
    enters(&mut t, 0, "Sunspine Lynx");
    assert_eq!((life(&t, 0), life(&t, 1)), (40, 38), "{}", log(&t));
    t.0.gain(0, 5);
    assert_eq!(life(&t, 0), 40);
}
#[test]
fn yao_guai() {
    let mut t = start();
    let (a, b, c) = (on(&mut t, 1, "Sol Ring"), on(&mut t, 2, "Lightning Greaves"), on(&mut t, 1, "Doubling Season"));
    let own = on(&mut t, 0, "Sol Ring");
    cast(&mut t, 0, "Rampaging Yao Guai", 3);
    assert!([a, b].iter().all(|&x| t.0.idx(x).is_none()) && t.0.idx(c).is_some() && t.0.idx(own).is_some(), "{}", log(&t));
    let y = t.0.bf.iter().find(|m| m.card == id(&t, "Rampaging Yao Guai")).unwrap().id;
    assert_eq!(pt(&t, y), (5, 5));
}
#[test]
fn firebending_student() {
    let mut t = start();
    let s = on(&mut t, 0, "Firebending Student");
    cast(&mut t, 0, "Ponder", 0);
    t.0.active = 0;
    t.0.phase = Phase::Combat;
    t.0.combat(&[(s, 1)]);
    assert!(said(&t, "adds 2 red mana"), "{}", log(&t));
}
#[test]
fn planetarium() {
    let mut t = start();
    let p = on(&mut t, 0, "Planetarium of Wan Shi Tong");
    stock(&mut t, 0, &["Krenko, Mob Boss"; 6]);
    use_it(&mut t, p, 0);
    assert_eq!(there(&t, 0, "Krenko, Mob Boss"), 1, "{}", log(&t));
    tapped(&mut t, p).tapped = false;
    use_it(&mut t, p, 0);
    assert_eq!(there(&t, 0, "Krenko, Mob Boss"), 1, "once each turn");
}
#[test]
fn angel_of_destiny() {
    let mut t = start();
    let a = on(&mut t, 0, "Angel of Destiny");
    t.0.pl[0].life = 52;
    let (i, v) = (at(&t, a), t.0.view(at(&t, a)));
    let _ = i;
    t.0.dmg_player(1, 4, &v, true);
    t.0.settle();
    t.0.pl[0].life = 56;
    end(&mut t, 0);
    assert!(t.0.pl[1].alive, "hit without an attack");
    t.0.active = 0;
    attack(&mut t, 0, &[(a, 2)]);
    end(&mut t, 0);
    assert!(t.0.pl[1].alive && !t.0.pl[2].alive, "{}", log(&t));
}
#[test]
fn brimaz() {
    let mut t = start();
    let b = on(&mut t, 0, "Brimaz, King of Oreskos");
    attack(&mut t, 0, &[(b, 1)]);
    assert_eq!((there(&t, 0, "Cat Soldier 1/1"), life(&t, 1)), (1, 36), "{}", log(&t));
    let mut t = start();
    on(&mut t, 0, "Brimaz, King of Oreskos");
    let e = on(&mut t, 1, "Krenko, Mob Boss");
    attack(&mut t, 1, &[(e, 0)]);
    assert_eq!(there(&t, 0, "Cat Soldier 1/1"), 1, "{}", log(&t));
    assert!(t.0.idx(e).is_none() && life(&t, 0) == 40);
}
#[test]
fn oni_and_master() {
    let mut t = start();
    let o = on(&mut t, 0, "Silent-Blade Oni");
    hold(&mut t, 1, "Krenko, Mob Boss");
    hold(&mut t, 1, "Forest");
    strike(&mut t, 0, &[(o, 1)]);
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), hand(&t, 1)), (1, 1), "{}", log(&t));
    assert_eq!(perm(&t, t.0.bf.iter().find(|m| m.card == id(&t, "Krenko, Mob Boss")).unwrap().id).owner, 1);
    let c = id(&t, "Silent-Blade Oni");
    assert_eq!(t.0.spell_cost(0, c, From::Hand(0), SNEAK).mv(), 6);
    let m = on(&mut t, 0, "Silver-Fur Master");
    assert_eq!((t.0.spell_cost(0, c, From::Hand(0), SNEAK).mv(), pt(&t, o), pt(&t, m)), (5, (7, 6), (2, 2)));
}
#[test]
fn liliana_of_the_veil() {
    let mut t = start();
    let l = on(&mut t, 0, "Liliana of the Veil");
    for q in 0..4 { hold(&mut t, q, "Forest"); }
    use_it(&mut t, l, 0);
    assert!((0..4).all(|q| hand(&t, q) == 0));
    lands(&mut t, 1, "Forest", 4);
    on(&mut t, 1, "Protean Hulk");
    tapped(&mut t, l).charge = 6;
    tapped(&mut t, l).used = 0;
    use_it(&mut t, l, 2);
    let n = t.0.bf.iter().filter(|m| m.ctrl == 1).count();
    assert!((1..5).contains(&n), "{n} {}", log(&t));
}
#[test]
fn radagast() {
    let mut t = start();
    on(&mut t, 0, "Radagast of Rhosgobel");
    let s = id(&t, "Solemn Simulacrum");
    assert!(t.0.casts_late(0, s) && t.0.spell_cost(0, s, From::Hand(0), 0).mv() == 2);
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert!(!t.0.casts_late(0, s) && t.0.spell_cost(0, s, From::Hand(0), 0).mv() == 4);
}
#[test]
fn rivaz_and_paragon() {
    let mut t = start();
    on(&mut t, 0, "Rivaz of the Claw");
    bury(&mut t, 0, "Ancient Bronze Dragon");
    bury(&mut t, 0, "Llanowar Elves");
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Gy(1), 0)));
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    let d = t.0.bf.iter().find(|m| m.card == id(&t, "Ancient Bronze Dragon")).unwrap().id;
    kill(&mut t, d);
    assert_eq!(gone(&t, 0, "Ancient Bronze Dragon"), 1, "{}", log(&t));
    let mut t = start();
    on(&mut t, 0, "Serra Paragon");
    bury(&mut t, 0, "Forest");
    bury(&mut t, 0, "Llanowar Elves");
    t.0.pl[0].land_drops = 2;
    t.0.act(0, Action::Land(From::Gy(0)));
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)), "one card each turn");
    let f = t.0.bf.iter().find(|m| m.card == id(&t, "Forest")).unwrap().id;
    kill(&mut t, f);
    assert_eq!((gone(&t, 0, "Forest"), life(&t, 0)), (1, 42), "{}", log(&t));
}
#[test]
fn vnwxt() {
    let mut t = start();
    on(&mut t, 0, "Vnwxt, Verbose Host");
    for _ in 0..20 { on_top(&mut t, 0, "Forest") }
    t.0.draw(0, 1);
    assert_eq!(hand(&t, 0), 1);
    for _ in 0..3 { t.0.active = 0; upkeep(&mut t, 0); t.0.lose_life_now(1, 1) }
    let n = hand(&t, 0);
    t.0.draw(0, 2);
    assert_eq!(hand(&t, 0), n + 4, "{}", log(&t));
}
#[test]
fn gluntch() {
    let mut t = start();
    on(&mut t, 0, "Gluntch, the Bestower");
    on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 1, "Llanowar Elves");
    end(&mut t, 0);
    let grown = t.0.bf.iter().filter(|m| m.counters == 2).count();
    let gold = (0..4).map(|q| there(&t, q, "Treasure")).sum::<usize>();
    assert!(gold == 2 && (0..4).map(|q| hand(&t, q)).sum::<usize>() == 1 && grown <= 1, "{}", log(&t));
    assert!(hand(&t, 0) == 1, "its player with no cards takes the card");
}
#[test]
fn world_at_war() {
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    for q in 1..4 { t.0.pl[q].life = 40 }
    cast(&mut t, 0, "World at War", 0);
    t.0.active = 0;
    t.0.finish_turn();
    let n = t.0.log.as_ref().unwrap().iter().filter(|l| l.contains("attack ") && l.contains("Llanowar Elves")).count();
    assert_eq!(n, 2, "{}", log(&t));
    let _ = e;
    assert_eq!(t.0.pl[0].suspended.len(), 1, "rebound");
}
#[test]
fn abdel_adrian() {
    let mut t = start();
    let g = on(&mut t, 0, "Goblin 1/1");
    let c = on(&mut t, 0, "Solemn Simulacrum");
    tapped(&mut t, c).counters = 0;
    let s = on(&mut t, 0, "Skullclamp");
    person(&mut t, 0);
    let a = enters(&mut t, 0, "Abdel Adrian, Gorion's Ward");
    let n = there(&t, 0, "Soldier 1/1");
    assert_eq!(n, [g, c, s].iter().filter(|&&x| t.0.idx(x).is_none()).count());
    kill(&mut t, a);
    assert_eq!(there(&t, 0, "Solemn Simulacrum"), 1);
}
#[test]
fn winter_moon() {
    let mut t = start();
    on(&mut t, 1, "Winter Moon");
    let all = [on(&mut t, 0, "Command Tower"), on(&mut t, 0, "Planar Nexus"), on(&mut t, 0, "Forest"), on(&mut t, 0, "Forest")];
    for x in all { sleeps(&mut t, x) }
    upkeep(&mut t, 0);
    assert_eq!(all.iter().map(|&x| awake(&t, x)).collect::<Vec<_>>(), [true, false, true, true]);
}
#[test]
fn master_of_ceremonies() {
    let mut t = start();
    on(&mut t, 0, "Master of Ceremonies");
    for q in 0..4 { stock(&mut t, q, &["Forest"; 9]) }
    upkeep(&mut t, 0);
    let mine = there(&t, 0, "Treasure") + there(&t, 0, "Citizen 1/1 GW") + hand(&t, 0) - 1;
    let theirs: usize = (1..4).map(|q| there(&t, q, "Treasure") + there(&t, q, "Citizen 1/1 GW") + hand(&t, q as usize)).sum();
    assert_eq!((mine, theirs), (3, 3), "{}", log(&t));
}
#[test]
fn yenna() {
    let mut t = start();
    let y = on(&mut t, 0, "Yenna, Redtooth Regent");
    on(&mut t, 0, "Doubling Season");
    use_it(&mut t, y, 0);
    assert_eq!(there(&t, 0, "Doubling Season"), 3, "Doubling Season doubles its own copy: {}", log(&t));
    tapped(&mut t, y).tapped = false;
    assert!(!usable(&mut t, y, 0), "it has a namesake now");
    let e = on(&mut t, 0, "Llanowar Elves");
    let a = on(&mut t, 0, "Unquestioned Authority");
    let i = at(&t, a);
    t.0.bf[i].attached = e;
    for _ in 0..4 { on_top(&mut t, 0, "Forest") }
    use_it(&mut t, y, 0);
    assert!(awake(&t, y) && there(&t, 0, "Unquestioned Authority") > 1, "{}", log(&t));
}
#[test]
fn keen_duelist() {
    let mut t = start();
    on(&mut t, 0, "Keen Duelist");
    stock(&mut t, 0, &["Protean Hulk", "Forest"]);
    for q in 1..4 { stock(&mut t, q, &["Sol Ring", "Forest"]) }
    upkeep(&mut t, 0);
    assert_eq!((life(&t, 0), (1..4).map(|q| life(&t, q)).sum::<i32>()), (39, 113), "{}", log(&t));
    assert_eq!(in_hand(&t, 0, "Protean Hulk"), 1);
}
#[test]
fn tiamat() {
    let mut t = start();
    stock(&mut t, 0, &["Tiamat", "Forest", "Marang River Regent", "Ancient Bronze Dragon", "Marang River Regent", "Marang River Regent"]);
    cast(&mut t, 0, "Tiamat", 0);
    assert_eq!((in_hand(&t, 0, "Tiamat"), in_hand(&t, 0, "Marang River Regent"), hand(&t, 0)), (0, 1, 2), "{}", log(&t));
}
#[test]
fn lavinia() {
    let mut t = start();
    on(&mut t, 0, "Lavinia, Azorius Renegade");
    lands(&mut t, 1, "Forest", 3);
    assert!(can(&mut t, 1, "Lightning Greaves", 0) && !can(&mut t, 1, "Doubling Season", 0) && can(&mut t, 1, "Protean Hulk", 0) && can(&mut t, 0, "Doubling Season", 0));
}
#[test]
fn thief_of_sanity() {
    let mut t = start();
    let s = on(&mut t, 0, "Thief of Sanity");
    stock(&mut t, 1, &["Forest", "Krenko, Mob Boss", "Forest", "Forest"]);
    strike(&mut t, 0, &[(s, 1)]);
    assert_eq!((t.0.pl[0].exile.len(), in_gy(&t, 1, "Forest"), t.0.pl[1].library.len()), (1, 2, 1), "{}", log(&t));
}
#[test]
fn mutable_explorer() {
    let mut t = start();
    enters(&mut t, 0, "Mutable Explorer");
    let m = t.0.bf.iter().find(|m| m.types & LAND != 0).unwrap().id;
    assert!(!awake(&t, m) && t.0.view(at(&t, m)).token);
    tapped(&mut t, m).tapped = false;
    use_it(&mut t, m, 0);
    t.0.refresh();
    assert_eq!(pt(&t, m), (2, 2));
    assert!(perm(&t, m).types == LAND | CREATURE && perm(&t, m).subs & t.0.db.sub_bit("Goblin") != 0);
}
#[test]
fn whispering_madness() {
    let mut t = start();
    let e = on(&mut t, 0, "Zellix, Sanity Flayer");
    for q in 0..4 { stock(&mut t, q, &["Forest"; 30]) }
    for _ in 0..3 { hold(&mut t, 1, "Forest"); }
    cast(&mut t, 0, "Whispering Madness", 0);
    assert_eq!((hand(&t, 0), hand(&t, 1), gone(&t, 0, "Whispering Madness")), (3, 3, 1), "{}", log(&t));
    hold(&mut t, 2, "Forest");
    strike(&mut t, 0, &[(e, 1)]);
    assert_eq!((hand(&t, 0), hand(&t, 3), gone(&t, 0, "Whispering Madness")), (4, 4, 1), "{}", log(&t));
    let mut t = start();
    cast(&mut t, 0, "Whispering Madness", 0);
    assert_eq!(in_gy(&t, 0, "Whispering Madness"), 1, "nobody to encode it on");
}
#[test]
fn eluge() {
    let mut t = start();
    lands(&mut t, 0, "Forest", 1);
    lands(&mut t, 0, "Island", 2);
    let e = enters(&mut t, 0, "Eluge, the Shoreless Sea");
    t.0.refresh();
    assert_eq!(pt(&t, e), (3, 3), "{}", log(&t));
    let (p, b) = (id(&t, "Ponder"), id(&t, "Lightning Bolt"));
    assert_eq!((t.0.spell_cost(0, p, From::Hand(0), 0).mv(), t.0.spell_cost(0, b, From::Hand(0), 0).mv()), (0, 1));
    cast(&mut t, 0, "Faithless Looting", 0);
    assert_eq!(t.0.spell_cost(0, p, From::Hand(0), 0).mv(), 1);
}
#[test]
fn abyssal_harvester() {
    let mut t = start();
    let h = on(&mut t, 0, "Abyssal Harvester");
    bury(&mut t, 1, "Railway Brawler");
    assert!(!usable(&mut t, h, 0), "it has lain there before");
    let k = on(&mut t, 1, "Protean Hulk");
    kill(&mut t, k);
    use_it(&mut t, h, 0);
    assert_eq!((there(&t, 0, "Protean Hulk"), gone(&t, 1, "Protean Hulk")), (1, 1), "{}", log(&t));
    tapped(&mut t, h).tapped = false;
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    kill(&mut t, k);
    use_it(&mut t, h, 0);
    assert_eq!((there(&t, 0, "Protean Hulk"), there(&t, 0, "Krenko, Mob Boss")), (0, 1), "{}", log(&t));
}
#[test]
fn kess() {
    let mut t = start();
    on(&mut t, 0, "Kess, Dissident Mage");
    bury(&mut t, 0, "Ponder");
    bury(&mut t, 0, "Lightning Bolt");
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    assert_eq!(gone(&t, 0, "Ponder"), 1, "{}", log(&t));
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)));
}
#[test]
fn tree_of_redemption() {
    let mut t = start();
    let r = on(&mut t, 0, "Tree of Redemption");
    t.0.pl[0].life = 5;
    use_it(&mut t, r, 0);
    t.0.refresh();
    assert_eq!((life(&t, 0), pt(&t, r)), (13, (0, 5)));
}
#[test]
fn eiganjo_castle() {
    let mut t = start();
    let c = on(&mut t, 0, "Eiganjo Castle");
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    use_it(&mut t, c, 0);
    let v = t.0.view(at(&t, k));
    let i = at(&t, k);
    t.0.dmg_perm(i, 3, &View { ctrl: 1, ..v });
    assert_eq!(perm(&t, k).dmg, 1, "{}", log(&t));
    t.0.dmg_perm(i, 1, &View { ctrl: 1, ..v });
    assert_eq!(perm(&t, k).dmg, 2);
}
#[test]
fn ezuri() {
    let mut t = start();
    lands(&mut t, 0, "Forest", 3);
    let e = on(&mut t, 0, "Llanowar Elves");
    tapped(&mut t, e).counters = 1;
    for _ in 0..4 { on_top(&mut t, 0, "Forest") }
    enters(&mut t, 0, "Ezuri, Stalker of Spheres");
    assert_eq!((perm(&t, e).counters, hand(&t, 0)), (3, 2), "{}", log(&t));
}
#[test]
fn chain_of_smog() {
    let mut t = start();
    for q in 1..4 { for _ in 0..3 { hold(&mut t, q, "Forest"); } }
    cast(&mut t, 0, "Chain of Smog", 0);
    let n: usize = (1..4).map(|q| hand(&t, q)).sum();
    assert!(n <= 5, "it is sent on: {}", log(&t));
}
#[test]
fn spider_punk() {
    let mut t = start();
    let s = enters(&mut t, 0, "Spider-Punk");
    assert!(perm(&t, s).counters == 1 || has(&t, s, HASTE), "{}", log(&t));
    t.0.pl[1].calm = true;
    let v = t.0.view(at(&t, s));
    t.0.dmg_player(1, 3, &v, false);
    assert_eq!(life(&t, 1), 37);
}
#[test]
fn master_biomancer() {
    let mut t = start();
    on(&mut t, 0, "Master Biomancer");
    let (a, b) = (enters(&mut t, 0, "Llanowar Elves"), enters(&mut t, 1, "Llanowar Elves"));
    t.0.refresh();
    let m = t.0.db.sub_bit("Mutant");
    assert_eq!((pt(&t, a), perm(&t, a).subs & m != 0, pt(&t, b), perm(&t, b).subs & m != 0), ((3, 3), true, (1, 1), false));
}
#[test]
fn rottenmouth_viper() {
    let mut t = start();
    on(&mut t, 0, "Goblin 1/1");
    on(&mut t, 0, "Goblin 1/1");
    let c = id(&t, "Rottenmouth Viper");
    assert_eq!(t.0.spell_cost(0, c, From::Hand(0), 2).mv(), 4);
    assert!(!can(&mut t, 0, "Rottenmouth Viper", 3));
    cast(&mut t, 0, "Rottenmouth Viper", 2);
    assert_eq!(there(&t, 0, "Goblin 1/1"), 0);
    assert!((1..4).all(|q| life(&t, q) == 36), "{}", log(&t));
    let v = t.0.bf.iter().find(|m| m.card == c).unwrap().id;
    let e = on(&mut t, 2, "Llanowar Elves");
    attack(&mut t, 0, &[(v, 1)]);
    assert!(life(&t, 3) == 28 && (t.0.idx(e).is_none() || life(&t, 2) == 28), "{}", log(&t));
}

// ---- the third batch
fn mana(t: &mut T, p: u8, n: i32) { t.0.pl[p as usize].pool = [n; 6] }
/// Player p's hand is this card alone, the mana is there; a spell of `by`'s is cast.
fn answered(t: &mut T, by: u8, spell: &str) { mana(t, by, 9); let f = hold(t, by, spell); t.0.active = by; t.0.act(by, Action::Cast(f, 0)); t.0.settle() }
#[test]
fn flesh_duplicate() {
    let mut t = start();
    on(&mut t, 1, "Protean Hulk");
    enters(&mut t, 0, "Flesh Duplicate");
    let i = t.0.bf.iter().position(|m| m.ctrl == 0).unwrap();
    let x = t.0.bf[i].id;
    assert_eq!((pt(&t, x), t.0.kind_on(&t.0.bf[i], crate::db::Counted::of("time"))), ((6, 6), 3), "{}", log(&t));
    upkeep(&mut t, 1);
    for _ in 0..2 { upkeep(&mut t, 0) }
    assert!(t.0.idx(x).is_some(), "{}", log(&t));
    upkeep(&mut t, 0);
    assert!(t.0.idx(x).is_none() && in_gy(&t, 0, "Flesh Duplicate") == 1, "{}", log(&t));
}
#[test]
fn machine_gods_effigy() {
    let mut t = start();
    on(&mut t, 1, "Krenko, Mob Boss");
    let e = enters(&mut t, 0, "Machine God's Effigy");
    let m = perm(&t, e).clone();
    assert!(m.types == ARTIFACT && m.card == id(&t, "Krenko, Mob Boss"), "{}", log(&t));
    let u = Cost { c: [0, 1, 0, 0, 0], ..Cost::default() };
    assert!(t.0.can_pay(0, &u, None, 0), "an artifact isn't summoning sick");
    let mut t = start();
    let e = enters(&mut t, 0, "Machine God's Effigy");
    assert!(perm(&t, e).types == ARTIFACT && t.0.can_pay(0, &u, None, 0) && t.0.mana_available(0) == 1);
}
#[test]
fn fire_covenant() {
    let mut t = start();
    let (a, b, own) = (on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 2, "Llanowar Elves"), on(&mut t, 0, "Llanowar Elves"));
    cast(&mut t, 0, "Fire Covenant", 4);
    assert!(t.0.idx(a).is_none() && t.0.idx(b).is_none() && t.0.idx(own).is_some() && life(&t, 0) == 36, "{}", log(&t));
}
#[test]
fn wrenn_and_realmbreaker() {
    let mut t = start();
    let w = on(&mut t, 0, "Wrenn and Realmbreaker");
    let l = on(&mut t, 0, "Forest");
    assert!(t.0.can_pay(0, &Cost { c: [0, 0, 1, 0, 0], ..Cost::default() }, None, 0));
    use_it(&mut t, w, 0);
    t.0.refresh();
    assert_eq!((pt(&t, l), has(&t, l, HEXPROOF)), ((3, 3), true), "{}", log(&t));
    end(&mut t, 0);
    upkeep(&mut t, 1);
    t.0.refresh();
    assert_eq!(pt(&t, l), (3, 3), "until your next turn");
    end(&mut t, 1);
    upkeep(&mut t, 0);
    t.0.refresh();
    assert!(perm(&t, l).types & CREATURE == 0 && !has(&t, l, HEXPROOF));
    tapped(&mut t, w).charge = 7;
    use_it(&mut t, w, 2);
    for n in ["Forest", "Llanowar Elves", "Ponder"] { bury(&mut t, 0, n) }
    t.0.pl[0].land_drops = 1;
    mana(&mut t, 0, 9);
    let c = |k: usize| t.0.legal(0, Action::Cast(From::Gy(k), 0));
    assert_eq!((t.0.legal(0, Action::Land(From::Gy(1))), c(2), c(3)), (true, true, false), "{:?} {}", t.0.pl[0].gy.iter().map(|&k| t.0.db.cards[k as usize].name.clone()).collect::<Vec<_>>(), log(&t));
    t.0.act(0, Action::Cast(From::Gy(2), 0));
    assert_eq!(there(&t, 0, "Llanowar Elves"), 1);
}
#[test]
fn flickers_until_the_end_step() {
    let mut t = start();
    let e = on(&mut t, 0, "Solemn Simulacrum");
    let _ = e;
    cast(&mut t, 0, "Teferi's Time Twist", 0);
    assert_eq!(there(&t, 0, "Solemn Simulacrum"), 0, "{}", log(&t));
    end(&mut t, 0);
    let m = t.0.bf.iter().find(|m| m.card == id(&t, "Solemn Simulacrum")).expect("back");
    assert_eq!(m.counters, 1, "{}", log(&t));
    let mut t = start();
    let (g, l) = (on(&mut t, 0, "Goblin 1/1"), on(&mut t, 0, "Liliana of the Veil"));
    on(&mut t, 0, "Solemn Simulacrum");
    tapped(&mut t, l).charge = 1;
    cast(&mut t, 0, "Semester's End", 0);
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Solemn Simulacrum") + there(&t, 0, "Liliana of the Veil"), 2, "{}", log(&t));
    if let Some(w) = t.0.bf.iter().find(|m| m.card == id(&t, "Liliana of the Veil") && m.id != l) { assert_eq!(w.charge, 4) }
    let _ = g;
}
#[test]
fn laezels_acrobatics() {
    for seed in 0..6 {
        let mut t = start();
        t.0.rng = Rng(seed * 977 + 5);
        on(&mut t, 0, "Solemn Simulacrum");
        let g = on(&mut t, 0, "Goblin 1/1");
        lands(&mut t, 0, "Forest", 1);
        cast(&mut t, 0, "Lae'zel's Acrobatics", 0);
        assert!(there(&t, 0, "Solemn Simulacrum") == 0 && t.0.idx(g).is_some(), "{}", log(&t));
        end(&mut t, 0);
        assert_eq!(there(&t, 0, "Solemn Simulacrum"), 1);
    }
}
#[test]
fn gauntlet_and_gates() {
    let mut t = start();
    let g = enters(&mut t, 0, "Gauntlet of Power");
    let c = perm(&t, g).chosen;
    assert_eq!(c.count_ones(), 1, "{}", log(&t));
    tapped(&mut t, g).chosen = 16;
    let e = on(&mut t, 1, "Llanowar Elves");
    on(&mut t, 1, "Forest");
    on(&mut t, 0, "Command Tower");
    t.0.refresh();
    assert_eq!((pt(&t, e), t.0.mana_available(1), t.0.mana_available(0)), ((2, 2), 3, 1), "basic lands of everybody");
    let mut t = start();
    let g = enters(&mut t, 0, "Gond Gate");
    assert!(awake(&t, g) && !t.0.can_pay(0, &Cost { c: [0, 1, 0, 0, 0], ..Cost::default() }, None, 0));
    let p = enters(&mut t, 0, "Planar Nexus");
    assert!(awake(&t, p) && t.0.mana_available(0) == 2);
}
#[test]
fn bloodsoaked_insight() {
    let mut t = start();
    let c = id(&t, "Bloodsoaked Insight");
    assert_eq!(t.0.spell_cost(0, c, From::Hand(0), 0).mv(), 7);
    t.0.lose_life_now(1, 3);
    t.0.lose_life_now(0, 2);
    assert_eq!(t.0.spell_cost(0, c, From::Hand(0), 0).mv(), 4);
    for q in 1..4 { stock(&mut t, q, &["Llanowar Elves"; 9]) }
    cast(&mut t, 0, "Bloodsoaked Insight", 0);
    assert_eq!(t.0.pl[0].exile.len(), 3);
    let now = t.0.turn;
    assert!(t.0.pl[0].exile.iter().all(|e| e.until == now + 4 && e.any));
}
#[test]
fn sundial_ends_the_turn() {
    let mut t = start();
    let s = on(&mut t, 0, "Sundial of the Infinite");
    t.0.active = 1;
    assert!(!usable(&mut t, s, 0));
    t.0.active = 0;
    assert!(usable(&mut t, s, 0));
}
#[test]
fn witch_king() {
    let mut t = start();
    let w = on(&mut t, 0, "Witch-king of Angmar");
    let (a, b, c) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 2, "Llanowar Elves"));
    t.0.pl[0].calm = false;
    sleeps(&mut t, w);
    strike(&mut t, 1, &[(b, 0)]);
    assert!(t.0.idx(b).is_none() && t.0.idx(a).is_some() && t.0.idx(c).is_some() && t.0.pl[0].ring == 1, "{}", log(&t));
    hold(&mut t, 0, "Forest");
    tapped(&mut t, w).tapped = false;
    use_it(&mut t, w, 0);
    assert!(has(&t, w, INDESTRUCTIBLE) && !awake(&t, w));
}
#[test]
fn ethersworn_canonist() {
    let mut t = start();
    let c = on(&mut t, 0, "Ethersworn Canonist");
    assert!(can(&mut t, 1, "Ponder", 0));
    cast(&mut t, 1, "Ponder", 0);
    assert!(!can(&mut t, 1, "Ponder", 0) && can(&mut t, 1, "Sol Ring", 0) && can(&mut t, 2, "Ponder", 0));
    kill(&mut t, c);
    assert!(can(&mut t, 1, "Ponder", 0));
    on(&mut t, 0, "Ethersworn Canonist");
    cast(&mut t, 2, "Sol Ring", 0);
    assert!(can(&mut t, 2, "Ponder", 0));
}
#[test]
fn thousand_faced_shadow() {
    let mut t = start();
    let (a, b) = (on(&mut t, 0, "Protean Hulk"), on(&mut t, 0, "Llanowar Elves"));
    hold(&mut t, 0, "Thousand-Faced Shadow");
    lands(&mut t, 0, "Island", 4);
    attack(&mut t, 0, &[(a, 1), (b, 2)]);
    assert_eq!((there(&t, 0, "Thousand-Faced Shadow"), there(&t, 0, "Protean Hulk")), (1, 2), "{}", log(&t));
    enters(&mut t, 0, "Thousand-Faced Shadow");
    assert_eq!(there(&t, 0, "Protean Hulk"), 2);
}
#[test]
fn emet_selch() {
    let mut t = start();
    let e = on(&mut t, 0, "Emet-Selch of the Third Seat");
    let _ = e;
    bury(&mut t, 0, "Lightning Bolt");
    bury(&mut t, 0, "Llanowar Elves");
    lands(&mut t, 0, "Mountain", 1);
    lands(&mut t, 0, "Mountain", 1);
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    t.0.lose_life_now(1, 1);
    t.0.settle();
    assert!(t.0.idx(k).is_none(), "{}", log(&t));
    on(&mut t, 1, "Krenko, Mob Boss");
    assert_eq!((gone(&t, 0, "Lightning Bolt"), in_gy(&t, 0, "Llanowar Elves")), (1, 1), "{}", log(&t));
    bury(&mut t, 0, "Lightning Bolt");
    t.0.lose_life_now(1, 1);
    t.0.settle();
    assert_eq!(in_gy(&t, 0, "Lightning Bolt"), 1, "once each turn");
    assert!(!t.0.legal(0, Action::Cast(From::Gy(1), 0)));
}
#[test]
fn tishanas_tidebinder() {
    let mut t = start();
    hold(&mut t, 0, "Tishana's Tidebinder");
    lands(&mut t, 0, "Island", 3);
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    for _ in 0..5 { on(&mut t, 1, "Goblin 1/1"); }
    t.0.active = 1;
    use_it(&mut t, k, 0);
    assert_eq!((there(&t, 0, "Tishana's Tidebinder"), there(&t, 1, "Goblin 1/1")), (1, 5), "{}", log(&t));
    t.0.refresh();
    assert!(perm(&t, k).blank);
    let x = t.0.bf.iter().find(|m| m.ctrl == 0 && m.types & CREATURE != 0).unwrap().id;
    kill(&mut t, x);
    t.0.refresh();
    assert!(!perm(&t, k).blank, "as long as it stays");
}
#[test]
fn paradox_haze() {
    let mut t = start();
    enters(&mut t, 0, "Paradox Haze");
    let h = t.0.bf[0].mark;
    assert_eq!(h, Some(0), "{}", log(&t));
    on(&mut t, 0, "Master of Ceremonies");
    for q in 0..4 { stock(&mut t, q, &["Forest"; 9]) }
    upkeep(&mut t, 0);
    let mine = there(&t, 0, "Treasure") + there(&t, 0, "Citizen 1/1 GW") + hand(&t, 0) - 1;
    assert_eq!(mine, 6, "twice: {}", log(&t));
}
#[test]
fn wash_away() {
    let go = |mana_: usize, exiled: bool| {
        let mut t = start();
        hold(&mut t, 0, "Wash Away");
        lands(&mut t, 0, "Island", mana_);
        t.0.active = 1;
        mana(&mut t, 1, 9);
        let k = id(&t, "Protean Hulk");
        if exiled {
            let until = t.0.turn;
            t.0.pl[1].exile.push(Playable { card: k, until, burn: 0, free: false, owner: 1, any: true, by: 0 });
            t.0.act(1, Action::Cast(From::Exile(0), 0));
        } else { let f = hold(&mut t, 1, "Protean Hulk"); t.0.act(1, Action::Cast(f, 0)) }
        t.0.settle();
        there(&t, 1, "Protean Hulk")
    };
    assert_eq!((go(1, false), go(3, false), go(1, true)), (1, 0, 0));
}
#[test]
fn tooth_and_nail() {
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Protean Hulk", "Krenko, Mob Boss", "Forest"]);
    cast(&mut t, 0, "Tooth and Nail", 1);
    assert_eq!((there(&t, 0, "Protean Hulk"), there(&t, 0, "Krenko, Mob Boss")), (1, 1), "{}", log(&t));
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Protean Hulk", "Krenko, Mob Boss", "Forest"]);
    cast(&mut t, 0, "Tooth and Nail", 0);
    assert_eq!((hand(&t, 0), there(&t, 0, "Protean Hulk")), (2, 0), "{}", log(&t));
}
#[test]
fn comeuppance() {
    let mut t = start();
    let (a, b) = (on(&mut t, 1, "Protean Hulk"), on(&mut t, 1, "Llanowar Elves"));
    cast(&mut t, 0, "Comeuppance", 0);
    strike(&mut t, 1, &[(a, 0), (b, 0)]);
    assert!(life(&t, 0) == 40 && t.0.idx(a).is_none() && t.0.idx(b).is_none(), "{}", log(&t));
    let v = t.0.card_view(id(&t, "Lightning Bolt"), 2);
    t.0.dmg_player(0, 3, &v, false);
    t.0.settle();
    assert_eq!((life(&t, 0), life(&t, 2)), (40, 37), "{}", log(&t));
    let own = t.0.card_view(id(&t, "Lightning Bolt"), 0);
    t.0.dmg_player(0, 3, &own, false);
    assert_eq!(life(&t, 0), 37, "its player's own source");
}
#[test]
fn biomancers_familiar_and_filth() {
    let mut t = start();
    on(&mut t, 0, "Biomancer's Familiar");
    let s = on(&mut t, 0, "Siege-Gang Lieutenant");
    let v = t.0.view(at(&t, s));
    let a = &t.0.def(id(&t, "Siege-Gang Lieutenant")).r.act[0];
    assert_eq!(t.0.act_cost(0, a, v, 0).mv(), 1);
    let mut t = start();
    let l = lands_ids(&mut t, 0, "Forest", 3);
    cast(&mut t, 0, "Rain of Filth", 0);
    let late = on(&mut t, 0, "Forest");
    sleeps(&mut t, l[1]);
    let all: Vec<Action> = t.0.actions_of(0, false, true).into_iter().filter(|a| matches!(a, Action::Ability(..))).collect();
    let of = |x: u32| all.iter().copied().find(|a| matches!(a, Action::Ability(i, ..) if *i == x));
    assert!(of(l[0]).is_some() && of(late).is_none(), "{all:?} {}", log(&t));
    t.0.pl[0].pool = [0; 6];
    t.0.act(0, of(l[1]).expect("a tapped one, too"));
    assert_eq!((t.0.pl[0].pool[2], in_gy(&t, 0, "Forest")), (1, 1));
}
fn lands_ids(t: &mut T, p: u8, n: &str, k: usize) -> Vec<u32> { (0..k).map(|_| on(t, p, n)).collect() }
#[test]
fn xantcha() {
    let mut t = start();
    let x = enters(&mut t, 0, "Xantcha, Sleeper Agent");
    let m = perm(&t, x).clone();
    assert!(m.ctrl != 0 && m.owner == 0, "{}", log(&t));
    for q in 0..4 { on_top(&mut t, q, "Forest"); on_top(&mut t, q, "Forest") }
    assert!(!t.0.may_attack(&m, 0));
    let c = m.ctrl as usize;
    for q in [0u8, (1..4).find(|&q| q != m.ctrl).unwrap()] {
        t.0.active = q;
        mana(&mut t, q, 1);
        let had = (life(&t, c), hand(&t, q as usize));
        assert!(t.0.legal(q, Action::Ability(x, 0, 0)) && t.0.actions(q, true).contains(&Action::Ability(x, 0, 0)));
        t.0.act(q, Action::Ability(x, 0, 0));
        t.0.settle();
        assert_eq!((life(&t, c), hand(&t, q as usize)), (had.0 - 2, had.1 + 1), "{}", log(&t));
    }
}
#[test]
fn biophagus() {
    let mut t = start();
    let b = on(&mut t, 0, "Biophagus");
    let _ = b;
    t.0.active = 0;
    let f = hold(&mut t, 0, "Llanowar Elves");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    let e = t.0.bf.iter().find(|m| m.card == id(&t, "Llanowar Elves")).unwrap();
    assert_eq!(e.counters, 1, "{}", log(&t));
    cast(&mut t, 0, "Elvish Mystic", 0);
    assert_eq!(t.0.bf.iter().find(|m| m.card == id(&t, "Elvish Mystic")).unwrap().counters, 0);
}
#[test]
fn mirror_room() {
    let mut t = start();
    on(&mut t, 0, "Siege-Gang Lieutenant");
    cast(&mut t, 0, "Mirror Room", 0);
    assert_eq!(there(&t, 0, "Siege-Gang Lieutenant"), 2, "{}", log(&t));
    let r = t.0.bf.iter().find(|m| m.card == id(&t, "Mirror Room")).unwrap().id;
    use_it(&mut t, r, 0);
    assert_eq!(there(&t, 0, "Siege-Gang Lieutenant"), 2);
    let had = there(&t, 0, "Treasure");
    let s = on(&mut t, 0, "Solemn Simulacrum");
    for _ in 0..4 { on_top(&mut t, 0, "Forest") }
    let h = hand(&t, 0);
    kill(&mut t, s);
    assert_eq!(hand(&t, 0), h + 2, "its trigger happens twice ({had}): {}", log(&t));
}
#[test]
fn render_silent_and_gambit() {
    for n in ["Render Silent", "Bilbo's Gambit"] {
        let mut t = start();
        hold(&mut t, 0, n);
        for c in ["Island", "Plains", "Plains"] { on(&mut t, 0, c); }
        on(&mut t, 0, "Island");
        answered(&mut t, 1, "Protean Hulk");
        assert_eq!(there(&t, 1, "Protean Hulk"), 0, "{}", log(&t));
        mana(&mut t, 1, 9);
        assert_eq!((can(&mut t, 1, "Ponder", 0), in_hand(&t, 1, "Protean Hulk")), if n == "Render Silent" { (false, 0) } else { (true, 1) });
        assert!(can(&mut t, 2, "Ponder", 0));
    }
}
#[test]
fn oscorp_industries() {
    let mut t = start();
    bury(&mut t, 0, "Oscorp Industries");
    t.0.pl[0].land_drops = 1;
    assert!(!t.0.legal(0, Action::Land(From::Gy(0))));
    t.0.pl[0].gy.clear();
    hold(&mut t, 0, "Oscorp Industries");
    t.0.discard(0, 1);
    t.0.act(0, Action::Land(From::Gy(0)));
    t.0.settle();
    assert_eq!((there(&t, 0, "Oscorp Industries"), life(&t, 0)), (1, 38), "{}", log(&t));
    enters(&mut t, 0, "Oscorp Industries");
    assert_eq!(life(&t, 0), 38);
}
#[test]
fn double_major() {
    let mut t = start();
    hold(&mut t, 0, "Double Major");
    for c in ["Forest", "Island"] { on(&mut t, 0, c); }
    answered(&mut t, 0, "Krenko, Mob Boss");
    let n: Vec<bool> = t.0.bf.iter().filter(|m| m.card == id(&t, "Krenko, Mob Boss")).map(|m| m.copy).collect();
    assert!(n.len() == 2 && n.contains(&true), "{n:?} {}", log(&t));
}
#[test]
fn thornvault_forager() {
    let mut t = start();
    let f = on(&mut t, 0, "Thornvault Forager");
    assert!(!usable(&mut t, f, 0) && !usable(&mut t, f, 1));
    for _ in 0..3 { bury(&mut t, 0, "Forest") }
    t.0.active = 0;
    t.0.pl[0].pool = [0; 6];
    t.0.act(0, Action::Ability(f, 0, 0));
    assert_eq!((t.0.pl[0].pool.iter().sum::<i32>(), t.0.pl[0].gone.len()), (2, 3), "{}", log(&t));
}
#[test]
fn hanweir() {
    let mut t = start();
    let b = on(&mut t, 0, "Hanweir Battlements");
    let g = on(&mut t, 1, "Hanweir Garrison");
    assert!(!usable(&mut t, b, 1));
    let i = at(&t, g);
    t.0.bf[i].ctrl = 0;
    assert!(!usable(&mut t, b, 1), "owned by somebody else");
    let i = at(&t, g);
    t.0.bf[i].owner = 0;
    use_it(&mut t, b, 1);
    let h = t.0.bf.iter().find(|m| m.card == id(&t, "Hanweir, the Writhing Township")).expect("melded").id;
    assert_eq!((pt(&t, h), t.0.bf.len()), ((7, 4), 1), "{}", log(&t));
    attack(&mut t, 0, &[(h, 1)]);
    assert_eq!((there(&t, 0, "Eldrazi Horror 3/2"), life(&t, 1)), (2, 27), "{}", log(&t));
    kill(&mut t, h);
    assert_eq!((in_gy(&t, 0, "Hanweir Battlements"), in_gy(&t, 0, "Hanweir Garrison")), (1, 1));
}
#[test]
fn two_vindicators_come_to_an_end() {
    let mut t = start();
    let (a, b) = (on(&mut t, 0, "Phyrexian Vindicator"), on(&mut t, 1, "Phyrexian Vindicator"));
    let i = at(&t, a);
    let v = View { ctrl: 1, ..t.0.view(at(&t, b)) };
    t.0.dmg_perm(i, 3, &v);
    t.0.settle();
    assert_eq!((0..4).map(|q| life(&t, q)).sum::<i32>(), 157, "{}", log(&t));
}
#[test]
fn gogo() {
    let mut t = start();
    let g = on(&mut t, 0, "Gogo, Master of Mimicry");
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    on(&mut t, 0, "Goblin 1/1");
    lands(&mut t, 0, "Forest", 4);
    t.0.active = 0;
    t.0.pl[0].pool = [0; 6];
    t.0.act(0, Action::Ability(k, 0, 0));
    t.0.settle();
    // two copies and the ability: 2, 4, 8, 16
    assert_eq!((there(&t, 0, "Goblin 1/1"), awake(&t, g)), (15, false), "{}", log(&t));
    let mut t = start();
    let g = on(&mut t, 0, "Gogo, Master of Mimicry");
    lands(&mut t, 0, "Forest", 1);
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    t.0.active = 0;
    t.0.act(0, Action::Ability(k, 0, 0));
    assert!(awake(&t, g), "X can't be 0");
    let mut t = start();
    on(&mut t, 0, "Gogo, Master of Mimicry");
    lands(&mut t, 0, "Forest", 4);
    for _ in 0..4 { on_top(&mut t, 0, "Forest") }
    let s = on(&mut t, 0, "Solemn Simulacrum");
    kill(&mut t, s);
    assert_eq!(hand(&t, 0), 3, "{}", log(&t));
}
#[test]
fn beseech_the_queen() {
    let mut t = start();
    let c = id(&t, "Beseech the Queen");
    lands(&mut t, 0, "Swamp", 1);
    lands(&mut t, 0, "Forest", 3);
    let f = hold(&mut t, 0, "Beseech the Queen");
    assert!(!t.0.legal(0, Action::Cast(f, 0)));
    on(&mut t, 0, "Forest");
    let k = t.0.spell_cost(0, c, From::Hand(0), 0);
    assert_eq!((k.mv(), k.c[2], t.0.db.cards[c as usize].mv), (5, 1, 6));
    stock(&mut t, 0, &["Protean Hulk", "Krenko, Mob Boss", "Protean Hulk"]);
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!((in_hand(&t, 0, "Krenko, Mob Boss"), in_hand(&t, 0, "Protean Hulk")), (1, 0), "{}", log(&t));
    let mut t = start();
    lands(&mut t, 0, "Swamp", 3);
    let f = hold(&mut t, 0, "Beseech the Queen");
    assert!(t.0.legal(0, Action::Cast(f, 0)) && t.0.spell_cost(0, c, f, 0).mv() == 3);
}
#[test]
fn repulsive_mutation() {
    let mut t = start();
    let e = on(&mut t, 0, "Railway Brawler");
    hold(&mut t, 0, "Repulsive Mutation");
    for c in ["Forest", "Island"] { on(&mut t, 0, c); }
    lands(&mut t, 1, "Forest", 4);
    t.0.active = 1;
    t.0.pl[1].pool = [0; 6];
    let f = hold(&mut t, 1, "Radagast of Rhosgobel");
    t.0.act(1, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!((there(&t, 1, "Radagast of Rhosgobel"), in_gy(&t, 0, "Repulsive Mutation")), (0, 1), "{}", log(&t));
    let _ = e;
    let mut t = start();
    hold(&mut t, 0, "Repulsive Mutation");
    lands(&mut t, 0, "Command Tower", 2);
    answered(&mut t, 1, "Radagast of Rhosgobel");
    assert_eq!(there(&t, 1, "Radagast of Rhosgobel"), 1, "without a creature it can't be cast");
}
#[test]
fn wylls_reversal() {
    let mut t = start();
    let (a, b) = (on(&mut t, 0, "Krenko, Mob Boss"), on(&mut t, 1, "Radagast of Rhosgobel"));
    on(&mut t, 0, "Protean Hulk");
    on(&mut t, 0, "Goblin 1/1");
    hold(&mut t, 0, "Wyll's Reversal");
    lands(&mut t, 0, "Mountain", 3);
    let _ = b;
    answered(&mut t, 1, "Swords to Plowshares");
    assert_eq!(in_gy(&t, 0, "Wyll's Reversal"), 1, "{}", log(&t));
    assert!(t.0.idx(a).is_some() || there(&t, 0, "Protean Hulk") == 1, "{}", log(&t));
    assert!(said(&t, "rolls"));
}
#[test]
fn the_pilot_casts_world_at_war() {
    let mut t = start();
    for _ in 0..2 { on(&mut t, 0, "Protean Hulk"); }
    lands(&mut t, 0, "Mountain", 5);
    hold(&mut t, 0, "World at War");
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.finish_turn();
    assert!(said(&t, "cast World at War"), "{}", log(&t));
    let n = t.0.log.as_ref().unwrap().iter().filter(|l| l.contains("attack ") && l.contains("Protean Hulk")).count();
    assert!(n >= 2, "{}", log(&t));
}
#[test]
fn coil_and_catch() {
    let mut t = start();
    for _ in 0..5 { on_top(&mut t, 0, "Forest") }
    let f = hold(&mut t, 0, "Marang River Regent");
    t.0.active = 1;
    lands(&mut t, 0, "Island", 3);
    let omen = crate::game::OMEN + 1;
    assert!(!t.0.legal(0, Action::Cast(f, omen)), "{{3}}{{U}}");
    on(&mut t, 0, "Island");
    assert!(t.0.legal(0, Action::Cast(f, omen)) && t.0.actions(0, true).contains(&Action::Cast(f, omen)), "an instant");
    let n = t.0.pl[0].library.len();
    t.0.act(0, Action::Cast(f, omen));
    t.0.settle();
    assert_eq!((hand(&t, 0), t.0.pl[0].library.len(), in_gy(&t, 0, "Marang River Regent")), (2, n - 2, 0), "{}", log(&t));
}
#[test]
fn elspeth_chooses_the_counter_and_sentinels_keep_their_words() {
    let mut t = start();
    let s = on(&mut t, 0, "Weathered Sentinels");
    assert!([REACH, VIGILANCE, TRAMPLE].iter().all(|&k| has(&t, s, k)));
    let mut t = start();
    bury(&mut t, 0, "Liliana of the Veil");
    let e = on(&mut t, 0, "Elspeth Conquers Death");
    chapter(&mut t, e, 3);
    let l = t.0.bf.iter().find(|m| m.card == id(&t, "Liliana of the Veil")).expect("back");
    assert_eq!(l.charge, 4, "{}", log(&t));
    let mut t = start();
    let b = on(&mut t, 0, "Brimaz, King of Oreskos");
    attack(&mut t, 0, &[(b, 1)]);
    let c = t.0.bf.iter().find(|m| m.card == id(&t, "Cat Soldier 1/1")).unwrap();
    assert!(!c.tapped, "it enters attacking, not tapped");
    // as a creature with flash
    let mut t = start();
    lands(&mut t, 0, "Island", 3);
    let f = hold(&mut t, 0, "Tishana's Tidebinder");
    let has = |v: Vec<Action>| v.iter().any(|a| matches!(a, Action::Cast(g, _) if *g == f));
    assert!(has(t.0.actions_of(0, false, true)) && has(t.0.actions_of(0, true, true)));
}

// ---- what a second reader found
#[test]
fn derevi_comes_from_home() {
    let mut d: serde_json::Value = serde_json::from_str(include_str!("named3.json")).unwrap();
    d["commander"] = "Derevi, Empyrial Tactician".into();
    d["cards"].as_object_mut().unwrap().remove("Derevi, Empyrial Tactician");
    let db: &'static Db = Box::leak(Box::new(Db::load_with(".", &["sai".into(), "ghalta".into()], vec![("named3".into(), d.to_string())]).unwrap()));
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("named3"), k("sai"), k("ghalta"), k("sai")], 7));
    t.0.log = Some(vec![]);
    for q in &mut t.0.pl { q.hand.clear() }
    for l in ["Forest", "Island", "Plains"] { on(&mut t, 0, l); }
    let go = Action::Cast(From::Cmd, crate::game::SUMMON);
    assert!(!t.0.legal(0, go), "three lands");
    on(&mut t, 0, "Forest");
    t.0.active = 1;
    assert!(t.0.actions(0, true).contains(&go), "at any time");
    let tax = t.0.pl[0].tax;
    t.0.act(0, go);
    assert_eq!((there(&t, 0, "Derevi, Empyrial Tactician"), t.0.pl[0].tax, t.0.pl[0].cmd_zone), (1, tax, false), "{}", log(&t));
}
#[test]
fn vengeance_from_the_graveyard() {
    let mut t = start();
    bury(&mut t, 0, "Increasing Vengeance");
    lands(&mut t, 0, "Mountain", 5);
    for _ in 0..20 { on_top(&mut t, 0, "Forest") }
    let f = hold(&mut t, 0, "Time Stretch");
    t.0.pl[0].pool = [0, 2, 0, 0, 0, 8];
    t.0.active = 0;
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!((gone(&t, 0, "Increasing Vengeance"), in_gy(&t, 0, "Increasing Vengeance")), (1, 0), "{}", log(&t));
    assert_eq!(t.0.log.as_ref().unwrap().iter().filter(|l| l.contains("copies Time Stretch")).count(), 2, "{}", log(&t));
}
#[test]
fn overmaster_is_for_instants_and_sorceries() {
    let mut t = start();
    cast(&mut t, 0, "Overmaster", 0);
    hold(&mut t, 1, "Counterspell");
    hold(&mut t, 1, "Counterspell");
    lands(&mut t, 1, "Island", 4);
    answered(&mut t, 0, "Protean Hulk");
    assert_eq!(there(&t, 0, "Protean Hulk"), 0, "a creature isn't protected: {}", log(&t));
    answered(&mut t, 0, "Time Stretch");
    assert_eq!(hand(&t, 1), 1, "{}", log(&t));
    answered(&mut t, 0, "Time Stretch");
    assert_eq!(hand(&t, 1), 0, "only the next one: {}", log(&t));
}
#[test]
fn memory_lapse_and_free_spells() {
    let mut t = start();
    let k = id(&t, "Krenko, Mob Boss");
    hold(&mut t, 1, "Memory Lapse");
    lands(&mut t, 1, "Island", 2);
    let n = t.0.pl[0].library.len();
    t.0.active = 0;
    t.0.cast_free(0, k, 0, crate::game::After::Graveyard, false, false);
    assert_eq!((t.0.pl[0].library.last(), t.0.pl[0].library.len(), in_gy(&t, 0, "Krenko, Mob Boss")), (Some(&k), n + 1, 0), "{}", log(&t));
}
#[test]
fn only_semesters_end_gives_loyalty() {
    for (n, l) in [("Teferi's Time Twist", 3), ("Semester's End", 4)] {
        let mut t = start();
        let w = on(&mut t, 0, "Liliana of the Veil");
        tapped(&mut t, w).charge = 1;
        cast(&mut t, 0, n, 0);
        end(&mut t, 0);
        let m = t.0.bf.iter().find(|m| m.card == id(&t, "Liliana of the Veil") && m.id != w).expect("back");
        assert_eq!(m.charge, l, "{n} {}", log(&t));
    }
}
#[test]
fn no_exchange_without_gaining() {
    let mut t = start();
    on(&mut t, 1, "The Lord of Pain");
    let r = on(&mut t, 0, "Tree of Redemption");
    t.0.pl[0].life = 5;
    use_it(&mut t, r, 0);
    t.0.refresh();
    assert_eq!((life(&t, 0), pt(&t, r)), (5, (0, 13)));
}
#[test]
fn what_is_only_a_wish_of_the_pilot() {
    let mut t = start();
    assert!(can(&mut t, 0, "Nowhere to Run", 0) && !can(&mut t, 0, "Doppelgang", 1));
    on(&mut t, 1, "Forest");
    assert!(can(&mut t, 0, "Doppelgang", 1) && can(&mut t, 0, "Rain of Filth", 0));
}
#[test]
fn the_leaders_tokens_follow_who_has_it() {
    let mut t = start();
    on(&mut t, 0, "Inspiring Leader");
    let (a, b) = (on(&mut t, 0, "Goblin 1/1"), on(&mut t, 1, "Goblin 1/1"));
    let c = on(&mut t, 0, "Camellia, the Seedmiser");
    t.0.refresh();
    assert_eq!((pt(&t, a), pt(&t, b)), ((3, 3), (1, 1)));
    tapped(&mut t, c).ctrl = 1;
    t.0.refresh();
    assert_eq!((pt(&t, a), pt(&t, b)), ((1, 1), (3, 3)));
}
#[test]
fn mirris_rule_lasts_the_combat_and_a_second_upkeep_is_a_whole_one() {
    let mut t = start();
    let m = on(&mut t, 0, "Mirri, Weatherlight Duelist");
    let (a, b) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Elvish Mystic"));
    let (x, y) = (on(&mut t, 1, "Protean Hulk"), on(&mut t, 1, "Railway Brawler"));
    t.0.active = 0;
    t.0.tight_after(m, 1);
    let mut blocks = vec![(a, 1, vec![x]), (b, 1, vec![y])];
    t.0.one_block_for(1, &mut blocks);
    assert_eq!(blocks.iter().filter(|b| !b.2.is_empty()).count(), 1, "she has left: {}", log(&t));
    let mut t = start();
    enters(&mut t, 0, "Paradox Haze");
    let k = id(&t, "Protean Hulk");
    t.0.pl[0].suspended.push((k, 3));
    upkeep(&mut t, 0);
    assert_eq!(t.0.pl[0].suspended[0].1, 1, "{}", log(&t));
}
