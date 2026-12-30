//! Tests of src/late.rs and of what tools/forge_late.py writes, on cards as the converter writes them: `B` of blocks.rs sets up the table.
use super::blocks::B;
use crate::db::*;
use crate::game::*;

/// Player 0 attacks, nobody blocks, and in the declare blockers step casts this card for its sneak cost.
fn sneak(t: &mut B, a: u32, n: &str) {
    t.hand(n);
    let i = t.0.idx(a).unwrap();
    (t.0.phase, t.0.bf[i].attacking, t.0.bf[i].tapped, t.0.unblocked) = (Phase::Combat, Some(2), true, vec![a]);
    let k = t.0.pl[0].hand.len() - 1;
    let act = Action::Cast(From::Hand(k), SNEAK);
    assert!(t.0.legal(0, act));
    t.0.act(0, act);
}

impl B {
    /// The end step of player 0.
    fn my_end(&mut self) { self.0.active = 0; self.0.phase = Phase::Main2; self.0.end_turn() }
}

// ---- the tests
/// A creature cast for its sneak cost: the attacker is back in hand, and it attacks the same player, tapped and unblocked. Without an unblocked attacker it can't be.
#[test]
fn sneaks_in() {
    let mut t = B::new();
    t.lands(0, "Mountain", 3);
    let a = t.put(0, "Grizzly Bears");
    sneak(&mut t, a, "Raphael, the Nightwatcher");
    let m = t.0.bf.iter().find(|m| m.card == t.c("Raphael, the Nightwatcher")).unwrap();
    assert_eq!((m.attacking, m.tapped, t.0.unblocked.contains(&m.id), t.there(a), t.cards()), (Some(2), true, true, false, 1));
    assert!(m.kw & DOUBLE != 0);
    let mut t = B::new();
    t.lands(0, "Mountain", 3);
    t.put(0, "Grizzly Bears");
    t.hand("Raphael, the Nightwatcher");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), SNEAK)));
    // (cast the plain way it enters as any other)
    t.lands(0, "Mountain", 1);
    t.cast("Raphael, the Nightwatcher", 0);
    assert!(t.0.bf.iter().all(|m| m.attacking.is_none()));
}
/// Plotted now, cast for nothing on a later turn and not on this one.
#[test]
fn plotted() {
    let mut t = B::new();
    t.lands(0, "Forest", 4);
    t.hand("Railway Brawler");
    let a = t.0.pl[0].hand.len() - 1;
    let act = t.0.actions(0, false).into_iter().find(|x| matches!(x, Action::HandAbility(h, _) if *h == a)).expect("to plot it");
    t.0.act(0, act);
    assert_eq!((t.cards(), t.0.pl[0].exile.len()), (0, 1));
    assert!(!t.0.legal(0, Action::Cast(From::Exile(0), 0)));
    t.0.turn += 4;
    assert!(t.0.legal(0, Action::Cast(From::Exile(0), 0)), "for nothing: all lands are tapped");
    t.0.act(0, Action::Cast(From::Exile(0), 0));
    let b = t.enters(0, "Grizzly Bears");
    assert_eq!((t.n(0, "Railway Brawler"), t.pt(b)), (1, (4, 4)));
}
/// Entwined: both, in order; else one of them.
#[test]
fn entwined() {
    for x in [0, 1] {
        let mut t = B::new();
        t.lands(0, "Mountain", 7);
        t.cast("Goblin War Party", x);
        let g = t.tokens(0, "Goblin");
        if x == 1 { assert_eq!(g, 3); assert!(t.0.bf.iter().filter(|m| m.types & CREATURE != 0).all(|m| m.p == 2 && m.kw & HASTE != 0)) }
        else { assert!(g == 3 && t.0.bf.iter().all(|m| m.kw & HASTE == 0) || g == 0) }
    }
    // both halves need their target
    let mut t = B::new();
    t.lands(0, "Island", 6);
    t.put(0, "Grizzly Bears");
    t.hand("Mirage Mockery");
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)) && !t.0.legal(0, Action::Cast(From::Hand(0), 1)));
}
/// The counter goes on somebody else, who has the abilities for the turn, or on itself.
#[test]
fn backs_somebody_up() {
    let mut t = B::new();
    let b = t.put(0, "Craw Wurm");
    let s = t.enters(0, "Conclave Sledge-Captain");
    let on = |t: &B, id: u32| t.at(id).counters;
    assert_eq!(on(&t, b) + on(&t, s), 3, "three times");
    let mut t = B::new();
    let s = t.enters(0, "Emergent Woodwurm");
    assert_eq!((t.pt(s), t.at(s).gifts().len()), ((7, 7), 0), "nobody else is there: no second ability");
}
/// One of its own: as many Warriors as creature cards in the graveyard, gone at the end step.
#[test]
fn mobilized() {
    let mut t = B::new();
    let a = t.put(0, "Avenger of the Fallen");
    for _ in 0..3 { t.grave(0, "Grizzly Bears") }
    let life = t.0.pl[1].life;
    t.hit(&[(a, 1)]);
    assert_eq!(life - t.0.pl[1].life, 5);
    assert_eq!(t.tokens(0, "Warrior"), 3);
    t.0.end_turn();
    assert_eq!(t.tokens(0, "Warrior"), 0);
}
/// Enchanted, it is an Aura and no creature; when the creature dies it is one again.
#[test]
fn bestowed() {
    let mut t = B::new();
    t.lands(0, "Plains", 4);
    let b = t.put(0, "Craw Wurm");
    t.cast("Eidolon of Countless Battles", 1);
    let e = t.0.bf.last().unwrap().id;
    // one creature and one Aura: itself
    assert_eq!((t.at(e).attached, t.at(e).types & CREATURE, t.pt(b)), (b, 0, (8, 6)));
    t.kill(b);
    assert_eq!((t.at(e).attached, t.pt(e)), (0, (1, 1)));
}
/// Cast as a prototype it is small; and it isn't for its other cost.
#[test]
fn prototype_size() {
    for (x, pt) in [(1, (1, 3)), (0, (3, 6))] {
        let mut t = B::new();
        t.lands(0, "Forest", 6);
        t.cast("Cradle Clearcutter", x);
        let m = t.0.bf.last().unwrap();
        assert_eq!((m.p, m.t), pt);
    }
}
/// Megamorph: face up with a counter, and what triggers on that.
#[test]
fn turned_up_with_a_counter() {
    let mut t = B::new();
    t.lands(0, "Forest", 5);
    t.grave(0, "Craw Wurm");
    t.cast("Den Protector", 1);
    let d = t.0.bf.last().unwrap().id;
    assert_eq!(t.pt(d), (2, 2));
    t.act(d, 0, 0);
    assert_eq!((t.pt(d), t.cards()), ((3, 2), 1));
}
/// The Omen, after which the card is in the library again; and only as it is, there is no X to choose.
#[test]
fn an_omen() {
    let mut t = B::new();
    t.lands(0, "Forest", 1);
    t.hand("Sagu Wildling");
    let n = t.0.pl[0].library.len();
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), OMEN + 2)));
    t.0.act(0, Action::Cast(From::Hand(0), OMEN + 1));
    let c = t.c("Sagu Wildling");
    assert!(t.0.pl[0].library.contains(&c) && t.0.pl[0].gy.is_empty());
    assert_eq!((t.0.pl[0].library.len(), t.cards()), (n, 1), "a land for the card");
    // one with a target needs it
    let mut t = B::new();
    t.lands(0, "Forest", 3);
    t.hand("Whirlwing Stormbrood");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), OMEN + 1)));
    t.put(0, "Grizzly Bears");
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), OMEN + 1)));
}
/// Paid twice: three artifacts.
#[test]
fn replicated() {
    let mut t = B::new();
    t.lands(0, "Mountain", 3);
    for _ in 0..4 { t.put(1, "Sol Ring"); }
    t.cast("Shattering Spree", 2);
    assert_eq!(t.n(1, "Sol Ring"), 1);
}
/// A creature with enough power is sacrificed, and there is a copy; a small one won't do.
#[test]
fn casualty_two() {
    let mut t = B::new();
    t.lands(0, "Island", 6);
    t.put(0, "Llanowar Elves");
    t.hand("Cut Your Losses");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    let b = t.put(0, "Grizzly Bears");
    t.0.log = Some(vec![]);
    t.cast("Cut Your Losses", 1);
    assert!(!t.there(b));
    assert_eq!(t.0.log.as_ref().unwrap().iter().filter(|l| l.contains("target: ")).count(), 2, "half of a library twice");
}
/// A spell for less than its power and toughness does nothing, one for more is a counter.
#[test]
fn increments() {
    let mut t = B::new();
    t.lands(0, "Forest", 7);
    let p = t.put(0, "Topiary Lecturer");
    t.cast("Llanowar Elves", 0);
    assert_eq!(t.at(p).counters, 0);
    t.cast("Grizzly Bears", 0);
    assert_eq!(t.at(p).counters, 1);
}
/// Riot of its own, once with it and once more with somebody else's.
#[test]
fn riots() {
    let mut t = B::new();
    let a = t.enters(0, "Zhur-Taa Goblin");
    assert!(t.at(a).counters == 1 || t.at(a).kw & HASTE != 0);
    t.put(0, "Rhythm of the Wild");
    let b = t.enters(0, "Zhur-Taa Goblin");
    assert_eq!(t.at(b).counters + (t.at(b).kw & HASTE != 0) as i32, 2);
}
/// Only a creature of the kind wears it for less; nobody else for nothing where there is no other way.
#[test]
fn equips_a_kind() {
    let mut t = B::new();
    t.lands(0, "Swamp", 1);
    let (h, b) = (t.put(0, "Pirate Hat"), t.put(0, "Grizzly Bears"));
    assert!(!t.0.legal(0, Action::Equip(h, b)));
    let p = t.put(0, "Daring Saboteur");
    assert!(t.0.legal(0, Action::Equip(h, p)));
}

