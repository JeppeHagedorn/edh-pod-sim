//! The building blocks of src/blocks.rs, on cards as tools/from_forge.py converts them (src/tests/blocks.json, made by `tools/forge_decks.py --test`).
use crate::db::*;
use crate::game::*;
use std::sync::OnceLock;

/// With the decks of these tests, or without any of their cards.
fn load(ours: bool) -> Db {
    let read = |p: &str| std::fs::read_to_string(p).unwrap();
    let mine: serde_json::Value = serde_json::from_str(include_str!("blocks.json")).unwrap();
    let mut oracle: serde_json::Value = serde_json::from_str(&read("data/oracle.json")).unwrap();
    for (k, v) in mine["oracle"].as_object().unwrap() { oracle[k] = v.clone() }
    let mut maps: Vec<(String, String)> = std::fs::read_dir("data/cards").unwrap().map(|e| e.unwrap().path().to_str().unwrap().to_string()).filter(|p| p.ends_with(".json")).map(|p| (p.clone(), read(&p))).collect();
    maps.push(("blocks".into(), serde_json::json!({ "tokens": mine["tokens"], "cards": mine["cards"] }).to_string()));
    maps.sort();
    let others = [("lathliss".to_string(), read("data/decks/lathliss.json"))];
    if !ours { return Db::build(&oracle.to_string(), &maps, &others).unwrap() }
    Db::build(&oracle.to_string(), &maps, &[("blocks".into(), mine["deck"].to_string()), ("lathliss".into(), read("data/decks/lathliss.json")), ("ur".into(), serde_json::json!({ "name": "ur", "commander": "The Ur-Dragon", "tribe": "", "cards": { "Mountain": 98, "Shivan Dragon": 1 } }).to_string()),
        ("knights".into(), serde_json::json!({ "name": "knights", "commander": "Sidar Jabari of Zhalfir", "tribe": "", "cards": { "Plains": 98, "White Knight": 1 } }).to_string())]).unwrap()
}
fn db() -> &'static Db {
    static D: OnceLock<Db> = OnceLock::new();
    D.get_or_init(|| load(true))
}
pub(super) static SET: Settings = Settings { focus: 1.5, max_turns: 200 };
pub(super) struct B(pub Game);
impl B {
    /// Player 0 plays all the cards of these tests, in the first main phase of turn 5; the others Lathliss.
    pub(super) fn new() -> B {
        let mut g = Game::new(db(), &SET, &[0, 1, 1, 1], 7);
        (g.turn, g.pl[0].land_drops) = (5, 1);
        for q in &mut g.pl { q.hand.clear() }
        B(g)
    }
    pub(super) fn c(&self, n: &str) -> CardId { *self.0.db.index.get(n).unwrap_or_else(|| panic!("{n}")) }
    /// A permanent that has been there for a while.
    pub(super) fn put(&mut self, p: u8, n: &str) -> u32 {
        let c = self.c(n);
        let id = self.0.enter(c, p, p, 0, false, false, None);
        self.0.drop_triggers();
        self.0.refresh();
        let i = self.0.idx(id).unwrap_or_else(|| panic!("{n} is not there"));
        (self.0.bf[i].sick, self.0.bf[i].tapped, self.0.bf[i].born, self.0.bf[i].used) = (false, false, 0, 0);
        self.0.refresh();
        id
    }
    pub(super) fn lands(&mut self, p: u8, n: &str, k: usize) { for _ in 0..k { self.put(p, n); } }
    /// It enters with its triggers.
    pub(super) fn enters(&mut self, p: u8, n: &str) -> u32 {
        let c = self.c(n);
        let id = self.0.enter(c, p, p, 0, false, false, None);
        self.0.settle();
        id
    }
    pub(super) fn hand(&mut self, n: &str) { let c = self.c(n); self.0.pl[0].hand.push(c) }
    pub(super) fn cast(&mut self, n: &str, x: i32) {
        let c = self.c(n);
        let k = self.0.pl[0].hand.iter().position(|&h| h == c).unwrap_or_else(|| { self.0.pl[0].hand.push(c); self.0.pl[0].hand.len() - 1 });
        let a = Action::Cast(From::Hand(k), x);
        assert!(self.0.legal(0, a), "{n} can't be cast");
        self.0.act(0, a);
    }
    pub(super) fn act(&mut self, id: u32, k: u8, x: i32) {
        let a = Action::Ability(id, k, x);
        assert!(self.0.legal(0, a), "not usable");
        self.0.act(0, a);
    }
    pub(super) fn top(&mut self, n: &str) { let c = self.c(n); self.0.pl[0].library.push(c) }
    pub(super) fn grave(&mut self, p: usize, n: &str) { let c = self.c(n); self.0.pl[p].gy.push(c) }
    pub(super) fn n(&self, p: u8, n: &str) -> usize { let c = self.c(n); self.0.bf.iter().filter(|m| m.ctrl == p && m.card == c).count() }
    /// Tokens of this creature type.
    pub(super) fn tokens(&self, p: u8, kind: &str) -> usize { self.0.bf.iter().filter(|m| m.ctrl == p && self.0.def(m.card).token && self.0.def(m.card).kinds.iter().any(|k| k == kind)).count() }
    pub(super) fn at(&self, id: u32) -> &Perm { &self.0.bf[self.0.idx(id).expect("gone")] }
    pub(super) fn pt(&self, id: u32) -> (i32, i32) { (self.at(id).p, self.at(id).t) }
    pub(super) fn there(&self, id: u32) -> bool { self.0.idx(id).is_some() }
    pub(super) fn cards(&self) -> usize { self.0.pl[0].hand.len() }
    pub(super) fn kill(&mut self, id: u32) { let i = self.0.idx(id).unwrap(); self.0.leave(i, How::Destroy); self.0.settle() }
    pub(super) fn sac(&mut self, id: u32) { let i = self.0.idx(id).unwrap(); self.0.leave(i, How::Sacrifice); self.0.settle() }
    pub(super) fn blocks(&self, b: u32, a: u32) -> bool { self.0.may_block(self.at(b), self.at(a)) }
    pub(super) fn hit(&mut self, att: &[(u32, u8)]) { self.0.phase = Phase::Combat; self.0.combats(Some(att.to_vec())); }
    pub(super) fn cost(s: &str) -> Cost { s.to_string().try_into().unwrap() }
    pub(super) fn pays(&self, s: &str) -> bool { self.0.can_pay(0, &B::cost(s), None, 0) }
    /// Player 0's next turn begins.
    pub(super) fn my_upkeep(&mut self) { self.0.active = 0; self.0.begin_turn() }
}

