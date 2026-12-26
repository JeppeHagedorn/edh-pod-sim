//! A second opinion: at each decision of one seat, Monte Carlo looks at what the default pilot is about to do and at its other candidates.
//! It is only noted down (`podsim differ`), or followed where the decision is of certain kinds (`podsim split`), so that what Monte Carlo
//! gains can be split up. Unlike a seat of `Mc`, such a seat keeps every rule of the default pilot, and the game's own random numbers are
//! never used: as long as nothing is followed, the game is the default pilot's.
//! A deck that says `duel` has it as part of the default pilot, but only once a single opponent is left (`Game::duel`).
use crate::db::{CardId, CREATURE, MENACE, ONE_BLOCKER, THREE_BLOCKERS};
use crate::game::*;
use crate::human::Pick;
use crate::pilot::{COPIED, TRIALS};
use std::cell::RefCell;

/// What a difference is about: the default pilot's play against the other one.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
#[repr(u8)]
pub enum Kind {
    /// a commander is cast by one of the two and not by the other
    Commander,
    /// the same card or ability, on another target or with another X or mode
    Target,
    /// two spells
    Spell,
    /// two plays, at least one of them an ability (equipping, cycling ... too)
    Ability,
    /// the default pilot plays something, Monte Carlo would rather do nothing (more) in this main phase
    Hold,
    /// the other way round
    More,
    Attack,
    /// at the end of somebody else's turn
    EndStep,
    /// at instant speed during combat
    Trick,
    /// a choice as something resolves (`try_each`)
    Choice,
    /// who blocks what: no block, one more or one less
    Block,
}
use Kind::*;
pub const KINDS: [(Kind, &str); 11] = [(Commander, "commander"), (Target, "target"), (Spell, "spell"), (Ability, "ability"), (Hold, "hold"), (More, "more"),
    (Attack, "attack"), (EndStep, "endstep"), (Trick, "trick"), (Choice, "choice"), (Block, "block")];
pub fn bit(k: Kind) -> u16 { 1 << k as u8 }
/// What a seat of `Mc` decides by Monte Carlo.
pub const MAIN: u16 = 0b111_1111;

/// More permanents than this and nobody is asked: playouts take seconds.
const CROWD: usize = 100;
/// A question that has copied so many permanents stops (not a clock: a seed always gives the same game).
const LIMIT: u64 = 3_000_000;

#[derive(Clone, Copy)]
pub struct Second {
    pub seat: u8,
    /// which kinds are asked about
    pub kinds: u16,
    /// play what Monte Carlo prefers?
    pub follow: bool,
    /// how many plays are compared, the default pilot's included
    pub top: usize,
    pub rollouts: u32,
    pub rounds: u32,
    /// where the two differ: so many new playouts of just these two (0: none). A seat that follows then does so only if they agree
    pub check: u32,
    pub check_rounds: u32,
}

/// ... and what that may cost: `CROWD` and `LIMIT` of these questions (a few games with huge boards took most of the time).
const DUEL_CROWD: usize = 50;
const DUEL_LIMIT: u64 = 60_000;
/// For a deck with `duel`: what it does in its own turn, three playouts of each play to the end of this turn.
const DUEL: Second = Second { seat: 0, kinds: MAIN, follow: true, top: 4, rollouts: 3, rounds: 0, check: 0, check_rounds: 0 };

/// One difference.
#[derive(Clone, Debug)]
pub struct Diff {
    pub turn: u32,
    /// whose turn
    pub active: u8,
    pub kind: Kind,
    pub ours: String,
    pub other: String,
    /// the card that the difference is about: the one that is played by one of the two, the default pilot's first
    pub cards: (String, String),
    /// the default pilot's own estimates of the two (score over passing), where there are any
    pub score: Option<(f32, f32)>,
    /// the first playouts: the other play's mean less the default's (the best of several, so too high)
    pub first: f64,
    /// the new playouts: mean of the difference and its standard error
    pub gain: f64,
    pub se: f64,
    pub followed: bool,
}
#[derive(Clone, Default)]
pub struct Notes {
    /// questions of each sort: main phase, attack, end step, trick, choice, blocks (filed under Spell, Attack, EndStep, Trick, Choice, Block)
    pub asked: [u32; KINDS.len()],
    pub diffs: Vec<Diff>,
    pub crowded: u32,
}
thread_local! {
    static NOTES: RefCell<Notes> = RefCell::default();
    // the options of the choice that is about to be made, in words
    static WORDS: RefCell<Vec<String>> = const { RefCell::new(vec![]) };
}
/// The notes of this thread since the last call.
pub fn take_notes() -> Notes { NOTES.with(|n| std::mem::take(&mut *n.borrow_mut())) }