// ---- what happens to something (part 2)
/// It becomes a target: valiant only once a turn and only for its own player's; before the spell does anything.
#[test]
fn becomes_a_target() {
    let mut t = B::new();
    t.lands(0, "Forest", 5);
    let h = t.put(0, "Heartfire Hero");
    t.cast("Giant Growth", 0);
    assert_eq!((t.at(h).counters, t.pt(h)), (1, (5, 5)));
    t.cast("Giant Growth", 0);
    assert_eq!((t.at(h).counters, t.pt(h)), (1, (8, 8)));
    assert!(t.0.aims_at(t.0.idx(h).unwrap(), 1));
    assert_eq!(t.at(h).counters, 1, "somebody else's");
    // an illusion is gone, whoever aims at it, and an Equipment does as well
    for by in [0, 1] {
        let mut t = B::new();
        let d = t.put(0, "Phantasmal Dragon");
        assert!(!t.0.aims_at(t.0.idx(d).unwrap(), by));
        assert!(!t.there(d));
    }
    let mut t = B::new();
    t.lands(0, "Forest", 1);
    let (d, e) = (t.put(0, "Phantasmal Dragon"), t.put(0, "Bonesplitter"));
    t.0.act(0, Action::Equip(e, d));
    assert_eq!((t.there(d), t.at(e).attached), (false, 0));
    // the creature is destroyed before it would grow; what isn't aimed at anything leaves it alone
    let mut t = B::new();
    t.lands(0, "Forest", 1);
    t.put(1, "Horobi, Death's Wail");
    let b = t.put(0, "Grizzly Bears");
    t.0.refresh();
    let i = t.0.idx(b).unwrap();
    assert!(!t.0.aims_at(i, 0) && !t.there(b));
}
/// The creature changes sides before the damage is dealt, and stays for as long as the wizard does.
#[test]
fn breaks_a_will() {
    let mut t = B::new();
    let w = t.put(0, "Willbreaker");
    let c = t.put(1, "Craw Wurm");
    assert!(t.0.aims_at(t.0.idx(c).unwrap(), 0));
    assert_eq!(t.at(c).ctrl, 0);
    // (a creature of one's own isn't an opponent's)
    let own = t.put(0, "Grizzly Bears");
    assert!(t.0.aims_at(t.0.idx(own).unwrap(), 0));
    assert_eq!(t.at(own).ctrl, 0);
    t.kill(w);
    assert_eq!(t.at(c).ctrl, 1);
}
/// What the enchanted creature has is about the creature, not about the Aura.
#[test]
fn what_an_aura_gives_is_about_its_creature() {
    let mut t = B::new();
    t.lands(0, "Island", 5);
    let b = t.put(0, "Craw Wurm");
    t.cast("Crystalline Nautilus", 1);
    let n = t.0.bf.last().unwrap().id;
    assert_eq!((t.at(n).attached, t.pt(b)), (b, (10, 8)));
    assert!(!t.0.aims_at(t.0.idx(b).unwrap(), 1));
    assert!(!t.there(b) && t.there(n));
}
#[test]
fn cycled_explored_scried() {
    let mut t = B::new();
    t.lands(0, "Mountain", 4);
    t.put(0, "Drannith Stinger");
    let life = t.0.pl[2].life;
    t.hand("Drannith Healer");
    t.0.act(0, Action::Cycle(0));
    assert_eq!((life - t.0.pl[2].life, t.cards()), (1, 1));
    let mut t = B::new();
    let w = t.put(0, "Wildgrowth Walker");
    let life = t.0.pl[0].life;
    t.top("Forest");
    t.enters(0, "Merfolk Branchwalker");
    assert_eq!((t.at(w).counters, t.0.pl[0].life - life, t.cards()), (1, 3, 1));
    // a land and something else are told apart
    for (top, n) in [("Forest", 0), ("Craw Wurm", 1)] {
        let mut t = B::new();
        let w = t.put(0, "Nicanzil, Current Conductor");
        t.top(top);
        t.enters(0, "Merfolk Branchwalker");
        assert_eq!(t.at(w).counters, n, "{top}");
        if n == 0 { assert_eq!(t.n(0, "Forest"), 1, "put onto the battlefield") }
    }
    let mut t = B::new();
    t.lands(0, "Island", 3); t.lands(0, "Swamp", 1);
    let (a, s) = (t.put(0, "Flamespeaker Adept"), t.put(0, "Dimir Spybug"));
    t.cast("Opt", 0);
    assert_eq!((t.pt(a), t.at(s).counters), ((4, 3), 0));
    t.cast("Notion Rain", 0);
    assert_eq!((t.pt(a), t.at(s).counters), ((4, 3), 1), "surveil is no scry");
    // somebody else's
    let was = t.at(s).counters;
    t.0.does_for(1, &Fx::Surveil { n: 2 });
    assert_eq!(t.at(s).counters, was);
}
/// Monstrous once; the copy isn't.
#[test]
fn turns_monstrous() {
    let mut t = B::new();
    t.lands(0, "Forest", 14);
    let s = t.put(0, "Splitting Slime");
    t.act(s, 0, 0);
    assert_eq!((t.at(s).counters, t.n(0, "Splitting Slime")), (3, 2));
    let c = t.0.bf.iter().find(|m| m.id != s && m.card == t.at(s).card).unwrap().id;
    assert_eq!(t.at(c).counters, 0);
    t.act(s, 0, 0);
    assert_eq!((t.at(s).counters, t.n(0, "Splitting Slime")), (3, 2));
}
/// The other face does something as it is turned up; what enters with it showing doesn't.
#[test]
fn transforms_into_it() {
    let mut t = B::new();
    t.lands(0, "Island", 8);
    let (b, i) = (t.put(1, "Craw Wurm"), t.put(0, "Thing in the Ice"));
    for k in 0..4 { assert_eq!(t.n(0, "Thing in the Ice"), 1, "{k}"); t.cast("Opt", 0) }
    assert_eq!((t.there(b), t.there(i), t.pt(i)), (false, true, (7, 8)));
}
#[test]
fn turned_face_up() {
    let mut t = B::new();
    t.lands(0, "Island", 7);
    t.put(0, "Secret Plans");
    t.cast("Aphetto Runecaster", 0);
    t.cast("Unblinking Bleb", 1);
    let m = t.0.bf.last().unwrap().id;
    assert_eq!(t.pt(m), (2, 3), "face down, with the Plans");
    t.lands(0, "Island", 3);
    let n = t.cards();
    let k = t.0.actions(0, false).into_iter().find(|a| matches!(a, Action::Ability(id, ..) if *id == m)).expect("to turn it up");
    t.0.act(0, k);
    assert_eq!((t.pt(m), t.cards()), ((1, 3), n + 2));
}
/// It leaves, but not into a graveyard; one that dies is another matter.
#[test]
fn gone_without_dying() {
    let mut t = B::new();
    let s = t.put(0, "Three Tree Scribe");
    let (a, b) = (t.put(0, "Grizzly Bears"), t.put(0, "Grizzly Bears"));
    t.kill(a);
    assert_eq!(t.at(s).counters, 0);
    let i = t.0.idx(b).unwrap();
    t.0.leave(i, How::Bounce); t.0.settle();
    assert_eq!(t.at(s).counters, 1);
    // a token too; and what goes to exile comes back to whoever has the god
    for how in [How::Exile, How::Destroy] {
        let mut t = B::new();
        t.put(0, "Athreos, Shroud-Veiled");
        let c = t.put(1, "Craw Wurm");
        t.my_end();
        assert_eq!(t.at(c).marks.len(), 1);
        let i = t.0.idx(c).unwrap();
        t.0.leave(i, how); t.0.settle();
        assert_eq!((t.n(0, "Craw Wurm"), t.n(1, "Craw Wurm")), (1, 0));
    }
}
/// Attacks and isn't blocked: once for each such creature. Blocks or becomes blocked: once for each creature.
#[test]
fn blocked_or_not() {
    let mut t = B::new();
    let e = t.put(0, "Eternal of Harsh Truths");
    t.hit(&[(e, 1)]);
    assert_eq!(t.cards(), 1);
    let mut t = B::new();
    let e = t.put(0, "Eternal of Harsh Truths");
    for _ in 0..2 { t.put(1, "Hill Giant"); }
    let life = t.0.pl[1].life;
    t.0.pl[1].life = 1;
    let _ = life;
    t.hit(&[(e, 1)]);
    assert_eq!(t.cards(), 0, "it has to be blocked");
}
/// Tapped by an effect of one's own, or for whatever reason but the attack.
#[test]
fn becomes_tapped() {
    let mut t = B::new();
    t.put(0, "Verity Circle");
    let b = t.put(1, "Grizzly Bears");
    let i = t.0.idx(b).unwrap();
    t.0.bf[i].tapped = true; t.0.settle();
    assert_eq!(t.cards(), 1);
    t.0.settle();
    assert_eq!(t.cards(), 1);
    let mut t = B::new();
    t.put(0, "Verity Circle");
    let b = t.put(1, "Craw Wurm");
    t.0.active = 1;
    t.hit(&[(b, 0)]);
    assert_eq!(t.cards(), 0, "declared as an attacker");
    // Sharae: what enters taps one, once a turn; an untapped creature that taps itself doesn't count
    let mut t = B::new();
    let b = t.put(1, "Grizzly Bears");
    t.enters(0, "Sharae of Numbing Depths");
    assert_eq!((t.at(b).tapped, t.cards()), (true, 1));
    let c = t.put(1, "Hill Giant");
    let i = t.0.idx(c).unwrap();
    t.0.turn += 1;
    for m in &mut t.0.bf { m.used = 0 }
    t.0.bf[i].tapped = true; t.0.settle();
    assert_eq!(t.cards(), 1);
}
/// From the graveyard, and not from the hand.
#[test]
fn from_a_graveyard() {
    let mut t = B::new();
    t.lands(0, "Swamp", 7);
    t.cast("Triarch Praetorian", 0);
    assert_eq!(t.cards(), 0);
    let mut t = B::new();
    t.lands(0, "Swamp", 5);
    t.put(0, "River Kelpie");
    t.grave(0, "Triarch Praetorian");
    let c = t.c("Triarch Praetorian");
    let k = t.0.actions(0, false).into_iter().find(|a| matches!(a, Action::GyAbility(j, _) if t.0.pl[0].gy[*j] == c)).expect("unearth");
    t.0.act(0, k);
    assert_eq!(t.cards(), 3, "two of its own, one for the Kelpie");
}
/// One trigger for all that a mill brings, once a turn; permanents only for "descended".
#[test]
fn put_into_the_graveyard() {
    let mut t = B::new();
    t.put(0, "Crawling Sensation"); t.put(0, "Turntimber Sower");
    for _ in 0..2 { t.top("Forest") }
    t.0.mill_now(0, 2);
    assert_eq!((t.tokens(0, "Insect"), t.tokens(0, "Plant")), (1, 1));
    t.top("Forest"); t.0.mill_now(0, 1);
    assert_eq!((t.tokens(0, "Insect"), t.tokens(0, "Plant")), (1, 2));
    for (card, n) in [("Forest", 1), ("Opt", 0)] {
        let mut t = B::new();
        t.put(0, "Enterprising Scallywag");
        t.top(card); t.0.mill_now(0, 1);
        t.my_end();
        assert_eq!(t.n(0, "Treasure"), n, "{card}");
    }
}
/// The upkeep of whoever has the creature.
#[test]
fn the_upkeep_of_its_controller() {
    let mut t = B::new();
    t.lands(0, "Swamp", 3);
    let b = t.put(2, "Craw Wurm");
    t.put(1, "Grizzly Bears");
    t.0.pl[1].life = 38;
    t.cast("Stab Wound", 0);
    let on = t.0.bf.last().unwrap().attached;
    let q = t.at(on).ctrl;
    assert_ne!(q, 0);
    let life: Vec<i32> = t.0.pl.iter().map(|p| p.life).collect();
    let _ = b;
    for p in 1..4 { t.0.active = p; t.0.begin_turn(); }
    for p in 0..4 { assert_eq!(life[p] - t.0.pl[p].life, if p == q as usize { 2 } else { 0 }, "{p}") }
}
/// The tenth counter, once: not the eleventh, and two at a time may step over it.
#[test]
fn the_tenth_counter() {
    let mut t = B::new();
    let s = t.put(0, "Shang-Chi and the Ten Rings");
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].counters = 8;
    let i = t.0.idx(s).unwrap();
    t.0.add_counters(i, 3); t.0.settle();
    assert_eq!((t.cards(), t.at(s).counters), (5, 16));
    let i = t.0.idx(s).unwrap();
    t.0.add_counters(i, 1); t.0.settle();
    assert_eq!(t.cards(), 5);
}
/// An Aura that ruins a land goes onto somebody else's.
#[test]
fn ruins_no_land_of_its_own() {
    let mut t = B::new();
    t.lands(0, "Swamp", 2);
    let l = t.put(1, "Mountain");
    t.cast("Blight", 0);
    assert_eq!(t.0.bf.last().unwrap().attached, l);
    let i = t.0.idx(l).unwrap();
    t.0.bf[i].tapped = true; t.0.settle();
    assert!(!t.there(l));
}
/// Each card alone at a table: what it needs is switched on by itself.
#[test]
fn alone_they_work() {
    let t = B::new();
    let db = t.0.db;
    for n in ["Clamor Shaman", "Tempest Technique", "Dismiss into Dream", "Frenzy Sliver"] {
        let c = &db.cards[db.index[n] as usize];
        let any = Any::of(c);
        match n { "Clamor Shaman" => assert!(any.watches), "Tempest Technique" => assert!(any.past && any.named), _ => assert!(any.loans, "{n}") }
    }
}
/// A person decides whether to pay for it.
#[test]
fn a_person_pays_for_the_card() {
    for (say, n) in [(format!("ay:{}es", 'Y'), 1), (format!("ay:{}o", 'N'), 0)] {
        let t = super::moves::person(&[say.as_str()], |t| {
            t.lands(0, "Island", 2);
            let p = t.put(0, "Proft, Consulting Detective");
            t.0.does_for(0, &Fx::Surveil { n: 1 });
            let _ = p;
        });
        assert_eq!(t.cards(), n, "{say}");
    }
}