// ---- the tests
#[test]
fn mana_of_a_chosen_colour() {
    let mut t = B::new();
    t.lands(0, "Forest", 1);
    let id = t.enters(0, "Thriving Isle");
    let i = t.0.idx(id).unwrap();
    assert!(t.0.bf[i].tapped && t.0.bf[i].chosen.count_ones() == 1 && t.0.bf[i].chosen != 2, "a colour other than blue");
    (t.0.bf[i].tapped, t.0.bf[i].chosen) = (false, 8);
    assert!(t.pays("{R}{G}") && t.pays("{U}{G}") && !t.pays("{B}{G}") && !t.pays("{U}{R}"));
}
#[test]
fn vivid_lands_spend_a_counter_only_for_another_colour() {
    let mut t = B::new();
    let id = t.enters(0, "Vivid Grove");
    assert!(t.at(id).tapped && t.at(id).charge == 2);
    let ready = |t: &mut B| { let i = t.0.idx(id).unwrap(); t.0.bf[i].tapped = false; };
    ready(&mut t);
    t.lands(0, "Mountain", 2);
    // green: no counter
    t.cast("Llanowar Elves", 0);
    assert_eq!((t.at(id).tapped, t.at(id).charge), (true, 2));
    ready(&mut t);
    // (any colour: any of the commander's, black, red and white)
    assert!(t.pays("{W}"));
    t.cast("Legion's Landing", 0);
    assert_eq!((t.at(id).tapped, t.at(id).charge), (true, 1));
    ready(&mut t);
    let i = t.0.idx(id).unwrap();
    t.0.bf[i].charge = 0;
    assert!(!t.pays("{W}") && t.pays("{G}"), "and it stays without counters");
}
#[test]
fn evoke_and_echo() {
    let mut t = B::new();
    t.lands(0, "Island", 5);
    t.cast("Mulldrifter", 1);
    assert_eq!((t.n(0, "Mulldrifter"), t.cards(), t.0.pl[0].gy.len()), (0, 2, 1));
    let mut t = B::new();
    t.lands(0, "Island", 5);
    t.cast("Mulldrifter", 0);
    assert_eq!((t.n(0, "Mulldrifter"), t.cards()), (1, 2));
    // echo: paid once, at the first upkeep
    let mut t = B::new();
    t.lands(0, "Mountain", 4);
    let id = t.enters(0, "Mogg War Marshal");
    assert_eq!(t.tokens(0, "Goblin"), 1);
    t.0.turn += 3;
    t.my_upkeep();
    let paid = t.there(id);
    assert_eq!(t.tokens(0, "Goblin"), 2 - paid as usize, "it was paid for, or it died and left a Goblin");
    if paid { t.0.turn += 3; let g = t.tokens(0, "Goblin"); t.my_upkeep(); assert_eq!((t.there(id), t.tokens(0, "Goblin")), (true, g)) }
    let mut t = B::new();
    let id = t.enters(0, "Mogg War Marshal");
    t.0.turn += 3;
    t.my_upkeep();
    assert!(!t.there(id), "nothing to pay with");
}
#[test]
fn more_tokens_and_more_counters() {
    let mut t = B::new();
    t.put(0, "Adrix and Nev, Twincasters");
    t.enters(0, "Mogg War Marshal");
    assert_eq!(t.tokens(0, "Goblin"), 2);
    t.enters(1, "Mogg War Marshal");
    assert_eq!(t.tokens(1, "Goblin"), 1, "only one's own");
    t.enters(0, "Forest");
    assert_eq!(t.n(0, "Forest"), 1, "only tokens");
    let bear = t.put(0, "Runeclaw Bear");
    t.put(0, "Hardened Scales");
    let i = t.0.idx(bear).unwrap();
    t.0.add_counters(i, 1);
    assert_eq!(t.at(bear).counters, 2);
    t.put(0, "Corpsejack Menace");
    let i = t.0.idx(bear).unwrap();
    t.0.add_counters(i, 1);
    assert_eq!(t.at(bear).counters, 6, "(1 + 1) * 2 more: its controller chooses the order");
    let h = t.enters(0, "Kalonian Hydra");
    assert_eq!(t.at(h).counters, 10, "it enters with (4 + 1) * 2");
}
#[test]
fn whatever_is_sacrificed() {
    let mut t = B::new();
    let tracker = t.put(0, "Tireless Tracker");
    t.enters(0, "Forest");
    let clue = t.0.bf.iter().find(|m| m.card == t.c("Clue")).unwrap().id;
    t.sac(clue);
    assert_eq!(t.at(tracker).counters, 1);
    let bear = t.put(0, "Runeclaw Bear");
    t.sac(bear);
    assert_eq!(t.at(tracker).counters, 1, "a Clue it has to be");
    let mut t = B::new();
    t.put(0, "Mayhem Devil");
    let bear = t.put(1, "Runeclaw Bear");
    let all = |t: &B| (0..4).map(|q| t.0.pl[q].life).sum::<i32>();
    let was = all(&t);
    t.sac(bear);
    assert_eq!(all(&t), was - 1, "whoever sacrifices");
}
#[test]
fn eminence_works_from_the_command_zone() {
    let mut t = B::new();
    // (this deck's commander is whatever its list says: only for this test)
    let g = &mut t.0;
    assert_eq!(db().cards[g.deck(0).commander as usize].name, "Edgar Markov");
    g.pl[0].cmd_zone = true;
    t.lands(0, "Swamp", 6);
    t.cast("Vampire Nighthawk", 0);
    assert_eq!(t.tokens(0, "Vampire"), 1, "from the command zone");
    t.0.pl[0].cmd_zone = false;
    t.cast("Vampire Nighthawk", 0);
    assert_eq!(t.tokens(0, "Vampire"), 1, "not from a graveyard or library");
    t.lands(0, "Swamp", 3);
    t.put(0, "Edgar Markov");
    t.cast("Vampire Nighthawk", 0);
    assert_eq!(t.tokens(0, "Vampire"), 2, "from the battlefield, once");
}
#[test]
fn less_for_others_from_the_command_zone() {
    // The Ur-Dragon's discount, from the command zone, for other Dragons only
    let ur = db().index["The Ur-Dragon"];
    let mut t = B::new();
    t.lands(0, "Mountain", 5);
    t.hand("Shivan Dragon");
    let c = Action::Cast(From::Hand(0), 0);
    assert!(!t.0.legal(0, c), "six mana");
    let mut g = Game::new(db(), &SET, &[2, 1, 1, 1], 7);
    assert_eq!(g.deck(0).commander, ur);
    (g.turn, g.pl[0].land_drops, g.pl[0].cmd_zone) = (5, 1, true);
    g.pl[0].hand.clear();
    let mut t = B(g);
    t.lands(0, "Mountain", 5);
    t.hand("Shivan Dragon");
    assert!(t.0.legal(0, c), "one less");
    t.0.pl[0].cmd_zone = false;
    assert!(!t.0.legal(0, c), "not from anywhere else");
}
#[test]
fn a_face_that_turns_back_needs_its_card_only_in_play() {
    // the other face is among the tokens, which every pod has; its card isn't
    let d = load(false);
    assert!(d.index.contains_key("Stalking Vampire") && !d.index.contains_key("Screeching Bat"));
    assert!(db().index.contains_key("Screeching Bat"));
}
#[test]
fn a_loop_of_choices_ends() {
    let mut t = B::new();
    let (a, b) = (t.put(0, "Enduring Scalelord"), t.put(0, "Enduring Scalelord"));
    let i = t.0.idx(a).unwrap();
    t.0.add_counters(i, 1);
    t.0.settle();
    assert!(t.at(a).counters > 40 && t.at(b).counters > 40, "it goes on as long as it is allowed to: {} {}", t.at(a).counters, t.at(b).counters);
}
#[test]
fn an_attack_is_seen_from_the_command_zone_once() {
    let sidar = db().index["Sidar Jabari of Zhalfir"];
    let play = |home: bool, n: &str| {
        let mut g = Game::new(db(), &SET, &[3, 1, 1, 1], 7);
        assert_eq!(g.deck(0).commander, sidar);
        (g.turn, g.active, g.pl[0].cmd_zone) = (5, 0, home);
        g.pl[0].hand.clear();
        let mut t = B(g);
        let (a, b) = (t.put(0, n), t.put(0, n));
        t.hit(&[(a, 1), (b, 2)]);
        (t.cards(), t.0.pl[0].gy.len())
    };
    // a card drawn and one discarded, however many Knights attack
    assert_eq!(play(true, "White Knight"), (0, 1));
    assert_eq!(play(false, "White Knight"), (0, 0), "not from anywhere else");
    assert_eq!(play(true, "Runeclaw Bear"), (0, 0), "no Knight");
}
#[test]
fn exploring_and_amassing() {
    let mut t = B::new();
    let c = t.put(0, "Merfolk Branchwalker");
    t.top("Forest");
    let e = t.c("Merfolk Branchwalker");
    let fx = &db().cards[e as usize].r.trig[0].fx;
    let run = |t: &mut B| { let v = t.0.view(t.0.idx(c).unwrap()); let mut x = t.0.ctx(0, v); t.0.run(fx, &mut x); t.0.settle() };
    run(&mut t);
    assert_eq!((t.cards(), t.at(c).counters), (1, 0), "a land goes to hand");
    t.top("Runeclaw Bear");
    let (lib, gy) = (t.0.pl[0].library.len(), t.0.pl[0].gy.len());
    run(&mut t);
    assert_eq!((t.at(c).counters, t.cards()), (1, 1));
    assert_eq!(t.0.pl[0].library.len() + t.0.pl[0].gy.len(), lib + gy, "back on top or into the graveyard");
    t.0.active = 0;
    t.enters(0, "Herald of the Dreadhorde");
    let h = t.0.bf.last().unwrap().id;
    t.kill(h);
    let army = |t: &B| t.0.bf.iter().filter(|m| t.0.def(m.card).name.contains("Army")).map(|m| (m.p, m.t)).collect::<Vec<_>>();
    assert_eq!(army(&t), [(2, 2)]);
    t.enters(0, "Herald of the Dreadhorde");
    let h = t.0.bf.last().unwrap().id;
    t.kill(h);
    assert_eq!(army(&t), [(4, 4)], "the same Army grows");
}
#[test]
fn evasion_by_a_filter() {
    let mut t = B::new();
    let champion = t.put(0, "Champion of Lambholt");
    let bear = t.put(0, "Runeclaw Bear");
    let foe = t.put(1, "Runeclaw Bear");
    assert!(t.blocks(foe, bear), "1 power isn't more than 2");
    let i = t.0.idx(champion).unwrap();
    t.0.add_counters(i, 2);
    t.0.refresh();
    assert!(!t.blocks(foe, bear) && !t.blocks(foe, champion) && t.blocks(bear, foe), "power 3: smaller creatures can't block hers");
    // intimidate: artifacts and creatures that share a colour
    let mut t = B::new();
    let a = t.put(0, "Bladetusk Boar");
    let (red, green, robot) = (t.put(1, "Mogg War Marshal"), t.put(1, "Runeclaw Bear"), t.put(1, "Ornithopter"));
    assert!(t.blocks(red, a) && !t.blocks(green, a) && t.blocks(robot, a));
    // forestwalk
    let w = t.put(0, "Somberwald Dryad");
    assert!(t.blocks(green, w));
    t.lands(1, "Forest", 1);
    assert!(!t.blocks(green, w));
}
#[test]
fn delayed_triggers() {
    let mut t = B::new();
    let g = t.put(0, "The Locust God");
    // (it isn't this deck's commander)
    t.kill(g);
    assert_eq!((t.cards(), t.0.pl[0].gy.len()), (0, 1));
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    assert!(t.0.pl[0].hand.contains(&t.c("The Locust God")), "back in hand at the end step");
}
#[test]
fn damage_that_is_replaced() {
    let mut t = B::new();
    t.put(0, "Angrath's Marauders");
    let bear = t.put(0, "Runeclaw Bear");
    let foe = t.put(1, "Kalonian Hydra");
    let v = t.0.view(t.0.idx(bear).unwrap());
    let life = t.0.pl[1].life;
    t.0.dmg_player(1, 2, &v, true);
    assert_eq!(t.0.pl[1].life, life - 4);
    let w = t.0.view(t.0.idx(foe).unwrap());
    let life = t.0.pl[0].life;
    t.0.dmg_player(0, 2, &w, true);
    assert_eq!(t.0.pl[0].life, life - 2, "only its controller's sources");
    // Fog Bank: neither deals nor takes combat damage
    let fog = t.put(1, "Fog Bank");
    let i = t.0.idx(fog).unwrap();
    t.0.hitting = true;
    t.0.dmg_perm(i, 3, &v);
    assert_eq!(t.at(fog).dmg, 0);
    t.0.hitting = false;
    let i = t.0.idx(fog).unwrap();
    t.0.dmg_perm(i, 3, &v);
    assert_eq!(t.at(fog).dmg, 6, "other damage goes through (and is doubled)");
}
#[test]
fn artifacts_that_are_creatures_in_ones_turn() {
    let mut t = B::new();
    t.put(0, "Bello, Bard of the Brambles");
    let tome = t.put(0, "Gilded Lotus");
    let ring = t.put(0, "Sol Ring");
    assert!(t.at(tome).types & CREATURE != 0 && t.pt(tome) == (4, 4) && t.at(tome).kw & (HASTE | INDESTRUCTIBLE) == HASTE | INDESTRUCTIBLE);
    assert!(t.at(ring).types & CREATURE == 0, "mana value 1");
    let was = t.cards();
    let life = t.0.pl[1].life;
    t.hit(&[(tome, 1)]);
    assert_eq!((t.0.pl[1].life, t.cards()), (life - 4, was + 1), "and it draws a card");
    t.0.active = 1;
    t.0.refresh();
    assert!(t.at(tome).types & CREATURE == 0);
}
#[test]
fn spells_with_cascade_from_a_permanent() {
    let mut t = B::new();
    t.put(0, "Zhulodok, Void Gorger");
    t.lands(0, "Forest", 8);
    t.top("Runeclaw Bear");
    t.top("Forest");
    t.top("Runeclaw Bear");
    t.hand("Meteor Golem");
    t.cast("Meteor Golem", 0);
    assert_eq!(t.n(0, "Runeclaw Bear"), 2, "cascade, cascade");
    t.top("Runeclaw Bear");
    t.cast("Ornithopter", 0);
    assert_eq!(t.n(0, "Runeclaw Bear"), 2, "mana value 0");
}
#[test]
fn filters_with_a_number_that_varies() {
    let mut t = B::new();
    t.lands(0, "Swamp", 4);
    t.lands(0, "Forest", 4);
    let (small, big) = (t.put(1, "Runeclaw Bear"), t.put(1, "Kalonian Hydra"));
    t.cast("Gaze of Granite", 2);
    assert!(!t.there(small) && t.there(big) && t.n(0, "Forest") == 4, "X = 2");
}
#[test]
fn cards_into_a_graveyard_from_anywhere() {
    let mut t = B::new();
    let z = t.put(0, "Vulturous Zombie");
    let c = t.c("Runeclaw Bear");
    t.0.pl[1].library.extend([c; 3]);
    let bear = t.put(1, "Runeclaw Bear");
    t.kill(bear);
    assert_eq!(t.at(z).counters, 1);
    let bear = t.put(0, "Runeclaw Bear");
    t.kill(bear);
    assert_eq!(t.at(z).counters, 1, "an opponent's graveyard");
    let g = t.enters(1, "Mogg War Marshal");
    let goblin = t.0.bf.iter().find(|m| m.ctrl == 1 && t.0.def(m.card).token).unwrap().id;
    t.kill(goblin);
    assert!(t.there(g) && t.at(z).counters == 1, "a token is no card");
}
#[test]
fn becomes_tapped() {
    let mut t = B::new();
    let e = t.put(0, "Emmara, Soul of the Accord");
    t.0.settle();
    t.hit(&[(e, 1)]);
    let n = |t: &B| t.0.bf.iter().filter(|m| m.ctrl == 0 && t.0.def(m.card).token).count();
    assert_eq!(n(&t), 1);
    t.0.settle();
    assert_eq!(n(&t), 1, "once");
}
#[test]
fn counters_and_the_top_of_the_library() {
    let mut t = B::new();
    let h = t.put(0, "Kalonian Hydra");
    let bear = t.put(0, "Runeclaw Bear");
    let i = t.0.idx(bear).unwrap();
    t.0.bf[i].counters = 1;
    t.hit(&[(h, 1)]);
    assert_eq!((t.at(h).counters, t.at(bear).counters), (8, 2));
    let mut t = B::new();
    t.top("Forest");
    t.enters(0, "Coiling Oracle");
    assert_eq!((t.n(0, "Forest"), t.cards()), (1, 0));
    t.top("Runeclaw Bear");
    t.enters(0, "Coiling Oracle");
    assert_eq!((t.n(0, "Forest"), t.cards()), (1, 1));
}
#[test]
fn a_land_that_wants_to_be_paid_for() {
    let mut t = B::new();
    t.lands(0, "Forest", 1);
    let id = t.enters(0, "Rupture Spire");
    assert!(t.there(id) && t.0.bf.iter().all(|m| m.tapped), "{{1}} from the Forest");
    let id = t.enters(0, "Rupture Spire");
    assert!(!t.there(id));
}
#[test]
fn experience_counters_stay_with_the_player() {
    let mut t = B::new();
    t.lands(0, "Forest", 5);
    let k = t.put(0, "Kalemne, Disciple of Iroas");
    t.cast("Kalonian Hydra", 0);
    assert_eq!((t.0.pl[0].experience, t.pt(k)), (1, (4, 4)));
    t.kill(k);
    let k = t.put(0, "Kalemne, Disciple of Iroas");
    assert_eq!(t.pt(k), (4, 4));
}
#[test]
fn other_shapes_until_end_of_turn() {
    let mut t = B::new();
    t.lands(0, "Plains", 4);
    let m = t.put(0, "Mirror Entity");
    let (bear, foe) = (t.put(0, "Runeclaw Bear"), t.put(1, "Runeclaw Bear"));
    let i = t.0.idx(bear).unwrap();
    t.0.bf[i].counters = 1;
    t.act(m, 0, 4);
    assert_eq!((t.pt(m), t.pt(bear), t.pt(foe)), ((4, 4), (5, 5), (2, 2)), "counters on top of the new size");
    assert!(t.at(bear).subs & db().sub_bit("Vampire") != 0);
    t.0.rest_of_turn();
    t.0.refresh();
    assert_eq!((t.pt(m), t.pt(bear), t.at(bear).subs & db().sub_bit("Vampire")), ((1, 1), (3, 3), 0));
    // a land of yours: X is the power of Obuun
    let mut t = B::new();
    let l = t.put(0, "Forest");
    t.put(0, "Obuun, Mul Daya Ancestor");
    t.0.phase = Phase::Combat;
    let v = t.0.view(0);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    assert!(t.pt(l) == (3, 3) && t.at(l).types & CREATURE != 0 && t.at(l).kw & (TRAMPLE | HASTE) == TRAMPLE | HASTE);
    t.0.rest_of_turn();
    t.0.refresh();
    assert!(t.at(l).types & CREATURE == 0);
}
#[test]
fn flashback_that_costs_life() {
    let mut t = B::new();
    t.lands(0, "Island", 2);
    t.grave(0, "Deep Analysis");
    let a = Action::Cast(From::Gy(0), 0);
    assert!(t.0.legal(0, a));
    let life = t.0.pl[0].life;
    t.0.act(0, a);
    assert_eq!((t.0.pl[0].life, t.cards(), t.0.pl[0].gy.len()), (life - 3, 2, 0));
    t.grave(0, "Deep Analysis");
    for m in &mut t.0.bf { m.tapped = false }
    t.0.pl[0].life = 3;
    assert!(!t.0.legal(0, a));
}
#[test]
fn counters_as_a_cost() {
    let mut t = B::new();
    t.lands(0, "Forest", 3);
    let g = t.enters(0, "Ghave, Guru of Spores");
    assert_eq!(t.pt(g), (5, 5));
    let k = db().cards[t.c("Ghave, Guru of Spores") as usize].r.act.iter().position(|a| a.plus_f.is_some()).unwrap() as u8;
    t.act(g, k, 0);
    assert_eq!((t.at(g).counters, t.tokens(0, "Saproling")), (4, 1));
    let i = t.0.idx(g).unwrap();
    t.0.bf[i].counters = 0;
    t.0.bf[i].tbase = Some([1, 1]);
    t.0.refresh();
    assert!(!t.0.legal(0, Action::Ability(g, k, 0)));
}
#[test]
fn auras_that_send_a_creature_elsewhere() {
    let mut t = B::new();
    let foe = t.put(1, "Runeclaw Bear");
    t.0.aura_on("Vow of Duty", foe);
    assert_eq!(t.pt(foe), (4, 4));
    assert!(!t.0.may_attack(t.at(foe), 0) && t.0.may_attack(t.at(foe), 2));
    let mut t = B::new();
    let foe = t.put(1, "Runeclaw Bear");
    t.0.aura_on("Shiny Impetus", foe);
    assert_eq!((t.pt(foe), t.at(foe).urged), ((4, 4), 1), "goaded by the Aura's controller");
    t.0.active = 1;
    t.hit(&[(foe, 2)]);
    assert_eq!((t.n(0, "Treasure"), t.n(1, "Treasure")), (1, 0));
}
#[test]
fn it_does_not_untap() {
    let mut t = B::new();
    let g = t.put(0, "Basalt Monolith");
    let bear = t.put(0, "Runeclaw Bear");
    for id in [g, bear] { let i = t.0.idx(id).unwrap(); t.0.bf[i].tapped = true }
    t.my_upkeep();
    assert!(t.at(g).tapped && !t.at(bear).tapped);
}
#[test]
fn everybodys_hand_and_land_drops() {
    let mut t = B::new();
    let m = t.put(0, "Magus of the Wheel");
    t.lands(0, "Mountain", 2);
    t.hand("Forest");
    t.act(m, 0, 0);
    assert!((0..4).all(|q| t.0.pl[q].hand.len() == 7));
    let mut t = B::new();
    t.put(1, "Rites of Flourishing");
    t.my_upkeep();
    assert_eq!(t.0.pl[0].land_drops, 2);
}
#[test]
fn from_a_graveyard_onto_the_battlefield() {
    let mut t = B::new();
    t.lands(0, "Swamp", 5);
    t.put(0, "Undead Warchief");
    t.grave(1, "Kalonian Hydra");
    t.cast("Rise from the Grave", 0);
    let i = t.0.bf.iter().position(|m| m.card == t.c("Kalonian Hydra")).expect("it returns");
    assert!(t.0.bf[i].ctrl == 0 && t.0.bf[i].owner == 1);
    assert_eq!((t.0.bf[i].p, t.0.bf[i].t), (6, 5), "a Zombie, too: the Warchief's +2/+1");
    // a flying counter, but only once
    let mut t = B::new();
    t.put(0, "Luminous Broodmoth");
    let bear = t.put(0, "Runeclaw Bear");
    t.kill(bear);
    let back = t.0.bf.iter().find(|m| m.card == t.c("Runeclaw Bear")).expect("it returns").id;
    assert!(t.at(back).kw & FLYING != 0);
    t.kill(back);
    assert_eq!(t.n(0, "Runeclaw Bear"), 0);
}
#[test]
fn cards_with_two_faces() {
    let mut t = B::new();
    t.lands(0, "Plains", 1);
    let l = t.put(0, "Legion's Landing");
    let v = ["Runeclaw Bear"; 3].map(|n| t.put(0, n));
    t.hit(&v.map(|id| (id, 1)));
    assert_eq!(t.0.def(t.at(l).card).name, "Adanto, the First Fort");
    assert!(t.at(l).types & LAND != 0 && t.at(l).types & ENCHANTMENT == 0 && !t.0.view(t.0.idx(l).unwrap()).token);
    t.kill(l);
    assert_eq!(t.0.pl[0].gy.last(), Some(&t.c("Legion's Landing")));
    // exiled, and back as a planeswalker
    let mut t = B::new();
    t.lands(0, "Forest", 6);
    let n = t.put(0, "Nissa, Vastwood Seer");
    t.enters(0, "Forest");
    let i = t.0.bf.iter().position(|m| m.orig == Some(t.c("Nissa, Vastwood Seer"))).expect("transformed");
    assert!(!t.there(n) && t.0.bf[i].types & PLANESWALKER != 0 && t.0.bf[i].charge == 3);
    // the back of a modal card
    let mut t = B::new();
    t.lands(0, "Forest", 2);
    t.hand("Kolvori, God of Kinship");
    let a = Action::Cast(From::Hand(0), HALF);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    let i = t.0.bf.iter().position(|m| m.orig == Some(t.c("Kolvori, God of Kinship"))).expect("the Crest");
    assert_eq!(t.0.def(t.0.bf[i].card).name, "The Ringhart Crest");
    t.0.leave(i, How::Bounce);
    assert_eq!(t.0.pl[0].hand, [t.c("Kolvori, God of Kinship")]);
}
#[test]
fn halves_of_split_cards() {
    let mut t = B::new();
    t.lands(0, "Plains", 1);
    t.lands(0, "Island", 3);
    // one half at a time
    t.hand("Fire");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 1)) && t.0.legal(0, Action::Cast(From::Hand(0), 2)), "no red mana");
    t.lands(0, "Mountain", 3);
    assert!(t.0.legal(0, Action::Cast(From::Hand(0), 1)) && !t.0.legal(0, Action::Cast(From::Hand(0), 3)), "no fuse");
    assert_eq!(db().cards[t.c("Fire") as usize].mv, 4);
}
#[test]
fn foretold_cards_wait_a_turn() {
    let mut t = B::new();
    t.lands(0, "Island", 4);
    t.hand("Behold the Multiverse");
    let k = db().cards[t.c("Behold the Multiverse") as usize].r.act.iter().position(|a| a.zone == Zone::Hand).unwrap() as u8;
    let a = Action::HandAbility(0, k);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    let c = Action::Cast(From::Exile(0), 0);
    assert!(t.cards() == 0 && !t.0.legal(0, c), "not in the same turn");
    t.0.turn += 4;
    assert!(t.0.legal(0, c));
    t.0.act(0, c);
    assert_eq!((t.cards(), t.0.bf.iter().filter(|m| m.tapped).count()), (2, 4), "two more mana");
}
#[test]
fn abilities_and_words_that_others_have() {
    let mut t = B::new();
    t.lands(0, "Forest", 1);
    let bear = t.put(0, "Runeclaw Bear");
    t.0.aura_on("Presence of Gond", bear);
    let a = Action::Ability(bear, LENT, 0);
    assert!(t.0.legal(0, a) && t.0.actions(0, false).contains(&a));
    t.0.act(0, a);
    assert!(t.at(bear).tapped && t.tokens(0, "Elf") == 1 && !t.0.legal(0, a));
    let mut t = B::new();
    t.put(0, "Adriana, Captain of the Guard");
    let bear = t.put(0, "Runeclaw Bear");
    t.0.phase = Phase::Combat;
    let life = t.0.pl[1].life;
    t.0.bf.retain(|m| m.ctrl == 0);
    t.hit(&[(bear, 1)]);
    assert_eq!(t.0.pl[1].life, life - 3, "melee: +1/+1 for the opponent attacked");
}
#[test]
fn mana_spent_so_far_this_turn() {
    let mut t = B::new();
    let m = t.put(0, "Wandertale Mentor");
    t.lands(0, "Forest", 9);
    t.cast("Runeclaw Bear", 0);
    assert_eq!(t.at(m).counters, 0);
    t.cast("Kalonian Hydra", 0);
    assert_eq!(t.at(m).counters, 1, "the fourth mana");
    t.cast("Runeclaw Bear", 0);
    assert_eq!(t.at(m).counters, 1, "only once a turn");
}
#[test]
fn where_a_spell_is_cast_from() {
    let mut t = B::new();
    t.put(0, "Interdimensional Web Watch");
    t.hand("Legion's Landing");
    t.lands(0, "Swamp", 1);
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)), "that mana is for spells from exile");
    let card = t.c("Legion's Landing");
    t.0.pl[0].exile.push(Playable { card, until: 99, burn: 0, free: false, owner: 0, any: false, by: 0 });
    let c = Action::Cast(From::Exile(0), 0);
    assert!(t.0.legal(0, c));
    t.0.act(0, c);
    assert_eq!(t.n(0, "Legion's Landing"), 1);
}
#[test]
fn what_was_not_there_is_not_the_source() {
    // nothing to return: its own haste and exile aren't for the Clique itself
    let mut t = B::new();
    let c = t.enters(0, "Puppeteer Clique");
    assert!(t.at(c).kw & HASTE == 0);
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    assert!(t.there(c));
    t.grave(1, "Runeclaw Bear");
    t.enters(0, "Puppeteer Clique");
    let bear = t.0.bf.iter().find(|m| m.card == t.c("Runeclaw Bear")).expect("it returns").id;
    assert!(t.at(bear).ctrl == 0 && t.at(bear).kw & HASTE != 0);
    // "if an artifact is destroyed this way, its controller draws a card"
    let mut t = B::new();
    let h = t.put(0, "Acolyte Hybrid");
    let n = |t: &B| t.0.pl.iter().map(|q| q.hand.len()).sum::<usize>();
    let was = n(&t);
    t.hit(&[(h, 1)]);
    assert_eq!(n(&t), was);
    // a card can't be the target of an ability it was sacrificed for
    let mut t = B::new();
    t.lands(0, "Swamp", 1);
    let a = t.put(0, "Apprentice Necromancer");
    assert!(!t.0.legal(0, Action::Ability(a, 0, 0)));
    t.grave(0, "Runeclaw Bear");
    t.act(a, 0, 0);
    assert!(!t.there(a) && t.n(0, "Runeclaw Bear") == 1);
    t.0.phase = Phase::Main2;
    t.0.end_turn();
    assert_eq!(t.n(0, "Runeclaw Bear"), 0, "for this turn only");
}
#[test]
fn eminence_on_the_battlefield_is_one_trigger() {
    // (the entry has the trigger once for each zone)
    let mut g = Game::new(db(), &SET, &[3, 1, 1, 1], 7);
    (g.turn, g.active, g.pl[0].cmd_zone) = (5, 0, false);
    g.pl[0].hand.clear();
    let mut t = B(g);
    t.put(0, "Sidar Jabari of Zhalfir");
    let a = t.put(0, "White Knight");
    t.hit(&[(a, 1)]);
    assert_eq!((t.cards(), t.0.pl[0].gy.len()), (0, 1), "one card drawn and discarded, not two");
}
#[test]
fn a_land_that_can_attack_is_animated() {
    let mut t = B::new();
    for _ in 0..3 { let l = t.put(0, "Forest"); let i = t.0.idx(l).unwrap(); t.0.bf[i].tapped = true }
    let l = t.put(0, "Forest");
    for _ in 0..3 { let l = t.put(0, "Forest"); let i = t.0.idx(l).unwrap(); t.0.bf[i].tapped = true }
    t.put(0, "Obuun, Mul Daya Ancestor");
    t.0.phase = Phase::Combat;
    let v = t.0.view(0);
    t.0.emit(Ev::Combat, v, 0);
    t.0.settle();
    assert!(t.at(l).types & CREATURE != 0, "the untapped one");
}
#[test]
fn tokens_go_by_their_name() {
    assert_eq!(db().cards[db().index["Squirrel 1/1"] as usize].called(), "Squirrel");
    let mut t = B::new();
    let r = t.put(0, "Rufus Shinra");
    t.hit(&[(r, 1)]);
    let dog = |t: &B| t.0.bf.iter().filter(|m| m.ctrl == 0 && t.0.def(m.card).token).map(|m| m.id).collect::<Vec<_>>();
    let was = dog(&t);
    assert_eq!(was.len(), 1);
    let i = t.0.idx(r).unwrap();
    t.0.bf[i].tapped = false;
    t.hit(&[(r, 1)]);
    assert_eq!(dog(&t), was, "there is one already");
}
#[test]
fn a_die_makes_its_number_of_treasures_once() {
    let mut t = B::new();
    let d = t.put(0, "Ancient Copper Dragon");
    t.0.log = Some(vec![]);
    t.hit(&[(d, 1)]);
    let n: usize = t.0.log.as_ref().unwrap().iter().find_map(|l| l.trim().strip_prefix("rolls ")?.split(' ').next()?.parse().ok()).unwrap();
    assert_eq!(t.n(0, "Treasure"), n);
}
#[test]
fn nothing_in_a_graveyard_sacrifices_itself() {
    let mut t = B::new();
    t.lands(0, "Swamp", 2);
    t.grave(0, "Tymaret, the Murder King");
    let acts = db().cards[t.c("Tymaret, the Murder King") as usize].r.act.len() as u8;
    assert!((0..acts).all(|k| !t.0.legal(0, Action::GyAbility(0, k))), "no creature to sacrifice");
    let bear = t.put(0, "Runeclaw Bear");
    let k = (0..acts).find(|&k| t.0.legal(0, Action::GyAbility(0, k))).expect("with one it can");
    t.0.act(0, Action::GyAbility(0, k));
    assert!(!t.there(bear) && t.0.pl[0].hand == [t.c("Tymaret, the Murder King")]);
}
#[test]
fn what_returns_is_something_else_as_well() {
    let mut t = B::new();
    t.put(0, "Valkyrie's Call");
    let bear = t.put(0, "Runeclaw Bear");
    t.kill(bear);
    let back = t.0.bf.iter().find(|m| m.card == t.c("Runeclaw Bear")).expect("it returns").id;
    assert_eq!((t.pt(back), t.at(back).kw & FLYING != 0), ((3, 3), true));
    t.kill(back);
    assert_eq!(t.n(0, "Runeclaw Bear"), 0, "it was an Angel");
}
#[test]
fn an_equipment_that_is_a_creature_equips_nothing() {
    let mut t = B::new();
    t.lands(0, "Forest", 3);
    let (s, bear) = (t.put(0, "Ensouled Scimitar"), t.put(0, "Runeclaw Bear"));
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].attached = bear;
    t.0.refresh();
    assert_eq!(t.pt(bear), (3, 7));
    t.act(s, 0, 0);
    assert!(t.at(s).types & CREATURE != 0 && t.at(s).attached == 0 && t.pt(bear) == (2, 2));
}
/// The pilot casts what a converted entry says is worth casting, and on the right side.
#[test]
fn the_pilot_uses_converted_cards() {
    // (what a trial draws is chance)
    let plays = |n: &str, lands: &str, k: usize| (1..=5).filter(|&seed| {
        let mut t = B::new();
        t.0.rng = Rng(1000 * seed);
        t.lands(0, lands, k);
        t.put(0, "Runeclaw Bear");
        t.hand(n);
        (t.0.active, t.0.phase) = (0, Phase::Main1);
        t.0.main_phase();
        t.0.phase = Phase::Main2;
        t.0.main_phase();
        t.0.bf.iter().any(|m| m.card == t.c(n)) || t.0.pl[0].gy.contains(&t.c(n))
    }).count();
    let mut t = B::new();
    t.put(0, "Runeclaw Bear");
    t.put(1, "Runeclaw Bear");
    let q = db().cards[t.c("Patriarch's Desire") as usize].r.equip.as_ref().unwrap();
    assert_eq!(t.0.pick_aura_target(0, q, 0).map(|i| t.0.bf[i].ctrl), Some(1), "a bad Aura for somebody else's creature");
    for (n, l, k) in [("Squirrel Nest", "Forest", 3), ("Presence of Gond", "Forest", 3), ("Zendikar's Roil", "Forest", 5), ("Explore", "Forest", 2), ("Hardened Scales", "Forest", 1)] { let n_ = plays(n, l, k); assert!(n_ > 2, "{n} is cast: {n_} of 5") }
}
#[test]
fn a_condition_of_one_part_leaves_the_others_alone() {
    // (delirium: two counters on it; it deals damage equal to its power)
    let mut t = B::new();
    t.lands(0, "Mountain", 1);
    t.lands(0, "Forest", 1);
    let (mine, theirs) = (t.put(0, "Runeclaw Bear"), t.put(1, "Runeclaw Bear"));
    t.cast("Beastie Beatdown", 0);
    assert!(!t.there(theirs) && t.pt(mine) == (2, 2), "without delirium the damage only");
    // (-1/-1, with threshold it is destroyed instead)
    for (cards, gone) in [(0, false), (7, true)] {
        let mut t = B::new();
        t.lands(0, "Swamp", 2);
        for _ in 0..cards { t.grave(0, "Forest") }
        let big = t.put(1, "Shivan Dragon");
        t.cast("Toxic Stench", 0);
        assert_eq!(!t.there(big), gone, "{cards} cards in the graveyard");
        if !gone { assert_eq!(t.pt(big), (4, 4)) }
    }
}
#[test]
fn equip_legendary_creature_and_no_other() {
    let mut t = B::new();
    t.lands(0, "Mountain", 2);
    let (sword, bear, head) = (t.put(0, "Excalibur, Sword of Eden"), t.put(0, "Runeclaw Bear"), t.put(0, "Lathliss, Dragon Queen"));
    assert!(!t.0.legal(0, Action::Equip(sword, bear)) && t.0.legal(0, Action::Equip(sword, head)));
    t.0.act(0, Action::Equip(sword, head));
    assert_eq!((t.pt(head), t.at(sword).attached), ((16, 6), head));
    assert!(!t.pays("{1}"), "for two mana");
}
/// Whole games with all these cards: no crash, no card lost.
#[test]
fn games_with_the_blocks() {
    for seed in 0..12 {
        let mut g = Game::new(db(), &SET, &[0, 0, 0, 0], seed);
        g.mulligans();
        g.play();
        assert!(g.over || g.turn >= 200, "seed {seed}");
    }
}
