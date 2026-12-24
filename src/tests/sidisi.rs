//! Sidisi's deck: exploit, lands that make mana for mana, libraries that run out, playing the opponents' cards.
use super::*;

const SIDISI: &str = "Sidisi, Undead Vizier";
const DEMON: &str = "Doomsday Excruciator";
const COFFERS: &str = "Cabal Coffers";
const DRAGON: &str = "Leyline Tyrant"; // {2}{R}{R} 4/4 flying

fn s(swamps: usize) -> T {
    let mut t = T::of("sidisi");
    t.put(0, "Swamp", swamps);
    t
}
fn grave(t: &mut T, p: usize, names: &[&str]) {
    for n in names { let c = t.c(n); t.0.pl[p].gy.push(c) }
}
/// the library, top card first
fn library(t: &mut T, p: usize, names: &[&str]) {
    t.0.pl[p].library = names.iter().rev().map(|n| t.c(n)).collect();
}
/// the same, with many Swamps below them
fn on_top(t: &mut T, p: usize, names: &[&str]) {
    let mut l = vec![t.c("Swamp"); 40];
    l.extend(names.iter().rev().map(|n| t.c(n)));
    t.0.pl[p].library = l;
}
fn libs(t: &T) -> Vec<usize> {
    t.0.pl.iter().map(|q| q.library.len()).collect()
}
fn in_hand(t: &T, p: usize, name: &str) -> usize {
    t.0.pl[p].hand.iter().filter(|&&c| c == t.c(name)).count()
}
fn in_gy(t: &T, p: usize, name: &str) -> usize {
    t.0.pl[p].gy.iter().filter(|&&c| c == t.c(name)).count()
}
fn last(t: &T) -> From {
    From::Hand(t.0.pl[0].hand.len() - 1)
}
fn play(t: &mut T, name: &str, x: i32) {
    t.hand(0, name);
    let a = Action::Cast(last(t), x);
    assert!(t.0.legal(0, a), "{name}: not castable");
    t.0.act(0, a);
}
fn can(t: &mut T, name: &str, x: i32) -> bool {
    t.hand(0, name);
    let ok = t.0.legal(0, Action::Cast(last(t), x));
    t.0.pl[0].hand.pop();
    ok
}
fn land(t: &mut T, name: &str) {
    t.hand(0, name);
    t.0.pl[0].land_drops = 1;
    let a = Action::Land(last(t));
    t.0.act(0, a);
}
fn alone(t: &mut T, p: usize) {
    // a table of two: the others are out
    for q in 1..4 { if q != p { t.0.pl[q].alive = false } }
}

// ---- the commander
#[test]
fn sidisi_exploits_and_finds_a_card() {
    let mut t = s(5);
    let z = t.put(0, "Beamsaw Prospector", 1);
    on_top(&mut t, 0, &["Gray Merchant of Asphodel"]);
    let a = Action::Cast(From::Cmd, 0);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!(t.n(0, SIDISI), 1);
    assert!(t.0.idx(z).is_none(), "the small one was exploited");
    assert_eq!(in_hand(&t, 0, "Gray Merchant of Asphodel"), 1);
    assert_eq!((t.0.pl[0].library.len(), t.n(0, "Lander")), (40, 1));
}
#[test]
fn sidisi_may_exploit_herself() {
    let mut t = s(5);
    on_top(&mut t, 0, &[DEMON]);
    t.0.act(0, Action::Cast(From::Cmd, 0));
    // either she stays and nothing is found, or she is in the command zone and a card is
    assert_eq!(t.n(0, SIDISI) == 0, in_hand(&t, 0, DEMON) + in_hand(&t, 0, "Swamp") == 1);
}
#[test]
fn sidisi_twice_with_feign_death() {
    for name in ["Feign Death", "Not Dead After All"] {
        let mut t = s(6);
        t.hand(0, name);
        on_top(&mut t, 0, &[DEMON, "Gray Merchant of Asphodel", "Exsanguinate"]);
        t.0.act(0, Action::Cast(From::Cmd, 0));
        // she exploits herself, returns, and may do it again
        assert_eq!(in_gy(&t, 0, name), 1, "{name} was used");
        assert!(t.0.pl[0].hand.len() >= 1 && t.0.pl[0].library.len() <= 42);
        assert_eq!(t.n(0, SIDISI) + t.0.pl[0].cmd_zone as usize, 1);
        // one piece missing: no mana for the instant
        let mut t = s(5);
        t.hand(0, name);
        on_top(&mut t, 0, &[DEMON, "Gray Merchant of Asphodel", "Exsanguinate"]);
        t.0.act(0, Action::Cast(From::Cmd, 0));
        assert_eq!(in_hand(&t, 0, name), 1);
    }
}
#[test]
fn feign_death_can_be_countered() {
    let mut t = T::of("sidisi");
    t.0 = Game::new(db(), set(), &["sidisi", "hermes", "lathliss", "lathliss"].map(|s| db().decks.iter().position(|d| d.slug == s).unwrap()), 7);
    t.0.turn = 1;
    t.put(0, "Swamp", 6);
    t.put(1, "Island", 4);
    t.hand(0, "Feign Death");
    t.hand(1, "Counterspell");
    on_top(&mut t, 0, &[DEMON]);
    // Counterspell on Sidisi herself: nothing happens
    t.0.act(0, Action::Cast(From::Cmd, 0));
    assert_eq!((t.n(0, SIDISI), t.0.pl[0].library.len(), t.0.pl[0].cmd_zone), (0, 41, true));
}

