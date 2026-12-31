//! Building blocks that many cards share, made for the cards that tools/from_forge.py converts: delayed triggers, triggers given to others or from
//! the command zone, what happened this turn, evasion by a filter, more tokens, counters or damage, other shapes, exploring, amassing, dice and
//! coins. A child module of game.rs; what has to be looked for goes by `Any::past` and the flags after it.
use super::*;
use crate::say;

/// `Playable::by` of a foretold card, with the turn it was foretold in.
pub const FORETOLD: u32 = 1 << 29;
pub const FORETOLD_TURN: u32 = (1 << 16) - 1;
/// The id of what isn't there.
pub(super) const NOTHING: u32 = u32::MAX - 7;
/// A card in the command zone, as the one that asks: spells and cards have the id 0, and are "another" to it.
const HOME: u32 = u32::MAX - 8;
/// The numbers of abilities that others gave a permanent begin here.
pub const LENT: u8 = 16;

/// What a permanent is besides itself.
#[derive(Clone, Debug, Default)]
pub struct Shape {
    pub types: u8,
    pub subs: u128,
    pub kw: u64,
    pub pt: Option<[i32; 2]>,
    pub colors: Option<u8>,
    /// for good, not until end of turn
    pub lasting: bool,
    // --- staples
    /// a part of what is copied (`Rules::besides`) / worked out anew each time (`Game::mark_grounds`)
    pub copied: bool,
    pub ground: bool,
    // --- named
    /// it is sacrificed when it becomes the target of a spell or ability / it is legendary
    pub frail: bool,
    pub noble: bool,
    /// it is a Treasure and nothing else
    pub gild: bool,
    // --- names3
    /// it has lost its abilities / it is of no other creature type / it is of no other card type
    pub stripped: bool,
    /// --- late: with `stripped`, the keyword counters that lay on it then; those of later on count
    pub lost: Option<u64>,
    pub sole: bool,
    pub only: bool,
    /// (noted by `refresh`) since when it is so
    pub at: Moment,
    // --- named3
    /// it lasts as long as a counter of this kind lies on it / the land has no types and abilities and makes {C}
    pub scar: Option<Counted>,
    pub waste: bool,
    /// until this player's next turn / as long as this permanent is there
    pub till: Option<u8>,
    pub tie: Option<u32>,
}
/// A point in time: the number of the permanent that entered last, and a count of what was noted since.
pub type Moment = (u32, u32);
/// A delayed triggered ability.
#[derive(Clone)]
pub(super) struct Later {
    at: Soon,
    ctrl: u8,
    src: View,
    it: View,
    that: u8,
    n: i32,
    x: i32,
    /// the turn it was made in
    turn: u32,
    fx: &'static [Fx],
}

impl Game {
    // ---- filters
    pub(super) fn whence(f: From) -> Option<Place> {
        match f { From::Hand(_) => None, From::Top => Some(Place::Library), From::Gy(_) => Some(Place::Graveyard), From::Exile(_) => Some(Place::Exile), From::Cmd | From::Partner => Some(Place::Command) }
    }
    /// A card that may be cast from there.
    pub(super) fn view_from(&self, card: CardId, p: u8, f: From) -> View { View { whence: Game::whence(f), ..self.card_view(card, p) } }
    /// One alternative of a filter that asks for something in `More`.
    pub(super) fn fits_more(&self, f: &F, v: &View, me: u8, me_id: u32) -> bool {
        if !matches_one(f, v, me, me_id, self.deck(me).tribe) { return false }
        let at = |id: u32| self.idx(id).map(|i| &self.bf[i]);
        // (what `fits` asks of the whole filter)
        if f.bearer && self.bearer_of(me_id) != Some(v.id) || f.fighting && at(v.id).is_none_or(|m| m.attacking.is_none() && !m.blocking) || f.snow && !self.def(v.card).snow
            || f.blocking && !at(v.id).is_some_and(|m| m.blocking) || f.at_you && at(v.id).is_none_or(|m| m.attacking != Some(me)) || f.fresh && at(v.id).is_none_or(|m| m.born != self.turn)
            || f.drowns && (self.pl[v.ctrl as usize].gy.len() as i32) < v.mv || f.kin && v.colors & self.legend_colours(me) == 0
            || f.led_color && v.colors & self.deck(me).colors == 0 || f.ours && v.ctrl != me && !self.is_human(me)
            || f.foe && !self.is_human(me) && self.aim.is_none() && !self.idx(v.id).is_some_and(|i| self.unwanted(i, me)) { return false }
        let Some(k) = &f.more else { return true };
        let worn = |aura: bool| v.id != 0 && self.bf.iter().any(|a| a.attached == v.id && (self.hot(a.card).aura || /* --- late */ self.def(a.card).r.equip.as_ref().is_some_and(|q| q.bestow)) == aura);
        v.colors & k.not_colors == 0 && (k.named.is_empty() || self.def(v.card).called() == k.named)
            && k.equipped.is_none_or(|x| x == worn(false)) && k.enchanted.is_none_or(|x| x == worn(true))
            // --- named
            && (!k.paired || me_id != 0 && at(me_id).is_some_and(|m| m.mate != 0 && (v.id == me_id || v.id == m.mate)))
            && (!k.grown || v.counters.max(0) + v.pairs > 0)
            && k.whence.is_none_or(|p| v.whence == Some(p))
            // (a permanent only knows whether it was cast from hand; a land that is played has `whence`)
            && (!k.elsewhere || v.whence.is_some() || v.types & LAND == 0 && at(v.id).is_some_and(|m| !m.from_hand))
            && k.parity.is_none_or(|p| v.mv.rem_euclid(2) == p)
            && (!k.facedown || at(v.id).is_some_and(|m| m.turned && self.def(m.card).token))
            && (!k.strange || at(me_id).is_none_or(|_| v.colors & self.view(self.idx(me_id).unwrap()).colors == 0))
            && (!k.at_that || self.now.is_some_and(|n| at(v.id).is_some_and(|m| m.attacking == Some(n.3)))) && (!k.at_opp || at(v.id).is_some_and(|m| m.attacking.is_some_and(|q| q != me) && m.at == 0))
            && k.cast.is_none_or(|x| at(v.id).is_some_and(|m| m.was_cast) == x) && (!k.common || !v.commander)
            && (!k.theirs || self.now.is_some_and(|n| n.3 == v.ctrl)) && (!k.notit || self.now.is_none_or(|n| n.2.id != v.id))
            && k.base.is_none_or(|b| { let s = at(v.id).map_or([v.p, v.t], |m| [m.base[0] + m.tset[0], m.base[1] + m.tset[1]]); (b[0].0..=b[0].1).contains(&s[0]) && (b[1].0..=b[1].1).contains(&s[1]) })
            // --- staples
            && (!k.hued || at(me_id).is_some_and(|m| m.chosen & v.colors != 0))
            && (!k.cheap || self.costs_little(v.card))
            // --- names4
            && k.two_hues.is_none_or(|w| w == (v.colors & 31).count_ones().eq(&2)) && (!k.two_faces || self.two_faced(v.card)) && (!k.transformed || at(me_id).is_some() && self.idx(v.id).is_some_and(|i| self.bf[i].turned && !self.def(self.bf[i].card).token))
            // --- names3
            && (!k.borrowed || v.owner != v.ctrl)
            && (!k.akin || v.kw & CHANGELING != 0 && self.bf.iter().any(|m| m.ctrl == me && m.types & CREATURE != 0) || self.shares_kind(v, me))
            && (!k.imprinted || self.idx(me_id).is_some_and(|i| self.bf[i].hidden.is_some_and(|c| self.def(c).types & v.types & !BASIC != 0)))
            && (!k.unplayed || !self.named.more.playing)
            // --- named3
            && self.fits_third(k, v, me)
            // --- named5
            && k.fifth.iter().all(|w| self.fits_fifth(*w, v, me_id))
            && (!k.this_cast || v.id == 0 || self.idx(v.id).is_some_and(|i| self.bf[i].was_cast && self.bf[i].born == self.turn))
            && k.beside.as_ref().is_none_or(|f| (0..self.bf.len()).any(|i| self.bf[i].ctrl == v.ctrl && self.fits_at(f, i, me, me_id)))
            // --- sets
            && self.fits_sets(k, v, me, me_id)
            // --- moves
            && self.fits_moves(k, f, v)
            // --- tally
            // --- late
            && k.late.iter().all(|w| self.fits_late(w, v, me, me_id))
            && (k.tallied.is_empty() || self.fits_tally(&k.tallied, v))
            && k.by.iter().all(|(what, most, n)| {
                let a = [v.p, v.t, v.mv, v.counters.max(0) + v.pairs][*what as usize];
                let b = self.num(n, &self.asker(me, me_id));
                if *most { a <= b } else { a >= b }
            })
    }
    /// Who compares: the source, with what the effect that happens knows.
    fn asker(&self, me: u8, id: u32) -> Ctx {
        let src = self.idx(id).map_or_else(|| View { id, ..self.card_view_of_nothing(me) }, |i| self.view(i));
        // (what has left asks as it was; where nobody is named, for cards in a hand or a graveyard, the source of the effect asks)
        let src = match self.now { Some(n) if id == 0 || n.4.id == id && self.idx(id).is_none() => self.idx(n.4.id).map_or(n.4, |i| self.view(i)), _ => src };
        let mut c = self.ctx(me, src);
        if let Some((x, n, it, that, _)) = self.now { (c.x, c.n, c.it, c.that) = (x, n, it, that) }
        c
    }
    fn card_view_of_nothing(&self, me: u8) -> View { View { counters: 0, charge: 0, p: 0, t: 0, ..self.plain_view(self.deck(me).commander, me) } }

