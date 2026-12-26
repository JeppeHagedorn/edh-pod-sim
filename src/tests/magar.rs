//! Magar's deck: spells that are creatures, more combats, cascade, mass reanimation, discarding.
use super::seat_choices::other;
use super::*;

const NOTED: &str = "Noted Spell";
const BEATING: &str = "Savage Beating";
const CLOAK: &str = "Whispersilk Cloak";

fn m() -> T { T::of("magar") }
/// helpers under names of their own: the test modules share T
trait Helpers {
    fn br(&mut self, n: usize);
    fn note(&mut self, name: &str) -> u32;
    fn wear(&mut self, what: &str, id: u32) -> u32;
    fn gone(&self, p: usize, name: &str) -> usize;
    fn grave(&mut self, p: u8, names: &[&str]);
    fn library(&mut self, p: u8, names: &[&str]);
    fn has(&self, cards: &[CardId], name: &str) -> usize;
    fn at(&self, id: u32) -> &Perm;
    fn turn_of(&mut self, p: u8);
}
impl Helpers for T {
    fn grave(&mut self, p: u8, names: &[&str]) { for n in names { let c = self.c(n); self.0.pl[p as usize].gy.push(c) } }
    /// the library, top card first
    fn library(&mut self, p: u8, names: &[&str]) { self.0.pl[p as usize].library = names.iter().rev().map(|n| self.c(n)).collect() }
    fn has(&self, cards: &[CardId], name: &str) -> usize { cards.iter().filter(|&&c| c == self.c(name)).count() }
    fn at(&self, id: u32) -> &Perm { &self.0.bf[self.0.idx(id).unwrap()] }
    /// the next turn of player p, up to the main phase
    fn turn_of(&mut self, p: u8) {
        self.0.active = p;
        self.0.begin_turn();
    }
    /// n black and n red mana
    fn br(&mut self, n: usize) {
        self.put(0, "Swamp", n);
        self.put(0, "Mountain", n);
    }
    /// Magar notes the card, and the creature can attack
    fn note(&mut self, name: &str) -> u32 {
        let id = self.put(0, "Magar of the Magic Strings", 1);
        self.grave(0, &[name]);
        self.br(2);
        self.0.act(0, Action::Ability(id, 0, 0));
        let id = self.0.bf.iter().rev().find(|m| m.noted.is_some()).expect("nothing noted").id;
        let i = self.0.idx(id).unwrap();
        self.0.bf[i].sick = false;
        id
    }
    fn wear(&mut self, what: &str, id: u32) -> u32 {
        let e = self.put(0, what, 1);
        let i = self.0.idx(e).unwrap();
        self.0.bf[i].attached = id;
        self.0.refresh();
        e
    }
    fn gone(&self, p: usize, name: &str) -> usize { self.has(&self.0.pl[p].gone, name) }
}

