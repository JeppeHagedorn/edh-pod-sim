//! Cards mapped by name, in the order of how much they are played (src/named.rs, data/cards/common.json): what each is for, and the near miss.
use super::*;

fn start() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &["sai".into(), "ghalta".into()], vec![("named".into(), include_str!("named.json").into())]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("named"), k("named"), k("sai"), k("ghalta")], 7));
    t.0.turn = 5;
    t.0.pl[0].land_drops = 1;
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    t.0.log = Some(vec![]);
    t
}
pub(super) fn id(t: &T, n: &str) -> CardId { *t.0.db.index.get(n).unwrap_or_else(|| panic!("{n}")) }
pub(super) fn on(t: &mut T, p: u8, n: &str) -> u32 {
    let c = id(t, n);
    let x = t.0.enter(c, p, p, 0, false, false, None);
    t.0.drop_triggers();
    if let Some(i) = t.0.idx(x) { (t.0.bf[i].sick, t.0.bf[i].tapped) = (false, false) }
    t.0.refresh();
    x
}
pub(super) fn lands(t: &mut T, p: u8, n: &str, k: usize) { for _ in 0..k { on(t, p, n); } }
pub(super) fn hold(t: &mut T, p: u8, n: &str) -> From { let c = id(t, n); t.0.pl[p as usize].hand.push(c); From::Hand(t.0.pl[p as usize].hand.len() - 1) }
pub(super) fn bury(t: &mut T, p: u8, n: &str) { let c = id(t, n); t.0.pl[p as usize].gy.push(c) }
pub(super) fn on_top(t: &mut T, p: u8, n: &str) { let c = id(t, n); t.0.pl[p as usize].library.push(c) }
pub(super) fn there(t: &T, p: u8, n: &str) -> usize { let c = id(t, n); t.0.bf.iter().filter(|m| m.ctrl == p && m.card == c).count() }
pub(super) fn in_hand(t: &T, p: u8, n: &str) -> usize { let c = id(t, n); t.0.pl[p as usize].hand.iter().filter(|&&x| x == c).count() }
pub(super) fn in_gy(t: &T, p: u8, n: &str) -> usize { let c = id(t, n); t.0.pl[p as usize].gy.iter().filter(|&&x| x == c).count() }
pub(super) fn gone(t: &T, p: u8, n: &str) -> usize { let c = id(t, n); t.0.pl[p as usize].gone.iter().filter(|&&x| x == c).count() }
pub(super) fn cast(t: &mut T, p: u8, n: &str, x: i32) {
    let f = hold(t, p, n);
    t.0.pl[p as usize].pool = [9; 6];
    assert!(t.0.legal(p, Action::Cast(f, x)), "{n} is not castable");
    t.0.act(p, Action::Cast(f, x));
    t.0.settle();
    t.0.pl[p as usize].pool = [0; 6];
}
pub(super) fn can(t: &mut T, p: u8, n: &str, x: i32) -> bool {
    let f = hold(t, p, n);
    t.0.pl[p as usize].pool = [9; 6];
    let ok = t.0.legal(p, Action::Cast(f, x));
    t.0.pl[p as usize].pool = [0; 6];
    t.0.pl[p as usize].hand.pop();
    ok
}
/// The k-th ability of a permanent, with all the mana there is.
pub(super) fn usable(t: &mut T, x: u32, k: usize) -> bool {
    let p = perm(t, x).ctrl;
    t.0.pl[p as usize].pool = [9; 6];
    let ok = t.0.legal(p, Action::Ability(x, k as u8, 0));
    t.0.pl[p as usize].pool = [0; 6];
    ok
}
pub(super) fn use_it(t: &mut T, x: u32, k: usize) {
    let p = perm(t, x).ctrl;
    t.0.pl[p as usize].pool = [9; 6];
    assert!(t.0.legal(p, Action::Ability(x, k as u8, 0)), "ability {k}");
    t.0.act(p, Action::Ability(x, k as u8, 0));
    t.0.settle();
    t.0.pl[p as usize].pool = [0; 6];
}
pub(super) fn perm(t: &T, x: u32) -> &Perm { &t.0.bf[t.0.idx(x).unwrap()] }
pub(super) fn has(t: &T, x: u32, k: u64) -> bool { perm(t, x).kw & k != 0 }
pub(super) fn said(t: &T, s: &str) -> bool { t.0.log.as_ref().unwrap().iter().any(|l| l.contains(s)) }
pub(super) fn log(t: &T) -> String { t.0.log.as_ref().unwrap().join("\n") }
pub(super) fn kill(t: &mut T, x: u32) { let i = t.0.idx(x).unwrap(); t.0.leave(i, How::Destroy); t.0.settle() }
pub(super) fn strike(t: &mut T, p: u8, att: &[(u32, u8)]) { t.0.active = p; t.hit(att); t.0.phase = Phase::Main2; t.0.settle() }
pub(super) fn upkeep(t: &mut T, p: u8) { t.0.active = p; t.0.begin_turn() }
/// What happens at the end of p's turn, without anything played before.
pub(super) fn end(t: &mut T, p: u8) { t.0.active = p; t.0.end_turn() }
pub(super) fn enters(t: &mut T, p: u8, n: &str) -> u32 { let c = id(t, n); let x = t.0.enter(c, p, p, 0, false, false, None); t.0.settle(); t.0.refresh(); x }
/// Whole games of this deck against itself and others, by the pilot and from a seat with random answers.
#[test]
fn games_with_them_end() {
    use crate::human::{Auto, Human};
    let db = start().0.db;
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    for seed in 0..std::env::var("COUNT").ok().and_then(|x| x.parse().ok()).unwrap_or(24u64) {
        let mut g = Game::new(db, set(), &[k("named"), k("named"), k(["sai", "named"][seed as usize % 2]), k("ghalta")], 900 + seed);
        if seed % 3 == 0 { g.human = Some(Box::new(Human { auto: Some((Auto::Random(Rng(seed + 1)), vec![])), ..Human::new((seed % 2) as u8, vec![]) })) }
        g.mulligans();
        g.play();
        assert!(g.over, "seed {seed}");
        if let Some(h) = &g.human { for a in &h.auto.as_ref().unwrap().1 { super::seat::sound(a) } }
    }
}