    // ---- numbers and conditions
    pub(super) fn num_blocks(&self, n: &Num, c: &Ctx) -> i32 {
        let me = c.ctrl as usize;
        let of = |f: &Filter| (0..self.bf.len()).filter(|&i| self.fits_at(f, i, c.ctrl, c.src.id)).collect::<Vec<_>>();
        match n {
            Num::MaxMv(f) => of(f).into_iter().map(|i| self.view(i).mv).max().unwrap_or(0),
            Num::MvSum(f) => of(f).into_iter().map(|i| self.view(i).mv).sum(),
            Num::Names(f) => { let mut v: Vec<&str> = of(f).into_iter().map(|i| self.def(self.bf[i].card).called()).collect(); v.sort(); v.dedup(); v.len() as i32 }
            Num::Past(ev, f) => self.past.iter().filter(|(e, v)| e == ev && self.fits(f, v, c.ctrl, c.src.id)).count() as i32,
            Num::ColorsOf(f) => of(f).into_iter().fold(0, |a, i| a | self.view(i).colors).count_ones() as i32,
            Num::Domain => { let k = ["Plains", "Island", "Swamp", "Mountain", "Forest"].map(|s| self.db.sub_bit(s)); k.iter().filter(|&&b| self.bf.iter().any(|m| m.ctrl == c.ctrl && m.types & LAND != 0 && m.subs & b != 0)).count() as i32 }
            Num::CommanderMvHere => {
                let (q, d) = (&self.pl[c.ctrl as usize], self.deck(c.ctrl));
                let home = [q.cmd_zone.then_some(d.commander), d.partner.filter(|_| q.partner_zone)];
                let out = self.bf.iter().filter(|m| m.owner == c.ctrl && self.is_commander(m)).map(|m| m.card);
                home.into_iter().flatten().chain(out).map(|k| self.def(k).mv).max().unwrap_or(0)
            }
            Num::OppsMoreLands => self.opps(c.ctrl).iter().filter(|&&q| self.lands(q) > self.lands(c.ctrl)).count() as i32,
            Num::Done => self.done,
            // --- named
            Num::HandPower(_) | Num::Pool(_) => self.names4_num(n, c),
            // --- late
            Num::Kept(_) | Num::Warps | Num::ExiledOpp(_) => self.num_late(n, c),
            Num::BeastMana | Num::TopTo(_) | Num::Stormed | Num::OppGyTypes | Num::OppExcess | Num::Came(..) | Num::BeforePast(_) | Num::Spent | Num::Speed | Num::Equips | Num::ExileMv => self.named_num(n, c),
            Num::Converge => self.hues,
            Num::LifeGained => self.pl[me].gained,
            Num::Experience => self.pl[me].experience,
            Num::ManaSpent => self.idx(c.src.id).map_or(self.spent_now, |i| self.bf[i].paid),
            Num::ThatLife => self.pl[c.that as usize].life,
            Num::OppsWith(f) => self.opps(c.ctrl).iter().filter(|&&q| (0..self.bf.len()).any(|i| self.bf[i].ctrl == q && self.fits_at(f, i, c.ctrl, c.src.id))).count() as i32,
            Num::HalfUp(k) => (self.num(k, c) + 1).div_euclid(2),
            Num::Most(k, n) => self.num(n, c).min(*k),
            _ => unreachable!(),
        }
    }
    /// It came under its controller's control since their last upkeep (echo).
    pub(super) fn first_upkeep(&self, i: usize) -> bool {
        let m = &self.bf[i];
        // (an extra turn aside: once round the table)
        self.turn - m.born <= self.pl.iter().filter(|q| q.alive).count() as u32
    }

