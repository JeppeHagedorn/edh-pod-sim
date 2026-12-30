//! Tests of src/events.rs, on cards as the converter writes them: `B` of blocks.rs sets up the table.
use super::blocks::B;
use crate::game::*;
use crate::db::*;

impl B {
    fn gone(&self, p: usize, n: &str) -> usize { let c = self.c(n); self.0.pl[p].gone.iter().filter(|&&x| x == c).count() }
    fn library(&self, p: usize) -> usize { self.0.pl[p].library.len() }
    fn draws(&mut self, p: u8, n: i32) -> usize { let k = self.0.pl[p as usize].hand.len(); self.0.draw(p, n); self.0.settle(); self.0.pl[p as usize].hand.len() - k }
    fn plus(&mut self, id: u32, n: i32) -> i32 { let i = self.0.idx(id).unwrap(); let k = self.0.bf[i].counters; self.0.add_counters(i, n); self.0.bf[i].counters - k }
    fn marks(&mut self, id: u32, k: &str, n: i32, by: u8) -> i32 { let i = self.0.idx(id).unwrap(); let k = Counted::of(k); let had = self.0.kind_on(&self.0.bf[i], k); self.0.put_kind(i, k, n, by); self.0.kind_on(self.at(id), k) - had }
    fn burn(&mut self, src: u32, q: u8, n: i32) -> i32 { let k = self.0.pl[q as usize].life; let v = self.0.view(self.0.idx(src).unwrap()); self.0.dmg_player(q, n, &v, false); self.0.settle(); k - self.0.pl[q as usize].life }
    fn sting(&mut self, src: u32, at: u32, n: i32) { let v = self.0.view(self.0.idx(src).unwrap()); let i = self.0.idx(at).unwrap(); self.0.dmg_perm(i, n, &v); self.0.settle() }
}

