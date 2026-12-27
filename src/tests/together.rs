//! What the decks do to each other: rules of one new deck met by the cards of another.
use super::*;

const LOKI: &str = "Loki, God of Lies";
fn loki(lands: usize) -> T {
    let mut t = T::of("loki");
    t.put(0, "Mountain", lands);
    t.put(0, LOKI, 1);
    t
}
fn ctrl(t: &T, id: u32) -> u8 { t.0.bf[t.0.idx(id).unwrap()].ctrl }

#[test]
fn hexproof_from_abilities_does_not_stop_a_spell_that_takes() {
    let mut t = loki(1);
    let drake = t.put(1, "Volatile Stormdrake", 1);
    t.0.pl[0].library = vec![t.c("Mountain"); 9];
    t.hand(0, "Expedite");
    let a = Action::At(From::Hand(0), 0, drake);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!(ctrl(&t, drake), 0);
}
#[test]
fn a_gift_that_is_bound_cannot_be_thrown() {
    let mut t = loki(1);
    let big = t.put(1, "Rotting Regisaur", 1);
    let i = t.0.idx(big).unwrap();
    (t.0.bf[i].bound, t.0.bf[i].ctrl) = (true, 0);
    t.0.refresh();
    t.hand(0, "Thud");
    assert!(t.0.actions(0, false).iter().all(|a| a.cast().is_none_or(|(_, x)| x as u32 != big)));
}
#[test]
fn every_wheel_is_a_discard_for_the_monument() {
    for wheel in ["Reforge the Soul", "Windfall", "Raphael's Technique"] {
        let mut t = T::of("magar");
        t.0.pl.iter_mut().for_each(|q| q.library = vec![]);
        for p in 0..4 { t.0.pl[p].library = vec![t.c("Mountain"); 30] }
        t.put(0, "Monument to Endurance", 1);
        for l in ["Mountain", "Island"] { t.put(0, l, 6); }
        t.hand(0, wheel);
        for _ in 0..3 { t.hand(0, "Mountain") }
        t.0.act(0, Action::Cast(From::Hand(0), 0));
        // three discards, three rewards: a card, a Treasure, 3 life
        assert!(t.life(1) == 37 && t.n(0, "Treasure") == 1, "{wheel}: {} {}", t.life(1), t.n(0, "Treasure"));
    }
}
#[test]
fn infect_and_more_damage_together() {
    // (Artist's Talent at level 3: two more damage by a source with infect are two more poison counters)
    let mut t = loki(1);
    let id = t.put(0, "Phyrexian Vatmother", 1);
    let class = t.put(0, "Artist's Talent", 1);
    let i = t.0.idx(class).unwrap();
    t.0.bf[i].charge = 9;
    let v = t.0.view(t.0.idx(id).unwrap());
    t.0.dmg_player(1, 3, &v, false);
    assert_eq!((t.life(1), t.0.pl[1].poison), (40, 5));
}
/// The three new decks at one table, and each with two of the older ones.
#[test]
fn the_new_decks_together_are_sound() {
    conserved(["loki", "magar", "irenicus", "wort"], 300..308);
    conserved(["irenicus", "brago", "magar", "loki"], 310..316);
    conserved(["loki", "hapatra", "shigeki", "magar"], 320..326);
}
#[test]
fn a_blocker_that_is_taken_leaves_combat() {
    // Loki attacks with a Myr, Ghalta blocks, and he takes her: nobody is hurt, and the Myr stays blocked
    for tramples in [false, true] {
        let mut t = loki(1);
        let myr = t.put(0, "Palladium Myr", 1);
        let big = t.put(1, "Ghalta, Primal Hunger", 1);
        let i = t.0.idx(myr).unwrap();
        (t.0.bf[i].attacking, t.0.bf[i].blocked) = (Some(1), true);
        if tramples { t.0.bf[i].tkw |= TRAMPLE }
        let b = t.0.idx(big).unwrap();
        t.0.bf[b].blocking = true;
        t.0.refresh();
        t.0.fights = vec![(myr, vec![big])];
        t.0.claim(b, 0, true);
        assert!(!t.0.bf[b].blocking && t.0.fights[0].1.is_empty());
        t.0.combat_damage(&[(myr, 1, vec![big])]);
        assert!(t.0.idx(myr).is_some() && t.0.bf[t.0.idx(big).unwrap()].dmg == 0);
        assert_eq!(t.life(1), if tramples { 38 } else { 40 });
    }
    // one that stays with its controller still fights
    let mut t = loki(1);
    let myr = t.put(0, "Palladium Myr", 1);
    let big = t.put(1, "Ghalta, Primal Hunger", 1);
    let i = t.0.idx(myr).unwrap();
    t.0.bf[i].attacking = Some(1);
    t.0.combat_damage(&[(myr, 1, vec![big])]);
    assert!(t.0.idx(myr).is_none());
}
/// A creature that copies a spell as it enters (taken from Zaffai) and Irenicus's Vile Duplication make copies of each other: that has to stop somewhere.
#[test]
fn naru_meha_and_vile_duplication_come_to_an_end() {
    for mage in ["Naru Meha, Master Wizard", "Dualcaster Mage"] {
        let mut t = T::of("irenicus");
        t.put(0, "Island", 6);
        t.put(0, "Swarm Intelligence", 1); // the copy resolves while the spell is still waiting
        t.put(0, mage, 1);
        t.hand(0, "Irenicus's Vile Duplication");
        t.cast(0);
        let n = t.n(0, mage);
        assert!((3..=22).contains(&n), "{mage}: {n}");
    }
}

