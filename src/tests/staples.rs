//! The most played cards (src/staples.rs, data/cards/common.json), each with what it is for and, where the rule is easily missed, with what it must not do.
use super::*;
use crate::human::{Ask, Move};

fn start() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &["sai".into(), "ghalta".into()], vec![("guest".into(), include_str!("staples_guest.json").into())]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("guest"), k("guest"), k("sai"), k("ghalta")], 7));
    t.0.turn = 5;
    t.0.pl[0].land_drops = 1;
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    t.0.log = Some(vec![]);
    t
}
fn id(t: &T, n: &str) -> CardId { *t.0.db.index.get(n).unwrap_or_else(|| panic!("{n}")) }
fn on(t: &mut T, p: u8, n: &str) -> u32 {
    let c = id(t, n);
    let x = t.0.enter(c, p, p, 0, false, false, None);
    t.0.drop_triggers();
    if let Some(i) = t.0.idx(x) { (t.0.bf[i].sick, t.0.bf[i].tapped) = (false, false) }
    t.0.refresh();
    x
}
fn lands(t: &mut T, p: u8, n: &str, k: usize) { for _ in 0..k { on(t, p, n); } }
fn hold(t: &mut T, p: u8, n: &str) -> From { let c = id(t, n); t.0.pl[p as usize].hand.push(c); From::Hand(t.0.pl[p as usize].hand.len() - 1) }
fn there(t: &T, p: u8, n: &str) -> usize { let c = id(t, n); t.0.bf.iter().filter(|m| m.ctrl == p && m.card == c).count() }
fn in_hand(t: &T, p: u8, n: &str) -> usize { let c = id(t, n); t.0.pl[p as usize].hand.iter().filter(|&&x| x == c).count() }
fn in_gy(t: &T, p: u8, n: &str) -> usize { let c = id(t, n); t.0.pl[p as usize].gy.iter().filter(|&&x| x == c).count() }
fn gone(t: &T, p: u8, n: &str) -> usize { let c = id(t, n); t.0.pl[p as usize].gone.iter().filter(|&&x| x == c).count() }
/// p has the card and all the mana for it, and casts it.
fn cast(t: &mut T, p: u8, n: &str, x: i32) {
    let f = hold(t, p, n);
    t.0.pl[p as usize].pool = [9; 6];
    assert!(t.0.legal(p, Action::Cast(f, x)), "{n} is not castable");
    t.0.act(p, Action::Cast(f, x));
    t.0.pl[p as usize].pool = [0; 6];
}
/// The same with just this mana.
fn cast_for(t: &mut T, p: u8, n: &str, pool: [i32; 6]) {
    let f = hold(t, p, n);
    t.0.pl[p as usize].pool = pool;
    t.0.act(p, Action::Cast(f, 0));
}
fn turn_of(t: &mut T, p: u8) { t.0.active = p; t.0.refresh() }
fn can_pay(t: &T, p: u8, c: &str) -> bool { t.0.can_pay(p, &c.to_string().try_into().unwrap(), None, 0) }
fn can_cast(t: &T, p: u8, f: From, x: i32) -> bool { t.0.legal(p, Action::Cast(f, x)) }
fn perm(t: &T, x: u32) -> &Perm { &t.0.bf[t.0.idx(x).unwrap()] }
fn said(t: &T, s: &str) -> bool { t.0.log.as_ref().unwrap().iter().any(|l| l.contains(s)) }
fn next_turn(t: &mut T, p: u8) { t.0.active = p; t.0.begin_turn() }

// ---- taxes
#[test]
fn tithe_makes_a_treasure_for_each_card_that_is_not_paid_for() {
    let mut t = start();
    on(&mut t, 0, "Smothering Tithe");
    t.0.draw(1, 3);
    t.0.settle();
    assert_eq!(there(&t, 0, "Treasure"), 3);
    // its own cards are none of its business
    t.0.draw(0, 2);
    t.0.settle();
    assert_eq!(there(&t, 0, "Treasure"), 3);
    // four mana that nothing needs pay for two of three
    lands(&mut t, 2, "Island", 4);
    t.0.draw(2, 3);
    t.0.pl[2].hand.clear();
    t.0.settle();
    assert_eq!(there(&t, 0, "Treasure"), 4, "{:?}", t.0.log);
    assert_eq!(t.untapped(2), 0);
}
#[test]
fn sentinel_asks_for_its_power_at_the_first_noncreature_spell() {
    let mut t = start();
    turn_of(&mut t, 1);
    // cast before it came: the next one is the second
    cast_for(&mut t, 1, "Ponder", [0, 1, 0, 0, 0, 0]);
    let s = on(&mut t, 0, "Esper Sentinel");
    t.0.pl[0].hand.clear();
    cast_for(&mut t, 1, "Ponder", [0, 1, 0, 0, 0, 0]);
    assert_eq!(t.0.pl[0].hand.len(), 0);
    next_turn(&mut t, 1);
    cast_for(&mut t, 1, "Llanowar Elves", [0, 0, 0, 0, 1, 0]);
    assert_eq!(t.0.pl[0].hand.len(), 0, "a creature");
    cast_for(&mut t, 1, "Ponder", [0, 1, 0, 0, 0, 0]);
    assert_eq!(t.0.pl[0].hand.len(), 1);
    cast_for(&mut t, 1, "Ponder", [0, 1, 0, 0, 0, 0]);
    assert_eq!(t.0.pl[0].hand.len(), 1, "only the first");
    // one mana isn't enough for power 2
    next_turn(&mut t, 1);
    lands(&mut t, 1, "Island", 1);
    t.0.pl[1].hand.clear();
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].counters = 1;
    t.0.refresh();
    let i = t.0.bf.iter().position(|m| m.ctrl == 1 && m.card == t.0.db.index["Llanowar Elves"]).unwrap();
    t.0.bf.remove(i);
    cast_for(&mut t, 1, "Ponder", [0, 1, 0, 0, 0, 0]);
    assert_eq!(t.0.pl[0].hand.len(), 2);
}

// ---- free spells
#[test]
fn guardianship_is_free_with_a_commander() {
    for commander in [true, false] {
        let mut t = start();
        turn_of(&mut t, 1);
        if commander { on(&mut t, 0, "Lathliss, Dragon Queen"); }
        lands(&mut t, 0, "Forest", 3);
        hold(&mut t, 0, "Fierce Guardianship");
        cast(&mut t, 1, "Wrath of God", 0);
        assert_eq!(in_hand(&t, 0, "Fierce Guardianship"), !commander as usize);
        assert_eq!(there(&t, 0, "Lathliss, Dragon Queen"), commander as usize);
    }
    // not against a creature
    let mut t = start();
    turn_of(&mut t, 1);
    on(&mut t, 0, "Lathliss, Dragon Queen");
    hold(&mut t, 0, "Fierce Guardianship");
    cast(&mut t, 1, "Realm-Cloaked Giant", 0);
    assert_eq!(in_hand(&t, 0, "Fierce Guardianship"), 1);
}
#[test]
fn a_stolen_commander_counts_too() {
    let mut t = start();
    let x = on(&mut t, 1, "Lathliss, Dragon Queen");
    let f = hold(&mut t, 0, "Deadly Rollick");
    on(&mut t, 1, "Segovian Angel");
    assert!(!can_cast(&t, 0, f, 1));
    let i = t.0.idx(x).unwrap();
    t.0.bf[i].ctrl = 0;
    t.0.refresh();
    assert!(can_cast(&t, 0, f, 1) && !can_cast(&t, 0, f, 0));
    t.0.act(0, Action::Cast(f, 1));
    assert_eq!((there(&t, 1, "Segovian Angel"), gone(&t, 1, "Segovian Angel")), (0, 1));
}
#[test]
fn swat_turns_removal_round() {
    let mut t = start();
    turn_of(&mut t, 1);
    on(&mut t, 0, "Lathliss, Dragon Queen");
    on(&mut t, 1, "Realm-Cloaked Giant");
    hold(&mut t, 0, "Deflecting Swat");
    cast(&mut t, 1, "Go for the Throat", 0);
    assert_eq!((there(&t, 0, "Lathliss, Dragon Queen"), there(&t, 1, "Realm-Cloaked Giant"), in_gy(&t, 0, "Deflecting Swat")), (1, 0, 1), "{:?}", t.0.log);
}
#[test]
fn forces_are_free_only_in_the_turns_of_others() {
    let mut t = start();
    on(&mut t, 1, "Sol Ring");
    on(&mut t, 1, "Arcane Signet");
    let v = hold(&mut t, 0, "Force of Vigor");
    let n = hold(&mut t, 0, "Force of Negation");
    hold(&mut t, 0, "Llanowar Elves");
    hold(&mut t, 0, "Ponder");
    assert!(!can_cast(&t, 0, v, 1) && !can_cast(&t, 0, n, 1));
    turn_of(&mut t, 1);
    assert!(can_cast(&t, 0, v, 1) && can_cast(&t, 0, n, 1));
    t.0.act(0, Action::Cast(v, 1));
    assert_eq!((there(&t, 1, "Sol Ring") + there(&t, 1, "Arcane Signet"), gone(&t, 0, "Llanowar Elves")), (0, 1));
    // the spell that Force of Negation counters is exiled
    on(&mut t, 0, "Lathliss, Dragon Queen");
    on(&mut t, 0, "Carnage Tyrant");
    cast(&mut t, 1, "Wrath of God", 0);
    assert_eq!((gone(&t, 1, "Wrath of God"), gone(&t, 0, "Ponder"), in_gy(&t, 0, "Force of Negation")), (1, 1, 1), "{:?}", t.0.log);
}
#[test]
fn trap_and_reprieve_take_what_cannot_be_countered() {
    for (card, casts) in [("Mindbreak Trap", 3), ("Mindbreak Trap", 2), ("Reprieve", 0), ("Counterspell", 0)] {
        let mut t = start();
        turn_of(&mut t, 1);
        t.0.pl[1].cast_all = casts;
        hold(&mut t, 0, card);
        if card != "Mindbreak Trap" { lands(&mut t, 0, if card == "Reprieve" { "Plains" } else { "Island" }, 2) }
        t.0.pl[0].life = 6;
        cast(&mut t, 1, "Carnage Tyrant", 0);
        let took = in_hand(&t, 0, card) == 0;
        assert_eq!(took, card == "Reprieve" || casts == 3, "{card} {casts} {:?}", t.0.log);
        assert_eq!(there(&t, 1, "Carnage Tyrant"), !took as usize);
        if card == "Reprieve" { assert_eq!((in_hand(&t, 1, "Carnage Tyrant"), t.0.pl[0].hand.len()), (1, 1)) }
        if casts == 3 { assert_eq!(gone(&t, 1, "Carnage Tyrant"), 1) }
    }
}
#[test]
fn misstep_only_against_mana_value_one() {
    let mut t = start();
    let f = hold(&mut t, 0, "Mental Misstep");
    let v = |t: &T, n: &str| t.0.card_view(id(t, n), 1);
    let (a, b) = (v(&t, "Sol Ring"), v(&t, "Counterspell"));
    // (for two life)
    assert!(can_cast(&t, 0, f, 0));
    assert_eq!((t.0.counterspell_for(0, 1, &a), t.0.counterspell_for(0, 1, &b)), (true, false));
}
#[test]
fn a_pact_only_if_it_can_be_paid() {
    for n in [5, 4] {
        let mut t = start();
        turn_of(&mut t, 1);
        lands(&mut t, 0, "Island", n);
        for m in &mut t.0.bf { m.tapped = true }
        for c in ["Lathliss, Dragon Queen", "Carnage Tyrant"] { on(&mut t, 0, c); }
        hold(&mut t, 0, "Pact of Negation");
        cast(&mut t, 1, "Wrath of God", 0);
        assert_eq!(in_hand(&t, 0, "Pact of Negation"), (n == 4) as usize, "{:?}", t.0.log);
        if n == 5 {
            next_turn(&mut t, 0);
            assert!(t.0.pl[0].alive);
            assert_eq!(t.untapped(0) - 2, 0, "all five lands for the Pact");
        }
    }
    // a person who can't pay has lost
    let mut t = start();
    t.0.pl[0].owes.push("{3}{U}{U}".to_string().try_into().unwrap());
    next_turn(&mut t, 0);
    assert!(!t.0.pl[0].alive);
}
#[test]
fn snuff_out_wants_a_swamp_and_four_life() {
    let mut t = start();
    on(&mut t, 1, "Realm-Cloaked Giant");
    let f = hold(&mut t, 0, "Snuff Out");
    assert!(!can_cast(&t, 0, f, 1));
    on(&mut t, 0, "Swamp");
    assert!(can_cast(&t, 0, f, 1));
    t.0.act(0, Action::Cast(f, 1));
    assert_eq!((there(&t, 1, "Realm-Cloaked Giant"), t.life(0)), (0, 36));
}

// ---- bans
#[test]
fn abolisher_stops_spells_abilities_and_mana_in_its_turn_only() {
    let mut t = start();
    on(&mut t, 0, "Grand Abolisher");
    on(&mut t, 1, "Sol Ring");
    lands(&mut t, 1, "Island", 2);
    let e = on(&mut t, 1, "Lightning Greaves");
    let a = on(&mut t, 1, "Realm-Cloaked Giant");
    let f = hold(&mut t, 1, "Counterspell");
    assert!(!can_cast(&t, 1, f, 0) && !can_pay(&t, 1, "{3}") && can_pay(&t, 1, "{2}") && !t.0.legal(1, Action::Equip(e, a)));
    turn_of(&mut t, 1);
    assert!(can_cast(&t, 1, f, 0) && can_pay(&t, 1, "{4}") && t.0.legal(1, Action::Equip(e, a)));
    // its controller isn't an opponent
    let g = hold(&mut t, 0, "Swords to Plowshares");
    t.0.pl[0].pool = [9; 6];
    turn_of(&mut t, 0);
    assert!(can_cast(&t, 0, g, 0));
}
#[test]
fn kutzil_and_voice_stop_spells_but_no_abilities() {
    for c in ["Kutzil, Malamet Exemplar", "Voice of Victory"] {
        let mut t = start();
        on(&mut t, 0, c);
        on(&mut t, 1, "Sol Ring");
        t.0.pl[1].pool = [0, 2, 0, 0, 0, 0];
        let f = hold(&mut t, 1, "Counterspell");
        assert!(!can_cast(&t, 1, f, 0) && can_pay(&t, 1, "{4}"));
        turn_of(&mut t, 2);
        assert!(can_cast(&t, 1, f, 0));
    }
}
#[test]
fn magistrate_leaves_only_the_hand() {
    let mut t = start();
    turn_of(&mut t, 1);
    t.0.pl[1].pool = [9; 6];
    t.0.pl[1].cmd_zone = true;
    let c = id(&t, "Think Twice");
    t.0.pl[1].gy.push(c);
    t.0.pl[1].gy_cards = true;
    let f = hold(&mut t, 1, "Ponder");
    assert!(can_cast(&t, 1, From::Cmd, 0) && can_cast(&t, 1, From::Gy(0), 0));
    on(&mut t, 0, "Drannith Magistrate");
    assert!(!can_cast(&t, 1, From::Cmd, 0) && !can_cast(&t, 1, From::Gy(0), 0) && can_cast(&t, 1, f, 0));
    // nor for free (suspend, cascade)
    let c = id(&t, "Realm-Cloaked Giant");
    t.0.cast_free(1, c, 1, After::Graveyard, false, false);
    assert_eq!((there(&t, 1, "Realm-Cloaked Giant"), gone(&t, 1, "Realm-Cloaked Giant")), (0, 1));
}
#[test]
fn silence_and_the_captain_for_a_turn() {
    let mut t = start();
    t.0.pl[1].pool = [9; 6];
    let (a, b) = (hold(&mut t, 1, "Counterspell"), hold(&mut t, 1, "Realm-Cloaked Giant"));
    let r = on(&mut t, 0, "Ranger-Captain of Eos");
    turn_of(&mut t, 1);
    assert!(can_cast(&t, 1, a, 0) && can_cast(&t, 1, b, 0));
    t.0.act(0, Action::Ability(r, 0, 0));
    assert!(!can_cast(&t, 1, a, 0) && can_cast(&t, 1, b, 0));
    cast(&mut t, 0, "Silence", 0);
    t.0.pl[1].pool = [9; 6];
    assert!(!can_cast(&t, 1, b, 0));
    // the one who cast it can
    let g = hold(&mut t, 0, "Swords to Plowshares");
    t.0.pl[0].pool = [9; 6];
    on(&mut t, 1, "Segovian Angel");
    assert!(can_cast(&t, 0, g, 0));
    next_turn(&mut t, 1);
    t.0.pl[1].pool = [9; 6];
    assert!(can_cast(&t, 1, a, 0) && can_cast(&t, 1, b, 0));
}
#[test]
fn boromir_counters_what_nobody_paid_for() {
    let mut t = start();
    turn_of(&mut t, 1);
    on(&mut t, 0, "Boromir, Warden of the Tower");
    let f = hold(&mut t, 1, "Mox Amber");
    t.0.act(1, Action::Cast(f, 0));
    assert_eq!((there(&t, 1, "Mox Amber"), in_gy(&t, 1, "Mox Amber")), (0, 1));
    cast(&mut t, 1, "Sol Ring", 0);
    assert_eq!(there(&t, 1, "Sol Ring"), 1);
    // also what is cast from exile for nothing
    let c = id(&t, "Realm-Cloaked Giant");
    t.0.cast_free(1, c, 1, After::Graveyard, false, false);
    assert_eq!((there(&t, 1, "Realm-Cloaked Giant"), in_gy(&t, 1, "Realm-Cloaked Giant")), (0, 1));
    // his own player's spells are none of his business
    turn_of(&mut t, 0);
    let f = hold(&mut t, 0, "Mox Amber");
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!(there(&t, 0, "Mox Amber"), 1);
    let b = t.0.bf.iter().find(|m| m.card == t.0.db.index["Boromir, Warden of the Tower"]).unwrap().id;
    on(&mut t, 0, "Carnage Tyrant");
    t.0.act(0, Action::Ability(b, 0, 0));
    assert!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & CREATURE != 0).all(|m| m.kw & INDESTRUCTIBLE != 0) && t.0.pl[0].ring == 1);
}
#[test]
fn nobody_counters_the_next_spell() {
    for safe in [false, true] {
        let mut t = start();
        let v = on(&mut t, 0, "Mistrise Village");
        lands(&mut t, 0, "Island", 1);
        lands(&mut t, 1, "Island", 4);
        t.0.pl[1].life = 5;
        hold(&mut t, 1, "Counterspell");
        if safe { t.0.act(0, Action::Ability(v, 0, 0)) }
        cast(&mut t, 0, "Carnage Tyrant", 0);
        cast(&mut t, 0, "Realm-Cloaked Giant", 0);
        // (the Giant is the second spell)
        assert_eq!(there(&t, 0, "Realm-Cloaked Giant"), 0);
        let mut t = start();
        let v = on(&mut t, 0, "Mistrise Village");
        lands(&mut t, 0, "Island", 1);
        lands(&mut t, 1, "Island", 2);
        t.0.pl[1].life = 5;
        hold(&mut t, 1, "Counterspell");
        if safe { t.0.act(0, Action::Ability(v, 0, 0)) }
        cast(&mut t, 0, "Realm-Cloaked Giant", 0);
        assert_eq!(there(&t, 0, "Realm-Cloaked Giant"), safe as usize);
    }
    let mut t = start();
    t.0.enter(id(&t, "Mistrise Village"), 0, 0, 0, false, false, None);
    assert!(t.0.bf[0].tapped);
    on(&mut t, 0, "Forest");
    t.0.enter(id(&t, "Mistrise Village"), 0, 0, 0, false, false, None);
    assert!(!t.0.bf[2].tapped);
}

// ---- what saves everything
#[test]
fn a_sweeper_meets_what_protects() {
    let mine = ["Carnage Tyrant", "Realm-Cloaked Giant"];
    for (card, commander, saved) in [("Flawless Maneuver", true, true), ("Flawless Maneuver", false, false), ("Teferi's Protection", true, true), ("Flare of Fortitude", true, true), ("Dawn's Truce", true, true)] {
        let mut t = start();
        turn_of(&mut t, 1);
        for c in mine { on(&mut t, 0, c); }
        if commander { on(&mut t, 0, "Lathliss, Dragon Queen"); }
        let n = match card { "Teferi's Protection" => 3, "Dawn's Truce" => 2, "Flare of Fortitude" => 4, _ => 0 };
        lands(&mut t, 0, "Plains", n);
        hold(&mut t, 0, card);
        cast(&mut t, 1, "Wrath of God", 0);
        if card == "Teferi's Protection" {
            assert!(t.0.bf.iter().all(|m| m.ctrl != 0) && gone(&t, 0, card) == 1, "{:?}", t.0.log);
            // no mana from lands that are phased out, and no life to pay or lose
            assert!(!can_pay(&t, 0, "{1}"));
            cast(&mut t, 1, "Lightning Bolt", 0);
            assert_eq!(t.life(0), 40);
            next_turn(&mut t, 0);
            assert!(t.0.pl[0].aegis.is_none());
        }
        assert_eq!(mine.iter().map(|c| there(&t, 0, c)).sum::<usize>(), if saved { 2 } else { 0 }, "{card} {:?}", t.0.log);
        // (the gift of Dawn's Truce)
        if card == "Dawn's Truce" { assert_eq!(t.0.pl[1..].iter().map(|q| q.hand.len()).sum::<usize>(), 1) }
    }
}
#[test]
fn a_white_creature_for_the_flare() {
    let mut t = start();
    turn_of(&mut t, 1);
    let f = hold(&mut t, 0, "Flare of Fortitude");
    on(&mut t, 0, "Carnage Tyrant");
    assert!(!can_cast(&t, 0, f, 1));
    on(&mut t, 0, "Segovian Angel");
    assert!(can_cast(&t, 0, f, 1));
    t.0.act(0, Action::Cast(f, 1));
    assert_eq!(there(&t, 0, "Segovian Angel"), 0);
    t.0.dmg_player(0, 60, &t.0.card_view(id(&t, "Realm-Cloaked Giant"), 1), false);
    t.0.gain(0, 5);
    t.0.settle();
    assert!(t.0.pl[0].alive && t.life(0) == 40);
}
#[test]
fn a_spell_at_one_creature_meets_hexproof_and_indestructible() {
    // a commander is worth a card, Boromir's own sacrifice and Plaza of Heroes
    for (card, removal, saved) in [("Flawless Maneuver", "Go for the Throat", true), ("Flawless Maneuver", "Swords to Plowshares", false), ("Dawn's Truce", "Swords to Plowshares", true), ("Plaza of Heroes", "Swords to Plowshares", true)] {
        let mut t = start();
        turn_of(&mut t, 1);
        on(&mut t, 0, "Lathliss, Dragon Queen");
        lands(&mut t, 0, "Plains", 3);
        if card == "Plaza of Heroes" { on(&mut t, 0, card); } else { hold(&mut t, 0, card); }
        cast(&mut t, 1, removal, 0);
        assert_eq!(there(&t, 0, "Lathliss, Dragon Queen"), saved as usize, "{card} {removal} {:?}", t.0.log);
        if card == "Plaza of Heroes" { assert_eq!((there(&t, 0, card), gone(&t, 0, card)), (0, 1)) }
    }
}
#[test]
fn protection_waits_for_a_reason() {
    let mut t = start();
    for c in ["Carnage Tyrant", "Lathliss, Dragon Queen"] { on(&mut t, 0, c); }
    lands(&mut t, 0, "Plains", 8);
    for c in ["Flawless Maneuver", "Teferi's Protection", "Flare of Fortitude", "Dawn's Truce", "Silence"] { hold(&mut t, 0, c); }
    t.0.finish_turn();
    assert_eq!(t.0.pl[0].hand.len(), 5, "{:?}", t.0.log);
}
#[test]
fn teferi_when_the_attack_would_kill() {
    for life in [6, 30] {
        let mut t = start();
        t.0.pl[0].life = life;
        turn_of(&mut t, 1);
        let a = on(&mut t, 1, "Realm-Cloaked Giant");
        lands(&mut t, 0, "Plains", 3);
        hold(&mut t, 0, "Teferi's Protection");
        t.hit(&[(a, 0)]);
        assert_eq!(in_hand(&t, 0, "Teferi's Protection"), (life == 30) as usize, "{:?}", t.0.log);
        assert_eq!(t.life(0), if life == 30 { 23 } else { 6 });
    }
}

// ---- the Ring
#[test]
fn the_one_ring() {
    let mut t = start();
    cast(&mut t, 0, "The One Ring", 0);
    t.0.dmg_player(0, 5, &t.0.card_view(id(&t, "Realm-Cloaked Giant"), 1), false);
    assert_eq!(t.life(0), 40);
    // (paying and losing life goes on)
    let r = t.0.bf[0].id;
    for (hand, life) in [(1, 39), (3, 37), (6, 34)] {
        t.0.act(0, Action::Ability(r, 0, 0));
        assert_eq!(t.0.pl[0].hand.len(), hand);
        t.0.pl[0].library.push(t.0.db.index["Forest"]);
        next_turn(&mut t, 0);
        t.0.pl[0].hand.pop();
        assert_eq!(t.life(0), life);
    }
    t.0.dmg_player(0, 5, &t.0.card_view(id(&t, "Realm-Cloaked Giant"), 1), false);
    assert_eq!(t.life(0), 29, "until the next turn only");
    // not cast: no protection
    let mut t = start();
    t.0.enter(id(&t, "The One Ring"), 0, 0, 0, false, false, None);
    t.0.settle();
    t.0.dmg_player(0, 5, &t.0.card_view(id(&t, "Realm-Cloaked Giant"), 1), false);
    assert_eq!(t.life(0), 35);
}

#[test]
fn the_pilot_stops_drawing_before_the_ring_kills_it() {
    for (life, draws) in [(40, true), (8, false)] {
        let mut t = start();
        on(&mut t, 0, "The One Ring");
        t.0.bf[0].charge = 2;
        t.0.pl[0].life = life;
        t.0.finish_turn();
        assert_eq!(said(&t, "activate The One Ring"), draws, "{:?}", t.0.log);
    }
}

// ---- mana
#[test]
fn added_land_types_make_their_mana() {
    let mut t = start();
    lands(&mut t, 0, "Plains", 1);
    lands(&mut t, 1, "Island", 1);
    assert!(!can_pay(&t, 0, "{B}"));
    let u = on(&mut t, 2, "Urborg, Tomb of Yawgmoth");
    assert!(can_pay(&t, 0, "{B}") && can_pay(&t, 0, "{W}") && !can_pay(&t, 0, "{W}{B}") && can_pay(&t, 1, "{B}") && can_pay(&t, 1, "{U}"));
    let i = t.0.idx(u).unwrap();
    t.0.bf.remove(i);
    t.0.refresh();
    assert!(!can_pay(&t, 0, "{B}"));
    on(&mut t, 0, "Dryad of the Ilysian Grove");
    for c in ["{W}", "{U}", "{B}", "{R}", "{G}"] { assert!(can_pay(&t, 0, c), "{c}"); assert_eq!(can_pay(&t, 1, c), c == "{U}") }
    // a land that makes more keeps that, or makes one of the other
    let mut t = start();
    for c in ["Urza's Tower", "Urza's Mine", "Urza's Power Plant"] { on(&mut t, 0, c); }
    on(&mut t, 0, "Dryad of the Ilysian Grove");
    assert!(can_pay(&t, 0, "{7}") && can_pay(&t, 0, "{G}{U}{B}") && can_pay(&t, 0, "{5}{G}") && !can_pay(&t, 0, "{6}{G}"));
}
#[test]
fn dryad_and_the_second_land() {
    let mut t = start();
    cast(&mut t, 0, "Dryad of the Ilysian Grove", 0);
    assert_eq!(t.0.pl[0].land_drops, 2);
    next_turn(&mut t, 0);
    assert_eq!(t.0.pl[0].land_drops, 2);
}
#[test]
fn urzas_lands_need_each_other() {
    let mut t = start();
    on(&mut t, 0, "Urza's Tower");
    on(&mut t, 0, "Urza's Tower");
    on(&mut t, 0, "Urza's Mine");
    assert!(can_pay(&t, 0, "{3}") && !can_pay(&t, 0, "{4}"));
    on(&mut t, 0, "Urza's Power Plant");
    assert!(can_pay(&t, 0, "{10}") && !can_pay(&t, 0, "{11}"));
}
#[test]
fn a_pool_reflects_the_other_lands() {
    let mut t = start();
    on(&mut t, 0, "Reflecting Pool");
    on(&mut t, 0, "Reflecting Pool");
    assert!(!can_pay(&t, 0, "{1}"), "two of them make nothing");
    on(&mut t, 1, "Forest");
    assert!(!can_pay(&t, 0, "{1}"));
    let d = on(&mut t, 0, "Incubation Druid");
    on(&mut t, 0, "Island");
    assert!(can_pay(&t, 0, "{U}{U}{U}{U}") && !can_pay(&t, 0, "{G}") && !can_pay(&t, 0, "{5}"));
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].counters = 3;
    t.0.refresh();
    assert!(can_pay(&t, 0, "{U}{U}{U}{U}{U}{U}"));
    // three of one type
    on(&mut t, 0, "Forest");
    for m in &mut t.0.bf { m.tapped = m.id != d }
    assert!(can_pay(&t, 0, "{U}{U}{U}") && can_pay(&t, 0, "{G}{G}{G}") && !can_pay(&t, 0, "{G}{U}"));
}
#[test]
fn incubation_druid_adapts_once() {
    let mut t = start();
    let d = on(&mut t, 0, "Incubation Druid");
    t.0.pl[0].pool = [0, 0, 0, 0, 10, 0];
    t.0.act(0, Action::Ability(d, 0, 0));
    assert_eq!(t.pt(d), (3, 5));
    assert!(!t.0.legal(0, Action::Ability(d, 0, 0)));
}
#[test]
fn mana_that_costs_mana() {
    // Nykthos: devotion counts the symbols, {T} of the land itself is spent
    let mut t = start();
    on(&mut t, 0, "Nykthos, Shrine to Nyx");
    lands(&mut t, 0, "Island", 2);
    assert!(can_pay(&t, 0, "{3}") && !can_pay(&t, 0, "{4}"));
    for _ in 0..4 { on(&mut t, 0, "Grand Abolisher"); }
    // eight white symbols
    assert!(can_pay(&t, 0, "{W}{W}{W}{W}{W}{W}{W}{W}") && !can_pay(&t, 0, "{9}") && !can_pay(&t, 0, "{U}{W}"));
    assert_eq!(t.0.mana_available(0), 8);
    let k: Cost = "{4}{W}{W}".to_string().try_into().unwrap();
    t.0.pay_now(0, &k);
    assert_eq!((t.untapped(0), t.0.pl[0].pool[0]), (4, 2));
    // Three Tree City counts the Humans
    let mut t = start();
    on(&mut t, 0, "Three Tree City");
    lands(&mut t, 0, "Swamp", 2);
    for c in ["Grand Abolisher", "Esper Sentinel", "Drannith Magistrate", "Voice of Victory", "Segovian Angel"] { on(&mut t, 0, c); }
    assert!(can_pay(&t, 0, "{R}{R}{R}{R}") && !can_pay(&t, 0, "{5}"));
}
#[test]
fn garenbrig_only_for_creatures() {
    let mut t = start();
    lands(&mut t, 0, "Forest", 4);
    t.0.enter(id(&t, "Castle Garenbrig"), 0, 0, 0, false, false, None);
    assert!(!t.0.bf[4].tapped);
    let (a, b) = (hold(&mut t, 0, "Carnage Tyrant"), hold(&mut t, 0, "Blasphemous Act"));
    assert!(can_cast(&t, 0, a, 0) && !can_pay(&t, 0, "{6}") && !can_cast(&t, 0, b, 0));
    t.0.act(0, Action::Cast(a, 0));
    assert_eq!((there(&t, 0, "Carnage Tyrant"), t.untapped(0)), (1, 1));
    let mut t = start();
    t.0.enter(id(&t, "Castle Garenbrig"), 0, 0, 0, false, false, None);
    assert!(t.0.bf[0].tapped);
}
#[test]
fn colours_among_permanents() {
    let mut t = start();
    on(&mut t, 0, "Mox Amber");
    on(&mut t, 0, "Segovian Angel");
    assert!(!can_pay(&t, 0, "{1}"));
    on(&mut t, 0, "Kutzil, Malamet Exemplar");
    assert!(can_pay(&t, 0, "{G}") && can_pay(&t, 0, "{W}") && !can_pay(&t, 0, "{U}") && !can_pay(&t, 0, "{2}"));
}
#[test]
fn bloom_tender_makes_each_colour() {
    let mut t = start();
    on(&mut t, 0, "Bloom Tender");
    on(&mut t, 0, "Segovian Angel");
    on(&mut t, 0, "Smothering Tithe");
    assert!(can_pay(&t, 0, "{G}{W}") && !can_pay(&t, 0, "{G}{G}") && !can_pay(&t, 0, "{3}"));
}
#[test]
fn plaza_of_heroes_mana() {
    let mut t = start();
    on(&mut t, 0, "Plaza of Heroes");
    assert!(can_pay(&t, 0, "{1}") && !can_pay(&t, 0, "{W}"));
    lands(&mut t, 0, "Forest", 2);
    let (a, b) = (hold(&mut t, 0, "Kutzil, Malamet Exemplar"), hold(&mut t, 0, "Ranger-Captain of Eos"));
    assert!(can_cast(&t, 0, a, 0) && !can_cast(&t, 0, b, 0));
    on(&mut t, 0, "Boromir, Warden of the Tower");
    assert!(can_pay(&t, 0, "{W}") && !can_pay(&t, 0, "{U}"));
}
#[test]
fn relic_taps_legends_even_new_ones() {
    let mut t = start();
    on(&mut t, 0, "Relic of Legends");
    let k = on(&mut t, 0, "Kutzil, Malamet Exemplar");
    on(&mut t, 0, "Segovian Angel");
    let i = t.0.idx(k).unwrap();
    t.0.bf[i].sick = true;
    assert!(can_pay(&t, 0, "{U}{B}") && !can_pay(&t, 0, "{3}"));
    t.0.pay_now(0, &"{U}{B}".to_string().try_into().unwrap());
    assert!(perm(&t, k).tapped);
}
#[test]
fn the_vault_stays_tapped() {
    let mut t = start();
    let v = on(&mut t, 0, "Mana Vault");
    lands(&mut t, 0, "Forest", 2);
    // lands first
    t.0.pay_now(0, &"{2}".to_string().try_into().unwrap());
    assert!(!perm(&t, v).tapped && can_pay(&t, 0, "{3}"));
    t.0.pay_now(0, &"{3}".to_string().try_into().unwrap());
    next_turn(&mut t, 0);
    assert_eq!((perm(&t, v).tapped, t.life(0)), (true, 39));
    lands(&mut t, 0, "Forest", 6);
    t.0.pl[0].hand.clear();
    next_turn(&mut t, 0);
    assert_eq!((perm(&t, v).tapped, t.life(0)), (false, 39), "eight lands and nothing else to do: {:?}", t.0.log);
}
#[test]
fn moxen_for_a_card() {
    // Chrome Mox: the colours of the card, and none without one
    let mut t = start();
    for c in ["Kutzil, Malamet Exemplar", "Sol Ring", "Forest"] { hold(&mut t, 0, c); }
    t.0.turn = 1;
    let f = hold(&mut t, 0, "Chrome Mox");
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!((gone(&t, 0, "Kutzil, Malamet Exemplar"), t.0.pl[0].hand.len()), (1, 2));
    assert!(can_pay(&t, 0, "{W}") && can_pay(&t, 0, "{G}") && !can_pay(&t, 0, "{U}"));
    let mut t = start();
    for c in ["Sol Ring", "Forest"] { hold(&mut t, 0, c); }
    let f = hold(&mut t, 0, "Chrome Mox");
    t.0.act(0, Action::Cast(f, 0));
    assert!(there(&t, 0, "Chrome Mox") == 1 && !can_pay(&t, 0, "{1}"));
    // Mox Diamond: a land, not a card that is one on its other side; without one it goes to the graveyard and has never entered
    let mut t = start();
    for c in ["Forest", "Island"] { hold(&mut t, 0, c); }
    let f = hold(&mut t, 0, "Mox Diamond");
    t.0.act(0, Action::Cast(f, 0));
    assert!(there(&t, 0, "Mox Diamond") == 1 && t.0.pl[0].hand.len() == 1 && t.0.pl[0].gy.len() == 1 && can_pay(&t, 0, "{R}"));
    let mut t = start();
    hold(&mut t, 0, "Sol Ring");
    let f = hold(&mut t, 0, "Mox Diamond");
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!((there(&t, 0, "Mox Diamond"), in_gy(&t, 0, "Mox Diamond"), t.0.pl[0].entered), (0, 1, 0));
}
#[test]
fn the_caverns_for_those_who_wait() {
    let mut t = start();
    t.0.turn = 0;
    for p in 0..2 { for c in ["Gemstone Caverns", "Forest", "Blasphemous Act"] { hold(&mut t, p, c); } }
    t.0.lucky();
    assert_eq!((there(&t, 0, "Gemstone Caverns"), there(&t, 1, "Gemstone Caverns"), t.0.pl[1].hand.len(), t.0.pl[1].gone.len()), (0, 1, 1, 1));
    assert!(can_pay(&t, 1, "{R}"));
    on(&mut t, 0, "Gemstone Caverns");
    assert!(can_pay(&t, 0, "{1}") && !can_pay(&t, 0, "{R}"));
}
#[test]
fn cavern_for_humans_only() {
    let mut t = start();
    on(&mut t, 0, "Cavern of Souls");
    lands(&mut t, 0, "Plains", 1);
    lands(&mut t, 1, "Island", 2);
    hold(&mut t, 1, "Counterspell");
    t.0.pl[1].life = 3;
    let (a, b) = (hold(&mut t, 0, "Segovian Angel"), hold(&mut t, 0, "Grand Abolisher"));
    assert!(can_cast(&t, 0, b, 0));
    let _ = a;
    t.0.act(0, Action::Cast(b, 0));
    assert_eq!((there(&t, 0, "Grand Abolisher"), in_hand(&t, 1, "Counterspell")), (1, 1));
    for m in &mut t.0.bf { m.tapped = m.card != t.0.db.index["Cavern of Souls"] }
    assert!(!can_pay(&t, 0, "{W}") && !can_cast(&t, 0, From::Hand(0), 0) && can_pay(&t, 0, "{1}"));
}
#[test]
fn starting_town_early_and_late() {
    for (k, tapped) in [(3, false), (4, true)] {
        let mut t = start();
        t.0.stats.turns[0] = k;
        let c = id(&t, "Starting Town");
        t.0.enter(c, 0, 0, 0, false, false, None);
        assert_eq!(t.0.bf[0].tapped, tapped);
    }
    // it isn't your turn at all
    let mut t = start();
    turn_of(&mut t, 1);
    t.0.stats.turns[0] = 1;
    let c = id(&t, "Starting Town");
    t.0.enter(c, 0, 0, 0, false, false, None);
    assert!(t.0.bf[0].tapped);
    t.0.bf[0].tapped = false;
    t.0.pay_now(0, &"{R}".to_string().try_into().unwrap());
    assert_eq!(t.life(0), 39);
}
#[test]
fn an_orchard_gives_somebody_a_spirit() {
    let mut t = start();
    on(&mut t, 0, "Forbidden Orchard");
    let f = hold(&mut t, 0, "Llanowar Elves");
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!((1..4).map(|p| there(&t, p, "Spirit 1/1 colorless")).sum::<usize>(), 1);
    // tapped for something else than mana
    let mut t = start();
    let o = on(&mut t, 0, "Forbidden Orchard");
    let i = t.0.idx(o).unwrap();
    t.0.bf[i].tapped = true;
    t.0.settle();
    assert_eq!((1..4).map(|p| there(&t, p, "Spirit 1/1 colorless")).sum::<usize>(), 0);
}
#[test]
fn the_world_tree() {
    let mut t = start();
    let c = id(&t, "The World Tree");
    let w = t.0.enter(c, 0, 0, 0, false, false, None);
    assert!(perm(&t, w).tapped);
    lands(&mut t, 0, "Plains", 4);
    assert!(!can_pay(&t, 0, "{U}"));
    lands(&mut t, 0, "Plains", 1);
    assert!(can_pay(&t, 0, "{U}{B}{R}{G}{W}") && !can_pay(&t, 0, "{6}"));
    t.0.untap(w);
    t.0.pl[0].pool = [2; 6];
    t.0.act(0, Action::Ability(w, 0, 0));
    assert_eq!((there(&t, 0, "Birgi, God of Storytelling"), there(&t, 0, "The World Tree")), (1, 0));
}

