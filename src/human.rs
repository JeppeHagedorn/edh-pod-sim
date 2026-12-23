//! A person in one seat, for the web page. The game is replayed from its seed with the list of moves made so far; at the
//! first decision without a move it stops and says what can be chosen. Every decision goes through `decide`; effects ask with
//! `choose_card`, `choose_perm`, `choose_mode`, `ask_each`... (one line instead of the pilot's own choice, which becomes the
//! hint and isn't worked out before it is needed), windows for instants with `human_act`.
use crate::db::*;
use crate::game::*;
use crate::pilot::Target;
use crate::say;
use serde::{Deserialize, Serialize};

/// More options than this aren't all tried for the hint.
const HINTED: usize = 16;
/// The same question comes this often in a turn before it offers to leave the rest to the pilot.
const PATIENCE: usize = 3;

#[derive(Clone, Debug, PartialEq, Deserialize, Serialize)]
pub enum Move {
    /// index into the choices of an "act" question
    #[serde(rename = "act")]
    Act(usize),
    /// indices into the options of a "pick" question, in the order they were picked
    #[serde(rename = "pick")]
    Pick(Vec<usize>),
    /// the same, and for every question this turn that is just like it (a crowd of equal triggers)
    #[serde(rename = "same")]
    Same(Vec<usize>),
    /// the answer to an "act" or "attack" question: nothing now, and nothing later until then
    #[serde(rename = "pass")]
    Pass(Pause),
    /// (creature, player)
    #[serde(rename = "attack")]
    Attack(Vec<(u32, u8)>),
    /// (blocker, attacker)
    #[serde(rename = "block")]
    Block(Vec<(u32, u32)>),
}
/// How long "act" and "attack" questions stay away. Blocks and choices are still asked, and what aims at the person (`human_answer`)
/// except with `All`; the answer `Turn` or `Mine` to such a question silences those too for the turn.
#[derive(Clone, Copy, Debug, PartialEq, Deserialize, Serialize)]
pub enum Pause {
    /// the rest of this turn, whosever it is
    #[serde(rename = "turn")]
    Turn,
    /// until the person's next turn
    #[serde(rename = "mine")]
    Mine,
    /// the same, and not even asked about what aims at the person or theirs
    #[serde(rename = "all")]
    All,
}
/// Something that can be chosen.
#[derive(Clone, Debug, PartialEq)]
pub enum Pick {
    /// a permanent, by its id
    Perm(u32),
    Player(u8),
    /// a card somewhere else: library, graveyard, exile, revealed
    Card(CardId),
    /// a card in the person's own hand
    Hand(CardId),
    Text(String),
    /// one of the above with something to say about it
    With(Box<Pick>, String),
}
impl Pick {
    pub fn with(self, s: impl Into<String>) -> Pick { Pick::With(Box::new(self), s.into()) }
}
/// A `Pick` as the page gets it.
#[derive(Clone, Default, Debug, PartialEq, Serialize)]
pub struct Opt {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub perm: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub player: Option<u8>,
    /// of a permanent too
    #[serde(skip_serializing_if = "Option::is_none")]
    pub card: Option<CardId>,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub hand: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub text: Option<String>,
}
#[derive(Clone, Copy, Debug, PartialEq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum When { Main1, Main2, Tricks, End, Respond }
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Choice {
    /// pass, land, cast, ability, equip, cycle
    pub kind: &'static str,
    pub card: Option<CardId>,
    /// the permanent it belongs to (0: none)
    pub on: u32,
    /// the permanent it goes on, or that is sacrificed or tapped for it (0: none)
    pub to: u32,
    pub cost: i32,
    /// "X = 3", "kicked", ...
    pub how: String,
}
#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(tag = "ask", rename_all = "lowercase")]
pub enum Ask {
    /// one play, or none (always the first choice). `card`: what it is about (the spell to respond to)
    Act { when: When, title: String, card: Option<CardId>, choices: Vec<Choice>, hint: usize },
    /// `min` to `max` of the options. `card`: whose effect it is
    Pick { title: String, card: Option<CardId>, options: Vec<Opt>, min: usize, max: usize, hint: Vec<usize> },
    /// who can attack, and what the pilot would do
    Attack { can: Vec<u32>, opps: Vec<u8>, hint: Vec<(u32, u8)> },
    /// each attacker with the creatures that can block it
    Block { attackers: Vec<(u32, Vec<u32>)>, hint: Vec<(u32, u32)> },
    /// nobody's decision: Monte Carlo has used up what this request may think; ask again with the tape so far
    Think,
}
/// What Monte Carlo chose so far, so that a replay doesn't think again.
#[derive(Clone, Default)]
pub struct Tape {
    /// (moves the person had made by then, choice)
    pub done: Vec<(usize, u8)>,
    pub at: usize,
    /// new decisions allowed
    pub left: u32,
}
#[derive(Clone)]
pub struct Human {
    pub seat: u8,
    pub moves: Vec<Move>,
    pub next: usize,
    pub ask: Option<Ask>,
    /// the log and the table up to the question
    pub log: Vec<String>,
    pub snaps: Vec<Snap>,
    /// who is blocked by whom then
    pub fights: Vec<(u32, Vec<u32>)>,
    /// passed until then, and the turn it was said
    pub skip: Option<(Pause, u32)>,
    /// `Move::Same`: the turn, title, card, options and answer
    pub same: Vec<(u32, String, Option<CardId>, Vec<Opt>, Vec<usize>)>,
    /// the question (turn, title, card), how often it came this turn, and whether the pilot answers it from now on
    pub crowd: Vec<(u32, String, Option<CardId>, usize, bool)>,
    /// targets chosen for the spell or ability that resolves now (its card, what it may target): more of its effects are about the same ones
    pub aimed: Vec<(CardId, String, u32)>,
    /// a loop or combo of the person's runs by itself
    pub busy: bool,
    /// passed even on what aims at the person, for this turn
    pub deaf: u32,
    /// whose effect is being carried out, permanents the person was just asked about, combos let go (turn, question)
    pub by: Option<(CardId, u8)>,
    pub heard: Vec<u32>,
    pub let_go: Vec<(u32, String)>,
    /// tests: answers by itself, and keeps the questions
    pub auto: Option<(Auto, Vec<Ask>)>,
}
#[derive(Clone)]
pub enum Auto { Hints, Random(Rng),
    /// plays lands only and says no to every instant: the most questions
    Holds }
impl Human {
    pub fn new(seat: u8, moves: Vec<Move>) -> Human {
        Human { seat, moves, next: 0, ask: None, log: vec![], snaps: vec![], fights: vec![], skip: None, same: vec![], crowd: vec![], aimed: vec![], busy: false, deaf: 0, by: None, heard: vec![], let_go: vec![], auto: None }
    }
}
impl Auto {
    fn answer(&mut self, a: &Ask) -> Move {
        if let (Auto::Holds, Ask::Act { choices, .. }) = (&*self, a) { return Move::Act(choices.iter().position(|c| c.kind == "land").unwrap_or(0)) }
        let Auto::Random(r) = self else { return a.hint() };
        match a {
            Ask::Act { choices, .. } => match r.below(40) { 0 => Move::Pass(Pause::Turn), 1 => Move::Pass(Pause::Mine), 2..=9 => Move::Act(0), _ => Move::Act(r.below(choices.len())) },
            Ask::Pick { options, min, max, .. } => {
                let mut v: Vec<usize> = (0..options.len()).collect();
                r.shuffle(&mut v);
                v.truncate(min + r.below(max - min + 1));
                if r.below(8) == 0 { Move::Same(v) } else { Move::Pick(v) }
            }
            Ask::Attack { can, opps, .. } => Move::Attack(can.iter().filter_map(|&c| { let k = r.below(opps.len() + 1); opps.get(k).map(|&q| (c, q)) }).collect()),
            Ask::Block { attackers, .. } => Move::Block(attackers.iter().flat_map(|a| a.1.iter().map(move |&b| (b, a.0))).filter(|_| r.below(3) == 0).collect()),
            Ask::Think => Move::Act(0),
        }
    }
}
impl Ask {
    /// The move that follows the hint.
    pub fn hint(&self) -> Move {
        match self {
            Ask::Act { hint, .. } => Move::Act(*hint),
            Ask::Pick { hint, .. } => Move::Pick(hint.clone()),
            Ask::Attack { hint, .. } => Move::Attack(hint.clone()),
            Ask::Block { hint, .. } => Move::Block(hint.clone()),
            Ask::Think => Move::Act(0),
        }
    }
}

/// id, card, controller, tapped, power, toughness, attacked player (-1: none), attached to, +1/+1 counters, other
/// counters, creature, summoning sick, damage
type PermSnap = (u32, CardId, u8, u8, i32, i32, i32, u32, i32, i32, u8, u8, i32);
#[derive(Clone, Serialize)]
pub struct PlayerSnap {
    pub life: i32,
    pub alive: bool,
    pub hand: Vec<CardId>,
    pub lib: usize,
    pub gy: Vec<CardId>,
    pub cmd: bool,
    pub energy: i32,
    pub exile: Vec<CardId>,
}
#[derive(Clone, Serialize)]
pub struct Snap {
    pub turn: u32,
    pub active: u8,
    pub monarch: Option<u8>,
    pub pl: Vec<PlayerSnap>,
    pub bf: Vec<PermSnap>,
}

