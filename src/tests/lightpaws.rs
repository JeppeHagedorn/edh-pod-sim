//! Cards of Light-Paws: Auras, protection, umbra armor, the restrictions for everybody.
use super::*;

const PAWS: &str = "Light-Paws, Emperor's Voice";
const DRAGON: &str = "Leyline Tyrant"; // red 4/4 flying
fn new() -> T { T::of("lightpaws") }
trait Paws {
    fn m(&self, id: u32) -> &Perm;
    fn lib(&mut self, p: u8, names: &[&str]);
    fn wear(&mut self, p: u8, name: &str, on: u32) -> u32;
    fn act(&mut self, id: u32, k: usize) -> bool;
    fn cast_as(&mut self, p: u8, name: &str) -> bool;
    fn on(&self, id: u32) -> Vec<&str>;
}
impl Paws for T {
    fn m(&self, id: u32) -> &Perm { &self.0.bf[self.0.idx(id).unwrap()] }
    /// the library, top card first
    fn lib(&mut self, p: u8, names: &[&str]) { self.0.pl[p as usize].library = names.iter().rev().map(|n| self.c(n)).collect() }
    /// an Aura already attached
    fn wear(&mut self, p: u8, name: &str, on: u32) -> u32 {
        let c = self.c(name);
        self.0.attach_next(on);
        let id = self.0.enter(c, p, p, 0, false, false, None);
        self.0.drop_triggers();
        self.0.refresh();
        assert_eq!(self.m(id).attached, on, "{name}");
        id
    }
    fn act(&mut self, id: u32, k: usize) -> bool {
        let p = self.m(id).ctrl;
        let a = Action::Ability(id, k as u8, 0);
        self.0.legal(p, a) && { self.0.act(p, a); true }
    }
    fn cast_as(&mut self, p: u8, name: &str) -> bool {
        self.hand(p, name);
        let a = Action::Cast(From::Hand(self.0.pl[p as usize].hand.len() - 1), 0);
        if self.0.legal(p, a) { self.0.act(p, a); return true }
        self.0.pl[p as usize].hand.pop();
        false
    }
    fn on(&self, id: u32) -> Vec<&str> { self.0.bf.iter().filter(|m| m.attached == id).map(|m| db().cards[m.card as usize].name.as_str()).collect() }
}

// ---- the commander
#[test]
fn light_paws_fetches_an_aura_with_another_name_that_costs_no_more() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.put(0, "Snow-Covered Plains", 4);
    t.wear(0, "Hyena Umbra", l);
    t.lib(0, &["Snow-Covered Plains", "All That Glitters", "Hyena Umbra", "Ethereal Armor", "On Thin Ice"]);
    t.hand(0, "Shardmage's Rescue");
    t.cast(0);
    // Glitters costs too much, the Umbra is there already, On Thin Ice can't go on a creature
    let mut on = t.on(l);
    on.sort();
    assert_eq!(on, ["Ethereal Armor", "Hyena Umbra", "Shardmage's Rescue"]);
    assert_eq!(t.pt(l), (2 + 1 + 1 + 3, 2 + 1 + 1 + 3));
}
#[test]
fn light_paws_only_answers_to_cast_auras() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.lib(0, &["Ethereal Armor", "Hyena Umbra", "Snow-Covered Plains"]);
    let c = t.c("Shardmage's Rescue");
    t.0.enter(c, 0, 0, 0, false, false, None);
    t.0.settle();
    assert_eq!(t.on(l), ["Shardmage's Rescue"]);
}
#[test]
fn an_aura_on_a_land_also_starts_the_search() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.put(0, "Snow-Covered Plains", 1);
    let d = t.put(1, DRAGON, 1);
    t.lib(0, &["Ethereal Armor", "Snow-Covered Plains"]);
    t.hand(0, "On Thin Ice");
    t.cast(0);
    assert_eq!(t.on(l), ["Ethereal Armor"]);
    assert!(t.0.idx(d).is_none());
    // the Aura leaves: the dragon comes back
    let i = t.0.bf.iter().position(|m| m.card == t.c("On Thin Ice")).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert_eq!(t.n(1, DRAGON), 1);
}
#[test]
fn light_paws_kills_with_commander_damage() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    for a in ["Battle Mastery", "Spirit Mantle", "Daybreak Coronet", "Ethereal Armor"] { t.wear(0, a, l); }
    t.put(1, DRAGON, 2);
    // 2 + 1 + 3 + 4 = 10, twice; two dragons can't block it
    t.hit(&[(l, 1)]);
    assert_eq!((t.life(1), t.0.pl[1].cmd_dmg[0], t.life(0)), (20, 20, 60));
    assert!(t.0.pl[1].alive);
    t.0.pl[1].cmd_dmg[0] = 1;
    t.0.end_turn();
    t.0.active = 0;
    let i = t.0.idx(l).unwrap();
    t.0.bf[i].tapped = false;
    t.hit(&[(l, 1)]);
    assert!(!t.0.pl[1].alive);
}

