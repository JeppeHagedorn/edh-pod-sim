//! Cards by name, another round: spells cast from any zone for nothing, for their cost or for life (`Fx::CastFrom`), creatures that deal damage equal to their power, votes, and effects of a
//! card or two. What it remembers is `Six` (`named.six`, src/named.rs); the entries are in data/cards/common.json, the tests in src/tests/named6.rs. A child module of game.rs.
use super::*;
use crate::human::{no_yes, or_none, yes_no, Pick};
use crate::say;

/// What these rules remember.
#[derive(Clone, Default)]
pub(crate) struct Six {
    /// permanents that have come back as their other face in this game ("if you do")
    pub(super) flips: i32,
    /// what the spell that is being cast costs, by the effect that lets it be cast
    pub(super) price: std::cell::Cell<Option<Cost>>,
    /// cards in exile that come back: card, owner, what ends it
    pub(super) held: Vec<(CardId, u8, Until6)>,
    /// permanents that are phased out until a permanent leaves: that one, the first of those
    sealed: Vec<(u32, u32)>,
    /// who was the monarch at the last look
    crown: Option<u8>,
    /// upkeeps to come after this combat
    upkeeps: (u8, i32),
    /// the card names chosen for permanents
    names: Vec<(u32, CardId)>,
    pub(super) deeds: deeds::Deeds,
    /// the spell that is countered next goes into exile, and this player may cast it
    pub(super) takes: Option<u8>,
    /// the copy of this card that is being cast becomes a token
    pub(super) mint: Option<CardId>,
}
/// An opponent of this player becomes the monarch / this permanent leaves.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Until6 { Crown(u8), Leaves(u32), /** ... and it comes back tapped */ Tapped(u32) }
/// (`Phased::ctrl`) nobody's untap step brings it back.
const SEALED: u8 = 250;

/// A card, whose it is, and the zone it lies in (None: in hand).
type Lying = (CardId, u8, Option<Place>);

impl Game {
    // ---- turns
    pub(super) fn named6_turn(&mut self) { self.deeds_turn(); self.named.six.upkeeps = (0, 0) }
    /// Whatever these rules wait for, looked at whenever triggers are settled.
    pub(super) fn six_settles(&mut self) {
        self.deeds_settle();
        if self.named.six.crown != self.monarch {
            self.named.six.crown = self.monarch;
            if let Some(q) = self.monarch { self.unlock(|u| matches!(u, Until6::Crown(p) if *p != q)) }
        }
        if !self.named.six.held.is_empty() {
            let there: Vec<u32> = self.bf.iter().map(|m| m.id).chain(self.phased.iter().flat_map(|x| x.perms.iter().map(|m| m.id))).collect();
            self.unlock(|u| matches!(u, Until6::Leaves(id) | Until6::Tapped(id) if !there.contains(id)));
        }
        if !self.named.six.sealed.is_empty() {
            let there: Vec<u32> = self.bf.iter().map(|m| m.id).chain(self.phased.iter().flat_map(|x| x.perms.iter().map(|m| m.id))).collect();
            let (over, stay): (Vec<_>, Vec<_>) = std::mem::take(&mut self.named.six.sealed).into_iter().partition(|x| !there.contains(&x.0));
            self.named.six.sealed = stay;
            for (_, id) in over { self.unsealed(id) }
        }
    }
    fn unlock(&mut self, over: impl Fn(&Until6) -> bool) {
        let (go, stay): (Vec<_>, Vec<_>) = std::mem::take(&mut self.named.six.held).into_iter().partition(|x| over(&x.2));
        self.named.six.held = stay;
        for (card, q, u) in go {
            if !self.pl[q as usize].alive { continue }
            // (a commander may have gone to the command zone, and stays there)
            let Some(k) = self.pl[q as usize].gone.iter().rposition(|&x| x == card) else { continue };
            self.pl[q as usize].gone.remove(k);
            say!(self, "    {} returns", self.def(card).name);
            self.place = Some(Place::Exile);
            self.enter(card, q, q, 0, matches!(u, Until6::Tapped(_)), false, None);
        }
    }
    /// It phases in, tapped.
    fn unsealed(&mut self, id: u32) {
        let Some(k) = self.phased.iter().position(|x| x.ctrl == SEALED && x.perms.iter().any(|m| m.id == id)) else { return };
        for mut m in self.phased.remove(k).perms {
            if !self.pl[m.owner as usize].alive || !self.pl[m.ctrl as usize].alive { continue }
            if m.id == id { m.tapped = true; say!(self, "    {} phases in", self.def(m.card).name) }
            self.bf.push(m);
        }
        self.refresh();
    }
    /// The upkeeps that follow a combat.
    pub(crate) fn later_upkeeps(&mut self) {
        let (p, n) = std::mem::take(&mut self.named.six.upkeeps);
        for _ in 0..n.min(if self.depth > 0 { 1 } else { 12 }) {
            if self.over || !self.pl[p as usize].alive { return }
            say!(self, "  another upkeep");
            let v = self.plain_view(self.deck(p).commander, p);
            self.emit(Ev::Upkeep, v, p);
            self.emit(Ev::AnyUpkeep, v, p);
            self.settle();
            if self.named.four.initiative == Some(p) { self.initiative_upkeep(p) }
            self.upkeep_costs(p);
            self.tick_suspended();
            self.settle();
            self.empty_pools();
        }
    }

