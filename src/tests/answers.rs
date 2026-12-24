//! Bounce and exile used for all they can do: out of the way of removal, after the attack, once more, in response.
use super::*;

fn they_cast(t: &mut T, p: u8, name: &str) {
    t.hand(p, name);
    t.0.active = p;
    let a = Action::Cast(From::Hand(t.0.pl[p as usize].hand.len() - 1), t.0.def(t.c(name)).plain_x());
    assert!(t.0.legal(p, a), "{name} can't be cast");
    t.0.act(p, a);
    t.0.settle();
}
fn holds(t: &T, p: usize, name: &str) -> usize { t.0.pl[p].hand.iter().filter(|&&c| c == t.c(name)).count() }
fn buried(t: &T, p: usize, name: &str) -> usize { t.0.pl[p].gy.iter().filter(|&&c| c == t.c(name)).count() }
fn bury(t: &mut T, p: usize, names: &[&str]) { for n in names { let c = t.c(n); t.0.pl[p].gy.push(c) } }
fn table(decks: [&str; 4]) -> T {
    let k = |s: &str| db().decks.iter().position(|d| d.slug == s).unwrap();
    let mut g = Game::new(db(), set(), &decks.map(k), 7);
    g.turn = 1;
    g.pl[0].land_drops = 1;
    T(g)
}
const DRAGON: &str = "Lathliss, Dragon Queen";