// ---- the rest
#[test]
fn boseiju_from_hand() {
    let mut t = start();
    on(&mut t, 1, "Sol Ring");
    lands(&mut t, 0, "Forest", 1);
    hold(&mut t, 0, "Boseiju, Who Endures");
    assert!(!t.0.legal(0, Action::HandAbility(0, 0)));
    on(&mut t, 0, "Kutzil, Malamet Exemplar");
    assert!(t.0.legal(0, Action::HandAbility(0, 0)), "{{1}} less for each legendary creature");
    let had = t.0.bf.iter().filter(|m| m.ctrl == 1 && m.types & LAND != 0).count();
    // (an ability: a counterspell doesn't help)
    lands(&mut t, 1, "Island", 2);
    hold(&mut t, 1, "Counterspell");
    t.0.act(0, Action::HandAbility(0, 0));
    assert_eq!((there(&t, 1, "Sol Ring"), in_gy(&t, 0, "Boseiju, Who Endures")), (0, 1));
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 1 && m.types & LAND != 0).count(), had + 3, "a land with a basic land type");
    let mut t = start();
    lands(&mut t, 0, "Forest", 2);
    lands(&mut t, 1, "Island", 1);
    hold(&mut t, 0, "Boseiju, Who Endures");
    assert!(!t.0.legal(0, Action::HandAbility(0, 0)), "a basic land is no target");
}
#[test]
fn jeskas_will_with_and_without_a_commander() {
    let mut t = start();
    for _ in 0..5 { hold(&mut t, 2, "Sol Ring"); }
    hold(&mut t, 1, "Sol Ring");
    let f = hold(&mut t, 0, "Jeska's Will");
    t.0.pl[0].pool = [0, 0, 0, 3, 0, 0];
    assert!(can_cast(&t, 0, f, 1) && can_cast(&t, 0, f, 2) && !can_cast(&t, 0, f, 3));
    on(&mut t, 0, "Lathliss, Dragon Queen");
    assert!(can_cast(&t, 0, f, 3));
    t.0.act(0, Action::Cast(f, 3));
    assert_eq!((t.0.pl[0].pool[3], t.0.pl[0].exile.len()), (5, 3));
    t.0.finish_turn();
    assert!(t.0.pl[0].exile.is_empty());
}
#[test]
fn the_saga_of_urza() {
    let mut t = start();
    hold(&mut t, 0, "Urza's Saga");
    t.0.act(0, Action::Land(From::Hand(0)));
    let s = t.0.bf[0].id;
    t.0.untap(s);
    assert!(can_pay(&t, 0, "{1}") && !t.0.legal(0, Action::Ability(s, 0, 0)));
    lands(&mut t, 0, "Forest", 4);
    next_turn(&mut t, 0);
    assert!(t.0.legal(0, Action::Ability(s, 0, 0)));
    t.0.act(0, Action::Ability(s, 0, 0));
    on(&mut t, 0, "Sol Ring");
    let k = t.0.bf.iter().find(|m| m.types & CREATURE != 0).unwrap().id;
    assert_eq!(t.pt(k), (2, 2), "itself and the Ring");
    // chapter III: once more in answer, then a card for {0} or {1}
    next_turn(&mut t, 0);
    assert_eq!((there(&t, 0, "Construct 0/0"), there(&t, 0, "Urza's Saga"), in_gy(&t, 0, "Urza's Saga")), (2, 0, 1), "{:?}", t.0.log);
    assert!(said(&t, "searches") || t.0.bf.iter().filter(|m| m.types & ARTIFACT != 0).count() == 4, "{:?}", t.0.log);
    // what may be found
    let little: Vec<&str> = ["Sol Ring", "Mox Amber", "Mana Vault", "Esper Sentinel", "Arcane Signet", "Forest", "Ponder"].into_iter().filter(|n| t.0.small_cost(id(&t, n))).collect();
    assert_eq!(little, ["Sol Ring", "Mox Amber", "Mana Vault"]);
}
#[test]
fn drain_pays_at_the_next_main_phase() {
    let mut t = start();
    turn_of(&mut t, 1);
    lands(&mut t, 0, "Island", 2);
    for c in ["Carnage Tyrant", "Lathliss, Dragon Queen"] { on(&mut t, 0, c); }
    hold(&mut t, 0, "Mana Drain");
    // (the mana value counts, not what was paid)
    t.0.pl[1].life = 40;
    cast(&mut t, 1, "Blasphemous Act", 0);
    assert_eq!((in_gy(&t, 0, "Mana Drain"), t.0.pl[0].sculpt), (1, 9), "{:?}", t.0.log);
    next_turn(&mut t, 0);
    assert_eq!((t.0.pl[0].pool[5], t.0.pl[0].sculpt), (9, 0));
}
#[test]
fn kutzil_draws_for_what_has_grown() {
    let mut t = start();
    on(&mut t, 0, "Kutzil, Malamet Exemplar");
    let a = on(&mut t, 0, "Carnage Tyrant");
    t.hit(&[(a, 2)]);
    assert_eq!(t.0.pl[0].hand.len(), 0);
    let i = t.0.idx(a).unwrap();
    (t.0.bf[i].counters, t.0.bf[i].tapped) = (1, false);
    t.hit(&[(a, 2)]);
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn voice_brings_two_warriors() {
    let mut t = start();
    let v = on(&mut t, 0, "Voice of Victory");
    t.hit(&[(v, 2)]);
    assert_eq!((t.life(2), there(&t, 0, "Warrior 1/1")), (37, 2));
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    assert_eq!(there(&t, 0, "Warrior 1/1"), 0);
}
#[test]
fn birgi_and_harnfel() {
    let mut t = start();
    on(&mut t, 0, "Birgi, God of Storytelling");
    cast(&mut t, 0, "Llanowar Elves", 0);
    // (cast empties the pool of the test: the mana came as it triggered)
    let f = hold(&mut t, 0, "Llanowar Elves");
    t.0.pl[0].pool = [0, 0, 0, 0, 1, 0];
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!((t.0.pl[0].pool[3], t.0.pl[0].pool_stays), (1, 1));
    let mut t = start();
    let f = hold(&mut t, 0, "Birgi, God of Storytelling");
    t.0.pl[0].pool = [0, 0, 0, 5, 0, 0];
    t.0.act(0, Action::Cast(f, HALF));
    let h = t.0.bf[0].id;
    assert_eq!((there(&t, 0, "Harnfel, Horn of Bounty"), t.0.bf[0].types), (1, ARTIFACT));
    assert!(!t.0.legal(0, Action::Ability(h, 0, 0)));
    hold(&mut t, 0, "Forest");
    t.0.act(0, Action::Ability(h, 0, 0));
    assert_eq!((t.0.pl[0].exile.len(), t.0.pl[0].gy.len()), (2, 1));
}
#[test]
fn probe_for_two_life() {
    let mut t = start();
    let f = hold(&mut t, 0, "Gitaxian Probe");
    assert!(can_cast(&t, 0, f, 0));
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!((t.life(0), t.0.pl[0].hand.len()), (38, 1));
}
#[test]
fn a_revival_is_the_next_card() {
    let mut t = start();
    let f = hold(&mut t, 0, "Noxious Revival");
    assert!(!can_cast(&t, 0, f, 0));
    for c in ["Forest", "Carnage Tyrant"] { let c = id(&t, c); t.0.pl[0].gy.push(c) }
    t.0.act(0, Action::Cast(f, 0));
    t.0.draw(0, 1);
    assert_eq!((in_hand(&t, 0, "Carnage Tyrant"), t.life(0)), (1, 38));
}
#[test]
fn captain_finds_a_small_creature() {
    let mut t = start();
    cast(&mut t, 0, "Ranger-Captain of Eos", 0);
    assert_eq!(t.0.pl[0].hand.len(), 1);
    assert!(t.0.def(t.0.pl[0].hand[0]).mv <= 1 && t.0.def(t.0.pl[0].hand[0]).types & CREATURE != 0);
}
#[test]
fn silence_before_the_last_attack() {
    for blue in [true, false] {
        let mut t = start();
        for q in 2..4 { t.0.pl[q].alive = false }
        t.0.pl[1].life = 6;
        on(&mut t, 0, "Realm-Cloaked Giant");
        lands(&mut t, 0, "Plains", 1);
        hold(&mut t, 0, "Silence");
        if blue { lands(&mut t, 1, "Island", 2); hold(&mut t, 1, "Ponder"); }
        t.0.finish_turn();
        assert!(t.0.over);
        assert_eq!(in_hand(&t, 0, "Silence"), !blue as usize);
    }
}

// ---- a person in the seat
/// The person (seat 0) plays: the titles of the questions, and the options of the first one.
#[test]
fn a_person_is_asked_once_for_seven_cards() {
    let mut t = start();
    on(&mut t, 1, "Smothering Tithe");
    lands(&mut t, 0, "Island", 6);
    t.0.human = Some(Box::new(crate::human::Human::new(0, vec![Move::Pick(vec![1])])));
    t.0.draw(0, 7);
    t.0.settle();
    assert!(!t.0.over, "one question");
    assert_eq!((there(&t, 1, "Treasure"), t.untapped(0)), (6, 4));
    let mut t = start();
    on(&mut t, 1, "Smothering Tithe");
    lands(&mut t, 0, "Island", 6);
    t.0.human = Some(Box::new(crate::human::Human::new(0, vec![])));
    t.0.draw(0, 7);
    t.0.settle();
    let Some(Ask::Pick { title, options, .. }) = &t.0.human.as_ref().unwrap().ask else { panic!() };
    assert!(title.contains("7 times: pay {2}") && options.len() == 4, "{title}");
}
/// Whole games with the deck of these cards in the seat and among the opponents, by the hints and at random: no question that can't be answered, no end that
/// doesn't come. (`COUNT=200`: so many games)
#[test]
fn a_person_plays_with_them() {
    use crate::human::{Auto, Human};
    let n = std::env::var("COUNT").ok().and_then(|x| x.parse().ok()).unwrap_or(6);
    for seed in 0..n {
        let auto = if seed % 3 == 0 { Auto::Hints } else { Auto::Random(Rng(seed + 1)) };
        let mut g = Game::new(start().0.db, set(), &[2, 2, 0, 1], seed + 400);
        g.human = Some(Box::new(Human { auto: Some((auto, vec![])), ..Human::new((seed % 2) as u8, vec![]) }));
        g.mulligans();
        g.play();
        assert!(g.over, "seed {seed}");
        for a in &g.human.as_ref().unwrap().auto.as_ref().unwrap().1 { super::seat::sound(a) }
    }
}

// ================================================================== what replaces an event, what watches it, triggers that happen once more
fn begin() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &["sai".into(), "ghalta".into(), "irenicus".into(), "giada".into()], vec![("events".into(), include_str!("staples_events.json").into())]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("events"), k("events"), k("sai"), k("ghalta")], 7));
    t.0.turn = 5;
    t.0.pl[0].land_drops = 1;
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    t.0.log = Some(vec![]);
    t
}
fn enter(t: &mut T, p: u8, n: &str) -> u32 { let c = id(t, n); let x = t.0.enter(c, p, p, 0, false, false, None); t.0.settle(); x }
fn run(t: &mut T, p: u8, fx: &str) {
    let fx: &'static [Fx] = Vec::leak(serde_json::from_str::<Vec<Fx>>(fx).unwrap());
    let v = t.0.card_view(id(t, "Ponder"), p);
    let mut c = t.0.ctx(p, v);
    t.0.run(fx, &mut c);
    t.0.settle();
}
fn sized(t: &T, n: &str) -> i32 { let c = id(t, n); t.0.bf.iter().find(|m| m.card == c).map_or(-1, |m| m.p) }
fn use_it(t: &mut T, p: u8, x: u32, k: u8, n: i32) { assert!(t.0.legal(p, Action::Ability(x, k, n)), "it can't be used"); t.0.act(p, Action::Ability(x, k, n)); }
fn lives(t: &T) -> [i32; 4] { [0, 1, 2, 3].map(|q| t.0.pl[q].life) }

