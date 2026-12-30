//! Cards mapped by name, the second half of the first round (src/named.rs, data/cards/common.json): what each is for, and the near miss.
use super::named::*;
use super::*;

fn start() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &["sai".into(), "ghalta".into()], vec![("names".into(), std::fs::read_to_string("src/tests/names.json").unwrap())]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("names"), k("names"), k("sai"), k("ghalta")], 7));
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
        let mut g = Game::new(db, set(), &[k("names"), k("names"), k(["sai", "names"][seed as usize % 2]), k("ghalta")], 700 + seed);
        if seed % 3 == 0 { g.human = Some(Box::new(Human { auto: Some((Auto::Random(Rng(seed + 1)), vec![])), ..Human::new((seed % 2) as u8, vec![]) })) }
        g.mulligans();
        g.play();
        assert!(g.over, "seed {seed}");
        if let Some(h) = &g.human { for a in &h.auto.as_ref().unwrap().1 { super::seat::sound(a) } }
    }
}
/// An attack of p's with this creature, from the declaration on.
fn attack(t: &mut T, p: u8, x: u32, q: u8) { t.0.active = p; t.0.phase = Phase::Combat; t.0.combat(&[(x, q)]); t.0.phase = Phase::Main2; t.0.settle() }
fn at(t: &T, x: u32) -> usize { t.0.idx(x).unwrap() }

