//! What a second look at the most played cards found: each test is a mistake that was there.
use super::*;

/// Three seats with every card of `staples_checked.json`, and Ghalta (green only).
fn table() -> T {
    static D: OnceLock<Db> = OnceLock::new();
    let db = D.get_or_init(|| Db::load_with(".", &["ghalta".into()], vec![("checked".into(), include_str!("staples_checked.json").into())]).unwrap());
    let k = |s: &str| db.decks.iter().position(|d| d.slug == s).unwrap();
    let mut t = T(Game::new(db, set(), &[k("checked"), k("checked"), k("checked"), k("ghalta")], 7));
    t.0.turn = 5;
    t.0.pl[0].land_drops = 1;
    let f = id(&t, "Forest");
    for q in &mut t.0.pl { q.hand.clear(); q.cmd_zone = false; q.library = vec![f; 40]; }
    t.0.log = Some(vec![]);
    t
}
fn lives(t: &T) -> [i32; 4] { [0, 1, 2, 3].map(|q| t.0.pl[q].life) }
fn bury(t: &mut T, p: u8, l: &[&str]) { for n in l { let c = id(t, n); t.0.pl[p as usize].gy.push(c) } t.0.settle() }
fn kill(t: &mut T, x: u32) { let i = t.0.idx(x).unwrap(); t.0.kill(i); t.0.settle() }
fn enter(t: &mut T, p: u8, n: &str) -> u32 { let c = id(t, n); let x = t.0.enter(c, p, p, 0, false, false, None); t.0.settle(); x }
fn strike(t: &mut T, p: u8, x: u32, q: u8) { t.0.active = p; t.hit(&[(x, q)]); t.0.phase = Phase::Main2 }
fn use_it(t: &mut T, p: u8, x: u32) { t.0.pl[p as usize].pool = [19; 6]; assert!(t.0.legal(p, Action::Ability(x, 0, 0))); t.0.act(p, Action::Ability(x, 0, 0)) }

