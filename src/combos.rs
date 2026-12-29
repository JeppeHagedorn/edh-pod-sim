//! Combos: lines of play that a search one step ahead never finds, or that repeat without end. They are data ("combos" in data/cards/*.json):
//! what has to be where, what starting costs, and what comes of it. Any deck that has all the pieces has the combo. Opponents may break it with an
//! instant in response. A child module of game.rs.
use super::*;
use crate::say;
use serde::Deserialize;

/// "Card / Another card @ zone, zone": one of these cards in one of these zones. Zones: battlefield (default), ready (untapped, able to use {T}
/// abilities), able (its activated abilities can be used, whether it is tapped or not: not detained), untapped, fresh (entered this turn), hand, graveyard, command, top (of the library), library, owned (on the battlefield, whoever controls it), held (exiled with a permanent of the player's: Isochron Scepter). "2x Card / ...": two different ones.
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
pub enum Spot_ { Field, Ready, Able, Untapped, Fresh, Hand, Grave, Command, Top, Library, Owned, Held }
impl TryFrom<String> for Need {
    type Error = String;
    fn try_from(s: String) -> Result<Need, String> {
        let (n, z) = s.split_once(" @ ").unwrap_or((&s, "battlefield"));
        let zones = z.split(',').map(|z| Ok(match z.trim() {
            "battlefield" => Spot_::Field, "ready" => Spot_::Ready, "able" => Spot_::Able, "untapped" => Spot_::Untapped, "fresh" => Spot_::Fresh, "hand" => Spot_::Hand, "graveyard" => Spot_::Grave,
            "command" => Spot_::Command, "top" => Spot_::Top, "library" => Spot_::Library, "held" => Spot_::Held, "owned" => Spot_::Owned, z => return Err(format!("no zone '{z}'")),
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
    /// cards in hand that are cast for real as it starts, one after the other: each can be countered (and then the combo fails). Those that are
    /// creatures are back in hand before `do`; what the last one's own trigger does is part of `do`. More than one a round, every round
    #[serde(default)]
    pub casts: Vec<String>,
    /// a round casts the first card of `need` from the graveyard and sacrifices it to the second (the other way round if it is on the battlefield).
    /// Both are done for real, triggers and all: `do` stays empty
    #[serde(default)]
    pub recast: bool,
    #[serde(rename = "do")]
    pub fx: Vec<Fx>,
    /// the laws in force (`Rules::laws`) under which it doesn't work, besides those against `recast` and several `casts`. "quiet": whatever keeps
    /// creatures that enter from triggering this player's abilities; "totem": no abilities of creatures; "stony": none of artifacts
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
/// How many plays ahead the last steps of a combo are looked for, and how many positions at most.
const STEPS: u8 = 3;
const LOOKS: u32 = 90;
/// Rounds of a combo with `casts` that are played for real, at most.
const ROUNDS: u32 = 4;
/// What is left of a combo's worth while something on the battlefield makes it impossible.
const STOPPED: f32 = 0.2;
/// An effect that looks for a card, or makes mana.
fn finds(f: &Fx) -> bool {
    matches!(f, Fx::Summon { .. } | Fx::SeekCast { .. } | Fx::Fetch { .. } | Fx::Seek { .. } | Fx::StackLibrary { .. } | Fx::Search { .. } | Fx::Tutor { .. } | Fx::AddMana { .. }) || matches!(f, Fx::Tempt { then } if then.iter().any(finds))
}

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
        // (one card or two nearly always, and this is asked for every card of a library)
        let is = |c: &CardId| match *cards { [a] => *c == a, [a, b] => *c == a || *c == b, _ => cards.contains(c) };
        let has = |z: Spot_| zones.contains(&z);
        let held = has(Spot_::Held);
        if held { if let Some(m) = self.bf.iter().find(|m| m.ctrl == p && !m.blank && m.hidden.as_ref().is_some_and(is)) { see(&mut best, 1.0, Some(m.id)) } }
        let field = has(Spot_::Field) || has(Spot_::Ready) || has(Spot_::Able) || has(Spot_::Untapped) || held;
        for m in there.iter().filter(|m| m.ctrl == p && !m.blank && is(&m.card)) {
            let able = m.detained.is_none();
            let ready = able && !m.tapped && (m.types & CREATURE == 0 || !m.sick || m.kw & HASTE != 0);
            see(&mut best, if has(Spot_::Field) || has(Spot_::Untapped) && !m.tapped || has(Spot_::Ready) && ready || has(Spot_::Able) && able || has(Spot_::Fresh) && m.born == self.turn { 1.0 } else if field { 0.9 } else { 0.3 }, Some(m.id));
        }
        let field = field || has(Spot_::Owned) || has(Spot_::Fresh);
        if has(Spot_::Owned) { if let Some(m) = there.iter().find(|m| m.owner == p && !m.blank && is(&m.card)) { see(&mut best, 1.0, Some(m.id)) } }
        let q = &self.pl[p as usize];
        if !seen && q.hand.iter().any(is) { see(&mut best, if has(Spot_::Hand) || has(Spot_::Command) && self.held_lead(p).is_some_and(|h| is(&q.hand[h])) { 1.0 } else if field { 0.75 } else { 0.3 }, None) }
        if self.at_home(p).any(|x| is(&x.1)) { see(&mut best, if has(Spot_::Command) { 1.0 } else if field { 0.75 } else { 0.3 }, None) }
        if (has(Spot_::Grave) || best.0 == 0.0) && q.gy.iter().any(is) { see(&mut best, if has(Spot_::Grave) { 1.0 } else { 0.15 + 0.3 * self.deck(p).recursion }, None) }
        if !seen && has(Spot_::Top) && self.top_known(p) && q.library.last().is_some_and(is) { see(&mut best, 1.0, None) }
        if !seen && has(Spot_::Library) && best.0 < 1.0 && q.library.iter().any(is) { see(&mut best, 1.0, None) }
        best
    }
    /// What a combo is worth to p now: little while something makes it impossible.
    fn worth_now(&self, p: u8, c: &Combo) -> f32 { if self.law_stops(p, c) { STOPPED * c.worth } else { c.worth } }
    /// The same for the choice of cards: p may hold what removes the obstacle. (Not for the score: it would see no gain in removing it.)
    fn worth_soon(&self, p: u8, c: &Combo) -> f32 { if self.law_stops(p, c) && !self.can_free(p, c) { STOPPED * c.worth } else { c.worth } }
    /// p holds a card for each permanent that stops this combo.
    fn can_free(&self, p: u8, c: &Combo) -> bool {
        let s = c.stopped_by.0 | if c.casts.len() > 1 || c.recast { ONE_SPELL } else { 0 } | if c.recast { CAGED } else { 0 };
        let all: Vec<usize> = (0..self.bf.len()).filter(|&i| {
            let (m, r) = (&self.bf[i], &self.def(self.bf[i].card).r);
            !m.blank && (r.laws.0 & s & (OPP_TAPPED - 1) != 0 || m.ctrl != p && r.laws.0 & s != 0 || s & QUIET != 0 && (r.quiet_entries || r.enter_mute && m.ctrl != p)
                || s & TOTEM != 0 && r.totem || s & STONY != 0 && r.null_rod)
        }).collect();
        !all.is_empty() && all.into_iter().all(|i| self.pl[p as usize].hand.iter().any(|&h| self.unmakes(p, h, i)))
    }
    /// Does this card remove the permanent at i, as it is cast or enters?
    fn unmakes(&self, p: u8, card: CardId, i: usize) -> bool {
        let r = &self.def(card).r;
        let hits = |f: &Fx| match f {
            Fx::Remove { to: Sel::Target(f), .. } => self.targetable(i, p) && (!f.wide() || self.unwanted(i, p)) && self.fits_at(f, i, p, 0),
            Fx::Remove { to: Sel::Each(f), .. } => self.fits_at(f, i, p, 0),
            Fx::Aim { f, fx, .. } => matches!(fx.first(), Some(Fx::Remove { .. })) && self.targetable(i, p) && self.fits_at(f, i, p, 0),
            _ => false,
        };
        r.spell.iter().chain(r.pick_one.iter().flatten()).any(hits) || r.trig.iter().any(|t| t.on == Ev::EnterSelf && t.fx.iter().any(hits))
    }
    /// How much nearer to a combo this card would bring the player, in hand.
    pub fn combo_gain(&self, p: u8, card: CardId) -> f32 {
        let c: Vec<usize> = self.deck(p).combos.iter().copied().filter(|&k| self.db.combos[k].need.iter().any(|n| n.cards.contains(&card))).collect();
        if self.deck(p).looper { return self.loop_gain(p, card) }
        if c.is_empty() { return 0.0 }
        let value = |extra: bool| c.iter().map(|&k| {
            let c = &self.db.combos[k];
            let have: f32 = c.need.iter().map(|n| { let v = self.piece(p, n).0; if extra && n.cards.contains(&card) { if n.count > 1 { v.max(0.75).min(v + 0.75 / n.count as f32) } else { v.max(0.75) } } else { v } }).sum::<f32>() / c.need.len() as f32;
            self.worth_soon(p, c) * have * have * have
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
            .map(|k| self.worth_soon(p, &self.db.combos[k]) / 9.0 * (self.chance(p, k, Some(card)) - self.chance(p, k, None))).fold(0.0, f32::max)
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
                // (wanted in the graveyard: that is where a discard takes it)
                if has(n) && n.zones.contains(&Spot_::Grave) && !n.zones.contains(&Spot_::Hand) { without += if n.count > 1 { (v + 0.7 / n.count as f32).min(1.0) } else { 1.0 }; continue }
                without += if has(n) && v <= 0.75 && hand.iter().filter(|x| n.cards.contains(x)).count() <= n.count { v - 0.75 / n.count as f32 } else { v }.max(0.0);
            }
            2.0 * self.worth_soon(p, c) * ((with / l).powi(3) - (without / l).powi(3))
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
            self.worth_now(p, c) * ((with / l).powi(3) - (without / l).powi(3))
        }).fold(0.0, f32::max)
    }
    pub fn combo_ready(&self, p: u8, k: usize) -> bool {
        let c = &self.db.combos[k];
        if !c.need.iter().all(|n| self.piece(p, n).0 >= 1.0) { return false }
        if self.law_stops(p, c) || !self.can_cast_pieces(p, c) { return false }
        let v = self.combo_source(p, k);
        c.cond.as_ref().map_or(true, |f| self.cond(f, &self.ctx(p, v))) && if c.recast { self.can_recast(p, c) } else { self.can_pay(p, &c.cost, None, 0) }
    }
    /// The card that is cast again each round can be cast now, or could be once it is in the graveyard, whatever makes it cost more.
    fn can_recast(&self, p: u8, c: &Combo) -> bool {
        let card = c.need[0].cards[0];
        let v = self.card_view(card, p);
        !(self.def(card).types & CREATURE != 0 && self.golem(p)) && self.can_pay(p, &self.spell_cost(p, card, From::Gy(0), 0), Some(&v), 0) && self.recaster(p, c).is_some()
    }
    /// What it is sacrificed to: the permanent and its ability.
    fn recaster(&self, p: u8, c: &Combo) -> Option<(u32, u8)> {
        let v = self.card_view(c.need[0].cards[0], p);
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank && m.detained.is_none() && c.need[1].cards.contains(&m.card))
            .find_map(|m| self.acts(m).iter().position(|a| a.sac_f.as_ref().is_some_and(|s| self.fits(&s.f, &v, p, m.id))).map(|k| (m.id, k as u8)))
    }
    /// One round of it. Both plays are like any others: the spell can be countered and costs what it costs now.
    fn recast(&mut self, p: u8, c: &'static Combo) {
        let card = c.need[0].cards[0];
        for k in 0..2 {
            let there = self.bf.iter().find(|m| m.ctrl == p && m.card == card && !m.blank).map(|m| m.id);
            let a = match there {
                Some(id) => self.recaster(p, c).map(|(o, n)| Action::Ability(o, n, id as i32)),
                None => self.pl[p as usize].gy.iter().position(|&x| x == card).map(|h| Action::Cast(From::Gy(h), 0)),
            };
            let Some(a) = a.filter(|&a| self.legal(p, a)) else { if k > 0 { say!(self, "    the combo is broken") } return };
            self.in_combo = there.is_none() && self.last_chance(p, c);
            self.act(p, a);
            self.in_combo = false;
            self.settle();
            if self.over || !self.pl[p as usize].alive { return }
        }
    }
    /// Would the rounds that p can still pay for take somebody's last life, and one round fewer not? Then countering the spell is worth it, though it
    /// comes again.
    fn last_chance(&self, p: u8, c: &Combo) -> bool {
        if self.depth > 0 { return false }
        let hit = self.bf.iter().filter(|m| m.ctrl == p && !m.blank && c.need[2].cards.contains(&m.card) && self.def(m.card).r.trig.iter().any(|t| matches!(t.fx.first(), Some(Fx::LoseLife { who: Sel::Opps, .. })))).count() as i32;
        let rounds = self.mana_available(p) / self.spell_cost(p, c.need[0].cards[0], From::Gy(0), 0).mv().max(1);
        self.opps(p).into_iter().any(|q| { let l = self.pl[q as usize].life; l <= hit * rounds && l > hit * (rounds - 1) })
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
        if !c.recast { self.pay(p, &c.cost, None, 0) } else { false };
        let mut x = self.ctx(p, v);
        for round in 1..=ROUNDS {
            let had = self.open_answers(p);
            let mut ids: Vec<u32> = c.need.iter().filter_map(|n| self.piece(p, n).1).collect();
            let Some(cast) = self.cast_pieces(p, c) else { if !self.over { say!(self, "    the combo is broken") } return };
            ids.extend(&cast);
            let broken = !matches!(c.fx.first(), Some(Fx::CastChain { .. })) && self.breaks(p, &ids, &|_, _| true);
            // (the triggers that return them are on the stack already, whatever happened in response)
            for id in cast { if let Some(i) = self.idx(id).filter(|&i| self.bf[i].ctrl == p) { self.leave(i, How::Bounce) } }
            if broken { say!(self, "    the combo is broken"); return self.settle() }
            if c.recast { return self.recast(p, c) }
            // The next round is cast for real too if somebody could still answer it: a person who let the first one pass, or whoever has other
            // answers than before. All others would only do again what they did.
            if c.casts.is_empty() || round == ROUNDS || self.depth > 0 || self.over { break }
            let now = self.open_answers(p);
            if now.is_empty() || now == had && !(round == 1 && now.iter().any(|x| self.is_human(x.0))) { break }
            self.run(&c.fx[..1], &mut x);
            self.settle();
            if self.over || !self.pl[p as usize].alive { return }
            if !self.can_cast_pieces(p, c) { say!(self, "    the combo is broken"); return }
        }
        self.in_combo = matches!(c.fx.first(), Some(Fx::CastChain { .. }));
        self.run(&c.fx, &mut x);
        self.in_combo = false;
        self.settle();
    }
    /// The instants that p's opponents could cast now.
    fn open_answers(&self, p: u8) -> Vec<(u8, CardId)> {
        if self.depth > 0 { return vec![] }
        self.opps(p).into_iter().flat_map(|q| {
            let h = &self.pl[q as usize].hand;
            (0..h.len()).filter(move |&k| self.def(h[k]).types & INSTANT != 0 && self.legal(q, Action::Cast(From::Hand(k), 0))).map(move |k| (q, h[k]))
        }).collect()
    }
    /// What it casts from hand each round can be cast, and costs no more than printed (the mana of a round is counted that way).
    fn can_cast_pieces(&self, p: u8, c: &Combo) -> bool {
        let at = |n: &String| self.pl[p as usize].hand.iter().position(|&x| x == self.db.index[n]).map(From::Hand);
        c.casts.iter().all(|n| at(n).is_some_and(|f| self.legal(p, Action::Cast(f, 0))))
            && c.casts.iter().map(|n| self.spell_cost(p, self.db.index[n], at(n).unwrap(), 0).mv() - self.def(self.db.index[n]).cost.mv()).sum::<i32>() <= 0
    }
    /// Casts them; None if one didn't arrive, or one that did is gone again.
    fn cast_pieces(&mut self, p: u8, c: &Combo) -> Option<Vec<u32>> {
        let mut there = vec![];
        for (k, n) in c.casts.iter().enumerate() {
            let card = self.db.index[n];
            let a = Action::Cast(From::Hand(self.pl[p as usize].hand.iter().position(|&x| x == card)?), 0);
            if !self.legal(p, a) { return None }
            if k + 1 == c.casts.len() { self.silent = Some(card) }
            self.in_combo = true;
            self.act(p, a);
            self.in_combo = false;
            self.silent = None;
            if self.over || !self.pl[p as usize].alive { return None }
            there.push(self.bf.iter().rfind(|m| m.ctrl == p && m.card == card && !m.blank && m.born == self.turn)?.id);
        }
        there.iter().all(|&id| self.idx(id).is_some_and(|i| self.bf[i].ctrl == p)).then_some(there)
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
                if d.types & INSTANT == 0 && !(d.r.strips && self.dress(q).is_some()) || !self.legal(q, a) { continue }
                if !wants(self, q) { break }
                for &id in ids {
                    let Some(i) = self.idx(id) else { continue };
                    if !d.r.strips && !self.targetable(i, q) { continue }
                    let mut g = self.probe();
                    if !d.r.strips { g.aim = Some(id) }
                    g.act(q, a);
                    if g.idx(id).map_or(false, |i| g.bf[i].ctrl == p && !g.bf[i].blank) { continue }
                    say!(self, " {} in response:", self.name(q));
                    if !d.r.strips { self.aim = Some(id) }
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
    // ---- the last steps
    /// Does this card look for another one, or make mana, as it is cast or enters?
    fn brings(&self, c: CardId) -> bool {
        let d = self.def(c);
        d.r.spell.iter().any(finds) || d.r.trig.iter().any(|t| t.on == Ev::EnterSelf && t.fx.iter().any(finds))
    }
    /// The first of up to `STEPS` plays after which a combo that p can start wins the game, with the mana there is now; with none of those, one after
    /// which a combo is complete that starts by itself in the last end step before p's turn. Only what p knows: its hand and what its library holds.
    /// (The score sees one play ahead, and a last piece in hand hardly counts more than another good creature.)
    pub(crate) fn last_steps(&self, p: u8) -> Option<(Action, bool)> {
        if self.depth > 0 || self.playout || self.over || self.active != p || self.deck(p).combos.is_empty() { return None }
        self.steps_ahead(p)
    }
    pub(super) fn steps_ahead(&self, p: u8) -> Option<(Action, bool)> {
        let there = self.pieces_of(p);
        // a round of a loop that costs mana, as often as it can be paid for
        for &k in &self.deck(p).combos {
            let c = &self.db.combos[k];
            if c.triggered || c.cost.mv() == 0 || !self.combo_ready(p, k) { continue }
            let mut g = self.trial();
            for _ in 0..60 { if g.over || !g.pl[p as usize].alive || !g.combo_ready(p, k) { break } g.act(p, Action::Combo(k)) }
            if g.over && g.pl[p as usize].alive { return Some((Action::Combo(k), true)) }
        }
        // near: not more than two pieces missing, and none out of reach
        let q = &self.pl[p as usize];
        let home: Vec<CardId> = self.at_home(p).map(|x| x.1).collect();
        let search = q.hand.iter().chain(&home).any(|&c| self.brings(c)) || self.bf.iter().any(|m| m.ctrl == p && self.acts(m).iter().any(|a| a.fx.iter().any(finds)));
        let near: Vec<usize> = self.deck(p).combos.iter().copied().filter(|&k| {
            let c = &self.db.combos[k];
            if c.triggered { return false }
            let miss: Vec<&Need> = c.need.iter().filter(|n| self.piece_among(p, n, &there, false).0 < 1.0).collect();
            miss.len() <= 2 && miss.iter().all(|n| n.cards.iter().any(|x| q.hand.contains(x) || home.contains(x) || there.iter().any(|m| m.card == *x) || search && q.library.contains(x)))
        }).collect();
        if near.is_empty() { return None }
        let mut left = LOOKS;
        let mut found = None;
        self.next_steps(p, &near, STEPS, &mut left, &mut found);
        found
    }
    fn next_steps(&self, p: u8, near: &[usize], steps: u8, left: &mut u32, found: &mut Option<(Action, bool)>) -> bool {
        let wanted: Vec<CardId> = near.iter().flat_map(|&k| &self.db.combos[k].need).filter(|n| self.piece(p, n).0 < 1.0).flat_map(|n| n.cards.iter().copied()).collect();
        let hasty = |c: CardId| self.def(c).r.stat.iter().any(|s| s.f.is_some() && s.kw.0 & HASTE != 0);
        let mut acts: Vec<(u8, Action, bool)> = vec![];
        for a in self.actions(p, false) {
            let (rank, seeks) = match a {
                Action::Cast(f, _) | Action::At(f, ..) => match self.from_card(p, f) {
                    Some(c) if wanted.contains(&c) => (0, false),
                    Some(c) if self.brings(c) => (1, true),
                    Some(c) if hasty(c) => (2, false),
                    _ => continue,
                },
                Action::Ability(id, k, _) => match self.idx(id).and_then(|i| self.act_at(i, k)) { Some(a) if a.fx.iter().any(finds) => (1, true), _ => continue },
                _ => continue,
            };
            acts.push((rank, a, seeks));
        }
        acts.sort_by_key(|x| x.0);
        for (_, a, seeks) in acts {
            // a search finds each piece that is missing in turn (or whatever it likes, for mana)
            let mut aims: Vec<Option<CardId>> = vec![None];
            if seeks { aims.extend(wanted.iter().filter(|c| self.pl[p as usize].library.contains(c)).map(|&c| Some(c))) }
            aims.dedup();
            for aim in aims {
                if *left == 0 { return false }
                *left -= 1;
                // (each step a trial of its own, not one within a trial, which would choose more hastily)
                let mut g = self.trial();
                g.quest = aim;
                g.act(p, a);
                g.settle();
                g.quest = None;
                if g.over || !g.pl[p as usize].alive { continue }
                let first = |f: &mut Option<(Action, bool)>, sure: bool| if f.is_none_or(|x| sure && !x.1) { *f = Some((a, sure)) };
                if near.iter().any(|&k| g.combo_ready(p, k) && g.ends_it(p, k)) { first(found, true); return true }
                if found.is_none() && self.active == p && near.iter().any(|&k| g.set_for_end(p, k)) { first(found, false) }
                if steps > 1 {
                    let had = *found;
                    if g.next_steps(p, near, steps - 1, left, found) { *found = Some((a, true)); return true }
                    if had.is_none() && found.is_some() { *found = Some((a, false)) }
                }
            }
        }
        false
    }
    /// Starting this combo wins the game.
    fn ends_it(&self, p: u8, k: usize) -> bool { let mut h = self.probe(); h.act(p, Action::Combo(k)); h.over && h.pl[p as usize].alive }
    /// All of it is there but the moment: it starts in the last end step before p's turn.
    pub(super) fn set_for_end(&self, p: u8, k: usize) -> bool {
        let c = &self.db.combos[k];
        c.instant && !c.triggered && matches!(c.cond, Some(Cond::LastEndStep)) && c.need.iter().all(|n| self.piece(p, n).0 >= 1.0) && !self.law_stops(p, c)
    }
    /// Of several things that a search can find (`heads`: the card, or the first of those stacked), done by `put`: the one with which p can win with
    /// the mana it has left; else one that completes a combo for the last end step before p's turn.
    pub(super) fn winning_find(&self, p: u8, heads: &[Option<CardId>], put: &dyn Fn(&mut Game, usize)) -> Option<usize> {
        if self.quest.is_some() { return heads.iter().position(|x| *x == self.quest) }
        let d = self.deck(p);
        if self.depth > 0 || self.playout || d.combos.is_empty() || self.is_human(p) { return None }
        let mut later = None;
        for (j, _) in heads.iter().enumerate().filter(|x| x.1.is_some_and(|c| d.pieces.get(c as usize).is_some_and(|x| *x))) {
            let mut g = self.trial();
            put(&mut g, j);
            g.settle();
            if d.combos.iter().any(|&k| g.combo_ready(p, k) && g.ends_it(p, k)) { return Some(j) }
            let ahead = if self.active == p { g.steps_ahead(p) } else { None };
            if ahead.is_some_and(|x| x.1) { return Some(j) }
            if later.is_none() && (ahead.is_some() || d.combos.iter().any(|&k| g.set_for_end(p, k))) { later = Some(j) }
        }
        later
    }
    pub(crate) fn trial(&self) -> Game { let mut g = self.probe(); g.depth = 1; crate::pilot::TRIALS.with(|t| t.set(0)); g }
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
            best = best.max(self.worth_now(p, c) * have * have * have);
        }
        best
    }
}
