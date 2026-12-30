//! What moves cards, counters and prices (src/moves.rs, src/tally.rs) beside cards mapped by hand (src/staples.rs) and beside the rule for removal: converted
//! cards and hand-made ones in one deck, src/tests/steps.json.
use super::blocks::{B, SET};
use crate::db::*;
use crate::game::*;
use std::sync::OnceLock;

/// All four play the same deck, empty hands, 30 Forests in each library, the lands of `lands` for player 0.
fn at(lands: &[(&str, usize)]) -> B {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &[], vec![("steps".into(), include_str!("steps.json").into())]).unwrap());
    let mut g = Game::new(db, &SET, &[0; 4], 7);
    (g.turn, g.pl[0].land_drops) = (5, 1);
    for q in &mut g.pl { q.hand.clear(); q.cmd_zone = false }
    let mut t = B(g);
    let c = t.c("Forest");
    for q in &mut t.0.pl { q.library = vec![c; 30] }
    for (l, n) in lands { t.lands(0, l, *n) }
    t.0.log = Some(vec![]);
    t
}
const ALEXIOS: &str = "Alexios, Deimos of Kosmos";
/// Player 1's Alexios, with n more +1/+1 counters, at the start of player 0's turn.
fn visited(lands: &[(&str, usize)], n: i32) -> (B, u32) {
    let mut t = at(lands);
    let id = t.put(1, ALEXIOS);
    let i = t.0.idx(id).unwrap();
    t.0.bf[i].counters += n;
    t.my_upkeep();
    t.0.pl[0].hand.clear();
    let i = t.0.idx(id).unwrap();
    assert_eq!((t.0.bf[i].ctrl, t.0.side(i)), (0, 1));
    (t, id)
}
fn turn(t: &mut B) { t.0.phase = Phase::Main1; t.0.main_phase(); t.0.finish_turn() }
fn life(t: &B, q: usize) -> i32 { t.0.pl[q].life }
fn kind(t: &B, id: u32, k: &str) -> i32 { t.0.kind_on(t.at(id), Counted::of(k)) }
fn mark(t: &mut B, id: u32, k: &str, n: i32) { let i = t.0.idx(id).unwrap(); t.0.put_kind(i, Counted::of(k), n, 0) }

