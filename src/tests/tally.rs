//! Tests of src/tally.rs, on cards as the converter writes them: `B` of blocks.rs sets up the table.
use super::blocks::B;
use crate::db::*;
use crate::game::*;

impl B {
    fn kind(&self, id: u32, k: &str) -> i32 { let m = self.at(id); self.0.kind_on(m, Counted::of(k)) }
    fn life(&self, p: usize) -> i32 { self.0.pl[p].life }
    fn castable(&mut self, n: &str, x: i32) -> bool {
        let c = self.c(n);
        self.0.pl[0].hand.push(c);
        let yes = self.0.legal(0, Action::Cast(From::Hand(self.0.pl[0].hand.len() - 1), x));
        self.0.pl[0].hand.pop();
        yes
    }
    fn usable(&self, id: u32, k: u8, x: i32) -> bool { self.0.legal(0, Action::Ability(id, k, x)) }
    fn ends(&mut self) { self.0.end_turn() }
}

// ---- the tests
/// A shield counter on up to three targets: with none, one and four creatures.
#[test]
fn shields_on_three() {
    for (have, want) in [(1, 1), (4, 3)] {
        let mut t = B::new();
        t.lands(0, "Plains", 2);
        let of: Vec<u32> = (0..have).map(|_| t.put(0, "Grizzly Bears")).collect();
        t.cast("Protection Magic", 0);
        assert_eq!(of.iter().map(|&i| t.kind(i, "shield")).sum::<i32>(), want);
        // it saves the creature once
        let i = of.into_iter().find(|&i| t.kind(i, "shield") == 1).unwrap();
        t.0.dmg_perm(t.0.idx(i).unwrap(), 9, &t.0.view(0));
        t.0.settle();
        assert!(t.there(i) && t.kind(i, "shield") == 0);
    }
}
/// Six stun counters as it enters: each untap takes one off instead.
#[test]
fn enters_stunned() {
    let mut t = B::new();
    let b = t.enters(0, "Baloth Prime");
    assert_eq!((t.kind(b, "stun"), t.at(b).tapped), (6, true));
    t.lands(0, "Mountain", 5);
    let land = t.0.bf.iter().find(|m| m.card == t.c("Mountain")).unwrap().id;
    t.act(b, 0, land as i32);
    assert_eq!((t.kind(b, "stun"), t.at(b).tapped, t.tokens(0, "Beast")), (5, true, 1));
}
/// Counters of a kind that means nothing in the rules: they lie apart, and what they are for looks at the creature that has them.
#[test]
fn slime() {
    let mut t = B::new();
    let own = t.put(0, "Grizzly Bears");
    let (bear, wurm) = (t.put(1, "Grizzly Bears"), t.put(1, "Craw Wurm"));
    let tox = t.put(0, "Toxrill, the Corrosive");
    t.ends();
    assert_eq!((t.kind(own, "slime"), t.kind(wurm, "slime"), t.pt(wurm), t.pt(bear)), (0, 1, (5, 3), (1, 1)));
    t.ends();
    // (the bear had two, and died with them)
    assert!(!t.there(bear));
    assert_eq!((t.pt(wurm), t.tokens(0, "Slug"), t.at(tox).charge), ((4, 2), 1, 0));
}
/// The counters of what leaves go on another permanent, all kinds of them; nothing happens to what had none.
#[test]
fn counters_handed_on() {
    let mut t = B::new();
    t.put(0, "Resourceful Defense");
    let (a, b) = (t.put(0, "Craw Wurm"), t.put(0, "Grizzly Bears"));
    t.kill(b);
    assert_eq!(t.kind(a, "+1/+1"), 0);
    let b = t.put(0, "Grizzly Bears");
    let i = t.0.idx(b).unwrap();
    for (k, n) in [("+1/+1", 2), ("shield", 1), ("flying", 1), ("slime", 3)] { t.0.put_kind(i, Counted::of(k), n, 0) }
    t.0.refresh();
    let i = t.0.idx(b).unwrap();
    t.0.leave(i, How::Bounce);
    t.0.settle();
    let of: Vec<i32> = ["+1/+1", "shield", "flying", "slime"].iter().map(|k| t.0.bf.iter().map(|m| t.0.kind_on(m, Counted::of(k))).sum()).collect();
    assert_eq!(of, [2, 1, 1, 3], "where the pilot likes them best, but all of them");
    let _ = a;
}
/// (Its counters) of a creature that dies itself.
#[test]
fn counters_of_the_dead() {
    let mut t = B::new();
    let c = t.put(0, "Essence Channeler");
    t.0.add_counters(t.0.idx(c).unwrap(), 3);
    t.kill(c);
    let c = t.put(0, "Essence Channeler");
    t.0.add_counters(t.0.idx(c).unwrap(), 3);
    let b = t.put(0, "Grizzly Bears");
    t.kill(c);
    assert_eq!(t.pt(b), (5, 5));
}
/// Any counters go from one creature to another.
#[test]
fn counters_moved() {
    let mut t = B::new();
    let a = t.put(0, "Grizzly Bears");
    t.0.add_counters(t.0.idx(a).unwrap(), 2);
    let e = t.enters(0, "Slippery Bogbonder");
    let on = if t.at(e).ckw & HEXPROOF != 0 { e } else { a };
    assert!(t.at(on).ckw & HEXPROOF != 0);
    assert_eq!(t.kind(a, "+1/+1") + t.kind(e, "+1/+1"), 2);
}
/// The last counter comes off: a card, and then it goes and gives life.
#[test]
fn the_last_hope() {
    let mut t = B::new();
    for _ in 0..2 { t.put(0, "Grizzly Bears"); }
    let d = t.enters(0, "Dawn of a New Age");
    assert_eq!(t.at(d).charge, 2);
    let life = t.life(0);
    t.ends();
    assert_eq!((t.at(d).charge, t.cards(), t.life(0)), (1, 1, life));
    t.0.active = 0;
    t.ends();
    assert_eq!((t.there(d), t.cards(), t.life(0)), (false, 2, life + 4));
}
/// (if it has three or more, they come off, and it untaps; the life gained isn't what came off)
#[test]
fn ribbons() {
    let mut t = B::new();
    let p = t.put(0, "Prize Pig");
    let tapped = |t: &mut B, n: i32| { let i = t.0.idx(p).unwrap(); t.0.bf[i].tapped = true; t.0.gain(0, n); t.0.settle(); (t.at(p).tapped, t.at(p).charge) };
    assert_eq!(tapped(&mut t, 2), (true, 2));
    assert_eq!(tapped(&mut t, 1), (false, 0));
}
/// Prices at their exact limits.
#[test]
fn prices_with_counters() {
    let mut t = B::new();
    let d = t.put(0, "Devoted Druid");
    t.at(d);
    let i = t.0.idx(d).unwrap();
    t.0.add_counters(i, 1);
    t.0.bf[i].tapped = true;
    t.act(d, 0, 0);
    assert_eq!((t.at(d).tapped, t.pt(d)), (false, (0, 2)));
    let mut t = B::new();
    let spider = t.put(0, "Iron Spider, Stark Upgrade");
    t.lands(0, "Mountain", 2);
    let b = t.put(0, "Grizzly Bears");
    t.0.add_counters(t.0.idx(b).unwrap(), 5);
    let s = t.put(0, "Mind Stone");
    t.0.add_counters(t.0.idx(spider).unwrap(), 1);
    assert!(!t.usable(spider, 1, 0), "only one on artifacts");
    t.0.add_counters(t.0.idx(s).unwrap(), 1);
    t.act(spider, 1, 0);
    assert_eq!((t.cards(), t.kind(b, "+1/+1"), t.kind(s, "+1/+1") + t.kind(spider, "+1/+1")), (1, 5, 0));
}
/// A counter of any kind, from the permanent that misses it least.
#[test]
fn any_counter_as_a_price() {
    let mut t = B::new();
    let c = t.put(0, "Power Conduit");
    let b = t.put(0, "Grizzly Bears");
    assert!(!t.usable(c, 0, 0));
    let i = t.0.idx(b).unwrap();
    t.0.put_kind(i, Counted::of("stun"), 1, 0);
    t.act(c, 0, 0);
    assert_eq!(t.kind(b, "stun"), 0);
}
/// X loyalty counters: none, and as many as there are.
#[test]
fn loyalty_x() {
    let mut t = B::new();
    let u = t.put(0, "Ugin, the Spirit Dragon");
    let (bear, giant) = (t.put(1, "Grizzly Bears"), t.put(1, "Hill Giant"));
    assert!(t.usable(u, 1, 0) && t.usable(u, 1, 7) && !t.usable(u, 1, 8));
    t.act(u, 1, 2);
    assert_eq!((t.at(u).charge, t.there(bear), t.there(giant), t.usable(u, 0, 0)), (5, false, true, false));
}
/// (Unless that player discards a card), with and without one.
#[test]
fn unless_they_pay() {
    let mut t = B::new();
    t.put(1, "Painful Quandary");
    t.lands(0, "Mountain", 4);
    let life = t.life(0);
    t.cast("Hill Giant", 0);
    assert_eq!(t.life(0), life - 5, "nothing to discard");
    let mut t = B::new();
    t.put(1, "Painful Quandary");
    t.lands(0, "Mountain", 4);
    t.0.pl[0].life = 5;
    t.hand("Swamp");
    t.cast("Hill Giant", 0);
    assert_eq!((t.life(0), t.cards()), (5, 0));
}
/// (You may discard a card. If you do): not without one.
#[test]
fn if_you_do() {
    let mut t = B::new();
    t.lands(0, "Mountain", 2);
    t.cast("Abandon Attachments", 0);
    assert_eq!(t.cards(), 0);
    let mut t = B::new();
    t.lands(0, "Mountain", 2);
    for _ in 0..3 { t.hand("Mountain"); }
    t.0.pl[0].land_drops = 0;
    t.cast("Abandon Attachments", 0);
    assert_eq!(t.cards(), 4);
}
/// A land that wants another permanent tapped, or goes.
#[test]
fn tap_or_go() {
    let mut t = B::new();
    let b = t.enters(0, "Command Bridge");
    assert!(!t.there(b), "it is tapped itself");
    let m = t.put(0, "Mountain");
    let b = t.enters(0, "Command Bridge");
    assert!(t.there(b) && t.at(m).tapped);
}
/// Sacrifice a creature, or pay more: each at its limit.
#[test]
fn a_price_or_mana() {
    let mut t = B::new();
    t.put(1, "Craw Wurm");
    t.lands(0, "Swamp", 1);
    assert!(!t.castable("Eaten Alive", 0) && !t.castable("Eaten Alive", 1));
    let b = t.put(0, "Grizzly Bears");
    assert!(t.castable("Eaten Alive", 0) && !t.castable("Eaten Alive", 1));
    t.lands(0, "Swamp", 4);
    assert!(t.castable("Eaten Alive", 1));
    t.cast("Eaten Alive", 1);
    assert_eq!((t.there(b), t.n(1, "Craw Wurm")), (true, 0));
    t.put(1, "Craw Wurm");
    let mut u = B::new();
    u.lands(0, "Swamp", 1);
    u.put(1, "Craw Wurm");
    let b = u.put(0, "Grizzly Bears");
    u.cast("Eaten Alive", 0);
    assert_eq!((u.there(b), u.n(1, "Craw Wurm")), (false, 0));
}
/// X, and an artifact sacrificed: the one that is worth least, and it isn't X.
#[test]
fn x_and_a_sacrifice() {
    let mut t = B::new();
    t.lands(0, "Island", 5);
    assert!(!t.castable("Reshape", 1));
    let s = t.put(0, "Bonesplitter");
    let n = t.0.bf.len();
    t.cast("Reshape", 2);
    let new = t.0.bf.iter().max_by_key(|m| m.id).unwrap();
    assert!(!t.there(s) && t.0.bf.len() == n && t.0.def(new.card).types & ARTIFACT != 0 && (1..=2).contains(&t.0.def(new.card).mv), "{} {} {n}", t.0.def(new.card).name, t.0.bf.len());
}
/// Life as a part of the price: not the last of it.
#[test]
fn a_spell_for_life() {
    for (life, ok) in [(3, false), (4, true)] {
        let mut t = B::new();
        t.0.pl[0].life = life;
        let o = t.put(0, "Treasonous Ogre");
        assert_eq!(t.usable(o, 0, 0), ok);
        if ok { t.act(o, 0, 0); assert_eq!((t.life(0), t.0.pl[0].pool[3]), (1, 1)) }
    }
}
/// Abilities that cost less, but never nothing.
#[test]
fn cheaper_abilities() {
    let mut t = B::new();
    let u = t.put(0, "Fain, the Broker");
    t.lands(0, "Swamp", 2);
    let last = t.0.def(t.c("Fain, the Broker")).r.act.len() as u8 - 1;
    assert!(!t.usable(u, last, 0));
    t.put(0, "Training Grounds");
    assert!(t.usable(u, last, 0));
    // (worth something to the pilot as long as there is such an ability)
    let worth = t.0.thrift_value(0);
    let i = t.0.idx(u).unwrap();
    t.0.bf[i].blank = true;
    assert!(worth > 1.0 && t.0.thrift_value(0) < worth);
    t.0.bf[i].blank = false;
    t.put(0, "Heartstone");
    let cost = t.0.act_cost(0, &t.0.def(t.c("Fain, the Broker")).r.act[last as usize], t.0.view(t.0.idx(u).unwrap()), 0);
    assert_eq!((cost.g, cost.c[2]), (0, 1));
    // (Equip is an ability of the Equipment)
    let mut t = B::new();
    let (e, b) = (t.put(0, "Bonesplitter"), t.put(0, "Grizzly Bears"));
    t.put(0, "Forensic Gadgeteer");
    assert!(!t.0.legal(0, Action::Equip(e, b)), "one mana at least");
    t.lands(0, "Swamp", 1);
    assert!(t.0.legal(0, Action::Equip(e, b)));
}
/// Only once, and cheaper in the turn it entered.
#[test]
fn once_for_all() {
    let mut t = B::new();
    let w = t.put(0, "Bitter Work");
    t.lands(0, "Mountain", 9);
    t.act(w, 0, 0);
    assert!(!t.usable(w, 0, 0));
    t.0.turn += 4;
    t.my_upkeep();
    assert!(!t.usable(w, 0, 0));
    let mut t = B::new();
    let s = t.put(0, "Serpent Specialist");
    let cost = |t: &B| { let c = t.0.act_cost(0, &t.0.def(t.c("Serpent Specialist")).r.act[0], t.0.view(t.0.idx(s).unwrap()), 0); (c.g, c.c[4]) };
    assert_eq!(cost(&t), (3, 1));
    let i = t.0.idx(s).unwrap();
    t.0.bf[i].born = t.0.turn;
    assert_eq!(cost(&t), (3, 0));
}
/// A land creature for good: another turn makes it bigger, and it comes back when it dies.
#[test]
fn earthbent() {
    let mut t = B::new();
    t.lands(0, "Forest", 4);
    t.put(0, "Treasonous Ogre");
    t.lands(0, "Mountain", 4);
    t.0.pl[0].pool = [0, 0, 0, 0, 4, 0];
    t.cast("Earthbending Lesson", 0);
    let l = t.0.bf.iter().find(|m| m.rooted.is_some()).unwrap().id;
    assert_eq!((t.pt(l), t.at(l).kw & HASTE != 0, t.at(l).types & (LAND | CREATURE)), ((4, 4), true, LAND | CREATURE));
    t.0.pl[0].pool = [0, 0, 0, 0, 4, 0];
    t.cast("Earthbending Lesson", 0);
    let bent: Vec<i32> = t.0.bf.iter().filter(|m| m.rooted.is_some()).map(|m| m.p).collect();
    assert_eq!(bent.iter().sum::<i32>(), 8);
    let (n, name) = (t.0.bf.len(), t.at(l).card);
    t.kill(l);
    assert_eq!((t.there(l), t.0.bf.len()), (false, n));
    let new = t.0.bf.last().unwrap();
    assert_eq!((new.card, new.tapped, new.types & CREATURE, new.rooted), (name, true, 0, None));
}
/// Exiled creatures, and an Incubator with a counter for each that turns into a creature of that size.
#[test]
fn incubated() {
    let mut t = B::new();
    for _ in 0..3 { t.put(1, "Grizzly Bears"); }
    t.0.pl[0].pool = [2, 0, 0, 3, 0, 0];
    t.cast("Sunfall", 0);
    let k = t.0.bf.iter().find(|m| m.card == t.c("Incubator")).unwrap().id;
    assert_eq!((t.kind(k, "+1/+1"), t.at(k).types & CREATURE), (3, 0));
    t.0.pl[0].pool = [0, 0, 0, 2, 0, 0];
    t.act(k, 0, 0);
    assert_eq!((t.pt(k), t.at(k).types & CREATURE), ((3, 3), CREATURE));
}
/// The +1/+1 counters go to another artifact creature, if there is one.
#[test]
fn modular() {
    let mut t = B::new();
    let r = t.enters(0, "Arcbound Ravager");
    let s = t.put(0, "Mind Stone");
    t.act(r, 0, s as i32);
    assert_eq!(t.pt(r), (2, 2));
    t.put(0, "Grizzly Bears");
    let m = t.put(0, "Millikin");
    t.kill(r);
    assert_eq!(t.kind(m, "+1/+1"), 2);
}
/// Devour: what is worth less than its counters, for a card that counts them.
#[test]
fn devours_tokens() {
    let mut t = B::new();
    let wurm = t.put(0, "Craw Wurm");
    t.lands(0, "Swamp", 1);
    for _ in 0..3 { t.put(0, "Saproling 1/1"); }
    let m = t.enters(0, "Mycoloth");
    assert_eq!((t.pt(m), t.there(wurm), t.tokens(0, "Saproling")), ((10, 10), true, 0));
}
/// The token of a card that was exiled from the graveyard: 4/4, black, a Zombie besides.
#[test]
fn eternal() {
    let mut t = B::new();
    t.grave(0, "Adorned Pouncer"); t.grave(0, "Craw Wurm");
    t.0.pl[0].pool = [5, 0, 0, 0, 0, 0];
    assert!(t.0.legal(0, Action::GyAbility(0, 0)));
    t.0.act(0, Action::GyAbility(0, 0));
    let m = t.0.bf.iter().find(|m| m.card == t.c("Adorned Pouncer")).unwrap().id;
    let v = t.0.view(t.0.idx(m).unwrap());
    assert_eq!((t.pt(m), v.colors, v.token, v.subs & t.0.db.sub_bit("Zombie") != 0, t.0.pl[0].gy.len()), ((4, 4), 4, true, true, 1));
}
/// Exile a white card instead of the mana: not the card itself.
#[test]
fn evoked_for_a_card() {
    let mut t = B::new();
    t.put(1, "Craw Wurm");
    assert!(!t.castable("Solitude", 1));
    t.hand("Mountain");
    assert!(!t.castable("Solitude", 1));
    t.hand("Protection Magic");
    assert!(t.castable("Solitude", 1));
    t.cast("Solitude", 1);
    assert_eq!((t.n(1, "Craw Wurm"), t.n(0, "Solitude"), t.cards()), (0, 0, 1));
}