// ---- old keywords, and keywords that others get (part 3)
/// A colour, a card type or everything that a creature has protection from can't aim at it; what others say about it counts as well.
#[test]
fn protection_against_an_aim() {
    let sources = |t: &B, id: u32, by: u8| ["black", "white", "none"].map(|c| t.0.targetable_as(t.0.idx(id).unwrap(), by, Some((match c { "black" => 4, "white" => 1, _ => 0 }, INSTANT))));
    let mut t = B::new();
    let (k, p) = (t.put(0, "White Knight"), t.put(0, "Progenitus"));
    assert_eq!(sources(&t, k, 1), [false, true, true]);
    assert_eq!(sources(&t, k, 0), [false, true, true], "its own player's as well");
    assert_eq!(sources(&t, p, 1), [false; 3]);
    let b = t.put(0, "Grizzly Bears");
    assert_eq!(sources(&t, b, 1), [true; 3]);
    let g = t.put(1, "Absolute Grace");
    assert_eq!(sources(&t, b, 1), [false, true, true]);
    t.kill(g);
    assert_eq!(sources(&t, b, 1), [true; 3]);
    // hexproof from a colour is about opponents
    let h = t.put(0, "Knight of Grace");
    assert_eq!((sources(&t, h, 1), sources(&t, h, 0)), ([false, true, true], [true; 3]));
    // blocks and damage: creatures can't block what has protection from them
    let (r, c) = (t.put(1, "Typhoid Rats"), t.put(0, "Hungry Lynx"));
    assert!(!t.blocks(r, c) && t.blocks(r, b));
}
/// Ward for others, while the card says so.
#[test]
fn ward_for_others() {
    let mut t = B::new();
    let (k, l) = (t.put(0, "K-9, Mark I"), t.put(0, "Anzrag, the Quake-Mole"));
    let b = t.put(0, "Grizzly Bears");
    let w = |t: &B, id: u32| t.0.ward_of(t.0.idx(id).unwrap()).map_or(0, |c| c.mv());
    assert_eq!((w(&t, l), w(&t, b), w(&t, k)), (1, 0, 0));
    let i = t.0.idx(k).unwrap();
    t.0.bf[i].tapped = true;
    assert_eq!(w(&t, l), 0);
}
/// Persist and undying for the turn: back once, with the counter; not a second time; and only for this turn.
#[test]
fn comes_back_this_turn() {
    let mut t = B::new();
    t.lands(0, "Swamp", 2);
    let b = t.put(0, "Grizzly Bears");
    t.cast("Undying Evil", 0);
    t.kill(b);
    let b = t.0.bf.iter().find(|m| m.card == t.c("Grizzly Bears")).expect("back").id;
    assert_eq!(t.at(b).counters, 1);
    t.kill(b);
    assert_eq!(t.n(0, "Grizzly Bears"), 0);
    let mut t = B::new();
    let (c, b) = (t.put(0, "Cauldron of Souls"), t.put(0, "Grizzly Bears"));
    t.act(c, 0, 0);
    t.my_end();
    t.kill(b);
    assert_eq!(t.n(0, "Grizzly Bears"), 0, "the turn is over");
    let mut t = B::new();
    let (c, b) = (t.put(0, "Cauldron of Souls"), t.put(0, "Grizzly Bears"));
    t.act(c, 0, 0);
    t.kill(b);
    assert_eq!(t.0.bf.iter().find(|m| m.card == t.c("Grizzly Bears")).map(|m| m.counters), Some(-1));
}
/// The spell is encoded, exiled, and cast again for nothing whenever the creature hits; without a creature it goes to the graveyard.
#[test]
fn encoded_on_a_creature() {
    let mut t = B::new();
    t.lands(0, "Island", 4);
    let b = t.put(0, "Wind Drake");
    t.cast("Last Thoughts", 0);
    assert_eq!((t.cards(), t.0.pl[0].gone.len(), t.0.pl[0].gy.len()), (1, 1, 0));
    t.hit(&[(b, 1)]);
    assert_eq!(t.cards(), 2);
    let mut t = B::new();
    t.lands(0, "Island", 4);
    t.cast("Last Thoughts", 0);
    assert_eq!((t.cards(), t.0.pl[0].gone.len(), t.0.pl[0].gy.len()), (1, 0, 1));
}
/// One of the additional costs, never two.
#[test]
fn tiers_of_a_spell() {
    let mut t = B::new();
    t.lands(0, "Mountain", 4);
    let (a, b) = (t.put(1, "Craw Wurm"), t.put(2, "Hill Giant"));
    t.hand("Fire Magic");
    let ok = |t: &B, x: i32| t.0.legal(0, Action::Cast(From::Hand(0), x));
    assert_eq!([1, 2, 3, 4].map(|x| ok(&t, x)), [true, true, false, false], "{{5}} more is too much, and two of them aren't allowed");
    t.0.act(0, Action::Cast(From::Hand(0), 2));
    assert_eq!((t.at(a).dmg, t.at(b).dmg), (2, 2));
}
/// Once: the second hit brings no more counters. What it counts is asked by nobody else.
#[test]
fn becomes_renowned() {
    let mut t = B::new();
    let c = t.put(0, "Outland Colossus");
    t.hit(&[(c, 1)]);
    assert_eq!(t.at(c).counters, 6);
    t.0.turn += 4;
    let i = t.0.idx(c).unwrap();
    t.0.bf[i].tapped = false;
    t.hit(&[(c, 2)]);
    assert_eq!(t.at(c).counters, 6);
}
/// The counter that comes with it, more with a doubler, and no blocks; after damage to an opponent only.
#[test]
fn enters_with_more() {
    for hurt in [false, true] {
        let mut t = B::new();
        t.0.pl[2].dmg_turn = hurt as i32;
        let c = t.enters(0, "Stormblood Berserker");
        assert_eq!(t.at(c).counters, 2 * hurt as i32);
    }
    let mut t = B::new();
    let c = t.enters(0, "Rakdos Cackler");
    let a = t.put(1, "Grizzly Bears");
    assert_eq!((t.at(c).counters, t.blocks(c, a)), (1, false));
    let d = t.put(0, "Rakdos Cackler");
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].counters = 0;
    t.0.refresh();
    assert!(t.blocks(d, a));
}
/// A switch: power for toughness, and back with a second one.
#[test]
fn switched() {
    let mut t = B::new();
    t.lands(0, "Mountain", 2);
    let m = t.put(0, "Flatman");
    t.lands(0, "Forest", 6);
    t.act(m, 0, 0);
    assert_eq!(t.pt(m), (10, 1));
    t.act(m, 0, 0);
    assert_eq!(t.pt(m), (1, 10));
}
/// The bigger the card in the graveyard; exiled for it.
#[test]
fn scavenged() {
    let mut t = B::new();
    t.lands(0, "Forest", 6);
    let b = t.put(0, "Grizzly Bears");
    t.grave(0, "Deadbridge Goliath");
    let k = t.0.actions(0, false).into_iter().find(|a| matches!(a, Action::GyAbility(..))).expect("to scavenge");
    t.0.act(0, k);
    assert_eq!((t.at(b).counters, t.0.pl[0].gy.len()), (5, 0));
}
/// A Spirit of less mana value comes back to hand.
#[test]
fn soulshifted() {
    let lies = |t: &B, n: &str| t.0.pl[0].gy.iter().filter(|&&k| k == t.c(n)).count();
    let mut t = B::new();
    let k = t.put(0, "Thief of Hope");
    t.grave(0, "Elder Pine of Jukai"); t.grave(0, "Kami of Lunacy");
    t.kill(k);
    assert_eq!((t.cards(), lies(&t, "Elder Pine of Jukai"), lies(&t, "Kami of Lunacy")), (0, 1, 1), "three and six are too much for soulshift 2");
    t.grave(0, "Promised Kannushi");
    let k = t.put(0, "Kami of Lunacy");
    t.kill(k);
    assert_eq!(t.cards(), 1);
}
/// Flanking weakens who blocks, but not another one with flanking.
#[test]
fn flanked() {
    let mut t = B::new();
    let k = t.put(0, "Benalish Cavalry");
    let (a, b) = (t.put(1, "Grizzly Bears"), t.put(1, "Mtenda Herder"));
    for (id, pt) in [(a, (1, 1)), (b, (1, 1))] {
        t.0.does_with(&Fx::Flank, k, id as i32);
        assert_eq!(t.pt(id), pt);
    }
}
/// Must be blocked: somebody does, even if it is no good for it.
#[test]
fn must_be_blocked() {
    let mut t = B::new();
    t.lands(0, "Forest", 1);
    let b = t.put(0, "Craw Wurm");
    let d = t.put(1, "Grizzly Bears");
    t.cast("Irresistible Prey", 0);
    let life = t.0.pl[1].life;
    t.hit(&[(b, 1)]);
    assert_eq!((t.0.pl[1].life, t.there(d)), (life, false));
}
