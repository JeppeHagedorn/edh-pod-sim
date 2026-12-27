use super::*;
use super::seat_choices::other;

const K: &str = "Kastral, the Windcrested";
const BIRD: &str = "Kastral Bird";

/// Player 0 plays Kastral, with these lands in play.
fn k(lands: &[(&str, usize)]) -> T {
    let mut t = T::of("kastral");
    for &(l, n) in lands { t.put(0, l, n); }
    t
}
fn play(t: &mut T, name: &str, x: i32) {
    t.0.pl[0].hand.clear();
    t.hand(0, name);
    t.cast(x);
    t.0.settle();
}
fn grave(t: &mut T, p: u8, names: &[&str]) {
    let v: Vec<CardId> = names.iter().map(|n| t.c(n)).collect();
    t.0.pl[p as usize].gy = v;
}

#[test]
fn kastral_triggers_for_each_player_hit() {
    let mut t = k(&[]);
    let c = t.put(0, K, 1);
    let b: Vec<u32> = (0..3).map(|_| t.put(0, BIRD, 1)).collect();
    t.hand(0, "Wingmate Roc");
    grave(&mut t, 0, &["Kangee, Sky Warden"]);
    t.hit(&[(c, 1), (b[0], 1), (b[1], 2), (b[2], 3)]);
    // two creatures from hand and graveyard, with a finality counter
    let n = t.n(0, "Wingmate Roc") + t.n(0, "Kangee, Sky Warden");
    assert!(n >= 1, "{n}");
    assert!(t.0.bf.iter().filter(|m| m.finality).count() == n);
    let i = t.0.bf.iter().position(|m| m.finality).unwrap();
    t.0.leave(i, How::Destroy);
    assert_eq!(t.0.pl[0].gone.len(), 1);
}
#[test]
fn kastral_without_a_bird_that_hits() {
    let mut t = k(&[]);
    t.put(0, K, 1);
    let a = t.put(0, "Emeria Angel", 1);
    t.hand(0, "Wingmate Roc");
    t.hit(&[(a, 1)]);
    assert_eq!((t.n(0, "Wingmate Roc"), t.0.pl[0].hand.len()), (0, 1));
    // a Bird that is no creature card on the battlefield does nothing either: Darksteel Mutation takes the ability
    let mut t = k(&[]);
    let c = t.put(0, K, 1);
    let b = t.put(0, BIRD, 1);
    let m = t.put(1, "Darksteel Mutation", 1);
    let i = t.0.idx(m).unwrap();
    t.0.bf[i].attached = c;
    t.0.refresh();
    assert!(t.0.bf[t.0.idx(c).unwrap()].blank);
    t.hand(0, "Wingmate Roc");
    t.hit(&[(b, 1)]);
    assert_eq!(t.n(0, "Wingmate Roc"), 0);
}
#[test]
fn the_attack_is_spread() {
    let mut t = k(&[]);
    t.put(0, K, 1);
    t.put(0, BIRD, 5);
    t.hand(0, "Wingmate Roc");
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert!(t.0.pl[1..].iter().filter(|q| q.life < 40).count() >= 2, "{:?}", t.0.pl.iter().map(|q| q.life).collect::<Vec<_>>());
}
#[test]
fn anthems_and_shifts() {
    let mut t = k(&[]);
    let b = t.put(0, BIRD, 1);
    t.put(0, "Favorable Winds", 1);
    t.put(0, "Air Nomad Legacy", 1);
    assert_eq!(t.pt(b), (3, 3));
    let e = t.put(0, "Empyrean Eagle", 1);
    assert_eq!((t.pt(b), t.pt(e)), ((4, 4), (4, 5)));
    t.put(0, "Gravitational Shift", 1);
    let m = t.put(1, "Magus of the Moat", 1);
    assert_eq!((t.pt(b), t.pt(m)), ((6, 4), (-2, 3)));
    t.put(0, "Murmuration", 1);
    assert_eq!(t.pt(b), (7, 5));
    let s = t.put(0, "Skycat Sovereign", 1);
    // two other fliers; +1 +1 +1 from the anthems, +2 from the Shift
    assert_eq!(t.pt(s), (1 + 2 + 3 + 2, 1 + 2 + 3));
}
#[test]
fn magus_of_the_moat_stops_the_ground() {
    let mut t = k(&[]);
    t.put(1, "Magus of the Moat", 1);
    let g = t.put(0, "Jubilant Skybonder", 1);
    let w = t.put(0, "Magus of the Moat", 1);
    let (g, w) = (t.0.idx(g).unwrap(), t.0.idx(w).unwrap());
    assert!(t.0.can_attack(&t.0.bf[g]) && !t.0.can_attack(&t.0.bf[w]));
}
#[test]
fn battle_screech_twice() {
    let mut t = k(&[("Plains", 4)]);
    t.put(0, "Emeria Angel", 1);
    play(&mut t, "Battle Screech", 0);
    assert_eq!((t.n(0, BIRD), t.0.pl[0].gy.len()), (2, 1));
    let a = Action::Cast(From::Gy(0), 0);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!((t.n(0, BIRD), t.0.pl[0].gy.len(), t.0.pl[0].gone.len()), (4, 0, 1));
    assert_eq!(t.0.bf.iter().filter(|m| m.tapped && m.types & CREATURE != 0).count(), 3);
    // two white creatures aren't enough, and a blue one doesn't count
    let mut t = k(&[]);
    t.put(0, BIRD, 2);
    t.put(0, "Storm Crow", 1);
    grave(&mut t, 0, &["Battle Screech"]);
    assert!(!t.0.legal(0, Action::Cast(From::Gy(0), 0)));
}
#[test]
fn collective_effort_escalates() {
    let mut t = k(&[("Plains", 3)]);
    t.put(0, BIRD, 2);
    t.put(1, "Lathliss, Dragon Queen", 1);
    t.put(1, "Dragon Tempest", 1);
    assert!({ t.hand(0, "Collective Effort"); t.0.legal(0, Action::Cast(From::Hand(0), 7)) });
    play(&mut t, "Collective Effort", 7);
    assert_eq!((t.n(1, "Lathliss, Dragon Queen"), t.n(1, "Dragon Tempest")), (0, 0));
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.counters == 1 && m.tapped).count(), 2);
    // one creature to tap: two modes at most; and no enchantment to destroy
    let mut t = k(&[("Plains", 3)]);
    t.put(0, BIRD, 1);
    t.put(1, "Lathliss, Dragon Queen", 1);
    t.hand(0, "Collective Effort");
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 5)) && !t.0.legal(0, Action::Cast(From::Hand(0), 7)) && !t.0.legal(0, Action::Cast(From::Hand(0), 2)));
}
/// Player 1 plays a spell, player 0 has these cards and mana.
fn theirs(hand: &[&str], lands: usize, mine: &[&str], spell: &str, mana: usize) -> T {
    let mut t = k(&[("Island", lands), ("Plains", lands)]);
    for h in hand { t.hand(0, h) }
    for m in mine { t.put(0, m, 1); }
    t.put(1, "Mountain", mana);
    t.0.active = 1;
    t.0.pl[1].hand.clear();
    t.hand(1, spell);
    assert!(t.0.legal(1, Action::Cast(From::Hand(0), 0)));
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    t.0.settle();
    t
}
const DRAGON: &str = "Lathliss, Dragon Queen";
const FIRE: &str = "Dragon Tempest";
#[test]
fn spell_queller_keeps_the_spell() {
    let t = theirs(&["Spell Queller"], 3, &[], "Thunderbreak Regent", 4);
    let i = t.0.bf.iter().position(|m| m.card == t.c("Spell Queller")).expect("no Queller");
    assert_eq!((t.0.bf[i].quelled.len(), t.0.pl[1].gy.len()), (1, 0));
    // it leaves: the owner casts it for free
    let mut t = t;
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert_eq!((t.n(1, "Thunderbreak Regent"), t.0.pl[1].gy.len()), (1, 0));
    // mana value 6 is too much
    let t = theirs(&["Spell Queller"], 3, &[], DRAGON, 6);
    assert_eq!((t.n(0, "Spell Queller"), t.n(1, DRAGON)), (0, 1));
}
#[test]
fn aven_interrupter_plots() {
    let mut t = theirs(&["Aven Interrupter"], 3, &[], "Utvara Hellkite", 8);
    assert_eq!((t.n(0, "Aven Interrupter"), t.n(1, "Utvara Hellkite"), t.0.pl[1].exile.len()), (1, 0, 1));
    let a = Action::Cast(From::Exile(0), 0);
    assert!(!t.0.legal(1, a), "the turn it was plotted");
    t.0.turn += 4;
    // for free, but {2} more because of the Interrupter
    assert!(!t.0.legal(1, a), "no mana left");
    for m in &mut t.0.bf { m.tapped = false }
    assert!(t.0.legal(1, a));
    t.0.act(1, a);
    assert_eq!((t.n(1, "Utvara Hellkite"), t.0.bf.iter().filter(|m| m.ctrl == 1 && m.tapped).count()), (1, 2));
}
#[test]
fn an_exiled_commander_goes_home() {
    let mut t = k(&[("Island", 3), ("Plains", 3)]);
    t.hand(0, "Aven Interrupter");
    t.put(1, "Mountain", 6);
    t.0.active = 1;
    t.0.act(1, Action::Cast(From::Cmd, 0));
    t.0.settle();
    assert_eq!((t.n(0, "Aven Interrupter"), t.n(1, DRAGON), t.0.pl[1].cmd_zone), (1, 0, true));
}
#[test]
fn the_familiar_asks_for_one() {
    // no mana left: countered
    let t = theirs(&[], 1, &["Judge's Familiar"], "Blasphemous Act", 9);
    assert_eq!((t.n(0, "Judge's Familiar"), t.0.pl[1].gy.len()), (0, 1));
    // with one more it isn't tried
    let mut t = theirs(&[], 1, &["Judge's Familiar"], FIRE, 2);
    assert_eq!((t.n(0, "Judge's Familiar"), t.n(1, FIRE)), (1, 1));
    let a = t.0.idx(t.0.bf.iter().find(|m| m.card == t.c("Judge's Familiar")).unwrap().id).unwrap();
    let a = Action::Ability(t.0.bf[a].id, 0, 0);
    assert_eq!(t.0.price(a), Some(1));
    t.put(1, "Mountain", 1);
    assert!(t.0.buys_off(1, Some(1), None) && !t.0.buys_off(1, Some(5), None));
}
#[test]
fn small_counterspells() {
    for (name, spell, mana, gone) in [("Mana Tithe", DRAGON, 6, true), ("Mana Tithe", DRAGON, 7, false), ("Miscast", "Hit the Mother Lode", 9, true), ("Miscast", "Hit the Mother Lode", 10, false), ("Miscast", DRAGON, 6, false), ("Strix Serenade", DRAGON, 6, true)] {
        let t = theirs(&[name], 1, &[], spell, mana);
        assert_eq!(t.0.pl[0].hand.is_empty(), gone, "{name} {spell} {mana}");
        if name == "Strix Serenade" { assert_eq!(t.n(1, "Swan Song Bird"), 1) }
    }
}
#[test]
fn aiming_costs_more() {
    let mut t = k(&[]);
    let b = t.put(0, BIRD, 1);
    let c = t.put(0, K, 1);
    t.put(0, "Jubilant Skybonder", 1);
    t.put(0, "Esior, Wardwing Familiar", 1);
    t.put(1, "Mountain", 4);
    t.0.by_spell = true;
    let at = |t: &T, id: u32| t.0.idx(id).unwrap();
    assert!(t.0.aim_tax_ok(at(&t, b), 1, true) && !t.0.aim_tax_ok(at(&t, c), 1, true) && t.0.aim_tax_ok(at(&t, c), 0, true));
    let i = at(&t, b);
    assert!(t.0.pay_aim_tax(i, 1));
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 1 && m.tapped).count(), 2);
    t.put(1, "Mountain", 3);
    let i = at(&t, c);
    assert!(t.0.pay_aim_tax(i, 1));
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 1 && m.tapped).count(), 7);
    // an ability costs nothing more
    t.0.by_spell = false;
    assert!(t.0.aim_tax_ok(i, 1, false));
}
#[test]
fn hawks_find_plains() {
    for theirs in [3, 1] {
        let mut t = k(&[("Island", 2)]);
        t.put(1, "Mountain", theirs);
        let h = t.put(0, "Cartographer's Hawk", 1);
        t.hit(&[(h, 1)]);
        let more = theirs > 2;
        assert_eq!((t.n(0, "Cartographer's Hawk"), t.0.pl[0].hand.len(), t.0.lands(0)), (!more as usize, more as usize, 2 + more as i32));
        if more { assert!(t.0.bf.last().unwrap().tapped) }
        let mut t = k(&[("Plains", 3)]);
        t.put(1, "Mountain", theirs + 2 * (theirs > 1) as usize);
        play(&mut t, "Scouting Hawk", 0);
        assert_eq!(t.0.lands(0), 3 + (theirs > 1) as i32);
    }
}
#[test]
fn second_card_and_second_spell() {
    let mut t = k(&[("Island", 5)]);
    t.put(0, "Faerie Mastermind", 1);
    t.put(0, "Gleaming Splendor", 1);
    for n in 1..=3 {
        t.0.draw(1, 1);
        t.0.settle();
        assert_eq!((t.0.pl[0].hand.len(), t.n(0, "Treasure")), ((n > 1) as usize, (n > 1) as usize), "{n} cards");
    }
    // two at once are two draws
    t.0.draw(2, 2);
    t.0.settle();
    assert_eq!(t.n(0, "Treasure"), 2);
    let mut t = k(&[("Island", 5)]);
    let s = t.put(0, "Ledger Shredder", 1);
    let before = t.0.pl[0].library.len();
    play(&mut t, "Harrier Strix", 0);
    assert_eq!(t.0.pl[0].library.len(), before);
    play(&mut t, "Harrier Strix", 0);
    assert_eq!(t.0.pl[0].library.len(), before - 1);
    let land = t.0.def(t.0.pl[0].gy[0]).types & LAND != 0;
    assert_eq!(t.0.bf[t.0.idx(s).unwrap()].counters, !land as i32);
    play(&mut t, "Harrier Strix", 0);
    assert_eq!(t.0.pl[0].library.len(), before - 1);
}
#[test]
fn duelists_heritage() {
    let mut t = k(&[]);
    t.put(0, "Duelist's Heritage", 1);
    let a = t.put(0, "Emeria Angel", 1);
    let b = t.put(0, BIRD, 1);
    t.hit(&[(a, 1), (b, 1)]);
    assert_eq!(t.life(1), 40 - 6 - 1);
    // in an attack on somebody else it helps, against its owner never
    for (at, dealt) in [(2u8, 12), (0, 6)] {
        let mut t = k(&[]);
        t.put(0, "Duelist's Heritage", 1);
        let d = t.put(1, DRAGON, 1);
        t.0.active = 1;
        t.0.phase = Phase::Combat;
        t.0.combats(Some(vec![(d, at)]));
        let n = 40 - t.life(at as usize);
        if at == 0 { assert_eq!(n, dealt) } else { assert!(n == 12 || n == 6) }
    }
}
#[test]
fn jackdaw_savior_returns_less() {
    let mut t = k(&[]);
    t.put(0, "Jackdaw Savior", 1);
    let a = t.put(0, "Emeria Angel", 1);
    grave(&mut t, 0, &["Wingmate Roc", "Spell Queller", "Emeria Angel", "Judge's Familiar"]);
    let i = t.0.idx(a).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    // mana value less than 4: the Queller (3) at best
    assert_eq!(t.n(0, "Spell Queller") + t.n(0, "Judge's Familiar"), 1);
    assert_eq!((t.n(0, "Wingmate Roc"), t.n(0, "Emeria Angel"), t.0.pl[0].gy.len()), (0, 0, 4));
    // a token has mana value 0
    let b = t.put(0, BIRD, 1);
    let n = t.0.pl[0].gy.len();
    let i = t.0.idx(b).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert_eq!(t.0.pl[0].gy.len(), n);
}
#[test]
fn aerie_counts_feathers() {
    let mut t = k(&[]);
    let s = t.put(0, "Soulcatchers' Aerie", 1);
    let b = t.put(0, BIRD, 2);
    let i = t.0.idx(b).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert_eq!(t.0.bf[t.0.idx(s).unwrap()].charge, 1);
    let j = t.0.bf.iter().position(|m| m.card == t.c(BIRD)).unwrap();
    assert_eq!((t.0.bf[j].p, t.0.bf[j].t), (2, 2));
    // somebody else's Bird goes to their graveyard, but gets +1/+1
    let o = t.put(1, "Storm Crow", 1);
    assert_eq!(t.pt(o), (2, 3));
    let i = t.0.idx(o).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert_eq!(t.0.bf[t.0.idx(s).unwrap()].charge, 1);
}
#[test]
fn wingmate_roc_waits_for_the_attack() {
    let mut t = k(&[("Plains", 5)]);
    play(&mut t, "Wingmate Roc", 0);
    assert_eq!(t.n(0, "Roc 3/4"), 0);
    let mut t = k(&[("Plains", 5)]);
    let b = t.put(0, BIRD, 1);
    t.hit(&[(b, 1)]);
    t.0.phase = Phase::Main2;
    play(&mut t, "Wingmate Roc", 0);
    assert_eq!(t.n(0, "Roc 3/4"), 1);
}
#[test]
fn senu_comes_back_attacking() {
    for (who, back) in [(K, true), ("Emeria Angel", false)] {
        let mut t = k(&[]);
        let a = t.put(0, who, 1);
        let s = t.put(0, "Senu, Keen-Eyed Protector", 1);
        t.0.act(0, Action::Ability(s, 0, 0));
        assert_eq!((t.life(0), t.0.pl[0].gone.len()), (42, 1));
        t.hit(&[(a, 1)]);
        assert_eq!(t.n(0, "Senu, Keen-Eyed Protector"), back as usize, "{who}");
        assert_eq!((1..4).map(|q| 40 - t.life(q)).sum::<i32>(), if back { 4 + 2 } else { 3 });
    }
}
#[test]
fn senu_dies_at_once_and_stays_away() {
    // (-1/-1 for its owner's creatures, and what dies is exiled)
    let mut t = k(&[]);
    let a = t.put(0, K, 1);
    t.put(1, "Kalitas, Traitor of Ghet", 1);
    t.put(0, "Heartless Summoning", 1);
    let c = t.c("Senu, Keen-Eyed Protector");
    t.0.pl[0].gone.push(c);
    t.hit(&[(a, 1)]);
    assert_eq!((t.n(0, "Senu, Keen-Eyed Protector"), t.0.pl[0].gone.len()), (0, 1));
}
#[test]
fn senu_face_down_stays_away() {
    let mut t = k(&[]);
    let a = t.put(0, K, 1);
    let c = t.c("Senu, Keen-Eyed Protector");
    t.0.pl[0].gone.push(c);
    t.0.pl[0].face_down.push(c);
    t.hit(&[(a, 1)]);
    assert_eq!(t.n(0, "Senu, Keen-Eyed Protector"), 0);
}
#[test]
fn perch_protection() {
    for gift in [0, 1] {
        let mut t = k(&[("Plains", 6)]);
        t.put(0, K, 1);
        play(&mut t, "Perch Protection", gift);
        assert_eq!(t.0.pl[0].gone.len(), 1);
        if gift == 0 {
            assert_eq!((t.n(0, "Perched Bird"), t.0.extra_turns.len()), (4, 0));
            continue
        }
        assert_eq!((t.0.bf.iter().filter(|m| m.ctrl == 0).count(), t.0.extra_turns.len()), (0, 1));
        let d = t.put(1, DRAGON, 1);
        t.0.active = 1;
        t.hit(&[(d, 0)]);
        t.0.pl[0].life -= 5;
        t.0.settle();
        assert_eq!(t.life(0), 40);
        t.0.active = 0;
        t.0.extra_turns.clear();
        t.0.begin_turn();
        assert_eq!((t.0.active, t.n(0, "Perched Bird"), t.n(0, K)), (0, 4, 1));
        assert!(t.0.pl[0].aegis.is_none());
    }
}
/// No extra turn for an opponent, and no round without a board, while nobody threatens anything (kastral,giada,lathliss,gisa, seed 170867).
#[test]
fn no_gift_without_danger() {
    let gifts = |t: &T| t.0.actions(0, false).into_iter().filter(|a| matches!(a, Action::Cast(From::Hand(_), 1))).count();
    let mut t = k(&[("Plains", 6)]);
    t.put(0, K, 1);
    t.hand(0, "Perch Protection");
    assert_eq!(gifts(&t), 0);
    assert!(t.0.actions(0, false).iter().any(|a| matches!(a, Action::Cast(From::Hand(_), 0))));
    t.put(1, DRAGON, 6);
    t.0.pl[0].life = 5;
    assert_eq!(gifts(&t), 1);
}
#[test]
fn perch_protection_answers_a_wipe() {
    for lands in [6, 5] {
        let mut t = k(&[("Plains", lands)]);
        t.put(0, K, 1);
        t.put(0, BIRD, 4);
        t.put(0, "Emeria Angel", 2);
        t.hand(0, "Perch Protection");
        t.put(1, "Mountain", 9);
        t.0.active = 1;
        t.0.pl[1].hand.clear();
        t.hand(1, "Blasphemous Act");
        t.0.act(1, Action::Cast(From::Hand(0), 0));
        t.0.settle();
        t.0.active = 0;
        t.0.begin_turn();
        assert_eq!((t.n(0, BIRD), t.n(0, "Perched Bird")), if lands == 6 { (4, 4) } else { (0, 0) });
    }
}
#[test]
fn winnowing_keeps_a_type() {
    let mut t = k(&[("Plains", 6)]);
    t.put(0, BIRD, 3);
    t.put(0, "Emeria Angel", 1);
    t.put(1, DRAGON, 1);
    t.put(1, "Utvara Hellkite", 1);
    t.put(1, "Jubilant Skybonder", 1);
    play(&mut t, "Winnowing", 0);
    assert_eq!(t.n(0, BIRD) + 3 * t.n(0, "Emeria Angel"), 3);
    // the weakest type stays
    assert_eq!((t.n(1, "Jubilant Skybonder"), t.n(1, DRAGON), t.n(1, "Utvara Hellkite")), (1, 0, 0));
}
#[test]
fn riot_control_and_prahv() {
    let mut t = k(&[("Plains", 6)]);
    let d = t.put(1, DRAGON, 1);
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].attacking = Some(0);
    t.0.active = 1;
    t.0.phase = Phase::Combat;
    play(&mut t, "Riot Control", 0);
    assert_eq!(t.life(0), 41);
    t.hit(&[(d, 0)]);
    assert_eq!(t.life(0), 41);
    t.0.begin_turn();
    assert!(!t.0.pl[0].calm);
    let mut t = k(&[("Plains", 5), ("Island", 1)]);
    let s = t.put(0, "Prahv, Spires of Order", 1);
    let d = t.put(1, DRAGON, 1);
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].attacking = Some(0);
    t.0.active = 1;
    t.0.phase = Phase::Combat;
    t.0.act(0, Action::Ability(s, 0, 0));
    t.0.refresh();
    assert!(t.0.bf[t.0.idx(d).unwrap()].kw & MUTE != 0);
}
#[test]
fn moorland_haunt_and_the_havens() {
    let mut t = k(&[("Plains", 1), ("Island", 1)]);
    let h = t.put(0, "Moorland Haunt", 1);
    let a = Action::Ability(h, 0, 0);
    grave(&mut t, 0, &["Wrath of God"]);
    assert!(!t.0.legal(0, a));
    grave(&mut t, 0, &["Wrath of God", "Harrier Strix"]);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!((t.n(0, "Haunt Spirit"), t.0.pl[0].gy.len(), t.0.pl[0].gone.len()), (1, 1, 1));
    let mut t = k(&[]);
    t.put(0, "The Grey Havens", 1);
    t.hand(0, "Mana Tithe");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)) || t.0.def(t.c("Mana Tithe")).hold);
    let w = db().cards[t.c("Mana Tithe") as usize].cost;
    assert!(!t.0.can_pay(0, &w, None, 0));
    grave(&mut t, 0, &["Kangee, Sky Warden"]);
    assert!(t.0.can_pay(0, &w, None, 0));
}
#[test]
fn seal_of_the_guildpact() {
    let mut t = k(&[]);
    t.put(0, "Seal of the Guildpact", 1);
    let cost = |t: &T, n: &str| t.0.spell_cost(0, t.c(n), From::Hand(0), 0).mv();
    assert_eq!((cost(&t, K), cost(&t, "Emeria Angel"), cost(&t, "Mana Tithe"), cost(&t, "Sol Ring")), (3, 3, 1, 1));
    t.put(0, "Warden of Evos Isle", 1);
    assert_eq!((cost(&t, "Emeria Angel"), cost(&t, "Favorable Winds")), (2, 1));
    let i = t.0.bf.iter().position(|m| m.seal != 0).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.pl[0].drawn = 2;
    assert_eq!(cost(&t, "Gwaihir the Windlord"), 3);
}
#[test]
fn removal_at_attackers() {
    let mut t = k(&[("Plains", 2)]);
    let d = t.put(1, DRAGON, 1);
    t.0.active = 1;
    t.hand(0, "Condemn");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].attacking = Some(2);
    let s = t.put(0, "Soul Snare", 1);
    t.0.phase = Phase::Combat;
    // it attacks somebody else
    assert!(!t.0.legal(0, Action::Ability(s, 0, 0)) && t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].attacking = Some(0);
    assert!(t.0.legal(0, Action::Ability(s, 0, 0)));
    t.cast(0);
    assert_eq!((t.n(1, DRAGON), t.life(1)), (0, 46));
}
#[test]
fn keeper_strix_and_route() {
    let mut t = k(&[("Island", 5), ("Plains", 2)]);
    let q = t.put(0, "Keeper of the Nine Gales", 1);
    t.put(0, BIRD, 1);
    t.put(1, DRAGON, 1);
    assert!(!t.0.legal(0, Action::Ability(q, 0, 0)));
    t.put(0, BIRD, 1);
    t.0.act(0, Action::Ability(q, 0, 0));
    assert_eq!((t.n(1, DRAGON), t.0.bf.iter().filter(|m| m.ctrl == 0 && m.tapped).count()), (0, 3));
    play(&mut t, "Migratory Route", 0);
    assert_eq!(t.n(0, BIRD), 6);
    t.put(1, "Storm Crow", 1);
    for m in &mut t.0.bf { m.tapped = false }
    play(&mut t, "Airborne Aid", 0);
    assert_eq!(t.0.pl[0].hand.len(), 8);
}
#[test]
fn smaller_birds() {
    // Kangee, the Crafter, Military Intelligence, Thrummingbird
    let mut t = k(&[]);
    let g = t.put(0, "Kangee, Sky Warden", 1);
    let b = t.put(0, BIRD, 1);
    let h = t.put(0, "Thrummingbird", 1);
    let i = t.0.idx(b).unwrap();
    t.0.bf[i].counters = 1;
    t.put(0, "Curiosity Crafter", 1);
    t.put(0, "Military Intelligence", 1);
    t.hit(&[(g, 1), (b, 1), (h, 1)]);
    assert_eq!((t.life(1), t.0.pl[0].hand.len(), t.0.bf[t.0.idx(b).unwrap()].counters), (40 - 5 - 4 - 3, 2, 2));
    // Emeria Angel, the Watcher
    let w = t.put(0, "Watcher of the Spheres", 1);
    t.put(0, "Emeria Angel", 1);
    t.0.pl[0].hand.clear();
    t.hand(0, "Plains");
    t.0.phase = Phase::Main2;
    t.0.act(0, Action::Land(From::Hand(0)));
    t.0.settle();
    assert_eq!((t.n(0, BIRD), t.pt(w)), (2, (3, 3)));
}
#[test]
fn murmuration_counts_spells() {
    let mut t = k(&[("Plains", 5), ("Island", 1)]);
    play(&mut t, "Murmuration", 0);
    play(&mut t, "Harrier Strix", 0);
    t.0.end_turn();
    assert_eq!(t.n(0, "Storm Crow"), 2);
}
#[test]
fn benders_waterskin_untaps_in_every_turn() {
    let mut t = k(&[]);
    let w = t.put(0, "Bender's Waterskin", 1);
    let i = t.0.idx(w).unwrap();
    t.0.bf[i].tapped = true;
    t.0.active = 1;
    t.0.begin_turn();
    assert!(!t.0.bf[t.0.idx(w).unwrap()].tapped);
}
#[test]
fn kastral_games_are_sound() {
    conserved(["kastral", "gisa", "sai", "hermes"], 0..12);
    conserved(["kastral", "satya", "borg", "zaffai"], 20..30);
    conserved(["kastral"; 4], 40..52);
}