// ---- Auras
#[test]
fn coronet_needs_another_aura() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.put(0, "Snow-Covered Plains", 3);
    t.lib(0, &["Snow-Covered Plains"]);
    assert!(!t.cast_as(0, "Daybreak Coronet"));
    let u = t.wear(0, "Hyena Umbra", l);
    assert!(t.cast_as(0, "Daybreak Coronet"));
    assert_eq!(t.pt(l), (6, 6));
    // without the other one it falls off
    let i = t.0.idx(u).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert_eq!((t.n(0, "Daybreak Coronet"), t.pt(l)), (0, (2, 2)));
}
#[test]
fn umbra_armor_takes_the_place_of_the_creature() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.wear(0, "Hyena Umbra", l);
    let v = t.0.view(t.0.idx(t.0.bf[0].id).unwrap());
    let i = t.0.idx(l).unwrap();
    t.0.dmg_perm(i, 50, &v);
    t.0.settle();
    assert_eq!((t.n(0, PAWS), t.n(0, "Hyena Umbra"), t.m(l).dmg, t.pt(l)), (1, 0, 0, (2, 2)));
    // a sweeper
    t.wear(0, "Hyena Umbra", l);
    t.0.active = 1;
    let d = t.put(2, DRAGON, 1);
    t.put(1, "Plains", 4);
    assert!(t.cast_as(1, "Day of Judgment"));
    assert_eq!((t.n(0, PAWS), t.n(0, "Hyena Umbra"), t.0.idx(d)), (1, 0, None));
}
#[test]
fn protection_from_a_colour() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.wear(0, "Mask of Law and Grace", l);
    let d = t.put(1, DRAGON, 1);
    let i = t.0.idx(l).unwrap();
    let (a, b) = (t.0.bf[i].clone(), t.m(d).clone());
    assert!(!t.0.may_block(&b, &a) && t.0.may_block(&a, &{ let mut b = b; b.kw = 0; b }));
    let v = t.0.view(t.0.idx(d).unwrap());
    t.0.dmg_perm(i, 5, &v);
    assert_eq!(t.m(l).dmg, 0);
    // no red or black spell can aim at it, a white one can
    assert!(!t.0.targetable_as(i, 1, Some((8, INSTANT))) && !t.0.targetable_as(i, 1, Some((4, INSTANT))) && t.0.targetable_as(i, 1, Some((1, INSTANT))));
}
#[test]
fn protection_from_white_throws_off_the_other_auras() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.wear(0, "Ethereal Armor", l);
    let w = t.wear(0, "Flickering Ward", l);
    let i = t.0.idx(w).unwrap();
    t.0.bf[i].chosen = 1;
    t.0.settle();
    assert_eq!(t.on(l), ["Flickering Ward"]);
    // Benevolent Blessing leaves what was there, but nothing white can be added
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.put(0, "Snow-Covered Plains", 3);
    t.wear(0, "Ethereal Armor", l);
    let w = t.wear(0, "Benevolent Blessing", l);
    let i = t.0.idx(w).unwrap();
    t.0.bf[i].chosen = 1;
    t.0.settle();
    assert_eq!(t.on(l).len(), 2);
    t.lib(0, &["Snow-Covered Plains"]);
    assert!(!t.cast_as(0, "Hyena Umbra"));
}
#[test]
fn the_ward_chooses_a_useful_colour_and_comes_back() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.wear(0, "Hyena Umbra", l);
    t.put(1, DRAGON, 2);
    t.put(0, "Snow-Covered Plains", 3);
    t.lib(0, &["Ethereal Armor", "Spirit Mantle", "Snow-Covered Plains"]);
    t.hand(0, "Flickering Ward");
    t.cast(0);
    let w = t.0.bf.iter().find(|m| m.card == t.c("Flickering Ward")).unwrap().id;
    assert_eq!(t.m(w).chosen, 8, "red");
    assert_eq!(t.on(l).len(), 3);
    assert!(t.act(w, 0));
    assert_eq!(t.0.pl[0].hand, [t.c("Flickering Ward")]);
}
#[test]
fn spirit_mantle_stops_creatures() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.wear(0, "Spirit Mantle", l);
    let d = t.put(1, DRAGON, 1);
    let (i, k) = (t.0.idx(l).unwrap(), t.0.idx(d).unwrap());
    let v = t.0.view(k);
    t.0.dmg_perm(i, 5, &v);
    assert_eq!(t.m(l).dmg, 0);
    assert!(!t.0.may_block(&t.0.bf[k], &t.0.bf[i]));
    assert!(!t.0.targetable_as(i, 1, Some((8, CREATURE))) && t.0.targetable_as(i, 1, Some((8, INSTANT))));
}
#[test]
fn damage_by_toughness() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.wear(0, "Stoneskin", l);
    let f = t.wear(0, "Solid Footing", l);
    assert_eq!(t.pt(l), (3, 13));
    t.hit(&[(l, 1)]);
    assert_eq!(t.life(1), 37);
    // with vigilance: the toughness
    t.wear(0, "Triclopean Sight", l);
    let i = t.0.idx(l).unwrap();
    t.0.bf[i].tapped = false;
    t.hit(&[(l, 2)]);
    assert_eq!(t.life(2), 40 - 14);
    let _ = f;
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.wear(0, "Gauntlets of Light", l);
    t.hit(&[(l, 1)]);
    assert_eq!(t.life(1), 36);
}
#[test]
fn darksteel_mutation_and_temporal_isolation_stop_a_commander() {
    let mut t = new();
    let c = t.put(1, "Lathliss, Dragon Queen", 1);
    t.put(0, "Snow-Covered Plains", 4);
    t.hand(0, "Darksteel Mutation");
    t.cast(0);
    assert_eq!((t.pt(c), t.m(c).blank, t.m(c).kw, t.m(c).types), ((0, 1), true, INDESTRUCTIBLE, CREATURE | ARTIFACT));
    let mut t = new();
    let c = t.put(1, "Lathliss, Dragon Queen", 1);
    t.put(0, "Snow-Covered Plains", 4);
    t.hand(0, "Temporal Isolation");
    t.cast(0);
    assert_eq!(t.on(c).len(), 1);
    t.0.active = 1;
    t.hit(&[(c, 0)]);
    assert_eq!(t.life(0), 40);
}
#[test]
fn minimus_containment_makes_a_treasure() {
    let mut t = new();
    let c = t.put(1, DRAGON, 1);
    t.put(0, "Snow-Covered Plains", 3);
    t.hand(0, "Minimus Containment");
    t.cast(0);
    assert_eq!((t.m(c).types, t.m(c).gilded), (ARTIFACT, true));
    // its controller may use it up, and then the Aura goes too
    assert_eq!(t.0.mana_available(1), 1);
    t.0.active = 1;
    assert!(t.cast_as(1, "Sol Ring"));
    assert_eq!((t.0.idx(c), t.n(0, "Minimus Containment"), t.0.pl[1].gy.len()), (None, 0, 1));
}
/// An Equipment that is a Treasure now is no Equipment any more: it comes off and has no abilities (it could be sacrificed to pay for its own unattaching: a crash).
#[test]
fn an_equipment_that_is_a_treasure_comes_off() {
    let mut t = new();
    let d = t.put(1, DRAGON, 1);
    let e = t.put(1, "Lizard Blades", 1);
    t.put(1, "Mountain", 2);
    t.0.active = 1;
    t.0.act(1, Action::Equip(e, d));
    assert!(!t.0.legal(1, Action::Equip(e, 0)));
    t.put(1, "Mountain", 1);
    t.put(1, "Mountain", 2);
    assert!(t.0.legal(1, Action::Equip(e, 0)));
    assert!(t.m(d).kw & DOUBLE != 0);
    t.wear(0, "Minimus Containment", e);
    t.0.settle();
    assert_eq!((t.m(e).attached, t.m(e).gilded, t.m(d).kw & DOUBLE), (0, true, 0));
    assert!(!t.0.legal(1, Action::Equip(e, 0)) && !t.0.legal(1, Action::Equip(e, d)));
}
#[test]
fn pariah_and_saving_grace_take_the_damage() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    let d = t.put(1, DRAGON, 1);
    t.wear(0, "Pariah", d);
    let e = t.put(2, "Hellkite Charger", 1); // 5/5
    let v = t.0.view(t.0.idx(e).unwrap());
    t.0.dmg_player(0, 5, &v, false);
    t.0.settle();
    assert_eq!((t.life(0), t.0.idx(d), t.n(0, "Pariah")), (40, None, 0));
    t.0.dmg_player(0, 5, &v, false);
    assert_eq!(t.life(0), 35);
    t.lib(0, &["Snow-Covered Plains"]);
    t.put(0, "Snow-Covered Plains", 2);
    let g = t.put(0, "Mother of Runes", 1);
    t.hand(0, "Saving Grace");
    t.cast(0);
    t.0.dmg_player(0, 2, &v, false);
    let i = t.0.idx(g).unwrap();
    t.0.dmg_perm(i, 2, &v);
    assert_eq!((t.life(0), t.m(g).dmg, t.m(l).dmg), (35, 0, 4));
    // only this turn
    t.0.end_turn();
    t.0.dmg_player(0, 2, &v, false);
    assert_eq!(t.life(0), 33);
}
#[test]
fn combat_damage_that_pariah_takes_hits_no_player() {
    let mut t = new();
    let e = t.put(1, "Hellkite Charger", 1);
    let d = t.put(2, "Lathliss, Dragon Queen", 1); // 6/6
    t.wear(0, "Pariah", d);
    t.0.active = 1;
    t.hit(&[(e, 0)]);
    assert_eq!((t.life(0), t.m(d).dmg, t.m(e).hit), (40, 5, 0));
}
#[test]
fn chains_of_custody_exile_and_ward() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    let d = t.put(1, DRAGON, 1);
    t.put(0, "Snow-Covered Plains", 3);
    t.lib(0, &["Snow-Covered Plains"]);
    t.hand(0, "Chains of Custody");
    t.cast(0);
    assert_eq!(t.0.idx(d), None);
    assert_eq!(t.0.ward_of(t.0.idx(l).unwrap()).map(|c| c.g), Some(2));
    let i = t.0.idx(l).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert_eq!((t.n(1, DRAGON), t.n(0, "Chains of Custody")), (1, 0));
}
#[test]
fn small_aura_abilities() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.lib(0, &["Snow-Covered Plains", "Snow-Covered Plains"]);
    t.put(0, "Snow-Covered Plains", 6);
    t.hand(0, "Sentinel's Mark");
    t.cast(0);
    assert_eq!((t.pt(l), t.m(l).kw & (LIFELINK | VIGILANCE)), ((3, 4), LIFELINK | VIGILANCE));
    t.hand(0, "Shardmage's Rescue");
    t.cast(0);
    assert!(t.m(l).kw & HEXPROOF != 0);
    t.wear(0, "Light of Promise", l);
    t.0.gain(0, 3);
    t.0.settle();
    assert_eq!(t.pt(l), (7, 8));
    t.0.end_turn();
    t.0.turn += 1;
    t.0.refresh();
    assert_eq!(t.m(l).kw & (HEXPROOF | LIFELINK), 0);
    // Idolized: alone, + the nonland permanents (Light-Paws and four Auras)
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    let m = t.put(0, "Mother of Runes", 1);
    t.wear(0, "Idolized", l);
    t.hit(&[(l, 1)]);
    assert_eq!(t.life(1), 40 - 2 - 3);
    t.0.end_turn();
    t.0.active = 0;
    for x in [l, m] { let i = t.0.idx(x).unwrap(); t.0.bf[i].tapped = false }
    t.hit(&[(l, 2), (m, 2)]);
    assert_eq!(t.life(2), 40 - 2 - 1);
}
#[test]
fn lashknife_for_a_tapped_creature() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    let m = t.put(0, "Mother of Runes", 1);
    let mut l0 = vec!["Snow-Covered Plains"; 20]; // (nobody takes the last cards of a library)
    l0[0] = "Triclopean Sight";
    t.lib(0, &l0);
    let p = t.put(0, "Snow-Covered Plains", 1);
    let i = t.0.idx(p).unwrap();
    t.hand(0, "Lashknife");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)), "one land for two mana");
    t.cast(1);
    assert!(!t.0.bf[i].tapped && (t.m(m).tapped || t.m(l).kw & VIGILANCE != 0));
    assert_eq!(t.on(l).len(), 2);
}
#[test]
fn wings_move_to_a_new_creature_for_one_mana() {
    let mut t = new();
    let l = t.put(0, "Mother of Runes", 1);
    t.wear(0, "Brilliant Wings", l);
    t.put(0, "Snow-Covered Plains", 3);
    t.hand(0, PAWS);
    let a = Action::Cast(From::Hand(0), 0);
    t.0.act(0, a);
    // it did what the pilot liked better; without mana it can't
    let on: Vec<u32> = t.0.bf.iter().filter(|m| m.attached != 0).map(|m| m.attached).collect();
    assert_eq!(on.len(), 1);
    assert_eq!(t.0.mana_available(0), if on[0] == l { 1 } else { 0 });
}
#[test]
fn obstinacy_trades_itself_for_an_enchantment() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.wear(0, "Mortal Obstinacy", l);
    t.put(1, "Legion Loyalty", 1);
    t.hit(&[(l, 1)]);
    assert_eq!((t.life(1), t.n(1, "Legion Loyalty"), t.n(0, "Mortal Obstinacy")), (37, 0, 0));
}

