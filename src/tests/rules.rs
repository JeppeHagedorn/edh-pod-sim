//! Rules that everybody goes by: commanders on their way to hand or library, "each player" at once, abilities that can't be used, combos made impossible.
use super::*;
use crate::human::{Ask, Human, Move};

fn table(decks: [&str; 4]) -> T {
    let k = |s: &str| db().decks.iter().position(|d| d.slug == s).unwrap();
    let mut g = Game::new(db(), set(), &decks.map(k), 7);
    g.turn = 1;
    g.pl[0].land_drops = 1;
    for q in &mut g.pl { q.hand.clear(); (q.cmd_zone, q.partner_zone) = (false, false) }
    g.log = Some(vec![]);
    T(g)
}
fn holds(t: &T, p: usize, name: &str) -> usize { t.0.pl[p].hand.iter().filter(|&&c| c == t.c(name)).count() }
fn log(t: &T) -> String { t.0.log.as_ref().unwrap().join("\n") }
fn combo(t: &T, name: &str) -> usize { *t.0.deck(0).combos.iter().find(|&&k| t.0.db.combos[k].name == name).unwrap_or_else(|| panic!("{name}")) }
fn bounce(t: &mut T, id: u32, how: How) { let i = t.0.idx(id).unwrap(); t.0.leave(i, how); t.0.settle(); }
const DRAGON: &str = "Lathliss, Dragon Queen";

// ---- commanders
#[test]
fn a_bounced_commander_goes_to_hand_and_costs_no_tax() {
    let mut t = table(["lathliss", "giada", "gisa", "sai"]);
    let id = t.put(0, DRAGON, 1);
    (t.0.pl[0].tax, t.0.pl[0].library) = (4, vec![t.c("Mountain"); 30]);
    t.put(0, "Mountain", 6);
    bounce(&mut t, id, How::Bounce);
    assert_eq!((holds(&t, 0, DRAGON), t.0.pl[0].cmd_zone), (1, false));
    let c = t.c(DRAGON);
    assert_eq!(t.0.spell_cost(0, c, From::Hand(0), 0).mv(), 6);
    t.cast(0);
    assert_eq!((t.n(0, DRAGON), t.0.pl[0].tax), (1, 4), "{}", log(&t));
    assert!(t.0.is_commander(t.0.bf.iter().find(|m| m.card == c).unwrap()));
    // it dies: the command zone, as ever
    let i = t.0.bf.iter().position(|m| m.card == c).unwrap();
    t.0.leave(i, How::Destroy);
    assert!(t.0.pl[0].cmd_zone && t.0.pl[0].gy.is_empty());
}
#[test]
fn a_partner_goes_to_hand_too() {
    let mut t = table(["alena", "giada", "gisa", "sai"]);
    let id = t.put(0, "Gilanra, Caller of Wirewood", 1);
    t.0.pl[0].partner_tax = 2;
    bounce(&mut t, id, How::Bounce);
    assert_eq!((holds(&t, 0, "Gilanra, Caller of Wirewood"), t.0.pl[0].partner_zone), (1, false));
    t.put(0, "Forest", 3);
    t.cast(0);
    assert_eq!((t.n(0, "Gilanra, Caller of Wirewood"), t.0.pl[0].partner_tax), (1, 2));
}
#[test]
fn a_commander_never_gets_lost_in_a_library_or_graveyard() {
    for how in [How::Bottom, How::Third, How::TopOrBottom, How::Warp, How::Exile, How::ExileUntil, How::Sacrifice] {
        let mut t = table(["lathliss", "giada", "gisa", "sai"]);
        let id = t.put(0, DRAGON, 1);
        bounce(&mut t, id, how);
        let c = t.c(DRAGON);
        let q = &t.0.pl[0];
        assert!(q.cmd_zone && !q.library.contains(&c) && !q.hand.contains(&c) && !q.gy.contains(&c) && !q.gone.contains(&c), "{how:?}");
    }
    // from hand: discarded, or under the library with the rest
    for under in [false, true] {
        let mut t = table(["lathliss", "giada", "gisa", "sai"]);
        let id = t.put(0, DRAGON, 1);
        bounce(&mut t, id, How::Bounce);
        let mut c = t.0.ctx(0, t.0.card_view(t.c("Windfall"), 0));
        let fx: &'static Fx = if under { Box::leak(Box::new(Fx::HandUnder { who: Sel::You })) } else { &t.0.def(t.c("Windfall")).r.spell[0] };
        t.0.run(std::slice::from_ref(fx), &mut c);
        t.0.settle();
        let c = t.c(DRAGON);
        let q = &t.0.pl[0];
        assert!(q.cmd_zone && !q.library.contains(&c) && !q.gy.contains(&c) && q.hand.len() == 1, "{under}: {}", log(&t));
    }
}
#[test]
fn a_commander_is_the_first_card_to_be_discarded() {
    let mut t = table(["lathliss", "giada", "gisa", "sai"]);
    let id = t.put(0, DRAGON, 1);
    t.0.pl[0].tax = 2;
    t.hand(0, "Goldspan Dragon");
    bounce(&mut t, id, How::Bounce);
    t.0.discard_worst(0);
    t.0.settle();
    assert_eq!((holds(&t, 0, "Goldspan Dragon"), t.0.pl[0].cmd_zone), (1, true));
}
#[test]
fn everybody_remembers_a_commander_in_hand() {
    let mut t = table(["giada", "lathliss", "gisa", "sai"]);
    let id = t.put(1, DRAGON, 1);
    t.hand(1, "Mountain");
    bounce(&mut t, id, How::Bounce);
    for seed in 0..20 { assert!(t.0.determinized(0, seed).pl[1].hand.contains(&t.c(DRAGON))) }
}
#[test]
fn a_person_chooses_where_its_commander_goes() {
    for (how, said, hint) in [(How::Bounce, "instead of your hand", 1), (How::Third, "instead of your library", 0)] {
        let play = |moves: Vec<Move>| {
            let mut t = table(["lathliss", "giada", "gisa", "sai"]);
            let id = t.put(0, DRAGON, 1);
            t.0.human = Some(Box::new(Human::new(0, moves)));
            let i = t.0.idx(id).unwrap();
            t.0.leave(i, how);
            t
        };
        let Some(Ask::Pick { title, hint: h, .. }) = play(vec![]).0.human.unwrap().ask else { panic!("no question") };
        assert!(title.contains(said) && h == vec![hint], "{title} {h:?}");
        assert!(play(vec![Move::Pick(vec![0])]).0.pl[0].cmd_zone);
        let mut t = play(vec![Move::Pick(vec![1])]);
        t.0.state_based();
        let c = t.c(DRAGON);
        assert!(!t.0.pl[0].cmd_zone && if how == How::Bounce { t.0.pl[0].hand.contains(&c) } else { t.0.pl[0].library.contains(&c) });
    }
}

