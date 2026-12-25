//! A person decides otherwise than the pilot would, and that is what happens.
use super::*;
use crate::human::*;

fn label(o: &crate::human::Opt) -> String {
    let who = o.player.map_or(String::new(), |p| format!("player {p}"));
    let card = o.card.map_or("", |c| db().cards[c as usize].name.as_str());
    format!("{who} {card} {}", o.text.as_deref().unwrap_or(""))
}
/// Plays the position: the first question with `title` is answered with the option that says `want`, which is not the hint; all others
/// as hinted. With no such question or option it fails with what was asked.
pub(super) fn other(deck: &str, title: &str, want: &[&str], play: impl Fn(&mut T)) -> T {
    let (mut moves, mut found, mut seen): (Vec<Move>, bool, Vec<String>) = (vec![], false, vec![]);
    for _ in 0..60 {
        let mut t = T::of(deck);
        (t.0.log, t.0.snaps) = (Some(vec![]), Some(vec![]));
        t.0.human = Some(Box::new(Human::new(0, moves.clone())));
        play(&mut t);
        let Some(a) = t.0.human.as_ref().unwrap().ask.clone() else { assert!(found, "never asked: {title}; but {seen:?}"); return t };
        let mut m = a.hint();
        if let Ask::Pick { title: s, options, hint, .. } = &a {
            let l: Vec<String> = options.iter().map(label).collect();
            seen.push(format!("{s} {l:?} {hint:?}"));
            if !found && s.contains(title) {
                let v: Vec<usize> = want.iter().map(|w| l.iter().position(|x| x.contains(w)).unwrap_or_else(|| panic!("no {w} in {seen:?}"))).collect();
                assert!(v != *hint, "the hint itself: {seen:?}");
                (m, found) = (Move::Pick(v), true);
            }
        }
        moves.push(m);
    }
    panic!("no end: {seen:?}")
}
fn has(z: &[CardId], t: &T, n: &str) -> bool { z.contains(&t.c(n)) }
fn library(t: &mut T, top_first: &[&str]) {
    let v: Vec<CardId> = top_first.iter().rev().map(|n| t.c(n)).collect();
    t.0.pl[0].library = v;
}
fn grave(t: &mut T, n: &[&str]) {
    let v: Vec<CardId> = n.iter().map(|n| t.c(n)).collect();
    t.0.pl[0].gy = v;
}

