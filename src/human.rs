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
    /// (creature, player, or `WALKER` + the id of a planeswalker)
    #[serde(rename = "attack")]
    Attack(Vec<(u32, u32)>),
    /// (blocker, attacker)
    #[serde(rename = "block")]
    Block(Vec<(u32, u32)>),
    /// no answer: from here on the person is asked (or no longer) after each spell of their own, before it resolves
    #[serde(rename = "hold")]
    Hold(bool),
}
/// Added to a planeswalker's id where a number below stands for a player.
pub const WALKER: u32 = 256;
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
    /// (where power counts together) so much more than its power
    #[serde(skip_serializing_if = "none_of_it")]
    pub crews: i32,
}
fn none_of_it(n: &i32) -> bool { *n == 0 }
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
    /// `power`: the creatures chosen need this much together (0: no matter)
    Pick { title: String, card: Option<CardId>, options: Vec<Opt>, min: usize, max: usize, power: i32, hint: Vec<usize> },
    /// who can attack, and what the pilot would do. `walkers`: opponents' planeswalkers (id, whose); `only`: creatures that can't go
    /// for all of these, with those they can (as in `Move::Attack`); `must`: they attack in any case; `most`: how many can attack;
    /// `alone`: only without others; `tax`: (player, mana for each attacker, how many can be paid for)
    Attack { can: Vec<u32>, opps: Vec<u8>, walkers: Vec<(u32, u8)>, only: Vec<(u32, Vec<u32>)>, must: Vec<u32>, most: usize, alone: Vec<u32>, tax: Vec<(u8, i32, usize)>, hint: Vec<(u32, u32)> },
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
    /// the last play of this main phase made mana
    pub made: bool,
    /// the Equipment moved in this main phase, once for every time
    pub moved: Vec<u32>,
    /// whose effect is being carried out, permanents the person was just asked about, combos let go (turn, question)
    pub by: Option<(CardId, u8)>,
    pub heard: Vec<u32>,
    pub let_go: Vec<(u32, String)>,
    /// (attacker, planeswalker) for the attack being declared; the total power that the next choice needs
    pub walkers: Vec<(u32, u32)>,
    pub power: i32,
    /// `Move::Hold`
    pub hold: bool,
    /// tests: answers by itself, and keeps the questions
    pub auto: Option<(Auto, Vec<Ask>)>,
}
#[derive(Clone)]
pub enum Auto { Hints, Random(Rng),
    /// plays lands only and says no to every instant: the most questions
    Holds,
    /// (src/trial.rs) chooses at random among what it is asked, does nothing by itself and attacks as it was told: (creature, player)
    Picks(Rng, Vec<(u32, u32)>) }