// ---- lands
#[test]
fn coffers_pay_for_more() {
    let mut t = s(5);
    t.put(0, COFFERS, 1);
    // 5 Swamps: {2} makes {B}{B}{B}{B}{B}
    assert_eq!(t.0.mana_available(0), 8);
    assert!(can(&mut t, "Exsanguinate", 6));
    assert!(!can(&mut t, "Exsanguinate", 7));
    play(&mut t, "Exsanguinate", 6);
    assert_eq!((t.life(0), t.life(1), t.untapped(0)), (58, 34, 0));
}
#[test]
fn coffers_need_mana_from_elsewhere() {
    let mut t = s(1);
    t.put(0, COFFERS, 1);
    assert_eq!(t.0.mana_available(0), 1);
    let mut t = s(2);
    t.put(0, COFFERS, 1);
    assert_eq!(t.0.mana_available(0), 2);
    let mut t = s(3);
    t.put(0, COFFERS, 1);
    assert_eq!(t.0.mana_available(0), 4);
    // a cheap spell leaves as much as possible: 2 Swamps make 3, one pays, 2 float, a Swamp is left
    play(&mut t, "Sign in Blood", 0);
    assert_eq!(t.0.mana_available(0), 2);
}
#[test]
fn stronghold_counts_basic_swamps_only() {
    let mut t = s(4);
    t.put(0, "Cabal Stronghold", 1);
    t.put(0, "Witch's Cottage", 1);
    // 4 Swamps, a Cottage: 5 mana, or {3} for 4 more
    assert_eq!(t.0.mana_available(0), 6);
}
#[test]
fn temple_untaps_coffers() {
    let mut t = s(8);
    t.put(0, COFFERS, 1);
    assert_eq!(t.0.mana_available(0), 14);
    t.put(0, "Deserted Temple", 1);
    // 8 + (8 - 2) + (8 - 2 - 1)
    assert_eq!(t.0.mana_available(0), 19);
    assert!(can(&mut t, "Exsanguinate", 17) && !can(&mut t, "Exsanguinate", 18));
}
#[test]
fn crypt_ghast_doubles_swamps_and_extorts() {
    let mut t = s(4);
    t.put(0, "Crypt Ghast", 1);
    assert_eq!(t.0.mana_available(0), 8);
    t.put(0, COFFERS, 1);
    // Coffers is no Swamp: 8 - 2 + 4
    assert_eq!(t.0.mana_available(0), 10);
    let mut t = s(4);
    t.put(0, "Crypt Ghast", 1);
    play(&mut t, "Night's Whisper", 0);
    assert_eq!((t.life(1), t.life(2), t.life(0)), (39, 39, 41));
}
#[test]
fn big_exsanguinate_ends_the_game() {
    let set = |coffers: bool| {
        let mut t = s(9);
        if coffers { t.put(0, COFFERS, 1); }
        for q in 1..4 { t.0.pl[q].life = 14 }
        t.hand(0, "Exsanguinate");
        t.0.pl[0].land_drops = 0;
        t.0.pl[0].cmd_zone = false;
        t
    };
    let mut t = set(true);
    t.0.main_phase();
    assert!(t.0.over && t.0.pl[0].alive);
    let mut t = set(false);
    t.0.main_phase();
    assert!(!t.0.over);
}
#[test]
fn stage_and_vesuva_copy_coffers() {
    let mut t = s(6);
    t.put(0, COFFERS, 1);
    let x = t.put(0, "Thespian's Stage", 1);
    let a = Action::Ability(x, 0, 0);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!(t.n(0, COFFERS), 2);
    // for good, and it still has the ability
    t.0.end_turn();
    let i = t.0.idx(x).unwrap();
    t.0.bf[i].tapped = false;
    assert_eq!(t.n(0, COFFERS), 2);
    assert!(t.0.legal(0, Action::Ability(x, STAGE, 0)));
    // it is Thespian's Stage in the graveyard
    t.0.leave(i, How::Destroy);
    assert_eq!(in_gy(&t, 0, "Thespian's Stage"), 1);

    let mut t = s(6);
    t.put(1, COFFERS, 1);
    land(&mut t, "Vesuva");
    assert_eq!(t.n(0, COFFERS), 1);
    assert!(t.0.bf.last().unwrap().tapped);
}
#[test]
fn cave_and_map_find_coffers() {
    let mut t = s(6);
    let x = t.put(0, "Urza's Cave", 1);
    library(&mut t, 0, &["Swamp", "High Market", COFFERS, "Barren Moor"]);
    t.0.act(0, Action::Ability(x, 0, 0));
    assert_eq!((t.n(0, COFFERS), t.n(0, "Urza's Cave")), (1, 0));
    let mut t = s(6);
    let x = t.put(0, "Expedition Map", 1);
    library(&mut t, 0, &["Swamp", "High Market", COFFERS, "Barren Moor"]);
    t.0.act(0, Action::Ability(x, 0, 0));
    assert_eq!(in_hand(&t, 0, COFFERS), 1);
}
#[test]
fn rift_tucks_under_the_top_cards() {
    let mut t = s(6);
    let x = t.put(0, "Underdark Rift", 1);
    let d = t.put(1, DRAGON, 1);
    let n = t.0.pl[1].library.len();
    let a = Action::Ability(x, 0, 0);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert!(t.0.idx(d).is_none() && t.0.idx(x).is_none());
    let l = &t.0.pl[1].library;
    assert_eq!(l.len(), n + 1);
    let k = l.iter().rposition(|&c| c == t.c(DRAGON)).unwrap();
    assert!((1..=10).contains(&(l.len() - 1 - k)));
    assert_eq!(in_gy(&t, 0, "Underdark Rift"), 0);
}

