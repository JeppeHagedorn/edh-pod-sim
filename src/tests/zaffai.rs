//! Zaffai's deck: copies, casting for free, suspend, delve, planeswalkers.
use super::*;

const E4: &str = "Elemental 4/4";
const MASTER: &str = "Elemental Masterpiece"; // {5}{U}{R}: two 4/4s

fn z() -> T {
    T::of("zaffai")
}
impl T {
    /// n blue and n red mana
    fn mana(&mut self, n: usize) {
        self.put(0, "Island", n);
        self.put(0, "Mountain", n);
    }
    fn grave(&mut self, p: u8, names: &[&str]) {
        for n in names { let c = self.c(n); self.0.pl[p as usize].gy.push(c) }
    }
    /// the library, top card first
    fn library(&mut self, p: u8, names: &[&str]) {
        self.0.pl[p as usize].library = names.iter().rev().map(|n| self.c(n)).collect();
    }
    fn has(&self, cards: &[CardId], name: &str) -> usize {
        cards.iter().filter(|&&c| c == self.c(name)).count()
    }
    fn at(&self, id: u32) -> &Perm {
        &self.0.bf[self.0.idx(id).unwrap()]
    }
    /// the next turn of player p, up to the main phase
    fn turn_of(&mut self, p: u8) {
        self.0.active = p;
        self.0.begin_turn();
    }
}