// ---- all at once
#[test]
fn everybody_chooses_and_then_all_is_sacrificed_at_once() {
    // Kalitas and Vengeful Dead go with the rest and still see it, wherever their player sits
    for p in [0u8, 3] {
        let mut t = table(if p == 0 { ["gisa", "lathliss", "giada", "sai"] } else { ["sai", "lathliss", "giada", "gisa"] });
        t.0.active = p;
        t.put(p, "Swamp", 7);
        for (n, k) in [("Kalitas, Traitor of Ghet", 1), ("Vengeful Dead", 1), ("Zombie 2/2", 2)] { t.put(p, n, k); }
        t.put(1, "Dragonlord's Servant", 3);
        t.put(2, "Dragonlord's Servant", 2);
        t.hand(p, "Necrotic Hex");
        let had = t.life(1);
        t.0.act(p, Action::Cast(From::Hand(0), 0));
        t.0.settle();
        assert_eq!((t.n(p, "Kalitas, Traitor of Ghet"), t.n(p, "Zombie 2/2"), t.n(1, "Dragonlord's Servant"), t.n(2, "Dragonlord's Servant")), (0, 11, 0, 0), "{}", log(&t));
        // Vengeful Dead sees itself and the two tokens die
        assert_eq!(had - t.life(1), 3, "{}", log(&t));
        assert!(t.0.pl[1].gy.is_empty() && t.0.pl[1].gone.len() == 3);
    }
}
#[test]
fn the_costliest_ones_go_at_once_and_only_what_can_be_sacrificed() {
    let mut t = table(["gisa", "lathliss", "giada", "sai"]);
    t.put(0, "Kalitas, Traitor of Ghet", 1);
    t.put(1, "Blood Artist", 1);
    t.put(2, "Dragonlord's Servant", 1);
    t.put(3, "Alexios, Deimos of Kosmos", 1);
    let mut c = t.0.ctx(0, t.0.card_view(t.c("Soul Shatter"), 0));
    t.0.run(&t.0.def(t.c("Soul Shatter")).r.spell, &mut c);
    t.0.settle();
    assert_eq!((t.n(0, "Zombie 2/2"), t.n(3, "Alexios, Deimos of Kosmos")), (2, 1), "{}", log(&t));
}
#[test]
fn a_person_discards_before_it_sees_what_the_others_do() {
    let mut t = table(["lathliss", "giada", "gisa", "sai"]);
    for q in 0..4 { t.hand(q, "Mountain"); t.hand(q, "Sol Ring"); }
    t.0.human = Some(Box::new(Human::new(3, vec![])));
    t.0.discard_all(&[0, 1, 2, 3], 1);
    assert!(t.0.human.as_ref().unwrap().ask.is_some());
    let mut t = table(["lathliss", "giada", "gisa", "sai"]);
    for q in 0..4 { t.hand(q, "Mountain"); t.hand(q, "Sol Ring"); }
    t.0.human = Some(Box::new(Human::new(3, vec![Move::Pick(vec![1])])));
    assert_eq!(t.0.discard_all(&[0, 1, 2, 3], 1), 4);
    assert_eq!((holds(&t, 3, "Mountain"), holds(&t, 3, "Sol Ring")), (1, 0));
}
#[test]
fn grasp_of_fate_chooses_all_its_targets_first() {
    // what one of them held in exile isn't there yet when the next is chosen
    let mut t = table(["giada", "lathliss", "gisa", "sai"]);
    let s = t.put(1, "Detention Sphere", 1);
    t.put(2, "Swamp", 1);
    let (i, big) = (t.0.idx(s).unwrap(), t.c("Kalitas, Traitor of Ghet"));
    t.0.bf[i].exiled.push((big, 2));
    t.put(2, "Zombie 2/2", 1);
    t.put(3, "Sol Ring", 1);
    let g = t.c("Grasp of Fate");
    t.0.enter(g, 0, 0, 0, false, false, None);
    t.0.settle();
    assert_eq!((t.n(2, "Kalitas, Traitor of Ghet"), t.n(2, "Zombie 2/2"), t.n(1, "Detention Sphere"), t.n(3, "Sol Ring")), (1, 0, 0, 0), "{}", log(&t));
}