// ---- libraries
#[test]
fn excruciator_leaves_six_cards_if_cast() {
    let mut t = s(6);
    let bottom: Vec<CardId> = t.0.pl[2].library[..6].to_vec();
    play(&mut t, DEMON, 0);
    assert_eq!(libs(&t), vec![6; 4]);
    assert_eq!(t.0.pl[2].library, bottom);
    // put onto the battlefield it does nothing
    let mut t = s(3);
    let n = libs(&t);
    t.put(0, "Beamsaw Prospector", 1);
    let c = t.c(DEMON);
    t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.settle();
    assert_eq!(libs(&t), n);
}
#[test]
fn excruciator_countered_exiles_nothing() {
    let mut t = T(Game::new(db(), set(), &["sidisi", "hermes", "lathliss", "lathliss"].map(|s| db().decks.iter().position(|d| d.slug == s).unwrap()), 7));
    t.0.turn = 1;
    t.put(0, "Swamp", 6);
    t.put(1, "Island", 4);
    t.put(0, "High Market", 1);
    t.hand(1, "Counterspell");
    let n = libs(&t);
    play(&mut t, DEMON, 0);
    assert_eq!((libs(&t), in_gy(&t, 0, DEMON)), (n, 1));
}
#[test]
fn excruciator_draws_in_its_upkeep() {
    let mut t = s(1);
    t.put(0, DEMON, 1);
    t.0.active = 0;
    let n = t.0.pl[0].library.len();
    t.0.begin_turn();
    assert_eq!(t.0.pl[0].library.len(), n - 2);
}
#[test]
fn a_player_without_cards_loses_when_drawing() {
    let mut t = s(1);
    library(&mut t, 1, &["Mountain"]);
    t.0.active = 1;
    t.0.begin_turn();
    assert!(t.0.pl[1].alive && t.0.pl[1].library.is_empty());
    t.0.active = 1;
    t.0.begin_turn();
    assert!(!t.0.pl[1].alive);
}
#[test]
fn excruciator_and_damnable_pact() {
    let set = |short: bool, swamps: usize| {
        let mut t = s(swamps);
        if short { library(&mut t, 2, &["Mountain"; 6]) }
        t.put(2, DRAGON, 3);
        t.hand(0, "Damnable Pact");
        t.0.pl[0].land_drops = 0;
        t.0.pl[0].cmd_zone = false;
        t
    };
    // six cards left and X = 7
    let mut t = set(true, 9);
    t.0.main_phase();
    assert!(!t.0.pl[2].alive, "decked");
    // a full library, or a mana short: everybody lives, the caster too
    for (a, b) in [(false, 9), (true, 8)] {
        let mut t = set(a, b);
        t.0.main_phase();
        assert!(t.0.pl.iter().all(|q| q.alive));
    }
}
#[test]
fn nobody_decks_itself_for_cards() {
    let mut t = s(4);
    library(&mut t, 0, &["Swamp"]);
    for n in ["Sign in Blood", "Blood Pact"] { t.hand(0, n) }
    t.0.pl[0].land_drops = 0;
    t.0.pl[0].cmd_zone = false;
    t.0.main_phase();
    assert!(t.0.pl[0].alive);
    // the last card of an opponent goes to it instead
    let mut t = s(3);
    library(&mut t, 0, &["Swamp"]);
    library(&mut t, 3, &["Mountain"]);
    play(&mut t, "Blood Pact", 0);
    assert!(!t.0.pl[3].alive && t.0.pl[0].alive);
}
#[test]
fn the_race_of_the_libraries() {
    let mut t = s(1);
    for p in 0..4 { library(&mut t, p, &["Swamp"; 6]) }
    // the one whose turn it is draws last
    assert!(t.0.race(0) > 0.0 && t.0.race(1) < 0.0);
    // with the Demon, and no way to be rid of it, it is the first to go
    t.0.pl[0].cmd_zone = false;
    t.put(0, DEMON, 1);
    assert!(t.0.race(0) < 0.0);
    // but not with an outlet, and it is used as late as possible
    t.put(0, "High Market", 1);
    assert!(t.0.race(0) > 0.0);
    t.0.active = 0;
    t.0.begin_turn();
    assert_eq!((t.n(0, DEMON), t.0.pl[0].library.len()), (0, 5));
    for p in 0..4 { t.0.pl[p].library = vec![t.c("Swamp"); 40] }
    assert_eq!(t.0.race(0), 0.0);
}
#[test]
fn informer_mills_until_a_land() {
    let mut t = s(1);
    alone(&mut t, 1);
    let x = t.put(0, "Undercity Informer", 1);
    let y = t.put(0, "Beamsaw Prospector", 1);
    library(&mut t, 1, &[DRAGON, DRAGON, "Mountain", DRAGON]);
    t.0.act(0, Action::Ability(x, 0, y as i32));
    assert_eq!((t.0.pl[1].library.len(), t.0.pl[1].gy.len()), (1, 3));
}
#[test]
fn ob_nixilis_punishes_draws() {
    let mut t = s(1);
    let x = t.put(0, "Ob Nixilis, the Hate-Twisted", 1);
    let i = t.0.idx(x).unwrap();
    t.0.bf[i].charge = 5;
    t.put(1, DRAGON, 1);
    t.0.act(0, Action::Ability(x, 0, 0));
    assert_eq!((t.n(1, DRAGON), t.life(1), t.0.pl[1].hand.len(), t.life(0)), (0, 38, 2, 40));
    assert_eq!(t.0.bf[t.0.idx(x).unwrap()].charge, 3);
}

