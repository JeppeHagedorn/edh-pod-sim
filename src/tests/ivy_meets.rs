//! Ivy and merged permanents beside cards that a pasted deck brings along (src/tests/ivy_guest.json: a list through `tools/deck.mjs`, so its cards are
//! as tools/from_forge.py converts them from the card scripts of Forge, GPL-3.0).
use super::*;

const GUEST: &str = include_str!("ivy_guest.json");
const IVY: &str = "Ivy, Gleeful Spellthief";
const ELF: &str = "Elvish Mystic";
const TRYGON: &str = "Trygon Predator";
fn meets() -> &'static Db {
    static D: OnceLock<Db> = OnceLock::new();
    D.get_or_init(|| Db::load_with(".", &["ivy".into(), "sai".into()], vec![("guest".into(), GUEST.into())]).unwrap())
}
struct M(Game);
impl M {
    /// Player 0 plays Ivy, player 1 the pasted deck, the others Sai.
    fn new() -> M {
        let k = |s: &str| meets().decks.iter().position(|d| d.slug == s).unwrap();
        let mut g = Game::new(meets(), set(), &[k("ivy"), k("guest"), k("sai"), k("sai")], 7);
        (g.turn, g.pl[0].land_drops, g.active) = (5, 1, 0);
        for q in &mut g.pl { q.hand.clear(); q.cmd_zone = false }
        let mut m = M(g);
        for p in 0..2 { for _ in 0..9 { m.put(p, "Breeding Pool"); } }
        m
    }
    fn c(&self, n: &str) -> CardId { meets().index[n] }
    fn put(&mut self, p: u8, n: &str) -> u32 {
        let c = self.c(n);
        let id = self.0.enter(c, p, p, 0, false, false, None);
        self.0.drop_triggers();
        let i = self.0.idx(id).unwrap();
        (self.0.bf[i].sick, self.0.bf[i].tapped, self.0.bf[i].born) = (false, false, 0);
        self.0.refresh();
        id
    }
    fn i(&self, id: u32) -> usize { self.0.idx(id).expect("gone") }
    fn pt(&self, id: u32) -> (i32, i32) { let m = &self.0.bf[self.i(id)]; (m.p, m.t) }
    /// p casts it at that creature: its target is fixed as it is cast.
    fn at(&mut self, p: u8, n: &str, x: i32, t: u32) {
        let c = self.c(n);
        self.0.active = p;
        self.0.pl[p as usize].hand.insert(0, c);
        self.0.pl[p as usize].pool = [9; 6];
        assert!(self.0.lone_targets(p, c, x).is_some_and(|v| v.contains(&t)), "{n} has no single target there");
        assert!(self.0.cast_at(p, x, t), "{n} can't be cast on that");
    }
    fn merge(&mut self, id: u32, n: &str, over: bool) { let c = self.c(n); self.0.merge(id, c, true, over); self.0.settle() }
    fn n(&self, p: u8, n: &str) -> usize { self.0.bf.iter().filter(|m| m.ctrl == p && self.0.def(m.card).name == n).count() }
    fn gy(&self, p: usize) -> Vec<&str> { self.0.pl[p].gy.iter().map(|&c| self.0.def(c).name.as_str()).collect() }
    fn log(&mut self) -> String { self.0.log.take().unwrap_or_default().join("\n") }
}

