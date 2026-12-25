//! Shigeki's deck: the endless loop (the check for it, playing it, what it wins with), its mana, its answers.
use super::*;

const SHIGEKI: &str = "Shigeki, Jukai Visionary";
const HARVEST: &str = "Early Harvest";
const DRUID: &str = "Llanowar Druid";
const KEEPER: &str = "Keeper of Progenitus";
const PEERLESS: &str = "Peerless Recycling";
const FIRE: &str = "Dragonlord's Servant"; // {1}{R} 1/3

fn t0() -> T { T::of("shigeki") }
fn forests(n: usize) -> T { let mut t = t0(); t.put(0, "Forest", n); t }
fn grave(t: &mut T, p: u8, names: &[&str]) { for n in names { let c = t.c(n); t.0.pl[p as usize].gy.push(c) } }
fn library(t: &mut T, p: u8, names: &[&str]) { t.0.pl[p as usize].library = names.iter().rev().map(|n| t.c(n)).collect(); }
fn count(t: &T, cards: &[CardId], name: &str) -> usize { cards.iter().filter(|&&c| c == t.c(name)).count() }
fn in_hand(t: &T, name: &str) -> usize { count(t, &t.0.pl[0].hand, name) }
fn in_grave(t: &T, name: &str) -> usize { count(t, &t.0.pl[0].gy, name) }
fn at<'a>(t: &'a T, id: u32) -> &'a Perm { &t.0.bf[t.0.idx(id).unwrap()] }
fn pool(t: &T) -> i32 { t.0.pl[0].pool.iter().sum() }
/// everything untapped, these cards, Shigeki in hand ("hand"), "graveyard", "battlefield" or "command"
fn pos(n: usize, hand: &[&str], gy: &[&str], at: &str, field: &[&str]) -> T {
    let mut t = forests(n);
    t.0.pl[0].hand.clear();
    for f in field { t.put(0, f, 1); }
    for h in hand { t.hand(0, h) }
    grave(&mut t, 0, gy);
    t.0.pl[0].cmd_zone = at == "command";
    match at { "hand" => t.hand(0, SHIGEKI), "graveyard" => { grave(&mut t, 0, &[SHIGEKI]); t.0.pl[0].stays_down = true } "battlefield" => { t.put(0, SHIGEKI, 1); } _ => {} }
    t.0.refresh();
    t
}
fn net(t: &T) -> Option<i32> { t.0.loop_plan(0).map(|p| p.net) }
fn play(t: &mut T, x: i32) {
    let a = Action::Cast(From::Hand(t.0.pl[0].hand.len() - 1), x);
    assert!(t.0.legal(0, a), "not castable");
    t.0.act(0, a);
}
#[test]
fn what_cannot_be_paid_for_is_not_wasted() {
    let mut t = pos(0, &[HARVEST], &[], "command", &[]);
    let c = t.c(HARVEST);
    t.0.wasted(0, &crate::game::shigeki::Step::Cast(c, vec![]));
    assert_eq!((in_hand(&t, HARVEST), in_grave(&t, HARVEST)), (1, 0));
}
fn channel(t: &mut T, x: i32) {
    let h = t.0.pl[0].hand.iter().position(|&c| c == t.c(SHIGEKI)).unwrap();
    let a = Action::HandAbilityX(h, 1, x);
    assert!(t.0.legal(0, a), "no Channel for {x}");
    t.0.act(0, a);
}

