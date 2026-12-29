//! Tests of src/moves.rs, on cards as the converter writes them: `B` of blocks.rs sets up the table.
use super::blocks::B;
use crate::db::*;
use crate::game::*;
use crate::human::{Ask, Human, Move};

impl B {
    fn lies(&self, p: usize, n: &str) -> usize { let c = self.c(n); self.0.pl[p].gy.iter().filter(|&&k| k == c).count() }
    fn holds(&self, p: usize, n: &str) -> usize { let c = self.c(n); self.0.pl[p].hand.iter().filter(|&&k| k == c).count() }
    fn can_cast(&mut self, n: &str, x: i32) -> bool {
        let c = self.c(n);
        self.0.pl[0].hand.push(c);
        let a = Action::Cast(From::Hand(self.0.pl[0].hand.len() - 1), x);
        let yes = self.0.legal(0, a);
        self.0.pl[0].hand.pop();
        yes
    }
}

// ---- the tests
/// One card back from the graveyard, with a counter: with nothing there, with one and with several (the best).
#[test]
fn back_with_a_counter() {
    let mut t = B::new();
    t.lands(0, "Swamp", 2);
    t.grave(1, "Craw Wurm");
    assert!(!t.can_cast("Persist", 0), "only your own graveyard");
    t.grave(0, "Grizzly Bears");
    t.cast("Persist", 0);
    let bear = t.0.bf.iter().find(|m| m.card == t.c("Grizzly Bears")).unwrap().id;
    assert_eq!((t.pt(bear), t.lies(0, "Grizzly Bears")), ((1, 1), 0));
    let mut t = B::new();
    t.lands(0, "Swamp", 2);
    t.grave(0, "Grizzly Bears"); t.grave(0, "Craw Wurm"); t.grave(0, "Hill Giant");
    t.cast("Persist", 0);
    assert_eq!((t.n(0, "Craw Wurm"), t.0.pl[0].gy.len()), (1, 3), "and the spell lies there too");
}
/// The target is chosen before the price is paid: what is sacrificed for it can't be what returns.
#[test]
fn a_target_that_was_there_before() {
    let mut t = B::new();
    t.lands(0, "Mountain", 2);
    let engineer = t.put(0, "Goblin Engineer");
    let stone = t.put(0, "Mind Stone");
    assert!(!t.0.legal(0, Action::Ability(engineer, 0, stone as i32)), "nothing to aim at");
    t.grave(0, "Bonesplitter");
    t.act(engineer, 0, stone as i32);
    assert_eq!((t.n(0, "Bonesplitter"), t.n(0, "Mind Stone"), t.lies(0, "Mind Stone")), (1, 0, 1));
}
/// (It) is the card that has moved, also where it went to the graveyard and is none on the battlefield.
#[test]
fn chosen_first_then_moved() {
    for (more, field) in [(3, false), (7, true)] {
        let mut t = B::new();
        t.lands(0, "Swamp", 2);
        for _ in 0..more { t.grave(0, "Swamp"); }
        t.grave(0, "Hill Giant");
        t.cast("Stitch Together", 0);
        assert_eq!((t.n(0, "Hill Giant"), t.holds(0, "Hill Giant")), (field as usize, !field as usize));
    }
}
/// Each player's own choice, from their own graveyard; who has none puts none.
#[test]
fn each_player_one() {
    let mut t = B::new();
    t.lands(0, "Swamp", 2);
    t.grave(0, "Craw Wurm"); t.grave(1, "Grizzly Bears"); t.grave(1, "Hill Giant"); t.grave(2, "Swamp");
    t.cast("Exhume", 0);
    assert_eq!((t.n(0, "Craw Wurm"), t.n(1, "Hill Giant"), t.n(1, "Grizzly Bears"), t.n(2, "Swamp")), (1, 1, 0, 0));
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl > 1).count(), 0);
}
/// Everything from two zones into the libraries.
#[test]
fn hands_and_graveyards_shuffled_in() {
    let mut t = B::new();
    t.lands(0, "Island", 3);
    t.hand("Forest"); t.grave(0, "Forest"); t.grave(1, "Swamp");
    let of = |g: &Game| g.pl.iter().map(|q| q.hand.len() + q.gy.len() + q.library.len()).collect::<Vec<_>>();
    let mut was = of(&t.0);
    t.cast("Timetwister", 0);
    was[0] += 1;
    assert_eq!(of(&t.0), was);
    assert!(t.0.pl.iter().all(|q| q.hand.len() == 7) && t.0.pl[1].gy.is_empty() && t.0.pl[0].gy.len() == 1);
}
/// Three cards on top of a library that was searched: they are still there after the shuffle.
#[test]
fn on_top_after_the_search() {
    let mut t = B::new();
    t.lands(0, "Forest", 2); t.lands(0, "Plains", 1);
    for _ in 0..3 { t.top("Craw Wurm"); }
    for _ in 0..30 { t.top("Forest"); }
    let n = t.0.pl[0].library.len();
    t.cast("Congregation at Dawn", 0);
    let l = &t.0.pl[0].library;
    assert_eq!(l.len(), n);
    assert!(l[n - 3..].iter().all(|&c| t.0.def(c).types & CREATURE != 0));
}
/// An opponent chooses which of the cards that were found.
#[test]
fn an_opponent_chooses() {
    let mut t = B::new();
    t.lands(0, "Island", 4);
    let (hand, gy) = (t.cards(), t.0.pl[0].gy.len());
    t.cast("Gifts Ungiven", 0);
    assert_eq!((t.cards(), t.0.pl[0].gy.len()), (hand + 2, gy + 3));
    let mut t = B::new();
    t.lands(0, "Island", 3);
    t.cast("Intuition", 0);
    assert_eq!((t.cards(), t.0.pl[0].gy.len()), (1, 3));
}
/// The top card is looked at: a land may enter, else it goes to hand. The Forest that entered isn't looked for again.
#[test]
fn the_top_card() {
    for (top, field) in [("Forest", true), ("Craw Wurm", false)] {
        let mut t = B::new();
        // (another Forest under it isn't meant)
        t.top("Forest"); t.top(top);
        // (with a land drop left the hand is the better place)
        t.0.pl[0].land_drops = 0;
        let lib = t.0.pl[0].library.len();
        t.enters(0, "Risen Reef");
        assert_eq!((t.0.pl[0].library.len(), t.cards()), (lib - 1, !field as usize), "{top}");
        assert_eq!(t.n(0, "Forest"), field as usize);
        if field { assert!(t.0.bf.iter().find(|m| m.card == t.c("Forest")).unwrap().tapped) }
    }
}
/// Exiled with it, and back when it leaves: a token doesn't come back, a stolen creature goes to its owner.
#[test]
fn exiled_with_it() {
    let mut t = B::new();
    let giant = t.put(1, "Hill Giant");
    let hunter = t.enters(0, "Fiend Hunter");
    assert!(!t.there(giant));
    t.kill(hunter);
    assert_eq!((t.n(1, "Hill Giant"), t.0.pl[1].gone.len()), (1, 0));
    // (nothing to take: nothing comes back)
    let mut t = B::new();
    let hunter = t.enters(0, "Fiend Hunter");
    let n = t.0.bf.len();
    t.kill(hunter);
    assert_eq!(t.0.bf.len(), n - 1);
}
/// Exiled and back with a counter; a token is gone for good.
#[test]
fn there_and_back() {
    let mut t = B::new();
    t.lands(0, "Island", 2);
    let wall = t.put(0, "Wall of Omens");
    let hand = t.cards();
    t.cast("Planar Incision", 0);
    assert!(!t.there(wall), "it is a new object");
    let new = t.0.bf.iter().find(|m| m.card == t.c("Wall of Omens")).unwrap().id;
    assert_eq!((t.pt(new), t.cards()), ((1, 5), hand + 1));
}
/// Who chooses keeps; everything else goes.
#[test]
fn one_is_kept() {
    let mut t = B::new();
    t.lands(0, "Plains", 4);
    t.put(0, "Grizzly Bears"); t.put(0, "Craw Wurm"); t.put(1, "Hill Giant"); t.put(1, "Grizzly Bears"); t.put(2, "Grizzly Bears");
    t.cast("Divine Reckoning", 0);
    assert_eq!((t.n(0, "Craw Wurm"), t.n(0, "Grizzly Bears"), t.n(1, "Hill Giant"), t.n(1, "Grizzly Bears"), t.n(2, "Grizzly Bears")), (1, 0, 1, 0, 1));
    // one for all of them, whoever controls it
    let mut t = B::new();
    for l in ["Plains", "Swamp", "Forest"] { t.lands(0, l, 3) }
    t.put(0, "Hill Giant"); t.put(1, "Craw Wurm");
    t.cast("Duneblast", 0);
    assert_eq!((t.n(0, "Hill Giant"), t.n(1, "Craw Wurm")), (1, 0));
}
/// All creatures for a turn: untapped, with haste, and at the end back with who had them.
#[test]
fn control_for_a_turn() {
    let mut t = B::new();
    t.lands(0, "Mountain", 8);
    let (a, b) = (t.put(1, "Craw Wurm"), t.put(2, "Hill Giant"));
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].tapped = true;
    t.cast("Insurrection", 0);
    for id in [a, b] { assert!(t.at(id).ctrl == 0 && !t.at(id).tapped && t.at(id).kw & HASTE != 0 && t.0.can_attack(t.at(id))) }
    t.0.end_turn();
    assert_eq!((t.at(a).ctrl, t.at(b).ctrl), (1, 2));
}
/// (For as long as it remains on the battlefield.)
#[test]
fn control_while_it_is_there() {
    let mut t = B::new();
    let wurm = t.put(1, "Craw Wurm");
    let sower = t.enters(0, "Sower of Temptation");
    assert_eq!(t.at(wurm).ctrl, 0);
    t.kill(sower);
    t.0.state_based();
    assert_eq!(t.at(wurm).ctrl, 1);
}
/// Both are chosen together: the Equipment and the creature.
#[test]
fn an_equipment_is_attached() {
    let mut t = B::new();
    let squire = t.put(0, "Brass Squire");
    assert!(!t.0.legal(0, Action::Ability(squire, 0, 0)), "no Equipment");
    let axe = t.put(0, "Bonesplitter");
    t.act(squire, 0, 0);
    let on = t.at(axe).attached;
    assert!(on != 0 && t.at(on).ctrl == 0 && t.at(on).types & CREATURE != 0);
}
/// Cards are turned over until one fits: that one to hand, the others into the graveyard. A library without one is empty then.
#[test]
fn until_one_fits() {
    let mut t = B::new();
    t.lands(0, "Forest", 1);
    let druid = t.put(0, "Hermit Druid");
    t.top("Forest"); t.top("Craw Wurm"); t.top("Hill Giant");
    let n = t.0.pl[0].library.len();
    t.act(druid, 0, 0);
    assert_eq!((t.0.pl[0].library.len(), t.holds(0, "Forest"), t.lies(0, "Craw Wurm"), t.lies(0, "Hill Giant")), (n - 3, 1, 1, 1));
    let mut t = B::new();
    t.lands(0, "Forest", 1);
    let druid = t.put(0, "Hermit Druid");
    t.0.pl[0].library.clear();
    t.top("Craw Wurm");
    t.act(druid, 0, 0);
    assert_eq!((t.0.pl[0].library.len(), t.cards(), t.lies(0, "Craw Wurm")), (0, 0, 1));
}
/// Counters divided: as many as it says, all on creatures of its own.
#[test]
fn counters_are_divided() {
    let mut t = B::new();
    let bears = [t.put(0, "Grizzly Bears"), t.put(0, "Grizzly Bears")];
    let other = t.put(1, "Grizzly Bears");
    let hulk = t.enters(0, "Verdurous Gearhulk");
    assert_eq!(bears.iter().chain([&hulk]).map(|&id| t.at(id).counters).sum::<i32>(), 4);
    assert_eq!(t.at(other).counters, 0);
}
/// (One that hasn't been chosen): another one each time.
#[test]
fn modes_that_run_out() {
    let mut t = B::new();
    t.put(0, "Grizzly Bears");
    let id = t.put(0, "Gandalf the Grey");
    t.lands(0, "Forest", 4);
    for n in 1..=4 {
        t.cast("Giant Growth", 0);
        // (the last mode puts him on top of the library)
        if !t.there(id) { return }
        assert_eq!(t.at(id).taken.count_ones(), n);
    }
    panic!("he should have gone");
}
/// A Role on a creature that has one of the same player's: the older one goes.
#[test]
fn a_second_role() {
    let mut t = B::new();
    t.lands(0, "Mountain", 2);
    let bear = t.put(0, "Grizzly Bears");
    t.cast("Monstrous Rage", 0);
    t.cast("Monstrous Rage", 0);
    assert_eq!(t.0.bf.iter().filter(|m| m.attached == bear).count(), 1);
    t.0.end_turn();
    assert_eq!((t.pt(bear), t.at(bear).kw & TRAMPLE != 0), ((3, 3), true));
}
/// Back from the graveyard it is another object: what follows is about that one.
#[test]
fn back_and_attached() {
    let mut t = B::new();
    t.grave(0, "Sword of the Meek");
    t.lands(0, "Forest", 1);
    let elf = t.enters(0, "Llanowar Elves");
    let sword = t.0.bf.iter().find(|m| m.card == t.c("Sword of the Meek")).expect("it stays there").id;
    assert_eq!((t.at(sword).attached, t.pt(elf)), (elf, (2, 3)));
    let mut t = B::new();
    let id = t.put(0, "Bogardan Phoenix");
    t.kill(id);
    let id = t.0.bf.iter().find(|m| m.card == t.c("Bogardan Phoenix")).unwrap().id;
    assert_eq!(t.at(id).charge, 1);
    t.kill(id);
    assert_eq!((t.n(0, "Bogardan Phoenix"), t.0.pl[0].gone.len()), (0, 1));
}
#[test]
fn goaded_by_it() {
    let mut t = B::new();
    let wurm = t.put(1, "Craw Wurm");
    t.enters(0, "Vengeful Ancestor");
    assert_eq!(t.at(wurm).goaded, 1);
    let life = t.0.pl[1].life;
    let v = t.0.view(t.0.idx(wurm).unwrap());
    t.0.active = 1;
    t.0.emit(Ev::Attack, v, 2);
    t.0.settle();
    assert_eq!(t.0.pl[1].life, life - 1);
}
/// (You choose a noncreature, nonland card from it.)
#[test]
fn a_card_from_their_hand() {
    let mut t = B::new();
    t.lands(0, "Swamp", 2);
    for q in 1..4 { let (a, b, c) = (t.c("Craw Wurm"), t.c("Swamp"), t.c("Bonesplitter")); t.0.pl[q].hand.extend([a, b, c]); }
    t.cast("Duress", 0);
    let hit: Vec<usize> = (1..4).filter(|&q| t.0.pl[q].hand.len() == 2).collect();
    assert!(hit.len() == 1 && t.lies(hit[0], "Bonesplitter") == 1);
    // (nothing that fits: nothing happens)
    let mut t = B::new();
    t.lands(0, "Swamp", 1);
    for q in 1..4 { let a = t.c("Craw Wurm"); t.0.pl[q].hand.push(a); }
    t.cast("Duress", 0);
    assert!((1..4).all(|q| t.0.pl[q].hand.len() == 1));
}
/// It shuffles itself into the library as well.
#[test]
fn itself_and_the_graveyard() {
    let mut t = B::new();
    t.lands(0, "Island", 2);
    let elixir = t.put(0, "Elixir of Immortality");
    t.grave(0, "Forest"); t.grave(0, "Craw Wurm");
    let (n, life) = (t.0.pl[0].library.len(), t.0.pl[0].life);
    t.act(elixir, 0, 0);
    assert_eq!((t.0.pl[0].library.len(), t.0.pl[0].gy.len(), t.0.pl[0].life), (n + 3, 0, life + 5));
}
/// A counterspell among the modes: the others can be cast at any time.
#[test]
fn modes_beside_a_counterspell() {
    let mut t = B::new();
    t.lands(0, "Island", 4);
    let wurm = t.put(1, "Craw Wurm");
    t.cast("Cryptic Command", 1);
    assert!(t.cards() == 1 || !t.there(wurm) || t.at(wurm).tapped);
    let of = &t.0.def(t.c("Cryptic Command")).r;
    assert!(matches!(of.spell[0], Fx::Counter { .. }) && of.or_modes.len() == 1);
}
/// Evasion for a turn is used before the attack, not when nobody can block any more; and not where it brings nothing.
#[test]
fn it_flies_before_the_attack() {
    let mut t = B::new();
    t.lands(0, "Island", 6);
    let id = t.put(0, "Gearseeker Serpent");
    for q in 1..4 { t.put(q, "Darksteel Myr"); }
    t.0.main_phase();
    assert!(t.at(id).kw & UNBLOCKABLE != 0, "nobody there can block it then");
    let mut t = B::new();
    t.lands(0, "Island", 6);
    let id = t.put(0, "Gearseeker Serpent");
    let i = t.0.idx(id).unwrap();
    t.0.bf[i].tapped = true;
    for q in 1..4 { t.put(q, "Darksteel Myr"); }
    t.0.main_phase();
    assert!(t.at(id).kw & UNBLOCKABLE == 0);
}