// ---- help for the creature
#[test]
fn mother_giver_and_skrelv() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    let m = t.put(0, "Mother of Runes", 1);
    let g = t.put(0, "Giver of Runes", 1);
    let s = t.put(0, "Skrelv, Defector Mite", 1);
    t.put(1, DRAGON, 1);
    assert!(t.act(m, 0));
    assert_eq!(t.m(l).tprot, 8);
    assert!(t.act(g, 0));
    assert!(t.act(s, 0)); // for 2 life
    assert_eq!((t.life(0), t.m(l).ttoxic), (38, 1));
    let i = t.0.idx(l).unwrap();
    assert!(!t.0.targetable_as(i, 1, Some((t.m(l).tshun, INSTANT))));
    t.hit(&[(l, 1)]);
    assert_eq!((t.life(1), t.0.pl[1].poison), (38, 1));
    t.0.pl[2].poison = 10;
    t.0.settle();
    assert!(!t.0.pl[2].alive);
}
#[test]
fn mother_saves_in_response() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.put(0, "Snow-Covered Plains", 4);
    t.wear(0, "Hyena Umbra", l);
    let m = t.put(0, "Mother of Runes", 1);
    t.put(1, "Mountain", 3);
    t.0.active = 1;
    let i = t.0.idx(l).unwrap();
    // a red source aims at it
    t.0.src_of = Some((8, INSTANT));
    assert_eq!(t.0.aimed_at(i, 1), None);
    assert!(t.m(m).tapped && t.m(l).tprot == 8);
    // a white one: protection from white would cost the Aura
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.wear(0, "Hyena Umbra", l);
    let m = t.put(0, "Mother of Runes", 1);
    let i = t.0.idx(l).unwrap();
    t.0.active = 1;
    t.0.src_of = Some((1, INSTANT));
    assert_eq!(t.0.aimed_at(i, 1), Some(i));
    assert!(!t.m(m).tapped);
}
#[test]
fn auras_and_instants_in_response() {
    for (card, saved) in [("Shardmage's Rescue", true), ("Loran's Escape", true), ("Blacksmith's Skill", true), ("Restoration Magic", true), ("Surge of Salvation", true),
        ("Brilliant Wings", true), ("Benevolent Blessing", true), ("Cho-Manno's Blessing", true), ("Timely Ward", false), ("Hyena Umbra", false)] {
        let mut t = new();
        let l = t.put(0, PAWS, 1);
        t.wear(0, "Ethereal Armor", l);
        t.put(0, "Snow-Covered Plains", 3);
        t.lib(0, &["Snow-Covered Plains", "Snow-Covered Plains", "Snow-Covered Plains"]);
        t.hand(0, card);
        t.0.active = 1;
        t.0.src_of = Some((8, INSTANT));
        let i = t.0.idx(l).unwrap();
        assert_eq!(t.0.aimed_at(i, 1).is_none(), saved, "{card}");
        assert_eq!(t.0.pl[0].hand.is_empty(), saved, "{card}");
    }
}
#[test]
fn timely_ward_stops_destruction() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.wear(0, "Ethereal Armor", l);
    t.wear(0, "Spirit Mantle", l);
    t.put(0, "Snow-Covered Plains", 3);
    t.lib(0, &["Snow-Covered Plains"]);
    t.hand(0, "Timely Ward");
    t.0.active = 1;
    t.put(1, "Plains", 4);
    assert!(t.cast_as(1, "Day of Judgment"));
    assert_eq!((t.n(0, PAWS), t.n(0, "Timely Ward")), (1, 1));
}
#[test]
fn restoration_magic_by_what_there_is_mana_for() {
    for (lands, life) in [(1, 40), (2, 43), (5, 46)] {
        let mut t = new();
        let l = t.put(0, PAWS, 1);
        let g = t.put(0, "Giver of Runes", 1);
        t.wear(0, "Ethereal Armor", l);
        t.put(0, "Snow-Covered Plains", lands);
        t.hand(0, "Restoration Magic");
        t.0.act(0, Action::Protect(0, l));
        assert_eq!(t.life(0), life);
        assert!(t.m(l).kw & HEXPROOF != 0);
        assert_eq!(t.m(g).kw & HEXPROOF != 0, lands == 5);
    }
}
#[test]
fn surge_of_salvation_prevents_red_damage() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.put(0, "Snow-Covered Plains", 1);
    t.hand(0, "Surge of Salvation");
    t.0.act(0, Action::Protect(0, l));
    let d = t.put(1, DRAGON, 1);
    let v = t.0.view(t.0.idx(d).unwrap());
    let i = t.0.idx(l).unwrap();
    t.0.dmg_perm(i, 9, &v);
    assert_eq!(t.m(l).dmg, 0);
    assert!(t.0.veiled(0));
    t.0.end_turn();
    assert!(!t.0.veiled(0));
}
#[test]
fn reconnaissance_untaps_after_damage_and_pulls_out_of_a_bad_fight() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.put(0, "Reconnaissance", 1);
    t.hit(&[(l, 1)]);
    assert!(t.life(1) == 38 && !t.m(l).tapped);
    let k = t.put(2, DRAGON, 1);
    t.hit(&[(l, 2)]);
    assert_eq!((t.life(2), t.0.idx(l).is_some(), t.m(l).tapped, t.m(l).dmg, t.m(k).dmg), (40, true, false, 0, 0));
}
#[test]
fn razorgrass_ambush_hits_a_blocker() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.wear(0, "Hyena Umbra", l);
    t.put(0, "Snow-Covered Plains", 2);
    let b = t.put(1, "Skirk Prospector", 1);
    t.hand(0, "Razorgrass Ambush");
    assert!(!t.0.legal(0, Action::Cast(From::Hand(0), 0)), "nobody fights");
    assert!(t.0.legal(0, Action::Land(From::Hand(0))));
    t.0.act(0, Action::Land(From::Hand(0)));
    assert_eq!(t.n(0, "Razorgrass Field"), 1);
    let _ = b;
}

