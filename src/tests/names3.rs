//! Cards mapped by name, the second half of the second round (src/names3.rs, data/cards/common.json): what each is for, and the near miss.
use super::named::*;
use super::*;

/// The first of the abilities that something else lends (src/blocks.rs).
const LENT: u8 = 16;
fn start() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &["sai".into(), "ghalta".into()], vec![("names3".into(), std::fs::read_to_string("src/tests/names3.json").unwrap())]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("names3"), k("names3"), k("sai"), k("ghalta")], 7));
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
        let mut g = Game::new(db, set(), &[k("names3"), k("names3"), k(["sai", "names3"][seed as usize % 2]), k("ghalta")], 700 + seed);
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

#[test]
fn fenrir_and_the_next_creature() {
    let mut t = start();
    let f = enters(&mut t, 0, "Summon: Fenrir");
    assert_eq!(there(&t, 0, "Forest") + there(&t, 0, "Island") + there(&t, 0, "Swamp") + there(&t, 0, "Mountain") + there(&t, 0, "Plains"), 1, "{}", log(&t));
    let i = at(&t, f);
    t.0.bf[i].charge = 2;
    t.0.lore(f, 2);
    t.0.settle();
    cast(&mut t, 0, "Llanowar Elves", 0);
    cast(&mut t, 0, "Elvish Mystic", 0);
    let size = |t: &T, n: &str| { let c = id(t, n); let m = t.0.bf.iter().find(|m| m.card == c).unwrap(); m.p };
    assert_eq!((size(&t, "Llanowar Elves"), size(&t, "Elvish Mystic")), (2, 1), "only the next one: {}", log(&t));
}
#[test]
fn fountain_untaps_as_a_cost() {
    let mut t = start();
    let f = on(&mut t, 0, "Halo Fountain");
    let e = on(&mut t, 0, "Llanowar Elves");
    assert!(!usable(&mut t, f, 0), "nothing is tapped");
    sleeps(&mut t, e);
    assert!(usable(&mut t, f, 0) && !usable(&mut t, f, 1));
    use_it(&mut t, f, 0);
    assert!(awake(&t, e) && there(&t, 0, "Citizen 1/1 GW") == 1);
    let i = at(&t, f);
    t.0.bf[i].tapped = false;
    let more: Vec<u32> = (0..14).map(|_| on(&mut t, 0, "Elvish Mystic")).collect();
    for x in more { sleeps(&mut t, x) }
    assert!(!usable(&mut t, f, 2), "fourteen aren't enough");
    sleeps(&mut t, e);
    use_it(&mut t, f, 2);
    assert!(t.0.over);
}
#[test]
fn capstone_takes_four() {
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Llanowar Elves", "Elvish Mystic", "Solemn Simulacrum", "Krenko, Mob Boss"]);
    cast(&mut t, 0, "Improvisation Capstone", 0);
    assert_eq!((there(&t, 0, "Llanowar Elves"), there(&t, 0, "Solemn Simulacrum"), there(&t, 0, "Krenko, Mob Boss")), (1, 1, 0), "{}", log(&t));
    assert_eq!(gone(&t, 0, "Forest"), 1);
}
#[test]
fn drana_and_linvala_take_their_abilities() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let e = on(&mut t, 1, "Llanowar Elves");
    let own = on(&mut t, 0, "Elvish Mystic");
    on(&mut t, 0, "Goblin 1/1");
    let d = on(&mut t, 0, "Drana and Linvala");
    t.0.refresh();
    t.0.active = 1;
    assert!(!usable(&mut t, k, 0) && t.0.mana_available(1) == 0, "nor for mana");
    assert_eq!(t.0.mana_available(0), 2, "the Mystic and what the Elves lend");
    let _ = (e, own);
    t.0.active = 0;
    let n = t.0.lent_acts(at(&t, d)).len();
    assert_eq!(n, 1);
    t.0.act(0, Action::Ability(d, LENT, 0));
    t.0.settle();
    assert_eq!(there(&t, 0, "Goblin 1/1"), 2, "Krenko's, with her own Goblins: {}", log(&t));
}
#[test]
fn urabrask_and_the_great_work() {
    let mut t = start();
    let u = on(&mut t, 0, "Urabrask");
    let all: i32 = (1..4).map(|q| life(&t, q)).sum();
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!((1..4).map(|q| life(&t, q)).sum::<i32>(), all - 4, "{}", log(&t));
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert!(!usable(&mut t, u, 0));
    cast(&mut t, 0, "Lightning Bolt", 0);
    let e = on(&mut t, 1, "Llanowar Elves");
    use_it(&mut t, u, 0);
    assert_eq!(there(&t, 0, "The Great Work"), 1, "{}", log(&t));
    let _ = e;
    let w = t.0.bf.iter().find(|m| m.card == id(&t, "The Great Work")).unwrap().id;
    bury(&mut t, 1, "Lightning Bolt");
    let i = at(&t, w);
    t.0.bf[i].charge = 3;
    t.0.lore(w, 3);
    t.0.settle();
    assert_eq!(there(&t, 0, "Urabrask"), 1, "{}", log(&t));
    let k = t.0.pl[0].exile.iter().position(|e| e.owner == 1).unwrap();
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Cast(From::Exile(k), 0)));
    t.0.act(0, Action::Cast(From::Exile(k), 0));
    t.0.settle();
    assert_eq!((in_gy(&t, 1, "Lightning Bolt"), gone(&t, 1, "Lightning Bolt")), (0, 1), "{}", log(&t));
    end(&mut t, 0);
    assert!(t.0.pl[0].exile.is_empty());
}
#[test]
fn copies_with_more() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let s = enters(&mut t, 0, "Sakashima the Impostor");
    assert_eq!(perm(&t, s).card, id(&t, "Krenko, Mob Boss"), "{}", log(&t));
    let own = on(&mut t, 0, "Krenko, Mob Boss");
    t.0.settle();
    assert!(t.0.idx(own).is_some() && t.0.idx(s).is_some(), "another name");
    kill(&mut t, own);
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Ability(s, LENT, 0));
    end(&mut t, 0);
    assert_eq!((t.0.idx(s), in_hand(&t, 0, "Sakashima the Impostor")), (None, 1), "{}", log(&t));
    // the Mech is a Vehicle and nothing else
    let m = enters(&mut t, 0, "Imposter Mech");
    assert_eq!((perm(&t, m).types, perm(&t, m).card), (ARTIFACT, id(&t, "Krenko, Mob Boss")), "{}", log(&t));
    assert_eq!(t.0.crew_of_mech(perm(&t, m)), Some(3));
    let i = at(&t, m);
    t.0.bf[i].crewed = true;
    t.0.refresh();
    assert_eq!(perm(&t, m).types, ARTIFACT | CREATURE);
    let _ = k;
}
#[test]
fn looter_looks_like_the_dead() {
    let mut t = start();
    let l = on(&mut t, 0, "Likeness Looter");
    assert!(!usable(&mut t, l, 1));
    bury(&mut t, 0, "Krenko, Mob Boss");
    lands(&mut t, 0, "Mountain", 3);
    t.0.act(0, Action::Ability(l, 1, 0));
    assert_eq!(perm(&t, l).card, id(&t, "Likeness Looter"), "three lands for four");
    lands(&mut t, 0, "Mountain", 1);
    t.0.act(0, Action::Ability(l, 1, 0));
    t.0.settle();
    assert!(perm(&t, l).card == id(&t, "Krenko, Mob Boss") && has(&t, l, FLYING), "{}", log(&t));
    assert_eq!(t.0.mana_available(0), 0);
    t.0.pl[0].gy.clear();
    bury(&mut t, 0, "Lathliss, Dragon Queen");
    lands(&mut t, 0, "Mountain", 6);
    assert!(t.0.legal(0, Action::Ability(l, LENT, 0)), "it still has the ability");
    t.0.act(0, Action::Ability(l, LENT, 0));
    assert!(perm(&t, l).card == id(&t, "Lathliss, Dragon Queen") && has(&t, l, FLYING));
    end(&mut t, 0);
    assert!(perm(&t, l).card == id(&t, "Lathliss, Dragon Queen"), "for good");
}
#[test]
fn sarkhan_for_a_turn() {
    let mut t = start();
    let s = on(&mut t, 0, "Sarkhan, Soul Aflame");
    let d = enters(&mut t, 0, "Lathliss, Dragon Queen");
    assert_eq!(perm(&t, s).card, id(&t, "Lathliss, Dragon Queen"), "{}", log(&t));
    assert!(t.0.idx(d).is_some() && t.0.view(at(&t, s)).legendary);
    end(&mut t, 0);
    assert_eq!(perm(&t, s).card, id(&t, "Sarkhan, Soul Aflame"));
}
#[test]
fn emissary_keeps_creatures_off() {
    let mut t = start();
    let e = enters(&mut t, 0, "Serra's Emissary");
    let own = on(&mut t, 0, "Llanowar Elves");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    t.0.refresh();
    assert_eq!(perm(&t, e).chosen, CREATURE);
    assert!(has(&t, own, PRO_CREATURES) && !has(&t, k, PRO_CREATURES));
    for x in [e, own] { sleeps(&mut t, x) }
    let was = life(&t, 0);
    attack(&mut t, 1, &[(k, 0)]);
    assert_eq!(life(&t, 0), was, "{}", log(&t));
    kill(&mut t, e);
    let i = at(&t, k);
    t.0.bf[i].tapped = false;
    attack(&mut t, 1, &[(k, 0)]);
    assert!(life(&t, 0) < was);
}
fn equips(t: &mut T, e: u32, x: u32, g: i32) -> bool { t.0.pl[0].pool = [0, 0, 0, 0, 0, g]; let ok = t.0.legal(0, Action::Equip(e, x)); t.0.pl[0].pool = [0; 6]; ok }
#[test]
fn equipment_with_prices() {
    let mut t = start();
    let b = on(&mut t, 0, "Dragonfire Blade");
    let (e, z) = (on(&mut t, 0, "Llanowar Elves"), on(&mut t, 0, "Shadrix Silverquill"));
    sleeps(&mut t, e);
    assert!(equips(&mut t, b, e, 3) && !equips(&mut t, b, e, 2) && equips(&mut t, b, z, 2) && !equips(&mut t, b, z, 1), "{}", log(&t));
    let i = at(&t, b);
    t.0.bf[i].attached = e;
    t.0.refresh();
    assert_eq!(pt(&t, e), (3, 3));
    let src = |c: u8| Some((c, INSTANT));
    assert!(!t.0.targetable_by(at(&t, e), 1, src(8), true) && t.0.targetable_by(at(&t, e), 1, src(12), true) && t.0.targetable_by(at(&t, e), 0, src(8), true));
    sleeps(&mut t, e);
    let s = on(&mut t, 0, "Wizard's Staff");
    let f = on(&mut t, 0, "Fallen Shinobi");
    let y = on(&mut t, 0, "Deep Gnome Terramancer");
    assert_eq!([equips(&mut t, s, y, 1), equips(&mut t, s, f, 2), equips(&mut t, s, f, 3)], [true, false, true]);
    let c = on(&mut t, 0, "Fighter Class");
    let i = at(&t, c);
    assert!(!equips(&mut t, s, f, 2));
    t.0.bf[i].level = 2;
    assert!(equips(&mut t, s, f, 1) && equips(&mut t, b, z, 0));
}
#[test]
fn bruenor_and_his_arms() {
    let mut t = start();
    let b = on(&mut t, 0, "Bruenor Battlehammer");
    let (k, g) = (on(&mut t, 0, "Dragonfire Blade"), on(&mut t, 0, "Lightning Greaves"));
    assert!(equips(&mut t, k, b, 0));
    t.0.act(0, Action::Equip(k, b));
    t.0.act(0, Action::Equip(g, b));
    t.0.refresh();
    assert_eq!(pt(&t, b), (5 + 2 + 4, 5), "{}", log(&t));
    let e = on(&mut t, 0, "Llanowar Elves");
    sleeps(&mut t, e);
    assert!(!equips(&mut t, k, e, 2), "only the first one is free");
}
#[test]
fn anvil_and_its_card() {
    let mut t = start();
    hold(&mut t, 0, "Krenko, Mob Boss");
    enters(&mut t, 0, "Semblance Anvil");
    assert_eq!(in_hand(&t, 0, "Krenko, Mob Boss"), 0, "{}", log(&t));
    let (a, b) = (id(&t, "Solemn Simulacrum"), id(&t, "Cultivate"));
    let g = |t: &T, c: CardId| t.0.spell_cost(0, c, From::Hand(0), 0).g;
    assert_eq!((g(&t, a), g(&t, b)), (2, 2));
}
#[test]
fn eladamri_reveals_and_puts_it_there() {
    let mut t = start();
    let e = on(&mut t, 0, "Eladamri, Korvecdal");
    stock(&mut t, 0, &["Krenko, Mob Boss", "Forest"]);
    on(&mut t, 0, "Llanowar Elves");
    assert!(!usable(&mut t, e, 0), "two others");
    on(&mut t, 0, "Llanowar Elves");
    use_it(&mut t, e, 0);
    assert_eq!(there(&t, 0, "Krenko, Mob Boss"), 1, "{}", log(&t));
    stock(&mut t, 0, &["Elvish Mystic", "Forest"]);
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Cast(From::Top, 0)));
    stock(&mut t, 0, &["Lightning Bolt", "Forest"]);
    assert!(!t.0.legal(0, Action::Cast(From::Top, 0)));
}
#[test]
fn converter_keeps_what_is_discarded() {
    let mut t = start();
    let c = on(&mut t, 0, "Currency Converter");
    hold(&mut t, 0, "Forest");
    t.0.discard(0, 1);
    t.0.settle();
    assert_eq!(perm(&t, c).kept.len(), 1, "{}", log(&t));
    use_it(&mut t, c, 1);
    assert_eq!((there(&t, 0, "Treasure"), in_gy(&t, 0, "Forest")), (1, 1), "{}", log(&t));
    hold(&mut t, 0, "Lightning Bolt");
    t.0.discard(0, 1);
    t.0.settle();
    let i = at(&t, c);
    t.0.bf[i].tapped = false;
    use_it(&mut t, c, 1);
    assert_eq!((there(&t, 0, "Rogue 2/2 black"), there(&t, 0, "Treasure")), (1, 1));
}
#[test]
fn grist_is_an_insect_elsewhere() {
    let mut t = start();
    let c = id(&t, "Grist, the Hunger Tide");
    let v = t.0.card_view(c, 0);
    assert!(v.types == CREATURE | PLANESWALKER && v.p == 1);
    stock(&mut t, 0, &["Grist, the Hunger Tide", "Forest", "Llanowar Elves"]);
    let g = enters(&mut t, 0, "Grist, the Hunger Tide");
    assert_eq!((perm(&t, g).types, perm(&t, g).charge), (PLANESWALKER, 3));
    use_it(&mut t, g, 0);
    assert_eq!((there(&t, 0, "Insect 1/1 BG"), perm(&t, g).charge, t.0.pl[0].gy.len()), (2, 5, 2), "{}", log(&t));
    assert!(!usable(&mut t, g, 0), "once a turn");
}
#[test]
fn amplifier_and_ojer_kaslem() {
    let mut t = start();
    let a = on(&mut t, 0, "Aetheric Amplifier");
    let e = on(&mut t, 0, "Llanowar Elves");
    let i = at(&t, e);
    t.0.bf[i].counters = 3;
    use_it(&mut t, a, 0);
    assert_eq!(perm(&t, e).counters, 6, "{}", log(&t));
    let o = on(&mut t, 0, "Ojer Kaslem, Deepest Growth");
    stock(&mut t, 0, &["Lightning Bolt", "Krenko, Mob Boss", "Elvish Mystic", "Forest", "Island", "Swamp", "Plains"]);
    t.0.connects(o, 1);
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), there(&t, 0, "Elvish Mystic"), t.0.pl[0].library.len()), (1, 0, 5), "one of each: {}", log(&t));
    kill(&mut t, o);
    assert_eq!(there(&t, 0, "Temple of Cultivation"), 1, "{}", log(&t));
}
#[test]
fn akiri_and_the_blade() {
    let mut t = start();
    let a = on(&mut t, 0, "Akiri, Fearless Voyager");
    let b = on(&mut t, 0, "Dragonfire Blade");
    attack(&mut t, 0, &[(a, 1)]);
    assert!(t.0.pl[0].hand.is_empty());
    let i = at(&t, b);
    t.0.bf[i].attached = a;
    let i = at(&t, a);
    t.0.bf[i].tapped = false;
    attack(&mut t, 0, &[(a, 1)]);
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn oko_makes_elks_and_trades() {
    let mut t = start();
    let o = on(&mut t, 0, "Oko, Thief of Crowns");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let d = on(&mut t, 1, "Lathliss, Dragon Queen");
    use_it(&mut t, o, 1);
    let m = perm(&t, d);
    assert_eq!((m.p, m.t, m.kw & FLYING, m.blank, t.0.view(at(&t, d)).colors), (3, 3, 0, true, 16), "{}", log(&t));
    end(&mut t, 0);
    assert_eq!(pt(&t, d), (3, 3), "for good");
    upkeep(&mut t, 0);
    let i = at(&t, o);
    t.0.bf[i].charge = 6;
    t.0.phase = Phase::Main1;
    on(&mut t, 0, "Llanowar Elves");
    use_it(&mut t, o, 2);
    assert!([k, d].iter().filter(|&&x| perm(&t, x).ctrl == 0).count() == 1 && there(&t, 1, "Llanowar Elves") == 1, "{}", log(&t));
}
#[test]
fn food_chain_feeds_creatures_only() {
    let mut t = start();
    let f = on(&mut t, 0, "Food Chain");
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    let h = hold(&mut t, 0, "Solemn Simulacrum");
    let b = hold(&mut t, 0, "Lightning Bolt");
    assert!(t.0.legal(0, Action::Ability(f, 0, k as i32)));
    t.0.act(0, Action::Ability(f, 0, k as i32));
    assert_eq!((gone(&t, 0, "Krenko, Mob Boss"), t.0.pl[0].tied.iter().map(|x| x.1).sum::<i32>()), (1, 5), "{}", log(&t));
    assert!(t.0.legal(0, Action::Cast(h, 0)) && !t.0.legal(0, Action::Cast(b, 0)));
    t.0.act(0, Action::Cast(h, 0));
    assert_eq!(t.0.pl[0].tied.iter().map(|x| x.1).sum::<i32>(), 1);
}
#[test]
fn teferi_in_every_turn() {
    let mut t = start();
    let e = on(&mut t, 0, "Teferi, Master of Time");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    use_it(&mut t, e, 0);
    assert!(!usable(&mut t, e, 0));
    upkeep(&mut t, 1);
    assert!(usable(&mut t, e, 1), "in another's turn");
    use_it(&mut t, e, 1);
    assert!(t.0.idx(k).is_none() || !t.0.bf.iter().any(|m| m.id == k), "{}", log(&t));
    let g = on(&mut t, 0, "Grist, the Hunger Tide");
    t.0.phase = Phase::Main1;
    assert!(!t.0.actions(0, true).iter().any(|a| matches!(a, Action::Ability(x, ..) if *x == g)), "no other one");
}
#[test]
fn glimpse_leaves_spawn() {
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Llanowar Elves", "Krenko, Mob Boss", "Swamp"]);
    cast(&mut t, 0, "Glimpse the Impossible", 0);
    assert_eq!(t.0.pl[0].exile.len(), 3);
    let k = t.0.pl[0].exile.iter().position(|e| e.card == id(&t, "Forest")).unwrap();
    t.0.act(0, Action::Land(From::Exile(k)));
    end(&mut t, 0);
    assert_eq!((there(&t, 0, "Eldrazi Spawn 0/1"), in_gy(&t, 0, "Krenko, Mob Boss"), t.0.pl[0].exile.len()), (2, 1, 0), "{}", log(&t));
}
#[test]
fn what_hits_takes_cards() {
    let mut t = start();
    let f = on(&mut t, 0, "Fallen Shinobi");
    stock(&mut t, 1, &["Krenko, Mob Boss", "Forest", "Swamp", "Swamp", "Swamp"]);
    t.0.connects(f, 1);
    let k = t.0.pl[0].exile.iter().position(|e| e.owner == 1).unwrap();
    assert!(t.0.pl[0].exile.len() == 2 && t.0.legal(0, Action::Cast(From::Exile(k), 0)) || t.0.legal(0, Action::Cast(From::Exile(1 - k), 0)), "free");
    end(&mut t, 0);
    assert_eq!(t.0.pl[0].exile.len(), 0);
    let r = on(&mut t, 0, "Rev, Tithe Extractor");
    strike(&mut t, 0, &[(r, 1)]);
    assert_eq!((there(&t, 0, "Treasure"), t.0.pl[0].exile.len()), (1, 1), "{}", log(&t));
    let e = t.0.pl[0].exile[0].clone();
    assert!(e.until == u32::MAX && !e.any && !e.free);
    let g = on(&mut t, 2, "Gonti, Night Minister");
    let _ = g;
    let e = on(&mut t, 1, "Llanowar Elves");
    strike(&mut t, 1, &[(e, 3)]);
    assert_eq!(t.0.pl[1].exile.len(), 1, "whoever's creature it is: {}", log(&t));
    strike(&mut t, 1, &[(e, 2)]);
    assert_eq!(t.0.pl[1].exile.len(), 1, "not Gonti's own controller");
    stock(&mut t, 1, &["Llanowar Elves", "Swamp", "Swamp"]);
    let e = on(&mut t, 0, "Elvish Mystic");
    t.0.pl[0].exile.clear();
    strike(&mut t, 0, &[(e, 1)]);
    t.0.phase = Phase::Main1;
    t.0.active = 0;
    t.0.pl[0].pool = [9; 6];
    let n = there(&t, 0, "Treasure");
    t.0.act(0, Action::Cast(From::Exile(0), 0));
    t.0.settle();
    assert_eq!(there(&t, 0, "Treasure"), n + 1, "a card of another's: {}", log(&t));
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(there(&t, 0, "Treasure"), n + 1);
}
#[test]
fn klauth_and_karn_keep_their_mana() {
    let mut t = start();
    let k = on(&mut t, 0, "Klauth, Unrivaled Ancient");
    let h = hold(&mut t, 0, "Krenko, Mob Boss");
    attack(&mut t, 0, &[(k, 1)]);
    let sum = |t: &T| t.0.pl[0].tied.iter().map(|x| x.1).sum::<i32>();
    assert_eq!(sum(&t), 4, "{}", log(&t));
    let e = on(&mut t, 0, "Together Forever");
    let i = at(&t, k);
    t.0.bf[i].counters = 1;
    assert!(!t.0.legal(0, Action::Ability(e, 0, 0)), "only for spells");
    assert!(t.0.legal(0, Action::Cast(h, 0)));
    end(&mut t, 0);
    assert_eq!(sum(&t), 0);
    let mut t = start();
    let k = on(&mut t, 0, "Karn, Legacy Reforged");
    on(&mut t, 0, "The Chain Veil");
    upkeep(&mut t, 0);
    assert_eq!((sum(&t), pt(&t, k)), (2, (5, 5)), "{}", log(&t));
    let (a, b) = (hold(&mut t, 0, "Llanowar Elves"), hold(&mut t, 0, "Sol Ring"));
    t.0.phase = Phase::Main1;
    assert!(!t.0.legal(0, Action::Cast(a, 0)) && t.0.legal(0, Action::Cast(b, 0)));
}
#[test]
fn dance_of_the_dead() {
    let mut t = start();
    bury(&mut t, 1, "Krenko, Mob Boss");
    cast(&mut t, 0, "Dance of the Dead", 0);
    let k = t.0.bf.iter().find(|m| m.card == id(&t, "Krenko, Mob Boss")).map(|m| m.id).unwrap();
    assert!(perm(&t, k).ctrl == 0 && perm(&t, k).tapped && pt(&t, k) == (4, 4), "{}", log(&t));
    upkeep(&mut t, 0);
    assert!(perm(&t, k).tapped, "{}", log(&t));
    lands(&mut t, 0, "Swamp", 2);
    upkeep(&mut t, 0);
    assert!(!perm(&t, k).tapped, "{}", log(&t));
    let a = t.0.bf.iter().find(|m| m.card == id(&t, "Dance of the Dead")).unwrap().id;
    kill(&mut t, a);
    assert!(t.0.idx(k).is_none());
}
#[test]
fn path_of_the_descendants() {
    let mut t = start();
    on(&mut t, 0, "Descendants' Path");
    on(&mut t, 0, "Llanowar Elves");
    stock(&mut t, 0, &["Krenko, Mob Boss", "Elvish Mystic", "Forest", "Swamp"]);
    upkeep(&mut t, 0);
    assert_eq!(there(&t, 0, "Krenko, Mob Boss"), 0, "no Goblin there");
    stock(&mut t, 0, &["Elvish Mystic", "Forest", "Swamp"]);
    upkeep(&mut t, 0);
    assert_eq!(there(&t, 0, "Elvish Mystic"), 1, "{}", log(&t));
}
#[test]
fn lightning_staggers_until_her_next_turn() {
    let mut t = start();
    let l = on(&mut t, 0, "Lightning, Army of One");
    strike(&mut t, 0, &[(l, 1)]);
    let was = life(&t, 1);
    let src = t.0.view(at(&t, l));
    t.0.dmg_player(1, 3, &src, false);
    t.0.dmg_player(2, 3, &src, false);
    assert_eq!((life(&t, 1), life(&t, 2)), (was - 6, t.0.pl[3].life - 3), "{}", log(&t));
    upkeep(&mut t, 1);
    let was = life(&t, 1);
    t.0.dmg_player(1, 3, &src, false);
    assert_eq!(life(&t, 1), was - 6, "in that player's turn still");
    upkeep(&mut t, 0);
    let was = life(&t, 1);
    t.0.dmg_player(1, 3, &src, false);
    assert_eq!(life(&t, 1), was - 3);
}
#[test]
fn showdown_strips_and_spares() {
    let mut t = start();
    let (a, b) = (on(&mut t, 0, "Krenko, Mob Boss"), on(&mut t, 1, "Lathliss, Dragon Queen"));
    let d = on(&mut t, 1, "Stuffy Doll");
    cast(&mut t, 0, "Final Showdown", 7);
    assert!(t.0.idx(a).is_some() && t.0.idx(b).is_none() && t.0.idx(d).is_none(), "{}", log(&t));
    let d = on(&mut t, 1, "Stuffy Doll");
    cast(&mut t, 0, "Final Showdown", 4);
    assert!(t.0.idx(d).is_some());
    cast(&mut t, 0, "Final Showdown", 1);
    assert!(perm(&t, d).blank);
    end(&mut t, 0);
    assert!(!perm(&t, d).blank && has(&t, d, INDESTRUCTIBLE));
}
#[test]
fn key_and_stuffy() {
    let mut t = start();
    let k = on(&mut t, 0, "The Key to the Vault");
    let e = on(&mut t, 0, "Lightning, Army of One");
    let i = at(&t, k);
    t.0.bf[i].attached = e;
    stock(&mut t, 0, &["Forest", "Swamp", "Krenko, Mob Boss", "Solemn Simulacrum", "Forest"]);
    strike(&mut t, 0, &[(e, 1)]);
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), there(&t, 0, "Solemn Simulacrum")), (1, 0), "three cards: {}", log(&t));
    let d = enters(&mut t, 0, "Stuffy Doll");
    let q = perm(&t, d).mark.unwrap() as usize;
    let i = at(&t, d);
    t.0.bf[i].sick = false;
    let was = life(&t, q);
    use_it(&mut t, d, 0);
    assert_eq!(life(&t, q), was - if q == 1 { 2 } else { 1 }, "she staggers the one she hit: {}", log(&t));
}
#[test]
fn mantle_untaps() {
    let mut t = start();
    let m = on(&mut t, 0, "Umbral Mantle");
    let e = on(&mut t, 0, "Llanowar Elves");
    let i = at(&t, m);
    t.0.bf[i].attached = e;
    t.0.pl[0].pool = [9; 6];
    let a = Action::Ability(e, LENT, 0);
    assert!(!t.0.legal(0, a), "it isn't tapped");
    sleeps(&mut t, e);
    t.0.act(0, a);
    t.0.refresh();
    assert_eq!((awake(&t, e), pt(&t, e)), (true, (3, 3)), "{}", log(&t));
}
#[test]
fn terramancer_sees_lands_that_werent_played() {
    let mut t = start();
    on(&mut t, 0, "Deep Gnome Terramancer");
    hold(&mut t, 1, "Forest");
    t.0.active = 1;
    t.0.pl[1].land_drops = 1;
    t.0.act(1, Action::Land(From::Hand(0)));
    t.0.settle();
    assert_eq!(there(&t, 0, "Plains"), 0);
    enters(&mut t, 1, "Forest");
    assert_eq!(there(&t, 0, "Plains"), 1, "{}", log(&t));
    enters(&mut t, 1, "Forest");
    assert_eq!(there(&t, 0, "Plains"), 1, "once a turn");
}
#[test]
fn plargg_leaves_one_to_them() {
    let mut t = start();
    on(&mut t, 0, "Plargg and Nassari");
    lands(&mut t, 0, "Mountain", 7);
    for (p, n) in [(0, "Krenko, Mob Boss"), (1, "Lathliss, Dragon Queen"), (2, "Llanowar Elves"), (3, "Solemn Simulacrum")] { let c = id(&t, n); t.0.pl[p].library.push(c) }
    upkeep(&mut t, 0);
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), there(&t, 0, "Lathliss, Dragon Queen"), there(&t, 0, "Llanowar Elves") + there(&t, 0, "Solemn Simulacrum")), (1, 0, 1), "{}", log(&t));
}
#[test]
fn yshtola_ends_twice() {
    let mut t = start();
    on(&mut t, 0, "Y'shtola Rhul");
    on(&mut t, 0, "Solemn Simulacrum");
    end(&mut t, 0);
    let basics = t.0.bf.iter().filter(|m| m.ctrl == 0 && t.0.def(m.card).types & crate::db::BASIC != 0).count();
    assert_eq!(basics, 2, "{}", log(&t));
}
#[test]
fn polarity_flips_a_coin() {
    let mut seen = [false; 2];
    for k in 0..12 {
        let mut t = start();
        t.0.rng = Rng(k * 77 + 5);
        lands(&mut t, 1, "Island", 2);
        lands(&mut t, 1, "Mountain", 1);
        hold(&mut t, 1, "Invert Polarity");
        cast(&mut t, 0, "Lathliss, Dragon Queen", 0);
        let (a, b, g) = (there(&t, 0, "Lathliss, Dragon Queen"), there(&t, 1, "Lathliss, Dragon Queen"), in_gy(&t, 0, "Lathliss, Dragon Queen"));
        if in_gy(&t, 1, "Invert Polarity") == 1 { assert_eq!((a, b + g), (0, 1), "{}", log(&t)); seen[b] = true }
    }
    assert_eq!(seen, [true, true]);
}
#[test]
fn mists_vigor_and_squee() {
    let mut t = start();
    lands(&mut t, 0, "Forest", 3);
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    cast(&mut t, 0, "Constant Mists", 1);
    assert_eq!((in_hand(&t, 0, "Constant Mists"), there(&t, 0, "Forest")), (1, 2), "{}", log(&t));
    let was = life(&t, 0);
    attack(&mut t, 1, &[(k, 0)]);
    assert_eq!(life(&t, 0), was);
    let e = on(&mut t, 0, "Llanowar Elves");
    cast(&mut t, 0, "Wrap in Vigor", 0);
    cast(&mut t, 1, "Final Showdown", 4);
    assert!(t.0.idx(e).is_some() && perm(&t, e).tapped, "{}", log(&t));
    let s = on(&mut t, 0, "Squee, the Immortal");
    kill(&mut t, s);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.pl[0].pool = [9; 6];
    let g = t.0.pl[0].gy.iter().position(|&c| c == id(&t, "Squee, the Immortal")).unwrap();
    assert!(t.0.legal(0, Action::Cast(From::Gy(g), 0)));
    t.0.act(0, Action::Cast(From::Gy(g), 0));
    t.0.settle();
    let s = t.0.bf.iter().find(|m| m.card == id(&t, "Squee, the Immortal")).unwrap().id;
    let i = at(&t, s);
    t.0.leave(i, How::Exile);
    t.0.settle();
    end(&mut t, 0);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    t.0.pl[0].pool = [9; 6];
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)), "from exile, too: {}", log(&t));
}
#[test]
fn slaughter_keeps_four_power() {
    let mut t = start();
    let (a, b, c) = (on(&mut t, 1, "Krenko, Mob Boss"), on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Lathliss, Dragon Queen"));
    let g = on(&mut t, 0, "Stuffy Doll");
    cast(&mut t, 0, "Slaughter the Strong", 0);
    assert_eq!((t.0.idx(a).is_some(), t.0.idx(b).is_some(), t.0.idx(c).is_some(), t.0.idx(g).is_some()), (true, true, false, true), "{}", log(&t));
}
#[test]
fn greatwurm_for_six_counters() {
    let mut t = start();
    let g = on(&mut t, 0, "Quilled Greatwurm");
    let e = on(&mut t, 0, "Llanowar Elves");
    strike(&mut t, 0, &[(g, 1), (e, 2)]);
    assert_eq!((perm(&t, g).counters, perm(&t, e).counters), (7, 1), "{}", log(&t));
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    bury(&mut t, 0, "Quilled Greatwurm");
    t.0.phase = Phase::Main1;
    t.0.active = 0;
    kill(&mut t, g);
    let i = at(&t, k);
    t.0.bf[i].counters = 4;
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)), "five");
    let i = at(&t, k);
    t.0.bf[i].counters = 5;
    assert!(t.0.legal(0, Action::Cast(From::Gy(0), 0)));
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    t.0.settle();
    assert_eq!((perm(&t, k).counters + t.0.bf.iter().filter(|m| m.id == e).map(|m| m.counters).sum::<i32>(), there(&t, 0, "Quilled Greatwurm")), (0, 1), "{}", log(&t));
}
#[test]
fn together_forever_brings_it_home() {
    let mut t = start();
    let k = on(&mut t, 0, "Krenko, Mob Boss");
    let f = enters(&mut t, 0, "Together Forever");
    assert!(perm(&t, k).counters == 1 && usable(&mut t, f, 0), "{}", log(&t));
    use_it(&mut t, f, 0);
    kill(&mut t, k);
    assert_eq!(in_hand(&t, 0, "Krenko, Mob Boss"), 1, "{}", log(&t));
}
#[test]
fn symbiosis_grows_small_ones() {
    let mut t = start();
    stock(&mut t, 0, &["Llanowar Elves", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Krenko, Mob Boss"]);
    cast(&mut t, 0, "Turntimber Symbiosis", 0);
    let e = t.0.bf.iter().find(|m| m.card == id(&t, "Llanowar Elves")).unwrap().id;
    assert_eq!(perm(&t, e).counters, 3, "{}", log(&t));
    stock(&mut t, 0, &["Krenko, Mob Boss", "Swamp", "Swamp"]);
    cast(&mut t, 0, "Turntimber Symbiosis", 0);
    let e = t.0.bf.iter().find(|m| m.card == id(&t, "Krenko, Mob Boss")).unwrap().id;
    assert_eq!(perm(&t, e).counters, 0);
}
#[test]
fn ascension_copies_from_four_on() {
    let mut t = start();
    let a = enters(&mut t, 0, "Firebender Ascension");
    let s = t.0.bf.iter().find(|m| m.card == id(&t, "Soldier 2/2 red firebending 1")).unwrap().id;
    attack(&mut t, 0, &[(s, 1)]);
    assert_eq!(perm(&t, a).charge, 1, "{}", log(&t));
    let i = at(&t, a);
    t.0.bf[i].charge = 3;
    let i = at(&t, s);
    t.0.bf[i].tapped = false;
    t.0.log = Some(vec![]);
    attack(&mut t, 0, &[(s, 1)]);
    assert!(perm(&t, a).charge == 4 && said(&t, "copies the ability"), "{}", log(&t));
}
#[test]
fn virtue_and_vision() {
    let mut t = start();
    on(&mut t, 0, "Virtue of Knowledge");
    enters(&mut t, 0, "Solemn Simulacrum");
    let basics = |t: &T| t.0.bf.iter().filter(|m| m.ctrl == 0 && t.0.def(m.card).types & crate::db::BASIC != 0).count();
    assert_eq!(basics(&t), 2);
    let mut t = start();
    lands(&mut t, 0, "Island", 2);
    let h = hold(&mut t, 0, "Virtue of Knowledge");
    assert!(!t.0.legal(0, Action::Cast(h, HALF)), "only for an ability");
    let n = basics(&t);
    enters(&mut t, 0, "Solemn Simulacrum");
    assert_eq!((basics(&t) - n, t.0.pl[0].exile.len()), (2, 1), "copied, and on an adventure: {}", log(&t));
}
#[test]
fn vault_looks_on() {
    let mut t = start();
    stock(&mut t, 0, &["Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Krenko, Mob Boss", "Lathliss, Dragon Queen", "Swamp", "Swamp", "Swamp", "Forest", "Forest"]);
    lands(&mut t, 0, "Forest", 6);
    cast(&mut t, 0, "Lim-Dûl's Vault", 0);
    let l = &t.0.pl[0].library;
    assert!(l.len() == 12 && t.0.def(l[11]).types & CREATURE != 0 && life(&t, 0) >= 38, "{}", log(&t));
}
#[test]
fn stone_ripples() {
    let mut t = start();
    on(&mut t, 0, "Thrumming Stone");
    stock(&mut t, 0, &["Llanowar Elves", "Swamp", "Elvish Mystic", "Swamp", "Llanowar Elves", "Swamp", "Swamp", "Swamp", "Swamp", "Llanowar Elves"]);
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!((there(&t, 0, "Llanowar Elves"), there(&t, 0, "Elvish Mystic")), (4, 0), "{}", log(&t));
}
#[test]
fn stockpile_grows() {
    let mut t = start();
    let g = on(&mut t, 0, "Glittering Stockpile");
    let e = hold(&mut t, 0, "Lightning Bolt");
    t.0.act(0, Action::Cast(e, 0));
    assert_eq!((perm(&t, g).charge, perm(&t, g).tapped), (1, true), "{}", log(&t));
    let i = at(&t, g);
    (t.0.bf[i].tapped, t.0.bf[i].charge) = (false, 4);
    let k = hold(&mut t, 0, "Krenko, Mob Boss");
    t.0.act(0, Action::Cast(k, 0));
    assert_eq!((there(&t, 0, "Glittering Stockpile"), there(&t, 0, "Krenko, Mob Boss")), (0, 1), "{}", log(&t));
}
#[test]
fn emrakul_takes_and_is_paid_for() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    cast(&mut t, 0, "Emrakul, the World Anew", 0);
    let e = t.0.bf.iter().find(|m| m.card == id(&t, "Emrakul, the World Anew")).unwrap().id;
    assert_eq!(perm(&t, k).ctrl, 0, "{}", log(&t));
    kill(&mut t, e);
    assert!(t.0.idx(k).is_none());
    // madness
    let mut t = start();
    lands(&mut t, 0, "Command Tower", 6);
    hold(&mut t, 0, "Emrakul, the World Anew");
    t.0.discard(0, 1);
    assert_eq!(there(&t, 0, "Emrakul, the World Anew"), 0, "no colorless mana");
    for _ in 0..3 { on(&mut t, 0, "Sol Ring"); }
    hold(&mut t, 0, "Emrakul, the World Anew");
    t.0.discard(0, 1);
    t.0.settle();
    assert_eq!(there(&t, 0, "Emrakul, the World Anew"), 1, "{}", log(&t));
}
#[test]
fn starfield_wakes_them() {
    let mut t = start();
    let s = on(&mut t, 0, "Starfield of Nyx");
    let f = on(&mut t, 0, "Food Chain");
    lands(&mut t, 0, "Together Forever", 2);
    assert_eq!(perm(&t, f).types & CREATURE, 0);
    on(&mut t, 0, "Assault Formation");
    t.0.refresh();
    assert_eq!((perm(&t, f).types & CREATURE, pt(&t, f), perm(&t, s).types & CREATURE), (CREATURE, (3, 3), 0));
    bury(&mut t, 0, "Virtue of Knowledge");
    upkeep(&mut t, 0);
    assert_eq!(there(&t, 0, "Virtue of Knowledge"), 1, "{}", log(&t));
}
#[test]
fn walkers_twice() {
    let mut t = start();
    let g = on(&mut t, 0, "Liliana of the Dark Realms");
    let v = on(&mut t, 0, "The Chain Veil");
    let was = life(&t, 0);
    end(&mut t, 0);
    assert_eq!(life(&t, 0), was - 2);
    t.0.phase = Phase::Main1;
    t.0.active = 0;
    t.0.turn += 1;
    use_it(&mut t, g, 0);
    assert!(!usable(&mut t, g, 0));
    use_it(&mut t, v, 0);
    assert!(usable(&mut t, g, 0));
    use_it(&mut t, g, 0);
    assert!(!usable(&mut t, g, 0));
    let was = life(&t, 0);
    end(&mut t, 0);
    assert_eq!(life(&t, 0), was, "{}", log(&t));
    let mut t = start();
    let g = on(&mut t, 0, "Liliana of the Dark Realms");
    on(&mut t, 0, "Oath of Teferi");
    use_it(&mut t, g, 0);
    use_it(&mut t, g, 0);
    assert!(!usable(&mut t, g, 0));
}
#[test]
fn gauntlet_lends_and_adds() {
    let mut t = start();
    let g = on(&mut t, 0, "Liliana of the Dark Realms");
    on(&mut t, 0, "Ichormoon Gauntlet");
    t.0.act(0, Action::Ability(g, LENT, 0));
    t.0.settle();
    assert_eq!(perm(&t, g).charge, 4, "{}", log(&t));
    assert!(!usable(&mut t, g, 0) && !t.0.legal(0, Action::Ability(g, LENT + 1, 0)));
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(perm(&t, g).charge, 5, "{}", log(&t));
}
#[test]
fn bombardment_grows() {
    let mut t = start();
    on(&mut t, 0, "Arcane Bombardment");
    bury(&mut t, 0, "Lightning Bolt");
    for q in 1..4 { t.0.pl[q].life = 9 }
    let sum = |t: &T| (1..4).map(|q| life(t, q)).sum::<i32>();
    let was = sum(&t);
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!((sum(&t), in_gy(&t, 0, "Lightning Bolt")), (was - 3, 0), "{}", log(&t));
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(sum(&t), was - 3, "the first of the turn");
    upkeep(&mut t, 0);
    t.0.phase = Phase::Main1;
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(sum(&t), was - 6, "{}", log(&t));
}
#[test]
fn halvar_and_his_sword() {
    let mut t = start();
    let h = on(&mut t, 0, "Halvar, God of Battle");
    let g = on(&mut t, 0, "Dragonfire Blade");
    let e = on(&mut t, 0, "Llanowar Elves");
    let i = at(&t, g);
    t.0.bf[i].attached = e;
    t.0.refresh();
    assert!(has(&t, e, DOUBLE) && !has(&t, h, DOUBLE));
    let mut t = start();
    cast(&mut t, 0, "Halvar, God of Battle", HALF);
    let s = t.0.bf.iter().find(|m| t.0.def(m.card).name == "Sword of the Realms").map(|m| m.id).unwrap();
    let e = on(&mut t, 0, "Krenko, Mob Boss");
    let i = at(&t, s);
    t.0.bf[i].attached = e;
    t.0.refresh();
    assert_eq!(pt(&t, e), (5, 3));
    kill(&mut t, e);
    assert_eq!(in_hand(&t, 0, "Krenko, Mob Boss"), 1, "{}", log(&t));
}
#[test]
fn unagi_and_the_bent_ward() {
    let mut t = start();
    let u = on(&mut t, 1, "The Unagi of Kyoshi Island");
    assert!(!t.0.targetable(at(&t, u), 0));
    lands(&mut t, 0, "Forest", 2);
    lands(&mut t, 0, "Goblin 1/1", 1);
    assert!(!t.0.targetable(at(&t, u), 0));
    lands(&mut t, 0, "Goblin 1/1", 1);
    assert!(t.0.targetable(at(&t, u), 0));
    let i = at(&t, u);
    assert!(t.0.aims_at(i, 0) && t.0.bf.iter().filter(|m| m.ctrl == 0).all(|m| m.tapped), "{}", log(&t));
    let n = t.0.pl[1].hand.len();
    t.0.draw(0, 2);
    t.0.settle();
    assert_eq!(t.0.pl[1].hand.len(), n + 2);
}
#[test]
fn saheeli_changes_a_servo() {
    let mut t = start();
    let s = on(&mut t, 0, "Saheeli, Sublime Artificer");
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(there(&t, 0, "Servo"), 1);
    on(&mut t, 0, "Fallen Shinobi");
    let v = t.0.bf.iter().find(|m| m.card == id(&t, "Servo")).unwrap().id;
    let i = at(&t, v);
    t.0.bf[i].sick = false;
    use_it(&mut t, s, 0);
    assert!(perm(&t, v).card == id(&t, "Fallen Shinobi") && perm(&t, v).types & ARTIFACT != 0, "{}", log(&t));
    end(&mut t, 0);
    assert_eq!(perm(&t, v).card, id(&t, "Servo"));
}
#[test]
fn augury_one_of_each_type() {
    let mut t = start();
    stock(&mut t, 0, &["Forest", "Krenko, Mob Boss", "Llanowar Elves", "Lightning Bolt", "Ponder", "Food Chain", "Together Forever", "Solemn Simulacrum", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp"]);
    lands(&mut t, 0, "Forest", 4);
    let was: i32 = (1..4).map(|q| life(&t, q)).sum();
    cast(&mut t, 0, "Aminatou's Augury", 0);
    let creatures = there(&t, 0, "Krenko, Mob Boss") + there(&t, 0, "Llanowar Elves") + there(&t, 0, "Solemn Simulacrum");
    assert_eq!((there(&t, 0, "Forest") - 4, creatures, there(&t, 0, "Food Chain") + there(&t, 0, "Together Forever"), (1..4).map(|q| life(&t, q)).sum::<i32>() - was), (1, 2, 1, -3), "{}", log(&t));
}
#[test]
fn kozilek_manifests_hands() {
    let mut t = start();
    for _ in 0..2 { hold(&mut t, 0, "Swamp"); hold(&mut t, 1, "Swamp"); }
    cast(&mut t, 0, "Kozilek, the Broken Reality", 0);
    let faces = |q: u8| t.0.bf.iter().filter(|m| m.ctrl == q && t.0.def(m.card).name == "Manifest 2/2").map(|m| (m.p, m.t)).collect::<Vec<_>>();
    assert_eq!((faces(0), faces(1).len(), t.0.pl[0].hand.len()), (vec![(5, 4), (5, 4)], 2, 4), "{}", log(&t));
}
#[test]
fn skydiver_steals_what_it_paid_for() {
    let mut t = start();
    let r = on(&mut t, 1, "Lightning Greaves");
    cast(&mut t, 0, "Thieving Skydiver", 1);
    assert_eq!(perm(&t, r).ctrl, 1, "{}", log(&t));
    cast(&mut t, 0, "Thieving Skydiver", 2);
    let m = perm(&t, r);
    assert!(m.ctrl == 0 && m.attached != 0, "{}", log(&t));
}
#[test]
fn vat_keeps_one() {
    let mut t = start();
    let v = on(&mut t, 0, "Mimic Vat");
    let (a, b) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Krenko, Mob Boss"));
    kill(&mut t, a);
    assert!(gone(&t, 1, "Llanowar Elves") == 0 && in_gy(&t, 1, "Llanowar Elves") == 0 && perm(&t, v).kept.len() == 1);
    kill(&mut t, b);
    assert_eq!((in_gy(&t, 1, "Llanowar Elves"), in_gy(&t, 1, "Krenko, Mob Boss")), (1, 0), "{}", log(&t));
    use_it(&mut t, v, 0);
    let k = t.0.bf.iter().find(|m| m.card == id(&t, "Krenko, Mob Boss")).unwrap().id;
    assert!(perm(&t, k).ctrl == 0 && has(&t, k, HASTE), "{}", log(&t));
    end(&mut t, 0);
    assert!(t.0.idx(k).is_none() && perm(&t, v).kept.len() == 1);
}
#[test]
fn deeps_copy_a_buried_land() {
    let mut t = start();
    let d = enters(&mut t, 0, "Echoing Deeps");
    assert_eq!((perm(&t, d).card, perm(&t, d).tapped), (id(&t, "Echoing Deeps"), false));
    bury(&mut t, 1, "Command Tower");
    let d = enters(&mut t, 0, "Echoing Deeps");
    assert_eq!((perm(&t, d).card, perm(&t, d).tapped), (id(&t, "Command Tower"), true), "{}", log(&t));
    end(&mut t, 0);
    assert_eq!(perm(&t, d).card, id(&t, "Command Tower"));
}
#[test]
fn gisela_melds() {
    let mut t = start();
    let g = on(&mut t, 0, "Gisela, the Broken Blade");
    end(&mut t, 0);
    assert_eq!(perm(&t, g).card, id(&t, "Gisela, the Broken Blade"));
    let b = on(&mut t, 0, "Bruna, the Fading Light");
    end(&mut t, 0);
    let brisela = id(&t, "Brisela, Voice of Nightmares");
    let m = t.0.bf.iter().find(|m| m.card == brisela).unwrap_or_else(|| panic!("{}", log(&t))).id;
    assert!(t.0.idx(b).is_none() && t.0.idx(g).is_none() && pt(&t, m) == (9, 10), "a new permanent: {}", log(&t));
    t.0.active = 1;
    assert!(!can(&mut t, 1, "Ponder", 0));
    kill(&mut t, m);
    assert_eq!((in_gy(&t, 0, "Gisela, the Broken Blade"), in_gy(&t, 0, "Bruna, the Fading Light")), (1, 1), "{}", log(&t));
}
#[test]
fn squire_and_formation() {
    let mut t = start();
    let s = enters(&mut t, 0, "Selfless Squire");
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let was = life(&t, 0);
    let i = at(&t, s);
    t.0.bf[i].tapped = true;
    attack(&mut t, 1, &[(k, 0)]);
    assert_eq!((life(&t, 0), perm(&t, s).counters), (was, 3), "{}", log(&t));
    let mut t = start();
    let f = on(&mut t, 0, "Assault Formation");
    let w = on(&mut t, 0, "Wall of Omens");
    assert!(!t.0.can_attack(perm(&t, w)));
    use_it(&mut t, f, 0);
    assert!(t.0.can_attack(perm(&t, w)), "{}", log(&t));
    let was = life(&t, 1);
    attack(&mut t, 0, &[(w, 1)]);
    assert_eq!(life(&t, 1), was - 4);
}
#[test]
fn expropriate_asks_everybody() {
    let mut t = start();
    let k = on(&mut t, 1, "Lathliss, Dragon Queen");
    on(&mut t, 2, "Llanowar Elves");
    cast(&mut t, 0, "Expropriate", 0);
    let turns = t.0.extra_turns.iter().filter(|&&q| q == 0).count();
    let got = perm(&t, k).ctrl == 0;
    assert!(turns >= 1 && turns + there(&t, 0, "Llanowar Elves") + got as usize >= 2 && turns < 4, "{}", log(&t));
    assert_eq!(gone(&t, 0, "Expropriate"), 1);
}
#[test]
fn shadrix_gives_two() {
    let mut t = start();
    on(&mut t, 0, "Shadrix Silverquill");
    on(&mut t, 0, "Llanowar Elves");
    t.0.active = 0;
    let v = t.0.card_view(id(&t, "Ponder"), 0);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    let mine = (there(&t, 0, "Inkling 2/1 flying"), t.0.pl[0].hand.len(), t.0.bf.iter().filter(|m| m.ctrl == 0 && m.counters > 0).count().min(1));
    assert_eq!(mine.0 + mine.1 + mine.2, 1, "one for each: {}", log(&t));
}
#[test]
fn odric_chooses_blocks() {
    let mut t = start();
    let o = on(&mut t, 0, "Odric, Master Tactician");
    let e: Vec<u32> = (0..3).map(|_| on(&mut t, 0, "Llanowar Elves")).collect();
    for _ in 0..4 { on(&mut t, 1, "Lathliss, Dragon Queen"); }
    let was = life(&t, 1);
    attack(&mut t, 0, &[(o, 1), (e[0], 1), (e[1], 1), (e[2], 1)]);
    assert_eq!(life(&t, 1), was - 6, "{}", log(&t));
}
#[test]
fn wand_and_tinybones() {
    let mut t = start();
    let w = on(&mut t, 0, "Wand of Wonder");
    for q in 1..4 { let c = id(&t, "Lightning Bolt"); t.0.pl[q].library.push(c) }
    let was: i32 = (1..4).map(|q| life(&t, q)).sum();
    use_it(&mut t, w, 0);
    let dealt = was - (1..4).map(|q| life(&t, q)).sum::<i32>();
    assert!(dealt >= 3 && dealt % 3 == 0 && dealt <= 9, "{}", log(&t));
    let mut t = start();
    let b = on(&mut t, 0, "Tinybones, Bauble Burglar");
    hold(&mut t, 1, "Krenko, Mob Boss");
    t.0.discard(1, 1);
    t.0.settle();
    t.0.pl[0].pool = [0, 0, 0, 0, 0, 9];
    assert!(t.0.pl[0].exile.len() == 1 && in_gy(&t, 1, "Krenko, Mob Boss") == 0 && t.0.legal(0, Action::Cast(From::Exile(0), 0)), "{}", log(&t));
    t.0.active = 1;
    assert!(!t.0.legal(0, Action::Cast(From::Exile(0), 0)));
    t.0.active = 0;
    kill(&mut t, b);
    assert!(!t.0.legal(0, Action::Cast(From::Exile(0), 0)));
    let mut t = start();
    let b = on(&mut t, 0, "Tinybones, the Pickpocket");
    bury(&mut t, 1, "Lightning Bolt");
    bury(&mut t, 1, "Krenko, Mob Boss");
    t.0.connects(b, 1);
    assert_eq!(there(&t, 0, "Krenko, Mob Boss"), 0, "it has to be paid for");
    lands(&mut t, 0, "Swamp", 4);
    t.0.connects(b, 1);
    assert_eq!((there(&t, 0, "Krenko, Mob Boss"), in_gy(&t, 1, "Krenko, Mob Boss"), t.0.mana_available(0)), (1, 0, 0), "{}", log(&t));
}
#[test]
fn flourishing_x() {
    let mut t = start();
    on(&mut t, 0, "Unbound Flourishing");
    cast(&mut t, 0, "Stonecoil Serpent", 3);
    let s = t.0.bf.iter().find(|m| m.card == id(&t, "Stonecoil Serpent")).unwrap();
    assert_eq!(s.p, 6, "{}", log(&t));
    let was = life(&t, 1);
    cast(&mut t, 0, "Exsanguinate", 2);
    assert_eq!(life(&t, 1), was - 4, "{}", log(&t));
}
#[test]
fn inga_and_esika() {
    let mut t = start();
    on(&mut t, 0, "Inga and Esika");
    for _ in 0..3 { on(&mut t, 0, "Wall of Omens"); }
    let h = hold(&mut t, 0, "Krenko, Mob Boss");
    let b = hold(&mut t, 0, "Lightning Bolt");
    t.0.refresh();
    assert!(t.0.legal(0, Action::Cast(h, 0)) && !t.0.legal(0, Action::Cast(b, 0)));
    t.0.act(0, Action::Cast(h, 0));
    t.0.settle();
    assert_eq!(t.0.pl[0].hand.len(), 2, "four from creatures: {}", log(&t));
    let e = hold(&mut t, 0, "Elvish Mystic");
    lands(&mut t, 0, "Forest", 1);
    t.0.act(0, Action::Cast(e, 0));
    t.0.settle();
    assert_eq!(t.0.pl[0].hand.len(), 2);
}
#[test]
fn skyhunter_finds_arms() {
    let mut t = start();
    let s = on(&mut t, 0, "Armored Skyhunter");
    stock(&mut t, 0, &["Swamp", "Lightning Greaves", "Swamp", "Swamp", "Swamp", "Swamp", "Dragonfire Blade"]);
    attack(&mut t, 0, &[(s, 1)]);
    let g = t.0.bf.iter().find(|m| m.card == id(&t, "Lightning Greaves")).unwrap();
    assert!(g.attached != 0 && there(&t, 0, "Dragonfire Blade") == 0, "{}", log(&t));
}
#[test]
fn deadpool_swaps_texts() {
    let mut t = start();
    let k = on(&mut t, 1, "Krenko, Mob Boss");
    let d = enters(&mut t, 0, "Deadpool, Trading Card");
    let i = at(&t, d);
    t.0.bf[i].sick = false;
    use_it(&mut t, d, 0);
    assert_eq!(there(&t, 0, "Goblin 1/1"), 0, "no Goblin to count: {}", log(&t));
    let was = life(&t, 1);
    upkeep(&mut t, 1);
    assert_eq!(life(&t, 1), was - 3, "{}", log(&t));
    let _ = k;
}
#[test]
fn powerbalance_and_spider_sense() {
    let mut t = start();
    on(&mut t, 0, "Powerbalance");
    stock(&mut t, 0, &["Elvish Mystic", "Swamp"]);
    t.0.active = 1;
    cast(&mut t, 1, "Krenko, Mob Boss", 0);
    assert_eq!(there(&t, 0, "Elvish Mystic"), 0);
    cast(&mut t, 1, "Llanowar Elves", 0);
    assert_eq!(there(&t, 0, "Elvish Mystic"), 1, "{}", log(&t));
    let mut t = start();
    lands(&mut t, 1, "Island", 1);
    let g = on(&mut t, 1, "Goblin 1/1");
    hold(&mut t, 1, "Spider-Sense");
    let h = hold(&mut t, 0, "Expropriate");
    t.0.pl[0].pool = [9; 6];
    sleeps(&mut t, g);
    t.0.act(0, Action::Cast(h, 0));
    t.0.settle();
    assert_eq!((in_gy(&t, 0, "Expropriate"), there(&t, 1, "Goblin 1/1")), (1, 0), "{}", log(&t));
}
/// Alone in a deck each of these has to switch the rules on that it needs (in a pod with others somebody else had done it).
#[test]
fn each_card_switches_its_rules_on() {
    let db = start().0.db;
    for n in ["Virtue of Knowledge", "Lim-Dûl's Vault", "Food Chain", "Klauth, Unrivaled Ancient", "Gonti, Night Minister", "Deep Gnome Terramancer", "Teferi, Master of Time", "Oath of Teferi", "The Chain Veil", "Ichormoon Gauntlet", "Drana and Linvala", "Squee, the Immortal", "Emrakul, the World Anew",
        "Sakashima the Impostor", "Imposter Mech", "Likeness Looter", "Echoing Deeps", "Halo Fountain", "Inga and Esika", "Selfless Squire", "Tinybones, Bauble Burglar", "Unbound Flourishing", "Firebender Ascension", "The Unagi of Kyoshi Island", "Spider-Sense", "Dragonfire Blade", "Wizard's Staff"] {
        assert!(crate::db::Any::of(&db.cards[db.index[n] as usize]).named, "{n}");
    }
}
#[test]
fn teferi_and_emrakul_near_misses() {
    // her protection: a spell can't have her as its target, and what was cast this turn can't block her
    let mut t = start();
    let e = on(&mut t, 0, "Emrakul, the World Anew");
    let c = id(&t, "Lightning Bolt");
    let v = t.0.card_view(c, 1);
    assert!(t.0.safe_there(at(&t, e), &v));
    let old = on(&mut t, 1, "Krenko, Mob Boss");
    let i = at(&t, old);
    t.0.bf[i].born = 1;
    let v = t.0.view(i);
    assert!(!t.0.safe_there(at(&t, e), &v), "it was there before");
}