#[test]
fn removal_frees_an_exiled_card() {
    for (by, lands) in [("Exorcise", 2), ("Return to Dust", 4)] {
        let mut t = T::of("borg");
        t.put(0, "Plains", lands);
        t.put(1, "Sol Ring", 1);
        let land = t.put(1, "Snow-Covered Plains", 1);
        let ice = t.put(1, "On Thin Ice", 1);
        let (i, c) = (t.0.idx(ice).unwrap(), t.c("Myr Battlesphere"));
        t.0.bf[i].attached = land;
        t.0.bf[i].exiled.push((c, 0));
        t.0.phase = Phase::Main2;
        they_cast(&mut t, 0, by);
        assert_eq!((t.n(1, "On Thin Ice"), t.n(0, "Myr Battlesphere")), (0, 1), "{by}");
    }
}
#[test]
fn the_attack_comes_before_a_sweeping_ability() {
    // Aethersquall Ancient: all three attack, then everything goes back
    let mut t = T::of("satya");
    for n in ["Aethersquall Ancient", "Combustible Gearhulk", "Goldspan Dragon"] { t.put(0, n, 1); }
    t.0.pl[0].energy = 8;
    t.0.pl[2].life = 12;
    t.put(3, DRAGON, 1);
    t.put(3, "Dragon 5/5", 3);
    let had = t.life(2) + t.life(3);
    t.0.finish_turn();
    assert_eq!(had - t.life(2) - t.life(3), 16);
    assert_eq!(t.n(3, "Dragon 5/5"), 0);
    // Nevinyrral's Disk: the damage first
    let mut t = T::of("sai");
    t.put(0, "Island", 1);
    t.put(0, "Nevinyrral's Disk", 1);
    t.put(0, "Spire Golem", 2);
    t.put(0, "Thopter", 3);
    t.put(1, "Dragon 5/5", 4);
    t.0.pl[0].library.truncate(30);
    let had: i32 = (1..4).map(|q| t.0.pl[q].life).sum();
    t.0.finish_turn();
    assert_eq!((t.n(1, "Dragon 5/5"), had - (1..4).map(|q| t.0.pl[q].life).sum::<i32>()), (0, 7));
}
#[test]
fn synthetic_destiny_answers_a_sweeper() {
    let mut t = T::of("hermes");
    t.put(0, "Island", 8);
    t.put(0, "Bird 1/1", 4);
    t.hand(0, "Synthetic Destiny");
    t.put(1, "Mountain", 9);
    they_cast(&mut t, 1, "Blasphemous Act");
    assert_eq!((holds(&t, 0, "Synthetic Destiny"), t.n(0, "Bird 1/1")), (0, 0));
    t.0.end_turn();
    let big = t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & CREATURE != 0).count();
    assert!(big >= 4, "{big}");
}
#[test]
fn a_way_out_of_every_sweeper() {
    for (by, deck) in [("Farewell", "satya"), ("Blasphemous Act", "satya"), ("Farewell", "sai"), ("Blasphemous Act", "sai")] {
        let mut t = T::of(deck);
        if deck == "satya" {
            t.put(0, "Aethertide Whale", 1);
            t.0.pl[0].energy = 6;
        } else {
            t.put(0, "Island", 1);
            for n in ["Aether Spellbomb", "Steel Hellkite"] { t.put(0, n, 1); }
        }
        t.put(2, "Dragon 5/5", 1);
        t.put(1, if by == "Farewell" { "Plains" } else { "Mountain" }, 9);
        they_cast(&mut t, 1, by);
        assert_eq!(holds(&t, 0, if deck == "satya" { "Aethertide Whale" } else { "Steel Hellkite" }), 1, "{by} {deck}");
    }
}
#[test]
fn a_bounce_spell_saves_its_own_creature() {
    let mut t = T::of("hermes");
    t.put(0, "Island", 2);
    t.put(0, "Tidespout Tyrant", 1);
    t.hand(0, "Unsummon");
    t.put(1, "Plains", 1);
    they_cast(&mut t, 1, "Swords to Plowshares");
    assert_eq!((holds(&t, 0, "Tidespout Tyrant"), buried(&t, 0, "Unsummon"), t.life(0)), (1, 1, 40));
    // not for a bounce, which only does the same
    let mut t = T::of("hermes");
    t.put(0, "Island", 2);
    t.put(0, "Tidespout Tyrant", 1);
    t.hand(0, "Unsummon");
    t.put(1, "Island", 1);
    they_cast(&mut t, 1, "Unsummon");
    assert_eq!((holds(&t, 0, "Tidespout Tyrant"), holds(&t, 0, "Unsummon")), (1, 1));
    // Suspend: it comes back in two turns
    let mut t = T::of("irenicus");
    t.put(0, "Island", 2);
    t.put(0, "Deep-Sea Kraken", 1);
    t.hand(0, "Suspend");
    t.put(1, "Plains", 1);
    they_cast(&mut t, 1, "Swords to Plowshares");
    assert_eq!((t.0.pl[0].suspended.clone(), t.life(0)), (vec![(t.c("Deep-Sea Kraken"), 2)], 40));
}
#[test]
fn a_whale_isnt_paid_for_to_do_what_happens_anyway() {
    let mut t = T::of("satya");
    t.put(0, "Aethertide Whale", 1);
    t.0.pl[0].energy = 6;
    t.put(1, "Island", 1);
    they_cast(&mut t, 1, "Unsummon");
    assert_eq!((holds(&t, 0, "Aethertide Whale"), t.0.pl[0].energy), (1, 6));
}
#[test]
fn master_transmuter_returns_the_best_and_itself() {
    let mut t = T::of("sai");
    t.put(0, "Island", 1);
    t.put(0, "Master Transmuter", 1);
    for n in ["Meteor Golem", "Thopter", "Mind Stone", "Arcane Signet", "Sol Ring", "Ornithopter of Paradise", "Etherium Sculptor", "Foundry Inspector"] { t.put(0, n, 1); }
    for m in &mut t.0.bf { if m.types & (LAND | CREATURE) == 0 { m.tapped = true } }
    t.put(1, "Utvara Hellkite", 1);
    t.0.pl[0].land_drops = 0;
    t.0.main_phase();
    assert_eq!((t.n(1, "Utvara Hellkite"), t.n(0, "Meteor Golem")), (0, 1));
    // in answer to its own removal
    let mut t = T::of("sai");
    t.put(0, "Island", 1);
    t.put(0, "Master Transmuter", 1);
    t.hand(0, "Steel Hellkite");
    t.put(1, "Plains", 1);
    they_cast(&mut t, 1, "Swords to Plowshares");
    assert_eq!((holds(&t, 0, "Master Transmuter"), t.n(0, "Steel Hellkite"), t.life(0)), (1, 1, 40));
}
#[test]
fn resculpt_needs_something_to_exile() {
    let mut t = T::of("zaffai");
    t.put(0, "Island", 4);
    t.put(0, "Sol Ring", 1);
    t.hand(0, "Resculpt");
    t.0.main_phase();
    // (its own artifact may go for a 4/4, but never nothing)
    assert_eq!(t.n(0, "Elemental 4/4") + t.n(0, "Sol Ring"), 1);
    // removed in response: no token for anybody
    let mut t = T::of("zaffai");
    t.put(0, "Ghost Quarter", 1);
    t.0.act(0, Action::Ability(t.0.bf[0].id, 0, 0));
    assert_eq!(t.0.bf.len(), 0);
}
#[test]
fn tidespout_tyrant_uses_an_enter_trigger_again() {
    let mut t = T::of("hermes");
    t.put(0, "Island", 12);
    t.put(0, "Tidespout Tyrant", 1);
    t.put(0, "Scourge of Fleets", 1);
    t.hand(0, "Opt");
    for q in 1..4 { t.put(q, "Dragon 5/5", 5); }
    t.0.pl[0].land_drops = 0;
    t.0.main_phase();
    assert_eq!(t.0.bf.iter().filter(|m| m.card == t.c("Dragon 5/5")).count(), 0);
    // Everflowing Chalice for {0}
    let mut t = T::of("hermes");
    t.put(0, "Tidespout Tyrant", 1);
    t.hand(0, "Everflowing Chalice");
    t.put(1, "Utvara Hellkite", 1);
    t.0.pl[0].land_drops = 0;
    t.0.main_phase();
    assert_eq!((t.n(1, "Utvara Hellkite"), t.n(0, "Everflowing Chalice")), (0, 1));
}
#[test]
fn bojuka_bog_waits_for_a_graveyard() {
    let play = |full: bool| {
        let mut t = table(["sidisi", "gisa", "lathliss", "magar"]);
        for n in ["Swamp", "Bojuka Bog", "Swamp"] { t.hand(0, n); }
        if full { bury(&mut t, 1, &["Gravecrawler", "Diregraf Colossus", "Cemetery Reaper", "Lord of the Accursed", "Noxious Ghoul"]) }
        let f = t.0.pick_land(0).unwrap();
        t.0.def(t.0.from_card(0, f).unwrap()).name.clone()
    };
    assert_eq!((play(false).as_str(), play(true).as_str()), ("Swamp", "Bojuka Bog"));
}
#[test]
fn the_dangerous_graveyard_is_exiled() {
    let mut t = table(["giada", "lathliss", "gisa", "lathliss"]);
    bury(&mut t, 1, &["Mountain"; 7]);
    bury(&mut t, 2, &["Gravecrawler", "Diregraf Colossus", "Cemetery Reaper", "Lord of the Accursed", "Noxious Ghoul"]);
    let c = t.c("Angel of Finality");
    t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.settle();
    assert_eq!((t.0.pl[1].gy.len(), t.0.pl[2].gy.len()), (7, 0));
}
#[test]
fn a_graveyard_is_exiled_in_response() {
    // the mass reanimation
    let mut t = table(["magar", "brago", "lathliss", "lathliss"]);
    t.put(1, "Tormod's Crypt", 1);
    t.put(0, "Swamp", 9);
    bury(&mut t, 0, &[DRAGON, "Utvara Hellkite", "Leyline Tyrant", "Goldspan Dragon"]);
    they_cast(&mut t, 0, "Rise of the Dark Realms");
    assert_eq!((t.n(0, DRAGON), t.n(1, "Tormod's Crypt")), (0, 0));
}
#[test]
fn a_bounce_land_takes_back_the_bog() {
    let mut t = table(["magar", "gisa", "lathliss", "lathliss"]);
    for n in ["Mountain", "Mountain", "Swamp", "Bojuka Bog"] { t.put(0, n, 1); }
    for m in &mut t.0.bf { m.tapped = true }
    bury(&mut t, 1, &["Gravecrawler", "Diregraf Colossus", "Cemetery Reaper", "Lord of the Accursed", "Noxious Ghoul"]);
    let c = t.c("Rakdos Carnarium");
    t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.settle();
    assert_eq!(holds(&t, 0, "Bojuka Bog"), 1);
}
#[test]
fn removal_doesnt_wait_for_light_paws_in_danger() {
    let mut t = table(["lightpaws", "hapatra", "lathliss", "lathliss"]);
    t.put(0, "Snow-Covered Plains", 2);
    t.hand(0, "On Thin Ice");
    (t.0.pl[0].tax, t.0.pl[0].poison, t.0.pl[0].land_drops) = (2, 8, 0);
    t.put(1, "Hapatra, Vizier of Poisons", 1);
    t.put(1, "Fynn, the Fangbearer", 1);
    t.0.main_phase();
    assert_eq!((t.n(0, "On Thin Ice"), t.n(1, "Fynn, the Fangbearer")), (1, 0));
}
#[test]
fn the_mana_for_aetherize_stays() {
    let mut t = T::of("sai");
    t.put(0, "Island", 5);
    t.hand(0, "Aetherize");
    t.hand(0, "Foundry Inspector");
    t.put(1, "Dragon 5/5", 5);
    t.0.pl[0].life = 25;
    t.0.finish_turn();
    t.0.begin_turn();
    t.0.finish_turn();
    assert_eq!((t.life(0), t.n(1, "Dragon 5/5")), (25, 0));
}