// ---- a person in the seat decides otherwise
#[test]
fn a_person_chooses_for_kastral() {
    let hit = |t: &mut T| {
        let c = t.put(0, K, 1);
        t.hand(0, "Wingmate Roc");
        t.hand(0, "Harrier Strix");
        grave(t, 0, &["Kangee, Sky Warden"]);
        t.hit(&[(c, 1)]);
    };
    let t = other("kastral", "Choose one", &["Draw a card"], hit);
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].gy.len()), (3, 1));
    let t = other("kastral", "finality", &["Harrier Strix"], hit);
    assert_eq!((t.n(0, "Harrier Strix"), t.0.pl[0].hand.len()), (1, 1));
}
#[test]
fn a_person_plays_the_other_choices() {
    let t = other("kastral", "gains double strike", &["Wingmate Roc"], |t| {
        t.put(0, "Duelist's Heritage", 1);
        let (a, c) = (t.put(0, "Emeria Angel", 1), t.put(0, "Wingmate Roc", 1));
        t.hit(&[(a, 1), (c, 1)]);
    });
    assert_eq!(t.life(1), 40 - 3 - 6 - 0);
    let t = other("kastral", "two colours", &["Red", "Green"], |t| {
        t.put(0, "Plains", 5);
        t.hand(0, "Seal of the Guildpact");
        t.cast(0);
    });
    assert_eq!(t.0.spell_cost(0, t.c(K), From::Hand(0), 0).mv(), 5);
    let t = other("kastral", "Return which", &["Judge's Familiar"], |t| {
        t.put(0, "Jackdaw Savior", 1);
        let a = t.put(0, "Emeria Angel", 1);
        grave(t, 0, &["Spell Queller", "Judge's Familiar"]);
        let i = t.0.idx(a).unwrap();
        t.0.leave(i, How::Destroy);
        t.0.settle();
    });
    assert_eq!(t.n(0, "Judge's Familiar"), 1);
    let t = other("kastral", "draw a card", &["P2 lathliss and P3"], |t| {
        t.put(0, "Plains", 3);
        let s = t.put(0, "Gleaming Splendor", 1);
        t.0.act(0, Action::Ability(s, 0, 0));
    });
    assert_eq!(t.0.pl[0].hand.len(), 0);
    let t = other("kastral", "which creature stays", &["Emeria Angel"], |t| {
        t.put(0, "Plains", 6);
        t.put(0, BIRD, 7);
        t.put(0, "Emeria Angel", 1);
        t.hand(0, "Winnowing");
        t.cast(0);
    });
    assert_eq!((t.n(0, BIRD), t.n(0, "Emeria Angel")), (0, 1));
    let t = other("kastral", "Who takes an extra turn", &["player 3"], |t| {
        t.put(0, "Plains", 6);
        t.put(1, DRAGON, 1);
        t.hand(0, "Perch Protection");
        t.cast(1);
    });
    assert_eq!(t.0.extra_turns, vec![3]);
    let t = other("kastral", "Which player?", &["player 2"], |t| {
        t.put(0, "Plains", 3);
        let _ = (t.put(0, BIRD, 1), t.put(2, BIRD, 1));
        t.hand(0, "Collective Effort");
        t.cast(4);
    });
    assert_eq!(t.0.bf.iter().find(|m| m.counters == 1).unwrap().ctrl, 2);
}
#[test]
fn a_person_with_this_deck() {
    const ALL: [&str; 17] = ["ghalta", "giada", "gisa", "lathliss", "sai", "zaffai", "borg", "satya", "gornog", "hermes", "wort", "sidisi", "brago", "hapatra", "alexios", "lightpaws", "shigeki"];
    let n: u64 = std::env::var("COUNT").ok().and_then(|x| x.parse().ok()).unwrap_or(3);
    for seed in 300..300 + n {
        let seat = (seed % 4) as u8;
        let mut pod = [0, 2, 5, 9].map(|j| ALL[(seed as usize * 3 + j) % 17]);
        pod[seat as usize] = "kastral";
        super::seat::plays_in(pod, seat, seed, crate::human::Auto::Hints, 4);
        super::seat::plays_in(pod, seat, seed + 1000, crate::human::Auto::Random(Rng(seed)), 4);
    }
}
#[test]
fn a_land_that_enters_untapped_now_goes_first_whatever_the_deck() {
    // two basics and nothing to cast: the land that would enter tapped later enters untapped only now, or the other way round
    let mut t = T::of("kastral");
    t.0.pl[0].cmd_zone = false;
    let c = t.0.db.cards.iter().position(|d| d.name == "Deserted Beach").unwrap() as CardId;
    t.0.pl[0].hand.push(c);
    t.hand(0, "Island");
    t.hand(0, "Counterspell");
    t.put(0, "Island", 1);
    // Counterspell needs an untapped second land: Deserted Beach enters tapped with one other land
    assert!(matches!(t.0.pick_land(0), Some(From::Hand(1))));
}
#[test]
fn pariah_goes_on_what_can_not_be_destroyed() {
    let mut t = T::of("lightpaws");
    t.0.pl[0].cmd_zone = false;
    t.put(0, "Plains", 5);
    let small = t.put(1, "Dragonlord's Servant", 1);
    t.put(2, "Thunderbreak Regent", 1);
    t.hand(0, "Darksteel Mutation");
    let i = t.0.idx(small).unwrap();
    t.0.bf[i].tkw |= INDESTRUCTIBLE;
    t.0.bf[i].kw |= INDESTRUCTIBLE;
    let c = t.c("Pariah");
    let q = t.0.db.cards[c as usize].r.equip.as_ref().unwrap();
    assert_eq!(t.0.pick_aura_target(0, q, 0), t.0.idx(small));
}
#[test]
fn frantic_search_is_free_with_three_lands() {
    for (lands, cast) in [(3, true), (2, false)] {
        let mut t = T::of("kastral");
        t.0.pl[0].hand.clear();
        t.0.pl[0].cmd_zone = false;
        t.put(0, "Island", lands);
        t.put(0, "Sol Ring", 1);
        for n in ["Frantic Search", "Island", "Island"] { t.hand(0, n) }
        t.0.pl[0].land_drops = 0;
        t.0.phase = Phase::Main2;
        t.0.main_phase();
        assert_eq!(!t.0.pl[0].hand.contains(&t.c("Frantic Search")), cast, "{lands}");
    }
}