// ---- creatures
#[test]
fn rebound_brings_it_back() {
    let mut t = s(1);
    let g = t.put(0, "Gray Merchant of Asphodel", 1);
    t.hand(0, "Not Dead After All");
    t.0.aim = Some(g);
    t.cast(0);
    t.0.aim = None;
    let i = t.0.idx(g).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    let i = t.0.bf.iter().position(|m| m.card == t.c("Gray Merchant of Asphodel")).unwrap();
    assert!(t.0.bf[i].tapped);
    assert_eq!((t.0.bf[i].p, t.0.bf[i].t), (3, 5));
    // {3}{B}{B}
    assert_eq!((t.life(1), t.life(0)), (38, 46));
    // the Role goes with it
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert_eq!((t.life(1), t.n(0, "Wicked Role")), (37, 0));
    assert_eq!(in_gy(&t, 0, "Gray Merchant of Asphodel"), 1);
    // only this turn
    let mut t = s(1);
    let g = t.put(0, "Gray Merchant of Asphodel", 1);
    t.hand(0, "Feign Death");
    t.0.aim = Some(g);
    t.cast(0);
    t.0.end_turn();
    let i = t.0.idx(g).unwrap();
    t.0.leave(i, How::Destroy);
    assert_eq!(t.n(0, "Gray Merchant of Asphodel"), 0);
}
#[test]
fn feign_death_answers_removal() {
    let mut t = s(1);
    t.put(0, "Gray Merchant of Asphodel", 1);
    t.hand(0, "Feign Death");
    t.put(1, "Mountain", 3);
    t.put(1, "Swamp", 2);
    t.hand(1, "Infernal Grasp");
    t.0.active = 1;
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert_eq!((t.n(0, "Gray Merchant of Asphodel"), in_gy(&t, 0, "Feign Death")), (1, 1));
}
#[test]
fn meathook_takes_the_dead() {
    let mut t = s(8);
    t.put(0, "Gray Merchant of Asphodel", 1);
    t.put(1, DRAGON, 1);
    play(&mut t, "Meathook Massacre II", 2);
    // three life each: Merchant pays for itself; the opponent may pay for the Dragon
    assert_eq!(t.n(0, "Gray Merchant of Asphodel"), 1);
    let theirs = t.life(1);
    assert!(t.n(0, DRAGON) == 1 || theirs <= 37);
    // with a finality counter it is exiled the next time
    let i = t.0.bf.iter().position(|m| m.card == t.c("Gray Merchant of Asphodel")).unwrap();
    assert!(t.0.bf[i].finality);
    let life = t.life(0);
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert_eq!((t.n(0, "Gray Merchant of Asphodel"), in_gy(&t, 0, "Gray Merchant of Asphodel"), t.life(0)), (0, 0, life));
}
#[test]
fn meathook_without_life() {
    let mut t = s(1);
    t.put(0, "Meathook Massacre II", 1);
    let d = t.put(1, DRAGON, 1);
    t.0.pl[1].life = 3;
    let i = t.0.idx(d).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert_eq!(t.n(0, DRAGON), 1);
}
#[test]
fn marauder_and_edict() {
    let mut t = s(5);
    t.put(1, DRAGON, 1);
    t.put(2, "Dragon 5/5", 2);
    play(&mut t, "Accursed Marauder", 0);
    assert_eq!((t.n(0, "Accursed Marauder"), t.n(1, DRAGON), t.n(2, "Dragon 5/5")), (0, 0, 2));
    let mut t = s(1);
    t.put(1, "Dragon 5/5", 12);
    assert!(!can(&mut t, "Blasphemous Edict", 1));
    t.put(2, "Dragon 5/5", 1);
    play(&mut t, "Blasphemous Edict", 1);
    assert_eq!(t.n(1, "Dragon 5/5") + t.n(2, "Dragon 5/5"), 0);
}
#[test]
fn flare_for_a_creature() {
    let mut t = s(0);
    t.put(1, DRAGON, 1);
    t.put(1, "Lathliss, Dragon Queen", 1);
    assert!(!can(&mut t, "Flare of Malice", 1));
    t.put(0, "Beamsaw Prospector", 1);
    play(&mut t, "Flare of Malice", 1);
    assert_eq!((t.n(1, "Lathliss, Dragon Queen"), t.n(1, DRAGON), t.n(0, "Beamsaw Prospector")), (0, 1, 0));
}
#[test]
fn faithful_and_damage() {
    for hurt in [false, true] {
        let mut t = s(3);
        let d = t.put(1, DRAGON, 1);
        let i = t.0.idx(d).unwrap();
        if hurt { t.0.bf[i].dmg = 1 }
        play(&mut t, "Faller's Faithful", 0);
        assert_eq!((t.n(1, DRAGON), t.0.pl[1].hand.len()), (0, if hurt { 0 } else { 2 }));
    }
}
#[test]
fn rituals_from_creatures() {
    let mut t = s(1);
    let m = t.put(0, "Gray Merchant of Asphodel", 1);
    play(&mut t, "Sacrifice", m as i32);
    assert_eq!(t.0.pl[0].pool[2], 5);
    let mut t = s(1);
    let m = t.put(0, "Beamsaw Prospector", 1);
    play(&mut t, "Culling the Weak", m as i32);
    assert_eq!(t.0.pl[0].pool[2], 4);
    let mut t = s(1);
    let a = t.put(0, "Soldevi Adnate", 1);
    let m = t.put(0, "Gray Merchant of Asphodel", 1);
    t.0.act(0, Action::Ability(a, 0, m as i32));
    assert_eq!(t.0.pl[0].pool[2], 5);
}
#[test]
fn bone_shards_costs_a_creature_or_a_card() {
    let mut t = s(1);
    t.put(1, DRAGON, 1);
    assert!(!can(&mut t, "Bone Shards", 0));
    t.hand(0, "Swamp");
    play(&mut t, "Bone Shards", 0);
    assert_eq!((t.n(1, DRAGON), t.0.pl[0].hand.len(), in_gy(&t, 0, "Swamp")), (0, 0, 1));
    let mut t = s(1);
    t.put(1, DRAGON, 1);
    let m = t.put(0, "Beamsaw Prospector", 1);
    play(&mut t, "Bone Shards", m as i32);
    assert_eq!((t.n(1, DRAGON), t.n(0, "Beamsaw Prospector")), (0, 0));
}
#[test]
fn scrounge_not_for_what_it_ate() {
    let mut t = s(3);
    grave(&mut t, 0, &["Fell Stinger"]);
    let m = t.put(0, "Gray Merchant of Asphodel", 1);
    play(&mut t, "Scrounge for Eternity", m as i32);
    assert_eq!((t.n(0, "Fell Stinger") + in_gy(&t, 0, "Fell Stinger"), t.n(0, "Gray Merchant of Asphodel"), t.n(0, "Lander")), (1, 0, 1));
    assert_eq!(in_gy(&t, 0, "Gray Merchant of Asphodel"), 1);
}
#[test]
fn heartless_summoning_costs_and_shrinks() {
    let mut t = s(3);
    t.put(0, "Heartless Summoning", 1);
    play(&mut t, "Gray Merchant of Asphodel", 0);
    let i = t.0.bf.iter().position(|m| m.card == t.c("Gray Merchant of Asphodel")).unwrap();
    assert_eq!((t.0.bf[i].p, t.0.bf[i].t), (1, 3));
    assert!(!can(&mut t, DEMON, 0));
}
#[test]
fn regent_is_two_cards() {
    let mut t = s(4);
    let m = t.put(2, "Gray Merchant of Asphodel", 1);
    let d = t.put(1, DRAGON, 1);
    t.0.pl[0].library.truncate(3);
    t.hand(0, "Scavenger Regent");
    let a = Action::Cast(From::Hand(0), OMEN + 2);
    assert!(t.0.legal(0, a) && !t.0.legal(0, Action::Cast(From::Hand(0), OMEN + 3)));
    t.0.act(0, a);
    assert_eq!((t.pt(m), t.pt(d)), ((0, 2), (4, 4)));
    assert!(t.0.pl[0].library.contains(&t.c("Scavenger Regent")) && t.0.pl[0].library.len() == 4);
    assert!(t.0.pl[0].hand.is_empty() && t.0.pl[0].gy.is_empty());
    let mut t = s(4);
    play(&mut t, "Scavenger Regent", 0);
    // ward: discard a card
    t.put(1, "Swamp", 2);
    t.hand(1, "Infernal Grasp");
    t.0.active = 1;
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert_eq!(t.n(0, "Scavenger Regent"), 1);
    t.hand(1, "Infernal Grasp");
    t.hand(1, "Mountain");
    t.put(1, "Swamp", 2);
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert_eq!((t.n(0, "Scavenger Regent"), t.0.pl[1].hand.len()), (0, 0));
}
#[test]
fn sudden_spoiling_takes_abilities() {
    let mut t = s(3);
    alone(&mut t, 1);
    let d = t.put(1, DRAGON, 1);
    play(&mut t, "Sudden Spoiling", 0);
    let m = &t.0.bf[t.0.idx(d).unwrap()];
    assert_eq!((m.p, m.t, m.kw & FLYING, m.blank), (0, 2, 0, true));
    t.0.end_turn();
    assert_eq!(t.pt(d), (4, 4));
}
#[test]
fn harbinger_returns_another() {
    let mut t = s(1);
    grave(&mut t, 0, &["Fell Stinger"]);
    let h = t.put(0, "Doombot Harbinger", 1);
    let i = t.0.idx(h).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert_eq!((in_hand(&t, 0, "Fell Stinger"), in_gy(&t, 0, "Doombot Harbinger")), (1, 0));
}
#[test]
fn contractor_plotted() {
    let mut t = s(3);
    t.hand(0, "Unscrupulous Contractor");
    let a = Action::HandAbility(0, 0);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!(t.0.pl[0].exile.len(), 1);
    let cast = Action::Cast(From::Exile(0), 0);
    assert!(!t.0.legal(0, cast), "not in the same turn");
    t.0.turn += 4;
    assert!(t.0.legal(0, cast));
    t.0.act(0, cast);
    assert_eq!(t.n(0, "Unscrupulous Contractor") + in_gy(&t, 0, "Unscrupulous Contractor"), 1);
}
#[test]
fn dissertation_comes_back() {
    let mut t = s(5);
    play(&mut t, "Decorum Dissertation", 0);
    assert_eq!((t.0.pl[0].hand.len(), t.life(0), t.0.pl[0].gy.len()), (2, 38, 0));
    t.0.active = 0;
    t.0.begin_turn();
    assert_eq!((t.0.pl[0].hand.len(), t.life(0)), (5, 36));
    assert_eq!(t.0.pl[0].paradigm.len(), 1);
}
#[test]
fn pact_of_the_serpent_counts_types() {
    let mut t = s(3);
    t.put(0, "Accursed Marauder", 1); // Zombie Warrior
    t.put(0, "Fell Stinger", 1); // Zombie Scorpion
    t.put(0, "Beamsaw Prospector", 1);
    alone(&mut t, 1);
    t.0.pl[1].library.truncate(30);
    play(&mut t, "Pact of the Serpent", 0);
    assert_eq!((t.0.pl[0].hand.len(), t.life(0)), (2, 38));
}
#[test]
fn avarice_finds_and_draws() {
    let mut t = s(5);
    library(&mut t, 0, &["Swamp", "Swamp", "Gray Merchant of Asphodel", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp", "Swamp"]);
    play(&mut t, "Insatiable Avarice", 3);
    assert_eq!((t.0.pl[0].hand.len(), in_hand(&t, 0, "Gray Merchant of Asphodel"), t.life(0)), (3, 1, 37));
}
#[test]
fn harms_with_modes() {
    let mut t = s(3);
    grave(&mut t, 0, &["Gray Merchant of Asphodel", "Fell Stinger"]);
    play(&mut t, "Archenemy's Charm", 0);
    assert_eq!(t.0.pl[0].hand.len(), 2);
    let mut t = s(3);
    t.put(1, "Lathliss, Dragon Queen", 1);
    play(&mut t, "Archenemy's Charm", 0);
    assert_eq!(t.n(1, "Lathliss, Dragon Queen"), 0);
}
#[test]
fn takenuma_channel() {
    let mut t = s(3);
    t.hand(0, "Takenuma, Abandoned Mire");
    assert!(!t.0.legal(0, Action::HandAbility(0, 0)));
    t.put(0, SIDISI, 1);
    grave(&mut t, 0, &["Gray Merchant of Asphodel"]);
    library(&mut t, 0, &["Swamp"; 10]);
    t.0.act(0, Action::HandAbility(0, 0));
    assert_eq!((in_hand(&t, 0, "Gray Merchant of Asphodel"), t.0.pl[0].library.len(), t.0.pl[0].gy.len()), (1, 7, 4));
}

// ---- the opponents' cards
#[test]
fn brainstealer_plays_their_cards() {
    let mut t = s(6);
    t.put(0, "Brainstealer Dragon", 1);
    for q in 1..4 { t.0.pl[q].library.push(db().index[DRAGON]) }
    t.0.end_turn();
    assert_eq!(t.0.pl[0].exile.iter().filter(|e| e.card == t.c(DRAGON)).count(), 3);
    t.0.active = 0;
    t.0.phase = Phase::Main1;
    let k = 0;
    let o = t.0.pl[0].exile[k].owner as usize;
    let a = Action::Cast(From::Exile(k), 0);
    assert!(t.0.legal(0, a), "with mana of any colour, turns later");
    t.0.act(0, a);
    assert_eq!((t.n(0, DRAGON), t.life(o)), (1, 36));
    // it is theirs
    let i = t.0.bf.iter().position(|m| m.card == t.c(DRAGON)).unwrap();
    t.0.leave(i, How::Destroy);
    assert_eq!(in_gy(&t, o, DRAGON), 1);
}
#[test]
fn inside_information_for_life() {
    let mut t = s(3);
    alone(&mut t, 1);
    library(&mut t, 1, &[DRAGON]);
    play(&mut t, "Inside Information", 1);
    assert!(t.0.pl[1].library.is_empty());
    let a = Action::Cast(From::Exile(0), 0);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!((t.n(0, DRAGON), t.life(0)), (1, 36));
    // the next draw is their last
    t.0.end_turn();
    t.0.begin_turn();
    assert!(!t.0.pl[1].alive && t.0.over);
    let mut t = s(3);
    alone(&mut t, 1);
    library(&mut t, 1, &[DRAGON]);
    play(&mut t, "Inside Information", 1);
    t.0.pl[0].life = 4;
    assert!(!t.0.legal(0, Action::Cast(From::Exile(0), 0)));
}
#[test]
fn robbery_keeps_the_cards() {
    let mut t = s(6);
    alone(&mut t, 1);
    library(&mut t, 1, &[DRAGON, "Mountain", DRAGON]);
    play(&mut t, "Outrageous Robbery", 2);
    t.0.end_turn();
    t.0.active = 0;
    t.0.pl[0].land_drops = 1;
    assert_eq!(t.0.pl[0].exile.len(), 2);
    let k = t.0.pl[0].exile.iter().position(|e| e.card == t.c("Mountain")).unwrap();
    t.0.act(0, Action::Land(From::Exile(k)));
    let m = t.0.bf.last().unwrap();
    assert_eq!((m.owner, m.ctrl), (1, 0));
}
#[test]
fn rhetoric_when_attacked() {
    let mut t = s(1);
    t.put(0, "Cunning Rhetoric", 1);
    let d = t.put(1, DRAGON, 1);
    t.0.active = 1;
    let n = libs(&t);
    t.hit(&[(d, 0)]);
    assert_eq!((t.0.pl[0].exile.len(), libs(&t)[1]), (1, n[1] - 1));
    let e = t.put(1, DRAGON, 1);
    t.hit(&[(e, 2)]);
    assert_eq!(t.0.pl[0].exile.len(), 1);
}
#[test]
fn gonti_takes_the_best() {
    let mut t = s(4);
    alone(&mut t, 1);
    library(&mut t, 1, &["Mountain", DRAGON, "Mountain", "Mountain", "Mountain"]);
    play(&mut t, "Gonti, Lord of Luxury", 0);
    assert_eq!((t.0.pl[0].exile.len(), t.0.pl[0].exile[0].card, t.0.pl[1].library.len()), (1, t.c(DRAGON), 4));
}
#[test]
fn realmbreaker_takes_a_land() {
    let mut t = s(2);
    alone(&mut t, 1);
    let r = t.put(0, "Realmbreaker, the Invasion Tree", 1);
    library(&mut t, 1, &["Mountain", DRAGON, DRAGON, "Mountain"]);
    t.0.act(0, Action::Ability(r, 0, 0));
    assert_eq!((t.n(0, "Mountain"), t.0.pl[1].gy.len(), t.0.pl[1].library.len()), (1, 2, 1));
    let i = t.0.bf.iter().position(|m| m.card == t.c("Mountain")).unwrap();
    assert!(t.0.bf[i].tapped);
    t.0.leave(i, How::Destroy);
    assert_eq!(in_gy(&t, 1, "Mountain"), 0);
}

/// The finishing spells against a counterspell.
#[test]
fn finishers_answered() {
    for (name, x) in [("Exsanguinate", 7), ("Damnable Pact", 7)] {
        for blue in [0, 4] {
            let mut t = T(Game::new(db(), set(), &["sidisi", "hermes", "lathliss", "lathliss"].map(|s| db().decks.iter().position(|d| d.slug == s).unwrap()), 7));
            t.0.turn = 1;
            t.put(0, "Swamp", 9);
            t.put(1, "Island", blue);
            t.put(1, DRAGON, 3);
            t.hand(1, "Counterspell");
            for q in 1..4 { t.0.pl[q].life = 7 }
            library(&mut t, 1, &["Island"; 6]);
            play(&mut t, name, x);
            assert_eq!(t.0.pl[1].alive, blue > 0, "{name}");
        }
    }
}
#[test]
fn a_treasure_pays_or_is_sacrificed() {
    let mut t = s(1);
    grave(&mut t, 0, &["Fell Stinger"]);
    let m = t.put(0, "Treasure", 1);
    t.put(0, "Swamp", 1);
    t.hand(0, "Scrounge for Eternity");
    // {2}{B}: with the Treasure for mana there is nothing to sacrifice
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), m as i32)));
    t.put(0, "Swamp", 1);
    let a = Action::Cast(From::Hand(0), m as i32);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!((t.n(0, "Treasure"), t.n(0, "Lander")), (0, 1));
}