impl Human {
    pub fn new(seat: u8, moves: Vec<Move>) -> Human {
        Human { seat, moves, next: 0, ask: None, log: vec![], snaps: vec![], fights: vec![], skip: None, same: vec![], crowd: vec![], aimed: vec![], busy: false, deaf: 0, made: false, moved: vec![], by: None, heard: vec![], let_go: vec![], walkers: vec![], power: 0, hold: false, auto: None }
    }
}
impl Auto {
    fn answer(&mut self, a: &Ask) -> Move {
        if let (Auto::Holds, Ask::Act { choices, .. }) = (&*self, a) { return Move::Act(choices.iter().position(|c| c.kind == "land").unwrap_or(0)) }
        if let Auto::Picks(r, go) = self {
            return match a {
                Ask::Pick { options, min, max, .. } => {
                    let n = options.len() - (options.len() > 1 && options.last().and_then(|o| o.text.as_ref()).is_some_and(|t| t.starts_with("Let the pilot"))) as usize;
                    let mut v: Vec<usize> = (0..n).collect();
                    r.shuffle(&mut v);
                    v.truncate(if r.below(3) > 0 { *max } else { min + r.below(max - min + 1) });
                    Move::Pick(v)
                }
                Ask::Attack { can, .. } => Move::Attack(go.iter().copied().filter(|x| can.contains(&x.0)).collect()),
                Ask::Block { .. } => Move::Block(vec![]),
                _ => Move::Act(0),
            };
        }
        let Auto::Random(r) = self else { return a.hint() };
        match a {
            Ask::Act { choices, .. } => match r.below(40) { 0 => Move::Pass(Pause::Turn), 1 => Move::Pass(Pause::Mine), 2..=9 => Move::Act(0), _ => Move::Act(r.below(choices.len())) },
            Ask::Pick { options, min, max, .. } => {
                let mut v: Vec<usize> = (0..options.len()).collect();
                r.shuffle(&mut v);
                v.truncate(min + r.below(max - min + 1));
                if r.below(8) == 0 { Move::Same(v) } else { Move::Pick(v) }
            }
            Ask::Attack { can, opps, walkers, .. } => {
                let at: Vec<u32> = opps.iter().map(|&q| q as u32).chain(walkers.iter().map(|w| WALKER + w.0)).collect();
                Move::Attack(can.iter().filter_map(|&c| { let k = r.below(at.len() + 1); at.get(k).map(|&q| (c, q)) }).collect())
            }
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
/// counters, creature, summoning sick, damage, type it has been given, counters of other kinds
type PermSnap = (u32, CardId, u8, u8, i32, i32, i32, u32, i32, i32, u8, u8, i32, String, String);
#[derive(Clone, Serialize)]
pub struct PlayerSnap {
    pub life: i32,
    pub alive: bool,
    pub hand: Vec<CardId>,
    pub lib: usize,
    pub gy: Vec<CardId>,
    pub cmd: bool,
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub partner: bool,
    pub energy: i32,
    pub exile: Vec<CardId>,
    /// "initiative", and the room of the dungeon this player is in
    #[serde(skip_serializing_if = "String::is_empty")]
    pub quest: String,
    /// mana in the pool: white, blue, black, red, green, colourless
    pub pool: [i32; 6],
    /// the top card of the library, if everybody sees it, or its owner may look at it and is the one who watches
    pub top: Option<CardId>,
    /// --- named5: the hand lies open (an opponent's Telepathy)
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub open: bool,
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
            pl: self.pl.iter().enumerate().map(|(p, q)| PlayerSnap { open: self.any.named && self.bf.iter().any(|m| m.ctrl != p as u8 && !m.blank && self.def(m.card).r.bares_hands), quest: self.quest_of(p as u8), pool: q.pool, top: self.top_seen(p as u8), life: q.life, alive: q.alive, hand: q.hand.clone(), lib: q.library.len(), gy: q.gy.clone(), cmd: q.cmd_zone, partner: q.partner_zone, energy: q.energy,
                exile: q.exile.iter().filter(|e| e.until >= self.turn).map(|e| e.card).collect() }).collect(),
            // (a noted card is shown by its name: everybody knows it)
            bf: self.bf.iter().map(|m| (m.id, self.face(m.noted.unwrap_or(m.card)), m.ctrl, m.tapped as u8, m.p, m.t, m.attacking.map_or(-1, |q| q as i32), m.attached, m.counters, if m.number > 0 { m.number } else { m.charge },
                (m.types & CREATURE != 0) as u8, m.sick as u8, m.dmg,
                // (the type it has been given: a Coward, and no Goblin any more)
                m.csub.map_or(String::new(), |k| self.db.sub_names(k & !self.def(m.card).subs).join(" ")),
                // --- hermes (a commander that has become something else for good)
                { let mut s = self.told_apart(m); if m.stays && m.orig.is_some() && self.is_commander(m) { s = if s.is_empty() { "commander".into() } else { format!("{s}, commander") } } if let (true, Some(q)) = (is_battle(m.types), m.mark) { s = format!("protected by P{}", q + 1) } s })).collect(),
        }
    }
    fn top_seen(&self, p: u8) -> Option<CardId> {
        let watches = self.human.as_ref().is_none_or(|h| h.seat == p);
        let seen = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).map(|m| &self.def(m.card).r).any(|r| r.cast_top.is_some() && (r.top_acts || watches) || r.from_top.is_some() && watches || r.permits.iter().any(|k| k.top));
        // --- named5 (Lantern of Insight)
        let seen = seen || self.any.named && self.bf.iter().any(|m| !m.blank && self.def(m.card).r.bares_tops);
        if seen { self.pl[p as usize].library.last().copied() } else { None }
    }
    pub fn is_human(&self, p: u8) -> bool {
        self.depth == 0 && self.human.as_ref().map_or(false, |h| h.seat == p && !h.busy)
    }
    /// The person's next move, or the question: then the game is over as far as everything that still runs is concerned.
    fn decide(&mut self, ask: impl FnOnce(&Game) -> Ask) -> Option<Move> {
        let h = self.human.as_mut()?;
        while let Some(Move::Hold(on)) = h.moves.get(h.next) { h.hold = *on; h.next += 1 }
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
            Pick::Perm(id) => Opt { perm: Some(*id), card: self.idx(*id).map(|i| self.face(self.bf[i].card)), ..o },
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
        let k = |m: &Perm| (m.card, m.orig, (m.owner, m.ctrl, m.tapped, m.sick && m.types & CREATURE != 0, m.blank, m.copy, m.until, m.attached), (m.p, m.t, m.kw, m.dmg, m.counters, m.charge, m.stun), (m.attacking, m.used, m.exiled.len(), m.kept.len(), m.shields, m.marks.clone()));
        a == b || k(&self.bf[i]) == k(&self.bf[j]) && !self.bf.iter().any(|m| m.attached == *a || m.attached == *b)
    }
    /// `min` to `max` of these, by their places and in the order picked. Not asked when there is nothing to decide.
    /// `hint`: the pilot's choice (also what counts when nobody is asked), with a legal number of places.
    #[allow(clippy::too_many_arguments)]
    pub fn choose_some(&mut self, p: u8, title: &str, about: Option<CardId>, of: &[Pick], min: usize, max: usize, hint: impl FnOnce(&Game) -> Vec<usize>) -> Vec<usize> {
        let (n, max) = (of.len(), max.min(of.len()));
        let min = min.min(max);
        let power = self.human.as_mut().map_or(0, |h| std::mem::take(&mut h.power));
        if self.over || !self.is_human(p) || max == 0 || min == max && (min == n || of.iter().all(|x| self.alike(x, &of[0]))) { return hint(self) }
        let mut options: Vec<Opt> = of.iter().map(|x| self.tell(x)).collect();
        if power > 0 { for o in &mut options { if let Some(i) = o.perm.and_then(|x| self.idx(x)) { o.crews = self.crew_power(&self.bf[i]) - self.bf[i].p } } }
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
        // --- blocks (an ability that something else gives: that card)
        let shown = about.map(|c| self.def(c).giver.unwrap_or(c));
        let m = self.decide(|g| {
            // (nobody needs a hint for a choice at random)
            let mut h = if g.human.as_ref().is_some_and(|h| matches!(h.auto, Some((Auto::Picks(..), _)))) { vec![] } else { hint.take().unwrap()(g) };
            // always an answer that would be taken
            let raw = h.clone();
            let mut seen = vec![];
            h.retain(|k| *k < n && !seen.contains(k) && { seen.push(*k); true });
            h.truncate(max);
            for k in 0..n { if h.len() < min && !h.contains(&k) { h.push(k) } }
            if cfg!(test) && h != raw { println!("HINT {raw:?} of {n} ({min}-{max}): {title}") }
            plan = Some(h.clone());
            Ask::Pick { title: title.into(), card: shown.map(|c| g.face(c)), options: options.clone(), min, max, power, hint: h }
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
    /// Does the card itself say that this may be left out? `verb`: what is done ("return"); only sentences with it count.
    pub fn optional(&self, c: &Ctx, verb: &str) -> bool {
        self.rules_text(c.src.card).split(['\n', '•']).flat_map(|l| l.split(". ")).any(|s| s.contains(verb) && (s.contains(" may ") || s.contains("up to")))
    }
    /// "You may" of a trigger whose effect asks nothing itself: does the person leave it out? Only where that can be right: cards are drawn from
    /// a library that runs out, a creature is exerted, an Equipment becomes a land. (A token or a counter more is always taken.)
    pub fn turns_down(&mut self, fx: &'static [Fx], c: &Ctx) -> bool {
        let p = c.ctrl;
        let verb = match fx.first() {
            Some(Fx::Draw { who: Sel::You, .. }) if self.pl[p as usize].library.len() < 20 => "draw",
            Some(Fx::Exert) => "exert",
            Some(Fx::TurnInto { .. }) => "transform",
            _ => return false,
        };
        if self.over || !self.is_human(p) || !self.rules_text(c.src.card).contains(&format!("you may {verb}")) { return false }
        let title = self.titled(p, || format!("You may: {}. Do it?", self.words_on(fx, &c.src, &c.it)));
        !self.choose_may(p, &title, Some(c.src.card), |_| true)
    }
    /// The text of this side of a card, in small letters and without the reminders in brackets.
    pub(crate) fn rules_text(&self, c: CardId) -> String {
        let mut deep = 0;
        self.def(c).text.split(" // ").next().unwrap_or("").chars().filter(|&k| { if k == '(' { deep += 1 } let out = deep == 0; if k == ')' { deep -= 1 } out }).collect::<String>().to_lowercase()
    }
    /// The permanents that the card allows as a target, the person's own last.
    fn all_targets(&self, f: &Filter, c: &Ctx, ok: impl Fn(&Game, usize) -> bool) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.bf.len()).filter(|&i| self.targetable(i, c.ctrl) && self.fits_at(f, i, c.ctrl, c.src.id) && ok(self, i)).collect();
        v.sort_by_key(|&i| self.bf[i].ctrl == c.ctrl);
        v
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
        self.aim_covered = false;
        if self.depth == 0 { if let Some(h) = &mut self.human { h.aimed.clear() } }
    }
    /// The permanents an effect is about; the target of the person's own is asked for (`title`), once for all effects of a spell.
    /// `harm`: see `sel_perms`.
    pub fn aim_perms(&mut self, harm: Option<i32>, title: &str, to: &Sel, c: &Ctx) -> Vec<u32> {
        let (Sel::Target(f) | Sel::Defending(f)) = to else { return self.sel_perms(harm, to, c) };
        if self.over || !self.is_human(c.ctrl) { return self.sel_perms(harm, to, c) }
        // (one chosen before it was cast: the piece of a combo)
        if let Some(i) = self.force.and_then(|t| self.idx(t)).filter(|&i| self.targetable(i, c.ctrl) && self.fits_at(f, i, c.ctrl, c.src.id)) { return vec![self.bf[i].id] }
        let key = format!("{to:?}");
        if let Some(x) = self.human.as_ref().and_then(|h| h.aimed.iter().find(|x| x.0 == c.src.card && x.1 == key)) { return vec![x.2] }
        let of = |g: &Game| g.all_targets(f, c, |g, i| matches!(to, Sel::Target(_)) || g.bf[i].ctrl == c.that);
        let Some(i) = self.choose_perm(c.ctrl, title, Some(c.src.card), false, of, |g| g.sel_perms(harm, to, c).first().and_then(|&id| g.idx(id))) else { return vec![] };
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
        self.opps(p).into_iter().filter(|&q| self.open_to(q, p)).chain(me.then_some(p)).collect()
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
            Some(Fx::AllBecome) => "Your nonland permanents become copies of which #?".into(),
            Some(Fx::TripleHits) => "Triple the damage of which #?".into(),
            Some(Fx::Lizard) => "Turn which # into a Lizard?".into(),
            Some(Fx::If { other, .. }) if !other.is_empty() => self.target_words(other, c),
            _ => "Target which #?".into(),
        }
    }
    /// Effects in a few words, for "may" and "unless".
    pub fn words(&self, fx: &[Fx]) -> String { self.raw_words(fx).replace(IT, "it") }
    /// The same with the name of what "it" is, unless that is the source itself.
    pub fn words_on(&self, fx: &[Fx], src: &View, it: &View) -> String {
        if src.id == it.id { self.words(fx) } else { self.raw_words(fx).replace(IT, &self.def(it.card).name) }
    }
    fn raw_words(&self, fx: &[Fx]) -> String { fx.iter().map(|f| self.fx_words(f)).filter(|w| !w.is_empty()).collect::<Vec<_>>().join(", ") }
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
        self.unseen(p, |g| for k in v.into_iter().rev() { g.discard_at(p, k); });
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
        self.aim_copied(p, card, |g| (0..g.bf.len()).filter(|&i| !g.bf[i].turned && g.fits_at(f, i, p, 0)).collect(), |g| g.pick_clone(p, card, f))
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
    /// The modes that a person can't choose, as bits: they need a target and there is none (601.2c, 603.3c). None if that is all of them. The pilot
    /// is asked about every mode as before: one that does nothing is seldom its best.
    pub(crate) fn dead_modes(&self, p: u8, of: &[Vec<Fx>], c: &Ctx) -> u32 {
        if !self.is_human(p) { return 0 }
        let out = of.iter().enumerate().filter(|x| self.dead_mode(p, x.1, c)).fold(0, |a, (k, _)| a | 1 << k);
        if out + 1 == 1 << of.len() { 0 } else { out }
    }
    pub(crate) fn dead_mode(&self, p: u8, fx: &[Fx], c: &Ctx) -> bool {
        // (a number that is only known as it happens decides: not looked at)
        let told = |f: &Filter| f.0.iter().all(|f| f.more.as_ref().is_none_or(|m| m.by.is_empty()));
        match fx.first() {
            Some(Fx::Remove { to: Sel::Target(f), .. } | Fx::Damage { to: Sel::Target(f), .. } | Fx::Aim { f, may: false, .. } | Fx::AimTrick { f, may: false, .. } | Fx::FightIt { f, may: false, .. }) => told(f) && self.targets_of(f, p, c).is_empty(),
            // --- moves
            Some(Fx::Portion { f, may: false, .. } | Fx::Control { to: Sel::Target(f), may: false, .. }) => told(f) && !(0..self.bf.len()).any(|i| self.targetable(i, p) && self.fits_at(f, i, p, c.src.id)),
            _ if self.nothing_lies(fx, p) => true,
            _ => false,
        }
    }
    /// `try_each` for whoever decides: the pilot tries every option on a copy, a person is asked (`show`: option k in the
    /// words of the page) and has what the pilot would do as the hint.
    #[allow(clippy::too_many_arguments)]
    #[track_caller]
    pub fn ask_each(&mut self, p: u8, title: &str, about: Option<CardId>, n: usize, show: impl Fn(&Game, usize) -> Pick, go: impl Fn(&mut Game, usize)) -> usize {
        if self.asks_second(p) { self.say_options(title, about, n, &show) }
        let place = std::panic::Location::caller();
        let k = self.ask_by(p, title, about, n, show, |g| {
            if !g.is_human(p) || n <= HINTED { return g.try_each_at(p, n, &go, place) }
            // the person sees every option, the pilot tries the first few and the last ("none")
            let at = |k: usize| if k + 1 == HINTED { n - 1 } else { k };
            at(g.try_each(p, HINTED, |g, k| go(g, at(k))))
        });
        self.forget_options();
        k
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
        let mut out: Vec<String> = of.iter().map(|o| if o.is_empty() { "Don't".into() } else if one { "Do it".into() } else { self.words(o) }).collect();
        // --- sets (in the same words, but not the same: in the card's order)
        for k in (0..out.len()).rev() { if out.iter().filter(|w| **w == out[k]).count() > 1 { out[k] += [" (the first)", " (the second)", " (the third)"].get(k).copied().unwrap_or(" (the last)") } }
        out
    }
    fn fx_words(&self, f: &Fx) -> String {
        let n = |n: &Num| if let Num::Lit(n) = n { n.to_string() } else { "some".into() };
        // "draw 2", "each player draws 2"
        let does = |s: &Sel, verb: &str| match s {
            Sel::Players => "each player ", Sel::Opps => "each opponent ", Sel::OtherOpps => "each other opponent ", Sel::ThatPlayer | Sel::Marked | Sel::Assailant => "that player ", Sel::ItsController => "its controller ", Sel::ItsOwner => "its owner ",
            Sel::LowOpp | Sel::WeakOpp | Sel::RandomOpp => "an opponent ", _ => return verb.to_string(),
        }.to_string() + verb + "s";
        let cards = |n: String| if n == "1" { "a card".into() } else { n + " cards" };
        let kws = |k: &Kw| { let k = k.0; [(FLYING, "flying"), (HASTE, "haste"), (TRAMPLE, "trample"), (DEATHTOUCH, "deathtouch"), (LIFELINK, "lifelink"), (FIRST, "first strike"), (DOUBLE, "double strike"), (MENACE, "menace"), (INDESTRUCTIBLE, "indestructible"), (HEXPROOF, "hexproof"), (VIGILANCE, "vigilance"), (UNBLOCKABLE, "can't be blocked")].iter().filter(|x| k & x.0 != 0).map(|x| x.1).collect::<Vec<_>>().join(", ") };
        let plus = |n: &Num| if let Num::Lit(n) = n { format!("{n:+}") } else { "+X".into() };
        let boost = |p: &Num, t: &Num, k: &Kw| { let k = kws(k); if !matches!((p, t), (Num::Lit(0), Num::Lit(0))) { format!("{}/{}{}{k}", plus(p), plus(t), if k.is_empty() { "" } else { " and " }) } else if k.is_empty() { "an ability".into() } else { k } };
        match f {
            Fx::Draw { n: k, who } => format!("{} {}", does(who, "draw"), cards(n(k))),
            Fx::Discard { n: k, who } => format!("{} {}", does(who, "discard"), if matches!(k, Num::Lit(9..)) { if matches!(who, Sel::You) { "your hand".into() } else { "their hand".into() } } else { cards(n(k)) }),
            Fx::Life { n: k, who } => format!("{} {} life", does(who, "gain"), n(k)),
            Fx::AddMana { n: k, c, .. } => format!("add {} {}", n(k), ['W', 'U', 'B', 'R', 'G', 'C'].iter().position(|x| x == c).map_or("mana of any colour".into(), |k| COLOUR_NAMES[k].to_lowercase())),
            Fx::Charge { n: Num::Lit(1) } => "put a counter on it".into(),
            Fx::Charge { .. } => "change its counters".into(),
            Fx::BecomeType { sub, to, .. } => format!("{} becomes a {sub}", sel_words(to)),
            Fx::PumpAttacker { p, t, kw, .. } => format!("a creature: {}", boost(p, t, kw)),
            Fx::HitPlayer { n: k, loss: true } => format!("a player loses {} life", n(k)),
            Fx::HitPlayer { n: k, .. } => format!("{} damage to a player", n(k)),
            Fx::Regenerate { .. } => "regenerate a creature".into(),
            Fx::Regrow { .. } => "return a card from your graveyard".into(),
            Fx::RegrowSelf { .. } => "return it from your graveyard".into(),
            Fx::RegrowAll { .. } => "return all cards with that mana value from your graveyard to the battlefield".into(),
            Fx::Damage { n: k, .. } => format!("{} damage", n(k)),
            Fx::Token { name, .. } => format!("create {name}"),
            Fx::Remove { how, to } => format!("{}{} {}", how_words(*how), if matches!(how, How::Destroy | How::Exile | How::Sacrifice) { "" } else { ":" }, sel_words(to)).trim().to_lowercase(),
            Fx::CantBlock { f, max } => format!("{} can't block (up to {})", filter_words(f), n(max)),
            Fx::Wane { n: k, f, .. } => format!("{} -1/-1 on a {}", n(k), filter_words(f)),
            Fx::Pump { p, t, kw, to, .. } => format!("{} to {}", boost(p, t, kw), sel_words(to)),
            Fx::LoseLife { n: k, who } => format!("{} {} life", does(who, "lose"), n(k)),
            Fx::Drain { n: k } => format!("each opponent loses {} life, you gain as much", n(k)),
            Fx::Mill { n: k, .. } => format!("mill {}", n(k)),
            Fx::TurnInto { name, .. } => format!("transform into {name}"),
            Fx::AllBecome => "your nonland permanents become copies of it".into(),
            Fx::TurnUp => "turn it face up".into(),
            Fx::May { fx } | Fx::MayPay { fx, .. } => self.raw_words(fx),
            Fx::Tutor { to: Spot::Hand, .. } => "search for a card, into your hand".into(),
            Fx::Tutor { to: Spot::Graveyard, .. } => "search for a card, into the graveyard".into(),
            Fx::Tutor { .. } => "search for a card, onto the library".into(),
            Fx::Sacrifice { .. } => "sacrifice a permanent".into(),
            Fx::Counters { n: k, .. } => if matches!(k, Num::Lit(1)) { "a +1/+1 counter".into() } else { format!("{} +1/+1 counters", n(k)) },
            Fx::Choose { .. } => "choose one".into(),
            Fx::TakeLand => "take a land".into(),
            Fx::MillToLand => "mill until a land".into(),
            Fx::Roost { .. } => "put a creature card from your hand or graveyard onto the battlefield".into(),
            Fx::RaiseLess { .. } => "return a creature card from your graveyard to the battlefield".into(),
            Fx::HomeThen { .. } => "return it to hand".into(),
            Fx::AsPlayer { .. } => "a player's creatures get a +1/+1 counter each".into(),
            Fx::Hush => "prevent the damage of a source".into(),
            // --- sephiroth
            Fx::Mark { fx, .. } => self.raw_words(fx),
            Fx::MayPitch { then } => format!("discard a card, then: {}", self.raw_words(then)),
            Fx::Cells { pt } => format!("a cell counter on a creature, then your modified creatures are {}/{}", pt[0], pt[1]),
            Fx::Rise => "return it from your graveyard to the battlefield tapped".into(),
            Fx::Palm => "prevent the next damage of a source to you and deal it to its controller".into(),
            Fx::HandOn => "a creature of yours gets its counters and an Equipment and is indestructible".into(),
            Fx::Offspring { .. } => "create a 1/1 copy of it".into(),
            Fx::TopLand => "look at the top card, a land may enter tapped".into(),
            Fx::EatCard => "exile a card from a graveyard".into(),
            Fx::Reclaim { .. } => "exile a card from your graveyard, you may cast it".into(),
            Fx::FetchOrHand { .. } => "search for a land".into(),
            Fx::Chain => "exile the top card, you may play it".into(),
            Fx::NextHaste => "your next creature spell this turn has haste".into(),
            Fx::EmptyGraves => "exile graveyards".into(),
            // --- axonil
            Fx::Reborn { name } => format!("return it to the battlefield tapped as {name}"),
            Fx::TurnBack => "transform it".into(),
            Fx::Kindle => "you may exile that many cards from the top of your library and play them this turn".into(),
            Fx::Stoke => "exile the top card of your library, you may play it".into(),
            Fx::Erupt => "the cards exiled with it go to the graveyard, and it deals that much damage to each opponent".into(),
            Fx::Sift { n, .. } => format!("exile the top {n} cards and choose one to play"),
            Fx::Bane => "an enchantment hurts its controller, unless it is sacrificed".into(),
            Fx::Brawl => "exile the top card, your commander gets its mana value as power".into(),
            Fx::Parch => "your opponents can't gain life this turn".into(),
            Fx::Imprison => "exile a land of yours: lands with its name make one more mana".into(),
            Fx::TwoDraw => "two players draw a card".into(),
            Fx::LookAndSteal { .. } => "look at the top cards and take one".into(),
            Fx::StealCards { .. } => "take cards from the library".into(),
            Fx::LoseGame => "you lose the game".into(),
            Fx::HalveLife { who } => format!("{} half the life, rounded up", does(who, "lose")),
            Fx::Donate { .. } => "an opponent gains control of a creature".into(),
            Fx::Trade { .. } => "exchange control of two permanents".into(),
            Fx::SwapText { .. } => "exchange the text boxes of two creatures".into(),
            Fx::Fasten { .. } => "attach it to a creature".into(),
            Fx::GoHome => "each player gains control of all creatures they own".into(),
            Fx::TakeBack => "gain control of a permanent you own".into(),
            Fx::GiveMany => "an opponent gains control of your permanents, you draw a card for each".into(),
            Fx::Unmask => "turn it face up".into(),
            Fx::SuspendTarget { n } => format!("exile a creature with {n} time counters, it gains suspend"),
            Fx::SlipOut => "+1/+1 counter on a creature, it phases out".into(),
            Fx::TaintedStrike => "+1/+0 and infect to a creature".into(),
            Fx::Hostage { .. } => "exile a permanent, you may cast it".into(),
            Fx::Duplicate { .. } => "a flying copy of a creature".into(),
            Fx::RaiseTapped { .. } => "return a card from your graveyard to the battlefield tapped".into(),
            Fx::Rearrange { n } => format!("put the top {n} cards back in any order"),
            Fx::Vial { .. } => "put a creature card from your hand onto the battlefield".into(),
            Fx::FromVoid => "play a card with a void counter".into(),
            Fx::RaiseX { .. } => "return a creature card from your graveyard to the battlefield".into(),
            Fx::WakeArtifact => "an artifact becomes a creature".into(),
            Fx::Plunder => "exile the top cards of a library, you may play them for free".into(),
            Fx::Herd { .. } => "exile creatures, a Boar for each".into(),
            Fx::Silence => "a player it dealt combat damage can't cast noncreature spells until your next turn".into(),
            Fx::Tempt { then } => format!("the Ring tempts you{}{}", if then.is_empty() { "" } else { ", then " }, self.raw_words(then)),
            Fx::RingBlock => "the blocking creature is sacrificed at end of combat".into(),
            // --- moves
            Fx::Elect { fx, .. } => format!("choose, then: {}", self.raw_words(fx)),
            Fx::Control { to, until, .. } => format!("gain control of {}{}", sel_words(to), if until.is_some() { " for a while" } else { "" }),
            Fx::Fix { .. } => "attach an Equipment or Aura".into(),
            Fx::Until { .. } => "turn over cards until one fits".into(),
            Fx::Portion { n: k, .. } => format!("{} +1/+1 counters divided", n(k)),
            Fx::Modes { .. } => "choose modes".into(),
            Fx::Move { from, to, every, .. } => {
                let w: Vec<&str> = [(1, "graveyard"), (2, "hand"), (4, "exile"), (8, "library"), (32, "exile")].into_iter().filter(|z| from.0 & z.0 != 0).map(|z| z.1).collect();
                format!("{} from {} {}", if *every { "cards" } else { "a card" }, w.join(" or "), match to { Goal::Battlefield => "onto the battlefield", Goal::Hand => "to hand", Goal::Exile => "into exile", Goal::Graveyard | Goal::Discard => "to the graveyard",
                    Goal::Top => "on top of the library", Goal::Bottom => "on the bottom of the library", Goal::Third => "third from the top of the library", Goal::Shuffle => "into the library", Goal::Stay => "is chosen", Goal::Kept => "and stays with this" })
            }
            // --- blocks
            Fx::LevelUp => "the next level".into(),
            Fx::Offer { fx } => format!("{}, and so does each opponent who likes; again for each of them", self.raw_words(fx)),
            Fx::Hold { .. } => "gain control of a target as long as this lasts".into(),
            Fx::FightGiver => "fight it".into(),
            Fx::CopyOf { .. } => "a token copy".into(),
            Fx::PayBolt => "pay {X} for X damage to any target".into(),
            Fx::VowAll => "each player keeps one creature, which can't attack you any more".into(),
            Fx::Refeed { n, .. } => format!("exile {n} cards from your graveyard to repeat this"),
            Fx::KeepCard => "exile a card from a graveyard".into(),
            Fx::Namesakes => "and everything else of that name".into(),
            Fx::Halves => "two copies with half its size".into(),
            Fx::TokenMana { .. } => "tap tokens for mana".into(),
            Fx::Give { fx } => format!("a gift: {}", self.raw_words(fx)),
            Fx::TopIs { fx, .. } => format!("reveal the top card: {}", self.raw_words(fx)),
            Fx::Prize => "draw a card whenever it deals combat damage until your next turn".into(),
            Fx::Tick | Fx::Anew => String::new(),
            // --- staples
            Fx::Tax { fx, .. } | Fx::ToWeak { fx } => self.raw_words(fx),
            Fx::Rad { .. } => "a rad counter".into(),
            Fx::GrowSome { .. } => "+1/+1 counters on your creatures".into(),
            Fx::DiscardTypes => "each player discards a card; you draw one for each card type among them".into(),
            Fx::CopyCard { pt, .. } => format!("a {}/{} token copy of it", pt[0], pt[1]),
            Fx::Exhume { .. } => "return a creature from a graveyard".into(),
            Fx::TakeUp => "attach an Equipment to it".into(),
            Fx::Salvage { .. } => "take a card that was milled this turn".into(),
            Fx::SecondLife { .. } => "a token copy of it".into(),
            Fx::Glean { n } => format!("exile the top {n} cards of an opponent's library"),
            Fx::Tuck { .. } => "put a card from your hand on the bottom of your library".into(),
            Fx::Shun { cost } => format!("pay {}, or your creatures can't attack that planeswalker", cost_text(cost)),
            Fx::Dice => "roll dice".into(),
            Fx::MoveOne => "move a counter".into(),
            Fx::TopToHand => "put the top card of your library into your hand".into(),
            Fx::Fire { n } => format!("add {n} red mana"),
            Fx::FrontAgain => "it returns with its front face up".into(),
            Fx::Haven => "you have protection from everything until your next turn".into(),
            Fx::Fade => "your permanents phase out, your life total can't change and nothing touches you until your next turn".into(),
            Fx::Steady => "your life total can't change this turn".into(),
            Fx::HexYou => "you have hexproof this turn".into(),
            Fx::Forbid { .. } => "your opponents can't cast these spells this turn".into(),
            Fx::NextSure { spells } => format!("the next {}spell you cast this turn can't be countered", if *spells { "instant or sorcery " } else { "" }),
            Fx::Etch { .. } => "exile a card from your hand for its colours".into(),
            Fx::OnTop => "a card from a graveyard on top of its owner's library".into(),
            Fx::Peek => "look at a hand".into(),
            Fx::Earthbend { n: k } => format!("a land becomes a creature with {} +1/+1 counters", n(k)),
            Fx::Guise { kw, to } => format!("{} to {} until your next turn", boost(&Num::Lit(0), &Num::Lit(0), kw), sel_words(to)),
            Fx::KeepKinds => "each opponent keeps one permanent of each type and sacrifices the rest".into(),
            Fx::Forfeit { f } => format!("sacrifice it unless you sacrifice a {}", filter_words(f)),
            Fx::Ping { n: k } => format!("{} damage to it", n(k)),
            Fx::Harvest { .. } => "draw that many cards".into(),
            Fx::Tide => "Islands make {U} more this turn".into(),
            Fx::AddMix { n: k, .. } => format!("add {} mana", n(k)),
            Fx::RaiseSome { .. } => "return cards from your graveyard to the battlefield".into(),
            Fx::Haunt { .. } => "return a creature from a graveyard under your control".into(),
            Fx::Summon { .. } => "search for a creature, onto the battlefield".into(),
            Fx::TopOff => "draw a card, then put this on top of your library".into(),
            Fx::LookOver { n } => format!("put the top {n} cards of your library back in any order"),
            Fx::ExileTop => "exile the top card of your library".into(),
            Fx::Lay => "exile the top card of your library; it comes to your hand at the beginning of your next end step".into(),
            Fx::OpenGrave { .. } => "a card in your graveyard may be cast this turn".into(),
            Fx::CastEngraved => "cast a copy of the exiled card".into(),
            Fx::Harness => "harness it".into(),
            Fx::Seal => "no more spells this turn".into(),
            Fx::ExperiencedReturn => "return a creature card from your graveyard".into(),
            Fx::OnceMay { fx } | Fx::MaySac { then: fx, .. } => self.raw_words(fx),
            Fx::RevealFor { .. } => "reveal cards until one enters".into(),
            Fx::StealCast => "exile the top card of their library; you may cast it this turn".into(),
            Fx::Decant => "move all counters from this onto a creature".into(),
            Fx::Backbite => "each creature deals 1 damage to its controller".into(),
            Fx::EchoGrave => "this becomes a copy of a permanent card in your graveyard until end of turn".into(),
            Fx::EchoMine { .. } => "this becomes a copy of an artifact".into(),
            Fx::Maze => "untap an attacking creature; it deals and is dealt no combat damage this turn".into(),
            Fx::Inkshield { .. } => "prevent all combat damage to you this turn, and create a token for each 1".into(),
            Fx::Ripples => "proliferate; permanents that got a counter may phase out".into(),
            Fx::NextImprovise => "the next spell you cast this turn has improvise".into(),
            Fx::HearthHome => "exile a creature you own, search for a basic land, and put both onto the battlefield".into(),
            Fx::CopyCast => "copy that spell".into(),
            // --- named
            Fx::Rampage => "until your next turn opponents' creatures attack somebody else than you each combat".into(),
            Fx::Mirage { .. } => "become a copy of another permanent".into(),
            // --- names4
            Fx::Truce { .. } => "each player may strengthen a creature or draw, and then can't attack you for a while".into(),
            Fx::KindShield { .. } => "it gains protection from a card type this turn".into(),
            Fx::Shades { .. } => "it gains protection from the colours of the other one this turn".into(),
            Fx::HueShield { .. } => "it gains protection from a color this turn".into(),
            Fx::Stutter { .. } => "counter a spell".into(),
            Fx::Obliterate => "exile everything that has a color its controller didn't choose alone".into(),
            Fx::ExileByVote => "vote for a permanent to exile".into(),
            Fx::Dilemma => "each opponent chooses silence or snitch".into(),
            Fx::JoinForces => "each player may pay mana; everybody draws that many cards".into(),
            Fx::OneOfEach { .. } => "take one card of each type from the top of your library".into(),
            Fx::Transmute => "sacrifice an artifact and search for another".into(),
            Fx::Deluge { .. } => "exile an instant or sorcery card from a graveyard and cast copies of it".into(),
            Fx::TwoDice { .. } => "roll two dice: damage to each creature, and Treasures".into(),
            Fx::Grind { .. } => "mill, again and again while the cards share a color".into(),
            Fx::Unspell => "return that spell to its owner's hand".into(),
            Fx::ReturnAuras => "return all Auras from your graveyard".into(),
            Fx::Voyage { .. } => "return creatures of a type from your graveyard".into(),
            Fx::Root { .. } => "return it face down as a Forest".into(),
            Fx::Scion { .. } => "exile one of the top cards: you may play it this turn".into(),
            Fx::PassRight => "the player to your right gains control of it".into(),
            Fx::HandOverSelf => "an opponent gains control of it".into(),
            Fx::Nemesis => "that much damage to any other target".into(),
            Fx::Arise { .. } => "return it as its other face".into(),
            Fx::CopyCommon => "copy that spell".into(),
            Fx::FreeIt => "cast it for nothing".into(),
            Fx::LandCombat => "another combat, for land creatures".into(),
            Fx::Vanguard | Fx::Stray => "exile the top card of your library: it may be played in turns like this".into(),
            Fx::StealSpells { .. } => "exile the top cards of that library: you may cast the spells this turn".into(),
            Fx::OpenTop { .. } => "exile the top cards of your library: some may be cast for nothing this turn".into(),
            Fx::Poach { .. } => "exile a card from an opponent's graveyard: you may cast it this turn".into(),
            Fx::CourtTop => "exile the top card of an opponent's library: you may play it".into(),
            Fx::LoseCounters => "each opponent loses all counters".into(),
            Fx::Blooded => "if it hits a player in this combat, this becomes prepared".into(),
            Fx::CastCopyX { .. } => "cast a copy of its spell for that X".into(),
            Fx::Mimic { .. } => "become a copy of it".into(),
            Fx::Handy => "it equips for {2} less, until the next upkeep".into(),
            Fx::Raid => "exile a card at random from each opponent's graveyard and cast these for nothing".into(),
            Fx::Starforge => "tap any number of artifacts: a creature gets +1/+0 for each".into(),
            Fx::CourtCopy { .. } => "copy an artifact or enchantment".into(),
            Fx::Second => "put it into its owner's library, second from the top".into(),
            Fx::Amulet => "pay one mana and keep its kind for later".into(),
            Fx::Cube => "double your unspent mana".into(),
            Fx::ExileToll => "each opponent exiles a card from hand or a permanent".into(),
            Fx::SiegeCopies => "a copy of the exiled creature attacks each opponent".into(),
            Fx::SiegeTake => "exile a creature of yours until this leaves".into(),
            Fx::Slice { .. } => "that player has it this turn, or it transforms".into(),
            Fx::AfterCombat => "it transforms at the end of combat".into(),
            Fx::Initiative => "take the initiative".into(),
            Fx::Venture { undercity: true } => "venture into Undercity".into(),
            Fx::Venture { .. } => "venture into the dungeon".into(),
            Fx::Runestone => "exile the top two cards of your library: you may play them".into(),
            Fx::HandAway => "exile your hand and draw as many cards; you may play them until the end of your next turn".into(),
            Fx::Impound => "exile a nonland card from that hand: its owner may cast it for {2} more".into(),
            Fx::TwoOf { .. } => "exile cards until two fit: cast one for nothing, the other goes to hand".into(),
            Fx::TapTuck => "tap creatures: a permanent of at most that mana value goes into its owner's library".into(),
            Fx::Lair => "draw three cards; you may cast one of them for nothing".into(),
            Fx::Throne => "the best creature of your top ten cards enters with three +1/+1 counters".into(),
            // --- names3
            Fx::NextGrown { .. } => "your next creature this turn enters with a +1/+1 counter more".into(),
            Fx::VeilMore => "use a loyalty ability of each of your planeswalkers once more this turn".into(),
            Fx::DoubleOwn => "double the counters that you have".into(),
            Fx::Reap { .. } => "put a creature and a land from the top cards onto the battlefield".into(),
            Fx::Unhook => "unattach an Equipment: its creature is tapped and indestructible this turn".into(),
            Fx::Elk { sub, pt, .. } => format!("it loses all abilities and is a {}/{} {sub}", pt[0], pt[1]),
            Fx::StripAll { .. } => "all creatures lose all abilities this turn".into(),
            Fx::Glimpse { n, .. } => format!("exile the top {n} cards, playable this turn"),
            Fx::Brand { .. } => "damage to that player is doubled until your next turn".into(),
            Fx::TopsBut { .. } => "each player exiles a spell; cast those that an opponent leaves you".into(),
            Fx::EndAgain => "another end step".into(),
            Fx::KeepUnder { .. } => "each player keeps only creatures with little power together".into(),
            Fx::Vouch => "a creature with a counter returns to hand if it dies this turn".into(),
            Fx::OneMore => "another counter where there is one".into(),
            Fx::Bombard => "exile a spell from your graveyard and cast copies of all exiled so".into(),
            Fx::Liken { .. } => "one of your artifacts becomes a copy of something else this turn".into(),
            Fx::Augury { .. } | Fx::Wonder { .. } => "cast some of the exiled cards for nothing".into(),
            Fx::ManifestHands { .. } => "manifest cards from hand and draw as many".into(),
            Fx::AddFor { .. } => "add mana that is only for some things".into(),
            Fx::LikeCard { .. } => "become a copy of a creature card in your graveyard, for its mana value".into(),
            Fx::LikeIt => "become a copy of it this turn".into(),
            Fx::GraveTurn => "cast instants and sorceries from any graveyard this turn".into(),
            Fx::Compel => "a creature has to block it".into(),
            Fx::WalkOut => "a creature with defender can attack this turn".into(),
            Fx::RegenAll { .. } => "regenerate them".into(),
            Fx::WithKept { fx } => self.raw_words(fx),
            // --- named3
            Fx::Riposte { .. } => "it deals that much damage".into(),
            Fx::TargetOther { fx } | Fx::Collect { fx } | Fx::LetX { fx, .. } => self.raw_words(fx),
            Fx::Pry => "exile the top card of their library, you may cast it for nothing".into(),
            Fx::Betrayal => "exile the graveyards of the others and cast from among them this turn".into(),
            Fx::Will => "play lands from your graveyard this turn".into(),
            Fx::HitMark => "exile it with a hit counter".into(),
            Fx::AirbendMany { .. } => "airbend any number of your permanents".into(),
            Fx::Levitate { .. } => "exile it, its owner may cast it".into(),
            Fx::CopyBrief => "copy that spell".into(),
            Fx::Shatter { .. } => "destroy any number of them".into(),
            Fx::PickHand => "cast a spell from their hand for nothing".into(),
            Fx::Sunder => "separate their permanents into two piles".into(),
            Fx::Bestow => "counters, a card and Treasures for three players".into(),
            Fx::EachPicks { .. } => "each opponent chooses".into(),
            Fx::Compare => "reveal the top cards".into(),
            Fx::Destiny => "whoever it attacked loses the game".into(),
            Fx::ExchangeLife => "exchange your life total with its toughness".into(),
            Fx::PreventNext { n, .. } => format!("prevent the next {n} damage to it"),
            Fx::Smog { n } => format!("a player discards {n} cards"),
            Fx::Comeuppance => "that much damage to its source instead".into(),
            Fx::CastOld => "cast an instant or sorcery card from your graveyard".into(),
            Fx::Encode { .. } => "encode it on a creature".into(),
            Fx::CastCipher { name } => format!("cast a copy of {}", name.trim_end_matches(" (copy)")),
            Fx::FireBy { .. } => "add red mana".into(),
            Fx::Reflect { .. } => "become a copy of another creature".into(),
            Fx::BlockingToken { .. } => "create a blocking token".into(),
            Fx::LateCombat => "another combat after your second main phase".into(),
            Fx::Shelve { .. } => "exile your other permanents for tokens".into(),
            Fx::TopFree => "cast the top card of your library for nothing".into(),
            Fx::Muzzle { .. } => "no spells this turn".into(),
            Fx::EndTurn => "end the turn".into(),
            Fx::Scar { kind, .. } => format!("a {} counter on a land", kind.0),
            // --- named5
            Fx::Mirrored { .. } => "the next creatures or planeswalkers this turn enter as copies of a creature".into(),
            Fx::Relegate { .. } => "a spell goes to the top or the bottom of its owner's library".into(),
            Fx::Clockspin => "one counter more or one less".into(),
            Fx::Distinct { .. } => "one or more of these, each for another opponent".into(),
            Fx::Supernova => "sacrifice it for a creature that was exiled with it".into(),
            Fx::DoomPile { n } => format!("{n} cards are your library, the rest is exiled"),
            Fx::Martyr => "all damage goes to one of your creatures".into(),
            Fx::Deadly => "that spell has deathtouch and lifelink".into(),
            Fx::Versed { .. } => "choose one".into(),
            Fx::Heading => "everybody attacks only the next opponent in one direction".into(),
            Fx::Warcraft => "you choose how creatures attack and block this turn".into(),
            Fx::Resound => "copy that spell".into(),
            Fx::Plume => "that spell comes back to hand at the end step".into(),
            Fx::Interred => "exile a card from a graveyard".into(),
            Fx::Pilfer => "exile the top card of that library".into(),
            Fx::LichCall => "a creature card in a graveyard may be cast this turn".into(),
            Fx::Encores { .. } => "encore for a card in your graveyard".into(),
            Fx::OnceAgain { n } => format!("{n} more loyalty abilities this turn"),
            Fx::Empower { .. } => "loyalty counters on a Jace token".into(),
            Fx::Dominion => "creatures from that graveyard come under your control".into(),
            Fx::Expunge { n } => format!("name a card: up to {n} of them are exiled"),
            Fx::Recite => "cast a card exiled with it for nothing".into(),
            Fx::Theorize => "a discarded card may be cast this turn".into(),
            Fx::Fling { .. } => "it deals damage and returns to hand".into(),
            Fx::Cocoon { .. } => "a copy of it that is a Food".into(),
            Fx::NotIt | Fx::NoWalkers | Fx::NoCreatures => String::new(),
            Fx::HandFree { .. } => "cast a card from your hand for nothing".into(),
            Fx::HasteSpell => "it has haste".into(),
            Fx::Yield => "each opponent exiles a creature of theirs".into(),
            Fx::ShuffleTheirs => "shuffle that library".into(),
            Fx::WalkIt => "it can attack this turn".into(),
            Fx::NextGuise => "your next creature this turn has hexproof until your next turn".into(),
            Fx::OwnerDoes { fx } => self.raw_words(fx),
            Fx::BurstFrom { .. } => "it deals damage to another target and to itself".into(),
            Fx::DoublePowerIt => "double its power".into(),
            Fx::AnyFree { .. } | Fx::FreeGrave { .. } => "cast such a card without paying its mana cost".into(),
            Fx::Suspect { .. } => "suspect it".into(),
            Fx::Poison { .. } => "poison counters".into(),
            Fx::Streak { fx } => self.raw_words(fx),
            Fx::Untouched => "opponents can't target it this turn".into(),
            Fx::TurnLess { .. } => "such spells cost less this turn".into(),
            Fx::NextFlash { .. } => "your next such spell this turn has flash".into(),
            Fx::NextConvoke => "your next spell this turn has convoke".into(),
            Fx::NextFree { .. } => "your next such spell this turn costs nothing".into(),
            Fx::HoldDown => "it stays tapped as long as this is there".into(),
            Fx::Silver => "one of the top two cards to hand, the other exiled with a silver counter".into(),
            Fx::SilverBack => "take a card with a silver counter".into(),
            // --- names2
            Fx::Lasts { .. } => "make it stronger or weaker for a while".into(),
            Fx::Cellar => "cast spells from your graveyard this turn".into(),
            Fx::Muck => "Swamps make {B} more this turn".into(),
            Fx::Perdition => "exchange its toughness with an opponent's life total".into(),
            Fx::NextCopies { .. } => "copy the next instant or sorcery you cast this turn".into(),
            Fx::EachColor { .. } => "protection from each color".into(),
            Fx::CallOver => "your commander comes for a turn".into(),
            Fx::SearchCast { .. } => "search for a card and cast it for nothing".into(),
            Fx::AirbendOne { .. } => "airbend it".into(),
            Fx::AllLive => "nobody loses life this turn".into(),
            Fx::Unlock { name, .. } => format!("unlock a door: {name}"),
            Fx::Guarded { .. } => "exile the top card face down, with a token that guards it".into(),
            Fx::Connives { .. } => "it connives".into(),
            Fx::Gate => "a creature can't be blocked by a player with the most life".into(),
            Fx::Brisk { .. } => "it can't be blocked except by creatures with haste".into(),
            Fx::Weld => "exchange an artifact for one from its controller's graveyard".into(),
            Fx::OneEach => "each player keeps one creature that you choose".into(),
            Fx::Replay { free: false } => "exile that card and play it this turn".into(),
            Fx::Unbound => "exile colorless cards from your library and cast them for nothing this turn".into(),
            Fx::FitOut => "attach your Auras and Equipment to one permanent".into(),
            Fx::Nauseam => "take cards from the top of your library for life".into(),
            Fx::Rack => "exchange cards of your hand with the top of your library".into(),
            Fx::Quiet { .. } => "its abilities can't be activated this turn".into(),
            Fx::ForCame { fx, .. } | Fx::PayUpTo { fx, .. } | Fx::Repeat { fx } => self.raw_words(fx),
            Fx::Aim { fx, .. } => self.raw_words(fx),
            Fx::CopyAs { .. } => "a token copy".into(),
            Fx::Reaim => "change the target of a spell to this creature".into(),
            Fx::UnlessPays { cost, fx } => format!("{} unless that player pays {}", self.raw_words(fx), cost_text(cost)),
            // the mapping's own name: "UntapLands" is "untap lands"
            _ => format!("{f:?}").chars().take_while(|c| c.is_alphanumeric()).flat_map(|c| [' ', c.to_ascii_lowercase()].into_iter().skip(!c.is_uppercase() as usize)).collect::<String>().trim().into(),
        }
    }