// ---- life lost
#[test]
fn exquisite_blood_sees_damage_payments_and_effects() {
    let mut t = begin();
    on(&mut t, 0, "Exquisite Blood");
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!((t.life(0), lives(&t)[1..].iter().sum::<i32>()), (43, 117), "{:?}", t.0.log);
    // an opponent pays life
    let mut t = begin();
    on(&mut t, 0, "Exquisite Blood");
    turn_of(&mut t, 1);
    cast(&mut t, 1, "Night's Whisper", 0);
    assert_eq!((t.life(0), t.life(1)), (42, 38));
    // its own player's loss is none
    turn_of(&mut t, 0);
    cast(&mut t, 0, "Night's Whisper", 0);
    assert_eq!(t.life(0), 40);
}
#[test]
fn blood_and_tenacity_drain_everybody() {
    let mut t = begin();
    on(&mut t, 0, "Exquisite Blood");
    on(&mut t, 0, "Enduring Tenacity");
    t.0.gain(0, 1);
    t.0.settle();
    assert!(t.0.over && t.0.pl[0].alive, "{:?}", lives(&t));
    assert!(!said(&t, "trigger limit"));
    // however much life there is
    let mut t = begin();
    on(&mut t, 0, "Exquisite Blood");
    on(&mut t, 0, "Enduring Tenacity");
    for q in &mut t.0.pl[1..] { q.life = 5000 }
    t.0.gain(0, 1);
    t.0.settle();
    assert!(t.0.over && !said(&t, "trigger limit"));
}
#[test]
fn a_player_who_cannot_lose_ends_the_drain_quietly() {
    let mut t = begin();
    on(&mut t, 0, "Bloodthirsty Conqueror");
    on(&mut t, 0, "Enduring Tenacity");
    // its player's opponents can't lose: Abyssal Persecutor under their own Conqueror's player
    on(&mut t, 0, "Abyssal Persecutor");
    t.0.any |= Any::of(&t.0.db.cards[id(&t, "Abyssal Persecutor") as usize]);
    t.0.gain(0, 3);
    t.0.settle();
    assert!(!t.0.over);
    assert!(!said(&t, "trigger limit"), "it runs on");
}
#[test]
fn conqueror_gains_what_is_lost() {
    let mut t = begin();
    on(&mut t, 0, "Bloodthirsty Conqueror");
    turn_of(&mut t, 2);
    let v = t.0.card_view(id(&t, "Lightning Bolt"), 3);
    t.0.dmg_player(2, 4, &v, false);
    t.0.settle();
    assert_eq!((t.life(0), t.life(2)), (44, 36));
}
#[test]
fn bloodletter_doubles_only_in_its_own_turn() {
    let mut t = begin();
    on(&mut t, 0, "Bloodletter of Aclazotz");
    run(&mut t, 0, r#"[{"do": "lose_life", "n": 3, "who": "opps"}]"#);
    assert_eq!(lives(&t), [40, 34, 34, 34]);
    // the damage is what it was
    let v = t.0.card_view(id(&t, "Lightning Bolt"), 0);
    t.0.dmg_player(1, 3, &v, false);
    assert_eq!((t.life(1), t.0.pl[1].dmg_turn), (28, 3));
    turn_of(&mut t, 1);
    run(&mut t, 0, r#"[{"do": "lose_life", "n": 3, "who": "players"}]"#);
    assert_eq!(lives(&t), [37, 25, 31, 31]);
}
#[test]
fn mindcrank_mills_and_ascension_drains_in_a_circle() {
    let mut t = begin();
    on(&mut t, 0, "Mindcrank");
    let n = t.0.pl[2].library.len();
    run(&mut t, 0, r#"[{"do": "lose_life", "n": 4, "who": "opps"}]"#);
    assert_eq!((t.0.pl[2].library.len(), t.0.pl[2].gy.len()), (n - 4, 4));
    // with a finished Ascension each card costs two life
    let a = on(&mut t, 0, "Bloodchief Ascension");
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].charge = 3;
    run(&mut t, 0, r#"[{"do": "lose_life", "n": 1, "who": "opps"}]"#);
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn ascension_counts_two_life_of_one_opponent() {
    for (n, k) in [(1, 0), (2, 1)] {
        let mut t = begin();
        let a = on(&mut t, 0, "Bloodchief Ascension");
        turn_of(&mut t, 2);
        run(&mut t, 0, &format!(r#"[{{"do": "lose_life", "n": {n}, "who": "opps"}}]"#));
        t.0.end_turn();
        assert_eq!(perm(&t, a).charge, k, "{n} life");
    }
    // less than three counters: nothing happens to a card that is discarded
    let mut t = begin();
    let a = on(&mut t, 0, "Bloodchief Ascension");
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].charge = 2;
    hold(&mut t, 1, "Ponder");
    run(&mut t, 0, r#"[{"do": "discard", "who": "opps"}]"#);
    assert_eq!(lives(&t), [40; 4]);
    t.0.bf[i].charge = 3;
    hold(&mut t, 1, "Ponder");
    run(&mut t, 0, r#"[{"do": "discard", "who": "opps"}]"#);
    assert_eq!(lives(&t), [42, 38, 40, 40]);
}
#[test]
fn yshtola_draws_after_four_life_of_anybody() {
    let mut t = begin();
    on(&mut t, 0, "Y'shtola, Night's Blessed");
    turn_of(&mut t, 2);
    run(&mut t, 2, r#"[{"do": "lose_life", "n": 3, "who": "you"}]"#);
    t.0.end_turn();
    assert_eq!(t.0.pl[0].hand.len(), 0);
    let mut t = begin();
    on(&mut t, 0, "Y'shtola, Night's Blessed");
    run(&mut t, 0, r#"[{"do": "lose_life", "n": 4, "who": "you"}]"#);
    t.0.end_turn();
    assert_eq!(t.0.pl[0].hand.len(), 1);
    // spells of three mana or more
    let mut t = begin();
    on(&mut t, 0, "Y'shtola, Night's Blessed");
    cast(&mut t, 0, "Night's Whisper", 0);
    assert_eq!(lives(&t), [38, 40, 40, 40]);
    cast(&mut t, 0, "Cultivate", 0);
    assert_eq!(lives(&t), [40, 38, 38, 38]);
}
#[test]
fn valgavoth_looks_at_the_first_loss_in_their_own_turn() {
    let mut t = begin();
    let v = on(&mut t, 0, "Valgavoth, Harrower of Souls");
    turn_of(&mut t, 1);
    run(&mut t, 0, r#"[{"do": "lose_life", "n": 1, "who": "opps"}]"#);
    assert_eq!((perm(&t, v).counters, t.0.pl[0].hand.len()), (1, 1), "only the active player");
    run(&mut t, 0, r#"[{"do": "lose_life", "n": 1, "who": "opps"}]"#);
    assert_eq!(perm(&t, v).counters, 1, "only the first time");
}

// ---- triggers once more
#[test]
fn throne_doubles_other_creatures_of_its_type() {
    let mut t = begin();
    on(&mut t, 0, "Talrand, Sky Summoner");
    on(&mut t, 0, "Roaming Throne");
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(there(&t, 0, "Drake 2/2"), 2);
    // two of them: three times, not four
    on(&mut t, 0, "Roaming Throne");
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(there(&t, 0, "Drake 2/2"), 5);
    // a Goblin isn't a Wizard, and somebody else's Wizard isn't ours
    on(&mut t, 0, "Zo-Zu the Punisher");
    on(&mut t, 1, "Talrand, Sky Summoner");
    turn_of(&mut t, 1);
    enter(&mut t, 1, "Forest");
    assert_eq!(t.life(1), 38);
    cast(&mut t, 1, "Ponder", 0);
    assert_eq!(there(&t, 1, "Drake 2/2"), 1);
}
#[test]
fn prodigy_doubles_wizards_but_not_itself() {
    let mut t = begin();
    let h = on(&mut t, 0, "Harmonic Prodigy");
    on(&mut t, 0, "Talrand, Sky Summoner");
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!((there(&t, 0, "Drake 2/2"), t.pt(h)), (2, (2, 4)));
}
#[test]
fn delney_looks_at_power() {
    let mut t = begin();
    on(&mut t, 0, "Delney, Streetwise Lookout");
    let w = on(&mut t, 0, "Talrand, Sky Summoner");
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(there(&t, 0, "Drake 2/2"), 2);
    let i = t.0.idx(w).unwrap();
    t.0.bf[i].counters = 1;
    t.0.refresh();
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(there(&t, 0, "Drake 2/2"), 3);
    // small ones aren't blocked by big ones
    let b = on(&mut t, 1, "Realm-Cloaked Giant");
    let (d, g) = (t.0.bf.iter().find(|m| m.card == id(&t, "Drake 2/2")).unwrap().id, on(&mut t, 1, "Birds of Paradise"));
    assert!(!t.0.may_block(perm(&t, b), perm(&t, d)));
    assert!(t.0.may_block(perm(&t, g), perm(&t, d)));
}
#[test]
fn annie_deals_five_and_doubles_legends() {
    let mut t = begin();
    on(&mut t, 0, "Talrand, Sky Summoner");
    on(&mut t, 1, "Rampaging Baloths");
    let c = id(&t, "Annie Joins Up");
    t.0.bf.iter_mut().filter(|m| m.ctrl == 1).for_each(|m| m.dmg = 1);
    t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.settle();
    assert_eq!(there(&t, 1, "Rampaging Baloths"), 0);
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!(there(&t, 0, "Drake 2/2"), 2);
    // Blood Artist is no legend
    on(&mut t, 0, "Blood Artist");
    let x = on(&mut t, 1, "Llanowar Elves");
    let i = t.0.idx(x).unwrap();
    t.0.kill(i);
    assert_eq!(t.life(0), 41);
}
#[test]
fn isshin_doubles_attacks_and_teysa_deaths() {
    let mut t = begin();
    on(&mut t, 0, "Isshin, Two Heavens as One");
    let w = on(&mut t, 0, "Goblin Wardriver");
    let e = on(&mut t, 0, "Llanowar Elves");
    t.hit(&[(w, 1), (e, 1)]);
    assert_eq!(t.life(1), 40 - 2 - 3, "{:?}", t.0.log);
    let mut t = begin();
    let y = on(&mut t, 0, "Teysa Karlov");
    on(&mut t, 0, "Blood Artist");
    let x = on(&mut t, 1, "Llanowar Elves");
    let i = t.0.idx(x).unwrap();
    t.0.kill(i);
    assert_eq!(t.life(0), 42);
    // she counts deaths at the same moment as her own
    let ids: Vec<u32> = t.0.bf.iter().filter(|m| m.types & CREATURE != 0).map(|m| m.id).collect();
    assert!(ids.contains(&y));
    t.0.leave_together(&ids, How::Destroy);
    t.0.settle();
    assert_eq!(t.life(0), 46);
    // Isshin has nothing to do with deaths
    let mut t = begin();
    on(&mut t, 0, "Isshin, Two Heavens as One");
    on(&mut t, 0, "Blood Artist");
    let x = on(&mut t, 1, "Llanowar Elves");
    let i = t.0.idx(x).unwrap();
    t.0.kill(i);
    assert_eq!(t.life(0), 41);
}
#[test]
fn greenwarden_doubles_landfall_and_digs_up_lands() {
    let mut t = begin();
    on(&mut t, 0, "Ancient Greenwarden");
    on(&mut t, 0, "Rampaging Baloths");
    let f = id(&t, "Forest");
    t.0.pl[0].gy.push(f);
    assert!(t.0.legal(0, Action::Land(From::Gy(0))));
    t.0.act(0, Action::Land(From::Gy(0)));
    assert_eq!((there(&t, 0, "Forest"), there(&t, 0, "Beast 4/4")), (1, 2), "{:?}", t.0.log);
    // a creature that enters is no land; the opponents play none from there
    enter(&mut t, 0, "Llanowar Elves");
    assert_eq!(there(&t, 0, "Beast 4/4"), 2);
    t.0.pl[1].gy.push(f);
    t.0.pl[1].land_drops = 1;
    assert!(!t.0.legal(1, Action::Land(From::Gy(0))));
}

// ---- cards drawn
#[test]
fn two_doublers_make_four_cards_but_the_first_of_the_draw_step_is_one() {
    let mut t = begin();
    on(&mut t, 0, "Teferi's Ageless Insight");
    t.0.draw(0, 1);
    assert_eq!(t.0.pl[0].hand.len(), 2);
    on(&mut t, 0, "Alhammarret's Archive");
    t.0.draw(0, 2);
    assert_eq!(t.0.pl[0].hand.len(), 10);
    t.0.pl[0].hand.clear();
    next_turn(&mut t, 0);
    assert_eq!(t.0.pl[0].hand.len(), 1);
    // and life twice
    t.0.gain(0, 3);
    assert_eq!(t.life(0), 46);
}
#[test]
fn narset_lets_opponents_draw_one_card() {
    let mut t = begin();
    on(&mut t, 0, "Narset, Parter of Veils");
    on(&mut t, 1, "Alhammarret's Archive");
    t.0.draw(1, 3);
    assert_eq!(t.0.pl[1].hand.len(), 1);
    t.0.draw(0, 3);
    assert_eq!(t.0.pl[0].hand.len(), 3);
    // -2: a noncreature, nonland card
    let n = t.0.bf[0].id;
    t.0.bf[0].charge = 5;
    t.0.pl[0].hand.clear();
    let (p, e) = (id(&t, "Ponder"), id(&t, "Llanowar Elves"));
    t.0.pl[0].library.extend([p, e, e, e]);
    use_it(&mut t, 0, n, 0, 0);
    assert_eq!((in_hand(&t, 0, "Ponder"), t.0.pl[0].hand.len(), perm(&t, n).charge), (1, 1, 3));
}
#[test]
fn maniac_wins_with_an_empty_library() {
    let mut t = begin();
    on(&mut t, 0, "Laboratory Maniac");
    t.0.pl[0].library.truncate(1);
    t.0.draw(0, 1);
    t.0.settle();
    assert!(!t.0.over);
    t.0.draw(0, 1);
    t.0.settle();
    assert!(t.0.over && t.0.pl[0].alive);
    // without him that is a loss
    let mut t = begin();
    t.0.pl[0].library.clear();
    t.0.draw(0, 1);
    t.0.settle();
    assert!(!t.0.pl[0].alive);
}
#[test]
fn bowmasters_shoot_for_every_card_but_the_first_of_a_draw_step() {
    let mut t = begin();
    on(&mut t, 0, "Orcish Bowmasters");
    next_turn(&mut t, 1);
    assert_eq!(there(&t, 0, "Orc Army 0/0"), 0);
    t.0.draw(1, 2);
    t.0.settle();
    assert_eq!((there(&t, 0, "Orc Army 0/0"), sized(&t, "Orc Army 0/0")), (1, 2));
    assert_eq!(t.0.pl[1..].iter().map(|q| 40 - q.life).sum::<i32>(), 2);
    // in somebody else's turn the first card counts, too; one's own never
    next_turn(&mut t, 2);
    t.0.draw(1, 1);
    t.0.draw(0, 1);
    t.0.settle();
    assert_eq!(sized(&t, "Orc Army 0/0"), 3);
}
#[test]
fn bowmasters_come_in_answer_to_a_draw_spell() {
    let mut t = begin();
    lands(&mut t, 2, "Swamp", 2);
    hold(&mut t, 2, "Orcish Bowmasters");
    turn_of(&mut t, 1);
    cast(&mut t, 1, "Ponder", 0);
    assert_eq!(there(&t, 2, "Orcish Bowmasters"), 1, "{:?}", t.0.log);
    assert_eq!(sized(&t, "Orc Army 0/0"), 2);
}
#[test]
fn trouble_in_pairs_counts_to_two() {
    let mut t = begin();
    on(&mut t, 0, "Trouble in Pairs");
    turn_of(&mut t, 1);
    t.0.draw(1, 3);
    t.0.settle();
    assert_eq!(t.0.pl[0].hand.len(), 1);
    cast(&mut t, 1, "Ponder", 0);
    assert_eq!(t.0.pl[0].hand.len(), 1);
    cast(&mut t, 1, "Ponder", 0);
    assert_eq!(t.0.pl[0].hand.len(), 2);
    let (a, b) = (on(&mut t, 1, "Llanowar Elves"), on(&mut t, 1, "Birds of Paradise"));
    t.0.pl[0].hand.clear();
    t.hit(&[(a, 0), (b, 2)]);
    assert_eq!(t.0.pl[0].hand.len(), 0, "one creature each");
    for m in &mut t.0.bf { m.tapped = false }
    t.hit(&[(a, 0), (b, 0)]);
    assert_eq!(t.0.pl[0].hand.len(), 1);
    // an extra turn of an opponent doesn't happen, one of its own does
    t.0.extra_turns = vec![1];
    t.0.end_turn();
    assert_eq!(t.0.active, 2);
    t.0.extra_turns = vec![0];
    t.0.end_turn();
    assert_eq!(t.0.active, 0);
}
#[test]
fn tataru_makes_one_treasure_a_turn_for_a_card_out_of_turn() {
    let mut t = begin();
    enter(&mut t, 0, "Tataru Taru");
    assert_eq!(t.0.pl[0].hand.len(), 1);
    assert_eq!(t.0.pl[1..].iter().map(|q| q.hand.len()).sum::<usize>(), 1);
    assert_eq!(there(&t, 0, "Treasure"), 1);
    assert!(t.0.bf.iter().filter(|m| m.card == id(&t, "Treasure")).all(|m| m.tapped));
    next_turn(&mut t, 1);
    t.0.draw(1, 2);
    t.0.settle();
    assert_eq!(there(&t, 0, "Treasure"), 1, "their own turn");
    t.0.draw(2, 2);
    t.0.settle();
    assert_eq!(there(&t, 0, "Treasure"), 2, "once each turn");
}

// ---- counters
#[test]
fn doubling_season_doubles_what_effects_put_and_what_enters() {
    let mut t = begin();
    on(&mut t, 0, "Doubling Season");
    let e = on(&mut t, 0, "Elspeth, Sun's Champion");
    assert_eq!(perm(&t, e).charge, 8);
    use_it(&mut t, 0, e, 0, 0);
    assert_eq!((perm(&t, e).charge, there(&t, 0, "Soldier 1/1")), (9, 6), "a cost isn't doubled");
    let s = t.0.bf.iter().find(|m| m.card == id(&t, "Soldier 1/1")).unwrap().id;
    let i = t.0.idx(s).unwrap();
    t.0.add_counters(i, 1);
    assert_eq!(perm(&t, s).counters, 2);
    // -1/-1 counters on its own, whoever puts them; not on others
    let (a, b) = (on(&mut t, 0, "Rampaging Baloths"), on(&mut t, 1, "Rampaging Baloths"));
    for x in [a, b] { let i = t.0.idx(x).unwrap(); t.0.put_minus(i, 1, 1) }
    assert_eq!((perm(&t, a).counters, perm(&t, b).counters), (-2, -1));
    // a Saga enters with two lore counters, both chapters happen, and then it gets one each turn
    on(&mut t, 1, "Sol Ring");
    let g = enter(&mut t, 0, "Binding the Old Gods");
    assert_eq!((perm(&t, g).charge, there(&t, 0, "Forest")), (2, 1), "{:?}", t.0.log);
    assert!(there(&t, 1, "Sol Ring") + there(&t, 1, "Rampaging Baloths") < 2);
}
#[test]
fn talent_grows_warded_and_doubles_everything_you_put() {
    let mut t = begin();
    let c = on(&mut t, 0, "Innkeeper's Talent");
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.phase = Phase::Combat;
    t.0.combats(Some(vec![]));
    t.0.phase = Phase::Main1;
    let v = t.0.card_view(id(&t, "Forest"), 0);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    assert_eq!(perm(&t, e).counters, 1);
    let i = t.0.idx(e).unwrap();
    assert!(t.0.ward_of(i).is_none());
    t.0.pl[0].pool = [9; 6];
    use_it(&mut t, 0, c, 0, 0);
    assert_eq!(t.0.ward_of(i).map(|w| w.g), Some(1));
    t.0.add_counters(i, 1);
    assert_eq!(perm(&t, e).counters, 2, "level 2 doubles nothing");
    t.0.pl[0].pool = [9; 6];
    use_it(&mut t, 0, c, 1, 0);
    t.0.add_counters(i, 1);
    assert_eq!(perm(&t, e).counters, 4);
    // loyalty as a cost as well
    let w = on(&mut t, 0, "Elspeth, Sun's Champion");
    assert_eq!(perm(&t, w).charge, 8);
    use_it(&mut t, 0, w, 0, 0);
    assert_eq!(perm(&t, w).charge, 10);
}
#[test]
fn earth_crystal_doubles_plus_counters_on_creatures() {
    let mut t = begin();
    let c = on(&mut t, 0, "The Earth Crystal");
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.pl[0].pool = [0, 0, 0, 0, 6, 0];
    use_it(&mut t, 0, c, 0, 0);
    assert_eq!(perm(&t, e).counters, 4);
    let p = on(&mut t, 0, "Elspeth, Sun's Champion");
    assert_eq!(perm(&t, p).charge, 4);
    let f = hold(&mut t, 0, "Rampaging Baloths");
    assert_eq!(t.0.spell_cost(0, id(&t, "Rampaging Baloths"), f, 0).g, 3);
}
#[test]
fn terrasymbiosis_draws_once_a_turn() {
    let mut t = begin();
    on(&mut t, 0, "Terrasymbiosis");
    let e = on(&mut t, 0, "Llanowar Elves");
    let i = t.0.idx(e).unwrap();
    t.0.add_counters(i, 3);
    t.0.settle();
    assert_eq!(t.0.pl[0].hand.len(), 3);
    t.0.add_counters(i, 3);
    t.0.settle();
    assert_eq!(t.0.pl[0].hand.len(), 3);
}

// ---- tokens
#[test]
fn taq_took_xorn_and_elspeth_make_more_tokens() {
    let mut t = begin();
    on(&mut t, 0, "Ojer Taq, Deepest Foundation");
    run(&mut t, 0, r#"[{"do": "token", "name": "Soldier 1/1", "n": 2}, {"do": "token", "name": "Treasure"}]"#);
    assert_eq!((there(&t, 0, "Soldier 1/1"), there(&t, 0, "Treasure")), (6, 1));
    let mut t = begin();
    on(&mut t, 0, "Peregrin Took");
    run(&mut t, 0, r#"[{"do": "token", "name": "Soldier 1/1", "n": 3}]"#);
    assert_eq!((there(&t, 0, "Soldier 1/1"), there(&t, 0, "Food")), (3, 1), "one more for all of them");
    run(&mut t, 0, r#"[{"do": "token", "name": "Food"}]"#);
    assert_eq!(there(&t, 0, "Food"), 3);
    let k = t.0.bf[0].id;
    use_it(&mut t, 0, k, 0, 0);
    assert_eq!((there(&t, 0, "Food"), t.0.pl[0].hand.len()), (0, 1));
    let mut t = begin();
    on(&mut t, 0, "Xorn");
    on(&mut t, 0, "Doubling Season");
    run(&mut t, 0, r#"[{"do": "token", "name": "Treasure", "n": 2}, {"do": "token", "name": "Soldier 1/1"}]"#);
    assert_eq!((there(&t, 0, "Treasure"), there(&t, 0, "Soldier 1/1")), (6, 2), "one more, then all of them twice");
    let mut t = begin();
    let e = on(&mut t, 0, "Elspeth, Storm Slayer");
    use_it(&mut t, 0, e, 0, 0);
    assert_eq!((there(&t, 0, "Soldier 1/1"), perm(&t, e).charge), (2, 6));
    next_turn(&mut t, 0);
    use_it(&mut t, 0, e, 1, 0);
    assert_eq!(t.pt(t.0.bf[1].id), (2, 2));
    assert!(t.0.bf[1].kw & FLYING != 0);
    next_turn(&mut t, 1);
    assert!(t.0.bf[1].kw & FLYING != 0);
    next_turn(&mut t, 0);
    t.0.refresh();
    assert!(t.0.bf[1].kw & FLYING == 0);
    on(&mut t, 1, "Llanowar Elves");
    assert!(!t.0.legal(0, Action::Ability(e, 2, 0)));
    on(&mut t, 1, "Rampaging Baloths");
    use_it(&mut t, 0, e, 2, 0);
    assert_eq!((there(&t, 1, "Rampaging Baloths"), there(&t, 1, "Llanowar Elves")), (0, 1));
}
#[test]
fn taq_returns_as_a_temple_and_turns_back_after_an_attack() {
    let mut t = begin();
    let x = on(&mut t, 0, "Ojer Taq, Deepest Foundation");
    let i = t.0.idx(x).unwrap();
    t.0.kill(i);
    let z = t.0.bf.iter().find(|m| m.card == id(&t, "Temple of Civilization")).expect("the Temple");
    assert!(z.tapped);
    let z = z.id;
    t.0.untap(z);
    t.0.pl[0].pool = [9; 6];
    assert!(!t.0.legal(0, Action::Ability(z, 0, 0)));
    t.0.pl[0].raiders = 3;
    use_it(&mut t, 0, z, 0, 0);
    assert_eq!(there(&t, 0, "Ojer Taq, Deepest Foundation"), 1);
    // exiled he stays away
    let i = t.0.idx(z).unwrap();
    t.0.leave(i, How::Exile);
    t.0.settle();
    assert_eq!(there(&t, 0, "Temple of Civilization"), 0);
}

// ---- searches
#[test]
fn agent_takes_what_an_opponent_finds() {
    let mut t = begin();
    on(&mut t, 0, "Opposition Agent");
    turn_of(&mut t, 1);
    cast(&mut t, 1, "Cultivate", 0);
    assert_eq!((t.0.pl[1].hand.len(), t.0.bf.iter().filter(|m| m.ctrl == 1).count()), (0, 0));
    assert_eq!(t.0.pl[0].exile.len(), 2);
    assert!(t.0.pl[0].exile.iter().all(|e| t.0.def(e.card).types & BASIC != 0));
    cast(&mut t, 1, "Entomb", 0);
    assert_eq!((t.0.pl[0].exile.len(), t.0.pl[1].gy.len()), (3, 2));
    // its player may play them with any mana, a land for the turn
    turn_of(&mut t, 0);
    let k = t.0.pl[0].exile.iter().position(|e| t.0.def(e.card).types & BASIC != 0).unwrap();
    t.0.act(0, Action::Land(From::Exile(k)));
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0).count(), 1);
    // its own searches are its own
    cast(&mut t, 0, "Trinket Mage", 0);
    assert_eq!(in_hand(&t, 0, "Sol Ring"), 1);
}
#[test]
fn a_spell_that_the_agent_took_costs_any_mana() {
    let mut t = begin();
    on(&mut t, 0, "Opposition Agent");
    turn_of(&mut t, 1);
    cast(&mut t, 1, "Worldly Tutor", 0);
    let e = t.0.pl[0].exile[0].clone();
    assert!(e.any && e.owner == 1);
    let d = t.0.def(e.card);
    turn_of(&mut t, 0);
    t.0.pl[0].pool = [0, 0, 0, 0, 0, d.mv];
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)), "{}", d.name);
}
#[test]
fn agent_and_archivist_wait_for_a_search() {
    for n in ["Opposition Agent", "Archivist of Oghma"] {
        let mut t = begin();
        lands(&mut t, 2, "Swamp", 2);
        lands(&mut t, 2, "Plains", 2);
        hold(&mut t, 2, n);
        turn_of(&mut t, 1);
        cast(&mut t, 1, "Ponder", 0);
        assert_eq!(there(&t, 2, n), 0);
        let f = on(&mut t, 1, "Evolving Wilds");
        use_it(&mut t, 1, f, 0, 0);
        assert_eq!(there(&t, 2, n), 1, "{n}: {:?}", t.0.log);
        if n == "Archivist of Oghma" { assert_eq!((t.life(2), t.0.pl[2].hand.len()), (41, 1)) } else { assert_eq!(t.0.pl[2].exile.len(), 1) }
    }
}

// ---- entering
#[test]
fn lands_enter_untapped_with_spelunking() {
    for n in ["Spelunking", "The Wandering Minstrel"] {
        let mut t = begin();
        on(&mut t, 0, n);
        let c = id(&t, "Bojuka Bog");
        let b = t.0.enter(c, 0, 0, 0, false, false, None);
        assert!(!perm(&t, b).tapped);
        let f = id(&t, "Forest");
        let b = t.0.enter(f, 0, 0, 0, true, false, None);
        assert!(!perm(&t, b).tapped);
        let s = id(&t, "Steam Vents");
        t.0.enter(s, 0, 0, 0, false, false, None);
        assert_eq!(t.life(0), 40);
        let b = t.0.enter(c, 1, 1, 0, false, false, None);
        assert!(perm(&t, b).tapped);
    }
    let mut t = begin();
    hold(&mut t, 0, "Forest");
    enter(&mut t, 0, "Spelunking");
    assert_eq!((there(&t, 0, "Forest"), t.0.pl[0].hand.len(), t.life(0)), (1, 1, 40));
}
#[test]
fn minstrel_needs_five_towns() {
    let mut t = begin();
    let m = on(&mut t, 0, "The Wandering Minstrel");
    let e = on(&mut t, 0, "Llanowar Elves");
    lands(&mut t, 0, "Starting Town", 4);
    let v = t.0.card_view(id(&t, "Forest"), 0);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    assert_eq!(there(&t, 0, "Elemental 2/2 of all colours"), 0);
    lands(&mut t, 0, "Starting Town", 1);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    assert_eq!(there(&t, 0, "Elemental 2/2 of all colours"), 1);
    t.0.pl[0].pool = [2, 2, 2, 2, 2, 2];
    use_it(&mut t, 0, m, 0, 0);
    assert_eq!((t.pt(e), t.pt(m)), ((6, 6), (1, 3)));
}
#[test]
fn consuls_tap_and_heal() {
    let mut t = begin();
    on(&mut t, 0, "Authority of the Consuls");
    let c = id(&t, "Llanowar Elves");
    let a = t.0.enter(c, 1, 1, 0, false, false, None);
    let b = t.0.enter(c, 0, 0, 0, false, false, None);
    let r = id(&t, "Sol Ring");
    let r = t.0.enter(r, 1, 1, 0, false, false, None);
    t.0.settle();
    assert_eq!((perm(&t, a).tapped, perm(&t, b).tapped, perm(&t, r).tapped, t.life(0)), (true, false, false, 41));
}
#[test]
fn rhythm_gives_riot_and_safe_creatures() {
    let mut t = begin();
    on(&mut t, 0, "Rhythm of the Wild");
    // the attack wins the game: haste
    let c = id(&t, "Rampaging Baloths");
    (t.0.pl[1].life, t.0.pl[2].alive, t.0.pl[3].alive) = (4, false, false);
    let a = t.0.enter(c, 0, 0, 0, false, false, None);
    assert!(perm(&t, a).kw & HASTE != 0 && perm(&t, a).counters == 0, "{:?}", t.0.log);
    (t.0.pl[1].life, t.0.pl[2].alive, t.0.pl[3].alive) = (40, true, true);
    t.0.phase = Phase::Main2;
    let b = t.0.enter(c, 0, 0, 0, false, false, None);
    assert_eq!(perm(&t, b).counters, 1);
    run(&mut t, 0, r#"[{"do": "token", "name": "Soldier 1/1"}]"#);
    assert_eq!(sized(&t, "Soldier 1/1"), 1);
    // no counterspell
    lands(&mut t, 1, "Island", 2);
    hold(&mut t, 1, "Counterspell");
    t.0.phase = Phase::Main1;
    cast(&mut t, 0, "Kalonian Hydra", 0);
    assert_eq!((there(&t, 0, "Kalonian Hydra"), in_hand(&t, 1, "Counterspell")), (1, 1));
}
#[test]
fn keys_and_crystals_make_spells_cheaper() {
    let mut t = begin();
    let c = id(&t, "Cloud Key");
    // most of the deck's cards are creatures
    let k = t.0.enter(c, 0, 0, 0, false, false, None);
    assert_eq!(perm(&t, k).chosen, CREATURE, "{:?}", t.0.log);
    let (f, b) = (hold(&mut t, 0, "Rampaging Baloths"), id(&t, "Rampaging Baloths"));
    assert_eq!(t.0.spell_cost(0, b, f, 0).g, 3);
    let (f, b) = (hold(&mut t, 0, "Cultivate"), id(&t, "Cultivate"));
    assert_eq!(t.0.spell_cost(0, b, f, 0).g, 2);
    // two for creatures of the type
    on(&mut t, 0, "Urza's Incubator");
    let (f, b) = (hold(&mut t, 0, "Talrand, Sky Summoner"), id(&t, "Talrand, Sky Summoner"));
    assert_eq!(t.0.spell_cost(0, b, f, 0), "{U}{U}".to_string().try_into().unwrap());
    on(&mut t, 0, "The Wind Crystal");
    let (f, b) = (hold(&mut t, 0, "Wrath of God"), id(&t, "Wrath of God"));
    assert_eq!(t.0.spell_cost(0, b, f, 0).g, 1);
    t.0.gain(0, 2);
    assert_eq!(t.life(0), 44);
}
#[test]
fn wind_crystal_lifts_the_team() {
    let mut t = begin();
    let w = on(&mut t, 0, "The Wind Crystal");
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.pl[0].pool = [6, 0, 0, 0, 0, 0];
    use_it(&mut t, 0, w, 0, 0);
    assert!(perm(&t, e).kw & (FLYING | LIFELINK) == FLYING | LIFELINK);
    t.hit(&[(e, 1)]);
    assert_eq!((t.life(0), t.life(1)), (42, 39));
}
#[test]
fn guardian_project_wants_new_names() {
    let mut t = begin();
    on(&mut t, 0, "Guardian Project");
    enter(&mut t, 0, "Llanowar Elves");
    assert_eq!(t.0.pl[0].hand.len(), 1);
    enter(&mut t, 0, "Llanowar Elves");
    assert_eq!(t.0.pl[0].hand.len(), 1);
    let b = id(&t, "Birds of Paradise");
    t.0.pl[0].gy.push(b);
    enter(&mut t, 0, "Birds of Paradise");
    assert_eq!(t.0.pl[0].hand.len(), 1);
    // gone to the graveyard before the trigger resolves
    let c = id(&t, "Rampaging Baloths");
    let x = t.0.enter(c, 0, 0, 0, false, false, None);
    let i = t.0.idx(x).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn map_answers_lands_while_behind() {
    let mut t = begin();
    lands(&mut t, 0, "Plains", 1);
    enter(&mut t, 0, "Archaeomancer's Map");
    assert_eq!(in_hand(&t, 0, "Plains"), 2);
    enter(&mut t, 1, "Forest");
    assert_eq!(there(&t, 0, "Plains"), 1, "not more lands than we have");
    enter(&mut t, 1, "Forest");
    assert_eq!(there(&t, 0, "Plains"), 2);
}

// ---- mana
#[test]
fn high_tide_is_for_every_player_and_one_turn() {
    let mut t = begin();
    lands(&mut t, 0, "Island", 2);
    lands(&mut t, 0, "Forest", 1);
    lands(&mut t, 1, "Island", 1);
    cast(&mut t, 0, "High Tide", 0);
    assert!(can_pay(&t, 0, "{U}{U}{U}{U}{G}") && !can_pay(&t, 0, "{U}{U}{U}{U}{U}"));
    assert!(can_pay(&t, 1, "{U}{U}"));
    t.0.pay_now(0, &"{U}{U}{U}".to_string().try_into().unwrap());
    assert_eq!((t.untapped(0), t.0.pl[0].pool[1]), (1, 1));
    t.0.end_turn();
    assert!(!can_pay(&t, 1, "{U}{U}"));
}
#[test]
fn caged_sun_adds_only_the_chosen_colour() {
    let mut t = begin();
    let s = on(&mut t, 0, "Caged Sun");
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].chosen = 1 << 1;
    lands(&mut t, 0, "Island", 1);
    lands(&mut t, 0, "Steam Vents", 1);
    assert!(can_pay(&t, 0, "{U}{U}{U}{U}"));
    // red from the Vents brings nothing more
    assert!(can_pay(&t, 0, "{U}{U}{R}") && !can_pay(&t, 0, "{U}{U}{U}{R}"));
    let e = on(&mut t, 0, "Llanowar Elves");
    assert!(!can_pay(&t, 0, "{U}{U}{U}{U}{G}{G}") && can_pay(&t, 0, "{U}{U}{U}{U}{G}"));
    let w = on(&mut t, 0, "Talrand, Sky Summoner");
    assert_eq!((t.pt(w), t.pt(e)), ((3, 3), (1, 1)));
}
#[test]
fn badgermole_and_kinnan_add_to_what_is_tapped() {
    let mut t = begin();
    lands(&mut t, 0, "Forest", 1);
    enter(&mut t, 0, "Badgermole Cub");
    let l = t.0.bf[0].id;
    assert_eq!((t.pt(l), perm(&t, l).kw & HASTE != 0), ((1, 1), true));
    // the land is a creature: two green
    assert!(can_pay(&t, 0, "{G}{G}") && !can_pay(&t, 0, "{G}{G}{G}"));
    on(&mut t, 0, "Birds of Paradise");
    assert!(can_pay(&t, 0, "{G}{G}{G}{U}") && !can_pay(&t, 0, "{G}{G}{U}{U}"));
    // it comes back tapped when it dies, and when it is exiled
    for how in [How::Destroy, How::Exile] {
        let mut t = begin();
        lands(&mut t, 0, "Forest", 1);
        enter(&mut t, 0, "Badgermole Cub");
        t.0.leave(0, how);
        t.0.settle();
        let m = t.0.bf.iter().find(|m| m.types & LAND != 0).expect("the land");
        assert!(m.tapped && m.types & CREATURE == 0);
    }
    let mut t = begin();
    lands(&mut t, 0, "Forest", 1);
    enter(&mut t, 0, "Badgermole Cub");
    t.0.leave(0, How::Bounce);
    t.0.settle();
    assert_eq!((there(&t, 0, "Forest"), in_hand(&t, 0, "Forest")), (0, 1));
    // Kinnan: one more of a type that the permanent made, not for lands
    let mut t = begin();
    let k = on(&mut t, 0, "Kinnan, Bonder Prodigy");
    lands(&mut t, 0, "Forest", 1);
    assert!(!can_pay(&t, 0, "{G}{G}"));
    on(&mut t, 0, "Birds of Paradise");
    assert!(can_pay(&t, 0, "{G}{U}{U}") && !can_pay(&t, 0, "{G}{U}{R}"));
    on(&mut t, 0, "Sol Ring");
    assert!(can_pay(&t, 0, "{3}{G}{U}{U}") && !can_pay(&t, 0, "{4}{G}{U}{U}"));
    let (b, h) = (id(&t, "Rampaging Baloths"), id(&t, "Laboratory Maniac"));
    t.0.pl[0].library.extend([h, b, h, h, h]);
    t.0.pl[0].pool = [0, 1, 0, 0, 1, 5];
    use_it(&mut t, 0, k, 0, 0);
    assert_eq!((there(&t, 0, "Rampaging Baloths"), there(&t, 0, "Laboratory Maniac")), (1, 0));
}
#[test]
fn vivi_makes_mana_once_a_turn_and_grows() {
    let mut t = begin();
    let v = on(&mut t, 0, "Vivi Ornitier");
    assert!(!t.0.legal(0, Action::Ability(v, 0, 0)));
    cast(&mut t, 0, "Ponder", 0);
    assert_eq!((t.pt(v), lives(&t)), ((1, 4), [40, 39, 39, 39]));
    cast(&mut t, 0, "Ponder", 0);
    t.0.pl[0].pool = [0; 6];
    use_it(&mut t, 0, v, 0, 0);
    assert_eq!(t.0.pl[0].pool[1] + t.0.pl[0].pool[3], 2);
    assert!(!t.0.legal(0, Action::Ability(v, 0, 0)));
    next_turn(&mut t, 1);
    assert!(!t.0.legal(0, Action::Ability(v, 0, 0)));
}

// ---- graveyards
#[test]
fn konrad_counts_deaths_cards_from_elsewhere_and_cards_that_leave() {
    let mut t = begin();
    let k = on(&mut t, 0, "Syr Konrad, the Grim");
    let e = on(&mut t, 1, "Llanowar Elves");
    let i = t.0.idx(e).unwrap();
    t.0.kill(i);
    assert_eq!(lives(&t), [40, 39, 39, 39], "once for a death, not again for the card");
    hold(&mut t, 1, "Birds of Paradise");
    run(&mut t, 0, r#"[{"do": "discard", "who": "opps"}]"#);
    assert_eq!(lives(&t), [40, 38, 38, 38]);
    // out of his own graveyard, creature cards only
    let (a, b) = (id(&t, "Llanowar Elves"), id(&t, "Ponder"));
    t.0.pl[0].gy = vec![a, a, b];
    t.0.settle();
    t.0.pl[0].gy.clear();
    t.0.settle();
    assert_eq!(lives(&t), [40, 36, 36, 36]);
    t.0.pl[1].gy.clear();
    t.0.settle();
    assert_eq!(lives(&t), [40, 36, 36, 36]);
    t.0.pl[0].pool = [0, 0, 2, 0, 0, 0];
    for q in &mut t.0.pl { q.library.push(b) }
    use_it(&mut t, 0, k, 0, 0);
    assert!((0..4).all(|q| t.0.pl[q].gy.len() == 1));
}
#[test]
fn gitrog_eats_lands_and_draws() {
    let mut t = begin();
    let g = on(&mut t, 0, "The Gitrog Monster");
    lands(&mut t, 0, "Forest", 3);
    t.0.pl[0].hand.clear();
    next_turn(&mut t, 0);
    assert_eq!((there(&t, 0, "Forest"), t.0.pl[0].hand.len(), t.0.pl[0].land_drops), (2, 2, 2));
    // several at once are one card
    let f = id(&t, "Forest");
    t.0.pl[0].library.extend([f, f, f]);
    run(&mut t, 0, r#"[{"do": "mill", "n": 3}]"#);
    assert_eq!(t.0.pl[0].hand.len(), 3);
    // without a land he goes
    t.0.bf.retain(|m| m.id == g);
    next_turn(&mut t, 0);
    assert_eq!(there(&t, 0, "The Gitrog Monster"), 0);
}
#[test]
fn teval_makes_a_zombie_for_cards_that_leave_the_graveyard() {
    let mut t = begin();
    let v = on(&mut t, 0, "Teval, the Balanced Scale");
    let f = id(&t, "Forest");
    t.0.pl[0].library.extend([f, f, f]);
    t.hit(&[(v, 1)]);
    assert_eq!((there(&t, 0, "Forest"), t.0.pl[0].gy.len(), there(&t, 0, "Zombie Druid 2/2")), (1, 2, 1));
    t.0.pl[0].gy.clear();
    t.0.settle();
    assert_eq!(there(&t, 0, "Zombie Druid 2/2"), 2, "once for both");
    t.0.pl[1].gy.push(f);
    t.0.settle();
    t.0.pl[1].gy.clear();
    t.0.settle();
    assert_eq!(there(&t, 0, "Zombie Druid 2/2"), 2);
}
#[test]
fn enduring_cards_return_as_enchantments() {
    let mut t = begin();
    let c = on(&mut t, 0, "Enduring Curiosity");
    let e = on(&mut t, 0, "Llanowar Elves");
    let i = t.0.idx(c).unwrap();
    t.0.kill(i);
    let m = t.0.bf.iter().find(|m| m.card == id(&t, "Enduring Curiosity")).unwrap();
    assert!(m.types & CREATURE == 0 && m.types & ENCHANTMENT != 0);
    t.hit(&[(e, 1)]);
    assert_eq!(t.0.pl[0].hand.len(), 1);
    let mut t = begin();
    on(&mut t, 0, "Enduring Tenacity");
    t.0.gain(0, 4);
    t.0.settle();
    assert_eq!(lives(&t).iter().sum::<i32>(), 160);
}

// ---- the rest
#[test]
fn liliana_draws_eats_and_leaves_one_of_each_type() {
    let mut t = begin();
    let l = on(&mut t, 0, "Liliana, Dreadhorde General");
    use_it(&mut t, 0, l, 0, 0);
    assert_eq!((there(&t, 0, "Zombie 2/2"), perm(&t, l).charge), (1, 7));
    let i = t.0.bf.iter().position(|m| m.card == id(&t, "Zombie 2/2")).unwrap();
    t.0.kill(i);
    assert_eq!(t.0.pl[0].hand.len(), 1);
    lands(&mut t, 1, "Forest", 3);
    on(&mut t, 1, "Sol Ring");
    on(&mut t, 1, "Izzet Signet");
    on(&mut t, 1, "Llanowar Elves");
    on(&mut t, 1, "Rampaging Baloths");
    let i = t.0.idx(l).unwrap();
    (t.0.bf[i].charge, t.0.bf[i].used) = (9, 0);
    use_it(&mut t, 0, l, 2, 0);
    assert_eq!((there(&t, 1, "Forest"), t.0.bf.iter().filter(|m| m.ctrl == 1).count(), there(&t, 1, "Rampaging Baloths")), (1, 3, 1));
}
#[test]
fn white_tree_and_coat_of_arms_and_banner() {
    let mut t = begin();
    on(&mut t, 0, "Flowering of the White Tree");
    let (a, b) = (on(&mut t, 0, "Talrand, Sky Summoner"), on(&mut t, 0, "Llanowar Elves"));
    assert_eq!((t.pt(a), t.pt(b)), ((4, 3), (2, 2)));
    let (i, j) = (t.0.idx(a).unwrap(), t.0.idx(b).unwrap());
    assert!(t.0.ward_of(i).is_some() && t.0.ward_of(j).is_none());
    // Elf Druid, Human Wizard, Merfolk Wizard, Human Wizard of somebody else
    let mut t = begin();
    let e = on(&mut t, 0, "Llanowar Elves");
    let (a, b, c) = (on(&mut t, 0, "Talrand, Sky Summoner"), on(&mut t, 0, "Laboratory Maniac"), on(&mut t, 1, "Harmonic Prodigy"));
    on(&mut t, 0, "Coat of Arms");
    assert_eq!([e, a, b, c].map(|x| t.pt(x)), [(1, 1), (4, 4), (4, 4), (3, 5)]);
    let mut t = begin();
    let a = on(&mut t, 0, "Talrand, Sky Summoner");
    on(&mut t, 0, "Laboratory Maniac");
    on(&mut t, 0, "Llanowar Elves");
    let n = on(&mut t, 0, "Banner of Kinship");
    assert_eq!((perm(&t, n).charge, t.pt(a)), (2, (4, 4)));
}
#[test]
fn hireling_shrinks_with_treasures() {
    let mut t = begin();
    let h = on(&mut t, 0, "Grim Hireling");
    let e = on(&mut t, 0, "Llanowar Elves");
    t.hit(&[(h, 1), (e, 1)]);
    assert_eq!(there(&t, 0, "Treasure"), 2, "once for the player");
    t.0.phase = Phase::Main2;
    on(&mut t, 1, "Zo-Zu the Punisher");
    t.0.pl[0].pool = [0, 0, 1, 0, 0, 0];
    use_it(&mut t, 0, h, 0, 2);
    assert_eq!((there(&t, 1, "Zo-Zu the Punisher"), there(&t, 0, "Treasure")), (0, 0));
}
#[test]
fn heliod_counts_devotion_and_grows_with_life() {
    let mut t = begin();
    let h = on(&mut t, 0, "Heliod, Sun-Crowned");
    assert!(perm(&t, h).types & CREATURE == 0);
    t.0.gain(0, 1);
    t.0.settle();
    let mut n: i32 = t.0.bf.iter().map(|m| m.counters).sum();
    assert_eq!(n, 1);
    on(&mut t, 0, "Flowering of the White Tree");
    on(&mut t, 0, "Elspeth, Sun's Champion");
    assert!(perm(&t, h).types & CREATURE != 0, "1 + 2 + 2");
    let e = on(&mut t, 0, "Llanowar Elves");
    t.0.pl[0].pool = [2, 0, 0, 0, 0, 0];
    use_it(&mut t, 0, h, 0, 0);
    assert!(perm(&t, e).kw & LIFELINK != 0);
    t.hit(&[(e, 1)]);
    n = t.0.bf.iter().map(|m| m.counters).sum();
    assert_eq!(n, 2);
}
#[test]
fn torbran_adds_two_to_red_damage() {
    let mut t = begin();
    on(&mut t, 0, "Torbran, Thane of Red Fell");
    let (r, g) = (t.0.card_view(id(&t, "Lightning Bolt"), 0), t.0.card_view(id(&t, "Rampaging Baloths"), 0));
    t.0.dmg_player(1, 3, &r, false);
    t.0.dmg_player(2, 3, &g, false);
    t.0.dmg_player(0, 3, &r, false);
    assert_eq!(lives(&t), [37, 35, 37, 40]);
    let b = on(&mut t, 1, "Rampaging Baloths");
    let i = t.0.idx(b).unwrap();
    t.0.dmg_perm(i, 1, &r);
    assert_eq!(perm(&t, b).dmg, 3);
    // doubled first: who is dealt it chooses the order
    t.0.pl[0].times = 2;
    t.0.dmg_player(1, 3, &r, false);
    assert_eq!(t.life(1), 35 - 8);
}
#[test]
fn magda_sees_dwarves_tapped_and_finds_dragons() {
    let mut t = begin();
    let m = on(&mut t, 0, "Magda, Brazen Outlaw");
    let d = on(&mut t, 0, "Torbran, Thane of Red Fell");
    let e = on(&mut t, 0, "Llanowar Elves");
    assert_eq!((t.pt(d), t.pt(m)), ((3, 4), (2, 1)));
    t.hit(&[(m, 1), (d, 1), (e, 1)]);
    assert_eq!(there(&t, 0, "Treasure"), 2);
    // tapped for anything else
    t.0.untap(d);
    t.0.settle();
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].tapped = true;
    t.0.settle();
    t.0.settle();
    assert_eq!(there(&t, 0, "Treasure"), 3);
    run(&mut t, 0, r#"[{"do": "token", "name": "Treasure", "n": 2}]"#);
    use_it(&mut t, 0, m, 0, 0);
    assert_eq!(there(&t, 0, "Treasure"), 0);
    assert!(said(&t, "finds"));
}
#[test]
fn marchesa_is_the_monarch_or_makes_assassins() {
    let mut t = begin();
    enter(&mut t, 0, "Queen Marchesa");
    assert_eq!(t.0.monarch, Some(0));
    next_turn(&mut t, 0);
    assert_eq!(there(&t, 0, "Assassin 1/1 deathtouch haste"), 0);
    t.0.monarch = Some(2);
    next_turn(&mut t, 0);
    assert_eq!(there(&t, 0, "Assassin 1/1 deathtouch haste"), 1);
}
#[test]
fn morcant_blights_and_proliferates() {
    let mut t = begin();
    let g = on(&mut t, 1, "Rampaging Baloths");
    let m = enter(&mut t, 0, "High Perfect Morcant");
    assert_eq!(perm(&t, g).counters, -1);
    enter(&mut t, 0, "Llanowar Elves");
    assert_eq!(perm(&t, g).counters, -2);
    enter(&mut t, 0, "Birds of Paradise");
    assert_eq!(perm(&t, g).counters, -2);
    assert!(!t.0.legal(0, Action::Ability(m, 0, 0)));
    enter(&mut t, 0, "Llanowar Elves");
    use_it(&mut t, 0, m, 0, 0);
    assert_eq!(perm(&t, g).counters, -4);
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.tapped).count(), 3);
}
#[test]
fn ghyrson_adds_two_to_exactly_one() {
    let mut t = begin();
    on(&mut t, 0, "Ghyrson Starn, Kelermorph");
    let v = t.0.card_view(id(&t, "Lightning Bolt"), 0);
    t.0.dmg_player(1, 1, &v, false);
    t.0.dmg_player(2, 2, &v, false);
    t.0.settle();
    assert_eq!(lives(&t), [40, 37, 38, 40]);
    let b = on(&mut t, 1, "Rampaging Baloths");
    let i = t.0.idx(b).unwrap();
    t.0.dmg_perm(i, 1, &v);
    t.0.settle();
    assert_eq!(perm(&t, b).dmg, 3);
    // somebody else's source
    let v = t.0.card_view(id(&t, "Lightning Bolt"), 3);
    t.0.dmg_player(1, 1, &v, false);
    t.0.settle();
    assert_eq!(t.life(1), 36);
}
#[test]
fn betor_looks_at_life_gained_and_lost() {
    let mut t = begin();
    on(&mut t, 0, "Betor, Ancestor's Voice");
    let e = on(&mut t, 0, "Llanowar Elves");
    let (a, b) = (id(&t, "Birds of Paradise"), id(&t, "Rampaging Baloths"));
    t.0.pl[0].gy = vec![a, b];
    t.0.gain(0, 3);
    run(&mut t, 0, r#"[{"do": "lose_life", "n": 1, "who": "you"}]"#);
    t.0.end_turn();
    assert_eq!((perm(&t, e).counters, there(&t, 0, "Birds of Paradise"), there(&t, 0, "Rampaging Baloths")), (3, 1, 0));
}
#[test]
fn auntie_ool_draws_or_drains_for_counters_and_has_a_price() {
    let mut t = begin();
    let o = on(&mut t, 0, "Auntie Ool, Cursewretch");
    let (a, b) = (on(&mut t, 0, "Rampaging Baloths"), on(&mut t, 1, "Rampaging Baloths"));
    for x in [a, b] { let i = t.0.idx(x).unwrap(); t.0.put_minus(i, 2, 0); t.0.settle() }
    assert_eq!((t.0.pl[0].hand.len(), t.life(1), perm(&t, a).counters), (1, 39, -2));
    // who aims at her blights 2; who has no creature can't
    let i = t.0.idx(o).unwrap();
    assert!(t.0.targetable(i, 1) && !t.0.targetable(i, 2));
    turn_of(&mut t, 1);
    let f = hold(&mut t, 1, "Swords to Plowshares");
    t.0.pl[1].pool = [1, 0, 0, 0, 0, 0];
    t.0.bf.retain(|m| m.id != a);
    t.0.act(1, Action::Cast(f, 0));
    assert_eq!((there(&t, 0, "Auntie Ool, Cursewretch"), perm(&t, b).counters), (0, -4), "{:?}", t.0.log);
}

// ---- a person's choices, and the pilot's
#[test]
fn a_person_chooses_riot_the_colour_and_the_card_type() {
    let ask = |n: &str, before: &str| {
        let mut t = begin();
        if !before.is_empty() { on(&mut t, 0, before); }
        t.0.human = Some(Box::new(crate::human::Human::new(0, vec![])));
        let c = id(&t, n);
        t.0.enter(c, 0, 0, 0, false, false, None);
        match t.0.human.as_ref().and_then(|h| h.ask.clone()) { Some(Ask::Pick { options, .. }) => options.len(), x => panic!("{n}: {x:?}") }
    };
    assert_eq!(ask("Rampaging Baloths", "Rhythm of the Wild"), 2);
    assert_eq!(ask("Cloud Key", ""), 5);
    assert_eq!(ask("Caged Sun", ""), 5);
}
#[test]
fn what_does_nothing_alone_is_worth_what_the_deck_feeds_it() {
    let mut t = begin();
    let x = on(&mut t, 0, "Teysa Karlov");
    let i = t.0.idx(x).unwrap();
    assert!(t.0.fed(i) > 0.5, "{}", t.0.fed(i));
}
#[test]
fn the_pilot_uses_a_tide_for_something_big_and_keeps_it_otherwise() {
    for (big, out) in [(true, 1), (false, 0)] {
        let mut t = begin();
        lands(&mut t, 0, "Island", 4);
        hold(&mut t, 0, "High Tide");
        if big { hold(&mut t, 0, "Caged Sun"); }
        t.0.main_phase();
        assert_eq!((there(&t, 0, "Caged Sun"), in_hand(&t, 0, "High Tide")), (out, 1 - out), "{:?}", t.0.log);
    }
}
#[test]
fn vivi_makes_mana_only_for_a_spell() {
    for (n, k) in [("Sol Ring", 1), ("Caged Sun", 0)] {
        let mut t = begin();
        let v = on(&mut t, 0, "Vivi Ornitier");
        let i = t.0.idx(v).unwrap();
        t.0.bf[i].counters = 1;
        t.0.refresh();
        hold(&mut t, 0, n);
        t.0.main_phase();
        assert_eq!((there(&t, 0, n), t.0.log.as_ref().unwrap().iter().filter(|l| l.contains("adds")).count()), (k, k), "{:?}", t.0.log);
    }
}
#[test]
fn heliod_and_a_lifelinker_end_the_game() {
    // (a creature that deals damage by removing its counters: each point of it is life, and a counter again)
    let mut t = begin();
    on(&mut t, 0, "Heliod, Sun-Crowned");
    let e = on(&mut t, 0, "Llanowar Elves");
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].ckw |= LIFELINK;
    for _ in 0..130 {
        if t.0.over { break }
        let v = t.0.view(t.0.idx(e).unwrap());
        let q = t.0.opps(0)[0];
        t.0.dmg_player(q, 1, &v, false);
        t.0.settle();
    }
    assert!(t.0.over && !said(&t, "trigger limit"));
}
#[test]
fn a_person_plays_with_what_watches_events() {
    use crate::human::{Auto, Human};
    let n = std::env::var("COUNT").ok().and_then(|x| x.parse().ok()).unwrap_or(6);
    let db = begin().0.db;
    let k = db.decks.iter().position(|d| d.slug == "events").unwrap();
    for seed in 0..n {
        let auto = if seed % 3 == 0 { Auto::Hints } else { Auto::Random(Rng(seed + 1)) };
        let mut g = Game::new(db, set(), &[k, k, 0, k], seed + 700);
        g.human = Some(Box::new(Human { auto: Some((auto, vec![])), ..Human::new((seed % 2) as u8, vec![]) }));
        g.mulligans();
        g.play();
        assert!(g.over, "seed {seed}");
        for a in &g.human.as_ref().unwrap().auto.as_ref().unwrap().1 { super::seat::sound(a) }
    }
}
#[test]
fn whole_games_with_these_cards_end() {
    let mut t = begin();
    for seed in 0..12 {
        let db = t.0.db;
        let k = db.decks.iter().position(|d| d.slug == "events").unwrap();
        let mut g = Game::new(db, set(), &[k, k, k, k], seed);
        g.log = Some(vec![]);
        g.mulligans();
        g.play();
        assert!(g.over, "seed {seed}");
        assert!(!g.log.as_ref().unwrap().iter().any(|l| l.contains("trigger limit")), "seed {seed}: a loop");
        t.0.turn = 0;
    }
}

// ==== playing from the library and the graveyard (cards in staples_zones.json)
fn vault() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &["sai".into(), "ghalta".into(), "gisa".into()], vec![("zones".into(), include_str!("staples_zones.json").into())]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("zones"), k("zones"), k("sai"), k("ghalta")], 7));
    t.0.turn = 5;
    t.0.pl[0].land_drops = 1;
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    t.0.log = Some(vec![]);
    t
}
fn bury(t: &mut T, p: u8, l: &[&str]) { for n in l { let c = id(t, n); t.0.pl[p as usize].gy.push(c) } }
/// p's library is this, the last one on top.
fn deck(t: &mut T, p: u8, l: &[&str]) { t.0.pl[p as usize].library = l.iter().map(|n| id(t, n)).collect() }
fn from_gy(t: &T, p: u8, n: &str) -> From { let c = id(t, n); From::Gy(t.0.pl[p as usize].gy.iter().position(|&x| x == c).unwrap_or(99)) }
fn rich(t: &mut T, p: u8) { t.0.pl[p as usize].pool = [9; 6] }
fn on_top(t: &T, p: u8) -> String { t.0.def(*t.0.pl[p as usize].library.last().unwrap()).name.clone() }
fn size(t: &T, p: usize) -> usize { t.0.pl[p].library.len() }

// ---- the permission rule
#[test]
fn lands_from_the_graveyard() {
    for n in ["Crucible of Worlds", "Ramunap Excavator", "Conduit of Worlds", "Icetill Explorer"] {
        let mut t = vault();
        bury(&mut t, 0, &["Forest", "Bala Ged Recovery", "Craw Wurm"]);
        assert!(!t.0.legal(0, Action::Land(from_gy(&t, 0, "Forest"))));
        on(&mut t, 0, n);
        let f = from_gy(&t, 0, "Forest");
        assert!(t.0.legal(0, Action::Land(f)), "{n}");
        // the land side of a modal card, never its spell
        let b = from_gy(&t, 0, "Bala Ged Recovery");
        rich(&mut t, 0);
        assert!(t.0.legal(0, Action::Land(b)) && !can_cast(&t, 0, b, 1) && !can_cast(&t, 0, from_gy(&t, 0, "Craw Wurm"), 1));
        assert_eq!(t.0.pick_land(0).is_some(), true);
        t.0.pl[0].land_drops = 1;
        t.0.act(0, Action::Land(f));
        assert_eq!((there(&t, 0, "Forest"), in_gy(&t, 0, "Forest")), (1, 0));
        assert!(!t.0.legal(0, Action::Land(from_gy(&t, 0, "Bala Ged Recovery"))), "one land each turn");
        // somebody else's graveyard is closed
        assert!(!t.0.legal(1, Action::Land(from_gy(&t, 0, "Bala Ged Recovery"))));
    }
    // two lands with the Explorer, and each of them mills
    let mut t = vault();
    enter(&mut t, 0, "Icetill Explorer");
    assert_eq!(t.0.pl[0].land_drops, 2);
    let n = size(&t, 0);
    enter(&mut t, 0, "Forest");
    assert_eq!(size(&t, 0), n - 1);
}
#[test]
fn oracle_of_mul_daya_plays_lands_from_the_top() {
    let mut t = vault();
    deck(&mut t, 0, &["Craw Wurm", "Forest"]);
    assert!(!t.0.legal(0, Action::Land(From::Top)) || t.0.pick_land(0).is_none());
    on(&mut t, 0, "Oracle of Mul Daya");
    assert_eq!(t.0.pick_land(0), Some(From::Top));
    t.0.act(0, Action::Land(From::Top));
    assert_eq!((there(&t, 0, "Forest"), size(&t, 0)), (1, 1));
    // no spells
    rich(&mut t, 0);
    assert!(!can_cast(&t, 0, From::Top, 1) && t.0.actions(0, false).iter().all(|a| !matches!(a, Action::Cast(From::Top, _))));
    next_turn(&mut t, 0);
    assert_eq!(t.0.pl[0].land_drops, 2);
}
#[test]
fn realmwalker_and_forge_look_at_the_card() {
    let mut t = vault();
    on(&mut t, 0, "Realmwalker");
    rich(&mut t, 0);
    deck(&mut t, 0, &["Forest", "Llanowar Elves", "Craw Wurm"]);
    assert!(!can_cast(&t, 0, From::Top, 1), "no Elf");
    t.0.pl[0].library.pop();
    assert!(can_cast(&t, 0, From::Top, 1));
    t.0.act(0, Action::Cast(From::Top, 1));
    assert_eq!((there(&t, 0, "Llanowar Elves"), size(&t, 0)), (1, 1));
    let mut t = vault();
    let f = on(&mut t, 0, "Mystic Forge");
    rich(&mut t, 0);
    deck(&mut t, 0, &["Forest", "Craw Wurm", "Sol Ring"]);
    assert!(can_cast(&t, 0, From::Top, 1) && !can_cast(&t, 1, From::Top, 1));
    t.0.act(0, Action::Cast(From::Top, 1));
    assert_eq!(there(&t, 0, "Sol Ring"), 1);
    assert!(!can_cast(&t, 0, From::Top, 1), "a green card");
    use_it(&mut t, 0, f, 0, 0);
    assert_eq!((t.life(0), gone(&t, 0, "Craw Wurm"), size(&t, 0)), (39, 1, 1));
    // a land is no spell
    assert!(!can_cast(&t, 0, From::Top, 1) && !t.0.legal(0, Action::Land(From::Top)));
}
#[test]
fn citadel_costs_life() {
    let mut t = vault();
    let b = on(&mut t, 0, "Bolas's Citadel");
    deck(&mut t, 0, &["Forest", "Finale of Devastation", "Craw Wurm", "Swamp"]);
    assert!(t.0.legal(0, Action::Land(From::Top)));
    t.0.act(0, Action::Land(From::Top));
    // no mana, six life
    assert!(can_cast(&t, 0, From::Top, 1));
    t.0.act(0, Action::Cast(From::Top, 1));
    assert_eq!((there(&t, 0, "Craw Wurm"), t.life(0)), (1, 34));
    // X is 0
    rich(&mut t, 0);
    assert_eq!(t.0.max_x(0, id(&t, "Finale of Devastation"), From::Top), 0);
    // the life has to be there
    deck(&mut t, 0, &["Forest", "Craw Wurm"]);
    t.0.pl[0].life = 5;
    assert!(!can_cast(&t, 0, From::Top, 1));
    t.0.pl[0].life = 40;
    // ten permanents that aren't lands, itself among them
    for _ in 0..8 { on(&mut t, 0, "Ornithopter"); }
    assert!(!t.0.legal(0, Action::Ability(b, 0, 0)));
    assert!(t.0.legal(0, Action::Ability(b, 1, 0)));
    t.0.act(0, Action::Ability(b, 1, 0));
    assert_eq!((lives(&t), there(&t, 0, "Ornithopter"), there(&t, 0, "Craw Wurm"), there(&t, 0, "Swamp")), ([40, 30, 30, 30], 0, 0, 1));
}
#[test]
fn glarb_asks_for_mana_value_four() {
    let mut t = vault();
    let g = on(&mut t, 0, "Glarb, Calamity's Augur");
    rich(&mut t, 0);
    deck(&mut t, 0, &["Forest", "Finale of Devastation", "Craw Wurm", "Ponder"]);
    assert!(!can_cast(&t, 0, From::Top, 1));
    t.0.pl[0].library.pop();
    assert!(can_cast(&t, 0, From::Top, 1));
    t.0.pl[0].library.pop();
    // X counts: {X}{G}{G}
    assert!(!can_cast(&t, 0, From::Top, 1) && can_cast(&t, 0, From::Top, 2));
    t.0.pl[0].library.pop();
    assert!(t.0.legal(0, Action::Land(From::Top)));
    use_it(&mut t, 0, g, 0, 0);
}
#[test]
fn six_retraces_permanents_in_her_turn() {
    let mut t = vault();
    let s = on(&mut t, 0, "Six");
    bury(&mut t, 0, &["Craw Wurm", "Ponder"]);
    rich(&mut t, 0);
    let w = from_gy(&t, 0, "Craw Wurm");
    assert!(!can_cast(&t, 0, w, 1), "no land to discard");
    hold(&mut t, 0, "Forest");
    assert!(can_cast(&t, 0, w, 1) && !can_cast(&t, 0, from_gy(&t, 0, "Ponder"), 1));
    turn_of(&mut t, 1);
    assert!(!can_cast(&t, 0, w, 1), "only during her player's turn");
    turn_of(&mut t, 0);
    t.0.act(0, Action::Cast(w, 1));
    assert_eq!((there(&t, 0, "Craw Wurm"), in_gy(&t, 0, "Forest"), t.0.pl[0].hand.len()), (1, 1, 0));
    // attacking: three cards, a land to hand
    deck(&mut t, 0, &["Forest", "Ponder", "Island", "Sol Ring"]);
    t.hit(&[(s, 1)]);
    assert_eq!((in_hand(&t, 0, "Island"), in_gy(&t, 0, "Sol Ring"), size(&t, 0)), (1, 1, 1));
}
#[test]
fn breach_escapes_and_goes() {
    let mut t = vault();
    let b = on(&mut t, 0, "Underworld Breach");
    bury(&mut t, 0, &["Lightning Bolt", "Forest", "Forest"]);
    rich(&mut t, 0);
    let f = from_gy(&t, 0, "Lightning Bolt");
    assert!(!can_cast(&t, 0, f, 1), "only two other cards");
    bury(&mut t, 0, &["Swamp"]);
    assert!(can_cast(&t, 0, f, 1) && !t.0.legal(0, Action::Land(from_gy(&t, 0, "Forest"))));
    t.0.act(0, Action::Cast(f, 1));
    assert_eq!((lives(&t)[1..].iter().sum::<i32>(), in_gy(&t, 0, "Lightning Bolt"), t.0.pl[0].gy.len(), t.0.pl[0].gone.len()), (117, 1, 1, 3), "it is not exiled");
    // its mana cost is paid
    bury(&mut t, 0, &["Forest", "Forest", "Swamp"]);
    t.0.pl[0].pool = [0; 6];
    assert!(!can_cast(&t, 0, from_gy(&t, 0, "Lightning Bolt"), 1));
    t.0.end_turn();
    assert!(t.0.idx(b).is_none());
    // Rest in Peace leaves nothing to play, the Cage forbids it
    let mut t = vault();
    on(&mut t, 0, "Underworld Breach");
    bury(&mut t, 0, &["Lightning Bolt", "Forest", "Forest", "Swamp"]);
    on(&mut t, 1, "Grafdigger's Cage");
    rich(&mut t, 0);
    assert!(!can_cast(&t, 0, from_gy(&t, 0, "Lightning Bolt"), 1));
}
#[test]
fn muldrotha_one_of_each_type() {
    let mut t = vault();
    on(&mut t, 0, "Muldrotha, the Gravetide");
    bury(&mut t, 0, &["Forest", "Swamp", "Craw Wurm", "Llanowar Elves", "Sol Ring", "Ornithopter", "Phyrexian Arena", "Ponder"]);
    rich(&mut t, 0);
    t.0.pl[0].land_drops = 2;
    let play = |t: &mut T, n: &str| { let f = from_gy(t, 0, n); let ok = can_cast(t, 0, f, 1); if ok { t.0.act(0, Action::Cast(f, 1)) } ok };
    t.0.act(0, Action::Land(from_gy(&t, 0, "Forest")));
    assert!(!t.0.legal(0, Action::Land(from_gy(&t, 0, "Swamp"))), "one land, however many land drops");
    assert!(!play(&mut t, "Ponder"));
    assert!(play(&mut t, "Craw Wurm") && !play(&mut t, "Llanowar Elves"));
    // an artifact creature counts as the artifact now, and then nothing is left for the Ring
    assert!(play(&mut t, "Ornithopter") && !play(&mut t, "Sol Ring"));
    assert!(play(&mut t, "Phyrexian Arena"));
    // a new turn; not in the others'
    next_turn(&mut t, 1);
    rich(&mut t, 0);
    assert!(!play(&mut t, "Sol Ring"));
    next_turn(&mut t, 0);
    rich(&mut t, 0);
    assert!(play(&mut t, "Sol Ring") && play(&mut t, "Llanowar Elves"));
}
#[test]
fn conduit_is_the_only_spell() {
    let mut t = vault();
    let c = on(&mut t, 0, "Conduit of Worlds");
    bury(&mut t, 0, &["Craw Wurm"]);
    rich(&mut t, 0);
    let f = hold(&mut t, 0, "Llanowar Elves");
    use_it(&mut t, 0, c, 0, 0);
    assert_eq!(there(&t, 0, "Craw Wurm"), 1);
    rich(&mut t, 0);
    assert!(!can_cast(&t, 0, f, 1), "no additional spells");
    next_turn(&mut t, 0);
    rich(&mut t, 0);
    assert!(can_cast(&t, 0, f, 1));
    t.0.act(0, Action::Cast(f, 1));
    assert!(!t.0.legal(0, Action::Ability(c, 0, 0)), "a spell was cast before");
}
#[test]
fn emry_lends_an_artifact_for_the_turn() {
    let mut t = vault();
    let e = on(&mut t, 0, "Emry, Lurker of the Loch");
    bury(&mut t, 0, &["Mind Stone", "Craw Wurm"]);
    rich(&mut t, 0);
    assert!(!can_cast(&t, 0, from_gy(&t, 0, "Mind Stone"), 1));
    use_it(&mut t, 0, e, 0, 0);
    let f = from_gy(&t, 0, "Mind Stone");
    assert!(can_cast(&t, 0, f, 1));
    t.0.pl[0].pool = [0; 6];
    assert!(!can_cast(&t, 0, f, 1), "it still costs its mana");
    next_turn(&mut t, 0);
    rich(&mut t, 0);
    assert!(!can_cast(&t, 0, f, 1), "only this turn");
    // affinity, four cards milled
    let mut t = vault();
    lands(&mut t, 0, "Sol Ring", 2);
    let n = size(&t, 0);
    cast_for(&mut t, 0, "Emry, Lurker of the Loch", [0, 1, 0, 0, 0, 0]);
    assert_eq!((there(&t, 0, "Emry, Lurker of the Loch"), size(&t, 0)), (1, n - 4));
}

// ---- searches and returns
#[test]
fn zenith_finale_and_rhythm() {
    let mut t = vault();
    deck(&mut t, 0, &["Craw Wurm", "Llanowar Elves", "Talrand, Sky Summoner", "Forest"]);
    cast(&mut t, 0, "Green Sun's Zenith", 5);
    assert_eq!((there(&t, 0, "Llanowar Elves"), there(&t, 0, "Talrand, Sky Summoner")), (1, 0), "green, and no more than five");
    assert_eq!((in_gy(&t, 0, "Green Sun's Zenith"), size(&t, 0)), (0, 4), "it is shuffled in");
    // Finale: the graveyard, too
    let mut t = vault();
    deck(&mut t, 0, &["Llanowar Elves", "Forest"]);
    bury(&mut t, 0, &["Craw Wurm"]);
    let e = on(&mut t, 0, "Birds of Paradise");
    cast(&mut t, 0, "Finale of Devastation", 6);
    assert_eq!((there(&t, 0, "Craw Wurm"), in_gy(&t, 0, "Craw Wurm"), t.pt(e)), (1, 0, (0, 1)));
    bury(&mut t, 0, &["Llanowar Elves"]);
    t.0.pl[0].pool = [9; 6];
    let f = hold(&mut t, 0, "Finale of Devastation");
    t.0.act(0, Action::Cast(f, 10));
    assert_eq!(t.pt(e), (10, 11));
    assert!(perm(&t, e).kw & HASTE != 0);
    // the Cage stops both ways
    let mut t = vault();
    deck(&mut t, 0, &["Llanowar Elves", "Forest"]);
    on(&mut t, 1, "Grafdigger's Cage");
    cast(&mut t, 0, "Finale of Devastation", 3);
    assert_eq!(there(&t, 0, "Llanowar Elves"), 0);
}
#[test]
fn rhythm_harmonizes_with_a_creature() {
    let mut t = vault();
    deck(&mut t, 0, &["Craw Wurm", "Forest"]);
    bury(&mut t, 0, &["Nature's Rhythm"]);
    let f = from_gy(&t, 0, "Nature's Rhythm");
    t.0.pl[0].pool = [0, 0, 0, 0, 4, 0];
    assert!(!can_cast(&t, 0, f, 6));
    let w = on(&mut t, 0, "Craw Wurm");
    let b = on(&mut t, 0, "Birds of Paradise");
    // its power pays for the X; the green mana stays
    assert!(can_cast(&t, 0, f, 6) && !can_cast(&t, 0, f, 8));
    t.0.act(0, Action::Cast(f, 6));
    assert_eq!((there(&t, 0, "Craw Wurm"), gone(&t, 0, "Nature's Rhythm"), in_gy(&t, 0, "Nature's Rhythm")), (2, 1, 0));
    assert!(perm(&t, w).tapped && !perm(&t, b).tapped);
}
#[test]
fn an_agent_leaves_finale_the_graveyard() {
    let mut t = vault();
    on(&mut t, 1, "Opposition Agent");
    deck(&mut t, 0, &["Craw Wurm", "Forest"]);
    cast(&mut t, 0, "Green Sun's Zenith", 6);
    assert_eq!((there(&t, 0, "Craw Wurm"), t.0.pl[1].exile.len()), (0, 1));
    bury(&mut t, 0, &["Llanowar Elves"]);
    cast(&mut t, 0, "Finale of Devastation", 6);
    assert_eq!((there(&t, 0, "Llanowar Elves"), t.0.pl[1].exile.len()), (1, 1));
}
#[test]
fn buried_alive_takes_three() {
    let mut t = vault();
    deck(&mut t, 0, &["Craw Wurm", "Llanowar Elves", "Bloodghast", "Talrand, Sky Summoner", "Forest"]);
    cast(&mut t, 0, "Buried Alive", 0);
    assert_eq!((t.0.pl[0].gy.len(), size(&t, 0), in_gy(&t, 0, "Bloodghast")), (4, 2, 1));
}
#[test]
fn victimize_needs_two_and_a_victim() {
    let mut t = vault();
    bury(&mut t, 0, &["Craw Wurm"]);
    on(&mut t, 0, "Ornithopter");
    rich(&mut t, 0);
    let f = hold(&mut t, 0, "Victimize");
    assert!(!can_cast(&t, 0, f, 0), "one target only");
    bury(&mut t, 0, &["Talrand, Sky Summoner"]);
    on(&mut t, 0, "Rampaging Baloths");
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!((there(&t, 0, "Craw Wurm"), there(&t, 0, "Talrand, Sky Summoner"), there(&t, 0, "Ornithopter"), there(&t, 0, "Rampaging Baloths")), (1, 1, 0, 1));
    assert!(t.0.bf.iter().filter(|m| m.card == id(&t, "Craw Wurm")).all(|m| m.tapped));
    // nobody to sacrifice: nothing returns
    let mut t = vault();
    bury(&mut t, 0, &["Craw Wurm", "Talrand, Sky Summoner"]);
    cast(&mut t, 0, "Victimize", 0);
    assert_eq!((there(&t, 0, "Craw Wurm"), in_gy(&t, 0, "Craw Wurm")), (0, 1));
}
#[test]
fn agadeem_one_of_each_mana_value() {
    let mut t = vault();
    bury(&mut t, 0, &["Craw Wurm", "Colossal Dreadmaw", "Llanowar Elves", "Birds of Paradise", "Talrand, Sky Summoner"]);
    cast(&mut t, 0, "Agadeem's Awakening", 4);
    assert_eq!((there(&t, 0, "Craw Wurm"), there(&t, 0, "Talrand, Sky Summoner"), there(&t, 0, "Llanowar Elves") + there(&t, 0, "Birds of Paradise")), (0, 1, 1));
    // its other side
    let mut t = vault();
    let f = hold(&mut t, 0, "Agadeem's Awakening");
    t.0.act(0, Action::Land(f));
    assert_eq!((there(&t, 0, "Agadeem, the Undercrypt"), t.untapped(0) as i32), (1, (t.life(0) == 37) as i32), "3 life, or tapped");
}
#[test]
fn living_death_swaps_boards_and_graveyards() {
    let mut t = vault();
    on(&mut t, 0, "Ornithopter");
    on(&mut t, 0, "Blood Artist");
    on(&mut t, 1, "Craw Wurm");
    bury(&mut t, 0, &["Rampaging Baloths", "Forest"]);
    bury(&mut t, 1, &["Llanowar Elves"]);
    // from exile: the Cage has nothing against it
    on(&mut t, 1, "Grafdigger's Cage");
    cast(&mut t, 0, "Living Death", 0);
    assert_eq!((there(&t, 0, "Rampaging Baloths"), there(&t, 1, "Llanowar Elves"), there(&t, 1, "Craw Wurm"), in_gy(&t, 1, "Craw Wurm")), (1, 1, 0, 1));
    assert_eq!((in_gy(&t, 0, "Ornithopter"), in_gy(&t, 0, "Blood Artist"), in_gy(&t, 0, "Forest")), (1, 1, 1), "sacrificed after the exile");
    assert_eq!(t.life(0), 43, "three deaths");
}
#[test]
fn sevinne_copies_itself_from_the_graveyard() {
    let mut t = vault();
    bury(&mut t, 0, &["Sol Ring", "Phyrexian Arena", "Craw Wurm"]);
    cast(&mut t, 0, "Sevinne's Reclamation", 0);
    assert_eq!((there(&t, 0, "Sol Ring") + there(&t, 0, "Phyrexian Arena"), there(&t, 0, "Craw Wurm")), (1, 0));
    bury(&mut t, 0, &["Forest"]);
    rich(&mut t, 0);
    let f = from_gy(&t, 0, "Sevinne's Reclamation");
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!((there(&t, 0, "Sol Ring"), there(&t, 0, "Phyrexian Arena"), there(&t, 0, "Forest"), gone(&t, 0, "Sevinne's Reclamation")), (1, 1, 1, 1));
}
#[test]
fn meren_counts_and_returns() {
    let mut t = vault();
    let m = on(&mut t, 0, "Meren of Clan Nel Toth");
    let x = on(&mut t, 0, "Craw Wurm");
    let i = t.0.idx(x).unwrap();
    t.0.kill(i);
    assert_eq!(t.0.pl[0].experience, 1);
    t.0.end_turn();
    assert_eq!((there(&t, 0, "Craw Wurm"), in_hand(&t, 0, "Craw Wurm")), (0, 1), "six is more than one");
    bury(&mut t, 0, &["Llanowar Elves"]);
    t.0.active = 0;
    t.0.end_turn();
    assert_eq!(there(&t, 0, "Llanowar Elves"), 1);
    // her own death gives nothing
    let i = t.0.idx(m).unwrap();
    t.0.kill(i);
    assert_eq!(t.0.pl[0].experience, 1);
}
#[test]
fn trawler_takes_something_smaller() {
    let mut t = vault();
    let s = on(&mut t, 0, "Scrap Trawler");
    let r = on(&mut t, 0, "Mind Stone");
    bury(&mut t, 0, &["Sol Ring", "Palladium Myr"]);
    let i = t.0.idx(r).unwrap();
    t.0.kill(i);
    assert_eq!((in_hand(&t, 0, "Sol Ring"), in_hand(&t, 0, "Mind Stone"), in_hand(&t, 0, "Palladium Myr")), (1, 0, 0));
    // itself: three
    let i = t.0.idx(s).unwrap();
    t.0.kill(i);
    assert_eq!((in_hand(&t, 0, "Mind Stone"), in_hand(&t, 0, "Palladium Myr")), (1, 0));
}
#[test]
fn bloodghast_comes_with_a_land() {
    let mut t = vault();
    bury(&mut t, 0, &["Bloodghast"]);
    enter(&mut t, 1, "Forest");
    assert_eq!(there(&t, 0, "Bloodghast"), 0);
    enter(&mut t, 0, "Forest");
    let b = t.0.bf.iter().find(|m| m.card == id(&t, "Bloodghast")).unwrap().id;
    assert!(perm(&t, b).kw & CANT_BLOCK != 0 && perm(&t, b).kw & HASTE == 0);
    t.0.pl[2].life = 10;
    t.0.refresh();
    assert!(perm(&t, b).kw & HASTE != 0);
}
#[test]
fn witness_adapts_once() {
    let mut t = vault();
    let w = on(&mut t, 0, "Evolution Witness");
    bury(&mut t, 0, &["Sol Ring", "Ponder"]);
    rich(&mut t, 0);
    use_it(&mut t, 0, w, 0, 0);
    assert_eq!((t.pt(w), in_hand(&t, 0, "Sol Ring"), in_hand(&t, 0, "Ponder")), ((4, 3), 1, 0));
    rich(&mut t, 0);
    assert!(!t.0.legal(0, Action::Ability(w, 0, 0)));
}
#[test]
fn march_of_the_ents() {
    let mut t = vault();
    on(&mut t, 0, "Craw Wurm");
    on(&mut t, 1, "Rampaging Baloths");
    deck(&mut t, 0, &["Forest", "Llanowar Elves", "Forest", "Sol Ring", "Talrand, Sky Summoner"]);
    cast(&mut t, 0, "Last March of the Ents", 0);
    // the Wurm is a 6/4
    assert_eq!((size(&t, 0), there(&t, 0, "Llanowar Elves"), there(&t, 0, "Talrand, Sky Summoner"), t.0.pl[0].hand.len()), (1, 1, 1, 2));
}

// ---- Auras
#[test]
fn animate_dead_and_its_creature() {
    let mut t = vault();
    rich(&mut t, 0);
    let f = hold(&mut t, 0, "Animate Dead");
    assert!(!can_cast(&t, 0, f, 0), "no creature in any graveyard");
    bury(&mut t, 1, &["Craw Wurm"]);
    t.0.act(0, Action::Cast(f, 0));
    let w = t.0.bf.iter().find(|m| m.card == id(&t, "Craw Wurm")).unwrap();
    assert_eq!((w.ctrl, w.p, w.t), (0, 5, 4));
    let a = t.0.bf.iter().position(|m| m.card == id(&t, "Animate Dead")).unwrap();
    assert_eq!(t.0.bf[a].attached, w.id);
    // the Aura goes, and the creature with it: to its owner's graveyard
    t.0.kill(a);
    assert_eq!((there(&t, 0, "Craw Wurm"), in_gy(&t, 1, "Craw Wurm"), in_gy(&t, 0, "Animate Dead")), (0, 1, 1));
    // the creature goes, and the Aura with it
    cast(&mut t, 0, "Animate Dead", 0);
    let w = t.0.bf.iter().position(|m| m.card == id(&t, "Craw Wurm")).unwrap();
    t.0.kill(w);
    assert_eq!((there(&t, 0, "Animate Dead"), in_gy(&t, 0, "Animate Dead")), (0, 2));
    // it left before its trigger resolved: nothing returns
    let c = id(&t, "Animate Dead");
    let x = t.0.enter(c, 0, 0, 0, false, false, None);
    let i = t.0.idx(x).unwrap();
    t.0.leave(i, How::Bounce);
    t.0.settle();
    assert_eq!((there(&t, 0, "Craw Wurm"), in_gy(&t, 1, "Craw Wurm")), (0, 1));
}
#[test]
fn necromancy_as_an_instant_stays_for_a_turn() {
    let mut t = vault();
    bury(&mut t, 1, &["Craw Wurm"]);
    cast(&mut t, 0, "Necromancy", 0);
    assert_eq!(t.0.bf.iter().find(|m| m.card == id(&t, "Craw Wurm")).map(|m| (m.ctrl, m.p)), Some((0, 6)));
    t.0.end_turn();
    assert_eq!(there(&t, 0, "Craw Wurm"), 1);
    let mut t = vault();
    bury(&mut t, 1, &["Craw Wurm"]);
    turn_of(&mut t, 1);
    cast(&mut t, 0, "Necromancy", 0);
    assert_eq!(there(&t, 0, "Craw Wurm"), 1);
    t.0.end_turn();
    assert_eq!((there(&t, 0, "Craw Wurm"), in_gy(&t, 1, "Craw Wurm"), in_gy(&t, 0, "Necromancy")), (0, 1, 1));
}
#[test]
fn ghostform_brings_it_back() {
    let mut t = vault();
    let w = on(&mut t, 0, "Craw Wurm");
    cast(&mut t, 0, "Kaya's Ghostform", 0);
    let i = t.0.idx(w).unwrap();
    t.0.leave(i, How::Exile);
    t.0.settle();
    assert_eq!((there(&t, 0, "Craw Wurm"), gone(&t, 0, "Craw Wurm"), in_gy(&t, 0, "Kaya's Ghostform")), (1, 0, 1));
    assert!(t.0.idx(w).is_none());
    // everything at once: it sees the creature die
    let w = t.0.bf.iter().find(|m| m.card == id(&t, "Craw Wurm")).unwrap().id;
    cast(&mut t, 0, "Kaya's Ghostform", 0);
    let a = t.0.bf.iter().find(|m| m.card == id(&t, "Kaya's Ghostform")).unwrap().id;
    t.0.leave_together(&[a, w], How::Destroy);
    t.0.settle();
    assert_eq!(there(&t, 0, "Craw Wurm"), 1);
    // back to hand is neither
    let i = t.0.bf.iter().position(|m| m.card == id(&t, "Craw Wurm")).unwrap();
    cast(&mut t, 0, "Kaya's Ghostform", 0);
    t.0.leave(i, How::Bounce);
    t.0.settle();
    assert_eq!((there(&t, 0, "Craw Wurm"), in_hand(&t, 0, "Craw Wurm")), (0, 1));
    // a planeswalker alone
    let mut t = vault();
    let e = on(&mut t, 0, "Elspeth, Sun's Champion");
    cast(&mut t, 0, "Kaya's Ghostform", 0);
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].charge = 0;
    t.0.settle();
    assert_eq!(t.0.bf.iter().find(|m| m.card == id(&t, "Elspeth, Sun's Champion")).map(|m| (m.ctrl, m.charge)), Some((0, 4)));
    // a commander stays in the graveyard for it
    let mut t = vault();
    let m = on(&mut t, 0, "Meren of Clan Nel Toth");
    cast(&mut t, 0, "Kaya's Ghostform", 0);
    let i = t.0.idx(m).unwrap();
    t.0.kill(i);
    assert_eq!((there(&t, 0, "Meren of Clan Nel Toth"), t.0.pl[0].cmd_zone), (1, false));
}
#[test]
fn whip_exiles_what_it_returns() {
    let mut t = vault();
    let w = on(&mut t, 0, "Whip of Erebos");
    let e = on(&mut t, 0, "Llanowar Elves");
    assert!(perm(&t, e).kw & LIFELINK != 0);
    bury(&mut t, 0, &["Craw Wurm"]);
    rich(&mut t, 0);
    use_it(&mut t, 0, w, 0, 0);
    let c = t.0.bf.iter().find(|m| m.card == id(&t, "Craw Wurm")).unwrap();
    assert!(c.kw & HASTE != 0);
    let i = t.0.idx(c.id).unwrap();
    t.0.leave(i, How::Bounce);
    assert_eq!((in_hand(&t, 0, "Craw Wurm"), gone(&t, 0, "Craw Wurm")), (0, 1));
    // or at the end step
    bury(&mut t, 0, &["Craw Wurm"]);
    t.0.untap(w);
    rich(&mut t, 0);
    use_it(&mut t, 0, w, 0, 0);
    t.0.end_turn();
    assert_eq!((there(&t, 0, "Craw Wurm"), gone(&t, 0, "Craw Wurm")), (0, 2));
}
#[test]
fn malakir_rebirth_saves_a_creature() {
    let mut t = vault();
    let w = on(&mut t, 0, "Craw Wurm");
    cast(&mut t, 0, "Malakir Rebirth", 0);
    assert_eq!(t.life(0), 38);
    let i = t.0.idx(w).unwrap();
    t.0.kill(i);
    let c = t.0.bf.iter().find(|m| m.card == id(&t, "Craw Wurm")).unwrap();
    assert_eq!((c.tapped, c.counters, c.p), (true, 0, 6));
    let mut t = vault();
    let f = hold(&mut t, 0, "Malakir Rebirth");
    t.0.act(0, Action::Land(f));
    assert_eq!((there(&t, 0, "Malakir Mire"), t.untapped(0)), (1, 0));
}
#[test]
fn soul_stone_once_harnessed() {
    let mut t = vault();
    let s = on(&mut t, 0, "The Soul Stone");
    bury(&mut t, 0, &["Craw Wurm"]);
    next_turn(&mut t, 0);
    assert_eq!(there(&t, 0, "Craw Wurm"), 0);
    let e = on(&mut t, 0, "Ornithopter");
    rich(&mut t, 0);
    use_it(&mut t, 0, s, 0, e as i32);
    assert_eq!(gone(&t, 0, "Ornithopter"), 1);
    next_turn(&mut t, 0);
    assert_eq!(there(&t, 0, "Craw Wurm"), 1);
}

// ---- draws, dredge, the top of the library
#[test]
fn sylvan_library_asks_for_life() {
    let mut t = vault();
    on(&mut t, 0, "Sylvan Library");
    deck(&mut t, 0, &["Forest", "Forest", "Forest", "Forest", "Forest", "Forest", "Llanowar Elves", "Sol Ring", "Craw Wurm"]);
    hold(&mut t, 0, "Ponder");
    t.0.pl[0].life = 6;
    next_turn(&mut t, 0);
    // three drawn, two of them go back: the Ponder was there before
    assert_eq!((t.0.pl[0].hand.len(), in_hand(&t, 0, "Ponder"), size(&t, 0), t.life(0)), (2, 1, 8, 6), "{:?}", t.0.log);
    // its draws are draws
    let mut t = vault();
    on(&mut t, 0, "Sylvan Library");
    on(&mut t, 1, "Smothering Tithe");
    next_turn(&mut t, 0);
    assert_eq!(there(&t, 1, "Treasure"), 3);
    let kept = t.0.pl[0].hand.len() as i32;
    assert_eq!(t.life(0), 40 - 4 * (kept - 1));
    // not if each card costs life that isn't there
    let mut t = vault();
    on(&mut t, 0, "Sylvan Library");
    for _ in 0..3 { on(&mut t, 1, "Orcish Bowmasters"); }
    t.0.pl[0].life = 4;
    next_turn(&mut t, 0);
    assert_eq!((t.life(0), t.0.pl[0].hand.len()), (4, 1), "{:?}", t.0.log);
}
#[test]
fn necropotence_skips_and_lays_aside() {
    let mut t = vault();
    let n = on(&mut t, 0, "Necropotence");
    let had = size(&t, 0);
    next_turn(&mut t, 0);
    assert_eq!((t.0.pl[0].hand.len(), size(&t, 0)), (0, had), "no draw step");
    use_it(&mut t, 0, n, 0, 0);
    use_it(&mut t, 0, n, 0, 0);
    assert_eq!((t.life(0), t.0.pl[0].hand.len(), t.0.pl[0].laid.len()), (38, 0, 2));
    t.0.pl[1].alive = true;
    t.0.end_turn();
    let q = &t.0.pl[0];
    assert!(q.laid.is_empty() && q.hand.len() == 7 && q.life == 33, "{} {}", q.hand.len(), q.life);
    // a card that is discarded is exiled
    run(&mut t, 0, r#"[{"do": "discard"}]"#);
    assert_eq!((t.0.pl[0].gy.len(), t.0.pl[0].gone.len()), (0, 1));
    // with little life against a board it takes nothing
    let mut t = vault();
    on(&mut t, 0, "Necropotence");
    for _ in 0..4 { on(&mut t, 1, "Craw Wurm"); }
    t.0.pl[0].life = 12;
    t.0.end_turn();
    assert_eq!(t.life(0), 12);
}
#[test]
fn loam_and_dredge() {
    let mut t = vault();
    bury(&mut t, 0, &["Forest", "Island", "Swamp", "Craw Wurm", "Mountain"]);
    cast(&mut t, 0, "Life from the Loam", 0);
    assert_eq!((t.0.pl[0].hand.len(), in_gy(&t, 0, "Craw Wurm")), (3, 1));
    // instead of a card: three milled, and it is back (nothing was drawn)
    t.0.pl[0].hand.clear();
    let n = size(&t, 0);
    bury(&mut t, 0, &["Forest", "Forest", "Forest"]);
    t.0.draw(0, 1);
    assert_eq!((in_hand(&t, 0, "Life from the Loam"), size(&t, 0), t.0.pl[0].drawn), (1, n - 3, 0));
    // not with two cards in the library
    let mut t = vault();
    bury(&mut t, 0, &["Life from the Loam", "Forest", "Forest", "Forest"]);
    deck(&mut t, 0, &["Ponder", "Sol Ring"]);
    t.0.draw(0, 1);
    assert_eq!((in_hand(&t, 0, "Life from the Loam"), in_hand(&t, 0, "Sol Ring")), (0, 1));
}
#[test]
fn necrobloom_plants_and_lands() {
    let mut t = vault();
    on(&mut t, 0, "The Necrobloom");
    enter(&mut t, 0, "Forest");
    enter(&mut t, 0, "Forest");
    assert_eq!((there(&t, 0, "Plant 0/1"), there(&t, 0, "Zombie 2/2")), (2, 0));
    for n in ["Island", "Swamp", "Mountain", "Plains", "Evolving Wilds"] { on(&mut t, 0, n); }
    enter(&mut t, 0, "Malakir Mire");
    assert_eq!((there(&t, 0, "Plant 0/1"), there(&t, 0, "Zombie 2/2")), (2, 1));
    // dredge 2 for a land
    let mut t = vault();
    on(&mut t, 0, "The Necrobloom");
    bury(&mut t, 0, &["Forest"]);
    let n = size(&t, 0);
    t.0.draw(0, 1);
    assert_eq!((in_hand(&t, 0, "Forest"), size(&t, 0)), (1, n - 2));
}
#[test]
fn top_draws_itself_away() {
    let mut t = vault();
    let s = on(&mut t, 0, "Sensei's Divining Top");
    deck(&mut t, 0, &["Forest", "Forest", "Craw Wurm", "Forest", "Sol Ring"]);
    rich(&mut t, 0);
    use_it(&mut t, 0, s, 0, 0);
    assert_eq!(size(&t, 0), 5);
    let n = on_top(&t, 0);
    use_it(&mut t, 0, s, 1, 0);
    assert_eq!((in_hand(&t, 0, &n), on_top(&t, 0).as_str(), t.0.idx(s).is_none()), (1, "Sensei's Divining Top", true));
}
#[test]
fn awakening_and_restoration() {
    let mut t = vault();
    for n in ["Forest", "Forest", "Forest", "Craw Wurm"] { hold(&mut t, 0, n); }
    lands(&mut t, 0, "Mountain", 9);
    let n = size(&t, 0);
    cast(&mut t, 0, "Valakut Awakening", 0);
    let h = t.0.pl[0].hand.len();
    assert_eq!((h, size(&t, 0)), (5, n - 1), "as many as before and one more");
    // Sea Gate: twice as many and one, and no limit
    cast(&mut t, 0, "Sea Gate Restoration", 0);
    assert_eq!(t.0.pl[0].hand.len(), 2 * h + 1);
    t.0.end_turn();
    assert_eq!(t.0.pl[0].hand.len(), 2 * h + 1);
}
#[test]
fn fact_or_fiction_and_ripples() {
    let mut t = vault();
    deck(&mut t, 0, &["Forest", "Sol Ring", "Craw Wurm", "Forest", "Ponder", "Llanowar Elves"]);
    cast(&mut t, 0, "Fact or Fiction", 0);
    assert_eq!((t.0.pl[0].hand.len() + t.0.pl[0].gy.len(), size(&t, 0)), (6, 1));
    assert!(!t.0.pl[0].hand.is_empty());
    let mut t = vault();
    on(&mut t, 0, "Ripples of Undeath");
    lands(&mut t, 0, "Swamp", 1);
    deck(&mut t, 0, &["Forest", "Forest", "Sol Ring", "Craw Wurm", "Ponder", "Forest"]);
    next_turn(&mut t, 0);
    assert_eq!((t.life(0), t.0.pl[0].hand.len(), t.0.pl[0].gy.len(), t.untapped(0)), (37, 2, 2, 1));
}

// ---- the library as a way to win
#[test]
fn oracle_counts_devotion() {
    let mut t = vault();
    deck(&mut t, 0, &["Forest", "Island", "Sol Ring"]);
    cast(&mut t, 0, "Thassa's Oracle", 0);
    assert!(!t.0.over && size(&t, 0) == 3, "two of three");
    t.0.pl[0].library.pop();
    cast(&mut t, 0, "Thassa's Oracle", 0);
    assert!(t.0.over && t.0.pl[0].alive, "four of two");
    // she has left: 0, and 0 cards are enough
    let mut t = vault();
    for left in [1, 0] {
        t.0.pl[0].library.truncate(left);
        let c = id(&t, "Thassa's Oracle");
        let x = t.0.enter(c, 0, 0, 0, false, false, None);
        let i = t.0.idx(x).unwrap();
        t.0.leave(i, How::Bounce);
        t.0.settle();
        assert_eq!(t.0.over, left == 0);
    }
}
#[test]
fn oracle_with_consultation() {
    let mut t = vault();
    lands(&mut t, 0, "Island", 2);
    lands(&mut t, 0, "Swamp", 1);
    hold(&mut t, 0, "Thassa's Oracle");
    hold(&mut t, 0, "Demonic Consultation");
    assert!(t.0.actions(0, false).iter().any(|a| matches!(a, Action::Combo(_))));
    t.0.main_phase();
    assert!(t.0.over && t.0.pl[0].alive, "{:?}", t.0.log);
    // the Consultation alone stays in hand
    let mut t = vault();
    lands(&mut t, 0, "Swamp", 3);
    hold(&mut t, 0, "Demonic Consultation");
    t.0.main_phase();
    assert_eq!(in_hand(&t, 0, "Demonic Consultation"), 1);
    // a counterspell for the Oracle: the library is still there
    let mut t = vault();
    lands(&mut t, 0, "Island", 2);
    lands(&mut t, 0, "Swamp", 1);
    hold(&mut t, 0, "Thassa's Oracle");
    hold(&mut t, 0, "Demonic Consultation");
    hold(&mut t, 1, "Counterspell");
    lands(&mut t, 1, "Island", 2);
    let n = size(&t, 0);
    t.0.main_phase();
    assert!(!t.0.over && size(&t, 0) == n, "{:?}", t.0.log);
}
#[test]
fn consultation_exiles_six_first() {
    let mut t = vault();
    deck(&mut t, 0, &["Forest", "Forest", "Craw Wurm", "Forest", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp"]);
    cast(&mut t, 0, "Demonic Consultation", 0);
    assert_eq!((in_hand(&t, 0, "Craw Wurm"), size(&t, 0), t.0.pl[0].gone.len()), (1, 2, 7), "{:?}", t.0.log);
    // the only one is among those six: everything goes
    let mut t = vault();
    deck(&mut t, 0, &["Forest", "Forest", "Forest", "Craw Wurm", "Forest", "Forest", "Forest"]);
    cast(&mut t, 0, "Demonic Consultation", 0);
    assert_eq!((t.0.pl[0].hand.len(), size(&t, 0)), (0, 0));
}
#[test]
fn pact_stops_at_the_second_of_a_name() {
    let mut t = vault();
    lands(&mut t, 0, "Forest", 9);
    deck(&mut t, 0, &["Craw Wurm", "Sol Ring", "Forest", "Island", "Forest"]);
    for _ in 0..40 { let c = id(&t, "Ponder"); t.0.pl[0].library.insert(0, c) }
    cast(&mut t, 0, "Tainted Pact", 0);
    assert_eq!((t.0.pl[0].hand.len(), gone(&t, 0, "Forest"), gone(&t, 0, "Island"), size(&t, 0)), (0, 2, 1, 42));
    // no two alike: with the Oracle that wins
    let mut t = vault();
    deck(&mut t, 0, &["Craw Wurm", "Sol Ring", "Forest", "Island", "Swamp", "Ponder"]);
    lands(&mut t, 0, "Island", 3);
    lands(&mut t, 0, "Swamp", 1);
    hold(&mut t, 0, "Thassa's Oracle");
    hold(&mut t, 0, "Tainted Pact");
    t.0.main_phase();
    assert!(t.0.over && t.0.pl[0].alive, "{:?}", t.0.log);
}
#[test]
fn maniac_with_consultation() {
    let mut t = vault();
    on(&mut t, 0, "Laboratory Maniac");
    lands(&mut t, 0, "Swamp", 1);
    hold(&mut t, 0, "Demonic Consultation");
    turn_of(&mut t, 3);
    t.0.end_turn();
    assert_eq!(size(&t, 0), 0, "{:?}", t.0.log);
    assert_eq!(t.0.active, 0);
    t.0.begin_turn();
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn approach_twice_from_hand() {
    let mut t = vault();
    let n = size(&t, 0);
    cast(&mut t, 0, "Approach of the Second Sun", 0);
    assert_eq!((t.life(0), size(&t, 0), in_gy(&t, 0, "Approach of the Second Sun")), (47, n + 1, 0));
    let l = &t.0.pl[0].library;
    assert_eq!(l[l.len() - 7], id(&t, "Approach of the Second Sun"));
    assert!(!t.0.over);
    cast(&mut t, 0, "Approach of the Second Sun", 0);
    assert!(t.0.over && t.0.pl[0].alive);
    // countered, it was cast all the same
    let mut t = vault();
    t.0.pl[0].approaches = 1;
    hold(&mut t, 1, "Counterspell");
    lands(&mut t, 1, "Island", 2);
    cast(&mut t, 0, "Approach of the Second Sun", 0);
    assert_eq!((t.0.over, t.life(0), in_gy(&t, 0, "Approach of the Second Sun"), t.0.pl[0].approaches), (false, 40, 1, 2), "{:?}", t.0.log);
    cast(&mut t, 0, "Approach of the Second Sun", 0);
    assert!(t.0.over);
    // from the top of the library it only gives life
    let mut t = vault();
    cast(&mut t, 0, "Approach of the Second Sun", 0);
    on(&mut t, 0, "Bolas's Citadel");
    deck(&mut t, 0, &["Forest", "Approach of the Second Sun"]);
    t.0.act(0, Action::Cast(From::Top, 1));
    assert!(!t.0.over && t.life(0) == 47);
}

// ---- casting for free
#[test]
fn scepter_casts_copies() {
    let mut t = vault();
    hold(&mut t, 0, "Lightning Bolt");
    cast(&mut t, 0, "Isochron Scepter", 0);
    let s = t.0.bf[0].id;
    assert_eq!(t.0.pl[0].hand.len(), 0);
    let before = t.0.casts;
    rich(&mut t, 0);
    use_it(&mut t, 0, s, 0, 0);
    assert_eq!((lives(&t)[1..].iter().sum::<i32>(), t.0.casts - before, t.0.pl[0].gy.len()), (117, 1, 0));
    // it is cast: Rule of Law counts it
    on(&mut t, 1, "Rule of Law");
    t.0.untap(s);
    rich(&mut t, 0);
    use_it(&mut t, 0, s, 0, 0);
    assert_eq!(lives(&t)[1..].iter().sum::<i32>(), 117);
}
#[test]
fn scepter_with_a_counterspell() {
    let with = |more: &dyn Fn(&mut T)| {
        let mut t = vault();
        let s = on(&mut t, 1, "Isochron Scepter");
        let (c, i) = (id(&t, "Counterspell"), t.0.idx(s).unwrap());
        (t.0.bf[i].hidden, t.0.bf[i].hid_of) = (Some(c), 1);
        lands(&mut t, 1, "Forest", 2);
        more(&mut t);
        cast(&mut t, 0, "Living Death", 0);
        (in_gy(&t, 0, "Living Death"), perm(&t, s).tapped, there(&t, 0, "Craw Wurm"))
    };
    let much = |t: &mut T| bury(t, 0, &["Craw Wurm", "Rampaging Baloths", "Colossal Dreadmaw"]);
    assert_eq!(with(&much), (1, true, 0));
    // the copy is cast, and can be countered
    assert_eq!(with(&|t| { much(t); hold(t, 0, "Mana Drain"); lands(t, 0, "Island", 2) }), (1, true, 1), "it is countered itself");
    // or it can't be cast at all
    assert_eq!(with(&|t| { much(t); on(t, 2, "Rule of Law"); t.0.pl[1].cast_all = 1 }), (1, false, 1));
}
#[test]
fn scepter_with_reversal_makes_mana() {
    let mut t = vault();
    lands(&mut t, 0, "Sol Ring", 1);
    lands(&mut t, 0, "Mind Stone", 1);
    lands(&mut t, 0, "Island", 2);
    hold(&mut t, 0, "Dramatic Reversal");
    cast(&mut t, 0, "Isochron Scepter", 0);
    let combo = |t: &T| t.0.actions(0, false).into_iter().find(|a| matches!(a, Action::Combo(_)));
    t.0.act(0, combo(&t).unwrap());
    assert_eq!(t.0.pl[0].pool.iter().sum::<i32>(), 60);
    // two mana from rocks only pay for the Scepter
    let mut t = vault();
    lands(&mut t, 0, "Sol Ring", 1);
    lands(&mut t, 0, "Island", 4);
    hold(&mut t, 0, "Dramatic Reversal");
    cast(&mut t, 0, "Isochron Scepter", 0);
    assert!(combo(&t).is_none());
}
#[test]
fn mastery_copies_one_or_all() {
    let mut t = vault();
    bury(&mut t, 0, &["Lightning Bolt", "Night's Whisper", "Craw Wurm"]);
    cast(&mut t, 0, "Mizzix's Mastery", 0);
    assert_eq!((gone(&t, 0, "Lightning Bolt") + gone(&t, 0, "Night's Whisper"), gone(&t, 0, "Mizzix's Mastery"), t.0.pl[0].gy.len()), (1, 1, 2));
    let mut t = vault();
    bury(&mut t, 0, &["Lightning Bolt", "Night's Whisper", "Craw Wurm"]);
    cast(&mut t, 0, "Mizzix's Mastery", 1);
    assert_eq!((lives(&t)[1..].iter().sum::<i32>(), t.0.pl[0].hand.len(), t.0.pl[0].gy.len(), t.0.pl[0].gone.len()), (117, 2, 1, 3));
}
#[test]
fn beseech_bargains() {
    let mut t = vault();
    deck(&mut t, 0, &["Craw Wurm", "Phyrexian Arena", "Forest"]);
    lands(&mut t, 0, "Swamp", 8);
    rich(&mut t, 0);
    let f = hold(&mut t, 0, "Beseech the Mirror");
    assert!(!can_cast(&t, 0, f, 1), "nothing to sacrifice");
    t.0.pl[0].hand.clear();
    on(&mut t, 0, "Ornithopter");
    let f = hold(&mut t, 0, "Beseech the Mirror");
    t.0.act(0, Action::Cast(f, 1));
    assert_eq!((there(&t, 0, "Phyrexian Arena"), there(&t, 0, "Ornithopter"), t.0.pl[0].hand.len()), (1, 0, 0), "{:?}", t.0.log);
    // without that it goes to hand
    let mut t = vault();
    deck(&mut t, 0, &["Phyrexian Arena"]);
    cast(&mut t, 0, "Beseech the Mirror", 0);
    assert_eq!(in_hand(&t, 0, "Phyrexian Arena"), 1);
}
#[test]
fn etali_casts_from_every_library() {
    let mut t = vault();
    deck(&mut t, 0, &["Forest", "Rampaging Baloths", "Forest"]);
    deck(&mut t, 1, &["Forest", "Craw Wurm", "Island", "Island"]);
    let e = enter(&mut t, 0, "Etali, Primal Conqueror");
    assert_eq!((there(&t, 0, "Rampaging Baloths"), there(&t, 0, "Craw Wurm"), size(&t, 0), size(&t, 1), gone(&t, 1, "Island")), (1, 1, 1, 1, 2));
    // the other side, for Phyrexian mana
    t.0.pl[0].pool = [0, 0, 0, 0, 0, 9];
    let had = t.life(0);
    use_it(&mut t, 0, e, 1, 0);
    assert_eq!((t.life(0), t.pt(e)), (had - 2, (11, 11)));
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].sick = false;
    t.hit(&[(e, 1)]);
    assert!(!t.0.pl[1].alive, "eleven poison counters");
}
#[test]
fn kotis_and_jodah() {
    let mut t = vault();
    let k = on(&mut t, 0, "Kotis, the Fangkeeper");
    let i = t.0.idx(k).unwrap();
    t.0.bf[i].counters = 1;
    t.0.refresh();
    deck(&mut t, 1, &["Forest", "Sol Ring", "Craw Wurm", "Llanowar Elves"]);
    t.hit(&[(k, 1)]);
    // three damage: three cards, the Wurm is too big
    assert_eq!((t.life(1), size(&t, 1), there(&t, 0, "Llanowar Elves"), there(&t, 0, "Sol Ring"), gone(&t, 1, "Craw Wurm")), (37, 1, 1, 1, 1));
    let mut t = vault();
    let j = on(&mut t, 0, "Jodah, the Unifier");
    let y = on(&mut t, 0, "Isshin, Two Heavens as One");
    assert_eq!((t.pt(j), t.pt(y)), ((7, 7), (5, 6)));
    deck(&mut t, 0, &["Forest", "Isshin, Two Heavens as One", "Emry, Lurker of the Loch", "Llanowar Elves", "Forest"]);
    cast(&mut t, 0, "Talrand, Sky Summoner", 0);
    assert_eq!((there(&t, 0, "Emry, Lurker of the Loch"), there(&t, 0, "Llanowar Elves")), (1, 0));
    // not for one that isn't legendary, nor for one that wasn't in hand
    let n = size(&t, 0);
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(size(&t, 0), n);
}
#[test]
fn bridge_eggs_and_dinosaurs() {
    let mut t = vault();
    let f = hold(&mut t, 0, "Esika, God of the Tree");
    rich(&mut t, 0);
    t.0.act(0, Action::Cast(f, HALF));
    assert_eq!(there(&t, 0, "The Prismatic Bridge"), 1);
    deck(&mut t, 0, &["Forest", "Sol Ring", "Craw Wurm", "Forest", "Ponder"]);
    next_turn(&mut t, 0);
    assert_eq!(there(&t, 0, "Craw Wurm"), 1);
    let mut t = vault();
    let e = on(&mut t, 0, "Esika, God of the Tree");
    let y = on(&mut t, 0, "Isshin, Two Heavens as One");
    assert!(perm(&t, y).kw & VIGILANCE != 0 && can_pay(&t, 0, "{W}{U}") && !can_pay(&t, 0, "{3}"));
    let _ = e;
    // Atla: only an Egg
    let mut t = vault();
    let a = on(&mut t, 0, "Atla Palani, Nest Tender");
    rich(&mut t, 0);
    use_it(&mut t, 0, a, 0, 0);
    deck(&mut t, 0, &["Forest", "Craw Wurm", "Sol Ring"]);
    let o = on(&mut t, 0, "Ornithopter");
    let i = t.0.idx(o).unwrap();
    t.0.kill(i);
    assert_eq!(there(&t, 0, "Craw Wurm"), 0);
    let i = t.0.bf.iter().position(|m| m.card == id(&t, "Egg 0/1 green")).unwrap();
    t.0.kill(i);
    assert_eq!((there(&t, 0, "Craw Wurm"), size(&t, 0)), (1, 2));
    // Pantlaza: once each turn, the toughness of what entered
    let mut t = vault();
    deck(&mut t, 0, &["Forest", "Craw Wurm", "Forest", "Llanowar Elves", "Rampaging Baloths"]);
    for _ in 0..12 { let c = id(&t, "Forest"); t.0.pl[0].library.insert(0, c) }
    on(&mut t, 0, "Pantlaza, Sun-Favored");
    enter(&mut t, 0, "Regisaur Alpha");
    assert_eq!((there(&t, 0, "Llanowar Elves"), there(&t, 0, "Rampaging Baloths")), (1, 0), "four");
    enter(&mut t, 0, "Colossal Dreadmaw");
    assert_eq!(there(&t, 0, "Craw Wurm"), 0);
}
#[test]
fn choco_and_freyalise() {
    let mut t = vault();
    let c = on(&mut t, 0, "Choco, Seeker of Paradise");
    let b = on(&mut t, 0, "Birds of Paradise");
    deck(&mut t, 0, &["Ponder", "Craw Wurm", "Forest"]);
    t.hit(&[(c, 1), (b, 1)]);
    // two Birds: two cards; the land gives +1/+0
    assert_eq!((there(&t, 0, "Forest"), in_hand(&t, 0, "Craw Wurm"), size(&t, 0), t.life(1)), (1, 1, 1, 36));
    let mut t = vault();
    on(&mut t, 0, "Craw Wurm");
    lands(&mut t, 0, "Forest", 8);
    let n = size(&t, 0);
    enter(&mut t, 0, "Disciple of Freyalise");
    let took = there(&t, 0, "Craw Wurm") == 0;
    assert_eq!((t.life(0), size(&t, 0)), if took { (46, n - 6) } else { (40, n) });
}
#[test]
fn wishclaw_goes_round() {
    let mut t = vault();
    let w = on(&mut t, 0, "Wishclaw Talisman");
    assert_eq!(perm(&t, w).charge, 3);
    rich(&mut t, 0);
    turn_of(&mut t, 1);
    assert!(!t.0.legal(0, Action::Ability(w, 0, 0)), "only during its player's turn");
    turn_of(&mut t, 0);
    use_it(&mut t, 0, w, 0, 0);
    assert_eq!((t.0.pl[0].hand.len(), perm(&t, w).charge, perm(&t, w).ctrl != 0), (1, 2, true));
    // the pilot takes the card, although somebody else gets one, too (measured: better than to sit on it)
    let mut t = vault();
    on(&mut t, 0, "Wishclaw Talisman");
    lands(&mut t, 0, "Swamp", 1);
    t.0.main_phase();
    assert_eq!((there(&t, 0, "Wishclaw Talisman"), said(&t, "gets Wishclaw Talisman")), (0, true));
}
#[test]
fn diamond_costs_the_hand() {
    let mut t = vault();
    let d = on(&mut t, 0, "Lion's Eye Diamond");
    hold(&mut t, 0, "Craw Wurm");
    assert!(!can_pay(&t, 0, "{1}"), "not while a spell is cast");
    t.0.act(0, Action::Ability(d, 0, 0));
    assert_eq!((t.0.pl[0].pool.iter().sum::<i32>(), t.0.pl[0].hand.len(), in_gy(&t, 0, "Craw Wurm"), there(&t, 0, "Lion's Eye Diamond")), (3, 0, 1, 0));
    // the pilot leaves it alone
    let mut t = vault();
    on(&mut t, 0, "Lion's Eye Diamond");
    hold(&mut t, 0, "Craw Wurm");
    hold(&mut t, 0, "Talrand, Sky Summoner");
    t.0.main_phase();
    assert_eq!(there(&t, 0, "Lion's Eye Diamond"), 1);
}
/// No card of a player is ever lost or doubled, wherever it goes.
#[test]
fn every_card_is_somewhere() {
    let db = vault().0.db;
    let k = db.decks.iter().position(|d| d.slug == "zones").unwrap();
    let all = db.decks[k].cards.len() + 1;
    for seed in 0..8 {
        let mut g = Game::new(db, set(), &[k; 4], 4400 + seed);
        g.log = Some(vec![]);
        g.mulligans();
        while !g.over && g.turn < 200 {
            g.begin_turn();
            g.finish_turn();
            for p in 0..4u8 {
                let q = &g.pl[p as usize];
                if !q.alive || g.over { continue }
                let real = |c: CardId| !g.def(c).token;
                let bf = g.bf.iter().filter(|m| m.owner == p && real(m.orig.unwrap_or(m.card)) && !m.myriad && !m.copy).count();
                let with: usize = g.bf.iter().map(|m| (m.hidden.is_some() && m.hid_of == p) as usize + m.exiled.iter().chain(&m.kept).chain(&m.quelled).filter(|x| x.1 == p).count()).sum();
                let n = bf + with + q.hand.len() + q.library.len() + q.gy.len() + q.gone.len() + q.laid.len() + q.suspended.len() + g.pl.iter().flat_map(|o| &o.exile).filter(|e| e.owner == p).count() + q.cmd_zone as usize;
                // (what somebody who has left controlled of theirs is exiled, and nobody counts it)
                let left = g.pl.iter().any(|q| !q.alive);
                assert!(n == all || left && n < all, "seed {seed} turn {} player {p}: {n} of {all} {:?}", g.turn, g.log.as_ref().unwrap().iter().rev().take(60).collect::<Vec<_>>());
            }
        }
    }
}
#[test]
fn games_with_the_vault_are_sound() {
    let db = vault().0.db;
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    for seed in 0..12 {
        let pod = if seed % 2 == 0 { [k("zones"); 4] } else { [k("zones"), k("sai"), k("gisa"), k("zones")] };
        let play = || { let mut g = Game::new(db, set(), &pod, 9000 + seed); g.mulligans(); while !g.over && g.turn < 200 { g.begin_turn(); g.finish_turn() } (g.over, g.turn, g.pl.iter().map(|q| q.life).collect::<Vec<_>>()) };
        let r = play();
        assert!(r.0, "seed {seed} never ends");
        assert_eq!(r, play());
    }
}

// ---- a person's choices
/// Player 0 is a person: the question with this title is answered with the option that says `want`, all others as hinted.
fn decide(title: &str, want: &str, play: impl Fn(&mut T)) -> T { decide_in(vault, title, want, play) }
fn decide_in(table: fn() -> T, title: &str, want: &str, play: impl Fn(&mut T)) -> T {
    use crate::human::{Ask, Human, Move};
    let (mut moves, mut found, mut seen): (Vec<Move>, bool, Vec<String>) = (vec![], false, vec![]);
    for _ in 0..40 {
        let mut t = table();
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
fn a_person_chooses_how_to_cast_from_the_top() {
    let play = |t: &mut T| {
        on(t, 0, "Bolas's Citadel");
        on(t, 0, "Mystic Forge");
        deck(t, 0, &["Forest", "Mind Stone"]);
        rich(t, 0);
        t.0.act(0, Action::Cast(From::Top, 1));
    };
    let t = decide("How do you cast it", "2 life", play);
    assert_eq!((t.life(0), t.0.pl[0].pool.iter().sum::<i32>(), there(&t, 0, "Mind Stone")), (38, 54, 1));
    let t = decide("How do you cast it", "Its cost", play);
    assert_eq!((t.life(0), t.0.pl[0].pool.iter().sum::<i32>()), (40, 52));
}
#[test]
fn a_person_chooses_the_type_for_muldrotha() {
    let play = |t: &mut T| {
        on(t, 0, "Muldrotha, the Gravetide");
        bury(t, 0, &["Ornithopter", "Craw Wurm", "Sol Ring"]);
        rich(t, 0);
        t.0.act(0, Action::Cast(from_gy(t, 0, "Ornithopter"), 1));
    };
    let t = decide("which type", "Creature", play);
    assert!(can_cast(&t, 0, from_gy(&t, 0, "Sol Ring"), 1) && !can_cast(&t, 0, from_gy(&t, 0, "Craw Wurm"), 1));
    let t = decide("which type", "Artifact", play);
    assert!(!can_cast(&t, 0, from_gy(&t, 0, "Sol Ring"), 1) && can_cast(&t, 0, from_gy(&t, 0, "Craw Wurm"), 1));
}
#[test]
fn a_person_names_a_card_and_sends_cards_back() {
    let t = decide("Name a card", "isn't in your library", |t| cast(t, 0, "Demonic Consultation", 0));
    assert_eq!(size(&t, 0), 0);
    let t = decide("Dredge", "Draw a card", |t| { bury(t, 0, &["Life from the Loam", "Forest", "Forest", "Forest"]); t.0.draw(0, 1) });
    assert_eq!((t.0.pl[0].drawn, in_gy(&t, 0, "Life from the Loam")), (1, 1));
    // Victimize: which two
    let t = decide("Return which card", "Llanowar Elves", |t| { bury(t, 0, &["Llanowar Elves", "Craw Wurm", "Rampaging Baloths"]); on(t, 0, "Ornithopter"); cast(t, 0, "Victimize", 0) });
    assert_eq!((there(&t, 0, "Llanowar Elves"), there(&t, 0, "Craw Wurm") + there(&t, 0, "Rampaging Baloths")), (1, 1));
    // the trigger of the Oracle can be answered, and need not be
    let play = |t: &mut T| { hold(t, 0, "Demonic Consultation"); lands(t, 0, "Swamp", 1); let c = id(t, "Thassa's Oracle"); t.0.enter(c, 0, 0, 0, false, false, None); t.0.settle() };
    let mut t = vault();
    t.0.human = Some(Box::new(crate::human::Human::new(0, vec![])));
    play(&mut t);
    let a = t.0.human.as_ref().unwrap().ask.clone();
    assert!(format!("{a:?}").contains("has triggered"), "{a:?}");
}
#[test]
fn a_person_plays_from_everywhere() {
    use crate::human::{Auto, Human};
    let n = std::env::var("COUNT").ok().and_then(|x| x.parse().ok()).unwrap_or(9);
    let db = vault().0.db;
    let k = db.decks.iter().position(|d| d.slug == "zones").unwrap();
    for seed in 0..n {
        let auto = if seed % 3 == 0 { Auto::Hints } else { Auto::Random(Rng(seed + 1)) };
        let mut g = Game::new(db, set(), &[k, k, 0, k], seed + 1700);
        g.human = Some(Box::new(Human { auto: Some((auto, vec![])), ..Human::new((seed % 2) as u8, vec![]) }));
        g.mulligans();
        g.play();
        assert!(g.over, "seed {seed}");
        for a in &g.human.as_ref().unwrap().auto.as_ref().unwrap().1 { super::seat::sound(a) }
    }
}

// ==== the stack, combat, equipment, artifacts and copies (cards in staples_arms.json)
fn field() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &["sai".into(), "ghalta".into(), "gisa".into()], vec![("arms".into(), include_str!("staples_arms.json").into())]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("arms"), k("arms"), k("sai"), k("ghalta")], 7));
    t.0.turn = 5;
    t.0.pl[0].land_drops = 1;
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    t.0.log = Some(vec![]);
    t
}
fn pool(t: &T, p: usize) -> i32 { t.0.pl[p].pool.iter().sum() }
fn grow(t: &mut T, x: u32, n: i32) { let i = t.0.idx(x).unwrap(); t.0.bf[i].counters += n; t.0.refresh() }
fn kill(t: &mut T, x: u32) { let i = t.0.idx(x).unwrap(); t.0.kill(i) }
fn wear(t: &mut T, e: u32, x: u32) { let i = t.0.idx(e).unwrap(); t.0.bf[i].attached = x; t.0.refresh() }
fn find(t: &T, p: u8, n: &str) -> u32 { let c = id(t, n); t.0.bf.iter().rev().find(|m| m.ctrl == p && m.card == c).unwrap_or_else(|| panic!("{n}")).id }
/// p attacks in its own turn.
fn strike(t: &mut T, p: u8, att: &[(u32, u8)]) { t.0.active = p; t.hit(att) }

#[test]
fn henge_costs_less_and_feeds_on_real_creatures() {
    let mut t = field();
    on(&mut t, 0, "Craw Wurm");
    let f = hold(&mut t, 0, "The Great Henge");
    assert_eq!(t.0.spell_cost(0, id(&t, "The Great Henge"), f, 0).mv(), 3);
    t.0.pl[0].hand.clear();
    on(&mut t, 0, "The Great Henge");
    let e = enter(&mut t, 0, "Llanowar Elves");
    assert_eq!((t.pt(e), t.0.pl[0].hand.len()), ((2, 2), 1));
    // not for a token
    enter(&mut t, 0, "Goblin 1/1");
    assert_eq!(t.0.pl[0].hand.len(), 1);
    // each time it is tapped for mana
    t.0.pay_now(0, &"{1}".to_string().try_into().unwrap());
    assert_eq!((t.life(0), pool(&t, 0)), (42, 1));
}
#[test]
fn ragavan_steals_what_can_be_cast() {
    let mut t = field();
    let r = on(&mut t, 0, "Ragavan, Nimble Pilferer");
    deck(&mut t, 1, &["Forest", "Lightning Bolt"]);
    t.hit(&[(r, 1)]);
    assert_eq!((there(&t, 0, "Treasure"), t.0.pl[0].exile.len()), (1, 1));
    lands(&mut t, 0, "Mountain", 1);
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)));
    // with its own colours only, and no lands
    let mut t = field();
    let r = on(&mut t, 0, "Ragavan, Nimble Pilferer");
    deck(&mut t, 1, &["Swords to Plowshares"]);
    t.hit(&[(r, 1)]);
    on(&mut t, 1, "Craw Wurm");
    t.0.bf.retain(|m| m.ctrl != 0);
    lands(&mut t, 0, "Mountain", 1);
    assert!(!t.0.legal(0, Action::Cast(From::Exile(0), 0)));
    // dashed it comes back
    let mut t = field();
    cast(&mut t, 0, "Ragavan, Nimble Pilferer", 1);
    let r = find(&t, 0, "Ragavan, Nimble Pilferer");
    assert!(perm(&t, r).kw & HASTE != 0);
    t.0.end_turn();
    assert_eq!(in_hand(&t, 0, "Ragavan, Nimble Pilferer"), 1);
}
#[test]
fn ozolith_keeps_the_counters() {
    let mut t = field();
    let o = on(&mut t, 0, "The Ozolith");
    let e = on(&mut t, 0, "Llanowar Elves");
    grow(&mut t, e, 3);
    { let i = t.0.idx(e).unwrap(); t.0.bf[i].ckw |= FLYING; }
    kill(&mut t, e);
    assert_eq!((perm(&t, o).counters, perm(&t, o).ckw & FLYING != 0), (3, true));
    // of others it takes none, and nothing from creatures without counters
    let w = on(&mut t, 1, "Craw Wurm");
    grow(&mut t, w, 2);
    kill(&mut t, w);
    let x = on(&mut t, 0, "Craw Wurm");
    kill(&mut t, x);
    assert_eq!(perm(&t, o).counters, 3);
    // before combat they go to a creature
    let w = on(&mut t, 0, "Craw Wurm");
    strike(&mut t, 0, &[]);
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert_eq!((perm(&t, o).counters, t.pt(w), perm(&t, w).kw & FLYING != 0), (0, (9, 7), true));
}
#[test]
fn metamorph_is_an_artifact_as_well() {
    let mut t = field();
    on(&mut t, 1, "Serra Angel");
    enter(&mut t, 0, "Phyrexian Metamorph");
    let m = find(&t, 0, "Serra Angel");
    assert_eq!((perm(&t, m).types & ARTIFACT != 0, t.pt(m), perm(&t, m).kw & FLYING != 0), (true, (4, 4), true));
    // it copies what the card says, not its counters
    let mut t = field();
    let e = on(&mut t, 1, "Craw Wurm");
    grow(&mut t, e, 5);
    enter(&mut t, 0, "Phyrexian Metamorph");
    assert_eq!(t.pt(find(&t, 0, "Craw Wurm")), (6, 4));
    // enter abilities trigger, an artifact is fine, too
    let mut t = field();
    on(&mut t, 2, "Mulldrifter");
    enter(&mut t, 0, "Phyrexian Metamorph");
    assert_eq!(t.0.pl[0].hand.len(), 2);
    let mut t = field();
    on(&mut t, 2, "Sol Ring");
    enter(&mut t, 0, "Phyrexian Metamorph");
    assert!(can_pay(&t, 0, "{2}"));
    // with nothing to copy it dies
    let mut t = field();
    enter(&mut t, 0, "Phyrexian Metamorph");
    assert_eq!(in_gy(&t, 0, "Phyrexian Metamorph"), 1);
    // two life for the blue mana
    let mut t = field();
    lands(&mut t, 0, "Forest", 4);
    assert!(can_pay(&t, 0, "{3}{U/P}"));
    t.0.pay_now(0, &"{3}{U/P}".to_string().try_into().unwrap());
    assert_eq!((t.life(0), t.untapped(0)), (38, 1));
}
#[test]
fn spark_double_is_not_legendary() {
    let mut t = field();
    let j = on(&mut t, 0, "Isshin, Two Heavens as One");
    enter(&mut t, 0, "Spark Double");
    assert_eq!(there(&t, 0, "Isshin, Two Heavens as One"), 2);
    let d = find(&t, 0, "Isshin, Two Heavens as One");
    assert_eq!((d != j, t.pt(d)), (true, (4, 5)));
    // one counter more on a planeswalker
    let mut t = field();
    on(&mut t, 0, "Jace Beleren");
    enter(&mut t, 0, "Spark Double");
    assert_eq!(perm(&t, find(&t, 0, "Jace Beleren")).charge, 4);
    // nothing of the others'
    let mut t = field();
    on(&mut t, 1, "Craw Wurm");
    enter(&mut t, 0, "Spark Double");
    assert_eq!(in_gy(&t, 0, "Spark Double"), 1);
}
#[test]
fn mockingbird_copies_what_the_mana_is_worth() {
    for (x, card) in [(5, "Craw Wurm"), (3, "Mockingbird")] {
        let mut t = field();
        on(&mut t, 1, "Craw Wurm");
        cast(&mut t, 0, "Mockingbird", x);
        assert_eq!(there(&t, 0, card), 1, "X = {x}");
        assert!(perm(&t, find(&t, 0, card)).kw & FLYING != 0);
    }
    // put onto the battlefield it copies only what costs nothing
    let mut t = field();
    on(&mut t, 1, "Craw Wurm");
    enter(&mut t, 0, "Mockingbird");
    assert_eq!(t.pt(find(&t, 0, "Mockingbird")), (1, 1));
}
#[test]
fn rakdos_charm_has_three_modes() {
    let mut t = field();
    for _ in 0..12 { on(&mut t, 1, "Goblin 1/1"); }
    t.0.pl[1].life = 12;
    cast(&mut t, 0, "Rakdos Charm", 0);
    assert!(!t.0.pl[1].alive);
    let mut t = field();
    on(&mut t, 1, "Smothering Tithe");
    on(&mut t, 1, "Phyrexian Metamorph");
    on(&mut t, 1, "The Great Henge");
    cast(&mut t, 0, "Rakdos Charm", 0);
    assert_eq!(there(&t, 1, "The Great Henge"), 0);
}
#[test]
fn woodland_is_something_else_for_a_turn() {
    let mut t = field();
    lands(&mut t, 0, "Forest", 5);
    let w = on(&mut t, 0, "Shifting Woodland");
    bury(&mut t, 0, &["Craw Wurm", "Sol Ring", "Lightning Bolt"]);
    assert!(!t.0.legal(0, Action::Ability(w, 0, 0)), "three card types");
    bury(&mut t, 0, &["Glorious Anthem"]);
    t.0.pl[0].pool = [0, 0, 0, 0, 4, 0];
    use_it(&mut t, 0, w, 0, 0);
    let m = perm(&t, w);
    assert!(m.card != id(&t, "Shifting Woodland") && m.types & LAND == 0);
    // the card needn't stay in the graveyard
    t.0.pl[0].gy.clear();
    t.0.end_turn();
    assert_eq!(perm(&t, w).card, id(&t, "Shifting Woodland"));
    // tapped without a Forest
    let mut t = field();
    enter(&mut t, 0, "Shifting Woodland");
    assert_eq!(t.untapped(0), 0);
}
#[test]
fn fanatic_makes_four_with_something_big() {
    let mut t = field();
    on(&mut t, 0, "Fanatic of Rhonas");
    assert!(can_pay(&t, 0, "{G}") && !can_pay(&t, 0, "{2}"));
    on(&mut t, 0, "Craw Wurm");
    assert!(can_pay(&t, 0, "{G}{G}{G}{G}") && !can_pay(&t, 0, "{5}"));
    // the eternal one is big enough by itself
    let mut t = field();
    bury(&mut t, 0, &["Fanatic of Rhonas"]);
    rich(&mut t, 0);
    let a = Action::GyAbility(0, 0);
    turn_of(&mut t, 1);
    assert!(!t.0.actions(0, true).contains(&a), "as a sorcery only");
    turn_of(&mut t, 0);
    t.0.act(0, a);
    let z = find(&t, 0, "Fanatic of Rhonas 4/4");
    assert_eq!((t.pt(z), gone(&t, 0, "Fanatic of Rhonas")), ((4, 4), 1));
    t.0.pl[0].pool = [0; 6];
    assert!(!can_pay(&t, 0, "{1}"), "summoning sick");
    { let i = t.0.idx(z).unwrap(); t.0.bf[i].sick = false; }
    assert!(can_pay(&t, 0, "{4}"));
}
#[test]
fn plate_and_hammer() {
    let mut t = field();
    // Sai's deck is blue
    let p = on(&mut t, 2, "Commander's Plate");
    let w = on(&mut t, 2, "Craw Wurm");
    let c = t.0.deck(2).commander;
    let s = t.0.enter(c, 2, 2, 0, false, false, None);
    t.0.drop_triggers();
    turn_of(&mut t, 2);
    lands(&mut t, 2, "Island", 3);
    assert!(t.0.legal(2, Action::Equip(p, s)) && !t.0.legal(2, Action::Equip(p, w)));
    t.0.act(2, Action::Equip(p, s));
    let i = t.0.idx(s).unwrap();
    assert!(!t.0.targetable_as(i, 0, Some((8, INSTANT))) && t.0.targetable_as(i, 0, Some((2, INSTANT))) && t.0.targetable_as(i, 0, Some((0, ARTIFACT))));
    // the Hammer takes flying away
    let mut t = field();
    let h = on(&mut t, 0, "Colossus Hammer");
    let a = on(&mut t, 0, "Serra Angel");
    wear(&mut t, h, a);
    assert_eq!((t.pt(a), perm(&t, a).kw & FLYING, perm(&t, a).kw & VIGILANCE != 0), ((14, 14), 0, true));
}
#[test]
fn paladin_makes_equipping_free() {
    let mut t = field();
    let p = on(&mut t, 0, "Puresteel Paladin");
    let h = enter(&mut t, 0, "Colossus Hammer");
    assert_eq!(t.0.pl[0].hand.len(), 1);
    enter(&mut t, 0, "Sol Ring");
    assert_eq!(t.0.pl[0].hand.len(), 1);
    t.0.bf.iter_mut().for_each(|m| m.tapped = true);
    assert!(!t.0.legal(0, Action::Equip(h, p)), "two artifacts");
    let o = on(&mut t, 0, "Ornithopter");
    t.0.act(0, Action::Equip(h, o));
    assert_eq!(t.pt(o), (10, 12));
    // and the pilot doesn't move it about all day
    on(&mut t, 1, "Craw Wurm");
    t.0.main_phase();
}
#[test]
fn adeline_brings_one_for_each_opponent() {
    let mut t = field();
    let a = on(&mut t, 0, "Adeline, Resplendent Cathar");
    assert_eq!(t.pt(a), (1, 4));
    t.hit(&[(a, 1)]);
    assert_eq!((t.pt(a), t.life(1), t.life(2), t.life(3)), ((4, 4), 35, 39, 39));
    assert_eq!(perm(&t, a).tapped, false);
}
#[test]
fn terror_burns_and_costs_life_to_aim_at() {
    let mut t = field();
    let d = on(&mut t, 0, "Terror of the Peaks");
    enter(&mut t, 0, "Craw Wurm");
    assert_eq!(lives(&t)[1..].iter().sum::<i32>(), 114);
    enter(&mut t, 1, "Craw Wurm");
    assert_eq!(lives(&t)[1..].iter().sum::<i32>(), 114);
    turn_of(&mut t, 1);
    cast(&mut t, 1, "Swords to Plowshares", 0);
    let l = t.life(1);
    assert!(t.0.idx(d).is_none() && said(&t, "pays 3 life"), "{l}");
    // who hasn't got three life can't
    let mut t = field();
    let d = on(&mut t, 0, "Terror of the Peaks");
    t.0.pl[1].life = 2;
    turn_of(&mut t, 1);
    cast(&mut t, 1, "Swords to Plowshares", 0);
    assert!(t.0.idx(d).is_some());
}
#[test]
fn swords_hit() {
    let mut t = field();
    let s = on(&mut t, 0, "Sword of Feast and Famine");
    let w = on(&mut t, 0, "Craw Wurm");
    wear(&mut t, s, w);
    lands(&mut t, 0, "Forest", 3);
    for m in t.0.bf.iter_mut().filter(|m| m.types & LAND != 0) { m.tapped = true }
    hold(&mut t, 1, "Craw Wurm");
    t.hit(&[(w, 1)]);
    assert_eq!((t.life(1), t.0.pl[1].hand.len(), there(&t, 0, "Forest"), t.untapped(0)), (32, 0, 3, 4));
    let i = t.0.idx(w).unwrap();
    assert!(!t.0.targetable_as(i, 1, Some((4, INSTANT))) && t.0.targetable_as(i, 1, Some((1, INSTANT))));
    // the other one flickers and fetches
    let mut t = field();
    let s = on(&mut t, 0, "Sword of Hearth and Home");
    let w = on(&mut t, 0, "Craw Wurm");
    let m = on(&mut t, 0, "Mulldrifter");
    wear(&mut t, s, w);
    let mut l = vec!["Craw Wurm"; 30];
    l[3] = "Forest";
    deck(&mut t, 0, &l);
    t.hit(&[(w, 1)]);
    assert_eq!((there(&t, 0, "Forest"), t.0.pl[0].hand.len(), there(&t, 0, "Mulldrifter"), t.0.idx(m).is_none()), (1, 2, 1, true), "{:?}", t.0.log);
    assert!(!perm(&t, find(&t, 0, "Forest")).tapped);
}
#[test]
fn maze_stops_one_attacker() {
    let mut t = field();
    let m = on(&mut t, 0, "Maze of Ith");
    assert!(!can_pay(&t, 0, "{1}") && !t.0.legal(0, Action::Ability(m, 0, 0)), "nobody attacks");
    let (a, b) = (on(&mut t, 1, "Craw Wurm"), on(&mut t, 1, "Llanowar Elves"));
    strike(&mut t, 1, &[(a, 0), (b, 0)]);
    assert_eq!((t.life(0), perm(&t, a).tapped, perm(&t, b).tapped, perm(&t, m).tapped), (39, false, true, true));
    // no land for an opening hand
    let h: Vec<CardId> = ["Maze of Ith", "Forest", "Craw Wurm"].iter().map(|n| id(&t, n)).collect();
    assert_eq!(t.0.hand_kind(&h).0, 1);
}
#[test]
fn trickery_gives_another_card() {
    let mut t = field();
    hold(&mut t, 0, "Tibalt's Trickery");
    lands(&mut t, 0, "Mountain", 2);
    deck(&mut t, 1, &["Island", "Ornithopter", "Forest", "Swamp", "Forest", "Forest", "Forest"]);
    turn_of(&mut t, 1);
    // three mana are no reason
    cast(&mut t, 1, "Goblin Instigator", 0);
    assert_eq!((there(&t, 1, "Goblin Instigator"), t.0.pl[0].hand.len()), (1, 1));
    for q in 0..4 { if q != 1 { t.0.pl[q].life = 7 } }
    for _ in 0..8 { on(&mut t, 1, "Craw Wurm"); }
    cast(&mut t, 1, "Rune-Scarred Demon", 0);
    let _ = there(&t, 1, "Rune-Scarred Demon");
    let mut t = field();
    hold(&mut t, 0, "Tibalt's Trickery");
    lands(&mut t, 0, "Mountain", 2);
    on(&mut t, 0, "Craw Wurm");
    on(&mut t, 0, "Serra Angel");
    on(&mut t, 0, "Colossal Dreadmaw");
    deck(&mut t, 1, &["Island", "Ornithopter", "Forest", "Swamp", "Forest", "Forest", "Forest"]);
    turn_of(&mut t, 1);
    cast(&mut t, 1, "Wrath of God", 0);
    assert_eq!((there(&t, 0, "Serra Angel"), there(&t, 1, "Ornithopter"), in_gy(&t, 1, "Wrath of God")), (1, 1, 1), "{:?}", t.0.log);
    let n = t.0.pl[1].gy.len() - 1;
    assert!((1..=3).contains(&n) && size(&t, 1) == 6 - n);
}
#[test]
fn culling_ritual_pays_back() {
    let mut t = field();
    for n in ["Sol Ring", "Llanowar Elves", "Goblin 1/1"] { on(&mut t, 1, n); }
    on(&mut t, 1, "Craw Wurm");
    on(&mut t, 1, "Forest");
    let f = hold(&mut t, 0, "Culling Ritual");
    t.0.pl[0].pool = [0, 0, 2, 0, 2, 0];
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!((pool(&t, 0), t.0.bf.len()), (3, 2));
}
#[test]
fn torment_lets_them_choose() {
    let mut t = field();
    for q in 1..4 { t.0.pl[q].hand.clear() }
    lands(&mut t, 2, "Island", 3);
    cast(&mut t, 0, "Torment of Hailfire", 4);
    // lands aren't enough
    assert_eq!((lives(&t), there(&t, 2, "Island")), ([40, 28, 28, 28], 3));
    let mut t = field();
    for _ in 0..3 { on(&mut t, 1, "Goblin 1/1"); hold(&mut t, 1, "Forest"); }
    t.0.pl[1].life = 3;
    cast(&mut t, 0, "Torment of Hailfire", 6);
    assert_eq!((t.life(1), there(&t, 1, "Goblin 1/1"), t.0.pl[1].hand.len()), (3, 0, 0));
    cast(&mut t, 0, "Torment of Hailfire", 1);
    assert!(!t.0.pl[1].alive);
}
#[test]
fn sweepers_that_spare_a_type() {
    let board = || {
        let mut t = field();
        for n in ["Llanowar Elves", "Llanowar Elves", "Realmwalker"] { on(&mut t, 0, n); }
        let e = on(&mut t, 0, "Llanowar Elves");
        grow(&mut t, e, 4);
        for q in 1..4 { on(&mut t, q, "Craw Wurm"); on(&mut t, q, "Goblin 1/1"); }
        t
    };
    let mut t = board();
    cast(&mut t, 0, "Kindred Dominance", 0);
    // changelings are every type
    assert_eq!((there(&t, 0, "Llanowar Elves"), there(&t, 0, "Realmwalker"), t.0.bf.len()), (3, 1, 4), "{:?}", t.0.log);
    assert!(said(&t, "chooses Elf") || said(&t, "chooses Druid"));
    let mut t = board();
    cast(&mut t, 0, "Raise the Palisade", 0);
    assert_eq!((t.0.bf.len(), in_hand(&t, 2, "Craw Wurm")), (4, 1));
    // its own creatures of other types go as well
    let mut t = board();
    on(&mut t, 0, "Ornithopter");
    cast(&mut t, 0, "Raise the Palisade", 0);
    assert_eq!(in_hand(&t, 0, "Ornithopter"), 1);
}
#[test]
fn opulence_pays_whoever_attacks() {
    let mut t = field();
    enter(&mut t, 0, "Curse of Opulence");
    let c = t.0.bf[0].id;
    { let i = t.0.idx(c).unwrap(); t.0.bf[i].mark = Some(3); }
    let a = on(&mut t, 1, "Craw Wurm");
    strike(&mut t, 1, &[(a, 3)]);
    assert_eq!((there(&t, 0, "Gold"), there(&t, 1, "Gold")), (1, 1));
    let b = on(&mut t, 0, "Craw Wurm");
    strike(&mut t, 0, &[(b, 3)]);
    assert_eq!((there(&t, 0, "Gold"), there(&t, 1, "Gold")), (2, 1));
    t.0.pl[0].pool = [0; 6];
    strike(&mut t, 0, &[(b, 1)]);
    assert_eq!(there(&t, 0, "Gold"), 2);
    // it needn't be untapped
    for m in &mut t.0.bf { m.tapped = true }
    let _ = can_pay(&t, 0, "{2}");
    // it goes with the player
    t.0.pl[3].life = 0;
    t.0.settle();
    assert_eq!(there(&t, 0, "Curse of Opulence"), 0);
}
#[test]
fn assault_goes_on_while_it_pays() {
    let mut t = field();
    on(&mut t, 0, "Aggravated Assault");
    let w = on(&mut t, 0, "Craw Wurm");
    let s = on(&mut t, 0, "Sword of Feast and Famine");
    wear(&mut t, s, w);
    lands(&mut t, 0, "Mountain", 5);
    t.0.finish_turn();
    // eight damage a combat, five lands pay for each: fifteen combats
    assert!(t.0.over, "{:?}", lives(&t));
    // once without the Sword, and only after the first attack
    let mut t = field();
    on(&mut t, 0, "Aggravated Assault");
    on(&mut t, 0, "Craw Wurm");
    lands(&mut t, 0, "Mountain", 5);
    t.0.finish_turn();
    assert_eq!(lives(&t)[1..].iter().sum::<i32>(), 108);
    // nothing attacks: nothing is paid
    let mut t = field();
    let a = on(&mut t, 0, "Aggravated Assault");
    lands(&mut t, 0, "Mountain", 5);
    t.0.finish_turn();
    let _ = a;
    assert_eq!(t.untapped(0), 6);
}
#[test]
fn aurelia_and_the_glove_once_a_turn() {
    let mut t = field();
    on(&mut t, 0, "Aurelia, the Warleader");
    t.0.finish_turn();
    assert_eq!(lives(&t)[1..].iter().sum::<i32>(), 114);
    let mut t = field();
    let g = on(&mut t, 0, "Genji Glove");
    let w = on(&mut t, 0, "Craw Wurm");
    wear(&mut t, g, w);
    t.0.finish_turn();
    // six twice in each of two combats
    assert_eq!(lives(&t)[1..].iter().sum::<i32>(), 96);
}
#[test]
fn nantuko_bestowed_and_not() {
    let mut t = field();
    let w = on(&mut t, 0, "Craw Wurm");
    cast(&mut t, 0, "Springheart Nantuko", 1);
    let n = find(&t, 0, "Springheart Nantuko");
    assert_eq!((t.pt(w), perm(&t, n).types & CREATURE, perm(&t, n).attached), ((7, 5), 0, w));
    lands(&mut t, 0, "Forest", 2);
    enter(&mut t, 0, "Forest");
    // two of the three lands pay for a copy
    assert_eq!((there(&t, 0, "Craw Wurm"), there(&t, 0, "Insect 1/1 green"), t.untapped(0)), (2, 0, 4), "{:?}", t.0.log);
    enter(&mut t, 0, "Forest");
    enter(&mut t, 0, "Forest");
    let mut t2 = field();
    std::mem::swap(&mut t, &mut t2);
    // it stays as a creature when its host goes, and makes Insects
    let mut t = t2;
    kill(&mut t, w);
    assert_eq!((perm(&t, n).types & CREATURE != 0, t.pt(n)), (true, (1, 1)));
    let had = there(&t, 0, "Insect 1/1 green");
    enter(&mut t, 0, "Forest");
    assert_eq!(there(&t, 0, "Insect 1/1 green"), had + 1);
    // cast for its mana cost it is a creature at once
    let mut t = field();
    on(&mut t, 0, "Craw Wurm");
    cast(&mut t, 0, "Springheart Nantuko", 0);
    let n = find(&t, 0, "Springheart Nantuko");
    assert_eq!((perm(&t, n).attached, perm(&t, n).types & CREATURE != 0), (0, true));
}
#[test]
fn reversal_copies_and_returns() {
    let mut t = field();
    hold(&mut t, 0, "Narset's Reversal");
    lands(&mut t, 0, "Island", 2);
    turn_of(&mut t, 1);
    for n in ["Craw Wurm", "Serra Angel", "Colossal Dreadmaw"] { on(&mut t, 0, n); }
    lands(&mut t, 1, "Craw Wurm", 1);
    cast(&mut t, 1, "Swords to Plowshares", 0);
    // the copy takes theirs, the card is in hand again
    assert_eq!((in_hand(&t, 1, "Swords to Plowshares"), there(&t, 1, "Craw Wurm"), t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & CREATURE != 0).count()), (1, 0, 3), "{:?}", t.0.log);
    // creature spells are safe
    let mut t = field();
    hold(&mut t, 0, "Narset's Reversal");
    lands(&mut t, 0, "Island", 2);
    turn_of(&mut t, 1);
    cast(&mut t, 1, "Rune-Scarred Demon", 0);
    assert_eq!(there(&t, 1, "Rune-Scarred Demon"), 1);
}
#[test]
fn horror_returns_something_with_each_spell() {
    let mut t = field();
    on(&mut t, 0, "Hullbreaker Horror");
    on(&mut t, 1, "Craw Wurm");
    on(&mut t, 1, "Forest");
    on(&mut t, 0, "Sol Ring");
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!((in_hand(&t, 1, "Craw Wurm"), there(&t, 0, "Sol Ring"), there(&t, 1, "Forest")), (1, 1, 1));
    // in answer to a spell, even one that can't be countered, with any instant
    let mut t = field();
    on(&mut t, 0, "Hullbreaker Horror");
    on(&mut t, 0, "Serra Angel");
    on(&mut t, 0, "Craw Wurm");
    hold(&mut t, 0, "Lightning Bolt");
    lands(&mut t, 0, "Mountain", 1);
    turn_of(&mut t, 1);
    cast(&mut t, 1, "Wrath of God", 0);
    assert_eq!((there(&t, 0, "Serra Angel"), in_hand(&t, 1, "Wrath of God"), in_gy(&t, 0, "Lightning Bolt")), (1, 1, 1), "{:?}", t.0.log);
    let mut t = field();
    for _ in 0..2 { on(&mut t, 0, "Serra Angel"); }
    on(&mut t, 0, "Hullbreaker Horror");
    hold(&mut t, 0, "Lightning Bolt");
    lands(&mut t, 0, "Mountain", 1);
    turn_of(&mut t, 1);
    cast(&mut t, 1, "Hullbreaker Horror", 0);
    assert_eq!(in_hand(&t, 1, "Hullbreaker Horror"), 1, "{:?}", t.0.log);
}
#[test]
fn horror_and_two_rocks() {
    let mut t = field();
    on(&mut t, 0, "Hullbreaker Horror");
    on(&mut t, 0, "Sol Ring");
    hold(&mut t, 0, "Mana Vault");
    on(&mut t, 1, "Craw Wurm");
    let combo = |t: &T| t.0.actions(0, false).into_iter().find(|a| matches!(a, Action::Combo(_)));
    t.0.act(0, combo(&t).unwrap());
    assert_eq!((there(&t, 1, "Craw Wurm"), pool(&t, 0) >= 60), (0, true));
    // both on the battlefield: nothing to cast
    let mut t = field();
    for n in ["Hullbreaker Horror", "Sol Ring", "Mana Vault"] { on(&mut t, 0, n); }
    assert!(combo(&t).is_none());
}
#[test]
fn sphere_grows_with_enchantments() {
    let mut t = field();
    on(&mut t, 0, "Sphere of Safety");
    on(&mut t, 0, "Phyrexian Arena");
    let (a, b) = (on(&mut t, 1, "Craw Wurm"), on(&mut t, 1, "Craw Wurm"));
    lands(&mut t, 1, "Forest", 3);
    strike(&mut t, 1, &[(a, 0), (b, 0)]);
    assert_eq!((t.life(0), t.untapped(1)), (34, 2));
    // others can be attacked for nothing
    let mut t = field();
    on(&mut t, 0, "Sphere of Safety");
    let a = on(&mut t, 1, "Craw Wurm");
    strike(&mut t, 1, &[(a, 3)]);
    assert_eq!(t.life(3), 34);
}
#[test]
fn littjara_copies_its_tribe() {
    let mut t = field();
    on(&mut t, 0, "Reflections of Littjara");
    cast(&mut t, 0, "Llanowar Elves", 0);
    let c = id(&t, "Llanowar Elves");
    let v: Vec<bool> = t.0.bf.iter().filter(|m| m.card == c).map(|m| m.copy).collect();
    assert_eq!(v, [true, false]);
    cast(&mut t, 0, "Craw Wurm", 0);
    assert_eq!(there(&t, 0, "Craw Wurm"), 1);
}
#[test]
fn tyrant_takes_everything() {
    let mut t = field();
    let h = on(&mut t, 0, "Hellkite Tyrant");
    lands(&mut t, 1, "Sol Ring", 4);
    lands(&mut t, 2, "Sol Ring", 1);
    t.hit(&[(h, 1)]);
    assert_eq!((there(&t, 0, "Sol Ring"), there(&t, 2, "Sol Ring")), (4, 1));
    lands(&mut t, 0, "Mind Stone", 15);
    next_turn(&mut t, 0);
    assert!(!t.0.over, "nineteen");
    on(&mut t, 0, "Ornithopter");
    next_turn(&mut t, 0);
    assert!(t.0.over);
}
#[test]
fn aqueous_form_and_eriette() {
    let mut t = field();
    let w = on(&mut t, 0, "Craw Wurm");
    cast(&mut t, 0, "Aqueous Form", 0);
    assert!(perm(&t, w).kw & UNBLOCKABLE != 0);
    for _ in 0..3 { on(&mut t, 1, "Craw Wurm"); }
    t.hit(&[(w, 1)]);
    assert_eq!(t.life(1), 34);
    let mut t = field();
    on(&mut t, 0, "Eriette of the Charmed Apple");
    let (a, b) = (on(&mut t, 1, "Craw Wurm"), on(&mut t, 1, "Craw Wurm"));
    let x = on(&mut t, 0, "Aqueous Form");
    wear(&mut t, x, a);
    strike(&mut t, 1, &[(a, 0), (b, 0)]);
    assert_eq!(t.life(0), 34);
    for m in &mut t.0.bf { m.tapped = false }
    strike(&mut t, 1, &[(a, 3)]);
    assert_eq!(t.life(3), 34);
    turn_of(&mut t, 0);
    t.0.end_turn();
    // one Aura: one life from each, and one life for her, not three
    assert_eq!(lives(&t), [35, 39, 39, 33]);
}
#[test]
fn inkshield_turns_damage_into_inklings() {
    let mut t = field();
    hold(&mut t, 0, "Inkshield");
    lands(&mut t, 0, "Plains", 4);
    lands(&mut t, 0, "Swamp", 1);
    let (a, b) = (on(&mut t, 1, "Craw Wurm"), on(&mut t, 1, "Goblin Instigator"));
    strike(&mut t, 1, &[(a, 0), (b, 3)]);
    assert_eq!((t.life(0), there(&t, 0, "Inkling 2/1"), t.life(3)), (40, 6, 39), "{:?}", t.0.log);
    // only this turn, and only combat damage
    next_turn(&mut t, 2);
    assert!(t.0.pl[0].ink.is_none());
}
#[test]
fn urza_taps_every_artifact() {
    let mut t = field();
    enter(&mut t, 0, "Urza, Lord High Artificer");
    let c = find(&t, 0, "Construct 0/0");
    on(&mut t, 0, "Ornithopter");
    on(&mut t, 0, "Sol Ring");
    assert_eq!(t.pt(c), (3, 3));
    // the token is summoning sick, and that doesn't matter; Sol Ring makes two, or one blue
    assert!(can_pay(&t, 0, "{U}{U}{2}") && can_pay(&t, 0, "{U}{U}{U}") && !can_pay(&t, 0, "{U}{U}{U}{1}") && !can_pay(&t, 0, "{5}"));
    let u = find(&t, 0, "Urza, Lord High Artificer");
    deck(&mut t, 0, &["Craw Wurm"]);
    rich(&mut t, 0);
    use_it(&mut t, 0, u, 0, 0);
    t.0.pl[0].pool = [0; 6];
    let e = From::Exile(0);
    assert!(can_cast(&t, 0, e, 1));
    // a land, too, while a drop is left
    let mut t = field();
    let u = on(&mut t, 0, "Urza, Lord High Artificer");
    deck(&mut t, 0, &["Forest"]);
    rich(&mut t, 0);
    use_it(&mut t, 0, u, 0, 0);
    assert!(t.0.legal(0, Action::Land(From::Exile(0))));
    t.0.pl[0].land_drops = 0;
    assert!(!t.0.legal(0, Action::Land(From::Exile(0))));
}
#[test]
fn evendo_at_twelve() {
    let mut t = field();
    let e = enter(&mut t, 0, "Evendo, Waking Haven");
    assert!(perm(&t, e).tapped);
    let w = on(&mut t, 0, "Craw Wurm");
    let d = on(&mut t, 0, "Colossal Dreadmaw");
    let k = (0..t.0.def(id(&t, "Evendo, Waking Haven")).r.act.len()).find(|&k| t.0.legal(0, Action::Ability(e, k as u8, w as i32))).unwrap() as u8;
    use_it(&mut t, 0, e, k, w as i32);
    use_it(&mut t, 0, e, k, d as i32);
    assert_eq!((perm(&t, e).charge, perm(&t, w).tapped), (12, true));
    lands(&mut t, 0, "Llanowar Elves", 2);
    lands(&mut t, 0, "Forest", 1);
    t.0.untap(e);
    for m in t.0.bf.iter_mut().filter(|m| m.types & CREATURE != 0) { m.tapped = true }
    // {G} from the Forest makes four
    assert!(can_pay(&t, 0, "{G}{G}{G}{G}") && !can_pay(&t, 0, "{5}"));
    { let i = t.0.idx(e).unwrap(); t.0.bf[i].charge = 11; }
    assert!(!can_pay(&t, 0, "{3}"));
}
#[test]
fn ripples_and_flux() {
    let mut t = field();
    let w = on(&mut t, 0, "Craw Wurm");
    grow(&mut t, w, 1);
    let e = on(&mut t, 0, "Llanowar Elves");
    cast(&mut t, 0, "Ripples of Potential", 0);
    // nothing threatens it: it only grows
    assert_eq!((t.pt(w), t.pt(e)), ((8, 6), (1, 1)));
    // the pilot does that at the end of somebody's turn, if it is worth a card
    let mut u = field();
    for _ in 0..3 { let e = on(&mut u, 0, "Llanowar Elves"); grow(&mut u, e, 1); }
    let v = on(&mut u, 0, "Craw Wurm");
    grow(&mut u, v, 3);
    hold(&mut u, 0, "Ripples of Potential");
    lands(&mut u, 0, "Island", 2);
    turn_of(&mut u, 3);
    u.0.finish_turn();
    assert_eq!(u.pt(v), (10, 8), "{:?}", u.0.log);
    // in answer to a sweeper what grew is gone for a while
    hold(&mut t, 0, "Ripples of Potential");
    lands(&mut t, 0, "Island", 2);
    turn_of(&mut t, 1);
    cast(&mut t, 1, "Wrath of God", 0);
    assert_eq!((t.0.idx(e).is_none(), there(&t, 0, "Craw Wurm")), (true, 0));
    next_turn(&mut t, 0);
    assert_eq!(there(&t, 0, "Craw Wurm"), 1, "{:?}", t.0.log);
    // a Spirit comes back bigger
    let mut t = field();
    on(&mut t, 0, "Mulldrifter");
    cast(&mut t, 0, "Essence Flux", 0);
    let m = find(&t, 0, "Mulldrifter");
    assert_eq!((t.0.pl[0].hand.len(), t.pt(m)), (2, (2, 2)));
    let mut t = field();
    on(&mut t, 0, "Spectral Sailor");
    cast(&mut t, 0, "Essence Flux", 0);
    assert_eq!(t.pt(find(&t, 0, "Spectral Sailor")), (2, 2));
}
#[test]
fn gardens_become_an_artifact() {
    let mut t = field();
    let g = on(&mut t, 0, "The Mycosynth Gardens");
    on(&mut t, 0, "Mind Stone");
    rich(&mut t, 0);
    assert!(!t.0.legal(0, Action::Ability(g, 0, 1)) && t.0.legal(0, Action::Ability(g, 0, 2)), "exactly X");
    use_it(&mut t, 0, g, 0, 2);
    assert_eq!(there(&t, 0, "Mind Stone"), 2);
    t.0.end_turn();
    assert_eq!((there(&t, 0, "Mind Stone"), perm(&t, g).types & LAND), (2, 0));
    // no tokens
    let mut t = field();
    let g = on(&mut t, 0, "The Mycosynth Gardens");
    on(&mut t, 0, "Treasure");
    rich(&mut t, 0);
    assert!(!t.0.legal(0, Action::Ability(g, 0, 0)));
    // {1} for a colour
    let mut t = field();
    on(&mut t, 0, "The Mycosynth Gardens");
    assert!(!can_pay(&t, 0, "{R}"));
    on(&mut t, 0, "Forest");
    assert!(can_pay(&t, 0, "{R}") && !can_pay(&t, 0, "{R}{R}"));
}
#[test]
fn ashaya_makes_forests_of_them() {
    let mut t = field();
    lands(&mut t, 0, "Forest", 3);
    let e = on(&mut t, 0, "Craw Wurm");
    let a = on(&mut t, 0, "Ashaya, Soul of the Wild");
    on(&mut t, 0, "Goblin 1/1");
    // three Forests, the Wurm and herself, no token
    assert_eq!((t.pt(a), perm(&t, e).types & LAND != 0, t.pt(e)), ((5, 5), true, (6, 4)));
    assert!(can_pay(&t, 0, "{G}{G}{G}{G}{G}") && !can_pay(&t, 0, "{6}"));
    t.0.refresh();
    assert_eq!(t.pt(a), (5, 5));
    // creatures that enter are lands that enter, and can't tap yet
    let n = there(&t, 0, "Insect 1/1 green");
    on(&mut t, 0, "Springheart Nantuko");
    assert_eq!(t.pt(a), (6, 6));
    enter(&mut t, 0, "Serra Angel");
    assert_eq!((there(&t, 0, "Insect 1/1 green"), t.pt(a)), (n + 1, (7, 7)));
    assert!(can_pay(&t, 0, "{6}") && !can_pay(&t, 0, "{7}"));
    // no nonland permanents any more
    let f: Filter = "permanent nonland opp".to_string().try_into().unwrap();
    assert!(!t.0.fits(&f, &t.0.view(t.0.idx(e).unwrap()), 1, 0));
    // without her they are what they were
    kill(&mut t, a);
    assert_eq!(perm(&t, e).types & LAND, 0);
}
#[test]
fn rituals_thrones_and_archways() {
    let mut t = field();
    cast_for(&mut t, 0, "Desperate Ritual", [0, 0, 0, 2, 0, 0]);
    assert_eq!(t.0.pl[0].pool[3], 3);
    let mut t = field();
    let r = on(&mut t, 0, "Throne of Eldraine");
    { let i = t.0.idx(r).unwrap(); t.0.bf[i].chosen = 16; }
    let f = hold(&mut t, 0, "Llanowar Elves");
    let g = hold(&mut t, 0, "Lightning Bolt");
    let h = hold(&mut t, 0, "Mulldrifter");
    let k = hold(&mut t, 0, "Abrupt Decay");
    lands(&mut t, 0, "Swamp", 1);
    on(&mut t, 1, "Goblin 1/1");
    assert!(can_cast(&t, 0, f, 0) && !can_cast(&t, 0, g, 0) && !can_cast(&t, 0, h, 0) && !can_cast(&t, 0, k, 0), "green and nothing else");
    // three green mana for two cards
    lands(&mut t, 0, "Swamp", 5);
    assert!(!t.0.legal(0, Action::Ability(r, 0, 0)));
    lands(&mut t, 0, "Forest", 3);
    use_it(&mut t, 0, r, 0, 0);
    assert_eq!((t.0.pl[0].hand.len(), t.untapped(0)), (6, 6));
    // the next spell has improvise
    let mut t = field();
    let w = on(&mut t, 0, "Archway of Innovation");
    lands(&mut t, 0, "Island", 3);
    lands(&mut t, 0, "Ornithopter", 3);
    let f = hold(&mut t, 0, "Mulldrifter");
    assert!(!can_cast(&t, 0, f, 0) && t.0.tinkers(0, w));
    use_it(&mut t, 0, w, 0, 0);
    assert!(can_cast(&t, 0, f, 0));
    t.0.act(0, Action::Cast(f, 0));
    assert!(there(&t, 0, "Mulldrifter") == 1 && !t.0.pl[0].tinker);
}
#[test]
fn colossus_poisons_and_comes_back() {
    let mut t = field();
    let b = on(&mut t, 0, "Blightsteel Colossus");
    t.hit(&[(b, 1)]);
    assert!(!t.0.pl[1].alive);
    let mut t = field();
    let n = size(&t, 0);
    hold(&mut t, 0, "Blightsteel Colossus");
    t.0.discard_worst(0);
    t.0.settle();
    assert_eq!((in_gy(&t, 0, "Blightsteel Colossus"), size(&t, 0)), (0, n + 1));
}
#[test]
fn devoted_druid_untaps_once() {
    let mut t = field();
    let d = on(&mut t, 0, "Devoted Druid");
    assert!(can_pay(&t, 0, "{G}{G}") && !can_pay(&t, 0, "{3}"));
    t.0.pay_now(0, &"{G}".to_string().try_into().unwrap());
    assert_eq!(perm(&t, d).counters, 0);
    t.0.untap(d);
    t.0.pay_now(0, &"{G}{G}".to_string().try_into().unwrap());
    assert_eq!((perm(&t, d).counters, perm(&t, d).tapped), (-1, true));
    // the second one would kill it: a person may, a pilot doesn't
    t.0.untap(d);
    assert!(!can_pay(&t, 0, "{2}") && t.0.legal(0, Action::Ability(d, 0, 0)) && !t.0.actions(0, false).contains(&Action::Ability(d, 0, 0)));
    t.0.act(0, Action::Ability(d, 0, 0));
    assert!(t.0.idx(d).is_none());
}
#[test]
fn circle_shelter_and_chain() {
    let mut t = field();
    on(&mut t, 0, "Teleportation Circle");
    on(&mut t, 0, "Mulldrifter");
    t.0.end_turn();
    assert_eq!(t.0.pl[0].hand.len(), 2);
    // Shelter saves from red, white, ...
    let mut t = field();
    on(&mut t, 0, "Serra Angel");
    hold(&mut t, 0, "Sejiri Shelter");
    lands(&mut t, 0, "Plains", 2);
    turn_of(&mut t, 1);
    cast(&mut t, 1, "Swords to Plowshares", 0);
    assert_eq!(there(&t, 0, "Serra Angel"), 1);
    t.0.pl[0].hand.clear();
    // or it is a land
    let f = hold(&mut t, 0, "Sejiri Shelter");
    turn_of(&mut t, 0);
    t.0.act(0, Action::Land(f));
    assert_eq!(there(&t, 0, "Sejiri Glacier"), 1);
    // Chain of Vapor goes on only for a price
    let mut t = field();
    let w = on(&mut t, 1, "Craw Wurm");
    lands(&mut t, 1, "Forest", 3);
    on(&mut t, 0, "Serra Angel");
    cast(&mut t, 0, "Chain of Vapor", 0);
    assert_eq!((t.0.idx(w).is_none(), there(&t, 1, "Forest"), there(&t, 0, "Serra Angel")), (true, 3, 1));
    let mut t = field();
    on(&mut t, 1, "Craw Wurm");
    lands(&mut t, 1, "Forest", 8);
    let b = on(&mut t, 0, "Blightsteel Colossus");
    cast(&mut t, 0, "Chain of Vapor", 0);
    assert_eq!((there(&t, 1, "Forest"), t.0.idx(b).is_none()), (7, true), "{:?}", t.0.log);
}
#[test]
fn production_wins_with_eight() {
    let mut t = field();
    let s = on(&mut t, 0, "Mind Stone");
    cast(&mut t, 0, "Mechanized Production", 0);
    assert_eq!(perm(&t, find(&t, 0, "Mechanized Production")).attached, s);
    next_turn(&mut t, 0);
    assert_eq!(there(&t, 0, "Mind Stone"), 2);
    // eight of another name do as well, and tokens count by their name
    lands(&mut t, 0, "Treasure", 8);
    next_turn(&mut t, 0);
    assert!(t.0.over);
}
#[test]
fn zurgo_draws_or_drains() {
    let mut t = field();
    let z = on(&mut t, 0, "Zurgo Stormrender");
    on(&mut t, 1, "Colossal Dreadmaw");
    t.hit(&[(z, 2)]);
    assert_eq!((t.life(2), there(&t, 0, "Warrior 1/1")), (36, 1));
    t.0.end_turn();
    assert_eq!((there(&t, 0, "Warrior 1/1"), lives(&t)[1..].to_vec(), t.0.pl[0].hand.len()), (0, vec![39, 35, 39], 0));
    let mut t = field();
    on(&mut t, 0, "Zurgo Stormrender");
    let g = on(&mut t, 0, "Goblin 1/1");
    { let i = t.0.idx(g).unwrap(); t.0.bf[i].attacking = Some(1); }
    kill(&mut t, g);
    assert_eq!((t.0.pl[0].hand.len(), t.life(1)), (1, 40));
}
#[test]
fn kaalia_cheats() {
    let mut t = field();
    let k = on(&mut t, 0, "Kaalia of the Vast");
    hold(&mut t, 0, "Craw Wurm");
    hold(&mut t, 0, "Rune-Scarred Demon");
    t.hit(&[(k, 1)]);
    assert_eq!((t.life(1), there(&t, 0, "Rune-Scarred Demon"), there(&t, 0, "Craw Wurm")), (32, 1, 0));
}
#[test]
fn walls_march() {
    for (n, wurm) in [("Arcades, the Strategist", 6), ("Felothar the Steadfast", 4)] {
        let mut t = field();
        let w = on(&mut t, 0, "Wall of Omens");
        let c = on(&mut t, 0, "Craw Wurm");
        t.0.refresh();
        assert!(!t.0.can_attack(perm(&t, w)));
        on(&mut t, 0, n);
        assert!(t.0.can_attack(perm(&t, w)), "{n}");
        t.hit(&[(w, 1), (c, 2)]);
        assert_eq!((t.life(1), t.life(2)), (36, 40 - wurm));
        // whatever else keeps it at home still does
        let p = on(&mut t, 1, "Pacifism");
        wear(&mut t, p, w);
        for m in &mut t.0.bf { m.tapped = false }
        assert!(!t.0.can_attack(perm(&t, w)));
        // and it isn't for the others
        let o = on(&mut t, 1, "Wall of Omens");
        turn_of(&mut t, 1);
        assert!(!t.0.can_attack(perm(&t, o)));
    }
    let mut t = field();
    on(&mut t, 0, "Arcades, the Strategist");
    enter(&mut t, 0, "Craw Wurm");
    assert_eq!(t.0.pl[0].hand.len(), 0);
    enter(&mut t, 0, "Wall of Omens");
    assert_eq!(t.0.pl[0].hand.len(), 2);
    let mut t = field();
    let f = on(&mut t, 0, "Felothar the Steadfast");
    let w = on(&mut t, 0, "Craw Wurm");
    rich(&mut t, 0);
    for _ in 0..4 { hold(&mut t, 0, "Forest"); }
    use_it(&mut t, 0, f, 0, w as i32);
    // four cards, then six go
    assert_eq!(t.0.pl[0].hand.len(), 2);
}
#[test]
fn specimen_takes_the_blow() {
    let mut t = field();
    let d = on(&mut t, 0, "Rune-Scarred Demon");
    hold(&mut t, 0, "Hydroelectric Specimen");
    lands(&mut t, 0, "Island", 3);
    turn_of(&mut t, 1);
    cast(&mut t, 1, "Swords to Plowshares", 0);
    assert_eq!((t.0.idx(d).is_some(), there(&t, 0, "Hydroelectric Specimen")), (true, 0), "{:?}", t.0.log);
    // not where it couldn't be a target
    let mut t = field();
    let d = on(&mut t, 0, "The Great Henge");
    hold(&mut t, 0, "Hydroelectric Specimen");
    lands(&mut t, 0, "Island", 3);
    turn_of(&mut t, 1);
    cast(&mut t, 1, "Rakdos Charm", 0);
    let _ = d;
    assert_eq!(in_hand(&t, 0, "Hydroelectric Specimen"), 1);
}
#[test]
fn a_person_and_pilots_play_with_arms() {
    use crate::human::{Auto, Human};
    let n = std::env::var("COUNT").ok().and_then(|x| x.parse().ok()).unwrap_or(9);
    let db = field().0.db;
    let k = db.decks.iter().position(|d| d.slug == "arms").unwrap();
    for seed in 0..n {
        let auto = if seed % 3 == 0 { Auto::Hints } else { Auto::Random(Rng(seed + 1)) };
        let mut g = Game::new(db, set(), &[k, k, 0, k], seed + 2700);
        g.log = Some(vec![]);
        g.human = Some(Box::new(Human { auto: Some((auto, vec![])), ..Human::new(if seed % 4 == 3 { 200 } else { (seed % 2) as u8 }, vec![]) }));
        g.mulligans();
        g.play();
        assert!(g.over, "seed {seed}");
        assert!(!g.log.as_ref().unwrap().iter().any(|l| l.contains("trigger limit")), "seed {seed}: a loop");
        for a in &g.human.as_ref().unwrap().auto.as_ref().unwrap().1 { super::seat::sound(a) }
    }
}

// ==== commanders with rules of their own (cards in staples_court.json)
fn court() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &["sai".into(), "ghalta".into(), "gisa".into()], vec![("court".into(), include_str!("staples_court.json").into())]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("court"), k("court"), k("sai"), k("ghalta")], 7));
    t.0.turn = 5;
    t.0.pl[0].land_drops = 1;
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false }
    t.0.log = Some(vec![]);
    t
}
/// The same with these cards in the command zone.
fn led(commander: &str, partner: Option<&str>) -> T {
    let mut d: serde_json::Value = serde_json::from_str(include_str!("staples_court.json")).unwrap();
    d["commander"] = commander.into();
    if let Some(p) = partner { d["partner"] = p.into() }
    let db: &'static Db = Box::leak(Box::new(Db::load_with(".", &["sai".into(), "ghalta".into()], vec![("led".into(), d.to_string())]).unwrap()));
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("led"), k("sai"), k("ghalta"), k("sai")], 7));
    t.0.turn = 5;
    t.0.pl[0].land_drops = 1;
    for q in &mut t.0.pl { q.hand.clear() }
    t.0.log = Some(vec![]);
    t
}
fn can_use(t: &T, p: u8, x: u32, k: u8, n: i32) -> bool { t.0.legal(p, Action::Ability(x, k, n)) }
fn all_there(t: &T, p: u8, n: &str) -> Vec<u32> { let c = id(t, n); t.0.bf.iter().filter(|m| m.ctrl == p && m.card == c).map(|m| m.id).collect() }