// ---- the commander
#[test]
fn a_spell_becomes_a_creature_and_casts_a_copy() {
    let mut t = m();
    let id = t.note("Syphon Mind");
    assert_eq!((t.pt(id), t.0.pl[0].gy.len(), t.n(0, NOTED)), ((3, 3), 0, 1));
    t.library(0, &["Swamp"; 40]);
    for p in 1..4 { t.hand(p, "Mountain") }
    t.hit(&[(id, 1)]);
    // each opponent discards, three cards; the noted card stays what it is
    assert_eq!((t.life(1), t.0.pl[0].hand.len(), t.n(0, NOTED), t.0.pl[0].gy.len()), (37, 3, 1, 0));
    assert!((1..4).all(|p| t.0.pl[p].hand.is_empty()));
}
#[test]
fn nothing_is_cast_when_it_is_blocked() {
    let mut t = m();
    let id = t.note("Syphon Mind");
    t.library(0, &["Swamp"; 40]);
    t.put(1, "Wall of Omens", 1);
    for p in 1..4 { t.hand(p, "Mountain") }
    t.hit(&[(id, 1)]);
    if t.life(1) == 40 { assert_eq!(t.0.pl[0].hand.len(), 0) }
}
#[test]
fn the_noted_card_is_exiled_whatever_happens() {
    for how in [How::Destroy, How::Sacrifice, How::Bounce, How::Exile] {
        let mut t = m();
        let id = t.note(BEATING);
        t.0.leave(t.0.idx(id).unwrap(), how);
        assert_eq!((t.gone(0, BEATING), t.0.pl[0].gy.len(), t.0.pl[0].hand.len(), t.0.deaths), (1, 0, 0, 0), "{how:?}");
    }
    // exiled until something leaves: the instant can't come back
    let mut t = m();
    let id = t.note(BEATING);
    let k = t.put(1, "Dragonlord's Servant", 1);
    let c = t.c(BEATING);
    t.0.leave(t.0.idx(id).unwrap(), How::ExileUntil);
    let i = t.0.idx(k).unwrap();
    t.0.bf[i].exiled.push((c, 0));
    t.0.leave(i, How::Destroy);
    assert_eq!((t.gone(0, BEATING), t.n(0, BEATING)), (1, 0));
}
#[test]
fn magar_needs_a_spell_in_the_graveyard() {
    let mut t = m();
    let id = t.put(0, "Magar of the Magic Strings", 1);
    t.br(2);
    t.grave(0, &["Filth"]);
    assert!(!t.0.legal(0, Action::Ability(id, 0, 0)));
    t.grave(0, &["Terminate"]);
    assert!(t.0.legal(0, Action::Ability(id, 0, 0)));
}
#[test]
fn the_best_spell_is_noted_and_the_person_may_take_another() {
    let play = |t: &mut T| {
        let id = t.put(0, "Magar of the Magic Strings", 1);
        t.grave(0, &["Terminate", "Breach the Multiverse", "Ransack the Lab"]);
        t.br(2);
        t.0.act(0, Action::Ability(id, 0, 0));
    };
    let mut t = m();
    play(&mut t);
    assert_eq!(t.has(&t.0.pl[0].gy, "Breach the Multiverse"), 0);
    let t = other("magar", "Note the name", &["Terminate"], play);
    assert_eq!((t.has(&t.0.pl[0].gy, "Breach the Multiverse"), t.has(&t.0.pl[0].gy, "Terminate")), (1, 0));
}
#[test]
fn the_person_may_decline_the_copy() {
    let t = other("magar", "Cast a copy of Syphon Mind", &["No"], |t| {
        let id = t.note("Syphon Mind");
        t.library(0, &["Swamp"; 40]);
        for p in 1..4 { t.hand(p, "Mountain") }
        t.hit(&[(id, 1)]);
    });
    assert_eq!((t.life(1), t.0.pl[0].hand.len()), (37, 0));
}
#[test]
fn a_copy_doesnt_rebound() {
    let mut t = m();
    let id = t.note("Fevered Suspicion");
    for p in 1..4 { t.library(p, &["Mountain", "Lightning Bolt", "Mountain"]) }
    t.hit(&[(id, 1)]);
    // three Bolts; both the lands and the spells are gone from the libraries
    assert_eq!((1..4).map(|p| t.0.pl[p].library.len()).sum::<usize>(), 3);
    assert_eq!((1..4).map(|p| t.life(p)).sum::<i32>(), 120 - 3 - 9);
    assert!(t.0.pl[0].exile.is_empty());
}
#[test]
fn additional_costs_of_a_free_copy_are_paid() {
    // Big Score: discard a card. With an empty hand the copy can't be cast
    for n in [0, 1] {
        let mut t = m();
        let id = t.note("Big Score");
        t.library(0, &["Swamp"; 40]);
        for _ in 0..n { t.hand(0, "Mountain") }
        t.hit(&[(id, 1)]);
        assert_eq!((t.n(0, "Treasure"), t.0.pl[0].hand.len(), t.0.pl[0].gy.len()), (2 * n, 2 * n, n), "{n} in hand");
    }
}