// ---- laws
#[test]
fn one_spell_each_turn() {
    for law in ["Rule of Law", "Eidolon of Rhetoric", "Archon of Emeria", "Deafening Silence"] {
        let mut t = new();
        t.put(1, law, 1);
        t.put(0, "Snow-Covered Plains", 8);
        assert!(t.cast_as(0, "Land Tax"));
        assert!(!t.cast_as(0, "Rest in Peace"), "{law}");
        // Deafening Silence counts only noncreature spells
        assert_eq!(t.cast_as(0, "Mother of Runes"), law == "Deafening Silence");
        t.0.end_turn();
        t.0.begin_turn();
        t.0.active = 0;
        for m in &mut t.0.bf { m.tapped = false }
        assert!(t.cast_as(0, "Rest in Peace"));
    }
}
#[test]
fn the_law_also_stops_free_spells() {
    let mut t = new();
    t.put(1, "Rule of Law", 1);
    t.put(0, "Snow-Covered Plains", 8);
    assert!(t.cast_as(0, "Land Tax"));
    let c = t.c("Rest in Peace");
    t.0.cast_for_free(0, c);
    assert_eq!((t.n(0, "Rest in Peace"), t.0.pl[0].gone.len()), (0, 1));
}
#[test]
fn rest_in_peace_leaves_no_graveyards() {
    let mut t = new();
    let c = t.c(DRAGON);
    t.0.pl[1].gy.push(c);
    t.put(0, "Snow-Covered Plains", 8);
    assert!(t.cast_as(0, "Rest in Peace"));
    assert!(t.0.pl[1].gy.is_empty());
    let d = t.put(1, DRAGON, 1);
    let i = t.0.idx(d).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert!(!t.0.died, "exiled, it doesn't die");
    t.lib(0, &["Sol Ring", "Pearl Medallion", "Snow-Covered Plains"]);
    assert!(t.cast_as(0, "Enlightened Tutor"));
    t.hand(1, "Mountain");
    t.0.discard_worst(1);
    assert!(t.0.pl.iter().all(|q| q.gy.is_empty()));
    // itself too, and then it is over
    let i = t.0.bf.iter().position(|m| m.card == t.c("Rest in Peace")).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    assert!(t.0.pl[0].gy.is_empty());
    t.hand(1, "Mountain");
    t.0.discard_worst(1);
    assert_eq!(t.0.pl[1].gy.len(), 1);
}
#[test]
fn stony_silence_stops_artifacts() {
    let mut t = new();
    let r = t.put(1, "Sol Ring", 1);
    t.put(1, "Treasure", 2);
    let c = t.put(1, "Clue", 1);
    t.put(1, "Mountain", 2);
    assert_eq!(t.0.mana_available(1), 6);
    assert!(t.0.legal(1, Action::Ability(c, 0, 0)));
    t.put(0, "Stony Silence", 1);
    assert_eq!(t.0.mana_available(1), 2);
    assert!(!t.0.legal(1, Action::Ability(c, 0, 0)));
    let _ = r;
}
#[test]
fn priest_cage_and_jailer() {
    // from the graveyard
    let back = |law: &str| {
        let mut t = T::of("gisa");
        t.put(1, law, 1);
        let c = t.c(DRAGON);
        t.0.place = Some(Place::Graveyard);
        t.0.enter(c, 2, 0, 0, false, false, None);
        t.0.settle();
        (t.n(0, DRAGON), t.0.pl[2].gy.len(), t.0.pl[2].gone.len())
    };
    assert_eq!(back("Containment Priest"), (0, 0, 1));
    assert_eq!(back("Grafdigger's Cage"), (0, 1, 0));
    assert_eq!(back("Soulless Jailer"), (0, 1, 0));
    assert_eq!(back("Rule of Law"), (1, 0, 0));
    // from hand without casting: only the Priest minds; tokens and cast creatures are fine
    let mut t = new();
    t.put(0, "Containment Priest", 1);
    t.put(0, "Snow-Covered Plains", 1);
    let c = t.c("Clue");
    t.0.enter(c, 0, 0, 0, false, false, None);
    assert!(t.cast_as(0, "Mother of Runes"));
    assert_eq!((t.n(0, "Clue"), t.n(0, "Mother of Runes")), (1, 1));
    // no spells from graveyards: Jailer lets creatures through
    for (law, spell, creature) in [("Grafdigger's Cage", false, false), ("Soulless Jailer", false, true), ("Rule of Law", true, true)] {
        let mut t = new();
        t.put(1, law, 1);
        assert_eq!((t.0.castable_from(0, "Land Tax", Place::Graveyard), t.0.castable_from(0, "Mother of Runes", Place::Graveyard)), (spell, creature), "{law}");
    }
}
#[test]
fn thrull_stops_enter_triggers_of_creatures_and_artifacts() {
    let mut t = new();
    t.put(1, "Doorkeeper Thrull", 1);
    t.put(0, "Snow-Covered Plains", 4);
    t.0.pl[0].hand.clear();
    // an Aura's trigger still works
    let l = t.put(0, PAWS, 1);
    t.lib(0, &["Snow-Covered Plains", "Snow-Covered Plains", "Snow-Covered Plains"]);
    assert!(t.cast_as(0, "Angelic Gift"));
    assert_eq!(t.0.pl[0].hand.len(), 1);
    // Lathliss makes no Dragon when another one enters
    t.put(1, "Lathliss, Dragon Queen", 1);
    let c = t.c(DRAGON);
    t.0.enter(c, 1, 1, 0, false, false, None);
    t.0.settle();
    assert_eq!(t.0.bf.iter().filter(|m| m.ctrl == 1 && m.types & CREATURE != 0).count(), 3);
    let _ = l;
}
#[test]
fn opponents_enter_tapped_and_search_four_cards() {
    let mut t = new();
    t.put(0, "Blind Obedience", 1);
    t.put(0, "Archon of Emeria", 1);
    let mut tapped = |p: u8, n: &str| { let c = t.c(n); let id = t.0.enter(c, p, p, 0, false, false, None); t.m(id).tapped };
    assert!(tapped(1, DRAGON) && tapped(1, "Sol Ring") && tapped(1, "Rogue's Passage") && !tapped(1, "Mountain"));
    assert!(!tapped(0, "Sol Ring") && !tapped(0, "Serra's Sanctum"));
    let mut t = new();
    t.put(1, "Aven Mindcensor", 1);
    t.put(0, "Snow-Covered Plains", 2);
    t.lib(0, &["Snow-Covered Plains", "Sol Ring", "Snow-Covered Plains", "Snow-Covered Plains", "Rest in Peace", "Curio"].map(|x| if x == "Curio" { "Cloudstone Curio" } else { x }));
    assert!(t.cast_as(0, "Enlightened Tutor"));
    assert_eq!(t.0.pl[0].library.last(), Some(&t.c("Sol Ring")));
}
#[test]
fn extort_and_enlightened_mana() {
    let mut t = new();
    t.put(0, "Blind Obedience", 1);
    t.put(0, "Snow-Covered Plains", 2);
    assert!(t.cast_as(0, "Land Tax"));
    assert_eq!((t.life(0), t.life(1), t.life(3), t.0.mana_available(0)), (43, 39, 39, 0));
}

