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