// ---- spells
#[test]
fn a_converted_spell_for_one_creature_is_copied_for_ivy() {
    // whoever casts it: her own player, or the pasted deck (then only what lasts is worth it to her player)
    for (p, n, own, ivy) in [(0, "Titanic Growth", (5, 5), (6, 5)), (1, "Growth Curve", (3, 3), (4, 3)), (0, "Growth Curve", (3, 3), (4, 3)), (0, "Dragonscale Boon", (3, 3), (4, 3)), (0, "Rancor", (3, 1), (4, 1)), (0, "Insatiable Appetite", (4, 4), (5, 4))] {
        let mut m = M::new();
        let (i, e) = (m.put(0, IVY), m.put(p, ELF));
        m.at(p, n, 0, e);
        assert_eq!((m.pt(e), m.pt(i)), (own, ivy), "{n} by {p}\n{}", m.log());
    }
}
#[test]
fn what_hurts_is_not_wanted() {
    for n in ["Afflict", "Eye Gouge", "Nameless Inversion", "Pacifism", "Claustrophobia"] {
        let mut m = M::new();
        let (i, e) = (m.put(0, IVY), m.put(1, "Cloudgoat Ranger"));
        m.at(0, n, 0, e);
        assert_eq!((m.pt(i), m.0.bf.iter().filter(|x| x.attached == i).count()), ((2, 1), 0), "{n}");
        assert!(m.0.hurts(m.c(n), 0), "{n}");
    }
    for n in ["Titanic Growth", "Rancor", "Curiosity", "Growth Curve"] { let m = M::new(); assert!(!m.0.hurts(m.c(n), 0), "{n}") }
}
#[test]
fn a_spell_with_a_second_target_is_not_copied() {
    // "target creature you control ... target creature an opponent controls"
    for n in ["Ambuscade", "Assert Perfection", "Prey Upon"] {
        let mut m = M::new();
        let (i, _) = (m.put(0, IVY), m.put(0, TRYGON));
        m.put(1, "Viscera Seer");
        let c = m.c(n);
        assert!(m.0.lone_targets(0, c, 0).is_none(), "{n}");
        m.0.log = Some(vec![]);
        m.0.pl[0].hand.push(c);
        m.0.act(0, Action::Cast(From::Hand(0), 0));
        assert!(!m.log().contains("copy"), "{n}");
        assert!(m.0.idx(i).is_some());
    }
}
#[test]
fn another_shape_for_ivy_only_if_it_is_better() {
    let mut m = M::new();
    let (i, e) = (m.put(0, IVY), m.put(0, ELF));
    m.at(0, "Square Up", 0, e);
    assert_eq!((m.pt(e), m.pt(i)), ((4, 4), (4, 4)));
    // the later of two such effects counts, whichever kind it is
    m.at(0, "Quandrix Charm", 2, e);
    assert_eq!(m.pt(e), (5, 5));
    m.at(0, "Square Up", 0, e);
    assert_eq!(m.pt(e), (4, 4));
}

