//! What a person is told and asked by the rules: attacks, Vehicles, labels, what may be left out.
use super::*;
use crate::human::*;

fn seat(t: &mut T, moves: &[Move]) {
    (t.0.log, t.0.snaps) = (Some(vec![]), Some(vec![]));
    for q in &mut t.0.pl { q.hand.clear() }
    t.0.human = Some(Box::new(Human::new(0, moves.to_vec())));
}
fn asked(t: &T) -> Option<Ask> { t.0.human.as_ref().unwrap().ask.clone() }
/// Attacks with player 0's board, blocks left out.
fn attack(board: &dyn Fn(&mut T), moves: &[Move]) -> T {
    let mut t = T::of("gisa");
    board(&mut t);
    seat(&mut t, moves);
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    t
}

#[test]
fn who_has_to_attack_and_whom() {
    let board = |t: &mut T| { t.put(0, "Darksteel Juggernaut", 1); t.put(0, "Dragonlord's Servant", 1); t.put(0, "Swamp", 1); t.put(1, "Propaganda", 1); };
    let t = attack(&board, &[]);
    let id = |n: &str| t.0.bf.iter().find(|m| m.card == t.c(n)).unwrap().id;
    let (jug, serv) = (id("Darksteel Juggernaut"), id("Dragonlord's Servant"));
    let Some(Ask::Attack { can, must, tax, most, hint, .. }) = asked(&t) else { panic!("{:?}", asked(&t)) };
    assert_eq!((can.len(), must, tax, most), (2, vec![jug], vec![(1, 2, 0)], 2));
    assert!(hint.iter().any(|h| h.0 == jug));
    // it goes though it was left out, and the log says so
    let t = attack(&board, &[Move::Attack(vec![(serv, 2)])]);
    assert!(t.0.log.as_ref().unwrap().iter().any(|l| l.contains("Darksteel Juggernaut has to attack")));
    assert!(t.life(2) < 40);
}
#[test]
fn a_planeswalker_is_attacked_by_hand() {
    let board = |t: &mut T| { let j = t.put(1, "Jaya Ballard", 1); let i = t.0.idx(j).unwrap(); t.0.bf[i].charge = 9; t.put(0, "Scourge of Valkas", 1); };
    let t = attack(&board, &[]);
    let Some(Ask::Attack { can, walkers, .. }) = asked(&t) else { panic!("{:?}", asked(&t)) };
    assert_eq!((walkers.len(), walkers[0].1), (1, 1));
    let left = |to: u32| { let t = attack(&board, &[Move::Attack(vec![(can[0], to)])]); (t.life(1), t.0.bf[t.0.idx(walkers[0].0).unwrap()].charge) };
    assert_eq!((left(WALKER + walkers[0].0), left(1)), ((40, 5), (36, 9)));
}
#[test]
fn a_vehicle_is_crewed_by_hand() {
    let play = |moves: &[Move]| {
        let mut t = T::of("sai");
        t.put(0, "Thopter Fabricator", 1);
        for n in ["Dragonlord's Servant", "Undead Butler", "Scourge of Valkas"] { t.put(0, n, 1); }
        seat(&mut t, moves);
        t.0.human_main(0);
        t
    };
    let t = play(&[]);
    let Some(Ask::Act { choices, .. }) = asked(&t) else { panic!("{:?}", asked(&t)) };
    let k = choices.iter().position(|c| c.how.contains("crew 2")).unwrap();
    let Some(Ask::Pick { power, options, min, .. }) = asked(&play(&[Move::Act(k)])) else { panic!() };
    assert_eq!((power, options.len(), min), (2, 3, 1));
    // one of power 1 isn't enough: another one helps
    let t = play(&[Move::Act(k), Move::Pick(vec![0])]);
    let v = t.0.bf.iter().find(|m| m.card == t.c("Thopter Fabricator")).unwrap();
    assert!(v.crewed && v.types & CREATURE != 0 && t.0.bf.iter().filter(|m| m.tapped).map(|m| m.p).sum::<i32>() >= 2);
}
#[test]
fn a_giver_doesnt_save_itself() {
    let play = |alone: bool| {
        let mut t = T::of("lightpaws");
        let g = t.put(0, "Giver of Runes", 1);
        let s = if alone { g } else { t.put(0, "Scourge of Valkas", 1) };
        t.put(1, "Swamp", 4);
        seat(&mut t, &[]);
        t.0.active = 1;
        t.hand(1, "Go for the Throat");
        t.0.aim = Some(s);
        t.0.act(1, Action::Cast(From::Hand(0), 0));
        (asked(&t), t.n(0, "Giver of Runes"))
    };
    assert_eq!(play(true), (None, 0));
    assert!(matches!(play(false).0, Some(Ask::Act { hint: 1, .. })));
}
#[test]
fn passing_ends_with_the_own_turn() {
    for u in [Pause::Mine, Pause::All] {
        let mut t = T::of("gisa");
        t.put(0, "Swamp", 2);
        t.put(1, "Dragonlord's Servant", 1);
        seat(&mut t, &[]);
        t.0.human.as_mut().unwrap().skip = Some((u, 1));
        t.0.active = 1;
        t.0.begin_turn();
        assert!(t.0.human.as_ref().unwrap().skip.is_some());
        t.0.active = 0;
        t.0.begin_turn();
        assert!(t.0.human.as_ref().unwrap().skip.is_none());
    }
}
/// The second main phase isn't asked about twice with nothing done in between.
#[test]
fn a_pass_is_enough() {
    let slug = |s: &str| db().decks.iter().position(|d| d.slug == s).unwrap();
    for (seed, pod) in [(3, ["hermes", "wort", "brago", "giada"]), (8, ["sai", "borg", "gisa", "satya"])] {
        let mut g = Game::new(db(), set(), &pod.map(slug), seed);
        g.log = Some(vec![]);
        g.human = Some(Box::new(Human { auto: Some((Auto::Hints, vec![])), ..Human::new(0, vec![]) }));
        g.mulligans();
        g.play();
        let h = g.human.unwrap();
        let asks = h.auto.unwrap().1;
        for (k, w) in asks.windows(2).enumerate() {
            let main = |a: &Ask| if let Ask::Act { when: When::Main2, choices, .. } = a { Some(choices.clone()) } else { None };
            assert!(!(main(&w[0]).is_some() && main(&w[0]) == main(&w[1]) && h.moves[k] == Move::Act(0)), "seed {seed}, question {k}: {:?}", w[1]);
        }
    }
}
#[test]
fn every_ability_says_what_it_does() {
    let t = T::of("gisa");
    let mut bad = vec![];
    for (c, d) in db().cards.iter().enumerate() {
        for k in 0..d.r.act.len() {
            let s = t.0.act_line(c as CardId, &d.r.act, k);
            let twice = (0..k).any(|j| d.r.act[j].combat == d.r.act[k].combat && t.0.act_line(c as CardId, &d.r.act, j) == s);
            if s.len() < 4 || s.contains("Fx") || twice || s.contains('\u{1}') { bad.push(format!("{} {k}: {s}", d.name)) }
        }
    }
    assert!(bad.is_empty(), "{bad:#?}");
    let line = |n: &str, k: usize| t.0.act_line(t.c(n), &t.0.def(t.c(n)).r.act, k);
    let l = [line("Skirk Prospector", 0), line("Skirk Prospector", 1)];
    assert!(l.iter().filter(|s| s.ends_with("(sacrificing itself)")).count() == 1, "{l:?}");
}
#[test]
fn what_the_card_says_may_be_left_out() {
    let t = T::of("shigeki");
    let may = |n: &str, verb: &str| {
        let mut m = T::of("shigeki");
        let id = m.put(0, "Forest", 1);
        let src = View { card: t.c(n), ..m.0.view(m.0.idx(id).unwrap()) };
        m.0.optional(&m.0.ctx(0, src), verb)
    };
    for (n, v) in [("Wear Down", "destroy"), ("Pinnacle Monk", "return"), ("Peerless Recycling", "return"), ("Consumed by Greed", "return"), ("Shigeki, Jukai Visionary", "return")] {
        if let Some(n) = db().index.keys().find(|k| k.starts_with(n)) { assert!(!may(n, v), "{n}") }
    }
    for (n, v) in [("Reap", "return"), ("Grapple with the Past", "return"), ("Peer Through Depths", "put")] { assert!(may(n, v), "{n}") }
}
/// Pilots never aim removal at their own; a person may.
#[test]
fn the_own_permanent_as_a_target() {
    let mut t = T::of("brago");
    t.put(0, "Island", 6);
    t.put(0, "Wall of Omens", 1);
    t.put(1, "Dragonlord's Servant", 1);
    seat(&mut t, &[]);
    t.hand(0, "Venser, Shaper Savant");
    t.cast(0);
    let Some(Ask::Pick { options, hint, .. }) = asked(&t) else { panic!("{:?}", asked(&t)) };
    let names: Vec<&str> = options.iter().map(|o| db().cards[o.card.unwrap() as usize].name.as_str()).collect();
    assert!(names[0] == "Dragonlord's Servant" && hint == [0] && names.contains(&"Wall of Omens"), "{names:?}");
}
#[test]
fn a_copier_is_a_creature_too() {
    let mut t = T::of("zaffai");
    t.put(0, "Island", 6);
    t.hand(0, "Naru Meha, Master Wizard");
    let n = |full| t.0.actions_of(0, false, full).iter().filter(|a| matches!(a, Action::Cast(..))).count();
    assert_eq!((n(false), n(true)), (0, 1));
}
#[test]
fn equal_choices_are_one() {
    let mut t = T::of("wort");
    let e = t.put(0, "Skullclamp", 1);
    t.put(0, "Mountain", 3);
    t.put(0, "Goblin Lackey", 3);
    t.put(0, "Goblin Matron", 1);
    seat(&mut t, &[]);
    t.0.human_main(0);
    let Some(Ask::Act { choices, hint, .. }) = asked(&t) else { panic!("{:?}", asked(&t)) };
    assert_eq!(choices.iter().filter(|c| c.on == e).count(), 2, "{choices:?}");
    assert!(hint < choices.len());
}
#[test]
fn a_copy_spell_is_listed_once() {
    let mut t = T::of("alexios");
    t.put(0, "Mountain", 4);
    t.put(1, "Mountain", 3);
    t.put(2, "Dragonlord's Servant", 2);
    seat(&mut t, &[]);
    t.0.active = 1;
    t.hand(0, "Reverberate");
    t.hand(1, "Lightning Bolt");
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    let Some(Ask::Act { choices, .. }) = asked(&t) else { panic!("{:?}", asked(&t)) };
    assert_eq!(choices.len(), 2, "{choices:?}");
}
#[test]
fn mana_made_by_hand_is_not_lost_unasked() {
    // Bolg's Company sacrifices Muxus for {B}{R}, and nothing in hand costs so little
    let play = |hand: Option<&str>, moves: &[Move]| {
        let mut t = T::of("wort");
        for n in ["Bolg's Company", "Muxus, Goblin Grandee"] { t.put(0, n, 1); }
        seat(&mut t, moves);
        if let Some(n) = hand { let c = t.c(n); t.0.pl[0].hand.push(c) }
        t.0.phase = Phase::Main1;
        t.0.human_main(0);
        t
    };
    let t = play(None, &[]);
    let Some(Ask::Act { choices, .. }) = asked(&t) else { panic!("{:?}", asked(&t)) };
    let k = choices.iter().position(|c| c.how.contains("Muxus")).unwrap();
    let t = play(None, &[Move::Act(k)]);
    let Some(Ask::Act { choices, .. }) = asked(&t) else { panic!("{:?}", asked(&t)) };
    assert_eq!(choices.len(), 1);
    let s = t.0.snap();
    assert_eq!((s.pl[0].pool, s.pl[0].gy.clone()), ([0, 0, 1, 1, 0, 0], vec![t.c("Muxus, Goblin Grandee")]));
    // and it pays for a card
    let t = play(Some("Conspicuous Snoop"), &[Move::Act(k)]);
    assert!(matches!(asked(&t), Some(Ask::Act { .. })));
    // passing goes on
    assert!(asked(&play(None, &[Move::Act(k), Move::Act(0)])).is_none());
}
#[test]
fn a_revealed_top_card_is_on_the_table() {
    let mut t = T::of("wort");
    let c = t.c("Goblin Matron");
    t.0.pl[0].library.push(c);
    t.0.pl[1].library.push(c);
    assert_eq!(t.0.snap().pl[0].top, None);
    t.put(0, "Conspicuous Snoop", 1);
    t.put(1, "Thundermane Dragon", 1);
    // the Dragon's controller alone may look
    seat(&mut t, &[]);
    let s = t.0.snap();
    assert_eq!((s.pl[0].top, s.pl[1].top), (Some(c), None));
}
#[test]
fn snoop_casts_from_the_top_and_borrows_abilities() {
    let play = |top: &str, lands: usize, moves: &[Move]| {
        let mut t = T::of("wort");
        for n in ["Conspicuous Snoop", "Goblin Matron"] { t.put(0, n, 1); }
        t.put(0, "Mountain", lands);
        let c = t.c(top);
        t.0.pl[0].library.push(c);
        seat(&mut t, moves);
        t.0.phase = Phase::Main1;
        t.0.human_main(0);
        t
    };
    let find = |top: &str, lands: usize, word: &str| {
        let t = play(top, lands, &[]);
        let Some(Ask::Act { choices, .. }) = asked(&t) else { panic!("{top}: {:?}", asked(&t)) };
        choices.iter().position(|c| c.how.contains(word)).unwrap_or_else(|| panic!("{top}: {choices:?}"))
    };
    let n = |t: &T, c: &str| t.0.bf.iter().filter(|m| t.0.def(m.card).name == c).count();
    let k = find("Goblin Lackey", 1, "top of the library");
    assert_eq!(n(&play("Goblin Lackey", 1, &[Move::Act(k)]), "Goblin Lackey"), 1);
    // Kiki-Jiki's ability: a copy of the Matron
    let k = find("Kiki-Jiki, Mirror Breaker", 1, "copy of target");
    let t = play("Kiki-Jiki, Mirror Breaker", 1, &[Move::Act(k), Move::Pick(vec![0])]);
    assert!(t.0.bf.iter().filter(|m| m.ctrl == 0).any(|m| m.copy), "{:?}", asked(&t));
}