// ---- Savage Beating
fn beat(t: &mut T, wear: &str) -> u32 {
    let id = t.note(BEATING);
    if !wear.is_empty() { t.wear(wear, id); }
    id
}
#[test]
fn the_beating_goes_on_until_everybody_is_dead() {
    for w in [CLOAK, "Thieves' Tools"] {
        let mut t = m();
        let id = beat(&mut t, w);
        for p in 1..4 { t.put(p, "Dragonlord's Servant", 2); }
        t.hit(&[(id, 1)]);
        assert!(t.0.over && t.0.pl[0].alive, "{w}: {:?}", (1..4).map(|p| t.life(p)).collect::<Vec<_>>());
    }
}
#[test]
fn without_a_way_past_the_blockers_it_ends() {
    let mut t = m();
    let id = beat(&mut t, "");
    for p in 1..4 { t.put(p, "Wall of Omens", 2); }
    t.hit(&[(id, 1)]);
    assert!(!t.0.over && t.0.extra_combat == 0);
}
#[test]
fn a_removal_spell_ends_it() {
    // the Tools hide the creature but don't protect it: somebody bolts it, it is exiled and no further combat comes
    let mut t = m();
    let id = beat(&mut t, "Thieves' Tools");
    t.put(1, "Mountain", 1);
    t.hand(1, "Lightning Bolt");
    t.hit(&[(id, 1)]);
    assert!(!t.0.over && t.gone(0, BEATING) == 1 && t.n(0, NOTED) == 0, "{:?}", t.life(1));
}
#[test]
fn a_counterspell_stops_one_copy() {
    let mut t = m();
    let id = beat(&mut t, CLOAK);
    t.put(1, "Island", 2);
    t.hand(1, "Counterspell");
    t.hit(&[(id, 1)]);
    // the copy is countered: no other combat this turn, but the creature is still there for the next
    assert_eq!((t.0.over, t.0.pl[1].hand.len(), t.n(0, NOTED), t.gone(0, BEATING)), (false, 0, 1, 0));
}
#[test]
fn it_is_blocked_if_that_is_possible() {
    let mut t = m();
    let id = beat(&mut t, "");
    t.put(1, "Dragonlord's Servant", 1); // 1/3
    let mut b = vec![(id, 1, vec![])];
    let i = t.0.idx(id).unwrap();
    t.0.bf[i].attacking = Some(1);
    t.0.choose_blocks(1, &mut b);
    assert_eq!(b[0].2.len(), 1);
    // and everybody sees which card it is
    assert!(t.0.snap().bf.iter().any(|x| x.0 == id && x.1 == t.c(BEATING)));
}
#[test]
fn the_mana_for_the_entwine_makes_it_stronger() {
    let run = |lands: usize| {
        let mut t = m();
        let id = beat(&mut t, "");
        for m in t.0.bf.iter_mut().filter(|m| m.types & LAND != 0) { m.tapped = true }
        t.br(lands);
        t.0.phase = Phase::Combat;
        let c = t.c(BEATING);
        t.0.cast_free(0, c, 0, After::Nowhere, false, false);
        (t.0.extra_combat, t.0.bf[t.0.idx(id).unwrap()].tkw & DOUBLE != 0, t.0.bf.iter().filter(|m| m.types & LAND != 0 && !m.tapped).count())
    };
    assert_eq!(run(0), (1, false, 0));
    assert_eq!(run(2), (1, true, 2));
}
#[test]
fn from_hand_only_in_ones_own_combat() {
    let mut t = m();
    t.br(4);
    t.hand(0, BEATING);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    let a = t.put(0, "Scourge of Valkas", 1);
    t.0.pl[1].life = 6;
    t.hit(&[(a, 1)]);
    // 4 damage, and with the Beating at least another 4
    assert!(!t.0.pl[1].alive && t.0.pl[0].hand.is_empty());
}
#[test]
fn the_person_chooses_the_mode() {
    let t = other("magar", "Choose one", &["double strike"], |t| {
        let id = beat(t, CLOAK);
        for m in t.0.bf.iter_mut().filter(|m| m.types & LAND != 0) { m.tapped = true }
        t.hit(&[(id, 1)]);
    });
    assert!(!t.0.over && t.life(1) < 40);
}

// ---- when to note
#[test]
fn the_name_is_noted_at_the_end_of_the_turn_before() {
    let setup = |anger: bool| {
        let mut t = m();
        let id = t.put(0, "Magar of the Magic Strings", 1);
        let i = t.0.idx(id).unwrap();
        t.0.bf[i].tapped = true;
        t.br(3);
        t.grave(0, &["Breach the Multiverse"]);
        if anger { t.grave(0, &["Anger"]); t.0.refresh() }
        t
    };
    let mut t = setup(false);
    let a = Action::Ability(t.0.bf.iter().find(|x| x.card == t.c("Magar of the Magic Strings")).unwrap().id, 0, 0);
    assert!(t.0.notes_later(a));
    // the player before us ends its turn
    t.0.active = 3;
    t.0.begin_turn();
    t.0.finish_turn();
    assert_eq!(t.n(0, NOTED), 1);
    let t = setup(true);
    assert!(!t.0.notes_later(a));
}