    // ---- what is looked for
    /// "It" had to attack in this combat: it is goaded, or something says so.
    pub(super) fn six_cond(&self, k: &Cond, c: &Ctx) -> bool {
        match k {
            Cond::Tossed(f) => self.tossed.is_some_and(|k| self.fits(f, &self.card_view(k, c.ctrl), c.ctrl, 0)),
            Cond::InCombat => self.phase == Phase::Combat,
            Cond::ItIsHome => c.it.commander && self.at_home(c.it.owner).any(|x| x.1 == c.it.real),
            Cond::ExtraNow => self.named.six.deeds.extra,
            Cond::TopPlots => self.pl[c.ctrl as usize].library.last().is_some_and(|&k| self.def(k).types & LAND == 0 && self.def(k).cost.x == 0 && self.can_pay(c.ctrl, &self.def(k).cost, None, 0)),
            Cond::Forced => self.idx(c.it.id).is_some_and(|i| self.bf[i].goaded != 0 || self.bf[i].kw & MUST_ATTACK != 0),
            _ => unreachable!(),
        }
    }
    /// p may pay for this spell with mana as though it were of any colour.
    pub(super) fn dyed_for(&self, p: u8, v: &View) -> bool {
        self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.dyes_for.as_ref().is_some_and(|f| self.fits(f, v, p, m.id)))
    }
    /// A planeswalker was dealt damage by a creature with deathtouch: is there somebody for whom that destroys it?
    pub(super) fn stung_walker(&mut self, i: usize, src: &View) {
        if src.types & CREATURE == 0 || src.kw & DEATHTOUCH == 0 || is_battle(self.bf[i].types) { return }
        let Some(k) = self.bf.iter().position(|m| m.ctrl == src.ctrl && !m.blank && self.def(m.card).r.walker_bane) else { return };
        say!(self, "    {} is destroyed ({})", self.def(self.bf[i].card).name, self.def(self.bf[k].card).name);
        self.bf[i].charge = self.bf[i].charge.min(0);
    }

    /// Dying doesn't make anything trigger (Hushbringer): the death itself, and that it leaves and lies in a graveyard.
    pub(super) fn hushed_death(&self, ev: Ev, it: &View) -> bool {
        it.types & CREATURE != 0 && (matches!(ev, Ev::Die | Ev::DieSelf | Ev::DieWaned) || matches!(ev, Ev::Leave | Ev::Grave | Ev::GraveSelf) && self.last_dead == it.id) && self.bf.iter().any(|m| !m.blank && self.def(m.card).r.quiet_deaths)
    }
    /// The opponent who draws one of the cards that p would draw, and p no more than one.
    pub(super) fn collects(&self, p: u8) -> Option<u8> { self.bf.iter().find(|m| m.ctrl != p && !m.blank && self.def(m.card).r.splits_draws).map(|m| m.ctrl) }
    pub(super) fn cant_wane(&self, i: usize) -> bool { self.bf.iter().any(|m| m.ctrl == self.bf[i].ctrl && !m.blank && self.def(m.card).r.no_wane.as_ref().is_some_and(|f| self.fits_at(f, i, m.ctrl, m.id))) }
    pub(super) fn lives_on(&self, p: u8) -> bool { self.bf.iter().any(|m| m.ctrl == p && !m.blank && self.def(m.card).r.lives_on.as_ref().is_some_and(|k| self.cond(k, &self.ctx(p, self.view(self.idx(m.id).unwrap()))))) }
    /// Damage is poison to q now.
    pub(super) fn rotting(&self, q: u8) -> bool { self.pl[q as usize].life <= 0 && self.has(q, |r| r.rots) }
    /// p would lose the game: something of p's is exiled instead.
    pub(super) fn throned(&mut self, p: u8) -> bool {
        let Some(i) = self.bf.iter().position(|m| m.ctrl == p && !m.blank && self.def(m.card).r.throne) else { return false };
        say!(self, "    {} is exiled, and {} has 1 life", self.def(self.bf[i].card).name, self.name(p));
        self.leave(i, How::Exile);
        (self.pl[p as usize].life, self.pl[p as usize].beaten) = (1, false);
        true
    }
    /// The basic land type that a land has instead of its own: by what has been there for the shortest time.
    pub(super) fn repaint(&self, i: usize, types: u8) -> u128 {
        let v = View { types, ..self.view(i) };
        let by = self.bf.iter().filter(|m| { let r = &self.def(m.card).r; r.reddens.as_ref().or(r.soaks.as_ref()).is_some_and(|f| self.fits(f, &v, m.ctrl, m.id)) }).max_by_key(|m| m.id);
        if by.is_some_and(|m| self.def(m.card).r.soaks.is_some()) { self.db.island } else { self.db.mountain }
    }
    /// What takes abilities from others: whose it is, its id, the rule.
    pub(super) fn faders(&mut self) -> Vec<(u8, u32, &'static (Filter, [i32; 2]))> {
        if !self.any.named { return vec![] }
        let by: Vec<(u8, u32, &'static (Filter, [i32; 2]))> = self.bf.iter().filter(|m| !m.blank).filter_map(|m| self.def(m.card).r.fades.as_ref().map(|f| (m.ctrl, m.id, f))).collect();
        // (what others gave before that is gone as well)
        for &(p, id, f) in &by { let at = self.since(id); for i in 0..self.bf.len() { if self.bf[i].types & CREATURE != 0 && self.fits_at(&f.0, i, p, id) { self.cuts.push((i, at, id)) } } }
        by
    }
    /// The base power and toughness of the permanent at i if it has lost its abilities to one of these.
    pub(super) fn faded(&self, i: usize, by: &[(u8, u32, &'static (Filter, [i32; 2]))]) -> Option<[i32; 2]> {
        by.iter().rev().find(|(p, id, f)| self.fits_at(&f.0, i, *p, *id)).map(|x| x.2.1)
    }
    /// p's spells cost more for each one that p has cast this turn.
    pub(super) fn damped(&self, p: u8) -> i32 { self.bf.iter().filter(|m| !m.blank && self.def(m.card).r.damps_spells).count() as i32 * self.pl[p as usize].cast_all }
    pub(super) fn damp_lands(&self) -> bool { self.bf.iter().any(|m| !m.blank && self.def(m.card).r.damps) }
    /// What cycling this card costs p in mana (None: it has no cycling).
    pub(crate) fn cycles(&self, p: u8, card: CardId) -> Option<Cost> {
        if let Some(k) = &self.def(card).r.cycle { return Some(*k) }
        if !self.any.named { return None }
        self.bf.iter().filter(|m| m.ctrl == p && !m.blank).filter_map(|m| self.def(m.card).r.lend_cycle.as_ref().filter(|(f, _)| self.fits(f, &self.card_view(card, p), p, m.id)).map(|x| x.1)).min_by_key(|k| k.mv())
    }
    /// The name chosen for something keeps the abilities of this card from being activated (`mana`: a mana ability).
    pub(crate) fn needled(&self, card: CardId, mana: bool) -> bool {
        !self.named.six.names.is_empty() && self.named.six.names.iter().any(|&(id, k)| self.def(k).called() == self.def(card).called() && self.idx(id).is_some_and(|i| !self.bf[i].blank && self.def(self.bf[i].card).r.needles.is_some_and(|all| all || !mana)))
    }
    /// The same for whatever uses an ability, wherever its card lies.
    pub(super) fn nailed(&self, p: u8, a: Action) -> bool {
        if self.named.six.names.is_empty() { return false }
        let q = &self.pl[p as usize];
        let of = match a {
            Action::Ability(id, ..) | Action::Equip(id, _) | Action::Crew(id) => self.idx(id).map(|i| self.bf[i].card),
            Action::Cycle(h) | Action::HandAbility(h, _) | Action::HandAbilityX(h, ..) => q.hand.get(h).copied(),
            Action::GyAbility(g, _) => q.gy.get(g).copied(),
            _ => None,
        };
        of.is_some_and(|k| self.needled(k, false))
    }
    /// As it enters a card name is chosen: among what can be seen, permanents and commanders.
    pub(super) fn name_a_card(&mut self, id: u32) {
        let Some(i) = self.idx(id) else { return };
        let (p, card) = (self.bf[i].ctrl, self.bf[i].card);
        let all = self.def(card).r.needles == Some(true);
        let w = self.weights(p);
        let mut of: Vec<(f32, CardId)> = vec![];
        let worth = |g: &Game, k: CardId| { let r = &g.def(k).r; let acts = r.act.iter().filter(|a| a.zone == Zone::Battlefield).count() as f32; let eq = r.equip.as_ref().is_some_and(|q| q.aura.is_none()) as i32 as f32; if acts + eq == 0.0 && !(all && !r.mana.is_empty()) { 0.0 } else { 0.5 + g.def(k).engine.max(0.5) } };
        for m in &self.bf { if m.types & LAND != 0 && self.def(m.card).types & BASIC != 0 || m.id == id { continue } let v = worth(self, m.card); of.push((if self.side_of(m) == p { -v } else { v * (0.3 + w[self.side_of(m) as usize]) }, m.card)) }
        for q in self.opps(p) { for k in self.at_home(q).map(|x| x.1).collect::<Vec<_>>() { of.push((0.5 * worth(self, k), k)) } }
        of.sort_by(|a, b| b.0.total_cmp(&a.0).then(a.1.cmp(&b.1)));
        let mut seen = vec![];
        of.retain(|x| !seen.contains(&x.1) && { seen.push(x.1); true });
        if of.is_empty() { return }
        let k = self.ask_by(p, "Choose a card name", Some(card), of.len(), |_, k| Pick::Card(of[k].1), |_| 0);
        say!(self, "    {} names {}", self.name(p), self.def(of[k].1).name);
        let there: Vec<u32> = self.bf.iter().map(|m| m.id).chain(self.phased.iter().flat_map(|x| x.perms.iter().map(|m| m.id))).collect();
        self.named.six.names.retain(|x| there.contains(&x.0));
        self.named.six.names.push((id, of[k].1));
    }
    fn side_of(&self, m: &Perm) -> u8 { self.idx(m.id).map_or(m.ctrl, |i| self.side(i)) }
    /// Creatures with power greater than this can't attack.
    pub(super) fn bridged(&mut self) {
        let of: Vec<i32> = self.bf.iter().filter(|m| !m.blank).filter_map(|m| self.def(m.card).r.bridge.as_ref().map(|n| self.num(n, &self.ctx(m.ctrl, self.view(self.idx(m.id).unwrap()))))).collect();
        let Some(&n) = of.iter().min() else { return };
        for m in self.bf.iter_mut().filter(|m| m.types & CREATURE != 0 && m.p > n) { m.kw |= CANT_ATTACK }
    }

    // ---- miracles
    /// The first card p has drawn this turn has miracle by something of p's.
    pub(super) fn lent_wonder(&mut self, p: u8, card: CardId) {
        if !self.any.named { return }
        let v = self.card_view(card, p);
        let Some(name) = self.bf.iter().filter(|m| m.ctrl == p && !m.blank).filter_map(|m| self.def(m.card).r.lend_miracle.as_ref().filter(|x| self.fits(&x.0, &v, p, m.id))).max_by_key(|x| x.1).map(|x| &x.2) else { return };
        let src = View { card: self.db.index[name], id: 0, ..v };
        self.queue.push(Pending { src, ctrl: p, idx: 0, it: v, that: p, n: 0, x: 0 });
    }
    /// The card may be cast from hand for this cost now, whatever the time.
    fn cast_for(&mut self, me: u8, card: CardId, cost: impl Fn(i32) -> Cost, xs: Vec<i32>, title: &str) {
        let at = |g: &Game| g.pl[me as usize].hand.iter().rposition(|&k| k == card);
        let Some(h) = at(self) else { return };
        if self.only_sorcery_timing(me) || !self.may_cast(me, card, None) { return }
        let was = std::mem::replace(&mut self.wondrous, true);
        let can = |g: &mut Game, x: i32| { g.named.six.price.set(Some(cost(x))); let ok = g.legal(me, Action::Cast(From::Hand(h), x)) && g.can_pay(me, &cost(x), Some(&g.card_view(card, me)), 0); g.named.six.price.set(None); ok };
        let xs: Vec<i32> = xs.into_iter().filter(|&x| can(self, x)).collect();
        let go = |g: &mut Game, k: usize| if let Some(&x) = xs.get(k) { g.named.six.price.set(Some(cost(x))); g.act(me, Action::Cast(From::Hand(h), x)); g.named.six.price.set(None) };
        if !xs.is_empty() {
            let person = self.is_human(me);
            let show = |_: &Game, k: usize| or_none(xs.get(k).map(|x| Pick::Text(if xs.len() > 1 { format!("Yes (X or mode {x})") } else { "Yes".into() })));
            let n = if person { xs.len() } else { xs.len().min(4) };
            let k = self.ask_each(me, title, Some(card), n + 1, |g, k| if k < n { show(g, k) } else { or_none(None) }, |g, k| if k < n { go(g, k) });
            if k < n { go(self, k) }
        }
        self.wondrous = was;
    }

    // ---- casting from somewhere
    /// The cards that `Fx::CastFrom` could cast now: card, owner, zone.
    fn castables(&self, me: u8, src: u32, f: &Filter, from: Zones, whose: &[u8], most: i32) -> Vec<Lying> {
        let mut all = vec![];
        for &q in whose {
            let z = &self.pl[q as usize];
            if from.0 & Zones::HAND != 0 { all.extend(z.hand.iter().map(|&k| (k, q, None))) }
            if from.0 & Zones::GRAVEYARD != 0 { all.extend(z.gy.iter().map(|&k| (k, q, Some(Place::Graveyard)))) }
        }
        if from.0 & Zones::KEPT != 0 { if let Some(i) = self.idx(src) { all.extend(self.bf[i].kept.iter().map(|x| (x.0, x.1, Some(Place::Exile)))) } }
        all.retain(|&(k, q, z)| { let d = self.def(k); d.types & LAND == 0 && d.mv <= most && self.fits(f, &self.card_view(k, q), me, 0) && (z.is_none() || self.may_cast(me, k, z)) });
        all.sort_by_key(|&(k, q, z)| (-self.def(k).mv, k, q, z.is_some()));
        all.dedup_by_key(|x| (x.0, x.1, x.2.is_some()));
        all
    }
    fn take_card(&mut self, x: Lying) -> bool {
        if x.2 == Some(Place::Exile) {
            let Some((i, k)) = self.bf.iter().enumerate().find_map(|(i, m)| Some((i, m.kept.iter().position(|e| (e.0, e.1) == (x.0, x.1))?))) else { return false };
            self.bf[i].kept.remove(k);
            return true;
        }
        let z = &mut self.pl[x.1 as usize];
        let l = if x.2.is_none() { &mut z.hand } else { &mut z.gy };
        let Some(k) = l.iter().rposition(|&c| c == x.0) else { return false };
        l.remove(k);
        true
    }
    /// One of these is cast by `me`: for nothing, for its mana cost (`pay` "mana", `any`: with mana of any colour) or for life ("life").
    fn cast_it(&mut self, me: u8, x: Lying, pay: &str, gone: bool, any: bool) -> bool {
        let (card, q, place) = x;
        if pay == "mana" {
            let Some(a) = self.paid_way(me, x, any, gone) else { return false };
            self.act(me, a);
            return true;
        }
        if !self.take_card(x) { return false }
        if pay == "life" { let n = self.def(card).mv; if n > 0 { say!(self, "    {} pays {n} life", self.name(me)); self.lose_life(me, n) } }
        self.place = place;
        let after = if gone { After::Exile } else { After::Graveyard };
        self.cast_free(me, card, q, after, place.is_none(), false);
        self.place = None;
        true
    }
    /// The card goes to where it can be cast for its cost, and how that is done; None: it can't be, and it stays where it is.
    fn paid_way(&mut self, me: u8, x: Lying, any: bool, gone: bool) -> Option<Action> {
        let (card, q, _) = x;
        let from = self.bf.iter().position(|m| x.2 == Some(Place::Exile) && m.kept.contains(&(card, q)));
        if !self.take_card(x) { return None }
        let until = self.turn;
        self.pl[me as usize].exile.push(Playable { card, until, burn: 0, free: false, owner: q, any, by: if gone { EXILED_AFTER } else { FROM_GRAVE } });
        let i = self.pl[me as usize].exile.len() - 1;
        let d = self.def(card);
        let xs: Vec<i32> = if d.cost.x > 0 { (0..=12).rev().collect() } else { vec![d.plain_x(), 0, 1] };
        let best = xs.into_iter().map(|x| Action::Cast(From::Exile(i), x)).find(|&a| self.legal(me, a));
        if best.is_none() { self.pl[me as usize].exile.pop(); if let Some(i) = from { self.bf[i].kept.push((card, q)); return best } let z = &mut self.pl[q as usize]; if x.2.is_none() { z.hand.push(card) } else { z.gy.push(card) } }
        best
    }
    fn cast_from(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let Fx::CastFrom { f, from, whose, mv, pay, aim, gone, all, any, fx: then, other } = fx else { return };
        let (me, about) = (c.ctrl, Some(c.src.card));
        let mut cast = false;
        for _ in 0..if *all { 40 } else { 1 } {
            let most = mv.as_ref().map_or(999, |n| self.num(n, c));
            let who = self.players(whose, c);
            let mut of = self.castables(me, c.src.id, f, *from, &who, most);
            let life = self.pl[me as usize].life;
            of.retain(|&x| match &pay[..] {
                "mana" => self.probe().paid_way(me, x, *any, *gone).is_some(),
                "life" => self.castable_free(me, x.0) && self.def(x.0).mv < life && !self.named.no_loss && (self.def(x.0).mv == 0 || self.pl[me as usize].fixed.is_none()),
                _ => self.castable_free(me, x.0),
            });
            if !self.is_human(me) { of.truncate(6) }
            if of.is_empty() || self.over || !self.pl[me as usize].alive { break }
            let several = who.len() > 1 || from.0.count_ones() > 1;
            let show = |g: &Game, k: usize| or_none(of.get(k).map(|&(k, q, z)| {
                if z.is_none() && q == me { return Pick::Hand(k) }
                let p = Pick::Card(k);
                if several { p.with(if q == me { "your graveyard".into() } else { format!("{}'s graveyard", g.name(q)) }) } else { p }
            }));
            let title = match &pay[..] { "mana" => "Cast which card?", "life" => "Cast which card for life equal to its mana value?", _ => "Cast which card without paying its mana cost?" };
            // (a trial within trials: the dearest one)
            let k = if self.depth >= 2 { 0 } else { self.ask_each(me, title, about, of.len() + 1, show, |g, k| if let Some(&x) = of.get(k) { g.cast_it(me, x, pay, *gone, *any); }) };
            let Some(&x) = of.get(k) else { break };
            if *aim && x.1 != me { self.crime(me) }
            if !self.cast_it(me, x, pay, *gone, *any) { break }
            cast = true;
            self.settle();
        }
        self.run(if cast { then } else { other }, c);
    }

    // ---- effects
    pub(super) fn apply_named6(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let (me, about) = (c.ctrl, Some(c.src.card));
        match fx {
            Fx::CastFrom { .. } => self.cast_from(fx, c),
            Fx::BiteWith { own, f, times } => {
                let times = self.num(times, c);
                let mine: Vec<u32> = (0..self.bf.len()).filter(|&i| self.targetable(i, me) && self.fits_at(own, i, me, c.src.id)).map(|i| self.bf[i].id).collect();
                let at = Ctx { used: vec![], ..Game::again(c) };
                let second = |g: &Game, a: u32| (0..g.bf.len()).filter(|&j| g.bf[j].id != a && g.targetable(j, me) && g.fits_at(f, j, me, at.src.id)).map(|j| g.bf[j].id).collect::<Vec<_>>();
                // (the pairs with which most goes: each target by the least creature that is enough)
                let w = self.weights(me);
                let mut few: Vec<(f32, u32, u32)> = vec![];
                for &a in &mine {
                    let m = &self.bf[self.idx(a).unwrap()];
                    let n = m.p.max(0) * times;
                    if n == 0 { continue }
                    for b in second(self, a) {
                        let j = self.idx(b).unwrap();
                        let t = &self.bf[j];
                        let need = if t.types & CREATURE == 0 { t.charge } else if m.kw & DEATHTOUCH != 0 { 1 } else { t.t - t.dmg };
                        let dies = (t.types & CREATURE == 0 || t.kw & INDESTRUCTIBLE == 0) && n >= need;
                        let v = if dies { self.riddance(j, me, &w) } else { 0.0 } + if self.unwanted(j, me) { 0.01 } else { -50.0 } - 0.01 * m.p as f32;
                        few.push((v, a, b));
                    }
                }
                few.sort_by(|a, b| b.0.total_cmp(&a.0));
                few.truncate(if self.depth > 0 { 1 } else { 5 });
                let few: Vec<(u32, u32)> = few.into_iter().filter(|x| x.0 > -40.0).map(|x| (x.1, x.2)).collect();
                if mine.iter().all(|&a| second(self, a).is_empty()) || few.is_empty() && !self.is_human(me) { self.pl[me as usize].no_target = true; return }
                let few = if few.is_empty() { mine.iter().filter_map(|&a| second(self, a).first().map(|&b| (a, b))).take(1).collect() } else { few };
                let go = |g: &mut Game, (a, b): (u32, u32)| {
                    let Some(i) = g.idx(a).and_then(|i| g.targeted(i, me)) else { return };
                    let v = g.view(i);
                    if let Some(j) = g.idx(b).and_then(|j| g.targeted(j, me)) {
                        say!(g, "    {} deals {} damage to {}", g.def(v.card).name, v.p.max(0) * times, g.def(g.bf[j].card).name);
                        g.dmg_perm(j, v.p.max(0) * times, &v);
                    }
                };
                let firsts: Vec<u32> = mine.iter().copied().filter(|&a| !second(self, a).is_empty()).collect();
                let Some(x) = self.ask_pair(me, ["Which # deals the damage?", "Damage to which #?"], about, &few, firsts, second, go) else { return };
                self.excess = 0;
                go(self, x);
                c.used.extend([x.0, x.1]);
            }
            Fx::Loses { kw, to } => for id in self.aim_perms(None, "Which # loses it?", to, c) { if let Some(i) = self.idx(id) { self.bf[i].lost |= kw.0 } },
            Fx::Magicite => {
                let mut of: Vec<CardId> = self.moved.iter().filter(|v| v.types & CREATURE != 0 && v.real != NO_CARD).map(|v| v.real).collect();
                of.sort_by(|&a, &b| self.field_worth(b).total_cmp(&self.field_worth(a)).then(a.cmp(&b)));
                of.dedup();
                // (only its abilities count: it is no creature any more)
                let worth = |g: &Game, k: usize| { let d = g.def(of[k]); d.engine + 0.1 * d.r.trig.iter().filter(|t| t.on == Ev::EnterSelf).count() as f32 * d.mv as f32 };
                let Some(k) = self.choose_card(me, "Create an artifact that is a copy of which #?", about, true, &of, |g| (0..of.len()).max_by(|&a, &b| worth(g, a).total_cmp(&worth(g, b)))) else { return };
                let shape = blocks::Shape { types: ARTIFACT, only: true, lasting: true, copied: true, ..Default::default() };
                (self.garb, self.token_copy) = (Some(Box::new(events::Garb { shapes: vec![shape], ..Default::default() })), Some(None));
                say!(self, "    {} creates an artifact copy of {}", self.name(me), self.def(of[k]).name);
                self.enter(of[k], me, me, 0, false, false, None);
                self.refresh();
            }
            Fx::AirbendIt => {
                let Some(i) = self.idx(c.it.id) else { return };
                let title = self.titled(me, || format!("Airbend {}?", self.def(self.bf[i].card).name));
                // (what it is about to lose anyway, or what does something as it enters again)
                let save = self.dying.contains(&c.it.id) || self.doomed.contains(&c.it.id) || c.that != me && self.side(i) == me;
                if self.choose_may(me, &title, about, |_| save) { if let Some(i) = self.idx(c.it.id) { self.airbent(i) } }
            }
            Fx::Needle { n, f } => {
                let n = self.num(n, c);
                let mut of: Vec<(f32, Pick)> = self.open_players(me, true).into_iter().filter(|&q| self.pl[q as usize].dmg_turn > 0).map(|q| (if q == me { -99.0 } else if self.pl[q as usize].life <= n { 99.0 } else { 0.3 * self.weights(me)[q as usize] }, Pick::Player(q))).collect();
                let w = self.weights(me);
                for i in 0..self.bf.len() {
                    let m = &self.bf[i];
                    if m.types & (CREATURE | PLANESWALKER) == 0 || !self.fits_at(f, i, me, c.src.id) || !self.targetable(i, me) { continue }
                    let dies = if m.types & CREATURE != 0 { m.kw & INDESTRUCTIBLE == 0 && m.t - m.dmg <= n } else { m.charge <= n };
                    of.push((if !self.unwanted(i, me) { -50.0 } else if dies { self.riddance(i, me, &w) } else { 0.0 }, Pick::Perm(m.id)));
                }
                if of.is_empty() { self.pl[me as usize].no_target = true; return }
                of.sort_by(|a, b| b.0.total_cmp(&a.0));
                let k = self.ask_by(me, &format!("{n} damage to which target?"), about, of.len(), |_, k| of[k].1.clone(), |_| 0);
                match of[k].1 {
                    Pick::Player(q) => { if q != me { self.crime(me) } say!(self, "    {n} damage to {}", self.name(q)); self.dmg_player(q, n, &c.src, false) }
                    Pick::Perm(id) => if let Some(i) = self.idx(id).and_then(|i| self.targeted(i, me)) { say!(self, "    {n} damage to {}", self.def(self.bf[i].card).name); self.dmg_perm(i, n, &c.src) },
                    _ => {}
                }
            }
            Fx::EnergyOr { n, fx } => {
                let have = self.pl[me as usize].energy >= *n;
                let at = Ctx { used: vec![], ..Game::again(c) };
                let go = |g: &mut Game, k: usize| if k == 1 { g.pl[me as usize].energy -= n; g.pl[me as usize].energy_paid += n } else { g.run(fx, &mut Game::again(&at)) };
                let k = if have { self.ask_each(me, &format!("Pay {n} energy?"), about, 2, |_, k| no_yes(k), go) } else { 0 };
                if k == 1 { say!(self, "    {} pays {n} energy", self.name(me)) }
                go(self, k);
            }
            Fx::SacItOr { fx } => {
                let Some(i) = self.idx(c.it.id) else { return };
                let (id, q) = (c.it.id, self.bf[i].ctrl);
                let at = Ctx { used: vec![], ..Game::again(c) };
                let go = |g: &mut Game, k: usize| if let Some(i) = g.idx(id) { if k != 0 || !g.sacrificed(i) { g.run(fx, &mut Game::again(&at)) } };
                let title = self.titled(q, || format!("Sacrifice {}? If not: {}", self.def(self.bf[i].card).name, self.words(fx)));
                let k = if self.sacrificable(i) { self.ask_each(q, &title, about, 2, |_, k| yes_no(k), go) } else { 1 };
                go(self, k);
            }
            Fx::Partition => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].types & LAND == 0 && g.targetable(i, me)).collect::<Vec<_>>();
                let w = self.weights(me);
                // (somebody else's best; or one of its own that would be lost)
                let worth = |g: &Game, i: usize| if g.side(i) == me { if g.dying.contains(&g.bf[i].id) || g.doomed.contains(&g.bf[i].id) { 2.0 + g.perm_value(i) } else { -g.perm_value(i) } } else { g.riddance(i, me, &w) * if g.view(i).token { 1.5 } else { 1.0 } };
                let Some(i) = self.choose_perm(me, "Exile which #? (Its owner may play it.)", about, false, of, |g| of(g).into_iter().max_by(|&a, &b| worth(g, a).total_cmp(&worth(g, b)))) else { self.pl[me as usize].no_target = true; return };
                if !self.is_human(me) && worth(self, i) < 0.0 { self.pl[me as usize].no_target = true; return }
                let Some(i) = self.targeted(i, me) else { return };
                let (id, card, q, token) = (self.bf[i].id, self.bf[i].real(), self.bf[i].owner, self.view(i).token);
                say!(self, "    {} is exiled", self.def(self.bf[i].card).name);
                self.leave(i, How::Exile);
                if token || card == NO_CARD || self.idx(id).is_some() { return }
                for k in self.parts(card) {
                    let l = &mut self.pl[q as usize].gone;
                    let Some(n) = l.iter().rposition(|&x| x == k) else { continue };
                    l.remove(n);
                    self.pl[q as usize].exile.push(Playable { card: k, until: u32::MAX, burn: 0, free: false, owner: q, any: false, by: if q == me { 0 } else { names4::IMPOUNDED } });
                }
            }
            Fx::CoinEach { f } => {
                let ids: Vec<u32> = (0..self.bf.len()).filter(|&i| self.fits_at(f, i, me, c.src.id)).map(|i| self.bf[i].id).collect();
                // (in a trial every second one, the least first)
                let gone: Vec<u32> = ids.into_iter().filter(|_| self.rng.below(2) == 0).collect();
                say!(self, "    {} coins come up tails", gone.len());
                self.leave_together(&gone, How::Destroy);
            }
            Fx::Vote { of, more } => self.vote(of, *more, c),
            Fx::Jail { f } => if let Some((card, q)) = self.locked_up(f, c) { self.named.six.crown = self.monarch; self.named.six.held.push((card, q, Until6::Crown(me))) },
            Fx::Tether { f, to } => {
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.fits_at(to, i, me, c.src.id) && g.targetable(i, me)).collect::<Vec<_>>();
                // (what is hardest to lose: a land that is an enchantment as well, else the dearest)
                let Some(j) = self.choose_perm(me, "Until which # leaves?", about, false, of, |g| of(g).into_iter().max_by(|&a, &b| g.perm_value(b).total_cmp(&g.perm_value(a)))) else { self.pl[me as usize].no_target = true; return };
                let Some(j) = self.targeted(j, me) else { return };
                let id = self.bf[j].id;
                if let Some((card, q)) = self.locked_up(f, c) { self.named.six.held.push((card, q, Until6::Leaves(id))) }
            }
            Fx::Seal6 { f } => {
                if self.idx(c.src.id).is_none() { return }
                let w = self.weights(me);
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.fits_at(f, i, me, c.src.id) && g.targetable(i, me)).collect::<Vec<_>>();
                let Some(i) = self.choose_perm(me, "Which # phases out?", about, false, of, |g| of(g).into_iter().max_by(|&a, &b| { let v = |i: usize| if g.unwanted(i, me) { g.riddance(i, me, &w) } else { -g.perm_value(i) }; v(a).total_cmp(&v(b)) })) else { self.pl[me as usize].no_target = true; return };
                let Some(i) = self.targeted(i, me) else { return };
                let id = self.bf[i].id;
                self.phase_out(id);
                if let Some(x) = self.phased.last_mut().filter(|x| x.perms.iter().any(|m| m.id == id)) { (x.ctrl, x.value) = (SEALED, 0.0); self.named.six.sealed.push((c.src.id, id)) }
                self.refresh();
            }
            Fx::Upkeeps { n } => { let n = self.num(n, c); if n > 0 { say!(self, "    {} gets {n} additional upkeeps after this combat", self.name(me)); self.named.six.upkeeps = (me, self.named.six.upkeeps.1 + n) } }
            Fx::WonderAt => {
                let card = c.it.card;
                let v = self.card_view(card, me);
                // (as it triggered; the best there is now)
                let Some(less) = self.bf.iter().filter(|m| m.ctrl == me && !m.blank).filter_map(|m| self.def(m.card).r.lend_miracle.as_ref().filter(|x| self.fits(&x.0, &v, me, m.id))).map(|x| x.1).max() else { return };
                let own = self.def(card).cost;
                let price = move |x: i32| if less >= 99 { Cost::default() } else { Cost { g: (own.g as i32 + own.x as i32 * x.max(0) - less).max(0) as u8, x: 0, ..own } };
                let xs = if own.x > 0 { if less >= 99 { vec![0] } else { (0..=12).rev().collect() } } else { let mut v = vec![self.def(card).plain_x()]; if !v.contains(&0) { v.push(0) } if !v.contains(&1) { v.push(1) } v };
                let title = self.titled(me, || format!("Cast {} for its miracle cost?", self.def(card).name));
                self.cast_for(me, card, price, xs, &title);
            }
            Fx::WonderX { cost } => {
                let (card, k) = (c.src.card, *cost);
                let title = self.titled(me, || format!("Cast {} for its miracle cost?", self.def(card).name));
                self.cast_for(me, card, |x| Cost { g: k.g + (k.x as i32 * x).max(0) as u8, x: 0, ..k }, (1..=20).rev().collect(), &title);
            }
            Fx::Swirl => {
                let src = c.src.id;
                let go = |g: &mut Game, k: usize| {
                    let live = g.living();
                    let n = live.len();
                    let of: Vec<(u32, u8)> = (0..g.bf.len()).filter(|&i| g.bf[i].types & LAND == 0 && g.bf[i].id != src).filter_map(|i| live.iter().position(|&q| q == g.bf[i].ctrl).map(|a| (g.bf[i].id, live[if k == 0 { (a + n - 1) % n } else { (a + 1) % n }]))).collect();
                    for (id, q) in of { if let Some(i) = g.idx(id) { if g.bf[i].ctrl != q { g.take_control(i, q) } } }
                    g.refresh();
                };
                let k = self.ask_each(me, "In which direction?", about, 2, |g, k| { let live = g.living(); let a = live.iter().position(|&q| q == me).unwrap_or(0); Pick::Text(format!("{}: you get what {} has", ["Left", "Right"][k], g.name(live[if k == 0 { (a + 1) % live.len() } else { (a + live.len() - 1) % live.len() }]))) }, go);
                go(self, k);
            }
            Fx::Craft { name, f, least, any } => {
                let id = c.src.id;
                let Some(i) = self.idx(id) else { return };
                let mut of: Vec<(f32, Pick)> = (0..self.bf.len()).filter(|&j| j != i && self.bf[j].ctrl == me && self.fits_at(f, j, me, id)).map(|j| (self.perm_value(j), Pick::Perm(self.bf[j].id))).collect();
                of.extend(self.pl[me as usize].gy.iter().filter(|&&k| self.fits(f, &self.card_view(k, me), me, 0)).map(|&k| (0.1 * self.def(k).mv as f32, Pick::Card(k))));
                if of.len() < *least { self.pl[me as usize].no_target = true; return }
                of.sort_by(|a, b| a.0.total_cmp(&b.0));
                let picks: Vec<Pick> = of.iter().map(|x| x.1.clone()).collect();
                let v = self.choose_some(me, "Exile what to craft with?", about, &picks, *least, if *any { picks.len() } else { *least }, |_| (0..*least).collect());
                for k in v { match picks[k] {
                    Pick::Perm(x) => if let Some(j) = self.idx(x) { say!(self, "    exiles {}", self.def(self.bf[j].card).name); self.leave(j, How::Exile) },
                    Pick::Card(x) => if let Some(j) = self.pl[me as usize].gy.iter().rposition(|&y| y == x) { say!(self, "    exiles {}", self.def(x).name); self.pl[me as usize].gy.remove(j); self.pl[me as usize].gone.push(x) },
                    _ => {}
                } }
                let Some(i) = self.idx(id) else { return };
                let (card, owner, token) = (self.bf[i].real(), self.bf[i].owner, self.view(i).token);
                self.leave(i, How::Exile);
                if token || card == NO_CARD { return }
                let Some(k) = self.pl[owner as usize].gone.iter().rposition(|&x| x == card) else { return };
                self.pl[owner as usize].gone.remove(k);
                self.back_of = Some(card);
                self.enter(self.db.index[name], owner, owner, 0, false, false, None);
            }
            Fx::Twain => {
                let need = |g: &Game, k: usize| -> i32 { let q = &g.pl[me as usize]; q.hand.iter().copied().chain(g.at_home(me).map(|x| x.1)).map(|h| (g.def(h).cost.c[k] as i32 - q.pool[k]).max(0)).sum::<i32>() * 10 + if g.deck(me).colors >> k & 1 == 1 { 5 } else { 0 } - q.pool[k] };
                let mut left: Vec<usize> = (0..5).collect();
                for _ in 0..2 {
                    let k = self.ask_by(me, "Add mana of which colour?", about, left.len(), |_, k| Pick::Text(COLOUR_NAMES[left[k]].into()), |g| (0..left.len()).max_by_key(|&k| (need(g, left[k]), -(k as i32))).unwrap_or(0));
                    self.pl[me as usize].pool[left.remove(k)] += 1;
                }
                say!(self, "    adds two mana of different colours");
            }
            Fx::ManifestHand => {
                let (lands, mana) = (self.lands(me), self.mana_available(me));
                // (what is worth least in hand; a creature that is dear to cast comes face down first)
                let least = |g: &Game| { let h = &g.pl[me as usize].hand; (0..h.len()).min_by(|&a, &b| g.hand_value(me, h[a], lands, mana).total_cmp(&g.hand_value(me, h[b], lands, mana))) };
                let Some(k) = self.choose_hand(me, "Manifest which card?", about, false, |_, _| true, least) else { return };
                let card = self.pl[me as usize].hand.remove(k);
                self.face_down = Some(card);
                self.enter(self.db.index["Manifest 2/2"], me, me, 0, false, false, None);
            }
            _ => unreachable!(),
        }
    }

    /// A target is exiled: the card and whose it is, unless it is a token.
    fn locked_up(&mut self, f: &'static Filter, c: &Ctx) -> Option<(CardId, u8)> {
        let me = c.ctrl;
        let w = self.weights(me);
        let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.fits_at(f, i, me, c.src.id) && g.targetable(i, me)).collect::<Vec<_>>();
        let Some(i) = self.choose_perm(me, "Exile which #?", Some(c.src.card), false, of, |g| of(g).into_iter().max_by(|&a, &b| { let v = |i: usize| if g.unwanted(i, me) { g.riddance(i, me, &w) } else { -g.perm_value(i) }; v(a).total_cmp(&v(b)) })) else { self.pl[me as usize].no_target = true; return None };
        let i = self.targeted(i, me)?;
        let (id, card, q, token) = (self.bf[i].id, self.bf[i].real(), self.bf[i].owner, self.view(i).token);
        say!(self, "    {} is exiled", self.def(self.bf[i].card).name);
        self.leave(i, How::Exile);
        (!token && card != NO_CARD && self.idx(id).is_none() && self.pl[q as usize].gone.contains(&card)).then_some((card, q))
    }

    // ---- votes
    /// Each player votes, `me` first, for one of these: `way` "each" (what each vote does happens for it), "most" (what gets more votes happens; a tie: the last one).
    fn vote(&mut self, of: &'static [Ballot], more: bool, c: &mut Ctx) {
        let (me, about) = (c.ctrl, Some(c.src.card));
        let mut votes = vec![0; of.len()];
        for q in std::iter::once(me).chain(self.opps(me)).collect::<Vec<_>>() {
            // (while voting, its controller may vote once more: Tivit)
            let n = 1 + (q == me && self.bf.iter().any(|m| m.ctrl == q && !m.blank && self.def(m.card).r.votes_more)) as usize;
            for turn in 0..n {
                let words: Vec<String> = of.iter().map(|b| b.name.clone()).collect();
                let at = Ctx { used: vec![], ..Game::again(c) };
                // (what this vote alone would do, for whom it does it)
                let hint = |g: &Game| if more { let good = |k: usize| of[k].good; let k = (0..of.len()).max_by(|&a, &b| good(a).total_cmp(&good(b))).unwrap(); if q == me { k } else { (0..of.len()).min_by(|&a, &b| good(a).total_cmp(&good(b))).unwrap() } } else { g.try_each(q, of.len(), |g, k| g.run(&of[k].fx, &mut Game::again(&at))) };
                let k = self.ask_by(q, if turn > 0 { "Your additional vote?" } else { "Vote for what?" }, about, of.len(), |_, k| Pick::Text(words[k].clone()), hint);
                say!(self, "    {} votes for {}", self.name(q), of[k].name);
                votes[k] += 1;
            }
        }
        if more {
            let top = *votes.iter().max().unwrap();
            let k = (0..of.len()).rev().find(|&k| votes[k] == top).unwrap();
            return self.run(&of[k].fx, c);
        }
        for (k, b) in of.iter().enumerate() {
            let was = (c.x, c.n);
            (c.x, c.n) = (votes[k], votes[k]);
            if votes[k] > 0 { self.run(&b.fx, c) }
            (c.x, c.n) = was;
            if self.over { return }
        }
    }
    /// The cards in exile that these rules let p play (None: another rule's).
    pub(super) fn may_play6(&self, _p: u8, e: &Playable) -> Option<bool> { matches!(e.by, EXILED_AFTER | FROM_GRAVE).then_some(true) }
    /// The card at i in p's exile is cast: is it exiled afterwards?
    pub(super) fn exiled_after(&self, p: u8, i: usize) -> bool { self.pl[p as usize].exile.get(i).is_some_and(|e| e.by == EXILED_AFTER) }

    // ---- words
    pub(crate) fn words6(&self, f: &Fx) -> String {
        match f {
            Fx::CastFrom { pay, .. } => match &pay[..] { "mana" => "cast a card from there", "life" => "cast a card for life", _ => "cast a card without paying its mana cost" }.into(),
            Fx::BiteWith { .. } => "one creature deals damage equal to its power to another".into(),
            Fx::Loses { kw, .. } => format!("it loses {}", (0..64).filter(|k| kw.0 >> k & 1 == 1).map(|k| crate::db::keyword_name(1 << k)).collect::<Vec<_>>().join(", ")),
            Fx::Magicite => "an artifact copy of one of those creatures".into(),
            Fx::AirbendIt => "airbend it".into(),
            Fx::Needle { .. } => "damage to something that was dealt damage".into(),
            Fx::EnergyOr { fx, .. } | Fx::SacItOr { fx } => self.words(fx),
            Fx::Partition => "exile it, its owner may play it".into(),
            Fx::CoinEach { .. } => "flip a coin for each creature".into(),
            Fx::Vote { of, .. } => format!("each player votes: {}", of.iter().map(|b| b.name.as_str()).collect::<Vec<_>>().join(" or ")),
            Fx::Jail { .. } => "exile it until an opponent becomes the monarch".into(),
            Fx::Tether { .. } => "exile it until another permanent leaves".into(),
            Fx::Seal6 { .. } => "it phases out until this leaves".into(),
            Fx::Upkeeps { .. } => "additional upkeeps".into(),
            Fx::WonderAt | Fx::WonderX { .. } => "cast it for its miracle cost".into(),
            Fx::Swirl => "everybody's permanents go round the table".into(),
            Fx::Craft { name, .. } => format!("craft it into {name}"),
            Fx::Twain => "add two mana of different colours".into(),
            Fx::ManifestHand => "manifest a card from your hand".into(),
            _ => String::new(),
        }
    }
}
/// (`Playable::by`) cast from a graveyard, and exiled afterwards / not.
const EXILED_AFTER: u32 = u32::MAX - 60;
const FROM_GRAVE: u32 = u32::MAX - 61;