// ---- the check
#[test]
fn early_harvest_needs_twelve_forests() {
    assert_eq!(net(&pos(12, &[HARVEST], &["Regrowth"], "hand", &[])), Some(1));
    assert_eq!(net(&pos(11, &[HARVEST], &["Regrowth"], "hand", &[])), None);
    // one piece missing
    assert_eq!(net(&pos(20, &[HARVEST], &[], "hand", &[])), None);
    assert_eq!(net(&pos(20, &[], &["Regrowth"], "hand", &[])), None);
    // Revive returns only green cards: Shigeki is one
    assert_eq!(net(&pos(12, &[HARVEST], &["Revive"], "hand", &[])), Some(1));
}
#[test]
fn other_untappers() {
    assert_eq!(net(&pos(14, &["Rude Awakening"], &["Regrowth"], "hand", &[])), Some(1));
    assert_eq!(net(&pos(13, &["Rude Awakening"], &["Regrowth"], "hand", &[])), None);
    // the Druid needs haste
    assert_eq!(net(&pos(12, &[DRUID], &["Regrowth"], "hand", &["Skateboard"])), Some(1));
    assert_eq!(net(&pos(11, &[DRUID], &["Regrowth"], "hand", &["Skateboard"])), None);
    assert_eq!(net(&pos(16, &[DRUID], &["Regrowth"], "hand", &[])), None);
    assert_eq!(net(&pos(11, &[DRUID], &["Regrowth"], "hand", &["Thousand-Year Elixir"])), Some(1));
    // Greaves equip for nothing
    assert_eq!(net(&pos(11, &[DRUID], &["Regrowth"], "hand", &["Lightning Greaves"])), Some(1));
}
#[test]
fn two_regrowths_need_fewer_lands() {
    assert!(net(&pos(10, &[HARVEST, "Revive"], &["Regrowth"], "hand", &[])).is_some());
    assert!(net(&pos(9, &[HARVEST, "Revive"], &["Regrowth"], "hand", &[])).is_none());
}
#[test]
fn a_keeper_doubles_the_forests() {
    assert_eq!(net(&pos(6, &[HARVEST], &["Regrowth"], "hand", &[KEEPER])), Some(1));
    assert_eq!(net(&pos(5, &[HARVEST], &["Regrowth"], "hand", &[KEEPER])), None);
    // from hand: four Forests pay for it, the others make two each
    assert!(net(&pos(9, &[HARVEST, KEEPER], &["Regrowth"], "hand", &[])).is_some());
}
#[test]
fn shigeki_from_everywhere() {
    // on the battlefield it goes back to hand first; summoning sick it needs haste
    let t = pos(12, &[HARVEST], &["Regrowth"], "battlefield", &[]);
    assert!(net(&t).is_some());
    let mut t = pos(12, &[HARVEST], &["Regrowth"], "battlefield", &[]);
    t.0.bf.last_mut().unwrap().sick = true;
    assert!(net(&t).is_none());
    assert!(net(&pos(14, &[HARVEST], &["Regrowth"], "command", &[])).is_none());
    assert!(net(&pos(14, &[HARVEST], &["Regrowth"], "command", &["Skateboard"])).is_some());
    // from the graveyard with a regrowth in hand
    assert!(net(&pos(14, &[HARVEST, "Regrowth"], &[], "graveyard", &[])).is_some());
    assert!(net(&pos(14, &[HARVEST], &["Regrowth"], "graveyard", &[])).is_none());
}
#[test]
fn rofellos_gift_needs_a_card_to_show() {
    assert!(net(&pos(11, &[HARVEST], &["Rofellos's Gift"], "hand", &[])).is_none());
    assert!(net(&pos(11, &[HARVEST, "Arbor Elf"], &["Rofellos's Gift"], "hand", &[])).is_some());
    // or the first Channel brings one, for {2} more
    assert!(net(&pos(14, &[HARVEST], &["Rofellos's Gift", "Arbor Elf"], "hand", &[])).is_some());
}
#[test]
fn a_break_even_loop_wins_only_with_two_cards_to_return() {
    // Peerless Recycling's gift needs two targets each round: with Early Harvest alone Shigeki is the only one
    assert_eq!(net(&pos(11, &[HARVEST], &[PEERLESS], "hand", &[])), None);
    assert_eq!(net(&pos(12, &[HARVEST], &[PEERLESS], "hand", &[])), Some(1));
}

// ---- playing it
#[test]
fn the_loop_wins_with_a_way_through_the_library() {
    let mut t = pos(12, &[HARVEST], &["Regrowth", "Grapple with the Past"], "hand", &[]);
    assert!(t.0.actions(0, false).contains(&Action::Loop));
    t.0.act(0, Action::Loop);
    assert!(t.0.over && t.0.pl[0].alive);
    assert_eq!(t.0.stats.looped[0].1, 3);
}
#[test]
fn without_an_outlet_it_is_only_mana() {
    let mut t = pos(12, &[HARVEST], &["Regrowth", "Boreal Druid"], "hand", &[]);
    t.0.act(0, Action::Loop);
    assert!(!t.0.over && t.0.pl[0].endless && pool(&t) >= 200);
    assert_eq!(in_hand(&t, SHIGEKI) + in_hand(&t, "Boreal Druid"), 2);
    assert!(!t.0.actions(0, false).contains(&Action::Loop));
}
#[test]
fn shriekhorn_mills_everybody() {
    let mut t = pos(12, &[HARVEST], &["Regrowth", "Shriekhorn", "Voracious Varmint"], "hand", &[]);
    t.0.act(0, Action::Loop);
    assert!(!t.0.over);
    assert!((1..4).all(|q| t.0.pl[q].library.is_empty() && t.0.pl[q].alive));
    t.0.finish_turn();
    for _ in 0..3 { if !t.0.over { t.0.begin_turn(); t.0.finish_turn(); } }
    assert!(t.0.over && t.0.pl[0].alive);
}
#[test]
fn long_openings_are_played_out() {
    // Keeper from the graveyard, equipment from hand, the Druid, two regrowths; the loop is really played, so mana and cards must fit
    for t in [
        pos(10, &[HARVEST, "Revive", KEEPER], &["Regrowth"], "hand", &[]),
        pos(12, &[HARVEST], &["Regrowth", KEEPER, "True Ancestry"], "battlefield", &[]),
        pos(14, &[DRUID, "Lavaspur Boots"], &["Regrowth", HARVEST], "command", &["Shang-Chi, Master of Kung Fu"]),
        pos(13, &["Rude Awakening", HARVEST], &["Call Damage Control", DRUID, "Skateboard"], "hand", &["Emerald Medallion"]),
        pos(14, &[HARVEST, "Evolution Charm"], &["Say Its Name", PEERLESS, DRUID], "graveyard", &["Lightning Greaves"]),
        pos(8, &[HARVEST, "Bala Ged Recovery"], &["Regrowth", DRUID], "command", &[KEEPER, "Skateboard", "Thousand-Year Elixir", "Joraga Treespeaker"]),
    ] {
        let mut t = t;
        let plan = t.0.loop_plan(0).expect("a loop");
        t.0.log = Some(vec![]);
        t.0.act(0, Action::Loop);
        assert!(t.0.pl[0].endless, "{plan:?}\n{}", t.0.log.as_ref().unwrap().join("\n"));
    }
}
#[test]
fn a_counterspell_breaks_it() {
    // (Hermes's deck has counterspells)
    let k = |s: &str| db().decks.iter().position(|d| d.slug == s).unwrap();
    let game = |veil: bool| {
        let mut t = T(Game::new(db(), set(), &[k("shigeki"), k("hermes"), k("lathliss"), k("lathliss")], 7));
        t.0.turn = 1;
        for q in &mut t.0.pl { q.hand.clear() }
        t.put(0, "Forest", 12);
        t.put(1, "Island", 6);
        for c in [HARVEST, SHIGEKI] { t.hand(0, c) }
        if veil { t.hand(0, "Veil of Summer") }
        t.0.pl[0].cmd_zone = false;
        grave(&mut t, 0, &["Regrowth", "Grapple with the Past"]);
        t.hand(1, "Counterspell");
        t.0.refresh();
        t.0.act(0, Action::Loop);
        t
    };
    if db().index.contains_key("Counterspell") {
        let t = game(false);
        assert!(!t.0.over && !t.0.pl[0].endless);
        let t = game(true);
        assert!(t.0.over, "Veil of Summer makes the spells uncounterable");
    }
}