// ---- evasion
#[test]
fn the_tools_hide_only_what_is_small() {
    let mut t = m();
    let id = t.put(0, "Dragonlord's Servant", 1);
    let e = t.wear("Thieves' Tools", id);
    assert!(t.at(id).kw & UNBLOCKABLE != 0);
    let i = t.0.idx(id).unwrap();
    t.0.bf[i].tp = 5;
    t.0.refresh();
    assert!(t.at(id).kw & UNBLOCKABLE == 0);
    assert!(t.0.idx(e).is_some());
}
#[test]
fn filth_walks_through_swamps() {
    let mut t = m();
    let id = t.put(0, "Dragonlord's Servant", 1);
    t.grave(0, &["Filth"]);
    let b = t.put(1, "Dragonlord's Servant", 1);
    t.0.refresh();
    assert!(t.at(id).kw & SWAMPWALK == 0);
    t.put(0, "Swamp", 1);
    t.0.refresh();
    assert!(t.0.may_block(t.at(b), t.at(id)));
    t.put(1, "Geothermal Bog", 1);
    assert!(!t.0.may_block(t.at(b), t.at(id)));
}
#[test]
fn the_key_opens_and_draws() {
    let mut t = m();
    let k = t.put(0, "Key to the City", 1);
    let id = t.put(0, "Scourge of Valkas", 1);
    t.br(2);
    t.hand(0, "Swamp");
    t.0.act(0, Action::Ability(k, 0, 0));
    assert!(t.at(id).kw & UNBLOCKABLE != 0 && t.0.pl[0].hand.is_empty() && t.at(k).tapped);
    t.library(0, &["Swamp"; 40]);
    t.turn_of(0);
    // the turn's card and the Key's, for {2}
    assert_eq!((t.0.pl[0].hand.len(), t.at(k).tapped), (2, false));
}

// ---- the big spells
#[test]
fn rise_takes_every_graveyard() {
    let mut t = m();
    t.br(5);
    for p in 0..4 { t.grave(p, &["Dragonlord's Servant", "Lightning Bolt"]) }
    t.hand(0, "Rise of the Dark Realms");
    t.cast(0);
    assert_eq!((t.n(0, "Dragonlord's Servant"), t.0.pl[1].gy.len(), t.0.pl[0].gy.len()), (4, 1, 2));
}
#[test]
fn breach_mills_and_takes_one_each() {
    let mut t = m();
    t.br(4);
    for p in 0..4 {
        let mut v = vec!["Mountain"; 12];
        v[3] = "Scourge of Valkas";
        t.library(p, &v);
    }
    t.grave(2, &["Dragonlord's Servant"]);
    t.hand(0, "Breach the Multiverse");
    t.cast(0);
    assert_eq!((t.n(0, "Scourge of Valkas"), t.0.pl[1].library.len(), t.has(&t.0.pl[2].gy, "Dragonlord's Servant")), (4, 2, 1));
}
#[test]
fn garruks_wake_and_plague_wind_spare_their_own() {
    for s in ["In Garruk's Wake", "Plague Wind"] {
        let mut t = m();
        t.br(5);
        for p in 0..4 { t.put(p, "Dragonlord's Servant", 1); }
        t.hand(0, s);
        t.cast(0);
        assert_eq!((0..4).map(|p| t.n(p, "Dragonlord's Servant")).collect::<Vec<_>>(), [1, 0, 0, 0]);
    }
}
#[test]
fn a_terminated_creature_doesnt_regenerate() {
    for (s, n) in [("Terminate", 0), ("Bedevil", 1)] {
        let mut t = m();
        t.br(3);
        let id = t.put(1, "Dragonlord's Servant", 1);
        let i = t.0.idx(id).unwrap();
        t.0.bf[i].shield = 1;
        t.hand(0, s);
        t.cast(0);
        assert_eq!(t.n(1, "Dragonlord's Servant"), n, "{s}");
    }
}
#[test]
fn cascade_twice_and_the_damage_counts_what_was_cast() {
    let mut t = m();
    t.br(4);
    for p in 1..4 { t.put(p, "Scourge of Valkas", 1); } // 4/4
    let id = t.put(3, "Dragonlord's Servant", 1);
    // Rise (9) and the lands are passed over, Terminate (2) and Syphon Mind (4) are cast: 6 damage
    t.library(0, &["Swamp", "Rise of the Dark Realms", "Skull Rend", "Mountain", "Syphon Mind", "Swamp", "Swamp", "Swamp"]);
    t.hand(0, "Call Forth the Tempest");
    t.cast(0);
    assert_eq!((t.life(1), t.has(&t.0.pl[0].gy, "Skull Rend"), t.has(&t.0.pl[0].gy, "Syphon Mind")), (38, 1, 1));
    assert_eq!((1..4).map(|p| t.n(p, "Scourge of Valkas")).sum::<usize>(), 0);
    assert!(t.0.idx(id).is_none());
    assert_eq!(t.has(&t.0.pl[0].library, "Rise of the Dark Realms"), 1);
}
#[test]
fn the_eruption_storms() {
    let mut t = m();
    t.br(5);
    t.hand(0, "Terminate");
    t.put(1, "Dragonlord's Servant", 1);
    t.cast(0);
    t.hand(0, "Elemental Eruption");
    t.cast(0);
    assert_eq!(t.n(0, "Dragon Elemental 4/4"), 2);
}
#[test]
fn din_counts_its_own_token() {
    let mut t = m();
    t.br(4);
    t.put(1, "Dragonlord's Servant", 3);
    t.put(1, "Mountain", 3);
    for p in 2..4 { t.0.pl[p].alive = false }
    t.hand(0, "Din of the Fireherd");
    t.cast(0);
    assert_eq!((t.n(0, "Elemental 5/5 (black and red)"), t.n(1, "Dragonlord's Servant"), t.n(1, "Mountain")), (1, 2, 2));
}
#[test]
fn the_mara_lets_the_opponents_choose() {
    let mut t = m();
    t.br(2);
    for p in 1..4 { t.library(p, &["Mountain", "Lightning Bolt", "Mountain", "Mountain", "Mountain"]) }
    t.0.pl[3].life = 1; // it won't take damage
    t.hand(0, "Ensnared by the Mara");
    t.cast(0);
    for p in 1..4 { assert!(matches!(t.0.pl[p].library.len(), 1 | 3)) }
    assert_eq!(t.0.pl[3].library.len(), 3);
}
#[test]
fn blood_costs_less_for_the_dead() {
    let mut t = m();
    t.br(4);
    t.library(0, &["Swamp"; 12]);
    t.hand(0, "Blood for the Blood God!");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    for p in 1..4 {
        let id = t.put(p, "Dragonlord's Servant", 1);
        t.0.leave(t.0.idx(id).unwrap(), How::Destroy);
    }
    assert_eq!(t.0.deaths, 3);
    t.hand(0, "Swamp");
    t.cast(0);
    assert_eq!((t.0.pl[0].hand.len(), t.life(1), t.life(3), t.gone(0, "Blood for the Blood God!")), (8, 32, 32, 1));
}
#[test]
fn the_dragon_steals_artifacts() {
    let mut t = m();
    let id = t.put(0, "Dragon 6/6 (black and red)", 1);
    t.put(1, "Sol Ring", 1);
    t.hit(&[(id, 1)]);
    assert_eq!((t.n(0, "Sol Ring"), t.n(1, "Sol Ring")), (1, 0));
}

