//! Combos: lines of play that a search one step ahead never finds, or that repeat without end. They are data ("combos" in data/cards/*.json):
//! what has to be where, what starting costs, and what comes of it. Any deck that has all the pieces has the combo. Opponents may break it with an
//! instant in response. A child module of game.rs.
use super::*;
use crate::say;
use serde::Deserialize;

/// "Card / Another card @ zone, zone": one of these cards in one of these zones. Zones: battlefield (default), ready (untapped, able to use {T}
/// abilities), untapped, fresh (entered this turn), hand, graveyard, command, top (of the library), library, owned (on the battlefield, whoever controls it). "2x Card / ...": two different ones.
#[derive(Clone, Debug, Deserialize)]
#[serde(try_from = "String")]
pub struct Need {
    pub names: Vec<String>,
    pub cards: Vec<CardId>,
    pub zones: Vec<Spot_>,
    /// so many different cards of these
    pub count: usize,
}
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Spot_ { Field, Ready, Untapped, Fresh, Hand, Grave, Command, Top, Library, Owned }
impl TryFrom<String> for Need {
    type Error = String;
    fn try_from(s: String) -> Result<Need, String> {
        let (n, z) = s.split_once(" @ ").unwrap_or((&s, "battlefield"));
        let zones = z.split(',').map(|z| Ok(match z.trim() {
            "battlefield" => Spot_::Field, "ready" => Spot_::Ready, "untapped" => Spot_::Untapped, "fresh" => Spot_::Fresh, "hand" => Spot_::Hand, "graveyard" => Spot_::Grave,
            "command" => Spot_::Command, "top" => Spot_::Top, "library" => Spot_::Library, "owned" => Spot_::Owned, z => return Err(format!("no zone '{z}'")),
        })).collect::<Result<_, String>>()?;
        let (n, count) = n.strip_prefix("2x ").map_or((n, 1), |r| (r, 2));
        Ok(Need { count, names: n.split(" / ").map(|x| x.trim().to_string()).collect(), cards: vec![], zones })
    }
}
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Combo {
    pub name: String,
    pub need: Vec<Need>,
    #[serde(default)]
    pub cost: Cost,
    #[serde(rename = "if", default)]
    pub cond: Option<Cond>,
    /// can be started whenever the player may use instants; else in a main phase
    #[serde(default)]
    pub instant: bool,
    /// not offered as a play: an effect starts it ({"do": "combo", "name": ...}), for combos that begin with a trigger
    #[serde(default)]
    pub triggered: bool,
    /// the spell that starts it, which can be countered (and then the combo fails)
    #[serde(default)]
    pub spell: Option<String>,
    #[serde(rename = "do")]
    pub fx: Vec<Fx>,
    /// the laws in force (`Rules::laws`) under which it doesn't work, besides those against `spell`
    #[serde(default)]
    pub stopped_by: Laws,
    /// what having all the pieces is worth to the pilot, who looks for them
    #[serde(default = "eight")]
    pub worth: f32,
    /// where this is not the real sequence of plays
    #[serde(default)]
    pub note: String,
}
fn eight() -> f32 { 8.0 }