// ---- Shigeki
#[test]
fn shigeki_digs_and_returns_to_hand() {
    let mut t = pos(2, &[], &[], "battlefield", &[]);
    library(&mut t, 0, &["Regrowth", "Forest", "Reap", "Revive", "Skateboard"]);
    let id = t.0.bf.last().unwrap().id;
    t.0.act(0, Action::Ability(id, 0, 0));
    assert_eq!((t.n(0, "Forest"), in_hand(&t, SHIGEKI), t.0.pl[0].gy.len(), t.0.pl[0].library.len()), (3, 1, 3, 1));
    assert!(t.0.bf.iter().filter(|m| m.card == t.c("Forest")).all(|m| m.tapped));
    assert_eq!(t.0.pl[0].tax, 0);
}
#[test]
fn channel_returns_x_nonlegendary_cards() {
    let mut t = pos(6, &[], &["Regrowth", "Revive", "Shang-Chi, Master of Kung Fu"], "hand", &[]);
    assert!(!t.0.can_channel(0, 0, 1, 3));
    channel(&mut t, 2);
    assert_eq!((in_hand(&t, "Regrowth"), in_hand(&t, "Revive"), t.untapped(0)), (1, 1, 0));
    // outside the loop Shigeki goes to the command zone
    assert!(t.0.pl[0].cmd_zone && in_grave(&t, SHIGEKI) == 0);
    // dead: to the command zone as any commander
    let mut t = pos(0, &[], &[], "battlefield", &[]);
    t.0.leave(0, How::Destroy);
    assert!(t.0.pl[0].cmd_zone);
}
#[test]
fn shang_chi_pays_only_for_abilities_of_creatures() {
    let mut t = pos(2, &["Regrowth"], &["Revive"], "hand", &["Shang-Chi, Master of Kung Fu"]);
    assert!(t.0.can_channel(0, t.0.pl[0].hand.len() - 1, 1, 1));
    t.put(0, "Skateboard", 1);
    let sc = t.0.bf[2].id;
    assert_eq!(t.0.def(at(&t, sc).card).name, "Shang-Chi, Master of Kung Fu");
    // Forests 2: a third mana for a spell isn't there
    t.0.pl[0].hand.clear();
    t.hand(0, HARVEST);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    // creatures use {T} abilities at once, but don't attack
    let mut t = pos(2, &[], &[], "battlefield", &["Shang-Chi, Master of Kung Fu"]);
    let id = t.0.bf.last().unwrap().id;
    t.0.bf.last_mut().unwrap().sick = true;
    t.0.active = 0;
    assert!(t.0.legal(0, Action::Ability(id, 0, 0)) && !t.0.can_attack(at(&t, id)));
    t.0.act(0, Action::Ability(id, 0, 0));
    // its mana went first
    assert_eq!(t.0.bf.iter().filter(|m| m.card == t.c("Forest") && !m.tapped).count(), 2);
}