// ---- small spells, discards
#[test]
fn the_monument_sees_each_discard_three_ways() {
    let mut t = m();
    t.put(0, "Monument to Endurance", 1);
    t.library(0, &["Swamp"; 40]);
    for _ in 0..4 { t.hand(0, "Mountain") }
    for _ in 0..4 { t.0.discard_worst(0); t.0.settle() }
    // card, Treasure and 3 life, the fourth does nothing
    assert_eq!((t.0.pl[0].hand.len(), t.n(0, "Treasure"), t.life(1), t.life(2)), (1, 1, 37, 37));
    t.hand(1, "Mountain");
    t.0.discard_worst(1);
    t.0.settle();
    assert_eq!(t.life(1), 37);
}
#[test]
fn grab_the_prize_looks_at_the_card() {
    for (card, l) in [("Mountain", 40), ("Rise of the Dark Realms", 38)] {
        let mut t = m();
        t.br(1);
        t.library(0, &["Swamp"; 40]);
        t.hand(0, "Grab the Prize");
        t.hand(0, card);
        t.cast(0);
        assert_eq!((t.life(1), t.0.pl[0].hand.len()), (l, 2), "{card}");
    }
}
#[test]
fn kolaghan_does_two_things() {
    let mut t = m();
    t.br(2);
    t.grave(0, &["Vile Entomber"]);
    t.put(1, "Sol Ring", 1);
    t.hand(0, "Kolaghan's Command");
    t.cast(0);
    let did = (t.0.pl[0].hand.len() == 1) as i32 + (t.n(1, "Sol Ring") == 0) as i32 + (1..4).any(|p| t.life(p) == 38) as i32;
    assert_eq!(did, 2);
    let t = other("magar", "Choose two", &["2 damage", "artifact"], |t| {
        t.br(2);
        t.grave(0, &["Vile Entomber"]);
        t.put(1, "Sol Ring", 1);
        t.hand(0, "Kolaghan's Command");
        t.cast(0);
    });
    assert_eq!((t.0.pl[0].hand.len(), t.n(1, "Sol Ring")), (0, 0));
}
#[test]
fn searches_into_the_graveyard() {
    // with a way past the blockers the Beating is what it looks for
    let mut t = m();
    t.put(0, "Magar of the Magic Strings", 1);
    t.put(0, CLOAK, 1);
    t.br(3);
    t.library(0, &["Swamp", "Terminate", BEATING, "Ransack the Lab", "Mountain", "Swamp"]);
    t.hand(0, "Unmarked Grave");
    t.cast(0);
    assert_eq!(t.has(&t.0.pl[0].gy, BEATING), 1);
    let t = other("magar", "into your graveyard", &["Terminate"], |t| {
        t.put(0, "Magar of the Magic Strings", 1);
        t.br(3);
        t.library(0, &["Swamp", "Terminate", BEATING, "Ransack the Lab", "Mountain", "Swamp"]);
        t.hand(0, "Final Parting");
        t.cast(0);
    });
    assert_eq!((t.has(&t.0.pl[0].gy, "Terminate"), t.0.pl[0].hand.len(), t.0.pl[0].library.len()), (1, 1, 4));
}
#[test]
fn ransack_keeps_one() {
    let mut t = m();
    t.br(1);
    t.library(0, &["Terminate", "Breach the Multiverse", "Swamp", "Swamp"]);
    t.hand(0, "Ransack the Lab");
    t.cast(0);
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].gy.len(), t.0.pl[0].library.len()), (1, 3, 1));
}
#[test]
fn robbery_takes_a_land_or_a_card() {
    let play = |t: &mut T| {
        t.br(1);
        t.library(0, &["Swamp"; 40]);
        t.hand(0, "Highway Robbery");
        t.hand(0, "Mountain");
        t.cast(0);
    };
    let t = other("magar", "Give up something", &["Sacrifice"], play);
    assert_eq!((t.0.pl[0].hand.len(), t.0.bf.len()), (3, 1));
}
#[test]
fn the_brew_with_a_fish() {
    let mut t = m();
    t.br(1);
    t.library(0, &["Swamp"; 40]);
    t.hand(0, "Sazacap's Brew");
    t.hand(0, "Mountain");
    t.cast(1);
    assert_eq!(((1..4).map(|p| t.n(p, "Fish 1/1")).sum::<usize>(), t.0.pl[0].hand.len()), (1, 2));
}
#[test]
fn fomo_untaps_and_fights_again_once_a_turn() {
    let mut t = m();
    let f = t.put(0, "Fear of Missing Out", 1);
    t.grave(0, &["Swamp", "Terminate", "Vile Entomber", "Highway Robbery"]);
    t.hit(&[(f, 1)]);
    // instant, sorcery, creature, land: two combats, not three
    assert_eq!((1..4).map(|p| t.life(p)).sum::<i32>(), 120 - 4);
}
#[test]
fn onyx() {
    let mut t = m();
    let o = t.put(0, "Professor Onyx", 1);
    t.put(1, "Dragonlord's Servant", 1);
    t.put(1, "Scourge of Valkas", 1);
    t.br(2);
    t.hand(0, "Terminate");
    t.cast(0);
    assert_eq!((t.life(0), t.life(1), t.life(3)), (42, 38, 38));
    t.put(2, "Scourge of Valkas", 1);
    t.put(2, "Dragonlord's Servant", 1);
    t.0.act(0, Action::Ability(o, 1, 0));
    assert_eq!((t.n(2, "Scourge of Valkas"), t.n(2, "Dragonlord's Servant")), (0, 1));
    let mut t = m();
    let o = t.put(0, "Professor Onyx", 1);
    let i = t.0.idx(o).unwrap();
    t.0.bf[i].charge = 9;
    t.0.act(0, Action::Ability(o, 2, 0));
    // nothing in hand: seven times 3
    assert_eq!((t.life(1), t.life(2)), (19, 19));
}
#[test]
fn wrong_lands() {
    let mut t = m();
    t.put(0, "Blazemire Verge", 1);
    let red = Cost { c: [0, 0, 0, 1, 0], ..Cost::default() };
    assert!(!t.0.can_pay(0, &red, None, 0));
    t.put(0, "Geothermal Bog", 1);
    let i = t.0.bf.iter().position(|m| m.card == t.c("Geothermal Bog")).unwrap();
    t.0.bf[i].tapped = true;
    assert!(t.0.can_pay(0, &red, None, 0));
}
#[test]
fn games_are_sound() {
    conserved(["magar", "giada", "ghalta", "lathliss"], 0..25);
    conserved(["magar", "zaffai", "brago", "sai"], 40..55);
}
#[test]
fn the_hint_does_not_carry_the_greaves_to_and_fro() {
    // free to move, and a little better on either of them every time: the suggestions once never ended
    let mut t = m();
    let ids: Vec<u32> = ["Plague Wind", BEATING].map(|c| t.note(c)).to_vec();
    t.put(0, "Lightning Greaves", 1);
    let mut h = crate::human::Human::new(0, vec![]);
    h.auto = Some((crate::human::Auto::Hints, vec![]));
    t.0.human = Some(Box::new(h));
    (t.0.log, t.0.snaps) = (Some(vec![]), Some(vec![]));
    for i in ids { let i = t.0.idx(i).unwrap(); t.0.bf[i].sick = true }
    t.0.main_phase();
    let log = t.0.log.take().unwrap();
    assert!(log.iter().filter(|l| l.contains("equip Lightning Greaves")).count() <= 3, "{log:?}");
}
#[test]
fn a_noted_creature_that_is_gone_still_casts_its_copy() {
    // back to hand (Dissipation Field), destroyed (No Mercy), or dead by a blocker while it tramples over
    for what in ["Dissipation Field", "No Mercy", ""] {
        let mut t = m();
        let id = t.note("Syphon Mind");
        t.library(0, &["Swamp"; 40]);
        for p in 1..4 { t.hand(p, "Mountain") }
        let cards = t.0.pl[0].hand.len();
        t.0.phase = Phase::Combat;
        let i = t.0.idx(id).unwrap();
        t.0.bf[i].attacking = Some(1);
        let mut by = vec![];
        if what.is_empty() {
            t.0.bf[i].tkw |= TRAMPLE;
            t.0.bf[i].tp = 6;
            by.push(t.put(1, "Palladium Myr", 1));
            by.push(t.put(1, "Palladium Myr", 1));
        } else { t.put(1, what, 1); }
        t.0.refresh();
        t.0.combat_damage(&[(id, 1, by)]);
        assert!(t.0.idx(id).is_none(), "{what}");
        assert_eq!((t.0.pl[0].hand.len() - cards, t.gone(0, "Syphon Mind")), (3, 1), "{what}");
    }
}
#[test]
fn only_the_first_searches_of_a_turn_are_played_out() {
    let mut t = m();
    for p in 0..4 { t.library(p, &["Swamp"; 40]) }
    let n = std::cell::Cell::new(0);
    let look = |t: &mut T| { n.set(0); t.0.far_choice(0, 2, &|_, k| k as f32, &|_, _| n.set(n.get() + 1)); n.get() > 0 };
    assert_eq!([0; 5].map(|_| look(&mut t)), [true, true, true, false, false]);
    t.0.turn += 1;
    assert!(look(&mut t), "a new turn");
}
#[test]
fn a_trial_casts_only_so_many_noted_spells() {
    let mut t = m();
    for p in 0..4 { t.library(p, &["Swamp"; 60]) }
    let ids: Vec<u32> = (0..10).map(|_| t.note("Syphon Mind")).collect();
    let cast = |g: &mut Game| {
        g.phase = Phase::Combat;
        let n = g.pl[0].library.len();
        for p in 1..4 { g.pl[p].hand = vec![0; 20] }
        for &id in &ids { let i = g.idx(id).unwrap(); g.bf[i].attacking = Some(1) }
        g.combat_damage(&ids.iter().map(|&id| (id, 1, vec![])).collect::<Vec<_>>());
        (n - g.pl[0].library.len()) / 3
    };
    let mut trial = t.0.probe();
    assert_eq!(cast(&mut trial), 9);
    assert_eq!(cast(&mut t.0.probe()), 9, "each trial anew");
    assert_eq!(cast(&mut t.0.probe().probe()), 3);
    assert_eq!(cast(&mut t.0), 10, "the game itself casts them all");
}
#[test]
fn savage_beating_noted_with_haste_and_a_way_wins_this_turn() {
    // three to note it, one for haste, a card for the way past the blockers
    for (lands, wins) in [(2, true), (1, false)] {
        let mut t = m();
        t.0.pl[0].cmd_zone = false;
        for n in ["Magar of the Magic Strings", "Key to the City", "Bitter Reunion"] { t.put(0, n, 1); }
        t.br(lands);
        t.grave(0, &[BEATING]);
        t.hand(0, "Swamp");
        t.0.pl[0].land_drops = 0;
        t.0.main_phase();
        if !t.0.over { t.0.phase = Phase::Combat; t.0.combats(None) }
        assert_eq!(t.0.over && t.0.pl[0].alive, wins, "{lands}");
    }
}
#[test]
fn the_mana_to_note_savage_beating_is_kept() {
    // no haste: it is noted in the end step before the next turn, and until then its mana buys nothing else
    let mut t = m();
    t.0.pl[0].cmd_zone = false;
    t.put(0, "Magar of the Magic Strings", 1);
    t.put(0, CLOAK, 1);
    t.br(2);
    t.grave(0, &[BEATING]);
    t.hand(0, "Monument to Endurance");
    t.0.phase = Phase::Main2;
    t.0.main_phase();
    assert!(t.0.mana_available(0) >= 3 && t.0.pl[0].hand.len() == 1);
}
#[test]
fn a_name_is_noted_in_response_to_removal() {
    let mut t = m();
    t.0.pl[0].cmd_zone = false;
    t.put(0, "Magar of the Magic Strings", 1);
    t.br(2);
    t.grave(0, &["Rise of the Dark Realms"]);
    t.put(1, "Swamp", 2);
    t.hand(1, "Terminate");
    t.put(1, "Mountain", 1);
    t.0.active = 1;
    let k = t.0.pl[1].hand.len() - 1;
    let a = t.0.actions(1, false).into_iter().find(|a| matches!(a, Action::Cast(From::Hand(h), _) if *h == k)).unwrap();
    t.0.act(1, a);
    t.0.settle();
    assert_eq!((t.n(0, "Magar of the Magic Strings"), t.n(0, NOTED)), (0, 1));
}