#[test]
fn whom_to_exile() {
    let t = other("giada", "Exile which", &["Dragonlord's Servant"], |t| {
        t.put(0, "Plains", 1);
        t.put(1, "Scourge of Valkas", 1);
        t.put(2, "Dragonlord's Servant", 1);
        t.hand(0, "Swords to Plowshares");
        t.cast(0);
    });
    assert_eq!((t.n(1, "Scourge of Valkas"), t.n(2, "Dragonlord's Servant")), (1, 0));
}
#[test]
fn where_the_bolt_goes() {
    let t = other("lathliss", "3 damage", &["player 2"], |t| {
        t.put(0, "Mountain", 1);
        t.put(1, "Dragonlord's Servant", 1);
        t.hand(0, "Lightning Bolt");
        t.cast(0);
    });
    assert_eq!((t.life(1), t.life(2), t.life(3), t.n(1, "Dragonlord's Servant")), (40, 37, 40, 1));
}
#[test]
fn what_goes_back_to_hand() {
    let t = other("hermes", "owner's hand", &["Dragonlord's Servant"], |t| {
        t.put(0, "Island", 1);
        t.put(1, "Scourge of Valkas", 1);
        t.put(2, "Dragonlord's Servant", 1);
        t.hand(0, "Unsummon");
        t.cast(0);
    });
    assert_eq!((t.n(1, "Scourge of Valkas"), t.n(2, "Dragonlord's Servant")), (1, 0));
    assert!(has(&t.0.pl[2].hand, &t, "Dragonlord's Servant"));
}
#[test]
fn who_wears_the_aura() {
    let t = other("lightpaws", "which", &["Giver of Runes"], |t| {
        t.put(0, "Plains", 1);
        t.put(0, "Light-Paws, Emperor's Voice", 1);
        t.put(0, "Giver of Runes", 1);
        // (nothing to search for)
        library(t, &["Plains", "Plains"]);
        t.hand(0, "Ethereal Armor");
        t.cast(0);
    });
    let (a, g) = (t.c("Ethereal Armor"), t.c("Giver of Runes"));
    let on = t.0.bf.iter().find(|m| m.card == a).unwrap().attached;
    assert_eq!(t.0.bf[t.0.idx(on).unwrap()].card, g);
}
#[test]
fn protection_from_a_colour() {
    let t = other("lightpaws", "colour", &["Green"], |t| {
        t.put(1, "Scourge of Valkas", 1);
        let m = t.put(0, "Mother of Runes", 1);
        t.0.act(0, Action::Ability(m, 0, 0));
        t.0.settle();
    });
    assert_eq!(t.0.bf.iter().find(|m| m.ctrl == 0).unwrap().tprot & 31, 16);
}
#[test]
fn what_a_tutor_finds() {
    let t = other("wort", "from your library", &["Goblin Lackey"], |t| {
        library(t, &["Mountain", "Goblin Lackey", "Goblin Ringleader", "Goblin Chieftain", "Mountain"]);
        let c = t.c("Goblin Matron");
        t.0.enter(c, 0, 0, 1, false, false, None);
        t.0.settle();
    });
    assert_eq!(t.0.pl[0].hand, [t.c("Goblin Lackey")]);
}
#[test]
fn what_comes_back_from_the_graveyard() {
    let set = |t: &mut T| { t.put(0, "Forest", 2); grave(t, &["Early Harvest", "Llanowar Elves", "Beast Within"]); t.hand(0, "Regrowth"); t.cast(0) };
    let t = other("shigeki", "Return which", &["Llanowar Elves"], set);
    assert_eq!(t.0.pl[0].hand, [t.c("Llanowar Elves")]);
    let t = other("sidisi", "Return which", &["Sidisi, Undead Vizier"], |t| {
        t.put(0, "Swamp", 1);
        grave(t, &["Sidisi, Undead Vizier", "Fell Stinger"]);
        t.hand(0, "Disentomb");
        t.cast(0);
    });
    assert_eq!(t.0.pl[0].hand, [t.c("Sidisi, Undead Vizier")]);
}
#[test]
fn whom_to_exploit() {
    let t = other("sidisi", "Exploit", &["None"], |t| {
        t.put(0, "Swamp", 1);
        t.put(0, "Goblin Lackey", 1);
        let c = t.c("Sidisi, Undead Vizier");
        t.0.enter(c, 0, 0, 1, false, false, None);
        t.0.settle();
    });
    assert_eq!((t.n(0, "Goblin Lackey"), t.n(0, "Sidisi, Undead Vizier"), t.0.pl[0].hand.len()), (1, 1, 0));
}
#[test]
fn what_to_discard() {
    let t = other("gornog", "Discard", &["Lightning Bolt", "Dragon Tempest"], |t| {
        t.put(0, "Mountain", 1);
        library(t, &["Mountain", "Mountain", "Mountain"]);
        for n in ["Faithless Looting", "Lightning Bolt", "Dragon Tempest"] { t.hand(0, n) }
        t.cast(0);
    });
    assert_eq!(t.0.pl[0].hand, [t.c("Mountain"); 2]);
}
#[test]
fn down_to_seven_cards() {
    let t = other("gornog", "Discard", &["Lightning Bolt"], |t| {
        t.put(0, "Mountain", 3);
        for n in ["Mountain", "Mountain", "Mountain", "Mountain", "Mountain", "Mountain", "Mountain", "Lightning Bolt"] { t.hand(0, n) }
        t.0.discard(0, 1);
    });
    assert_eq!((t.0.pl[0].hand.len(), &t.0.pl[0].gy[..]), (7, &[t.c("Lightning Bolt")][..]));
}
#[test]
fn scry_to_the_bottom() {
    let t = other("hermes", "on the bottom", &["Impulse"], |t| {
        t.put(0, "Island", 5);
        library(t, &["Impulse", "Opt", "Island"]);
        t.hand(0, "Opt");
        t.cast(0);
    });
    assert_eq!((&t.0.pl[0].hand[..], t.0.pl[0].library[0]), (&[t.c("Opt")][..], t.c("Impulse")));
}
#[test]
fn surveil_into_the_graveyard() {
    let t = other("gisa", "top cards into your graveyard", &["Go for the Throat"], |t| {
        t.put(0, "Swamp", 5);
        library(t, &["Go for the Throat", "Swamp"]);
        let c = t.c("Raucous Theater");
        t.0.enter(c, 0, 0, 1, false, false, None);
        t.0.settle();
    });
    assert_eq!(t.0.pl[0].gy, [t.c("Go for the Throat")]);
}
#[test]
fn which_of_the_top_cards() {
    let t = other("hermes", "into your hand", &["Island"], |t| {
        t.put(0, "Island", 6);
        library(t, &["Opt", "Island", "Dig Through Time", "Unsummon", "Opt"]);
        t.hand(0, "Impulse");
        t.cast(0);
    });
    assert_eq!((&t.0.pl[0].hand[..], t.0.pl[0].library.len()), (&[t.c("Island")][..], 4));
}
#[test]
fn cards_back_on_top() {
    let t = other("zaffai", "on top of your library", &["Ponder"], |t| {
        t.put(0, "Island", 1);
        library(t, &["Island", "Island", "Mountain", "Mountain"]);
        for n in ["Brainstorm", "Ponder", "Dig Through Time"] { t.hand(0, n) }
        t.cast(0);
    });
    // the first of the two lies below the second
    assert_eq!(t.0.pl[0].library[1], t.c("Ponder"));
    let t = other("zaffai", "or shuffle", &["Shuffle"], |t| {
        t.put(0, "Island", 1);
        library(t, &["Dig Through Time", "Brainstorm", "Aether Gale", "Mountain"]);
        t.hand(0, "Ponder");
        t.cast(0);
    });
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].library.len()), (1, 3));
}
#[test]
fn the_order_on_top() {
    let mut seen = vec![];
    for k in 0..3 {
        let mut t = T::of("zaffai");
        t.0.human = Some(Box::new(Human::new(0, vec![Move::Pick(vec![k]), Move::Pick(vec![0])])));
        let mut v = vec![t.c("Opt"), t.c("Ponder"), t.c("Brainstorm")];
        t.0.order_top(0, None, &mut v);
        assert!(!t.0.over);
        seen.push(v[0]);
    }
    let t = T::new();
    assert_eq!(seen, [t.c("Opt"), t.c("Ponder"), t.c("Brainstorm")]);
}
#[test]
fn whom_to_flicker() {
    let t = other("brago", "Exile", &["Wall of Omens"], |t| {
        t.put(0, "Plains", 1);
        library(t, &["Plains", "Plains", "Plains"]);
        t.put(0, "Goblin Lackey", 1);
        t.put(0, "Wall of Omens", 1);
        t.hand(0, "Cloudshift");
        t.cast(0);
    });
    let c = t.c("Wall of Omens");
    // a new object, which draws a card
    assert!(t.0.bf.iter().any(|m| m.card == c && m.sick) && t.0.pl[0].hand == [t.c("Plains")]);
}
#[test]
fn what_to_copy() {
    let t = other("brago", "opy", &["Goblin Lackey"], |t| {
        t.put(0, "Goblin Lackey", 1);
        t.put(0, "Scourge of Valkas", 1);
        let c = t.c("Glasspool Mimic");
        t.0.enter(c, 0, 0, 1, false, false, None);
        t.0.settle();
    });
    assert_eq!((t.n(0, "Goblin Lackey"), t.n(0, "Scourge of Valkas")), (2, 1));
}
#[test]
fn which_mode() {
    let t = other("shigeki", "Choose", &["raveyard"], |t| {
        t.put(0, "Forest", 2);
        library(t, &["Forest", "Forest"]);
        grave(t, &["Llanowar Elves"]);
        t.hand(0, "Evolution Charm");
        t.cast(0);
    });
    assert!(has(&t.0.pl[0].hand, &t, "Llanowar Elves"));
}
#[test]
fn two_choices_of_a_bite() {
    let t = other("ghalta", "which", &["Dragonlord's Servant"], |t| {
        t.put(0, "Forest", 2);
        t.put(0, "Ghalta, Primal Hunger", 1);
        t.put(1, "Scourge of Valkas", 1);
        t.put(2, "Dragonlord's Servant", 1);
        t.hand(0, "Bite Down");
        t.cast(0);
    });
    assert_eq!((t.n(1, "Scourge of Valkas"), t.n(2, "Dragonlord's Servant")), (1, 0));
}
#[test]
fn six_of_seven() {
    // one's own creature instead of the best one of the others
    let t = other("zaffai", "which permanents", &["Dragonlord's Servant", "Scourge of Valkas", "Dragon Tempest", "Goblin Matron", "Goblin Ringleader", "Goblin Lackey"], |t| {
        t.put(0, "Island", 5);
        t.put(0, "Goblin Lackey", 1);
        for n in ["Dragonlord's Servant", "Scourge of Valkas", "Dragon Tempest", "Lathliss, Dragon Queen", "Goblin Matron", "Goblin Ringleader"] { t.put(1, n, 1); }
        t.hand(0, "Aether Gale");
        t.cast(0);
    });
    assert_eq!((t.n(1, "Lathliss, Dragon Queen"), t.n(1, "Scourge of Valkas"), t.n(0, "Goblin Lackey")), (1, 0, 0));
}
#[test]
fn into_the_graveyard() {
    let t = other("wort", "into your graveyard", &["Mountain"], |t| {
        t.put(0, "Swamp", 1);
        library(t, &["Mountain", "Goblin Chieftain", "Goblin Lackey"]);
        t.hand(0, "Entomb");
        t.cast(0);
    });
    assert!(has(&t.0.pl[0].gy, &t, "Mountain") && t.0.pl[0].library.len() == 2);
}
#[test]
fn everything_a_person_could_do() {
    // six creatures: the Equipment may go on any of them, the pilot tries three
    let mut t = T::of("wort");
    let e = t.put(0, "Skullclamp", 1);
    t.put(0, "Mountain", 1);
    for n in ["Goblin Lackey", "Goblin Matron", "Goblin Ringleader", "Goblin Chieftain", "Scourge of Valkas", "Lathliss, Dragon Queen"] { t.put(0, n, 1); }
    let n = |v: Vec<Action>| v.into_iter().filter(|a| matches!(a, Action::Equip(x, _) if *x == e)).count();
    assert_eq!((n(t.0.actions_of(0, false, false)) < 6, n(t.0.actions_of(0, false, true))), (true, 6));
}
#[test]
fn the_pilot_does_the_rest() {
    let run = |moves: Vec<Move>| {
        let mut t = T::of("gisa");
        t.0.human = Some(Box::new(Human::new(0, moves)));
        let o = [Pick::Text("a".into()), Pick::Text("b".into())];
        // each time another board, so that "the same answer" is no help
        let v: Vec<usize> = (0..12).map(|_| t.0.choose(0, "Which", None, &o, |_| 0)).collect();
        (v, t.0.human.unwrap().ask)
    };
    let one = Move::Pick(vec![1]);
    let Some(Ask::Pick { options, .. }) = run(vec![one.clone(); 3]).1 else { panic!() };
    assert_eq!(options.len(), 3);
    let (v, ask) = run(vec![one.clone(), one.clone(), one, Move::Pick(vec![2])]);
    assert_eq!((v, ask), (vec![1, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0], None));
}
#[test]
fn modes_without_a_line_of_their_own_say_what_they_do() {
    let t = T::of("gornog");
    let of: Vec<Vec<Fx>> = serde_json::from_str(r#"[[{"do": "remove", "how": "destroy", "to": "artifact opp"}], [{"do": "remove", "how": "bounce", "to": "each white"}],
        [{"do": "cant_block", "f": "creature opp", "max": 2}], [{"do": "draw", "n": 2, "who": "low_opp"}], [{"do": "pump", "p": -1, "t": -1, "to": "each creature mv<=3"}]]"#).unwrap();
    let id = t.0.db.cards.iter().position(|c| c.name == "Mountain").unwrap();
    assert_eq!(t.0.mode_names(id as CardId, &of), ["destroy target artifact", "return to hand: each white permanent", "creature can't block (up to 2)", "an opponent draws 2 cards", "-1/-1 to each creature of mana value 3 or less"]);
}
#[test]
fn what_delve_takes() {
    let t = other("zaffai", "Delve", &["Brainstorm", "Mountain", "Opt", "Ponder", "Aether Gale", "Unsummon"], |t| {
        t.put(0, "Island", 2);
        grave(t, &["Island", "Mountain", "Opt", "Brainstorm", "Ponder", "Aether Gale", "Unsummon"]);
        library(t, &["Island", "Island", "Island", "Island", "Island", "Island", "Island", "Island"]);
        t.hand(0, "Dig Through Time");
        t.cast(0);
    });
    assert_eq!((has(&t.0.pl[0].gy, &t, "Island"), t.0.pl[0].gy.len()), (true, 2));
}
#[test]
fn nobody_to_demonstrate_to() {
    let play = |t: &mut T| {
        t.put(0, "Mountain", 5);
        library(t, &["Goblin Lackey", "Goblin Lackey", "Goblin Lackey"]);
        t.hand(0, "Creative Technique");
        t.cast(0);
    };
    assert_eq!(other("zaffai", "Demonstrate", &["None"], play).n(0, "Goblin Lackey"), 1);
    assert_eq!(other("zaffai", "Demonstrate", &["player 3"], play).n(0, "Goblin Lackey"), 2);
}
#[test]
fn a_celebrant_that_is_not_exerted() {
    let t = other("gornog", "You may", &["No"], |t| {
        let c = t.put(0, "Combat Celebrant", 1);
        t.hit(&[(c, 1)]);
    });
    assert_eq!((t.0.bf.iter().filter(|m| m.exerted).count(), t.life(1)), (0, 36));
}
#[test]
fn a_dagger_that_stays_a_dagger() {
    let t = other("hermes", "You may", &["No"], |t| {
        let (c, e) = (t.put(0, "Dragonlord's Servant", 1), t.put(0, "Dowsing Dagger", 1));
        let i = t.0.idx(e).unwrap();
        t.0.bf[i].attached = c;
        t.0.refresh();
        t.hit(&[(c, 1)]);
    });
    assert_eq!((t.n(0, "Dowsing Dagger"), t.n(0, "Lost Vale")), (1, 0));
}
#[test]
fn no_card_from_the_last_of_the_library() {
    let play = |t: &mut T, n: usize| {
        let (c, e) = (t.put(0, "Dragonlord's Servant", 1), t.put(0, "Rogue's Gloves", 1));
        library(t, &["Mountain"; 40][..n]);
        let i = t.0.idx(e).unwrap();
        t.0.bf[i].attached = c;
        t.0.refresh();
        t.hit(&[(c, 1)]);
    };
    assert_eq!(other("alexios", "You may", &["No"], |t| play(t, 1)).0.pl[0].library.len(), 1);
    // (with a full library that is no question)
    let mut t = T::of("alexios");
    t.0.human = Some(Box::new(Human::new(0, vec![])));
    play(&mut t, 40);
    assert_eq!((t.0.pl[0].library.len(), t.0.human.as_ref().unwrap().ask.is_none()), (39, true));
}
#[test]
fn what_untaps_under_smoke() {
    let t = other("alexios", "Untap which", &["Servo"], |t| {
        t.put(0, "Smoke", 1);
        for n in ["Leyline Tyrant", "Servo"] { let x = t.put(0, n, 1); let i = t.0.idx(x).unwrap(); t.0.bf[i].tapped = true; }
        library(t, &["Mountain", "Mountain"]);
        t.0.begin_turn();
    });
    let up = |n: &str| t.0.bf.iter().any(|m| m.card == t.c(n) && !m.tapped);
    assert!(up("Servo") && !up("Leyline Tyrant"));
}
#[test]
fn which_legend_stays() {
    let t = other("lathliss", "which one stays", &["Lathliss, Dragon Queen"], |t| {
        // (the first one listed is the older one, with the counters)
        let old = t.put(0, "Lathliss, Dragon Queen", 1);
        let i = t.0.idx(old).unwrap();
        t.0.bf[i].counters = 3;
        let c = t.c("Lathliss, Dragon Queen");
        t.0.enter(c, 0, 0, 1, false, false, None);
        t.0.settle();
    });
    assert_eq!(t.0.bf.iter().filter(|m| m.card == t.c("Lathliss, Dragon Queen")).map(|m| m.counters).collect::<Vec<_>>(), [3]);
}
#[test]
fn mana_of_one_colour() {
    let t = other("zaffai", "Mana of which colour", &["Green"], |t| {
        t.put(0, "Mountain", 10);
        library(t, &["Island"; 12]);
        t.hand(0, "Apex of Power");
        t.cast(0);
    });
    assert_eq!(t.0.pl[0].pool[4], 10);
}
#[test]
fn who_sneaks_home() {
    let t = other("hermes", "Return which unblocked", &["Dragonlord's Servant"], |t| {
        t.put(0, "Island", 1);
        t.put(0, "Hermes, Overseer of Elpis", 1);
        let (a, b) = (t.put(0, "Bird 1/1", 1), t.put(0, "Dragonlord's Servant", 1));
        t.hand(0, "Donatello's Technique");
        t.hit(&[(a, 1), (b, 1)]);
    });
    assert_eq!(t.n(0, "Dragonlord's Servant"), 0);
    assert!(has(&t.0.pl[0].hand, &t, "Dragonlord's Servant"));
}
#[test]
fn on_top_or_on_the_bottom() {
    let t = other("zaffai", "Where in your library", &["bottom"], |t| {
        t.put(1, "Island", 5);
        t.hand(1, "Aetherspouts");
        let a = t.put(0, "Etali, Primal Storm", 1);
        t.0.pl[1].life = 6;
        library(t, &["Island"; 9]);
        t.hit(&[(a, 1)]);
    });
    assert_eq!(t.0.pl[0].library[0], t.c("Etali, Primal Storm"));
}
#[test]
fn which_land_pays_for_retrace() {
    let t = other("zaffai", "Discard which land?", &["Mountain"], |t| {
        t.put(0, "Island", 5);
        t.put(0, "Mountain", 5);
        t.0.pl[0].gy = vec![t.c("Call the Skybreaker")];
        t.0.pl[0].hand = vec![t.c("Island"), t.c("Mountain")];
        t.0.act(0, Action::Cast(From::Gy(0), 0));
    });
    assert!(has(&t.0.pl[0].hand, &t, "Island") && has(&t.0.pl[0].gy, &t, "Mountain"));
}
#[test]
fn nothing_is_sacrificed_for_a_person_before_the_upkeep() {
    // five cards left against four, but a Demon draws one more each turn: the pilot gets rid of it at High Market, a person has to do it
    for person in [false, true] {
        let mut t = T::of("sidisi");
        if person { t.0.human = Some(Box::new(Human::new(0, vec![]))) }
        t.put(0, "Doomsday Excruciator", 1);
        t.put(0, "High Market", 1);
        library(&mut t, &["Swamp"; 5]);
        for p in 1..4 { let l = t.c("Island"); t.0.pl[p].library = vec![l; 4]; }
        t.0.active = 0;
        t.0.before_draws(0, Ev::Upkeep);
        assert_eq!(t.n(0, "Doomsday Excruciator"), if person { 1 } else { 0 }, "{person}");
    }
    // the same before the end step that takes the last card
    for person in [false, true] {
        let mut t = T::of("sidisi");
        if person { t.0.human = Some(Box::new(Human::new(0, vec![]))) }
        t.0.any.short = true;
        t.put(0, "Sinister Gnarlbark", 1);
        t.put(0, "High Market", 1);
        for p in 0..4 { let l = t.c("Swamp"); t.0.pl[p].library = vec![l; 1]; }
        t.0.active = 0;
        t.0.phase = Phase::Main2;
        t.0.before_draws(0, Ev::End);
        assert_eq!(t.n(0, "Sinister Gnarlbark"), if person { 1 } else { 0 }, "{person}");
    }
}