// ---- the rest
#[test]
fn land_tax_sanctum_medallion_and_replenish() {
    let mut t = new();
    t.put(0, "Land Tax", 1);
    t.lib(0, &["Snow-Covered Plains"; 6]);
    t.put(1, "Mountain", 1);
    t.0.begin_turn();
    assert_eq!(t.0.pl[0].hand.len(), 4);
    let mut t = new();
    t.put(0, "Serra's Sanctum", 1);
    assert_eq!(t.0.mana_available(0), 0);
    t.put(0, "Land Tax", 1);
    t.put(0, "Rule of Law", 1);
    assert_eq!(t.0.mana_available(0), 2);
    t.put(0, "Pearl Medallion", 1);
    let c = t.c("All That Glitters");
    assert_eq!(t.0.spell_cost(0, c, From::Hand(0), 0).mv(), 1);
    // Auras come back onto Light-Paws; Coronet after another one; land Auras onto lands
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.put(0, "Snow-Covered Plains", 4);
    for n in ["Daybreak Coronet", "Hyena Umbra", "Rule of Law", "On Thin Ice", "Sol Ring"] { let c = t.c(n); t.0.pl[0].gy.push(c) }
    t.hand(0, "Replenish");
    t.cast(0);
    assert_eq!((t.on(l).len(), t.n(0, "Rule of Law"), t.n(0, "On Thin Ice"), t.0.pl[0].gy.len()), (2, 1, 1, 2));
}
#[test]
fn lands_of_the_deck() {
    let mut t = new();
    t.put(0, "Snow-Covered Plains", 5);
    let v = t.put(0, "Volatile Fault", 1);
    let x = t.put(1, "Rogue's Passage", 1);
    t.lib(1, &["Mountain", "Mountain"]);
    assert!(t.act(v, 0));
    assert_eq!((t.0.idx(x), t.n(1, "Mountain"), t.n(0, "Treasure")), (None, 1, 1));
    let r = t.put(0, "Roadside Reliquary", 1);
    t.put(0, "Rule of Law", 1);
    t.lib(0, &["Snow-Covered Plains"; 3]);
    assert!(t.act(r, 0));
    assert_eq!(t.0.pl[0].hand.len(), 2);
    let h = t.put(0, "Hall of Heliod's Generosity", 1);
    let c = t.c("Ethereal Armor");
    t.0.pl[0].gy.push(c);
    assert!(t.act(h, 0));
    assert_eq!(t.0.pl[0].library.last(), Some(&c));
}
#[test]
fn curio_returns_what_shares_a_type() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.put(0, "Cloudstone Curio", 1);
    let p = t.put(0, "Snow-Covered Plains", 6);
    t.wear(0, "On Thin Ice", p);
    t.put(1, DRAGON, 1);
    t.lib(0, &["Snow-Covered Plains"]);
    t.hand(0, "Shardmage's Rescue");
    t.cast(0);
    // On Thin Ice can be cast again for the dragon
    assert_eq!(t.0.pl[0].hand, [t.c("On Thin Ice")]);
    let _ = l;
}
// ---- engines
/// Light-Paws with Flickering Ward attached, this library, and n Plains: the Auras on it after the turn's first main phase.
fn ward_engine(plains: usize, library: &[&str], law: bool) -> (Vec<String>, usize) {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.wear(0, "Flickering Ward", l);
    t.put(0, "Snow-Covered Plains", plains);
    t.lib(0, library);
    if law { t.put(1, "Rule of Law", 1); t.0.pl[0].cast_all = 1; t.0.pl[0].cast_non = 1 }
    t.0.main_phase();
    let mut on: Vec<String> = t.on(l).into_iter().map(String::from).collect();
    on.sort();
    (on, t.0.pl[0].hand.len())
}
#[test]
fn flickering_ward_searches_again_for_two_mana() {
    let lib = ["Snow-Covered Plains", "Ethereal Armor", "Hyena Umbra", "Shardmage's Rescue", "All That Glitters"];
    let (on, hand) = ward_engine(2, &lib, false);
    assert!(on.len() == 2 && on.contains(&"Flickering Ward".into()) && hand == 0, "{on:?}");
    assert_eq!(ward_engine(4, &lib, false).0.len(), 3);
    assert_eq!(ward_engine(7, &lib, false).0.len(), 4);
    // one land, nothing to find or no more spells this turn: it stays
    assert_eq!(ward_engine(1, &lib, false), (vec!["Flickering Ward".into()], 0));
    assert_eq!(ward_engine(4, &["Snow-Covered Plains", "All That Glitters"], false), (vec!["Flickering Ward".into()], 0));
    assert_eq!(ward_engine(4, &lib, true), (vec!["Flickering Ward".into()], 0));
}
#[test]
fn pariah_on_a_creature_that_creatures_cannot_hurt() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.wear(0, "Spirit Mantle", l);
    t.put(0, "Snow-Covered Plains", 3);
    let e = t.put(1, "Hellkite Charger", 1);
    t.lib(0, &["Snow-Covered Plains"]);
    t.hand(0, "Pariah");
    t.cast(0);
    assert!(t.on(l).contains(&"Pariah"));
    t.0.active = 1;
    t.hit(&[(e, 0)]);
    assert_eq!((t.life(0), t.m(l).dmg), (40, 0));
    // the Mantle is gone: 5 damage to a 2/2
    let i = t.0.bf.iter().position(|m| m.card == t.c("Spirit Mantle")).unwrap();
    t.0.leave(i, How::Destroy);
    t.0.settle();
    let i = t.0.idx(e).unwrap();
    t.0.bf[i].tapped = false;
    t.hit(&[(e, 0)]);
    assert_eq!((t.life(0), t.n(0, PAWS)), (40, 0));
}
#[test]
fn light_paws_pods_are_sound() {
    conserved(["lightpaws", "lathliss", "giada", "ghalta"], 500..520);
    conserved(["lightpaws", "zaffai", "sai", "lightpaws"], 600..612);
    conserved(["hermes", "gisa", "lightpaws", "borg"], 700..710);
    conserved(["lightpaws", "satya", "gornog", "sai"], 800..810);
}