impl Game {
    /// Where a needed card is: how close (1: there), and its permanent.
    pub(super) fn piece(&self, p: u8, n: &Need) -> (f32, Option<u32>) {
        let there: Vec<&Perm> = self.bf.iter().filter(|m| n.cards.contains(&m.card)).collect();
        self.piece_among(p, n, &there, false)
    }
    /// p's permanents that are pieces of p's combos.
    pub(super) fn pieces_of(&self, p: u8) -> Vec<&Perm> {
        let d = self.deck(p);
        self.bf.iter().filter(|m| (m.ctrl == p || m.owner == p) && !m.blank && d.pieces.get(m.card as usize).is_some_and(|x| *x)).collect()
    }
    pub(super) fn piece_among(&self, p: u8, n: &Need, there: &[&Perm], seen: bool) -> (f32, Option<u32>) {
        if n.count > 1 {
            let mut v: Vec<(f32, Option<u32>)> = n.cards.iter().map(|&k| self.piece_card(p, &[k], &n.zones, there, seen)).collect();
            v.sort_by(|a, b| b.0.total_cmp(&a.0));
            return (v.iter().take(n.count).map(|x| x.0).sum::<f32>() / n.count as f32, v[0].1);
        }
        self.piece_card(p, &n.cards, &n.zones, there, seen)
    }
    /// `seen`: only what everybody can see, not p's hand and library.
    fn piece_card(&self, p: u8, cards: &[CardId], zones: &[Spot_], there: &[&Perm], seen: bool) -> (f32, Option<u32>) {
        let mut best = (0.0f32, None);
        fn see(b: &mut (f32, Option<u32>), v: f32, id: Option<u32>) { if v > b.0 { *b = (v, id) } }
        let has = |z: Spot_| zones.contains(&z);
        let field = has(Spot_::Field) || has(Spot_::Ready) || has(Spot_::Untapped);
        for m in there.iter().filter(|m| m.ctrl == p && !m.blank && cards.contains(&m.card)) {
            let ready = !m.tapped && (m.types & CREATURE == 0 || !m.sick || m.kw & HASTE != 0);
            see(&mut best, if has(Spot_::Field) || has(Spot_::Untapped) && !m.tapped || has(Spot_::Ready) && ready || has(Spot_::Fresh) && m.born == self.turn { 1.0 } else if field { 0.9 } else { 0.3 }, Some(m.id));
        }
        let field = field || has(Spot_::Owned) || has(Spot_::Fresh);
        if has(Spot_::Owned) { if let Some(m) = there.iter().find(|m| m.owner == p && !m.blank && cards.contains(&m.card)) { see(&mut best, 1.0, Some(m.id)) } }
        let q = &self.pl[p as usize];
        if !seen && q.hand.iter().any(|c| cards.contains(c)) { see(&mut best, if has(Spot_::Hand) { 1.0 } else if field { 0.75 } else { 0.3 }, None) }
        if self.at_home(p).any(|x| cards.contains(&x.1)) { see(&mut best, if has(Spot_::Command) { 1.0 } else if field { 0.75 } else { 0.3 }, None) }
        if (has(Spot_::Grave) || best.0 == 0.0) && q.gy.iter().any(|c| cards.contains(c)) { see(&mut best, if has(Spot_::Grave) { 1.0 } else { 0.15 + 0.3 * self.deck(p).recursion }, None) }
        if !seen && has(Spot_::Top) && self.top_known(p) && q.library.last().is_some_and(|c| cards.contains(c)) { see(&mut best, 1.0, None) }
        if !seen && has(Spot_::Library) && best.0 < 1.0 && q.library.iter().any(|c| cards.contains(c)) { see(&mut best, 1.0, None) }
        best
    }
    /// How much nearer to a combo this card would bring the player, in hand.
    pub fn combo_gain(&self, p: u8, card: CardId) -> f32 {
        let c: Vec<usize> = self.deck(p).combos.iter().copied().filter(|&k| self.db.combos[k].need.iter().any(|n| n.cards.contains(&card))).collect();
        if self.deck(p).looper { return self.loop_gain(p, card) }
        if c.is_empty() { return 0.0 }
        let value = |extra: bool| c.iter().map(|&k| {
            let c = &self.db.combos[k];
            let have: f32 = c.need.iter().map(|n| { let v = self.piece(p, n).0; if extra && n.cards.contains(&card) { if n.count > 1 { v.max(0.75).min(v + 0.75 / n.count as f32) } else { v.max(0.75) } } else { v } }).sum::<f32>() / c.need.len() as f32;
            c.worth * have * have * have
        }).fold(0.0, f32::max);
        value(true) - value(false)
    }
    /// The chance that a combo comes together in what is left of the game: of each piece that isn't there, the cards of the library that would do
    /// (a player knows its deck list) against those still to be drawn. `with`: with this card in hand.
    fn chance(&self, p: u8, k: usize, with: Option<CardId>) -> f32 {
        let q = &self.pl[p as usize];
        let rounds = (9.5 - self.turn as f32 / self.pl.len() as f32).max(1.5);
        let share = 1.7 * rounds / q.library.len().max(1) as f32;
        self.db.combos[k].need.iter().map(|n| {
            let has = |z: Spot_| n.zones.contains(&z);
            if has(Spot_::Library) { return 1.0 }
            let top = has(Spot_::Top);
            let held = n.cards.iter().filter(|&&c| {
                if top { return self.top_known(p) && q.library.last() == Some(&c) }
                with == Some(c) || q.hand.contains(&c) || self.at_home(p).into_iter().any(|x| x.1 == c) || has(Spot_::Grave) && q.gy.contains(&c)
                    || self.bf.iter().any(|m| m.card == c && !m.blank && (m.ctrl == p || has(Spot_::Owned) && m.owner == p))
            }).count();
            if held >= n.count { return 1.0 }
            let left = q.library.iter().filter(|c| n.cards.contains(c)).count() as f32 - with.is_some_and(|c| n.cards.contains(&c) && q.library.contains(&c)) as u8 as f32;
            let m = left * share;
            let none = (-m).exp();
            if n.count - held == 1 { 1.0 - none } else { 1.0 - none * (1.0 + m) }
        }).product()
    }
    /// How much likelier this card in hand makes a combo, times what it is worth (1: a certain win for a combo worth 9): most for a piece that few other
    /// cards can stand in for.
    pub(crate) fn rare_gain(&self, p: u8, card: CardId) -> f32 {
        self.deck(p).combos.iter().copied().filter(|&k| self.db.combos[k].need.iter().any(|n| n.cards.contains(&card)))
            .map(|k| self.db.combos[k].worth / 9.0 * (self.chance(p, k, Some(card)) - self.chance(p, k, None))).fold(0.0, f32::max)
    }
    /// What losing this card from hand would cost, as a piece.
    pub(crate) fn combo_keep(&self, p: u8, card: CardId) -> f32 {
        let has = |n: &Need| n.cards.contains(&card);
        let hand = &self.pl[p as usize].hand;
        self.deck(p).combos.iter().map(|&k| &self.db.combos[k]).filter(|c| c.need.iter().any(has)).map(|c| {
            let l = c.need.len() as f32;
            let (mut with, mut without) = (0.0, 0.0);
            for n in &c.need {
                let v = self.piece(p, n).0;
                with += v;
                without += if has(n) && v <= 0.75 && hand.iter().filter(|x| n.cards.contains(x)).count() <= n.count { v - 0.75 / n.count as f32 } else { v }.max(0.0);
            }
            2.0 * c.worth * ((with / l).powi(3) - (without / l).powi(3))
        }).fold(0.0, f32::max)
    }
    /// What losing this permanent would cost, as a piece on the battlefield: the combo waits until it, or another, is back.
    /// (`seen`: as another player sees it.)
    pub(crate) fn combo_stake(&self, p: u8, i: usize, seen: bool) -> f32 {
        let m = &self.bf[i];
        if m.blank { return 0.0 }
        let left = if self.is_commander(m) { 0.75 } else { 0.15 };
        if !self.deck(p).pieces.get(m.card as usize).is_some_and(|x| *x) { return 0.0 }
        let there = self.pieces_of(p);
        3.0 * self.deck(p).combos.iter().map(|&k| &self.db.combos[k]).filter(|c| c.need.iter().any(|n| n.cards.contains(&m.card))).map(|c| {
            let l = c.need.len() as f32;
            let (mut with, mut without) = (0.0, 0.0);
            for n in &c.need {
                let (v, id) = self.piece_among(p, n, &there, seen);
                with += v;
                without += if id == Some(m.id) { v.min(left) } else { v };
            }
            c.worth * ((with / l).powi(3) - (without / l).powi(3))
        }).fold(0.0, f32::max)
    }
    pub fn combo_ready(&self, p: u8, k: usize) -> bool {
        let c = &self.db.combos[k];
        if !c.need.iter().all(|n| self.piece(p, n).0 >= 1.0) { return false }
        if self.law != 0 && self.law_stops(p, c) { return false }
        let v = self.combo_source(p, k);
        c.cond.as_ref().map_or(true, |f| self.cond(f, &self.ctx(p, v))) && self.can_pay(p, &c.cost, None, 0)
    }
    /// The first piece on the battlefield (else its card) stands for the combo.
    fn combo_source(&self, p: u8, k: usize) -> View {
        let c = &self.db.combos[k];
        c.need.iter().find_map(|n| self.piece(p, n).1).and_then(|id| self.idx(id)).map_or_else(|| self.card_view(c.need[0].cards[0], p), |i| self.view(i))
    }
    /// Pays and does it, unless an opponent has the answer.
    pub fn start_combo(&mut self, p: u8, k: usize) {
        let c = &self.db.combos[k];
        say!(self, "  combo: {}", c.name);
        let v = self.combo_source(p, k);
        self.pay(p, &c.cost, None, 0);
        if let Some(s) = &c.spell {
            let id = self.db.index[s];
            self.in_combo = true;
            let countered = self.countered(p, id, 0);
            self.in_combo = false;
            if countered {
                if let Some(h) = self.pl[p as usize].hand.iter().position(|&x| x == id) { self.pl[p as usize].hand.remove(h); if !self.caught(id, p) { self.to_gy(p, id) } }
                return
            }
        }
        let ids: Vec<u32> = c.need.iter().filter_map(|n| self.piece(p, n).1).collect();
        if !matches!(c.fx.first(), Some(Fx::CastChain { .. })) && self.breaks(p, &ids, &|_, _| true) { say!(self, "    the combo is broken"); return }
        let mut x = self.ctx(p, v);
        self.in_combo = matches!(c.fx.first(), Some(Fx::CastChain { .. }));
        self.run(&c.fx, &mut x);
        self.in_combo = false;
        self.settle();
    }
    /// An opponent answers with an instant on one of these permanents.
    pub(super) fn breaks(&mut self, p: u8, ids: &[u32], wants: &dyn Fn(&Game, u8) -> bool) -> bool {
        if self.depth > 0 { return false }
        let was = std::mem::replace(&mut self.breaking, true);
        let broken = self.broken_by(p, ids, wants);
        self.breaking = was;
        broken
    }
    fn broken_by(&mut self, p: u8, ids: &[u32], wants: &dyn Fn(&Game, u8) -> bool) -> bool {
        for q in self.opps(p) {
            if self.is_human(q) { if self.human_breaks(q, p, ids, wants) { return true } continue }
            for h in 0..self.pl[q as usize].hand.len() {
                // (an answer that was countered has left the hand)
                if h >= self.pl[q as usize].hand.len() { break }
                let a = Action::Cast(From::Hand(h), 0);
                // (shorter after an answer that didn't work)
                // an answer that failed has left the hand
                let Some(&card) = self.pl[q as usize].hand.get(h) else { break };
                let d = self.def(card);
                if d.types & INSTANT == 0 || !self.legal(q, a) { continue }
                if !wants(self, q) { break }
                for &id in ids {
                    let Some(i) = self.idx(id) else { continue };
                    if !self.targetable(i, q) { continue }
                    let mut g = self.probe();
                    g.aim = Some(id);
                    g.act(q, a);
                    if g.idx(id).map_or(false, |i| g.bf[i].ctrl == p && !g.bf[i].blank) { continue }
                    say!(self, " {} in response:", self.name(q));
                    self.aim = Some(id);
                    let tapped = self.bf[i].tapped;
                    self.act(q, a);
                    self.aim = None;
                    // it may have been countered, or the piece protected (regeneration taps it)
                    if self.idx(id).map_or(true, |i| self.bf[i].ctrl != p || self.bf[i].blank || self.bf[i].tapped && !tapped) { return true }
                    break;
                }
            }
        }
        false
    }
    /// How near a player is to a combo, for the pilot: the last pieces count most.
    pub fn combo_value(&self, p: u8) -> f32 {
        let there = self.pieces_of(p);
        let mut best = 0.0f32;
        'combos: for &k in &self.deck(p).combos {
            let c = &self.db.combos[k];
            let l = c.need.len() as f32;
            let mut sum = 0.0f32;
            for (n, need) in c.need.iter().enumerate() {
                sum += self.piece_among(p, need, &there, false).0;
                // not worth more than the best so far, even if all the rest is there
                let most = (sum + l - 1.0 - n as f32) / l;
                if c.worth * most * most * most < best - 0.001 { continue 'combos }
            }
            let have = sum / l;
            best = best.max(c.worth * have * have * have);
        }
        best
    }
}
