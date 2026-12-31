//! Ivy, Gleeful Spellthief: spells with a single target that are copied for somebody else (Ivy, Precursor Golem's Golems, Errant), what looks at
//! targets as a spell is cast, and mutate: a merged permanent is one object that several cards make up (702.140, 731). It gets a card of its own
//! (`Game::piles`): everything of the topmost, and the abilities of all.
//! A child module of game.rs.
use super::*;
use crate::human::{or_none, Pick};
use crate::say;
use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

/// `Action::At` with this for X: cast for the mutate cost, onto that creature.
pub const MUTATE: i32 = 778;
/// More cards than this give a merged permanent no more abilities (copies of copies that mutate again and again).
const DEEP: usize = 24;
/// What an ability has to cost the pilot before it spends a card on countering it.
const QUASH: f32 = 5.0;
/// So many copies of one spell for Golems at most.
const MANY: usize = 60;

/// One of the things that a merged permanent is made of.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece {
    /// what it says (a copy of something, itself merged, has that one's number)
    pub text: CardId,
    /// the card that goes to a graveyard; None: a token or the copy of a spell
    pub real: Option<CardId>,
}
#[derive(Clone)]
pub struct Pile {
    pub card: &'static Card,
    pub hot: &'static Hot,
    /// the cards whose abilities it has, the top one first
    pub parts: Arc<[CardId]>,
}
/// The card with this number.
pub(super) fn card_in(db: &'static Db, piles: &[Pile], c: CardId) -> &'static Card { db.cards.get(c as usize).unwrap_or_else(|| piles[c as usize - db.cards.len()].card) }
/// Has this effect a target that `clause` can't tell? Then its spell has another target, or more than one.
pub(super) fn aims_unseen(f: &Fx) -> bool {
    // (what is done to the target may have a target of its own: "it deals damage equal to its power to target creature")
    if let Fx::Aim { fx, .. } | Fx::AimTrick { fx, .. } = f { if fx.iter().any(|f| axonil::aims(f) || aims_unseen(f) || aims_within(f)) { return true } }
    matches!(f, Fx::TakeOver { .. } | Fx::Hold { .. } | Fx::Times { .. } | Fx::TargetPlayers { .. } | Fx::PayBolt | Fx::Fight { .. } | Fx::Bite { .. } | Fx::Borrow { .. } | Fx::Divide { .. } | Fx::TargetPlayer { .. } | Fx::HitPlayer { .. } | Fx::DrainOne { .. }
        | Fx::ExileFromGraveyard { .. } | Fx::ExileGraveyard | Fx::ExileGraveyardCard | Fx::Recover { .. } | Fx::Raise { .. } | Fx::Wane { .. } | Fx::Aim { may: true, .. }
        // --- staples
        | Fx::Earthbend { .. } | Fx::GrowSome { .. } | Fx::HearthHome
        // --- moves and tally
        | Fx::Control { to: Sel::Target(_), .. } | Fx::Fix { free: false, .. } | Fx::Portion { free: false, .. } | Fx::Goads { to: Sel::Target(_) } | Fx::Dress { to: Sel::Target(_), .. } | Fx::Move { aim: true, .. }
        | Fx::Put { to: Sel::Target(_), .. } | Fx::Uncount { to: Sel::Target(_), .. } | Fx::Heir { free: false, .. } | Fx::Carry { .. })
}
/// ... or one of the effects inside it?
pub(super) fn aims_within(f: &Fx) -> bool {
    match f {
        Fx::If { then, other, .. } => then.iter().chain(other).any(|f| axonil::aims(f) || aims_unseen(f)),
        Fx::Watch { fx } | Fx::Track { fx, .. } | Fx::May { fx } => fx.iter().any(|f| axonil::aims(f) || aims_unseen(f)),
        Fx::Choose { of, .. } | Fx::Modes { of, .. } => of.iter().flatten().any(|f| axonil::aims(f) || aims_unseen(f)),
        Fx::Elect { fx, .. } | Fx::Control { fx, .. } | Fx::Move { fx, .. } | Fx::Until { fx, .. } | Fx::Pays { fx, .. } | Fx::Unless { fx, .. } => fx.iter().any(|f| axonil::aims(f) || aims_unseen(f)),
        _ => false,
    }
}
/// A spell with one permanent as its target, as it was cast: who copies it.
pub(super) struct Echo {
    ivys: Vec<u32>,
    golems: usize,
    target: u32,
}

impl Card {
    /// The first with the abilities of all of them.
    fn merged(parts: &[&Card]) -> Card {
        let mut c = parts[0].clone();
        c.token = false;
        for u in &parts[1..] {
            let (r, o) = (&mut c.r, &u.r);
            r.trig.extend(o.trig.iter().cloned());
            r.act.extend(o.act.iter().cloned());
            r.mana.extend(o.mana.iter().cloned());
            r.stat.extend(o.stat.iter().cloned());
            // --- blocks (each loan with its card, those of `lend_kid` first)
            r.growth.extend(o.growth.iter().cloned());
            r.damage.extend(o.damage.iter().cloned());
            r.evade.extend(o.evade.iter().cloned());
            r.swaps.extend(o.swaps.iter().cloned());
            // --- staples
            r.bans.extend(o.bans.iter().cloned());
            let at = if r.lend_kid.is_none() && o.lend_kid.is_some() { 0 } else { r.lend.len() };
            r.lend.splice(at..at, o.lend.iter().cloned());
            c.loans.splice(at..at, u.loans.iter().copied());
            let times = |c: &Card| if c.kw & MYRIAD != 0 { c.r.myriads.max(1) } else { 0 };
            r.myriads = if (c.kw | u.kw) & MYRIAD != 0 { (if c.kw & MYRIAD != 0 { r.myriads.max(1) } else { 0 }) + times(u) } else { 0 };
            if o.token_times > 1 { r.token_times = r.token_times.max(1) * o.token_times }
            r.max_hand = r.max_hand.max(o.max_hand);
            r.burns += o.burns;
            // --- staples
            r.permits.extend(o.permits.iter().cloned());
            r.dredge_lands = r.dredge_lands.max(o.dredge_lands);
            r.no_draw_step |= o.no_draw_step;
            macro_rules! first { ($($f:ident)*) => { $(if r.$f.is_none() { r.$f = o.$f.clone() })* } }
            first!(taps_for less enter_with counters cast_top ward mana_grant mana_lend grant_ward untap_others enter_double lend_any prot_from give_flash lend_ward_life tap_extra takes_aim aim_tax no_attack level_grant dearer
                   vex tap_bonus heavy_stay charges lend_convoke lend_improvise from_top lend_kid token_with lend_kept barbs thrift lend_mana
                   rams ninjas lend_toxic
                   crawl_if give_flash_if enter_sub lets_with draw_two_if first_aim hex_from hue_for);
            r.less_first.extend(o.less_first.iter().cloned());
            r.aim_less.extend(o.aim_less.iter().filter(|a| a.of.is_some()).cloned());
            r.prot_lend.extend(o.prot_lend.iter().cloned());
            if r.pool_stays.is_empty() { r.pool_stays = o.pool_stays.clone() }
            macro_rules! any { ($($f:ident)*) => { $(r.$f |= o.$f;)* } }
            any!(guard no_free keep_red no_max_hand cant_lose player_hexproof extra_c exile_dying echo energy_double treasure_two rush double_damage totem grounded second_beginning steal_countered sure_spells safe_block enter_mute
                 sorcery_timing null_rod no_sacrifice one_fighter one_untap quiet_entries activation_haste own_turn_spells shield arbor keeper mercy no_creatures pierce mock cast_tapped copies_solo draw_twice opp_double
                 strike_bonus ram vigor moat exile_theirs hunts void strips rods_theirs flash_end sure_noncreature voltron echoes golems gorges
                 ascend token_trio nexus amplify no_gain asks_modified
                 no_gain_me no_gain_marked pool_reddens one_land counter_toll balances lend_rebound no_wake kindles leyline sages keeps_tokens echoes_foes
                 one_block raw_own no_search exposes winter land_cap one_nonartifact grudge floods sure_hits no_max_all);
            macro_rules! sum { ($($f:ident)*) => { $(r.$f += o.$f;)* } }
            sum!(ward_life attack_tax life_bonus extra_lands energy_plus extra_charge ward_discard ward_poison toxic shields crawl far_tax cheap_aim all_lands cheap_beasts less_ninja less_unlock leads_tokens);
            r.laws.0 |= o.laws.0;
            c.kw |= u.kw;
            c.engine += u.engine;
            (c.shielding, c.walls_off) = (c.shielding | u.shielding, c.walls_off | u.walls_off);
            c.plain &= u.plain;
        }
        // (their numbers are bits in `Perm::used`, or above them)
        c.r.trig.truncate(40);
        c.r.act.truncate(15);
        c.trig_mask = c.r.trig.iter().filter(|t| t.zone == Zone::Battlefield).fold(0, |a, t| a | 1 << t.on as u32);
        c.sized = c.r.trig.iter().take(32).enumerate().filter(|(_, t)| format!("{:?}", t.fx).contains("SrcPower")).fold(0, |a, (k, _)| a | 1 << k);
        c.r.value = Some(c.engine);
        (c.simple, c.back, c.half, c.omen, c.omen_of, c.night) = (false, None, None, None, None, None);
        c
    }
}
impl Perm {
    /// It has lost its abilities until end of turn.
    pub(crate) fn dulled(&self) -> bool { self.shapes.iter().any(|s| s.stripped && !s.lasting) }
    /// Every card that goes somewhere when it leaves (what it is itself, unless it is merged).
    pub(super) fn cards(&self) -> Vec<CardId> {
        if self.pile.is_empty() { vec![self.real()] } else { self.pile.iter().filter_map(|x| x.real).collect() }
    }
}
impl Game {
    // ---- merged permanents
    /// For the tile: counters without a number of their own, and what else is in a merged permanent.
    pub(crate) fn told_apart(&self, m: &Perm) -> String {
        let s = Self::other_counters(m);
        let more = self.parts(m.card);
        if more.len() < 2 { return s }
        let k = format!("merged with {}", more[1..].iter().map(|&c| self.def(c).name.as_str()).collect::<Vec<_>>().join(", "));
        if s.is_empty() { k } else { format!("{s}, {k}") }
    }
    #[cold]
    pub(super) fn pile(&self, c: CardId) -> &Pile { &self.piles[c as usize - self.db.cards.len()] }
    /// The card that shows: the topmost of a merged permanent.
    pub fn face(&self, c: CardId) -> CardId { if (c as usize) < self.db.cards.len() { c } else { self.pile(c).parts[0] } }
    /// The cards whose abilities it has, the top one first.
    pub fn parts(&self, c: CardId) -> Vec<CardId> { if (c as usize) < self.db.cards.len() { vec![c] } else { self.pile(c).parts.to_vec() } }
    /// Two numbers, one name (one of them at least is a merged permanent).
    pub(super) fn same_name(&self, a: CardId, b: CardId) -> bool { a.max(b) as usize >= self.db.cards.len() && self.def(a).name == self.def(b).name }
    /// The number of what these cards are together. The cards themselves are made once and kept; the numbers belong to the game, in the order in
    /// which it needs them, so that they never depend on other games.
    fn pile_of(&mut self, mut parts: Vec<CardId>) -> CardId {
        parts.truncate(DEEP);
        let n = self.db.cards.len();
        if let Some(k) = self.piles.iter().position(|p| p.parts[..] == parts[..]) { return (n + k) as CardId }
        type Known = HashMap<(usize, Vec<CardId>), (&'static Card, &'static Hot)>;
        static KNOWN: OnceLock<Mutex<Known>> = OnceLock::new();
        let (card, hot) = *KNOWN.get_or_init(Default::default).lock().unwrap().entry((self.db as *const Db as usize, parts.clone())).or_insert_with(|| {
            let all: Vec<&Card> = parts.iter().map(|&c| &self.db.cards[c as usize]).collect();
            let card: &'static Card = Box::leak(Box::new(Card::merged(&all)));
            (card, Box::leak(Box::new(Hot::of(card))))
        });
        Arc::make_mut(&mut self.piles).push(Pile { card, hot, parts: parts.into() });
        (n + self.piles.len() - 1) as CardId
    }
    /// The commander among what this is made of.
    pub(super) fn lead_of(&self, m: &Perm) -> CardId {
        m.pile.iter().filter_map(|x| x.real).find(|&c| self.deck(m.owner).leads(c)).unwrap_or(m.real())
    }
    /// May a creature spell of p's mutate onto permanent i?
    pub(crate) fn mergeable(&self, i: usize, p: u8, card: CardId) -> bool {
        let (m, d) = (&self.bf[i], self.def(card));
        m.types & CREATURE != 0 && m.owner == p && m.subs & self.db.human == 0 && self.targetable_by(i, p, Some((d.colors, d.types)), true)
            && m.skin.is_none() && m.noted.is_none() && !m.robot && !m.echoing && !(m.turned && m.pile.is_empty())
    }
    /// A mutating creature spell, or the copy of one, resolves: over or under creature `id`.
    pub(super) fn mutate_onto(&mut self, p: u8, card: CardId, real: bool, id: u32) {
        let Some(i) = self.idx(id) else { return };
        let on = self.def(self.bf[i].card).name.as_str();
        let words = [format!("On top: it is {}", self.def(card).name), format!("Under it: it stays {on}")];
        let k = self.ask_by(p, "Over or under?", Some(card), 2, |_, k| Pick::Text(words[k].clone()), |g| g.try_each(p, 2, |g, k| g.merge(id, card, real, k == 0)));
        self.merge(id, card, real, k == 0);
    }
    pub(crate) fn merge(&mut self, id: u32, card: CardId, real: bool, over: bool) {
        let Some(i) = self.idx(id) else { return };
        say!(self, "    {} mutates {} {}", self.def(card).name, if over { "over" } else { "under" }, self.def(self.bf[i].card).name);
        let m = &self.bf[i];
        let token = m.copy || m.myriad || self.def(m.real()).token;
        let mut pile = if m.pile.is_empty() { vec![Piece { text: m.card, real: (!token).then(|| m.real()) }] } else { m.pile.clone() };
        pile.insert(if over { 0 } else { pile.len() }, Piece { text: card, real: real.then_some(card) });
        let parts = pile.iter().flat_map(|x| self.parts(x.text)).collect();
        let c = self.pile_of(parts);
        let m = &mut self.bf[i];
        (m.card, m.orig, m.turned, m.stays, m.myriad) = (c, None, false, false, false);
        // (a token only if the topmost is one)
        m.copy = pile[0].real.is_none();
        if over { (m.imprint, m.common) = (None, false) }
        m.pile = pile;
        self.refresh();
        // (the same object: it hasn't entered)
        let v = self.view(i);
        self.emit(Ev::Mutates, v, v.ctrl);
    }
    /// "Return it from the graveyard" and the like, for what was a merged permanent: every card that it was made of (731.3c).
    pub(super) fn each_of_pile(&mut self, fx: &'static Fx, c: &mut Ctx) -> bool {
        let n = self.db.cards.len();
        let (src, it) = (matches!(fx, Fx::RegrowSelf { .. } | Fx::ShuffleSelf | Fx::ExileSelfGy | Fx::Rise) && c.src.real != NO_CARD && c.src.real as usize >= n, matches!(fx, Fx::ReturnDead { .. }) && c.it.real != NO_CARD && c.it.real as usize >= n);
        if !src && !it { return false }
        for card in self.parts(if src { c.src.real } else { c.it.real }) {
            let mut one = Game::again(c);
            if src { (one.src.card, one.src.real) = (card, card) } else { (one.it.card, one.it.real) = (card, card) }
            self.apply(fx, &mut one);
            if it { c.it = one.it }
        }
        true
    }
    /// It leaves: one permanent, but each of its cards goes where it has to (731.3).
    pub(super) fn put_pile(&mut self, m: &Perm, how: How) {
        let mut first = true;
        let tokens = m.pile.iter().all(|x| x.real.is_none());
        for x in &m.pile {
            let mut n = m.clone();
            n.pile.clear();
            (n.orig, n.turned, n.common) = (None, false, false);
            match x.real {
                Some(c) => (n.card, n.copy) = (c, false),
                None if tokens && first => n.copy = true,
                None => continue,
            }
            if !first {
                n.exiled.clear();
                n.owed.clear();
                n.quelled.clear();
                (n.hostage, n.hidden, n.also, n.attached) = (None, None, None, 0);
                // (one creature has left, not several)
                n.types &= !CREATURE;
            }
            first = false;
            self.put(&n, how);
        }
    }
    pub(super) fn can_mutate(&self, p: u8, f: From, t: u32) -> bool {
        let Some(card) = self.from_card(p, f).filter(|&c| self.def(c).r.mutate.is_some()) else { return false };
        if !self.idx(t).is_some_and(|i| self.mergeable(i, p, card)) || self.golem(p) { return false }
        if (self.law != 0 || self.any.vren || self.any.staples) && !self.may_cast(p, card, match f { From::Top => Some(Place::Library), From::Gy(_) => Some(Place::Graveyard), From::Exile(_) => Some(Place::Exile), From::Cmd | From::Partner => Some(Place::Command), From::Hand(_) => None }) { return false }
        if !(self.active == p && self.phase != Phase::Combat && self.stack.is_empty()) && self.only_sorcery_timing(p) { return false }
        if self.any.shigeki && p != self.active && self.bf.iter().any(|m| !m.blank && self.def(m.card).r.own_turn_spells) { return false }
        self.aiming_at(t, || self.can_pay(p, &self.spell_cost(p, card, f, MUTATE), Some(&self.card_view(card, p)), 0))
    }
    /// The creatures that a pilot tries for it (`full`: all).
    pub(crate) fn mutate_options(&self, p: u8, card: CardId, full: bool) -> Vec<u32> {
        let mut v: Vec<(bool, f32, usize)> = (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p || full).filter(|&i| self.mergeable(i, p, card)).map(|i| (!self.is_echo(i), -self.creature_value(i), i)).collect();
        if full { return v.into_iter().map(|x| self.bf[x.2].id).collect() }
        v.sort_by(|a, b| a.0.cmp(&b.0).then(a.1.total_cmp(&b.1)));
        let mut seen: Vec<(CardId, i32, i32, bool, bool)> = vec![];
        v.retain(|x| { let m = &self.bf[x.2]; let k = (m.card, m.p, m.t, m.tapped, m.sick); !seen.contains(&k) && { seen.push(k); true } });
        v.into_iter().take(5).map(|x| self.bf[x.2].id).collect()
    }
    pub(super) fn cast_mutate(&mut self, p: u8, f: From, t: u32) {
        let card = self.from_card(p, f).unwrap();
        let d = self.def(card);
        let owner = if let From::Exile(i) = f { self.pl[p as usize].exile[i].owner } else { p };
        let cost = self.aiming_at(t, || self.spell_cost(p, card, f, MUTATE));
        (self.fizzled, self.sacked) = (false, None);
        self.unpaid = true;
        self.pay(p, &cost, Some(&self.card_view(card, p)), 0);
        self.take(p, f);
        // --- axonil
        if self.dead_of_barbs(p) { return }
        let unpaid = self.unpaid;
        self.use_discounts(p, &self.card_view(card, p));
        say!(self, "  cast {} for {}, to mutate onto {}", d.name, cost.mv(), self.idx(t).map_or("?", |i| self.def(self.bf[i].card).name.as_str()));
        // --- blocks
        self.whence = Game::whence(f);
        let v = self.spell_view(card, p, 0, matches!(f, From::Hand(_)));
        self.named.third.from = self.whence;
        self.whence = None;
        self.stack.push(OnStack { card, ctrl: p, x: 0, mv: v.mv, target: Some(t), warned: false });
        if self.any.gifts { self.spent.push((card, p, cost.mv())) }
        let countered = self.countered(p, card, 0);
        self.on_cast(v, p, 0, unpaid);
        let echo = self.on_aim(p);
        self.own_window(p, true, !countered, true);
        self.settle();
        if let Some(e) = echo { self.echo(p, card, MUTATE, e) }
        if !countered { self.own_window(p, false, true, true) }
        self.stack.pop();
        if self.over || !self.pl[p as usize].alive { return }
        if countered { self.free_countered(p, card, owner, After::Graveyard); self.fizzled = true; return }
        self.aims_anew();
        if self.idx(t).is_some_and(|i| self.mergeable(i, p, card)) { self.mutate_onto(p, card, true, t) } else {
            // (702.140b: without its target it is a creature spell like any other)
            say!(self, "    {} has nothing to mutate onto: it enters", d.name);
            self.from_hand = v.from_hand;
            (self.came, self.spent_now) = (v.whence, cost.mv());
            self.resolve_to(p, card, 0, false, owner, After::Graveyard);
            (self.came, self.spent_now) = (None, 0);
        }
        self.settle();
        self.fizzled = false;
    }

    // ---- targets as a spell is cast
    /// "Up to one target creature".
    pub(crate) fn aims_none(&self, card: CardId, x: i32) -> bool { self.modes_of(card, x).iter().any(|f| matches!(f, Fx::AimTrick { may: true, .. })) }
    fn aiming_at<R>(&self, t: u32, f: impl FnOnce() -> R) -> R {
        let was = self.aim_at.replace(t);
        let r = f();
        self.aim_at.set(was);
        r
    }
    pub(super) fn legal_at(&self, p: u8, f: From, x: i32, t: u32) -> bool { self.aiming_at(t, || self.legal(p, Action::Cast(f, x))) }
    /// What a spell of p's costs less because of its target (Spellwild Ouphe, Strong Back).
    pub(super) fn aimed_less(&self, p: u8, card: CardId) -> i32 {
        let t = self.aim.unwrap_or(self.aim_at.get());
        let Some(i) = self.idx(t).filter(|_| t != 0) else { return 0 };
        let aura = self.def(card).r.equip.as_ref().is_some_and(|q| q.aura.is_some());
        let own = if self.bf[i].blank { 0 } else { self.def(self.bf[i].card).r.cheap_aim };
        own + self.late_aim(p, card, i) + /* --- names4 */ self.less_on_creatures(p, i) + if aura { self.strong_backs(p, t) } else { 0 }
    }
    pub(super) fn strong_backs(&self, p: u8, t: u32) -> i32 {
        self.bf.iter().filter(|m| t != 0 && m.attached == t && m.ctrl == p && !m.blank).map(|m| self.def(m.card).r.cheap_auras).sum()
    }
    /// One of these on the battlefield makes a target cheaper.
    pub(crate) fn cheaper_aims(&self) -> bool { self.bf.iter().any(|m| !m.blank && { let r = &self.def(m.card).r; r.cheap_aim > 0 || r.cheap_auras > 0 || r.cheap_beasts > 0 || !r.aim_less.is_empty() }) }
    pub(crate) fn is_echo(&self, i: usize) -> bool { !self.bf[i].blank && self.def(self.bf[i].card).r.echoes }
    /// Somebody copies spells that have one target.
    pub(crate) fn mirrored(&self) -> bool { self.bf.iter().any(|m| !m.blank && { let r = &self.def(m.card).r; r.echoes || r.golems }) }
    /// Whoever has these cards chooses a spell's one target as it is cast; with an Ivy on the table every person does.
    pub(crate) fn aims_first(&self, p: u8, person: bool) -> bool { self.any.ivy && (self.deck(p).any.ivy || person && self.mirrored()) }
    /// The target that another player's pilot has in mind for a spell for one creature.
    pub(super) fn trick_aim(&mut self, s: &OnStack) -> Option<u32> {
        let (f, fx) = self.one_target(s.card, s.x)?;
        let mut c = self.ctx(s.ctrl, self.card_view(s.card, s.ctrl));
        c.x = s.x;
        self.pick_trick(f, fx, &c).map(|i| self.bf[i].id)
    }
    /// The spell on top of the stack has been cast, with a permanent as its target: whatever triggers on that, and who will copy it.
    pub(super) fn on_aim(&mut self, p: u8) -> Option<Echo> {
        let s = *self.stack.last()?;
        let t = s.target.filter(|t| t & PLAYER == 0)?;
        let v = self.view(self.idx(t)?);
        let d = self.def(s.card);
        let lone = s.x == MUTATE || !d.r.two_targets && !self.aims_more(s.card, s.x);
        self.emit_n(Ev::Aimed, v, p, lone as i32);
        self.emit_n(Ev::Marked, v, p, 0);
        let mut e = Echo { ivys: vec![], golems: 0, target: t };
        if lone && v.types & CREATURE != 0 {
            e.ivys = (0..self.bf.len()).filter(|&i| self.bf[i].id != t && self.is_echo(i)).map(|i| self.bf[i].id).collect();
            if d.types & (INSTANT | SORCERY) != 0 && v.subs & self.db.golem != 0 { e.golems = self.bf.iter().filter(|m| !m.blank && self.def(m.card).r.golems).count() }
        }
        Some(e)
    }
    /// It has another target besides the one that `clause` finds.
    pub(super) fn aims_more(&self, card: CardId, x: i32) -> bool {
        let all = self.modes_of(card, x);
        let seen = |f: &Fx| matches!(f, Fx::Damage { to: Sel::AnyTarget | Sel::Target(_), .. } | Fx::Remove { to: Sel::Target(_), .. } | Fx::Aim { .. } | Fx::AimTrick { .. } | Fx::Choose { .. } | Fx::Watch { .. } | Fx::Track { .. } | Fx::If { .. });
        all.iter().any(|f| aims_unseen(f) || !seen(f) && aims_within(f))
    }
    /// Could a copy of this spell under p's control have that target?
    fn may_aim(&self, p: u8, card: CardId, x: i32, t: u32) -> bool {
        if x == MUTATE { return self.idx(t).is_some_and(|i| self.mergeable(i, p, card)) }
        self.lone_targets(p, card, x).is_some_and(|v| v.contains(&t))
    }
    /// The copies of the spell that resolve before it, whether it was countered or not.
    pub(super) fn echo(&mut self, p: u8, card: CardId, x: i32, e: Echo) {
        for id in e.ivys {
            if self.over { return }
            let Some(q) = self.idx(id).map(|i| self.bf[i].ctrl).filter(|&q| self.may_aim(q, card, x, id)) else { continue };
            let title = self.titled(q, || format!("Copy {} for {}?", self.def(card).name, self.def(self.bf[self.idx(id).unwrap()].card).name));
            if !self.choose_may(q, &title, Some(card), |g| g.wants_echo(q, p, card, x, id)) { continue }
            self.echo_one(q, card, x, id);
        }
        // (a dozen Precursor Golems with fifty others: enough is enough)
        let mut left = MANY;
        for _ in 0..e.golems {
            let golem = |g: &Game, id: u32| g.idx(id).is_some_and(|i| g.bf[i].subs & g.db.golem != 0 && g.bf[i].types & CREATURE != 0);
            let ids: Vec<u32> = self.lone_targets(p, card, x).unwrap_or_default().into_iter().filter(|&id| id != e.target && golem(self, id)).collect();
            if !ids.is_empty() { say!(self, "    copied for each other Golem") }
            for id in ids {
                if self.over || left == 0 { return }
                left -= 1;
                if self.idx(id).is_some() { self.echo_one(p, card, x, id) }
            }
        }
    }
    /// A copy of a spell for this permanent, under q's control. It isn't cast.
    fn echo_one(&mut self, q: u8, card: CardId, x: i32, id: u32) {
        let Some(i) = self.idx(id) else { return };
        let v = self.view(i);
        self.emit_n(Ev::Marked, v, q, 0);
        self.settle();
        if self.over || !self.may_aim(q, card, x, id) { return }
        let was = (self.force.take(), self.lone.take(), self.aura_to.take());
        self.aims_anew();
        if x == MUTATE || self.def(card).types & PERMANENT != 0 { say!(self, "    a copy of {} for {}", self.def(card).name, self.def(v.card).name) }
        if x == MUTATE { self.mutate_onto(q, card, false, id) } else if self.def(card).types & PERMANENT != 0 {
            // (a token, but not a created one: 608.3f)
            (self.token_copy, self.aura_to) = (Some(None), Some(id));
            self.enter(card, q, q, x, false, false, None);
        } else {
            (self.force, self.lone) = (Some(id), Some((card, id)));
            self.copy_spell(q, card, x);
        }
        (self.force, self.lone, self.aura_to) = was;
        self.settle();
        self.copy_again(q, card, x, id);
    }
    /// Errant, Street Artist: the copy is a spell that wasn't cast, and may be copied once more.
    fn copy_again(&mut self, q: u8, card: CardId, x: i32, last: u32) {
        if self.over { return }
        let of = |g: &Game| g.bf.iter().filter(|m| m.ctrl == q && !m.blank).find_map(|m| Some(Action::Ability(m.id, g.acts(m).iter().position(|a| matches!(a.fx.first(), Some(Fx::CopyUncast)))? as u8, 0))).filter(|&a| g.legal(q, a));
        let Some(a) = of(self) else { return };
        let all = if x == MUTATE { self.mutate_options(q, card, true) } else { self.lone_targets(q, card, x).unwrap_or_default() };
        if all.is_empty() { return }
        let k = self.ask_by(q, "Copy the copy once more: for which target?", Some(card), all.len() + 1, |_, k| or_none(all.get(k).map(|&t| if t & PLAYER != 0 { Pick::Player((t & !PLAYER) as u8) } else { Pick::Perm(t) })), |g| {
            if g.depth > 0 { return if g.hurts(card, x) { all.len() } else { all.iter().position(|&t| t == last).unwrap_or(all.len()) } }
            let few = if x == MUTATE { g.mutate_options(q, card, false) } else { g.ivy_options(q, card, x, true, false).unwrap_or_default() };
            let k = g.try_each(q, few.len() + 1, |g, k| if k > 0 { g.act(q, a); g.echo_one(q, card, x, few[k - 1]) });
            if k == 0 { all.len() } else { all.iter().position(|&t| t == few[k - 1]).unwrap_or(all.len()) }
        });
        let Some(&t) = all.get(k) else { return };
        self.act(q, a);
        self.echo_one(q, card, x, t);
    }
    /// Nothing that anybody wants for a creature of their own.
    pub(crate) fn hurts(&self, card: CardId, x: i32) -> bool {
        if x == MUTATE { return false }
        let r = &self.def(card).r;
        if let Some(q) = &r.equip { return q.harm || q.moon || q.blank || q.gild || q.doom || q.pariah || r.frozen }
        fn bad(f: &Fx) -> bool {
            match f {
                Fx::Damage { .. } | Fx::Remove { .. } | Fx::Detain { .. } | Fx::ShuffleAway { .. } | Fx::Rift { .. } | Fx::CantBlock { .. } | Fx::Freeze { .. } | Fx::Shrink { .. } | Fx::Wane { .. } | Fx::StunTarget { .. } | Fx::Borrow { .. } | Fx::Tap { .. } | Fx::Lizard | Fx::Spoil | Fx::Ricochet { .. } => true,
                Fx::Pump { t: Num::Lit(n), .. } | Fx::Counters { n: Num::Lit(n), .. } if *n < 0 => true,
                // (whatever is chosen)
                Fx::Choose { of, .. } => !of.is_empty() && of.iter().all(|m| m.iter().any(bad)),
                Fx::Pump { p: Num::Lit(n), t: Num::Lit(k), kw, .. } => *n < 0 && *k <= 0 || kw.0 & (CANT_ATTACK | CANT_BLOCK | CANT_UNTAP | MUTE) != 0,
                Fx::AimTrick { fx, .. } | Fx::Aim { fx, .. } | Fx::AimFighter { fx } => fx.iter().any(bad),
                // --- blocks
                Fx::Watch { fx } | Fx::Track { fx, .. } => fx.iter().any(bad),
                Fx::If { then, other, .. } => then.iter().chain(other).any(bad),
                Fx::TakeOver { .. } | Fx::Hold { .. } | Fx::AtEnd { .. } | Fx::Shape { strip: true, .. } => true,
                // --- moves and tally
                Fx::Control { .. } | Fx::Goads { .. } | Fx::Uncount { .. } | Fx::Carry { from: Sel::Target(_), .. } => true,
                Fx::Put { kind, .. } => tally::burden(*kind),
                Fx::Modes { of, .. } => !of.is_empty() && of.iter().all(|m| m.iter().any(bad)),
                Fx::Pays { fx, .. } | Fx::Unless { fx, .. } => fx.iter().any(bad),
                _ => false,
            }
        }
        self.modes_of(card, x).iter().any(|f| bad(f))
    }
    /// What this spell does with this X.
    pub(super) fn modes_of(&self, card: CardId, x: i32) -> Vec<&'static Fx> {
        let r = &self.def(card).r;
        let k = (x - 1).max(0) as usize;
        let or = x > 0 && !r.or_modes.is_empty();
        r.spell.iter().filter(|_| !or).chain(r.or_modes.get(k).filter(|_| or).into_iter().flatten()).chain(r.pick_one.get(k).into_iter().flatten())
            .chain(r.spree.iter().enumerate().filter(|(k, _)| x >> k & 1 == 1).flat_map(|(_, m)| &m.fx)).collect()
    }
    /// The pilot's answer to "you may copy it" (q's Ivy, p's spell).
    fn wants_echo(&self, q: u8, p: u8, card: CardId, x: i32, id: u32) -> bool {
        let Some(i) = self.idx(id) else { return false };
        let better = || self.try_each(q, 2, |g, k| if k == 1 { g.echo_one(q, card, x, id) }) == 1;
        // (only for one that is borrowed, or a burden)
        if self.hurts(card, x) { return self.unwanted(i, q) && (self.depth > 0 || better()) }
        let m = &self.bf[i];
        let lent = self.side(i) != q;
        if lent && self.depth > 0 && self.def(card).types & PERMANENT != 0 { return false }
        // new base power and toughness, or both switched: only for the better
        let base = self.def(card).r.equip.as_ref().and_then(|e| e.base);
        let swaps = self.modes_of(card, x).iter().any(|f| matches!(f, Fx::AimTrick { fx, .. } if fx.iter().any(|f| matches!(f, Fx::Twist | Fx::BasePt { .. }))));
        // --- blocks (another shape, or whatever else a converted spell does: a trial says it)
        let shapes = self.modes_of(card, x).iter().any(|f| matches!(f, Fx::Aim { .. } | Fx::Watch { .. } | Fx::Track { .. } | Fx::If { .. } | Fx::Choose { .. }) || matches!(f, Fx::AimTrick { fx, .. } if fx.iter().any(|f| matches!(f, Fx::Shape { .. } | Fx::If { .. }))));
        if (base.is_some() || swaps || shapes || p != q || lent) && self.depth == 0 { return better() }
        if swaps { return if self.modes_of(card, x).iter().any(|f| matches!(f, Fx::AimTrick { fx, .. } if fx.iter().any(|f| matches!(f, Fx::Twist)))) { m.p > m.dmg } else { m.base[0] < 5 } }
        base.is_none_or(|b| b[0] > m.base[0])
    }
    /// The targets that a pilot of this deck tries for a spell with one.
    pub(crate) fn ivy_options(&self, p: u8, card: CardId, x: i32, instant: bool, full: bool) -> Option<Vec<u32>> {
        let all = self.lone_targets(p, card, x)?;
        if full { return Some(all) }
        let d = self.def(card);
        if let Some(q) = d.r.equip.as_ref().filter(|q| q.land) { return Some(self.pick_aura_target(p, q, 0).map(|i| self.bf[i].id).into_iter().collect()) }
        let fx = self.modes_of(card, x);
        let inner = |ok: &dyn Fn(&Fx) -> bool| fx.iter().any(|f| matches!(f, Fx::AimTrick { fx, .. } if fx.iter().any(ok)));
        let v: Vec<usize> = all.iter().filter_map(|&t| self.idx(t)).collect();
        let mut out: Vec<u32> = vec![];
        let mut seen: Vec<(CardId, i32, i32, bool, bool, bool, usize)> = vec![];
        let mut take = |n: usize, key: &dyn Fn(usize) -> Option<f32>| {
            let mut k: Vec<(f32, usize)> = v.iter().filter_map(|&i| Some((-key(i)?, i))).collect();
            k.sort_by(|a, b| a.0.total_cmp(&b.0));
            let mut n = n;
            for (_, i) in k {
                let m = &self.bf[i];
                let kind = (m.card, m.p, m.t, m.tapped, m.blocked, m.attacking.is_some(), self.bf.iter().filter(|a| a.attached == m.id).count());
                if n == 0 || seen.contains(&kind) { continue }
                seen.push(kind);
                out.push(m.id);
                n -= 1;
            }
        };
        let w = self.weights(p);
        let theirs = |i: usize| w[self.side(i) as usize] + 0.15;
        let creature = |i: usize| self.bf[i].types & CREATURE != 0;
        if self.hurts(card, x) {
            // (what lies on one's own creature is worth what the creature is without it)
            let binds = |i: usize| {
                let Some(j) = self.idx(self.bf[i].attached).filter(|&j| self.bf[i].attached != 0 && self.bf[j].ctrl == p && self.bf[j].types & CREATURE != 0) else { return 0.0 };
                let id = self.bf[j].id;
                let mut g = self.shallow();
                g.bf.remove(i);
                g.refresh();
                (g.idx(id).map_or(0.0, |k| g.creature_value(k)) - self.creature_value(j)).max(0.0)
            };
            take(3, &|i| self.unwanted(i, p).then(|| self.riddance(i, p, &w) + binds(i)));
            return Some(out);
        }
        // what a copy is made of, whose activated abilities stop, who changes sides, what dies with its toughness at 0
        if inner(&|f| matches!(f, Fx::CopyToken { .. })) { take(2, &|i| (self.bf[i].ctrl != p && creature(i)).then(|| self.creature_worth(i))) }
        if let Some(q) = &d.r.equip {
            if q.takes { take(2, &|i| (self.worth_keeping(i, p) && creature(i)).then(|| (1.0 + theirs(i)) * self.creature_value(i))) }
            if q.mutes { take(1, &|i| (self.side(i) != p && creature(i) && (!self.acts(&self.bf[i]).is_empty() || self.mana_at(i) > 0)).then(|| theirs(i) * self.creature_value(i))) }
        }
        if inner(&|f| matches!(f, Fx::BasePt { pt, .. } if pt[0] < 7)) { take(1, &|i| (self.side(i) != p && creature(i) && self.bf[i].base[0] > 6).then(|| theirs(i) * self.creature_value(i))) }
        if inner(&|f| matches!(f, Fx::Twist)) { take(1, &|i| (self.side(i) != p && creature(i) && self.bf[i].p <= self.bf[i].dmg).then(|| theirs(i) * self.creature_value(i))) }
        let fight = self.bf.iter().any(|m| m.attacking.is_some());
        let in_it = |i: usize| self.bf[i].attacking.is_some() || self.bf[i].blocking;
        // (Ivy fights: anybody else will do as the target)
        let through = |i: usize| self.bf[i].ctrl == p && creature(i) && !self.is_echo(i);
        let ivy = (0..self.bf.len()).any(|i| self.bf[i].ctrl == p && self.is_echo(i) && in_it(i));
        let mind = !(instant && fight);
        take(if mind { 3 } else { 2 }, &|i| (through(i) && (mind || in_it(i))).then(|| self.creature_value(i) + 0.3 * self.bf[i].p as f32));
        if !mind && ivy { take(1, &|i| through(i).then(|| self.creature_value(i))) }
        take(1, &|i| (self.bf[i].ctrl == p && self.is_echo(i) && creature(i)).then(|| self.creature_value(i) + if self.is_commander(&self.bf[i]) { 9.0 } else { 0.0 }));
        // artifacts, enchantments
        if !v.iter().any(|&i| creature(i)) { take(1, &|i| (self.bf[i].ctrl == p).then(|| self.perm_value(i))) }
        Some(out)
    }
    /// A spell that is cast without being chosen from the list of plays (rebound, paradigm): its target.
    pub(super) fn aim_free(&mut self, p: u8, card: CardId) -> Option<u32> {
        self.aim = None;
        if !self.aims_first(p, self.is_human(p)) || !self.may_cast(p, card, Some(Place::Exile)) { return None }
        let all = self.lone_targets(p, card, 0)?;
        if all.is_empty() { return None }
        // (nothing that this rule would rather aim at: the spell finds its target as it resolves. The first of the list was the caster himself for a burn spell)
        if !self.is_human(p) && self.ivy_options(p, card, 0, true, false).unwrap_or_default().is_empty() { return None }
        let k = self.ask_by(p, "Which target?", Some(card), all.len(), |_, k| if all[k] & PLAYER != 0 { Pick::Player((all[k] & !PLAYER) as u8) } else { Pick::Perm(all[k]) }, |g| {
            let few = g.ivy_options(p, card, 0, true, false).unwrap_or_default();
            let k = g.try_each(p, few.len(), |g, k| { g.stack.push(OnStack { card, ctrl: p, x: 0, mv: g.def(card).mv, target: Some(few[k]), warned: false }); let e = g.on_aim(p); g.settle(); if let Some(e) = e { g.echo(p, card, 0, e) } g.stack.pop(); g.resolve_at(p, card, 0, false, p, After::Nowhere, few[k]) });
            few.get(k).and_then(|t| all.iter().position(|a| a == t)).unwrap_or(0)
        });
        all.get(k).copied()
    }
    /// `resolve_to` with the target chosen as it was cast.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn resolve_at(&mut self, p: u8, card: CardId, x: i32, haste: bool, owner: u8, after: After, t: u32) {
        self.force = Some(t);
        if !self.still_aimed(p, card) {
            self.force = None;
            match after { After::Nowhere => {} After::Exile => self.pl[owner as usize].gone.push(card), After::Graveyard => self.to_gy(owner, card) }
            return;
        }
        if self.def(card).types & PERMANENT != 0 { self.aura_to = self.force.take() } else { self.lone = Some((card, t)) }
        self.aims_anew();
        self.resolve_to(p, card, x, haste, owner, after);
        (self.force, self.lone, self.aura_to) = (None, None, None);
    }
    /// A protective instant for permanent `id`, cast and not countered: rather for another creature, if a copy then saves Ivy too. False: not known here.
    /// (`lives`: it wasn't countered.)
    pub(crate) fn protect_both(&mut self, q: u8, card: CardId, id: u32, lives: bool) -> bool {
        let r = &self.def(card).r;
        if r.protect_all || r.protect_perms || self.def(card).types & PERMANENT != 0 { return false }
        let Some(x) = (0..=r.pick_one.len().max(r.or_modes.len()) as i32).find(|&x| self.lone_targets(q, card, x).is_some_and(|v| v.contains(&id)) && !self.hurts(card, x)) else { return false };
        let other = |g: &Game| g.lone_targets(q, card, x).unwrap_or_default().into_iter().filter_map(|t| g.idx(t)).filter(|&i| g.bf[i].ctrl == q && g.bf[i].types & CREATURE != 0 && !g.is_echo(i)).max_by(|&a, &b| g.creature_value(a).total_cmp(&g.creature_value(b))).map(|i| g.bf[i].id);
        let t = if !self.is_human(q) && self.idx(id).is_some_and(|i| self.is_echo(i)) { other(self).unwrap_or(id) } else { id };
        self.stack.push(OnStack { card, ctrl: q, x, mv: self.def(card).mv, target: Some(t), warned: false });
        // (what is about to happen stays what it is about)
        let was = (self.doom, self.hurt, self.sweep, self.by_spell, self.by_colors, self.src_of);
        let e = self.on_aim(q);
        self.settle();
        if let Some(e) = e { self.echo(q, card, x, e) }
        self.stack.pop();
        if self.over { return true }
        if lives { self.resolve_at(q, card, x, false, q, After::Graveyard, t) }
        self.settle();
        (self.doom, self.hurt, self.sweep, self.by_spell, self.by_colors, self.src_of) = was;
        true
    }

    /// Repudiate: somebody counters this ability of p's, if a trial says that it does them more harm than the card is worth.
    pub(super) fn quashed(&mut self, p: u8, fx: &'static [Fx], c: &Ctx) -> bool {
        if self.depth > 0 || self.over || fx.is_empty() || self.split_second() { return false }
        for q in self.opps(p) {
            let Some(h) = self.pl[q as usize].hand.iter().position(|&k| self.def(k).r.quash) else { continue };
            let card = self.pl[q as usize].hand[h];
            if !self.legal(q, Action::Cast(From::Hand(h), 0)) { continue }
            let title = self.titled(q, || format!("Counter the ability of {} ({})?", self.def(c.src.card).name, self.name(p)));
            if !self.choose_may(q, &title, Some(card), |g| {
                let w = g.weights(q);
                let (mut a, mut b) = (g.probe(), g.probe());
                a.run(fx, &mut Ctx { used: c.used.clone(), ..Self::again(c) });
                a.settle();
                b.settle();
                b.score(q, &w) - a.score(q, &w) > QUASH
            }) { continue }
            say!(self, "  {} responds:", self.name(q));
            self.act(q, Action::Cast(From::Hand(h), 0));
            if self.over { return true }
            if self.fizzled { self.fizzled = false; continue }
            say!(self, "    the ability of {} is countered", self.def(c.src.card).name);
            // --- named3
            if self.def(card).types & CREATURE != 0 { self.tied_down(card, q, c.src.id) }
            return true;
        }
        false
    }

    // --- named
    /// The same by the ability of a permanent (Siren Stormtamer), for what aims at a creature of its player's.
    pub(super) fn warded(&mut self, p: u8, fx: &'static [Fx], c: &Ctx) -> bool {
        if self.depth > 0 || self.over || fx.is_empty() || self.split_second() { return false }
        for q in self.opps(p) {
            let Some((id, k)) = self.bf.iter().filter(|m| m.ctrl == q && !m.blank && self.def(m.card).r.wards_acts).find_map(|m| Some((m.id, self.def(m.card).r.act.iter().position(|a| matches!(a.fx.first(), Some(Fx::Counter { .. })))? as u8))) else { continue };
            // (the spell that the ability asks for isn't there: its cost is what counts)
            let a = self.act_at(self.idx(id).unwrap(), k).unwrap();
            if !self.can_pay(q, &a.cost, None, 0) { continue }
            let mut g = self.probe();
            g.named.aims = Some(vec![]);
            g.run(fx, &mut Ctx { used: c.used.clone(), ..Self::again(c) });
            let hit = g.named.aims.take().unwrap_or_default();
            if !hit.iter().any(|&x| self.idx(x).is_some_and(|i| self.bf[i].ctrl == q && self.bf[i].types & CREATURE != 0)) { continue }
            let title = self.titled(q, || format!("Counter the ability of {} ({})?", self.def(c.src.card).name, self.name(p)));
            let about = self.bf[self.idx(id).unwrap()].card;
            if !self.choose_may(q, &title, Some(about), |g| {
                let w = g.weights(q);
                let (mut a, mut b) = (g.probe(), g.probe());
                a.run(fx, &mut Ctx { used: c.used.clone(), ..Self::again(c) });
                a.settle();
                if let Some(i) = b.idx(id) { b.leave(i, How::Sacrifice) }
                b.settle();
                b.score(q, &w) - a.score(q, &w) > 1.0
            }) { continue }
            let cost = a.cost;
            self.pay(q, &cost, None, 0);
            let Some(i) = self.idx(id) else { continue };
            say!(self, "  {} sacrifices {}: the ability of {} is countered", self.name(q), self.def(about).name, self.def(c.src.card).name);
            self.leave(i, How::Sacrifice);
            return true;
        }
        false
    }

    // ---- the pilot
    /// What can be cast first with the mana for both: Ivy herself, or else a creature, so that the spell has somebody else to aim at. Then she gets a copy.
    pub(crate) fn body_first(&self, p: u8, a: Action, r: &[(f32, Action)]) -> Option<Action> {
        let Action::At(f, x, t) = a else { return None };
        if self.depth > 0 { return None }
        let card = self.from_card(p, f)?;
        if self.hurts(card, x) || self.def(card).r.two_targets { return None }
        if !(0..self.bf.len()).any(|i| self.bf[i].ctrl == p && self.is_echo(i)) && self.idx(t).is_some_and(|i| self.bf[i].types & CREATURE != 0) {
            return r.iter().map(|x| x.1).find(|&b| {
                let Action::Cast(from @ (From::Cmd | From::Hand(_)), _) = b else { return false };
                if !self.from_card(p, from).is_some_and(|c| self.def(c).r.echoes) { return false }
                let mut g = self.probe();
                g.act(p, b);
                let k = g.pl[p as usize].hand.iter().position(|&c| c == card);
                (0..g.bf.len()).any(|i| g.bf[i].ctrl == p && g.is_echo(i)) && match f { From::Hand(_) => k.is_some_and(|k| g.legal(p, Action::At(From::Hand(k), x, t))), _ => g.legal(p, a) }
            });
        }
        if self.bodies(p) > 0 { return None }
        if !self.idx(t).is_some_and(|i| self.bf[i].ctrl == p && self.is_echo(i)) { return None }
        r.iter().filter_map(|&(_, b)| {
            let Action::Cast(h @ From::Hand(_), _) = b else { return None };
            if self.def(self.from_card(p, h)?).types & CREATURE == 0 { return None }
            let mut g = self.probe();
            let new = g.next_id;
            g.act(p, b);
            let i = (0..g.bf.len()).find(|&i| g.bf[i].id >= new && g.bf[i].ctrl == p && g.bf[i].types & CREATURE != 0)?;
            let k = g.pl[p as usize].hand.iter().position(|&c| c == card)?;
            let v = g.creature_value(i);
            (matches!(f, From::Hand(_)) && g.legal(p, Action::At(From::Hand(k), x, g.bf[i].id))).then_some((v, b))
        }).max_by(|a, b| a.0.total_cmp(&b.0)).map(|x| x.1)
    }
    /// Before a spell for a creature: a permanent that does something whenever such a spell is cast (Vesuvan Duplimancy, Season of Growth, Ms. Marvel), if there is
    /// the mana for both and that order is better.
    pub(crate) fn watcher_first(&self, p: u8, a: Action, r: &[(f32, Action)]) -> Option<Action> {
        let Action::At(f @ From::Hand(_), x, t) = a else { return None };
        if self.depth > 0 { return None }
        let card = self.from_card(p, f)?;
        let watches = |c: CardId| self.def(c).types & PERMANENT != 0 && self.def(c).r.trig.iter().any(|t| t.on == Ev::Aimed && t.f.0.iter().any(|f| f.types & CREATURE != 0));
        let w = self.weights(p);
        let mut best = (0.3, None);
        for b in r.iter().map(|x| x.1) {
            let Action::Cast(h @ From::Hand(_), y) = b else { continue };
            let Some(c) = self.from_card(p, h).filter(|&c| c != card && watches(c)) else { continue };
            let both = |one: Action, then: CardId, how: &dyn Fn(usize) -> Action| {
                let mut g = self.probe();
                g.act(p, one);
                g.settle();
                let next = g.pl[p as usize].hand.iter().position(|&k| k == then).map(how).filter(|&n| !g.over && g.legal(p, n));
                if let Some(n) = next { g.act(p, n); g.settle() }
                (g.score(p, &w), next.is_some())
            };
            let first = both(b, card, &|k| Action::At(From::Hand(k), x, t));
            if !first.1 { continue }
            let last = both(a, c, &|k| Action::Cast(From::Hand(k), y));
            if first.0 - last.0 > best.0 { best = (first.0 - last.0, Some(b)) }
        }
        best.1
    }
    /// Instants in p's hand that make one creature stronger, and that can be paid for.
    fn power_tricks(&self, p: u8) -> Vec<usize> {
        let more = |n: &Num| !matches!(n, Num::Lit(n) if *n <= 0);
        let pump = |c: CardId| self.def(c).types & INSTANT != 0 && !self.hurts(c, 0) && self.modes_of(c, 0).iter().any(|f| match f {
            Fx::AimTrick { fx, .. } => fx.iter().any(|f| matches!(f, Fx::Pump { p, .. } if more(p))),
            Fx::Pump { p, to: Sel::Target(_), .. } => more(p),
            _ => false,
        });
        let hand = &self.pl[p as usize].hand;
        (0..hand.len()).filter(|&k| pump(hand[k]) && self.can_pay(p, &self.spell_cost(p, hand[k], From::Hand(k), 0), Some(&self.card_view(hand[k], p)), 0)).collect()
    }
    /// Players left, or too many if p isn't among them.
    fn left_with(&self, p: u8) -> usize { if self.pl[p as usize].alive { self.pl.iter().filter(|q| q.alive).count() } else { 9 } }
    /// The attack (this one, or all that can on one player) that kills somebody with the help of an instant cast after blocks, and the score after it.
    pub(crate) fn pump_attack(&self, p: u8, first: &[(u32, u8)]) -> Option<(usize, f32, Vec<(u32, u8)>)> {
        if self.depth > 1 || self.playout || self.bf.len() > 160 || self.power_tricks(p).is_empty() { return None }
        let w = self.weights(p);
        let mut tries = vec![first.to_vec()];
        for q in self.opps(p) {
            let all: Vec<(u32, u8)> = self.bf.iter().filter(|m| m.ctrl == p && m.p > 0 && self.can_attack(m) && self.may_attack(m, q)).map(|m| (m.id, q)).collect();
            let sum: i32 = all.iter().filter_map(|x| self.idx(x.0)).map(|i| self.bf[i].p).sum();
            if self.life_left(q) <= 2 * sum + 8 { tries.push(all) }
        }
        let mut best: Option<(usize, f32, Vec<(u32, u8)>)> = None;
        for att in tries.into_iter().filter(|a| !a.is_empty()) {
            let mut g = self.probe();
            g.phase = Phase::Combat;
            let att = if g.any.limits { g.settled(att) } else { att };
            for &(id, q) in &att { if let Some(i) = g.idx(id) { let m = &mut g.bf[i]; m.attacking = Some(q); if m.kw & VIGILANCE == 0 { m.tapped = true } } }
            let mut b: Vec<(u32, u8, Vec<u32>)> = att.iter().map(|&(id, q)| (id, q, vec![])).collect();
            for q in g.opps(p) { g.choose_blocks(q, &mut b) }
            for k in g.power_tricks(p) {
                let of = g.lone_targets(p, g.pl[p as usize].hand[k], 0).unwrap_or_default();
                for x in b.iter().filter(|x| of.contains(&x.0)).take(6) {
                    let t = Action::At(From::Hand(k), 0, x.0);
                    if !g.legal(p, t) { continue }
                    let mut h = g.probe();
                    h.act(p, t);
                    h.fight_on(Some(&b));
                    let n = h.left_with(p);
                    if n >= self.left_with(p) { continue }
                    let v = h.score(p, &w);
                    if best.as_ref().is_none_or(|y| v > y.1) { best = Some((n, v, att.clone())) }
                }
            }
        }
        best
    }
    /// This play would take the mana for an instant that makes the attack kill somebody who lives without it.
    pub(crate) fn pump_kills(&self, p: u8, a: Action) -> bool {
        if self.phase != Phase::Main1 || self.depth > 0 || self.playout || self.active != p || !self.attack_ahead() || self.bf.len() > 160 { return false }
        let held: Vec<CardId> = self.power_tricks(p).into_iter().map(|k| self.pl[p as usize].hand[k]).collect();
        if held.is_empty() { return false }
        let mut now = self.probe();
        now.act(p, a);
        now.settle();
        if now.over || now.power_tricks(p).into_iter().any(|k| held.contains(&now.pl[p as usize].hand[k])) { return false }
        now.attack_now();
        let mut g = self.probe();
        g.phase = Phase::Combat;
        let att = g.choose_attacks();
        let Some(best) = self.pump_attack(p, &att) else { return false };
        if !att.is_empty() { g.combat(&att) }
        best.0 < g.left_with(p).min(now.left_with(p))
    }
    /// An opponent's Aura keeps Ivy from doing anything: without it the rest of the mana buys more than it seems to now.
    pub(crate) fn freed_first(&self, p: u8, r: &[(f32, Action)]) -> Option<Action> {
        if self.depth > 0 { return None }
        let bound = |i: usize| self.bf[i].ctrl == p && self.bf[i].blank && self.def(self.bf[i].card).r.echoes;
        let binds: Vec<u32> = self.bf.iter().filter(|m| m.ctrl != p && m.attached != 0 && self.idx(m.attached).is_some_and(bound)).map(|m| m.id).collect();
        if binds.is_empty() { return None }
        let w = self.weights(p);
        let base = self.score(p, &w);
        // each play together with the best one after it (`ranked` only guesses what the rest of the mana buys, by what it would buy without this play)
        let two = |a: Action| {
            let mut g = self.probe();
            g.act(p, a);
            g.settle();
            if g.over { return (g.score(p, &w), false) }
            let next = g.ranked(p, g.actions(p, false)).first().map_or(0.0, |x| x.0.max(0.0));
            let free = g.bf.iter().any(|m| m.ctrl == p && !m.blank && g.def(m.card).r.echoes);
            // what waits in hand to be copied
            let more = g.pl[p as usize].hand.iter().filter(|&&c| { let r = &g.def(c).r; r.mutate.is_some() || !g.hurts(c, 0) && (r.equip.as_ref().is_some_and(|q| q.aura.is_some() && !q.land) || r.trick) }).count().min(4);
            (g.score(p, &w) - base + next + if free { more as f32 } else { 0.0 }, free)
        };
        let (v, a) = r.iter().map(|x| x.1).filter(|a| matches!(a, Action::At(_, _, t) if binds.contains(t))).map(|a| (two(a), a)).filter(|x| x.0 .1).map(|x| (x.0 .0, x.1)).max_by(|a, b| a.0.total_cmp(&b.0))?;
        (v > 0.05 && r.iter().take(3).filter(|x| x.1 != a && x.0 > 0.05).all(|x| v > two(x.1).0)).then_some(a)
    }
    /// p's creatures that aren't Ivy.
    fn bodies(&self, p: u8) -> usize { (0..self.bf.len()).filter(|&i| self.bf[i].ctrl == p && self.bf[i].types & CREATURE != 0 && !self.is_echo(i)).count() }

    // ---- what the cards do
    /// All that this could be aimed at is indestructible: the one whose controller is the least to be feared.
    pub(super) fn only_solid(&self, to: &Sel, c: &Ctx) -> Option<usize> {
        let Sel::Target(f) = to else { return None };
        let fits: Vec<usize> = (0..self.bf.len()).filter(|&i| self.side(i) != c.ctrl && self.targetable(i, c.ctrl) && self.fits_at(f, i, c.ctrl, c.src.id) && !c.used.contains(&self.bf[i].id)).collect();
        if fits.iter().any(|&i| self.bf[i].kw & INDESTRUCTIBLE == 0) { return None }
        let w = self.weights(c.ctrl);
        fits.into_iter().min_by(|&a, &b| w[self.side(a) as usize].total_cmp(&w[self.side(b) as usize]))
    }
    /// Auras (and Equipment) on what this is attached to.
    pub(super) fn worn_by(&self, id: u32, gear: bool) -> i32 {
        let Some(t) = self.idx(id).map(|i| self.bf[i].attached).filter(|&t| t != 0) else { return 0 };
        self.bf.iter().filter(|m| m.attached == t && (gear || self.hot(m.card).aura || /* --- late */ self.def(m.card).r.equip.as_ref().is_some_and(|q| q.bestow))).count() as i32
    }
    /// The part of `refresh` for these rules; switching power and toughness comes after everything else (613.4d).
    pub(super) fn refresh_ivy(&mut self) {
        for m in &mut self.bf { m.stilled = m.quiet }
        for i in 0..self.bf.len() {
            let (to, walk) = (self.bf[i].attached, self.bf[i].walk);
            if to == 0 || self.bf[i].blank { continue }
            let mutes = self.def(self.bf[i].card).r.equip.as_ref().is_some_and(|q| q.mutes);
            if walk == 0 && !mutes { continue }
            if let Some(j) = self.idx(to) { self.bf[j].kw |= walk; self.bf[j].stilled |= mutes }
        }
        // of several effects that set power and toughness the latest counts (613.7), and an Aura is as old as its number
        for i in 0..self.bf.len() {
            let Some((pt, since)) = self.bf[i].sized else { continue };
            let id = self.bf[i].id;
            let later = self.bf.iter().any(|a| a.attached == id && a.id >= since && self.def(a.card).r.equip.as_ref().is_some_and(|q| q.base.is_some()));
            let m = &mut self.bf[i];
            let new = if later { [0, 0] } else { [pt[0] - m.base[0], pt[1] - m.base[1]] };
            (m.p, m.t) = (m.p + new[0] - m.tset[0], m.t + new[1] - m.tset[1]);
            m.tset = new;
        }
        for m in self.bf.iter_mut().filter(|m| m.twist) { (m.p, m.t) = (m.t, m.p) }
    }
    const WALKS: [(u64, &'static str); 5] = [(PLAINSWALK, "Plains"), (ISLANDWALK, "Island"), (SWAMPWALK, "Swamp"), (MOUNTAINWALK, "Mountain"), (FORESTWALK, "Forest")];
    /// Player q controls a land that lets a creature with this landwalk past.
    pub(crate) fn walked(&self, q: u8, kw: u64) -> bool {
        let of = if kw & PLAINSWALK != 0 { self.db.plains } else { 0 } | if kw & ISLANDWALK != 0 { self.db.island } else { 0 } | if kw & SWAMPWALK != 0 { self.db.swamp } else { 0 }
            | if kw & MOUNTAINWALK != 0 { self.db.mountain } else { 0 } | if kw & FORESTWALK != 0 { self.db.forest } else { 0 };
        self.bf.iter().any(|m| m.ctrl == q && m.types & LAND != 0 && m.subs & of != 0)
    }
    /// Traveler's Cloak: the land type that opens the way to the most dangerous opponents.
    pub(super) fn choose_walk(&mut self, id: u32) {
        let Some(i) = self.idx(id) else { return };
        let (p, card) = (self.bf[i].ctrl, self.bf[i].card);
        let k = self.ask_by(p, "Landwalk of which type?", Some(card), 5, |_, k| Pick::Text(Self::WALKS[k].1.into()), |g| {
            let w = g.weights(p);
            let v = |k: usize| g.opps(p).iter().map(|&q| if g.walked(q, Self::WALKS[k].0) { 10.0 * (0.2 + w[q as usize]) } else if g.deck(q).colors >> k & 1 == 1 { 0.5 } else { 0.0 }).sum::<f32>();
            (0..5).fold(0, |a, b| if v(b) > v(a) { b } else { a })
        });
        if self.over { return }
        say!(self, "    {}walk", Self::WALKS[k].1.to_lowercase());
        if let Some(i) = self.idx(id) { self.bf[i].walk = Self::WALKS[k].0 }
        self.refresh();
    }
    /// An Aura that gives control of what it enchants has entered.
    pub(super) fn leash(&mut self, aura: u32) {
        let Some(i) = self.idx(aura) else { return };
        let (p, t) = (self.bf[i].ctrl, self.bf[i].attached);
        if !self.before_theft(t, p, false) { return }
        let (Some(j), true) = (self.idx(t), self.idx(aura).is_some()) else { return };
        if self.bf[j].ctrl != p { say!(self, "    {} takes control of {}", self.name(p), self.def(self.bf[j].card).name) }
        self.claim(j, p, false);
        self.bf[j].leashes.push((aura, p));
        self.refresh();
    }
    /// ... and has left again.
    pub(super) fn slip_leashes(&mut self) {
        for i in 0..self.bf.len() {
            if self.bf[i].leashes.is_empty() { continue }
            let id = self.bf[i].id;
            let gone: Vec<(u32, u8)> = self.bf[i].leashes.iter().copied().filter(|x| !self.bf.iter().any(|a| a.id == x.0 && a.attached == id && !a.blank)).collect();
            if gone.is_empty() { continue }
            let m = &mut self.bf[i];
            m.leashes.retain(|x| !gone.contains(x));
            for (_, p) in gone { if !m.leashes.iter().any(|x| x.1 == p) { m.claims.retain(|c| *c != (p, false)) } }
            let q = m.claims.last().map_or(m.owner, |c| c.0);
            if q == m.ctrl { continue }
            (m.ctrl, m.stolen, m.sick, m.attacking, m.blocking) = (q, q != m.owner, true, None, false);
            say!(self, "    {} controls {} again", self.name(q), self.def(self.bf[i].card).name);
            self.refresh();
        }
    }
    /// Hunter's Insight.
    pub(super) fn insight(&mut self, v: &View, n: i32) {
        let k = self.idx(v.id).map_or(0, |i| self.bf[i].insight);
        if k > 0 { say!(self, "    {} draws {}", self.name(v.ctrl), n * k); self.draw(v.ctrl, n * k) }
    }
    /// Copies of what has left the battlefield, as it last was.
    pub(super) fn copy_gone(&mut self, v: &View, p: u8, n: i32, until: Option<How>) {
        if self.def(v.card).types & PERMANENT == 0 { return }
        self.as_one(|g| for _ in 0..n {
            say!(g, "    {} gets a copy of {}", g.name(p), g.def(v.card).name);
            g.token_copy = Some(until);
            g.enter(v.card, p, p, 0, false, false, None);
        });
    }
    /// It goes at the end of the turn, with another legend of the same name there and the "legend rule" in force again.
    pub(crate) fn spare_legend(&self, i: usize) -> bool {
        let m = &self.bf[i];
        self.pl[m.ctrl as usize].many_legends && self.view(i).legendary && self.bf.iter().any(|o| o.ctrl == m.ctrl && o.id < m.id && !o.common && (o.card == m.card || self.same_name(o.card, m.card)))
    }
    pub(super) fn apply_ivy(&mut self, fx: &'static Fx, c: &mut Ctx) {
        let me = c.ctrl;
        match fx {
            Fx::Twist => if let Some(i) = self.idx(c.it.id) { self.bf[i].twist ^= true },
            Fx::Insight => if let Some(i) = self.idx(c.it.id) { self.bf[i].insight += 1 },
            Fx::Fist => if let Some(i) = self.idx(c.src.id) { self.bf[i].fist = true },
            Fx::PayDraw => {
                let mut n = 0u8;
                while n < 40 && self.can_pay(me, &Cost { g: n + 1, ..Cost::default() }, None, 0) { n += 1 }
                if n == 0 { return }
                let all: Vec<i32> = (0..=n as i32).collect();
                let few: Vec<i32> = if n < 7 { all.clone() } else { vec![0, 1, 2, n as i32 / 2, n as i32 - 2, n as i32] };
                let go = |g: &mut Game, k: i32| if k > 0 { g.pay(me, &Cost { g: k as u8, ..Cost::default() }, None, 0); g.draw(me, k) };
                let k = self.choose_number(me, "Pay how much, to draw as many cards?", Some(c.src.card), &all, |g| few[g.try_each(me, few.len(), |g, k| go(g, few[k]))] as usize) as i32;
                if k > 0 { say!(self, "    pays {k} and draws {k}") }
                go(self, k);
            }
            Fx::EchoHall => {
                let land = c.src.id;
                let of = |g: &Game| (0..g.bf.len()).filter(|&i| g.bf[i].ctrl == me && g.bf[i].types & CREATURE != 0 && g.bf[i].id != land && g.targetable(i, me)).collect::<Vec<_>>();
                let best = self.choose_perm(me, "Copy which #?", Some(c.src.card), false, of, |g| of(g).into_iter().max_by(|&a, &b| g.creature_worth(a).total_cmp(&g.creature_worth(b))));
                let (Some(k), Some(i)) = (best, self.idx(land)) else { return };
                let (card, common, imprint) = (self.bf[k].card, self.bf[k].common, self.bf[k].imprint);
                say!(self, "    it is a copy of {} this turn", self.def(card).name);
                let m = &mut self.bf[i];
                (m.orig, m.card, m.common, m.imprint, m.echoing) = (Some(m.orig.unwrap_or(m.card)), card, common, imprint, true);
                self.pl[me as usize].many_legends = true;
                self.refresh();
            }
            _ => {}
        }
    }
}
#[cfg(test)]
impl Game {
    /// A spell with this target, cast from hand (its first card).
    pub fn cast_at(&mut self, p: u8, x: i32, t: u32) -> bool {
        let a = Action::At(From::Hand(0), x, t);
        if !self.legal(p, a) { return false }
        self.act(p, a);
        true
    }
}