// ---- answers from the library
/// `source` aims at Light-Paws (`doom`: how it would go) with these cards in hand and library: was she saved, and what does she wear?
fn answer(source: u8, how: Option<How>, hand: &[&str], library: &[&str], lands: usize) -> (bool, Vec<String>) {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.wear(0, "Ethereal Armor", l);
    t.put(0, "Snow-Covered Plains", lands);
    let mut lib = library.to_vec();
    lib.extend(["Snow-Covered Plains"; 20]);
    t.lib(0, &lib);
    for h in hand { t.hand(0, h) }
    t.0.active = 1;
    t.0.src_of = Some((source, INSTANT));
    t.0.doomed_by(how, 0);
    let i = t.0.idx(l).unwrap();
    let saved = t.0.aimed_at(i, 1).is_none();
    let mut on: Vec<String> = t.on(l).into_iter().map(String::from).collect();
    on.sort();
    (saved, on)
}
#[test]
fn a_flash_aura_finds_the_answer_in_response() {
    let own = |v: &[&str]| v.iter().map(|x| x.to_string()).collect::<Vec<_>>();
    // red: Mask of Law and Grace, not the bigger Glitters; it stays within the mana value of the Aura that is cast
    assert_eq!(answer(8, Some(How::Exile), &["Feather of Flight"], &["All That Glitters", "Mask of Law and Grace"], 2), (true, own(&["Ethereal Armor", "Feather of Flight", "Mask of Law and Grace"])));
    // blue: the Mask doesn't help, the Shield does
    assert_eq!(answer(2, Some(How::Bounce), &["Gift of Granite"], &["Mask of Law and Grace", "Shield of Duty and Reason"], 1), (true, own(&["Ethereal Armor", "Gift of Granite", "Shield of Duty and Reason"])));
    // nothing there that helps, or too expensive: the card stays in hand
    assert_eq!(answer(2, Some(How::Bounce), &["Gift of Granite"], &["Mask of Law and Grace", "Brilliant Wings"], 2), (false, own(&["Ethereal Armor"])));
    // an Aura without flash can't be cast now
    assert_eq!(answer(8, Some(How::Exile), &["Hyena Umbra"], &["Mask of Law and Grace"], 3), (false, own(&["Ethereal Armor"])));
    // white: the others would fall off, but they would go with her
    let (saved, on) = answer(1, Some(How::Exile), &["Solid Footing"], &["Flickering Ward"], 1);
    assert_eq!((saved, on), (true, own(&["Flickering Ward"])));
}
#[test]
fn umbra_armor_from_the_library_against_destruction() {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.put(0, "Snow-Covered Plains", 1);
    let mut lib = vec!["Hyena Umbra"];
    lib.extend(["Snow-Covered Plains"; 20]);
    t.lib(0, &lib);
    t.hand(0, "Military Discipline");
    t.0.active = 1;
    t.put(1, "Plains", 4);
    assert!(t.cast_as(1, "Day of Judgment"));
    // the Umbra went instead of her
    assert_eq!((t.n(0, PAWS), t.on(l)), (1, vec!["Military Discipline"]));
    // exile isn't destruction
    assert!(!answer(1, Some(How::Exile), &["Military Discipline"], &["Hyena Umbra"], 1).0);
}

