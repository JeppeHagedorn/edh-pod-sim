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
/// The attacker must be blocked by everybody who can.
fn lured(t: &mut B, id: u32) { let i = t.0.idx(id).unwrap(); t.0.bf[i].ckw |= LURE; t.0.refresh() }
/// Void: a nonland permanent that left this turn, or a spell cast for its warp cost; a land that left isn't one.
#[test]
fn void_looks_back() {
    let robots = |f: &dyn Fn(&mut B)| { let mut t = B::new(); t.put(0, "Elegy Acolyte"); f(&mut t); t.my_end(); t.tokens(0, "Robot") };
    assert_eq!(robots(&|_| {}), 0);
    assert_eq!(robots(&|t| { let l = t.put(1, "Forest"); t.sac(l) }), 0);
    assert_eq!(robots(&|t| { let b = t.put(2, "Grizzly Bears"); t.kill(b) }), 1);
    assert_eq!(robots(&|t| t.0.warp_now()), 1);
}
/// Only what came from the battlefield this turn; a token of that name doesn't make the card in the graveyard one of these.
#[test]
fn put_there_this_turn() {
    let mut t = B::new();
    t.lands(0, "Plains", 4);
    t.grave(0, "Craw Wurm");
    let (a, b) = (t.put(0, "Grizzly Bears"), t.put(0, "Hill Giant"));
    t.kill(a);
    t.kill(b);
    t.cast("Continue?", 0);
    assert_eq!((t.n(0, "Grizzly Bears"), t.n(0, "Hill Giant"), t.n(0, "Craw Wurm")), (1, 1, 0));
}
/// A creature that it has hurt this turn dies: also later in the turn, also by something else; not one that somebody else hurt; and what a Sliver gives counts for each Sliver by itself.
#[test]
fn what_it_wounded_dies() {
    let mut t = B::new();
    let (o, a, b) = (t.put(0, "Predator Ooze"), t.put(1, "Craw Wurm"), t.put(1, "Hill Giant"));
    lured(&mut t, o);
    let i = t.0.idx(b).unwrap();
    t.0.bf[i].tapped = true;
    t.hit(&[(o, 1)]);
    let n = t.at(o).counters;
    assert_eq!((n, t.at(a).dmg > 0), (1, true));
    t.kill(b);
    assert_eq!(t.at(o).counters, 1);
    t.kill(a);
    assert_eq!(t.at(o).counters, 2);
    let mut t = B::new();
    t.put(0, "Vampiric Sliver");
    let (s, z, a) = (t.put(0, "Metallic Sliver"), t.put(0, "Metallic Sliver"), t.put(1, "Craw Wurm"));
    lured(&mut t, s);
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].counters = 9;
    t.0.refresh();
    t.hit(&[(s, 1), (z, 2)]);
    assert!(!t.there(a));
    assert_eq!((t.at(s).counters, t.at(z).counters), (10, 0));
}
/// Who blocks it: each of them counts, and only for this combat.
#[test]
fn for_each_blocker() {
    let mut t = B::new();
    t.put(0, "General Marhault Elsdragon");
    let a = t.put(0, "Craw Wurm");
    let v: Vec<u32> = (0..2).map(|_| t.put(1, "Hill Giant")).collect();
    lured(&mut t, a);
    t.hit(&[(a, 1)]);
    assert_eq!((t.pt(a), v.iter().filter(|&&x| t.there(x)).count()), ((12, 10), 0));
    // dying in that combat it takes them along
    let mut t = B::new();
    let a = t.put(0, "Abu Ja'far");
    let v: Vec<u32> = (0..2).map(|_| t.put(1, "Hill Giant")).collect();
    let w = t.put(2, "Hill Giant");
    lured(&mut t, a);
    t.hit(&[(a, 1)]);
    assert_eq!((t.there(a), v.iter().filter(|&&x| t.there(x)).count(), t.there(w)), (false, 0, true));
    let mut t = B::new();
    let a = t.put(0, "Abu Ja'far");
    let g = t.put(1, "Hill Giant");
    t.kill(a);
    assert!(t.there(g), "nobody blocks it now");
}
/// Unblocked ones only, through the damage; the shot at a blocker is there in combat alone.
#[test]
fn unblocked_and_blocked() {
    let mut t = B::new();
    let (n, m) = (t.put(0, "Throatseeker"), t.put(0, "Throatseeker"));
    t.put(1, "Craw Wurm");
    lured(&mut t, m);
    let life = t.0.pl[0].life;
    t.hit(&[(n, 1), (m, 1)]);
    assert_eq!(t.0.pl[0].life, life + 3);
    let mut t = B::new();
    t.lands(0, "Swamp", 2);
    let (k, w) = (t.put(0, "Knight of Dusk"), t.put(1, "Craw Wurm"));
    assert!(!t.0.legal(0, Action::Ability(k, 0, 0)));
    lured(&mut t, k);
    t.hit(&[(k, 1)]);
    assert_eq!((t.there(w), t.there(k)), (false, true), "the pilot uses it");
}
/// It shares a type with each creature that has one of its types, a changeling with all; the one that gives the ability isn't asked.
#[test]
fn of_its_own_kind() {
    let mut t = B::new();
    let (c, g, h) = (t.put(0, "Ghalta, Primal Hunger"), t.put(0, "Imperious Perfect"), t.put(0, "Grizzly Bears"));
    let e = t.put(0, "Llanowar Elves");
    t.put(0, "Mana Echoes");
    t.enters(0, "Llanowar Elves");
    // (Perfect, Elves and the one that has entered)
    assert_eq!(t.0.pl[0].pool.iter().sum::<i32>(), 3);
    let _ = (c, g, h, e);
}
/// It was attacking when it died: no card.
#[test]
fn as_it_was() {
    let mut t = B::new();
    t.lands(0, "Plains", 4);
    let a = t.put(1, "Craw Wurm");
    let n = t.cards();
    t.cast("Prophesied End", 0);
    assert_eq!((t.there(a), t.0.pl[1].hand.len(), t.cards()), (false, 1, n));
    let mut t = B::new();
    t.lands(0, "Plains", 4);
    let a = t.put(1, "Craw Wurm");
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].attacking = Some(2);
    t.cast("Prophesied End", 0);
    assert_eq!((t.there(a), t.0.pl[1].hand.len()), (false, 0));
}
/// Solved at the end step, once, and from then on the last line holds.
#[test]
fn a_case_is_solved() {
    let mut t = B::new();
    t.lands(0, "Swamp", 1);
    let c = t.put(0, "Case of the Crimson Pulse");
    t.hand("Craw Wurm");
    t.my_end();
    let open = |t: &B| t.at(c).worn_out >> 63 == 0;
    assert!(open(&t));
    t.0.pl[0].hand.clear();
    t.my_end();
    assert!(!open(&t));
    t.hand("Craw Wurm");
    t.my_upkeep();
    // (two cards, and the one of the draw step)
    assert!(t.cards() >= 2 && !t.0.pl[0].hand.contains(&t.c("Craw Wurm")));
}
/// A colour chosen as it enters: that of the own cards for a bonus, of the others' for a harm. A copy chooses anew.
#[test]
fn of_the_chosen_colour() {
    let mut t = B::new();
    let id = t.enters(0, "Hall of Triumph");
    let m = t.at(id).chosen;
    assert!(m.count_ones() == 1 && m & t.0.deck(0).colors != 0);
    let c = t.enters(0, "Curse of Wizardry");
    let m = t.at(c).chosen;
    assert!(m.count_ones() == 1 && (1..4).any(|q| m & t.0.deck(q).colors != 0));
}
/// That much damage: of all that hit this player, not of the others.
#[test]
fn all_that_they_dealt() {
    let mut t = B::new();
    let a = t.put(0, "Anowon, the Ruin Thief");
    let (r, s) = (t.put(0, "Tenured Oilcaster"), t.put(0, "Craw Wurm"));
    let i = t.0.idx(a).unwrap();
    let n = t.at(a).p;
    let i2 = t.0.idx(r).unwrap();
    let before = t.0.pl[1].gy.len();
    t.0.bf[i].kw |= 0;
    let _ = i2;
    t.hit(&[(a, 1), (s, 1)]);
    assert_eq!(t.0.pl[1].gy.len() - before, n as usize);
}
/// The land gives {C}{C} once a card lies under it; that comes back to hand.
#[test]
fn counts_what_it_holds() {
    let mut t = B::new();
    t.hand("Ulamog, the Ceaseless Hunger");
    let l = t.enters(0, "Ugin's Labyrinth");
    assert_eq!((t.cards(), t.at(l).kept.len()), (0, 1));
    assert!(t.pays("{C}{C}"));
    let i = t.0.idx(l).unwrap();
    t.0.bf[i].tapped = false;
    t.act(l, 0, 0);
    assert_eq!((t.cards(), t.at(l).kept.len()), (1, 0));
}
/// While it has a -1/-1 counter, and one at a time.
#[test]
fn sheds_its_counters() {
    let mut t = B::new();
    let c = t.enters(0, "Bristlebane Battler");
    assert_eq!(t.at(c).counters, -5);
    for k in 1..7 { t.enters(0, "Grizzly Bears"); assert_eq!(t.at(c).counters, (-5 + k).min(0)) }
}
/// Who crewed it, and nobody else.
#[test]
fn its_crew() {
    let mut t = B::new();
    let (v, a, b) = (t.put(0, "Turtle Van"), t.put(0, "Llanowar Elves"), t.put(0, "Craw Wurm"));
    t.0.late_crew(v, a);
    let i = t.0.idx(v).unwrap();
    t.0.bf[i].crewed = true;
    t.0.refresh();
    t.hit(&[(v, 1)]);
    assert_eq!((t.at(a).counters, t.at(b).counters), (1, 0));
}
// ---- part 5
/// The enchanted creature is its player's as long as the Aura is there; it comes from an opponent and goes back.
#[test]
fn takes_control() {
    let mut t = B::new();
    t.lands(0, "Island", 4);
    let (a, b) = (t.put(1, "Craw Wurm"), t.put(0, "Grizzly Bears"));
    t.cast("Control Magic", 0);
    assert_eq!((t.at(a).ctrl, t.at(b).ctrl), (0, 0));
    let m = t.0.bf.iter().find(|m| m.attached == a).unwrap().id;
    t.kill(m);
    assert_eq!(t.at(a).ctrl, 1);
}
/// Nothing is left but what the Aura says; it keeps its other card types, and the counters count.
#[test]
fn loses_everything() {
    let mut t = B::new();
    t.lands(0, "Island", 3);
    let a = t.put(1, "Shivan Dragon");
    t.cast("Kasmina's Transmutation", 0);
    assert_eq!((t.pt(a), t.at(a).kw & FLYING, t.at(a).blank), ((1, 1), 0, true));
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].counters = 2;
    t.0.refresh();
    assert_eq!(t.pt(a), (3, 3));
}
/// Only the first creature spell of the turn, of each turn anew; not that of an opponent; two of them add up.
#[test]
fn the_first_one_is_cheaper() {
    let mut t = B::new();
    t.put(0, "Shadow in the Warp");
    let cost = |t: &mut B| { t.hand("Craw Wurm"); let c = t.c("Craw Wurm"); let k = t.0.spell_cost(0, c, From::Hand(0), 0).mv(); t.0.pl[0].hand.pop(); k };
    assert_eq!(cost(&mut t), 4);
    t.lands(0, "Forest", 2);
    t.cast("Grizzly Bears", 0);
    assert_eq!(cost(&mut t), 6);
    t.my_upkeep();
    t.0.pl[0].hand.clear();
    assert_eq!(cost(&mut t), 4);
    t.put(0, "Shadow in the Warp");
    assert_eq!(cost(&mut t), 2);
}
/// Protection and shields stop nothing.
#[test]
fn sure_damage() {
    let hit = |lynx: bool| {
        let mut t = B::new();
        if lynx { t.put(2, "Leyline of Punishment"); }
        let (k, r) = (t.put(1, "White Knight"), t.put(0, "Typhoid Rats"));
        let v = t.0.view(t.0.idx(r).unwrap());
        let i = t.0.idx(k).unwrap();
        t.0.dmg_perm(i, 1, &v);
        t.at(k).dmg
    };
    assert_eq!((hit(false), hit(true)), (0, 1));
}
/// It comes back as its other face, from the owner's graveyard; a token copy doesn't, and what is exiled instead stays away.
#[test]
fn returns_as_its_back() {
    let mut t = B::new();
    let e = t.put(0, "Edgar, Charmed Groom");
    t.kill(e);
    let m = t.0.bf.iter().find(|m| m.card == t.c("Edgar Markov's Coffin")).expect("back").id;
    assert_eq!((t.at(m).real(), t.0.pl[0].gy.len()), (t.c("Edgar, Charmed Groom"), 0));
    for _ in 0..3 { t.my_upkeep() }
    assert_eq!((t.n(0, "Edgar, Charmed Groom"), t.tokens(0, "Vampire")), (1, 3));
    let mut t = B::new();
    let e = t.put(0, "Edgar, Charmed Groom");
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].copy = true;
    t.kill(e);
    assert!(t.0.bf.is_empty());
    let mut t = B::new();
    let e = t.put(0, "Edgar, Charmed Groom");
    let i = t.0.idx(e).unwrap();
    t.0.leave(i, How::Exile);
    t.0.settle();
    assert!(t.0.bf.is_empty());
}
/// They attack and aren't tapped.
#[test]
fn attack_untapped() {
    let mut t = B::new();
    let p = t.put(0, "Parhelion II");
    let i = t.0.idx(p).unwrap();
    t.0.bf[i].crewed = true;
    t.0.refresh();
    let life = t.0.pl[1].life;
    t.hit(&[(p, 1)]);
    assert_eq!((t.tokens(0, "Angel"), life - t.0.pl[1].life), (2, 13));
    assert!(t.0.bf.iter().filter(|m| m.id != p).all(|m| !m.tapped));
}
/// Both have to be there: an opponent's land and one's own.
#[test]
fn free_against_that_land() {
    let mut t = B::new();
    t.put(1, "Craw Wurm");
    t.hand("Submerge");
    let ok = |t: &B| t.0.actions(0, true).iter().any(|a| matches!(a, Action::Cast(..) | Action::At(..)));
    t.put(1, "Forest");
    assert!(!ok(&t));
    t.put(0, "Island");
    assert!(ok(&t));
}
/// All of them out of one graveyard.
#[test]
fn from_a_single_graveyard() {
    let mut t = B::new();
    let h = t.put(0, "Unlicensed Hearse");
    t.grave(1, "Craw Wurm");
    t.grave(2, "Hill Giant");
    t.act(h, 0, 0);
    assert_eq!((t.at(h).kept.len(), t.pt(h)), (1, (1, 1)));
}
// ---- part 6
/// Exiled this way they may be played: for the turn, until the end of the next one, for ever; by nobody else, and lands only where the card says "play".
#[test]
fn played_from_exile() {
    let mut t = B::new();
    let s = t.put(0, "Thief of Sanity");
    let c = t.c("Craw Wurm");
    for _ in 0..3 { t.0.pl[1].library.push(c) }
    let g = t.0.pl[1].gy.len();
    t.hit(&[(s, 1)]);
    let e = &t.0.pl[0].exile;
    assert_eq!((e.len(), e[0].owner, e[0].any, e[0].until, t.0.pl[1].gy.len() - g), (1, 1, true, u32::MAX, 2));
    assert!(t.0.pl[1].exile.is_empty() && t.0.pl[1].gone.is_empty());
    // the owner gets it back in the end
    let mut t = B::new();
    t.lands(0, "Mountain", 4);
    t.hand("Grizzly Bears");
    t.hand("Forest");
    t.cast("Hex Magic", 0);
    assert_eq!((t.cards(), t.0.pl[0].exile.len()), (2, 2));
    let turn = t.0.turn;
    let n = t.0.alive().len() as u32;
    assert!(t.0.pl[0].exile.iter().all(|e| e.until == turn + n && !e.any));
    // from a graveyard: the same cards, now for nothing
    let mut t = B::new();
    t.lands(0, "Mountain", 8);
    t.grave(0, "Ignite the Future");
    for _ in 0..3 { t.top("Craw Wurm") }
    let a = t.0.actions(0, false).into_iter().find(|a| matches!(a, Action::Cast(From::Gy(_), _))).expect("flashback");
    t.0.act(0, a);
    assert_eq!((t.0.pl[0].exile.len(), t.0.pl[0].exile.iter().all(|e| e.free)), (3, true));
}
/// Tapped, and it stays so in its controller's next untap step, not in the one after.
#[test]
fn stays_tapped_once() {
    let mut t = B::new();
    let c = t.put(1, "Craw Wurm");
    t.enters(0, "Frost Lynx");
    assert!(t.at(c).tapped);
    let turn = |t: &mut B, p: u8| { t.0.active = p; t.0.begin_turn() };
    turn(&mut t, 0);
    turn(&mut t, 1);
    assert!(t.at(c).tapped);
    turn(&mut t, 1);
    assert!(!t.at(c).tapped);
}
/// Dealt that damage and dying this turn, also later and by something else, it is exiled.
#[test]
fn exiled_instead_this_turn() {
    let mut t = B::new();
    t.lands(0, "Mountain", 1);
    let c = t.put(1, "Craw Wurm");
    t.cast("Magma Spray", 0);
    assert_eq!(t.at(c).dmg, 2);
    t.kill(c);
    assert_eq!((t.0.pl[1].gy.len(), t.0.pl[1].gone.len()), (0, 1));
}
/// Charge counters by the power of a creature that is tapped for it; a creature from the threshold on, with what it says there.
#[test]
fn a_spacecraft_is_stationed() {
    let mut t = B::new();
    let (s, c, g) = (t.put(0, "Lumen-Class Frigate"), t.put(0, "Craw Wurm"), t.put(0, "Grizzly Bears"));
    assert_eq!((t.at(s).types & CREATURE, t.pt(g)), (0, (2, 2)));
    let k = t.0.def(t.at(s).card).r.act.iter().position(|a| a.station).unwrap() as u8;
    // (not by itself, nor by what is tapped)
    assert!(!t.0.legal(0, Action::Ability(s, k, s as i32)));
    t.act(s, k, c as i32);
    assert!(!t.0.legal(0, Action::Ability(s, k, c as i32)));
    assert!(t.at(s).charge == 6 && t.at(c).tapped && t.pt(g) == (3, 3));
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].charge = 12;
    t.0.refresh();
    assert_eq!((t.at(s).types & CREATURE != 0, t.at(s).kw & FLYING != 0, t.pt(s)), (true, true, (3, 5)));
    let _ = c;
}
/// Attached it is no creature, and what it says about itself or its bearer holds for both.
#[test]
fn reconfigured() {
    let mut t = B::new();
    let (b, c) = (t.put(0, "Rabbit Battery"), t.put(0, "Grizzly Bears"));
    assert!(t.at(b).types & CREATURE != 0);
    let i = t.0.idx(b).unwrap();
    t.0.bf[i].attached = c;
    t.0.refresh();
    assert_eq!((t.at(b).types & CREATURE, t.pt(c), t.at(c).kw & HASTE != 0), (0, (3, 3), true));
}
/// Each mode costs more, one at least.
#[test]
fn a_spree() {
    let mut t = B::new();
    t.lands(0, "Mountain", 3);
    let (a, r) = (t.put(1, "Hill Giant"), t.put(2, "Ornithopter"));
    t.hand("Explosive Derailment");
    let ok = |t: &B, x: i32| t.0.legal(0, Action::Cast(From::Hand(0), x));
    assert_eq!([1, 2, 3].map(|x| ok(&t, x)), [true, true, false]);
    t.lands(0, "Mountain", 2);
    t.0.act(0, Action::Cast(From::Hand(0), 3));
    assert_eq!((t.there(a), t.there(r)), (false, false));
}
/// What it exploits pays for it: nothing else to give, and it goes itself or not at all.
#[test]
fn exploits() {
    let mut t = B::new();
    let w = t.put(0, "Ornithopter");
    let n = t.cards();
    let v = t.enters(0, "Vulturous Aven");
    assert_eq!((t.there(w), t.there(v), t.cards() - n), (false, true, 2));
}
/// An Aura that is put into a graveyard, no creature.
#[test]
fn an_aura_goes_to_the_graveyard() {
    let mut t = B::new();
    let (_, b) = (t.put(0, "Mazzy, Truesword Paladin"), t.put(0, "Grizzly Bears"));
    let a = t.put(0, "Holy Strength");
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].attached = b;
    t.kill(a);
    assert_eq!((t.0.pl[0].exile.len(), t.0.pl[0].gy.len()), (1, 0));
}
/// A world enchantment leaves for the next one.
#[test]
fn one_world_only() {
    let mut t = B::new();
    let a = t.enters(0, "Living Plane");
    let f = t.put(1, "Forest");
    assert_eq!(t.pt(f), (1, 1));
    let b = t.enters(1, "Koskun Falls");
    assert_eq!((t.there(a), t.there(b)), (false, true));
}
/// Neither at first; day with the first card that asks; night after a turn in which its player cast nothing, day again after two spells. What is bound turns with it, and enters as its other face at night.
#[test]
fn day_and_night() {
    let mut t = B::new();
    let turn = |t: &mut B, p: u8, spells: i32| { let a = t.0.active; t.0.pl[a as usize].cast_all = spells; t.0.active = p; t.0.begin_turn() };
    assert_eq!(t.0.sky(), 0);
    let r = t.enters(0, "Village Watch");
    assert_eq!(t.0.sky(), 1);
    turn(&mut t, 1, 1);
    assert_eq!((t.0.sky(), t.at(r).card), (1, t.c("Village Watch")));
    // (what others cast in that turn doesn't count)
    t.0.pl[2].cast_all = 3;
    turn(&mut t, 2, 0);
    assert_eq!((t.0.sky(), t.pt(r)), (2, (5, 4)));
    let s = t.enters(1, "Village Watch");
    assert_eq!(t.at(s).card, t.c("Village Reavers"));
    turn(&mut t, 0, 2);
    assert_eq!((t.0.sky(), t.at(r).card, t.at(s).card), (1, t.c("Village Watch"), t.c("Village Watch")));
}
/// The older werewolves: any player's spells of the last turn.
#[test]
fn quiet_and_busy_turns() {
    let mut t = B::new();
    let r = t.put(0, "Scorned Villager");
    let turn = |t: &mut B, p: u8, by: usize, spells: i32| { for q in &mut t.0.pl { q.cast_all = 0 } t.0.pl[by].cast_all = spells; t.0.active = p; t.0.begin_turn() };
    turn(&mut t, 1, 2, 1);
    assert_eq!(t.at(r).card, t.c("Scorned Villager"));
    turn(&mut t, 2, 2, 0);
    assert_eq!(t.at(r).card, t.c("Moonscarred Werewolf"));
    turn(&mut t, 0, 3, 2);
    assert_eq!(t.at(r).card, t.c("Scorned Villager"));
}
/// Saddled by creatures with that much power, for the turn; not by itself, and only then does it do what it says.
#[test]
fn a_mount_is_saddled() {
    let mut t = B::new();
    let m = t.put(0, "Seraphic Steed");
    t.0.phase = Phase::Main1;
    assert!(!t.0.can_crew(0, m));
    t.hit(&[(m, 1)]);
    assert_eq!(t.tokens(0, "Angel"), 0);
    let mut t = B::new();
    let (m, a, b) = (t.put(0, "Seraphic Steed"), t.put(0, "Grizzly Bears"), t.put(0, "Llanowar Elves"));
    let p = t.put(0, "Cloudspire Captain");
    t.0.phase = Phase::Main1;
    assert!(t.0.can_crew(0, m));
    t.0.act(0, Action::Crew(m));
    assert!(t.at(m).crewed && [a, b, p].iter().filter(|&&x| t.at(x).tapped).count() >= 1 && !t.at(m).tapped);
    t.hit(&[(m, 1)]);
    assert_eq!(t.tokens(0, "Angel"), 1);
    t.my_end();
    assert!(!t.at(m).crewed);
}
/// What it costs depends on what it is aimed at: the near miss costs all of it.
#[test]
fn cheaper_for_a_target() {
    let mut t = B::new();
    let (_, l) = (t.put(1, "Grizzly Bears"), t.put(1, "Grizzly Bears"));
    t.lands(0, "Plains", 2);
    t.hand("Luminous Rebuke");
    t.0.phase = Phase::Main1;
    let at = |t: &B| -> Vec<u32> { t.0.actions(0, false).into_iter().filter_map(|a| if let Action::At(_, _, x) = a { Some(x) } else { None }).collect() };
    assert!(at(&t).is_empty());
    let i = t.0.idx(l).unwrap();
    t.0.bf[i].tapped = true;
    assert_eq!(at(&t), vec![l]);
    let a = t.0.actions(0, false).into_iter().find(|a| matches!(a, Action::At(..))).unwrap();
    t.0.act(0, a);
    assert!(!t.there(l) && t.0.bf.iter().filter(|m| m.ctrl == 0).all(|m| m.tapped));
    // and dearer for one
    let mut t = B::new();
    let (b, e) = (t.put(1, "Grizzly Bears"), t.put(1, "Sol Ring"));
    t.lands(0, "Plains", 3);
    t.hand("Vanish into Eternity");
    t.0.phase = Phase::Main1;
    assert!(at(&t).contains(&e) && !at(&t).contains(&b));
    t.lands(0, "Plains", 3);
    assert!(at(&t).contains(&b));
}
/// Whoever is there makes it cheaper, for its own controller and only for creatures.
#[test]
fn killian_aims_cheaply() {
    for (who, n) in [(0, 1), (1, 0)] {
        let mut t = B::new();
        t.put(who, "Killian, Ink Duelist");
        let b = t.put(1, "Grizzly Bears");
        t.lands(0, "Plains", 3);
        t.hand("Seized from Slumber");
        t.0.phase = Phase::Main1;
        assert_eq!(t.0.actions(0, false).iter().filter(|a| matches!(a, Action::At(_, _, x) if *x == b)).count(), n);
    }
}
/// Opponents pay more to aim at it, its controller doesn't.
#[test]
fn dearer_to_aim_at() {
    for (lands, dies) in [(5, false), (7, true)] {
        let mut t = B::new();
        let b = t.put(1, "Boreal Elemental");
        t.lands(0, "Plains", lands);
        t.cast("Seized from Slumber", 0);
        assert_eq!(t.there(b), !dies);
    }
}
/// Colours that come off a cost, and what is dearer or cheaper for everybody.
#[test]
fn colours_come_off() {
    let mut t = B::new();
    let cost = |t: &B, p: u8, n: &str| { let c = t.c(n); t.0.spell_cost(p, c, From::Hand(0), 0) };
    assert_eq!(cost(&t, 0, "Khalni Hydra").c[4], 8);
    for _ in 0..3 { t.put(0, "Grizzly Bears"); }
    t.put(1, "Grizzly Bears");
    assert_eq!((cost(&t, 0, "Khalni Hydra").c[4], cost(&t, 0, "Khalni Hydra").g), (5, 0));
    let was = cost(&t, 0, "Stormwing Entity");
    assert_eq!((was.g, was.c[1]), (3, 2));
    t.0.phase = Phase::Main1;
    t.lands(0, "Mountain", 1);
    t.cast("Lightning Bolt", 0);
    let now = cost(&t, 0, "Stormwing Entity");
    assert_eq!((now.g, now.c[1]), (1, 1));
    t.put(1, "Arcane Melee");
    assert_eq!((cost(&t, 0, "Seized from Slumber").g, cost(&t, 1, "Seized from Slumber").g, cost(&t, 0, "Stormwing Entity").g), (2, 2, 1));
    t.put(0, "Geist-Fueled Scarecrow");
    t.put(0, "Jade Leech");
    assert_eq!((cost(&t, 0, "Grizzly Bears").g, cost(&t, 0, "Grizzly Bears").c[4], cost(&t, 1, "Grizzly Bears").g, cost(&t, 1, "Grizzly Bears").c[4]), (2, 2, 1, 1));
}
/// Equip, cycling and abilities at another price.
#[test]
fn abilities_at_another_price() {
    let mut t = B::new();
    let (e, big, small) = (t.put(0, "Belt of Giant Strength"), t.put(0, "Craw Wurm"), t.put(0, "Grizzly Bears"));
    t.lands(0, "Plains", 4);
    t.0.phase = Phase::Main1;
    assert!(t.0.legal(0, Action::Equip(e, big)) && !t.0.legal(0, Action::Equip(e, small)));
    t.put(0, "Bureau Headmaster");
    t.lands(0, "Plains", 3);
    assert!(t.0.legal(0, Action::Equip(e, small)));
    let mut t = B::new();
    t.lands(0, "Plains", 1);
    let c = t.c("Frostveil Ambush");
    t.0.pl[0].hand.push(c);
    let h = t.0.pl[0].hand.iter().position(|&x| x == c).unwrap();
    assert!(t.0.legal(0, Action::Cycle(h)));
    let f = t.put(1, "Suppression Field");
    assert!(!t.0.legal(0, Action::Cycle(h)));
    t.0.leave(t.0.idx(f).unwrap(), How::Destroy);
    t.put(1, "Fluctuator");
    let l = t.0.idx(t.0.bf.iter().find(|m| m.ctrl == 0).unwrap().id).unwrap();
    t.0.bf[l].tapped = true;
    assert!(!t.0.legal(0, Action::Cycle(h)));
    t.put(0, "Fluctuator");
    assert!(t.0.legal(0, Action::Cycle(h)));
}
/// An Aura on a player: the one it enchants and nobody else, also when somebody else takes the Aura; it goes with that player.
#[test]
fn a_curse_on_a_player() {
    let mut t = B::new();
    for _ in 0..3 { t.put(2, "Craw Wurm"); }
    let a = t.enters(0, "Curse of Death's Hold");
    let q = t.at(a).mark.unwrap();
    assert_eq!(q, 2);
    let (x, y, z) = (t.put(2, "Grizzly Bears"), t.put(1, "Grizzly Bears"), t.put(0, "Grizzly Bears"));
    assert_eq!((t.pt(x), t.pt(y), t.pt(z)), ((1, 1), (2, 2), (2, 2)));
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].ctrl = 1;
    t.0.refresh();
    assert_eq!((t.pt(x), t.pt(z)), ((1, 1), (2, 2)));
    t.0.pl[2].life = 0;
    t.0.settle();
    assert!(!t.there(a));
}
#[test]
fn who_a_curse_is_about() {
    let mark = |t: &mut B, a: u32, q: u8| { let i = t.0.idx(a).unwrap(); t.0.bf[i].mark = Some(q); t.0.refresh() };
    // damage doubled, no life gained, half of it lost
    let mut t = B::new();
    let a = t.enters(0, "Curse of Bloodletting");
    mark(&mut t, a, 1);
    let b = t.put(0, "Grizzly Bears");
    t.hit(&[(b, 1)]);
    assert_eq!(t.0.pl[1].life, 36);
    t.hit(&[(b, 2)]);
    assert_eq!(t.0.pl[2].life, 38);
    let a = t.enters(0, "Grievous Wound");
    mark(&mut t, a, 2);
    t.hit(&[(b, 2)]);
    assert_eq!(t.0.pl[2].life, 18);
    // creatures of that player only, and the drain goes to the Aura's controller
    let mut t = B::new();
    let a = t.enters(0, "Trespasser's Curse");
    mark(&mut t, a, 1);
    t.enters(1, "Grizzly Bears");
    t.enters(2, "Grizzly Bears");
    assert_eq!((t.0.pl[0].life, t.0.pl[1].life, t.0.pl[2].life), (41, 39, 40));
    // an attack on that player: a card, and one for whoever attacks, if that is an opponent
    for who in [0u8, 2] {
        let mut t = B::new();
        let a = t.enters(0, "Curse of Verbosity");
        mark(&mut t, a, 1);
        let b = t.put(who, "Grizzly Bears");
        t.0.active = who;
        let (n, m) = (t.0.pl[0].hand.len(), t.0.pl[2].hand.len());
        t.hit(&[(b, 1)]);
        assert_eq!((t.0.pl[0].hand.len() - n, t.0.pl[2].hand.len() - m), (1, (who == 2) as usize));
    }
}
/// One more upkeep for whoever is enchanted, and for nobody else.
#[test]
fn another_upkeep() {
    for (q, n) in [(0u8, 2), (1, 1)] {
        let mut t = B::new();
        let a = t.enters(0, "Paradox Haze");
        assert_eq!(t.at(a).mark, Some(0));
        let i = t.0.idx(a).unwrap();
        t.0.bf[i].mark = Some(q);
        t.put(0, "Bitterblossom");
        t.my_upkeep();
        assert_eq!(t.tokens(0, "Faerie"), n);
    }
}
/// The copies of what was cast as a prototype are as small as it.
#[test]
fn copies_of_a_prototype() {
    for (x, size) in [(0, 4), (1, 2)] {
        let mut t = B::new();
        t.lands(0, "Mountain", 9);
        t.cast("Skitterbeam Battalion", x);
        let v: Vec<(i32, i32)> = t.0.bf.iter().filter(|m| m.types & CREATURE != 0).map(|m| (m.p, m.t)).collect();
        assert_eq!(v, vec![(size, size); 3]);
    }
}
/// A spell that is discovered comes from exile.
#[test]
fn discovered_from_exile() {
    let mut t = B::new();
    let k = t.put(0, "Quintorius Kand");
    t.0.phase = Phase::Main1;
    let i = t.0.idx(k).unwrap();
    t.0.bf[i].charge = 4;
    t.top("Grizzly Bears");
    t.act(k, 1, 0);
    assert_eq!((t.n(0, "Grizzly Bears"), t.0.pl[0].life, t.0.pl[1].life), (1, 42, 38));
}
/// A colour that an Aura has chosen for something else is no protection from it: the white Aura stays on.
#[test]
fn a_chosen_colour_is_no_protection() {
    let mut t = B::new();
    let (b, a) = (t.put(0, "Grizzly Bears"), t.put(0, "Prismatic Ward"));
    let i = t.0.idx(a).unwrap();
    (t.0.bf[i].attached, t.0.bf[i].chosen) = (b, 1);
    t.0.refresh();
    t.0.settle();
    assert!(t.there(a));
}
/// Until end of turn a small Frog without abilities.
#[test]
fn turned_into_a_frog() {
    let mut t = B::new();
    let a = t.put(1, "Serra Angel");
    t.put(0, "Grizzly Bears");
    t.lands(0, "Island", 2);
    t.cast("Turn to Frog", 0);
    assert_eq!((t.pt(a), t.at(a).kw & (FLYING | VIGILANCE)), ((1, 1), 0));
    t.my_end();
    assert_eq!((t.pt(a), t.at(a).kw & FLYING != 0), ((4, 4), true));
}
/// For good, and the counters that come with it still count.
#[test]
fn an_eloquent_one() {
    let mut t = B::new();
    let (a, b) = (t.put(1, "Craw Wurm"), t.put(0, "Grizzly Bears"));
    t.enters(0, "Abigale, Eloquent First-Year");
    let hit = *[a, b].iter().find(|&&x| t.at(x).ckw & FLYING != 0).expect("counters");
    t.my_end();
    assert!(t.at(hit).kw & FLYING != 0 && t.at(hit).blank);
}
/// It loses all abilities and flies from then on: a gift of the same effect isn't lost.
#[test]
fn a_dragon_for_a_turn() {
    let mut t = B::new();
    let a = t.put(0, "Llanowar Elves");
    t.lands(0, "Island", 2);
    t.cast("Dance of the Skywise", 0);
    assert_eq!((t.pt(a), t.at(a).kw & FLYING != 0, t.at(a).blank), ((4, 4), true, true));
    t.my_end();
    assert_eq!((t.pt(a), t.at(a).kw & FLYING != 0, t.at(a).blank), ((1, 1), false, false));
}
/// It loses all abilities and has what the same effect gives: hexproof (which is lent in another way) and no way to block it.
#[test]
fn chromium_as_a_human() {
    let mut t = B::new();
    let a = t.put(0, "Chromium, the Mutable");
    t.put(0, "Lightning Greaves");
    t.hand("Forest");
    t.act(a, 0, 0);
    let kw = t.at(a).kw;
    assert_eq!((t.pt(a), kw & FLYING != 0, kw & HEXPROOF != 0, kw & UNBLOCKABLE != 0), ((1, 1), false, true, true));
}
/// Skipped, and only by its controller.
#[test]
fn no_draw_step() {
    for (who, n) in [(0u8, 0), (1, 1)] {
        let mut t = B::new();
        t.put(who, "Dragon Appeasement");
        for _ in 0..3 { t.top("Forest") }
        let k = t.cards();
        t.my_upkeep();
        assert_eq!(t.cards() - k, n);
    }
}
/// The top cards of an opponent's library, playable from exile this turn, for their price.
#[test]
fn from_an_opponents_library() {
    let mut t = B::new();
    t.lands(0, "Mountain", 4);
    t.lands(0, "Swamp", 4);
    t.cast("Lidless Gaze", 0);
    let e = &t.0.pl[0].exile;
    assert_eq!((e.len(), e.iter().filter(|x| x.owner == 0).count()), (4, 1));
    assert!(e.iter().all(|x| x.any && !x.free && x.until > t.0.turn));
}
/// Every spell whose price depends on its target is one whose target is known as it is cast.
#[test]
fn the_price_knows_the_target() {
    for n in ["Ajani's Response", "Banish from Edoras", "Bitter Downfall", "Bouncer's Beatdown", "Dark Endurance", "Depower", "Dragon's Prey",
        "Ephara's Dispersal", "Fantastic Bounce", "Fate of the Sun-Cryst", "Grounded for Life", "Grow Extra Arms", "Hawkeye's Shot", "Knockout Blow",
        "Luminous Rebuke", "Magnificent End", "Out of the Way", "Price of Fame", "Quicksand Whirlpool", "Ride's End", "Seized from Slumber",
        "Swampsnare Trap", "Torch Breath", "Vanish into Eternity", "Whack"] {
        let mut t = B::new();
        for p in 0..2 { for c in ["Grizzly Bears", "Sol Ring", "Serra Angel"] { let k = t.put(p, c); let i = t.0.idx(k).unwrap(); (t.0.bf[i].attacking, t.0.bf[i].tapped) = (Some(1 - p), true); } }
        assert!(t.0.lone_targets(0, t.c(n), if t.0.def(t.c(n)).cost.x > 0 { 1 } else { 0 }).is_some_and(|v| !v.is_empty()), "{n}");
    }
}
/// An Aura that is cast onto an illusion loses it: nothing goes wrong, also when the illusion lay before the Aura.
#[test]
fn an_aura_onto_an_illusion() {
    let mut t = B::new();
    t.put(1, "Hill Giant");
    let i = t.enters(1, "Phantasmal Image");
    let g = t.0.bf.iter().find(|m| m.id != i).unwrap().id;
    t.0.leave(t.0.idx(g).unwrap(), How::Exile);
    t.0.settle();
    t.lands(0, "Island", 4);
    t.put(0, "Silverfur Partisan");
    t.cast("Eaten by Piranhas", 0);
    assert!(!t.there(i) && t.n(0, "Eaten by Piranhas") == 0);
}
/// What a doubler adds goes as well at the end, and attacks the same.
#[test]
fn mobilized_twice() {
    let mut t = B::new();
    let a = t.put(0, "Dalkovan Packbeasts");
    t.put(0, "Anointed Procession");
    t.hit(&[(a, 1)]);
    assert_eq!(t.tokens(0, "Warrior"), 6);
    t.my_end();
    assert_eq!(t.tokens(0, "Warrior"), 0);
}
/// Both Contracts on the same creature.
#[test]
fn two_contracts_for_one() {
    let mut t = B::new();
    let g = t.put(1, "Hill Giant");
    t.put(0, "Anointed Procession");
    t.enters(0, "Scriv, the Obligator");
    assert_eq!(t.0.bf.iter().filter(|m| m.attached == g && m.ctrl == 0).count(), 2);
}
/// Under a Rest in Peace nothing is put into a graveyard.
#[test]
fn no_zombies_in_peace() {
    for (peace, n) in [(false, 2), (true, 0)] {
        let mut t = B::new();
        t.put(0, "Undead Alchemist");
        if peace { t.put(2, "Rest in Peace"); }
        let c = t.c("Hill Giant");
        for _ in 0..2 { t.0.pl[1].library.push(c) }
        t.0.does_for(0, &Fx::Mill { n: Num::Lit(2), who: Sel::Opps });
        // (the Alchemist is a Zombie, but no token)
        assert!(if peace { t.tokens(0, "Zombie") == n } else { t.tokens(0, "Zombie") >= n });
    }
}
/// A flicker and a protective instant aim at it, too.
#[test]
fn a_flicker_aims_as_well() {
    let mut t = B::new();
    t.put(0, "Silverfur Partisan");
    t.lands(0, "Plains", 1);
    t.cast("Cloudshift", 0);
    assert_eq!(t.tokens(0, "Wolf"), 1);
}
/// Adventures, not every card with two faces.
#[test]
fn who_has_an_adventure() {
    for (c, up) in [("Decadent Dragon", 1), ("Birgi, God of Storytelling", 0)] {
        let mut t = B::new();
        t.put(0, "Mysterious Pathlighter");
        let g = t.enters(0, c);
        assert_eq!(t.at(g).counters, up, "{c}");
    }
}
/// The cheaper equip cost of a legendary creature is reduced as well.
#[test]
fn every_equip_cost_is_less() {
    for (lands, ok) in [(1, false), (2, true)] {
        let mut t = B::new();
        let (e, l) = (t.put(0, "Blackblade Reforged"), t.put(0, "Isamaru, Hound of Konda"));
        t.put(0, "Bureau Headmaster");
        t.lands(0, "Plains", lands);
        t.0.phase = Phase::Main1;
        assert_eq!(t.0.legal(0, Action::Equip(e, l)), ok);
    }
}
/// A copy of a permanent spell isn't created: no doubler adds to it.
#[test]
fn a_copied_spell_is_not_doubled() {
    let mut t = B::new();
    t.put(0, "Anointed Procession");
    t.lands(0, "Mountain", 7);
    t.0.phase = Phase::Main1;
    t.cast("Lightning Bolt", 0);
    t.cast("Stormscale Scion", 0);
    assert_eq!(t.n(0, "Stormscale Scion"), 2);
}
/// The spells of the last turn are all spells, creatures as well.
#[test]
fn a_creature_is_a_spell() {
    let mut t = B::new();
    t.enters(0, "Village Watch");
    t.lands(0, "Forest", 2);
    t.0.phase = Phase::Main1;
    t.cast("Grizzly Bears", 0);
    t.0.active = 1;
    t.0.begin_turn();
    assert_eq!(t.0.sky(), 1);
}
/// Protection from multicoloured (a filter that looks the card up) against an Aura of which only colours and types are asked: no crash, and it is told right.
#[test]
fn protected_from_what_looks_the_card_up() {
    let mut t = B::new();
    let (g, b) = (t.put(1, "Guardian of the Guildpact"), t.put(1, "Grizzly Bears"));
    for (i, colors, hit) in [(g, 1u8, true), (g, 3, false), (b, 1, false)] {
        let i = t.0.idx(i).unwrap();
        let hits = t.0.def(t.0.bf[i].card).r.prot_from.iter().any(|f| t.0.kind_of_source(i, f, colors, ENCHANTMENT));
        assert_eq!(hits, hit);
    }
}