// ---- abilities that can't be used
#[test]
fn a_detained_creature_is_no_ready_piece() {
    let all: [(&str, &str, &[&str], &[&str], &str); 6] = [
        ("gisa", "Gravecrawler dies again and again, each opponent loses life", &["Carrion Feeder", "Vengeful Dead", "Gravecrawler"], &[], "Carrion Feeder"),
        ("hapatra", "Yawgmoth's chain with Young Wolf", &["Yawgmoth, Thran Physician", "Young Wolf", "Nest of Scarabs"], &[], "Yawgmoth, Thran Physician"),
        ("wort", "Conspicuous Snoop copies itself, General Kreat", &["Conspicuous Snoop", "General Kreat, the Boltbringer"], &["Kiki-Jiki, Mirror Breaker"], "Conspicuous Snoop"),
        ("wort", "Conspicuous Snoop copies itself, Goblins die, each opponent is hit", &["Conspicuous Snoop", "Skirk Prospector", "Boggart Cursecrafter"], &["Kiki-Jiki, Mirror Breaker"], "Skirk Prospector"),
        ("wort", "Kiki-Jiki copies Lightning Crafter, sacrificed", &["Kiki-Jiki, Mirror Breaker", "Lightning Crafter", "Goblin Bombardment"], &[], "Kiki-Jiki, Mirror Breaker"),
        ("satya", "Whirler Virtuoso and Gonti's Aether Heart: Thopters without end", &["Whirler Virtuoso", "Gonti's Aether Heart", "Decoction Module"], &[], "Whirler Virtuoso"),
    ];
    for (deck, name, there, top, held) in all {
        let mut t = table([deck, "lathliss", "giada", "brago"]);
        t.put(0, "Swamp", 3);
        t.0.pl[0].energy = 6;
        for n in there { t.put(0, n, 1); }
        for n in top { let c = t.c(n); t.0.pl[0].library.push(c) }
        let k = combo(&t, name);
        assert!(t.0.combo_ready(0, k), "{name}");
        let id = t.0.bf.iter().find(|m| m.card == t.c(held)).unwrap().id;
        let i = t.0.idx(id).unwrap();
        t.0.bf[i].detained = Some(3);
        assert!(!t.0.combo_ready(0, k), "{name}");
        t.0.bf[i].detained = None;
        // a payoff that only triggers doesn't mind
        if deck == "gisa" { let i = t.0.bf.iter().position(|m| m.card == t.c("Vengeful Dead")).unwrap(); t.0.bf[i].detained = Some(3); assert!(t.0.combo_ready(0, k)) }
    }
}