#[test]
fn a_way_out_of_a_sweeper_that_damages_or_shrinks() {
    for (spell, by, land, find, saved) in [("Blasphemous Act", 13, "Mountain", "Hyena Umbra", true), ("Blasphemous Act", 13, "Mountain", "Mask of Law and Grace", true),
        ("Blasphemous Act", 13, "Mountain", "Shield of Duty and Reason", false), ("Crippling Fear", 6, "Swamp", "Shield of Duty and Reason", false)] {
        let mut t = new();
        let l = t.put(0, PAWS, 1);
        t.put(0, "Snow-Covered Plains", 1);
        let mut lib = vec![find];
        lib.extend(["Snow-Covered Plains"; 20]);
        t.lib(0, &lib);
        t.hand(0, "Military Discipline");
        t.0.active = 1;
        t.put(1, land, by);
        assert!(t.cast_as(1, spell), "{spell}");
        assert_eq!((t.0.idx(l).is_some(), t.0.pl[0].hand.is_empty()), (saved, saved), "{spell} {find}");
    }
    // -3/-3: two more toughness from the card in hand
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.put(0, "Snow-Covered Plains", 1);
    t.lib(0, &["Snow-Covered Plains"; 20]);
    t.hand(0, "Gift of Granite");
    t.0.active = 1;
    t.put(1, "Swamp", 6);
    assert!(t.cast_as(1, "Crippling Fear"));
    assert!(t.0.idx(l).is_some());
}
/// Light-Paws with this Aura in hand and two lands, two rounds in
fn waiting(card: &str, find: &str) -> (T, u32) {
    let mut t = new();
    let l = t.put(0, PAWS, 1);
    t.wear(0, "Ethereal Armor", l);
    t.wear(0, "Hyena Umbra", l);
    t.put(0, "Snow-Covered Plains", 2);
    let mut lib = vec!["Snow-Covered Plains"; 20];
    lib.push(find);
    t.lib(0, &lib);
    t.hand(0, card);
    t.0.turn = 9;
    t.0.pl[0].land_drops = 0;
    (t, l)
}
#[test]
fn a_flash_aura_waits_for_the_end_of_the_turn_before_hers() {
    let (mut t, l) = waiting("Feather of Flight", "Mask of Law and Grace");
    t.0.main_phase();
    assert_eq!((t.0.pl[0].hand.len(), t.untapped(0)), (1, 5), "kept, with the mana for it");
    t.0.end_step = true;
    for q in [1, 2] { t.0.active = q; t.0.end_step_instants(); assert_eq!(t.0.pl[0].hand.len(), 1) }
    t.0.active = 3;
    t.0.end_step_instants();
    assert_eq!((t.on(l).len(), t.0.pl[0].hand.len()), (4, 1), "cast, and a card drawn");
    // without flash there is nothing to wait for
    let (mut t, l) = waiting("Triclopean Sight", "Mask of Law and Grace");
    t.0.pl[0].hand.clear();
    t.hand(0, "Battle Mastery");
    t.put(0, "Snow-Covered Plains", 1);
    t.0.main_phase();
    assert_eq!(t.on(l).len(), 4);
}
#[test]
fn a_flash_aura_that_kills_does_not_wait() {
    let (mut t, l) = waiting("Feather of Flight", "Mask of Law and Grace");
    t.put(1, "Skirk Prospector", 2);
    for q in 1..4 { t.0.pl[q].cmd_dmg[0] = 14 }
    t.0.main_phase();
    // 7 in the air
    assert!(t.on(l).contains(&"Feather of Flight"));
}