// what a person is asked
/// The position is played, each question answered with the option that says `want` where there is one (once each, in this order), else as proposed.
fn person(want: &[&str], play: impl Fn(&mut B)) -> B {
    let (mut moves, mut left, mut seen): (Vec<Move>, Vec<&str>, Vec<String>) = (vec![], want.to_vec(), vec![]);
    for _ in 0..80 {
        let mut t = B::new();
        (t.0.log, t.0.snaps) = (Some(vec![]), Some(vec![]));
        t.0.human = Some(Box::new(Human::new(0, moves.clone())));
        play(&mut t);
        let Some(a) = t.0.human.as_ref().unwrap().ask.clone() else { assert!(left.is_empty(), "never offered: {left:?}, but {seen:?}"); return t };
        let mut m = a.hint();
        if let Ask::Pick { title, options, .. } = &a {
            let l: Vec<String> = options.iter().map(|o| format!("{} {} {}", o.card.map_or("", |c| t.0.def(c).name.as_str()), o.player.map_or(String::new(), |p| format!("player {p}")), o.text.as_deref().unwrap_or(""))).collect();
            seen.push(format!("{title} {l:?}"));
            if let Some((q, w)) = left.first().map(|x| x.split_once(':').unwrap()) {
                if title.contains(q) {
                    let k = l.iter().position(|x| x.contains(w)).unwrap_or_else(|| panic!("no {w}: {seen:?}"));
                    m = Move::Pick(vec![k]);
                    left.remove(0);
                }
            }
        }
        moves.push(m);
    }
    panic!("no end: {seen:?}")
}
#[test]
fn a_person_says_what_returns() {
    let t = person(&["battlefield:Grizzly Bears"], |t| {
        t.lands(0, "Swamp", 2);
        t.grave(0, "Grizzly Bears"); t.grave(0, "Craw Wurm");
        t.cast("Persist", 0);
    });
    assert_eq!((t.n(0, "Grizzly Bears"), t.n(0, "Craw Wurm")), (1, 0));
}
#[test]
fn a_person_says_what_is_kept() {
    let t = person(&["to keep:Grizzly Bears"], |t| {
        t.lands(0, "Plains", 4);
        t.put(0, "Grizzly Bears"); t.put(0, "Craw Wurm");
        t.cast("Divine Reckoning", 0);
    });
    assert_eq!((t.n(0, "Grizzly Bears"), t.n(0, "Craw Wurm")), (1, 0));
}
#[test]
fn a_person_divides() {
    let t = person(&["counter:Grizzly Bears", "counter:Grizzly Bears", "counter:Grizzly Bears", "counter:Hill Giant"], |t| {
        t.put(0, "Grizzly Bears"); t.put(0, "Hill Giant");
        t.enters(0, "Verdurous Gearhulk");
    });
    let of = |n: &str| t.0.bf.iter().find(|m| m.ctrl == 0 && m.card == t.c(n)).unwrap().counters;
    assert_eq!((of("Grizzly Bears"), of("Hill Giant"), of("Verdurous Gearhulk")), (3, 1, 0));
}
#[test]
fn a_person_attaches() {
    let t = person(&["ttach which:Hill Giant"], |t| {
        t.put(0, "Craw Wurm"); t.put(0, "Hill Giant"); t.put(0, "Bonesplitter");
        let s = t.put(0, "Brass Squire");
        t.act(s, 0, 0);
    });
    let on = t.0.bf.iter().find(|m| m.card == t.c("Bonesplitter")).unwrap().attached;
    assert_eq!(t.at(on).card, t.c("Hill Giant"));
}
#[test]
fn a_person_takes_it_or_leaves_it() {
    let t = person(&["ou may:No"], |t| {
        t.put(1, "Hill Giant");
        t.enters(0, "Fiend Hunter");
    });
    assert_eq!(t.n(1, "Hill Giant"), 1);
}
#[test]
fn a_person_searches() {
    let t = person(&["earch for:Craw Wurm", "earch for:Hill Giant", "earch for:Forest"], |t| {
        t.lands(0, "Island", 3);
        t.0.pl[0].library.clear();
        for n in ["Forest", "Craw Wurm", "Hill Giant", "Grizzly Bears", "Swamp", "Mind Stone"] { t.top(n); }
        t.cast("Intuition", 0);
    });
    assert_eq!((t.cards(), t.0.pl[0].library.len()), (1, 3));
    assert!(t.lies(0, "Grizzly Bears") + t.lies(0, "Swamp") + t.lies(0, "Mind Stone") == 0);
}