#[test]
fn sidisi_games_are_sound() {
    conserved(["sidisi", "gisa", "sai", "hermes"], 0..12);
    conserved(["sidisi", "satya", "borg", "zaffai"], 20..30);
    conserved(["sidisi"; 4], 40..52);
}
/// What draws in the end step counts for the race of the libraries like what draws in the upkeep, and so does what makes everybody draw.
#[test]
fn draws_at_any_time_count_in_the_race() {
    let set = |own: usize| {
        let mut t = T::of("hapatra");
        t.0.pl[0].cmd_zone = false;
        for p in 0..4 { let c = t.c("Swamp"); t.0.pl[p].library = vec![c; if p == 0 { own } else { 5 }]; }
        t.0.any.short = true;
        t
    };
    // (5 against 5: the one whose turn it is draws last)
    for (card, by, worse) in [("Sinister Gnarlbark", 0, true), ("Phyrexian Arena", 0, true), ("Outpost Siege", 0, true), ("Scrawling Crawler", 0, false), ("Howling Mine", 1, false), ("Sol Ring", 0, false)] {
        let mut t = set(5);
        assert!(t.0.race(0) > 0.0);
        t.put(by, card, 1);
        if card == "Outpost Siege" { let i = t.0.bf.iter().position(|m| m.ctrl == 0).unwrap(); t.0.bf[i].x = 1; }
        assert_eq!(t.0.race(0) < 0.0, worse, "{card}: {}", t.0.race(0));
    }
    // the end step of this very turn takes the last card, the next turn has none
    let mut t = set(2);
    t.put(0, "Sinister Gnarlbark", 1);
    let a = t.0.race(0);
    t.0.pl[0].library.pop();
    assert!(t.0.race(0) <= a && a <= -97.0, "{a}");
    // so it isn't cast
    let mut t = set(2);
    t.put(0, "Swamp", 5);
    t.hand(0, "Sinister Gnarlbark");
    t.0.main_phase();
    assert_eq!(t.n(0, "Sinister Gnarlbark"), 0);
    // with a library it is
    let mut t = set(40);
    t.put(0, "Swamp", 5);
    t.hand(0, "Sinister Gnarlbark");
    t.0.main_phase();
    assert_eq!(t.n(0, "Sinister Gnarlbark"), 1);
    // with an outlet it goes before the end step in which it would cost the game
    let mut t = set(1);
    for p in 1..4 { let c = t.c("Swamp"); t.0.pl[p].library = vec![c; 1]; }
    t.put(0, "Sinister Gnarlbark", 1);
    t.put(0, "High Market", 1);
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    assert_eq!((t.n(0, "Sinister Gnarlbark"), t.0.pl[0].library.len()), (0, 1));
}