// ---- mana
#[test]
fn auras_and_keepers_make_lands_better() {
    let mut t = forests(3);
    t.0.pl[0].hand.clear();
    t.hand(0, "Wild Growth");
    play(&mut t, 0);
    assert_eq!(t.0.mana_available(0), 3);
    t.hand(0, "Overgrowth");
    play(&mut t, 0);
    assert!(t.0.bf.iter().filter(|m| m.attached != 0).all(|m| m.attached == t.0.bf.iter().find(|m| m.attached != 0).unwrap().attached));
    for m in &mut t.0.bf { m.tapped = false }
    assert_eq!(t.0.mana_available(0), 6);
    t.put(0, KEEPER, 1);
    assert_eq!(t.0.mana_available(0), 9);
    t.put(0, "Arbor Elf", 1);
    assert_eq!(t.0.mana_available(0), 14);
    // everybody's Mountains too
    t.put(1, "Mountain", 1);
    assert_eq!(t.0.mana_available(1), 2);
}
#[test]
fn joraga_levels_up() {
    let mut t = forests(10);
    let j = t.put(0, "Joraga Treespeaker", 1);
    t.put(0, "Llanowar Elves", 1);
    assert_eq!((t.0.mana_available(0), t.pt(j)), (11, (1, 1)));
    t.0.act(0, Action::Ability(j, 0, 0));
    assert_eq!((t.0.mana_available(0), t.pt(j)), (11, (1, 2)));
    let i = t.0.idx(j).unwrap();
    t.0.bf[i].charge = 5;
    t.0.refresh();
    assert_eq!((t.0.mana_available(0), t.pt(j)), (12, (1, 4)));
}
#[test]
fn untapping_taps_first() {
    let mut t = pos(5, &[HARVEST], &[], "command", &[]);
    t.cast(0);
    assert_eq!((pool(&t), t.untapped(0)), (2, 5));
    let mut t = pos(5, &[], &[], "command", &[DRUID, "Ominous Cemetery"]);
    let d = t.0.bf[5].id;
    t.0.act(0, Action::Ability(d, 0, 0));
    assert_eq!((pool(&t), t.untapped(0), in_grave(&t, DRUID)), (5, 6, 1));
    let mut t = pos(8, &["Rude Awakening"], &[], "command", &[]);
    t.cast(1);
    assert_eq!((pool(&t), t.untapped(0)), (0, 8));
    assert!(t.0.bf.iter().all(|m| (m.p, m.t) == (2, 2) && t.0.can_attack(m)));
}
#[test]
fn halfling_makes_the_commander_uncounterable() {
    let mut t = pos(1, &[], &[], "command", &["Delighted Halfling"]);
    assert!(t.0.legal(0, Action::Cast(From::Cmd, 0)));
    t.hand(0, "Regrowth");
    grave(&mut t, 0, &["Reap"]);
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)), "colourless for the generic part");
    let mut t = pos(0, &["Arbor Elf"], &[], "command", &["Delighted Halfling"]);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.0.refresh();
}
#[test]
fn elixir_untaps_and_medallion_discounts() {
    let mut t = pos(1, &[], &[], "command", &["Emerald Medallion"]);
    t.hand(0, "Regrowth");
    grave(&mut t, 0, &["Reap"]);
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    let mut t = pos(3, &[], &[], "command", &["Thousand-Year Elixir", "Arbor Elf"]);
    let (e, a) = (t.0.bf[3].id, t.0.bf[4].id);
    let i = t.0.idx(a).unwrap();
    (t.0.bf[i].tapped, t.0.bf[i].sick) = (true, true);
    t.0.refresh();
    t.0.act(0, Action::Ability(e, 0, 0));
    assert!(!at(&t, a).tapped);
    assert_eq!(t.0.mana_available(0), 3);
}