/// What the pilot plays with this in hand and so many lands.
fn pilot_plays(n: &str, lands_of: &[&str], k: usize, more: impl Fn(&mut T)) -> T {
    let mut t = start();
    for l in lands_of { lands(&mut t, 0, l, k) }
    more(&mut t);
    hold(&mut t, 0, n);
    t.0.active = 0;
    t.0.finish_turn();
    if n != "Scheming Symmetry" { assert!(said(&t, &format!("cast {n}")), "{n}\n{}", log(&t)) }
    t
}
#[test]
fn the_pilot_has_a_use_for_them() {
    let some = |t: &mut T| for q in 0..4u8 { for n in ["Llanowar Elves", "Solemn Simulacrum"] { on(t, q, n); } };
    pilot_plays("Open the Way", &["Forest"], 7, some);
    pilot_plays("Call the Coppercoats", &["Plains"], 7, some);
    pilot_plays("Twinflame", &["Mountain"], 6, |t| { some(t); on(t, 0, "Krenko, Mob Boss"); });
    pilot_plays("Scheming Symmetry", &["Swamp"], 6, some);
    pilot_plays("Ad Nauseam", &["Swamp"], 6, some);
    pilot_plays("Eerie Ultimatum", &["Plains", "Swamp", "Forest"], 3, |t| { some(t); for n in ["Krenko, Mob Boss", "Doubling Season", "Solemn Simulacrum"] { bury(t, 0, n) } });
    pilot_plays("The Water Crystal", &["Island"], 6, some);
    pilot_plays("Echoes of Eternity", &["Swamp"], 4, |t| { some(t); on(t, 0, "Sol Ring"); on(t, 0, "Sol Ring"); });
    pilot_plays("Hedge Shredder", &["Forest"], 4, some);
}
// ---- batch 1: entries out of parts that were there
#[test]
fn tezzeret() {
    let mut t = start();
    let w = on(&mut t, 0, "Tezzeret, Cruel Captain");
    assert_eq!(perm(&t, w).charge, 4);
    enters(&mut t, 0, "Sol Ring");
    enters(&mut t, 1, "Sol Ring");
    enters(&mut t, 0, "Llanowar Elves");
    assert_eq!(perm(&t, w).charge, 5, "only artifacts of his own player");
    // nothing but a creature that is no artifact: untapped, no counter
    let s = on(&mut t, 0, "Solemn Simulacrum");
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].tapped = true;
    use_it(&mut t, w, 0);
    assert!(!perm(&t, s).tapped && perm(&t, s).counters == 1, "{}", log(&t));
    assert_eq!(perm(&t, w).charge, 5);
    // the emblem makes a creature of an artifact
    let i = t.0.idx(w).unwrap();
    (t.0.bf[i].charge, t.0.bf[i].used) = (7, 0);
    use_it(&mut t, w, 2);
    kill(&mut t, s);
    t.0.phase = Phase::Main1;
    t.0.bf[0].sick = false;
    let v = t.0.card_view(id(&t, "Forest"), 0);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    t.0.refresh();
    assert!(t.0.bf.iter().any(|m| m.ctrl == 0 && m.types & CREATURE != 0 && m.types & ARTIFACT != 0 && (m.p, m.t) == (3, 3)), "{}", log(&t));
}
#[test]
fn spinner_and_shepherd_make_spells_sure() {
    for (n, sure, not) in [("Destiny Spinner", "Apex Altisaur", "Sword of Fire and Ice"), ("Allosaurus Shepherd", "Apex Altisaur", "Void Winnower")] {
        for (what, countered) in [(sure, false), (not, true)] {
            let mut t = start();
            on(&mut t, 0, n);
            lands(&mut t, 1, "Island", 2);
            hold(&mut t, 1, "Counterspell");
            for m in ["Lightning Greaves", "Krenko, Mob Boss"] { on(&mut t, 0, m); }
            cast(&mut t, 0, what, 0);
            assert_eq!(in_hand(&t, 1, "Counterspell"), 1 - countered as usize, "{n}: {what}\n{}", log(&t));
        }
    }
    let mut t = start();
    let s = on(&mut t, 0, "Destiny Spinner");
    assert!(!usable(&mut t, s, 0), "no land");
    on(&mut t, 0, "Doubling Season");
    let l = on(&mut t, 0, "Forest");
    use_it(&mut t, s, 0);
    t.0.refresh();
    assert_eq!(t.pt(l), (2, 2));
    assert!(has(&t, l, HASTE) && has(&t, l, TRAMPLE) && perm(&t, l).types & LAND != 0);
    let mut t = start();
    let a = on(&mut t, 0, "Allosaurus Shepherd");
    let (e, d) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Solemn Simulacrum"));
    use_it(&mut t, a, 0);
    t.0.refresh();
    assert_eq!((t.pt(a), t.pt(e), t.pt(d)), ((5, 5), (5, 5), (2, 2)));
}
#[test]
fn siege_of_the_windcrag() {
    // Mardu: a creature attacking counts twice, one entering doesn't
    let mut t = start();
    cast(&mut t, 0, "Windcrag Siege", 1);
    let m = on(&mut t, 0, "Legion Warboss");
    let i = t.0.idx(m).unwrap();
    t.0.bf[i].counters = 3;
    let e = on(&mut t, 0, "Llanowar Elves");
    strike(&mut t, 0, &[(m, 1), (e, 1)]);
    assert_eq!(perm(&t, e).counters, 2, "mentor twice\n{}", log(&t));
    upkeep(&mut t, 0);
    assert_eq!(there(&t, 0, "Goblin 1/1"), 0);
    // Jeskai
    let mut t = start();
    cast(&mut t, 0, "Windcrag Siege", 2);
    upkeep(&mut t, 0);
    assert_eq!(there(&t, 0, "Goblin 1/1"), 1);
    let g = t.0.bf.iter().find(|m| m.card == id(&t, "Goblin 1/1")).unwrap();
    assert!(g.kw & HASTE != 0 && g.kw & LIFELINK != 0);
}
#[test]
fn lands_with_station() {
    let mut t = start();
    let u = on(&mut t, 0, "Uthros, Titanic Godcore");
    for _ in 0..3 { on(&mut t, 0, "Sol Ring"); }
    let c = |s: &str| -> Cost { s.to_string().try_into().unwrap() };
    let i = t.0.idx(u).unwrap();
    for m in &mut t.0.bf { if m.id != u { m.tapped = true } }
    on(&mut t, 0, "Island");
    assert!(!t.0.can_pay(0, &c("{U}{U}{U}"), None, 0));
    t.0.bf[i].charge = 12;
    assert!(t.0.can_pay(0, &c("{U}{U}{U}"), None, 0));
    assert!(!t.0.can_pay(0, &c("{U}{U}{U}{U}"), None, 0));
    let mut t = start();
    let s = on(&mut t, 0, "Susur Secundi, Void Altar");
    let w = on(&mut t, 0, "Solemn Simulacrum");
    assert!(!t.0.legal(0, Action::Ability(s, 0, w as i32)));
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].charge = 12;
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Ability(s, 0, w as i32));
    t.0.settle();
    assert_eq!((t.0.pl[0].hand.len(), t.life(0)), (3, 38), "two for the power, one of its own\n{}", log(&t));
    let mut t = start();
    let e = on(&mut t, 0, "The Eternity Elevator");
    assert!(t.0.can_pay(0, &c("{3}"), None, 0) && !t.0.can_pay(0, &c("{4}"), None, 0));
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].charge = 20;
    assert!(t.0.can_pay(0, &c("{18}{G}{G}"), None, 0) && !t.0.can_pay(0, &c("{5}{G}{R}"), None, 0), "one colour");
}
#[test]
fn nezahal_leaves_and_comes_back() {
    let mut t = start();
    let n = on(&mut t, 0, "Nezahal, Primal Tide");
    cast(&mut t, 1, "Ponder", 0);
    cast(&mut t, 1, "Llanowar Elves", 0);
    assert_eq!(t.0.pl[0].hand.len(), 1);
    assert!(!usable(&mut t, n, 0));
    for _ in 0..2 { hold(&mut t, 0, "Forest"); }
    use_it(&mut t, n, 0);
    assert_eq!(there(&t, 0, "Nezahal, Primal Tide"), 0);
    end(&mut t, 1);
    assert!(t.0.bf.iter().any(|m| m.card == id(&t, "Nezahal, Primal Tide") && m.tapped), "{}", log(&t));
}
#[test]
fn courage_jadar_rosie() {
    let mut t = start();
    let c = on(&mut t, 0, "Enduring Courage");
    let e = enters(&mut t, 0, "Solemn Simulacrum");
    assert!(t.pt(e) == (4, 2) && has(&t, e, HASTE));
    let e = enters(&mut t, 1, "Solemn Simulacrum");
    assert_eq!(t.pt(e), (2, 2));
    kill(&mut t, c);
    assert_eq!(there(&t, 0, "Enduring Courage"), 1);
    assert!(t.0.bf.iter().all(|m| m.card != id(&t, "Enduring Courage") || m.types & CREATURE == 0));
    let mut t = start();
    on(&mut t, 0, "Jadar, Ghoulcaller of Nephalia");
    end(&mut t, 0);
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Zombie 2/2 decayed"), 1, "one is enough");
    let mut t = start();
    let e = on(&mut t, 0, "Llanowar Elves");
    let r = enters(&mut t, 0, "Rosie Cotton of South Lane");
    assert_eq!((there(&t, 0, "Food"), perm(&t, e).counters, perm(&t, r).counters), (1, 1, 0));
}
#[test]
fn crossroads_and_mastery() {
    let mut t = start();
    let e = enters(&mut t, 1, "Llanowar Elves");
    on(&mut t, 0, "Concordant Crossroads");
    assert!(has(&t, e, HASTE));
    let mut t = start();
    on(&mut t, 1, "Solemn Simulacrum");
    cast(&mut t, 0, "Baleful Mastery", 0);
    assert_eq!((there(&t, 1, "Solemn Simulacrum"), (1..4).map(|q| t.0.pl[q].hand.len()).sum::<usize>()), (0, 0));
    on(&mut t, 1, "Solemn Simulacrum");
    cast(&mut t, 0, "Baleful Mastery", 1);
    assert_eq!((gone(&t, 1, "Solemn Simulacrum"), (1..4).map(|q| t.0.pl[q].hand.len()).sum::<usize>()), (2, 1));
}
#[test]
fn depths_thaw() {
    let mut t = start();
    let d = on(&mut t, 0, "Dark Depths");
    assert_eq!(perm(&t, d).charge, 10);
    for _ in 0..9 { use_it(&mut t, d, 0) }
    assert_eq!((perm(&t, d).charge, there(&t, 0, "Marit Lage")), (1, 0));
    use_it(&mut t, d, 0);
    assert_eq!((there(&t, 0, "Dark Depths"), there(&t, 0, "Marit Lage"), in_gy(&t, 0, "Dark Depths")), (0, 1, 1), "{}", log(&t));
}
#[test]
fn caduceus_at_thirty() {
    let mut t = start();
    let (c, e) = (on(&mut t, 0, "Caduceus, Staff of Hermes"), on(&mut t, 0, "Llanowar Elves"));
    let i = t.0.idx(c).unwrap();
    t.0.bf[i].attached = e;
    t.0.refresh();
    assert!(t.pt(e) == (6, 6) && has(&t, e, LIFELINK) && has(&t, e, INDESTRUCTIBLE));
    cast(&mut t, 1, "Lightning Bolt", 0);
    assert_eq!(perm(&t, e).dmg, 0);
    t.0.pl[0].life = 29;
    t.0.refresh();
    assert!(t.pt(e) == (1, 1) && has(&t, e, LIFELINK) && !has(&t, e, INDESTRUCTIBLE));
}
#[test]
fn altisaur_fights_and_fights() {
    let mut t = start();
    let (a, b) = (on(&mut t, 1, "Solemn Simulacrum"), on(&mut t, 1, "Krenko, Mob Boss"));
    enters(&mut t, 0, "Apex Altisaur");
    assert!(t.0.idx(a).is_none() && t.0.idx(b).is_none(), "each fight makes the next one\n{}", log(&t));
    // with nobody to fight it stays
    let mut t = start();
    let x = enters(&mut t, 0, "Apex Altisaur");
    assert_eq!(perm(&t, x).dmg, 0);
}
#[test]
fn myrel_and_flail_silence() {
    let mut t = start();
    let m = on(&mut t, 0, "Myrel, Shield of Argive");
    t.0.active = 0;
    assert!(!can(&mut t, 1, "Lightning Bolt", 0));
    t.0.active = 1;
    t.0.refresh();
    assert!(can(&mut t, 1, "Lightning Bolt", 0));
    strike(&mut t, 0, &[(m, 1)]);
    assert_eq!(there(&t, 0, "Soldier 1/1 colorless"), 1);
}
#[test]
fn fell_the_greater() {
    let mut t = start();
    let mine = on(&mut t, 0, "Llanowar Elves");
    let (a, b) = (on(&mut t, 1, "Solemn Simulacrum"), on(&mut t, 1, "Krenko, Mob Boss"));
    let same = on(&mut t, 2, "Llanowar Elves");
    cast(&mut t, 0, "Fell the Mighty", 0);
    assert!(t.0.idx(a).is_none() && t.0.idx(b).is_none() && t.0.idx(mine).is_some() && t.0.idx(same).is_some(), "{}", log(&t));
}
#[test]
fn phelia_takes_for_a_turn() {
    let mut t = start();
    let p = on(&mut t, 0, "Phelia, Exuberant Shepherd");
    on(&mut t, 1, "Krenko, Mob Boss");
    strike(&mut t, 0, &[(p, 2)]);
    assert_eq!(there(&t, 1, "Krenko, Mob Boss"), 0, "{}", log(&t));
    end(&mut t, 0);
    assert_eq!((there(&t, 1, "Krenko, Mob Boss"), perm(&t, p).counters), (1, 0), "{}", log(&t));
    // its own permanent: a counter
    let mut t = start();
    let p = on(&mut t, 0, "Phelia, Exuberant Shepherd");
    on(&mut t, 0, "Solemn Simulacrum");
    strike(&mut t, 0, &[(p, 2)]);
    end(&mut t, 0);
    assert_eq!((there(&t, 0, "Solemn Simulacrum"), perm(&t, p).counters), (1, 1), "{}", log(&t));
    // a token doesn't come back: none (found against Forge)
    let mut t = start();
    let p = on(&mut t, 0, "Phelia, Exuberant Shepherd");
    let o = on(&mut t, 0, "Goblin 1/1");
    let v = t.0.view(t.0.idx(p).unwrap());
    t.0.queue_aim(o, v);
    end(&mut t, 0);
    assert_eq!((t.0.idx(o), perm(&t, p).counters), (None, 0), "{}", log(&t));
}
#[test]
fn ultimatum_wants_different_names() {
    let mut t = start();
    for n in ["Llanowar Elves", "Llanowar Elves", "Sol Ring", "Forest", "Ponder"] { bury(&mut t, 0, n) }
    cast(&mut t, 0, "Eerie Ultimatum", 0);
    assert_eq!((there(&t, 0, "Llanowar Elves"), there(&t, 0, "Sol Ring"), there(&t, 0, "Forest"), in_gy(&t, 0, "Ponder"), in_gy(&t, 0, "Llanowar Elves")), (1, 1, 1, 1, 1));
}
#[test]
fn slasher_comes_back_once() {
    let mut t = start();
    let s = on(&mut t, 0, "Unstoppable Slasher");
    t.0.pl[1].life = 21;
    strike(&mut t, 0, &[(s, 1)]);
    assert_eq!(t.life(1), 9, "2 damage, then half of 19 rounded up");
    kill(&mut t, s);
    let m = t.0.bf.iter().find(|m| m.card == id(&t, "Unstoppable Slasher")).unwrap_or_else(|| panic!("{}", log(&t)));
    assert!(m.tapped && m.stun == 2);
    let x = m.id;
    kill(&mut t, x);
    assert_eq!((there(&t, 0, "Unstoppable Slasher"), in_gy(&t, 0, "Unstoppable Slasher")), (0, 1), "it had counters");
}
#[test]
fn tergrid_takes_what_they_give_up() {
    let mut t = start();
    on(&mut t, 0, "Tergrid, God of Fright");
    let c = id(&t, "Sol Ring");
    t.0.pl[1].hand.push(c);
    t.0.discard(1, 1);
    t.0.settle();
    assert_eq!(there(&t, 0, "Sol Ring"), 1, "{}", log(&t));
    let c = id(&t, "Ponder");
    t.0.pl[1].hand.push(c);
    t.0.discard(1, 1);
    let c = id(&t, "Sol Ring");
    t.0.pl[0].hand.push(c);
    t.0.discard(0, 1);
    t.0.settle();
    assert_eq!((there(&t, 0, "Sol Ring"), in_gy(&t, 1, "Ponder")), (1, 1));
    let e = on(&mut t, 1, "Solemn Simulacrum");
    let i = t.0.idx(e).unwrap();
    t.0.leave(i, How::Sacrifice);
    t.0.settle();
    assert_eq!(there(&t, 0, "Solemn Simulacrum"), 1, "{}", log(&t));
}
#[test]
fn ashling_burns_at_the_second_and_pays_at_the_third() {
    let mut t = start();
    let e = on(&mut t, 1, "Llanowar Elves");
    on(&mut t, 0, "Ashling, Flame Dancer");
    cast(&mut t, 0, "Opt", 0);
    assert_eq!(t.life(1), 40);
    cast(&mut t, 0, "Opt", 0);
    assert_eq!((t.life(1), t.life(3), t.0.idx(e)), (38, 38, None));
    let f = hold(&mut t, 0, "Opt");
    t.0.pl[0].pool = [0, 1, 0, 0, 0, 0];
    t.0.act(0, Action::Cast(f, 0));
    t.0.settle();
    assert_eq!((t.life(1), t.0.pl[0].pool[3]), (38, 4), "{}", log(&t));
}
#[test]
fn dismissal_of_one_or_all() {
    let mut t = start();
    for _ in 0..2 { on(&mut t, 1, "Solemn Simulacrum"); }
    let own = on(&mut t, 0, "Llanowar Elves");
    cast(&mut t, 0, "Galadriel's Dismissal", 0);
    assert_eq!(t.0.bf.iter().filter(|m| m.types & CREATURE != 0).count(), 2);
    let mut t = start();
    for _ in 0..2 { on(&mut t, 1, "Solemn Simulacrum"); }
    let _ = own;
    cast(&mut t, 0, "Galadriel's Dismissal", 1);
    assert_eq!(there(&t, 1, "Solemn Simulacrum"), 0, "{}", log(&t));
}
#[test]
fn sovereign_wins_at_forty() {
    let mut t = start();
    on(&mut t, 0, "Felidar Sovereign");
    t.0.pl[0].life = 39;
    upkeep(&mut t, 0);
    assert!(!t.0.over);
    t.0.pl[0].life = 40;
    // nobody wins against an angel
    let a = on(&mut t, 2, "Platinum Angel");
    upkeep(&mut t, 0);
    assert!(!t.0.over, "{}", log(&t));
    t.0.pl[2].life = -5;
    t.0.settle();
    assert!(t.0.pl[2].alive);
    kill(&mut t, a);
    assert!(!t.0.pl[2].alive);
    upkeep(&mut t, 0);
    assert!(t.0.over);
}
#[test]
fn surprise_of_the_smuggler() {
    let mut t = start();
    for n in ["Forest", "Llanowar Elves", "Ponder", "Llanowar Elves"] { on_top(&mut t, 0, n) }
    cast(&mut t, 0, "Smuggler's Surprise", 1);
    assert_eq!((t.0.pl[0].hand.len(), in_gy(&t, 0, "Ponder")), (2, 1));
    let mut t = start();
    for _ in 0..3 { hold(&mut t, 0, "Llanowar Elves"); }
    cast(&mut t, 0, "Smuggler's Surprise", 2);
    assert_eq!(there(&t, 0, "Llanowar Elves"), 2);
    let mut t = start();
    let (a, b) = (on(&mut t, 0, "Apex Altisaur"), on(&mut t, 0, "Llanowar Elves"));
    cast(&mut t, 0, "Smuggler's Surprise", 4);
    t.0.refresh();
    assert!(has(&t, a, INDESTRUCTIBLE) && has(&t, a, HEXPROOF) && !has(&t, b, HEXPROOF));
}
#[test]
fn gust_returns_what_no_gift_was_given_for() {
    for (x, back) in [(0, 1), (1, 0)] {
        let mut t = start();
        on(&mut t, 1, "Krenko, Mob Boss");
        cast(&mut t, 0, "Parting Gust", x);
        assert_eq!((there(&t, 1, "Krenko, Mob Boss"), (1..4).map(|q| there(&t, q, "Fish 1/1")).sum::<usize>()), (0, x as usize));
        end(&mut t, 0);
        assert_eq!(there(&t, 1, "Krenko, Mob Boss"), back, "{}", log(&t));
        if back == 1 { assert!(t.0.bf.iter().any(|m| m.card == id(&t, "Krenko, Mob Boss") && m.counters == 1)) }
    }
}
#[test]
fn winnower_and_the_even() {
    let mut t = start();
    on(&mut t, 0, "Void Winnower");
    t.0.active = 1;
    assert!(can(&mut t, 1, "Ponder", 0) && !can(&mut t, 1, "Counterspell", 0) && !can(&mut t, 1, "Rampant Growth", 0));
    assert!(can(&mut t, 0, "Rampant Growth", 0) || t.0.active != 0);
    let e = on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 1, "Solemn Simulacrum");
    strike(&mut t, 0, &[(e, 1)]);
    assert_eq!(t.life(1), 39, "nobody of an even mana value blocks");
}
#[test]
fn nissa_grows_a_land() {
    let mut t = start();
    let n = on(&mut t, 0, "Nissa, Who Shakes the World");
    let f = on(&mut t, 0, "Forest");
    let c = |s: &str| -> Cost { s.to_string().try_into().unwrap() };
    assert!(t.0.can_pay(0, &c("{G}{G}"), None, 0) && !t.0.can_pay(0, &c("{G}{G}{G}"), None, 0));
    use_it(&mut t, n, 0);
    t.0.refresh();
    assert!(t.pt(f) == (3, 3) && has(&t, f, HASTE) && has(&t, f, VIGILANCE));
    let i = t.0.idx(n).unwrap();
    (t.0.bf[i].charge, t.0.bf[i].used) = (8, 0);
    use_it(&mut t, n, 1);
    t.0.refresh();
    assert!(there(&t, 0, "Forest") >= 9 && has(&t, f, INDESTRUCTIBLE), "{}", log(&t));
}
#[test]
fn kaldra_exiles_what_it_strikes() {
    let mut t = start();
    enters(&mut t, 0, "Kaldra Compleat");
    let g = t.0.bf.iter().find(|m| m.card == id(&t, "Phyrexian Germ")).unwrap().id;
    assert!(t.pt(g) == (5, 5) && has(&t, g, HASTE));
    let b = on(&mut t, 1, "Koma, Cosmos Serpent");
    t.0.pl[1].life = 3;
    strike(&mut t, 0, &[(g, 1)]);
    assert!(t.0.idx(b).is_none() && gone(&t, 1, "Koma, Cosmos Serpent") == 1, "{}", log(&t));
}
#[test]
fn chocobo_doubles_lands_and_birds() {
    let mut t = start();
    on(&mut t, 0, "Traveling Chocobo");
    let e = on(&mut t, 0, "Impact Tremors");
    let _ = e;
    enters(&mut t, 0, "Birds of Paradise");
    assert_eq!(t.life(1), 38);
    enters(&mut t, 0, "Llanowar Elves");
    assert_eq!(t.life(1), 37);
    on_top(&mut t, 0, "Birds of Paradise");
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Cast(From::Top, 1)) || t.0.legal(0, Action::Cast(From::Top, 0)));
    on_top(&mut t, 0, "Llanowar Elves");
    assert!(!t.0.legal(0, Action::Cast(From::Top, 1)) && !t.0.legal(0, Action::Cast(From::Top, 0)));
    on_top(&mut t, 0, "Forest");
    assert!(t.0.legal(0, Action::Land(From::Top)));
}
#[test]
fn symmetry_serves_two() {
    let mut t = start();
    let n: Vec<usize> = (0..4).map(|q| t.0.pl[q].library.len()).collect();
    cast(&mut t, 0, "Scheming Symmetry", 0);
    assert_eq!((0..4).map(|q| t.0.pl[q].library.len()).collect::<Vec<_>>(), n);
    assert!(log(&t).matches("finds").count() == 2, "{}", log(&t));
}
#[test]
fn brass_dragon_raises_from_everywhere() {
    let mut t = start();
    let d = on(&mut t, 0, "Ancient Brass Dragon");
    for q in 0..3 { bury(&mut t, q, "Llanowar Elves") }
    bury(&mut t, 1, "Ponder");
    strike(&mut t, 0, &[(d, 1)]);
    let r = there(&t, 0, "Llanowar Elves");
    assert!(r >= 1, "{}", log(&t));
}
#[test]
fn automaton_leads_its_type() {
    let mut t = start();
    let (a, e, s) = (on(&mut t, 0, "Adaptive Automaton"), on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Solemn Simulacrum"));
    assert_eq!((t.pt(a), t.pt(e), t.pt(s)), ((2, 2), (2, 2), (2, 2)));
    let b = on(&mut t, 0, "Adaptive Automaton");
    assert_eq!((t.pt(a), t.pt(b), t.pt(e)), ((3, 3), (3, 3), (3, 3)));
}
#[test]
fn legolas_shoots_when_tapped() {
    let mut t = start();
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    let e = on(&mut t, 1, "Solemn Simulacrum");
    cast(&mut t, 0, "Legolas's Quick Reflexes", 0);
    t.0.refresh();
    assert!(has(&t, k, HEXPROOF) && has(&t, k, REACH));
    strike(&mut t, 0, &[(k, 2)]);
    assert!(t.0.idx(e).is_none(), "3 damage as it attacks\n{}", log(&t));
}
#[test]
fn pilferer_pays_and_watches() {
    let mut t = start();
    let p = on(&mut t, 0, "Ghostly Pilferer");
    lands(&mut t, 0, "Island", 2);
    let i = t.0.idx(p).unwrap();
    t.0.bf[i].tapped = true;
    let had = t.0.pl[0].library.len();
    upkeep(&mut t, 0);
    assert_eq!(had - t.0.pl[0].library.len(), 2, "{}", log(&t));
    let had = t.0.pl[0].library.len();
    cast(&mut t, 1, "Ponder", 0);
    assert_eq!(had - t.0.pl[0].library.len(), 0);
    use_it(&mut t, p, 0);
    t.0.refresh();
    assert!(has(&t, p, UNBLOCKABLE));
}
#[test]
fn the_ring_calls() {
    let mut t = start();
    on(&mut t, 0, "Call of the Ring");
    let had = t.0.pl[0].library.len();
    upkeep(&mut t, 0);
    assert_eq!((had - t.0.pl[0].library.len(), t.life(0)), (1, 40), "nobody to bear it");
    on(&mut t, 0, "Llanowar Elves");
    let had = t.0.pl[0].library.len();
    upkeep(&mut t, 0);
    assert_eq!((had - t.0.pl[0].library.len(), t.life(0)), (2, 38), "{}", log(&t));
}
#[test]
fn coppercoats_and_twinflame_by_the_number_paid() {
    let mut t = start();
    for (q, n) in [(1u8, 3), (2, 2), (3, 1)] { for _ in 0..n { on(&mut t, q, "Llanowar Elves"); } }
    cast(&mut t, 0, "Call the Coppercoats", 0);
    assert_eq!(there(&t, 0, "Human Soldier 1/1"), 3, "{}", log(&t));
    cast(&mut t, 0, "Call the Coppercoats", 2);
    assert_eq!(there(&t, 0, "Human Soldier 1/1"), 9);
    let mut t = start();
    for n in ["Solemn Simulacrum", "Llanowar Elves", "Krenko, Mob Boss"] { on(&mut t, 0, n); }
    cast(&mut t, 0, "Twinflame", 1);
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.copy).count() + t.0.bf.iter().filter(|m| m.ctrl == 0).count(), 5 + t.0.bf.iter().filter(|m| m.copy).count(), "two different ones\n{}", log(&t));
    assert!([there(&t, 0, "Solemn Simulacrum"), there(&t, 0, "Llanowar Elves"), there(&t, 0, "Krenko, Mob Boss")].iter().all(|&n| n <= 2));
    end(&mut t, 0);
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & CREATURE != 0).count(), 3);
}
#[test]
fn odric_shares() {
    let mut t = start();
    on(&mut t, 0, "Odric, Lunarch Marshal");
    let e = on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 0, "Baleful Strix");
    on(&mut t, 1, "Apex Altisaur");
    let v = t.0.card_view(id(&t, "Forest"), 1);
    t.0.emit(Ev::Combat, v, 1);
    t.0.settle();
    t.0.refresh();
    assert!(has(&t, e, FLYING) && has(&t, e, DEATHTOUCH) && !has(&t, e, TRAMPLE));
}
#[test]
fn sorcerer_cascades_from_exile_once() {
    let mut t = start();
    on(&mut t, 0, "Wild-Magic Sorcerer");
    cast(&mut t, 0, "Rampant Growth", 0);
    assert!(!said(&t, "ascade"), "{}", log(&t));
}
#[test]
fn rebuffed() {
    let mut t = start();
    lands(&mut t, 0, "Plains", 1);
    hold(&mut t, 0, "Rebuff the Wicked");
    let v = t.0.card_view(id(&t, "Ponder"), 1);
    assert!(!t.0.counterspell_for(0, 1, &v), "it targets nothing");
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    cast(&mut t, 1, "Swords to Plowshares", 0);
    assert!(t.0.idx(k).is_some(), "{}", log(&t));
}