impl Game {
    pub fn snap(&self) -> Snap {
        Snap {
            turn: self.turn, active: self.active, monarch: self.monarch,
            pl: self.pl.iter().map(|q| PlayerSnap { life: q.life, alive: q.alive, hand: q.hand.clone(), lib: q.library.len(), gy: q.gy.clone(), cmd: q.cmd_zone, energy: q.energy,
                exile: q.exile.iter().filter(|e| e.until >= self.turn).map(|e| e.card).collect() }).collect(),
            bf: self.bf.iter().map(|m| (m.id, m.card, m.ctrl, m.tapped as u8, m.p, m.t, m.attacking.map_or(-1, |q| q as i32), m.attached, m.counters, m.charge,
                (m.types & CREATURE != 0) as u8, m.sick as u8, m.dmg)).collect(),
        }
    }
    pub fn is_human(&self, p: u8) -> bool {
        self.depth == 0 && self.human.as_ref().map_or(false, |h| h.seat == p && !h.busy)
    }
    /// The person's next move, or the question: then the game is over as far as everything that still runs is concerned.
    fn decide(&mut self, ask: impl FnOnce(&Game) -> Ask) -> Option<Move> {
        let h = self.human.as_mut()?;
        h.next += 1;
        if let Some(m) = h.moves.get(h.next - 1) { return Some(m.clone()) }
        let a = ask(self);
        let h = self.human.as_mut()?;
        let Some((auto, asked)) = &mut h.auto else { self.halt(a); return None };
        let m = auto.answer(&a);
        asked.push(a);
        h.moves.push(m.clone());
        Some(m)
    }
    /// Has the game stopped at a question?
    pub fn halted(&self) -> bool {
        self.human.as_ref().is_some_and(|h| h.ask.is_some())
    }
    /// Stops the game here: everything returns once it is over, and nothing more is logged.
    pub fn halt(&mut self, ask: Ask) {
        if self.halted() { return }
        let s = self.snap();
        let (log, snaps) = (self.log.take().unwrap_or_default(), self.snaps.take().unwrap_or_default());
        let fights = self.fights.clone();
        let h = self.human.as_mut().unwrap();
        (h.ask, h.log, h.snaps, h.fights) = (Some(ask), log, snaps, fights);
        h.snaps.push(s);
        self.over = true;
    }