// ---- regrowths, tutors
#[test]
fn peerless_gives_a_card_for_two() {
    let mut t = pos(2, &[PEERLESS], &["Arbor Elf"], "command", &[]);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)), "two targets");
    grave(&mut t, 0, &["Forest", "Regrowth"]);
    let had: usize = (1..4).map(|q| t.0.pl[q].hand.len()).sum();
    t.cast(1);
    assert_eq!((in_hand(&t, "Arbor Elf"), in_hand(&t, "Forest"), in_grave(&t, "Regrowth")), (1, 1, 1));
    assert_eq!((1..4).map(|q| t.0.pl[q].hand.len()).sum::<usize>(), had + 1);
}
#[test]
fn call_damage_control_takes_two_kinds() {
    let mut t = pos(2, &["Call Damage Control"], &["Arbor Elf", "Boreal Druid", "Regrowth", "Skateboard"], "command", &[]);
    t.cast(0);
    assert_eq!((t.0.pl[0].hand.len(), in_hand(&t, "Skateboard"), in_grave(&t, "Regrowth")), (2, 1, 1));
}
#[test]
fn reap_counts_black_permanents() {
    let mut t = pos(2, &["Reap"], &["Arbor Elf", "Regrowth", "Revive"], "command", &[]);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    if db().index.contains_key("Gravecrawler") {
        t.put(1, "Gravecrawler", 2);
        t.cast(0);
        assert_eq!(t.0.pl[0].hand.len(), 2);
    }
}
#[test]
fn rofellos_gift_returns_enchantments() {
    let mut t = pos(1, &["Rofellos's Gift", "Arbor Elf", "Regrowth"], &["Wild Growth", "Elephant Grass", "Overgrowth", "Reap"], "command", &[]);
    t.cast(0);
    assert_eq!((t.0.pl[0].hand.len(), in_grave(&t, "Reap"), in_grave(&t, "Rofellos's Gift")), (4, 1, 1));
}
#[test]
fn evidence_and_delirium() {
    let mut t = pos(6, &["Analyze the Pollen"], &["Rude Awakening", "Reap"], "command", &[]);
    library(&mut t, 0, &["Forest", KEEPER, "Regrowth"]);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    grave(&mut t, 0, &["Regrowth", "Forest"]);
    t.cast(1);
    assert_eq!((in_hand(&t, KEEPER), t.0.pl[0].gone.len()), (1, 3));
    let mut t = pos(1, &["Traverse the Ulvenwald"], &["Reap", "Regrowth", "Forest"], "command", &[]);
    library(&mut t, 0, &["Forest", KEEPER]);
    t.cast(0);
    assert_eq!(in_hand(&t, "Forest"), 1);
    let mut t = pos(1, &["Traverse the Ulvenwald"], &["Reap", "Regrowth", "Forest", "Arbor Elf"], "command", &["Keeper of Progenitus"]);
    library(&mut t, 0, &["Forest", "Llanowar Druid", "Rift Sower"]);
    t.cast(0);
    assert_eq!(in_hand(&t, "Forest"), 0);
}
#[test]
fn tutors_onto_the_battlefield() {
    // two Druids in sight: the Keeper is a Druid
    let mut t = pos(5, &["Celestial Reunion", "Boreal Druid"], &[], "command", &["Arbor Elf"]);
    library(&mut t, 0, &[KEEPER, "Forest"]);
    t.cast(4);
    assert_eq!(t.n(0, KEEPER), 1);
    let mut t = pos(5, &["Celestial Reunion"], &[], "command", &["Arbor Elf"]);
    library(&mut t, 0, &[KEEPER, "Forest"]);
    t.cast(4);
    assert_eq!((t.n(0, KEEPER), in_hand(&t, KEEPER)), (0, 1));
    let mut t = pos(4, &["Uncage the Menagerie"], &[], "command", &[]);
    library(&mut t, 0, &[DRUID, "Arbor Elf", "Shang-Chi, Master of Kung Fu", "Voracious Varmint"]);
    t.cast(2);
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].library.len()), (2, 2));
    let mut t = pos(2, &["Crop Rotation"], &[], "command", &[]);
    library(&mut t, 0, &["Forest"]);
    let id = t.0.bf[0].id;
    t.cast(id as i32);
    assert_eq!((t.n(0, "Forest"), in_grave(&t, "Forest"), t.0.pl[0].library.len()), (2, 1, 0));
}
#[test]
fn the_pact_is_paid_or_kills() {
    let mut t = pos(4, &["Summoner's Pact"], &[], "command", &[]);
    library(&mut t, 0, &[KEEPER, "Forest", "Forest"]);
    t.cast(0);
    assert_eq!(in_hand(&t, KEEPER), 1);
    let mut lost = pos(3, &["Summoner's Pact"], &[], "command", &[]);
    lost.cast(0);
    for (t, ok) in [(&mut t, true), (&mut lost, false)] {
        t.0.begin_turn();
        assert_eq!(t.0.pl[0].alive, ok);
    }
    assert_eq!(t.untapped(0), 0);
}
#[test]
fn rift_sower_comes_with_haste() {
    let mut t = pos(1, &["Rift Sower"], &[], "command", &[]);
    t.0.act(0, Action::HandAbility(0, 0));
    t.0.begin_turn();
    assert_eq!(t.n(0, "Rift Sower"), 0);
    t.0.begin_turn();
    assert_eq!((t.n(0, "Rift Sower"), t.0.mana_available(0)), (1, 2));
}
#[test]
fn mills_that_keep_a_card() {
    let mut t = pos(2, &["Malevolent Rumble"], &[], "command", &[]);
    library(&mut t, 0, &["Regrowth", "Revive", "Forest", "Reap", "Forest"]);
    t.cast(0);
    assert_eq!((in_hand(&t, "Forest"), t.0.pl[0].gy.len(), t.n(0, "Eldrazi Spawn 0/1"), t.0.mana_available(0)), (1, 4, 1, 1));
    let mut t = pos(2, &["Winding Way"], &[], "command", &[]);
    library(&mut t, 0, &["Forest", "Forest", "Forest", "Reap", "Forest"]);
    t.cast(0);
    assert_eq!((t.0.pl[0].hand.len(), t.0.pl[0].gy.len()), (3, 2));
}
#[test]
fn a_spawn_cannot_pay_for_a_play_on_itself() {
    let mut t = pos(0, &[], &[], "command", &["Eldrazi Spawn 0/1", "Skateboard"]);
    let (spawn, board) = (t.0.bf.iter().find(|m| m.card == t.c("Eldrazi Spawn 0/1")).unwrap().id, t.0.bf.iter().find(|m| m.card == t.c("Skateboard")).unwrap().id);
    assert!(!t.0.legal(0, Action::Equip(board, spawn)));
    t.put(0, "Forest", 1);
    t.0.act(0, Action::Equip(board, spawn));
    assert_eq!((at(&t, board).attached, t.0.mana_available(0)), (spawn, 1));
    // sacrificed to a spell
    let mut t = T::of("gornog");
    t.put(0, "Mountain", 1);
    let spawn = t.put(0, "Eldrazi Spawn 0/1", 1);
    let c = t.c("Fling");
    t.0.pl[0].hand = vec![c];
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), spawn as i32)));
    t.put(0, "Mountain", 1);
    t.0.act(0, Action::Cast(From::Hand(0), spawn as i32));
    assert_eq!((t.n(0, "Eldrazi Spawn 0/1"), t.untapped(0)), (0, 0));
}