#[test]
fn mastery_with_a_sorcery_alone() {
    let mut t = table();
    bury(&mut t, 0, &["Divination"]);
    let f = hold(&mut t, 0, "Mizzix's Mastery");
    t.0.pl[0].pool = [9; 6];
    assert!(can_cast(&t, 0, f, 0) && can_cast(&t, 0, f, 1));
    t.0.pl[0].gy.clear();
    bury(&mut t, 0, &["Grizzly Bears"]);
    assert!(!can_cast(&t, 0, f, 0) && !can_cast(&t, 0, f, 1));
}
#[test]
fn a_back_side_is_no_token() {
    for by in ["Doubling Season", "Elspeth, Storm Slayer", "Peregrin Took"] {
        let mut t = table();
        on(&mut t, 0, by);
        let o = on(&mut t, 0, "Ojer Taq, Deepest Foundation");
        kill(&mut t, o);
        assert_eq!((there(&t, 0, "Temple of Civilization"), there(&t, 0, "Food")), (1, 0), "{by}");
    }
    // Terra's trance: one Esper Terra, chapter I once
    let mut t = table();
    on(&mut t, 0, "Peregrin Took");
    on(&mut t, 0, "Phyrexian Arena");
    let x = on(&mut t, 0, "Terra, Magical Adept");
    use_it(&mut t, 0, x);
    assert_eq!((there(&t, 0, "Esper Terra"), there(&t, 0, "Phyrexian Arena"), there(&t, 0, "Food")), (1, 2, 1), "{:?}", t.0.log);
    // (a creature card in a graveyard doesn't enter through the Cage, whatever it would be there)
    let mut t = table();
    let o = on(&mut t, 0, "Ojer Taq, Deepest Foundation");
    on(&mut t, 1, "Grafdigger's Cage");
    kill(&mut t, o);
    assert_eq!((there(&t, 0, "Temple of Civilization"), in_gy(&t, 0, "Ojer Taq, Deepest Foundation")), (0, 1));
}
#[test]
fn a_back_side_has_the_mana_value_of_the_front() {
    let t = table();
    for (n, mv) in [("Kefka, Ruler of Ruin", 5), ("Etali, Primal Sickness", 7), ("Esper Terra", 3), ("Temple of Civilization", 6), ("Sephiroth, One-Winged Angel", 3)] { assert_eq!((t.0.def(id(&t, n)).mv, t.0.def(id(&t, n)).token), (mv, false), "{n}") }
    let mut t = table();
    let k = on(&mut t, 0, "Kefka, Court Mage");
    use_it(&mut t, 0, k);
    cast(&mut t, 1, "Culling Ritual", 0);
    assert_eq!(there(&t, 0, "Kefka, Ruler of Ruin"), 1);
}
#[test]
fn aang_flies_and_eggs_defend() {
    let mut t = table();
    assert!(t.0.def(id(&t, "Avatar Aang")).kw & FLYING != 0);
    on(&mut t, 0, "Arcades, the Strategist");
    let e = enter(&mut t, 0, "Egg 0/1 green");
    assert_eq!(t.0.pl[0].hand.len(), 1);
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].sick = false;
    assert!(t.0.can_attack(&t.0.bf[i]));
}
#[test]
fn a_drain_gains_what_was_lost() {
    let mut t = table();
    on(&mut t, 0, "Bloodletter of Aclazotz");
    cast(&mut t, 0, "Exsanguinate", 2);
    assert_eq!(lives(&t), [52, 36, 36, 36]);
    enter(&mut t, 0, "Gray Merchant of Asphodel");
    // (devotion 5: {B}{B}{B} and {B}{B})
    assert_eq!(lives(&t), [82, 26, 26, 26]);
    // Blood Artist gains 1, however much is lost
    let g = on(&mut t, 0, "Grizzly Bears");
    on(&mut t, 0, "Blood Artist");
    kill(&mut t, g);
    assert_eq!(lives(&t).iter().sum::<i32>(), 160 + 1 - 2);
}
#[test]
fn a_treasure_pays_for_the_card_of_another_deck() {
    // Ghalta's deck is green: its Treasure makes red mana all the same
    let mut t = table();
    let r = on(&mut t, 3, "Ragavan, Nimble Pilferer");
    lands(&mut t, 3, "Forest", 1);
    let l = id(&t, "Lightning Bolt");
    t.0.pl[0].library.push(l);
    t.0.active = 3;
    assert!(!can_pay(&t, 3, "{R}"));
    strike(&mut t, 3, r, 0);
    assert!(there(&t, 3, "Treasure") == 1 && can_pay(&t, 3, "{R}") && can_pay(&t, 3, "{R}{G}") && !can_pay(&t, 3, "{R}{R}"));
    assert!(can_cast(&t, 3, From::Exile(0), 0));
    t.0.act(3, Action::Cast(From::Exile(0), 0));
    assert_eq!((there(&t, 3, "Treasure"), there(&t, 3, "Forest")), (0, 1));
    // Command Tower knows only the commander's colours
    let mut t = table();
    on(&mut t, 3, "Command Tower");
    assert!(can_pay(&t, 3, "{G}") && !can_pay(&t, 3, "{R}"));
}
#[test]
fn a_printed_star_is_base_power() {
    let mut t = table();
    on(&mut t, 0, "Kutzil, Malamet Exemplar");
    let a = on(&mut t, 0, "Adeline, Resplendent Cathar");
    on(&mut t, 0, "Grizzly Bears");
    assert_eq!(t.pt(a), (3, 4));
    strike(&mut t, 0, a, 1);
    assert_eq!(t.0.pl[0].hand.len(), 0);
    let i = t.0.idx(a).unwrap();
    (t.0.bf[i].counters, t.0.bf[i].tapped) = (1, false);
    t.0.refresh();
    strike(&mut t, 0, a, 1);
    assert_eq!(t.0.pl[0].hand.len(), 1);
}
#[test]
fn living_death_in_its_order() {
    // the cards leave the graveyards while Teval and Konrad are still there
    let mut t = table();
    on(&mut t, 0, "Teval, the Balanced Scale");
    bury(&mut t, 0, &["Grizzly Bears", "Craw Wurm"]);
    cast(&mut t, 0, "Living Death", 0);
    assert_eq!(there(&t, 0, "Zombie Druid 2/2"), 1);
    let mut t = table();
    on(&mut t, 0, "Syr Konrad, the Grim");
    on(&mut t, 1, "Grizzly Bears");
    bury(&mut t, 0, &["Grizzly Bears", "Craw Wurm"]);
    cast(&mut t, 0, "Living Death", 0);
    assert_eq!(lives(&t), [40, 37, 37, 37]);
    // what returns together sees each other, whatever comes first
    for l in [["Soul Warden", "Craw Wurm", "Grizzly Bears"], ["Craw Wurm", "Grizzly Bears", "Soul Warden"]] {
        let mut t = table();
        bury(&mut t, 0, &l);
        cast(&mut t, 0, "Living Death", 0);
        assert_eq!(t.life(0), 42, "{l:?}");
    }
}
#[test]
fn the_pilot_does_not_die_of_its_living_death() {
    let mut t = table();
    lands(&mut t, 0, "Swamp", 5);
    let f = hold(&mut t, 0, "Living Death");
    bury(&mut t, 0, &["Craw Wurm", "Craw Wurm"]);
    on(&mut t, 1, "Syr Konrad, the Grim");
    for _ in 0..6 { on(&mut t, 2, "Grizzly Bears"); }
    t.0.pl[0].life = 4;
    let live = |t: &T| { let mut g = t.0.probe(); g.act(0, Action::Cast(f, 0)); g.pl[0].alive };
    assert!(!live(&t));
    let v = t.0.ranked(0, t.0.actions(0, false));
    assert!(v.iter().any(|a| a.1.cast().is_some_and(|x| x.0 == f)) && !v.iter().any(|a| a.1.cast().is_some_and(|x| x.0 == f) && a.0 > 0.0), "{v:?}");
}
#[test]
fn blitz_from_the_graveyard() {
    let mut t = table();
    on(&mut t, 0, "Henzie \"Toolbox\" Torre");
    bury(&mut t, 0, &["Craw Wurm", "Grizzly Bears", "Divination", "Divination", "Divination"]);
    t.0.pl[0].pool = [9; 6];
    assert!(!can_cast(&t, 0, From::Gy(0), OFFERED));
    // the Breach has a cost of its own
    let b = on(&mut t, 0, "Underworld Breach");
    assert!(can_cast(&t, 0, From::Gy(0), 0) && !can_cast(&t, 0, From::Gy(0), OFFERED));
    let i = t.0.idx(b).unwrap();
    t.0.bf.remove(i);
    on(&mut t, 0, "Muldrotha, the Gravetide");
    assert!(can_cast(&t, 0, From::Gy(0), OFFERED) && !can_cast(&t, 0, From::Gy(1), OFFERED));
    assert!(t.0.actions_of(0, false, true).contains(&Action::Cast(From::Gy(0), OFFERED)));
    t.0.act(0, Action::Cast(From::Gy(0), OFFERED));
    let w = t.0.bf.iter().find(|m| m.card == id(&t, "Craw Wurm")).unwrap();
    assert!(w.kw & HASTE != 0 && w.until == Some(How::Sacrifice));
    // Muldrotha's creature for this turn is used up
    assert!(!can_cast(&t, 0, From::Gy(0), 0));
    // nor for life, from the top
    let mut t = table();
    on(&mut t, 0, "Henzie \"Toolbox\" Torre");
    on(&mut t, 0, "Bolas's Citadel");
    let c = id(&t, "Craw Wurm");
    t.0.pl[0].library.push(c);
    t.0.pl[0].pool = [9; 6];
    assert!(can_cast(&t, 0, From::Top, 0) && !can_cast(&t, 0, From::Top, OFFERED));
}
#[test]
fn a_pact_comes_before_the_vault() {
    let mut t = table();
    let v = on(&mut t, 0, "Mana Vault");
    lands(&mut t, 0, "Island", 5);
    let i = t.0.idx(v).unwrap();
    t.0.bf[i].tapped = true;
    t.0.pl[0].owes = vec!["{3}{U}{U}".to_string().try_into().unwrap()];
    t.0.active = 0;
    t.0.begin_turn();
    assert!(t.0.pl[0].alive && t.0.pl[0].owes.is_empty() && said(&t, "pays 5 it owes"), "{:?}", t.0.log);
    // with mana for both it pays for both
    let mut t = table();
    let v = on(&mut t, 0, "Mana Vault");
    lands(&mut t, 0, "Island", 9);
    let i = t.0.idx(v).unwrap();
    t.0.bf[i].tapped = true;
    t.0.pl[0].owes = vec!["{3}{U}{U}".to_string().try_into().unwrap()];
    t.0.active = 0;
    t.0.begin_turn();
    assert!(t.0.pl[0].alive && !t.0.bf[t.0.idx(v).unwrap()].tapped, "{:?}", t.0.log);
}
#[test]
fn a_pact_comes_before_the_remora() {
    let mut t = table();
    let r = on(&mut t, 0, "Mystic Remora");
    lands(&mut t, 0, "Island", 5);
    t.0.pl[0].owes = vec!["{3}{U}{U}".to_string().try_into().unwrap()];
    t.0.active = 0;
    t.0.begin_turn();
    assert!(t.0.pl[0].alive && t.0.pl[0].owes.is_empty() && t.0.idx(r).is_none(), "{:?}", t.0.log);
}
/// Player 0 has a Hullbreaker Horror and this card, player 1 casts that.
fn against(mine: &str, theirs: &str, isles: usize) -> T {
    let mut t = table();
    on(&mut t, 0, "Hullbreaker Horror");
    lands(&mut t, 0, "Island", isles);
    hold(&mut t, 0, mine);
    turn_of(&mut t, 1);
    cast(&mut t, 1, theirs, 0);
    t
}
#[test]
fn the_horror_needs_a_legal_spell() {
    for (mine, theirs, may) in [("Mental Misstep", "Syr Konrad, the Grim", false), ("Force of Negation", "Syr Konrad, the Grim", false), ("Swan Song", "Phyrexian Metamorph", false), ("Swan Song", "Phyrexian Arena", true),
        ("Narset's Reversal", "Syr Konrad, the Grim", false), ("Counterspell", "Syr Konrad, the Grim", true)] {
        let t = against(mine, theirs, 4);
        if !may || mine == "Counterspell" { assert_eq!((in_hand(&t, 0, mine), there(&t, 1, "Syr Konrad, the Grim")), (!may as usize, (!may && theirs.starts_with("Syr")) as usize), "{mine} against {theirs}: {:?}", t.0.log) }
        let mut t = table();
        on(&mut t, 0, "Hullbreaker Horror");
        lands(&mut t, 0, "Island", 4);
        hold(&mut t, 0, mine);
        assert_eq!(t.0.repel_casts(0, &t.0.card_view(id(&t, theirs), 1)).len(), may as usize, "{mine} against {theirs}");
    }
    // a person isn't offered them either
    let mut t = table();
    on(&mut t, 0, "Hullbreaker Horror");
    lands(&mut t, 0, "Island", 4);
    for n in ["Mental Misstep", "Narset's Reversal", "Teferi's Protection", "Counterspell"] { hold(&mut t, 0, n); }
    lands(&mut t, 0, "Plains", 1);
    let c = id(&t, "Syr Konrad, the Grim");
    let v = t.0.card_view(c, 1);
    assert_eq!(t.0.repel_casts(0, &v), [Action::Cast(From::Hand(2), 0), Action::Cast(From::Hand(3), 0)]);
}
#[test]
fn the_horror_costs_no_game_and_no_protection() {
    // a Pact that can't be paid
    let t = against("Pact of Negation", "Syr Konrad, the Grim", 2);
    assert_eq!((in_hand(&t, 0, "Pact of Negation"), t.0.pl[0].owes.len()), (1, 0));
    for n in ["Teferi's Protection", "Silence", "Flawless Maneuver"] {
        let mut t = table();
        on(&mut t, 0, "Hullbreaker Horror");
        lands(&mut t, 0, "Plains", 5);
        hold(&mut t, 0, n);
        turn_of(&mut t, 1);
        cast(&mut t, 1, "Phyrexian Metamorph", 0);
        assert_eq!(in_hand(&t, 0, n), 1, "{n}: {:?}", t.0.log);
    }
}
#[test]
fn casts_that_come_to_nothing() {
    let mut t = table();
    lands(&mut t, 0, "Mountain", 4);
    let (m, b) = (hold(&mut t, 0, "Mox Diamond"), hold(&mut t, 0, "Underworld Breach"));
    let has = |t: &T, f: From| t.0.actions(0, false).iter().any(|a| a.cast().is_some_and(|x| x.0 == f));
    assert!(!has(&t, m) && !has(&t, b));
    // (a person may)
    for f in [m, b] { assert!(t.0.actions_of(0, false, true).iter().any(|a| a.cast().is_some_and(|x| x.0 == f)), "{f:?}") }
    hold(&mut t, 0, "Forest");
    bury(&mut t, 0, &["Grizzly Bears", "Divination", "Divination"]);
    assert!(has(&t, m) && !has(&t, b));
    bury(&mut t, 0, &["Divination"]);
    assert!(has(&t, b));
    // the last life isn't for a card
    let mut t = table();
    on(&mut t, 0, "Bolas's Citadel");
    let c = id(&t, "Syr Konrad, the Grim");
    t.0.pl[0].library.push(c);
    t.0.pl[0].life = 7;
    assert!(!has(&t, From::Top) && can_cast(&t, 0, From::Top, 0));
    t.0.pl[0].life = 20;
    assert!(has(&t, From::Top));
}
#[test]
fn a_copy_of_a_mox_diamond_wants_a_land() {
    let mut t = table();
    let m = id(&t, "Mox Diamond");
    // (somebody has one)
    hold(&mut t, 1, "Forest");
    on(&mut t, 1, "Mox Diamond");
    assert_eq!(there(&t, 1, "Mox Diamond"), 1);
    // the pilot copies something else, or nothing
    cast(&mut t, 0, "Phyrexian Metamorph", 0);
    assert_eq!(there(&t, 0, "Mox Diamond"), 0);
    // a person with no land card: it goes to the graveyard
    t.0.active = 0;
    t.0.human = Some(Box::new(crate::human::Human::new(0, vec![Move::Pick(vec![0])])));
    let f = hold(&mut t, 0, "Phyrexian Metamorph");
    t.0.pl[0].pool = [9; 6];
    t.0.act(0, Action::Cast(f, 0));
    assert_eq!((t.0.bf.iter().filter(|x| x.ctrl == 0 && x.card == m).count(), in_gy(&t, 0, "Phyrexian Metamorph")), (0, 2), "{:?}", t.0.log);
}
#[test]
fn a_person_with_one_card_drawn_and_a_sylvan_library() {
    let mut t = table();
    on(&mut t, 0, "Sylvan Library");
    on(&mut t, 1, "Narset, Parter of Veils");
    t.0.human = Some(Box::new(crate::human::Human::new(0, vec![Move::Pick(vec![0]), Move::Pick(vec![0]), Move::Pick(vec![0])])));
    t.0.active = 0;
    t.0.begin_turn();
    // (Narset lets one card be drawn; it is kept for 4 life, and there is no second one)
    assert_eq!((t.life(0), t.0.pl[0].hand.len()), (36, 1), "{:?}", t.0.log);
}
#[test]
fn harmonize_leaves_the_creature_whose_mana_is_needed() {
    let mut t = table();
    let (b, e) = (on(&mut t, 0, "Grizzly Bears"), on(&mut t, 0, "Llanowar Elves"));
    let i = t.0.idx(b).unwrap();
    t.0.bf[i].tapped = true;
    let c = on(&mut t, 0, "Craw Wurm");
    lands(&mut t, 0, "Forest", 3);
    bury(&mut t, 0, &["Nature's Rhythm"]);
    // {X}{G}{G}{G}{G} with X = 1: three Forests and the Elves, so only the Wurm can be tapped for it
    t.0.human = Some(Box::new(crate::human::Human::new(0, vec![])));
    assert!(can_cast(&t, 0, From::Gy(0), 1));
    t.0.act(0, Action::Cast(From::Gy(0), 1));
    assert!(perm(&t, c).tapped && perm(&t, e).tapped, "{:?}", t.0.log);
    assert!(!matches!(&t.0.human.as_ref().unwrap().ask, Some(Ask::Pick { title, .. }) if title.starts_with("Harmonize")));
}
/// ("You may tap a creature you control to reduce that cost": nobody has to.)
#[test]
fn harmonize_without_tapping_a_creature() {
    for (k, tapped) in [(0, true), (1, false)] {
        let mut t = table();
        let c = on(&mut t, 0, "Craw Wurm");
        lands(&mut t, 0, "Forest", 5);
        bury(&mut t, 0, &["Nature's Rhythm"]);
        t.0.human = Some(Box::new(crate::human::Human::new(0, vec![Move::Pick(vec![k])])));
        t.0.act(0, Action::Cast(From::Gy(0), 1));
        assert_eq!(perm(&t, c).tapped, tapped, "{:?}", t.0.log);
        assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & LAND != 0 && m.tapped).count(), if tapped { 4 } else { 5 });
    }
}
#[test]
fn the_question_of_the_remora_can_be_read() {
    let t = table();
    let fx: Vec<Fx> = serde_json::from_str(r#"[{"do": "unless_pays", "cost": "{4}", "fx": [{"do": "draw"}]}]"#).unwrap();
    assert_eq!(t.0.words(&fx), "draw a card unless that player pays {4}");
}
/// A converted card may have these effects deep inside others: what has to be looked for is switched on all the same.
#[test]
fn effects_within_effects_switch_their_rules_on() {
    for (fx, what) in [(r#"[{"do": "rad", "who": "opps"}]"#, "leaders"), (r#"[{"do": "once_may", "fx": [{"do": "draw"}]}]"#, "zones"), (r#"[{"do": "earthbend", "n": 1}]"#, "watches"), (r#"[{"do": "hex_you"}]"#, "staples"), (r#"[{"do": "maze"}]"#, "arms")] {
        for wrap in ["%", r#"[{"do": "may", "fx": [{"do": "track", "to": "hand", "fx": %}]}]"#, r#"[{"do": "target_players", "fx": %}]"#, r#"[{"do": "choose", "of": [[{"do": "draw"}], %]}]"#] {
            let mut d: serde_json::Value = serde_json::from_str(include_str!("gaps_guest.json")).unwrap();
            let name = d["with"]["cards"].as_object().unwrap().keys().next().unwrap().clone();
            let entry: serde_json::Value = serde_json::from_str(&format!(r#"{{"trig": [{{"on": "enter_self", "do": {}}}]}}"#, wrap.replace('%', fx))).unwrap();
            for (_, e) in d["with"]["cards"].as_object_mut().unwrap() { *e = serde_json::json!({}); }
            d["with"]["cards"][&name] = entry;
            let db = Db::load_with(".", &["sai".into()], vec![("guest".into(), d.to_string())]).unwrap();
            let any = db.decks.iter().find(|x| x.slug == "guest").unwrap().any;
            let on = match what { "leaders" => any.leaders, "zones" => any.zones, "watches" => any.watches, "staples" => any.staples, _ => any.arms };
            assert!(on, "{what}: {wrap}");
        }
    }
}
