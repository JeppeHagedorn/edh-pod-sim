//! Named sets, numbers and conditions about them, filters: what an effect moved, other players' numbers, two numbers compared, what the source was.
//! Step 2 of the plan in CLAUDE.md ("Covering more cards"). A child module of game.rs; its variants of `Fx`, `Num` and `Cond` and its words of
//! filters stand at the lines marked `// --- sets` in db.rs and game.rs. What an effect moved (`Fx::Track`) is kept in `Game::moved` until the next one of
//! them: empty for cards that have none. Tests: src/tests/sets.rs; converter: the class in tools/forge_sets.py.
use super::*;
use crate::say;

/// Which trigger's bit in `Perm::used` this one has: triggers of one ability (`Trig::same`) have the first one's.
pub(super) fn ability(all: &[Trig], mut k: usize) -> usize {
    while k > 0 && all[k].same { k -= 1 }
    k
}

impl Game {
    /// What effects have moved belongs to the spell or ability that did it. Whatever resolves or is cast in between (triggers of the
    /// price, answers, a spell that is cast for free) begins with it and leaves it as it was: `kept` before, `keep_on` after it.
    pub(super) fn kept(&self) -> (Vec<View>, i32, i32, i32) { (self.moved.clone(), self.done, self.excess, self.slain) }
    pub(super) fn keep_on(&mut self, k: (Vec<View>, i32, i32, i32)) { (self.moved, self.done, self.excess, self.slain) = k }
    /// What q could pay as X for its counterspell (card h of its hand) against this spell. Empty: none, or no {X} in its price.
    pub(super) fn counter_xs(&self, q: u8, v: &View, h: usize) -> Vec<i32> {
        let card = self.pl[q as usize].hand[h];
        let d = self.def(card);
        if d.cost.x == 0 { return vec![] }
        let Some((f, soft)) = d.r.spell.iter().find_map(|x| match x { Fx::Counter { f, unless, .. } => Some((f, unless.as_ref().is_some_and(|n| format!("{n:?}").contains('X')))), _ => None }) else { return vec![] };
        // ("with mana value X": Spell Blast)
        let mut g = self.probe();
        let src = self.card_view(card, q);
        (soft as i32..=self.mana_available(q)).take_while(|&x| self.legal(q, Action::Cast(From::Hand(h), x)))
            .filter(|&x| { g.now = Some((x, 0, src, q, src)); g.fits(f, v, q, 0) }).collect()
    }
    /// The one that the pilot takes, against p's spell: the least that p can't pay. All it can where X does something more.
    pub(super) fn dear_enough(&self, q: u8, p: u8, v: &View, h: usize) -> Option<i32> {
        let all = self.counter_xs(q, v, h);
        if all.is_empty() { return None }
        let card = self.pl[q as usize].hand[h];
        let r = &self.def(card).r;
        let Some(n) = r.spell.iter().find_map(|f| match f { Fx::Counter { unless, .. } => unless.as_ref(), _ => None }) else { return all.first().copied() };
        let more = r.spell.iter().any(|f| matches!(f, Fx::Damage { n: Num::X, .. } | Fx::Life { n: Num::X, .. }));
        // (what casting it changes: `counterspell`)
        let mut g = self.probe();
        g.on_cast(g.card_view(card, q), q, 0, false);
        g.settle();
        let mut can = all.into_iter().filter(|&x| !g.can_pay(p, &g.tax(q, card, n, x), None, 0));
        if more { can.last() } else { can.next() }
    }
    pub(super) fn num_sets(&self, n: &Num, c: &Ctx) -> i32 {
        let me = c.ctrl as usize;
        match n {
            Num::Of(who, n) => {
                let of = |q: u8| self.num(n, &self.ctx_of(c, q));
                let most = |l: Vec<u8>| l.into_iter().map(of).max().unwrap_or(0);
                match who {
                    Whose::You => of(c.ctrl),
                    Whose::Attacked => self.idx(c.src.id).and_then(|i| self.bf[i].attacking).map_or(0, of),
                    Whose::That => of(c.that),
                    Whose::OppsMax => most(self.opps(c.ctrl)),
                    Whose::OppsMin => self.opps(c.ctrl).into_iter().map(of).min().unwrap_or(0),
                    Whose::OppsSum => self.opps(c.ctrl).into_iter().map(of).sum(),
                    Whose::PlayersMin => self.alive().into_iter().map(of).min().unwrap_or(0),
                    Whose::PlayersMax => most(self.alive()),
                    Whose::OthersMax => most(self.alive().into_iter().filter(|&q| q != c.that).collect()),
                }
            }
            Num::OppsIf(k) => self.opps(c.ctrl).into_iter().filter(|&q| self.cond(k, &self.ctx_of(c, q))).count() as i32,
            Num::Pick(p) => self.num(if self.cond(&p.0, c) { &p.1 } else { &p.2 }, c),
            Num::Devotion(s) => {
                let of: Vec<usize> = (0..5).filter(|&i| s.contains(COLORS[i])).collect();
                let bits = of.iter().fold(0u8, |a, &i| a | 1 << i);
                self.bf.iter().filter(|m| m.ctrl == c.ctrl).map(|m| { let k = &self.def(m.card).cost; of.iter().map(|&i| k.c[i] as i32).sum::<i32>() + if k.h.0 & bits != 0 { k.h.1 as i32 } else { 0 } }).sum()
            }
            Num::Library => self.pl[me].library.len() as i32,
            Num::Poison => self.pl[me].poison,
            Num::LifeLost => self.life_lost(me),
            Num::SrcTough => self.idx(c.src.id).map_or(c.src.t, |i| self.bf[i].t).max(0),
            Num::SrcMarks => self.marks_on(&self.idx(c.src.id).map_or(c.src, |i| self.view(i))),
            Num::ItMarks => self.marks_on(&self.idx(c.it.id).map_or(c.it, |i| self.view(i))),
            Num::MaxTough(f) => (0..self.bf.len()).filter(|&i| self.fits_at(f, i, c.ctrl, c.src.id)).map(|i| self.bf[i].t).max().unwrap_or(0).max(0),
            Num::GyTypes(f) => self.pl[me].gy.iter().filter(|&&k| self.fits(f, &self.plain_view(k, c.ctrl), c.ctrl, 0)).fold(0u8, |a, &k| a | self.def(k).types & !BASIC).count_ones() as i32,
            Num::AllGyTypes(f) => (0..self.pl.len() as u8).flat_map(|q| self.pl[q as usize].gy.iter().map(move |&k| (k, q))).filter(|&(k, q)| self.fits(f, &self.plain_view(k, q), c.ctrl, 0)).fold(0u8, |a, (k, _)| a | self.def(k).types & !BASIC).count_ones() as i32,
            Num::Kinds(k, f) => {
                let mut v: Vec<i32> = (0..self.bf.len()).filter(|&i| self.fits_at(f, i, c.ctrl, c.src.id)).map(|i| if *k == 0 { self.bf[i].p } else { self.view(i).mv }).collect();
                v.sort();
                v.dedup();
                v.len() as i32
            }
            Num::ItColors => self.idx(c.it.id).map_or(c.it.colors, |i| self.view(i).colors).count_ones() as i32,
            Num::Excess => self.excess,
            Num::Party => {
                let roles = ["Cleric", "Rogue", "Warrior", "Wizard"].map(|s| self.db.sub_bit(s));
                let of: Vec<u8> = self.bf.iter().filter(|m| m.ctrl == c.ctrl && m.types & CREATURE != 0).map(|m| (0..4).fold(0, |a, k| a | ((m.subs & roles[k] != 0) as u8) << k)).filter(|&k| k != 0).collect();
                // (which sets of roles can be filled, one creature after the other)
                let mut can = 1u16;
                for k in of { for s in (0..16u16).rev() { if can >> s & 1 == 1 { for r in 0..4 { if k >> r & 1 == 1 && s >> r & 1 == 0 { can |= 1 << (s | 1 << r) } } } } }
                (0..16u16).filter(|s| can >> s & 1 == 1).map(|s| s.count_ones() as i32).max().unwrap_or(0)
            }
            // --- named7
            Num::Moved(7, f) => self.moved.iter().filter(|v| self.fits(f, v, c.ctrl, c.src.id)).fold(0u8, |k, v| k | if is_battle(v.types) { 0 } else { v.types & !BASIC }).count_ones() as i32,
            Num::Moved(what, f) => {
                let of = self.moved.iter().filter(|v| self.fits(f, v, c.ctrl, c.src.id)).map(|v| [1, v.p.max(0), v.t.max(0), v.mv, v.p.max(0), v.t.max(0), v.mv][*what as usize]);
                if *what < 4 { of.sum() } else { of.max().unwrap_or(0) }
            }
            _ => unreachable!(),
        }
    }
    pub(crate) fn alive(&self) -> Vec<u8> { (0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive).collect() }
    /// The same moment, with q in the place of "you" and "that player".
    fn ctx_of(&self, c: &Ctx, q: u8) -> Ctx { Ctx { it: c.it, x: c.x, n: c.n, that: q, used: c.used.last().filter(|&&u| u == MISSED).copied().into_iter().collect(), ..self.ctx(q, c.src) } }
    /// Counters of every kind on it. (A permanent that has left: those that a view keeps.)
    fn marks_on(&self, v: &View) -> i32 {
        v.counters.abs() + 2 * v.pairs + v.charge.max(0) + self.idx(v.id).map_or(0, |i| { let m = &self.bf[i]; m.stun + m.age + m.shields + m.cells + m.finality as i32 + m.ckw.count_ones() as i32 + m.marks.iter().map(|x| x.1).sum::<i32>() })
    }
    pub(super) fn cond_sets(&self, k: &Cond, c: &Ctx) -> bool {
        match k {
            Cond::Cmp(a, op, b) => {
                let (a, b) = (self.num(a, c), self.num(b, c));
                match op { 0 => a >= b, 1 => a <= b, 2 => a != b, 3 => a > b, _ => a < b }
            }
            Cond::SrcIs(f) => self.fits(f, &self.idx(c.src.id).map_or(c.src, |i| View { whence: c.src.whence.or(self.bf[i].cast_from), from_hand: c.src.from_hand, ..self.view(i) }), c.ctrl, c.src.id),
            Cond::FromExile => c.src.whence == Some(Place::Exile) || self.any.named && c.it.id == c.src.id && c.it.whence == Some(Place::Exile),
            Cond::FromLibrary => c.src.whence == Some(Place::Library) || c.it.id == c.src.id && c.it.whence == Some(Place::Library),
            _ => unreachable!(),
        }
    }
    /// The words of filters that belong here.
    pub(super) fn fits_sets(&self, k: &More, v: &View, me: u8, me_id: u32) -> bool {
        let at = |id: u32| self.idx(id).map(|i| &self.bf[i]);
        let d = self.def(v.card);
        k.moved.is_none_or(|x| x == self.moved.iter().any(|m| if v.id != 0 && m.id != 0 { m.id == v.id } else { m.card == v.card && m.owner == v.owner }))
            && (!k.unmarked || self.marks_on(v) == 0) && (!k.marked || self.marks_on(v) > 0)
            && (!k.ungrown || v.counters.max(0) + v.pairs == 0)
            && (!k.yours || v.owner == me) && (!k.foreign || v.owner != me)
            && (!k.on_src || at(v.id).is_some_and(|m| m.attached == me_id && me_id != 0))
            && k.worn.as_ref().is_none_or(|f| at(v.id).is_some_and(|m| m.attached != 0 && self.idx(m.attached).is_some_and(|i| self.fits_at(f, i, me, me_id))))
            && (!k.makes_mana || d.makes_mana()) && (!k.taps || d.r.act.iter().any(|a| a.tap) || d.r.mana.iter().any(|a| !a.no_tap) || d.r.arbor)
            && (!k.stout || v.t > v.p)
            && (!k.swollen || at(v.id).is_some_and(|m| m.p > m.base[0] + m.tset[0]))
            && (!k.mono || v.colors.count_ones() == 1)
            && (!k.hurt || at(v.id).is_some_and(|m| m.dmg > 0)) && (!k.settled || at(v.id).is_some_and(|m| m.born != self.turn)) && (!k.calm || !v.attacked)
            && (!k.toxic || d.r.toxic > 0)
            && k.historic.is_none_or(|x| x == (v.types & ARTIFACT != 0 || v.legendary || v.subs & self.db.sub_bit("Saga") != 0 || d.kind_of("Saga")))
    }
    /// How many cards like that lie in q's graveyard. "Another": the source's own card isn't counted if it lies there, anything else is another one.
    pub(super) fn lying(&self, f: &Filter, q: u8, c: &Ctx) -> i32 {
        let other = f.0.iter().any(|f| f.other);
        let of = |k: CardId| self.fits(f, &self.plain_view(k, q), c.ctrl, if other { u32::MAX } else { 0 });
        let gy = &self.pl[q as usize].gy;
        let own = other && self.idx(c.src.id).is_none() && gy.contains(&c.src.real) && of(c.src.real);
        gy.iter().filter(|&&k| of(k)).count() as i32 - own as i32
    }
    pub(super) fn apply_sets(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::Track { to: Way::Excess, fx } => {
                (self.excess, self.named.over) = (0, [0; 8]);
                self.run(fx, c);
            }
            Fx::Track { to, fx } => {
                // (cards of one name are alike: what each pile has more of than before has moved there)
                let pile = |g: &Game| -> Vec<Vec<CardId>> {
                    g.pl.iter().map(|q| match to {
                        Way::Graveyard => q.gy.clone(), Way::Hand => q.hand.clone(),
                        Way::Exile => q.gone.iter().copied().chain(q.exile.iter().map(|e| e.card)).collect(),
                        _ => vec![],
                    }).collect()
                };
                let field: Vec<View> = if matches!(to, Way::Left | Way::Battlefield) { (0..self.bf.len()).map(|i| self.view(i)).collect() } else { vec![] };
                let mut was = pile(self);
                let tossed = self.named.seven.tossed.len();
                // (what is in it may still ask for what was moved before)
                self.run(fx, c);
                if self.over { return }
                let mut out = vec![];
                match to {
                    Way::Discarded => out.extend(self.named.seven.tossed.iter().skip(tossed)),
                    Way::Left => out.extend(field.into_iter().filter(|v| self.idx(v.id).is_none())),
                    Way::Battlefield => out.extend((0..self.bf.len()).filter(|&i| field.iter().all(|v| v.id != self.bf[i].id)).map(|i| self.view(i))),
                    _ => for (q, now) in pile(self).into_iter().enumerate() {
                        for k in now { if let Some(j) = was[q].iter().position(|&x| x == k) { was[q].swap_remove(j); } else { out.push(self.card_view(k, q as u8)) } }
                    },
                }
                self.moved = out;
            }
            Fx::ForEach { who, fx } => {
                let that = c.that;
                for q in self.by_turn(self.players(who, c)) {
                    c.that = q;
                    self.run(fx, c);
                    if self.over { return }
                }
                c.that = that;
            }
            Fx::ForAll { f, moved, fx } => {
                let of: Vec<View> = if *moved { self.moved.iter().copied().filter(|v| self.fits(f, v, me, c.src.id)).collect() } else { self.each(f, c).into_iter().map(|id| self.view(self.idx(id).unwrap())).collect() };
                let it = c.it;
                for v in of {
                    c.it = self.idx(v.id).map_or(v, |i| self.view(i));
                    self.run(fx, c);
                    if self.over { return }
                }
                c.it = it;
            }
            Fx::TargetPlayers { opp, max, fx } => {
                let most = max.as_ref().map_or(99, |n| self.num(n, c));
                let w = self.weights(me);
                let mut all: Vec<u8> = self.opps(me).into_iter().filter(|&q| !self.has(q, |r| r.player_hexproof)).collect();
                // (the most dangerous first, where not all of them can be chosen)
                all.sort_by(|&a, &b| w[b as usize].total_cmp(&w[a as usize]));
                if !opp { all.push(me) }
                let (src, it, x, n) = (c.src, c.it, c.x, c.n);
                let mut of: Vec<u8> = vec![];
                let title = self.titled(me, || format!("Target this player? ({})", self.words(fx)));
                for q in all {
                    if of.len() as i32 >= most { break }
                    let go = |g: &mut Game, k: usize| if k == 1 {
                        let mut c = Ctx { ctrl: me, src, it, that: q, x, n, used: vec![], counting: false };
                        g.run(fx, &mut c);
                    };
                    if self.ask_each(me, &title, Some(src.card), 2, |g, k| if k == 0 { Pick::Text(format!("Not {}", g.name(q))) } else { Pick::Player(q) }, go) == 1 { of.push(q) }
                    if self.over { return }
                }
                for q in self.by_turn(of) {
                    say!(self, "    target: {}", self.name(q));
                    if q != me { self.crime(me) }
                    let mut c = Ctx { ctrl: me, src, it, that: q, x, n, used: vec![], counting: false };
                    self.run(fx, &mut c);
                    if self.over { return }
                }
            }
            _ => unreachable!(),
        }
    }
}