/// One of the plays to compare.
pub(crate) struct Option_ {
    pub kind: Kind,
    pub words: String,
    pub card: String,
    pub score: Option<f32>,
}

impl Game {
    /// Is there a second opinion on what p decides now?
    pub(crate) fn asks_second(&self, p: u8) -> bool {
        self.second.is_some_and(|s| s.seat == p) && self.at_table()
    }
    fn at_table(&self) -> bool { self.depth == 0 && !self.playout && !self.hidden && !self.over }
    /// Against the last opponent the default pilot of some decks plays its own turn by a few short playouts. (With more players they cost
    /// several times as much: longer turns, and more of them.)
    pub(crate) fn duel(&self, p: u8) -> Option<Second> { self.duel_hint(p).filter(|_| !self.is_human(p)) }
    /// ... and so does the hint for a person with such a deck.
    pub(crate) fn duel_hint(&self, p: u8) -> Option<Second> {
        (self.deck(p).duel && self.at_table() && self.opps(p).len() == 1 && !self.searches(p)).then_some(Second { seat: p, ..DUEL })
    }
    fn watched(&self, p: u8) -> Option<Second> { self.second.filter(|_| self.asks_second(p)) }
    /// Compares the options (the default pilot's first) and says which one to take. `go` plays one on a copy to the end of the turn, or up to
    /// where `finish_turn` goes on. `noted`: it is written down.
    fn second_best(&self, p: u8, s: Second, noted: bool, filed: Kind, all: Vec<Option_>, go: &dyn Fn(&mut Game, usize)) -> usize {
        let on: Vec<usize> = (0..all.len()).filter(|&k| k == 0 || s.kinds & bit(all[k].kind) != 0).take(s.top).collect();
        if on.len() < 2 { return 0 }
        let (crowd, limit, least) = if noted { (CROWD, LIMIT, 4) } else { (DUEL_CROWD, DUEL_LIMIT, 1) };
        if self.bf.len() > crowd { if noted { NOTES.with(|n| n.borrow_mut().crowded += 1) } return 0 }
        if noted { NOTES.with(|n| n.borrow_mut().asked[filed as usize] += 1) }
        let trials = TRIALS.with(|t| t.get());
        // (from the position alone, so that asking changes nothing)
        let mut r = Rng(self.rng.0 ^ 0x2D0B_1E5F_77C3_A941 ^ (self.turn as u64) << 40 ^ (self.bf.len() as u64) << 20 ^ filed as u64);
        let (first, second) = (r.next(), r.next());
        let play = |k: usize, seed: u64, rounds: u32| {
            let mut g = self.determinized(p, seed);
            let end = g.turn + rounds * g.pl.iter().filter(|q| q.alive).count() as u32;
            go(&mut g, k);
            g.play_on(p, end) as f64
        };
        let start = COPIED.with(|t| t.get());
        let spent = || COPIED.with(|t| t.get()) - start > limit;
        let mut sum = vec![0.0; on.len()];
        let mut live = vec![true; on.len()];
        let mut n = 0;
        for r in 0..s.rollouts {
            for (i, &k) in on.iter().enumerate() { if live[i] { sum[i] += play(k, first.wrapping_add(r as u64 * 0x9E37), s.rounds) } }
            n = r + 1;
            if n >= least && spent() { break }
            if n % 16 == 0 {
                let top = (0..on.len()).filter(|&i| live[i]).map(|i| sum[i]).fold(f64::MIN, f64::max);
                // (the default's own play stays: it is what the best one is compared with)
                for i in 1..on.len() { if top - sum[i] > 0.6 * (n as f64).sqrt() { live[i] = false } }
            }
        }
        let b = (0..on.len()).filter(|&i| live[i]).fold(0, |b, i| if sum[i] > sum[b] { i } else { b });
        let mut take = b;
        if b > 0 {
            let start = COPIED.with(|t| t.get());
            let mut d: Vec<f64> = vec![];
            for r in 0..s.check {
                let seed = second.wrapping_add(r as u64 * 0x9E37);
                d.push(play(on[b], seed, s.check_rounds) - play(0, seed, s.check_rounds));
                if r >= 7 && COPIED.with(|t| t.get()) - start > 2 * LIMIT { break }
            }
            let m = d.len() as f64;
            let mean = if d.is_empty() { 0.0 } else { d.iter().sum::<f64>() / m };
            let se = if d.len() < 2 { 0.0 } else { (d.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (m - 1.0) / m).sqrt() };
            if !s.follow || s.check > 0 && mean <= 0.0 { take = 0 }
            let (o, x) = (&all[0], &all[on[b]]);
            if noted { NOTES.with(|t| t.borrow_mut().diffs.push(Diff {
                turn: self.turn, active: self.active, kind: x.kind, ours: o.words.clone(), other: x.words.clone(), cards: (o.card.clone(), x.card.clone()),
                score: o.score.zip(x.score), first: (sum[b] - sum[0]) / n as f64, gain: mean, se, followed: take > 0,
            })) }
        }
        TRIALS.with(|t| t.set(trials));
        on[take]
    }
    /// On to the given turn, and what p's position is worth then. (`passed_on`: the turn is already over)
    fn play_on(mut self, p: u8, end: u32) -> f32 {
        if self.phase == Phase::Combat && self.bf.iter().any(|m| m.attacking.is_some()) {
            // in the middle of an attack: it goes on with the blocks that were made
            let set: Vec<(u32, u8, Vec<u32>)> = self.bf.iter().filter_map(|m| Some((m.id, m.attacking?))).filter_map(|(id, q)| {
                if self.unblocked.contains(&id) { return Some((id, q, vec![])) }
                self.fights.iter().find(|f| f.0 == id).map(|f| (id, q, f.1.clone()))
            }).collect();
            if self.before_blocks { self.fight_on(None) } else if !set.is_empty() { self.fight_on(Some(&set)) }
            self.fought();
        }
        if self.end_step || self.aside && self.phase == Phase::Main2 { self.rest_of_turn() } else { self.finish_turn() }
        while !self.over && self.pl[p as usize].alive && self.turn < end {
            self.begin_turn();
            self.finish_turn();
        }
        self.outcome(p)
    }
    /// The combat of a copy is over.
    fn fought(&mut self) {
        self.before_blocks = false;
        self.declaring = false;
        self.fights.clear();
        self.unblocked.clear();
        if !self.over { self.end_combat() }
        // (more combats after this one)
        if self.extra_combat > 0 && !self.over && self.pl[self.active as usize].alive {
            self.extra_combat -= 1;
            self.combats(None);
        }
        self.phase = Phase::Main2;
    }

