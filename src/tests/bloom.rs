//! The four Bloomburrow precons (src/bloom.rs and data/cards/bello.json, zinnia.json, bumbleflower.json, hazel.json).
use super::blocks::{B, SET};
use crate::db::*;
use crate::game::*;
use std::sync::OnceLock;

const DECKS: [&str; 5] = ["bello", "zinnia", "bumbleflower", "hazel", "lathliss"];
fn db() -> &'static Db {
    static D: OnceLock<Db> = OnceLock::new();
    D.get_or_init(|| Db::load(".", &DECKS.map(String::from)).unwrap())
}
/// Player 0 plays this deck, the others Lathliss; first main phase of turn 5.
fn table(deck: &str) -> B {
    let mut g = Game::new(db(), &SET, &[DECKS.iter().position(|d| *d == deck).unwrap(), 4, 4, 4], 7);
    (g.turn, g.pl[0].land_drops) = (5, 1);
    for q in &mut g.pl { q.hand.clear() }
    B(g)
}
impl B {
    fn turn_of(&mut self, p: u8) { self.0.active = p; self.0.refresh() }
    fn untap(&mut self) { for m in &mut self.0.bf { m.tapped = false } }
    fn logs(&mut self) { self.0.log = Some(vec![]) }
    fn said(&self, s: &str) -> usize { self.0.log.as_ref().unwrap().iter().filter(|l| l.contains(s)).count() }
}

#[test]
fn every_card_is_mapped() { assert_eq!(db().unmapped, Vec::<String>::new()) }

// ---- Bello
#[test]
fn a_class_gains_levels() {
    let mut t = table("bello");
    let c = t.enters(0, "Alchemist's Talent");
    assert_eq!(t.n(0, "Treasure"), 2);
    assert!(t.0.bf.iter().filter(|m| m.id != c).all(|m| m.tapped));
    t.lands(0, "Mountain", 2);
    t.0.bf.retain(|m| t.0.db.cards[m.card as usize].name != "Treasure");
    t.act(c, 0, 0);
    assert_eq!(t.at(c).level, 1);
    t.untap();
    assert!(!t.0.legal(0, Action::Ability(c, 0, 0)), "only once");
    assert!(!t.0.legal(0, Action::Ability(c, 1, 0)), "five mana");
    // a Treasure makes two mana now
    t.0.bf.retain(|m| m.types & LAND == 0);
    t.put(0, "Treasure");
    assert!(t.pays("{R}{R}") && !t.pays("{R}{R}{R}"));
    t.lands(0, "Mountain", 5);
    let life = t.0.pl[2].life;
    for m in &mut t.0.bf { m.tapped = m.types & LAND == 0 }
    t.act(c, 1, 0);
    let i = t.0.bf.iter().position(|m| t.0.def(m.card).name == "Treasure").unwrap();
    t.0.bf[i].tapped = false;
    // level 3: damage for a spell that a Treasure paid for
    t.cast("Sakura-Tribe Elder", 0);
    assert_eq!(t.0.pl[2].life, life - 2);
    t.lands(0, "Forest", 2);
    t.cast("Sakura-Tribe Elder", 0);
    assert_eq!(t.0.pl[2].life, life - 2, "no Treasure in it");
}
#[test]
fn the_first_spell_with_a_treasure_cascades() {
    let mut t = table("bello");
    t.enters(0, "Rain of Riches");
    t.lands(0, "Forest", 3);
    t.top("Sol Ring");
    t.top("Forest");
    t.cast("Goreclaw, Terror of Qal Sisma", 0);
    assert_eq!((t.n(0, "Sol Ring"), t.n(0, "Treasure")), (1, 1));
    t.top("Sol Ring");
    t.lands(0, "Forest", 1);
    let i = t.0.bf.iter().position(|m| t.0.def(m.card).name == "Sol Ring").unwrap();
    t.0.bf[i].tapped = true;
    t.cast("Sakura-Tribe Elder", 0);
    assert_eq!((t.n(0, "Sol Ring"), t.n(0, "Treasure")), (1, 0), "only the first one each turn");
}
#[test]
fn decimate_needs_all_four() {
    let mut t = table("bello");
    t.lands(0, "Mountain", 2);
    t.lands(0, "Forest", 2);
    let all = ["Sol Ring", "Rampaging Baloths", "Rain of Riches"].map(|n| t.put(1, n));
    t.hand("Decimate");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)), "only its own lands are there: a pilot leaves it");
    t.lands(1, "Mountain", 1);
    t.cast("Decimate", 0);
    assert!(all.iter().all(|&x| !t.there(x)));
    assert_eq!((t.n(0, "Mountain") + t.n(0, "Forest"), t.n(1, "Mountain")), (4, 0));
    t.hand("Decimate");
    t.untap();
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
}
/// (src/tests/removal.rs has the other decks')
#[test]
fn removal_is_for_what_works_for_others() {
    for (deck, card) in [("bello", "Decimate"), ("zinnia", "Stolen by the Fae"), ("bumbleflower", "Broken Wings"), ("hazel", "Putrefy"), ("hazel", "Casualties of War"), ("hazel", "Maelstrom Pulse"), ("hazel", "Tear Asunder"), ("hazel", "Windgrace's Judgment")] {
        let mut t = table(deck);
        t.0.pl[0].cmd_zone = false;
        for l in ["Plains", "Island", "Swamp", "Mountain", "Forest"] { t.lands(0, l, 3) }
        let mine = ["Sol Ring", "Rampaging Baloths", "Rain of Riches"].map(|n| t.put(0, n));
        t.hand(card);
        t.logs();
        t.0.phase = Phase::Main2;
        t.0.main_phase();
        assert!(mine.iter().all(|&x| t.there(x)) && t.cards() == 1, "{card}: {:#?}", t.0.log);
    }
    // borrowed for the turn: it attacks first
    for card in ["Putrefy", "Maelstrom Pulse"] {
        let mut t = table("hazel");
        t.0.pl[0].cmd_zone = false;
        t.lands(0, "Swamp", 2);
        t.lands(0, "Forest", 2);
        let id = t.put(1, "Rampaging Baloths");
        let i = t.0.idx(id).unwrap();
        t.0.claim(i, 0, true);
        t.0.bf[i].sick = false;
        t.hand(card);
        t.logs();
        t.0.main_phase();
        t.0.finish_turn();
        assert!(!t.there(id), "{card}: {:#?}", t.0.log);
        assert_eq!((1..4).map(|q| t.0.pl[q].life).sum::<i32>(), 114, "{card}: {:#?}", t.0.log);
    }
}
#[test]
fn domri() {
    let mut t = table("bello");
    let bear = t.put(0, "Sakura-Tribe Elder");
    let d = t.enters(0, "Domri, Anarch of Bolas");
    assert_eq!((t.pt(bear), t.at(d).charge), ((2, 1), 3));
    t.act(d, 0, 0);
    assert!(t.0.pl[0].pool.iter().sum::<i32>() == 1 && t.0.pl[0].sure_beasts);
}
#[test]
fn what_a_bear_hid() {
    let mut t = table("bello");
    for n in ["Sol Ring", "Forest", "Gilded Lotus", "Forest", "Explore", "Sol Ring"] { t.top(n) }
    let u = t.enters(0, "Evercoat Ursine");
    assert_eq!(t.at(u).kept.len(), 2);
    assert_eq!(t.at(u).kept.iter().map(|k| t.0.def(k.0).mv).max(), Some(5));
    let i = t.0.idx(u).unwrap();
    (t.0.bf[i].sick, t.0.active) = (false, 0);
    t.hit(&[(u, 1)]);
    assert_eq!((t.at(u).kept.len(), t.n(0, "Gilded Lotus")), (1, 1), "one of them, the pilot's choice");
}
#[test]
fn grothama_is_fought_and_pays_for_it() {
    let mut t = table("bello");
    let g = t.put(1, "Grothama, All-Devouring");
    let v = t.0.view(t.0.idx(g).unwrap());
    let d = t.put(0, "Ghalta, Primal Hunger");
    let i = t.0.idx(d).unwrap();
    t.0.active = 0;
    // (the fight alone)
    let loan = db().cards[v.card as usize].loans[0];
    let src = View { card: loan, ..t.0.view(i) };
    let mut c = t.0.ctx(0, src);
    t.0.run(&db().cards[loan as usize].r.trig[0].fx, &mut c);
    let was = t.cards();
    t.0.settle();
    assert!(!t.there(g) && t.there(d), "12 damage; Ghalta takes 10 and has 12");
    assert_eq!((t.cards(), t.0.pl[1].hand.len()), (was + 12, 0), "a card for each damage from its own");
}
#[test]
fn the_hawk_keeps_what_it_takes_only_while_it_is_there() {
    let mut t = table("bello");
    let h = t.put(0, "Pyreswipe Hawk");
    let l = t.put(1, "Gilded Lotus");
    t.lands(0, "Forest", 6);
    t.cast("Rampaging Baloths", 0);
    assert_eq!(t.at(l).ctrl, 0, "the sixth mana");
    t.kill(h);
    assert_eq!(t.at(l).ctrl, 1);
}
#[test]
fn ten_permanents_are_a_city() {
    let mut t = table("bello");
    t.put(0, "Tendershoot Dryad");
    let s = t.put(0, "Saproling 1/1");
    t.lands(0, "Forest", 7);
    t.0.settle();
    assert_eq!(t.pt(s), (1, 1));
    t.lands(0, "Forest", 1);
    t.0.settle();
    assert_eq!(t.pt(s), (3, 3));
    t.0.bf.retain(|m| m.types & LAND == 0);
    t.0.settle();
    assert_eq!(t.pt(s), (3, 3), "for the rest of the game");
}