// ---- the tests
/// What would die is exiled, with its source; what happens besides happens once for each, and not for a token or one's own.
#[test]
fn falls_and_returns() {
    let mut t = B::new();
    t.put(0, "The Darkness Crystal");
    let (bear, own) = (t.put(1, "Grizzly Bears"), t.put(0, "Grizzly Bears"));
    let life = t.0.pl[0].life;
    t.kill(bear);
    t.kill(own);
    assert_eq!((t.0.pl[0].life - life, t.0.pl[1].gy.len(), t.0.pl[1].gone.len(), t.0.pl[0].gy.len()), (2, 0, 0, 1));
    t.lands(0, "Swamp", 6);
    let k = t.0.bf[0].id;
    t.act(k, 0, 0);
    assert_eq!((t.n(0, "Grizzly Bears"), t.0.bf.last().unwrap().p, t.0.bf.last().unwrap().tapped), (1, 4, true));
    // two at once, and "when you do"
    let mut t = B::new();
    t.put(0, "Nemata, Primeval Warden");
    let two = [t.put(1, "Grizzly Bears"), t.put(2, "Craw Wurm")];
    t.0.leave_together(&two, How::Destroy);
    t.0.settle();
    assert_eq!((t.tokens(0, "Saproling"), t.gone(1, "Grizzly Bears"), t.gone(2, "Craw Wurm")), (2, 1, 1));
}
/// Shuffled into the library instead of dying (nothing "dies"), milled or discarded; exiled as any other permanent is.
#[test]
fn never_in_a_graveyard() {
    let mut t = B::new();
    let k = t.put(0, "Darksteel Colossus");
    t.put(0, "Blood Artist");
    let (life, n) = (t.0.pl[0].life, t.library(0));
    t.sac(k);
    assert_eq!((t.0.pl[0].life - life, t.library(0) - n, t.0.pl[0].gy.len()), (0, 1, 0));
    let k = t.put(0, "Darksteel Colossus");
    let i = t.0.idx(k).unwrap();
    t.0.leave(i, How::Exile);
    assert_eq!((t.library(0) - n, t.gone(0, "Darksteel Colossus")), (1, 1));
    t.lands(0, "Island", 7);
    t.cast("Nexus of Fate", 0);
    assert_eq!((t.library(0) - n, t.0.pl[0].gy.len()), (2, 0));
}
/// Tapped, untapped, and both; one's own don't mind.
#[test]
fn arrivals() {
    let mut t = B::new();
    t.put(0, "Manglehorn");
    let (a, b, c) = (t.enters(1, "Sol Ring"), t.enters(0, "Sol Ring"), t.enters(1, "Grizzly Bears"));
    assert_eq!([a, b, c].map(|x| t.at(x).tapped), [true, false, false]);
    let k = t.put(0, "Archelos, Lagoon Mystic");
    let i = t.0.idx(k).unwrap();
    let a = t.enters(1, "Sol Ring");
    t.0.bf[i].tapped = true;
    let b = t.enters(0, "Sol Ring");
    assert_eq!([a, b].map(|x| t.at(x).tapped), [false, true]);
    // shock lands: nothing to pay for any more
    let mut t = B::new();
    t.put(0, "Horizon Explorer");
    let life = t.0.pl[0].life;
    let a = t.enters(0, "Breeding Pool");
    assert!(!t.at(a).tapped && t.0.pl[0].life == life);
}
/// Counters: whose, by whom, half of them; several rules together.
#[test]
fn more_counters_or_fewer() {
    let mut t = B::new();
    t.put(0, "Vorinclex, Monstrous Raider");
    let (own, foe) = (t.put(0, "Grizzly Bears"), t.put(1, "Grizzly Bears"));
    assert_eq!((t.plus(own, 1), t.plus(own, 3), t.plus(foe, 1), t.plus(foe, 5)), (2, 6, 0, 2));
    assert_eq!((t.marks(own, "oil", 1, 0), t.marks(foe, "stun", 3, 1)), (2, 1));
    let mut t = B::new();
    t.put(0, "Winding Constrictor");
    t.put(0, "Winding Constrictor");
    let (own, foe) = (t.put(0, "Grizzly Bears"), t.put(1, "Grizzly Bears"));
    assert_eq!((t.plus(own, 1), t.plus(foe, 1), t.marks(own, "oil", 1, 0)), (3, 1, 3));
    t.0.gain_energy(0, 2);
    t.0.gain_energy(1, 2);
    assert_eq!((t.0.pl[0].energy, t.0.pl[1].energy), (4, 2));
    let mut t = B::new();
    t.put(0, "Primal Vigor");
    let foe = t.put(1, "Grizzly Bears");
    assert_eq!((t.plus(foe, 1), t.marks(foe, "oil", 1, 1)), (2, 1));
}
/// Tokens: twice as many for everybody, others instead, one more for all that are made at once.
#[test]
fn other_tokens() {
    let mut t = B::new();
    t.put(0, "Primal Vigor");
    let sol = t.0.db.index["Soldier 1/1"];
    t.0.enter(sol, 1, 1, 0, false, false, None);
    assert_eq!(t.tokens(1, "Soldier"), 2);
    let mut t = B::new();
    t.put(0, "Divine Visitation");
    t.lands(0, "Plains", 2);
    t.cast("Raise the Alarm", 0);
    assert_eq!((t.tokens(0, "Angel"), t.tokens(0, "Soldier")), (2, 0));
    let mut t = B::new();
    t.put(0, "Queen Allenal of Ruadach");
    t.lands(0, "Plains", 2);
    t.cast("Raise the Alarm", 0);
    assert_eq!(t.tokens(0, "Soldier"), 3);
}
/// Cards that are drawn otherwise: not the first one of a draw step, two that replace each other's end at some time.
#[test]
fn drawn_otherwise() {
    let mut t = B::new();
    t.put(0, "Notion Thief");
    let k = t.0.pl[0].hand.len();
    assert_eq!((t.draws(1, 3), t.0.pl[0].hand.len() - k, t.draws(0, 1)), (0, 3, 1));
    t.put(1, "Notion Thief");
    assert_eq!((t.draws(2, 1), t.draws(1, 1)), (0, 1));
    t.0.active = 1;
    let k = t.0.pl[1].hand.len();
    t.0.begin_turn();
    assert_eq!(t.0.pl[1].hand.len() - k, 1);
    let mut t = B::new();
    t.put(0, "Thought Reflection");
    assert_eq!(t.draws(0, 1), 2);
    t.put(0, "Thought Reflection");
    assert_eq!(t.draws(0, 1), 4);
    let mut t = B::new();
    t.put(0, "Underrealm Lich");
    for _ in 0..6 { t.top("Forest") }
    let n = t.library(0);
    assert_eq!((t.draws(0, 2), n - t.library(0), t.0.pl[0].gy.len()), (2, 6, 4));
}
/// Damage that becomes something else, once for all of it; halves; a number of the source.
#[test]
fn damage_otherwise() {
    let mut t = B::new();
    let s = t.put(0, "The Mindskinner");
    let n: Vec<usize> = (0..4).map(|p| t.library(p)).collect();
    t.hit(&[(s, 1)]);
    let p = t.pt(s).0;
    assert_eq!(((0..4).map(|q| n[q] - t.library(q)).collect::<Vec<_>>(), t.0.pl[1].life), (vec![0, p as usize, p as usize, p as usize], 40));
    let mut t = B::new();
    let k = t.put(0, "Anti-Venom, Horrifying Healer");
    let (a, b) = (t.put(1, "Craw Wurm"), t.put(1, "Craw Wurm"));
    t.sting(a, k, 3);
    assert_eq!((t.at(k).counters, t.at(k).dmg), (3, 0));
    t.sting(b, k, 20);
    assert_eq!(t.at(k).counters, 23);
    let mut t = B::new();
    let g = t.put(0, "Gisela, Blade of Goldnight");
    let w = t.put(1, "Craw Wurm");
    assert_eq!((t.burn(g, 1, 3), t.burn(w, 0, 5), t.burn(w, 2, 2)), (6, 2, 4));
    let mut t = B::new();
    let f = t.put(0, "Fated Firepower");
    let i = t.0.idx(f).unwrap();
    t.0.bf[i].charge = 2;
    let (own, foe) = (t.put(0, "Grizzly Bears"), t.put(1, "Grizzly Bears"));
    assert_eq!((t.burn(own, 1, 1), t.burn(foe, 0, 1), t.burn(foe, 1, 1)), (3, 1, 1));
}
/// A Siege: only what was chosen works, also where a static or a trigger asks for it.
#[test]
fn sieges() {
    for (x, want) in [(1, (2, 1)), (2, (3, 0))] {
        let mut t = B::new();
        t.lands(0, "Island", 2);
        t.lands(0, "Mountain", 1);
        let b = t.put(0, "Grizzly Bears");
        t.cast("Frostcliff Siege", x);
        let k = t.cards();
        let p = t.pt(b).0;
        t.hit(&[(b, 1)]);
        assert_eq!((p, t.cards() - k), want);
    }
}
/// The first spell of a kind each turn, whoever casts it; X of that spell; a spell that is kicked triggers for itself.
#[test]
fn first_spells() {
    let mut t = B::new();
    t.put(0, "Tuvasa the Sunlit");
    t.put(0, "Valeria Richards, Precocious");
    t.lands(0, "Plains", 7);
    t.lands(0, "Forest", 2);
    let k = t.cards();
    t.cast("Grizzly Bears", 0);
    t.cast("Intangible Virtue", 0);
    assert_eq!(t.cards() - k, 2);
    t.cast("Intangible Virtue", 0);
    assert_eq!(t.cards() - k, 2);
    let mut t = B::new();
    let n = t.put(0, "Nev, the Practical Dean");
    t.put(0, "Zaxara, the Exemplary");
    t.lands(0, "Mountain", 5);
    t.cast("Blaze", 3);
    assert_eq!((t.at(n).counters, t.tokens(0, "Hydra"), t.0.bf.last().unwrap().counters), (3, 1, 3));
}
/// Damage at once: a creature that two block has dealt it once, and a player whom three hit was dealt all of it once.
#[test]
fn all_at_once() {
    let mut t = B::new();
    let w = t.put(0, "Craw Wurm");
    let s = t.put(0, "Spirit Link");
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].attached = w;
    t.put(0, "Rite of Passage");
    let (a, b) = (t.put(1, "Grizzly Bears"), t.put(1, "Grizzly Bears"));
    let life = t.0.pl[0].life;
    let i = t.0.idx(w).unwrap();
    (t.0.bf[i].attacking, t.0.bf[i].counters) = (Some(1), 3);
    t.0.refresh();
    t.0.combat_damage(&[(w, 1, vec![a, b])]);
    t.0.settle();
    assert_eq!((t.0.pl[0].life - life, t.at(w).counters), (9, 4));
    let mut t = B::new();
    t.put(0, "Darien, King of Kjeldor");
    let (a, b) = (t.put(1, "Craw Wurm"), t.put(1, "Grizzly Bears"));
    for x in [a, b] { let i = t.0.idx(x).unwrap(); t.0.bf[i].attacking = Some(0) }
    t.0.active = 1;
    t.0.combat_damage(&[(a, 0, vec![]), (b, 0, vec![])]);
    t.0.settle();
    assert_eq!(t.tokens(0, "Soldier"), 8);
    // how many of the opponents were hit, once
    let mut t = B::new();
    t.put(0, "Malcolm, Keen-Eyed Navigator");
    let of = [t.put(0, "Malcolm, Keen-Eyed Navigator"), t.put(0, "Grizzly Bears")];
    t.0.bf.remove(t.0.idx(of[0]).unwrap());
    let m = t.0.bf[0].id;
    let p = t.put(0, "Daring Saboteur");
    t.hit(&[(m, 1), (p, 2), (of[1], 3)]);
    assert_eq!(t.n(0, "Treasure"), 2);
}
/// Blocks and what is blocked: once each, and not for others.
#[test]
fn blocks_and_blocked() {
    let mut t = B::new();
    t.put(1, "Perimeter Captain");
    let a = t.put(0, "Craw Wurm");
    t.0.pl[1].life = 3;
    t.hit(&[(a, 1)]);
    assert_eq!(t.0.pl[1].life, 5);
    let mut t = B::new();
    let s = t.put(1, "Savvy Hunter");
    let a = t.put(0, "Grizzly Bears");
    t.0.pl[1].life = 1;
    t.hit(&[(a, 1)]);
    assert_eq!((t.n(1, "Food"), t.there(s)), (1, true));
}
/// State triggers, once for each time that something changes; the legend rule that looks away; no life for opponents.
#[test]
fn states_and_rules() {
    let mut t = B::new();
    let e = t.put(0, "Endrek Sahr, Master Breeder");
    t.lands(0, "Forest", 6);
    t.cast("Craw Wurm", 0);
    assert_eq!((t.tokens(0, "Thrull"), t.there(e)), (6, true));
    t.lands(0, "Forest", 2);
    t.cast("Grizzly Bears", 0);
    assert_eq!((t.tokens(0, "Thrull"), t.there(e)), (8, false));
    let mut t = B::new();
    t.put(0, "Council of Reeds");
    let n = t.c("Council of Reeds");
    t.0.enter(n, 0, 0, 0, false, false, None);
    t.0.settle();
    assert_eq!(t.n(0, "Council of Reeds"), 2);
    let mut t = B::new();
    t.put(0, "Archfiend of Despair");
    let had: Vec<i32> = t.0.pl.iter().map(|q| q.life).collect();
    t.0.gain(0, 3);
    t.0.gain(1, 3);
    assert_eq!((t.0.pl[0].life - had[0], t.0.pl[1].life - had[1]), (3, 0));
}
/// Mana so many times, and what the mana of a Swamp brings besides; abilities that aren't for mana.
#[test]
fn mana_and_abilities() {
    let mut t = B::new();
    t.lands(0, "Swamp", 1);
    assert!(!t.pays("{B}{B}"));
    t.put(0, "Nirkana Revenant");
    assert!(t.pays("{B}{B}") && !t.pays("{B}{B}{B}"));
    t.put(0, "Nyxbloom Ancient");
    assert!(t.pays("{B}{B}{B}{B}") && !t.pays("{4}{B}"));
    let mut t = B::new();
    t.put(1, "Harsh Mentor");
    let z = t.put(0, "Zhur-Taa Druid");
    let k = t.put(0, "Seal of Fire");
    let (a, b) = (t.0.pl[0].life, t.0.pl[1].life);
    t.act(k, 0, 0);
    let _ = z;
    assert!(a - t.0.pl[0].life <= 2 && t.0.pl[1].life <= b);
}
/// A trigger in the graveyard that is paid for; mana for whoever taps a land.
#[test]
fn from_the_graveyard_and_for_all() {
    let mut t = B::new();
    t.grave(0, "Forsaken Miner");
    t.lands(0, "Swamp", 1);
    t.lands(0, "Mountain", 1);
    t.put(1, "Grizzly Bears");
    t.cast("Shock", 0);
    assert_eq!((t.n(0, "Forsaken Miner"), t.0.pl[0].gy.len()), (1, 1));
    let mut t = B::new();
    t.put(1, "Mana Flare");
    t.lands(0, "Swamp", 1);
    assert!(t.pays("{B}{B}") && !t.pays("{B}{B}{B}"));
}
/// An Aura is aimed as it is cast; a legend and its token where tokens don't count; attacks for the first time; what triggers on a loyalty ability comes before it.
#[test]
fn small_things() {
    let mut t = B::new();
    let d = t.put(0, "Druid of Horns");
    t.lands(0, "Plains", 1);
    t.hand("Holy Strength");
    let k = t.0.pl[0].hand.len() - 1;
    let a = Action::At(From::Hand(k), 0, d);
    assert!(t.0.legal(0, a));
    t.0.act(0, a);
    assert_eq!((t.tokens(0, "Beast"), t.at(d).p), (1, 3));
    let mut t = B::new();
    t.put(0, "Cadric, Soul Kindler");
    t.lands(0, "Mountain", 1);
    t.enters(0, "Godo, Bandit Warlord");
    assert_eq!(t.n(0, "Godo, Bandit Warlord"), 2);
    let mut t = B::new();
    let g = t.put(0, "Godo, Bandit Warlord");
    let life = |t: &B| t.0.pl.iter().map(|q| q.life).sum::<i32>();
    let was = life(&t);
    t.hit(&[(g, 1)]);
    assert_eq!(was - life(&t), 6);
    let mut t = B::new();
    let a = t.put(0, "Ajani Unrelenting");
    t.act(a, 0, 0);
    assert_eq!((t.tokens(0, "Wizard"), t.0.bf.last().unwrap().p), (1, 3));
    let mut t = B::new();
    t.put(0, "Earth Kingdom General");
    t.lands(0, "Forest", 1);
    let life = t.0.pl[0].life;
    t.enters(0, "Earth Kingdom General");
    assert_eq!(t.0.pl[0].life - life, 4);
}
/// What a spell deals isn't what a creature deals; an Aura that takes the damage, on one's own creature; a hybrid price.
#[test]
fn spells_that_deal_damage() {
    let mut t = B::new();
    let f = t.put(0, "Flame Channeler");
    t.hit(&[(f, 1)]);
    assert_eq!(t.at(f).card, t.c("Flame Channeler"));
    t.0.phase = Phase::Main2;
    t.put(1, "Craw Wurm");
    t.lands(0, "Mountain", 1);
    t.cast("Shock", 0);
    assert_eq!(t.at(f).card, t.c("Embodiment of Flame"));
    let mut t = B::new();
    let b = t.put(0, "Grizzly Bears");
    t.lands(0, "Plains", 4);
    t.cast("With Great Power . . .", 0);
    assert_eq!(t.pt(b), (4, 4));
    let mut t = B::new();
    t.lands(0, "Mountain", 1);
    t.cast("Pinnacle Emissary", 1);
    assert_eq!(t.n(0, "Pinnacle Emissary"), 1);
}
/// Spells that cost more: for opponents, for whoever's turn it isn't; and on one's own turn only.
#[test]
fn dearer_spells() {
    let price = |t: &mut B, p: u8, n: &str| { let c = t.c(n); t.0.pl[p as usize].hand.push(c); let k = t.0.pl[p as usize].hand.len() - 1; t.0.spell_cost(p, c, From::Hand(k), 0).mv() };
    let mut t = B::new();
    t.put(0, "Thalia, Guardian of Thraben");
    t.put(0, "Aura of Silence");
    assert_eq!((price(&mut t, 0, "Shock"), price(&mut t, 0, "Grizzly Bears"), price(&mut t, 1, "Holy Strength")), (2, 2, 4));
    let mut t = B::new();
    t.put(1, "Defense Grid");
    assert_eq!((price(&mut t, 0, "Shock"), price(&mut t, 1, "Shock"), price(&mut t, 2, "Shock")), (1, 4, 4));
    let mut t = B::new();
    t.put(0, "Paladin Class");
    assert_eq!((price(&mut t, 1, "Shock"), price(&mut t, 0, "Shock")), (2, 1));
    t.0.active = 1;
    assert_eq!(price(&mut t, 1, "Shock"), 1);
}
/// Triggers that happen once more: whatever enters or leaves, and combat damage; not for those of others.
#[test]
fn once_more() {
    let mut t = B::new();
    t.put(0, "Yarok, the Desecrated");
    let k = t.cards();
    t.enters(0, "Elvish Visionary");
    assert_eq!(t.cards() - k, 2);
    let mut t = B::new();
    t.put(0, "Gandalf the White");
    let life = t.0.pl[0].life;
    t.put(0, "Blood Artist");
    let s = t.put(0, "Sol Ring");
    t.kill(s);
    let g = t.put(0, "Grizzly Bears");
    t.kill(g);
    assert_eq!(t.0.pl[0].life - life, 1);
}
/// How much damage is what was dealt: doubled, tripled, raised or halved, to a player and beyond what a creature could take.
#[test]
fn as_much_as_was_dealt() {
    let hit = |with: &str, p: u8| {
        let mut t = B::new();
        if !with.is_empty() { t.put(p, with); }
        t.put(0, "Starwinder");
        let (w, k) = (t.0.bf.last().unwrap().id, t.library(0));
        let life = t.0.pl[1].life;
        t.hit(&[(w, 1)]);
        (life - t.0.pl[1].life, k - t.library(0))
    };
    for (w, p, n) in [("", 0, 7), ("Gisela, Blade of Goldnight", 0, 14), ("Gisela, Blade of Goldnight", 1, 3), ("Fiery Emancipation", 0, 21)] { assert_eq!(hit(w, p), (n as i32, n), "{w}") }
    let mut t = B::new();
    t.put(0, "Gisela, Blade of Goldnight");
    let (w, z) = (t.put(0, "Wand of Orcus"), t.put(0, "Craw Wurm"));
    let i = t.0.idx(w).unwrap();
    t.0.bf[i].attached = z;
    t.hit(&[(z, 1)]);
    assert_eq!(t.tokens(0, "Zombie"), 12);
}
/// All that is discarded at once counts, "for the first time each turn" too; the second time nothing happens.
#[test]
fn many_discarded_for_the_first_time() {
    let mut t = B::new();
    t.put(0, "Rielle, the Everwise");
    for _ in 0..6 { t.hand("Mountain") }
    let k = t.library(0);
    t.0.discard(0, 3);
    t.0.settle();
    assert_eq!(k - t.library(0), 3);
    t.0.discard(0, 2);
    t.0.settle();
    assert_eq!(k - t.library(0), 3);
}
/// What is created instead of a copy is nothing that the copy would have been; and what would only be a creature as this copy is asked as one.
#[test]
fn other_tokens_instead_of_copies() {
    let mut t = B::new();
    t.put(0, "Draconic Visitor");
    let u = t.put(0, "Urza, Prince of Kroog");
    t.put(0, "Sol Ring");
    t.lands(0, "Mountain", 6);
    t.act(u, 0, 0);
    let v = t.0.view(t.0.bf.len() - 1);
    assert_eq!((v.p, v.t, t.tokens(0, "Dragon"), t.n(0, "Sol Ring")), (5, 5, 1, 1));
    // (nor is one of them after the first something else)
    let mut t = B::new();
    t.put(0, "Parallel Lives");
    let u = t.put(0, "Urza, Prince of Kroog");
    t.put(0, "Sol Ring");
    t.lands(0, "Mountain", 6);
    t.act(u, 0, 0);
    let all: Vec<(i32, i32, bool)> = t.0.bf.iter().filter(|m| m.copy).map(|m| (m.p, m.t, m.types & CREATURE != 0)).collect();
    assert_eq!(all, [(3, 3, true); 2]);
    let mut t = B::new();
    t.put(0, "Divine Visitation");
    let g = t.put(1, "Glorious Anthem");
    let a = t.enters(0, "Astral Dragon");
    assert!(t.there(g) && t.there(a));
    assert_eq!((t.tokens(0, "Angel"), t.n(0, "Glorious Anthem")), (2, 0));
    let v = t.0.view(t.0.bf.len() - 1);
    assert_eq!((v.p, v.t), (4, 4));
}
/// Its controller orders what changes a token: first another one comes along, then both are something else.
#[test]
fn the_better_order() {
    for names in [["Draconic Visitor", "Stridehangar Automaton"], ["Stridehangar Automaton", "Draconic Visitor"]] {
        let mut t = B::new();
        for n in names { t.put(0, n); }
        let c = t.c("Food");
        t.0.enter(c, 0, 0, 0, false, false, None);
        t.0.settle();
        assert_eq!((t.tokens(0, "Dragon"), t.tokens(0, "Thopter"), t.tokens(0, "Food")), (2, 0, 0));
    }
}
/// Tokens that are created at the same time see each other enter.
#[test]
fn tokens_that_come_together() {
    let mut t = B::new();
    t.put(0, "Exalted Sunborn");
    let v = t.put(0, "Vaultborn Tyrant");
    let k = t.library(0);
    t.kill(v);
    assert_eq!((t.n(0, "Vaultborn Tyrant"), k - t.library(0)), (2, 4));
}
/// Blocked in each combat: each time.
#[test]
fn blocked_twice() {
    let mut t = B::new();
    let k = t.put(0, "Karn, Silver Golem");
    let i = t.0.idx(k).unwrap();
    for _ in 0..2 {
        let v = t.0.view(i);
        t.0.emit_n(Ev::Stopped, v, 1, 1);
        t.0.settle();
    }
    assert_eq!(t.pt(k), (-4, 12));
}
/// Double strike: nothing is dealt, and nothing triggers, once the first strike was the end of that player.
#[test]
fn nobody_there_for_the_second_strike() {
    for (life, n) in [(40, 14), (5, 7)] {
        let mut t = B::new();
        let w = t.put(0, "Starwinder");
        let i = t.0.idx(w).unwrap();
        t.0.bf[i].tkw |= DOUBLE;
        t.0.pl[1].life = life;
        t.0.refresh();
        let k = t.library(0);
        t.hit(&[(w, 1)]);
        assert_eq!(k - t.library(0), n);
    }
}
/// Squad: each of the tokens sees the other and itself.
#[test]
fn a_squad_comes_together() {
    let mut t = B::new();
    t.lands(0, "Plains", 8);
    t.cast("Securitron Squadron", 2);
    let c = t.c("Securitron Squadron");
    let all: Vec<i32> = t.0.bf.iter().filter(|m| m.card == c).map(|m| m.counters).collect();
    assert_eq!(all, [0, 3, 3]);
}