// ---- combos made impossible
#[test]
fn the_pilot_does_not_chase_a_combo_that_cannot_work() {
    let mut t = table(["hapatra", "lathliss", "giada", "brago"]);
    t.put(0, "Blowfly Infestation", 1);
    t.put(0, "Blood Artist", 1);
    let nest = t.c("Nest of Scarabs");
    let free = (t.0.combo_gain(0, nest), t.0.rare_gain(0, nest), t.0.combo_value(0));
    let r = t.put(1, "Rest in Peace", 1);
    let shut = (t.0.combo_gain(0, nest), t.0.rare_gain(0, nest), t.0.combo_value(0));
    assert!(shut.0 < 0.3 * free.0 && shut.1 < 0.6 * free.1 && shut.2 < 0.5 * free.2, "{free:?} {shut:?}");
    // with the answer in hand it looks for the pieces again, and removing the obstacle is worth something
    t.hand(0, "Assassin's Trophy");
    assert!(t.0.combo_gain(0, nest) > 0.9 * free.0);
    assert!(t.0.combo_value(0) < 0.5 * free.2);
    bounce(&mut t, r, How::Destroy);
    assert!(t.0.combo_value(0) > 0.9 * free.2);
}
#[test]
fn each_combo_knows_what_stops_it() {
    let rip = "Rest in Peace";
    let orb = "Torpor Orb";
    for (deck, name, stops, lets) in [
        ("wort", "Kiki-Jiki copies Lightning Crafter, which shoots itself, General Kreat hits each opponent", vec![orb], vec![rip]),
        ("wort", "Kiki-Jiki copies Lightning Crafter, which shoots itself, each opponent is hit", vec![orb, rip], vec![]),
        ("wort", "Conspicuous Snoop copies itself for mana, Grenzo digs for the payoff", vec!["Grafdigger's Cage"], vec![rip, orb]),
        ("wort", "Conspicuous Snoop copies itself for mana, Grenzo digs for what sees them die", vec!["Grafdigger's Cage", rip], vec![orb]),
        ("hapatra", "Blowfly Infestation drains the table", vec![rip], vec![orb]),
        ("hapatra", "Blowfly Infestation makes Treasures", vec![rip], vec![orb]),
        ("hapatra", "Blowfly Infestation charges Wickersmith's Tools", vec![rip], vec![orb]),
        ("hapatra", "Scurry Oak and Ivy Lane Denizen", vec![orb, "Doorkeeper Thrull"], vec![rip]),
        ("hapatra", "Scurry Oak and Ivy Lane Denizen with Mirkwood Bats", vec![orb], vec![rip]),
        ("hapatra", "Yawgmoth and Scurry Oak", vec![orb, rip, "Cursed Totem"], vec![]),
        ("hapatra", "Yawgmoth and Scurry Oak with Mirkwood Bats", vec![orb, "Cursed Totem"], vec![rip]),
        ("hapatra", "Yawgmoth's chain with a drain", vec![rip, "Cursed Totem"], vec![orb]),
        ("hapatra", "Yawgmoth's chain with a drain that needs no death", vec!["Cursed Totem"], vec![rip, orb]),
        ("hapatra", "Yawgmoth's chain with Young Wolf", vec![rip, "Grafdigger's Cage", "Soulless Jailer", "Containment Priest", "Cursed Totem"], vec![orb]),
        ("brago", "Brago, a trigger copier and two mana rocks", vec!["Stony Silence", "Collector Ouphe"], vec![rip, "Cursed Totem"]),
    ] {
        for (law, yes) in stops.iter().map(|l| (l, true)).chain(lets.iter().map(|l| (l, false))) {
            let mut t = table([deck, "lathliss", "giada", "sai"]);
            t.put(1, law, 1);
            assert_eq!(t.0.law_stops(0, &t.0.db.combos[combo(&t, name)]), yes, "{name}: {law}");
        }
    }
}
#[test]
fn loops_under_rest_in_peace_and_torpor_orb_played_out() {
    // Blowfly Infestation: nothing dies, nothing starts
    for law in ["", "Rest in Peace"] {
        let mut t = table(["hapatra", "lathliss", "giada", "sai"]);
        for n in ["Hapatra, Vizier of Poisons", "Blowfly Infestation", "Zulaport Cutthroat"] { t.put(0, n, 1); }
        let s = t.put(0, "Snake 1/1", 3);
        if !law.is_empty() { t.put(1, law, 1); }
        let i = t.0.idx(s).unwrap();
        t.0.put_minus(i, 1, 0);
        t.0.settle();
        assert_eq!(t.0.over, law.is_empty(), "{law}");
    }
    // a counter on Scurry Oak makes one Squirrel, and Ivy Lane Denizen doesn't see it
    for (law, more) in [("", true), ("Torpor Orb", false)] {
        let mut t = table(["hapatra", "lathliss", "giada", "sai"]);
        t.put(0, "Ivy Lane Denizen", 1);
        let o = t.put(0, "Scurry Oak", 1);
        if !law.is_empty() { t.put(1, law, 1); }
        let i = t.0.idx(o).unwrap();
        t.0.add_counters(i, 1);
        t.0.settle();
        assert_eq!(t.n(0, "Squirrel 1/1") > 1, more, "{law}: {}", t.n(0, "Squirrel 1/1"));
    }
}
#[test]
fn grenzo_puts_the_card_onto_the_battlefield_from_where_it_went() {
    for (law, goes) in [("", true), ("Rest in Peace", true), ("Soulless Jailer", false), ("Grafdigger's Cage", false)] {
        let mut t = table(["wort", "lathliss", "giada", "sai"]);
        let g = t.put(0, "Grenzo, Dungeon Warden", 1);
        t.put(0, "Swamp", 2);
        if !law.is_empty() { t.put(1, law, 1); }
        t.0.pl[0].library = vec![t.c("Goblin Recruiter"), t.c("Swamp"), t.c("Swamp")];
        t.0.act(0, Action::Ability(g, 0, 0));
        t.0.settle();
        assert_eq!((t.n(0, "Goblin Recruiter"), t.0.pl[0].gy.len()), if goes { (1, 0) } else { (0, 1) }, "{law}");
    }
}