// ---- against the others
#[test]
fn elephant_grass_holds_attackers_off() {
    let mut t = pos(3, &[], &[], "command", &["Elephant Grass"]);
    let black = db().index.contains_key("Gravecrawler").then(|| t.put(1, "Gravecrawler", 1));
    let a = t.put(1, FIRE, 1);
    t.0.active = 1;
    t.hit(&[(a, 0)]);
    assert_eq!(t.life(0), 40, "no {{2}} to pay");
    t.put(1, "Mountain", 2);
    t.0.end_combat();
    t.hit(&[(a, 0)]);
    assert_eq!(t.life(0), 39);
    if let Some(b) = black { t.put(1, "Mountain", 4); t.hit(&[(b, 0)]); assert_eq!(t.life(0), 39) }
    // {1}, and then no longer worth it
    t.0.active = 0;
    for m in &mut t.0.bf { m.tapped = false }
    t.0.begin_turn();
    assert_eq!((t.n(0, "Elephant Grass"), t.untapped(0)), (1, 3));
    t.0.begin_turn();
    assert_eq!(t.n(0, "Elephant Grass"), 0);
}
#[test]
fn glacial_chasm_stops_all_damage() {
    let mut t = pos(3, &["Glacial Chasm"], &[], "command", &[]);
    assert_eq!(t.0.pick_land(0), None);
    let a = t.put(1, "Lathliss, Dragon Queen", 1);
    t.0.pl[0].life = 6;
    assert!(t.0.pick_land(0).is_some());
    t.0.act(0, Action::Land(From::Hand(0)));
    assert_eq!((t.n(0, "Forest"), t.0.mana_available(0)), (2, 2));
    let v = t.0.view(t.0.idx(a).unwrap());
    t.0.dmg_player(0, 5, &v, false);
    assert_eq!(t.life(0), 6);
    t.0.begin_turn();
    assert_eq!((t.life(0), t.n(0, "Glacial Chasm")), (4, 1));
}
#[test]
fn spore_frog_stops_a_deadly_attack() {
    let mut t = pos(3, &[], &[], "command", &["Spore Frog"]);
    let a = t.put(1, "Lathliss, Dragon Queen", 1);
    t.0.pl[0].life = 5;
    t.0.active = 1;
    t.hit(&[(a, 0)]);
    assert_eq!((t.life(0), in_grave(&t, "Spore Frog")), (5, 1));
}
#[test]
fn dosan_silences_the_others() {
    let mut t = pos(3, &["Beast Within"], &[], "command", &[]);
    t.put(1, FIRE, 1);
    t.0.active = 1;
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.put(2, "Dosan the Falling Leaf", 1);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.0.active = 0;
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 0)));
}
#[test]
fn a_lizard_for_good() {
    let mut t = pos(4, &["Lizard, Connors's Curse"], &[], "command", &[]);
    let d = t.put(1, "Lathliss, Dragon Queen", 1);
    t.cast(0);
    assert_eq!((t.pt(d), at(&t, d).kw, at(&t, d).blank), ((4, 4), 0, true));
    t.0.begin_turn();
    assert_eq!(t.pt(d), (4, 4));
}
#[test]
fn removal() {
    let mut t = pos(8, &["Wear Down"], &[], "command", &["Voracious Varmint", "Ominous Cemetery"]);
    t.put(1, "Sol Ring", 1);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    t.put(2, "Mind Stone", 1);
    let d = t.put(3, FIRE, 1);
    t.cast(1);
    assert_eq!(t.n(1, "Sol Ring") + t.n(2, "Mind Stone"), 0);
    let c = t.0.bf.iter().find(|m| m.card == t.c("Ominous Cemetery")).unwrap().id;
    let n = t.0.pl[3].library.len();
    t.0.act(0, Action::Ability(c, 0, 0));
    assert!(t.0.idx(d).is_none() && t.0.idx(c).is_none());
    assert_eq!((t.0.pl[3].library.len(), in_grave(&t, "Ominous Cemetery")), (n + 1, 0));
}

#[test]
fn shigekis_games_are_sound() {
    conserved(["shigeki", "lathliss", "sai", "gisa"], 0..12);
    conserved(["hermes", "shigeki", "gornog", "zaffai"], 20..32);
}