// ---- answers and limits
#[test]
fn a_name_is_noted_before_the_commander_is_taken() {
    let mut t = m();
    let id = t.put(0, "Magar of the Magic Strings", 1);
    t.grave(0, &["Syphon Mind"]);
    t.br(2);
    // for good: in response, with the mana that is there
    assert!(t.0.before_theft(id, 1, false));
    let i = t.0.idx(id).unwrap();
    t.0.take_control(i, 1);
    assert_eq!((t.n(0, NOTED), t.0.pl[0].gy.len(), t.at(id).ctrl), (1, 0, 1));
}
#[test]
fn who_is_sacrificed_in_response_is_not_taken() {
    let mut t = m();
    let id = t.put(1, "Rotting Regisaur", 1);
    t.put(1, "Spawning Pit", 1);
    assert!(!t.0.before_theft(id, 0, false));
    assert_eq!((t.n(0, "Rotting Regisaur"), t.n(1, "Rotting Regisaur")), (0, 0));
    // for a turn only: it comes back, so it stays
    let id = t.put(1, "Rotting Regisaur", 1);
    assert!(t.0.before_theft(id, 0, true));
}
#[test]
fn under_rule_of_law_the_copy_is_the_one_spell() {
    let mut t = m();
    let id = t.note("Syphon Mind");
    t.wear(CLOAK, id);
    t.library(0, &["Swamp"; 40]);
    t.br(3);
    t.hand(0, "Grab the Prize");
    t.0.phase = Phase::Main1;
    let cast = Action::Cast(From::Hand(0), 0);
    assert!(!t.0.waits(0, cast));
    t.put(1, "Rule of Law", 1);
    t.0.refresh();
    assert!(t.0.waits(0, cast));
    // after the attack the card from the hand may still be that spell
    t.0.phase = Phase::Main2;
    assert!(!t.0.waits(0, cast));
}
#[test]
fn an_equipment_does_not_go_to_and_fro() {
    let mut t = m();
    let id = t.note("Syphon Mind");
    t.wear("Lightning Greaves", id);
    t.put(0, "Magar of the Magic Strings", 1);
    t.0.log = Some(vec![]);
    t.0.phase = Phase::Main1;
    t.0.main_phase();
    assert!(t.0.log.as_ref().unwrap().iter().filter(|l| l.contains("equip Lightning Greaves")).count() <= 3);
}

// ---- the pilot
/// Loyalty abilities wait for their controller's own main phase (606.3), whatever the card data says.
#[test]
fn loyalty_at_sorcery_speed() {
    let mut t = m();
    let o = t.put(0, "Professor Onyx", 1);
    let hers = |t: &T, instant: bool| t.0.actions(0, instant).iter().filter(|a| matches!(a, Action::Ability(id, ..) if *id == o)).count();
    t.0.active = 0;
    assert!(hers(&t, false) > 0);
    assert_eq!(hers(&t, true), 0);
    t.0.active = 1;
    assert_eq!(hers(&t, true), 0);
}
/// A piece that a combo wants in the graveyard isn't held back from a discard: it goes before an ordinary card.
#[test]
fn beating_is_discarded() {
    let mut t = m();
    t.br(3);
    t.put(0, "Magar of the Magic Strings", 1);
    t.put(0, CLOAK, 1);
    for n in ["Terminate", BEATING, "Rakdos Signet"] { t.hand(0, n); }
    let k = t.0.worst_card(0).unwrap();
    assert!(t.c(BEATING) == t.0.pl[0].hand[k]);
}
