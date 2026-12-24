use super::*;

fn g() -> T {
    T::of("giada")
}
fn kw(t: &T, id: u32) -> u64 {
    t.0.bf[t.0.idx(id).unwrap()].kw
}
fn counters(t: &T, id: u32) -> i32 {
    t.0.bf[t.0.idx(id).unwrap()].counters
}
fn kill(t: &mut T, id: u32) {
    let i = t.0.idx(id).unwrap();
    t.0.bf[i].dmg = 99;
    t.0.settle();
}
fn last(t: &T) -> u32 {
    t.0.bf.last().unwrap().id
}

#[test]
fn giada_gives_a_counter_per_angel_already_there() {
    let mut t = g();
    t.put(0, "Giada, Font of Hope", 1);
    let a = t.put(0, "Segovian Angel", 1);
    let b = t.put(0, "Seraph of the Sword", 1);
    let h = t.put(0, "Bishop of Wings", 1);
    assert_eq!((counters(&t, a), counters(&t, b), counters(&t, h)), (1, 2, 0));
    let o = t.put(1, "Segovian Angel", 1);
    assert_eq!(counters(&t, o), 0);
}
#[test]
fn giadas_mana_is_for_angels() {
    let mut t = g();
    t.put(0, "Giada, Font of Hope", 1);
    t.hand(0, "Swords to Plowshares");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.0.pl[0].hand.clear();
    t.hand(0, "Segovian Angel");
    t.cast(0);
}
#[test]
fn exemplar_draws_once_a_turn_for_counters_and_grows_with_life() {
    let mut t = g();
    t.put(0, "Giada, Font of Hope", 1);
    t.put(0, "Plains", 4);
    t.hand(0, "Exemplar of Light");
    t.cast(0); // enters with Giada's counter
    assert_eq!(t.0.pl[0].hand.len(), 1);
    let e = last(&t);
    t.0.gain(0, 2);
    t.0.gain(1, 2);
    t.0.settle();
    assert_eq!((counters(&t, e), t.0.pl[0].hand.len()), (2, 1));
}
#[test]
fn sleuth_investigates_for_permanents_with_counters() {
    let mut t = g();
    t.put(0, "Angelic Sleuth", 1);
    let plain = t.put(0, "Segovian Angel", 1);
    kill(&mut t, plain);
    assert_eq!(t.n(0, "Clue"), 0);
    t.put(0, "Giada, Font of Hope", 1);
    let a = t.put(0, "Segovian Angel", 1);
    kill(&mut t, a);
    assert_eq!(t.n(0, "Clue"), 1);
}
#[test]
fn choirmaster_proliferates_when_the_commander_enters_and_attacks() {
    let mut t = g();
    t.put(0, "Norn's Choirmaster", 1);
    t.put(0, "Tome of Legends", 1);
    let tome = t.0.bf.len() - 1;
    t.0.bf[tome].charge = 1;
    let y = t.put(0, "Youthful Valkyrie", 1);
    let i = t.0.idx(y).unwrap();
    t.0.bf[i].counters = 1;
    t.put(0, "Plains", 2);
    t.0.act(0, Action::Cast(From::Cmd, 0));
    // Valkyrie: her own trigger for Giada, and the proliferation
    assert_eq!((counters(&t, y), t.0.bf[tome].charge), (3, 3));
    let c = last(&t);
    let i = t.0.idx(c).unwrap();
    t.0.bf[i].sick = false;
    t.hit(&[(c, 1)]);
    assert_eq!((counters(&t, y), t.0.bf[tome].charge), (4, 5));
}
#[test]
fn life_total_thresholds() {
    let mut t = g();
    t.0.pl[0].life = 24;
    t.put(0, "Righteous Valkyrie", 1);
    let v = t.put(0, "Angel of Vitality", 1);
    let s = t.put(0, "Speaker of the Heavens", 1);
    assert_eq!(t.pt(v), (2, 2));
    assert!(!t.0.legal(0, Action::Ability(s, 0, 0)));
    t.0.gain(0, 2); // 3 with Vitality
    t.0.settle();
    assert_eq!((t.life(0), t.pt(v)), (27, (4, 4)));
    t.0.gain(0, 19);
    t.0.settle();
    assert_eq!((t.life(0), t.pt(v), t.pt(s)), (47, (6, 6), (3, 3)));
    t.0.act(0, Action::Ability(s, 0, 0));
    assert_eq!(t.n(0, "Angel 4/4"), 1);
    assert_eq!(t.life(0), 47 + 6 + 1); // the Angel is 6/6 with the bonus
}
#[test]
fn life_gain_chain_from_one_angel() {
    let mut t = g();
    t.put(0, "Bishop of Wings", 1);
    t.put(0, "Seraph Sanctuary", 1);
    t.put(0, "Dazzling Angel", 1);
    let e = t.put(0, "Exemplar of Light", 1);
    t.put(0, "Plains", 1);
    t.hand(0, "Segovian Angel");
    t.cast(0);
    assert_eq!((t.life(0), counters(&t, e), t.0.pl[0].hand.len()), (46, 3, 1));
}
#[test]
fn lieutenant_needs_the_commander() {
    let mut t = g();
    let m = t.put(0, "Angelic Field Marshal", 1);
    let b = t.put(0, "Bishop of Wings", 1);
    assert_eq!((t.pt(m), kw(&t, b) & VIGILANCE), ((3, 3), 0));
    t.put(0, "Giada, Font of Hope", 1);
    assert_eq!((t.pt(m), kw(&t, b) & VIGILANCE), ((5, 5), VIGILANCE));
}
#[test]
fn mimic_is_an_angel() {
    let mut t = g();
    t.put(0, "Giada, Font of Hope", 1);
    let m = t.put(0, "Metallic Mimic", 1);
    assert_eq!(t.pt(m), (3, 2));
    let s = t.put(0, "Segovian Angel", 1); // two Angels already there, and the Mimic's own counter
    assert_eq!(counters(&t, s), 3);
    t.put(0, "Lyra Dawnbringer", 1);
    assert_eq!((t.pt(m), kw(&t, m) & LIFELINK), ((4, 3), LIFELINK));
}
#[test]
fn banner_draws_for_angels_only() {
    let mut t = g();
    t.put(0, "Vanquisher's Banner", 1);
    t.put(0, "Plains", 3);
    t.hand(0, "Bishop of Wings");
    t.cast(0);
    assert_eq!(t.0.pl[0].hand.len(), 0);
    t.hand(0, "Segovian Angel");
    t.cast(0);
    assert_eq!((t.0.pl[0].hand.len(), t.pt(last(&t))), (1, (2, 2)));
}
#[test]
fn merchant_exalts_a_lone_attacker_per_clue() {
    let mut t = g();
    t.put(0, "Merchant of Truth", 1);
    let b = t.put(0, "Segovian Angel", 1);
    let c = t.put(0, "Segovian Angel", 1);
    kill(&mut t, b);
    assert_eq!(t.n(0, "Clue"), 1);
    t.put(0, "Clue", 2);
    t.hit(&[(c, 1)]);
    assert_eq!(t.life(1), 36);
    let mut t = g();
    t.put(0, "Merchant of Truth", 1);
    t.put(0, "Clue", 2);
    let (b, c) = (t.put(0, "Segovian Angel", 1), t.put(0, "Segovian Angel", 1));
    t.hit(&[(b, 1), (c, 1)]);
    assert_eq!(t.life(1), 38);
}
#[test]
fn emeria_returns_permanents_on_landfall() {
    for (land, on_bf) in [("Plains", 1), ("War Room", 0)] {
        let mut t = g();
        t.put(0, "Emeria Shepherd", 1);
        for n in ["Day of Judgment", "Lyra Dawnbringer", "Segovian Angel"] {
            let c = t.c(n);
            t.0.pl[0].gy.push(c);
        }
        t.hand(0, land);
        t.0.act(0, Action::Land(From::Hand(0)));
        assert_eq!((t.n(0, "Lyra Dawnbringer"), t.0.pl[0].hand.len(), t.0.pl[0].gy.len()), (on_bf, 1 - on_bf, 2));
    }
}
#[test]
fn emeria_is_cast_before_the_land() {
    let mut t = g();
    t.put(0, "Plains", 7);
    t.hand(0, "Plains");
    t.hand(0, "Emeria Shepherd");
    let c = t.c("Lyra Dawnbringer");
    t.0.pl[0].gy.push(c);
    t.0.main_phase();
    assert_eq!((t.n(0, "Emeria Shepherd"), t.n(0, "Lyra Dawnbringer")), (1, 1));
}
#[test]
fn sephara_for_one_mana_and_four_flyers() {
    let mut t = g();
    let f = t.put(0, "Segovian Angel", 3);
    t.put(0, "Plains", 1);
    t.hand(0, "Sephara, Sky's Blade");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)));
    t.put(0, "Seraph of the Sword", 1);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.cast(1);
    assert_eq!((t.n(0, "Sephara, Sky's Blade"), t.untapped(0)), (1, 1));
    assert_ne!(kw(&t, f) & INDESTRUCTIBLE, 0);
}
#[test]
fn herald_of_war_reduces_by_its_counters() {
    let mut t = g();
    let h = t.put(0, "Herald of War", 1);
    t.put(0, "Giada, Font of Hope", 1);
    t.hit(&[(h, 1)]);
    let i = t.0.idx(h).unwrap();
    assert_eq!((t.life(1), t.0.bf[i].counters), (36, 1));
    t.0.bf[i].counters = 3;
    let c = |t: &T, n: &str| t.0.spell_cost(0, t.c(n), From::Hand(0), 0).mv();
    assert_eq!((c(&t, "Lyra Dawnbringer"), c(&t, "Starnheim Aspirant"), c(&t, "Day of Judgment")), (2, 1, 4));
}
#[test]
fn court_of_grace_angel_or_spirit() {
    let mut t = g();
    t.put(0, "Court of Grace", 1);
    t.0.monarch = Some(1);
    t.0.begin_turn();
    assert_eq!((t.n(0, "Spirit 1/1"), t.n(0, "Angel 4/4")), (1, 0));
    t.0.monarch = Some(0);
    t.0.begin_turn();
    assert_eq!((t.n(0, "Spirit 1/1"), t.n(0, "Angel 4/4")), (1, 1));
}
#[test]
fn austere_command_picks_the_good_pair() {
    let mut t = g();
    let big = t.put(0, "Lyra Dawnbringer", 1);
    t.put(1, "Nogi, Draco-Zealot", 3);
    t.put(2, "Dragonspeaker Shaman", 2);
    t.put(2, "Sol Ring", 2);
    t.put(0, "Plains", 6);
    t.hand(0, "Austere Command");
    t.cast(0);
    assert!(t.0.idx(big).is_some());
    assert_eq!((t.n(2, "Dragonspeaker Shaman"), t.n(2, "Sol Ring")), (0, 0));
}
#[test]
fn tithes_taxes_attackers_and_blockers() {
    let mut t = g();
    let a = t.put(1, "Archangel of Tithes", 1);
    let r = t.put(0, "Lyra Dawnbringer", 1);
    let s = t.put(0, "Seraph of the Sword", 1);
    t.put(0, "Plains", 1);
    t.hit(&[(r, 1), (s, 1)]); // mana for one of them
    let i = t.0.idx(s).unwrap();
    assert!(!t.0.bf[i].tapped);
    let i = t.0.idx(a).unwrap();
    t.0.bf[i].tapped = true;
    t.put(0, "Segovian Angel", 1);
    let c = last(&t);
    let before = t.life(1);
    t.hit(&[(c, 1)]); // tapped: no tax
    assert_eq!(t.life(1), before - 2); // with Lyra's bonus

    let mut t = g();
    let a = t.put(0, "Archangel of Tithes", 1);
    t.put(1, "Dragon 6/6", 1);
    t.hit(&[(a, 1)]); // the Dragon would eat it, but its player has no mana
    assert_eq!(t.life(1), 37);
}
#[test]
fn valorous_stance_saves_or_kills() {
    let mut t = g();
    t.put(1, "Lyra Dawnbringer", 1);
    t.put(1, "Plains", 2);
    t.hand(1, "Valorous Stance");
    t.put(0, "Plains", 4);
    t.hand(0, "Fateful Absence");
    t.cast(0);
    assert_eq!((t.n(1, "Lyra Dawnbringer"), t.n(1, "Clue"), t.0.pl[1].hand.len()), (1, 1, 0));
    t.0.end_turn();
    let i = t.0.idx(t.0.bf.iter().find(|m| m.ctrl == 1 && m.t == 5).unwrap().id).unwrap();
    assert_eq!(t.0.bf[i].kw & INDESTRUCTIBLE, 0);
    t.hand(0, "Valorous Stance");
    t.cast(0);
    assert_eq!(t.n(1, "Lyra Dawnbringer"), 0);
}
#[test]
fn valorous_stance_saves_from_a_sweeper() {
    let mut t = g();
    t.put(1, "Lyra Dawnbringer", 1);
    t.put(1, "Segovian Angel", 1);
    t.put(1, "Plains", 2);
    t.hand(1, "Valorous Stance");
    t.put(0, "Plains", 4);
    t.hand(0, "Day of Judgment");
    t.cast(0);
    assert_eq!((t.n(1, "Lyra Dawnbringer"), t.n(1, "Segovian Angel")), (1, 0));
}
#[test]
fn swords_gives_life_equal_to_power() {
    let mut t = g();
    t.put(1, "Dragon 6/6", 1);
    t.put(0, "Plains", 1);
    t.hand(0, "Swords to Plowshares");
    t.cast(0);
    assert_eq!((t.life(1), t.n(1, "Dragon 6/6")), (46, 0));
}
#[test]
fn angelic_destiny_comes_back() {
    let mut t = g();
    t.put(0, "Plains", 4);
    let b = t.put(0, "Bishop of Wings", 1);
    t.hand(0, "Angelic Destiny");
    t.cast(0);
    assert_eq!((t.pt(b), kw(&t, b) & (FLYING | FIRST)), ((5, 8), FLYING | FIRST));
    kill(&mut t, b);
    assert_eq!(t.0.pl[0].hand, vec![t.c("Angelic Destiny")]);
    assert_eq!(t.n(0, "Spirit 1/1"), 1); // it died an Angel, and the Bishop saw it
}
#[test]
fn grasp_of_fate_holds_until_it_leaves() {
    let mut t = g();
    for p in 1..4 { t.put(p, "Leyline Tyrant", 1); }
    t.put(0, "Plains", 3);
    t.hand(0, "Grasp of Fate");
    t.cast(0);
    assert_eq!((1..4).map(|p| t.n(p, "Leyline Tyrant")).sum::<usize>(), 0);
    t.put(0, "Plains", 3);
    t.hand(0, "Cleansing Nova");
    let i = t.0.bf.iter().position(|m| m.card == t.c("Grasp of Fate")).unwrap();
    t.0.bf[i].owner = 0;
    t.put(0, "Plains", 2);
    t.put(1, "Sol Ring", 3);
    t.put(0, "Lyra Dawnbringer", 1);
    t.cast(0);
    assert_eq!((1..4).map(|p| t.n(p, "Leyline Tyrant")).sum::<usize>(), 3);
}
#[test]
fn eternal_dawn_keeps_you_in_the_game() {
    let mut t = g();
    let h = t.put(0, "Herald of Eternal Dawn", 1);
    t.0.pl[0].life = -5;
    t.0.settle();
    assert!(t.0.pl[0].alive);
    kill(&mut t, h);
    assert!(!t.0.pl[0].alive);
}
#[test]
fn defy_death_counts_giada_too() {
    let mut t = g();
    t.put(0, "Giada, Font of Hope", 1);
    t.put(0, "Plains", 5);
    let c = t.c("Lyra Dawnbringer");
    t.0.pl[0].gy.push(c);
    t.hand(0, "Defy Death");
    t.cast(0);
    assert_eq!(counters(&t, last(&t)), 3);
}
#[test]
fn small_cards() {
    let mut t = g();
    t.put(0, "Plains", 4);
    t.hand(0, "Serra Avenger");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)));
    t.0.turn = 13; // round 4
    t.cast(0);
    t.hand(0, "Angel of the Ruins");
    let lands = t.0.pl[0].library.len();
    t.0.act(0, Action::Cycle(0));
    assert_eq!((t.0.pl[0].hand.clone(), t.0.pl[0].library.len()), (vec![t.c("Plains")], lands - 1));

    let mut t = g();
    let f = t.put(0, "Firemane Commando", 1);
    let s = t.put(0, "Segovian Angel", 1);
    t.hit(&[(f, 1), (s, 1)]);
    assert_eq!(t.0.pl[0].hand.len(), 1);

    let mut t = g();
    t.put(1, "Metropolis Reformer", 1);
    t.0.pl[1].life = 3;
    t.put(0, "Plains", 1);
    let bolt = t.c("Lightning Bolt");
    let mut c = t.0.ctx(0, t.0.card_view(bolt, 0));
    t.0.run(&t.0.def(bolt).r.spell, &mut c);
    t.0.settle();
    assert_eq!(t.0.pl[1].life, 3 + 3); // it can only hit the Reformer, whose player gains that much
}
#[test]
fn giada_games_are_sound() {
    conserved(["giada", "lathliss", "giada", "lathliss"], 0..30);
}
#[test]
fn a_sweeper_kills_all_at_once() {
    // Bishop of Wings dies with the Angels and still makes a Spirit for each
    let mut t = T::of("giada");
    t.put(0, "Plains", 4);
    t.put(0, "Bishop of Wings", 1);
    t.put(0, "Angel of Finality", 2);
    t.hand(0, "Day of Judgment");
    t.cast(1);
    assert_eq!(t.n(0, "Angel of Finality") + t.n(0, "Bishop of Wings"), 0);
    assert_eq!(t.n(0, "Spirit 1/1"), 2);
}
/// How many attackers can be blocked at all: creatures on the ground are no blockers for flyers, and one creature with reach blocks only one of them.
#[test]
fn a_ground_army_does_not_stop_a_deadly_flight() {
    let kills = |blockers: &[&str], life: i32| {
        let mut t = T::of("giada");
        t.put(0, "Dragon 5/5", 4);
        for b in blockers { t.put(1, b, 1); }
        t.put(1, "Goblin 1/1", 6);
        t.0.pl[1].life = life;
        let mine: Vec<usize> = (0..t.0.bf.len()).filter(|&i| t.0.can_attack(&t.0.bf[i])).collect();
        assert_eq!(mine.len(), 4);
        t.0.kills_all(&mine, &[1]).is_some()
    };
    assert!(kills(&[], 20));
    assert!(kills(&["Birds of Paradise"], 15));
    assert!(!kills(&["Birds of Paradise"], 16));
    assert!(!kills(&["Birds of Paradise"; 2], 15));
}