    // ---- choices
    fn tell(&self, k: &Pick) -> Opt {
        let o = Opt::default();
        match k {
            Pick::Perm(id) => Opt { perm: Some(*id), card: self.idx(*id).map(|i| self.bf[i].card), ..o },
            Pick::Player(q) => Opt { player: Some(*q), ..o },
            Pick::Card(c) => Opt { card: Some(*c), ..o },
            Pick::Hand(c) => Opt { card: Some(*c), hand: true, ..o },
            Pick::Text(s) => Opt { text: Some(s.clone()), ..o },
            Pick::With(k, s) => Opt { text: Some(s.clone()), ..self.tell(k) },
        }
    }
    /// Is it all the same which of the two is chosen? (tokens in the same state)
    fn alike(&self, a: &Pick, b: &Pick) -> bool {
        let (Pick::Perm(a), Pick::Perm(b)) = (a, b) else {
            return match (a, b) { (Pick::With(a, s), Pick::With(b, t)) => s == t && self.alike(a, b), _ => a == b };
        };
        let (Some(i), Some(j)) = (self.idx(*a), self.idx(*b)) else { return a == b };
        let k = |m: &Perm| (m.card, m.orig, (m.owner, m.ctrl, m.tapped, m.sick, m.blank, m.copy, m.until, m.attached), (m.p, m.t, m.kw, m.dmg, m.counters, m.charge, m.stun), (m.attacking, m.used, m.exiled.len(), m.kept.len()));
        a == b || k(&self.bf[i]) == k(&self.bf[j]) && !self.bf.iter().any(|m| m.attached == *a || m.attached == *b)
    }
    /// `min` to `max` of these, by their places and in the order picked. Not asked when there is nothing to decide.
    /// `hint`: the pilot's choice (also what counts when nobody is asked), with a legal number of places.
    #[allow(clippy::too_many_arguments)]
    pub fn choose_some(&mut self, p: u8, title: &str, about: Option<CardId>, of: &[Pick], min: usize, max: usize, hint: impl FnOnce(&Game) -> Vec<usize>) -> Vec<usize> {
        let (n, max) = (of.len(), max.min(of.len()));
        let min = min.min(max);
        if self.over || !self.is_human(p) || max == 0 || min == max && (min == n || of.iter().all(|x| self.alike(x, &of[0]))) { return hint(self) }
        let mut options: Vec<Opt> = of.iter().map(|x| self.tell(x)).collect();
        let (turn, title) = (self.turn, &title.replace('#', self.noun(of))[..]);
        if let Some(s) = self.human.as_ref().and_then(|h| h.same.iter().find(|s| s.0 == turn && s.1 == title && s.2 == about && s.3[..] == options[..] && (min..=max).contains(&s.4.len()))) { return s.4.clone() }
        // triggers that come by the dozen
        let crowd = &mut self.human.as_mut().unwrap().crowd;
        crowd.retain(|c| c.0 == turn);
        let at = crowd.iter().position(|c| c.1 == title && c.2 == about).unwrap_or_else(|| { crowd.push((turn, title.into(), about, 0, false)); crowd.len() - 1 });
        if crowd[at].4 { return hint(self) }
        crowd[at].3 += 1;
        let rest = max == 1 && crowd[at].3 > PATIENCE;
        if rest { options.push(Opt { text: Some("Let the pilot choose for the rest of this turn".into()), ..Opt::default() }) }
        let mut hint = Some(hint);
        let mut plan = None;
        let m = self.decide(|g| {
            let mut h = hint.take().unwrap()(g);
            // always an answer that would be taken
            let raw = h.clone();
            let mut seen = vec![];
            h.retain(|k| *k < n && !seen.contains(k) && { seen.push(*k); true });
            h.truncate(max);
            for k in 0..n { if h.len() < min && !h.contains(&k) { h.push(k) } }
            if cfg!(test) && h != raw { println!("HINT {raw:?} of {n} ({min}-{max}): {title}") }
            plan = Some(h.clone());
            Ask::Pick { title: title.into(), card: about, options: options.clone(), min, max, hint: h }
        });
        let again = matches!(m, Some(Move::Same(_)));
        if rest { options.pop(); }
        match m {
            Some(Move::Pick(v) | Move::Same(v)) if rest && v == [n] => {
                if let Some(h) = &mut self.human { h.crowd[at].4 = true }
                plan.unwrap_or_else(|| hint.take().unwrap()(self))
            }
            Some(Move::Pick(v) | Move::Same(v)) if (min..=max).contains(&v.len()) && v.iter().enumerate().all(|(i, k)| *k < n && !v[..i].contains(k)) => {
                if let Some(h) = self.human.as_mut().filter(|_| again) { h.same.push((turn, title.into(), about, options, v.clone())) }
                v
            }
            _ => plan.unwrap_or_else(|| hint.take().unwrap()(self)),
        }
    }
    /// What these are, for a title ('#' stands for it).
    fn noun(&self, of: &[Pick]) -> &'static str {
        fn id(k: &Pick) -> Option<u32> { match k { Pick::Perm(id) => Some(*id), Pick::With(k, _) => id(k), _ => None } }
        let t: Vec<u8> = of.iter().filter_map(id).filter_map(|id| self.idx(id)).map(|i| self.bf[i].types).collect();
        let all = |k: u8| !t.is_empty() && t.iter().all(|t| t & k != 0);
        if all(CREATURE) { "creature" } else if all(LAND) { "land" } else if all(ARTIFACT) { "artifact" } else if all(ENCHANTMENT) { "enchantment" }
            else if all(ARTIFACT | ENCHANTMENT) { "artifact or enchantment" } else if all(CREATURE | PLANESWALKER) { "creature or planeswalker" } else { "permanent" }
    }
    /// A title with names or numbers in it, only made for a person.
    pub fn titled(&self, p: u8, f: impl FnOnce() -> String) -> String {
        if self.is_human(p) { f() } else { String::new() }
    }
    /// One of these, and the same for every such question this turn: for triggers that nobody aims one by one.
    pub fn choose_once(&mut self, p: u8, title: &str, about: Option<CardId>, of: &[Pick], hint: impl FnOnce(&Game) -> usize) -> usize {
        let k = self.choose(p, title, about, of, hint);
        if self.is_human(p) && !self.over && of.len() > 1 {
            let s = (self.turn, title.to_string(), about, of.iter().map(|x| self.tell(x)).collect::<Vec<Opt>>(), vec![k]);
            let same = &mut self.human.as_mut().unwrap().same;
            if !same.contains(&s) { same.push(s) }
        }
        k
    }
    pub fn choose_player(&mut self, p: u8, title: &str, about: Option<CardId>, of: &[u8], hint: impl FnOnce(&Game) -> Option<u8>) -> Option<u8> {
        if self.over || !self.is_human(p) { return hint(self) }
        if of.is_empty() { return None }
        let o: Vec<Pick> = of.iter().map(|&q| Pick::Player(q)).collect();
        let k = self.choose(p, title, about, &o, |g| hint(g).and_then(|h| of.iter().position(|&q| q == h)).unwrap_or(0));
        Some(of[k])
    }
    /// A number, by its place among these.
    pub fn choose_number(&mut self, p: u8, title: &str, about: Option<CardId>, of: &[i32], hint: impl FnOnce(&Game) -> usize) -> usize {
        self.ask_by(p, title, about, of.len(), |_, k| Pick::Text(of[k].to_string()), hint)
    }
    /// Several permanents, by their ids. `of`: everything the rules allow.
    #[allow(clippy::too_many_arguments)]
    pub fn choose_perms(&mut self, p: u8, title: &str, about: Option<CardId>, of: impl FnOnce(&Game) -> Vec<u32>, min: usize, max: usize, hint: impl FnOnce(&Game) -> Vec<u32>) -> Vec<u32> {
        if self.over || !self.is_human(p) { return hint(self) }
        let of = of(self);
        let o: Vec<Pick> = of.iter().map(|&id| Pick::Perm(id)).collect();
        self.choose_some(p, title, about, &o, min, max, |g| {
            let mut v: Vec<usize> = hint(g).iter().filter_map(|id| of.iter().position(|x| x == id)).collect();
            v.truncate(max.min(of.len()));
            for k in 0..of.len() { if v.len() < min && !v.contains(&k) { v.push(k) } }
            v
        }).into_iter().map(|k| of[k]).collect()
    }
    /// One of these cards (a graveyard, cards looked at) that fits, by its place among them.
    #[allow(clippy::too_many_arguments)]
    pub fn choose_seen(&mut self, p: u8, title: &str, about: Option<CardId>, may: bool, seen: &[CardId], fits: impl Fn(&Game, CardId) -> bool, hint: impl FnOnce(&Game) -> Option<usize>) -> Option<usize> {
        if self.over || !self.is_human(p) { return hint(self) }
        let at: Vec<usize> = (0..seen.len()).filter(|&k| fits(self, seen[k])).collect();
        let cards: Vec<CardId> = at.iter().map(|&k| seen[k]).collect();
        self.choose_card(p, title, about, may, &cards, |g| hint(g).and_then(|k| at.iter().position(|&x| x == k))).map(|k| at[k])
    }
    /// Which of the cards that p looks at on top of the library leave it (`title`), and the order of the others. `seen`: the top one
    /// first. Back come those that go and those that stay, in the order they lie then.
    pub fn sift(&mut self, p: u8, title: &str, about: Option<CardId>, seen: Vec<CardId>, hint: impl FnOnce(&Game) -> Vec<usize>) -> (Vec<CardId>, Vec<CardId>) {
        let o: Vec<Pick> = seen.iter().map(|&c| Pick::Card(c)).collect();
        let go = if seen.is_empty() { vec![] } else { self.choose_some(p, title, about, &o, 0, seen.len(), hint) };
        let mut stay: Vec<CardId> = (0..seen.len()).filter(|k| !go.contains(k)).map(|k| seen[k]).collect();
        self.order_top(p, about, &mut stay);
        (go.into_iter().map(|k| seen[k]).collect(), stay)
    }
    /// The person puts these cards in order, the top one first.
    pub fn order_top(&mut self, p: u8, about: Option<CardId>, cards: &mut Vec<CardId>) {
        for n in 0..cards.len().saturating_sub(1) {
            if self.over || !self.is_human(p) { return }
            if let Some(k) = self.choose_card(p, "Which of these goes on top?", about, false, &cards[n..], |_| Some(0)) { let c = cards.remove(n + k); cards.insert(n, c) }
        }
    }
    /// Does the card itself say that this may be left out?
    pub fn optional(&self, c: &Ctx) -> bool {
        let t = &self.def(c.src.card).text;
        t.contains("may") || t.contains("up to")
    }
    /// What the pilot would do with n damage divided as p likes among creatures (and players, if `any`).
    fn division(&self, p: u8, n: i32, any: bool, c: &Ctx) -> Vec<(Target, i32)> {
        let (mut left, mut out, w) = (n, vec![], self.weights(p));
        let open: Vec<u8> = self.open_players(p, false).into_iter().filter(|_| any).collect();
        let best = |v: Vec<u8>| v.into_iter().max_by(|&a, &b| w[a as usize].total_cmp(&w[b as usize]));
        if let Some(q) = best(open.iter().copied().filter(|&q| self.pl[q as usize].life <= left).collect()) { out.push((Target::Player(q), self.pl[q as usize].life)); left -= self.pl[q as usize].life }
        loop {
            let i = (0..self.bf.len()).filter(|&i| {
                let m = &self.bf[i];
                m.ctrl != p && m.types & CREATURE != 0 && self.targetable(i, p) && m.kw & INDESTRUCTIBLE == 0 && !c.used.contains(&m.id) && !out.iter().any(|x| x.0 == Target::Perm(i)) && m.t - m.dmg <= left && m.t > m.dmg
            }).max_by(|&a, &b| { let v = |i: usize| (w[self.bf[i].ctrl as usize] + 0.15) * self.perm_value(i) / (self.bf[i].t - self.bf[i].dmg) as f32; v(a).total_cmp(&v(b)) });
            let Some(i) = i else { break };
            let need = self.bf[i].t - self.bf[i].dmg;
            out.push((Target::Perm(i), need));
            left -= need;
        }
        if left > 0 { match best(open) {
            Some(q) => match out.iter_mut().find(|x| x.0 == Target::Player(q)) { Some(x) => x.1 += left, None => out.push((Target::Player(q), left)) },
            None => if let Some(x) = out.last_mut() { x.1 += left },
        } }
        out
    }
    /// n damage divided by the person, who chooses the targets first and then how much each of them gets.
    pub fn divide(&mut self, p: u8, n: i32, any: bool, c: &Ctx) -> Vec<(Target, i32)> {
        let mut of: Vec<Target> = if any { self.open_players(p, true).into_iter().map(Target::Player).collect() } else { vec![] };
        of.extend((0..self.bf.len()).filter(|&i| self.bf[i].types & (CREATURE | if any { PLANESWALKER } else { 0 }) != 0 && self.targetable(i, p)).map(Target::Perm));
        let show = |g: &Game, t: &Target| match t { Target::Player(q) => Pick::Player(*q), Target::Perm(i) => Pick::Perm(g.bf[*i].id) };
        let o: Vec<Pick> = of.iter().map(|t| show(self, t)).collect();
        if o.is_empty() || n <= 0 { return vec![] }
        let about = Some(c.src.card);
        let v = self.choose_some(p, &format!("Divide {n} damage among which targets?"), about, &o, 1, n as usize, |g| {
            let v: Vec<usize> = g.division(p, n, any, c).iter().filter_map(|x| of.iter().position(|t| *t == x.0)).collect();
            if v.is_empty() { vec![0] } else { v }
        });
        let (mut left, last) = (n, v.len().saturating_sub(1));
        let mut out = vec![];
        for (j, &k) in v.iter().enumerate() {
            let most = left - (last - j) as i32;
            let name = match of[k] { Target::Player(q) => self.name(q), Target::Perm(i) => self.def(self.bf[i].card).name.clone() };
            let of_ = &of;
            let m = if j == last { left } else {
                let nums: Vec<i32> = (1..=most).collect();
                nums[self.choose_number(p, &format!("How much of the {left} damage to {name}?"), about, &nums, |g| g.division(p, n, any, c).iter().find(|x| x.0 == of_[k]).map_or(0, |x| (x.1.min(most) - 1).max(0) as usize))]
            };
            left -= m;
            out.push((of[k], m));
        }
        out
    }
    /// A card in a graveyard, by whose it is and its place there. `ok`: everything the rules allow.
    pub fn choose_grave(&mut self, p: u8, title: &str, about: Option<CardId>, may: bool, ok: impl Fn(&Game, u8, CardId) -> bool, hint: impl FnOnce(&Game) -> Option<(u8, usize)>) -> Option<(u8, usize)> {
        if self.over || !self.is_human(p) { return hint(self) }
        let mut of: Vec<(u8, usize)> = vec![];
        for q in (0..self.pl.len() as u8).filter(|&q| self.pl[q as usize].alive) {
            let gy = &self.pl[q as usize].gy;
            of.extend((0..gy.len()).filter(|&k| ok(self, q, gy[k]) && !gy[..k].contains(&gy[k])).map(|k| (q, k)));
        }
        if of.is_empty() { return None }
        let card = |g: &Game, x: (u8, usize)| g.pl[x.0 as usize].gy[x.1];
        let mut o: Vec<Pick> = of.iter().map(|&x| Pick::Card(card(self, x)).with(format!("{}'s graveyard", self.name(x.0)))).collect();
        if may { o.push(Pick::Text("None".into())) }
        let k = self.choose(p, title, about, &o, |g| hint(g).and_then(|h| of.iter().position(|&x| x.0 == h.0 && card(g, x) == card(g, h))).unwrap_or(if may { of.len() } else { 0 }));
        of.get(k).copied()
    }
    /// Cards of p's graveyard for `Fx::Recover` and the like: `n` of them or fewer (one exactly if `min` is 1), as cards.
    pub fn choose_back(&mut self, p: u8, title: &str, about: Option<CardId>, ok: impl Fn(&Game, CardId) -> bool, min: usize, n: usize, hint: impl FnOnce(&Game) -> Vec<CardId>) -> Vec<CardId> {
        let of: Vec<CardId> = self.pl[p as usize].gy.iter().copied().filter(|&c| ok(self, c)).collect();
        if n == 1 { return self.choose_card(p, title, about, min == 0, &of, |g| hint(g).first().and_then(|c| of.iter().position(|x| x == c))).map(|k| of[k]).into_iter().collect() }
        self.choose_cards(p, title, about, &of, min, n, hint)
    }
    /// Several of these cards, each copy by itself.
    #[allow(clippy::too_many_arguments)]
    pub fn choose_cards(&mut self, p: u8, title: &str, about: Option<CardId>, of: &[CardId], min: usize, max: usize, hint: impl FnOnce(&Game) -> Vec<CardId>) -> Vec<CardId> {
        if self.over || !self.is_human(p) { return hint(self) }
        let o: Vec<Pick> = of.iter().map(|&c| Pick::Card(c)).collect();
        self.choose_some(p, title, about, &o, min, max, |g| {
            let mut v: Vec<usize> = vec![];
            for c in hint(g) { if let Some(k) = (0..of.len()).find(|k| of[*k] == c && !v.contains(k)) { v.push(k) } }
            v.truncate(max.min(of.len()));
            for k in 0..of.len() { if v.len() < min && !v.contains(&k) { v.push(k) } }
            v
        }).into_iter().map(|k| of[k]).collect()
    }
    /// A loop or combo of p's runs by itself from here (`on`), if p is the person. Back comes how it was before.
    pub fn runs_itself(&mut self, p: u8, on: bool) -> bool {
        self.human.as_mut().filter(|h| h.seat == p).is_some_and(|h| std::mem::replace(&mut h.busy, on))
    }
    /// Another spell, ability or trigger: it has targets of its own.
    pub fn aims_anew(&mut self) {
        if self.depth == 0 { if let Some(h) = &mut self.human { h.aimed.clear() } }
    }
    /// The permanents an effect is about; the target of the person's own is asked for (`title`), once for all effects of a spell.
    pub fn aim_perms(&mut self, title: &str, to: &Sel, c: &Ctx) -> Vec<u32> {
        let (Sel::Target(f) | Sel::Defending(f)) = to else { return self.sel_perms(to, c) };
        if self.over || !self.is_human(c.ctrl) { return self.sel_perms(to, c) }
        // (one chosen before it was cast: the piece of a combo)
        if let Some(i) = self.force.and_then(|t| self.idx(t)).filter(|&i| self.targetable(i, c.ctrl) && self.fits_at(f, i, c.ctrl, c.src.id)) { return vec![self.bf[i].id] }
        let key = format!("{to:?}");
        if let Some(x) = self.human.as_ref().and_then(|h| h.aimed.iter().find(|x| x.0 == c.src.card && x.1 == key)) { return vec![x.2] }
        let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.targetable(i, c.ctrl) && g.fits_at(f, i, c.ctrl, c.src.id) && (matches!(to, Sel::Target(_)) || g.bf[i].ctrl == c.that)).collect();
        let Some(i) = self.choose_perm(c.ctrl, title, Some(c.src.card), false, of, |g| g.sel_perms(to, c).first().and_then(|&id| g.idx(id))) else { return vec![] };
        let id = self.bf[i].id;
        if let Some(h) = &mut self.human { h.aimed.push((c.src.card, key, id)) }
        vec![id]
    }
    /// The same for players.
    pub fn aim_players(&mut self, title: &str, to: &Sel, c: &Ctx) -> Vec<u8> {
        if self.over || !matches!(to, Sel::LowOpp | Sel::WeakOpp) || !self.is_human(c.ctrl) { return self.players(to, c) }
        if let Some(x) = self.human.as_ref().and_then(|h| h.aimed.iter().find(|x| x.0 == c.src.card && x.2 & PLAYER != 0)) { return vec![(x.2 & !PLAYER) as u8] }
        let of = self.open_players(c.ctrl, false);
        let q = self.choose_player(c.ctrl, title, Some(c.src.card), &of, |g| g.players(to, c).first().copied());
        if let (Some(q), Some(h)) = (q, &mut self.human) { h.aimed.push((c.src.card, String::new(), PLAYER | q as u32)) }
        q.into_iter().collect()
    }
    /// Players that p can target.
    pub fn open_players(&self, p: u8, me: bool) -> Vec<u8> {
        self.opps(p).into_iter().filter(|&q| !self.veiled(q)).chain(me.then_some(p)).collect()
    }
    /// What the pilot discards when it may discard up to n cards and draws `draw` for each: their places.
    pub fn rummaged(&self, p: u8, n: usize, draw: i32) -> Vec<usize> {
        let (mut g, mut at) = (self.probe(), (0..self.pl[p as usize].hand.len()).collect::<Vec<_>>());
        let mut out = vec![];
        while out.len() < n && g.wants_rummage(p, draw) {
            let Some(k) = g.worst_card(p) else { break };
            g.pl[p as usize].hand.remove(k);
            out.push(at.remove(k));
        }
        out
    }
    /// The pilot's n worst cards in hand, one after another.
    pub fn worst(&self, p: u8, n: usize) -> Vec<usize> {
        let (mut g, mut at) = (self.probe(), (0..self.pl[p as usize].hand.len()).collect::<Vec<_>>());
        (0..n.min(at.len())).map(|_| { let k = g.worst_card(p).unwrap(); g.pl[p as usize].hand.remove(k); at.remove(k) }).collect()
    }
    /// The pilot's few candidates, and for a person everything else that the rules allow.
    pub fn or_all(&self, p: u8, mut few: Vec<u32>, ok: impl Fn(usize) -> bool) -> Vec<u32> {
        if self.is_human(p) { for i in 0..self.bf.len() { let id = self.bf[i].id; if ok(i) && !few.contains(&id) { few.push(id) } } }
        few
    }
    /// Two permanents that belong together (who fights whom): the person chooses one after the other. `few`: the pairs that the pilot
    /// tries, `second`: what goes with the first (0: nothing).
    #[allow(clippy::too_many_arguments)]
    pub fn ask_pair(&mut self, p: u8, titles: [&str; 2], about: Option<CardId>, few: &[(u32, u32)], first: Vec<u32>, second: impl Fn(&Game, u32) -> Vec<u32>, go: impl Fn(&mut Game, (u32, u32))) -> Option<(u32, u32)> {
        if self.over || !self.is_human(p) { return few.get(self.try_each(p, few.len(), |g, k| go(g, few[k]))).copied() }
        let best = |g: &Game, with: Option<u32>| {
            let few: Vec<(u32, u32)> = few.iter().copied().filter(|x| with.is_none_or(|a| x.0 == a)).collect();
            few.get(g.try_each(p, few.len(), |g, k| go(g, few[k]))).copied()
        };
        if first.is_empty() { return None }
        let a = self.ask_by(p, titles[0], about, first.len(), |_, k| Pick::Perm(first[k]), |g| best(g, None).and_then(|x| first.iter().position(|&y| y == x.0)).unwrap_or(0));
        let (a, of) = (first[a], second(self, first[a]));
        if of.is_empty() { return None }
        let b = self.ask_by(p, titles[1], about, of.len(), |_, k| if of[k] == 0 { Pick::Text("None".into()) } else { Pick::Perm(of[k]) }, |g| best(g, Some(a)).and_then(|x| of.iter().position(|&y| y == x.1)).unwrap_or(0));
        Some((a, of[b]))
    }
    /// The question for the target of these effects.
    pub fn target_words(&self, fx: &[Fx], c: &Ctx) -> String {
        match fx.first() {
            Some(Fx::Remove { how, .. }) => how_title(*how).into(),
            Some(Fx::Counters { .. }) => "Put +1/+1 counters on which #?".into(),
            Some(Fx::Pump { p, t, .. }) => {
                let (p, t) = (self.num(p, c), self.num(t, c));
                if p == 0 && t == 0 { "Which # gets the ability until end of turn?".into() } else { format!("Which # gets {p:+}/{t:+}?") }
            }
            Some(Fx::Tap { .. }) => "Tap which #?".into(),
            Some(Fx::PhaseOut { .. }) => "Which # phases out?".into(),
            Some(Fx::TurnInto { name, .. }) => format!("Turn which # into a {name}?"),
            Some(Fx::TripleHits) => "Triple the damage of which #?".into(),
            Some(Fx::Lizard) => "Turn which # into a Lizard?".into(),
            Some(Fx::If { other, .. }) if !other.is_empty() => self.target_words(other, c),
            _ => "Target which #?".into(),
        }
    }
    /// Effects in a few words, for "may" and "unless".
    pub fn words(&self, fx: &[Fx]) -> String { fx.iter().map(|f| self.fx_words(f)).collect::<Vec<_>>().join(", ") }
    /// A double-faced land: is it played with its back up?
    pub fn back_up(&mut self, p: u8, front: CardId, back: CardId) -> bool {
        self.ask_by(p, "Play which side?", Some(front), 2, |_, k| Pick::Card([front, back][k]), |g| g.better_side(p, front, back) as usize) == 1
    }
    /// p may discard up to n cards, for `draw` cards each. How many it were.
    pub fn may_discard(&mut self, p: u8, title: &str, about: Option<CardId>, n: usize, draw: i32) -> i32 {
        if !self.is_human(p) {
            let mut k = 0;
            while k < n && self.wants_rummage(p, draw) && self.discard_worst(p).is_some() { k += 1 }
            return k as i32;
        }
        let o: Vec<Pick> = self.pl[p as usize].hand.iter().map(|&c| Pick::Hand(c)).collect();
        let v = self.choose_some(p, title, about, &o, 0, n, |g| g.rummaged(p, n, draw));
        self.discard_these(p, v)
    }
    pub fn discard_these(&mut self, p: u8, mut v: Vec<usize>) -> i32 {
        let n = v.len() as i32;
        v.sort();
        for k in v.into_iter().rev() { self.discard_at(p, k); }
        n
    }
    /// One of these.
    pub fn choose(&mut self, p: u8, title: &str, about: Option<CardId>, of: &[Pick], hint: impl FnOnce(&Game) -> usize) -> usize {
        self.choose_some(p, title, about, of, 1, 1, |g| vec![hint(g)]).first().copied().unwrap_or(0)
    }
    /// Cast this card without paying for it?
    pub fn may_free(&mut self, p: u8, card: CardId) -> bool {
        if !self.is_human(p) { return self.wants_free(p, card) }
        let title = format!("Cast {} without paying its mana cost?", self.def(card).name);
        self.free_ok(p, card) && self.choose_may(p, &title, Some(card), |g| g.wants_free(p, card))
    }
    /// What an Aura that comes onto the battlefield enchants.
    pub fn aim_aura(&mut self, p: u8, card: CardId, q: &Equip, id: u32) -> Option<usize> {
        if !self.is_human(p) { return self.pick_aura_target(p, q, id) }
        self.choose_perm(p, "Enchant which #?", Some(card), false, |g| (0..g.bf.len()).filter(|&i| g.bf[i].id != id && g.targetable(i, p) && if q.doom { g.fits(q.aura.as_ref().unwrap(), &g.view(i), p, id) } else { g.wearable(q, i, p) }).collect(), |g| g.pick_aura_target(p, q, id))
    }
    /// What a card enters as a copy of, among the creatures (or what the filter says); none: itself.
    fn aim_copied(&mut self, p: u8, card: CardId, of: impl FnOnce(&Game) -> Vec<usize>, hint: impl FnOnce(&Game) -> Option<CardId>) -> Option<CardId> {
        if self.over || !self.is_human(p) { return hint(self) }
        let of: Vec<(u32, CardId)> = of(self).into_iter().map(|i| (self.bf[i].id, self.bf[i].card)).collect();
        if of.is_empty() { return None }
        let k = self.ask_by(p, "Enter as a copy of which #?", Some(card), of.len() + 1, |_, k| or_none(of.get(k).map(|x| Pick::Perm(x.0))), |g| hint(g).and_then(|h| of.iter().position(|x| x.1 == h)).unwrap_or(of.len()));
        of.get(k).map(|x| x.1)
    }
    pub fn aim_clone(&mut self, p: u8, card: CardId, f: &Filter) -> Option<CardId> {
        self.aim_copied(p, card, |g| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == p && !g.bf[i].turned && g.fits_at(f, i, p, 0)).collect(), |g| g.pick_clone(p, card, f))
    }
    pub fn aim_copy(&mut self, p: u8, mirror: CardId) -> Option<CardId> {
        self.aim_copied(p, mirror, |g| (0..g.bf.len()).filter(|&i| g.bf[i].types & CREATURE != 0).collect(), |g| g.pick_copy(p, mirror))
    }
    pub fn aim_land_copy(&mut self, p: u8, m: &Perm) -> Option<CardId> {
        if !self.is_human(p) { return self.pick_land_copy(p, m) }
        self.aim_copied(p, m.card, |g| { let l = g.copyable(p, m.card); (0..g.bf.len()).filter(|&i| l.contains(&g.bf[i].card)).collect() }, |g| g.probe().pick_land_copy(p, m))
    }
    /// Do it?
    pub fn choose_may(&mut self, p: u8, title: &str, about: Option<CardId>, hint: impl FnOnce(&Game) -> bool) -> bool {
        if !self.is_human(p) { return hint(self) }
        self.choose(p, title, about, &[Pick::Text("Yes".into()), Pick::Text("No".into())], |g| !hint(g) as usize) == 0
    }
    /// A permanent, by its place on the battlefield. `of`: everything the rules allow. `may`: or none.
    pub fn choose_perm(&mut self, p: u8, title: &str, about: Option<CardId>, may: bool, of: impl FnOnce(&Game) -> Vec<usize>, hint: impl FnOnce(&Game) -> Option<usize>) -> Option<usize> {
        if self.over || !self.is_human(p) { return hint(self) }
        let of = of(self);
        if of.is_empty() { return None }
        let mut o: Vec<Pick> = of.iter().map(|&i| Pick::Perm(self.bf[i].id)).collect();
        if may { o.push(Pick::Text("None".into())) }
        let k = self.choose(p, title, about, &o, |g| hint(g).and_then(|h| of.iter().position(|&i| i == h)).unwrap_or(if may { of.len() } else { 0 }));
        of.get(k).copied()
    }
    /// A card of these, by its place among them; copies of a card count once. Never pass a library in its order.
    pub fn choose_card(&mut self, p: u8, title: &str, about: Option<CardId>, may: bool, cards: &[CardId], hint: impl FnOnce(&Game) -> Option<usize>) -> Option<usize> {
        self.of_cards(p, title, about, may, cards, Pick::Card, hint)
    }
    /// A card in hand that fits, by its place there.
    pub fn choose_hand(&mut self, p: u8, title: &str, about: Option<CardId>, may: bool, fits: impl Fn(&Game, CardId) -> bool, hint: impl FnOnce(&Game) -> Option<usize>) -> Option<usize> {
        if self.over || !self.is_human(p) { return hint(self) }
        let h = self.pl[p as usize].hand.clone();
        let at: Vec<usize> = (0..h.len()).filter(|&k| fits(self, h[k])).collect();
        let cards: Vec<CardId> = at.iter().map(|&k| h[k]).collect();
        self.of_cards(p, title, about, may, &cards, Pick::Hand, |g| hint(g).and_then(|k| at.iter().position(|&x| x == k))).map(|k| at[k])
    }
    #[allow(clippy::too_many_arguments)]
    fn of_cards(&mut self, p: u8, title: &str, about: Option<CardId>, may: bool, cards: &[CardId], pick: fn(CardId) -> Pick, hint: impl FnOnce(&Game) -> Option<usize>) -> Option<usize> {
        if self.over || !self.is_human(p) { return hint(self) }
        if cards.is_empty() { return None }
        let of: Vec<usize> = (0..cards.len()).filter(|&k| !cards[..k].contains(&cards[k])).collect();
        let mut o: Vec<Pick> = of.iter().map(|&k| pick(cards[k])).collect();
        if may { o.push(Pick::Text("None".into())) }
        let k = self.choose(p, title, about, &o, |g| hint(g).and_then(|h| of.iter().position(|&k| cards[k] == cards[h])).unwrap_or(if may { of.len() } else { 0 }));
        of.get(k).copied()
    }
    /// A mode of a card; `used`: bits of those that can't be chosen again.
    pub fn choose_mode(&mut self, p: u8, about: CardId, of: &'static [Vec<Fx>], used: u32, hint: impl FnOnce(&Game) -> Option<usize>) -> Option<usize> {
        if self.over || !self.is_human(p) { return hint(self) }
        let free: Vec<usize> = (0..of.len()).filter(|k| used >> k & 1 == 0).collect();
        if free.is_empty() { return None }
        let names = self.mode_names(about, of);
        let o: Vec<Pick> = free.iter().map(|&k| Pick::Text(names[k].clone())).collect();
        let k = self.choose(p, "Choose one", Some(about), &o, |g| hint(g).and_then(|h| free.iter().position(|&k| k == h)).unwrap_or(0));
        Some(free[k])
    }
    /// `try_each` for whoever decides: the pilot tries every option on a copy, a person is asked (`show`: option k in the
    /// words of the page) and has what the pilot would do as the hint.
    #[allow(clippy::too_many_arguments)]
    pub fn ask_each(&mut self, p: u8, title: &str, about: Option<CardId>, n: usize, show: impl Fn(&Game, usize) -> Pick, go: impl Fn(&mut Game, usize)) -> usize {
        self.ask_by(p, title, about, n, show, |g| {
            if !g.is_human(p) || n <= HINTED { return g.try_each(p, n, &go) }
            // the person sees every option, the pilot tries the first few and the last ("none")
            let at = |k: usize| if k + 1 == HINTED { n - 1 } else { k };
            at(g.try_each(p, HINTED, |g, k| go(g, at(k))))
        })
    }
    /// The same with another way to find the pilot's choice (`try_fight`, `try_strike`, `pick_...`).
    pub fn ask_by(&mut self, p: u8, title: &str, about: Option<CardId>, n: usize, show: impl Fn(&Game, usize) -> Pick, hint: impl FnOnce(&Game) -> usize) -> usize {
        if self.over || n < 2 || !self.is_human(p) { return hint(self) }
        let o: Vec<Pick> = (0..n).map(|k| show(self, k)).collect();
        self.choose(p, title, about, &o, hint)
    }
    /// The modes in the words of the card, or as well as the mapping tells.
    pub fn mode_names(&self, about: CardId, of: &[Vec<Fx>]) -> Vec<String> {
        let b = bullets(&self.def(about).text);
        if b.len() == of.len() { return b }
        let one = of.len() == 2 && of.iter().any(|o| o.is_empty());
        of.iter().map(|o| if o.is_empty() { "Don't".into() } else if one { "Do it".into() } else { o.iter().map(|f| self.fx_words(f)).collect::<Vec<_>>().join(", ") }).collect()
    }
    fn fx_words(&self, f: &Fx) -> String {
        let n = |n: &Num| if let Num::Lit(n) = n { n.to_string() } else { "some".into() };
        let other = |s: &Sel| if matches!(s, Sel::LowOpp | Sel::WeakOpp) { "an opponent: " } else { "" };
        match f {
            Fx::Draw { n: k, who } => format!("{}draw {}", other(who), n(k)),
            Fx::Life { n: k, .. } => format!("{} life", n(k)),
            Fx::Damage { n: k, .. } => format!("{} damage", n(k)),
            Fx::Token { name, .. } => format!("create {name}"),
            Fx::Remove { how, to } => format!("{}{} {}", how_words(*how), if matches!(how, How::Destroy | How::Exile | How::Sacrifice) { "" } else { ":" }, sel_words(to)).trim().to_lowercase(),
            Fx::CantBlock { f, max } => format!("{} can't block (up to {})", filter_words(f), n(max)),
            Fx::Wane { n: k, f, .. } => format!("{} -1/-1 on a {}", n(k), filter_words(f)),
            Fx::Pump { p, t, to, .. } if !matches!((p, t), (Num::Lit(0), Num::Lit(0))) => {
                let k = |n: &Num| if let Num::Lit(n) = n { format!("{n:+}") } else { "+X".into() };
                format!("{}/{} to {}", k(p), k(t), sel_words(to))
            }
            Fx::LoseLife { n: k, who } => format!("{}lose {} life", other(who), n(k)),
            Fx::Drain { n: k } => format!("each opponent loses {} life, you gain as much", n(k)),
            Fx::Mill { n: k, .. } => format!("mill {}", n(k)),
            Fx::TurnInto { name, .. } => format!("transform into {name}"),
            Fx::TurnUp => "turn it face up".into(),
            Fx::May { fx } | Fx::MayPay { fx, .. } => self.words(fx),
            Fx::Tutor { to: Spot::Hand, .. } => "search for a card, into your hand".into(),
            Fx::Tutor { to: Spot::Graveyard, .. } => "search for a card, into the graveyard".into(),
            Fx::Tutor { .. } => "search for a card, onto the library".into(),
            Fx::Sacrifice { .. } => "sacrifice a permanent".into(),
            Fx::Counters { .. } => "counters".into(),
            Fx::Choose { .. } => "choose one".into(),
            Fx::TakeLand => "take a land".into(),
            Fx::MillToLand => "mill until a land".into(),
            Fx::LookAndSteal { .. } => "look at the top cards and take one".into(),
            Fx::StealCards { .. } => "take cards from the library".into(),
            // the mapping's own name: "UntapLands" is "untap lands"
            _ => format!("{f:?}").chars().take_while(|c| c.is_alphanumeric()).flat_map(|c| [' ', c.to_ascii_lowercase()].into_iter().skip(!c.is_uppercase() as usize)).collect::<String>().trim().into(),
        }
    }

    // ---- targets and discards
    /// The target of a removal effect: the pilot's best, or the person's. (A copy's target is given by `force`.)
    pub fn aim_removal(&mut self, to: &Sel, how: How, c: &Ctx) -> Option<usize> {
        if !self.is_human(c.ctrl) || self.force.is_some() { return self.pick_removal_target(to, how, c) }
        self.choose_perm(c.ctrl, how_title(how), Some(c.src.card), false, |g| g.removal_targets(to, c), |g| g.pick_removal_target(to, how, c))
    }
    /// What the rules allow as the target.
    fn removal_targets(&self, to: &Sel, c: &Ctx) -> Vec<usize> {
        let (Sel::Target(f) | Sel::Defending(f)) = to else { return vec![] };
        (0..self.bf.len()).filter(|&i| self.targetable(i, c.ctrl) && self.fits_at(f, i, c.ctrl, c.src.id) && (!matches!(to, Sel::Defending(_)) || self.bf[i].ctrl == c.that)
            && !c.used.contains(&self.bf[i].id) && self.bf[i].tprot & c.src.colors == 0).collect()
    }
    /// The target of n damage.
    pub fn aim_damage(&mut self, to: &Sel, n: i32, dt: bool, c: &Ctx) -> Option<Target> {
        if self.over || n <= 0 || !self.is_human(c.ctrl) || self.force.is_some() { return self.pick_damage_target(to, n, dt, c) }
        let any = matches!(to, Sel::AnyTarget);
        let mut of: Vec<Target> = if !any { vec![] } else {
            self.opps(c.ctrl).into_iter().filter(|&q| !self.veiled(q)).chain([c.ctrl]).filter(|&q| !c.used.contains(&(PLAYER | q as u32))).map(Target::Player).collect()
        };
        of.extend((0..self.bf.len()).filter(|&i| {
            let m = &self.bf[i];
            m.types & (CREATURE | PLANESWALKER) != 0 && !c.used.contains(&m.id) && self.targetable(i, c.ctrl) && m.tprot & c.src.colors == 0 && match to {
                Sel::AnyTarget => true,
                Sel::Target(f) => self.fits_at(f, i, c.ctrl, c.src.id),
                Sel::Defending(f) => m.ctrl == c.that && self.fits_at(f, i, c.ctrl, c.src.id),
                _ => false,
            }
        }).map(Target::Perm));
        if of.is_empty() { return None }
        let o: Vec<Pick> = of.iter().map(|t| match t { Target::Player(q) => Pick::Player(*q), Target::Perm(i) => Pick::Perm(self.bf[*i].id) }).collect();
        let k = self.choose(c.ctrl, &format!("Deal {n} damage to which target?"), Some(c.src.card), &o, |g| g.pick_damage_target(to, n, dt, c).and_then(|t| of.iter().position(|x| *x == t)).unwrap_or(0));
        Some(of[k])
    }
    /// p discards n cards of its choice.
    pub fn discard(&mut self, p: u8, n: usize) {
        if !self.is_human(p) || n < 2 { for _ in 0..n { if self.discard_worst(p).is_none() { return } } return }
        let h = self.pl[p as usize].hand.clone();
        let o: Vec<Pick> = h.iter().map(|&c| Pick::Hand(c)).collect();
        let v = self.choose_some(p, &format!("Discard {} cards", n.min(h.len())), None, &o, n, n, |g| g.worst(p, n));
        self.discard_these(p, v);
    }

    // ---- plays
    /// Has the person passed for now?
    pub fn skips(&self, p: u8) -> bool {
        self.is_human(p) && self.human.as_ref().and_then(|h| h.skip).is_some_and(|(u, t)| self.turn == t || u != Pause::Turn && self.active != p)
    }
    /// Has the person passed even on what aims at them?
    pub fn deaf(&self, p: u8) -> bool {
        self.human.as_ref().is_some_and(|h| h.deaf == self.turn || h.skip.is_some_and(|s| s.0 == Pause::All)) && self.skips(p)
    }
    /// One play for the person, or none: ask again after it for the next one. Not asked when there is nothing to do or the
    /// person has passed for longer. `acts` without `Pass`; `hint` gets the choices with `Pass` first.
    pub fn human_act(&mut self, p: u8, when: When, title: &str, about: Option<CardId>, acts: impl FnOnce(&Game) -> Vec<Action>, hint: impl FnOnce(&Game, &[Action]) -> Action) -> Option<Action> {
        if self.skips(p) { return None }
        self.act_or_pass(p, when, title, about, acts, hint)
    }
    /// A window to respond to something. `direct`: it aims at the person or theirs, so it is asked even while they pass.
    pub fn human_answer(&mut self, p: u8, title: &str, about: Option<CardId>, direct: bool, acts: impl FnOnce(&Game) -> Vec<Action>, hint: impl FnOnce(&Game, &[Action]) -> Action) -> Option<Action> {
        if if direct { self.deaf(p) } else { self.skips(p) } { return None }
        let at = self.human.as_ref().map_or(0, |h| h.next);
        let a = self.act_or_pass(p, When::Respond, title, about, acts, hint);
        let turn = self.turn;
        if let Some(h) = self.human.as_mut().filter(|h| direct && matches!(h.moves.get(at), Some(Move::Pass(_))) && h.next > at) { h.deaf = turn }
        a
    }
    fn act_or_pass(&mut self, p: u8, when: When, title: &str, about: Option<CardId>, acts: impl FnOnce(&Game) -> Vec<Action>, hint: impl FnOnce(&Game, &[Action]) -> Action) -> Option<Action> {
        if self.over || !self.pl[p as usize].alive || !self.is_human(p) { return None }
        let mut a = vec![Action::Pass];
        a.extend(acts(self));
        if a.len() == 1 { return None }
        let m = self.decide(|g| {
            let h = hint(g, &a);
            Ask::Act { when, title: title.into(), card: about, choices: a.iter().map(|&a| g.choice(p, a)).collect(), hint: a.iter().position(|x| *x == h).unwrap_or(0) }
        });
        match m {
            Some(Move::Act(k)) => a.get(k).copied().filter(|a| *a != Action::Pass),
            Some(Move::Pass(u)) => { let t = self.turn; self.human.as_mut()?.skip = Some((u, t)); None }
            _ => None,
        }
    }
    pub fn human_main(&mut self, p: u8) {
        let when = if self.phase == Phase::Main2 { When::Main2 } else { When::Main1 };
        while let Some(a) = self.human_act(p, when, "", None, |g| g.main_acts(p), |g, acts| {
            let best = match g.pick_land(p) {
                Some(f) => Action::Land(f),
                None => {
                    // (the pilot's hint: of what it would try itself)
                    let few = g.actions_of(p, false, false);
                    let rest: Vec<Action> = acts.iter().copied().filter(|a| !matches!(a, Action::Pass | Action::Land(_)) && few.contains(a) && !g.waits(p, *a)).collect();
                    g.ranked(p, rest).first().filter(|r| r.0 > 0.05).map_or(Action::Pass, |r| r.1)
                }
            };
            let same = |a: &Action| *a == best || matches!((a, best), (Action::Land(f), Action::Land(h)) if g.from_card(p, *f) == g.from_card(p, h));
            acts.iter().copied().find(same).unwrap_or(Action::Pass)
        }) { self.act(p, a) }
    }
    fn main_acts(&self, p: u8) -> Vec<Action> {
        let mut acts = vec![];
        if self.pl[p as usize].land_drops > 0 {
            let q = &self.pl[p as usize];
            let from = (0..q.hand.len()).map(From::Hand).chain((0..q.exile.len()).map(From::Exile)).chain([From::Top]);
            let mut seen: Vec<CardId> = vec![];
            for f in from {
                let Some(c) = self.from_card(p, f) else { continue };
                if seen.contains(&c) || !self.legal(p, Action::Land(f)) { continue }
                if let From::Exile(k) = f { if q.exile[k].until < self.turn { continue } }
                if f == From::Top && !self.bf.iter().any(|m| m.ctrl == p && self.def(m.card).r.cast_top.as_ref().map_or(false, |x| self.fits(x, &self.card_view(c, p), p, 0))) { continue }
                seen.push(c);
                acts.push(Action::Land(f));
            }
        }
        acts.extend(self.actions(p, false));
        acts
    }
    fn choice(&self, p: u8, a: Action) -> Choice {
        let new = |kind, card, on, cost, how| Choice { kind, card, on, to: 0, cost, how };
        match a {
            Action::Land(f) => new("land", self.from_card(p, f), 0, 0, String::new()),
            Action::Cast(f, x) if x >= OMEN => {
                let c = self.from_card(p, f).and_then(|c| self.def(c).omen).unwrap();
                new("cast", Some(c), 0, self.spell_cost(p, c, f, x - OMEN).mv(), format!("X = {}", x - OMEN))
            }
            Action::Cast(f, HALF) => {
                let h = self.from_card(p, f).and_then(|c| self.def(c).half);
                new("cast", h, 0, h.map_or(0, |h| self.def(h).mv), "the card's other half".into())
            }
            Action::Cast(f, SNEAK) => {
                let c = self.from_card(p, f).unwrap();
                new("cast", Some(c), 0, self.spell_cost(p, c, f, SNEAK).mv(), "sneak: an unblocked attacker returns to hand".into())
            }
            Action::Cast(f, x) => {
                let c = self.from_card(p, f).unwrap();
                let d = self.def(c);
                let mut how = if d.cost.x > 0 || d.r.life_x { format!("X = {x}") }
                    else if d.r.kicker.is_some() || d.r.alt.is_some() { ["", "with the extra cost"][(x != 0) as usize].into() }
                    else if let Some(k) = &d.r.other { if x == 1 { k.name.clone() } else { String::new() } }
                    else if !d.r.spree.is_empty() {
                        // "+ {1}{W} — Destroy ...": a mode's own line of the card
                        let l: Vec<&str> = d.text.lines().filter_map(|l| l.trim_start().strip_prefix("+ ")).collect();
                        (0..d.r.spree.len()).filter(|k| x >> k & 1 == 1).map(|k| l.get(k).filter(|_| l.len() == d.r.spree.len()).map_or(format!("mode {}", k + 1), |s| s.split_once("— ").map_or(*s, |t| t.1).to_string())).collect::<Vec<_>>().join(" + ")
                    }
                    else if !d.r.pick_one.is_empty() { Some(bullets(&d.text)).filter(|b| b.len() == d.r.pick_one.len()).and_then(|b| b.get((x - 1).max(0) as usize).cloned()).filter(|_| x > 0).unwrap_or(format!("mode {x}")) }
                    else if d.r.sac_x { format!("sacrificing {x}") }
                    else if d.r.sac_cost.is_some() { format!("sacrificing {}", self.idx(x as u32).map_or("?", |i| &self.def(self.bf[i].card).name)) }
                    else if d.r.modes > 1 { Some(bullets(&d.text)).filter(|b| b.len() == d.r.modes as usize).and_then(|b| b.get((x - 1).max(0) as usize).cloned()).unwrap_or(format!("mode {x}")) }
                    else if d.r.chapters.len() > 1 { format!("from chapter {x}") } else { String::new() };
                let place = match f { From::Hand(_) => "", From::Cmd => "command zone", From::Exile(_) => "from exile", From::Top => "top of the library", From::Gy(_) => "from the graveyard" };
                if !place.is_empty() { how = if how.is_empty() { place.into() } else { format!("{place}, {how}") } }
                let k = if d.r.chapters.is_empty() { if d.r.kicker.is_some() || d.r.alt.is_some() || d.cost.x > 0 || d.r.has_choice() { x } else { 0 } } else { 0 };
                new("cast", Some(c), 0, self.spell_cost(p, c, f, k).mv(), how)
            }
            Action::Ability(id, k, x) => {
                let i = self.idx(id).unwrap();
                let d = self.def(self.bf[i].card);
                let ab = self.act_at(i, k).unwrap();
                let mut how: Vec<String> = vec![];
                if d.r.act.len() > 1 || d.r.top_acts {
                    // the ability's own line of the card, if that can be told
                    let l: Vec<&str> = d.text.lines().filter(|l| l.contains(": ") && !l.starts_with('(') && !l.contains(": Add ")).collect();
                    how.push(if l.len() == d.r.act.len() && (k as usize) < l.len() { l[k as usize].into() } else { format!("ability {}", k + 1) })
                }
                if ab.cost.x > 0 || ab.cost.ex || ab.charge_x { how.push(format!("X = {x}")) }
                if ab.sac_f.is_some() && x > 0 { how.push(format!("{} {}", if ab.sac_bounce { "returning" } else { "sacrificing" }, self.def(self.bf[self.idx(x as u32).unwrap()].card).name)) }
                if ab.station { how.push(format!("tapping {}", self.def(self.bf[self.idx(x as u32).unwrap()].card).name)) }
                let to = if ab.sac_f.is_some() || ab.station { x.max(0) as u32 } else { 0 };
                Choice { to, ..new("ability", Some(self.bf[i].card), id, self.act_cost(p, ab, self.view(i), if ab.cost.x > 0 { x } else { 0 }).mv(), how.join(", ")) }
            }
            Action::GyAbility(g, _) => {
                let c = self.pl[p as usize].gy[g];
                new("ability", Some(c), 0, 0, "in the graveyard".into())
            }
            Action::HandAbility(h, k) => {
                let c = self.pl[p as usize].hand[h];
                let a = &self.def(c).r.act[k as usize];
                let how = if matches!(a.fx.first(), Some(Fx::Suspend { .. })) { "suspend, from hand" } else if matches!(a.fx.first(), Some(Fx::PutSelf)) { "onto the battlefield, from hand" } else { "discard, from hand" };
                new("ability", Some(c), 0, self.act_cost(p, a, self.card_view(c, p), 0).mv(), how.into())
            }
            Action::Equip(e, 0) => {
                let i = self.idx(e).unwrap();
                new("equip", Some(self.bf[i].card), e, self.def(self.bf[i].card).r.equip.as_ref().map_or(0, |q| q.cost.mv()), "unattach".into())
            }
            Action::Equip(e, t) => {
                let (i, j) = (self.idx(e).unwrap(), self.idx(t).unwrap());
                Choice { to: t, ..new("equip", Some(self.bf[i].card), e, self.def(self.bf[i].card).r.equip.as_ref().map_or(0, |q| q.cost.mv()), format!("to {}", self.def(self.bf[j].card).name)) }
            }
            Action::Cycle(h) => new("cycle", Some(self.pl[p as usize].hand[h]), 0, 0, String::new()),
            Action::Combo(k) => new("ability", Some(self.db.combos[k].need[0].cards[0]), 0, self.db.combos[k].cost.mv(), format!("combo: {}", self.db.combos[k].name)),
            Action::Loop => new("ability", Some(self.deck(p).commander), 0, 0, "the endless loop".into()),
            Action::HandAbilityX(h, k, x) => {
                let c = self.pl[p as usize].hand[h];
                let a = &self.def(c).r.act[k as usize];
                new("ability", Some(c), 0, self.act_cost(p, a, self.card_view(c, p), x).mv(), format!("X = {x}, from hand"))
            }
            Action::Protect(h, id) => {
                let c = self.pl[p as usize].hand[h];
                Choice { to: id, ..new("cast", Some(c), 0, self.spell_cost(p, c, From::Hand(h), 0).mv(), self.idx(id).map_or(String::new(), |i| format!("on {}", self.def(self.bf[i].card).name))) }
            }
            Action::Pass => new("pass", None, 0, 0, String::new()),
        }
    }
    pub fn human_attacks(&mut self) -> Vec<(u32, u8)> {
        let p = self.active;
        if self.over || self.skips(p) { return vec![] }
        let can: Vec<u32> = self.bf.iter().filter(|m| self.can_attack(m)).map(|m| m.id).collect();
        let opps = self.opps(p);
        if can.is_empty() || opps.is_empty() { return vec![] }
        match self.decide(|g| {
            let mut x = g.probe();
            x.depth = 0;
            Ask::Attack { can: can.clone(), opps: opps.clone(), hint: x.choose_attacks() }
        }) {
            Some(Move::Attack(v)) => {
                let mut out: Vec<(u32, u8)> = vec![];
                for (id, q) in v { if can.contains(&id) && opps.contains(&q) && !out.iter().any(|o| o.0 == id) { out.push((id, q)) } }
                out
            }
            Some(Move::Pass(u)) => { let t = self.turn; if let Some(h) = &mut self.human { h.skip = Some((u, t)) } vec![] }
            _ => vec![],
        }
    }
    pub fn human_blocks(&mut self, q: u8, blocks: &mut [(u32, u8, Vec<u32>)]) {
        let can = |g: &Game, a: u32| -> Vec<u32> {
            let Some(a) = g.idx(a).map(|i| &g.bf[i]) else { return vec![] };
            g.bf.iter().filter(|b| b.ctrl == q && g.may_block(b, a)).map(|b| b.id).collect()
        };
        if self.over { return }
        if self.one_fighter() && blocks.iter().any(|b| !b.2.is_empty()) { return }
        let attackers: Vec<(u32, Vec<u32>)> = blocks.iter().filter(|b| b.1 == q).map(|b| (b.0, can(self, b.0))).collect();
        if attackers.iter().all(|a| a.1.is_empty()) { return }
        let m = self.decide(|g| {
            let mut b = blocks.to_vec();
            g.choose_blocks(q, &mut b);
            Ask::Block { attackers: attackers.clone(), hint: b.iter().filter(|b| b.1 == q).flat_map(|b| b.2.iter().map(|&x| (x, b.0))).collect() }
        });
        match m {
            Some(Move::Block(v)) => {
                let mut used: Vec<u32> = vec![];
                for b in blocks.iter_mut().filter(|b| b.1 == q) {
                    let ok = &attackers.iter().find(|a| a.0 == b.0).unwrap().1;
                    for &(x, a) in &v { if a == b.0 && ok.contains(&x) && !used.contains(&x) { b.2.push(x); used.push(x) } }
                    let kw = self.idx(b.0).map_or(0, |i| self.bf[i].kw);
                    if kw & ONE_BLOCKER != 0 { b.2.truncate(1) }
                    if (kw & MENACE != 0 && b.2.len() < 2) || (kw & THREE_BLOCKERS != 0 && b.2.len() < 3) { b.2.clear() }
                }
                if self.one_fighter() { let mut n = 0; for b in blocks.iter_mut() { b.2.truncate(1 - n); n += b.2.len() } }
                self.forced_blocks(q, blocks);
            }
            _ => {}
        }
    }

    // ---- the opening hand
    /// Seven cards each time; once kept, a card goes to the bottom for every mulligan but the first. `rng`: the player's own.
    pub fn human_mulligan(&mut self, p: u8, rng: &mut Rng) {
        for k in 0..8usize {
            let under = k.saturating_sub(1);
            let q = &mut self.pl[p as usize];
            q.library.append(&mut q.hand);
            rng.shuffle(&mut q.library);
            q.hand = q.library.split_off(q.library.len() - 7);
            let title = match under { 0 => "Keep this hand?".to_string(), 1 => "Keep this hand? One card goes to the bottom.".into(), n => format!("Keep this hand? {n} cards go to the bottom.") };
            let again = match k { 0 => "Mulligan (free)", _ => "Mulligan" };
            let no = k < 7 && self.choose(p, &title, None, &[Pick::Text("Keep".into()), Pick::Text(again.into())], |g| {
                let mut g = g.probe();
                let first = g.pl[p as usize].hand.clone();
                g.put_under(p, 7 - under);
                !g.good_hand(p, k, 7 - under, &first) as usize
            }) == 1;
            if self.over { return }
            if no { continue }
            let h = self.pl[p as usize].hand.clone();
            let o: Vec<Pick> = h.iter().map(|&c| Pick::Hand(c)).collect();
            let v = self.choose_some(p, &if under == 1 { "Put a card on the bottom".to_string() } else { format!("Put {under} cards on the bottom") }, None, &o, under, under, |g| {
                let (mut g, mut at) = (g.probe(), (0..7).collect::<Vec<usize>>());
                (0..under).map(|_| { let i = g.bottom_card(p, 7 - under); g.pl[p as usize].hand.remove(i); at.remove(i) }).collect()
            });
            if self.over { return }
            let q = &mut self.pl[p as usize];
            q.hand = (0..7).filter(|i| !v.contains(i)).map(|i| h[i]).collect();
            for i in v { q.library.insert(0, h[i]) }
            if k > 0 { say!(self, "{} mulligans {k}x", self.name(p)) }
            return;
        }
    }
}
/// The bulleted lines of a card's text.
fn bullets(text: &str) -> Vec<String> {
    text.lines().filter_map(|l| l.trim().strip_prefix('•')).map(|l| l.trim().to_string()).collect()
}
/// What an effect is about: "each creature", "target artifact".
fn sel_words(s: &Sel) -> String {
    match s {
        Sel::Each(f) => format!("each {}", filter_words(f)),
        Sel::Target(f) | Sel::Defending(f) => format!("target {}", filter_words(f)),
        Sel::Src | Sel::It => "it".into(),
        _ => String::new(),
    }
}
/// The types, colours and mana value of a filter.
fn filter_words(f: &Filter) -> String {
    f.0.iter().map(|f| {
        let mut w: Vec<String> = (0..5).filter(|k| f.colors >> k & 1 == 1).map(|k| COLOUR_NAMES[k].to_lowercase()).collect();
        if f.not_types & LAND != 0 { w.push("nonland".into()) }
        let t: Vec<&str> = [(ARTIFACT, "artifact"), (CREATURE, "creature"), (ENCHANTMENT, "enchantment"), (LAND, "land"), (PLANESWALKER, "planeswalker")].into_iter().filter(|t| f.types & t.0 != 0).map(|t| t.1).collect();
        w.push(if t.is_empty() { "permanent".into() } else { t.join(" ") });
        if f.mv.1 < 1000 { w.push(format!("of mana value {} or less", f.mv.1)) } else if f.mv.0 > 0 { w.push(format!("of mana value {} or more", f.mv.0)) }
        w.join(" ")
    }).collect::<Vec<_>>().join(" or ")
}
fn how_title(h: How) -> &'static str {
    match h {
        How::Destroy => "Destroy which #?",
        How::Exile => "Exile which #?",
        How::Bounce => "Return which # to its owner's hand?",
        How::Sacrifice => "Sacrifice which #?",
        How::ExileUntil => "Exile which # until this leaves?",
        How::Warp => "Shuffle which # into its owner's library?",
        How::TopOrBottom => "Put which # on the top or bottom of its owner's library?",
        How::Bottom => "Put which # into its owner's library?",
        How::Third => "Put which # third from the top of its owner's library?",
    }
}
pub fn yes_no(k: usize) -> Pick { Pick::Text(["Yes", "No"][k].into()) }
pub fn no_yes(k: usize) -> Pick { yes_no(1 - k) }
/// "None" for a place past the end of the list.
pub fn or_none(k: Option<Pick>) -> Pick { k.unwrap_or(Pick::Text("None".into())) }
pub const COLOUR_NAMES: [&str; 6] = ["White", "Blue", "Black", "Red", "Green", "Colourless"];
/// "{2}{R}", as on a card.
pub fn cost_text(c: &Cost) -> String {
    let mut s = String::new();
    if c.g > 0 { s += &format!("{{{}}}", c.g) }
    for k in 0..5 { for _ in 0..c.c[k] { s += ["{W}", "{U}", "{B}", "{R}", "{G}"][k] } }
    if s.is_empty() { "{0}".into() } else { s }
}
pub fn how_words(h: How) -> &'static str {
    match h {
        How::Destroy => "Destroy",
        How::Exile => "Exile",
        How::Bounce => "Return to hand",
        How::Sacrifice => "Sacrifice",
        How::ExileUntil => "Exile until this leaves",
        How::Warp => "Shuffle into the library",
        How::TopOrBottom => "Put on the top or bottom of the library",
        How::Bottom => "Put on the bottom of the library",
        How::Third => "Put third from the top of the library",
    }
}