// ---- getting there
#[test]
fn haste_is_for_shigeki_again_and_again() {
    // {2} for Shigeki, {0} to equip, {2} to use it, twice: rather than leaving it on the battlefield until next turn
    let mut t = pos(8, &[], &[], "hand", &["Lightning Greaves"]);
    library(&mut t, 0, &["Birds of Paradise"; 40]);
    assert!(t.0.actions(0, false).contains(&Action::Swift));
    t.0.phase = Phase::Main2;
    t.0.main_phase();
    assert!(in_grave(&t, "Birds of Paradise") >= 8, "{}", in_grave(&t, "Birds of Paradise"));
    // no haste, or no mana for all of it: not on offer
    assert!(!pos(8, &[], &[], "hand", &[]).0.actions(0, false).contains(&Action::Swift));
    assert!(!pos(3, &[], &[], "hand", &["Lightning Greaves"]).0.actions(0, false).contains(&Action::Swift));
    // Shang-Chi does it without equipment
    assert!(pos(4, &[], &[], "hand", &["Shang-Chi, Master of Kung Fu"]).0.actions(0, false).contains(&Action::Swift));
}
#[test]
fn a_channel_for_cards_sends_shigeki_to_the_command_zone() {
    // Say Its Name could return Shigeki from the graveyard, but would rather take something else: left there it was never seen again
    let mut t = pos(6, &["Say Its Name"], &["True Ancestry", "Shang-Chi, Master of Kung Fu"], "hand", &[]);
    channel(&mut t, 1);
    assert!(t.0.pl[0].cmd_zone);
    assert_eq!(in_grave(&t, SHIGEKI), 0);
}
#[test]
fn a_search_is_kept_for_the_piece_that_is_missing() {
    // Chord of Calling for a one-mana Elf, with the Druid still to be found? Shigeki instead
    let mut t = pos(3, &["Chord of Calling", "Revive"], &[], "command", &["Boreal Druid"]);
    t.0.phase = Phase::Main2;
    t.0.main_phase();
    assert_eq!(in_hand(&t, "Chord of Calling"), 1);
    assert_eq!(t.n(0, SHIGEKI), 1);
}
#[test]
fn nobody_blocks_a_deathtouch_token_with_two_pieces() {
    // a 1/1 with deathtouch kills one of two blockers: not worth it for a token and a point of life
    let mut t = pos(6, &[], &[], "battlefield", &[KEEPER]);
    let s = t.put(1, "Snake 1/1", 1);
    t.0.active = 1;
    let mut b = vec![(s, 0, vec![])];
    t.0.choose_blocks(0, &mut b);
    assert!(b[0].2.is_empty(), "{:?}", b[0].2);
}
#[test]
fn pieces_stay_home_unless_they_kill() {
    let mut t = pos(6, &[], &[], "battlefield", &[KEEPER, "Llanowar Elves"]);
    assert_eq!(t.0.attack_options().len(), 1); // no attack at all
    t.0.pl[2].life = 3;
    assert!(t.0.attack_options().iter().any(|o| !o.is_empty() && o.iter().all(|x| x.1 == 2)));
}

// ---- measurements, run by hand: cargo test --profile quick shigeki_alone -- --ignored --nocapture
/// Three opponents who never do anything: how soon does the loop run? (N games from seed SEED; WATCH: print that game.)
#[test]
#[ignore]
fn shigeki_alone() {
    let num = |k: &str, d: u64| std::env::var(k).ok().and_then(|x| x.parse().ok()).unwrap_or(d);
    let k = |s: &str| db().decks.iter().position(|d| d.slug == s).unwrap();
    let mut turns = vec![];
    let watch = std::env::var("WATCH").is_ok();
    for seed in num("SEED", 1)..num("SEED", 1) + if watch { 1 } else { num("N", 1000) } {
        let mut g = Game::new(db(), set(), &[k("shigeki"), k("lathliss"), k("lathliss"), k("lathliss")], seed);
        if watch { g.log = Some(vec![]) }
        g.mulligans();
        for q in 1..4 { g.pl[q].hand.clear(); g.pl[q].cmd_zone = false }
        for round in 0..16 {
            (g.active, g.turn) = (0, 4 * round);
            g.begin_turn();
            g.finish_turn();
            if g.over || g.stats.looped[0].1 > 0 { break }
        }
        turns.push(if g.stats.looped[0].1 > 0 { g.stats.looped[0].0.div_ceil(4) } else { 16 });
        if watch { println!("{}", g.log.as_ref().unwrap().join("\n")) }
    }
    let n = turns.len() as f64;
    let mean = turns.iter().sum::<u32>() as f64 / n;
    let sd = (turns.iter().map(|&t| (t as f64 - mean).powi(2)).sum::<f64>() / n).sqrt();
    println!("{n} games: mean turn {mean:.3} +- {:.3}; by turn: {}", 1.96 * sd / n.sqrt(), (2..16).map(|t| format!("{t}: {:.1}%", 100.0 * turns.iter().filter(|&&x| x == t).count() as f64 / n)).collect::<Vec<_>>().join(", "));
}
/// Random positions, and what the check says about them: one JSON object a line in OUT, for the owner's solver (tools/check_shigeki.py).
#[test]
#[ignore]
fn shigeki_positions() {
    use std::fmt::Write as _;
    let (untap, regrow, rest) = ([HARVEST, "Rude Awakening", DRUID], ["Regrowth", "Revive", PEERLESS, "True Ancestry", "Grapple with the Past", "Say Its Name", "Call Damage Control", "Evolution Charm", "Rofellos's Gift", "Bala Ged Recovery"], ["Skateboard", "Lavaspur Boots", "Lightning Greaves", KEEPER]);
    let mut r = Rng(5);
    let mut out = String::new();
    for _ in 0..4000 {
        let n = 5 + r.below(12);
        let (mut hand, mut gy, mut field) = (vec![], vec![], vec![]);
        for (cards, many) in [(&untap[..], 1 + r.below(2)), (&regrow[..], 1 + r.below(3)), (&rest[..], r.below(3))] {
            let mut c = cards.to_vec();
            r.shuffle(&mut c);
            for x in c.into_iter().take(many) {
                let perm = rest.contains(&x) || x == DRUID;
                match r.below(if perm { 3 } else { 2 }) { 0 => hand.push(x), 1 => gy.push(x), _ => field.push(x) }
            }
        }
        for x in ["Shang-Chi, Master of Kung Fu", "Emerald Medallion"] { if r.below(6) == 0 { field.push(x) } }
        let zone = ["hand", "battlefield", "command", "graveyard"][r.below(4)];
        // (the Arbor Elf is a green card to show)
        if r.below(3) == 0 { hand.push("Arbor Elf") }
        let t = pos(n, &hand, &gy, zone, &field);
        let plan = t.0.loop_plan(0);
        writeln!(out, "{}", serde_json::json!({"forests": n, "hand": hand, "gy": gy, "field": field, "zone": zone, "net": plan.as_ref().map(|p| p.net)})).unwrap();
    }
    std::fs::write(std::env::var("OUT").expect("OUT"), out).unwrap();
}
#[test]
fn whatever_the_loop_casts_is_worth_a_counterspell() {
    let mut t = t0();
    let c = t.c("Regrowth");
    t.0.active = 0;
    assert!(!t.0.wants_counter(1, 0, c, 0));
    t.0.in_loop = true;
    assert!(t.0.wants_counter(1, 0, c, 0));
}

