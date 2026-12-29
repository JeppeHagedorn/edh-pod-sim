//! Converted cards (src/sets.rs, src/blocks.rs) beside the rules of cards mapped by hand (src/staples.rs): each side came without knowing the other.
use super::blocks::{B, SET};
use crate::db::*;
use crate::game::*;
use std::sync::OnceLock;

/// All four play the same deck (Zombies), empty hands, the lands of `lands` for each of them.
fn at(lands: &[(&str, usize)]) -> B {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &[], vec![("both".into(), include_str!("both_sides.json").into())]).unwrap());
    let mut g = Game::new(db, &SET, &[0; 4], 7);
    (g.turn, g.pl[0].land_drops) = (5, 1);
    for q in &mut g.pl { q.hand.clear() }
    let mut t = B(g);
    let c = t.c("Forest");
    for q in &mut t.0.pl { q.library = vec![c; 30] }
    for (l, n) in lands { for q in 0..4 { t.lands(q, l, *n) } }
    t.0.log = Some(vec![]);
    t
}
fn hands(t: &B) -> [usize; 4] { [0, 1, 2, 3].map(|q| t.0.pl[q].hand.len()) }
fn lives(t: &B) -> [i32; 4] { [0, 1, 2, 3].map(|q| t.0.pl[q].life) }

