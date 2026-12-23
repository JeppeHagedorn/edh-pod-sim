//! A person in one seat, for the web page. The game is replayed from its seed with the list of moves made so far; at the
//! first decision without a move it stops and says what can be chosen. Main phases, attacks and blocks are the person's;
//! instants on other players' turns, combat tricks, targets and other choices are the pilot's.
use crate::db::*;
use crate::game::*;
use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, Deserialize)]
pub enum Move {
    /// index into the choices of a main phase
    #[serde(rename = "act")]
    Act(usize),
    /// (creature, player)
    #[serde(rename = "attack")]
    Attack(Vec<(u32, u8)>),
    /// (blocker, attacker)
    #[serde(rename = "block")]
    Block(Vec<(u32, u32)>),
}
#[derive(Clone, Debug, Serialize)]
pub struct Choice {
    /// pass, land, cast, ability, equip, cycle
    pub kind: &'static str,
    pub card: Option<CardId>,
    /// the permanent it belongs to, or the one it goes on
    pub on: u32,
    pub cost: i32,
    /// "X = 3", "kicked", ...
    pub how: String,
}
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "ask", rename_all = "lowercase")]
pub enum Ask {
    Main { second: bool, choices: Vec<Choice>, hint: usize },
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
        self.depth == 0 && self.human.as_ref().map_or(false, |h| h.seat == p)
    }
    fn next_move(&mut self) -> Option<Move> {
        let h = self.human.as_mut().unwrap();
        h.next += 1;
        h.moves.get(h.next - 1).cloned()
    }
    /// Stops the game here: everything returns once it is over, and nothing more is logged.
    pub fn halt(&mut self, ask: Ask) {
        let s = self.snap();
        let (log, snaps) = (self.log.take().unwrap_or_default(), self.snaps.take().unwrap_or_default());
        let h = self.human.as_mut().unwrap();
        (h.ask, h.log, h.snaps) = (Some(ask), log, snaps);
        h.snaps.push(s);
        self.over = true;
    }
    pub fn human_main(&mut self, p: u8) {
        loop {
            if self.over || !self.pl[p as usize].alive { return }
            let mut acts = vec![Action::Pass];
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
            acts.extend(self.actions(p, false).into_iter().filter(|&a| a != Action::Swift));
            match self.next_move() {
                Some(Move::Act(k)) => match acts.get(k) {
                    None | Some(Action::Pass) => return,
                    Some(&a) => self.act(p, a),
                },
                Some(_) => return,
                None => {
                    let best = match self.pick_land(p) {
                        Some(f) => Action::Land(f),
                        None => {
                            let rest: Vec<Action> = acts.iter().copied().filter(|a| !matches!(a, Action::Pass | Action::Land(_)) && !self.waits(p, *a)).collect();
                            self.ranked(p, rest).first().filter(|r| r.0 > 0.05).map_or(Action::Pass, |r| r.1)
                        }
                    };
                    let same = |a: &Action| *a == best || matches!((a, best), (Action::Land(f), Action::Land(g)) if self.from_card(p, *f) == self.from_card(p, g));
                    let ask = Ask::Main { second: self.phase == Phase::Main2, hint: acts.iter().position(same).unwrap_or(0), choices: acts.iter().map(|&a| self.choice(p, a)).collect() };
                    return self.halt(ask);
                }
            }
        }
    }
    fn choice(&self, p: u8, a: Action) -> Choice {
        let new = |kind, card, on, cost, how| Choice { kind, card, on, cost, how };
        match a {
            Action::Land(f) => new("land", self.from_card(p, f), 0, 0, String::new()),
            Action::Cast(f, x) if x >= OMEN => {
                let c = self.from_card(p, f).and_then(|c| self.def(c).omen).unwrap();
                new("cast", Some(c), 0, self.spell_cost(p, c, f, x - OMEN).mv(), format!("X = {}", x - OMEN))
            }
            Action::Cast(f, x) => {
                let c = self.from_card(p, f).unwrap();
                let d = self.def(c);
                let mut how = if d.cost.x > 0 || d.r.life_x { format!("X = {x}") }
                    else if d.r.kicker.is_some() || d.r.alt.is_some() { ["", "with the extra cost"][(x != 0) as usize].into() }
                    else if let Some(k) = &d.r.other { if x == 1 { k.name.clone() } else { String::new() } }
                    else if !d.r.spree.is_empty() { format!("modes {}", (0..d.r.spree.len()).filter(|k| x >> k & 1 == 1).map(|k| (k + 1).to_string()).collect::<Vec<_>>().join(" + ")) }
                    else if d.r.sac_cost.is_some() { format!("sacrificing {}", self.idx(x as u32).map_or("?", |i| &self.def(self.bf[i].card).name)) }
                    else if d.r.modes > 1 { format!("mode {x}") }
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
                if d.r.act.len() > 1 || d.r.top_acts { how.push(format!("ability {}", k + 1)) }
                if ab.cost.x > 0 || ab.cost.ex || ab.charge_x { how.push(format!("X = {x}")) }
                if ab.sac_f.is_some() && x > 0 { how.push(format!("{} {}", if ab.sac_bounce { "returning" } else { "sacrificing" }, self.def(self.bf[self.idx(x as u32).unwrap()].card).name)) }
                if ab.station { how.push(format!("tapping {}", self.def(self.bf[self.idx(x as u32).unwrap()].card).name)) }
                new("ability", Some(self.bf[i].card), id, self.act_cost(p, ab, self.view(i), if ab.cost.x > 0 { x } else { 0 }).mv(), how.join(", "))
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
                new("equip", Some(self.bf[i].card), 0, self.def(self.bf[i].card).r.equip.as_ref().map_or(0, |q| q.cost.mv()), "unattach".into())
            }
            Action::Equip(e, t) => {
                let (i, j) = (self.idx(e).unwrap(), self.idx(t).unwrap());
                new("equip", Some(self.bf[i].card), t, self.def(self.bf[i].card).r.equip.as_ref().map_or(0, |q| q.cost.mv()), format!("to {}", self.def(self.bf[j].card).name))
            }
            Action::Cycle(h) => new("cycle", Some(self.pl[p as usize].hand[h]), 0, 0, String::new()),
            Action::Combo(k) => new("ability", Some(self.db.combos[k].need[0].cards[0]), 0, self.db.combos[k].cost.mv(), format!("combo: {}", self.db.combos[k].name)),
            Action::Swift => new("ability", Some(self.deck(p).commander), 0, 0, String::new()),
            Action::Loop => new("ability", Some(self.deck(p).commander), 0, 0, "the endless loop".into()),
            Action::HandAbilityX(h, k, x) => {
                let c = self.pl[p as usize].hand[h];
                let a = &self.def(c).r.act[k as usize];
                new("ability", Some(c), 0, self.act_cost(p, a, self.card_view(c, p), x).mv(), format!("X = {x}, from hand"))
            }
            _ => new("pass", None, 0, 0, String::new()),
        }
    }
    pub fn human_attacks(&mut self) -> Vec<(u32, u8)> {
        let can: Vec<u32> = self.bf.iter().filter(|m| self.can_attack(m)).map(|m| m.id).collect();
        let opps = self.opps(self.active);
        if can.is_empty() || opps.is_empty() { return vec![] }
        match self.next_move() {
            Some(Move::Attack(v)) => {
                let mut out: Vec<(u32, u8)> = vec![];
                for (id, q) in v { if can.contains(&id) && opps.contains(&q) && !out.iter().any(|o| o.0 == id) { out.push((id, q)) } }
                out
            }
            Some(_) => vec![],
            None => {
                let mut g = self.probe();
                g.depth = 0;
                let hint = g.choose_attacks();
                self.halt(Ask::Attack { can, opps, hint });
                vec![]
            }
        }
    }
    pub fn human_blocks(&mut self, q: u8, blocks: &mut [(u32, u8, Vec<u32>)]) {
        let can = |g: &Game, a: u32| -> Vec<u32> {
            let Some(a) = g.idx(a).map(|i| &g.bf[i]) else { return vec![] };
            g.bf.iter().filter(|b| b.ctrl == q && g.may_block(b, a)).map(|b| b.id).collect()
        };
        if self.one_fighter() && blocks.iter().any(|b| !b.2.is_empty()) { return }
        let attackers: Vec<(u32, Vec<u32>)> = blocks.iter().filter(|b| b.1 == q).map(|b| (b.0, can(self, b.0))).collect();
        if attackers.iter().all(|a| a.1.is_empty()) { return }
        match self.next_move() {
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
            Some(_) => {}
            None => {
                let mut b = blocks.to_vec();
                self.choose_blocks(q, &mut b);
                let hint = b.iter().filter(|b| b.1 == q).flat_map(|b| b.2.iter().map(|&x| (x, b.0))).collect();
                self.halt(Ask::Block { attackers, hint });
            }
        }
    }
}