// ---- mana
/// {5}, {T}: five mana of any colours: worth it for the colours only, and for nothing if the five aren't there.
#[test]
fn a_land_that_costs_mana() {
    let mut t = B::new();
    t.put(0, "Cascading Cataracts");
    t.lands(0, "Mountain", 4);
    assert!(t.pays("{4}{R}") && !t.pays("{W}") && !t.pays("{5}{R}"));
    t.lands(0, "Mountain", 1);
    assert!(t.pays("{W}{W}{B}{B}{R}") && !t.pays("{W}{W}{B}{B}{R}{R}"));
    let mut t = B::new();
    t.put(0, "Magus of the Coffers");
    t.lands(0, "Swamp", 2);
    assert!(t.pays("{B}{B}") && !t.pays("{3}"));
    t.lands(0, "Swamp", 3);
    assert!(t.pays("{8}") && !t.pays("{9}"));
}
/// The exact search against trying every order by hand.
#[test]
fn costly_mana_is_planned_exactly() {
    // (what it makes by itself; for a price: how much, what, how many)
    #[derive(Clone, Copy)]
    struct S(u8, i32, i32, u8);
    fn can(pool: [i32; 6], left: &[S], want: &[i32; 6]) -> bool {
        let short = |p: &[i32; 6]| { let mut p = *p; for c in 0..5 { p[c] -= want[c]; if p[c] < 0 { return true } } p.iter().sum::<i32>() < want[5] };
        if !short(&pool) { return true }
        for k in 0..left.len() {
            let mut rest = left.to_vec();
            let s = rest.remove(k);
            if s.0 != 0 { for c in (0..6).filter(|c| s.0 >> c & 1 == 1) { let mut p = pool; p[c] += 1; if can(p, &rest, want) { return true } } }
            if s.1 == 0 { continue }
            fn ways(pool: [i32; 6], n: i32, at: usize, out: &mut Vec<[i32; 6]>) { if n == 0 { out.push(pool); return } if at > 5 { return } for k in 0..=n.min(pool[at]) { let mut p = pool; p[at] -= k; ways(p, n - k, at + 1, out) } }
            let mut paid = vec![];
            ways(pool, s.1, 0, &mut paid);
            fn adds(pool: [i32; 6], n: i32, mask: u8, from: usize, out: &mut Vec<[i32; 6]>) { if n == 0 { out.push(pool); return } for c in (from..6).filter(|c| mask >> c & 1 == 1) { let mut p = pool; p[c] += 1; adds(p, n - 1, mask, c, out) } }
            for p in paid { let mut o = vec![]; adds(p, s.2, s.3, 0, &mut o); if o.into_iter().any(|p| can(p, &rest, want)) { return true } }
        }
        false
    }
    // (the deck of these tests is white, black and red)
    let kinds: [(&str, S); 6] = [("Swamp", S(4, 0, 0, 0)), ("Mountain", S(8, 0, 0, 0)), ("Cascading Cataracts", S(32, 5, 5, 13)), ("Crypt of Agadeem", S(4, 2, 3, 4)), ("Mind Stone", S(32, 0, 0, 0)), ("Magus of the Coffers", S(0, 2, 2, 4))];
    let mut rng = Rng(5);
    let mut yes = 0;
    for _ in 0..250 {
        let mut t = B::new();
        for _ in 0..3 { t.grave(0, "Vampire Nighthawk"); }
        let mut all = vec![];
        for _ in 0..2 { t.put(0, "Swamp"); all.push(kinds[0].1) }
        for _ in 0..1 + rng.below(4) { let k = 1 + rng.below(5); if k == 5 && all.iter().any(|s| s.0 == 0) { continue } t.put(0, kinds[k].0); all.push(kinds[k].1); }
        let want = [rng.below(3) as i32, 0, rng.below(4) as i32, rng.below(3) as i32, 0, rng.below(4) as i32];
        let cost = Cost { c: [want[0] as u8, 0, want[2] as u8, want[3] as u8, 0], g: want[5] as u8, ..Cost::default() };
        let (is, should) = (t.0.can_pay(0, &cost, None, 0), can([0; 6], &all, &want));
        assert_eq!(is, should, "{want:?} from {:?}", t.0.bf.iter().filter(|m| m.ctrl == 0).map(|m| &t.0.def(m.card).name).collect::<Vec<_>>());
        yes += should as i32;
    }
    assert!((30..210).contains(&yes), "{yes}");
}
/// What using it does besides: life for its player, for the others (only for its colours), a card milled, the last counter.
#[test]
fn mana_with_an_effect() {
    let mut t = B::new();
    t.put(0, "Pristine Talisman");
    let life = t.life(0);
    t.cast("Bonesplitter", 0);
    assert_eq!(t.life(0), life + 1);
    let mut t = B::new();
    let g = t.put(0, "Grove of the Burnwillows");
    let life = t.life(1);
    t.cast("Bonesplitter", 0);
    assert_eq!((t.life(1), t.at(g).tapped), (life, true));
    let i = t.0.idx(g).unwrap();
    t.0.bf[i].tapped = false;
    t.0.pay(0, &B::cost("{R}"), None, 0);
    assert_eq!((t.life(1), t.life(3), t.life(0)), (life + 1, life + 1, 40));
    let mut t = B::new();
    t.put(0, "Millikin");
    let n = t.0.pl[0].library.len();
    t.cast("Bonesplitter", 0);
    assert_eq!((t.0.pl[0].library.len(), t.0.pl[0].gy.len()), (n - 1, 1));
    let mut t = B::new();
    let m = t.put(0, "Gemstone Mine");
    for left in [2, 1, 0] {
        let i = t.0.idx(m).unwrap();
        t.0.bf[i].tapped = false;
        t.0.pay(0, &B::cost("{W}"), None, 0);
        assert_eq!(t.0.idx(m).map_or(0, |i| t.0.bf[i].charge), left);
    }
    assert!(!t.there(m));
}
/// Mana only for artifacts or abilities; an ability lent to lands, for instants and sorceries only.
#[test]
fn mana_for_some_things() {
    let mut t = B::new();
    let c = t.c("Cityscape Leveler");
    let _ = c;
    t.put(0, "Powerstone"); t.put(0, "Powerstone");
    let v = |t: &B, n: &str| t.0.card_view(t.c(n), 0);
    assert!(t.0.can_pay(0, &B::cost("{2}"), Some(&v(&t, "Mind Stone")), 0) && !t.0.can_pay(0, &B::cost("{2}"), Some(&v(&t, "Grizzly Bears")), 0) && t.pays("{2}"));
    let mut t = B::new();
    t.lands(0, "Mountain", 1);
    t.put(0, "Resonating Lute");
    assert!(t.0.can_pay(0, &B::cost("{W}{W}"), Some(&v(&t, "Protection Magic")), 0) && !t.0.can_pay(0, &B::cost("{W}{B}"), Some(&v(&t, "Protection Magic")), 0));
    assert!(!t.0.can_pay(0, &B::cost("{2}"), Some(&v(&t, "Grizzly Bears")), 0) && !t.pays("{2}"));
}
/// It stays while the turn lasts.
#[test]
fn mana_that_stays() {
    let mut t = B::new();
    let v = t.put(0, "Savage Ventmaw");
    t.hit(&[(v, 1)]);
    assert_eq!(t.0.pl[0].pool, [0, 0, 0, 3, 3, 0]);
    t.0.pay(0, &B::cost("{R}{R}{G}"), None, 0);
    assert_eq!((t.0.pl[0].pool, t.0.pl[0].pool_keeps), ([0, 0, 0, 1, 2, 0], [0, 0, 0, 1, 2, 0]));
}
/// The chosen colour.
#[test]
fn a_colour_chosen() {
    let mut t = B::new();
    t.hand("Protection Magic");
    let h = t.enters(0, "Coldsteel Heart");
    let i = t.0.idx(h).unwrap();
    t.0.bf[i].tapped = false;
    assert_eq!(["{W}", "{U}", "{B}", "{R}", "{G}"].iter().filter(|c| t.pays(c)).count(), 1);
}
/// A power-up in the turn it came in: a hybrid symbol of its own cost takes off the same one.
#[test]
fn power_up_with_hybrids() {
    let mut t = B::new();
    let b = t.put(0, "Brawn, Amadeus Cho");
    let i = t.0.idx(b).unwrap();
    let v = t.0.view(i);
    t.0.bf[i].born = t.0.turn;
    let k = t.0.newly(&v, B::cost("{4}{G/U}"));
    assert_eq!((k.g, k.h.1, k.mv()), (3, 0, 3));
    let k = t.0.newly(&v, B::cost("{4}{G}"));
    assert_eq!((k.g, k.c[4]), (3, 0));
    t.0.bf[i].born = t.0.turn - 1;
    assert_eq!(t.0.newly(&v, B::cost("{4}{G/U}")).mv(), 5);
}
/// Incubate X for the spell that was cast, not for the token.
#[test]
fn incubate_for_the_spell() {
    let mut t = B::new();
    t.lands(0, "Plains", 4);
    t.put(0, "Chrome Host Seedshark");
    t.cast("Protection Magic", 0);
    t.0.settle();
    let n = t.0.def(t.c("Protection Magic")).cost.mv();
    assert_eq!(t.0.bf.iter().filter(|m| m.card == t.c("Incubator")).map(|m| m.counters).collect::<Vec<_>>(), [n as i32]);
}
/// What was sacrificed isn't what the counter goes on.
#[test]
fn the_chosen_creature_stays_chosen() {
    let mut t = B::new();
    let v = t.put(0, "Vengeful Villagers");
    let r = t.put(0, "Treasure");
    let g = t.put(1, "Hill Giant");
    let card = t.c("Vengeful Villagers");
    let e = &t.0.def(card).r.trig[0].fx;
    let v = t.0.view(t.0.idx(v).unwrap());
    let mut c = t.0.ctx(0, v);
    let Fx::Aim { fx, .. } = &e[0] else { panic!() };
    let Fx::Pays { price, keep, .. } = &fx[1] else { panic!() };
    c.it = t.0.view(t.0.idx(g).unwrap());
    assert!(*keep && t.0.meets(0, price, *keep, &mut c) && !t.there(r) && c.it.id == g);
}
/// Mana that costs more than it makes is no debt.
#[test]
fn a_toll_is_no_debt() {
    let mut t = B::new();
    t.put(0, "Celestial Prism");
    t.put(0, "Celestial Prism");
    assert_eq!(t.0.mana_available(0), 0);
    t.lands(0, "Mountain", 3);
    assert_eq!(t.0.mana_available(0), 3);
    assert!(t.pays("{W}{R}") && !t.pays("{W}{W}") && !t.pays("{W}{R}{R}"));
}
/// Each part of a price has its own permanents: the only Treasure can't be both the mana and the sacrifice, nor X of them for {B} and X.
#[test]
fn price_and_mana_apart() {
    let mut t = B::new();
    t.put(0, "Treasure");
    let wurm = t.put(1, "Craw Wurm");
    assert!(!t.castable("Annihilating Glare", 0));
    t.put(0, "Treasure");
    assert!(t.castable("Annihilating Glare", 0));
    t.cast("Annihilating Glare", 0);
    assert_eq!((t.there(wurm), t.n(0, "Treasure")), (false, 0));
    let mut t = B::new();
    t.lands(0, "Island", 2);
    t.put(0, "Treasure");
    assert!(t.castable("Reshape", 0) && !t.castable("Reshape", 1));
    for (treasures, swamps, most) in [(1, 0, 0), (2, 0, 1), (2, 1, 2)] {
        let mut t = B::new();
        let h = t.put(0, "Grim Hireling");
        t.put(1, "Craw Wurm");
        t.lands(0, "Swamp", swamps);
        for _ in 0..treasures { t.put(0, "Treasure"); }
        assert_eq!((1..4).filter(|&x| t.usable(h, 0, x)).count(), most);
        if most > 0 { t.act(h, 0, most as i32); assert_eq!(t.n(0, "Treasure"), 0) }
    }
    let mut t = B::new();
    let h = t.put(0, "Ruthless Technomancer");
    for n in ["Craw Wurm", "Llanowar Elves"] { t.grave(0, n) }
    for _ in 0..4 { t.put(0, "Treasure"); }
    assert_eq!([1, 2, 4].map(|x| t.usable(h, 0, x)), [true, false, false]);
}
/// A spell isn't the card that is discarded for it.
#[test]
fn not_its_own_discard() {
    let mut t = B::new();
    t.lands(0, "Mountain", 1);
    t.lands(0, "Forest", 1);
    t.put(0, "Craw Wurm");
    t.put(1, "Craw Wurm");
    assert!(!t.castable("Lightning Axe", 0) && !t.castable("Surge of Strength", 0));
    t.hand("Forest");
    assert!(t.castable("Lightning Axe", 0) && !t.castable("Surge of Strength", 0), "a land is a card, but neither red nor green");
    t.hand("Grizzly Bears");
    assert!(t.castable("Surge of Strength", 0));
}
/// A Swamp and a Forest to sacrifice: two lands, whichever is both.
#[test]
fn two_lands_for_two() {
    for (lands, want) in [(&["Overgrown Tomb"][..], false), (&["Swamp", "Swamp"], false), (&["Overgrown Tomb", "Forest"], true), (&["Overgrown Tomb", "Swamp"], true), (&["Overgrown Tomb", "Overgrown Tomb"], true)] {
        let mut t = B::new();
        t.grave(0, "Jarad, Golgari Lich Lord");
        for l in lands { t.put(0, l); }
        let a = Action::GyAbility(0, 1);
        assert_eq!(t.0.legal(0, a), want, "{lands:?}");
        if want { t.0.act(0, a); assert_eq!((t.0.bf.len(), t.cards(), t.0.pl[0].gy.len()), (0, 1, 2)) }
    }
}
/// An additional cost is paid for a free spell, too, or it isn't cast.
#[test]
fn free_but_not_for_nothing() {
    for (n, dies) in [(0, false), (1, true)] {
        let mut t = B::new();
        let wurm = t.put(1, "Craw Wurm");
        for _ in 0..n { t.put(0, "Clue"); }
        let c = t.c("Annihilating Glare");
        t.0.cast_free(0, c, 0, After::Graveyard, false, false);
        t.0.settle();
        assert_eq!((t.there(wurm), t.n(0, "Clue")), (!dies, 0));
    }
}
/// Life for mana is paid whatever the mana is for, once for each land, and has to be there.
#[test]
fn life_for_mana() {
    for (l, k) in [("Ancient Tomb", 2), ("Boseiju, Who Shelters All", 2), ("Hall of the Bandit Lord", 3)] {
        let mut t = B::new();
        t.put(0, l);
        t.cast("Sol Ring", 0);
        assert_eq!(t.life(0), 40 - k, "{l}");
        let mut t = B::new();
        t.put(0, l);
        for (life, want) in [(k, false), (k + 1, true)] { t.0.pl[0].life = life; assert_eq!(t.castable("Sol Ring", 0), want, "{l} at {life}") }
    }
    let mut t = B::new();
    t.lands(0, "Ancient Tomb", 2);
    for (life, want) in [(4, false), (5, true)] { t.0.pl[0].life = life; assert_eq!(t.pays("{4}"), want) }
    // (a land that makes {C} for nothing)
    let mut t = B::new();
    t.put(0, "Tarnished Citadel");
    t.0.pl[0].life = 3;
    assert!(t.pays("{1}") && !t.pays("{W}"));
}
/// Mana for some spells only stays that when there is some left.
#[test]
fn left_over_for_the_same() {
    let mut t = B::new();
    t.put(0, "Resonating Lute");
    t.lands(0, "Mountain", 1);
    for left in [1, 0] {
        t.cast("Shock", 0);
        assert!(!t.castable("Sol Ring", 0));
        assert_eq!(t.0.pl[0].tied.len(), left);
    }
    assert!(!t.castable("Shock", 0));
    t.0.end_turn();
    assert!(t.0.pl[0].tied.is_empty());
}
/// One mana of each colour is just that, also from a land with another ability.
#[test]
fn one_of_each() {
    let mut t = B::new();
    t.lands(0, "Mountain", 5);
    t.put(0, "Crystal Quarry");
    for (c, want) in [("{W}{W}", false), ("{W}{U}{B}{R}{G}", true), ("{W}{U}{1}", true), ("{6}", true), ("{7}", false)] { assert_eq!(t.pays(c), want, "{c}") }
}
/// What is used up for its mana lies in the graveyard, and only the ability that is used is paid for.
#[test]
fn used_up() {
    let mut t = B::new();
    t.put(1, "Grizzly Bears");
    let k = t.put(0, "Gemstone Mine");
    let i = t.0.idx(k).unwrap();
    t.0.bf[i].charge = 1;
    t.cast("Shock", 0);
    assert!(!t.there(k) && t.0.pl[0].gy.contains(&t.c("Gemstone Mine")));
    // ({C}, or {C}{C} for good)
    for (c, stays) in [("Sol Ring", true), ("Mind Stone", false)] {
        let mut t = B::new();
        let v = t.put(0, "Crystal Vein");
        t.cast(c, 0);
        assert_eq!((t.there(v), t.0.pl[0].gy.len(), t.0.pl[0].pool), (stays, !stays as usize, [0; 6]));
    }
    // ({C}, or a colour with the help of a creature)
    let mut t = B::new();
    let bear = t.put(0, "Grizzly Bears");
    t.put(0, "Survivors' Encampment");
    t.cast("Sol Ring", 0);
    assert!(!t.at(bear).tapped);
    // (an ability from elsewhere takes no counter from the land)
    let mut t = B::new();
    let bog = t.put(0, "Peat Bog");
    let had = t.at(bog).charge;
    t.enters(0, "Weirding Wood");
    t.cast("Mind Stone", 0);
    assert!(t.at(bog).tapped);
    assert_eq!(t.at(bog).charge, had);
    // (one card can't be milled twice)
    let mut t = B::new();
    for _ in 0..2 { t.put(0, "Millikin"); }
    t.0.pl[0].library.truncate(1);
    assert!(t.pays("{1}") && !t.pays("{2}"));
}
/// Proliferate: every kind of counter, on an opponent's permanent those that serve this player.
#[test]
fn proliferates_all() {
    let mut t = B::new();
    let (own, theirs, plain) = (t.put(0, "Craw Wurm"), t.put(1, "Craw Wurm"), t.put(1, "Colossal Dreadmaw"));
    t.put(0, "Toxrill, the Corrosive");
    for (id, k) in [(own, "oil"), (own, "shield"), (theirs, "slime"), (plain, "oil"), (plain, "shield")] { let i = t.0.idx(id).unwrap(); t.0.put_kind(i, Counted::of(k), 1, 0) }
    let b = t.put(0, "Karn's Bastion");
    t.lands(0, "Mountain", 4);
    t.act(b, 0, 0);
    assert_eq!((t.kind(own, "oil"), t.kind(own, "shield"), t.kind(theirs, "slime"), t.kind(plain, "oil"), t.kind(plain, "shield")), (2, 2, 2, 1, 1));
}
/// For each counter on it: of whatever kind.
#[test]
fn all_counters_count() {
    let mut t = B::new();
    let d = t.put(0, "Twitching Doll");
    for (k, n) in [("nest", 2), ("+1/+1", 3)] { let i = t.0.idx(d).unwrap(); t.0.put_kind(i, Counted::of(k), n, 0) }
    t.act(d, 0, 0);
    assert_eq!(t.tokens(0, "Spider"), 5);
}
/// An earthbent land comes back to whoever earthbent it, at once also from an exile that would end, and untapped if a flicker returns it.
#[test]
fn earthbent_and_taken() {
    let bent = || { let mut t = B::new(); t.lands(0, "Forest", 1); let b = t.enters(0, "Badgermole"); let i = t.0.idx(b).unwrap(); t.0.bf.remove(i); t.0.refresh(); let l = t.0.bf[0].id; (t, l) };
    let (mut t, l) = bent();
    let i = t.0.idx(l).unwrap();
    t.0.take_control(i, 1);
    t.kill(l);
    assert_eq!((t.n(0, "Forest"), t.n(1, "Forest")), (1, 0));
    let (mut t, _) = bent();
    t.0.active = 1;
    let h = t.enters(1, "Banisher Priest");
    assert_eq!((t.n(0, "Forest"), t.0.bf.iter().filter(|m| m.tapped).count()), (1, 1));
    t.kill(h);
    assert_eq!((t.n(0, "Forest"), t.0.bf.len()), (1, 1));
    let (mut t, _) = bent();
    t.lands(0, "Plains", 1);
    t.cast("Cloudshift", 0);
    let f = t.c("Forest");
    assert_eq!(t.0.bf.iter().filter(|m| m.card == f).map(|m| (m.tapped, m.types & CREATURE)).collect::<Vec<_>>(), [(false, 0)]);
}
/// Those counters off and transformed is one question: the pilot turns Primal Amulet over. The mana that stays for a turn goes with it.
#[test]
fn turned_over() {
    let mut t = B::new();
    let k = t.put(0, "Primal Amulet");
    let i = t.0.idx(k).unwrap();
    t.0.put_kind(i, Counted::of("charge"), 3, 0);
    t.lands(0, "Mountain", 1);
    t.cast("Shock", 0);
    assert_eq!((t.0.def(t.at(k).card).name.as_str(), t.at(k).charge), ("Primal Wellspring", 0));
    let mut t = B::new();
    let v = t.put(0, "Savage Ventmaw");
    t.hit(&[(v, 1)]);
    assert_eq!(t.0.pl[0].pool, [0, 0, 0, 3, 3, 0]);
    t.ends();
    assert_eq!(t.0.pl[0].pool, [0; 6]);
}
