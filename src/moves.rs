//! Targets, moves between zones, choices: one move with all its parts in place of pairs of zones, cards and players chosen into a set.
//! Step 3 of the plan in CLAUDE.md ("Covering more cards"). A child module of game.rs. Its variants of `Fx`, `Num`, `Cond` and `Ev`,
//! its fields and its arms go to the lines marked `// --- moves` in db.rs and game.rs, one arm for all of its effects (`=> self.apply_moves(fx, c)`).
//! Tests: src/tests/moves.rs; converter: the class in tools/forge_moves.py.
use super::*;
use crate::db::{Goal, Span, Zones, F, More};
use crate::human::{or_none, yes_no, Pick};
use super::blocks::NOTHING;
use crate::say;

const GRAVE: u8 = Zones::GRAVEYARD;
const HAND: u8 = Zones::HAND;
const EXILE: u8 = Zones::EXILE;
const LIBRARY: u8 = Zones::LIBRARY;
/// The cards that are being looked at (`Game::seen`)
const SEEN: u8 = 16;
const KEPT: u8 = Zones::KEPT;
/// A card somewhere else than on the battlefield: whose zone, which one, which card.
type Held = (u8, u8, CardId);
/// How many different cards the pilot tries.
const FEW: usize = 6;

/// How a card arrives (the parts of `Fx::Move`).
struct Shift<'a> {
    to: Goal,
    theirs: bool,
    tapped: bool,
    haste: bool,
    attacking: bool,
    counters: Option<&'a Num>,
    until: Option<How>,
    finality: bool,
}
fn zone_word(z: u8) -> &'static str { match z { GRAVE => "graveyard", HAND => "hand", LIBRARY | SEEN => "library", _ => "exile" } }
fn goal_words(to: Goal) -> &'static str {
    match to {
        Goal::Battlefield => "Put onto the battlefield",
        Goal::Hand => "Put into its owner's hand",
        Goal::Exile | Goal::Kept => "Exile",
        Goal::Graveyard => "Put into the graveyard",
        Goal::Discard => "Discard",
        Goal::Top => "Put on top of the library",
        Goal::Bottom => "Put on the bottom of the library",
        Goal::Shuffle => "Shuffle into the library",
        Goal::Third => "Put third from the top of the library",
        Goal::Stay => "Choose",
    }
}