// ---- blocks only when the damage could kill
/// Shigeki's side with these creatures at this life, attacked by the first opponent: who blocks each attacker.
fn defends(life: i32, own: &[&str], att: &[&str], more: impl Fn(&mut T)) -> Vec<Vec<String>> {
    let mut t = pos(6, &[], &[], "battlefield", own);
    let mut b: Vec<(u32, u8, Vec<u32>)> = att.iter().map(|n| (t.put(1, n, 1), 0, vec![])).collect();
    t.0.active = 1;
    t.0.pl[0].life = life;
    more(&mut t);
    t.0.refresh();
    t.0.choose_blocks(0, &mut b);
    b.iter().map(|x| x.2.iter().map(|&id| t.0.def(t.0.bf[t.0.idx(id).unwrap()].card).name.clone()).collect()).collect()
}
const NONE: Vec<String> = vec![];
#[test]
fn no_block_while_the_damage_cannot_kill() {
    // not even one that looks free, however much else is on the table
    let b = defends(11, &[KEEPER, "Llanowar Elves"], &["Snake 1/1", "Wickerbough Elder"], |t| { t.put(2, "Dragon 5/5", 4); });
    assert_eq!(b, [NONE, NONE]);
}
#[test]
fn only_as_many_blocks_as_it_takes_and_the_least_useful_first() {
    // (the Elder is a 3/3)
    let own = [KEEPER, "Llanowar Elves", "Squirrel 1/1"];
    let b = defends(4, &own, &["Snake 1/1", "Wickerbough Elder"], |_| ());
    assert_eq!(b, [NONE, vec!["Squirrel 1/1".to_string()]]);
    let b = defends(6, &own, &["Wickerbough Elder"; 3], |_| ());
    assert_eq!(b.iter().map(|x| x.len()).sum::<usize>(), 2, "{b:?}");
    assert!(!b.iter().flatten().any(|x| x == KEEPER), "{b:?}");
}
#[test]
fn what_could_still_be_added_counts() {
    // five damage, and one more for each red mana
    let own = [KEEPER, "Squirrel 1/1", "Birds of Paradise"];
    assert_eq!(defends(8, &own, &["Vengeful Firebrand"], |_| ()), [NONE]);
    assert_eq!(defends(8, &own, &["Vengeful Firebrand"], |t| { t.put(1, "Mountain", 4); })[0], ["Squirrel 1/1"]);
    // a card and a mana: a trick
    assert_eq!(defends(6, &own, &["Wickerbough Elder"], |_| ()), [NONE]);
    assert_eq!(defends(6, &own, &["Wickerbough Elder"], |t| { t.put(1, "Mountain", 1); t.hand(1, "Mountain"); })[0], ["Squirrel 1/1"]);
    // the last of 21 points from a commander
    assert_eq!(defends(40, &own, &["Lathliss, Dragon Queen"], |_| ()), [NONE]);
    assert_eq!(defends(40, &own, &["Lathliss, Dragon Queen"], |t| t.0.pl[0].cmd_dmg[1] = 15)[0], ["Birds of Paradise"]);
}
/// The danger isn't only this combat: what the table can visibly do besides it before the next turn counts, and nothing that hidden cards could do.
#[test]
fn what_else_is_on_the_table_counts_for_the_blocks() {
    let own = [KEEPER, "Squirrel 1/1"];
    // three damage at 6 life; the Squirrel is the block that costs least
    let with = |life: i32, more: &dyn Fn(&mut T)| defends(life, &own, &["Wickerbough Elder"], more)[0].clone();
    let squirrel = vec!["Squirrel 1/1".to_string()];
    assert_eq!(with(6, &|_| ()), NONE);
    // Goblin Bombardment and four Goblins, whoever has it
    for q in 1..4 { assert_eq!(with(6, &|t| { t.put(q, "Goblin Bombardment", 1); t.put(q, "Goblin 1/1", 4); if q > 1 { for m in &mut t.0.bf { if m.ctrl == q { m.tapped = true } } } }), squirrel, "{q}"); }
    // with plenty of life it doesn't matter
    assert_eq!(with(25, &|t| { t.put(1, "Goblin Bombardment", 1); t.put(1, "Goblin 1/1", 4); }), NONE);
    // the attack of the next player, five in the air
    assert_eq!(with(8, &|t| { t.put(2, "Dragon 5/5", 1); }), squirrel);
    assert_eq!(with(9, &|t| { t.put(2, "Dragon 5/5", 1); }), NONE);
    // what is in a hand isn't known
    assert_eq!(with(8, &|t| t.hand(2, "Dragonlord's Servant")), NONE);
}