#[test]
fn zaffai_looks_at_the_mana_value() {
    let mut t = z();
    t.put(0, "Zaffai, Thunder Conductor", 1);
    t.mana(8);
    t.hand(0, "Seething Song"); // 3
    t.cast(0);
    assert_eq!(t.n(0, E4), 0);
    t.hand(0, MASTER); // 7
    t.cast(0);
    assert_eq!(t.n(0, E4), 3);
    // 10, whatever was paid: Octavia isn't an instant or sorcery, Apex of Power is
    let mut t = z();
    t.put(0, "Zaffai, Thunder Conductor", 1);
    t.mana(6);
    t.hand(0, "Apex of Power");
    t.cast(0);
    assert_eq!(t.n(0, E4), 1);
    assert_eq!((1..4).map(|p| t.life(p)).sum::<i32>(), 110);
}
#[test]
fn x_counts_for_the_mana_value() {
    for (x, n) in [(2, 0), (3, 1)] {
        let mut t = z();
        t.put(0, "Zaffai, Thunder Conductor", 1);
        t.mana(4);
        t.library(0, &["Island"; 9]);
        t.hand(0, "Epic Experiment"); // {X}{U}{R}
        t.cast(x);
        assert_eq!(t.n(0, E4), n, "X = {x}");
        assert_eq!(t.0.pl[0].gy.len(), x as usize + 1);
    }
}
#[test]
fn swarm_intelligence_copies_and_the_copy_triggers_magecraft_only() {
    let mut t = z();
    t.put(0, "Zaffai, Thunder Conductor", 1);
    t.put(0, "Swarm Intelligence", 1);
    t.put(0, "Talrand, Sky Summoner", 1);
    t.mana(4);
    t.hand(0, MASTER);
    t.cast(0);
    // cast and copy: 2 tokens each, and Zaffai twice; Talrand sees the cast only
    assert_eq!(t.n(0, E4), 6);
    assert_eq!(t.n(0, "Drake 2/2"), 1);
    assert_eq!(t.0.pl[0].gy.len(), 1);
    // the copy has the same X: two spells out of the top four, not two and none
    let mut t = z();
    t.put(0, "Swarm Intelligence", 1);
    t.mana(3);
    t.library(0, &["Seething Song", "Island", "Elemental Masterpiece", "Seething Song", "Island", "Island", "Island", "Island", "Island", "Island", "Island", "Island", "Island", "Island", "Island", "Island"]);
    t.hand(0, "Epic Experiment");
    t.cast(4);
    assert_eq!(t.0.pl[0].library.len(), 8);
}
#[test]
fn veyran_doubles_triggers_of_its_controllers_permanents() {
    let mut t = z();
    t.put(0, "Zaffai, Thunder Conductor", 1);
    let v = t.put(0, "Veyran, Voice of Duality", 1);
    t.put(0, "Storm-Kiln Artist", 1);
    t.mana(4);
    t.hand(0, MASTER);
    t.cast(0);
    assert_eq!((t.n(0, E4), t.n(0, "Treasure"), t.pt(v)), (4, 2, (4, 4)));
    // a creature spell isn't doubled
    t.hand(0, "Sol Ring");
    t.cast(0);
    assert_eq!(t.pt(v), (4, 4));
}
#[test]
fn storm_counts_the_spells_cast_before() {
    let mut t = z();
    t.mana(6);
    t.library(0, &["Octavia, Living Thesis", "Swarm Intelligence", "Etali, Primal Storm", "Island", "Island"]);
    t.hand(0, "Sol Ring");
    t.cast(0);
    t.hand(0, "Serum Visions"); // draws one, scries two
    t.cast(0);
    let lib = t.0.pl[0].library.len();
    let i = t.0.pl[0].hand.len();
    t.hand(0, "Mind's Desire");
    t.0.act(0, Action::Cast(From::Hand(i), 0));
    assert_eq!(t.0.pl[0].library.len(), lib - 3);
    assert_eq!(t.0.pl[0].exile.len(), 3);
    // no mana left: only free ones can be cast
    for m in &mut t.0.bf { m.tapped = true }
    let k = t.0.pl[0].exile.iter().position(|e| t.0.def(e.card).types & LAND == 0).unwrap();
    assert!(t.0.legal(0, Action::Cast(From::Exile(k), 0)));
    t.0.act(0, Action::Cast(From::Exile(k), 0));
    assert_eq!(t.0.pl[0].exile.len(), 2);
}
#[test]
fn goggles_mana_copies_a_red_instant_or_sorcery() {
    let mut t = z();
    let g = t.put(0, "Pyromancer's Goggles", 1);
    t.put(0, "Mountain", 5);
    t.hand(0, "Seething Song");
    t.cast(0);
    assert!(t.at(g).tapped);
    assert_eq!(t.0.pl[0].pool[3], 10);
    // not a blue one, nor a creature
    let mut t = z();
    let g = t.put(0, "Pyromancer's Goggles", 1);
    t.put(0, "Mountain", 1);
    t.put(0, "Island", 5);
    t.hand(0, "Inspiring Refrain"); // {4}{U}{U}
    t.cast(0);
    assert!(!t.at(g).tapped);
    assert_eq!(t.0.pl[0].hand.len(), 2);
}
#[test]
fn flash_creatures_wait_for_a_spell_to_copy() {
    let mut t = z();
    t.mana(5);
    t.hand(0, "Dualcaster Mage");
    assert!(t.0.actions(0, false).iter().all(|a| !matches!(a, Action::Cast(From::Hand(_), _))));
    t.0.pl[0].hand.clear();
    t.hand(0, MASTER);
    t.hand(0, "Dualcaster Mage");
    t.cast(0);
    assert_eq!((t.n(0, E4), t.n(0, "Dualcaster Mage")), (4, 1));
    // Naru Meha: the same, and other Wizards get +1/+1
    let mut t = z();
    let d = t.put(0, "Dualcaster Mage", 1);
    t.mana(6);
    t.hand(0, MASTER);
    t.hand(0, "Naru Meha, Master Wizard");
    t.cast(0);
    assert_eq!((t.n(0, E4), t.pt(d)), (4, (3, 3)));
    // not enough mana for both
    let mut t = z();
    t.mana(4);
    t.hand(0, MASTER);
    t.hand(0, "Dualcaster Mage");
    t.cast(0);
    assert_eq!(t.n(0, E4), 2);
}
#[test]
fn dualcaster_mage_copies_an_opponents_spell() {
    let mut t = z();
    t.put(0, "Mountain", 3);
    t.put(1, "Mountain", 5);
    t.put(2, "Mountain", 7);
    for m in &mut t.0.bf { if m.ctrl == 2 { m.tapped = true } }
    let (a, b) = (t.put(1, "Dragon 5/5", 1), t.put(2, "Dragon 5/5", 1));
    t.hand(0, "Dualcaster Mage");
    t.hand(1, "Unexpected Windfall"); // discard a card; draw two, two Treasures
    t.hand(1, "Mountain");
    t.0.active = 1;
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert_eq!((t.n(0, "Treasure"), t.n(1, "Treasure"), t.0.pl[0].hand.len()), (2, 2, 2));
    assert!(t.0.idx(a).is_some() && t.0.idx(b).is_some());
}
#[test]
fn rootha_returns_to_hand_to_copy() {
    let mut t = z();
    t.put(0, "Rootha, Mercurial Artist", 1);
    t.mana(5);
    t.hand(0, MASTER);
    t.cast(0);
    assert_eq!((t.n(0, E4), t.n(0, "Rootha, Mercurial Artist"), t.untapped(0)), (4, 0, 5)); // 1 land and 4 tokens
    assert_eq!(t.has(&t.0.pl[0].hand, "Rootha, Mercurial Artist"), 1);
}
#[test]
fn radiant_performer_copies_for_each_other_target() {
    let mut t = z();
    t.mana(6);
    let l = t.put(1, "Lathliss, Dragon Queen", 1); // 6/6
    let d = [1, 1, 1, 2, 2, 2, 3, 3, 3].map(|p| t.put(p, "Dragon 5/5", 1));
    let mine = t.put(0, "Rootha, Mercurial Artist", 1); // 1/4: not worth copying with here, and hit as well
    t.hand(0, "Fiery Fall"); // 6 mana: 5 damage to target creature
    t.hand(0, "Radiant Performer");
    t.cast(0);
    assert!(d.iter().all(|&d| t.0.idx(d).is_none()));
    assert!(t.0.idx(mine).is_none());
    assert_eq!(t.at(l).dmg, 5);
}
#[test]
fn suspend() {
    let mut t = z();
    t.put(0, "Island", 3);
    t.library(0, &["Island"; 30]);
    t.hand(0, "Inspiring Refrain");
    let a = Action::HandAbility(0, 0);
    assert!(t.0.actions(0, false).contains(&a) && !t.0.actions(0, true).contains(&a));
    t.0.act(0, a);
    assert_eq!(t.0.pl[0].suspended, vec![(t.c("Inspiring Refrain"), 3)]);
    for (n, k) in [(1, 2), (2, 1)] {
        t.turn_of(0);
        assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].suspended[0].1), (n, k));
    }
    // cast from exile, then exiled again with three counters
    t.put(0, "Zaffai, Thunder Conductor", 1);
    t.turn_of(0);
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].suspended[0].1, t.n(0, E4)), (5, 3, 1));
}
#[test]
fn rousing_refrain_mana_stays_all_turn() {
    let mut t = z();
    t.put(0, "Mountain", 5);
    for _ in 0..4 { t.hand(2, "Mountain") }
    t.hand(0, "Rousing Refrain");
    t.cast(0);
    t.0.pl[0].pool[1] = 2; // this doesn't
    t.hit(&[]);
    assert_eq!(t.0.pl[0].pool, [0, 0, 0, 4, 0, 0]);
    t.hand(0, "Seething Song");
    t.cast(0);
    assert_eq!((t.0.pl[0].pool[3], t.0.pl[0].pool_stays), (6, 1));
    t.0.end_turn();
    assert_eq!(t.0.pl[0].pool[3], 0);
}
#[test]
fn delve_pays_generic_mana() {
    let mut t = z();
    t.put(0, "Island", 3);
    t.grave(0, &["Island", "Mountain", "Sol Ring", "Seething Song", "Etali, Primal Storm"]);
    t.hand(0, "Treasure Cruise"); // {7}{U}
    t.cast(0); // five cards and three lands
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].gy.len(), t.0.pl[0].gone.len()), (3, 1, 5));
    // {6}{U}{U}, never more than the generic part; the spells stay as long as they can
    let mut t = z();
    t.put(0, "Island", 2);
    t.grave(0, &["Serum Visions"; 3]);
    t.grave(0, &["Island"; 5]);
    t.hand(0, "Dig Through Time");
    t.cast(0);
    assert_eq!((t.0.pl[0].hand.len(), t.has(&t.0.pl[0].gy, "Serum Visions"), t.has(&t.0.pl[0].gy, "Island")), (2, 2, 0));
}
#[test]
fn retrace_discards_a_land() {
    let mut t = z();
    t.mana(4);
    t.grave(0, &["Call the Skybreaker"]);
    let a = Action::Cast(From::Gy(0), 0);
    assert!(!t.0.legal(0, a));
    t.hand(0, "Island");
    assert!(t.0.actions(0, false).iter().any(|a| matches!(a, Action::Cast(From::Gy(0), _))));
    t.0.act(0, a);
    assert_eq!((t.n(0, "Elemental 5/5"), t.0.pl[0].hand.len(), t.untapped(0)), (1, 0, 2)); // a land and the token
    assert_eq!(t.has(&t.0.pl[0].gy, "Call the Skybreaker"), 1);
}
#[test]
fn flashback_exiles_and_the_drake_counts_exile() {
    let mut t = z();
    t.mana(2);
    t.grave(0, &["Faithless Looting", "Seething Song", "Island"]);
    let d = t.put(0, "Crackling Drake", 1);
    assert_eq!(t.pt(d), (2, 4));
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    assert_eq!((t.untapped(0), t.has(&t.0.pl[0].gone, "Faithless Looting")), (2, 1)); // a land and the Drake
    let gy = t.0.pl[0].gy.iter().filter(|&&c| t.0.def(c).types & (INSTANT | SORCERY) != 0).count() as i32;
    assert_eq!(t.pt(d), (1 + gy, 4));
}
#[test]
fn jaya_ballard() {
    let mut t = z();
    t.put(0, "Mountain", 5);
    t.hand(0, "Jaya Ballard");
    t.cast(0);
    let j = t.0.bf.last().unwrap().id;
    assert_eq!(t.at(j).charge, 5);
    assert!(!t.0.legal(0, Action::Ability(j, 2, 0)));
    assert!(!t.0.actions(0, true).iter().any(|a| matches!(a, Action::Ability(..))));
    t.0.act(0, Action::Ability(j, 0, 0));
    assert_eq!((t.at(j).charge, t.0.pl[0].pool_spells), (6, 3));
    // once a turn; the mana is for instants and sorceries
    assert!(!t.0.legal(0, Action::Ability(j, 1, 0)));
    t.hand(0, "Humble Defector");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.0.pl[0].hand.clear();
    t.hand(0, "Seething Song");
    t.cast(0);
    assert_eq!((t.0.pl[0].pool_spells, t.0.pl[0].pool[3]), (0, 5));
    // -8: instants and sorceries from the graveyard, then exiled
    t.turn_of(0);
    let i = t.0.idx(j).unwrap();
    t.0.bf[i].charge = 8;
    t.0.act(0, Action::Ability(j, 2, 0));
    assert!(t.0.idx(j).is_none() && t.0.pl[0].emblem);
    t.0.pl[0].gy = vec![t.c("Seething Song"), t.c("Etali, Primal Storm")];
    t.put(0, "Mountain", 6);
    assert!(!t.0.legal(0, Action::Cast(From::Gy(1), 0)));
    t.0.act(0, Action::Cast(From::Gy(0), 0));
    assert_eq!((t.0.pl[0].gy.len(), t.has(&t.0.pl[0].gone, "Seething Song")), (1, 1));
}
#[test]
fn planeswalkers_can_be_attacked_and_burnt() {
    let mut t = z();
    let j = t.put(1, "Jaya Ballard", 1);
    let c = t.put(0, "Dragon 5/5", 1);
    t.0.pl[1].life = 40;
    t.hit(&[(c, 1)]);
    assert!(t.0.idx(j).is_none());
    assert_eq!(t.life(1), 40);
    assert_eq!(t.has(&t.0.pl[1].gy, "Jaya Ballard"), 1);
    // when it takes the player's last life, it goes for the player
    let mut t = z();
    t.put(1, "Jaya Ballard", 1);
    let c = t.put(0, "Dragon 5/5", 1);
    t.0.pl[1].life = 5;
    t.hit(&[(c, 1)]);
    assert!(!t.0.pl[1].alive);
    let mut t = z();
    let j = t.put(1, "Jaya Ballard", 1);
    let i = t.0.idx(j).unwrap();
    t.0.bf[i].charge = 3;
    t.put(0, "Mountain", 1);
    t.hand(0, "Lightning Bolt");
    t.cast(0);
    assert!(t.0.idx(j).is_none());
}
#[test]
fn living_lore() {
    let mut t = z();
    t.mana(2);
    t.grave(0, &["Seething Song", MASTER, "Etali, Primal Storm"]);
    t.hand(0, "Living Lore");
    t.cast(0);
    let l = t.0.bf.last().unwrap().id;
    assert_eq!((t.pt(l), t.0.pl[0].gy.len()), ((7, 7), 2));
    // two 4/4s and Zaffai's one are better than the 7/7
    t.put(0, "Zaffai, Thunder Conductor", 1);
    let i = t.0.idx(l).unwrap();
    t.0.bf[i].sick = false;
    t.hit(&[(l, 1)]);
    assert_eq!((t.life(1), t.0.idx(l), t.n(0, E4)), (33, None, 3));
    assert_eq!((t.has(&t.0.pl[0].gy, MASTER), t.has(&t.0.pl[0].gy, "Living Lore")), (1, 1));
    // nothing to exile: 0/0
    let mut t = z();
    t.mana(2);
    t.hand(0, "Living Lore");
    t.cast(0);
    assert_eq!(t.n(0, "Living Lore"), 0);
}
#[test]
fn sunbirds_invocation_only_from_hand() {
    let mut t = z();
    t.put(0, "Sunbird's Invocation", 1);
    t.mana(6);
    t.library(0, &["Island", "Sol Ring", "Swarm Intelligence", "Talrand, Sky Summoner", "Island", "Island", "Island"]);
    t.hand(0, "Talrand, Sky Summoner"); // four cards; the free Talrand would only replace this one
    t.library(0, &["Island", "Sol Ring", "Swarm Intelligence", "Erratic Cyclops", "Island", "Island", "Island"]);
    t.cast(0);
    // the 7-drop is too expensive; the free spell doesn't trigger it again
    assert_eq!((t.n(0, "Erratic Cyclops"), t.n(0, "Swarm Intelligence"), t.n(0, "Sol Ring")), (1, 0, 0));
    assert_eq!(t.0.pl[0].library.len(), 6);
    t.0.act(0, Action::Cast(From::Cmd, 0));
    assert_eq!(t.0.pl[0].library.len(), 6);
}
#[test]
fn creative_technique_demonstrates() {
    let mut t = z();
    t.put(0, "Mountain", 5);
    t.put(2, "Dragon 5/5", 3);
    t.put(3, "Dragon 5/5", 3);
    t.library(0, &["Sol Ring", "Mind Stone", "Island", "Hedron Archive"]);
    t.library(1, &["Mountain", "Dragonspeaker Shaman", "Mountain"]);
    t.hand(0, "Creative Technique");
    t.cast(0);
    let rocks = t.n(0, "Sol Ring") + t.n(0, "Mind Stone") + t.n(0, "Hedron Archive");
    assert_eq!((rocks, t.n(1, "Dragonspeaker Shaman")), (2, 1)); // player 1 has the weakest position
    assert_eq!((t.0.pl[0].library.len(), t.0.pl[1].library.len()), (2, 2));
}
#[test]
fn other_players_cards_go_back_to_their_owners() {
    let mut t = z();
    let e = t.put(0, "Etali, Primal Storm", 1);
    t.library(0, &["Island", "Island"]);
    t.library(1, &["Dragonspeaker Shaman", "Mountain"]);
    t.library(2, &["Mountain", "Mountain"]);
    t.library(3, &["Lightning Bolt", "Mountain"]);
    t.hit(&[(e, 1)]);
    let i = t.0.bf.iter().position(|m| m.card == t.c("Dragonspeaker Shaman")).unwrap();
    assert_eq!((t.0.bf[i].ctrl, t.0.bf[i].owner), (0, 1));
    t.0.bf[i].dmg = 9;
    t.0.settle();
    assert_eq!((t.0.pl[1].gy.len(), t.0.pl[3].gy.len(), t.0.pl[0].gy.len()), (1, 1, 0));
    assert_eq!((t.0.pl[2].gone.len(), t.0.pl[2].library.len()), (1, 1));
    // Diluvian Primordial's are exiled
    let mut t = z();
    t.mana(4);
    t.put(3, "Dragon 5/5", 1);
    t.grave(1, &["Lightning Bolt", "Mountain"]);
    t.grave(2, &["Mana Geyser"]);
    t.hand(0, "Diluvian Primordial");
    t.cast(0);
    assert_eq!((t.0.pl[1].gy.len(), t.has(&t.0.pl[1].gone, "Lightning Bolt")), (1, 1));
}
#[test]
fn dazzling_sphinx_casts_from_the_other_library() {
    let mut t = z();
    let s = t.put(0, "Dazzling Sphinx", 1);
    let d = t.put(2, "Dragonlord's Servant", 1);
    t.library(1, &["Mountain", "Shivan Devastator", "Lightning Bolt", "Mountain"]);
    t.hit(&[(s, 1)]);
    let _ = d;
    assert_eq!((t.0.pl[1].library.len(), t.has(&t.0.pl[1].gy, "Lightning Bolt")), (3, 1));
}
#[test]
fn goad() {
    let mut t = z();
    t.put(0, "Sly Instigator", 1);
    t.put(0, "Island", 1);
    let d = t.put(1, "Dragon 5/5", 1);
    let i = t.0.bf.iter().position(|m| m.card == t.c("Sly Instigator")).unwrap();
    let id = t.0.bf[i].id;
    t.0.act(0, Action::Ability(id, 0, 0));
    assert_eq!(t.at(d).goad, Some(0));
    assert!(t.at(d).kw & UNBLOCKABLE != 0);
    t.turn_of(1);
    t.put(2, "Lathliss, Dragon Queen", 2);
    let a = t.0.choose_attacks();
    assert!(a.iter().any(|x| x.0 == d && x.1 != 0), "{a:?}");
    // the last opponent may be attacked again; it ends with the goader's next turn
    t.0.pl[2].alive = false;
    t.0.pl[3].alive = false;
    assert!(t.0.choose_attacks().contains(&(d, 0)));
    t.turn_of(0);
    assert_eq!((t.at(d).goad, t.at(d).kw & UNBLOCKABLE), (None, 0));
}
#[test]
fn aether_gale_needs_six_targets() {
    let mut t = z();
    t.put(0, "Island", 5);
    let (r, _) = (t.put(0, "Etali, Primal Storm", 1), t.put(0, "Sol Ring", 1));
    t.put(1, "Dragon 5/5", 3);
    t.hand(0, "Aether Gale");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    let l = t.put(2, "Lathliss, Dragon Queen", 1);
    t.cast(0);
    // four of theirs and both of ours
    assert_eq!((t.n(1, "Dragon 5/5"), t.0.idx(l), t.0.idx(r)), (0, None, None));
    assert_eq!(t.0.pl[0].hand.len(), 2);
}
#[test]
fn aetherspouts_answers_an_attack() {
    let mut t = z();
    t.put(1, "Island", 5);
    t.hand(1, "Aetherspouts");
    let a = t.put(0, "Etali, Primal Storm", 1);
    let b = t.put(0, "Crackling Drake", 1);
    let n = t.0.pl[0].library.len();
    t.0.pl[1].life = 6;
    t.library(0, &["Island"; 9]);
    t.hit(&[(a, 1), (b, 1)]);
    let _ = n;
    assert_eq!((t.life(1), t.0.idx(a), t.0.idx(b)), (6, None, None));
    // Etali exiled one card first
    assert_eq!(t.has(&t.0.pl[0].library, "Etali, Primal Storm") + t.has(&t.0.pl[0].library, "Crackling Drake"), 2);
}
#[test]
fn octavia() {
    let mut t = z();
    let (c, f) = (t.c("Octavia, Living Thesis"), From::Hand(0));
    t.grave(0, &["Seething Song"; 7]);
    t.grave(0, &["Island"; 3]);
    assert_eq!(t.0.spell_cost(0, c, f, 0).mv(), 10);
    t.grave(0, &["Ponder"]);
    assert_eq!(t.0.spell_cost(0, c, f, 0).mv(), 2);
    let o = t.put(0, "Octavia, Living Thesis", 1);
    let r = t.put(0, "Rootha, Mercurial Artist", 1);
    t.mana(2);
    t.hand(0, "Seething Song");
    t.cast(0);
    assert_eq!((t.pt(r), t.pt(o)), ((8, 8), (8, 8)));
    t.0.end_turn();
    assert_eq!(t.pt(r), (1, 4));
}
#[test]
fn reinterpret_counters_and_casts() {
    let mut t = z();
    t.put(0, "Mountain", 7);
    t.put(1, "Island", 2);
    t.put(1, "Mountain", 2);
    t.hand(0, "Terror of Mount Velus"); // 7
    t.hand(1, "Reinterpret");
    t.hand(1, "Swarm Intelligence"); // 7: just allowed
    t.hand(1, "Octavia, Living Thesis"); // 10
    t.cast(0);
    assert_eq!((t.n(0, "Terror of Mount Velus"), t.0.pl[0].gy.len()), (0, 1));
    assert_eq!((t.n(1, "Swarm Intelligence"), t.n(1, "Octavia, Living Thesis")), (1, 0));
}
#[test]
fn surge_to_victory() {
    let mut t = z();
    let (a, b) = (t.put(0, "Drake 2/2", 1), t.put(0, "Drake 2/2", 1));
    t.mana(3);
    t.grave(0, &["Seething Song", MASTER]);
    t.hand(0, "Surge to Victory");
    t.cast(0);
    assert_eq!(t.pt(a), (9, 2));
    t.hit(&[(a, 1), (b, 2)]);
    assert_eq!((t.life(1), t.life(2), t.n(0, E4)), (31, 31, 4));
    assert_eq!((t.has(&t.0.pl[0].gone, MASTER), t.has(&t.0.pl[0].gy, MASTER)), (1, 0));
}
#[test]
fn fiery_encore_burns_for_the_discarded_card() {
    let mut t = z();
    t.put(0, "Mountain", 6);
    t.hand(0, "Sol Ring");
    t.cast(0);
    let d = [t.put(1, "Dragon 5/5", 1), t.put(2, "Dragon 5/5", 1)];
    t.hand(0, "Fiery Encore");
    t.hand(0, "Etali, Primal Storm");
    t.hand(0, "Diluvian Primordial");
    t.library(0, &["Island"; 5]);
    t.cast(0); // twice: once on its own, once for Sol Ring
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].library.len()), (2, 3));
    assert!(d.iter().all(|&d| t.0.idx(d).is_none()));
}
#[test]
fn tokens_and_pumps_by_mana_value() {
    let mut t = z();
    t.put(0, "Metallurgic Summonings", 1);
    let c = t.put(0, "Erratic Cyclops", 1);
    t.mana(4);
    t.library(0, &["Island"; 9]);
    t.hand(0, "Muse Vortex"); // {X}{U}{U}
    t.cast(3);
    assert_eq!(t.pt(c), (5, 8));
    let k = t.0.bf.iter().find(|m| m.card == t.c("Construct X/X")).unwrap().id;
    assert_eq!(t.pt(k), (5, 5));
    t.0.end_turn();
    assert_eq!((t.pt(c), t.pt(k)), ((0, 8), (5, 5)));
    // six artifacts: everything back
    t.put(0, "Sol Ring", 6);
    t.put(0, "Island", 5);
    t.grave(0, &["Seething Song", "Ponder", "Etali, Primal Storm"]);
    let m = t.0.bf.iter().find(|m| m.card == t.c("Metallurgic Summonings")).unwrap().id;
    let h = t.0.pl[0].hand.len();
    t.0.act(0, Action::Ability(m, 0, 0));
    assert_eq!((t.0.idx(m), t.0.pl[0].hand.len() - h), (None, 3)); // with Muse Vortex
}
#[test]
fn inferno_project_counts_mana_values() {
    let mut t = z();
    t.put(0, "Mountain", 7);
    t.grave(0, &["Seething Song", MASTER, "Etali, Primal Storm", "Epic Experiment"]);
    t.hand(0, "Inferno Project");
    t.cast(0);
    assert_eq!(t.0.bf.last().map(|m| (m.p, m.t)), Some((12, 12))); // 3 + 7 + 2
}
#[test]
fn rionya_copies_and_the_real_legend_stays() {
    let mut t = z();
    t.put(0, "Rionya, Fire Dancer", 1);
    t.put(0, "Dazzling Sphinx", 1);
    t.0.pl[0].spells = 2;
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert_eq!(t.n(0, "Dazzling Sphinx"), 4);
    t.0.end_turn();
    assert_eq!(t.n(0, "Dazzling Sphinx"), 1);
    let mut t = z();
    t.put(0, "Rionya, Fire Dancer", 1);
    let x = t.put(0, "Zaffai, Thunder Conductor", 1);
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    t.0.end_turn();
    assert!(t.0.idx(x).is_some());
}
#[test]
fn looking_at_cards() {
    let mut t = z();
    t.mana(4);
    t.library(0, &["Island", "Swarm Intelligence", "Island", "Ponder", "Island", "Island", "Island", "Island"]);
    t.hand(0, "Brainstorm");
    t.cast(0);
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].library.len()), (1, 7));
    t.0.pl[0].hand.clear();
    t.hand(0, "Expressive Iteration");
    t.cast(0);
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].exile.len(), t.0.pl[0].library.len()), (1, 1, 5));
    t.0.pl[0].hand.clear();
    t.hand(0, "Ponder");
    t.cast(0);
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].library.len()), (1, 4));
}
#[test]
fn counters_as_mana() {
    let mut t = z();
    let m = t.put(0, "Mage-Ring Network", 1);
    t.put(0, "Island", 1);
    t.0.act(0, Action::Ability(m, 0, 0));
    assert_eq!((t.at(m).charge, t.untapped(0)), (1, 0));
    let i = t.0.idx(m).unwrap();
    (t.0.bf[i].charge, t.0.bf[i].tapped) = (3, false);
    t.0.act(0, Action::Ability(m, 1, 0));
    assert_eq!((t.at(m).charge, t.0.pl[0].pool[5]), (0, 3));
    // the Palette: two counters for a spell with {X}, which pay only for such a spell
    let mut t = z();
    let p = t.put(0, "Elementalist's Palette", 1);
    t.mana(1);
    t.library(0, &["Island"; 40]);
    let i = t.0.idx(p).unwrap();
    t.0.bf[i].charge = 4;
    let (e, f) = (t.c("Epic Experiment"), t.c("Inspiring Refrain"));
    t.hand(0, "Epic Experiment");
    assert_eq!(t.0.max_x(0, e, From::Hand(0)), 4);
    assert!(!t.0.can_pay(0, &t.0.spell_cost(0, f, From::Hand(0), 0), Some(&t.0.card_view(f, 0)), 0));
    t.cast(4);
    assert_eq!(t.at(p).charge, 6);
}
#[test]
fn humble_defector_changes_sides() {
    let mut t = z();
    let d = t.put(0, "Humble Defector", 1);
    t.0.act(0, Action::Ability(d, 0, 0));
    let q = t.at(d).ctrl;
    assert!(q != 0 && t.at(d).owner == 0 && t.at(d).tapped);
    assert_eq!(t.0.pl[0].hand.len(), 2);
    // only in its controller's turn
    let i = t.0.idx(d).unwrap();
    (t.0.bf[i].tapped, t.0.bf[i].sick) = (false, false);
    assert!(!t.0.legal(q, Action::Ability(d, 0, 0)));
}
#[test]
fn volcanic_vision_and_apex() {
    let mut t = z();
    t.put(0, "Mountain", 7);
    let mine = t.put(0, "Rootha, Mercurial Artist", 1);
    let d = t.put(1, "Dragon 5/5", 1);
    t.hand(0, "Volcanic Vision");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.grave(0, &["Seething Song", MASTER]);
    t.cast(0);
    assert_eq!((t.0.idx(d), t.0.idx(mine).is_some()), (None, true));
    assert_eq!((t.has(&t.0.pl[0].hand, MASTER), t.has(&t.0.pl[0].gone, "Volcanic Vision")), (1, 1));
    // Apex: ten mana from hand, none for a copy; lands aren't playable
    let mut t = z();
    t.put(0, "Mountain", 10);
    t.put(0, "Swarm Intelligence", 1);
    t.library(0, &["Island", "Etali, Primal Storm", "Mountain", "Mind Stone", "Island", "Seething Song", "Island", "Sol Ring", "Island", "Island", "Island", "Island", "Island", "Island", "Island", "Island", "Island"]);
    t.hand(0, "Apex of Power");
    t.cast(0);
    assert_eq!((t.0.pl[0].pool.iter().sum::<i32>(), t.0.pl[0].exile.len()), (10, 4));
}
#[test]
fn upkeep_devils() {
    let mut t = z();
    let c = t.put(0, "Charmbreaker Devils", 1);
    t.grave(0, &["Seething Song", "Island"]);
    t.turn_of(0);
    assert_eq!(t.has(&t.0.pl[0].hand, "Seething Song"), 1);
    let k = t.0.pl[0].hand.iter().position(|&x| x == t.c("Seething Song")).unwrap();
    t.mana(2);
    t.0.act(0, Action::Cast(From::Hand(k), 0));
    assert_eq!(t.pt(c), (8, 4));
    // Wildfire Devils: whoever is chosen, their Masterpiece is exiled and the copy is ours
    let mut t = z();
    t.put(0, "Wildfire Devils", 1);
    t.put(0, "Talrand, Sky Summoner", 1);
    for p in 0..4 { t.grave(p, &[MASTER]) }
    t.turn_of(0);
    assert_eq!((t.n(0, E4), t.n(0, "Drake 2/2")), (2, 1));
    assert_eq!((0..4).map(|p| t.0.pl[p].gy.len()).sum::<usize>(), 3);
}
#[test]
fn a_bounce_land_waits_for_the_mana_of_the_land_it_returns() {
    let mut t = z();
    t.put(0, "Mountain", 1);
    t.hand(0, "Izzet Boilerworks");
    t.hand(0, "Sol Ring");
    t.0.main_phase();
    assert_eq!((t.n(0, "Sol Ring"), t.n(0, "Izzet Boilerworks"), t.0.pl[0].hand.len()), (1, 1, 1));
}
#[test]
fn a_ritual_is_cast_for_what_it_pays_for() {
    let mut t = z();
    t.put(0, "Zaffai, Thunder Conductor", 1);
    t.put(0, "Mountain", 4);
    t.put(0, "Island", 1);
    t.0.pl[0].land_drops = 0;
    t.hand(0, "Seething Song");
    t.hand(0, MASTER);
    t.0.main_phase();
    assert_eq!(t.n(0, E4), 3);
}
#[test]
fn zaffai_pods_are_sound() {
    conserved(["zaffai", "giada", "ghalta", "lathliss"], 300..320);
    conserved(["zaffai", "sai", "gisa", "zaffai"], 400..415);
}