#[test]
fn krrik_pays_black_with_life() {
    let mut t = court();
    lands(&mut t, 0, "Mountain", 1);
    let f = hold(&mut t, 0, "Murder");
    assert!(!can_cast(&t, 0, f, 0));
    let k = on(&mut t, 0, "K'rrik, Son of Yawgmoth");
    let w = on(&mut t, 1, "Craw Wurm");
    assert!(can_cast(&t, 0, f, 0));
    t.0.act(0, Action::Cast(f, 0));
    // {1} by the Mountain, {B}{B} for 4 life, and a black spell was cast
    assert_eq!((t.life(0), t.pt(k), t.0.idx(w).is_some()), (36, (3, 3), false));
    // abilities too, and no other colour
    assert!(can_pay(&t, 0, "{B}{B}{B}") && !can_pay(&t, 0, "{R}") && !can_pay(&t, 0, "{1}{B}") && !can_pay(&t, 1, "{B}"));
    // no more life than there is
    t.0.pl[0].life = 4;
    assert!(can_pay(&t, 0, "{B}") && !can_pay(&t, 0, "{B}{B}"));
    // with mana as long as there is any
    t.0.pl[0].life = 20;
    lands(&mut t, 0, "Swamp", 2);
    t.0.pay_now(0, &"{B}{B}".to_string().try_into().unwrap());
    assert_eq!(t.life(0), 20);
}
#[test]
fn krriks_own_cost_and_the_tax() {
    let mut t = led("K'rrik, Son of Yawgmoth", None);
    lands(&mut t, 0, "Mountain", 4);
    assert!(can_cast(&t, 0, From::Cmd, 0));
    t.0.pl[0].tax = 2;
    assert!(!can_cast(&t, 0, From::Cmd, 0));
    lands(&mut t, 0, "Mountain", 2);
    t.0.act(0, Action::Cast(From::Cmd, 0));
    assert_eq!((t.life(0), there(&t, 0, "K'rrik, Son of Yawgmoth")), (34, 1));
}
#[test]
fn sephiroth_turns_at_the_fourth_death() {
    let mut t = court();
    let s = on(&mut t, 0, "Sephiroth, Fabled SOLDIER");
    let v: Vec<u32> = (0..4).map(|k| on(&mut t, k % 2, "Ornithopter")).collect();
    for &x in &v[..3] { kill(&mut t, x); t.0.settle() }
    assert_eq!((t.life(0), there(&t, 0, "Sephiroth, Fabled SOLDIER"), lives(&t)[1..].iter().sum::<i32>()), (43, 1, 117));
    grow(&mut t, s, 1);
    t.0.bf[0].dmg = 0;
    kill(&mut t, v[3]);
    t.0.settle();
    // another card now, the same permanent, and an emblem that stays
    assert_eq!((there(&t, 0, "Sephiroth, One-Winged Angel"), t.pt(s), t.0.pl[0].emblems.len()), (1, (6, 6), 1));
    // the emblem sees every creature, his own death too
    kill(&mut t, s);
    t.0.settle();
    assert_eq!((t.life(0), in_gy(&t, 0, "Sephiroth, Fabled SOLDIER")), (45, 1));
    let g = on(&mut t, 1, "Ornithopter");
    kill(&mut t, g);
    t.0.settle();
    assert_eq!(t.life(0), 46);
}
#[test]
fn sephiroth_not_over_two_turns() {
    let mut t = court();
    on(&mut t, 0, "Sephiroth, Fabled SOLDIER");
    for k in 0..4 {
        if k == 2 { t.0.phase = Phase::Main2; t.0.end_turn(); next_turn(&mut t, 1) }
        let x = on(&mut t, 1, "Ornithopter");
        kill(&mut t, x);
        t.0.settle();
    }
    assert_eq!(there(&t, 0, "Sephiroth, Fabled SOLDIER"), 1);
}
#[test]
fn the_one_winged_angel_draws_for_the_others() {
    let mut t = court();
    let s = on(&mut t, 0, "Sephiroth, Fabled SOLDIER");
    run_as(&mut t, s, r#"[{"do":"turn_into","name":"Sephiroth, One-Winged Angel"}]"#);
    for _ in 0..2 { on(&mut t, 0, "Goblin 1/1"); }
    lands(&mut t, 0, "Swamp", 2);
    t.hit(&[(s, 1)]);
    // lands aren't creatures
    assert_eq!((t.life(1), there(&t, 0, "Swamp")), (35, 2));
    assert_eq!(t.0.pl[0].hand.len(), 2 - there(&t, 0, "Goblin 1/1"));
}
/// An effect of this permanent.
fn run_as(t: &mut T, x: u32, fx: &str) {
    let fx: &'static [Fx] = Vec::leak(serde_json::from_str::<Vec<Fx>>(fx).unwrap());
    let v = t.0.view(t.0.idx(x).unwrap());
    let mut c = t.0.ctx(v.ctrl, v);
    t.0.run(fx, &mut c);
    t.0.settle();
}
#[test]
fn shorikai_draws_and_its_pilots_crew() {
    let mut t = court();
    let s = on(&mut t, 0, "Shorikai, Genesis Engine");
    lands(&mut t, 0, "Island", 1);
    use_it(&mut t, 0, s, 0, 0);
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].gy.len(), there(&t, 0, "Pilot 1/1")), (1, 1, 1));
    assert_eq!(perm(&t, s).types & CREATURE, 0);
    // three Pilots crew 8 (3 each), two don't
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].tapped = false;
    on(&mut t, 0, "Pilot 1/1");
    assert!(t.0.crew_plan(s).is_none());
    on(&mut t, 0, "Pilot 1/1");
    let (crew, better) = t.0.crew_plan(s).unwrap();
    assert!(crew.len() == 3 && better);
}
#[test]
fn shorikai_kills_with_commander_damage() {
    let mut t = led("Shorikai, Genesis Engine", None);
    rich(&mut t, 0);
    t.0.act(0, Action::Cast(From::Cmd, 0));
    let s = find(&t, 0, "Shorikai, Genesis Engine");
    let i = t.0.idx(s).unwrap();
    (t.0.bf[i].sick, t.0.bf[i].crewed) = (false, true);
    t.0.refresh();
    t.hit(&[(s, 1)]);
    assert_eq!((t.life(1), t.0.pl[1].cmd_dmg[0]), (32, 8));
}
#[test]
fn yuriko_from_the_command_zone() {
    let mut t = led("Yuriko, the Tiger's Shadow", None);
    t.0.pl[0].tax = 4;
    let g = on(&mut t, 0, "Goblin 1/1");
    lands(&mut t, 0, "Island", 1);
    lands(&mut t, 0, "Swamp", 1);
    deck(&mut t, 0, &["Forest", "Craw Wurm"]);
    t.hit(&[(g, 1)]);
    // no tax for it, none added; the Goblin is gone, and everybody loses 6
    assert_eq!((t.0.pl[0].tax, there(&t, 0, "Yuriko, the Tiger's Shadow"), in_hand(&t, 0, "Craw Wurm")), (4, 1, 1), "{:?}", t.0.log);
    assert_eq!(lives(&t), [40, 33, 34, 34]);
    // that is no damage
    assert_eq!(t.0.pl[2].dmg_turn, 0);
}
#[test]
fn yuriko_only_for_an_unblocked_attacker() {
    let mut t = led("Yuriko, the Tiger's Shadow", None);
    lands(&mut t, 0, "Island", 1);
    lands(&mut t, 0, "Swamp", 1);
    assert!(!t.0.legal(0, Action::Cast(From::Cmd, SNEAK)));
    // others with ninjutsu aren't cast from there (and each Ninja triggers her)
    let y = on(&mut t, 0, "Yuriko, the Tiger's Shadow");
    let n = on(&mut t, 0, "Phantom Ninja");
    deck(&mut t, 0, &["Forest", "Divination", "Opt"]);
    t.hit(&[(y, 1), (n, 2)]);
    assert_eq!(lives(&t), [40, 35, 34, 36]);
}
#[test]
fn kefka_draws_for_the_types_discarded() {
    let mut t = court();
    hold(&mut t, 1, "Craw Wurm");
    hold(&mut t, 2, "Forest");
    hold(&mut t, 3, "Ornithopter");
    enter(&mut t, 0, "Kefka, Court Mage");
    // creature, land, artifact creature: three types
    assert_eq!(t.0.pl[0].hand.len(), 3);
    let mut t = court();
    enter(&mut t, 0, "Kefka, Court Mage");
    assert_eq!(t.0.pl[0].hand.len(), 0);
}
#[test]
fn the_ruler_of_ruin_draws_in_his_own_turn() {
    let mut t = court();
    let k = on(&mut t, 0, "Kefka, Court Mage");
    for q in 1..4 { on(&mut t, q, "Forest"); }
    grow(&mut t, k, 1);
    rich(&mut t, 0);
    use_it(&mut t, 0, k, 0, 0);
    assert_eq!((there(&t, 0, "Kefka, Ruler of Ruin"), t.pt(k), [1, 2, 3].map(|q| there(&t, q, "Forest"))), (1, (6, 8), [0, 0, 0]));
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!(t.0.pl[0].hand.len(), 3);
    // his player's own loss doesn't count, nor what others lose in their turns
    run(&mut t, 0, r#"[{"do":"lose_life","n":2,"who":"you"}]"#);
    turn_of(&mut t, 1);
    run(&mut t, 0, r#"[{"do":"lose_life","n":2,"who":"opps"}]"#);
    assert_eq!(t.0.pl[0].hand.len(), 3);
}
#[test]
fn wilhelt_replaces_zombies_once() {
    let mut t = court();
    on(&mut t, 0, "Wilhelt, the Rotcleaver");
    let z = on(&mut t, 0, "Diregraf Ghoul");
    kill(&mut t, z);
    t.0.settle();
    let d = find(&t, 0, "Zombie 2/2 decayed");
    // that one can't block, goes after its attack, and nothing comes for it
    assert_ne!(perm(&t, d).kw & CANT_BLOCK, 0);
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].sick = false;
    t.hit(&[(d, 1)]);
    assert_eq!((t.life(1), there(&t, 0, "Zombie 2/2 decayed")), (38, 0));
    // a token without decayed is replaced
    let w = on(&mut t, 0, "Zombie 2/2");
    kill(&mut t, w);
    t.0.settle();
    assert_eq!(there(&t, 0, "Zombie 2/2 decayed"), 1);
    // and not somebody else's
    let w = on(&mut t, 1, "Zombie 2/2");
    kill(&mut t, w);
    t.0.settle();
    assert_eq!(there(&t, 0, "Zombie 2/2 decayed") + there(&t, 1, "Zombie 2/2 decayed"), 1);
}
#[test]
fn wilhelt_trades_a_zombie_for_a_card() {
    let mut t = court();
    on(&mut t, 0, "Wilhelt, the Rotcleaver");
    on(&mut t, 0, "Zombie 2/2 decayed");
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    assert_eq!((there(&t, 0, "Zombie 2/2 decayed"), there(&t, 0, "Wilhelt, the Rotcleaver"), t.0.pl[0].hand.len()), (0, 1, 1));
}
#[test]
fn baylen_taps_tokens() {
    let mut t = court();
    let b = on(&mut t, 0, "Baylen, the Haymaker");
    let f = hold(&mut t, 0, "Counterspell");
    let v: Vec<u32> = (0..3).map(|_| on(&mut t, 0, "Goblin 1/1")).collect();
    assert!(can_pay(&t, 0, "{U}") && !can_pay(&t, 0, "{U}{U}"));
    let _ = (f, hold(&mut t, 0, "Opt"));
    // new tokens may be tapped, too
    let x = enter(&mut t, 0, "Goblin 1/1");
    assert!(can_pay(&t, 0, "{U}{U}") && !can_pay(&t, 0, "{3}"));
    let opt = From::Hand(1);
    t.0.act(0, Action::Cast(opt, 0));
    assert_eq!(v.iter().chain([&x]).filter(|&&x| perm(&t, x).tapped).count(), 2);
    // three for a card
    assert!(!can_use(&t, 0, b, 1, 0));
    for m in &mut t.0.bf { m.tapped = false }
    let n = t.0.pl[0].hand.len();
    use_it(&mut t, 0, b, 1, 0);
    assert_eq!(t.0.pl[0].hand.len(), n + 1);
    for m in &mut t.0.bf { m.tapped = false }
    use_it(&mut t, 0, b, 2, 0);
    assert_eq!((t.pt(b), perm(&t, b).kw & TRAMPLE != 0), ((7, 6), true));
    // creature cards that aren't tokens don't do
    let mut t = court();
    let b = on(&mut t, 0, "Baylen, the Haymaker");
    for _ in 0..4 { on(&mut t, 0, "Llanowar Elves"); }
    assert!(!can_use(&t, 0, b, 1, 0) && !can_use(&t, 0, b, 0, 0));
}
#[test]
fn ygra_makes_food_of_everybody() {
    let mut t = court();
    let y = on(&mut t, 0, "Ygra, Eater of All");
    let (a, b) = (on(&mut t, 0, "Craw Wurm"), on(&mut t, 1, "Hill Giant"));
    assert_eq!((perm(&t, a).types & ARTIFACT, perm(&t, b).types & ARTIFACT, perm(&t, y).types & ARTIFACT), (ARTIFACT, ARTIFACT, 0));
    kill(&mut t, b);
    t.0.settle();
    assert_eq!(t.pt(y), (8, 8));
    // eaten for 3 life, by her player and by the others
    rich(&mut t, 0);
    use_it(&mut t, 0, a, LENT, 0);
    assert_eq!((t.life(0), t.pt(y), in_gy(&t, 0, "Craw Wurm")), (43, (10, 10), 1));
    // ward: a Food
    turn_of(&mut t, 1);
    cast(&mut t, 1, "Swords to Plowshares", 0);
    assert!(t.0.idx(y).is_some());
    on(&mut t, 1, "Ornithopter");
    cast(&mut t, 1, "Swords to Plowshares", 0);
    assert!(t.0.idx(y).is_none() && there(&t, 1, "Ornithopter") == 0);
}
#[test]
fn toph_makes_lands_of_artifacts() {
    let mut t = court();
    on(&mut t, 0, "Toph, the First Metalbender");
    let o = on(&mut t, 0, "Ornithopter");
    let f = on(&mut t, 0, "Food");
    assert_eq!((perm(&t, o).types & LAND, perm(&t, f).types & LAND), (LAND, 0));
    // no mana from it, but landfall
    assert!(!can_pay(&t, 0, "{1}"));
    on(&mut t, 0, "Rampaging Baloths");
    enter(&mut t, 0, "Mind Stone");
    assert_eq!(there(&t, 0, "Beast 4/4"), 1);
    enter(&mut t, 0, "Food");
    assert_eq!(there(&t, 0, "Beast 4/4"), 1);
    // earthbend 2 at the end of the turn: it comes back tapped, and is an ordinary permanent then
    lands(&mut t, 0, "Forest", 1);
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    let e: Vec<u32> = t.0.bf.iter().filter(|m| m.rooted.is_some()).map(|m| m.id).collect();
    assert_eq!(e.len(), 1);
    let c = perm(&t, e[0]).card;
    kill(&mut t, e[0]);
    t.0.settle();
    assert!(!t.0.bf.iter().any(|m| m.rooted.is_some()) && t.0.bf.iter().rfind(|m| m.card == c).unwrap().tapped);
}
#[test]
fn kenriths_five() {
    let mut t = court();
    let k = on(&mut t, 0, "Kenrith, the Returned King");
    let n = enter(&mut t, 1, "Hill Giant");
    rich(&mut t, 0);
    use_it(&mut t, 0, k, 0, 0);
    // all creatures
    assert_eq!((perm(&t, n).kw & (TRAMPLE | HASTE), perm(&t, k).kw & HASTE), (TRAMPLE | HASTE, HASTE));
    use_it(&mut t, 0, k, 1, 0);
    assert_eq!((t.pt(k), t.pt(n)), ((6, 6), (3, 3)));
    use_it(&mut t, 0, k, 2, 0);
    use_it(&mut t, 0, k, 3, 0);
    assert_eq!((t.life(0), t.0.pl[0].hand.len()), (45, 1));
    assert!(!can_use(&t, 0, k, 4, 0));
    bury(&mut t, 0, &["Craw Wurm", "Memnite", "Forest"]);
    bury(&mut t, 1, &["Colossal Dreadmaw"]);
    use_it(&mut t, 0, k, 4, 0);
    assert_eq!((there(&t, 0, "Craw Wurm"), there(&t, 0, "Colossal Dreadmaw"), t.0.pl[1].gy.len()), (1, 0, 1));
}
#[test]
fn sauron_grows_an_army_and_a_hand() {
    let mut t = court();
    let s = on(&mut t, 0, "Sauron, the Dark Lord");
    turn_of(&mut t, 1);
    cast(&mut t, 1, "Opt", 0);
    cast(&mut t, 1, "Opt", 0);
    let a = find(&t, 0, "Orc Army 0/0");
    assert_eq!(t.pt(a), (2, 2));
    // not for his player's own spells
    turn_of(&mut t, 0);
    cast(&mut t, 0, "Llanowar Elves", 0);
    assert_eq!(t.pt(a), (2, 2));
    // the Army hits: the Ring, and four cards for an empty hand
    t.0.pl[0].hand.clear();
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].sick = false;
    t.hit(&[(a, 1)]);
    assert_eq!((t.0.pl[0].ring, t.0.pl[0].hand.len()), (1, 4), "{:?}", t.0.log);
    // ward: a legendary artifact or creature
    turn_of(&mut t, 1);
    on(&mut t, 1, "Craw Wurm");
    cast(&mut t, 1, "Swords to Plowshares", 0);
    assert!(t.0.idx(s).is_some());
    let k = on(&mut t, 1, "Shorikai, Genesis Engine");
    cast(&mut t, 1, "Swords to Plowshares", 0);
    assert!(t.0.idx(s).is_none() && t.0.idx(k).is_none());
}
#[test]
fn hearthhull_eats_lands() {
    let mut t = court();
    let h = on(&mut t, 0, "Hearthhull, the Worldseed");
    lands(&mut t, 0, "Forest", 3);
    assert!(!can_use(&t, 0, h, 0, find(&t, 0, "Forest") as i32) );
    let i = t.0.idx(h).unwrap();
    t.0.bf[i].charge = 2;
    t.0.refresh();
    let f = find(&t, 0, "Forest");
    use_it(&mut t, 0, h, 0, f as i32);
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].land_drops, there(&t, 0, "Forest"), lives(&t)[1]), (2, 2, 2, 40));
    // from 8 on a creature that burns for it
    let i = t.0.idx(h).unwrap();
    (t.0.bf[i].charge, t.0.bf[i].tapped) = (8, false);
    t.0.refresh();
    assert_eq!((t.pt(h), perm(&t, h).kw & (FLYING | VIGILANCE | HASTE)), ((6, 7), FLYING | VIGILANCE | HASTE));
    for m in &mut t.0.bf { m.tapped = false }
    let f = find(&t, 0, "Forest");
    use_it(&mut t, 0, h, 0, f as i32);
    assert_eq!(lives(&t), [40, 38, 38, 38]);
}
#[test]
fn hashaton_makes_zombies_of_what_is_discarded() {
    let mut t = court();
    on(&mut t, 0, "Hashaton, Scarab's Fist");
    lands(&mut t, 0, "Island", 6);
    hold(&mut t, 0, "Elvish Visionary");
    run(&mut t, 0, r#"[{"do":"discard"}]"#);
    let e = find(&t, 0, "Elvish Visionary");
    // black, 4/4, a Zombie and no Elf; it enters (a card), tapped
    let v = t.0.view(t.0.idx(e).unwrap());
    let (z, elf) = (t.0.db.sub_bit("Zombie"), t.0.db.sub_bit("Elf"));
    assert_eq!((t.pt(e), v.colors, v.subs & z != 0, v.subs & elf != 0, v.token, v.tapped), ((4, 4), 4, true, false, true, true));
    assert_eq!((t.0.pl[0].hand.len(), t.untapped(0)), (1, 4));
    // of several cards the pilot discards the creature
    let mut u = T(t.0.shallow());
    for n in ["Forest", "Craw Wurm", "Sol Ring"] { hold(&mut u, 0, n); }
    run(&mut u, 0, r#"[{"do":"discard"}]"#);
    assert_eq!(there(&u, 0, "Craw Wurm"), 1);
    // no creature card: nothing; no mana: nothing
    t.0.pl[0].hand.clear();
    hold(&mut t, 0, "Opt");
    run(&mut t, 0, r#"[{"do":"discard"}]"#);
    assert_eq!(t.untapped(0), 4);
    for m in &mut t.0.bf { m.tapped = true }
    hold(&mut t, 0, "Craw Wurm");
    run(&mut t, 0, r#"[{"do":"discard"}]"#);
    assert_eq!(there(&t, 0, "Craw Wurm"), 0);
}
#[test]
fn tidus_moves_a_counter_and_cheers_once() {
    let mut t = court();
    on(&mut t, 0, "Tidus, Yuna's Guardian");
    let w = on(&mut t, 0, "Craw Wurm");
    let a = on(&mut t, 0, "Air Elemental");
    let b = on(&mut t, 0, "Skyshroud Falcon");
    grow(&mut t, w, 3);
    t.0.phase = Phase::Combat;
    let v = t.0.card_view(t.0.deck(0).commander, 0);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    assert_eq!((perm(&t, w).counters, perm(&t, a).counters + perm(&t, b).counters), (2, 1), "{:?}", t.0.log);
    let n = t.0.pl[0].hand.len();
    t.hit(&[(a, 1), (b, 2)]);
    assert_eq!((t.0.pl[0].hand.len() - n, perm(&t, w).counters), (1, 3));
    // without counters nobody cheers
    let mut t = court();
    on(&mut t, 0, "Tidus, Yuna's Guardian");
    let a = on(&mut t, 0, "Air Elemental");
    t.hit(&[(a, 1)]);
    assert_eq!(t.0.pl[0].hand.len(), 0);
}
#[test]
fn azula_copies_while_she_attacks() {
    let mut t = court();
    let a = on(&mut t, 0, "Fire Lord Azula");
    // not before combat
    cast(&mut t, 0, "Lightning Bolt", 0);
    assert_eq!(lives(&t)[1..].iter().sum::<i32>(), 117);
    // in combat with her own mana, twice
    hold(&mut t, 0, "Lightning Bolt");
    let v = [on(&mut t, 2, "Hill Giant"), on(&mut t, 3, "Hill Giant")];
    t.hit(&[(a, 1)]);
    assert_eq!((v.iter().filter(|&&x| t.0.idx(x).is_some()).count(), in_gy(&t, 0, "Lightning Bolt")), (0, 2), "{:?}", t.0.log);
    assert_eq!(pool(&t, 0), 0);
}
#[test]
fn azula_waits_with_instants() {
    let mut t = court();
    on(&mut t, 0, "Fire Lord Azula");
    lands(&mut t, 0, "Mountain", 1);
    lands(&mut t, 0, "Swamp", 1);
    hold(&mut t, 0, "Lightning Bolt");
    hold(&mut t, 0, "Night's Whisper");
    assert!(!t.0.actions(0, false).iter().any(|a| a.cast().is_some()));
    t.0.phase = Phase::Main2;
    assert!(t.0.actions(0, false).iter().any(|a| a.cast().is_some()));
}
#[test]
fn alela_with_the_first_spell_of_each_other_turn() {
    let mut t = court();
    on(&mut t, 0, "Alela, Cunning Conqueror");
    cast(&mut t, 0, "Opt", 0);
    assert_eq!(there(&t, 0, "Faerie Rogue 1/1"), 0);
    for q in 1..3 {
        next_turn(&mut t, q);
        for _ in 0..2 { cast(&mut t, 0, "Opt", 0) }
        assert_eq!(there(&t, 0, "Faerie Rogue 1/1"), q as usize);
    }
    // a Faerie hits: goad what the damaged player has
    let (x, y) = (on(&mut t, 1, "Craw Wurm"), on(&mut t, 2, "Craw Wurm"));
    turn_of(&mut t, 0);
    let f = all_there(&t, 0, "Faerie Rogue 1/1")[0];
    let i = t.0.idx(f).unwrap();
    t.0.bf[i].sick = false;
    t.hit(&[(f, 1)]);
    assert_eq!((perm(&t, x).goaded, perm(&t, y).goaded), (1, 0));
}
#[test]
fn rad_counters_mill_and_hurt() {
    let mut t = court();
    let m = enter(&mut t, 0, "The Wise Mothman");
    assert_eq!([0, 1, 2, 3].map(|q| t.0.pl[q].rad), [1; 4]);
    t.0.pl[1].rad = 3;
    deck(&mut t, 1, &["Opt", "Forest", "Opt", "Forest", "Craw Wurm"]);
    next_turn(&mut t, 1);
    // (the first card is the draw) Forest, Opt, Forest: one life, one counter
    assert_eq!((t.life(1), t.0.pl[1].rad, t.0.pl[1].gy.len()), (39, 2, 3));
    assert_eq!(perm(&t, m).counters, 1);
    // more counters by proliferate
    cast(&mut t, 0, "Contentious Plan", 0);
    assert_eq!((t.0.pl[1].rad, t.0.pl[0].rad), (3, 1));
}
#[test]
fn mothman_counts_nonland_cards_of_one_mill() {
    let mut t = court();
    let m = on(&mut t, 0, "The Wise Mothman");
    let v: Vec<u32> = (0..3).map(|_| on(&mut t, 0, "Llanowar Elves")).collect();
    deck(&mut t, 0, &["Forest", "Forest", "Forest", "Opt", "Opt", "Forest"]);
    run(&mut t, 0, r#"[{"do":"mill","n":3}]"#);
    let all: i32 = v.iter().chain([&m]).map(|&x| perm(&t, x).counters).sum();
    assert_eq!((all, v.iter().chain([&m]).map(|&x| perm(&t, x).counters).max()), (2, Some(1)));
    // lands alone don't count, nor discards
    run(&mut t, 0, r#"[{"do":"mill","n":3}]"#);
    hold(&mut t, 0, "Opt");
    run(&mut t, 0, r#"[{"do":"discard"}]"#);
    assert_eq!(v.iter().chain([&m]).map(|&x| perm(&t, x).counters).sum::<i32>(), 2);
}
#[test]
fn cloud_takes_up_a_sword() {
    let mut t = court();
    let b = on(&mut t, 0, "Bonesplitter");
    let g = on(&mut t, 0, "Lightning Greaves");
    let c = enter(&mut t, 0, "Cloud, Ex-SOLDIER");
    assert_eq!((perm(&t, b).attached == c) as i32 + (perm(&t, g).attached == c) as i32, 1);
    wear(&mut t, b, c);
    let w = on(&mut t, 0, "Craw Wurm");
    let x = on(&mut t, 0, "Air Elemental");
    wear(&mut t, g, w);
    t.hit(&[(c, 1), (x, 1)]);
    // of those with Equipment only the attacking one; 6 power isn't enough
    assert_eq!((t.0.pl[0].hand.len(), there(&t, 0, "Treasure")), (1, 0));
    for m in &mut t.0.bf { m.tapped = false }
    grow(&mut t, c, 1);
    t.hit(&[(c, 2), (w, 2)]);
    assert_eq!((t.0.pl[0].hand.len(), there(&t, 0, "Treasure")), (3, 2));
}
#[test]
fn norman_osborn_and_the_goblin() {
    let mut t = court();
    let n = on(&mut t, 0, "Norman Osborn");
    on(&mut t, 1, "Craw Wurm");
    hold(&mut t, 0, "Opt");
    t.hit(&[(n, 1)]);
    // connives: a card, a discard
    assert_eq!((t.life(1), t.0.pl[0].hand.len(), t.0.pl[0].gy.len()), (39, 1, 1));
    t.0.phase = Phase::Main2;
    rich(&mut t, 0);
    use_it(&mut t, 0, n, 0, 0);
    assert_eq!((there(&t, 0, "Green Goblin"), perm(&t, n).kw & (FLYING | MENACE)), (1, FLYING | MENACE));
    // only what was discarded this turn, for {2} less
    t.0.pl[0].pool = [0; 6];
    t.0.pl[0].hand.clear();
    t.0.pl[0].gy.clear();
    hold(&mut t, 0, "Craw Wurm");
    run(&mut t, 0, r#"[{"do":"discard"}]"#);
    bury(&mut t, 0, &["Hill Giant"]);
    lands(&mut t, 0, "Forest", 2);
    lands(&mut t, 0, "Mountain", 1);
    assert!(!can_cast(&t, 0, from_gy(&t, 0, "Craw Wurm"), 0) && !can_cast(&t, 0, from_gy(&t, 0, "Hill Giant"), 0));
    lands(&mut t, 0, "Mountain", 1);
    let f = from_gy(&t, 0, "Craw Wurm");
    assert!(can_cast(&t, 0, f, 0) && !can_cast(&t, 0, from_gy(&t, 0, "Hill Giant"), 0));
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!((there(&t, 0, "Craw Wurm"), t.untapped(0)), (1, 1));
}
#[test]
fn norman_is_cast_as_either_from_the_command_zone() {
    let mut t = led("Norman Osborn", None);
    rich(&mut t, 0);
    assert!(can_cast(&t, 0, From::Cmd, HALF));
    t.0.act(0, Action::Cast(From::Cmd, HALF));
    let g = find(&t, 0, "Green Goblin");
    assert!(t.0.is_commander(perm(&t, g)));
    kill(&mut t, g);
    t.0.settle();
    assert!(t.0.pl[0].cmd_zone && t.0.pl[0].tax == 2);
}
#[test]
fn nghathrod_takes_what_was_milled_this_turn() {
    let mut t = court();
    let n = on(&mut t, 0, "Captain N'ghathrod");
    assert_ne!(perm(&t, n).kw & MENACE, 0);
    deck(&mut t, 1, &["Forest", "Forest", "Craw Wurm", "Opt", "Forest"]);
    bury(&mut t, 1, &["Colossal Dreadmaw"]);
    t.hit(&[(n, 1)]);
    assert_eq!(t.0.pl[1].gy.len(), 4);
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    // not the one that was there before
    assert_eq!((there(&t, 0, "Craw Wurm"), in_gy(&t, 1, "Colossal Dreadmaw")), (1, 1), "{:?}", t.0.log);
    // nor what was discarded this turn
    let mut t = court();
    on(&mut t, 0, "Captain N'ghathrod");
    hold(&mut t, 1, "Craw Wurm");
    run(&mut t, 1, r#"[{"do":"discard"}]"#);
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    assert_eq!(there(&t, 0, "Craw Wurm"), 0);
}
#[test]
fn terra_becomes_a_saga_and_comes_back() {
    let mut t = court();
    deck(&mut t, 0, &["Forest", "Forest", "Glorious Anthem", "Opt", "Forest"]);
    let c = enter(&mut t, 0, "Terra, Magical Adept");
    assert_eq!((in_hand(&t, 0, "Glorious Anthem"), t.0.pl[0].gy.len()), (1, 4));
    deck(&mut t, 0, &["Forest"; 60]);
    let i = t.0.idx(c).unwrap();
    t.0.bf[i].sick = false;
    on(&mut t, 0, "Glorious Anthem");
    rich(&mut t, 0);
    use_it(&mut t, 0, c, 0, 0);
    let e = find(&t, 0, "Esper Terra");
    // chapter I: a copy, until the end of the turn
    assert_eq!((t.pt(e), there(&t, 0, "Glorious Anthem")), ((8, 8), 2));
    t.0.pl[0].pool = [0; 6];
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    assert_eq!((there(&t, 0, "Glorious Anthem"), perm(&t, e).charge), (1, 1));
    for _ in 0..2 { next_turn(&mut t, 0); t.0.phase = Phase::Main2; t.0.end_turn() }
    next_turn(&mut t, 0);
    assert_eq!((there(&t, 0, "Terra, Magical Adept"), there(&t, 0, "Esper Terra"), pool(&t, 0)), (1, 0, 10), "{:?}", t.0.log);
}
#[test]
fn a_copied_saga_is_read_at_once() {
    let mut t = court();
    let c = on(&mut t, 0, "Terra, Magical Adept");
    on(&mut t, 0, "History of Benalia");
    let own = there(&t, 0, "Knight 2/2 vigilance");
    rich(&mut t, 0);
    use_it(&mut t, 0, c, 0, 0);
    // two Knights by the copy, which is gone after its last chapter
    assert_eq!((there(&t, 0, "Knight 2/2 vigilance") - own, there(&t, 0, "History of Benalia")), (2, 1), "{:?}", t.0.log);
}
#[test]
fn witherbloom_and_creatures() {
    let mut t = court();
    for _ in 0..3 { on(&mut t, 0, "Llanowar Elves"); }
    let f = hold(&mut t, 0, "Witherbloom, the Balancer");
    assert_eq!(t.0.spell_cost(0, id(&t, "Witherbloom, the Balancer"), f, 0).mv(), 5);
    let g = hold(&mut t, 0, "Harmonize");
    assert_eq!(t.0.spell_cost(0, id(&t, "Harmonize"), g, 0).mv(), 4);
    on(&mut t, 0, "Witherbloom, the Balancer");
    // four creatures, but only two generic mana; no creature spell
    assert_eq!((t.0.spell_cost(0, id(&t, "Harmonize"), g, 0).mv(), t.0.spell_cost(0, id(&t, "Craw Wurm"), g, 0).mv()), (2, 6));
}
#[test]
fn ashling_evokes_elementals() {
    let mut t = court();
    on(&mut t, 0, "Ashling, the Limitless");
    let f = hold(&mut t, 0, "Air Elemental");
    lands(&mut t, 0, "Mountain", 4);
    assert!(can_cast(&t, 0, f, OFFERED) && !can_cast(&t, 0, f, 0));
    t.0.act(0, Action::Cast(f, OFFERED));
    // sacrificed, and a copy with haste until the next end step
    assert_eq!((in_gy(&t, 0, "Air Elemental"), there(&t, 0, "Air Elemental")), (1, 1), "{:?}", t.0.log);
    let e = find(&t, 0, "Air Elemental");
    assert_ne!(perm(&t, e).kw & HASTE, 0);
    // no Elemental, not from elsewhere
    let g = hold(&mut t, 0, "Craw Wurm");
    lands(&mut t, 0, "Mountain", 4);
    assert!(!can_cast(&t, 0, g, OFFERED));
    t.0.phase = Phase::Main2;
    let mut u = T(t.0.shallow());
    u.0.end_turn();
    assert_eq!(there(&u, 0, "Air Elemental"), 0);
    // unless all colours are paid
    for n in ["Plains", "Island", "Swamp", "Forest"] { lands(&mut t, 0, n, 1) }
    t.0.end_turn();
    assert_eq!(there(&t, 0, "Air Elemental"), 1);
    // one that is a token isn't copied again
    kill(&mut t, e);
    t.0.settle();
    assert_eq!(there(&t, 0, "Air Elemental"), 0);
}
#[test]
fn the_pilot_evokes_only_for_what_happens_then() {
    let mut t = court();
    on(&mut t, 0, "Ashling, the Limitless");
    hold(&mut t, 0, "Air Elemental");
    hold(&mut t, 0, "Mulldrifter");
    lands(&mut t, 0, "Mountain", 4);
    let v: Vec<usize> = t.0.actions(0, false).into_iter().filter_map(|a| if let Action::Cast(From::Hand(k), OFFERED) = a { Some(k) } else { None }).collect();
    assert_eq!(v, [1]);
}
#[test]
fn ragost_cooks_artifacts() {
    let mut t = court();
    let r = on(&mut t, 0, "Ragost, Deft Gastronaut");
    let s = on(&mut t, 0, "Mind Stone");
    let o = on(&mut t, 1, "Ornithopter");
    lands(&mut t, 0, "Mountain", 3);
    assert!(can_use(&t, 0, s, LENT, 0) && !can_use(&t, 1, o, LENT, 0));
    use_it(&mut t, 0, r, 0, s as i32);
    assert_eq!((lives(&t), there(&t, 0, "Mind Stone")), ([40, 37, 37, 37], 0));
    // he untaps at any end step after life was gained
    t.0.phase = Phase::Main2;
    let mut u = T(t.0.shallow());
    u.0.end_turn();
    assert!(perm(&u, r).tapped);
    t.0.gain(0, 1);
    t.0.end_turn();
    assert!(!perm(&t, r).tapped);
}
#[test]
fn maralen_casts_what_she_took() {
    let mut t = court();
    deck(&mut t, 1, &["Craw Wurm"; 9]);
    deck(&mut t, 2, &["Craw Wurm"; 9]);
    deck(&mut t, 3, &["Craw Wurm"; 9]);
    let c = id(&t, "Opt");
    for q in 1..4 { let n = t.0.pl[q].library.len(); t.0.pl[q].library[n - 1] = c }
    enter(&mut t, 0, "Maralen, Fae Ascendant");
    assert_eq!(t.0.pl[0].exile.len(), 2);
    let at = |t: &T, n: &str| From::Exile(t.0.pl[0].exile.iter().position(|e| e.card == id(t, n)).unwrap());
    // one Elf or Faerie: a spell for one mana
    assert!(can_cast(&t, 0, at(&t, "Opt"), 0) && !can_cast(&t, 0, at(&t, "Craw Wurm"), 0));
    let f = at(&t, "Opt");
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!(t.0.pl[0].hand.len(), 1);
    // five more: six mana, but only one spell a turn
    for _ in 0..5 { on(&mut t, 0, "Llanowar Elves"); }
    assert!(!can_cast(&t, 0, at(&t, "Craw Wurm"), 0));
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    next_turn(&mut t, 0);
    enter(&mut t, 0, "Llanowar Elves");
    let f = at(&t, "Craw Wurm");
    assert!(can_cast(&t, 0, f, 0));
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!(there(&t, 0, "Craw Wurm"), 1);
}
#[test]
fn maralens_cards_are_for_the_turn_and_no_lands() {
    let mut t = court();
    for q in 1..4 { deck(&mut t, q, &["Opt", "Opt", "Opt", "Forest"]) }
    let m = enter(&mut t, 0, "Maralen, Fae Ascendant");
    assert_eq!(t.0.pl[0].exile.len(), 1);
    let mut u = T(t.0.shallow());
    kill(&mut u, m);
    u.0.settle();
    assert!(!u.0.legal(0, Action::Cast(From::Exile(0), 0)));
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    assert!(t.0.pl[0].exile.is_empty());
}
#[test]
fn tom_reads_on() {
    let mut t = court();
    let b = on(&mut t, 0, "Tom Bombadil");
    deck(&mut t, 0, &["Forest", "Forest", "The Eldest Reborn", "Opt", "Forest", "Forest"]);
    let h = on(&mut t, 0, "History of Benalia");
    let i = t.0.idx(h).unwrap();
    t.0.bf[i].charge = 2;
    t.0.refresh();
    assert_eq!(perm(&t, b).kw & INDESTRUCTIBLE, 0);
    let g = on(&mut t, 0, "History of Benalia");
    let i = t.0.idx(g).unwrap();
    t.0.bf[i].charge = 2;
    t.0.refresh();
    assert_eq!(perm(&t, b).kw & (INDESTRUCTIBLE | HEXPROOF), INDESTRUCTIBLE | HEXPROOF);
    // both end now: once each turn
    next_turn(&mut t, 0);
    assert_eq!((there(&t, 0, "History of Benalia"), there(&t, 0, "The Eldest Reborn"), said(&t, "Tom Bombadil triggers")), (0, 1, true), "{:?}", t.0.log);
}
#[test]
fn jace_leads_from_the_command_zone() {
    let mut t = led("Jace, Multiverse Architect", None);
    rich(&mut t, 0);
    t.0.act(0, Action::Cast(From::Cmd, 0));
    let j = find(&t, 0, "Jace, Multiverse Architect");
    assert_eq!((perm(&t, j).charge, t.0.pl[0].tax), (4, 2));
    use_it(&mut t, 0, j, 0, 0);
    let n = size(&t, 0);
    assert_eq!((perm(&t, j).charge, t.0.pl[0].hand.len()), (5, 1));
    // the other one: exile a creature for the next one of the library
    next_turn(&mut t, 0);
    on(&mut t, 0, "Goblin 1/1");
    let _ = n;
    deck(&mut t, 0, &["Forest", "Craw Wurm", "Opt"]);
    use_it(&mut t, 0, j, 1, 0);
    assert_eq!((there(&t, 0, "Craw Wurm"), there(&t, 0, "Goblin 1/1"), t.0.pl[0].library.len()), (1, 0, 2));
    kill(&mut t, j);
    t.0.settle();
    assert!(t.0.pl[0].cmd_zone);
}
#[test]
fn jace_costs_two_to_attack() {
    let play = |mana: usize| {
        let mut t = court();
        let j = on(&mut t, 0, "Jace, Multiverse Architect");
        let i = t.0.idx(j).unwrap();
        t.0.bf[i].charge = 4;
        on(&mut t, 1, "Craw Wurm");
        lands(&mut t, 1, "Forest", mana);
        turn_of(&mut t, 1);
        t.0.phase = Phase::Combat;
        let v = t.0.card_view(t.0.deck(1).commander, 1);
        t.0.emit(Ev::Combat, v, 1);
        t.0.settle();
        let w = t.0.bf.iter().find(|m| m.ctrl == 1 && m.types & CREATURE != 0).unwrap();
        (t.0.attack_targets(w).contains(&(crate::human::WALKER + j)), t.untapped(1))
    };
    assert_eq!((play(1), play(2)), ((false, 2), (true, 1)));
}
#[test]
fn mr_house_rolls() {
    let mut t = court();
    let h = on(&mut t, 0, "Mr. House, President and CEO");
    lands(&mut t, 0, "Mountain", 4);
    for _ in 0..3 { on(&mut t, 0, "Treasure"); }
    use_it(&mut t, 0, h, 0, 0);
    // nothing in hand: all Treasures, so four dice
    let l = t.0.log.clone().unwrap();
    let dice: Vec<i32> = l.iter().filter_map(|s| s.trim().strip_prefix("rolls ")?.parse().ok()).collect();
    assert_eq!(dice.len(), 4, "{l:?}");
    assert_eq!(there(&t, 0, "Robot 3/3"), dice.iter().filter(|&&n| n >= 4).count());
    assert_eq!(there(&t, 0, "Treasure"), dice.iter().filter(|&&n| n >= 6).count());
    // the Treasures stay for a hand that needs them
    let mut t = court();
    let h = on(&mut t, 0, "Mr. House, President and CEO");
    lands(&mut t, 0, "Mountain", 4);
    for _ in 0..2 { on(&mut t, 0, "Treasure"); }
    hold(&mut t, 0, "Craw Wurm");
    use_it(&mut t, 0, h, 0, 0);
    assert!(there(&t, 0, "Treasure") >= 2);
}
#[test]
fn aang_draws_for_bending() {
    let mut t = court();
    let a = on(&mut t, 0, "Avatar Aang");
    t.hit(&[(a, 1)]);
    assert_eq!((t.0.pl[0].hand.len(), pool(&t, 0)), (1, 0));
    lands(&mut t, 0, "Forest", 1);
    run(&mut t, 0, r#"[{"do":"earthbend","n":1}]"#);
    run(&mut t, 1, r#"[{"do":"earthbend","n":1}]"#);
    assert_eq!(t.0.pl[0].hand.len(), 2);
}
#[test]
fn jin_sakai_and_the_lone_attacker() {
    let mut t = court();
    let j = on(&mut t, 0, "Jin Sakai, Ghost of Tsushima");
    let w = on(&mut t, 0, "Craw Wurm");
    let x = on(&mut t, 0, "Hill Giant");
    // alone against that player, not alone in the attack
    t.hit(&[(w, 1), (x, 2), (j, 2)]);
    assert_eq!(lives(&t), [40, 28, 35, 40]);
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn henzie_blitzes() {
    let mut t = led("Henzie \"Toolbox\" Torre", None);
    on(&mut t, 0, "Henzie \"Toolbox\" Torre");
    let f = hold(&mut t, 0, "Craw Wurm");
    lands(&mut t, 0, "Forest", 5);
    assert!(!can_cast(&t, 0, f, OFFERED));
    // {1} less for each time the commander was cast
    t.0.pl[0].tax = 2;
    assert!(can_cast(&t, 0, f, OFFERED) && !can_cast(&t, 0, f, 0));
    let g = hold(&mut t, 0, "Hill Giant");
    assert!(can_cast(&t, 0, g, OFFERED) == false || t.0.def(id(&t, "Hill Giant")).mv >= 4);
    t.0.act(0, Action::Cast(f, OFFERED));
    let w = find(&t, 0, "Craw Wurm");
    assert_ne!(perm(&t, w).kw & HASTE, 0);
    let n = t.0.pl[0].hand.len();
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    // sacrificed, and a card for it
    assert_eq!((in_gy(&t, 0, "Craw Wurm"), t.0.pl[0].hand.len()), (1, n + 1));
    // three mana aren't enough for blitz
    let e = hold(&mut t, 0, "Llanowar Elves");
    lands(&mut t, 0, "Forest", 5);
    assert!(!can_cast(&t, 0, e, OFFERED));
}
#[test]
fn frodo_and_sam_lead_together() {
    let mut t = led("Frodo, Adventurous Hobbit", Some("Sam, Loyal Attendant"));
    rich(&mut t, 0);
    t.0.act(0, Action::Cast(From::Cmd, 0));
    rich(&mut t, 0);
    t.0.act(0, Action::Cast(From::Partner, 0));
    let f = find(&t, 0, "Frodo, Adventurous Hobbit");
    let i = t.0.idx(f).unwrap();
    t.0.bf[i].sick = false;
    t.0.pl[0].pool = [0; 6];
    // Sam's Food, for {1} instead of {2}
    t.0.phase = Phase::Combat;
    let v = t.0.card_view(t.0.deck(0).commander, 0);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    let x = find(&t, 0, "Food");
    lands(&mut t, 0, "Forest", 1);
    t.0.pl[0].hand.clear();
    // no life gained: nothing
    let mut u = T(t.0.shallow());
    u.hit(&[(f, 1)]);
    assert_eq!(u.0.pl[0].ring, 0);
    use_it(&mut t, 0, x, 0, 0);
    assert_eq!(t.life(0), 43);
    t.hit(&[(f, 1)]);
    assert_eq!((t.0.pl[0].ring, t.0.pl[0].hand.len()), (1, 0));
    // the second time he draws, if he bears it
    t.hit(&[(f, 1)]);
    let own = t.0.bf[t.0.idx(f).unwrap()].ring.is_some();
    assert!(t.0.pl[0].ring == 2 && t.0.pl[0].hand.len() >= own as usize);
}
#[test]
fn sam_finds_frodo() {
    let mut t = court();
    deck(&mut t, 0, &["Forest", "Frodo, Adventurous Hobbit", "Opt"]);
    enter(&mut t, 0, "Sam, Loyal Attendant");
    assert_eq!((in_hand(&t, 0, "Frodo, Adventurous Hobbit"), size(&t, 0)), (1, 2));
}
#[test]
fn a_person_chooses_at_court() {
    // how many Treasures are dice
    let play = |t: &mut T| {
        let h = on(t, 0, "Mr. House, President and CEO");
        lands(t, 0, "Mountain", 4);
        for _ in 0..3 { on(t, 0, "Treasure"); }
        t.0.act(0, Action::Ability(h, 0, 0));
    };
    let t = decide_in(court, "how many Treasures", "1", play);
    assert_eq!(t.0.log.as_ref().unwrap().iter().filter(|l| l.trim().starts_with("rolls ")).count(), 2);
    // a creature of somebody else, which stays theirs
    let play = |t: &mut T| {
        let k = on(t, 0, "Kenrith, the Returned King");
        bury(t, 0, &["Craw Wurm"]);
        bury(t, 1, &["Air Elemental"]);
        rich(t, 0);
        t.0.act(0, Action::Ability(k, 4, 0));
    };
    let t = decide_in(court, "Return which card", "Air Elemental", play);
    assert_eq!((there(&t, 1, "Air Elemental"), there(&t, 0, "Craw Wurm")), (1, 0));
    // any counter onto any creature of one's own
    let play = |t: &mut T| {
        on(t, 0, "Tidus, Yuna's Guardian");
        let w = on(t, 0, "Craw Wurm");
        on(t, 0, "Hill Giant");
        on(t, 1, "Hill Giant");
        grow(t, w, 1);
        t.0.phase = Phase::Combat;
        let v = t.0.card_view(t.0.deck(0).commander, 0);
        t.0.emit(Ev::Combat, v, 0);
        t.0.settle();
    };
    let t = decide_in(court, "Move which counter", "onto Hill Giant", play);
    let g = find(&t, 0, "Hill Giant");
    assert_eq!(perm(&t, g).counters, 1);
}
#[test]
fn a_person_and_pilots_play_with_the_court() {
    use crate::human::{Auto, Human};
    let n = std::env::var("COUNT").ok().and_then(|x| x.parse().ok()).unwrap_or(9);
    let db = court().0.db;
    let k = db.decks.iter().position(|d| d.slug == "court").unwrap();
    for seed in 0..n {
        let auto = if seed % 3 == 0 { Auto::Hints } else { Auto::Random(Rng(seed + 1)) };
        let mut g = Game::new(db, set(), &[k, k, 0, k], seed + 3700);
        g.log = Some(vec![]);
        g.human = Some(Box::new(Human { auto: Some((auto, vec![])), ..Human::new(if seed % 4 == 3 { 200 } else { (seed % 2) as u8 }, vec![]) }));
        g.mulligans();
        g.play();
        assert!(g.over, "seed {seed}");
        assert!(!g.log.as_ref().unwrap().iter().any(|l| l.contains("trigger limit")), "seed {seed}: a loop");
        for a in &g.human.as_ref().unwrap().auto.as_ref().unwrap().1 { super::seat::sound(a) }
    }
}

// --- the second look
#[path = "staples_checked.rs"]
mod checked;