    // ---- targets and discards
    /// The target of a removal effect: the pilot's best, or the person's. (A copy's target is given by `force`.)
    pub fn aim_removal(&mut self, to: &Sel, how: How, c: &Ctx) -> Option<usize> {
        if how == How::Bounce && self.send_home.is_some() {
            if let Some(i) = self.send_home.take().and_then(|id| self.idx(id)) { return Some(i) }
        }
        if !self.is_human(c.ctrl) || self.force.is_some() { return self.pick_removal_target(to, how, c) }
        let may = matches!(to, Sel::Target(_)) && c.src.id != 0 && self.optional(c, how_verb(how));
        self.choose_perm(c.ctrl, how_title(how), Some(c.src.card), may, |g| g.removal_targets(to, c), |g| g.pick_removal_target(to, how, c))
    }
    /// What the rules allow as the target.
    fn removal_targets(&self, to: &Sel, c: &Ctx) -> Vec<usize> {
        let (Sel::Target(f) | Sel::Defending(f)) = to else { return vec![] };
        self.all_targets(f, c, |g, i| (!matches!(to, Sel::Defending(_)) || g.bf[i].ctrl == c.that) && !c.used.contains(&g.bf[i].id) && g.bf[i].tprot & c.src.colors == 0)
    }
    /// The target of n damage.
    pub fn aim_damage(&mut self, to: &Sel, n: i32, dt: bool, c: &Ctx) -> Option<Target> {
        if self.over || n <= 0 || !self.is_human(c.ctrl) || self.force.is_some() { return self.pick_damage_target(to, n, dt, c) }
        let any = matches!(to, Sel::AnyTarget);
        let mut of: Vec<Target> = if !any { vec![] } else {
            self.opps(c.ctrl).into_iter().filter(|&q| self.open_to(q, c.ctrl)).chain([c.ctrl]).filter(|&q| !c.used.contains(&(PLAYER | q as u32))).map(Target::Player).collect()
        };
        let ok = |g: &Game, i: usize| { let m = &g.bf[i]; m.types & (CREATURE | PLANESWALKER) != 0 && !(m.id == c.src.id && is_battle(m.types)) && !c.used.contains(&m.id) && m.tprot & c.src.colors == 0 && (!matches!(to, Sel::Defending(_)) || m.ctrl == c.that) };
        of.extend(match to {
            Sel::AnyTarget => (0..self.bf.len()).filter(|&i| self.targetable(i, c.ctrl) && ok(self, i)).collect(),
            Sel::Target(f) | Sel::Defending(f) => self.all_targets(f, c, ok),
            _ => vec![],
        }.into_iter().map(Target::Perm));
        if of.is_empty() { return None }
        let mut o: Vec<Pick> = of.iter().map(|t| match t { Target::Player(q) => Pick::Player(*q), Target::Perm(i) => Pick::Perm(self.bf[*i].id) }).collect();
        if matches!(to, Sel::Target(_)) && c.src.id != 0 && self.optional(c, "damage") { o.push(Pick::Text("None".into())) }
        let none = o.len() - 1;
        let k = self.choose(c.ctrl, &format!("Deal {n} damage to which target?"), Some(c.src.card), &o, |g| g.pick_damage_target(to, n, dt, c).and_then(|t| of.iter().position(|x| *x == t)).unwrap_or(if none == of.len() { none } else { 0 }));
        of.get(k).copied()
    }
    /// p discards n cards of its choice.
    /// Each of these players discards n cards at once: the person chooses before it sees what the others discard. How many cards it were.
    pub fn discard_all(&mut self, all: &[u8], n: usize) -> i32 {
        let mine = all.iter().copied().find(|&q| all.len() > 1 && self.is_human(q)).map(|q| (q, if n == 1 {
            self.choose_hand(q, "Discard a card", None, false, |_, _| true, |g| g.worst_card(q)).into_iter().collect()
        } else {
            let o: Vec<Pick> = self.pl[q as usize].hand.iter().map(|&c| Pick::Hand(c)).collect();
            self.choose_some(q, &format!("Discard {} cards", n.min(o.len())), None, &o, n, n, |g| g.worst(q, n))
        }));
        let mut k = 0;
        for &q in all {
            let had = self.pl[q as usize].hand.len();
            match &mine { Some((p, v)) if *p == q => { self.discard_these(q, v.clone()); } _ => self.discard(q, n) }
            k += had - self.pl[q as usize].hand.len();
        }
        k as i32
    }
    pub fn discard(&mut self, p: u8, n: usize) {
        if !self.is_human(p) || n < 2 { return self.unseen(p, |g| for _ in 0..n { if g.discard_worst(p).is_none() { return } }) }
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
        if let Some(h) = self.human.as_mut().filter(|h| direct && h.next > at && matches!(h.moves.get(h.next - 1), Some(Move::Pass(_)))) { h.deaf = turn }
        a
    }
    fn act_or_pass(&mut self, p: u8, when: When, title: &str, about: Option<CardId>, acts: impl FnOnce(&Game) -> Vec<Action>, hint: impl FnOnce(&Game, &[Action]) -> Action) -> Option<Action> {
        if self.over || !self.pl[p as usize].alive || !self.is_human(p) { return None }
        let mut a = vec![Action::Pass];
        for x in acts(self) { if !a.iter().any(|&y| self.twins(p, x, y)) { a.push(x) } }
        // (mana made by hand that nothing can use yet: the phase, and the mana with it, doesn't end unasked)
        let floats = matches!(when, When::Main1 | When::Main2) && self.human.as_ref().is_some_and(|h| h.made) && self.pl[p as usize].pool.iter().sum::<i32>() > 0;
        if a.len() == 1 && !floats { return None }
        let m = self.decide(|g| {
            let h = hint(g, &a);
            Ask::Act { when, title: title.into(), card: about.map(|c| g.face(c)), choices: a.iter().map(|&a| g.choice(p, a)).collect(), hint: a.iter().position(|x| *x == h || g.twins(p, *x, h)).unwrap_or(0) }
        });
        match m {
            Some(Move::Act(k)) => a.get(k).copied().filter(|a| *a != Action::Pass),
            Some(Move::Pass(u)) => { let t = self.turn; self.human.as_mut()?.skip = Some((u, t)); None }
            _ => None,
        }
    }
    /// Is it the same play, with another copy of the card or another one of several equal permanents?
    fn twins(&self, p: u8, a: Action, b: Action) -> bool {
        let perm = |x: u32, y: u32| x == y || x != 0 && y != 0 && self.alike(&Pick::Perm(x), &Pick::Perm(y));
        let hand = |h: usize, k: usize| { let q = &self.pl[p as usize].hand; h == k || h < q.len() && k < q.len() && q[h] == q[k] };
        a == b || match (a, b) {
            (Action::Cast(f, x), Action::Cast(g, y)) => (f == g || matches!((f, g), (From::Hand(h), From::Hand(k)) if hand(h, k)))
                && (x == y || x > 0 && y > 0 && self.from_card(p, f).is_some_and(|c| self.def(c).r.sac_cost.is_some()) && perm(x as u32, y as u32)),
            (Action::Ability(i, k, x), Action::Ability(j, l, y)) => k == l && perm(i, j)
                && (x == y || i == j && self.idx(i).and_then(|i| self.act_at(i, k)).is_some_and(|a| a.sac_f.is_some() || a.station) && perm(x as u32, y as u32)),
            (Action::Equip(e, t), Action::Equip(d, s)) => e == d && t != 0 && s != 0 && perm(t, s) || t == s && perm(e, d),
            (Action::Protect(h, x), Action::Protect(k, y)) => hand(h, k) && perm(x, y),
            (Action::At(f, x, t), Action::At(g, y, s)) => self.twins(p, Action::Cast(f, x), Action::Cast(g, y)) && (t == s || (t | s) & PLAYER == 0 && perm(t, s)),
            (Action::Hasten(k, x), Action::Hasten(l, y)) => k == l && perm(x, y),
            (Action::Cycle(h), Action::Cycle(k)) => hand(h, k),
            (Action::Crew(x), Action::Crew(y)) => perm(x, y),
            _ => false,
        }
    }
    /// The person's own turn begins: "until my turn" is over.
    pub fn no_longer_passes(&mut self, p: u8) {
        if self.is_human(p) { if let Some(h) = &mut self.human { h.skip = None } }
    }
    /// A Vehicle that p can crew now, and that could then attack or block.
    pub fn can_crew(&self, p: u8, id: u32) -> bool {
        let Some(i) = self.idx(id) else { return false };
        let m = &self.bf[i];
        // --- staples
        if self.any.staples && self.acts_banned(p) & m.types != 0 { return false }
        // --- late (a Mount: as a sorcery, whatever forbids abilities of artifacts)
        if self.def(m.card).r.saddle { return m.ctrl == p && !m.blank && m.types & CREATURE != 0 && m.detained.is_none() && self.active == p && !self.aside && matches!(self.phase, Phase::Main1 | Phase::Main2) && self.stack.is_empty() && self.crew_plan(id).is_some() }
        m.ctrl == p && !m.blank && m.types & CREATURE == 0 && m.detained.is_none() && self.law & STONY == 0 && (self.active != p || !m.sick || m.kw & HASTE != 0) && self.crew_plan(id).is_some()
    }
    pub fn human_crew(&mut self, p: u8, id: u32) {
        let (Some((mut use_, _)), Some(i)) = (self.crew_plan(id), self.idx(id)) else { return };
        let (card, n) = (self.bf[i].card, self.crew_of_mech(&self.bf[i]).unwrap_or(0));
        let of: Vec<u32> = self.bf.iter().filter(|c| c.ctrl == p && c.id != id && !c.tapped && c.types & CREATURE != 0 && self.crew_power(c) > 0).map(|c| c.id).collect();
        let verb = if self.def(card).r.saddle { "saddle" } else { "crew" };
        let title = self.titled(p, || format!("Tap creatures with total power {n} or more to {verb} {}", self.def(card).name));
        if let Some(h) = self.human.as_mut().filter(|h| h.seat == p) { h.power = n }
        let mut v = self.choose_perms(p, &title, Some(card), |_| of.clone(), 1, of.len(), |_| use_.clone());
        if self.over { return }
        // (not enough: the cheapest others as well)
        let power = |g: &Game, v: &[u32]| v.iter().filter_map(|&x| g.idx(x)).map(|i| g.crew_power(&g.bf[i])).sum::<i32>();
        while power(self, &v) < n { match use_.iter().position(|x| !v.contains(x)) { Some(k) => v.push(use_.remove(k)), None => break } }
        say!(self, "  {verb} {} with {}", self.def(card).name, v.iter().filter_map(|&x| self.idx(x)).map(|i| self.def(self.bf[i].card).name.as_str()).collect::<Vec<_>>().join(", "));
        // --- late
        if self.any.jots { self.late.crews.extend(v.iter().map(|&x| (id, x))) }
        for x in v { if let Some(k) = self.idx(x) { self.bf[k].tapped = true } }
        if let Some(i) = self.idx(id) { self.bf[i].crewed = true }
        self.refresh();
    }
    pub fn human_main(&mut self, p: u8) {
        let when = if self.phase == Phase::Main2 { When::Main2 } else { When::Main1 };
        self.made_mana(false);
        if let Some(h) = &mut self.human { h.moved.clear() }
        while let Some(a) = self.human_act(p, when, "", None, |g| g.main_acts(p), |g, acts| {
            // --- xyris and ivy
            let line = if g.any.feast { g.beacon_line(p) } else { None };
            // --- axonil
            let land = |g: &Game| g.pick_land(p).map(|f| g.heat_first(p, f).filter(|h| acts.iter().any(|a| a == h || a.cast().zip(h.cast()).is_some_and(|(x, y)| x.0 == y.0))).unwrap_or(Action::Land(f)));
            let best = match line.or_else(|| land(g)) {
                Some(a) => a,
                None => {
                    // (the pilot's hint: of what it would try itself)
                    let few = g.actions_of(p, false, false);
                    let rest: Vec<Action> = acts.iter().copied().filter(|a| !matches!(a, Action::Pass | Action::Land(_)) && few.contains(a) && !g.waits(p, *a) && g.legal_without_it(p, *a)).collect();
                    let best = g.main_hint(p, rest);
                    // (Vehicles last, as pilots do)
                    best.or_else(|| acts.iter().copied().find(|a| matches!(a, Action::Crew(id) if g.crew_plan(*id).is_some_and(|c| c.1)))).unwrap_or(Action::Pass)
                }
            };
            let same = |a: &Action| *a == best || matches!((a, best), (Action::Land(f), Action::Land(h)) if g.from_card(p, *f) == g.from_card(p, h));
            // (the first step of `Action::Swift` is named without what the list says about the cast)
            let first = |a: &Action| matches!((a.cast(), best.cast()), (Some((f, _)), Some((h, _))) if f == h);
            acts.iter().copied().find(same).or_else(|| acts.iter().copied().find(first)).unwrap_or(Action::Pass)
        }) {
            let had: i32 = self.pl[p as usize].pool.iter().sum();
            if let (Action::Equip(e, _), Some(h)) = (a, &mut self.human) { h.moved.push(e) }
            self.act(p, a);
            let made = matches!(a, Action::Ability(..)) && self.pl[p as usize].pool.iter().sum::<i32>() > had;
            self.made_mana(made);
        }
    }
    /// Has the person's last play made mana?
    fn made_mana(&mut self, yes: bool) { if let Some(h) = &mut self.human { h.made = yes } }
    /// The pilot's play in a main phase, of these: what it would keep for later isn't one.
    pub(crate) fn main_hint(&self, p: u8, mut acts: Vec<Action>) -> Option<Action> {
        // (several steps in one for the pilot: a person takes them one by one)
        if self.legal(p, Action::Swift) && self.deck(p).looper { acts.push(Action::Swift) }
        self.keep_for_loop(p, &mut acts);
        self.no_idle_gift(p, &mut acts);
        self.sash_stays_free(p, &mut acts);
        // --- xyris and ivy
        if self.any.feast { acts.retain(|&a| !self.waits_for_lead(p, a)) }
        // (an Equipment that costs nothing to move could go to and fro for ever)
        if let Some(h) = &self.human { acts.retain(|a| !matches!(a, Action::Equip(e, _) if h.moved.iter().filter(|x| *x == e).count() >= 3)) }
        // --- xyris and ivy
        let guide = if self.any.feast { self.guide_line(p) } else { None };
        if acts.is_empty() { return guide.map(|g| g.1) }
        // --- vren
        if let Some(a) = self.silence_first(p) { if acts.contains(&a) { return Some(a) } }
        // the last steps of a combo that wins
        if let Some((a, true)) = self.last_steps(p) { if acts.contains(&a) { return Some(a) } }
        // --- axonil (the deck's own plan: him before the land that burns, whole lines of burning, the Temple turned back)
        let burns = self.any.burn && self.led_by_heat(p);
        let all = if burns { self.main_acts(p) } else { vec![] };
        let offered = |acts: &[Action], a: Action| acts.iter().copied().find(|&b| b == a || a.cast().zip(b.cast()).is_some_and(|(x, y)| x.0 == y.0 && self.from_card(p, x.0).is_some_and(|c| !self.def(c).r.has_choice() && self.def(c).r.kicker.is_none())));
        if burns { if let Some(a) = self.awaken(p).and_then(|a| offered(&all, a)) { return Some(a) } }
        // --- xyris and ivy
        if self.any.feast { if let Some(a) = self.kill_line(p).filter(|a| acts.contains(a)) { return Some(a) } }
        let mut r = self.ranked(p, acts);
        while r.first().is_some_and(|x| x.0 > 0.05 && self.keep_for_later(p, x.0, x.1)) { r.remove(0); }
        if self.any.aims { self.keep_loot(p, &mut r) }
        self.save_for_end_step(p, &mut r, 0.05);
        // --- vren
        r.retain(|x| !self.tribute_waits(p, x.1));
        // --- axonil
        if burns {
            self.after_him(p, &mut r);
            self.hold_back(p, &mut r);
            self.pings_last(p, &mut r, 0.05);
            if let Some(a) = self.fury(p, &r).and_then(|a| offered(&all, a)) { return Some(a) }
        }
        let a = r.first().filter(|r| r.0 > 0.05).map(|x| x.1).filter(|&a| !self.attack_first(p, a)).unwrap_or(Action::Pass);
        // --- xyris and ivy
        if self.any.ivy { if let Some(a) = self.freed_first(p, &r) { return Some(a) } }
        if let Some(g) = guide.filter(|g| r.first().is_none_or(|x| g.0 > x.0)) { return Some(g.1) }
        let a = if self.any.feast { self.wheel_last(p, a, &r).unwrap_or(a) } else { a };
        let a = if self.any.ivy && a != Action::Pass && self.pump_kills(p, a) { Action::Pass } else if self.any.ivy { self.watcher_first(p, a, &r).or_else(|| self.body_first(p, a, &r)).unwrap_or(a) } else { a };
        // (against the last opponent some decks' pilots look further ahead)
        let a = self.duel_hint(p).map_or(a, |s| self.main_by(p, s, false, &r, a));
        match a { Action::Pass => None, Action::Swift => self.swift_first(p), _ => Some(a) }
    }
    fn main_acts(&self, p: u8) -> Vec<Action> {
        let mut acts = vec![];
        if self.pl[p as usize].land_drops > 0 {
            let q = &self.pl[p as usize];
            let from = (0..q.hand.len()).map(From::Hand).chain((0..q.exile.len()).map(From::Exile)).chain((0..if self.any.zones { q.gy.len() } else { 0 }).map(From::Gy)).chain([From::Top]);
            let mut seen: Vec<CardId> = vec![];
            for f in from {
                let Some(c) = self.from_card(p, f) else { continue };
                if seen.contains(&c) || !self.legal(p, Action::Land(f)) { continue }
                if let From::Exile(k) = f { if q.exile[k].until < self.turn { continue } }
                if f == From::Top && !self.bf.iter().any(|m| m.ctrl == p && self.def(m.card).r.cast_top.as_ref().map_or(false, |x| self.fits(x, &self.card_view(c, p), p, 0))) && !(self.any.bloom && self.from_the_top(p)) && !(self.any.zones && self.land_way(p, c, f).is_some()) { continue }
                seen.push(c);
                acts.push(Action::Land(f));
            }
        }
        acts.extend(self.actions(p, false).into_iter().filter(|&a| a != Action::Swift));
        if self.phase == Phase::Main1 { acts.extend(self.crews(p)) }
        // (what is meant for combat alone doesn't keep a main phase open)
        if acts.iter().all(|&a| self.for_combat(a)) { acts.clear() }
        acts
    }
    pub fn crews(&self, p: u8) -> Vec<Action> { self.bf.iter().map(|m| Action::Crew(m.id)).filter(|&a| self.legal(p, a)).collect() }
    /// Which one: "Forest, tapped, with Wild Growth".
    pub(crate) fn which(&self, id: u32) -> String {
        let Some(i) = self.idx(id) else { return "?".into() };
        let on: Vec<&str> = self.bf.iter().filter(|m| m.attached == id).map(|m| self.def(m.card).name.as_str()).collect();
        format!("{}{}{}", self.def(self.bf[i].card).name, if self.bf[i].tapped { ", tapped" } else { "" }, if on.is_empty() { String::new() } else { format!(", with {}", on.join(" and ")) })
    }
    /// What an ability does: its line on the card, or in the words of the mapping. "Sacrifice a Goblin" is two abilities there: another
    /// one, or the source itself.
    pub fn act_text(&self, i: usize, k: u8) -> Option<String> {
        let m = &self.bf[i];
        let d = self.def(m.card);
        // --- blocks
        if (LENT..STAGE).contains(&k) { let (c, a) = *self.lent_acts(i).get((k - LENT) as usize)?; return Some(format!("{}: {}", self.def(c).name, self.words(&a.fx))) }
        let (card, acts, k) = if k >= STAGE { let c = m.orig?; (c, &self.def(c).r.act[..], (k - STAGE) as usize) } else {
            let a = self.acts(m);
            (if d.r.top_acts && a.as_ptr() != d.r.act.as_ptr() { *self.pl[m.ctrl as usize].library.last()? } else { m.card }, a, k as usize)
        };
        Some(self.act_line(card, acts, k))
    }
    pub(crate) fn act_line(&self, card: CardId, acts: &[Act], k: usize) -> String {
        let a = &acts[k];
        let key = |a: &Act| format!("{:?} {:?}", a.cost, a.fx);
        let mut kinds: Vec<String> = vec![];
        for a in acts { let s = key(a); if !kinds.contains(&s) { kinds.push(s) } }
        let at = kinds.iter().position(|s| *s == key(a)).unwrap();
        let itself = a.sac && acts.iter().any(|b| b.sac_f.is_some() && key(b) == key(a));
        let text = self.def(card).text.split(" // ").next().unwrap_or("");
        let l: Vec<&str> = text.lines().filter(|l| l.contains(": ") && !l.starts_with('(')).collect();
        let few = |f: &dyn Fn(&str) -> bool| l.iter().copied().filter(|l| f(l)).collect::<Vec<&str>>();
        let sets = [few(&|l| !l.contains(": Add ")), few(&|l| !l.starts_with("{T}: Add ")), few(&|_| true)];
        let modes = bullets(text);
        let own = sets.iter().find(|s| s.len() == acts.len()).map(|s| s[k].to_string())
            .or_else(|| sets.iter().find(|s| s.len() == kinds.len()).map(|s| s[at].to_string()))
            .or_else(|| (sets[0].len() == 1 && modes.len() == acts.len()).then(|| modes[k].clone()))
            .or_else(|| (sets[0].len() == 1 && modes.is_empty()).then(|| sets[0][0].to_string()));
        match own {
            Some(s) if itself => format!("{} (sacrificing itself)", s.trim_end_matches('.')),
            Some(s) => s,
            None => {
                let mut pay = vec![];
                if a.sac { pay.push("sacrifice it".to_string()) }
                if a.life > 0 { pay.push(format!("pay {} life", a.life)) }
                format!("{}{}{}", pay.join(", "), if pay.is_empty() { "" } else { ": " }, self.words(&a.fx))
            }
        }
    }
    fn choice(&self, p: u8, a: Action) -> Choice {
        let new = |kind, card: Option<CardId>, on, cost, how| Choice { kind, card: card.map(|c| self.face(c)), on, to: 0, cost, how };
        match a {
            Action::Crew(id) => new("ability", self.idx(id).map(|i| self.bf[i].card), id, 0, format!("{} {}", if self.idx(id).is_some_and(|i| self.def(self.bf[i].card).r.saddle) { "saddle" } else { "crew" }, self.idx(id).and_then(|i| self.crew_of_mech(&self.bf[i])).unwrap_or(0))),
            Action::Land(f) => new("land", self.from_card(p, f), 0, 0, String::new()),
            // --- named3
            Action::Cast(f, crate::game::SUMMON) => {
                let c = self.from_card(p, f).unwrap();
                new("cast", Some(c), 0, self.def(c).r.from_home.map_or(0, |k| k.mv()), "put onto the battlefield, not cast".into())
            }
            Action::Cast(f, x) if x >= OMEN => {
                let c = self.from_card(p, f).and_then(|c| self.def(c).omen).unwrap();
                new("cast", Some(c), 0, self.spell_cost(p, c, f, x - OMEN).mv(), /* --- late */ if self.def(c).cost.x > 0 { format!("X = {}", x - OMEN) } else { String::new() })
            }
            // --- blocks
            Action::Cast(f, x) if x <= KID => {
                let c = self.choice(p, Action::Cast(f, KID - x));
                let k = self.kid_of(p).map_or(0, |k| k.1.mv());
                Choice { cost: c.cost + k, how: if c.how.is_empty() { "with offspring".into() } else { format!("{}, with offspring", c.how) }, ..c }
            }
            // --- staples
            Action::Cast(f, OFFERED) => {
                let c = self.from_card(p, f).unwrap();
                let o = self.offer_for(p, c, f);
                let name = o.and_then(|o| self.def(o.0).r.offer.as_ref()).map_or(String::new(), |x| x.name.clone());
                new("cast", Some(c), 0, o.map_or(0, |o| o.1.mv()), if matches!(f, From::Hand(_)) { name } else { format!("{name}, from elsewhere") })
            }
            Action::Cast(f, HALF) => {
                let h = self.from_card(p, f).and_then(|c| self.def(c).half);
                new("cast", h, 0, h.map_or(0, |h| self.def(h).mv), "the card's other half".into())
            }
            Action::Cast(f, MUTATE) => {
                let c = self.from_card(p, f).unwrap();
                new("cast", Some(c), 0, self.spell_cost(p, c, f, MUTATE).mv(), "mutate".into())
            }
            Action::Cast(f, SNEAK) => {
                let c = self.from_card(p, f).unwrap();
                new("cast", Some(c), 0, self.spell_cost(p, c, f, SNEAK).mv(), if self.def(c).r.ninjutsu { "ninjutsu: an unblocked attacker returns to hand" } else { "sneak: an unblocked attacker returns to hand" }.into())
            }
            Action::Cast(f, x) => {
                let c = self.from_card(p, f).unwrap();
                let d = self.def(c);
                let mut how = if d.r.life_x { format!("X = {x}, pay {x} life") } else if d.cost.x > 0 { format!("X = {x}") }
                    else if d.r.kicker.is_some() || d.r.alt.is_some() { ["", "with the extra cost"][(x != 0) as usize].into() }
                    else if let Some(k) = &d.r.other { if x == 1 { k.name.clone() } else { String::new() } }
                    else if !d.r.spree.is_empty() { mode_words(d, x) }
                    else if let Some(s) = d.r.mode_words.get((x - 1).max(0) as usize) { s.clone() }
                    else if !d.r.or_modes.is_empty() { bullets(&d.text).get(x.max(0) as usize).cloned().unwrap_or(format!("mode {x}")) }
                    else if !d.r.pick_one.is_empty() { Some(bullets(&d.text)).filter(|b| b.len() == d.r.pick_one.len()).and_then(|b| b.get((x - 1).max(0) as usize).cloned()).filter(|_| x > 0).unwrap_or(format!("mode {x}")) }
                    else if d.r.blight_x { format!("X = {x}, blight {x}") }
                    else if d.r.sac_x { format!("sacrificing {x}") }
                    else if d.r.sac_cost.is_some() { format!("sacrificing {}", self.which(x as u32)) }
                    else if d.r.modes > 1 { Some(bullets(&d.text)).filter(|b| b.len() == d.r.modes as usize).and_then(|b| b.get((x - 1).max(0) as usize).cloned()).unwrap_or(format!("mode {x}")) }
                    else if d.r.chapters.len() > 1 { format!("from chapter {x}") } else { String::new() };
                let place = match f { From::Hand(_) => "", From::Cmd | From::Partner => "command zone", From::Exile(_) => "from exile", From::Top => "top of the library", From::Gy(_) => "from the graveyard" };
                if !place.is_empty() { how = if how.is_empty() { place.into() } else { format!("{place}, {how}") } }
                let k = if d.r.chapters.is_empty() { if d.r.kicker.is_some() || d.r.alt.is_some() || d.cost.x > 0 || d.r.has_choice() { x } else { 0 } } else { 0 };
                Choice { to: if d.r.sac_cost.is_some() { x.max(0) as u32 } else { 0 }, ..new("cast", Some(c), 0, self.spell_cost(p, c, f, k).mv(), how) }
            }
            Action::Ability(id, k, x) => {
                let i = self.idx(id).unwrap();
                let d = self.def(self.bf[i].card);
                let ab = self.act_at(i, k).unwrap();
                let mut how: Vec<String> = vec![];
                if d.r.act.len() > 1 || d.r.top_acts {
                    how.push(self.act_text(i, k).unwrap_or_default());
                }
                if ab.cost.x > 0 || ab.cost.ex || ab.charge_x || ab.discard_x || ab.sac_many.is_some() { how.push(format!("X = {x}")) }
                if ab.sac_f.is_some() && x > 0 && !ab.cost.ex { how.push(format!("{} {}", if ab.sac_bounce { "returning" } else { "sacrificing" }, self.which(x as u32))) }
                if ab.station { how.push(format!("tapping {}", self.which(x as u32))) }
                let to = if (ab.sac_f.is_some() || ab.station) && !ab.cost.ex { x.max(0) as u32 } else { 0 };
                Choice { to, ..new("ability", Some(self.bf[i].card), id, self.act_cost(p, ab, self.view(i), if ab.cost.x > 0 { x } else { 0 }).mv(), how.join(", ")) }
            }
            Action::GyAbility(g, _) => {
                let c = self.pl[p as usize].gy[g];
                new("ability", Some(c), 0, 0, "in the graveyard".into())
            }
            Action::HandAbility(h, k) => {
                let c = self.pl[p as usize].hand[h];
                let a = &self.def(c).r.act[k as usize];
                let how = if matches!(a.fx.first(), Some(Fx::Suspend { .. })) { "suspend, from hand" } else if matches!(a.fx.first(), Some(Fx::Plot)) { "plot, from hand" } else if matches!(a.fx.first(), Some(Fx::PutSelf)) { "onto the battlefield, from hand" } else { "discard, from hand" };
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
            Action::Swift => new("ability", Some(self.deck(p).commander), 0, 0, "at once, with haste".into()),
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
            Action::At(f, x, t) => {
                let c = self.choice(p, Action::Cast(f, x));
                let on = if t & PLAYER != 0 { let q = (t & !PLAYER) as u8; if q == p { "at yourself".into() } else { format!("at {}", self.name(q)) } } else { format!("on {}", self.which(t)) };
                Choice { to: if t & PLAYER != 0 { c.to } else { t }, how: if c.how.is_empty() { on } else { format!("{}, {on}", c.how.trim_end_matches('.')) }, ..c }
            }
            Action::Hasten(k, id) => Choice { to: id, ..new("ability", Some(self.pl[p as usize].suspended[k].0), 0, 0, format!("sacrificing {} for a time counter", self.which(id))) },
            Action::Pass => new("pass", None, 0, 0, String::new()),
        }
    }
    /// Can it go for player q? (That it may at all is `can_attack`.)
    pub fn heads_for(&self, m: &Perm, q: u8) -> bool {
        self.may_attack(m, q) && (!self.is_human(self.active) || self.gets_at(m, q))
    }
    fn gets_at(&self, m: &Perm, q: u8) -> bool {
        (!m.sick || m.kw & HASTE != 0 || self.rushes(m, Some(q))) && !((self.any.shigeki || self.any.arms) && self.idx(m.id).is_some_and(|i| self.kept_off(i, q)))
    }
    /// What it can attack, as in `Move::Attack`.
    pub(crate) fn attack_targets(&self, m: &Perm) -> Vec<u32> {
        let by = m.goaded | m.urged;
        let opps: Vec<u8> = self.opps(self.active).into_iter().filter(|&q| self.heads_for(m, q)).collect();
        let whole = |q: u8| m.kw & NOT_ITS_OWNER == 0 || q != m.owner;
        // goaded: a player other than who goaded it (none of their planeswalkers), if it can without paying; else whatever it may attack
        let kind = by != 0 && opps.iter().any(|&q| by >> q & 1 == 0 && whole(q) && self.attack_tax(q) == 0);
        let mut out = vec![];
        for &q in &opps {
            if kind && by >> q & 1 == 1 { continue }
            if whole(q) { out.push(q as u32) }
            if !kind { out.extend(self.bf.iter().filter(|w| self.guard_of(w) == q && w.types & PLANESWALKER != 0 && w.court.shun != self.turn && !self.sheathed(w)).map(|w| WALKER + w.id)) }
        }
        out
    }
    pub fn human_attacks(&mut self) -> Vec<(u32, u8)> {
        let p = self.active;
        if let Some(h) = &mut self.human { h.walkers.clear() }
        if self.over || self.skips(p) { return self.forced(vec![]) }
        let mine: Vec<(u32, Vec<u32>)> = self.bf.iter().filter(|m| self.can_attack(m)).map(|m| (m.id, self.attack_targets(m))).filter(|x| !x.1.is_empty()).collect();
        let can: Vec<u32> = mine.iter().map(|x| x.0).collect();
        let opps = self.opps(p);
        if can.is_empty() || opps.is_empty() { return vec![] }
        let m = self.decide(|g| {
            let mut x = g.probe();
            x.depth = 0;
            let a = x.choose_attacks();
            let a = g.settled(a);
            // which of them the pilot sends at a planeswalker
            let mut x = g.probe();
            for &(id, q) in &a { if let Some(i) = x.idx(id) { x.bf[i].attacking = Some(q) } }
            x.aim_at_walkers();
            let to = |id: u32, q: u8| x.idx(id).map(|i| x.bf[i].at).filter(|&w| w != 0).map_or(q as u32, |w| WALKER + w);
            let hint = a.iter().map(|&(id, q)| (id, to(id, q))).map(|(id, t)| { let l = &mine.iter().find(|x| x.0 == id).unwrap().1; (id, if l.contains(&t) { t } else { l[0] }) }).collect();
            let walkers: Vec<(u32, u8)> = g.bf.iter().filter(|m| m.types & PLANESWALKER != 0 && opps.contains(&g.guard_of(m))).map(|m| (m.id, g.guard_of(m))).collect();
            let all = opps.len() + walkers.len();
            let one = g.one_fighter();
            // (what attacks whatever is chosen, by `settled`: a creature that attacks only alone can take the place of the others that have to)
            let mut must: Vec<u32> = if one { vec![] } else { g.settled(vec![]).into_iter().map(|x| x.0).filter(|id| can.contains(id) && a.iter().any(|x| x.0 == *id)).collect() };
            for &(id, ref to) in &mine {
                if must.is_empty() { break }
                for q in to.iter().filter(|&&t| t < WALKER) { let b = g.settled(vec![(id, *q as u8)]); must.retain(|m| b.iter().any(|x| x.0 == *m)) }
            }
            Ask::Attack {
                only: mine.iter().filter(|x| x.1.len() < all).cloned().collect(),
                must,
                most: if one { 1 } else { can.len() },
                alone: can.iter().copied().filter(|&id| g.idx(id).is_some_and(|i| g.bf[i].kw & ALONE != 0)).collect(),
                tax: opps.iter().map(|&q| (q, g.attack_tax(q))).filter(|x| x.1 > 0).map(|(q, n)| (q, n, (1..=can.len() as i32).take_while(|k| g.can_pay(p, &Cost { g: (k * n).min(200) as u8, ..Cost::default() }, None, 0)).count())).collect(),
                can: can.clone(), opps: opps.clone(), walkers, hint,
            }
        });
        let mut out: Vec<(u32, u8)> = vec![];
        match m {
            Some(Move::Attack(v)) => for (id, t) in v {
                let Some((_, ok)) = mine.iter().find(|x| x.0 == id && !out.iter().any(|o| o.0 == id)) else { continue };
                let name = self.def(self.bf[self.idx(id).unwrap()].card).name.as_str();
                if !ok.contains(&t) { say!(self, "  {name} can't attack there"); continue }
                if t < WALKER { out.push((id, t as u8)); continue }
                let Some(w) = self.idx(t - WALKER) else { continue };
                out.push((id, self.guard_of(&self.bf[w])));
                if let Some(h) = &mut self.human { h.walkers.push((id, t - WALKER)) }
            },
            Some(Move::Pass(u)) => { let t = self.turn; if let Some(h) = &mut self.human { h.skip = Some((u, t)) } }
            _ => return vec![],
        }
        if self.over { return vec![] }
        self.forced(out)
    }
    /// The person's attack by the rules (`settled`), and what these change.
    fn forced(&mut self, a: Vec<(u32, u8)>) -> Vec<(u32, u8)> {
        if self.over { return vec![] }
        let b = self.settled(a.clone());
        for &(id, q) in &b {
            let name = self.idx(id).map_or("?", |i| self.def(self.bf[i].card).name.as_str());
            match a.iter().find(|x| x.0 == id) { None => say!(self, "  {name} has to attack"), Some(x) if x.1 != q => say!(self, "  {name} has to attack somebody else"), _ => {} }
        }
        for &(id, _) in &a { if !b.iter().any(|x| x.0 == id) { say!(self, "  {} can't attack with the others", self.idx(id).map_or("?", |i| self.def(self.bf[i].card).name.as_str())) } }
        b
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
/// Stands for what "it" is in `fx_words`.
const IT: &str = "\u{1}";
/// The bulleted lines of a card's text.
/// The chosen modes (bits of x) of a spree or escalate card in its own words.
pub fn mode_words(d: &Card, x: i32) -> String {
    let n = d.r.spree.len();
    let own = bullets(&d.text);
    // "+ {1}{W} — Destroy ...": a mode's own line of the card
    let l: Vec<&str> = d.text.lines().filter_map(|l| l.trim_start().strip_prefix("+ ")).collect();
    (0..n).filter(|k| x >> k & 1 == 1).map(|k| {
        let words = if d.r.escalate_tap { own.get(k).map(|s| s.trim_end_matches('.')) } else { l.get(k).filter(|_| l.len() == n).map(|s| s.split_once("— ").map_or(*s, |t| t.1)) };
        words.map_or(format!("mode {}", k + 1), String::from)
    }).collect::<Vec<_>>().join(" + ")
}
fn bullets(text: &str) -> Vec<String> {
    text.lines().filter_map(|l| l.trim().strip_prefix('•')).map(|l| l.trim().to_string()).collect()
}
/// What an effect is about: "each creature", "target artifact".
fn sel_words(s: &Sel) -> String {
    match s {
        Sel::Each(f) => format!("each {}", filter_words(f)),
        Sel::Target(f) | Sel::Defending(f) => format!("target {}", filter_words(f)),
        Sel::Src => "it".into(),
        Sel::It => IT.into(),
        _ => String::new(),
    }
}
/// The types, colours and mana value of a filter.
fn filter_words(f: &Filter) -> String {
    f.0.iter().map(|f| {
        let mut w: Vec<String> = (0..5).filter(|k| f.colors >> k & 1 == 1).map(|k| COLOUR_NAMES[k].to_lowercase()).collect();
        if f.not_types & LAND != 0 { w.push("nonland".into()) }
        // --- sephiroth
        if f.kw & MODIFIED != 0 { w.push("modified".into()) }
        if f.types & crate::db::BATTLE == crate::db::BATTLE { w.push("battle".into()); return w.join(" ") }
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
        How::Top => "Put which # on top of its owner's library?",
        How::Tuck => "Shuffle which # into its owner's library?",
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
/// The verb in the card's text.
fn how_verb(h: How) -> &'static str {
    match h {
        How::Destroy => "destroy",
        How::Exile | How::ExileUntil => "exile",
        How::Bounce => "return",
        How::Sacrifice => "sacrifice",
        How::Top | How::TopOrBottom | How::Bottom | How::Third => "put",
        How::Warp | How::Tuck => "shuffle",
    }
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
        How::Top => "Put on top of the library",
        How::Tuck => "Shuffle into the library",
    }
}