/// Doubling Season: a number of tokens that is counted, a token that is marked for its counters, counters without a name.
#[test]
fn doubling_season() {
    let mut t = at(&[("Swamp", 3), ("Forest", 3), ("Island", 3)]);
    t.put(0, "Doubling Season");
    for _ in 0..3 { t.grave(0, "Craw Wurm") }
    t.cast("Ghoulcaller's Harvest", 0);
    assert_eq!(t.tokens(0, "Zombie"), 4, "two, for half of three rounded up, and twice that: {:?}", t.0.log);
    let crypt = t.put(0, "Crowded Crypt");
    let a = t.put(0, "Craw Wurm");
    t.kill(a);
    assert_eq!(t.at(crypt).charge, 2);
    for m in &mut t.0.bf { m.tapped = false }
    t.cast("Body of Research", 0);
    assert_eq!(t.tokens(0, "Fractal"), 2);
    let n = t.0.pl[0].library.len() as i32;
    assert!(t.0.bf.iter().filter(|m| t.0.def(m.card).kinds.iter().any(|k| k == "Fractal")).all(|m| m.p == 2 * n), "each of them gets the counters, twice as many: {:?}", t.0.log);
}
/// Roaming Throne names the deck's type: a converted Zombie's trigger comes twice, that of an Elf doesn't.
#[test]
fn roaming_throne() {
    let mut t = at(&[]);
    t.put(0, "Roaming Throne");
    t.enters(0, "Falcon Abomination");
    assert_eq!(t.tokens(0, "Zombie"), 2);
    t.enters(1, "Falcon Abomination");
    assert_eq!(t.tokens(1, "Zombie"), 1, "another player's");
    let k = t.put(0, "Kinsbaile Borderguard");
    let i = t.0.idx(k).unwrap();
    t.0.bf[i].counters = 1;
    t.kill(k);
    assert_eq!(t.tokens(0, "Kithkin"), 1, "no Zombie");
}
/// Teysa: what dies makes triggers come once more, those of a card that counts its own counters and those "only once each turn" too.
#[test]
fn teysa() {
    let mut t = at(&[]);
    t.put(0, "Teysa Karlov");
    let k = t.put(0, "Kinsbaile Borderguard");
    let i = t.0.idx(k).unwrap();
    t.0.bf[i].counters = 2;
    t.0.refresh();
    t.kill(k);
    assert_eq!(t.tokens(0, "Kithkin"), 4);
    assert!(t.0.bf.iter().filter(|m| m.ctrl == 0 && t.0.def(m.card).token).all(|m| m.kw & VIGILANCE != 0 && m.kw & LIFELINK != 0));
    t.put(0, "Ghoulish Procession");
    for _ in 0..2 { let a = t.put(1, "Craw Wurm"); t.kill(a); }
    assert_eq!(t.tokens(0, "Zombie"), 2, "once each turn, and that once more: {:?}", t.0.log);
}
/// Drannith Magistrate: spells from the hand only, for his opponents. Lands are played, not cast.
#[test]
fn drannith_magistrate() {
    for whose in [1, 0] {
        let mut t = at(&[("Swamp", 3), ("Forest", 3), ("Island", 3)]);
        t.put(whose, "Drannith Magistrate");
        t.grave(0, "Ghoulcaller's Harvest"); t.grave(0, "Craw Wurm");
        t.put(0, "Magus of the Future");
        t.top("Llanowar Elves");
        let casts = |t: &B| t.0.actions_of(0, false, true).iter().filter_map(|a| a.cast()).map(|x| x.0).collect::<Vec<_>>();
        let c = casts(&t);
        assert_eq!((c.iter().any(|f| matches!(f, From::Gy(_))), c.contains(&From::Top)), (whose == 0, whose == 0), "{c:?}");
        t.top("Forest");
        assert!(t.0.legal(0, Action::Land(From::Top)), "a land from the top is played");
    }
}
/// Opposition Agent takes what is found: nothing enters, so nothing becomes a creature; and the search was one.
#[test]
fn opposition_agent() {
    let mut t = at(&[("Forest", 4)]);
    t.put(1, "Opposition Agent");
    let wan = t.put(2, "Wan Shi Tong, Librarian");
    let (n, two) = (t.n(0, "Forest"), t.0.pl[2].hand.len());
    t.cast("Rampaging Growth", 0);
    assert_eq!((t.n(0, "Forest"), t.0.pl[1].exile.len()), (n, 1), "{:?}", t.0.log);
    assert!(!t.0.bf.iter().any(|m| m.types & LAND != 0 && m.types & CREATURE != 0));
    assert_eq!((t.at(wan).counters, t.0.pl[2].hand.len()), (1, two + 1));
}
/// Urborg makes every land a Swamp for those that count them.
#[test]
fn urborg() {
    let mut t = at(&[("Forest", 2), ("Swamp", 1)]);
    let judge = t.put(0, "Stern Judge");
    t.act(judge, 0, 0);
    assert_eq!(lives(&t), [39; 4]);
    t.put(1, "Urborg, Tomb of Yawgmoth");
    let i = t.0.idx(judge).unwrap();
    t.0.bf[i].tapped = false;
    t.act(judge, 0, 0);
    assert_eq!(lives(&t), [36, 35, 36, 36], "{:?}", t.0.log);
    let s = t.put(0, "Swampbenders");
    assert_eq!(t.pt(s), (13, 13), "everybody's lands");
}
/// ... whichever of them was there first, for conditions and in the graveyard too, and no longer once it is gone.
#[test]
fn urborg_and_what_is_as_big_as_there_are_swamps() {
    for first in [true, false] {
        let mut t = at(&[("Forest", 3), ("Swamp", 1)]);
        let old = if first { t.put(1, "Urborg, Tomb of Yawgmoth") } else { 0 };
        let (mare, troll) = (t.put(0, "Nightmare"), t.put(0, "Sedge Troll"));
        let u = if first { old } else { assert_eq!(t.pt(mare), (1, 1)); t.put(1, "Urborg, Tomb of Yawgmoth") };
        assert_eq!((t.pt(mare), t.pt(troll)), ((4, 4), (3, 3)));
        t.put(0, "Forest");
        assert_eq!(t.pt(mare), (5, 5));
        for m in &mut t.0.bf { if m.ctrl == 0 && t.0.db.cards[m.card as usize].name == "Swamp" { m.ctrl = 1 } }
        t.0.refresh();
        assert_eq!((t.pt(mare), t.pt(troll)), ((4, 4), (3, 3)));
        let i = t.0.idx(u).unwrap();
        t.0.leave(i, How::Destroy);
        t.0.refresh();
        assert_eq!((t.0.bf.iter().find(|m| m.id == mare).map(|m| m.p), t.pt(troll)), (Some(0), (2, 2)), "none of them is a Swamp any more");
    }
}
/// The half that is cast from the graveyard has colours of its own: what makes green spells cheaper does nothing for a blue one.
#[test]
fn the_other_half_has_its_own_colour() {
    for (lands, can) in [(2, false), (3, true)] {
        let mut t = at(&[("Island", 3), ("Forest", lands)]);
        t.put(0, "The Earth Crystal");
        t.grave(0, "Spring");
        assert_eq!(t.0.legal(0, Action::Cast(From::Gy(0), 0)), can);
        if can { t.0.act(0, Action::Cast(From::Gy(0), 0)); assert_eq!(t.cards(), 2) }
    }
}
/// Everybody draws in somebody's upkeep: none of these cards is the first one of a draw step.
fn awakening(with: &[(u8, &str)], lands: &[(&str, usize)]) -> B {
    let mut t = at(lands);
    for (q, n) in with { t.put(*q, n); }
    t.put(0, "Kumena's Awakening");
    t.my_upkeep();
    t
}
#[test]
fn orcish_bowmasters() {
    let t = awakening(&[(0, "Orcish Bowmasters")], &[]);
    let army = t.0.bf.iter().find(|m| m.ctrl == 0 && t.0.def(m.card).token).expect("an Army");
    assert_eq!((army.p, lives(&t)[1..].iter().sum::<i32>()), (3, 117), "one for each opponent's card: {:?}", t.0.log);
    let t = awakening(&[(1, "Orcish Bowmasters")], &[]);
    // (two other players' cards and player 0's; his next one, in the draw step, is the first there)
    assert_eq!(t.0.bf.iter().find(|m| m.ctrl == 1 && t.0.def(m.card).token).map(|m| m.p), Some(3), "{:?}", t.0.log);
}
#[test]
fn narset() {
    // the card of the upkeep is the one that player 0 may draw this turn; of a big draw one card comes, and one is discarded for it
    let t = awakening(&[(1, "Narset, Parter of Veils")], &[]);
    assert_eq!(hands(&t), [1; 4], "{:?}", t.0.log);
    for (whose, drawn) in [(1, 1), (0, 3)] {
        let mut t = at(&[("Swamp", 2), ("Island", 2)]);
        t.put(whose, "Narset, Parter of Veils");
        t.hand("Ancient Excavation");
        for _ in 0..3 { t.hand("Craw Wurm") }
        t.cast("Ancient Excavation", 0);
        assert_eq!((t.cards(), t.0.pl[0].library.len(), t.0.pl[0].gy.len()), (3, 30 - drawn, 1 + drawn), "{:?}", t.0.log);
    }
}
#[test]
fn smothering_tithe() {
    let t = awakening(&[(0, "Smothering Tithe")], &[]);
    assert_eq!(t.n(0, "Treasure"), 3, "{:?}", t.0.log);
    let t = awakening(&[(0, "Smothering Tithe"), (0, "Doubling Season")], &[]);
    assert_eq!(t.n(0, "Treasure"), 6);
    // his own cards cost him nothing; what Narset forbids isn't drawn
    let mut t = at(&[("Swamp", 2), ("Island", 2)]);
    t.put(1, "Smothering Tithe"); t.put(1, "Narset, Parter of Veils");
    for q in [1, 2] { t.put(q, "Kumena's Awakening"); }
    for m in &mut t.0.bf { m.tapped = m.ctrl == 0 }
    t.hand("Craw Wurm");
    t.0.active = 1;
    t.0.begin_turn();
    assert_eq!(t.0.pl[0].hand.len(), 2);
    t.0.active = 2;
    t.0.begin_turn();
    assert_eq!(t.0.pl[2].hand.len(), 2, "one card in each of two turns");
}
/// A swarm that copies itself stops; a single copy on a huge board still comes (Satya's, after an endless combo).
#[test]
fn copies_on_a_huge_board() {
    let mut t = at(&[]);
    for _ in 0..160 { t.put(0, "Llanowar Elves"); }
    let w = t.put(0, "Craw Wurm");
    t.0.copy_token(w, 0, 1, false, None, None);
    assert_eq!(t.n(0, "Craw Wurm"), 2);
    t.0.copy_token(w, 0, 50, false, None, None);
    assert_eq!(t.n(0, "Craw Wurm"), 20);
}