// ---- Vren and Sephiroth
#[test]
fn sephiroth_does_not_rest_when_vren_exiles_him() {
    const S: &str = "Sephiroth, Fallen Hero";
    let mut t = T::of("sephiroth");
    t.0.pl[0].cmd_zone = false;
    t.put(1, "Vren, the Relentless", 1);
    t.put(0, "Plains", 3);
    let v = t.put(0, "Spirited Companion", 1);
    let i = t.0.idx(v).unwrap();
    t.0.add_counters(i, 1);
    let s = t.put(0, S, 1);
    let i = t.0.idx(s).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert!(t.0.pl[0].cmd_zone && !t.0.pl[0].rests && t.0.pl[0].gy.is_empty());
    assert_eq!(t.0.vanished(1), 1);
    // what he gives up to return is exiled as well, and makes a Rat
    t.0.pl[0].cmd_zone = false;
    let c = t.c(S);
    t.0.pl[0].gy.push(c);
    t.0.pl[0].rests = true;
    t.0.act(0, Action::GyAbility(0, 0));
    t.0.settle();
    assert_eq!((t.n(0, S), t.n(0, "Spirited Companion"), t.0.pl[0].gy.len(), t.0.vanished(1)), (1, 0, 0, 2));
}
#[test]
fn a_creature_without_abilities_can_be_modified() {
    let mut t = T::of("sephiroth");
    let v = t.put(0, "Laelia, the Blade Reforged", 1);
    let i = t.0.idx(v).unwrap();
    t.0.add_counters(i, 1);
    t.put(1, "Vren, the Relentless", 1);
    let d = t.put(1, "Dress Down", 1);
    t.0.refresh();
    let m = &t.0.bf[t.0.idx(v).unwrap()];
    assert!(m.blank && m.kw & MODIFIED != 0 && m.kw & HASTE == 0);
    let i = t.0.idx(d).unwrap();
    t.0.leave(i, How::Exile);
    t.0.refresh();
    let m = &t.0.bf[t.0.idx(v).unwrap()];
    assert!(!m.blank && m.kw & MODIFIED != 0 && m.kw & HASTE != 0);
}
#[test]
fn laelia_grows_when_nashi_exiles_from_her_library() {
    let mut t = T::of("vren");
    for p in 0..4 { t.0.pl[p].hand.clear(); t.0.pl[p].library = vec![t.c("Swamp"); 20] }
    let l = t.put(1, "Laelia, the Blade Reforged", 1);
    let n = t.put(0, "Nashi, Moon Sage's Scion", 1);
    let (it, src) = (t.0.view(t.0.idx(n).unwrap()), t.0.view(t.0.idx(n).unwrap()));
    let fx = &t.0.def(src.card).r.trig.iter().find(|x| x.fx.iter().any(|f| matches!(f, crate::db::Fx::Moonlight))).unwrap().fx;
    let mut c = t.0.ctx(0, src);
    c.it = it;
    t.0.run(fx, &mut c);
    t.0.settle();
    assert_eq!(t.0.bf[t.0.idx(l).unwrap()].counters, 1);
}
/// Both at one table, with decks that fill graveyards, take creatures and count what dies.
#[test]
fn vren_and_sephiroth_together_are_sound() {
    conserved(["vren", "sephiroth", "brago", "wort"], 700..706);
    conserved(["sephiroth", "loki", "vren", "sidisi"], 710..716);
    conserved(["hapatra", "vren", "magar", "sephiroth"], 720..726);
}