// ---- the rule for removal
/// He fights for whoever has him before he is removed, whatever the price or the wording.
#[test]
fn he_fights_before_he_goes() {
    for (card, lands) in [("Oblation", ("Plains", 3)), ("Eaten Alive", ("Swamp", 5)), ("Abzan Charm", ("Plains", 1)), ("Vraska's Contempt", ("Swamp", 4))] {
        let (mut t, id) = visited(&[lands], 0);
        if card == "Abzan Charm" { t.lands(0, "Swamp", 1); t.lands(0, "Forest", 1) }
        t.hand(card);
        turn(&mut t);
        assert!(!t.there(id), "{card}: {:#?}", t.0.log);
        assert_eq!((life(&t, 1) >= 40, life(&t, 2) + life(&t, 3)), (true, 75), "{card}: {:#?}", t.0.log);
    }
}
/// With nothing but their own there these stay in hand (a price or a condition around the effect changes nothing).
#[test]
fn their_own_is_spared() {
    for (card, lands) in [("Oblation", ("Plains", 3)), ("Heartless Act", ("Swamp", 2)), ("Eaten Alive", ("Swamp", 5)), ("Besmirch", ("Mountain", 3)), ("Threaten", ("Mountain", 3))] {
        let mut t = at(&[lands]);
        let own = t.put(0, "Craw Wurm");
        t.hand(card);
        turn(&mut t);
        assert!(t.there(own) && t.cards() == 1, "{card}: {:#?}", t.0.log);
    }
}
/// Everybody keeps one creature: not the borrowed one, if there is another.
#[test]
fn kept_is_ones_own() {
    let (mut t, id) = visited(&[("Plains", 4)], 5);
    let elf = t.put(0, "Llanowar Elves");
    t.0.phase = Phase::Main2;
    t.cast("Divine Reckoning", 0);
    assert!(!t.there(id) && t.there(elf), "{:#?}", t.0.log);
}
/// A price that takes counters takes his, once he has fought with them.
#[test]
fn his_counters_pay() {
    let (mut t, id) = visited(&[("Plains", 3)], 2);
    let own = t.put(0, "Hopeful Initiate");
    let i = t.0.idx(own).unwrap();
    t.0.bf[i].counters = 2;
    t.put(2, "Sol Ring");
    let had = t.at(id).counters;
    t.0.phase = Phase::Main2;
    t.act(own, 0, 0);
    assert_eq!((t.n(2, "Sol Ring"), t.at(own).counters, t.at(id).counters), (0, 2, had - 2), "{:#?}", t.0.log);
}
/// Counters that are moved: from him onto one's own, and never the other way.
#[test]
fn counters_move_off_him() {
    let (mut t, id) = visited(&[("Plains", 5)], 4);
    let own = t.put(0, "Craw Wurm");
    let d = t.put(0, "Resourceful Defense");
    t.0.phase = Phase::Main2;
    t.act(d, 0, 0);
    assert_eq!(t.at(id).counters, 0, "{:#?}", t.0.log);
    assert!(t.at(own).counters >= 4);
}
/// Counters that are divided and a blight: the good ones on one's own, the bad ones on him.
#[test]
fn good_and_bad_counters() {
    let (mut t, id) = visited(&[("Plains", 1), ("Swamp", 1), ("Forest", 1)], 0);
    let own = t.put(0, "Craw Wurm");
    let (n, src) = (t.at(id).counters, t.0.card_view(t.c("Craw Wurm"), 0));
    static P: OnceLock<Vec<Fx>> = OnceLock::new();
    let fx = P.get_or_init(|| serde_json::from_str(r#"[{"do": "portion", "n": 2, "f": "creature"}, {"do": "pays", "price": {"blight": 1}, "fx": [{"do": "draw", "n": 3}]}]"#).unwrap());
    let mut c = t.0.ctx(0, src);
    t.0.phase = Phase::Main2;
    t.0.run(fx, &mut c);
    assert_eq!((t.at(own).counters, t.at(id).counters, t.cards()), (2, n - 1, 3), "{:#?}", t.0.log);
}
/// A permanent tapped for a price: not the one that is about to attack for its player; and "at once for a creature" doesn't take what goes back anyway.
#[test]
fn he_isnt_tapped_for_a_price() {
    let (mut t, id) = visited(&[], 0);
    let g = t.put(0, "Gene Pollinator");
    let w = t.put(0, "Craw Wurm");
    t.act(g, 0, 0);
    assert!(!t.at(id).tapped && t.at(w).tapped, "{:#?}", t.0.log);
}
/// Control for good of a creature that is only borrowed, but not of him, who moves on all the same.
#[test]
fn borrowed_and_kept() {
    for roams in [false, true] {
        let (mut t, id) = visited(&[("Island", 6)], 0);
        let w = t.put(1, "Craw Wurm");
        let i = t.0.idx(w).unwrap();
        t.0.claim(i, 0, true);
        if roams { let i = t.0.idx(w).unwrap(); t.0.bf.remove(i); t.put(2, "Llanowar Elves"); }
        t.0.phase = Phase::Main2;
        t.cast("Mass Manipulation", 1);
        if roams { assert_eq!((t.n(0, "Llanowar Elves"), t.0.side(t.0.idx(id).unwrap())), (1, 1)) } else { assert_eq!(t.0.side(t.0.idx(w).unwrap()), 0, "{:#?}", t.0.log) }
    }
}
/// What was taken for the turn is sacrificed for a price rather than one's own.
#[test]
fn a_loan_pays() {
    let mut t = at(&[("Swamp", 1)]);
    let (elf, w) = (t.put(0, "Llanowar Elves"), t.put(1, "Craw Wurm"));
    t.put(2, "Serra Angel");
    let i = t.0.idx(w).unwrap();
    t.0.claim(i, 0, true);
    t.0.phase = Phase::Main2;
    t.cast("Eaten Alive", 0);
    assert!(!t.there(w) && t.there(elf) && t.n(2, "Serra Angel") == 0, "{:#?}", t.0.log);
}

// ---- prices and mana of cards mapped by hand
/// A Mox is tapped for mana and then sacrificed for the price; a Treasure is either.
#[test]
fn a_mox_is_mana_or_the_price() {
    for (mox, more, can) in [("Mox Diamond", None, true), ("Chrome Mox", None, true), ("Treasure", None, false), ("Treasure", Some("Craw Wurm"), false), ("Treasure", Some("Sol Ring"), true)] {
        let mut t = at(&[("Island", 1)]);
        let c = t.c(mox);
        let id = t.0.enter(c, 0, 0, 0, false, false, None);
        t.0.drop_triggers();
        // (a Mox Diamond without a land in hand doesn't stay; it is put there as it would be with one)
        if !t.there(id) { t.hand("Forest"); t.hand("Forest"); t.0.enter(c, 0, 0, 0, false, false, None); }
        t.0.drop_triggers();
        let i = t.0.bf.iter().position(|m| m.card == c).unwrap();
        (t.0.bf[i].chosen, t.0.bf[i].tapped) = (2, false);
        if let Some(n) = more { t.put(0, n); }
        t.hand("Reshape");
        let k = t.cards() - 1;
        assert_eq!(t.0.legal(0, Action::Cast(From::Hand(k), 0)), can, "{mox} {more:?}");
    }
}
/// Ancient Tomb: its life has to be there, once for both mana; as a Swamp it costs none. K'rrik's life comes on top.
#[test]
fn life_for_mana_adds_up() {
    let mut t = at(&[("Ancient Tomb", 1)]);
    for (life, can) in [(3, true), (2, false)] { t.0.pl[0].life = life; assert_eq!(t.pays("{2}"), can, "{life}") }
    let u = t.put(0, "Urborg, Tomb of Yawgmoth");
    let u = t.0.idx(u).unwrap();
    t.0.bf[u].tapped = true;
    assert!(t.pays("{B}") && t.pays("{1}") && !t.pays("{2}"), "a Swamp for nothing");
    t.0.pl[0].life = 5;
    t.0.pay(0, &B::cost("{B}"), None, 0);
    assert_eq!(life(&t, 0), 5);
    // {2}{B} with K'rrik: two for the Tomb, two for him
    for (life, can) in [(5, true), (4, false)] {
        let mut t = at(&[("Ancient Tomb", 1)]);
        t.put(0, "K'rrik, Son of Yawgmoth");
        t.0.pl[0].life = life;
        assert_eq!(t.pays("{2}{B}"), can, "{life}");
        if can { t.0.pay(0, &B::cost("{2}{B}"), None, 0); assert_eq!(t.0.pl[0].life, 1) }
    }
}
/// Phyrexian mana beside a painful land: Dismember with an Ancient Tomb.
#[test]
fn phyrexian_mana_and_the_tomb() {
    for (life, can) in [(7, true), (6, false)] {
        let mut t = at(&[("Ancient Tomb", 1)]);
        t.put(1, "Craw Wurm");
        t.0.pl[0].life = life;
        t.hand("Dismember");
        assert_eq!(t.0.legal(0, Action::Cast(From::Hand(0), 0)), can, "{life}");
    }
}
/// Life lost for mana is life lost: Bloodletter doubles it in its controller's turn, whoever loses it.
#[test]
fn mana_that_bleeds() {
    let mut t = at(&[("Ancient Tomb", 1)]);
    t.put(1, "Bloodletter of Aclazotz");
    t.0.active = 1;
    t.0.pay(0, &B::cost("{2}"), None, 0);
    assert_eq!(life(&t, 0), 36);
}
/// A clone that is tapped for its mana makes what it copies does; exiled to return it is itself again.
#[test]
fn a_clone_goes_and_comes() {
    let mut t = at(&[("Plains", 4), ("Ancient Tomb", 1)]);
    let w = t.put(1, "Craw Wurm");
    let m = t.enters(0, "Phyrexian Metamorph");
    let i = t.0.idx(m).unwrap();
    let real = t.0.bf[i].real();
    assert_eq!(t.0.def(real).name, "Phyrexian Metamorph");
    assert_eq!(t.0.def(t.0.bf[i].card).name, "Craw Wurm");
    let d = t.put(0, "Eldrazi Displacer");
    t.0.force = Some(m);
    t.act(d, 0, 0);
    let there = |t: &B| t.0.bf.iter().filter(|x| x.real() == real && x.ctrl == 0).count();
    assert!(t.there(w), "{:#?}", t.0.log);
    assert_eq!((there(&t), t.0.pl[0].gone.len()), (1, 0), "{:#?}", t.0.log);
}

// ---- counters
/// The Ozolith keeps every kind, also those without a meaning in the rules, and gives them all; Doubling Season doubles each time.
#[test]
fn the_ozolith_keeps_all_kinds() {
    for k in [1, 2] {
        let mut t = at(&[]);
        let o = t.put(0, "The Ozolith");
        if k == 2 { t.put(0, "Doubling Season"); }
        let (a, b) = (t.put(0, "Craw Wurm"), t.put(0, "Llanowar Elves"));
        let i = t.0.idx(a).unwrap();
        t.0.bf[i].counters = 2;
        t.0.bf[i].marks.push((Counted::of("slime"), 3));
        t.0.bf[i].shields = 1;
        t.0.bf[i].ckw |= FLYING;
        t.kill(a);
        assert_eq!((kind(&t, o, "+1/+1"), kind(&t, o, "slime"), kind(&t, o, "shield"), kind(&t, o, "flying")), (2 * k, 3 * k, k, 1), "{:#?}", t.0.log);
        t.0.phase = Phase::Main1;
        let v = t.0.view(t.0.idx(o).unwrap());
        let mut c = t.0.ctx(0, v);
        t.0.run(&t.0.def(v.card).r.trig.iter().find(|x| x.on == Ev::Combat).unwrap().fx, &mut c);
        assert_eq!((kind(&t, b, "+1/+1"), kind(&t, b, "slime"), t.at(b).kw & FLYING != 0, kind(&t, o, "slime")), (2 * k * k, 3 * k * k, true, 0), "{:#?}", t.0.log);
    }
}
/// Counters of any kind that an effect puts there are doubled, those of a price aren't more than it says.
#[test]
fn doubled_marks() {
    let mut t = at(&[]);
    let w = t.put(0, "Craw Wurm");
    t.put(0, "Doubling Season");
    mark(&mut t, w, "slime", 1); mark(&mut t, w, "stun", 1); mark(&mut t, w, "shield", 1);
    assert_eq!((kind(&t, w, "slime"), kind(&t, w, "stun"), kind(&t, w, "shield")), (2, 2, 2));
    let e = t.put(1, "Craw Wurm");
    mark(&mut t, e, "slime", 1);
    assert_eq!(kind(&t, e, "slime"), 1, "on somebody else's: only what counts for players and all permanents");
}

// ---- libraries and graveyards
/// Opposition Agent takes what a search of the general kind finds.
#[test]
fn a_search_is_a_search() {
    for (card, lands, found) in [("Gifts Ungiven", [("Island", 4), ("Forest", 0)], 4), ("Reshape", [("Island", 4), ("Forest", 0)], 1)] {
        let mut t = at(&lands);
        t.put(1, "Opposition Agent");
        t.put(0, "Sol Ring");
        for n in ["Chrome Mox", "Craw Wurm", "Serra Angel", "The Ozolith"] { t.top(n) }
        t.cast(card, if card == "Reshape" { 2 } else { 0 });
        assert_eq!((t.0.pl[1].exile.len(), t.cards()), (found, 0), "{card}: {:#?}", t.0.log);
    }
}
/// Cards milled for mana are milled.
#[test]
fn milled_for_mana() {
    let mut t = at(&[]);
    t.put(0, "Captain N'ghathrod");
    t.put(1, "Millikin");
    t.0.pl[1].library = vec![t.c("Craw Wurm"); 9];
    t.0.pay(1, &B::cost("{1}"), None, 0);
    assert_eq!(t.0.pl[1].gy.len(), 1);
    assert_eq!(t.0.pl[1].sunk.len(), 1, "it came from the library");
}
/// Teferi's Protection: what was exiled with a permanent stays exiled with it.
#[test]
fn phased_out_with_what_it_keeps() {
    let mut t = at(&[("Plains", 3), ("Forest", 2)]);
    let (s, w) = (t.put(0, "Endless Sands"), t.put(0, "Craw Wurm"));
    t.act(s, 0, 0);
    assert!(!t.there(w) && t.at(s).kept.len() == 1, "{:#?}", t.0.log);
    for m in &mut t.0.bf { m.tapped = false }
    t.cast("Teferi's Protection", 0);
    assert!(!t.there(s));
    for q in [1, 2, 3, 0] { t.0.active = q; t.0.begin_turn() }
    assert_eq!(t.at(s).kept.len(), 1, "{:#?}", t.0.log);
}
/// Several permanents with something on them leave at once: each trigger knows its own.
#[test]
fn a_wrath_with_ozolith_and_heirs() {
    let mut t = at(&[("Plains", 4)]);
    let o = t.put(0, "The Ozolith");
    for (n, k) in [("Craw Wurm", 2), ("Llanowar Elves", 1)] { let x = t.put(0, n); let i = t.0.idx(x).unwrap(); t.0.bf[i].counters = k; }
    t.cast("Wrath of God", 0);
    assert_eq!(kind(&t, o, "+1/+1"), 3, "{:#?}", t.0.log);
}
/// What the pilot counts as its mana: Crypt of Agadeem's too, once there is mana to pay for it.
#[test]
fn mana_that_costs_mana_is_counted() {
    for (swamps, all) in [(1, 2), (2, 6)] {
        let mut t = at(&[("Swamp", swamps), ("Crypt of Agadeem", 1)]);
        for _ in 0..6 { t.grave(0, "Gravecrawler") }
        assert_eq!(t.0.mana_available(0), all, "{swamps}");
    }
}
/// A decayed counter: the creature can't block, and goes at the end of the combat in which it attacks.
#[test]
fn decayed_by_a_counter() {
    let mut t = at(&[("Swamp", 3)]);
    let (w, own) = (t.put(1, "Craw Wurm"), t.put(0, "Llanowar Elves"));
    assert!(t.blocks(w, own));
    let c = t.c("Craw Wurm");
    static P: OnceLock<Vec<Fx>> = OnceLock::new();
    let fx = P.get_or_init(|| serde_json::from_str(r#"[{"do": "times", "n": "x", "fx": [{"do": "aim", "f": "creature", "fx": [{"do": "put", "kind": "decayed", "to": "it"}]}]}]"#).unwrap());
    let mut x = t.0.ctx(0, t.0.card_view(c, 0));
    x.x = 1;
    t.0.run(fx, &mut x);
    assert!(!t.blocks(w, own) && t.blocks(own, w), "{:#?}", t.0.log);
    let e = t.put(1, "Serra Angel");
    let i = t.0.idx(e).unwrap();
    t.0.put_kind(i, Counted::of("decayed"), 1, 0);
    t.0.refresh();
    t.0.active = 1;
    t.hit(&[(e, 2)]);
    assert!(!t.there(e), "{:#?}", t.0.log);
}
/// One rule for what doesn't stay in a graveyard: Blightsteel Colossus goes alone and is never seen leaving it, Kozilek takes all of it along and is.
#[test]
fn nobody_stays_buried() {
    for (card, left, hits) in [("Kozilek, Butcher of Truth", 0, 3), ("Blightsteel Colossus", 1, 1)] {
        let mut t = at(&[]);
        t.put(0, "Syr Konrad, the Grim");
        let k = t.put(0, card);
        t.grave(0, "Craw Wurm");
        t.0.settle();
        let n = t.0.pl[0].library.len();
        t.kill(k);
        assert_eq!((t.0.pl[0].gy.len(), t.0.pl[0].library.len(), 40 - life(&t, 1)), (left, n + 2 - left, hits), "{card}: {:#?}", t.0.log);
        assert!(t.0.pl[0].library.contains(&t.c(card)));
    }
}
/// Auras that say in other words that they are good for a creature went onto the best one of an opponent.
#[test]
fn an_aura_that_helps_stays_at_home() {
    for n in ["Steel of the Godhead", "Inviolability", "Mark of Sakiko"] {
        let mut t = at(&[("Command Tower", 5)]);
        let (own, theirs) = (t.put(0, "Serra Angel"), t.put(1, "Craw Wurm"));
        t.hand(n);
        t.cast(n, 0);
        let on = |id: u32| t.0.bf.iter().any(|m| m.attached == id && m.card == t.c(n));
        assert!(on(own) && !on(theirs), "{n}: {:#?}", t.0.log);
    }
}