// ---- answers each time
fn crawler(lands: usize, field: bool) -> (T, usize) {
    let mut t = table(["gisa", "lathliss", "giada", "sai"]);
    for n in ["Carrion Feeder", "Vengeful Dead"] { t.put(0, n, 1); }
    t.put(0, "Swamp", lands);
    if field { t.put(0, "Gravecrawler", 1); } else { let c = t.c("Gravecrawler"); t.0.pl[0].gy.push(c) }
    let k = combo(&t, "Gravecrawler dies again and again, each opponent loses life");
    (t, k)
}
#[test]
fn gravecrawler_pays_what_it_costs_and_can_be_countered() {
    for field in [false, true] {
        // {1} more: five lands are two rounds
        let (mut t, k) = crawler(5, field);
        t.0.pl[2].levy = 1;
        let mut n = 0;
        while t.0.combo_ready(0, k) { t.0.act(0, Action::Combo(k)); n += 1 }
        assert_eq!((n, 40 - t.life(1), t.0.pl[0].cast_all), (2, 2, 2), "{field}: {}", log(&t));
        // the counters for Carrion Feeder are real
        let i = t.0.bf.iter().position(|m| m.card == t.c("Carrion Feeder")).unwrap();
        assert_eq!(t.0.bf[i].counters, 2);
    }
    // a counterspell where the one point is deadly
    let (mut t, k) = crawler(1, false);
    t.0.pl[2].life = 1;
    t.put(2, "Island", 2);
    t.hand(2, "Counterspell");
    t.0.act(0, Action::Combo(k));
    assert!(t.0.pl[2].alive && t.0.pl[2].hand.is_empty() && t.0.pl[0].gy.len() == 1, "{}", log(&t));
}
#[test]
fn a_person_can_answer_drake_and_venser_in_the_second_round() {
    let play = |moves: Vec<Move>| {
        let mut t = table(["brago", "lathliss", "hermes", "sai"]);
        t.put(0, "Snow-Covered Island", 5);
        t.put(0, "Panharmonicon", 1);
        for n in ["Peregrine Drake", "Venser, Shaper Savant"] { t.hand(0, n) }
        t.put(2, "Island", 4);
        t.put(2, "Dragonlord's Servant", 2);
        t.hand(2, "Counterspell");
        t.0.human = Some(Box::new(Human::new(2, moves)));
        let k = combo(&t, "Peregrine Drake and Venser return each other, every trigger twice");
        t.0.act(0, Action::Combo(k));
        t
    };
    // Counterspell is offered for each of the four spells
    let mut moves = vec![];
    for n in 0..4 {
        let t = play(moves.clone());
        assert!(matches!(t.0.human.as_ref().unwrap().ask, Some(Ask::Act { .. })), "question {n}: {}", log(&t));
        moves.push(Move::Act(0));
    }
    let t = play(moves.clone());
    assert!(t.0.human.as_ref().unwrap().ask.is_none() && t.n(2, "Dragonlord's Servant") == 0, "{}", log(&t));
    moves[3] = Move::Act(1);
    let t = play(moves);
    assert!(t.n(2, "Dragonlord's Servant") == 2 && log(&t).contains("the combo is broken"), "{}", log(&t));
}