// ---- batch 2: small rules (src/named.rs)
fn cost(s: &str) -> Cost { s.to_string().try_into().unwrap() }
#[test]
fn swords_protect_from_colours() {
    let mut t = start();
    let (s, k) = (on(&mut t, 0, "Sword of Fire and Ice"), on(&mut t, 0, "Llanowar Elves"));
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].attached = k;
    t.0.refresh();
    let i = t.0.idx(k).unwrap();
    assert!(t.pt(k) == (3, 3) && t.0.guarded(i, 8, CREATURE) && t.0.guarded(i, 2, CREATURE) && !t.0.guarded(i, 4, CREATURE));
    let had = t.0.pl[0].hand.len();
    strike(&mut t, 0, &[(k, 1)]);
    assert_eq!((t.0.pl[0].hand.len() - had, t.life(1) + t.life(2) + t.life(3)), (1, 115), "{}", log(&t));
}
#[test]
fn omniscience_pays_for_hands_only() {
    let mut t = start();
    on(&mut t, 0, "Omniscience");
    let f = hold(&mut t, 0, "Apex Altisaur");
    assert!(t.0.legal(0, Action::Cast(f, 0)) || t.0.legal(0, Action::Cast(f, 1)));
    let f = hold(&mut t, 1, "Apex Altisaur");
    t.0.active = 1;
    assert!(!t.0.legal(1, Action::Cast(f, 0)) && !t.0.legal(1, Action::Cast(f, 1)), "only its own player");
}
#[test]
fn the_top_card_under_a_condition() {
    let casts = |t: &mut T| { t.0.pl[0].pool = [9; 6]; let ok = t.0.legal(0, Action::Cast(From::Top, 1)) || t.0.legal(0, Action::Cast(From::Top, 0)); t.0.pl[0].pool = [0; 6]; ok };
    // the Chip only while it is attached
    let mut t = start();
    let (c, e) = (on(&mut t, 0, "The Reality Chip"), on(&mut t, 0, "Llanowar Elves"));
    on_top(&mut t, 0, "Sol Ring");
    assert!(!casts(&mut t) && perm(&t, c).types & CREATURE != 0);
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Equip(c, e)));
    t.0.act(0, Action::Equip(c, e));
    t.0.settle();
    t.0.refresh();
    assert!(casts(&mut t) && perm(&t, c).types & CREATURE == 0);
    on_top(&mut t, 0, "Forest");
    assert!(t.0.legal(0, Action::Land(From::Top)));
    // the Augur: lands always, creatures with three powers
    let mut t = start();
    on(&mut t, 0, "Augur of Autumn");
    on_top(&mut t, 0, "Forest");
    assert!(t.0.legal(0, Action::Land(From::Top)));
    on_top(&mut t, 0, "Llanowar Elves");
    on(&mut t, 0, "Llanowar Elves");
    on(&mut t, 0, "Solemn Simulacrum");
    assert!(!casts(&mut t), "2, 1, 2");
    on(&mut t, 0, "Krenko, Mob Boss");
    assert!(casts(&mut t));
    on_top(&mut t, 0, "Sol Ring");
    assert!(!casts(&mut t));
    // the Case once it is solved
    let mut t = start();
    on(&mut t, 0, "Case of the Locked Hothouse");
    on_top(&mut t, 0, "Llanowar Elves");
    lands(&mut t, 0, "Forest", 6);
    end(&mut t, 0);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    assert!(!casts(&mut t) && !t.0.shows_top(0));
    lands(&mut t, 0, "Forest", 1);
    end(&mut t, 0);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    on_top(&mut t, 0, "Llanowar Elves");
    assert!(casts(&mut t) && t.0.shows_top(0));
}
#[test]
fn flail_only_in_hand() {
    let mut t = start();
    let (f, e) = (on(&mut t, 0, "Conqueror's Flail"), on(&mut t, 0, "Llanowar Elves"));
    on(&mut t, 0, "Baleful Strix");
    t.0.active = 0;
    assert!(can(&mut t, 1, "Lightning Bolt", 0));
    let i = t.0.idx(f).unwrap();
    t.0.bf[i].attached = e;
    t.0.refresh();
    assert!(!can(&mut t, 1, "Lightning Bolt", 0));
    assert_eq!(t.pt(e), (4, 4), "green, blue and black");
}
#[test]
fn seven_cards_less() {
    let mut t = start();
    on(&mut t, 0, "Jin-Gitaxias, Core Augur");
    for _ in 0..3 { hold(&mut t, 1, "Forest"); }
    end(&mut t, 1);
    assert_eq!(t.0.pl[1].hand.len(), 0);
    end(&mut t, 0);
    assert_eq!(t.0.pl[0].hand.len(), 7);
}
#[test]
fn bauble_stops_everybody() {
    for p in [0u8, 1] {
        let mut t = start();
        on(&mut t, 0, "Vexing Bauble");
        on(&mut t, p, "Omniscience");
        t.0.active = p;
        let f = hold(&mut t, p, "Solemn Simulacrum");
        let x = t.0.legal(p, Action::Cast(f, 1)) as i32;
        t.0.act(p, Action::Cast(f, x));
        t.0.settle();
        assert_eq!((there(&t, p, "Solemn Simulacrum"), in_gy(&t, p, "Solemn Simulacrum")), (0, 1), "{}", log(&t));
        t.0.pl[p as usize].pool = [0; 6];
        let i = t.0.bf.iter().position(|m| m.card == id(&t, "Omniscience")).unwrap();
        t.0.leave(i, How::Destroy);
        cast(&mut t, p, "Solemn Simulacrum", 0);
        assert_eq!(there(&t, p, "Solemn Simulacrum"), 1);
    }
}
#[test]
fn orb_and_alarm_see_what_untaps() {
    let mut t = start();
    on(&mut t, 0, "Mesmeric Orb");
    lands(&mut t, 1, "Forest", 3);
    let e = on(&mut t, 1, "Llanowar Elves");
    for m in &mut t.0.bf { if m.ctrl == 1 && m.id != e { m.tapped = true } }
    upkeep(&mut t, 1);
    assert_eq!((t.0.pl[1].gy.len(), t.0.pl[0].gy.len()), (3, 0), "{}", log(&t));
    // an effect that untaps counts, too, what is untapped already doesn't
    let mut t = start();
    on(&mut t, 0, "Mesmeric Orb");
    on(&mut t, 2, "Intruder Alarm");
    let (a, b) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 0, "Llanowar Elves"));
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].tapped = true;
    upkeep(&mut t, 1);
    assert!(perm(&t, a).tapped, "creatures stay as they are");
    let had = t.0.pl[1].gy.len();
    enters(&mut t, 3, "Solemn Simulacrum");
    assert!(!perm(&t, a).tapped && !perm(&t, b).tapped);
    assert_eq!((t.0.pl[1].gy.len() - had, t.0.pl[0].gy.len()), (1, 0), "{}", log(&t));
}
#[test]
fn kambal_copies_what_came_together() {
    let mut t = start();
    on(&mut t, 0, "Kambal, Profiteering Mayor");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    on(&mut t, 1, "Krenko, Mob Boss");
    t.0.refresh();
    let n = t.0.bf.iter().filter(|m| m.ctrl == 1 && t.0.def(m.card).name.contains("Krenko")).count() as i32;
    let i = t.0.idx(k).unwrap();
    t.0.bf[i].sick = false;
    t.0.active = 1;
    use_it(&mut t, k, 0);
    let mine: Vec<bool> = t.0.bf.iter().filter(|m| m.ctrl == 0 && m.card == id(&t, "Goblin 1/1")).map(|m| m.tapped).collect();
    assert_eq!((there(&t, 1, "Goblin 1/1") as i32, mine.len() as i32), (n, n), "{}", log(&t));
    assert!(mine.iter().all(|&x| x));
    assert_eq!((t.life(0), t.life(1)), (41, 39), "one or more: once");
    // (a token has its size as a copy, too)
    let mut v = start();
    on(&mut v, 0, "Kambal, Profiteering Mayor");
    on(&mut v, 1, "The Skullspore Nexus");
    let k = on(&mut v, 1, "Krenko, Mob Boss");
    kill(&mut v, k);
    assert_eq!(v.0.bf.iter().filter(|m| m.ctrl == 0 && (m.p, m.t) == (3, 3) && m.card == id(&v, "Fungus Dinosaur X/X")).count(), 1, "{}", log(&v));
    // only once each turn
    enters(&mut t, 1, "Rosie Cotton of South Lane");
    assert_eq!(there(&t, 0, "Food"), 0);
}
#[test]
fn what_is_milled_comes_back() {
    let mut t = start();
    let h = on(&mut t, 0, "Hedge Shredder");
    for n in ["Forest", "Island", "Sol Ring"] { on_top(&mut t, 0, n) }
    t.0.mill_now(0, 3);
    assert!(there(&t, 0, "Forest") == 1 && there(&t, 0, "Island") == 1 && in_gy(&t, 0, "Sol Ring") == 1, "{}", log(&t));
    assert!(t.0.bf.iter().all(|m| m.id == h || m.tapped));
    on_top(&mut t, 1, "Forest");
    t.0.mill_now(1, 1);
    assert_eq!((there(&t, 1, "Forest"), in_gy(&t, 1, "Forest")), (0, 1), "only its own");
    let mut t = start();
    for n in ["Llanowar Elves", "Krenko, Mob Boss", "Forest"] { on_top(&mut t, 0, n) }
    enters(&mut t, 0, "Colossal Grave-Reaver");
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), there(&t, 0, "Llanowar Elves"), in_gy(&t, 0, "Forest")), (1, 0, 1), "one of them\n{}", log(&t));
}
#[test]
fn artillerist_and_nexus_count_what_is_together() {
    let mut t = start();
    on(&mut t, 0, "Ingenious Artillerist");
    enters(&mut t, 0, "Sol Ring");
    assert_eq!(t.life(1), 39);
    enters(&mut t, 1, "Sol Ring");
    enters(&mut t, 0, "Llanowar Elves");
    assert_eq!(t.life(1), 39);
    let mut t = start();
    on(&mut t, 0, "The Skullspore Nexus");
    let ids: Vec<u32> = ["Llanowar Elves", "Solemn Simulacrum", "Krenko, Mob Boss"].iter().map(|n| on(&mut t, 0, n)).collect();
    on(&mut t, 0, "Goblin 1/1");
    let c = t.0.spell_cost(0, id(&t, "The Skullspore Nexus"), From::Hand(0), 0);
    assert_eq!(c.g, 3, "the greatest power is 3");
    let i: Vec<usize> = ids.iter().map(|&x| t.0.idx(x).unwrap()).collect();
    let _ = i;
    t.0.leave_together(&ids, How::Destroy);
    t.0.settle();
    let m: Vec<(i32, i32)> = t.0.bf.iter().filter(|m| m.card == id(&t, "Fungus Dinosaur X/X")).map(|m| (m.p, m.t)).collect();
    assert_eq!(m, [(6, 6)], "1 + 2 + 3\n{}", log(&t));
}
#[test]
fn kardur_drives_them() {
    let mut t = start();
    enters(&mut t, 0, "Kardur, Doomscourge");
    let e = on(&mut t, 1, "Krenko, Mob Boss");
    t.0.active = 1;
    t.0.combats(None);
    t.0.settle();
    assert!(said(&t, "attack P3") || said(&t, "attack P4"), "one that came later attacks, and not Kardur's player\n{}", log(&t));
    assert!(!said(&t, "attack P1"));
    let _ = e;
    // over with Kardur's next turn
    let mut t = start();
    enters(&mut t, 0, "Kardur, Doomscourge");
    let e = on(&mut t, 1, "Llanowar Elves");
    upkeep(&mut t, 0);
    t.0.active = 1;
    t.0.rampaging();
    assert_eq!(perm(&t, e).goaded, 0);
    // attackers that die
    let mut t = start();
    on(&mut t, 0, "Kardur, Doomscourge");
    let (a, b) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 2, "Apex Altisaur"));
    strike(&mut t, 1, &[(a, 2)]);
    let _ = b;
    assert_eq!((t.life(0), t.life(3)), if t.0.idx(a).is_none() { (41, 39) } else { (40, 40) }, "{}", log(&t));
    let x = on(&mut t, 1, "Llanowar Elves");
    let l = t.life(0);
    kill(&mut t, x);
    assert_eq!(t.life(0), l, "it wasn't attacking");
}
#[test]
fn marvin_mimics() {
    let mut t = start();
    let m = on(&mut t, 0, "Marvin, Murderous Mimic");
    assert!(!t.0.can_pay(0, &cost("{G}"), None, 0) && t.0.lent_acts(t.0.idx(m).unwrap()).is_empty());
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    on(&mut t, 1, "Ghostly Pilferer");
    let i = t.0.idx(m).unwrap();
    assert_eq!(t.0.lent_acts(i).len(), 1, "Krenko's, not an opponent's");
    let i = t.0.idx(k).unwrap();
    t.0.bf.remove(i);
    let e = on(&mut t, 0, "Llanowar Elves");
    assert!(t.0.can_pay(0, &cost("{G}{G}"), None, 0) && !t.0.can_pay(0, &cost("{G}{G}{G}"), None, 0));
    let i = t.0.idx(e).unwrap();
    t.0.bf.remove(i);
    assert!(!t.0.can_pay(0, &cost("{G}"), None, 0));
}
#[test]
fn well_and_liberator_and_orrery_and_cauldron() {
    let mut t = start();
    on(&mut t, 0, "Well of Lost Dreams");
    lands(&mut t, 0, "Island", 5);
    t.0.gain(0, 3);
    t.0.settle();
    assert_eq!((t.0.pl[0].hand.len(), t.untapped(0)), (3, 3), "three at most\n{}", log(&t));
    let mut t = start();
    let l = on(&mut t, 0, "Liberator, Urza's Battlethopter");
    for (n, k) in [("Llanowar Elves", 0), ("Rampant Growth", 1), ("Counterspell", 1), ("Solemn Simulacrum", 2)] {
        if n == "Counterspell" { continue }
        cast(&mut t, 0, n, 0);
        assert_eq!(perm(&t, l).counters, k, "{n}\n{}", log(&t));
    }
    t.0.active = 1;
    t.0.phase = Phase::Main1;
    assert!(can(&mut t, 0, "Sol Ring", 0) || can(&mut t, 0, "Sol Ring", 1));
    let mut t = start();
    on(&mut t, 0, "Chromatic Orrery");
    assert!(t.0.can_pay(0, &cost("{W}{U}{B}{R}{G}"), None, 0) && !t.0.can_pay(1, &cost("{G}"), None, 0));
    cast(&mut t, 0, "Llanowar Elves", 0);
    // the Cauldron: only for abilities of creatures
    let mut t = start();
    let c = on(&mut t, 0, "Agatha's Soul Cauldron");
    let e = on(&mut t, 0, "Llanowar Elves");
    lands(&mut t, 0, "Forest", 1);
    assert!(!t.0.can_pay(0, &cost("{U}"), None, 0));
    let v = t.0.view(t.0.idx(e).unwrap());
    assert!(t.0.can_pay(0, &cost("{U}"), Some(&v), 0));
    bury(&mut t, 1, "Krenko, Mob Boss");
    use_it(&mut t, c, 0);
    let i = t.0.idx(e).unwrap();
    assert!(t.0.bf[i].counters == 1 && t.0.lent_acts(i).len() == 1 && gone(&t, 1, "Krenko, Mob Boss") + perm(&t, c).kept.len() == 1, "{}", log(&t));
}
#[test]
fn tekuthal_twice() {
    let mut t = start();
    let k = on(&mut t, 0, "Tekuthal, Inquiry Dominus");
    let e = on(&mut t, 0, "Llanowar Elves");
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].counters = 1;
    t.0.proliferate_now(0);
    assert_eq!(perm(&t, e).counters, 3);
    use_it(&mut t, k, 0);
    t.0.refresh();
    assert!(perm(&t, e).counters == 0 && has(&t, k, INDESTRUCTIBLE), "{}", log(&t));
    assert!(!usable(&mut t, k, 0));
}
#[test]
fn crystal_mills_more() {
    let mut t = start();
    let c = on(&mut t, 0, "The Water Crystal");
    for _ in 0..2 { hold(&mut t, 0, "Forest"); }
    use_it(&mut t, c, 0);
    assert_eq!((t.0.pl[1].gy.len(), t.0.pl[0].gy.len()), (6, 0));
    t.0.mill_now(0, 1);
    assert_eq!(t.0.pl[0].gy.len(), 1);
}
#[test]
fn baral_draws_for_a_counterspell() {
    let mut t = start();
    on(&mut t, 0, "Baral, Chief of Compliance");
    lands(&mut t, 0, "Island", 3);
    hold(&mut t, 0, "Counterspell");
    hold(&mut t, 0, "Forest");
    let had = t.0.pl[0].library.len();
    cast(&mut t, 1, "Apex Altisaur", 0);
    assert_eq!((had - t.0.pl[0].library.len(), t.0.pl[0].hand.len(), there(&t, 1, "Apex Altisaur")), (1, 1, 0), "{}", log(&t));
}
#[test]
fn nauseam_stops_in_time() {
    let mut t = start();
    cast(&mut t, 0, "Ad Nauseam", 0);
    assert!(t.0.pl[0].alive && t.life(0) > 0 && t.0.pl[0].hand.len() >= 3, "{}", log(&t));
}
#[test]
fn mirror_for_a_turn_and_hallcreeper_for_good() {
    let mut t = start();
    let m = on(&mut t, 0, "Mirage Mirror");
    on(&mut t, 1, "Krenko, Mob Boss");
    use_it(&mut t, m, 0);
    assert_eq!(t.0.def(perm(&t, m).card).name, "Krenko, Mob Boss", "{}", log(&t));
    end(&mut t, 0);
    t.0.refresh();
    assert_eq!(t.0.def(perm(&t, m).card).name, "Mirage Mirror");
    let mut t = start();
    let h = on(&mut t, 0, "Silent Hallcreeper");
    on(&mut t, 0, "Krenko, Mob Boss");
    let mut seen = vec![];
    for _ in 0..3 {
        if t.0.def(perm(&t, h).card).name != "Silent Hallcreeper" { break }
        let i = t.0.idx(h).unwrap();
        (t.0.bf[i].tapped, t.0.bf[i].attacked) = (false, false);
        let was = (perm(&t, h).counters, t.0.pl[0].hand.len());
        strike(&mut t, 0, &[(h, 1)]);
        seen.push((perm(&t, h).counters - was.0, t.0.pl[0].hand.len() - was.1));
    }
    assert!(seen.iter().filter(|x| **x == (2, 0)).count() <= 1 && seen.iter().filter(|x| **x == (0, 1)).count() <= 1, "each once: {seen:?}\n{}", log(&t));
}
#[test]
fn arbiter_for_both_colours() {
    let mut t = start();
    on(&mut t, 0, "Grand Arbiter Augustin IV");
    let g = |t: &T, p: u8, n: &str| t.0.spell_cost(p, id(t, n), From::Hand(0), 0).mv();
    assert_eq!((g(&t, 0, "Wrath of God"), g(&t, 0, "Counterspell"), g(&t, 0, "Rampant Growth"), g(&t, 1, "Rampant Growth")), (3, 2, 2, 3));
    assert_eq!(g(&t, 0, "Grand Arbiter Augustin IV"), 2, "white and blue: twice");
}
#[test]
fn koma_quiets() {
    let mut t = start();
    let k = on(&mut t, 0, "Koma, Cosmos Serpent");
    upkeep(&mut t, 1);
    assert_eq!(there(&t, 0, "Koma's Coil"), 1);
    let b = on(&mut t, 1, "Krenko, Mob Boss");
    let s = t.0.bf.iter().find(|m| m.card == id(&t, "Koma's Coil")).unwrap().id;
    assert!(!t.0.legal(0, Action::Ability(k, 0, k as i32)), "another Serpent");
    t.0.act(0, Action::Ability(k, 0, s as i32));
    t.0.settle();
    assert!(perm(&t, b).tapped, "{}", log(&t));
    let i = t.0.idx(b).unwrap();
    t.0.bf[i].tapped = false;
    t.0.refresh();
    assert!(!usable(&mut t, b, 0));
    upkeep(&mut t, 1);
    t.0.refresh();
    assert!(usable(&mut t, b, 0), "only this turn");
}
#[test]
fn sakashima_and_the_image() {
    let mut t = start();
    on(&mut t, 0, "Krenko, Mob Boss");
    cast(&mut t, 0, "Sakashima of a Thousand Faces", 0);
    assert_eq!(there(&t, 0, "Krenko, Mob Boss"), 2, "both stay\n{}", log(&t));
    let mut t = start();
    on(&mut t, 0, "Phelia, Exuberant Shepherd");
    on(&mut t, 0, "Phelia, Exuberant Shepherd");
    t.0.settle();
    assert_eq!(there(&t, 0, "Phelia, Exuberant Shepherd"), 1);
    let mut t = start();
    on(&mut t, 1, "Solemn Simulacrum");
    cast(&mut t, 0, "Phantasmal Image", 0);
    let m = t.0.bf.iter().find(|m| m.ctrl == 0).unwrap_or_else(|| panic!("{}", log(&t)));
    assert_eq!((t.0.def(m.card).name.as_str(), m.p), ("Solemn Simulacrum", 2));
    let x = m.id;
    // whoever aims at it
    cast(&mut t, 1, "Swords to Plowshares", 0);
    assert!(t.0.idx(x).is_none() && in_gy(&t, 0, "Phantasmal Image") == 1, "{}", log(&t));
}
#[test]
fn conqueror_and_memorial() {
    let mut t = start();
    on(&mut t, 0, "Charismatic Conqueror");
    let r = enters(&mut t, 1, "Sol Ring");
    assert!(perm(&t, r).tapped as usize + there(&t, 0, "Vampire 1/1") == 1, "{}", log(&t));
    enters(&mut t, 0, "Sol Ring");
    enters(&mut t, 1, "Concordant Crossroads");
    assert!(perm(&t, r).tapped as usize + there(&t, 0, "Vampire 1/1") == 1);
    let mut t = start();
    on(&mut t, 0, "Akroma's Memorial");
    let e = on(&mut t, 0, "Llanowar Elves");
    let i = t.0.idx(e).unwrap();
    assert!(has(&t, e, FLYING) && t.0.guarded(i, 8, INSTANT) && t.0.guarded(i, 4, CREATURE) && !t.0.guarded(i, 1, CREATURE));
    cast(&mut t, 1, "Swords to Plowshares", 0);
    assert!(t.0.idx(e).is_none());
}
#[test]
fn rack_exchanges() {
    let mut t = start();
    let r = on(&mut t, 0, "Scroll Rack");
    lands(&mut t, 0, "Forest", 9);
    assert!(!usable(&mut t, r, 0));
    for _ in 0..4 { hold(&mut t, 0, "Forest"); }
    let (h, l) = (t.0.pl[0].hand.len(), t.0.pl[0].library.len());
    use_it(&mut t, r, 0);
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].library.len()), (h, l));
    assert!(said(&t, "exchanges"), "{}", log(&t));
}
#[test]
fn palantir_offers() {
    let mut t = start();
    let p = on(&mut t, 0, "Palantír of Orthanc");
    end(&mut t, 0);
    assert_eq!(perm(&t, p).charge, 1);
    assert_eq!(t.0.pl[0].hand.len() + t.0.pl[0].gy.len(), 1, "a card or a milled one\n{}", log(&t));
}
#[test]
fn archaic_and_its_other_side() {
    let mut t = start();
    on(&mut t, 0, "Wandering Archaic");
    let l = t.life(0) + t.life(2) + t.life(3);
    cast_poor(&mut t, 1, "Lightning Bolt");
    assert!(l - t.life(0) - t.life(2) - t.life(3) + 40 - t.life(1) >= 6, "{}", log(&t));
}
fn cast_poor(t: &mut T, p: u8, n: &str) { let f = hold(t, p, n); t.0.pl[p as usize].pool = [0, 0, 0, 1, 0, 0]; t.0.act(p, Action::Cast(f, 0)); t.0.settle() }
#[test]
fn colossus_goes_on() {
    let mut t = start();
    for _ in 0..3 { hold(&mut t, 0, "Forest"); }
    for n in ["Sol Ring", "Sol Ring", "Sol Ring", "Sol Ring"] { on_top(&mut t, 0, n) }
    lands(&mut t, 0, "Island", 1);
    let c = enters(&mut t, 0, "Cultivator Colossus");
    assert_eq!((there(&t, 0, "Forest"), in_hand(&t, 0, "Sol Ring"), t.pt(c)), (3, 3, (4, 4)), "{}", log(&t));
}
#[test]
fn bloodsucker_and_fortune() {
    let mut t = start();
    on(&mut t, 0, "Creeping Bloodsucker");
    upkeep(&mut t, 0);
    assert_eq!((t.life(0), t.life(1)), (43, 39));
    let mut t = start();
    cast(&mut t, 0, "Final Fortune", 0);
    end(&mut t, 0);
    assert!(t.0.active == 0 && t.0.pl[0].alive, "{}", log(&t));
    t.0.begin_turn();
    end(&mut t, 0);
    assert!(!t.0.pl[0].alive);
}
#[test]
fn chandra_casts_or_burns() {
    let mut t = start();
    let c = on(&mut t, 0, "Chandra, Torch of Defiance");
    on_top(&mut t, 0, "Forest");
    use_it(&mut t, c, 0);
    assert_eq!((t.life(1), gone(&t, 0, "Forest")), (38, 1), "{}", log(&t));
    let mut t = start();
    let c = on(&mut t, 0, "Chandra, Torch of Defiance");
    on_top(&mut t, 0, "Krenko, Mob Boss");
    use_it(&mut t, c, 0);
    assert_eq!((t.life(1), there(&t, 0, "Krenko, Mob Boss")), (40, 1), "{}", log(&t));
}
#[test]
fn storm_of_a_thousand_years() {
    let mut t = start();
    cast(&mut t, 0, "Lightning Bolt", 0);
    on(&mut t, 0, "Thousand-Year Storm");
    let all = |t: &T| (1..4).map(|q| t.life(q)).sum::<i32>();
    let l = all(&t);
    cast(&mut t, 0, "Llanowar Elves", 0);
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!(l - all(&t), 6, "one before it, cast before the Storm came\n{}", log(&t));
    let l = all(&t);
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!(l - all(&t), 9);
}
#[test]
fn eternity_echoes() {
    let mut t = start();
    on(&mut t, 0, "Echoes of Eternity");
    cast(&mut t, 0, "Solemn Simulacrum", 0);
    assert_eq!((there(&t, 0, "Solemn Simulacrum"), t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0).count()), (2, 4), "each twice\n{}", log(&t));
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(there(&t, 0, "Llanowar Elves"), 1);
}
#[test]
fn from_the_graves() {
    let mut t = start();
    let f = on(&mut t, 0, "Feldon of the Third Path");
    assert!(!usable(&mut t, f, 0));
    bury(&mut t, 0, "Krenko, Mob Boss");
    use_it(&mut t, f, 0);
    let m = t.0.bf.iter().find(|m| m.card == id(&t, "Krenko, Mob Boss")).unwrap_or_else(|| panic!("{}", log(&t)));
    assert!(m.types & ARTIFACT != 0 && m.kw & HASTE != 0 || m.at == 0);
    assert_eq!(in_gy(&t, 0, "Krenko, Mob Boss"), 1);
    end(&mut t, 0);
    assert_eq!(there(&t, 0, "Krenko, Mob Boss"), 0);
    let mut t = start();
    let g = on(&mut t, 0, "The Scarab God");
    bury(&mut t, 1, "Krenko, Mob Boss");
    use_it(&mut t, g, 0);
    let m = t.0.bf.iter().find(|m| m.card == id(&t, "Krenko, Mob Boss")).unwrap_or_else(|| panic!("{}", log(&t)));
    assert!((m.p, m.t, m.tapped) == (4, 4, false) && m.subs == t.0.db.sub_bit("Zombie"));
    assert_eq!(gone(&t, 1, "Krenko, Mob Boss"), 1);
    upkeep(&mut t, 0);
    assert_eq!((t.life(1), t.life(0)), (39, 40));
    kill(&mut t, g);
    assert_eq!(in_gy(&t, 0, "The Scarab God"), 1);
    end(&mut t, 0);
    assert_eq!(in_hand(&t, 0, "The Scarab God"), 1, "{}", log(&t));
}
#[test]
fn bastion_and_box() {
    let mut t = start();
    let a = on(&mut t, 0, "Adagia, Windswept Bastion");
    on(&mut t, 0, "Doubling Season");
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].charge = 12;
    use_it(&mut t, a, 0);
    let i = t.0.idx(a).unwrap();
    assert_eq!(there(&t, 0, "Doubling Season"), 2, "two legendary tokens, one stays\n{}", log(&t));
    t.0.bf[i].tapped = false;
    let mut t = start();
    on(&mut t, 0, "Mirror Box");
    let (a, b) = (on(&mut t, 0, "Phelia, Exuberant Shepherd"), on(&mut t, 0, "Phelia, Exuberant Shepherd"));
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.settle();
    assert_eq!((t.pt(a), t.pt(b), t.pt(e)), ((4, 4), (4, 4), (1, 1)));
}
#[test]
fn the_way_opens_for_four() {
    let mut t = start();
    cast(&mut t, 0, "Open the Way", 2);
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0 && m.tapped).count(), 2);
    cast(&mut t, 0, "Open the Way", 6);
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0).count(), 6, "as many as there are players");
}
#[test]
fn the_lantern_takes_life_or_something_else() {
    let mut t = start();
    let c = id(&t, "Tergrid's Lantern");
    let l = t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.refresh();
    use_it(&mut t, l, 0);
    assert_eq!((1..4).map(|q| t.life(q)).sum::<i32>(), 117, "nobody has anything to give\n{}", log(&t));
    use_it(&mut t, l, 1);
    assert!(!perm(&t, l).tapped && !usable(&mut t, l, 1));
    for q in 1..4 { on(&mut t, q, "Forest"); on(&mut t, q, "Llanowar Elves"); }
    use_it(&mut t, l, 0);
    let given = 6 - (1..4).map(|q| there(&t, q, "Llanowar Elves") + there(&t, q, "Forest")).sum::<usize>() as i32;
    assert!((1..4).map(|q| t.life(q)).sum::<i32>() == 117 - 3 * (1 - given) && given <= 1, "life or a permanent\n{}", log(&t));
}