impl Game {
    /// The cards in these zones of these players.
    fn held(&self, from: Zones, whose: &[u8], src: u32) -> Vec<Held> {
        let mut out: Vec<Held> = vec![];
        if from.0 & KEPT != 0 {
            let all = self.idx(src).map(|i| &self.bf[i].kept).or(self.was_kept.iter().rev().find(|x| x.0 == src && src != 0).map(|x| &x.1));
            out.extend(all.into_iter().flatten().filter(|x| whose.contains(&x.1)).map(|x| (x.1, KEPT, x.0)));
        }
        if from.0 & SEEN != 0 { out.extend(self.seen.iter().rev().filter(|x| whose.contains(&x.0)).map(|x| (x.0, SEEN, x.1))) }
        for &q in whose {
            let p = &self.pl[q as usize];
            if from.0 & GRAVE != 0 { out.extend(p.gy.iter().map(|&k| (q, GRAVE, k))) }
            if from.0 & HAND != 0 { out.extend(p.hand.iter().map(|&k| (q, HAND, k))) }
            if from.0 & LIBRARY != 0 { out.extend(p.library.iter().map(|&k| (q, LIBRARY, k))) }
        }
        if from.0 & EXILE != 0 {
            for o in 0..self.pl.len() as u8 { out.extend(self.pl[o as usize].exile.iter().filter(|e| whose.contains(&e.owner)).map(|e| (e.owner, EXILE, e.card))) }
            for &q in whose { out.extend(self.pl[q as usize].gone.iter().map(|&k| (q, EXILE, k))) }
        }
        out
    }
    /// The card is taken out of its zone.
    fn lift(&mut self, (q, z, card): Held, src: u32) -> bool {
        if z == KEPT {
            if let Some(i) = self.idx(src) { return self.bf[i].kept.iter().rposition(|&x| x == (card, q)).map(|k| self.bf[i].kept.remove(k)).is_some() }
            if let Some(j) = self.was_kept.iter().rposition(|x| x.0 == src) {
                let of = &mut self.was_kept[j].1;
                if let Some(k) = of.iter().position(|&x| x == (card, q)) { of.remove(k); }
                if of.is_empty() { self.was_kept.remove(j); }
            }
            return self.lift((q, EXILE, card), src);
        }
        if z == EXILE {
            for p in &mut self.pl { if let Some(k) = p.exile.iter().rposition(|e| e.card == card && e.owner == q) { p.exile.remove(k); return true } }
        }
        if z == SEEN { return self.seen.iter().rposition(|&x| x == (q, card)).map(|k| self.seen.remove(k)).is_some() }
        let p = &mut self.pl[q as usize];
        let of = match z { GRAVE => &mut p.gy, HAND => &mut p.hand, LIBRARY => &mut p.library, _ => &mut p.gone };
        let Some(k) = of.iter().rposition(|&x| x == card) else { return false };
        of.remove(k);
        if z == LIBRARY && k == p.library.len() { p.known_top = false }
        true
    }
    /// "Another card" from a graveyard: is the only one of the source's name there the source itself?
    pub(super) fn lies_alone(&self, v: &View, q: u8) -> bool {
        v.real != NO_CARD && self.idx(v.id).is_none() && self.pl[q as usize].gy.iter().filter(|&&k| k == v.real).count() == 1
    }
    /// This mode needs a card in p's graveyard, and none that fits is there.
    pub(crate) fn nothing_lies(&self, fx: &[Fx], p: u8) -> bool {
        let (f, may) = match fx.first() {
            Some(Fx::Recover { f, .. } | Fx::Raise { f, .. } | Fx::RaiseTapped { f }) => (f, false),
            Some(Fx::Move { from: Zones(Zones::GRAVEYARD), whose: Sel::You, card: None, aim: true, may, f, .. }) => (f, *may),
            Some(Fx::Modes { of, least: Num::Lit(1..), .. }) => return of.iter().all(|x| self.nothing_lies(x, p)),
            _ => return false,
        };
        !may && f.0.iter().all(|f| f.more.as_ref().is_none_or(|m| m.by.is_empty())) && !self.pl[p as usize].gy.iter().any(|&k| self.fits(f, &self.card_view(k, p), p, u32::MAX))
    }
    /// How much p wants that card to make this move: what it brings p, or takes from somebody else.
    fn pull(&self, p: u8, (q, z, k): Held, to: Goal, own: bool, w: &[f32; 4]) -> f32 {
        let d = self.def(k);
        let here = self.card_worth(k) + 0.1 * d.mv as f32;
        // (what it is worth where it is)
        let there = match z { HAND => self.want(q, k), GRAVE => if d.gy { 0.6 * here } else { 0.15 * here }, _ => 0.0 };
        let near = matches!(to, Goal::Hand | Goal::Top | Goal::Third);
        match to {
            Goal::Stay => here,
            // --- late (out of one's own library into exile: to be played from there)
            Goal::Exile | Goal::Kept if q == p && z & (LIBRARY | SEEN) != 0 => here,
            Goal::Battlefield => if own || q == p { here } else { -here * w[q as usize].max(0.1) },
            _ if q == p => if near { self.want(p, k) + 0.01 * d.mv as f32 - if z == HAND { 0.0 } else { there } } else if to == Goal::Graveyard && z & (LIBRARY | SEEN) != 0 { if d.gy { 2.0 * here } else { here } } else { -there - 0.01 * d.mv as f32 },
            _ if near => (there - self.want(q, k)) * w[q as usize],
            _ => (w[q as usize] + 0.15) * if z == HAND { self.want(q, k) + 0.02 * d.mv as f32 } else { here },
        }
    }
    /// Moves one card. What it is there: "it" for what follows.
    fn shift(&mut self, x: Held, m: &Shift, me: u8, c: &Ctx) -> Option<View> {
        let (q, z, card) = x;
        if m.to == Goal::Discard {
            let k = self.pl[q as usize].hand.iter().position(|&h| h == card)?;
            self.discard_at(q, k);
            return Some(self.card_view(card, q));
        }
        if m.to == Goal::Stay { return Some(self.card_view(card, q)) }
        if !self.lift(x, c.src.id) { return None }
        if !(z == EXILE && matches!(m.to, Goal::Kept)) { say!(self, "    {}{}: from {} {}", self.def(card).name, if q == me { String::new() } else { format!(" ({})", self.name(q)) }, zone_word(z), match m.to {
            Goal::Battlefield => "onto the battlefield", Goal::Hand => "to hand", Goal::Exile | Goal::Kept => "into exile", Goal::Graveyard | Goal::Discard => "to the graveyard",
            Goal::Top => "on top of the library", Goal::Bottom => "on the bottom of the library", Goal::Shuffle => "into the library", Goal::Third => "third from the top", Goal::Stay => "" }) }
        if z == GRAVE && matches!(m.to, Goal::Exile | Goal::Kept) { self.hoarded(q) }
        let v = self.card_view(card, q);
        match m.to {
            Goal::Battlefield => {
                self.place = match z { GRAVE => Some(Place::Graveyard), LIBRARY | SEEN => Some(Place::Library), EXILE | KEPT => Some(Place::Exile), _ => None };
                let whom = if m.attacking { Some(self.whom_to_join(me, c.that)) } else { None };
                let id = self.enter(card, q, if m.theirs { q } else { me }, 0, m.tapped || m.attacking, m.haste, whom);
                let i = self.idx(id)?;
                if let Some(n) = m.counters { let n = self.num(n, c); if n > 0 { self.add_counters(i, n) } else if n < 0 { self.put_minus(i, -n, me) } }
                let i = self.idx(id)?;
                self.bf[i].until = m.until;
                self.bf[i].finality |= m.finality;
                return Some(self.view(i));
            }
            Goal::Stay => {}
            Goal::Hand => self.pl[q as usize].hand.push(card),
            Goal::Exile => self.pl[q as usize].gone.push(card),
            Goal::Kept => if let Some(i) = self.idx(c.src.id) { self.bf[i].kept.push((card, q)) } else { self.pl[q as usize].gone.push(card) },
            Goal::Graveyard | Goal::Discard => self.to_gy(q, card),
            Goal::Top | Goal::Shuffle | Goal::Bottom | Goal::Third => {
                let mut one = vec![card];
                if z == HAND { self.call_home(q, &mut one) }
                let Some(card) = one.pop() else { return Some(v) };
                match m.to {
                    Goal::Top => { let p = &mut self.pl[q as usize]; p.library.push(card); p.known_top = true }
                    Goal::Bottom => self.to_bottom(q, vec![card]),
                    Goal::Third => { let l = &mut self.pl[q as usize].library; let k = l.len().saturating_sub(2); l.insert(k, card) }
                    _ => self.pl[q as usize].library.push(card),
                }
            }
        }
        Some(v)
    }
    /// What `Fx::Move` could take now, each kind of card once.
    fn movable(&self, fx: &Fx, whose: &[u8], left: i32, c: &Ctx) -> Vec<Held> {
        let Fx::Move { from, f, to, old, top, by, .. } = fx else { return vec![] };
        let from = &if top.is_some() { Zones(from.0 & !LIBRARY | SEEN) } else { *from };
        let f = f.at(c.x);
        // (what a cost has just put there wasn't there when the target was chosen)
        let before = self.before.as_ref().filter(|_| *old);
        let own = !f.0.is_empty() && f.0.iter().all(|f| f.other) && self.lies_alone(&c.src, c.src.owner);
        let mut all = self.held(*from, whose, c.src.id);
        // (a search, and somebody has an Aven Mindcensor)
        let who = if from.0 & LIBRARY != 0 { by.as_ref().and_then(|s| self.players(s, c).first().copied()).unwrap_or(c.ctrl) } else { c.ctrl };
        let few = from.0 & LIBRARY != 0 && whose.iter().any(|&q| self.search_in(who, q) > 0);
        all.retain(|&(q, z, k)| {
            if few && z == LIBRARY && !self.pl[q as usize].library[self.search_in(who, q)..].contains(&k) { return false }
            if z == GRAVE && before.is_some_and(|b| !b[q as usize].contains(&k)) { return false }
            let d = self.def(k);
            (*to != Goal::Battlefield || d.types & PERMANENT != 0) && d.mv <= left && !(own && k == c.src.real && q == c.src.owner) && self.fits(&f, &self.card_view(k, q), c.ctrl, u32::MAX)
        });
        all.sort();
        all.dedup();
        all
    }
    fn move_cards(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let Fx::Move { from, whose, by, card, n, every, may, random, each, sum, unlike, single, to, theirs, tapped, haste, attacking, counters, until, finality, aim, top, rest, fx: then, .. } = fx else { return };
        let me = c.ctrl;
        let from = &if top.is_some() { Zones(from.0 & !LIBRARY | SEEN) } else { *from };
        let m = Shift { to: *to, theirs: *theirs, tapped: *tapped, haste: *haste, attacking: *attacking, counters: counters.as_ref(), until: *until, finality: *finality };
        let that = c.that;
        let mut owners: Vec<u8> = vec![];
        let mut last = None;
        let depth = self.depth;
        let new = std::cell::RefCell::new(vec![]);
        // one card, and what follows about it
        let one = |g: &mut Game, x: Held, c: &Ctx| -> Option<View> {
            let v = g.shift(x, &m, me, c)?;
            if *to == Goal::Battlefield && g.depth == depth { new.borrow_mut().push(v.id) }
            if !then.is_empty() && !g.over { let mut c = Ctx { it: v, ..Game::again(c) }; g.run(then, &mut c) }
            Some(v)
        };
        let whose_all = if card.is_some() { vec![] } else if matches!(whose, Sel::You) { vec![me] } else { self.by_turn(self.players(whose, c)) };
        // (what somebody was looking at before is there again afterwards)
        let was = std::mem::take(&mut self.seen);
        if let Some(n) = top {
            self.looked = false;
            for &q in &whose_all {
                let n = self.num(n, c).max(0) as usize;
                let mut of: Vec<(u8, CardId)> = (0..n).map_while(|_| self.pop_top(q)).map(|k| (q, k)).collect();
                of.reverse();
                self.seen.extend(of);
            }
        }
        if let Some(s) = card {
            // a card that is known: the source, "it", what was moved before
            let of: Vec<(u8, CardId)> = match s {
                Sel::Src => vec![(c.src.owner, c.src.real)],
                Sel::Each(f) => self.moved.iter().filter(|v| self.fits(f, v, me, c.src.id)).map(|v| (v.owner, v.real)).collect(),
                _ => if c.it.id == NOTHING { vec![] } else { vec![(c.it.owner, c.it.real)] },
            };
            // (not what a clone copies; a token has no card anywhere; what was a merged permanent is all of its cards)
            let of: Vec<(u8, CardId)> = of.into_iter().filter(|x| x.1 != NO_CARD).flat_map(|(q, k)| self.parts(k).into_iter().map(move |k| (q, k))).collect();
            for (q, k) in of {
                if *to == Goal::Battlefield && self.def(k).types & PERMANENT == 0 { continue }
                // ("if you don't": another card of that name isn't meant)
                if from.0 == LIBRARY && matches!(s, Sel::It) && self.looked { continue }
                if !matches!(s, Sel::Each(_)) && self.idx(if matches!(s, Sel::Src) { c.src.id } else { c.it.id }).is_some() { continue }
                // (what is still on the battlefield has no card there)
                let mut x = self.held(*from, &[q], c.src.id).into_iter().find(|x| x.2 == k);
                // (a commander that was exiled to return at once: it went to the command zone, which its owner wouldn't have chosen)
                if x.is_none() && from.0 & EXILE != 0 && *to == Goal::Battlefield && self.at_home(q).any(|h| h.1 == k) && self.call_out(q, k) { self.pl[q as usize].gone.push(k); x = Some((q, EXILE, k)) }
                let Some(x) = x else { continue };
                if *may {
                    let title = self.titled(me, || format!("{} {}?", goal_words(*to), self.def(k).name));
                    if self.ask_each(me, &title, Some(c.src.card), 2, |_, k| yes_no(k), |g, k| if k == 0 { one(g, x, c); }) == 1 { continue }
                }
                self.looked = x.1 == LIBRARY;
                if let Some(v) = one(self, x, c) {
                    owners.push(q);
                    last = Some(v);
                    // (back on the battlefield it is another object, and what follows about the source means that one)
                    if let (Sel::Src, Goal::Battlefield, Some(i)) = (s, to, self.idx(v.id)) { c.src = self.view(i) }
                }
                if self.over { return }
            }
        } else {
            let groups: Vec<Vec<u8>> = if *each { whose_all.iter().map(|&q| vec![q]).collect() } else { vec![whose_all.clone()] };
            for of in groups {
                if of.is_empty() { continue }
                if *each { c.that = of[0] }
                let who = by.as_ref().and_then(|s| self.players(s, c).first().copied()).unwrap_or(me);
                if from.0 & LIBRARY != 0 { for &q in &of { self.before_search_in(who, q) } }
                if *every {
                    let list = self.movable(fx, &of, i32::MAX, c);
                    let all: Vec<Held> = self.held(*from, &of, c.src.id).into_iter().filter(|x| list.contains(x)).collect();
                    for x in all {
                        if let Some(v) = one(self, x, c) { owners.push(x.0); last = Some(v) }
                        if self.over { return }
                    }
                    continue;
                }
                let mut had: Vec<CardId> = vec![];
                let mut whose = None;
                let mut left = sum.as_ref().map_or(i32::MAX, |s| self.num(s, c));
                for turn in 0..self.num(n, c).min(60) {
                    let mut list = self.movable(fx, &of, left, c);
                    if *unlike { list.retain(|x| !had.contains(&x.2)) }
                    if *single {
                        let n = self.num(n, c) as usize;
                        let all = self.held(*from, &of, c.src.id);
                        match whose {
                            Some(q) => list.retain(|x| x.0 == q),
                            None if !*may => { let ok: Vec<Held> = list.clone(); list.retain(|x| all.iter().filter(|y| y.0 == x.0 && ok.contains(y)).count() >= n) }
                            None => {}
                        }
                    }
                    // (what lies on top already isn't found again)
                    if from.0 & LIBRARY != 0 && matches!(to, Goal::Top | Goal::Third | Goal::Bottom) && !had.is_empty() {
                        list.retain(|&(q, z, k)| z != LIBRARY || self.pl[q as usize].library.iter().filter(|&&x| x == k).count() > had.iter().filter(|&&x| x == k).count());
                    }
                    if list.is_empty() { break }
                    let x = if *random {
                        // (each card by itself, equal ones too)
                        let all: Vec<Held> = self.held(*from, &of, c.src.id).into_iter().filter(|x| list.contains(x)).collect();
                        all[self.rng.below(all.len())]
                    } else {
                        let w = self.weights(who);
                        let mut v: Vec<(f32, Held)> = list.iter().map(|&x| (self.pull(who, x, *to, !*theirs && who == me, &w), x)).collect();
                        v.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
                        let best = v[0].0;
                        list = v.into_iter().map(|x| x.1).collect();
                        if !self.is_human(who) { list.truncate(FEW) }
                        let several = of.len() > 1 || from.0.count_ones() > 1;
                        let show = |g: &Game, k: usize| or_none(list.get(k).map(|&(q, z, k)| {
                            let p = Pick::Card(k);
                            if !several && q == who { return p }
                            p.with(if q == who { zone_word(z).into() } else { format!("{}'s {}", g.name(q), zone_word(z)) })
                        }));
                        let count = list.len() + *may as usize;
                        // (within a trial: the first, if it is any good)
                        let hint = |g: &Game| if g.depth > 0 { if *may && best < 0.0 { list.len() } else { 0 } } else { g.try_each(who, count, |g, k| if let Some(&x) = list.get(k) { one(g, x, c); }) };
                        let title = self.titled(who, || format!("{} which card?", goal_words(*to)));
                        let k = self.ask_by(who, &title, Some(c.src.card), count, show, hint);
                        let Some(&x) = list.get(k) else { break };
                        x
                    };
                    if *aim && turn == 0 && x.0 != me { self.crime(me) }
                    left = left.saturating_sub(self.def(x.2).mv);
                    had.push(x.2);
                    whose = Some(x.0);
                    if let Some(v) = one(self, x, c) { owners.push(x.0); last = Some(v) }
                    if self.over { return }
                }
            }
            c.that = that;
        }
        let left = std::mem::replace(&mut self.seen, was);
        for (q, k) in left {
            match rest.unwrap_or(Goal::Top) {
                Goal::Hand => self.pl[q as usize].hand.push(k),
                Goal::Exile => self.pl[q as usize].gone.push(k),
                Goal::Graveyard | Goal::Discard => self.to_gy(q, k),
                Goal::Bottom => self.to_bottom(q, vec![k]),
                _ => { let p = &mut self.pl[q as usize]; p.library.push(k); p.known_top |= q == me }
            }
        }
        // (a library that was searched is shuffled before the cards are put on top of it)
        if from.0 & LIBRARY != 0 && card.is_none() && matches!(to, Goal::Top | Goal::Third) {
            for q in self.by_turn(whose_all.clone()) {
                let k = owners.iter().filter(|&&o| o == q).count();
                if k == 0 { continue }
                let l = &mut self.pl[q as usize].library;
                let up: Vec<CardId> = if *to == Goal::Top { let at = l.len().saturating_sub(k); l.split_off(at) } else { let at = l.len().saturating_sub(3); vec![l.remove(at)] };
                self.shuffle_library(q);
                let p = &mut self.pl[q as usize];
                if *to == Goal::Top { p.library.extend(up); p.known_top = true } else { let at = p.library.len().saturating_sub(2); p.library.insert(at, up[0]) }
            }
        }
        // --- staples (they entered at the same time)
        self.greet(&new.borrow());
        // whose library was searched, or got cards: it is shuffled
        let searched = from.0 & LIBRARY != 0 && card.is_none() && (!matches!(to, Goal::Top | Goal::Third) || last.is_none());
        let mut of = if *to == Goal::Shuffle || *rest == Some(Goal::Shuffle) || searched { whose_all } else { vec![] };
        if *to == Goal::Shuffle { of.extend(owners) }
        of.sort();
        of.dedup();
        for q in of { self.shuffle_library(q) }
        match last {
            Some(v) => c.it = self.idx(v.id).map_or(v, |i| self.view(i)),
            // (a card that is known and stayed where it is)
            None if card.is_some() => {}
            None => { c.it = self.nothing(c.it); if *aim && !*may { self.pl[me as usize].no_target = true } }
        }
    }
    /// `Fx::Aim` where the card says "choose" and not "target": shroud and ward don't matter.
    pub(super) fn aim_chosen(&mut self, f: &'static Filter, own: bool, may: bool, fx: &'static [Fx], c: &mut Ctx) {
        let me = c.ctrl;
        self.no_aim = true;
        let few = self.aims_again(f, own, may, fx, c).0;
        let all = self.or_all(me, few, |i| self.fits_at(f, i, me, c.src.id) && !c.used.contains(&self.bf[i].id));
        self.no_aim = false;
        if all.is_empty() { return }
        let at = Ctx { used: vec![], ..Game::again(c) };
        let title = self.titled(me, || self.target_words(fx, c));
        let k = self.ask_each(me, &title, Some(c.src.card), all.len() + may as usize, |_, k| or_none(all.get(k).map(|&id| Pick::Perm(id))), |g, k| if let Some(&id) = all.get(k) { g.aim_trial(id, fx, &at, None) });
        let Some(&id) = all.get(k) else { return };
        let i = self.idx(id).unwrap();
        say!(self, "    on {} ({})", self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl));
        c.it = self.view(i);
        c.used.push(id);
        self.run(fx, c);
    }
    pub(super) fn apply_moves(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            // (in a trial nobody knows what other players hold)
            Fx::Move { from, whose, by, card: None, to, theirs, every, random, f, fx: then, .. } if self.depth > 0 && !self.veiling && from.0 & HAND != 0 && !matches!(whose, Sel::You) => {
                let of: Vec<u8> = self.players(whose, c).into_iter().filter(|&q| q != me && !self.pl[q as usize].hand.is_empty()).collect();
                if of.is_empty() { return self.move_cards(fx, c) }
                let own = by.is_none();
                let field = *to == Goal::Battlefield;
                let f = f.at(c.x).into_owned();
                let pick = (!*every && !*random && (own || field)).then_some(&f);
                let mine = then.is_empty() && own && (field && !*theirs || *to == Goal::Kept);
                self.unseen_moves(&of, pick, me, field, mine, |g| g.move_cards(fx, c));
            }
            Fx::Move { .. } => self.move_cards(fx, c),
            Fx::Elect { who, f, n, least, own, random, keep, fx } => {
                self.picked.clear();
                for q in self.by_turn(self.players(who, c)) {
                    let mut k = Ctx { that: q, used: vec![], ..Game::again(c) };
                    let (n, least) = (self.num(n, &k).max(0) as usize, self.num(least, &k).max(0) as usize);
                    let ok = |g: &Game| -> Vec<u32> { (0..g.bf.len()).filter(|&i| (!*own || g.bf[i].ctrl == q) && !g.picked.contains(&g.bf[i].id) && g.fits_at(f, i, me, c.src.id)).map(|i| g.bf[i].id).collect() };
                    let mut all = ok(self);
                    if all.is_empty() { continue }
                    if *random {
                        for _ in 0..n.min(all.len()) { let id = all.swap_remove(self.rng.below(all.len())); self.picked.push(id) }
                        continue;
                    }
                    let w = self.weights(q);
                    // (what q wants to stay comes first, or what q wants gone)
                    // --- named7 (whose counters are doubled: who has most of them)
                    let twice = fx.iter().any(|x| matches!(x, Fx::ForAll { fx, .. } if fx.iter().any(|y| matches!(y, Fx::DoubleCounters { .. }))));
                    let worth = |g: &Game, id: u32| { let i = g.idx(id).unwrap(); let s = g.side(i); if twice { return if s == q { g.bf[i].counters as f32 } else { -1.0 } } (if s == q { g.keeps_worth(i) } else { g.perm_value(i) * (-w[s as usize] - 0.05) }) * if *keep { 1.0 } else { -1.0 } };
                    let hint = |g: &Game| {
                        let mut v: Vec<(f32, u32)> = ok(g).into_iter().map(|id| (worth(g, id), id)).collect();
                        v.sort_by(|a, b| b.0.total_cmp(&a.0));
                        v.into_iter().enumerate().filter(|(k, x)| *k < n && (*k < least || x.0 > 0.0)).map(|x| x.1.1).collect::<Vec<_>>()
                    };
                    // (who is chosen may also be the one that gains by it)
                    let title = if *keep && format!("{fx:?}").contains("picked: Some(false)") { "Choose which # to keep" } else { "Choose which #?" };
                    let of = self.choose_perms(q, title, Some(c.src.card), |g| ok(g), least, n, hint);
                    for &id in &of { if let Some(i) = self.idx(id) { say!(self, "    {} chooses {}", self.name(q), self.def(self.bf[i].card).name) } }
                    self.picked.extend(of);
                    k.that = c.that;
                }
                self.run(fx, c);
            }
            Fx::Control { to, by, until, untap, kw, may, fx } => {
                let p = by.as_ref().and_then(|s| self.players(s, c).first().copied()).unwrap_or(me);
                let give = |g: &mut Game, id: u32, c: &mut Ctx| {
                    let Some(i) = g.idx(id) else { return };
                    if *until == Some(Span::Eot) { g.claim(i, p, true) } else if g.bf[i].ctrl != p || g.worth_keeping(i, p) { g.take_control(i, p) }
                    if *until == Some(Span::Gone) { g.holds.push((id, c.src.id, me, false)) }
                    if *untap { g.bf[i].wake() }
                    g.bf[i].lend(kw.0, false);
                    g.refresh();
                    if let Some(i) = g.idx(id) { c.it = g.view(i) }
                    g.run(fx, c);
                };
                // (it is only controlled while the source is there and still its controller's)
                if *until == Some(Span::Gone) && self.idx(c.src.id).is_none_or(|j| self.bf[j].ctrl != me) { return }
                let (Sel::Target(f) | Sel::Defending(f)) = to else {
                    let ids = self.sel_perms(Some(0), to, c);
                    if ids.len() > 1 { say!(self, "    {} gains control of {} permanents{}", self.name(p), ids.len(), if *until == Some(Span::Eot) { " until end of turn" } else { "" }) }
                    for id in ids {
                        if self.idx(id).is_none() || self.idx(id).is_some_and(|i| self.bf[i].ctrl != p) && !self.before_theft(id, p, *until == Some(Span::Eot)) { continue }
                        give(self, id, c);
                        if self.over { return }
                    }
                    return;
                };
                let theirs = matches!(to, Sel::Defending(_));
                let w = self.weights(me);
                let ok = |g: &Game, i: usize| g.targetable(i, me) && (!theirs || g.bf[i].ctrl == c.that) && g.fits_at(f, i, me, c.src.id) && !c.used.contains(&g.bf[i].id);
                let mut all: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| ok(self, i)).map(|i| {
                    let v = self.perm_value(i) + if *until == Some(Span::Eot) { self.bf[i].p as f32 } else { 0.0 };
                    let from = self.bf[i].ctrl;
                    // (for good also what is only borrowed; what is given away is no loss if it works for somebody else)
                    let side = self.side(i);
                    (if from == p && (*until == Some(Span::Eot) || !self.worth_keeping(i, p)) { -100.0 } else if p == me { v * (1.0 + w[side as usize]) } else if side == me { -self.keeps_worth(i) } else { 0.0 }, self.bf[i].id)
                }).collect();
                all.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
                if !self.is_human(me) { all.truncate(FEW); if *may { all.retain(|x| x.0 > -100.0) } }
                if all.is_empty() { if !*may { self.pl[me as usize].no_target = true } return }
                let cx = Ctx { used: vec![], ..Game::again(c) };
                let go = |g: &mut Game, k: usize| if let Some(x) = all.get(k) { give(g, x.1, &mut Ctx { used: vec![], ..Game::again(&cx) }) };
                let n = all.len() + *may as usize;
                let title = self.titled(me, || format!("Gain control of which #?{}", if *until == Some(Span::Eot) { " (until end of turn)" } else { "" }));
                let k = self.ask_by(me, &title, Some(c.src.card), n, |_, k| or_none(all.get(k).map(|x| Pick::Perm(x.1))), |g| if *until == Some(Span::Eot) { g.best_for_attack(me, n, go) } else { g.try_each(me, n, go) });
                let Some(&(_, id)) = all.get(k) else { return };
                c.used.push(id);
                let i = self.idx(id).unwrap();
                if self.bf[i].ctrl != me { if self.aim_theft(i, me, *until == Some(Span::Eot)).is_none() { self.pl[me as usize].no_target = true; return } }
                if let (true, Some(i)) = (*until == Some(Span::Eot), self.idx(id)) { say!(self, "    {} takes {} ({}) for the turn", self.name(p), self.def(self.bf[i].card).name, self.name(self.bf[i].ctrl)) }
                give(self, id, c);
            }
            Fx::Fix { what, to, may, free } => {
                let gear = |g: &Game, i: usize| g.def(g.bf[i].card).r.equip.is_some() && !g.bf[i].blank && (g.bf[i].types & CREATURE == 0 || g.bf[i].attached != 0 && g.def(g.bf[i].card).r.equip.as_ref().is_some_and(|q| q.aura.is_some() || q.reconfigure.is_some()));
                let pick = |s: &Sel| -> Vec<u32> { match s {
                    Sel::Target(f) => { let mut v: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| (*free || self.targetable(i, me)) && self.fits_at(f, i, me, c.src.id)).map(|i| (self.perm_value(i) * if self.side(i) == me { 1.0 } else { -1.0 }, self.bf[i].id)).collect(); v.sort_by(|a, b| b.0.total_cmp(&a.0)); v.into_iter().map(|x| x.1).collect() }
                    s => self.sel_perms(None, s, c),
                } };
                let es: Vec<u32> = pick(what).into_iter().filter(|&e| self.idx(e).is_some_and(|i| gear(self, i))).collect();
                let ts = pick(to);
                // (301.5, 303.4: an Aura only where it can be, an Equipment on a creature)
                let fits = |g: &Game, e: u32, t: u32| e != t && g.idx(e).zip(g.idx(t)).is_some_and(|(i, j)| g.bf[i].attached != t && { let q = g.def(g.bf[i].card).r.equip.as_ref().unwrap(); if q.aura.is_some() { g.wearable(q, j, g.bf[i].ctrl) } else { g.bf[j].types & CREATURE != 0 } });
                let mut all: Vec<(u32, u32)> = es.iter().flat_map(|&e| ts.iter().map(move |&t| (e, t))).filter(|&(e, t)| fits(self, e, t)).collect();
                if !self.is_human(me) { all.truncate(12) }
                if all.is_empty() { if !*may && !*free && matches!((what, to), (Sel::Target(_), _) | (_, Sel::Target(_))) { self.pl[me as usize].no_target = true } return }
                let go = |g: &mut Game, k: usize| if let Some(&(e, t)) = all.get(k) { if let Some(i) = g.idx(e) { g.bf[i].attached = t; g.refresh() } };
                let n = all.len() + *may as usize;
                let show = |g: &Game, k: usize| or_none(all.get(k).map(|&(e, t)| Pick::Perm(e).with(g.idx(t).map_or(String::new(), |j| format!("onto {}", g.def(g.bf[j].card).name)))));
                let k = self.ask_by(me, "Attach which # to what?", Some(c.src.card), n, show, |g| if g.active == me && g.attack_ahead() { g.best_for_attack(me, n, go) } else { g.try_each(me, n, go) });
                let Some(&(e, t)) = all.get(k) else { return };
                // --- named (an illusion that becomes a target is gone)
                if self.any.named && !*free { for (s, x) in [(what, e), (to, t)] { if matches!(s, Sel::Target(_)) && self.idx(x).is_some_and(|i| self.shatters(i)) { return } } }
                // --- late
                if (self.any.tells || self.any.late) && !*free { for (s, x) in [(what, e), (to, t)] { if matches!(s, Sel::Target(_)) && self.idx(x).is_some_and(|i| self.bf[i].ctrl == me) && self.idx(x).and_then(|i| self.touched(i, me, self.by_spell as i32)).is_none() { return } } }
                if let (Some(i), Some(j)) = (self.idx(e), self.idx(t)) { say!(self, "    {} on {}", self.def(self.bf[i].card).name, self.def(self.bf[j].card).name); }
                go(self, k);
            }
            Fx::Until { whose, f, n, to, rest, theirs, tapped, may, fx } => {
                let m = Shift { to: *to, theirs: *theirs, tapped: *tapped, haste: false, attacking: false, counters: None, until: None, finality: false };
                let that = c.that;
                let mut last = None;
                let was = std::mem::take(&mut self.seen);
                for q in self.by_turn(self.players(whose, c)) {
                    c.that = q;
                    let n = self.num(n, c);
                    let f = f.at(c.x).into_owned();
                    let mut hits = vec![];
                    while (hits.len() as i32) < n {
                        let Some(k) = self.pop_top(q) else { break };
                        self.seen.push((q, k));
                        if self.fits(&f, &self.card_view(k, q), me, u32::MAX) { hits.push(k) }
                    }
                    say!(self, "    {} turns over {} cards", self.name(q), self.seen.len());
                    for k in hits {
                        let x = (q, SEEN, k);
                        let one = |g: &mut Game| { let v = g.shift(x, &m, me, c)?; if !fx.is_empty() && !g.over { g.run(fx, &mut Ctx { it: v, ..Game::again(c) }) } Some(v) };
                        if *may {
                            let title = self.titled(me, || format!("{} {}?", goal_words(*to), self.def(k).name));
                            if self.ask_each(me, &title, Some(c.src.card), 2, |_, k| yes_no(k), |g, k| if k == 0 { one(g); }) == 1 { continue }
                        }
                        if let Some(v) = one(self) { last = Some(v) }
                        if self.over { return }
                    }
                    let left: Vec<CardId> = std::mem::take(&mut self.seen).into_iter().map(|x| x.1).collect();
                    match rest {
                        Goal::Hand => self.pl[q as usize].hand.extend(left),
                        Goal::Exile => self.pl[q as usize].gone.extend(left),
                        Goal::Graveyard | Goal::Discard => for k in left { self.to_gy(q, k) },
                        Goal::Bottom => self.to_bottom(q, left),
                        _ => { self.pl[q as usize].library.extend(left); self.shuffle_library(q) }
                    }
                }
                (self.seen, c.that) = (was, that);
                match last { Some(v) => c.it = self.idx(v.id).map_or(v, |i| self.view(i)), None => c.it = self.nothing(c.it) }
            }
            Fx::Portion { n, f, most, may, some, free } => {
                let n = self.num(n, c).max(0);
                let most = most.as_ref().map_or(n, |m| self.num(m, c)).min(n).max(0) as usize;
                if n == 0 || most == 0 { return }
                let ok = |g: &Game| -> Vec<u32> { (0..g.bf.len()).filter(|&i| (*free || g.targetable(i, me)) && g.fits_at(f, i, me, c.src.id)).map(|i| g.bf[i].id).collect() };
                let mut all = ok(self);
                self.picked.clear();
                if all.is_empty() { if !*may && !*free { self.pl[me as usize].no_target = true } return }
                if self.is_human(me) {
                    let mut on: Vec<(u32, i32)> = vec![];
                    for left in (1..=n).rev() {
                        let of: Vec<u32> = if on.len() >= most { on.iter().map(|x| x.0).collect() } else { ok(self) };
                        if of.is_empty() { break }
                        let title = format!("Put a +1/+1 counter on which #? ({left} left)");
                        let hint = |g: &Game| if g.is_human(me) { (0..of.len()).filter(|&k| g.idx(of[k]).is_some_and(|i| g.side(i) == me)).max_by(|&a, &b| g.perm_value(g.idx(of[a]).unwrap()).total_cmp(&g.perm_value(g.idx(of[b]).unwrap()))).unwrap_or(0) } else { 0 };
                        let k = self.ask_by(me, &title, Some(c.src.card), of.len() + (*some || *may && on.is_empty()) as usize, |_, k| or_none(of.get(k).map(|&id| Pick::Perm(id))), hint);
                        let Some(&id) = of.get(k) else { break };
                        match on.iter_mut().find(|x| x.0 == id) { Some(x) => x.1 += 1, None => on.push((id, 1)) }
                    }
                    // (all at once: what adds one more, or triggers on counters, does so once for each creature)
                    self.picked = on.iter().map(|x| x.0).collect();
                    for (id, n) in on { if let Some(i) = self.idx(id) { self.add_counters(i, n) } }
                    return;
                }
                all.retain(|&id| self.idx(id).is_some_and(|i| self.side(i) == me));
                if all.is_empty() { return }
                all.sort_by(|&a, &b| self.perm_value(self.idx(b).unwrap()).total_cmp(&self.perm_value(self.idx(a).unwrap())));
                // all of them on one, or evenly on the first few
                let mut ways: Vec<Vec<(u32, i32)>> = all.iter().take(4).map(|&id| vec![(id, n)]).collect();
                for m in 2..=most.min(all.len()).min(8) { ways.push((0..m).map(|k| (all[k], n / m as i32 + ((k as i32) < n % m as i32) as i32)).collect()) }
                let go = |g: &mut Game, k: usize| for &(id, n) in &ways[k] { if let Some(i) = g.idx(id) { g.add_counters(i, n) } };
                let k = self.try_each(me, ways.len(), go);
                for &(id, n) in &ways[k] { if let Some(i) = self.idx(id) { say!(self, "    {n} +1/+1 counters on {}", self.def(self.bf[i].card).name) } }
                self.picked = ways[k].iter().map(|x| x.0).collect();
                go(self, k);
            }
            Fx::Parcel { f, n, unlike, mine, take, first, rest, tapped } => {
                let n = self.num(n, c).clamp(0, 20) as usize;
                let f = f.at(c.x).into_owned();
                let mut of: Vec<CardId> = vec![];
                let why = "Search for which card?";
                for _ in 0..n {
                    let l = self.pl[me as usize].library.clone();
                    let ok = |g: &Game, k: CardId| g.fits(&f, &g.card_view(k, me), me, u32::MAX) && !(*unlike && of.contains(&k));
                    let best = |g: &Game| (0..l.len()).filter(|&k| ok(g, l[k])).max_by(|&a, &b| g.want(me, l[a]).total_cmp(&g.want(me, l[b])).then(l[b].cmp(&l[a])));
                    // (who searches for any card finds one)
                    let free = !l.iter().all(|&k| ok(self, k));
                    let Some(k) = self.choose_seen(me, why, Some(c.src.card), free, &l, ok, best) else { break };
                    self.pl[me as usize].library.remove(k);
                    say!(self, "    finds {}", self.def(l[k]).name);
                    of.push(l[k]);
                }
                // who chooses thinks of what the others are left with
                let q = if *mine { me } else { self.opps(me).into_iter().min_by(|&a, &b| self.own(a).total_cmp(&self.own(b))).unwrap_or(me) };
                let mut part = vec![];
                for _ in 0..*take {
                    if of.is_empty() { break }
                    let good = matches!(first, Goal::Hand | Goal::Battlefield) == (q == me);
                    let hint = |g: &Game| { let v = |k: usize| g.want(me, of[k]) * if good { 1.0 } else { -1.0 }; (0..of.len()).max_by(|&a, &b| v(a).total_cmp(&v(b))) };
                    let title = format!("{} which of these cards?", goal_words(*first));
                    let Some(k) = self.choose_card(q, &title, Some(c.src.card), false, &of, hint) else { break };
                    part.push(of.remove(k));
                }
                self.shuffle_library(me);
                let was = std::mem::take(&mut self.seen);
                for (k, to) in part.into_iter().map(|k| (k, *first)).chain(of.into_iter().map(|k| (k, *rest))) {
                    self.seen.push((me, k));
                    let m = Shift { to, theirs: false, tapped: *tapped, haste: false, attacking: false, counters: None, until: None, finality: false };
                    self.shift((me, SEEN, k), &m, me, c);
                }
                self.seen = was;
            }
            Fx::Goads { to } => for id in self.sel_perms(Some(0), to, c) {
                let Some(i) = self.idx(id) else { continue };
                self.bf[i].goaded |= 1 << me;
                say!(self, "    {} is goaded", self.def(self.bf[i].card).name);
            },
            Fx::Dress { name, to } => for id in self.sel_perms(self.hurts(self.db.index[name], 0).then_some(0), to, c) {
                if self.idx(id).is_none() { continue }
                let card = self.db.index[name];
                // (a second Role of the same player's on it: the older one goes)
                let role = |g: &Game, k: CardId| g.def(k).others.iter().any(|x| x == "Role");
                let old: Vec<u32> = if role(self, card) { self.bf.iter().filter(|m| m.attached == id && m.ctrl == me && role(self, m.card)).map(|m| m.id).collect() } else { vec![] };
                self.late.dressing = Some(id);
                let new = self.enter(card, me, me, 0, false, false, None);
                self.late.dressing = None;
                if self.idx(new).is_some() { for x in old { if let Some(i) = self.idx(x) { self.leave(i, How::Destroy) } } }
            },
            Fx::Modes { of, least, most, ever } => {
                let taken = if *ever { self.idx(c.src.id).map_or(0, |i| self.bf[i].taken) } else { 0 };
                let dead = self.dead_modes(me, of, c) | taken;
                let on: Vec<usize> = (0..of.len()).filter(|k| dead >> k & 1 == 0).collect();
                let most = (self.num(most, c).max(0) as usize).min(on.len());
                let least = (self.num(least, c).max(0) as usize).min(most);
                if most == 0 { return }
                let sets: Vec<u32> = (0..1u32 << on.len()).filter(|s| (least..=most).contains(&(s.count_ones() as usize))).map(|s| on.iter().enumerate().filter(|x| s >> x.0 & 1 == 1).fold(0, |a, x| a | 1 << x.1)).collect();
                let cx = Game::again(c);
                let go = |g: &mut Game, s: u32| for (k, fx) in of.iter().enumerate() { if s >> k & 1 == 1 && !g.over { g.run(fx, &mut Game::again(&cx)) } };
                let s = if self.is_human(me) {
                    let names = self.mode_names(c.src.card, of);
                    let o: Vec<Pick> = on.iter().map(|&k| Pick::Text(names[k].clone())).collect();
                    let title = if least == most { format!("Choose {most}") } else { format!("Choose {least} to {most}") };
                    let v = self.choose_some(me, &title, Some(c.src.card), &o, least, most, |g| { let s = sets[g.try_each(me, sets.len().min(16), |g, k| go(g, sets[k]))]; (0..on.len()).filter(|&b| s >> on[b] & 1 == 1).collect() });
                    v.into_iter().fold(0, |a, b| a | 1 << on[b])
                } else { sets[self.try_each(me, sets.len(), |g, k| go(g, sets[k]))] };
                if let (true, Some(i)) = (*ever, self.idx(c.src.id)) { self.bf[i].taken |= s }
                go(self, s);
            }
            _ => unreachable!(),
        }
    }
    /// "It" when there is none: whatever is asked about it is answered with no.
    pub(super) fn nothing(&self, v: View) -> View { View { id: NOTHING, types: 0, subs: 0, kw: 0, colors: 0, p: 0, t: 0, mv: 0, counters: 0, pairs: 0, charge: 0, token: false, commander: false, legendary: false, real: NO_CARD, ..v } }
    /// The words of filters that belong here.
    pub(super) fn fits_moves(&self, k: &More, f: &F, v: &View) -> bool {
        let at = || self.idx(v.id).map(|i| &self.bf[i]);
        k.picked.is_none_or(|x| x == self.picked.contains(&v.id))
            && (!k.strongest || !self.bf.iter().any(|m| m.ctrl == v.ctrl && m.types & CREATURE != 0 && m.p > v.p))
            && (!k.weakest || !self.bf.iter().any(|m| m.ctrl == v.ctrl && m.types & CREATURE != 0 && m.p < v.p))
            && (!k.dearest || !(0..self.bf.len()).any(|i| self.bf[i].ctrl == v.ctrl && self.bf[i].types & f.types == f.types && self.view(i).mv > v.mv))
            && (!k.namesake || self.now.is_some_and(|n| n.2.card == v.card))
            && (!k.goaded || at().is_some_and(|m| m.goaded | m.urged != 0 || !m.prodded.is_empty()))
    }
}