// ---- a way out
#[test]
fn a_creature_leaves_before_it_is_exiled_until() {
    for by in ["Detention Sphere", "Grasp of Fate"] {
        for (deck, beast, card) in [("hermes", "Tidespout Tyrant", "Unsummon"), ("irenicus", "Deep-Sea Kraken", "Suspend")] {
            let mut t = table([deck, "giada", "lathliss", "sai"]);
            t.put(0, "Snow-Covered Island", 2);
            t.put(0, beast, 1);
            t.hand(0, card);
            t.0.active = 1;
            let c = t.c(by);
            t.0.enter(c, 1, 1, 0, false, false, None);
            t.0.settle();
            assert_eq!((t.n(0, beast), holds(&t, 0, card)), (0, 0), "{by} {card}: {}", log(&t));
            assert!(holds(&t, 0, beast) == 1 || t.0.pl[0].suspended.len() == 1, "{by} {card}");
        }
    }
}
#[test]
fn a_person_may_answer_removal_of_one_creature_with_synthetic_destiny() {
    let make = |human: Option<Vec<Move>>| {
        let mut t = table(["hermes", "lathliss", "giada", "sai"]);
        t.put(0, "Snow-Covered Island", 8);
        t.put(0, "Tidespout Tyrant", 1);
        t.hand(0, "Synthetic Destiny");
        t.put(1, "Snow-Covered Plains", 1);
        t.0.human = human.map(|m| Box::new(Human::new(0, m)));
        t.0.active = 1;
        t.hand(1, "Swords to Plowshares");
        t.0.act(1, Action::Cast(From::Hand(0), 0));
        t.0.settle();
        t
    };
    let Some(Ask::Act { choices, .. }) = make(Some(vec![])).0.human.unwrap().ask else { panic!("no question") };
    assert_eq!(choices.len(), 2);
    // (the Tyrant returns something as it is cast)
    let mut t = make(Some(vec![Move::Act(1), Move::Pick(vec![0])]));
    assert!(!t.0.over, "{:?}", t.0.human.as_ref().unwrap().ask);
    assert_eq!((holds(&t, 0, "Synthetic Destiny"), t.n(0, "Tidespout Tyrant")), (0, 0), "{}", log(&t));
    t.0.human = None;
    t.0.end_turn();
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & CREATURE != 0).count(), 1);
}
