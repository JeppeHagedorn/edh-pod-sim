use super::*;

fn t() -> T {
    T::of("ghalta")
}
fn kw(t: &T, id: u32) -> u64 {
    t.0.bf[t.0.idx(id).unwrap()].kw
}
fn hand(t: &T) -> usize {
    t.0.pl[0].hand.len()
}
/// player 0 attacks with nothing chosen for it; returns after the combat
fn beginning_of_combat(t: &mut T) {
    let v = t.0.card_view(t.0.deck(0).commander, 0);
    t.0.emit(Ev::Combat, v, t.0.active);
    t.0.settle();
}

#[test]
fn ghalta_costs_less_with_power_but_keeps_gg_and_tax() {
    let mut t = t();
    let g = t.c("Ghalta, Primal Hunger");
    t.put(0, "Gigantosaurus", 1);
    t.put(1, "Terror of Mount Velus", 1); // theirs doesn't count
    assert_eq!(t.0.spell_cost(0, g, From::Cmd, 0).mv(), 2);
    t.0.pl[0].tax = 4;
    assert_eq!(t.0.spell_cost(0, g, From::Cmd, 0).mv(), 6);
    t.put(0, "Goreclaw, Terror of Qal Sisma", 1); // 4 power and 2 less
    t.put(0, "Rhonas's Monument", 1);
    assert_eq!(t.0.spell_cost(0, g, From::Cmd, 0).mv(), 2);
}
#[test]
fn four_power_turns_on_extra_mana() {
    let mut t = t();
    t.put(0, "Ilysian Caryatid", 1);
    t.put(0, "Whisperer of the Wilds", 1);
    assert_eq!(t.0.mana_available(0), 2);
    t.put(0, "Pugnacious Hammerskull", 1);
    assert_eq!(t.0.mana_available(0), 4);
}
#[test]
fn rishkar_gives_mana_to_creatures_with_counters() {
    let mut t = t();
    t.put(0, "Beast Whisperer", 1);
    t.put(0, "Steel Leaf Champion", 1);
    t.put(0, "Llanowar Elves", 1);
    t.put(0, "Forest", 3);
    t.hand(0, "Rishkar, Peema Renegade");
    t.cast(0);
    // the two that had no mana ability got the counters
    assert_eq!(t.0.mana_available(0), 3);
    assert_eq!(hand(&t), 1); // Beast Whisperer
    t.0.pl[0].hand.clear();
    t.hand(0, "Llanowar Tribe"); // GGG from three creatures
    t.cast(0);
    assert_eq!(t.0.mana_available(0), 0);
}
#[test]
fn blank_creature_with_a_counter_and_rishkar() {
    let mut t = t();
    t.put(0, "Rishkar, Peema Renegade", 1);
    let e = t.put(0, "Llanowar Elves", 1);
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].counters = 1;
    t.0.refresh();
    assert_eq!(t.0.mana_available(0), 1); // Rishkar has no counter; the Elves give one, not two
}
#[test]
fn enter_payoffs_by_power() {
    let mut t = t();
    t.put(0, "Elemental Bond", 1);
    t.put(0, "Garruk's Uprising", 1);
    t.put(0, "Garruk's Packleader", 1);
    t.put(0, "Forest", 6);
    t.hand(0, "Llanowar Tribe"); // 3 power: Bond, Packleader
    t.cast(0);
    assert_eq!(hand(&t), 2);
    t.0.pl[0].hand.clear();
    t.hand(0, "Pugnacious Hammerskull"); // all three
    t.cast(0);
    assert_eq!(hand(&t), 3);
}
#[test]
fn power_counts_anthems_when_entering() {
    let mut t = t();
    t.put(0, "Regal Imperiosaur", 1);
    t.put(0, "Garruk's Uprising", 1);
    t.put(0, "Forest", 3);
    t.hand(0, "Thrashing Brontodon"); // 3/4 becomes 4/5
    t.cast(0);
    assert_eq!(hand(&t), 1);
}
#[test]
fn expertise_draws_and_casts_free() {
    let mut t = t();
    t.put(0, "Steel Leaf Champion", 1);
    t.put(0, "Forest", 6);
    t.hand(0, "Rishkar's Expertise");
    t.hand(0, "Terrian, World Tyrant");
    t.0.act(0, Action::Cast(From::Hand(0), 0));
    // five cards drawn, one of the (then) six cast for free
    assert!(t.0.pl[0].drawn >= 5);
    assert!(t.0.bf.iter().any(|m| m.ctrl == 0 && t.0.def(m.card).mv == 5 && t.0.def(m.card).types & LAND == 0) || t.0.pl[0].gy.len() > 1);
}
#[test]
fn stampede_wins_through_blockers() {
    let mut t = t();
    t.0.pl[0].cmd_zone = false; // else Ghalta for GG comes first
    let a = t.put(0, "Gigantosaurus", 1);
    let b = t.put(0, "Steel Leaf Champion", 1);
    t.put(1, "Goddric, Cloaked Reveler", 1);
    t.0.pl[1].life = 27;
    t.put(0, "Forest", 5);
    t.hand(0, "Overwhelming Stampede");
    t.0.main_phase();
    assert_eq!((t.pt(a), t.pt(b)), ((20, 20), (15, 14)));
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert!(!t.0.pl[1].alive);
}
#[test]
fn stampede_is_kept_without_attackers() {
    let mut t = t();
    t.0.pl[0].cmd_zone = false; // else Ghalta for GG comes first
    let a = t.put(0, "Gigantosaurus", 1);
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].sick = true;
    t.put(0, "Forest", 5);
    t.hand(0, "Overwhelming Stampede");
    t.0.main_phase();
    assert_eq!(hand(&t), 1);
}
#[test]
fn unnatural_growth_doubles_after_other_bonuses_every_combat() {
    let mut t = t();
    let a = t.put(0, "Curious Altisaur", 1);
    t.put(0, "Regal Imperiosaur", 1);
    t.put(0, "Unnatural Growth", 1);
    t.0.active = 1;
    beginning_of_combat(&mut t);
    assert_eq!(t.pt(a), (6, 12)); // (2+1)*2, on an opponent's turn too
    t.0.active = 0;
    beginning_of_combat(&mut t);
    assert_eq!(t.pt(a), (12, 24)); // a second combat doubles again
}
#[test]
fn bite_uses_deathtouch_and_ram_through_tramples() {
    let mut t = t();
    t.put(0, "Rhonas the Indomitable", 1);
    t.put(1, "Dragon 6/6", 1);
    t.put(0, "Forest", 4);
    t.hand(0, "Bite Down");
    t.cast(0);
    assert_eq!(t.n(1, "Dragon 6/6"), 0);
    let mut t = self::t();
    t.put(0, "Carnage Tyrant", 1);
    t.put(1, "Rapacious Dragon", 1);
    t.put(0, "Forest", 2);
    t.hand(0, "Ram Through");
    t.cast(0);
    assert_eq!((t.n(1, "Rapacious Dragon"), t.life(1)), (0, 36));
}
#[test]
fn monstrous_onslaught_divides() {
    let mut t = t();
    t.put(0, "Gigantosaurus", 1);
    t.put(1, "Rapacious Dragon", 2);
    t.put(2, "Leyline Tyrant", 1);
    t.put(0, "Forest", 5);
    t.hand(0, "Monstrous Onslaught");
    t.cast(0);
    assert_eq!((t.n(1, "Rapacious Dragon"), t.n(2, "Leyline Tyrant")), (0, 0)); // 3 + 3 + 4
}
#[test]
fn predation_fights_each() {
    let mut t = t();
    t.put(0, "Forest", 8);
    t.put(1, "Rapacious Dragon", 2);
    t.put(2, "Dragon 5/5", 1);
    t.hand(0, "Ezuri's Predation");
    t.cast(0);
    assert_eq!((t.n(1, "Rapacious Dragon"), t.n(2, "Dragon 5/5"), t.n(0, "Phyrexian Beast 4/4")), (0, 1, 2));
}
#[test]
fn ripjaw_draws_when_damaged() {
    let mut t = t();
    let r = t.put(0, "Ripjaw Raptor", 1);
    let o = t.put(0, "Curious Altisaur", 1);
    let v = t.0.view(t.0.idx(o).unwrap());
    let i = t.0.idx(o).unwrap();
    t.0.dmg_perm(i, 1, &v);
    t.0.settle();
    assert_eq!(hand(&t), 0);
    let i = t.0.idx(r).unwrap();
    t.0.dmg_perm(i, 5, &v); // lethal still draws
    t.0.settle();
    assert_eq!((hand(&t), t.n(0, "Ripjaw Raptor")), (1, 0));
}
#[test]
fn surrak_and_goreclaw() {
    let mut t = t();
    t.put(0, "Surrak and Goreclaw", 1);
    t.put(0, "Forest", 3);
    t.hand(0, "Steel Leaf Champion");
    t.cast(0);
    let m = t.0.bf.last().unwrap();
    assert_eq!((m.p, m.t, m.kw & (HASTE | TRAMPLE)), (6, 5, HASTE | TRAMPLE));
}
#[test]
fn hunt_caller_hastes_the_new_one() {
    let mut t = t();
    t.put(0, "Surrak, the Hunt Caller", 1);
    let g = t.put(0, "Gigantosaurus", 1);
    let i = t.0.idx(g).unwrap();
    t.0.bf[i].sick = true;
    beginning_of_combat(&mut t);
    assert_ne!(kw(&t, g) & HASTE, 0);
}
#[test]
fn yeva_gives_flash_to_green_creatures() {
    let mut t = t();
    t.0.active = 1;
    t.put(0, "Forest", 5);
    t.hand(0, "Gigantosaurus");
    t.0.end_step_instants();
    assert_eq!(t.n(0, "Gigantosaurus"), 0);
    t.put(0, "Yeva, Nature's Herald", 1);
    t.0.end_step_instants();
    assert_eq!(t.n(0, "Gigantosaurus"), 1);
}
#[test]
fn loot_lands_and_ability() {
    let mut t = t();
    t.put(0, "Forest", 3);
    t.hand(0, "Loot, Exuberant Explorer");
    t.cast(0);
    assert_eq!(t.0.pl[0].land_drops, 2);
    t.0.begin_turn();
    assert_eq!(t.0.pl[0].land_drops, 2);
    t.put(0, "Forest", 3);
    let c = t.c("Gigantosaurus");
    let l = t.0.bf.iter().find(|m| m.card == t.c("Loot, Exuberant Explorer")).unwrap().id;
    t.0.pl[0].library.truncate(20);
    t.0.pl[0].library.push(c);
    let gh = t.c("Terrian, World Tyrant");
    t.0.pl[0].library.push(gh);
    t.0.act(0, Action::Ability(l, 0, 0));
    assert!(t.0.bf.iter().any(|m| t.0.def(m.card).types & CREATURE != 0 && t.0.def(m.card).mv >= 5));
}
#[test]
fn hammerskull_stuns_itself_alone_only() {
    let mut t = t();
    let h = t.put(0, "Pugnacious Hammerskull", 1);
    t.hit(&[(h, 1)]);
    t.0.end_turn();
    t.0.active = 0;
    t.0.begin_turn();
    assert!(t.0.bf[t.0.idx(h).unwrap()].tapped);
    t.0.active = 0;
    t.0.begin_turn();
    assert!(!t.0.bf[t.0.idx(h).unwrap()].tapped);
    t.put(0, "Thrashing Brontodon", 1);
    t.hit(&[(h, 1)]);
    t.0.active = 0;
    t.0.begin_turn();
    assert!(!t.0.bf[t.0.idx(h).unwrap()].tapped);
}
#[test]
fn rhonas_needs_a_big_friend() {
    let mut t = t();
    let r = t.put(0, "Rhonas the Indomitable", 1);
    assert_ne!(kw(&t, r) & CANT_ATTACK, 0);
    t.put(0, "Steel Leaf Champion", 1);
    assert_eq!(kw(&t, r) & (CANT_ATTACK | CANT_BLOCK), 0);
}
#[test]
fn block_restrictions() {
    let mut t = t();
    let s = t.put(0, "Steel Leaf Champion", 1);
    t.put(1, "Taurean Mauler", 1); // 2 power
    t.0.pl[1].life = 5;
    let mut b = vec![(s, 1, vec![])];
    t.0.choose_blocks(1, &mut b);
    assert!(b[0].2.is_empty());
    // three 3/3s would gang up on a 6/5; under the Troll only one may block
    let blocks = |troll: bool| {
        let mut t = self::t();
        let g = t.put(0, "Surrak, the Hunt Caller", 1); // 5/4
        if troll { t.put(0, "Challenger Troll", 1); }
        t.put(1, "Nogi, Draco-Zealot", 1);
        t.put(1, "Rapacious Dragon", 1);
        let mut b = vec![(g, 1, vec![])];
        t.0.choose_blocks(1, &mut b);
        b[0].2.len()
    };
    assert_eq!(blocks(false), 2);
    assert!(blocks(true) <= 1);
}
#[test]
fn tangleweave_is_a_twelve_twelve() {
    let mut t = t();
    t.put(0, "Forest", 8);
    t.hand(0, "Tangleweave Armor");
    t.cast(0);
    let g = t.0.bf.iter().find(|m| m.card == t.c("Phyrexian Germ")).unwrap();
    assert_eq!((g.p, g.t), (12, 12));
    let e = t.put(0, "Llanowar Elves", 1);
    let a = t.0.bf.iter().find(|m| m.card == t.c("Tangleweave Armor")).unwrap().id;
    t.0.act(0, Action::Equip(a, e));
    assert_eq!((t.pt(e), t.n(0, "Phyrexian Germ")), ((13, 13), 0));
}
#[test]
fn mosswort_plays_the_hidden_card() {
    let mut t = t();
    t.0.pl[0].cmd_zone = false; // else Ghalta for GG comes first
    let m = t.put(0, "Mosswort Bridge", 1);
    let c = t.c("Terrian, World Tyrant");
    let i = t.0.idx(m).unwrap();
    t.0.bf[i].hidden = Some(c);
    t.put(0, "Forest", 1);
    t.put(0, "Steel Leaf Champion", 1);
    assert!(!t.0.legal(0, Action::Ability(m, 0, 0)));
    t.put(0, "Surrak, the Hunt Caller", 1);
    t.0.main_phase();
    assert_eq!(t.n(0, "Terrian, World Tyrant"), 1);
}
#[test]
fn arachnogenesis_in_combat() {
    let mut t = t();
    t.0.active = 1;
    let mut att = vec![];
    for _ in 0..3 { att.push((t.put(1, "Dragon 5/5", 1), 0)); }
    t.put(0, "Forest", 3);
    t.hand(0, "Arachnogenesis");
    t.0.pl[0].life = 15;
    t.hit(&att);
    assert_eq!((t.life(0), t.n(0, "Spider 1/2")), (15, 3));
}
#[test]
fn safekeeping_saves_in_response() {
    let mut t = t();
    let g = t.put(0, "Gigantosaurus", 1);
    t.put(0, "Forest", 1);
    t.hand(0, "Tamiyo's Safekeeping");
    t.0.active = 1;
    t.put(1, "Mountain", 3);
    t.hand(1, "Chaos Warp");
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert!(t.0.idx(g).is_some());
    assert_eq!((t.life(0), hand(&t)), (42, 0));
}
#[test]
fn transformation_takes_the_best_enemy() {
    let mut t = t();
    let u = t.put(1, "Utvara Hellkite", 1);
    t.put(2, "Nogi, Draco-Zealot", 1);
    t.put(0, "Gigantosaurus", 1);
    t.put(0, "Forest", 2);
    t.hand(0, "Kenrith's Transformation");
    t.cast(0);
    assert_eq!((t.pt(u), kw(&t, u) & FLYING, hand(&t)), ((3, 3), 0, 1));
    assert!(t.0.bf[t.0.idx(u).unwrap()].blank);
}
#[test]
fn gargaroth_attacks_and_blocks() {
    let mut t = t();
    let g = t.put(0, "Elder Gargaroth", 1);
    let state = |t: &T| (t.n(0, "Beast 3/3") + hand(t)) as i32 + (t.life(0) - 40) / 3;
    t.hit(&[(g, 1)]);
    assert_eq!(state(&t), 1);
    t.0.active = 1;
    let n = t.put(1, "Nogi, Draco-Zealot", 1);
    t.hit(&[(n, 0)]);
    assert_eq!(state(&t), 2);
}
#[test]
fn passage_makes_the_big_one_unblockable() {
    let mut t = t();
    t.put(0, "Rogue's Passage", 1);
    t.put(0, "Forest", 4);
    let g = t.put(0, "Ghalta, Primal Hunger", 1);
    t.put(1, "Dragon 6/6", 3);
    t.0.pl[1].life = 12;
    t.0.main_phase();
    assert_ne!(kw(&t, g) & UNBLOCKABLE, 0);
    t.0.phase = Phase::Combat;
    t.0.combats(None);
    assert!(!t.0.pl[1].alive);
}
#[test]
fn clinic_gives_the_commander_lifelink() {
    let mut t = t();
    let c = t.put(0, "Witch's Clinic", 1);
    t.put(0, "Forest", 2);
    t.put(0, "Gigantosaurus", 1);
    let g = t.put(0, "Ghalta, Primal Hunger", 1);
    t.0.act(0, Action::Ability(c, 0, 0));
    t.hit(&[(g, 1)]);
    assert_eq!((t.life(1), t.life(0)), (28, 52));
}
#[test]
fn whiptongue_and_ooze_and_thicket() {
    let mut t = t();
    t.put(1, "Dragon 5/5", 2);
    t.put(2, "Leyline Tyrant", 1);
    t.put(0, "Forest", 6);
    t.hand(0, "Whiptongue Hydra");
    t.cast(0);
    assert_eq!(t.0.bf.iter().find(|m| m.card == t.c("Whiptongue Hydra")).unwrap().p, 7);
    let o = t.put(0, "Scavenging Ooze", 1);
    t.put(0, "Forest", 2);
    t.0.act(0, Action::Ability(o, 0, 0)); // the Tyrant is in a graveyard
    assert_eq!((t.pt(o), t.life(0), t.0.pl[2].gy.len()), ((3, 3), 41, 0));
    assert!(!t.0.legal(0, Action::Ability(o, 0, 0)));
    let g = t.put(0, "Gigantosaurus", 1);
    t.put(0, "Forest", 5);
    t.hand(0, "Thickest in the Thicket");
    t.cast(0);
    assert_eq!(t.pt(g), (20, 20));
    t.0.end_turn();
    assert_eq!(hand(&t), 2);
}
#[test]
fn hulking_raptor_ward_and_mana() {
    let mut t = t();
    t.put(0, "Hulking Raptor", 1);
    t.0.begin_turn();
    assert_eq!(t.0.pl[0].pool[4], 2);
    t.0.active = 1;
    t.put(1, "Mountain", 2);
    t.hand(1, "Lightning Bolt");
    t.0.act(1, Action::Cast(From::Hand(0), 0));
    assert_eq!(t.n(0, "Hulking Raptor"), 1); // one mana left: the ward isn't paid
}
#[test]
fn paradise_druid_and_brontodon_and_scrapshooter() {
    let mut t = t();
    let d = t.put(0, "Paradise Druid", 1);
    assert_ne!(kw(&t, d) & HEXPROOF, 0);
    let i = t.0.idx(d).unwrap();
    t.0.bf[i].tapped = true;
    t.0.refresh();
    assert_eq!(kw(&t, d) & HEXPROOF, 0);
    t.put(1, "Crucible of Fire", 1);
    t.put(0, "Forest", 3);
    t.hand(0, "Scrapshooter");
    t.cast(0);
    assert_eq!(t.n(1, "Crucible of Fire"), 0);
    assert_eq!((1..4).map(|p| t.0.pl[p].hand.len()).sum::<usize>(), 1);
}
#[test]
fn ghalta_games_are_sound() {
    conserved(["ghalta", "lathliss", "ghalta", "lathliss"], 0..30);
}
#[test]
fn a_star_power_counts_in_hand_too() {
    // Goreclaw: creature spells with power 4 or greater cost 2 less
    let mut t = T::of("ghalta");
    t.put(0, "Forest", 3);
    let elder = t.c("Dungrove Elder");
    let cost = |t: &T| t.0.spell_cost(0, elder, From::Hand(0), 1).mv();
    t.put(0, "Goreclaw, Terror of Qal Sisma", 1);
    assert_eq!(cost(&t), 3);
    t.put(0, "Forest", 1);
    assert_eq!(cost(&t), 1); // {2}{G}
}
#[test]
fn a_mana_creature_does_not_trade_for_one_damage() {
    let mut t = T::of("ghalta");
    t.put(0, "Ilysian Caryatid", 1);
    t.put(0, "Forest", 2);
    let a = t.put(1, "Myr Retriever", 1);
    t.0.turn = 10;
    t.0.active = 1;
    let mut b = vec![(a, 0u8, vec![])];
    t.0.choose_blocks(0, &mut b);
    assert!(b[0].2.is_empty());
}
#[test]
fn nobody_blocks_a_deathtouch_token_in_pairs() {
    // the 1/1 kills whichever of the two its controller likes
    let mut t = t();
    let s = t.put(0, "Snake 1/1", 1);
    t.put(1, "Dragon 5/5", 2);
    let mut b = vec![(s, 1, vec![])];
    t.0.choose_blocks(1, &mut b);
    assert!(b[0].2.is_empty(), "{:?}", b[0].2);
    // a token of no more value than the Snake may trade with it
    t.put(1, "Goblin 1/1", 1);
    let mut b = vec![(s, 1, vec![])];
    t.0.choose_blocks(1, &mut b);
    assert!(b[0].2.len() <= 1);
}