    // ---- where it is asked
    /// `ours`: the default pilot's play in this main phase (`Pass`: none), `r`: its candidates.
    pub(crate) fn second_main(&self, p: u8, r: &[(f32, Action)], ours: Action) -> Action {
        let ours = self.duel(p).map_or(ours, |s| self.main_by(p, s, false, r, ours));
        self.watched(p).map_or(ours, |s| self.main_by(p, s, true, r, ours))
    }
    pub(crate) fn main_by(&self, p: u8, s: Second, noted: bool, r: &[(f32, Action)], ours: Action) -> Action {
        let mut o: Vec<Action> = vec![ours];
        if ours != Action::Pass { o.push(Action::Pass) }
        // (the default pilot's best ones, as far as they are of a kind that is asked for)
        for x in r.iter().filter(|x| x.0 > -4.0) { if o.len() < s.top && !o.contains(&x.1) && s.kinds & bit(self.kind_of(p, ours, x.1)) != 0 { o.push(x.1) } }
        let words = |a: Action| if noted { (self.in_words(p, a), self.about(p, a)) } else { Default::default() };
        let all = o.iter().map(|&a| { let (words, card) = words(a); Option_ { kind: self.kind_of(p, ours, a), words, card, score: if a == Action::Pass { Some(0.0) } else { r.iter().find(|x| x.1 == a).map(|x| x.0) } } }).collect();
        o[self.second_best(p, s, noted, Spell, all, &|g, k| if o[k] == Action::Pass { g.passed = true } else { g.act(p, o[k]) })]
    }
    pub(crate) fn second_attack(&self, p: u8, mut r: Vec<(f32, Vec<(u32, u8)>)>) -> Vec<(u32, u8)> {
        for (s, noted) in [(self.duel(p), false), (self.watched(p), true)] {
            let Some(s) = s.filter(|_| r.len() > 1) else { continue };
            let mut o: Vec<usize> = (0..r.len()).collect();
            if let Some(none) = r.iter().position(|x| x.1.is_empty()).filter(|&k| k >= s.top) { o.swap(none, s.top - 1) }
            o.truncate(s.top);
            let all = o.iter().map(|&k| Option_ { kind: Attack, words: if noted { self.attack_words(&r[k].1) } else { String::new() }, card: String::new(), score: Some(r[k].0) }).collect();
            let k = o[self.second_best(p, s, noted, Attack, all, &|g, k| { g.combats(Some(r[o[k]].1.clone())); g.passed = true; })];
            let best = r.remove(k);
            r.insert(0, best);
        }
        r.swap_remove(0).1
    }
    pub(crate) fn second_end(&self, p: u8, r: &[(f32, Action)], ours: Action) -> Action {
        if !self.asks_second(p) { return ours }
        let o = self.with_pass(r, ours, 0.0);
        let all = o.iter().map(|x| Option_ { kind: EndStep, words: self.in_words(p, x.1), card: self.about(p, x.1), score: Some(x.0) }).collect();
        o[self.second_best(p, self.second.unwrap(), true, EndStep, all, &|g, k| {
            if o[k].1 != Action::Pass { g.act(p, o[k].1) }
            g.end_step_but(Some(p));
        })].1
    }
    /// `base`: how the fight goes without a trick.
    pub(crate) fn second_trick(&self, p: u8, r: &[(f32, Action)], base: f32, ours: Action, blocks: Option<&[(u32, u8, Vec<u32>)]>) -> Action {
        if !self.asks_second(p) { return ours }
        let o = self.with_pass(r, ours, base);
        let all = o.iter().map(|x| Option_ { kind: Trick, words: self.in_words(p, x.1), card: self.about(p, x.1), score: Some(x.0 - base) }).collect();
        o[self.second_best(p, self.second.unwrap(), true, Trick, all, &|g, k| {
            if o[k].1 != Action::Pass { g.act(p, o[k].1) }
            if g.over { return }
            g.fight_on(blocks);
            g.fought();
        })].1
    }
    /// `blocks`: with those the default pilot has chosen for q (players after q in turn order haven't blocked yet).
    pub(crate) fn second_blocks(&self, q: u8, blocks: &mut Vec<(u32, u8, Vec<u32>)>) {
        if !self.asks_second(q) || self.second.unwrap().kinds & bit(Block) == 0 { return }
        type Blocks = Vec<(u32, u8, Vec<u32>)>;
        let used: Vec<u32> = blocks.iter().flat_map(|b| b.2.clone()).collect();
        let at: Vec<usize> = (0..blocks.len()).filter(|&k| blocks[k].1 == q && self.idx(blocks[k].0).is_some()).collect();
        let mut o: Vec<Blocks> = vec![blocks.clone()];
        let mut add = |f: &dyn Fn(&mut Blocks)| {
            let mut b = blocks.clone();
            f(&mut b);
            self.forced_blocks(q, &mut b);
            if !o.contains(&b) && o.len() < 16 { o.push(b) }
        };
        add(&|b| for &k in &at { b[k].2.clear() });
        for &k in at.iter().filter(|&&k| !blocks[k].2.is_empty()) { add(&|b| b[k].2.clear()) }
        for &k in at.iter().filter(|_| !self.one_fighter() || used.is_empty()) {
            let a = &self.bf[self.idx(blocks[k].0).unwrap()];
            if a.kw & ONE_BLOCKER != 0 && !blocks[k].2.is_empty() || a.kw & (MENACE | THREE_BLOCKERS) != 0 && blocks[k].2.is_empty() { continue }
            for m in self.bf.iter().filter(|m| m.ctrl == q && !used.contains(&m.id) && self.may_block(m, a)) { add(&|b| b[k].2.push(m.id)) }
        }
        if o.len() < 2 { return }
        let w = self.weights(q);
        let go = |g: &mut Game, b: &Blocks| {
            let mut b = b.clone();
            for r in g.opps(g.active).into_iter().skip_while(|&r| r != q).skip(1) { g.choose_blocks(r, &mut b) }
            g.fight_on(Some(&b));
        };
        let score = |b: &Blocks| { let mut g = self.probe(); go(&mut g, b); g.settle(); g.score(q, &w) };
        let base = score(&o[0]);
        let mut r: Vec<(f32, Blocks)> = o.drain(1..).map(|b| (score(&b) - base, b)).collect();
        r.sort_by(|a, b| b.0.total_cmp(&a.0));
        r.insert(0, (0.0, o.remove(0)));
        let words = |b: &Blocks| {
            let l: Vec<String> = b.iter().filter(|x| x.1 == q && !x.2.is_empty()).map(|x| format!("{} by {}", self.standing(x.0), x.2.iter().map(|&k| self.standing(k)).collect::<Vec<_>>().join(" + "))).collect();
            if l.is_empty() { "no block".into() } else { l.join("; ") }
        };
        let all = r.iter().map(|x| Option_ { kind: Block, words: words(&x.1), card: String::new(), score: Some(x.0) }).collect();
        let k = self.second_best(q, self.second.unwrap(), true, Block, all, &|g, k| { go(g, &r[k].1); g.fought() });
        *blocks = r.swap_remove(k).1;
    }
    /// The options of a choice, v: their scores by the default pilot, ours: its choice.
    pub(crate) fn second_choice(&self, p: u8, v: &[f32], ours: usize, place: &std::panic::Location, go: &dyn Fn(&mut Game, usize)) -> usize {
        let words = WORDS.with(|w| std::mem::take(&mut *w.borrow_mut()));
        let mut o: Vec<usize> = (0..v.len()).collect();
        o.sort_by(|&a, &b| (b == ours).cmp(&(a == ours)).then(v[b].total_cmp(&v[a])));
        let file = place.file().rsplit(['/', '\\']).next().unwrap_or("");
        let title = words.first().filter(|_| words.len() == v.len() + 1).cloned().unwrap_or_else(|| format!("{file}:{}", place.line()));
        let word = |k: usize| words.get(k + 1).filter(|_| words.len() == v.len() + 1).cloned().unwrap_or_else(|| format!("option {k}"));
        let all = o.iter().map(|&k| Option_ { kind: Choice, words: format!("{title}: {}", word(k)), card: title.clone(), score: Some(v[k]) }).collect();
        o[self.second_best(p, self.second.unwrap(), true, Choice, all, &|g, k| { go(g, o[k]); g.settle() })]
    }
    /// The options of `ask_each`, for the notes.
    pub(crate) fn say_options(&self, title: &str, about: Option<CardId>, n: usize, show: &dyn Fn(&Game, usize) -> Pick) {
        let t = about.map_or(title.to_string(), |c| format!("{title} [{}]", self.def(c).name).trim_start().to_string());
        WORDS.with(|w| *w.borrow_mut() = [t].into_iter().chain((0..n).map(|k| self.pick_words(&show(self, k)))).collect());
    }
    /// (whether they were used or not: the next choice may have no words of its own)
    pub(crate) fn forget_options(&self) { if self.second.is_some() { WORDS.with(|w| w.borrow_mut().clear()) } }