#[test]
fn ugin_the_ineffable() {
    let mut t = start();
    let u = on(&mut t, 0, "Ugin, the Ineffable");
    on_top(&mut t, 0, "Ponder");
    use_it(&mut t, u, 0);
    let s = t.0.bf.last().unwrap().id;
    assert_eq!((perm(&t, u).charge, in_hand(&t, 0, "Ponder"), gone(&t, 0, "Ponder"), perm(&t, s).p), (5, 0, 1, 2), "{}", log(&t));
    kill(&mut t, s);
    assert_eq!((in_hand(&t, 0, "Ponder"), gone(&t, 0, "Ponder")), (1, 0));
    // only something with a colour is destroyed
    let ring = on(&mut t, 1, "Sol Ring");
    let e = on(&mut t, 1, "Llanowar Elves");
    let i = at(&t, u);
    t.0.bf[i].used = 0;
    use_it(&mut t, u, 1);
    assert!(t.0.idx(ring).is_some() && t.0.idx(e).is_none());
    assert_eq!(t.0.spell_cost(0, id(&t, "Sol Ring"), From::Hand(0), 0).mv() + t.0.spell_cost(0, id(&t, "Skullclamp"), From::Hand(0), 0).mv(), 0);
    assert_eq!(t.0.spell_cost(0, id(&t, "Ponder"), From::Hand(0), 0).mv(), 1);
}
#[test]
fn spymasters_vault() {
    let mut t = start();
    let v = on(&mut t, 0, "Spymaster's Vault");
    let e = on(&mut t, 0, "Llanowar Elves");
    assert!(!usable(&mut t, v, 0), "nothing has died");
    for _ in 0..2 { let x = on(&mut t, 1, "Llanowar Elves"); kill(&mut t, x) }
    for n in ["Forest", "Ponder", "Lightning Bolt"] { on_top(&mut t, 0, n) }
    use_it(&mut t, v, 0);
    // two cards drawn, two discarded; a counter for each that is no land
    let lands = in_gy(&t, 0, "Forest") as i32;
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].gy.len(), perm(&t, e).counters), (0, 2, 2 - lands), "{}", log(&t));
}
#[test]
fn the_black_gate() {
    let mut t = start();
    let g = on(&mut t, 0, "The Black Gate");
    let e = on(&mut t, 0, "Krenko, Mob Boss");
    for q in 1..3 { on(&mut t, q, "Llanowar Elves"); }
    t.0.pl[1].life = 50;
    use_it(&mut t, g, 0);
    let (a, b) = (perm(&t, e).clone(), t.0.bf.iter().filter(|m| m.ctrl != 0).cloned().collect::<Vec<_>>());
    assert!(!t.0.may_block(&b[0], &a) && t.0.may_block(&b[1], &a), "{}", log(&t));
    upkeep(&mut t, 1);
    assert!(t.0.may_block(&b[0], perm(&t, e)));
}
#[test]
fn lethal_scheme() {
    let mut t = start();
    on(&mut t, 1, "Krenko, Mob Boss");
    let e: Vec<u32> = (0..2).map(|_| on(&mut t, 0, "Goblin Welder")).collect();
    lands(&mut t, 0, "Swamp", 2);
    for _ in 0..2 { on_top(&mut t, 0, "Ponder") }
    let f = hold(&mut t, 0, "Lethal Scheme");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!(there(&t, 1, "Krenko, Mob Boss"), 0, "{}", log(&t));
    assert!(e.iter().all(|&x| perm(&t, x).counters == 1 && perm(&t, x).tapped), "both convoked it, both connive: {}", log(&t));
}
#[test]
fn forge_anew() {
    let mut t = start();
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    let e = on(&mut t, 0, "Solemn Simulacrum");
    bury(&mut t, 0, "Skullclamp");
    enters(&mut t, 0, "Forge Anew");
    let s = t.0.bf.iter().find(|m| m.card == id(&t, "Skullclamp")).unwrap().id;
    t.0.active = 0;
    assert!(t.0.legal(0, Action::Equip(s, k)), "the first one costs nothing");
    assert!(t.0.actions(0, true).contains(&Action::Equip(s, k)), "and at instant speed");
    t.0.act(0, Action::Equip(s, k));
    assert!(!t.0.legal(0, Action::Equip(s, e)));
    t.0.active = 1;
    assert!(!t.0.actions(0, true).iter().any(|a| matches!(a, Action::Equip(..))));
}
#[test]
fn shark_typhoon() {
    let mut t = start();
    on(&mut t, 0, "Shark Typhoon");
    cast(&mut t, 0, "Solemn Simulacrum", 0);
    let n = |t: &T| t.0.bf.iter().filter(|m| m.ctrl == 0 && t.0.def(m.card).name.starts_with("Shark X")).map(|m| m.p).collect::<Vec<_>>();
    assert!(n(&t).is_empty());
    bury(&mut t, 0, "Ponder");
    cast(&mut t, 0, "Sol Ring", 0);
    assert_eq!(n(&t), [1]);
    hold(&mut t, 0, "Shark Typhoon");
    t.0.pl[0].pool = [9; 6];
    t.0.pl[0].gy.clear();
    let h = t.0.pl[0].hand.len();
    assert!(t.0.legal(0, Action::HandAbilityX(h - 1, 0, 4)), "without a single card in the graveyard");
    t.0.act(0, Action::HandAbilityX(h - 1, 0, 4));
    assert_eq!((n(&t), in_gy(&t, 0, "Shark Typhoon"), t.0.pl[0].hand.len()), (vec![1, 4], 1, h));
}
#[test]
fn massacre_girl() {
    let mut t = start();
    let weak = on(&mut t, 1, "Llanowar Elves");
    let more = on(&mut t, 2, "Solemn Simulacrum");
    let big = on(&mut t, 1, "Ulamog, the Defiler");
    let g = enters(&mut t, 0, "Massacre Girl");
    // -1 for each, -1 for the Elves that die, -1 for the 2/2 that dies then
    assert!(t.0.idx(weak).is_none() && t.0.idx(more).is_none());
    assert_eq!((perm(&t, big).t, perm(&t, g).t), (4, 4), "{}", log(&t));
    end(&mut t, 0);
    assert_eq!(perm(&t, big).t, 7);
    kill(&mut t, g);
    assert_eq!(perm(&t, big).t, 7, "only that turn");
}
#[test]
fn wheel_of_misfortune() {
    let mut t = start();
    for q in 0..4 { for _ in 0..2 { hold(&mut t, q, "Forest"); } for _ in 0..12 { on_top(&mut t, q, "Forest") } }
    // one who doesn't want a new hand
    for _ in 0..5 { hold(&mut t, 3, "Forest"); }
    let life: Vec<i32> = t.0.pl.iter().map(|p| p.life).collect();
    cast(&mut t, 0, "Wheel of Misfortune", 0);
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[1].hand.len(), t.0.pl[2].hand.len(), t.0.pl[3].hand.len()), (7, 7, 7, 7), "{}", log(&t));
    assert_eq!(t.0.pl[3].life, life[3], "the lowest number is no damage");
    let lost: Vec<i32> = (0..4).map(|q| life[q] - t.0.pl[q].life).collect();
    let top = *lost.iter().max().unwrap();
    assert!(top > 0 && lost.iter().all(|&x| x == 0 || x == top), "{lost:?}");
}
#[test]
fn avatars_wrath() {
    let mut t = start();
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 1, "Ulamog, the Defiler");
    cast(&mut t, 0, "Avatar's Wrath", 0);
    assert!(t.0.idx(k).is_some() && t.0.bf.iter().filter(|m| m.types & CREATURE != 0).count() == 1, "{}", log(&t));
    assert_eq!((gone(&t, 0, "Avatar's Wrath"), in_gy(&t, 0, "Avatar's Wrath")), (1, 0));
    // for {2}, but not before the caster's next turn
    assert_eq!(t.0.spell_cost(1, id(&t, "Ulamog, the Defiler"), From::Exile(0), 0).mv(), 2);
    lands(&mut t, 1, "Forest", 2);
    lands(&mut t, 0, "Forest", 2);
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)));
    t.0.active = 1;
    assert!(!t.0.legal(1, Action::Cast(From::Exile(0), 0)));
    upkeep(&mut t, 0);
    t.0.active = 1;
    assert!(t.0.legal(1, Action::Cast(From::Exile(0), 0)));
}
#[test]
fn planar_genesis() {
    let mut t = start();
    for n in ["Ponder", "Forest", "Ponder", "Ponder"] { on_top(&mut t, 0, n) }
    cast(&mut t, 0, "Planar Genesis", 0);
    assert_eq!((there(&t, 0, "Forest"), in_hand(&t, 0, "Forest") + in_hand(&t, 0, "Ponder")), (1, 0), "with no lands the land goes onto the battlefield: {}", log(&t));
    assert!(t.0.bf.last().unwrap().tapped);
    lands(&mut t, 0, "Forest", 9);
    for n in ["Forest", "Counterspell", "Forest", "Forest"] { on_top(&mut t, 0, n) }
    cast(&mut t, 0, "Planar Genesis", 0);
    assert_eq!(in_hand(&t, 0, "Counterspell"), 1, "{}", log(&t));
}
#[test]
fn patriarchs_bidding() {
    let mut t = start();
    for n in ["Goblin Welder", "Krenko, Mob Boss", "Llanowar Elves", "Treasure Nabber"] { bury(&mut t, 0, n) }
    for n in ["Llanowar Elves", "Goblin Welder"] { bury(&mut t, 1, n) }
    bury(&mut t, 0, "Massacre Girl");
    cast(&mut t, 0, "Patriarch's Bidding", 0);
    assert!(there(&t, 0, "Krenko, Mob Boss") + there(&t, 0, "Goblin Welder") + there(&t, 0, "Treasure Nabber") == 3, "{}", log(&t));
    assert_eq!(there(&t, 1, "Goblin Welder"), 1, "of a type that anybody chose");
    assert_eq!(in_gy(&t, 0, "Massacre Girl"), 1);
}
#[test]
fn run_away_together() {
    let mut t = start();
    on(&mut t, 1, "Krenko, Mob Boss");
    on(&mut t, 1, "Ulamog, the Defiler");
    assert!(!can(&mut t, 0, "Run Away Together", 0), "both belong to one player");
    on(&mut t, 2, "Solemn Simulacrum");
    cast(&mut t, 0, "Run Away Together", 0);
    assert_eq!((t.0.pl[1].hand.len(), t.0.pl[2].hand.len()), (1, 1), "{}", log(&t));
}
#[test]
fn praetors_grasp() {
    let mut t = start();
    for q in 1..4 { t.0.pl[q].library.clear(); on_top(&mut t, q as u8, "Forest"); on_top(&mut t, q as u8, "Sol Ring") }
    lands(&mut t, 0, "Swamp", 7);
    cast(&mut t, 0, "Praetor's Grasp", 0);
    assert_eq!(t.0.pl[0].exile.len(), 1);
    let e = &t.0.pl[0].exile[0];
    assert!(e.card == id(&t, "Sol Ring") && e.until == u32::MAX && !e.free);
    lands(&mut t, 0, "Swamp", 1);
    t.0.act(0, Action::Cast(From::Exile(0), 0));
    assert_eq!(there(&t, 0, "Sol Ring"), 1);
}
#[test]
fn hoarding_broodlord() {
    let mut t = start();
    t.0.pl[0].library.clear();
    for n in ["Forest", "Krenko, Mob Boss", "Forest"] { on_top(&mut t, 0, n) }
    enters(&mut t, 0, "Hoarding Broodlord");
    assert_eq!(t.0.pl[0].exile[0].card, id(&t, "Krenko, Mob Boss"), "{}", log(&t));
    for _ in 0..3 { on(&mut t, 0, "Goblin Welder"); }
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)), "three Goblins and a Dragon convoke it");
    let f = hold(&mut t, 0, "Krenko, Mob Boss");
    assert!(!t.0.legal(0, Action::Cast(f, 0)), "only from exile");
}
#[test]
fn gingerbrute() {
    let mut t = start();
    let g = on(&mut t, 0, "Gingerbrute");
    let e = on(&mut t, 1, "Llanowar Elves");
    assert!(t.0.may_block(perm(&t, e), perm(&t, g)));
    use_it(&mut t, g, 0);
    assert!(!t.0.may_block(perm(&t, e), perm(&t, g)));
    let i = at(&t, e);
    t.0.bf[i].kw |= HASTE;
    assert!(t.0.may_block(perm(&t, e), perm(&t, g)));
    let l = t.0.pl[0].life;
    use_it(&mut t, g, 1);
    assert_eq!(t.0.pl[0].life, l + 3);
}
#[test]
fn goblin_welder() {
    let mut t = start();
    let w = on(&mut t, 0, "Goblin Welder");
    on(&mut t, 0, "Sol Ring");
    bury(&mut t, 0, "Solemn Simulacrum");
    bury(&mut t, 1, "Solemn Simulacrum");
    use_it(&mut t, w, 0);
    assert_eq!((there(&t, 0, "Solemn Simulacrum"), in_gy(&t, 0, "Sol Ring"), there(&t, 0, "Sol Ring")), (1, 1, 0), "{}", log(&t));
    assert_eq!(in_gy(&t, 1, "Solemn Simulacrum"), 1, "only cards of who controls the artifact");
}
#[test]
fn treasure_nabber() {
    let mut t = start();
    on(&mut t, 0, "Treasure Nabber");
    let s = on(&mut t, 1, "Sol Ring");
    t.0.active = 1;
    let f = hold(&mut t, 1, "Skullclamp");
    t.0.act(1, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!(perm(&t, s).ctrl, 0, "{}", log(&t));
    // until the end of my next turn
    end(&mut t, 1);
    assert_eq!(perm(&t, s).ctrl, 0);
    upkeep(&mut t, 0);
    end(&mut t, 0);
    assert_eq!(perm(&t, s).ctrl, 1, "{}", log(&t));
}
#[test]
fn seize_the_spotlight() {
    let mut t = start();
    let k = on(&mut t, 1, "Ulamog, the Defiler");
    let e = on(&mut t, 2, "Llanowar Elves");
    let h = t.0.pl[0].hand.len();
    cast(&mut t, 0, "Seize the Spotlight", 0);
    // the big one stays, the small one is lent; who has nothing says fame, too
    assert_eq!((perm(&t, k).ctrl, perm(&t, e).ctrl), (1, 0), "{}", log(&t));
    assert_eq!((t.0.pl[0].hand.len() - h, there(&t, 0, "Treasure")), (1, 1));
    end(&mut t, 0);
    assert_eq!(perm(&t, e).ctrl, 2);
}
#[test]
fn delina() {
    let mut t = start();
    let d = on(&mut t, 0, "Delina, Wild Mage");
    on(&mut t, 0, "Ulamog, the Defiler");
    let life = t.0.pl[1].life;
    attack(&mut t, 0, d, 1);
    let n = log(&t).matches("attacks").count() + log(&t).matches("rolls").count();
    assert!(n >= 1 && t.0.pl[1].life < life - 3 || t.0.pl[1].life == life - 3, "{}", log(&t));
    assert_eq!(there(&t, 0, "Ulamog, the Defiler"), 1, "the copies are gone after combat and the legend rule didn't ask: {}", log(&t));
}
#[test]
fn ardenn_and_the_mantle() {
    let mut t = start();
    on(&mut t, 0, "Ardenn, Intrepid Archaeologist");
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    let (s, g) = (on(&mut t, 0, "Skullclamp"), on(&mut t, 0, "Lightning Greaves"));
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    let v = t.0.card_view(id(&t, "Forest"), 0);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    assert!(perm(&t, s).attached != 0 && perm(&t, s).attached == perm(&t, g).attached, "{}", log(&t));
    // what lies in the graveyard comes back on the creature that wears the Mantle, and not what is for somebody else's
    let mut t = start();
    for n in ["Solid Footing", "Skullclamp", "Temporal Isolation"] { bury(&mut t, 0, n) }
    let k2 = on(&mut t, 0, "Krenko, Mob Boss");
    cast(&mut t, 0, "Mantle of the Ancients", 0);
    let on_it = t.0.bf.iter().filter(|m| m.attached == k2).count();
    assert_eq!((on_it, in_gy(&t, 0, "Temporal Isolation")), (3, 1), "{}", log(&t));
    // +3/+3 for three of them, +1/+1 for Solid Footing, +1/-1 for Skullclamp
    assert_eq!((perm(&t, k2).p, perm(&t, k2).t), (3 + 3 + 1 + 1, 3 + 3 + 1 - 1));
    let _ = k;
}
#[test]
fn the_eternal_wanderer() {
    let mut t = start();
    let w = on(&mut t, 0, "The Eternal Wanderer");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    use_it(&mut t, w, 0);
    assert!(t.0.idx(k).is_none());
    // it returns in its owner's next end step, not in this one
    end(&mut t, 0);
    assert_eq!(there(&t, 1, "Krenko, Mob Boss"), 0, "{}", log(&t));
    upkeep(&mut t, 1);
    end(&mut t, 1);
    assert_eq!(there(&t, 1, "Krenko, Mob Boss"), 1, "{}", log(&t));
    on(&mut t, 1, "Llanowar Elves");
    on(&mut t, 0, "Llanowar Elves");
    let big = on(&mut t, 0, "Ulamog, the Defiler");
    let i = at(&t, w);
    t.0.bf[i].used = 0;
    use_it(&mut t, w, 2);
    assert!(t.0.idx(big).is_some() && there(&t, 0, "Llanowar Elves") == 0 && t.0.bf.iter().filter(|m| m.ctrl == 1 && m.types & CREATURE != 0).count() == 1, "{}", log(&t));
}
#[test]
fn season_of_gathering() {
    let mut t = start();
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    for _ in 0..3 { on(&mut t, 1, "Sol Ring"); }
    for _ in 0..5 { on_top(&mut t, 0, "Forest") }
    cast(&mut t, 0, "Season of Gathering", 0);
    // five pawprints: the artifacts and the cards
    assert_eq!((there(&t, 1, "Sol Ring"), t.0.pl[0].hand.len(), perm(&t, k).counters), (0, 3, 0), "{}", log(&t));
}
#[test]
fn orims_chant() {
    let mut t = start();
    let e = on(&mut t, 1, "Krenko, Mob Boss");
    t.0.active = 1;
    cast(&mut t, 0, "Orim's Chant", 1);
    assert!(!can(&mut t, 1, "Ponder", 0) && can(&mut t, 0, "Lightning Bolt", 0), "{}", log(&t));
    assert!(!t.0.can_attack(perm(&t, e)));
    upkeep(&mut t, 1);
    assert!(can(&mut t, 1, "Ponder", 0) && t.0.can_attack(perm(&t, e)));
}
#[test]
fn chainer() {
    let mut t = start();
    let c = on(&mut t, 0, "Chainer, Nightmare Adept");
    bury(&mut t, 0, "Krenko, Mob Boss");
    hold(&mut t, 0, "Forest");
    lands(&mut t, 0, "Mountain", 4);
    t.0.active = 0;
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    use_it(&mut t, c, 0);
    hold(&mut t, 0, "Forest");
    assert!(!usable(&mut t, c, 0), "once a turn");
    let g = t.0.pl[0].gy.iter().position(|&k| k == id(&t, "Krenko, Mob Boss")).unwrap();
    assert!(t.0.legal(0, Action::Cast(From::Gy(g), 0)), "{}", log(&t));
    t.0.act(0, Action::Cast(From::Gy(g), 0));
    t.0.settle();
    let k = t.0.bf.iter().find(|m| m.card == id(&t, "Krenko, Mob Boss")).unwrap().id;
    assert!(has(&t, k, HASTE));
    cast(&mut t, 0, "Llanowar Elves", 0);
    let e = t.0.bf.last().unwrap().id;
    assert!(!has(&t, e, HASTE), "cast from hand");
}
#[test]
fn containment_construct_and_malcolm() {
    let mut t = start();
    on(&mut t, 0, "Containment Construct");
    t.0.active = 0;
    lands(&mut t, 0, "Mountain", 2);
    hold(&mut t, 0, "Lightning Bolt");
    t.0.discard(0, 1);
    t.0.settle();
    assert_eq!((t.0.pl[0].exile.len(), in_gy(&t, 0, "Lightning Bolt")), (1, 0), "{}", log(&t));
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)));
    let mut t = start();
    let m = on(&mut t, 0, "Malcolm, Alluring Scoundrel");
    let i = at(&t, m);
    t.0.bf[i].charge = 2;
    for _ in 0..3 { on_top(&mut t, 0, "Krenko, Mob Boss") }
    strike(&mut t, 0, &[(m, 1)]);
    assert_eq!((perm(&t, m).charge, there(&t, 0, "Krenko, Mob Boss"), in_gy(&t, 0, "Krenko, Mob Boss")), (3, 0, 1));
    strike(&mut t, 0, &[(m, 1)]);
    assert_eq!((perm(&t, m).charge, there(&t, 0, "Krenko, Mob Boss"), in_gy(&t, 0, "Krenko, Mob Boss")), (4, 1, 1), "{}", log(&t));
}
#[test]
fn brasss_tunnel_grinder() {
    let mut t = start();
    let g = on(&mut t, 0, "Brass's Tunnel-Grinder");
    let i = at(&t, g);
    t.0.bf[i].charge = 2;
    end(&mut t, 0);
    assert_eq!(perm(&t, g).charge, 2, "nothing was buried");
    upkeep(&mut t, 0);
    let e = on(&mut t, 0, "Llanowar Elves");
    kill(&mut t, e);
    end(&mut t, 0);
    assert_eq!((t.0.def(perm(&t, g).card).name.as_str(), perm(&t, g).charge), ("Tecutlan, the Searing Rift", 0), "{}", log(&t));
    // mana of it for a permanent spell: discover as much
    let i = at(&t, g);
    t.0.bf[i].tapped = false;
    t.0.pl[0].library.clear();
    on_top(&mut t, 0, "Sol Ring");
    let f = hold(&mut t, 0, "Goblin Welder");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!(there(&t, 0, "Sol Ring") + in_hand(&t, 0, "Sol Ring"), 1, "{}", log(&t));
}
#[test]
fn ulamog_the_defiler() {
    let mut t = start();
    t.0.pl[1].library.clear();
    for q in 2..4 { t.0.pl[q].library.truncate(30) }
    for _ in 0..5 { on_top(&mut t, 1, "Krenko, Mob Boss") }
    t.0.pl[2].library.clear();
    t.0.pl[3].library.clear();
    for q in 2..4 { for _ in 0..5 { on_top(&mut t, q, "Krenko, Mob Boss") } }
    cast(&mut t, 0, "Ulamog, the Defiler", 0);
    let left: Vec<usize> = (1..4).map(|q| t.0.pl[q].library.len()).collect();
    assert_eq!((left.iter().sum::<usize>(), left.iter().min()), (12, Some(&2)), "the top half of one library, rounded up: {}", log(&t));
    let u = t.0.bf.last().unwrap().id;
    assert_eq!((perm(&t, u).counters, perm(&t, u).p), (4, 11));
    // ward: two permanents
    lands(&mut t, 1, "Plains", 1);
    let f = hold(&mut t, 1, "Swords to Plowshares");
    t.0.act(1, Action::Cast(f, 0));
    t.0.settle();
    assert!(t.0.idx(u).is_some());
    for _ in 0..6 { on(&mut t, 1, "Sol Ring"); }
    for m in &mut t.0.bf { m.tapped = false; m.sick = false }
    attack(&mut t, 0, u, 1);
    assert_eq!(there(&t, 1, "Sol Ring") + there(&t, 1, "Plains"), 3, "annihilator 4: {}", log(&t));
}
#[test]
fn kozilek_the_great_distortion() {
    let mut t = start();
    let k = on(&mut t, 0, "Kozilek, the Great Distortion");
    hold(&mut t, 0, "Ponder");
    hold(&mut t, 0, "Solemn Simulacrum");
    cast(&mut t, 1, "Massacre Girl", 0);
    assert_eq!((there(&t, 1, "Massacre Girl"), t.0.pl[0].hand.len()), (1, 2), "five is neither one nor four: {}", log(&t));
    cast(&mut t, 1, "Krenko, Mob Boss", 0);
    assert_eq!((in_gy(&t, 1, "Krenko, Mob Boss"), in_hand(&t, 0, "Solemn Simulacrum"), in_hand(&t, 0, "Ponder")), (1, 0, 1), "{}", log(&t));
    assert!(t.0.idx(k).is_some());
}
#[test]
fn ugin_eye_of_the_storms() {
    let mut t = start();
    on(&mut t, 1, "Krenko, Mob Boss");
    let ring = on(&mut t, 1, "Sol Ring");
    cast(&mut t, 0, "Ugin, Eye of the Storms", 0);
    assert_eq!((there(&t, 1, "Krenko, Mob Boss"), gone(&t, 1, "Krenko, Mob Boss")), (0, 1), "{}", log(&t));
    let u = t.0.bf.last().unwrap().id;
    on(&mut t, 1, "Llanowar Elves");
    cast(&mut t, 0, "Sol Ring", 0);
    assert!(there(&t, 1, "Llanowar Elves") == 0 && t.0.idx(ring).is_some());
    on(&mut t, 1, "Llanowar Elves");
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(there(&t, 1, "Llanowar Elves"), 1);
    t.0.pl[0].library.clear();
    for n in ["Forest", "Solemn Simulacrum", "Ponder", "Skullclamp"] { on_top(&mut t, 0, n) }
    let i = at(&t, u);
    (t.0.bf[i].charge, t.0.bf[i].used) = (12, 0);
    t.0.active = 0;
    use_it(&mut t, u, 2);
    assert_eq!((t.0.pl[0].exile.len(), t.0.pl[0].library.len()), (2, 2), "{}", log(&t));
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)) && t.0.legal(0, Action::Cast(From::Exile(1), 0)));
}
#[test]
fn vorinclex_voice_of_hunger() {
    let mut t = start();
    on(&mut t, 0, "Vorinclex, Voice of Hunger");
    lands(&mut t, 0, "Forest", 2);
    assert_eq!(t.0.mana_available(0), 4);
    let l = on(&mut t, 1, "Mountain");
    let f = hold(&mut t, 1, "Lightning Bolt");
    t.0.act(1, Action::Cast(f, 0));
    t.0.settle();
    upkeep(&mut t, 1);
    assert!(perm(&t, l).tapped, "{}", log(&t));
    upkeep(&mut t, 1);
    assert!(!perm(&t, l).tapped);
}
#[test]
fn lazotep_quarry() {
    let mut t = start();
    let q = on(&mut t, 0, "Lazotep Quarry");
    for n in ["Krenko, Mob Boss", "Llanowar Elves"] { bury(&mut t, 0, n) }
    t.0.active = 0;
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Ability(q, 1, 4)), "no other Desert");
    assert!(t.0.legal(0, Action::Ability(q, 2, 4)));
    t.0.act(0, Action::Ability(q, 2, 4));
    t.0.settle();
    let k = t.0.bf.iter().find(|m| m.card == id(&t, "Krenko, Mob Boss")).unwrap();
    assert_eq!((k.p, k.t, t.0.view(at(&t, k.id)).colors, gone(&t, 0, "Krenko, Mob Boss"), in_gy(&t, 0, "Llanowar Elves")), (4, 4, 4, 1, 1), "{}", log(&t));
    assert!(t.0.idx(q).is_none());
}
#[test]
fn wedding_ring() {
    let mut t = start();
    cast(&mut t, 0, "Wedding Ring", 0);
    let q = (1..4u8).find(|&q| there(&t, q, "Wedding Ring") == 1).unwrap();
    let h = t.0.pl[0].hand.len();
    let l = t.0.pl[0].life;
    t.0.active = q;
    t.0.draw(q, 1);
    t.0.gain(q, 3);
    t.0.settle();
    assert_eq!((t.0.pl[0].hand.len() - h, t.0.pl[0].life - l), (1, 3), "{}", log(&t));
    // and the other way round, but only in one's own turn
    let (h, l) = (t.0.pl[q as usize].hand.len(), t.0.pl[q as usize].life);
    t.0.draw(0, 1);
    t.0.gain(0, 3);
    t.0.settle();
    assert_eq!((t.0.pl[q as usize].hand.len(), t.0.pl[q as usize].life), (h, l));
}
// ---- copies
#[test]
fn copies_of_abilities() {
    let mut t = start();
    on(&mut t, 0, "Rings of Brighthearth");
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    let n = |t: &T| t.0.bf.iter().filter(|m| m.ctrl == 0 && t.0.def(m.card).token).count();
    // without the mana nothing is copied
    t.0.act(0, Action::Ability(k, 0, 0));
    assert_eq!(n(&t), 1, "{}", log(&t));
    let i = at(&t, k);
    t.0.bf[i].tapped = false;
    lands(&mut t, 0, "Mountain", 2);
    t.0.act(0, Action::Ability(k, 0, 0));
    // two Goblins: the copy makes two, then he sees four
    assert_eq!(n(&t), 1 + 2 + 4, "{}", log(&t));
    let mut t = start();
    let b = on(&mut t, 0, "Illusionist's Bracers");
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    let j = at(&t, b);
    t.0.bf[j].attached = k;
    t.0.refresh();
    t.0.act(0, Action::Ability(k, 0, 0));
    assert_eq!(n(&t), 1 + 2, "{}", log(&t));
    // a mana ability isn't copied, and neither is one of something else
    let mut t = start();
    on(&mut t, 0, "Illusionist's Bracers");
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    t.0.act(0, Action::Ability(k, 0, 0));
    assert_eq!(n(&t), 1);
}
#[test]
fn lithoform_engine() {
    let mut t = start();
    let e = on(&mut t, 0, "Lithoform Engine");
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    lands(&mut t, 0, "Mountain", 2);
    t.0.act(0, Action::Ability(k, 0, 0));
    assert_eq!((t.0.bf.iter().filter(|m| m.ctrl == 0 && t.0.def(m.card).token).count(), perm(&t, e).tapped), (3, true), "{}", log(&t));
    // a permanent spell: the copy is a token
    let mut t = start();
    on(&mut t, 0, "Lithoform Engine");
    lands(&mut t, 0, "Mountain", 8);
    t.0.active = 0;
    let f = hold(&mut t, 0, "Solemn Simulacrum");
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!(there(&t, 0, "Solemn Simulacrum"), 2, "{}", log(&t));
}
#[test]
fn twinning_staff_and_jin_gitaxias() {
    let mut t = start();
    on(&mut t, 0, "Twinning Staff");
    let j = on(&mut t, 0, "Jin-Gitaxias, Progress Tyrant");
    let life: i32 = (1..4).map(|q| t.0.pl[q].life).sum();
    t.0.active = 0;
    lands(&mut t, 0, "Mountain", 2);
    let bolt = |t: &mut T| { let f = hold(t, 0, "Lightning Bolt"); t.0.act(0, Action::Cast(f, 0)); t.0.settle() };
    bolt(&mut t);
    assert_eq!(life - (1..4).map(|q| t.0.pl[q].life).sum::<i32>(), 9, "the spell, the copy and one more: {}", log(&t));
    bolt(&mut t);
    assert_eq!(life - (1..4).map(|q| t.0.pl[q].life).sum::<i32>(), 12, "once a turn");
    // the first artifact, instant or sorcery of an opponent is countered
    cast(&mut t, 1, "Llanowar Elves", 0);
    cast(&mut t, 1, "Sol Ring", 0);
    assert_eq!((there(&t, 1, "Llanowar Elves"), in_gy(&t, 1, "Sol Ring")), (1, 1), "{}", log(&t));
    cast(&mut t, 2, "Sol Ring", 0);
    assert_eq!(there(&t, 2, "Sol Ring"), 1);
    assert!(t.0.idx(j).is_some());
    // an artifact of its own player is copied as a token
    upkeep(&mut t, 0);
    cast(&mut t, 0, "Skullclamp", 0);
    assert_eq!(there(&t, 0, "Skullclamp"), 3, "{}", log(&t));
}
// ---- keywords
#[test]
fn jaxis_blitz() {
    let mut t = start();
    for _ in 0..4 { on_top(&mut t, 0, "Ponder") }
    t.0.active = 0;
    cast(&mut t, 0, "Jaxis, the Troublemaker", 1);
    let j = t.0.bf.last().unwrap().id;
    assert!(has(&t, j, HASTE));
    let h = t.0.pl[0].hand.len();
    end(&mut t, 0);
    assert_eq!((there(&t, 0, "Jaxis, the Troublemaker"), t.0.pl[0].hand.len()), (0, h + 1), "{}", log(&t));
    // his copies say the same
    let mut t = start();
    for _ in 0..4 { on_top(&mut t, 0, "Ponder") }
    let j = on(&mut t, 0, "Jaxis, the Troublemaker");
    on(&mut t, 0, "Ulamog, the Defiler");
    on(&mut t, 0, "Goblin Welder");
    hold(&mut t, 0, "Forest");
    t.0.active = 0;
    use_it(&mut t, j, 0);
    let c = t.0.bf.iter().find(|m| m.blitzed).unwrap().id;
    let h = t.0.pl[0].hand.len();
    kill(&mut t, c);
    assert_eq!(t.0.pl[0].hand.len(), h + 1, "{}", log(&t));
}
#[test]
fn impending() {
    let mut t = start();
    cast(&mut t, 0, "Overlord of the Hauntwoods", 1);
    let o = t.0.bf.iter().find(|m| m.card == id(&t, "Overlord of the Hauntwoods")).unwrap().id;
    assert_eq!((perm(&t, o).types & CREATURE, there(&t, 0, "Everywhere"), perm(&t, o).charge), (0, 1, 4), "{}", log(&t));
    for k in 0..4 { assert_eq!(perm(&t, o).types & CREATURE, 0, "{k}"); end(&mut t, 0); upkeep(&mut t, 0) }
    assert!(perm(&t, o).types & CREATURE != 0);
    // the land makes every colour
    let e = t.0.bf.iter().find(|m| m.card == id(&t, "Everywhere")).unwrap().id;
    assert_eq!(t.0.hues_from(0, e), Some(31));
    cast(&mut t, 0, "Overlord of the Hauntwoods", 0);
    let o = t.0.bf.iter().rev().find(|m| m.card == id(&t, "Overlord of the Hauntwoods")).unwrap().id;
    assert!(perm(&t, o).types & CREATURE != 0 && perm(&t, o).charge == 0);
}
#[test]
fn deadeye_navigator() {
    let mut t = start();
    let s = on(&mut t, 0, "Solemn Simulacrum");
    lands(&mut t, 0, "Island", 2);
    let d = enters(&mut t, 0, "Deadeye Navigator");
    assert_eq!((perm(&t, d).mate, perm(&t, s).mate), (s, d), "{}", log(&t));
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    let acts = |t: &T, x: u32| t.0.lent_acts(at(t, x)).len();
    assert_eq!((acts(&t, s), acts(&t, d), acts(&t, k)), (1, 1, 0));
    // the Simulacrum goes and returns, and the Navigator pairs with it again
    let n = there(&t, 0, "Plains") + there(&t, 0, "Forest") + there(&t, 0, "Island") + there(&t, 0, "Swamp") + there(&t, 0, "Mountain");
    t.0.act(0, Action::Ability(s, crate::game::LENT, 0));
    t.0.settle();
    let m = there(&t, 0, "Plains") + there(&t, 0, "Forest") + there(&t, 0, "Island") + there(&t, 0, "Swamp") + there(&t, 0, "Mountain");
    assert_eq!((there(&t, 0, "Solemn Simulacrum"), m), (1, n + 1), "{}", log(&t));
    let i = at(&t, d);
    assert!(t.0.bf[i].mate != 0);
    // unpaired once the other is gone
    let x = t.0.bf[i].mate;
    kill(&mut t, x);
    t.0.refresh();
    assert_eq!((perm(&t, d).mate, acts(&t, d)), (0, 0));
}
#[test]
fn muraganda_raceway() {
    let mut t = start();
    on(&mut t, 0, "Muraganda Raceway");
    t.0.refresh();
    for k in 0..3 {
        assert_eq!(t.0.mana_available(0), 1, "speed {}", k + 1);
        upkeep(&mut t, 0);
        for _ in 0..2 { t.0.lose_life(1, 1) }
        upkeep(&mut t, 1);
        t.0.lose_life(2, 1);
    }
    assert_eq!(t.0.mana_available(0), 2, "{}", log(&t));
}
#[test]
fn druid_class_and_the_broodship() {
    let mut t = start();
    let c = on(&mut t, 0, "Druid Class");
    let l = t.0.pl[0].life;
    let f = enters(&mut t, 0, "Forest");
    assert_eq!(t.0.pl[0].life, l + 1);
    t.0.active = 0;
    let had = t.0.pl[0].land_drops;
    use_it(&mut t, c, 0);
    t.0.refresh();
    assert_eq!(t.0.pl[0].land_drops, had + 1);
    use_it(&mut t, c, 1);
    assert!(perm(&t, f).types & CREATURE != 0 && perm(&t, f).p == 1 && has(&t, f, HASTE), "{}", log(&t));
    enters(&mut t, 0, "Forest");
    assert_eq!(perm(&t, f).p, 2);
    upkeep(&mut t, 0);
    assert_eq!(t.0.pl[0].land_drops, 2);
    let mut t = start();
    let b = on(&mut t, 0, "Exploration Broodship");
    bury(&mut t, 0, "Sol Ring");
    t.0.active = 0;
    t.0.pl[0].pool = [9; 6];
    lands(&mut t, 0, "Forest", 1);
    let i = at(&t, b);
    t.0.bf[i].charge = 3;
    t.0.refresh();
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)) && t.0.pl[0].land_drops == 2 && perm(&t, b).types & CREATURE == 0);
    t.0.bf[i].charge = 8;
    t.0.refresh();
    assert!(perm(&t, b).types & CREATURE != 0 && has(&t, b, FLYING) && t.0.pl[0].land_drops == 2);
    assert!(t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    t.0.settle();
    assert_eq!((there(&t, 0, "Sol Ring"), in_gy(&t, 0, "Forest")), (1, 1), "{}", log(&t));
    bury(&mut t, 0, "Sol Ring");
    lands(&mut t, 0, "Forest", 1);
    assert!(!t.0.legal(0, Action::Cast(From::Gy(1), 0)), "once a turn");
}
#[test]
fn uthros_research_craft() {
    let mut t = start();
    let u = on(&mut t, 0, "Uthros Research Craft");
    for _ in 0..3 { on_top(&mut t, 0, "Forest") }
    cast(&mut t, 0, "Sol Ring", 0);
    assert_eq!(perm(&t, u).charge, 0);
    let i = at(&t, u);
    t.0.bf[i].charge = 11;
    cast(&mut t, 0, "Sol Ring", 0);
    assert_eq!((perm(&t, u).charge, t.0.pl[0].hand.len()), (12, 1));
    t.0.refresh();
    assert!(has(&t, u, FLYING) && (perm(&t, u).p, perm(&t, u).t) == (3, 8), "{}", log(&t));
}
#[test]
fn vraska() {
    let mut t = start();
    lands(&mut t, 0, "Swamp", 6);
    let f = hold(&mut t, 0, "Vraska, Betrayal's Sting");
    let l = t.0.pl[0].life;
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!((t.0.bf.last().unwrap().charge, t.0.pl[0].life), (6, l), "{}", log(&t));
    let mut t = start();
    lands(&mut t, 0, "Swamp", 1);
    lands(&mut t, 0, "Forest", 4);
    let f = hold(&mut t, 0, "Vraska, Betrayal's Sting");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    let v = t.0.bf.last().unwrap().id;
    assert_eq!((perm(&t, v).charge, t.0.pl[0].life), (4, l - 2), "{}", log(&t));
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    use_it(&mut t, v, 1);
    assert!(perm(&t, k).types == ARTIFACT && perm(&t, k).gilded && !usable(&mut t, k, 0), "{}", log(&t));
    upkeep(&mut t, 0);
    let i = at(&t, v);
    t.0.bf[i].charge = 9;
    use_it(&mut t, v, 2);
    assert_eq!(t.0.pl.iter().map(|p| p.poison).max(), Some(9));
}
#[test]
fn amphibian_downpour() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let u = on(&mut t, 2, "Ulamog, the Defiler");
    for _ in 0..4 { on(&mut t, 2, "Sol Ring"); }
    t.0.casts = 1;
    cast(&mut t, 0, "Amphibian Downpour", 0);
    assert_eq!(there(&t, 0, "Amphibian Downpour"), 2, "a token for the spell before it: {}", log(&t));
    for x in [k, u] {
        let v = t.0.view(at(&t, x));
        assert_eq!((v.p, v.t, v.colors), (1, 1, 2), "{}", log(&t));
        assert!(!usable(&mut t, x, 0) || x == u);
    }
}
// ---- costs
#[test]
fn morophon_and_the_defiler() {
    let mut t = start();
    let k = on(&mut t, 0, "Goblin Welder");
    let c = |t: &T, n: &str| { let k = t.0.spell_cost(0, id(t, n), From::Hand(0), 0); (k.c.iter().sum::<u8>(), k.g) };
    assert_eq!(c(&t, "Krenko, Mob Boss"), (2, 2));
    on(&mut t, 0, "Morophon, the Boundless");
    assert_eq!(c(&t, "Krenko, Mob Boss"), (1, 2), "one {{R}} less, not two");
    assert_eq!(c(&t, "Massacre Girl"), (2, 3), "no Goblin");
    assert_eq!(perm(&t, k).p, 2);
    let mut t = start();
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    on(&mut t, 0, "Defiler of Vigor");
    let l = t.0.pl[0].life;
    let f = hold(&mut t, 0, "Llanowar Elves");
    assert!(t.0.legal(0, Action::Cast(f, 0)), "for 2 life");
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!((t.0.pl[0].life, perm(&t, k).counters), (l - 2, 1), "{}", log(&t));
    let f = hold(&mut t, 0, "Goblin Welder");
    assert!(!t.0.legal(0, Action::Cast(f, 0)), "not a red one");
}
#[test]
fn blood_moon_and_the_leyline() {
    let mut t = start();
    let c = on(&mut t, 1, "Command Tower");
    let f = on(&mut t, 1, "Forest");
    on(&mut t, 0, "Blood Moon");
    t.0.refresh();
    let mask = |t: &T, x: u32, p: u8| t.0.hues_from(p, x);
    assert_eq!((mask(&t, c, 1), mask(&t, f, 1)), (Some(8), Some(16)));
    // what would enter tapped is a Mountain already
    let l = enters(&mut t, 0, "The Black Gate");
    assert!(!perm(&t, l).tapped && !said(&t, "3 life"), "{}", log(&t));
    let mut t = start();
    // {G/W}{G/U}{B/G}{R/G}: four colours, or all green, but not four white
    for n in ["Plains", "Island", "Swamp", "Mountain"] { on(&mut t, 0, n); }
    let h = hold(&mut t, 0, "Leyline of the Guildpact");
    assert!(t.0.legal(0, Action::Cast(h, 0)));
    let mut u = start();
    lands(&mut u, 0, "Plains", 4);
    let h2 = hold(&mut u, 0, "Leyline of the Guildpact");
    assert!(!u.0.legal(0, Action::Cast(h2, 0)));
    t.0.act(0, Action::Cast(h, 0));
    t.0.settle();
    for m in &mut t.0.bf { m.tapped = false }
    t.0.refresh();
    let p = t.0.bf.iter().find(|m| m.card == id(&t, "Plains")).unwrap().id;
    let r = on(&mut t, 0, "Sol Ring");
    assert_eq!((mask(&t, p, 0), t.0.view(at(&t, r)).colors), (Some(31), 31));
}
// ---- counterspells
#[test]
fn commandeer() {
    let mut t = start();
    for n in ["Commandeer", "Ponder", "Counterspell"] { hold(&mut t, 0, n); }
    cast(&mut t, 1, "The Eternal Wanderer", 0);
    assert_eq!((there(&t, 0, "The Eternal Wanderer"), there(&t, 1, "The Eternal Wanderer"), t.0.pl[0].hand.len()), (1, 0, 0), "{}", log(&t));
    let m = t.0.bf.iter().find(|m| m.card == id(&t, "The Eternal Wanderer")).unwrap();
    assert_eq!(m.owner, 1);
}
#[test]
fn three_steps_ahead() {
    let mut t = start();
    // nothing to counter: two cards for {2}{U}
    for _ in 0..4 { on_top(&mut t, 0, "Forest") }
    assert!(!can(&mut t, 0, "Three Steps Ahead", 4) && can(&mut t, 0, "Three Steps Ahead", 2));
    let c = |t: &T, x| t.0.spell_cost(0, id(t, "Three Steps Ahead"), From::Hand(0), x).mv();
    assert_eq!((0..7).map(|x| c(&t, x)).collect::<Vec<_>>(), [3, 4, 3, 6, 5, 6, 8]);
    cast(&mut t, 0, "Three Steps Ahead", 2);
    assert_eq!(t.0.pl[0].hand.len(), 1);
    t.0.pl[0].hand.clear();
    hold(&mut t, 0, "Three Steps Ahead");
    lands(&mut t, 0, "Island", 5);
    cast(&mut t, 1, "The Eternal Wanderer", 0);
    assert_eq!((in_gy(&t, 1, "The Eternal Wanderer"), t.0.pl[0].hand.len()), (1, 1), "countered, and cards for the rest of the mana: {}", log(&t));
}
#[test]
fn siren_stormtamer() {
    let mut t = start();
    let s = on(&mut t, 0, "Siren Stormtamer");
    let k = on(&mut t, 0, "Ulamog, the Defiler");
    let _ = k;
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    lands(&mut t, 0, "Island", 1);
    let f = hold(&mut t, 1, "Swords to Plowshares");
    lands(&mut t, 1, "Plains", 1);
    t.0.act(1, Action::At(f, 0, k));
    t.0.settle();
    assert!(t.0.idx(k).is_some() && t.0.idx(s).is_none(), "{}", log(&t));
    // an ability that aims at a creature, but not one that doesn't
    let mut t = start();
    let s = on(&mut t, 0, "Siren Stormtamer");
    on(&mut t, 0, "Krenko, Mob Boss");
    lands(&mut t, 0, "Island", 1);
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    t.0.act(1, Action::Ability(k, 0, 0));
    assert!(t.0.idx(s).is_some());
    let u = on(&mut t, 1, "Ugin, the Ineffable");
    use_it(&mut t, u, 1);
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), t.0.idx(s).is_none()), (1, true), "{}", log(&t));
}
#[test]
fn all_will_be_one() {
    let mut t = start();
    on(&mut t, 0, "All Will Be One");
    let e = on(&mut t, 0, "Llanowar Elves");
    let life = |t: &T| (1..4).map(|q| t.0.pl[q].life).sum::<i32>();
    let was = life(&t);
    let i = at(&t, e);
    t.0.add_counters(i, 3);
    t.0.settle();
    assert_eq!(was - life(&t), 3, "{}", log(&t));
    // a planeswalker comes with loyalty counters, a +1 is one more; an opponent's don't count
    let was = life(&t);
    let w = enters(&mut t, 0, "The Eternal Wanderer");
    assert_eq!(was - life(&t), 5, "{}", log(&t));
    use_it(&mut t, w, 0);
    assert_eq!(was - life(&t), 6);
    enters(&mut t, 1, "The Eternal Wanderer");
    assert_eq!(was - life(&t), 6);
}
// ---- combat
#[test]
fn sting() {
    let mut t = start();
    let s = on(&mut t, 0, "Sting, the Glinting Dagger");
    let e = on(&mut t, 0, "Llanowar Elves");
    let g = on(&mut t, 1, "Goblin Welder");
    let l = on(&mut t, 1, "Llanowar Elves");
    let i = at(&t, s);
    t.0.bf[i].attached = e;
    t.0.active = 0;
    t.0.refresh();
    let i = at(&t, e);
    t.0.bf[i].attacking = Some(1);
    let mut u = T(t.0.shallow());
    u.0.combat_damage(&[(e, 1, vec![g])]);
    u.0.settle();
    assert!(u.0.idx(e).is_some() && u.0.idx(g).is_none() && u.0.bf[u.0.idx(e).unwrap()].dmg == 0, "it strikes first");
    t.0.combat_damage(&[(e, 1, vec![l])]);
    t.0.settle();
    assert_eq!(t.0.idx(e).map(|i| t.0.bf[i].dmg), Some(1), "not against Elves");
}
#[test]
fn brave_the_sands() {
    let mut t = start();
    on(&mut t, 1, "Brave the Sands");
    let b = on(&mut t, 1, "Ulamog, the Defiler");
    let a: Vec<u32> = (0..2).map(|_| on(&mut t, 0, "Krenko, Mob Boss")).collect();
    let life = t.0.pl[1].life;
    t.0.active = 0;
    t.0.phase = Phase::Combat;
    t.0.combat(&a.iter().map(|&x| (x, 1)).collect::<Vec<_>>());
    t.0.settle();
    // seven damage for two 3/3
    assert!(a.iter().all(|&x| t.0.idx(x).is_none()) && t.0.idx(b).is_some(), "{}", log(&t));
    assert_eq!(t.0.pl[1].life, life);
}
#[test]
fn the_aetherspark() {
    let mut t = start();
    let a = on(&mut t, 0, "The Aetherspark");
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    let i = at(&t, a);
    assert!(!t.0.sheathed(&t.0.bf[i]) && !t.0.legal(0, Action::Equip(a, k)));
    t.0.active = 0;
    use_it(&mut t, a, 0);
    assert_eq!((perm(&t, a).attached, perm(&t, a).charge, perm(&t, k).counters), (k, 5, 1), "{}", log(&t));
    assert!(t.0.sheathed(perm(&t, a)));
    attack(&mut t, 0, k, 1);
    assert_eq!(perm(&t, a).charge, 9, "{}", log(&t));
}
#[test]
fn valgavoth() {
    let mut t = start();
    let v = on(&mut t, 0, "Valgavoth, Terror Eater");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    kill(&mut t, k);
    assert_eq!((in_gy(&t, 1, "Krenko, Mob Boss"), t.0.pl[0].exile.len()), (0, 1), "{}", log(&t));
    cast(&mut t, 1, "Ponder", 0);
    assert_eq!(t.0.pl[0].exile.len(), 2);
    let e = on(&mut t, 0, "Llanowar Elves");
    kill(&mut t, e);
    assert_eq!(in_gy(&t, 0, "Llanowar Elves"), 1, "not its own player's");
    t.0.active = 1;
    assert!(!t.0.legal(0, Action::Cast(From::Exile(0), 0)), "only in its own turn");
    t.0.active = 0;
    let l = t.0.pl[0].life;
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)));
    t.0.act(0, Action::Cast(From::Exile(0), 0));
    t.0.settle();
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), t.0.pl[0].life), (1, l - 4), "{}", log(&t));
    kill(&mut t, v);
    assert!(!t.0.legal(0, Action::Cast(From::Exile(0), 0)), "and only while it is there");
}
#[test]
fn march_of_swirling_mist() {
    let mut t = start();
    lands(&mut t, 0, "Island", 2);
    for _ in 0..2 { on(&mut t, 1, "Krenko, Mob Boss"); }
    hold(&mut t, 0, "Ponder");
    let f = hold(&mut t, 0, "March of Swirling Mist");
    assert!(t.0.legal(0, Action::Cast(f, 3)) && !t.0.legal(0, Action::Cast(f, 4)), "one blue card is two mana");
    t.0.act(0, Action::Cast(f, 3));
    t.0.settle();
    assert_eq!((gone(&t, 0, "Ponder"), there(&t, 1, "Krenko, Mob Boss")), (1, 0), "{}", log(&t));
    let f = hold(&mut t, 0, "March of Swirling Mist");
    for m in &mut t.0.bf { m.tapped = false }
    hold(&mut t, 0, "Ponder");
    t.0.act(0, Action::Cast(f, 1));
    assert_eq!(in_hand(&t, 0, "Ponder"), 1, "nothing exiled that isn't needed");
}
#[test]
fn shatterskull_and_the_comet() {
    let mut t = start();
    for q in [1, 3] { on(&mut t, q, "Krenko, Mob Boss"); }
    let left = |t: &T| there(t, 1, "Krenko, Mob Boss") + there(t, 3, "Krenko, Mob Boss");
    cast(&mut t, 0, "Shatterskull Smashing", 3);
    assert_eq!(left(&t), 1, "{}", log(&t));
    let e = on(&mut t, 2, "Ulamog, the Defiler");
    cast(&mut t, 0, "Shatterskull Smashing", 6);
    assert_eq!((left(&t), t.0.idx(e).is_some()), (0, true), "twelve damage among two; the ward isn't paid: {}", log(&t));
    let mut t = start();
    for q in 1..4 { on(&mut t, q, "Krenko, Mob Boss"); }
    cast(&mut t, 0, "Comet Storm", 5);
    assert_eq!((1..4).map(|q| there(&t, q, "Krenko, Mob Boss")).sum::<usize>(), 0, "kicked twice, X is three: {}", log(&t));
}
#[test]
fn chameleon() {
    let mut t = start();
    on(&mut t, 0, "Krenko, Mob Boss");
    let c = enters(&mut t, 0, "Chameleon, Master of Disguise");
    t.0.refresh();
    assert_eq!((perm(&t, c).p, there(&t, 0, "Krenko, Mob Boss")), (3, 2), "another name, so both stay: {}", log(&t));
    let mut t = start();
    bury(&mut t, 0, "Chameleon, Master of Disguise");
    lands(&mut t, 0, "Island", 3);
    t.0.active = 0;
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)), "it wasn't discarded this turn");
    t.0.pl[0].gy.clear();
    hold(&mut t, 0, "Chameleon, Master of Disguise");
    t.0.discard(0, 1);
    assert!(t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    assert_eq!(t.0.spell_cost(0, id(&t, "Chameleon, Master of Disguise"), From::Gy(0), 0).mv(), 3);
}
#[test]
fn mayhem_is_for_once() {
    let mut t = start();
    t.0.active = 0;
    lands(&mut t, 0, "Mountain", 6);
    for q in [1, 2] { on(&mut t, q, "Krenko, Mob Boss"); }
    let c = id(&t, "Chameleon, Master of Disguise");
    t.0.pl[0].hand.push(c);
    t.0.discard(0, 1);
    lands(&mut t, 0, "Island", 3);
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    t.0.settle();
    let x = t.0.bf.iter().position(|m| m.ctrl == 0 && m.types & CREATURE != 0).unwrap();
    t.0.leave(x, How::Destroy);
    t.0.settle();
    for m in &mut t.0.bf { m.tapped = false }
    assert_eq!(in_gy(&t, 0, "Chameleon, Master of Disguise"), 1);
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)), "it has been on the battlefield since: {}", log(&t));
}
/// The pilot casts them, with a use for each on the table.
#[test]
fn the_pilot_has_a_use_for_them() {
    let some = |t: &mut T| for q in 0..4u8 { for n in ["Llanowar Elves", "Solemn Simulacrum"] { on(t, q, n); } };
    let mut idle = vec![];
    for (n, land, k) in [("Avatar's Wrath", "Plains", 5), ("Wheel of Misfortune", "Mountain", 4), ("Season of Gathering", "Forest", 7), ("Praetor's Grasp", "Swamp", 6), ("Druid Class", "Forest", 3),
        ("Rings of Brighthearth", "Island", 4), ("Lithoform Engine", "Island", 5), ("Muraganda Raceway", "Island", 1), ("Vraska, Betrayal's Sting", "Swamp", 7), ("Morophon, the Boundless", "Island", 8), ("Comet Storm", "Mountain", 6)] {
        let mut t = start();
        some(&mut t);
        lands(&mut t, 0, land, k);
        if n == "Comet Storm" { on(&mut t, 1, "Krenko, Mob Boss"); }
        hold(&mut t, 0, n);
        t.0.active = 0;
        t.0.finish_turn();
        if !said(&t, &format!("cast {n}")) && !said(&t, &format!("land: {n}")) { idle.push(n) }
    }
    assert!(idle.is_empty(), "{idle:?}");
}
#[test]
fn keywords_are_read_from_the_text() {
    let t = start();
    let k = |n: &str| t.0.def(id(&t, n)).kw;
    assert!(k("Morophon, the Boundless") & CHANGELING != 0 && k("Amphibian Downpour") & FLASH != 0 && k("Kozilek, the Great Distortion") & MENACE != 0 && k("Valgavoth, Terror Eater") & (FLYING | LIFELINK) == FLYING | LIFELINK);
    assert!(k("Gingerbrute") & HASTE != 0 && k("Massacre Girl") & MENACE != 0 && k("Defiler of Vigor") & TRAMPLE != 0 && k("Exploration Broodship") & FLYING == 0 && k("Uthros Research Craft") & FLYING == 0);
}
/// A person can't aim at a planeswalker that is worn, and says whose library it is.
#[test]
fn a_worn_planeswalker_is_safe() {
    let mut t = start();
    let a = on(&mut t, 1, "The Aetherspark");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.active = 0;
    let n = t.0.attack_targets(perm(&t, e)).len();
    let i = at(&t, a);
    t.0.bf[i].attached = k;
    assert_eq!(t.0.attack_targets(perm(&t, e)).len(), n - 1);
}
// ---- what a review found
/// Both test decks at one table, so that the cards of both halves meet.
fn mixed() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let f = |s: &str| (s.to_string(), std::fs::read_to_string(format!("src/tests/{s}.json")).unwrap());
    let db = D.get_or_init(|| Db::load_with(".", &["sai".into(), "ghalta".into()], vec![f("names"), f("named")]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("names"), k("named"), k("sai"), k("ghalta")], 7));
    t.0.turn = 5;
    t.0.pl[0].land_drops = 1;
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    t.0.log = Some(vec![]);
    t
}
#[test]
fn a_printed_mountain_under_the_moon() {
    let mut t = mixed();
    let of: Vec<u32> = ["Stomping Ground", "Everywhere", "Command Tower", "Mountain", "Forest"].map(|n| on(&mut t, 0, n)).to_vec();
    let m = on(&mut t, 1, "Blood Moon");
    t.0.refresh();
    assert_eq!(of.iter().map(|&x| t.0.hues_from(0, x)).collect::<Vec<_>>(), [Some(8), Some(8), Some(8), Some(8), Some(16)]);
    // and what enters now has no counters (it has lost that ability)
    let d = enters(&mut t, 0, "Dark Depths");
    assert_eq!((perm(&t, d).charge, t.0.hues_from(0, d)), (0, Some(8)));
    kill(&mut t, m);
    assert!(t.0.idx(d).is_none() && there(&t, 0, "Marit Lage") == 1 && t.0.hues_from(0, of[0]) == Some(8 | 16), "{}", log(&t));
}
#[test]
fn an_x_counts_for_the_winnower() {
    let mut t = mixed();
    on(&mut t, 1, "Void Winnower");
    t.0.active = 0;
    // {X}{G}{G}: odd with X = 1; {X}{U}: even with X = 1
    assert!(can(&mut t, 0, "Open the Way", 1) && !can(&mut t, 0, "Open the Way", 2));
    assert!(can(&mut t, 0, "March of Swirling Mist", 2) && !can(&mut t, 0, "March of Swirling Mist", 1));
    // (further targets are no part of the mana value)
    on(&mut t, 0, "Llanowar Elves");
    let v = |x| t.0.spell_view(id(&t, "Twinflame"), 0, x, true).mv;
    assert_eq!((v(0), v(1), v(2)), (2, 2, 2));
    let c = id(&t, "Comet Storm");
    assert_eq!(t.0.spell_view(c, 0, 3, true).mv, t.0.def(c).mv + 3);
}
#[test]
fn nobody_wins_against_an_angel() {
    let mut t = mixed();
    let a = on(&mut t, 0, "Platinum Angel");
    on(&mut t, 1, "Felidar Sovereign");
    t.0.pl[1].life = 60;
    upkeep(&mut t, 1);
    assert!(!t.0.over && t.0.pl.iter().all(|q| q.alive) && [t.life(0), t.life(2), t.life(3)] == [40; 3], "{}", log(&t));
    assert!(said(&t, "can't win the game"));
    kill(&mut t, a);
    upkeep(&mut t, 1);
    assert!(t.0.over);
}
#[test]
fn what_has_no_equip_ability() {
    let mut t = mixed();
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    on(&mut t, 0, "Forge Anew");
    let (a, b, g) = (on(&mut t, 0, "The Aetherspark"), on(&mut t, 0, "Bloodthirsty Blade"), on(&mut t, 0, "Conqueror's Flail"));
    t.0.active = 0;
    t.0.pl[0].pool = [99; 6];
    assert!(!t.0.legal(0, Action::Equip(a, k)) && !t.0.legal(0, Action::Equip(b, k)) && t.0.legal(0, Action::Equip(g, k)));
}
#[test]
fn an_illusion_is_equipped() {
    let mut t = mixed();
    on(&mut t, 1, "Krenko, Mob Boss");
    let g = on(&mut t, 0, "Lightning Greaves");
    let i = enters(&mut t, 0, "Phantasmal Image");
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.active = 0;
    t.0.act(0, Action::Equip(g, i));
    t.0.settle();
    assert!(t.0.idx(i).is_none() && in_gy(&t, 0, "Phantasmal Image") == 1 && perm(&t, g).attached == 0, "{}", log(&t));
    t.0.act(0, Action::Equip(g, e));
    assert_eq!(perm(&t, g).attached, e);
}
#[test]
fn an_illusion_is_enchanted() {
    let mut t = mixed();
    on(&mut t, 1, "Krenko, Mob Boss");
    let i = enters(&mut t, 0, "Phantasmal Image");
    lands(&mut t, 0, "Plains", 1);
    // (the only creature that could wear it)
    let k = t.0.bf.iter().find(|m| m.ctrl == 1 && m.types & CREATURE != 0).unwrap().id;
    kill(&mut t, k);
    t.0.attach_next(i);
    cast(&mut t, 0, "Pariah", 0);
    assert!(t.0.idx(i).is_none() && said(&t, "became a target") && in_gy(&t, 0, "Pariah") == 1, "{}", log(&t));
}
#[test]
fn omniscience_and_what_is_paid_besides() {
    let mut t = mixed();
    on(&mut t, 0, "Omniscience");
    for n in ["Krenko, Mob Boss", "Llanowar Elves"] { on(&mut t, 0, n); }
    let c = |t: &T, n: &str, x: i32| { let c = t.0.spell_cost(0, id(t, n), From::Hand(0), x); (c.g, c.c[0], c.c[3]) };
    assert_eq!((c(&t, "Twinflame", 0), c(&t, "Twinflame", 1), c(&t, "Twinflame", 2)), ((0, 0, 0), (2, 0, 1), (4, 0, 2)));
    assert_eq!((c(&t, "Call the Coppercoats", 0), c(&t, "Call the Coppercoats", 1)), ((0, 0, 0), (1, 1, 0)));
    assert_eq!((c(&t, "Comet Storm", 0), c(&t, "Comet Storm", 1).2), ((0, 0, 0), 2));
}
#[test]
fn four_cards_of_another_library() {
    let mut t = mixed();
    on(&mut t, 1, "Aven Mindcensor");
    for q in 1..4 { t.0.pl[q].library.clear(); on_top(&mut t, q as u8, "Sol Ring"); for _ in 0..5 { on_top(&mut t, q as u8, "Forest") } }
    lands(&mut t, 0, "Swamp", 3);
    cast(&mut t, 0, "Praetor's Grasp", 0);
    let e: Vec<CardId> = t.0.pl[0].exile.iter().map(|e| e.card).collect();
    assert_eq!(e, [id(&t, "Forest")], "{}", log(&t));
}
#[test]
fn one_world_at_a_time() {
    let mut t = mixed();
    on(&mut t, 0, "Concordant Crossroads");
    enters(&mut t, 1, "Concordant Crossroads");
    assert_eq!((there(&t, 0, "Concordant Crossroads"), there(&t, 1, "Concordant Crossroads"), in_gy(&t, 0, "Concordant Crossroads")), (0, 1, 1));
}
#[test]
fn modes_of_a_season_in_words() {
    let mut t = mixed();
    on(&mut t, 0, "Llanowar Elves");
    for n in ["Season of Gathering", "Season of Weaving"] { cast(&mut t, 0, n, 0); }
    println!("{}", log(&t));
    assert!(said(&t, "times: a +1/+1 counter") && said(&t, "a token copy"), "{}", log(&t));
}
#[test]
fn nezahal_steps_out_only_in_answer() {
    let mut t = mixed();
    let n = on(&mut t, 0, "Nezahal, Primal Tide");
    for _ in 0..5 { hold(&mut t, 0, "Forest"); }
    t.0.pl[0].land_drops = 0;
    t.0.active = 0;
    t.0.finish_turn();
    assert!(t.0.idx(n).is_some() && !said(&t, "activate Nezahal"), "{}", log(&t));
    t.0.phase = Phase::Main1;
    cast(&mut t, 1, "Swords to Plowshares", 0);
    assert!(t.0.idx(n).is_none() && t.0.pl[0].hand.len() == 3, "{}", log(&t));
    end(&mut t, 1);
    assert!(there(&t, 0, "Nezahal, Primal Tide") == 1, "{}", log(&t));
}
#[test]
fn a_shepherds_elves_grow_for_an_attack() {
    let mut t = mixed();
    let s = on(&mut t, 0, "Allosaurus Shepherd");
    for _ in 0..5 { on(&mut t, 0, "Llanowar Elves"); }
    lands(&mut t, 0, "Forest", 6);
    t.0.active = 0;
    t.0.finish_turn();
    assert!(said(&t, "activate Allosaurus Shepherd"), "{}", log(&t));
    let _ = s;
}