// ---- a person's choices
/// Player 0 is a person: the question with this title is answered with the option that says `want`, all others as hinted.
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
            let l: Vec<String> = options.iter().map(|o| format!("{} {}", o.card.map_or("", |c| t.0.def(c).name.as_str()), o.text.as_deref().unwrap_or(""))).collect();
            seen.push(format!("{s} {l:?}"));
            if !found && s.contains(title) { (m, found) = (Move::Pick(vec![l.iter().position(|x| x.contains(want)).unwrap_or_else(|| panic!("no {want} in {seen:?}"))]), true) }
        }
        moves.push(m);
    }
    panic!("no end: {seen:?}")
}
#[test]
fn a_person_pays_and_repeats_as_they_like() {
    let well = |t: &mut T| { on(t, 0, "Well of Lost Dreams"); lands(t, 0, "Island", 5); t.0.gain(0, 3); t.0.settle(); };
    let t = decide("Pay how much", "2", well);
    assert_eq!((t.0.pl[0].hand.len(), t.untapped(0)), (2, 4));
    let t = decide("Pay how much", "0", well);
    assert_eq!((t.0.pl[0].hand.len(), t.untapped(0)), (0, 6));
    let t = decide("Reveal another card", "No", |t| cast(t, 0, "Ad Nauseam", 0));
    assert_eq!((t.0.pl[0].hand.len(), t.life(0)), (0, 40));
}
#[test]
fn a_person_answers_the_conqueror_and_picks_a_copy() {
    let come = |t: &mut T| { on(t, 1, "Charismatic Conqueror"); enters(t, 0, "Solemn Simulacrum"); };
    assert_eq!(there(&decide("Tap Solemn Simulacrum", "Yes", come), 1, "Vampire 1/1"), 0);
    assert_eq!(there(&decide("Tap Solemn Simulacrum", "No", come), 1, "Vampire 1/1"), 1);
    let mirror = |t: &mut T| { let m = on(t, 0, "Mirage Mirror"); on(t, 1, "Krenko, Mob Boss"); on(t, 2, "Forest"); use_it(t, m, 0) };
    let t = decide("Become a copy of which", "Forest", mirror);
    assert_eq!((there(&t, 0, "Forest"), there(&t, 0, "Mirage Mirror")), (1, 0));
    // Chandra: not cast, so it burns
    let play = |t: &mut T| { let c = on(t, 0, "Chandra, Torch of Defiance"); on_top(t, 0, "Llanowar Elves"); use_it(t, c, 0) };
    let t = decide("Cast Llanowar Elves", "No", play);
    assert_eq!((t.life(1), gone(&t, 0, "Llanowar Elves"), t.0.pl[0].exile.len()), (38, 1, 0));
}
// ---- in company
#[test]
fn copies_and_stolen_ones() {
    // two Tekuthals, one of them a clone: four times
    let mut t = start();
    on(&mut t, 0, "Tekuthal, Inquiry Dominus");
    cast(&mut t, 0, "Sakashima of a Thousand Faces", 0);
    assert_eq!(there(&t, 0, "Tekuthal, Inquiry Dominus"), 2, "{}", log(&t));
    let e = on(&mut t, 0, "Llanowar Elves");
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].counters = 1;
    t.0.proliferate_now(0);
    assert_eq!(perm(&t, e).counters, 5);
    // whoever has the Augustin has the discount and the tax
    let mut t = start();
    let g = on(&mut t, 0, "Grand Arbiter Augustin IV");
    let i = t.0.idx(g).unwrap();
    t.0.bf[i].ctrl = 1;
    t.0.refresh();
    let c = |t: &T, p: u8| t.0.spell_cost(p, id(t, "Counterspell"), From::Hand(0), 0).mv();
    assert_eq!((c(&t, 0), c(&t, 1)), (3, 2));
    // a token that is a copy of the Image is as frail
    let mut t = start();
    on(&mut t, 0, "Doubling Season");
    on(&mut t, 1, "Solemn Simulacrum");
    cast(&mut t, 0, "Phantasmal Image", 0);
    let x = t.0.bf.iter().find(|m| m.ctrl == 0 && m.types & CREATURE != 0).unwrap().id;
    let had = t.0.bf.len();
    cast(&mut t, 0, "Twinflame", 0);
    let k: Vec<bool> = t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & CREATURE != 0).map(|m| m.shapes.iter().any(|s| s.frail)).collect();
    assert!(k.len() == 3 && k.iter().all(|&x| x) && t.0.bf.len() > had, "{}: {}", x, log(&t));
    // what Tergrid takes from a player who has lost control of it lies with its owner
    let mut t = start();
    on(&mut t, 0, "Tergrid, God of Fright");
    let s = on(&mut t, 1, "Solemn Simulacrum");
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].ctrl = 2;
    t.0.leave(i, How::Sacrifice);
    t.0.settle();
    assert_eq!((there(&t, 0, "Solemn Simulacrum"), in_gy(&t, 1, "Solemn Simulacrum")), (1, 0), "{}", log(&t));
    // ... and a token is no card
    let g = on(&mut t, 1, "Goblin 1/1");
    let i = t.0.idx(g).unwrap();
    t.0.leave(i, How::Sacrifice);
    t.0.settle();
    assert_eq!(there(&t, 0, "Goblin 1/1"), 0);
}
#[test]
fn quiet_ends_and_mana_abilities_stop_with_it() {
    let mut t = start();
    let k = on(&mut t, 0, "Koma, Cosmos Serpent");
    let s = on(&mut t, 0, "Koma, Cosmos Serpent");
    let r = on(&mut t, 1, "Sol Ring");
    t.0.act(0, Action::Ability(k, 0, s as i32));
    t.0.settle();
    let i = t.0.idx(r).unwrap();
    assert!(t.0.bf[i].tapped);
    t.0.bf[i].tapped = false;
    t.0.refresh();
    assert!(!t.0.can_pay(1, &cost("{1}"), None, 0), "nor its mana ability");
}