    // ---- words
    fn with_pass(&self, r: &[(f32, Action)], ours: Action, pass: f32) -> Vec<(f32, Action)> {
        let v = |a: Action| r.iter().find(|x| x.1 == a).map_or(pass, |x| x.0);
        let mut o = vec![(v(ours), ours)];
        if ours != Action::Pass { o.push((pass, Action::Pass)) }
        let mut r: Vec<(f32, Action)> = r.iter().copied().filter(|x| x.1 != ours && x.1 != Action::Pass && x.0 > pass - 4.0).collect();
        r.sort_by(|a, b| b.0.total_cmp(&a.0));
        o.extend(r);
        o
    }
    fn commands(&self, p: u8, a: Action) -> bool {
        a == Action::Swift || a.cast().is_some_and(|(f, _)| self.from_card(p, f).is_some_and(|c| self.deck(p).leads(c)))
    }
    fn kind_of(&self, p: u8, ours: Action, a: Action) -> Kind {
        let same = match (ours, a) {
            (Action::Ability(i, k, _), Action::Ability(j, l, _)) => i == j && k == l,
            (Action::Equip(i, _), Action::Equip(j, _)) => i == j,
            (Action::Protect(i, _), Action::Protect(j, _)) => i == j,
            _ => ours.cast().zip(a.cast()).is_some_and(|((f, _), (g, _))| f == g),
        };
        let ability = |a: Action| a.cast().is_none() && !matches!(a, Action::Protect(..) | Action::Land(_));
        if same { Target } else if self.commands(p, ours) != self.commands(p, a) { Commander } else if a == Action::Pass { Hold } else if ours == Action::Pass { More }
        else if ability(ours) || ability(a) { Ability } else { Spell }
    }
    /// The card that a play is about.
    fn about(&self, p: u8, a: Action) -> String {
        let q = &self.pl[p as usize];
        let perm = |id: u32| self.idx(id).map(|i| self.bf[i].card);
        let c = match a {
            Action::Cast(f, _) | Action::At(f, ..) | Action::Land(f) => self.from_card(p, f),
            Action::Ability(id, ..) | Action::Equip(id, _) | Action::Crew(id) => perm(id),
            Action::GyAbility(g, _) => q.gy.get(g).copied(),
            Action::Cycle(h) | Action::HandAbility(h, _) | Action::HandAbilityX(h, ..) | Action::Protect(h, _) => q.hand.get(h).copied(),
            Action::Swift => Some(self.deck(p).commander),
            Action::Combo(k) => return self.db.combos[k].name.clone(),
            _ => None,
        };
        c.map_or("-".into(), |c| self.def(c).name.clone())
    }
    fn standing(&self, id: u32) -> String {
        self.idx(id).map_or("?".into(), |i| { let m = &self.bf[i]; format!("{} {}{} ({})", self.def(m.card).name, m.p, if m.types & CREATURE != 0 { format!("/{}", m.t) } else { String::new() }, self.name(m.ctrl)) })
    }
    fn in_words(&self, p: u8, a: Action) -> String {
        match a {
            Action::At(f, x, t) => format!("{}{} on {}", self.from_card(p, f).map_or("?", |c| self.def(c).name.as_str()), if x != 0 { format!(" ({x})") } else { String::new() }, if t & PLAYER != 0 { self.name((t & 7) as u8).to_string() } else { self.standing(t) }),
            Action::Cast(_, x) if x != 0 => format!("{} ({x})", self.show(p, a)),
            Action::Ability(_, k, x) => format!("{} {}{}", self.show(p, a), k + 1, if x == 0 { String::new() } else if let Some(i) = self.idx(x as u32).filter(|_| x > 30) { format!(" with {}", self.def(self.bf[i].card).name) } else { format!(" ({x})") }),
            Action::Equip(_, t) if t != 0 => format!("{} ({})", self.show(p, a), self.standing(t)),
            _ => self.show(p, a),
        }
    }
    fn attack_words(&self, o: &[(u32, u8)]) -> String {
        if o.is_empty() { return "nobody attacks".into() }
        self.opps(self.active).into_iter().filter_map(|q| {
            let l: Vec<String> = o.iter().filter(|x| x.1 == q).filter_map(|x| self.idx(x.0)).map(|i| format!("{} {}/{}", self.def(self.bf[i].card).name, self.bf[i].p, self.bf[i].t)).collect();
            (!l.is_empty()).then(|| format!("{} (life {}): {}", self.name(q), self.pl[q as usize].life, l.join(", ")))
        }).collect::<Vec<_>>().join("; ")
    }
    fn pick_words(&self, k: &Pick) -> String {
        match k {
            Pick::Perm(id) => self.standing(*id),
            Pick::Player(q) => self.name(*q).to_string(),
            Pick::Card(c) | Pick::Hand(c) => self.def(*c).name.clone(),
            Pick::Text(s) => s.clone(),
            Pick::With(k, s) => format!("{} {s}", self.pick_words(k)),
        }
    }
}