// ---- what a critic found in the above
#[test]
fn resculpt_is_copied_for_every_other_creature() {
    let mut t = T::of("zaffai");
    t.put(0, "Snow-Covered Island", 6);
    t.put(0, "Mountain", 6);
    t.hand(0, "Resculpt");
    t.hand(0, "Radiant Performer");
    for q in 1..4 { for n in ["Utvara Hellkite", "Leyline Tyrant"] { t.put(q, n, 1); } }
    t.cast(0);
    let left = (1..4).map(|q| t.n(q, "Utvara Hellkite") + t.n(q, "Leyline Tyrant")).sum::<usize>();
    // (the Performer is one of the permanents it could target)
    assert_eq!((left, t.n(0, "Radiant Performer"), t.n(0, "Elemental 4/4")), (0, 0, 1));
    assert_eq!((1..4).map(|q| t.n(q, "Elemental 4/4")).sum::<usize>(), 6);
}
/// The first question to a person in the first seat about what player 2 casts.
fn asked(deck: &str, board: &[(&str, usize)], hand: &str, spell: &str, moves: &[crate::human::Move]) -> (Option<(String, usize, usize)>, T) {
    let mut t = T::of(deck);
    for &(n, k) in board { t.put(0, n, k); }
    t.put(1, "Snow-Covered Island", 4);
    t.put(1, "Snow-Covered Plains", 6);
    t.put(1, "Mountain", 1);
    for q in &mut t.0.pl { q.hand.clear() }
    t.hand(0, hand);
    t.0.human = Some(Box::new(crate::human::Human::new(0, moves.to_vec())));
    they_cast(&mut t, 1, spell);
    let a = match t.0.human.as_ref().unwrap().ask.clone() { Some(crate::human::Ask::Act { title, choices, hint, .. }) => Some((title, choices.len(), hint)), _ => None };
    (a, t)
}
#[test]
fn the_question_names_the_target_of_every_removal() {
    for (spell, to) in [("Resculpt", " on your Tidespout Tyrant"), ("Reality Shift", " on your Tidespout Tyrant"), ("Swords to Plowshares", " on your Tidespout Tyrant")] {
        let title = asked("hermes", &[("Island", 4), ("Tidespout Tyrant", 1)], "Counterspell", spell, &[]).0.unwrap().0;
        assert_eq!(title, format!("P2 lathliss casts {spell}{to}"));
    }
    // and it goes there
    let (_, t) = asked("hermes", &[("Island", 4), ("Tidespout Tyrant", 1)], "Counterspell", "Resculpt", &[crate::human::Move::Act(0)]);
    assert_eq!((t.n(0, "Tidespout Tyrant"), t.n(0, "Elemental 4/4")), (0, 1));
}
#[test]
fn a_person_may_whisk_a_creature_away() {
    for (deck, beast, card, lands) in [("hermes", "Tidespout Tyrant", "Unsummon", "Island"), ("irenicus", "Deep-Sea Kraken", "Suspend", "Snow-Covered Island")] {
        let play = |moves: &[crate::human::Move]| asked(deck, &[(lands, 2), (beast, 1)], card, "Swords to Plowshares", moves);
        let (a, _) = play(&[]);
        let (title, choices, hint) = a.unwrap_or_else(|| panic!("{card}: no question"));
        assert!(title.contains(beast) && (choices, hint) == (2, 1), "{title} {choices} {hint}");
        let (_, t) = play(&[crate::human::Move::Act(1)]);
        assert_eq!((t.n(0, beast), buried(&t, 0, card)), (0, 1));
        if card == "Unsummon" { assert_eq!(holds(&t, 0, beast), 1) } else { assert_eq!(t.0.pl[0].suspended, vec![(t.c(beast), 2)]) }
        // no: it is exiled, the card stays
        let (_, t) = play(&[crate::human::Move::Act(0)]);
        assert_eq!((t.n(0, beast), holds(&t, 0, beast), holds(&t, 0, card)), (0, 0, 1));
    }
}
#[test]
fn nothing_is_spent_on_a_creature_that_the_damage_cant_hurt() {
    let play = |safe: bool| {
        let mut t = T::of("giada");
        t.put(0, "Snow-Covered Island", 3);
        t.put(0, "Snow-Covered Plains", 3);
        let l = t.put(0, "Lyra Dawnbringer", 1);
        if safe { let i = t.0.idx(l).unwrap(); t.0.bf[i].tprot = 31 }
        t.hand(0, "Valorous Stance");
        t.put(1, "Mountain", 9);
        they_cast(&mut t, 1, "Blasphemous Act");
        (t.n(0, "Lyra Dawnbringer"), holds(&t, 0, "Valorous Stance"))
    };
    assert_eq!((play(true), play(false)), ((1, 1), (1, 0)));
}
#[test]
fn slip_out_the_back_dodges_every_sweeper() {
    for (spell, land) in [("Farewell", "Snow-Covered Plains"), ("Blasphemous Act", "Mountain"), ("Wrath of God", "Snow-Covered Plains")] {
        let mut t = T::of("irenicus");
        t.put(0, "Snow-Covered Island", 5);
        t.put(0, "Utvara Hellkite", 1);
        t.hand(0, "Slip Out the Back");
        t.put(1, land, 9);
        t.0.log = Some(vec![]);
        they_cast(&mut t, 1, spell);
        assert_eq!((holds(&t, 0, "Slip Out the Back"), buried(&t, 0, "Utvara Hellkite")), (0, 0), "{spell}: {:?}", t.0.log);
        assert!(t.0.phased.iter().any(|x| x.ctrl == 0), "{spell}");
    }
}
#[test]
fn a_player_with_hexproof_keeps_the_graveyard() {
    let mut t = table(["brago", "giada", "lathliss", "lathliss"]);
    let k = t.put(0, "Tormod's Crypt", 1);
    t.put(1, "Metropolis Reformer", 1);
    bury(&mut t, 1, &["Lyra Dawnbringer", "Angel of Finality"]);
    bury(&mut t, 2, &["Mountain"]);
    t.0.act(0, Action::Ability(k, 0, 0));
    t.0.settle();
    assert_eq!((t.0.pl[1].gy.len(), t.0.pl[2].gy.len()), (2, 0));
    // nor in response, unless all graveyards go
    for (by, saved) in [("Tormod's Crypt", true), ("Scavenger Grounds", false)] {
        let mut t = table(["magar", "brago", "lathliss", "lathliss"]);
        t.put(1, by, 1);
        t.put(1, "Snow-Covered Plains", 4);
        t.put(0, "Metropolis Reformer", 1);
        t.put(0, "Swamp", 9);
        bury(&mut t, 0, &[DRAGON, "Utvara Hellkite", "Leyline Tyrant", "Goldspan Dragon"]);
        they_cast(&mut t, 0, "Rise of the Dark Realms");
        assert_eq!(t.n(0, DRAGON), saved as usize, "{by}");
    }
}