// ---- Zinnia
#[test]
fn offspring_for_every_creature_spell() {
    let mut t = table("zinnia");
    let z = t.put(0, "Zinnia, Valley's Voice");
    t.lands(0, "Plains", 4);
    t.hand("Selfless Spirit");
    let (plain, kid) = (Action::Cast(From::Hand(0), 0), Action::Cast(From::Hand(0), KID));
    assert!(t.0.legal(0, plain) && t.0.legal(0, kid) && t.0.actions(0, false).iter().any(|a| matches!(a, Action::Cast(_, x) if *x <= KID)));
    t.0.act(0, kid);
    let l: Vec<(i32, i32)> = t.0.bf.iter().filter(|m| m.card == t.c("Selfless Spirit")).map(|m| (m.p, m.t)).collect();
    assert_eq!(l, [(2, 1), (1, 1)]);
    assert!(t.0.bf.iter().filter(|m| m.types & LAND != 0).all(|m| m.tapped), "two and two");
    assert_eq!(t.pt(z), (2, 3), "the token has base power 1");
    // its own offspring and this one
    let mut t = table("zinnia");
    t.put(0, "Zinnia, Valley's Voice");
    t.lands(0, "Mountain", 6);
    t.hand("Agate Instigator");
    t.0.act(0, Action::Cast(From::Hand(0), KID - 1));
    assert_eq!(t.n(0, "Agate Instigator"), 3);
    let mut t = table("zinnia");
    t.lands(0, "Plains", 4);
    t.hand("Selfless Spirit");
    assert!(!t.0.legal(0, kid), "without her");
}
#[test]
fn arthur_brings_somebody_along() {
    let mut t = table("zinnia");
    let (a, b) = (t.put(0, "Arthur, Marigold Knight"), t.put(0, "Selfless Spirit"));
    t.0.pl[0].library = vec![t.c("Plains"); 20];
    t.top("Sun Titan");
    let life = t.0.pl[1].life;
    t.logs();
    t.hit(&[(a, 1), (b, 1)]);
    assert!(t.said("finds Sun Titan") == 1 && t.0.pl[1].life <= life - 12 && t.0.pl[0].hand.contains(&t.c("Sun Titan")), "and it goes to hand: {}", t.0.pl[1].life);
    assert_eq!(t.n(0, "Sun Titan"), 0);
    t.untap();
    t.top("Sun Titan");
    t.hit(&[(a, 1)]);
    assert_eq!(t.said("finds Sun Titan"), 1, "alone he doesn't");
    // nobody found: he himself stays
    t.0.pl[0].library = vec![t.c("Plains"); 20];
    t.untap();
    t.hit(&[(a, 1), (b, 1)]);
    assert!(t.there(a));
}
#[test]
fn a_chauffeur_and_his_citizens() {
    let mut t = table("zinnia");
    t.put(0, "Selfless Spirit");
    t.put(0, "Selfless Spirit");
    let c = t.enters(0, "Boss's Chauffeur");
    assert_eq!(t.pt(c), (3, 3));
    t.enters(0, "Selfless Spirit");
    assert_eq!(t.pt(c), (4, 4));
    t.kill(c);
    assert_eq!(t.tokens(0, "Citizen"), 4);
}
#[test]
fn dusk_and_dawn() {
    let mut t = table("zinnia");
    t.lands(0, "Plains", 5);
    let (big, small) = (t.put(1, "Rampaging Baloths"), t.put(1, "Selfless Spirit"));
    t.cast("Dusk", 0);
    assert!(!t.there(big) && t.there(small));
    t.untap();
    t.grave(0, "Selfless Spirit");
    t.grave(0, "Agate Instigator");
    t.grave(0, "Sun Titan");
    let k = t.0.pl[0].gy.iter().position(|&c| c == t.c("Dusk")).expect("in the graveyard");
    let a = Action::Cast(From::Gy(k), 0);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!((t.cards(), t.0.pl[0].gy.clone()), (2, vec![t.c("Sun Titan")]), "both small ones; Dawn is exiled");
}
#[test]
fn echoing_assault() {
    let mut t = table("zinnia");
    t.put(0, "Echoing Assault");
    let s = t.put(0, "Sun Titan");
    t.0.bf.retain(|m| m.ctrl == 0);
    let life = t.0.pl[1].life;
    t.hit(&[(s, 1)]);
    assert_eq!((t.n(0, "Sun Titan"), t.0.pl[1].life), (2, life - 7), "6 and 1");
    let copy = t.0.bf.iter().find(|m| m.copy).unwrap();
    assert!((copy.p, copy.t) == (1, 1) && copy.kw & MENACE != 0);
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    assert_eq!(t.n(0, "Sun Titan"), 1);
}
#[test]
fn elspeth_and_her_emblem() {
    let mut t = table("zinnia");
    let e = t.enters(0, "Elspeth, Sun's Champion");
    t.act(e, 0, 0);
    assert_eq!((t.tokens(0, "Soldier"), t.at(e).charge), (3, 5));
    let i = t.0.idx(e).unwrap();
    (t.0.bf[i].used, t.0.bf[i].charge) = (0, 7);
    t.act(e, 2, 0);
    assert!(!t.there(e));
    let s = t.0.bf.iter().find(|m| m.p > 0).unwrap();
    assert!((s.p, s.t) == (3, 3) && s.kw & FLYING != 0);
}
#[test]
fn a_teller_of_fortunes() {
    let mut t = table("zinnia");
    let f = t.put(0, "Fortune Teller's Talent");
    t.lands(0, "Island", 9);
    t.lands(0, "Plains", 6);
    t.top("Cloudblazer");
    let top = |t: &B| t.0.actions(0, false).iter().any(|a| matches!(a, Action::Cast(From::Top, _)));
    assert!(!top(&t));
    t.act(f, 0, 0);
    assert!(!top(&t), "no spell yet this turn");
    t.cast("Selfless Spirit", 0);
    assert!(top(&t));
    let c = t.c("Cloudblazer");
    assert_eq!(t.0.spell_cost(0, c, From::Top, 0).mv(), 5);
    t.act(f, 1, 0);
    assert_eq!((t.0.spell_cost(0, c, From::Top, 0).mv(), t.0.spell_cost(0, c, From::Hand(0), 0).mv()), (3, 5));
    t.top("Island");
    assert!(t.0.pick_land(0) == Some(From::Top));
}
#[test]
fn a_helm_makes_another_every_turn() {
    let mut t = table("zinnia");
    let (h, j) = (t.put(0, "Helm of the Host"), t.put(0, "Jazal Goldmane"));
    let i = t.0.idx(h).unwrap();
    t.0.bf[i].attached = j;
    t.0.phase = Phase::Combat;
    let v = t.0.view(0);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    assert_eq!(t.n(0, "Jazal Goldmane"), 2, "not legendary: both stay");
    assert!(t.0.bf.last().unwrap().kw & HASTE != 0);
}
#[test]
fn creatures_that_were_not_cast() {
    let mut t = table("zinnia");
    let r = t.put(0, "Rapid Augmenter");
    t.enters(0, "Goblin 1/1");
    assert!(t.at(r).counters == 1 && t.at(r).kw & UNBLOCKABLE != 0 && t.0.bf.last().unwrap().kw & HASTE != 0);
    t.lands(0, "Plains", 2);
    t.cast("Selfless Spirit", 0);
    assert!(t.at(r).counters == 1 && t.0.bf.last().unwrap().kw & HASTE == 0, "cast, and with base power 2");
}
#[test]
fn a_treasurer_pays_twice() {
    let mut t = table("zinnia");
    t.put(0, "Rose Room Treasurer");
    let foe = t.put(1, "Selfless Spirit");
    t.enters(0, "Goblin 1/1");
    t.enters(0, "Goblin 1/1");
    assert_eq!(t.n(0, "Treasure"), 2);
    t.lands(0, "Mountain", 1);
    t.enters(0, "Goblin 1/1");
    assert_eq!(t.n(0, "Treasure") + t.there(foe) as usize, 2, "the third time {{X}}: it kills the Spirit for one mana");
}
#[test]
fn shield_broker() {
    let mut t = table("zinnia");
    let d = t.put(1, "Rampaging Baloths");
    t.enters(0, "Shield Broker");
    assert_eq!((t.at(d).ctrl, t.at(d).shields), (0, 1));
    let v = t.0.view(t.0.idx(d).unwrap());
    let i = t.0.idx(d).unwrap();
    t.0.dmg_perm(i, 9, &v);
    t.0.settle();
    assert_eq!((t.at(d).ctrl, t.at(d).dmg), (1, 0), "the counter took the damage, and it goes home");
}
#[test]
fn stolen_by_the_fae() {
    let mut t = table("zinnia");
    t.lands(0, "Island", 8);
    let d = t.put(1, "Rampaging Baloths");
    t.cast("Stolen by the Fae", 6);
    assert_eq!((t.there(d), t.tokens(0, "Faerie")), (false, 6));
    t.untap();
    t.put(1, "Rampaging Baloths");
    t.cast("Stolen by the Fae", 3);
    assert_eq!(t.tokens(0, "Faerie"), 6, "nothing with mana value 3");
}
#[test]
fn storm_of_souls() {
    let mut t = table("zinnia");
    t.lands(0, "Plains", 6);
    for n in ["Sun Titan", "Cloudblazer", "Sol Ring"] { t.grave(0, n) }
    t.cast("Storm of Souls", 0);
    let l: Vec<(i32, i32, bool)> = t.0.bf.iter().filter(|m| m.types & CREATURE != 0).map(|m| (m.p, m.t, m.kw & FLYING != 0)).collect();
    assert!(l.len() >= 2 && l.iter().all(|x| *x == (1, 1, true)), "{l:?}");
    assert!(t.0.pl[0].gone.contains(&t.c("Storm of Souls")));
}
#[test]
fn research_after_a_big_attack() {
    let mut t = table("zinnia");
    let a = [0; 3].map(|_| t.put(0, "Selfless Spirit"));
    t.hit(&a.map(|x| (x, 1)));
    let c = t.c("Rowdy Research");
    assert_eq!(t.0.spell_cost(0, c, From::Hand(0), 0).mv(), 4);
}