    // ---- rules of permanents
    /// Something keeps b from blocking a.
    pub(crate) fn slips(&self, a: &Perm, b: &Perm) -> bool {
        let (Some(i), Some(j)) = (self.idx(a.id), self.idx(b.id)) else { return false };
        self.bf.iter().filter(|m| !m.blank).any(|m| self.def(m.card).r.evade.iter().any(|(f, g)| self.fits_at(f, i, m.ctrl, m.id) && {
            // ("shares no colour with it": with the attacker)
            let by = if g.0.iter().any(|x| x.more.as_ref().is_some_and(|k| k.strange)) { a.id } else { m.id };
            self.fits(g, &self.view(j), m.ctrl, by)
        }))
            // --- named5 (a rule for the turn)
            || self.any.lasting && self.rulings().iter().any(|x| self.def(x.1).r.evade.iter().any(|(f, g)| self.fits_at(f, i, x.0, x.2) && self.fits(g, &self.view(j), x.0, x.2)))
    }
    /// How much damage is dealt after what replaces it, and how much is added once everything else has been counted. Whoever is dealt it, or controls what is, puts
    /// that in order (616.1): first what makes it less, then what multiplies it, and last what adds to it.
    pub(super) fn harmed(&self, n: i32, src: &View, i: Option<usize>, q: u8, combat: bool) -> (i32, i32) {
        // --- names3
        if i.is_none() && self.shuns_kind(q, src.types) { return (0, 0) }
        let (mut n, mut less, mut times, mut more, mut most, mut half) = (n, 0, 1, 0, i32::MAX, false);
        for (p, id, card, h) in self.harms() {
            {
                if h.combat.is_some_and(|c| c != combat) || n <= 0 { continue }
                let hits = match i {
                    Some(i) => h.to.as_ref().is_some_and(|f| self.fits_at(f, i, p, id)),
                    None => match h.who.as_str() { "you" => q == p, "opps" => q != p, "players" => true, "marked" => self.idx(id).is_some_and(|k| self.bf[k].mark == Some(q)), _ => false },
                };
                // --- named3
                if (h.times == 0 || h.plus < 0 || h.half || h.most.is_some()) && self.raw_from(src, combat) { continue }
                if !hits || h.by.as_ref().is_some_and(|f| !self.fits(f, src, p, id)) { continue }
                if h.cond.as_ref().is_some_and(|k| !self.cond(k, &self.ruling_ctx(p, card, id))) { continue }
                // --- events
                if !h.fx.is_empty() { continue }
                half |= h.half;
                if let Some(k) = &h.more { more += self.num(k, &self.ruling_ctx(p, card, id)) }
                times *= h.times;
                if h.plus < 0 { less += h.plus } else { more += h.plus }
                if let Some(k) = h.most { most = most.min(k) }
            }
        }
        n = (n + less).max(0) * times;
        if n == 0 { more = 0 }
        if most < i32::MAX { (n, more) = ((n + more).min(most), 0) }
        // --- events (what doubles it comes after this)
        if half { (n, more) = ((n + more) / 2, 0) }
        (n, more)
    }
    /// n +1/+1 counters are put on the permanent at i: how many it gets.
    pub(super) fn grown(&self, i: usize, n: i32) -> i32 {
        if n <= 0 { return n }
        let p = self.bf[i].ctrl;
        // (their controller chooses the order: first what adds)
        self.more_of(n, self.growths().filter(|(m, g)| self.reaches(g, m, p, None) && self.fits_at(&g.f, i, m.ctrl, m.id)))
    }
    /// A token enters where something doubles tokens.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn enter_more(&mut self, card: CardId, owner: u8, ctrl: u8, x: i32, tapped: bool, haste: bool, attacking: Option<u8>) -> u32 {
        // --- named5 (a copy of a creature instead)
        if self.any.named {
            if let Some(t) = self.token_instead(card, ctrl) {
                let until = self.token_copy.take().flatten();
                (self.token_pt, self.garb) = (None, None);
                let new = self.next_id;
                self.named.fifth.twinning_now = true;
                self.copy_token(t, ctrl, 1, haste, attacking, until);
                self.named.fifth.twinning_now = false;
                if let Some(i) = self.idx(new) { self.bf[i].tapped |= tapped }
                return new
            }
        }
        // --- events (its controller chooses the order of all that changes this: first what adds to this one or multiplies it, then what puts another in its place, then what adds to that one)
        let look = self.look();
        let k: i32 = self.bf.iter().filter(|m| m.ctrl == ctrl && !m.blank).map(|m| self.def(m.card).r.token_times.max(1)).fold(1, |a, b| (a * b).min(staples::TIMES));
        // --- staples (what comes with it)
        let k = if self.any.mints { self.mint(card, ctrl, tapped, k, &look) } else { k };
        if self.any.bloom_tokens() { return self.enter_with_more(card, owner, ctrl, x, tapped, haste, attacking, k, &look) }
        let mut first = None;
        for _ in 0..k {
            if first.is_some() && self.bf.iter().filter(|m| m.ctrl == ctrl).count() >= 150 { break }
            let card = self.arrayed(card, ctrl, &look);
            let id = self.enter_as(card, owner, ctrl, x, tapped, haste, attacking, false);
            first.get_or_insert(id);
        }
        first.unwrap_or(0)
    }
    /// The colour chosen as it enters, none of these.
    pub(super) fn choose_hue(&mut self, id: u32, not: &str) {
        let Some(i) = self.idx(id) else { return };
        let (p, card) = (self.bf[i].ctrl, self.bf[i].card);
        let of: Vec<usize> = (0..5).filter(|&c| !not.contains(COLORS[c])).collect();
        let have = self.def(card).r.mana.iter().fold(0, |k, a| k | mask_of(&a.c)) & 31;
        let k = self.ask_by(p, "Choose a colour", Some(card), of.len(), |_, k| Pick::Text(["White", "Blue", "Black", "Red", "Green"][of[k]].into()), |g| {
            // --- staples (Caged Sun: the colour of most creatures and lands)
            let sun = g.def(card).r.tap_more.is_some();
            let much = |c: usize| g.deck(p).cards.iter().filter(|&&x| { let d = g.def(x); d.types & CREATURE != 0 && d.colors >> c & 1 == 1 || d.types & LAND != 0 && d.r.mana.iter().any(|a| mask_of(&a.c) >> c & 1 == 1) }).count() as f32;
            // --- late (what is said about the others' colour, or about the cards of one's own deck)
            if let Some(foe) = g.def(card).r.hue_for { let v = |k: usize| g.hue_worth(p, of[k], foe); return (0..of.len()).max_by(|&a, &b| v(a).total_cmp(&v(b)).then(b.cmp(&a))).unwrap_or(0) }
            let v = |k: usize| g.color_gain(p, 1 << of[k] | have) + (g.deck(p).colors >> of[k] & 1) as f32 + if sun { much(of[k]) } else { 0.0 };
            (0..of.len()).max_by(|&a, &b| v(a).total_cmp(&v(b)).then(b.cmp(&a))).unwrap_or(0)
        });
        if let Some(i) = self.idx(id) { self.bf[i].chosen = 1 << of[k] }
    }
    /// Permanents that became tapped since the last look.
    pub(super) fn watch_taps(&mut self) {
        for i in 0..self.bf.len() {
            if self.bf[i].tapped == self.bf[i].was_tapped { continue }
            self.bf[i].was_tapped = self.bf[i].tapped;
            // --- named5
            if self.any.named && self.bf[i].tapped { self.first_tap(self.bf[i].id) }
            if self.bf[i].tapped { let v = self.view(i); self.emit(Ev::Tapped, v, v.ctrl); self.emit(Ev::AnyTapped, v, v.ctrl); /* late */ if self.any.tells { self.tapped_by(v) } }
        }
    }
    /// A card was put into q's graveyard.
    pub(super) fn buried(&mut self, q: u8, card: CardId) {
        let v = self.card_view(card, q);
        self.emit_n(Ev::Buried, v, q, self.falling.is_some() as i32);
    }

    // ---- triggers and spells of others
    /// Triggers of commanders in the command zone.
    pub(super) fn emit_home(&mut self, ev: Ev, it: View, that: u8, n: i32) {
        for q in 0..self.pl.len() as u8 {
            if !self.pl[q as usize].alive { continue }
            for (_, c) in self.at_home(q).collect::<Vec<_>>() {
                for (k, t) in self.def(c).r.trig.iter().enumerate() {
                    if t.zone != Zone::Command || t.on != ev || matches!(ev, Ev::Upkeep | Ev::End | Ev::Main | Ev::Main2) && q != that || !self.fits(&t.f, &it, q, HOME) { continue }
                    let src = self.card_view(c, q);
                    let x = Ctx { it, that, n, ..self.ctx(q, src) };
                    if t.cond.as_ref().is_some_and(|k| !self.cond(k, &x)) { continue }
                    self.queue.push(Pending { src, ctrl: q, idx: k as u8, it, that, n, x: 0 });
                }
            }
        }
    }
    /// Triggers that a permanent gives to others.
    pub(super) fn emit_lent(&mut self, ev: Ev, own: bool, it: View, that: u8, n: i32) {
        let bit = 1u128 << ev as u32;
        for j in 0..self.bf.len() {
            let (d, giver) = (self.def(self.bf[j].card), self.bf[j].ctrl);
            if self.bf[j].blank || d.r.lend.is_empty() { continue }
            for (l, &card) in d.r.lend.iter().zip(&d.loans) {
                if self.def(card).trig_mask & bit == 0 { continue }
                if l.cond.as_ref().is_some_and(|k| !self.cond(k, &self.ctx(giver, self.view(j)))) { continue }
                for i in 0..self.bf.len() {
                    let (id, ctrl) = (self.bf[i].id, self.bf[i].ctrl);
                    if own && id != it.id || !self.fits_at(&l.f, i, giver, self.bf[j].id) || self.cut_off(i, self.bf[j].id) || matches!(ev, Ev::Upkeep | Ev::End | Ev::Main | Ev::Main2) && ctrl != that { continue }
                    let src = View { card, ..self.view(i) };
                    for (k, t) in self.def(card).r.trig.iter().enumerate() {
                        if t.on != ev || !(own || self.fits(&t.f, &it, ctrl, id)) { continue }
                        let c = Ctx { it, that, n, ..self.ctx(ctrl, src) };
                        if t.cond.as_ref().is_some_and(|x| !self.cond(x, &c)) { continue }
                        // --- names2
                        if t.once { if self.named.lent_once.contains(&(id, card, k as u8)) { continue } self.named.lent_once.push((id, card, k as u8)) }
                        for _ in 0..1 + self.again_by(ev, &it, &src, ctrl) { self.queue.push(Pending { src, ctrl, idx: k as u8, it, that, n, x: 0 }) }
                    }
                }
            }
        }
    }
    /// The activated abilities that others give the permanent at i, with the card that stands for them.
    pub fn lent_acts(&self, i: usize) -> Vec<(CardId, &'static Act)> {
        let mut out = vec![];
        if !(self.any.loans || self.any.named) || self.bf[i].blank { return out }
        for m in self.bf.iter().filter(|m| !m.blank) {
            let d = self.def(m.card);
            // (the activated abilities of the cards exiled with it)
            // --- named (the abilities of others with another name)
            // --- names3 (what it has besides as a copy, or was given)
            if m.id == self.bf[i].id { for k in m.also.into_iter().chain(m.gifts().iter().map(|g| g.0)) { out.extend(self.def(k).r.act.iter().map(|a| (k, a))) } }
            if m.id == self.bf[i].id && d.r.apes.is_some() { out.extend(self.aped(i)) }
            // --- names4
            if m.id == self.bf[i].id && d.r.sages { out.extend(self.sage_acts(i)) }
            // --- named5
            if m.id == self.bf[i].id && !self.named.fifth.skills.is_empty() { for &(_, k) in self.named.fifth.skills.iter().filter(|x| x.0 == m.id) { out.extend(self.def(k).r.act.iter().filter(|a| a.zone == Zone::Battlefield && a.loyalty.is_none()).map(|a| (k, a))) } }
            if d.r.lend_kept.as_ref().is_some_and(|f| self.fits_at(f, i, m.ctrl, m.id)) {
                for &(k, _) in m.kept.iter().filter(|k| self.def(k.0).types & CREATURE != 0) { out.extend(self.def(k).r.act.iter().filter(|a| a.zone == Zone::Battlefield && a.loyalty.is_none()).map(|a| (k, a))) }
            }
            for (l, &card) in d.r.lend.iter().zip(&d.loans) {
                if self.def(card).r.act.is_empty() || !self.fits_at(&l.f, i, m.ctrl, m.id) || l.cond.as_ref().is_some_and(|k| !self.cond(k, &self.ctx(m.ctrl, self.view(self.idx(m.id).unwrap())))) { continue }
                out.extend(self.def(card).r.act.iter().map(|a| (card, a)));
            }
        }
        out.truncate((STAGE - LENT) as usize);
        out
    }
    /// p spent n more mana on a spell.
    pub(super) fn expend(&mut self, p: u8, n: i32) {
        let v = self.plain_view(self.deck(p).commander, p);
        for _ in 0..n { self.pl[p as usize].expended += 1; self.emit_n(Ev::Expend, v, p, self.pl[p as usize].expended) }
    }
    /// The most colours that the mana from these could have: each mana one.
    pub(super) fn hues_of(&self, p: u8, used: &[usize], cost: &Cost) -> i32 {
        let mut units: Vec<u8> = vec![];
        for &i in used {
            let k = self.def(self.bf[i].card).r.mana.iter().fold(0, |k, a| k | self.makes(p, a)) & 31;
            let k = if k == 0 { self.view(i).colors } else { k };
            for _ in 0..self.mana_at(i).clamp(1, 5) { units.push(k) }
        }
        for c in 0..5 { for _ in 0..cost.c[c] { units.push(1 << c) } }
        fn place(c: usize, units: &[u8], of: &mut [Option<usize>], seen: &mut [bool]) -> bool {
            (0..units.len()).any(|u| units[u] >> c & 1 == 1 && !seen[u] && { seen[u] = true; of[u].is_none_or(|d| place(d, units, of, seen)) && { of[u] = Some(c); true } })
        }
        let mut of = vec![None; units.len()];
        ((0..5).filter(|&c| { let mut seen = vec![false; units.len()]; place(c, &units, &mut of, &mut seen) }).count() as i32).min(cost.mv())
    }
    /// What triggers once for all of these together (an attack, combat damage to a player): from the command zone, and what others were given.
    pub(super) fn emit_once(&mut self, ev: Ev, of: &[View], that: u8) {
        let n = of.len() as i32;
        for q in 0..self.pl.len() as u8 {
            if !self.pl[q as usize].alive { continue }
            for (_, c) in self.at_home(q).collect::<Vec<_>>() {
                for (k, t) in self.def(c).r.trig.iter().enumerate().filter(|(_, t)| t.zone == Zone::Command && t.on == ev) {
                    if ev == Ev::AttackWith && q != that { continue }
                    let Some(&it) = of.iter().find(|v| self.fits(&t.f, v, q, HOME)) else { continue };
                    let src = self.card_view(c, q);
                    if t.cond.as_ref().is_some_and(|k| !self.cond(k, &Ctx { it, that, n, ..self.ctx(q, src) })) { continue }
                    self.queue.push(Pending { src, ctrl: q, idx: k as u8, it, that, n, x: 0 });
                }
            }
        }
        // --- lasting
        if self.any.lasting {
            for (q, card, id, _) in self.rulings() {
                if ev == Ev::AttackWith && q != that { continue }
                for (k, t) in self.def(card).r.trig.iter().enumerate().filter(|(_, t)| t.on == ev) {
                    let Some(&it) = of.iter().find(|v| self.fits(&t.f, v, q, id)) else { continue };
                    let c = Ctx { it, that, n, ..self.ruling_ctx(q, card, id) };
                    if t.cond.as_ref().is_none_or(|k| self.cond(k, &c)) { self.queue.push(Pending { src: c.src, ctrl: q, idx: k as u8, it, that, n, x: 0 }) }
                }
            }
        }
        for j in 0..self.bf.len() {
            let (d, giver) = (self.def(self.bf[j].card), self.bf[j].ctrl);
            if self.bf[j].blank || d.r.lend.is_empty() { continue }
            for (l, &card) in d.r.lend.iter().zip(&d.loans) {
                if self.def(card).trig_mask & 1 << ev as u32 == 0 || l.cond.as_ref().is_some_and(|k| !self.cond(k, &self.ctx(giver, self.view(j)))) { continue }
                for i in 0..self.bf.len() {
                    let (id, ctrl) = (self.bf[i].id, self.bf[i].ctrl);
                    if ev == Ev::AttackWith && ctrl != that || !self.fits_at(&l.f, i, giver, self.bf[j].id) || self.cut_off(i, self.bf[j].id) { continue }
                    let src = View { card, ..self.view(i) };
                    for (k, t) in self.def(card).r.trig.iter().enumerate().filter(|(_, t)| t.on == ev) {
                        let Some(&it) = of.iter().find(|v| self.fits(&t.f, v, ctrl, id)) else { continue };
                        if t.cond.as_ref().is_some_and(|x| !self.cond(x, &Ctx { it, that, n, ..self.ctx(ctrl, src) })) { continue }
                        for _ in 0..1 + self.again_by(ev, &it, &src, ctrl) { self.queue.push(Pending { src, ctrl, idx: k as u8, it, that, n, x: 0 }) }
                    }
                }
            }
        }
    }
    /// "When you cast this spell" of a spell that somebody's permanent gave it (cascade).
    pub(super) fn lent_as_cast(&mut self, v: View, p: u8, x: i32) {
        for j in 0..self.bf.len() {
            let d = self.def(self.bf[j].card);
            if self.bf[j].ctrl != p || self.bf[j].blank { continue }
            for (l, &card) in d.r.lend.iter().zip(&d.loans) {
                if self.def(card).trig_mask & 1 << Ev::CastSelf as u32 == 0 || !self.fits(&l.f, &v, p, self.bf[j].id) { continue }
                if l.cond.as_ref().is_some_and(|k| !self.cond(k, &self.ctx(p, self.view(j)))) { continue }
                for (k, t) in self.def(card).r.trig.iter().enumerate() {
                    if t.on == Ev::CastSelf { self.queue.push(Pending { src: View { card, ..v }, ctrl: p, idx: k as u8, it: v, that: p, n: x, x }) }
                }
            }
        }
    }
    /// A permanent of p gives this spell convoke (or improvise).
    pub(super) fn lent_way(&self, p: u8, v: &View, of: impl Fn(&Rules) -> &Option<Filter>) -> bool {
        self.bf.iter().any(|m| m.ctrl == p && !m.blank && of(&self.def(m.card).r).as_ref().is_some_and(|f| self.fits(f, v, p, m.id)))
    }
    pub(super) fn less_from_home(&self, p: u8, v: &View) -> i32 {
        self.at_home(p).map(|x| x.1).filter(|&c| c != v.card).filter_map(|c| Some((c, self.def(c).r.less.as_ref().filter(|_| self.def(c).r.less_home)?)))
            .filter(|(_, l)| self.fits(&l.f, v, p, HOME)).map(|(_, l)| self.num(&l.n, &self.ctx(p, *v))).sum()
    }
    /// Two delayed triggers of the same player about the same dead creature (Avacyn and Liesa): the player orders them, and the battlefield is better than the hand.
    fn back_first(&mut self, mut due: Vec<Later>) -> Vec<Later> {
        if due.len() < 2 { return due }
        let to = |l: &Later| match l.fx.first() { Some(Fx::Move { card: Some(Sel::It), to, .. }) if l.it.id != 0 => Some(matches!(to, Goal::Battlefield)), _ => None };
        for a in 0..due.len() {
            if to(&due[a]) != Some(false) { continue }
            let Some(b) = (a + 1..due.len()).find(|&b| to(&due[b]) == Some(true) && due[b].ctrl == due[a].ctrl && due[b].it.id == due[a].it.id) else { continue };
            let (p, card) = (due[a].ctrl, due[a].it.card);
            if self.ask_by(p, "What happens first?", Some(card), 2, |_, k| crate::human::Pick::Text(["It returns to the battlefield", "It returns to its owner's hand"][k].into()), |_| 0) == 0 { due.swap(a, b) }
        }
        due
    }
    /// Delayed triggers whose step has come.
    pub(super) fn ripen(&mut self, steps: &[Soon]) {
        if self.later.is_empty() { return }
        let (p, turn) = (self.active, self.turn);
        let now = |l: &Later| steps.contains(&l.at) && match l.at { Soon::End => true, Soon::MyEnd => l.ctrl == p, Soon::Upkeep => l.turn < turn, Soon::MyUpkeep => l.ctrl == p && l.turn < turn };
        let (due, rest): (Vec<Later>, Vec<Later>) = std::mem::take(&mut self.later).into_iter().partition(now);
        self.later = rest;
        let due = self.back_first(due);
        for l in due {
            if self.over || !self.pl[l.ctrl as usize].alive { continue }
            say!(self, "    {}: what was to happen later", self.def(l.src.card).name);
            let mut c = Ctx { it: l.it, that: l.that, n: l.n, x: l.x, ..self.ctx(l.ctrl, l.src) };
            // --- axonil
            self.bendable = self.any.burn || self.any.staples;
            self.run(l.fx, &mut c);
            self.settle();
        }
    }

    // ---- costs
    pub(super) fn price_ok(&self, p: u8, k: &Price, card: CardId) -> bool {
        let q = &self.pl[p as usize];
        q.life > k.life && q.hand.len() as i32 >= k.discard && k.sac.as_ref().is_none_or(|f| self.fodder(p, f, 0).len() as i32 >= self.num(&f.n, &self.ctx(p, self.card_view(card, p))))
    }
    pub(super) fn pay_price(&mut self, p: u8, k: &'static Price, card: CardId) {
        self.lose_life(p, k.life);
        for _ in 0..k.discard { self.discard_worst(p); }
        if let Some(f) = &k.sac {
            let n = self.num(&f.n, &self.ctx(p, self.card_view(card, p))).max(0) as usize;
            let all = self.fodder(p, f, 0);
            let ids = self.choose_perms(p, "Sacrifice which #?", Some(card), |_| all.clone(), n, n, |_| all[..n.min(all.len())].to_vec());
            for id in &ids { if let Some(i) = self.idx(*id) { say!(self, "    sacrifices {}", self.def(self.bf[i].card).name) } }
            self.go_together(&ids, How::Sacrifice, true);
        }
    }
    /// Creatures of p with a +1/+1 counter that match, the ones that miss it least first (before all what is only borrowed).
    pub(super) fn with_counter(&self, p: u8, f: &Filter, id: u32) -> Vec<u32> {
        let mut v: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.bf[i].counters > 0 && self.fits_at(f, i, p, id))
            .map(|i| (if self.side(i) != p { -1.0 } else if self.bf[i].t - self.bf[i].dmg <= 1 && self.bf[i].types & CREATURE != 0 { self.perm_value(i) } else { 1.0 - 0.01 * self.bf[i].counters as f32 }, self.bf[i].id)).collect();
        v.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        v.into_iter().map(|x| x.1).collect()
    }
    pub(super) fn take_counter(&mut self, p: u8, f: &Filter, v: View) {
        let all = self.with_counter(p, f, v.id);
        let all: Vec<usize> = all.into_iter().filter_map(|x| self.idx(x)).collect();
        if let Some(i) = self.choose_perm(p, "Remove a +1/+1 counter from which #?", Some(v.card), false, |_| all.clone(), |_| all.first().copied()) { self.bf[i].counters -= 1 }
    }

    /// Control of permanent i for good would gain me something: it works for somebody else, also if it is borrowed now (but not if it goes round the table in any case).
    pub(crate) fn worth_keeping(&self, i: usize, me: u8) -> bool {
        self.side(i) != me && !(self.bf[i].ctrl == me && self.def(self.bf[i].card).roams)
    }

    // ---- effects
    pub(super) fn apply_blocks(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::Later { at, fx } => {
                // (a pilot's trial sees at once what it will bring)
                if let (true, [Fx::Remove { how, to: Sel::It }]) = (self.depth > 0, &fx[..]) { if let Some(i) = self.idx(c.it.id) { self.bf[i].until = Some(*how) } return }
                if self.depth > 0 { let mut k = Ctx { used: vec![], ..Game::again(c) }; return self.run(fx, &mut k) }
                self.later.push(Later { at: *at, ctrl: me, src: c.src, it: c.it, that: c.that, n: c.n, x: c.x, turn: self.turn, fx });
            }
            Fx::AtEnd { how, to } => for id in self.sel_perms(None, to, c) { if let Some(i) = self.idx(id) { self.bf[i].until = Some(*how) } },
            Fx::Explore { n, to } => {
                let n = self.num(n, c);
                for id in self.sel_perms(None, to, c) {
                    let q = self.idx(id).map_or(me, |i| self.bf[i].ctrl);
                    for _ in 0..n {
                        let Some(card) = self.pop_top(q) else { break };
                        if self.def(card).types & LAND != 0 {
                            say!(self, "    explores: {} to hand", self.def(card).name);
                            self.pl[q as usize].hand.push(card);
                            // --- late
                            if let Some(i) = self.idx(id) { self.tell_it(Ev::Explored, i, q, 1) }
                            continue;
                        }
                        say!(self, "    explores: {}", self.def(card).name);
                        if let Some(i) = self.idx(id) { self.add_counters(i, 1) }
                        let k = self.ask_by(q, "Where does it go?", Some(card), 2, |_, k| Pick::Text(["Back on top", "Into your graveyard"][k].into()), |g| !g.wants_on_top(q, card) as usize);
                        if k == 0 { self.pl[q as usize].library.push(card); self.pl[q as usize].known_top = true } else { self.to_gy(q, card) }
                        // --- late
                        if let Some(i) = self.idx(id) { self.tell_it(Ev::Explored, i, q, 0) }
                    }
                }
            }
            Fx::Amass { n, name, sub } => {
                let n = self.num(n, c);
                let army = self.db.sub_bit("Army");
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & CREATURE != 0 && g.bf[i].subs & army != 0).collect::<Vec<_>>();
                // (0/0 until it has its counters)
                let id = if of(self).is_empty() { self.enter(self.db.index[name], me, me, 0, false, false, None) } else {
                    let i = self.choose_perm(me, "Which Army grows?", Some(c.src.card), false, of, |g| of(g).into_iter().max_by(|&a, &b| g.perm_value(a).total_cmp(&g.perm_value(b)))).unwrap();
                    self.bf[i].id
                };
                let Some(i) = self.idx(id) else { return };
                say!(self, "    amasses {n}");
                self.add_counters(i, n);
                let subs = self.db.sub_bit(sub);
                if self.bf[i].subs & subs != subs { self.bf[i].shapes.push(Shape { subs, lasting: true, ..Shape::default() }) }
                c.it = self.view(i);
            }
            Fx::ShiftCounters { f } => {
                let Some(n) = self.idx(c.src.id).map(|i| self.bf[i].counters).filter(|&n| n > 0) else { return };
                let mut all: Vec<(f32, u32)> = (0..self.bf.len()).filter(|&i| self.bf[i].id != c.src.id && self.fits_at(f, i, me, c.src.id) && (self.bf[i].ctrl == me || self.is_human(me)))
                    .map(|i| (-self.perm_value(i), self.bf[i].id)).collect();
                all.sort_by(|a, b| a.0.total_cmp(&b.0));
                if !self.is_human(me) { all.truncate(4) }
                let mut ways = vec![(0, 0)];
                for a in &all { for k in if self.is_human(me) { (1..=n).collect() } else { let mut v = vec![1, n / 2, n]; v.retain(|&k| k > 0); v.dedup(); v } { ways.push((a.1, k)) } }
                let src = c.src.id;
                let go = |g: &mut Game, k: usize| if let (Some(i), Some(j)) = (g.idx(src), g.idx(ways[k].0)) { g.bf[i].counters -= ways[k].1; g.add_counters(j, ways[k].1) };
                let k = self.ask_each(me, "Move how many +1/+1 counters onto which #?", Some(c.src.card), ways.len(), |_, k| or_none((k > 0).then(|| Pick::Perm(ways[k].0).with(format!("{}", ways[k].1)))), go);
                go(self, k);
            }
            Fx::DoubleCounters { to, all } => for id in self.aim_perms(None, "Double the counters on which #?", to, c) {
                let Some(i) = self.idx(id) else { continue };
                let n = self.bf[i].counters;
                if n > 0 { self.add_counters(i, n.min(HUGE)) } else if *all && n < 0 { self.put_minus(i, -n, me) }
                if *all && self.bf[i].charge > 0 && self.def(self.bf[i].card).r.chapters.is_empty() { let k = self.bf[i].charge.min(HUGE); self.add_charge(i, k) }
            },
            Fx::MoreLands { n } => {
                let n = self.num(n, c);
                self.pl[me as usize].land_drops += n;
                // (a pilot's trial sees what it is for: a land in hand that would have to wait)
                if self.depth > 0 && self.active == me && !self.is_human(me) && self.pl[me as usize].land_drops <= n { if let Some(f) = self.pick_land(me) { self.act(me, Action::Land(f)) } }
            }
            Fx::Shape { to, pt, types, sub, every, colors, kw, lasting, next, strip, sole } => {
                let lasting = &(*lasting || *next);
                let bits = types.split_whitespace().filter_map(type_bit).fold(0, |a, b| a | b);
                let subs = if *every { !self.db.other_types } else { sub.split_whitespace().fold(0, |a, s| a | self.db.sub_bit(s)) };
                let colors = colors.as_ref().map(|k| mask_of(k) & 31);
                let pt = pt.as_ref().map(|p| [self.num(&p[0], c), self.num(&p[1], c)]);
                for id in self.aim_perms(None, "Which # changes?", to, c) {
                    let Some(i) = self.idx(id) else { continue };
                    let mut s = Shape { types: bits, subs, kw: if *lasting { kw.0 } else { 0 }, pt, colors, lasting: *lasting, till: next.then_some(me), stripped: *strip, lost: strip.then_some(self.bf[i].ckw), sole: *sole, ..Default::default() };
                    // --- late (what it had been given is gone as well)
                    if *strip { (self.bf[i].tkw, self.bf[i].tsafe, self.bf[i].guise) = (0, 0, (0, 0)) }
                    if !*lasting {
                        // (what a turn gives is no lasting value to the pilot)
                        self.bf[i].lend(kw.0, false);
                        if let Some(b) = pt.filter(|_| self.bf[i].types & CREATURE != 0) { let was = self.base_pt(i); (self.bf[i].tset, self.bf[i].sized) = ([b[0] - was[0], b[1] - was[1]], None); s.pt = None }
                        if self.bf[i].types & CREATURE == 0 && bits & CREATURE != 0 { self.bf[i].crewed = true }
                    }
                    self.bf[i].shapes.push(s);
                    // (301.5c: an Equipment that is a creature can't equip one)
                    if bits & CREATURE != 0 && self.def(self.bf[i].card).r.equip.as_ref().is_some_and(|q| q.aura.is_none() && q.reconfigure.is_none()) { self.bf[i].attached = 0 }
                }
            }
            Fx::TakeOver { f } => {
                let to = |g: &Game| {
                    let w = g.weights(me);
                    (0..g.bf.len()).filter(|&i| g.worth_keeping(i, me) && g.targetable(i, me) && g.fits_at(f, i, me, c.src.id) && !c.used.contains(&g.bf[i].id))
                        .max_by(|&a, &b| { let v = |i: usize| (1.0 + w[g.side(i) as usize]) * g.perm_value(i); v(a).total_cmp(&v(b)) })
                };
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.targetable(i, me) && g.fits_at(f, i, me, c.src.id) && !c.used.contains(&g.bf[i].id)).collect::<Vec<_>>();
                let given = self.force.take_if(|t| *t & PLAYER == 0).and_then(|t| self.idx(t));
                let Some(i) = given.or_else(|| self.choose_perm(me, "Gain control of which #?", Some(c.src.card), false, of, to)) else { self.pl[me as usize].no_target = true; return };
                c.used.push(self.bf[i].id);
                if self.side(i) == me { c.it = self.view(i); return }
                let Some(i) = self.aim_theft(i, me, false) else { self.pl[me as usize].no_target = true; return };
                self.take_control(i, me);
                c.it = self.view(i);
            }
            Fx::Flip { win, lose } => {
                let won = self.rng.below(2) == 0;
                say!(self, "    {} the flip", if won { "wins" } else { "loses" });
                self.run(if won { win } else { lose }, c);
            }
            Fx::Roll { sides, of, plus } => {
                let n = self.die(me, *sides);
                say!(self, "    rolls {n} (d{sides})");
                c.n = n;
                if self.any.leaders { self.rolled(me, n) }
                // --- named3
                let n = n + plus.as_ref().map_or(0, |k| self.num(k, c));
                if let Some((_, fx)) = of.iter().rev().find(|x| x.0 <= n) { self.run(fx, c) }
            }
            Fx::Experience { n } => { let n = self.num(n, c); let n = self.swells(me, me, n); self.pl[me as usize].experience += n; if self.any.puts { self.puts_on(me, n) } }
            Fx::Sight { n, f, take, to, tapped, rest, attacking } => {
                let n = self.num(n, c);
                let mut seen: Vec<CardId> = (0..n).filter_map(|_| self.pop_top(me)).collect();
                let f = &*f.at(c.x);
                // ("put all land cards" and "put one of those cards" leave no choice but which)
                let free = self.is_human(me) && (self.optional(c, "put") || self.optional(c, "reveal") || self.optional(c, "choose") || self.rules_text(c.src.card).contains("any number"));
                for _ in 0..(*take).min(n) {
                    let ok = |g: &Game, k: CardId| g.fits(f, &g.card_view(k, me), me, 0);
                    let title = if *to == To::Battlefield { "Put which of these cards onto the battlefield?" } else { "Take which of these cards?" };
                    let best = |g: &Game| (0..seen.len()).filter(|&k| ok(g, seen[k])).max_by(|&a, &b| {
                        let v = |k: usize| if *to == To::Hand { g.want(me, seen[k]) } else { let d = g.def(seen[k]); d.mv as f32 + 0.1 * g.card_worth(seen[k]) + if d.types & LAND != 0 { g.color_gain(me, d.r.mana.iter().fold(0, |k, a| k | g.makes(me, a))) } else { 0.0 } };
                        v(a).total_cmp(&v(b))
                    });
                    let Some(k) = self.choose_seen(me, title, Some(c.src.card), free, &seen, ok, best) else { break };
                    let card = seen.remove(k);
                    say!(self, "    finds {}", self.def(card).name);
                    if *to == To::Hand { self.pl[me as usize].hand.push(card); continue }
                    self.place = Some(Place::Library);
                    let id = self.enter(card, me, me, 0, *tapped, false, attacking.then_some(c.that));
                    if let Some(i) = self.idx(id) { c.it = self.view(i) }
                }
                match rest {
                    Pile::Hand => self.pl[me as usize].hand.extend(seen),
                    Pile::Bottom => self.to_bottom(me, seen),
                    Pile::Graveyard => for k in seen { self.to_gy(me, k) },
                    Pile::Exile => self.pl[me as usize].gone.extend(seen),
                }
            }
            Fx::Revive { f, n, whose, tapped, haste, counters, until, may, attacking, not_src, fleeting } => {
                let that = c.that;
                let mut any = false;
                for _ in 0..self.num(n, c) {
                    let of: Vec<u8> = if matches!(whose, Sel::You) { vec![me] } else { self.players(whose, c) };
                    let mut all: Vec<(u8, CardId)> = of.iter().flat_map(|&q| self.pl[q as usize].gy.iter().map(move |&k| (q, k))).filter(|&(q, k)| !(*not_src && k == c.src.real && q == c.src.owner && self.lies_alone(&c.src, q)) && self.fits(f, &View { ctrl: q, ..self.card_view(k, q) }, me, u32::MAX)).collect();
                    all.sort_by(|a, b| self.card_worth(b.1).total_cmp(&self.card_worth(a.1)).then(a.cmp(b)));
                    all.dedup();
                    if !self.is_human(me) { all.truncate(6) }
                    if all.is_empty() { break }
                    let go = |g: &mut Game, k: usize| -> u32 {
                        let Some(&(q, card)) = all.get(k) else { return 0 };
                        let Some(at) = g.pl[q as usize].gy.iter().position(|&x| x == card) else { return 0 };
                        g.pl[q as usize].gy.remove(at);
                        say!(g, "    returns {} to the battlefield", g.def(card).name);
                        g.place = Some(Place::Graveyard);
                        let id = g.enter(card, q, me, 0, *tapped || *attacking, *haste, attacking.then_some(that));
                        if let Some(i) = g.idx(id) {
                            if *counters != 0 { g.add_counters(i, *counters) }
                            g.bf[i].until = *until;
                            // --- staples
                            if *fleeting { g.bf[i].unearthed = true }
                        }
                        id
                    };
                    let k = self.ask_by(me, "Return which card to the battlefield?", Some(c.src.card), all.len() + *may as usize, |_, k| or_none(all.get(k).map(|x| Pick::Card(x.1))),
                        |g| if g.depth > 0 { 0 } else { g.try_each(me, all.len() + *may as usize, |g, k| { go(g, k); }) });
                    if k >= all.len() { break }
                    let id = go(self, k);
                    if let Some(i) = self.idx(id) { (c.it, any) = (self.view(i), true) }
                }
                // (nothing returned: the rest isn't about the source)
                if !any { c.it = self.nothing(c.it); if !*may { self.pl[me as usize].no_target = true } }
            }
            Fx::KeepFor { cost } => {
                let Some(i) = self.idx(c.src.id) else { return };
                let (land, pays) = (self.bf[i].types & LAND != 0, self.can_pay(me, cost, None, self.bf[i].id));
                let id = c.src.id;
                let go = |g: &mut Game, k: usize| if k == 0 && pays { say!(g, "    {} pays {}", g.name(me), cost.mv()); g.pay(me, cost, None, id); } else if let Some(i) = g.idx(id) {
                    say!(g, "    {} sacrifices {}", g.name(me), g.def(g.bf[i].card).name);
                    g.leave(i, How::Sacrifice);
                };
                if !pays { return go(self, 1) }
                let title = self.titled(me, || format!("Pay {} to keep it?", cost_text(cost)));
                let k = self.ask_by(me, &title, Some(c.src.card), 2, |_, k| yes_no(k), |g| if land { 0 } else { g.try_each(me, 2, go) });
                go(self, k);
            }
            Fx::Times { n, fx } => for _ in 0..self.num(n, c).min(60) {
                self.run(fx, c);
                if self.over { return }
            },
            Fx::Watch { fx } => {
                let count = |g: &Game| [g.bf.len() as i32, g.pl.iter().map(|q| q.hand.len() as i32).sum(), g.pl.iter().map(|q| q.gy.len() as i32).sum(), g.pl.iter().map(|q| q.library.len() as i32).sum()];
                let (was, dead) = (count(self), self.deaths);
                self.run(fx, c);
                let is = count(self);
                self.slain = self.deaths - dead;
                self.done = (0..4).map(|k| (is[k] - was[k]).abs()).max().unwrap_or(0);
            }
            Fx::FlipOver { name, owners } => {
                let Some(i) = self.idx(c.src.id) else { return };
                // (712.14a: of a merged permanent only the card that has another face comes back, the others stay in exile)
                let turns = |c: CardId| crate::db::effects(&self.def(c).r).into_iter().flatten().any(|f| matches!(f, Fx::FlipOver { name: n, .. } if n == name));
                let (card, owner) = (self.bf[i].cards().into_iter().find(|&c| turns(c)).unwrap_or(self.bf[i].real()), self.bf[i].owner);
                let gone = self.def(card).token || self.bf[i].copy || self.bf[i].myriad || self.bf[i].unearthed;
                let boss = self.is_commander(&self.bf[i]);
                say!(self, "    {} becomes {name}", self.def(card).name);
                self.leave(i, How::Exile);
                if gone { return }
                if boss { self.call_out(owner, card); } else if let Some(k) = self.pl[owner as usize].gone.iter().rposition(|&x| x == card) { self.pl[owner as usize].gone.remove(k); } else { return }
                // (the back that returns with its front has none behind it)
                let new = self.db.index[name];
                if new != card { self.back_of = Some(card) }
                self.enter(new, owner, if *owners { owner } else { me }, 0, false, false, None);
            }
            Fx::Foretell => {} // in `act`
            Fx::CastFreely { f, from, mv } => {
                let most = mv.as_ref().map_or(99, |n| self.num(n, c));
                if from == "command" {
                    // (the tax is part of the cost that isn't paid)
                    let all: Vec<CardId> = self.at_home(me).map(|x| x.1).filter(|&k| self.def(k).mv <= most && self.fits(f, &self.card_view(k, me), me, 0) && self.castable_free(me, k)).collect();
                    let go = |g: &mut Game, k: usize| if let Some(&card) = all.get(k) { if g.call_out(me, card) { let t = if g.deck(me).partner == Some(card) { &mut g.pl[me as usize].partner_tax } else { &mut g.pl[me as usize].tax }; *t += 2; g.cast_free(me, card, me, After::Exile, false, false) } };
                    if all.is_empty() { return }
                    let k = self.ask_each(me, "Cast your commander without paying its mana cost?", Some(c.src.card), all.len() + 1, |_, k| or_none(all.get(k).map(|&x| Pick::Card(x))), go);
                    return go(self, k);
                }
                let gy = &self.pl[me as usize].gy;
                let mut all: Vec<(CardId, u8)> = gy.iter().filter(|&&k| self.def(k).mv <= most && self.fits(f, &self.card_view(k, me), me, 0)).map(|&k| (k, me)).collect();
                all.sort();
                all.dedup();
                // (taken out first, so that a trial doesn't see it in both places)
                for x in &all { let g = &mut self.pl[me as usize].gy; let k = g.iter().position(|y| *y == x.0).unwrap(); g.remove(k); }
                self.place = Some(Place::Graveyard);
                self.cast_one(me, &mut all, 99, After::Exile);
                self.place = None;
                self.pl[me as usize].gy.extend(all.into_iter().map(|x| x.0));
            }
            Fx::Graft => {
                let (src, it) = (c.src.id, c.it.id);
                let (Some(i), Some(j)) = (self.idx(src), self.idx(it)) else { return };
                if self.bf[i].counters <= 0 { return }
                let go = |g: &mut Game, k: usize| if let (1, Some(i), Some(j)) = (k, g.idx(src), g.idx(it)) { g.bf[i].counters -= 1; g.add_counters(j, 1) };
                let title = self.titled(me, || format!("Move a +1/+1 counter onto {}?", self.def(self.bf[j].card).name));
                let k = self.ask_each(me, &title, Some(c.src.card), 2, |_, k| no_yes(k), go);
                go(self, k);
            }
            _ => unreachable!(),
        }
    }
}
#[cfg(test)]
impl Game {
    /// Player 0's Aura on this creature.
    pub fn aura_on(&mut self, name: &str, id: u32) {
        self.aura_to = Some(id);
        self.enter(self.db.index[name], 0, 0, 0, false, false, None);
        self.drop_triggers();
        self.refresh();
    }
}