// ---- a second critic
#[test]
fn a_person_saves_a_creature_from_a_sweeper_with_the_spellbomb() {
    let play = |spell: &str, moves: &[crate::human::Move]| asked("sai", &[("Snow-Covered Island", 8), ("Steel Hellkite", 1), ("Aether Spellbomb", 1)], "Mountain", spell, moves);
    for spell in ["Day of Judgment", "Blasphemous Act"] {
        let (title, choices, hint) = play(spell, &[]).0.unwrap_or_else(|| panic!("{spell}: no question"));
        assert!(title.contains("Steel Hellkite") && (choices, hint) == (2, 1), "{title} {choices} {hint}");
        let (_, t) = play(spell, &[crate::human::Move::Act(1)]);
        assert_eq!((holds(&t, 0, "Steel Hellkite"), t.n(0, "Aether Spellbomb")), (1, 0), "{spell}");
        let (_, t) = play(spell, &[crate::human::Move::Act(0)]);
        assert_eq!((buried(&t, 0, "Steel Hellkite"), t.n(0, "Aether Spellbomb")), (1, 1), "{spell}");
    }
    // one Spellbomb each
    let board = [("Snow-Covered Island", 8), ("Spire Golem", 1), ("Steel Hellkite", 1), ("Aether Spellbomb", 2)];
    let (_, t) = asked("sai", &board, "Mountain", "Day of Judgment", &[crate::human::Move::Act(1), crate::human::Move::Pick(vec![1]), crate::human::Move::Act(1)]);
    assert_eq!((holds(&t, 0, "Spire Golem"), holds(&t, 0, "Steel Hellkite"), t.n(0, "Aether Spellbomb")), (1, 1, 0));
    // two that would go: which one? (Not the token.)
    let board = [("Snow-Covered Island", 8), ("Spire Golem", 1), ("Steel Hellkite", 1), ("Thopter", 1), ("Aether Spellbomb", 1)];
    let (_, t) = asked("sai", &board, "Mountain", "Day of Judgment", &[crate::human::Move::Act(1)]);
    let Some(crate::human::Ask::Pick { title, options, .. }) = t.0.human.as_ref().unwrap().ask.clone() else { panic!() };
    assert_eq!((title.as_str(), options.len()), ("Which one gets out of the way?", 2));
    let (_, t) = asked("sai", &board, "Mountain", "Day of Judgment", &[crate::human::Move::Act(1), crate::human::Move::Pick(vec![0])]);
    assert_eq!((holds(&t, 0, "Spire Golem"), buried(&t, 0, "Steel Hellkite")), (1, 1));
}
#[test]
fn a_person_may_answer_a_sweeper_with_synthetic_destiny() {
    let play = |spell: &str, moves: &[crate::human::Move]| asked("hermes", &[("Snow-Covered Island", 8), ("Tidespout Tyrant", 1), ("Bird 1/1", 1)], "Synthetic Destiny", spell, moves);
    for spell in ["Farewell", "Blasphemous Act", "Day of Judgment"] {
        let (title, choices, hint) = play(spell, &[]).0.unwrap_or_else(|| panic!("{spell}: no question"));
        assert!(title.contains("Tidespout Tyrant") && (choices, hint) == (2, 1), "{spell}: {title} {choices} {hint}");
        // (the Tyrant returns something as the spell is cast)
        let (_, mut t) = play(spell, &[crate::human::Move::Act(1), crate::human::Move::Pick(vec![0])]);
        assert_eq!((holds(&t, 0, "Synthetic Destiny"), t.n(0, "Tidespout Tyrant"), buried(&t, 0, "Tidespout Tyrant")), (0, 0, 0), "{spell}");
        assert!(!t.0.over, "{:?}", t.0.human.as_ref().unwrap().ask);
        t.0.human = None;
        t.0.end_turn();
        assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 0 && m.types & CREATURE != 0).count(), 2, "{spell}");
        let (_, t) = play(spell, &[crate::human::Move::Act(0)]);
        assert_eq!((holds(&t, 0, "Synthetic Destiny"), t.n(0, "Tidespout Tyrant")), (1, 0), "{spell}");
    }
}
#[test]
fn eerie_interlude_saves_the_creature_that_is_aimed_at() {
    for (by, land, n) in [("Swords to Plowshares", "Snow-Covered Plains", 1), ("Reality Shift", "Snow-Covered Island", 2), ("Unsummon", "Snow-Covered Island", 1), ("Detention Sphere", "Tundra", 3), ("Venser, Shaper Savant", "Snow-Covered Island", 4)] {
        let mut t = T::of("brago");
        t.put(0, "Snow-Covered Plains", 8);
        t.put(0, "Angel of Indemnity", 1);
        t.hand(0, "Eerie Interlude");
        t.put(1, if land == "Tundra" { "Command Tower" } else { land }, n);
        if land == "Tundra" { t.put(1, "Snow-Covered Plains", 1); t.put(1, "Snow-Covered Island", 1); }
        they_cast(&mut t, 1, by);
        assert_eq!((holds(&t, 0, "Eerie Interlude"), t.n(0, "Angel of Indemnity")), (0, 0), "{by}");
        t.0.end_turn();
        assert_eq!(t.n(0, "Angel of Indemnity"), 1, "{by}");
    }
}
#[test]
fn a_person_is_told_whom_eerie_interlude_saves() {
    use crate::human::{Ask, Move};
    let board = [("Snow-Covered Plains", 8), ("Angel of Indemnity", 1), ("Helpful Hunter", 1)];
    let play = |moves: &[Move]| asked("brago", &board, "Eerie Interlude", "Swords to Plowshares", moves);
    assert_eq!(play(&[]).0.unwrap().2, 1);
    let (_, t) = play(&[Move::Act(1)]);
    let Some(Ask::Pick { options, min, hint, .. }) = t.0.human.as_ref().unwrap().ask.clone() else { panic!() };
    let angel = options.iter().position(|o| o.card == Some(t.c("Angel of Indemnity"))).unwrap();
    assert!((options.len(), min) == (2, 0) && hint.contains(&angel), "{options:?} {hint:?}");
    let (_, mut t) = play(&[Move::Act(1), Move::Pick(hint)]);
    t.0.human = None;
    t.0.end_turn();
    assert_eq!(t.n(0, "Angel of Indemnity"), 1);
}