// ---- Ms. Bumbleflower
#[test]
fn bumbleflower_draws_at_the_second_spell() {
    let mut t = table("bumbleflower");
    t.put(0, "Ms. Bumbleflower");
    t.lands(0, "Forest", 6);
    let others = |t: &B| (1..4).map(|q| t.0.pl[q].hand.len()).sum::<usize>();
    t.cast("Farseek", 0);
    assert_eq!((t.cards(), others(&t)), (0, 1));
    assert_eq!(t.0.bf.iter().map(|m| m.counters).sum::<i32>(), 1);
    t.cast("Farseek", 0);
    assert_eq!((t.cards(), others(&t)), (2, 2));
    t.untap();
    t.cast("Farseek", 0);
    assert_eq!((t.cards(), others(&t)), (2, 3), "not the third time");
}
#[test]
fn an_apothecary_and_other_peoples_tokens() {
    let mut t = table("bumbleflower");
    t.enters(0, "Bloodroot Apothecary");
    assert_eq!(t.n(0, "Treasure"), 1);
    let q = (1..4).find(|&q| t.n(q, "Treasure") == 1).unwrap();
    let id = t.0.bf.iter().find(|m| m.ctrl == q && t.0.def(m.card).token).unwrap().id;
    t.sac(id);
    assert_eq!(t.0.pl[q as usize].poison, 2);
}
#[test]
fn ingredients() {
    let mut t = table("bumbleflower");
    let b = t.enters(0, "Communal Brewing");
    let n: i32 = 1 + (1..4).map(|q| t.0.pl[q].hand.len() as i32).sum::<i32>();
    assert_eq!(t.at(b).charge, n);
    t.lands(0, "Island", 3);
    t.cast("Chasm Skulker", 0);
    assert_eq!(t.0.bf.last().unwrap().counters, n);
    t.enters(0, "Chasm Skulker");
    assert_eq!(t.0.bf.last().unwrap().counters, 0, "not cast");
}
#[test]
fn an_elder_of_many_colours() {
    let mut t = table("bumbleflower");
    let e = t.put(0, "Faeburrow Elder");
    assert_eq!(t.pt(e), (2, 2));
    assert!(t.pays("{G}{W}") && !t.pays("{G}{G}") && !t.pays("{U}"));
    t.put(0, "Chasm Skulker");
    assert_eq!(t.pt(e), (3, 3));
    assert!(t.pays("{G}{W}{U}"));
}
#[test]
fn bigger_and_bigger_fish() {
    let mut t = table("bumbleflower");
    let f = t.put(0, "Fisher's Talent");
    let go = |t: &mut B| { t.top("Island"); let v = t.0.view(t.0.idx(f).unwrap()); let mut c = t.0.ctx(0, v); t.0.run(&db().cards[t.c("Fisher's Talent") as usize].r.trig[0].fx, &mut c); t.0.settle() };
    go(&mut t);
    assert_eq!((t.tokens(0, "Fish"), t.cards()), (1, 1));
    for (l, kind) in [(1, "Shark"), (2, "Octopus")] {
        let i = t.0.idx(f).unwrap();
        t.0.bf[i].level = l;
        go(&mut t);
        assert_eq!(t.tokens(0, kind), 1);
    }
    assert_eq!(t.tokens(0, "Fish"), 1);
}
#[test]
fn an_empty_hand_is_filled() {
    let mut t = table("bumbleflower");
    t.put(0, "Ghirapur Orrery");
    t.my_upkeep();
    assert!(t.cards() == 4 && t.0.pl[0].land_drops == 2);
    t.my_upkeep();
    assert_eq!(t.cards(), 5);
}
#[test]
fn a_gambit_sends_them_elsewhere() {
    let mut t = table("bumbleflower");
    t.lands(0, "Island", 4);
    let d = t.put(1, "Rampaging Baloths");
    t.hand("Illusionist's Gambit");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.0.active = 1;
    let life = t.0.pl[0].life;
    t.0.pl[0].life = 5;
    t.hit(&[(d, 0)]);
    assert_eq!((t.0.pl[0].life, t.cards()), (5, 0), "from {life}: it would have been the end");
    let hurt: i32 = [2, 3].iter().map(|&q| 40 - t.0.pl[q].life).sum();
    assert!(hurt >= 5, "another player was attacked");
}
#[test]
fn gifts_and_gerbils() {
    let mut t = table("bumbleflower");
    t.put(0, "Jolly Gerbils");
    t.lands(0, "Forest", 5);
    t.lands(0, "Island", 1);
    t.cast("Octomancer", 1);
    assert_eq!(t.cards(), 1);
    assert_eq!((1..4).map(|q| t.tokens(q, "Octopus")).sum::<usize>(), 1);
    // at every end step a copy of a token that came this turn
    t.enters(0, "Rabbit 1/1");
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    assert_eq!(t.tokens(0, "Octopus") + t.tokens(0, "Rabbit"), 2);
    let mut t = table("bumbleflower");
    t.put(0, "Jolly Gerbils");
    t.lands(0, "Forest", 2);
    t.grave(0, "Farseek");
    for n in ["Chasm Skulker", "Sol Ring"] { t.grave(0, n) }
    t.cast("Peerless Recycling", 1);
    assert_eq!(t.cards(), 3, "two cards back and one from the Gerbils");
}
#[test]
fn a_long_river_counters_more_with_a_gift() {
    let r = &db().cards[db().index["Long River's Pull"] as usize].r;
    let t = table("bumbleflower");
    let (beast, other) = (t.0.card_view(t.c("Rampaging Baloths"), 1), t.0.card_view(t.c("Sol Ring"), 1));
    assert!(r.gift_counter && r.spell.iter().filter(|f| matches!(f, Fx::Counter { .. })).count() == 2);
    let fits = |v: &View| r.spell.iter().filter(|f| matches!(f, Fx::Counter { f, .. } if t.0.fits(f, v, 0, 0))).count();
    assert_eq!((fits(&beast), fits(&other)), (2, 1));
    // the pilot answers a big spell that is no creature, and somebody gets a card for it
    let mut t = table("bumbleflower");
    t.lands(0, "Island", 2);
    t.hand("Long River's Pull");
    t.lands(1, "Mountain", 6);
    let c = t.c("Warstorm Surge");
    t.0.pl[1].hand.push(c);
    t.0.active = 1;
    t.logs();
    // (as if the game hung on it)
    t.0.in_combo = true;
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert_eq!((t.n(1, "Warstorm Surge"), t.said("a gift for"), t.cards()), (0, 1, 0));
}
#[test]
fn a_diplomat_draws() {
    let mut t = table("bumbleflower");
    t.put(0, "Mangara, the Diplomat");
    let v = [0; 3].map(|_| t.put(1, "Goblin 1/1"));
    t.0.active = 1;
    t.hit(&[(v[0], 2), (v[1], 2), (v[2], 0)]);
    assert_eq!(t.cards(), 0);
    let v = [0; 2].map(|_| t.put(1, "Goblin 1/1"));
    t.hit(&[(v[0], 0), (v[1], 0)]);
    assert_eq!(t.cards(), 1);
}
#[test]
fn an_impetus_for_the_whole_attack() {
    let mut t = table("bumbleflower");
    let v = [0; 3].map(|_| t.put(1, "Goblin 1/1"));
    t.0.aura_on("Martial Impetus", v[0]);
    t.0.active = 1;
    t.0.bf.retain(|m| m.ctrl < 2);
    let life = [0, 2].map(|q| t.0.pl[q].life);
    t.hit(&[(v[0], 2), (v[1], 2), (v[2], 0)]);
    assert_eq!([0, 2].map(|q| t.0.pl[q].life), [life[0] - 1, life[1] - 4], "2 and 2 for the opponent, 1 for the Aura's controller");
}
#[test]
fn foxglove_catches_up() {
    let mut t = table("bumbleflower");
    let f = t.put(0, "Mr. Foxglove");
    let c = t.c("Mountain");
    t.0.pl[1].hand = vec![c; 4];
    t.hand("Farseek");
    t.hit(&[(f, 1)]);
    assert_eq!(t.cards(), 4);
    t.untap();
    t.0.pl[0].hand.clear();
    t.0.pl[1].hand.clear();
    t.hand("Sunscorch Regent");
    t.hit(&[(f, 1)]);
    assert_eq!(t.n(0, "Sunscorch Regent"), 1, "no card drawn");
}
#[test]
fn a_promise_binds_what_is_kept() {
    let mut t = table("bumbleflower");
    t.lands(0, "Plains", 5);
    let (d, g) = (t.put(1, "Rampaging Baloths"), t.put(1, "Goblin 1/1"));
    let own = t.put(0, "Sunscorch Regent");
    t.cast("Promise of Loyalty", 0);
    assert!(t.there(d) && !t.there(g) && t.there(own));
    assert!(!t.0.may_attack(t.at(d), 0) && t.0.may_attack(t.at(d), 2) && t.0.may_attack(t.at(own), 1));
}
#[test]
fn a_parley() {
    let mut t = table("bumbleflower");
    let s = t.put(0, "Selvala, Explorer Returned");
    let l = t.c("Mountain");
    for q in 1..4 { t.0.pl[q].library.push(l) }
    t.top("Farseek");
    let life = t.0.pl[0].life;
    t.act(s, 0, 0);
    assert_eq!((t.0.pl[0].pool[4], t.0.pl[0].life - life), (1, 1));
    assert!((0..4).all(|q| t.0.pl[q].hand.len() == 1) && t.0.pl[0].hand[0] == t.c("Farseek"));
}
#[test]
fn growth_counters_win_at_twenty() {
    let mut t = table("bumbleflower");
    let (a, b) = (t.put(0, "Simic Ascendancy"), t.put(0, "Chasm Skulker"));
    let i = t.0.idx(b).unwrap();
    t.0.add_counters(i, 5);
    t.0.settle();
    assert_eq!(t.at(a).charge, 5);
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].charge = 20;
    t.my_upkeep();
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn tamiyo() {
    let mut t = table("bumbleflower");
    let s = t.put(0, "Sunscorch Regent");
    t.0.bf.retain(|m| m.ctrl == 0);
    let y = t.enters(0, "Tamiyo, Field Researcher");
    t.act(y, 0, 0);
    assert_eq!(t.at(s).prized, 1);
    t.hit(&[(s, 1)]);
    assert_eq!(t.cards(), 1);
    t.my_upkeep();
    assert_eq!(t.at(s).prized, 0);
    let i = t.0.idx(y).unwrap();
    (t.0.bf[i].charge, t.0.bf[i].used, t.0.phase) = (7, 0, Phase::Main1);
    t.act(y, 2, 0);
    let c = t.c("Sunscorch Regent");
    assert_eq!((t.0.spell_cost(0, c, From::Hand(0), 0).mv(), t.0.spell_cost(0, c, From::Exile(0), 0).mv()), (0, 5));
}
#[test]
fn tempting_offers() {
    let mut t = table("bumbleflower");
    t.lands(0, "Plains", 3);
    t.cast("Tempt with Bunnies", 0);
    let takers = (1..4).filter(|&q| t.tokens(q, "Rabbit") == 1).count();
    assert_eq!((t.tokens(0, "Rabbit"), t.cards()), (1 + takers, 1 + takers));
}
#[test]
fn a_truce_ends_with_an_attack() {
    let mut t = table("bumbleflower");
    let e = t.enters(0, "Tenuous Truce");
    let q = t.at(e).mark.unwrap();
    let was = (t.cards(), t.0.pl[q as usize].hand.len());
    t.0.active = q;
    let v = t.0.view(0);
    t.0.emit(Ev::AnyEnd, v, q);
    t.0.settle();
    assert_eq!((t.cards(), t.0.pl[q as usize].hand.len()), (was.0 + 1, was.1 + 1));
    let g = t.put(q, "Goblin 1/1");
    let other = (1..4).find(|&o| o != q).unwrap();
    t.hit(&[(g, other)]);
    assert!(t.there(e));
    t.untap();
    t.hit(&[(g, 0)]);
    assert!(!t.there(e));
}
#[test]
fn twenty_toes_and_thirteen_cards() {
    let mut t = table("bumbleflower");
    let toad = t.put(0, "Twenty-Toed Toad");
    let c = t.c("Forest");
    t.0.pl[0].hand = vec![c; 15];
    t.0.rest_of_turn();
    assert_eq!(t.cards(), 15, "twenty is its limit");
    t.0.pl[0].hand = vec![c; 20];
    t.0.active = 0;
    t.untap();
    t.hit(&[(toad, 1)]);
    assert!(t.0.over);
    let mut t = table("bumbleflower");
    t.put(0, "Triskaidekaphile");
    let c = t.c("Forest");
    t.0.pl[0].hand = vec![c; 13];
    t.my_upkeep();
    assert!(t.0.over);
}
#[test]
fn a_class_for_wizards() {
    let mut t = table("bumbleflower");
    let w = t.put(0, "Wizard Class");
    let s = t.put(0, "Sunscorch Regent");
    t.lands(0, "Island", 8);
    t.act(w, 0, 0);
    assert_eq!((t.cards(), t.at(s).counters), (2, 0));
    t.act(w, 1, 0);
    t.0.draw(0, 1);
    t.0.settle();
    assert_eq!(t.at(s).counters, 1);
}