// ---- how much there is left to fear
/// Light-Paws' deck against three times this one.
fn against(deck: &str) -> T {
    let k = |s: &str| db().decks.iter().position(|d| d.slug == s).unwrap();
    let mut g = Game::new(db(), set(), &[k("lightpaws"), k(deck), k(deck), k(deck)], 7);
    g.turn = 1;
    g.pl[0].land_drops = 1;
    T(g)
}
#[test]
fn protection_counts_by_the_colours_at_the_table() {
    let (black_red, blue_green) = (12, 18);
    let c = |deck: &str, k: u8| against(deck).0.covered(0, k);
    assert_eq!((c("wort", black_red), c("wort", blue_green)), (1.0, 0.0));
    assert_eq!(c("giada", black_red | blue_green), 0.0);
    // half of Hapatra's colours, but most of her removal is black
    assert!(c("hapatra", black_red) > 0.6 && c("hapatra", black_red) < 1.0);
    // a player who is out is nothing to fear
    let mut t = against("wort");
    let was = t.0.covered(0, 4);
    t.0.pl[1].alive = false;
    assert_eq!(t.0.covered(0, 4), was);
}
/// What casting this flash Aura early must gain, with Light-Paws wearing `on`.
fn must_gain(deck: &str, on: &[&str]) -> f32 {
    let mut t = against(deck);
    let l = t.put(0, PAWS, 1);
    t.wear(0, "Ethereal Armor", l);
    for a in on { t.wear(0, a, l); }
    t.put(0, "Snow-Covered Plains", 3);
    t.lib(0, &["Hyena Umbra", "Snow-Covered Plains", "Snow-Covered Plains"]);
    t.hand(0, "Feather of Flight");
    t.0.turn = 9;
    t.0.patience(0, Action::Cast(From::Hand(0), 0)).unwrap()
}
#[test]
fn less_reason_to_hold_when_the_protection_covers_the_table() {
    let mask = ["Mask of Law and Grace"];
    assert!(must_gain("wort", &mask) < 0.5 * must_gain("wort", &[]), "{} {}", must_gain("wort", &mask), must_gain("wort", &[]));
    // against white it helps nothing: worried as before
    assert!(must_gain("giada", &mask) > 0.9 * must_gain("giada", &[]));
    // less worried, not careless: sweepers and edicts are left
    assert!(must_gain("wort", &mask) > 0.0);
}
#[test]
fn the_ward_stays_on_unless_it_can_come_back() {
    let mut t = against("wort");
    let l = t.put(0, PAWS, 1);
    let w = t.wear(0, "Flickering Ward", l);
    t.put(0, "Snow-Covered Plains", 1);
    let a = Action::Ability(w, 0, 0);
    assert!(t.0.strips(0, a));
    t.put(0, "Snow-Covered Plains", 1);
    assert!(!t.0.strips(0, a));
}
#[test]
fn an_answer_that_changes_the_battlefield() {
    // (an index that was out of date after the search: this game crashed)
    let k = |s: &str| db().decks.iter().position(|d| d.slug == s).unwrap();
    let decks: Vec<usize> = (0..4).map(|j| k(["giada", "lightpaws", "hermes", "wort"][(j + 818750) % 4])).collect();
    let mut g = Game::new(db(), set(), &decks, 818750);
    g.mulligans();
    g.play();
}
#[test]
fn basics_go_first_with_land_tax_out() {
    let mut t = T::of("lightpaws");
    t.0.pl[0].hand.clear();
    t.put(0, "Snow-Covered Plains", 2);
    t.put(1, "Mountain", 2);
    for n in ["Enlightened Tutor", "Roadside Reliquary", "Snow-Covered Plains", "Snow-Covered Plains", "Snow-Covered Plains"] { t.hand(0, n) }
    assert!(t.0.worst_card(0).unwrap() < 2);
    t.put(0, "Land Tax", 1);
    assert!(t.0.worst_card(0).unwrap() >= 2);
}