// ---- merged permanents
#[test]
fn a_converted_creature_in_a_pile_keeps_its_building_blocks() {
    for over in [true, false] {
        // tokens and counters for its controller, evasion, what it gives to others
        let mut m = M::new();
        let id = m.put(0, "Mondrak, Glory Dominus");
        m.merge(id, "Gemrazer", over);
        let c = m.c("Precursor Golem");
        m.0.enter(c, 0, 0, 0, false, false, None);
        m.0.settle();
        assert_eq!(m.n(0, "Golem 3/3"), 4, "over {over}");
        let mut m = M::new();
        let id = m.put(0, "Benevolent Hydra");
        m.merge(id, TRYGON, over);
        let e = m.put(0, ELF);
        m.at(0, "Dragonscale Boon", 0, e);
        assert_eq!(m.pt(e), (4, 4), "over {over}");
        let mut m = M::new();
        let id = m.put(0, "Accursed Spirit");
        m.merge(id, TRYGON, over);
        let e = m.put(1, ELF);
        assert!(!m.0.may_block(&m.0.bf[m.i(e)], &m.0.bf[m.i(id)]), "over {over}");
    }
}
#[test]
fn what_it_gives_goes_with_the_right_card() {
    // Bria gives each other creature prowess: the loan is a card of its own, and stays with her under another card
    for over in [true, false] {
        let mut m = M::new();
        let id = m.put(0, "Bria, Riptide Rogue");
        m.merge(id, TRYGON, over);
        let e = m.put(0, ELF);
        let was = m.pt(e).0;
        m.at(0, "Square Up", 0, id);
        assert_eq!(m.pt(e).0, was + 1, "over {over}: {}", m.log());
    }
}
#[test]
fn a_face_that_returns_takes_no_other_card_along() {
    // 712.14a: exiled and returned transformed, only the card with two faces comes back
    for over in [true, false] {
        let mut m = M::new();
        let id = m.put(1, "Nissa, Vastwood Seer");
        m.merge(id, TRYGON, over);
        let land = m.c("Forest");
        m.0.active = 1;
        m.0.enter(land, 1, 1, 0, false, false, None);
        m.0.settle();
        assert_eq!((m.n(1, "Nissa, Sage Animist"), m.0.pl[1].gone.iter().filter(|&&c| c == m.c(TRYGON)).count(), m.0.pl[1].gone.len()), (1, 1, 1), "over {over}");
    }
}
#[test]
fn persist_brings_back_every_card_of_the_pile() {
    let mut m = M::new();
    let id = m.put(1, "Kitchen Finks");
    m.merge(id, TRYGON, true);
    let i = m.i(id);
    m.0.leave(i, How::Destroy);
    m.0.settle();
    let l = (m.n(1, "Kitchen Finks"), m.n(1, TRYGON), m.gy(1).len());
    assert_eq!(l, (1, 1, 0));
}
#[test]
fn a_pile_that_somebody_takes_dies_as_its_cards() {
    // borrowed for a turn, then sacrificed to a converted outlet: each card into its owner's graveyard, one sacrifice
    let mut m = M::new();
    let id = m.put(0, TRYGON);
    m.merge(id, "Cloudgoat Ranger", false);
    let i = m.i(id);
    m.0.take_control(i, 1);
    let seer = m.put(1, "Viscera Seer");
    let k = m.0.act_at(m.i(seer), 0).is_some();
    assert!(k);
    m.0.active = 1;
    let a = Action::Ability(seer, 0, id as i32);
    assert!(m.0.legal(1, a));
    m.0.act(1, a);
    let mut v = m.gy(0);
    v.sort();
    assert_eq!((v, m.gy(1).len()), (vec!["Cloudgoat Ranger", TRYGON], 0));
}

// ---- what is brought is looked through
#[test]
fn names_in_the_new_effects_are_checked() {
    let with = |r: &str| format!(r#"{{"oracle": {{"Test Beast": {{"cost": "{{G}}", "type": "Creature — Beast", "power": "1", "toughness": "1", "text": ""}}}}, "tokens": {{}}, "cards": {{"Test Beast": {r}}}}}"#);
    let bad = |r: &str| Db::check(&[("common".into(), std::fs::read_to_string("data/cards/common.json").unwrap())], &with(r)).unwrap();
    assert!(bad(r#"{"mutate": "{G}", "trig": [{"on": "mutates", "do": [{"do": "draw"}]}]}"#).is_empty());
    for r in [r#"{"mutate": "{G}", "trig": [{"on": "mutates", "do": [{"do": "token", "name": "No Such Token"}]}]}"#, r#"{"spell": [{"do": "draw"}], "or_modes": [[{"do": "token", "name": "No Such Token"}]]}"#,
        r#"{"trig": [{"on": "aimed", "f": "this", "do": [{"do": "aim_trick", "f": "creature", "fx": [{"do": "token", "name": "No Such Token"}]}]}]}"#, r#"{"quash": true, "adventure_half": ["No Such Half", "{G}"]}"#] {
        let b = bad(r);
        assert!(b.len() == 1 && b[0].1.contains("No Such"), "{r}: {b:?}");
    }
}
#[test]
fn games_of_ivy_with_a_pasted_deck_end() {
    let k = |s: &str| meets().decks.iter().position(|d| d.slug == s).unwrap();
    for seed in 0..12 {
        let mut g = Game::new(meets(), set(), &[k("ivy"), k("guest"), k("sai"), k("guest")], seed);
        g.mulligans();
        g.play();
        assert!(g.over, "{seed} never ends");
    }
}