// ---- Hazel
#[test]
fn hazel_taps_and_copies() {
    let mut t = table("hazel");
    let h = t.put(0, "Hazel of the Rootbloom");
    for _ in 0..3 { t.put(0, "Food"); }
    t.act(h, 0, 0);
    assert_eq!((t.0.pl[0].pool.iter().sum::<i32>(), t.0.pl[0].life), (3, 38));
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    assert_eq!(t.n(0, "Food"), 4);
    let mut t = table("hazel");
    t.put(0, "Hazel of the Rootbloom");
    t.put(0, "Squirrel 1/1");
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    assert_eq!(t.tokens(0, "Squirrel"), 3, "two copies of a Squirrel");
}
#[test]
fn tokens_that_bring_tokens() {
    let mut t = table("hazel");
    t.put(0, "Academy Manufactor");
    t.enters(0, "Food");
    assert_eq!(["Food", "Clue", "Treasure"].map(|n| t.n(0, n)), [1, 1, 1]);
    t.put(0, "Chatterfang, Squirrel General");
    t.enters(0, "Treasure");
    assert_eq!((["Food", "Clue", "Treasure"].map(|n| t.n(0, n)), t.tokens(0, "Squirrel")), ([2, 2, 2], 3));
    t.enters(0, "Squirrel 1/1");
    assert_eq!(t.tokens(0, "Squirrel"), 5);
    t.enters(1, "Squirrel 1/1");
    assert_eq!(t.tokens(1, "Squirrel"), 1);
    t.enters(0, "Woe Strider");
    assert_eq!((t.n(0, "Woe Strider"), t.tokens(0, "Goat"), t.tokens(0, "Squirrel")), (1, 1, 6), "its Goat");
}
#[test]
fn a_general_spends_his_squirrels() {
    let mut t = table("hazel");
    let g = t.put(0, "Chatterfang, Squirrel General");
    for _ in 0..6 { let c = t.c("Squirrel 1/1"); t.0.enter(c, 0, 0, 0, false, false, None); }
    t.0.drop_triggers();
    t.0.refresh();
    let n = t.tokens(0, "Squirrel");
    t.lands(0, "Swamp", 1);
    let d = t.put(1, "Rampaging Baloths");
    t.act(g, 0, 6);
    assert!(!t.there(d) && t.there(g));
    assert_eq!(t.tokens(0, "Squirrel"), n - 6);
}
#[test]
fn what_is_milled_and_eaten() {
    let mut t = table("hazel");
    t.lands(0, "Forest", 2);
    t.0.pl[0].library = vec![t.c("Forest"); 30];
    for n in ["Forest", "Forest", "Squirrel Sovereign", "Second Harvest"] { t.top(n) }
    t.cast("Cache Grab", 0);
    assert_eq!((t.cards(), t.n(0, "Food")), (1, 1), "a Squirrel card came to hand");
    let mut t = table("hazel");
    t.lands(0, "Forest", 2);
    t.0.pl[0].library = vec![t.c("Forest"); 30];
    t.cast("Cache Grab", 0);
    assert_eq!((t.cards(), t.n(0, "Food")), (1, 0));
}
#[test]
fn garruk_and_his_wolves() {
    let mut t = table("hazel");
    let g = t.enters(0, "Garruk, Cursed Huntsman");
    t.act(g, 0, 0);
    let w = t.0.bf.iter().find(|m| m.types & CREATURE != 0).unwrap().id;
    t.kill(w);
    assert_eq!((t.at(g).charge, t.tokens(0, "Wolf")), (6, 1));
    let i = t.0.idx(g).unwrap();
    t.0.bf[i].used = 0;
    t.act(g, 2, 0);
    let w = t.0.bf.iter().find(|m| m.types & CREATURE != 0).unwrap();
    assert!((w.p, w.t) == (5, 5) && w.kw & TRAMPLE != 0);
}
#[test]
fn a_gourmand_and_the_first_life() {
    let mut t = table("hazel");
    let g = t.put(0, "Gourmand's Talent");
    let ring = t.put(0, "Sol Ring");
    t.lands(0, "Forest", 3);
    assert!(t.at(ring).subs & db().sub_bit("Food") != 0);
    let eat = Action::Ability(ring, LENT, 0);
    assert!(t.0.legal(0, eat));
    t.0.gain(0, 1);
    t.0.settle();
    assert_eq!(t.tokens(0, "Raccoon"), 0);
    t.0.pl[0].gained = 0;
    let i = t.0.idx(g).unwrap();
    t.0.bf[i].level = 1;
    t.0.act(0, eat);
    assert_eq!((t.there(ring), t.tokens(0, "Raccoon")), (false, 1));
    t.0.gain(0, 1);
    t.0.settle();
    assert_eq!(t.tokens(0, "Raccoon"), 1, "only the first time each turn");
    t.turn_of(1);
    let ring = t.put(0, "Sol Ring");
    assert!(t.at(ring).subs & db().sub_bit("Food") == 0);
}
#[test]
fn foods_with_other_cards_abilities() {
    let mut t = table("hazel");
    t.grave(1, "Ravenous Squirrel");
    let b = t.enters(0, "Hazel's Brewmaster");
    assert_eq!((t.at(b).kept.len(), t.n(0, "Food"), t.0.pl[1].gy.len()), (1, 1, 0));
    let food = t.0.bf.iter().find(|m| t.0.def(m.card).name == "Food").unwrap().id;
    t.lands(0, "Forest", 2);
    t.lands(0, "Swamp", 1);
    // {1}{B}{G}, sacrifice an artifact or creature (the Food itself): 1 life and a card
    let k = (LENT..LENT + 4).find(|&k| t.0.act_at(t.0.idx(food).unwrap(), k).is_some_and(|a| a.sac)).unwrap();
    let life = t.0.pl[0].life;
    t.act(food, k, 0);
    assert_eq!((t.there(food), t.cards(), t.0.pl[0].life), (false, 1, life + 1));
}
#[test]
fn a_treasure_pays_for_its_own_ability() {
    let mut t = table("hazel");
    t.grave(1, "Chatterfang, Squirrel General");
    t.enters(0, "Gourmand's Talent");
    t.enters(0, "Hazel's Brewmaster");
    let gold = t.put(0, "Treasure");
    // {B}, sacrifice X Squirrels: Gourmand's Talent makes the Treasure a Food, and the Foods have what the Brewmaster exiled
    let k = (LENT..LENT + 4).find(|&k| t.0.act_at(t.0.idx(gold).unwrap(), k).is_some_and(|a| !a.sac)).unwrap();
    t.act(gold, k, 0);
    assert!(!t.there(gold));
}
#[test]
fn a_glutton_goes_on() {
    let mut t = table("hazel");
    for _ in 0..7 { t.grave(0, "Forest") }
    t.enters(0, "Insatiable Frugivore");
    assert_eq!((t.n(0, "Food"), t.0.pl[0].gy.len()), (3, 1));
    let f = t.0.bf[0].id;
    t.lands(0, "Swamp", 4);
    t.act(f, 0, 3);
    assert!(t.pt(f) == (5, 4) && t.at(f).kw & MENACE != 0 && t.n(0, "Food") == 0);
}
#[test]
fn everything_of_that_name() {
    let mut t = table("hazel");
    t.lands(0, "Swamp", 1);
    t.lands(0, "Forest", 2);
    for _ in 0..5 { t.put(1, "Squirrel 1/1"); }
    t.put(2, "Squirrel 1/1");
    let own = t.put(0, "Squirrel Sovereign");
    t.cast("Maelstrom Pulse", 0);
    assert_eq!(t.tokens(1, "Squirrel") + t.tokens(2, "Squirrel"), 0);
    assert!(t.there(own));
}
#[test]
fn every_creature_type() {
    let mut t = table("hazel");
    let c = t.put(0, "Chittering Witch");
    t.put(0, "Maskwood Nexus");
    let sq = db().sub_bit("Squirrel");
    assert!(t.at(c).subs & sq != 0 && t.at(c).subs & db().sub_bit("Food") == 0);
    assert!(t.0.card_view(t.c("Chittering Witch"), 0).subs & sq != 0 && t.0.card_view(t.c("Chittering Witch"), 1).subs & sq == 0);
}
#[test]
fn three_modes_and_two_halves() {
    let mut t = table("hazel");
    t.lands(0, "Forest", 4);
    let w = t.put(0, "Squirrel 1/1");
    t.cast("Rootcast Apprenticeship", 0);
    let (n, k) = (t.tokens(0, "Squirrel") as i32, t.0.bf.iter().map(|m| m.counters).sum::<i32>());
    assert!(t.there(w) && n - 1 + k / 2 == 3, "{n} Squirrels, {k} counters");
    let mut t = table("hazel");
    t.lands(0, "Swamp", 3);
    let c = t.put(0, "End-Raze Forerunners");
    t.cast("Saw in Half", 0);
    assert!(!t.there(c));
    let l: Vec<(i32, i32)> = t.0.bf.iter().filter(|m| m.copy).map(|m| (m.p, m.t)).collect();
    assert!(l.len() == 2 && l.iter().all(|x| x.0 >= 4 && x.0 <= 6), "half of 7, rounded up (and +2 from the other): {l:?}");
}
/// A commander dies too before it goes to the command zone, and whoever controls it then gets the halves; what is exiled instead of dying leaves none.
#[test]
fn half_a_commander() {
    let db: &'static Db = Box::leak(Box::new(Db::load(".", &["hazel", "alexios", "lightpaws"].map(String::from)).unwrap()));
    for exiled in [false, true] {
        let mut t = B(Game::new(db, &SET, &[0, 1, 2, 2], 7));
        (t.0.turn, t.0.pl[1].cmd_zone) = (5, false);
        t.0.pl[0].hand.clear();
        t.lands(0, "Swamp", 3);
        let id = t.put(1, "Alexios, Deimos of Kosmos");
        if exiled { t.put(3, "Rest in Peace"); }
        let i = t.0.idx(id).unwrap();
        t.0.claim(i, 0, true);
        t.logs();
        t.cast("Saw in Half", 0);
        t.0.settle();
        assert!(!t.there(id) && t.0.pl[1].cmd_zone, "{:#?}", t.0.log);
        // (two of them, the legend rule leaves one)
        let l: Vec<(u8, i32, i32)> = t.0.bf.iter().filter(|m| m.copy).map(|m| (m.ctrl, m.p, m.t)).collect();
        assert_eq!(l, vec![(0, 2, 2); !exiled as usize], "{:#?}", t.0.log);
    }
}
#[test]
fn a_spider_that_eats() {
    let mut t = table("hazel");
    let d = t.put(1, "Rampaging Baloths");
    t.put(0, "Squirrel 1/1");
    let s = t.enters(0, "Skyfisher Spider");
    assert_eq!((t.there(d), t.tokens(0, "Squirrel")), (false, 0));
    t.grave(0, "Woe Strider");
    let life = t.0.pl[0].life;
    t.kill(s);
    assert_eq!((t.0.pl[0].life - life, t.0.pl[0].gy.clone()), (2, vec![t.c("Woe Strider")]));
}
#[test]
fn an_escape() {
    let mut t = table("hazel");
    t.lands(0, "Swamp", 5);
    t.grave(0, "Woe Strider");
    for _ in 0..3 { t.grave(0, "Forest") }
    let a = Action::Cast(From::Gy(0), 0);
    assert!(!t.0.legal(0, a), "three others aren't enough");
    t.grave(0, "Forest");
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    let w = t.0.bf.iter().find(|m| m.card == t.c("Woe Strider")).unwrap();
    assert_eq!(((w.p, w.t), t.0.pl[0].gy.len(), t.tokens(0, "Goat")), ((5, 4), 0, 1));
    let mut t = table("hazel");
    t.lands(0, "Swamp", 3);
    t.cast("Woe Strider", 0);
    assert_eq!(t.0.bf.iter().find(|m| m.card == t.c("Woe Strider")).unwrap().counters, 0);
}
#[test]
fn myriad_twice() {
    let mut t = table("hazel");
    let s = t.put(0, "Scurry of Squirrels");
    t.0.bf.retain(|m| m.ctrl == 0);
    let life: Vec<i32> = t.0.pl.iter().map(|q| q.life).collect();
    t.hit(&[(s, 1)]);
    assert!(t.0.pl[2].life <= life[2] - 4 && t.0.pl[3].life <= life[3] - 4, "two copies each");
    assert_eq!(t.n(0, "Scurry of Squirrels"), 1);
}

/// Whole games of the four with each other: no crash.
#[test]
fn games_of_the_four() {
    for seed in 0..10 {
        let mut g = Game::new(db(), &SET, &[0, 1, 2, 3], seed);
        g.mulligans();
        g.play();
        assert!(g.over || g.turn >= 200, "seed {seed}");
    }
}
